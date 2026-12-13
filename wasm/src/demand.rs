use super::Sim;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    /// Each worker: home and job indices into buildings(), estimated bus
    /// access (0 none, 1 change, 2 direct), current commute (-1 none of
    /// these, 0 walking, 1 driving, 2 aboard a bus).
    pub fn bus_demand(&self) -> Vec<i32> {
        self.town.bus_demand_at(self.world.tick())
    }
}
