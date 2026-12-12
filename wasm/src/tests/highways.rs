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
    for shape in 0..4 {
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
