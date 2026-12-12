use super::*;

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
