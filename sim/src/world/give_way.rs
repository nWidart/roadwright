//! Decide who waits at a junction and whether there is room to leave.

use super::{
    AT_THE_LINE, Approaching, CRAWL, Crossing, DT, HARD_BRAKING, HOLDERS_WITHIN, Holders,
    LEAST_WAY_IN, LET_GO_AFTER, MERGE_CLEARANCE, ON_THEIR_WAY, SAFETY_TIME, STILL_ROLLING,
    STOP_FOR_LIGHTS, SURE_TO_CLOSE_UP, Traffic, VEHICLE_LENGTH, Vehicle, WAITING_CLEARANCE,
    cannot_stop, green_rank, lanes_ahead,
};
use crate::controls::{Sign, Signal};
use crate::graph::{EdgeId, NodeId, Turn};
use crate::junction;
use crate::junction::Movement;
use crate::lanes::{self, Turning};
use crate::vehicle::{Hold, Route, VehicleClass};
use hecs::Entity;
use std::cell::OnceCell;
use std::ops::ControlFlow;

/// How close to the line a driver goes on if the other driver still
/// has no room even if the moving traffic ahead closes up.
const GO_ON_WITHIN: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Approach {
    Go,
    Slow,
    Wait,
}

/// Drivers stop for amber if they can brake comfortably, and for red
/// if they can stop at all. Those waiting for them use the same test.
fn stops_for_lights(signal: Option<Signal>, speed: f32, to_line: f32) -> bool {
    match signal {
        Some(Signal::Red) => !cannot_stop(speed, to_line, HARD_BRAKING),
        Some(Signal::Amber) => !cannot_stop(speed, to_line, STOP_FOR_LIGHTS),
        _ => false,
    }
}

/// Only storage is reused. Each search starts with empty lists and
/// inspects the live lanes, even when another search calls it.
#[derive(Default)]
pub(super) struct ApproachSpace {
    pending: Vec<(EdgeId, f32, f32)>,
    visited: Vec<EdgeId>,
}

impl Approaching<'_> {
    fn standing_at_line(&self) -> bool {
        self.vehicle.give_way.hold.holds_back()
            && self.vehicle.motion.speed < CRAWL
            && self.to_line < AT_THE_LINE
    }
}

impl Traffic<'_> {
    fn town_street(&self, lane: EdgeId) -> bool {
        let road = self.graph.edge(lane).segment;
        !self.graph.area_of(lane).outside_town()
            && !self.graph.is_ramp(road)
            && !crate::roundabout::is_ring(self.graph, road)
    }

    /// What the first driver on a lane does at the junction. To measure
    /// the effect of letting a fast driver go first, `except` names one
    /// driver who gets no such exception.
    pub(super) fn approach(&self, id: Entity, me: Vehicle, except: Option<Entity>) -> Approach {
        let Some(exit) = me.route.next() else {
            return Approach::Go;
        };
        let movement = Movement {
            entry: me.route.edge(),
            exit,
        };
        let Some(turn) = self.graph.turn(movement.entry, exit) else {
            return Approach::Go;
        };
        let edge = self.graph.edge(movement.entry);
        let to_junction = edge.lane_end() - me.motion.pos;
        let speed = me.motion.speed;
        let lights = self.lights.get(&edge.to);
        let signal = lights.map(|lights| lights.signal(movement));
        if stops_for_lights(signal, speed, to_junction) {
            return Approach::Wait;
        }
        if cannot_stop(speed, to_junction, HARD_BRAKING) {
            // One who creeps up to the line, when room ahead has just gone,
            // is stopped dead there rather than stand in the junction: they
            // could stop with hard braking within a step's drive past it.
            let creeps = !cannot_stop(speed, to_junction + speed * DT, HARD_BRAKING);
            return if creeps && !self.room_to_leave(movement.entry, exit, CRAWL, None) {
                Approach::Wait
            } else {
                Approach::Go
            };
        }
        if !me.give_way.stopped
            && self.controls.sign(self.graph, edge.to, edge.segment) == Some(Sign::Stop)
        {
            return Approach::Wait;
        }
        // One who can still stop comfortably goes only into room that will
        // not go before they are through. One who has come on too far for
        // that goes on into the room there is.
        let comfort = self.params.comfort_decel;
        let i_came_on = !me.give_way.hold.holds_back() && cannot_stop(speed, to_junction, comfort);
        let closing = if i_came_on { CRAWL } else { SURE_TO_CLOSE_UP };
        if !self.room_to_leave(movement.entry, exit, closing, None) {
            return Approach::Wait;
        }
        // A short turn can end under the back of a car that has just
        // reached our exit. Hold at the line until there is room to follow.
        if self.rear_of_last(exit).is_some_and(|rear| {
            to_junction + turn.length + rear - self.graph.edge(exit).lane_start()
                < self.params.min_gap
        }) {
            return Approach::Wait;
        }
        let arrive_in = self.time_to_cover(to_junction, speed, edge.speed_limit);
        if self.junction_occupied(movement, arrive_in, None) {
            return Approach::Wait;
        }

        let clear = self.clear_times(me, turn, arrive_in, turn.length);
        let my_right_of_way = self.controls.right_of_way(self.graph, movement);
        // Worked out only when two who hold back meet, and then only once.
        let holders = OnceCell::new();
        let holders =
            || holders.get_or_init(|| self.holders(edge.to, my_right_of_way, green_rank(signal)));
        let mut approach = Approach::Go;
        let waits = self.approaching(edge.to, clear.0.max(clear.1), |other| {
            let Some(theirs) = self.comes_in_time(&other, movement, clear) else {
                return false;
            };
            // Those who stop for their light are not going; a better green
            // than theirs goes first.
            let their_signal = lights.map(|lights| lights.signal(theirs));
            let (motion, to_line) = (other.vehicle.motion, other.to_line);
            if stops_for_lights(their_signal, motion.speed, to_line) {
                return false;
            }
            let (mine, their) = (green_rank(signal), green_rank(their_signal));
            // Between one who holds back and one who has come on too
            // far to stop comfortably for the line, the one coming on
            // goes first, whoever has the right of way, unless a sign or
            // a U-turn (art. 12.4) tells them to give way to the other.
            let they_hold_back = other.vehicle.give_way.hold.holds_back();
            let they_came_on = !they_hold_back && cannot_stop(motion.speed, to_line, comfort);
            let their_right_of_way = self.controls.right_of_way(self.graph, theirs);
            // One waiting for room cannot go yet. Where the rules would
            // give them priority, slow in case room opens. If their queue
            // is moving enough to make room by closing up, keep slowing
            // until a car length from the line. They may go any moment.
            if self.waits_for_room(&other, theirs.exit) {
                if lights.is_none()
                    && !i_came_on
                    && to_junction > VEHICLE_LENGTH
                    && my_right_of_way == their_right_of_way
                    && junction::gives_way(self.graph, movement, theirs)
                    && (to_junction > GO_ON_WITHIN
                        || self.room_to_leave(other.edge, theirs.exit, CRAWL, None))
                {
                    approach = Approach::Slow;
                }
                return false;
            }
            if my_right_of_way != their_right_of_way {
                my_right_of_way < their_right_of_way
            } else if me.give_way.hold.holds_back() && they_came_on && except != Some(other.id) {
                true
            } else if i_came_on && they_hold_back {
                false
            } else if mine != their {
                mine < their
            } else if lights.is_none()
                && to_junction > VEHICLE_LENGTH
                && me.turn_in_line().is_none()
                && let Some(since) = other.vehicle.give_way.waiting_since
                && other.standing_at_line()
                && self.joining_same_street(movement, theirs)
            {
                // A steady stream turning right may never have to stop.
                // While we can still brake comfortably, offer the same
                // gap as one already slowing for the line. The other
                // driver still waits until we actually hold back.
                self.by_rules((movement, STILL_ROLLING), (theirs, since))
            } else {
                let us = (id, me, movement);
                self.gives_way_to(us, (other.id, other.vehicle, theirs), holders)
            }
        });
        if waits { Approach::Wait } else { approach }
    }

    /// A right turn onto the same town street as the waiting driver.
    fn joining_same_street(&self, movement: Movement, other: Movement) -> bool {
        movement.exit == other.exit
            && lanes::turning(self.graph, movement.entry, movement.exit) == Turning::Right
            && self.town_street(movement.entry)
            && self.town_street(other.entry)
            && self.town_street(movement.exit)
    }

    /// Count an entry only if a driver holding back would have been free
    /// to go without the exception for this one approaching too fast.
    #[cfg(test)]
    pub(super) fn takes_priority(&self, id: Entity, me: Vehicle) -> bool {
        let entry = me.route.edge();
        let Some(exit) = me.route.next() else {
            return false;
        };
        let movement = Movement { entry, exit };
        let edge = self.graph.edge(entry);
        let turn = self.graph.turn(entry, exit).unwrap();
        let arrives = self.time_to_cover(
            edge.lane_end() - me.motion.pos,
            me.motion.speed,
            edge.speed_limit,
        );
        let clear = self.clear_times(me, turn, arrives, turn.length);
        self.approaching(edge.to, clear.0.max(clear.1), |other| {
            let Some(theirs) = self.comes_in_time(&other, movement, clear) else {
                return false;
            };
            other.vehicle.give_way.hold.holds_back()
                && self.controls.gives_way(self.graph, movement, theirs)
                && self.approach(other.id, other.vehicle, None) == Approach::Wait
                && self.approach(other.id, other.vehicle, Some(id)) != Approach::Wait
        })
    }

    /// Whether a vehicle that pulls out onto `lane` with its front at `pos`,
    /// or moves into it there, takes the room on the lane of one who has
    /// come on too far to stop comfortably for the junction at its start,
    /// bound for the lane.
    pub(super) fn takes_room(&self, lane: EdgeId, pos: f32) -> bool {
        // One who has come on is no further from the line than it takes
        // them to stop, and is there sooner than that.
        let node = self.graph.edge(lane).from;
        let fastest = (self.graph.in_edges(node).iter())
            .map(|&entry| self.graph.edge(entry).speed_limit)
            .fold(0.0, f32::max);
        let mut came_on_by = None;
        self.approaching(node, fastest / self.params.comfort_decel, |other| {
            let motion = other.vehicle.motion;
            let came_on = other.exit == Some(lane)
                && !other.vehicle.give_way.hold.holds_back()
                && cannot_stop(motion.speed, other.to_line, self.params.comfort_decel);
            came_on.then(|| came_on_by = Some(other.edge)).is_some()
        });
        came_on_by.is_some_and(|entry| {
            self.room_to_leave(entry, lane, CRAWL, None)
                && !self.room_to_leave(entry, lane, CRAWL, Some(pos))
        })
    }

    /// Whether one standing at the line for room on the lane they leave the
    /// junction by, `exit`, is holding back for that. They are not going yet.
    fn waits_for_room(&self, other: &Approaching, exit: EdgeId) -> bool {
        other.standing_at_line() && !self.room_to_leave(other.edge, exit, SURE_TO_CLOSE_UP, None)
    }

    /// Whether `me` gives way to `other`, given that their movements
    /// conflict and that they have the same right of way before the rules
    /// of the road, and the same lights. The rules of
    /// the road decide, also between two who are both holding back for this
    /// junction: one from the right keeps the right of way after stopping
    /// (art. 12.3.1). Only when the rules go in a circle among those holding
    /// back, as with four drivers at a crossroads of equal roads, do they go
    /// in the order they came to a stand, so one already standing goes before
    /// one still rolling up. One who gives way to a driver outside the circle
    /// cannot go yet, so goes after the others in it. `holders` gives those
    /// holding back for the junction. And one who stands with the right of
    /// way lets go first one who has stood far longer, as a driver in a queue
    /// waves through one who has waited long, so that a steady queue from the
    /// right does not hold them for ever.
    fn gives_way_to<'h>(
        &self,
        (id, me, movement): (Entity, Vehicle, Movement),
        (their_id, other, theirs): (Entity, Vehicle, Movement),
        holders: impl FnOnce() -> &'h Holders,
    ) -> bool {
        let (Some(mine), Some(their)) = (me.turn_in_line(), other.turn_in_line()) else {
            return self.controls.gives_way(self.graph, movement, theirs);
        };
        let by_rules = self.by_rules((movement, mine), (theirs, their));
        let holders = holders();
        let (Some(a), Some(b)) = (holders.find(movement), holders.find(theirs)) else {
            return by_rules;
        };
        if !holders.in_a_circle(a, b) {
            return by_rules;
        }
        let (held, they_are_held) = (holders.held_from_outside[a], holders.held_from_outside[b]);
        if held != they_are_held {
            held
        } else if mine != their {
            mine > their
        } else if mine != STILL_ROLLING {
            // Stopped in the same step.
            id > their_id
        } else {
            by_rules
        }
    }

    /// Whether a driver making movement `a`, whose turn in line is `mine`
    /// (see `Vehicle::turn_in_line`), gives way to one making `b`, whose
    /// turn is `theirs`, by the rules of the road and signs: unless one has
    /// stood far longer than the other, and the other lets them go first.
    fn by_rules(&self, (a, mine): (Movement, u64), (b, theirs): (Movement, u64)) -> bool {
        let stood_for = |since: u64| self.tick.saturating_sub(since) as f32 * DT;
        let (mine_for, theirs_for) = (stood_for(mine), stood_for(theirs));
        if (mine_for - theirs_for).abs() > LET_GO_AFTER {
            mine_for < theirs_for
        } else {
            self.controls.gives_way(self.graph, a, b)
        }
    }

    /// The drivers holding back for the junction at `node` who are not
    /// waiting for room, who do not stop for their lights, and who have the
    /// right of way `right_of_way` before the rules of the road, and `rank`
    /// by the lights. Among drivers with less or more of either, the rules
    /// cannot go in a circle.
    fn holders(&self, node: NodeId, right_of_way: (bool, u8), rank: u8) -> Holders {
        let lights = self.lights.get(&node);
        let mut ways = Vec::new();
        self.approaching(node, HOLDERS_WITHIN, |other| {
            if let Some(exit) = other.exit
                && let Some(in_line) = other.vehicle.turn_in_line()
            {
                let way = Movement {
                    entry: other.edge,
                    exit,
                };
                let signal = lights.map(|lights| lights.signal(way));
                let (speed, to_line) = (other.vehicle.motion.speed, other.to_line);
                if green_rank(signal) == rank
                    && !stops_for_lights(signal, speed, to_line)
                    && self.controls.right_of_way(self.graph, way) == right_of_way
                    && !self.waits_for_room(&other, exit)
                {
                    ways.push((way, in_line));
                }
            }
            false
        });
        // The same rules as `gives_way_to`, letting go first one who has
        // stood far longer among them, or a circle through that would never
        // be found and broken.
        Holders::new(ways, |a, b| {
            junction::conflict(self.graph, a.0, b.0) && self.by_rules(a, b)
        })
    }

    /// Whether the lane that a driver on `route` leaves the junction ahead
    /// by has room for them, so that they do not stop inside it, as drivers
    /// are told to keep a box junction clear. They need room to get clear of
    /// the junction behind the last vehicle bound for the lane, on it or in
    /// the junction on its way there. Each vehicle that is moving will close
    /// up behind the one ahead of it: the first on the lane behind the one it
    /// follows beyond the lane, or up to the end of the lane when it follows
    /// nobody. The first of all goes on at least as far as it takes to stop
    /// braking hard, and one that stands may stay where it is. So the room
    /// does not go all at once when the first drives off the lane or pulls
    /// off it. A lane too short to hold a vehicle has room only when nobody
    /// is on it. A vehicle on the lane counts as moving from the speed
    /// `closing`, and one about to pull out of a drive with its front at
    /// `pulling_out`, if given, as standing there.
    pub(super) fn room_to_leave(
        &self,
        entry: EdgeId,
        exit: EdgeId,
        closing: f32,
        pulling_out: Option<f32>,
    ) -> bool {
        let lane = self.graph.edge(exit);
        let node = self.graph.edge(entry).to;
        let each = VEHICLE_LENGTH + self.params.min_gap;
        let queue = &self.queues[exit.0 as usize];
        // As if one stood just past the end of the lane, when nobody on it
        // follows anyone beyond it, or nobody is on it.
        let past_the_end = (lane.lane_end() + each, 0.0);
        let (pos, speed) = queue.front().map_or(past_the_end, |&first| {
            self.leader(exit, 0).map_or(past_the_end, |leader| {
                let pos = self.get(first).motion.pos + leader.gap + VEHICLE_LENGTH;
                (pos, leader.speed)
            })
        });
        let beyond = pos + speed * speed / (2.0 * HARD_BRAKING);
        // A left turn into a nearby drive may still be blocked by
        // oncoming traffic. Allow for the stop even while the driver is
        // crossing the junction, until it is too late to stop.
        // Infinity means the driver can close up to the vehicle ahead.
        let driveway_limit = |route: &Route, pos: f32, speed: f32, braking: bool| {
            if let (Some(drive), Some(stop)) = (route.drive, route.stop) {
                let line = drive.turn_line(self.graph, exit, stop);
                if braking || (line < stop && !cannot_stop(speed, line - pos, HARD_BRAKING)) {
                    return pos.max(line - AT_THE_LINE);
                }
            }
            f32::INFINITY
        };
        // One still coming out of the turn may drive slowly but has
        // room to go on into.
        let out_of_turn = lane.lane_start() + VEHICLE_LENGTH;
        let on_lane = |place: usize| {
            let id = queue[place];
            let car = self.get(id);
            let motion = car.motion;
            let least = if motion.pos < out_of_turn {
                CRAWL
            } else {
                closing
            };
            if motion.speed < least {
                return motion.pos;
            }
            let limit = if car.route.next().is_none() {
                driveway_limit(
                    car.route,
                    motion.pos,
                    motion.speed,
                    car.give_way.hold == Hold::AtLine,
                )
            } else {
                f32::INFINITY
            };
            // Once the neighbour pulls out, the queue can close up to
            // the usual gap behind them, even if our own turn is farther on.
            match self.letting_out(exit, place, car) {
                Some(leader) => limit.min(motion.pos + leader.gap + 1. - self.params.min_gap),
                None => limit,
            }
        };
        let split = pulling_out.map_or(queue.len(), |pos| {
            queue.partition_point(|&id| self.get(id).motion.pos > pos)
        });
        let on_it = (0..split)
            .map(on_lane)
            .chain(pulling_out)
            .chain((split..queue.len()).map(on_lane));
        let mut on_their_way: Vec<_> = self
            .crossing(node)
            .filter(|other| !other.on_exit && other.movement.exit == exit)
            .collect();
        // With nobody on the lane or on their way to it, it has room,
        // however short.
        if queue.is_empty() && pulling_out.is_none() && on_their_way.is_empty() {
            return true;
        }
        on_their_way.sort_by(|a, b| a.to_clear.total_cmp(&b.to_clear));
        let crossing = on_their_way.iter().map(|other| {
            let pos = lane.lane_start() - other.to_clear + VEHICLE_LENGTH;
            // A driver who lets us pass will follow us out. Leave
            // them a space, even when they are standing still.
            if other.speed < CRAWL && !self.lets_pass(other, Movement { entry, exit }) {
                pos
            } else if other.route.leg + 2 == other.route.edges.len() {
                driveway_limit(other.route, pos, other.speed, false)
            } else {
                f32::INFINITY
            }
        });
        // How far along the lane the front of each in turn gets.
        let last = on_it
            .chain(crossing)
            .fold(beyond, |ahead, limit| limit.min(ahead - each));
        let reach = last - each;
        reach - lane.lane_start() >= VEHICLE_LENGTH.min(lane.lane_end() - lane.lane_start())
    }

    /// Whether there is room for a driver on `route` on the lane they leave
    /// the junction ahead by, or they leave none, counting vehicles as
    /// moving from the speed `closing`.
    pub(super) fn room_ahead(&self, route: &Route, closing: f32) -> bool {
        route
            .next()
            .is_none_or(|exit| self.room_to_leave(route.edge(), exit, closing, None))
    }

    /// Whether a vehicle that would get in the way of `movement` will still
    /// be in the junction `seconds` from now, if it gets no faster. One
    /// already on the lane it leaves by may brake comfortably for the queue
    /// there. One who waits inside to turn is in the way only of those they
    /// do not let pass. With `up_to`, only the first `up_to` m of the
    /// turn count: one whose way stays `WAITING_CLEARANCE` from there is not
    /// in the way, as for a driver who moves in to wait there.
    fn junction_occupied(&self, movement: Movement, seconds: f32, up_to: Option<f32>) -> bool {
        let node = self.graph.edge(movement.entry).to;
        let braking = self.params.comfort_decel;
        self.crossing(node).any(|other| {
            let goes = if other.on_exit {
                let braking_for = seconds.min(other.speed / braking);
                other.speed * braking_for - 0.5 * braking * braking_for.powi(2)
            } else {
                other.speed * seconds
            };
            other.to_clear >= goes
                // One already on the same lane out is simply the vehicle to
                // follow.
                && !(other.on_exit && other.movement.exit == movement.exit)
                && junction::conflict(self.graph, movement, other.movement)
                && !self.lets_pass(&other, movement)
                && up_to.is_none_or(|at| {
                    junction::room_short_of(self.graph, movement, other.movement, WAITING_CLEARANCE)
                        < at
                })
        })
    }

    /// Whether `other`, in the junction, waits there to turn and lets
    /// one making `movement` pass in front of them.
    fn lets_pass(&self, other: &Crossing, movement: Movement) -> bool {
        other.waits && self.yields_on_green(other.movement, movement)
    }

    /// Every movement whose way one making `movement` crosses and gives way
    /// to on a green they share, as a left turn gives way to oncoming
    /// traffic: some phase of the lights at their junction gives both green,
    /// `movement` without protection. Who gives way is as everywhere else,
    /// by `Controls::gives_way`.
    fn yielded_to(&self, movement: Movement) -> impl Iterator<Item = Movement> + '_ {
        let lights = self.lights.get(&self.graph.edge(movement.entry).to);
        (lights.into_iter().flat_map(|lights| &lights.phases))
            .filter(move |phase| phase.movements.contains(&(movement, false)))
            .flat_map(|phase| phase.movements.iter().map(|&(other, _)| other))
            .filter(move |&other| {
                junction::conflict(self.graph, movement, other)
                    && self.controls.gives_way(self.graph, movement, other)
            })
    }

    /// Whether one making `movement` gives way to one making `other` on a
    /// green they share, as `yielded_to` says.
    fn yields_on_green(&self, movement: Movement, other: Movement) -> bool {
        self.yielded_to(movement).any(|m| m == other)
    }

    /// Art. 14.1: how far past the line a driver making `movement` waits
    /// inside the junction for a gap in those they give way to on green, m:
    /// as far along their turn as keeps them out of the way of all of
    /// those. `None` where they do not wait inside: away from lights, on a
    /// way that is not a left turn or U-turn or never gives way on green, or
    /// where the way of those they give way to comes too near the line.
    pub(super) fn waiting_place(&self, movement: Movement) -> Option<f32> {
        // Only left turns and U-turns. This is also the cheapest way to rule
        // most drivers out.
        if !junction::turns_left_or_back(self.graph, movement) {
            return None;
        }
        let at = (self.yielded_to(movement))
            .map(|other| junction::room_short_of(self.graph, movement, other, WAITING_CLEARANCE))
            .reduce(f32::min)?;
        (at >= LEAST_WAY_IN).then_some(at)
    }

    /// Last resort, for a driver making `movement` who has just gone into
    /// the junction although someone in it is in their way: how far past
    /// the line they stop instead, m, the furthest place they safely can.
    /// One turning left or back at lights whose way is clear up to where
    /// they would wait inside, as when one they give way to went in at the
    /// same moment, waits there (art. 14.1). Anyone else stops at the line, 0.
    /// `None` when nobody is in their way.
    pub(super) fn stop_instead(&self, movement: Movement) -> Option<f32> {
        if !self.junction_occupied(movement, 0.0, None) {
            return None;
        }
        let inside = (self.waiting_place(movement))
            .filter(|&at| !self.junction_occupied(movement, 0.0, Some(at)));
        Some(inside.unwrap_or(0.0))
    }

    /// Art. 14.1: where inside the junction ahead a driver who holds back
    /// for it moves up to, to wait there to turn left or back, if they may:
    /// on a green they share with those they give way to, or when they do
    /// not stop for amber or red (art. 61.1.2°); with room on the lane they
    /// leave by (art. 14.2); and with nobody else in their way up to there.
    pub(super) fn way_in(&self, me: Vehicle) -> Option<f32> {
        let movement = Movement {
            entry: me.route.edge(),
            exit: me.route.next()?,
        };
        let edge = self.graph.edge(movement.entry);
        let (to_junction, speed) = (edge.lane_end() - me.motion.pos, me.motion.speed);
        let may = match self.lights.get(&edge.to)?.signal(movement) {
            Signal::Green { protected } => !protected,
            signal => !stops_for_lights(Some(signal), speed, to_junction),
        };
        if !may {
            return None;
        }
        let at = self.waiting_place(movement)?;
        let arrive_in = self.time_to_cover(to_junction, speed, edge.speed_limit);
        (self.room_to_leave(movement.entry, movement.exit, SURE_TO_CLOSE_UP, None)
            && !self.junction_occupied(movement, arrive_in, Some(at)))
        .then_some(at)
    }

    /// Whether one who waits inside the junction to turn, making
    /// `movement`, still waits: someone in their way is in the junction, or
    /// one they give way to on green could come before they are clear.
    /// Those who stop for their lights do not come. The lights no longer
    /// count for the one who waits (art. 14.1), and the rest wait for them.
    pub(super) fn still_waits(&self, me: Vehicle, movement: Movement) -> bool {
        let edge = self.graph.edge(movement.entry);
        let (Some(lights), Some(turn)) = (
            self.lights.get(&edge.to),
            self.graph.turn(movement.entry, movement.exit),
        ) else {
            return false;
        };
        if self.junction_occupied(movement, 0.0, None) {
            return true;
        }
        let to_go = edge.lane_end() + turn.length - me.motion.pos;
        let clear = self.clear_times(me, turn, 0.0, to_go);
        self.approaching(edge.to, clear.0.max(clear.1), |other| {
            let Some(theirs) = self.comes_in_time(&other, movement, clear) else {
                return false;
            };
            let (speed, to_line) = (other.vehicle.motion.speed, other.to_line);
            !stops_for_lights(Some(lights.signal(theirs)), speed, to_line)
                && self.yields_on_green(movement, theirs)
                && !self.waits_for_room(&other, theirs.exit)
        })
    }

    /// Seconds until a driver starting the remaining `to_go` metres of
    /// the turn in `start_in` seconds is clear of crossing and merging
    /// traffic, respectively.
    fn clear_times(&self, me: Vehicle, turn: &Turn, start_in: f32, to_go: f32) -> (f32, f32) {
        let entry = me.route.edge();
        let turn_speed = self.graph.edge(entry).speed_limit.min(turn.speed);
        let speed = me.motion.speed.min(turn_speed);
        let clear_in = |clearance| {
            start_in + self.time_to_cover(to_go + clearance, speed, turn_speed) + SAFETY_TIME
        };
        let exit_limit = self.graph.edge(turn.exit).speed_limit;
        let merged = if turn.speed < exit_limit && self.can_speed_up_after_turn(me, turn.exit) {
            let through = self.time_to_cover(to_go, speed, turn_speed);
            let leaving = (speed + through * self.params.max_accel).min(turn_speed);
            start_in
                + through
                + self.time_to_cover(MERGE_CLEARANCE, leaving, exit_limit)
                + SAFETY_TIME
        } else {
            clear_in(MERGE_CLEARANCE)
        };
        (clear_in(VEHICLE_LENGTH), merged)
    }

    /// Count on a car picking up speed after a tight turn only on an
    /// open stretch of town street. A queue, bend or nearby driveway
    /// can force it to slow down before it has pulled clear.
    fn can_speed_up_after_turn(&self, me: Vehicle, exit: EdgeId) -> bool {
        if me.motion.class != VehicleClass::Car
            || !self.town_street(me.route.edge())
            || !self.town_street(exit)
        {
            return false;
        }
        let lane = self.graph.edge(exit);
        let clear_at = lane.lane_start() + MERGE_CLEARANCE;
        if me.route.leg + 2 == me.route.edges.len()
            && let Some(stop) = me.route.stop
        {
            let line = me
                .route
                .drive
                .map_or(stop, |drive| drive.turn_line(self.graph, exit, stop));
            if line < clear_at {
                return false;
            }
        }
        lane.lane_end() >= clear_at
            && !lane
                .bends
                .iter()
                .any(|bend| bend.from < clear_at && bend.to > lane.lane_start())
            && self
                .rear_of_last(exit)
                .is_none_or(|rear| rear >= clear_at + self.params.min_gap)
    }

    /// The way through the junction of `other`, coming towards it, if it is
    /// a way that conflicts with `movement` and `other` can get there before
    /// one making `movement` is clear of it, as `clear_times` gives that.
    /// One whose lane does not lead their way is not going yet, and one
    /// whose trip ends here is not going on.
    fn comes_in_time(
        &self,
        other: &Approaching,
        movement: Movement,
        (crossed_in, merged_in): (f32, f32),
    ) -> Option<Movement> {
        let exit = other.exit?;
        let clear_in = if exit == movement.exit {
            merged_in
        } else {
            crossed_in
        };
        let theirs = Movement {
            entry: other.edge,
            exit,
        };
        (other.arrives_in <= clear_in && junction::conflict(self.graph, movement, theirs))
            .then_some(theirs)
    }

    /// Every vehicle with some part of it in the junction at `node`: those on
    /// a turn, and those whose rear has yet to follow them out.
    pub(super) fn crossing(&self, node: NodeId) -> impl Iterator<Item = Crossing<'_>> + '_ {
        let turning = self.graph.in_edges(node).iter().flat_map(move |&entry| {
            let lane_end = self.graph.edge(entry).lane_end();
            self.queues[entry.0 as usize]
                .iter()
                .map(|&id| self.get(id))
                .take_while(move |vehicle| vehicle.motion.pos > lane_end)
                .filter_map(move |vehicle| {
                    let exit = vehicle.route.next()?;
                    let end = self.end_of_leg(vehicle.route);
                    Some(Crossing {
                        route: vehicle.route,
                        movement: Movement { entry, exit },
                        to_clear: end - vehicle.motion.pos + VEHICLE_LENGTH,
                        speed: vehicle.motion.speed,
                        on_exit: false,
                        waits: vehicle.give_way.hold == Hold::Inside,
                    })
                })
        });
        let leaving = self.graph.out_edges(node).iter().flat_map(move |&exit| {
            let clear_at = self.graph.edge(exit).lane_start() + VEHICLE_LENGTH;
            self.queues[exit.0 as usize]
                .iter()
                .rev()
                .map(|&id| self.get(id))
                .take_while(move |vehicle| vehicle.motion.pos < clear_at)
                // A vehicle on its first edge started here; it did not cross.
                .filter_map(move |vehicle| {
                    Some(Crossing {
                        route: vehicle.route,
                        movement: Movement {
                            entry: vehicle.route.previous()?,
                            exit,
                        },
                        to_clear: clear_at - vehicle.motion.pos,
                        speed: vehicle.motion.speed,
                        on_exit: true,
                        waits: false,
                    })
                })
        });
        turning.chain(leaving)
    }

    /// Whether `wanted` holds for any vehicle driving towards `node` that
    /// could reach the end of its lane within `seconds`. Left out, because
    /// they are not going anywhere yet: a standing vehicle that is not first
    /// on its lane, and every vehicle behind a driver who is holding back
    /// for this junction. Vehicles already in the junction are not
    /// approaching it. A lane into the junction may be quicker to drive than
    /// that, as on a ring: then those on the lanes before it count too, as
    /// far back as one could come from in time, when their way leads through
    /// it to here.
    pub(super) fn approaching<'s>(
        &'s self,
        node: NodeId,
        seconds: f32,
        mut wanted: impl FnMut(Approaching<'s>) -> bool,
    ) -> bool {
        // Lanes still to look at, each with how far the junction is from
        // its end and the soonest anyone on it can arrive.
        let mut space = self.approach_space.take();
        let ApproachSpace {
            pending: to_look_at,
            visited: looked_at,
        } = &mut space;
        to_look_at.clear();
        for &entry in self.graph.in_edges(node) {
            looked_at.clear();
            to_look_at.push((entry, 0.0, 0.0));
            while let Some((lane, beyond, soonest)) = to_look_at.pop() {
                looked_at.push(lane);
                let further_back =
                    match self.coming_along(entry, lane, soonest, seconds, &mut wanted) {
                        ControlFlow::Break(()) => {
                            self.approach_space.set(space);
                            return true;
                        }
                        ControlFlow::Continue(None) => continue,
                        ControlFlow::Continue(Some(soonest)) => soonest,
                    };
                let edge = self.graph.edge(lane);
                let to_end = edge.lane_end() - edge.lane_start() + beyond;
                for &before in self.graph.in_edges(edge.from) {
                    let Some(turn) = self.graph.turn(before, lane) else {
                        continue;
                    };
                    let beyond = turn.length + to_end;
                    let limit = self.graph.edge(before).speed_limit.max(edge.speed_limit);
                    if beyond / limit <= seconds && !looked_at.contains(&before) {
                        to_look_at.push((before, beyond, further_back));
                    }
                }
            }
        }
        self.approach_space.set(space);
        false
    }

    /// Looks at the vehicles on `lane` whose way leads through `entry` to the
    /// junction at its end, as for `approaching`, no sooner there than
    /// `soonest`. Breaks off when `wanted` holds for one. Otherwise gives the
    /// soonest that anyone on the lanes before can arrive, or `None` when
    /// nobody there could be in time.
    fn coming_along<'s>(
        &'s self,
        entry: EdgeId,
        lane: EdgeId,
        mut soonest: f32,
        seconds: f32,
        wanted: &mut impl FnMut(Approaching<'s>) -> bool,
    ) -> ControlFlow<(), Option<f32>> {
        let edge = self.graph.edge(lane);
        let limit = edge.speed_limit.max(self.graph.edge(entry).speed_limit);
        let further_back = lane != entry;
        let mut place = 0;
        for &id in &self.queues[lane.0 as usize] {
            let vehicle = self.get(id);
            let motion = vehicle.motion;
            if !further_back && motion.pos > edge.lane_end() {
                // In the junction already.
                continue;
            }
            // How far they are from the line along their way, and the lane
            // they leave by, if that way leads through `entry`.
            let mut to_line = edge.lane_end() - motion.pos;
            let mut through = None;
            for (here, turn) in lanes_ahead(self.graph, vehicle.route) {
                if here == entry {
                    through = Some(turn.map(|turn| turn.exit));
                    break;
                }
                let Some(turn) = turn.filter(|_| to_line / limit <= seconds) else {
                    break;
                };
                let next = self.graph.edge(turn.exit);
                to_line += turn.length + next.lane_end() - next.lane_start();
            }
            // Nobody arrives before the vehicle in front of them.
            // The gap in front of a loaded truck is longer than the
            // gap in front of a car at the same distance. Keep its
            // actual speed if it is still slowing for this road.
            let arrives_in = crate::idm::time_to_cover(
                to_line.max(0.0),
                motion.speed,
                self.params.max_accel * motion.class.accel_factor(),
                limit * motion.class.speed_factor(),
            )
            .max(soonest);
            if arrives_in > seconds {
                return ControlFlow::Continue(None);
            }
            soonest = arrives_in;
            let holds_back = vehicle.turn_in_line().is_some();
            // One holding back for the junction before this one is not
            // coming yet, nor is anyone behind them.
            if further_back && holds_back {
                return ControlFlow::Continue(None);
            }
            if let Some(exit) = through
                && (place == 0 || motion.speed >= CRAWL)
            {
                let give_way = if further_back {
                    &ON_THEIR_WAY
                } else {
                    vehicle.give_way
                };
                let other = Approaching {
                    id,
                    vehicle: Vehicle {
                        give_way,
                        ..vehicle
                    },
                    edge: entry,
                    exit,
                    to_line,
                    arrives_in,
                };
                if wanted(other) {
                    return ControlFlow::Break(());
                }
            }
            if holds_back {
                return ControlFlow::Continue(None);
            }
            place += 1;
        }
        ControlFlow::Continue(Some(soonest))
    }

    /// Whether the lights at the end of the edge a route is on show no green
    /// to any of its lanes for the road it takes next.
    pub(super) fn held_by_lights(&self, route: &Route) -> bool {
        let Some(next) = route.next() else {
            return false;
        };
        let node = self.graph.edge(route.edge()).to;
        let Some(lights) = self.lights.get(&node) else {
            return false;
        };
        let way = self.graph.lanes_beside(next);
        !self.graph.lanes_beside(route.edge()).iter().any(|&entry| {
            way.iter().any(|&exit| {
                matches!(
                    lights.signal(Movement { entry, exit }),
                    Signal::Green { .. }
                )
            })
        })
    }
}
