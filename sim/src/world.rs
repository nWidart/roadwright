//! The moving traffic: vehicles following their routes over the graph in
//! fixed time steps.
//!
//! A vehicle's position is a distance along the edge it is on. Up to the end
//! of the lane it is on the lane. Beyond that it is in the junction, on the
//! turn towards its next edge, and at the end of the turn it moves onto that
//! edge. It stays in the queue of the edge it came from while it turns, so
//! that the vehicle behind keeps clear of it.
//!
//! At a junction the first vehicle still on each approach decides whether to
//! go. It waits at the end of its lane while a vehicle whose path conflicts
//! with its own is in the junction, or while one that it must give way to
//! could arrive before it has got clear. Drivers who are both standing at the
//! ends of their lanes go in the order they stopped, which settles the case
//! where everyone is giving way to someone.
//!
//! Drivers slow down for bends, for turns, and for a lower speed limit ahead,
//! braking gently and in good time.
//!
//! A trip can start and end part-way along a road, at the door of a building.
//! The driver pulls out when there is room in the traffic, and slows right
//! down to pull in at the other end.
//!
//! The roads can change under the traffic. A vehicle on a road that was
//! replaced by another in the same place, as when a road is cut in two to
//! make a junction, carries on along the new one. A vehicle on a road that was
//! taken away goes with it. Every other vehicle whose route used the old road
//! finds a new way, or leaves if there is none.
//!
//! Known limits: a driver looks only one junction ahead and only at vehicles
//! already on an approach to it, and a vehicle enters a junction without
//! checking that there is room to leave it on the far side.

use std::collections::{HashMap, VecDeque};

use glam::Vec2;
use hecs::Entity;

use crate::graph::{EdgeId, Edit, Graph, NodeId, SegmentId};
use crate::idm::{self, IdmParams, Leader};
use crate::junction::{self, Movement};
use crate::route::{Way, shortest_route};
use crate::vehicle::{GiveWay, Leg, Motion, Route, Trip};

/// Length of one simulation step, s.
pub const DT: f32 = 0.1;
pub const VEHICLE_LENGTH: f32 = 4.5;
/// How far ahead along its route a driver looks for a vehicle to follow, m.
/// Enough to brake comfortably from 90 km/h for a stopped queue.
const LOOKAHEAD: f32 = 300.0;
/// How far short of the end of its lane a waiting vehicle stops, m.
const STOP_MARGIN: f32 = 0.5;
/// How far into the lane it joins a vehicle must be before the next vehicle
/// in that stream arrives, so that one need not brake hard, m.
const MERGE_CLEARANCE: f32 = 15.0;
/// Spare time a driver wants between getting clear and the arrival of a
/// vehicle with right of way, s.
const SAFETY_TIME: f32 = 1.0;
/// The hardest a driver will brake to stop for a junction, m/s². One who
/// would need more is past the point of no return and keeps going.
const HARD_BRAKING: f32 = 6.0;
/// The braking a driver uses to slow down for a bend, a turn or a lower
/// speed limit, m/s². They start when it takes this much, and no sooner.
const EASY_BRAKING: f32 = 1.5;
/// The speed at which a driver pulls off the road at the end of a trip, m/s.
const PARKING_SPEED: f32 = 3.0;
/// How far each vehicle that drives a lane moves the time lost on the lane
/// towards the time it lost there itself, as a share of the difference.
const DELAY_WEIGHT: f32 = 0.3;
/// The least of a lane that a vehicle has to drive, as a share of its
/// length, for its time there to say how slow the lane is. One that pulled
/// out of a drive part way along says little.
const MOST_OF_A_LANE: f32 = 0.9;
/// Time after which a delay that no vehicle has met again counts half, s.
/// A rush hour lasts about a hundred seconds, so this shows the last few
/// minutes of a game day and forgets a jam soon after it clears.
const DELAY_HALF_LIFE: f32 = 60.0;
/// Below this speed a vehicle counts as standing, m/s.
const CRAWL: f32 = 0.5;
/// How far a new lane may lie from where a vehicle is and still count as the
/// same place, m.
const SAME_PLACE: f32 = 0.5;
/// Stands in for the step a driver stopped in while they are still rolling up
/// to the end of the lane, so that they sort after every driver already
/// standing.
const STILL_ROLLING: u64 = u64::MAX;

#[derive(Clone, Debug, PartialEq)]
pub struct Arrival {
    pub vehicle: Entity,
    /// Time from spawn to reaching the end of the route, s.
    pub travel_time: f32,
    /// The edges driven on the way, with how long each took.
    pub legs: Vec<Leg>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnError {
    /// The route is empty, names an edge that does not exist or was removed,
    /// has two consecutive edges that do not meet, or ends before it starts.
    InvalidRoute,
    /// There is no safe gap: another vehicle is too close to where this one
    /// would start, or is coming up behind too fast.
    Blocked,
}

/// What traffic has lately lost on one lane.
#[derive(Clone, Copy, Debug, Default)]
struct Delay {
    /// Time lost beyond driving the lane at its speed limit, s: a moving
    /// average over the vehicles that drove it, as it stood at `tick`.
    lost: f32,
    /// The step in which a vehicle last left the lane.
    tick: u64,
}

pub struct World {
    graph: Graph,
    params: IdmParams,
    tick: u64,
    entities: hecs::World,
    vehicle_count: usize,
    /// Vehicles on each edge, front first. Vehicles do not overtake, so the
    /// order only changes at the two ends.
    queues: Vec<VecDeque<Entity>>,
    /// What traffic has lately lost on each edge.
    delays: Vec<Delay>,
    /// Scratch space for one step.
    decisions: Vec<(Entity, Decision)>,
    arrivals: Vec<Arrival>,
    hardest_braking: f32,
    /// Changes made to the roads, oldest first, and those taken back, the
    /// first one taken back last.
    done: Vec<Edit>,
    undone: Vec<Edit>,
    road_changes: u32,
}

impl World {
    pub fn new(graph: Graph) -> Self {
        let queues = (0..graph.edge_count()).map(|_| VecDeque::new()).collect();
        Self {
            delays: vec![Delay::default(); graph.edge_count()],
            graph,
            params: IdmParams::default(),
            tick: 0,
            entities: hecs::World::new(),
            vehicle_count: 0,
            queues,
            decisions: Vec::new(),
            arrivals: Vec::new(),
            hardest_braking: 0.0,
            done: Vec::new(),
            undone: Vec::new(),
            road_changes: 0,
        }
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Everything that lives in the world, for queries. A vehicle carries
    /// `Route`, `Motion`, `GiveWay` and `Trip`.
    pub fn entities(&self) -> &hecs::World {
        &self.entities
    }

    /// Simulated time since the start, s.
    pub fn time(&self) -> f32 {
        self.tick as f32 * DT
    }

    /// Steps taken since the start.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn vehicle_count(&self) -> usize {
        self.vehicle_count
    }

    /// Vehicles that reached the end of their route during the last step.
    pub fn arrivals(&self) -> &[Arrival] {
        &self.arrivals
    }

    /// The strongest deceleration any vehicle went through in the last step,
    /// m/s². Around 2 is comfortable; above 9.8 is more than a car can do and
    /// means a vehicle was stopped dead to prevent an overlap.
    pub fn hardest_braking(&self) -> f32 {
        self.hardest_braking
    }

    /// Where a vehicle's front bumper is and the unit direction it faces.
    pub fn place(&self, route: &Route, motion: &Motion) -> (Vec2, Vec2) {
        self.graph.place(route.edge(), route.next(), motion.pos)
    }

    /// Where the rest of a vehicle's route runs, as a line from its front
    /// bumper to where its trip ends. `None` if there is no such vehicle.
    pub fn route_ahead(&self, vehicle: Entity) -> Option<Vec<Vec2>> {
        let route = self.entities.get::<&Route>(vehicle).ok()?;
        let motion = self.entities.get::<&Motion>(vehicle).ok()?;
        let mut line = Vec::new();
        for leg in route.leg..route.edges.len() {
            let lane = self.graph.edge(route.edges[leg]);
            let from = if leg == route.leg {
                motion.pos
            } else {
                lane.lane_start()
            };
            let Some(&next) = route.edges.get(leg + 1) else {
                let stop = route.stop.unwrap_or(lane.lane_end());
                line.extend(lane.path.stretch(from.min(stop), stop));
                break;
            };
            if from < lane.lane_end() {
                line.extend(lane.path.stretch(from, lane.lane_end()));
            }
            if let Some(turn) = self.graph.turn(route.edges[leg], next) {
                let into_turn = (from - lane.lane_end()).clamp(0.0, turn.length);
                line.extend(turn.path.stretch(into_turn, turn.length));
            }
        }
        Some(line)
    }

    /// Puts a stationary vehicle at the start of `route`, with its rear
    /// bumper where the first lane leaves its junction. It drives to the end
    /// of the last lane and leaves there.
    pub fn spawn(&mut self, route: Vec<EdgeId>) -> Result<Entity, SpawnError> {
        self.spawn_at(route, None, None)
    }

    /// Puts a stationary vehicle on the road where `way` starts, as one that
    /// pulls out of a drive. It pulls off the road again where the way ends.
    pub fn spawn_way(&mut self, way: Way) -> Result<Entity, SpawnError> {
        self.spawn_at(way.edges, Some(way.start), Some(way.stop))
    }

    fn spawn_at(
        &mut self,
        route: Vec<EdgeId>,
        start: Option<f32>,
        stop: Option<f32>,
    ) -> Result<Entity, SpawnError> {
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
            .unwrap_or(edge.lane_start() + VEHICLE_LENGTH)
            .clamp(0.0, edge.lane_end());
        if route.len() == 1 && stop.is_some_and(|stop| stop <= pos) {
            return Err(SpawnError::InvalidRoute);
        }
        let rear = pos - VEHICLE_LENGTH;
        // The room a driver coming up behind at `speed` needs to slow down
        // comfortably for a vehicle that has just pulled out.
        let room = |speed: f32| {
            self.params.min_gap
                + speed * SAFETY_TIME
                + speed * speed / (2.0 * self.params.comfort_decel)
        };
        let place = {
            let traffic = self.traffic();
            let queue = &self.queues[first.0 as usize];
            let place = queue
                .iter()
                .take_while(|&&other| traffic.get(other).motion.pos > pos)
                .count();
            let ahead = place.checked_sub(1).map(|ahead| traffic.get(queue[ahead]));
            if ahead
                .is_some_and(|ahead| ahead.motion.pos - VEHICLE_LENGTH < pos + self.params.min_gap)
            {
                return Err(SpawnError::Blocked);
            }
            let blocked = match queue.get(place) {
                Some(&behind) => {
                    let behind = traffic.get(behind).motion;
                    rear - behind.pos < room(behind.speed)
                }
                // Nobody behind on this lane: look at who is about to drive
                // onto it through the junction at its start. Pulling out is
                // joining their stream, so leave the gap of a merge.
                None => {
                    let limit = edge.speed_limit;
                    let clear_in = traffic.time_to_cover(MERGE_CLEARANCE, 0.0, limit) + SAFETY_TIME;
                    let from_lane_start = rear - edge.lane_start();
                    let joining = |exit: Option<EdgeId>| exit == Some(first);
                    traffic
                        .approaching(edge.from, clear_in)
                        .filter(|other| joining(other.route.next()))
                        .any(|other| {
                            let beyond = traffic.turn_length(other.route) + from_lane_start;
                            other.arrives_in + beyond / limit <= clear_in
                        })
                        || traffic
                            .crossing(edge.from)
                            .filter(|other| joining(Some(other.movement.exit)))
                            .any(|other| {
                                let apart = other.to_clear - VEHICLE_LENGTH + from_lane_start;
                                apart / limit <= clear_in
                            })
                }
            };
            if blocked {
                return Err(SpawnError::Blocked);
            }
            place
        };

        let share = (edge.length - pos) / edge.length;
        let vehicle = self.entities.spawn((
            Route {
                edges: route,
                leg: 0,
                stop,
            },
            Motion { pos, speed: 0.0 },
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

    /// Advances the simulation by `DT`.
    pub fn step(&mut self) {
        self.arrivals.clear();
        self.hardest_braking = 0.0;

        // Every driver decides from the same snapshot, then all move at once.
        let mut decisions = std::mem::take(&mut self.decisions);
        {
            let traffic = self.traffic();
            for (edge_index, queue) in self.queues.iter().enumerate() {
                let edge = EdgeId(edge_index as u32);
                decisions.extend(
                    queue
                        .iter()
                        .enumerate()
                        .map(|(place, &id)| (id, traffic.decide(edge, place))),
                );
            }
        }
        // Vehicles whose front went past the end of the lane in this step,
        // and those that reached the end of their route.
        let mut entering: Vec<(Entity, Movement)> = Vec::new();
        let mut arrived: Vec<(Entity, EdgeId)> = Vec::new();
        for (id, decision) in decisions.drain(..) {
            let (route, motion, give_way) = self
                .entities
                .query_one_mut::<(&Route, &mut Motion, &mut GiveWay)>(id)
                .expect("queued vehicle exists");
            let (distance, speed) = idm::integrate(motion.speed, decision.accel, DT);
            self.hardest_braking = self.hardest_braking.max((motion.speed - speed) / DT);
            let lane_end = self.graph.edge(route.edge()).lane_end();
            if let Some(exit) = route.next()
                && motion.pos <= lane_end
                && motion.pos + distance > lane_end
            {
                let entry = route.edge();
                entering.push((id, Movement { entry, exit }));
            }
            motion.pos += distance;
            motion.speed = speed;
            if route.next().is_none()
                && motion.pos >= route.stop.map_or(lane_end, |stop| stop.min(lane_end))
            {
                arrived.push((id, route.edge()));
            }
            give_way.holding_back = decision.holds_back;
            if decision.holds_back && speed < CRAWL && give_way.waiting_since.is_none() {
                give_way.waiting_since = Some(self.tick);
            }
        }
        self.decisions = decisions;
        self.tick += 1;
        for (id, edge) in arrived {
            self.arrive(id, edge);
        }

        // One look at all traffic to find who has to be held at the end of a
        // lane after all, and which edges have a vehicle that is done with
        // them.
        let (kept_out, finished): (Vec<Entity>, Vec<EdgeId>) = {
            let traffic = self.traffic();
            // Last resort, when giving way did not keep a vehicle out of the
            // way of one that is in the junction.
            let kept_out = entering
                .into_iter()
                .filter(|&(_, movement)| traffic.junction_occupied(movement, 0.0))
                .map(|(id, _)| id)
                .collect();
            let finished = (0..self.queues.len() as u32)
                .map(EdgeId)
                .filter(|&edge| {
                    self.queues[edge.0 as usize].front().is_some_and(|&first| {
                        let first = traffic.get(first);
                        first.route.next().is_some()
                            && first.motion.pos >= traffic.end_of_leg(first.route)
                    })
                })
                .collect();
            (kept_out, finished)
        };
        for id in kept_out {
            let (route, motion) = self
                .entities
                .query_one_mut::<(&Route, &mut Motion)>(id)
                .expect("queued vehicle exists");
            // Stop it dead rather than let two paths cross.
            self.hardest_braking = self.hardest_braking.max(motion.speed / DT);
            motion.pos = self.graph.edge(route.edge()).lane_end();
            motion.speed = 0.0;
        }
        for edge in finished {
            self.move_off_edge(edge);
        }
    }

    /// Takes a vehicle that has reached the end of its route off the road.
    fn arrive(&mut self, id: Entity, edge: EdgeId) {
        let queue = &mut self.queues[edge.0 as usize];
        let place = queue
            .iter()
            .position(|&other| other == id)
            .expect("vehicle is on its edge");
        queue.remove(place);
        let (mut trip, motion) = self
            .entities
            .remove::<(Trip, Motion)>(id)
            .expect("vehicle has a trip");
        self.entities.despawn(id).expect("queued vehicle exists");
        self.vehicle_count -= 1;
        // The last edge counts as far as the vehicle drove along it.
        let length = self.graph.edge(edge).length;
        trip.legs.push(Leg {
            edge,
            seconds: (self.tick - trip.entered_tick) as f32 * DT,
            share: (trip.share - (length - motion.pos) / length).max(0.0),
        });
        self.arrivals.push(Arrival {
            vehicle: id,
            travel_time: (self.tick - trip.spawn_tick) as f32 * DT,
            legs: trip.legs,
        });
    }

    /// Moves vehicles that have finished their turn out of `edge` onto their
    /// next edge.
    fn move_off_edge(&mut self, edge: EdgeId) {
        while let Some(&id) = self.queues[edge.0 as usize].front() {
            let (end, overshoot, speed, next) = {
                let traffic = self.traffic();
                let vehicle = traffic.get(id);
                let end = traffic.end_of_leg(vehicle.route);
                if vehicle.motion.pos < end {
                    break;
                }
                (
                    end,
                    vehicle.motion.pos - end,
                    vehicle.motion.speed,
                    vehicle.route.next(),
                )
            };

            // One at the end of its route is on its way off the road.
            let Some(next) = next else {
                break;
            };

            let lane = self.graph.edge(next);
            let entry = (lane.lane_start() + overshoot).min(lane.lane_end());
            let no_room = self
                .traffic()
                .rear_of_last(next)
                .is_some_and(|rear| rear <= entry);
            let (route, motion, give_way, trip) = self
                .entities
                .query_one_mut::<(&mut Route, &mut Motion, &mut GiveWay, &mut Trip)>(id)
                .expect("queued vehicle exists");
            if no_room {
                // Last resort, when following did not keep the vehicle back:
                // stop it dead at the end of the turn rather than let two
                // overlap.
                self.hardest_braking = self.hardest_braking.max(speed / DT);
                motion.pos = end;
                motion.speed = 0.0;
                break;
            }
            let seconds = (self.tick - trip.entered_tick) as f32 * DT;
            let driven = trip.share;
            trip.legs.push(Leg {
                edge,
                seconds,
                share: trip.share,
            });
            trip.entered_tick = self.tick;
            trip.share = 1.0;
            route.leg += 1;
            motion.pos = entry;
            *give_way = GiveWay::default();
            self.queues[edge.0 as usize].pop_front();
            self.queues[next.0 as usize].push_back(id);
            if driven >= MOST_OF_A_LANE {
                let lost = (seconds - driven * self.graph.free_flow_time(edge)).max(0.0);
                let was = self.remembered_delay(edge);
                self.delays[edge.0 as usize] = Delay {
                    lost: was + DELAY_WEIGHT * (lost - was),
                    tick: self.tick,
                };
            }
        }
    }

    /// What vehicles that left a lane lost on it, less what has faded since
    /// the last of them, s.
    fn remembered_delay(&self, edge: EdgeId) -> f32 {
        let delay = self.delays[edge.0 as usize];
        let since = (self.tick - delay.tick) as f32 * DT;
        delay.lost * 0.5f32.powf(since / DELAY_HALF_LIFE)
    }

    /// How much time traffic is losing on a lane now, beyond driving it at
    /// its speed limit, s. It follows the vehicles that lately drove the
    /// lane from end to end, and fades when none do. A vehicle that is held up on the
    /// lane counts as soon as it has lost more than those before it, so a
    /// lane that nothing gets out of shows as slow too.
    pub fn delay(&self, edge: EdgeId) -> f32 {
        let empty = self.graph.free_flow_time(edge);
        let held_up = self.queues[edge.0 as usize]
            .iter()
            .filter_map(|&id| {
                let trip = self.entities.get::<&Trip>(id).ok()?;
                let route = self.entities.get::<&Route>(id).ok()?;
                // One that pulled out part way along, or is pulling in, is
                // slow for reasons of its own.
                let passing = trip.share >= MOST_OF_A_LANE
                    && (route.stop.is_none() || route.next().is_some());
                passing.then(|| (self.tick - trip.entered_tick) as f32 * DT - trip.share * empty)
            })
            .fold(0.0, f32::max);
        self.remembered_delay(edge).max(held_up)
    }

    /// Changes the road network. `change` makes the change and returns the
    /// record of what it did, with anything else the caller wants back.
    /// Traffic is moved to fit, and the change can be undone.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> (Edit, T)) -> T {
        let (edit, result) = change(&mut self.graph);
        if !edit.is_empty() {
            self.settle(&edit.removed_segments, &edit.added_segments);
            self.done.push(edit);
            self.undone.clear();
        }
        result
    }

    /// Takes back the latest change to the roads. Returns whether there was
    /// one. Vehicles that a change removed do not come back.
    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.done.pop() else {
            return false;
        };
        self.graph.revert(&edit);
        self.settle(&edit.added_segments, &edit.removed_segments);
        self.undone.push(edit);
        true
    }

    /// Makes the change that was last taken back again. Returns whether
    /// there was one.
    pub fn redo(&mut self) -> bool {
        let Some(edit) = self.undone.pop() else {
            return false;
        };
        self.graph.apply(&edit);
        self.settle(&edit.removed_segments, &edit.added_segments);
        self.done.push(edit);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Goes up every time the roads change, whichever way.
    pub fn road_changes(&self) -> u32 {
        self.road_changes
    }

    /// Fits the traffic to roads that have just changed: the segments in
    /// `dead` went and those in `born` came.
    fn settle(&mut self, dead: &[SegmentId], born: &[SegmentId]) {
        self.road_changes += 1;
        self.queues
            .resize_with(self.graph.edge_count(), VecDeque::new);
        self.delays
            .resize(self.graph.edge_count(), Delay::default());
        let edges_of = |segments: &[SegmentId]| -> Vec<EdgeId> {
            segments
                .iter()
                .flat_map(|&segment| self.graph.segment(segment).edges())
                .collect()
        };
        let (dead, born) = (edges_of(dead), edges_of(born));

        // Vehicles on a road that went move to a new one in the same place.
        let mut moved: HashMap<Entity, (EdgeId, f32)> = HashMap::new();
        let mut gone: Vec<Entity> = Vec::new();
        for &edge in &dead {
            let old = &self.graph.edge(edge).path;
            for id in std::mem::take(&mut self.queues[edge.0 as usize]) {
                let motion = self
                    .entities
                    .query_one_mut::<&mut Motion>(id)
                    .expect("queued vehicle exists");
                let (point, direction) = (old.point_at(motion.pos), old.direction_at(motion.pos));
                match same_place(&self.graph, &born, point, direction) {
                    Some((edge, pos)) => {
                        motion.pos = pos;
                        moved.insert(id, (edge, pos));
                    }
                    None => gone.push(id),
                }
            }
        }

        // Anyone whose way ahead is no longer there finds another to where
        // they were going.
        let graph = &self.graph;
        let vehicles = self
            .entities
            .query_mut::<(Entity, &mut Route, &Motion, &mut Trip)>();
        for (id, route, motion, trip) in vehicles {
            let here = moved.get(&id).map(|&(edge, _)| edge);
            let intact = route.edges[route.leg..]
                .iter()
                .all(|&edge| graph.edge_is_live(edge));
            // A vehicle that is in `gone` already is on a dead edge.
            if intact || (here.is_none() && !graph.edge_is_live(route.edge())) {
                continue;
            }
            let last = *route.edges.last().expect("not empty");
            let goal = if graph.edge_is_live(last) {
                Some((last, route.stop))
            } else {
                // The end of the trip moves with the road, as the vehicle does.
                let old = &graph.edge(last).path;
                let at = route.stop.unwrap_or(old.length());
                same_place(graph, &born, old.point_at(at), old.direction_at(at))
                    .map(|(edge, pos)| (edge, route.stop.map(|_| pos)))
            };
            let here = here.unwrap_or(route.edge());
            let leave = graph.edge(here).to;
            let quickest =
                |to: NodeId| shortest_route(graph, leave, to, |edge| graph.free_flow_time(edge));
            let rest = match goal {
                Some((goal, stop)) if goal == here && stop.is_none_or(|stop| stop > motion.pos) => {
                    Some((Vec::new(), stop))
                }
                Some((goal, stop)) => quickest(graph.edge(goal).from).map(|mut rest| {
                    rest.push(goal);
                    (rest, stop)
                }),
                // The last road is gone. A trip to the end of it can still
                // get to where that was; one to a door on it cannot.
                None => Some(graph.edge(last).to)
                    .filter(|&end| route.stop.is_none() && graph.node_is_live(end))
                    .and_then(quickest)
                    .map(|rest| (rest, None)),
            };
            let Some((rest, stop)) = rest else {
                gone.push(id);
                continue;
            };
            if moved.contains_key(&id) {
                route.edges = vec![here];
                route.leg = 0;
                trip.share = 1.0 - motion.pos / graph.edge(here).length;
            } else {
                route.edges.truncate(route.leg + 1);
            }
            route.edges.extend(rest);
            route.stop = stop;
        }

        for &id in &gone {
            self.entities.despawn(id).expect("vehicle exists");
            self.vehicle_count -= 1;
        }
        if !gone.is_empty() {
            for queue in &mut self.queues {
                queue.retain(|id| !gone.contains(id));
            }
        }
        // Front first, as on every edge.
        let mut moved: Vec<(Entity, EdgeId, f32)> = moved
            .into_iter()
            .filter(|(id, _)| !gone.contains(id))
            .map(|(id, (edge, pos))| (id, edge, pos))
            .collect();
        moved.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        for (id, edge, _) in moved {
            self.queues[edge.0 as usize].push_back(id);
        }
    }

    /// A read-only view of all vehicles, for the questions drivers ask.
    fn traffic(&self) -> Traffic<'_> {
        Traffic {
            graph: &self.graph,
            params: &self.params,
            queues: &self.queues,
            vehicles: self.entities.view(),
        }
    }
}

/// The lane among `edges` that runs through `point` in `direction`, and how
/// far along it the point is.
fn same_place(
    graph: &Graph,
    edges: &[EdgeId],
    point: Vec2,
    direction: Vec2,
) -> Option<(EdgeId, f32)> {
    edges
        .iter()
        .filter_map(|&edge| {
            let path = &graph.edge(edge).path;
            let (along, apart) = path.nearest_within(point, SAME_PLACE)?;
            (path.direction_at(along).dot(direction) > 0.5).then_some((edge, along, apart))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(edge, along, _)| (edge, along))
}

/// What a driver has decided to do in the current step.
#[derive(Clone, Copy)]
struct Decision {
    accel: f32,
    /// Holding back for the junction ahead.
    holds_back: bool,
}

/// How fast a driver wants to go, given the road ahead.
#[derive(Clone, Copy)]
struct Pace {
    /// The speed to aim for here and now, m/s.
    desired: f32,
    /// The most to accelerate by, so as to be slow enough for what is coming,
    /// m/s². Negative means brake.
    most_accel: f32,
}

impl Pace {
    /// Takes account of a stretch that should be driven no faster than
    /// `limit`, which starts `from` metres ahead of a vehicle at `speed`.
    /// Negative `from` means the vehicle is in it.
    fn slow_for(&mut self, limit: f32, from: f32, speed: f32) {
        // The fastest from which easy braking still gets down to the limit
        // in time. Aiming for no more keeps the driver from speeding up into
        // the stretch.
        let in_time = (limit * limit + 2.0 * EASY_BRAKING * from.max(0.0)).sqrt();
        self.desired = self.desired.min(in_time);
        if speed > in_time && from > 0.0 {
            // Already faster than that: brake steadily, as hard as it takes.
            let needed = (speed * speed - limit * limit) / (2.0 * from.max(0.5));
            self.most_accel = self.most_accel.min(-needed.min(HARD_BRAKING));
        }
    }
}

/// The parts of a vehicle that other drivers can see.
#[derive(Clone, Copy)]
struct Vehicle<'a> {
    route: &'a Route,
    motion: &'a Motion,
    give_way: &'a GiveWay,
}

impl Vehicle<'_> {
    /// The driver's place among those holding back for a junction, lowest
    /// first: the step they came to a stand in, or `STILL_ROLLING`. `None`
    /// for a driver who is not holding back.
    fn turn_in_line(&self) -> Option<u64> {
        match self.give_way.waiting_since {
            Some(since) => Some(since),
            None if self.give_way.holding_back => Some(STILL_ROLLING),
            None => None,
        }
    }
}

/// A vehicle driving towards a junction that it has not yet entered.
struct Approaching<'a> {
    id: Entity,
    vehicle: Vehicle<'a>,
    route: &'a Route,
    edge: EdgeId,
    /// The soonest it can reach the end of its lane, s.
    arrives_in: f32,
}

/// A vehicle with some part of it in a junction.
struct Crossing {
    movement: Movement,
    /// How far it has to go before its rear bumper is out, m.
    to_clear: f32,
    speed: f32,
    /// Whether its front is already on the lane it is leaving by.
    on_exit: bool,
}

/// The state of all traffic at the start of a step.
struct Traffic<'w> {
    graph: &'w Graph,
    params: &'w IdmParams,
    queues: &'w [VecDeque<Entity>],
    vehicles: hecs::ViewBorrow<'w, (&'w Route, &'w Motion, &'w GiveWay)>,
}

impl Traffic<'_> {
    fn get(&self, id: Entity) -> Vehicle<'_> {
        let (route, motion, give_way) = self.vehicles.get(id).expect("queued vehicle exists");
        Vehicle {
            route,
            motion,
            give_way,
        }
    }

    /// Length of the turn from the edge a route is on to its next edge. Zero
    /// at the end of the route.
    fn turn_length(&self, route: &Route) -> f32 {
        route
            .next()
            .and_then(|next| self.graph.turn(route.edge(), next))
            .map_or(0.0, |turn| turn.length)
    }

    /// The position on its current edge at which a vehicle on `route` that
    /// has further to go is done with it: at the end of the turn onto the
    /// next edge.
    fn end_of_leg(&self, route: &Route) -> f32 {
        self.graph.edge(route.edge()).lane_end() + self.turn_length(route)
    }

    /// What the driver at `place` in the queue of `edge` does this step.
    fn decide(&self, edge_id: EdgeId, place: usize) -> Decision {
        let queue = &self.queues[edge_id.0 as usize];
        let id = queue[place];
        let me = self.get(id);
        let pace = self.pace(me);
        let accel_behind =
            |leader| idm::acceleration(self.params, me.motion.speed, pace.desired, leader);

        let mut accel = accel_behind(self.leader(edge_id, place)).min(pace.most_accel);
        if place > 0 {
            // The one in front on this lane may be turning off another way.
            // Mind the last vehicle on the lane this driver is making for.
            accel = accel.min(accel_behind(self.last_on_next_edge(me)));
        }
        // The one who decides at the junction is the first who is not in it.
        let lane_end = self.graph.edge(edge_id).lane_end();
        let in_junction = |place: usize| self.get(queue[place]).motion.pos > lane_end;
        let first_to_arrive = !in_junction(place) && (place == 0 || in_junction(place - 1));
        if !first_to_arrive || !self.must_give_way(id, me) {
            return Decision {
                accel,
                holds_back: false,
            };
        }
        // Drive as if a standing vehicle had its rear bumper just far enough
        // ahead that this one comes to rest short of the end of the lane.
        let stop_line = Leader {
            gap: lane_end - me.motion.pos - STOP_MARGIN + self.params.min_gap,
            speed: 0.0,
        };
        // Close to the line the model asks for far more braking than it takes
        // to stop there. A driver who holds back can always stop with hard
        // braking, so that is the most they use.
        let to_stop = accel_behind(Some(stop_line)).max(-HARD_BRAKING);
        Decision {
            accel: accel.min(to_stop),
            holds_back: true,
        }
    }

    /// How fast the driver wants to go: the speed limit, less for a bend or a
    /// turn they are in, and slowing in time for one that is coming.
    fn pace(&self, me: Vehicle) -> Pace {
        let (route, speed) = (me.route, me.motion.speed);
        let mut pace = Pace {
            desired: self.graph.edge(route.edge()).speed_limit,
            most_accel: f32::INFINITY,
        };
        // Nothing further off than this needs slowing for yet.
        let horizon = speed * speed / EASY_BRAKING;
        // Where the edge being looked at starts, as a distance ahead.
        let mut start = -me.motion.pos;
        for leg in route.leg..route.edges.len() {
            let edge = self.graph.edge(route.edges[leg]);
            for bend in &edge.bends {
                if bend.to + start > 0.0 {
                    pace.slow_for(bend.speed, bend.from + start, speed);
                }
            }
            let Some(&next) = route.edges.get(leg + 1) else {
                if let Some(stop) = route.stop {
                    pace.slow_for(PARKING_SPEED, start + stop, speed);
                }
                break;
            };
            let Some(turn) = self.graph.turn(route.edges[leg], next) else {
                break;
            };
            let turn_start = start + edge.lane_end();
            let lane = self.graph.edge(next);
            if turn_start + turn.length > 0.0 {
                pace.slow_for(turn.speed, turn_start, speed);
            }
            pace.slow_for(lane.speed_limit, turn_start + turn.length, speed);
            start = turn_start + turn.length - lane.lane_start();
            if start > horizon {
                break;
            }
        }
        pace
    }

    /// Whether the first vehicle to arrive at the end of an edge has to hold
    /// back for the junction there.
    fn must_give_way(&self, id: Entity, me: Vehicle) -> bool {
        let Some(exit) = me.route.next() else {
            return false;
        };
        let movement = Movement {
            entry: me.route.edge(),
            exit,
        };
        let Some(turn) = self.graph.turn(movement.entry, exit) else {
            return false;
        };
        let edge = self.graph.edge(movement.entry);
        let to_junction = edge.lane_end() - me.motion.pos;
        let speed = me.motion.speed;
        if speed * speed > 2.0 * HARD_BRAKING * to_junction {
            return false; // Too late to stop.
        }
        let arrive_in = self.time_to_cover(to_junction, speed, edge.speed_limit);
        if self.junction_occupied(movement, arrive_in) {
            return true;
        }

        // Through the junction no faster than the turn allows.
        let turn_speed = edge.speed_limit.min(turn.speed);
        let clear_in = |clearance| {
            arrive_in
                + self.time_to_cover(turn.length + clearance, speed.min(turn_speed), turn_speed)
                + SAFETY_TIME
        };
        let (crossed_in, merged_in) = (clear_in(VEHICLE_LENGTH), clear_in(MERGE_CLEARANCE));
        self.approaching(edge.to, crossed_in.max(merged_in))
            .any(|other| {
                let Some(their_exit) = other.route.next() else {
                    return false;
                };
                let theirs = Movement {
                    entry: other.edge,
                    exit: their_exit,
                };
                let clear_in = if their_exit == exit {
                    merged_in
                } else {
                    crossed_in
                };
                other.arrives_in <= clear_in
                    && junction::conflict(self.graph, movement, theirs)
                    && self.gives_way_to((id, me, movement), (other.id, other.vehicle, theirs))
            })
    }

    /// Whether `me` gives way to `other`, given that their movements
    /// conflict. Two drivers who are both holding back for this junction go
    /// in the order they came to a stand, so one already standing goes before
    /// one still rolling up. Otherwise the rules of the road decide: a driver
    /// with right of way who is not holding back is never made to stop.
    fn gives_way_to(
        &self,
        (id, me, movement): (Entity, Vehicle, Movement),
        (their_id, other, theirs): (Entity, Vehicle, Movement),
    ) -> bool {
        match (me.turn_in_line(), other.turn_in_line()) {
            (Some(mine), Some(their)) if mine != their => mine > their,
            // Stopped in the same step: the rules could send them in circles.
            (Some(mine), Some(_)) if mine != STILL_ROLLING => id > their_id,
            _ => junction::gives_way(self.graph, movement, theirs),
        }
    }

    /// Whether a vehicle that would get in the way of `movement` will still
    /// be in the junction `seconds` from now, if it gets no faster.
    fn junction_occupied(&self, movement: Movement, seconds: f32) -> bool {
        let node = self.graph.edge(movement.entry).to;
        self.crossing(node).any(|other| {
            other.to_clear >= other.speed * seconds
                // One already on the same lane out is simply the vehicle to
                // follow.
                && !(other.on_exit && other.movement.exit == movement.exit)
                && junction::conflict(self.graph, movement, other.movement)
        })
    }

    /// Every vehicle with some part of it in the junction at `node`: those on
    /// a turn, and those whose rear has yet to follow them out.
    fn crossing(&self, node: NodeId) -> impl Iterator<Item = Crossing> + '_ {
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
                        movement: Movement { entry, exit },
                        to_clear: end - vehicle.motion.pos + VEHICLE_LENGTH,
                        speed: vehicle.motion.speed,
                        on_exit: false,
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
                        movement: Movement {
                            entry: vehicle.route.previous()?,
                            exit,
                        },
                        to_clear: clear_at - vehicle.motion.pos,
                        speed: vehicle.motion.speed,
                        on_exit: true,
                    })
                })
        });
        turning.chain(leaving)
    }

    /// Vehicles driving towards `node` that could reach the end of their lane
    /// within `seconds`. Left out, because they are not going anywhere yet: a
    /// standing vehicle that is not first on its lane, and every vehicle
    /// behind a driver who is holding back for this junction. Vehicles
    /// already in the junction are not approaching it.
    fn approaching(&self, node: NodeId, seconds: f32) -> impl Iterator<Item = Approaching<'_>> {
        self.graph.in_edges(node).iter().flat_map(move |&edge_id| {
            let edge = self.graph.edge(edge_id);
            let lane_end = edge.lane_end();
            let mut ahead_arrives_in: f32 = 0.0;
            let mut ahead_holds_back = false;
            self.queues[edge_id.0 as usize]
                .iter()
                .map(|&id| (id, self.get(id)))
                .skip_while(move |(_, vehicle)| vehicle.motion.pos > lane_end)
                .enumerate()
                .map_while(move |(place, (id, vehicle))| {
                    // Nobody arrives before the vehicle in front of them.
                    let arrives_in = self
                        .time_to_cover(
                            lane_end - vehicle.motion.pos,
                            vehicle.motion.speed,
                            edge.speed_limit,
                        )
                        .max(ahead_arrives_in);
                    if ahead_holds_back || arrives_in > seconds {
                        return None;
                    }
                    ahead_arrives_in = arrives_in;
                    ahead_holds_back = vehicle.turn_in_line().is_some();
                    let route = vehicle.route;
                    Some((
                        place,
                        Approaching {
                            id,
                            vehicle,
                            route,
                            edge: edge_id,
                            arrives_in,
                        },
                    ))
                })
                .filter(|(place, other)| *place == 0 || other.vehicle.motion.speed >= CRAWL)
                .map(|(_, other)| other)
        })
    }

    fn time_to_cover(&self, distance: f32, speed: f32, speed_limit: f32) -> f32 {
        idm::time_to_cover(distance, speed, self.params.max_accel, speed_limit)
    }

    /// The vehicle that the one at `place` in the queue of `edge` must follow.
    fn leader(&self, edge: EdgeId, place: usize) -> Option<Leader> {
        let queue = &self.queues[edge.0 as usize];
        let me = self.get(queue[place]);
        if place > 0 {
            let ahead = self.get(queue[place - 1]).motion;
            return Some(Leader {
                gap: ahead.pos - VEHICLE_LENGTH - me.motion.pos,
                speed: ahead.speed,
            });
        }
        // First on this edge: follow the last vehicle on the next occupied
        // edge of the route. `start` is where the edge being looked at
        // starts, as a distance ahead.
        let route = me.route;
        let mut start = -me.motion.pos;
        for leg in route.leg..route.edges.len() - 1 {
            let (from, onto) = (route.edges[leg], route.edges[leg + 1]);
            let turn = self.graph.turn(from, onto)?;
            start +=
                self.graph.edge(from).lane_end() + turn.length - self.graph.edge(onto).lane_start();
            if start > LOOKAHEAD {
                break;
            }
            if let Some(&last) = self.queues[onto.0 as usize].back() {
                let ahead = self.get(last).motion;
                return Some(Leader {
                    gap: start + ahead.pos - VEHICLE_LENGTH,
                    speed: ahead.speed,
                });
            }
        }
        None
    }

    /// The last vehicle on the edge that `me` takes next, as one to follow.
    fn last_on_next_edge(&self, me: Vehicle) -> Option<Leader> {
        let (from, onto) = (me.route.edge(), me.route.next()?);
        let &last = self.queues[onto.0 as usize].back()?;
        let turn = self.graph.turn(from, onto)?;
        let start = self.graph.edge(from).lane_end() + turn.length
            - self.graph.edge(onto).lane_start()
            - me.motion.pos;
        let ahead = self.get(last).motion;
        Some(Leader {
            gap: start + ahead.pos - VEHICLE_LENGTH,
            speed: ahead.speed,
        })
    }

    /// Position of the rear bumper of the last vehicle on `edge`.
    fn rear_of_last(&self, edge: EdgeId) -> Option<f32> {
        let &last = self.queues[edge.0 as usize].back()?;
        Some(self.get(last).motion.pos - VEHICLE_LENGTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::LANE_WIDTH;
    use crate::maps;
    use crate::route::shortest_route;
    use crate::testing::{EAST, NORTH, SOUTH, WEST, crossroads};

    /// A one-way street through `points`, and the route along all of it.
    fn street(graph: &mut Graph, points: &[(f32, f32)], speed: f32) -> (Vec<NodeId>, Vec<EdgeId>) {
        let nodes: Vec<NodeId> = points.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
        let route = nodes
            .windows(2)
            .map(|pair| graph.add_edge(pair[0], pair[1], speed))
            .collect();
        (nodes, route)
    }

    /// Panics if any vehicle overlaps the one ahead of it on the same edge.
    fn assert_no_overlap_within_edges(world: &World) {
        for (edge_index, queue) in world.queues.iter().enumerate() {
            for place in 1..queue.len() {
                let gap = world
                    .traffic()
                    .leader(EdgeId(edge_index as u32), place)
                    .unwrap()
                    .gap;
                assert!(
                    gap > 0.0,
                    "overlap of {gap} m on edge {edge_index} at {} s",
                    world.time()
                );
            }
        }
    }

    /// The most a car can brake, m/s². More means a vehicle was stopped dead.
    const FULL_BRAKING: f32 = 9.8;

    /// Panics if two vehicles whose paths conflict are inside one junction.
    /// Two that leave by the same lane may be, once the one in front is on it.
    fn assert_no_conflict_in_junctions(world: &World) {
        let traffic = world.traffic();
        for node in world.graph.live_nodes() {
            let crossing: Vec<Crossing> = traffic.crossing(node).collect();
            for (index, a) in crossing.iter().enumerate() {
                for b in &crossing[index + 1..] {
                    let following = a.movement.exit == b.movement.exit && (a.on_exit || b.on_exit);
                    assert!(
                        following || !junction::conflict(&world.graph, a.movement, b.movement),
                        "{:?} and {:?} cross together at {node:?} at {} s",
                        a.movement,
                        b.movement,
                        world.time()
                    );
                }
            }
        }
    }

    /// Steps for `seconds`, checking after each step that nothing overlaps.
    /// Returns the travel time of every arrival and the hardest braking seen.
    fn run_for(world: &mut World, seconds: f32) -> (Vec<f32>, f32) {
        let mut travel_times = Vec::new();
        let mut hardest_braking: f32 = 0.0;
        for _ in 0..(seconds / DT).round() as u32 {
            world.step();
            travel_times.extend(world.arrivals().iter().map(|arrival| arrival.travel_time));
            hardest_braking = hardest_braking.max(world.hardest_braking());
            assert_no_overlap_within_edges(world);
            assert_no_conflict_in_junctions(world);
            assert_turns_taken_slowly(world);
        }
        (travel_times, hardest_braking)
    }

    /// Panics if a vehicle is in a turn at well over the speed that is
    /// comfortable for it.
    fn assert_turns_taken_slowly(world: &World) {
        let graph = &world.graph;
        let mut vehicles = world.entities.query::<(&Route, &Motion)>();
        for (route, motion) in vehicles.iter() {
            let Some(turn) = route.next().and_then(|next| graph.turn(route.edge(), next)) else {
                continue;
            };
            let in_turn = motion.pos > graph.edge(route.edge()).lane_end();
            assert!(
                !in_turn || motion.speed <= 1.1 * turn.speed,
                "{} m/s round a turn for {} m/s at {} s",
                motion.speed,
                turn.speed,
                world.time()
            );
        }
    }

    #[test]
    fn drivers_slow_in_good_time_for_a_turn() {
        let roads = crossroads([14.0; 4]);
        // Driving east, then right into the street to the south.
        let route = roads.route(WEST, SOUTH);
        let turn_speed = roads.graph.turn(route[0], route[1]).unwrap().speed;
        let lane_end = roads.graph.edge(route[0]).lane_end();
        assert!((3.0..4.0).contains(&turn_speed), "{turn_speed} m/s");
        let mut world = World::new(roads.graph);
        let id = world.spawn(route).unwrap();

        let (mut fastest, mut fastest_in_turn, mut hardest_braking) = (0.0f32, 0.0f32, 0.0f32);
        let mut speed_after_turn = 0.0;
        while world.entities.contains(id) && world.time() < 200.0 {
            world.step();
            hardest_braking = hardest_braking.max(world.hardest_braking());
            let Ok((route, motion)) = world.entities.query_one_mut::<(&Route, &Motion)>(id) else {
                break;
            };
            fastest = fastest.max(motion.speed);
            if route.leg == 0 && motion.pos > lane_end {
                fastest_in_turn = fastest_in_turn.max(motion.speed);
            } else if route.leg == 1 {
                speed_after_turn = motion.speed;
            }
        }
        assert!(!world.entities.contains(id), "never arrived");
        // Up to speed on the way in, slow round the corner, and away again.
        assert!(fastest > 13.0, "only reached {fastest} m/s");
        assert!(
            fastest_in_turn > 2.5,
            "crawled round at {fastest_in_turn} m/s"
        );
        assert!(
            fastest_in_turn <= 1.05 * turn_speed,
            "{fastest_in_turn} m/s in the turn"
        );
        assert!(speed_after_turn > 13.0, "left at {speed_after_turn} m/s");
        assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
    }

    #[test]
    fn drivers_slow_in_good_time_for_a_bend_and_a_lower_limit() {
        // A fast road east, a 40 m radius bend to the south, then a slow street.
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = [(0.0, 0.0), (300.0, 0.0), (340.0, 40.0), (340.0, 300.0)]
            .iter()
            .map(|&(x, y)| graph.add_node(x, y))
            .collect();
        let pos = |node: usize| graph.node(nodes[node]).pos;
        let bend = crate::curve::Bezier::around(pos(1), Vec2::new(340.0, 0.0), pos(2));
        let bend = graph.add_segment(nodes[1], nodes[2], bend, 20.0, false);
        let route = vec![
            graph.add_edge(nodes[0], nodes[1], 20.0),
            graph.segment(bend).forward,
            graph.add_edge(nodes[2], nodes[3], 8.0),
        ];
        let bends = &graph.edge(route[1]).bends;
        let bend_speed = bends
            .iter()
            .map(|bend| bend.speed)
            .fold(f32::INFINITY, f32::min);
        assert!((10.0..12.0).contains(&bend_speed), "{bend_speed} m/s");
        let mut world = World::new(graph);
        let id = world.spawn(route).unwrap();

        let mut fastest = [0.0f32; 3];
        let mut hardest_braking: f32 = 0.0;
        while world.entities.contains(id) && world.time() < 200.0 {
            world.step();
            hardest_braking = hardest_braking.max(world.hardest_braking());
            if let Ok((route, motion)) = world.entities.query_one_mut::<(&Route, &Motion)>(id) {
                fastest[route.leg] = fastest[route.leg].max(motion.speed);
            }
        }
        assert!(!world.entities.contains(id), "never arrived");
        assert!(fastest[0] > 17.0, "only reached {} m/s", fastest[0]);
        assert!(
            fastest[1] <= 1.05 * bend_speed,
            "{} m/s in the bend",
            fastest[1]
        );
        assert!(
            fastest[2] <= 1.05 * 8.0,
            "{} m/s on the slow street",
            fastest[2]
        );
        assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
    }

    #[test]
    fn a_trip_between_doors_pulls_out_and_pulls_in_part_way_along() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (600.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 10.0);
        let mut world = World::new(graph);
        let way = Way {
            edges: route.clone(),
            start: 120.0,
            stop: 80.0,
        };
        let id = world.spawn_way(way).unwrap();
        let motion = *world.entities.get::<&Motion>(id).unwrap();
        assert_eq!((motion.pos, motion.speed), (120.0, 0.0));

        let (mut arrival, mut last_speed) = (None, 0.0);
        let mut hardest_braking: f32 = 0.0;
        while arrival.is_none() && world.time() < 120.0 {
            if let Ok(motion) = world.entities.get::<&Motion>(id) {
                last_speed = motion.speed;
            }
            world.step();
            hardest_braking = hardest_braking.max(world.hardest_braking());
            arrival = world.arrivals().first().cloned();
        }
        let arrival = arrival.expect("vehicle never arrived");
        // 80 m, 200 m and 80 m at 10 m/s is 36 s; starting and stopping cost more.
        assert!(
            (38.0..50.0).contains(&arrival.travel_time),
            "took {} s",
            arrival.travel_time
        );
        assert!(
            (last_speed - PARKING_SPEED).abs() < 0.3,
            "pulled in at {last_speed} m/s"
        );
        assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
        // The first edge driven from part-way along, the last to part-way.
        let legs = &arrival.legs;
        assert_eq!(legs.iter().map(|leg| leg.edge).collect::<Vec<_>>(), route);
        assert!((legs[0].share - 0.4).abs() < 1e-3 && legs[1].share == 1.0);
        assert!((legs[2].share - 0.4).abs() < 0.01, "{}", legs[2].share);
        assert!(
            (19.0..22.0).contains(&legs[1].seconds),
            "{} s",
            legs[1].seconds
        );
    }

    #[test]
    fn drivers_pull_out_into_gaps_and_pull_in_from_the_middle_of_a_stream() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 13.9);
        let mut world = World::new(graph);
        // Trips from a door on the first block to one on the second, among
        // traffic that drives straight through.
        let between_doors = Way {
            edges: route.clone(),
            start: 150.0,
            stop: 150.0,
        };

        let (mut through, mut from_door, mut arrived) = (0, 0, 0);
        let mut hardest_braking: f32 = 0.0;
        while world.time() < 400.0 {
            if world.time() < 240.0 {
                // Every 8 s: a gap that a driver at a door can just use.
                if world.tick.is_multiple_of(80) {
                    through += world.spawn(route.clone()).is_ok() as usize;
                }
                from_door += world.spawn_way(between_doors.clone()).is_ok() as usize;
            }
            let (travel_times, braking) = run_for(&mut world, DT);
            arrived += travel_times.len();
            hardest_braking = hardest_braking.max(braking);
        }
        assert!(through > 25, "only {through} drove through");
        assert!(from_door > 15, "only {from_door} got out of the door");
        eprintln!("{through} through, {from_door} from the door, braking {hardest_braking}");
        assert_eq!(arrived, through + from_door);
        // Nobody had to do worse than brake firmly for one who pulled out.
        assert!(hardest_braking < 3.5, "braked at {hardest_braking} m/s²");
    }

    #[test]
    fn a_trip_to_a_door_still_ends_there_when_its_road_is_cut_in_two() {
        let mut graph = Graph::new();
        let (nodes, route) = street(&mut graph, &[(0.0, 0.0), (300.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        let way = Way {
            edges: route.clone(),
            start: 20.0,
            stop: 250.0,
        };
        let id = world.spawn_way(way).unwrap();
        run_for(&mut world, 5.0);

        // A junction in the middle of the street, between vehicle and door.
        let old = world.graph().edge(route[0]).segment;
        let pieces = world.edit(|graph| {
            let middle = graph.add_node(150.0, 0.0);
            graph.remove_segment(old);
            let pieces = [
                graph.add_edge(nodes[0], middle, 10.0),
                graph.add_edge(middle, nodes[1], 10.0),
            ];
            let edit = Edit {
                removed_segments: vec![old],
                added_nodes: vec![middle],
                added_segments: pieces.map(|edge| graph.edge(edge).segment).to_vec(),
                ..Edit::default()
            };
            (edit, pieces)
        });
        {
            let route = world.entities.get::<&Route>(id).unwrap();
            assert_eq!(route.edges, pieces);
            assert!(route.stop.is_some_and(|stop| (stop - 100.0).abs() < 0.01));
        }
        let mut where_it_stopped = Vec2::ZERO;
        while world.entities.contains(id) && world.time() < 100.0 {
            let (route, motion) = world
                .entities
                .query_one_mut::<(&Route, &Motion)>(id)
                .map(|(route, motion)| (route.clone(), *motion))
                .unwrap();
            where_it_stopped = world.place(&route, &motion).0;
            run_for(&mut world, DT);
        }
        assert!(!world.entities.contains(id), "never arrived");
        let door = Vec2::new(250.0, LANE_WIDTH / 2.0);
        assert!(
            where_it_stopped.distance(door) < 1.0,
            "stopped at {where_it_stopped}"
        );
    }

    #[test]
    fn a_driver_minds_the_lane_it_turns_onto_when_the_one_in_front_turns_off() {
        // One car part-way round a left turn, and one behind it that is about
        // to turn right: how hard does the second one accelerate?
        let accel_of_the_second = |lane_on_the_right_is_taken: bool| {
            let roads = crossroads([10.0; 4]);
            let (left, right) = (roads.route(WEST, NORTH), roads.route(WEST, SOUTH));
            let (approach, exit) = (right[0], right[1]);
            let lane_end = roads.graph.edge(approach).lane_end();
            let mut world = World::new(roads.graph);
            if lane_on_the_right_is_taken {
                // A car standing where the lane on the right begins.
                world.spawn(vec![exit]).unwrap();
            }
            for (route, pos, speed) in [(left, lane_end + 8.0, 3.5), (right, lane_end - 10.0, 5.0)]
            {
                let id = world.spawn(route).unwrap();
                *world.entities.query_one_mut::<&mut Motion>(id).unwrap() = Motion { pos, speed };
            }
            world.traffic().decide(approach, 1).accel
        };
        let (free, taken) = (accel_of_the_second(false), accel_of_the_second(true));
        assert!(
            taken < free - 0.5,
            "{free} m/s² behind the car turning left, {taken} m/s² with a car in the way"
        );
    }

    #[test]
    fn vehicle_drives_its_route_and_leaves() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        let id = world.spawn(route).unwrap();

        let mut arrival = None;
        while arrival.is_none() && world.time() < 120.0 {
            world.step();
            arrival = world.arrivals().first().cloned();
        }

        let arrival = arrival.expect("vehicle never arrived");
        assert_eq!(arrival.vehicle, id);
        // 400 m at 10 m/s is 40 s; starting from rest costs a few more.
        assert!(
            (40.0..50.0).contains(&arrival.travel_time),
            "took {} s",
            arrival.travel_time
        );
        assert_eq!(world.vehicle_count(), 0);
        assert!(!world.entities().contains(id));
    }

    #[test]
    fn a_lane_shows_the_time_lost_on_it_and_forgets_it_when_traffic_goes() {
        // A side road gives way to a busy main road.
        let roads = crossroads([13.9, 8.3, 13.9, 8.3]);
        let main = roads.route(WEST, EAST);
        let side = roads.route(SOUTH, NORTH);
        let mut world = World::new(roads.graph);
        let (main_in, side_in) = (main[0], side[0]);
        assert_eq!(world.delay(side_in), 0.0);

        while world.time() < 240.0 {
            let _ = world.spawn(main.clone());
            if world.tick().is_multiple_of(80) {
                let _ = world.spawn(side.clone());
            }
            world.step();
        }
        let (flowing, waiting) = (world.delay(main_in), world.delay(side_in));
        // Starting from rest costs those on the main road a few seconds.
        assert!(flowing < 10.0, "the main road lost {flowing} s");
        assert!(waiting > 60.0, "the side road lost only {waiting} s");

        // With the roads empty again, what was lost fades.
        while world.time() < 800.0 {
            world.step();
        }
        assert_eq!(world.vehicle_count(), 0);
        assert!(
            world.delay(side_in) < waiting / 8.0,
            "{}",
            world.delay(side_in)
        );
    }

    #[test]
    fn platoon_follows_across_edges_without_overlap() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (150.0, 0.0), (300.0, 0.0), (450.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 13.9);
        let mut world = World::new(graph);

        let mut spawned = 0;
        let mut arrived = 0;
        while world.time() < 300.0 {
            if world.time() < 120.0 && world.spawn(route.clone()).is_ok() {
                spawned += 1;
            }
            world.step();
            arrived += world.arrivals().len();

            assert_no_overlap_within_edges(&world);
            // One stream, so the first vehicle on an edge also must not
            // overlap the last one on the next edge.
            for (edge_index, queue) in world.queues.iter().enumerate() {
                if !queue.is_empty()
                    && let Some(leader) = world.traffic().leader(EdgeId(edge_index as u32), 0)
                {
                    assert!(leader.gap > 0.0, "overlap across a junction");
                }
            }
        }
        assert!(spawned > 20, "only {spawned} vehicles fitted on the street");
        assert_eq!(arrived, spawned);
    }

    #[test]
    fn merging_streams_never_overlap_and_all_arrive() {
        // Two equal branches meet at one node, so vehicles reach it together.
        let mut graph = Graph::new();
        let (upper, upper_route) = street(&mut graph, &[(0.0, 100.0), (200.0, 0.0)], 13.9);
        let lower_start = graph.add_node(0.0, -100.0);
        let end = graph.add_node(500.0, 0.0);
        let lower_in = graph.add_edge(lower_start, upper[1], 13.9);
        let out = graph.add_edge(upper[1], end, 13.9);
        let upper_route = vec![upper_route[0], out];
        let lower_route = vec![lower_in, out];
        let mut world = World::new(graph);

        let mut spawned = 0;
        let mut arrived = 0;
        while world.time() < 600.0 {
            if world.time() < 120.0 {
                spawned += world.spawn(upper_route.clone()).is_ok() as usize;
                spawned += world.spawn(lower_route.clone()).is_ok() as usize;
            }
            world.step();
            arrived += world.arrivals().len();
            assert_no_overlap_within_edges(&world);
        }
        assert!(spawned > 40, "only {spawned} vehicles spawned");
        assert_eq!(arrived, spawned);
    }

    #[test]
    fn spawn_rejects_bad_routes_and_occupied_starts() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)], 10.0);
        let mut world = World::new(graph);

        assert_eq!(world.spawn(Vec::new()), Err(SpawnError::InvalidRoute));
        assert_eq!(
            world.spawn(vec![route[1], route[0]]),
            Err(SpawnError::InvalidRoute)
        );
        assert_eq!(world.spawn(vec![EdgeId(99)]), Err(SpawnError::InvalidRoute));

        assert!(world.spawn(route.clone()).is_ok());
        assert_eq!(world.spawn(route), Err(SpawnError::Blocked));
    }

    #[test]
    fn crossing_and_turning_streams_take_turns() {
        let roads = crossroads([10.0; 4]);
        // Two straight streams that cross, and two that turn left across them.
        let routes = [
            roads.route(WEST, EAST),
            roads.route(NORTH, SOUTH),
            roads.route(EAST, SOUTH),
            roads.route(SOUTH, WEST),
        ];
        let mut world = World::new(roads.graph);

        let mut spawned = 0;
        let mut arrived = 0;
        let mut hardest_braking: f32 = 0.0;
        while world.time() < 120.0 {
            for route in &routes {
                spawned += world.spawn(route.clone()).is_ok() as usize;
            }
            let (travel_times, braking) = run_for(&mut world, DT);
            arrived += travel_times.len();
            hardest_braking = hardest_braking.max(braking);
        }
        let (travel_times, braking) = run_for(&mut world, 780.0);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);

        assert!(spawned > 100, "only {spawned} vehicles spawned");
        assert_eq!(arrived, spawned);
        assert!(
            hardest_braking < FULL_BRAKING,
            "braked at {hardest_braking} m/s²"
        );
    }

    #[test]
    fn four_drivers_arriving_together_do_not_wait_for_ever() {
        // Equal roads: each driver has someone on the right to give way to.
        let roads = crossroads([10.0; 4]);
        let routes = [
            roads.route(WEST, EAST),
            roads.route(NORTH, SOUTH),
            roads.route(EAST, WEST),
            roads.route(SOUTH, NORTH),
        ];
        let mut world = World::new(roads.graph);
        for route in routes {
            world.spawn(route).unwrap();
        }

        let (travel_times, hardest_braking) = run_for(&mut world, 120.0);
        assert_eq!(travel_times.len(), 4, "arrived after: {travel_times:?}");
        // Nobody had to do more than brake gently for the stop line.
        assert!(hardest_braking < 2.0, "braked at {hardest_braking} m/s²");
    }

    #[test]
    fn side_street_does_not_slow_the_main_road() {
        let main_road_times = |with_side_street: bool| {
            let roads = crossroads([14.0, 8.0, 14.0, 8.0]);
            let (main, side) = (roads.route(WEST, EAST), roads.route(SOUTH, NORTH));
            let mut world = World::new(roads.graph);
            let mut main_ids = Vec::new();
            let mut times = Vec::new();
            let mut side_arrived = 0;
            while world.time() < 600.0 {
                if world.time() < 120.0 {
                    // Every 6 s: gaps long enough for the side street to use.
                    if world.tick.is_multiple_of(60) {
                        main_ids.push(world.spawn(main.clone()).unwrap());
                    }
                    if with_side_street {
                        let _ = world.spawn(side.clone());
                    }
                }
                run_for(&mut world, DT);
                for arrival in world.arrivals() {
                    // The main road takes about 30 s end to end, the side street 50 s or more.
                    if arrival.travel_time < 40.0 {
                        times.push(arrival.travel_time);
                    } else {
                        side_arrived += 1;
                    }
                }
            }
            assert_eq!(world.vehicle_count(), 0, "vehicles left on the road");
            (times, main_ids.len(), side_arrived)
        };

        let (alone, main_count, _) = main_road_times(false);
        let (shared, _, side_arrived) = main_road_times(true);
        assert_eq!(alone.len(), main_count);
        assert!(side_arrived > 10, "only {side_arrived} got across");
        assert_eq!(shared, alone);
    }

    #[test]
    fn demo_town_traffic_flows_without_emergency_stops() {
        let mut world = World::new(maps::demo());
        let mut spawned = 0;
        let mut arrived = 0;
        let mut hardest_braking: f32 = 0.0;
        for trip in 0..1200 {
            let (from, to) = maps::demo_trip(trip);
            let graph = world.graph();
            let route = shortest_route(graph, from, to, |edge| graph.free_flow_time(edge)).unwrap();
            spawned += world.spawn(route).is_ok() as usize;
            let (travel_times, braking) = run_for(&mut world, 0.5);
            arrived += travel_times.len();
            hardest_braking = hardest_braking.max(braking);
        }
        let (travel_times, braking) = run_for(&mut world, 300.0);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);

        eprintln!("demo: {spawned} spawned, {arrived} arrived, hardest braking {hardest_braking}");
        assert!(spawned > 900, "only {spawned} trips could start");
        assert_eq!(arrived, spawned);
        assert!(
            hardest_braking < FULL_BRAKING,
            "braked at {hardest_braking} m/s²"
        );
    }
}
