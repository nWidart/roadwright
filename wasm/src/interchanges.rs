//! The motorway layouts share the road tool's lines, price and undo history.

use crate::{Shown, Sim};
use glam::Vec2;
use sim::curve::Path;
use sim::graph::Graph;
use sim::interchange::{self, Plan, Shape};
use sim::progress::{self, Unlock};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    pub fn interchange_unlocks_at(&self) -> u32 {
        [Unlock::Motorway, Unlock::Elevation]
            .into_iter()
            .filter_map(progress::unlocks_at)
            .max()
            .unwrap_or(0)
    }

    /// The angle is clockwise from east, in radians. A straight motorway
    /// under the pointer sets the angle itself.
    pub fn interchange_preview(&mut self, x: f32, y: f32, reach: f32, shape: usize, angle: f32) {
        self.prepare_interchange(Vec2::new(x, y), reach, shape, angle);
    }

    pub fn interchange_build(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        shape: usize,
        angle: f32,
    ) -> bool {
        let plan = self.prepare_interchange(Vec2::new(x, y), reach, shape, angle);
        self.shown.buildable
            && self.building(|sim| {
                sim.world
                    .try_edit(|graph| (plan.build(graph), ()))
                    .is_some()
            })
    }
}

impl Sim {
    fn prepare_interchange(&mut self, point: Vec2, reach: f32, shape: usize, angle: f32) -> Plan {
        let mut shown = Shown::default();
        let Some(&shape) = Shape::ALL.get(shape) else {
            shown.note = "Choose an interchange".into();
            self.show(shown);
            return Plan::default();
        };
        let plan = interchange::plan(self.world.graph(), point, reach, shape, angle);
        for road in &plan.roads {
            let path = Path::along(&road.curve, 0.);
            shown.lines.push(path.points().len() as f32);
            shown
                .lines
                .extend(path.points().iter().flat_map(|p| [p.x, p.y]));
            shown
                .line_kinds
                .extend([road.lanes.width(), (road.lanes.backward == 0) as u8 as f32]);
            shown.heights.extend(road.levels.map(f32::from));
            shown.line_sidewalks.push(0);
        }
        match self.interchange_cost(&plan) {
            Ok(cost) => {
                shown.buildable = true;
                shown.note = if plan.snapped() {
                    "On highway".into()
                } else {
                    format!("{:.0}°", angle.to_degrees().round().rem_euclid(360.))
                };
                self.show(shown);
                self.price(cost);
            }
            Err(problem) => {
                shown.note = problem.into();
                self.show(shown);
            }
        }
        plan
    }

    fn interchange_cost(&self, plan: &Plan) -> Result<i32, &'static str> {
        if !self.is_unlocked(Unlock::Motorway) || !self.is_unlocked(Unlock::Elevation) {
            return Err("Motorway interchanges are still locked");
        }
        if let Some(problem) = plan.problem {
            return Err(problem);
        }
        // On open ground only the new roads are needed to check the
        // buildings and price. On a motorway allow for the old stretches.
        let mut trial = if plan.snapped() {
            self.world.graph().clone()
        } else {
            Graph::new()
        };
        let edit = plan.build(&mut trial);
        if self.town.hits_building(&trial, &edit) {
            return Err("A building is in the way of the interchange");
        }
        Ok(sim::budget::cost(&trial, &edit))
    }
}

impl Sim {
    /// The phone shows the usable part of each outer kerb in traffic order.
    /// Leave room for a through road on both sides of the split.
    pub fn ramp_kerbs(&self) -> impl Iterator<Item = (u32, i32, Vec<f32>)> + '_ {
        let graph = self.world.graph();
        graph.live_segments().filter_map(move |id| {
            let road = graph.segment(id);
            let level = graph.node(road.from).level;
            let margin = sim::editor::STREET_ROOM + 1.;
            let end = road.centre.length() - margin;
            if !road.area().outside_town()
                || !road.backward.is_empty()
                || road.lanes().added != 0
                || graph.node(road.to).level != level
                || end <= margin
            {
                return None;
            }
            let points = road
                .line_between(road.lanes().kerbs().0, margin, end)
                .into_iter()
                .flat_map(|p| p.to_array())
                .collect();
            Some((id.0, level.into(), points))
        })
    }
}
