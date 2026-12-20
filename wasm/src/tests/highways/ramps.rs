use super::*;

fn raised_target(x: f32) -> Sim {
    let mut sim = eastbound();
    sim.set_road_lanes(1, 1);
    sim.set_road_level(1);
    sim.road_click(x, 35., 4., false, true, 10.);
    assert!(sim.road_click(x, 240., 4., false, true, 10.));
    sim.road_stop();
    sim.set_road_level(0);
    sim
}

#[test]
fn ramp_target_follows_the_deck_in_both_directions() {
    for entering in [false, true] {
        let x = if entering { -180. } else { 180. };
        let mut sim = raised_target(x);
        let before = sim.roads();
        let (road, _, points) = sim.ramp_kerbs().next().unwrap();
        let line = [0., points[1], x + 2., 105.];
        assert!(!sim.guided_ramp(road, &line, 5., entering, false));
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert_ne!(sim.preview_marks()[if entering { 2 } else { 5 }], 0.);
        sim.road_stop();
        assert_eq!(sim.roads(), before);
        assert!(sim.guided_ramp(road, &line, 5., entering, true));
        let graph = sim.world.graph();
        let at = |x, y| {
            graph
                .live_nodes()
                .find(|&n| graph.node(n).pos.distance(Vec2::new(x, y)) < 0.1)
                .unwrap()
        };
        let street = at(x, 240.);
        let highway = at(if entering { 350. } else { -350. }, 0.);
        let (from, to) = if entering {
            (street, highway)
        } else {
            (highway, street)
        };
        assert!(sim::route::shortest_route(graph, from, to, |e| graph.free_flow_time(e)).is_some());
        assert!(sim.undo());
        assert_eq!(sim.roads(), before);
    }
}

#[test]
fn ramp_target_manual_level() {
    let speed = 50. / 3.6;
    let mut sim = raised_target(180.);
    sim.set_road_lanes(1, 0);
    sim.road_click(0., 3.5, 5., true, false, speed);
    assert!(!sim.road_click(182., 105., 5., true, false, speed));
    assert!(
        sim.preview_note().contains("level 1"),
        "{}",
        sim.preview_note()
    );
    sim.set_road_level(1);
    assert!(
        sim.road_click(182., 105., 5., true, false, speed),
        "{}",
        sim.preview_note()
    );
}

#[test]
fn ramp_target_uses_the_near_carriageway_even_with_a_wide_touch_radius() {
    let speed = 50. / 3.6;
    let mut sim = highway(3);
    sim.road_click(-350., 0., 5., true, false, 25.);
    assert!(sim.road_click(350., 0., 5., true, false, 25.));
    sim.road_stop();
    sim.set_highway_pair(false);
    sim.set_road_lanes(1, 0);
    sim.road_click(0., -9., 18., true, false, speed);
    assert!(!sim.road_click(120., 70., 18., true, false, speed));
    assert!(
        sim.preview_note().contains("outside"),
        "{}",
        sim.preview_note()
    );
    sim.road_stop();
    for side in [1., -1.] {
        for flipped in [false, true] {
            sim.set_road_flipped(flipped);
            sim.road_preview(0., side * 8., 18., true, false, speed);
            assert!(sim.preview_marks()[1] * side > 9.);
            sim.road_click(0., side * 8., 18., true, false, speed);
            let x = if flipped { -120. } else { 120. };
            assert!(
                sim.road_click(x * side, 70. * side, 18., true, false, speed),
                "{}",
                sim.preview_note()
            );
            assert_eq!(
                sim.ramp_kerbs()
                    .filter(|(_, _, p)| p[1] * side < 0.)
                    .count(),
                1
            );
            let graph = sim.world.graph();
            assert!(graph.live_nodes().any(|n| sim::junction::is_fork(graph, n)));
            sim.road_stop();
            assert!(sim.undo());
        }
    }
}

#[test]
fn ramp_target_never_guesses_between_stacked_roads() {
    let mut sim = raised_target(180.);
    sim.road_click(90., 105., 4., false, true, 10.);
    assert!(sim.road_click(260., 105., 4., false, true, 10.));
    sim.road_stop();
    let before = sim.roads();
    let (road, _, points) = sim.ramp_kerbs().next().unwrap();
    assert!(!sim.guided_ramp(road, &[0., points[1], 180., 105.], 5., false, true));
    assert!(
        sim.preview_note().contains("levels"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.roads(), before);
    assert!(
        sim.guided_ramp(road, &[0., points[1], 180., 80.], 5., false, true),
        "{}",
        sim.preview_note()
    );
}

#[test]
fn ramp_target_allows_a_clear_underpass() {
    let speed = 50. / 3.6;
    let mut sim = raised_target(180.);
    sim.set_road_lanes(1, 0);
    sim.road_click(0., 3.5, 5., true, false, speed);
    assert!(!sim.road_click(188., 105., 5., true, false, speed));
    assert!(
        sim.preview_note().contains("level 1"),
        "{}",
        sim.preview_note()
    );
    sim.road_preview(255., 125., 5., true, false, speed);
    assert!(
        sim.preview_marks()
            .as_chunks::<3>()
            .0
            .iter()
            .any(|p| p[2] == MARK_PASS)
    );
    assert!(
        sim.road_click(255., 125., 5., true, false, speed),
        "{}",
        sim.preview_note()
    );
}

#[test]
fn ramp_target_allows_a_standalone_one_way_junction() {
    let speed = 50. / 3.6;
    let mut sim = highway(3);
    sim.set_highway_pair(false);
    sim.road_click(-350., 0., 5., true, false, 25.);
    assert!(sim.road_click(350., 0., 5., true, false, 25.));
    sim.road_stop();
    sim.set_road_lanes(1, 0);
    sim.road_click(0., 0., 5., true, true, speed);
    assert!(
        sim.road_click(0., -120., 5., true, true, speed),
        "{}",
        sim.preview_note()
    );
}
