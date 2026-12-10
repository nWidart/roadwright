//! The roundabout tool: a one-way ring round a junction, or round a point on
//! a road or in open ground.
//!
//! Each road that met at the junction is cut back to the ring and joins it
//! at a node of its own. Traffic on the ring goes round anticlockwise, as it
//! does where traffic keeps right, and the roads coming in yield to it.
//! Where roads meet the ring far apart, the ring has nodes in between, so
//! that no piece of it bends through more than a third of a circle.

use std::f32::consts::{PI, TAU};

use glam::Vec2;

use crate::curve::Bezier;
use crate::editor::{Anchor, STREET_ROOM, roomy_anchor};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, NodeId, SegmentId};
use crate::terrain::Ground;

/// The smallest ring, as the radius of its middle, m.
const SMALLEST: f32 = 18.0;
/// The ring grows by this many metres for each metre of half width of the
/// widest road that meets it.
const GROWTH: f32 = 2.0;
/// The largest ring, m.
const LARGEST: f32 = 50.0;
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
/// Speed limit on the ring, m/s, unless every road that joins it is slower.
const RING_SPEED: f32 = 30.0 / 3.6;
/// How far apart the points at which the ground under the ring is checked
/// are, m.
const GROUND_STEP: f32 = 4.0;

/// A roundabout worked out but not built.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// What it goes round.
    pub at: Anchor,
    pub centre: Vec2,
    /// Of the middle of the ring, m.
    pub radius: f32,
    /// Why it cannot be built, if it cannot.
    pub problem: Option<&'static str>,
}

/// A road that meets the ring: the road, where it is cut, and the direction
/// from the centre of the ring to there.
struct Arm {
    road: SegmentId,
    /// Along the middle of the road from its start, m.
    along: f32,
    angle: f32,
}

/// Works out the roundabout that a click at `point` asks for: round the
/// junction or the road within `reach`, or else round the point itself.
pub fn plan(graph: &Graph, point: Vec2, reach: f32) -> Plan {
    let at = roomy_anchor(graph, point, reach);
    match at {
        Anchor::Road { segment, along } => {
            // As if the road were cut in two there first.
            let mut trial = graph.clone();
            let (_, node) = cut(&mut trial, segment, along);
            Plan {
                at,
                ..plan_at(&trial, Anchor::Node(node))
            }
        }
        _ => plan_at(graph, at),
    }
}

fn plan_at(graph: &Graph, at: Anchor) -> Plan {
    let centre = at.point(graph);
    let roads = match at {
        Anchor::Node(node) => graph.segments_at(node),
        _ => Vec::new(),
    };
    let widest = roads
        .iter()
        .map(|&road| graph.segment(road).lanes().half_width())
        .fold(LANE_WIDTH, f32::max);
    let mut plan = Plan {
        at,
        centre,
        radius: SMALLEST + GROWTH * widest,
        problem: None,
    };
    if roads.len() > 6 {
        plan.problem = Some("Too many roads meet here for a roundabout");
        return plan;
    }
    // The ring grows until each piece of it has room between its junctions.
    let mut angles: Vec<f32> = roads
        .iter()
        .map(|&road| {
            let heading = graph.segment(road).direction_from(match at {
                Anchor::Node(node) => node,
                _ => unreachable!("only a node has roads"),
            });
            heading.y.atan2(heading.x)
        })
        .collect();
    angles.sort_by(f32::total_cmp);
    let tightest = (0..angles.len())
        .map(|at| (angles[(at + 1) % angles.len()] - angles[at]).rem_euclid(TAU))
        .fold(TAU, f32::min);
    if angles.len() > 1 {
        let needed = 2.0 * (widest + CORNER) + ROOM_ON_RING;
        plan.radius = plan.radius.max(needed / tightest);
    }
    if plan.radius > LARGEST {
        plan.problem = Some("Roads meet at too sharp an angle here for a roundabout");
        return plan;
    }
    plan.problem = problem(graph, &plan, &roads);
    plan
}

fn problem(graph: &Graph, plan: &Plan, roads: &[SegmentId]) -> Option<&'static str> {
    for &road in roads {
        let segment = graph.segment(road);
        let far = if segment.from == node_of(plan) {
            segment.to
        } else {
            segment.from
        };
        let far = graph.node(far).pos.distance(plan.centre);
        if segment.centre.length() < plan.radius + STREET_ROOM || far < plan.radius + STREET_ROOM {
            return Some("A road here is too short for a roundabout");
        }
    }
    let ring_half_width = Lanes::one_way(1).half_width();
    for other in graph.live_segments() {
        if roads.contains(&other) {
            continue;
        }
        let segment = graph.segment(other);
        let reach = plan.radius + ring_half_width + segment.lanes().half_width() + CLEARANCE;
        if segment.centre.nearest_within(plan.centre, reach).is_some() {
            return Some("Another road is in the way of the roundabout");
        }
    }
    let steps = (TAU * plan.radius / GROUND_STEP).ceil() as u32;
    let dry = (0..steps).all(|step| {
        let angle = TAU * step as f32 / steps as f32;
        let point = plan.centre + plan.radius * Vec2::from_angle(angle);
        graph.terrain().ground_at(point) == Ground::Land
    });
    (!dry).then_some("A roundabout needs dry, flat land")
}

fn node_of(plan: &Plan) -> NodeId {
    match plan.at {
        Anchor::Node(node) => node,
        _ => NodeId(u32::MAX),
    }
}

/// Cuts a road in two at `along`, with a node there.
fn cut(graph: &mut Graph, road: SegmentId, along: f32) -> (Edit, NodeId) {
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

    // Where each road meets the ring.
    let arms: Vec<Arm> = middle
        .map(|node| graph.segments_at(node))
        .unwrap_or_default()
        .into_iter()
        .map(|road| {
            let segment = graph.segment(road);
            let length = segment.centre.length();
            let from_node = |along: f32| {
                if segment.from == middle.unwrap() {
                    along
                } else {
                    length - along
                }
            };
            // Out from the node, the road gets further from the centre.
            let (mut low, mut high) = (0.0, length);
            for _ in 0..40 {
                let mid = (low + high) / 2.0;
                if segment.centre.point_at(from_node(mid)).distance(centre) < radius {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let along = from_node((low + high) / 2.0);
            let at = segment.centre.point_at(along) - centre;
            Arm {
                road,
                along,
                angle: at.y.atan2(at.x),
            }
        })
        .collect();
    let speed_limit = arms
        .iter()
        .map(|arm| graph.segment(arm.road).speed_limit)
        .fold(RING_SPEED, f32::min);

    // Each road is cut back to the ring.
    let mut ring: Vec<(f32, NodeId)> = Vec::new();
    let mut entries = Vec::new();
    for arm in &arms {
        let segment = graph.segment(arm.road).clone();
        let point = segment.centre.point_at(arm.along);
        let t = segment.centre.param_at(arm.along);
        let node = graph.add_node(point.x, point.y);
        edit.added_nodes.push(node);
        graph.remove_segment(arm.road);
        edit.removed_segments.push(arm.road);
        let (from, to, curve) = if segment.from == middle.unwrap() {
            (node, segment.to, segment.curve.part(t, 1.0))
        } else {
            (segment.from, node, segment.curve.part(0.0, t))
        };
        let curve = curve.pinned(graph.node(from).pos, graph.node(to).pos);
        let road = graph.add_segment_with(from, to, curve, segment.speed_limit, segment.lanes());
        edit.added_segments.push(road);
        ring.push((arm.angle, node));
        entries.push((node, road));
    }
    if let Some(node) = middle {
        graph.remove_node(node);
        edit.removed_nodes.push(node);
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
            let point = centre + radius * Vec2::from_angle(angle);
            let node = graph.add_node(point.x, point.y);
            edit.added_nodes.push(node);
            ring.push((angle.rem_euclid(TAU), node));
        }
    }

    // Anticlockwise on the map, with y pointing down: the angle falls.
    let angle_of = |node: NodeId| {
        let at = graph.node(node).pos - centre;
        at.y.atan2(at.x)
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
            Lanes::one_way(1),
        ));
    }
    made.then(edit);
    (made, entries)
}

/// The arc round `centre` from `start` to `end`, going anticlockwise on the
/// map: the way in which the angle falls.
fn arc(centre: Vec2, start: Vec2, end: Vec2) -> Bezier {
    let (from, to) = (start - centre, end - centre);
    let (a, b) = (from.y.atan2(from.x), to.y.atan2(to.x));
    let mut sweep = (a - b).rem_euclid(TAU);
    if sweep < 1e-4 {
        sweep = TAU;
    }
    let radius = (from.length() + to.length()) / 2.0;
    // The handle of a cubic that best fits a circular arc.
    let handle = 4.0 / 3.0 * (sweep / 4.0).tan() * radius;
    // Heading round with the angle falling.
    let tangent = |angle: f32| Vec2::new(angle.sin(), -angle.cos());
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
    fn a_roundabout_replaces_a_crossroads_with_a_one_way_ring() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let middle = graph.edge(c.into[0]).to;
        let plan = plan(&graph, Vec2::ZERO, 5.0);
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
    fn a_roundabout_can_go_on_a_road_or_in_open_ground() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let on_road = plan(&graph, Vec2::new(100.0, 0.0), 5.0);
        assert!(matches!(on_road.at, Anchor::Road { .. }));
        assert_eq!(on_road.problem, None);
        let (_, entries) = build(&mut graph, &on_road);
        assert_eq!(entries.len(), 2);

        let open = plan(&graph, Vec2::new(150.0, 150.0), 5.0);
        assert_eq!(open.problem, None);
        let (edit, entries) = build(&mut graph, &open);
        assert!(entries.is_empty());
        assert_eq!(edit.added_segments.len(), 3);
    }

    #[test]
    fn each_piece_of_a_ring_is_known_as_one_and_the_roads_into_it_are_not() {
        let c = crossroads([10.0; 4]);
        let mut graph = c.graph.clone();
        let middle = plan(&graph, Vec2::ZERO, 5.0);
        let (edit, entries) = build(&mut graph, &middle);
        let ring: Vec<SegmentId> = (edit.added_segments.iter().copied())
            .filter(|&segment| graph.segment(segment).backward.is_empty())
            .collect();
        assert_eq!(ring.len(), 4);
        assert!(ring.iter().all(|&segment| is_ring(&graph, segment)));
        assert!(entries.iter().all(|&(_, road)| !is_ring(&graph, road)));
        // A ring round open ground, of three pieces, is one too.
        let open = plan(&graph, Vec2::new(150.0, 150.0), 5.0);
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

    #[test]
    fn a_roundabout_needs_room() {
        let c = crossroads([10.0; 4]);
        // Too close to the junction, with its ring over the crossroads.
        let near = plan(&c.graph, Vec2::new(25.0, 25.0), 5.0);
        assert!(near.problem.is_some());
        // On a road too near the junction.
        let short = plan(&c.graph, Vec2::new(30.0, 0.0), 5.0);
        assert!(short.problem.is_some());
    }
}
