//! Building previews and edits use the same site, deck and undo rules as the web game.
use super::Game;
use sim_wasm::{Sim, model_count, model_facts, model_kind, model_name, model_reach};

#[derive(uniffi::Record)]
pub struct BuildingChoice {
    pub model: u32,
    pub name: String,
    pub kind: u32,
    pub facts: String,
    pub remaining: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Plot {
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub width: f32,
    pub depth: f32,
    pub model: u32,
}

#[derive(Clone, PartialEq, uniffi::Record)]
pub struct BuildingTarget {
    pub key: String,
    pub plot: Plot,
}

#[derive(Default, uniffi::Record)]
pub struct BuildingSite {
    pub plot: Option<Plot>,
    pub allowed: bool,
    pub note: String,
    pub reach: f32,
}

fn target(sim: &Sim, x: f32, y: f32) -> Option<BuildingTarget> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let key = sim.building_key_at(x, y)?;
    let [x, y, facing, width, depth, model] = sim.building_at(x, y)[..] else {
        return None;
    };
    Some(BuildingTarget {
        key,
        plot: Plot {
            x,
            y,
            facing,
            width,
            depth,
            model: model as u32,
        },
    })
}

impl BuildingTarget {
    fn current(&self, sim: &Sim) -> bool {
        target(sim, self.plot.x, self.plot.y).as_ref() == Some(self)
    }
}

#[uniffi::export]
impl Game {
    pub fn building_catalogue(&self) -> Vec<BuildingChoice> {
        let state = self.0.lock().unwrap();
        let counts = state.sim.deck_enabled().then(|| state.sim.deck_counts());
        (0..model_count())
            .map(|i| BuildingChoice {
                model: i as u32,
                name: model_name(i),
                kind: model_kind(i),
                facts: model_facts(i),
                remaining: counts.as_ref().map(|cards| cards[i]),
            })
            .collect()
    }

    pub fn allow_all_buildings(&self) {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        state.sim.set_deck_enabled(false);
    }

    pub fn building_target(&self, x: f32, y: f32) -> Option<BuildingTarget> {
        target(&self.0.lock().unwrap().sim, x, y)
    }

    pub fn remove_building(&self, source: BuildingTarget) -> bool {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        source.current(&state.sim) && state.sim.demolish_building(source.plot.x, source.plot.y)
    }

    // Recheck the position on release under the same lock as the edit.
    pub fn building_site(
        &self,
        x: f32,
        y: f32,
        model: u32,
        source: Option<BuildingTarget>,
        commit: bool,
    ) -> BuildingSite {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        let sim = &mut state.sim;
        let refuse = |note: &str| BuildingSite {
            note: note.into(),
            ..Default::default()
        };
        let index = model as usize;
        if !x.is_finite() || !y.is_finite() || index >= model_count() {
            return refuse("Choose a building and a spot on the map.");
        }
        let site = if let Some(old) = &source {
            if old.plot.model != model || !old.current(sim) {
                return refuse("Choose the building again.");
            }
            sim.move_preview(&old.key, x, y)
        } else {
            if sim.deck_enabled() && sim.deck_counts()[index] == 0 {
                return refuse("None left in the building deck.");
            }
            sim.build_preview(x, y, index)
        };
        let [cx, cy, facing, width, depth, valid, score, ..] = site[..] else {
            return refuse(&sim.build_note());
        };
        let plot = Plot {
            x: cx,
            y: cy,
            facing,
            width,
            depth,
            model,
        };
        let mut allowed = valid == 1.;
        let mut note = sim.build_note();
        if allowed && commit {
            allowed = match source {
                Some(old) => sim.move_building(&old.key, x, y),
                None => sim.build_place(x, y, index) && sim.build_end(),
            };
            if !allowed {
                note = "Choose another spot.".into();
            }
        } else if allowed {
            note = format!(
                "{} · Est. satisfaction {:.0}%",
                model_name(index),
                score * 100.
            );
            let homes = sim.homes_in_reach(cx, cy, index);
            if homes > 0 {
                note += &format!(
                    " · {homes} {} nearby",
                    if homes == 1 { "home" } else { "homes" }
                );
            }
        }
        BuildingSite {
            plot: Some(plot),
            allowed,
            note,
            reach: model_reach(index),
        }
    }
}
