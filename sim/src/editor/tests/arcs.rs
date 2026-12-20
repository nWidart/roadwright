use super::*;

#[test]
fn an_arc_past_a_half_circle_is_built_as_round_pieces_in_one_click() {
    let (graph, _) = street();
    let mut world = World::new(graph);
    let before = world.graph().clone();
    let east = node_at(world.graph(), point(200.0, 0.0));
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
    // Three quarters of a circle of 40 m to the right, round (200, 40):
    // the pointer is behind the end of the street.
    let end = round_from_the_street(270.0, 40.0);
    assert!(end.distance(point(160.0, 40.0)) < 1e-3);
    let plan = planned(&tool, world.graph(), end, NO_HELP);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!((plan.radius - 40.0).abs() < 0.01, "radius {}", plan.radius);
    // The preview is the whole arc: one line, with its whole length.
    let length = 40.0 * 270.0_f32.to_radians();
    assert!((plan.line.length() - length).abs() < 0.5);
    assert_eq!(plan.summary(), "188 m · Radius 40 m, 270°");
    assert!(plan.curve.direction(1.0).distance(Vec2::NEG_Y) < 1e-4);

    // One click builds it as three pieces of a quarter circle each.
    assert!(tool.click(&mut world, end, NO_HELP, SPEED));
    let graph = world.graph();
    let arc = built_since(graph, &before);
    assert_eq!(arc.len(), 3);
    assert_eq!(graph.segment(arc[0]).from, east);
    assert_round(graph, &arc, point(200.0, 40.0), 40.0);
    assert_smooth(graph, &arc);
    for &piece in &arc {
        let turn = turn_of(graph, piece);
        assert!((turn - 90.0).abs() < 0.1, "{turn}");
    }
    // A plain node between two pieces: each runs on into the next.
    let joint = graph.segment(arc[0]).to;
    assert_eq!(graph.segments_at(joint).len(), 2);
    assert_eq!(graph.carries_on(joint, arc[0]), Some(arc[1]));

    // The tool carries on from the pointer, the way the arc arrived.
    assert!(tool.carries_on());
    let next = planned(&tool, graph, point(160.0, 20.0), NO_HELP);
    assert_eq!(next.start, Anchor::Node(node_at(graph, end)));
    assert!(next.radius.is_infinite());
    assert!(next.curve.direction(0.0).distance(Vec2::NEG_Y) < 1e-4);

    // One undo takes the whole arc away, and the tool goes back to
    // where it started.
    assert!(world.undo());
    assert_eq!(world.graph().live_segments().count(), 1);
    tool.step_back(world.graph());
    let again = planned(&tool, world.graph(), end, NO_HELP);
    assert_eq!(again.start, Anchor::Node(east));
    assert_eq!(again.problem, None);
}

#[test]
fn an_arc_is_one_piece_up_to_a_third_of_a_circle_and_straight_past_300_degrees() {
    let (graph, _) = street();
    let arc = |degrees: f32, radius: f32| {
        let to = round_from_the_street(degrees, radius);
        from_the_street(&graph, to, NO_HELP)
    };
    let third = arc(120.0, 40.0);
    assert_eq!(third.problem, None);
    assert_eq!(pieces(&graph, &third), 1);
    assert!((third.radius - 40.0).abs() < 1.0, "radius {}", third.radius);
    // Two pieces of 75 degrees, and four of 75.
    let wider = arc(150.0, 40.0);
    assert_eq!(wider.problem, None);
    assert_eq!(pieces(&graph, &wider), 2);
    assert!((wider.radius - 40.0).abs() < 0.01);
    let most = arc(300.0, 40.0);
    assert_eq!(pieces(&graph, &most), 3);
    assert!((most.radius - 40.0).abs() < 0.01);
    // Further round, or tighter than a road can bend: a straight road.
    assert!(arc(310.0, 40.0).radius.is_infinite());
    assert!(arc(200.0, 8.0).radius.is_infinite());
    // Asked for straight: a straight road.
    let straight = Options {
        straight: true,
        ..NO_HELP
    };
    let to = round_from_the_street(270.0, 40.0);
    assert!(from_the_street(&graph, to, straight).radius.is_infinite());
}

#[test]
fn an_arc_that_the_budget_does_not_cover_all_of_is_not_built() {
    let (graph, _) = street();
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
    // Three pieces of 63 m each, and metres for two of them.
    let end = round_from_the_street(270.0, 40.0);
    let budget = world.budget_mut();
    budget.set_free(false);
    budget.add(130 - budget.metres());
    assert!(!tool.click(&mut world, end, NO_HELP, SPEED));
    assert_eq!(world.graph().live_segments().count(), 1);
    assert_eq!(world.budget().metres(), 130);
    // With metres for all of it, it is paid for once, and undo gives
    // it all back.
    world.budget_mut().add(70);
    assert!(tool.click(&mut world, end, NO_HELP, SPEED));
    assert_eq!(world.graph().live_segments().count(), 4);
    assert!((10..=12).contains(&world.budget().metres()));
    assert!(world.undo());
    assert_eq!(world.budget().metres(), 200);
}

#[test]
fn a_long_arc_makes_a_junction_where_it_crosses_a_road_and_keeps_clear_of_one_beside_it() {
    let (mut graph, _) = street();
    // A street across the arc an eighth of a circle round it, square on.
    let (inside, outside) = (graph.add_node(210.0, 30.0), graph.add_node(270.0, -30.0));
    graph.add_road(inside, outside, SPEED);
    let end = round_from_the_street(270.0, 40.0);
    let plan = from_the_street(&graph, end, NO_HELP);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.crossings.len(), 1);
    let crossing = round_from_the_street(45.0, 40.0);
    assert!(plan.crossings[0].point.distance(crossing) < 0.2);

    // It is cut at the junction, as any road is, and the rest of it is
    // laid as equal pieces of no more than a third of a circle.
    let before = graph.clone();
    build(&mut graph, &plan, SPEED);
    let junction = node_at(&graph, crossing);
    assert_eq!(graph.segments_at(junction).len(), 4);
    let arc: Vec<SegmentId> = built_since(&graph, &before)
        .into_iter()
        .filter(|&road| graph.segment(road).curve.tightest_radius().is_finite())
        .collect();
    assert_eq!(arc.len(), 3);
    assert_eq!(graph.segment(arc[0]).to, junction);
    assert_smooth(&graph, &arc);

    // A street close beside the far side of the arc: the whole arc is
    // refused, and the plan says where.
    let (mut graph, _) = street();
    let (west, east) = (graph.add_node(170.0, 84.0), graph.add_node(230.0, 84.0));
    graph.add_road(west, east, SPEED);
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
    let plan = planned(&tool, world.graph(), end, NO_HELP);
    let Some(Problem::Beside { at }) = plan.problem else {
        panic!("{:?}", plan.problem);
    };
    assert!(at.distance(point(200.0, 80.0)) < 25.0, "{at}");
    assert!(!tool.click(&mut world, end, NO_HELP, SPEED));
    assert_eq!(world.graph().live_segments().count(), 2);
}

#[test]
fn a_flipped_long_arc_is_one_one_way_road_towards_the_first_click() {
    let mut world = World::new(Graph::new());
    let mut tool = RoadTool::default();
    let flipped = Options {
        assist: false,
        ..flipped(1)
    };
    let [first, second] = [point(100.0, 0.0), point(200.0, 0.0)];
    tool.click(&mut world, first, flipped, SPEED);
    assert!(tool.click(&mut world, second, flipped, SPEED));
    let before = world.graph().clone();
    // The plan runs the way of the traffic: from the pointer round to
    // where the piece before starts.
    let third = round_from_the_street(270.0, 40.0);
    let plan = planned(&tool, world.graph(), third, flipped);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(plan.curve.start().distance(third) < 1e-3);
    assert!(plan.curve.direction(0.0).distance(Vec2::Y) < 1e-4);
    assert!(plan.curve.direction(1.0).distance(-Vec2::X) < 1e-4);
    assert!(tool.click(&mut world, third, flipped, SPEED));

    let graph = world.graph();
    let arc = built_since(graph, &before);
    assert_eq!(arc.len(), 3);
    assert_round(graph, &arc, point(200.0, 40.0), 40.0);
    assert_smooth(graph, &arc);
    for segment in graph.live_segments() {
        assert_eq!(graph.segment(segment).lanes(), Lanes::one_way(1));
    }
    let [first, third] = [first, third].map(|at| node_at(graph, at));
    assert!(can_drive(graph, third, first));
    assert!(!can_drive(graph, first, third));
    // The tool carries on from the pointer, back the way the traffic
    // comes.
    let next = planned(&tool, graph, point(160.0, 20.0), flipped);
    assert_eq!(next.end, Anchor::Node(third));
    assert!(next.curve.direction(1.0).distance(Vec2::Y) < 1e-4);
}

#[test]
fn a_long_arc_between_two_levels_climbs_in_the_piece_that_ends_at_the_pointer() {
    let (graph, _) = street();
    let world = World::new(graph);
    let before = world.graph().clone();
    let clicks = |radius: f32| {
        let end = round_from_the_street(270.0, radius);
        [(point(200.0, 0.0), 0), (end, 1)]
    };
    let (plan, built) = drawn_between_levels(&world, clicks(40.0), NO_HELP);
    assert_eq!(plan.levels, [0, 1]);
    let graph = built.graph();
    let arc = built_since(graph, &before);
    assert_eq!(levels_of(graph, &arc), [[0, 0], [0, 0], [0, 1]]);
    // The preview is as high as the road will be: flat, then a ramp.
    let heights = plan.heights();
    assert_eq!(heights.len(), plan.line.points().len());
    assert_eq!(heights[heights.len() / 2], 0.0);
    assert!((heights[heights.len() * 5 / 6] - 0.5).abs() < 0.05);
    assert_eq!(heights[heights.len() - 1], 1.0);

    // Drawn from its end, the piece at the pointer is the first of the
    // traffic, and still the one that climbs. A one-way road carries on a
    // one-way street, here one that runs west.
    let flipped = Options {
        assist: false,
        ..flipped(1)
    };
    let mut one_way = Graph::new();
    let [west, east] = [0.0, 200.0].map(|x| one_way.add_node(x, 0.0));
    straight(&mut one_way, east, west, Lanes::one_way(1));
    let one_way = World::new(one_way);
    let (plan, built) = drawn_between_levels(&one_way, clicks(40.0), flipped);
    assert_eq!(plan.levels, [1, 0]);
    let graph = built.graph();
    let arc = built_since(graph, one_way.graph());
    assert_eq!(levels_of(graph, &arc), [[1, 0], [0, 0], [0, 0]]);

    // The ramp has only that piece to climb in: 31 m of a tighter arc
    // is too steep, though the whole arc is 94 m.
    let mut tool = RoadTool::default();
    let mut world = World::new(before.clone());
    let [(from, _), (to, _)] = clicks(20.0);
    tool.click(&mut world, from, NO_HELP, SPEED);
    let up = Options {
        level: 1,
        ..NO_HELP
    };
    let steep = planned(&tool, world.graph(), to, up);
    let Some(Problem::Steep { at, length, .. }) = steep.problem else {
        panic!("{:?}", steep.problem);
    };
    assert!((length - 31.4).abs() < 0.5, "{length}");
    assert!(
        at.distance(round_from_the_street(225.0, 20.0)) < 1.0,
        "{at}"
    );
}
