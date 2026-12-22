//! Change existing roads with the web editor's picks, prices and validation.
mod advanced;
use super::{
    FinishedPlan, Game, previews::Said, removes_building, roads::preview_paths, valid_point,
};

#[derive(uniffi::Enum)]
pub enum ProjectedTool {
    Upgrade,
    Paint,
    Reshape,
    AddLane,
    AddBus,
    RemoveLane,
}

#[derive(uniffi::Enum)]
pub enum RoadEdit {
    Projected {
        tool: ProjectedTool,
        path: Vec<f32>,
        roads: Vec<u32>,
    },
    Brush {
        path: Vec<f32>,
        large: bool,
    },
    Slips {
        x: f32,
        y: f32,
    },
    Upgrade {
        path: Vec<f32>,
    },
    Paint {
        path: Vec<f32>,
    },
    RemoveLane {
        x: f32,
        y: f32,
    },
    Lane {
        a: f32,
        b: f32,
        x: f32,
        y: f32,
        bus: bool,
    },
    Grid {
        a: f32,
        b: f32,
        x: f32,
        y: f32,
        far_x: f32,
        far_y: f32,
        block: f32,
    },
    Pick {
        x: f32,
        y: f32,
    },
    Reshape {
        a: f32,
        b: f32,
        x: f32,
        y: f32,
    },
}

#[derive(uniffi::Record)]
pub struct RoadPin {
    pub level: f32,
    pub road: Option<u32>,
    // Draw the snapped point, but repeat the original pick even after zooming.
    pub x: f32,
    pub y: f32,
    pub junction: bool,
    pub pick_x: f32,
    pub pick_y: f32,
    pub reach: f32,
    pub outward: Vec<f32>,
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
    pub heights: Vec<f32>,
    pub line: Vec<f32>,
    pub width: f32,
    pub one_way: bool,
}

#[derive(Default, uniffi::Record)]
pub struct RoadPlan {
    pub anchor: Option<RoadPin>,
    pub roads: Vec<ChangedRoad>,
    pub buildings: Vec<f32>,
    pub allowed: bool,
    pub note: String,
    pub cost: i32,
    /// The change in the daily upkeep, in dollars. Zero if it stays the same, and
    /// after a commit.
    #[uniffi(default = 0)]
    pub upkeep: i32,
    /// How it will look and what the web says about it. Nothing when there
    /// is no road to draw.
    #[uniffi(default = None)]
    pub finished: Option<FinishedPlan>,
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
        let mut picked = None;
        let mut said = Said::Roads;
        let edit = if let RoadEdit::Projected { tool, path, roads } = edit {
            if !advanced::valid_path(&path, reach) || path.len() != roads.len() * 2 {
                return None;
            }
            let (a, b) = (path[0], path[1]);
            let (x, y) = (path[path.len() - 2], path[path.len() - 1]);
            let road = roads[0];
            picked = Some(road);
            match tool {
                ProjectedTool::Upgrade => RoadEdit::Projected { tool, path, roads },
                ProjectedTool::Paint if sim.paint_matches(road, a, b, reach) => {
                    RoadEdit::Paint { path }
                }
                ProjectedTool::RemoveLane if sim.kerb_matches(road, a, b, reach) => {
                    RoadEdit::RemoveLane { x: a, y: b }
                }
                ProjectedTool::AddLane | ProjectedTool::AddBus
                    if sim.kerb_matches(road, a, b, reach) =>
                {
                    RoadEdit::Lane {
                        a,
                        b,
                        x,
                        y,
                        bus: matches!(tool, ProjectedTool::AddBus),
                    }
                }
                ProjectedTool::Reshape => {
                    let hits = sim.reshape_pick(a, b, reach);
                    if !hits
                        .get(3..)
                        .is_some_and(|ids| ids.contains(&(road as f32)))
                    {
                        plan.note = "Choose a ground road or junction.".into();
                        return Some(plan);
                    }
                    if path.len() == 2 {
                        RoadEdit::Pick { x: a, y: b }
                    } else {
                        RoadEdit::Reshape { a, b, x, y }
                    }
                }
                _ => {
                    plan.note = "Choose a kerb away from the crossing.".into();
                    return Some(plan);
                }
            }
        } else {
            edit
        };
        match &edit {
            RoadEdit::Projected { path, roads, .. } => {
                sim.projected_upgrade(path, roads, speed, false);
            }
            RoadEdit::Brush { path, large } => {
                if !advanced::valid_path(path, reach) {
                    return None;
                }
                let radius = if *large { 18. } else { 6. };
                let mut heights = Vec::new();
                let data = sim.brush_with_levels(path, radius, |a, b| heights.push(vec![a, b]));
                let mut heights = heights.into_iter();
                let (&refund, rest) = data.split_first()?;
                let (&lost, mut rest) = rest.split_first()?;
                plan.cost = -(refund as i32);
                if !commit {
                    plan.upkeep = sim.upkeep_change(plan.cost);
                }
                while let [count, width, tail @ ..] = rest {
                    let (line, next) = tail.split_at_checked(*count as usize * 2)?;
                    plan.roads.push(ChangedRoad {
                        heights: heights.next()?,
                        line: line.to_vec(),
                        width: *width,
                        one_way: false,
                    });
                    rest = next;
                }
                plan.allowed = !plan.roads.is_empty() && (!commit || sim.brush(path, radius));
                plan.note = if !plan.allowed {
                    "Brush over a road.".into()
                } else if lost > 0. {
                    format!(
                        "{} will lose road access",
                        sim::town::count(lost as usize, "building")
                    )
                } else {
                    "Cut road".into()
                };
                return Some(plan);
            }
            &RoadEdit::Slips { x, y } => {
                if !valid_point(x, y, reach) {
                    return None;
                }
                if !sim.roundabout_slips_preview(x, y, speed) {
                    plan.note = "Choose the centre of a four-way roundabout.".into();
                    return Some(plan);
                }
                said = Said::RoadsWithSlips;
            }
            RoadEdit::Upgrade { path } | RoadEdit::Paint { path } => {
                if !advanced::valid_path(path, reach) {
                    return None;
                }
                if matches!(edit, RoadEdit::Paint { .. }) {
                    let reserve;
                    (plan.roads, reserve) = advanced::paint(sim, path, reach)?;
                    said = Said::Paint { reserve };
                } else {
                    sim.upgrade_preview(path, reach, speed);
                }
            }
            &RoadEdit::RemoveLane { x, y } => {
                if !valid_point(x, y, reach) {
                    return None;
                }
                match sim.remove_kerb_lane(x, y, reach, commit) {
                    Ok((line, cost)) => {
                        plan.allowed = true;
                        plan.cost = cost;
                        if !commit {
                            plan.upkeep = sim.upkeep_change(cost);
                        }
                        plan.note = "Remove highlighted lane".into();
                        plan.roads.push(ChangedRoad {
                            heights: picked
                                .and_then(|id| sim.road_heights(id, &line))
                                .unwrap_or_default(),
                            line,
                            width: sim::graph::LANE_WIDTH,
                            one_way: true,
                        });
                    }
                    Err(reason) => plan.note = reason,
                }
                return Some(plan);
            }
            &RoadEdit::Lane { a, b, x, y, bus } => {
                if !valid_point(a, b, reach) || !valid_point(x, y, reach) {
                    return None;
                }
                let data = sim.add_lane_preview(a, b, x, y, reach, bus);
                advanced::lane(&mut plan, &data, a, b, reach, bus);
                let started = a != x || b != y;
                said = Said::Lane { bus, data, started };
                let heights = sim.preview_heights();
                if let Some(pin) = &mut plan.anchor {
                    pin.road = picked;
                    pin.level = heights.first().copied().unwrap_or_default();
                }
                if let Some(strip) = plan.roads.first_mut() {
                    strip.heights = heights.into_iter().skip(1).collect();
                }
                if !started && plan.anchor.is_some() {
                    plan.finished = FinishedPlan::read(sim, said);
                    plan.allowed = true;
                    plan.note = "Start lane here".into();
                    return Some(plan);
                }
            }
            &RoadEdit::Grid {
                a,
                b,
                x,
                y,
                far_x,
                far_y,
                block,
            } => {
                if !advanced::valid_path(&[a, b, x, y, far_x, far_y], reach)
                    || ![64., 92., 128.].contains(&block)
                    // The 12 m Swift baseline can round down when passed as f32.
                    || (x - a).hypot(y - b) < 12. - 0.001
                {
                    return None;
                }
                sim.grid_axis_preview(a, b, x, y, far_x, far_y, block, reach, true, speed);
            }
            &RoadEdit::Pick { x: a, y: b } | &RoadEdit::Reshape { a, b, .. } => {
                if !valid_point(a, b, reach) {
                    return None;
                }
                let Some((x, y, junction)) = sim.reshape_anchor(a, b, reach) else {
                    plan.note = sim.preview_note();
                    return Some(plan);
                };
                let pin = RoadPin {
                    level: 0.,
                    road: picked,
                    x,
                    y,
                    junction,
                    pick_x: a,
                    pick_y: b,
                    outward: Vec::new(),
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
        let heights = sim.preview_heights();
        plan.roads.extend(
            lines
                .into_iter()
                .zip(kinds.as_chunks::<2>().0)
                .enumerate()
                .map(|(i, (line, &[width, one_way]))| ChangedRoad {
                    heights: heights.get(i * 2..i * 2 + 2).unwrap_or_default().to_vec(),
                    line,
                    width,
                    one_way: one_way != 0.,
                }),
        );
        plan.cost = sim.preview_cost();
        if !commit {
            plan.upkeep = sim.upkeep_change(plan.cost);
        }
        plan.buildings = sim.preview_buildings();
        plan.finished = FinishedPlan::read(sim, said);
        if removes_building(sim) {
            plan.note = "This change would demolish a building.".into();
        } else if plan.roads.is_empty() && matches!(edit, RoadEdit::Reshape { .. }) {
            plan.note = "Move farther to change the road.".into();
        } else {
            plan.allowed = sim.preview_buildable();
            if !plan.allowed || !matches!(edit, RoadEdit::Reshape { .. }) {
                plan.note = sim.preview_note();
                if plan.note.is_empty() {
                    plan.note = if matches!(edit, RoadEdit::Lane { .. }) {
                        "Move farther along the road."
                    } else {
                        "Tap or drag along a road."
                    }
                    .into();
                }
            }
        }
        if plan.allowed && matches!(edit, RoadEdit::Lane { bus: false, .. }) {
            let effects = plan.buildings.as_chunks::<6>().0;
            for (kind, label) in [(0., "moved back"), (2., "made noisy")] {
                let count = effects.iter().filter(|b| b[5] == kind).count();
                if count > 0 {
                    plan.note += &format!(" · {} {label}", sim::town::count(count, "building"));
                }
            }
        }
        if commit && plan.allowed {
            plan.allowed = match edit {
                RoadEdit::Projected { path, roads, .. } => {
                    sim.projected_upgrade(&path, &roads, speed, true)
                }
                RoadEdit::Paint { path } => sim.bus_lane_build(&path, reach),
                RoadEdit::Lane { a, b, x, y, bus } => {
                    sim.add_lane_build(a, b, x, y, reach, bus).is_some()
                }
                RoadEdit::Grid {
                    a,
                    b,
                    x,
                    y,
                    far_x,
                    far_y,
                    block,
                } => sim.grid_axis_build(a, b, x, y, far_x, far_y, block, reach, true, speed),
                RoadEdit::Upgrade { path } => sim.upgrade_build(&path, reach, speed),
                RoadEdit::Reshape { a, b, x, y } => sim.reshape_build(a, b, x, y, reach),
                RoadEdit::Slips { x, y } => sim.roundabout_slips_build(x, y, speed),
                RoadEdit::RemoveLane { .. } | RoadEdit::Pick { .. } | RoadEdit::Brush { .. } => {
                    unreachable!()
                }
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
