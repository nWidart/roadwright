//! Follow the road nearest the pointer at a fixed distance.

use super::snapping::on_ground;
use super::{FOLLOW, MIN_RADIUS, STREET_ROOM};
use crate::curve::{Bezier, Path};
use crate::graph::{Graph, NodeId, SegmentId};
use glam::Vec2;

/// A road laid out beside one that is there.
#[derive(Clone, Debug)]
pub struct Parallel {
    /// The pieces of road it follows, in order.
    pub road: Vec<SegmentId>,
    pub pieces: Vec<Bezier>,
}

/// One piece of the road that a parallel road follows, the way it goes.
#[derive(Clone, Copy)]
struct Step {
    segment: SegmentId,
    curve: Bezier,
    from: NodeId,
    to: NodeId,
}

impl Step {
    fn of(graph: &Graph, segment: SegmentId) -> Step {
        let road = graph.segment(segment);
        Step {
            segment,
            curve: road.curve,
            from: road.from,
            to: road.to,
        }
    }

    fn reversed(self) -> Step {
        Step {
            curve: self.curve.reversed(),
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

/// Lays out a road `spacing` metres from the road nearest the pointer, on
/// the side the pointer is on. It follows that road round its bends and on
/// through any junction where the road goes on nearly straight. An end at a
/// junction runs on or stops short to meet the road across there. Only
/// beside a road on the ground.
pub fn parallel(graph: &Graph, pointer: Vec2, spacing: f32) -> Option<Parallel> {
    let (segment, along) = graph.nearest_segment(pointer, 1.5 * spacing)?;
    if !on_ground(graph, segment) {
        return None;
    }
    let road = graph.segment(segment);
    let right = road.centre.direction_at(along).perp();
    let offset = spacing * (pointer - road.centre.point_at(along)).dot(right).signum();

    let mut chain = vec![Step::of(graph, segment)];
    let followed = |chain: &[Step], step: &Step| chain.iter().any(|s| s.segment == step.segment);
    loop {
        let last = chain[chain.len() - 1];
        match straight_on(graph, last.to, last.segment, last.curve.direction(1.0)) {
            Some(next) if !followed(&chain, &next) => chain.push(next),
            _ => break,
        }
    }
    loop {
        let first = chain[0];
        match straight_on(
            graph,
            first.from,
            first.segment,
            -first.curve.direction(0.0),
        ) {
            Some(next) if !followed(&chain, &next) => chain.insert(0, next.reversed()),
            _ => break,
        }
    }
    // Only as far as the new road can bend: out each way from the piece
    // pointed at, up to the first piece it would be too tight beside.
    let all: Vec<SegmentId> = chain.iter().map(|step| step.segment).collect();
    let bends = |step: &Step| {
        step.curve.tightest_radius().is_infinite()
            || step.curve.offset(offset).tightest_radius() >= MIN_RADIUS
    };
    let home = all.iter().position(|&s| s == segment).expect("followed");
    let first_kept = chain[..home]
        .iter()
        .rposition(|step| !bends(step))
        .map_or(0, |at| at + 1);
    let last_kept = chain[home + 1..]
        .iter()
        .position(|step| !bends(step))
        .map_or(chain.len(), |at| home + 1 + at);
    let chain = &chain[first_kept..last_kept];
    // A road that is not followed meets the end there.
    let at_junction = |node: NodeId| graph.segments_at(node).iter().any(|s| !all.contains(s));

    // Where the new road passes each end and each node between: square off
    // the road at an end, and on the line halfway between the two pieces at
    // a node between.
    let (first, last) = (chain[0], chain[chain.len() - 1]);
    let mut points = vec![first.curve.start() + first.curve.direction(0.0).perp() * offset];
    for pair in chain.windows(2) {
        let into = pair[0].curve.direction(1.0).perp();
        let halfway = (into + pair[1].curve.direction(0.0).perp()).normalize();
        points.push(pair[1].curve.start() + halfway * offset / halfway.dot(into));
    }
    points.push(last.curve.end() + last.curve.direction(1.0).perp() * offset);

    let mut pieces: Vec<Bezier> = chain
        .iter()
        .zip(points.windows(2))
        .map(|(step, ends)| {
            if step.curve.tightest_radius().is_infinite() {
                Bezier::straight(ends[0], ends[1])
            } else {
                step.curve.offset(offset).pinned(ends[0], ends[1])
            }
        })
        .collect();

    // An end at a junction runs on or stops short to meet the road across.
    let meet = |piece: Bezier| match meet_road_across(graph, &all, piece, spacing) {
        Some(hit) => piece.pinned(piece.start(), hit),
        None => piece,
    };
    let count = pieces.len();
    if at_junction(last.to) {
        pieces[count - 1] = meet(pieces[count - 1]);
    }
    if at_junction(first.from) {
        pieces[0] = meet(pieces[0].reversed()).reversed();
    }
    // As a one-way street it runs the way the near lane of the road beside
    // it does, or against a one-way street, so that the two make a pair.
    let beside_one_way = graph.segment(segment).backward.is_empty();
    if beside_one_way || offset < 0.0 {
        pieces = pieces.iter().rev().map(Bezier::reversed).collect();
    }
    let road = chain.iter().map(|step| step.segment).collect();
    Some(Parallel { road, pieces })
}

/// The road that carries on from `segment` through `node` within `FOLLOW`
/// of `direction`, going away from `node`.
fn straight_on(graph: &Graph, node: NodeId, segment: SegmentId, direction: Vec2) -> Option<Step> {
    let (other, _) = graph
        .segments_at(node)
        .into_iter()
        .filter(|&other| other != segment && on_ground(graph, other))
        .map(|other| {
            let leaves = graph.segment(other).direction_from(node);
            (other, direction.angle_to(leaves).abs().to_degrees())
        })
        .filter(|&(_, turn)| turn < FOLLOW)
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let step = Step::of(graph, other);
    Some(if step.from == node {
        step
    } else {
        step.reversed()
    })
}

/// Where the line through the end of `piece` meets a road that is not one
/// of `ours`, within `reach` metres of the end either way.
fn meet_road_across(graph: &Graph, ours: &[SegmentId], piece: Bezier, reach: f32) -> Option<Vec2> {
    let (end, direction) = (piece.end(), piece.direction(1.0));
    let back = reach
        .min(Path::along(&piece, 0.0).length() - STREET_ROOM)
        .max(0.0);
    let probe = Path::along(
        &Bezier::straight(end - direction * back, end + direction * reach),
        0.0,
    );
    graph
        .live_segments()
        .filter(|&segment| !ours.contains(&segment) && on_ground(graph, segment))
        .flat_map(|segment| probe.crossings(&graph.segment(segment).centre))
        .map(|(along, _)| probe.point_at(along))
        .min_by(|a, b| a.distance(end).total_cmp(&b.distance(end)))
}
