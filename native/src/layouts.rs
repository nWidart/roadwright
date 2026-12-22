//! Layouts use the web editor's plans, prices and single-step undo.
mod parallel;
mod turn;
use super::{
    FinishedPlan, Game, Sim,
    previews::{Said, pieces, priced},
    roads::preview_paths,
    valid_point,
};
use sim::{interchange::Shape, roundabout::Size};

const RINGS: [&str; Size::ALL.len()] = ["Small roundabout", "Roundabout", "Two-lane roundabout"];
const INTERCHANGES: [&str; Shape::ALL.len()] = [
    "Diamond",
    "Cloverleaf",
    "Partial cloverleaf",
    "Trumpet",
    "Diverging diamond",
];

const TURNS: [&str; sim::turn_lanes::Shape::ALL.len()] = ["Crossroads", "T-junction"];
const TURN_START: usize = RINGS.len() + INTERCHANGES.len();

#[derive(uniffi::Record)]
pub struct LayoutChoice {
    pub index: u32,
    pub name: String,
    pub level: u32,
    pub turn: Option<u32>,
    pub illustration: Vec<LayoutRoad>,
}

#[derive(uniffi::Record)]
pub struct LayoutRoad {
    pub points: Vec<f32>,
    pub width: f32,
    pub one_way: bool,
    pub raised: bool,
    pub from_level: f32,
    pub to_level: f32,
}

#[derive(uniffi::Record)]
pub struct RingPreview {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub width: f32,
    pub meets: Vec<f32>,
}

#[derive(Default, uniffi::Record)]
pub struct LayoutPreview {
    pub conflicts: Vec<f32>,
    pub aligned: bool,
    pub id: u64,
    pub allowed: bool,
    pub note: String,
    pub cost: i32,
    /// The change in the daily upkeep, in dollars. Zero if it stays the same.
    #[uniffi(default = 0)]
    pub upkeep: i32,
    pub ring: Option<RingPreview>,
    pub roads: Vec<LayoutRoad>,
    pub lanes: Vec<Vec<f32>>,
    pub meets: Vec<f32>,
    /// How it will look and what the web says about it. Nothing when there
    /// is no road to draw.
    #[uniffi(default = None)]
    pub finished: Option<FinishedPlan>,
}

// The web preview packs a point count and x/y pairs for each road.
// Keep each path with its own width, direction and bridge level.
pub(super) fn roads(sim: &Sim) -> Vec<LayoutRoad> {
    let heights = sim.preview_heights();
    let levels = heights.as_chunks::<2>().0;
    preview_paths(&sim.preview_lines())
        .unwrap_or_default()
        .into_iter()
        .zip(sim.preview_line_kinds().as_chunks::<2>().0)
        .enumerate()
        .map(|(i, (points, &[width, one_way]))| {
            // Parallel roads have no deck levels.
            let [from_level, to_level] = levels.get(i).copied().unwrap_or_default();
            LayoutRoad {
                points,
                width,
                one_way: one_way == 1.,
                raised: from_level + to_level > 0.,
                from_level,
                to_level,
            }
        })
        .collect()
}

/// What the web says about an interchange, before its price.
fn interchange(sim: &Sim, shape: usize, angle: f32) -> Vec<String> {
    let (name, note) = (INTERCHANGES[shape], sim.preview_note());
    if sim.preview_buildable() {
        let fit = if note == "On highway" {
            "On highway · Through lanes connected".into()
        } else {
            note + " · Open ends · Aim at a highway to align"
        };
        return vec![name.into(), fit];
    }
    let heading = if sim.interchange_aligned() {
        "On highway".into()
    } else {
        format!("{:.0}°", angle.to_degrees().rem_euclid(360.))
    };
    if note.contains("still locked") {
        let level = sim.interchange_unlocks_at();
        let locked = format!("Preview only · Unlocks at City Level {level}");
        return vec![name.into(), locked, heading];
    }
    vec![heading, note]
}

#[uniffi::export]
pub fn layout_catalogue() -> Vec<LayoutChoice> {
    // Draw the cards from the actual ramps, independent of the player's map.
    let mut sim = Sim::new();
    RINGS
        .iter()
        .chain(&INTERCHANGES)
        .chain(&TURNS)
        .enumerate()
        .map(|(index, name)| {
            let turn = index.checked_sub(TURN_START).map(|shape| shape as u32);
            let (level, illustration) = if turn.is_some() {
                (1, vec![])
            } else if let Some(shape) = index.checked_sub(RINGS.len()) {
                sim.interchange_preview(0., 0., 6., shape, 0.);
                (sim.interchange_unlocks_at(), roads(&sim))
            } else {
                (sim.roundabout_unlocks_at(index), vec![])
            };
            LayoutChoice {
                index: index as u32,
                name: (*name).into(),
                level: level.max(1),
                turn,
                illustration,
            }
        })
        .collect()
}

pub(super) struct Placement {
    id: u64,
    x: f32,
    y: f32,
    build: Build,
}

enum Build {
    Parallel {
        spacing: f32,
        speed: f32,
    },
    Turn {
        shape: usize,
        reach: f32,
    },
    Interchange {
        shape: usize,
        reach: f32,
        angle: f32,
    },
    Ring {
        size: usize,
        reach: f32,
    },
}

#[uniffi::export]
impl Game {
    pub fn preview_layout(
        &self,
        index: u32,
        x: f32,
        y: f32,
        reach: f32,
        angle: f32,
    ) -> Option<LayoutPreview> {
        let mut state = self.0.lock().unwrap();
        state.clear_preview();
        let index = index as usize;
        if index >= TURN_START + TURNS.len() || !valid_point(x, y, reach) || !angle.is_finite() {
            return None;
        }
        state.next_id += 1;
        let id = state.next_id;
        let sim = &mut state.sim;
        let build;
        let mut preview = if let Some(shape) = index.checked_sub(TURN_START) {
            build = Build::Turn { shape, reach };
            turn::preview(sim, id, x, y, reach, shape)?
        } else if let Some(shape) = index.checked_sub(RINGS.len()) {
            build = Build::Interchange {
                shape,
                reach,
                angle,
            };
            sim.interchange_preview(x, y, reach, shape, angle);
            let finished =
                FinishedPlan::read(sim, Said::Exact(interchange(sim, shape, angle)), None);
            LayoutPreview {
                id,
                conflicts: sim.interchange_conflicts(),
                aligned: sim.interchange_aligned(),
                allowed: sim.preview_buildable(),
                note: sim.preview_note(),
                cost: sim.preview_cost(),
                roads: roads(sim),
                finished,
                ..Default::default()
            }
        } else {
            build = Build::Ring { size: index, reach };
            let (plan, cost, problem) = sim.checked_roundabout(x, y, reach, index);
            let allowed = problem.is_none();
            let note = problem.unwrap_or_else(|| format!("{:.0} m across", 2. * plan.radius));
            let chips = if allowed {
                priced(sim, pieces(&note), cost)
            } else {
                vec![note.clone()]
            };
            LayoutPreview {
                id,
                allowed,
                cost,
                note,
                finished: Some(FinishedPlan::ring(&plan, chips, allowed)),
                ring: Some(RingPreview {
                    x: plan.centre.x,
                    y: plan.centre.y,
                    radius: plan.radius,
                    width: plan.size.lanes().width(),
                    meets: plan.meets().flat_map(|p| [p.x, p.y]).collect(),
                }),
                ..Default::default()
            }
        };
        preview.upkeep = sim.upkeep_change(preview.cost);
        if preview.allowed {
            state.layout = Some(Placement { id, x, y, build });
        }
        Some(preview)
    }

    pub fn build_layout(&self, id: u64) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.layout.as_ref().is_none_or(|plan| plan.id != id) {
            return false;
        }
        let Placement { x, y, build, .. } = state.layout.take().unwrap();
        state.end_row();
        let sim = &mut state.sim;
        match build {
            Build::Parallel { spacing, speed } => sim.parallel_build(x, y, spacing, speed),
            Build::Turn { shape, reach } => sim.turn_lanes_build(x, y, reach, shape),
            Build::Interchange {
                shape,
                reach,
                angle,
            } => sim.interchange_build(x, y, reach, shape, angle),
            Build::Ring { size, reach } => sim.roundabout_build(x, y, reach, size),
        }
    }
}

#[cfg(test)]
mod tests;
