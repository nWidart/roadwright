use super::*;

#[test]
fn a_shift_does_not_leave_work_at_one_moment() {
    // A factory: everyone clocks in at one of three times.
    let graph = street();
    let mut town = Town::new();
    let factory = put(&mut town, &graph, 200.0, 30.0, Model::SteelMill);
    put(&mut town, &graph, 60.0, -12.0, Model::LargeResidential);
    town.settle(&graph, 20);
    let mut world = World::new(graph);
    run_until(&mut town, &mut world, 2, 10.0 * HOUR);
    let mut leaving: Vec<u64> = people(&town)
        .iter()
        .filter(|person| matches!(person.place, Place::At(at) if at == factory))
        .map(|person| person.wake_at)
        .collect();
    assert!(leaving.len() >= 10, "{leaving:?}");
    // They leave over a while, hardly two at the same moment.
    leaving.sort();
    assert!(
        leaving[leaving.len() - 1] - leaving[0] > ticks(LEAVING_OVER / 2.0),
        "{leaving:?}"
    );
    let all = leaving.len();
    leaving.dedup();
    assert!(leaving.len() > all * 3 / 4, "{leaving:?}");
}

#[test]
fn only_drives_between_home_and_work_count_as_drives_to_work() {
    let (mut world, mut town) = street_town();
    let cafe = put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
    run_until(&mut town, &mut world, 1, 12.0 * HOUR);
    let (id, home, work) = {
        let mut all = town.entities.query::<(Entity, &Person)>();
        let (id, person) = all
            .iter()
            .find(|(_, person)| person.work.is_some())
            .unwrap();
        (id, person.home, person.work.unwrap())
    };
    let thinking = Thinking {
        choice: Choice::New,
        expected: 20.0,
        empty_roads: 16.0,
        known: 0,
        roads: 1,
    };
    // A drive that took five times as long as alone on the roads.
    let drive = |town: &mut Town, from: Entity, to: Entity| {
        let vehicle = Entity::DANGLING;
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.commute = 1.0;
        person.place = Place::Driving(Drive {
            vehicle,
            from,
            to,
            thinking,
            waited: 0.0,
        });
        town.driving.insert(vehicle, id);
        let drives = town.drives;
        let arrival = Arrival {
            vehicle,
            travel_time: 5.0 * thinking.empty_roads,
            legs: Vec::new(),
        };
        town.arrived(world.graph(), world.tick(), &arrival);
        let person = town.entities.get::<&Person>(id).unwrap();
        (person.commute, town.drives > drives)
    };
    assert_eq!(drive(&mut town, work, cafe), (1.0, false));
    assert_eq!(drive(&mut town, cafe, home), (1.0, false));
    assert_eq!(drive(&mut town, home, work), (5.0, true));
    assert_eq!(drive(&mut town, work, home), (5.0, true));
}

#[test]
fn removing_the_road_while_waiting_for_a_gap_changes_the_reason() {
    let (mut world, mut town) = street_town();
    let (person, home) = town
        .entities
        .query_mut::<(Entity, &mut Person)>()
        .into_iter()
        .find_map(|(id, p)| {
            let work = p.work?;
            p.place = Place::At(p.home);
            p.held = Some((work, Held::NoGap { since: 0 }));
            Some((id, p.home))
        })
        .unwrap();
    let road = town.building(home).unwrap().door.segment;
    assert!(
        town.describe(&world, person)
            .unwrap()
            .contains("Waiting for a gap")
    );
    world.edit(|graph| {
        graph.remove_segment(road);
        (
            Edit {
                removed_segments: vec![road],
                ..Edit::default()
            },
            (),
        )
    });
    town.sync_roads(&mut world);
    assert!(town.describe(&world, person).unwrap().contains("No road"));
    assert!(
        town.report(&world, home)
            .unwrap()
            .people
            .iter()
            .any(|p| p.doing.contains("No road"))
    );
    world.undo();
    town.sync_roads(&mut world);
    assert!(
        town.describe(&world, person)
            .unwrap()
            .contains("Waiting for a gap")
    );
}

#[test]
fn a_driver_who_cannot_pull_out_on_the_way_to_work_counts_as_slow_while_they_wait() {
    let (mut world, mut town) = street_town();
    for _ in 0..ticks(150.0) {
        town.step(&mut world);
    }
    let tick = world.tick();
    let before = town.commute(tick).unwrap();
    assert!(before < 2.0, "{before}");
    // Everyone at home who is due at work has been looking for a gap for
    // two minutes.
    let mut stuck = 0;
    for person in town.entities.query_mut::<&mut Person>() {
        if let (Some(work), Place::At(at)) = (person.work, &person.place)
            && *at == person.home
        {
            person.held = Some((
                work,
                Held::NoGap {
                    since: tick - ticks(120.0),
                },
            ));
            stuck += 1;
        }
    }
    assert!(stuck >= 3, "{stuck}");
    let after = town.commute(tick).unwrap();
    assert!(after > before + 0.5, "{before} then {after}");
    // Waiting a moment is not slow yet.
    for person in town.entities.query_mut::<&mut Person>() {
        if let Some((to, Held::NoGap { .. })) = person.held {
            person.held = Some((
                to,
                Held::NoGap {
                    since: tick - ticks(2.0),
                },
            ));
        }
    }
    assert_eq!(town.commute(tick).unwrap(), before);
}

#[test]
fn a_driver_who_waits_for_a_gap_counts_as_slow() {
    let (mut world, mut town) = street_town();
    // Late in the evening, when everyone is home from work.
    for _ in 0..ticks(160.0) {
        town.step(&mut world);
    }
    // Someone at home who has not yet left for work has been looking for
    // a gap to pull out into for a minute.
    let tick = world.tick();
    let (id, work) = {
        let mut all = town.entities.query::<(Entity, &Person)>();
        let (id, person) = all
            .iter()
            .find(|(_, person)| {
                person.work.is_some()
                    && person.held.is_none()
                    && matches!(person.place, Place::At(at) if at == person.home)
            })
            .expect("someone is at home");
        (id, person.work.unwrap())
    };
    let before = town.commute(tick);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let since = tick - ticks(60.0);
    person.held = Some((work, Held::NoGap { since }));
    person.wake_at = tick + 1;
    town.agenda.push(Reverse((tick + 1, id)));
    for _ in 0..2 {
        town.step(&mut world);
    }
    let said = town.describe(&world, id).unwrap();
    assert!(said.contains("Waited 60 s to pull out."), "{said}");

    let at_work = |town: &Town| {
        let person = town.entities.get::<&Person>(id).unwrap();
        matches!(person.place, Place::At(at) if at == work)
    };
    while !at_work(&town) && world.tick() < tick + ticks(120.0) {
        town.step(&mut world);
    }
    assert!(at_work(&town));
    // The drive along the street is short, but the wait makes it slow.
    let person = town.entities.get::<&Person>(id).unwrap();
    assert!(person.commute > 3.0, "{}", person.commute);
    assert!(
        town.commute(world.tick()).unwrap() > before.unwrap_or(1.0),
        "{before:?} then {:?}",
        town.commute(world.tick())
    );
}

#[test]
fn repair_matches_home_and_job_and_keeps_missing_out_of_both_means() {
    let (_, mut town) = street_town();
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let (a, b) = {
        let mut people = town.entities.query::<(Entity, &Person)>();
        let mut workers = people
            .iter()
            .filter_map(|(id, p)| Some((id, p.home, p.work?)));
        let a = workers.next().unwrap();
        let b = workers.next().unwrap();
        (a, b)
    };
    town.feedback.finish(a, 50., 0, false);
    town.feedback.finish(a, 40., 1, false);
    town.feedback.finish(b, 100., 1, false);
    town.feedback.edit(2, &[SegmentId(0)], false);
    town.feedback.edit(2, &[SegmentId(0), SegmentId(1)], false);
    town.feedback
        .edit(2 + ticks(19.), &[SegmentId(1), SegmentId(2)], false);
    assert!(town.feedback.includes(SegmentId(0)));
    town.feedback.finish(a, 30., ticks(20.), true);
    town.feedback
        .finish((b.0, Entity::DANGLING, b.2), 5., ticks(20.), false);
    let result = town.feedback.result().unwrap();
    assert_eq!((result.matched, result.faster, result.used), (1, 1, 1));
    assert_eq!((result.before, result.after), (40., 30.));
    assert_eq!((result.missing, result.unmatched), (1, 1));
    town.feedback.edit(ticks(21.), &[SegmentId(2)], false);
    assert!(!town.feedback.includes(SegmentId(0)));
    town.feedback.finish(a, 35., ticks(22.), false);
    assert_eq!(town.feedback.result().unwrap().slower, 1);
}

#[test]
fn repair_groups_only_related_work_within_twenty_seconds() {
    let mut town = Town::new();
    let feedback = &mut town.feedback;
    feedback.edit(0, &[SegmentId(0)], false);
    feedback.edit(0, &[SegmentId(1)], true);
    assert!(feedback.includes(SegmentId(0)));
    feedback.edit(ticks(20.), &[SegmentId(2)], true);
    assert!(feedback.includes(SegmentId(0)));
    feedback.edit(ticks(41.), &[SegmentId(3)], true);
    assert!(!feedback.includes(SegmentId(0)));
    feedback.edit(ticks(42.), &[SegmentId(4)], false);
    assert!(!feedback.includes(SegmentId(3)));
}
