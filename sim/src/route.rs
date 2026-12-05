//! Route search. The caller supplies the cost of each edge, so the same search
//! serves free-flow times and the times a driver believes in.
//!
//! Trips run from door to door. A *door* is a place part-way along a road,
//! where the drive of a building meets it, and a *way* is the lanes to drive
//! between two doors with where on the first to pull out and where on the
//! last to pull in.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use crate::graph::{EdgeId, Graph, NodeId, SegmentId};

/// A* search for the cheapest route from `from` to `to`, as the edges to drive
/// in order. Returns `None` when `to` cannot be reached, and an empty route
/// when `from == to`.
///
/// A route names the lane by the kerb of each road, whichever lane is driven,
/// so the search looks at no more edges for a wide road than a narrow one.
///
/// `cost` is the time in seconds to cross an edge. The result is optimal only
/// if no edge costs less than its length divided by `graph.max_speed()`; a
/// cheaper edge makes the estimate of the time still to go overshoot.
pub fn shortest_route(
    graph: &Graph,
    from: NodeId,
    to: NodeId,
    cost: impl Fn(EdgeId) -> f32,
) -> Option<Vec<EdgeId>> {
    if from == to {
        return Some(Vec::new());
    }
    let estimate = |node: NodeId| graph.least_time(node, to);

    let mut best = vec![f32::INFINITY; graph.node_count()];
    let mut arrived_by: Vec<Option<EdgeId>> = vec![None; graph.node_count()];
    let mut open = BinaryHeap::new();

    best[from.0 as usize] = 0.0;
    open.push(Open {
        estimate: estimate(from),
        cost: 0.0,
        node: from,
    });

    while let Some(Open {
        cost: cost_so_far,
        node,
        ..
    }) = open.pop()
    {
        if node == to {
            return Some(walk_back(graph, &arrived_by, to));
        }
        if cost_so_far > best[node.0 as usize] {
            continue; // A cheaper way to this node was already expanded.
        }
        for &edge_id in graph.out_edges(node) {
            if graph.edge(edge_id).lane != 0 {
                continue;
            }
            let next = graph.edge(edge_id).to;
            let next_cost = cost_so_far + cost(edge_id);
            if next_cost < best[next.0 as usize] {
                best[next.0 as usize] = next_cost;
                arrived_by[next.0 as usize] = Some(edge_id);
                open.push(Open {
                    estimate: next_cost + estimate(next),
                    cost: next_cost,
                    node: next,
                });
            }
        }
    }
    None
}

/// How near the end of a lane a trip may start or end, m. Keeps a vehicle
/// that pulls out or in clear of the junctions.
const DOOR_CLEARANCE: f32 = 5.0;
/// The least a trip along a single lane must cover to be worth driving, m.
const SHORTEST_DRIVE: f32 = 1.0;

/// A place on a road where trips start and end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    pub segment: SegmentId,
    /// Distance along the middle of the road, m.
    pub along: f32,
}

impl Door {
    /// Where the door is on one of the lanes of its road, as a position on
    /// that edge. Kept clear of the junctions at the ends of the lane.
    pub fn on(&self, graph: &Graph, edge: EdgeId) -> f32 {
        let road = graph.segment(self.segment);
        let lane = graph.edge(edge);
        let (at, _) = lane.path.nearest(road.centre.point_at(self.along));
        let (low, high) = (
            lane.lane_start() + DOOR_CLEARANCE,
            lane.lane_end() - DOOR_CLEARANCE,
        );
        if low > high {
            (lane.lane_start() + lane.lane_end()) / 2.0
        } else {
            at.clamp(low, high)
        }
    }
}

/// The lanes to drive from one door to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub edges: Vec<EdgeId>,
    /// Where on the first edge the trip starts.
    pub start: f32,
    /// Where on the last edge the trip ends.
    pub stop: f32,
}

impl Way {
    /// The time the way takes when each whole edge takes `cost` seconds. Only
    /// the parts of the first and last edges that are driven count.
    pub fn time(&self, graph: &Graph, cost: impl Fn(EdgeId) -> f32) -> f32 {
        let (first, last) = (self.edges[0], self.edges[self.edges.len() - 1]);
        let share = |edge: EdgeId, metres: f32| cost(edge) * metres / graph.edge(edge).length;
        if self.edges.len() == 1 {
            return share(first, self.stop - self.start);
        }
        let between: f32 = self.edges[1..self.edges.len() - 1]
            .iter()
            .map(|&edge| cost(edge))
            .sum();
        share(first, graph.edge(first).length - self.start) + between + share(last, self.stop)
    }
}

/// The quickest way from one door to another and the time it takes, when each
/// whole edge takes `cost` seconds. A driver may leave and arrive on either
/// side of a two-way road. `None` when there is no way, or a door is on a
/// road that is gone. The limits on `cost` are those of `shortest_route`.
pub fn way_between(
    graph: &Graph,
    from: Door,
    to: Door,
    cost: impl Fn(EdgeId) -> f32,
) -> Option<(Way, f32)> {
    if !graph.segment_is_live(from.segment) || !graph.segment_is_live(to.segment) {
        return None;
    }
    let mut best: Option<(Way, f32)> = None;
    for first in graph.segment(from.segment).ways() {
        for last in graph.segment(to.segment).ways() {
            let (start, stop) = (from.on(graph, first), to.on(graph, last));
            let edges = if first == last && stop >= start + SHORTEST_DRIVE {
                vec![first]
            } else {
                let (leave, join) = (graph.edge(first).to, graph.edge(last).from);
                let Some(between) = shortest_route(graph, leave, join, &cost) else {
                    continue;
                };
                let mut edges = vec![first];
                edges.extend(between);
                edges.push(last);
                edges
            };
            let way = Way { edges, start, stop };
            let time = way.time(graph, &cost);
            if best.as_ref().is_none_or(|&(_, least)| time < least) {
                best = Some((way, time));
            }
        }
    }
    best
}

/// The way from one door to another along `edges`, if those lanes are all
/// still there and still lead from the one to the other.
pub fn way_along(graph: &Graph, from: Door, to: Door, edges: &[EdgeId]) -> Option<Way> {
    let (&first, &last) = (edges.first()?, edges.last()?);
    let intact = edges.iter().all(|&edge| graph.edge_is_live(edge))
        && graph.edge(first).segment == from.segment
        && graph.edge(last).segment == to.segment;
    if !intact {
        return None;
    }
    let (start, stop) = (from.on(graph, first), to.on(graph, last));
    if edges.len() == 1 && stop < start + SHORTEST_DRIVE {
        return None;
    }
    Some(Way {
        edges: edges.to_vec(),
        start,
        stop,
    })
}

fn walk_back(graph: &Graph, arrived_by: &[Option<EdgeId>], to: NodeId) -> Vec<EdgeId> {
    let mut route = Vec::new();
    let mut node = to;
    while let Some(edge_id) = arrived_by[node.0 as usize] {
        route.push(edge_id);
        node = graph.edge(edge_id).from;
    }
    route.reverse();
    route
}

/// Heap entry. Ordered so the lowest estimate pops first; the node id breaks
/// ties so the search is deterministic.
struct Open {
    estimate: f32,
    cost: f32,
    node: NodeId,
}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .estimate
            .total_cmp(&self.estimate)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Open {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps;

    fn free_flow(graph: &Graph, from: NodeId, to: NodeId) -> Option<Vec<EdgeId>> {
        shortest_route(graph, from, to, |edge| graph.free_flow_time(edge))
    }

    /// A slow direct street from `a` to `b`, and a longer fast detour via `c`.
    fn detour() -> (Graph, [NodeId; 3], EdgeId) {
        let mut graph = Graph::new();
        let a = graph.add_node(0.0, 0.0);
        let b = graph.add_node(100.0, 0.0);
        let c = graph.add_node(50.0, 50.0);
        let direct = graph.add_edge(a, b, 5.0);
        graph.add_edge(a, c, 20.0);
        graph.add_edge(c, b, 20.0);
        (graph, [a, b, c], direct)
    }

    #[test]
    fn prefers_the_faster_route_over_the_shorter_one() {
        let (graph, [a, b, c], _) = detour();
        let route = free_flow(&graph, a, b).unwrap();
        let via: Vec<NodeId> = route.iter().map(|&edge| graph.edge(edge).to).collect();
        assert_eq!(via, [c, b]);
    }

    #[test]
    fn follows_the_cost_it_is_given() {
        let (graph, [a, b, c], direct) = detour();
        let congested = |edge: EdgeId| {
            let time = graph.free_flow_time(edge);
            if graph.edge(edge).from == c || graph.edge(edge).to == c {
                time * 10.0
            } else {
                time
            }
        };
        assert_eq!(shortest_route(&graph, a, b, congested).unwrap(), [direct]);
    }

    #[test]
    fn respects_one_way_edges() {
        let (graph, [a, b, _], _) = detour();
        assert_eq!(free_flow(&graph, b, a), None);
    }

    #[test]
    fn route_to_the_same_node_is_empty() {
        let (graph, [a, ..], _) = detour();
        assert_eq!(free_flow(&graph, a, a), Some(Vec::new()));
    }

    /// A two-way street 200 m long from the origin east, and its two lanes.
    fn street() -> (Graph, SegmentId, EdgeId, EdgeId) {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
        let (east, west) = graph.add_road(a, b, 10.0);
        let segment = graph.edge(east).segment;
        (graph, segment, east, west)
    }

    fn door(segment: SegmentId, along: f32) -> Door {
        Door { segment, along }
    }

    #[test]
    fn a_door_is_at_the_same_place_on_both_lanes() {
        let (graph, segment, east, west) = street();
        let at = door(segment, 60.0);
        assert!((at.on(&graph, east) - 60.0).abs() < 0.01);
        assert!((at.on(&graph, west) - 140.0).abs() < 0.01);
        // Never right at the end of a lane.
        assert!((door(segment, 0.0).on(&graph, east) - DOOR_CLEARANCE).abs() < 0.01);
    }

    #[test]
    fn the_way_to_a_door_further_on_stays_on_the_lane() {
        let (graph, segment, east, _) = street();
        let free = |edge| graph.free_flow_time(edge);
        let (way, time) = way_between(&graph, door(segment, 40.0), door(segment, 150.0), free)
            .expect("same street");
        assert_eq!(way.edges, [east]);
        assert!((way.start - 40.0).abs() < 0.01 && (way.stop - 150.0).abs() < 0.01);
        assert!((time - 11.0).abs() < 0.01, "{time} s");
    }

    #[test]
    fn the_way_to_a_door_further_back_uses_the_other_lane() {
        let (graph, segment, _, west) = street();
        let free = |edge| graph.free_flow_time(edge);
        let (way, _) = way_between(&graph, door(segment, 150.0), door(segment, 40.0), free)
            .expect("same street");
        assert_eq!(way.edges, [west]);
    }

    #[test]
    fn a_way_across_town_is_as_quick_as_the_route_between_its_ends() {
        let graph = maps::demo();
        let free = |edge| graph.free_flow_time(edge);
        let segment_of = |from: NodeId, to: NodeId| {
            let edge = graph
                .out_edges(from)
                .iter()
                .find(|&&edge| graph.edge(edge).to == to)
                .expect("neighbours");
            graph.edge(*edge).segment
        };
        // Half-way along a street in the north-west and one in the south-east.
        let from = door(
            segment_of(maps::demo_node(1, 1), maps::demo_node(2, 1)),
            75.0,
        );
        let to = door(
            segment_of(maps::demo_node(4, 4), maps::demo_node(4, 3)),
            75.0,
        );
        let (way, time) = way_between(&graph, from, to, free).expect("the town is connected");

        assert!(way.edges.len() >= 2);
        for pair in way.edges.windows(2) {
            assert_eq!(graph.edge(pair[0]).to, graph.edge(pair[1]).from);
        }
        assert!((way.time(&graph, free) - time).abs() < 1e-3);
        // Three blocks east and two and a half south, less the half blocks at
        // either end, on streets of 150 m at 30 km/h.
        let block = 150.0 / maps::DEMO_STREET_SPEED;
        assert!((time - 5.0 * block).abs() < 0.5, "{time} s");
        assert_eq!(way_along(&graph, from, to, &way.edges), Some(way));
    }

    #[test]
    fn there_is_no_way_between_roads_that_do_not_meet() {
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = [(0.0, 0.0), (100.0, 0.0), (0.0, 50.0), (100.0, 50.0)]
            .iter()
            .map(|&(x, y)| graph.add_node(x, y))
            .collect();
        let (near, _) = graph.add_road(nodes[0], nodes[1], 10.0);
        let (far, _) = graph.add_road(nodes[2], nodes[3], 10.0);
        let (near, far) = (graph.edge(near).segment, graph.edge(far).segment);
        let free = |edge| graph.free_flow_time(edge);
        assert_eq!(
            way_between(&graph, door(near, 50.0), door(far, 50.0), free),
            None
        );

        graph.remove_segment(far);
        let free = |edge| graph.free_flow_time(edge);
        assert_eq!(
            way_between(&graph, door(near, 20.0), door(far, 50.0), free),
            None
        );
        assert_eq!(
            way_along(&graph, door(near, 20.0), door(far, 50.0), &[]),
            None
        );
    }

    #[test]
    #[expect(
        clippy::needless_range_loop,
        reason = "Floyd-Warshall reads clearest with indices"
    )]
    fn matches_all_pairs_shortest_times_on_the_demo_map() {
        let graph = maps::demo();
        let count = graph.node_count();

        // Floyd-Warshall as an independent reference.
        let mut time = vec![vec![f32::INFINITY; count]; count];
        for node in 0..count {
            time[node][node] = 0.0;
        }
        for id in 0..graph.edge_count() as u32 {
            let edge = graph.edge(EdgeId(id));
            let cell = &mut time[edge.from.0 as usize][edge.to.0 as usize];
            *cell = cell.min(graph.free_flow_time(EdgeId(id)));
        }
        for via in 0..count {
            for from in 0..count {
                for to in 0..count {
                    let through = time[from][via] + time[via][to];
                    if through < time[from][to] {
                        time[from][to] = through;
                    }
                }
            }
        }

        for from in 0..count {
            for to in 0..count {
                let route = free_flow(&graph, NodeId(from as u32), NodeId(to as u32)).unwrap();
                let found: f32 = route.iter().map(|&edge| graph.free_flow_time(edge)).sum();
                let expected = time[from][to];
                assert!(
                    (found - expected).abs() <= 1e-3 * expected.max(1.0),
                    "{from} to {to}: found {found} s, shortest is {expected} s"
                );
            }
        }
    }
}
