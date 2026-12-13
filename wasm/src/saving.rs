//! Saving: the whole game as bytes for the page to keep between visits,
//! and a game made from such bytes.

use sim::save::{self, LoadError};
use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
impl Sim {
    /// The whole game as bytes: the roads, what is set at the junctions,
    /// the town, what each driver remembers, and the road budget with the
    /// free-build switch. What could be undone is left out.
    pub fn save(&self) -> Vec<u8> {
        save::save(&self.world, &self.town)
    }

    /// The game that `save` gave as `bytes`, with nothing to undo. An
    /// error for bytes that do not load: cut short, damaged, or written by
    /// another version of the game.
    pub fn load(bytes: &[u8]) -> Result<Sim, JsError> {
        Ok(Sim::from_bytes(bytes)?)
    }
}

impl Sim {
    pub fn from_bytes(bytes: &[u8]) -> Result<Sim, LoadError> {
        let (world, town) = save::load(bytes)?;
        let mut sim = Sim::with(world, town);
        // The page draws the cars before the first step.
        sim.write_frame();
        Ok(sim)
    }
}

#[cfg(test)]
mod tests {
    use crate::Sim;

    /// What the page reads of a game to draw it, to tell of the town and
    /// to show the road budget.
    type Told = (String, String, Vec<f32>, Vec<f32>, Vec<f32>, Pay);

    /// The metres of road left, whether roads are free, and how the last
    /// day went.
    type Pay = (i32, bool, Vec<u32>);

    fn told(sim: &Sim) -> Told {
        (
            sim.clock(),
            sim.town_status(),
            sim.roads(),
            sim.buildings(),
            sim.frame.clone(),
            (sim.budget(), sim.free_build(), sim.last_day()),
        )
    }

    /// A hamlet with a road and a factory of the player's, some way into
    /// its first day, with cars on the road.
    fn played() -> Sim {
        let mut sim = crate::tests::hamlet_sim();
        sim.unlock_everything();
        let (reach, speed) = (6.0, 8.0);
        assert!(!sim.road_click(400.0, 500.0, reach, false, false, speed));
        assert!(sim.road_click(520.0, 560.0, reach, false, false, speed));
        sim.road_stop();
        assert!(sim.build_place(120.0, 520.0, 0));
        assert!(sim.build_place(460.0, 548.0, 6));
        sim.build_end();
        while sim.vehicle_count() < 2 {
            sim.step();
        }
        sim
    }

    #[test]
    fn a_game_made_from_the_bytes_of_another_runs_on_the_same() {
        let mut game = played();
        let mut copy = Sim::from_bytes(&game.save()).expect("a save loads");
        // Every car is drawn where it is: where it was a step before the
        // save is not kept.
        assert_eq!(copy.frame.len(), game.frame.len());
        for step in 0..3000 {
            game.step();
            copy.step();
            assert!(told(&copy) == told(&game), "step {step}");
        }
        // The first midnight has gone by, and paid both the same.
        assert!(copy.last_day()[3] > 0);
        // Nothing of what was done before the save is left to undo.
        assert!(game.can_undo());
        assert!(!copy.can_undo() && !copy.can_redo());
        assert!(!copy.road_drawing());
    }

    /// The switch belongs to the town: a game from bytes has it as it was
    /// saved, where a new game has it off.
    #[test]
    fn a_game_made_from_bytes_has_free_build_as_it_was_saved() {
        let mut game = played();
        let spent = game.budget();
        // Its budget is its own: roads were paid for and a day was earned.
        assert!(!game.free_build() && spent != Sim::new().budget());
        for free in [true, false] {
            game.set_free_build(free);
            let copy = Sim::from_bytes(&game.save()).expect("a save loads");
            assert_eq!(copy.free_build(), free);
            assert_eq!(copy.budget(), spent);
        }
    }

    #[test]
    fn bytes_that_do_not_load_give_an_error_and_no_panic() {
        let bytes = played().save();
        assert!(Sim::from_bytes(&[]).is_err());
        assert!(Sim::from_bytes(&bytes[..bytes.len() / 2]).is_err());
        let mut damaged = bytes.clone();
        damaged[bytes.len() / 2] ^= 1;
        assert!(Sim::from_bytes(&damaged).is_err());
        let mut other_version = bytes;
        other_version[..4].copy_from_slice(&(sim::save::VERSION + 1).to_le_bytes());
        assert!(Sim::from_bytes(&other_version).is_err());
    }
}
