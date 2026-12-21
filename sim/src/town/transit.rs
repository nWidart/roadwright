//! A line runs out and back along the same list of stops. Each leg uses
//! the available turns and favours bus lanes. A bus pulls off the road to board riders.
use super::*;
use crate::route::Door;
use crate::vehicle::VehicleClass;

mod analytics;
mod arrivals;
mod demand;
mod economy;
pub(super) use economy::Fleet;
mod preview;
mod schedule;
mod service;
mod stops;
use analytics::{DriveInstead, History};
pub(super) use stops::Station;
#[cfg(test)]
mod tests;
mod view;

const REACH: f32 = 100.;
const SEATS: usize = 16;
const DWELL: f32 = 2.;
const MAX_STOPS: usize = 16;

#[derive(Clone, Debug)]
pub(super) struct Line {
    pub id: u32,
    pub stops: Vec<Vec2>,
    pub buses: Vec<Bus>,
    pub interval: u32,
    pub next: u64,
    pub boarded: u32,
    pub completed: u32,
    pub missed: u32,
    pub settings: LineSettings,
    pub history: History,
    pub schedule: schedule::Schedule,
}

#[derive(Clone, Debug, Default)]
pub(super) struct LineSettings {
    pub name: String,
    pub colour: Option<u8>,
    pub paused: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Bus {
    // Index in the round trip, e.g. 0,1,2,1. While moving, the stop just left.
    pub leg: usize,
    pub vehicle: Option<Entity>,
    pub ready: u64,
}

/// A trip includes the walks to and from the bus, and a place in the queue.
#[derive(Clone, Copy, Debug)]
pub struct Ride {
    pub(super) line: u32,
    pub(super) bus: Option<usize>,
    pub(super) from: Entity,
    pub(super) to: Entity,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) started: u64,
    pub(super) ready: u64,
    pub(super) leaving_stop: bool,
    pub(super) alone: f32,
    pub(super) transfer: Transfer,
    pub(super) drive_instead: DriveInstead,
    pub(super) reference: Option<f32>,
    // Keep the purpose even if the rider changes jobs during the trip.
    pub(super) shopping: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Transfer {
    Direct,
    Change {
        line: u32,
        start: usize,
        end: usize,
        wait: u64,
    },
    Onward,
}

impl Ride {
    fn needs(&self, id: u32) -> bool {
        self.line == id || matches!(self.transfer, Transfer::Change {line, ..} if line == id)
    }
}

impl Bus {
    fn parked(ready: u64) -> Self {
        Self {
            leg: 0,
            ready,
            vehicle: None,
        }
    }
}

fn leg_time(world: &World, way: &Way) -> f32 {
    way.time(world.graph(), |edge| logistics::live_lane_cost(world, edge))
        / VehicleClass::Bus.speed_factor()
        + DWELL
}

fn stop(leg: usize, n: usize) -> usize {
    let last = n - 1;
    last - (leg % (2 * last)).abs_diff(last)
}

fn snap(graph: &Graph, pos: Vec2, reach: f32) -> Option<(Vec2, Door)> {
    if !pos.is_finite() {
        return None;
    }
    let (segment, along) = graph.nearest_segment(pos, reach)?;
    if sites::access_problem(graph, segment).is_some() {
        return None;
    }
    let road = &graph.segment(segment).centre;
    let at = road.point_at(along);
    Some((at, Door { segment, along }))
}

fn leg_way(graph: &Graph, a: Vec2, b: Vec2) -> Option<Way> {
    let (_, from) = snap(graph, a, 5.)?;
    let (_, to) = snap(graph, b, 5.)?;
    crate::route::bus_way(graph, from, to)
}

fn legs(graph: &Graph, stops: &[Vec2]) -> Result<Vec<Way>, String> {
    let n = stops.len();
    if !(2..=MAX_STOPS).contains(&n) {
        return Err(format!("Choose 2 to {MAX_STOPS} stops."));
    }
    (0..2 * (n - 1))
        .map(|leg| {
            let (a, b) = (stop(leg, n), stop(leg + 1, n));
            leg_way(graph, stops[a], stops[b]).ok_or_else(|| {
                format!(
                    "No route from stop {} to {}. Check for gaps, one-way roads and blocked turns.",
                    a + 1,
                    b + 1
                )
            })
        })
        .collect()
}

fn check_stops(graph: &Graph, points: &[Vec2], stations: &[Station]) -> Result<Vec<Vec2>, String> {
    let mut stops = Vec::new();
    if points.len() > MAX_STOPS {
        return Err(format!("A line can have up to {MAX_STOPS} stops."));
    }
    for &p in points {
        let (at, _) = snap(graph, p, 5.).ok_or("Choose a street at ground level.")?;
        // Re-projecting a stop on a bend can change the last bits of its coordinates.
        let at = if stations.iter().any(|s| s.pos == p) {
            p
        } else {
            at
        };
        if stops.iter().any(|q: &Vec2| q.distance(at) < 24.) {
            return Err("Place stops at least 24 m apart.".into());
        }
        stops.push(at);
    }
    Ok(stops)
}

fn clean_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(32)
        .collect()
}

impl Line {
    pub(super) fn name(&self) -> String {
        if self.settings.name.is_empty() {
            format!("Line {}", self.id)
        } else {
            self.settings.name.clone()
        }
    }

    fn withdraw(&mut self, world: &mut World, keep: usize) {
        for bus in self.buses.drain(keep..) {
            if let Some(vehicle) = bus.vehicle {
                world.retire_bus(vehicle);
            }
        }
    }

    fn settings_ok(fleet: usize, interval: u32) -> bool {
        (1..=6).contains(&fleet) && matches!(interval, 5 | 10 | 20 | 40)
    }

    fn leg(&self, bus: &Bus) -> (usize, usize) {
        (
            stop(bus.leg, self.stops.len()),
            stop(bus.leg + 1, self.stops.len()),
        )
    }
}

impl Town {
    pub fn bus_stop(&self, graph: &Graph, pos: Vec2, reach: f32) -> Option<Vec2> {
        // A click on a wide road can be farther from the middle than the
        // pointer reach. Keep the tighter snap for looking up saved stops.
        let reach = reach.clamp(1., 35.);
        let width = f32::from(crate::graph::MOST_LANES) * LANE_WIDTH;
        let (at, door) = snap(graph, pos, reach.max(width))?;
        let road = graph.segment(door.segment);
        let (right, left) = road.lanes().kerbs();
        let side = (pos - at).dot(road.centre.direction_at(door.along).perp());
        let kerb = if side >= 0. { right } else { left };
        (pos.distance(at) <= reach.max(kerb)).then_some(at)
    }

    /// Validate the whole replacement before touching a working line.
    pub fn set_line(
        &mut self,
        world: &mut World,
        id: u32,
        points: Vec<Vec2>,
        fleet: usize,
        interval: u32,
    ) -> Result<u32, String> {
        let n = u8::try_from(fleet).map_err(|_| "Choose up to six buses.")?;
        self.set_service(world, id, points, vec![[0, n]], interval)
    }

    pub fn set_service(
        &mut self,
        world: &mut World,
        id: u32,
        points: Vec<Vec2>,
        periods: Vec<[u8; 2]>,
        interval: u32,
    ) -> Result<u32, String> {
        let fleet = periods.iter().map(|p| p[1] as usize).max().unwrap_or(0);
        let mut schedule = schedule::Schedule::default();
        if periods != [[0, fleet as u8]] {
            if periods.is_empty() {
                return Err("Choose a schedule.".into());
            }
            schedule.periods = periods;
        }
        if !schedule.valid(fleet, world.tick()) {
            return Err("Use three to five periods in hour order.".into());
        }
        if !Line::settings_ok(fleet, interval) {
            return Err("Choose a fleet and frequency.".into());
        }
        let stops = check_stops(world.graph(), &points, &self.stations)?;
        legs(world.graph(), &stops)?;
        let index = if id == 0 {
            let id = self
                .lines
                .iter()
                .map(|l| l.id)
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("No more line numbers.")?;
            self.acquire(world, fleet)?;
            self.lines.push(Line {
                id,
                stops: stops.clone(),
                buses: vec![],
                interval,
                next: 0,
                boarded: 0,
                completed: 0,
                missed: 0,
                settings: LineSettings::default(),
                history: History::new(world.tick()),
                schedule: Default::default(),
            });
            self.lines.len() - 1
        } else {
            let index = self
                .lines
                .iter()
                .position(|l| l.id == id)
                .ok_or("Line no longer exists.")?;
            let old = &self.lines[index];
            if old.stops == stops && fleet < old.buses.len()
                && self.entities.query::<&Person>().iter().any(|p|
                    matches!(p.place, Place::Bus(r) if r.line == id && r.bus.is_some_and(|i| i >= fleet)))
            {
                return Err("Wait for the buses being released to empty.".into());
            }
            if !old.settings.paused {
                self.acquire(world, fleet.saturating_sub(old.buses.len()))?;
            }
            index
        };
        for &pos in &stops {
            Station::register(&mut self.stations, pos);
        }
        let line = &self.lines[index];
        let keep = if line.stops == stops {
            fleet.min(line.buses.len())
        } else {
            0
        };
        if keep < line.buses.len() {
            self.retire(world, index, keep);
        }
        let line = &mut self.lines[index];
        if line.stops != stops {
            line.history.reroute(&line.stops, &stops);
        }
        line.stops = stops;
        if keep == 0 {
            line.next = world.tick();
        } else {
            schedule.last_departure = line.schedule.last_departure;
        }
        line.schedule = schedule;
        line.interval = interval;
        line.buses.resize(fleet, Bus::parked(world.tick()));
        line.respace(world);
        Ok(line.id)
    }

    /// Changing a label must leave buses, queues and trip counts intact.
    pub fn label_line(&mut self, id: u32, name: &str, colour: u8) -> bool {
        let Some(line) = self.lines.iter_mut().find(|line| line.id == id) else {
            return false;
        };
        line.settings.name = clean_name(name);
        line.settings.colour = Some(colour);
        true
    }

    pub fn pause_line(&mut self, world: &mut World, id: u32, paused: bool) -> bool {
        let Some(index) = self.lines.iter().position(|line| line.id == id) else {
            return false;
        };
        if self.lines[index].settings.paused != paused {
            if !paused && self.acquire(world, self.lines[index].buses.len()).is_err() {
                return false;
            }
            self.lines[index].history.unfunded = false;
            self.lines[index].settings.paused = paused;
            let broken = self.lines[index].buses[0].ready == u64::MAX;
            self.restart_line(world, index, broken);
        }
        true
    }

    pub fn remove_line(&mut self, world: &mut World, id: u32) -> bool {
        let Some(index) = self.lines.iter().position(|l| l.id == id) else {
            return false;
        };
        self.retire(world, index, 0);
        self.lines.remove(index);
        true
    }

    // A cut street suspends the whole route, including riders between stops.
    // Keep its timetable and restart at stop 1 as soon as both ways work.
    pub(super) fn check_lines(&mut self, world: &mut World) {
        for index in 0..self.lines.len() {
            let line = &self.lines[index];
            let suspended = line.buses[0].ready == u64::MAX;
            let broken = legs(world.graph(), &line.stops).is_err();
            if suspended != broken {
                self.restart_line(world, index, broken);
            }
        }
    }

    fn restart_line(&mut self, world: &mut World, index: usize, broken: bool) {
        let line = &mut self.lines[index];
        let id = line.id;
        let fleet = line.buses.len();
        line.withdraw(world, 0);
        line.schedule.last_departure = None;
        line.next = world.tick();
        let ready = if broken { u64::MAX } else { world.tick() };
        line.buses.resize(fleet, Bus::parked(ready));
        // The stops still exist, so riders who got off can finish on foot.
        self.interrupt(world, |r| r.needs(id) && !r.leaving_stop);
    }

    fn retire(&mut self, world: &mut World, index: usize, keep: usize) {
        let line = &mut self.lines[index];
        line.withdraw(world, keep);
        let id = line.id;
        self.interrupt(world, |r| {
            (keep == 0 && r.needs(id)) || (r.line == id && r.bus.is_some_and(|b| b >= keep))
        });
    }

    pub(crate) fn transit_makes_sense(&self, world: &World) -> bool {
        if self.bus_starts.iter().any(|(&id, s)| {
            s.started > world.tick()
                || self.building(s.from).is_none()
                || self.building(s.to).is_none()
                || !self.entities.get::<&Person>(id).is_ok_and(|p| {
                    p.commutes((s.from, s.to))
                        && match &p.place {
                            Place::At(at) => {
                                *at == s.from && p.held.is_some_and(|(to, _)| to == s.to)
                            }
                            Place::Driving(d) => (d.from, d.to) == (s.from, s.to),
                            Place::Walking { from, to, started } => {
                                (*from, *to) == (s.from, s.to)
                                    && s.started <= *started
                                    && *started <= world.tick()
                            }
                            Place::Bus(_) => false,
                        }
                })
        }) {
            return false;
        }
        if !self.fleet_valid(world.tick()) {
            return false;
        }
        let mut previous = 0;
        for (i, stop) in self.stations.iter().enumerate() {
            if stop.id <= previous
                || stop.id == u32::MAX
                || !stop.pos.is_finite()
                || self.stations[..i].iter().any(|s| s.pos == stop.pos)
            {
                return false;
            }
            previous = stop.id;
        }
        let mut ids = BTreeSet::new();
        let mut vehicles = BTreeSet::new();
        for line in &self.lines {
            if line.id == 0
                || !line.schedule.valid(line.buses.len(), world.tick())
                || !line.history.valid(world.tick(), line.stops.len())
                || !ids.insert(line.id)
                || !Line::settings_ok(line.buses.len(), line.interval)
                || !(2..=MAX_STOPS).contains(&line.stops.len())
                || line
                    .stops
                    .iter()
                    .any(|p| !self.stations.iter().any(|s| s.pos == *p))
                || line.buses.iter().any(|bus| {
                    bus.leg >= 2 * (line.stops.len() - 1)
                        || bus.vehicle.is_some_and(|v| {
                            !vehicles.insert(v)
                                || !world
                                    .entities()
                                    .get::<&crate::vehicle::Motion>(v)
                                    .is_ok_and(|m| m.class == VehicleClass::Bus)
                        })
                })
            {
                return false;
            }
        }
        self.entities.query::<&Person>().iter().all(|p| {
            let Place::Bus(r) = p.place else { return true };
            self.lines.iter().any(|line| {
                line.id == r.line
                    && r.started <= world.tick()
                    && r.start < line.stops.len()
                    && r.end < line.stops.len()
                    && r.start != r.end
                    && r.bus.is_none_or(|i| i < line.buses.len())
                    && r.alone.is_finite()
                    && r.alone > 0.
                    && match r.transfer {
                        Transfer::Change {
                            line: next,
                            start,
                            end,
                            wait,
                        } => {
                            !r.leaving_stop
                                && next != r.line
                                && start != end
                                && (ticks(24.)..=ticks(110.)).contains(&wait)
                                && self.lines.iter().any(|l| {
                                    l.id == next
                                        && !l.settings.paused
                                        && end < l.stops.len()
                                        && l.stops.get(start) == Some(&line.stops[r.end])
                                })
                        }
                        _ => true,
                    }
            })
        })
    }
}
