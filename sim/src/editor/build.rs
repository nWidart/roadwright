//! Apply a plan to the graph and record the pieces needed to undo it.

use super::{Anchor, Plan};
use crate::graph::{Edit, Graph, Lanes, NodeId, Segment, SegmentId};

/// What `build` made.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// The nodes at the start and the end of the new road.
    pub start: NodeId,
    pub end: NodeId,
    /// The pieces of the new road are the roads that the edit adds from
    /// this one on.
    pub pieces: usize,
}

/// Try a piece on the preview graph. Only the new road makes joins.
/// The pieces cut from existing roads can end at old junctions farther away.
pub(crate) fn try_piece(
    graph: &mut Graph,
    plan: &mut Plan,
    speed: f32,
    lanes: Lanes,
) -> Option<(Edit, Built)> {
    if plan.problem.is_some() {
        return None;
    }
    let (edit, built) = build_with(graph, plan, speed, lanes);
    plan.problem = edit.added_segments[built.pieces..]
        .iter()
        .find_map(|&id| super::motorway::road_problem(graph, id));
    if plan.problem.is_some() {
        graph.revert(&edit);
        return None;
    }
    Some((edit, built))
}

/// Builds a planned road as a two-way street with one lane each way. See
/// `build_with`.
pub fn build(graph: &mut Graph, plan: &Plan, speed_limit: f32) -> (Edit, Built) {
    build_with(graph, plan, speed_limit, Lanes::two_way(1))
}

/// Builds a planned road with `lanes`: a node at each new junction, every
/// crossed road cut in two there, and the new road in pieces between them.
/// A stretch of an arc between two of them that turns more than
/// `PIECE_TURN` is built as equal pieces, with a plain node between each
/// two. Panics if the plan has a problem.
pub fn build_with(graph: &mut Graph, plan: &Plan, speed_limit: f32, lanes: Lanes) -> (Edit, Built) {
    assert_eq!(plan.problem, None, "a plan with a problem cannot be built");
    let mut edit = Edit::default();

    // Every place the new road has a node, by parameter of its curve, and
    // the level there.
    let mut stops = vec![(0.0, plan.start, plan.levels[0])];
    stops.extend(plan.crossings.iter().map(|crossing| {
        let t = plan.line.param_at(crossing.along);
        (t, crossing.on, crossing.level)
    }));
    stops.push((1.0, plan.end, plan.levels[1]));
    // A plain node where the road starts to climb, and where it stops.
    let ramp_ends = plan.ramp_ends();
    stops.extend(ramp_ends.map(|(t, level)| (t, Anchor::Free(plan.curve.point(t)), level)));
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut cuts: Vec<(SegmentId, f32, NodeId)> = Vec::new();
    let nodes: Vec<NodeId> = stops
        .iter()
        .map(|&(_, anchor, level)| {
            let point = anchor.point(graph);
            match anchor {
                Anchor::Node(node) => return node,
                Anchor::Free(_) => {}
                Anchor::Road { segment, along } => {
                    let at = graph.segment(segment).centre.param_at(along);
                    cuts.push((segment, at, NodeId(graph.node_count() as u32)));
                }
            }
            let node = graph.add_node_at_level(point.x, point.y, level);
            edit.added_nodes.push(node);
            node
        })
        .collect();

    // Each slip road's lane runs from the slip road along the road it
    // leaves or joins, through any junction where the road carries straight
    // on, to a new node where the lane starts or ends. With no lane, the
    // road is only cut where the slip road meets it.
    let mut widened: Vec<(SegmentId, [NodeId; 2], bool)> = Vec::new();
    for slip in &plan.slips {
        let slipped = if slip.leaving {
            nodes[0]
        } else {
            nodes[nodes.len() - 1]
        };
        let level = graph.node(slipped).level;
        for (at, piece) in slip.lane(graph).into_iter().enumerate() {
            let road = graph.segment(piece.segment);
            let (curve, length, ends) = (road.curve, road.centre.length(), [road.from, road.to]);
            let node_at = |along: f32| match along {
                along if along <= 0.0 => Some(ends[0]),
                along if along >= length => Some(ends[1]),
                _ => None,
            };
            let start = match at {
                0 => slipped,
                _ => node_at(piece.from).expect("the lane runs on from a junction"),
            };
            let end = node_at(piece.to).unwrap_or_else(|| {
                let at = graph.segment(piece.segment).centre.param_at(piece.to);
                let point = curve.point(at);
                let node = graph.add_node_at_level(point.x, point.y, level);
                edit.added_nodes.push(node);
                cuts.push((piece.segment, at, node));
                node
            });
            widened.push((piece.segment, [start, end], piece.forward));
        }
    }
    // Each road that is cut becomes a chain of shorter ones, and each that
    // gains a lane all along is built again as it is, with the lane.
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut changed: Vec<SegmentId> = (cuts.iter().map(|cut| cut.0))
        .chain(widened.iter().map(|lane| lane.0))
        .collect();
    changed.sort();
    changed.dedup();
    for segment in changed {
        let road = graph.segment(segment).clone();
        graph.remove_segment(segment);
        edit.removed_segments.push(segment);
        let mut from = (0.0, road.from);
        let ends = (cuts.iter().filter(|cut| cut.0 == segment)).map(|&(_, at, node)| (at, node));
        for to in ends.chain([(1.0, road.to)]) {
            let mut lanes = road.lanes();
            let lanes_beside = widened.iter().filter(|(widened, ends, _)| {
                *widened == segment && ends.contains(&from.1) && ends.contains(&to.1)
            });
            for &(_, _, forward) in lanes_beside {
                lanes = lanes.with_lane_by_kerb(forward);
            }
            edit.added_segments
                .push(add_piece(graph, &road, from, to, lanes));
            from = to;
        }
    }

    let pieces = edit.added_segments.len();
    for (stops, nodes) in stops.windows(2).zip(nodes.windows(2)) {
        let curves = plan.curve.pieces(stops[0].0, stops[1].0);
        let last = curves.len() - 1;
        let mut from = nodes[0];
        for (piece, curve) in curves.into_iter().enumerate() {
            let to = if piece == last {
                nodes[1]
            } else {
                // Only a flat stretch is long enough to be in pieces: a
                // ramp is one piece of an arc, or less.
                let (point, level) = (curve.end(), stops[0].2);
                let node = graph.add_node_at_level(point.x, point.y, level);
                edit.added_nodes.push(node);
                node
            };
            let curve = curve.pinned(graph.node(from).pos, graph.node(to).pos);
            let road = graph.add_segment_with(from, to, curve, speed_limit, lanes);
            edit.added_segments.push(road);
            from = to;
        }
    }

    let built = Built {
        start: nodes[0],
        end: *nodes.last().expect("a road has two ends"),
        pieces,
    };
    (edit, built)
}

/// Adds the piece of `road`, a road that was taken away, between two
/// nodes, each given with the parameter of the old road's curve there.
pub(crate) fn add_piece(
    graph: &mut Graph,
    road: &Segment,
    from: (f32, NodeId),
    to: (f32, NodeId),
    lanes: Lanes,
) -> SegmentId {
    let curve =
        (road.curve.part(from.0, to.0)).pinned(graph.node(from.1).pos, graph.node(to.1).pos);
    graph.add_segment_with(from.1, to.1, curve, road.speed_limit, lanes)
}

/// Removes each of `nodes` that is left with no road, and notes it in
/// `edit`.
pub(crate) fn remove_bare_nodes(
    graph: &mut Graph,
    nodes: impl IntoIterator<Item = NodeId>,
    edit: &mut Edit,
) {
    for node in nodes {
        if graph.segments_at(node).is_empty() {
            graph.remove_node(node);
            edit.removed_nodes.push(node);
        }
    }
}

/// Removes one piece of road, and any node left with no road.
pub fn demolish(graph: &mut Graph, segment: SegmentId) -> Edit {
    let road = graph.segment(segment);
    let ends = [road.from, road.to];
    let cleanup: Vec<_> = ends
        .into_iter()
        .flat_map(|node| super::auxiliary_lane(graph, segment, node))
        .collect();
    let mut edit = remove_piece(graph, segment);
    super::trim_lanes(graph, &mut edit, &cleanup);
    edit
}

/// A clipboard cut must take exactly the pieces in the selection.
pub fn remove_piece(graph: &mut Graph, segment: SegmentId) -> Edit {
    let road = graph.segment(segment);
    let ends = [road.from, road.to];
    graph.remove_segment(segment);
    let mut edit = Edit {
        removed_segments: vec![segment],
        ..Edit::default()
    };
    remove_bare_nodes(graph, ends, &mut edit);
    edit
}
