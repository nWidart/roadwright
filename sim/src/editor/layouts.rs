//! Try a set of roads together and build them as one edit.

use super::build::build_with;
use super::snapping::roomy_anchor;
use super::{JOIN, Plan, Problem, finish};
use crate::curve::Bezier;
use crate::graph::{Edit, Graph, Lanes};

/// Several roads worked out together: each planned against the roads there
/// would be once those before it were built.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub plans: Vec<Plan>,
}

impl Layout {
    /// The first thing that stops the whole layout being built.
    pub fn problem(&self) -> Option<Problem> {
        self.plans.iter().find_map(|plan| plan.problem)
    }

    /// What is wrong with the layout, or how much road it is.
    pub fn summary(&self) -> String {
        if let Some(problem) = self.problem() {
            return problem.to_string();
        }
        let length: f32 = self.plans.iter().map(|plan| plan.line.length()).sum();
        let mut summary = format!("{length:.0} m of road");
        let over_water: f32 = self.plans.iter().map(Plan::over_water).sum();
        if over_water > 0.0 {
            summary += &format!(" · bridge {over_water:.0} m");
        }
        summary
    }
}

/// Works out the roads with `lanes` that `pieces` would make, without
/// building them.
pub fn plan_layout(graph: &Graph, pieces: &[Bezier], lanes: Lanes) -> Layout {
    let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
    plan_layout_with_lanes(graph, &styled)
}

/// Works out the roads that `(piece, lanes)` pairs would make, without
/// building them.
pub fn plan_layout_with_lanes(graph: &Graph, pieces: &[(Bezier, Lanes)]) -> Layout {
    let mut trial = graph.clone();
    let (_, plans) = lay_with_lanes(&mut trial, pieces, 1.0);
    Layout { plans }
}

/// Builds the roads that `pieces` make with `lanes`, as one change. One-way
/// roads run the way each piece goes. Builds nothing if any of them
/// cannot be built.
pub fn build_layout(graph: &mut Graph, pieces: &[Bezier], speed_limit: f32, lanes: Lanes) -> Edit {
    let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
    build_layout_with_lanes(graph, &styled, speed_limit)
}

/// Builds the roads that `(piece, lanes)` pairs make, as one change. Builds
/// nothing if any of them cannot be built.
pub fn build_layout_with_lanes(
    graph: &mut Graph,
    pieces: &[(Bezier, Lanes)],
    speed_limit: f32,
) -> Edit {
    try_build_layout(graph, pieces, speed_limit).unwrap_or_default()
}

/// Builds the roads that `(piece, lanes)` pairs make, as one change, or
/// says what stops one of them being built: then nothing is built.
pub fn try_build_layout(
    graph: &mut Graph,
    pieces: &[(Bezier, Lanes)],
    speed_limit: f32,
) -> Result<Edit, Problem> {
    let (edit, plans) = lay_with_lanes(graph, pieces, speed_limit);
    match (Layout { plans }).problem() {
        Some(problem) => {
            graph.revert(&edit);
            Err(problem)
        }
        None => Ok(edit),
    }
}

/// Plans and builds each `(piece, lanes)` pair in turn, each end joining
/// whatever is right there. A piece that cannot be built is planned but left out.
fn lay_with_lanes(
    graph: &mut Graph,
    pieces: &[(Bezier, Lanes)],
    speed_limit: f32,
) -> (Edit, Vec<Plan>) {
    let mut edit = Edit::default();
    let mut plans = Vec::new();
    for &(piece, lanes) in pieces {
        let start = roomy_anchor(graph, piece.start(), JOIN);
        let end = roomy_anchor(graph, piece.end(), JOIN);
        let curve = piece.pinned(start.point(graph), end.point(graph));
        let plan = finish(graph, curve, start, end, [0, 0], lanes);
        if plan.problem.is_none() {
            edit.then(build_with(graph, &plan, speed_limit, lanes).0);
        }
        plans.push(plan);
    }
    (edit, plans)
}
