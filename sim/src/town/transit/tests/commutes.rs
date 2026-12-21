use super::*;
use crate::town::letters::{Letter, Subject};

fn complaint(town: &mut Town, who: Entity) {
    town.set_generated_play(true);
    town.letters.push(Letter {
        subject: Subject::Commute,
        writer: who,
        times: 3.,
        seconds: 90.,
        latest: 90.,
        at_the_drive: false,
        quick: 0,
    });
}

#[test]
fn transfer_then_walk_answer_once_even_across_reload() {
    let (mut world, mut town, who, home, work) = interchange();
    complaint(&mut town, who);
    world.budget_mut().set_free(false);
    assert!(town.try_bus(&world, who, home, work));
    let mut changed = false;
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if town.lines[1].completed > 0 {
            break;
        }
        assert_eq!(town.letters[0].quick, 0);
        if !changed && town.lines[1].boarded > 0 {
            (world, town) = load(&save(&world, &town)).unwrap();
            town.set_generated_play(true);
            changed = true;
        }
    }
    assert!(changed);
    assert_eq!(town.letters[0].quick, 1);
    assert_eq!(town.bus_finances(&world)["today"]["fares"], 3);
    assert_eq!(town.commutes[&(who, work)], (world.tick() - 1) as f32 * DT);
    assert!(town.try_bus(&world, who, work, home));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if town.lines[0].completed > 0 {
            break;
        }
    }
    assert_eq!(town.letters[0].quick, 1);
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    town.level = 2;
    assert!(town.try_walk(&world, who, home, work));
    for _ in 0..ticks(80.) {
        town.step(&mut world);
        if !town.has_letter(who) {
            break;
        }
    }
    let thanks = town.thanks(world.tick());
    assert_eq!(thanks.len(), 1);
    assert_eq!(thanks[0].paid, 150);
    assert!(thanks[0].said().contains("walk"));
}

#[test]
fn missed_connection_counts_elapsed_time_once_on_fallback() {
    let (mut world, mut town, who, home, work) = interchange();
    complaint(&mut town, who);
    town.letters[0].quick = 1;
    town.lines[1].next = ticks(160.);
    assert!(town.try_bus(&world, who, home, work));
    let mut loaded = false;
    for _ in 0..ticks(140.) {
        town.step(&mut world);
        if !loaded && town.bus_starts.contains_key(&who) {
            (world, town) = load(&save(&world, &town)).unwrap();
            town.set_generated_play(true);
            loaded = true;
        }
        if town.building(work).unwrap().has_trip {
            break;
        }
    }
    assert!(loaded);
    assert_eq!(town.lines[1].missed, 1);
    assert!((town.commutes[&(who, work)] - world.tick() as f32 * DT).abs() <= 2. * DT);
    assert_eq!(town.letters[0].quick, 0);
    assert!(town.thanks.is_empty());
}

#[test]
fn direct_bus_answers_and_paid_thanks_survive_reload() {
    let (mut world, mut town, who, home, work) = commute();
    complaint(&mut town, who);
    town.letters[0].quick = 1;
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    world.budget_mut().set_free(false);
    assert!(town.try_bus(&world, who, home, work));
    let cash = world.budget().money();
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if !town.has_letter(who) {
            break;
        }
    }
    assert!(town.describe(&world, who).unwrap().contains("door to door"));
    let money = town.bus_finances(&world);
    let net = money["today"]["fares"].as_i64().unwrap()
        + money["today"]["funding"].as_i64().unwrap()
        - money["today"]["costs"].as_i64().unwrap();
    assert_eq!(world.budget().money(), cash + net as i32 + 150);
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    let before = world.budget().money();
    town.answer_letters(world.budget_mut(), 1);
    assert_eq!(world.budget().money(), before);
    assert_eq!(town.thanks.len(), 1);
    assert!(town.thanks[0].said().contains("bus trip"));
}

#[test]
fn legacy_ride_and_thanks_keep_their_meaning_and_bad_tags_fail() {
    use crate::save::{Reader, Saved};
    let (mut world, mut town, who, home, work) = interchange();
    complaint(&mut town, who);
    assert!(town.try_bus(&world, who, home, work));
    let Place::Bus(mut ride) = town.entities.get::<&Person>(who).unwrap().place else {
        panic!()
    };
    let mut bytes = vec![];
    ride.write(&mut bytes);
    let mut suffix = vec![];
    let mut previous = Reader::current(&bytes[..bytes.len() - 1]);
    previous.version = 28;
    let loaded = Ride::read(&mut previous).unwrap();
    assert!(!loaded.shopping);
    assert_eq!(loaded.reference, ride.reference);
    ride.reference.write(&mut suffix);
    ride.shopping.write(&mut suffix);
    let mut old = Reader::current(bytes.strip_suffix(suffix.as_slice()).unwrap());
    old.version = 26;
    let loaded = Ride::read(&mut old).unwrap();
    assert_eq!(loaded.reference, None);
    assert_eq!(loaded.started, ride.started);
    assert!(matches!(loaded.transfer, Transfer::Change { .. }));
    for bad in [0., f32::NAN, ride.alone * 2. + 10.] {
        ride.reference = Some(bad);
        bytes.clear();
        ride.write(&mut bytes);
        assert!(Ride::read(&mut Reader::current(&bytes)).is_err());
    }
    town.letters[0].quick = 2;
    town.answer_letters(world.budget_mut(), 1);
    bytes.clear();
    town.thanks[0].write(&mut bytes);
    let mut old = Reader::current(&bytes[..bytes.len() - 1]);
    old.version = 26;
    assert_eq!(Thanks::read(&mut old).unwrap(), town.thanks[0]);
    *bytes.last_mut().unwrap() = 3;
    assert!(Thanks::read(&mut Reader::current(&bytes)).is_err());
}

#[test]
fn late_start_and_late_door_arrival_break_the_run_even_with_a_bonus() {
    for late_start in [true, false] {
        let (mut world, mut town, who, home, work) = commute();
        complaint(&mut town, who);
        town.letters[0].quick = 1;
        town.set_line(&mut world, 0, route(), 4, 10).unwrap();
        world.budget_mut().set_free(false);
        world.step();
        town.entities
            .query_one_mut::<&mut Person>(who)
            .unwrap()
            .bound_for = Some(if late_start { 0 } else { ticks(5.) });
        assert!(town.try_bus(&world, who, home, work));
        for _ in 0..ticks(100.) {
            town.step(&mut world);
            if town.lines[0].completed > 0 {
                break;
            }
        }
        let journey = town.feedback.work[&who];
        assert_eq!(journey.late_start, late_start);
        assert!(!journey.on_time);
        assert_eq!(town.bus_finances(&world)["today"]["funding"], 9);
        assert_eq!(town.letters[0].quick, 0);
    }
}

#[test]
fn compare_service_on_the_same_street() {
    use crate::upgrade::{build_add_lane, plan_lane};
    for generated in [false, true] {
        for case in ["none", "direct", "transfer", "infrequent", "lane"] {
            let (mut world, mut town, who, home, work) = if case == "transfer" {
                interchange()
            } else {
                commute()
            };
            town.set_generated_play(generated);
            if case == "lane" {
                let plan = plan_lane(
                    world.graph(),
                    &town,
                    Vec2::new(140., 4.),
                    Vec2::new(160., 4.),
                    6.,
                    true,
                )
                .unwrap();
                assert!(build_add_lane(&mut world, &plan));
                town.sync_roads(&mut world);
            }
            if !matches!(case, "none" | "transfer") {
                town.set_line(
                    &mut world,
                    0,
                    route(),
                    4,
                    if case == "infrequent" { 40 } else { 10 },
                )
                .unwrap();
            }
            world.budget_mut().set_free(false);
            let rode = town.try_bus(&world, who, home, work);
            assert_eq!(rode, matches!(case, "direct" | "transfer" | "lane"));
            if !rode {
                town.set_off(
                    &mut world,
                    who,
                    home,
                    work,
                    &mut crate::world::plan::Plan::Local,
                );
            }
            let way = logistics::fast_way(
                &world,
                town.building(home).unwrap().door,
                town.building(work).unwrap().door,
            )
            .unwrap();
            let mut probe = None;
            let mut probe_seconds = None;
            for step in 0..ticks(140.) {
                if step >= ticks(6.) && probe.is_none() {
                    probe = world.spawn_way(way.clone(), 0.).ok();
                }
                town.step(&mut world);
                if world.arrivals().iter().any(|a| Some(a.vehicle) == probe) {
                    probe_seconds = Some((world.tick() - ticks(6.)) as f32 * DT);
                }
                if town.commutes.contains_key(&(who, work)) && probe_seconds.is_some() {
                    break;
                }
            }
            assert!(probe_seconds.is_some());
            let p = town.entities.get::<&Person>(who).unwrap();
            assert!(matches!(p.place,Place::At(at) if at==work));
            let completed: u32 = town.lines.iter().map(|l| l.completed).sum();
            assert_eq!(completed, u32::from(rode));
            let cars: u64 = town
                .lines
                .iter()
                .map(|l| town.bus_history(&world, l.id)[0]["cars"].as_u64().unwrap())
                .sum();
            assert_eq!(cars, u64::from(rode));
            if case == "direct" {
                assert_eq!(p.commute <= letters::ANSWERED_AT, generated);
            }
            let money = town.bus_finances(&world);
            eprintln!(
                "generated={generated} {case} riders={completed} work=1 cars_saved={cars} daily_cost={} seconds={:.2} ratio={:.3} funding={} probe={probe_seconds:?}",
                town.daily_service_cost(),
                town.commutes[&(who, work)],
                p.commute,
                money["today"]["funding"]
            );
        }
    }
}

#[test]
fn interrupted_line_cannot_turn_a_quick_fallback_into_a_reward() {
    let (mut world, mut town, who, home, work) = commute();
    complaint(&mut town, who);
    town.letters[0].quick = 1;
    let line = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.step(&mut world);
    assert!(town.remove_line(&mut world, line));
    assert_eq!(town.letters[0].quick, 1);
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if town.commutes.contains_key(&(who, work)) {
            break;
        }
    }
    let trip = town.feedback.work[&who];
    assert!(trip.on_time && trip.missed);
    assert_eq!(town.letters[0].quick, 0);
    assert!(town.bus_starts.is_empty() && town.thanks.is_empty());
}

#[test]
fn fewer_departures_cannot_raise_the_reference() {
    let mut references = vec![];
    for interval in [5, 10, 20] {
        let (mut world, mut town, who, home, work) = commute();
        town.set_generated_play(true);
        town.entities
            .query_one_mut::<&mut Person>(who)
            .unwrap()
            .name = 8;
        town.set_line(&mut world, 0, route(), 6, interval).unwrap();
        assert!(town.try_bus(&world, who, home, work));
        let Place::Bus(r) = town.entities.get::<&Person>(who).unwrap().place else {
            panic!()
        };
        references.push(r.reference.unwrap());
    }
    assert!(references.windows(2).all(|p| p[0] == p[1]));
}

#[test]
fn an_actual_drive_counts_once_but_a_forced_arrival_and_new_job_do_not() {
    let (mut world, mut town, who, home, work) = commute();
    complaint(&mut town, who);
    town.arrive_at(world.graph(), who, work, world.tick());
    assert_eq!(town.letters[0].quick, 0);
    assert!(!town.feedback.work.contains_key(&who));
    town.arrive_at(world.graph(), who, home, world.tick());
    town.set_off(
        &mut world,
        who,
        home,
        work,
        &mut crate::world::plan::Plan::Local,
    );
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if town.commutes.contains_key(&(who, work)) {
            break;
        }
    }
    assert_eq!(town.letters[0].quick, 1);
    assert_eq!(
        town.feedback.work[&who].mode,
        crate::town::commute::Mode::Drive
    );
    town.quit_job(who, world.tick());
    assert!(!town.has_letter(who));
    assert!(!town.feedback.work.contains_key(&who));
    assert!(town.thanks.is_empty());
}

#[test]
fn missed_service_followed_by_a_walk_keeps_the_wait_across_reload() {
    let (mut world, mut town, who, home, work) = commute();
    complaint(&mut town, who);
    town.level = 2;
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    town.lines[0].next = ticks(160.);
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(80.) {
        town.step(&mut world);
        if town.lines[0].missed > 0 {
            break;
        }
    }
    assert!(matches!(
        town.entities.get::<&Person>(who).unwrap().place,
        Place::Walking { .. }
    ));
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    for _ in 0..ticks(80.) {
        town.step(&mut world);
        if town.commutes.contains_key(&(who, work)) {
            break;
        }
    }
    let trip = town.feedback.work[&who];
    assert!(trip.missed && trip.took > trip.reference + 20.);
    assert_eq!(town.letters[0].quick, 0);
}

#[test]
fn fallback_requires_a_real_trip_and_resets_at_a_new_door() {
    let (mut world, mut town, who, home, work) = commute();
    complaint(&mut town, who);
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    assert!(town.remove_line(&mut world, id));
    let bytes = save(&world, &town);
    let (copy, restored) = load(&bytes).unwrap();
    assert_eq!(save(&copy, &restored), bytes);
    town.bus_starts.get_mut(&who).unwrap().started = world.tick() + 1;
    assert!(load(&save(&world, &town)).is_err());
    town.bus_starts.get_mut(&who).unwrap().started = 0;
    town.bus_starts.get_mut(&who).unwrap().to = home;
    assert!(load(&save(&world, &town)).is_err());
    town.bus_starts.get_mut(&who).unwrap().to = work;
    assert!(town.relocate(world.graph(), home, Vec2::new(95., 12.)));
    assert!(town.bus_starts.is_empty());
    assert_eq!(town.letters[0].quick, 0);
}
