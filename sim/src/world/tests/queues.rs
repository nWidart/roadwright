use super::*;

#[test]
fn a_driver_crossing_the_tail_of_one_who_slows_behind_a_creeping_queue_does_not_stop_dead() {
    let roads = crossroads([14.0; 4]);
    let out_east = roads.out[EAST];
    let mut world = World::new(roads.graph.clone());
    // The queue on the way out to the east creeps along.
    let creep = 0.2;
    let mut queue = world.graph.edge(out_east).lane_start() + VEHICLE_LENGTH + 8.0;
    let last = put(&mut world, vec![out_east], queue, creep);
    // One drives in behind it from the west and has to slow down with
    // their tail still in the junction, as another comes from the north.
    let west = world.graph.edge(roads.into[WEST]).lane_end();
    put(&mut world, roads.route(WEST, EAST), west - 2.0, 4.0);
    let north = world.graph.edge(roads.into[NORTH]).lane_end();
    put(&mut world, roads.route(NORTH, SOUTH), north - 40.0, 7.0);
    let mut hardest: f32 = 0.0;
    for _ in 0..150 {
        queue += creep * DT;
        set_motion(&mut world, last, queue, creep);
        world.step();
        hardest = hardest.max(world.hardest_braking());
    }
    assert!(hardest < HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
}

#[test]
fn a_driver_who_holds_back_but_cannot_quite_stop_is_stopped_at_the_line() {
    let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([14.0; 4]);
    let west = roads.into[WEST];
    let line = world.graph.edge(west).lane_end();
    // Holding back, but a touch too fast to stop short of the line.
    let car = put(&mut world, roads.route(WEST, EAST), line - 10.0, 11.0);
    // Ten seconds: long enough to come to a stop and stand there.
    for _ in 0..100 {
        stand(&mut world, broken_down, pos);
        run_for(&mut world, DT);
        let route = world.entities.get::<&Route>(car).unwrap();
        let motion = world.entities.get::<&Motion>(car).unwrap();
        assert_eq!(route.edge(), west, "went into the junction");
        assert!(motion.pos <= line);
    }
}

#[test]
fn a_driver_creeping_up_to_a_full_way_out_stops_at_the_line() {
    let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([14.0; 4]);
    let west = roads.into[WEST];
    let line = world.graph.edge(west).lane_end();
    // Creeping on from the line, as when room ahead has just gone. Too
    // close to stop braking hard, but they get to the line in this step.
    let car = put(&mut world, roads.route(WEST, EAST), line - 0.05, 1.1);
    for _ in 0..50 {
        stand(&mut world, broken_down, pos);
        run_for(&mut world, DT);
        let motion = world.entities.get::<&Motion>(car).unwrap();
        assert!(motion.pos <= line, "went into the junction");
    }
    assert_eq!(world.entries_without_room(), 0);
}

#[test]
fn a_driver_waiting_at_the_line_does_not_set_off_into_room_left_by_one_about_to_stop() {
    let roads = crossroads([14.0; 4]);
    let out_east = roads.out[EAST];
    let lane_start = roads.graph.edge(out_east).lane_start();
    let mut world = World::new(roads.graph.clone());
    // The way out has a car broken down far enough along to leave room
    // behind the last of the queue once it closes up. The last of the
    // queue still rolls, but slows to a stop short of closing up: it
    // drops below a crawl just as the driver gets to the line.
    let far = lane_start + 25.0;
    let broken_down = put(&mut world, vec![out_east], far, 0.0);
    let mut tail = lane_start + 9.0;
    let mut slowing = 0.6;
    let last = put(&mut world, vec![out_east], tail, slowing);
    let west = roads.into[WEST];
    let line = world.graph.edge(west).lane_end();
    let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
    let mut hardest: f32 = 0.0;
    for _ in 0..50 {
        stand(&mut world, broken_down, far);
        tail += slowing * DT;
        slowing = (slowing - 0.012).max(0.0);
        set_motion(&mut world, last, tail, slowing);
        hardest = hardest.max(braking_of(&mut world, car, DT, None));
    }
    assert!(hardest <= HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
    assert_eq!(world.entries_without_room(), 0);
}

/// A crossroads where one has just turned onto the way out to the east,
/// and a driver from the west at `to_line` from the line at `speed` is
/// bound for it too. Also gives the trip from a door `along` the way
/// out.
fn crossroads_with_one_just_turned_east(
    to_line: f32,
    speed: f32,
) -> (World, Entity, impl Fn(f32) -> Way) {
    let roads = crossroads([14.0; 4]);
    let out_east = roads.out[EAST];
    let lane_start = roads.graph.edge(out_east).lane_start();
    let mut world = World::new(roads.graph.clone());
    put(&mut world, vec![out_east], lane_start + 6.0, 1.7);
    let line = world.graph.edge(roads.into[WEST]).lane_end();
    let car = put(&mut world, roads.route(WEST, EAST), line - to_line, speed);
    let door = move |along: f32| Way {
        edges: vec![out_east],
        start: lane_start + along,
        stop: lane_start + 100.0,
    };
    (world, car, door)
}

#[test]
fn a_driver_does_not_pull_out_into_the_room_of_one_too_close_to_stop_for_the_junction() {
    // The driver from the west is right at the line, too close to stop.
    // The door is a little way along, with room enough to pull out in
    // front of the one who has just turned in.
    let (mut world, car, door) = crossroads_with_one_just_turned_east(0.3, 2.6);
    assert_eq!(world.spawn_way(door(17.0), 0.0), Err(SpawnError::Blocked));
    let braked = braking_of(&mut world, car, 1.0, None);
    assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
    assert_eq!(world.entries_without_room(), 0);
}

#[test]
fn a_driver_pulls_out_where_they_leave_room_for_one_too_close_to_stop_for_the_junction() {
    let (mut world, _, door) = crossroads_with_one_just_turned_east(0.3, 2.6);
    // Far enough along to leave room behind for the one too close to
    // stop.
    assert!(world.spawn_way(door(60.0), 0.0).is_ok());
}

#[test]
fn a_driver_pulls_out_into_the_room_of_one_who_can_still_stop_for_the_junction() {
    // Far enough back to stop comfortably.
    let (mut world, _, door) = crossroads_with_one_just_turned_east(30.0, 5.0);
    assert!(world.spawn_way(door(17.0), 0.0).is_ok());
}

/// A crossroads whose way out to the east has a car broken down 25 m
/// along and the last of a queue 9 m along, which rolls at 1 m/s but
/// is kept where it is, as one about to stop. If it closed up there
/// would be room behind it; as it stands there is none. Also gives the
/// line on the way in from the west, and what keeps the two in place,
/// to call before each step.
fn crossroads_with_a_slow_queue_to_the_east() -> (World, Crossroads, f32, impl Fn(&mut World)) {
    let roads = crossroads([14.0; 4]);
    let out_east = roads.out[EAST];
    let lane_start = roads.graph.edge(out_east).lane_start();
    let mut world = World::new(roads.graph.clone());
    let (far, tail) = (lane_start + 25.0, lane_start + 9.0);
    let broken_down = put(&mut world, vec![out_east], far, 0.0);
    let last = put(&mut world, vec![out_east], tail, 1.0);
    let keep = move |world: &mut World| {
        stand(world, broken_down, far);
        set_motion(world, last, tail, 1.0);
    };
    let line = world.graph.edge(roads.into[WEST]).lane_end();
    (world, roads, line, keep)
}

#[test]
fn a_driver_too_close_to_stop_goes_on_into_room_behind_one_rolling_slowly() {
    let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
    // Too close to stop comfortably, though they could stop braking hard.
    let car = put(&mut world, roads.route(WEST, EAST), line - 3.0, 5.0);
    let mut hardest: f32 = 0.0;
    for _ in 0..15 {
        keep(&mut world);
        hardest = hardest.max(braking_of(&mut world, car, DT, None));
    }
    let pos = world.entities.get::<&Motion>(car).unwrap().pos;
    assert!(pos > line, "stopped {} m short of the line", line - pos);
    assert!(hardest < FIRM_BRAKING, "braked at {hardest} m/s²");
}

#[test]
fn a_driver_does_not_give_way_to_one_waiting_for_room_behind_one_rolling_slowly() {
    let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
    let waiting = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
    for _ in 0..20 {
        keep(&mut world);
        run_for(&mut world, DT);
    }
    assert!(
        world
            .entities
            .get::<&GiveWay>(waiting)
            .unwrap()
            .hold
            .holds_back()
    );
    // One from the left, who would give way to them if they were going.
    let down = put(&mut world, roads.route(NORTH, SOUTH), line - 30.0, 8.0);
    let mut hardest: f32 = 0.0;
    for _ in 0..60 {
        keep(&mut world);
        hardest = hardest.max(braking_of(&mut world, down, DT, None));
        assert_eq!(
            world.entities.get::<&GiveWay>(down).unwrap().hold,
            Hold::Goes
        );
    }
    assert!(
        hardest <= world.params.comfort_decel + 0.01,
        "braked at {hardest} m/s²"
    );
    assert!(
        edge_of(&world, down) != Some(roads.into[NORTH])
            || world.entities.get::<&Motion>(down).unwrap().pos > line
    );
    assert_eq!(world.priority_overrides, 0);
}

#[test]
fn a_driver_waiting_for_room_behind_one_rolling_slowly_runs_out_of_patience() {
    let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
    let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
    for _ in 0..((NO_ROOM_PATIENCE + 5.0) / DT) as u32 {
        keep(&mut world);
        run_for(&mut world, DT);
    }
    let route = world.entities.get::<&Route>(car).unwrap();
    assert_ne!(
        route.next(),
        Some(roads.out[EAST]),
        "still waits to go east"
    );
}

#[test]
fn a_driver_finds_no_room_for_a_detour_behind_one_rolling_slowly() {
    let (mut world, roads, line, _) = crossroads_with_a_slow_queue_to_the_east();
    // The way out to the east is the short way, but there is a long way
    // round by another way out and back.
    let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
    world.detour(car);
    let route = world.entities.get::<&Route>(car).unwrap();
    assert_ne!(route.next(), Some(roads.out[EAST]));
}

#[test]
fn a_driver_who_holds_back_brakes_no_harder_than_hard_braking_for_one_turning_in_ahead() {
    let roads = crossroads([14.0; 4]);
    let (into, out) = (roads.into[WEST], roads.out[SOUTH]);
    let line = roads.graph.edge(into).lane_end();
    let turn = roads.graph.turn(into, out).unwrap().length;
    let lane_start = roads.graph.edge(out).lane_start();
    let mut world = World::new(roads.graph.clone());
    // Rolling up to the line to turn right, as another driver comes out
    // of the junction onto the same way out, a metre and a bit ahead
    // through the turn. A car broken down just beyond leaves no room
    // behind them.
    let (to_line, gap) = (1.46, 1.26);
    let ahead = lane_start + VEHICLE_LENGTH + gap - to_line - turn;
    assert!(ahead >= 0.0);
    let broken_down = put(&mut world, vec![out], 50.0, 0.0);
    put(&mut world, vec![out], ahead, 2.4);
    let car = put(&mut world, roads.route(WEST, SOUTH), line - to_line, 0.85);
    let braked = braking_of(
        &mut world,
        car,
        DT,
        Some((broken_down, ahead + VEHICLE_LENGTH + 3.0)),
    );
    assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
}

#[test]
fn a_slow_driver_just_short_of_a_turn_slows_to_its_speed_in_time() {
    let mut pace = Pace {
        desired: 14.0,
        most_accel: f32::INFINITY,
    };
    // About a step from the turn: brake enough to be at its speed there.
    pace.slow_for(1.25, 0.15, 1.45);
    // 1.8 m/s² does it; a 0.5 m floor asked for only 0.54.
    assert!(pace.most_accel <= -1.79);
}

#[test]
fn a_fast_driver_just_short_of_a_bend_brakes_no_harder_than_half_a_metre_asks() {
    let mut pace = Pace {
        desired: 14.0,
        most_accel: f32::INFINITY,
    };
    pace.slow_for(9.9, 0.2, 10.0);
    assert!((pace.most_accel + (100.0 - 9.9 * 9.9) / (2.0 * 0.5)).abs() < 0.01);
}

#[test]
fn a_driver_who_has_waited_long_squeezes_in_between_two_standing_cars() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (300.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    // A standing queue with the usual gap free in front of the door's
    // spot and a metre and a half behind it, as when the one behind has
    // stopped to let a driver out.
    let door = 150.0;
    put(&mut world, route.clone(), door + VEHICLE_LENGTH + 2.0, 0.0);
    put(&mut world, route.clone(), door - VEHICLE_LENGTH - 1.5, 0.0);
    let way = Way {
        edges: route,
        start: door,
        stop: 290.0,
    };
    assert_eq!(world.spawn_way(way.clone(), 0.0), Err(SpawnError::Blocked));
    assert!(world.spawn_way(way, PATIENCE).is_ok());
}

#[test]
fn a_driver_too_close_to_stop_goes_on_into_a_full_way_out_and_others_still_give_way() {
    let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
    let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
    // Too close to stop, though the way out has no room.
    let late = put(&mut world, roads.route(WEST, EAST), lane_end - 3.0, 7.0);
    // One from the left who has to give way to them.
    let down = put(&mut world, roads.route(NORTH, SOUTH), lane_end - 6.0, 8.0);
    let braked = braking_of(&mut world, down, 20.0, Some((broken_down, pos)));
    assert!(world.entities.contains(late));
    assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
}

#[test]
fn a_driver_waiting_for_room_lets_one_who_has_come_on_go_first() {
    // Equal roads with no signs: the driver going east has the right of
    // way over one coming down from the north, on their left
    // (art. 12.3.1). A priority road would count as a sign, and a sign
    // still tells the one who came on to give way.
    let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
    let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
    let waiting = put(&mut world, roads.route(WEST, EAST), lane_end - 0.5, 0.0);
    braking_of(&mut world, waiting, 3.0, Some((broken_down, pos)));
    assert!(
        world
            .entities
            .get::<&GiveWay>(waiting)
            .unwrap()
            .hold
            .holds_back()
    );
    // The other driver is already too close to stop comfortably when
    // room opens. They could still stop by braking hard.
    let side = put(&mut world, roads.route(NORTH, SOUTH), lane_end - 10.0, 8.0);
    stand(&mut world, broken_down, 100.0);
    let braked = braking_of(&mut world, side, 10.0, None);
    assert!(braked < 1.0, "braked at {braked} m/s²");
    assert_eq!(world.priority_overrides, 1);
}

#[test]
fn one_who_has_come_on_still_gives_way_to_a_priority_road() {
    // As above, but the road from west to east is a priority road, so
    // the driver from the south has to give way though they come from
    // the right (art. 12.3.1(a)). Like a sign, the mark tells the one
    // who came on to give way to the one waiting for room.
    let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
    for arm in [WEST, EAST] {
        let road = world.graph.edge(roads.into[arm]).segment;
        world.controls.set_priority(road, Some(true));
    }
    let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
    let waiting = put(&mut world, roads.route(WEST, EAST), lane_end - 0.5, 0.0);
    braking_of(&mut world, waiting, 3.0, Some((broken_down, pos)));
    let side = put(&mut world, roads.route(SOUTH, NORTH), lane_end - 40.0, 8.0);
    while world.entities.get::<&Motion>(side).unwrap().pos < lane_end - 10.0 {
        braking_of(&mut world, side, DT, Some((broken_down, pos)));
    }
    stand(&mut world, broken_down, 100.0);
    let braked = braking_of(&mut world, side, 10.0, None);
    assert!(braked > 1.0, "braked at {braked} m/s²");
}

#[test]
fn a_junction_whose_way_out_is_full_stays_clear_and_the_crossing_traffic_keeps_moving() {
    let roads = crossroads([10.0; 4]);
    let (across, down) = (roads.route(WEST, EAST), roads.route(NORTH, SOUTH));
    let out_east = roads.out[EAST];
    let mut world = World::new(roads.graph);
    // A car broken down part way along the way out to the east: the
    // drivers going east queue back from it to the junction.
    let broken_down = put(&mut world, vec![out_east], 150.0, 0.0);
    let (mut down_arrived, mut down_spawned) = (0, 0);
    let mut stood_inside = 0;
    while world.time() < 360.0 {
        if world.time() < 300.0 && world.tick.is_multiple_of(20) {
            world.spawn(across.clone()).ok();
            if world.time() > 100.0 {
                down_spawned += world.spawn(down.clone()).is_ok() as usize;
            }
        }
        stand(&mut world, broken_down, 150.0);
        let (travel_times, _) = run_for(&mut world, DT);
        down_arrived += travel_times.len();
        let traffic = world.traffic();
        let middle = world.graph.edge(out_east).from;
        stood_inside += traffic
            .crossing(middle)
            .filter(|crossing| crossing.speed < CRAWL)
            .count();
    }
    // The queue to the east reaches back to the junction, and nobody
    // stops in the middle of it.
    assert!(world.queues[out_east.0 as usize].len() >= 10);
    assert!(!world.queues[across[0].0 as usize].is_empty());
    assert_eq!(stood_inside, 0, "steps someone stood in the junction");
    // The drivers going south never stop crossing.
    assert!(down_spawned >= 40, "{down_spawned}");
    assert_eq!(down_arrived, down_spawned);
}

#[test]
fn queues_round_a_block_that_each_wait_for_the_next_do_not_stand_still_for_ever() {
    // A block of one-way streets with a road in and out at each corner.
    let mut graph = Graph::new();
    let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
    let outside = [
        (-60.0, -60.0),
        (160.0, -60.0),
        (160.0, 160.0),
        (-60.0, 160.0),
    ];
    let corners: Vec<NodeId> = corners.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
    let sides: Vec<EdgeId> = (0..4)
        .map(|k| graph.add_edge(corners[k], corners[(k + 1) % 4], 10.0))
        .collect();
    let ways_out: Vec<EdgeId> = (0..4)
        .map(|k| {
            let (x, y) = outside[k];
            let end = graph.add_node(x, y);
            graph.add_road(end, corners[k], 10.0).1
        })
        .collect();
    let mut world = World::new(graph);
    // Every side full of drivers who go on round the block, so that the
    // first on each side waits for room on the next.
    for k in 0..4 {
        let route: Vec<EdgeId> = (0..3)
            .map(|side| sides[(k + side) % 4])
            .chain([ways_out[(k + 3) % 4]])
            .collect();
        let lane = world.graph.edge(sides[k]);
        let (start, end) = (lane.lane_start(), lane.lane_end());
        let mut pos = end - STOP_MARGIN;
        // Put straight on the lane: there is no gap to pull out into.
        while pos - VEHICLE_LENGTH > start {
            let mut route = Route {
                bus: false,
                edges: route.clone(),
                leg: 0,
                stop: None,
                drive: None,
                gate_exit: false,
                let_in: None,
            };
            settle_next(&world.graph, &mut route);
            let motion = Motion {
                pos,
                speed: 0.0,
                shift: 0.0,
                class: VehicleClass::Car,
            };
            let trip = Trip {
                spawn_tick: 0,
                entered_tick: 0,
                share: 1.0,
                legs: Vec::new(),
            };
            let id = (world.entities).spawn((route, motion, GiveWay::default(), trip));
            world.queues[sides[k].0 as usize].push_back(id);
            world.vehicle_count += 1;
            pos -= VEHICLE_LENGTH + world.params.min_gap;
        }
    }
    let cars = world.vehicle_count();
    assert!(cars > 40, "{cars}");
    // After a while someone goes another way that has room, and then
    // the rest can move.
    let (arrived, _) = run_for(&mut world, 900.0);
    assert_eq!(arrived.len(), cars);
}

#[test]
fn a_driver_at_a_door_in_a_queue_that_crawls_is_let_out() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    // A queue that crawls at 1 m/s past a door, behind a slow car.
    let slow = put(&mut world, route.clone(), 200.0, 1.0);
    let way = Way {
        edges: route.clone(),
        start: 150.0,
        stop: 590.0,
    };
    let mut first_try: Option<f32> = None;
    let mut out = None;
    while out.is_none() && world.time() < 200.0 {
        world.spawn(route.clone()).ok();
        hold(&mut world, slow, 1.0);
        // The queue has passed the door: a driver there looks for a gap
        // every 2 s.
        let queued = world.queues[route[0].0 as usize].len();
        if queued > 20 && world.tick.is_multiple_of(20) {
            let since = *first_try.get_or_insert(world.time());
            if world.spawn_way(way.clone(), world.time() - since).is_ok() {
                out = Some(world.time() - since);
            }
        }
        run_for(&mut world, DT);
    }
    let waited = out.expect("the driver at the door never got out");
    // After a while they ask to be let out, and the next driver to come
    // up behind does so while the queue ahead still moves.
    assert!(
        waited < LET_OUT_AFTER + 2.0 * ASKING_FOR,
        "waited {waited} s"
    );
}

#[test]
fn a_trip_to_a_door_still_ends_there_when_its_road_is_cut_in_two() {
    let mut graph = Graph::new();
    let (nodes, route) = street(&mut graph, &[(0.0, 0.0), (300.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    let way = Way {
        edges: route.clone(),
        start: 20.0,
        stop: 250.0,
    };
    let id = world.spawn_way(way, 0.0).unwrap();
    run_for(&mut world, 5.0);

    // A junction in the middle of the street, between vehicle and door.
    let old = world.graph().edge(route[0]).segment;
    let pieces = world.edit(|graph| {
        let middle = graph.add_node(150.0, 0.0);
        graph.remove_segment(old);
        let pieces = [
            graph.add_edge(nodes[0], middle, 10.0),
            graph.add_edge(middle, nodes[1], 10.0),
        ];
        let edit = Edit {
            removed_segments: vec![old],
            added_nodes: vec![middle],
            added_segments: pieces.map(|edge| graph.edge(edge).segment).to_vec(),
            ..Edit::default()
        };
        (edit, pieces)
    });
    {
        let route = world.entities.get::<&Route>(id).unwrap();
        assert_eq!(route.edges, pieces);
        assert!(route.stop.is_some_and(|stop| (stop - 100.0).abs() < 0.01));
    }
    let mut where_it_stopped = Vec2::ZERO;
    while world.entities.contains(id) && world.time() < 100.0 {
        let (route, motion) = world
            .entities
            .query_one_mut::<(&Route, &Motion)>(id)
            .map(|(route, motion)| (route.clone(), *motion))
            .unwrap();
        where_it_stopped = world.place(&route, &motion).0;
        run_for(&mut world, DT);
    }
    assert!(!world.entities.contains(id), "never arrived");
    let door = Vec2::new(250.0, LANE_WIDTH / 2.0);
    assert!(
        where_it_stopped.distance(door) < 1.0,
        "stopped at {where_it_stopped}"
    );
}

#[test]
fn a_driver_minds_the_lane_it_turns_onto_when_the_one_in_front_turns_off() {
    // One car part-way round a left turn, and one behind it that is about
    // to turn right: how hard does the second one accelerate?
    let accel_of_the_second = |lane_on_the_right_is_taken: bool| {
        let roads = crossroads([10.0; 4]);
        let (left, right) = (roads.route(WEST, NORTH), roads.route(WEST, SOUTH));
        let (approach, exit) = (right[0], right[1]);
        let lane_end = roads.graph.edge(approach).lane_end();
        let mut world = World::new(roads.graph);
        if lane_on_the_right_is_taken {
            // A car standing where the lane on the right begins.
            world.spawn(vec![exit]).unwrap();
        }
        for (route, pos, speed) in [(left, lane_end + 8.0, 3.5), (right, lane_end - 10.0, 5.0)] {
            put(&mut world, route, pos, speed);
        }
        world.traffic().decide(approach, 1).accel
    };
    let (free, taken) = (accel_of_the_second(false), accel_of_the_second(true));
    assert!(
        taken < free - 0.5,
        "{free} m/s² behind the car turning left, {taken} m/s² with a car in the way"
    );
}

#[test]
fn a_driver_detouring_around_a_blocked_turn_avoids_a_second_queue() {
    let (mut world, car, back) = waiting_to_return_to_a_driveway();
    world.tick = (90. / DT) as u64;
    let entry = edge_of(&world, car).unwrap();
    let first = world.traffic().way_round(car, |_| 0.).unwrap()[0];
    // The junction exit still has room, but the queue further along
    // makes another arm quicker for the trip out and back.
    for pos in [120., 113.5, 107., 100.5] {
        put(&mut world, vec![first], pos, 0.);
    }
    assert!(
        world
            .traffic()
            .room_to_leave(entry, first, SURE_TO_CLOSE_UP, None)
    );
    world.detour(car);
    let route = world.entities.get::<&Route>(car).unwrap();
    assert_ne!(route.next(), Some(first));
    assert_ne!(route.next(), Some(back));
    assert_eq!(route.edges.last(), Some(&back));
}

#[test]
fn a_driver_who_gave_up_on_a_u_turn_prefers_a_short_loop_to_another_one() {
    let mut graph = Graph::new();
    let a = graph.add_node(-100., 0.);
    let b = graph.add_node(0., 0.);
    let c = graph.add_node(100., 0.);
    let d = graph.add_node(50., 80.);
    let (here, back) = graph.add_road(a, b, 10.);
    let (on, _) = graph.add_road(b, c, 10.);
    let round = graph.add_edge(c, d, 10.);
    let home = graph.add_edge(d, b, 10.);
    let mut world = World::new(graph);
    let line = world.graph.edge(here).lane_end();
    let car = put(&mut world, vec![here, back], line - STOP_MARGIN, 0.);
    world.detour(car);
    let route = world.entities.get::<&Route>(car).unwrap();
    assert_eq!(route.edges, vec![here, on, round, home, back]);
}

// A driver returning to a driveway on the north side of the west arm.
fn waiting_to_return_to_a_driveway() -> (World, Entity, EdgeId) {
    let c = crossroads([10.; 4]);
    let mut world = World::new(c.graph.clone());
    let line = world.graph.edge(c.into[WEST]).lane_end();
    let car = put(&mut world, c.route(WEST, WEST), line - STOP_MARGIN, 0.);
    world
        .entities
        .get::<&mut GiveWay>(car)
        .unwrap()
        .waiting_since = Some(0);
    let back = c.out[WEST];
    let drive = Driveway {
        door: crate::route::Door {
            segment: world.graph.edge(back).segment,
            along: 100.,
        },
        building: Vec2::new(-100., -15.),
    };
    world.set_driveway(car, drive);
    world.entities.get::<&mut Route>(car).unwrap().stop = Some(100.);
    (world, car, back)
}

#[test]
fn a_driver_does_not_swap_a_delayed_u_turn_for_another_one_immediately() {
    let (mut world, car, back) = waiting_to_return_to_a_driveway();
    // The extra roads take 40 s. Allow another 30 s to turn back.
    world.tick = (GAP_PATIENCE / DT) as u64 + 2;
    world.detour(car);
    assert_eq!(
        world.entities.get::<&Route>(car).unwrap().next(),
        Some(back)
    );
    // A growing queue must not keep the driver waiting forever.
    world.tick = (NO_ROOM_PATIENCE / DT) as u64 + 3;
    let way = world.traffic().way_round(car, |_| 1000.).unwrap();
    assert_ne!(way[0], back);
    assert_eq!(way.last(), Some(&back));
}

#[test]
fn a_blocked_exit_does_not_restart_the_wait_after_declining_a_detour() {
    let (mut world, car, back) = waiting_to_return_to_a_driveway();
    let line = world.graph.edge(back).lane_start();
    // With no gap for the U-turn the driver considers a detour at 30 s,
    // but taking another U-turn on the next road is not yet worth it.
    let other = world
        .graph
        .in_edges(world.graph.edge(back).from)
        .iter()
        .copied()
        .find(|&e| {
            world.graph.edge(e).segment != world.graph.edge(back).segment
                && world.graph.turn(e, back).is_some()
        })
        .unwrap();
    let end = world.graph.edge(other).lane_end();
    let through = end + world.graph.turn(other, back).unwrap().length;
    let queue = put(&mut world, vec![other, back], through - 0.1, 4.);
    world.tick = (GAP_PATIENCE / DT) as u64;
    world.entities.get::<&mut GiveWay>(car).unwrap().stuck_since = Some(0);
    assert_eq!(
        world
            .traffic()
            .decide(edge_of(&world, car).unwrap(), 0)
            .patience,
        Some(GAP_PATIENCE)
    );
    world.step();
    assert_eq!(edge_of(&world, queue), Some(back));
    assert_eq!(
        world.entities.get::<&Route>(car).unwrap().next(),
        Some(back)
    );
    // The exit fills up. The time already spent waiting still counts.
    for _ in 0..((NO_ROOM_PATIENCE - GAP_PATIENCE + 2.) / DT) as u64 {
        stand(&mut world, queue, line + 8.);
        world.step();
    }
    assert_ne!(
        world.entities.get::<&Route>(car).unwrap().next(),
        Some(back)
    );
}

#[test]
fn nested_approach_checks_and_early_returns_leave_no_lanes_for_the_next_check() {
    let roads = crossroads([14.; 4]);
    let node = roads.graph.edge(roads.into[WEST]).to;
    let mut world = World::new(roads.graph.clone());
    let first = put(&mut world, roads.route(WEST, EAST), 174., 9.);
    let second = put(&mut world, roads.route(NORTH, SOUTH), 174., 9.);
    let traffic = world.traffic();
    for _ in 0..2 {
        assert!(traffic.approaching(node, 10., |car| {
            car.id == first && traffic.approaching(node, 10., |other| other.id == second)
        }));
        let mut found = Vec::new();
        assert!(!traffic.approaching(node, 10., |car| {
            found.push(car.id);
            false
        }));
        assert_eq!(found.len(), 2);
        assert!(found.contains(&first) && found.contains(&second));
    }
}

#[test]
fn drivers_leave_room_for_the_whole_bus_when_it_pulls_out() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0., 0.), (300., 0.)], 10.);
    let mut world = World::new(graph);
    // This gap is big enough for a car but cannot possibly fit a bus.
    put(&mut world, route.clone(), 92., 0.);
    let way = Way {
        edges: route,
        start: 100.,
        stop: 250.,
    };
    for _ in 0..100 {
        if world
            .spawn_way_with(way.clone(), 20., VehicleClass::Bus)
            .is_ok()
        {
            return;
        }
        world.step();
    }
    panic!("the car waited for a bus that could not fit");
}

#[test]
fn old_saves_leave_a_car_length_at_a_driveway_and_new_ones_remember_the_bus() {
    use crate::save::{Saved, load, save, tests::as_version};
    let mut graph = Graph::new();
    let (_, lanes) = street(&mut graph, &[(0., 0.), (300., 0.)], 10.);
    let mut world = World::new(graph);
    world.waiting.push(Waiting {
        edge: lanes[0],
        pos: 100.,
        until: 30,
        class: VehicleClass::Bus,
    });
    let mut bytes = save(&world, &crate::town::Town::new());
    let (new, _) = load(&bytes).unwrap();
    assert_eq!(new.waiting[0].class, VehicleClass::Bus);

    crate::town::Town::new().strip_fleet(&world, &mut bytes, true);
    // In v16 the record ended after the expiry tick.
    let mut record = Vec::new();
    world.waiting[0].write(&mut record);
    let at = bytes
        .windows(record.len())
        .position(|w| w == record)
        .unwrap();
    bytes.remove(at + record.len() - 1);
    let (old, _) = load(&as_version(&bytes, 16)).unwrap();
    assert_eq!(old.waiting[0].class, VehicleClass::Car);
    assert_eq!(old.waiting[0].pos, 100.);
}
