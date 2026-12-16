//! Layouts use the web editor's plans, prices and single-step undo.
use super::{Game, Sim, valid_point};
use sim::{interchange::Shape, roundabout::Size};

const RINGS: [&str; Size::ALL.len()] = ["Small roundabout", "Roundabout", "Two-lane roundabout"];
const INTERCHANGES: [&str; Shape::ALL.len()] =
    ["Diamond", "Cloverleaf", "Partial cloverleaf", "Trumpet"];

#[derive(uniffi::Record)]
pub struct LayoutChoice {
    pub index: u32,
    pub name: String,
    pub level: u32,
    pub illustration: Vec<LayoutRoad>,
}

#[derive(uniffi::Record)]
pub struct LayoutRoad {
    pub points: Vec<f32>,
    pub width: f32,
    pub one_way: bool,
    pub raised: bool,
}

#[derive(uniffi::Record)]
pub struct RingPreview {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub width: f32,
    pub meets: Vec<f32>,
}

#[derive(uniffi::Record)]
pub struct LayoutPreview {
    pub id: u64,
    pub allowed: bool,
    pub note: String,
    pub cost: i32,
    pub ring: Option<RingPreview>,
    pub roads: Vec<LayoutRoad>,
}

// The web preview packs a point count and x/y pairs for each road.
// Keep each path with its own width, direction and bridge level.
pub(super) fn roads(sim: &Sim) -> Vec<LayoutRoad> {
    let lines = sim.preview_lines();
    let mut at = 0;
    sim.preview_line_kinds()
        .as_chunks::<2>()
        .0
        .iter()
        .zip(sim.preview_heights().as_chunks::<2>().0)
        .map(|(&[width, one_way], &[start_level, end_level])| {
            let start = at + 1;
            at = start + 2 * lines[at] as usize;
            LayoutRoad {
                points: lines[start..at].to_vec(),
                width,
                one_way: one_way == 1.,
                raised: start_level + end_level > 0.,
            }
        })
        .collect()
}

#[uniffi::export]
pub fn layout_catalogue() -> Vec<LayoutChoice> {
    // Draw the cards from the actual ramps, independent of the player's map.
    let mut sim = Sim::new();
    RINGS
        .iter()
        .chain(&INTERCHANGES)
        .enumerate()
        .map(|(index, name)| {
            let (level, illustration) = if let Some(shape) = index.checked_sub(RINGS.len()) {
                sim.interchange_preview(0., 0., 6., shape, 0.);
                (sim.interchange_unlocks_at(), roads(&sim))
            } else {
                (sim.roundabout_unlocks_at(index), vec![])
            };
            LayoutChoice {
                index: index as u32,
                name: (*name).into(),
                level: level.max(1),
                illustration,
            }
        })
        .collect()
}

pub(super) struct Placement {
    id: u64,
    index: usize,
    x: f32,
    y: f32,
    reach: f32,
    angle: f32,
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
        state.cancel();
        let index = index as usize;
        if index >= RINGS.len() + INTERCHANGES.len()
            || !valid_point(x, y, reach)
            || !angle.is_finite()
        {
            return None;
        }
        state.next_id += 1;
        let id = state.next_id;
        let sim = &mut state.sim;
        let preview = if let Some(shape) = index.checked_sub(RINGS.len()) {
            sim.interchange_preview(x, y, reach, shape, angle);
            LayoutPreview {
                id,
                allowed: sim.preview_buildable(),
                note: sim.preview_note(),
                cost: sim.preview_cost(),
                roads: roads(sim),
                ring: None,
            }
        } else {
            let (plan, cost, problem) = sim.checked_roundabout(x, y, reach, index);
            LayoutPreview {
                id,
                allowed: problem.is_none(),
                cost,
                note: problem.unwrap_or_else(|| format!("{:.0} m across", 2. * plan.radius)),
                roads: vec![],
                ring: Some(RingPreview {
                    x: plan.centre.x,
                    y: plan.centre.y,
                    radius: plan.radius,
                    width: plan.size.lanes().width(),
                    meets: plan.meets().flat_map(|p| [p.x, p.y]).collect(),
                }),
            }
        };
        if preview.allowed {
            state.layout = Some(Placement {
                id,
                index,
                x,
                y,
                reach,
                angle,
            });
        }
        Some(preview)
    }

    pub fn build_layout(&self, id: u64) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.layout.as_ref().is_none_or(|plan| plan.id != id) {
            return false;
        }
        let Placement {
            index,
            x,
            y,
            reach,
            angle,
            ..
        } = state.layout.take().unwrap();
        if let Some(shape) = index.checked_sub(RINGS.len()) {
            state.sim.interchange_build(x, y, reach, shape, angle)
        } else {
            state.sim.roundabout_build(x, y, reach, index)
        }
    }
}
