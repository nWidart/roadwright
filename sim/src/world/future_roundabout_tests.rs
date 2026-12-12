//! Belgian road code, art. 27 §1 (2028). Today's drivers keep their lane choices.

use super::controls_tests::{ring_town, wide_roundabout_town};
use crate::graph::{EdgeId, Graph};
use crate::roundabout;
use crate::testing::crossroads;

/// Filter a possible turn or lane change from `from` to `to` on leg `leg`.
/// The route starts on the approach. Use the actual lanes for the move:
/// a route found by the search names the kerb lane of every road.
fn allowed(graph: &Graph, route: &[EdgeId], leg: usize, from: EdgeId, to: EdgeId) -> bool {
    let on_ring = |lane| roundabout::is_ring(graph, graph.edge(lane).segment);
    let &[approach, entry, ..] = route else {
        return true;
    };
    if graph.lanes_beside(approach).len() < 2
        || graph.lanes_beside(entry).len() < 2
        || !on_ring(entry)
    {
        return true;
    }

    // A bend or an entry without a turn off is not an exit. Look across
    // all lanes, even when the driver is in one that only goes round.
    let first = (1..route.len() - 1).find(|&at| {
        graph
            .lanes_beside(route[at])
            .iter()
            .flat_map(|&lane| graph.turns(lane))
            .any(|turn| !on_ring(turn.exit))
    });
    let Some(first) = first else { return true };
    if leg > first {
        return true;
    }
    if graph.edge(to).lane == 0 {
        // Stay on the right, or move right while still on the approach.
        return leg == 0 || graph.edge(from).lane == 0;
    }
    // Only drivers going past the first exit may use an inner lane.
    on_ring(route[first + 1])
}

/// Start from the same arm each time. This crossroads has one piece of
/// ring per exit, with an approach before it and a road out after it.
fn to_exit(routes: &[Vec<EdgeId>], exit: usize) -> &[EdgeId] {
    routes
        .iter()
        .find(|r| r[0] == routes[0][0] && r.len() == exit + 2)
        .unwrap()
}

#[test]
fn on_a_two_lane_ring_drivers_for_the_first_exit_keep_right() {
    let (mut world, routes) = wide_roundabout_town(2);
    let route = to_exit(&routes, 1);
    let (right, outer) = (route[0], route[1]);
    let left = world.graph().lanes_beside(right)[1];
    let inner = world.graph().lanes_beside(outer)[1];
    assert!(world.connect(left, outer, true));
    let graph = world.graph();

    assert!(graph.turn(right, outer).is_some());
    assert!(graph.turn(left, inner).is_some());
    assert!(allowed(graph, route, 0, left, right));
    assert!(!allowed(graph, route, 0, right, left));
    assert!(allowed(graph, route, 1, right, outer));
    assert!(!allowed(graph, route, 1, left, inner));
    assert!(!allowed(graph, route, 1, left, outer));
    assert!(!allowed(graph, route, 1, outer, inner));
}

#[test]
fn for_a_later_exit_an_inner_lane_driver_waits_to_move_out() {
    for lanes in [2, 3] {
        let (mut world, routes) = wide_roundabout_town(lanes);
        let route = to_exit(&routes, 2);
        let (right, outer) = (route[0], route[1]);
        let left = world.graph().lanes_beside(right)[1];
        // Even if the player connects the left approach to the outer lane.
        assert!(world.connect(left, outer, true));
        let graph = world.graph();
        assert!(allowed(graph, route, 0, right, left));
        assert!(allowed(graph, route, 0, left, right));
        assert!(allowed(graph, route, 1, right, outer));
        let choices: Vec<_> = graph
            .turns_into(left, outer)
            .filter(|turn| allowed(graph, route, 1, left, turn.exit))
            .map(|turn| turn.exit)
            .collect();
        let inner = graph.lanes_beside(outer)[1];
        assert_eq!(choices, [inner]);
        assert!(!allowed(graph, route, 1, inner, outer));
        if lanes == 3 {
            let innermost = graph.lanes_beside(outer)[2];
            assert!(allowed(graph, route, 1, innermost, inner));
        }
        let after = route[2];
        let inside = graph.lanes_beside(after)[1];
        assert!(allowed(graph, route, 2, inside, after));
    }
}

#[test]
fn a_closed_turn_off_the_ring_does_not_count_as_the_first_exit() {
    let (mut world, routes) = wide_roundabout_town(2);
    let route = to_exit(&routes, 2);
    let left = world.graph().lanes_beside(route[0])[1];
    let inner = world.graph().lanes_beside(route[2])[1];
    assert!(allowed(world.graph(), route, 0, route[0], left));
    let first = to_exit(&routes, 1);
    let third = to_exit(&routes, 3);
    assert!(world.connect(route[1], first[2], false));
    let graph = world.graph();
    assert!(!graph.leads_to(route[1], first[2]));
    assert!(!allowed(graph, route, 0, route[0], left));
    assert!(!allowed(graph, route, 2, route[2], inner));
    // The third exit is now the second. Its drivers must wait one more piece.
    assert!(!allowed(graph, third, 2, inner, third[2]));
    let after = third[3];
    let inside = graph.lanes_beside(after)[1];
    assert!(allowed(graph, third, 3, inside, after));
}

#[test]
fn a_single_lane_ring_does_not_restrict_the_approach() {
    let (world, routes) = wide_roundabout_town(1);
    let route = to_exit(&routes, 1);
    let left = world.graph().lanes_beside(route[0])[1];
    assert!(allowed(world.graph(), route, 0, route[0], left));
}

#[test]
fn a_single_lane_approach_leaves_the_ring_lanes_free() {
    let (world, routes) = ring_town(crossroads([14.0; 4]).graph, 2);
    let route = to_exit(&routes, 2);
    let inner = world.graph().lanes_beside(route[1])[1];
    assert!(allowed(world.graph(), route, 1, inner, route[1]));
}
