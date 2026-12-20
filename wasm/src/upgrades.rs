//! Change existing roads or extend a lane along the kerb.

use super::preview::mark;
use super::{MARK_PROBLEM, Shown, Sim, footprints, points};
use glam::Vec2;
use sim::upgrade;
use sim::upgrade::{AddLane, Upgrade};
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// A kerb hit can differ from the closest centre line on parallel roads.
    pub fn kerb_matches(&self, road: u32, x: f32, y: f32, reach: f32) -> bool {
        upgrade::road_side_at(self.world.graph(), Vec2::new(x, y), reach)
            .is_some_and(|(segment, _, _)| segment.0 == road)
    }

    /// Return the price and the highlighted lane as x, y pairs.
    #[wasm_bindgen(js_name = remove_kerb_lane)]
    pub fn narrow_road(
        &mut self,
        road: u32,
        x: f32,
        y: f32,
        reach: f32,
        commit: bool,
    ) -> Result<Vec<f32>, String> {
        if !self.kerb_matches(road, x, y, reach) {
            return Err("Select the outer lane of this road.".into());
        }
        let (mut line, cost) = self.remove_kerb_lane(x, y, reach, commit)?;
        if !commit {
            let graph = self.world.graph();
            self.shown.heights = line
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| {
                    super::elevation::height_near(
                        graph,
                        sim::graph::SegmentId(road),
                        Vec2::new(p[0], p[1]),
                    )
                })
                .collect();
        }
        line.insert(0, cost as f32);
        Ok(line)
    }

    /// Preview for the add lane tool: a lane by the kerb of a road from
    /// the first click at `(from_x, from_y)` to the pointer at `(x, y)`.
    /// Before the first click, pass the pointer as both: the plan then
    /// has no stretch, only the place where the lane would start, and the
    /// note is empty. Returns empty if no road is in reach or it has as
    /// many lanes that way as a road can; otherwise `[buildable, cost,
    /// anchor_x, anchor_y, outward_x, outward_y, strip_count, sx0, sy0,
    /// ...]`, with the anchor on the kerb nearest the pointer and the strip
    /// along the middle of the new lane. The preview heights give the
    /// level of the anchor and then each point of the strip.
    pub fn add_lane_preview(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
        bus: bool,
    ) -> Vec<f32> {
        let Some(plan) = self.add_lane(from_x, from_y, x, y, reach, bus) else {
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
            heights: plan.heights,
            styles: plan.stretches.first().map_or_else(Vec::new, |stretch| {
                let road = self.world.graph().segment(stretch.segment);
                crate::preview::road_style(road.lanes(), road.speed_limit).to_vec()
            }),
            note: match (buildable, plan.upgrade.problem) {
                (true, _) if bus => {
                    let action = if plan.extends {
                        "Extend bus lane"
                    } else {
                        "Add bus lane"
                    };
                    let length: f32 = plan.stretches.iter().map(|s| s.to - s.from).sum();
                    let mut note = format!("{action} · {length:.0} m");
                    for said in plan.upgrade.room.said() {
                        note += &format!(" · {said}");
                    }
                    note
                }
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
        if !plan.upgrade.room.removed.is_empty() {
            self.protect_buildings();
        } else if self.shown.buildable {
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
        bus: bool,
    ) -> Option<String> {
        let plan = self.add_lane(from_x, from_y, x, y, reach, bus)?;
        if !plan.upgrade.room.removed.is_empty()
            || !self.building(|sim| upgrade::build_add_lane(&mut sim.world, &plan))
        {
            self.add_lane_preview(from_x, from_y, x, y, reach, bus);
            return None;
        }
        let lane = if bus { "Bus lane" } else { "Lane" };
        let action = if plan.extends { "extended" } else { "added" };
        Some(format!("{lane} {action}"))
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
        self.show_upgrade(&upgrade);
    }
}

impl Sim {
    pub fn projected_upgrade(
        &mut self,
        path: &[f32],
        roads: &[u32],
        speed: f32,
        commit: bool,
    ) -> bool {
        let graph = self.world.graph();
        let picks = upgrade::picks_by(graph, &points(path), |i, p| {
            let id = sim::graph::SegmentId(*roads.get(i)?);
            if !graph.segment_is_live(id) {
                return None;
            }
            let road = graph.segment(id);
            let (along, _) = road
                .centre
                .nearest_within(p, 36.0_f32.max(road.lanes().half_width()))?;
            Some((id, along))
        });
        let plan = upgrade::plan(
            graph,
            &self.town,
            self.town.level(),
            &picks,
            self.road_lanes,
            speed,
        );
        if commit {
            plan.room.removed.is_empty()
                && self.building(|sim| upgrade::build(&mut sim.world, &plan))
        } else {
            self.show_upgrade(&plan);
            self.shown.buildable
        }
    }

    fn show_upgrade(&mut self, upgrade: &Upgrade) {
        let mut lines = Vec::new();
        let mut line_kinds = Vec::new();
        let mut heights = Vec::new();
        let mut styles = Vec::new();
        let graph = self.world.graph();
        for (line, change) in upgrade.lines.iter().zip(&upgrade.changes) {
            lines.push(line.points().len() as f32);
            lines.extend(line.points().iter().flat_map(|point| [point.x, point.y]));
            let road = graph.segment(change.segment);
            let mut ends = [road.from, road.to];
            if change.reversed {
                ends.reverse();
            }
            heights.extend(ends.map(|node| f32::from(graph.node(node).level)));
            styles.extend(crate::preview::road_style(change.lanes, change.speed));
            let one_way = change.lanes.backward == 0;
            line_kinds.extend([change.lanes.width(), f32::from(u8::from(one_way))]);
        }
        let marks = (upgrade.problem.and_then(|problem| problem.at()))
            .map_or_else(Vec::new, |at| mark(at, MARK_PROBLEM).to_vec());
        let buildings = footprints(&self.town, &upgrade.room);
        self.show(Shown {
            lines,
            line_kinds,
            heights,
            styles,
            marks,
            buildings,
            note: upgrade.summary(),
            buildable: upgrade.problem.is_none() && !upgrade.changes.is_empty(),
            ..Shown::default()
        });
        if !upgrade.room.removed.is_empty() {
            self.protect_buildings();
        } else if self.shown.buildable {
            self.price(upgrade.cost);
        }
    }
}

#[wasm_bindgen]
impl Sim {
    /// Changes the roads that `upgrade_preview` shows, and the buildings
    /// in their way, as one change. Returns whether any road changed.
    pub fn upgrade_build(&mut self, path: &[f32], reach: f32, speed_limit: f32) -> bool {
        let upgrade = self.upgrade(path, reach, speed_limit);
        let built = upgrade.room.removed.is_empty()
            && self.building(|sim| upgrade::build(&mut sim.world, &upgrade));
        if !built {
            self.upgrade_preview(path, reach, speed_limit);
        }
        built
    }
}

impl Sim {
    /// The lane by the kerb that the add lane tool would add from
    /// `(from_x, from_y)` to `(x, y)`.
    fn add_lane(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
        bus: bool,
    ) -> Option<AddLane> {
        let (from, to) = (Vec2::new(from_x, from_y), Vec2::new(x, y));
        match upgrade::plan_lane(self.world.graph(), &self.town, from, to, reach, bus) {
            Ok(plan) => Some(plan),
            Err(note) => {
                self.show(Shown {
                    note: note.into(),
                    ..Shown::default()
                });
                None
            }
        }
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

impl Shown {
    pub(super) fn bus_lane(&mut self, graph: &sim::graph::Graph, id: sim::graph::EdgeId) {
        let edge = graph.edge(id);
        let line = edge.path.stretch(edge.lane_start(), edge.lane_end());
        self.bus_lanes.push(line.len() as f32);
        for p in line {
            self.bus_lanes.extend([
                p.x,
                p.y,
                super::elevation::height_near(graph, edge.segment, p),
            ]);
        }
    }
}

#[wasm_bindgen]
impl Sim {
    /// Each strip starts with its point count, then x, y and height
    /// in travel order, ending where the lane meets the junction.
    pub fn preview_bus_lanes(&self) -> Vec<f32> {
        self.shown.bus_lanes.clone()
    }

    /// True for a new reservation, false to restore ordinary traffic.
    pub fn bus_lane_preview(&mut self, path: &[f32], reach: f32) -> Option<bool> {
        let graph = self.world.graph();
        let mut shown = Shown::default();
        match upgrade::bus_lanes(graph, &points(path), reach) {
            Err(why) => {
                shown.note = why.into();
                self.show(shown);
                None
            }
            Ok(edit) => {
                let mut length = 0.;
                for &(id, _) in &edit.bus_lanes {
                    shown.bus_lane(graph, id);
                    length += graph.segment(graph.edge(id).segment).centre.length();
                }
                let action = if edit.bus_lanes[0].1 {
                    "Reserve bus lane"
                } else {
                    "Restore traffic"
                };
                shown.note = format!("{action} · {length:.0} m");
                shown.buildable = true;
                let cost = sim::budget::cost(graph, &edit);
                self.show(shown);
                self.price(cost);
                Some(edit.bus_lanes[0].1)
            }
        }
    }

    pub fn bus_lane_build(&mut self, path: &[f32], reach: f32) -> bool {
        let graph = self.world.graph();
        if let Ok(edit) = upgrade::bus_lanes(graph, &points(path), reach)
            && self.building(|sim| {
                sim.world
                    .try_edit(|g| {
                        g.apply(&edit);
                        (edit, ())
                    })
                    .is_some()
            })
        {
            return true;
        }
        self.bus_lane_preview(path, reach);
        false
    }
}

impl Sim {
    /// Narrow one segment on the selected side. Use the same upgrade plan
    /// for the preview and the final check, without changing the road tool.
    pub fn remove_kerb_lane(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        commit: bool,
    ) -> Result<(Vec<f32>, i32), String> {
        let graph = self.world.graph();
        let (segment, along, right) = upgrade::road_side_at(graph, Vec2::new(x, y), reach)
            .ok_or("Tap the outer lane of a road.")?;
        if let Some(selected) = sim::editor::segment_at(graph, Vec2::new(x, y), reach)
            && selected != segment
        {
            return Err("Tap this road away from the crossing.".into());
        }
        let road = graph.segment(segment);
        let mut lanes = road.lanes();
        if sim::roundabout::is_ring(graph, segment) {
            return Err("Use Upgrade to change a roundabout.".into());
        }
        let auxiliary = lanes.added > 0;
        if (auxiliary || road.area().outside_town())
            && [road.from, road.to]
                .into_iter()
                .any(|node| graph.is_junction(node))
        {
            return Err("Remove the connecting ramp or junction first.".into());
        }
        let offset = (Vec2::new(x, y) - road.centre.point_at(along))
            .dot(road.centre.direction_at(along).perp());
        // A one-way carriageway has only one outside kerb. A centre tap
        // selects it too, even when the map is zoomed out.
        let right = right || lanes.backward == 0;
        if lanes.backward != 0 && offset.abs() < 0.5 {
            return Err("Tap closer to the right kerb in the direction of travel.".into());
        }
        let (count, edges) = if right {
            (&mut lanes.forward, &road.forward)
        } else {
            (&mut lanes.backward, &road.backward)
        };
        if *count <= 1 {
            return Err("Keep at least one lane in each existing direction.".into());
        }
        if lanes.bus[usize::from(!right)] {
            return Err("Reopen the bus lane before removing it.".into());
        }
        if self.world.controls().priority_mark(segment).is_some()
            || [road.from, road.to]
                .iter()
                .any(|&node| !self.world.junction_is_default(node))
        {
            return Err("Check signs, lights and lane rules at both ends first.".into());
        }
        *count -= 1;
        let pick = upgrade::Pick {
            segment,
            forward: Some(true),
        };
        let plan = if auxiliary {
            upgrade::remove_auxiliary(graph, &self.town, self.town.level(), pick)
        } else {
            upgrade::plan(
                graph,
                &self.town,
                self.town.level(),
                &[pick],
                lanes.kind(),
                road.speed_limit,
            )
        };
        if let Some(problem) = plan.problem {
            return Err(problem.to_string());
        }
        if !plan.room.removed.is_empty() || !plan.room.moved.is_empty() {
            return Err("This change would disturb a building.".into());
        }
        let line = graph
            .edge(edges[0])
            .path
            .points()
            .iter()
            .flat_map(|p| [p.x, p.y])
            .collect();
        let cost = self.world.budget().price(plan.cost);
        if let Some(reason) = self.too_dear(plan.cost) {
            return Err(reason);
        }
        if commit && !self.building(|sim| upgrade::build(&mut sim.world, &plan)) {
            return Err("The road changed. Try again.".into());
        }
        Ok((line, cost))
    }
}
