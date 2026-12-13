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
// Added lanes need only three bits. Keep the two bus flags in the
// same byte, leaving unpainted roads byte-for-byte unchanged.
const FORWARD_BUS: u8 = 8;
const BACKWARD_BUS: u8 = 16;

impl Saved for Lanes {
    fn write(&self, out: &mut Vec<u8>) {
        let flags = u8::from(self.bus[0]) * FORWARD_BUS + u8::from(self.bus[1]) * BACKWARD_BUS;
        (self.forward, self.backward, self.added | flags).write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let (forward, backward, value): (u8, u8, u8) = Saved::read(from)?;
        let flags = if from.version >= crate::save::BUS_LANES {
            value & (FORWARD_BUS | BACKWARD_BUS)
        } else {
            0
        };
        let added = value & !flags;
        Ok(Self {
            forward,
            backward,
            added,
            bus: [flags & FORWARD_BUS != 0, flags & BACKWARD_BUS != 0],
        })
    }
}

impl Saved for Graph {
    fn write(&self, out: &mut Vec<u8>) {
        // Every field is named, so that a new one is saved or left out on
        // purpose. The lanes, the turns and the two figures worked out
        // from the lanes are built again by `read`.
        let Graph {
            nodes,
            node_live,
            edges: _,
            segments,
            segment_live,
            out_edges,
            in_edges,
            turns: _,
            arrows,
            connections,
            max_speed: _,
            least_stretch: _,
            terrain,
        } = self;
        terrain.write(out);
        nodes.write(out);
        node_live.write(out);
        segments.len().write(out);
        let mut lanes = 0;
        for (road, live) in segments.iter().zip(segment_live) {
            // `read` numbers the lanes again, on from those of the road
            // before: forward, then backward.
            let after = lanes + road.edges().count() as u32;
            debug_assert!(road.edges().map(|lane| lane.0).eq(lanes..after));
            lanes = after;
            (road.from, road.to, road.curve).write(out);
            (road.speed_limit, road.lanes(), *live).write(out);
        }
        out_edges.write(out);
        in_edges.write(out);
        arrows.write(out);
        connections.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let mut graph = Graph::new();
        graph.terrain = Saved::read(from)?;
        for node in Vec::<Node>::read(from)? {
            let levels = elevation::LOWEST..=elevation::HIGHEST;
            check(node.pos.is_finite() && levels.contains(&node.level))?;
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

        // Each node holds the live lanes that leave it and those that
        // reach it, each once, in an order of its own.
        let mut leaving = vec![Vec::new(); graph.nodes.len()];
        let mut reaching = leaving.clone();
        for (lane, edge) in graph.edges.iter().enumerate() {
            if graph.segment_live[edge.segment.0 as usize] {
                leaving[edge.from.0 as usize].push(EdgeId(lane as u32));
                reaching[edge.to.0 as usize].push(EdgeId(lane as u32));
            }
        }
        let in_order = |at_nodes: &[Vec<EdgeId>]| -> Vec<Vec<EdgeId>> {
            let sorted = |lanes: &Vec<EdgeId>| {
                let mut lanes = lanes.clone();
                lanes.sort();
                lanes
            };
            at_nodes.iter().map(sorted).collect()
        };
        graph.out_edges = Saved::read(from)?;
        graph.in_edges = Saved::read(from)?;
        check(in_order(&graph.out_edges) == leaving && in_order(&graph.in_edges) == reaching)?;

        graph.arrows = Saved::read(from)?;
        graph.connections = Saved::read(from)?;
        // Connections that fit their junction become its turns, so each
        // joins a lane that reaches the node to one that leaves it, both
        // among the lanes there when they were chosen.
        for (&node, (links, lanes)) in &graph.connections {
            let at_node = |lane: EdgeId| {
                let edge = graph.edges.get(lane.0 as usize);
                edge.filter(|_| lanes.contains(&lane))
            };
            let joins = |&(entry, exit): &(EdgeId, EdgeId)| {
                at_node(entry).is_some_and(|lane| lane.to == node)
                    && at_node(exit).is_some_and(|lane| lane.from == node)
            };
            check(links.iter().all(joins))?;
        }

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
        check(lanes.fit_a_road())?;
        check(curve.0.iter().all(|point| point.is_finite()))?;
        // The middle of the road and every lane have a length, as
        // `push_edge` asks: a lane beside a middle with a length may have
        // none.
        let back = curve.reversed();
        let centre = Path::along(&curve, 0.0);
        let beside = [
            (&curve, true, lanes.forward),
            (&back, false, lanes.backward),
        ];
        let lengths = beside.iter().flat_map(|&(curve, forward, count)| {
            (0..count).map(move |lane| Path::along(curve, lanes.offset(forward, lane)).length())
        });
        let mut lengths = lengths.chain([centre.length()]);
        check(lengths.all(|length| length.is_finite() && length > 0.0))?;

        let id = SegmentId(self.segments.len() as u32);
        let forward = (0..lanes.forward)
            .map(|lane| {
                let offset = lanes.offset(true, lane);
                self.push_edge((from, to), speed_limit, (id, lane), &curve, offset)
            })
            .collect();
        let backward = (0..lanes.backward)
            .map(|lane| {
                let offset = lanes.offset(false, lane);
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
            added: lanes.added,
            bus: lanes.bus,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{load, save};
    use crate::town::Town;
    use crate::world::World;

    /// Two two-way roads that meet at a corner: nodes 0, 1 and 2, with
    /// the corner at node 1.
    fn corner() -> Graph {
        let mut graph = Graph::new();
        let nodes = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0)].map(|(x, y)| graph.add_node(x, y));
        graph.add_road(nodes[0], nodes[1], 10.0);
        graph.add_road(nodes[1], nodes[2], 10.0);
        graph
    }

    /// A name for some damage to a graph, and what does it.
    type Damage = (&'static str, fn(&mut Graph));

    /// Saves a game on `graph` and loads it again.
    fn loaded(graph: Graph) -> Result<(), LoadError> {
        load(&save(&World::new(graph), &Town::new())).map(drop)
    }

    #[test]
    fn a_road_with_lanes_added_by_its_kerb_comes_back_as_it_was() {
        // A one-way road of three lanes with two more by its kerb, as
        // beside two slip roads: more lanes than a player can pick.
        let lanes = Lanes {
            forward: 5,
            backward: 0,
            added: 2,
            bus: [false; 2],
        };
        let mut graph = Graph::new();
        let (from, to) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
        let curve = Bezier::straight(Vec2::ZERO, Vec2::new(100.0, 0.0));
        let road = graph.add_segment_with(from, to, curve, 10.0, lanes);
        let middles = |graph: &Graph| -> Vec<Vec2> {
            let lanes = graph.segment(road).edges();
            lanes
                .map(|lane| graph.edge(lane).path.point_at(50.0))
                .collect()
        };
        let before = middles(&graph);

        let (world, _) = load(&save(&World::new(graph), &Town::new())).unwrap();
        assert_eq!(world.graph().segment(road).lanes(), lanes);
        assert_eq!(middles(world.graph()), before);
    }

    #[test]
    fn bytes_that_are_not_roads_give_an_error_and_no_panic() {
        assert_eq!(loaded(corner()), Ok(()));
        let damage: [Damage; 11] = [
            ("a lane with no length", |graph| {
                // The middle has a length, and the lane beside it has none.
                let points = [(0.0, 0.0), (0.001, 0.0), (0.001, 3.5), (0.0, 3.5)];
                graph.segments[0].curve = Bezier(points.map(Vec2::from));
            }),
            ("a road too long to measure", |graph| {
                let far = Vec2::splat(3e38);
                graph.segments[0].curve = Bezier::straight(-far, far);
            }),
            ("a node too high", |graph| graph.nodes[0].level = 100),
            ("a lane added by the kerb of a two-way road", |graph| {
                graph.segments[0].added = 1
            }),
            ("a lane twice at its node", |graph| {
                let lane = graph.out_edges[1][0];
                graph.out_edges[1].push(lane);
            }),
            ("a lane left out at its node", |graph| {
                graph.in_edges[1].pop();
            }),
            ("lanes at the wrong node", |graph| {
                graph.out_edges.swap(0, 2)
            }),
            ("the lanes of a dead road", |graph| {
                graph.segment_live[1] = false
            }),
            ("a live road at a dead node", |graph| {
                graph.node_live[2] = false
            }),
            ("connections between lanes of another node", |graph| {
                let (lanes, far) = (graph.lanes_at(NodeId(1)), graph.segments[1].clone());
                let links = vec![(far.forward[0], far.backward[0])];
                graph.connections.insert(NodeId(1), (links, lanes));
            }),
            ("connections from a lane out", |graph| {
                let lanes = graph.lanes_at(NodeId(1));
                let links = vec![(graph.out_edges[1][0], graph.out_edges[1][1])];
                graph.connections.insert(NodeId(1), (links, lanes));
            }),
        ];
        for (what, damage) in damage {
            let mut graph = corner();
            damage(&mut graph);
            assert_eq!(loaded(graph), Err(LoadError::Damaged), "{what}");
        }
    }
}
