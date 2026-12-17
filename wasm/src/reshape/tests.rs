use crate::Sim;
use glam::Vec2;
use sim::controls::Sign;
use sim::curve::Bezier;
use sim::graph::{Graph, Lanes};
use sim::route::way_between;
use sim::town::{Building, Model, Town};
use sim::vehicle::Route;
use sim::world::World;

fn street() -> Sim {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(300., 0.);
    graph.add_road(a, b, 10.);
    Sim::game(World::new(graph), Town::new())
}

#[test]
fn occupied_bend_keeps_the_same_doors_and_live_trip_through_history_and_reload() {
    let mut sim = street();
    let [home, work] = [60., 210.].map(|x| {
        let graph = sim.world.graph();
        let site = sim
            .town
            .site_near(graph, Vec2::new(x, 15.), Model::SmallResidential)
            .unwrap();
        sim.town.place(graph, site).unwrap()
    });
    sim.town.end_stroke();
    let doors =
        |sim: &Sim| [home, work].map(|id| sim.town.entities().get::<&Building>(id).unwrap().door);
    let [from, to] = doors(&sim);
    let graph = sim.world.graph();
    let way = way_between(graph, from, to, |lane| graph.free_flow_time(lane))
        .unwrap()
        .0;
    let car = sim.world.spawn_way(way, 0.).unwrap();
    let check = |sim: &Sim| {
        let graph = sim.world.graph();
        let route = sim.world.entities().get::<&Route>(car).unwrap();
        assert_eq!(route.stop, Some(doors(sim)[1].on(graph, route.edge())));
        for id in [home, work] {
            let b = sim.town.entities().get::<&Building>(id).unwrap();
            assert_eq!(b.door.segment, from.segment);
            assert!(
                (graph.segment(b.door.segment).centre.nearest(b.pos).0 - b.door.along).abs() < 0.01
            );
        }
    };
    let before = sim.save();
    sim.reshape_preview(150., 0., 150., -7., 4.);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    let ghost = sim.preview_lines();
    assert_eq!(sim.preview_line_kinds(), [sim.road_width(0), 0.]);
    assert_eq!(sim.save(), before);
    assert!(sim.reshape_build(150., 0., 150., -7., 4.));
    assert_eq!(sim.road_line(0), ghost[1..]);
    check(&sim);
    let bent = doors(&sim);
    assert_ne!(bent, [from, to]);
    assert!(sim.undo());
    assert_eq!(doors(&sim), [from, to]);
    check(&sim);
    assert!(sim.redo());
    assert_eq!(doors(&sim), bent);
    let mut loaded = Sim::load(&sim.save()).unwrap();
    check(&loaded);
    for _ in 0..600 {
        loaded.step();
        if loaded.world.arrivals().iter().any(|a| a.vehicle == car) {
            return;
        }
    }
    panic!("the car never arrived");
}

#[test]
fn occupied_road_refuses_a_lost_door_and_a_collision_without_an_edit() {
    let mut sim = street();
    assert!(sim.build_place(150., 15., 0));
    sim.build_end();
    for (y, reason) in [(-35., "driveway"), (15., "buildings")] {
        let before = sim.save();
        sim.reshape_preview(150., 0., 150., y, 4.);
        assert!(!sim.preview_buildable());
        assert!(
            sim.preview_note().contains(reason),
            "{}",
            sim.preview_note()
        );
        assert!(!sim.reshape_build(150., 0., 150., y, 4.));
        assert_eq!(sim.save(), before);
    }
    assert!(sim.undo() && !sim.can_undo());
}

#[test]
fn move_keeps_lane_links_signs_priority_and_hand_set_phases() {
    let mut graph = Graph::new();
    let node = graph.add_node(0., 0.);
    let [west, east, north] = [(-200., 0.), (200., 0.), (0., -200.)].map(|(x, y)| {
        let other = graph.add_node(x, y);
        graph.add_segment_with(
            other,
            node,
            Bezier::straight(Vec2::new(x, y), Vec2::ZERO),
            10.,
            Lanes::two_way(2),
        )
    });
    let entry = graph.segment(west).forward[0];
    let exit = graph.segment(east).backward[0];
    let mut world = World::new(graph);
    assert!(world.connect(entry, exit, false));
    world.controls_mut().set_priority(west, Some(true));
    world.controls_mut().set_sign(node, north, Some(Sign::Stop));
    world.controls_mut().set_lights(node, true, 0.);
    world.move_phase(node, 0, 1);
    world.set_phase_green(node, 0, 31.);
    let setup = world.junction_setup(node);
    let mut sim = Sim::game(world, Town::new());
    let links = sim.junction_links(node.0);
    let check = |sim: &Sim| {
        let world = &sim.world;
        assert_eq!(setup, world.junction_setup(node));
        assert_eq!(links, sim.junction_links(node.0));
        assert!(world.graph().turn(entry, exit).is_none());
        assert_eq!(world.controls().priority_mark(west), Some(true));
        assert!(world.controls().phases_by_hand(world.graph(), node));
        assert_eq!(world.controls().phases(world.graph(), node)[0].green, 31.);
    };
    let money = sim.budget();
    sim.reshape_preview(0., 0., 12., 15., 4.);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    let cost = sim.preview_cost();
    assert!(cost > 0);
    assert!(sim.reshape_build(0., 0., 12., 15., 4.));
    assert_eq!(sim.budget(), money - cost);
    check(&sim);
    assert!(sim.undo() && !sim.can_undo());
    assert_eq!(sim.budget(), money);
    check(&sim);
    assert!(sim.redo());
    assert_eq!(sim.budget(), money - cost);
    let mut copy = Sim::load(&sim.save()).unwrap();
    check(&copy);
    copy.set_lights(node.0, false);
    assert_eq!(copy.sign_at(node.0, north.0), 2);
}

#[test]
fn unaffordable_move_preserves_redo() {
    let mut sim = street();
    assert!(sim.reshape_build(150., 0., 150., 50., 4.));
    assert!(sim.undo());
    sim.add_budget(-sim.budget());
    let before = sim.save();
    sim.reshape_preview(150., 0., 150., 40., 4.);
    assert!(!sim.preview_buildable() && sim.preview_cost() > 0);
    assert!(!sim.reshape_build(150., 0., 150., 40., 4.));
    assert_eq!(sim.save(), before);
    assert!(sim.can_redo() && !sim.can_undo());
}

#[test]
fn undo_cannot_run_over_a_home_that_grew_after_the_bend() {
    let mut sim = street();
    assert!(sim.reshape_build(150., 0., 150., -15., 4.));
    let graph = sim.world.graph();
    let site = sim
        .town
        .site_near(graph, Vec2::new(150., 0.), Model::SmallResidential)
        .unwrap();
    sim.town.place(graph, site).unwrap();
    let before = sim.save();
    assert!(!sim.undo());
    assert!(sim.build_note().contains("buildings"));
    assert_eq!(before, sim.save());
    assert!(sim.can_undo() && !sim.can_redo());
}

#[test]
fn timed_green_follows_both_arms_but_cannot_be_split() {
    let mut graph = Graph::new();
    let node = graph.add_node(0., 0.);
    for (x, y) in [(-200., 0.), (200., 0.), (0., -200.)] {
        let other = graph.add_node(x, y);
        graph.add_road(other, node, 10.);
    }
    let mut sim = Sim::game(World::new(graph), Town::new());
    sim.set_lights(node.0, true);
    sim.set_phase_green(node.0, 0, 31.);
    let original = sim.world.junction_setup(node);
    let before = sim.save();
    sim.reshape_preview(0., 0., 0., 85., 4.);
    assert!(
        sim.preview_note().contains("timed green"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.reshape_build(0., 0., 0., 85., 4.));
    assert_eq!(before, sim.save());
    let phase = |s: &Sim| {
        s.world
            .controls()
            .phases(s.world.graph(), node)
            .into_iter()
            .find(|p| p.green == 31.)
            .unwrap()
    };
    let was = phase(&sim);
    assert!(sim.reshape_build(0., 0., 0., 15., 4.));
    let now = phase(&sim);
    assert_ne!(was.key, now.key);
    assert_eq!(was.roads.len(), 2);
    assert_eq!(now.roads, [was.roads[1], was.roads[0]]);
    assert!(sim.undo());
    assert_eq!(sim.world.junction_setup(node), original);
    assert!(sim.redo());
    assert_eq!(phase(&Sim::load(&sim.save()).unwrap()).key, now.key);
}

#[test]
fn do_not_pick_between_two_equally_near_roads() {
    let mut graph = Graph::new();
    for y in [0., 35.] {
        let a = graph.add_node(0., y);
        let b = graph.add_node(300., y);
        graph.add_road(a, b, 10.);
    }
    let mut sim = Sim::game(World::new(graph), Town::new());
    assert!(sim.build_place(150., 16., 0));
    sim.build_end();
    let before = sim.save();
    assert!(!sim.reshape_build(150., 0., 150., -3., 4.));
    assert!(
        sim.preview_note().contains("Another road"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.save(), before);
}

#[test]
fn do_not_cut_the_only_one_way_trip_between_opposite_doors() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(300., 0.);
    graph.add_edge(a, b, 10.);
    let mut sim = Sim::game(World::new(graph), Town::new());
    for (x, y) in [(150., 15.), (151., -15.)] {
        assert!(sim.build_place(x, y, 0));
        sim.build_end();
    }
    let before = sim.save();
    assert!(!sim.reshape_build(300., 0., 300., 3., 4.));
    assert!(
        sim.preview_note().contains("route"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.save(), before);
}

#[test]
fn shortening_a_busy_street_cannot_squeeze_cars_together() {
    use sim::graph::EdgeId;
    use sim::route::Way;
    let mut sim = street();
    for start in [110., 100.] {
        sim.world
            .spawn_way(
                Way {
                    edges: vec![EdgeId(0)],
                    start,
                    stop: 250.,
                },
                0.,
            )
            .unwrap();
    }
    let before = sim.save();
    assert!(!sim.reshape_build(300., 0., 60., 0., 4.));
    assert!(
        sim.preview_note().contains("traffic"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.save(), before);
}

#[test]
fn bending_an_arm_keeps_the_far_ends_arrows_or_refuses_the_edit() {
    use sim::lanes::Arrows;
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(200., 0.);
    let c = graph.add_node(400., 0.);
    let (entry, _) = graph.add_road(a, b, 10.);
    let (exit, _) = graph.add_road(b, c, 10.);
    let mut sim = Sim::game(World::new(graph), Town::new());
    sim.world.set_arrows(entry, Some(Arrows::AHEAD));
    sim.reshape_preview(100., 0., 100., 55., 4.);
    assert!(
        sim.preview_note().contains("arrows"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.reshape_build(100., 0., 100., 55., 4.));
    assert!(sim.reshape_build(100., 0., 100., 4., 4.));
    let graph = sim.world.graph();
    assert_eq!(graph.arrows_set(entry), Some(Arrows::AHEAD));
    assert!(graph.turn(entry, exit).is_some());
}

#[test]
fn a_new_bend_must_not_steal_another_roads_driveway() {
    let mut graph = Graph::new();
    for y in [0., 35.] {
        let a = graph.add_node(0., y);
        let b = graph.add_node(300., y);
        graph.add_road(a, b, 10.);
    }
    let mut sim = Sim::game(World::new(graph), Town::new());
    assert!(sim.build_place(150., 16., 0));
    sim.build_end();
    let before = sim.save();
    assert!(!sim.reshape_build(150., 35., 150., 31., 4.));
    assert!(
        sim.preview_note().contains("Another road"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.save(), before);
}

#[test]
fn a_stop_shared_by_two_doors_needs_a_known_destination_when_they_separate() {
    use sim::graph::EdgeId;
    use sim::route::Way;
    let mut sim = street();
    for y in [15., -15.] {
        assert!(sim.build_place(150., y, 0));
        sim.build_end();
    }
    let way = Way {
        edges: vec![EdgeId(0)],
        start: 50.,
        stop: 150.,
    };
    sim.world.spawn_way(way, 0.).unwrap();
    let before = sim.save();
    assert!(!sim.reshape_build(300., 0., 300., 3., 4.));
    assert!(
        sim.preview_note().contains("destination"),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.save(), before);
}

#[test]
fn reshape_ghost_uses_the_existing_road_for_sidewalks() {
    for (speed, sidewalk) in [(30., 1), (50., 0)] {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(300., 0.);
        let line = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, line, speed / 3.6, Lanes::one_way(1));
        let mut sim = Sim::game(World::new(graph), Town::new());
        sim.reshape_preview(150., 0., 150., -7., 4.);
        assert_eq!(sim.preview_sidewalks(), [sidewalk]);
    }
}

#[test]
fn picking_a_bridge_explains_the_ground_only_tools_before_a_drag() {
    let mut graph = Graph::new();
    let a = graph.add_node_at_level(0., 0., 1);
    let b = graph.add_node_at_level(100., 0., 1);
    graph.add_road(a, b, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    sim.road_preview(100., 0., 5., true, false, 10.);
    assert_eq!(sim.preview_start_level(), 1);
    assert!(sim.reshape_pick(50., 0., 5.).is_empty());
    assert!(sim.preview_note().contains("ground"));
    sim.parallel_preview(50., 10., 40., 10.);
    assert!(sim.preview_note().contains("ground"));
    let mut sim = street();
    assert_eq!(sim.reshape_pick(150., 0., 5.), [150., 0., 0., 0.]);
}
