//! Ready-made junctions with turn lanes. Put down on a junction, the tool
//! gives each road into it that has a left turn a lane of its own for that
//! turn, over the last stretch before the junction. Put down on a road, it
//! first cuts the road and builds roads across it, two for a crossroads or
//! one for a T-junction, and then gives the new junction its turn lanes.
//!
//! A turn lane is one more lane on the road in, by its kerb. Where it
//! starts, the lane in splits into the two, so that nobody has to move
//! over: those going ahead or right keep to the lane by the kerb, and those
//! turning left take the lane next to the middle, which leads only left.

use glam::Vec2;

use crate::curve::Bezier;
use crate::editor::{self, Anchor, roomy_anchor};
use crate::graph::{EdgeId, Edit, Graph, Lanes, MOST_LANES, NodeId, SegmentId};
use crate::lanes::{self, Arrows, Turning};
use crate::roundabout;
use crate::upgrade::{self, Stretch};

/// How much room a turn lane has for cars waiting to turn, m, where the
/// road is long enough: about four cars.
const TURN_LANE: f32 = 30.0;
/// The least room worth building a turn lane for, m: two cars.
const SHORTEST: f32 = 12.0;
/// Road that the split where a turn lane starts and the wider mouth of the
/// junction take from it, m.
const TAKEN: f32 = 11.0;
/// Road left between a turn lane and the junction at the other end of its
/// road, m.
const ROOM_BEFORE: f32 = 8.0;
/// How long each road built across a road is, m.
const ARM: f32 = 60.0;

/// The shape of a junction with turn lanes put down on a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Two roads across the road, one on each side.
    Crossroads,
    /// One road across the road, on the side the pointer is.
    T,
}

impl Shape {
    pub const ALL: [Shape; 2] = [Shape::Crossroads, Shape::T];
}

/// A junction with turn lanes worked out but not built.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    /// Where it goes.
    pub at: Anchor,
    /// The middle of the junction.
    pub centre: Vec2,
    /// The roads to build across the road it goes on, if it goes on one,
    /// each from where it meets that road or towards it.
    pub arms: Vec<Bezier>,
    /// The lanes and speed limit of the roads across.
    pub lanes: Lanes,
    pub speed_limit: f32,
    /// Why it cannot be built, if it cannot.
    pub problem: Option<String>,
}

/// What building a plan made.
#[derive(Clone, Debug, PartialEq)]
pub struct Built {
    pub junction: NodeId,
    /// The roads built across the road, if any, and the stretches of road
    /// widened for turn lanes: what is new to see.
    pub roads: Vec<SegmentId>,
    /// The lane next to the middle of each road into the junction that got
    /// a turn lane: the turn lane.
    pub turn_lanes: Vec<EdgeId>,
}

/// Works out the junction with turn lanes that a click at `point` asks
/// for: on the junction or road within `reach`. Nothing goes on open
/// ground. On a road it goes to the nearest half metre, so that the plan
/// stays the same as the pointer moves a little.
pub fn plan(graph: &Graph, point: Vec2, reach: f32, shape: Shape) -> Plan {
    let mut at = roomy_anchor(graph, point, reach);
    if let Anchor::Road { segment, along } = at {
        at = Anchor::Road {
            segment,
            along: (along * 2.0).round() / 2.0,
        };
    }
    let mut plan = Plan {
        at,
        centre: at.point(graph),
        arms: Vec::new(),
        lanes: Lanes::default(),
        speed_limit: 0.0,
        problem: None,
    };
    if editor::motorway::at(graph, at) {
        plan.problem = Some("Use a motorway interchange instead of turn lanes.".into());
        return plan;
    }
    match at {
        Anchor::Node(node) if graph.segments_at(node).len() < 3 => {
            plan.problem = Some("Click a junction or the middle of a road".to_string());
        }
        Anchor::Node(_) => {}
        Anchor::Road { segment, along } => {
            let road = graph.segment(segment);
            let had = road.lanes();
            // The roads across have the lanes of the road each way, or one
            // each way across a one-way road.
            plan.lanes = match had.backward {
                0 => Lanes::default(),
                backward => Lanes::two_way(had.forward.min(backward)),
            };
            plan.speed_limit = road.speed_limit;
            let across = road.centre.direction_at(along).perp();
            let on = plan.centre;
            plan.arms = match shape {
                Shape::Crossroads => vec![
                    Bezier::straight(on - across * ARM, on),
                    Bezier::straight(on, on + across * ARM),
                ],
                Shape::T => {
                    let side = (point - on).dot(across).signum();
                    vec![Bezier::straight(on, on + across * side * ARM)]
                }
            };
        }
        Anchor::Free(_) => {
            plan.problem = Some("Click a junction or a road".to_string());
        }
    }
    plan
}

/// Builds the junction of `plan`, as one change. Returns the change and
/// what it made, or why it cannot be built: the roads are then left as
/// they were.
pub fn build(graph: &mut Graph, plan: &Plan) -> Result<(Edit, Built), String> {
    if let Some(problem) = &plan.problem {
        return Err(problem.clone());
    }
    let (mut edit, junction, mut roads) = match plan.at {
        Anchor::Road { segment, along } => {
            // Cut where the roads across meet it, and those built from there.
            let (mut edit, node) = roundabout::cut(graph, segment, along);
            let pieces: Vec<(Bezier, Lanes)> =
                (plan.arms.iter()).map(|&arm| (arm, plan.lanes)).collect();
            match editor::try_build_layout(graph, &pieces, plan.speed_limit) {
                Ok(arms) => {
                    let roads = arms.added_segments.clone();
                    edit.then(arms);
                    (edit, node, roads)
                }
                Err(problem) => {
                    graph.revert(&edit);
                    return Err(problem.to_string());
                }
            }
        }
        Anchor::Node(node) => (Edit::default(), node, Vec::new()),
        Anchor::Free(_) => unreachable!("a plan on open ground has a problem"),
    };
    let (pockets, widened, turn_lanes) = add_turn_lanes(graph, junction);
    if turn_lanes.is_empty() {
        graph.revert(&edit);
        return Err("No road here has room for a turn lane, or each has one".to_string());
    }
    edit.then(pockets);
    roads.retain(|&road| graph.segment_is_live(road));
    roads.extend(widened);
    Ok((
        edit,
        Built {
            junction,
            roads,
            turn_lanes,
        },
    ))
}

/// Gives each road into `node` that has a left turn there, and room, a
/// turn lane. Returns the change, the stretches of road widened, and the
/// turn lanes.
fn add_turn_lanes(graph: &mut Graph, node: NodeId) -> (Edit, Vec<SegmentId>, Vec<EdgeId>) {
    let stretches: Vec<Stretch> = (graph.segments_at(node).into_iter())
        .filter_map(|road| pocket(graph, node, road))
        .collect();
    let (edit, widened) = upgrade::widen(graph, &stretches);
    let mut turn_lanes = Vec::new();
    for &piece in &widened {
        let road = graph.segment(piece);
        let arriving = road.to == node;
        let start = if arriving { road.from } else { road.to };
        let lanes_in = road.way(arriving).to_vec();
        let turn_lane = lanes_in[lanes_in.len() - 1];
        for &lane in &lanes_in {
            let arrows = if lane == turn_lane {
                Arrows::LEFT
            } else {
                Arrows(lanes::offered(graph, lane).0 & !Arrows::LEFT.0)
            };
            graph.set_arrows(lane, Some(arrows));
        }
        split(graph, start, &lanes_in);
        turn_lanes.push(turn_lane);
    }
    (edit, widened, turn_lanes)
}

/// Does the turn lane tool make a pocket on this particular approach?
pub fn fits(graph: &Graph, node: NodeId, road: SegmentId) -> bool {
    pocket(graph, node, road).is_some()
}

/// The stretch of `road`, which meets `node`, that gets a turn lane: the
/// last before the junction, if its lanes in have a left turn there and
/// another way, and if it has room. Only a two-way road with as many lanes
/// each way gets one, so that a road that has its turn lane gets no more.
fn pocket(graph: &Graph, node: NodeId, road: SegmentId) -> Option<Stretch> {
    let segment = graph.segment(road);
    let lanes = segment.lanes();
    // A one-way road has no lanes back, so it is left out too.
    if lanes.forward != lanes.backward || graph.is_ramp(road) {
        return None;
    }
    let arriving = segment.to == node;
    let lanes_in = segment.way(arriving);
    let left = lanes::offered(graph, lanes_in[0]).has(Turning::Left);
    if lanes_in.len() >= MOST_LANES as usize || !left || !lanes::has_choice(graph, lanes_in[0]) {
        return None;
    }
    let length = segment.centre.length();
    let (at_start, at_end) = graph.setbacks(road);
    let (near, far) = if arriving {
        (at_end, at_start)
    } else {
        (at_start, at_end)
    };
    let room = TURN_LANE.min(length - near - far - ROOM_BEFORE - TAKEN);
    if room < SHORTEST {
        return None;
    }
    let cut = near + TAKEN + room;
    let (from, to) = if arriving {
        (length - cut, length)
    } else {
        (0.0, cut)
    };
    Some(Stretch {
        segment: road,
        from,
        to,
        lanes: upgrade::one_more(lanes, arriving),
    })
}

/// Splits the lanes into `start`, where a turn lane starts, into
/// `lanes_out`, from the kerb out, which have one lane more: each lane in
/// goes on into the lane out where it lies counted from the kerb, and the
/// lane in next to the middle into the turn lane as well.
fn split(graph: &mut Graph, start: NodeId, lanes_out: &[EdgeId]) {
    // The kerb lane in from the rest of the road, not the lane back that
    // leaves the turn lane's road.
    let widened = graph.edge(lanes_out[0]).segment;
    let Some(&way_in) = (graph.in_edges(start).iter())
        .find(|&&lane| graph.edge(lane).lane == 0 && graph.edge(lane).segment != widened)
    else {
        return;
    };
    let lanes_in = graph.lanes_beside(way_in).to_vec();
    let mut links = lanes::links(graph, start);
    links.retain(|(entry, _)| !lanes_in.contains(entry));
    links.extend(
        lanes_in
            .iter()
            .zip(lanes_out)
            .map(|(&entry, &exit)| (entry, exit)),
    );
    links.push((lanes_in[lanes_in.len() - 1], lanes_out[lanes_out.len() - 1]));
    graph.set_connections(start, Some(links));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{crossroads, exits};

    /// The ways a lane leads at its end.
    fn ways(graph: &Graph, lane: EdgeId) -> Vec<Turning> {
        let mut ways: Vec<Turning> = (exits(graph, lane).into_iter())
            .map(|exit| lanes::turning(graph, lane, exit))
            .collect();
        ways.sort_by_key(|&way| way as u8);
        ways
    }

    /// A road of one lane each way, 400 m from west to east through the
    /// origin.
    fn long_road() -> Graph {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(-200.0, 0.0), graph.add_node(200.0, 0.0));
        graph.add_road(west, east, 14.0);
        graph
    }

    #[test]
    fn each_road_into_a_crossroads_gets_a_lane_for_its_left_turn_that_the_lane_in_splits_into() {
        let roads = crossroads([14.0; 4]);
        let mut graph = roads.graph.clone();
        let middle = graph.edge(roads.into[0]).to;
        let plan = plan(&graph, Vec2::ZERO, 5.0, Shape::Crossroads);
        assert_eq!(plan.at, Anchor::Node(middle));
        let (_, built) = build(&mut graph, &plan).expect("room for turn lanes");
        assert_eq!(built.turn_lanes.len(), 4);
        for &turn_lane in &built.turn_lanes {
            assert_eq!(graph.edge(turn_lane).to, middle);
            // Next to the middle: left only, and back. By the kerb: ahead
            // and right.
            assert_eq!(ways(&graph, turn_lane), [Turning::Back, Turning::Left]);
            let kerb = graph.lanes_beside(turn_lane)[0];
            assert_eq!(ways(&graph, kerb), [Turning::Ahead, Turning::Right]);
            // Room for a few cars waiting to turn, as the roads are long.
            let lane = graph.edge(turn_lane);
            let room = lane.lane_end() - lane.lane_start();
            assert!((room - TURN_LANE).abs() < 1.5, "{room} m");
            // Where it starts, the lane in goes on into both.
            let start = lane.from;
            let lane_in = (graph.in_edges(start).iter().copied())
                .find(|&lane| graph.edge(lane).segment != graph.edge(turn_lane).segment)
                .unwrap();
            let mut into = exits(&graph, lane_in);
            into.sort();
            let mut both = vec![kerb, turn_lane];
            both.sort();
            assert_eq!(into, both);
        }
        // A second time there is nothing to add.
        let again = super::plan(&graph, Vec2::ZERO, 5.0, Shape::Crossroads);
        assert!(build(&mut graph, &again).is_err());
    }

    #[test]
    fn a_t_junction_on_a_road_goes_on_the_side_of_the_pointer_with_turn_lanes_where_one_turns_left()
    {
        let mut graph = long_road();
        // The pointer a little south of the road: y points down.
        let plan = plan(&graph, Vec2::new(0.0, 3.0), 5.0, Shape::T);
        assert!(plan.problem.is_none(), "{:?}", plan.problem);
        let (_, built) = build(&mut graph, &plan).expect("room for it");
        let far_ends = (graph.segments_at(built.junction).into_iter()).map(|road| {
            let road = graph.segment(road);
            let far = if road.from == built.junction {
                road.to
            } else {
                road.from
            };
            graph.node(far).pos
        });
        assert_eq!(
            far_ends.filter(|end| end.y > 10.0).count(),
            1,
            "one road goes south"
        );
        // From the east, turning left into the new road, and from the new
        // road, turning left or right. From the west only a right turn.
        assert_eq!(built.turn_lanes.len(), 2);
        assert_eq!(graph.segments_at(built.junction).len(), 3);
    }

    #[test]
    fn a_crossroads_on_a_road_has_a_road_across_on_each_side_and_four_turn_lanes() {
        let mut graph = long_road();
        let plan = plan(&graph, Vec2::new(10.0, 0.0), 5.0, Shape::Crossroads);
        let (_, built) = build(&mut graph, &plan).expect("room for it");
        assert_eq!(graph.segments_at(built.junction).len(), 4);
        assert_eq!(built.turn_lanes.len(), 4);
        assert!(
            graph
                .node(built.junction)
                .pos
                .distance(Vec2::new(10.0, 0.0))
                < 0.5
        );
    }

    #[test]
    fn nothing_goes_on_open_ground() {
        let graph = long_road();
        let plan = plan(&graph, Vec2::new(0.0, 100.0), 5.0, Shape::Crossroads);
        assert!(plan.problem.is_some());
        let mut graph = graph.clone();
        assert!(build(&mut graph, &plan).is_err());
    }
}
