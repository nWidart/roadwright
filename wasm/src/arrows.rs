//! Lane arrows are worked out from the current roads and connections each
//! time the map changes. A shallow exit can be "ahead" for driving purposes
//! even though its arrow needs to point off to one side.

use crate::Sim;
use glam::Vec2;
use sim::catalogue::kmh;
use sim::graph::{EdgeId, Graph, LANE_WIDTH, MOST_LANES, NodeId, SegmentId};
use sim::lanes::{self, Arrows, Turning};
use std::collections::HashSet;
use wasm_bindgen::prelude::wasm_bindgen;

// The low three bits are the ordinary junction arrows in sim::lanes.
pub const EXIT_LEFT: u8 = 8;
pub const EXIT_RIGHT: u8 = 16;
pub const MERGE_LEFT: u8 = 32;
pub const MERGE_RIGHT: u8 = 64;
const FLOATS_PER_LANE: usize = 10;

#[wasm_bindgen]
impl Sim {
    /// For each arrow: lane, x, y, unit direction x and y, arrow bits,
    /// speed in m/s, height in levels, and the road for a temporary hint
    /// or -1 for permanent paint, then grade in levels per metre.
    pub fn turn_arrows(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut signs = Vec::new();
        let mut seen = HashSet::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            if !road.backward.is_empty() || road.lanes().bus[0] {
                for way in road.ways() {
                    paint_run(graph, &[way], &mut signs);
                }
                continue;
            }
            if seen.contains(&segment) {
                continue;
            }
            let first = first_piece(graph, segment);
            let mut run = Vec::new();
            let mut next = Some(first);
            while let Some(id) = next {
                if !seen.insert(id) {
                    break;
                }
                run.push(graph.segment(id).forward[0]);
                next = neighbour(graph, id, true);
            }
            paint_run(graph, &run, &mut signs);
        }
        signs
    }

    /// The one-way highway under the pointer, identified by its first
    /// piece so that a short piece can reveal arrows on its neighbours.
    pub fn highway_at(&self, x: f32, y: f32) -> i32 {
        let graph = self.world.graph();
        let point = Vec2::new(x, y);
        let reach = f32::from(MOST_LANES) * LANE_WIDTH;
        let Some((id, at)) = graph.nearest_segment(point, reach) else {
            return -1;
        };
        let road = graph.segment(id);
        if !road.backward.is_empty() || !road.area().outside_town() {
            return -1;
        }
        let lanes = road.lanes();
        let middle = road.centre.point_at(at) + road.centre.direction_at(at).perp() * lanes.shift();
        if point.distance(middle) > lanes.width() / 2. {
            return -1;
        }
        first_piece(graph, id).0 as i32
    }

    pub fn floats_per_lane(&self) -> usize {
        FLOATS_PER_LANE
    }
}

/// Find the start even if the player built the middle first. Use the
/// oldest piece of a closed loop, wherever the pointer is on it.
fn first_piece(graph: &Graph, segment: SegmentId) -> SegmentId {
    let mut first = segment;
    let mut oldest = segment;
    while let Some(previous) = neighbour(graph, first, false) {
        if previous == segment {
            return oldest;
        }
        first = previous;
        oldest = oldest.min(first);
    }
    first
}

/// A bend or change in height need not start a new row of arrows.
fn neighbour(graph: &Graph, id: SegmentId, forward: bool) -> Option<SegmentId> {
    let road = graph.segment(id);
    let node = if forward { road.to } else { road.from };
    let [a, b] = graph.segments_at(node)[..] else {
        return None;
    };
    let other = if a == id { b } else { a };
    let next = graph.segment(other);
    (next.lanes() == road.lanes()
        && next.speed_limit == road.speed_limit
        && (next.from == node) == forward
        && graph.connections_set(node).is_none()
        && graph
            .in_edges(node)
            .iter()
            .all(|&lane| graph.arrows_set(lane).is_none()))
    .then_some(other)
}

/// The row a driver needs before a split, a lane ending or an ordinary
/// junction. Lanes run from the right kerb towards the left.
fn guidance(graph: &Graph, way: EdgeId) -> (f32, Vec<u8>) {
    let entry = graph.edge(way);
    let node = entry.to;
    let lanes = graph.lanes_beside(way);
    let exits = graph
        .out_edges(node)
        .iter()
        .copied()
        .filter(|&exit| {
            graph.edge(exit).lane == 0
                && lanes::turning(graph, way, exit) == Turning::Ahead
                && graph.leads_to(way, exit)
        })
        .take(2)
        .count();
    let split = exits > 1;
    let through = split
        .then(|| graph.carries_on(node, entry.segment))
        .flatten();
    let mut arrows = vec![0; lanes.len()];
    let mut advance = split;
    for (index, &lane) in lanes.iter().enumerate() {
        // The bus follows the taper back into ordinary traffic. It
        // still needs a merge arrow even though it has a way through.
        let bay_ends = graph.bus_only(lane)
            && !graph.is_junction(node)
            && graph.turns(lane).iter().any(|turn| {
                lanes::turning(graph, lane, turn.exit) == Turning::Ahead
                    && !graph.bus_only(turn.exit)
                    && graph.lanes_beside(turn.exit).len() < lanes.len()
            });
        if bay_ends {
            arrows[index] = MERGE_LEFT;
            advance = true;
        } else if lanes::ends(graph, lane) && exits != 0 {
            if let Some((other, _)) = lanes
                .iter()
                .enumerate()
                .filter(|&(_, &beside)| graph.arrows(beside).has(Turning::Ahead))
                .min_by_key(|(i, _)| i.abs_diff(index))
            {
                arrows[index] = if other > index {
                    MERGE_LEFT
                } else {
                    MERGE_RIGHT
                };
                advance = true;
            }
        } else if split {
            for turn in graph.turns(lane) {
                let direction = lanes::turning(graph, lane, turn.exit);
                let out = graph.edge(turn.exit).segment;
                arrows[index] |= if direction == Turning::Ahead && Some(out) != through {
                    branch(graph, node, way, through, out)
                } else {
                    Arrows::of(direction).0
                };
            }
        } else if lanes::has_choice(graph, lane) || graph.arrows_set(lane).is_some() {
            arrows[index] = graph.arrows(lane).0;
        }
    }
    (if advance { 60. } else { 7. }, arrows)
}

/// Look beyond the tangent where a curved slip road starts parallel to
/// the main road. With y down, a positive cross product points right.
fn branch(
    graph: &Graph,
    node: NodeId,
    way: EdgeId,
    through: Option<SegmentId>,
    out: SegmentId,
) -> u8 {
    let heading = |id| {
        let road = graph.segment(id);
        let length = road.centre.length();
        let reach = 40_f32.min(length);
        let at = if road.from == node {
            reach
        } else {
            length - reach
        };
        road.centre.point_at(at) - graph.node(node).pos
    };
    let ahead = through
        .map(heading)
        .unwrap_or_else(|| graph.edge(way).path.end_direction());
    if ahead.perp_dot(heading(out)) > 0. {
        EXIT_RIGHT
    } else {
        EXIT_LEFT
    }
}

fn paint_run(graph: &Graph, run: &[EdgeId], signs: &mut Vec<f32>) {
    let last = *run.last().unwrap();
    let road = graph.segment(graph.edge(last).segment);
    let (back, arrows) = guidance(graph, last);
    let length = |way| {
        let edge = graph.edge(way);
        edge.lane_end() - edge.lane_start()
    };
    let total: f32 = run.iter().copied().map(length).sum();
    let decision = total - back.min(total / 2.);
    let has_guidance = arrows.iter().any(|&a| a != 0);
    let one_way = road.backward.is_empty();
    let hint = if road.area().outside_town() {
        graph.edge(run[0]).segment.0 as f32
    } else {
        -1.
    };
    let slip = road.forward.len() == 1 && kmh(road.speed_limit) == 50;
    let rows = if slip {
        1
    } else {
        (total / 100.).round().max(1.) as usize
    };
    let spacing = total / rows as f32;
    let mut at = spacing / 2.;
    let mut start = 0.;
    for &way in run {
        let end = start + length(way);
        let fraction = |at| (at - start) / (end - start);
        if has_guidance && total > 10. && (start..end).contains(&decision) {
            for (&lane, &mask) in graph.lanes_beside(way).iter().zip(&arrows) {
                // On a very short bus lane there is only room for BUS.
                if mask != 0 && !(total < 32. && graph.bus_only(lane)) {
                    signs.extend(sign(graph, lane, fraction(decision), mask, -1.));
                }
            }
        }
        // A direction reminder must never compete with the choice ahead.
        while one_way && total >= 16. && at < end {
            if !has_guidance || at < decision - 25. {
                for &lane in graph.lanes_beside(way) {
                    if !graph.bus_only(lane) {
                        signs.extend(sign(graph, lane, fraction(at), Arrows::AHEAD.0, hint));
                    }
                }
            }
            at += spacing;
        }
        start = end;
    }
}

/// Keep a row together around bends, even though the outer lanes are longer.
fn sign(graph: &Graph, lane: EdgeId, fraction: f32, mask: u8, hint: f32) -> [f32; FLOATS_PER_LANE] {
    let edge = graph.edge(lane);
    let at = edge.lane_start() + fraction * (edge.lane_end() - edge.lane_start());
    let point = edge.path.point_at(at);
    let dir = edge.path.direction_at(at);
    [
        lane.0 as f32,
        point.x,
        point.y,
        dir.x,
        dir.y,
        f32::from(mask),
        edge.speed_limit,
        graph.lane_height(lane, at),
        hint,
        (graph.lane_height(lane, at + 1.) - graph.lane_height(lane, at - 1.)) / 2.,
    ]
}
