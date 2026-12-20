//! A motorway interchange is a set of ordinary roads. Only matching ends
//! join. In particular, a bridge needs no special rule after it is built.

use crate::curve::{Bezier, Path, unit_vector};
use crate::graph::{Edit, Graph, Lanes, NodeId, SegmentId};
use crate::terrain::{Ground, places_along};
use glam::Vec2;

mod shapes;
#[cfg(test)]
mod tests;

/// Distance from the crossing to the end of a new carriageway, m.
const END: f32 = 240.;
/// Half the distance between the carriageways on open ground, m.
pub const OFFSET: f32 = 9.;
/// Allow for rounding when a loop ends on a rotated carriageway, m.
const SAME_END: f32 = 0.005;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Diamond,
    Cloverleaf,
    PartialCloverleaf,
    Trumpet,
    DivergingDiamond,
}

impl Shape {
    /// New shapes go at the end: the phone apps keep the index of each.
    pub const ALL: [Self; 5] = [
        Self::Diamond,
        Self::Cloverleaf,
        Self::PartialCloverleaf,
        Self::Trumpet,
        Self::DivergingDiamond,
    ];
}

#[derive(Clone, Copy)]
pub struct Piece {
    pub curve: Bezier,
    pub levels: [i8; 2],
    pub lanes: Lanes,
    pub speed: f32,
    through: bool,
}

#[derive(Default)]
pub struct Plan {
    pub roads: Vec<Piece>,
    /// First blocked sample on each road, in drawing order.
    pub conflicts: Vec<(usize, Vec2, &'static str)>,
    pub problem: Option<&'static str>,
    // The ends of a carriageway already on the map take the place of
    // the two free ends in the drawing.
    joins: Vec<(SegmentId, [Vec2; 2])>,
}

impl Plan {
    pub fn snapped(&self) -> bool {
        !self.joins.is_empty()
    }

    fn join(
        &mut self,
        graph: &Graph,
        id: SegmentId,
        middle: Vec2,
        dir: Vec2,
        blocked: &mut Vec<Vec2>,
    ) {
        let curve = graph.segment(id).curve;
        let ends = [middle - dir * END, middle + dir * END];
        if curve
            .0
            .iter()
            .any(|&p| (p - middle).perp_dot(dir).abs() > 0.01)
        {
            self.problem = Some("Choose a straight stretch of highway");
            blocked.extend(ends);
        } else {
            let lengths = [
                (middle - curve.start()).dot(dir),
                (curve.end() - middle).dot(dir),
            ];
            for (end, length) in ends.into_iter().zip(lengths) {
                if length < END {
                    self.problem = Some("Leave 240 m of straight highway on each side");
                    blocked.push(end);
                }
            }
        }
        self.joins.push((id, ends));
    }

    /// Build a plan on the graph it was made for, as one change.
    pub fn build(&self, graph: &mut Graph) -> Edit {
        if self.problem.is_some() {
            return Edit::default();
        }
        let mut edit = Edit::default();
        let mut nodes: Vec<(Vec2, i8, NodeId)> = Vec::new();
        for &(id, [a, b]) in &self.joins {
            let road = graph.segment(id);
            nodes.extend([(a, 0, road.from), (b, 0, road.to)]);
            graph.remove_segment(id);
            edit.removed_segments.push(id);
        }
        for piece in &self.roads {
            let mut end = |at: Vec2, level: i8| -> NodeId {
                if let Some(&(_, _, node)) = nodes
                    .iter()
                    .find(|&&(p, h, _)| p.distance(at) < SAME_END && h == level)
                {
                    return node;
                }
                let node = graph.add_node_at_level(at.x, at.y, level);
                nodes.push((at, level, node));
                edit.added_nodes.push(node);
                node
            };
            let curve = piece.curve;
            let from = end(curve.start(), piece.levels[0]);
            let to = end(curve.end(), piece.levels[1]);
            let (a, b) = (graph.node(from).pos, graph.node(to).pos);
            // Only the straight outer stretches can run on to old nodes.
            let curve =
                if a.distance(curve.start()) > SAME_END || b.distance(curve.end()) > SAME_END {
                    Bezier::straight(a, b)
                } else {
                    curve.pinned(a, b)
                };
            edit.added_segments.push(graph.add_segment_with(
                from,
                to,
                curve,
                piece.speed,
                piece.lanes,
            ));
        }
        edit
    }

    fn check_ground(&mut self, graph: &Graph, centre: Vec2) {
        let nearby: Vec<_> = graph
            .live_segments()
            .filter(|&id| !self.joins.iter().any(|&(old, _)| old == id))
            .map(|id| graph.segment(id))
            .filter(|road| road.centre.may_reach(centre, END + 30.))
            .collect();
        let terrain = graph.terrain();
        for (index, piece) in self.roads.iter().enumerate() {
            let line = Path::along(&piece.curve, 0.);
            // Check along each road so that the open ground between loops
            // can still hold other roads.
            for along in places_along(&line) {
                let point = line.point_at(along);
                let near_road = || {
                    nearby.iter().any(|road| {
                        let room = piece.lanes.half_width() + road.lanes().half_width() + 2.;
                        road.centre.nearest_within(point, room).is_some()
                    })
                };
                let reason = if !terrain.tiles.contains(point) {
                    "Unlock the marked tile or move inside the boundary"
                } else {
                    match terrain.ground_at(point) {
                        Ground::Water => "Move marked sections out of water",
                        Ground::Rock => "Move marked sections off rock",
                        Ground::Land if near_road() => "Leave 2 m between road edges",
                        Ground::Land => continue,
                    }
                };
                self.conflicts.push((index, point, reason));
                self.problem.get_or_insert(reason);
                break;
            }
        }
    }
}

/// On open ground the drag sets the heading. On a motorway follow the
/// carriageway under the pointer and look to its left for the way back.
pub fn plan(graph: &Graph, point: Vec2, reach: f32, shape: Shape, angle: f32) -> Plan {
    let mut plan = Plan::default();
    let mut blocked = Vec::new();
    let (mut centre, mut east, mut gap) = (point, unit_vector(angle), OFFSET);
    if let Some((id, along)) = graph
        .nearest_segment(point, reach.max(OFFSET + 0.01))
        .filter(|&(id, _)| ground_highway(graph, id))
    {
        let line = &graph.segment(id).centre;
        east = line.direction_at(along);
        let at = line.point_at(along);
        let other = way_back(graph, at, east);
        if let Some((_, distance)) = other {
            gap = distance / 2.;
        }
        centre = at - east.perp() * gap;
        plan.join(graph, id, at, east, &mut blocked);
        if let Some((back, _)) = other {
            plan.join(graph, back, centre - east.perp() * gap, -east, &mut blocked);
        }
    }
    plan.roads = shapes::roads(shape, gap);
    for piece in &mut plan.roads {
        // Keep the speed and width of each side. With only one side
        // on the map, use it for the way back too.
        if piece.through && !plan.joins.is_empty() {
            let westbound = piece.curve.start().x > piece.curve.end().x;
            let index = usize::from(westbound && plan.joins.len() == 2);
            let road = graph.segment(plan.joins[index].0);
            piece.lanes = road.lanes();
            piece.speed = road.speed_limit;
        }
        piece.curve.0 = piece
            .curve
            .0
            .map(|p| centre + east.perp() * p.y + east * p.x);
    }
    if let Some(reason) = plan.problem {
        for end in blocked {
            if let Some(index) = plan.roads.iter().position(|piece| {
                piece.through
                    && [piece.curve.start(), piece.curve.end()]
                        .iter()
                        .any(|p| p.distance(end) < SAME_END)
            }) {
                plan.conflicts.push((index, end, reason));
            }
        }
    } else {
        plan.check_ground(graph, centre);
    }
    plan
}

pub(crate) fn carriageway(road: &crate::graph::Segment) -> bool {
    road.area().outside_town()
        && matches!(
            road.lanes(),
            Lanes {
                forward: 2 | 3,
                backward: 0,
                added: 0,
                ..
            }
        )
}

fn ground_highway(graph: &Graph, id: SegmentId) -> bool {
    let road = graph.segment(id);
    carriageway(road)
        && [road.from, road.to]
            .iter()
            .all(|&n| graph.node(n).level == 0)
}

/// The nearest opposing carriageway on the left, 10 to 32 m away.
fn way_back(graph: &Graph, at: Vec2, east: Vec2) -> Option<(SegmentId, f32)> {
    graph
        .live_segments()
        .filter(|&id| ground_highway(graph, id))
        .filter_map(|id| {
            let line = &graph.segment(id).centre;
            let (along, distance) = line.nearest_within(at, 32.)?;
            let left = (at - line.point_at(along)).dot(east.perp());
            (left >= 10. && line.direction_at(along).dot(east) < -0.999).then_some((id, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
}
