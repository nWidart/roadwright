//! Draw matching right turns round a four-way roundabout.

use super::{LARGEST, follow_ring};
use crate::curve::Bezier;
use crate::editor::{self, Layout, STREET_ROOM};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, NodeId, SegmentId};
use glam::Vec2;

struct Approach {
    ring: NodeId,
    road: SegmentId,
    far: NodeId,
}

/// The new turns and their lanes, tried together on a copy of the roads.
pub struct SlipRoads {
    pub graph: Graph,
    pub edit: Edit,
    pub layout: Layout,
    /// Pieces of each new slip road in the same order as the plans.
    pub ramps: Vec<Vec<SegmentId>>,
}

/// Pointing inside the ring leaves the ring itself free for ordinary
/// road edits. Read the arms in traffic order, even on a rotated crossing.
pub fn slip_roads(
    graph: &Graph,
    point: Vec2,
    speed: f32,
    add_lanes: bool,
) -> Option<Result<SlipRoads, String>> {
    graph.live_segments().find_map(|id| {
        let road = graph.segment(id);
        if !road.backward.is_empty() || !road.centre.may_reach(point, 2.0 * LARGEST) {
            return None;
        }
        let arc = road.curve.as_arc()?;
        if arc.turn >= 0.0 || point.distance(arc.centre()) > arc.radius * 0.65 {
            return None;
        }
        let mut nodes = Vec::new();
        if !follow_ring(graph, id, |node| nodes.push(node)) {
            return None;
        }
        let mut arms = Vec::new();
        for ring in nodes {
            let roads = graph.segments_at(ring);
            if graph.node(ring).level != 0 || roads.len() > 3 {
                return None;
            }
            if roads.len() == 3 {
                let road = roads
                    .into_iter()
                    .find(|&id| !graph.segment(id).backward.is_empty())?;
                let piece = graph.segment(road);
                let far = if piece.from == ring {
                    piece.to
                } else {
                    piece.from
                };
                arms.push(Approach { ring, road, far });
            }
        }
        (arms.len() == 4).then(|| {
            let curves = corners(graph, &arms, arc.centre(), arc.radius)?;
            try_slip_roads(graph, &curves, speed, add_lanes)
        })
    })
}

fn corners(
    graph: &Graph,
    arms: &[Approach],
    centre: Vec2,
    radius: f32,
) -> Result<Vec<Bezier>, &'static str> {
    // Keep any bypass the player has already built and use its joins
    // for the neighbouring turns.
    let mut existing = [false; 4];
    let mut joined = [false; 4];
    for (i, arm) in arms.iter().enumerate() {
        let next = (i + 1) % 4;
        if graph.out_edges(arm.far).iter().any(|&lane| {
            let road = graph.segment(graph.edge(lane).segment);
            road.backward.is_empty() && road.to == arms[next].far
        }) {
            existing[i] = true;
            joined[i] = true;
            joined[next] = true;
        }
    }
    if existing.iter().all(|&built| built) {
        return Err("All four slip roads are already here.");
    }
    // Use the same distance out from the ring on every free arm. Leave
    // room for the turn to clear the ring and for a lane beyond the join.
    let length = |i: usize| graph.segment(arms[i].road).centre.length();
    let wanted = (0..4)
        .find(|&i| joined[i])
        .map_or(1.5 * radius + 6.0 * LANE_WIDTH, length);
    let distance = (0..4)
        .filter(|&i| !joined[i])
        .map(|i| length(i) - STREET_ROOM)
        .fold(wanted, f32::min);
    let mut ends = Vec::new();
    for (i, arm) in arms.iter().enumerate() {
        let road = graph.segment(arm.road);
        let run = if joined[i] { length(i) } else { distance };
        if run < STREET_ROOM || graph.is_ramp(arm.road) {
            return Err("Leave more space on the roads into the roundabout.");
        }
        let forward = road.from == arm.ring;
        let along = if forward { run } else { length(i) - run };
        let t = road.centre.param_at(along);
        let out = road.curve.direction(t) * if forward { 1.0 } else { -1.0 };
        ends.push((road.curve.point(t), out));
    }
    let mut curves = Vec::new();
    for (i, &(from, a)) in ends.iter().enumerate() {
        if existing[i] {
            continue;
        }
        let (to, b) = ends[(i + 1) % 4];
        let mut curve = Bezier::between(from, -a, to, b);
        // Where the avenues meet at an angle, a circular arc can clip
        // the ring. Shorten both handles equally to bow the turn out.
        for _ in 0..8 {
            if curve.point(0.5).distance(centre) >= radius + 3.0 * LANE_WIDTH {
                break;
            }
            curve.0[1] = curve.0[1].lerp(from, 0.1);
            curve.0[2] = curve.0[2].lerp(to, 0.1);
        }
        curves.push(curve);
    }
    Ok(curves)
}

/// Check every new corner against those already built. Work on a copy
/// so a blocked corner or an unaffordable set leaves the whole town alone.
fn try_slip_roads(
    graph: &Graph,
    pieces: &[Bezier],
    speed: f32,
    add_lanes: bool,
) -> Result<SlipRoads, String> {
    let mut ramps = Vec::new();
    let mut trial = graph.clone();
    let mut edit = Edit::default();
    let mut layout = Layout::default();
    let lanes = Lanes::one_way(1);
    for &curve in pieces {
        let [start, end] =
            [curve.start(), curve.end()].map(|p| editor::roomy_anchor(&trial, p, 0.5));
        let curve = curve.pinned(start.point(&trial), end.point(&trial));
        let mut plan = editor::finish(&trial, curve, start, end, [0, 0], lanes);
        if let Some(problem) = plan.problem {
            return Err(problem.to_string());
        }
        if plan.slips.len() != 2 || !plan.crossings.is_empty() {
            return Err("Leave room for a slip road at each corner.".into());
        }
        if !add_lanes {
            for slip in &mut plan.slips {
                slip.no_lane = Some(editor::NoLane::Off);
            }
        }
        let Some((change, built)) = editor::try_piece(&mut trial, &mut plan, speed, lanes) else {
            return Err(plan.summary());
        };
        ramps.push(change.added_segments[built.pieces..].to_vec());
        edit.then(change);
        layout.plans.push(plan);
    }
    Ok(SlipRoads {
        graph: trial,
        edit,
        layout,
        ramps,
    })
}
