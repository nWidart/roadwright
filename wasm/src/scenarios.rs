use crate::Sim;
use sim::town::Town;
use sim::world::World;
use wasm_bindgen::prelude::*;

impl Sim {
    pub fn river_worker(&self, status: &sim::town::MissionStatus) -> Option<String> {
        self.town
            .river_worker(self.world.tick(), status)
            .map(|id| id.to_bits().to_string())
    }

    pub fn has_bridge(&self) -> bool {
        let graph = self.world.graph();
        graph.live_segments().any(|id| {
            !graph
                .terrain()
                .over_water(&graph.segment(id).centre)
                .is_empty()
        })
    }

    pub fn opening_trip(
        &self,
        status: &sim::town::MissionStatus,
    ) -> Option<sim::town::OpeningTrip> {
        self.town.opening_trip(self.world.tick(), status)
    }
}

#[wasm_bindgen]
impl Sim {
    pub fn scenario(name: &str) -> Option<Sim> {
        let (graph, town) = Town::scenario(name)?;
        Some(Sim::game(World::new(graph), town))
    }

    pub fn scenario_name(&self) -> String {
        self.town.scenario_name().into()
    }
}

#[cfg(test)]
mod tests {
    use crate::Sim;
    use sim::maps::DEMO_STREET_SPEED;

    fn start(name: &str) -> Sim {
        let sim = Sim::scenario(name).unwrap();
        assert_eq!(sim.scenario_name(), name);
        assert!(sim.deck_enabled() && !sim.free_build() && !sim.can_undo());
        assert_eq!(sim.budget(), Sim::new().budget());
        assert!(sim.deck_counts().iter().all(|&count| count == 0));
        sim
    }

    fn road(sim: &mut Sim, (x, y, end_x, end_y): (i32, i32, i32, i32)) {
        let click = |sim: &mut Sim, x, y| {
            sim.road_click(x as f32, y as f32, 4., false, true, DEMO_STREET_SPEED)
        };
        click(sim, x, y);
        assert!(click(sim, end_x, end_y), "{}", sim.preview_note());
        sim.road_stop();
    }

    #[test]
    fn opening_the_bridge_after_move_in_brings_one_real_departure_forward() {
        let mut sim = start("river");
        for _ in 0..50 {
            sim.step();
        }
        assert!(sim.river_worker(&sim.mission_status()).is_none());
        road(&mut sim, (130, 270, 370, 270));
        for _ in 0..100 {
            sim.step();
        }
        let status = sim.mission_status();
        assert_eq!(status.challenge.as_ref().unwrap().tally, "0/6");
        let id = sim.river_worker(&status).unwrap();
        assert!(sim.pick_by_id(&id));
        assert!(!sim.inspect_route().is_empty());
        let loaded = Sim::load(&sim.save()).unwrap();
        assert_eq!(loaded.river_worker(&loaded.mission_status()), Some(id));
    }

    #[test]
    fn trees_stay_out_of_the_scenario_river() {
        let sim = start("river");
        let trees = sim.trees();
        assert!(!trees.is_empty());
        for &[x, y, _] in trees.as_chunks::<3>().0 {
            assert_ne!(sim.ground_at(x, y), 1);
        }
    }

    #[test]
    fn commute_hint_picks_a_worker_only_when_there_is_one() {
        assert!(Sim::new().block_commuter().is_empty());
        let mut sim = start("river");
        road(&mut sim, (130, 400, 370, 400));
        for _ in 0..5000 {
            sim.step();
        }
        let worker = sim.block_commuter();
        assert!(sim.pick_by_id(&worker));
        assert!(!sim.inspect_marks().is_empty());
    }

    #[test]
    fn only_a_scenario_replaces_the_opening_challenge() {
        assert!(Sim::scenario("unknown").is_none());
        for sim in [Sim::new(), Sim::made_up(42)] {
            assert_eq!(sim.scenario_name(), "");
            assert!(sim.mission_card().contains("across two blocks"));
        }
        for (name, goal) in [
            ("river", "river"),
            ("freight", "deliveries"),
            ("peak", "on time"),
        ] {
            let mut sim = start(name);
            for _ in 0..5000 {
                sim.step();
            }
            let challenge = sim.town.mission_status(&sim.world).challenge.unwrap();
            assert!(challenge.goal.contains(goal));
            assert!(!challenge.done && challenge.tally.starts_with("0/"));
            assert_eq!(sim.city_level(), 1);
        }
    }

    #[test]
    fn local_trips_after_a_move_do_not_count_as_crossings_or_long_hauls() {
        for (name, x, y, new_x, new_y) in [
            ("river", 385., 345., 145., 350.),
            ("freight", 15., 285., 515., 350.),
        ] {
            let mut sim = start(name);
            let id = sim.town.building_at(glam::Vec2::new(x, y)).unwrap();
            let id = id.to_bits().to_string();
            assert!(sim.move_building(&id, new_x, new_y));
            assert!(sim.undo() && sim.redo());
            if name == "freight" {
                // A worker can now reach a farm and a shop beside it.
                let home = sim.town.building_at(glam::Vec2::new(15., 315.)).unwrap();
                assert!(sim.move_building(&home.to_bits().to_string(), 515., 450.));
            }
            for _ in 0..7200 {
                sim.step();
            }
            let status = sim.town.mission_status(&sim.world);
            assert!(status.completed > 0);
            if name == "freight" {
                assert!(sim.delivery_count() > 0);
            }
            assert_eq!(status.challenge.unwrap().tally, "0/6");
        }
    }

    #[test]
    fn a_delivered_load_stays_at_the_shop_briefly() {
        let mut sim = start("freight");
        road(&mut sim, (160, 300, 530, 300));
        road(&mut sim, (160, 520, 530, 520));
        for _ in 0..7200 {
            sim.step();
            if sim.delivery_count() == 0 {
                continue;
            }
            let rows = sim.parking_arrivals();
            let load = rows.as_chunks::<7>().0.iter().find(|r| r[2] == 2.).unwrap();
            let index = sim
                .parking_plots()
                .iter()
                .position(|&id| id == load[0] as u32)
                .unwrap();
            assert_eq!(
                sim.buildings()[index * 6 + 3],
                sim::town::Model::SmallCommercial.index() as f32
            );
            for _ in 0..190 {
                sim.step();
            }
            assert!(!sim.parking_arrivals().as_chunks::<7>().0.contains(load));
            return;
        }
        panic!("no delivery reached a shop");
    }

    #[test]
    fn two_street_layouts_can_finish_each_scenario_and_keep_playing() {
        for (name, links) in [
            ("river", vec![(130, 400, 370, 400)]),
            ("river", vec![(130, 270, 370, 270), (130, 530, 370, 530)]),
            ("freight", vec![(160, 300, 530, 300), (160, 520, 530, 520)]),
            ("freight", vec![(160, 300, 160, 520), (160, 410, 530, 410)]),
            ("peak", vec![(110, 290, 60, 480), (390, 290, 440, 480)]),
            ("peak", vec![(215, 480, 285, 480), (250, 480, 250, 290)]),
        ] {
            let mut sim = start(name);
            let plots = sim.buildings().len();
            for link in links {
                road(&mut sim, link);
            }
            assert_eq!(sim.buildings().len(), plots, "{name}");
            assert!(sim.budget() > 0 && sim.budget() < Sim::new().budget());
            assert!(sim.undo() && sim.redo());
            assert_eq!(!sim.bridges().is_empty(), name == "river");
            let mut resumed = false;
            for step in 0..14400 {
                sim.step();
                if sim.city_level() > 1 {
                    break;
                }
                if !resumed && step % 20 == 0 {
                    let goal = sim.town.mission_status(&sim.world).challenge.unwrap();
                    if !goal.done && !goal.tally.starts_with("0/") {
                        sim = Sim::load(&sim.save()).unwrap();
                        assert_eq!(sim.scenario_name(), name);
                        assert_eq!(sim.town.mission_status(&sim.world).challenge.unwrap(), goal);
                        resumed = true;
                    }
                }
            }
            assert_eq!(sim.city_level(), 2, "{name}: {}", sim.mission_card());
            assert!(resumed);
            let loaded = Sim::load(&sim.save()).unwrap();
            assert_eq!(loaded.scenario_name(), name);
            assert!(loaded.mission_card().contains("40% of workers on time"));
            assert!(loaded.deck_counts().iter().any(|&count| count > 0));
        }
    }
}
