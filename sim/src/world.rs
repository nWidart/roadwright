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
//! On a road with more than one lane each way, drivers change lanes by the
//! rules of `mobil`. Before a junction they move to a lane that leads where
//! they are going, and stay in it. A driver in a lane that leads nowhere they
//! can use waits at the end of it until they can move over, and the drivers
//! beside them leave a gap for them to do so. Lane changes go one way in one
//! step and the other way in the next, so that two drivers never move into
//! the same gap from either side.
//!
//! A trip can start and end part-way along a road, at the door of a building.
//! The driver pulls out when there is room in the traffic, and slows right
//! down to pull in at the other end.
//!
//! The roads can change under the traffic. A vehicle on a road that was
//! replaced by another in the same place, as when a road is cut in two to
//! make a junction, carries on along the new one. On a road that was rebuilt
//! between the same junctions with other lanes, a vehicle moves to the
//! nearest lane its way that has room, or, on a road that now runs the
//! other way, turns round where it is. A vehicle on a road that was taken
//! away goes with it. Every other vehicle whose route used the old road
//! finds a new way, or leaves if there is none.
//!
//! At a junction with traffic lights a driver stops for red, braking hard if
//! they must, and for amber when they can do so comfortably, and on green
//! gives way only to those on green whose way they cross and who have a
//! better green: a left turn waits for oncoming traffic. Behind a stop or
//! yield sign a driver gives way to those on roads without one, and behind a
//! stop sign comes to a stand at the line first.
//!
//! A driver does not go into a junction until there is room for them on the
//! lane they leave it by, so that nobody stops inside it, and a driver who
//! waits for that room does not hold up those who cross their way. The one
//! exception is a driver turning left, or making a U-turn, at lights on a
//! green they share: they move up into the junction and wait there, short of
//! the way of oncoming traffic, for a gap. Oncoming traffic passes in front
//! of them. When the light turns they clear the junction, and cross traffic
//! waits for them.
//!
//! Known limits: a driver looks only one junction ahead and only at vehicles
//! already on an approach to it. Queues round a block that each wait for
//! the next can still stand still until drivers leave the block.

use std::cell::OnceCell;
use std::collections::{HashMap, VecDeque};
use std::ops::ControlFlow;

use glam::Vec2;
use hecs::Entity;

use crate::authority::{self, Post};
use crate::brush;
use crate::budget::{self, Budget};
use crate::controls::{Controls, GREEN, Kept, LightsNow, PhasePlan, Sign, Signal, can_have_lights};
use crate::graph::{EdgeId, Edit, Graph, LANE_WIDTH, LaneRules, NodeId, SegmentId, Turn};
use crate::idm::{self, IdmParams, Leader};
use crate::junction::{self, Movement};
use crate::lanes::{self, Arrows};
use crate::mobil::{self, Accels, Change, MobilParams, Urge};
use crate::route::{Way, route_between, route_on};
use crate::vehicle::{GiveWay, Hold, Leg, Motion, Route, Trip, VehicleClass};

mod reshape;
mod save;
mod signals;
pub(crate) use reshape::TrafficMove;
pub use signals::PhaseHistory;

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
/// How long a driver waits to pull out of a drive before they take the
/// smallest gap they ever will, s. Until then the gap they wait for shrinks.
const PATIENCE: f32 = 30.0;
/// The braking that a driver who has run out of patience lets the one
/// coming up behind need when they pull out in front of them, m/s². One who
/// has only just come out leaves room for comfortable braking.
const FIRM_BRAKING: f32 = 3.0;
/// A driver who has waited this long to pull out is let out by the next one
/// coming up behind, s.
const LET_OUT_AFTER: f32 = 15.0;
/// How far behind a waiting driver the one who lets them out can be, m.
const LET_OUT_REACH: f32 = 50.0;
/// How long a driver waiting to be let out is seen, s: a little longer than
/// they take between two looks for a gap.
const ASKING_FOR: f32 = 5.0;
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
/// Time after which a car that left a lane counts half in the lane's flow,
/// s. The same as for delays, so that the two can be multiplied.
const FLOW_HALF_LIFE: f32 = DELAY_HALF_LIFE;
/// Time lost at a junction below which it is not worth pointing out, s a
/// minute: as if three cars stood there all the time. A short queue in a
/// small town's rush hour loses less, and is no warning.
const LOSS_WORTH_SHOWING: f32 = 180.0;
/// Time a vehicle has to lose on a lane beyond the usual delay there to
/// count as stuck in a jam, s: longer than a wait at red or for a gap.
const JAM_SECONDS: f32 = 30.0;
/// Below this speed a vehicle counts as standing, m/s.
const CRAWL: f32 = 0.5;
/// The least speed at which a vehicle on the lane out of a junction is sure
/// to close up behind the one ahead, m/s, for a driver who can still stop
/// for the junction and wants room that will not go. One slower than this
/// may stop where it is before they are through.
const SURE_TO_CLOSE_UP: f32 = 1.5;
/// How far a new lane may lie from where a vehicle is and still count as the
/// same place, m.
const SAME_PLACE: f32 = 0.5;
/// Stands in for the step a driver stopped in while they are still rolling up
/// to the end of the lane, so that they sort after every driver already
/// standing.
const STILL_ROLLING: u64 = u64::MAX;
/// How soon drivers holding back for a junction must be able to reach the
/// line to count among those whose rules may go in a circle, s.
const HOLDERS_WITHIN: f32 = 10.0;
/// How much longer than a driver with the right of way, s, one who gives way
/// to them must have stood at a junction for them to let them go first.
const LET_GO_AFTER: f32 = 20.0;
/// How far before the end of a lane, or before where they pull in, a driver
/// in a lane that leads their way stays in it, m.
const PLAN_AHEAD: f32 = 150.0;
/// How far beyond the end of their lane a driver looks to pick a lane for
/// their way, m. Not much further than the room it takes to move over: on a
/// ring with lanes, those who would all make for the outer lane long before
/// their way off would leave the inner one empty.
const LOOK_AHEAD: f32 = 100.0;
/// A `reach` that takes a driver as far as they look ahead.
const FAR_ENOUGH: u32 = u32::MAX;
/// The least room between bumpers, ahead and behind, that a driver moves into
/// in the next lane, m.
const ROOM_TO_CHANGE: f32 = 1.0;
/// The least time before the end of a lane at which a moving driver still
/// changes lanes, s: time to slow down for the turn from the new one.
const TIME_TO_CHANGE: f32 = 2.0;
/// The least room before the end of a lane at which a moving driver still
/// changes lanes, m.
const ROOM_TO_SLOW: f32 = 10.0;
/// How fast a vehicle that changed lanes is drawn moving across, m/s.
const SIDEWAYS_SPEED: f32 = 1.5;
/// How near the end of their lane a driver who has to move over is when
/// those beside them start to leave a gap, m.
const LET_IN: f32 = 100.0;
/// Below this speed traffic in the lane beside one that narrows is heavily
/// slowed, and the zipper holds there (art. 12bis), m/s: 30 km/h.
const ZIP_SPEED: f32 = 8.3;
/// How near the end of a lane that narrows a driver comes in slow traffic
/// before they move over, m: "only just before the narrowing" (art. 12bis).
const ZIP_AT: f32 = 10.0;
/// Outside a built-up area, traffic in a lane slower than this is dense,
/// and the lanes beside it may go faster than it (art. 9.5 and 16.2), m/s:
/// 60 km/h. Above it, a driver passes only on the left (art. 16.3).
const DENSE_TRAFFIC: f32 = 60.0 / 3.6;
/// How long a driver who gives way to make a U-turn waits at the line for a
/// gap before they go another way, as round the block, s.
const U_TURN_PATIENCE: f32 = 30.0;
/// How long a driver waits at the line for room on the lane they leave by
/// before they go another way that has room, s. Queues round a block that
/// each wait for the next would otherwise stand still for ever.
const NO_ROOM_PATIENCE: f32 = 60.0;
/// The hardest a driver brakes to stop for amber, m/s². One who would need
/// more goes on. For red they brake as hard as it takes, up to
/// `HARD_BRAKING`.
const STOP_FOR_LIGHTS: f32 = 3.0;
/// How near the end of their lane a driver who stands still is at the line,
/// m: where a stop sign has them stop, and where a U-turner with no room to
/// wait inside the junction goes on amber.
const AT_THE_LINE: f32 = 1.5;
/// How far the middle of the front of a driver who waits inside a junction
/// to turn left or back keeps from the middle of the way of those they wait
/// for, m: half a lane, and room for the corners of both cars.
const WAITING_CLEARANCE: f32 = 2.5;
/// The least way past the line a driver goes to wait inside a junction, m.
/// Where the way of those they wait for comes nearer the line, they wait at
/// the line.
const LEAST_WAY_IN: f32 = 2.0;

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

/// A figure kept for one lane that halves every so often while nothing
/// changes it.
#[derive(Clone, Copy, Debug, Default)]
struct Fading {
    /// The figure as it stood at `tick`.
    value: f32,
    /// The step in which a vehicle last changed it.
    tick: u64,
}

impl Fading {
    /// The figure at step `tick`, after it has faded by half every
    /// `half_life` seconds since it last changed.
    fn at(self, tick: u64, half_life: f32) -> f32 {
        let since = (tick - self.tick) as f32 * DT;
        self.value * 0.5f32.powf(since / half_life)
    }
}

pub struct World {
    graph: Graph,
    params: IdmParams,
    mobil: MobilParams,
    tick: u64,
    entities: hecs::World,
    vehicle_count: usize,
    /// Vehicles on each edge, front first. Vehicles do not overtake in a
    /// lane, so the order only changes at the two ends and where a vehicle
    /// changes lanes.
    queues: Vec<VecDeque<Entity>>,
    /// Time lost beyond driving each edge at its speed limit, s: a moving
    /// average over the vehicles that lately drove it.
    delays: Vec<Fading>,
    /// The vehicles that lately left each edge at its end, each counting
    /// less as time goes. See `World::flow`.
    flows: Vec<Fading>,
    /// Scratch space for one step.
    decisions: Vec<(Entity, Decision)>,
    arrivals: Vec<Arrival>,
    hardest_braking: f32,
    /// How many times a driver went into a junction with no room on the
    /// lane they leave it by.
    entries_without_room: u32,
    /// Changes made to the roads, oldest first, and those taken back, the
    /// first one taken back last.
    done: Vec<RoadChange>,
    undone: Vec<RoadChange>,
    road_changes: u32,
    /// The segments that each change to the roads took away and those it
    /// put in, with the count of road changes that it made, oldest first.
    settled: Vec<(u32, Vec<SegmentId>, Vec<SegmentId>)>,
    /// Lights and signs at the junctions.
    controls: Controls,
    signal_history: HashMap<NodeId, signals::History>,
    /// Drivers who have waited long to pull out, for those coming up behind
    /// to let out.
    waiting: Vec<Waiting>,
    /// The metres of road the crew can build.
    budget: Budget,
}

/// One change to the roads, to undo and redo: what it did to the network,
/// the metres of road it cost, and what the road authority put up for it.
#[derive(Clone, Debug)]
struct RoadChange {
    edit: Edit,
    paid: i32,
    posts: Vec<Post>,
}

/// A driver who has waited long to pull out of a drive.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    edge: EdgeId,
    /// Where their front would be once out, m along the edge.
    pos: f32,
    /// The step after which they are no longer seen.
    until: u64,
}

/// Marks a driver who moved over out of a lane that narrows at the node, as
/// `lanes::narrows` has it, until they have driven through the road after
/// it. In slow traffic the next to go there is then one from the lane they
/// moved into (art. 12bis). Not kept in a save.
struct LetIn(NodeId);

/// What the player set at one junction: the arrows and connections of
/// its lanes, its signs and its lights. See `World::junction_setup`.
#[derive(Clone, Debug, PartialEq)]
pub struct JunctionSetup {
    lanes: LaneRules,
    controls: Kept,
}

impl World {
    pub fn new(graph: Graph) -> Self {
        let queues = (0..graph.edge_count()).map(|_| VecDeque::new()).collect();
        Self {
            delays: vec![Fading::default(); graph.edge_count()],
            flows: vec![Fading::default(); graph.edge_count()],
            graph,
            params: IdmParams::default(),
            mobil: MobilParams::default(),
            tick: 0,
            entities: hecs::World::new(),
            vehicle_count: 0,
            queues,
            decisions: Vec::new(),
            arrivals: Vec::new(),
            hardest_braking: 0.0,
            entries_without_room: 0,
            done: Vec::new(),
            undone: Vec::new(),
            road_changes: 0,
            settled: Vec::new(),
            controls: Controls::default(),
            signal_history: HashMap::new(),
            waiting: Vec::new(),
            budget: Budget::default(),
        }
    }

    /// Puts up at every junction what the road tool puts up where it
    /// builds: see `authority`. For roads laid without it, as on a built-in
    /// map, and for a save from before priority roads. Not undone.
    pub fn sign_every_junction(&mut self) {
        authority::sign(&self.graph, &mut self.controls, self.graph.live_nodes());
    }

    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Mutable access to the map's terrain (e.g. unlocking map tiles).
    pub fn terrain_mut(&mut self) -> &mut crate::terrain::Terrain {
        self.graph.terrain_mut()
    }

    /// The metres of road the crew can build. Roads are free in a new
    /// world: see `Budget::set_free`.
    pub fn budget(&self) -> &Budget {
        &self.budget
    }

    pub fn budget_mut(&mut self) -> &mut Budget {
        &mut self.budget
    }

    /// The lights and signs at the junctions.
    pub fn controls(&self) -> &Controls {
        &self.controls
    }

    /// Lights and signs can change at any time; drivers heed them from the
    /// next step.
    pub fn controls_mut(&mut self) -> &mut Controls {
        self.signal_history.clear();
        &mut self.controls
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

    /// How many times so far a driver went into a junction with no room on
    /// the lane they leave it by, so that they may stop inside it.
    pub fn entries_without_room(&self) -> u32 {
        self.entries_without_room
    }

    /// Where a vehicle's front bumper is and the unit direction it faces.
    pub fn place(&self, route: &Route, motion: &Motion) -> (Vec2, Vec2) {
        let (point, facing) = self.graph.place(route.edge(), route.next(), motion.pos);
        if motion.pos > self.graph.edge(route.edge()).lane_end() {
            return (point, facing);
        }
        // With y pointing down, `perp` is the right-hand side.
        (point + facing.perp() * motion.shift, facing)
    }

    /// Where the rest of a vehicle's route runs, as a line from its front
    /// bumper to where its trip ends. `None` if there is no such vehicle.
    pub fn route_ahead(&self, vehicle: Entity) -> Option<Vec<Vec2>> {
        let route = self.entities.get::<&Route>(vehicle).ok()?;
        let motion = self.entities.get::<&Motion>(vehicle).ok()?;
        let mut line = Vec::new();
        for (leg, (edge, turn)) in lanes_ahead(&self.graph, &route).enumerate() {
            let lane = self.graph.edge(edge);
            let from = if leg == 0 {
                motion.pos
            } else {
                lane.lane_start()
            };
            if route.leg + leg + 1 == route.edges.len() {
                let stop = route.stop.unwrap_or(lane.lane_end());
                line.extend(lane.path.stretch(from.min(stop), stop));
                break;
            }
            if from < lane.lane_end() {
                line.extend(lane.path.stretch(from, lane.lane_end()));
            }
            if let Some(turn) = turn {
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
            self.waiting.push(Waiting { edge, pos, until });
        }
        spawned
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

    fn spawn_at_with(
        &mut self,
        route: Vec<EdgeId>,
        start: Option<f32>,
        stop: Option<f32>,
        waited: f32,
        class: VehicleClass,
    ) -> Result<Entity, SpawnError> {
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
        // The room a driver coming up behind at `speed` needs to slow down
        // for a vehicle that has just pulled out: comfortably, or firmly and
        // with less time to spare for one who has run out of patience. One
        // who has run out of patience pulls out a metre in front of a
        // vehicle that has stopped to let them out.
        let impatience = (waited / PATIENCE).min(1.0);
        let safety_time = SAFETY_TIME * (1.0 - 0.5 * impatience);
        let braking =
            self.params.comfort_decel + (FIRM_BRAKING - self.params.comfort_decel) * impatience;
        let least_gap = self.params.min_gap - (self.params.min_gap - 1.0) * impatience;
        let room = |speed: f32| least_gap + speed * safety_time + speed * speed / (2.0 * braking);
        let place = {
            let traffic = self.traffic();
            let queue = &self.queues[first.0 as usize];
            let place = queue
                .iter()
                .take_while(|&&other| traffic.get(other).motion.pos > pos)
                .count();
            let ahead = place.checked_sub(1).map(|ahead| traffic.get(queue[ahead]));
            if ahead.is_some_and(|ahead| {
                ahead.motion.pos - ahead.motion.length() < pos + self.params.min_gap
            }) {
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
            edges: route,
            leg: 0,
            stop,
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

    /// Advances the simulation by `DT`.
    pub fn step(&mut self) {
        self.arrivals.clear();
        self.hardest_braking = 0.0;

        // Every driver decides from the same snapshot, then all move at once.
        let mut decisions = std::mem::take(&mut self.decisions);
        let mut history = std::mem::take(&mut self.signal_history);
        {
            let traffic = self.traffic();
            self.observe_signals(&traffic, &mut history);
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
        self.signal_history = history;
        // Vehicles whose front went past the end of the lane in this step,
        // those that reached the end of their route, and those that change
        // lanes.
        let mut entering: Vec<(Entity, Movement)> = Vec::new();
        let mut arrived: Vec<(Entity, EdgeId)> = Vec::new();
        let mut changing: Vec<(Entity, EdgeId)> = Vec::new();
        let mut given_up: Vec<Entity> = Vec::new();
        for (id, decision) in decisions.drain(..) {
            let (route, motion, give_way) = self
                .entities
                .query_one_mut::<(&Route, &mut Motion, &mut GiveWay)>(id)
                .expect("queued vehicle exists");
            let (mut distance, mut speed) = idm::integrate(motion.speed, decision.accel, DT);
            let lane_end = self.graph.edge(route.edge()).lane_end();
            if let Some(exit) = route.next()
                && motion.pos <= lane_end
                && motion.pos + distance > lane_end
            {
                let entry = route.edge();
                if self.graph.turn(entry, exit).is_some() && decision.hold != Hold::AtLine {
                    entering.push((id, Movement { entry, exit }));
                    self.entries_without_room += decision.enters_without_room as u32;
                } else {
                    // Last resort, when a driver who holds back, or whose
                    // lane leads nowhere, did not stop in time: stop them
                    // dead at its end.
                    (distance, speed) = (lane_end - motion.pos, 0.0);
                }
            }
            self.hardest_braking = self.hardest_braking.max((motion.speed - speed) / DT);
            motion.pos += distance;
            motion.speed = speed;
            motion.shift -= motion
                .shift
                .clamp(-SIDEWAYS_SPEED * DT, SIDEWAYS_SPEED * DT);
            if route.next().is_none()
                && motion.pos >= route.stop.map_or(lane_end, |stop| stop.min(lane_end))
            {
                arrived.push((id, route.edge()));
            } else if let Some(lane) = decision.change {
                changing.push((id, lane));
            }
            if decision.goes_round {
                given_up.push(id);
            }
            give_way.hold = decision.hold;
            let holds_back = decision.hold.holds_back();
            if holds_back && speed < CRAWL && give_way.waiting_since.is_none() {
                give_way.waiting_since = Some(self.tick);
            }
            if holds_back && speed < CRAWL && lane_end - motion.pos < AT_THE_LINE {
                give_way.stopped = true;
            }
            give_way.stuck_since = if decision.patience.is_none() || speed >= CRAWL {
                None
            } else {
                give_way.stuck_since.or(Some(self.tick))
            };
            // Someone who has stood stuck at the end of their lane for too
            // long goes another way.
            if let (Some(since), Some(patience)) = (give_way.stuck_since, decision.patience)
                && (self.tick - since) as f32 * DT > patience
            {
                given_up.push(id);
                give_way.stuck_since = None;
            }
        }
        self.decisions = decisions;
        self.tick += 1;
        for (id, lane) in changing {
            self.change_lanes(id, lane);
        }
        for (id, edge) in arrived {
            self.arrive(id, edge);
        }

        // Last resort, when giving way did not keep a vehicle out of the way
        // of one that is in the junction: it stops short, as `stop_instead`
        // says. Those who wait inside stop first, so that the rest see them
        // waiting and those they let pass go on.
        let inside: Vec<(Entity, f32)> = {
            let traffic = self.traffic();
            (entering.iter())
                .filter_map(|&(id, movement)| {
                    let at = traffic.stop_instead(movement)?;
                    (at > 0.0).then_some((id, at))
                })
                .collect()
        };
        for (id, at) in inside {
            self.stop_short(id, at);
        }
        // One look at all traffic to find who has to be held at the end of a
        // lane after all, and which edges have a vehicle that is done with
        // them.
        let (kept_out, finished): (Vec<(Entity, f32)>, Vec<EdgeId>) = {
            let traffic = self.traffic();
            let kept_out = (entering.into_iter())
                .filter_map(|(id, movement)| Some((id, traffic.stop_instead(movement)?)))
                .collect();
            let finished = (0..self.queues.len() as u32)
                .map(EdgeId)
                .filter(|&edge| {
                    self.queues[edge.0 as usize].front().is_some_and(|&first| {
                        let first = traffic.get(first);
                        first.route.next().is_some()
                            && first.motion.pos > self.graph.edge(edge).lane_end()
                            && first.motion.pos >= traffic.end_of_leg(first.route)
                    })
                })
                .collect();
            (kept_out, finished)
        };
        for (id, at) in kept_out {
            self.stop_short(id, at);
        }
        for edge in finished {
            self.move_off_edge(edge);
        }

        for id in given_up {
            self.detour(id);
        }
    }

    /// Stops a vehicle that has just gone into a junction `at` m past the
    /// line, as `stop_instead` gives it. One who waits there inside brakes
    /// for it from the next step, if they can. Anyone else is stopped dead
    /// rather than let two paths cross.
    fn stop_short(&mut self, id: Entity, at: f32) {
        let (route, motion, give_way) = self
            .entities
            .query_one_mut::<(&Route, &mut Motion, &mut GiveWay)>(id)
            .expect("queued vehicle exists");
        let stop_at = self.graph.edge(route.edge()).lane_end() + at;
        let inside = at > 0.0;
        if inside {
            give_way.hold = Hold::Inside;
        }
        if !inside || cannot_stop(motion.speed, stop_at - motion.pos, HARD_BRAKING) {
            self.hardest_braking = self.hardest_braking.max(motion.speed / DT);
            motion.pos = motion.pos.min(stop_at);
            motion.speed = 0.0;
        }
    }

    /// Sends a vehicle another way from the end of the lane it is in, as
    /// `way_round` finds it, if there is one.
    fn detour(&mut self, id: Entity) {
        let Some(edges) = self.traffic().way_round(id) else {
            return;
        };
        let route = (self.entities)
            .query_one_mut::<&mut Route>(id)
            .expect("vehicle exists");
        route.edges.truncate(route.leg + 1);
        route.edges.extend(edges);
    }

    /// Moves a vehicle into the lane `lane` beside the one it is in, if there
    /// is still room for it there after this step.
    fn change_lanes(&mut self, id: Entity, lane: EdgeId) {
        let (from, at, place) = {
            let traffic = self.traffic();
            let me = traffic.get(id);
            let from = me.route.edge();
            let at = self.graph.across(from, lane, me.motion.pos);
            let (place, ahead, behind) = traffic.neighbours(lane, at);
            if !fits(ahead, at, me.motion.length(), behind) {
                return;
            }
            (from, at, place)
        };
        self.take_off_queue(id, from);
        self.queues[lane.0 as usize].insert(place, id);
        let across = self.graph.edge(lane).lane as f32 - self.graph.edge(from).lane as f32;
        let (route, motion) = self
            .entities
            .query_one_mut::<(&mut Route, &mut Motion)>(id)
            .expect("queued vehicle exists");
        let leg = route.leg;
        route.edges[leg] = lane;
        settle_next(&self.graph, route);
        motion.pos = at;
        // Drawn where it was, and moving over from there.
        motion.shift += across * LANE_WIDTH;
        if lanes::narrows(&self.graph, from) {
            let node = self.graph.edge(from).to;
            self.entities
                .insert_one(id, LetIn(node))
                .expect("vehicle exists");
        }
    }

    /// Takes a vehicle out of the queue of the edge it is on.
    fn take_off_queue(&mut self, id: Entity, edge: EdgeId) {
        let queue = &mut self.queues[edge.0 as usize];
        let place = queue
            .iter()
            .position(|&other| other == id)
            .expect("vehicle is on its edge");
        queue.remove(place);
    }

    /// Takes a vehicle that has reached the end of its route off the road.
    fn arrive(&mut self, id: Entity, edge: EdgeId) {
        self.take_off_queue(id, edge);
        let (mut trip, motion) = self
            .entities
            .remove::<(Trip, Motion)>(id)
            .expect("vehicle has a trip");
        self.entities.despawn(id).expect("queued vehicle exists");
        self.vehicle_count -= 1;
        // The last edge counts as far as the vehicle drove along it.
        let length = self.graph.edge(edge).length;
        trip.legs.push(Leg {
            edge: self.graph.way_of(edge),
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
                edge: self.graph.way_of(edge),
                seconds,
                share: trip.share,
            });
            trip.entered_tick = self.tick;
            trip.share = 1.0;
            route.leg += 1;
            settle_next(&self.graph, route);
            motion.pos = entry;
            motion.shift = 0.0;
            *give_way = GiveWay::default();
            let through = (self.entities.get::<&LetIn>(id))
                .is_ok_and(|let_in| let_in.0 != self.graph.edge(edge).to);
            if through {
                let _ = self.entities.remove_one::<LetIn>(id);
            }
            self.queues[edge.0 as usize].pop_front();
            self.queues[next.0 as usize].push_back(id);
            let flow = &mut self.flows[edge.0 as usize];
            *flow = Fading {
                value: flow.at(self.tick, FLOW_HALF_LIFE) + 1.0,
                tick: self.tick,
            };
            if driven >= MOST_OF_A_LANE {
                let lost = (seconds - driven * self.graph.free_flow_time(edge)).max(0.0);
                let was = self.remembered_delay(edge);
                self.delays[edge.0 as usize] = Fading {
                    value: was + DELAY_WEIGHT * (lost - was),
                    tick: self.tick,
                };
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
    /// junction is a node where enough roads meet for lights, and one that
    /// loses little is left out.
    pub fn worst_junctions(&self, count: usize) -> Vec<(NodeId, f32)> {
        let mut worst: Vec<(NodeId, f32)> = self
            .graph
            .live_nodes()
            .filter(|&node| can_have_lights(&self.graph, node))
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

    /// Changes the road network. `change` makes the change and returns the
    /// record of what it did, with anything else the caller wants back.
    /// Traffic is moved to fit, and the change can be undone. The budget
    /// pays what the change costs. `None` if it cannot: the roads are then
    /// left as they were.
    pub fn try_edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> (Edit, T)) -> Option<T> {
        if self.budget.is_free() {
            return Some(self.edit(change));
        }
        // The change is made on a copy, as its cost is only known once it
        // is made, and one that costs too much must leave no mark.
        let mut graph = self.graph.clone();
        let (edit, result) = change(&mut graph);
        let paid = self.budget.pay(budget::cost(&graph, &edit))?;
        self.graph = graph;
        self.changed(edit, paid);
        Some(result)
    }

    /// Changes the road network as `try_edit` does, but with no copy of
    /// the roads. Only for a change that the budget cannot refuse: one
    /// that only takes road away, or any change with free build on.
    /// Panics on a change that the budget does not cover.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> (Edit, T)) -> T {
        let (edit, result) = change(&mut self.graph);
        let paid = (self.budget.pay(budget::cost(&self.graph, &edit)))
            .expect("a change that the budget cannot refuse");
        self.changed(edit, paid);
        result
    }

    /// Moves the traffic to fit a change that was made to the roads and
    /// paid for, carries the controls on roads that went over to the roads
    /// in their place, has the road authority sign the junctions at the
    /// ends of the new roads, and notes it all as the next to undo.
    fn changed(&mut self, edit: Edit, paid: i32) {
        if edit.is_empty() {
            return;
        }
        let (dead, born) = (&edit.removed_segments, &edit.added_segments);
        self.controls.carry(&self.graph, dead, born);
        self.settle(dead, born);
        let ends = born.iter().flat_map(|&road| {
            let road = self.graph.segment(road);
            [road.from, road.to]
        });
        let posts = authority::sign(&self.graph, &mut self.controls, ends);
        self.done.push(RoadChange { edit, paid, posts });
        self.undone.clear();
    }

    /// Takes back the latest change to the roads, and gives back what it
    /// cost. Returns whether there was one. Vehicles that a change removed
    /// do not come back.
    pub fn undo(&mut self) -> bool {
        let Some(change) = self.done.pop() else {
            return false;
        };
        self.graph.revert(&change.edit);
        for post in change.posts.iter().rev() {
            post.apply(&mut self.controls, false);
        }
        self.settle(&change.edit.added_segments, &change.edit.removed_segments);
        self.budget.give_back(change.paid);
        self.undone.push(change);
        true
    }

    /// Makes the change that was last taken back again, and pays for it
    /// again. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(change) = self.undone.pop() else {
            return false;
        };
        self.graph.apply(&change.edit);
        for &post in &change.posts {
            post.apply(&mut self.controls, true);
        }
        self.settle(&change.edit.removed_segments, &change.edit.added_segments);
        self.budget.give_back(-change.paid);
        self.done.push(change);
        true
    }

    /// The latest change to the roads, the one that undo would take back.
    pub fn last_edit(&self) -> Option<&Edit> {
        self.done.last().map(|change| &change.edit)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Paints `arrows` on `lane`, or leaves it to the rule with `None`; see
    /// `Graph::set_arrows`. Drivers whose way on is no longer there find
    /// another. `undo` does not take it back: see `junction_setup`.
    pub fn set_arrows(&mut self, lane: EdgeId, arrows: Option<Arrows>) {
        self.graph.set_arrows(lane, arrows);
        self.settle(&[], &[]);
    }

    /// Joins lane `entry` to lane `exit` through the junction between
    /// them, or with `on` false parts them, starting from the connections
    /// there now; see `Graph::set_connections`. Refuses, returning false,
    /// to part the last connection out of a road, which would leave its
    /// drivers nowhere to go, or to join lanes that do not meet. `undo` does
    /// not take it back: see `junction_setup`.
    pub fn connect(&mut self, entry: EdgeId, exit: EdgeId, on: bool) -> bool {
        let node = self.graph.edge(entry).to;
        if self.graph.edge(exit).from != node
            || !self.graph.edge_is_live(entry)
            || !self.graph.edge_is_live(exit)
        {
            return false;
        }
        let mut links = lanes::links(&self.graph, node);
        if on {
            links.push((entry, exit));
        } else {
            links.retain(|&link| link != (entry, exit));
            let road = self.graph.lanes_beside(entry);
            if !links.iter().any(|(from, _)| road.contains(from)) {
                return false;
            }
        }
        self.graph.set_connections(node, Some(links));
        self.settle(&[], &[]);
        true
    }

    /// Changes the phases of the lights at `node` by hand; see
    /// `Controls::edit_phases`.
    pub fn edit_phases(&mut self, node: NodeId, change: impl FnOnce(&mut PhasePlan)) {
        self.signal_history.remove(&node);
        self.controls.edit_phases(&self.graph, node, change);
    }

    /// Sets the green of a phase of the lights at `node`; see
    /// `Controls::set_phase_green`.
    pub fn set_phase_green(&mut self, node: NodeId, index: usize, seconds: f32) {
        // A press at the shortest or longest green changes nothing.
        use crate::controls::{LEAST_GREEN, MOST_GREEN};
        let phases = self.controls.phases(&self.graph, node);
        if phases
            .get(index)
            .is_none_or(|phase| phase.green == seconds.clamp(LEAST_GREEN, MOST_GREEN))
        {
            return;
        }
        self.signal_history.remove(&node);
        self.controls
            .set_phase_green(&self.graph, node, index, seconds);
    }

    /// Gives every way out of `lane` green in phase `index` of the lights
    /// at the end of the lane, or red if any had green.
    pub fn toggle_lane_in_phase(&mut self, index: usize, lane: EdgeId) {
        let exits: Vec<EdgeId> = (self.graph.turns(lane).iter())
            .map(|turn| turn.exit)
            .collect();
        self.edit_phases(self.graph.edge(lane).to, |phases| {
            let Some((on_green, _)) = phases.get_mut(index) else {
                return;
            };
            if on_green.iter().any(|m| m.entry == lane) {
                on_green.retain(|m| m.entry != lane);
            } else {
                on_green.extend(exits.iter().map(|&exit| Movement { entry: lane, exit }));
            }
        });
    }

    /// Moves phase `index` of the lights at `node` `by` places, earlier if
    /// negative, as far as there are phases.
    pub fn move_phase(&mut self, node: NodeId, index: usize, by: isize) {
        self.edit_phases(node, |phases| {
            let to = index.saturating_add_signed(by);
            if index < phases.len() && to < phases.len() {
                let phase = phases.remove(index);
                phases.insert(to, phase);
            }
        });
    }

    /// Takes phase `index` out of the lights at `node`.
    pub fn remove_phase(&mut self, node: NodeId, index: usize) {
        self.edit_phases(node, |phases| {
            if index < phases.len() {
                phases.remove(index);
            }
        });
    }

    /// Adds a phase at the end of the lights at `node`, red all round until
    /// lanes are given green.
    pub fn add_phase(&mut self, node: NodeId) {
        self.edit_phases(node, |phases| phases.push((Vec::new(), GREEN)));
    }

    /// Goes back to phases worked out from the roads at `node`.
    pub fn work_out_phases(&mut self, node: NodeId) {
        self.signal_history.remove(&node);
        self.controls.work_out_phases(node);
    }

    /// Whether a junction is as the game makes it: the lanes joined by the
    /// rule, with none of what `reset_junction` takes away.
    pub fn junction_is_default(&self, node: NodeId) -> bool {
        let graph = &self.graph;
        graph.connections_set(node).is_none()
            && !self.controls.has_lights(graph, node)
            && (graph.in_edges(node).iter()).all(|&lane| graph.arrows_set(lane).is_none())
            && (graph.segments_at(node).iter())
                .all(|&road| self.controls.sign(graph, node, road).is_none())
    }

    /// Takes a junction back to how it is by default: the lanes joined by
    /// the rule, with no arrows, connections, lights or signs.
    pub fn reset_junction(&mut self, node: NodeId) {
        for lane in self.graph.in_edges(node).to_vec() {
            if self.graph.arrows_set(lane).is_some() {
                self.graph.set_arrows(lane, None);
            }
        }
        self.graph.set_connections(node, None);
        self.controls.clear(node);
        self.settle(&[], &[]);
    }

    /// What the player set at the junction at `node`, to put back with
    /// `set_junction_setup`, as undo does.
    pub fn junction_setup(&self, node: NodeId) -> JunctionSetup {
        JunctionSetup {
            lanes: self.graph.lane_rules(node),
            controls: self.controls.kept(node),
        }
    }

    /// Puts back what the player set at the junction at `node`, as
    /// `junction_setup` gave it when the roads there were the same. What
    /// no longer fits after a change to the roads is still left out, as
    /// before.
    pub fn set_junction_setup(&mut self, node: NodeId, setup: &JunctionSetup) {
        self.graph.set_lane_rules(node, &setup.lanes);
        self.controls.keep(node, &setup.controls);
        self.settle(&[], &[]);
    }

    /// Goes up every time the roads change, whichever way.
    pub fn road_changes(&self) -> u32 {
        self.road_changes
    }

    /// The segments that each change to the roads made since
    /// `road_changes` was `changes` took away and those it put in, in
    /// order. An undo takes away what its change put in and puts back what
    /// it took away.
    pub fn settled_since(
        &self,
        changes: u32,
    ) -> impl Iterator<Item = (&[SegmentId], &[SegmentId])> + '_ {
        let from = self.settled.partition_point(|&(at, ..)| at <= changes);
        (self.settled[from..].iter()).map(|(_, dead, born)| (dead.as_slice(), born.as_slice()))
    }

    /// Forgets what `settled_since` would give, once the town has caught up
    /// with it.
    pub fn forget_settled(&mut self) {
        self.settled.clear();
    }

    /// Fits the traffic to roads that have just changed: the segments in
    /// `dead` went and those in `born` came.
    fn settle(&mut self, dead: &[SegmentId], born: &[SegmentId]) {
        self.signal_history.clear();
        self.road_changes += 1;
        if !dead.is_empty() {
            (self.settled).push((self.road_changes, dead.to_vec(), born.to_vec()));
        }
        // Drives on changed roads may be gone: those still waiting ask again.
        self.waiting.clear();
        self.queues
            .resize_with(self.graph.edge_count(), VecDeque::new);
        self.delays
            .resize(self.graph.edge_count(), Fading::default());
        self.flows
            .resize(self.graph.edge_count(), Fading::default());
        let edges_of = |segments: &[SegmentId]| -> Vec<EdgeId> {
            segments
                .iter()
                .flat_map(|&segment| self.graph.segment(segment).edges())
                .collect()
        };
        let (dead, born_edges) = (edges_of(dead), edges_of(born));
        // A lane that goes takes what its traffic lost with it, so that it
        // has none if an undo brings it back.
        for &edge in &dead {
            self.delays[edge.0 as usize] = Fading::default();
            self.flows[edge.0 as usize] = Fading::default();
        }
        let (moved, mut gone) = self.move_over(&dead, born, &born_edges);

        // Anyone whose way ahead is no longer there finds another to where
        // they were going.
        let graph = &self.graph;
        let vehicles = self
            .entities
            .query_mut::<(Entity, &mut Route, &Motion, &mut Trip)>();
        for (id, route, motion, trip) in vehicles {
            let here = moved.get(&id).map(|&(edge, _)| edge);
            let ahead = &route.edges[route.leg..];
            let intact = ahead.iter().all(|&edge| graph.edge_is_live(edge))
                && ahead
                    .windows(2)
                    .all(|pair| graph.leads_to(pair[0], pair[1]));
            // A vehicle that is in `gone` already is on a dead edge.
            if intact || (here.is_none() && !graph.edge_is_live(route.edge())) {
                continue;
            }
            let last = *route.edges.last().expect("not empty");
            let goal = if graph.edge_is_live(last) {
                Some((last, route.stop))
            } else {
                // The end of the trip moves with the road, as the vehicle does.
                let at = route.stop.unwrap_or(graph.edge(last).length);
                spots(graph, born, &born_edges, last, at)
                    .first()
                    .map(|spot| (spot.lane, route.stop.map(|_| spot.pos)))
            };
            let here = here.unwrap_or(route.edge());
            let free = |edge| graph.free_flow_time(edge);
            let rest = match goal {
                Some((goal, stop)) if goal == here && stop.is_none_or(|stop| stop > motion.pos) => {
                    Some((Vec::new(), stop))
                }
                Some((goal, stop)) => route_between(graph, here, goal, free).map(|mut rest| {
                    rest.push(goal);
                    (rest, stop)
                }),
                // The last road is gone. A trip to the end of it can still
                // get to where that was; one to a door on it cannot.
                None => Some(graph.edge(last).to)
                    .filter(|&end| route.stop.is_none() && graph.node_is_live(end))
                    .and_then(|end| route_on(graph, here, end, free))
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
        // The lanes at a junction that changed may lead elsewhere now.
        for route in self.entities.query_mut::<&mut Route>() {
            settle_next(&self.graph, route);
        }
    }

    /// Moves the vehicles in the lanes `dead` of roads that went to the
    /// roads `born`, whose lanes are `born_edges`. Returns where each one
    /// that found a place went, and those that found none.
    fn move_over(
        &mut self,
        dead: &[EdgeId],
        born: &[SegmentId],
        born_edges: &[EdgeId],
    ) -> (HashMap<Entity, (EdgeId, f32)>, Vec<Entity>) {
        // Vehicles on a road that went move to a new one in the same place,
        // front first, each in the nearest lane with room for it.
        let mut moving: Vec<(Entity, Vec<Spot>)> = Vec::new();
        for &edge in dead {
            for id in std::mem::take(&mut self.queues[edge.0 as usize]) {
                let pos = self
                    .entities
                    .query_one_mut::<&Motion>(id)
                    .expect("queued vehicle exists")
                    .pos;
                moving.push((id, spots(&self.graph, born, born_edges, edge, pos)));
            }
        }
        let front = |spots: &[Spot]| spots.first().map_or(f32::NEG_INFINITY, |spot| spot.pos);
        moving.sort_by(|a, b| front(&b.1).total_cmp(&front(&a.1)));
        let mut moved: HashMap<Entity, (EdgeId, f32)> = HashMap::new();
        let mut gone: Vec<Entity> = Vec::new();
        // The vehicles put in each lane so far.
        let mut placed: HashMap<EdgeId, Vec<Motion>> = HashMap::new();
        for (id, spots) in moving {
            // Where it was, or else the nearest place with room for it.
            let fits = spots.iter().filter_map(|spot| {
                let others = placed.get(&spot.lane).map_or(&[][..], Vec::as_slice);
                let length = self.graph.edge(spot.lane).length;
                room_near(others, spot.pos, length).map(|at| (*spot, at))
            });
            let pushed = |&(spot, at): &(Spot, f32)| (spot.pos - at).abs();
            let best = (fits.clone().find(|fit| pushed(fit) < ROOM_TO_CHANGE))
                .or_else(|| fits.min_by(|a, b| pushed(a).total_cmp(&pushed(b))));
            let Some((spot, at)) = best else {
                gone.push(id);
                continue;
            };
            let motion = self
                .entities
                .query_one_mut::<&mut Motion>(id)
                .expect("queued vehicle exists");
            if spot.turned {
                // Turned round where it stood.
                motion.speed = 0.0;
                motion.shift = spot.shift;
            } else {
                motion.shift += spot.shift;
            }
            let others = placed.entry(spot.lane).or_default();
            // Moved up behind another: no faster than that one.
            let ahead = others.iter().filter(|other| other.pos > at);
            if let Some(ahead) = ahead.min_by(|a, b| a.pos.total_cmp(&b.pos)) {
                motion.speed = motion.speed.min(ahead.speed);
            }
            motion.pos = at;
            others.push(*motion);
            moved.insert(id, (spot.lane, at));
        }
        (moved, gone)
    }

    /// A read-only view of all vehicles, for the questions drivers ask.
    fn traffic(&self) -> Traffic<'_> {
        Traffic {
            graph: &self.graph,
            params: &self.params,
            mobil: &self.mobil,
            tick: self.tick,
            queues: &self.queues,
            vehicles: self.entities.view(),
            controls: &self.controls,
            waiting: &self.waiting,
            lights: (self.controls.lit(&self.graph))
                .filter_map(|node| {
                    let lights = self.controls.lights_now(&self.graph, node, self.time())?;
                    Some((node, lights))
                })
                .collect(),
        }
    }
}

/// Settles which lane of the next road the lane a vehicle is in leads to:
/// of those it turns onto, the one that takes them furthest their way, by
/// `reach`, and the one their route names if no other takes them further.
/// If it leads nowhere on that road, the next edge stays a lane of that road
/// that the vehicle cannot turn into, and the vehicle has to move over before
/// the junction.
fn settle_next(graph: &Graph, route: &mut Route) {
    let (here, leg) = (route.edge(), route.leg);
    let Some(next) = route.next() else {
        return;
    };
    let mut best: Option<(u32, EdgeId)> = None;
    for turn in graph.turns_into(here, next) {
        let far = reach_by(graph, route, leg + 1, turn.exit, 0.0);
        if best.is_none_or(|(most, _)| far > most || (far == most && turn.exit == next)) {
            best = Some((far, turn.exit));
        }
    }
    if let Some((_, exit)) = best {
        route.edges[leg + 1] = exit;
    }
}

/// How many roads of their route a driver on `route` can follow from
/// `lane` without moving over: `FAR_ENOUGH` once that takes them
/// `LOOK_AHEAD` beyond the end of it, or to where their trip ends. There is
/// little room to move over on short pieces of road, as on a ring, so a
/// driver picks their lane before them. A lane that leads nowhere at all is
/// worse than one that only leads elsewhere.
fn reach(graph: &Graph, route: &Route, lane: EdgeId) -> u32 {
    if route.next().is_some() && graph.turns(lane).is_empty() {
        return 0;
    }
    reach_on(graph, route, route.leg + 1, lane, 0.0)
}

/// `reach` from `lane`, counting it, with `leg` the leg of `route` after
/// it and `far` how far it ends beyond the lane the driver is in, m.
fn reach_on(graph: &Graph, route: &Route, leg: usize, lane: EdgeId, far: f32) -> u32 {
    let Some(&next) = route.edges.get(leg) else {
        // One who pulls in at the end of their trip does so from the kerb.
        let kerb = route.stop.is_none() || graph.edge(lane).lane == 0;
        return if kerb { FAR_ENOUGH } else { 1 };
    };
    let mut most = 0;
    for turn in graph.turns_into(lane, next) {
        let far = reach_by(graph, route, leg, turn.exit, far);
        if far == FAR_ENOUGH {
            return FAR_ENOUGH;
        }
        most = most.max(far);
    }
    most + 1
}

/// `reach` from `exit`, leg `leg` of `route`, onto which a lane turns that
/// ends `far` beyond the lane the driver is in.
fn reach_by(graph: &Graph, route: &Route, leg: usize, exit: EdgeId, far: f32) -> u32 {
    let onto = graph.edge(exit);
    let far = far + onto.lane_end() - onto.lane_start();
    // Only up to a solid line on it is there room to move over (art.
    // 72.2), so a driver looks as far beyond it. Worked out only where it
    // can tell, as it costs most.
    let solid = || {
        [-1, 1]
            .into_iter()
            .filter_map(|step| graph.lane_beside(exit, step))
            .map(|other| lanes::solid_line(graph, exit, other))
            .fold(0.0, f32::max)
    };
    if far >= LOOK_AHEAD && (far >= LOOK_AHEAD + lanes::SOLID_LINE || far - solid() >= LOOK_AHEAD) {
        FAR_ENOUGH
    } else {
        reach_on(graph, route, leg + 1, exit, far)
    }
}

/// How much room a driver at `speed` needs before the end of a lane to
/// change lanes, m: room to slow for the turn from the new one. One standing
/// at the end can always go slowly.
fn room_to_slow(speed: f32) -> f32 {
    if speed < CRAWL {
        0.0
    } else {
        (speed * TIME_TO_CHANGE).max(ROOM_TO_SLOW)
    }
}

/// Whether a driver at `speed` is too close to stop before something
/// `distance` ahead, braking no harder than `braking`.
fn cannot_stop(speed: f32, distance: f32, braking: f32) -> bool {
    speed * speed > 2.0 * braking * distance
}

/// Whether the lane a vehicle on `route` is in does not lead to the next road
/// of its route, so that it has to move over before the junction.
fn leads_nowhere(graph: &Graph, route: &Route) -> bool {
    (route.next()).is_some_and(|next| graph.turn(route.edge(), next).is_none())
}

/// Whether a vehicle `length` long with its front at `at` leaves room
/// enough to the ones ahead of and behind it in a lane to move into it.
fn fits(ahead: Option<Motion>, at: f32, length: f32, behind: Option<Motion>) -> bool {
    ahead.is_none_or(|ahead| ahead.pos - ahead.length() - at >= ROOM_TO_CHANGE)
        && behind.is_none_or(|behind| at - length - behind.pos >= ROOM_TO_CHANGE)
}

/// The lanes that a vehicle on `route` drives from the one it is in, each
/// with the turn from it onto the next, for as long as each leads on to the
/// next road of the route.
fn lanes_ahead<'g>(
    graph: &'g Graph,
    route: &'g Route,
) -> impl Iterator<Item = (EdgeId, Option<&'g Turn>)> + 'g {
    let (mut lane, mut leg) = (Some(route.edge()), route.leg);
    std::iter::from_fn(move || {
        let here = lane?;
        let next = route.edges.get(leg + 1);
        // The lane the route names, as `settle_next` settles it, or else
        // the first of that road the lane turns onto.
        let turn =
            next.and_then(|&next| (graph.turn(here, next)).or_else(|| graph.turn_into(here, next)));
        lane = turn.map(|turn| turn.exit);
        leg += 1;
        Some((here, turn))
    })
}

/// A place in a lane that a vehicle can be moved to when its road changes.
#[derive(Clone, Copy)]
struct Spot {
    lane: EdgeId,
    /// How far along the lane, m.
    pos: f32,
    /// How far to the right of the middle of the lane the vehicle was, m.
    shift: f32,
    /// Whether the lane runs the other way to the one the vehicle was in.
    turned: bool,
}

/// Where a vehicle `pos` metres along `edge`, a lane of a road that went,
/// can be on the roads in `born`, whose lanes are `born_edges`, best first.
/// On a road that took the place of its own, between the same two
/// junctions, that is each lane of it that goes the vehicle's way, nearest
/// first, or each lane turned round if the road now runs only the other
/// way. Elsewhere it is the lane in the same place, if there is one.
fn spots(
    graph: &Graph,
    born: &[SegmentId],
    born_edges: &[EdgeId],
    edge: EdgeId,
    pos: f32,
) -> Vec<Spot> {
    let old = graph.edge(edge);
    let (point, direction) = (old.path.point_at(pos), old.path.direction_at(pos));
    let ends = |segment: SegmentId| {
        let road = graph.segment(segment);
        [road.from.min(road.to), road.from.max(road.to)]
    };
    let Some(&instead) = born.iter().find(|&&road| ends(road) == ends(old.segment)) else {
        let found = same_place(graph, born_edges, point, direction);
        return found
            .map(|(lane, pos)| Spot {
                lane,
                pos,
                shift: 0.0,
                turned: false,
            })
            .into_iter()
            .collect();
    };
    let spot = |lane: EdgeId| {
        let path = &graph.edge(lane).path;
        let (pos, _) = path.nearest(point);
        let facing = path.direction_at(pos);
        Spot {
            lane,
            pos,
            shift: (point - path.point_at(pos)).dot(facing.perp()),
            turned: facing.dot(direction) < 0.0,
        }
    };
    let mut spots: Vec<Spot> = graph.segment(instead).edges().map(spot).collect();
    let turned = spots.iter().all(|spot| spot.turned);
    spots.retain(|spot| spot.turned == turned);
    spots.sort_by(|a, b| a.shift.abs().total_cmp(&b.shift.abs()));
    spots
}

/// The place nearest `pos` on a lane `length` metres long where a vehicle
/// leaves room to each of `others` in it, if there is one.
fn room_near(others: &[Motion], pos: f32, length: f32) -> Option<f32> {
    let apart = VEHICLE_LENGTH + ROOM_TO_CHANGE;
    let free = |at: f32| {
        (0.0..=length).contains(&at) && others.iter().all(|other| (other.pos - at).abs() >= apart)
    };
    let beside = others
        .iter()
        .flat_map(|other| [other.pos - apart, other.pos + apart]);
    [pos]
        .into_iter()
        .chain(beside)
        .filter(|&at| free(at))
        .min_by(|a, b| (a - pos).abs().total_cmp(&(b - pos).abs()))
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

/// How much right of way a light gives: none on red, some on amber or a
/// permitted green, all on a protected green. Where there are no lights,
/// none: the signs and rules decide.
fn green_rank(signal: Option<Signal>) -> u8 {
    match signal {
        None | Some(Signal::Red) => 0,
        Some(Signal::Amber | Signal::Green { protected: false }) => 1,
        Some(Signal::Green { protected: true }) => 2,
    }
}

/// What a driver has decided to do in the current step.
#[derive(Clone, Copy, Default)]
struct Decision {
    accel: f32,
    /// Whether, and where, they hold back for the junction ahead.
    hold: Hold,
    /// Standing stuck at the end of their lane, with how long they wait
    /// before they go another way, s: `NO_ROOM_PATIENCE` with no room on the
    /// lane they leave by, `U_TURN_PATIENCE` with no gap to make a U-turn.
    patience: Option<f32>,
    /// The lane beside to move into at the end of the step, if any.
    change: Option<EdgeId>,
    /// Going another way at the end of the step, without stopping first.
    goes_round: bool,
    /// Going into the junction ahead in this step with no room on the lane
    /// they leave it by.
    enters_without_room: bool,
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
            // Right at the stretch, count it as at least the distance the
            // driver covers in a step: between a tenth of a metre for one
            // who creeps and half a metre for one who goes fast.
            let reach = from.max((speed * DT).clamp(0.1, 0.5));
            let needed = (speed * speed - limit * limit) / (2.0 * reach);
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
    let_in: Option<&'a LetIn>,
}

impl Vehicle<'_> {
    /// The driver's place among those holding back for a junction, lowest
    /// first: the step they came to a stand in, or `STILL_ROLLING`. `None`
    /// for a driver who is not holding back.
    fn turn_in_line(&self) -> Option<u64> {
        match self.give_way.waiting_since {
            Some(since) => Some(since),
            None if self.give_way.hold.holds_back() => Some(STILL_ROLLING),
            None => None,
        }
    }
}

/// A vehicle driving towards a junction that it has not yet entered.
struct Approaching<'a> {
    id: Entity,
    vehicle: Vehicle<'a>,
    /// The lane it comes into the junction by.
    edge: EdgeId,
    /// The lane it leaves the junction by, if its lane leads on its way.
    exit: Option<EdgeId>,
    /// How far its front is from the end of `edge`, m.
    to_line: f32,
    /// The soonest it can reach the end of `edge`, s.
    arrives_in: f32,
}

/// How a driver still on a lane before the one into a junction looks to
/// those at the junction: they are not holding back for it.
const ON_THEIR_WAY: GiveWay = GiveWay {
    hold: Hold::Goes,
    waiting_since: None,
    stuck_since: None,
    stopped: false,
};

/// Drivers holding back for one junction, and whom each gives way to among
/// them by the rules of the road.
struct Holders {
    /// The way through the junction of each.
    ways: Vec<Movement>,
    /// Whether the one at `i` gives way to the one at `j`, or to one who
    /// gives way to them, and so on, at `i * ways.len() + j`.
    waits_for: Vec<bool>,
    /// Whether each gives way to one who is not in a circle with them.
    held_from_outside: Vec<bool>,
}

impl Holders {
    /// Each way with its driver's turn in line, as `Vehicle::turn_in_line`.
    fn new(
        ways: Vec<(Movement, u64)>,
        gives_way: impl Fn((Movement, u64), (Movement, u64)) -> bool,
    ) -> Self {
        let n = ways.len();
        let direct: Vec<bool> = (ways.iter())
            .flat_map(|&a| ways.iter().map(move |&b| (a, b)))
            .map(|(a, b)| gives_way(a, b))
            .collect();
        let ways: Vec<Movement> = ways.into_iter().map(|(way, _)| way).collect();
        let mut waits_for = direct.clone();
        for k in 0..n {
            for i in 0..n {
                for j in 0..n {
                    waits_for[i * n + j] |= waits_for[i * n + k] && waits_for[k * n + j];
                }
            }
        }
        let held_from_outside = (0..n)
            .map(|a| (0..n).any(|b| direct[a * n + b] && !waits_for[b * n + a]))
            .collect();
        Holders {
            ways,
            waits_for,
            held_from_outside,
        }
    }

    fn find(&self, way: Movement) -> Option<usize> {
        self.ways.iter().position(|&other| other == way)
    }

    /// Whether `a` and `b` each wait for the other, through others.
    fn in_a_circle(&self, a: usize, b: usize) -> bool {
        let n = self.ways.len();
        self.waits_for[a * n + b] && self.waits_for[b * n + a]
    }
}

/// A vehicle with some part of it in a junction.
struct Crossing {
    movement: Movement,
    /// How far it has to go before its rear bumper is out, m.
    to_clear: f32,
    speed: f32,
    /// Whether its front is already on the lane it is leaving by.
    on_exit: bool,
    /// Whether it waits there to turn left or back (art. 14.1).
    waits: bool,
}

/// The state of all traffic at the start of a step.
struct Traffic<'w> {
    graph: &'w Graph,
    params: &'w IdmParams,
    mobil: &'w MobilParams,
    /// The step about to be taken.
    tick: u64,
    queues: &'w [VecDeque<Entity>],
    vehicles: hecs::ViewBorrow<'w, (&'w Route, &'w Motion, &'w GiveWay, Option<&'w LetIn>)>,
    controls: &'w Controls,
    waiting: &'w [Waiting],
    /// The lights at each junction that has them, as they are in this step.
    lights: HashMap<NodeId, LightsNow>,
}

impl Traffic<'_> {
    fn get(&self, id: Entity) -> Vehicle<'_> {
        let (route, motion, give_way, let_in) =
            self.vehicles.get(id).expect("queued vehicle exists");
        Vehicle {
            route,
            motion,
            give_way,
            let_in,
        }
    }

    /// Where in the queue of `lane` a vehicle with its front at `at` would
    /// go.
    fn place_in(&self, lane: EdgeId, at: f32) -> usize {
        let queue = &self.queues[lane.0 as usize];
        queue.partition_point(|&other| self.get(other).motion.pos > at)
    }

    /// Where in the queue of `lane` a vehicle with its front at `at` would
    /// go, and the ones that would then be just ahead of it and just behind.
    fn neighbours(&self, lane: EdgeId, at: f32) -> (usize, Option<Motion>, Option<Motion>) {
        let queue = &self.queues[lane.0 as usize];
        let place = self.place_in(lane, at);
        let ahead = place
            .checked_sub(1)
            .map(|ahead| *self.get(queue[ahead]).motion);
        let behind = queue.get(place).map(|&behind| *self.get(behind).motion);
        (place, ahead, behind)
    }

    /// The driver just ahead of a vehicle with its front at `at` in `lane`,
    /// or with none, the last on a lane it runs on into.
    fn ahead_in(&self, lane: EdgeId, at: f32) -> Option<Entity> {
        if let Some(ahead) = self.place_in(lane, at).checked_sub(1) {
            return Some(self.queues[lane.0 as usize][ahead]);
        }
        let last = |turn: &Turn| self.queues[turn.exit.0 as usize].back().copied();
        let pos = |id: Entity| self.get(id).motion.pos;
        (self.graph.turns(lane).iter())
            .filter_map(last)
            .min_by(|&a, &b| pos(a).total_cmp(&pos(b)))
    }

    /// Whether, by the zipper (art. 12bis), one `to_end` from the end of
    /// `narrowing`, a lane that narrows, does not yet move over into `lane`,
    /// as one with their front at `at` in `lane` sees it. In slow traffic
    /// they move over only just before the end, and only if the last to go
    /// on in `lane` was not let in there.
    fn zip_waits(&self, narrowing: EdgeId, lane: EdgeId, at: f32, to_end: f32) -> bool {
        if !lanes::narrows(self.graph, narrowing) {
            return false;
        }
        let Some(ahead) = self.ahead_in(lane, at).map(|id| self.get(id)) else {
            return false;
        };
        let node = self.graph.edge(narrowing).to;
        let let_in = ahead.let_in.is_some_and(|let_in| let_in.0 == node);
        ahead.motion.speed < ZIP_SPEED && (let_in || to_end > ZIP_AT)
    }

    /// Outside a built-up area a driver passes only on the left (art.
    /// 16.3): the driver just ahead in the lane on the left of `me`, in
    /// `lane`, as one to follow, if that one goes slower than `me` but not
    /// so slowly that traffic is dense. This is the European rule of MOBIL
    /// (Kesting, Treiber and Helbing, 2007).
    fn to_pass_on_the_left(&self, lane: EdgeId, me: Vehicle) -> Option<Leader> {
        if me.motion.speed <= DENSE_TRAFFIC || !self.graph.area_of(lane).outside_town() {
            return None;
        }
        let left = self.graph.lane_beside(lane, 1)?;
        let at = self.graph.across(lane, left, me.motion.pos);
        let (_, ahead, _) = self.neighbours(left, at);
        ahead
            .filter(|ahead| ahead.speed > DENSE_TRAFFIC && ahead.speed < me.motion.speed)
            .map(|ahead| Leader {
                gap: ahead.pos - ahead.length() - at,
                speed: ahead.speed,
            })
    }

    /// Length of the turn from lane `entry` to lane `exit`, or zero if there
    /// is none.
    fn turn_length(&self, entry: EdgeId, exit: EdgeId) -> f32 {
        self.graph.turn(entry, exit).map_or(0.0, |turn| turn.length)
    }

    /// The position on its current edge at which a vehicle on `route` that
    /// has further to go is done with it: at the end of the turn onto the
    /// next edge.
    fn end_of_leg(&self, route: &Route) -> f32 {
        let turn = route
            .next()
            .map_or(0.0, |next| self.turn_length(route.edge(), next));
        self.graph.edge(route.edge()).lane_end() + turn
    }

    /// What the driver at `place` in the queue of `edge` does this step.
    fn decide(&self, edge_id: EdgeId, place: usize) -> Decision {
        let queue = &self.queues[edge_id.0 as usize];
        let id = queue[place];
        let me = self.get(id);
        let pace = self.pace(me);
        let mut class_params = *self.params;
        class_params.max_accel *= me.motion.class.accel_factor();
        let desired = pace.desired * me.motion.class.speed_factor();
        let accel_behind =
            |leader| idm::acceleration(&class_params, me.motion.speed, desired, leader);

        let behind_leader = accel_behind(self.leader(edge_id, place));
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
            && self.way_round(id).is_some();
        // So at the line they no longer move over.
        let change = (!goes_round)
            .then(|| self.lane_change(edge_id, place, pace.desired))
            .flatten();
        let gives_way = first_to_arrive && (wrong_lane || self.must_give_way(id, me));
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
            let accel = accel.min(through);
            let enters = first_to_arrive
                && me.motion.pos + idm::integrate(me.motion.speed, accel, DT).0 > lane_end;
            // Nobody who goes on goes round: one who goes round is the first
            // to arrive in the wrong lane, and so holds back.
            return Decision {
                accel,
                change,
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
                me.route
                    .next()
                    .is_some_and(u_turn)
                    .then_some(U_TURN_PATIENCE)
            },
            change,
            goes_round,
            enters_without_room: false,
        }
    }

    /// Another way for a vehicle from the end of the lane it is in, as the
    /// roads to drive after it: by the turn from that lane with room beyond
    /// it, other than the one it waited to make, that gets it soonest to the
    /// end of its route. `None` if no such turn leads on to there.
    fn way_round(&self, id: Entity) -> Option<Vec<EdgeId>> {
        let graph = self.graph;
        let route = self.get(id).route;
        let (entry, last) = (route.edge(), *route.edges.last().expect("not empty"));
        let time = |edges: &[EdgeId]| -> f32 {
            edges.iter().map(|&edge| graph.free_flow_time(edge)).sum()
        };
        (graph.turns(entry).iter())
            .map(|turn| turn.exit)
            // Not the turn they waited to make.
            .filter(|&exit| Some(exit) != route.next())
            .filter(|&exit| self.room_to_leave(entry, exit, SURE_TO_CLOSE_UP, None))
            .filter_map(|exit| {
                let mut edges = vec![exit];
                if graph.way_of(exit) != graph.way_of(last) {
                    edges.extend(route_between(graph, exit, last, |edge| {
                        graph.free_flow_time(edge)
                    })?);
                    edges.push(last);
                }
                Some((time(&edges), edges))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, edges)| edges)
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
        for (leg, (edge, turn)) in lanes_ahead(self.graph, route).enumerate() {
            let edge = self.graph.edge(edge);
            for bend in &edge.bends {
                if bend.to + start > 0.0 {
                    pace.slow_for(bend.speed, bend.from + start, speed);
                }
            }
            if route.leg + leg + 1 == route.edges.len() {
                if let Some(stop) = route.stop {
                    pace.slow_for(PARKING_SPEED, start + stop, speed);
                }
                break;
            }
            let Some(turn) = turn else {
                break;
            };
            let turn_start = start + edge.lane_end();
            let lane = self.graph.edge(turn.exit);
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

    /// Which way a driver on `route` in `lane` has to move over to reach the
    /// nearest of the lanes beside that take them furthest their way, by
    /// `reach`: 1 to the left, -1 to the right. `None` if no lane beside
    /// takes them further. So one in a lane that leads elsewhere moves over
    /// even to a lane from which they must move over again later, and one in
    /// a lane that leads nowhere at all to any lane that leads somewhere, to
    /// go another way from there.
    fn way_over(&self, route: &Route, lane: EdgeId) -> Option<i32> {
        let mine = reach(self.graph, route, lane);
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

    /// Whether a driver on `route` at `pos` along their lane is past the
    /// start of a solid line between it and the lane they would move over
    /// to, so that they can no longer move over (art. 72.2).
    fn past_the_solid_line(&self, route: &Route, pos: f32) -> bool {
        let lane = route.edge();
        // Far from the end, before working out which way they move over.
        self.graph.edge(lane).lane_end() - pos < lanes::SOLID_LINE
            && (self.way_over(route, lane))
                .and_then(|way| self.graph.lane_beside(lane, way))
                .is_some_and(|other| lanes::parted(self.graph, lane, other, pos))
    }

    /// The lane beside that the driver at `place` in the queue of `edge`
    /// moves into at the end of this step, if any.
    fn lane_change(&self, edge_id: EdgeId, place: usize, desired: f32) -> Option<EdgeId> {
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
        let to_end = match (me.route.next(), me.route.stop) {
            (None, Some(stop)) => stop - pos,
            _ => edge.lane_end() - pos,
        };
        let target = self.graph.edge(lane);
        let at = self.graph.across(edge_id, lane, pos);
        let urge = match self.way_over(me.route, edge_id) {
            Some(way) if way == step => {
                if self.zip_waits(edge_id, lane, at, to_end) {
                    Urge::Stay
                } else {
                    Urge::Must
                }
            }
            Some(_) => Urge::Stay,
            None if to_end < PLAN_AHEAD
                && reach(self.graph, me.route, lane) < reach(self.graph, me.route, edge_id) =>
            {
                Urge::Stay
            }
            None => Urge::Free,
        };
        // Art. 21.3: outside a built-up area, a truck keeps to the two lanes
        // on the right, unless its way on is from further left.
        let outside_town = self.graph.area_of(edge_id).outside_town();
        let truck = me.motion.class == VehicleClass::Truck;
        let truck_out_too_far = truck && urge == Urge::Free && target.lane >= 2 && outside_town;
        // Art. 72.2: nor across the solid line before a junction.
        if urge == Urge::Stay
            || truck_out_too_far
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
        if !fits(new_leader, at, length, new_follower) {
            return None;
        }
        // Each driver's acceleration behind the one ahead of them, if any.
        let follow = |them: Motion, desired: f32, ahead: Option<Motion>| {
            let leader = ahead.map(|ahead| Leader {
                gap: ahead.pos - ahead.length() - them.pos,
                speed: ahead.speed,
            });
            idm::acceleration(self.params, them.speed, desired, leader)
        };
        let limit = edge.speed_limit;
        let change = Change {
            driver: Accels {
                now: follow(now, desired, old_leader),
                after: follow(after, desired, new_leader),
            },
            new_follower: new_follower.map(|them| Accels {
                now: follow(them, limit, new_leader),
                after: follow(them, limit, Some(after)),
            }),
            old_follower: old_follower.map(|them| Accels {
                now: follow(them, limit, Some(now)),
                after: follow(them, limit, old_leader),
            }),
            to_the_right: step < 0,
            outside_town,
        };
        // Nor does a driver move into the room of one about to come onto the
        // lane through the junction at its start.
        (mobil::changes(self.mobil, &change, urge) && !self.takes_room(lane, at)).then_some(lane)
    }

    /// A driver ahead in a lane beside, or level with this one, who has to
    /// move into or across this lane before theirs ends, as one to follow, so
    /// as to leave them a gap to move into. Of two drivers level with each
    /// other, the one that came first lets the other in.
    fn letting_in(&self, edge_id: EdgeId, id: Entity, me: Vehicle) -> Option<Leader> {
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
                let to_end = self.graph.edge(lane).lane_end() - them.motion.pos;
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

    /// The nearest driver waiting to be let out of a drive a little way
    /// ahead on this lane, as a vehicle standing where they would be once
    /// out, with a metre to spare. Not one whose spot the vehicle ahead is
    /// standing over: stopping for one who cannot pull out would hold up
    /// the traffic behind for nothing. One ahead that still moves, however
    /// slowly, will be gone in a while.
    fn letting_out(&self, edge_id: EdgeId, place: usize, me: Vehicle) -> Option<Leader> {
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
        let room_for = |pos: f32| {
            ahead.is_none_or(|ahead| {
                ahead.speed > 0.0 || ahead.pos - VEHICLE_LENGTH >= pos + self.params.min_gap
            })
        };
        let stopping = me.motion.speed.powi(2) / (2.0 * self.params.comfort_decel);
        here.filter(|waiting| room_for(waiting.pos))
            .map(|waiting| waiting.pos - VEHICLE_LENGTH - 1.0 - me.motion.pos)
            // One who is already too close to stop with room to spare goes
            // on, without braking for nothing.
            .filter(|&gap| gap > self.params.min_gap - 1.0 + stopping && gap < LET_OUT_REACH)
            .min_by(f32::total_cmp)
            .map(|gap| Leader { gap, speed: 0.0 })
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
        let lights = self.lights.get(&edge.to);
        let signal = lights.map(|lights| lights.signal(movement));
        if self.stops_for_lights(movement, signal, speed, to_junction) {
            return true;
        }
        if cannot_stop(speed, to_junction, HARD_BRAKING) {
            // One who creeps up to the line, when room ahead has just gone,
            // is stopped dead there rather than stand in the junction: they
            // could stop with hard braking within a step's drive past it.
            let creeps = !cannot_stop(speed, to_junction + speed * DT, HARD_BRAKING);
            return creeps && !self.room_to_leave(movement.entry, exit, CRAWL, None);
        }
        if !me.give_way.stopped
            && self.controls.sign(self.graph, edge.to, edge.segment) == Some(Sign::Stop)
        {
            return true;
        }
        // One who can still stop comfortably goes only into room that will
        // not go before they are through. One who has come on too far for
        // that goes on into the room there is.
        let comfort = self.params.comfort_decel;
        let i_came_on = !me.give_way.hold.holds_back() && cannot_stop(speed, to_junction, comfort);
        let closing = if i_came_on { CRAWL } else { SURE_TO_CLOSE_UP };
        if !self.room_to_leave(movement.entry, exit, closing, None) {
            return true;
        }
        let arrive_in = self.time_to_cover(to_junction, speed, edge.speed_limit);
        if self.junction_occupied(movement, arrive_in, None) {
            return true;
        }

        let clear = self.clear_times(movement, turn, arrive_in, turn.length, speed);
        let my_right_of_way = self.controls.right_of_way(self.graph, movement);
        // Worked out only when two who hold back meet, and then only once.
        let holders = OnceCell::new();
        let holders =
            || holders.get_or_init(|| self.holders(edge.to, my_right_of_way, green_rank(signal)));
        self.approaching(edge.to, clear.0.max(clear.1), |other| {
            let Some(theirs) = self.comes_in_time(&other, movement, clear) else {
                return false;
            };
            // Those who stop for their light are not going; a better green
            // than theirs goes first.
            let their_signal = lights.map(|lights| lights.signal(theirs));
            let (motion, to_line) = (other.vehicle.motion, other.to_line);
            if self.stops_for_lights(theirs, their_signal, motion.speed, to_line) {
                return false;
            }
            let (mine, their) = (green_rank(signal), green_rank(their_signal));
            // Between one who holds back and one who has come on too
            // far to stop comfortably for the line, the one coming on
            // goes first, whoever has the right of way, unless a sign or
            // a U-turn (art. 12.4) tells them to give way to the other.
            let they_hold_back = other.vehicle.give_way.hold.holds_back();
            let they_came_on = !they_hold_back && cannot_stop(motion.speed, to_line, comfort);
            // One standing at the line for room is not going yet. Worked out
            // after the rest, as it costs most.
            !self.waits_for_room(&other, theirs.exit) && {
                let their_right_of_way = self.controls.right_of_way(self.graph, theirs);
                if my_right_of_way != their_right_of_way {
                    my_right_of_way < their_right_of_way
                } else if me.give_way.hold.holds_back() && they_came_on {
                    true
                } else if i_came_on && they_hold_back {
                    false
                } else if mine != their {
                    mine < their
                } else {
                    let us = (id, me, movement);
                    self.gives_way_to(us, (other.id, other.vehicle, theirs), holders)
                }
            }
        })
    }

    /// Whether a vehicle that pulls out onto `lane` with its front at `pos`,
    /// or moves into it there, takes the room on the lane of one who has
    /// come on too far to stop comfortably for the junction at its start,
    /// bound for the lane.
    fn takes_room(&self, lane: EdgeId, pos: f32) -> bool {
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

    /// Whether a driver making `movement`, at `speed` and `to_line` m from
    /// the line, stops for `signal`, what the lights show them. Those who
    /// wait for them count on the same answer. On red they stop if they can,
    /// braking as hard as it takes. On amber they stop if they can do so
    /// comfortably (art. 61.1.2°), even one who waits at the line for a gap:
    /// they wait inside the junction instead, and clear it when the light
    /// turns (art. 14.1). The one exception is a U-turner with no room to
    /// wait inside, as on a road with one lane each way. Standing at the
    /// line, they go on amber while those they wait for stop. Otherwise one
    /// who faces a steady stream would never get through, as a U-turn gives
    /// way to everyone (art. 12.4).
    fn stops_for_lights(
        &self,
        movement: Movement,
        signal: Option<Signal>,
        speed: f32,
        to_line: f32,
    ) -> bool {
        match signal {
            Some(Signal::Red) => !cannot_stop(speed, to_line, HARD_BRAKING),
            Some(Signal::Amber) => {
                let goes_from_the_line = speed < CRAWL
                    && to_line < AT_THE_LINE
                    && junction::turns_back(self.graph, movement)
                    && self.waiting_place(movement).is_none();
                !goes_from_the_line && !cannot_stop(speed, to_line, STOP_FOR_LIGHTS)
            }
            _ => false,
        }
    }

    /// Whether one standing at the line for room on the lane they leave the
    /// junction by, `exit`, is holding back for that. They are not going yet.
    fn waits_for_room(&self, other: &Approaching, exit: EdgeId) -> bool {
        other.vehicle.give_way.hold.holds_back()
            && other.vehicle.motion.speed < CRAWL
            && other.to_line < AT_THE_LINE
            && !self.room_to_leave(other.edge, exit, SURE_TO_CLOSE_UP, None)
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
                    && !self.stops_for_lights(way, signal, speed, to_line)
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
    fn room_to_leave(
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
        // Each with its front and whether it closes up. One still
        // coming out of the turn onto the lane may drive it slowly, but has
        // room to go on into, as do those on their way.
        let out_of_turn = lane.lane_start() + VEHICLE_LENGTH;
        let on_lane = |&id: &Entity| {
            let motion = self.get(id).motion;
            let least = if motion.pos < out_of_turn {
                CRAWL
            } else {
                closing
            };
            (motion.pos, motion.speed >= least)
        };
        let split = pulling_out.map_or(queue.len(), |pos| {
            queue.partition_point(|&id| self.get(id).motion.pos > pos)
        });
        let on_it = (queue.range(..split).map(on_lane))
            .chain(pulling_out.map(|pos| (pos, false)))
            .chain(queue.range(split..).map(on_lane));
        let mut on_their_way: Vec<(f32, bool)> = self
            .crossing(node)
            .filter(|other| !other.on_exit && other.movement.exit == exit)
            .map(|other| {
                (
                    lane.lane_start() - other.to_clear + VEHICLE_LENGTH,
                    other.speed >= CRAWL,
                )
            })
            .collect();
        // With nobody on the lane or on their way to it, it has room,
        // however short.
        if queue.is_empty() && pulling_out.is_none() && on_their_way.is_empty() {
            return true;
        }
        on_their_way.sort_by(|a, b| b.0.total_cmp(&a.0));
        // How far along the lane the front of each in turn gets, and in the
        // end that of the driver.
        let last = on_it
            .chain(on_their_way)
            .fold(beyond, |ahead, (pos, closes_up)| {
                if closes_up {
                    ahead - each
                } else {
                    pos.min(ahead - each)
                }
            });
        let reach = last - each;
        reach - lane.lane_start() >= VEHICLE_LENGTH.min(lane.lane_end() - lane.lane_start())
    }

    /// Whether there is room for a driver on `route` on the lane they leave
    /// the junction ahead by, or they leave none, counting vehicles as
    /// moving from the speed `closing`.
    fn room_ahead(&self, route: &Route, closing: f32) -> bool {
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
    /// where the way of those they give way to comes too near the line. A
    /// U-turn from a road with one lane each way has no such place: the
    /// oncoming lane is right beside them.
    fn waiting_place(&self, movement: Movement) -> Option<f32> {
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
    fn stop_instead(&self, movement: Movement) -> Option<f32> {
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
    fn way_in(&self, me: Vehicle) -> Option<f32> {
        let movement = Movement {
            entry: me.route.edge(),
            exit: me.route.next()?,
        };
        let edge = self.graph.edge(movement.entry);
        let (to_junction, speed) = (edge.lane_end() - me.motion.pos, me.motion.speed);
        let may = match self.lights.get(&edge.to)?.signal(movement) {
            Signal::Green { protected } => !protected,
            signal => !self.stops_for_lights(movement, Some(signal), speed, to_junction),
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
    fn still_waits(&self, me: Vehicle, movement: Movement) -> bool {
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
        let clear = self.clear_times(movement, turn, 0.0, to_go, me.motion.speed);
        self.approaching(edge.to, clear.0.max(clear.1), |other| {
            let Some(theirs) = self.comes_in_time(&other, movement, clear) else {
                return false;
            };
            let (speed, to_line) = (other.vehicle.motion.speed, other.to_line);
            !self.stops_for_lights(theirs, Some(lights.signal(theirs)), speed, to_line)
                && self.yields_on_green(movement, theirs)
                && !self.waits_for_room(&other, theirs.exit)
        })
    }

    /// How long until a driver making `movement` at `speed`, who starts on
    /// its `turn` in `start_in` s with `to_go` m of it then ahead, is clear
    /// of the way of one who crosses theirs, and of one who leaves by the
    /// same lane, s. Through the junction no faster than the turn allows.
    fn clear_times(
        &self,
        movement: Movement,
        turn: &Turn,
        start_in: f32,
        to_go: f32,
        speed: f32,
    ) -> (f32, f32) {
        let turn_speed = self.graph.edge(movement.entry).speed_limit.min(turn.speed);
        let clear_in = |clearance| {
            start_in
                + self.time_to_cover(to_go + clearance, speed.min(turn_speed), turn_speed)
                + SAFETY_TIME
        };
        (clear_in(VEHICLE_LENGTH), clear_in(MERGE_CLEARANCE))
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
    fn approaching<'s>(
        &'s self,
        node: NodeId,
        seconds: f32,
        mut wanted: impl FnMut(Approaching<'s>) -> bool,
    ) -> bool {
        // Lanes still to look at, each with how far the junction is from
        // its end and the soonest anyone on it can arrive.
        let mut to_look_at: Vec<(EdgeId, f32, f32)> = Vec::new();
        let mut looked_at: Vec<EdgeId> = Vec::new();
        for &entry in self.graph.in_edges(node) {
            looked_at.clear();
            to_look_at.push((entry, 0.0, 0.0));
            while let Some((lane, beyond, soonest)) = to_look_at.pop() {
                looked_at.push(lane);
                let further_back =
                    match self.coming_along(entry, lane, soonest, seconds, &mut wanted) {
                        ControlFlow::Break(()) => return true,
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
            let arrives_in = self
                .time_to_cover(to_line.max(0.0), motion.speed, limit)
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
    fn held_by_lights(&self, route: &Route) -> bool {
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
                gap: ahead.pos - ahead.length() - me.motion.pos,
                speed: ahead.speed,
            });
        }
        // First on this edge: follow the last vehicle on the next occupied
        // edge of the route. `start` is where the edge being looked at
        // starts, as a distance ahead.
        let route = me.route;
        let mut start = -me.motion.pos;
        for (from, turn) in lanes_ahead(self.graph, route) {
            let turn = turn?;
            let onto = turn.exit;
            start +=
                self.graph.edge(from).lane_end() + turn.length - self.graph.edge(onto).lane_start();
            if start > LOOKAHEAD {
                break;
            }
            if let Some(&last) = self.queues[onto.0 as usize].back() {
                let ahead = self.get(last).motion;
                return Some(Leader {
                    gap: start + ahead.pos - ahead.length(),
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
            gap: start + ahead.pos - ahead.length(),
            speed: ahead.speed,
        })
    }

    /// Position of the rear bumper of the last vehicle on `edge`.
    fn rear_of_last(&self, edge: EdgeId) -> Option<f32> {
        let &last = self.queues[edge.0 as usize].back()?;
        let last = self.get(last).motion;
        Some(last.pos - last.length())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Lanes;
    use crate::maps;
    use crate::route::shortest_route;
    use crate::testing::{self, Arm, Crossroads, EAST, NORTH, SOUTH, WEST, crossroads, straight};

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
    pub(super) const FULL_BRAKING: f32 = 9.8;

    /// Panics if two vehicles whose paths conflict are inside one junction.
    /// Two that leave by the same lane may be, once the one in front is on it,
    /// and one who waits inside to turn may be, with their front
    /// `WAITING_CLEARANCE` from the way of the other.
    fn assert_no_conflict_in_junctions(world: &World) {
        let traffic = world.traffic();
        // Whether `waiter` waits inside with their front that far from the
        // way of `other`, give or take a little.
        let waits_short_of = |waiter: &Crossing, other: &Crossing| {
            let Movement { entry, exit } = waiter.movement;
            let turn = world
                .graph
                .turn(entry, exit)
                .expect("in the junction")
                .length;
            let front = turn + VEHICLE_LENGTH - waiter.to_clear;
            let clearance = WAITING_CLEARANCE - 0.25;
            waiter.waits
                && front
                    <= junction::room_short_of(
                        &world.graph,
                        waiter.movement,
                        other.movement,
                        clearance,
                    )
        };
        for node in world.graph.live_nodes() {
            let crossing: Vec<Crossing> = traffic.crossing(node).collect();
            for (index, a) in crossing.iter().enumerate() {
                for b in &crossing[index + 1..] {
                    let following = a.movement.exit == b.movement.exit && (a.on_exit || b.on_exit);
                    let short_of = waits_short_of(a, b) || waits_short_of(b, a);
                    assert!(
                        following
                            || short_of
                            || !junction::conflict(&world.graph, a.movement, b.movement),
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
    pub(super) fn run_for(world: &mut World, seconds: f32) -> (Vec<f32>, f32) {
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
            graph.segment(bend).forward[0],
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
    fn the_clear_brush_takes_only_the_vehicles_under_it() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0), (600.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 10.0);
        let mut world = World::new(graph);
        let near = world.spawn(route.clone()).unwrap();
        let far = world.spawn(route[2..].to_vec()).unwrap();
        let stroke = [Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0)];

        assert_eq!(world.traffic_under(&stroke, 18.0).len(), 1);
        assert_eq!(world.clear_traffic_under(&stroke, 18.0), 1);
        assert!(!world.entities.contains(near));
        assert!(world.entities.contains(far));
        assert_eq!(world.vehicle_count(), 1);
        // The one left drives on as before.
        for _ in 0..100 {
            world.step();
        }
        assert!(world.entities.contains(far));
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
        let id = world.spawn_way(way, 0.0).unwrap();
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
                from_door += world.spawn_way(between_doors.clone(), 0.0).is_ok() as usize;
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
    fn a_driver_who_has_waited_long_takes_a_smaller_gap() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        let car = world.spawn(route.clone()).unwrap();
        run_for(&mut world, 12.0);
        let coming = *world.entities.get::<&Motion>(car).unwrap();
        assert!(coming.speed > 9.0, "{coming:?}");
        // A door with its drive 30 m ahead of a car at the speed limit.
        let way = Way {
            edges: route,
            start: coming.pos + 30.0 + VEHICLE_LENGTH,
            stop: 590.0,
        };
        // Too close for one who has just come out, not for one who has
        // waited half a minute.
        assert_eq!(world.spawn_way(way.clone(), 0.0), Err(SpawnError::Blocked));
        assert!(world.spawn_way(way, PATIENCE).is_ok());
        let mut hardest_braking: f32 = 0.0;
        for _ in 0..200 {
            let (_, braking) = run_for(&mut world, DT);
            hardest_braking = hardest_braking.max(braking);
        }
        assert!(
            hardest_braking <= FIRM_BRAKING + 0.5,
            "braked at {hardest_braking} m/s²"
        );
    }

    #[test]
    fn a_queue_of_drivers_pulls_out_into_steady_traffic_in_good_time() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 10.0);
        let mut world = World::new(graph);
        let way = Way {
            edges: route.clone(),
            start: 150.0,
            stop: 150.0,
        };
        // Traffic every 1.8 s: never a gap that even a driver out of
        // patience would take, so each has to be let out.
        let mut first_try: Option<f32> = None;
        let (mut out, mut hardest_braking) = (0, 0.0f32);
        while out < 10 && world.time() < 400.0 {
            if world.tick.is_multiple_of(18) {
                world.spawn(route.clone()).ok();
            }
            // Ten drivers at one door, each looking for a gap every 2 s.
            if world.time() > 20.0 && world.tick.is_multiple_of(20) {
                let since = *first_try.get_or_insert(world.time());
                if world.spawn_way(way.clone(), world.time() - since).is_ok() {
                    out += 1;
                    first_try = None;
                }
            }
            let (_, braking) = run_for(&mut world, DT);
            hardest_braking = hardest_braking.max(braking);
        }
        assert_eq!(out, 10, "only {out} got out by {} s", world.time());
        // Each is let out within ten seconds of asking to be. Patience alone
        // would take them about 36 s each.
        let each = (world.time() - 20.0) / 10.0;
        assert!(each < LET_OUT_AFTER + 10.0, "{each} s each");
        assert!(
            hardest_braking <= FIRM_BRAKING + 0.5,
            "braked at {hardest_braking} m/s²"
        );
    }

    #[test]
    fn a_driver_who_has_waited_long_is_let_out_though_others_come_to_the_door() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (300.0, 0.0), (600.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 10.0);
        let mut world = World::new(graph);
        let way = Way {
            edges: route.clone(),
            start: 150.0,
            stop: 150.0,
        };
        // Dense traffic, one driver who has waited long, and a new driver at
        // the same door between each of their looks.
        let mut long_waiter_out = None;
        while long_waiter_out.is_none() && world.time() < 200.0 {
            if world.tick.is_multiple_of(18) {
                world.spawn(route.clone()).ok();
            }
            if world.time() > 20.0 && world.tick.is_multiple_of(20) {
                let waited = 100.0 + world.time();
                if world.spawn_way(way.clone(), waited).is_ok() {
                    long_waiter_out = Some(world.time());
                }
            }
            if world.time() > 20.0 && world.tick % 20 == 7 {
                // A new driver who finds no gap leaves the plea be.
                let asked = !world.waiting.is_empty();
                if world.spawn_way(way.clone(), 0.0).is_err() {
                    assert_eq!(!world.waiting.is_empty(), asked);
                }
            }
            run_for(&mut world, DT);
        }
        let out = long_waiter_out.expect("the long waiter never got out");
        assert!(out < 20.0 + 3.0 * ASKING_FOR, "out at {out} s");
    }

    #[test]
    fn a_driver_too_close_to_stop_comfortably_does_not_brake_to_let_someone_out() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        let car = world.spawn(route.clone()).unwrap();
        run_for(&mut world, 12.0);
        let coming = *world.entities.get::<&Motion>(car).unwrap();
        // A driver who has waited long at a door 12 m ahead of a car at the
        // speed limit, which needs 25 m to stop comfortably.
        let way = Way {
            edges: route,
            start: coming.pos + 12.0 + VEHICLE_LENGTH,
            stop: 590.0,
        };
        assert!(world.spawn_way(way, 100.0).is_err());
        assert!(!world.waiting.is_empty());
        run_for(&mut world, 2.0);
        let speed = world.entities.get::<&Motion>(car).unwrap().speed;
        assert!(
            speed > coming.speed - 0.3,
            "{} then {speed} m/s",
            coming.speed
        );
    }

    /// Has a vehicle go on at `speed`, as one that leads a slow queue.
    fn hold(world: &mut World, id: Entity, speed: f32) {
        world
            .entities
            .query_one_mut::<&mut Motion>(id)
            .unwrap()
            .speed = speed;
    }

    /// Keeps a vehicle standing at `pos`, as one that has broken down.
    fn stand(world: &mut World, id: Entity, pos: f32) {
        set_motion(world, id, pos, 0.0);
    }

    /// A crossroads with a car broken down at the start of the way out to
    /// the east, so that there is no room on it for another.
    fn crossroads_blocked_to_the_east(speeds: [f32; 4]) -> (World, Crossroads, Entity, f32) {
        let roads = crossroads(speeds);
        let out_east = roads.out[EAST];
        let pos = roads.graph.edge(out_east).lane_start() + VEHICLE_LENGTH + 3.0;
        let mut world = World::new(roads.graph.clone());
        let broken_down = put(&mut world, vec![out_east], pos, 0.0);
        (world, roads, broken_down, pos)
    }

    /// The hardest that `id` braked in one step of `seconds`, while
    /// `broken_down` stands at `pos`, if given.
    fn braking_of(
        world: &mut World,
        id: Entity,
        seconds: f32,
        broken_down: Option<(Entity, f32)>,
    ) -> f32 {
        let mut hardest: f32 = 0.0;
        for _ in 0..(seconds / DT).round() as u32 {
            if let Some((broken_down, pos)) = broken_down {
                stand(world, broken_down, pos);
            }
            let before = world.entities.get::<&Motion>(id).map(|motion| motion.speed);
            run_for(world, DT);
            if let (Ok(before), Ok(motion)) = (before, world.entities.get::<&Motion>(id)) {
                hardest = hardest.max((before - motion.speed) / DT);
            }
        }
        hardest
    }

    #[test]
    fn a_driver_crossing_the_tail_of_one_who_slows_behind_a_creeping_queue_does_not_stop_dead() {
        let roads = crossroads([14.0; 4]);
        let out_east = roads.out[EAST];
        let mut world = World::new(roads.graph.clone());
        // The queue on the way out to the east creeps along.
        let creep = 0.2;
        let mut queue = world.graph.edge(out_east).lane_start() + VEHICLE_LENGTH + 8.0;
        let last = put(&mut world, vec![out_east], queue, creep);
        // One drives in behind it from the west and has to slow down with
        // their tail still in the junction, as another comes from the north.
        let west = world.graph.edge(roads.into[WEST]).lane_end();
        put(&mut world, roads.route(WEST, EAST), west - 2.0, 4.0);
        let north = world.graph.edge(roads.into[NORTH]).lane_end();
        put(&mut world, roads.route(NORTH, SOUTH), north - 40.0, 7.0);
        let mut hardest: f32 = 0.0;
        for _ in 0..150 {
            queue += creep * DT;
            set_motion(&mut world, last, queue, creep);
            world.step();
            hardest = hardest.max(world.hardest_braking());
        }
        assert!(hardest < HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
    }

    #[test]
    fn a_driver_who_holds_back_but_cannot_quite_stop_is_stopped_at_the_line() {
        let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([14.0; 4]);
        let west = roads.into[WEST];
        let line = world.graph.edge(west).lane_end();
        // Holding back, but a touch too fast to stop short of the line.
        let car = put(&mut world, roads.route(WEST, EAST), line - 10.0, 11.0);
        // Ten seconds: long enough to come to a stop and stand there.
        for _ in 0..100 {
            stand(&mut world, broken_down, pos);
            run_for(&mut world, DT);
            let route = world.entities.get::<&Route>(car).unwrap();
            let motion = world.entities.get::<&Motion>(car).unwrap();
            assert_eq!(route.edge(), west, "went into the junction");
            assert!(motion.pos <= line);
        }
    }

    #[test]
    fn a_driver_creeping_up_to_a_full_way_out_stops_at_the_line() {
        let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([14.0; 4]);
        let west = roads.into[WEST];
        let line = world.graph.edge(west).lane_end();
        // Creeping on from the line, as when room ahead has just gone. Too
        // close to stop braking hard, but they get to the line in this step.
        let car = put(&mut world, roads.route(WEST, EAST), line - 0.05, 1.1);
        for _ in 0..50 {
            stand(&mut world, broken_down, pos);
            run_for(&mut world, DT);
            let motion = world.entities.get::<&Motion>(car).unwrap();
            assert!(motion.pos <= line, "went into the junction");
        }
        assert_eq!(world.entries_without_room(), 0);
    }

    #[test]
    fn a_driver_waiting_at_the_line_does_not_set_off_into_room_left_by_one_about_to_stop() {
        let roads = crossroads([14.0; 4]);
        let out_east = roads.out[EAST];
        let lane_start = roads.graph.edge(out_east).lane_start();
        let mut world = World::new(roads.graph.clone());
        // The way out has a car broken down far enough along to leave room
        // behind the last of the queue once it closes up. The last of the
        // queue still rolls, but slows to a stop short of closing up: it
        // drops below a crawl just as the driver gets to the line.
        let far = lane_start + 25.0;
        let broken_down = put(&mut world, vec![out_east], far, 0.0);
        let mut tail = lane_start + 9.0;
        let mut slowing = 0.6;
        let last = put(&mut world, vec![out_east], tail, slowing);
        let west = roads.into[WEST];
        let line = world.graph.edge(west).lane_end();
        let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
        let mut hardest: f32 = 0.0;
        for _ in 0..50 {
            stand(&mut world, broken_down, far);
            tail += slowing * DT;
            slowing = (slowing - 0.012).max(0.0);
            set_motion(&mut world, last, tail, slowing);
            hardest = hardest.max(braking_of(&mut world, car, DT, None));
        }
        assert!(hardest <= HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
        assert_eq!(world.entries_without_room(), 0);
    }

    /// A crossroads where one has just turned onto the way out to the east,
    /// and a driver from the west at `to_line` from the line at `speed` is
    /// bound for it too. Also gives the trip from a door `along` the way
    /// out.
    fn crossroads_with_one_just_turned_east(
        to_line: f32,
        speed: f32,
    ) -> (World, Entity, impl Fn(f32) -> Way) {
        let roads = crossroads([14.0; 4]);
        let out_east = roads.out[EAST];
        let lane_start = roads.graph.edge(out_east).lane_start();
        let mut world = World::new(roads.graph.clone());
        put(&mut world, vec![out_east], lane_start + 6.0, 1.7);
        let line = world.graph.edge(roads.into[WEST]).lane_end();
        let car = put(&mut world, roads.route(WEST, EAST), line - to_line, speed);
        let door = move |along: f32| Way {
            edges: vec![out_east],
            start: lane_start + along,
            stop: lane_start + 100.0,
        };
        (world, car, door)
    }

    #[test]
    fn a_driver_does_not_pull_out_into_the_room_of_one_too_close_to_stop_for_the_junction() {
        // The driver from the west is right at the line, too close to stop.
        // The door is a little way along, with room enough to pull out in
        // front of the one who has just turned in.
        let (mut world, car, door) = crossroads_with_one_just_turned_east(0.3, 2.6);
        assert_eq!(world.spawn_way(door(17.0), 0.0), Err(SpawnError::Blocked));
        let braked = braking_of(&mut world, car, 1.0, None);
        assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
        assert_eq!(world.entries_without_room(), 0);
    }

    #[test]
    fn a_driver_pulls_out_where_they_leave_room_for_one_too_close_to_stop_for_the_junction() {
        let (mut world, _, door) = crossroads_with_one_just_turned_east(0.3, 2.6);
        // Far enough along to leave room behind for the one too close to
        // stop.
        assert!(world.spawn_way(door(60.0), 0.0).is_ok());
    }

    #[test]
    fn a_driver_pulls_out_into_the_room_of_one_who_can_still_stop_for_the_junction() {
        // Far enough back to stop comfortably.
        let (mut world, _, door) = crossroads_with_one_just_turned_east(30.0, 5.0);
        assert!(world.spawn_way(door(17.0), 0.0).is_ok());
    }

    /// A crossroads whose way out to the east has a car broken down 25 m
    /// along and the last of a queue 9 m along, which rolls at 1 m/s but
    /// is kept where it is, as one about to stop. If it closed up there
    /// would be room behind it; as it stands there is none. Also gives the
    /// line on the way in from the west, and what keeps the two in place,
    /// to call before each step.
    fn crossroads_with_a_slow_queue_to_the_east() -> (World, Crossroads, f32, impl Fn(&mut World)) {
        let roads = crossroads([14.0; 4]);
        let out_east = roads.out[EAST];
        let lane_start = roads.graph.edge(out_east).lane_start();
        let mut world = World::new(roads.graph.clone());
        let (far, tail) = (lane_start + 25.0, lane_start + 9.0);
        let broken_down = put(&mut world, vec![out_east], far, 0.0);
        let last = put(&mut world, vec![out_east], tail, 1.0);
        let keep = move |world: &mut World| {
            stand(world, broken_down, far);
            set_motion(world, last, tail, 1.0);
        };
        let line = world.graph.edge(roads.into[WEST]).lane_end();
        (world, roads, line, keep)
    }

    #[test]
    fn a_driver_too_close_to_stop_goes_on_into_room_behind_one_rolling_slowly() {
        let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
        // Too close to stop comfortably, though they could stop braking hard.
        let car = put(&mut world, roads.route(WEST, EAST), line - 3.0, 5.0);
        let mut hardest: f32 = 0.0;
        for _ in 0..15 {
            keep(&mut world);
            hardest = hardest.max(braking_of(&mut world, car, DT, None));
        }
        let pos = world.entities.get::<&Motion>(car).unwrap().pos;
        assert!(pos > line, "stopped {} m short of the line", line - pos);
        assert!(hardest < FIRM_BRAKING, "braked at {hardest} m/s²");
    }

    #[test]
    fn a_driver_does_not_give_way_to_one_waiting_for_room_behind_one_rolling_slowly() {
        let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
        let waiting = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
        for _ in 0..20 {
            keep(&mut world);
            run_for(&mut world, DT);
        }
        assert!(
            world
                .entities
                .get::<&GiveWay>(waiting)
                .unwrap()
                .hold
                .holds_back()
        );
        // One from the left, who would give way to them if they were going.
        let down = put(&mut world, roads.route(NORTH, SOUTH), line - 30.0, 8.0);
        let mut hardest: f32 = 0.0;
        for _ in 0..50 {
            keep(&mut world);
            hardest = hardest.max(braking_of(&mut world, down, DT, None));
        }
        assert!(hardest < 1.0, "braked at {hardest} m/s²");
    }

    #[test]
    fn a_driver_waiting_for_room_behind_one_rolling_slowly_runs_out_of_patience() {
        let (mut world, roads, line, keep) = crossroads_with_a_slow_queue_to_the_east();
        let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
        for _ in 0..((NO_ROOM_PATIENCE + 5.0) / DT) as u32 {
            keep(&mut world);
            run_for(&mut world, DT);
        }
        let route = world.entities.get::<&Route>(car).unwrap();
        assert_ne!(
            route.next(),
            Some(roads.out[EAST]),
            "still waits to go east"
        );
    }

    #[test]
    fn a_driver_finds_no_room_for_a_detour_behind_one_rolling_slowly() {
        let (mut world, roads, line, _) = crossroads_with_a_slow_queue_to_the_east();
        // The way out to the east is the short way, but there is a long way
        // round by another way out and back.
        let car = put(&mut world, roads.route(WEST, EAST), line - STOP_MARGIN, 0.0);
        world.detour(car);
        let route = world.entities.get::<&Route>(car).unwrap();
        assert_ne!(route.next(), Some(roads.out[EAST]));
    }

    #[test]
    fn a_driver_who_holds_back_brakes_no_harder_than_hard_braking_for_one_turning_in_ahead() {
        let roads = crossroads([14.0; 4]);
        let (into, out) = (roads.into[WEST], roads.out[SOUTH]);
        let line = roads.graph.edge(into).lane_end();
        let turn = roads.graph.turn(into, out).unwrap().length;
        let lane_start = roads.graph.edge(out).lane_start();
        let mut world = World::new(roads.graph.clone());
        // Rolling up to the line to turn right, as another driver comes out
        // of the junction onto the same way out, a metre and a bit ahead
        // through the turn. A car broken down just beyond leaves no room
        // behind them.
        let (to_line, gap) = (1.46, 1.26);
        let ahead = lane_start + VEHICLE_LENGTH + gap - to_line - turn;
        assert!(ahead >= 0.0);
        let broken_down = put(&mut world, vec![out], 50.0, 0.0);
        put(&mut world, vec![out], ahead, 2.4);
        let car = put(&mut world, roads.route(WEST, SOUTH), line - to_line, 0.85);
        let braked = braking_of(
            &mut world,
            car,
            DT,
            Some((broken_down, ahead + VEHICLE_LENGTH + 3.0)),
        );
        assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
    }

    #[test]
    fn a_slow_driver_just_short_of_a_turn_slows_to_its_speed_in_time() {
        let mut pace = Pace {
            desired: 14.0,
            most_accel: f32::INFINITY,
        };
        // About a step from the turn: brake enough to be at its speed there.
        pace.slow_for(1.25, 0.15, 1.45);
        // 1.8 m/s² does it; a 0.5 m floor asked for only 0.54.
        assert!(pace.most_accel <= -1.79);
    }

    #[test]
    fn a_fast_driver_just_short_of_a_bend_brakes_no_harder_than_half_a_metre_asks() {
        let mut pace = Pace {
            desired: 14.0,
            most_accel: f32::INFINITY,
        };
        pace.slow_for(9.9, 0.2, 10.0);
        assert!((pace.most_accel + (100.0 - 9.9 * 9.9) / (2.0 * 0.5)).abs() < 0.01);
    }

    #[test]
    fn a_driver_who_has_waited_long_squeezes_in_between_two_standing_cars() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (300.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        // A standing queue with the usual gap free in front of the door's
        // spot and a metre and a half behind it, as when the one behind has
        // stopped to let a driver out.
        let door = 150.0;
        put(&mut world, route.clone(), door + VEHICLE_LENGTH + 2.0, 0.0);
        put(&mut world, route.clone(), door - VEHICLE_LENGTH - 1.5, 0.0);
        let way = Way {
            edges: route,
            start: door,
            stop: 290.0,
        };
        assert_eq!(world.spawn_way(way.clone(), 0.0), Err(SpawnError::Blocked));
        assert!(world.spawn_way(way, PATIENCE).is_ok());
    }

    #[test]
    fn a_driver_too_close_to_stop_goes_on_into_a_full_way_out_and_others_still_give_way() {
        let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
        let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
        // Too close to stop, though the way out has no room.
        let late = put(&mut world, roads.route(WEST, EAST), lane_end - 3.0, 7.0);
        // One from the left who has to give way to them.
        let down = put(&mut world, roads.route(NORTH, SOUTH), lane_end - 6.0, 8.0);
        let braked = braking_of(&mut world, down, 20.0, Some((broken_down, pos)));
        assert!(world.entities.contains(late));
        assert!(braked <= HARD_BRAKING + 0.01, "braked at {braked} m/s²");
    }

    #[test]
    fn a_driver_waiting_for_room_lets_one_who_has_come_on_go_first() {
        // Equal roads with no signs: the driver going east has the right of
        // way over one coming down from the north, on their left
        // (art. 12.3.1). A priority road would count as a sign, and a sign
        // still tells the one who came on to give way.
        let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
        let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
        let waiting = put(&mut world, roads.route(WEST, EAST), lane_end - 0.5, 0.0);
        braking_of(&mut world, waiting, 3.0, Some((broken_down, pos)));
        assert!(
            world
                .entities
                .get::<&GiveWay>(waiting)
                .unwrap()
                .hold
                .holds_back()
        );
        // One on the side street comes on while the main road driver waits
        // for room, and room opens as they come close.
        let side = put(&mut world, roads.route(NORTH, SOUTH), lane_end - 40.0, 8.0);
        while world.entities.get::<&Motion>(side).unwrap().pos < lane_end - 10.0 {
            braking_of(&mut world, side, DT, Some((broken_down, pos)));
        }
        stand(&mut world, broken_down, 100.0);
        let braked = braking_of(&mut world, side, 10.0, None);
        assert!(braked < 1.0, "braked at {braked} m/s²");
    }

    #[test]
    fn one_who_has_come_on_still_gives_way_to_a_priority_road() {
        // As above, but the road from west to east is a priority road, so
        // the driver from the south has to give way though they come from
        // the right (art. 12.3.1(a)). Like a sign, the mark tells the one
        // who came on to give way to the one waiting for room.
        let (mut world, roads, broken_down, pos) = crossroads_blocked_to_the_east([10.0; 4]);
        for arm in [WEST, EAST] {
            let road = world.graph.edge(roads.into[arm]).segment;
            world.controls.set_priority(road, Some(true));
        }
        let lane_end = world.graph.edge(roads.into[WEST]).lane_end();
        let waiting = put(&mut world, roads.route(WEST, EAST), lane_end - 0.5, 0.0);
        braking_of(&mut world, waiting, 3.0, Some((broken_down, pos)));
        let side = put(&mut world, roads.route(SOUTH, NORTH), lane_end - 40.0, 8.0);
        while world.entities.get::<&Motion>(side).unwrap().pos < lane_end - 10.0 {
            braking_of(&mut world, side, DT, Some((broken_down, pos)));
        }
        stand(&mut world, broken_down, 100.0);
        let braked = braking_of(&mut world, side, 10.0, None);
        assert!(braked > 1.0, "braked at {braked} m/s²");
    }

    #[test]
    fn a_junction_whose_way_out_is_full_stays_clear_and_the_crossing_traffic_keeps_moving() {
        let roads = crossroads([10.0; 4]);
        let (across, down) = (roads.route(WEST, EAST), roads.route(NORTH, SOUTH));
        let out_east = roads.out[EAST];
        let mut world = World::new(roads.graph);
        // A car broken down part way along the way out to the east: the
        // drivers going east queue back from it to the junction.
        let broken_down = put(&mut world, vec![out_east], 150.0, 0.0);
        let (mut down_arrived, mut down_spawned) = (0, 0);
        let mut stood_inside = 0;
        while world.time() < 360.0 {
            if world.time() < 300.0 && world.tick.is_multiple_of(20) {
                world.spawn(across.clone()).ok();
                if world.time() > 100.0 {
                    down_spawned += world.spawn(down.clone()).is_ok() as usize;
                }
            }
            stand(&mut world, broken_down, 150.0);
            let (travel_times, _) = run_for(&mut world, DT);
            down_arrived += travel_times.len();
            let traffic = world.traffic();
            let middle = world.graph.edge(out_east).from;
            stood_inside += traffic
                .crossing(middle)
                .filter(|crossing| crossing.speed < CRAWL)
                .count();
        }
        // The queue to the east reaches back to the junction, and nobody
        // stops in the middle of it.
        assert!(world.queues[out_east.0 as usize].len() >= 10);
        assert!(!world.queues[across[0].0 as usize].is_empty());
        assert_eq!(stood_inside, 0, "steps someone stood in the junction");
        // The drivers going south never stop crossing.
        assert!(down_spawned >= 40, "{down_spawned}");
        assert_eq!(down_arrived, down_spawned);
    }

    #[test]
    fn queues_round_a_block_that_each_wait_for_the_next_do_not_stand_still_for_ever() {
        // A block of one-way streets with a road in and out at each corner.
        let mut graph = Graph::new();
        let corners = [(0.0, 0.0), (100.0, 0.0), (100.0, 100.0), (0.0, 100.0)];
        let outside = [
            (-60.0, -60.0),
            (160.0, -60.0),
            (160.0, 160.0),
            (-60.0, 160.0),
        ];
        let corners: Vec<NodeId> = corners.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
        let sides: Vec<EdgeId> = (0..4)
            .map(|k| graph.add_edge(corners[k], corners[(k + 1) % 4], 10.0))
            .collect();
        let ways_out: Vec<EdgeId> = (0..4)
            .map(|k| {
                let (x, y) = outside[k];
                let end = graph.add_node(x, y);
                graph.add_road(end, corners[k], 10.0).1
            })
            .collect();
        let mut world = World::new(graph);
        // Every side full of drivers who go on round the block, so that the
        // first on each side waits for room on the next.
        for k in 0..4 {
            let route: Vec<EdgeId> = (0..3)
                .map(|side| sides[(k + side) % 4])
                .chain([ways_out[(k + 3) % 4]])
                .collect();
            let lane = world.graph.edge(sides[k]);
            let (start, end) = (lane.lane_start(), lane.lane_end());
            let mut pos = end - STOP_MARGIN;
            // Put straight on the lane: there is no gap to pull out into.
            while pos - VEHICLE_LENGTH > start {
                let mut route = Route {
                    edges: route.clone(),
                    leg: 0,
                    stop: None,
                };
                settle_next(&world.graph, &mut route);
                let motion = Motion {
                    pos,
                    speed: 0.0,
                    shift: 0.0,
                    class: VehicleClass::Car,
                };
                let trip = Trip {
                    spawn_tick: 0,
                    entered_tick: 0,
                    share: 1.0,
                    legs: Vec::new(),
                };
                let id = (world.entities).spawn((route, motion, GiveWay::default(), trip));
                world.queues[sides[k].0 as usize].push_back(id);
                world.vehicle_count += 1;
                pos -= VEHICLE_LENGTH + world.params.min_gap;
            }
        }
        let cars = world.vehicle_count();
        assert!(cars > 40, "{cars}");
        // After a while someone goes another way that has room, and then
        // the rest can move.
        let (arrived, _) = run_for(&mut world, 900.0);
        assert_eq!(arrived.len(), cars);
    }

    #[test]
    fn a_driver_at_a_door_in_a_queue_that_crawls_is_let_out() {
        let mut graph = Graph::new();
        let (_, route) = street(&mut graph, &[(0.0, 0.0), (600.0, 0.0)], 10.0);
        let mut world = World::new(graph);
        // A queue that crawls at 1 m/s past a door, behind a slow car.
        let slow = put(&mut world, route.clone(), 200.0, 1.0);
        let way = Way {
            edges: route.clone(),
            start: 150.0,
            stop: 590.0,
        };
        let mut first_try: Option<f32> = None;
        let mut out = None;
        while out.is_none() && world.time() < 200.0 {
            world.spawn(route.clone()).ok();
            hold(&mut world, slow, 1.0);
            // The queue has passed the door: a driver there looks for a gap
            // every 2 s.
            let queued = world.queues[route[0].0 as usize].len();
            if queued > 20 && world.tick.is_multiple_of(20) {
                let since = *first_try.get_or_insert(world.time());
                if world.spawn_way(way.clone(), world.time() - since).is_ok() {
                    out = Some(world.time() - since);
                }
            }
            run_for(&mut world, DT);
        }
        let waited = out.expect("the driver at the door never got out");
        // After a while they ask to be let out, and the next driver to come
        // up behind does so while the queue ahead still moves.
        assert!(
            waited < LET_OUT_AFTER + 2.0 * ASKING_FOR,
            "waited {waited} s"
        );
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
        let id = world.spawn_way(way, 0.0).unwrap();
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
                put(&mut world, route, pos, speed);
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
        // A side road gives way to a busy main road: the faster road that
        // crosses it, a priority road.
        let roads = crossroads([13.9, 8.3, 13.9, 8.3]);
        let main = roads.route(WEST, EAST);
        let side = roads.route(SOUTH, NORTH);
        let mut world = World::new(roads.graph);
        world.sign_every_junction();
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
    fn a_lane_counts_the_cars_that_drive_it_and_forgets_them_when_they_stop() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 13.9);
        let mut world = World::new(graph);
        assert_eq!(world.flow(route[0]), 0.0);

        // One car every 6 s is 10 a minute.
        while world.time() < 400.0 {
            if world.tick().is_multiple_of(60) {
                world.spawn(route.clone()).unwrap();
            }
            world.step();
        }
        let flow = world.flow(route[0]);
        assert!((9.0..11.0).contains(&flow), "{flow} cars a minute");
        // Cars leave the road at the end of the last lane, not drive out of it.
        assert_eq!(world.flow(route[1]), 0.0);

        while world.time() < 700.0 {
            world.step();
        }
        assert!(
            world.flow(route[0]) < flow / 8.0,
            "{}",
            world.flow(route[0])
        );
    }

    #[test]
    fn a_lane_brought_back_by_an_undo_has_no_traffic_of_its_own() {
        let mut graph = Graph::new();
        let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)];
        let (_, route) = street(&mut graph, &points, 13.9);
        let mut world = World::new(graph);
        while world.time() < 120.0 {
            if world.tick().is_multiple_of(60) {
                world.spawn(route.clone()).unwrap();
            }
            world.step();
        }
        assert!(world.flow(route[0]) > 5.0);

        let segment = world.graph().edge(route[0]).segment;
        world.edit(|graph| (crate::editor::demolish(graph, segment), ()));
        assert!(world.undo());
        assert!(world.graph().edge_is_live(route[0]));
        assert_eq!(world.flow(route[0]), 0.0);
        assert_eq!(world.delay(route[0]), 0.0);
    }

    /// Two crossroads apart: at the first a busy main road crosses a side
    /// road that has to wait for gaps, at the second a few cars go by. The
    /// middle of each, and the routes across them from west to east and from
    /// south to north.
    fn busy_and_quiet_crossroads() -> (World, [NodeId; 2], [[Vec<EdgeId>; 2]; 2]) {
        let mut graph = Graph::new();
        let mut cross = |x: f32| {
            let middle = graph.add_node(x, 0.0);
            let ends = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)];
            let speeds = [13.9, 8.3, 13.9, 8.3];
            let arms: Vec<(EdgeId, EdgeId)> = ends
                .iter()
                .zip(speeds)
                .map(|(&(dx, dy), speed)| {
                    let end = graph.add_node(x + dx, dy);
                    graph.add_road(end, middle, speed)
                })
                .collect();
            let route = |from: usize, to: usize| vec![arms[from].0, arms[to].1];
            (middle, [route(WEST, EAST), route(SOUTH, NORTH)])
        };
        let (busy, busy_routes) = cross(0.0);
        let (quiet, quiet_routes) = cross(1000.0);
        (
            World::new(graph),
            [busy, quiet],
            [busy_routes, quiet_routes],
        )
    }

    #[test]
    fn a_junction_with_a_queue_is_the_worst_and_the_list_follows_a_road_edit() {
        let (mut world, [busy, quiet], [busy_routes, quiet_routes]) = busy_and_quiet_crossroads();
        while world.time() < 240.0 {
            let _ = world.spawn(busy_routes[0].clone());
            if world.tick().is_multiple_of(80) {
                let _ = world.spawn(busy_routes[1].clone());
            }
            if world.tick().is_multiple_of(200) {
                let _ = world.spawn(quiet_routes[0].clone());
                let _ = world.spawn(quiet_routes[1].clone());
            }
            world.step();
        }
        let (queue, calm) = (world.time_lost(busy), world.time_lost(quiet));
        assert!(
            queue > 5.0 * calm,
            "{queue} s lost a minute, {calm} at the quiet one"
        );
        let worst = world.worst_junctions(5);
        assert_eq!(
            worst.first().map(|&(node, _)| node),
            Some(busy),
            "{worst:?}"
        );

        // Take the main road's west arm away at the busy crossroads: it is
        // still a junction, but with no stream to wait for the side road
        // loses little, and the list follows.
        let graph = world.graph();
        let west = graph.edge(busy_routes[0][0]).segment;
        world.edit(|graph| (crate::editor::demolish(graph, west), ()));
        assert!(can_have_lights(world.graph(), busy));
        while world.time() < 540.0 {
            if world.tick().is_multiple_of(80) {
                let _ = world.spawn(busy_routes[1].clone());
            }
            world.step();
        }
        let after = world.time_lost(busy);
        assert!(
            after < queue / 3.0,
            "{after} s lost a minute, {queue} before"
        );
        let worst = world.worst_junctions(5);
        assert!(worst.iter().all(|&(node, _)| node != busy), "{worst:?}");
    }

    #[test]
    fn one_car_waiting_for_a_gap_at_a_quiet_junction_is_not_worth_showing() {
        let roads = crossroads([13.9, 8.3, 13.9, 8.3]);
        let (main, side) = (roads.route(WEST, EAST), roads.route(SOUTH, NORTH));
        let mut world = World::new(roads.graph);
        // A car on the main road every 10 s, and one on the side road that
        // waits a few seconds for a gap.
        while world.time() < 120.0 {
            if world.tick().is_multiple_of(100) {
                let _ = world.spawn(main.clone());
            }
            if world.tick() == 300 {
                world.spawn(side.clone()).unwrap();
            }
            world.step();
            let worst = world.worst_junctions(5);
            assert!(worst.is_empty(), "at {} s: {worst:?}", world.time());
        }
    }

    /// A crossroads with lights, and a car coming from the west at 10 m/s,
    /// 12 m before the line, as the lights show it `signal` for at least
    /// 2.5 s. Stopping there takes more than comfortable braking but less
    /// than hard braking.
    fn car_coming_up_to(signal: Signal) -> (World, Entity, EdgeId) {
        let roads = crossroads([13.9; 4]);
        let entry = roads.into[WEST];
        let middle = roads.graph.edge(entry).to;
        let route = roads.route(WEST, EAST);
        let movement = Movement {
            entry,
            exit: route[1],
        };
        let line = roads.graph.edge(entry).lane_end();
        let mut world = World::new(roads.graph);
        // Start the lights so that they show the car `signal` for a while.
        let since = (0..400)
            .map(|tenth| -(tenth as f32) / 10.0)
            .find(|&since| {
                world.controls_mut().set_lights(middle, false, 0.0);
                world.controls_mut().set_lights(middle, true, since);
                [0.0, 2.5].iter().all(|&time| {
                    let now = world.controls().lights_now(&world.graph, middle, time);
                    now.is_some_and(|now| now.signal(movement) == signal)
                })
            })
            .unwrap();
        world.controls_mut().set_lights(middle, false, 0.0);
        world.controls_mut().set_lights(middle, true, since);
        let car = put(&mut world, route, line - 12.0, 10.0);
        (world, car, entry)
    }

    #[test]
    fn a_driver_who_can_stop_for_red_with_hard_braking_does_so() {
        // Art. 61.1: on red a driver does not cross the stop line.
        let (mut world, car, entry) = car_coming_up_to(Signal::Red);
        let hardest = braking_of(&mut world, car, 4.0, None);
        assert_eq!(edge_of(&world, car), Some(entry), "ran the red");
        assert!(hardest > STOP_FOR_LIGHTS, "braked at {hardest} m/s²");
        assert!(hardest <= HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
    }

    #[test]
    fn a_driver_who_cannot_stop_for_amber_comfortably_goes_on() {
        // Art. 61.1.2°: on amber a driver who cannot stop safely may go on.
        let (mut world, car, entry) = car_coming_up_to(Signal::Amber);
        run_for(&mut world, 4.0);
        assert_ne!(edge_of(&world, car), Some(entry), "stopped for amber");
    }

    #[test]
    fn a_left_turner_at_lights_gets_through_a_steady_stream_of_oncoming_traffic() {
        // Art. 14.1: one who waits in the junction to turn left clears it
        // when the light turns.
        let roads = crossroads([13.9; 4]);
        let entry = roads.into[WEST];
        let middle = roads.graph.edge(entry).to;
        let oncoming = roads.route(EAST, WEST);
        let mut world = World::new(roads.graph.clone());
        world.controls_mut().set_lights(middle, true, 0.0);
        let left = world.spawn(roads.route(WEST, NORTH)).unwrap();
        while world.time() < 180.0 && edge_of(&world, left) == Some(entry) {
            let _ = world.spawn(oncoming.clone());
            world.step();
        }
        assert_ne!(edge_of(&world, left), Some(entry), "still waiting");
    }

    #[test]
    fn a_u_turner_at_lights_gets_through() {
        // Art. 12.4: a U-turner gives way to everyone. On a shared green
        // they wait inside the junction for a gap and clear it when the
        // light turns, as a left turner does. On a road with one lane each
        // way there is no room for that: they wait at the line and go on
        // amber, while those they waited for stop.
        let tee = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
        let cross = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
        for arms in [&tee[..], &cross[..]] {
            for lanes in [Lanes::two_way(1), Lanes::two_way(2)] {
                let mut graph = Graph::new();
                let middle = graph.add_node(0.0, 0.0);
                for &(x, y) in arms {
                    let end = graph.add_node(200.0 * x, 200.0 * y);
                    straight(&mut graph, end, middle, lanes);
                }
                let ways = crate::controls::movements_at(&graph, middle);
                let road = |m: Movement| graph.edge(m.entry).segment;
                let back = |m: Movement| junction::turns_back(&graph, m);
                for &u_turn in ways.iter().filter(|&&m| back(m)) {
                    let mut world = World::new(graph.clone());
                    world.controls_mut().set_lights(middle, true, 0.0);
                    let driver = world.spawn(vec![u_turn.entry, u_turn.exit]).unwrap();
                    // Steady traffic every other way from the other roads.
                    let others = (ways.iter()).filter(|&&m| road(m) != road(u_turn) && !back(m));
                    while world.time() < 150.0 && edge_of(&world, driver) == Some(u_turn.entry) {
                        if world.tick().is_multiple_of(20) {
                            for way in others.clone() {
                                let _ = world.spawn(vec![way.entry, way.exit]);
                            }
                        }
                        world.step();
                        assert_no_conflict_in_junctions(&world);
                    }
                    let gone = edge_of(&world, driver) != Some(u_turn.entry);
                    assert!(
                        gone,
                        "{} roads, {lanes:?}, {u_turn:?}: still waiting",
                        arms.len()
                    );
                }
            }
        }
    }

    #[test]
    fn the_time_lost_at_lights_does_not_swing_with_each_change() {
        let roads = crossroads([13.9; 4]);
        let middle = roads.graph.edge(roads.into[0]).to;
        let routes = [roads.route(WEST, EAST), roads.route(SOUTH, NORTH)];
        let mut world = World::new(roads.graph);
        world.controls_mut().set_lights(middle, true, 0.0);
        let (mut least, mut most) = (f32::INFINITY, 0.0f32);
        // One car each way every 20 s.
        while world.time() < 600.0 {
            if world.tick().is_multiple_of(200) {
                for route in &routes {
                    let _ = world.spawn(route.clone());
                }
            }
            world.step();
            if world.time() > 300.0 {
                let lost = world.time_lost(middle);
                (least, most) = (least.min(lost), most.max(lost));
            }
        }
        // The cars standing at red are not a jam: the figure moves a little
        // as each car leaves, not by a minute for each car at each red.
        assert!(most < 3.0 * least, "from {least} to {most} s lost a minute");
    }

    #[test]
    fn a_junction_that_nothing_gets_out_of_stays_the_worst() {
        let (mut world, [busy, _], [busy_routes, _]) = busy_and_quiet_crossroads();
        let side_in = busy_routes[1][0];
        world.controls_mut().set_lights(busy, true, 0.0);
        let traffic = |world: &mut World, until: f32| {
            while world.time() < until {
                if world.tick().is_multiple_of(40) {
                    let _ = world.spawn(busy_routes[0].clone());
                }
                if world.tick().is_multiple_of(80) {
                    let _ = world.spawn(busy_routes[1].clone());
                }
                world.step();
            }
        };
        traffic(&mut world, 240.0);
        assert!(world.flow(side_in) > 1.0, "{}", world.flow(side_in));

        // The side road gets no green any more: its queue never moves.
        world.edit_phases(busy, |phases| {
            for (on_green, _) in phases.iter_mut() {
                on_green.retain(|movement| movement.entry != side_in);
            }
        });
        traffic(&mut world, 1200.0);
        assert!(world.flow(side_in) < 0.1, "{}", world.flow(side_in));
        // The cars standing in the queue lose a minute every minute each.
        let standing = world.queues[side_in.0 as usize].len();
        let lost = world.time_lost(busy);
        assert!(
            standing > 10 && lost >= 60.0 * standing as f32,
            "{lost} s lost a minute with {standing} cars standing"
        );
        assert!(lost >= LOSS_WORTH_SHOWING);
        let worst = world.worst_junctions(5);
        assert_eq!(
            worst.first().map(|&(node, _)| node),
            Some(busy),
            "{worst:?}"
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

    /// At a crossroads of equal roads, a driver from the west turning left
    /// and one from the south going straight on both stand for a stream
    /// from the east: the one from the south has it on their right. The one
    /// from the west comes to a stand first, the one from the south
    /// `seconds_later`. Whether the one from the south, who has the right of
    /// way over the one from the west, goes first once the stream has gone.
    fn the_driver_from_the_right_goes_first(seconds_later: f32) -> bool {
        let roads = crossroads([10.0; 4]);
        let (left, right) = (roads.go(WEST, NORTH), roads.go(SOUTH, NORTH));
        assert!(junction::gives_way(&roads.graph, left, right));
        let stream = roads.route(EAST, WEST);
        let mut world = World::new(roads.graph.clone());
        let line = |entry: EdgeId| roads.graph.edge(entry).lane_end();
        let stream_for = |world: &mut World, seconds: f32| {
            for _ in 0..(seconds / 2.5).round() as u32 {
                let _ = world.spawn(stream.clone());
                run_for(world, 2.5);
            }
        };
        stream_for(&mut world, 25.0);
        let on_the_left = put(
            &mut world,
            roads.route(WEST, NORTH),
            line(left.entry) - 1.0,
            0.0,
        );
        // The one from the south comes from 30 m back at 8 m/s, and stands
        // about 5 s later.
        stream_for(&mut world, seconds_later - 5.0);
        let on_the_right = put(
            &mut world,
            roads.route(SOUTH, NORTH),
            line(right.entry) - 30.0,
            8.0,
        );
        stream_for(&mut world, 10.0);
        for id in [on_the_left, on_the_right] {
            let give_way = *world.entities.get::<&GiveWay>(id).unwrap();
            assert!(give_way.waiting_since.is_some(), "{id:?} is not waiting");
        }

        let in_the_junction = |world: &World, id: Entity, entry: EdgeId| {
            edge_of(world, id) != Some(entry)
                || world.entities.get::<&Motion>(id).unwrap().pos > line(entry)
        };
        for _ in 0..(60.0 / DT) as u32 {
            run_for(&mut world, DT);
            if in_the_junction(&world, on_the_right, right.entry) {
                return !in_the_junction(&world, on_the_left, left.entry);
            }
            if in_the_junction(&world, on_the_left, left.entry) {
                return false;
            }
        }
        panic!("nobody went");
    }

    #[test]
    fn a_driver_from_the_right_goes_first_though_one_on_the_left_stopped_earlier() {
        // Art. 12.3.1: a driver gives way to the one coming from their right,
        // and keeps giving way after they have stopped. Nobody goes first
        // for having stopped first.
        assert!(the_driver_from_the_right_goes_first(10.0));
    }

    #[test]
    fn a_driver_who_has_stood_far_longer_is_let_go_by_one_from_the_right() {
        // As a driver with the right of way (art. 12.3.1) may wave through
        // one who has waited long, so that a steady queue from the right
        // does not hold them for ever.
        assert!(!the_driver_from_the_right_goes_first(
            10.0 + LET_GO_AFTER + 10.0
        ));
    }

    #[test]
    fn letting_go_one_who_has_stood_far_longer_does_not_close_a_circle() {
        // At a crossroads of equal roads: one from the east turning left to
        // the south has stood longest, one from the north going on to the
        // south less long, and one from the west going on to the east less
        // long again. By art. 12.3.1 the one from the east gives way to the
        // one from the north, who gives way to the one from the west. The
        // one from the west would wave through the one from the east, who
        // has stood far longer than they have, but that one waits for them
        // through the one from the north: so they go by the rules. The
        // other two have not stood far longer than each other.
        let roads = crossroads([10.0; 4]);
        let mut world = World::new(roads.graph.clone());
        run_for(&mut world, 60.0);
        let drivers = [
            (roads.route(EAST, SOUTH), 1.5 * LET_GO_AFTER),
            (roads.route(NORTH, SOUTH), 0.75 * LET_GO_AFTER),
            (roads.route(WEST, EAST), 0.0),
        ]
        .map(|(route, stood)| {
            let entry = route[0];
            let line = roads.graph.edge(entry).lane_end() - STOP_MARGIN;
            let id = put(&mut world, route, line, 0.0);
            let since = world.tick - (stood / DT) as u64;
            *world.entities.query_one_mut::<&mut GiveWay>(id).unwrap() = GiveWay {
                hold: Hold::AtLine,
                waiting_since: Some(since),
                stuck_since: None,
                stopped: true,
            };
            (id, entry, line)
        });
        run_for(&mut world, 10.0);
        let gone = drivers.iter().filter(|&&(id, entry, line)| {
            edge_of(&world, id) != Some(entry)
                || world.entities.get::<&Motion>(id).unwrap().pos > line + 1.0
        });
        assert!(gone.count() > 0, "nobody went");
    }

    #[test]
    fn side_street_does_not_slow_the_main_road() {
        let main_road_times = |with_side_street: bool| {
            // The faster road crosses the street: a priority road.
            let roads = crossroads([14.0, 8.0, 14.0, 8.0]);
            let (main, side) = (roads.route(WEST, EAST), roads.route(SOUTH, NORTH));
            let mut world = World::new(roads.graph);
            world.sign_every_junction();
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

    pub(super) fn wide_crossroads() -> (Graph, Vec<Arm>) {
        testing::wide_crossroads(300.0)
    }

    /// Puts a vehicle on `route` at `pos` going at `speed`.
    pub(super) fn put(world: &mut World, route: Vec<EdgeId>, pos: f32, speed: f32) -> Entity {
        let id = world.spawn(route).unwrap();
        set_motion(world, id, pos, speed);
        id
    }

    /// The edge a vehicle is on, if it is still on the road.
    pub(super) fn edge_of(world: &World, id: Entity) -> Option<EdgeId> {
        world
            .entities
            .get::<&Route>(id)
            .ok()
            .map(|route| route.edge())
    }

    /// Moves a vehicle to `pos` and has it go at `speed`.
    pub(super) fn set_motion(world: &mut World, id: Entity, pos: f32, speed: f32) {
        *world.entities.query_one_mut::<&mut Motion>(id).unwrap() = Motion {
            pos,
            speed,
            shift: 0.0,
            class: VehicleClass::Car,
        };
    }

    /// Spawns vehicles on `routes` whenever there is room, for `seconds`,
    /// then lets them all arrive. Checks that nothing overlaps or crosses in
    /// a junction on the way. Returns how many drove and the hardest braking.
    pub(super) fn busy(world: &mut World, routes: &[Vec<EdgeId>], seconds: f32) -> (usize, f32) {
        let (mut spawned, mut arrived) = (0, 0);
        let mut hardest_braking: f32 = 0.0;
        while world.time() < seconds {
            for route in routes {
                spawned += world.spawn(route.clone()).is_ok() as usize;
            }
            let (travel_times, braking) = run_for(world, DT);
            arrived += travel_times.len();
            hardest_braking = hardest_braking.max(braking);
        }
        // Then until everyone has arrived, or it is clear some never will.
        while world.vehicle_count() > 0 && world.time() < seconds + 1200.0 {
            let (travel_times, braking) = run_for(world, 10.0);
            arrived += travel_times.len();
            hardest_braking = hardest_braking.max(braking);
        }
        let left = world.vehicle_count();
        assert_eq!(arrived, spawned, "{left} still on the road");
        (spawned, hardest_braking)
    }

    #[test]
    fn a_driver_moves_out_to_pass_a_slow_car_but_not_to_cut_in() {
        let (_, arms) = wide_crossroads();
        let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
        let behind_a_standing_car = |turning_right: bool| {
            let mut world = World::new(wide_crossroads().0);
            let exit = if turning_right { south.1[0] } else { east.1[0] };
            put(&mut world, vec![west.0[0], exit], 240.0, 0.0);
            put(&mut world, vec![west.0[0], exit], 200.0, 14.0);
            world
        };
        // Going straight on, either lane will do: it moves out.
        let world = behind_a_standing_car(false);
        assert_eq!(world.traffic().decide(west.0[0], 1).change, Some(west.0[1]));
        // Turning right, only the kerb lane will do, and the junction is
        // near: it stays.
        let world = behind_a_standing_car(true);
        assert_eq!(world.traffic().decide(west.0[0], 1).change, None);
        // With a fast car just behind in the other lane, moving out would
        // make that one brake hard: it stays.
        let mut world = behind_a_standing_car(false);
        put(&mut world, vec![west.0[1], east.1[1]], 190.0, 14.0);
        assert_eq!(world.traffic().decide(west.0[0], 1).change, None);
    }

    #[test]
    fn drivers_move_to_a_lane_for_their_turn_before_the_junction() {
        let (graph, arms) = wide_crossroads();
        let (south, west, north) = (&arms[1], &arms[2], &arms[3]);
        let mut world = World::new(graph);
        // Driving east: one in the inner lane turns right, one in the kerb
        // lane turns left.
        let right = world.spawn(vec![west.0[1], south.1[0]]).unwrap();
        let left = world.spawn(vec![west.0[0], north.1[0]]).unwrap();
        let mut came_from = HashMap::new();
        while world.vehicle_count() > 0 && world.time() < 120.0 {
            run_for(&mut world, DT);
            for (id, route) in world.entities.query::<(Entity, &Route)>().iter() {
                if let Some(from) = route.previous() {
                    came_from.entry(id).or_insert(from);
                }
            }
        }
        assert_eq!(world.vehicle_count(), 0);
        assert_eq!(came_from[&right], west.0[0]);
        assert_eq!(came_from[&left], west.0[1]);
    }

    #[test]
    fn busy_crossroads_of_wide_roads_never_overlap_or_cross_and_all_arrive() {
        let (graph, arms) = wide_crossroads();
        let (east, south, west, north) = (&arms[0], &arms[1], &arms[2], &arms[3]);
        let routes = [
            vec![west.0[0], east.1[0]],
            vec![west.0[1], north.1[0]],
            vec![north.0[0], west.1[0]],
            vec![north.0[1], south.1[0]],
            vec![east.0[0], south.1[0]],
            vec![south.0[1], east.1[0]],
        ];
        let mut world = World::new(graph);
        let (spawned, braking) = busy(&mut world, &routes, 120.0);
        assert!(spawned > 100, "only {spawned} drove");
        assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
    }

    #[test]
    fn a_wide_road_splits_and_drivers_take_the_lanes_for_their_branch() {
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-400.0, 0.0), (0.0, 0.0), (300.0, -45.0), (300.0, 45.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let three = straight(&mut graph, start, fork, Lanes::one_way(3)).0;
        let two = straight(&mut graph, fork, left, Lanes::one_way(2)).0;
        let one = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
        // From every lane to each branch: some have to move over.
        let routes: Vec<Vec<EdgeId>> = three
            .iter()
            .flat_map(|&lane| [vec![lane, two[0]], vec![lane, one[0]]])
            .collect();
        let mut world = World::new(graph);
        let (spawned, braking) = busy(&mut world, &routes, 120.0);
        assert!(spawned > 60, "only {spawned} drove");
        assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
    }

    #[test]
    fn a_slip_road_joins_and_the_extra_lane_drops_with_drivers_merging_in_time() {
        // Two lanes east, joined from the right by a slip road to make three,
        // then back down to two: the lane on the right ends.
        let mut graph = Graph::new();
        let [start, slip, join, drop, end] = [
            (-300.0, 0.0),
            (-300.0, 60.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (600.0, 0.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let main = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let ramp = straight(&mut graph, slip, join, Lanes::one_way(1)).0;
        let three = straight(&mut graph, join, drop, Lanes::one_way(3)).0;
        let two = straight(&mut graph, drop, end, Lanes::one_way(2)).0;
        assert!(
            graph.turns(three[0]).is_empty(),
            "the lane on the right ends"
        );
        let routes = [
            vec![main[0], three[0], two[0]],
            vec![main[1], three[0], two[0]],
            vec![ramp[0], three[0], two[0]],
        ];
        let mut world = World::new(graph);
        let (spawned, braking) = busy(&mut world, &routes, 120.0);
        assert!(spawned > 60, "only {spawned} drove");
        assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
    }

    /// A one-way road east with two lanes, 300 m, that runs on as one lane
    /// for 300 m: one of the two lanes ends. Returns the world, the lane
    /// that ends and the one that goes on, and the lane after.
    fn lane_drop() -> (World, [EdgeId; 2], EdgeId) {
        let mut graph = Graph::new();
        let [start, drop, end] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
        let mut two = straight(&mut graph, start, drop, Lanes::one_way(2)).0;
        let one = straight(&mut graph, drop, end, Lanes::one_way(1)).0;
        two.sort_by_key(|&lane| !graph.turns(lane).is_empty());
        assert!(graph.turns(two[0]).is_empty() && !graph.turns(two[1]).is_empty());
        (World::new(graph), [two[0], two[1]], one[0])
    }

    /// A drop as `lane_drop`, with drivers coming into both lanes as fast as
    /// there is room for them for four minutes, so that a queue builds up
    /// before the drop. Returns how far before the end of the lane that ends
    /// each driver in it moved over once the queue had built up, m, and the
    /// lane each came through by while it stood, in the order they came
    /// through. Checks that all get through in the end.
    fn through_a_jammed_lane_drop() -> (Vec<f32>, Vec<EdgeId>) {
        let (mut world, lanes, after) = lane_drop();
        let end = world.graph.edge(lanes[0]).lane_end();
        let (mut moved_over, mut order) = (Vec::new(), Vec::new());
        let mut was: HashMap<Entity, (EdgeId, EdgeId, f32)> = HashMap::new();
        while world.vehicle_count() > 0 || world.time() < 240.0 {
            if world.time() < 240.0 {
                for lane in lanes {
                    let _ = world.spawn(vec![lane, after]);
                }
            }
            run_for(&mut world, DT);
            let queued = (60.0..240.0).contains(&world.time());
            for (id, route, motion) in world.entities.query_mut::<(Entity, &Route, &Motion)>() {
                let edge = route.edge();
                let (came_by, before, pos) = *was.entry(id).or_insert((edge, edge, motion.pos));
                if queued && before == lanes[0] && edge == lanes[1] {
                    moved_over.push(end - pos);
                }
                if queued && before != after && edge == after {
                    order.push(came_by);
                }
                was.insert(id, (came_by, edge, motion.pos));
            }
            assert!(world.time() < 1800.0, "not all came through");
        }
        (moved_over, order)
    }

    #[test]
    fn in_a_jam_drivers_in_a_lane_that_ends_drive_to_its_end_before_moving_over() {
        // Art. 12bis: in heavily slowed traffic, drivers in a lane that ends
        // move over only just before the narrowing.
        let (moved_over, _) = through_a_jammed_lane_drop();
        assert!(!moved_over.is_empty());
        let earliest = moved_over.iter().copied().fold(0.0, f32::max);
        assert!(
            earliest <= 12.0,
            "one moved over {earliest} m before the end"
        );
    }

    #[test]
    fn at_a_lane_drop_in_a_jam_the_two_lanes_take_turns() {
        // Art. 12bis: drivers in the lane that goes on let those in the lane
        // that ends in one by one, in turn.
        let (_, order) = through_a_jammed_lane_drop();
        assert!(order.len() > 40, "only {} came through", order.len());
        let twice = (order.windows(2)).filter(|pair| pair[0] == pair[1]).count();
        assert!(twice <= 2, "{twice} times one lane went twice: {order:?}");
    }

    #[test]
    fn in_free_flow_drivers_still_move_over_early() {
        // Art. 12bis asks for the zipper only in heavily slowed traffic.
        // Otherwise moving over is a lane change like any other.
        let (mut world, lanes, after) = lane_drop();
        let end = world.graph.edge(lanes[0]).lane_end();
        for n in 0..4 {
            put(
                &mut world,
                vec![lanes[1], after],
                end - 100.0 - 50.0 * n as f32,
                14.0,
            );
        }
        let id = put(&mut world, vec![lanes[0], after], end - 230.0, 14.0);
        while edge_of(&world, id) == Some(lanes[0]) {
            run_for(&mut world, DT);
        }
        let pos = world.entities.get::<&Motion>(id).unwrap().pos;
        assert!(
            end - pos > 50.0,
            "moved over {} m before the end",
            end - pos
        );
    }

    /// A one-way road east with one lane, and a faster slip road that
    /// joins straight into that lane with no lane of its own beside it.
    /// Returns the route along the road and the route from the slip road
    /// onto it.
    fn slip_road_onto_a_lane() -> (World, [Vec<EdgeId>; 2]) {
        let speeds = [14.0, 20.0];
        let (graph, fork) = testing::slip_road_with_no_lane(Lanes::one_way(1), false, speeds);
        let [road, slip]: [EdgeId; 2] = graph.in_edges(fork).try_into().unwrap();
        let on = graph.out_edges(fork)[0];
        (World::new(graph), [vec![road, on], vec![slip, on]])
    }

    /// Drives until each of `ids` is past the junction at the end of its
    /// first lane. Returns the slowest each went on the way, and when it
    /// came out of the junction, s.
    fn through_the_fork(world: &mut World, ids: &[Entity]) -> Vec<(f32, f32)> {
        let mut seen = vec![(f32::INFINITY, f32::INFINITY); ids.len()];
        while world.time() < 60.0 && seen.iter().any(|&(_, out)| out.is_infinite()) {
            run_for(world, DT);
            let time = world.time();
            for (&id, (slowest, out)) in ids.iter().zip(&mut seen) {
                let (route, motion) = world
                    .entities
                    .query_one_mut::<(&Route, &Motion)>(id)
                    .unwrap();
                if route.leg == 0 {
                    *slowest = slowest.min(motion.speed);
                } else {
                    *out = out.min(time);
                }
            }
        }
        seen
    }

    #[test]
    fn a_driver_on_the_road_does_not_slow_for_an_empty_slip_road_that_joins_their_lane() {
        let (mut world, [road, _]) = slip_road_onto_a_lane();
        let line = world.graph.edge(road[0]).lane_end();
        let id = put(&mut world, road, line - 80.0, 14.0);
        let (slowest, out) = through_the_fork(&mut world, &[id])[0];
        assert!(out.is_finite(), "never came through");
        assert!(slowest > 13.5, "slowed to {slowest} m/s");
    }

    #[test]
    fn a_driver_on_a_slip_road_waits_for_one_on_the_road_they_would_meet_at_the_fork() {
        let (mut world, [road, slip]) = slip_road_onto_a_lane();
        // Both 60 m from the fork at the speed of the road: they would
        // reach it together.
        let line = |world: &World, route: &[EdgeId]| world.graph.edge(route[0]).lane_end();
        let (on_road, on_slip) = (line(&world, &road) - 60.0, line(&world, &slip) - 60.0);
        let ids = [
            put(&mut world, road, on_road, 14.0),
            put(&mut world, slip, on_slip, 14.0),
        ];
        let seen = through_the_fork(&mut world, &ids);
        let ((road_slowest, road_out), (slip_slowest, slip_out)) = (seen[0], seen[1]);
        assert!(slip_out.is_finite(), "the slip road never joined");
        // The one on the road goes first, and is not held up.
        assert!(road_out < slip_out, "{road_out} s, {slip_out} s");
        assert!(road_slowest > 13.5, "slowed to {road_slowest} m/s");
        assert!(slip_slowest < 12.0, "only slowed to {slip_slowest} m/s");
    }

    /// The wide crossroads, with the lanes driving east from the west arm
    /// painted so that the kerb lane only turns right and the inner lane
    /// only goes on.
    fn painted_crossroads() -> (Graph, Vec<Arm>) {
        let (mut graph, arms) = wide_crossroads();
        let west = &arms[2];
        graph.set_arrows(west.0[0], Some(Arrows::RIGHT));
        graph.set_arrows(west.0[1], Some(Arrows::AHEAD));
        (graph, arms)
    }

    /// Runs until no one is left, or for at most `seconds`. Returns the road
    /// each vehicle went on to from its first one.
    fn first_turns(world: &mut World, seconds: f32) -> HashMap<Entity, EdgeId> {
        let mut turned_into = HashMap::new();
        while world.vehicle_count() > 0 && world.time() < seconds {
            run_for(world, DT);
            for (id, route) in world.entities.query::<(Entity, &Route)>().iter() {
                if route.leg == 1 {
                    turned_into
                        .entry(id)
                        .or_insert(world.graph.way_of(route.edge()));
                }
            }
        }
        turned_into
    }

    #[test]
    fn drivers_move_to_the_lane_painted_for_their_way() {
        let (graph, arms) = painted_crossroads();
        let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
        let mut world = World::new(graph);
        // Going on from the kerb lane, and right from the inner one: both
        // have to move over.
        let ahead = world.spawn(vec![west.0[0], east.1[0]]).unwrap();
        let right = world.spawn(vec![west.0[1], south.1[0]]).unwrap();
        let turned_into = first_turns(&mut world, 120.0);
        assert_eq!(world.vehicle_count(), 0);
        assert_eq!(turned_into[&ahead], east.1[0]);
        assert_eq!(turned_into[&right], south.1[0]);
    }

    /// The way a vehicle is on, if it is still on the road.
    fn way_of(world: &World, id: Entity) -> Option<EdgeId> {
        edge_of(world, id).map(|edge| world.graph.way_of(edge))
    }

    #[test]
    fn a_driver_in_the_wrong_lane_follows_its_arrow_and_finds_a_new_way() {
        // Art. 77.1: at the junction drivers follow a way painted on the
        // lane they are in. One coming fast down the kerb lane, which only
        // turns right, is too near its end to move over for the way on.
        // They turn right without stopping, and find a new way from there.
        let (graph, arms) = painted_crossroads();
        let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
        let mut world = World::new(graph);
        let end = world.graph.edge(west.0[0]).lane_end();
        let driver = put(&mut world, vec![west.0[0], east.1[0]], end - 15.0, 10.0);
        let mut slowest = f32::INFINITY;
        while edge_of(&world, driver) == Some(west.0[0]) {
            assert!(world.time() < 10.0, "the driver never left the lane");
            run_for(&mut world, DT);
            slowest = slowest.min(world.entities.get::<&Motion>(driver).unwrap().speed);
        }
        assert_eq!(way_of(&world, driver), Some(south.1[0]));
        assert!(slowest > CRAWL, "the driver stopped at the line");
        while world.vehicle_count() > 0 {
            assert!(world.time() < 300.0, "the driver never got there");
            run_for(&mut world, DT);
        }
    }

    #[test]
    fn nobody_waits_at_the_line_in_a_lane_that_leads_somewhere() {
        // Art. 77.1. Side by side at the end of the lanes, each in the lane
        // the other needs: neither can move over.
        let (graph, arms) = painted_crossroads();
        let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
        let mut world = World::new(graph);
        let end = world.graph.edge(west.0[0]).lane_end() - STOP_MARGIN;
        let ahead = put(&mut world, vec![west.0[0], east.1[0]], end, 0.0);
        let right = put(&mut world, vec![west.0[1], south.1[0]], end, 0.0);
        // Each soon sets off into the junction, the way their lane leads,
        // and goes round to where they were going.
        while [ahead, right]
            .iter()
            .any(|&id| world.entities.get::<&Motion>(id).unwrap().pos < end + STOP_MARGIN)
        {
            assert!(world.time() < 3.0, "a driver waited at the line");
            run_for(&mut world, DT);
        }
        let turned_into = first_turns(&mut world, 300.0);
        assert_eq!(world.vehicle_count(), 0);
        assert_eq!(turned_into[&ahead], south.1[0]);
        assert_eq!(turned_into[&right], east.1[0]);
    }

    #[test]
    fn no_lane_change_across_the_solid_line_before_a_junction() {
        // Art. 72.2: no one crosses the solid line between lanes that lead
        // different ways before a junction. A driver bound east in the kerb
        // lane, which only turns right, is past where the line starts and
        // slow enough to move over: they stay in their lane, follow its
        // arrow (art. 77.1) and find a new way from there.
        let (graph, arms) = painted_crossroads();
        let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
        let mut world = World::new(graph);
        let end = world.graph.edge(west.0[0]).lane_end();
        let driver = put(&mut world, vec![west.0[0], east.1[0]], end - 25.0, 3.0);
        while edge_of(&world, driver).is_some_and(|edge| {
            world.graph.edge(edge).segment == world.graph.edge(west.0[0]).segment
        }) {
            assert!(world.time() < 20.0, "the driver never left the road");
            assert_eq!(edge_of(&world, driver), Some(west.0[0]), "moved over");
            run_for(&mut world, DT);
        }
        assert_eq!(way_of(&world, driver), Some(south.1[0]));
    }

    #[test]
    fn no_one_overtakes_across_the_solid_line_before_a_junction() {
        // Art. 72.2. Both lanes lead east, but the kerb lane turns right
        // as well: a solid line parts them. A driver queued behind a car
        // standing at the line does not pass it by the empty kerb lane.
        let (mut graph, arms) = wide_crossroads();
        let (east, west) = (&arms[0], &arms[2]);
        graph.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
        graph.set_arrows(west.0[1], Some(Arrows::AHEAD));
        let mut world = World::new(graph);
        let end = world.graph.edge(west.0[1]).lane_end() - STOP_MARGIN;
        let standing = put(&mut world, vec![west.0[1], east.1[1]], end, 0.0);
        let driver = put(&mut world, vec![west.0[1], east.1[1]], end - 20.0, 0.0);
        while world.time() < 10.0 {
            stand(&mut world, standing, end);
            run_for(&mut world, DT);
            assert_eq!(edge_of(&world, driver), Some(west.0[1]), "moved over");
        }
    }

    #[test]
    fn drivers_move_over_before_a_short_road_whose_solid_line_leaves_little_room() {
        // Two lanes east run on into a road 120 m long, whose kerb lane
        // only turns right at its end and whose other lane only goes on. The
        // solid line before that junction (art. 72.2) leaves too little of
        // the short road to move over on, so a driver bound east moves over
        // before they reach it.
        let mut graph = Graph::new();
        let [start, join, cross, east, south] = [
            (-500.0, 0.0),
            (-120.0, 0.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (0.0, 300.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let long = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let short = straight(&mut graph, join, cross, Lanes::one_way(2)).0;
        let ahead = straight(&mut graph, cross, east, Lanes::one_way(1)).0;
        straight(&mut graph, cross, south, Lanes::one_way(1));
        graph.set_arrows(short[0], Some(Arrows::RIGHT));
        graph.set_arrows(short[1], Some(Arrows::AHEAD));
        let mut world = World::new(graph);
        let driver = put(&mut world, vec![long[0], short[0], ahead[0]], 20.0, 14.0);
        let mut last = long[0];
        while let Some(edge) = edge_of(&world, driver)
            && world.graph.edge(edge).segment == world.graph.edge(long[0]).segment
        {
            assert!(world.time() < 60.0, "the driver never left the road");
            last = edge;
            run_for(&mut world, DT);
        }
        assert_eq!(last, long[1]);
    }

    #[test]
    fn a_driver_in_the_wrong_lane_takes_a_way_it_leads_that_has_room() {
        // The kerb lane from the west goes on or turns right, and a driver
        // at its end is bound north. They take whichever of the two ways
        // has room.
        for (full, taken) in [(SOUTH, EAST), (EAST, SOUTH)] {
            let (mut graph, arms) = wide_crossroads();
            let (west, north) = (&arms[2], &arms[3]);
            graph.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
            graph.set_arrows(west.0[1], Some(Arrows::LEFT));
            let mut world = World::new(graph);
            // A car broken down at the start of each lane out the full way.
            let broken_down: Vec<(Entity, f32)> = (arms[full].1.iter())
                .map(|&lane| {
                    let pos = world.graph.edge(lane).lane_start() + VEHICLE_LENGTH + 3.0;
                    (put(&mut world, vec![lane], pos, 0.0), pos)
                })
                .collect();
            let end = world.graph.edge(west.0[0]).lane_end() - STOP_MARGIN;
            let driver = put(&mut world, vec![west.0[0], north.1[0]], end, 0.0);
            while edge_of(&world, driver) == Some(west.0[0]) {
                assert!(world.time() < 10.0, "the driver never left the lane");
                for &(id, pos) in &broken_down {
                    stand(&mut world, id, pos);
                }
                run_for(&mut world, DT);
            }
            assert_eq!(way_of(&world, driver), Some(arms[taken].1[0]));
        }
    }

    #[test]
    fn a_driver_sent_round_the_block_by_their_lane_moves_over_in_time_the_next_time() {
        // Two lanes east into a junction: the kerb lane only turns right,
        // round a block back to the start of the road, and the other only
        // turns left, the driver's way. A driver at the end of the kerb
        // lane goes round the block once, not for ever.
        let mut graph = Graph::new();
        let [start, join, up, down, back] = [
            (-300.0, 0.0),
            (0.0, 0.0),
            (0.0, -300.0),
            (0.0, 300.0),
            (-300.0, 300.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let left = straight(&mut graph, join, up, Lanes::one_way(1)).0;
        let right = straight(&mut graph, join, down, Lanes::one_way(1)).0;
        straight(&mut graph, down, back, Lanes::one_way(1));
        straight(&mut graph, back, start, Lanes::one_way(1));
        graph.set_connections(join, Some(vec![(two[0], right[0]), (two[1], left[0])]));
        let mut world = World::new(graph);
        let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
        let driver = put(&mut world, vec![two[0], left[0]], end, 0.0);
        let mut rounds = 0;
        let mut was = edge_of(&world, driver);
        while world.vehicle_count() > 0 {
            assert!(world.time() < 300.0, "the driver never got there");
            run_for(&mut world, DT);
            let now = edge_of(&world, driver);
            rounds += (now == Some(right[0]) && was != now) as u32;
            was = now;
        }
        assert_eq!(rounds, 1);
    }

    #[test]
    fn a_driver_whose_lane_leads_only_to_where_their_way_cannot_go_waits_to_move_over() {
        // Two lanes east into a fork: the kerb lane turns right, the other
        // goes on left, and neither road goes anywhere from there. A driver
        // bound left at the end of the kerb lane cannot follow it and find
        // a new way, so they move over.
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-300.0, 0.0), (0.0, 0.0), (300.0, -45.0), (300.0, 45.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, fork, Lanes::one_way(2)).0;
        let up = straight(&mut graph, fork, left, Lanes::one_way(1)).0;
        let down = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
        graph.set_connections(fork, Some(vec![(two[0], down[0]), (two[1], up[0])]));
        let mut world = World::new(graph);
        let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
        let driver = put(&mut world, vec![two[0], up[0]], end, 0.0);
        while edge_of(&world, driver) != Some(up[0]) {
            assert!(world.time() < 30.0, "the driver never got their way");
            assert_ne!(edge_of(&world, driver), Some(down[0]));
            run_for(&mut world, DT);
        }
    }

    #[test]
    fn a_driver_in_a_lane_with_no_way_out_moves_over_even_if_their_way_is_not_from_there() {
        // Two lanes east into a junction with two roads out, east and south.
        // The kerb lane leads nowhere, and the other only east, so no lane
        // leads south. East goes round to where south leads.
        let mut graph = Graph::new();
        let [start, join, east, south, end] = [
            (-300.0, 0.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (0.0, 300.0),
            (0.0, 600.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let ahead = straight(&mut graph, join, east, Lanes::one_way(1)).0;
        let down = straight(&mut graph, join, south, Lanes::one_way(1)).0;
        straight(&mut graph, east, south, Lanes::one_way(1));
        let on = straight(&mut graph, south, end, Lanes::one_way(1)).0;
        graph.set_connections(join, Some(vec![(two[1], ahead[0])]));
        let mut world = World::new(graph);
        // Standing at the end of the kerb lane, on the way south.
        let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
        let driver = put(&mut world, vec![two[0], down[0], on[0]], end, 0.0);
        while edge_of(&world, driver) != Some(ahead[0]) {
            assert!(world.time() < 60.0, "the driver never got out of the lane");
            run_for(&mut world, DT);
        }
    }

    #[test]
    fn two_drivers_bound_for_the_same_lane_out_take_turns() {
        // Two lanes east into a junction, and two lanes out to the right.
        // The kerb lane is joined to both lanes out, the other to the left
        // one only. One driver stands at the end of each, both bound for
        // the left lane out.
        let mut graph = Graph::new();
        let [start, join, south] =
            [(-300.0, 0.0), (0.0, 0.0), (0.0, 300.0)].map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let out = straight(&mut graph, join, south, Lanes::one_way(2)).0;
        graph.set_connections(
            join,
            Some(vec![(two[0], out[0]), (two[0], out[1]), (two[1], out[1])]),
        );
        let mut world = World::new(graph);
        let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
        let drivers = [0, 1].map(|k| put(&mut world, vec![two[k], out[1]], end, 0.0));
        while drivers
            .iter()
            .any(|&id| edge_of(&world, id).is_some_and(|edge| two.contains(&edge)))
        {
            assert!(world.time() < 30.0, "neither went");
            run_for(&mut world, DT);
        }
    }

    #[test]
    fn a_driver_picks_their_lane_before_short_pieces_of_road_that_leave_no_room_to_move_over() {
        // Two lanes north, then 4 m and 84 m more of them, into a junction
        // where only the left lane turns left. Drivers pick their lane in
        // time, on the long road, not in the queue on the short one.
        let mut graph = Graph::new();
        let [start, a, b, join, west, east] = [
            (0.0, 600.0),
            (0.0, 200.0),
            (0.0, 196.0),
            (0.0, 112.0),
            (-300.0, 112.0),
            (300.0, 112.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let first = straight(&mut graph, start, a, Lanes::one_way(2)).0;
        let piece = straight(&mut graph, a, b, Lanes::one_way(2)).0;
        let arm = straight(&mut graph, b, join, Lanes::one_way(2)).0;
        let left = straight(&mut graph, join, west, Lanes::one_way(1)).0;
        let right = straight(&mut graph, join, east, Lanes::one_way(1)).0;
        graph.set_connections(join, Some(vec![(arm[0], right[0]), (arm[1], left[0])]));
        let mut world = World::new(graph);
        let driver = put(
            &mut world,
            vec![first[0], piece[0], arm[0], left[0]],
            50.0,
            10.0,
        );
        while edge_of(&world, driver).is_some_and(|edge| first.contains(&edge)) {
            assert!(world.time() < 60.0, "the driver never left the first road");
            run_for(&mut world, DT);
        }
        assert_eq!(
            edge_of(&world, driver),
            Some(piece[1]),
            "the driver left the long road in the wrong lane"
        );
    }

    #[test]
    fn a_driver_moves_over_to_a_lane_that_leads_their_way_even_if_they_must_move_over_again_after()
    {
        // Two lanes north into a junction: the kerb lane turns west, the
        // other goes on east, into the left lane of a short road with two
        // lanes. At its end only its kerb lane goes on east.
        let mut graph = Graph::new();
        let [start, join, west, east, far, up] = [
            (0.0, 300.0),
            (0.0, 0.0),
            (-300.0, 0.0),
            (100.0, 0.0),
            (400.0, 0.0),
            (100.0, -300.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let left = straight(&mut graph, join, west, Lanes::one_way(1)).0;
        let short = straight(&mut graph, join, east, Lanes::one_way(2)).0;
        let on = straight(&mut graph, east, far, Lanes::one_way(1)).0;
        let turn = straight(&mut graph, east, up, Lanes::one_way(1)).0;
        graph.set_connections(join, Some(vec![(two[0], left[0]), (two[1], short[1])]));
        graph.set_connections(east, Some(vec![(short[0], on[0]), (short[1], turn[0])]));
        let mut world = World::new(graph);
        let driver = put(&mut world, vec![two[0], short[0], on[0]], 100.0, 0.0);
        while edge_of(&world, driver) != Some(on[0]) {
            assert!(world.time() < 60.0, "the driver never got their way");
            assert_ne!(
                edge_of(&world, driver),
                Some(left[0]),
                "the driver went another way"
            );
            run_for(&mut world, DT);
        }
    }

    #[test]
    fn a_truck_in_a_lane_that_leads_nowhere_moves_over_into_a_standing_queue() {
        // Two lanes east down to one, with the kerb lane joined to nothing,
        // as a player may leave a junction: all in it have to move over.
        let mut graph = Graph::new();
        let [start, join, end] =
            [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let one = straight(&mut graph, join, end, Lanes::one_way(1)).0;
        graph.set_connections(join, Some(vec![(two[1], one[0])]));
        let mut world = World::new(graph);
        // A truck standing at the end of the kerb lane, and a queue standing
        // beside and behind it in the other lane, its first car level with
        // the back of the truck.
        let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
        let truck = put(&mut world, vec![two[0], one[0]], end, 0.0);
        world
            .entities
            .query_one_mut::<&mut Motion>(truck)
            .unwrap()
            .class = VehicleClass::Truck;
        let length = VehicleClass::Truck.length();
        for at in 0..8 {
            put(
                &mut world,
                vec![two[1], one[0]],
                end - length - at as f32 * 6.5,
                0.0,
            );
        }
        while edge_of(&world, truck) == Some(two[0]) {
            assert!(world.time() < 60.0, "the truck never moved over");
            run_for(&mut world, DT);
        }
    }

    /// Sends one vehicle of each of `classes` down each of `routes`, each
    /// as soon as there is room at its start, and steps until all have
    /// arrived or `seconds` have gone by, checking as `run_for` does. Checks
    /// too that no vehicle jumps: in each step each moves no further than
    /// it could drive. Returns how many arrived.
    fn send_through(
        world: &mut World,
        routes: &[Vec<EdgeId>],
        classes: &[VehicleClass],
        seconds: f32,
    ) -> usize {
        let mut waiting: Vec<(Vec<EdgeId>, VehicleClass)> = (classes.iter())
            .flat_map(|&class| routes.iter().map(move |route| (route.clone(), class)))
            .collect();
        let mut arrived = 0;
        let mut was: HashMap<Entity, Vec2> = HashMap::new();
        let most = world.graph.max_speed() * DT * 1.2 + 0.05;
        for _ in 0..(seconds / DT).round() as u32 {
            waiting.retain(|(route, class)| {
                let spawned = world.spawn_at_with(route.clone(), None, None, 0.0, *class);
                assert!(
                    matches!(spawned, Ok(_) | Err(SpawnError::Blocked)),
                    "{spawned:?}"
                );
                spawned == Err(SpawnError::Blocked)
            });
            arrived += run_for(world, DT).0.len();
            let mut vehicles = world.entities.query::<(Entity, &Route, &Motion)>();
            let now: HashMap<Entity, Vec2> = (vehicles.iter())
                .map(|(id, route, motion)| (id, world.place(route, motion).0))
                .collect();
            for (id, at) in &now {
                let moved = was.get(id).map_or(0.0, |before| before.distance(*at));
                assert!(
                    moved <= most,
                    "{id:?} jumped {moved} m at {} s",
                    world.time()
                );
            }
            was = now;
            if waiting.is_empty() && world.vehicle_count() == 0 {
                break;
            }
        }
        arrived
    }

    /// Every class of vehicle, and a car more.
    const EVERY_CLASS: [VehicleClass; 4] = [
        VehicleClass::ALL[0],
        VehicleClass::ALL[1],
        VehicleClass::ALL[2],
        VehicleClass::Car,
    ];

    #[test]
    fn traffic_drives_through_a_road_a_metre_or_two_long() {
        for short in [1.0, 2.0] {
            let mut graph = Graph::new();
            let nodes = [-200.0, 0.0, short, 200.0].map(|x| graph.add_node(x, 0.0));
            let lanes = Lanes::two_way(1);
            let roads: Vec<(Vec<EdgeId>, Vec<EdgeId>)> = (nodes.windows(2))
                .map(|pair| straight(&mut graph, pair[0], pair[1], lanes))
                .collect();
            let middle = graph.edge(roads[1].0[0]);
            assert!((middle.lane_end() - middle.lane_start() - short).abs() < 1e-3);
            let east: Vec<EdgeId> = roads.iter().map(|road| road.0[0]).collect();
            let west: Vec<EdgeId> = roads.iter().rev().map(|road| road.1[0]).collect();
            let mut world = World::new(graph);
            let arrived = send_through(&mut world, &[east, west], &EVERY_CLASS, 300.0);
            assert_eq!(arrived, 8, "{short} m");
        }
    }

    #[test]
    fn traffic_drives_through_the_shortest_piece_between_two_junctions() {
        // A street east, with a street from the south at the origin and one
        // to the north 12 m on: two junctions of streets that meet square
        // on, with 1 m of plain lane between them.
        let mut graph = Graph::new();
        let lanes = Lanes::two_way(1);
        let [west, here, there, east, south, north] = [
            (-200.0, 0.0),
            (0.0, 0.0),
            (12.0, 0.0),
            (200.0, 0.0),
            (0.0, 200.0),
            (12.0, -200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let w = straight(&mut graph, west, here, lanes);
        let piece = straight(&mut graph, here, there, lanes);
        let e = straight(&mut graph, there, east, lanes);
        let s = straight(&mut graph, south, here, lanes);
        let n = straight(&mut graph, there, north, lanes);
        let segment = graph.edge(piece.0[0]).segment;
        assert!(
            graph.needs(segment) <= 12.0 + 1e-3,
            "{}",
            graph.needs(segment)
        );
        // Each junction takes no more than its share of the piece.
        let lane = graph.edge(piece.0[0]);
        let plain = lane.lane_end() - lane.lane_start();
        assert!((1.0..1.5).contains(&plain), "{plain}");

        let routes = [
            vec![w.0[0], piece.0[0], e.0[0]],
            vec![s.0[0], piece.0[0], n.0[0]],
            vec![n.1[0], piece.1[0], w.1[0]],
            vec![e.1[0], piece.1[0], s.1[0]],
            vec![s.0[0], piece.0[0], e.0[0]],
        ];
        let mut world = World::new(graph);
        let arrived = send_through(&mut world, &routes, &EVERY_CLASS, 600.0);
        assert_eq!(arrived, routes.len() * EVERY_CLASS.len());
    }

    #[test]
    fn drivers_find_another_way_when_their_turn_is_painted_out() {
        let (graph, arms) = wide_crossroads();
        let (north, west) = (&arms[3], &arms[2]);
        let mut world = World::new(graph);
        let left = world.spawn(vec![west.0[0], north.1[0]]).unwrap();
        // No more left turns from the west.
        world.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
        world.set_arrows(west.0[1], Some(Arrows::AHEAD));
        let turned_into = first_turns(&mut world, 300.0);
        assert_eq!(world.vehicle_count(), 0);
        assert_ne!(turned_into[&left], north.1[0]);
    }
}

#[cfg(test)]
#[path = "world_controls_tests.rs"]
mod controls_tests;

#[cfg(test)]
#[path = "world_country_tests.rs"]
mod country_tests;

#[cfg(test)]
mod signal_tests;
