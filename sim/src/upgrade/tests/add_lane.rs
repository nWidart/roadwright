use super::*;

/// A street east along the x axis, through a node at each of `xs`,
/// with one lane each way. Each piece runs east, or west where `west`
/// says.
fn street_through(xs: &[f32], west: &[bool]) -> World {
    let mut graph = Graph::new();
    let nodes: Vec<NodeId> = xs.iter().map(|&x| graph.add_node(x, 0.0)).collect();
    for (at, pair) in nodes.windows(2).enumerate() {
        let (from, to) = match west.get(at) == Some(&true) {
            true => (pair[1], pair[0]),
            false => (pair[0], pair[1]),
        };
        let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
        graph.add_segment_with(from, to, line, SPEED, Lanes::two_way(1));
    }
    World::new(graph)
}

/// Plans a lane by the kerb from `start` to `end` and builds it.
fn add_lane(world: &mut World, start: Vec2, end: Vec2) -> AddLane {
    let plan = plan_add_lane(world.graph(), &Town::new(), start, end, 1.0).expect("a road there");
    assert!(build_add_lane(world, &plan), "{:?}", plan.upgrade.problem);
    plan
}

/// Every road, west to east, as where it starts and ends along the x
/// axis, rounded to a metre, and its lanes east and west.
fn pieces(graph: &Graph) -> Vec<(f32, f32, u8, u8)> {
    let mut pieces: Vec<(f32, f32, u8, u8)> = (graph.live_segments())
        .map(|segment| {
            let road = graph.segment(segment);
            let [a, b] = [road.from, road.to].map(|node| graph.node(node).pos.x.round());
            let lanes = road.lanes();
            match a < b {
                true => (a, b, lanes.forward, lanes.backward),
                false => (b, a, lanes.backward, lanes.forward),
            }
        })
        .collect();
    pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
    pieces
}

#[test]
fn the_road_is_found_from_beside_its_kerb_where_the_lane_would_go() {
    let world = street_through(&[0.0, 200.0], &[]);
    let graph = world.graph();
    // The kerb is 3.5 m out; the new lane would reach 7 m out.
    let beside = point(100.0, 6.0);
    assert_eq!(graph.nearest_segment(beside, 1.0), None);
    let found = road_side_at(graph, beside, 1.0).map(|(_, along, right)| (along, right));
    assert_eq!(found, Some((100.0, true)));
    assert_eq!(
        road_side_at(graph, point(100.0, -7.5), 1.0).map(|f| f.2),
        Some(false)
    );
    assert_eq!(road_side_at(graph, point(100.0, 8.5), 1.0), None);
}

#[test]
fn of_two_roads_side_by_side_the_one_whose_kerb_is_nearer_is_found() {
    let mut graph = Graph::new();
    let nodes =
        [(0.0, 0.0), (200.0, 0.0), (0.0, 14.0), (200.0, 14.0)].map(|(x, y)| graph.add_node(x, y));
    let near = graph.add_segment_with(
        nodes[0],
        nodes[1],
        Bezier::straight(point(0.0, 0.0), point(200.0, 0.0)),
        SPEED,
        Lanes::two_way(1),
    );
    let wide = graph.add_segment_with(
        nodes[2],
        nodes[3],
        Bezier::straight(point(0.0, 14.0), point(200.0, 14.0)),
        SPEED,
        Lanes::two_way(2),
    );
    // Between their kerbs, 3.5 m apart: nearer the kerb of the street,
    // then nearer that of the wider road.
    assert_eq!(
        road_side_at(&graph, point(100.0, 4.5), 1.0).map(|f| f.0),
        Some(near)
    );
    assert_eq!(
        road_side_at(&graph, point(100.0, 6.0), 1.0).map(|f| f.0),
        Some(wide)
    );
}

#[test]
fn before_the_first_click_the_plan_shows_only_where_the_lane_starts() {
    let world = street_through(&[0.0, 200.0], &[]);
    let at = point(100.0, 5.0);
    let plan = plan_add_lane(world.graph(), &Town::new(), at, at, 1.0).expect("a road");
    assert!(plan.stretches.is_empty());
    assert!(plan.strip.is_empty());
    assert!(!plan.buildable());
    assert_eq!(plan.upgrade.problem, None);
    assert!(
        plan.anchor.distance(point(100.0, 3.5)) < 1e-3,
        "{}",
        plan.anchor
    );
    assert!(plan.outward.distance(point(0.0, 1.0)) < 1e-3);
}

#[test]
fn a_lane_too_short_cannot_be_built() {
    let world = street_through(&[0.0, 200.0], &[]);
    let plan = plan_add_lane(
        world.graph(),
        &Town::new(),
        point(100.0, 5.0),
        point(110.0, 5.0),
        1.0,
    )
    .expect("a road");
    assert_eq!(plan.upgrade.problem, Some(Trouble::Short));
    assert!(!plan.buildable());
}

#[test]
fn a_lane_along_the_middle_of_a_street_leaves_its_ends_as_they_were() {
    let mut world = street_through(&[0.0, 300.0], &[]);
    // On the south side, eastbound traffic gets the lane; dragged west.
    let plan = add_lane(&mut world, point(200.0, 5.0), point(100.0, 6.0));
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 100.0, 1, 1),
            (100.0, 200.0, 2, 1),
            (200.0, 300.0, 1, 1)
        ]
    );
    // The strip runs down the middle of the new lane, and the anchor
    // is on the kerb where the pointer is.
    assert!(
        plan.strip
            .iter()
            .all(|p| (p.y - 5.25).abs() < 1e-3 && (99.9..=200.1).contains(&p.x))
    );
    assert!(
        plan.anchor.distance(point(100.0, 3.5)) < 1e-3,
        "{}",
        plan.anchor
    );

    // The north side gets a lane for westbound traffic.
    add_lane(&mut world, point(150.0, -5.0), point(250.0, -5.0));
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 100.0, 1, 1),
            (100.0, 150.0, 2, 1),
            (150.0, 200.0, 2, 2),
            (200.0, 250.0, 1, 2),
            (250.0, 300.0, 1, 1)
        ]
    );
}

#[test]
fn a_lane_that_would_end_near_the_end_of_a_road_runs_to_it() {
    let mut world = street_through(&[0.0, 300.0], &[]);
    add_lane(&mut world, point(10.0, 5.0), point(100.0, 5.0));
    assert_eq!(
        pieces(world.graph()),
        [(0.0, 100.0, 2, 1), (100.0, 300.0, 1, 1)]
    );
    // Each new end is no nearer than `SNAP` to an end of the road.
    add_lane(&mut world, point(110.0, -5.0), point(290.0, -5.0));
    assert_eq!(
        pieces(world.graph()),
        [(0.0, 100.0, 2, 1), (100.0, 300.0, 1, 2)]
    );
    add_lane(&mut world, point(150.0, 5.0), point(280.0, 5.0));
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 100.0, 2, 1),
            (100.0, 150.0, 1, 2),
            (150.0, 280.0, 2, 2),
            (280.0, 300.0, 1, 2)
        ]
    );
}

#[test]
fn a_lane_runs_on_through_a_plain_join_on_the_same_side_of_the_traffic() {
    // The second piece runs west, so eastbound traffic drives its
    // lanes back.
    let mut world = street_through(&[0.0, 100.0, 300.0], &[false, true]);
    let plan = add_lane(&mut world, point(50.0, 5.0), point(200.0, 5.0));
    assert_eq!(plan.stretches.len(), 2);
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 50.0, 1, 1),
            (50.0, 100.0, 2, 1),
            (100.0, 200.0, 2, 1),
            (200.0, 300.0, 1, 1)
        ]
    );
    // One strip, on the south side all along, from west to east.
    assert!(
        plan.strip.iter().all(|p| (p.y - 5.25).abs() < 1e-3),
        "{:?}",
        plan.strip
    );
    assert!(
        plan.strip
            .windows(2)
            .all(|pair| pair[1].x >= pair[0].x - 1e-3)
    );
}

#[test]
fn a_lane_that_reaches_the_lane_beside_a_slip_road_makes_it_longer() {
    let (graph, nodes, _) = road_with_a_slip_road(2);
    let mut world = World::new(graph);
    // Pointed on into the road with the lane, the lane stops where it
    // starts and runs on into it.
    let plan = add_lane(&mut world, point(30.0, 5.0), point(150.0, 5.0));
    assert!(plan.extends);
    let slip_lane = Lanes::one_way(2).with_lane_by_kerb(true);
    assert_eq!(plan.upgrade.lanes, slip_lane);
    assert_eq!(plan.stretches.len(), 1);
    let graph = world.graph();
    let cut = (graph.live_nodes())
        .find(|&node| graph.node(node).pos.distance(point(30.0, 0.0)) < 0.5)
        .expect("a cut where the lane starts");
    let lanes = |a, b| graph.segment(road_between(graph, a, b)).lanes();
    assert_eq!(lanes(nodes[0], cut), Lanes::one_way(2));
    assert_eq!(lanes(cut, nodes[1]), slip_lane);
    // Each lane of the new piece runs on into the same lane beside the
    // slip road, with no step between them.
    let new = graph.segment(road_between(graph, cut, nodes[1]));
    let beside = graph.segment(road_between(graph, nodes[1], nodes[2]));
    for (&entry, &exit) in new.forward.iter().zip(&beside.forward) {
        let exits: Vec<EdgeId> = graph.turns(entry).iter().map(|turn| turn.exit).collect();
        assert_eq!(exits, [exit]);
        let (entry, exit) = (graph.edge(entry), graph.edge(exit));
        let step = (entry.path.point_at(entry.length)).distance(exit.path.point_at(0.0));
        assert!(step < 0.01, "a step of {step} m");
    }
    // The strip lies where the lane beside the slip road lies.
    assert!(plan.strip.iter().all(|p| (p.y - 5.25).abs() < 1e-3));
}

#[test]
fn a_lane_that_stops_short_of_a_lane_ahead_does_not_extend_it() {
    let (graph, _, _) = road_with_a_slip_road(2);
    let plan = plan_add_lane(
        &graph,
        &Town::new(),
        point(20.0, 5.0),
        point(60.0, 5.0),
        1.0,
    )
    .expect("a road");
    assert!(!plan.extends);
    assert_eq!(plan.upgrade.lanes, Lanes::one_way(3));
}

/// Two lanes east as far as x = 200, then one, and one lane west.
const WIDE: Lanes = Lanes {
    forward: 2,
    backward: 1,
    added: 0,
    bus: [false; 2],
};

/// A street with `WIDE` lanes from x = 0 to 200, and one lane each way
/// from there to 300.
fn street_with_a_lane_that_ends() -> Graph {
    let mut graph = Graph::new();
    let nodes = [0.0, 200.0, 300.0].map(|x| graph.add_node(x, 0.0));
    for (pair, lanes) in nodes.windows(2).zip([WIDE, Lanes::two_way(1)]) {
        let line = Bezier::straight(graph.node(pair[0]).pos, graph.node(pair[1]).pos);
        graph.add_segment_with(pair[0], pair[1], line, SPEED, lanes);
    }
    graph
}

#[test]
fn a_lane_started_inside_the_lane_beside_a_slip_road_makes_it_longer() {
    let (graph, nodes, _) = road_with_a_slip_road(2);
    let mut world = World::new(graph);
    // Clicked first in the lane beside the slip road, then back along
    // the road: the lane runs back from where it starts now.
    let plan = add_lane(&mut world, point(150.0, 5.0), point(30.0, 5.0));
    assert!(plan.extends);
    let slip_lane = Lanes::one_way(2).with_lane_by_kerb(true);
    assert_eq!(plan.upgrade.lanes, slip_lane);
    let graph = world.graph();
    let cut = (graph.live_nodes())
        .find(|&node| graph.node(node).pos.distance(point(30.0, 0.0)) < 0.5)
        .expect("a cut where the lane starts");
    let lanes = |a, b| graph.segment(road_between(graph, a, b)).lanes();
    assert_eq!(lanes(nodes[0], cut), Lanes::one_way(2));
    assert_eq!(lanes(cut, nodes[1]), slip_lane);
    assert_eq!(lanes(nodes[1], nodes[2]), slip_lane);
}

#[test]
fn a_lane_started_inside_a_lane_a_street_has_makes_it_longer() {
    let graph = street_with_a_lane_that_ends();
    let mut world = World::new(graph);
    // Before the first click, the lane would start where the lane the
    // street has ends.
    let ready = plan_add_lane(
        world.graph(),
        &Town::new(),
        point(150.0, 5.0),
        point(150.0, 5.0),
        1.0,
    )
    .expect("a road");
    assert!(
        ready.anchor.distance(point(200.0, 3.5)) < 0.5,
        "{}",
        ready.anchor
    );
    // Clicked on the street's own lane, on that side, it is the same.
    let plan = add_lane(&mut world, point(150.0, 2.0), point(270.0, 5.0));
    assert!(plan.extends);
    assert_eq!(plan.upgrade.lanes, WIDE);
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 200.0, 2, 1),
            (200.0, 270.0, 2, 1),
            (270.0, 300.0, 1, 1)
        ]
    );
}

#[test]
fn a_lane_started_beyond_the_kerb_of_a_wider_street_is_one_more() {
    let graph = street_with_a_lane_that_ends();
    let plan = plan_add_lane(
        &graph,
        &Town::new(),
        point(150.0, 9.0),
        point(50.0, 9.0),
        1.0,
    )
    .expect("a road");
    assert!(!plan.extends);
    assert_eq!(plan.upgrade.lanes.forward, 3);
}

#[test]
fn a_lane_runs_back_into_a_lane_a_street_has_behind_it() {
    let graph = street_with_a_lane_that_ends();
    let mut world = World::new(graph);
    let plan = add_lane(&mut world, point(270.0, 5.0), point(100.0, 5.0));
    assert!(plan.extends);
    assert_eq!(
        pieces(world.graph()),
        [
            (0.0, 200.0, 2, 1),
            (200.0, 270.0, 2, 1),
            (270.0, 300.0, 1, 1)
        ]
    );
}

#[test]
fn a_lane_stops_before_a_road_with_the_most_lanes_that_way() {
    let mut graph = Graph::new();
    let nodes = [0.0, 100.0, 200.0].map(|x| graph.add_node(x, 0.0));
    let full = Lanes {
        forward: MOST_LANES,
        backward: 1,
        added: 0,
        bus: [false; 2],
    };
    for (pair, lanes) in nodes.windows(2).zip([Lanes::two_way(1), full]) {
        let line = Bezier::straight(graph.node(pair[0]).pos, graph.node(pair[1]).pos);
        graph.add_segment_with(pair[0], pair[1], line, SPEED, lanes);
    }
    let mut world = World::new(graph);
    // Hovered, the full road has no room for a lane that way.
    let town = Town::new();
    assert!(
        plan_add_lane(
            world.graph(),
            &town,
            point(150.0, 15.0),
            point(150.0, 15.0),
            1.0
        )
        .is_none()
    );
    let plan = add_lane(&mut world, point(40.0, 5.0), point(180.0, 5.0));
    assert_eq!(plan.stretches.len(), 1);
    assert_eq!(
        pieces(world.graph())[..2],
        [(0.0, 40.0, 1, 1), (40.0, 100.0, 2, 1)]
    );
}

#[test]
fn a_lane_added_along_part_of_a_street_comes_off_again_in_one_undo() {
    let mut world = street_through(&[0.0, 300.0], &[]);
    let road = world.graph().live_segments().next().expect("a road");
    add_lane(&mut world, point(100.0, 5.0), point(200.0, 5.0));
    assert_eq!(world.graph().live_nodes().count(), 4);
    assert!(world.undo());
    assert!(!world.can_undo());
    assert!(world.graph().segment_is_live(road));
    assert_eq!(pieces(world.graph()), [(0.0, 300.0, 1, 1)]);
    assert_eq!(world.graph().live_nodes().count(), 2);
    assert!(world.redo());
    assert_eq!(pieces(world.graph()).len(), 3);
}

#[test]
fn traffic_drives_through_a_lane_added_along_part_of_a_street() {
    let mut world = street_through(&[0.0, 600.0], &[]);
    // Cars on the street first, so that some are on the stretch when
    // it is rebuilt.
    let road = world
        .graph()
        .segment(world.graph().live_segments().next().unwrap())
        .clone();
    let mut spawned = 0;
    let mut spawn = |world: &mut World, ways: [&EdgeId; 2]| {
        for &lane in ways {
            spawned += usize::from(world.spawn(vec![lane]).is_ok());
        }
    };
    for step in 0..200 {
        if step % 20 == 0 {
            spawn(&mut world, [&road.forward[0], &road.backward[0]]);
        }
        world.step();
    }
    add_lane(&mut world, point(200.0, 5.0), point(400.0, 5.0));
    let graph = world.graph();
    let [west, east] = [0.0, 600.0].map(|x| {
        graph
            .live_nodes()
            .find(|&node| graph.node(node).pos.x == x)
            .expect("an end")
    });
    let free = |edge| graph.free_flow_time(edge);
    let routes = [
        route::shortest_route(graph, west, east, free).expect("a way east"),
        route::shortest_route(graph, east, west, free).expect("a way west"),
    ];
    let mut arrived = 0;
    for step in 0..4000 {
        if step < 1000 && step % 25 == 0 {
            for route in &routes {
                spawned += usize::from(world.spawn(route.clone()).is_ok());
            }
        }
        world.step();
        arrived += world.arrivals().len();
    }
    assert!(spawned >= 40, "only {spawned} spawned");
    assert_eq!(arrived, spawned, "{} still driving", world.vehicle_count());
}
