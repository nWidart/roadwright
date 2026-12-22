use super::{Build, Game, LayoutPreview, Placement, roads};
use crate::previews::Said;
use crate::{FinishedPlan, removes_building, valid_point};

#[uniffi::export]
impl Game {
    pub fn preview_parallel(&self, x: f32, y: f32, spacing: f32) -> Option<LayoutPreview> {
        let mut state = self.0.lock().unwrap();
        state.clear_preview();
        if state.paired || !valid_point(x, y, 1.) || ![40., 60., 80., 120.].contains(&spacing) {
            return None;
        }
        let speed = state.speed()?;
        state.next_id += 1;
        let id = state.next_id;
        let sim = &mut state.sim;
        sim.parallel_preview(x, y, spacing, speed);
        let blocked = removes_building(sim).then_some("This road would demolish a building.");
        let mut preview = LayoutPreview {
            id,
            allowed: sim.preview_buildable(),
            note: sim.preview_note(),
            cost: sim.preview_cost(),
            upkeep: sim.upkeep_change(sim.preview_cost()),
            roads: roads(sim),
            meets: sim
                .preview_marks()
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|m| matches!(m[2], 1. | 2. | 3.))
                .flat_map(|m| [m[0], m[1]])
                .collect(),
            finished: FinishedPlan::read(sim, Said::Roads, blocked),
            ..Default::default()
        };
        if let Some(why) = blocked {
            preview.allowed = false;
            preview.note = why.into();
        } else if preview.note.is_empty() {
            preview.note = "Tap closer to a ground road.".into();
        }
        if preview.allowed {
            state.layout = Some(Placement {
                id,
                x,
                y,
                build: Build::Parallel { spacing, speed },
            });
        }
        Some(preview)
    }
}
