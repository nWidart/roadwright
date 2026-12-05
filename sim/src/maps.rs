//! Built-in maps.

use glam::Vec2;

use crate::curve::Bezier;
use crate::graph::{Graph, NodeId};
use crate::terrain;

pub const DEMO_COLS: u32 = 6;
pub const DEMO_ROWS: u32 = 6;
const DEMO_SPACING: f32 = 150.0;
/// 30 km/h residential streets.
pub const DEMO_STREET_SPEED: f32 = 30.0 / 3.6;
/// 50 km/h ring road.
pub const DEMO_RING_SPEED: f32 = 50.0 / 3.6;

/// A small town: a grid of slow two-way streets inside a faster ring road.
/// Every route between two points has many equal-length alternatives, and the
/// ring is often the quicker way round.
pub fn demo() -> Graph {
    let mut graph = Graph::new();
    for row in 0..DEMO_ROWS {
        for col in 0..DEMO_COLS {
            graph.add_node(col as f32 * DEMO_SPACING, row as f32 * DEMO_SPACING);
        }
    }
    let speed = |on_ring: bool| {
        if on_ring {
            DEMO_RING_SPEED
        } else {
            DEMO_STREET_SPEED
        }
    };
    for row in 0..DEMO_ROWS {
        for col in 0..DEMO_COLS {
            if col + 1 < DEMO_COLS {
                let on_ring = row == 0 || row == DEMO_ROWS - 1;
                graph.add_road(demo_node(col, row), demo_node(col + 1, row), speed(on_ring));
            }
            if row + 1 < DEMO_ROWS {
                let on_ring = col == 0 || col == DEMO_COLS - 1;
                graph.add_road(demo_node(col, row), demo_node(col, row + 1), speed(on_ring));
            }
        }
    }
    graph
}

/// The demo town in its country: the same roads, with mountains, a river
/// and a lake round them.
pub fn demo_country() -> Graph {
    let mut graph = demo();
    graph.set_terrain(terrain::demo());
    graph
}

/// The map that the game starts on: a hamlet of a few winding lanes on the
/// bank of a river, in open country. A main street in three pieces from
/// west to east, a lane north from its first junction and a lane south
/// from its second, in that order.
pub fn hamlet() -> Graph {
    let mut graph = Graph::new();
    graph.set_terrain(terrain::demo());
    // Each lane by the places it runs between and the way it heads at each.
    let lanes = [
        ((20.0, 560.0), (1.0, -1.1), (140.0, 500.0), (1.0, -0.2)),
        ((140.0, 500.0), (1.0, -0.2), (275.0, 470.0), (1.0, 0.1)),
        ((275.0, 470.0), (1.0, 0.1), (400.0, 500.0), (1.0, 0.7)),
        ((140.0, 500.0), (0.15, -1.0), (210.0, 335.0), (0.8, -0.6)),
        ((275.0, 470.0), (0.1, 1.0), (305.0, 600.0), (-0.3, 1.0)),
    ];
    let mut nodes: Vec<(Vec2, NodeId)> = Vec::new();
    let mut node_at = |graph: &mut Graph, (x, y): (f32, f32)| {
        let pos = Vec2::new(x, y);
        let known = nodes
            .iter()
            .find(|(at, _)| *at == pos)
            .map(|&(_, node)| node);
        known.unwrap_or_else(|| {
            let node = graph.add_node(x, y);
            nodes.push((pos, node));
            node
        })
    };
    for (from, leaving, to, arriving) in lanes {
        let (start, end) = (node_at(&mut graph, from), node_at(&mut graph, to));
        let curve = Bezier::between(from.into(), leaving.into(), to.into(), arriving.into());
        graph.add_segment(start, end, curve, DEMO_STREET_SPEED, true);
    }
    graph
}

/// The node at a grid position on the demo map.
pub fn demo_node(col: u32, row: u32) -> NodeId {
    assert!(
        col < DEMO_COLS && row < DEMO_ROWS,
        "({col}, {row}) is off the demo map"
    );
    NodeId(row * DEMO_COLS + col)
}

/// Origin and destination of the `index`-th trip of a fixed stream of demo
/// traffic that spreads over the whole map. The two nodes always differ.
pub fn demo_trip(index: u32) -> (NodeId, NodeId) {
    // 6 * index is never congruent to -5 modulo 36, so the nodes never match.
    let nodes = DEMO_COLS * DEMO_ROWS;
    let index = index % nodes;
    (NodeId(index * 7 % nodes), NodeId((index * 13 + 5) % nodes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::shortest_route;

    #[test]
    fn demo_trips_go_somewhere_and_start_everywhere() {
        let nodes = DEMO_COLS * DEMO_ROWS;
        let mut origins: Vec<NodeId> = (0..nodes)
            .map(|index| {
                let (from, to) = demo_trip(index);
                assert_ne!(from, to, "trip {index}");
                from
            })
            .collect();
        origins.sort();
        origins.dedup();
        assert_eq!(origins.len() as u32, nodes);
    }

    #[test]
    fn corner_to_corner_takes_the_ring() {
        let graph = demo();
        let from = demo_node(0, 0);
        let to = demo_node(DEMO_COLS - 1, DEMO_ROWS - 1);
        let route = shortest_route(&graph, from, to, |edge| graph.free_flow_time(edge)).unwrap();

        assert_eq!(route.len() as u32, DEMO_COLS - 1 + DEMO_ROWS - 1);
        assert!(
            route
                .iter()
                .all(|&edge| graph.edge(edge).speed_limit == DEMO_RING_SPEED)
        );
    }
}
