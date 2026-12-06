//! The road budget, for the page: the metres of road the crew can build,
//! what the change in the preview costs, how the last day went and the
//! free-build switch. The rules are in `sim::budget`.

use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
impl Sim {
    /// The metres of road the crew can still build.
    pub fn budget(&self) -> i32 {
        self.world.budget().metres()
    }

    /// What the change that the preview shows would cost, in metres of
    /// road. Below zero if it gives metres back, and zero with free build
    /// on.
    pub fn preview_cost(&self) -> i32 {
        self.shown.cost
    }

    /// How the last day that ended went: which day it was, counting from
    /// 1, the workers who had a shift, how many of them got to work on
    /// time, and the metres of road the day paid. Empty on the first day.
    pub fn last_day(&self) -> Vec<u32> {
        (self.world.budget().last_day()).map_or_else(Vec::new, |day| {
            vec![day.day, day.workers, day.on_time, day.earned]
        })
    }

    /// Whether free build is on: every road is free, and the budget stays
    /// as it is.
    pub fn free_build(&self) -> bool {
        self.world.budget().is_free()
    }

    pub fn set_free_build(&mut self, on: bool) {
        self.world.budget_mut().set_free(on);
    }
}

impl Sim {
    /// Notes what the change in the preview costs. One that the budget
    /// does not cover cannot be built, and the note says so.
    pub(crate) fn price(&mut self, cost: i32) {
        self.shown.cost = self.world.budget().price(cost);
        if let Some(why) = self.too_dear(cost) {
            self.shown.note = why;
            self.shown.buildable = false;
        }
    }

    /// What to tell the player if the budget does not cover a change that
    /// costs `cost` metres.
    pub(crate) fn too_dear(&self, cost: i32) -> Option<String> {
        let budget = self.world.budget();
        let left = budget.metres();
        (!budget.covers(cost))
            .then(|| format!("Costs {cost} m of road. The crew has {left} m left."))
    }
}

#[cfg(test)]
mod tests {
    use sim::budget::{FLOOR, GIVEN_BACK, START};
    use sim::graph::Graph;
    use sim::town::{DAY, Town};
    use sim::world::{DT, World};

    use super::*;

    const REACH: f32 = 6.0;
    const SPEED: f32 = 30.0 / 3.6;

    /// A game on open ground with nothing built.
    fn open_ground() -> Sim {
        Sim::game(World::new(Graph::new()), Town::new())
    }

    /// Previews a straight road between two points and tries to build it.
    /// Returns whether it was built.
    fn draw(sim: &mut Sim, from: (f32, f32), to: (f32, f32)) -> bool {
        sim.road_stop();
        sim.road_click(from.0, from.1, REACH, false, false, SPEED);
        sim.road_preview(to.0, to.1, REACH, false, false, SPEED);
        let built = sim.road_click(to.0, to.1, REACH, false, false, SPEED);
        sim.road_stop();
        built
    }

    #[test]
    fn a_game_starts_with_metres_to_build_a_first_road_with() {
        let mut sim = Sim::new();
        assert!(!sim.free_build());
        assert_eq!(sim.budget(), START);
        assert_eq!(sim.preview_cost(), 0);
        assert!(sim.last_day().is_empty());
        // A lane as long as those of the hamlet, south of it.
        assert!(draw(&mut sim, (0.0, 700.0), (150.0, 700.0)));
        assert_eq!(sim.budget(), START - 150);
        // A made-up map is a game too.
        assert!(!Sim::made_up(1).free_build());
    }

    #[test]
    fn the_road_tool_shows_the_cost_and_does_not_build_what_the_crew_cannot_pay_for() {
        let mut sim = open_ground();
        // A street within the budget: the preview shows what it costs.
        sim.road_click(0.0, 0.0, REACH, false, false, SPEED);
        sim.road_preview(200.0, 0.0, REACH, false, false, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_eq!(sim.preview_cost(), 200);
        assert!(sim.road_click(200.0, 0.0, REACH, false, false, SPEED));
        assert_eq!(sim.budget(), START - 200);
        sim.road_stop();

        // One that costs more than is left is shown, with why not.
        let roads = sim.roads();
        sim.road_click(0.0, 100.0, REACH, false, false, SPEED);
        sim.road_preview(200.0, 100.0, REACH, false, false, SPEED);
        assert!(!sim.preview_buildable());
        assert_eq!(sim.preview_cost(), 200);
        let left = START - 200;
        assert_eq!(
            sim.preview_note(),
            format!("Costs 200 m of road. The crew has {left} m left.")
        );
        assert!(!sim.preview_line().is_empty());
        // A click builds nothing, and the road is still being drawn.
        assert!(!sim.road_click(200.0, 100.0, REACH, false, false, SPEED));
        assert!(sim.road_drawing());
        assert_eq!((sim.roads(), sim.budget()), (roads, left));
        // A shorter one from the same start is built.
        sim.road_preview(80.0, 100.0, REACH, false, false, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(sim.road_click(80.0, 100.0, REACH, false, false, SPEED));
        assert_eq!(sim.budget(), left - 80);
    }

    #[test]
    fn undo_gives_the_metres_back_and_taking_a_road_away_gives_back_a_share() {
        let mut sim = open_ground();
        assert!(draw(&mut sim, (0.0, 0.0), (200.0, 0.0)));
        assert_eq!(sim.budget(), START - 200);
        assert!(sim.undo());
        assert_eq!(sim.budget(), START);
        assert!(sim.redo());
        assert_eq!(sim.budget(), START - 200);

        let road = sim.road_at(100.0, 0.0, REACH);
        sim.demolish(road as u32);
        let given_back = (200.0 * GIVEN_BACK) as i32;
        assert_eq!(sim.budget(), START - 200 + given_back);
        assert!(sim.undo());
        assert_eq!(sim.budget(), START - 200);
    }

    #[test]
    fn a_grid_a_parallel_road_and_an_upgrade_cost_metres_too() {
        // The demo town has grown past every milestone.
        let mut sim = crate::tests::demo_sim();
        sim.set_free_build(false);
        let roads = sim.roads();

        // A grid out to the east costs more than the crew has.
        sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED);
        assert!(!sim.preview_buildable());
        assert!(sim.preview_cost() > START);
        assert!(sim.preview_note().starts_with("Costs "));
        assert!(!sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED));
        assert_eq!((sim.roads(), sim.budget()), (roads.clone(), START));
        assert!(!sim.can_undo());

        // A road beside the north side of the ring road costs its length.
        sim.parallel_preview(300.0, -30.0, 40.0, SPEED);
        assert!(!sim.preview_buildable());
        let cost = sim.preview_cost();
        assert!(cost > START, "{cost} m");
        assert!(!sim.parallel_build(300.0, -30.0, 40.0, SPEED));
        assert_eq!(sim.budget(), START);

        // A street made an avenue costs the difference: half a metre a
        // metre for each of its two new lanes. One block is 150 m.
        sim.set_road_lanes(2, 2);
        let block = [225.0, 150.0];
        sim.upgrade_preview(&block, REACH, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_eq!(sim.preview_cost(), 150);
        assert!(sim.upgrade_build(&block, REACH, SPEED));
        assert_eq!(sim.budget(), START - 150);
        // The next block costs as much, and the crew has just enough.
        let next = [375.0, 150.0];
        assert!(sim.upgrade_build(&next, REACH, SPEED));
        assert_eq!(sim.budget(), START - 300);
        // And nothing for a third.
        let third = [525.0, 150.0];
        sim.upgrade_preview(&third, REACH, SPEED);
        assert!(!sim.preview_buildable());
        assert!(sim.preview_note().starts_with("Costs 150 m of road."));
        assert!(!sim.upgrade_build(&third, REACH, SPEED));
        assert_eq!(sim.budget(), START - 300);

        // Nor for a roundabout.
        let preview = sim.roundabout_preview(825.0, 300.0, REACH);
        let fields: Vec<&str> = preview.split('\t').collect();
        assert_eq!(fields[3], "0", "{preview}");
        assert!(fields[4].starts_with("Costs "), "{preview}");
        assert!(!sim.roundabout_build(825.0, 300.0, REACH));
    }

    #[test]
    fn with_free_build_on_every_road_is_free() {
        let mut sim = open_ground();
        sim.set_free_build(true);
        assert!(sim.free_build());
        sim.road_click(0.0, 0.0, REACH, false, false, SPEED);
        sim.road_preview(5000.0, 0.0, REACH, false, false, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_eq!(sim.preview_cost(), 0);
        assert!(sim.road_click(5000.0, 0.0, REACH, false, false, SPEED));
        assert_eq!(sim.budget(), START);
    }

    #[test]
    fn the_last_day_is_laid_out_for_the_card_and_pays_the_crew() {
        let mut sim = Sim::new();
        // From dawn to the first midnight is three quarters of a day.
        for _ in 0..(0.75 * DAY / DT) as u32 + 1 {
            sim.step();
        }
        let day = sim.last_day();
        assert_eq!(day.len(), 4);
        let (workers, on_time, earned) = (day[1], day[2], day[3]);
        assert_eq!(day[0], 1);
        assert!(workers > 0 && on_time <= workers, "{day:?}");
        assert!(earned >= FLOOR + on_time, "{day:?}");
        assert_eq!(sim.budget(), START + earned as i32);
    }
}
