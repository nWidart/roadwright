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

pub(super) fn path(graph: &Graph, way: &Way, orbit: bool) -> Value {
    if !orbit {
        return json!(way.line_for(graph, true, |p, _, _| p.to_array()));
    }
    json!(way.line_for(graph, true, |p, id, turning| {
        let lane = graph.edge(id);
        let to = graph.node(lane.to).level;
        let level = if turning || graph.node(lane.from).level == to {
            f32::from(to)
        } else {
            graph.lane_height(id, lane.path.nearest(p).0)
        };
        [p.x, p.y, level]
    }))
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

    /// A bus keeps its place in the fleet across the separate vehicles
    /// that drive each leg. The inspector follows that place at stops too.
    pub fn bus_id(&self, vehicle: Entity) -> Option<(u32, usize)> {
        self.lines.iter().find_map(|line| {
            let i = line
                .buses
                .iter()
                .position(|bus| bus.vehicle == Some(vehicle))?;
            Some((line.id, i))
        })
    }

    pub fn bus_vehicle(&self, id: u32, i: usize) -> Option<Entity> {
        self.running_lines()
            .find(|line| line.id == id)?
            .buses
            .get(i)?
            .vehicle
    }

    /// The caller can keep drawing an arrived bus while it waits for a gap
    /// to depart. A spare bus waiting for its first run has no incoming leg.
    pub fn buses_at_stops(
        &self,
        world: &World,
        mut visit: impl FnMut(u32, usize, u64, Vec2, Vec2, bool),
    ) {
        for line in self.running_lines() {
            for (i, bus) in line.buses.iter().enumerate() {
                if bus.vehicle.is_some() || (i >= line.scheduled(world.tick()) && bus.leg == 0) {
                    continue;
                }
                let n = line.stops.len();
                let at = stop(bus.leg, n);
                let from = stop(bus.leg + 2 * (n - 1) - 1, n);
                visit(
                    line.id,
                    i,
                    bus.ready,
                    line.stops[from],
                    line.stops[at],
                    bus.leg != 0 || bus.ready > world.tick(),
                );
            }
        }
    }

    /// The front bumper stops at the end of the incoming kerb lane.
    pub fn bus_arrival_pose(&self, graph: &Graph, from: Vec2, at: Vec2) -> Option<(Vec2, Vec2)> {
        let way = leg_way(graph, from, at)?;
        let (front, heading) = graph.place(*way.edges.last()?, None, way.stop);
        Some((front + heading.perp() * 0.42, heading))
    }

    pub fn bus_note(&self, id: u32, i: usize) -> Option<String> {
        let line = self.running_lines().find(|line| line.id == id)?;
        let bus = line.buses.get(i)?;
        let next = line.leg(bus).1 + 1;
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
        Some(note)
    }

    /// Drawing the other lines behind the draft needs no passenger survey.
    pub fn bus_paths(&self, graph: &Graph, id: u32, orbit: bool) -> Value {
        let Some(line) = self.lines.iter().find(|line| line.id == id) else {
            return json!([]);
        };
        let ways = legs(graph, &line.stops).unwrap_or_default();
        Value::Array(ways.iter().map(|way| path(graph, way, orbit)).collect())
    }

    /// The exact route used by the vehicles and the households it can serve.
    pub fn bus_plan(&self, world: &World, stops: &[Vec2], editing: u32) -> Value {
        self.bus_plan_for_view(world, stops, editing, false)
    }

    pub fn bus_plan_for_view(
        &self,
        world: &World,
        stops: &[Vec2],
        editing: u32,
        orbit: bool,
    ) -> Value {
        let graph = world.graph();
        let mut paths = Vec::new();
        let mut seconds = 0.;
        let mut times = vec![0.];
        let mut legs_seconds = Vec::new();
        // Preview the exact same points that saving this draft would assign.
        let checked = check_stops(graph, stops, &self.stations);
        let stops = checked.as_deref().unwrap_or(stops);
        let mut problem = checked.as_ref().err().cloned();
        if problem.is_none() && stops.len() >= 2 {
            match legs(graph, stops) {
                Ok(ways) => {
                    for way in ways {
                        let duration = leg_time(world, &way);
                        legs_seconds.push(duration);
                        seconds += duration;
                        if times.len() < stops.len() {
                            times.push(seconds);
                        }
                        paths.push(path(graph, &way, orbit));
                    }
                }
                Err(e) => problem = Some(e),
            }
        }
        let reach = self.preview_reach(
            stops,
            editing,
            problem.is_none() && stops.len() >= 2,
            world.tick(),
        );
        json!({
            "problem": problem, "paths": paths, "residents": reach.residents, "jobs": reach.jobs,
            "demand": reach.direct, "connections": reach.connections,
            "gained": reach.gained, "lost": reach.lost,
            "shifts": reach.shifts, "legs": legs_seconds, "seconds": seconds, "times": times, "reach": REACH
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
            "broken": line.buses[0].ready == u64::MAX, "unfunded": line.history.unfunded,
            "hour": schedule::hour(world.tick()),
            "periods": line.schedule.periods, "scheduled": line.scheduled(world.tick()),
            "result": line.history.result(world.tick()),
            "id": line.id, "stops": stops, "interval": line.interval, "seats": SEATS,
            "buses": buses, "waiting": waiting, "completed": line.completed,
            "boarded": line.boarded, "missed": line.missed
        })
    }
}
