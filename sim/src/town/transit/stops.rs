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
