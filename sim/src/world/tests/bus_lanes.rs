use super::*;
use crate::route::{Door, bus_way, way_between};
use crate::upgrade::bus_lanes;

#[test]
fn bus_lane_stroke_follows_the_first_kerb_across_reversed_pieces() {
    let mut graph = Graph::new();
    let [a, b, c] = [0., 100., 200.].map(|x| graph.add_node(x, 0.));
    let (east, west) = straight(&mut graph, a, b, Lanes::two_way(2));
    let (back, onward) = straight(&mut graph, c, b, Lanes::two_way(2));
    let stroke = [Vec2::new(30., 5.), Vec2::new(150., -2.)];
    let edit = bus_lanes(&graph, &stroke, 5.).unwrap();
    assert_eq!(edit.bus_lanes, vec![(east[0], true), (onward[0], true)]);
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    let start = world.budget().money();
    world.edit(|g| {
        g.apply(&edit);
        (edit, ())
    });
    assert_eq!(world.budget().money(), start - 20);
    assert!(!world.graph.bus_only(back[0]) && !world.graph.bus_only(west[0]));
    let undo = bus_lanes(&world.graph, &stroke, 5.).unwrap();
    assert_eq!(undo.bus_lanes, vec![(east[0], false), (onward[0], false)]);
    assert!(world.undo());
    assert_eq!(world.budget().money(), start);
    assert!(!world.graph.bus_only(east[0]));
    assert!(world.redo());
    assert!(world.graph.bus_only(onward[0]));
}

#[test]
fn bus_lane_keeps_a_regular_lane_and_honours_manual_turns() {
    let mut graph = Graph::new();
    let [a, b, c] = [0., 100., 200.].map(|x| graph.add_node(x, 0.));
    let one = graph.add_edge(a, b, 14.);
    let (east, _) = straight(&mut graph, b, c, Lanes::one_way(2));
    assert!(bus_lanes(&graph, &[Vec2::new(25., 0.)], 5.).is_err());
    let edit = bus_lanes(&graph, &[Vec2::new(125., -2.)], 5.).unwrap();
    graph.apply(&edit);
    let from = Door {
        segment: graph.edge(one).segment,
        along: 20.,
    };
    let to = Door {
        segment: graph.edge(east[0]).segment,
        along: 80.,
    };
    let car = || {
        way_between(&graph, from, to, |e| graph.free_flow_time(e))
            .unwrap()
            .0
    };
    assert_eq!(car().edges, vec![one, east[1]]);
    graph.set_connections(b, Some(vec![(one, east[0])]));
    assert!(way_between(&graph, from, to, |e| graph.free_flow_time(e)).is_none());
    assert_eq!(bus_way(&graph, from, to).unwrap().edges, vec![one, east[0]]);
}

#[test]
fn bus_lane_serves_stops_while_freight_turns_from_the_next_lane() {
    let mut graph = Graph::new();
    let [a, b, c] = [0., 130., 260.].map(|x| graph.add_node(x, 0.));
    let d = graph.add_node(130., 120.);
    let (entry, _) = straight(&mut graph, a, b, Lanes::two_way(2));
    let (exit, _) = straight(&mut graph, b, c, Lanes::two_way(2));
    let right = graph.add_edge(b, d, 14.);
    let edit = bus_lanes(&graph, &[Vec2::new(25., 5.), Vec2::new(180., 5.)], 6.).unwrap();
    graph.apply(&edit);
    assert!(graph.turn(entry[1], right).is_some());
    let mut world = World::new(graph);
    let bus = world
        .spawn_at_with(
            vec![entry[0], exit[0]],
            Some(20.),
            Some(90.),
            0.,
            VehicleClass::Bus,
        )
        .unwrap();
    let truck = world
        .spawn_at_with(vec![entry[0], right], None, None, 0., VehicleClass::Truck)
        .unwrap();
    let mut reached = false;
    for _ in 0..800 {
        if let Ok(route) = world.entities.get::<&Route>(truck) {
            assert_ne!(route.edge(), entry[0]);
        }
        if let Ok(route) = world.entities.get::<&Route>(bus) {
            assert!(world.graph.bus_only(route.edge()));
            reached |= route.edge() == exit[0];
        }
        world.step();
    }
    assert!(reached);
    assert_eq!(world.vehicle_count(), 0);
}

#[test]
fn bus_lane_converts_a_v20_street_with_a_live_fleet_and_round_trips() {
    use crate::save::{load, save};
    // Saved at 0acb62e after buying two buses and running 50 steps.
    let (mut world, mut town) =
        load(include_bytes!("../../../tests/fixtures/bus-v20.bin")).unwrap();
    let fleet = town.bus_finances(&world);
    assert_eq!(fleet["owned"], 2);
    assert_eq!(world.budget().money(), 1397);
    assert_eq!(world.vehicle_count(), 1);
    let id = world.graph.live_segments().next().unwrap();
    assert_eq!(world.graph.segment(id).lanes().bus, [false, false]);
    let edit = bus_lanes(&world.graph, &[Vec2::new(120., 5.)], 6.).unwrap();
    world.edit(|graph| {
        graph.apply(&edit);
        (edit, ())
    });
    town.sync_roads(&mut world);
    let bytes = save(&world, &town);
    assert_eq!(bytes[0] as u32, crate::save::VERSION);
    let (mut loaded, mut other) = load(&bytes).unwrap();
    assert_eq!(loaded.graph.segment(id).lanes().bus, [true, false]);
    assert_eq!(other.bus_finances(&loaded)["owned"], 2);
    assert_eq!(loaded.budget().money(), 1367);
    for _ in 0..400 {
        town.step(&mut world);
        other.step(&mut loaded);
    }
    assert_eq!(save(&world, &town), save(&loaded, &other));
}

#[test]
fn bus_lane_catches_short_segments_in_a_fast_stroke_and_backtracks() {
    let mut graph = Graph::new();
    let [a, b, c, d] = [0., 100., 140., 240.].map(|x| graph.add_node(x, 0.));
    let (first, _) = straight(&mut graph, a, b, Lanes::two_way(2));
    let (middle, _) = straight(&mut graph, b, c, Lanes::two_way(2));
    let (last, _) = straight(&mut graph, c, d, Lanes::two_way(2));
    let stroke = [30., 195., 120.].map(|x| Vec2::new(x, 5.));
    let edit = bus_lanes(&graph, &stroke[..2], 4.).unwrap();
    assert_eq!(
        edit.bus_lanes,
        vec![(first[0], true), (middle[0], true), (last[0], true)]
    );
    let edit = bus_lanes(&graph, &stroke, 4.).unwrap();
    assert_eq!(edit.bus_lanes, vec![(first[0], true), (middle[0], true)]);
}

#[test]
fn bus_lane_enters_from_mixed_traffic_and_drivers_keep_to_their_own_exit() {
    let mut graph = Graph::new();
    let [a, b, c, d] = [0., 100., 240., 340.].map(|x| graph.add_node(x, 0.));
    let first = graph.add_edge(a, b, 14.);
    let (middle, _) = straight(&mut graph, b, c, Lanes::one_way(2));
    let last = graph.add_edge(c, d, 14.);
    let mut world = World::new(graph);
    let route = vec![first, middle[0], last];
    let car = world.spawn(route.clone()).unwrap();
    let edit = bus_lanes(world.graph(), &[Vec2::new(175., 2.)], 5.).unwrap();
    world.edit(|graph| {
        graph.apply(&edit);
        (edit, ())
    });
    assert_eq!(
        world.entities.get::<&Route>(car).unwrap().next(),
        Some(middle[1])
    );
    for _ in 0..60 {
        world.step();
    }
    let bus = world
        .spawn_at_with(route, None, None, 0., VehicleClass::Bus)
        .unwrap();
    let mut saw_bus = false;
    for _ in 0..800 {
        if let Ok(route) = world.entities.get::<&Route>(car) {
            assert_ne!(route.edge(), middle[0]);
        }
        if let Ok(route) = world.entities.get::<&Route>(bus) {
            saw_bus |= route.edge() == middle[0];
        }
        world.step();
    }
    assert!(saw_bus);
    assert_eq!(world.vehicle_count(), 0);
}

#[test]
fn bus_lane_tips_a_close_choice_of_routes_for_buses_only() {
    let mut graph = Graph::new();
    let [a, b, c, d] = [-100., 0., 200., 300.].map(|x| graph.add_node(x, 0.));
    let entry = graph.add_edge(a, b, 14.);
    let exit = graph.add_edge(c, d, 14.);
    let direct = graph.add_edge(b, c, 14.);
    let bend = graph.add_node(100., 36.);
    let (one, _) = straight(&mut graph, b, bend, Lanes::one_way(2));
    let (two, _) = straight(&mut graph, bend, c, Lanes::one_way(2));
    let from = Door {
        segment: graph.edge(entry).segment,
        along: 30.,
    };
    let to = Door {
        segment: graph.edge(exit).segment,
        along: 70.,
    };
    let bus = |g: &Graph| bus_way(g, from, to).unwrap().edges;
    assert_eq!(bus(&graph), [entry, direct, exit]);
    let edit = bus_lanes(
        &graph,
        &[
            Vec2::new(50., 18.),
            Vec2::new(100., 36.),
            Vec2::new(150., 18.),
        ],
        5.,
    )
    .unwrap();
    graph.apply(&edit);
    assert_eq!(bus(&graph), [entry, one[0], two[0], exit]);
    let car = way_between(&graph, from, to, |id| graph.free_flow_time(id))
        .unwrap()
        .0;
    assert_eq!(car.edges, [entry, direct, exit]);
    graph.revert(&edit);
    assert_eq!(bus(&graph), car.edges);
}

#[test]
fn bus_lane_picks_the_visible_deck_over_another_street() {
    let mut graph = Graph::new();
    let [a, b] = [-90., 90.].map(|y| graph.add_node(0., y));
    straight(&mut graph, a, b, Lanes::two_way(2));
    let [c, d] = [-90., 90.].map(|x| graph.add_node_at_level(x, 0., 1));
    let (deck, _) = straight(&mut graph, c, d, Lanes::two_way(2));
    let edit = bus_lanes(&graph, &[Vec2::new(0., 5.)], 6.).unwrap();
    assert_eq!(edit.bus_lanes, [(deck[0], true)]);
}

#[test]
fn bus_lane_does_not_change_the_exit_halfway_through_a_turn() {
    let mut graph = Graph::new();
    let [a, b] = [-100., 0.].map(|x| graph.add_node(x, 0.));
    let c = graph.add_node(0., 140.);
    let entry = graph.add_edge(a, b, 14.);
    let (exit, _) = straight(&mut graph, b, c, Lanes::one_way(2));
    let mut world = World::new(graph);
    let id = world.spawn(vec![entry, exit[0]]).unwrap();
    let mut crossed = false;
    for _ in 0..400 {
        world.step();
        if world.entities.get::<&Motion>(id).unwrap().pos > world.graph.edge(entry).lane_end() {
            crossed = true;
            break;
        }
    }
    assert!(crossed);
    let next = |w: &World| w.entities.get::<&Route>(id).unwrap().next();
    assert_eq!(next(&world), Some(exit[0]));
    let edit = bus_lanes(&world.graph, &[Vec2::new(0., 60.)], 6.).unwrap();
    world.edit(|graph| {
        graph.apply(&edit);
        (edit, ())
    });
    assert_eq!(next(&world), Some(exit[0]));
    let mut merged = false;
    for _ in 0..400 {
        world.step();
        if let Ok(route) = world.entities.get::<&Route>(id) {
            merged |= route.edge() == exit[1];
        }
    }
    assert!(merged);
    assert_eq!(world.vehicle_count(), 0);
}

#[test]
fn added_bus_lane_carries_buses_between_two_mixed_stretches() {
    use crate::upgrade::{build_add_lane, plan_lane};
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(360., 0.);
    graph.add_road(a, b, 14.);
    let mut world = World::new(graph);
    let plan = plan_lane(
        &world.graph,
        &crate::town::Town::new(),
        Vec2::new(90., 4.),
        Vec2::new(250., 4.),
        6.,
        true,
    )
    .unwrap();
    assert!(build_add_lane(&mut world, &plan));
    let door = |x, along| Door {
        segment: world.graph.nearest_segment(Vec2::new(x, 0.), 2.).unwrap().0,
        along,
    };
    let way = bus_way(&world.graph, door(10., 10.), door(310., 60.)).unwrap();
    let lane = way.edges[1];
    assert!(world.graph.bus_only(lane));
    let id = world.spawn_way_with(way, 0., VehicleClass::Bus).unwrap();
    let mut used = false;
    let mut left = false;
    for _ in 0..800 {
        world.step();
        if let Ok(route) = world.entities.get::<&Route>(id) {
            used |= route.edge() == lane;
            left |= used && route.leg == 2;
        }
    }
    assert!(used && left);
    assert_eq!(world.vehicle_count(), 0);
}
