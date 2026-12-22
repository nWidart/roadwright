//! Suggest a first street. The web game's `progress/street.ts` does the same.
use crate::Game;
use sim_wasm::Sim;

/// Half the length of the street, m.
const HALF: f32 = 175.;
/// Terrain areas of this kind are farmland. See `Sim::terrain`.
const FARMLAND: f32 = 3.;
const SPEED: f32 = 30. / 3.6;

/// Draw a dashed line between the two ends, with a circle on each. It is only
/// a sketch: the player still draws the street with the road tool.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct SuggestedStreet {
    pub from_x: f32,
    pub from_y: f32,
    pub to_x: f32,
    pub to_y: f32,
    pub length: u32,
    pub cost: i32,
    /// The button that hides the sketch: "350 m · $350 · Hide preview".
    pub label: String,
}

/// The middle of the farmland nearest to the middle of the map.
fn nearest_farmland(terrain: &[f32]) -> Option<(f64, f64)> {
    let mut nearest: Option<(f64, (f64, f64))> = None;
    let mut rest = terrain;
    while let [kind, _, count, tail @ ..] = rest {
        let (points, next) = tail.split_at(2 * *count as usize);
        rest = next;
        if *kind != FARMLAND {
            continue;
        }
        let (mut x, mut y) = (0., 0.);
        for p in points.as_chunks::<2>().0 {
            x += f64::from(p[0]) / f64::from(*count);
            y += f64::from(p[1]) / f64::from(*count);
        }
        let distance = x.hypot(y);
        if nearest.is_none_or(|(best, _)| distance < best) {
            nearest = Some((distance, (x, y)));
        }
    }
    nearest.map(|(_, middle)| middle)
}

/// Try the street, a side street and a farm on a copy of the town, with the
/// player's own land and budget. The player's undo history never sees them.
fn suggest(sim: &Sim) -> Option<SuggestedStreet> {
    if !sim.generated_play() || sim.city_level() != 1 || !sim.lanes().is_empty() {
        return None;
    }
    let (x, y) = nearest_farmland(&sim.terrain())?;
    // JavaScript rounds a half up, also below zero.
    let round = |v: f64| (v + 0.5).floor() as f32;
    let (x, y) = (round(x) - 110., round(y) + 20.);
    let mut trial = crate::load(&sim.save(), true)?;
    trial.set_road_lanes(1, 1);
    let draw = |trial: &mut Sim, a, b, c, d| {
        trial.road_click(a, b, 4., false, true, SPEED);
        let built = trial.road_click(c, d, 4., false, true, SPEED);
        trial.road_stop();
        built
    };
    if !draw(&mut trial, x - HALF, y, x + HALF, y) {
        return None;
    }
    let cost = sim.budget() - trial.budget();
    let farm = sim::town::Model::Farm.index();
    if !draw(&mut trial, x, y, x, y + 100.) || !trial.build_place(x + 110., y - 20., farm) {
        return None;
    }
    let length = 2 * HALF as u32;
    Some(SuggestedStreet {
        from_x: x - HALF,
        from_y: y,
        to_x: x + HALF,
        to_y: y,
        length,
        cost,
        label: format!("{length} m · ${cost} · Hide preview"),
    })
}

#[uniffi::export]
impl Game {
    /// Slow enough to ask for only on a tap. None if the town has a road, is
    /// past level 1, or has no dry spot near farmland.
    pub fn suggest_street(&self) -> Option<SuggestedStreet> {
        suggest(&self.0.lock().unwrap().sim)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Game, StreetShape};

    #[test]
    fn the_sketch_fits_and_costs_what_the_road_tool_charges() {
        let game = Game::generated(0);
        let before = game.save();
        let street = game.suggest_street().unwrap();
        assert_eq!(game.save(), before);
        assert!(!game.advance(0).can_undo);
        assert_eq!(street.length, 350);
        assert_eq!(street.to_x - street.from_x, 350.);
        assert_eq!(
            street.label,
            format!("350 m · ${} · Hide preview", street.cost)
        );
        let plan = game
            .preview_street(
                street.from_x,
                street.from_y,
                street.to_x,
                street.to_y,
                4.,
                StreetShape::Straight,
            )
            .unwrap();
        assert!(plan.allowed, "{}", plan.note);
        assert_eq!(plan.cost, street.cost);
        assert!(game.build_street(plan.id));
        assert!(game.suggest_street().is_none(), "the town has a road");
    }

    #[test]
    fn only_a_new_numbered_town_gets_a_sketch() {
        assert!(Game::new(0).suggest_street().is_none());
        let game = Game::generated(0);
        game.unlock_tools();
        assert!(game.suggest_street().is_none());
    }
}
