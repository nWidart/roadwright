//! How the surface looks where roads fork: where a slip road leaves or
//! joins a road, where a one-way road splits in two, and where two join.
//!
//! At a fork no two ways through cross (see `sim::junction::is_fork`), so
//! the surface there is what the lanes sweep. A road that carries on
//! through the fork is drawn through it as through any node. Each lane that
//! leaves it or joins it is laid as a *sweep*: its road, as wide as it is,
//! carried back along the turn of the lane to the fork. Near the fork a
//! part of that lies under the road it leaves, so the kerb of a slip road
//! comes out from under the kerb of the road once, at the nose, and runs
//! on in one smooth line. Where the sweep would reach past the kerb of the
//! road at the fork, as where a road splits into wider ones, its edge
//! eases out along the sweep.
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
use sim::lanes::{self, Turning};

use crate::{MARKING_CENTRE, MARKING_EDGE, MARKING_LANE, MARKING_SOLID, SEAM, tapers};

/// The longest step between two points down the middle of a sweep, m.
const SWEEP_STEP: f32 = 1.0;
/// The shortest lane line worth painting through a node, m.
const SHOWS: f32 = 4.0;
/// The longest step between two points of a line painted where lanes part,
/// m.
const PAINT_STEP: f32 = 1.0;

/// A strip of the surface at a fork.
pub(crate) struct Sweep {
    /// The line down its middle.
    pub line: Line,
    pub speeds: [f32; 2],
    /// How wide it is, m.
    pub width: f32,
}

/// A line through a node: a sweep, down its middle, or a painted line.
pub(crate) struct Line {
    /// The speed limit in m/s that gives the line its colour.
    pub speed: f32,
    pub points: Vec<Vec2>,
    /// How high it is at each point, in levels.
    pub heights: Vec<f32>,
}

impl Line {
    /// A line along all of `way`, which climbs evenly from one end to the
    /// other.
    fn through(graph: &Graph, way: Movement, points: Vec<Vec2>, speed: f32) -> Line {
        let mut along = vec![0.0];
        for pair in points.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let length = along[along.len() - 1].max(f32::EPSILON);
        let (from, to) = rise(graph, way);
        let heights = along.iter().map(|at| from + (to - from) * at / length);
        Line {
            speed,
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

/// How far the surface of the road of `lane` reaches from the middle of
/// the lane where the road meets `node`, m: to the right of its traffic,
/// and to the left.
fn reach(graph: &Graph, lane: EdgeId, node: NodeId) -> [f32; 2] {
    let edge = graph.edge(lane);
    let road = graph.segment(edge.segment);
    let forward = road.forward.contains(&lane);
    let (right, left) = tapers::kerbs_at(graph, edge.segment, node);
    let offset = road.lanes().offset(forward, edge.lane);
    if forward {
        [right - offset, left + offset]
    } else {
        [left - offset, right + offset]
    }
}

/// How far the surface reaches from the middle of the lanes of `way`, m,
/// to the right and to the left: of its road in, of its road out, and all
/// the way through the node, which is as far as both roads do.
fn reaches(graph: &Graph, way: Movement) -> [[f32; 2]; 3] {
    let node = graph.edge(way.entry).to;
    let (before, after) = (reach(graph, way.entry, node), reach(graph, way.exit, node));
    let through = [before[0].min(after[0]), before[1].min(after[1])];
    [before, after, through]
}

/// How far the sweep of `way`, one of the `ways` through a fork, reaches
/// from the middle of its lanes, m: to the right and to the left, each
/// where the sweep starts and where it ends.
///
/// A sweep is as wide as its road, but at the end where that road meets a
/// road that goes on elsewhere too, it reaches no further than that one
/// does: so the slip road is carried back under the road it leaves, and
/// never past its kerb.
fn band(graph: &Graph, ways: &[Movement], way: Movement) -> [[f32; 2]; 2] {
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let (from, to) = (road(way.entry), road(way.exit));
    // Whether the road in leads on to another road too, and whether
    // another road leads into the road out too.
    let parts = (ways.iter()).any(|other| road(other.entry) == from && road(other.exit) != to);
    let joins = (ways.iter()).any(|other| road(other.exit) == to && road(other.entry) != from);
    let [before, after, both] = reaches(graph, way);
    [0, 1].map(|side| {
        [
            if parts { both[side] } else { before[side] },
            if joins { both[side] } else { after[side] },
        ]
    })
}

/// The strips that `way`, one of the `ways` through a fork, sweeps: its
/// road carried back along its turn. One strip for as much of the road as
/// is there from one end of the turn to the other. Where an edge of the
/// sweep moves out along the turn, a strip for each lane's width that it
/// moves, which eases out from under the first in a smooth S. Each runs a
/// little way into the lanes at its ends, so that no seam shows there.
fn swept(graph: &Graph, ways: &[Movement], way: Movement) -> Vec<Sweep> {
    let Some(turn) = graph.turn(way.entry, way.exit) else {
        return Vec::new();
    };
    let (path, length) = (&turn.path, turn.path.length());
    // A slip road runs under the faster road it joins.
    let speed = graph
        .edge(way.entry)
        .speed_limit
        .min(graph.edge(way.exit).speed_limit);
    let steps = (length / SWEEP_STEP).ceil().max(1.0) as usize;
    // A strip whose middle lies `offset` metres to the right of the turn,
    // given how far along the turn it is, as a share of it.
    let strip = |width: f32, offset: &dyn Fn(f32) -> f32| {
        let place = |share: f32| {
            let direction = path.direction_at(share * length);
            let across = direction.perp() * offset(share);
            (path.point_at(share * length) + across, direction)
        };
        let (start, end) = (place(0.0), place(1.0));
        let mut points = vec![start.0 - start.1 * SEAM];
        points.extend((0..=steps).map(|step| place(step as f32 / steps as f32).0));
        points.push(end.0 + end.1 * SEAM);
        Sweep {
            line: Line::through(graph, way, points, speed),
            speeds: [way.entry, way.exit].map(|id| graph.edge(id).speed_limit),
            width,
        }
    };
    let band = band(graph, ways, way);
    let [right, left] = band.map(|[start, end]| start.min(end));
    let mut strips = vec![strip(right + left, &|_| (right - left) / 2.0)];
    for (side, [start, end]) in [1.0, -1.0].into_iter().zip(band) {
        let (narrow, wider) = (start.min(end), (end - start).abs());
        let parts = (wider / LANE_WIDTH - 0.01).ceil().max(0.0) as usize;
        for part in 1..=parts {
            // A little wider than the part, on the inside, so that no kerb
            // shows between it and the rest of the sweep.
            let width = wider / parts as f32 + SEAM;
            let out = wider * part as f32 / parts as f32;
            let kerb = move |share: f32| {
                let eased = tapers::smooth(share);
                narrow + out * if end > start { eased } else { 1.0 - eased }
            };
            strips.push(strip(width, &|share| side * (kerb(share) - width / 2.0)));
        }
    }
    strips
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

/// The sweeps at `node`: the strips swept by each lane that leaves a road
/// or joins one at a fork, which is every way through it but the turns back
/// and those along a road that carries on. None where the node is no fork.
pub(crate) fn sweeps(graph: &Graph, node: NodeId) -> Vec<Sweep> {
    if !junction::is_fork(graph, node) {
        return Vec::new();
    }
    let ways = junction::ways(graph, node);
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let leaves = |way: &&Movement| graph.carries_on(node, road(way.entry)) != Some(road(way.exit));
    let off_and_on = ways.iter().filter(leaves);
    off_and_on
        .flat_map(|&way| swept(graph, &ways, way))
        .collect()
}

/// Whether two ways through a node run side by side: from lanes next to
/// each other into lanes next to each other.
fn side_by_side(graph: &Graph, a: Movement, b: Movement) -> bool {
    beside(graph, a.entry, b.entry) && beside(graph, a.exit, b.exit)
}

/// Whether a way of `ways` leads across the line between `a` and `b`, two
/// ways side by side: from a lane on one side of the line to a lane on the
/// other, as where a lane leads into two and the lane beside it does too.
fn crossed(graph: &Graph, ways: &[Movement], a: Movement, b: Movement) -> bool {
    let lane = |lane: EdgeId| graph.edge(lane).lane;
    // The way of the two that is nearer the kerb.
    let kerb = if lane(a.entry) < lane(b.entry) { a } else { b };
    let same_lanes = |lane: EdgeId, other: EdgeId| {
        let (lane, other) = (graph.edge(lane), graph.edge(other));
        lane.segment == other.segment && lane.from == other.from
    };
    ways.iter().any(|way| {
        same_lanes(way.entry, kerb.entry)
            && same_lanes(way.exit, kerb.exit)
            && (lane(way.entry) <= lane(kerb.entry)) != (lane(way.exit) <= lane(kerb.exit))
    })
}

/// Whether a lane that `a` and `b` part from, if `split`, else come
/// together into, is on the way of the other too: it leads on to the road
/// that the other way leads to, or takes in the road that the other comes
/// from. So it is where a slip road leaves straight from a kerb lane that
/// goes on along the road as well, or joins straight into one. A line
/// between the two would lie across that lane.
fn shares_a_lane(graph: &Graph, ways: &[Movement], a: Movement, b: Movement, split: bool) -> bool {
    // The lane of a way at the end where the two are side by side, and the
    // road at its other end.
    let ends = |way: Movement| {
        let (near, far) = if split {
            (way.entry, way.exit)
        } else {
            (way.exit, way.entry)
        };
        (near, graph.edge(far).segment)
    };
    let also = |lane: Movement, other: Movement| {
        (ways.iter()).any(|&way| ends(way) == (ends(lane).0, ends(other).1))
    };
    also(a, b) || also(b, a)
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
/// `Sim::markings`. At a crossover, the guides through it. Else none at a
/// junction where traffic waits, nor where ways cross. Elsewhere, the line
/// between two lanes that run on side by side, and the line down the
/// middle of a road that carries on, go on through the node where there is
/// room to show them, and no way leads across. At a fork, a solid line is
/// painted between two lanes that part or come together, as far as the nose
/// of the ground between them: but none where one of the two lanes goes
/// both ways, as it would lie across that lane.
pub(crate) fn paint(graph: &Graph, node: NodeId) -> Vec<(f32, Line)> {
    if junction::is_crossover(graph, node) {
        return crossover_guides(graph, node);
    }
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
                let clear = !crossed(graph, &ways, a, b);
                clear.then(|| (MARKING_LANE, between(graph, a, b).0))
            } else if either_side_of_the_middle(graph, a, b) {
                let [start, end] = ends(graph, b);
                let middle = half_way(ends(graph, a), [end.0, start.0]).0;
                Some((MARKING_CENTRE, middle))
            } else {
                None
            };
            if let Some((kind, middle)) = through {
                if middle.length() > SHOWS {
                    // Paint through the node follows its faster surface.
                    let speed = graph
                        .edge(a.entry)
                        .speed_limit
                        .max(graph.edge(a.exit).speed_limit);
                    let line = Line::through(graph, a, middle.points().to_vec(), speed);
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
            let apart = (split || merge) && !shares_a_lane(graph, &ways, a, b, split);
            if fork && apart && !painted {
                let line = line_to_nose(graph, a, b, split, &mut lines);
                parted.extend(line.is_some().then_some(lanes));
                lines.extend(line.map(|line| (MARKING_SOLID, line)));
            }
        }
    }
    lines
}

/// The dashed lines that guide drivers through a crossover (see
/// `junction::is_crossover`): along both edges of each lane's way straight
/// on through the node, so that the lanes of the two roads show as an X.
/// Lanes side by side share the line between them. They are painted with
/// the long, bold dashes of a line down the middle of a road, not the fine
/// ones between lanes, so that the X reads at a glance.
fn crossover_guides(graph: &Graph, node: NodeId) -> Vec<(f32, Line)> {
    let mut lines = Vec::new();
    let ahead = |way: &Movement| lanes::turning(graph, way.entry, way.exit) == Turning::Ahead;
    for way in junction::ways(graph, node).into_iter().filter(ahead) {
        let Some(turn) = graph.turn(way.entry, way.exit) else {
            continue;
        };
        let (path, length) = (&turn.path, turn.length);
        let steps = (length / PAINT_STEP).ceil().max(1.0) as usize;
        let speed = graph.edge(way.entry).speed_limit;
        // With y pointing down, `perp` is the right-hand side. The lane
        // next to the middle has a line on its left too.
        let by_middle = graph.lanes_beside(way.entry).last() == Some(&way.entry);
        let sides: &[f32] = if by_middle { &[1.0, -1.0] } else { &[1.0] };
        for &side in sides {
            let points = (0..=steps).map(|step| {
                let at = length * step as f32 / steps as f32;
                path.point_at(at) + path.direction_at(at).perp() * side * LANE_WIDTH / 2.0
            });
            let line = Line::through(graph, way, points.collect(), speed);
            lines.push((MARKING_CENTRE, line));
        }
    }
    lines
}

/// The line between two ways through a fork that part if `split`, else come
/// together: along the edge of the lane of one, on the side of the other,
/// between the node and the nose, where the surfaces that the two sweep
/// part. `None` if they part at the node.
fn line_to_nose(
    graph: &Graph,
    a: Movement,
    b: Movement,
    split: bool,
    lines: &mut Vec<(f32, Line)>,
) -> Option<Line> {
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
    let (side, towards) = if lane(b) > lane(a) {
        (-1.0, 1)
    } else {
        (1.0, 0)
    };
    // The surfaces part where the middles of the lanes are further apart
    // than the two reach towards each other.
    let reach = reaches(graph, a)[2][towards] + reaches(graph, b)[2][1 - towards];
    let other = [
        &turn(b)?.path,
        &graph.edge(b.entry).path,
        &graph.edge(b.exit).path,
    ];
    let together = |middle: Vec2| {
        let apart = other.iter().map(|path| path.nearest(middle).1);
        apart.fold(f32::INFINITY, f32::min) <= reach
    };
    let steps = (length / PAINT_STEP).ceil().max(1.0) as usize;
    let (from, to) = rise(graph, a);
    // From the node out: the lanes part there, or come together there.
    let out = (0..=steps).map(|step| {
        let share = step as f32 / steps as f32;
        let share = if split { share } else { 1.0 - share };
        (share, path.point_at(share * length))
    });
    let (points, heights): (Vec<Vec2>, Vec<f32>) = out
        .take_while(|&(_, middle)| together(middle))
        .map(|(share, middle)| {
            let across = path.direction_at(share * length).perp() * side;
            (
                middle + across * LANE_WIDTH / 2.0,
                from + (to - from) * share,
            )
        })
        .unzip();
    if points.len() < 2 {
        return None;
    }
    let mut line = Line {
        points,
        heights,
        speed: graph.edge(if split { a.entry } else { a.exit }).speed_limit,
    };
    let entry = graph.edge(b.entry);
    let exit = graph.edge(b.exit);
    if graph.carries_on(entry.to, entry.segment) == Some(exit.segment) {
        let through = if split { exit } else { entry };
        let ramp = if split { a.exit } else { a.entry };
        if graph.segment(graph.edge(ramp).segment).lanes() == sim::graph::Lanes::one_way(1) {
            if line.points.len() == steps + 1 {
                continue_to_nose(graph, ramp, through, side, reach, &mut line);
            }
            // Carry the highway edge stripe around the outside of the
            // turn. A shared kerb lane has no stripe through the split.
            if side < 0. && graph.segment(through.segment).area().outside_town() {
                let points = (0..=steps)
                    .map(|i| {
                        let at = length * i as f32 / steps as f32;
                        path.point_at(at) + path.direction_at(at).perp() * (LANE_WIDTH / 2. - 0.5)
                    })
                    .collect();
                lines.push((MARKING_EDGE, Line::through(graph, a, points, line.speed)));
            }
        }
        paint_gore(&line, &through.path, side, lines);
    }
    Some(line)
}

/// On a shallow ramp the turn can end before the two strips part.
/// Follow the actual lane, stopping at its next junction.
fn continue_to_nose(
    graph: &Graph,
    id: EdgeId,
    through: &sim::graph::Edge,
    side: f32,
    reach: f32,
    line: &mut Line,
) {
    let ramp = graph.edge(id);
    let split = ramp.from == through.from;
    let room = ramp.lane_end() - ramp.lane_start();
    for step in 1..=(room / PAINT_STEP) as usize {
        let d = step as f32 * PAINT_STEP;
        let at = if split {
            ramp.lane_start() + d
        } else {
            ramp.lane_end() - d
        };
        let middle = ramp.path.point_at(at);
        let (along, distance) = through.path.nearest(middle);
        if distance > reach || along < through.lane_start() || along > through.lane_end() {
            break;
        }
        let across = ramp.path.direction_at(at).perp() * side;
        line.points.push(middle + across * LANE_WIDTH / 2.);
        line.heights.push(graph.lane_height(id, at));
    }
}

/// Mark the unused wedge between the two lane edges. Work from the nose
/// back so a short wedge still gets a stripe at its widest end.
fn paint_gore(line: &Line, through: &Path, side: f32, lines: &mut Vec<(f32, Line)>) {
    let edge = |p: Vec2| {
        let at = through.nearest(p).0;
        through.point_at(at) - through.direction_at(at).perp() * side * LANE_WIDTH / 2.
    };
    let boundary: Vec<_> = line.points.iter().copied().map(edge).collect();
    let mut last = None;
    for i in (2..line.points.len()).rev() {
        let a = line.points[i];
        let b = boundary[i];
        let width = a.distance(b);
        if !(1.4..=LANE_WIDTH + 0.1).contains(&width)
            || last.is_some_and(|p: Vec2| p.distance(a) < 3.)
        {
            continue;
        }
        let back = line.points[i - 1];
        let tip = back.lerp(boundary[i - 1], 0.5);
        let stripe = Line {
            points: vec![a.lerp(b, 0.12), tip, b.lerp(a, 0.12)],
            heights: vec![line.heights[i], line.heights[i - 1], line.heights[i]],
            speed: line.speed,
        };
        lines.push((MARKING_EDGE, stripe));
        last = Some(a);
    }
    if last.is_some() {
        lines.push((
            MARKING_EDGE,
            Line {
                points: boundary,
                heights: line.heights.clone(),
                speed: line.speed,
            },
        ));
    }
}

/// The roads that carry on through the fork or the crossover at `node`, as
/// pairs: each road and the road it carries on into. They meet in a patch
/// of their own, as at any node; the lanes of the other roads at a fork are
/// laid as sweeps. At a crossover the two roads each carry on, so their
/// patches cross in an X. `None` where the node is neither.
pub(crate) fn roads_through(graph: &Graph, node: NodeId) -> Option<Vec<[SegmentId; 2]>> {
    if !junction::is_crossover(graph, node) && !junction::is_fork(graph, node) {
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

    /// As `slip_road` on the ground, but with no lane more by the kerb:
    /// the slip road leaves straight from the kerb lane of the road, or
    /// joins straight into it.
    fn slip_road_with_no_lane(lanes: Lanes, leaving: bool) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let side = if leaving { 1.0 } else { -1.0 };
        let [west, fork, east, far] = [
            (-300.0, 0.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (120.0 * side, 50.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        for (a, b) in [(west, fork), (fork, east)] {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 14.0, lanes);
        }
        let away = Bezier::arc_to(Vec2::ZERO, Vec2::X * side, Vec2::new(120.0 * side, 50.0));
        if leaving {
            graph.add_segment_with(fork, far, away, 8.0, Lanes::one_way(1));
        } else {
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

    /// A one-way road east that splits at the origin into one bearing left
    /// and one bearing right, with `lanes` lanes each, in that order: the
    /// graph, and the lanes of each of the three.
    fn split(lanes: [u8; 3]) -> (Graph, [Vec<EdgeId>; 3]) {
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -30.0), (200.0, 30.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: u8| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            let road = graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes));
            graph.segment(road).forward.clone()
        };
        let lanes = [
            road(start, fork, lanes[0]),
            road(fork, left, lanes[1]),
            road(fork, right, lanes[2]),
        ];
        (graph, lanes)
    }

    /// The strips of `road_surfaces()`, each as the line down its middle
    /// and how wide it is.
    pub(crate) fn surface_strips(sim: &Sim) -> Vec<(Vec<Vec2>, f32)> {
        let surfaces = sim.road_surfaces();
        let strips = lines(&surfaces, 3, 2).into_iter();
        strips
            .map(|(head, points)| {
                let points = points.iter().map(|point| point.truncate());
                (points.collect(), head[2])
            })
            .collect()
    }

    /// How far `point` is clear of the surface laid as `strips`, m: less
    /// than nothing where it lies on it.
    pub(crate) fn clear_of(strips: &[(Vec<Vec2>, f32)], point: Vec2) -> f32 {
        let off = |line: &Vec<Vec2>| {
            let pieces = line.windows(2).map(|ends| {
                let along = ends[1] - ends[0];
                let share = (point - ends[0]).dot(along) / along.length_squared().max(1e-9);
                point.distance(ends[0] + along * share.clamp(0.0, 1.0))
            });
            pieces.fold(f32::INFINITY, f32::min)
        };
        let clear = strips.iter().map(|(line, width)| off(line) - width / 2.0);
        clear.fold(f32::INFINITY, f32::min)
    }

    /// How far the surface laid as `strips` reaches from `from`, a place on
    /// it, towards `across`, m.
    pub(crate) fn reaches(strips: &[(Vec<Vec2>, f32)], from: Vec2, across: Vec2) -> f32 {
        let on = |far: f32| clear_of(strips, from + across * far) <= 0.0;
        let mut off = 0.25;
        while on(off) {
            off += 0.25;
            assert!(off < 40.0, "no edge from {from} towards {across}");
        }
        let mut reach = off - 0.25;
        for _ in 0..16 {
            let middle = (reach + off) / 2.0;
            if on(middle) {
                reach = middle;
            } else {
                off = middle;
            }
        }
        reach
    }

    /// Places a metre apart down the middle of the lanes of `way`, each
    /// with the direction of travel there: along its turn, and 40 m of the
    /// lane that it leaves the fork by if `leaving`, else of the lane that
    /// it comes to the fork by. They are listed from the fork out.
    fn stations(graph: &Graph, way: Movement, leaving: bool) -> Vec<(Vec2, Vec2)> {
        let every_metre = |path: &Path, from: f32, to: f32| -> Vec<(Vec2, Vec2)> {
            let steps = (to - from).round() as usize;
            let at = |step: usize| from + (to - from) * step as f32 / steps as f32;
            let places =
                (0..=steps).map(|step| (path.point_at(at(step)), path.direction_at(at(step))));
            places.collect()
        };
        let turn = &graph.turn(way.entry, way.exit).unwrap().path;
        let mut places = every_metre(turn, 0.0, turn.length());
        // The lane and the turn meet at one place, listed once.
        if leaving {
            let lane = graph.edge(way.exit);
            let (from, to) = (lane.lane_start(), lane.lane_start() + 40.0);
            places.extend(every_metre(&lane.path, from, to).into_iter().skip(1));
        } else {
            let lane = graph.edge(way.entry);
            let mut before = every_metre(&lane.path, lane.lane_end() - 40.0, lane.lane_end());
            before.pop();
            before.extend(places);
            before.reverse();
            places = before;
        }
        places
    }

    /// Checks the two kerbs of a road that leaves a fork or joins it, laid
    /// as the strips `own`, at `stations` down the middle of its lane from
    /// the fork out. Each kerb runs on with no step and no sudden turn.
    /// The one on the `gore` side, 1 for the right of its traffic and -1
    /// for the left, parts once from the rest of the surface there, laid
    /// as `other`, and never comes nearer to it again. Returns how far
    /// from the middle of the lane each kerb is at each place: on the
    /// right, and on the left.
    fn kerbs_run_smooth(
        own: &[(Vec<Vec2>, f32)],
        other: &[(Vec<Vec2>, f32)],
        stations: &[(Vec2, Vec2)],
        gore: f32,
        case: &str,
    ) -> [Vec<f32>; 2] {
        [1.0, -1.0].map(|side: f32| {
            let across = |direction: Vec2| direction.perp() * side;
            let reach = |&(at, direction): &(Vec2, Vec2)| reaches(own, at, across(direction));
            let reach: Vec<f32> = stations.iter().map(reach).collect();
            let kerb = stations.iter().zip(&reach);
            let kerb: Vec<Vec2> = kerb
                .map(|(&(at, to), &reach)| at + across(to) * reach)
                .collect();
            for (at, pair) in reach.windows(2).enumerate() {
                let step = (pair[1] - pair[0]).abs();
                assert!(
                    step < 0.35,
                    "{case}, side {side}: a step of {step} m at {at}"
                );
            }
            for (at, three) in kerb.windows(3).enumerate() {
                let turn = (three[1] - three[0]).angle_to(three[2] - three[1]).abs();
                assert!(turn < 0.1, "{case}, side {side}: a turn of {turn} at {at}");
            }
            if side == gore {
                let clear: Vec<f32> = kerb.iter().map(|&point| clear_of(other, point)).collect();
                let parts = clear.iter().position(|&clear| clear > 0.05);
                let parts = parts.unwrap_or_else(|| panic!("{case}: the kerbs never part"));
                for (at, pair) in clear[parts..].windows(2).enumerate() {
                    let nearer = pair[0] - pair[1];
                    assert!(nearer < 0.01, "{case}: {nearer} m nearer at {}", parts + at);
                }
            }
            reach
        })
    }

    /// How far the road of `lane` reaches from the middle of the lane: to
    /// the right of its traffic, and to the left.
    fn to_kerbs(graph: &Graph, lane: EdgeId) -> [f32; 2] {
        let lanes = graph.segment(graph.edge(lane).segment).lanes();
        let (right, left) = lanes.kerbs();
        let offset = lanes.offset(true, graph.edge(lane).lane);
        [right - offset, left + offset]
    }

    /// The lines of `markings()` of `kind`, as the points of each.
    fn painted(sim: &Sim, kind: f32) -> Vec<Vec<Vec2>> {
        let markings = sim.markings();
        (lines(&markings, 3, 2).into_iter())
            .filter(|(head, _)| head[1] == kind)
            .map(|(_, points)| points.iter().map(|point| point.truncate()).collect())
            .collect()
    }

    /// Two one-way carriageways with `lanes` that cross over at the
    /// origin at `degrees`, as in a diverging diamond, 100 m out each way.
    fn crossover(degrees: f32, lanes: u8) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        let half = (degrees / 2.0).to_radians();
        for heading in [
            Vec2::new(half.cos(), -half.sin()),
            Vec2::new(-half.cos(), -half.sin()),
        ] {
            let [start, end] = [-100.0, 100.0].map(|far| {
                let at = heading * far;
                graph.add_node(at.x, at.y)
            });
            for (a, b) in [(start, middle), (middle, end)] {
                let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
                graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes));
            }
        }
        (graph, middle)
    }

    #[test]
    fn the_two_roads_of_a_crossover_cross_in_an_x_with_no_patch_round_it() {
        let (graph, node) = crossover(44.0, 1);
        let patches = crate::surfaces::junction_patches(&graph, node);
        // A patch for each road, along it and no wider than it.
        assert_eq!(patches.len(), 2);
        let half_width = Lanes::one_way(1).half_width();
        let half = (44.0_f32 / 2.0).to_radians();
        let roads = [
            Vec2::new(half.cos(), -half.sin()),
            Vec2::new(-half.cos(), -half.sin()),
        ];
        for (corners, ..) in &patches {
            let wide = |along: Vec2| {
                (corners.iter())
                    .map(|&corner| along.perp_dot(corner).abs())
                    .fold(0.0, f32::max)
            };
            let wide = wide(roads[0]).min(wide(roads[1]));
            assert!(wide < half_width + 0.05, "{wide} m out");
        }
    }

    #[test]
    fn dashed_lane_guides_run_through_a_crossover() {
        for lanes in [1, 2] {
            let (graph, node) = crossover(40.0, lanes);
            let ahead =
                |way: &Movement| lanes::turning(&graph, way.entry, way.exit) == Turning::Ahead;
            let paths: Vec<&Path> = (junction::ways(&graph, node).into_iter())
                .filter(ahead)
                .map(|way| &graph.turn(way.entry, way.exit).unwrap().path)
                .collect();
            let guides = paint(&graph, node);
            // A line by each lane, and one more by the middle lane of each
            // carriageway.
            assert_eq!(guides.len(), 2 * (lanes as usize + 1), "{lanes} lanes");
            for (kind, line) in &guides {
                assert_eq!(*kind, MARKING_CENTRE);
                assert!(line.points.len() > 5);
                // Along the edge of a lane through the node.
                let edge_of = |path: &&Path| {
                    (line.points.iter())
                        .all(|&point| (path.nearest(point).1 - LANE_WIDTH / 2.0).abs() < 0.05)
                };
                assert!(paths.iter().any(edge_of), "{lanes} lanes");
            }
            // The guides of the two carriageways cross in an X.
            let heading = |line: &Line| {
                let points = &line.points;
                (points[points.len() - 1] - points[0]).normalize()
            };
            let first = heading(&guides[0].1);
            assert!(
                guides
                    .iter()
                    .any(|(_, line)| heading(line).dot(first) < 0.0)
            );
            // And they are among the markings that the map draws.
            let sim = sim_of(graph);
            let drawn = painted(&sim, MARKING_CENTRE);
            for (_, guide) in &guides {
                assert!(drawn.contains(&guide.points));
            }
        }
    }

    #[test]
    fn the_lane_onto_or_off_a_slip_road_is_laid_as_the_slip_road_carried_back_to_the_fork() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                let (graph, fork) = slip_road(lanes, leaving, 0);
                let way = slip_way(&graph, fork);
                let turn = graph.turn(way.entry, way.exit).unwrap().clone();
                assert!(turn.length > 20.0, "{case}: {} m", turn.length);
                // The slip road has its lane on the right, so its middle
                // lies half a lane to the left of the lane.
                let half = LANE_WIDTH / 2.0;
                let [start, end] = ends(&graph, way).map(|(at, to)| at - to.perp() * half);
                let sim = sim_of(graph);

                let surfaces = sim.road_surfaces();
                let mut sweeps = (lines(&surfaces, 3, 2).into_iter())
                    .filter(|(_, points)| runs_between(points, start, end));
                let (head, points) = sweeps.next().expect(&case);
                assert!(sweeps.next().is_none(), "{case}");
                // As wide as the slip road, and of its colour: the slower
                // of the two roads.
                assert_eq!(head[1..], [8.0, 2.0 * LANE_WIDTH], "{case}");
                for point in &points {
                    let off = turn.path.nearest(point.truncate()).1;
                    assert!(
                        (off - half).abs() < SEAM + 0.01,
                        "{case}: {off} m off the turn"
                    );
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
        let sim = sim_of(graph);
        let mut stop_lines = 0;
        road_markings(&sim.world, side, &mut |kind, _| {
            stop_lines += usize::from(kind == MARKING_STOP);
        });
        assert_eq!(stop_lines, 1);
        let patches = patches_at(&sim, Vec2::ZERO);
        assert_eq!(patches.len(), 1);
        assert!(patches[0].len() > 2);
        let surfaces = sim.road_surfaces();
        assert_eq!(lines(&surfaces, 3, 2).len(), 3);
    }

    #[test]
    fn roads_that_no_way_leads_between_keep_the_patch_where_they_meet() {
        // Three one-way roads that all leave one node.
        let mut graph = Graph::new();
        let [middle, east, north, south] = [(0.0, 0.0), (200.0, 0.0), (0.0, -200.0), (0.0, 200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        for end in [east, north, south] {
            let curve = Bezier::straight(Vec2::ZERO, graph.node(end).pos);
            graph.add_segment_with(middle, end, curve, 10.0, Lanes::one_way(1));
        }
        assert!(sweeps(&graph, middle).is_empty());
        let sim = sim_of(graph);
        let patches = patches_at(&sim, Vec2::ZERO);
        assert_eq!(patches.len(), 1);
        assert!(patches[0].len() > 2);
    }

    #[test]
    fn the_yield_sign_beside_a_merge_selects_the_slip_road() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            let (graph, node) = slip_road_with_no_lane(lanes, false);
            let slip = graph.edge(slip_way(&graph, node).entry).segment;
            let mut sim = sim_of(graph);
            sim.world.sign_every_junction();
            assert_eq!(sim.sign_at(node.0, slip.0), 1);
            let controls = sim.junction_controls();
            let [kind, x, y, _, _, _] = controls[..] else {
                panic!("{controls:?}")
            };
            assert_eq!(kind, 4.);
            let at = sim.approach_at(x, y, 6.);
            assert_eq!(
                at.get(..2),
                Some(&[node.0 as f32, slip.0 as f32][..]),
                "{lanes:?} {x} {y}"
            );
            assert_eq!(at[5..], [x, y]);
            sim.set_sign(node.0, slip.0, 0);
            assert!(sim.junction_controls().is_empty());
            assert!(sim.undo());
            assert_eq!(sim.junction_controls(), controls);
            assert!(sim.redo());
            assert!(sim.junction_controls().is_empty());
            let loaded = Sim::load(&sim.save()).unwrap();
            assert!(loaded.junction_controls().is_empty());
        }
    }

    #[test]
    fn no_stop_line_is_painted_where_a_slip_road_has_its_own_lane() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            let (graph, fork) = slip_road(lanes, false, 0);
            let roads = graph.segments_at(fork);
            let mut world = World::new(graph);
            world.sign_every_junction();
            for road in roads {
                road_markings(&world, road, &mut |kind, _| {
                    assert_ne!(kind, MARKING_STOP, "{lanes:?}");
                });
            }
        }
    }

    #[test]
    fn a_stop_line_is_painted_at_a_fork_where_lights_or_a_sign_make_drivers_wait() {
        for level in [0, 1] {
            let (graph, fork) = slip_road(Lanes::one_way(2), false, level);
            let slip = graph.edge(slip_way(&graph, fork).entry).segment;
            let mut sim = sim_of(graph);
            let stop_lines = |sim: &Sim| {
                let (list, head, per_point, kind) = match level {
                    0 => (sim.markings(), 3, 2, MARKING_STOP),
                    _ => (sim.raised_roads(), 4, 3, 1.0 + MARKING_STOP),
                };
                let list = lines(&list, head, per_point);
                let stop = list.into_iter().filter(|(head, _)| head[1] == kind);
                stop.map(|(_, points)| points).collect::<Vec<_>>()
            };
            let swept = sweeps(sim.world.graph(), fork).len();
            assert!(swept > 0 && stop_lines(&sim).is_empty());
            // A sign on the slip road: its drivers wait, those on the road
            // do not.
            for sign in [1, 2] {
                sim.set_sign(fork.0, slip.0, sign);
                let waits = stop_lines(&sim);
                assert_eq!(waits.len(), 1, "sign {sign}, level {level}");
                assert!(waits[0].iter().all(|point| point.y > 1.0));
            }
            sim.set_sign(fork.0, slip.0, 0);
            assert!(stop_lines(&sim).is_empty());
            // Lights: the drivers on both roads into the fork wait.
            sim.set_lights(fork.0, true);
            assert_eq!(stop_lines(&sim).len(), 2, "lights, level {level}");
            // The fork is laid as a fork all the same.
            assert_eq!(sweeps(sim.world.graph(), fork).len(), swept);
        }
    }

    #[test]
    fn no_kerb_shows_between_lanes_that_leave_side_by_side() {
        let (graph, [trunk, two, _]) = split([3, 2, 1]);
        let [inner, outer] = [1, 2].map(|lane| Movement {
            entry: trunk[lane],
            exit: two[lane - 1],
        });
        let (between, _) = between(&graph, inner, outer);
        let sim = sim_of(graph);
        assert!(patches_at(&sim, Vec2::ZERO).is_empty());

        // The line between the two lies well inside the surface all the
        // way from the trunk to the road they leave by.
        let strips = surface_strips(&sim);
        for &point in between.points() {
            let clear = clear_of(&strips, point);
            assert!(clear < -1.0, "{clear} m at {point}");
        }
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
    fn gore_chevrons_fit_between_the_through_lane_and_the_turn_in_both_directions() {
        for leaving in [true, false] {
            let lanes = Lanes::one_way(2);
            let (graph, fork) = slip_road(lanes, leaving, 0);
            let way = slip_way(&graph, fork);
            let turn = &graph.turn(way.entry, way.exit).unwrap().path;
            let lines = paint(&graph, fork);
            let stripes: Vec<_> = lines
                .iter()
                .filter(|(kind, line)| *kind == crate::MARKING_EDGE && line.points.len() == 3)
                .collect();
            assert!(!stripes.is_empty());
            for (_, line) in stripes {
                let [a, tip, b] = line.points[..] else {
                    unreachable!()
                };
                assert!(tip.x.abs() < a.x.abs().min(b.x.abs()));
                for p in [a, tip, b] {
                    assert!(p.y >= lanes.half_width() - 0.05);
                    assert!(turn.nearest(p).1 >= LANE_WIDTH / 2. - 0.05);
                }
            }
            let (bare, node) = slip_road_with_no_lane(lanes, leaving);
            assert!(
                !paint(&bare, node)
                    .iter()
                    .any(|(kind, _)| *kind == crate::MARKING_EDGE)
            );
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
            // ...to the nose, where the kerb of the slip road comes out
            // from under the kerb of the road: its lane is then as far
            // from the road as its spare half is wide.
            let nose = line[line.len() - 1];
            let apart = nose.y - edge;
            assert!((apart - LANE_WIDTH).abs() < 0.3, "{apart}");
            assert!(nose.x.abs() > 10.0, "{nose}");
        }
    }

    #[test]
    fn no_solid_line_lies_across_the_kerb_lane_where_a_slip_road_has_no_lane_beside_it() {
        for (lanes, leaving) in [
            (Lanes::one_way(2), true),
            (Lanes::one_way(2), false),
            (Lanes::two_way(2), true),
            (Lanes::two_way(2), false),
        ] {
            let case = format!("{lanes:?}, leaving: {leaving}");
            let (graph, fork) = slip_road_with_no_lane(lanes, leaving);
            assert!(junction::is_fork(&graph, fork), "{case}");
            let roads = graph.segments_at(fork);
            // The line between the kerb lane and the lane beside it.
            let edge = (lanes.offset(true, 0) + lanes.offset(true, 1)) / 2.0;
            let sim = sim_of(graph);
            // The kerb lane goes straight on too, so a solid line from the
            // fork to the nose would lie across it.
            assert_eq!(
                painted(&sim, MARKING_SOLID),
                Vec::<Vec<Vec2>>::new(),
                "{case}"
            );
            // The line between the lanes of the road goes on past the
            // fork, with no gap either side of it.
            let lane_lines = painted(&sim, MARKING_LANE);
            let covers = |x: f32| {
                lane_lines.iter().any(|line| {
                    let (first, last) = (line[0], line[line.len() - 1]);
                    (first.x.min(last.x)..=first.x.max(last.x)).contains(&x)
                        && line.iter().all(|point| (point.y - edge).abs() < 0.05)
                })
            };
            assert!(covers(-1.0) && covers(1.0), "{case}");
            // And no one waits there.
            for road in roads {
                road_markings(&sim.world, road, &mut |kind, _| {
                    assert_ne!(kind, MARKING_STOP, "{case}");
                });
            }
        }
    }

    #[test]
    fn where_a_road_splits_a_solid_line_parts_the_two_and_the_lane_line_goes_on_through() {
        let (graph, [trunk, two, _]) = split([3, 2, 1]);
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

    #[test]
    fn no_lane_line_is_painted_through_a_node_where_a_way_leads_across_it() {
        // A one-way road with two lanes that runs on into three.
        let mut graph = Graph::new();
        let [west, middle, east] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: u8| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            let road = graph.add_segment_with(a, b, curve, 14.0, Lanes::one_way(lanes));
            graph.segment(road).forward.clone()
        };
        let (two, three) = (road(west, middle, 2), road(middle, east, 3));
        let lane_lines = |graph: &Graph, links: &[(usize, usize)]| {
            let mut graph = graph.clone();
            let links = links.iter().map(|&(from, to)| (two[from], three[to]));
            graph.set_connections(middle, Some(links.collect()));
            let paint = paint(&graph, middle).into_iter();
            let lines = paint.filter(|(kind, _)| *kind == MARKING_LANE);
            lines.map(|(_, line)| line.points).collect::<Vec<_>>()
        };
        // Each lane leads into the lane across from it and the one beside
        // that: cars from both lanes cross where a line would run.
        assert!(lane_lines(&graph, &[(0, 0), (0, 1), (1, 1), (1, 2)]).is_empty());
        // The lane by the kerb runs on, and the other fans out into two:
        // no way crosses the line between the two lanes.
        let lines = lane_lines(&graph, &[(0, 0), (1, 1), (1, 2)]);
        assert_eq!(lines.len(), 1);
        let (first, last) = (lines[0][0], lines[0][lines[0].len() - 1]);
        assert!(first.y.abs() < 0.05 && (last.y - LANE_WIDTH / 2.0).abs() < 0.05);
    }

    #[test]
    fn the_kerbs_of_a_slip_road_run_smooth_from_its_lane_at_the_fork_to_the_road() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                let (graph, fork) = slip_road(lanes, leaving, 0);
                let way = slip_way(&graph, fork);
                let stations = stations(&graph, way, leaving);
                let slip_lane = if leaving { way.exit } else { way.entry };
                let [right, left] = to_kerbs(&graph, slip_lane);
                let sim = sim_of(graph);
                // The slip road and its sweep lie on one side of the fork,
                // and do not run along the road as the rest does.
                let beyond = |point: &Vec2| point.x * if leaving { 1.0 } else { -1.0 } > -1.0;
                let (own, other): (Vec<_>, Vec<_>) =
                    surface_strips(&sim).into_iter().partition(|(line, _)| {
                        let rise = line[line.len() - 1].y - line[0].y;
                        line.iter().all(beyond) && rise.abs() > 1.0
                    });

                // The road is on the left of the slip road.
                let [on_right, on_left] = kerbs_run_smooth(&own, &other, &stations, -1.0, &case);
                // On the outside the kerb is that of the lane all the way.
                for reach in &on_right {
                    assert!((reach - right).abs() < 0.02, "{case}: {reach} m");
                }
                // On the side of the road it is that of the slip road, as
                // wide as it is, as soon as it shows.
                let far = on_left[on_left.len() - 1];
                assert!((far - left).abs() < 0.02, "{case}: {far} m");
                assert!(left > LANE_WIDTH);
            }
        }
    }

    #[test]
    fn the_kerbs_of_the_roads_that_a_road_splits_into_run_smooth_from_the_fork() {
        for lanes in [[2, 2, 1], [2, 1, 1], [3, 2, 1], [1, 1, 1]] {
            let (graph, [_, left, _]) = split(lanes);
            let fork = graph.edge(left[0]).from;
            let ways = junction::ways(&graph, fork);
            let cases: Vec<_> = (ways.iter())
                .map(|&way| {
                    let bears_left = left.contains(&way.exit);
                    let stations = stations(&graph, way, true);
                    (way, bears_left, stations, to_kerbs(&graph, way.exit))
                })
                .collect();
            let sim = sim_of(graph);
            for (way, bears_left, stations, to_kerbs) in cases {
                let case = format!("{lanes:?}, {way:?}");
                // The road to the left ends north of the trunk, and the
                // road to the right south of it.
                let side = if bears_left { -1.0 } else { 1.0 };
                let (own, other): (Vec<_>, Vec<_>) =
                    surface_strips(&sim).into_iter().partition(|(line, _)| {
                        line.iter().all(|point| point.x > -1.0)
                            && line[line.len() - 1].y * side > 0.0
                    });
                // The other road is on the right of the one to the left.
                let reach = kerbs_run_smooth(&own, &other, &stations, -side, &case);
                // Each kerb ends as the kerb of the road.
                for (reach, kerb) in reach.iter().zip(to_kerbs) {
                    let far = reach[reach.len() - 1];
                    assert!((far - kerb).abs() < 0.02, "{case}: {far} m, not {kerb} m");
                }
            }
        }
    }
}
