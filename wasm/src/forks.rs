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
//! All of it is worked out when asked, from the turns at the node.

use glam::Vec2;
use sim::curve::{Bezier, Path};
use sim::graph::{EdgeId, Graph, NodeId, SegmentId};
use sim::junction::{self, Movement};

use crate::SEAM;

/// A strip of road one lane wide through a fork.
pub(crate) struct Sweep {
    /// Down the middle of it, from a little way back along the lane in to a
    /// little way along the lane out, so that no seam shows at its ends.
    pub points: Vec<Vec2>,
    /// How high it is at its start and at its end, in levels.
    rise: (f32, f32),
}

impl Sweep {
    /// The strip along `middle` for the lanes of `way`, from `start` to
    /// `end`: each a place and the direction of travel there.
    fn new(graph: &Graph, way: Movement, middle: &[Vec2], [start, end]: [(Vec2, Vec2); 2]) -> Self {
        let (lane_in, lane_out) = (graph.edge(way.entry), graph.edge(way.exit));
        let mut points = vec![start.0 - start.1 * SEAM];
        points.extend(middle);
        points.push(end.0 + end.1 * SEAM);
        Sweep {
            points,
            rise: (
                graph.lane_height(way.entry, lane_in.lane_end()),
                graph.lane_height(way.exit, lane_out.lane_start()),
            ),
        }
    }

    /// Whether any of it is above the ground.
    pub fn is_raised(&self) -> bool {
        self.rise.0 > 0.0 || self.rise.1 > 0.0
    }

    /// How high it is at each of its points, in levels: it climbs evenly
    /// from one end to the other.
    pub fn heights(&self) -> Vec<f32> {
        let mut along = vec![0.0];
        for pair in self.points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let length = along[along.len() - 1].max(f32::EPSILON);
        let (from, to) = self.rise;
        (along.iter())
            .map(|at| from + (to - from) * at / length)
            .collect()
    }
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

/// The line half way between two ways through a node that run side by
/// side: from between the ends of their lanes in to between the starts of
/// their lanes out.
fn between(graph: &Graph, a: Movement, b: Movement) -> (Path, [(Vec2, Vec2); 2]) {
    let ([a_start, a_end], [b_start, b_end]) = (ends(graph, a), ends(graph, b));
    let start = ((a_start.0 + b_start.0) / 2.0, a_start.1);
    let end = ((a_end.0 + b_end.0) / 2.0, a_end.1);
    let curve = Bezier::between(start.0, start.1, end.0, end.1);
    (Path::along(&curve, 0.0), [start, end])
}

/// The sweeps at `node`: one for each lane that leaves a road or joins one
/// at a fork, and one over the line between each two of them that run side
/// by side, so that no kerb shows between them. None where the node is no
/// fork.
pub(crate) fn sweeps(graph: &Graph, node: NodeId) -> Vec<Sweep> {
    let ways = ways_off_and_on(graph, node);
    let mut sweeps: Vec<Sweep> = (ways.iter())
        .filter_map(|&way| {
            let turn = graph.turn(way.entry, way.exit)?;
            Some(Sweep::new(graph, way, turn.path.points(), ends(graph, way)))
        })
        .collect();
    for (at, &a) in ways.iter().enumerate() {
        let side_by_side =
            |b: &&Movement| beside(graph, a.entry, b.entry) && beside(graph, a.exit, b.exit);
        for &b in ways[..at].iter().filter(side_by_side) {
            let (middle, ends) = between(graph, a, b);
            sweeps.push(Sweep::new(graph, a, middle.points(), ends));
        }
    }
    sweeps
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
    use sim::graph::{LANE_WIDTH, Lanes};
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
        // Three lanes east split into two lanes bearing left and one
        // bearing right.
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -30.0), (200.0, 30.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: u8| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            let road = graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes));
            graph.segment(road).forward.clone()
        };
        let (trunk, two, _) = (
            road(start, fork, 3),
            road(fork, left, 2),
            road(fork, right, 1),
        );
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
}
