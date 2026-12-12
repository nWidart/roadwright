//! Truck spacing under art. 18, measured from bumper to bumper.
use super::*;
use VehicleClass::{Car, Truck, Van};

const TOWN: f32 = 50.0 / 3.6;
const COUNTRY: f32 = 90.0 / 3.6;

fn driver(
    world: &mut World,
    route: &[EdgeId],
    pos: f32,
    speed: f32,
    class: VehicleClass,
) -> Entity {
    let id = put(world, route.to_vec(), pos, speed);
    world.entities.get::<&mut Motion>(id).unwrap().class = class;
    id
}

fn front(world: &World, id: Entity) -> f32 {
    let traffic = world.traffic();
    let vehicle = traffic.get(id);
    world.place(vehicle.route, vehicle.motion).0.x
}

/// Let the second vehicle come to rest behind the first, which has broken down.
fn standing_gap(limit: f32, levels: [i8; 2], first: VehicleClass, second: VehicleClass) -> f32 {
    let mut graph = Graph::new();
    let a = graph.add_node_at_level(0., 0., levels[0]);
    let b = graph.add_node_at_level(500., 0., levels[1]);
    let lane = graph.add_edge(a, b, limit);
    let mut world = World::new(graph);
    let ahead = driver(&mut world, &[lane], 300., 0., first);
    let behind = driver(&mut world, &[lane], 100., 10., second);
    wait_behind(&mut world, ahead, behind)
}

fn wait_behind(world: &mut World, ahead: Entity, behind: Entity) -> f32 {
    let pos = world.entities.get::<&Motion>(ahead).unwrap().pos;
    let rear = front(world, ahead) - world.entities.get::<&Motion>(ahead).unwrap().length();
    for _ in 0..600 {
        let stopped = world.entities.query_one_mut::<&mut Motion>(ahead).unwrap();
        stopped.pos = pos;
        stopped.speed = 0.;
        world.step();
    }
    assert!(world.entities.get::<&Motion>(behind).unwrap().speed < 0.05);
    rear - front(world, behind)
}

#[test]
fn on_a_bridge_trucks_stand_15_m_apart() {
    for levels in [[1, 1], [0, 1], [1, 0]] {
        let gap = standing_gap(TOWN, levels, Truck, Truck);
        assert!((15.0..15.05).contains(&gap), "{levels:?}: {gap} m");
    }
}

#[test]
fn outside_town_trucks_stand_50_m_apart_even_on_bridges() {
    for limit in [COUNTRY, 120. / 3.6] {
        for levels in [[0, 0], [1, 1]] {
            let gap = standing_gap(limit, levels, Truck, Truck);
            assert!((50.0..50.05).contains(&gap), "{limit}, {levels:?}: {gap} m");
        }
    }
}

#[test]
fn trucks_in_town_and_mixed_pairs_keep_the_usual_gap() {
    for (limit, levels, first, second) in [
        (TOWN, [0, 0], Truck, Truck),
        (COUNTRY, [0, 0], Car, Truck),
        (COUNTRY, [0, 0], Truck, Van),
        (TOWN, [1, 1], Truck, Car),
        (TOWN, [1, 1], Van, Truck),
    ] {
        let gap = standing_gap(limit, levels, first, second);
        assert!(
            (gap - IdmParams::default().min_gap).abs() < 0.1,
            "{first:?} then {second:?}: {gap} m"
        );
    }
}

#[test]
fn outside_town_a_truck_keeps_50_m_behind_another_truck() {
    // The pair drives across several short pieces of road with an empty
    // lane or two between them. The front truck sets a steady pace.
    let mut graph = Graph::new();
    let points = [0., 350., 375., 400., 425., 1000.].map(|x| (x, 0.));
    let (_, route) = street(&mut graph, &points, COUNTRY);
    let mut world = World::new(graph);
    let ahead = driver(&mut world, &route, 200., 8., Truck);
    let behind = driver(&mut world, &route, 100., 12., Truck);
    for _ in 0..700 {
        hold(&mut world, ahead, 8.);
        world.step();
        let gap = front(&world, ahead) - Truck.length() - front(&world, behind);
        assert!(gap >= 50., "gap {gap} m at {} s", world.time());
    }
    assert!(front(&world, behind) > 650.);
    assert!((world.entities.get::<&Motion>(behind).unwrap().speed - 8.).abs() < 0.1);
}

#[test]
fn trucks_open_a_gap_before_entering_a_bridge_or_leaving_town() {
    for (limit, level, required) in [(TOWN, 1, 15.), (COUNTRY, 0, 50.)] {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(300., 0.);
        let c = graph.add_node_at_level(1000., 0., level);
        let route = [graph.add_edge(a, b, TOWN), graph.add_edge(b, c, limit)];
        let mut world = World::new(graph);
        let ahead = driver(&mut world, &route, 150., 6., Truck);
        let behind = driver(&mut world, &route, 125., 6., Truck);
        for _ in 0..700 {
            hold(&mut world, ahead, 6.);
            world.step();
            assert!(
                world.hardest_braking() < HARD_BRAKING,
                "braked at {} m/s²",
                world.hardest_braking()
            );
            if edge_of(&world, behind) == Some(route[1]) {
                let gap = front(&world, ahead) - Truck.length() - front(&world, behind);
                assert!(gap >= required, "needed {required} m, left {gap} m");
            }
        }
        assert!(front(&world, behind) > 450.);
    }
}

#[test]
fn a_truck_keeps_back_when_the_next_lane_is_blocked() {
    // The front truck has entered town. The second is still outside it,
    // waiting at a junction it cannot leave.
    let mut graph = Graph::new();
    let [a, b, c] = [0., 300., 600.].map(|x| graph.add_node(x, 0.));
    let entry = graph.add_edge(a, b, COUNTRY);
    let exit = graph.add_edge(b, c, TOWN);
    let mut world = World::new(graph);
    let ahead = driver(&mut world, &[exit], 14., 0., Truck);
    let behind = driver(&mut world, &[entry, exit], 100., 12., Truck);
    let gap = wait_behind(&mut world, ahead, behind);
    // The positions on the two lanes round separately.
    assert!((49.999..50.05).contains(&gap), "left {gap} m");
}

#[test]
fn a_truck_follows_the_van_in_between_at_the_usual_gap() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0., 0.), (300., 0.), (600., 0.)], COUNTRY);
    let mut world = World::new(graph);
    driver(&mut world, &route[1..], 24., 0., Truck);
    driver(&mut world, &route, 290., 0., Van);
    let behind = driver(&mut world, &route, 275., 0., Truck);
    world.step();
    assert!(front(&world, behind) > 275.);
}

#[test]
fn pulling_out_or_moving_over_does_not_cut_into_truck_spacing() {
    for pos in [250., 350.] {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(600., 0.);
        let line = crate::curve::Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        let road = graph.add_segment_with(a, b, line, COUNTRY, Lanes::one_way(2));
        let lanes = graph.segment(road).forward.clone();
        let mut world = World::new(graph);
        driver(&mut world, &lanes[..1], pos, 0., Truck);
        let moving = driver(&mut world, &lanes[1..], 300., 0., Truck);
        world.change_lanes(moving, lanes[0]);
        assert_eq!(
            edge_of(&world, moving),
            Some(lanes[1]),
            "changed into the gap at {pos}"
        );
        assert_eq!(
            world.spawn_at_with(vec![lanes[0]], Some(300.), None, PATIENCE, Truck),
            Err(SpawnError::Blocked)
        );
        assert!(
            world
                .spawn_at_with(vec![lanes[0]], Some(300.), None, PATIENCE, Van)
                .is_ok()
        );
    }
}
