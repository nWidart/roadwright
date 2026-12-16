//! Read the web game's finance report on demand, outside the playback loop.
use crate::Game;

#[uniffi::export]
impl Game {
    pub fn set_free_build(&self, on: bool) {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        state.sim.set_free_build(on);
    }

    pub fn accounts(&self) -> String {
        self.0.lock().unwrap().sim.city_finances()
    }
}

#[cfg(test)]
mod tests {
    use crate::{StreetShape, classic_town};

    #[test]
    fn free_build_reprices_the_bridge_without_unlocking_tools() {
        let game = classic_town(Some("river".into())).unwrap();
        let preview = || {
            game.preview_street(130., 400., 370., 400., 12., StreetShape::Straight)
                .unwrap()
        };
        let cash = game.advance(0).budget;
        let paid = preview();
        assert!(paid.cost > 0);
        game.set_free_build(true);
        assert!(!game.build_street(paid.id));
        let free = preview();
        assert_eq!(free.cost, 0);
        assert!(game.build_street(free.id));
        let status = game.advance(0);
        assert!(status.free_build && status.can_undo);
        assert_eq!(status.budget, cash);
        assert!(game.progression().mission.is_some());
        game.set_free_build(false);
        assert!(!game.advance(0).free_build);
        assert!(game.advance(0).can_undo);
    }
}
