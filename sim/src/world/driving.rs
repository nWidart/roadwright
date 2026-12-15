//! Choose an acceleration, a route and where to stop in this step.

use super::give_way::Approach;
use super::routing::reach;
use super::{
    AT_THE_LINE, Ahead, CRAWL, DRIVEWAY_PATIENCE, DT, Decision, EASY_BRAKING, FAR_ENOUGH,
    GAP_PATIENCE, HARD_BRAKING, NO_ROOM_PATIENCE, PARKING_SPEED, Pace, RoadCode, STOP_MARGIN,
    SURE_TO_CLOSE_UP, Traffic, Vehicle, cannot_stop, lanes_ahead, leads_nowhere, room_to_slow,
};
use crate::graph::{Edge, EdgeId};
use crate::idm::{IdmParams, Leader};
use crate::junction::Movement;
use crate::route::Search;
use crate::vehicle::{Hold, Motion, Route, VehicleClass};
use crate::{idm, junction};
use hecs::Entity;

impl Traffic<'_> {
    /// Art. 10 §3 of the next code uses the posted limit, even for
    /// a slow vehicle on a fast road.
    pub(super) fn following(&self, lane: EdgeId) -> IdmParams {
        let mut params = *self.params;
        if self.code == RoadCode::Next
            && crate::catalogue::kmh(self.graph.edge(lane).speed_limit) > 50
        {
            params.time_headway = params.time_headway.max(2.);
        }
        params
    }

    /// Keep the extra room on this road even after the truck ahead leaves
    /// it. If the next road needs more, wait at its entrance until the
    /// truck ahead has made room.
    pub(super) fn truck_leader(&self, me: Vehicle, ahead: Ahead) -> Option<Leader> {
        let class = me.motion.class;
        if class != VehicleClass::Truck || ahead.class != VehicleClass::Truck {
            return None;
        }
        let mut start = -me.motion.pos;
        let mut extra = self.extra_gap(me.route.edge(), class, ahead.class);
        for (lane, turn) in lanes_ahead(self.graph, me.route) {
            let Some(turn) = turn else { break };
            let line = start + self.graph.edge(lane).lane_end();
            if line >= ahead.gap - extra - self.params.min_gap {
                break;
            }
            extra = extra.max(self.extra_gap(turn.exit, class, ahead.class));
            if ahead.gap - extra < line + self.params.min_gap {
                return Some(Leader {
                    gap: line + self.params.min_gap - STOP_MARGIN,
                    speed: 0.0,
                });
            }
            start = line + turn.length - self.graph.edge(turn.exit).lane_start();
        }
        (extra > 0.0).then_some(Leader {
            gap: ahead.gap - extra,
            speed: ahead.speed,
        })
    }

    /// What the driver at `place` in the queue of `edge` does this step.
    pub(super) fn decide(&self, edge_id: EdgeId, place: usize) -> Decision {
        let queue = &self.queues[edge_id.0 as usize];
        let id = queue[place];
        let me = self.get(id);
        let pace = self.pace(me.route, me.motion);
        let params = self.following(edge_id);
        let accel_behind = |leader| me.motion.acceleration(params, pace.desired, leader);

        let ahead = self.leader(edge_id, place);
        let behind_leader = accel_behind(ahead.map(Ahead::leader));
        // How the driver follows those through the junction ahead. The first
        // on the lane follows the last vehicle beyond it. The one in front
        // on this lane may be turning off another way, so the others mind
        // the last vehicle on the lane they are making for as well.
        let (mut accel, through) = if place > 0 {
            let through = accel_behind(self.last_on_next_edge(me));
            (behind_leader.min(pace.most_accel), through)
        } else {
            (pace.most_accel, behind_leader)
        };
        // A truck may have to stand well short of the line even on red.
        if let Some(truck) = ahead.and_then(|other| self.truck_leader(me, other)) {
            accel = accel.min(accel_behind(Some(truck)));
            // IDM can creep a few centimetres beyond its standstill gap.
            // Lose the last of the closing speed before using up that room.
            let room = truck.gap - self.params.min_gap;
            let closing = me.motion.speed - truck.speed;
            if room > 0.0 && room <= closing * DT {
                let stop_in = (2.0 * room / closing).min(DT);
                accel = accel.min(-closing / stop_in);
            }
        }
        // Dropping back to let someone in from the next lane or out of a
        // drive is never worth braking hard for. One still coming out of a
        // junction does not drop back at all, as they would hold up the
        // junction, and those waiting to come out into the room they leave.
        if me.motion.pos - me.motion.length() >= self.graph.edge(edge_id).lane_start() {
            let polite_to = [
                self.letting_in(edge_id, id, me),
                self.letting_out(edge_id, place, me),
                self.to_pass_on_the_left(edge_id, me),
            ];
            for other in polite_to.into_iter().flatten() {
                let polite = accel_behind(Some(other)).max(-self.params.comfort_decel);
                accel = accel.min(polite);
            }
        }
        // The one who decides at the junction is the first who is not in it.
        let lane_end = self.graph.edge(edge_id).lane_end();
        let in_junction = |place: usize| self.get(queue[place]).motion.pos > lane_end;
        let first_to_arrive = !in_junction(place) && (place == 0 || in_junction(place - 1));
        // Drive as if a standing vehicle had its rear bumper just far enough
        // ahead that this one comes to rest with its front at `at`. Close to
        // there the model asks for far more braking than it takes to stop.
        // A driver who holds back can always stop with hard braking, so that
        // is the most they use.
        let stop_at = |at: f32| {
            let gap = at - me.motion.pos + self.params.min_gap;
            accel_behind(Some(Leader { gap, speed: 0.0 })).max(-HARD_BRAKING)
        };
        // Art. 14.1: one who waits inside the junction to turn goes on
        // when those they wait for leave a gap, whatever the lights show. So
        // does one on their way to wait there who can no longer stop at the
        // line, as when the light turns just then.
        let past_stopping = cannot_stop(me.motion.speed, lane_end - me.motion.pos, HARD_BRAKING);
        if past_stopping && me.give_way.hold == Hold::Inside {
            let waits_at = (me.route.next())
                .map(|exit| Movement {
                    entry: edge_id,
                    exit,
                })
                .and_then(|movement| {
                    let at = self.waiting_place(movement)?;
                    self.still_waits(me, movement).then_some(at)
                });
            let accel = accel.min(through);
            return match waits_at {
                Some(at) => Decision {
                    accel: accel.min(stop_at(lane_end + at)),
                    hold: Hold::Inside,
                    ..Decision::default()
                },
                None => Decision {
                    accel,
                    ..Decision::default()
                },
            };
        }
        // A driver whose lane does not lead their way holds back at its end.
        let wrong_lane = leads_nowhere(self.graph, me.route);
        // Art. 77.1: at the junction drivers follow a way painted on the
        // lane they are in. So once at the line, or too near it to move
        // over, they go a way their lane leads that has room, and find a
        // new way from there, as one who misses their way off a roundabout
        // goes round again. Only one whose lane leads nowhere, or nowhere
        // they can go on from, waits to move over, and one with no room to
        // go waits for room.
        let goes_round = wrong_lane
            && first_to_arrive
            && (lane_end - me.motion.pos < room_to_slow(me.motion.speed).max(AT_THE_LINE)
                || self.past_the_solid_line(me.route, me.motion.pos))
            && self.way_round(id, |_| 0.).is_some();
        // So at the line they no longer move over.
        let change = (!goes_round)
            .then(|| self.lane_change(edge_id, place, pace.desired))
            .flatten();
        // A left turn into a drive waits in the lane, with those
        // behind still following this vehicle.
        if me.route.next().is_none()
            && let (Some(drive), Some(stop)) = (me.route.drive, me.route.stop)
            && let line = drive.turn_line(self.graph, edge_id, stop)
            && (drive.lane(self.graph, edge_id) != edge_id
                || (me.motion.pos <= line
                    && !cannot_stop(me.motion.speed, line - me.motion.pos, HARD_BRAKING)
                    && self.driveway_blocked(drive, edge_id, me.motion.class)))
        {
            return Decision {
                accel: accel.min(stop_at(line - STOP_MARGIN)),
                hold: Hold::AtLine,
                patience: (line - me.motion.pos < AT_THE_LINE).then_some(if line < stop {
                    DRIVEWAY_PATIENCE
                } else {
                    NO_ROOM_PATIENCE
                }),
                change,
                ..Decision::default()
            };
        }
        let approach = if !first_to_arrive {
            Approach::Go
        } else if wrong_lane {
            Approach::Wait
        } else {
            self.approach(id, me, None)
        };
        let gives_way = approach == Approach::Wait;
        // Art. 14.1: one turning left or back at lights, first from their
        // lane, moves up into the junction to wait there for a gap.
        if gives_way
            && place == 0
            && !wrong_lane
            && let Some(at) = self.way_in(me)
        {
            return Decision {
                accel: accel.min(through).min(stop_at(lane_end + at)),
                hold: Hold::Inside,
                ..Decision::default()
            };
        }
        if !gives_way {
            if approach == Approach::Slow {
                accel = accel.min(stop_at(lane_end - STOP_MARGIN).max(-self.params.comfort_decel));
            }
            let accel = accel.min(through);
            let enters = first_to_arrive
                && me.motion.pos + idm::integrate(me.motion.speed, accel, DT).0 > lane_end;
            // Nobody who goes on goes round: one who goes round is the first
            // to arrive in the wrong lane, and so holds back.
            return Decision {
                accel,
                change,
                #[cfg(test)]
                takes_priority: enters && self.takes_priority(id, me),
                enters_without_room: enters && !self.room_ahead(me.route, CRAWL),
                ..Decision::default()
            };
        }
        // Everyone else stops short of the end of the lane. The line keeps
        // them out of the junction, so they need not mind those beyond it.
        Decision {
            accel: accel.min(stop_at(lane_end - STOP_MARGIN)),
            hold: Hold::AtLine,
            // Time spent waiting for a green does not count, nor time spent
            // in a lane that does not lead their way, where they go another
            // way as soon as one has room.
            patience: if lane_end - me.motion.pos >= 2.0 * STOP_MARGIN
                || wrong_lane
                || self.held_by_lights(me.route)
            {
                None
            } else if !self.room_ahead(me.route, SURE_TO_CLOSE_UP) {
                Some(NO_ROOM_PATIENCE)
            } else {
                // One who gives way to make a U-turn (art. 12.4) may find
                // no gap.
                let u_turn = |exit| {
                    junction::turns_back(
                        self.graph,
                        Movement {
                            entry: edge_id,
                            exit,
                        },
                    )
                };
                me.route.next().is_some_and(u_turn).then_some(GAP_PATIENCE)
            },
            change,
            goes_round,
            ..Decision::default()
        }
    }

    /// Another way for a vehicle from the end of the lane it is in, as the
    /// roads to drive after it: by the turn from that lane with room beyond
    /// it, other than the one it waited to make, that gets it soonest to the
    /// end of its route. `None` if no such turn is worth taking yet.
    pub(super) fn way_round(
        &self,
        id: Entity,
        delay: impl Fn(EdgeId) -> f32,
    ) -> Option<Vec<EdgeId>> {
        let graph = self.graph;
        let me = self.get(id);
        let route = me.route;
        let (entry, last) = (route.edge(), *route.edges.last().expect("not empty"));
        let gave_up_turning_back = route
            .next()
            .is_some_and(|exit| junction::turns_back(graph, Movement { entry, exit }));
        // A building trip uses the same live delays as at departure.
        // Through traffic still looks for the shortest drive.
        let cost = |edge| {
            graph.free_flow_time(edge)
                + if route.drive.is_some() {
                    delay(edge)
                } else {
                    0.
                }
        };
        // When returning to a driveway, compare another trip around
        // the block with the wait so far. Both ways end in the same lane.
        // Never delay an escape from a blocked exit or a wrong lane.
        let waited = me
            .give_way
            .waiting_since
            .filter(|_| {
                gave_up_turning_back
                    && route.drive.is_some()
                    && route.leg + 2 == route.edges.len()
                    && !leads_nowhere(graph, route)
                    && self.room_ahead(route, SURE_TO_CLOSE_UP)
            })
            .map(|since| self.tick.saturating_sub(since) as f32 * DT);
        (graph.turns(entry).iter())
            .map(|turn| turn.exit)
            .filter(|&exit| route.bus || !graph.bus_only(exit))
            // Not the turn they waited to make.
            .filter(|&exit| Some(exit) != route.next())
            .filter(|&exit| self.room_to_leave(entry, exit, SURE_TO_CLOSE_UP, None))
            .filter_map(|exit| {
                // After waiting in vain to turn back, allow for another
                // such wait if the detour doubles back on its first road.
                let via = |edge| {
                    let back = gave_up_turning_back
                        && graph.edge(edge).segment == graph.edge(exit).segment;
                    cost(edge) + if back { GAP_PATIENCE } else { 0. }
                };
                let mut edges = vec![exit];
                if graph.way_of(exit) != graph.way_of(last) {
                    edges.extend(Search::new(route.bus).between_edges(graph, exit, last, via)?);
                    edges.push(last);
                }
                let time = cost(exit) + edges[1..].iter().copied().map(via).sum::<f32>();
                // Even an expensive detour is worth trying after the
                // usual wait for a blocked exit.
                if let Some(wait) = waited
                    && wait < NO_ROOM_PATIENCE
                    && wait < time - cost(last)
                {
                    return None;
                }
                Some((time, edges))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, edges)| edges)
    }

    /// Start with the limit so the driver looks far enough ahead for bends
    /// and slower roads even though the car has just joined the queue.
    pub(super) fn gate_speed(&self, id: Entity) -> f32 {
        let me = self.get(id);
        let lane = me.route.edge();
        let edge = self.graph.edge(lane);
        let mut motion = Motion {
            speed: edge.speed_limit,
            ..*me.motion
        };
        let desired = self.pace(me.route, &motion).desired;
        let place = self.place_in(lane, motion.pos);
        let mut speed = desired;
        // Test the junction while there is still room to stop. At the
        // road limit the driver might already be too close to obey a red.
        let to_stop = (edge.lane_end() - STOP_MARGIN - motion.pos).max(0.);
        motion.speed = desired.min((2. * EASY_BRAKING * to_stop).sqrt());
        let approaching = Vehicle {
            motion: &motion,
            ..me
        };
        let waits = leads_nowhere(self.graph, me.route)
            || self.approach(id, approaching, None) != Approach::Go;
        let stop = waits.then_some(Leader {
            gap: to_stop + self.params.min_gap,
            speed: 0.,
        });
        let beyond = if place > 0 {
            self.last_on_next_edge(me)
        } else {
            None
        };
        let params = self.following(lane);
        for leader in [self.leader(lane, place).map(Ahead::leader), beyond, stop]
            .into_iter()
            .flatten()
        {
            // Enter no faster than the car-following model allows without
            // braking. Twelve halvings give better than 0.01 m/s at 120 km/h.
            let mut low = 0.;
            let mut high = speed;
            for _ in 0..12 {
                motion.speed = (low + high) / 2.;
                if motion.acceleration(params, desired, Some(leader)) < 0. {
                    high = motion.speed;
                } else {
                    low = motion.speed;
                }
            }
            speed = low;
        }
        speed
    }

    /// How fast the driver wants to go, slowing in time for a bend, a
    /// turn or a slower road ahead.
    pub(super) fn pace(&self, route: &Route, motion: &Motion) -> Pace {
        let (speed, class) = (motion.speed, motion.class);
        let factor = class.speed_factor();
        let road_speed = |edge: &Edge| class.desired_speed(self.graph.segment(edge.segment));
        let mut pace = Pace {
            desired: road_speed(self.graph.edge(route.edge())),
            most_accel: f32::INFINITY,
        };
        // Nothing further off than this needs slowing for yet.
        let horizon = speed * speed / EASY_BRAKING;
        // Where the edge being looked at starts, as a distance ahead.
        let mut start = -motion.pos;
        for (leg, (lane_id, turn)) in lanes_ahead(self.graph, route).enumerate() {
            let edge = self.graph.edge(lane_id);
            for bend in &edge.bends {
                if bend.to + start > 0.0 {
                    pace.slow_for(bend.speed * factor, bend.from + start, speed);
                }
            }
            if route.leg + leg + 1 == route.edges.len() {
                if let Some(stop) = route.stop
                    && !route.gate_exit
                {
                    let line = route
                        .drive
                        .map_or(stop, |drive| drive.turn_line(self.graph, lane_id, stop));
                    pace.slow_for(PARKING_SPEED * factor, start + line, speed);
                }
                break;
            }
            let Some(turn) = turn else {
                break;
            };
            let turn_start = start + edge.lane_end();
            let lane = self.graph.edge(turn.exit);
            if turn_start + turn.length > 0.0 {
                pace.slow_for(turn.speed * factor, turn_start, speed);
            }
            pace.slow_for(road_speed(lane), turn_start + turn.length, speed);
            start = turn_start + turn.length - lane.lane_start();
            if start > horizon {
                break;
            }
        }
        pace
    }

    /// Which way a driver on `route` in `lane` has to move over to reach the
    /// nearest of the lanes beside that take them furthest their way, by
    /// `reach`: 1 to the left, -1 to the right. `None` if no lane beside
    /// takes them further. So one in a lane that leads elsewhere moves over
    /// even to a lane from which they must move over again later, and one in
    /// a lane that leads nowhere at all to any lane that leads somewhere, to
    /// go another way from there.
    pub(super) fn way_over(&self, route: &Route, lane: EdgeId) -> Option<i32> {
        let mine = reach(self.graph, route, lane);
        if route.bus {
            let kerb = self.graph.way_of(lane);
            if lane != kerb && self.graph.bus_only(kerb) && reach(self.graph, route, kerb) >= mine {
                return Some(-1);
            }
        }
        if mine == FAR_ENOUGH {
            return None;
        }
        let here = self.graph.edge(lane).lane as i32;
        (self.graph.lanes_beside(lane).iter())
            .filter(|&&other| other != lane)
            .map(|&other| {
                let apart = self.graph.edge(other).lane as i32 - here;
                (reach(self.graph, route, other), apart)
            })
            .filter(|&(far, _)| far > mine)
            // The furthest reach, then the nearest lane, then the one to the
            // right.
            .max_by_key(|&(far, apart)| (far, -apart.abs(), -apart))
            .map(|(_, apart)| apart.signum())
    }
}
