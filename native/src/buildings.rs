//! Building previews and edits use the same site, deck and undo rules as the web game.
use super::{Game, PlacingNotes};
use sim_wasm::{Sim, model_count, model_facts, model_kind, model_name, model_reach};
use std::fmt::Write;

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
    pub design: i32,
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
    pub sources: Vec<BuildingInfluence>,
    /// The labels of the web. Nothing after a release or with no plot.
    #[uniffi(default = None)]
    pub placing: Option<PlacingNotes>,
}

#[derive(uniffi::Record)]
pub struct BuildingInfluence {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub noise: bool,
    pub active: bool,
}

// Limit ink in crowded districts, never the simulation's deductions. Keep
// the nearest four of each kind, favouring circles that reach the plot.
fn rings(cx: f32, cy: f32, nearby: &[f32]) -> Vec<BuildingInfluence> {
    const LIMIT: usize = 4;
    let mut result = Vec::new();
    for noise in [false, true] {
        let mut candidates = Vec::new();
        for &[x, y, air, sound] in nearby.as_chunks::<4>().0 {
            let radius = if noise { sound } else { air };
            if radius <= 0. {
                continue;
            }
            let distance = (cx - x).hypot(cy - y);
            let active = if noise {
                distance <= radius
            } else {
                distance < radius
            };
            candidates.push((
                distance,
                BuildingInfluence {
                    x,
                    y,
                    radius,
                    noise,
                    active,
                },
            ));
        }
        if candidates.len() > LIMIT {
            candidates.select_nth_unstable_by(LIMIT, |(da, a), (db, b)| {
                b.active.cmp(&a.active).then(da.total_cmp(db))
            });
        }
        result.extend(candidates.into_iter().take(LIMIT).map(|(_, ring)| ring));
    }
    result
}

// Use the web preview's float values as JS numbers before rounding to points.
fn points(value: f32) -> u32 {
    (f64::from(value) * 100.).round() as u32
}

fn outlook(score: f32, costs: &[f32; 7], sources: &[BuildingInfluence], homes: u32) -> String {
    let mut note = format!("Est. satisfaction {}%", points(score));
    if homes > 0 {
        let noun = if homes == 1 { "home" } else { "homes" };
        note += &format!(" · {homes} {noun} nearby");
    }
    let mut line = |causes: &[(&str, f32, bool)]| {
        let mut separator = "\n";
        for &(name, cost, exposed) in causes {
            if cost <= 0. && !exposed {
                continue;
            }
            note += separator;
            note += name;
            separator = " · ";
            if cost > 0. {
                match points(cost) {
                    0 => note += " −<1",
                    loss => write!(note, " −{loss}").unwrap(),
                }
            }
        }
    };
    let air = sources.iter().any(|r| r.active && !r.noise);
    let noisy = sources.iter().any(|r| r.active && r.noise);
    // The total includes traffic, even when there is no building in earshot.
    let noise = if noisy { "Noise" } else { "Road noise" };
    line(&[("Air pollution", costs[5], air), (noise, costs[6], noisy)]);
    line(&[
        ("Shops", costs[0], false),
        ("Work access", costs[1], false),
        ("Town access", costs[2], false),
        ("Workers", costs[3], false),
        ("Supply", costs[4], false),
    ]);
    note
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
        plot: Plot {
            design: sim.moving_design(&key),
            x,
            y,
            facing,
            width,
            depth,
            model: model as u32,
        },
        key,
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
        if commit {
            state.cancel();
        } else {
            state.clear_preview();
        }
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
        let [cx, cy, facing, width, depth, valid, score, ref detail @ ..] = site[..] else {
            return refuse(&sim.build_note());
        };
        let plot = Plot {
            design: source
                .as_ref()
                .map_or_else(|| sim.next_design(index), |old| old.plot.design),
            x: cx,
            y: cy,
            facing,
            width,
            depth,
            model,
        };
        let placing = (!commit).then(|| PlacingNotes::read(sim, &site, index, source.is_some()));
        let mut allowed = valid == 1.;
        let mut note = sim.build_note();
        let mut sources = Vec::new();
        if allowed && commit {
            allowed = match source {
                Some(old) => sim.move_building(&old.key, x, y),
                None => sim.build_place(x, y, index) && sim.build_end(),
            };
            if !allowed {
                note = "Choose another spot.".into();
            }
        } else if allowed {
            // build_preview and move_preview return seven PenaltyKind costs
            // followed by (x, y, air reach, noise reach) for each building.
            let Some((costs, nearby)) = detail.split_first_chunk::<7>() else {
                return refuse("Choose another spot.");
            };
            sources = rings(cx, cy, nearby);
            note = outlook(score, costs, &sources, sim.homes_in_reach(cx, cy, index));
            // The placement button already names the model. Move does not.
            if source.is_some() {
                note = format!("{} · {note}", model_name(index));
            }
        }
        BuildingSite {
            plot: Some(plot),
            allowed,
            note,
            reach: model_reach(index),
            sources,
            placing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::catalogue::Model;

    #[test]
    fn costs_are_points_and_exposure_alone_does_not_imply_a_loss() {
        let sources = rings(0., 0., &[10., 0., 10., 10.]);
        let costs = [0.2, 0.3, 0.125, 0., 0., 0., 0.];
        assert_eq!(
            outlook(0.375, &costs, &sources, 0),
            "Est. satisfaction 38%\nNoise\nShops −20 · Work access −30 · Town access −13"
        );
        let costs = [0., 0., 0., 0.003, 0.25, 0., 0.];
        assert_eq!(
            outlook(0.747, &costs, &[], 1),
            "Est. satisfaction 75% · 1 home nearby\nWorkers −<1 · Supply −25"
        );
    }

    #[test]
    fn many_nearby_noises_do_not_hide_air_or_an_active_source() {
        let mut nearby = vec![100., 0., 120., 110.];
        for x in 1..30 {
            nearby.extend([x as f32, 0., 0., 0.5]);
        }
        let sources = rings(0., 0., &nearby);
        assert_eq!(sources.len(), 5);
        assert!(sources.iter().any(|r| r.active && !r.noise));
        assert!(sources.iter().any(|r| r.active && r.noise));
    }

    fn street(speed: f32) -> Game {
        let mut sim = Sim::new();
        sim.set_free_build(true);
        sim.set_deck_enabled(false);
        sim.road_click(400., 500., 6., false, true, speed / 3.6);
        assert!(sim.road_click(650., 500., 6., false, true, speed / 3.6));
        Game::with(sim)
    }

    #[test]
    fn fast_road_costs_points_without_a_noisy_building() {
        let game = street(90.);
        let preview = game.building_site(470., 485., 0, None, false);
        assert!(preview.allowed, "{}", preview.note);
        assert_eq!(preview.note, "Est. satisfaction 96%\nRoad noise −4");
        assert!(preview.sources.is_empty());
    }

    #[test]
    fn placing_and_moving_use_the_new_site_and_ignore_the_old_source() {
        let game = street(30.);
        game.enable_orbit();
        let mill = Model::SteelMill.index() as u32;
        let built = game.building_site(460., 525., mill, None, true);
        assert!(built.allowed, "{}", built.note);
        assert!(built.sources.is_empty());
        let plot = built.plot.unwrap();
        let source = game.building_target(plot.x, plot.y).unwrap();
        assert_eq!(game.map().orbit.unwrap().designs, [plot.design]);
        assert_eq!(source.plot.design, plot.design);
        let moved = game.building_site(520., 525., mill, Some(source), false);
        assert!(
            moved.allowed && !moved.note.contains("Noise"),
            "{}",
            moved.note
        );
        assert_eq!(moved.plot.unwrap().design, plot.design);
        assert!(moved.sources.is_empty());
        let blocked = game.building_site(460., 525., 0, None, false);
        assert!(!blocked.allowed && !blocked.note.is_empty() && blocked.sources.is_empty());
        let home = game.building_site(460., 485., 0, None, false);
        assert_eq!(home.sources.len(), 2);
        let ring = &home.sources[0];
        assert_eq!(
            (ring.x, ring.y, ring.radius, home.sources[1].radius),
            (plot.x, plot.y, 170., 120.)
        );
        assert_eq!(
            home.note,
            "Est. satisfaction 41%\nAir pollution −29 · Noise −30"
        );
        assert!(game.building_site(600., 485., 0, None, true).allowed);
        let old = game.building_target(600., 490.).unwrap();
        let moved = game.building_site(460., 485., 0, Some(old), false);
        assert_eq!(moved.note, format!("Small residential · {}", home.note));
    }
}
