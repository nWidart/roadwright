//! Find anchors, headings and guide lines near the pointer.

use super::slip::{Slip, slip_way};
use super::{
    ANGLE_PULL, ANGLE_STEP, Anchor, GUIDE_RANGE, GUIDES_PARALLEL, MIN_ANGLE, MIN_LENGTH, Options,
    STREET_ROOM, nearer_end, off_junction,
};
use crate::curve::unit_vector;
use crate::elevation;
use crate::graph::{Graph, LANE_WIDTH, Lanes, NodeId, SLIP_ANGLE, SegmentId, runs_on};
use crate::junction;
use glam::Vec2;

/// What a road ending at `point` on the ground would attach to. See
/// `anchor_at_level`.
pub fn anchor_at(graph: &Graph, point: Vec2, reach: f32) -> Anchor {
    anchor_at_level(graph, point, reach, 0)
}

/// What a road ending at `point` at `level` would attach to: the nearest
/// junction at that level within `reach`, else the nearest road that is at
/// that level all along, else nothing. On a road inside the junction at
/// one of its ends, or nearly, it is that junction.
pub fn anchor_at_level(graph: &Graph, point: Vec2, reach: f32, level: i8) -> Anchor {
    let clear = |segment| clear_of_junctions(graph, segment);
    anchor_clear(graph, point, reach, level, None, clear)
}

pub(super) fn end_anchor(graph: &Graph, start: Anchor, point: Vec2, options: Options) -> Anchor {
    let clear = |segment| clear_of_junctions(graph, segment);
    anchor_clear(
        graph,
        point,
        options.reach(),
        options.level,
        Some(start),
        clear,
    )
}

/// What `point` on the ground picks, as `anchor_at` says, but on a road
/// within `STREET_ROOM` of an end it is that end. For the layouts and the
/// roundabouts that the game makes, which keep their pieces roomy, and for
/// picking a junction.
pub fn roomy_anchor(graph: &Graph, point: Vec2, reach: f32) -> Anchor {
    let clear = |segment| {
        let length = graph.segment(segment).centre.length();
        (STREET_ROOM, length - STREET_ROOM)
    };
    anchor_clear(graph, point, reach, 0, None, clear)
}

/// The stretch of `segment` where another road may meet it, from and to
/// how far along it: `MIN_LENGTH` clear of the junctions at its ends, each
/// where its lanes reach the junction. Whether a new junction there leaves
/// room enough for its lanes is for the plan to find out.
pub(super) fn clear_of_junctions(graph: &Graph, segment: SegmentId) -> (f32, f32) {
    let (start, end) = graph.setbacks(segment);
    let length = graph.segment(segment).centre.length();
    (start + MIN_LENGTH, length - end - MIN_LENGTH)
}

/// What a road ending at `point` at `level` would attach to, as
/// `anchor_at_level` says, where `clear` gives the stretch of a road where
/// another may meet it. Outside that stretch, it is the nearer end.
fn anchor_clear(
    graph: &Graph,
    point: Vec2,
    reach: f32,
    level: i8,
    start: Option<Anchor>,
    clear: impl Fn(SegmentId) -> (f32, f32),
) -> Anchor {
    let at_level = |node: NodeId| graph.node(node).level == level;
    let nearest_node = graph
        .live_nodes()
        .filter(|&node| at_level(node))
        .map(|node| (node, graph.node(node).pos.distance(point)))
        .filter(|&(_, apart)| apart <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    // When extending a road, let a closer street win over the starting
    // pin. Keep the pin if there is no street, so a return can't make a stub.
    let mut fallback = Anchor::Free(point);
    let mut reach = reach;
    if let Some((node, distance)) = nearest_node {
        if start != Some(Anchor::Node(node)) || distance == 0.0 {
            return Anchor::Node(node);
        }
        fallback = Anchor::Node(node);
        reach = distance.next_down();
    }
    let nearest_road = graph
        .live_segments()
        .filter(|&segment| at_level_all_along(graph, segment, level))
        .filter_map(|segment| {
            let (along, apart) = graph.segment(segment).centre.nearest_within(point, reach)?;
            Some((segment, along, apart))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2));
    let Some((segment, along, _)) = nearest_road else {
        return fallback;
    };
    // Too near an end to leave a piece of road in between: use the end.
    let (low, high) = clear(segment);
    if along < low || along > high {
        return Anchor::Node(nearer_end(graph, segment, along));
    }
    Anchor::Road { segment, along }
}

/// Whether a road has lanes both ways.
fn two_way(graph: &Graph, segment: SegmentId) -> bool {
    !graph.segment(segment).is_one_way()
}

/// Whether a road is at `level` all along.
fn at_level_all_along(graph: &Graph, segment: SegmentId, level: i8) -> bool {
    let road = graph.segment(segment);
    graph.node(road.from).level == level && graph.node(road.to).level == level
}

/// Where a slip road ending at `point` at `level` would meet the side of a
/// road: the road at that level that `point` is beside, not on, with its
/// kerb within `reach`. A slip road meets the side of a road, so on a wide
/// road the pointer need not reach its middle. It is in the outer lane or
/// beyond the kerb. A junction in the middle of the road does not take it:
/// it moves along to leave room for a piece of road in between.
pub(super) fn slip_anchor(
    graph: &Graph,
    point: Vec2,
    options: Options,
    level: i8,
) -> Option<Anchor> {
    let reach = options.reach();
    let (segment, along, _) = graph
        .live_segments()
        .filter(|&segment| at_level_all_along(graph, segment, level))
        .filter_map(|segment| {
            let road = graph.segment(segment);
            let widest = road.lanes().half_width();
            let (along, apart) = road.centre.nearest_within(point, reach + widest)?;
            let middle = road.centre.point_at(along);
            let kerb = kerb_toward(graph, segment, along, point).distance(middle);
            // The median is never a slip kerb. A large touch radius must
            // not pull a pin across a divided highway to the far stream.
            if road.centre.direction_at(along).perp_dot(point - middle) < 0.0
                && (Anchor::Road { segment, along }).on_divided_highway(graph)
            {
                return None;
            }
            // In the outer lane or beyond it.
            let beside = apart >= kerb - LANE_WIDTH && apart - kerb <= reach;
            beside.then_some((segment, along, apart - kerb))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    let road = graph.segment(segment);
    let length = road.centre.length();
    // A ramp on the opposite kerb is a precise snap target. Do not
    // slide the second ramp away from the first one.
    if options.assist && !road.backward.is_empty() {
        let node = nearer_end(graph, segment, along);
        if along.min(length - along) <= reach
            && let Some(slip) = Slip::opposite(graph, node)
            && slip.heading(graph).perp().dot(point - graph.node(node).pos) > 0.0
        {
            return Some(Anchor::Node(node));
        }
    }
    // Only off a junction in the middle of a two-way road: the end of a
    // one-way road splits or joins at the junction itself, and so does the
    // other of a pair of one-way roads where a two-way road ends.
    let slides = |node: NodeId| {
        two_way(graph, segment)
            && graph.segments_at(node).len() > 1
            && pair_start(graph, node).is_none()
    };
    let off = off_junction(graph, segment);
    let along = if along < off && slides(road.from) {
        off
    } else if length - along < off && slides(road.to) {
        length - off
    } else {
        along
    };
    (along >= STREET_ROOM && length - along >= STREET_ROOM)
        .then_some(Anchor::Road { segment, along })
}

/// The level of `anchor`, or `free` for open ground.
pub fn anchor_level(graph: &Graph, anchor: Anchor, free: i8) -> i8 {
    match anchor {
        Anchor::Free(_) => free,
        Anchor::Node(node) => graph.node(node).level,
        Anchor::Road { segment, along } => {
            let t = graph.segment(segment).centre.param_at(along);
            graph.height(segment, t).round() as i8
        }
    }
}

/// The point on the kerb of `segment`, `along` its middle, on the side of
/// `toward`.
pub fn kerb_toward(graph: &Graph, segment: SegmentId, along: f32, toward: Vec2) -> Vec2 {
    let road = graph.segment(segment);
    let point = road.centre.point_at(along);
    // With y pointing down, `perp` is the right-hand side.
    let right = road.centre.direction_at(along).perp();
    let (right_kerb, left_kerb) = road.lanes().kerbs();
    if right.dot(toward - point) >= 0.0 {
        point + right * right_kerb
    } else {
        point - right * left_kerb
    }
}

/// Where a road would start at `point`: on what is there at
/// `level`, or else on what is there at any level. A one-way road beside a
/// road starts on its side, as a slip road. Only free starts snap to guides.
pub(super) fn start_at(
    graph: &Graph,
    point: Vec2,
    options: Options,
) -> (Anchor, Vec<(Vec2, Vec2)>) {
    let (reach, level) = (options.reach(), options.level);
    let others = (elevation::LOWEST..=elevation::HIGHEST).filter(move |&other| other != level);
    let levels = || std::iter::once(level).chain(others.clone());
    let slip = (options.lanes.backward == 0)
        .then(|| levels().find_map(|level| slip_anchor(graph, point, options, level)))
        .flatten();
    let anchor = slip
        .or_else(|| {
            levels()
                .map(|level| anchor_at_level(graph, point, reach, level))
                .find(|anchor| !anchor.is_free())
        })
        .unwrap_or(Anchor::Free(point));
    if options.assist && anchor.is_free() {
        let nearby = guides(graph, None, point);
        let snapped = snap_to_guides(&nearby, point, reach);
        return (Anchor::Free(snapped), guides_through(&nearby, snapped));
    }
    (anchor, Vec::new())
}

/// Whether a road is on the ground all along.
pub(super) fn on_ground(graph: &Graph, segment: SegmentId) -> bool {
    at_level_all_along(graph, segment, 0)
}

/// The road whose middle is nearest `point` and within `reach`.
pub fn segment_at(graph: &Graph, point: Vec2, reach: f32) -> Option<SegmentId> {
    graph
        .nearest_segment(point, reach)
        .map(|(segment, _)| segment)
}

/// The direction in which a road would carry on out of a node that is the
/// end of exactly one road.
pub(super) fn dead_end_heading(graph: &Graph, node: NodeId) -> Option<Vec2> {
    match graph.segments_at(node)[..] {
        [only] => Some(-graph.segment(only).direction_from(node)),
        _ => None,
    }
}

/// A node where one-way roads split or join, or could: one one-way road
/// in and the rest one-way out of it, each carrying on from it, or the other
/// way round.
pub(super) struct Fork {
    /// The roads other than the one that they split from or join.
    branches: Vec<SegmentId>,
    /// The direction of the traffic at the node on the road they split from
    /// or join.
    pub(super) heading: Vec2,
}

/// The fork at `node` that a new one-way road `leaving` it, or else arriving
/// at it, would be a branch of.
fn fork(graph: &Graph, node: NodeId, leaving: bool) -> Option<Fork> {
    let roads = graph.segments_at(node);
    let one_way = |segment: SegmentId| graph.segment(segment).is_one_way();
    // Whether traffic on the road leaves the node.
    let outward = |segment: SegmentId| graph.segment(segment).from == node;
    let flow = |segment: SegmentId| {
        let out = graph.segment(segment).direction_from(node);
        if outward(segment) { out } else { -out }
    };
    let mut trunks = roads
        .iter()
        .copied()
        .filter(|&segment| one_way(segment) && outward(segment) != leaving);
    let (trunk, None) = (trunks.next()?, trunks.next()) else {
        return None;
    };
    let heading = flow(trunk);
    let branches: Vec<SegmentId> = roads.into_iter().filter(|&road| road != trunk).collect();
    let fits = branches
        .iter()
        .all(|&road| one_way(road) && outward(road) == leaving && runs_on(heading, flow(road)));
    fits.then_some(Fork { branches, heading })
}

/// The fork at `anchor` that a new road with `lanes` would be a branch of,
/// leaving it if `leaving`, else arriving there: only a one-way road can be.
/// With `direction`, only if the new road goes on from the trunk that way.
pub(super) fn one_way_fork(
    graph: &Graph,
    anchor: Anchor,
    leaving: bool,
    lanes: Lanes,
    direction: Option<Vec2>,
) -> Option<Fork> {
    let Anchor::Node(node) = anchor else {
        return None;
    };
    let fork = fork(graph, node, leaving).filter(|_| lanes.backward == 0)?;
    direction
        .is_none_or(|direction| runs_on(fork.heading, direction))
        .then_some(fork)
}

/// The roads that a new road with `lanes` would be in a fork with at
/// `anchor`, leaving it in `direction` if `leaving`, else arriving there in
/// `direction`. So it is too with the other of a pair of one-way roads,
/// where a two-way road ends and splits into the pair (see `pair_branch`).
pub(super) fn fork_branches(
    graph: &Graph,
    anchor: Anchor,
    direction: Vec2,
    leaving: bool,
    lanes: Lanes,
) -> Vec<SegmentId> {
    match one_way_fork(graph, anchor, leaving, lanes, Some(direction)) {
        Some(fork) => fork.branches,
        None => (pair_branch(graph, anchor, direction, leaving, lanes).into_iter()).collect(),
    }
}

/// Where `node` holds just a two-way road and a one-way road, as where a
/// street ends and goes on as a pair of one-way roads: the two-way road and
/// the one-way road.
fn pair_start(graph: &Graph, node: NodeId) -> Option<(SegmentId, SegmentId)> {
    match graph.segments_at(node)[..] {
        [a, b] if two_way(graph, a) && !two_way(graph, b) => Some((a, b)),
        [a, b] if two_way(graph, b) && !two_way(graph, a) => Some((b, a)),
        _ => None,
    }
}

/// Where a two-way road ends at `anchor` and one of a pair of one-way roads
/// already goes on from it, as where a street splits into two
/// carriageways: that road, if a new one-way road leaving the node in
/// `direction` if `leaving`, else arriving there in `direction`, would be
/// the other of the pair. The two start out side by side, as the branches
/// of a fork do.
fn pair_branch(
    graph: &Graph,
    anchor: Anchor,
    direction: Vec2,
    leaving: bool,
    lanes: Lanes,
) -> Option<SegmentId> {
    let Anchor::Node(node) = anchor else {
        return None;
    };
    let (street, other) = pair_start(graph, node)?;
    // The pair runs opposite ways, and the new road carries on from the
    // street.
    let away = if leaving { direction } else { -direction };
    let opposite = (graph.segment(other).from == node) != leaving;
    (lanes.backward == 0 && opposite && runs_on(-graph.segment(street).direction_from(node), away))
        .then_some(other)
}

/// Whether a one-way road whose traffic runs `travel` at `anchor`, on a
/// road there, could only cross that road: the road is one-way too and its
/// traffic comes at the new road nearly head-on, within
/// `junction::CROSSOVER` degrees, so that a turn from the one onto the
/// other would be a turn back. So it is where the carriageways of a
/// diverging diamond cross over. At a node, the road must run on through
/// it.
pub(super) fn only_crosses(graph: &Graph, anchor: Anchor, travel: Vec2, lanes: Lanes) -> bool {
    lanes.backward == 0
        && one_way_traffic_at(graph, anchor)
            .is_some_and(|traffic| junction::head_on(traffic, travel))
}

/// The direction the traffic runs in at `anchor`, on a one-way road there
/// or on one that runs on through a node there.
pub(super) fn one_way_traffic_at(graph: &Graph, anchor: Anchor) -> Option<Vec2> {
    let at_node = |road: SegmentId, node: NodeId| {
        let road = graph.segment(road);
        road.one_way_traffic(f32::from(road.to == node))
    };
    match anchor {
        Anchor::Free(_) => None,
        Anchor::Road { segment, along } => {
            let road = graph.segment(segment);
            road.one_way_traffic(road.centre.param_at(along))
        }
        Anchor::Node(node) => {
            let [a, b] = graph.bend(node)?;
            let (a, b) = (at_node(a, node)?, at_node(b, node)?);
            (a.dot(b) > 0.0).then_some(a)
        }
    }
}

/// The direction in which a road is drawn at `anchor` to run with the
/// traffic of the one-way road it splits from or joins there: out of the
/// anchor if `out`, else into it. Only where the road is `drawn` within
/// `SLIP_ANGLE` of that, as a slip road off the side of a road is: drawn
/// further round to either side, as an exit to the left, it leaves or
/// arrives as drawn, so that it does not loop round to run with the
/// traffic.
pub(super) fn fork_heading(
    graph: &Graph,
    anchor: Anchor,
    drawn: Vec2,
    out: bool,
    options: Options,
) -> Option<Vec2> {
    // A road drawn from its end joins where one drawn from its start leaves.
    let leaving = out != options.runs_back();
    let fork = one_way_fork(graph, anchor, leaving, options.lanes, None)?;
    let heading = fork.heading * options.sign();
    let along = drawn
        .try_normalize()
        .is_none_or(|drawn| heading.dot(drawn) >= libm::cosf(SLIP_ANGLE.to_radians()));
    along.then_some(heading)
}

/// The direction in which a road is drawn at `anchor` to run with the
/// traffic that it leaves or joins there as a slip road (see `slip_way`),
/// where it is drawn towards `drawn` and its other end is at `other`.
pub(super) fn slip_heading(
    graph: &Graph,
    anchor: Anchor,
    drawn: Vec2,
    other: Vec2,
    options: Options,
    out: bool,
) -> Option<Vec2> {
    let travel = drawn * options.sign();
    let slip = slip_way(
        graph,
        anchor,
        travel,
        other,
        options.lanes,
        out != options.runs_back(),
    )?;
    Some(slip.heading(graph) * options.sign())
}

/// Unit directions in which existing roads lead away from an anchor.
pub(super) fn arms(graph: &Graph, anchor: Anchor) -> Vec<Vec2> {
    arms_but(graph, anchor, &[])
}

/// The same, leaving out the roads in `skip`.
pub(super) fn arms_but(graph: &Graph, anchor: Anchor, skip: &[SegmentId]) -> Vec<Vec2> {
    match anchor {
        Anchor::Free(_) => Vec::new(),
        Anchor::Node(node) => graph
            .segments_at(node)
            .into_iter()
            .filter(|segment| !skip.contains(segment))
            .map(|segment| graph.segment(segment).direction_from(node))
            .collect(),
        Anchor::Road { segment, .. } if skip.contains(&segment) => Vec::new(),
        Anchor::Road { segment, along } => {
            let direction = graph.segment(segment).centre.direction_at(along);
            vec![direction, -direction]
        }
    }
}

/// The smallest angle between `direction` and any of `arms`, degrees.
pub(super) fn narrowest(arms: &[Vec2], direction: Vec2) -> Option<f32> {
    arms.iter()
        .map(|arm| libm::acosf(arm.dot(direction).clamp(-1.0, 1.0)).to_degrees())
        .min_by(f32::total_cmp)
}

/// The direction nearest `aim` that makes a round angle with one of `arms`,
/// if `aim` is close to one and a road could be built that way.
pub(super) fn round_direction(arms: &[Vec2], aim: Vec2) -> Option<Vec2> {
    let aim = aim.try_normalize()?;
    arms.iter()
        .filter_map(|&arm| {
            let angle = arm.angle_to(aim).to_degrees();
            let round = (angle / ANGLE_STEP).round() * ANGLE_STEP;
            let direction = unit_vector(round.to_radians()).rotate(arm);
            let buildable = narrowest(arms, direction).is_none_or(|angle| angle >= MIN_ANGLE);
            ((angle - round).abs() < ANGLE_PULL && buildable)
                .then_some(((angle - round).abs(), direction))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, direction)| direction)
}

/// A faint line that carries on from a junction or a road end: straight on
/// along a road there, or at a right angle to it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Guide {
    from: Vec2,
    direction: Vec2,
}

impl Guide {
    /// The place on the line nearest `point`, if that is ahead of its start.
    fn nearest(&self, point: Vec2) -> Option<Vec2> {
        let along = (point - self.from).dot(self.direction);
        (along > 0.0).then(|| self.from + self.direction * along)
    }

    /// Whether `point` is on the line, away from its start.
    fn passes(&self, point: Vec2) -> bool {
        self.nearest(point)
            .is_some_and(|on| on.distance(point) < 0.05 && on.distance(self.from) > 1.0)
    }

    /// Where the line ahead of `from` in `direction` crosses this one, if
    /// it does at a good angle.
    fn meets(&self, from: Vec2, direction: Vec2) -> Option<Vec2> {
        let sine = direction.perp_dot(self.direction);
        if sine.abs() < GUIDES_PARALLEL {
            return None;
        }
        let apart = self.from - from;
        let ahead = apart.perp_dot(self.direction) / sine;
        let on_guide = apart.perp_dot(direction) / sine;
        (ahead > 0.0 && on_guide > 0.0).then(|| from + direction * ahead)
    }
}

/// The guide lines from every junction and road end near the pointer, but
/// not from where the road being drawn starts, nor from where a road only
/// bends: a curved road drawn with many clicks has a node at each, and
/// their lines would pull the pointer off where the player aims. A straight
/// road keeps its lines from every node, to line streets up with.
pub(super) fn guides(graph: &Graph, start: Option<Vec2>, pointer: Vec2) -> Vec<Guide> {
    let mut found = Vec::new();
    for node in graph.live_nodes() {
        let from = graph.node(node).pos;
        if from.distance(pointer) > GUIDE_RANGE || start.is_some_and(|at| from.distance(at) < 1.0) {
            continue;
        }
        // Cheap checks first: this is asked as the pointer moves.
        let roads = graph.segments_at(node);
        let straight = |road: SegmentId| graph.segment(road).curve.is_straight();
        if let [a, b] = roads[..]
            && !(straight(a) && straight(b))
            && graph.carries_on(node, a) == Some(b)
        {
            continue;
        }
        for segment in roads {
            let arm = graph.segment(segment).direction_from(node);
            for direction in [-arm, arm.perp(), -arm.perp()] {
                found.push(Guide { from, direction });
            }
        }
    }
    found
}

/// Moves `point` onto the guide line within `reach` of it, or onto the
/// place where two of them cross if that is close too.
pub(super) fn snap_to_guides(guides: &[Guide], point: Vec2, reach: f32) -> Vec2 {
    let near: Vec<(Guide, Vec2)> = guides
        .iter()
        .filter_map(|guide| Some((*guide, guide.nearest(point)?)))
        .filter(|(_, on)| on.distance(point) <= reach)
        .collect();
    let crossing = near
        .iter()
        .flat_map(|(a, _)| {
            near.iter()
                .filter_map(|(b, _)| b.meets(a.from, a.direction))
        })
        .filter(|crossing| crossing.distance(point) <= reach)
        .min_by(|a, b| a.distance(point).total_cmp(&b.distance(point)));
    let nearest = || {
        near.iter()
            .map(|&(_, on)| on)
            .min_by(|a, b| a.distance(point).total_cmp(&b.distance(point)))
    };
    crossing.or_else(nearest).unwrap_or(point)
}

/// The place on the line ahead of `from` in `direction` nearest `to`, or
/// where a guide line crosses it, if that is within `reach` of there.
pub(super) fn onto_ray(
    guides: &[Guide],
    from: Vec2,
    direction: Vec2,
    to: Vec2,
    reach: f32,
) -> Vec2 {
    let on = from + direction * (to - from).dot(direction);
    guides
        .iter()
        .filter_map(|guide| guide.meets(from, direction))
        .filter(|crossing| crossing.distance(on) <= reach)
        .min_by(|a, b| a.distance(on).total_cmp(&b.distance(on)))
        .unwrap_or(on)
}

/// The guide lines that pass through `point`, each from the junction it
/// carries on from to `point`, to show the player.
pub(super) fn guides_through(guides: &[Guide], point: Vec2) -> Vec<(Vec2, Vec2)> {
    guides
        .iter()
        .filter(|guide| guide.passes(point))
        .map(|guide| (guide.from, point))
        .collect()
}
