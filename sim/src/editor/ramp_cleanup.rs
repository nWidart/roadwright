//! Follow a marked auxiliary lane from its fork. Ordinary widening has no
//! marker. When another fork shares the lane, leave it in place.
use crate::graph::{Edit, Graph, NodeId, SegmentId};

pub fn auxiliary_lane(graph: &Graph, branch: SegmentId, node: NodeId) -> Vec<SegmentId> {
    let ramp = graph.segment(branch);
    if !ramp.backward.is_empty() || !graph.is_junction(node) {
        return vec![];
    }
    let roads: Vec<_> = graph
        .segments_at(node)
        .into_iter()
        .filter(|&s| s != branch)
        .collect();
    let &[a, b] = roads.as_slice() else {
        return vec![];
    };
    if graph.carries_on(node, a) != Some(b) || !crate::junction::is_fork(graph, node) {
        return vec![];
    }
    let exit = ramp.from == node;
    let mut id = if (graph.segment(a).to == node) == exit {
        a
    } else {
        b
    };
    let mut lane = vec![];
    loop {
        let road = graph.segment(id);
        if road.lanes().added == 0 {
            break;
        }
        if road.lanes().bus[0] || lane.contains(&id) {
            return vec![];
        }
        let far = if exit { road.from } else { road.to };
        if graph.is_junction(far) {
            return vec![];
        }
        lane.push(id);
        let Some(next) = graph.carries_on(far, id) else {
            break;
        };
        if (graph.segment(next).to == far) != exit {
            break;
        }
        id = next;
    }
    lane
}

pub(crate) fn trim_lanes(graph: &mut Graph, edit: &mut Edit, lanes: &[SegmentId]) {
    for &id in lanes {
        if !graph.segment_is_live(id) {
            continue;
        }
        let road = graph.segment(id);
        let (from, to, curve, speed) = (road.from, road.to, road.curve, road.speed_limit);
        let narrower = road.lanes().without_auxiliary();
        graph.remove_segment(id);
        edit.removed_segments.push(id);
        edit.added_segments
            .push(graph.add_segment_with(from, to, curve, speed, narrower));
    }
}
