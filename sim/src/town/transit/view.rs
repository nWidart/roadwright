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
                    riders.push(format!("{} · Stop {}", p.name(), r.end + 1));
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
    pub fn bus_plan(&self, world: &World, stops: &[Vec2]) -> Value {
        let graph = world.graph();
        let mut paths = Vec::new();
        let mut seconds = 0.;
        let mut times = vec![0.];
        let mut problem = check_stops(graph, stops).err();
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
        for person in self.entities.query::<&Person>().iter() {
            let a = self
                .building(person.home)
                .and_then(|b| nearby(stops, b.pos));
            let b = person
                .work
                .and_then(|id| self.building(id))
                .and_then(|b| nearby(stops, b.pos));
            if let Some(i) = a {
                residents[i] += 1;
            }
            if let Some(i) = b {
                jobs[i] += 1;
            }
            if a.is_some() && b.is_some() && a != b {
                demand += 1;
            }
        }
        json!({
            "problem": problem, "paths": paths, "residents": residents, "jobs": jobs,
            "demand": demand, "seconds": seconds, "times": times, "reach": REACH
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
