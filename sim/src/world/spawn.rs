//! Put vehicles on lanes with enough room and clear them on request.

use super::routing::settle_next;
use super::{
    ASKING_FOR, DT, LET_OUT_AFTER, MERGE_CLEARANCE, PATIENCE, SAFETY_TIME, SpawnError,
    VEHICLE_LENGTH, Waiting, World,
};
use crate::brush;
use crate::graph::EdgeId;
use crate::route::Way;
use crate::vehicle::{GiveWay, Motion, Route, Trip, VehicleClass};
use glam::Vec2;
use hecs::Entity;

impl World {
    /// Puts a stationary vehicle at the start of `route`, with its rear
    /// bumper where the first lane leaves its junction. It drives to the end
    /// of the last lane and leaves there.
    pub fn spawn(&mut self, route: Vec<EdgeId>) -> Result<Entity, SpawnError> {
        self.spawn_at(route, None, None, 0.0)
    }

    /// Puts a stationary vehicle on the road where `way` starts, as one that
    /// pulls out of a drive. It pulls off the road again where the way ends.
    /// The longer the driver has `waited` to pull out, s, the smaller the
    /// gap they take, and after a while the next driver coming up behind
    /// lets them out.
    pub fn spawn_way(&mut self, way: Way, waited: f32) -> Result<Entity, SpawnError> {
        self.spawn_way_with(way, waited, VehicleClass::Car)
    }

    /// A through driver waits for the same gap as a driver pulling out,
    /// but is already moving when they come through the gate.
    pub(crate) fn spawn_through(&mut self, way: Way, waited: f32) -> Result<Entity, SpawnError> {
        let id = self.spawn_way(way, waited)?;
        self.mark_gate_exit(id);
        let speed = self.traffic().gate_speed(id);
        self.entities.get::<&mut Motion>(id).unwrap().speed = speed;
        Ok(id)
    }

    /// A road edit may already have taken the car away when a save loads.
    pub(crate) fn mark_gate_exit(&self, id: Entity) {
        if let Ok(mut route) = self.entities.get::<&mut Route>(id) {
            route.gate_exit = true;
        }
    }

    /// Like `spawn_way`, for a specific vehicle class (car, delivery van or
    /// heavy freight truck).
    pub fn spawn_way_with(
        &mut self,
        way: Way,
        waited: f32,
        class: VehicleClass,
    ) -> Result<Entity, SpawnError> {
        let (edge, pos) = (way.edges.first().copied(), way.start);
        let spawned = self.spawn_at_with(way.edges, Some(way.start), Some(way.stop), waited, class);
        let tick = self.tick;
        // The door's plea to be let out goes when someone pulls out of it,
        // or when one who has waited long asks again. One who has only just
        // come out leaves it be.
        let asks = spawned == Err(SpawnError::Blocked) && waited >= LET_OUT_AFTER;
        let clears = spawned.is_ok() || asks;
        self.waiting.retain(|other| {
            other.until > tick && !(clears && (Some(other.edge), other.pos) == (edge, pos))
        });
        if let Some(edge) = edge
            && asks
        {
            let until = tick + (ASKING_FOR / DT) as u64;
            self.waiting.push(Waiting {
                edge,
                pos,
                until,
                class,
            });
        }
        spawned
    }

    /// Withdraw one vehicle when its line changes.
    pub(crate) fn retire_bus(&mut self, id: Entity) {
        let Ok(route) = self.entities.get::<&Route>(id) else {
            return;
        };
        let edge = route.edge();
        drop(route);
        self.take_off_queue(id, edge);
        self.entities.despawn(id).expect("live bus");
        self.vehicle_count -= 1;
    }

    /// Removes every live vehicle from the road network.
    pub fn clear_traffic(&mut self) {
        for queue in &mut self.queues {
            for id in queue.drain(..) {
                let _ = self.entities.despawn(id);
            }
        }
        self.vehicle_count = 0;
        self.arrivals.clear();
        self.waiting.clear();
    }

    /// The vehicles under a brush of `radius` m drawn along `stroke`, each
    /// with the lane it is on and where it is.
    fn under_brush(&self, stroke: &[Vec2], radius: f32) -> Vec<(Entity, EdgeId, Vec2)> {
        let mut vehicles = self.entities.query::<(Entity, &Route, &Motion)>();
        vehicles
            .iter()
            .map(|(id, route, motion)| (id, route.edge(), self.place(route, motion).0))
            .filter(|&(.., point)| brush::covers(stroke, radius, point))
            .collect()
    }

    /// Where each vehicle under a brush of `radius` m drawn along `stroke`
    /// is: what the Clear brush would take.
    pub fn traffic_under(&self, stroke: &[Vec2], radius: f32) -> Vec<Vec2> {
        let under = self.under_brush(stroke, radius);
        under.into_iter().map(|(.., point)| point).collect()
    }

    /// Keep the lane with each hit so overlapping decks can be marked separately.
    pub fn traffic_under_with_levels(&self, stroke: &[Vec2], radius: f32) -> Vec<(Vec2, f32)> {
        self.under_brush(stroke, radius)
            .into_iter()
            .map(|(_, lane, point)| {
                let path = &self.graph.edge(lane).path;
                (point, self.graph.lane_height(lane, path.nearest(point).0))
            })
            .collect()
    }

    /// Takes the vehicles under a brush of `radius` m drawn along `stroke`
    /// off the road. Returns how many went.
    pub fn clear_traffic_under(&mut self, stroke: &[Vec2], radius: f32) -> usize {
        let under = self.under_brush(stroke, radius);
        for &(id, edge, _) in &under {
            self.take_off_queue(id, edge);
            self.entities.despawn(id).expect("vehicle exists");
        }
        self.vehicle_count -= under.len();
        under.len()
    }

    fn spawn_at(
        &mut self,
        route: Vec<EdgeId>,
        start: Option<f32>,
        stop: Option<f32>,
        waited: f32,
    ) -> Result<Entity, SpawnError> {
        self.spawn_at_with(route, start, stop, waited, VehicleClass::Car)
    }

    pub(super) fn spawn_at_with(
        &mut self,
        route: Vec<EdgeId>,
        start: Option<f32>,
        stop: Option<f32>,
        waited: f32,
        class: VehicleClass,
    ) -> Result<Entity, SpawnError> {
        let bus = class == VehicleClass::Bus;
        let mut route = route;
        if !bus {
            for id in &mut route {
                if self.graph.edge_is_live(*id) {
                    *id = self.graph.general_lane(*id);
                }
            }
        }
        let length = class.length();
        let Some(&first) = route.first() else {
            return Err(SpawnError::InvalidRoute);
        };
        let exists = route.iter().all(|&edge| self.graph.edge_is_live(edge));
        let connected = exists
            && route
                .windows(2)
                .all(|pair| self.graph.edge(pair[0]).to == self.graph.edge(pair[1]).from);
        if !connected {
            return Err(SpawnError::InvalidRoute);
        }
        let edge = self.graph.edge(first);
        let pos = start
            .unwrap_or(edge.lane_start() + length)
            .clamp(0.0, edge.lane_end());
        if route.len() == 1 && stop.is_some_and(|stop| stop <= pos) {
            return Err(SpawnError::InvalidRoute);
        }
        let rear = pos - length;
        // A driver who has waited takes less time and space to spare,
        // down to a metre in front of one who has stopped to let them out.
        // They still leave room to stop comfortably.
        let impatience = (waited / PATIENCE).min(1.0);
        let safety_time = SAFETY_TIME * (1.0 - 0.5 * impatience);
        let least_gap = self.params.min_gap - (self.params.min_gap - 1.0) * impatience;
        let room = |speed: f32| {
            least_gap + speed * safety_time + speed * speed / (2.0 * self.params.comfort_decel)
        };
        let place = {
            let traffic = self.traffic();
            let queue = &self.queues[first.0 as usize];
            let place = queue
                .iter()
                .take_while(|&&other| traffic.get(other).motion.pos > pos)
                .count();
            let ahead = place.checked_sub(1).map(|ahead| traffic.get(queue[ahead]));
            if ahead.is_some_and(|ahead| {
                ahead.motion.pos - ahead.motion.length()
                    < pos
                        + self.params.min_gap
                        + traffic.extra_gap(first, class, ahead.motion.class)
            }) {
                return Err(SpawnError::Blocked);
            }
            let blocked = match queue.get(place) {
                Some(&behind) => {
                    let motion = traffic.get(behind).motion;
                    let extra = traffic.extra_gap(first, motion.class, class);
                    let room = if extra > 0. {
                        room(motion.speed).max(self.params.min_gap) + extra
                    } else {
                        room(motion.speed)
                    };
                    rear - motion.pos < room || !traffic.can_follow(behind, rear, 0.0, class)
                }
                // Nobody behind on this lane: look at who is about to drive
                // onto it through the junction at its start. Pulling out is
                // joining their stream, so leave the gap of a merge.
                None => {
                    let limit = edge.speed_limit;
                    let clear_in = traffic.time_to_cover(MERGE_CLEARANCE, 0.0, limit) + safety_time;
                    let from_lane_start = rear - edge.lane_start();
                    let joining = |exit: Option<EdgeId>| exit == Some(first);
                    traffic.approaching(edge.from, clear_in, |other| {
                        let beyond = traffic.turn_length(other.edge, first) + from_lane_start;
                        joining(other.exit) && other.arrives_in + beyond / limit <= clear_in
                    }) || traffic
                        .crossing(edge.from)
                        .filter(|other| joining(Some(other.movement.exit)))
                        .any(|other| {
                            let apart = other.to_clear - VEHICLE_LENGTH + from_lane_start;
                            apart / limit <= clear_in
                        })
                }
            };
            if blocked || traffic.takes_room(first, pos) {
                return Err(SpawnError::Blocked);
            }
            place
        };

        let share = (edge.length - pos) / edge.length;
        let mut route = Route {
            bus,
            edges: route,
            leg: 0,
            stop,
            drive: None,
            gate_exit: false,
            let_in: None,
        };
        settle_next(&self.graph, &mut route);
        let vehicle = self.entities.spawn((
            route,
            Motion {
                pos,
                speed: 0.0,
                shift: 0.0,
                class,
            },
            GiveWay::default(),
            Trip {
                spawn_tick: self.tick,
                entered_tick: self.tick,
                share,
                legs: Vec::new(),
            },
        ));
        self.vehicle_count += 1;
        self.queues[first.0 as usize].insert(place, vehicle);
        Ok(vehicle)
    }
}
