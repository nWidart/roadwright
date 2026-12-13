//! Swift and Kotlin own a game handle. Only the simulation bytes cross
//! the save boundary, in the same format as the web game's game field.
use sim::{maps, save, town::Town, world::World};
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

#[derive(uniffi::Object)]
pub struct Game(Mutex<(World, Town)>);

#[derive(uniffi::Record)]
pub struct Status {
    pub tick: u64,
    pub people: u32,
    pub vehicles: u32,
}

#[uniffi::export]
impl Game {
    #[uniffi::constructor]
    pub fn new(seed: u32) -> Self {
        let (graph, town) = maps::made_up(seed);
        let mut world = World::new(graph);
        world.budget_mut().set_free(false);
        Self(Mutex::new((world, town)))
    }

    pub fn advance(&self, steps: u16) -> Status {
        let mut state = self.0.lock().unwrap();
        let (world, town) = &mut *state;
        for _ in 0..steps {
            town.step(world);
        }
        Status {
            tick: world.tick(),
            people: town.summary(world).people,
            vehicles: world.vehicle_count() as u32,
        }
    }

    pub fn save(&self) -> Vec<u8> {
        let state = self.0.lock().unwrap();
        save::save(&state.0, &state.1)
    }
}

#[uniffi::export]
pub fn restore(bytes: Vec<u8>) -> Option<Arc<Game>> {
    save::load(&bytes)
        .ok()
        .map(|state| Arc::new(Game(Mutex::new(state))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_and_web_towns_can_resume_each_other() {
        let game = Game::new(37);
        game.advance(100);
        let bytes = game.save();
        let (mut world, mut town) = sim::save::load(&bytes).unwrap();
        let copy = restore(bytes).unwrap();
        town.step(&mut world);
        assert_eq!(copy.advance(1).tick, 101);
        assert_eq!(copy.save(), sim::save::save(&world, &town));
        assert!(restore(vec![0; 20]).is_none());
    }
}
