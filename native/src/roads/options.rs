//! Recreate the pinned start for each finger position. Keep the same
//! configured tool until release so the quote and edit agree.
use super::{Game, carriageways, preview_paths};
use crate::previews::Said;
use crate::{
    Draft, FinishedPlan, StreetPreview, StreetShape, StreetTarget, removes_building, valid_point,
};

#[derive(uniffi::Record)]
pub struct StreetStart {
    pub x: f32,
    pub y: f32,
    pub level: i32,
}

#[derive(Clone, Copy, uniffi::Record)]
pub struct StreetOptions {
    pub level: i32,
    pub assisted: bool,
    pub short_turn: bool,
    pub radius: Option<f32>,
    pub flipped: bool,
    pub slip_lane: bool,
    pub bus_lanes: u8,
}

impl Default for StreetOptions {
    fn default() -> Self {
        Self {
            level: 0,
            assisted: true,
            short_turn: false,
            radius: None,
            flipped: false,
            slip_lane: true,
            bus_lanes: 0,
        }
    }
}

#[uniffi::export]
pub fn elevation_level() -> u32 {
    sim::progress::Unlock::Elevation.level()
}

#[uniffi::export]
pub fn step_street_radius(radius: f32, up: bool) -> f32 {
    sim::editor::hold_step(radius, up)
}

fn slip_lanes(mut data: &[f32], flipped: bool, orbit: bool) -> (Vec<Vec<f32>>, Vec<u8>, bool) {
    let mut pin_has_lane = false;
    let mut lanes = vec![];
    let mut ends = vec![];
    while !data.is_empty() {
        let count = data[0] as usize;
        let (points, rest) = data[4..].split_at(2 * count);
        if count >= 2 {
            // A flipped entrance pins the second mark. A lane at the far end is not enough.
            pin_has_lane |= data[1] == u8::from(flipped) as f32;
            lanes.push(points.to_vec());
            if orbit {
                ends.push(data[1] as u8);
            }
        }
        data = rest;
    }
    (lanes, ends, pin_has_lane)
}

#[uniffi::export]
impl Game {
    pub fn ramp_target_level(&self, x: f32, y: f32, reach: f32) -> Option<i32> {
        self.0.lock().unwrap().sim.ramp_target_level(x, y, reach)
    }

    pub fn aim_street(
        &self,
        x: f32,
        y: f32,
        reach: f32,
        options: StreetOptions,
    ) -> Option<StreetTarget> {
        let mut state = self.0.lock().unwrap();
        state.clear_preview();
        if !valid_point(x, y, reach) {
            return None;
        }
        let speed = state.speed()?;
        let paired = state.paired;
        let sim = &mut state.sim;
        sim.set_road_level(options.level);
        sim.road_preview(x, y, reach, options.assisted, true, speed);
        // The first click can inherit a different level from an existing end.
        let level = sim.preview_start_level();
        let marks = sim.preview_marks();
        let guides = sim.preview_guides();
        let paired_note = sim.preview_note();
        let finished = FinishedPlan::aim(sim);
        state.clear_preview();
        let (x, y, kind) = match *marks.as_slice() {
            [x, y, kind] => (x, y, kind),
            [a, b, _, c, d, _] if paired => ((a + c) / 2., (b + d) / 2., 1.),
            _ => return None,
        };
        let allowed = kind != 0. || state.sim.ground_at(x, y) == 0;
        let note = match kind {
            1. => "Snaps to junction",
            2. => "Snaps to road",
            _ if !allowed => "Choose dry land",
            _ => "Open ground",
        };
        Some(StreetTarget {
            level,
            guides,
            snapped: kind != 0.,
            x,
            y,
            allowed,
            note: if paired && allowed {
                paired_note
            } else {
                note.into()
            },
            finished,
        })
    }

    pub fn plan_street(
        &self,
        start: StreetStart,
        x: f32,
        y: f32,
        reach: f32,
        shape: StreetShape,
        options: StreetOptions,
    ) -> Option<StreetPreview> {
        let mut state = self.0.lock().unwrap();
        state.clear_preview();
        if !valid_point(start.x, start.y, reach)
            || !valid_point(x, y, reach)
            || options.radius.is_some_and(|r| !r.is_finite())
            || matches!(shape, StreetShape::Bend { x, y } if !valid_point(x, y, reach))
        {
            return None;
        }
        state.next_id += 1;
        let id = state.next_id;
        let speed = state.speed()?;
        let paired = state.paired;
        let flipped = options.flipped && !paired && state.road?.lanes.backward == 0;
        let assisted = options.assisted;
        let orbit = state.orbit_enabled;
        let bus = if state.road?.group == sim::catalogue::RoadGroup::Highways {
            0
        } else {
            options.bus_lanes.min(2)
        };
        let sim = &mut state.sim;
        let straight = !matches!(shape, StreetShape::Follow);
        sim.set_road_level(start.level);
        sim.set_road_bus_lanes(bus);
        sim.set_road_flipped(flipped);
        sim.set_slip_lane(options.slip_lane);
        sim.street_radius(options.radius);
        sim.set_road_curve_mode(u8::from(!options.short_turn || options.radius.is_some()));
        // The pin has already snapped. Zooming must not move it.
        sim.road_click(start.x, start.y, 0.5, assisted, straight, speed);
        let from_level = sim.road_level();
        sim.set_road_level(options.level);
        let to_level = sim.road_level();
        if let StreetShape::Bend { x, y } = shape {
            sim.street_corner(x, y);
        }
        let straight = if matches!(shape, StreetShape::Automatic) {
            sim.straight_tap(x, y, reach, assisted, speed)
        } else {
            straight
        };
        sim.road_preview(x, y, reach, assisted, straight, speed);
        let blocked =
            removes_building(sim).then_some("Move the street to avoid demolishing a building.");
        let marks = sim.preview_marks();
        let mut line = sim.preview_line();
        let mut paths = Vec::new();
        // Short turns and divided highways are layouts, with one path per
        // piece. The pin still advances to the far end of the whole edit.
        let snapped = if paired {
            (line, paths) = carriageways(&sim.preview_lines())?;
            touches(&marks, &paths[paths.len() / 2 - 1])
        } else if line.is_empty() {
            paths = preview_paths(&sim.preview_lines())?;
            if let (Some(first), Some(last)) = (paths.first(), paths.last()) {
                line.extend_from_slice(&first[..2]);
                line.extend_from_slice(&last[last.len() - 2..]);
                touches(&marks, last)
            } else {
                false
            }
        } else {
            matches!(marks.get(if flipped { 2 } else { 5 }), Some(1. | 2.))
        };
        let mut guides = sim.preview_guides();
        guides.extend(sim.preview_guide());
        let (slips, slip_lane_ends, pin_has_lane) =
            slip_lanes(&sim.preview_slips(), flipped, orbit);
        let bending = matches!(shape, StreetShape::Bend { .. });
        let preview = StreetPreview {
            id,
            from_level,
            to_level,
            flipped,
            marks,
            guides,
            slips,
            slip_lane_ends,
            heights: if orbit { sim.preview_heights() } else { vec![] },
            pin_has_lane,
            snapped,
            line,
            paths,
            allowed: sim.road_drawing() && sim.preview_buildable() && blocked.is_none(),
            note: blocked.map_or_else(|| sim.preview_note(), Into::into),
            cost: sim.preview_cost(),
            upkeep: sim.upkeep_change(sim.preview_cost()),
            finished: FinishedPlan::read(sim, Said::Street { flipped, bending }, blocked),
        };
        if preview.allowed {
            state.draft = Some(Draft {
                id,
                x,
                y,
                reach,
                straight,
                assisted,
            });
        } else {
            state.clear_preview();
        }
        Some(preview)
    }
}

fn touches(marks: &[f32], end: &[f32]) -> bool {
    marks
        .as_chunks::<3>()
        .0
        .iter()
        .any(|&[x, y, kind]| kind == 2. && end.ends_with(&[x, y]))
}

#[cfg(test)]
mod tests;
