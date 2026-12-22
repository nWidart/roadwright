//! The roundabout tool: a one-way ring round a junction, or round a point on
//! a road or in open ground.
//!
//! Each road that met at the junction is cut back to the ring and joins it
//! at a node of its own. So does each road that ends near the ring and heads
//! for its middle: it is cut back to the ring, or carried on straight to it.
//! Traffic on the ring goes round anticlockwise, as it does where traffic
//! keeps right, and the roads coming in yield to it. Where roads meet the
//! ring far apart, the ring has nodes in between, so that no piece of it
//! bends through more than a third of a circle.

mod slips;
pub use slips::{SlipRoads, slip_roads};

use std::f32::consts::{PI, TAU};

use glam::Vec2;

use crate::curve::{Bezier, unit_vector};
use crate::editor::{Anchor, STREET_ROOM, roomy_anchor};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, NodeId, Segment, SegmentId};
use crate::terrain::Ground;

/// The ring grows by this many metres for each metre of half width of the
/// widest road that meets it.
const GROWTH: f32 = 2.0;
/// The largest ring, m.
const LARGEST: f32 = 50.0;
/// The most roads that meet one ring.
const MOST_ROADS: usize = 6;
/// The most of a circle one piece of the ring goes round.
const LONGEST_PIECE: f32 = TAU / 3.0;
/// The least room on each piece of the ring between the junctions at its
/// ends, m: about one car and the gap behind it.
const ROOM_ON_RING: f32 = 8.0;
/// Room a junction where a road meets the ring takes from the ring beyond
/// the half width of the widest road there, m. As much as the corner graph
/// rounds off, and a little more.
const CORNER: f32 = 2.5;
/// Clear ground between the ring and any road that does not join it, m.
const CLEARANCE: f32 = 4.0;
/// The most a road that ends near the ring may head away from its middle
/// and still join it, rad. One more aslant than this is in the way.
const ASLANT: f32 = PI / 4.0;
/// How many times the ring grows to make room for the roads it reaches,
/// at most. Each time it may reach the ends of more roads.
const MOST_GROWTHS: usize = 6;
/// Speed limit on the ring, m/s, unless every road that joins it is slower.
pub const RING_SPEED: f32 = 30.0 / 3.6;
/// How far apart the points at which the ground under the ring is checked
/// are, m.
const GROUND_STEP: f32 = 4.0;

/// How big a roundabout is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// A tight ring of one lane, for streets.
    Small,
    /// A ring of one lane.
    Medium,
    /// A wide ring of two lanes, for busy roads.
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    /// The lanes of its ring.
    pub fn lanes(self) -> Lanes {
        match self {
            Size::Small | Size::Medium => Lanes::one_way(1),
            Size::Large => Lanes::one_way(2),
        }
    }

    /// Its smallest ring, as the radius of its middle, m. It grows with the
    /// roads that meet it.
    fn smallest(self) -> f32 {
        match self {
            Size::Small => 11.0,
            Size::Medium => 18.0,
            Size::Large => 26.0,
        }
    }
}

/// A roundabout worked out but not built.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// What it goes round.
    pub at: Anchor,
    pub size: Size,
    pub centre: Vec2,
    /// Of the middle of the ring, m.
    pub radius: f32,
    /// Each road that meets the ring: the roads at what it goes round, then
    /// the roads that end near it and join it.
    pub arms: Vec<Arm>,
    /// Why it cannot be built, if it cannot.
    pub problem: Option<&'static str>,
}

impl Plan {
    /// Where each road meets the ring.
    pub fn meets(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.arms.iter().map(|arm| arm.at)
    }
}

/// A road that meets the ring: cut back to it, or carried on straight to
/// it from a dead end.
#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    /// Short pieces of the same straight street between the centre and this road.
    inner: Vec<(SegmentId, NodeId)>,
    road: SegmentId,
    /// The end of the road that the ring takes the place of: the junction
    /// it goes round, or a dead end.
    end: NodeId,
    /// Where the road is cut, along its middle from its start, m. At `end`
    /// if it is carried on to the ring.
    along: f32,
    /// Where the road meets the ring.
    at: Vec2,
}

/// Works out the roundabout of `size` that a click at `point` asks for:
/// round the junction or the road within `reach`, or else round the point
/// itself.
pub fn plan(graph: &Graph, point: Vec2, reach: f32, size: Size) -> Plan {
    let at = roomy_anchor(graph, point, reach);
    match at {
        Anchor::Road { segment, along } => {
            // As if the road were cut in two there first. The graph only
            // ever adds new ids, so the cut gives the same ones on the real
            // roads, and the arms found here stand for them too.
            let mut trial = graph.clone();
            let (_, node) = cut(&mut trial, segment, along);
            Plan {
                at,
                ..plan_at(&trial, Anchor::Node(node), size)
            }
        }
        _ => plan_at(graph, at, size),
    }
}

fn plan_at(graph: &Graph, at: Anchor, size: Size) -> Plan {
    let centre = at.point(graph);
    let middle = match at {
        Anchor::Node(node) => Some(node),
        _ => None,
    };
    let widest = (middle
        .map(|node| graph.segments_at(node))
        .unwrap_or_default())
    .into_iter()
    .map(|road| graph.segment(road).lanes().half_width())
    .fold(LANE_WIDTH, f32::max);
    let mut plan = Plan {
        at,
        size,
        centre,
        radius: size.smallest() + GROWTH * widest,
        arms: Vec::new(),
        problem: None,
    };
    // The ring grows until each piece of it has room between its
    // junctions. As it grows it may reach the ends of more roads, which
    // join it too.
    let mut settled = false;
    for _ in 0..MOST_GROWTHS {
        plan.arms = arms(graph, &plan, middle);
        let needed = room_needed(graph, &plan);
        settled = needed <= plan.radius + 0.01;
        if settled || needed > LARGEST {
            break;
        }
        plan.radius = needed;
    }
    plan.problem = if plan.arms.len() > MOST_ROADS {
        Some("Too many roads meet here for a roundabout")
    } else if !settled {
        Some("Roads meet at too sharp an angle here for a roundabout")
    } else {
        problem(graph, &plan)
    };
    plan
}

/// The radius of the middle of the ring that has room for the roads that
/// meet it.
fn room_needed(graph: &Graph, plan: &Plan) -> f32 {
    let widest = (plan.arms.iter())
        .map(|arm| graph.segment(arm.road).lanes().half_width())
        .fold(LANE_WIDTH, f32::max);
    let mut angles: Vec<f32> = (plan.meets())
        .map(|at| at - plan.centre)
        .map(|way| libm::atan2f(way.y, way.x))
        .collect();
    angles.sort_by(f32::total_cmp);
    let tightest = (0..angles.len())
        .map(|at| (angles[(at + 1) % angles.len()] - angles[at]).rem_euclid(TAU))
        .fold(TAU, f32::min);
    let mut needed = plan.size.smallest() + GROWTH * widest;
    if angles.len() > 1 {
        needed = needed.max((2.0 * (widest + CORNER) + ROOM_ON_RING) / tightest);
    }
    needed
}

fn other_end(segment: &Segment, end: NodeId) -> NodeId {
    if segment.from == end {
        segment.to
    } else {
        segment.from
    }
}

/// A street drawn in pieces can have a join right where the ring goes.
/// Follow it only while the road stays straight and unchanged.
fn approach(graph: &Graph, mut end: NodeId, mut road: SegmentId, centre: Vec2, radius: f32) -> Arm {
    let mut inner = Vec::new();
    let direction = graph.segment(road).direction_from(end);
    loop {
        let segment = graph.segment(road);
        let join = other_end(segment, end);
        if graph.node(join).pos.distance(centre) >= radius + STREET_ROOM
            || !segment.curve.is_straight()
            || graph.is_ramp(road)
        {
            break;
        }
        let [a, b] = graph.segments_at(join)[..] else {
            break;
        };
        let next = if a == road { b } else { a };
        let onward = graph.segment(next);
        let lanes = segment.lanes();
        if graph.is_ramp(next)
            || !onward.curve.is_straight()
            || onward.speed_limit != segment.speed_limit
            || onward.lanes() != lanes
            || ((segment.from == end) != (onward.from == join)
                && (lanes.forward != lanes.backward || lanes.bus[0] != lanes.bus[1]))
            || onward.direction_from(join).distance(direction) > 0.0001
        {
            break;
        }
        inner.push((road, join));
        road = next;
        end = join;
    }
    let segment = graph.segment(road);
    let along = meets_ring(segment, end, centre, radius);
    let at = if inner.is_empty() {
        segment.centre.point_at(along)
    } else {
        centre + direction * radius
    };
    Arm {
        inner,
        road,
        end,
        along,
        at,
    }
}

/// The roads that meet the ring of `plan`: those at `middle`, and those
/// that end near the ring and head for its middle near enough to join it.
/// A road that ends inside the ring is cut back to it; one that ends short
/// of it is carried on straight to it.
fn arms(graph: &Graph, plan: &Plan, middle: Option<NodeId>) -> Vec<Arm> {
    let (centre, radius) = (plan.centre, plan.radius);
    let mut arms = Vec::new();
    if let Some(node) = middle {
        for road in graph.segments_at(node) {
            arms.push(approach(graph, node, road, centre, radius));
        }
    }
    let mut joins: Vec<Arm> = (graph.live_nodes())
        .filter_map(|end| {
            let (pos, level) = (graph.node(end).pos, graph.node(end).level);
            // No road is near as wide as LARGEST: a cheap first look.
            if level != 0 || pos.distance(centre) > radius + LARGEST {
                return None;
            }
            let [road] = graph.segments_at(end)[..] else {
                return None;
            };
            let segment = graph.segment(road);
            let at_middle = arms.iter().any(|arm| arm.road == road);
            if at_middle || pos.distance(centre) > clear_reach(plan, segment) {
                return None;
            }
            // Which way the road heads at the ring, going in.
            let (along, at, heading) = if pos.distance(centre) < radius {
                let along = meets_ring(segment, end, centre, radius);
                let towards_end = if segment.from == end { -1.0 } else { 1.0 };
                let heading = segment.centre.direction_at(along) * towards_end;
                (along, segment.centre.point_at(along), heading)
            } else {
                // Where the road, carried on straight, reaches the ring.
                let heading = -segment.direction_from(end);
                let out = pos - centre;
                let ahead = heading.dot(out);
                let square = ahead * ahead - (out.length_squared() - radius * radius);
                if square < 0.0 || ahead > 0.0 {
                    return None;
                }
                let along = if segment.from == end {
                    0.0
                } else {
                    segment.centre.length()
                };
                (along, pos + heading * (-ahead - square.sqrt()), heading)
            };
            let inwards = (centre - at).normalize_or_zero();
            (heading.dot(inwards) >= libm::cosf(ASLANT)).then_some(Arm {
                inner: Vec::new(),
                road,
                end,
                along,
                at,
            })
        })
        .collect();
    // A road with both of its ends near the ring is in its way.
    let roads: Vec<SegmentId> = joins.iter().map(|join| join.road).collect();
    joins.retain(|join| roads.iter().filter(|&&road| road == join.road).count() == 1);
    arms.extend(joins);
    arms
}

/// How near the middle of the ring of `plan` a road may come before it is
/// in the way of the ring, unless it meets it, m.
fn clear_reach(plan: &Plan, road: &Segment) -> f32 {
    plan.radius + plan.size.lanes().half_width() + road.lanes().half_width() + CLEARANCE
}

/// How far along `segment` from its start it meets a ring of `radius`
/// round `centre`, going out from its end `end` inside the ring.
fn meets_ring(segment: &Segment, end: NodeId, centre: Vec2, radius: f32) -> f32 {
    let length = segment.centre.length();
    let from_end = |along: f32| {
        if segment.from == end {
            along
        } else {
            length - along
        }
    };
    // Out from the end, the road gets further from the centre.
    let (mut low, mut high) = (0.0, length);
    for _ in 0..40 {
        let mid = (low + high) / 2.0;
        if segment.centre.point_at(from_end(mid)).distance(centre) < radius {
            low = mid;
        } else {
            high = mid;
        }
    }
    from_end((low + high) / 2.0)
}

fn problem(graph: &Graph, plan: &Plan) -> Option<&'static str> {
    // Each road keeps room enough outside the ring.
    for arm in &plan.arms {
        let segment = graph.segment(arm.road);
        if segment.area() == crate::catalogue::Area::Motorway {
            return Some("Use a slip road between the motorway and the roundabout");
        }
        let far = other_end(segment, arm.end);
        if graph.node(far).pos.distance(plan.centre) < plan.radius + STREET_ROOM {
            return Some("A road here is too short for a roundabout");
        }
    }
    for other in graph.live_segments() {
        if plan
            .arms
            .iter()
            .any(|arm| arm.road == other || arm.inner.iter().any(|&(piece, _)| piece == other))
        {
            continue;
        }
        let segment = graph.segment(other);
        let reach = clear_reach(plan, segment);
        if segment.centre.nearest_within(plan.centre, reach).is_some() {
            return Some("Another road is in the way of the roundabout");
        }
    }
    let steps = (TAU * plan.radius / GROUND_STEP).ceil() as u32;
    let dry = (0..steps).all(|step| {
        let angle = TAU * step as f32 / steps as f32;
        let point = plan.centre + plan.radius * unit_vector(angle);
        graph.terrain().ground_at(point) == Ground::Land
    });
    (!dry).then_some("A roundabout needs dry, flat land")
}

/// Cuts a road in two at `along`, with a node there.
pub(crate) fn cut(graph: &mut Graph, road: SegmentId, along: f32) -> (Edit, NodeId) {
    let segment = graph.segment(road).clone();
    let point = segment.centre.point_at(along);
    let t = segment.centre.param_at(along);
    let node = graph.add_node(point.x, point.y);
    graph.remove_segment(road);
    let mut edit = Edit {
        removed_segments: vec![road],
        added_nodes: vec![node],
        ..Edit::default()
    };
    let (first, second) = segment.curve.split(t);
    for (from, to, curve) in [(segment.from, node, first), (node, segment.to, second)] {
        let curve = curve.pinned(graph.node(from).pos, graph.node(to).pos);
        edit.added_segments.push(graph.add_segment_with(
            from,
            to,
            curve,
            segment.speed_limit,
            segment.lanes(),
        ));
    }
    (edit, node)
}

/// Builds a planned roundabout. Returns the change and the roads coming
/// into the ring, each with the node where it meets the ring, to put yield
/// signs on. Panics if the plan has a problem.
pub fn build(graph: &mut Graph, plan: &Plan) -> (Edit, Vec<(NodeId, SegmentId)>) {
    assert_eq!(plan.problem, None, "a plan with a problem cannot be built");
    let (mut made, middle) = match plan.at {
        Anchor::Road { segment, along } => {
            let (made, node) = cut(graph, segment, along);
            (made, Some(node))
        }
        Anchor::Node(node) => (Edit::default(), Some(node)),
        Anchor::Free(_) => (Edit::default(), None),
    };
    // What the ring does, after the cut that it may undo again.
    let mut edit = Edit::default();
    let (centre, radius) = (plan.centre, plan.radius);

    debug_assert!(plan.arms.iter().all(|arm| {
        let road = graph.segment(arm.road);
        graph.segment_is_live(arm.road) && (road.from == arm.end || road.to == arm.end)
    }));
    let speed_limit = (plan.arms.iter())
        .map(|arm| graph.segment(arm.road).speed_limit)
        .fold(RING_SPEED, f32::min);

    // Each road is cut back to the ring, or carried on to it.
    let mut ring: Vec<(f32, NodeId)> = Vec::new();
    let mut entries = Vec::new();
    for arm in &plan.arms {
        for &(piece, join) in &arm.inner {
            edit.removed_nodes.push(join);
            graph.remove_segment(piece);
            edit.removed_segments.push(piece);
        }
        let segment = graph.segment(arm.road).clone();
        let t = segment.centre.param_at(arm.along);
        let node = graph.add_node(arm.at.x, arm.at.y);
        edit.added_nodes.push(node);
        graph.remove_segment(arm.road);
        edit.removed_segments.push(arm.road);
        let (from, to, curve) = if segment.from == arm.end {
            (node, segment.to, segment.curve.part(t, 1.0))
        } else {
            (segment.from, node, segment.curve.part(0.0, t))
        };
        let curve = curve.pinned(graph.node(from).pos, graph.node(to).pos);
        let road = graph.add_segment_with(from, to, curve, segment.speed_limit, segment.lanes());
        edit.added_segments.push(road);
        let way = arm.at - centre;
        ring.push((libm::atan2f(way.y, way.x), node));
        entries.push((node, road));
    }
    for &node in &edit.removed_nodes {
        graph.remove_node(node);
    }
    let dead_ends = plan
        .arms
        .iter()
        .filter(|arm| arm.inner.is_empty())
        .map(|arm| arm.end)
        .filter(|&end| Some(end) != middle);
    for end in middle.into_iter().chain(dead_ends) {
        graph.remove_node(end);
        edit.removed_nodes.push(end);
    }

    // Nodes between roads that meet the ring far apart, or round an empty
    // ring.
    let mut angles: Vec<f32> = ring.iter().map(|&(angle, _)| angle).collect();
    if angles.is_empty() {
        angles.push(0.0);
        let at = centre + radius * Vec2::X;
        let node = graph.add_node(at.x, at.y);
        edit.added_nodes.push(node);
        ring.push((0.0, node));
    }
    angles.sort_by(f32::total_cmp);
    for at in 0..angles.len() {
        let from = angles[at];
        let gap = (angles[(at + 1) % angles.len()] - from).rem_euclid(TAU);
        let gap = if gap == 0.0 { TAU } else { gap };
        let pieces = (gap / LONGEST_PIECE).ceil() as u32;
        for piece in 1..pieces {
            let angle = from + gap * piece as f32 / pieces as f32;
            let point = centre + radius * unit_vector(angle);
            let node = graph.add_node(point.x, point.y);
            edit.added_nodes.push(node);
            ring.push((angle.rem_euclid(TAU), node));
        }
    }

    // Anticlockwise on the map, with y pointing down: the angle falls.
    let angle_of = |node: NodeId| {
        let at = graph.node(node).pos - centre;
        libm::atan2f(at.y, at.x)
    };
    let mut ring: Vec<NodeId> = ring.into_iter().map(|(_, node)| node).collect();
    ring.sort_by(|&a, &b| angle_of(b).total_cmp(&angle_of(a)));
    for at in 0..ring.len() {
        let (from, to) = (ring[at], ring[(at + 1) % ring.len()]);
        let (start, end) = (graph.node(from).pos, graph.node(to).pos);
        let curve = arc(centre, start, end);
        edit.added_segments.push(graph.add_segment_with(
            from,
            to,
            curve,
            speed_limit,
            plan.size.lanes(),
        ));
    }
    made.then(edit);
    (made, entries)
}

/// The arc round `centre` from `start` to `end`, going anticlockwise on the
/// map: the way in which the angle falls.
fn arc(centre: Vec2, start: Vec2, end: Vec2) -> Bezier {
    let (from, to) = (start - centre, end - centre);
    let (a, b) = (libm::atan2f(from.y, from.x), libm::atan2f(to.y, to.x));
    let mut sweep = (a - b).rem_euclid(TAU);
    if sweep < 1e-4 {
        sweep = TAU;
    }
    let radius = (from.length() + to.length()) / 2.0;
    // The handle of a cubic that best fits a circular arc.
    let handle = 4.0 / 3.0 * libm::tanf(sweep / 4.0) * radius;
    // Heading round with the angle falling.
    let tangent = |angle: f32| Vec2::new(libm::sinf(angle), -libm::cosf(angle));
    debug_assert!(sweep <= PI + 0.01, "pieces of a ring are short");
    Bezier([
        start,
        start + tangent(a) * handle,
        end - tangent(b) * handle,
        end,
    ])
}

/// The most pieces a ring is looked for in: more than any ring has.
const MOST_PIECES: usize = 64;
/// How far from one full turn the bends of a ring may add up to, rad.
const FULL_TURN_OFF: f32 = 0.5;

/// Whether a road is a piece of the ring of a roundabout: a one-way road
/// that carries straight on into one-way road after road, each bending the
/// same way, round one full turn and back to it, in three pieces or more.
/// A loop of straight streets is not one, however it goes round. Worked out
/// when asked, so that it is right after any edit.
pub fn is_ring(graph: &Graph, segment: SegmentId) -> bool {
    follow_ring(graph, segment, |_| {})
}

fn follow_ring(graph: &Graph, segment: SegmentId, mut visit: impl FnMut(NodeId)) -> bool {
    let mut road = segment;
    let mut turned = 0.0;
    // Which way the pieces bend: 1 or -1.
    let mut way = 0.0;
    for pieces in 1..=MOST_PIECES {
        let piece = graph.segment(road);
        let (start, end) = (piece.centre.start_direction(), piece.centre.end_direction());
        let bend = start.angle_to(end);
        if !piece.backward.is_empty() || bend.abs() < 1e-3 || bend.signum() == -way {
            return false;
        }
        visit(piece.from);
        way = bend.signum();
        let Some(next) = graph.carries_on(piece.to, road) else {
            return false;
        };
        let next_piece = graph.segment(next);
        if next_piece.from != piece.to {
            return false;
        }
        turned += bend + end.angle_to(next_piece.centre.start_direction());
        if next == segment {
            return pieces >= 3 && (turned.abs() - TAU).abs() < FULL_TURN_OFF;
        }
        road = next;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lanes::{Turning, turning};
    use crate::testing::crossroads;

    #[test]
    fn matching_turns_share_both_lane_cuts_on_each_approach() {
        for size in Size::ALL {
            for lanes in 1..=3 {
                let mut graph = Graph::new();
                let centre = graph.add_node(0., 0.);
                // Alternate which way the approaches were drawn.
                for (i, arm) in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
                    .into_iter()
                    .enumerate()
                {
                    let end = graph.add_node(arm.x * 240., arm.y * 240.);
                    let (a, b) = if i % 2 == 0 {
                        (end, centre)
                    } else {
                        (centre, end)
                    };
                    crate::testing::straight(&mut graph, a, b, Lanes::two_way(lanes));
                }
                let ring = plan(&graph, Vec2::ZERO, 5., size);
                assert_eq!(ring.problem, None);
                build(&mut graph, &ring);
                let set = slip_roads(&graph, Vec2::ZERO, 14., true).unwrap().unwrap();
                let graph = &set.graph;
                let wide = graph
                    .live_segments()
                    .filter(|&id| graph.segment(id).lanes() == Lanes::two_way(lanes + 1));
                assert_eq!(wide.count(), 4, "{size:?} with {lanes} lanes");
            }
        }
    }

    #[test]
    fn a_roundabout_replaces_a_crossroads_with_a_one_way_ring() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let middle = graph.edge(c.into[0]).to;
        let plan = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
        assert_eq!(plan.at, Anchor::Node(middle));
        assert_eq!(plan.problem, None);
        let (edit, entries) = build(&mut graph, &plan);
        assert!(!graph.node_is_live(middle));
        assert_eq!(entries.len(), 4);
        // Four pieces of ring and four roads cut back to it.
        assert_eq!(edit.added_segments.len(), 8);
        for &(node, road) in &entries {
            assert_eq!(graph.segments_at(node).len(), 3);
            let distance = graph.node(node).pos.length();
            assert!((distance - plan.radius).abs() < 0.1, "{distance}");
            // From the road in, the only way on round the ring is to the
            // right.
            let segment = graph.segment(road);
            let way_in = segment.edges().find(|&e| graph.edge(e).to == node).unwrap();
            for turn in graph.turns(way_in) {
                let turns = turning(&graph, way_in, turn.exit);
                assert!(matches!(turns, Turning::Right | Turning::Back), "{turns:?}");
            }
        }
        // Traffic goes round anticlockwise: east to north.
        let east = graph.node(entries[0].0).pos;
        let ring_out = graph
            .out_edges(entries[0].0)
            .iter()
            .find(|&&e| graph.segment(graph.edge(e).segment).backward.is_empty())
            .copied()
            .unwrap();
        let next = graph.node(graph.edge(ring_out).to).pos;
        assert!(east.x > 0.0 && next.y < -1.0, "{east} then {next}");
        graph.revert(&edit);
        assert!(graph.node_is_live(middle));
    }

    #[test]
    fn a_small_roundabout_is_tighter_and_a_large_one_has_two_lanes() {
        let c = crossroads([10.0; 4]);
        let radius = |size| plan(&c.graph, Vec2::ZERO, 5.0, size).radius;
        let (small, medium, large) = (
            radius(Size::Small),
            radius(Size::Medium),
            radius(Size::Large),
        );
        assert!(small < medium && medium < large, "{small} {medium} {large}");
        for size in Size::ALL {
            let mut graph = c.graph.clone();
            let plan = plan(&graph, Vec2::ZERO, 5.0, size);
            assert_eq!(plan.problem, None, "{size:?}");
            let (edit, entries) = build(&mut graph, &plan);
            assert_eq!(entries.len(), 4);
            let ring = (edit.added_segments.iter()).filter(|&&road| is_ring(&graph, road));
            for &road in ring {
                assert_eq!(graph.segment(road).lanes(), size.lanes(), "{size:?}");
            }
        }
    }

    #[test]
    fn a_roundabout_can_go_on_a_road_or_in_open_ground() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let on_road = plan(&graph, Vec2::new(100.0, 0.0), 5.0, Size::Medium);
        assert!(matches!(on_road.at, Anchor::Road { .. }));
        assert_eq!(on_road.problem, None);
        let (_, entries) = build(&mut graph, &on_road);
        assert_eq!(entries.len(), 2);

        let open = plan(&graph, Vec2::new(150.0, 150.0), 5.0, Size::Medium);
        assert_eq!(open.problem, None);
        let (edit, entries) = build(&mut graph, &open);
        assert!(entries.is_empty());
        assert_eq!(edit.added_segments.len(), 3);
    }

    #[test]
    fn each_piece_of_a_ring_is_known_as_one_and_the_roads_into_it_are_not() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let middle = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
        let (edit, entries) = build(&mut graph, &middle);
        let ring: Vec<SegmentId> = (edit.added_segments.iter().copied())
            .filter(|&segment| graph.segment(segment).backward.is_empty())
            .collect();
        assert_eq!(ring.len(), 4);
        assert!(ring.iter().all(|&segment| is_ring(&graph, segment)));
        assert!(entries.iter().all(|&(_, road)| !is_ring(&graph, road)));
        // A ring round open ground, of three pieces, is one too.
        let open = plan(&graph, Vec2::new(150.0, 150.0), 5.0, Size::Medium);
        let (edit, _) = build(&mut graph, &open);
        assert_eq!(edit.added_segments.len(), 3);
        assert!(edit.added_segments.iter().all(|&s| is_ring(&graph, s)));
    }

    #[test]
    fn a_loop_of_one_way_streets_is_not_a_ring() {
        // A block drawn as sixteen straight one-way streets round a
        // circle, each on into the next: it goes round as a ring does, but
        // its streets do not bend.
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = (0..16)
            .map(|at| {
                let point = 60.0 * Vec2::from_angle(-(at as f32) * TAU / 16.0);
                graph.add_node(point.x, point.y)
            })
            .collect();
        let streets: Vec<SegmentId> = (0..16)
            .map(|at| {
                let (from, to) = (nodes[at], nodes[(at + 1) % 16]);
                let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
                graph.add_segment_with(from, to, line, 14.0, Lanes::one_way(1))
            })
            .collect();
        assert_eq!(graph.carries_on(nodes[1], streets[0]), Some(streets[1]));
        assert!(streets.iter().all(|&street| !is_ring(&graph, street)));

        // Nor is a circle of two-way streets, drawn as a ring is.
        let mut graph = Graph::new();
        let centre = Vec2::new(300.0, 300.0);
        let nodes: Vec<NodeId> = (0..4)
            .map(|at| {
                let point = centre + 30.0 * Vec2::from_angle(-(at as f32) * TAU / 4.0);
                graph.add_node(point.x, point.y)
            })
            .collect();
        let streets: Vec<SegmentId> = (0..4)
            .map(|at| {
                let (from, to) = (nodes[at], nodes[(at + 1) % 4]);
                let curve = arc(centre, graph.node(from).pos, graph.node(to).pos);
                graph.add_segment_with(from, to, curve, 14.0, Lanes::two_way(1))
            })
            .collect();
        assert!(streets.iter().all(|&street| !is_ring(&graph, street)));
    }

    /// Two roads that end near a point in open ground, one from the west
    /// short of where the ring goes, one from the south inside it.
    fn two_dead_ends() -> (Graph, [NodeId; 2]) {
        let mut graph = Graph::new();
        let west = graph.add_node(-200.0, 0.0);
        let west_end = graph.add_node(-27.0, 0.0);
        graph.add_road(west, west_end, 14.0);
        let south = graph.add_node(0.0, 200.0);
        let south_end = graph.add_node(0.0, 20.0);
        graph.add_road(south, south_end, 14.0);
        (graph, [west_end, south_end])
    }

    #[test]
    fn roads_that_end_near_the_ring_join_it() {
        let (mut graph, ends) = two_dead_ends();
        let plan = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
        assert!(plan.at.is_free());
        assert_eq!(plan.problem, None);
        assert_eq!(plan.arms.len(), 2);
        for meet in plan.meets() {
            assert!((meet.length() - plan.radius).abs() < 0.1, "{meet}");
        }
        let (edit, entries) = build(&mut graph, &plan);
        assert_eq!(entries.len(), 2);
        assert!(ends.iter().all(|&end| !graph.node_is_live(end)));
        for &(node, road) in &entries {
            // Each road runs on straight to the ring and meets it there.
            assert_eq!(graph.segments_at(node).len(), 3);
            let at = graph.node(node).pos;
            assert!((at.length() - plan.radius).abs() < 0.1, "{at}");
            assert!(at.x.abs() < 0.01 || at.y.abs() < 0.01, "{at}");
            assert!(!is_ring(&graph, road));
        }
        let ring: Vec<SegmentId> = (edit.added_segments.iter().copied())
            .filter(|&segment| graph.segment(segment).backward.is_empty())
            .collect();
        assert!(ring.len() >= 3);
        assert!(ring.iter().all(|&segment| is_ring(&graph, segment)));
        graph.revert(&edit);
        assert!(ends.iter().all(|&end| graph.node_is_live(end)));
    }

    #[test]
    fn a_road_shorter_than_the_ring_is_wide_joins_it() {
        let mut graph = Graph::new();
        let from = graph.add_node(-60.0, 0.0);
        let end = graph.add_node(-27.0, 0.0);
        graph.add_road(from, end, 14.0);
        let plan = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
        assert_eq!(plan.arms.len(), 1);
        assert_eq!(plan.problem, None);
    }

    #[test]
    fn a_road_that_ends_near_the_ring_aslant_is_in_its_way() {
        // It runs past the ring, not into it.
        let mut graph = Graph::new();
        let from = graph.add_node(-200.0, 28.0);
        let end = graph.add_node(-10.0, 28.0);
        graph.add_road(from, end, 14.0);
        let plan = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
        assert!(plan.arms.is_empty());
        assert_eq!(
            plan.problem,
            Some("Another road is in the way of the roundabout")
        );
    }

    #[test]
    fn straight_approaches_can_have_a_join_near_the_ring() {
        for distance in [18.0, 30.0] {
            let mut graph = crossroads([10.0; 4]).graph;
            let (_, join) = cut(&mut graph, SegmentId(0), 200.0 - distance);
            let ring = plan(&graph, Vec2::ZERO, 5.0, Size::Medium);
            assert_eq!(ring.problem, None);
            assert!(
                ring.meets()
                    .all(|p| (p.length() - ring.radius).abs() < 0.01)
            );
            let (edit, entries) = build(&mut graph, &ring);
            assert_eq!(entries.len(), 4);
            assert!(!graph.node_is_live(join));
            assert_eq!(edit.removed_segments.len(), 5);
            graph.revert(&edit);
            assert!(graph.node_is_live(join));
            graph.apply(&edit);
            assert!(!graph.node_is_live(join));
            assert!(
                edit.added_segments
                    .iter()
                    .all(|&id| graph.segment_is_live(id))
            );
        }
    }

    #[test]
    fn a_side_street_near_the_ring_still_needs_room() {
        let mut graph = crossroads([10.0; 4]).graph;
        let (_, join) = cut(&mut graph, SegmentId(0), 170.0);
        let side = graph.add_node(30.0, 80.0);
        graph.add_road(join, side, 10.0);
        assert!(
            plan(&graph, Vec2::ZERO, 5.0, Size::Medium)
                .problem
                .is_some()
        );
    }

    #[test]
    fn a_roundabout_needs_room() {
        let c = crossroads([10.0; 4]);
        // Too close to the junction, with its ring over the crossroads.
        let near = plan(&c.graph, Vec2::new(25.0, 25.0), 5.0, Size::Medium);
        assert!(near.problem.is_some());
        // On a road too near the junction.
        let short = plan(&c.graph, Vec2::new(30.0, 0.0), 5.0, Size::Medium);
        assert!(short.problem.is_some());
    }
}
