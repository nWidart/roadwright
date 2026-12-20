//! Guided ramps and manual slip roads use the same trial edit and turns.
use crate::{Shown, Sim};
use glam::Vec2;
use sim::editor::{self, Anchor, Plan};
use sim::graph::{Graph, SegmentId};

pub(super) fn is_slip(lanes: sim::graph::Lanes, speed: f32) -> bool {
    lanes == sim::graph::Lanes::one_way(1) && sim::catalogue::kmh(speed) == 50
}

impl Sim {
    /// Follow the nearest deck. Open ground still means a ground-level end.
    pub fn ramp_target_level(&self, x: f32, y: f32, reach: f32) -> Option<i32> {
        let graph = self.world.graph();
        let point = Vec2::new(x, y);
        let mut targets = (sim::elevation::LOWEST..=sim::elevation::HIGHEST)
            .filter_map(|level| {
                let anchor = sim::editor::anchor_at_level(graph, point, reach, level);
                (!anchor.is_free()).then(|| (point.distance(anchor.point(graph)), level))
            })
            .collect::<Vec<_>>();
        targets.sort_by(|a, b| a.0.total_cmp(&b.0));
        match targets.as_slice() {
            [] => Some(0),
            // Two decks under the same pointer need an explicit choice.
            [(first, _), (second, _), ..] if second - first < 0.1 => None,
            [(_, level), ..] => Some((*level).into()),
        }
    }
}

pub(super) fn target_problem(
    graph: &Graph,
    plan: &Plan,
    options: editor::Options,
) -> Option<String> {
    // A crossing through the opposite carriageway would create a yield
    // junction. Grade-separated passes are separate from crossings.
    let wrong_side =
        [(plan.start, true), (plan.end, false)]
            .into_iter()
            .any(|(anchor, leaving)| {
                matches!(anchor, Anchor::Road { .. })
                    && anchor.on_divided_highway(graph)
                    && !plan.slips.iter().any(|s| s.leaving == leaving)
            })
            || plan
                .crossings
                .iter()
                .any(|c| c.on.on_divided_highway(graph));
    if wrong_side {
        return Some("Pick the outside edge and follow traffic · Flip for an entrance".into());
    }
    let flipped = options.flipped;
    let (tip, level) = if flipped {
        (plan.start, plan.levels[0])
    } else {
        (plan.end, plan.levels[1])
    };
    let Anchor::Free(point) = tip else {
        return None;
    };
    if !options.assist {
        return None;
    }
    // On a shallow approach the arc can run quite far while the end
    // still sits just beyond the bridge kerb. Measure across the deck.
    if let Some(pass) = plan.passes.iter().find(|pass| match pass.on {
        Anchor::Road { segment, .. } => graph
            .segment(segment)
            .centre
            .nearest_within(point, editor::STREET_ROOM)
            .is_some(),
        _ => point.distance(pass.point) < editor::STREET_ROOM,
    }) {
        return Some(format!(
            "Passes a road at level {} · Match its level or extend past it",
            pass.level
        ));
    }
    if let Some((id, _)) = graph.nearest_segment(point, options.reach) {
        let road = graph.segment(id);
        let target = graph.node(road.from).level;
        return Some(if target != graph.node(road.to).level {
            "Cannot join a slope · Aim at a level stretch".into()
        } else if target != level {
            format!("Road at level {target} · Match its level or extend past it")
        } else {
            "Open end · Aim at the road or move clear".into()
        });
    }
    None
}

/// A snapped node alone says nothing about which way traffic can turn.
pub(super) fn check_turns(
    graph: &Graph,
    plan: &Plan,
    roads: &[SegmentId],
    flipped: bool,
    shown: &mut Shown,
) {
    let first = graph.segment(roads[0]);
    let last = graph.segment(*roads.last().unwrap());
    let into = graph
        .in_edges(first.from)
        .iter()
        .any(|&lane| graph.turns(lane).iter().any(|t| t.exit == first.forward[0]));
    let out = !graph.turns(last.forward[0]).is_empty();
    if (!plan.start.is_free() && !into) || (!plan.end.is_free() && !out) {
        shown.note = "No turn in this direction · Flip or choose another road".into();
        shown.buildable = false;
    } else {
        let tip = if flipped { plan.start } else { plan.end };
        if tip.is_free() {
            shown.note += " · Open end";
        } else if plan.slips.len() < 2 && matches!(tip, Anchor::Road { .. }) {
            shown.note += " · Connected";
        }
    }
}
