//! Forecast just the selected stop. The road network and the route of a
//! moving bus may have changed since that bus left the previous stop.
use super::*;
use crate::vehicle::{Motion, Route};
use serde_json::{Value, json};

fn remaining(world: &World, vehicle: Entity) -> Option<f32> {
    let route = world.entities().get::<&Route>(vehicle).ok()?;
    let motion = world.entities().get::<&Motion>(vehicle).ok()?;
    let way = Way {
        edges: route.edges[route.leg..].to_vec(),
        start: motion.pos,
        stop: route.stop?,
    };
    Some((leg_time(world, &way) - DWELL).max(0.))
}

struct Visit {
    seconds: f32,
    here: bool,
    starts: bool,
}

impl Bus {
    // The target is a leg of the round trip, so a return visit to the
    // same platform is separate from the outward one.
    fn visit(&self, world: &World, times: &[f32], dispatch: f32, target: usize) -> Option<Visit> {
        let wait = self.ready.saturating_sub(world.tick()) as f32 * DT;
        let mut leg = self.leg;
        let mut seconds = if let Some(vehicle) = self.vehicle {
            leg = (leg + 1) % times.len();
            remaining(world, vehicle)?
        } else {
            if leg == target {
                // A spare waiting for its first run isn't at the shelter.
                let starts = leg == 0 && wait == 0.;
                return Some(Visit {
                    seconds: if starts { dispatch } else { 0. },
                    here: !starts,
                    starts,
                });
            }
            // Only the remainder of the current boarding time is due.
            wait - DWELL
        };
        while leg != target {
            seconds += DWELL;
            if leg == 0 {
                seconds = seconds.max(dispatch);
            }
            seconds += times[leg] - DWELL;
            leg = (leg + 1) % times.len();
        }
        Some(Visit {
            seconds,
            here: false,
            starts: false,
        })
    }
}

impl Town {
    pub fn bus_arrivals(&self, world: &World, id: u32) -> Vec<Value> {
        let Some(station) = self.stations.iter().find(|s| s.id == id) else {
            return vec![];
        };
        let mut rows = vec![];
        for line in self.running_lines() {
            let Some(at) = line.stops.iter().position(|&p| p == station.pos) else {
                continue;
            };
            let Ok(ways) = legs(world.graph(), &line.stops) else {
                continue;
            };
            let times: Vec<_> = ways.iter().map(|way| leg_time(world, way)).collect();
            let dispatch = line.next.saturating_sub(world.tick()) as f32 * DT;
            let name = |index: usize| {
                self.stations
                    .iter()
                    .find(|s| s.pos == line.stops[index])
                    .unwrap()
                    .label()
            };
            let mut waiting = vec![0; line.stops.len()];
            for person in self.entities.query::<&Person>().iter() {
                if let Place::Bus(r) = person.place
                    && r.line == line.id
                    && r.start == at
                    && !r.leaving_stop
                    && r.bus.is_none()
                    && r.ready <= world.tick()
                {
                    waiting[r.end] += 1;
                }
            }
            let last = line.stops.len() - 1;
            for target in (0..times.len()).filter(|&leg| stop(leg, line.stops.len()) == at) {
                let Some((bus, visit)) = line
                    .buses
                    .iter()
                    .take(line.scheduled(world.tick()))
                    .enumerate()
                    .filter_map(|(i, b)| Some((i, b.visit(world, &times, dispatch, target)?)))
                    .filter(|(i, v)| line.serves_until(world.tick(), *i, v.seconds))
                    .min_by(|a, b| a.1.seconds.total_cmp(&b.1.seconds))
                else {
                    continue;
                };
                let outward = target < last;
                let queue: Vec<_> = waiting
                    .iter()
                    .enumerate()
                    .filter(|&(end, count)| *count > 0 && (end > at) == outward)
                    .map(|(end, count)| (name(end), count))
                    .collect();
                rows.push((visit.seconds, json!({
                    "line": line.id, "bus": bus, "towards": name(if outward { last } else { 0 }),
                    "seconds": visit.seconds, "here": visit.here, "starts": visit.starts,
                    "queue": queue,
                })));
            }
        }
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        rows.into_iter().map(|(_, row)| row).collect()
    }
}
