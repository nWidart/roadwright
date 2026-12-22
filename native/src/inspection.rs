//! Inspect without making an edit or changing the clock.
mod building;
use super::{Game, valid_point};
pub(crate) use building::commutes;
pub use building::{BuildingMood, BuildingNotes, BusReach, DrivePace, PanelFact, PersonNotes};

#[derive(Clone, Copy, uniffi::Enum)]
pub enum VehicleTarget {
    Moving { id: u64 },
    Bus { line: u32, index: u32 },
}

#[derive(uniffi::Enum)]
pub enum InspectionRequest {
    Road { road: u32, x: f32, y: f32 },
    Building { x: f32, y: f32 },
    Vehicle { target: VehicleTarget },
    Map { x: f32, y: f32, reach: f32 },
    Entity { id: String },
    Refresh,
    Clear,
}

#[derive(uniffi::Record)]
pub struct InspectedRoad {
    pub road: u32,
    pub name: String,
    pub forward: u8,
    pub backward: u8,
    pub speed: u32,
    pub bus_forward: bool,
    pub bus_backward: bool,
    pub width: f32,
}

impl InspectedRoad {
    fn new(road: u32, segment: &sim::graph::Segment) -> Self {
        let lanes = segment.lanes();
        let speed = sim::catalogue::kmh(segment.speed_limit);
        let name = sim::catalogue::ROADS
            .iter()
            .find(|ty| ty.speed == speed && ty.lanes == lanes.kind())
            .map_or_else(
                || {
                    if lanes.backward == 0 {
                        "Custom one-way"
                    } else {
                        "Custom two-way"
                    }
                },
                |ty| ty.name,
            );
        Self {
            road,
            name: name.into(),
            forward: lanes.forward,
            backward: lanes.backward,
            speed,
            bus_forward: lanes.bus[0],
            bus_backward: lanes.bus[1],
            width: lanes.width(),
        }
    }
}

#[derive(uniffi::Record)]
pub struct InspectionFrame {
    pub road: Option<InspectedRoad>,
    pub writer: Option<String>,
    pub note: String,
    /// The same building report as the web panel, including exact entity IDs.
    pub report: String,
    pub route: Vec<f32>,
    pub usual: Vec<f32>,
    pub marks: Vec<f32>,
    pub route_levels: Vec<f32>,
    pub usual_levels: Vec<f32>,
    /// Row in this step's vehicle positions, including buses at stops.
    pub vehicle: Option<u32>,
    /// The words of the web panel for `report`.
    pub building: Option<BuildingNotes>,
    /// The freight route that a noise letter is about, from supplier to buyer.
    /// While it is not empty, draw it in place of `usual`, with a mark at each
    /// end, and offer to show it alone.
    pub noise_route: Vec<f32>,
}

#[uniffi::export]
impl Game {
    pub fn inspect(&self, request: InspectionRequest) -> Option<InspectionFrame> {
        let mut state = self.0.lock().unwrap();
        let orbit = state.orbit_enabled;
        let sim = &mut state.sim;
        let picked = match request {
            // A nearby car must not steal a tap inside a building.
            InspectionRequest::Map { x, y, reach } => {
                valid_point(x, y, reach) && (sim.pick_building(x, y) || sim.pick(x, y, reach))
            }
            InspectionRequest::Road { road, x, y } => valid_point(x, y, 1.) && sim.pick_road(road),
            InspectionRequest::Building { x, y } => {
                valid_point(x, y, 1.) && sim.pick_building(x, y)
            }
            InspectionRequest::Vehicle { target } => match target {
                VehicleTarget::Moving { id } => sim.pick_vehicle(id),
                VehicleTarget::Bus { line, index } => sim.pick_bus(line, index),
            },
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
        let report = sim.inspect_building();
        Some(InspectionFrame {
            road: sim
                .inspected_road()
                .map(|(id, segment)| InspectedRoad::new(id, segment)),
            writer: sim.inspected_writer(),
            note,
            building: building::notes(sim, &report),
            noise_route: sim.inspect_noise_route(),
            report,
            route: sim.inspect_route(),
            usual: sim.inspect_usual_way(),
            marks: sim.inspect_marks(),
            route_levels: if orbit {
                sim.inspection_levels()
            } else {
                Vec::new()
            },
            usual_levels: if orbit {
                sim.usual_levels()
            } else {
                Vec::new()
            },
            vehicle: sim.inspected_vehicle_row().map(|row| row as u32),
        })
    }
}

#[cfg(test)]
mod tests;
