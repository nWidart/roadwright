//! Appearance is separate from traffic and the binary simulation save.
//! The browser keeps one number per building alongside the camera.
use crate::Sim;
use glam::Vec2;
use hecs::Entity;
use sim::town::{Building, Model, Town};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

#[derive(Default)]
pub(super) struct Designs {
    // Moving a building keeps its id. Undoing demolition can give the
    // building a new id on its original plot.
    standing: HashMap<Entity, i32>,
    plots: HashMap<(usize, u32, u32), i32>,
    next: i32,
    pub copied: Vec<i32>,
}

fn plot(model: Model, pos: Vec2) -> (usize, u32, u32) {
    (model.index(), pos.x.to_bits(), pos.y.to_bits())
}

impl Designs {
    pub fn remember(&mut self, id: Entity, model: Model, pos: Vec2, seed: i32) {
        self.standing.insert(id, seed);
        self.plots.insert(plot(model, pos), seed);
    }

    pub fn placed(&mut self, id: Entity, model: Model, pos: Vec2) {
        let seed = self.preview(model.index());
        self.remember(id, model, pos, seed);
        self.next = self.next.wrapping_add(1);
    }

    fn preview(&self, model: usize) -> i32 {
        self.next
            .wrapping_mul(101)
            .wrapping_add((model as i32).wrapping_mul(7919))
    }

    pub fn design(&self, id: Entity, model: Model, pos: Vec2) -> i32 {
        self.standing
            .get(&id)
            .or_else(|| self.plots.get(&plot(model, pos)))
            .copied()
            // Keep the original artwork of existing towns.
            .unwrap_or_else(|| {
                (f64::from(pos.x) * 31. + f64::from(pos.y) * 17. + 0.5).floor() as i32
            })
    }

    pub fn new(town: &Town) -> Self {
        Self {
            next: town.entities().query::<&Building>().iter().len() as i32,
            ..Self::default()
        }
    }
}

#[wasm_bindgen]
impl Sim {
    pub fn next_design(&self, model: usize) -> i32 {
        self.designs.preview(model)
    }

    pub fn moving_design(&self, id: &str) -> i32 {
        let Some(id) = id.parse().ok().and_then(Entity::from_bits) else {
            return 0;
        };
        self.town
            .entities()
            .get::<&Building>(id)
            .map_or(0, |b| self.designs.design(id, b.model, b.pos))
    }

    pub fn paste_designs(&self) -> Vec<i32> {
        self.designs.copied.clone()
    }

    /// The same order as buildings() and the saved building list.
    pub fn building_designs(&self) -> Vec<i32> {
        self.town
            .entities()
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, b)| self.designs.design(id, b.model, b.pos))
            .collect()
    }

    pub fn restore_designs(&mut self, seeds: &[i32]) {
        let mut buildings = self.town.entities().query::<(Entity, &Building)>();
        if seeds.len() != buildings.iter().len() {
            return;
        }
        for ((id, b), &seed) in buildings.iter().zip(seeds) {
            self.designs.remember(id, b.model, b.pos, seed);
        }
    }
}
