//! Sidewalks run along dry town streets, on the outside of each kerb.
//! These are drawing paths only. Walking and construction are unchanged.
use crate::{Sim, elevation, surfaces::edge_gaps, tapers};
use glam::Vec2;
use sim::graph::{Graph, Lanes, NodeId, SegmentId};
use sim::{catalogue, junction, roundabout};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

pub(super) fn town_street(lanes: Lanes, speed: f32) -> bool {
    let lanes = lanes.kind();
    match catalogue::kmh(speed) {
        30 => true,
        // A single lane at 50 is a slip road, even with an extra merging
        // lane. Interchanges can also have narrow two-way connectors.
        50 => lanes.forward >= 2 && (lanes.backward == 0 || lanes.backward >= 2),
        _ => false,
    }
}

pub(super) fn has_sidewalk(graph: &Graph, id: SegmentId) -> bool {
    let road = graph.segment(id);
    town_street(road.lanes(), road.speed_limit)
        && elevation::top_level(graph, id) == 0.
        && !roundabout::is_ring(graph, id)
        && ![road.from, road.to]
            .into_iter()
            .any(|node| graph.carries_on(node, id).is_none() && junction::is_fork(graph, node))
}

// Only forks have extra sweeps. At ordinary junctions use the same cuts
// as the asphalt, including a new lane easing out beside the road.
fn cuts(graph: &Graph, id: SegmentId, node: NodeId, setback: f32) -> [f32; 2] {
    if junction::is_fork(graph, node) {
        edge_gaps(graph, id, node, setback)
    } else {
        tapers::beside(graph, id, node).map(|reach| reach.max(setback))
    }
}

#[wasm_bindgen]
impl Sim {
    pub fn road_tool_sidewalk(&self, speed: f32) -> bool {
        town_street(self.road_lanes, speed)
    }

    /// Each line is a point count and x,y pairs. Lay the slabs on the right.
    pub fn sidewalks(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lines = Vec::new();
        let mut tips = HashMap::new();
        let mut emit = |points: &[Vec2]| {
            lines.push(points.len() as f32);
            lines.extend(points.iter().flat_map(|p| p.to_array()));
        };
        for id in graph.live_segments() {
            let road = graph.segment(id);
            if !has_sidewalk(graph, id) {
                continue;
            }
            let length = road.centre.length();
            let (start, end) = graph.setbacks(id);
            let [r0, l0] = cuts(graph, id, road.from, start);
            let [l1, r1] = cuts(graph, id, road.to, end);
            let (right, left) = road.lanes().kerbs();
            let bridges = graph.terrain().over_water(&road.centre);
            tapers::easing_kerbs(graph, id, |node, right, points| {
                tips.insert((id, node, right), points);
            });
            for (offset, from, back) in [(right, r0, r1), (-left, l0, l1)] {
                let to = length - back;
                let mut dry = from;
                let mut stretch = |a: f32, b: f32| {
                    if b - a < 0.05 {
                        return;
                    }
                    let mut points = road.line_between(offset, a, b);
                    if a == from {
                        tips.entry((id, road.from, offset > 0.))
                            .or_insert_with(|| vec![points[0]]);
                    }
                    if b == to {
                        tips.entry((id, road.to, offset < 0.))
                            .or_insert_with(|| vec![*points.last().unwrap()]);
                    }
                    if offset < 0. {
                        points.reverse();
                    }
                    emit(&points);
                };
                for &(a, b) in &bridges {
                    stretch(dry, to.min(a - crate::BRIDGE_ABUTMENT));
                    dry = dry.max(b + crate::BRIDGE_ABUTMENT);
                }
                stretch(dry, to);
            }
        }
        // Join only neighbours in angular order. A missing sidewalk still
        // occupies its place, so no slab ever spans a side road.
        for node in graph.live_nodes() {
            let mut arms = graph.segments_at(node);
            if arms.len() < 2 {
                continue;
            }
            let patches = crate::junction_patches(graph, node);
            let angle = |id: &SegmentId| graph.segment(*id).direction_from(node).to_angle();
            arms.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            for (&a, &b) in arms.iter().zip(arms.iter().cycle().skip(1)) {
                let (Some(end), Some(start)) =
                    (tips.get(&(a, node, true)), tips.get(&(b, node, false)))
                else {
                    continue;
                };
                let mut join: Vec<_> = start.iter().rev().copied().collect();
                // Follow the outside of a wide or skew junction. A chord
                // between the tips can cut across a lane around the bend.
                if let [(hull, _, _)] = patches.as_slice() {
                    let corner = |p: Vec2| hull.iter().position(|v| v.distance(p) < 0.1);
                    if let (Some(i), Some(j)) = (corner(start[0]), corner(end[0])) {
                        let count = (i + hull.len() - j) % hull.len();
                        for k in 1..count {
                            join.push(hull[(i + hull.len() - k) % hull.len()]);
                        }
                    }
                }
                join.extend_from_slice(end);
                tidy_join(&mut join);
                if join.len() > 1 {
                    emit(&join);
                }
            }
        }
        lines
    }
}

// Offset lines can double back or leave a short inward kink when the
// tangent changes between two curves. Keep the outside of the bend.
fn tidy_join(join: &mut Vec<Vec2>) {
    join.dedup_by(|a, b| a.distance(*b) < 0.05);
    let mut i = 1;
    while i + 1 < join.len() {
        let a = join[i] - join[i - 1];
        let b = join[i + 1] - join[i];
        let kink = i > 1
            && (join[i - 1] - join[i - 2]).perp_dot(a) < 0.
            && a.perp_dot(b) > 0.
            && a.dot(b) < 0.5 * a.length() * b.length();
        if (a.dot(b) < 0. || kink) && a.length().min(b.length()) < 2. {
            join.remove(i);
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_the_short_inward_kink_at_a_change_of_tangent() {
        let mut line = vec![
            Vec2::new(0., 0.),
            Vec2::new(-0.7, 1.8),
            Vec2::new(-0.1, 3.1),
            Vec2::new(-1.3, 4.5),
            Vec2::new(-2.7, 5.9),
        ];
        tidy_join(&mut line);
        assert_eq!(line.len(), 4);
        assert!(line.windows(2).all(|pair| pair[0].x > pair[1].x));
    }
}
