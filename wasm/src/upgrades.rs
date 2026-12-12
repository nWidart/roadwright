//! Change existing roads or extend a lane along the kerb.

use super::preview::mark;
use super::{MARK_PROBLEM, Shown, Sim, footprints, points};
use glam::Vec2;
use sim::upgrade;
use sim::upgrade::{AddLane, Upgrade};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// Preview for the add lane tool: a lane by the kerb of a road from
    /// the first click at `(from_x, from_y)` to the pointer at `(x, y)`.
    /// Before the first click, pass the pointer as both: the plan then
    /// has no stretch, only the place where the lane would start, and the
    /// note is empty. Returns empty if no road is in reach or it has as
    /// many lanes that way as a road can; otherwise `[buildable, cost,
    /// anchor_x, anchor_y, outward_x, outward_y, strip_count, sx0, sy0,
    /// ...]`, with the anchor on the kerb nearest the pointer and the strip
    /// along the middle of the new lane.
    pub fn add_lane_preview(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
    ) -> Vec<f32> {
        let Some(plan) = self.add_lane(from_x, from_y, x, y, reach) else {
            self.show(Shown::default());
            return Vec::new();
        };
        let marks = plan
            .upgrade
            .problem
            .and_then(|p| p.at())
            .map_or_else(Vec::new, |at| mark(at, MARK_PROBLEM).to_vec());
        let buildings = footprints(&self.town, &plan.upgrade.room);
        let buildable = plan.buildable();
        self.show(Shown {
            marks,
            buildings,
            note: match (buildable, plan.upgrade.problem) {
                (true, _) => format!(
                    "{} · {}",
                    if plan.extends {
                        "Extend lane"
                    } else {
                        "Add lane"
                    },
                    upgrade::label(plan.upgrade.lanes)
                ),
                (false, Some(problem)) => problem.to_string(),
                (false, None) => String::new(),
            },
            buildable,
            ..Shown::default()
        });
        if self.shown.buildable {
            self.price(plan.upgrade.cost);
        }
        let price = self.world.budget().price(plan.upgrade.cost);
        let mut out = vec![
            f32::from(u8::from(self.shown.buildable)),
            price as f32,
            plan.anchor.x,
            plan.anchor.y,
            plan.outward.x,
            plan.outward.y,
            plan.strip.len() as f32,
        ];
        out.extend(plan.strip.iter().flat_map(|p| [p.x, p.y]));
        out
    }

    /// Adds the lane that `add_lane_preview` shows for the same points.
    /// Returns what it did, a lane added or one made longer; if nothing,
    /// the preview is shown again.
    pub fn add_lane_build(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
    ) -> Option<String> {
        let plan = self.add_lane(from_x, from_y, x, y, reach)?;
        if !self.building(|sim| upgrade::build_add_lane(&mut sim.world, &plan)) {
            self.add_lane_preview(from_x, from_y, x, y, reach);
            return None;
        }
        Some(
            if plan.extends {
                "Lane extended"
            } else {
                "Lane added"
            }
            .to_string(),
        )
    }
}

/// The upgrade tool: roads that are there changed to the kind chosen.
#[wasm_bindgen]
impl Sim {
    /// Works out what the upgrade tool would do for a pointer that went
    /// through `path`, x, y pairs, for the `preview_*` calls to report: the
    /// roads that change in `preview_lines`, each the way its traffic runs,
    /// the place of a problem in `preview_marks`, and what changes, or what
    /// is wrong, in `preview_note`.
    pub fn upgrade_preview(&mut self, path: &[f32], reach: f32, speed_limit: f32) {
        let upgrade = self.upgrade(path, reach, speed_limit);
        let mut lines = Vec::new();
        let mut line_kinds = Vec::new();
        for (line, change) in upgrade.lines.iter().zip(&upgrade.changes) {
            lines.push(line.points().len() as f32);
            lines.extend(line.points().iter().flat_map(|point| [point.x, point.y]));
            let one_way = change.lanes.backward == 0;
            line_kinds.extend([change.lanes.width(), f32::from(u8::from(one_way))]);
        }
        let marks = (upgrade.problem.and_then(|problem| problem.at()))
            .map_or_else(Vec::new, |at| mark(at, MARK_PROBLEM).to_vec());
        let buildings = footprints(&self.town, &upgrade.room);
        self.show(Shown {
            lines,
            line_kinds,
            marks,
            buildings,
            note: upgrade.summary(),
            buildable: upgrade.problem.is_none() && !upgrade.changes.is_empty(),
            ..Shown::default()
        });
        if self.shown.buildable {
            self.price(upgrade.cost);
        }
    }

    /// Changes the roads that `upgrade_preview` shows, and the buildings
    /// in their way, as one change. Returns whether any road changed.
    pub fn upgrade_build(&mut self, path: &[f32], reach: f32, speed_limit: f32) -> bool {
        let upgrade = self.upgrade(path, reach, speed_limit);
        let built = self.building(|sim| upgrade::build(&mut sim.world, &upgrade));
        if !built {
            self.upgrade_preview(path, reach, speed_limit);
        }
        built
    }
}

impl Sim {
    /// The lane by the kerb that the add lane tool would add from
    /// `(from_x, from_y)` to `(x, y)`.
    fn add_lane(&self, from_x: f32, from_y: f32, x: f32, y: f32, reach: f32) -> Option<AddLane> {
        let (from, to) = (Vec2::new(from_x, from_y), Vec2::new(x, y));
        upgrade::plan_add_lane(self.world.graph(), &self.town, from, to, reach)
    }

    fn upgrade(&self, path: &[f32], reach: f32, speed_limit: f32) -> Upgrade {
        let graph = self.world.graph();
        let picks = upgrade::picks(graph, &points(path), reach);
        let level = self.town.level();
        upgrade::plan(
            graph,
            &self.town,
            level,
            &picks,
            self.road_lanes,
            speed_limit,
        )
    }
}
