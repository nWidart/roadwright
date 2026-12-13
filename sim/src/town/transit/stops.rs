//! Stops are town infrastructure. Their fixed map points are also the keys
//! in each line's ordered route. Two nearby streets must never share a queue.
use super::*;
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub(in crate::town) struct Station {
    pub id: u32,
    pub pos: Vec2,
    pub name: String,
    pub transfers: u32,
}

impl Station {
    pub(super) fn label(&self) -> String {
        if self.name.is_empty() {
            format!("Stop {}", self.id)
        } else {
            self.name.clone()
        }
    }

    pub(in crate::town) fn from_lines(lines: &[Line]) -> Vec<Self> {
        let mut stops = vec![];
        for &pos in lines.iter().flat_map(|l| &l.stops) {
            Self::register(&mut stops, pos);
        }
        stops
    }

    pub(super) fn register(stops: &mut Vec<Self>, pos: Vec2) -> u32 {
        if let Some(stop) = stops.iter().find(|s| s.pos == pos) {
            return stop.id;
        }
        let id = stops.last().map_or(1, |s| s.id + 1);
        stops.push(Self {
            id,
            pos,
            name: String::new(),
            transfers: 0,
        });
        id
    }
}

impl Town {
    pub fn place_bus_stop(&mut self, graph: &Graph, pos: Vec2) -> Result<u32, String> {
        let (point, _) = snap(graph, pos, 5.).ok_or("Choose a street at ground level.")?;
        Ok(Station::register(&mut self.stations, point))
    }

    pub fn rename_bus_stop(&mut self, id: u32, name: &str) -> bool {
        let Some(stop) = self.stations.iter_mut().find(|s| s.id == id) else {
            return false;
        };
        stop.name = clean_name(name);
        true
    }

    pub fn remove_bus_stop(&mut self, id: u32) -> bool {
        let Some(i) = self.stations.iter().position(|s| s.id == id) else {
            return false;
        };
        if self
            .lines
            .iter()
            .any(|l| l.stops.contains(&self.stations[i].pos))
        {
            return false;
        }
        self.stations.remove(i);
        true
    }

    /// Keep the front of the shelter on the kerb. Try the opposite
    /// pavement, then a short walk along the street, to clear driveways.
    /// The stop itself stays put so routes and transfers never change.
    fn shelter_site(&self, graph: &Graph, door: Door) -> (Vec2, Vec2) {
        let road = graph.segment(door.segment);
        let (right, left) = road.lanes().kerbs();
        let (start, end) = graph.setbacks(door.segment);
        let first = start + 4.5;
        let last = road.centre.length() - end - 4.5;
        let centre = if first <= last {
            door.along.clamp(first, last)
        } else {
            door.along
        };
        let dir = road.centre.direction_at(centre);
        // Prefer the bus lane. On a tie keep the same side whichever way the street was drawn.
        let forward = if dir.x.abs() > dir.y.abs() {
            dir.x
        } else {
            dir.y
        };
        let sign = match road.lanes().bus {
            [true, false] => -1.,
            [false, true] => 1.,
            _ => forward.signum(),
        };
        let site = |distance: f32, side: f32| {
            let at = road.centre.point_at(distance);
            let along = road.centre.direction_at(distance) * side;
            let width = if side > 0. { left } else { right };
            (at - along.perp() * width, along)
        };
        let drives: Vec<_> = self
            .entities
            .query::<&Building>()
            .iter()
            .filter(|b| b.door.segment == door.segment)
            .map(|b| (b.door.along, b.facing))
            .collect();
        for offset in [0., 4., -4., 8., -8.] {
            let distance = centre + offset * sign;
            if distance < first || distance > last {
                continue;
            }
            for side in [sign, -sign] {
                let (kerb, along) = site(distance, side);
                if drives.iter().all(|(at, facing)| {
                    (distance - at).abs() >= 8. || facing.dot(along.perp()) < 0.
                }) {
                    return (kerb, along);
                }
            }
        }
        site(centre, sign)
    }

    /// Use the same kerb for a proposed stop and the finished shelter.
    pub fn shelter_preview(&self, graph: &Graph, pos: Vec2) -> Option<(Vec2, Vec2)> {
        let (_, door) = snap(graph, pos, 5.)?;
        Some(self.shelter_site(graph, door))
    }

    pub fn bus_shelters(&self, graph: &Graph) -> Vec<Value> {
        self.stations
            .iter()
            .enumerate()
            .filter_map(|(index, station)| {
                let (kerb, along) = self.shelter_preview(graph, station.pos)?;
                Some(json!({
                    "id": station.id, "index": index, "pos": station.pos.to_array(),
                    "kerb": kerb.to_array(), "along": along.to_array(),
                }))
            })
            .collect()
    }

    /// Count all lines together, in station order. A rider still walking
    /// to the stop or already on board has no seat on the bench.
    pub fn bus_queues(&self, world: &World) -> Vec<u32> {
        let mut counts = vec![0; self.stations.len()];
        if self.lines.is_empty() {
            return counts;
        }
        for person in self.entities.query::<&Person>().iter() {
            if let Place::Bus(r) = person.place
                && !r.leaving_stop
                && r.bus.is_none()
                && world.tick() >= r.ready
                && let Some(line) = self.lines.iter().find(|line| line.id == r.line)
                && let Some(i) = self
                    .stations
                    .iter()
                    .position(|s| s.pos == line.stops[r.start])
            {
                counts[i] += 1;
            }
        }
        counts
    }

    pub fn bus_stops(&self) -> Vec<Value> {
        self.stations
            .iter()
            .map(|s| {
                json!({
                    "id":s.id, "name":s.label(), "pos":s.pos.to_array(), "transfers":s.transfers,
                })
            })
            .collect()
    }
}
