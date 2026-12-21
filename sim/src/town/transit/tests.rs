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
fn the_shelter_follows_the_kerb_and_disappears_with_the_road() {
    let graph = street();
    let mut town = Town::new();
    let id = town.place_bus_stop(&graph, route()[1]).unwrap();
    let shelters = town.bus_shelters(&graph);
    assert_eq!(shelters[0]["id"], id);
    assert_eq!(shelters[0]["kerb"][1], -LANE_WIDTH);
    assert_eq!(shelters[0]["along"][0], 1.);
    assert!(town.bus_shelters(&Graph::new()).is_empty());
    assert_eq!(town.bus_stops().len(), 1);
}

#[test]
fn bus_lane_accepts_a_stop_at_the_kerb_and_keeps_its_identity() {
    use crate::upgrade::{build_add_lane, plan_lane};
    let mut world = World::new(street());
    let mut town = Town::new();
    let id = town.place_bus_stop(world.graph(), route()[1]).unwrap();
    let plan = plan_lane(
        world.graph(),
        &town,
        Vec2::new(100., 4.),
        Vec2::new(200., 4.),
        6.,
        true,
    )
    .unwrap();
    assert!(build_add_lane(&mut world, &plan));
    let point = town
        .bus_stop(world.graph(), Vec2::new(150., 1.5 * LANE_WIDTH), 1.)
        .unwrap();
    assert!(point.distance(route()[1]) < 0.1);
    let (kerb, _) = town.shelter_preview(world.graph(), point).unwrap();
    assert_eq!(kerb.y, 2. * LANE_WIDTH);
    let shelters = town.bus_shelters(world.graph());
    assert_eq!(shelters[0]["id"], id);
    assert_eq!(shelters[0]["kerb"][1], kerb.y);
}

#[test]
fn bus_lane_serves_a_stop_in_a_short_bay_and_returns_to_the_street() {
    use crate::upgrade::{build_add_lane, plan_lane};
    use crate::vehicle::Route;
    let mut world = World::new(street());
    let mut town = Town::new();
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
    town.set_line(&mut world, 0, route(), 1, 20).unwrap();
    let mut entered = false;
    let mut stopped = false;
    for _ in 0..ticks(90.) {
        town.step(&mut world);
        let bus = &town.lines[0].buses[0];
        if bus.leg == 0
            && let Some(id) = bus.vehicle
        {
            let at = world.entities().get::<&Route>(id).unwrap().edge();
            entered |= world.graph().bus_only(at);
        }
        stopped |= bus.leg == 1 && bus.vehicle.is_none();
        if bus.leg == 2 {
            break;
        }
    }
    assert!(entered, "the bus must reach the stop from the bus lane");
    assert!(stopped);
    assert_eq!(town.lines[0].buses[0].leg, 2);
}

#[test]
fn the_bench_clears_the_driveways_without_moving_the_stop() {
    let graph = street();
    let mut town = Town::new();
    let house = put(&mut town, &graph, 150., -12., Model::SmallResidential);
    let at = town.building(house).unwrap().door.along;
    town.place_bus_stop(&graph, Vec2::new(at, 0.)).unwrap();
    let stop = town.bus_stops();
    assert_eq!(town.bus_shelters(&graph)[0]["kerb"][1], LANE_WIDTH);
    put(&mut town, &graph, at, 12., Model::SmallResidential);
    let shelter = &town.bus_shelters(&graph)[0];
    let (kerb, along) = town.shelter_preview(&graph, Vec2::new(at, 0.)).unwrap();
    assert_eq!(shelter["kerb"], serde_json::json!(kerb.to_array()));
    assert_eq!(shelter["along"], serde_json::json!(along.to_array()));
    assert!((shelter["kerb"][0].as_f64().unwrap() - at as f64).abs() >= 7.);
    assert_eq!(town.bus_stops(), stop);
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
    assert_eq!(town.bus_queues(&world), [0, 0, 0]);
    ride.ready = 0;
    for _ in 0..16 {
        town.entities.spawn((first.clone(),));
    }
    assert_eq!(town.bus_queues(&world), [16, 0, 0]);
    // The original commuter reaches the stop after the other sixteen.
    for _ in 0..ticks(5.) {
        world.step();
    }
    town.dispatch_buses(&mut world);
    let status = &town.bus_lines(&world)[0];
    assert_eq!(status["buses"][0]["load"], 16);
    assert_eq!(status["waiting"][0], 1);
    assert_eq!(town.bus_queues(&world), [1, 0, 0]);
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

// Remove the fields that were added after each fixture's save version.
fn earlier_save(world: &World, town: &Town, version: u32) -> Vec<u8> {
    use crate::save::{Saved, tests::as_version};
    let mut bytes = save(world, town);
    town.strip_fleet(world, &mut bytes, version < 18);
    let mut strip = |data: Vec<u8>, suffix: Vec<u8>| {
        assert!(data.ends_with(&suffix));
        let end = bytes.windows(data.len()).position(|w| w == data).unwrap() + data.len();
        bytes.drain(end - suffix.len()..end);
    };
    for line in &town.lines {
        let mut suffix = vec![];
        if version < 16 {
            line.settings.write(&mut suffix);
        }
        if version < 19 {
            line.history.write(&mut suffix);
        } else {
            // The version 19 fixture starts with a new line and no daily readings.
            line.history.credit.write(&mut suffix);
            line.history.unfunded.write(&mut suffix);
        }
        let mut data = vec![];
        line.schedule.write(&mut suffix);
        line.write(&mut data);
        strip(data, suffix);
    }
    for p in town.entities.query::<&Person>().iter() {
        if let Place::Bus(r) = p.place {
            let mut suffix = vec![];
            if version < 18 {
                r.transfer.write(&mut suffix);
            }
            if version < 19 {
                r.drive_instead.write(&mut suffix);
            }
            let mut data = vec![];
            r.reference.write(&mut suffix);
            r.shopping.write(&mut suffix);
            p.place.write(&mut data);
            strip(data, suffix);
        }
    }
    as_version(&bytes, version)
}

#[test]
fn version_15_lines_keep_their_service_and_gain_default_labels() {
    let (mut world, mut town, _, _, _) = commute();
    town.set_line(&mut world, 0, route(), 2, 20).unwrap();
    town.step(&mut world);
    let (old_world, old) = load(&earlier_save(&world, &town, 15)).unwrap();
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
    let (mut world, mut town, ..) = commute();
    let line = town.set_line(&mut world, 0, route(), 2, 20).unwrap();
    assert!(town.label_line(line, "Market", 2));
    assert!(town.pause_line(&mut world, line, true));
    let expected = save(&world, &town);
    let (world, restored) = load(&earlier_save(&world, &town, 16)).unwrap();
    assert_eq!(restored.lines[0].name(), "Market");
    assert!(restored.lines[0].settings.paused);
    assert_eq!(save(&world, &restored), expected);
}

#[test]
fn stops_belong_to_the_town_and_survive_removing_a_line() {
    let (mut world, mut town, ..) = commute();
    let hub = town.place_bus_stop(world.graph(), route()[1]).unwrap();
    assert!(town.rename_bus_stop(hub, "Market"));
    let a = town
        .set_line(&mut world, 0, route()[..2].to_vec(), 3, 5)
        .unwrap();
    let b = town
        .set_line(&mut world, 0, route()[1..].to_vec(), 3, 5)
        .unwrap();
    assert_eq!(town.stations.len(), 3);
    assert!(!town.remove_bus_stop(hub));
    town.remove_line(&mut world, a);
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    assert_eq!(town.bus_stops()[0]["name"], "Market");
    assert!(!town.remove_bus_stop(hub));
    town.remove_line(&mut world, b);
    assert!(town.remove_bus_stop(hub));
    assert_eq!(town.stations.len(), 2);
}

fn interchange() -> (World, Town, Entity, Entity, Entity) {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route()[..2].to_vec(), 5, 5)
        .unwrap();
    town.set_line(&mut world, 0, vec![route()[2], route()[1]], 5, 5)
        .unwrap();
    (world, town, who, home, work)
}

#[test]
fn a_rider_queues_for_the_second_line_then_completes_one_trip() {
    let (world, mut town, who, home, work) = interchange();
    assert!(town.try_bus(&world, who, home, work));
    let mut queued = false;
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    for _ in 0..ticks(140.) {
        town.step(&mut world);
        assert!(town.driving.is_empty());
        if !queued
            && matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.line == 2 && r.bus.is_none() && !r.leaving_stop)
        {
            assert_eq!(town.lines[0].completed, 0);
            assert!(!town.building(work).unwrap().has_trip);
            (world, town) = load(&save(&world, &town)).unwrap();
            queued = true;
        }
        if town.lines[1].completed > 0 {
            break;
        }
    }
    assert!(queued);
    assert_eq!(town.lines[0].boarded, 1);
    assert_eq!(town.lines[1].boarded, 1);
    assert_eq!(town.lines[0].completed, 0);
    assert_eq!(town.lines[1].completed, 1);
    assert_eq!(town.bus_stops()[1]["transfers"], 1);
    assert!(town.building(work).unwrap().has_trip);
    assert!(town.try_bus(&world, who, work, home));
    for _ in 0..ticks(140.) {
        town.step(&mut world);
        if town.lines[0].completed > 0 {
            break;
        }
    }
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    assert_eq!(town.bus_stops()[1]["transfers"], 2);
}

#[test]
fn a_transfer_needs_the_same_stop_and_two_working_lines() {
    let (mut world, mut town, who, home, work) = interchange();
    town.pause_line(&mut world, 2, true);
    assert!(!town.try_bus(&world, who, home, work));
    town.pause_line(&mut world, 2, false);
    assert!(town.try_bus(&world, who, home, work));
    town.remove_line(&mut world, 2);
    assert!(!matches!(
        town.entities.get::<&Person>(who).unwrap().place,
        Place::Bus(_)
    ));
    assert!(load(&save(&world, &town)).is_ok());
    town.set_line(&mut world, 0, vec![Vec2::new(155., 0.), route()[2]], 5, 5)
        .unwrap();
    assert!(!town.try_bus(&world, who, home, work));
}

#[test]
fn the_preview_counts_connections_once_and_ignores_the_line_being_edited() {
    let (mut world, mut town, ..) = interchange();
    let first = route()[..2].to_vec();
    let plan = town.bus_plan(&world, &first, 1);
    assert_eq!(plan["demand"], 0);
    assert_eq!(plan["connections"], 1);
    assert_eq!(town.bus_plan(&world, &first, 2)["connections"], 0);
    town.pause_line(&mut world, 2, true);
    assert_eq!(town.bus_plan(&world, &first, 1)["connections"], 0);
}

#[test]
fn a_direct_service_wins_when_it_saves_a_wait() {
    let (mut world, mut town, who, home, work) = interchange();
    let id = town
        .set_line(&mut world, 0, vec![route()[0], route()[2]], 6, 5)
        .unwrap();
    assert!(town.try_bus(&world, who, home, work));
    assert!(
        matches!(town.entities.get::<&Person>(who).unwrap().place,Place::Bus(r) if r.line==id && matches!(r.transfer,Transfer::Direct))
    );
}

#[test]
fn version_17_migrates_an_active_ride_and_reuses_coincident_stops() {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.set_line(&mut world, 0, route()[..2].to_vec(), 2, 10)
        .unwrap();
    let (world, loaded) = load(&earlier_save(&world, &town, 17)).unwrap();
    // The old ride has no record of the walking option.
    if let Place::Bus(r) = &mut town
        .entities
        .query_one_mut::<&mut Person>(who)
        .unwrap()
        .place
    {
        r.drive_instead = DriveInstead(None);
    }
    assert_eq!(loaded.stations.len(), 3);
    assert_eq!(save(&world, &loaded), save(&world, &town));
}

#[test]
fn a_missed_connection_does_not_count_as_a_transfer_or_a_completed_ride() {
    let (mut world, mut town, who, home, work) = interchange();
    town.lines[1].next = ticks(160.);
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(140.) {
        town.step(&mut world);
        if town.building(work).unwrap().has_trip {
            break;
        }
    }
    assert!(town.building(work).unwrap().has_trip);
    assert_eq!(town.lines[0].boarded, 1);
    assert_eq!(town.lines[1].missed, 1);
    assert_eq!(town.lines[1].boarded, 0);
    assert_eq!(town.bus_stops()[1]["transfers"], 0);
    assert_eq!(town.lines[0].completed + town.lines[1].completed, 0);
}

#[test]
fn the_draft_compares_whole_commutes_with_the_current_network() {
    let (mut world, mut town, ..) = commute();
    let direct = route();
    let first = &direct[..2];
    let last = &direct[1..];
    let change = |town: &Town, world: &World, stops: &[Vec2], editing: u32| {
        let plan = town.bus_plan(world, stops, editing);
        (
            plan["gained"].as_u64().unwrap(),
            plan["lost"].as_u64().unwrap(),
        )
    };
    assert_eq!(change(&town, &world, &direct, 0), (1, 0));
    let a = town.set_line(&mut world, 0, first.to_vec(), 3, 5).unwrap();
    // Joining two lines gives this worker their first usable connection.
    assert_eq!(change(&town, &world, last, 0), (1, 0));
    let b = town.set_line(&mut world, 0, last.to_vec(), 3, 5).unwrap();
    assert_eq!(change(&town, &world, &direct, 0), (0, 0));
    assert_eq!(change(&town, &world, first, a), (0, 0));
    assert_eq!(change(&town, &world, first, b), (0, 1));
    let backup = town.set_line(&mut world, 0, direct.clone(), 3, 5).unwrap();
    assert_eq!(change(&town, &world, first, b), (0, 0));
    town.pause_line(&mut world, backup, true);
    assert_eq!(change(&town, &world, first, b), (0, 1));
    town.pause_line(&mut world, b, true);
    assert_eq!(change(&town, &world, &direct, 0), (1, 0));
}

mod analytics;
mod arrivals;

mod economy;
mod schedule;

#[test]
fn orbit_bus_path_keeps_the_level_of_each_lane_and_turn() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node_at_level(150., 0., 1);
    let c = graph.add_node_at_level(300., 0., 1);
    let (up, _) = graph.add_road(a, b, 14.);
    let (across, _) = graph.add_road(b, c, 14.);
    let way = Way {
        edges: vec![up, across],
        start: 0.,
        stop: graph.edge(across).length,
    };
    let flat = view::path(&graph, &way, false);
    let orbit = view::path(&graph, &way, true);
    let flat = flat.as_array().unwrap();
    let orbit = orbit.as_array().unwrap();
    assert_eq!(flat.len(), orbit.len());
    for (p, q) in flat.iter().zip(orbit) {
        assert_eq!(p.as_array().unwrap(), &q.as_array().unwrap()[..2]);
    }
    assert_eq!(orbit[0][2], 0.);
    assert_eq!(orbit.last().unwrap()[2], 1.);
}

mod commutes;
mod shopping;
