//! The bulldozer's brush: a stroke of the pointer takes away the roads
//! under it, as much or as little of each as it covers. A road the stroke
//! crosses is cut where the brush stops, and keeps the rest of its length
//! with a dead end there.
//!
//! The brush is a round tip of `radius` metres drawn along the stroke. It
//! takes the stretch of each road whose middle passes under it. What is
//! left of a road must still be a road: a piece shorter than
//! `editor::MIN_LENGTH`, or too short for the junction at its end, goes
//! too. A ramp, which climbs from one level to another, cannot end part way
//! up, so the brush takes all of one it touches.
//!
//! Like a planned road, a stroke is worked out first, for the preview, and
//! the same plan is then built as one change.

use glam::Vec2;

use crate::budget;
use crate::curve::squared_gap;
use crate::editor::{self, MIN_LENGTH};
use crate::graph::{Edit, Graph, NodeId, SegmentId};

/// How far apart the brush tests the middle of a road, m. Where it stops
/// covering the road between two tests is then found more finely.
const STEP: f32 = 0.5;

/// How near the brush finds where it stops covering a road, m. A stretch
/// shorter than this is where the brush only grazes a road, as at the end
/// that the last dab cut, and is left alone; a piece left this much short
/// of a road's least length is long enough.
const FINE: f32 = 0.01;

/// A stretch of one road that the brush takes away, in metres along the
/// middle of the road from its `from` end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub segment: SegmentId,
    pub from: f32,
    pub to: f32,
}

impl Stretch {
    /// Its middle, as points.
    pub fn line(&self, graph: &Graph) -> Vec<Vec2> {
        (graph.segment(self.segment).centre).stretch(self.from, self.to)
    }
}

/// What a stroke of the brush takes away.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// In the order of the roads, each road's from its `from` end.
    pub stretches: Vec<Stretch>,
    /// What taking them away costs, in metres of road (see
    /// `budget::cost`): below zero, as it gives metres back.
    pub cost: i32,
    pub lost_access: usize,
}

/// What a brush of `radius` takes away along `stroke`, a line of points:
/// one point for a dab.
pub fn plan(graph: &Graph, stroke: &[Vec2], radius: f32) -> Plan {
    plan_with_town(graph, stroke, radius, None)
}

/// Use the final trial map so a driveway can reconnect to either remaining end.
pub fn plan_with_town(
    graph: &Graph,
    stroke: &[Vec2],
    radius: f32,
    town: Option<&crate::town::Town>,
) -> Plan {
    if stroke.is_empty() {
        return Plan::default();
    }
    let tip = Tip { stroke, radius };
    let mut stretches = tidy(
        graph,
        (graph.live_segments()).flat_map(|segment| tip.covers(graph, segment)),
    );
    if stretches.is_empty() {
        return Plan::default();
    }
    // A piece left too short for the junction at its end goes too. Taking
    // it away makes that junction smaller, so this settles in a few rounds.
    for round in 1.. {
        let mut trial = graph.clone();
        let (edit, kept) = cut(&mut trial, &stretches);
        let short: Vec<Stretch> = (kept.into_iter())
            .filter(|&(_, piece)| trial.segment(piece).centre.length() < trial.needs(piece) - 1e-3)
            .map(|(stretch, _)| stretch)
            .collect();
        if short.is_empty() || round == 4 {
            let cost = budget::cost(&trial, &edit);
            let lost_access = town.map_or(0, |town| town.lost_access(&trial, &edit));
            return Plan {
                stretches,
                cost,
                lost_access,
            };
        }
        stretches = tidy(graph, stretches.into_iter().chain(short));
    }
    unreachable!("the rounds end")
}

/// Takes away what `plan` found, as one change: each road with a stretch
/// gone is built again as the pieces that are left, and a node left with
/// no road goes.
pub fn build(graph: &mut Graph, plan: &Plan) -> Edit {
    cut(graph, &plan.stretches).0
}

/// Whether a brush of `radius` drawn along `stroke` covers `point`.
pub fn covers(stroke: &[Vec2], radius: f32, point: Vec2) -> bool {
    !stroke.is_empty()
        && (Tip { stroke, radius }.pieces()).any(|(a, b)| squared_gap(point, a, b).sqrt() <= radius)
}

/// The brush drawn along a stroke.
struct Tip<'a> {
    stroke: &'a [Vec2],
    radius: f32,
}

impl Tip<'_> {
    /// Each piece of the stroke, as its two ends. A dab is one piece that
    /// starts and ends at the same point.
    fn pieces(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let last = self.stroke.len() - 1;
        (0..last.max(1)).map(move |at| (self.stroke[at], self.stroke[(at + 1).min(last)]))
    }

    /// The stretches of `segment` under the brush, in order.
    fn covers(&self, graph: &Graph, segment: SegmentId) -> Vec<Stretch> {
        let centre = &graph.segment(segment).centre;
        // Only the pieces of the stroke that may reach the road are tested.
        let near: Vec<(Vec2, Vec2)> = (self.pieces())
            .filter(|&(a, b)| centre.may_reach((a + b) / 2.0, self.radius + a.distance(b) / 2.0))
            .collect();
        if near.is_empty() {
            return Vec::new();
        }
        let under = |along: f32| {
            let point = centre.point_at(along);
            (near.iter()).any(|&(a, b)| squared_gap(point, a, b).sqrt() <= self.radius)
        };
        let length = centre.length();
        let steps = (length / STEP).ceil().max(1.0) as usize;
        let at = |step: usize| length * step as f32 / steps as f32;
        let take = |from, to| Stretch { segment, from, to };
        let mut stretches = Vec::new();
        let mut start = under(0.0).then_some(0.0);
        for step in 1..=steps {
            let (before, along) = (at(step - 1), at(step));
            match (start, under(along)) {
                (None, true) => start = Some(edge(under, before, along)),
                (Some(from), false) => {
                    stretches.push(take(from, edge(under, along, before)));
                    start = None;
                }
                _ => {}
            }
        }
        stretches.extend(start.map(|from| take(from, length)));
        stretches.retain(|stretch| stretch.to - stretch.from >= FINE);
        // A ramp goes all or nothing.
        if graph.is_ramp(segment) && !stretches.is_empty() {
            return vec![take(0.0, length)];
        }
        stretches
    }
}

/// Where between `outside` and `inside`, two places along a road, the
/// brush starts to cover it, found by halving the gap.
fn edge(under: impl Fn(f32) -> bool, mut outside: f32, mut inside: f32) -> f32 {
    while (inside - outside).abs() > FINE / 2.0 {
        let middle = (outside + inside) / 2.0;
        if under(middle) {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    inside
}

/// Sorts the stretches by road and joins those that touch, then takes the
/// pieces between them that are too short to be a road as well.
fn tidy(graph: &Graph, stretches: impl IntoIterator<Item = Stretch>) -> Vec<Stretch> {
    let mut stretches: Vec<Stretch> = stretches.into_iter().collect();
    stretches.sort_by(|a, b| a.segment.cmp(&b.segment).then(a.from.total_cmp(&b.from)));
    let mut tidied: Vec<Stretch> = Vec::with_capacity(stretches.len());
    for mut stretch in stretches {
        let length = graph.segment(stretch.segment).centre.length();
        // What would be left before it, from the start or the last stretch.
        let last = tidied
            .last_mut()
            .filter(|last| last.segment == stretch.segment);
        let before = last.as_ref().map_or(0.0, |last| last.to);
        if stretch.from - before < MIN_LENGTH - FINE {
            stretch.from = before;
        }
        if length - stretch.to < MIN_LENGTH - FINE {
            stretch.to = length;
        }
        match last {
            Some(last) if stretch.from <= last.to => last.to = last.to.max(stretch.to),
            _ => tidied.push(stretch),
        }
    }
    tidied
}

/// Takes the stretches away. Returns the change, and each piece of road
/// that was left, with the stretch of the old road it covers.
fn cut(graph: &mut Graph, stretches: &[Stretch]) -> (Edit, Vec<(Stretch, SegmentId)>) {
    let mut edit = Edit::default();
    let mut kept = Vec::new();
    let mut cleanup = Vec::new();
    for stretch in stretches {
        let road = graph.segment(stretch.segment);
        if stretch.from == 0.0 {
            cleanup.extend(editor::auxiliary_lane(graph, stretch.segment, road.from));
        }
        if stretch.to == road.centre.length() {
            cleanup.extend(editor::auxiliary_lane(graph, stretch.segment, road.to));
        }
    }
    let mut ends: Vec<NodeId> = Vec::new();
    for gone in stretches.chunk_by(|a, b| a.segment == b.segment) {
        let segment = gone[0].segment;
        let road = graph.segment(segment).clone();
        graph.remove_segment(segment);
        edit.removed_segments.push(segment);
        ends.extend([road.from, road.to]);

        // A dab at a fork cuts both the ramp and the widened road.
        // Narrow the pieces we keep as well as any untouched stretches.
        let lanes = if cleanup.contains(&segment) {
            road.lanes().without_auxiliary()
        } else {
            road.lanes()
        };
        // The pieces between the stretches, each with a node at a cut.
        let length = road.centre.length();
        let level = graph.node(road.from).level;
        let mut node_at = |along: f32, graph: &mut Graph| match along {
            0.0 => road.from,
            along if along >= length => road.to,
            along => {
                let point = road.curve.point(road.centre.param_at(along));
                let node = graph.add_node_at_level(point.x, point.y, level);
                edit.added_nodes.push(node);
                node
            }
        };
        let mut from = 0.0;
        let gaps = (gone.iter())
            .map(|stretch| (stretch.from, stretch.to))
            .chain([(length, length)]);
        for (to, next) in gaps {
            if to > from {
                let ends =
                    [from, to].map(|along| (road.centre.param_at(along), node_at(along, graph)));
                let piece = editor::add_piece(graph, &road, ends[0], ends[1], lanes);
                edit.added_segments.push(piece);
                kept.push((Stretch { segment, from, to }, piece));
            }
            from = next;
        }
    }
    editor::trim_lanes(graph, &mut edit, &cleanup);
    ends.sort();
    ends.dedup();
    editor::remove_bare_nodes(graph, ends, &mut edit);
    (edit, kept)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::graph::Lanes;

    const SPEED: f32 = 14.0;

    fn point(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// A straight two-way street from (0, 0) to (100, 0).
    fn street() -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
        let curve = Bezier::straight(point(0.0, 0.0), point(100.0, 0.0));
        let road = graph.add_segment_with(a, b, curve, SPEED, Lanes::two_way(1));
        (graph, road)
    }

    /// Every road, each as where it runs from and to, rounded to a tenth of
    /// a metre, west to east.
    fn roads(graph: &Graph) -> Vec<(f32, f32)> {
        let round = |x: f32| (x * 10.0).round() / 10.0;
        let mut roads: Vec<(f32, f32)> = (graph.live_segments())
            .map(|segment| {
                let centre = &graph.segment(segment).centre;
                let (a, b) = (centre.point_at(0.0).x, centre.point_at(centre.length()).x);
                (round(a.min(b)), round(a.max(b)))
            })
            .collect();
        roads.sort_by(|a, b| a.0.total_cmp(&b.0));
        roads
    }

    fn brush(graph: &mut Graph, stroke: &[Vec2], radius: f32) -> Edit {
        let plan = plan(graph, stroke, radius);
        build(graph, &plan)
    }

    #[test]
    fn a_dab_or_repeated_point_covers_exactly_the_brush_radius() {
        let start = point(10.0, 20.0);
        for stroke in [&[start][..], &[start, start], &[start, point(20.0, 20.0)]] {
            assert!(covers(stroke, 5.0, point(7.0, 16.0)));
            assert!(!covers(stroke, 5.0, point(6.99, 16.0)));
        }
    }

    #[test]
    fn a_dab_cuts_a_gap_as_wide_as_the_brush() {
        let (mut graph, _) = street();
        let edit = brush(&mut graph, &[point(50.0, 3.0)], 5.0);
        // The brush reaches 4 m either side of x = 50 on the middle line.
        assert_eq!(roads(&graph), [(0.0, 46.0), (54.0, 100.0)]);
        assert_eq!(edit.added_nodes.len(), 2);
        assert_eq!(edit.removed_nodes, []);
    }

    #[test]
    fn a_stroke_takes_the_road_along_it() {
        let (mut graph, _) = street();
        let stroke = [point(20.0, 0.0), point(40.0, 1.0), point(60.0, 0.0)];
        brush(&mut graph, &stroke, 2.0);
        assert_eq!(roads(&graph), [(0.0, 18.0), (62.0, 100.0)]);
    }

    #[test]
    fn a_stroke_off_the_road_takes_nothing() {
        let (graph, _) = street();
        assert_eq!(plan(&graph, &[point(50.0, 6.0)], 5.0), Plan::default());
        assert_eq!(plan(&graph, &[], 5.0), Plan::default());
    }

    #[test]
    fn the_brush_can_take_a_metre_of_road() {
        let (mut graph, _) = street();
        brush(&mut graph, &[point(50.0, 0.0)], 0.5);
        assert_eq!(roads(&graph), [(0.0, 49.5), (50.5, 100.0)]);
        // A road a metre long, made by two such cuts, can go in one dab.
        brush(&mut graph, &[point(48.0, 0.0)], 0.5);
        assert_eq!(roads(&graph), [(0.0, 47.5), (48.5, 49.5), (50.5, 100.0)]);
        let edit = brush(&mut graph, &[point(49.0, 0.0)], 0.2);
        assert_eq!(roads(&graph), [(0.0, 47.5), (50.5, 100.0)]);
        assert_eq!(edit.removed_nodes.len(), 2, "its ends go with it");
    }

    #[test]
    fn a_brush_that_only_grazes_a_road_takes_nothing() {
        let (mut graph, _) = street();
        brush(&mut graph, &[point(50.0, 0.0)], 2.0);
        // The same dab again reaches the ends it cut, and no further.
        assert_eq!(plan(&graph, &[point(50.0, 0.0)], 2.0), Plan::default());
    }

    #[test]
    fn a_piece_too_short_to_be_a_road_goes_too() {
        let (mut graph, _) = street();
        // Half a metre would be left at the west end.
        brush(&mut graph, &[point(5.0, 0.0)], 4.5);
        assert_eq!(roads(&graph), [(9.5, 100.0)]);
        assert_eq!(graph.live_nodes().count(), 2);
    }

    /// A street from (0, 0) to (100, 0) through a junction at (50, 0), with
    /// a side street south to (50, 60). Returns the junction.
    fn tee() -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let nodes = [(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (50.0, 60.0)]
            .map(|(x, y)| graph.add_node(x, y));
        for (a, b) in [(0, 1), (1, 2), (1, 3)] {
            let (from, to) = (nodes[a], nodes[b]);
            let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, curve, SPEED, Lanes::two_way(1));
        }
        (graph, nodes[1])
    }

    /// The length of every road, rounded to a tenth of a metre, shortest
    /// first.
    fn lengths(graph: &Graph) -> Vec<f32> {
        let mut lengths: Vec<f32> = (graph.live_segments())
            .map(|segment| (graph.segment(segment).centre.length() * 10.0).round() / 10.0)
            .collect();
        lengths.sort_by(f32::total_cmp);
        lengths
    }

    #[test]
    fn a_dab_on_a_junction_takes_the_ends_of_its_roads() {
        let (mut graph, junction) = tee();
        let edit = brush(&mut graph, &[point(50.0, 0.0)], 5.0);
        assert_eq!(lengths(&graph), [45.0, 45.0, 55.0]);
        assert!(!graph.node_is_live(junction));
        assert_eq!(edit.removed_nodes, [junction]);
    }

    #[test]
    fn a_piece_too_short_for_its_junction_goes_too() {
        let (mut graph, junction) = tee();
        // A metre and a half would be left east of the junction, which
        // needs more room than that.
        brush(&mut graph, &[point(52.0, 0.0)], 0.5);
        assert_eq!(roads(&graph)[..2], [(0.0, 50.0), (50.0, 50.0)]);
        assert_eq!(roads(&graph)[2], (52.5, 100.0));
        assert_eq!(graph.segments_at(junction).len(), 2);
    }

    #[test]
    fn undoing_a_stroke_brings_the_road_back() {
        let (mut graph, road) = street();
        let edit = brush(&mut graph, &[point(50.0, 0.0)], 5.0);
        graph.revert(&edit);
        assert!(graph.segment_is_live(road));
        assert_eq!(roads(&graph), [(0.0, 100.0)]);
    }

    #[test]
    fn a_ramp_goes_whole() {
        let mut graph = Graph::new();
        let a = graph.add_node(0.0, 0.0);
        let b = graph.add_node_at_level(100.0, 0.0, 1);
        let curve = Bezier::straight(point(0.0, 0.0), point(100.0, 0.0));
        graph.add_segment_with(a, b, curve, SPEED, Lanes::two_way(1));
        brush(&mut graph, &[point(50.0, 0.0)], 2.0);
        assert_eq!(roads(&graph), []);
        assert_eq!(graph.live_nodes().count(), 0);
    }
}
