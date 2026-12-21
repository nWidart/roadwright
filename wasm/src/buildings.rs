//! Place, move, remove and draw buildings.

use super::catalogue::model_number;
use super::{Change, Sim, angle};
use glam::Vec2;
use hecs::Entity;
use sim::town;
use sim::town::{Building, Person, Site};
use std::collections::HashMap;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// Homes within the proposed building's noise or air pollution radius.
    pub fn homes_in_reach(&self, x: f32, y: f32, model: usize) -> u32 {
        let reach = model_number(model).map_or(0., town::reach);
        if reach <= 0. {
            return 0;
        }
        let centre = Vec2::new(x, y);
        let fades = self.town.generated_play();
        self.town
            .entities()
            .query::<&Building>()
            .iter()
            .filter(|b| b.kind == town::Kind::Residential)
            .filter(|b| {
                let distance = b.pos.distance(centre);
                if fades {
                    distance < reach
                } else {
                    distance <= reach
                }
            })
            .count() as u32
    }

    /// Where a building of `model` would go if the pointer were clicked at a
    /// point: x and y of its middle, the direction it faces, its width and
    /// depth, and 1 if it can be built there or 0 if not. Then its projected
    /// satisfaction (-1 if refused), seven deductions by PenaltyKind code,
    /// and x, y, air reach and noise reach for each nearby source.
    /// Empty if no road is near enough. `build_note` says what is wrong.
    pub fn build_preview(&mut self, x: f32, y: f32, model: usize) -> Vec<f32> {
        let Some(site) = self.site(x, y, model) else {
            self.build_note = "Put it beside a road.".to_string();
            return Vec::new();
        };
        let problem = self.town.problem(self.world.graph(), &site);
        self.show_site(site, problem, None)
    }

    pub fn move_preview(&mut self, id: &str, x: f32, y: f32) -> Vec<f32> {
        let moving = id.parse().ok().and_then(Entity::from_bits);
        let plan = moving.and_then(|id| {
            self.town
                .relocation(self.world.graph(), id, Vec2::new(x, y))
        });
        let Some((site, problem)) = plan else {
            self.build_note = "Choose a spot beside a road.".to_string();
            return Vec::new();
        };
        self.show_site(site, problem, moving)
    }

    pub fn move_building(&mut self, id: &str, x: f32, y: f32) -> bool {
        let Some(id) = id.parse().ok().and_then(Entity::from_bits) else {
            return false;
        };
        let Ok(original) = self.town.entities().get::<&Building>(id).map(|b| *b) else {
            return false;
        };
        if !self.town.relocate(self.world.graph(), id, Vec2::new(x, y)) {
            return false;
        }
        let seed = self.designs.design(id, original.model, original.pos);
        if let Ok(b) = self.town.entities().get::<&Building>(id) {
            self.designs.remember(id, b.model, b.pos, seed);
        }
        self.build_end()
    }

    fn show_site(
        &mut self,
        site: Site,
        problem: Option<town::NoSite>,
        moving: Option<Entity>,
    ) -> Vec<f32> {
        self.build_note = problem.map_or(String::new(), |problem| problem.to_string());
        let size = site.size;
        let (needs, sources) = self
            .town
            .site_outlook(&self.world, site, moving, problem.is_none());
        let mut preview = vec![
            site.pos.x,
            site.pos.y,
            angle(site.facing),
            size.x,
            size.y,
            problem.is_none() as u32 as f32,
            if problem.is_none() {
                town::satisfaction(&needs)
            } else {
                -1.
            },
        ];
        let mut costs = [0.; 7];
        for need in needs {
            costs[need.kind.code() as usize] += need.cost;
        }
        preview.extend(costs);
        for source in sources {
            preview.extend([source.pos.x, source.pos.y, source.air.1, source.noise.1]);
        }
        preview
    }

    /// Why the building last previewed cannot be built. Empty if it can.
    pub fn build_note(&self) -> String {
        self.build_note.clone()
    }

    /// Puts up a building of `model` beside the road nearest a point, if it
    /// can stand there. Part of one stroke until `build_end`. Returns
    /// whether it was built.
    pub fn build_place(&mut self, x: f32, y: f32, model: usize) -> bool {
        let Some(site) = self.site(x, y, model) else {
            return false;
        };
        let Ok(id) = self.town.place(self.world.graph(), site) else {
            return false;
        };
        self.designs.placed(id, site.model, site.pos);
        self.edit_revision += 1;
        true
    }

    /// Ends the stroke of building. Returns whether anything was built.
    pub fn build_end(&mut self) -> bool {
        let changed = self.town.end_stroke();
        if changed {
            self.record(Change::Buildings);
        }
        changed
    }

    /// The first five values of `build_preview` and the model number of the
    /// building at this point. Empty if there is none.
    pub fn building_at(&self, x: f32, y: f32) -> Vec<f32> {
        let building = self.town.building_at(Vec2::new(x, y));
        let found = building.and_then(|id| self.town.entities().get::<&Building>(id).ok());
        found.map_or(Vec::new(), |building| {
            let size = building.size;
            vec![
                building.pos.x,
                building.pos.y,
                angle(building.facing),
                size.x,
                size.y,
                building.model.index() as f32,
            ]
        })
    }

    /// Pulls down the building at a point. Those who live in it leave town.
    /// Returns whether there was one.
    pub fn demolish_building(&mut self, x: f32, y: f32) -> bool {
        let building = self.town.building_at(Vec2::new(x, y));
        let (graph, tick) = (self.world.graph(), self.world.tick());
        building.is_some_and(|building| self.town.remove(graph, building, tick)) && self.build_end()
    }

    fn site(&self, x: f32, y: f32, model: usize) -> Option<Site> {
        self.town
            .site_near(self.world.graph(), Vec2::new(x, y), model_number(model)?)
    }

    /// Goes up every time a building goes up, comes down or turns to face
    /// another road. `buildings()` is the same until then.
    pub fn building_changes(&self) -> u32 {
        self.town.building_changes()
    }

    /// How many homes the town has put up by itself, then x and y of the
    /// middle of the last one.
    pub fn homes_grown(&self) -> Vec<f32> {
        let (count, at) = self.town.homes_grown();
        vec![count as f32, at.x, at.y]
    }

    /// Every building: x and y of its middle, the direction it faces in
    /// radians clockwise from the x axis, the number of its model, and its
    /// actual width and depth in metres (which adapt for terrain extractors).
    pub fn buildings(&self) -> Vec<f32> {
        let mut buildings = self.town.entities().query::<&Building>();
        buildings
            .iter()
            .flat_map(|building| {
                [
                    building.pos.x,
                    building.pos.y,
                    angle(building.facing),
                    building.model.index() as f32,
                    building.size.x,
                    building.size.y,
                ]
            })
            .collect()
    }

    /// Plot keys in the same order as buildings().
    pub fn parking_plots(&self) -> Vec<u32> {
        self.town
            .entities()
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, _)| id.id())
            .collect()
    }

    /// One occupancy marker per person inside, as plot and paint pairs.
    pub fn parked_people(&self) -> Vec<u32> {
        self.town
            .entities()
            .query::<(Entity, &Person)>()
            .iter()
            .filter_map(|(id, p)| {
                if let town::Place::At(at) = p.place {
                    Some([at.id(), id.id()])
                } else {
                    None
                }
            })
            .flatten()
            .collect()
    }

    /// Plot, paint, class, last road x, y, heading and arrival time.
    pub fn parking_arrivals(&self) -> Vec<f32> {
        self.parking
            .iter()
            .filter(|(id, _)| self.town.entities().contains(*id))
            .flat_map(|(_, row)| *row)
            .collect()
    }

    /// How happy the people who live in each building are on average, from
    /// 0 to 1, in the order of `buildings()`. -1 where nobody lives.
    pub fn building_moods(&self) -> Vec<f32> {
        let mut moods: HashMap<Entity, (f32, u32)> = HashMap::new();
        for person in self.town.entities().query::<&Person>().iter() {
            let home = moods.entry(person.home).or_default();
            home.0 += self.town.mood(person, &self.world);
            home.1 += 1;
        }
        let mut buildings = self.town.entities().query::<(Entity, &Building)>();
        buildings
            .iter()
            .map(|(id, _)| {
                moods
                    .get(&id)
                    .map_or(-1.0, |&(sum, count)| sum / count as f32)
            })
            .collect()
    }

    /// The places of work that have closed, as nobody came to work there,
    /// by their place in the order of `buildings()`.
    pub fn closed_buildings(&self) -> Vec<u32> {
        let mut buildings = self.town.entities().query::<&Building>();
        (buildings.iter().enumerate())
            .filter(|(_, building)| building.closed())
            .map(|(at, _)| at as u32)
            .collect()
    }

    /// Check that a move or demolition still targets the building in the preview.
    pub fn building_key_at(&self, x: f32, y: f32) -> Option<String> {
        self.town
            .building_at(Vec2::new(x, y))
            .map(|id| id.to_bits().get().to_string())
    }
}
