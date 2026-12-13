//! Roadside stops and bus lines. Coordinates are map metres.
use super::Sim;
use glam::Vec2;
use wasm_bindgen::prelude::*;

fn points(values: &[f32]) -> Vec<Vec2> {
    values
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| Vec2::new(p[0], p[1]))
        .collect()
}

#[wasm_bindgen]
impl Sim {
    pub fn bus_stop(&self, x: f32, y: f32, reach: f32) -> Vec<f32> {
        self.town
            .bus_stop(self.world.graph(), Vec2::new(x, y), reach)
            .map_or_else(Vec::new, |p| p.to_array().to_vec())
    }

    pub fn bus_plan(&self, stops: &[f32], editing: Option<u32>) -> String {
        self.town
            .bus_plan(&self.world, &points(stops), editing.unwrap_or(0))
            .to_string()
    }

    pub fn bus_paths(&self, id: u32) -> String {
        self.town.bus_paths(self.world.graph(), id).to_string()
    }

    pub fn bus_shelters(&self) -> String {
        serde_json::to_string(&self.town.bus_shelters(self.world.graph())).unwrap()
    }

    pub fn bus_queues(&self) -> Vec<u32> {
        self.town.bus_queues(&self.world)
    }

    pub fn bus_stops(&self) -> String {
        serde_json::to_string(&self.town.bus_stops()).unwrap()
    }

    pub fn place_bus_stop(&mut self, x: f32, y: f32) -> Result<u32, JsError> {
        let id = self
            .town
            .place_bus_stop(self.world.graph(), Vec2::new(x, y))
            .map_err(|msg| JsError::new(&msg))?;
        self.edit_revision += 1;
        Ok(id)
    }

    pub fn rename_bus_stop(&mut self, id: u32, name: &str) -> bool {
        let changed = self.town.rename_bus_stop(id, name);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn remove_bus_stop(&mut self, id: u32) -> bool {
        let changed = self.town.remove_bus_stop(id);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn bus_lines(&self) -> String {
        serde_json::to_string(&self.town.bus_lines(&self.world)).unwrap()
    }

    pub fn bus_history(&self, id: u32) -> String {
        serde_json::to_string(&self.town.bus_history(&self.world, id)).unwrap()
    }

    pub fn set_bus_line(
        &mut self,
        id: u32,
        stops: &[f32],
        fleet: usize,
        interval: u32,
    ) -> Result<u32, JsError> {
        if !stops.len().is_multiple_of(2) {
            return Err(JsError::new("Incomplete stop."));
        }
        let saved = self
            .town
            .set_line(&mut self.world, id, points(stops), fleet, interval)
            .map_err(|msg| JsError::new(&msg))?;
        self.edit_revision += 1;
        self.write_frame();
        Ok(saved)
    }

    pub fn label_bus_line(&mut self, id: u32, name: &str, colour: u8) -> bool {
        let changed = self.town.label_line(id, name, colour);
        if changed {
            self.edit_revision += 1;
        }
        changed
    }

    pub fn pause_bus_line(&mut self, id: u32, paused: bool) -> bool {
        if !self.town.pause_line(&mut self.world, id, paused) {
            return false;
        }
        self.edit_revision += 1;
        self.write_frame();
        true
    }

    pub fn remove_bus_line(&mut self, id: u32) -> bool {
        if !self.town.remove_line(&mut self.world, id) {
            return false;
        }
        self.edit_revision += 1;
        self.write_frame();
        true
    }
}
