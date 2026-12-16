//! Inspect without making an edit or changing the clock.
use super::{Game, valid_point};

#[derive(uniffi::Enum)]
pub enum InspectionRequest {
    Map { x: f32, y: f32, reach: f32 },
    Entity { id: String },
    Refresh,
    Clear,
}

#[derive(uniffi::Record)]
pub struct InspectionFrame {
    pub writer: Option<String>,
    pub note: String,
    /// The same building report as the web panel, including exact entity IDs.
    pub report: String,
    pub route: Vec<f32>,
    pub usual: Vec<f32>,
    pub marks: Vec<f32>,
    /// Row in this step's vehicle positions, including buses at stops.
    pub vehicle: Option<u32>,
}

#[uniffi::export]
impl Game {
    pub fn inspect(&self, request: InspectionRequest) -> Option<InspectionFrame> {
        let mut state = self.0.lock().unwrap();
        let sim = &mut state.sim;
        let picked = match request {
            // A nearby car must not steal a tap inside a building.
            InspectionRequest::Map { x, y, reach } => {
                valid_point(x, y, reach) && (sim.pick_building(x, y) || sim.pick(x, y, reach))
            }
            InspectionRequest::Entity { id } => sim.pick_by_id(&id),
            InspectionRequest::Refresh => true,
            InspectionRequest::Clear => false,
        };
        let note = picked
            .then(|| sim.inspect())
            .filter(|note| !note.is_empty());
        let Some(note) = note else {
            sim.deselect();
            return None;
        };
        Some(InspectionFrame {
            writer: sim.inspected_writer(),
            note,
            report: sim.inspect_building(),
            route: sim.native_inspection_route(),
            usual: sim.inspect_usual_way(),
            marks: sim.inspect_marks(),
            vehicle: sim.inspected_vehicle_row().map(|row| row as u32),
        })
    }
}

#[cfg(test)]
mod tests;
