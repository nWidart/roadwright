//! The full report is only needed while planning. The regular map gets pins.
use crate::Game;

#[uniffi::export]
impl Game {
    pub fn area_report(&self) -> String {
        self.0.lock().unwrap().sim.area_report()
    }

    pub fn set_areas(&self, data: String, revision: u32) -> String {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision {
            return "The town changed. Reopen Towns & districts.".into();
        }
        state.cancel();
        state.sim.edit_areas(&data).err().unwrap_or_default().into()
    }
}

#[cfg(test)]
mod tests;
