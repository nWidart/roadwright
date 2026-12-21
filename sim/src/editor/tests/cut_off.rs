use super::*;
use crate::lanes::cut_off;

/// The plan for a two-way road drawn from open ground to the middle of the
/// 200 m street, so that it leaves the west half of the street at `degrees`.
fn branch_at(graph: &Graph, degrees: f32) -> Plan {
    let heading = (180.0 - degrees).to_radians();
    let from = point(100.0 + 150.0 * heading.cos(), -150.0 * heading.sin());
    free_plan(graph, from, point(100.0, 0.0), NO_HELP)
}

#[test]
fn a_road_that_meets_another_within_30_degrees_says_cars_cannot_turn_between_them() {
    let (graph, _) = street();
    for degrees in [21.0, 25.0, 29.0] {
        let plan = branch_at(&graph, degrees);
        assert_eq!(plan.problem, None, "{degrees}°");
        let (at, angle) = plan.cut_off.expect("a note");
        assert!(at.distance(point(100.0, 0.0)) < 1.0 && (angle - degrees).abs() < 1.0);
        let summary = plan.summary();
        assert!(
            summary.contains("cars cannot turn") && summary.contains(&format!("{angle:.0}°")),
            "{summary}"
        );
    }
}

#[test]
fn a_road_that_meets_another_at_30_degrees_or_more_says_nothing() {
    let (graph, _) = street();
    for degrees in [31.0, 45.0, 81.0, 90.0, 135.0] {
        let plan = branch_at(&graph, degrees);
        assert_eq!(plan.problem, None, "{degrees}°");
        assert_eq!(plan.cut_off, None, "{degrees}°");
        assert!(!plan.summary().contains("cannot turn"), "{degrees}°");
    }
}

#[test]
fn the_note_is_there_when_the_road_built_has_a_turn_cut_off_and_not_otherwise() {
    for degrees in [21.0, 25.0, 29.0, 31.0, 45.0, 81.0] {
        let (mut graph, _) = street();
        let plan = branch_at(&graph, degrees);
        build(&mut graph, &plan, SPEED);
        let cut: Vec<_> = graph
            .live_nodes()
            .flat_map(|node| cut_off(&graph, node))
            .collect();
        assert_eq!(plan.cut_off.is_some(), !cut.is_empty(), "{degrees}°");
    }
}

#[test]
fn a_road_that_ends_on_a_dead_end_or_carries_on_from_one_says_nothing() {
    let (graph, _) = street();
    // Round the end of the street: no junction, so no turn is cut off.
    let plan = from_the_street(&graph, point(260.0, 40.0), HELP);
    assert_eq!(plan.problem, None);
    assert_eq!(plan.cut_off, None);
    // Back along the street from its end at a shallow angle is a dead end
    // joined, which makes a bend and not a junction.
    let east = node_at(&graph, point(200.0, 0.0));
    let back = plan_from(
        &graph,
        (Anchor::Node(east), 0),
        None,
        point(100.0, 60.0),
        NO_HELP,
    );
    assert_eq!(back.cut_off, None);
}

#[test]
fn a_road_crossing_another_at_a_shallow_angle_says_cars_cannot_turn() {
    let (graph, _) = street();
    let cross = |degrees: f32| {
        let heading = degrees.to_radians();
        let way = point(heading.cos(), heading.sin()) * 120.0;
        free_plan(
            &graph,
            point(100.0, 0.0) - way,
            point(100.0, 0.0) + way,
            NO_HELP,
        )
    };
    assert!(cross(25.0).cut_off.is_some());
    assert_eq!(cross(45.0).cut_off, None);
}

#[test]
fn a_sharp_corner_is_a_bend_until_a_road_joins_it() {
    let mut graph = Graph::new();
    let corner = graph.add_node(0.0, 0.0);
    let angle = 25.0f32.to_radians();
    let (a, b) = (
        graph.add_node(200.0, 0.0),
        graph.add_node(200.0 * angle.cos(), 200.0 * angle.sin()),
    );
    graph.add_road(corner, a, SPEED);
    graph.add_road(corner, b, SPEED);
    // Two roads only run on into each other, however sharp the bend.
    assert_eq!(cut_off(&graph, corner), vec![]);
    // A road from the other side makes it a junction, where the roads that
    // lie close together lose their turn: it says so.
    let plan = free_plan(&graph, point(-150.0, 0.0), point(0.0, 0.0), NO_HELP);
    assert_eq!(plan.problem, None);
    let (_, degrees) = plan.cut_off.expect("a note");
    assert!((degrees - 25.0).abs() < 1.0, "{degrees}°");
}

#[test]
fn a_street_drawn_onto_a_one_way_road_back_along_its_traffic_says_cars_cannot_turn() {
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
    graph.add_edge(west, east, SPEED);
    let degrees = 25.0f32.to_radians();
    let from = point(100.0 - 150.0 * degrees.cos(), -150.0 * degrees.sin());
    let plan = free_plan(&graph, from, point(100.0, 0.0), NO_HELP);
    assert_eq!(plan.problem, None);
    let (_, angle) = plan.cut_off.expect("a note");
    assert!((angle - 25.0).abs() < 1.0, "{angle}°");
    // Drawn at a right angle, it joins the road as any street does.
    let across = free_plan(&graph, point(100.0, -150.0), point(100.0, 0.0), NO_HELP);
    assert_eq!(across.cut_off, None);
}
