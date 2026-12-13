use super::*;

/// How far to the driver's right of the lane centre the front bumper appears.
fn offset(world: &World, id: Entity) -> f32 {
    let route = world.entities.get::<&Route>(id).unwrap();
    let motion = world.entities.get::<&Motion>(id).unwrap();
    let (centre, direction) = world.graph.place(route.edge(), route.next(), motion.pos);
    let (front, facing) = world.place(&route, &motion);
    assert_eq!(facing, direction);
    (front - centre).dot(facing.perp())
}

fn road(forward: u8, backward: u8) -> (World, Vec<EdgeId>, Vec<EdgeId>) {
    let mut graph = Graph::new();
    let [a, b] = [0., 300.].map(|x| graph.add_node(x, 0.));
    let (east, west) = straight(
        &mut graph,
        a,
        b,
        Lanes {
            forward,
            backward,
            added: 0,
            bus: [false; 2],
        },
    );
    (World::new(graph), east, west)
}

#[test]
fn the_leftmost_lane_keeps_left_and_all_others_keep_right() {
    let (mut world, east, west) = road(3, 2);
    for lanes in [east, west] {
        let cars: Vec<_> = lanes
            .iter()
            .map(|&lane| put(&mut world, vec![lane], 150., 1.))
            .collect();
        for (i, &id) in cars.iter().enumerate() {
            let side = if i + 1 == lanes.len() { -1. } else { 1. };
            assert!((0.4..=0.8).contains(&(side * offset(&world, id))));
        }
    }
}

#[test]
fn only_nearby_slow_traffic_in_the_same_direction_counts() {
    let (mut world, east, west) = road(2, 1);
    let lone = put(&mut world, vec![east[1]], 150., 0.);
    let passing = put(&mut world, vec![east[0]], 150., 12.);
    let far = put(&mut world, vec![east[1]], 80., 0.);
    let oncoming = put(&mut world, vec![west[0]], 150., 0.);
    let behind = put(&mut world, vec![west[0]], 143., 0.);
    for id in [lone, passing, far, oncoming, behind] {
        assert_eq!(offset(&world, id), 0.);
    }
    hold(&mut world, passing, 0.);
    assert!(offset(&world, lone) < -0.4);
    assert!(offset(&world, passing) > 0.4);
}

#[test]
fn a_queue_in_one_lane_opens_the_corridor_and_releases_it_gradually() {
    let (mut world, east, _) = road(2, 0);
    let lane = east[0];
    let first = put(&mut world, vec![lane], 160., 0.);
    let last = put(&mut world, vec![lane], 153., 0.);
    let full = offset(&world, first);
    assert!(full > 0.4 && offset(&world, last) > 0.4);
    let mut previous = full;
    for tenth in 1..=80 {
        hold(&mut world, first, tenth as f32 / 10.);
        let now = offset(&world, last);
        assert!(now <= previous && previous - now < 0.05);
        previous = now;
    }
    assert_eq!(previous, 0.);
    hold(&mut world, first, 0.);
    assert_eq!(offset(&world, last), full);
    set_motion(&mut world, first, 169., 0.);
    let part = offset(&world, last);
    assert!(part > 0. && part < full);
    set_motion(&mut world, first, 200., 0.);
    assert_eq!(offset(&world, last), 0.);
}

#[test]
fn a_queued_driver_can_still_move_over_for_a_turn() {
    let (graph, arms) = wide_crossroads();
    let west = &arms[WEST].0;
    let mut world = World::new(graph);
    put(&mut world, vec![west[0], arms[EAST].1[0]], 168., 0.);
    let id = put(&mut world, vec![west[0], arms[NORTH].1[0]], 160., 0.);
    let before = offset(&world, id);
    assert!(before > 0.4);
    world.step();
    assert_eq!(edge_of(&world, id), Some(west[1]));
    assert!((offset(&world, id) - LANE_WIDTH - before).abs() < 0.05);
    assert_eq!(run_for(&mut world, 60.).0.len(), 2);
}

#[test]
fn placement_survives_a_save_matches_the_brush_and_stops_at_the_turn() {
    let (graph, arms) = wide_crossroads();
    let lane = arms[WEST].0[1];
    let end = graph.edge(lane).lane_end();
    let mut world = World::new(graph);
    let id = put(
        &mut world,
        vec![lane, arms[NORTH].1[0]],
        end - STOP_MARGIN,
        0.,
    );
    put(&mut world, vec![lane], end - 8., 0.);
    let shift = offset(&world, id);
    assert!(shift < -0.4);
    let bytes = crate::save::save(&world, &crate::town::Town::new());
    let (mut loaded, _) = crate::save::load(&bytes).unwrap();
    assert_eq!(offset(&loaded, id), shift);
    let front = loaded.graph.lane_point(lane, end - STOP_MARGIN) + Vec2::Y * shift;
    assert_eq!(loaded.traffic_under(&[front], 0.1).len(), 1);
    set_motion(&mut loaded, id, end + 0.1, 1.);
    assert_eq!(offset(&loaded, id), 0.);
}

#[test]
fn freight_keeps_inside_its_lane() {
    let (mut world, east, _) = road(2, 0);
    let [van, truck] =
        [(east[0], VehicleClass::Van), (east[1], VehicleClass::Truck)].map(|(lane, class)| {
            world
                .spawn_at_with(vec![lane], Some(100.), None, 0., class)
                .unwrap()
        });
    for (id, width) in [(van, 2.15), (truck, 2.35)] {
        let shift = offset(&world, id).abs();
        assert!(shift > 0.4 && shift + width / 2. < LANE_WIDTH / 2.);
    }
}

#[test]
fn the_queue_on_a_bend_is_measured_across_the_lanes() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(100., 100.);
    let bend = crate::curve::Bezier::around(Vec2::ZERO, Vec2::new(100., 0.), Vec2::splat(100.));
    let segment = graph.add_segment_with(a, b, bend, 25., Lanes::one_way(3));
    let lanes = &graph.segment(segment).forward;
    let (right, left) = (lanes[0], lanes[2]);
    let at = graph.across(right, left, 120.);
    let mut world = World::new(graph);
    let car = put(&mut world, vec![right], 120., 0.);
    put(&mut world, vec![left], at + 12., 0.);
    assert!(offset(&world, car) > 0.6);
}

#[test]
fn two_cars_accelerating_abreast_do_not_open_a_corridor() {
    let (mut world, east, _) = road(2, 0);
    let cars = [0, 1].map(|i| put(&mut world, vec![east[i]], 130. + i as f32, 3.));
    for _ in 0..15 {
        world.step();
        for id in cars {
            assert_eq!(offset(&world, id), 0.);
        }
    }
}

#[test]
fn a_crawling_pair_keeps_to_the_side_across_short_pieces_of_road() {
    let mut graph = Graph::new();
    let nodes = [0., 100., 108., 116., 250.].map(|x| graph.add_node(x, 0.));
    let route: Vec<_> = nodes
        .windows(2)
        .map(|p| straight(&mut graph, p[0], p[1], Lanes::two_way(2)).0[0])
        .collect();
    let mut world = World::new(graph);
    // Keep the follower behind the slow car instead of overtaking.
    world.mobil.threshold = f32::INFINITY;
    let first = put(&mut world, route.clone(), 95., 1.);
    let last = put(&mut world, route.clone(), 87., 1.);
    for _ in 0..350 {
        hold(&mut world, first, 1.);
        world.step();
        for id in [first, last] {
            assert!(offset(&world, id) > 0.6, "at {} s", world.time());
        }
    }
    assert_eq!(edge_of(&world, last), route.last().copied());
}

#[test]
fn trucks_queuing_at_their_usual_gap_keep_to_the_side() {
    let mut graph = Graph::new();
    let nodes = [0., 200., 220., 240., 500.].map(|x| graph.add_node(x, 0.));
    let route: Vec<_> = nodes
        .windows(2)
        .map(|p| {
            let curve = crate::curve::Bezier::straight(graph.node(p[0]).pos, graph.node(p[1]).pos);
            let segment = graph.add_segment_with(p[0], p[1], curve, 25., Lanes::one_way(2));
            graph.segment(segment).forward[0]
        })
        .collect();
    let mut world = World::new(graph);
    let truck = VehicleClass::Truck;
    let first = world
        .spawn_at_with(vec![route[3]], Some(15.), None, 0., truck)
        .unwrap();
    let last = world
        .spawn_at_with(route.clone(), Some(150.), None, 0., truck)
        .unwrap();
    for _ in 0..600 {
        let leader = world.entities.query_one_mut::<&mut Motion>(first).unwrap();
        leader.pos = 15.;
        leader.speed = 0.;
        world.step();
    }
    let follower = world.entities.get::<&Motion>(last).unwrap();
    assert_eq!(edge_of(&world, last), Some(route[0]));
    assert!(
        follower.speed < 0.05 && (50.0..50.1).contains(&(255. - truck.length() - follower.pos)),
        "{follower:?}"
    );
    assert!(offset(&world, first) > 0.45 && offset(&world, last) > 0.45);
}

#[test]
fn the_queue_at_a_red_light_opens_and_closes_smoothly() {
    let (graph, arms) = wide_crossroads();
    let lane = arms[NORTH].0[0];
    let end = graph.edge(lane).lane_end();
    let node = graph.edge(lane).to;
    let mut world = World::new(graph);
    world.controls_mut().set_lights(node, true, 0.);
    let cars = [20., 35.].map(|back| put(&mut world, vec![lane, arms[WEST].1[0]], end - back, 7.));
    let mut last = [0.; 2];
    let mut peak = 0_f32;
    let mut stopped = false;
    for _ in 0..500 {
        world.step();
        let now = cars.map(|id| offset(&world, id));
        let speeds = cars.map(|id| world.entities.get::<&Motion>(id).unwrap().speed);
        if speeds.iter().all(|&s| s < 0.1) {
            stopped = true;
            assert!(now.iter().all(|&s| s > 0.6));
        }
        for i in 0..2 {
            peak = peak.max((last[i] - now[i]).abs());
        }
        last = now;
        if edge_of(&world, cars[1]) != Some(lane) {
            break;
        }
    }
    assert!(stopped);
    assert_eq!(edge_of(&world, cars[1]), Some(arms[WEST].1[0]));
    assert_eq!(last, [0.; 2]);
    assert!(peak < 0.1, "moved {peak} m in one step");
}

#[test]
fn the_gap_is_measured_from_the_back_of_the_vehicle_in_front() {
    let (mut world, east, _) = road(2, 0);
    let first = world
        .spawn_at_with(vec![east[1]], Some(150.), None, 0., VehicleClass::Truck)
        .unwrap();
    let last = put(&mut world, vec![east[0]], 132., 0.);
    assert!(offset(&world, last) > 0.65 && offset(&world, first) < -0.45);
}

#[test]
fn the_long_truck_gap_only_counts_in_the_same_lane_outside_town() {
    for (speed, level, lane, gap, queued) in [
        (25., 0, 0, 50., true),
        (25., 0, 1, 50., false),
        (25., 0, 0, 65., false),
        (14., 0, 0, 50., false),
        (14., 1, 0, 15., true),
        (14., 1, 0, 50., false),
    ] {
        let mut graph = Graph::new();
        let [a, b] = [0., 300.].map(|x| graph.add_node_at_level(x, 0., level));
        let curve = crate::curve::Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        let segment = graph.add_segment_with(a, b, curve, speed, Lanes::one_way(2));
        let lanes = graph.segment(segment).forward.clone();
        let mut world = World::new(graph);
        let truck = VehicleClass::Truck;
        let pair = [(0, 200.), (lane, 200. - truck.length() - gap)].map(|(i, pos)| {
            world
                .spawn_at_with(vec![lanes[i]], Some(pos), None, 0., truck)
                .unwrap()
        });
        for id in pair {
            let amount = offset(&world, id).abs();
            assert!(
                if queued { amount > 0.45 } else { amount == 0. },
                "{speed}, {level}, {lane}, {gap} gave {amount}"
            );
        }
    }
}

#[test]
fn a_queue_ends_at_a_real_junction() {
    let (graph, arms) = wide_crossroads();
    let (entry, exit) = (arms[WEST].0[0], arms[EAST].1[0]);
    let line = graph.edge(entry).lane_end();
    let start = graph.edge(exit).lane_start();
    let mut world = World::new(graph);
    let first = put(&mut world, vec![exit], start + 5., 0.);
    let last = put(&mut world, vec![entry, exit], line - STOP_MARGIN, 0.);
    for id in [first, last] {
        assert_eq!(offset(&world, id), 0.);
    }
}

#[test]
fn a_neighbour_pulling_out_or_parking_does_not_move_a_queue_all_at_once() {
    let (mut world, east, _) = road(2, 0);
    let waiting = put(&mut world, vec![east[0]], 150., 0.);
    let way = Way {
        edges: vec![east[1]],
        start: 145.,
        stop: 155.,
    };
    let other = world.spawn_way(way, 0.).unwrap();
    let mut previous = 0.;
    let mut peak = 0_f32;
    while edge_of(&world, other).is_some() && world.time() < 15. {
        stand(&mut world, waiting, 150.);
        hold(&mut world, other, 1.);
        world.step();
        let now = offset(&world, waiting);
        assert!(
            (now - previous).abs() < 0.1,
            "at {} s: {previous} to {now}",
            world.time()
        );
        peak = peak.max(now);
        previous = now;
    }
    assert!(peak > 0.5);
    assert_eq!(edge_of(&world, other), None);
    assert_eq!(previous, 0.);
}

#[test]
fn changing_lanes_on_a_bend_keeps_the_same_offset_at_the_stop_line() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(50., 50.);
    let c = graph.add_node(50., 150.);
    let d = graph.add_node(150., 50.);
    let bend = crate::curve::Bezier::around(Vec2::ZERO, Vec2::new(50., 0.), Vec2::splat(50.));
    let segment = graph.add_segment_with(a, b, bend, 14., Lanes::one_way(2));
    let [right, left] = graph.segment(segment).forward[..] else {
        unreachable!()
    };
    let exit = straight(&mut graph, b, c, Lanes::one_way(2)).0[0];
    graph.add_road(b, d, 14.);
    let line = graph.edge(left).lane_end();
    let mut world = World::new(graph);
    let id = put(&mut world, vec![left, exit], line - STOP_MARGIN, 0.);
    let behind = put(&mut world, vec![left, exit], line - 8., 0.);
    let before = offset(&world, id);
    assert!(before < -0.6);
    world.change_lanes(id, right);
    assert_eq!(edge_of(&world, id), Some(right));
    assert!(
        (offset(&world, id) + LANE_WIDTH - before).abs() < 0.05,
        "{before} to {}",
        offset(&world, id) + LANE_WIDTH
    );
    assert!(offset(&world, behind) < -0.6);
}

#[test]
fn setting_off_together_does_not_briefly_open_a_corridor() {
    let (mut world, east, _) = road(2, 0);
    let cars = [0, 1].map(|i| {
        world
            .spawn_way(
                Way {
                    edges: vec![east[i]],
                    start: 100.,
                    stop: 250.,
                },
                0.,
            )
            .unwrap()
    });
    for _ in 0..35 {
        world.step();
        for id in cars {
            assert_eq!(offset(&world, id), 0., "at {} s", world.time());
        }
    }
}
