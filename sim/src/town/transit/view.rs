use super::service::nearby;
use super::*;
use serde_json::{Value, json};

fn bus_position(world: &World, vehicle: Entity) -> Option<Vec2> {
    let route = world
        .entities()
        .get::<&crate::vehicle::Route>(vehicle)
        .ok()?;
    let motion = world
        .entities()
        .get::<&crate::vehicle::Motion>(vehicle)
        .ok()?;
    Some(world.place(&route, &motion).0)
}

impl Town {
    pub(in crate::town) fn rider_position(&self, world: &World, r: &Ride) -> Option<Vec2> {
        let line = self.lines.iter().find(|line| line.id == r.line)?;
        if let Some(i) = r.bus {
            let bus = line.buses.get(i)?;
            if let Some(id) = bus.vehicle {
                return bus_position(world, id);
            }
            return Some(line.stops[line.leg(bus).0]);
        }
        Some(line.stops[if r.leaving_stop { r.end } else { r.start }])
    }

    pub fn bus_note(&self, vehicle: Entity) -> Option<String> {
        for line in &self.lines {
            let Some(i) = line.buses.iter().position(|b| b.vehicle == Some(vehicle)) else {
                continue;
            };
            let next = line.leg(&line.buses[i]).1 + 1;
            let mut riders = Vec::new();
            for p in self.entities.query::<&Person>().iter() {
                if let Place::Bus(r) = p.place
                    && r.line == line.id
                    && r.bus == Some(i)
                {
                    let change = match r.transfer {
                        Transfer::Change { line, .. } => self
                            .lines
                            .iter()
                            .find(|l| l.id == line)
                            .map(|l| format!(" → {}", l.name()))
                            .unwrap_or_default(),
                        _ => String::new(),
                    };
                    riders.push(format!("{} · Stop {}{change}", p.name(), r.end + 1));
                }
            }
            let mut note = format!(
                "{} · Bus {}\n{} of {SEATS} seats · Next stop {next}",
                line.name(),
                i + 1,
                riders.len()
            );
            for rider in riders {
                note.push('\n');
                note.push_str(&rider);
            }
            return Some(note);
        }
        None
    }

    /// The exact route used by the vehicles and the households it can serve.
    pub fn bus_plan(&self, world: &World, stops: &[Vec2], editing: u32) -> Value {
        let graph = world.graph();
        let mut paths = Vec::new();
        let mut seconds = 0.;
        let mut times = vec![0.];
        // Preview the exact same points that saving this draft would assign.
        let checked = check_stops(graph, stops, &self.stations);
        let stops = checked.as_deref().unwrap_or(stops);
        let mut problem = checked.as_ref().err().cloned();
        if problem.is_none() && stops.len() >= 2 {
            match legs(graph, stops) {
                Ok(ways) => {
                    for way in ways {
                        seconds += leg_time(world, &way);
                        if times.len() < stops.len() {
                            times.push(seconds);
                        }
                        paths.push(
                            way.line(graph)
                                .into_iter()
                                .map(|p| p.to_array())
                                .collect::<Vec<_>>(),
                        );
                    }
                }
                Err(e) => problem = Some(e),
            }
        }
        let mut residents = vec![0u32; stops.len()];
        let mut jobs = residents.clone();
        let mut demand = 0;
        let mut connections = 0;
        // A draft replaces the old service. Never connect it to itself.
        let links: Vec<_> = self
            .lines
            .iter()
            .filter(|l| l.id != editing && !l.settings.paused && l.buses[0].ready != u64::MAX)
            .flat_map(|l| {
                stops.iter().enumerate().filter_map(move |(i, p)| {
                    l.stops.iter().position(|q| p == q).map(|j| (i, l, j))
                })
            })
            .collect();
        for person in self.entities.query::<&Person>().iter() {
            let home = self.building(person.home).map(|b| b.pos);
            let work = person.work.and_then(|id| self.building(id)).map(|b| b.pos);
            let a = home.and_then(|p| nearby(stops, p));
            let b = work.and_then(|p| nearby(stops, p));
            if let Some(i) = a {
                residents[i] += 1;
            }
            if let Some(i) = b {
                jobs[i] += 1;
            }
            if a.is_some() && b.is_some() && a != b {
                demand += 1;
            } else if problem.is_none()
                && stops.len() >= 2
                && links.iter().any(|&(i, l, j)| {
                    let connects = |here: Option<usize>, there: Option<Vec2>| {
                        here.is_some_and(|k| k != i)
                            && there
                                .and_then(|p| nearby(&l.stops, p))
                                .is_some_and(|k| k != j)
                    };
                    connects(a, work) || connects(b, home)
                })
            {
                connections += 1;
            }
        }
        json!({
            "problem": problem, "paths": paths, "residents": residents, "jobs": jobs,
            "demand": demand, "connections":connections, "seconds": seconds, "times": times, "reach": REACH
        })
    }

    pub fn bus_lines(&self, world: &World) -> Vec<Value> {
        self.lines
            .iter()
            .map(|line| self.line_status(world, line))
            .collect()
    }

    fn line_status(&self, world: &World, line: &Line) -> Value {
        let mut waiting = vec![0u32; line.stops.len()];
        let mut loads = vec![0u32; line.buses.len()];
        for p in self.entities.query::<&Person>().iter() {
            if let Place::Bus(r) = p.place
                && r.line == line.id
                && !r.leaving_stop
            {
                if let Some(i) = r.bus {
                    loads[i] += 1;
                } else if world.tick() >= r.ready {
                    waiting[r.start] += 1;
                }
            }
        }
        let buses = line
            .buses
            .iter()
            .zip(loads)
            .map(|(bus, load)| {
                let (at, next) = line.leg(bus);
                let pos = bus
                    .vehicle
                    .and_then(|v| bus_position(world, v))
                    .unwrap_or(line.stops[at]);
                json!({
                    "pos": pos.to_array(), "load": load, "next": next,
                    "at": at, "moving": bus.vehicle.is_some()
                })
            })
            .collect::<Vec<_>>();
        let stops: Vec<_> = line.stops.iter().map(|p| p.to_array()).collect();
        json!({
            "name": line.name(), "colour": line.settings.colour, "paused": line.settings.paused,
            "broken": line.buses[0].ready == u64::MAX,
            "id": line.id, "stops": stops, "interval": line.interval, "seats": SEATS,
            "buses": buses, "waiting": waiting, "completed": line.completed,
            "boarded": line.boarded, "missed": line.missed
        })
    }
}
