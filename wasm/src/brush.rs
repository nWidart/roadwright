//! The bulldozer's brush, for the page. The rules are in `sim::brush`.

use sim::brush;
use wasm_bindgen::prelude::*;

use crate::{Sim, points};

#[wasm_bindgen]
impl Sim {
    /// What a stroke of the brush, `radius` metres round, along `stroke`
    /// would take away. `stroke` is x, y pairs; one pair is a dab. First the
    /// refund and number of buildings losing access, then for each stretch of
    /// road the number of its points, its width kerb to kerb, m, and x, y
    /// for each point.
    pub fn brush_preview(&self, stroke: &[f32], radius: f32) -> Vec<f32> {
        let graph = self.world.graph();
        let plan = brush::plan_with_town(graph, &points(stroke), radius, Some(&self.town));
        let mut shown = vec![
            -self.world.budget().price(plan.cost) as f32,
            plan.lost_access as f32,
        ];
        for stretch in &plan.stretches {
            let line = stretch.line(graph);
            let width = graph.segment(stretch.segment).lanes().width();
            shown.extend([line.len() as f32, width]);
            shown.extend(line.iter().flat_map(|point| [point.x, point.y]));
        }
        shown
    }

    /// Takes away what `brush_preview` shows, with the vehicles on it, as
    /// one change. Returns whether it took any road.
    pub fn brush(&mut self, stroke: &[f32], radius: f32) -> bool {
        let plan = brush::plan(self.world.graph(), &points(stroke), radius);
        if plan.stretches.is_empty() {
            return false;
        }
        // Taking road away gives metres back, so nothing can refuse it.
        self.changing_roads(false, |sim| {
            sim.world.edit(|graph| (brush::build(graph, &plan), ()))
        });
        true
    }
}
