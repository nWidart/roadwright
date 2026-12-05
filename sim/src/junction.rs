//! Rules of the road at a junction: which paths through a node get in each
//! other's way, and which of two drivers gives way.
//!
//! Everything is worked out when asked from the directions in which the
//! edges meet the node, so there is nothing to rebuild when the road network
//! changes.

use glam::Vec2;

use crate::graph::{EdgeId, Graph};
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

/// Whether two movements through the same node get in each other's way: they
/// leave by the same lane, or their paths cross. Movements that enter by the
/// same lane never do; those vehicles are already in one queue. Lanes that
/// run side by side through a junction, as where a road splits or two join,
/// do not.
pub fn conflict(graph: &Graph, a: Movement, b: Movement) -> bool {
    if a.entry == b.entry {
        return false;
    }
    if a.exit == b.exit {
        return true;
    }
    // Each lane meets the junction at a point on a circle round the node.
    // Two paths cross exactly when their chords of that circle do.
    let (a_in, a_out) = (point(graph, a.entry, true), point(graph, a.exit, false));
    let (b_in, b_out) = (point(graph, b.entry, true), point(graph, b.exit, false));
    side(a_in, a_out, b_in) * side(a_in, a_out, b_out) < 0.0
        && side(b_in, b_out, a_in) * side(b_in, b_out, a_out) < 0.0
}

/// Whether, by the rules alone, a driver making movement `a` gives way to one
/// making movement `b`. Meaningful only for two movements that conflict.
/// Exactly one of the two gives way.
///
/// In order: the slower road gives way to the faster one; a driver gives way
/// to one coming from their right; of two oncoming drivers the one turning
/// further left gives way; of two from lanes of the same road, the one
/// further left gives way.
pub fn gives_way(graph: &Graph, a: Movement, b: Movement) -> bool {
    let (a_limit, b_limit) = (
        graph.edge(a.entry).speed_limit,
        graph.edge(b.entry).speed_limit,
    );
    if a_limit != b_limit {
        return a_limit < b_limit;
    }
    let (a_dir, b_dir) = (arriving(graph, a.entry), arriving(graph, b.entry));
    // Positive when `b` approaches from the right of `a`.
    let b_from_right = b_dir.perp_dot(a_dir);
    if b_from_right.abs() > NEARLY_STRAIGHT {
        return b_from_right > 0.0;
    }
    let (a_turn, b_turn) = (turn(graph, a), turn(graph, b));
    if a_turn != b_turn {
        return a_turn < b_turn;
    }
    let (a_lane, b_lane) = (graph.edge(a.entry), graph.edge(b.entry));
    (a_lane.segment, a_lane.lane, a.entry) > (b_lane.segment, b_lane.lane, b.entry)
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
    use crate::maps;
    use crate::testing::{EAST, NORTH, SOUTH, WEST, crossroads};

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

    #[test]
    fn slower_road_gives_way_whatever_the_side() {
        // East-west is the fast road.
        let c = crossroads([14.0, 8.0, 14.0, 8.0]);
        let gives_way = |a, b| gives_way(&c.graph, a, b);

        assert!(gives_way(c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        assert!(gives_way(c.go(NORTH, SOUTH), c.go(WEST, EAST)));
        assert!(!gives_way(c.go(WEST, EAST), c.go(SOUTH, NORTH)));
        assert!(!gives_way(c.go(WEST, NORTH), c.go(NORTH, SOUTH)));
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
