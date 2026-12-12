use super::*;

/// A world with a stream of vehicles driving east along the street,
/// spread over the first 150 m or so of it.
fn busy_street() -> World {
    let (graph, segment) = street();
    let route = vec![graph.segment(segment).forward[0]];
    let mut world = World::new(graph);
    for _ in 0..200 {
        let _ = world.spawn(route.clone());
        world.step();
    }
    world
}

fn positions(world: &World) -> Vec<Vec2> {
    let graph = world.graph();
    let mut vehicles = world
        .entities()
        .query::<(&crate::vehicle::Route, &crate::vehicle::Motion)>();
    let mut positions: Vec<Vec2> = vehicles
        .iter()
        .map(|(route, motion)| graph.lane_point(route.edge(), motion.pos))
        .collect();
    positions.sort_by(|a, b| a.x.total_cmp(&b.x));
    positions
}

#[test]
fn traffic_carries_on_when_its_road_is_cut_and_when_the_cut_is_undone() {
    let mut world = busy_street();
    let before = positions(&world);
    let count = before.len();
    assert!(count >= 5, "only {count} vehicles on the street");
    assert!(
        before[0].x < 70.0 && before[count - 1].x > 90.0,
        "{before:?}"
    );

    let plan = free_plan(world.graph(), point(80.0, 100.0), point(80.0, 2.0), NO_HELP);
    world.edit(|graph| build(graph, &plan, SPEED));
    let after = positions(&world);
    assert_eq!(after.len(), count);
    for (was, is) in before.iter().zip(&after) {
        assert!(was.distance(*is) < 0.01, "{was} moved to {is}");
    }
    let mut arrived = 0;
    for _ in 0..50 {
        world.step();
        arrived += world.arrivals().len();
    }
    world.undo();
    assert_eq!(world.vehicle_count(), count - arrived);
    assert_eq!(world.graph().live_segments().count(), 1);

    for _ in 0..600 {
        world.step();
        arrived += world.arrivals().len();
    }
    assert_eq!(arrived, count);
}

#[test]
fn traffic_on_a_removed_road_goes_and_the_rest_finds_another_way() {
    // A square block; the trip is along the top side.
    let mut graph = Graph::new();
    let corners: Vec<NodeId> = [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)]
        .iter()
        .map(|&(x, y)| graph.add_node(x, y))
        .collect();
    let sides: Vec<(EdgeId, EdgeId)> = (0..4)
        .map(|side| graph.add_road(corners[side], corners[(side + 1) % 4], SPEED))
        .collect();
    let top = graph.edge(sides[0].0).segment;
    let mut world = World::new(graph);
    // One vehicle about to drive the top side, one already on it.
    world.spawn(vec![sides[0].0]).unwrap();
    for _ in 0..100 {
        world.step();
    }
    let waiting = world.spawn(vec![sides[3].0, sides[0].0]).unwrap();
    world.step();
    assert_eq!(world.vehicle_count(), 2);

    world.edit(|graph| (demolish(graph, top), ()));
    assert_eq!(world.vehicle_count(), 1);
    assert!(world.entities().contains(waiting));
    // The other way round the block: three sides after the one it is on.
    let route = world
        .entities()
        .get::<&crate::vehicle::Route>(waiting)
        .unwrap();
    assert_eq!(route.edges.len(), 4);
    assert_eq!(
        world.graph().edge(*route.edges.last().unwrap()).to,
        corners[1]
    );
    drop(route);

    // Nothing left to drive on at all: the last vehicle goes too.
    for side in &sides[1..] {
        let segment = world.graph().edge(side.0).segment;
        world.edit(|graph| (demolish(graph, segment), ()));
    }
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(world.graph().live_nodes().count(), 0);
    world.step();
    while world.undo() {}
    assert_eq!(world.graph().live_segments().count(), 4);
}
