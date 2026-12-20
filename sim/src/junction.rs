//! Rules of the road at a junction: which paths through a node get in each
//! other's way, and which of two drivers gives way.
//!
//! Everything is worked out when asked from the directions in which the
//! edges meet the node, so there is nothing to rebuild when the road network
//! changes.

use glam::Vec2;

use crate::catalogue::Area;
use crate::graph::{EdgeId, Graph, NodeId, SLIP_ANGLE, SegmentId, within_slip_angle};
use crate::lanes::{Turning, mouth, turning};

/// One way through a junction: in on `entry`, out on `exit`. The entry must
/// end at the node where the exit starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Movement {
    pub entry: EdgeId,
    pub exit: EdgeId,
}

/// How far to the side a lane meets the junction, as a fraction of the
/// distance from the node, for each metre that it lies to the side of the
/// node. Only the order of the lanes around the node matters, so the value
/// just has to be small.
const LANE_SIDE: f32 = 0.012;
/// Two approaches closer than this to head-on (about 12 degrees) count as
/// oncoming rather than as one coming from the other's side.
const NEARLY_STRAIGHT: f32 = 0.2;

/// Two one-way roads that cross at less than this, degrees, cross over, as
/// in a diverging diamond, rather than cross as streets do. It is the angle
/// within which the lane rules leave only the ways straight on, so a
/// crossover is exactly where no road in turns onto the other.
pub const CROSSOVER: f32 = SLIP_ANGLE;

/// How far the middle of a waiting driver's front stays from the
/// path of a passing car, m: half a lane and room for both cars' corners.
pub(crate) const WAITING_CLEARANCE: f32 = 2.5;

/// Whether two movements through the same node get in each other's way: they
/// leave by the same lane, their paths cross, or a U-turn swings too close.
/// Those entering by the same lane are already in one queue. Lanes that
/// run side by side through a junction, as where a road splits or two join,
/// do not.
pub fn conflict(graph: &Graph, a: Movement, b: Movement) -> bool {
    if a.entry == b.entry {
        return false;
    }
    if a.exit == b.exit {
        return true;
    }
    // A wide U-turn can reach into cross traffic even though its
    // entry and exit sit next to each other on the circle.
    let swings_into = |back: Movement, other: Movement| {
        graph.wide_u_turn(back.entry, back.exit)
            && graph.turn(back.entry, back.exit).is_some_and(|turn| {
                room_short_of(graph, back, other, WAITING_CLEARANCE) < turn.length
            })
    };
    if swings_into(a, b) || swings_into(b, a) {
        return true;
    }
    paths_cross(graph, a, b)
}

/// Whether the paths of two movements through the same node cross, from
/// where their lanes meet the junction alone, with no need of the turns.
fn paths_cross(graph: &Graph, a: Movement, b: Movement) -> bool {
    // Each lane meets the junction at a point on a circle round the node.
    // Two paths cross exactly when their chords of that circle do.
    let (a_in, a_out) = (point(graph, a.entry, true), point(graph, a.exit, false));
    let (b_in, b_out) = (point(graph, b.entry, true), point(graph, b.exit, false));
    side(a_in, a_out, b_in) * side(a_in, a_out, b_out) < 0.0
        && side(b_in, b_out, a_in) * side(b_in, b_out, a_out) < 0.0
}

/// The road out of a node that the road of lane `entry` carries on into
/// (see `Graph::carries_on`), by the lane by its kerb.
fn carried_on(graph: &Graph, entry: EdgeId) -> Option<EdgeId> {
    let lane = graph.edge(entry);
    let road = graph.segment(graph.carries_on(lane.to, lane.segment)?);
    road.way(road.from == lane.to).first().copied()
}

/// Whether the traffic straight on from the roads of `a` and `b`, two
/// lanes into the same node, crosses: as at a crossover, where two roads
/// swap sides. Such roads can never go on the same green. Only the road
/// each carries on into counts, not a side road that leaves at a shallow
/// angle. Worked out from where the roads meet the node, not from the
/// turns there.
pub fn ahead_crosses(graph: &Graph, a: EdgeId, b: EdgeId) -> bool {
    let (a, b) = (graph.way_of(a), graph.way_of(b));
    let (Some(a_out), Some(b_out)) = (carried_on(graph, a), carried_on(graph, b)) else {
        return false;
    };
    let ways = [(a, a_out), (b, b_out)].map(|(entry, exit)| Movement { entry, exit });
    a_out != b_out && paths_cross(graph, ways[0], ways[1])
}

/// Whether `node` is a crossover, as in a diverging diamond: two one-way
/// roads come in and two go out, each road in runs straight on into a
/// road out of its own, the two ways straight on cross, and the roads in
/// come at each other nearly head-on, so that the roads cross at less than
/// `CROSSOVER` degrees. The turn from one road onto the other there would
/// be a U-turn. A one-way street that crosses another at a right angle is
/// no crossover: its traffic turns.
/// Worked out when asked, from the shape of the roads alone (see
/// `Graph::crosses_over`), so that the room the crossover takes, how it is
/// drawn and its rules all agree.
pub fn is_crossover(graph: &Graph, node: NodeId) -> bool {
    // Cheap checks first, with nothing to gather: this is asked of every
    // node the map draws. Two lanes in and two out at the least.
    graph.in_edges(node).len() >= 2 && graph.out_edges(node).len() >= 2 && graph.crosses_over(node)
}

/// How far back along a road into a crossover, m, another crossover can
/// be for the two to count as a pair, as in a diverging diamond.
const CROSSOVER_PAIR: f32 = 400.0;

/// The crossover that the traffic on `road`, a one-way road into the
/// crossover at `node`, has just come over, if any: one no more than
/// `CROSSOVER_PAIR` back along the road, through the forks where slip roads
/// leave or join it. Never `node` itself, where the road loops back to it.
/// Worked out when asked, by following the road back.
pub fn over_another_crossover(graph: &Graph, node: NodeId, road: SegmentId) -> Option<NodeId> {
    let (mut here, mut road, mut back) = (node, road, 0.0);
    loop {
        let segment = graph.segment(road);
        back += segment.centre.length();
        here = if segment.to == here {
            segment.from
        } else {
            segment.to
        };
        // Round a loop back to `node` itself: no pair.
        if back > CROSSOVER_PAIR || here == node {
            return None;
        }
        if is_crossover(graph, here) {
            return Some(here);
        }
        road = graph.carries_on(here, road)?;
    }
}

/// Whether traffic going `a` and traffic going `b` come at each other
/// nearly head-on: within `CROSSOVER` degrees of it.
pub fn head_on(a: Vec2, b: Vec2) -> bool {
    within_slip_angle(-a, b)
}

/// Whether two ways through the same node cross each other: they come in by
/// different lanes, leave by different lanes, and their paths cross. Ways
/// that only split from one lane, or only merge into one, do not cross.
pub fn cross(graph: &Graph, a: Movement, b: Movement) -> bool {
    a.exit != b.exit && conflict(graph, a, b)
}

/// Every way through `node` that a turn makes, but for the turns back
/// along the road they came by: those are made at any node.
pub fn ways(graph: &Graph, node: NodeId) -> Vec<Movement> {
    let entries = graph.in_edges(node).iter();
    entries
        .flat_map(|&entry| {
            let exits = graph.turns(entry).iter().map(|turn| turn.exit);
            exits.map(move |exit| Movement { entry, exit })
        })
        .filter(|&way| !turns_back(graph, way))
        .collect()
}

/// Whether any two of `ways`, all through one node, cross each other.
fn any_cross(graph: &Graph, ways: &[Movement]) -> bool {
    (ways.iter().enumerate()).any(|(at, &a)| ways[..at].iter().any(|&b| cross(graph, a, b)))
}

/// Whether any two of the ways through `node` cross each other. Worked out
/// when asked, from the turns there now.
pub fn ways_cross(graph: &Graph, node: NodeId) -> bool {
    any_cross(graph, &ways(graph, node))
}

/// Whether the roads at `node` fork: three or more meet there, a way
/// through leads onto or off each of them, every way runs on ahead, and no
/// two ways cross. So the traffic there only splits and merges, as where a
/// slip road leaves or joins a road, or where a one-way road splits in
/// two. A one-way street that joins another at a right angle is no fork:
/// its traffic turns, and waits to. Nor is a node with a road that no way
/// leads onto or off: nothing sweeps a surface for it.
pub fn is_fork(graph: &Graph, node: NodeId) -> bool {
    if !graph.is_junction(node) {
        return false;
    }
    let ways = ways(graph, node);
    let road = |lane: EdgeId| graph.edge(lane).segment;
    let has_way = |segment: SegmentId| {
        (ways.iter()).any(|way| road(way.entry) == segment || road(way.exit) == segment)
    };
    let ahead = |way: &Movement| turning(graph, way.entry, way.exit) == Turning::Ahead;
    graph.segments_at(node).into_iter().all(has_way)
        && ways.iter().all(ahead)
        && !any_cross(graph, &ways)
}

/// A one-way approach that feeds an existing lane of the road ahead.
/// The through road must actually lead into that same lane. A slip road
/// that gains a lane of its own needs no sign.
pub fn merges_into_lane(graph: &Graph, node: NodeId, road: SegmentId) -> bool {
    let slip = graph.segment(road);
    if slip.to != node || !slip.backward.is_empty() {
        return false;
    }
    slip.forward.iter().any(|&entry| {
        graph.turns(entry).iter().any(|turn| {
            let exit = graph.edge(turn.exit);
            let alongside =
                |lane| within_slip_angle(arriving(graph, lane), exit.path.start_direction());
            if !alongside(entry) {
                return false;
            }
            let Some(on) = graph.carries_on(node, exit.segment) else {
                return false;
            };
            on != road
                && graph.in_edges(node).iter().any(|&lane| {
                    graph.edge(lane).segment == on
                        && alongside(lane)
                        && graph.turn(lane, turn.exit).is_some()
                })
        })
    })
}

/// Whether, by the rules alone, a driver making movement `a` gives way to one
/// making movement `b`. Meaningful only for two movements that conflict.
/// Exactly one of the two gives way.
///
/// In order: a driver who makes a U-turn gives way to one who does not, as
/// a U-turn is a manoeuvre (art. 12.4); a driver from another road gives way
/// to one on a motorway, as one who joins a motorway always gives way (the
/// B1 on its slip roads, art. 12.3.1; art. 11 §2 of the new code); a driver
/// gives way to one coming from their right (art. 12.3.1), whatever the
/// speed limits and at a T-junction too; of two oncoming drivers the one
/// turning further left gives way; of two from lanes of the same road, the
/// one further left gives way. Main roads have their right of way from
/// signs and priority roads (see `controls` and `authority`), not from here.
pub fn gives_way(graph: &Graph, a: Movement, b: Movement) -> bool {
    let (a_back, b_back) = (turns_back(graph, a), turns_back(graph, b));
    if a_back != b_back {
        return a_back;
    }
    let (a_on, b_on) = (on_motorway(graph, a), on_motorway(graph, b));
    if a_on != b_on {
        return b_on;
    }
    let (a_dir, b_dir) = (arriving(graph, a.entry), arriving(graph, b.entry));
    // Positive when `b` approaches from the right of `a`.
    let b_from_right = b_dir.perp_dot(a_dir);
    if b_from_right.abs() > NEARLY_STRAIGHT {
        return b_from_right > 0.0;
    }
    // Two roads can bend together until they are parallel at the node.
    // Look back to the mouths of the lanes to see which is on the right.
    if a.exit == b.exit && a_dir.dot(b_dir) > 0.0 {
        let across =
            (mouth(graph, b.entry, true) - mouth(graph, a.entry, true)).dot((a_dir + b_dir).perp());
        if across != 0.0 {
            return across > 0.0;
        }
    }
    let (a_turn, b_turn) = (turn(graph, a), turn(graph, b));
    if a_turn != b_turn {
        return a_turn < b_turn;
    }
    let (a_lane, b_lane) = (graph.edge(a.entry), graph.edge(b.entry));
    (a_lane.segment, a_lane.lane, a.entry) > (b_lane.segment, b_lane.lane, b.entry)
}

/// How far along its turn through the junction a driver making movement `a`
/// can go and keep the middle of their front `clearance` metres from the
/// path of one making `b`, m, to a quarter of a metre: the whole turn if it
/// never comes that near.
pub fn room_short_of(graph: &Graph, a: Movement, b: Movement, clearance: f32) -> f32 {
    const STEP: f32 = 0.25;
    let (Some(mine), Some(theirs)) = (graph.turn(a.entry, a.exit), graph.turn(b.entry, b.exit))
    else {
        return 0.0;
    };
    let near = |along: f32| {
        let front = mine.path.point_at(along);
        theirs.path.nearest_within(front, clearance).is_some()
    };
    // A metre at a time until it comes that near, then from a metre back a
    // quarter at a time.
    let mut along = 0.0;
    while along < mine.length && !near(along) {
        along += 1.0;
    }
    along = (along - 1.0).max(0.0);
    while along < mine.length {
        if near(along) {
            return (along - STEP).max(0.0);
        }
        along += STEP;
    }
    mine.length
}

/// Whether a movement comes in on a motorway.
fn on_motorway(graph: &Graph, movement: Movement) -> bool {
    graph.area_of(movement.entry) == Area::Motorway
}

/// Whether a movement turns back along the road it came by: a U-turn.
pub fn turns_back(graph: &Graph, movement: Movement) -> bool {
    turning(graph, movement.entry, movement.exit) == Turning::Back
}

/// Whether a movement turns left, or back along its road.
pub fn turns_left_or_back(graph: &Graph, movement: Movement) -> bool {
    matches!(
        turning(graph, movement.entry, movement.exit),
        Turning::Left | Turning::Back
    )
}

/// How far a movement turns: 0 left or back, 1 straight on, 2 right. The
/// same reckoning as the one that joins the lanes.
fn turn(graph: &Graph, movement: Movement) -> u8 {
    match turning(graph, movement.entry, movement.exit) {
        Turning::Back | Turning::Left => 0,
        Turning::Ahead => 1,
        Turning::Right => 2,
    }
}

/// Where the lane of an edge meets the junction at the node, on a circle
/// round the node, from the direction it heads away from the node or comes
/// in from. Traffic keeps right, so a lane in lies to the right of its
/// direction of travel, and further right the nearer the kerb.
fn point(graph: &Graph, edge: EdgeId, arriving: bool) -> Vec2 {
    let lane = graph.edge(edge);
    let direction = if arriving {
        -lane.path.end_direction()
    } else {
        lane.path.start_direction()
    };
    // With y pointing down, `perp` is the right-hand side.
    let across = LANE_SIDE * mouth(graph, edge, arriving).dot(direction.perp());
    direction + across * direction.perp()
}

/// Unit direction of travel where the edge reaches its end node.
fn arriving(graph: &Graph, edge: EdgeId) -> Vec2 {
    graph.edge(edge).path.end_direction()
}

/// Which side of the line from `from` to `to` the point lies on, by sign.
fn side(from: Vec2, to: Vec2, point: Vec2) -> f32 {
    (to - from).perp_dot(point - from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::graph::Lanes;
    use crate::maps;
    use crate::testing::{
        EAST, NORTH, SOUTH, WEST, crossover, crossroads, slip_road, slip_road_with_no_lane,
        straight, straight_slip_road_with_no_lane,
    };

    #[test]
    fn crossing_and_merging_paths_conflict() {
        let c = crossroads([10.0; 4]);
        let conflict = |a, b| conflict(&c.graph, a, b);

        // Straight across each other.
        assert!(conflict(c.go(WEST, EAST), c.go(NORTH, SOUTH)));
        assert!(conflict(c.go(NORTH, SOUTH), c.go(WEST, EAST)));
        // Driving east, a left turn goes north: across oncoming traffic.
        assert!(conflict(c.go(WEST, NORTH), c.go(EAST, WEST)));
        // A right turn joining the street someone else is driving along.
        assert!(conflict(c.go(SOUTH, EAST), c.go(WEST, EAST)));

        // Oncoming traffic passes on its own side.
        assert!(!conflict(c.go(WEST, EAST), c.go(EAST, WEST)));
        // Opposite left turns pass in front of each other.
        assert!(!conflict(c.go(WEST, NORTH), c.go(EAST, SOUTH)));
        // Right turns round different corners.
        assert!(!conflict(c.go(WEST, SOUTH), c.go(EAST, NORTH)));
        // A right turn and the oncoming straight.
        assert!(!conflict(c.go(WEST, SOUTH), c.go(EAST, WEST)));
        // Same approach: one queue.
        assert!(!conflict(c.go(WEST, EAST), c.go(WEST, NORTH)));
    }

    #[test]
    fn ways_that_only_split_or_merge_do_not_cross() {
        let c = crossroads([10.0; 4]);
        let cross = |a, b| cross(&c.graph, a, b);
        assert!(cross(c.go(WEST, EAST), c.go(NORTH, SOUTH)));
        assert!(cross(c.go(WEST, NORTH), c.go(EAST, WEST)));
        // Out by the same lane: they merge.
        assert!(!cross(c.go(SOUTH, EAST), c.go(WEST, EAST)));
        // In by the same lane: they split.
        assert!(!cross(c.go(WEST, EAST), c.go(WEST, NORTH)));
        assert!(!cross(c.go(WEST, EAST), c.go(EAST, WEST)));
    }

    /// A road from the west that ends at the origin, where roads with
    /// `left` and `right` lanes leave it, 8 degrees to each side.
    fn split(trunk: Lanes, left: Lanes, right: Lanes) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let [start, fork, to_left, to_right] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, -28.0), (200.0, 28.0)]
                .map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, start, fork, trunk);
        straight(&mut graph, fork, to_left, left);
        straight(&mut graph, fork, to_right, right);
        (graph, fork)
    }

    /// Roads with `lanes` west and east of the origin, and a road with
    /// `side` from the south that ends there.
    fn t_junction(lanes: Lanes, side: Lanes) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let [middle, west, east, south] = [(0.0, 0.0), (-200.0, 0.0), (200.0, 0.0), (0.0, 200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, west, middle, lanes);
        straight(&mut graph, middle, east, lanes);
        straight(&mut graph, south, middle, side);
        (graph, middle)
    }

    #[test]
    fn no_ways_cross_where_a_slip_road_leaves_or_joins_or_a_one_way_road_splits() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2), Lanes::one_way(1)] {
            for leaving in [true, false] {
                // With a lane more beside the slip road, and with none.
                for (graph, node) in [
                    slip_road(lanes, leaving),
                    slip_road_with_no_lane(lanes, leaving, [14.0; 2]),
                ] {
                    let case = format!("{lanes:?}, leaving: {leaving}");
                    assert!(!ways_cross(&graph, node), "{case}");
                    assert!(is_fork(&graph, node), "{case}");
                }
            }
        }
        let one_way = Lanes::one_way;
        for (trunk, left, right) in [
            (one_way(2), one_way(1), one_way(1)),
            (one_way(3), one_way(2), one_way(1)),
            (one_way(1), one_way(1), one_way(1)),
        ] {
            let (graph, node) = split(trunk, left, right);
            let case = format!("{trunk:?} into {left:?} and {right:?}");
            assert!(!ways_cross(&graph, node), "{case}");
            assert!(is_fork(&graph, node), "{case}");
        }
    }

    #[test]
    fn ways_cross_at_a_t_junction_and_at_a_crossroads_of_two_way_streets() {
        let street = Lanes::two_way(1);
        let (graph, node) = t_junction(street, street);
        assert!(ways_cross(&graph, node));
        assert!(!is_fork(&graph, node));
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[EAST]).to;
        assert!(ways_cross(&c.graph, middle));
        assert!(!is_fork(&c.graph, middle));
        // A two-way road that splits in two: the ways back cross the ways
        // out.
        let (graph, node) = split(street, street, street);
        assert!(ways_cross(&graph, node));
    }

    #[test]
    fn one_way_roads_that_cross_at_a_shallow_angle_cross_over() {
        for lanes in [Lanes::one_way(1), Lanes::one_way(2)] {
            for degrees in [20.0, 35.0, 45.0, 50.0, 58.0] {
                let (graph, node, [a, b]) = crossover(degrees, lanes);
                let case = format!("{degrees} degrees, {lanes:?}");
                assert!(is_crossover(&graph, node), "{case}");
                assert!(!is_fork(&graph, node), "{case}");
                assert!(ahead_crosses(&graph, a.0[0], b.0[0]), "{case}");
            }
            // Wider, the roads cross as streets do.
            for degrees in [65.0, 90.0] {
                let (graph, node, [a, b]) = crossover(degrees, lanes);
                assert!(!is_crossover(&graph, node), "{degrees} degrees");
                assert!(ahead_crosses(&graph, a.0[0], b.0[0]), "{degrees} degrees");
            }
        }
    }

    #[test]
    fn a_crossover_is_not_paired_with_itself() {
        // A figure of eight: the road out of one side of a crossover loops
        // round and comes back in as the other, well within reach.
        let (mut graph, node, [a, b]) = crossover(40.0, Lanes::one_way(1));
        let ends = [graph.edge(a.1[0]).to, graph.edge(b.0[0]).from];
        let [from, to] = ends.map(|end| graph.node(end).pos);
        let headings = [a.1[0], b.0[0]].map(|lane| graph.edge(lane).path.end_direction());
        let far = graph.add_node(150.0, 0.0);
        let south = Vec2::new(0.0, 1.0);
        let (far_pos, speed) = (graph.node(far).pos, 10.0);
        let out = Bezier::between(from, headings[0], far_pos, south);
        let back = Bezier::between(far_pos, south, to, headings[1]);
        graph.add_segment(ends[0], far, out, speed, false);
        graph.add_segment(far, ends[1], back, speed, false);
        assert!(is_crossover(&graph, node));
        let road_in = graph.edge(b.0[0]).segment;
        assert!(graph.carries_on(ends[1], road_in).is_some());
        assert_eq!(over_another_crossover(&graph, node, road_in), None);
    }

    #[test]
    fn a_one_way_grid_or_a_crossroads_of_two_way_streets_is_no_crossover() {
        // One-way streets at a right angle: east and south.
        let mut graph = Graph::new();
        let [middle, west, east, north, south] = [
            (0.0, 0.0),
            (-200.0, 0.0),
            (200.0, 0.0),
            (0.0, -200.0),
            (0.0, 200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        for (a, b) in [
            (west, middle),
            (middle, east),
            (north, middle),
            (middle, south),
        ] {
            straight(&mut graph, a, b, Lanes::one_way(1));
        }
        assert!(!is_crossover(&graph, middle));
        let c = crossroads([10.0; 4]);
        let node = c.graph.edge(c.into[EAST]).to;
        assert!(!is_crossover(&c.graph, node));
        // Opposite roads go straight on past each other.
        assert!(!ahead_crosses(&c.graph, c.into[EAST], c.into[WEST]));
        assert!(ahead_crosses(&c.graph, c.into[EAST], c.into[NORTH]));
    }

    #[test]
    fn a_node_where_traffic_turns_or_only_two_roads_meet_is_no_fork() {
        // A one-way street that joins another at a right angle: no ways
        // cross, but its traffic turns.
        let (graph, node) = t_junction(Lanes::one_way(1), Lanes::one_way(1));
        assert!(!ways_cross(&graph, node));
        assert!(!is_fork(&graph, node));
        // Where a road gains a lane, one road runs on into another.
        let (graph, fork) = slip_road(Lanes::two_way(2), true);
        let widens = (graph.live_nodes())
            .find(|&node| node != fork && graph.segments_at(node).len() == 2)
            .unwrap();
        assert!(!ways_cross(&graph, widens));
        assert!(!is_fork(&graph, widens));
    }

    #[test]
    fn a_node_with_a_road_that_no_way_leads_onto_or_off_is_no_fork() {
        // Three one-way roads that all leave one node: no way through it.
        let mut graph = Graph::new();
        let [middle, east, north, south] = [(0.0, 0.0), (200.0, 0.0), (0.0, -200.0), (0.0, 200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        for end in [east, north, south] {
            straight(&mut graph, middle, end, Lanes::one_way(1));
        }
        assert!(ways(&graph, middle).is_empty());
        assert!(!is_fork(&graph, middle));

        // A road that splits in two, with the lanes onto one of the two
        // cut off: that road has no way through the node.
        let one_way = Lanes::one_way;
        let (mut graph, node) = split(one_way(2), one_way(1), one_way(1));
        assert!(is_fork(&graph, node));
        let (entry, exit) = (ways(&graph, node)[0].entry, ways(&graph, node)[0].exit);
        graph.set_connections(node, Some(vec![(entry, exit)]));
        assert_eq!(ways(&graph, node).len(), 1);
        assert!(!is_fork(&graph, node));
    }

    #[test]
    fn equal_roads_give_way_to_the_right_and_left_turns_to_oncoming() {
        let c = crossroads([10.0; 4]);
        let gives_way = |a, b| gives_way(&c.graph, a, b);

        // Driving east, traffic from the south is on the right.
        assert!(gives_way(c.go(WEST, EAST), c.go(SOUTH, NORTH)));
        assert!(!gives_way(c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        // Traffic from the north is on the left.
        assert!(!gives_way(c.go(WEST, EAST), c.go(NORTH, SOUTH)));
        // Oncoming: the left turn waits for the straight and for the right turn.
        assert!(gives_way(c.go(WEST, NORTH), c.go(EAST, WEST)));
        assert!(!gives_way(c.go(EAST, WEST), c.go(WEST, NORTH)));
        assert!(gives_way(c.go(WEST, NORTH), c.go(EAST, NORTH)));
    }

    /// Joining a motorway, a driver always gives way to those on it: in the
    /// 1975 code by the B1 sign on its slip roads (art. 12.3.1), in the new
    /// code by its art. 11 §2. Here the roads join from the right of the
    /// traffic on the motorway, so priority to the right would have the
    /// motorway give way: a country road at a right angle, and a slip road
    /// that joins straight into the kerb lane.
    #[test]
    fn a_road_that_joins_a_motorway_gives_way_to_it() {
        let (motorway, country, slip) = (120.0 / 3.6, 90.0 / 3.6, 50.0 / 3.6);
        let side_roads = [
            (
                Bezier::straight(Vec2::new(0.0, 200.0), Vec2::ZERO),
                country,
                Lanes::two_way(1),
            ),
            (
                Bezier::arc_to(Vec2::ZERO, -Vec2::X, Vec2::new(-120.0, 50.0)).reversed(),
                slip,
                Lanes::one_way(1),
            ),
        ];
        for (side, speed, lanes) in side_roads {
            let mut graph = Graph::new();
            let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
            for (a, b) in [(west, middle), (middle, east)] {
                let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
                graph.add_segment_with(a, b, curve, motorway, Lanes::one_way(2));
            }
            let start = graph.add_node(side.start().x, side.start().y);
            graph.add_segment_with(start, middle, side, speed, lanes);

            let on_motorway = |way: Movement| on_motorway(&graph, way);
            let ways = ways(&graph, middle);
            let mut checked = 0;
            for &joining in ways.iter().filter(|&&way| !on_motorway(way)) {
                for &on in ways.iter().filter(|&&way| on_motorway(way)) {
                    if conflict(&graph, joining, on) {
                        assert!(gives_way(&graph, joining, on), "{joining:?} {on:?}");
                        assert!(!gives_way(&graph, on, joining), "{joining:?} {on:?}");
                        checked += 1;
                    }
                }
            }
            assert!(checked > 0, "{speed}");
        }
    }

    /// Art. 21.4.2°: no U-turns on a motorway. A carriageway is one-way, so
    /// it has no lane back to turn into, and a turn from one carriageway
    /// into the other, where both end at one node, runs back beside the
    /// road it leaves, which is no way to go (see `lanes`). Nor does a
    /// carriageway that ends with no road beyond turn round.
    #[test]
    fn a_motorway_has_no_u_turn() {
        let mut graph = Graph::new();
        let [west, end, north] =
            [(-300.0, 0.0), (0.0, 0.0), (0.0, -200.0)].map(|(x, y)| graph.add_node(x, y));
        let far = graph.add_node(-300.0, 30.0);
        let motorway = 120.0 / 3.6;
        let lanes = Lanes::one_way(2);
        let east = Bezier::straight(graph.node(west).pos, Vec2::ZERO);
        let eastbound = graph.add_segment_with(west, end, east, motorway, lanes);
        let back = Bezier::straight(Vec2::ZERO, graph.node(far).pos);
        let westbound = graph.add_segment_with(end, far, back, motorway, lanes);
        straight(&mut graph, north, end, Lanes::two_way(1));
        for road in [eastbound, westbound] {
            for &lane in &graph.segment(road).forward {
                for turn in graph.turns(lane) {
                    let way = Movement {
                        entry: lane,
                        exit: turn.exit,
                    };
                    assert!(!turns_back(&graph, way), "{way:?}");
                    let onto = graph.edge(turn.exit).segment;
                    assert!(onto != eastbound && onto != westbound, "{way:?}");
                }
            }
        }
        // The driver on the eastbound carriageway can still go north.
        let lane = graph.segment(eastbound).forward[0];
        assert!(!graph.turns(lane).is_empty());
    }

    #[test]
    fn a_u_turn_needs_the_near_lane_of_cross_traffic_but_not_the_far_one() {
        let c = crossroads([14.0; 4]);
        let back = c.go(WEST, WEST);
        let near = c.go(NORTH, SOUTH);
        assert!(conflict(&c.graph, back, near));
        assert!(conflict(&c.graph, near, back));
        assert!(!conflict(&c.graph, back, c.go(SOUTH, NORTH)));
        assert!(!conflict(&c.graph, back, c.go(EAST, EAST)));
    }

    #[test]
    fn a_u_turn_gives_way_to_everyone_it_crosses() {
        // Art. 12.4: a U-turn is a manoeuvre, and the driver making it gives
        // way to all other road users. Here the U-turn comes from the
        // fastest road, which the other rules would let go first.
        let c = crossroads([8.0, 8.0, 14.0, 8.0]);
        let u_turn = c.go(WEST, WEST);
        assert!(turns_back(&c.graph, u_turn));
        let middle = c.graph.edge(u_turn.entry).to;
        let mut crossed_from = [false; 4];
        for other in ways(&c.graph, middle) {
            if !conflict(&c.graph, u_turn, other) {
                continue;
            }
            crossed_from[c.into.iter().position(|&lane| lane == other.entry).unwrap()] = true;
            assert!(gives_way(&c.graph, u_turn, other), "{other:?}");
            assert!(!gives_way(&c.graph, other, u_turn), "{other:?}");
        }
        // Every other road has a way that crosses it.
        assert_eq!(crossed_from, [true, true, false, true]);
    }

    /// The way from the road at `from` to the road at `to` through the
    /// middle of a `t_junction`, by where those roads start.
    fn t_way(graph: &Graph, node: NodeId, from: Vec2, to: Vec2) -> Movement {
        let far = |edge: EdgeId, end: NodeId| {
            let segment = graph.segment(graph.edge(edge).segment);
            let other = if segment.from == end {
                segment.to
            } else {
                segment.from
            };
            graph.node(other).pos
        };
        *(ways(graph, node).iter())
            .find(|way| far(way.entry, node) == from && far(way.exit, node) == to)
            .expect("a way through the T-junction")
    }

    #[test]
    fn at_a_t_junction_with_no_sign_the_stem_from_the_right_goes_first() {
        // Art. 12.3.1: no rule for a T-junction or for the road that ends.
        // The side road comes in from the south: on the right of a driver
        // going east, and on the left of one going west.
        let (graph, node) = t_junction(Lanes::default(), Lanes::default());
        let [west, east, south] = [(-200.0, 0.0), (200.0, 0.0), (0.0, 200.0)].map(Vec2::from);
        let way = |from, to| t_way(&graph, node, from, to);
        let gives_way = |a, b| gives_way(&graph, a, b);
        for out in [way(south, east), way(south, west)] {
            assert!(conflict(&graph, out, way(west, east)));
            assert!(gives_way(way(west, east), out), "{out:?}");
            assert!(!gives_way(out, way(west, east)), "{out:?}");
        }
        // From the west the side road is on the right; from the east, on
        // the left.
        assert!(gives_way(way(south, west), way(east, west)));
        assert!(!gives_way(way(east, west), way(south, west)));
        // On the road, a left turn into the side road still waits for the
        // oncoming traffic.
        assert!(gives_way(way(east, south), way(west, east)));
    }

    #[test]
    fn equal_roads_give_way_to_the_right_whatever_their_speed() {
        // Art. 12.3.1: with no sign, the road from west to east at 50
        // gives way to the street at 30 on its right, as any road does.
        let c = crossroads([14.0, 8.0, 14.0, 8.0]);
        let gives_way = |a, b| gives_way(&c.graph, a, b);
        assert!(gives_way(c.go(WEST, EAST), c.go(SOUTH, NORTH)));
        assert!(!gives_way(c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        assert!(gives_way(c.go(NORTH, SOUTH), c.go(WEST, EAST)));
        assert!(!gives_way(c.go(WEST, EAST), c.go(NORTH, SOUTH)));
    }

    /// The way from each of two roads through the node where they meet a
    /// third, both into lane `exit` of the third.
    fn ways_into(graph: &Graph, exit: EdgeId, from: [SegmentId; 2]) -> [Movement; 2] {
        let ways = ways(graph, graph.edge(exit).from);
        from.map(|road| {
            *(ways.iter())
                .find(|way| way.exit == exit && graph.edge(way.entry).segment == road)
                .expect("a way from the road into the lane")
        })
    }

    /// At the `fork` of a road east along the x axis and a slip road on with
    /// no lane beside it: the way off the slip road into the kerb lane of
    /// the road, and the way along the road into the same lane.
    fn joining_and_on_road(graph: &Graph, fork: NodeId) -> [Movement; 2] {
        let (mut before, mut past, mut slip) = (None, None, None);
        for road in graph.segments_at(fork) {
            let segment = graph.segment(road);
            if segment.from == fork {
                past = Some(segment.forward[0]);
            } else if graph.node(segment.from).pos.y == 0.0 {
                before = Some(road);
            } else {
                slip = Some(road);
            }
        }
        let kerb_lane = past.expect("the road carries on east");
        ways_into(graph, kerb_lane, [slip, before].map(Option::unwrap))
    }

    /// A road with one lane each way and a limit of `speeds[0]` 400 m east
    /// along the x axis, and a road with a limit of `speeds[1]` that comes
    /// in to its middle from 200 m off on its right, heading `degrees`
    /// from east: a two-way one, or a one-way one. Returns the way from the side
    /// road into the lane east, and the way along the road into that lane.
    fn side_road(speeds: [f32; 2], degrees: f32, one_way: bool) -> (Graph, [Movement; 2]) {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        let [west, east] = [-200.0, 200.0].map(|x| graph.add_node(x, 0.0));
        let (before, _) = graph.add_road(west, middle, speeds[0]);
        let (east, _) = graph.add_road(middle, east, speeds[0]);
        let from = -200.0 * Vec2::from_angle(degrees.to_radians());
        let far = graph.add_node(from.x, from.y);
        let lanes = if one_way {
            Lanes::one_way(1)
        } else {
            Lanes::two_way(1)
        };
        let side = Bezier::straight(from, Vec2::ZERO);
        let side = graph.add_segment_with(far, middle, side, speeds[1], lanes);
        let ways = ways_into(&graph, east, [side, graph.edge(before).segment]);
        (graph, ways)
    }

    #[test]
    fn a_side_road_that_turns_into_a_road_is_no_slip_road_and_the_driver_from_the_right_goes_first()
    {
        // A one-way road that comes in at a right angle, as at a
        // T-junction: it turns into the road, however fast it is.
        // And a two-way road that bends 40 degrees into the lane of a road
        // whose other arm carries straight on: it is no slip road either.
        // Both come in from the right of the traffic on the road, so they
        // go first, whatever the speeds (art. 12.3.1). A sign or a priority
        // road is what makes them give way: see `controls`.
        for (degrees, one_way) in [(-90.0, true), (-40.0, false)] {
            for speeds in [[8.0, 14.0], [14.0, 14.0], [14.0, 8.0]] {
                let case = format!("{degrees} degrees, one-way: {one_way}, {speeds:?}");
                let (graph, [turning, on_road]) = side_road(speeds, degrees, one_way);
                assert!(conflict(&graph, turning, on_road), "{case}");
                assert!(gives_way(&graph, on_road, turning), "{case}");
                assert!(!gives_way(&graph, turning, on_road), "{case}");
            }
        }
    }

    #[test]
    fn without_signs_the_slip_road_on_the_right_goes_first() {
        // A slip road that joins straight into the kerb lane of a road,
        // whichever of the two is the faster: one that bends in along the
        // road, and a straight one that joins at 45 degrees.
        for lanes in [Lanes::one_way(2), Lanes::two_way(2), Lanes::one_way(1)] {
            for speeds in [[14.0, 14.0], [8.0, 20.0], [20.0, 8.0]] {
                for straight in [false, true] {
                    let (graph, fork) = if straight {
                        straight_slip_road_with_no_lane(lanes, speeds)
                    } else {
                        slip_road_with_no_lane(lanes, false, speeds)
                    };
                    let case = format!("{lanes:?}, {speeds:?}, straight: {straight}");
                    let [joining, on_road] = joining_and_on_road(&graph, fork);
                    assert!(conflict(&graph, joining, on_road), "{case}");
                    assert!(!gives_way(&graph, joining, on_road), "{case}");
                    assert!(gives_way(&graph, on_road, joining), "{case}");
                }
            }
        }
    }

    #[test]
    fn exactly_one_of_two_conflicting_movements_gives_way() {
        let graph = maps::demo();
        let mut checked = 0;
        for node in 0..graph.node_count() as u32 {
            let node = crate::graph::NodeId(node);
            let movements: Vec<Movement> = graph
                .in_edges(node)
                .iter()
                .flat_map(|&entry| {
                    graph
                        .out_edges(node)
                        .iter()
                        .map(move |&exit| Movement { entry, exit })
                })
                .collect();
            for &a in &movements {
                for &b in &movements {
                    assert_eq!(
                        conflict(&graph, a, b),
                        conflict(&graph, b, a),
                        "{a:?} {b:?}"
                    );
                    if conflict(&graph, a, b) {
                        assert_ne!(
                            gives_way(&graph, a, b),
                            gives_way(&graph, b, a),
                            "{a:?} {b:?}"
                        );
                        checked += 1;
                    }
                }
            }
        }
        assert!(
            checked > 500,
            "only {checked} conflicting pairs on the demo map"
        );
    }
}
