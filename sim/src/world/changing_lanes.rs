//! Choose a gap, merge or let another driver in.

use super::routing::{reach, settle_next};
use super::{
    CRAWL, DT, LET_IN, LET_OUT_REACH, LOOKAHEAD, PLAN_AHEAD, ROOM_TO_CHANGE, RoadCode, Traffic,
    Vehicle, fits, room_to_slow,
};
use crate::catalogue::Area;
use crate::graph::EdgeId;
use crate::idm::Leader;
use crate::mobil::{Accels, Change, Urge};
use crate::vehicle::{Motion, Route, VehicleClass};
use crate::{lanes, mobil};
use hecs::Entity;

impl Traffic<'_> {
    /// Whether a driver on `route` at `pos` along their lane is past the
    /// start of a solid line between it and the lane they would move over
    /// to, so that they can no longer move over (art. 72.2).
    pub(super) fn past_the_solid_line(&self, route: &Route, pos: f32) -> bool {
        let lane = route.edge();
        // Far from the end, before working out which way they move over.
        self.graph.edge(lane).lane_end() - pos < lanes::SOLID_LINE
            && (self.way_over(route, lane))
                .and_then(|way| self.graph.lane_beside(lane, way))
                .is_some_and(|other| lanes::parted(self.graph, lane, other, pos))
    }

    /// The lane beside that the driver at `place` in the queue of `edge`
    /// moves into at the end of this step, if any.
    pub(super) fn lane_change(
        &self,
        edge_id: EdgeId,
        place: usize,
        desired: f32,
    ) -> Option<EdgeId> {
        let beside = self.graph.lanes_beside(edge_id);
        if beside.len() < 2 {
            return None;
        }
        let queue = &self.queues[edge_id.0 as usize];
        let me = self.get(queue[place]);
        let edge = self.graph.edge(edge_id);
        let pos = me.motion.pos;
        // Not while still coming out of a junction or about to go into one,
        // nor while still moving over after the last change.
        let room_to_slow = room_to_slow(me.motion.speed);
        let before_the_end = edge.lane_end() - room_to_slow;
        let length = me.motion.length();
        let on_the_lane = pos >= edge.lane_start() + length && pos <= before_the_end;
        if !on_the_lane || me.motion.shift != 0.0 {
            return None;
        }
        // To the left in one step and to the right in the next.
        let step: i32 = if self.tick.is_multiple_of(2) { 1 } else { -1 };
        let lane = self.graph.lane_beside(edge_id, step)?;
        if !me.route.bus && self.graph.bus_only(lane) {
            return None;
        }
        let to_end = match (me.route.next(), me.route.stop) {
            (None, Some(stop)) => stop - pos,
            _ => edge.lane_end() - pos,
        };
        let target = self.graph.edge(lane);
        let at = self.graph.across(edge_id, lane, pos);
        let area = self.graph.area_of(edge_id);
        let urge = match self.way_over(me.route, edge_id) {
            Some(way) if way == step => {
                if self.zip_waits(edge_id, lane, at, to_end) {
                    Urge::Stay
                } else {
                    Urge::Must
                }
            }
            Some(_) => Urge::Stay,
            None if self.graph.bus_only(edge_id) && me.route.bus => Urge::Stay,
            None => {
                // Leave room early enough for a stopped driver to get up
                // to speed. Stay in lane if moving over would cost our turn.
                let make_room = area == Area::Motorway
                    && to_end < LOOKAHEAD
                    && self.joining_from_right(me.route, lane, step);
                if (to_end < PLAN_AHEAD || make_room)
                    && reach(self.graph, me.route, lane) < reach(self.graph, me.route, edge_id)
                {
                    Urge::Stay
                } else if make_room {
                    Urge::MakeRoom
                } else {
                    Urge::Free
                }
            }
        };
        let outside_town = area.outside_town();
        let truck_out_too_far = match (self.code, area) {
            // The next code bars only the leftmost motorway lane, and
            // only from three lanes up (art. 24 §3).
            (RoadCode::Next, Area::Motorway) => {
                beside.len() >= 3 && target.lane as usize + 1 == beside.len()
            }
            // Today trucks keep to the two lanes on the right outside
            // town unless their way on is from further left (art. 21.3).
            _ => urge != Urge::Must && target.lane >= 2 && outside_town,
        };
        // Art. 72.2: nor across the solid line before a junction.
        if urge == Urge::Stay
            || (me.motion.class == VehicleClass::Truck && truck_out_too_far)
            || at < target.lane_start() + length
            || at > target.lane_end() - room_to_slow
            || lanes::parted(self.graph, edge_id, lane, pos)
        {
            return None;
        }

        // Who would be ahead and behind in the other lane, and in this one.
        let (_, new_leader, new_follower) = self.neighbours(lane, at);
        let new_follower = new_follower.or_else(|| self.coming_onto(lane));
        let old_leader = place
            .checked_sub(1)
            .map(|ahead| *self.get(queue[ahead]).motion);
        let old_follower = queue.get(place + 1).map(|&behind| *self.get(behind).motion);
        let (now, after) = (
            *me.motion,
            Motion {
                pos: at,
                ..*me.motion
            },
        );
        if !self.fits_between(lane, at, me.motion.class, new_leader, new_follower) {
            return None;
        }
        // Each driver's acceleration behind the one ahead of them, if any.
        let params = self.following(lane);
        let follow = |them: Motion, desired: f32, ahead: Option<Motion>| {
            let leader = ahead.map(|ahead| Leader {
                gap: ahead.pos
                    - ahead.length()
                    - them.pos
                    - self.extra_gap(lane, them.class, ahead.class),
                speed: ahead.speed,
            });
            them.acceleration(params, desired, leader)
        };
        let road = self.graph.segment(edge.segment);
        let follower = |them: Motion, leader_now, leader_after| {
            let desired = them.class.desired_speed(road);
            Accels {
                now: follow(them, desired, leader_now),
                after: follow(them, desired, leader_after),
            }
        };
        let change = Change {
            driver: Accels {
                now: follow(now, desired, old_leader),
                after: follow(after, desired, new_leader),
            },
            new_follower: new_follower.map(|them| {
                let mut accels = follower(them, new_leader, Some(after));
                // In a tight gap the model can ask even a stopped driver
                // to brake. They must not wait for each other forever.
                if urge == Urge::Must {
                    accels.after = accels.after.max(-them.speed / DT);
                }
                accels
            }),
            old_follower: old_follower.map(|them| follower(them, Some(now), old_leader)),
            to_the_right: step < 0,
            outside_town,
        };
        // Nor does a driver move into the room of one about to come onto the
        // lane through the junction at its start.
        if !mobil::changes(self.mobil, &change, urge) || self.takes_room(lane, at) {
            return None;
        }
        // The lane may look empty right up to a queue on the next road.
        // Check the turn the driver would actually take after moving over.
        if new_leader.is_none() && me.route.next().is_some() {
            let mut route = me.route.clone();
            route.edges[route.leg] = lane;
            settle_next(self.graph, &mut route);
            if let Some(ahead) = self.leader_beyond(&route, at) {
                let moved = Vehicle {
                    route: &route,
                    motion: &after,
                    ..me
                };
                let leader = self
                    .truck_leader(moved, ahead)
                    .unwrap_or_else(|| ahead.leader());
                if after.acceleration(params, desired, Some(leader)) < -self.mobil.safe_braking {
                    return None;
                }
            }
        }
        Some(lane)
    }

    /// A driver on a ramp is about to join the right of these two lanes.
    /// Both lanes must carry on, with only the right one feeding that exit.
    fn joining_from_right(&self, route: &Route, other: EdgeId, step: i32) -> bool {
        let graph = self.graph;
        let Some(next) = route.next().filter(|&e| graph.area_of(e) == Area::Motorway) else {
            return false;
        };
        let (right, left) = if step > 0 {
            (route.edge(), other)
        } else {
            (other, route.edge())
        };
        // Leave ambiguous lane choices to the driver's route.
        let mut turns = graph.turns_into(right, next);
        let Some(turn) = turns.next() else {
            return false;
        };
        if turns.next().is_some()
            || graph.turn(left, turn.exit).is_some()
            || graph.turn_into(left, next).is_none()
        {
            return false;
        }
        graph.in_edges(graph.edge(next).from).iter().any(|&entry| {
            if graph.area_of(entry) == Area::Motorway || graph.turn(entry, turn.exit).is_none() {
                return false;
            }
            self.queues[entry.0 as usize].front().is_some_and(|&id| {
                let car = self.get(id);
                car.route.next() == Some(turn.exit)
                    && graph.edge(entry).lane_end() - car.motion.pos < LET_IN
            })
        })
    }

    /// Moving between trucks must leave the required gap on both sides,
    /// even if everyone has stopped.
    pub(super) fn fits_between(
        &self,
        lane: EdgeId,
        at: f32,
        class: VehicleClass,
        ahead: Option<Motion>,
        behind: Option<Motion>,
    ) -> bool {
        let enough = |gap: f32, other: VehicleClass| {
            let extra = self.extra_gap(lane, class, other);
            extra == 0. || gap >= self.params.min_gap + extra
        };
        fits(ahead, at, class.length(), behind)
            && ahead.is_none_or(|car| enough(car.pos - car.length() - at, car.class))
            && behind.is_none_or(|car| enough(at - class.length() - car.pos, car.class))
    }

    /// Whether the driver behind a lane change or pull-out can follow
    /// without braking harder than is comfortable.
    pub(super) fn can_follow(
        &self,
        id: Entity,
        rear: f32,
        speed: f32,
        class: VehicleClass,
    ) -> bool {
        let them = self.get(id);
        // Even a full stop this step is comfortable for one barely moving.
        if them.motion.speed <= self.params.comfort_decel * DT {
            return true;
        }
        let leader = Leader {
            gap: rear
                - them.motion.pos
                - self.extra_gap(them.route.edge(), them.motion.class, class),
            speed,
        };
        them.motion.acceleration(
            self.following(them.route.edge()),
            self.pace(them.route, them.motion).desired,
            Some(leader),
        ) >= -self.params.comfort_decel
    }

    /// A driver ahead in a lane beside, or level with this one, who has to
    /// move into or across this lane before theirs ends, as one to follow, so
    /// as to leave them a gap to move into. Of two drivers level with each
    /// other, the one that came first lets the other in.
    pub(super) fn letting_in(&self, edge_id: EdgeId, id: Entity, me: Vehicle) -> Option<Leader> {
        if me.motion.pos > self.graph.edge(edge_id).lane_end() {
            return None;
        }
        [-1, 1]
            .into_iter()
            .filter_map(|step| Some((step, self.graph.lane_beside(edge_id, step)?)))
            .filter_map(|(step, lane)| {
                let at = self.graph.across(edge_id, lane, me.motion.pos);
                let queue = &self.queues[lane.0 as usize];
                let ahead = queue.partition_point(|&their_id| {
                    let pos = self.get(their_id).motion.pos;
                    pos > at || (pos == at && their_id < id)
                });
                let them = self.get(queue[ahead.checked_sub(1)?]);
                let to_end = if them.route.next().is_none() {
                    them.route.stop.unwrap_or(self.graph.edge(lane).lane_end())
                } else {
                    self.graph.edge(lane).lane_end()
                } - them.motion.pos;
                // One past the start of a solid line between the two lanes
                // can no longer move over.
                if to_end >= LET_IN
                    || lanes::parted(self.graph, lane, edge_id, them.motion.pos)
                    || self.way_over(them.route, lane) != Some(-step)
                {
                    return None;
                }
                // Art. 12bis: in slow traffic, they are let in only just
                // before the end of a lane that narrows, one by one.
                if self.zip_waits(lane, edge_id, me.motion.pos, to_end) {
                    return None;
                }
                let gap = self.graph.across(lane, edge_id, them.motion.pos)
                    - them.motion.length()
                    - me.motion.pos;
                // One who has come to a stand too close to leave room goes
                // on, and the one behind lets them in instead.
                let too_close = gap < ROOM_TO_CHANGE && me.motion.speed < CRAWL;
                (!too_close).then_some(Leader {
                    gap,
                    speed: them.motion.speed,
                })
            })
            .min_by(|a, b| a.gap.total_cmp(&b.gap))
    }

    /// The nearest driver we can let out. If the vehicle ahead stands
    /// over their spot, holding back would only block the lane.
    pub(super) fn letting_out(&self, edge_id: EdgeId, place: usize, me: Vehicle) -> Option<Leader> {
        if self.waiting.is_empty()
            || me.motion.pos - me.motion.length() < self.graph.edge(edge_id).lane_start()
        {
            return None;
        }
        let mut here = self
            .waiting
            .iter()
            .filter(|waiting| waiting.edge == edge_id && waiting.until > self.tick)
            .peekable();
        here.peek()?;
        let queue = &self.queues[edge_id.0 as usize];
        let ahead = place
            .checked_sub(1)
            .map(|ahead| self.get(queue[ahead]).motion);
        let stopping = me.motion.speed.powi(2) / (2.0 * self.params.comfort_decel);
        here.filter(|waiting| {
            ahead.is_none_or(|ahead| {
                ahead.speed > 0.
                    || ahead.pos - ahead.length()
                        >= waiting.pos
                            + self.params.min_gap
                            + self.extra_gap(edge_id, waiting.class, ahead.class)
            })
        })
        .filter_map(|waiting| {
            // Leave room for the whole vehicle plus a metre to spare.
            // If it cannot fit, keep moving so the next driver can let it out.
            let extra = self.extra_gap(edge_id, me.motion.class, waiting.class);
            let gap = waiting.pos - waiting.class.length() - extra - 1. - me.motion.pos;
            (gap > self.params.min_gap - 1. + stopping && gap < LET_OUT_REACH)
                .then_some(Leader { gap, speed: 0. })
        })
        .min_by(|a, b| a.gap.total_cmp(&b.gap))
    }

    /// The nearest vehicle on its way onto `lane` through the junction at
    /// its start, as if it were already on the lane.
    fn coming_onto(&self, lane: EdgeId) -> Option<Motion> {
        let start = self.graph.edge(lane).lane_start();
        let node = self.graph.edge(lane).from;
        self.graph
            .in_edges(node)
            .iter()
            .filter_map(|&entry| {
                self.graph.turn(entry, lane)?;
                let queue = &self.queues[entry.0 as usize];
                let first = queue
                    .iter()
                    .map(|&id| self.get(id))
                    .find(|vehicle| vehicle.route.next() == Some(lane))?;
                let to_go = self.end_of_leg(first.route) - first.motion.pos;
                Some(Motion {
                    pos: start - to_go,
                    ..*first.motion
                })
            })
            .max_by(|a, b| a.pos.total_cmp(&b.pos))
    }
}
