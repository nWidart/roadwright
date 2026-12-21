//! The road budget, for the page: the metres of road the crew can build,
//! what the change in the preview costs, how the last day went and the
//! free-build switch. The rules are in `sim::budget`.

use sim::budget::{self, FLOOR};
use sim::graph::{Edit, SegmentId};
use wasm_bindgen::prelude::*;

use crate::Sim;

#[wasm_bindgen]
pub fn starting_budget() -> i32 {
    budget::START
}

/// The guaranteed income for a day.
#[wasm_bindgen]
pub fn pay_floor() -> u32 {
    FLOOR
}

#[wasm_bindgen]
pub fn pay_on_time() -> f32 {
    budget::FOR_EACH_ON_TIME
}

#[wasm_bindgen]
pub fn full_rate_workers() -> u32 {
    budget::FULL_RATE_WORKERS
}

#[wasm_bindgen]
pub fn pay_extra() -> u32 {
    budget::FOR_EACH_EXTRA
}

#[wasm_bindgen]
pub fn pay_delivery() -> i32 {
    budget::FOR_EACH_LOAD
}

#[wasm_bindgen]
impl Sim {
    /// Sum the roads just once per network revision, not on every pointer move.
    pub fn upkeep_change(&mut self, cost: i32) -> i32 {
        if self.free_build() || cost == 0 {
            return 0;
        }
        let revision = self.road_changes();
        let value = match self.road_value {
            Some((r, v)) if r == revision => v,
            _ => {
                let v = budget::network_value(self.world.graph());
                self.road_value = Some((revision, v));
                v
            }
        };
        budget::upkeep_change(value, cost)
    }

    pub fn city_finances(&self) -> String {
        self.town.city_finances(&self.world).to_string()
    }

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

    /// How many buildings would have no street left within reach.
    pub fn demolish_access_loss(&self, road: u32) -> u32 {
        self.town
            .demolition_access_loss(self.world.graph(), SegmentId(road)) as u32
    }

    /// Whether this demolition also takes away a lane beside a ramp.
    pub fn removes_auxiliary_lane(&self, road: u32) -> bool {
        let graph = self.world.graph();
        let road = SegmentId(road);
        if !graph.segment_is_live(road) {
            return false;
        }
        let piece = graph.segment(road);
        [piece.from, piece.to]
            .into_iter()
            .any(|node| !sim::editor::auxiliary_lane(graph, road, node).is_empty())
    }

    /// The metres of road the crew gets back for taking the piece `road`
    /// away. Zero with free build on, and for a road that is not there.
    pub fn demolish_gives(&self, road: u32) -> i32 {
        let graph = self.world.graph();
        let road = SegmentId(road);
        if !graph.segment_is_live(road) {
            return 0;
        }
        if self.removes_auxiliary_lane(road.0) {
            let mut trial = graph.clone();
            let edit = sim::editor::demolish(&mut trial, road);
            return -self.world.budget().price(budget::cost(&trial, &edit));
        }
        let gone = Edit {
            removed_segments: vec![road],
            ..Edit::default()
        };
        -self.world.budget().price(budget::cost(graph, &gone))
    }

    /// How the last day that ended went: which day it was, counting from
    /// 1, the workers who had a shift, how many of them got to work on
    /// time, and the metres of road the day paid, the toll with it. Then
    /// the crossings by through drivers that ended that day, how many of
    /// them were in good time and how many in fair time (see
    /// `sim::budget::Crossings`; the rest were slow), and the metres of
    /// the toll they paid. Empty on the first day.
    pub fn last_day(&self) -> Vec<u32> {
        (self.world.budget().last_day()).map_or_else(Vec::new, |day| {
            let crossings = day.crossings;
            vec![
                day.day,
                day.workers,
                day.on_time,
                day.earned,
                crossings.all,
                crossings.in_good_time,
                crossings.in_fair_time,
                day.toll,
            ]
        })
    }

    /// Extra worker income if every shift had been on time. Never posted.
    pub fn missed_pay(&self) -> Option<u32> {
        use sim::budget::worker_pay;
        let day = self.world.budget().last_day()?;
        (self.generated_play() && day.earned > 0)
            .then(|| worker_pay(day.workers).saturating_sub(worker_pay(day.on_time)))
    }

    /// Whether free build is on: every road is free, and the budget stays
    /// as it is.
    pub fn free_build(&self) -> bool {
        self.world.budget().is_free()
    }

    pub fn set_free_build(&mut self, on: bool) {
        self.edit_revision += 1;
        self.world.budget_mut().set_free(on);
    }

    /// Adds `metres` to the budget, or takes them away below zero. For
    /// the console.
    pub fn add_budget(&mut self, metres: i32) {
        self.edit_revision += 1;
        self.world.budget_mut().add(metres);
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
    /// costs `cost` dollars.
    pub(crate) fn too_dear(&self, cost: i32) -> Option<String> {
        let budget = self.world.budget();
        let left = budget.money();
        (!budget.covers(cost)).then(|| format!("Costs ${cost}. You have ${left} left."))
    }
}

#[cfg(test)]
mod tests {
    use sim::budget::{Crossings, FOR_EACH_ON_TIME, GIVEN_BACK, START};
    use sim::graph::Graph;
    use sim::town::{DAY, Town};
    use sim::world::{DT, World};

    use super::*;

    const REACH: f32 = 6.0;
    const SPEED: f32 = 30.0 / 3.6;

    /// A game on open ground with nothing built.
    fn open_ground() -> Sim {
        // A game on open ground with $300 budget for tight affordability checks.
        let mut sim = Sim::game(World::new(Graph::new()), Town::new());
        sim.add_budget(-(sim::budget::START - 300));
        sim
    }

    fn demo_with_300() -> Sim {
        let mut sim = crate::tests::demo_sim();
        sim.set_free_build(false);
        sim.add_budget(-(START - 300));
        sim
    }

    /// The roundabout that a click at a point would build: whether it can
    /// be built, the note and what it costs.
    fn ring(sim: &mut Sim, x: f32, y: f32) -> (bool, String, i32) {
        let preview = sim.roundabout_preview(x, y, REACH, 1);
        let fields: Vec<&str> = preview.split('\t').collect();
        // Then two fields for each place where a road meets the ring.
        assert!(
            fields.len() >= 7 && !fields.len().is_multiple_of(2),
            "{preview}"
        );
        let cost = fields[6].parse().unwrap();
        (fields[4] == "1", fields[5].to_string(), cost)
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
    fn maintenance_preview_follows_new_roads_and_undo_without_charging() {
        let mut sim = Sim::new();
        assert_eq!(sim.upkeep_change(500), 0);
        assert!(draw(&mut sim, (20., 680.), (170., 680.)));
        assert_eq!(sim.upkeep_change(500), 3);
        assert_eq!(sim.budget(), START - 150);
        assert!(sim.undo());
        assert_eq!(sim.upkeep_change(500), 0);
        assert_eq!(sim.upkeep_change(1500), 20);
        sim.set_free_build(true);
        assert_eq!(sim.upkeep_change(1500), 0);
    }

    #[test]
    fn a_game_starts_with_metres_to_build_a_first_road_with() {
        let mut sim = Sim::new();
        assert!(!sim.free_build());
        assert_eq!(sim.budget(), START);
        assert_eq!(sim.preview_cost(), 0);
        assert!(sim.last_day().is_empty());
        // A lane inside the starting tile, south of the main street.
        assert!(draw(&mut sim, (20.0, 680.0), (170.0, 680.0)));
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
        assert_eq!(sim.budget(), 300 - 200);
        sim.road_stop();

        // One that costs more than is left is shown, with why not.
        let roads = sim.roads();
        sim.road_click(0.0, 100.0, REACH, false, false, SPEED);
        sim.road_preview(200.0, 100.0, REACH, false, false, SPEED);
        assert!(!sim.preview_buildable());
        assert_eq!(sim.preview_cost(), 200);
        let left = 300 - 200;
        assert_eq!(
            sim.preview_note(),
            format!("Costs $200. You have ${left} left.")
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
        assert_eq!(sim.budget(), 300 - 200);
        assert!(sim.undo());
        assert_eq!(sim.budget(), 300);
        assert!(sim.redo());
        assert_eq!(sim.budget(), 300 - 200);

        let road = sim.road_at(100.0, 0.0, REACH);
        let given_back = (200.0 * GIVEN_BACK) as i32;
        // The bulldozer says what comes back before it takes the road.
        assert_eq!(sim.demolish_gives(road as u32), given_back);
        sim.demolish(road as u32);
        assert_eq!(sim.budget(), 300 - 200 + given_back);
        assert_eq!(sim.demolish_gives(road as u32), 0, "the road is gone");
        assert!(sim.undo());
        assert_eq!(sim.budget(), 300 - 200);
    }

    #[test]
    fn road_and_brush_previews_count_only_newly_stranded_buildings() {
        let mut sim = open_ground();
        assert!(draw(&mut sim, (0., 0.), (200., 0.)));
        assert!(sim.build_place(100., 12., 0));
        sim.build_end();
        let road = sim.road_at(100., 0., REACH) as u32;
        assert_eq!(sim.demolish_access_loss(road), 1);
        assert_eq!(sim.brush_preview(&[25., 0.], 6.)[1], 0.);
        assert_eq!(sim.brush_preview(&[40., 0., 160., 0.], 6.)[1], 1.);
        sim.demolish(road);
        assert_eq!(sim.demolish_access_loss(road), 0);
        assert!(sim.undo());
        assert_eq!(sim.demolish_access_loss(road), 1);
    }

    #[test]
    fn the_brush_gives_back_a_share_of_the_road_it_takes() {
        let mut sim = open_ground();
        assert!(draw(&mut sim, (0.0, 0.0), (200.0, 0.0)));
        let roads = sim.roads();
        // A dab 10 m across in the middle.
        let dab = [100.0, 0.0];
        let shown = sim.brush_preview(&dab, 5.0);
        let given_back = (10.0 * GIVEN_BACK).round() as i32;
        assert_eq!(shown[0] as i32, given_back);
        // One stretch, 10 m long, as wide as the road.
        assert_eq!(
            shown[3],
            sim.road_width(sim.road_at(50.0, 0.0, REACH) as u32)
        );
        let points = &shown[4..];
        assert_eq!(points.len(), 2 * shown[2] as usize);
        assert!((points[points.len() - 2] - points[0] - 10.0).abs() < 0.1);

        assert!(sim.brush(&dab, 5.0));
        assert_eq!(sim.budget(), 300 - 200 + given_back);
        assert!(sim.road_at(100.0, 0.0, 1.0) < 0, "the gap is open");
        assert!(sim.road_at(90.0, 0.0, 1.0) >= 0 && sim.road_at(110.0, 0.0, 1.0) >= 0);
        // Off the road, the brush takes nothing.
        assert_eq!(sim.brush_preview(&[100.0, 50.0], 5.0), [0.0, 0.0]);
        assert!(!sim.brush(&[100.0, 50.0], 5.0));

        assert!(sim.undo());
        assert_eq!(sim.budget(), 300 - 200);
        assert_eq!(sim.roads(), roads);
    }

    #[test]
    fn a_grid_a_parallel_road_and_an_upgrade_cost_metres_too() {
        // The demo town has grown past every milestone.
        let mut sim = demo_with_300();
        let roads = sim.roads();

        // A grid out to the east costs more than the crew has.
        sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED);
        assert!(!sim.preview_buildable());
        assert!(sim.preview_cost() > 300);
        assert!(sim.preview_note().starts_with("Costs "));
        assert!(!sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED));
        assert_eq!((sim.roads(), sim.budget()), (roads.clone(), 300));
        assert!(!sim.can_undo());

        // A road beside the north side of the ring road costs its length.
        sim.parallel_preview(300.0, -30.0, 40.0, SPEED);
        assert!(!sim.preview_buildable());
        let cost = sim.preview_cost();
        assert!(cost > 300, "{cost} m");
        assert!(!sim.parallel_build(300.0, -30.0, 40.0, SPEED));
        assert_eq!(sim.budget(), 300);

        // A street made an avenue costs the difference: half a metre a
        // metre for each of its two new lanes. One block is 150 m.
        sim.set_road_lanes(2, 2);
        let block = [225.0, 150.0];
        sim.upgrade_preview(&block, REACH, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_eq!(sim.preview_cost(), 150);
        assert!(sim.upgrade_build(&block, REACH, SPEED));
        assert_eq!(sim.budget(), 300 - 150);
        // The next block costs as much, and the crew has just enough.
        let next = [375.0, 150.0];
        assert!(sim.upgrade_build(&next, REACH, SPEED));
        assert_eq!(sim.budget(), 300 - 300);
        // And nothing for a third.
        let third = [525.0, 150.0];
        sim.upgrade_preview(&third, REACH, SPEED);
        assert!(!sim.preview_buildable());
        assert!(sim.preview_note().starts_with("Costs $150."));
        assert!(!sim.upgrade_build(&third, REACH, SPEED));
        assert_eq!(sim.budget(), 300 - 300);

        // Nor for a roundabout.
        let (buildable, note, _) = ring(&mut sim, 825.0, 300.0);
        assert!(!buildable && note.starts_with("Costs "), "{note}");
        assert!(!sim.roundabout_build(825.0, 300.0, REACH, 1));
    }

    #[test]
    fn a_refused_build_leaves_the_note_for_it_with_no_preview_before() {
        // A tap on a touch screen builds with no preview of it first, so
        // the note is still the one for where the pointer was last.
        let mut sim = open_ground();
        sim.road_click(0.0, 0.0, REACH, false, false, SPEED);
        sim.road_preview(0.5, 0.0, REACH, false, false, SPEED);
        assert!(sim.preview_note().starts_with("Too short"));
        assert!(!sim.road_click(5000.0, 0.0, REACH, false, false, SPEED));
        let note = sim.preview_note();
        assert!(note.starts_with("Costs $5000."), "{note}");

        // The same for a grid, a parallel road and an upgrade.
        let mut sim = demo_with_300();
        assert!(!sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED));
        assert!(sim.preview_note().starts_with("Costs "));
        sim.road_stop();
        assert!(!sim.parallel_build(300.0, -30.0, 40.0, SPEED));
        assert!(sim.preview_note().starts_with("Costs "));
        sim.road_stop();
        sim.set_road_lanes(2, 2);
        let blocks = [225.0, 150.0, 375.0, 150.0, 525.0, 150.0];
        assert!(!sim.upgrade_build(&blocks, REACH, SPEED));
        let note = sim.preview_note();
        assert!(note.starts_with("Costs $450."), "{note}");
    }

    #[test]
    fn a_roundabout_says_what_it_costs() {
        let mut sim = demo_with_300();
        // On open ground east of the town: the sixth value is the cost.
        let (buildable, _, cost) = ring(&mut sim, 825.0, 300.0);
        assert!(buildable && cost > 0 && cost <= 300, "{cost} m");
        // One with a problem has no cost: here, too near a road.
        let (buildable, note, no_cost) = ring(&mut sim, 450.0, 20.0);
        assert!(!buildable && !note.starts_with("Costs "), "{note}");
        assert_eq!(no_cost, 0);
        // A click pays what the preview said.
        assert!(sim.roundabout_build(825.0, 300.0, REACH, 1));
        assert_eq!(sim.budget(), 300 - cost);

        // One round a junction costs the same each time it is asked.
        sim.set_free_build(true);
        assert!(draw(&mut sim, (850.0, 500.0), (1050.0, 500.0)));
        assert!(draw(&mut sim, (950.0, 400.0), (950.0, 600.0)));
        sim.set_free_build(false);
        let (x, y) = (950.0, 500.0);
        let (_, _, round_it) = ring(&mut sim, x, y);
        assert_eq!(ring(&mut sim, x, y).2, round_it);
        assert_ne!(round_it, 0);

        // With free build on a roundabout costs nothing.
        sim.set_free_build(true);
        assert_eq!(ring(&mut sim, 900.0, 500.0).2, 0);
        assert_eq!(ring(&mut sim, x, y).2, 0);
    }

    #[test]
    fn a_grid_that_was_refused_is_looked_at_again_when_the_budget_changes() {
        let mut sim = demo_with_300();
        let grid = |sim: &mut Sim| {
            sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED);
            (sim.preview_buildable(), sim.preview_cost())
        };
        let (buildable, cost) = grid(&mut sim);
        assert!(!buildable && cost > 300);

        // The same grid with free build on, and with it off again.
        sim.set_free_build(true);
        assert_eq!(grid(&mut sim), (true, 0));
        sim.set_free_build(false);
        assert_eq!(grid(&mut sim), (false, cost));

        // And once the days have paid enough for it.
        while sim.budget() < cost {
            sim.world
                .budget_mut()
                .end_day(1, 0, 0, Crossings::default());
        }
        assert_eq!(grid(&mut sim), (true, cost));
        assert!(sim.preview_note().starts_with("3 × 3 blocks of 40 m · "));

        // And when the kind of road changes: a wider one costs more.
        sim.set_road_lanes(2, 2);
        let (_, wider) = grid(&mut sim);
        assert!(wider > cost, "{wider} m");
    }

    #[test]
    fn a_parallel_road_is_looked_at_again_when_a_building_goes_up_in_its_way() {
        let mut sim = crate::tests::demo_sim();
        // A street out to the east of the town, and a road beside it.
        assert!(draw(&mut sim, (850.0, 300.0), (850.0, 550.0)));
        sim.parallel_preview(840.0, 400.0, 14.0, SPEED);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(sim.preview_buildings().is_empty());
        // A row of cottages on the street, where that road would go.
        for place in 0..10 {
            sim.build_place(838.0, 320.0 + 6.0 * place as f32, 0);
        }
        assert!(sim.build_end());
        sim.parallel_preview(840.0, 400.0, 14.0, SPEED);
        assert!(
            !sim.preview_buildings().is_empty(),
            "{}",
            sim.preview_note()
        );
    }

    #[test]
    fn a_click_that_is_refused_leaves_the_road_tool_as_it_was() {
        // The demo town has raised roads unlocked.
        let mut sim = demo_with_300();
        // A street out to the east of the town, which leaves the crew
        // with 100 m.
        assert!(draw(&mut sim, (800.0, 500.0), (1000.0, 500.0)));
        let left = 300 - 200;
        let click = |sim: &mut Sim, x: f32| {
            sim.road_preview(x, 300.0, REACH, false, true, SPEED);
            sim.road_click(x, 300.0, REACH, false, true, SPEED)
        };
        // A ramp from the ground out to the east of the town.
        assert!(!click(&mut sim, 900.0));
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 1);

        // Too long a ramp for the crew: nothing is built, and the tool
        // still draws from the same place up to the level chosen.
        assert!(!click(&mut sim, 1100.0));
        assert!(sim.preview_note().starts_with("Costs "));
        assert!(sim.road_drawing());
        assert_eq!((sim.road_level(), sim.budget()), (1, left));
        // The same for a ramp that is too steep to build.
        assert!(!click(&mut sim, 915.0));
        assert_eq!(sim.road_level(), 1);

        // A grid, a parallel road, an upgrade and a roundabout that the
        // crew cannot pay for do not stop the road being drawn either.
        let refused = |sim: &Sim| sim.preview_note().starts_with("Costs ");
        sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED);
        assert!(refused(&sim), "{}", sim.preview_note());
        assert!(!sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, REACH, true, SPEED));
        sim.parallel_preview(900.0, 520.0, 20.0, SPEED);
        assert!(refused(&sim), "{}", sim.preview_note());
        assert!(!sim.parallel_build(900.0, 520.0, 20.0, SPEED));
        // A block of street made an avenue costs 150 m.
        sim.set_road_lanes(2, 2);
        let block = [225.0, 150.0];
        sim.upgrade_preview(&block, REACH, SPEED);
        assert!(refused(&sim), "{}", sim.preview_note());
        assert!(!sim.upgrade_build(&block, REACH, SPEED));
        sim.set_road_lanes(1, 1);
        let (buildable, note, _) = ring(&mut sim, 825.0, 400.0);
        assert!(!buildable && note.starts_with("Costs "), "{note}");
        assert!(!sim.roundabout_build(825.0, 400.0, REACH, 1));
        assert!(sim.road_drawing());
        assert_eq!((sim.road_level(), sim.budget()), (1, left));

        // A day's pay later a shorter ramp is built, up to the level
        // chosen.
        sim.world
            .budget_mut()
            .end_day(1, 0, 0, Crossings::default());
        assert_eq!(sim.budget(), left + FLOOR as i32);
        assert!(click(&mut sim, 960.0), "{}", sim.preview_note());
        assert_eq!(sim.road_level(), 1);
        assert_eq!(sim.budget(), left + FLOOR as i32 - 180);
    }

    #[test]
    fn a_refused_road_leaves_the_buildings_and_what_can_be_redone() {
        let mut sim = demo_with_300();
        // Two streets out to the east, and the second taken back.
        assert!(draw(&mut sim, (800.0, 300.0), (900.0, 300.0)));
        assert!(draw(&mut sim, (800.0, 400.0), (950.0, 400.0)));
        assert!(sim.undo());
        assert_eq!(sim.budget(), 300 - 100);
        let (roads, buildings) = (sim.roads(), sim.buildings());

        // A road across a block of the town, through the buildings on two
        // sides of it, that the crew cannot pay for.
        sim.road_stop();
        sim.road_click(225.0, 150.0, REACH, true, false, SPEED);
        sim.road_preview(225.0, 450.0, REACH, true, false, SPEED);
        assert!(!sim.preview_buildable());
        assert!(!sim.preview_buildings().is_empty());
        assert!(!sim.road_click(225.0, 450.0, REACH, true, false, SPEED));
        sim.road_stop();

        // Nothing is pulled down, and the street taken back can still be
        // built again.
        assert_eq!((sim.roads(), sim.buildings()), (roads, buildings));
        assert_eq!(sim.budget(), 300 - 100);
        assert!(sim.can_redo());
        assert!(sim.redo());
        assert_eq!(sim.budget(), 300 - 250);
    }

    #[test]
    fn metres_can_be_added_to_the_budget_but_it_never_goes_below_zero() {
        let mut sim = open_ground();
        sim.add_budget(500);
        assert_eq!(sim.budget(), 300 + 500);
        sim.add_budget(-200);
        assert_eq!(sim.budget(), 300 + 300);
        sim.add_budget(-1_000_000);
        assert_eq!(sim.budget(), 0);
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
        assert_eq!(sim.budget(), 300);
    }

    #[test]
    fn the_last_day_is_laid_out_for_the_card_and_pays_the_crew() {
        let mut sim = crate::tests::hamlet_sim();
        // A fresh city starts with Level 1 deck; place a home and office so
        // workers have shifts on day 1.
        assert!(sim.build_place(120.0, 520.0, 0));
        assert!(sim.build_place(220.0, 490.0, 6));
        sim.build_end();
        // From dawn to the first midnight is three quarters of a day.
        for _ in 0..(0.75 * DAY / DT) as u32 + 1 {
            sim.step();
        }
        let day = sim.last_day();
        assert_eq!(day.len(), 8);
        // The gates are shut: no crossings and no toll.
        assert_eq!(day[4..], [0, 0, 0, 0]);
        let (workers, on_time, earned) = (day[1], day[2], day[3]);
        assert_eq!(day[0], 1);
        assert!(workers > 0 && on_time <= workers, "{day:?}");
        let for_on_time = (FOR_EACH_ON_TIME * on_time as f32).round() as u32;
        assert_eq!(earned, FLOOR + for_on_time, "{day:?}");
        let report = sim.town.city_finances(&sim.world);
        assert_eq!(report["days"][0]["assessment"]["maintenance"], 4);
        assert_eq!(sim.budget(), START + earned as i32 - 4);
    }

    #[test]
    fn missed_pay_is_only_the_difference_between_paid_and_possible_shifts() {
        let mut sim = Sim::generated(0);
        sim.set_free_build(false);
        sim.set_generated_play(true);
        assert_eq!(sim.missed_pay(), None);
        for (on_time, missed) in [(0, 205), (49, 9), (50, 5), (53, 2), (55, 0)] {
            sim.world
                .budget_mut()
                .end_day(2, 55, on_time, Crossings::default());
            let cash = sim.budget();
            assert_eq!(sim.missed_pay(), Some(missed));
            assert_eq!(sim.budget(), cash);
        }
        sim.set_generated_play(false);
        assert_eq!(sim.missed_pay(), None);
        sim.set_generated_play(true);
        sim.set_free_build(true);
        sim.world
            .budget_mut()
            .end_day(3, 55, 0, Crossings::default());
        sim.set_free_build(false);
        assert_eq!(sim.missed_pay(), None);
    }

    #[test]
    fn the_last_day_gives_its_crossings_and_their_toll_after_the_pay() {
        let mut sim = open_ground();
        sim.set_free_build(false);
        let crossings = Crossings {
            all: 6,
            in_good_time: 3,
            in_fair_time: 2,
        };
        sim.world.budget_mut().end_day(4, 10, 7, crossings);
        let earned = FLOOR + (FOR_EACH_ON_TIME * 7.0).round() as u32 + 8;
        assert_eq!(sim.last_day(), [4, 10, 7, earned, 6, 3, 2, 8]);
    }
}
