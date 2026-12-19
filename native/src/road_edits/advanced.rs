//! Translate the web editor's lane previews into top-down paths.
use super::{ChangedRoad, Game, RoadPin, RoadPlan, valid_point};
use sim::graph::LANE_WIDTH;
use sim_wasm::Sim;

pub(super) fn valid_path(path: &[f32], reach: f32) -> bool {
    let (points, tail) = path.as_chunks::<2>();
    !points.is_empty() && tail.is_empty() && points.iter().all(|&[x, y]| valid_point(x, y, reach))
}

fn strip(line: Vec<f32>, one_way: bool) -> ChangedRoad {
    ChangedRoad {
        line,
        width: LANE_WIDTH,
        one_way,
    }
}

pub(super) fn paint(sim: &mut Sim, path: &[f32], reach: f32) -> Option<Vec<ChangedRoad>> {
    sim.bus_lane_preview(path, reach);
    let data = sim.preview_bus_lanes();
    let mut rest = data.as_slice();
    let mut roads = Vec::new();
    while let Some((&count, points)) = rest.split_first() {
        let (points, tail) = points.split_at_checked(count as usize * 3)?;
        let line = points
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[x, y, _height]| [x, y])
            .collect();
        roads.push(strip(line, true));
        rest = tail;
    }
    Some(roads)
}

pub(super) fn lane(plan: &mut RoadPlan, data: &[f32], a: f32, b: f32, reach: f32, bus: bool) {
    if let &[_, _, x, y, dx, dy, _, ref line @ ..] = data {
        plan.anchor = Some(RoadPin {
            x,
            y,
            junction: false,
            outward: vec![dx, dy],
            pick_x: a,
            pick_y: b,
            reach,
        });
        // Only the bus strip is guaranteed to be in travel order.
        if line.len() >= 4 {
            plan.roads.push(strip(line.to_vec(), bus));
        }
    }
}

#[uniffi::export]
impl Game {
    /// Like the web brush, this changes live trips and leaves road history alone.
    pub fn traffic_brush(&self, path: Vec<f32>, commit: bool) -> Vec<f32> {
        const RADIUS: f32 = 18.;
        if !valid_path(&path, RADIUS) {
            return Vec::new();
        }
        let mut state = self.0.lock().unwrap();
        let hits = state.sim.clear_brush_preview(&path, RADIUS);
        if commit && !hits.is_empty() {
            state.cancel();
            state.sim.clear_brush(&path, RADIUS);
        }
        hits
    }
}
