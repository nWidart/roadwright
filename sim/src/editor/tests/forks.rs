use super::*;

#[test]
fn roads_drawn_from_the_end_of_a_wide_one_way_road_split_it_lane_by_lane() {
    // Three lanes east, ending 200 m along.
    let mut graph = Graph::new();
    let (start, fork) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
    let curve = Bezier::straight(Vec2::ZERO, point(200.0, 0.0));
    graph.add_segment_with(start, fork, curve, SPEED, Lanes::one_way(3));
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    let at_fork = point(201.0, 1.0);

    // Two lanes carry on, bearing left.
    tool.click(&mut world, at_fork, one_way(2), SPEED);
    assert!(tool.click(&mut world, point(400.0, -40.0), one_way(2), SPEED));
    tool.stop();
    // One lane bears right from the same end: a split, previewed lane by
    // lane before it is built.
    tool.click(&mut world, at_fork, one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(400.0, 40.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    let to_new = plan.links.iter().filter(|(_, new)| *new).count();
    assert_eq!((plan.links.len(), to_new), (3, 1));
    assert!(tool.click(&mut world, point(400.0, 40.0), one_way(1), SPEED));

    let graph = world.graph();
    let three = lanes_between(graph, point(0.0, 0.0), point(200.0, 0.0));
    let two = lanes_between(graph, point(200.0, 0.0), point(400.0, -40.0));
    let one = lanes_between(graph, point(200.0, 0.0), point(400.0, 40.0));
    assert_eq!(exits(graph, three[0]), one);
    assert_eq!(exits(graph, three[1]), [two[0]]);
    assert_eq!(exits(graph, three[2]), [two[1]]);

    // A two-way road cannot leave that close to the others.
    let mut tool = RoadTool::default();
    tool.click(&mut world, at_fork, HELP, SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(400.0, 20.0), HELP) else {
        panic!("not drawing");
    };
    is(&plan, |problem| {
        matches!(problem, Problem::TooShallow { .. })
    });
}

#[test]
fn a_branch_that_never_comes_apart_from_the_other_cannot_be_built() {
    let mut graph = Graph::new();
    let [start, fork, end] =
        [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
    let along = |a: NodeId, b: NodeId, graph: &Graph| {
        Bezier::straight(graph.node(a).pos, graph.node(b).pos)
    };
    let trunk = along(start, fork, &graph);
    graph.add_segment_with(start, fork, trunk, SPEED, Lanes::one_way(3));
    let branch = along(fork, end, &graph);
    graph.add_segment_with(fork, end, branch, SPEED, Lanes::one_way(2));
    let straight_on = Options {
        straight: true,
        assist: false,
        // Short of the branch's kerb, so as not to join it.
        reach: 1.0,
        ..one_way(1)
    };
    let plan = plan(
        &graph,
        Anchor::Node(fork),
        None,
        point(300.0, 6.0),
        straight_on,
    );
    is(&plan, |problem| matches!(problem, Problem::Beside { .. }));
}

#[test]
fn an_on_ramp_drawn_onto_the_start_of_a_wide_road_joins_it_lane_by_lane() {
    // Two lanes east into a junction, and three on from there.
    let mut graph = Graph::new();
    let [start, join, end] =
        [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
    for (a, b, lanes) in [(start, join, 2), (join, end, 3)] {
        let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, curve, SPEED, Lanes::one_way(lanes));
    }
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();

    // From the south-west onto the junction: the ramp curves round to
    // run into the wide road.
    tool.click(&mut world, point(-200.0, 60.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(1.0, 1.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.end, Anchor::Node(join));
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert_eq!(plan.links.iter().filter(|(_, new)| *new).count(), 1);
    assert!(tool.click(&mut world, point(1.0, 1.0), one_way(1), SPEED));

    let graph = world.graph();
    let main = lanes_between(graph, point(-200.0, 0.0), point(0.0, 0.0));
    let ramp = lanes_between(graph, point(-200.0, 60.0), point(0.0, 0.0));
    let wide = lanes_between(graph, point(0.0, 0.0), point(200.0, 0.0));
    assert_eq!(exits(graph, ramp[0]), [wide[0]]);
    assert_eq!(exits(graph, main[0]), [wide[1]]);
    assert_eq!(exits(graph, main[1]), [wide[2]]);
}

/// A one-way road east along the x axis, in two pieces that meet at a node
/// 200 m along, in a world.
fn one_way_in_two_pieces() -> World {
    let mut graph = Graph::new();
    let [start, middle, end] = [0.0, 200.0, 400.0].map(|x| graph.add_node(x, 0.0));
    for (a, b) in [(start, middle), (middle, end)] {
        straight(&mut graph, a, b, Lanes::one_way(1));
    }
    World::new(graph)
}

#[test]
fn a_branch_drawn_off_to_the_left_of_a_one_way_road_leaves_straight_not_round() {
    let mut world = one_way_in_two_pieces();
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(200.0, 0.0), one_way(1), SPEED);
    // Ahead and off to one side, it leaves along the traffic and bends
    // away.
    let ahead = planned(&tool, world.graph(), point(320.0, -60.0), one_way(1));
    assert_eq!(ahead.problem, None, "{}", ahead.summary());
    assert!(ahead.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    // Off to the left and back, as an exit to the left: straight for the
    // pointer, not round in a loop to run with the traffic first.
    let to = point(170.0, -80.0);
    let left = planned(&tool, world.graph(), to, one_way(1));
    assert_eq!(left.problem, None, "{}", left.summary());
    assert!(left.radius.is_infinite(), "radius {}", left.radius);
    assert!(left.curve.end().distance(to) < 1e-3);
    assert!(tool.click(&mut world, to, one_way(1), SPEED));

    // So too onto it from the left: a road drawn to the node from there
    // arrives straight, and one from behind arrives along the traffic.
    let mut world = one_way_in_two_pieces();
    let node = Anchor::Node(node_at(world.graph(), point(200.0, 0.0)));
    let from = |x: f32, y: f32| {
        let start = Anchor::Free(point(x, y));
        plan(world.graph(), start, None, point(200.0, 0.0), one_way(1))
    };
    let left = from(230.0, -80.0);
    assert_eq!((left.end, left.problem), (node, None));
    assert!(left.radius.is_infinite(), "radius {}", left.radius);
    let behind = from(80.0, -60.0);
    assert_eq!((behind.end, behind.problem), (node, None));
    assert!(behind.curve.direction(1.0).distance(Vec2::X) < 1e-4);
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(230.0, -80.0), one_way(1), SPEED);
    assert!(tool.click(&mut world, point(200.0, 0.0), one_way(1), SPEED));
}

#[test]
fn a_piece_that_bends_round_into_a_one_way_road_arrives_along_its_traffic() {
    // The last piece of a ramp comes down from the north and bends round
    // to the node: drawn straight, it would come in steeply, but round its
    // bend it arrives within the slip angle, so it merges smoothly.
    let world = one_way_in_two_pieces();
    let node = Anchor::Node(node_at(world.graph(), point(200.0, 0.0)));
    let chord = crate::curve::unit_vector(65f32.to_radians());
    let start = Anchor::Free(point(200.0, 0.0) - chord * 60.0);
    let heading = crate::curve::unit_vector(100f32.to_radians());
    let ramp = plan(
        world.graph(),
        start,
        Some(heading),
        point(200.0, 0.0),
        one_way(1),
    );
    assert_eq!((ramp.end, ramp.problem), (node, None));
    assert!(
        ramp.curve.direction(1.0).distance(Vec2::X) < 1e-4,
        "{}",
        ramp.curve.direction(1.0)
    );
}
