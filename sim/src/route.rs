//! Route search. The caller supplies the cost of each edge, so the same search
//! serves free-flow times and the times a driver believes in.
//!
//! Trips run from door to door. A *door* is a place part-way along a road,
//! where the drive of a building meets it, and a *way* is the lanes to drive
//! between two doors with where on the first to pull out and where on the
//! last to pull in.

mod access;
pub(crate) use access::Access;

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use glam::Vec2;

use crate::graph::{EdgeId, Graph, NodeId, SegmentId};

/// A* search for the cheapest route from `from` to `to`, as the edges to drive
/// in order. Returns `None` when `to` cannot be reached, and an empty route
/// when `from == to`.
///
/// A route names the outermost available lane on each road,
/// so the search looks at no more edges for a wide road than a narrow one. It
/// goes from one road to the next only where a lane of the one turns into
/// the other, so it keeps to the arrows painted on the lanes.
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
    Search::default().search(graph, None, from, to, None, cost)
}

/// The cheapest route on to `to` for a driver at the end of the road of
/// `after`, by the turns from that road. See `shortest_route`.
pub fn route_on(
    graph: &Graph,
    after: EdgeId,
    to: NodeId,
    cost: impl Fn(EdgeId) -> f32,
) -> Option<Vec<EdgeId>> {
    Search::default().on(graph, after, to, cost)
}

/// The cheapest roads between the end of the road of `first` and the start
/// of the road of `last`, by the turns from one road to the next. See
/// `shortest_route`.
pub fn route_between(
    graph: &Graph,
    first: EdgeId,
    last: EdgeId,
    cost: impl Fn(EdgeId) -> f32,
) -> Option<Vec<EdgeId>> {
    Search::default().between_edges(graph, first, last, cost)
}

/// Working space shared by the searches for the two ends of a trip.
/// Only the arrays and heap keep their storage between searches.
#[derive(Default)]
pub(crate) struct Search {
    bus: bool,
    best: Vec<f32>,
    came_by: Vec<Option<EdgeId>>,
    open: BinaryHeap<Open>,
}

impl Search {
    pub(crate) fn new(bus: bool) -> Self {
        Self {
            bus,
            ..Self::default()
        }
    }

    pub(crate) fn on(
        &mut self,
        graph: &Graph,
        after: EdgeId,
        to: NodeId,
        cost: impl Fn(EdgeId) -> f32,
    ) -> Option<Vec<EdgeId>> {
        self.search(graph, Some(after), graph.edge(after).to, to, None, cost)
    }

    pub(crate) fn between_edges(
        &mut self,
        graph: &Graph,
        first: EdgeId,
        last: EdgeId,
        cost: impl Fn(EdgeId) -> f32,
    ) -> Option<Vec<EdgeId>> {
        let (from, to) = (graph.edge(first).to, graph.edge(last).from);
        self.search(graph, Some(first), from, to, Some(last), cost)
    }

    /// The search behind the three above: from `from`, or from the end of
    /// `after` by its turns, to `to`, and from there on into `then` by a turn.
    fn search(
        &mut self,
        graph: &Graph,
        after: Option<EdgeId>,
        from: NodeId,
        to: NodeId,
        then: Option<EdgeId>,
        cost: impl Fn(EdgeId) -> f32,
    ) -> Option<Vec<EdgeId>> {
        let bus = self.bus;
        let turns_into = |edge: Option<EdgeId>, next: Option<EdgeId>| match (edge, next) {
            (Some(edge), Some(next)) => graph.leads_for(edge, next, bus),
            _ => true,
        };
        if from == to && turns_into(after, then) {
            return Some(Vec::new());
        }
        let estimate = |node: NodeId| graph.least_time(node, to);

        // The cheapest way found to the end of each road, and the road before.
        let Self {
            best,
            came_by,
            open,
            ..
        } = self;
        best.clear();
        best.resize(graph.edge_count(), f32::INFINITY);
        // Each edge gets a predecessor before it goes on the heap.
        came_by.resize(graph.edge_count(), None);
        open.clear();
        let roads_out = |node: NodeId, before: Option<EdgeId>| {
            (graph.out_edges(node).iter())
                .copied()
                .filter(move |&edge| graph.edge(edge).lane == 0 && turns_into(before, Some(edge)))
                .map(move |edge| if bus { edge } else { graph.general_lane(edge) })
        };
        let (mut node, mut before, mut so_far) = (from, None, 0.);
        loop {
            for edge in roads_out(node, before.or(after)) {
                let cost = so_far + cost(edge);
                if cost < best[edge.0 as usize] {
                    best[edge.0 as usize] = cost;
                    came_by[edge.0 as usize] = before;
                    let estimate = cost + estimate(graph.edge(edge).to);
                    open.push(Open {
                        estimate,
                        cost,
                        edge,
                    });
                }
            }
            let edge = loop {
                let item = open.pop()?;
                if item.cost <= best[item.edge.0 as usize] {
                    so_far = item.cost;
                    break item.edge;
                }
            };
            node = graph.edge(edge).to;
            before = Some(edge);
            if node == to && turns_into(Some(edge), then) {
                let mut route = vec![edge];
                while let Some(before) = came_by[route[route.len() - 1].0 as usize] {
                    route.push(before);
                }
                route.reverse();
                return Some(route);
            }
        }
    }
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

    /// Where the way runs, as a line from where the trip starts to where
    /// it ends. The way names the lane by the kerb of each road, and not
    /// every turn can be made from that one: the line leaves each road by
    /// the lane nearest the one it came in by that leads on to the next,
    /// and moves over to it half-way along.
    pub fn line(&self, graph: &Graph) -> Vec<Vec2> {
        self.line_for(graph, false, |p, _, _| p)
    }

    // Keep the source lane with each point until the caller has sampled
    // its height. A crossing road may share the same ground coordinates.
    pub(crate) fn line_for<T>(
        &self,
        graph: &Graph,
        bus: bool,
        point: impl Fn(Vec2, EdgeId, bool) -> T,
    ) -> Vec<T> {
        let mut line = Vec::new();
        // The lane that the road is driven onto, and where on it.
        let mut onto = (self.edges[0], self.start);
        for (leg, &kerb) in self.edges.iter().enumerate() {
            let (came_in, from) = onto;
            let beside = graph.lanes_beside(kerb);
            let place = |lane: EdgeId| {
                let found = beside.iter().position(|&other| other == lane);
                found.unwrap_or(0)
            };
            let turn = self.edges.get(leg + 1).map(|&next| {
                (beside.iter())
                    .filter(|&&lane| bus || !graph.bus_only(lane))
                    .filter_map(|&lane| Some((lane, graph.turns_for(lane, next, bus).next()?)))
                    .min_by_key(|&(lane, _)| place(lane).abs_diff(place(came_in)))
            });
            let (leaves, to) = match turn {
                None => (kerb, self.stop),
                Some(Some((lane, _))) => (lane, graph.edge(lane).lane_end()),
                // No lane leads on: the roads no longer make this way.
                Some(None) => break,
            };
            let (first, last) = (graph.edge(came_in), graph.edge(leaves));
            if came_in == leaves {
                line.extend(
                    first
                        .path
                        .stretch(from.min(to), to)
                        .into_iter()
                        .map(|p| point(p, came_in, false)),
                );
            } else {
                let (leave, join) = change_over((from, first.length), (to, last.length));
                line.extend(
                    first
                        .path
                        .stretch(from, leave)
                        .into_iter()
                        .map(|p| point(p, came_in, false)),
                );
                line.extend(
                    last.path
                        .stretch(join, to)
                        .into_iter()
                        .map(|p| point(p, leaves, false)),
                );
            }
            if let Some(Some((_, turn))) = turn {
                line.extend(
                    turn.path
                        .stretch(0.0, turn.length)
                        .into_iter()
                        .map(|p| point(p, leaves, true)),
                );
                onto = (turn.exit, graph.edge(turn.exit).lane_start());
            }
        }
        line
    }
}

/// Where a line that changes lane on a road leaves the lane it is on and
/// where it joins the other, in metres along each: the same share of the
/// way along both, half-way between where it is `from` on the first lane
/// and where it is going `to` on the other, each given with the length of
/// its lane. It never runs back along a lane: on a tight bend the lanes
/// differ in length, and `from` can be a greater share of its lane than
/// `to` is of the other. Then the line steps straight across.
fn change_over((from, first): (f32, f32), (to, last): (f32, f32)) -> (f32, f32) {
    let half_way = (from / first + to / last) / 2.0;
    ((half_way * first).max(from), (half_way * last).min(to))
}

/// All lanes reachable after at least one turn from a street. Built for
/// one survey only. Starting halfway along a lane is handled separately.
pub(crate) struct Reach(Vec<bool>);

impl Reach {
    pub fn from(graph: &Graph, street: SegmentId) -> Self {
        let mut reached = vec![false; graph.edge_count()];
        let mut stack: Vec<_> = graph.segment(street).ways().collect();
        while let Some(edge) = stack.pop() {
            for &next in graph.out_edges(graph.edge(edge).to) {
                let seen = &mut reached[next.0 as usize];
                if !*seen && graph.edge(next).lane == 0 && graph.leads_to(edge, next) {
                    *seen = true;
                    stack.push(next);
                }
            }
        }
        Self(reached)
    }

    pub fn allows(&self, graph: &Graph, from: Door, to: Door) -> bool {
        graph.segment_is_live(to.segment)
            && graph.segment(to.segment).ways().any(|lane| {
                self.0[lane.0 as usize]
                    || (from.segment == to.segment
                        && to.on(graph, lane) >= from.on(graph, lane) + SHORTEST_DRIVE)
            })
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
    Search::default().between(graph, from, to, cost)
}

impl Search {
    pub(crate) fn between(
        &mut self,
        graph: &Graph,
        from: Door,
        to: Door,
        cost: impl Fn(EdgeId) -> f32,
    ) -> Option<(Way, f32)> {
        if !graph.segment_is_live(from.segment) || !graph.segment_is_live(to.segment) {
            return None;
        }
        let mut best: Option<(Way, f32)> = None;
        let bus = self.bus;
        let lane = |id| if bus { id } else { graph.general_lane(id) };
        for first in graph.segment(from.segment).ways().map(lane) {
            for last in graph.segment(to.segment).ways().map(lane) {
                let (start, stop) = (from.on(graph, first), to.on(graph, last));
                let edges = if first == last && stop >= start + SHORTEST_DRIVE {
                    vec![first]
                } else {
                    let Some(between) = self.between_edges(graph, first, last, &cost) else {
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
}

/// Buses favour reserved lanes over a similar length in mixed traffic.
/// Charge a small allowance for queues only when comparing routes.
/// Actual travel and arrival estimates use the lanes' measured times.
pub(crate) fn bus_way(graph: &Graph, from: Door, to: Door) -> Option<Way> {
    Search::new(true)
        .between(graph, from, to, |id| {
            graph.free_flow_time(id) * if graph.bus_only(id) { 1. } else { 1.1 }
        })
        .map(|(way, _)| way)
}

/// The way from one door to another along `edges`, if those lanes are all
/// still there and each still leads to the next.
pub fn way_along(graph: &Graph, from: Door, to: Door, edges: &[EdgeId]) -> Option<Way> {
    let (&first, &last) = (edges.first()?, edges.last()?);
    let intact = edges
        .iter()
        .all(|&edge| graph.edge_is_live(edge) && !graph.bus_only(edge))
        && edges
            .windows(2)
            .all(|pair| graph.leads_to(pair[0], pair[1]))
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

/// Heap entry: the end of a road. Ordered so the lowest estimate pops first;
/// the edge id breaks ties so the search is deterministic.
struct Open {
    estimate: f32,
    cost: f32,
    edge: EdgeId,
}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .estimate
            .total_cmp(&self.estimate)
            .then_with(|| other.edge.cmp(&self.edge))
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
    fn door_access_matches_routing_after_turn_edits() {
        let mut roads = crate::testing::crossroads([14.0; 4]);
        for links in [None, Some(Default::default()), None] {
            let node = roads.graph.edge(roads.into[0]).to;
            roads.graph.set_connections(node, links);
            let graph = &roads.graph;
            for a in graph.live_segments() {
                let reach = Reach::from(graph, a);
                for b in graph.live_segments() {
                    let (from, to) = (door(a, 35.0), door(b, 25.0));
                    assert_eq!(
                        reach.allows(graph, from, to),
                        way_between(graph, from, to, |e| graph.free_flow_time(e)).is_some()
                    );
                }
            }
        }
    }

    #[test]
    fn respects_one_way_edges() {
        let (graph, [a, b, _], _) = detour();
        assert_eq!(free_flow(&graph, b, a), None);
    }

    #[test]
    fn a_turn_no_lane_is_painted_for_is_driven_round() {
        let mut roads = crate::testing::crossroads([14.0; 4]);
        let (west, north) = (crate::testing::WEST, crate::testing::NORTH);
        let start = roads.graph.edge(roads.into[west]).from;
        let end = roads.graph.edge(roads.out[north]).to;
        let direct = free_flow(&roads.graph, start, end).unwrap();
        assert_eq!(direct, roads.route(west, north));

        // No left turn from the west: round by another arm and back.
        let arrows = crate::lanes::Arrows::AHEAD | crate::lanes::Arrows::RIGHT;
        roads.graph.set_arrows(roads.into[west], Some(arrows));
        let graph = &roads.graph;
        let round = free_flow(graph, start, end).unwrap();
        assert!(round.len() > 2, "{round:?}");
        assert!(
            round
                .windows(2)
                .all(|pair| graph.leads_to(pair[0], pair[1]))
        );
        // A way remembered from before is no good now.
        let road = |edge: EdgeId| graph.edge(edge).segment;
        let (from, to) = (door(road(direct[0]), 100.0), door(road(direct[1]), 100.0));
        assert_eq!(way_along(graph, from, to, &direct), None);
        let (way, _) = way_between(graph, from, to, |edge| graph.free_flow_time(edge)).unwrap();
        assert!(way.edges.len() > 2);
    }

    #[test]
    fn the_line_of_a_way_runs_on_through_a_turn_that_the_kerb_lane_cannot_make() {
        use crate::testing::{NORTH, SOUTH, WEST};
        let (graph, arms) = crate::testing::wide_crossroads(120.0);
        let road = |edge: EdgeId| graph.edge(edge).segment;
        // In from the west by the kerb, and out by each of the side arms.
        let into = arms[WEST].0[0];
        let mut from_the_middle = 0;
        for side in [SOUTH, NORTH] {
            let out = arms[side].1[0];
            let (from, to) = (door(road(into), 40.0), door(road(out), 40.0));
            let way = way_along(&graph, from, to, &[into, out]).unwrap();
            from_the_middle += usize::from(graph.turn_into(into, out).is_none());

            let line = way.line(&graph);
            assert_eq!(line[0], graph.lane_point(into, way.start));
            assert_eq!(line[line.len() - 1], graph.lane_point(out, way.stop));
            // About as long as the lanes of the way: it leaves no road
            // out and crosses none twice.
            let driven = way.time(&graph, |lane| graph.edge(lane).length);
            let pieces = line.windows(2);
            let length: f32 = pieces.map(|pair| pair[0].distance(pair[1])).sum();
            assert!((0.9 * driven..1.1 * driven).contains(&length), "{length}");
        }
        // One of the two turns is made from the lane next to the middle.
        assert_eq!(from_the_middle, 1);
    }

    #[test]
    fn a_change_of_lane_never_runs_back_along_a_lane() {
        // Half-way between the two places, as a share of each lane.
        assert_eq!(change_over((20.0, 100.0), (80.0, 100.0)), (50.0, 50.0));
        assert_eq!(change_over((20.0, 100.0), (160.0, 200.0)), (50.0, 100.0));
        // From near the end of a long outside lane to the end of a short
        // inside one: half-way is behind the start and past the end, so
        // the line steps across where it is.
        assert_eq!(change_over((95.0, 100.0), (72.0, 80.0)), (95.0, 72.0));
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
