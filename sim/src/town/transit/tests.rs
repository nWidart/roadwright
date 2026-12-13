use super::*;
use crate::save::{load, save};
use crate::town::tests::{put, street};

fn route() -> Vec<Vec2> {
    vec![Vec2::new(40., 0.), Vec2::new(150., 0.), Vec2::new(260., 0.)]
}

fn commute() -> (World, Town, Entity, Entity, Entity) {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., 12., Model::SmallResidential);
    let work = put(&mut town, &graph, 260., -12., Model::SmallOffice);
    town.settle(&graph, 1);
    town.set_deck_enabled(true);
    let who = town.residents(home)[0];
    (World::new(graph), town, who, home, work)
}

#[test]
fn a_bus_takes_a_worker_through_a_middle_stop_and_back_without_a_car() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    let mut saw_bus = false;
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        assert!(town.driving.is_empty());
        if !saw_bus && town.lines[0].boarded > 0 {
            saw_bus = true;
            let bytes = save(&world, &town);
            (world, town) = load(&bytes).unwrap();
            assert_eq!(save(&world, &town), bytes);
        }
        if town.lines[0].completed > 0 {
            break;
        }
    }
    assert!(saw_bus);
    assert_eq!(town.lines[0].completed, 1);
    assert!(
        matches!(town.entities.get::<&Person>(who).unwrap().place, Place::At(at) if at == work)
    );
    assert!(town.building(work).unwrap().has_trip);
    assert!(town.try_bus(&world, who, work, home));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if town.lines[0].completed == 2 {
            break;
        }
    }
    assert_eq!(town.lines[0].completed, 2);
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    assert!(town.remove_line(&mut world, id));
    assert_eq!(world.vehicle_count(), 0);
}

#[test]
fn no_service_for_a_duplicate_stop_broken_return_or_a_long_walk() {
    let (mut world, mut town, who, home, work) = commute();
    let add = |t: &mut Town, w: &mut World, stops| t.set_line(w, 0, stops, 2, 10);
    assert!(add(&mut town, &mut world, vec![route()[0]; 2]).is_err());
    assert!(add(&mut town, &mut world, vec![route()[0], Vec2::splat(900.)]).is_err());
    add(&mut town, &mut world, route()[1..].to_vec()).unwrap();
    assert!(!town.try_bus(&world, who, home, work));
    assert_eq!(town.lines.len(), 1);
}

#[test]
fn removing_a_line_does_not_finish_a_trip_or_strand_the_rider() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(45.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    assert_eq!(town.lines[0].boarded, 1);
    town.remove_line(&mut world, id);
    assert!(!town.building(work).unwrap().has_trip);
    for _ in 0..ticks(55.) {
        town.step(&mut world);
    }
    assert!(town.building(work).unwrap().has_trip);
}

#[test]
fn the_first_sixteen_take_the_seats_and_the_last_waits() {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    let mut first = (*town.entities.get::<&Person>(who).unwrap()).clone();
    let Place::Bus(ref mut ride) = first.place else {
        unreachable!()
    };
    ride.ready = 0;
    for _ in 0..16 {
        town.entities.spawn((first.clone(),));
    }
    // The original commuter reaches the stop after the other sixteen.
    for _ in 0..ticks(5.) {
        world.step();
    }
    town.dispatch_buses(&mut world);
    let status = &town.bus_lines(&world)[0];
    assert_eq!(status["buses"][0]["load"], 16);
    assert_eq!(status["waiting"][0], 1);
    assert!(
        matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.bus.is_none())
    );
}

#[test]
fn a_long_wait_at_the_stop_sends_the_commuter_by_car_once() {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.lines[0].next = ticks(120.);
    for _ in 0..ticks(90.) {
        town.step(&mut world);
        if town.building(work).unwrap().has_trip {
            break;
        }
    }
    assert_eq!(town.lines[0].missed, 1);
    assert_eq!(town.lines[0].boarded, 0);
    assert!(town.building(work).unwrap().has_trip);
}

#[test]
fn a_version_14_town_opens_without_lines_and_keeps_its_people() {
    use crate::save::tests::{as_version, before_buses};
    let (world, town, who, home, _) = commute();
    let bytes = as_version(&before_buses(&world, &town), 14);
    let (loaded, old) = load(&bytes).unwrap();
    assert_eq!(old.residents(home), vec![who]);
    assert!(old.lines.is_empty());
    assert_eq!(save(&loaded, &old), save(&world, &town));
}

#[test]
fn buses_spread_out_when_a_round_trip_takes_longer_than_the_timetable() {
    let (mut world, mut town, ..) = commute();
    town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    town.dispatch_buses(&mut world);
    assert!(town.lines[0].next > ticks(10.));
}

#[test]
fn managing_a_line_preserves_the_trip_until_service_is_stopped() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(45.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    let before = town.bus_lines(&world);
    assert_eq!(before[0]["boarded"], 1);
    assert!(town.label_line(id, "  École  ", 3));
    let after = town.bus_lines(&world);
    assert_eq!(after[0]["name"], "École");
    assert_eq!(after[0]["buses"], before[0]["buses"]);
    assert!(town.pause_line(&mut world, id, true));
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(town.lines[0].completed, 0);
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    assert_eq!(town.bus_lines(&world)[0]["colour"], 3);
    assert_eq!(town.bus_lines(&world)[0]["name"], "École");
    assert!(!town.try_bus(&world, who, home, work));
    town.dispatch_buses(&mut world);
    assert_eq!(world.vehicle_count(), 0);
    assert!(town.pause_line(&mut world, id, false));
    town.dispatch_buses(&mut world);
    assert_eq!(world.vehicle_count(), 1);
    assert_eq!(town.lines[0].boarded, 1);
}

#[test]
fn version_15_lines_keep_their_service_and_gain_default_labels() {
    use crate::save::{Saved, tests::as_version};
    let (mut world, mut town, _, _, _) = commute();
    town.set_line(&mut world, 0, route(), 2, 20).unwrap();
    town.step(&mut world);
    let mut bytes = save(&world, &town);
    // In v15 a line ended with the number of people who gave up waiting.
    let mut line = Vec::new();
    town.lines[0].write(&mut line);
    let start = bytes.windows(line.len()).position(|w| w == line).unwrap();
    let end = start + line.len();
    bytes.drain(end - 3..end);
    let (old_world, old) = load(&as_version(&bytes, 15)).unwrap();
    let status = &old.bus_lines(&old_world)[0];
    assert_eq!(status["name"], "Line 1");
    assert_eq!(status["paused"], false);
    assert_eq!(status["interval"], 20);
    assert_eq!(status["buses"][0]["moving"], true);
}

#[test]
fn pausing_a_line_lets_people_finish_walking_from_their_stop() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.leaving_stop)
        {
            town.pause_line(&mut world, id, true);
            break;
        }
    }
    assert!(town.lines[0].settings.paused);
    for _ in 0..ticks(5.) {
        town.step(&mut world);
    }
    assert_eq!(town.lines[0].completed, 1);
}

#[test]
fn version_16_towns_keep_named_paused_lines() {
    use crate::save::tests::as_version;
    let (mut world, mut town, ..) = commute();
    let line = town.set_line(&mut world, 0, route(), 2, 20).unwrap();
    assert!(town.label_line(line, "Market", 2));
    assert!(town.pause_line(&mut world, line, true));
    // With no walkers or vehicles waiting to pull out, the body is unchanged.
    let bytes = save(&world, &town);
    let (world, restored) = load(&as_version(&bytes, 16)).unwrap();
    assert_eq!(restored.lines[0].name(), "Market");
    assert!(restored.lines[0].settings.paused);
    assert_eq!(save(&world, &restored), bytes);
}
