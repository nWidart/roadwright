use super::*;
use crate::controls::Sign;

#[test]
fn platoon_follows_across_edges_without_overlap() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (150.0, 0.0), (300.0, 0.0), (450.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 13.9);
    let mut world = World::new(graph);

    let mut spawned = 0;
    let mut arrived = 0;
    while world.time() < 300.0 {
        if world.time() < 120.0 && world.spawn(route.clone()).is_ok() {
            spawned += 1;
        }
        world.step();
        arrived += world.arrivals().len();

        assert_no_overlap_within_edges(&world);
        // One stream, so the first vehicle on an edge also must not
        // overlap the last one on the next edge.
        for (edge_index, queue) in world.queues.iter().enumerate() {
            if !queue.is_empty()
                && let Some(leader) = world.traffic().leader(EdgeId(edge_index as u32), 0)
            {
                assert!(leader.gap > 0.0, "overlap across a junction");
            }
        }
    }
    assert!(spawned > 20, "only {spawned} vehicles fitted on the street");
    assert_eq!(arrived, spawned);
}

#[test]
fn merging_streams_never_overlap_and_all_arrive() {
    // Two equal branches meet at one node, so vehicles reach it together.
    let mut graph = Graph::new();
    let (upper, upper_route) = street(&mut graph, &[(0.0, 100.0), (200.0, 0.0)], 13.9);
    let lower_start = graph.add_node(0.0, -100.0);
    let end = graph.add_node(500.0, 0.0);
    let lower_in = graph.add_edge(lower_start, upper[1], 13.9);
    let out = graph.add_edge(upper[1], end, 13.9);
    let upper_route = vec![upper_route[0], out];
    let lower_route = vec![lower_in, out];
    let mut world = World::new(graph);

    let mut spawned = 0;
    let mut arrived = 0;
    while world.time() < 600.0 {
        if world.time() < 120.0 {
            spawned += world.spawn(upper_route.clone()).is_ok() as usize;
            spawned += world.spawn(lower_route.clone()).is_ok() as usize;
        }
        world.step();
        arrived += world.arrivals().len();
        assert_no_overlap_within_edges(&world);
    }
    assert!(spawned > 40, "only {spawned} vehicles spawned");
    assert_eq!(arrived, spawned);
}

#[test]
fn spawn_rejects_bad_routes_and_occupied_starts() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)], 10.0);
    let mut world = World::new(graph);

    assert_eq!(world.spawn(Vec::new()), Err(SpawnError::InvalidRoute));
    assert_eq!(
        world.spawn(vec![route[1], route[0]]),
        Err(SpawnError::InvalidRoute)
    );
    assert_eq!(world.spawn(vec![EdgeId(99)]), Err(SpawnError::InvalidRoute));

    assert!(world.spawn(route.clone()).is_ok());
    assert_eq!(world.spawn(route), Err(SpawnError::Blocked));
}

#[test]
fn crossing_and_turning_streams_take_turns() {
    let roads = crossroads([10.0; 4]);
    // Two straight streams that cross, and two that turn left across them.
    let routes = [
        roads.route(WEST, EAST),
        roads.route(NORTH, SOUTH),
        roads.route(EAST, SOUTH),
        roads.route(SOUTH, WEST),
    ];
    let mut world = World::new(roads.graph);

    let mut spawned = 0;
    let mut arrived = 0;
    let mut hardest_braking: f32 = 0.0;
    while world.time() < 120.0 {
        for route in &routes {
            spawned += world.spawn(route.clone()).is_ok() as usize;
        }
        let (travel_times, braking) = run_for(&mut world, DT);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);
    }
    let (travel_times, braking) = run_for(&mut world, 780.0);
    arrived += travel_times.len();
    hardest_braking = hardest_braking.max(braking);

    assert!(spawned > 100, "only {spawned} vehicles spawned");
    assert_eq!(arrived, spawned);
    assert!(
        hardest_braking < FULL_BRAKING,
        "braked at {hardest_braking} m/s²"
    );
}

#[test]
fn four_drivers_arriving_together_do_not_wait_for_ever() {
    // Equal roads: each driver has someone on the right to give way to.
    let roads = crossroads([10.0; 4]);
    let routes = [
        roads.route(WEST, EAST),
        roads.route(NORTH, SOUTH),
        roads.route(EAST, WEST),
        roads.route(SOUTH, NORTH),
    ];
    let mut world = World::new(roads.graph);
    for route in routes {
        world.spawn(route).unwrap();
    }

    let (travel_times, hardest_braking) = run_for(&mut world, 120.0);
    assert_eq!(travel_times.len(), 4, "arrived after: {travel_times:?}");
    // Nobody had to do more than brake gently for the stop line.
    assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
}

/// At a crossroads of equal roads, a driver from the west turning left
/// and one from the south going straight on both stand for a stream
/// from the east: the one from the south has it on their right. The one
/// from the west comes to a stand first, the one from the south
/// `seconds_later`. Whether the one from the south, who has the right of
/// way over the one from the west, goes first once the stream has gone.
fn the_driver_from_the_right_goes_first(seconds_later: f32) -> bool {
    let roads = crossroads([10.0; 4]);
    let (left, right) = (roads.go(WEST, NORTH), roads.go(SOUTH, NORTH));
    assert!(junction::gives_way(&roads.graph, left, right));
    let stream = roads.route(EAST, WEST);
    let mut world = World::new(roads.graph.clone());
    let line = |entry: EdgeId| roads.graph.edge(entry).lane_end();
    let stream_for = |world: &mut World, seconds: f32| {
        for _ in 0..(seconds / 2.5).round() as u32 {
            let _ = world.spawn(stream.clone());
            run_for(world, 2.5);
        }
    };
    stream_for(&mut world, 25.0);
    let on_the_left = put(
        &mut world,
        roads.route(WEST, NORTH),
        line(left.entry) - 1.0,
        0.0,
    );
    // The one from the south comes from 30 m back at 8 m/s, and stands
    // about 5 s later.
    stream_for(&mut world, seconds_later - 5.0);
    let on_the_right = put(
        &mut world,
        roads.route(SOUTH, NORTH),
        line(right.entry) - 30.0,
        8.0,
    );
    stream_for(&mut world, 10.0);
    for id in [on_the_left, on_the_right] {
        let give_way = *world.entities.get::<&GiveWay>(id).unwrap();
        assert!(give_way.waiting_since.is_some(), "{id:?} is not waiting");
    }

    let in_the_junction = |world: &World, id: Entity, entry: EdgeId| {
        edge_of(world, id) != Some(entry)
            || world.entities.get::<&Motion>(id).unwrap().pos > line(entry)
    };
    for _ in 0..(60.0 / DT) as u32 {
        run_for(&mut world, DT);
        if in_the_junction(&world, on_the_right, right.entry) {
            return !in_the_junction(&world, on_the_left, left.entry);
        }
        if in_the_junction(&world, on_the_left, left.entry) {
            return false;
        }
    }
    panic!("nobody went");
}

#[test]
fn a_driver_from_the_right_goes_first_though_one_on_the_left_stopped_earlier() {
    // Art. 12.3.1: a driver gives way to the one coming from their right,
    // and keeps giving way after they have stopped. Nobody goes first
    // for having stopped first.
    assert!(the_driver_from_the_right_goes_first(10.0));
}

#[test]
fn a_driver_who_has_stood_far_longer_is_let_go_by_one_from_the_right() {
    // As a driver with the right of way (art. 12.3.1) may wave through
    // one who has waited long, so that a steady queue from the right
    // does not hold them for ever.
    assert!(!the_driver_from_the_right_goes_first(
        10.0 + LET_GO_AFTER + 10.0
    ));
}

#[test]
fn letting_go_one_who_has_stood_far_longer_does_not_close_a_circle() {
    // At a crossroads of equal roads: one from the east turning left to
    // the south has stood longest, one from the north going on to the
    // south less long, and one from the west going on to the east less
    // long again. By art. 12.3.1 the one from the east gives way to the
    // one from the north, who gives way to the one from the west. The
    // one from the west would wave through the one from the east, who
    // has stood far longer than they have, but that one waits for them
    // through the one from the north: so they go by the rules. The
    // other two have not stood far longer than each other.
    let roads = crossroads([10.0; 4]);
    let mut world = World::new(roads.graph.clone());
    run_for(&mut world, 60.0);
    let drivers = [
        (roads.route(EAST, SOUTH), 1.5 * LET_GO_AFTER),
        (roads.route(NORTH, SOUTH), 0.75 * LET_GO_AFTER),
        (roads.route(WEST, EAST), 0.0),
    ]
    .map(|(route, stood)| {
        let entry = route[0];
        let line = roads.graph.edge(entry).lane_end() - STOP_MARGIN;
        let id = put(&mut world, route, line, 0.0);
        let since = world.tick - (stood / DT) as u64;
        *world.entities.query_one_mut::<&mut GiveWay>(id).unwrap() = GiveWay {
            hold: Hold::AtLine,
            waiting_since: Some(since),
            stuck_since: None,
            stopped: true,
        };
        (id, entry, line)
    });
    run_for(&mut world, 10.0);
    let gone = drivers.iter().filter(|&&(id, entry, line)| {
        edge_of(&world, id) != Some(entry)
            || world.entities.get::<&Motion>(id).unwrap().pos > line + 1.0
    });
    assert!(gone.count() > 0, "nobody went");
}

#[test]
fn side_street_does_not_slow_the_main_road() {
    let main_road_times = |with_side_street: bool| {
        // The faster road crosses the street: a priority road.
        let roads = crossroads([14.0, 8.0, 14.0, 8.0]);
        let (main, side) = (roads.route(WEST, EAST), roads.route(SOUTH, NORTH));
        let mut world = World::new(roads.graph);
        world.sign_every_junction();
        let mut main_ids = Vec::new();
        let mut times = Vec::new();
        let mut side_arrived = 0;
        while world.time() < 600.0 {
            if world.time() < 120.0 {
                // Every 6 s: gaps long enough for the side street to use.
                if world.tick.is_multiple_of(60) {
                    main_ids.push(world.spawn(main.clone()).unwrap());
                }
                if with_side_street {
                    let _ = world.spawn(side.clone());
                }
            }
            run_for(&mut world, DT);
            for arrival in world.arrivals() {
                // The main road takes about 30 s end to end, the side street 50 s or more.
                if arrival.travel_time < 40.0 {
                    times.push(arrival.travel_time);
                } else {
                    side_arrived += 1;
                }
            }
        }
        assert_eq!(world.vehicle_count(), 0, "vehicles left on the road");
        (times, main_ids.len(), side_arrived)
    };

    let (alone, main_count, _) = main_road_times(false);
    let (shared, _, side_arrived) = main_road_times(true);
    assert_eq!(alone.len(), main_count);
    assert!(side_arrived > 10, "only {side_arrived} got across");
    assert_eq!(shared, alone);
}

#[test]
fn demo_town_traffic_flows_without_emergency_stops() {
    let mut world = World::new(maps::demo());
    let mut spawned = 0;
    let mut arrived = 0;
    let mut hardest_braking: f32 = 0.0;
    for trip in 0..1200 {
        let (from, to) = maps::demo_trip(trip);
        let graph = world.graph();
        let route = shortest_route(graph, from, to, |edge| graph.free_flow_time(edge)).unwrap();
        spawned += world.spawn(route).is_ok() as usize;
        let (travel_times, braking) = run_for(&mut world, 0.5);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);
    }
    let (travel_times, braking) = run_for(&mut world, 300.0);
    arrived += travel_times.len();
    hardest_braking = hardest_braking.max(braking);

    eprintln!("demo: {spawned} spawned, {arrived} arrived, hardest braking {hardest_braking}");
    assert!(spawned > 900, "only {spawned} trips could start");
    assert_eq!(arrived, spawned);
    assert!(
        hardest_braking < FULL_BRAKING,
        "braked at {hardest_braking} m/s²"
    );
}

/// The eastbound driver waits for room. Open the way when the
/// southbound driver on their left is `release_at` metres out.
fn room_opens_on_the_right(release_at: f32) -> (bool, u32) {
    let (mut world, roads, queue, blocked) = crossroads_blocked_to_the_east([13.9; 4]);
    let line = roads.graph.edge(roads.into[WEST]).lane_end();
    let right = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.);
    run_for(&mut world, DT);
    assert_eq!(
        world.entities.get::<&GiveWay>(right).unwrap().hold,
        Hold::AtLine
    );
    let left = put(&mut world, roads.route(NORTH, SOUTH), line - 80., 13.9);
    let mut hardest = 0f32;
    while line - world.entities.get::<&Motion>(left).unwrap().pos > release_at {
        stand(&mut world, queue, blocked);
        hardest = hardest.max(run_for(&mut world, DT).1);
        assert!(world.time() < 30.);
    }
    stand(&mut world, queue, blocked + 80.);
    loop {
        hardest = hardest.max(run_for(&mut world, DT).1);
        assert!(world.time() < 40.);
        let entered = |id| world.entities.get::<&Motion>(id).unwrap().pos > line;
        if entered(left) || entered(right) {
            let right_first = entered(right);
            assert!(
                hardest <= world.params.comfort_decel + 0.01,
                "braked at {hardest} on approach"
            );
            let (arrivals, braking) = run_for(&mut world, 60.);
            assert_eq!(arrivals.len(), 3);
            assert!(
                braking <= HARD_BRAKING + 0.01,
                "braked at {braking} while clearing"
            );
            assert_eq!(world.junction_entries, 2);
            return (right_first, world.priority_overrides);
        }
    }
}

#[test]
fn a_driver_from_the_left_does_not_take_the_right_of_way_from_one_who_holds_back() {
    for distance in [55., 50., 45., 40., 35., 30., 25., 20., 15., 10.] {
        assert_eq!(room_opens_on_the_right(distance), (true, 0), "{distance} m");
    }
}

#[test]
fn a_driver_too_close_to_stop_still_goes_first_and_counts_once() {
    for distance in [5., 1.] {
        assert_eq!(
            room_opens_on_the_right(distance),
            (false, 1),
            "{distance} m"
        );
    }
}

#[test]
fn a_driver_with_priority_does_not_slow_for_one_waiting_for_room_on_the_left() {
    let (mut world, roads, queue, blocked) = crossroads_blocked_to_the_east([13.9; 4]);
    let line = roads.graph.edge(roads.into[WEST]).lane_end();
    put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.);
    run_for(&mut world, DT);
    let right = put(&mut world, roads.route(SOUTH, NORTH), line - 80., 13.9);
    let braking = braking_of(&mut world, right, 7., Some((queue, blocked)));
    assert!(braking < 0.01, "braked at {braking}");
    assert_eq!(world.junction_entries, 1);
    assert_eq!(world.priority_overrides, 0);
}

#[test]
fn a_rolling_u_turn_waits_for_the_rear_of_a_fast_car_to_clear_the_exit() {
    let c = crossroads([14.; 4]);
    let (entry, exit) = (c.into[WEST], c.out[WEST]);
    let mut world = World::new(c.graph);
    let at = world.graph.edge(entry).lane_end() - 0.3;
    let leaving = world.graph.edge(exit).lane_start() + 0.4;
    put(&mut world, vec![exit], leaving, 13.);
    let car = put(&mut world, vec![entry, exit], at, 0.75);
    world.step();
    assert!(
        world.hardest_braking() <= HARD_BRAKING + 0.01,
        "braked at {}",
        world.hardest_braking()
    );
    run_for(&mut world, 90.);
    assert!(!world.entities.contains(car));
}

#[test]
fn a_driver_keeps_slowing_when_the_queue_on_the_right_starts_moving() {
    let (mut world, roads, _, _) = crossroads_blocked_to_the_east([13.9; 4]);
    let line = roads.graph.edge(roads.into[WEST]).lane_end();
    let right = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.);
    // The queue starts moving. It takes about a second to pick up
    // enough speed for the driver on the right to go.
    run_for(&mut world, DT);
    let left = put(&mut world, roads.route(NORTH, SOUTH), line - 10., 4.2);
    let (_, braking) = run_for(&mut world, 2.5);
    assert!(world.entities.get::<&Motion>(right).unwrap().pos > line);
    assert!(world.entities.get::<&Motion>(left).unwrap().pos < line);
    assert!(
        braking <= world.params.comfort_decel + 0.01,
        "braked at {braking}"
    );
    let (arrivals, braking) = run_for(&mut world, 60.);
    assert_eq!(arrivals.len(), 3);
    assert!(braking <= HARD_BRAKING + 0.01);
    assert_eq!(world.entries_without_room(), 0);
    assert_eq!(world.priority_overrides, 0);
}

#[test]
fn a_steady_stream_turning_from_the_right_leaves_a_gap_on_equal_roads() {
    for signed in [true, false] {
        let c = crossroads([14.; 4]);
        let mut world = World::new(c.graph.clone());
        let east = c.graph.edge(c.into[EAST]);
        if signed {
            world
                .controls_mut()
                .set_sign(east.to, east.segment, Some(Sign::Yield));
        }
        let stream = c.route(NORTH, WEST);
        let feed = |world: &mut World, cars: usize| {
            for _ in 0..cars {
                let _ = world.spawn(stream.clone());
                let (_, braking) = run_for(world, 3.);
                assert!(braking <= HARD_BRAKING + 0.01, "braked at {braking}");
            }
        };
        feed(&mut world, 10);
        let waiting = put(
            &mut world,
            c.route(EAST, WEST),
            east.lane_end() - STOP_MARGIN,
            0.,
        );
        feed(&mut world, 5);
        assert_eq!(edge_of(&world, waiting), Some(c.into[EAST]));
        feed(&mut world, 6);
        let expected = if signed { c.into[EAST] } else { c.out[WEST] };
        assert_eq!(edge_of(&world, waiting), Some(expected), "signed={signed}");
        assert_eq!(world.entries_without_room(), 0);
        assert_eq!(world.priority_overrides, 0);
    }
}

/// A right turn at a yield sign, with a car on the main road due
/// at the junction in `gap` seconds.
fn right_turn_into_gap(gap: f32, queued: bool) -> (World, Crossroads, Entity) {
    let c = crossroads([14.; 4]);
    let mut world = World::new(c.graph.clone());
    if queued {
        // Enough room to leave the box, but not to pull 15 m clear.
        let exit = c.out[SOUTH];
        let rear = c.graph.edge(exit).lane_start() + MERGE_CLEARANCE - 1.;
        put(&mut world, vec![exit], rear + VEHICLE_LENGTH, 0.);
    }
    let west = c.graph.edge(c.into[WEST]);
    world
        .controls_mut()
        .set_sign(west.to, west.segment, Some(Sign::Yield));
    let turning = put(
        &mut world,
        c.route(WEST, SOUTH),
        west.lane_end() - STOP_MARGIN,
        0.,
    );
    let north = c.graph.edge(c.into[NORTH]);
    put(
        &mut world,
        c.route(NORTH, SOUTH),
        north.lane_end() - gap * 14.,
        14.,
    );
    (world, c, turning)
}

#[test]
fn a_right_turner_can_pick_up_speed_after_the_turn_to_merge() {
    for (gap, class, goes) in [
        (6., VehicleClass::Car, false),
        (8., VehicleClass::Truck, false),
        (8., VehicleClass::Car, true),
    ] {
        let (mut world, c, turning) = right_turn_into_gap(gap, false);
        world.entities.get::<&mut Motion>(turning).unwrap().class = class;
        assert_eq!(
            world.traffic().decide(c.into[WEST], 0).hold == Hold::Goes,
            goes,
            "{class:?} with {gap}s"
        );
        let (_, braking) = run_for(&mut world, gap - SAFETY_TIME);
        let clear = edge_of(&world, turning) == Some(c.out[SOUTH])
            && world.entities.get::<&Motion>(turning).unwrap().pos
                >= c.graph.edge(c.out[SOUTH]).lane_start() + MERGE_CLEARANCE;
        assert_eq!(clear, goes, "gap {gap}");
        assert!(braking <= HARD_BRAKING + 0.01);
        let (arrivals, braking) = run_for(&mut world, 60.);
        assert_eq!(arrivals.len(), 2);
        assert!(braking <= HARD_BRAKING + 0.01);
    }
}

#[test]
fn a_turner_does_not_count_on_accelerating_into_a_queue() {
    let (world, c, _) = right_turn_into_gap(8., true);
    let exit = c.out[SOUTH];
    assert!(
        world
            .traffic()
            .room_to_leave(c.into[WEST], exit, SURE_TO_CLOSE_UP, None)
    );
    assert_eq!(world.traffic().decide(c.into[WEST], 0).hold, Hold::AtLine);
}

#[test]
fn a_truck_on_a_side_street_cannot_approach_at_car_speed() {
    let c = crossroads([14.; 4]);
    let mut world = World::new(c.graph.clone());
    let lane = c.into[NORTH];
    let edge = c.graph.edge(lane);
    let id = put(
        &mut world,
        c.route(NORTH, SOUTH),
        edge.lane_end() - 100.,
        10.,
    );
    world.entities.get::<&mut Motion>(id).unwrap().class = VehicleClass::Truck;
    let traffic = world.traffic();
    assert!(!traffic.approaching(edge.to, 8., |other| other.id == id));
    assert!(traffic.approaching(edge.to, 10., |other| other.id == id));
}
