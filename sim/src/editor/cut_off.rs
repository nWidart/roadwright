//! Tell the player when a road they draw would leave cars with no turn
//! between it and a road it meets, at a shallow angle (see
//! `lanes::cut_off`).

use super::snapping::{arms, narrowest};
use super::{Anchor, Plan};
use crate::graph::{Graph, NodeId, SLIP_ANGLE, SegmentId};
use crate::lanes::cut_off;
use glam::Vec2;

/// Find the sharpest newly blocked turn in the road preview.
pub(super) fn warning(graph: &Graph, trial: &Graph, new: &[SegmentId]) -> Option<(Vec2, f32)> {
    let mut nodes: Vec<NodeId> = new
        .iter()
        .flat_map(|&road| [trial.segment(road).from, trial.segment(road).to])
        .collect();
    nodes.sort();
    nodes.dedup();
    // The turns that the road cuts off, between itself and another road, or
    // between two roads that it makes a junction of: a sharp corner is a
    // bend until another road joins it, and then it is not. Not those that
    // were cut off before.
    nodes
        .into_iter()
        .filter_map(|node| {
            let before = if graph.node_is_live(node) {
                cut_off(graph, node)
            } else {
                Vec::new()
            };
            cut_off(trial, node)
                .into_iter()
                .filter(|cut| !before.iter().any(|b| (b.from, b.to) == (cut.from, cut.to)))
                .map(|cut| (trial.node(node).pos, cut.degrees))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Whether the road of `plan` leaves or meets a road at `SLIP_ANGLE` or
/// less, at either end or where it crosses one, or joins roads that lie
/// that close together: a sharp corner is a bend, with every turn open,
/// until a road joins it.
pub(super) fn meets_shallow(graph: &Graph, plan: &Plan) -> bool {
    let shallow = |degrees: Option<f32>| degrees.is_some_and(|degrees| degrees <= SLIP_ANGLE);
    let closes = |anchor: Anchor, direction: Vec2| {
        let roads = arms(graph, anchor);
        shallow(narrowest(&roads, direction))
            || shallow(narrowest(&roads, -direction))
            || roads
                .iter()
                .enumerate()
                .any(|(at, &a)| shallow(narrowest(&roads[at + 1..], a)))
    };
    let ends = [
        (plan.start, plan.curve.direction(0.0)),
        (plan.end, -plan.curve.direction(1.0)),
    ];
    let ends = ends
        .into_iter()
        .any(|(anchor, direction)| closes(anchor, direction));
    ends || plan
        .crossings
        .iter()
        .any(|crossing| closes(crossing.on, plan.line.direction_at(crossing.along)))
}
