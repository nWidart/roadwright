//! The roads in a save.
//!
//! What is written is what the roads were built from: the nodes, the
//! middle of each road with its lanes and its speed limit, what is live,
//! the order of the lanes at each node, and what the player chose for the
//! lanes. The lanes and the junctions are built again from that, by the
//! code that built them first, so they come out the same.
//!
//! A lane that was taken away comes back as it was built, with no room
//! taken from its ends by junctions: nothing drives on it.

use super::*;
use crate::save::{LoadError, Reader, Saved, check, saved, saved_as_inside};

saved_as_inside!(NodeId, EdgeId, SegmentId, Arrows, Bezier);
saved!(Node { pos, level });
saved!(Lanes { forward, backward });

impl Saved for Graph {
    fn write(&self, out: &mut Vec<u8>) {
        self.terrain.write(out);
        self.nodes.write(out);
        self.node_live.write(out);
        self.segments.len().write(out);
        let mut lanes = 0;
        for (road, live) in self.segments.iter().zip(&self.segment_live) {
            // `read` numbers the lanes again, on from those of the road
            // before: forward, then backward.
            let after = lanes + road.edges().count() as u32;
            debug_assert!(road.edges().map(|lane| lane.0).eq(lanes..after));
            lanes = after;
            (road.from, road.to, road.curve).write(out);
            (road.speed_limit, road.lanes(), *live).write(out);
        }
        self.out_edges.write(out);
        self.in_edges.write(out);
        self.arrows.write(out);
        self.connections.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let mut graph = Graph::new();
        graph.terrain = Saved::read(from)?;
        for node in Vec::<Node>::read(from)? {
            check(node.pos.is_finite())?;
            graph.add_node_at_level(node.pos.x, node.pos.y, node.level);
        }
        let node_live = Vec::<bool>::read(from)?;
        check(node_live.len() == graph.nodes.len())?;
        for _ in 0..usize::read(from)? {
            let ends = <(NodeId, NodeId, Bezier)>::read(from)?;
            let (speed_limit, lanes, live) = <(f32, Lanes, bool)>::read(from)?;
            graph.push_segment(ends, speed_limit, lanes)?;
            // A road can only be where both its nodes are.
            check(!live || [ends.0, ends.1].iter().all(|end| node_live[end.0 as usize]))?;
            graph.segment_live.push(live);
        }
        graph.node_live = node_live;

        let nodes = graph.nodes.len();
        let lanes = graph.edges.len();
        let is_lane = |lane: &EdgeId| (lane.0 as usize) < lanes;
        graph.out_edges = Saved::read(from)?;
        graph.in_edges = Saved::read(from)?;
        for at_nodes in [&graph.out_edges, &graph.in_edges] {
            check(at_nodes.len() == nodes && at_nodes.iter().flatten().all(is_lane))?;
        }
        graph.arrows = Saved::read(from)?;
        graph.connections = Saved::read(from)?;
        // Connections that fit their junction become its turns.
        let mut joined = graph.connections.values().flat_map(|(links, _)| links);
        check(joined.all(|(entry, exit)| is_lane(entry) && is_lane(exit)))?;

        for node in graph.live_nodes().collect::<Vec<_>>() {
            graph.shape_junction(node);
        }
        Ok(graph)
    }
}

impl Graph {
    /// Adds a piece of road between `ends` as `add_segment_with` does, but
    /// leaves it out of the network: it is not live, and no junction knows
    /// of it. Bytes that say what no road can be give an error.
    fn push_segment(
        &mut self,
        (from, to, curve): (NodeId, NodeId, Bezier),
        speed_limit: f32,
        lanes: Lanes,
    ) -> Result<(), LoadError> {
        let is_node = |node: NodeId| (node.0 as usize) < self.nodes.len();
        check(is_node(from) && is_node(to) && from != to)?;
        check(speed_limit.is_finite() && speed_limit > 0.0)?;
        check((1..=MAX_LANES).contains(&lanes.forward) && lanes.backward <= MAX_LANES)?;
        check(curve.0.iter().all(|point| point.is_finite()))?;
        let centre = Path::along(&curve, 0.0);
        check(centre.length() > 0.0)?;

        let id = SegmentId(self.segments.len() as u32);
        let back = curve.reversed();
        let forward = (0..lanes.forward)
            .map(|lane| {
                let offset = lanes.offset(lanes.forward, lane);
                self.push_edge((from, to), speed_limit, (id, lane), &curve, offset)
            })
            .collect();
        let backward = (0..lanes.backward)
            .map(|lane| {
                let offset = lanes.offset(lanes.backward, lane);
                self.push_edge((to, from), speed_limit, (id, lane), &back, offset)
            })
            .collect();
        self.segments.push(Segment {
            from,
            to,
            curve,
            centre,
            speed_limit,
            forward,
            backward,
        });
        Ok(())
    }
}
