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
fn an_impatient_driver_pulls_out_only_where_the_one_coming_can_slow_comfortably() {
    for (speed, gap, can_pull_out) in [(8.0, 25.0, true), (10.0, 33.0, false)] {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        let car = put(&mut world, route.clone(), 100.0, speed);
        let way = Way {
            edges: route,
            start: 100.0 + gap + VEHICLE_LENGTH,
            stop: 590.0,
        };
        // Both gaps are too small for a driver who has just come out.
        assert_eq!(world.spawn_way(way.clone(), 0.0), Err(SpawnError::Blocked));
        let out = world.spawn_way(way, PATIENCE);
        let braking = braking_of(&mut world, car, 6.0, None);
        assert!(
            braking <= 2.001,
            "braked at {braking} m/s² with {gap} m free"
        );
        if can_pull_out {
            out.unwrap();
        } else {
            assert_eq!(out, Err(SpawnError::Blocked));
        }
    }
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

fn driveway_road(lanes: Lanes) -> (World, SegmentId) {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(400., 0.);
    let line = crate::curve::Bezier::straight(graph.node(a).pos, graph.node(b).pos);
    let road = graph.add_segment_with(a, b, line, 13.9, lanes);
    (World::new(graph), road)
}

// Drive east from x=100 to x=250. North is on the left.
fn drive_east(
    world: &mut World,
    road: SegmentId,
    from_y: f32,
    to_y: f32,
) -> Result<Entity, SpawnError> {
    let way = Way {
        edges: vec![world.graph.segment(road).forward[0]],
        start: 100.,
        stop: 250.,
    };
    let drive = |along, y| Driveway {
        door: crate::route::Door {
            segment: road,
            along,
        },
        building: Vec2::new(along, y),
    };
    world.spawn_between(
        way,
        PATIENCE,
        VehicleClass::Car,
        drive(100., from_y),
        drive(250., to_y),
    )
}

#[test]
fn a_driveway_exit_checks_every_lane_crossed_even_after_a_long_wait() {
    for lane in 0..2 {
        let (mut world, road) = driveway_road(Lanes::two_way(2));
        let west = world.graph.segment(road).backward[lane];
        let car = put(&mut world, vec![west], 280., 12.);
        assert_eq!(
            drive_east(&mut world, road, -15., 15.),
            Err(SpawnError::Blocked)
        );
        set_motion(&mut world, car, 302., 12.);
        assert_eq!(
            drive_east(&mut world, road, -15., 15.),
            Err(SpawnError::Blocked)
        );
        set_motion(&mut world, car, 315., 12.);
        assert!(drive_east(&mut world, road, -15., 15.).is_ok());
    }
}

#[test]
fn a_turn_into_a_driveway_waits_in_the_lane_and_traffic_queues_behind_it() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let east = world.graph.segment(road).forward[0];
    let west = world.graph.segment(road).backward[0];
    let turning = drive_east(&mut world, road, 15., -15.).unwrap();
    let following = put(&mut world, vec![east], 65., 6.);
    let oncoming = put(&mut world, vec![west], 151., 0.);
    // Release the oncoming car once both drivers have stopped.
    for _ in 0..350 {
        stand(&mut world, oncoming, 151.);
        world.step();
        assert_no_overlap_within_edges(&world);
        if [turning, following]
            .iter()
            .all(|&id| world.entities.get::<&Motion>(id).unwrap().speed < CRAWL)
        {
            break;
        }
    }
    let stopped = |id| *world.entities.get::<&Motion>(id).expect("still queuing");
    assert!((241.0..243.0).contains(&stopped(turning).pos));
    assert!(stopped(following).pos < stopped(turning).pos - VEHICLE_LENGTH);
    assert!(stopped(following).speed < CRAWL);
    let (arrivals, _) = run_for(&mut world, 60.);
    assert_eq!(arrivals.len(), 3);
}

#[test]
fn a_left_driveway_uses_the_left_lane_for_arrival_and_departure() {
    for lanes in [Lanes::one_way(3), Lanes::two_way(2)] {
        let (mut world, road) = driveway_road(lanes);
        let left = *world.graph.segment(road).forward.last().unwrap();
        let right = world.graph.segment(road).forward[0];
        let car = drive_east(&mut world, road, 15., -15.).unwrap();
        assert_eq!(edge_of(&world, car), Some(right));
        let mut last = right;
        for _ in 0..400 {
            if let Some(lane) = edge_of(&world, car) {
                last = lane;
                world.step();
            } else {
                break;
            }
        }
        assert_eq!(last, left);
        assert!(!world.entities.contains(car));
        let returning = drive_east(&mut world, road, -15., 15.).unwrap();
        assert_eq!(edge_of(&world, returning), Some(left));
    }
}

#[test]
fn opposing_left_turns_at_nearby_driveways_do_not_lock_the_street() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let west = world.graph.segment(road).backward[0];
    let a = drive_east(&mut world, road, 15., -15.).unwrap();
    let drive = |along, y| Driveway {
        door: crate::route::Door {
            segment: road,
            along,
        },
        building: Vec2::new(along, y),
    };
    let way = Way {
        edges: vec![west],
        start: 20.,
        stop: 155.,
    };
    let b = world
        .spawn_between(
            way,
            0.,
            VehicleClass::Car,
            drive(380., -15.),
            drive(245., 15.),
        )
        .unwrap();
    set_motion(&mut world, a, 230., 6.);
    set_motion(&mut world, b, 135., 6.);
    let (arrivals, braking) = run_for(&mut world, 150.);
    assert_eq!(arrivals.len(), 2);
    assert!(braking < 6.5);
}

#[test]
fn a_short_trip_that_starts_inside_the_left_turn_needs_a_gap_too() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let west = world.graph.segment(road).backward[0];
    let east = world.graph.segment(road).forward[0];
    let oncoming = put(&mut world, vec![west], 151., 0.);
    let drive = |along, y| Driveway {
        door: crate::route::Door {
            segment: road,
            along,
        },
        building: Vec2::new(along, y),
    };
    let way = Way {
        edges: vec![east],
        start: 245.,
        stop: 250.,
    };
    let spawn = |world: &mut World| {
        world.spawn_between(
            way.clone(),
            0.,
            VehicleClass::Car,
            drive(245., 15.),
            drive(250., -15.),
        )
    };
    assert_eq!(spawn(&mut world), Err(SpawnError::Blocked));
    set_motion(&mut world, oncoming, 166., 10.);
    assert!(spawn(&mut world).is_ok());
}

#[test]
fn a_near_side_drive_needs_no_gap_across_the_road() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let west = world.graph.segment(road).backward[0];
    let alongside = put(&mut world, vec![west], 302., 0.);
    let opposite = put(&mut world, vec![west], 151., 0.);
    let car = drive_east(&mut world, road, 15., 15.).unwrap();
    for _ in 0..300 {
        set_motion(&mut world, alongside, 302., 0.);
        set_motion(&mut world, opposite, 151., 0.);
        world.step();
    }
    assert!(!world.entities.contains(car));
}

#[test]
fn a_driveway_checks_the_car_after_one_that_turns_off_early() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let west = world.graph.segment(road).backward[0];
    let drive = |along| Driveway {
        door: crate::route::Door {
            segment: road,
            along,
        },
        building: Vec2::new(along, -15.),
    };
    let way = Way {
        edges: vec![west],
        start: 200.,
        stop: 295.,
    };
    let turning = world
        .spawn_between(way, 0., VehicleClass::Car, drive(200.), drive(105.))
        .unwrap();
    set_motion(&mut world, turning, 294., 3.);
    let follower = put(&mut world, vec![west], 270., 9.);
    assert_eq!(
        drive_east(&mut world, road, -15., 15.),
        Err(SpawnError::Blocked)
    );
    set_motion(&mut world, follower, 210., 9.);
    assert!(drive_east(&mut world, road, -15., 15.).is_ok());
}

#[test]
fn waiting_at_a_driveway_does_not_give_priority_at_the_next_junction() {
    let (mut world, road) = driveway_road(Lanes::two_way(1));
    let west = world.graph.segment(road).backward[0];
    let turning = drive_east(&mut world, road, 15., -15.).unwrap();
    let oncoming = put(&mut world, vec![west], 151., 0.);
    for _ in 0..1000 {
        stand(&mut world, oncoming, 151.);
        let since = world.entities.get::<&GiveWay>(turning).unwrap().stuck_since;
        let tick = world.tick();
        world.step();
        if let Some(next) = world.entities.get::<&Route>(turning).unwrap().next() {
            assert_eq!(next, west);
            let state = world.entities.get::<&GiveWay>(turning).unwrap();
            let waited = (tick - since.unwrap()) as f32 * DT;
            assert_eq!(waited, 10.);
            assert!(state.waiting_since.is_none());
            assert_eq!(state.hold, Hold::Goes);
            return;
        }
    }
    panic!("still at the drive");
}

#[test]
fn the_exit_needs_room_until_a_driver_commits_to_a_left_turn_into_a_drive() {
    let c = crossroads([10.; 4]);
    let (entry, exit) = (c.into[WEST], c.out[EAST]);
    let mut world = World::new(c.graph);
    let turning = put(&mut world, vec![exit], 10.5, 3.5);
    let segment = world.graph.edge(exit).segment;
    for (stop, side, pos, hold, enough) in [
        // A left turn can still be blocked even while the driveway is clear.
        (24., -15., 10.5, Hold::Goes, false),
        (24., -15., 10.5, Hold::AtLine, false),
        // The driver is too close to stop unless already braking for the turn.
        (24., -15., 16.2, Hold::Goes, true),
        (24., -15., 16.2, Hold::AtLine, false),
        // A right turn or a stop farther along leaves enough space.
        (24., 15., 10.5, Hold::Goes, true),
        (60., -15., 10.5, Hold::AtLine, true),
    ] {
        let drive = Driveway {
            door: crate::route::Door {
                segment,
                along: 200. - stop,
            },
            building: Vec2::new(stop, side),
        };
        world.set_driveway(turning, drive);
        set_motion(&mut world, turning, pos, 3.5);
        world.entities.get::<&mut Route>(turning).unwrap().stop = Some(stop);
        world.entities.get::<&mut GiveWay>(turning).unwrap().hold = hold;
        for closing in [CRAWL, SURE_TO_CLOSE_UP] {
            assert_eq!(
                world.traffic().room_to_leave(entry, exit, closing, None),
                enough,
                "stop {stop}, side {side}, front {pos}, {hold:?}, closing {closing}"
            );
        }
    }
}

#[test]
fn a_driver_still_crossing_may_stop_just_beyond_the_junction() {
    let c = crossroads([10.; 4]);
    let (entry, exit) = (c.into[WEST], c.out[EAST]);
    let mut world = World::new(c.graph);
    let line = world.graph.edge(entry).lane_end();
    let turning = put(&mut world, vec![entry, exit], line + 1., 4.);
    let segment = world.graph.edge(exit).segment;
    for (stop, enough) in [(24., false), (60., true)] {
        world.set_driveway(
            turning,
            Driveway {
                door: crate::route::Door {
                    segment,
                    along: 200. - stop,
                },
                building: Vec2::new(stop, -15.),
            },
        );
        world.entities.get::<&mut Route>(turning).unwrap().stop = Some(stop);
        assert_eq!(
            world.traffic().room_to_leave(entry, exit, CRAWL, None),
            enough,
            "stop {stop}"
        );
    }
}

#[test]
fn a_driver_letting_someone_out_can_leave_too_little_room_for_the_next_car() {
    let c = crossroads([10.; 4]);
    let (entry, exit) = (c.into[WEST], c.out[EAST]);
    let mut world = World::new(c.graph);
    let start = world.graph.edge(exit).lane_start();
    put(&mut world, vec![exit], start + 11., 2.);
    put(&mut world, vec![exit], start + 2., 3.);
    // The new arrival must clear the line behind the two cars and the
    // neighbour they let out. The extra metre while braking is temporary.
    let exact = start + VEHICLE_LENGTH + 3. * (VEHICLE_LENGTH + world.params.min_gap);
    for closing in [CRAWL, SURE_TO_CLOSE_UP] {
        let room = |world: &World| world.traffic().room_to_leave(entry, exit, closing, None);
        assert!(room(&world));
        world.waiting.push(Waiting {
            class: VehicleClass::Car,
            edge: exit,
            pos: start + 20.,
            until: 10,
        });
        assert!(!room(&world));
        world.waiting[0].pos = start + 40.;
        assert!(room(&world));
        world.waiting[0].pos = exact;
        assert!(room(&world));
        world.waiting[0].pos -= 0.1;
        assert!(!room(&world));
        world.waiting[0].until = world.tick();
        assert!(room(&world));
        world.waiting.clear();
    }
}
