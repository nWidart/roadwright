//! Native road choices follow the same catalogue and city levels as the web game.
pub(crate) mod options;

use super::{Game, Session, valid_point};
use sim::catalogue::{ROADS, RoadGroup, RoadType};
use sim::progress::Unlock;

#[derive(uniffi::Record)]
pub struct RoadChoice {
    pub index: u32,
    pub name: String,
    pub group: u32,
    pub forward: u8,
    pub backward: u8,
    pub speed: u32,
    pub width: f32,
    pub level: u32,
    pub divided: bool,
}

#[derive(uniffi::Record)]
pub struct RoadRemoval {
    pub road: u32,
    pub revision: u32,
    pub line: Vec<f32>,
    pub width: f32,
    pub refund: i32,
    /// The change in the daily upkeep, in dollars. Zero if it stays the same.
    #[uniffi(default = 0)]
    pub upkeep: i32,
    pub lost_access: u32,
    pub auxiliary_lane: bool,
}

fn divided(road: RoadType) -> bool {
    road.group == RoadGroup::Highways && road.lanes.backward == 0
}

fn level(road: RoadType) -> u32 {
    Unlock::road(road.lanes, road.area).map_or(1, Unlock::level)
}

#[uniffi::export]
pub fn road_catalogue() -> Vec<RoadChoice> {
    ROADS
        .into_iter()
        .enumerate()
        .map(|(index, road)| RoadChoice {
            index: index as u32,
            name: road.name.into(),
            group: sim_wasm::road_type_group(index) as u32,
            forward: road.lanes.forward,
            backward: road.lanes.backward,
            speed: road.speed,
            width: road.lanes.width(),
            level: level(road),
            divided: divided(road),
        })
        .collect()
}

#[uniffi::export]
impl Game {
    pub fn road_removal(&self, x: f32, y: f32, reach: f32) -> Option<RoadRemoval> {
        if !valid_point(x, y, reach) {
            return None;
        }
        let sim = &mut self.0.lock().unwrap().sim;
        let road = u32::try_from(sim.road_at(x, y, reach)).ok()?;
        removal(sim, road)
    }

    pub fn road_removal_by_id(&self, road: u32) -> Option<RoadRemoval> {
        removal(&mut self.0.lock().unwrap().sim, road)
    }

    pub fn remove_road(&self, road: u32, revision: u32) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision {
            return false;
        }
        state.cancel();
        // The end of a row of buildings counts as an edit of its own.
        let revision = state.sim.edit_revision();
        // Demolish checks that the segment is live. A zero refund is valid in free build.
        state.sim.demolish(road);
        state.sim.edit_revision() != revision
    }

    pub fn select_road(&self, index: u32, paired: bool) -> bool {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        state.road = None;
        let Some(&road) = ROADS.get(index as usize) else {
            return false;
        };
        if state.sim.city_level() < level(road) || (paired && !divided(road)) {
            return false;
        }
        state
            .sim
            .set_road_lanes(road.lanes.forward, road.lanes.backward);
        state.sim.set_highway_pair(paired);
        state.road = Some(road);
        state.paired = paired;
        true
    }

    /// The phone calls this only on a separate copy of the town.
    pub fn unlock_tools(&self) {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        state.sim.unlock_everything();
    }
}

impl Session {
    // Match the web toolbar's conversion from km/h in double precision.
    pub(super) fn speed(&self) -> Option<f32> {
        Some((self.road?.speed as f64 / 3.6) as f32)
    }
}

pub(super) fn preview_paths(mut lines: &[f32]) -> Option<Vec<Vec<f32>>> {
    let mut paths = Vec::new();
    while let Some((&count, rest)) = lines.split_first() {
        let (points, tail) = rest.split_at_checked(count as usize * 2)?;
        if points.len() < 4 {
            return None;
        }
        paths.push(points.to_vec());
        lines = tail;
    }
    Some(paths)
}

// Paired previews contain the outbound pieces, then the return pieces
// in the same order, each facing back. Keep the pin in the median.
pub(super) fn carriageways(lines: &[f32]) -> Option<(Vec<f32>, Vec<Vec<f32>>)> {
    let paths = preview_paths(lines)?;
    if paths.is_empty() || !paths.len().is_multiple_of(2) {
        return None;
    }
    let (out, back) = paths.split_at(paths.len() / 2);
    let start = &out[0];
    let end = out.last()?;
    let from = &back[0];
    let to = back.last()?;
    let pins = vec![
        (start[0] + from[from.len() - 2]) / 2.,
        (start[1] + from[from.len() - 1]) / 2.,
        (end[end.len() - 2] + to[0]) / 2.,
        (end[end.len() - 1] + to[1]) / 2.,
    ];
    Some((pins, paths))
}

fn removal(sim: &mut sim_wasm::Sim, road: u32) -> Option<RoadRemoval> {
    if !sim.live_road(road) {
        return None;
    }
    let refund = sim.demolish_gives(road);
    Some(RoadRemoval {
        road,
        revision: sim.edit_revision(),
        line: sim.road_line(road),
        width: sim.road_width(road),
        refund,
        upkeep: sim.upkeep_change(-refund),
        lost_access: sim.demolish_access_loss(road),
        auxiliary_lane: sim.removes_auxiliary_lane(road),
    })
}
