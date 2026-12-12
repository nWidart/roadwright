//! Check just the joins a road makes. Older towns can have other
//! junctions on a motorway, and editing elsewhere must leave them alone.

use super::{Anchor, Plan, Problem};
use crate::catalogue::{self, Area};
use crate::graph::{Graph, Lanes, NodeId, SegmentId, runs_on};
use crate::junction;

pub(crate) fn at(graph: &Graph, anchor: Anchor) -> bool {
    match anchor {
        Anchor::Free(_) => false,
        Anchor::Road { segment, .. } => graph.segment(segment).area() == Area::Motorway,
        Anchor::Node(node) => graph.motorway_at(node),
    }
}

/// Most plans need no copy of the roads to check a motorway join.
pub(super) fn needs_check(graph: &Graph, plan: &Plan, speed: f32, lanes: Lanes) -> bool {
    if catalogue::area(speed) == Area::Motorway {
        return lanes.backward > 0
            || !plan.start.is_free()
            || !plan.end.is_free()
            || !plan.crossings.is_empty();
    }
    at(graph, plan.start)
        || at(graph, plan.end)
        || plan.crossings.iter().any(|crossing| at(graph, crossing.on))
}

pub(crate) fn road_problem(graph: &Graph, id: SegmentId) -> Option<Problem> {
    let road = graph.segment(id);
    [road.from, road.to]
        .into_iter()
        .find_map(|node| problem(graph, node))
}

pub(crate) fn problem(graph: &Graph, node: NodeId) -> Option<Problem> {
    if !graph.motorway_at(node) {
        return None;
    }
    let roads = graph.segments_at(node);
    let one_way = roads
        .iter()
        .all(|&id| graph.segment(id).backward.is_empty());
    let joins = match roads.as_slice() {
        [_] => true,
        &[a, b] => {
            let (a, b) = (graph.segment(a), graph.segment(b));
            (a.to == node) != (b.to == node)
                && runs_on(-a.direction_from(node), b.direction_from(node))
                && !junction::ways_cross(graph, node)
        }
        _ => junction::is_fork(graph, node),
    };
    (!(one_way && joins)).then(|| Problem::Motorway {
        at: graph.node(node).pos,
    })
}
