//! The road network.
//!
//! A *segment* is one piece of road between two nodes, shaped by a curve. Each
//! direction of travel on it is an *edge*: one lane, half a lane width to the
//! right of the middle of the road. Routes and vehicles deal in edges; the
//! road tools deal in segments.
//!
//! Where roads meet, the junction takes up room. Each lane stops short of the
//! node, at the edge of the junction, and a *turn* leads from the end of each
//! lane in to the start of each lane out. How much room a junction takes, and
//! its turns, are worked out again whenever a road is added or removed there.
//!
//! Nothing is ever deleted. A removed node or segment is marked dead and keeps
//! its number and its data. That makes undoing a removal a matter of marking
//! it live again, and lets a route that still names a dead edge find out.
//!
//! Coordinates are in metres with x to the right and y downwards, as on a
//! screen. Traffic keeps right.

use std::f32::consts::{PI, TAU};

use glam::Vec2;

use crate::curve::{Bezier, Path};
use crate::terrain::Terrain;

/// Width of one lane, m.
pub const LANE_WIDTH: f32 = 3.5;
/// Sideways acceleration that drivers are comfortable with in a bend, m/s².
/// Gives walking pace round a tight corner and 50 km/h at a 65 m radius.
pub const LATERAL_ACCEL: f32 = 3.0;
/// How far the kerb at a corner between two roads is rounded off, m.
const CORNER: f32 = 2.0;
/// The most of a lane that the junction at one end may take up.
const MOST_OF_LANE: f32 = 0.45;

/// The fastest that is comfortable round a bend of this radius, m/s.
pub fn comfortable_speed(radius: f32) -> f32 {
    (LATERAL_ACCEL * radius).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EdgeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentId(pub u32);

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub pos: Vec2,
}

/// One lane of travel in one direction.
#[derive(Clone, Debug)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    /// Length of the lane, m. On a bend the inside lane is the shorter one.
    pub length: f32,
    pub speed_limit: f32,
    pub segment: SegmentId,
    /// The middle of the lane, from node to node. Positions on the edge are
    /// distances along it.
    pub path: Path,
    /// How much of each end of the lane lies inside a junction, m.
    start_trim: f32,
    end_trim: f32,
    /// Stretches that are too sharp to drive at the speed limit, in order.
    pub bends: Vec<Bend>,
}

impl Edge {
    /// Where the lane comes out of the junction at its start, as a position
    /// on the edge. A vehicle that turns onto the edge starts here.
    pub fn lane_start(&self) -> f32 {
        self.start_trim
    }

    /// Where the lane reaches the junction at its end. A vehicle that has to
    /// wait stops before here, and one that goes on leaves the lane here.
    pub fn lane_end(&self) -> f32 {
        self.length - self.end_trim
    }
}

/// A stretch of a lane with a speed that is comfortable all along it.
#[derive(Clone, Copy, Debug)]
pub struct Bend {
    pub from: f32,
    pub to: f32,
    pub speed: f32,
}

/// The way through a junction from the end of one lane to the start of
/// another.
#[derive(Clone, Debug)]
pub struct Turn {
    pub exit: EdgeId,
    pub path: Path,
    pub length: f32,
    /// The fastest that is comfortable round the turn, m/s. Infinite for a
    /// turn that goes straight on.
    pub speed: f32,
}

/// One piece of road between two nodes.
#[derive(Clone, Debug)]
pub struct Segment {
    pub from: NodeId,
    pub to: NodeId,
    /// The middle of the road.
    pub curve: Bezier,
    /// The curve as a line of points, for measuring against.
    pub centre: Path,
    pub speed_limit: f32,
    /// The lane from `from` to `to`.
    pub forward: EdgeId,
    /// The lane back again. `None` on a one-way street.
    pub backward: Option<EdgeId>,
}

impl Segment {
    pub fn edges(&self) -> impl Iterator<Item = EdgeId> + use<> {
        [Some(self.forward), self.backward].into_iter().flatten()
    }

    /// Unit direction in which the road leaves `node`, one of its two ends.
    pub fn direction_from(&self, node: NodeId) -> Vec2 {
        if node == self.from {
            self.curve.direction(0.0)
        } else {
            -self.curve.direction(1.0)
        }
    }
}

/// A change to the network: what it took away and what it put in. Kept so the
/// change can be taken back and made again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    pub removed_segments: Vec<SegmentId>,
    pub removed_nodes: Vec<NodeId>,
    pub added_nodes: Vec<NodeId>,
    pub added_segments: Vec<SegmentId>,
}

impl Edit {
    pub fn is_empty(&self) -> bool {
        *self == Edit::default()
    }

    /// Adds a change made after this one, so that the two are undone as one.
    /// What the later change took away of what this one put in was never
    /// there before either, so it drops out of both.
    pub fn then(&mut self, later: Edit) {
        fn cancel<T: PartialEq>(added: &mut Vec<T>, removed: &mut Vec<T>, later: Vec<T>) {
            for item in later {
                match added.iter().position(|other| *other == item) {
                    Some(at) => {
                        added.remove(at);
                    }
                    None => removed.push(item),
                }
            }
        }
        cancel(
            &mut self.added_segments,
            &mut self.removed_segments,
            later.removed_segments,
        );
        cancel(
            &mut self.added_nodes,
            &mut self.removed_nodes,
            later.removed_nodes,
        );
        self.added_nodes.extend(later.added_nodes);
        self.added_segments.extend(later.added_segments);
    }
}

/// Cloned to try out a change before making it.
#[derive(Clone)]
pub struct Graph {
    nodes: Vec<Node>,
    node_live: Vec<bool>,
    edges: Vec<Edge>,
    segments: Vec<Segment>,
    segment_live: Vec<bool>,
    /// Live edges that start at each node.
    out_edges: Vec<Vec<EdgeId>>,
    /// Live edges that end at each node.
    in_edges: Vec<Vec<EdgeId>>,
    /// The turns out of each live edge at the node where it ends.
    turns: Vec<Vec<Turn>>,
    max_speed: f32,
    /// The smallest ratio, over every edge ever added, of the length of the
    /// edge to the straight distance between its nodes. At most 1. The inside
    /// lane of a tight bend is a little shorter than that distance.
    least_stretch: f32,
    /// The ground the roads are built on.
    terrain: Terrain,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            node_live: Vec::new(),
            edges: Vec::new(),
            segments: Vec::new(),
            segment_live: Vec::new(),
            out_edges: Vec::new(),
            in_edges: Vec::new(),
            turns: Vec::new(),
            max_speed: 0.0,
            least_stretch: 1.0,
            terrain: Terrain::default(),
        }
    }

    pub fn add_node(&mut self, x: f32, y: f32) -> NodeId {
        self.nodes.push(Node {
            pos: Vec2::new(x, y),
        });
        self.node_live.push(true);
        self.out_edges.push(Vec::new());
        self.in_edges.push(Vec::new());
        NodeId((self.nodes.len() - 1) as u32)
    }

    /// Adds a piece of road shaped by `curve`, which must run from the
    /// position of `from` to that of `to`. Panics if the two nodes are the
    /// same or the speed limit is not a positive finite number.
    pub fn add_segment(
        &mut self,
        from: NodeId,
        to: NodeId,
        curve: Bezier,
        speed_limit: f32,
        two_way: bool,
    ) -> SegmentId {
        assert!(
            speed_limit.is_finite() && speed_limit > 0.0,
            "speed limit must be positive and finite, got {speed_limit}"
        );
        assert!(from != to, "a road needs two distinct ends");
        debug_assert!(curve.start().distance(self.node(from).pos) < 0.01);
        debug_assert!(curve.end().distance(self.node(to).pos) < 0.01);

        let id = SegmentId(self.segments.len() as u32);
        let forward = self.push_edge(from, to, speed_limit, id, &curve);
        let backward =
            two_way.then(|| self.push_edge(to, from, speed_limit, id, &curve.reversed()));
        self.segments.push(Segment {
            from,
            to,
            curve,
            centre: Path::along(&curve, 0.0),
            speed_limit,
            forward,
            backward,
        });
        self.segment_live.push(false);
        self.set_segment(id, true);
        id
    }

    fn push_edge(
        &mut self,
        from: NodeId,
        to: NodeId,
        speed_limit: f32,
        segment: SegmentId,
        curve: &Bezier,
    ) -> EdgeId {
        let path = Path::along(curve, LANE_WIDTH / 2.0);
        let length = path.length();
        assert!(length > 0.0, "a road needs two distinct points");
        self.max_speed = self.max_speed.max(speed_limit);
        self.least_stretch = self.least_stretch.min(length / self.distance(from, to));
        let mut bends: Vec<Bend> = Vec::new();
        for (from, to, bend) in path.bends() {
            let speed = comfortable_speed(1.0 / bend);
            match bends.last_mut() {
                _ if speed >= speed_limit => {}
                Some(last) if last.to == from => {
                    last.to = to;
                    last.speed = last.speed.min(speed);
                }
                _ => bends.push(Bend { from, to, speed }),
            }
        }
        self.edges.push(Edge {
            from,
            to,
            length,
            speed_limit,
            segment,
            path,
            start_trim: 0.0,
            end_trim: 0.0,
            bends,
        });
        self.turns.push(Vec::new());
        EdgeId((self.edges.len() - 1) as u32)
    }

    /// Adds a straight one-way street.
    pub fn add_edge(&mut self, from: NodeId, to: NodeId, speed_limit: f32) -> EdgeId {
        let curve = Bezier::straight(self.node(from).pos, self.node(to).pos);
        let segment = self.add_segment(from, to, curve, speed_limit, false);
        self.segment(segment).forward
    }

    /// Adds a straight two-way street. Returns the lane from `a` to `b`, then
    /// the lane back.
    pub fn add_road(&mut self, a: NodeId, b: NodeId, speed_limit: f32) -> (EdgeId, EdgeId) {
        let curve = Bezier::straight(self.node(a).pos, self.node(b).pos);
        let segment = self.add_segment(a, b, curve, speed_limit, true);
        let segment = self.segment(segment);
        (segment.forward, segment.backward.expect("two-way"))
    }

    /// Takes a live segment out of the network.
    pub fn remove_segment(&mut self, id: SegmentId) {
        self.set_segment(id, false);
    }

    /// Takes a live node out of the network. Panics if a road still ends there.
    pub fn remove_node(&mut self, id: NodeId) {
        self.set_node(id, false);
    }

    /// Makes a recorded change again after it was taken back.
    pub fn apply(&mut self, edit: &Edit) {
        self.set_all(&edit.removed_segments, &edit.removed_nodes, false);
        self.set_all(&edit.added_segments, &edit.added_nodes, true);
    }

    /// Takes a recorded change back.
    pub fn revert(&mut self, edit: &Edit) {
        self.set_all(&edit.added_segments, &edit.added_nodes, false);
        self.set_all(&edit.removed_segments, &edit.removed_nodes, true);
    }

    fn set_all(&mut self, segments: &[SegmentId], nodes: &[NodeId], live: bool) {
        // A road can only be where both its nodes are.
        if live {
            nodes.iter().for_each(|&node| self.set_node(node, true));
        }
        segments
            .iter()
            .for_each(|&segment| self.set_segment(segment, live));
        if !live {
            nodes.iter().for_each(|&node| self.set_node(node, false));
        }
    }

    fn set_segment(&mut self, id: SegmentId, live: bool) {
        let was = std::mem::replace(&mut self.segment_live[id.0 as usize], live);
        assert_ne!(was, live, "{id:?} is already {}", state(live));
        let segment = &self.segments[id.0 as usize];
        assert!(
            self.node_live[segment.from.0 as usize] && self.node_live[segment.to.0 as usize],
            "{id:?} ends at a dead node"
        );
        for edge_id in segment.edges() {
            let edge = &self.edges[edge_id.0 as usize];
            let (leaving, arriving) = (
                &mut self.out_edges[edge.from.0 as usize],
                &mut self.in_edges[edge.to.0 as usize],
            );
            if live {
                leaving.push(edge_id);
                arriving.push(edge_id);
            } else {
                leaving.retain(|&other| other != edge_id);
                arriving.retain(|&other| other != edge_id);
                self.turns[edge_id.0 as usize].clear();
            }
        }
        let ends = [segment.from, segment.to];
        ends.into_iter().for_each(|node| self.shape_junction(node));
    }

    /// Works out how much room the junction at `node` takes from each road
    /// that meets there, and the turns through it.
    fn shape_junction(&mut self, node: NodeId) {
        // The roads in order round the node, by the angle they leave it at.
        let mut arms: Vec<(f32, SegmentId)> = self
            .segments_at(node)
            .into_iter()
            .map(|segment| {
                let direction = self.segment(segment).direction_from(node);
                (direction.y.atan2(direction.x), segment)
            })
            .collect();
        arms.sort_by(|a, b| a.0.total_cmp(&b.0));

        for (place, &(angle, segment)) in arms.iter().enumerate() {
            // The road is cut back to where its kerb meets the kerb of the
            // nearer neighbour, and a little more for the rounded corner.
            // Between roads in a straight line there is nothing to cut.
            let round_to = |other: usize| (arms[other % arms.len()].0 - angle).rem_euclid(TAU);
            let gap = round_to(place + 1).min(TAU - round_to(place + arms.len() - 1));
            let setback = if arms.len() > 1 && gap < PI {
                (LANE_WIDTH + CORNER) / (gap / 2.0).tan()
            } else {
                0.0
            };
            let road = &self.segments[segment.0 as usize];
            let (out, back) = (Some(road.forward), road.backward);
            let (leaving, arriving) = if road.from == node {
                (out, back)
            } else {
                (back, out)
            };
            if let Some(edge) = leaving {
                let edge = &mut self.edges[edge.0 as usize];
                edge.start_trim = setback.min(MOST_OF_LANE * edge.length);
            }
            if let Some(edge) = arriving {
                let edge = &mut self.edges[edge.0 as usize];
                edge.end_trim = setback.min(MOST_OF_LANE * edge.length);
            }
        }

        for entry in self.in_edges(node).to_vec() {
            let turns = self
                .out_edges(node)
                .iter()
                .map(|&exit| {
                    let (lane_in, lane_out) = (self.edge(entry), self.edge(exit));
                    let (from, to) = (lane_in.lane_end(), lane_out.lane_start());
                    let curve = Bezier::between(
                        lane_in.path.point_at(from),
                        lane_in.path.direction_at(from),
                        lane_out.path.point_at(to),
                        lane_out.path.direction_at(to),
                    );
                    let path = Path::along(&curve, 0.0);
                    Turn {
                        exit,
                        length: path.length(),
                        speed: comfortable_speed(curve.tightest_radius()),
                        path,
                    }
                })
                .collect();
            self.turns[entry.0 as usize] = turns;
        }
    }

    fn set_node(&mut self, id: NodeId, live: bool) {
        let was = std::mem::replace(&mut self.node_live[id.0 as usize], live);
        assert_ne!(was, live, "{id:?} is already {}", state(live));
        assert!(
            self.out_edges(id).is_empty() && self.in_edges(id).is_empty(),
            "a road still ends at {id:?}"
        );
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    pub fn edge(&self, id: EdgeId) -> &Edge {
        &self.edges[id.0 as usize]
    }

    pub fn segment(&self, id: SegmentId) -> &Segment {
        &self.segments[id.0 as usize]
    }

    pub fn node_is_live(&self, id: NodeId) -> bool {
        self.node_live.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub fn segment_is_live(&self, id: SegmentId) -> bool {
        self.segment_live
            .get(id.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Whether the edge exists and is part of a live segment.
    pub fn edge_is_live(&self, id: EdgeId) -> bool {
        self.edges
            .get(id.0 as usize)
            .is_some_and(|edge| self.segment_is_live(edge.segment))
    }

    pub fn live_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len() as u32)
            .map(NodeId)
            .filter(|&node| self.node_is_live(node))
    }

    pub fn live_segments(&self) -> impl Iterator<Item = SegmentId> + '_ {
        (0..self.segments.len() as u32)
            .map(SegmentId)
            .filter(|&segment| self.segment_is_live(segment))
    }

    /// Live edges that start at `node`.
    pub fn out_edges(&self, node: NodeId) -> &[EdgeId] {
        &self.out_edges[node.0 as usize]
    }

    /// Live edges that end at `node`.
    pub fn in_edges(&self, node: NodeId) -> &[EdgeId] {
        &self.in_edges[node.0 as usize]
    }

    /// Live segments with an end at `node`.
    pub fn segments_at(&self, node: NodeId) -> Vec<SegmentId> {
        let mut segments: Vec<SegmentId> = self
            .out_edges(node)
            .iter()
            .chain(self.in_edges(node))
            .map(|&edge| self.edge(edge).segment)
            .collect();
        segments.sort();
        segments.dedup();
        segments
    }

    /// The ground the roads are built on. Flat land until `set_terrain`.
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    /// Puts the roads on other ground. The roads already built stay as they
    /// are, whatever is now under them.
    pub fn set_terrain(&mut self, terrain: Terrain) {
        self.terrain = terrain;
    }

    /// The live segment whose middle is nearest `point` and within `reach`,
    /// and how far along its middle the nearest place is.
    pub fn nearest_segment(&self, point: Vec2, reach: f32) -> Option<(SegmentId, f32)> {
        self.live_segments()
            .filter_map(|segment| {
                let (along, apart) = self.segment(segment).centre.nearest_within(point, reach)?;
                Some((segment, along, apart))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(segment, along, _)| (segment, along))
    }

    /// Nodes ever added, dead ones included: one more than the highest id.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Edges ever added, dead ones included: one more than the highest id.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Highest speed limit of any edge ever added. Zero for an empty graph.
    pub fn max_speed(&self) -> f32 {
        self.max_speed
    }

    pub fn distance(&self, a: NodeId, b: NodeId) -> f32 {
        self.node(a).pos.distance(self.node(b).pos)
    }

    /// A time that no drive from `from` to `to` at the speed limits can beat.
    pub fn least_time(&self, from: NodeId, to: NodeId) -> f32 {
        self.distance(from, to) * self.least_stretch / self.max_speed
    }

    /// How much of each end of a segment lies inside a junction, m: at its
    /// `from` node, then at its `to` node.
    pub fn setbacks(&self, id: SegmentId) -> (f32, f32) {
        let lane = self.edge(self.segment(id).forward);
        (lane.start_trim, lane.end_trim)
    }

    /// The turn from the end of `entry` onto `exit`, if they meet.
    pub fn turn(&self, entry: EdgeId, exit: EdgeId) -> Option<&Turn> {
        self.turns[entry.0 as usize]
            .iter()
            .find(|turn| turn.exit == exit)
    }

    /// The point `distance` metres along the middle of the edge's lane.
    pub fn lane_point(&self, id: EdgeId, distance: f32) -> Vec2 {
        self.edge(id).path.point_at(distance)
    }

    /// Where a vehicle is, and the unit direction it faces, when its position
    /// on `edge` is `distance` and it goes on to `next`. Past the end of the
    /// lane it is on the turn onto `next`.
    pub fn place(&self, edge: EdgeId, next: Option<EdgeId>, distance: f32) -> (Vec2, Vec2) {
        let lane = self.edge(edge);
        let into_turn = distance - lane.lane_end();
        let path = match next.and_then(|next| self.turn(edge, next)) {
            Some(turn) if into_turn > 0.0 && turn.length > 0.0 => {
                return (
                    turn.path.point_at(into_turn),
                    turn.path.direction_at(into_turn),
                );
            }
            _ => &lane.path,
        };
        (path.point_at(distance), path.direction_at(distance))
    }

    /// Direction of travel `distance` metres along the edge, in radians
    /// clockwise from the x axis.
    pub fn heading(&self, id: EdgeId, distance: f32) -> f32 {
        let direction = self.edge(id).path.direction_at(distance);
        direction.y.atan2(direction.x)
    }

    /// Time to drive the edge at its speed limit with no other traffic.
    pub fn free_flow_time(&self, id: EdgeId) -> f32 {
        let edge = self.edge(id);
        edge.length / edge.speed_limit
    }
}

fn state(live: bool) -> &'static str {
    if live { "live" } else { "dead" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-way bend from the origin east and round to the south.
    fn bend(graph: &mut Graph) -> SegmentId {
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(40.0, 40.0));
        let curve = Bezier::around(Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.0, 40.0));
        graph.add_segment(a, b, curve, 10.0, true)
    }

    #[test]
    fn lanes_of_a_bend_lie_either_side_and_differ_in_length() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        let segment = graph.segment(segment).clone();
        let (forward, backward) = (segment.forward, segment.backward.unwrap());

        // Turning right, the lane out is the inside one.
        assert!(graph.edge(forward).length < segment.centre.length());
        assert!(graph.edge(backward).length > segment.centre.length());
        // Heading east at the start, right is south.
        let start = graph.lane_point(forward, 0.0);
        assert!(start.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
        // The lane back ends beside it, on the north side, heading west.
        let length = graph.edge(backward).length;
        let end = graph.lane_point(backward, length);
        assert!(end.distance(Vec2::new(0.0, -LANE_WIDTH / 2.0)) < 1e-3);
        assert!((graph.heading(backward, length).abs() - std::f32::consts::PI).abs() < 1e-3);
        // The inside lane is shorter than the straight line between the nodes.
        assert!(graph.least_time(segment.from, segment.to) <= graph.free_flow_time(forward));
    }

    #[test]
    fn removed_parts_leave_the_network_and_come_back_unchanged() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        let (from, to) = (graph.segment(segment).from, graph.segment(segment).to);
        let forward = graph.segment(segment).forward;

        graph.remove_segment(segment);
        graph.remove_node(to);
        let edit = Edit {
            removed_segments: vec![segment],
            removed_nodes: vec![to],
            ..Edit::default()
        };
        assert!(!graph.edge_is_live(forward) && !graph.node_is_live(to));
        assert!(graph.out_edges(from).is_empty() && graph.segments_at(from).is_empty());
        assert_eq!(graph.live_nodes().collect::<Vec<_>>(), [from]);
        // The data is still there for whoever holds the id.
        assert_eq!(graph.edge(forward).to, to);

        graph.revert(&edit);
        assert!(graph.edge_is_live(forward) && graph.node_is_live(to));
        assert_eq!(graph.out_edges(from), [forward]);
        assert_eq!(graph.segments_at(to), [segment]);

        graph.apply(&edit);
        assert_eq!(graph.live_segments().count(), 0);
    }

    /// Four 100 m streets meeting at the origin. Returns the lanes in to the
    /// middle and out of it, for the arms to the east, south, west and north.
    fn crossroads(graph: &mut Graph) -> ([EdgeId; 4], [EdgeId; 4]) {
        let middle = graph.add_node(0.0, 0.0);
        let mut lanes = ([EdgeId(0); 4], [EdgeId(0); 4]);
        for (arm, (x, y)) in [(100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)]
            .into_iter()
            .enumerate()
        {
            let end = graph.add_node(x, y);
            (lanes.0[arm], lanes.1[arm]) = graph.add_road(end, middle, 10.0);
        }
        lanes
    }

    #[test]
    fn junction_takes_room_and_turns_join_the_lanes() {
        let mut graph = Graph::new();
        let (into, out) = crossroads(&mut graph);
        let (east, south, west, north) = (0, 1, 2, 3);

        // Each lane stops a lane and a rounded corner short of the middle,
        // and starts as far out. At the far end of the street nothing is cut.
        let setback = LANE_WIDTH + CORNER;
        assert!((graph.edge(into[west]).lane_end() - (100.0 - setback)).abs() < 1e-3);
        assert!((graph.edge(out[east]).lane_start() - setback).abs() < 1e-3);
        assert_eq!(graph.edge(into[west]).lane_start(), 0.0);
        assert_eq!(graph.edge(out[east]).lane_end(), 100.0);

        // Driving east: straight on, right to the south, left to the north.
        let turn = |exit: usize| graph.turn(into[west], out[exit]).unwrap();
        assert!((turn(east).length - 2.0 * setback).abs() < 1e-3);
        assert!(turn(east).speed.is_infinite());
        let quarter = std::f32::consts::FRAC_PI_2;
        let (tight, wide) = (setback - LANE_WIDTH / 2.0, setback + LANE_WIDTH / 2.0);
        assert!((turn(south).length - tight * quarter).abs() < 0.05);
        assert!((turn(north).length - wide * quarter).abs() < 0.05);
        assert!((turn(south).speed - comfortable_speed(tight)).abs() < 0.2);
        assert!(turn(north).speed > turn(south).speed);
        // Back the way it came is a turn too.
        assert!(graph.turn(into[west], out[west]).is_some());
        assert!(graph.turn(into[west], into[east]).is_none());

        // Half way round the left turn a vehicle is inside the junction,
        // facing north-east.
        let lane_end = graph.edge(into[west]).lane_end();
        let middle_of_turn = lane_end + turn(north).length / 2.0;
        let (point, facing) = graph.place(into[west], Some(out[north]), middle_of_turn);
        assert!(point.length() < setback, "{point}");
        assert!(
            facing.distance(Vec2::new(1.0, -1.0).normalize()) < 0.01,
            "{facing}"
        );
        // Before the end of the lane it is on the lane, facing east.
        let (point, facing) = graph.place(into[west], Some(out[north]), lane_end - 1.0);
        assert!(point.distance(Vec2::new(-setback - 1.0, LANE_WIDTH / 2.0)) < 1e-3);
        assert!(facing.distance(Vec2::X) < 1e-4);
    }

    #[test]
    fn junction_is_reshaped_when_a_road_goes() {
        let mut graph = Graph::new();
        let (into, out) = crossroads(&mut graph);
        let (east, south, west, north) = (0, 1, 2, 3);
        for arm in [south, north] {
            graph.remove_segment(graph.edge(into[arm]).segment);
        }
        // What is left is one straight street: nothing to cut, nothing to turn.
        assert!((graph.edge(into[west]).lane_end() - 100.0).abs() < 1e-3);
        assert!(graph.edge(out[east]).lane_start() < 1e-3);
        assert!(graph.turn(into[west], out[east]).unwrap().length < 1e-3);
        assert!(graph.turn(into[west], out[south]).is_none());
        let (point, _) = graph.place(into[west], Some(out[east]), 100.0);
        assert!(point.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
    }

    #[test]
    fn sharp_bends_are_marked_with_the_speed_to_take_them_at() {
        // The same 40 m radius bend as a fast road and as a slow street.
        let mut graph = Graph::new();
        let mut bend_at = |y: f32, speed_limit: f32| {
            let (a, b) = (graph.add_node(0.0, y), graph.add_node(40.0, y + 40.0));
            let curve = Bezier::around(
                Vec2::new(0.0, y),
                Vec2::new(40.0, y),
                Vec2::new(40.0, y + 40.0),
            );
            let segment = graph.add_segment(a, b, curve, speed_limit, true);
            let segment = graph.segment(segment);
            let slowest = |edge: EdgeId| {
                let bends = &graph.edge(edge).bends;
                bends
                    .iter()
                    .map(|bend| bend.speed)
                    .fold(f32::INFINITY, f32::min)
            };
            (slowest(segment.forward), slowest(segment.backward.unwrap()))
        };

        // The inside lane is tighter, so slower.
        let (inside, outside) = bend_at(0.0, 20.0);
        let expected = comfortable_speed(40.0 - LANE_WIDTH / 2.0);
        assert!((inside - expected).abs() < 0.3, "{inside} m/s");
        assert!(outside > inside && outside < 20.0);
        // At a limit below what the bend allows there is nothing to mark.
        assert_eq!(bend_at(100.0, 8.0), (f32::INFINITY, f32::INFINITY));
        // Nor on a straight street.
        let (a, b) = (graph.add_node(0.0, 300.0), graph.add_node(90.0, 300.0));
        let straight = graph.add_road(a, b, 30.0).0;
        assert!(graph.edge(straight).bends.is_empty());
    }

    #[test]
    #[should_panic(expected = "a road still ends at")]
    fn node_with_a_road_cannot_be_removed() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        graph.remove_node(graph.segment(segment).from);
    }
}
