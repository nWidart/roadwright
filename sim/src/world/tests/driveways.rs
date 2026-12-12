use super::*;

#[test]
fn drivers_slow_in_good_time_for_a_turn() {
    let roads = crossroads([14.0; 4]);
    // Driving east, then right into the street to the south.
    let route = roads.route(WEST, SOUTH);
    let turn_speed = roads.graph.turn(route[0], route[1]).unwrap().speed;
    let lane_end = roads.graph.edge(route[0]).lane_end();
    assert!((3.0..4.0).contains(&turn_speed), "{turn_speed} m/s");
    let mut world = World::new(roads.graph);
    let id = world.spawn(route).unwrap();

    let (mut fastest, mut fastest_in_turn, mut hardest_braking) = (0.0f32, 0.0f32, 0.0f32);
    let mut speed_after_turn = 0.0;
    while world.entities.contains(id) && world.time() < 200.0 {
        world.step();
        hardest_braking = hardest_braking.max(world.hardest_braking());
        let Ok((route, motion)) = world.entities.query_one_mut::<(&Route, &Motion)>(id) else {
            break;
        };
        fastest = fastest.max(motion.speed);
        if route.leg == 0 && motion.pos > lane_end {
            fastest_in_turn = fastest_in_turn.max(motion.speed);
        } else if route.leg == 1 {
            speed_after_turn = motion.speed;
        }
    }
    assert!(!world.entities.contains(id), "never arrived");
    // Up to speed on the way in, slow round the corner, and away again.
    assert!(fastest > 13.0, "only reached {fastest} m/s");
    assert!(
        fastest_in_turn > 2.5,
        "crawled round at {fastest_in_turn} m/s"
    );
    assert!(
        fastest_in_turn <= 1.05 * turn_speed,
        "{fastest_in_turn} m/s in the turn"
    );
    assert!(speed_after_turn > 13.0, "left at {speed_after_turn} m/s");
    assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
}

#[test]
fn drivers_slow_in_good_time_for_a_bend_and_a_lower_limit() {
    // A fast road east, a 40 m radius bend to the south, then a slow street.
    let mut graph = Graph::new();
    let nodes: Vec<NodeId> = [(0.0, 0.0), (300.0, 0.0), (340.0, 40.0), (340.0, 300.0)]
        .iter()
        .map(|&(x, y)| graph.add_node(x, y))
        .collect();
    let pos = |node: usize| graph.node(nodes[node]).pos;
    let bend = crate::curve::Bezier::around(pos(1), Vec2::new(340.0, 0.0), pos(2));
    let bend = graph.add_segment(nodes[1], nodes[2], bend, 20.0, false);
    let route = vec![
        graph.add_edge(nodes[0], nodes[1], 20.0),
        graph.segment(bend).forward[0],
        graph.add_edge(nodes[2], nodes[3], 8.0),
    ];
    let bends = &graph.edge(route[1]).bends;
    let bend_speed = bends
        .iter()
        .map(|bend| bend.speed)
        .fold(f32::INFINITY, f32::min);
    assert!((10.0..12.0).contains(&bend_speed), "{bend_speed} m/s");
    let mut world = World::new(graph);
    let id = world.spawn(route).unwrap();

    let mut fastest = [0.0f32; 3];
    let mut hardest_braking: f32 = 0.0;
    while world.entities.contains(id) && world.time() < 200.0 {
        world.step();
        hardest_braking = hardest_braking.max(world.hardest_braking());
        if let Ok((route, motion)) = world.entities.query_one_mut::<(&Route, &Motion)>(id) {
            fastest[route.leg] = fastest[route.leg].max(motion.speed);
        }
    }
    assert!(!world.entities.contains(id), "never arrived");
    assert!(fastest[0] > 17.0, "only reached {} m/s", fastest[0]);
    assert!(
        fastest[1] <= 1.05 * bend_speed,
        "{} m/s in the bend",
        fastest[1]
    );
    assert!(
        fastest[2] <= 1.05 * 8.0,
        "{} m/s on the slow street",
        fastest[2]
    );
    assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
}

#[test]
fn the_clear_brush_takes_only_the_vehicles_under_it() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (600.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 10.0);
    let mut world = World::new(graph);
    let near = world.spawn(route.clone()).unwrap();
    let far = world.spawn(route[2..].to_vec()).unwrap();
    let stroke = [Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0)];

    assert_eq!(world.traffic_under(&stroke, 18.0).len(), 1);
    assert_eq!(world.clear_traffic_under(&stroke, 18.0), 1);
    assert!(!world.entities.contains(near));
    assert!(world.entities.contains(far));
    assert_eq!(world.vehicle_count(), 1);
    // The one left drives on as before.
    for _ in 0..100 {
        world.step();
    }
    assert!(world.entities.contains(far));
}

#[test]
fn a_trip_between_doors_pulls_out_and_pulls_in_part_way_along() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (600.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 10.0);
    let mut world = World::new(graph);
    let way = Way {
        edges: route.clone(),
        start: 120.0,
        stop: 80.0,
    };
    let id = world.spawn_way(way, 0.0).unwrap();
    let motion = *world.entities.get::<&Motion>(id).unwrap();
    assert_eq!((motion.pos, motion.speed), (120.0, 0.0));

    let (mut arrival, mut last_speed) = (None, 0.0);
    let mut hardest_braking: f32 = 0.0;
    while arrival.is_none() && world.time() < 120.0 {
        if let Ok(motion) = world.entities.get::<&Motion>(id) {
            last_speed = motion.speed;
        }
        world.step();
        hardest_braking = hardest_braking.max(world.hardest_braking());
        arrival = world.arrivals().first().cloned();
    }
    let arrival = arrival.expect("vehicle never arrived");
    // 80 m, 200 m and 80 m at 10 m/s is 36 s; starting and stopping cost more.
    assert!(
        (38.0..50.0).contains(&arrival.travel_time),
        "took {} s",
        arrival.travel_time
    );
    assert!(
        (last_speed - PARKING_SPEED).abs() < 0.3,
        "pulled in at {last_speed} m/s"
    );
    assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
    // The first edge driven from part-way along, the last to part-way.
    let legs = &arrival.legs;
    assert_eq!(legs.iter().map(|leg| leg.edge).collect::<Vec<_>>(), route);
    assert!((legs[0].share - 0.4).abs() < 1e-3 && legs[1].share == 1.0);
    assert!((legs[2].share - 0.4).abs() < 0.01, "{}", legs[2].share);
    assert!(
        (19.0..22.0).contains(&legs[1].seconds),
        "{} s",
        legs[1].seconds
    );
}

#[test]
fn drivers_pull_out_into_gaps_and_pull_in_from_the_middle_of_a_stream() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 13.9);
    let mut world = World::new(graph);
    // Trips from a door on the first block to one on the second, among
    // traffic that drives straight through.
    let between_doors = Way {
        edges: route.clone(),
        start: 150.0,
        stop: 150.0,
    };

    let (mut through, mut from_door, mut arrived) = (0, 0, 0);
    let mut hardest_braking: f32 = 0.0;
    while world.time() < 400.0 {
        if world.time() < 240.0 {
            // Every 8 s: a gap that a driver at a door can just use.
            if world.tick.is_multiple_of(80) {
                through += world.spawn(route.clone()).is_ok() as usize;
            }
            from_door += world.spawn_way(between_doors.clone(), 0.0).is_ok() as usize;
        }
        let (travel_times, braking) = run_for(&mut world, DT);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);
    }
    assert!(through > 25, "only {through} drove through");
    assert!(from_door > 15, "only {from_door} got out of the door");
    eprintln!("{through} through, {from_door} from the door, braking {hardest_braking}");
    assert_eq!(arrived, through + from_door);
    // Nobody had to do worse than brake firmly for one who pulled out.
    assert!(hardest_braking < 3.5, "braked at {hardest_braking} m/s²");
}

#[test]
fn a_driver_who_has_waited_long_takes_a_smaller_gap() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    let car = world.spawn(route.clone()).unwrap();
    run_for(&mut world, 12.0);
    let coming = *world.entities.get::<&Motion>(car).unwrap();
    assert!(coming.speed > 9.0, "{coming:?}");
    // A door with its drive 30 m ahead of a car at the speed limit.
    let way = Way {
        edges: route,
        start: coming.pos + 30.0 + VEHICLE_LENGTH,
        stop: 590.0,
    };
    // Too close for one who has just come out, not for one who has
    // waited half a minute.
    assert_eq!(world.spawn_way(way.clone(), 0.0), Err(SpawnError::Blocked));
    assert!(world.spawn_way(way, PATIENCE).is_ok());
    let mut hardest_braking: f32 = 0.0;
    for _ in 0..200 {
        let (_, braking) = run_for(&mut world, DT);
        hardest_braking = hardest_braking.max(braking);
    }
    assert!(
        hardest_braking <= FIRM_BRAKING + 0.5,
        "braked at {hardest_braking} m/s²"
    );
}

#[test]
fn a_queue_of_drivers_pulls_out_into_steady_traffic_in_good_time() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 10.0);
    let mut world = World::new(graph);
    let way = Way {
        edges: route.clone(),
        start: 150.0,
        stop: 150.0,
    };
    // Traffic every 1.8 s: never a gap that even a driver out of
    // patience would take, so each has to be let out.
    let mut first_try: Option<f32> = None;
    let (mut out, mut hardest_braking) = (0, 0.0f32);
    while out < 10 && world.time() < 400.0 {
        if world.tick.is_multiple_of(18) {
            world.spawn(route.clone()).ok();
        }
        // Ten drivers at one door, each looking for a gap every 2 s.
        if world.time() > 20.0 && world.tick.is_multiple_of(20) {
            let since = *first_try.get_or_insert(world.time());
            if world.spawn_way(way.clone(), world.time() - since).is_ok() {
                out += 1;
                first_try = None;
            }
        }
        let (_, braking) = run_for(&mut world, DT);
        hardest_braking = hardest_braking.max(braking);
    }
    assert_eq!(out, 10, "only {out} got out by {} s", world.time());
    // Each is let out within ten seconds of asking to be. Patience alone
    // would take them about 36 s each.
    let each = (world.time() - 20.0) / 10.0;
    assert!(each < LET_OUT_AFTER + 10.0, "{each} s each");
    assert!(
        hardest_braking <= FIRM_BRAKING + 0.5,
        "braked at {hardest_braking} m/s²"
    );
}

#[test]
fn a_driver_who_has_waited_long_is_let_out_though_others_come_to_the_door() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 10.0);
    let mut world = World::new(graph);
    let way = Way {
        edges: route.clone(),
        start: 150.0,
        stop: 150.0,
    };
    // Dense traffic, one driver who has waited long, and a new driver at
    // the same door between each of their looks.
    let mut long_waiter_out = None;
    while long_waiter_out.is_none() && world.time() < 200.0 {
        if world.tick.is_multiple_of(18) {
            world.spawn(route.clone()).ok();
        }
        if world.time() > 20.0 && world.tick.is_multiple_of(20) {
            let waited = 100.0 + world.time();
            if world.spawn_way(way.clone(), waited).is_ok() {
                long_waiter_out = Some(world.time());
            }
        }
        if world.time() > 20.0 && world.tick % 20 == 7 {
            // A new driver who finds no gap leaves the plea be.
            let asked = !world.waiting.is_empty();
            if world.spawn_way(way.clone(), 0.0).is_err() {
                assert_eq!(!world.waiting.is_empty(), asked);
            }
        }
        run_for(&mut world, DT);
    }
    let out = long_waiter_out.expect("the long waiter never got out");
    assert!(out < 20.0 + 3.0 * ASKING_FOR, "out at {out} s");
}

#[test]
fn a_driver_too_close_to_stop_comfortably_does_not_brake_to_let_someone_out() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    let car = world.spawn(route.clone()).unwrap();
    run_for(&mut world, 12.0);
    let coming = *world.entities.get::<&Motion>(car).unwrap();
    // A driver who has waited long at a door 12 m ahead of a car at the
    // speed limit, which needs 25 m to stop comfortably.
    let way = Way {
        edges: route,
        start: coming.pos + 12.0 + VEHICLE_LENGTH,
        stop: 590.0,
    };
    assert!(world.spawn_way(way, 100.0).is_err());
    assert!(!world.waiting.is_empty());
    run_for(&mut world, 2.0);
    let speed = world.entities.get::<&Motion>(car).unwrap().speed;
    assert!(
        speed > coming.speed - 0.3,
        "{} then {speed} m/s",
        coming.speed
    );
}
