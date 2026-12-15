//! Read the web game's finance report on demand, outside the playback loop.
use crate::Game;

#[uniffi::export]
impl Game {
    pub fn accounts(&self) -> String {
        self.0.lock().unwrap().sim.city_finances()
    }
}
