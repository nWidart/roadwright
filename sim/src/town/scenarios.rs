//! Opening challenges. After Level 1 these towns grow like any other.

use super::missions::Challenge;
use super::{Entity, Graph, Kind, Model, Person, Town, Vec2, day};
use crate::maps;
use crate::save::{saved, saved_as_choice};
use crate::terrain::River;

#[derive(Clone, Copy, PartialEq)]
enum Map {
    River,
    Freight,
    Peak,
}

#[derive(Clone, Copy)]
pub(super) struct Scenario {
    map: Map,
    loads: u32,
}

saved_as_choice!(Map: [Map::River, Map::Freight, Map::Peak]);
saved!(Scenario { map, loads });

// The river runs the full height of the starting tile, with this line
// under water all the way. A drive between banks must cross it.
const CHANNEL: f32 = 250.;

impl Town {
    pub fn scenario_name(&self) -> &'static str {
        match self.scenario.map(|s| s.map) {
            Some(Map::River) => "river",
            Some(Map::Freight) => "freight",
            Some(Map::Peak) => "peak",
            None => "",
        }
    }

    /// The streets and buildings are part of the starting map. They can be
    /// moved or taken down, but there is no opening move to undo.
    pub fn scenario(name: &str) -> Option<(Graph, Self)> {
        use Model::{
            Farm, SmallCommercial as Shop, SmallOffice as Office, SmallResidential as Home,
        };
        let mut graph = maps::hamlet();
        let mut plots = Vec::new();
        let mut street = |x, y, end_x, end_y| {
            let from = graph.add_node(x as f32, y as f32);
            let to = graph.add_node(end_x as f32, end_y as f32);
            graph.add_road(from, to, maps::DEMO_STREET_SPEED);
        };
        let map = match name {
            "river" => {
                street(130, 270, 130, 530);
                street(370, 270, 370, 530);
                graph.terrain_mut().rivers = vec![River {
                    line: vec![
                        Vec2::new(240., -600.),
                        Vec2::new(258., 210.),
                        Vec2::new(242., 420.),
                        Vec2::new(260., 690.),
                        Vec2::new(240., 1400.),
                    ],
                    width: 52.,
                }];
                for y in [305, 345, 385, 445, 485] {
                    plots.push((Home, 115, y));
                }
                plots.extend([
                    (Shop, 385, 305),
                    (Office, 385, 345),
                    (Shop, 385, 385),
                    (Farm, 390, 465),
                ]);
                Map::River
            }
            "freight" => {
                street(-20, 300, 160, 300);
                street(-20, 520, 160, 520);
                street(530, 250, 530, 570);
                for x in [15, 55, 95] {
                    plots.push((Home, x, 535));
                    plots.push((Shop, x, 285));
                }
                plots.extend([
                    (Home, 15, 315),
                    (Home, 95, 315),
                    (Farm, 550, 345),
                    (Farm, 550, 475),
                ]);
                Map::Freight
            }
            "peak" => {
                street(110, 290, 390, 290);
                street(60, 480, 215, 480);
                street(285, 480, 440, 480);
                for x in [150, 190, 230, 270, 310, 350] {
                    plots.push((Office, x, 275));
                }
                for x in [85, 120, 155, 190, 310, 345, 380, 415] {
                    plots.push((Home, x, 495));
                }
                Map::Peak
            }
            _ => return None,
        };
        let mut town = Self::new();
        town.deck_enabled = true;
        town.scenario = Some(Scenario { map, loads: 0 });
        for (model, x, y) in plots {
            // Admin tuning can change the sizes. Leave any building that
            // no longer fits in the player's deck.
            let point = Vec2::new(x as f32, y as f32);
            if let Some(site) = town.site_near(&graph, point, model)
                && town.problem(&graph, &site).is_none()
            {
                town.put_up(&graph, site);
            } else {
                town.deck[model.index()] += 1;
            }
        }
        Some((graph, town))
    }

    pub(super) fn count_farm_delivery(&mut self, from: Entity, to: Entity) {
        if self.level == 1
            && let Some(mut scenario) = self.scenario
            && scenario.map == Map::Freight
            && let Some((farm, shop)) = self.building(from).zip(self.building(to))
            && farm.model == Model::Farm
            && shop.kind == Kind::Commercial
            && farm.pos.x - shop.pos.x >= 250.
        {
            scenario.loads = scenario.loads.saturating_add(1);
            self.scenario = Some(scenario);
        }
    }
}

impl Scenario {
    pub(super) fn challenge(self, town: &Town, tick: u64) -> Challenge {
        let (goal, count, target) = match self.map {
            Map::River => {
                let commuters = town
                    .entities
                    .query::<&Person>()
                    .iter()
                    .filter(|p| p.commute_measured())
                    .filter_map(|p| town.building(p.home).zip(town.building(p.work?)))
                    .filter(|(home, job)| (home.pos.x < CHANNEL) != (job.pos.x < CHANNEL))
                    .count();
                ("Workers across the river", commuters as u32, 6)
            }
            Map::Freight => ("Farm deliveries 250 m west", self.loads, 6),
            Map::Peak => {
                let today = day(tick);
                let on_time = town
                    .entities
                    .query::<&Person>()
                    .iter()
                    .filter(|p| p.shift_on(today) == Some(true))
                    .filter_map(|p| town.building(p.work?))
                    .filter(|job| job.kind == Kind::Office)
                    .count();
                ("Office shifts on time today", on_time as u32, 8)
            }
        };
        Challenge {
            goal,
            done: count >= target,
            tally: format!("{count}/{target}"),
        }
    }
}
