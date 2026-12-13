use super::*;
use serde_json::Value;

fn today(town: &Town, world: &World, line: usize) -> Value {
    town.bus_history(world, town.lines[line].id)
        .last()
        .unwrap()
        .clone()
}

#[test]
fn the_worker_and_page_count_both_waits_and_only_one_journey() {
    let (mut world, mut town, who, home, work) = interchange();
    assert!(town.try_bus(&world, who, home, work));
    let (mut copy, mut worker) = load(&save(&world, &town)).unwrap();
    let mut waits = vec![];
    for _ in 0..ticks(120.) {
        let Place::Bus(before) = town.entities.get::<&Person>(who).unwrap().place else {
            break;
        };
        let tick = world.tick();
        let choices = worker.plan_step(&mut copy);
        assert!(town.follow_step(&mut world, &choices));
        assert!(!town.follow_step(&mut world, &choices));
        if before.bus.is_none()
            && !before.leaving_stop
            && matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.bus.is_some())
        {
            waits.push((tick - before.ready) as f32 * DT);
            (world, town) = load(&save(&world, &town)).unwrap();
        }
        if before.leaving_stop {
            assert_eq!(
                today(&town, &world, 1)["completed"],
                u32::from(town.building(work).unwrap().has_trip)
            );
        }
    }
    assert_eq!(waits.len(), 2);
    assert_eq!(save(&world, &town), save(&copy, &worker));
    for (i, wait) in waits.into_iter().enumerate() {
        let stats = today(&town, &world, i);
        assert_eq!(stats["boarded"], 1);
        assert_eq!(stats["completed"], i);
        assert_eq!(stats["cars"], i);
        assert_eq!(stats["connections"], i);
        assert_eq!(stats["missedConnections"], 0);
        assert!((stats["avgWait"].as_f64().unwrap() - wait as f64).abs() < 0.001);
    }
}

#[test]
fn a_walkable_trip_does_not_replace_a_drive_even_if_walking_later_becomes_unavailable() {
    let (mut world, mut town, who, home, work) = commute();
    town.level = 2;
    assert!(town.walk_time(world.graph(), home, work).is_some());
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.level = 1;
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if town.lines[0].completed > 0 {
            break;
        }
    }
    let stats = today(&town, &world, 0);
    assert_eq!(stats["completed"], 1);
    assert_eq!(stats["cars"], 0);
}

#[test]
fn only_timing_out_at_the_interchange_misses_a_connection() {
    for (delayed, pause) in [(0, false), (1, false), (1, true)] {
        let (mut world, mut town, who, home, work) = interchange();
        town.lines[delayed].next = ticks(160.);
        assert!(town.try_bus(&world, who, home, work));
        let mut interrupted = false;
        for _ in 0..ticks(95.) {
            town.step(&mut world);
            if pause
                && matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.line == 2)
            {
                interrupted = town.pause_line(&mut world, 2, true);
            }
        }
        assert_eq!(interrupted, pause);
        let stats = today(&town, &world, delayed);
        assert_eq!(stats["missed"], u32::from(!pause));
        assert_eq!(stats["missedConnections"], usize::from(!pause) * delayed);
        assert_eq!(stats["connections"], 0);
        assert_eq!(stats["cars"], 0);
        assert_eq!(stats["avgWait"], Value::Null);
        if !pause {
            assert_eq!(stats["pressure"][0]["stop"], delayed);
            assert_eq!(stats["pressure"][0]["missed"], 1);
            assert_eq!(stats["pressure"][0]["missedConnections"], delayed);
        }
    }
}

#[test]
fn a_full_departure_counts_only_ready_riders_going_its_way_and_follows_the_stop() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.lines[0].buses[0].leg = 1;
    let mut person = (*town.entities.get::<&Person>(who).unwrap()).clone();
    for i in 0..20 {
        let Place::Bus(r) = &mut person.place else {
            unreachable!()
        };
        r.start = 1;
        r.ready = if i == 19 { ticks(20.) } else { i };
        r.end = if i == 18 { 0 } else { 2 };
        town.entities.spawn((person.clone(),));
    }
    for _ in 0..ticks(5.) {
        world.step();
    }
    town.lines[0].next = ticks(100.);
    town.dispatch_buses(&mut world);
    let stats = today(&town, &world, 0);
    assert_eq!(stats["departures"], 1);
    assert_eq!(stats["full"], 1);
    assert_eq!(stats["left"], 2);
    assert_eq!(stats["pressure"][0]["stop"], 1);
    assert_eq!(stats["pressure"][0]["left"], 2);
    assert_eq!(stats["boarded"], 16);
    assert!((stats["avgWait"].as_f64().unwrap() - 4.25).abs() < 0.001);
    town.set_line(&mut world, id, route()[1..].to_vec(), 2, 20)
        .unwrap();
    assert_eq!(today(&town, &world, 0)["pressure"][0]["stop"], 0);
    town.set_line(&mut world, id, vec![route()[0], route()[2]], 2, 20)
        .unwrap();
    assert_eq!(today(&town, &world, 0)["pressure"], serde_json::json!([]));
    assert_eq!(today(&town, &world, 0)["full"], 1);
    assert!(town.remove_line(&mut world, id));
    assert!(town.bus_history(&world, id).is_empty());
    assert_eq!(town.set_line(&mut world, 0, route(), 2, 20).unwrap(), id);
    assert_eq!(today(&town, &world, 0)["boarded"], 0);
}

#[test]
fn midnight_splits_a_trip_and_quiet_days_age_out() {
    let (mut world, mut town, who, home, work) = commute();
    while world.tick() < step_at(2, 0.) - ticks(8.) {
        world.step();
    }
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.lines[0].next = step_at(2, 0.) - 1;
    for _ in 0..ticks(70.) {
        town.step(&mut world);
        if town.lines[0].completed > 0 {
            break;
        }
    }
    let status = town.bus_history(&world, 1);
    assert_eq!(status[0]["partial"], true);
    assert_eq!(status[0]["from"], "23:12");
    assert_eq!(status[0]["boarded"], 1);
    assert_eq!(status[0]["completed"], 0);
    assert_eq!(status[1]["day"], 2);
    assert_eq!(status[1]["boarded"], 0);
    assert_eq!(status[1]["completed"], 1);
    town.pause_line(&mut world, 1, true);
    while world.tick() < step_at(10, 0.) {
        world.step();
    }
    let history = town.bus_history(&world, 1);
    assert_eq!(history.len(), 7);
    assert_eq!(history[0]["day"], 4);
    assert_eq!(history[6]["day"], 10);
    assert_eq!(history[0]["partial"], false);
    assert_eq!(history[0]["boarded"], 0);
    assert_eq!(history[0]["avgWait"], Value::Null);
}

#[test]
fn version_18_keeps_totals_but_starts_history_at_load_and_marks_unknown_alternatives() {
    let (mut world, mut town, who, home, work) = interchange();
    while world.tick() < step_at(4, HOUR) {
        world.step();
    }
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.line == 2 && r.bus.is_none())
        {
            break;
        }
    }
    let (mut world, mut town) = load(&earlier_save(&world, &town, 18)).unwrap();
    assert_eq!(town.lines[0].boarded, 1);
    assert_eq!(today(&town, &world, 0)["boarded"], 0);
    assert_eq!(town.bus_history(&world, 1).len(), 1);
    assert_eq!(today(&town, &world, 0)["day"], 4);
    (world, town) = load(&save(&world, &town)).unwrap();
    for _ in 0..ticks(100.) {
        town.step(&mut world);
        if town.lines[1].completed > 0 {
            break;
        }
    }
    let stats = today(&town, &world, 1);
    assert_eq!(stats["completed"], 1);
    assert_eq!(stats["connections"], 1);
    assert_eq!(stats["cars"], Value::Null);
}

#[test]
fn the_last_seat_can_fill_without_leaving_anyone_and_through_riders_keep_their_seats() {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    let person = town.entities.query_one_mut::<&mut Person>(who).unwrap();
    let Place::Bus(r) = &mut person.place else {
        unreachable!()
    };
    r.ready = 0;
    let mut copy = person.clone();
    for _ in 1..SEATS {
        town.entities.spawn((copy.clone(),));
    }
    let Place::Bus(r) = &mut copy.place else {
        unreachable!()
    };
    r.start = 1;
    town.entities.spawn((copy,));
    town.dispatch_buses(&mut world);
    let first = today(&town, &world, 0);
    assert_eq!(first["avgWait"], 0.0);
    assert_eq!(first["full"], 1);
    assert_eq!(first["left"], 0);
    town.lines[0].next = ticks(120.);
    for _ in 0..ticks(40.) {
        town.step(&mut world);
        if town.lines[0].buses[0].leg == 1 && town.lines[0].buses[0].vehicle.is_some() {
            break;
        }
    }
    let middle = today(&town, &world, 0);
    assert_eq!(middle["full"], 2);
    assert_eq!(middle["left"], 1);
    assert_eq!(middle["pressure"][1]["stop"], 1);
    assert_eq!(middle["boarded"], SEATS);
    let (world, town) = load(&save(&world, &town)).unwrap();
    assert_eq!(today(&town, &world, 0), middle);
}
