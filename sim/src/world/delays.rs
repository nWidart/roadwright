//! Measure lane delays, traffic flow and time lost at junctions.

use super::{
    DELAY_HALF_LIFE, DT, FLOW_HALF_LIFE, JAM_SECONDS, LOSS_WORTH_SHOWING, MOST_OF_A_LANE, World,
};
use crate::graph::{EdgeId, NodeId};
use crate::vehicle::{Motion, Route, Trip, VehicleClass};

/// Seconds needed for the part of the movement already driven. A turn
/// belongs to the entry lane until the driver reaches the far side.
pub(super) fn free_seconds(
    graph: &crate::graph::Graph,
    edge: EdgeId,
    exit: Option<EdgeId>,
    class: VehicleClass,
    start: f32,
    pos: f32,
) -> f32 {
    let lane = graph.edge(edge);
    let speed = class.desired_speed(graph.segment(lane.segment));
    if pos > lane.lane_end()
        && let Some(turn) = exit.and_then(|next| graph.turn(edge, next))
    {
        let on_lane = (lane.lane_end() - start).max(0.);
        let on_turn = (pos - lane.lane_end()).min(turn.length);
        on_lane / speed + on_turn / speed.min(turn.speed * class.speed_factor())
    } else {
        (pos - start).max(0.) / speed
    }
}

impl World {
    /// Vehicles on this lane now, including those turning off early.
    pub fn lane_usage(&self, edge: EdgeId) -> usize {
        self.queues[edge.0 as usize].len()
    }

    /// Count each slow driver bound through the junction once, even when
    /// several light phases serve the same turn.
    pub fn waiting_at(&self, node: NodeId) -> usize {
        let mut count = 0;
        self.for_each_waiting(node, |_, _, _| count += 1);
        count
    }

    /// Visit each queued vehicle with its entry lane and intended exit.
    pub fn for_each_waiting(
        &self,
        node: NodeId,
        mut visit: impl FnMut(hecs::Entity, EdgeId, EdgeId),
    ) {
        let vehicles = self.entities.view::<(&Route, &Motion)>();
        for &entry in self.graph.in_edges(node) {
            for &id in &self.queues[entry.0 as usize] {
                let (route, motion) = vehicles.get(id).expect("queued vehicle exists");
                if motion.speed < 1.0
                    && let Some(exit) = route.next()
                {
                    visit(id, entry, exit);
                }
            }
        }
    }

    /// What vehicles that left a lane lost on it, less what has faded since
    /// the last of them, s.
    pub fn remembered_delay(&self, edge: EdgeId) -> f32 {
        self.delays[edge.0 as usize].at(self.tick, DELAY_HALF_LIFE)
    }

    /// How many vehicles lately drove out of the end of a lane, in vehicles
    /// a minute. Each one counts less as time goes, by half every
    /// `FLOW_HALF_LIFE`, so a steady stream reads as its rate and the count
    /// fades when the stream stops. Vehicles that pull in part way along
    /// the lane do not count.
    pub fn flow(&self, edge: EdgeId) -> f32 {
        // A stream of r vehicles a second adds up to r × half life / ln 2.
        let counted = self.flows[edge.0 as usize].at(self.tick, FLOW_HALF_LIFE);
        counted * std::f32::consts::LN_2 / FLOW_HALF_LIFE * 60.0
    }

    /// Share of travel time that goes to driving rather than waiting.
    /// No reading until a lane has seen traffic or someone is stuck.
    pub(crate) fn live_flow(&self) -> Option<f32> {
        let mut free = 0.;
        let mut waiting = 0.;
        let mut worst = JAM_SECONDS;

        for segment in self.graph.live_segments() {
            let road = self.graph.segment(segment);
            for edge in road.edges() {
                let lane = self.graph.edge(edge);
                let queue = &self.queues[edge.0 as usize];
                let flowing = self.flow(edge) > 0.01;
                if !flowing && queue.is_empty() {
                    continue;
                }
                let delay = self.delay(edge);
                if !flowing && delay <= JAM_SECONDS {
                    continue;
                }
                // Recorded delays include starting from rest and braking
                // for a compulsory turn. Allow for both here without
                // changing the costs drivers use to choose their routes.
                let limit = lane.speed_limit;
                let accel = self.params.max_accel;
                let turn = self
                    .graph
                    .turns(edge)
                    .iter()
                    .map(|t| t.speed)
                    .fold(0., f32::max);
                let exit = limit.min(turn).min((2. * accel * lane.length).sqrt());
                let alone = super::free_flow::travel_time(lane.length, limit, 0., exit, accel);
                free += alone;
                waiting += (self.graph.free_flow_time(edge) + delay - alone).max(0.);
                worst = worst.max(delay);
            }
        }
        // Once a lane is jammed, twice the jam time means at most
        // half flow, however many other lanes are clear.
        (free > 0.).then(|| (free / (free + waiting)).min(JAM_SECONDS / worst))
    }

    /// How much time drivers lately lose at a node, s a minute: for each
    /// lane into it, what the vehicles that lately left the lane lost on it
    /// times how many leave it. Both are smoothed, so the figure does not
    /// swing with each change of the lights. A vehicle stuck in a jam on
    /// the lane, one that has lost more than those before it and more than
    /// `JAM_SECONDS`, loses a minute every minute, so a lane that nothing
    /// gets out of counts at least that for each of them. It is worked
    /// out when asked, from what the world keeps per lane.
    pub fn time_lost(&self, node: NodeId) -> f32 {
        self.graph
            .in_edges(node)
            .iter()
            .map(|&edge| {
                let usual = self.remembered_delay(edge);
                let stuck = usual.max(JAM_SECONDS);
                let held_up = self.lost_on(edge).filter(|&lost| lost > stuck).count();
                (usual * self.flow(edge)).max(60.0 * held_up as f32)
            })
            .sum()
    }

    fn junction_losses(&self) -> impl Iterator<Item = (NodeId, f32)> + '_ {
        self.graph
            .live_nodes()
            .filter(|&node| self.graph.is_junction(node))
            .map(|node| (node, self.time_lost(node)))
    }

    /// The level goal counts losses too small to label on the map.
    pub(crate) fn worst_junction(&self) -> Option<(NodeId, f32)> {
        self.junction_losses().min_by(|a, b| b.1.total_cmp(&a.1))
    }

    /// The junctions where drivers lose the most time, worst first, with the
    /// time lost at each (see `time_lost`), at most `count` of them. A
    /// junction is a node where three or more roads meet, and one that
    /// loses little is left out.
    pub fn worst_junctions(&self, count: usize) -> Vec<(NodeId, f32)> {
        let mut worst: Vec<(NodeId, f32)> = self
            .junction_losses()
            .filter(|&(_, lost)| lost >= LOSS_WORTH_SHOWING)
            .collect();
        worst.sort_by(|a, b| b.1.total_cmp(&a.1));
        worst.truncate(count);
        worst
    }

    /// How much time traffic is losing on a lane now, beyond driving it at
    /// the vehicle’s free road speed, s. It follows the vehicles that lately drove the
    /// lane from end to end, and fades when none do. A vehicle that is held up on the
    /// lane counts as soon as it has lost more than those before it, so a
    /// lane that nothing gets out of shows as slow too.
    pub fn delay(&self, edge: EdgeId) -> f32 {
        self.lost_on(edge)
            .fold(self.remembered_delay(edge), f32::max)
    }

    /// A growing queue can hold up the next driver before anyone has
    /// driven the whole lane. Count stopped vehicles and a share of each
    /// moving one. At a junction, count drivers bound for this exit too. Allow
    /// time for each to pull forward one place from rest. Use the larger
    /// of that estimate and the measured delay so the same wait counts once.
    pub(crate) fn routing_delay(&self, edge: EdgeId) -> f32 {
        let lane = self.graph.edge(edge);
        let mut waiting = 0.;
        for &id in &self.queues[edge.0 as usize] {
            let motion = self
                .entities
                .get::<&Motion>(id)
                .expect("queued vehicle exists");
            waiting += (1. - motion.speed / lane.speed_limit).max(0.);
        }
        let joining = self
            .graph
            .in_edges(lane.from)
            .iter()
            .flat_map(|entry| &self.queues[entry.0 as usize])
            .filter(|&&id| {
                self.entities
                    .get::<&Route>(id)
                    .expect("queued vehicle exists")
                    .next()
                    == Some(edge)
            })
            .count();
        if joining > 0 && self.graph.is_junction(lane.from) {
            waiting += joining as f32;
        }
        if waiting == 0. {
            return self.delay(edge);
        }
        let step = crate::idm::time_to_cover(
            super::VEHICLE_LENGTH + self.params.min_gap,
            0.,
            self.params.max_accel,
            lane.speed_limit,
        );
        self.delay(edge).max(waiting * step)
    }

    /// What each vehicle passing along a lane now has lost on it so far, s.
    fn lost_on(&self, edge: EdgeId) -> impl Iterator<Item = f32> + '_ {
        let lane = self.graph.edge(edge);
        self.queues[edge.0 as usize].iter().filter_map(move |&id| {
            let trip = self.entities.get::<&Trip>(id).ok()?;
            let route = self.entities.get::<&Route>(id).ok()?;
            // A partial trip is a poor estimate for the lane, but a
            // prolonged stop still needs to show up on the traffic map.
            let passing =
                trip.share >= MOST_OF_A_LANE && (route.stop.is_none() || route.next().is_some());
            let elapsed = (self.tick - trip.entered_tick) as f32 * DT;
            let motion = self.entities.get::<&Motion>(id).ok()?;
            let start = (1. - trip.share) * lane.length;
            let free = free_seconds(
                &self.graph,
                edge,
                route.next(),
                motion.class,
                start,
                motion.pos,
            );
            let lost = elapsed - free;
            if lost > JAM_SECONDS {
                Some(lost)
            } else {
                let speed = motion.class.desired_speed(self.graph.segment(lane.segment));
                passing.then_some(elapsed - free.max(trip.share * lane.length / speed))
            }
        })
    }
}
