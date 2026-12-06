//! How the surface looks where roads fork: where a slip road leaves or
//! joins a road, where a one-way road splits in two, and where two join.
//!
//! At a fork no two ways through cross (see `sim::junction::is_fork`), so
//! the surface there is what the lanes sweep. A road that carries on
//! through the fork is drawn through it as through any node. Each lane that
//! leaves it or joins it is laid as a *sweep*: a strip one lane wide along
//! the turn that the lane makes. So the kerb follows the lane in one smooth
//! line, and the ground shows between two roads as soon as their lanes
//! part.
//!
//! The paint follows the lanes too. A solid line runs between two lanes
//! that part or come together, from the node to the nose of the ground
//! between them, and the line between two lanes that run on side by side
//! goes on through the node.
//!
//! All of it is worked out when asked, from the turns at the node.

use glam::Vec2;
use sim::curve::{Bezier, Path};
use sim::graph::{EdgeId, Graph, LANE_WIDTH, NodeId, SegmentId};
use sim::junction::{self, Movement};

use crate::{MARKING_CENTRE, MARKING_LANE, MARKING_SOLID, SEAM};

/// How far two lanes that part have to be from each other for their kerbs
/// to part: the nose of the ground between them, m.
const NOSE: f32 = 0.5;
/// The shortest lane line worth painting through a node, m.
const SHOWS: f32 = 4.0;
/// The longest step between two points of a line painted where lanes part,
/// m.
const PAINT_STEP: f32 = 1.0;

/// A line through a node: a sweep, down its middle, or a painted line.
pub(crate) struct Line {
    pub points: Vec<Vec2>,
    /// How high it is at each point, in levels.
    pub heights: Vec<f32>,
}

impl Line {
    /// A line along all of `way`, which climbs evenly from one end to the
    /// other.
    fn through(graph: &Graph, way: Movement, points: Vec<Vec2>) -> Line {
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let length = along[along.len() - 1].max(f32::EPSILON);
        let (from, to) = rise(graph, way);
        let heights = along.iter().map(|at| from + (to - from) * at / length);
        Line {
            heights: heights.collect(),
            points,
        }
    }

    /// Whether any of it is above the ground.
    pub fn is_raised(&self) -> bool {
        self.heights.iter().any(|&height| height > 0.0)
    }
}

/// How high a way through a node is where it starts and where it ends, in
/// levels.
fn rise(graph: &Graph, way: Movement) -> (f32, f32) {
    let (lane_in, lane_out) = (graph.edge(way.entry), graph.edge(way.exit));
    (
        graph.lane_height(way.entry, lane_in.lane_end()),
        graph.lane_height(way.exit, lane_out.lane_start()),
    )
}

/// The strip along `middle` for the lanes of `way`, from `start` to `end`,
/// each a place and the direction of travel there: from a little way back
/// along the lane in to a little way along the lane out, so that no seam
/// shows at its ends.
fn sweep(graph: &Graph, way: Movement, middle: &[Vec2], [start, end]: [(Vec2, Vec2); 2]) -> Line {
    let mut points = vec![start.0 - start.1 * SEAM];
    points.extend(middle);
    points.push(end.0 + end.1 * SEAM);
    Line::through(graph, way, points)
}

/// Where a way through a node starts and ends: the end of its lane in and
/// the start of its lane out, each with the direction of travel there.
fn ends(graph: &Graph, way: Movement) -> [(Vec2, Vec2); 2] {
    let (lane_in, lane_out) = (graph.edge(way.entry), graph.edge(way.exit));
    let (from, to) = (lane_in.lane_end(), lane_out.lane_start());
    [
        (lane_in.path.point_at(from), lane_in.path.direction_at(from)),
        (lane_out.path.point_at(to), lane_out.path.direction_at(to)),
    ]
}

/// The ways through the fork at `node` that leave a road or join one: every
/// way but the turns back and those along a road that carries on through
/// the fork. None where the node is no fork.
fn ways_off_and_on(graph: &Graph, node: NodeId) -> Vec<Movement> {
    if !junction::is_fork(graph, node) {
        return Vec::new();
    }
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let mut ways = junction::ways(graph, node);
    ways.retain(|way| graph.carries_on(node, road(way.entry)) != Some(road(way.exit)));
    ways
}

/// Whether two lanes are lanes of one road that go the same way and lie
/// next to each other.
fn beside(graph: &Graph, a: EdgeId, b: EdgeId) -> bool {
    let (a, b) = (graph.edge(a), graph.edge(b));
    a.segment == b.segment && a.from == b.from && a.lane.abs_diff(b.lane) == 1
}

/// The line half way between a way through a node that starts and ends at
/// `a`, each a place and the direction of travel there, and the places `b`.
fn half_way(a: [(Vec2, Vec2); 2], b: [Vec2; 2]) -> (Path, [(Vec2, Vec2); 2]) {
    let start = ((a[0].0 + b[0]) / 2.0, a[0].1);
    let end = ((a[1].0 + b[1]) / 2.0, a[1].1);
    let curve = Bezier::between(start.0, start.1, end.0, end.1);
    (Path::along(&curve, 0.0), [start, end])
}

/// The line half way between two ways through a node that run side by
/// side: from between the ends of their lanes in to between the starts of
/// their lanes out.
fn between(graph: &Graph, a: Movement, b: Movement) -> (Path, [(Vec2, Vec2); 2]) {
    half_way(ends(graph, a), ends(graph, b).map(|end| end.0))
}

/// The sweeps at `node`, each down its middle: one for each lane that
/// leaves a road or joins one at a fork, and one over the line between each
/// two of them that run side by side, so that no kerb shows between them.
/// None where the node is no fork.
pub(crate) fn sweeps(graph: &Graph, node: NodeId) -> Vec<Line> {
    let ways = ways_off_and_on(graph, node);
    let mut sweeps: Vec<Line> = (ways.iter())
        .filter_map(|&way| {
            let turn = graph.turn(way.entry, way.exit)?;
            Some(sweep(graph, way, turn.path.points(), ends(graph, way)))
        })
        .collect();
    for (at, &a) in ways.iter().enumerate() {
        for &b in ways[..at].iter().filter(|&&b| side_by_side(graph, a, b)) {
            let (middle, ends) = between(graph, a, b);
            sweeps.push(sweep(graph, a, middle.points(), ends));
        }
    }
    sweeps
}

/// Whether two ways through a node run side by side: from lanes next to
/// each other into lanes next to each other.
fn side_by_side(graph: &Graph, a: Movement, b: Movement) -> bool {
    beside(graph, a.entry, b.entry) && beside(graph, a.exit, b.exit)
}

/// Whether two ways through a node run opposite ways along the same two
/// roads, each in the lanes next to the middle of the road.
fn either_side_of_the_middle(graph: &Graph, a: Movement, b: Movement) -> bool {
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let by_middle = |lane: EdgeId| {
        let road = graph.segment(road(lane));
        let lanes = if road.forward.contains(&lane) {
            &road.forward
        } else {
            &road.backward
        };
        lanes.last() == Some(&lane)
    };
    road(a.entry) == road(b.exit)
        && road(a.exit) == road(b.entry)
        && [a.entry, a.exit, b.entry, b.exit]
            .into_iter()
            .all(by_middle)
}

/// The lines painted through `node`, each with its kind as in
/// `Sim::markings`. None at a junction where traffic waits, nor where ways
/// cross. Elsewhere, the line between two lanes that run on side by side,
/// and the line down the middle of a road that carries on, go on through
/// the node where there is room to show them. At a fork, a solid line is
/// painted between two lanes that part or come together, as far as the nose
/// of the ground between them.
pub(crate) fn paint(graph: &Graph, node: NodeId) -> Vec<(f32, Line)> {
    let fork = junction::is_fork(graph, node);
    if !fork && (graph.is_junction(node) || junction::ways_cross(graph, node)) {
        return Vec::new();
    }
    let ways = junction::ways(graph, node);
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let mut lines = Vec::new();
    // The lanes with a solid line between them, so that each two have one
    // line however many ways lead on from them.
    let mut parted: Vec<[EdgeId; 2]> = Vec::new();
    for (at, &a) in ways.iter().enumerate() {
        for &b in &ways[..at] {
            let through = if side_by_side(graph, a, b) {
                Some((MARKING_LANE, between(graph, a, b).0))
            } else if either_side_of_the_middle(graph, a, b) {
                let [start, end] = ends(graph, b);
                let middle = half_way(ends(graph, a), [end.0, start.0]).0;
                Some((MARKING_CENTRE, middle))
            } else {
                None
            };
            if let Some((kind, middle)) = through {
                if middle.length() > SHOWS {
                    let line = Line::through(graph, a, middle.points().to_vec());
                    lines.push((kind, line));
                }
                continue;
            }
            let split = beside(graph, a.entry, b.entry) && road(a.exit) != road(b.exit);
            let merge = beside(graph, a.exit, b.exit) && road(a.entry) != road(b.entry);
            let lanes = if split {
                [a.entry, b.entry]
            } else {
                [a.exit, b.exit]
            };
            let painted = parted.contains(&lanes) || parted.contains(&[lanes[1], lanes[0]]);
            if fork && (split || merge) && !painted {
                let line = line_to_nose(graph, a, b, split);
                parted.extend(line.is_some().then_some(lanes));
                lines.extend(line.map(|line| (MARKING_SOLID, line)));
            }
        }
    }
    lines
}

/// The line between two ways through a fork that part if `split`, else come
/// together: along the edge of the lane of one, on the side of the other,
/// between the node and the nose, where the two are no longer side by
/// side. `None` if they are side by side for no distance.
fn line_to_nose(graph: &Graph, a: Movement, b: Movement, split: bool) -> Option<Line> {
    let turn = |way: Movement| graph.turn(way.entry, way.exit);
    // Along the way with the longer turn: a way along a road that carries
    // on may have no length at all.
    let (a, b) = if turn(a)?.length >= turn(b)?.length {
        (a, b)
    } else {
        (b, a)
    };
    let (path, length) = (&turn(a)?.path, turn(a)?.length);
    // The two are next to each other where they are lanes of one road: the
    // lane further from the kerb is the one on the left.
    let lane = |way: Movement| graph.edge(if split { way.entry } else { way.exit }).lane;
    let side = if lane(b) > lane(a) { -1.0 } else { 1.0 };
    let other = [
        &turn(b)?.path,
        &graph.edge(b.entry).path,
        &graph.edge(b.exit).path,
    ];
    let beside = |point: &Vec2| {
        let apart = other.iter().map(|path| path.nearest(*point).1);
        apart.fold(f32::INFINITY, f32::min) - LANE_WIDTH / 2.0 <= NOSE
    };
    let steps = (length / PAINT_STEP).ceil().max(1.0) as usize;
    let (from, to) = rise(graph, a);
    // From the node out: the lanes part there, or come together there.
    let out = (0..=steps).map(|step| {
        let share = step as f32 / steps as f32;
        let share = if split { share } else { 1.0 - share };
        let at = share * length;
        let edge = path.point_at(at) + path.direction_at(at).perp() * side * LANE_WIDTH / 2.0;
        (edge, from + (to - from) * share)
    });
    let (points, heights): (Vec<Vec2>, Vec<f32>) = out.take_while(|(edge, _)| beside(edge)).unzip();
    (points.len() > 1).then_some(Line { points, heights })
}

/// The highest speed limit of the roads at `node`, m/s.
pub(crate) fn fastest_at(graph: &Graph, node: NodeId) -> f32 {
    let roads = graph.segments_at(node).into_iter();
    roads
        .map(|road| graph.segment(road).speed_limit)
        .fold(0.0, f32::max)
}

/// The roads that carry on through the fork at `node`, as pairs: each road
/// and the road it carries on into. They meet in a patch of their own, as
/// at any node; the lanes of the other roads there are laid as sweeps.
/// `None` where the node is no fork.
pub(crate) fn roads_through(graph: &Graph, node: NodeId) -> Option<Vec<[SegmentId; 2]>> {
    if !junction::is_fork(graph, node) {
        return None;
    }
    let roads = graph.segments_at(node).into_iter();
    let pairs = roads.filter_map(|road| {
        let on = graph.carries_on(node, road).filter(|&on| road < on)?;
        Some([road, on])
    });
    Some(pairs.collect())
}

#[cfg(test)]
pub(crate) mod tests {
    use glam::Vec3;
    use sim::graph::Lanes;
    use sim::town::Town;
    use sim::world::World;

    use super::*;
    use crate::{MARKING_STOP, Sim, road_markings};

    /// A road with `lanes` 600 m east along the x axis, `level` levels up,
    /// and a one-way slip road with one lane that leaves it at the origin
    /// for the ground to the south-east if `leaving`, else joins it there
    /// from the south-west. The road has a lane more by its kerb for 60 m
    /// before the slip road leaves, or after it joins. Returns the node at
    /// the origin too.
    pub(crate) fn slip_road(lanes: Lanes, leaving: bool, level: i8) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let side = if leaving { 1.0 } else { -1.0 };
        let [west, fork, east, lane_end] =
            [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (-60.0 * side, 0.0)]
                .map(|(x, y)| graph.add_node_at_level(x, y, level));
        let far = graph.add_node(120.0 * side, 50.0);
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 14.0, lanes);
        };
        let wider = lanes.with_lane_by_kerb(true);
        let away = Bezier::arc_to(Vec2::ZERO, Vec2::X * side, Vec2::new(120.0 * side, 50.0));
        if leaving {
            road(west, lane_end, lanes);
            road(lane_end, fork, wider);
            road(fork, east, lanes);
            graph.add_segment_with(fork, far, away, 8.0, Lanes::one_way(1));
        } else {
            road(west, fork, lanes);
            road(fork, lane_end, wider);
            road(lane_end, east, lanes);
            graph.add_segment_with(far, fork, away.reversed(), 8.0, Lanes::one_way(1));
        }
        (graph, fork)
    }

    /// The way through `node` onto or off the one road there with one lane
    /// and no more: the slip road.
    pub(crate) fn slip_way(graph: &Graph, node: NodeId) -> Movement {
        let slip =
            |lane: EdgeId| graph.segment(graph.edge(lane).segment).lanes() == Lanes::one_way(1);
        let ways = junction::ways(graph, node).into_iter();
        let mut ways = ways.filter(|way| slip(way.entry) || slip(way.exit));
        let way = ways.next().expect("a way onto or off the slip road");
        assert_eq!(ways.next(), None);
        way
    }

    pub(crate) fn sim_of(graph: Graph) -> Sim {
        Sim::with(World::new(graph), Town::new())
    }

    /// The lines in a list where each starts with `head` values, the first
    /// of them the number of points that follow, each of `per_point`
    /// values: the values at the head, and x, y and the height of each
    /// point, or no height where the list gives none.
    pub(crate) fn lines(list: &[f32], head: usize, per_point: usize) -> Vec<(&[f32], Vec<Vec3>)> {
        let (mut at, mut lines) = (0, Vec::new());
        while at < list.len() {
            let end = at + head + per_point * list[at] as usize;
            let points = list[at + head..end].chunks(per_point);
            let height = |point: &[f32]| point.get(2).copied().unwrap_or(0.0);
            let points = points.map(|point| Vec3::new(point[0], point[1], height(point)));
            lines.push((&list[at..at + head], points.collect()));
            at = end;
        }
        lines
    }

    /// Whether a line runs from `start` to `end`, give or take the seam.
    pub(crate) fn runs_between(points: &[Vec3], start: Vec2, end: Vec2) -> bool {
        let near = |a: Vec3, b: Vec2| a.truncate().distance(b) < SEAM + 0.01;
        near(points[0], start) && near(points[points.len() - 1], end)
    }

    /// The patches of `junctions()` at `at`, as the corners of each.
    fn patches_at(sim: &Sim, at: Vec2) -> Vec<Vec<Vec2>> {
        let junctions = sim.junctions();
        let patches = lines(&junctions, 5, 2).into_iter();
        patches
            .filter(|(head, _)| Vec2::new(head[3], head[4]).distance(at) < 0.01)
            .map(|(_, corners)| corners.iter().map(|corner| corner.truncate()).collect())
            .collect()
    }

    /// Three lanes east that split at the origin into two lanes bearing
    /// left and one bearing right: the graph, and the lanes of the trunk,
    /// of the road to the left and of the road to the right.
    fn split() -> (Graph, [Vec<EdgeId>; 3]) {
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -30.0), (200.0, 30.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: u8| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            let road = graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes));
            graph.segment(road).forward.clone()
        };
        let lanes = [
            road(start, fork, 3),
            road(fork, left, 2),
            road(fork, right, 1),
        ];
        (graph, lanes)
    }

    /// The lines of `markings()` of `kind`, as the points of each.
    fn painted(sim: &Sim, kind: f32) -> Vec<Vec<Vec2>> {
        let markings = sim.markings();
        (lines(&markings, 2, 2).into_iter())
            .filter(|(head, _)| head[1] == kind)
            .map(|(_, points)| points.iter().map(|point| point.truncate()).collect())
            .collect()
    }

    #[test]
    fn the_lane_onto_or_off_a_slip_road_is_laid_as_a_sweep_one_lane_wide_along_its_turn() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                let (graph, fork) = slip_road(lanes, leaving, 0);
                let way = slip_way(&graph, fork);
                let turn = graph.turn(way.entry, way.exit).unwrap().clone();
                assert!(turn.length > 20.0, "{case}: {} m", turn.length);
                let [(start, _), (end, _)] = ends(&graph, way);
                let sim = sim_of(graph);

                let surfaces = sim.road_surfaces();
                let mut sweeps = (lines(&surfaces, 3, 2).into_iter())
                    .filter(|(_, points)| runs_between(points, start, end));
                let (head, points) = sweeps.next().expect(&case);
                assert!(sweeps.next().is_none(), "{case}");
                // One lane wide, and the colour of the fastest road there.
                assert_eq!(head[1..], [14.0, LANE_WIDTH], "{case}");
                for point in &points {
                    let off = turn.path.nearest(point.truncate()).1;
                    assert!(off < SEAM + 0.01, "{case}: {off} m off the turn");
                }
                // The road that carries on is not cut back there: its patch
                // only covers the seam between its pieces, kerb to kerb.
                let patches = patches_at(&sim, Vec2::ZERO);
                assert_eq!(patches.len(), 1, "{case}");
                let kerb = lanes.with_lane_by_kerb(true).half_width();
                for corner in &patches[0] {
                    let inside = corner.x.abs() <= SEAM + 0.01 && corner.y.abs() <= kerb + 0.01;
                    assert!(inside, "{case}: {corner}");
                }
            }
        }
    }

    #[test]
    fn a_junction_where_ways_cross_keeps_its_patch_and_its_stop_line() {
        // Streets west and east of the origin, and one from the south.
        let mut graph = Graph::new();
        let [middle, west, east, south] = [(0.0, 0.0), (-200.0, 0.0), (200.0, 0.0), (0.0, 200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        graph.add_road(west, middle, 10.0);
        graph.add_road(middle, east, 10.0);
        let (up, _) = graph.add_road(south, middle, 10.0);
        let side = graph.edge(up).segment;
        assert!(paint(&graph, middle).is_empty());
        let mut stop_lines = 0;
        road_markings(&graph, side, &mut |kind, _| {
            stop_lines += usize::from(kind == MARKING_STOP);
        });
        assert_eq!(stop_lines, 1);
        let sim = sim_of(graph);
        let patches = patches_at(&sim, Vec2::ZERO);
        assert_eq!(patches.len(), 1);
        assert!(patches[0].len() > 2);
        let surfaces = sim.road_surfaces();
        assert_eq!(lines(&surfaces, 3, 2).len(), 3);
    }

    #[test]
    fn no_stop_line_is_painted_where_a_slip_road_joins() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            let (graph, fork) = slip_road(lanes, false, 0);
            for road in graph.segments_at(fork) {
                road_markings(&graph, road, &mut |kind, _| {
                    assert_ne!(kind, MARKING_STOP, "{lanes:?}");
                });
            }
        }
    }

    #[test]
    fn lanes_that_leave_side_by_side_have_a_strip_over_the_line_between_them() {
        let (graph, [trunk, two, _]) = split();
        let [inner, outer] = [1, 2].map(|lane| Movement {
            entry: trunk[lane],
            exit: two[lane - 1],
        });
        let ([a_start, a_end], [b_start, b_end]) = (ends(&graph, inner), ends(&graph, outer));
        let sim = sim_of(graph);
        assert!(patches_at(&sim, Vec2::ZERO).is_empty());

        // From the end of the trunk, a sweep for each of the three lanes,
        // and one more between the two that leave side by side.
        let surfaces = sim.road_surfaces();
        let sweeps: Vec<Vec<Vec3>> = (lines(&surfaces, 3, 2).into_iter())
            .filter(|(head, points)| head[2] == LANE_WIDTH && points[0].x < 1.0)
            .map(|(_, points)| points)
            .collect();
        assert_eq!(sweeps.len(), 4);
        let (start, end) = ((a_start.0 + b_start.0) / 2.0, (a_end.0 + b_end.0) / 2.0);
        let over = sweeps
            .iter()
            .filter(|points| runs_between(points, start, end));
        assert_eq!(over.count(), 1);
    }

    #[test]
    fn a_road_that_carries_on_through_a_fork_and_is_cut_back_there_keeps_a_patch_of_its_own() {
        // Two lanes east, joined from the right by a slip road to make
        // three: the two move half a lane to the left, so the fork takes
        // room from both roads.
        let mut graph = Graph::new();
        let [start, slip, join, end] = [(-300.0, 0.0), (-300.0, 60.0), (0.0, 0.0), (300.0, 0.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: u8| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes))
        };
        let (main, _, three) = (
            road(start, join, 2),
            road(slip, join, 1),
            road(join, end, 3),
        );
        assert!(graph.setbacks(main).1 > 1.0 && graph.setbacks(three).0 > 1.0);
        let sim = sim_of(graph);
        let patches = patches_at(&sim, Vec2::ZERO);
        assert_eq!(patches.len(), 1);
        // It reaches no further than the kerb of the wider of the two.
        let kerb = Lanes::one_way(3).half_width();
        for corner in &patches[0] {
            assert!(corner.y.abs() <= kerb + 0.01, "{corner}");
        }
    }

    #[test]
    fn a_solid_line_runs_from_the_fork_to_the_nose_beside_a_slip_road() {
        for (lanes, leaving) in [
            (Lanes::one_way(2), true),
            (Lanes::one_way(2), false),
            (Lanes::two_way(2), true),
            (Lanes::two_way(2), false),
        ] {
            let (graph, fork) = slip_road(lanes, leaving, 0);
            let way = slip_way(&graph, fork);
            let turn = graph.turn(way.entry, way.exit).unwrap().path.clone();
            // The road runs east, so its lanes lie south of its middle: the
            // lane by the kerb and the one beside it meet half way between
            // the two.
            let wider = lanes.with_lane_by_kerb(true);
            let edge = (wider.offset(true, 0) + wider.offset(true, 1)) / 2.0;
            let sim = sim_of(graph);
            let solid = painted(&sim, MARKING_SOLID);
            assert_eq!(solid.len(), 1, "{lanes:?} {leaving}");
            let line = &solid[0];
            // From the fork, along the edge of the lane of the slip road...
            assert!(line[0].distance(Vec2::new(0.0, edge)) < 0.05, "{}", line[0]);
            for point in line {
                let off = turn.nearest(*point).1;
                assert!((off - LANE_WIDTH / 2.0).abs() < 0.05, "{off}");
            }
            // ...to the nose, where the two lanes are side by side no more.
            let nose = line[line.len() - 1];
            let apart = nose.y - edge;
            assert!(apart <= NOSE + 1e-3 && apart > NOSE - 0.2, "{apart}");
            assert!(nose.x.abs() > 10.0, "{nose}");
        }
    }

    #[test]
    fn where_a_road_splits_a_solid_line_parts_the_two_and_the_lane_line_goes_on_through() {
        let (graph, [trunk, two, _]) = split();
        let end = |lane: EdgeId| {
            let lane = graph.edge(lane);
            lane.path.point_at(lane.lane_end())
        };
        let start = |lane: EdgeId| {
            let lane = graph.edge(lane);
            lane.path.point_at(lane.lane_start())
        };
        // The lane by the kerb bears right, and the other two bear left.
        let parts = (end(trunk[0]) + end(trunk[1])) / 2.0;
        let line_ends = (end(trunk[1]) + end(trunk[2])) / 2.0;
        let line_starts = (start(two[0]) + start(two[1])) / 2.0;
        let sim = sim_of(graph);

        let solid = painted(&sim, MARKING_SOLID);
        assert_eq!(solid.len(), 1);
        assert!(solid[0][0].distance(parts) < 0.05, "{}", solid[0][0]);
        assert!(solid[0][0].distance(solid[0][solid[0].len() - 1]) > 5.0);
        // The line between the two lanes that bear left has no gap from
        // the trunk to the road they bear onto.
        let lane_lines = painted(&sim, MARKING_LANE);
        let through = lane_lines.iter().filter(|line| {
            line[0].distance(line_ends) < 0.05 && line[line.len() - 1].distance(line_starts) < 0.05
        });
        assert_eq!(through.count(), 1);
    }

    #[test]
    fn the_lines_of_a_road_go_on_through_where_it_gains_a_lane() {
        // The road gains its lane 60 m west of the fork, and its lanes
        // have 7 m either side of there to move over in.
        let (graph, _) = slip_road(Lanes::two_way(2), true, 0);
        let sim = sim_of(graph);
        let through = |kind: f32, y: f32| {
            let ends = [-67.0, -53.0].map(|x| Vec2::new(x, y));
            let lines = painted(&sim, kind).into_iter();
            let runs = |line: &Vec<Vec2>| {
                let (first, last) = (line[0], line[line.len() - 1]);
                (ends.iter()).all(|end| first.distance(*end) < 0.05 || last.distance(*end) < 0.05)
            };
            lines.filter(runs).count()
        };
        assert_eq!(through(MARKING_LANE, LANE_WIDTH), 1);
        assert_eq!(through(MARKING_LANE, -LANE_WIDTH), 1);
        assert_eq!(through(MARKING_CENTRE, 0.0), 1);
    }
}
