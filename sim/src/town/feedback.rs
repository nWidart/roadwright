//! Observations for the current play session. None affect driving or rewards.
use super::{DAY, Town, clock, day, is_new, ticks, time};
use crate::graph::{EdgeId, Graph, SegmentId};
use crate::vehicle::{Motion, Route, VehicleClass};
use crate::world::World;
use hecs::Entity;
use std::collections::{BTreeMap, BTreeSet};

type Journey = (Entity, Entity, Entity);
#[derive(Clone, Copy)]
struct Observation {
    home: Entity,
    job: Entity,
    seconds: f32,
    tick: u64,
    used: bool,
}

type Turn = (EdgeId, EdgeId);

#[derive(Default, Clone, Copy, serde::Serialize)]
pub struct Comparison {
    pub matched: u32,
    pub before: f32,
    pub after: f32,
    pub faster: u32,
    pub slower: u32,
    pub missing: usize,
    pub new: usize,
    pub unmatched: usize,
    pub used: u32,
    pub used_faster: u32,
}

#[derive(Clone, serde::Serialize)]
pub struct Peak {
    pub node: Option<u32>,
    pub x: f32,
    pub y: f32,
    pub day: u32,
    pub time: String,
    pub approach: &'static str,
    pub exit: &'static str,
    pub lane: u8,
    pub queue: u32,
    pub samples: u32,
}

#[derive(Default, Clone, Copy)]
struct Reading {
    samples: u32,
    queue: u32,
    tick: u64,
    location: [f32; 2],
    approach: &'static str,
    exit: &'static str,
}

fn bearing(delta: glam::Vec2) -> &'static str {
    if delta.x.abs() > delta.y.abs() {
        if delta.x > 0. { "east" } else { "west" }
    } else if delta.y > 0. {
        "south"
    } else {
        "north"
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Passes {
    pub freight: u32,
    pub buses: u32,
}

#[derive(Default, Clone)]
pub(super) struct Feedback {
    // Keep the endpoints as they were when the worker arrived, even after a job change.
    pub(super) arrivals: std::collections::VecDeque<(u64, glam::Vec2, glam::Vec2)>,
    pub(super) work: BTreeMap<Entity, super::commute::Journey>,
    latest: BTreeMap<Entity, Observation>,
    baseline: BTreeMap<Entity, Observation>,
    after: BTreeMap<Entity, Observation>,
    result: std::sync::OnceLock<Option<Comparison>>,
    roads: BTreeSet<SegmentId>,
    edited: Option<u64>,
    /// Goes up with every edit that starts or widens a comparison.
    pub(super) edits: u32,
    passes: BTreeMap<SegmentId, Passes>,
    turns: BTreeMap<Turn, Reading>,
    last: Option<(Turn, Reading)>,
    original: Option<(Turn, Reading)>,
    loads: u32,
    pub(super) delivered: u32,
}

impl Feedback {
    pub(super) fn edit(&mut self, tick: u64, roads: &[SegmentId], continuation: bool) {
        self.edits += 1;
        self.result.take();
        let related = self
            .edited
            .is_some_and(|at| tick.saturating_sub(at) <= ticks(20.))
            && self.after.is_empty()
            && (continuation || roads.iter().any(|road| self.includes(*road)));
        if !related {
            self.baseline.clone_from(&self.latest);
            self.after.clear();
            self.roads.clear();
            // Keep the rush shown on the daily card across midnight.
            self.original = self.last.or_else(|| self.busiest());
            self.turns.clear();
        }
        self.edited = Some(tick);
        self.roads.extend(roads);
    }

    pub(super) fn includes(&self, road: SegmentId) -> bool {
        self.roads.contains(&road)
    }

    pub(super) fn finish(&mut self, key: Journey, seconds: f32, tick: u64, used: bool) {
        let (id, home, job) = key;
        let trip = Observation {
            home,
            job,
            seconds,
            tick,
            used,
        };
        self.latest.insert(id, trip);
        if self.edited.is_some() {
            self.result.take();
            self.after.insert(id, trip);
        }
    }

    pub(super) fn result(&self) -> Option<Comparison> {
        *self.result.get_or_init(|| self.measure())
    }

    pub(super) fn forget(&mut self, id: Entity, relocated: bool) {
        self.result.take();
        self.latest.remove(&id);
        self.work.remove(&id);
        self.after.remove(&id);
        // A new door can keep the same building handle.
        if relocated {
            self.baseline.remove(&id);
        }
    }

    fn measure(&self) -> Option<Comparison> {
        self.edited?;
        if self.baseline.is_empty() {
            return None;
        }
        let mut r = Comparison {
            missing: self.baseline.len(),
            ..Default::default()
        };
        for (id, trip) in &self.after {
            let (seconds, used) = (trip.seconds, trip.used);
            if let Some(old) = self.baseline.get(id) {
                if (old.home, old.job) != (trip.home, trip.job) {
                    r.unmatched += 1;
                    continue;
                }
                let was = old.seconds;
                r.matched += 1;
                r.missing -= 1;
                r.faster += u32::from(seconds < was);
                r.slower += u32::from(seconds > was);
                r.before += was;
                r.after += seconds;
                r.used += u32::from(used);
                r.used_faster += u32::from(used && seconds < was);
            } else {
                r.new += 1;
            }
        }
        if r.matched > 0 {
            r.before /= r.matched as f32;
            r.after /= r.matched as f32;
        }
        Some(r)
    }

    pub(super) fn pass(
        &mut self,
        built: &[(Vec<SegmentId>, u64)],
        previous: Option<SegmentId>,
        road: SegmentId,
        class: VehicleClass,
        tick: u64,
    ) {
        if class == VehicleClass::Car {
            return;
        }
        for (pieces, at) in built {
            if !is_new(*at, tick)
                || !pieces.contains(&road)
                || previous.is_some_and(|p| pieces.contains(&p))
            {
                continue;
            }
            let count = self.passes.entry(pieces[0]).or_default();
            if class == VehicleClass::Bus {
                count.buses += 1;
            } else {
                count.freight += 1;
            }
        }
    }

    pub(super) fn passes(&self, road: SegmentId) -> Passes {
        self.passes.get(&road).copied().unwrap_or_default()
    }

    pub(super) fn queue(
        &mut self,
        graph: &Graph,
        entry: EdgeId,
        exit: EdgeId,
        count: u32,
        tick: u64,
    ) {
        let row = self.turns.entry((entry, exit)).or_default();
        row.samples += 1;
        if count > row.queue {
            let at = graph.node(graph.edge(entry).to).pos;
            row.location = at.to_array();
            row.approach = bearing(graph.node(graph.edge(entry).from).pos - at);
            row.exit = bearing(graph.node(graph.edge(exit).to).pos - at);
            row.tick = tick;
            row.queue = count;
        }
    }

    fn busiest(&self) -> Option<(Turn, Reading)> {
        self.turns
            .iter()
            .filter(|(_, r)| r.samples >= 2)
            .max_by_key(|(_, r)| (r.queue, r.samples))
            .map(|(&k, &v)| (k, v))
    }

    fn describe(graph: &Graph, ((entry, exit), r): (Turn, Reading)) -> Peak {
        let lane = graph.edge(entry);
        let live = graph.edge_is_live(entry)
            && graph.edge_is_live(exit)
            && graph.node(lane.to).pos.to_array() == r.location
            && graph.is_junction(lane.to)
            && graph.turn(entry, exit).is_some();
        Peak {
            node: live.then_some(lane.to.0),
            x: r.location[0],
            y: r.location[1],
            day: day(r.tick),
            time: time(clock(r.tick)),
            approach: r.approach,
            exit: r.exit,
            lane: lane.lane + 1,
            queue: r.queue,
            samples: r.samples,
        }
    }

    pub(super) fn peak(&self, graph: &Graph) -> Option<Peak> {
        self.last.map(|reading| Self::describe(graph, reading))
    }

    pub(super) fn midnight(&mut self) {
        self.last = self.busiest();
        self.turns.clear();
        self.delivered = std::mem::take(&mut self.loads);
    }

    pub(super) fn observe(&mut self, world: &World, built: &[(Vec<SegmentId>, u64)], loads: u32) {
        let tick = world.tick();
        self.loads += loads;
        if built.last().is_some_and(|&(_, at)| is_new(at, tick)) {
            for &(from, to, class, _) in &world.passes {
                self.pass(built, from, to, class, tick);
            }
        }
        if tick.is_multiple_of(ticks(1.)) {
            let graph = world.graph();
            let mut queues = BTreeMap::new();
            for (route, motion) in world.entities().query::<(&Route, &Motion)>().iter() {
                if motion.speed < 1.
                    && let Some(exit) = route.next()
                    && graph.is_junction(graph.edge(route.edge()).to)
                {
                    *queues.entry((route.edge(), exit)).or_default() += 1;
                }
            }
            for ((entry, exit), count) in queues {
                if count >= 2 {
                    self.queue(graph, entry, exit, count, tick);
                }
            }
        }
        if day(tick) != day(tick - 1) {
            self.midnight();
            self.result.take();
            self.after.retain(|_, trip| tick - trip.tick <= ticks(DAY));
            self.passes.retain(|road, _| {
                built
                    .iter()
                    .any(|(pieces, at)| is_new(*at, tick) && pieces.first() == Some(road))
            });
        }
    }
}

impl Town {
    pub fn compare_roads(&mut self, tick: u64, roads: &[SegmentId]) {
        if self.generated_play() {
            self.feedback.edit(tick, roads, false);
        }
    }

    pub fn repair(&self) -> Option<Comparison> {
        self.feedback.result()
    }
    pub fn rush(&self, graph: &Graph) -> Option<Peak> {
        self.feedback.peak(graph)
    }
    pub fn original_rush(&self, graph: &Graph) -> Option<Peak> {
        self.feedback.original.map(|p| Feedback::describe(graph, p))
    }
    /// Goes up with every road edit of this visit that commutes are compared
    /// across, and with nothing else. A comparison without matches does
    /// not say whether the edit is new: the people it matched may be gone.
    pub fn road_edits(&self) -> u32 {
        self.feedback.edits
    }
    pub fn recent_repair(&self, tick: u64) -> bool {
        self.feedback
            .edited
            .is_some_and(|at| tick.saturating_sub(at) <= ticks(3. * DAY))
    }
    /// The ledger survives a reload. Each completed delivery pays the same
    /// amount, including deliveries to buildings that have since been removed.
    pub(crate) fn restore_loads(&mut self, world: &World) {
        let accounts = &world.budget().accounts;
        let payment = crate::budget::FOR_EACH_LOAD as u32;
        self.feedback.loads = accounts.today.deliveries / payment;
        self.feedback.delivered = accounts.last.map_or(0, |day| day.deliveries / payment);
    }

    pub fn last_loads(&self) -> u32 {
        self.feedback.delivered
    }

    #[cfg(feature = "replay")]
    pub fn replay_baseline(&mut self, source: &Town, tick: u64) {
        self.feedback.latest.clone_from(&source.feedback.latest);
        self.feedback.last = source.feedback.last;
        self.feedback.edit(tick, &[], false);
    }
}
