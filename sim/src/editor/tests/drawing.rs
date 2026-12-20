use super::*;

#[test]
fn pointer_attaches_to_junctions_first_then_roads() {
    let (graph, segment) = street();
    let west = graph.segment(segment).from;
    assert_eq!(anchor_at(&graph, point(3.0, 4.0), 6.0), Anchor::Node(west));
    assert_eq!(
        anchor_at(&graph, point(80.0, 4.0), 6.0),
        Anchor::Road {
            segment,
            along: 80.0
        }
    );
    assert_eq!(
        anchor_at(&graph, point(80.0, 9.0), 6.0),
        Anchor::Free(point(80.0, 9.0))
    );
    // Near a dead end, but out of reach of it: the road, as the dead
    // end takes no room from it.
    assert_eq!(
        anchor_at(&graph, point(9.0, 1.0), 6.0),
        Anchor::Road {
            segment,
            along: 9.0
        }
    );

    // On the road inside a junction, or nearly: the junction. A street
    // joins from the north at x = 100, and its junction takes 5.5 m of
    // the street either side.
    let mut graph = graph;
    let (middle, north) = (graph.add_node(100.0, 0.0), graph.add_node(100.0, -80.0));
    cut_at(&mut graph, segment, middle);
    graph.add_road(middle, north, SPEED);
    assert_eq!(
        anchor_at(&graph, point(106.0, 5.0), 6.0),
        Anchor::Node(middle)
    );
    assert!(matches!(
        anchor_at(&graph, point(107.0, 5.0), 6.0),
        Anchor::Road { along, .. } if (along - 7.0).abs() < 1e-3
    ));
}

#[test]
fn road_ending_on_another_cuts_it_and_undo_puts_it_back() {
    let (graph, segment) = street();
    let mut world = World::new(graph);
    let plan = free_plan(world.graph(), point(80.0, 100.0), point(80.0, 2.0), NO_HELP);
    assert_eq!(plan.problem, None);
    assert_eq!(
        plan.end,
        Anchor::Road {
            segment,
            along: 80.0
        }
    );
    assert_eq!(plan.meets_at.map(f32::round), Some(90.0));
    assert_eq!(plan.summary(), "100 m");

    let built = world.edit(|graph| build(graph, &plan, SPEED));
    let graph = world.graph();
    assert!(!graph.segment_is_live(segment));
    assert_eq!(graph.live_segments().count(), 3);
    assert!(graph.node(built.end).pos.distance(point(80.0, 0.0)) < 1e-3);
    assert_eq!(graph.segments_at(built.end).len(), 3);
    // From the far end of the new road to both ends of the old one.
    let top = graph
        .live_nodes()
        .find(|&node| graph.node(node).pos.y == 100.0)
        .unwrap();
    assert!(can_drive(graph, top, NodeId(0)) && can_drive(graph, NodeId(1), top));

    assert!(world.undo());
    let graph = world.graph();
    assert!(graph.segment_is_live(segment));
    assert_eq!(graph.live_segments().count(), 1);
    assert_eq!(graph.live_nodes().count(), 2);
    assert!(world.redo());
    assert_eq!(world.graph().live_segments().count(), 3);
    assert!(!world.redo());
}

#[test]
fn road_drawn_across_others_makes_a_junction_with_each() {
    let (mut graph, _) = street();
    let (west, east) = (graph.add_node(0.0, 60.0), graph.add_node(200.0, 60.0));
    graph.add_road(west, east, SPEED);

    let plan = free_plan(&graph, point(100.0, -40.0), point(100.0, 100.0), NO_HELP);
    assert_eq!(plan.problem, None);
    let places: Vec<Vec2> = plan
        .crossings
        .iter()
        .map(|crossing| crossing.point)
        .collect();
    assert_eq!(places.len(), 2);
    assert!(places[0].distance(point(100.0, 0.0)) < 1e-3, "{places:?}");
    assert!(places[1].distance(point(100.0, 60.0)) < 1e-3, "{places:?}");

    let (edit, _) = build(&mut graph, &plan, SPEED);
    // Two streets cut in two, and the new road in three pieces.
    assert_eq!(edit.removed_segments.len(), 2);
    assert_eq!(edit.added_segments.len(), 7);
    assert_eq!(edit.added_nodes.len(), 4);
    assert_eq!(graph.live_segments().count(), 7);
    let crossroads = graph
        .live_nodes()
        .filter(|&node| graph.segments_at(node).len() == 4)
        .count();
    assert_eq!(crossroads, 2);
    let bottom = graph
        .live_nodes()
        .find(|&node| graph.node(node).pos.y == 100.0)
        .unwrap();
    assert!(can_drive(&graph, west, bottom) && can_drive(&graph, bottom, NodeId(1)));
}

#[test]
fn road_drawn_through_a_junction_joins_it() {
    let mut graph = Graph::new();
    let nodes: Vec<NodeId> = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (100.0, 80.0)]
        .iter()
        .map(|&(x, y)| graph.add_node(x, y))
        .collect();
    for (a, b) in [(0, 1), (1, 2), (1, 3)] {
        graph.add_road(nodes[a], nodes[b], SPEED);
    }
    let plan = free_plan(&graph, point(40.0, -60.0), point(160.0, 60.0), NO_HELP);
    assert_eq!(plan.problem, None);
    assert_eq!(plan.crossings.len(), 1);
    assert_eq!(plan.crossings[0].on, Anchor::Node(nodes[1]));
    build(&mut graph, &plan, SPEED);
    assert_eq!(graph.segments_at(nodes[1]).len(), 5);
    // Too sharp against one of the roads there.
    let sliver = free_plan(&graph, point(0.0, 20.0), point(200.0, -20.0), NO_HELP);
    assert!(matches!(sliver.problem, Some(Problem::TooShallow { .. })));
}

#[test]
fn help_squares_a_road_up_and_no_help_leaves_it_alone() {
    let (graph, segment) = street();
    // Nearly, but not quite, straight down onto the street.
    let (from, to) = (point(80.0, 100.0), point(83.0, 1.0));
    let helped = free_plan(&graph, from, to, HELP);
    assert_eq!(
        helped.end,
        Anchor::Road {
            segment,
            along: 80.0
        }
    );
    assert!(helped.guide.is_some());
    let alone = free_plan(&graph, from, to, NO_HELP);
    assert_eq!(
        alone.end,
        Anchor::Road {
            segment,
            along: 83.0
        }
    );

    // Leaving the street at 87 degrees becomes 90; at 70 it is left alone.
    let start = Anchor::Road {
        segment,
        along: 80.0,
    };
    let squared = plan(&graph, start, None, point(85.0, 100.0), HELP);
    assert!(squared.curve.end().distance(point(80.0, 100.0)) < 0.2);
    assert_eq!(squared.leaves_at.map(f32::round), Some(90.0));
    let slanted = plan(&graph, start, None, point(116.0, 100.0), HELP);
    assert_eq!(slanted.curve.end(), point(116.0, 100.0));
    assert_eq!(slanted.guide, None);
}

#[test]
fn road_continuing_another_leaves_it_smoothly() {
    let (graph, segment) = street();
    let east = graph.segment(segment).to;
    let heading = dead_end_heading(&graph, east, HELP.lanes);
    assert_eq!(heading, Some(Vec2::X));

    // Off to one side: an arc that starts out along the street.
    let bend = plan(
        &graph,
        Anchor::Node(east),
        heading,
        point(260.0, 60.0),
        HELP,
    );
    assert_eq!(bend.problem, None);
    assert!(bend.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    assert!((bend.radius - 60.0).abs() < 1.0, "radius {}", bend.radius);
    assert_eq!(bend.leaves_at.map(f32::round), Some(180.0));
    // Nearly straight on: exactly straight on.
    let ahead = plan(&graph, Anchor::Node(east), heading, point(300.0, 4.0), HELP);
    assert_eq!(ahead.curve.end(), point(300.0, 0.0));
    assert!(ahead.radius.is_infinite());
    // Asked for straight: a straight road.
    let straight = Options {
        straight: true,
        ..HELP
    };
    let corner = plan(
        &graph,
        Anchor::Node(east),
        heading,
        point(260.0, 60.0),
        straight,
    );
    assert!(corner.radius.is_infinite());
    // Behind the end of the street: an arc all the same, round past a
    // half circle.
    let back = plan(
        &graph,
        Anchor::Node(east),
        heading,
        point(150.0, 80.0),
        HELP,
    );
    assert!((back.radius - 55.6).abs() < 0.1, "radius {}", back.radius);
    assert_eq!(back.problem, None);
    // Too tight to be a bend: straight rather than refused.
    let tight = plan(
        &graph,
        Anchor::Node(east),
        heading,
        point(203.0, 14.0),
        HELP,
    );
    assert!(tight.radius.is_infinite());
    assert_eq!(tight.problem, None);
}

#[test]
fn road_runs_smoothly_into_a_road_end() {
    let (mut graph, segment) = street();
    let east = graph.segment(segment).to;
    // Another street further on that ends facing this one, off to the side.
    let (near, far) = (graph.add_node(300.0, 40.0), graph.add_node(400.0, 40.0));
    graph.add_road(near, far, SPEED);

    let joined = plan(
        &graph,
        Anchor::Node(east),
        Some(Vec2::X),
        point(301.0, 41.0),
        HELP,
    );
    assert_eq!(joined.end, Anchor::Node(near));
    assert_eq!(joined.problem, None);
    assert!(joined.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    assert!(joined.curve.direction(1.0).distance(Vec2::X) < 1e-4);
    // From open ground: an arc that arrives heading along the street.
    let arrive = free_plan(&graph, point(250.0, 90.0), point(300.0, 40.0), HELP);
    assert_eq!(arrive.end, Anchor::Node(near));
    assert!(arrive.curve.direction(1.0).distance(Vec2::X) < 1e-4);
    assert!(!arrive.radius.is_infinite());
}
