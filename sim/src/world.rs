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

use std::collections::{HashMap, VecDeque};

use glam::Vec2;
use hecs::Entity;

use crate::authority::{self, Post};
use crate::budget::Budget;
use crate::controls::{Controls, Kept, LightsNow, Signal};
use crate::graph::{EdgeId, Edit, Graph, LANE_WIDTH, LaneRules, NodeId, SegmentId, Turn};
use crate::idm::{self, IdmParams, Leader};
use crate::junction::{Movement, WAITING_CLEARANCE};
use crate::lanes;
use crate::mobil::MobilParams;
use crate::vehicle::{GiveWay, Hold, Leg, Motion, Route, Trip, VehicleClass};

mod changing_lanes;
mod delays;
mod driveways;
mod driving;
mod edits;
mod free_flow;
mod give_way;
mod junctions;
pub(crate) mod plan;
mod rescue_corridor;
mod reshape;
mod routing;
mod save;
mod signals;
mod spawn;

pub(crate) use driveways::Driveway;
use routing::settle_next;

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
/// Firm braking, m/s², for tests of queues and junctions.
#[cfg(test)]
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
pub const JAM_SECONDS: f32 = 30.0;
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
/// A driver waiting to cross traffic into a driveway blocks the lane.
/// Try coming back on the building side before a queue builds up, s.
const DRIVEWAY_PATIENCE: f32 = 10.0;
/// How long a driver waits for a gap to make a U-turn before trying another way, s.
const GAP_PATIENCE: f32 = 30.0;
/// How long a driver waits at the line for room on the lane they leave by
/// before they go another way that has room, s. Queues round a block that
/// each wait for the next would otherwise stand still for ever.
const NO_ROOM_PATIENCE: f32 = 60.0;
/// The hardest a driver brakes to stop for amber, m/s². One who would need
/// more goes on. For red they brake as hard as it takes, up to
/// `HARD_BRAKING`.
const STOP_FOR_LIGHTS: f32 = 3.0;
/// How near the end of their lane a driver who stands still is at the line,
/// m: where a stop sign has them stop.
const AT_THE_LINE: f32 = 1.5;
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

/// The part of a lane actually driven, including partial driveway trips.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Traversal {
    pub vehicle: Entity,
    pub edge: EdgeId,
    pub start: f32,
    pub end: f32,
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
        self.value * libm::exp2f(-since / half_life)
    }
}

/// Only tests select the next code. New and loaded towns use today's rules.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RoadCode {
    Current,
    Next,
}

pub struct World {
    code: RoadCode,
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
    // Generated towns only. Each lane exit records the previous road,
    // the road just driven and the actual vehicle class for this step.
    pub(crate) record_passes: bool,
    pub(crate) passes: Vec<(Option<SegmentId>, SegmentId, VehicleClass, Traversal)>,
    hardest_braking: f32,
    /// How many times a driver went into a junction with no room on the
    /// lane they leave it by.
    entries_without_room: u32,
    #[cfg(test)]
    junction_entries: u32,
    #[cfg(test)]
    priority_overrides: u32,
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
    class: VehicleClass,
    /// Where their front would be once out, m along the edge.
    pos: f32,
    /// The step after which they are no longer seen.
    until: u64,
}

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
            code: RoadCode::Current,
            params: IdmParams::default(),
            mobil: MobilParams::default(),
            tick: 0,
            entities: hecs::World::new(),
            vehicle_count: 0,
            queues,
            decisions: Vec::new(),
            passes: Vec::new(),
            record_passes: false,
            arrivals: Vec::new(),
            hardest_braking: 0.0,
            entries_without_room: 0,
            #[cfg(test)]
            junction_entries: 0,
            #[cfg(test)]
            priority_overrides: 0,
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
        let time = self.time();
        authority::sign(
            &self.graph,
            &mut self.controls,
            self.graph.live_nodes(),
            time,
        );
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

    /// Puts up lights at `node`, starting their first phase at `time`, or
    /// takes them down: see `Controls::set_lights`.
    pub fn set_lights(&mut self, node: NodeId, on: bool, time: f32) {
        self.signal_history.clear();
        self.controls.set_lights(&self.graph, node, on, time);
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
        let shift = motion.shift + self.rescue_corridor(route.edge(), motion);
        (point + facing.perp() * shift, facing)
    }

    /// Where the rest of a vehicle's route runs, as a line from its front
    /// bumper to where its trip ends. `None` if there is no such vehicle.
    pub fn route_ahead(&self, vehicle: Entity) -> Option<Vec<Vec2>> {
        self.route_ahead_for(vehicle, |p, _, _| p)
    }

    pub fn route_levels(&self, vehicle: Entity) -> Option<Vec<f32>> {
        self.route_ahead_for(vehicle, |p, id, turning| {
            self.graph.path_level(id, p, turning)
        })
    }

    fn route_ahead_for<T>(
        &self,
        vehicle: Entity,
        point: impl Fn(Vec2, EdgeId, bool) -> T,
    ) -> Option<Vec<T>> {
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
                line.extend(
                    lane.path
                        .stretch(from.min(stop), stop)
                        .into_iter()
                        .map(|p| point(p, edge, false)),
                );
                break;
            }
            if from < lane.lane_end() {
                line.extend(
                    lane.path
                        .stretch(from, lane.lane_end())
                        .into_iter()
                        .map(|p| point(p, edge, false)),
                );
            }
            if let Some(turn) = turn {
                let into_turn = (from - lane.lane_end()).clamp(0.0, turn.length);
                line.extend(
                    turn.path
                        .stretch(into_turn, turn.length)
                        .into_iter()
                        .map(|p| point(p, edge, true)),
                );
            }
        }
        Some(line)
    }

    /// Advances the simulation by `DT`.
    pub fn step(&mut self) {
        self.step_with(&mut plan::Plan::Local);
    }

    pub(crate) fn step_with(&mut self, plan: &mut plan::Plan) {
        self.passes.clear();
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
                        .map(|(place, &id)| (id, plan.choose(id, || traffic.decide(edge, place)))),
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
        // Count only entries that survive the last check for collisions.
        #[cfg(test)]
        let mut entries = Vec::new();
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
                    #[cfg(test)]
                    entries.push((id, decision.takes_priority));
                    self.entries_without_room += decision.enters_without_room as u32;
                } else {
                    // Last resort, when a driver who holds back, or whose
                    // lane leads nowhere, did not stop in time: stop them
                    // dead at its end.
                    (distance, speed) = (lane_end - motion.pos, 0.0);
                }
            }
            // The gap can close just as the driver reaches the driveway.
            if route.next().is_none()
                && decision.hold == Hold::AtLine
                && let Some(stop) = route.stop
                && motion.pos + distance >= stop
            {
                (distance, speed) = ((stop - motion.pos).max(0.), 0.);
            }
            self.hardest_braking = self.hardest_braking.max((motion.speed - speed) / DT);
            motion.pos += distance;
            motion.speed = speed;
            motion.shift -= motion
                .shift
                .clamp(-SIDEWAYS_SPEED * DT, SIDEWAYS_SPEED * DT);
            if route.next().is_none()
                && decision.hold != Hold::AtLine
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
            // Try once per waiting period. If a U-turn's exit fills up
            // after the first try, the time already spent still counts.
            if let (Some(since), Some(patience)) = (give_way.stuck_since, decision.patience)
                && self.tick > since
                && (self.tick - since).is_multiple_of((patience / DT) as u64)
            {
                given_up.push(id);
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
        #[cfg(test)]
        for (id, takes_priority) in entries {
            if !kept_out.contains(&(id, 0.)) {
                self.junction_entries += 1;
                self.priority_overrides += u32::from(takes_priority);
            }
        }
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
        if self.try_other_side(id) {
            return;
        }
        let Some(edges) = self
            .traffic()
            .way_round(id, |edge| self.routing_delay(edge))
        else {
            return;
        };
        let (route, give_way) = self
            .entities
            .query_one_mut::<(&mut Route, &mut GiveWay)>(id)
            .expect("vehicle exists");
        route.edges.truncate(route.leg + 1);
        route.edges.extend(edges);
        give_way.stuck_since = None;
    }

    /// Moves a vehicle into the lane `lane` beside the one it is in, if there
    /// is still room for it there after this step.
    fn change_lanes(&mut self, id: Entity, lane: EdgeId) {
        let (from, at, place) = {
            let traffic = self.traffic_without_lights();
            let me = traffic.get(id);
            let from = me.route.edge();
            let at = self.graph.across(from, lane, me.motion.pos);
            let (place, ahead, behind) = traffic.neighbours(lane, at);
            // The gap may have closed while both drivers moved this step.
            if !traffic.fits_between(lane, at, me.motion.class, ahead, behind)
                || self.queues[lane.0 as usize].get(place).is_some_and(|&id| {
                    !traffic.can_follow(
                        id,
                        at - me.motion.length(),
                        me.motion.speed,
                        me.motion.class,
                    )
                })
            {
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
            route.let_in = Some(self.graph.edge(from).to);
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
        if self.record_passes {
            self.passes.push((
                trip.legs
                    .last()
                    .map(|leg| self.graph.edge(leg.edge).segment),
                self.graph.edge(edge).segment,
                motion.class,
                Traversal {
                    vehicle: id,
                    edge,
                    start: (1. - trip.share) * self.graph.edge(edge).length,
                    end: motion.pos,
                },
            ));
        }
        // The last edge counts as far as the vehicle drove along it.
        let length = self.graph.edge(edge).length;
        trip.legs.push(Leg {
            edge: self
                .graph
                .route_lane(edge, motion.class == VehicleClass::Bus),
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
                let traffic = self.traffic_without_lights();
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
                .traffic_without_lights()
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
            if self.record_passes {
                self.passes.push((
                    trip.legs
                        .last()
                        .map(|leg| self.graph.edge(leg.edge).segment),
                    self.graph.edge(edge).segment,
                    motion.class,
                    Traversal {
                        vehicle: id,
                        edge,
                        start: (1. - trip.share) * self.graph.edge(edge).length,
                        end: self.graph.edge(edge).length,
                    },
                ));
            }
            let driven = trip.share;
            trip.legs.push(Leg {
                edge: self
                    .graph
                    .route_lane(edge, motion.class == VehicleClass::Bus),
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
            if route.let_in != Some(self.graph.edge(edge).to) {
                route.let_in = None;
            }
            self.queues[edge.0 as usize].pop_front();
            self.queues[next.0 as usize].push_back(id);
            let flow = &mut self.flows[edge.0 as usize];
            *flow = Fading {
                value: flow.at(self.tick, FLOW_HALF_LIFE) + 1.0,
                tick: self.tick,
            };
            if driven >= MOST_OF_A_LANE {
                let lane = self.graph.edge(edge);
                let free = delays::free_seconds(
                    &self.graph,
                    edge,
                    Some(next),
                    motion.class,
                    (1. - driven) * lane.length,
                    end,
                );
                let lost = (seconds - free).max(0.0);
                let was = self.remembered_delay(edge);
                self.delays[edge.0 as usize] = Fading {
                    value: was + DELAY_WEIGHT * (lost - was),
                    tick: self.tick,
                };
            }
        }
    }

    /// A read-only view of all vehicles, for the questions drivers ask.
    fn traffic(&self) -> Traffic<'_> {
        Traffic {
            lights: (self.controls.lit(&self.graph))
                .filter_map(|node| {
                    let lights = self.controls.lights_now(&self.graph, node, self.time())?;
                    Some((node, lights))
                })
                .collect(),
            ..self.traffic_without_lights()
        }
    }

    /// The same, but with no lights at all, which take some work to look
    /// up: only for moves that no light decides, as into the lane beside
    /// or on into the next lane.
    fn traffic_without_lights(&self) -> Traffic<'_> {
        Traffic {
            approach_space: Default::default(),
            code: self.code,
            graph: &self.graph,
            params: &self.params,
            mobil: &self.mobil,
            tick: self.tick,
            queues: &self.queues,
            vehicles: self.entities.view(),
            controls: &self.controls,
            waiting: &self.waiting,
            lights: HashMap::new(),
        }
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

const TRUCK_GAP_OUTSIDE: f32 = 50.;

/// Bumper gap between trucks, m. Outside town the longer gap also
/// applies on bridges (art. 18.1 and 18.2).
fn truck_gap(graph: &Graph, lane: EdgeId) -> f32 {
    let edge = graph.edge(lane);
    if graph.area_of(lane).outside_town() {
        TRUCK_GAP_OUTSIDE
    } else if graph.node(edge.from).level > 0 || graph.node(edge.to).level > 0 {
        15.0
    } else {
        0.0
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
        let turn = next.and_then(|&next| {
            graph
                .turns_for(here, next, route.bus)
                .min_by_key(|turn| turn.exit != next)
        });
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
    /// How long to wait for a gap or room on the exit before trying
    /// another way, in seconds.
    patience: Option<f32>,
    /// The lane beside to move into at the end of the step, if any.
    change: Option<EdgeId>,
    /// Going another way at the end of the step, without stopping first.
    goes_round: bool,
    /// Going into the junction ahead in this step with no room on the lane
    /// they leave it by.
    enters_without_room: bool,
    #[cfg(test)]
    takes_priority: bool,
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

/// A real vehicle ahead. Keep its actual gap for checks on room in a junction.
#[derive(Clone, Copy)]
struct Ahead {
    gap: f32,
    speed: f32,
    class: VehicleClass,
}

impl Ahead {
    fn leader(self) -> Leader {
        Leader {
            gap: self.gap,
            speed: self.speed,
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
struct Crossing<'a> {
    route: &'a Route,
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
    approach_space: std::cell::Cell<give_way::ApproachSpace>,
    code: RoadCode,
    graph: &'w Graph,
    params: &'w IdmParams,
    mobil: &'w MobilParams,
    /// The step about to be taken.
    tick: u64,
    queues: &'w [VecDeque<Entity>],
    vehicles: hecs::ViewBorrow<'w, (&'w Route, &'w Motion, &'w GiveWay)>,
    controls: &'w Controls,
    waiting: &'w [Waiting],
    /// The lights at each junction that has them, as they are in this step.
    lights: HashMap<NodeId, LightsNow>,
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
        let let_in = ahead.route.let_in == Some(node);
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

    fn time_to_cover(&self, distance: f32, speed: f32, speed_limit: f32) -> f32 {
        idm::time_to_cover(distance, speed, self.params.max_accel, speed_limit)
    }

    /// How much further back than the usual standstill gap to keep, in metres.
    fn extra_gap(&self, lane: EdgeId, follower: VehicleClass, leader: VehicleClass) -> f32 {
        if follower != VehicleClass::Truck || leader != VehicleClass::Truck {
            return 0.0;
        }
        (truck_gap(self.graph, lane) - self.params.min_gap).max(0.0)
    }

    /// The vehicle that the one at `place` in the queue of `edge` must follow.
    fn leader(&self, edge: EdgeId, place: usize) -> Option<Ahead> {
        let queue = &self.queues[edge.0 as usize];
        let me = self.get(queue[place]);
        if place > 0 {
            let ahead = self.get(queue[place - 1]).motion;
            return Some(Ahead {
                gap: ahead.pos - ahead.length() - me.motion.pos,
                speed: ahead.speed,
                class: ahead.class,
            });
        }
        self.leader_beyond(me.route, me.motion.pos)
    }

    /// The last vehicle on the next occupied lane along this route.
    fn leader_beyond(&self, route: &Route, pos: f32) -> Option<Ahead> {
        let mut start = -pos;
        for (from, turn) in lanes_ahead(self.graph, route) {
            let turn = turn?;
            let onto = turn.exit;
            start +=
                self.graph.edge(from).lane_end() + turn.length - self.graph.edge(onto).lane_start();
            if start > LOOKAHEAD {
                break;
            }
            // On a long entry ramp, or a slip road that joins at a fork,
            // a car can spend several seconds merging. Start following it
            // as soon as it commits, even if we just changed into the lane
            // it is joining.
            if let Some(other) = self.merging_onto(from, onto) {
                return Some(Ahead {
                    gap: start + self.graph.edge(onto).lane_start() - other.length(),
                    speed: other.speed,
                    class: other.class,
                });
            }
            if let Some(&last) = self.queues[onto.0 as usize].back() {
                let ahead = self.get(last).motion;
                return Some(Ahead {
                    gap: start + ahead.pos - ahead.length(),
                    speed: ahead.speed,
                    class: ahead.class,
                });
            }
        }
        None
    }

    /// The last driver past the yield line on a ramp or slip road that
    /// merges into this lane, from another lane than `from`: one whose way
    /// into it runs on ahead, as at a fork. Not one on the road that the
    /// lane carries on from: drivers there do not merge, and one who
    /// follows them would wait for them as they follow it.
    fn merging_onto(&self, from: EdgeId, lane: EdgeId) -> Option<&Motion> {
        let road = self.graph.edge(lane);
        // This is asked for every car at the front of its lane in every
        // step, so look for a car first, and only then work out whether
        // its lane merges, as `junction::merges_into_lane` does.
        let mut carries_on = None;
        self.graph.in_edges(road.from).iter().find_map(|&entry| {
            if entry == from {
                return None;
            }
            let line = self.graph.edge(entry).lane_end();
            let car = (self.queues[entry.0 as usize].iter())
                .map(|&id| self.get(id))
                .take_while(|car| car.motion.pos > line)
                .filter(|car| car.route.next() == Some(lane))
                .last()?;
            let carries_on =
                *carries_on.get_or_insert_with(|| self.graph.carries_on(road.from, road.segment));
            let merges = lanes::turning(self.graph, entry, lane) == lanes::Turning::Ahead
                && carries_on != Some(self.graph.edge(entry).segment);
            merges.then_some(car.motion)
        })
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
mod tests;

#[cfg(test)]
mod controls_tests;

#[cfg(test)]
mod country_tests;

#[cfg(test)]
mod signal_tests;

#[cfg(test)]
mod future_roundabout_tests;
