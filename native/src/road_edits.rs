//! Change existing roads with the web editor's picks, prices and validation.
use super::{Game, removes_building, roads::preview_paths, valid_point};

#[derive(uniffi::Enum)]
pub enum RoadEdit {
    Upgrade { path: Vec<f32> },
    Pick { x: f32, y: f32 },
    Reshape { a: f32, b: f32, x: f32, y: f32 },
}

#[derive(uniffi::Record)]
pub struct RoadPin {
    // Draw the snapped point, but repeat the original pick even after zooming.
    pub x: f32,
    pub y: f32,
    pub junction: bool,
    pub pick_x: f32,
    pub pick_y: f32,
    pub reach: f32,
}

impl RoadPin {
    fn action(&self) -> String {
        if self.junction {
            "Move junction"
        } else {
            "Bend road"
        }
        .into()
    }
}

#[derive(uniffi::Record)]
pub struct ChangedRoad {
    pub line: Vec<f32>,
    pub width: f32,
    pub one_way: bool,
}

#[derive(Default, uniffi::Record)]
pub struct RoadPlan {
    pub anchor: Option<RoadPin>,
    pub roads: Vec<ChangedRoad>,
    pub allowed: bool,
    pub note: String,
    pub cost: i32,
}

#[uniffi::export]
impl Game {
    /// Recheck the whole stroke on release. No other edit can happen
    /// between the demolition check and the build.
    pub fn change_road(&self, edit: RoadEdit, reach: f32, commit: bool) -> Option<RoadPlan> {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        let speed = state.speed()?;
        if state.paired {
            return None;
        }
        let sim = &mut state.sim;
        let mut plan = RoadPlan::default();
        match &edit {
            RoadEdit::Upgrade { path } => {
                let (points, tail) = path.as_chunks::<2>();
                if points.is_empty()
                    || !tail.is_empty()
                    || !points.iter().all(|&[x, y]| valid_point(x, y, reach))
                {
                    return None;
                }
                sim.upgrade_preview(path, reach, speed);
            }
            &RoadEdit::Pick { x: a, y: b } | &RoadEdit::Reshape { a, b, .. } => {
                if !valid_point(a, b, reach) {
                    return None;
                }
                let Some((x, y, junction)) = sim.reshape_anchor(a, b, reach) else {
                    plan.note = "Choose a ground road or junction.".into();
                    return Some(plan);
                };
                let pin = RoadPin {
                    x,
                    y,
                    junction,
                    pick_x: a,
                    pick_y: b,
                    reach,
                };
                plan.note = pin.action();
                plan.anchor = Some(pin);
                let RoadEdit::Reshape { x, y, .. } = edit else {
                    plan.allowed = true;
                    return Some(plan);
                };
                if !valid_point(x, y, reach) {
                    return None;
                }
                sim.reshape_preview(a, b, x, y, reach);
            }
        }
        let lines = preview_paths(&sim.preview_lines())?;
        let kinds = sim.preview_line_kinds();
        plan.roads = lines
            .into_iter()
            .zip(kinds.as_chunks::<2>().0)
            .map(|(line, &[width, one_way])| ChangedRoad {
                line,
                width,
                one_way: one_way != 0.,
            })
            .collect();
        plan.cost = sim.preview_cost();
        if removes_building(sim) {
            plan.note = "This change would demolish a building.".into();
        } else if plan.roads.is_empty() && plan.anchor.is_some() {
            plan.note = "Move farther to change the road.".into();
        } else {
            plan.allowed = sim.preview_buildable();
            if !plan.allowed || plan.anchor.is_none() {
                plan.note = sim.preview_note();
                if plan.note.is_empty() {
                    plan.note = "Tap or drag along a road.".into();
                }
            }
        }
        if commit && plan.allowed {
            plan.allowed = match edit {
                RoadEdit::Upgrade { path } => sim.upgrade_build(&path, reach, speed),
                RoadEdit::Reshape { a, b, x, y } => sim.reshape_build(a, b, x, y, reach),
                RoadEdit::Pick { .. } => unreachable!(),
            };
            if !plan.allowed {
                plan.note = "The road changed. Try again.".into();
            }
        }
        Some(plan)
    }
}

#[cfg(test)]
mod tests;
