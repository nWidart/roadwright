//! Count a vehicle once while it is within earshot, even on a split road.
//! Keep the worst rolling minute for midnight mail. A day lasts four minutes.
use super::*;
use crate::save::{LoadError, Reader, Saved, saved};
use crate::vehicle::VehicleClass;
use crate::world::Traversal;
use std::collections::VecDeque;

#[cfg(test)]
mod tests;

// Empty boulevards stay below the complaint threshold. On any road,
// eight weighted passes are quiet. At eleven the street can prompt a letter.
const QUIET: f32 = 8.;
const COMPLAINT: f32 = 11.;
const EMPTY_FAST: f32 = 0.15;
// Even 20 cars reach the cap. Keep extra samples for the inspector.
const LIMIT: usize = 64;

#[derive(Clone, Copy, Default, Debug)]
struct Sample {
    halves: u32,
    trucks: u32,
}

impl Sample {
    fn add(&mut self, class: VehicleClass) {
        self.halves += match class {
            VehicleClass::Car => 2,
            VehicleClass::Van => 3,
            VehicleClass::Bus => 4,
            VehicleClass::Truck => {
                self.trucks += 1;
                8
            }
        };
    }

    fn weight(self) -> f32 {
        self.halves as f32 * 0.5
    }

    fn penalty(self) -> f32 {
        Self::penalty_for(self.weight())
    }

    fn penalty_for(weight: f32) -> f32 {
        ((weight - QUIET) * (2. * HEARD_ROAD) / (COMPLAINT - QUIET)).clamp(0., ROAD_NOISE)
    }
}

#[derive(Default, Debug)]
struct Record {
    events: Vec<(u64, VehicleClass)>,
    peak: Sample,
    road: Option<SegmentId>,
    freight: Option<(Entity, Entity)>,
    vehicle: Option<Entity>,
    path: Vec<EdgeId>,
    complaint: Option<Sample>,
}

impl Record {
    fn recent(&self, tick: u64) -> Sample {
        let mut sample = Sample::default();
        for &(_, class) in self
            .events
            .iter()
            .rev()
            .take_while(|(at, _)| tick.saturating_sub(*at) < ticks(60.))
        {
            sample.add(class);
        }
        sample
    }

    fn pass(&mut self, tick: u64, class: VehicleClass) -> Sample {
        self.events
            .retain(|(at, _)| tick.saturating_sub(*at) < ticks(60.));
        if self.events.len() >= LIMIT {
            self.events.remove(0);
        }
        self.events.push((tick, class));
        let sample = self.recent(tick);
        if sample.halves > self.peak.halves {
            self.peak = sample;
        }
        sample
    }
}

#[derive(Default, Debug)]
pub(super) struct Exposure {
    pub(super) fields: environment::Fields,
    homes: HashMap<Entity, Record>,
    // A load can reach its destination after an edit or a reload.
    waiting: HashMap<Entity, Vec<Entity>>,
    // Derived only for roads in use. Rebuild after a move, edit or load.
    nearby: HashMap<SegmentId, Vec<(Entity, Vec2)>>,
    roads: HashMap<SegmentId, VecDeque<Observed>>,
}

#[derive(Clone, Copy, Debug)]
struct Observed {
    tick: u64,
    previous: Option<SegmentId>,
    class: VehicleClass,
    travel: Traversal,
}

impl Observed {
    fn passes(&self, graph: &Graph, pos: Vec2) -> bool {
        if self.previous.is_some_and(|last| hears(graph, last, pos)) {
            return false;
        }
        let edge = graph.edge(self.travel.edge);
        let at = edge.path.nearest(pos).0;
        (self.travel.start..=self.travel.end).contains(&at)
    }
}

impl Exposure {
    pub(super) fn forget_vehicles(&mut self, freight: &logistics::Freight) {
        self.waiting.retain(|vehicle, homes| {
            if freight.active.contains_key(vehicle) {
                return true;
            }
            for home in homes {
                if let Some(r) = self.homes.get_mut(home)
                    && r.vehicle == Some(*vehicle)
                {
                    r.vehicle = None;
                }
            }
            false
        });
    }

    /// Keep a split street audible in previews. Copy only the part of
    /// each recent journey that actually ran along each new lane. The
    /// original record stays with the old road for undo.
    pub(super) fn hand_on_passes(&mut self, graph: &Graph, lanes: &BTreeMap<EdgeId, Vec<EdgeId>>) {
        let mut pieces: HashMap<SegmentId, VecDeque<Observed>> = HashMap::new();
        for (&old, replacements) in lanes {
            let lane = graph.edge(old);
            let Some(events) = self.roads.get(&lane.segment) else {
                continue;
            };
            for event in events.iter().filter(|e| e.travel.edge == old) {
                let mut previous = event.previous;
                for &edge in replacements {
                    let piece = graph.edge(edge);
                    let project = |at| piece.path.nearest(lane.path.point_at(at)).0;
                    let start = project(event.travel.start);
                    let end = project(event.travel.end);
                    if start >= end {
                        continue;
                    }
                    // Do not copy the same observations again on redo.
                    if !self.roads.contains_key(&piece.segment) {
                        let travel = Traversal {
                            edge,
                            start,
                            end,
                            ..event.travel
                        };
                        pieces
                            .entry(piece.segment)
                            .or_default()
                            .push_back(Observed {
                                travel,
                                previous,
                                ..*event
                            });
                    }
                    previous = Some(piece.segment);
                }
            }
        }
        for (id, mut events) in pieces {
            events.make_contiguous().sort_by_key(|e| e.tick);
            events.drain(..events.len().saturating_sub(LIMIT));
            self.roads.insert(id, events);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.nearby.clear();
    }

    pub(super) fn midnight(&mut self, tick: u64) {
        for record in self.homes.values_mut() {
            record.peak = record.recent(tick);
            if record.complaint.is_none() && record.peak.trucks == 0 {
                record.freight = None;
                record.path.clear();
                record.vehicle = None;
            }
        }
        self.roads
            .retain(|_, r| r.back().is_some_and(|event| tick - event.tick < ticks(60.)));
    }
}

impl Town {
    pub(super) fn observe_noise(&mut self, world: &World) {
        let graph = world.graph();
        let tick = world.tick();
        let noise = &mut self.exposure;
        for &(previous, road, class, travel) in &world.passes {
            let events = noise.roads.entry(road).or_default();
            if events.len() == LIMIT {
                events.pop_front();
            }
            events.push_back(Observed {
                tick,
                previous,
                class,
                travel,
            });
            let event = events.back().unwrap();
            let homes = noise.nearby.entry(road).or_insert_with(|| {
                self.entities
                    .query::<(Entity, &Building)>()
                    .iter()
                    .filter(|(_, b)| b.kind == Kind::Residential && hears(graph, road, b.pos))
                    .map(|(id, b)| (id, b.pos))
                    .collect()
            });
            for &(id, pos) in homes.iter() {
                if !event.passes(graph, pos)
                    || !self
                        .entities
                        .get::<&Building>(id)
                        .is_ok_and(|b| b.taken > 0)
                {
                    continue;
                }
                let r = noise.homes.entry(id).or_default();
                let sample = r.pass(tick, class);
                r.road = Some(road);
                if let Some(trip) = self.freight.active.get(&travel.vehicle)
                    && r.complaint.is_none()
                    && (r.peak.weight() < COMPLAINT || sample.weight() >= r.peak.weight())
                    && (class == VehicleClass::Truck || r.freight.is_none())
                {
                    let pair = (trip.from, trip.to);
                    if r.freight != Some(pair) {
                        r.path.clear();
                    }
                    r.freight = Some(pair);
                    if r.vehicle != Some(travel.vehicle) {
                        r.vehicle = Some(travel.vehicle);
                        noise.waiting.entry(travel.vehicle).or_default().push(id);
                    }
                }
            }
        }
        for a in world.arrivals() {
            for id in noise.waiting.remove(&a.vehicle).into_iter().flatten() {
                if let Some(r) = noise.homes.get_mut(&id)
                    && r.vehicle == Some(a.vehicle)
                {
                    r.vehicle = None;
                    if a.legs.len() <= 256 {
                        r.path = a.legs.iter().map(|l| l.edge).collect();
                    }
                }
            }
        }
    }

    pub(super) fn measured_road(&self, id: Entity, world: &World) -> Option<(SegmentId, f32)> {
        let graph = world.graph();
        let heard = self.entities.get::<&Heard>(id).ok()?;
        let fast = heard
            .0
            .iter()
            .copied()
            .filter(|&road| graph.segment_is_live(road))
            .map(|road| {
                (
                    road,
                    ROAD_NOISE * EMPTY_FAST * loudness(graph.segment(road)),
                )
            });
        let traffic = self.exposure.homes.get(&id).and_then(|r| {
            let b = self.building(id)?;
            let road = r
                .road
                .filter(|&s| graph.segment_is_live(s))
                .unwrap_or(b.door.segment);
            (b.taken > 0 && graph.segment_is_live(road))
                .then(|| (road, r.recent(world.tick()).penalty()))
        });
        fast.chain(traffic).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub(super) fn predicted_road(&self, world: &World, pos: Vec2) -> Option<(SegmentId, f32)> {
        let graph = world.graph();
        let mut sample = Sample::default();
        let mut loudest = None;
        let mut last = None;
        for s in graph.live_segments().filter(|&s| hears(graph, s, pos)) {
            let base = ROAD_NOISE * EMPTY_FAST * loudness(graph.segment(s));
            if loudest.is_none_or(|(_, cost)| base > cost) {
                loudest = Some((s, base));
            }
            if let Some(events) = self.exposure.roads.get(&s) {
                for event in events
                    .iter()
                    .rev()
                    .take_while(|e| world.tick() - e.tick < ticks(60.))
                {
                    if event.passes(graph, pos) {
                        sample.add(event.class);
                        last = Some(s);
                    }
                }
            }
        }
        loudest
            .into_iter()
            .chain(last.map(|s| (s, sample.penalty())))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Estimate noise on the stretches actually travelled in the last
    /// minute. Homes keep their own measurements across edits and saves.
    /// Draw neighbouring strips with max blending at their shared ends.
    pub fn environment_roads(&self, world: &World) -> Vec<f32> {
        let mut out = Vec::new();
        if !self.generated_play() {
            return out;
        }
        let graph = world.graph();
        let mut changes = Vec::new();
        for id in graph.live_segments() {
            let road = graph.segment(id);
            let path = &road.centre;
            let base = ROAD_NOISE * EMPTY_FAST * loudness(road);
            let radius = road.lanes().half_width() + ROAD_REACH;
            let mut strip = |strength: f32, points: &[Vec2]| {
                out.extend([strength, radius, points.len() as f32]);
                out.extend(points.iter().flat_map(|p| p.to_array()));
            };
            if base > 0. {
                strip(base, path.points());
            }
            let Some(events) = self.exposure.roads.get(&id) else {
                continue;
            };
            changes.clear();
            for event in events
                .iter()
                .rev()
                .take_while(|e| world.tick() - e.tick < ticks(60.))
            {
                let travel = &event.travel;
                let lane = graph.edge(travel.edge);
                let centre_at = |at| {
                    let t = lane.path.param_at(at);
                    path.distance_at_param(if lane.from == road.from { t } else { 1. - t })
                };
                let (a, b) = (centre_at(travel.start), centre_at(travel.end));
                let mut sample = Sample::default();
                sample.add(event.class);
                changes.extend([(a.min(b), sample.weight()), (a.max(b), -sample.weight())]);
            }
            // Sweep a bounded list of lane entries and exits. A driveway
            // halfway along a street must not light up its quiet end.
            changes.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            let (mut from, mut weight) = (0., 0.);
            for &(to, delta) in &changes {
                let strength = Sample::penalty_for(weight);
                if strength > base && to > from {
                    strip(strength, &path.stretch(from, to));
                }
                weight += delta;
                from = to;
            }
        }
        out
    }

    pub(super) fn noise_note(&self, home: Entity, tick: u64) -> String {
        let r = self.exposure.homes.get(&home);
        let sample = r.map_or(Sample::default(), |r| r.recent(tick));
        let trucks = if sample.trucks == 1 {
            "heavy truck"
        } else {
            "heavy trucks"
        };
        let capped = if r.is_some_and(|r| {
            r.events.len() == LIMIT && tick.saturating_sub(r.events[0].0) < ticks(60.)
        }) {
            "at least "
        } else {
            ""
        };
        format!(
            "Last minute · {capped}{} {trucks} · {capped}{:.1} weighted passes.",
            sample.trucks,
            sample.weight()
        )
    }

    pub(super) fn daily_noise(&self, home: Entity, world: &World) -> f32 {
        if !self.generated_play() {
            return self.road_noise(home, world);
        }
        self.exposure
            .homes
            .get(&home)
            .map_or(0., |r| r.peak.penalty())
    }
}

saved!(Sample { halves, trucks });
saved!(Record {
    events,
    peak,
    road,
    freight,
    vehicle,
    path,
    complaint
});

impl Saved for Exposure {
    fn write(&self, out: &mut Vec<u8>) {
        self.homes.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let mut exposure = Self {
            homes: Saved::read(from)?,
            ..Self::default()
        };
        for (&home, r) in &exposure.homes {
            if let Some(vehicle) = r.vehicle {
                exposure.waiting.entry(vehicle).or_default().push(home);
            }
        }
        Ok(exposure)
    }
}

impl Town {
    pub(crate) fn exposure_makes_sense(&self, world: &World) -> bool {
        let valid = |s: Sample| s.halves <= 8 * LIMIT as u32 && s.trucks <= s.halves / 8;
        self.exposure.homes.iter().all(|(&id, r)| {
            self.building(id)
                .is_some_and(|b| b.kind == Kind::Residential)
                && r.events.len() <= LIMIT
                && r.events.iter().all(|(at, _)| *at <= world.tick())
                && r.events.windows(2).all(|p| p[0].0 <= p[1].0)
                && valid(r.peak)
                && r.complaint.is_none_or(valid)
                && r.freight
                    .is_none_or(|(a, b)| self.building(a).is_some() && self.building(b).is_some())
                && r.vehicle.is_none_or(|v| {
                    self.freight
                        .active
                        .get(&v)
                        .is_some_and(|trip| Some((trip.from, trip.to)) == r.freight)
                })
                && r.path.len() <= 256
                && r.path
                    .iter()
                    .all(|e| (e.0 as usize) < world.graph().edge_count())
        })
    }

    pub(super) fn forget_noise(&mut self, id: Entity) {
        self.exposure.homes.remove(&id);
        let mut cancel = None;
        for (&home, r) in &mut self.exposure.homes {
            if r.freight.is_some_and(|(a, b)| a == id || b == id) {
                if r.complaint.is_some() {
                    cancel = Some(home);
                }
                r.freight = None;
                r.path.clear();
                r.vehicle = None;
                r.complaint = None;
            }
        }
        if let Some(home) = cancel {
            self.letters.retain(|l| {
                l.subject != letters::Subject::Noise
                    || !self
                        .entities
                        .get::<&Person>(l.writer)
                        .is_ok_and(|p| p.home == home)
            });
        }
    }

    /// Older letters arrive without a baseline. Start their first full quiet
    /// day at midnight, even if the player loaded just a tick before it.
    pub(super) fn start_noise_day(&mut self, home: Entity) -> bool {
        let record = self.exposure.homes.entry(home).or_default();
        if record.complaint.is_some() {
            return false;
        }
        record.complaint = Some(record.peak);
        true
    }

    pub(super) fn close_noise(&mut self, writer: Entity) {
        if let Ok(p) = self.entities.get::<&Person>(writer)
            && let Some(r) = self.exposure.homes.get_mut(&p.home)
        {
            r.complaint = None;
        }
    }

    pub(super) fn quiet_service(&self, world: &World, writer: Entity) -> bool {
        let Ok(person) = self.entities.get::<&Person>(writer) else {
            return false;
        };
        let Some(work) = person.work else {
            return false;
        };
        let connected = |a, b| {
            let Some((a, b)) = self.building(a).zip(self.building(b)) else {
                return false;
            };
            world.graph().segment_is_live(a.door.segment)
                && world.graph().segment_is_live(b.door.segment)
                && logistics::fast_way(world, a.door, b.door).is_some()
        };
        person.shift_on(day(world.tick()).saturating_sub(1)) == Some(true)
            && connected(person.home, work)
            && connected(work, person.home)
            && self.exposure.homes.get(&person.home).is_none_or(|r| {
                // Another mine may have filled the same order. Check actual
                // receipt at the buyer and keep the original route viable.
                r.freight.is_none_or(|(a, b)| {
                    let Some((supplier, buyer)) = self.building(a).zip(self.building(b)) else {
                        return false;
                    };
                    let Some(product) = supplier.model.spec().output else {
                        return false;
                    };
                    let order = logistics::Order::for_load(b, buyer.model, product);
                    let start = step_at(day(world.tick()) - 1, 0.);
                    self.freight
                        .inbound
                        .get(&order)
                        .is_some_and(|h| h.last_tick > start)
                        && connected(a, b)
                })
            })
    }

    pub(super) fn noise_help(&self, home: Entity, tick: u64) -> String {
        let mut note = self.noise_note(home, tick);
        if let Some(r) = self.exposure.homes.get(&home) {
            if let Some(peak) = r.complaint.filter(|peak| peak.weight() >= COMPLAINT) {
                note += &format!(" Reported peak · {:.1} weighted passes.", peak.weight());
            }
            if let Some((a, b)) = r.freight
                && let Some((a, b)) = self.building(a).zip(self.building(b))
            {
                note += &format!(
                    " Observed freight from {} to {}. Keep the buyer supplied.",
                    a.model.spec().name,
                    b.model.spec().name
                );
            }
        }
        note + " I need a full quiet day, an on-time shift and a way home."
    }

    /// Only show completed freight journeys whose lanes still connect.
    pub fn noise_route(&self, graph: &Graph, writer: Entity) -> Option<Vec<Vec2>> {
        if !self.generated_play() {
            return None;
        }
        if !self
            .letters
            .iter()
            .any(|l| l.writer == writer && l.subject == letters::Subject::Noise)
        {
            return None;
        }
        let home = self.entities.get::<&Person>(writer).ok()?.home;
        let r = self.exposure.homes.get(&home)?;
        r.complaint?;
        let (a, b) = r.freight?;
        let (a, b) = self.building(a).zip(self.building(b))?;
        let way = way_along(graph, a.door, b.door, &r.path)?;
        let mut line = vec![a.pos];
        line.extend(way.line(graph));
        line.push(b.pos);
        Some(line)
    }
}
