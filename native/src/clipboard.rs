//! Keep the clipboard in the shared editor. Only the last preview may be
//! confirmed, and only while the town still matches what the player saw.
use super::{FinishedPlan, Game, LayoutRoad, Plot, Session, layouts, previews::Said, valid_point};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, uniffi::Enum)]
pub enum ClipboardTarget {
    Box {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        roads: bool,
        buildings: bool,
    },
    Paste {
        x: f32,
        y: f32,
    },
}

#[derive(uniffi::Record)]
pub struct ClipboardPreview {
    pub id: u64,
    pub allowed: bool,
    pub note: String,
    /// Negative for the refund on Cut.
    pub cost: i32,
    /// The change in the daily upkeep, in dollars. Zero if it stays the same.
    #[uniffi(default = 0)]
    pub upkeep: i32,
    pub segments: u32,
    pub buildings: u32,
    pub roads: Vec<LayoutRoad>,
    pub plots: Vec<Plot>,
    /// How a paste will look and what the web says about it. Nothing for a
    /// box, whose roads and plots stand already.
    #[uniffi(default = None)]
    pub finished: Option<FinishedPlan>,
}

pub(super) struct Pending {
    id: u64,
    revision: u32,
    target: ClipboardTarget,
}

impl Session {
    fn confirmed(&mut self, id: u64) -> Option<ClipboardTarget> {
        let pending = self.clipboard_preview.as_ref()?;
        if pending.id != id || pending.revision != self.sim.edit_revision() {
            return None;
        }
        self.clipboard_preview.take().map(|plan| plan.target)
    }
}

#[uniffi::export]
impl Game {
    pub fn preview_clipboard(&self, target: ClipboardTarget) -> Option<ClipboardPreview> {
        let mut state = self.0.lock().unwrap();
        state.clear_preview();
        state.next_id += 1;
        let id = state.next_id;
        let sim = &mut state.sim;
        let counts = match target {
            ClipboardTarget::Box {
                ax,
                ay,
                bx,
                by,
                roads,
                buildings,
            } if valid_point(ax, ay, 1.) && valid_point(bx, by, 1.) => {
                Some(sim.area_preview(ax, ay, bx, by, roads, buildings))
            }
            ClipboardTarget::Paste { x, y } if valid_point(x, y, 1.) && sim.has_clipboard() => {
                sim.paste_preview(x, y);
                None
            }
            _ => return None,
        };
        let roads = layouts::roads(sim);
        let plots: Vec<_> = sim
            .paste_buildings()
            .as_chunks::<6>()
            .0
            .iter()
            .enumerate()
            .map(|(i, &[x, y, facing, model, width, depth])| Plot {
                design: sim.plot_designs()[i],
                x,
                y,
                facing,
                width,
                depth,
                model: model as u32,
            })
            .collect();
        let (segments, buildings) =
            counts.map_or((roads.len() as u32, plots.len() as u32), |c| (c[0], c[1]));
        let allowed = sim.preview_buildable() && (!roads.is_empty() || !plots.is_empty());
        let preview = ClipboardPreview {
            id,
            allowed,
            cost: sim.preview_cost(),
            upkeep: sim.upkeep_change(sim.preview_cost()),
            note: if allowed {
                String::new()
            } else {
                sim.preview_note()
            },
            segments,
            buildings,
            roads,
            plots,
            finished: match target {
                ClipboardTarget::Paste { .. } => {
                    let said = if allowed {
                        "Tap Paste to confirm".into()
                    } else {
                        sim.preview_note()
                    };
                    FinishedPlan::read(sim, Said::Paste(said), None)
                }
                ClipboardTarget::Box { .. } => None,
            },
        };
        if allowed {
            state.clipboard_preview = Some(Pending {
                id,
                revision: sim.edit_revision(),
                target,
            });
        }
        Some(preview)
    }

    pub fn take_area(&self, id: u64, cut: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        let Some(ClipboardTarget::Box {
            ax,
            ay,
            bx,
            by,
            roads,
            buildings,
        }) = state.confirmed(id)
        else {
            return false;
        };
        state.end_row();
        state.sim.copy_area(ax, ay, bx, by, roads, buildings, cut)
    }

    pub fn place_area(&self, id: u64) -> bool {
        let mut state = self.0.lock().unwrap();
        let Some(ClipboardTarget::Paste { x, y }) = state.confirmed(id) else {
            return false;
        };
        state.end_row();
        state.sim.paste_area(x, y)
    }
}
