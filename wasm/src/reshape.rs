use crate::{Change, Selected, Shown, Sim};
use glam::Vec2;
use sim::reshape::{self, Reshape};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl Sim {
    /// The snapped point, junction flag and all roads that would bend.
    pub fn reshape_pick(&mut self, x: f32, y: f32, reach: f32) -> Vec<f32> {
        let Some((point, junction, roads)) = self.reshape_target(x, y, reach) else {
            return vec![];
        };
        let mut pick = vec![point.x, point.y, u8::from(junction) as f32];
        pick.extend(roads.iter().map(|id| id.0 as f32));
        pick
    }

    pub fn reshape_preview(&mut self, a: f32, b: f32, x: f32, y: f32, reach: f32) {
        self.reshape(Vec2::new(a, b), Vec2::new(x, y), reach);
    }

    pub fn reshape_build(&mut self, a: f32, b: f32, x: f32, y: f32, reach: f32) -> bool {
        let Some(plan) = self.reshape(Vec2::new(a, b), Vec2::new(x, y), reach) else {
            return false;
        };
        if !self.shown.buildable {
            return false;
        }
        let Some(edit) = plan.build(&mut self.world, &mut self.town) else {
            return false;
        };
        self.finish_reshape(&edit);
        self.record(Change::Reshape(Box::new(edit)));
        true
    }
}

impl Sim {
    fn reshape_target(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
    ) -> Option<(Vec2, bool, Vec<sim::graph::SegmentId>)> {
        let graph = self.world.graph();
        let anchor = sim::editor::anchor_at(graph, Vec2::new(x, y), reach);
        let point = anchor.point(graph);
        let roads: Vec<_> = match anchor {
            sim::editor::Anchor::Node(node) => graph.segments_at(node),
            sim::editor::Anchor::Road { segment, .. } => vec![segment],
            sim::editor::Anchor::Free(_) => vec![],
        };
        let prompt = roads.is_empty() && graph.nearest_segment(Vec2::new(x, y), reach).is_none();
        let note = if prompt {
            "Choose a ground road or junction."
        } else if roads.is_empty() {
            "Choose a ground road."
        } else if let Err(note) = roads
            .iter()
            .try_for_each(|&id| reshape::check_road(graph, id))
        {
            note
        } else {
            self.show(Shown::default());
            return Some((point, matches!(anchor, sim::editor::Anchor::Node(_)), roads));
        };
        self.show(Shown {
            prompt,
            note: note.into(),
            ..Shown::default()
        });
        None
    }

    /// The point to mark while picking a bend or a junction on a touch screen.
    pub fn reshape_anchor(&mut self, x: f32, y: f32, reach: f32) -> Option<(f32, f32, bool)> {
        self.reshape_target(x, y, reach)
            .map(|(point, junction, _)| (point.x, point.y, junction))
    }

    pub(crate) fn finish_reshape(&mut self, edit: &reshape::Change) {
        if let Some(Selected::Road(id)) = self.selected
            && edit.affects(id)
        {
            self.selected = None;
        }
        self.tool.stop();
        self.end_flip();
        self.write_frame();
    }

    fn reshape(&mut self, from: Vec2, to: Vec2, reach: f32) -> Option<Reshape> {
        let plan = reshape::plan(&self.world, &self.town, from, to, reach);
        let mut shown = Shown::default();
        if let Some(plan) = &plan {
            let graph = self.world.graph();
            for (line, id) in plan.lines() {
                let lanes = graph.segment(id).lanes();
                shown.styles.extend(crate::preview::road_style(
                    lanes,
                    graph.segment(id).speed_limit,
                ));
                shown
                    .line_sidewalks
                    .push(crate::sidewalks::has_sidewalk(graph, id) as u8);
                shown.lines.push(line.points().len() as f32);
                shown
                    .lines
                    .extend(line.points().iter().flat_map(|p| [p.x, p.y]));
                shown
                    .line_kinds
                    .extend([lanes.width(), f32::from(lanes.backward == 0)]);
            }
            shown.buildable = plan.problem.is_none();
            shown.note = plan
                .problem
                .clone()
                .unwrap_or_else(|| "Click to reshape".into());
        } else {
            shown.note = "Move the pointer to change the road.".into();
        }
        self.show(shown);
        if let Some(plan) = &plan
            && self.shown.buildable
        {
            self.price(plan.cost);
        }
        plan
    }
}

#[cfg(test)]
mod tests;
