//! Measure lane delays, traffic flow and time lost at junctions.

use super::{
    DELAY_HALF_LIFE, DT, FLOW_HALF_LIFE, JAM_SECONDS, LOSS_WORTH_SHOWING, MOST_OF_A_LANE, World,
};
use crate::graph::{EdgeId, NodeId};
use crate::vehicle::{Motion, Route, Trip};

impl World {
    /// Vehicles on this lane now, including those turning off early.
    pub fn lane_usage(&self, edge: EdgeId) -> usize {
        self.queues[edge.0 as usize].len()
    }

    /// Count each slow driver bound through the junction once, even when
    /// several light phases serve the same turn.
    pub fn waiting_at(&self, node: NodeId) -> usize {
        let vehicles = self.entities.view::<(&Route, &Motion)>();
        self.graph
            .in_edges(node)
            .iter()
            .flat_map(|edge| &self.queues[edge.0 as usize])
            .filter(|&&id| {
                let (route, motion) = vehicles.get(id).expect("queued vehicle exists");
                motion.speed < 1.0 && route.next().is_some()
            })
            .count()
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

    /// The junctions where drivers lose the most time, worst first, with the
    /// time lost at each (see `time_lost`), at most `count` of them. A
    /// junction is a node where three or more roads meet, and one that
    /// loses little is left out.
    pub fn worst_junctions(&self, count: usize) -> Vec<(NodeId, f32)> {
        let mut worst: Vec<(NodeId, f32)> = self
            .graph
            .live_nodes()
            .filter(|&node| self.graph.is_junction(node))
            .map(|node| (node, self.time_lost(node)))
            .filter(|&(_, lost)| lost >= LOSS_WORTH_SHOWING)
            .collect();
        worst.sort_by(|a, b| b.1.total_cmp(&a.1));
        worst.truncate(count);
        worst
    }

    /// How much time traffic is losing on a lane now, beyond driving it at
    /// its speed limit, s. It follows the vehicles that lately drove the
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
        let empty = self.graph.free_flow_time(edge);
        self.queues[edge.0 as usize].iter().filter_map(move |&id| {
            let trip = self.entities.get::<&Trip>(id).ok()?;
            let route = self.entities.get::<&Route>(id).ok()?;
            // One that pulled out part way along, or is pulling in, is
            // slow for reasons of its own.
            let passing =
                trip.share >= MOST_OF_A_LANE && (route.stop.is_none() || route.next().is_some());
            passing.then(|| (self.tick - trip.entered_tick) as f32 * DT - trip.share * empty)
        })
    }
}
