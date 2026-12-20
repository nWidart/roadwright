use super::*;

fn highway(lanes: u8) -> Sim {
    let mut sim = Sim::game(World::new(Graph::new()), Town::new());
    sim.unlock_everything();
    sim.add_budget(20000);
    sim.set_road_lanes(lanes, 0);
    sim.set_highway_pair(true);
    sim
}

#[test]
fn a_pair_costs_and_undoes_both_ways_together() {
    for limit in [90., 120.] {
        for lanes in [2, 3] {
            let mut sim = highway(lanes);
            let speed = limit / 3.6;
            sim.road_click(0., 0., 5., true, false, speed);
            sim.road_preview(300., 0., 5., true, false, speed);
            assert_eq!(shapes(&sim.preview_lines(), 1, 0), 2);
            let cost = sim.preview_cost();
            assert!(cost > 0);
            let money = sim.budget();
            assert!(sim.road_click(300., 0., 5., true, false, speed));
            assert_eq!(sim.budget(), money - cost);
            let graph = sim.world.graph();
            assert_eq!(graph.live_segments().count(), 2);
            for id in graph.live_segments() {
                let road = graph.segment(id);
                assert_eq!(road.lanes(), Lanes::one_way(lanes));
                assert_eq!(road.speed_limit, speed);
                let d = road.curve.direction(0.);
                assert_eq!(road.curve.start().y, 9. * d.x);
                assert_eq!(road.curve.end().y, 9. * d.x);
            }
            assert!(sim.undo());
            assert_eq!(sim.budget(), money);
            assert_eq!(sim.world.graph().live_segments().count(), 0);
            sim.add_budget(1 - money);
            assert!(!sim.road_click(300., 0., 5., true, false, speed));
            assert!(sim.preview_note().contains("Costs"));
            assert_eq!(sim.world.graph().live_segments().count(), 0);
        }
    }
}

#[test]
fn draw_between_rotated_interchanges_from_either_carriageway() {
    for shape in 0..sim::interchange::Shape::ALL.len() {
        for side in [-9., 0., 9.] {
            let mut sim = highway(3);
            let heading = Vec2::from_angle(0.39);
            let far = heading * 800.;
            assert!(sim.interchange_build(0., 0., 5., shape, 0.39));
            assert!(sim.interchange_build(far.x, far.y, 5., shape, 0.39));
            let ends = |graph: &Graph| {
                graph
                    .live_nodes()
                    .filter(|&n| graph.segments_at(n).len() == 1)
                    .count()
            };
            let before = ends(sim.world.graph());
            let click = |sim: &mut Sim, x: f32| {
                let p = heading * x + heading.perp() * side;
                sim.road_click(p.x, p.y, 5., true, false, 90. / 3.6)
            };
            assert!(!click(&mut sim, 240.));
            assert!(click(&mut sim, 560.), "{}", sim.preview_note());
            assert!(!sim.road_drawing());
            let graph = sim.world.graph();
            assert_eq!(ends(graph), before - 4);
            for sign in [1., -1.] {
                let at = |x| {
                    let point = heading * x + heading.perp() * sign * 9.;
                    graph
                        .live_nodes()
                        .find(|&n| graph.node(n).pos.distance(point) < 0.01)
                        .unwrap()
                };
                let route = sim::route::shortest_route(
                    graph,
                    at(400. - 640. * sign),
                    at(400. + 640. * sign),
                    |e| graph.free_flow_time(e),
                )
                .unwrap();
                assert!(
                    route
                        .iter()
                        .any(|&e| graph.edge(e).speed_limit == 90. / 3.6)
                );
            }
        }
    }
}

#[test]
fn a_bend_and_a_bridge_carry_on_from_both_ends() {
    for mode in [0, 1] {
        let mut sim = highway(2);
        sim.set_road_curve_mode(mode);
        let click = |sim: &mut Sim, x, y| sim.road_click(x, y, 5., true, false, 120. / 3.6);
        click(&mut sim, 0., 0.);
        assert!(click(&mut sim, 200., 0.));
        assert!(click(&mut sim, 300., 100.), "{}", sim.preview_note());
        sim.set_road_level(1);
        assert!(click(&mut sim, 300., 260.), "{}", sim.preview_note());
        let graph = sim.world.graph();
        let ends: Vec<_> = graph
            .live_nodes()
            .filter(|&n| graph.segments_at(n).len() == 1)
            .collect();
        assert_eq!(ends.len(), 4);
        assert_eq!(
            ends.iter().filter(|&&n| graph.node(n).level == 1).count(),
            2
        );
    }
}

#[test]
fn no_half_highway_when_the_return_road_is_blocked() {
    let mut sim = highway(2);
    sim.set_highway_pair(false);
    let click = |sim: &mut Sim, x, y| sim.road_click(x, y, 4., true, true, 90. / 3.6);
    click(&mut sim, 50., -9.);
    assert!(click(&mut sim, 150., -9.));
    sim.set_highway_pair(true);
    assert!(!sim.road_drawing());
    let money = sim.budget();
    click(&mut sim, 0., 0.);
    assert!(!click(&mut sim, 200., 0.));
    assert!(!sim.preview_buildable());
    assert_eq!(sim.world.graph().live_segments().count(), 1);
    assert_eq!(sim.budget(), money);
    assert!(sim.undo());
    assert_eq!(sim.world.graph().live_segments().count(), 0);
}

#[test]
fn clicking_the_same_highway_end_twice_never_builds_a_road() {
    let mut sim = highway(2);
    for angle in [0., 0.6, 1.57, 2.4, 3.1_f32, 4.7] {
        let p = Vec2::from_angle(angle) * 200.;
        sim.road_click(0., 0., 5., true, false, 25.);
        assert!(sim.road_click(p.x, p.y, 5., true, false, 25.));
        assert!(!sim.road_click(p.x, p.y, 5., true, false, 25.), "{angle}");
        assert_eq!(sim.world.graph().live_segments().count(), 2);
        sim.undo();
        sim.road_stop();
    }
}

const MOTORWAY: f32 = 120. / 3.6;

fn eastbound() -> Sim {
    let mut sim = highway(2);
    sim.set_highway_pair(false);
    sim.road_click(-350., 0., 4., false, true, MOTORWAY);
    assert!(sim.road_click(350., 0., 4., false, true, MOTORWAY));
    sim.road_stop();
    sim
}

fn refused(sim: &mut Sim, x: f32, y: f32, speed: f32) {
    let money = sim.budget();
    let roads = sim.roads();
    sim.road_preview(x, y, 4., false, true, speed);
    assert!(!sim.preview_buildable(), "{}", sim.preview_note());
    let note = sim.preview_note();
    assert!(note.to_lowercase().contains("motorway"), "{note}");
    assert!(!sim.road_click(x, y, 4., false, true, speed));
    assert_eq!(sim.preview_note(), note);
    assert_eq!(sim.budget(), money);
    assert_eq!(sim.roads(), roads);
}

#[test]
fn motorway_crossings_need_another_level_in_either_build_order() {
    for pair in [false, true] {
        let mut sim = highway(2);
        sim.set_highway_pair(false);
        sim.set_road_lanes(1, 1);
        sim.road_click(0., -150., 4., false, true, 14.);
        assert!(sim.road_click(0., 150., 4., false, true, 14.));
        sim.road_stop();
        sim.set_road_lanes(2, 0);
        sim.set_highway_pair(pair);
        sim.road_click(-200., 0., 4., false, true, MOTORWAY);
        refused(&mut sim, 200., 0., MOTORWAY);
        sim.road_stop();
        sim.set_road_level(1);
        sim.road_click(-200., 0., 4., false, true, MOTORWAY);
        assert!(sim.road_click(200., 0., 4., false, true, MOTORWAY));
        assert!(sim.undo());
        assert_eq!(sim.world.graph().live_segments().count(), 1);
    }
    let mut sim = eastbound();
    sim.set_road_lanes(1, 1);
    sim.road_click(0., -150., 4., false, true, 14.);
    refused(&mut sim, 0., 150., 14.);
    assert!(sim.undo());
    assert_eq!(sim.world.graph().live_segments().count(), 0);
}

#[test]
fn motorway_access_must_run_one_way_with_the_traffic() {
    for (back, start, end) in [
        (1, (350., 0.), (500., 0.)),
        (1, (0., 100.), (0., 0.)),
        (0, (0., 100.), (0., 0.)),
        // Both directions are within 30 degrees of straight on, but cross.
        (0, (-200., -90.), (200., 90.)),
        (0, (500., 0.), (350., 0.)),
        (0, (350., 0.), (350., 150.)),
    ] {
        let mut sim = eastbound();
        sim.set_road_lanes(1, back);
        sim.road_click(start.0, start.1, 4., false, true, 14.);
        refused(&mut sim, end.0, end.1, 14.);
    }
}

#[test]
fn motorway_slips_merge_and_split_with_or_without_a_lane() {
    for lane in [true, false] {
        for flipped in [true, false] {
            let mut sim = eastbound();
            sim.set_road_lanes(1, 0);
            sim.set_road_flipped(flipped);
            sim.set_slip_lane(lane);
            sim.road_click(0., 1., 5., true, false, 14.);
            let x = if flipped { -120. } else { 120. };
            assert!(
                sim.road_click(x, 50., 5., true, false, 14.),
                "{}",
                sim.preview_note()
            );
            let graph = sim.world.graph();
            assert!(graph.live_nodes().any(|n| sim::junction::is_fork(graph, n)));
            assert!(sim.undo());
            assert_eq!(sim.world.graph().live_segments().count(), 1);
        }
    }
}

#[test]
fn motorway_layouts_refuse_street_junctions_before_charging() {
    let mut sim = eastbound();
    let money = sim.budget();
    assert!(sim.roundabout_preview(0., 0., 4., 1).contains("motorway"));
    assert!(!sim.roundabout_build(0., 0., 4., 1));
    for shape in [0, 1] {
        assert!(
            sim.turn_lanes_preview(0., 0., 4., shape)
                .contains("motorway")
        );
        assert!(!sim.turn_lanes_build(0., 0., 4., shape));
    }
    sim.set_road_lanes(1, 1);
    sim.grid_preview(-100., -90., 100., 90., 60., 4., false, 14.);
    assert!(!sim.preview_buildable());
    assert!(
        sim.preview_note().contains("motorway"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.grid_build(-100., -90., 100., 90., 60., 4., false, 14.));
    sim.set_road_lanes(2, 0);
    sim.grid_axis_preview(0., 150., 200., 150., 200., 300., 60., 4., false, MOTORWAY);
    assert!(!sim.preview_buildable());
    assert!(
        sim.preview_note().contains("motorway"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.grid_axis_build(0., 150., 200., 150., 200., 300., 60., 4., false, MOTORWAY));
    assert_eq!(sim.budget(), money);
    assert_eq!(sim.world.graph().live_segments().count(), 1);
}

#[test]
fn motorway_upgrades_check_both_ends_after_the_whole_drag() {
    let mut sim = eastbound();
    assert!(!sim.road_click(350., 0., 4., false, true, 25.));
    assert!(sim.road_click(500., 0., 4., false, true, 25.));
    sim.road_stop();
    for (back, speed) in [(1, 14.), (0, 25.)] {
        sim.set_road_lanes(if back == 1 { 1 } else { 2 }, back);
        // A click with the same one-way type would reverse just this piece.
        assert!(!sim.upgrade_build(&[420., 0.], 4., speed));
        assert!(
            sim.preview_note().contains("motorway"),
            "{}",
            sim.preview_note()
        );
    }
    assert!(sim.upgrade_build(&[400., 0., 450., 0.], 4., MOTORWAY));
    assert!(sim.undo());
    let bent = sim::reshape::plan(
        &sim.world,
        &sim.town,
        Vec2::new(420., 0.),
        Vec2::new(420., 50.),
        4.,
    )
    .unwrap();
    assert!(bent.problem.is_some_and(|why| why.contains("motorway")));
}

#[test]
fn motorway_conversion_keeps_a_crossroads_out_of_the_whole_drag() {
    let mut sim = highway(2);
    sim.set_highway_pair(false);
    sim.set_road_lanes(1, 1);
    for (x, y) in [(200., 0.), (0., 200.)] {
        sim.road_click(-x, -y, 4., false, true, 14.);
        assert!(sim.road_click(x, y, 4., false, true, 14.));
        sim.road_stop();
    }
    let roads = sim.roads();
    sim.set_road_lanes(2, 0);
    let path = [-150., 0., 150., 0.];
    sim.upgrade_preview(&path, 4., MOTORWAY);
    assert!(!sim.preview_buildable());
    assert!(
        sim.preview_note().contains("motorway"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.upgrade_build(&path, 4., MOTORWAY));
    assert_eq!(sim.roads(), roads);
    assert!(sim.upgrade_build(&path, 4., 25.));
}

#[test]
fn an_old_motorway_junction_can_load_and_be_left_alone() {
    let mut graph = Graph::new();
    let west = graph.add_node(-200., 0.);
    let at = graph.add_node(0., 0.);
    let east = graph.add_node(200., 0.);
    let south = graph.add_node(0., 200.);
    graph.add_edge(west, at, MOTORWAY);
    graph.add_edge(at, east, MOTORWAY);
    graph.add_road(at, south, 14.);
    let original = Sim::with(World::new(graph), Town::new());
    let mut sim = Sim::load(&original.save()).unwrap();
    assert_eq!(sim.roads(), original.roads());
    sim.road_click(0., 300., 4., false, true, 14.);
    assert!(sim.road_click(200., 300., 4., false, true, 14.));
    assert!(sim.undo());
    assert_eq!(sim.roads(), original.roads());
}

#[test]
fn motorway_short_turns_and_parallel_roads_obey_the_chosen_speed() {
    let mut sim = highway(2);
    sim.set_highway_pair(false);
    sim.set_road_lanes(1, 1);
    sim.road_click(-200., 0., 4., false, true, 14.);
    assert!(sim.road_click(200., 0., 4., false, true, 14.));
    sim.road_stop();
    sim.set_road_lanes(2, 0);
    sim.set_road_curve_mode(0);
    sim.road_click(-300., -200., 4., false, true, MOTORWAY);
    assert!(sim.road_click(-250., -200., 4., false, true, MOTORWAY));
    sim.road_preview(0., 100., 4., true, false, MOTORWAY);
    assert!(
        sim.preview_note().contains("motorway"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.road_click(0., 100., 4., true, false, MOTORWAY));
    sim.road_stop();
    assert!(sim.undo());

    // A parallel to the street would cross this short road.
    sim.set_road_lanes(1, 1);
    sim.road_click(0., 30., 4., false, true, 14.);
    assert!(sim.road_click(0., 150., 4., false, true, 14.));
    sim.road_stop();
    sim.set_road_lanes(2, 0);
    sim.parallel_preview(-100., 5., 80., MOTORWAY);
    assert!(
        sim.preview_note().contains("motorway"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.parallel_build(-100., 5., 80., MOTORWAY));
    assert!(sim.parallel_build(-100., 5., 80., 25.));
}

#[test]
fn a_short_drag_on_a_divided_highway_keeps_the_start() {
    let mut sim = highway(2);
    sim.road_click(0., 0., 5., true, false, 25.);
    assert!(!sim.road_click(0.25, 0., 5., true, false, 25.));
    assert!(sim.preview_too_short(), "{}", sim.preview_note());
    assert!(sim.road_drawing());
    assert!(sim.road_click(200., 0., 5., true, false, 25.));
}

#[test]
fn guided_ramps_require_a_lane_at_the_chosen_kerb_and_explicit_confirmation() {
    for entering in [false, true] {
        let mut sim = eastbound();
        let before = sim.roads();
        let (road, _, points) = sim.ramp_kerbs().next().unwrap();
        assert!(sim.ramp_available(road));
        assert!(!sim.ramp_available(u32::MAX));
        let y = points[1];
        let x = if entering { -120. } else { 120. };
        for (u, v, why) in [(0., y, "Too short"), (x, -48., "right"), (-x, 48., "60°")] {
            assert!(!sim.guided_ramp(road, &[0., y, u, v], 5., entering, true));
            assert!(sim.preview_note().contains(why), "{}", sim.preview_note());
            assert_eq!(sim.roads(), before);
        }
        let line = [0., y, x, y + 48.];
        assert!(!sim.guided_ramp(u32::MAX, &line, 5., entering, true));
        assert_eq!(sim.roads(), before);
        assert!(!sim.guided_ramp(road, &line, 5., entering, false));
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_eq!(sim.roads(), before);
        assert!(sim.guided_ramp(road, &line, 5., entering, true));
        assert_ne!(sim.roads(), before);
        assert!(sim.undo());
        assert_eq!(sim.roads(), before);
    }
}

mod ramps;

#[test]
fn paired_preview_keeps_both_ramp_directions_and_marks_passes() {
    let mut sim = highway(3);
    let speed = 120. / 3.6;
    sim.road_click(450., -150., 5., false, true, speed);
    assert!(sim.road_click(450., 150., 5., false, true, speed));
    sim.road_stop();
    sim.road_click(0., 0., 5., false, true, speed);
    sim.set_road_level(2);
    sim.road_preview(300., 0., 5., false, true, speed);
    assert_eq!(sim.preview_heights(), [0., 2., 2., 0.]);
    assert_eq!(sim.preview_road_styles(), [speed, 0., 0., 0.].repeat(2));
    assert!(sim.road_click(300., 0., 5., false, true, speed));
    sim.road_preview(600., 0., 5., false, true, speed);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert_eq!(sim.preview_heights(), [2.; 4]);
    let marks = sim.preview_marks();
    let (marks, rest) = marks.as_chunks::<3>();
    assert!(rest.is_empty());
    assert_eq!(marks.iter().filter(|m| m[2] == MARK_PASS).count(), 4);
    assert!(!marks.iter().any(|m| m[2] == MARK_CROSSING));
}

#[test]
fn the_middle_deck_can_pass_over_and_under_in_one_preview() {
    let mut sim = highway(2);
    sim.set_free_build(true);
    let speed = 120. / 3.6;
    for (x, level) in [(0., 0), (200., 2)] {
        sim.set_road_level(level);
        sim.road_click(x, -150., 5., false, true, speed);
        assert!(sim.road_click(x, 150., 5., false, true, speed));
        sim.road_stop();
    }
    sim.set_road_level(1);
    sim.road_click(350., 0., 5., false, true, speed);
    sim.road_preview(100., 0., 5., false, true, speed);
    assert_eq!(sim.preview_pass_label(), "Underpass");
    sim.road_preview(-150., 0., 5., false, true, speed);
    assert_eq!(sim.preview_pass_label(), "Overpass · Underpass");
}
