use super::snapping::dead_end_heading;
use super::*;
use crate::graph::MOST_LANES;
use crate::world::World;

mod arcs;
mod crossovers;
mod cut_off;
mod drawing;
mod flipping;
mod forks;
mod layouts;
mod limits;
mod radius;
mod slip_lanes;
mod slip_roads;
mod traffic;

use crate::curve::Arc;
use crate::graph::EdgeId;
use crate::lanes::{Turning, ends, starts_empty, turning};
use crate::route::shortest_route;
use crate::testing::{exits, straight, wide_crossroads};

const SPEED: f32 = 10.0;
const HELP: Options = Options {
    reach: 6.0,
    assist: true,
    straight: false,
    lanes: Lanes::two_way(1),
    level: 0,
    flipped: false,
    slip_lane: true,
    hold: None,
};
const NO_HELP: Options = Options {
    assist: false,
    ..HELP
};

fn point(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// A 200 m street along the x axis from the origin.
fn street() -> (Graph, SegmentId) {
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
    let (lane, _) = graph.add_road(west, east, SPEED);
    let segment = graph.edge(lane).segment;
    (graph, segment)
}

fn free_plan(graph: &Graph, from: Vec2, to: Vec2, options: Options) -> Plan {
    plan(
        graph,
        anchor_at(graph, from, options.reach()),
        None,
        to,
        options,
    )
}

/// Asserts that a plan has a problem of the kind `expected` matches.
fn is(plan: &Plan, expected: fn(&Problem) -> bool) {
    assert!(
        plan.problem.as_ref().is_some_and(expected),
        "{:?}",
        plan.problem
    );
}

fn can_drive(graph: &Graph, from: NodeId, to: NodeId) -> bool {
    shortest_route(graph, from, to, |edge| graph.free_flow_time(edge)).is_some()
}

/// Where an arc that leaves the east end of `street` along it, and turns
/// right through `degrees` at `radius`, ends.
fn round_from_the_street(degrees: f32, radius: f32) -> Vec2 {
    let turn = degrees.to_radians();
    point(200.0 + radius * turn.sin(), radius * (1.0 - turn.cos()))
}

/// The road from the east end of `street`, carrying on from it, to `to`.
fn from_the_street(graph: &Graph, to: Vec2, options: Options) -> Plan {
    let east = node_at(graph, point(200.0, 0.0));
    plan(graph, Anchor::Node(east), Some(Vec2::X), to, options)
}

/// How many pieces of road `plan` is built as.
fn pieces(graph: &Graph, plan: &Plan) -> usize {
    let (edit, built) = build_with(&mut graph.clone(), plan, SPEED, Lanes::two_way(1));
    edit.added_segments.len() - built.pieces
}

/// The roads that are in `graph` and not in `before`, in the order they
/// were built.
fn built_since(graph: &Graph, before: &Graph) -> Vec<SegmentId> {
    graph
        .live_segments()
        .filter(|&segment| !before.segment_is_live(segment))
        .collect()
}

/// Asserts that every point of `roads` is within 5 cm of the circle
/// round `centre` with `radius`.
fn assert_round(graph: &Graph, roads: &[SegmentId], centre: Vec2, radius: f32) {
    for &road in roads {
        let curve = graph.segment(road).curve;
        for step in 0..=20 {
            let out = curve.point(step as f32 / 20.0).distance(centre);
            assert!((out - radius).abs() < 0.05, "{out} m out, not {radius}");
        }
    }
}

/// The angle between two directions, degrees.
fn degrees_between(a: Vec2, b: Vec2) -> f32 {
    a.angle_to(b).to_degrees().abs()
}

/// How far the road turns from end to end, degrees.
fn turn_of(graph: &Graph, road: SegmentId) -> f32 {
    let curve = graph.segment(road).curve;
    degrees_between(curve.direction(0.0), curve.direction(1.0))
}

/// The level of the start and of the end of each of `roads`.
fn levels_of(graph: &Graph, roads: &[SegmentId]) -> Vec<[i8; 2]> {
    roads
        .iter()
        .map(|&road| graph.segment(road))
        .map(|road| [road.from, road.to].map(|node| graph.node(node).level))
        .collect()
}

/// Asserts that `roads` are one road end to end, with no kink where two
/// of them meet, and that none turns more than a third of a circle.
fn assert_smooth(graph: &Graph, roads: &[SegmentId]) {
    for pair in roads.windows(2) {
        let [before, after] = [pair[0], pair[1]].map(|road| graph.segment(road));
        assert_eq!(before.to, after.from);
        let (arrives, leaves) = (before.curve.direction(1.0), after.curve.direction(0.0));
        assert!(arrives.distance(leaves) < 1e-3, "{arrives} then {leaves}");
    }
    for &road in roads {
        assert!(turn_of(graph, road) < 120.5, "{}", turn_of(graph, road));
    }
}

#[test]
fn a_one_way_street_runs_the_way_it_was_drawn_and_leaves_crossed_roads_two_way() {
    let (graph, street) = street();
    let (west, east) = (graph.segment(street).from, graph.segment(street).to);
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    let one_way = Options {
        lanes: Lanes::one_way(1),
        ..HELP
    };

    // Drawn from south to north across the street.
    tool.click(&mut world, point(100.0, 80.0), one_way, SPEED);
    assert!(tool.click(&mut world, point(100.0, -80.0), one_way, SPEED));
    tool.stop();
    let graph = world.graph();
    let south = node_at(graph, point(100.0, 80.0));
    let north = node_at(graph, point(100.0, -80.0));
    let middle = node_at(graph, point(100.0, 0.0));

    // Its pieces have a single lane, from where the drawing started on.
    let mut one_way = 0;
    for segment in graph.live_segments() {
        let road = graph.segment(segment);
        if road.from == south || road.to == north {
            assert!(road.backward.is_empty(), "{road:?}");
            one_way += 1;
        }
    }
    assert_eq!(one_way, 2);
    assert!(can_drive(graph, south, north));
    assert!(!can_drive(graph, north, south));
    assert!(!can_drive(graph, middle, south));

    // The street it crossed is cut but still runs both ways.
    assert!(can_drive(graph, west, east) && can_drive(graph, east, west));
    assert!(can_drive(graph, south, east) && can_drive(graph, south, west));
}

/// The node at `at`.
fn node_at(graph: &Graph, at: Vec2) -> NodeId {
    node_near(graph, at, 1.0)
}

/// The node nearest `at`, no further than `reach` from it.
fn node_near(graph: &Graph, at: Vec2, reach: f32) -> NodeId {
    let off = |node: &NodeId| graph.node(*node).pos.distance(at);
    let node = (graph.live_nodes()).min_by(|a, b| off(a).total_cmp(&off(b)));
    node.filter(|node| off(node) <= reach)
        .expect("a node is there")
}

#[test]
fn tool_draws_a_road_piece_by_piece_and_steps_back_on_undo() {
    let (graph, segment) = street();
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();

    assert!(matches!(
        tool.preview(world.graph(), point(50.0, 80.0), HELP),
        Preview::Start(Anchor::Free(_), _)
    ));
    assert!(!tool.click(&mut world, point(50.0, 80.0), HELP, SPEED));
    assert!(tool.is_drawing());
    // A click too close by builds nothing and keeps the start.
    assert!(!tool.click(&mut world, point(50.5, 80.0), HELP, SPEED));
    assert!(tool.click(&mut world, point(120.0, 80.0), HELP, SPEED));
    // Still drawing: the next piece bends away from the end of the first.
    let Preview::Road(next) = tool.preview(world.graph(), point(160.0, 50.0), HELP) else {
        panic!("the tool stopped drawing");
    };
    assert!(next.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    assert!(!next.radius.is_infinite());
    // Joining the street finishes the road. The bend down to it is more
    // than a third of a circle, so it is two pieces.
    assert!(tool.click(&mut world, point(160.0, 1.0), HELP, SPEED));
    assert!(!tool.is_drawing());
    assert!(!world.graph().segment_is_live(segment));
    assert_eq!(world.graph().live_segments().count(), 5);

    // Draw again, then undo the piece: back at its start, in open ground.
    tool.click(&mut world, point(50.0, -80.0), HELP, SPEED);
    tool.click(&mut world, point(120.0, -80.0), HELP, SPEED);
    assert!(world.undo());
    tool.step_back(world.graph());
    let Preview::Road(again) = tool.preview(world.graph(), point(120.0, -70.0), HELP) else {
        panic!("the tool stopped drawing");
    };
    assert_eq!(again.start, Anchor::Free(point(50.0, -80.0)));
    assert_eq!(world.graph().live_segments().count(), 5);
}

#[test]
fn first_click_uses_the_same_guide_as_the_preview() {
    let (graph, _) = street();
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    let pointer = point(232.0, 4.0);
    let snapped = point(232.0, 0.0);
    for (options, expected) in [(NO_HELP, pointer), (HELP, snapped)] {
        let Preview::Start(anchor, _) = tool.preview(world.graph(), pointer, options) else {
            panic!("expected a start");
        };
        assert_eq!(anchor, Anchor::Free(expected));
    }
    tool.click(&mut world, pointer, HELP, SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(260.0, 70.0), HELP) else {
        panic!("expected a road");
    };
    assert_eq!(plan.start, Anchor::Free(snapped));
}

#[test]
fn guide_lines_carry_on_from_road_ends_and_the_end_sticks_to_them() {
    let (mut graph, _) = street();
    // Straight on past the east end of the street.
    let ahead = free_plan(&graph, point(260.0, 70.0), point(232.0, 4.0), HELP);
    assert_eq!(ahead.end, Anchor::Free(point(232.0, 0.0)));
    assert_eq!(ahead.guides, vec![(point(200.0, 0.0), point(232.0, 0.0))]);
    // At a right angle to it, through the west end.
    let across = free_plan(&graph, point(-80.0, 60.0), point(3.0, 70.0), HELP);
    assert!(across.end.is_free());
    assert!(across.curve.end().distance(point(0.0, 70.0)) < 1e-3);
    assert_eq!(across.guides.len(), 1);
    // Without help, nothing sticks.
    let alone = free_plan(&graph, point(260.0, 70.0), point(232.0, 4.0), NO_HELP);
    assert_eq!(alone.end, Anchor::Free(point(232.0, 4.0)));
    assert!(alone.guides.is_empty());

    // A lane north of the street's east end, that ends 100 m short of
    // its line: where the two lines cross, the end sticks to both.
    let (near, far) = (graph.add_node(300.0, -100.0), graph.add_node(300.0, -250.0));
    graph.add_road(near, far, SPEED);
    let corner = free_plan(&graph, point(250.0, 80.0), point(296.0, 4.0), HELP);
    assert_eq!(corner.end, Anchor::Free(point(300.0, 0.0)));
    assert_eq!(corner.guides.len(), 2, "{:?}", corner.guides);
    // Carrying the street straight on stops where the lane's line
    // crosses it.
    let east = Anchor::Node(NodeId(1));
    let on = plan(&graph, east, Some(Vec2::X), point(297.0, 3.0), HELP);
    assert!(on.curve.end().distance(point(300.0, 0.0)) < 1e-3);
    assert!(on.radius.is_infinite());
    assert_eq!(on.problem, None);
}

#[test]
fn guide_lines_come_from_where_a_straight_road_was_clicked() {
    let mut world = World::new(Graph::new());
    let mut tool = RoadTool::default();
    for (x, y) in [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)] {
        tool.click(&mut world, point(x, y), HELP, SPEED);
    }
    tool.stop();
    // A click 3 m off the line square across the street from where it was
    // clicked sticks to that line.
    let Preview::Start(anchor, _) = tool.preview(world.graph(), point(103.0, 60.0), HELP) else {
        panic!("not a start");
    };
    assert_eq!(anchor, Anchor::Free(point(100.0, 60.0)));
}

#[test]
fn no_guide_lines_come_from_where_one_road_only_bends() {
    // A street drawn in two clicks, with a bend where they meet.
    let mut world = World::new(Graph::new());
    let mut tool = RoadTool::default();
    for (x, y) in [(0.0, 0.0), (100.0, 0.0), (200.0, 30.0)] {
        tool.click(&mut world, point(x, y), HELP, SPEED);
    }
    tool.stop();
    // A click 3 m off the line square across the street from the bend
    // stays where it is. One as close to the line from its end sticks.
    let at = |pointer: Vec2| match tool.preview(world.graph(), pointer, HELP) {
        Preview::Start(anchor, _) => anchor,
        other => panic!("{other:?}"),
    };
    assert_eq!(at(point(103.0, 60.0)), Anchor::Free(point(103.0, 60.0)));
    let graph = world.graph();
    let node = node_at(graph, point(200.0, 30.0));
    let (end, road) = (graph.node(node).pos, graph.segments_at(node)[0]);
    let square = graph.segment(road).direction_from(node).perp();
    let near_end = end + square * 60.0 + square.perp() * 3.0;
    let Anchor::Free(stuck) = at(near_end) else {
        panic!("not in open ground");
    };
    assert!(stuck.distance(end + square * 60.0) < 0.5, "{stuck}");
}

#[test]
fn a_long_road_drawn_nearly_straight_on_goes_straight_on() {
    let (graph, _) = street();
    let east = Anchor::Node(node_at(&graph, point(200.0, 0.0)));
    // 300 m on and 15 m to the side, under 3 degrees off straight on.
    let long = plan(&graph, east, Some(Vec2::X), point(500.0, 15.0), HELP);
    assert_eq!(long.end, Anchor::Free(point(500.0, 0.0)));
    assert!(long.radius.is_infinite());
}

#[test]
fn a_road_end_within_reach_of_the_pointer_wins_over_going_straight_on() {
    let (mut graph, _) = street();
    let east = Anchor::Node(node_at(&graph, point(200.0, 0.0)));
    // A street ends 8 m off the line straight on, and another runs past
    // 8 m off it further on.
    let [end, far, top, bottom] = [(500.0, 8.0), (500.0, 200.0), (580.0, 8.0), (700.0, 8.0)]
        .map(|(x, y)| graph.add_node(x, y));
    graph.add_road(end, far, SPEED);
    graph.add_road(top, bottom, SPEED);
    // The pointer nearer the road end, or the road, than the line: the
    // road goes there, not straight on.
    let to_end = plan(&graph, east, Some(Vec2::X), point(500.0, 4.0), HELP);
    assert_eq!(to_end.end, Anchor::Node(end));
    let to_road = plan(&graph, east, Some(Vec2::X), point(640.0, 4.0), HELP);
    assert!(
        matches!(to_road.end, Anchor::Road { .. }),
        "{:?}",
        to_road.end
    );
}

fn one_way(lanes: u8) -> Options {
    Options {
        lanes: Lanes::one_way(lanes),
        ..HELP
    }
}

/// A one-way road whose slip roads get no lane beside them.
fn bare(lanes: u8) -> Options {
    Options {
        slip_lane: false,
        ..one_way(lanes)
    }
}

/// The lanes of the one road between two places, from the kerb out.
fn lanes_between(graph: &Graph, from: Vec2, to: Vec2) -> Vec<EdgeId> {
    let road = graph.segment(road_between(graph, from, to));
    road.way(road.from == node_at(graph, from)).to_vec()
}

/// A road with `lanes` 600 m along the x axis, at 14 m/s (50 km/h), in a
/// world.
fn long_road(lanes: Lanes) -> World {
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(-300.0, 0.0), graph.add_node(300.0, 0.0));
    straight(&mut graph, west, east, lanes);
    World::new(graph)
}

/// The live road between two places, either way round.
fn road_between(graph: &Graph, a: Vec2, b: Vec2) -> SegmentId {
    let (a, b) = (node_at(graph, a), node_at(graph, b));
    graph
        .live_segments()
        .find(|&segment| {
            let road = graph.segment(segment);
            (road.from, road.to) == (a, b) || (road.from, road.to) == (b, a)
        })
        .expect("a road is there")
}

/// The tool's options with `radius` held.
fn held(radius: f32, options: Options) -> Options {
    Options {
        hold: Some(radius),
        ..options
    }
}

/// For each slip road of `plan`, whether it leaves the road it is on.
fn slips_of(plan: &Plan) -> Vec<bool> {
    plan.slips.iter().map(|slip| slip.leaving).collect()
}

/// The arc of a circle that `plan` is.
fn arc_of(plan: &Plan) -> Arc {
    match plan.curve {
        Shape::Arc(arc) => arc,
        Shape::Curve(_) => panic!("no arc: {}", plan.summary()),
    }
}

/// Asserts that `plan` is an arc round `centre` with `radius`, to
/// within a few centimetres.
fn assert_on_circle(plan: &Plan, centre: Vec2, radius: f32) {
    let arc = arc_of(plan);
    assert!((arc.radius - radius).abs() < 0.03, "radius {}", arc.radius);
    assert!(arc.centre().distance(centre) < 0.03, "{}", arc.centre());
}

/// The lanes that `lane` leads on into, but for a turn back, in order.
fn onward(graph: &Graph, lane: EdgeId) -> Vec<EdgeId> {
    let mut exits = exits(graph, lane);
    exits.retain(|&exit| turning(graph, lane, exit) != Turning::Back);
    exits.sort();
    exits
}

/// A one-way road drawn from its end.
fn flipped(lanes: u8) -> Options {
    Options {
        flipped: true,
        ..one_way(lanes)
    }
}

/// The piece of road that a tool that is drawing would build to `to`.
fn planned(tool: &RoadTool, graph: &Graph, to: Vec2, options: Options) -> Plan {
    match tool.preview(graph, to, options) {
        Preview::Road(plan) => *plan,
        other => panic!("no road: {other:?}"),
    }
}

/// The road that the tool would build with two clicks, and the world
/// once it has.
fn drawn(world: &World, from: Vec2, to: Vec2, options: Options) -> (Plan, World) {
    drawn_between_levels(world, [(from, 0), (to, 0)], options)
}

/// As `drawn`, with the level that the player has picked at each click.
fn drawn_between_levels(
    world: &World,
    [(from, from_level), (to, to_level)]: [(Vec2, i8); 2],
    options: Options,
) -> (Plan, World) {
    let at = |level: i8| Options { level, ..options };
    let mut world = World::new(world.graph().clone());
    let mut tool = RoadTool::default();
    tool.click(&mut world, from, at(from_level), SPEED);
    let plan = planned(&tool, world.graph(), to, at(to_level));
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(tool.click(&mut world, to, at(to_level), SPEED));
    (plan, world)
}

/// Every road: where it runs from and to, to the nearest metre, and its
/// lanes. In an order that does not depend on how the roads were built.
fn roads(graph: &Graph) -> Vec<([i32; 4], Lanes)> {
    let mut roads: Vec<([i32; 4], Lanes)> = graph
        .live_segments()
        .map(|segment| {
            let road = graph.segment(segment);
            let (from, to) = (graph.node(road.from).pos, graph.node(road.to).pos);
            let ends = [from.x, from.y, to.x, to.y].map(|at| at.round() as i32);
            (ends, road.lanes())
        })
        .collect();
    roads.sort_by_key(|&(ends, _)| ends);
    roads
}

/// Cuts the straight road `segment` in two at `node`, which lies on it.
fn cut_at(graph: &mut Graph, segment: SegmentId, node: NodeId) {
    let road = graph.segment(segment).clone();
    graph.remove_segment(segment);
    for (from, to) in [(road.from, node), (node, road.to)] {
        let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
        graph.add_segment_with(from, to, curve, road.speed_limit, road.lanes());
    }
}

/// A street east that comes round a corner from the north 30 m before
/// a junction with a street to the north, in a world. Returns the piece
/// of it before the junction and the piece past it too.
fn street_round_a_corner() -> (World, [SegmentId; 2]) {
    let mut graph = Graph::new();
    let [corner, far, middle, east, north] = [
        (-30.0, 0.0),
        (-30.0, -200.0),
        (0.0, 0.0),
        (300.0, 0.0),
        (0.0, -200.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, far, corner, Lanes::two_way(1));
    let (before, _) = straight(&mut graph, corner, middle, Lanes::two_way(1));
    let (past, _) = straight(&mut graph, middle, east, Lanes::two_way(1));
    straight(&mut graph, middle, north, Lanes::two_way(1));
    let pieces = [before, past].map(|lanes| graph.edge(lanes[0]).segment);
    (World::new(graph), pieces)
}
