//! The motorway layouts share the road tool's lines, price and undo history.

use crate::{Shown, Sim};
use glam::Vec2;
use sim::curve::Path;
use sim::graph::{Graph, SegmentId};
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

    /// One x, y and preview road index per obstructed piece.
    pub fn interchange_conflicts(&self) -> Vec<f32> {
        self.shown.interchange_conflicts.clone()
    }

    pub fn interchange_aligned(&self) -> bool {
        self.shown.aligned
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
        shown.aligned = plan.snapped();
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
            shown
                .styles
                .extend(crate::preview::road_style(road.lanes, road.speed));
            shown.line_sidewalks.push(0);
        }
        match self.interchange_cost(&plan, &mut shown) {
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
                shown.note = problem;
                self.show(shown);
            }
        }
        plan
    }

    /// Its roads need tools that a higher level opens.
    pub fn interchange_locked(&self) -> bool {
        !self.is_unlocked(Unlock::Motorway) || !self.is_unlocked(Unlock::Elevation)
    }

    fn interchange_cost(&self, plan: &Plan, shown: &mut Shown) -> Result<i32, String> {
        if self.interchange_locked() {
            return Err("Motorway interchanges are still locked".into());
        }
        if let Some(problem) = plan.problem {
            let mut reasons = Vec::new();
            for &(index, point, reason) in &plan.conflicts {
                shown
                    .interchange_conflicts
                    .extend([point.x, point.y, index as f32]);
                if !reasons.contains(&reason) {
                    reasons.push(reason);
                }
            }
            if reasons.is_empty() {
                return Err(problem.into());
            }
            return Err(reasons.join(" · "));
        }
        // On open ground only the new roads are needed to check the
        // buildings and price. On a motorway allow for the old stretches.
        let mut trial = if plan.snapped() {
            self.world.graph().clone()
        } else {
            Graph::new()
        };
        let edit = plan.build(&mut trial);
        for (index, point) in self.town.blocked_roads(&trial, &edit) {
            shown
                .interchange_conflicts
                .extend([point.x, point.y, index as f32]);
        }
        if !shown.interchange_conflicts.is_empty() {
            return Err("Move marked sections clear of the building".into());
        }
        Ok(sim::budget::cost(&trial, &edit))
    }
}

impl Sim {
    /// Both maps show the usable part of each outer kerb in traffic order.
    pub fn ramp_kerbs(&self) -> impl Iterator<Item = (u32, i32, Vec<f32>)> + '_ {
        self.world.graph().live_segments().filter_map(move |id| {
            let (level, points) = self.ramp_edge(id)?;
            Some((
                id.0,
                level,
                points.into_iter().flat_map(|p| p.to_array()).collect(),
            ))
        })
    }

    fn ramp_edge(&self, id: SegmentId) -> Option<(i32, Vec<Vec2>)> {
        let graph = self.world.graph();
        if !eligible(graph, id) {
            return None;
        }
        let road = graph.segment(id);
        let points = road.line_between(
            road.lanes().kerbs().0,
            MARGIN,
            road.centre.length() - MARGIN,
        );
        Some((graph.node(road.from).level.into(), points))
    }
}

// Leave room for a through road on both sides of the split.
const MARGIN: f32 = sim::editor::STREET_ROOM + 1.;

fn eligible(graph: &Graph, id: SegmentId) -> bool {
    if !graph.segment_is_live(id) {
        return false;
    }
    let road = graph.segment(id);
    road.area().outside_town()
        && road.backward.is_empty()
        && road.lanes().added == 0
        && graph.node(road.from).level == graph.node(road.to).level
        && road.centre.length() > 2. * MARGIN
}

#[wasm_bindgen]
impl Sim {
    pub fn ramp_available(&self, road: u32) -> bool {
        self.lanes_unlocked(sim::graph::Lanes::one_way(1))
            && eligible(self.world.graph(), SegmentId(road))
    }

    /// Point count, road, level, then x/y pairs in traffic order.
    pub fn ramp_edges(&self) -> Vec<f32> {
        let mut edges = Vec::new();
        for (id, level, points) in self.ramp_kerbs() {
            edges.extend([(points.len() / 2) as f32, id as f32, level as f32]);
            edges.extend(points);
        }
        edges
    }

    /// Recheck the kerb, direction and price on confirmation. The ordinary
    /// drawing tools keep their settings while the ramp uses a single lane.
    pub fn guided_ramp(
        &mut self,
        road: u32,
        line: &[f32],
        reach: f32,
        entering: bool,
        confirm: bool,
    ) -> bool {
        self.road_stop();
        let &[x, y, u, v] = line else { return false };
        let start = Vec2::new(x, y);
        let delta = Vec2::new(u, v) - start;
        if !delta.is_finite() || !reach.is_finite() || reach <= 0. {
            return false;
        }
        let site = self.ramp_edge(SegmentId(road)).and_then(|(level, points)| {
            points.windows(2).find_map(|pair| {
                let span = pair[1] - pair[0];
                let dir = span.try_normalize()?;
                let along = (start - pair[0]).dot(dir).clamp(0., span.length());
                (start.distance(pair[0] + along * dir) < 0.05).then_some((level, dir))
            })
        });
        let Some((level, direction)) = site else {
            self.shown.note = "Choose a highlighted highway edge".into();
            return false;
        };
        let slip = sim::catalogue::ROADS
            .iter()
            .find(|r| r.name == "Slip road")
            .unwrap();
        if !self.lanes_unlocked(slip.lanes) {
            self.shown.note = "Slip roads are still locked".into();
            return false;
        }
        let Some(target) = self.ramp_target_level(u, v, reach) else {
            self.shown.note = "Two levels here · Aim farther along the road".into();
            return false;
        };
        let speed = slip.speed as f32 / 3.6;
        let settings = (
            self.road_lanes,
            self.highway_pair,
            self.road_level,
            self.road_held,
            self.slip_lane,
            self.road_curve_mode,
        );
        self.road_lanes = slip.lanes;
        self.highway_pair = false;
        self.road_held = false;
        self.slip_lane = true;
        self.road_curve_mode = 1;
        self.set_road_level(level);
        self.set_road_flipped(entering);
        self.road_click(x, y, 0.5, true, false, speed);
        let from = self.road_level();
        self.set_road_level(target);
        self.road_preview(u, v, reach, true, false, speed);
        let along = direction.dot(delta) * if entering { -1. } else { 1. };
        let problem = if delta.length() < 30. {
            Some("Too short · Move at least 30 m from the highway")
        } else if direction.perp_dot(delta) <= 0. {
            Some("Stay on the right of the traffic arrows")
        } else if along < delta.length() / 2. {
            Some(if entering {
                "Start farther behind the merge · Keep within 60°"
            } else {
                "End farther ahead of the exit · Keep within 60°"
            })
        } else if !self.shown.buildable {
            None
        } else if from != level {
            Some("Choose a level stretch away from the bridge")
        } else if !pin_has_lane(&self.shown.slips, entering) {
            Some("No room for a speed-change lane · Move away from the junction")
        } else {
            None
        };
        if let Some(reason) = problem {
            self.shown.note = reason.into();
            self.shown.buildable = false;
        }
        let built =
            confirm && self.shown.buildable && self.road_click(u, v, reach, true, false, speed);
        self.tool.stop();
        self.end_flip();
        (
            self.road_lanes,
            self.highway_pair,
            self.road_level,
            self.road_held,
            self.slip_lane,
            self.road_curve_mode,
        ) = settings;
        built
    }
}

// A speed-change lane at the far end alone does not count.
fn pin_has_lane(mut data: &[f32], entering: bool) -> bool {
    while !data.is_empty() {
        let count = data[0] as usize;
        if count >= 2 && data[1] == u8::from(entering) as f32 {
            return true;
        }
        data = &data[4 + 2 * count..];
    }
    false
}
