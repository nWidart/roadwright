//! What the web says while a building is placed or moved, and a row of
//! buildings put up in one drag. Follows tools/construction.ts and
//! tools/influences.ts.
use crate::{
    Game,
    environment::potential,
    previews::pieces,
    words::{count, round},
};
use sim_wasm::{Sim, model_count, model_facts, model_name, model_reach};

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum ChipTone {
    Plain,
    Score,
    Air,
    Noise,
}

/// A label beside the plot.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlacingChip {
    pub text: String,
    pub tone: ChipTone,
}

/// How far the effect of a building at full work reaches, for a thin circle
/// round the plot. While the air or noise layer is open, draw only that one.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PlacingReach {
    pub radius: f32,
    pub noise: bool,
}

#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct PlacingNotes {
    /// The name first, then what it would mean here. When refused, only why.
    pub chips: Vec<PlacingChip>,
    /// Empty where the town plays by the old rules, which draw
    /// `BuildingSite.sources` instead.
    pub reach: Vec<PlacingReach>,
}

fn chip(text: impl Into<String>, tone: ChipTone) -> PlacingChip {
    PlacingChip {
        text: text.into(),
        tone,
    }
}

/// The points that a cost takes away, with a space before it.
pub(crate) fn loss(cost: f32) -> String {
    if cost <= 0. {
        return String::new();
    }
    match round(f64::from(cost) * 100.) {
        0. => " −<1".into(),
        points => format!(" −{points}"),
    }
}

/// `site` is laid out as `Sim::build_preview` gives it.
fn outlook(site: &[f32], generated: bool) -> Vec<PlacingChip> {
    let score = round(f64::from(site[6]) * 100.);
    let mut chips = vec![chip(format!("Est. satisfaction {score}%"), ChipTone::Score)];
    let costs = &site[7..14];
    let (mut air, mut noise) = (costs[5] > 0., costs[6] > 0.);
    for &[x, y, reach, loud] in site[14..].as_chunks::<4>().0 {
        let away = f64::from(x - site[0]).hypot(f64::from(y - site[1]));
        let (reach, loud) = (f64::from(reach), f64::from(loud));
        air |= away < reach;
        // The field fades to nothing at its edge. The old circle does not.
        noise |= away < loud || (!generated && loud > 0. && away == loud);
    }
    if air {
        chips.push(chip(
            "Air pollution".to_owned() + &loss(costs[5]),
            ChipTone::Air,
        ));
    }
    if noise {
        let name = if generated { "Est. noise" } else { "Noise" };
        chips.push(chip(name.to_owned() + &loss(costs[6]), ChipTone::Noise));
    }
    for (name, &cost) in ["Shops", "Work access", "Town access", "Workers", "Supply"]
        .iter()
        .zip(costs)
    {
        if cost > 0. {
            chips.push(chip((*name).to_owned() + &loss(cost), ChipTone::Plain));
        }
    }
    chips
}

impl PlacingNotes {
    /// Call it right after `build_preview` or `move_preview` gave `site`.
    /// `homes` is how many are in reach of it there.
    pub(crate) fn read(sim: &Sim, site: &[f32], model: usize, homes: u32, moving: bool) -> Self {
        if site.len() < 14 || site[5] != 1. {
            return Self {
                chips: vec![chip(sim.build_note(), ChipTone::Plain)],
                reach: Vec::new(),
            };
        }
        let generated = sim.generated_play();
        let name = model_name(model);
        let mut chips = vec![chip(
            if moving { format!("Move {name}") } else { name },
            ChipTone::Plain,
        )];
        let mut reach = Vec::new();
        if model_reach(model) > 0. {
            if homes > 0 {
                let homes = count(homes, "home", "homes");
                chips.push(chip(format!("{homes} in range"), ChipTone::Noise));
            }
            if let Some(spec) = potential(model).filter(|_| generated) {
                for (word, tone, radius) in [
                    ("air", ChipTone::Air, spec.air_radius),
                    ("noise", ChipTone::Noise, spec.noise_radius),
                ] {
                    if radius > 0. {
                        chips.push(chip(format!("Potential {word} · {radius} m"), tone));
                        let noise = tone == ChipTone::Noise;
                        reach.push(PlacingReach { radius, noise });
                    }
                }
            }
        }
        chips.extend(outlook(site, generated));
        if moving {
            chips.push(chip("Free", ChipTone::Plain));
        } else if sim.deck_enabled() {
            let facts = model_facts(model);
            let facts = pieces(&facts).into_iter();
            chips.extend(facts.map(|fact| chip(fact, ChipTone::Plain)));
        }
        Self { chips, reach }
    }
}

/// Buildings going up in one drag along a road.
pub(crate) struct Row {
    model: usize,
    placed: u32,
}

impl Row {
    fn said(self) -> String {
        match self.placed {
            1 => format!("{} built", model_name(self.model)),
            n => format!("{n} buildings built"),
        }
    }
}

#[derive(uniffi::Record)]
pub struct BuildingRow {
    /// One went up at this point. In a drag, say nothing when none did.
    pub built: bool,
    /// How many went up since the finger came down.
    pub placed: u32,
    /// The name, then `3 put up`.
    pub chips: Vec<String>,
    /// Cards of this model left, when the town has a deck.
    pub remaining: Option<u32>,
}

#[uniffi::export]
impl Game {
    /// Put up a building beside the road nearest a point, as part of one
    /// drag. Call it where the finger comes down and at each move. Places
    /// with no room are skipped. End the drag with `end_building_row`. All
    /// that went up is then one step of undo. Any other edit ends it too.
    /// A preview does not, nor does the town running on.
    pub fn place_in_row(&self, x: f32, y: f32, model: u32) -> Option<BuildingRow> {
        let model = model as usize;
        if !x.is_finite() || !y.is_finite() || model >= model_count() {
            return None;
        }
        let mut state = self.0.lock().unwrap();
        if state.row.as_ref().is_none_or(|row| row.model != model) {
            state.cancel();
        } else {
            state.clear_preview();
        }
        let state = &mut *state;
        let sim = &mut state.sim;
        let left = |sim: &Sim| sim.deck_enabled().then(|| sim.deck_counts()[model]);
        let built = left(sim) != Some(0) && sim.build_place(x, y, model);
        let row = state.row.get_or_insert(Row { model, placed: 0 });
        row.placed += u32::from(built);
        Some(BuildingRow {
            built,
            placed: row.placed,
            chips: vec![model_name(model), format!("{} put up", row.placed)],
            remaining: left(sim),
        })
    }

    /// End the drag and say what went up. Nothing if nothing did. A second
    /// finger ends a drag in the same way: what is up stays.
    pub fn end_building_row(&self) -> Option<String> {
        self.0.lock().unwrap().end_row()
    }
}

impl crate::Session {
    pub(crate) fn end_row(&mut self) -> Option<String> {
        let row = self.row.take()?;
        self.sim.build_end().then(|| row.said())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClipboardTarget, RoadEdit, StreetShape, tests::one_street};
    use sim::catalogue::Model;

    fn words(chips: &[PlacingChip]) -> Vec<&str> {
        chips.iter().map(|c| c.text.as_str()).collect()
    }

    // The same sites and answers as app/test/influences.test.mjs.
    #[test]
    fn the_outlook_reads_as_the_web_writes_it() {
        let mut site = [
            0., 0., 0., 24., 20., 1., 0.65, 0., 0., 0., 0.35, 0., 0., 0., 140., 0., 170., 120.,
        ];
        let said = ["Est. satisfaction 65%", "Air pollution", "Workers −35"];
        assert_eq!(words(&outlook(&site, false)), said);
        site[0] = 30.;
        assert!(words(&outlook(&site, false)).contains(&"Noise"));
        site[0] = -40.;
        assert_eq!(words(&outlook(&site, false)), [said[0], said[2]]);
        let mut site = [0.; 14];
        site[13] = 0.1;
        assert_eq!(outlook(&site, true)[1].text, "Est. noise −10");
        assert_eq!(outlook(&site, false)[1].text, "Noise −10");
        let mut site = [0.; 18];
        (site[14], site[17]) = (50., 50.);
        assert_eq!(outlook(&site, true).len(), 1);
        assert_eq!(outlook(&site, false)[1].text, "Noise");
        assert_eq!(loss(0.003), " −<1");
    }

    fn street(generated: bool) -> Game {
        let mut sim = one_street(650., 30.);
        sim.set_deck_enabled(generated);
        sim.set_generated_play(generated);
        Game::with(sim)
    }

    #[test]
    fn placing_names_the_building_then_its_effects() {
        let game = street(false);
        assert!(game.building_site(460., 485., 0, None, true).allowed);
        let mill = Model::SteelMill.index() as u32;
        let site = game.building_site(520., 525., mill, None, false);
        let notes = site.placing.unwrap();
        assert_eq!(words(&notes.chips)[..2], ["Steel mill", "1 home in range"]);
        assert_eq!(notes.chips[2].tone, ChipTone::Score);
        assert!(notes.reach.is_empty());
        // Ask for the town's own field and circles.
        game.0.lock().unwrap().sim.set_deck_enabled(true);
        game.0.lock().unwrap().sim.set_generated_play(true);
        let site = {
            let mut state = game.0.lock().unwrap();
            let site = state.sim.build_preview(520., 525., mill as usize);
            let homes = state.sim.homes_in_reach(site[0], site[1], mill as usize);
            PlacingNotes::read(&state.sim, &site, mill as usize, homes, false)
        };
        let said = words(&site.chips);
        assert_eq!(
            said[2..4],
            ["Potential air · 170 m", "Potential noise · 120 m"]
        );
        assert_eq!(site.reach.len(), 2);
        let away = game.building_site(460., 900., 0, None, false);
        assert!(!away.allowed);
        assert_eq!(away.placing, None);
        let home = game.building_target(460., 490.).unwrap();
        let moved = game.building_site(600., 485., 0, Some(home), false);
        let chips = moved.placing.unwrap().chips;
        assert_eq!(chips[0].text, "Move Small residential");
        assert_eq!(chips[chips.len() - 1].text, "Free");
    }

    #[test]
    fn a_row_goes_up_and_comes_down_as_one() {
        let game = street(false);
        let before = game.map().buildings;
        let mut last = None;
        for x in 0..50 {
            last = game.place_in_row(420. + 4. * x as f32, 485., 0);
        }
        let last = last.unwrap();
        assert!(last.placed > 2);
        assert_eq!(last.chips[1], format!("{} put up", last.placed));
        assert_eq!(last.remaining, None);
        let said = game.end_building_row().unwrap();
        assert_eq!(said, format!("{} buildings built", last.placed));
        assert_eq!(game.end_building_row(), None);
        assert_eq!(game.map().buildings.len(), 6 * last.placed as usize);
        assert!(game.undo());
        assert_eq!(game.map().buildings, before);
        // The next undo takes the street.
        assert!(game.undo());
        assert!(game.map().roads.is_empty());
    }

    #[test]
    fn another_edit_ends_the_row_first() {
        let game = street(false);
        assert!(game.place_in_row(460., 485., 0).unwrap().built);
        assert!(!game.place_in_row(460., 485., 0).unwrap().built);
        assert!(game.undo());
        assert!(game.map().buildings.is_empty());
        assert!(!game.map().roads.is_empty());
        assert_eq!(game.end_building_row(), None);
        assert!(game.place_in_row(f32::NAN, 485., 0).is_none());
        assert!(game.place_in_row(460., 485., u32::MAX).is_none());
    }

    #[test]
    fn a_preview_or_a_running_town_leaves_the_row_open() {
        let game = street(false);
        let count = || game.map().buildings.len() / 6;
        let mut placed = 0;
        let previews: [&dyn Fn(); 8] = [
            &|| assert!(game.building_site(600., 515., 0, None, false).allowed),
            &|| assert!(game.street_target(420., 700., 6.).is_some()),
            &|| {
                let shape = StreetShape::Straight;
                let plan = game.preview_street(420., 700., 560., 700., 6., shape);
                assert!(plan.unwrap().allowed);
            },
            &|| {
                let area = game.preview_clipboard(ClipboardTarget::Box {
                    ax: 380.,
                    ay: 450.,
                    bx: 700.,
                    by: 550.,
                    roads: true,
                    buildings: true,
                });
                assert!(area.unwrap().allowed);
            },
            &|| {
                let path = vec![420., 500., 640., 500.];
                let plan = game.change_road(RoadEdit::Upgrade { path }, 6., false);
                assert!(plan.is_some());
            },
            &|| assert!(game.preview_layout(0, 520., 800., 6., 0.).is_some()),
            &|| assert!(game.preview_parallel(500., 560., 60.).is_some()),
            // A running town goes on under the finger, as on the web.
            &|| assert!(game.advance(1).tick > 0),
        ];
        for (i, preview) in previews.iter().enumerate() {
            let row = game.place_in_row(415. + 26. * i as f32, 485., 0).unwrap();
            placed += u32::from(row.built);
            assert_eq!(row.placed, placed, "before preview {i}");
            preview();
        }
        assert!(placed > 3);
        assert_eq!(count(), placed as usize);
        let said = game.end_building_row();
        assert_eq!(said, Some(format!("{placed} buildings built")));
        assert!(game.undo());
        assert_eq!(count(), 0);
        assert!(!game.map().roads.is_empty());
    }

    #[test]
    fn an_edit_is_undone_before_the_row_that_it_ended() {
        let edits: [&dyn Fn(&Game); 5] = [
            &|game| {
                let shape = StreetShape::Straight;
                let plan = game.preview_street(420., 700., 560., 700., 6., shape);
                assert!(game.build_street(plan.unwrap().id));
            },
            &|game| {
                let plan = game.preview_layout(0, 520., 800., 6., 0.).unwrap();
                assert!(plan.allowed && game.build_layout(plan.id), "{}", plan.note);
            },
            &|game| {
                let area = game.preview_clipboard(ClipboardTarget::Box {
                    ax: 380.,
                    ay: 450.,
                    bx: 700.,
                    by: 550.,
                    roads: true,
                    buildings: false,
                });
                assert!(game.take_area(area.unwrap().id, false));
                let paste = game.preview_clipboard(ClipboardTarget::Paste { x: 550., y: 800. });
                assert!(game.place_area(paste.unwrap().id));
            },
            &|game| {
                let path = vec![420., 500., 640., 500.];
                let plan = game.change_road(RoadEdit::Upgrade { path }, 6., true);
                assert!(plan.unwrap().allowed);
            },
            &|game| {
                assert!(game.building_site(600., 515., 0, None, true).allowed);
            },
        ];
        for (i, edit) in edits.iter().enumerate() {
            let game = street(false);
            game.unlock_tools();
            assert!(game.select_road(1, false));
            assert!(game.place_in_row(460., 485., 0).unwrap().built);
            let before = game.map();
            edit(&game);
            assert_eq!(game.end_building_row(), None, "edit {i}");
            assert!(game.undo());
            let after = game.map();
            assert_eq!(after.roads, before.roads, "edit {i}");
            assert_eq!(after.buildings.len(), before.buildings.len(), "edit {i}");
            assert!(game.undo());
            assert!(game.map().buildings.is_empty(), "edit {i}");
        }
    }

    #[test]
    fn a_row_stops_when_the_cards_run_out() {
        let game = street(true);
        let cards = game.building_catalogue()[0].remaining.unwrap();
        let mut placed = 0;
        for x in 0..60 {
            let row = game.place_in_row(410. + 4. * x as f32, 485., 0).unwrap();
            placed = row.placed;
            assert_eq!(row.remaining, Some(cards - placed));
        }
        assert!(placed <= cards);
        assert_eq!(placed > 0, game.end_building_row().is_some());
    }
}
