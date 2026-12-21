//! The turns that the rule leaves out because they would turn the driver
//! round, between roads that the player would expect to be joined.

use super::*;
use crate::graph::Lanes;
use crate::testing::{also_join, crossover, slip_road, straight};

/// A road along the x axis through the origin, and a road that leaves the
/// origin `degrees` from its west half, towards the north. Returns the
/// graph, the origin, and the road to the west, to the east and the branch.
fn tee(degrees: f32, street: Lanes, branch: Lanes) -> (Graph, NodeId, [SegmentId; 3]) {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let ends = [
        (-200.0, 0.0),
        (200.0, 0.0),
        (
            -200.0 * degrees.to_radians().cos(),
            -200.0 * degrees.to_radians().sin(),
        ),
    ];
    let mut roads = Vec::new();
    for (lanes, (x, y)) in [street, street, branch].into_iter().zip(ends) {
        let end = graph.add_node(x, y);
        let (forward, backward) = straight(&mut graph, end, middle, lanes);
        let lane = forward.first().or(backward.first()).copied().unwrap();
        roads.push(graph.edge(lane).segment);
    }
    (graph, middle, roads.try_into().unwrap())
}

#[test]
fn a_branch_within_30_degrees_of_a_two_way_road_is_cut_off_from_that_half_both_ways() {
    for degrees in [20.0, 25.0, 29.0] {
        let (graph, middle, [west, east, branch]) =
            tee(degrees, Lanes::two_way(1), Lanes::two_way(1));
        let cut: Vec<_> = cut_off(&graph, middle)
            .into_iter()
            .map(|cut| (cut.from, cut.to))
            .collect();
        assert_eq!(cut.len(), 2, "{degrees}°: {cut:?}");
        assert!(cut.contains(&(west, branch)) && cut.contains(&(branch, west)));
        // The road on is joined to both, so it is not cut off.
        assert!(!cut.iter().any(|&(from, to)| from == east || to == east));
        let angle = cut_off(&graph, middle)[0].degrees;
        assert!((angle - degrees).abs() < 0.5, "{angle}° for {degrees}°");
    }
}

#[test]
fn a_branch_at_30_degrees_or_more_is_joined_to_both_halves() {
    for degrees in [31.0, 45.0, 60.0, 81.0, 90.0, 120.0] {
        let (graph, middle, _) = tee(degrees, Lanes::two_way(1), Lanes::two_way(1));
        assert_eq!(cut_off(&graph, middle), vec![], "{degrees}°");
    }
}

#[test]
fn a_street_that_leaves_a_one_way_road_back_along_its_traffic_is_cut_off_from_it() {
    // A one-way road from the west through the origin and on to the east,
    // with a street that leaves 25 degrees from the road it came along.
    let mut graph = Graph::new();
    let [west, middle, east] = [-200.0, 0.0, 200.0].map(|x| graph.add_node(x, 0.0));
    let (into, _) = straight(&mut graph, west, middle, Lanes::one_way(1));
    straight(&mut graph, middle, east, Lanes::one_way(1));
    let angle = 25.0f32.to_radians();
    let far = graph.add_node(-200.0 * angle.cos(), -200.0 * angle.sin());
    let (_, street) = straight(&mut graph, far, middle, Lanes::two_way(1));
    let street = graph.edge(street[0]).segment;
    let cut = cut_off(&graph, middle);
    let road = graph.edge(into[0]).segment;
    assert_eq!(
        cut.iter().map(|cut| (cut.from, cut.to)).collect::<Vec<_>>(),
        [(road, street)]
    );
}

#[test]
fn what_the_player_joined_by_hand_is_left_as_it_is() {
    let (mut graph, middle, [west, _, branch]) = tee(25.0, Lanes::two_way(1), Lanes::two_way(1));
    let lane = |segment: SegmentId, arriving: bool| {
        let edges = if arriving {
            graph.in_edges(middle)
        } else {
            graph.out_edges(middle)
        };
        edges
            .iter()
            .copied()
            .find(|&edge| graph.edge(edge).segment == segment && graph.edge(edge).lane == 0)
            .unwrap()
    };
    let (from, to) = (lane(west, true), lane(branch, false));
    // Joining the two lanes ends the warning for that way.
    also_join(&mut graph, from, to);
    assert!(graph.leads_to(from, to));
    assert_eq!(cut_off(&graph, middle), vec![]);
    // What the player chose stands: the turns they left out stay left out,
    // and none is reported.
    let chosen = vec![(from, to)];
    graph.set_connections(middle, Some(chosen.clone()));
    assert_eq!(links(&graph, middle), chosen);
    assert_eq!(cut_off(&graph, middle), vec![]);
}

#[test]
fn slip_roads_divided_roads_and_crossovers_are_not_reported() {
    for leaving in [true, false] {
        let (graph, fork) = slip_road(Lanes::two_way(2), leaving);
        assert_eq!(cut_off(&graph, fork), vec![]);
    }
    let (graph, middle, _) = crossover(40.0, Lanes::one_way(2));
    assert_eq!(cut_off(&graph, middle), vec![]);
}

#[test]
fn a_roundabout_and_its_arms_are_not_reported() {
    use crate::roundabout::{self, Size};
    use crate::testing::crossroads;
    for size in [Size::Small, Size::Medium, Size::Large] {
        let mut graph = crossroads([10.0; 4]).graph;
        let plan = roundabout::plan(&graph, Vec2::ZERO, 5.0, size);
        assert_eq!(plan.problem, None);
        roundabout::build(&mut graph, &plan);
        for node in graph.live_nodes() {
            assert_eq!(cut_off(&graph, node), vec![], "{size:?}");
        }
    }
}
