//! An isolated trial. Normal growth never exchanges jobs or evicts anyone.
use super::*;

#[test]
fn only_a_free_worker_with_two_poor_shifts_can_leave_a_staffed_shop() {
    let (mut graph, mut town) = maps::generated(3733755443);
    let a = graph.add_node(-175., 0.);
    let b = graph.add_node(450., 0.);
    graph.add_road(a, b, 10.);
    let home = put(&mut town, &graph, -140., 16., Model::SmallResidential);
    let shop = put(&mut town, &graph, 160., 16., Model::SmallCommercial);
    let near = put(&mut town, &graph, -100., 16., Model::SmallOffice);
    town.set_generated_play(true);
    town.level = 3;
    town.move_in(&graph, home, 0);
    let id = town.residents(home)[0];
    town.take_job(&graph, id, shop, 0);
    let mut world = World::new(graph);
    let tick = ticks(STAYS_IN_A_JOB);
    for _ in 0..tick {
        world.step();
    }
    let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    p.name = 2;
    p.to_work = Some(3.);
    p.owe(p.starts_on(2));
    p.owe(p.starts_on(3));
    town.entities.get::<&mut Building>(shop).unwrap().has_trip = true;
    town.feedback.finish((id, home, shop), 60., tick, false);
    town.compare_roads(tick, &[]);
    town.commutes.insert((id, shop), 60.);
    assert!(trial(&mut town, &world, id).is_none());
    town.move_in(world.graph(), home, 0);
    let other = town
        .residents(home)
        .into_iter()
        .find(|&who| who != id)
        .unwrap();
    town.take_job(world.graph(), other, shop, 0);
    town.set_generated_play(false);
    assert!(trial(&mut town, &world, id).is_none());
    town.set_generated_play(true);
    town.level = 2;
    assert!(trial(&mut town, &world, id).is_none());
    town.level = 3;
    town.entities.get::<&mut Person>(id).unwrap().place = Place::At(shop);
    assert!(trial(&mut town, &world, id).is_none());
    let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    p.place = Place::At(home);
    p.hired_at = 1;
    assert!(trial(&mut town, &world, id).is_none());
    let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    p.hired_at = 0;
    p.marks[0].as_mut().unwrap().on_time = true;
    assert!(trial(&mut town, &world, id).is_none());
    let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    p.marks[0].as_mut().unwrap().on_time = false;
    let marks = p.marks;
    let reason = trial(&mut town, &world, id).unwrap();
    assert!(reason.contains("two missed shifts"));
    assert_eq!(town.census().people, 2);
    assert_eq!(town.building(shop).unwrap().taken, 1);
    assert!(town.building(shop).unwrap().has_trip);
    assert_eq!(town.workers(near), vec![id]);
    assert_eq!(town.entities.get::<&Person>(id).unwrap().marks, marks);
    assert!(!town.commutes.contains_key(&(id, shop)));
    town.feedback.finish((id, home, near), 10., tick, false);
    assert_eq!(town.repair().unwrap().matched, 0);
    assert!(trial(&mut town, &world, id).is_none());
}

// One morning in three. Require both missed shifts and a measured poor trip.
// Keep a non-bus return route even if service is running this morning.
fn trial(town: &mut Town, world: &World, id: Entity) -> Option<String> {
    let tick = world.tick();
    let graph = world.graph();
    let p = town.entities.get::<&Person>(id).ok()?;
    let old = p.work?;
    if !town.generated_play()
        || town.level < 3
        || !p.at_home()
        || tick.saturating_sub(p.hired_at) < ticks(STAYS_IN_A_JOB)
        || !tick.is_multiple_of(ticks(DAY))
        || !day(tick).wrapping_add(p.name).is_multiple_of(3)
        || p.to_work? <= BAD_DRIVE
        || town.building(old)?.taken < 2
        || !(1..=2).all(|n| p.mark_on(day(tick) - n).is_some_and(|m| !m.on_time))
    {
        return None;
    }
    let leg = |from, to| {
        let fallback = town
            .walk_time(graph, from, to)
            .or_else(|| town.guessed_drive(graph, &p.mind, from, to, tick))?;
        let ride = town.trial_ride(world, town.building(from)?.pos, town.building(to)?.pos);
        Some(ride.map_or(fallback, |time| time.min(fallback)))
    };
    let trip = |work| Some(leg(p.home, work)? + leg(work, p.home)?);
    let before = trip(old)?;
    let (after, job) = town
        .with_room_jobs()
        .into_iter()
        .filter(|(site, _)| *site != old)
        .filter_map(|(site, _)| Some((trip(site)?, site)))
        .filter(|(time, _)| *time < before * (1. - QUICKER_BY) && *time + WORKDAY + EARLY < DAY)
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))?;
    let reason = format!(
        "{} switched after two missed shifts. Estimated round trip fell from {before:.1}s to {after:.1}s.",
        p.name()
    );
    drop(p);
    town.quit_job(id, tick);
    town.take_job(graph, id, job, tick);
    town.changed_job.push(tick);
    Some(reason)
}
