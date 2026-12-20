//! Draw the middle of a divided highway. Its two sides are ordinary
//! one-way roads, as far apart as the arms of an interchange.

use super::{
    Anchor, Layout, Options, RoadTool, anchor_at_level, build::try_piece, finish, held_arc, shape,
    short_turn,
};
use crate::curve::Bezier;
use crate::graph::{Edit, Graph};
use crate::interchange::{OFFSET, carriageway};
use glam::Vec2;

#[derive(Clone, Copy)]
pub struct HighwayEnd {
    pub point: Vec2,
    pub heading: Option<Vec2>,
}

impl HighwayEnd {
    /// Pick either road end or the gap between them. The way back must
    /// end alongside it, face the other way and be at the same level.
    pub fn at(graph: &Graph, pointer: Vec2, options: Options) -> Self {
        let reach = options.reach();
        let mut best = Self {
            point: pointer,
            heading: None,
        };
        let mut nearest = f32::INFINITY;
        for node in graph.live_nodes() {
            let at = graph.node(node);
            if at.level != options.level || at.pos.distance(pointer) > reach + OFFSET {
                continue;
            }
            let [id] = graph.segments_at(node)[..] else {
                continue;
            };
            let road = graph.segment(id);
            if !carriageway(road) {
                continue;
            }
            let heading = -road.direction_from(node);
            let across = heading.perp() * if node == road.to { -OFFSET } else { OFFSET };
            let point = at.pos + across;
            let distance = at.pos.distance(pointer).min(point.distance(pointer));
            if distance > reach || distance >= nearest {
                continue;
            }
            let Anchor::Node(other) = anchor_at_level(graph, point + across, 0.1, options.level)
            else {
                continue;
            };
            let [back] = graph.segments_at(other)[..] else {
                continue;
            };
            let back = graph.segment(back);
            if carriageway(back)
                && (node == road.to) != (other == back.to)
                && back.direction_from(other).dot(heading) < -0.999
            {
                best = Self {
                    point,
                    heading: Some(heading),
                };
                nearest = distance;
            }
        }
        best
    }
}

pub struct Highway {
    pub layout: Layout,
    pub next: Option<HighwayEnd>,
    pub radius: Option<f32>,
}

/// Fit bends to the median. Where two highways meet, match the
/// direction at both ends so that all four road ends line up.
fn median(
    graph: &Graph,
    start: HighwayEnd,
    end: HighwayEnd,
    options: Options,
    short: bool,
    ramp: bool,
) -> Vec<Bezier> {
    let (from, to) = (start.point, end.point);
    match (start.heading, end.heading) {
        (Some(out), Some(back)) => vec![Bezier::between(from, out, to, -back)],
        (None, Some(back)) => vec![Bezier::arc_to(to, back, from).reversed()],
        (Some(out), None)
            if short
                && !ramp
                && !options.straight
                && options.held().is_none()
                && let Some(turn) =
                    short_turn::turn_to(from, out, to, Anchor::Free(to), options) =>
        {
            turn.pieces
        }
        _ => {
            let a = Anchor::Free(from);
            let held = start
                .heading
                .and_then(|out| held_arc(graph, a, out, to, [None; 2], options));
            let line = held.map(|(arc, _)| arc).unwrap_or_else(|| {
                shape(
                    graph,
                    a,
                    start.heading,
                    Anchor::Free(to),
                    None,
                    &[],
                    to,
                    options,
                )
                .0
            });
            if ramp && line.piece_count(0., 1.) > 1 {
                vec![Bezier::straight(from, to)]
            } else {
                line.pieces(0., 1.)
            }
        }
    }
}

impl RoadTool {
    /// Try both carriageways in order. If either fails, leave neither
    /// on the map but keep both plans for the preview.
    pub fn lay_highway(
        &self,
        graph: &mut Graph,
        pointer: Vec2,
        options: Options,
        short: bool,
        speed: f32,
    ) -> (Edit, Highway) {
        let start = self.highway_start().expect("started a highway");
        let end = HighwayEnd::at(graph, pointer, options);
        let levels = [self.start_level().unwrap(), options.level];
        // Bend the median before offsetting either side. An existing pair
        // fixes the approach direction at its end.
        let centre = if start.heading.is_none()
            && end.heading.is_none()
            && let Some(bend) = self.highway_bend(end.point, options)
        {
            vec![bend]
        } else {
            median(graph, start, end, options, short, levels[0] != levels[1])
        };
        let last = centre.last().unwrap();
        let next = end.heading.is_none().then_some(HighwayEnd {
            point: last.end(),
            heading: Some(last.direction(1.)),
        });
        let radius = centre.iter().find_map(|c| c.as_arc().map(|arc| arc.radius));
        let mut edit = Edit::default();
        let mut layout = Layout::default();
        for reverse in [false, true] {
            let side = if reverse { -OFFSET } else { OFFSET };
            let heights = if reverse {
                [levels[1], levels[0]]
            } else {
                levels
            };
            for (i, curve) in centre.iter().enumerate() {
                let mut piece = curve.offset(side);
                // Even a straight piece must meet both old ends when
                // the player holds Shift and draws at an angle.
                let first = if i == 0
                    && let Some(out) = start.heading
                {
                    start.point + out.perp() * side
                } else {
                    piece.start()
                };
                // A zero-length curve has no direction of its own.
                // Its two offsets must also have zero length.
                piece = if start.point.distance(end.point) < super::MIN_LENGTH {
                    Bezier::straight(first, first)
                } else {
                    piece.pinned(first, piece.end())
                };
                if reverse {
                    piece = piece.reversed();
                }
                let a = anchor_at_level(graph, piece.start(), super::JOIN, heights[0]);
                let b = anchor_at_level(graph, piece.end(), super::JOIN, heights[1]);
                let piece = piece.pinned(a.point(graph), b.point(graph));
                let mut plan = finish(graph, piece, a, b, heights, options.lanes);
                if let Some((piece, _)) = try_piece(graph, &mut plan, speed, options.lanes) {
                    edit.then(piece);
                }
                layout.plans.push(plan);
            }
        }
        if layout.problem().is_some() {
            graph.revert(&edit);
            edit = Edit::default();
        }
        (
            edit,
            Highway {
                layout,
                next,
                radius,
            },
        )
    }
}

impl Anchor {
    /// Divided roads are two ordinary roads. Look across the median at
    /// the join itself, so splitting or removing either side takes effect immediately.
    pub fn on_divided_highway(self, graph: &Graph) -> bool {
        let paired = |id, along| {
            let road = graph.segment(id);
            if !road.area().outside_town() || !road.backward.is_empty() || road.forward.len() < 2 {
                return false;
            }
            let ahead = road.centre.direction_at(along);
            let across = road.centre.point_at(along) - ahead.perp() * (2. * OFFSET);
            let level = graph.node(road.from).level;
            graph.live_segments().any(|other| {
                let back = graph.segment(other);
                back.area().outside_town()
                    && back.backward.is_empty()
                    && back.forward.len() >= 2
                    && graph.node(back.from).level == level
                    && graph.node(back.to).level == level
                    && back
                        .centre
                        .nearest_within(across, crate::graph::LANE_WIDTH)
                        .is_some_and(|(at, _)| back.centre.direction_at(at).dot(ahead) < -0.95)
            })
        };
        match self {
            Anchor::Free(_) => false,
            Anchor::Road { segment, along } => paired(segment, along),
            Anchor::Node(node) => graph.segments_at(node).into_iter().any(|id| {
                let road = graph.segment(id);
                paired(
                    id,
                    if road.from == node {
                        0.
                    } else {
                        road.centre.length()
                    },
                )
            }),
        }
    }
}
