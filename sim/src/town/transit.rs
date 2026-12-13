//! A line runs out and back along the same list of stops. Each leg uses
//! the normal lanes and turns. A bus pulls off the road to board riders.
use super::*;
use crate::route::Door;
use crate::vehicle::VehicleClass;

mod service;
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
    way_between(graph, from, to, |id| {
        let lane = graph.edge(id);
        lane.length / lane.speed_limit
    })
    .map(|(way, _)| way)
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
                    "No route from stop {} to {}. Check one-way roads and turns.",
                    a + 1,
                    b + 1
                )
            })
        })
        .collect()
}

fn check_stops(graph: &Graph, points: &[Vec2]) -> Result<Vec<Vec2>, String> {
    let mut stops = Vec::new();
    if points.len() > MAX_STOPS {
        return Err(format!("A line can have up to {MAX_STOPS} stops."));
    }
    for &p in points {
        let (at, _) = snap(graph, p, 5.).ok_or("Choose a street at ground level.")?;
        if stops.iter().any(|q: &Vec2| q.distance(at) < 24.) {
            return Err("Place stops at least 24 m apart.".into());
        }
        stops.push(at);
    }
    Ok(stops)
}

impl Line {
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
        snap(graph, pos, reach.clamp(1., 35.)).map(|s| s.0)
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
        if !Line::settings_ok(fleet, interval) {
            return Err("Choose a fleet and frequency.".into());
        }
        let stops = check_stops(world.graph(), &points)?;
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
            self.lines.push(Line {
                id,
                stops: stops.clone(),
                buses: vec![],
                interval,
                next: 0,
                boarded: 0,
                completed: 0,
                missed: 0,
            });
            self.lines.len() - 1
        } else {
            self.lines
                .iter()
                .position(|l| l.id == id)
                .ok_or("Line no longer exists.")?
        };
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
        line.stops = stops;
        if interval != line.interval || keep == 0 {
            line.next = world.tick();
        }
        line.interval = interval;
        line.buses.resize(fleet, Bus::parked(world.tick()));
        Ok(line.id)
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
            if suspended == broken {
                continue;
            }
            let fleet = line.buses.len();
            self.retire(world, index, 0);
            let line = &mut self.lines[index];
            line.next = world.tick();
            let ready = if broken { u64::MAX } else { world.tick() };
            line.buses.resize(fleet, Bus::parked(ready));
        }
    }

    fn retire(&mut self, world: &mut World, index: usize, keep: usize) {
        let line = &mut self.lines[index];
        for bus in line.buses.drain(keep..) {
            if let Some(vehicle) = bus.vehicle {
                world.retire_bus(vehicle);
            }
        }
        let id = line.id;
        self.interrupt(world, |r| {
            r.line == id && (keep == 0 || r.bus.is_some_and(|b| b >= keep))
        });
    }

    pub(crate) fn transit_makes_sense(&self, world: &World) -> bool {
        let mut ids = BTreeSet::new();
        let mut vehicles = BTreeSet::new();
        for line in &self.lines {
            if line.id == 0
                || !ids.insert(line.id)
                || !Line::settings_ok(line.buses.len(), line.interval)
                || !(2..=MAX_STOPS).contains(&line.stops.len())
                || line.stops.iter().any(|p| !p.is_finite())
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
                    && r.start < line.stops.len()
                    && r.end < line.stops.len()
                    && r.start != r.end
                    && r.bus.is_none_or(|i| i < line.buses.len())
                    && r.alone.is_finite()
                    && r.alone > 0.
            })
        })
    }
}
