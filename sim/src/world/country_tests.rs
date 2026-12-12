//! Traffic on roads outside a built-up area, where drivers keep right and
//! pass only on the left, against the same traffic in town, where they may
//! use any lane.

use super::tests::{edge_of, put, run_for};
use super::*;
use crate::curve::Bezier;
use crate::graph::Lanes;
use crate::vehicle::VehicleClass;

const MOTORWAY: f32 = 120.0 / 3.6;
const COUNTRY: f32 = 90.0 / 3.6;
const TOWN: f32 = 50.0 / 3.6;

/// The eastbound lanes of a straight road, from the kerb out.
fn eastbound(
    graph: &mut Graph,
    west: NodeId,
    east: NodeId,
    lanes: Lanes,
    speed: f32,
) -> Vec<EdgeId> {
    let curve = Bezier::straight(graph.node(west).pos, graph.node(east).pos);
    let road = graph.add_segment_with(west, east, curve, speed, lanes);
    graph.segment(road).forward.clone()
}

fn road(lanes: u8, speed: f32) -> (World, Vec<EdgeId>) {
    let mut graph = Graph::new();
    let [west, east] = [0.0, 2000.0].map(|x| graph.add_node(x, 0.0));
    let lanes = eastbound(&mut graph, west, east, Lanes::one_way(lanes), speed);
    (World::new(graph), lanes)
}

#[test]
fn drivers_reach_their_usual_pace_up_to_the_limit_for_their_class() {
    use VehicleClass::{Car, Truck, Van};
    for (lanes, limit, class, expected) in [
        (Lanes::one_way(2), MOTORWAY, Truck, 90.0),
        (Lanes::two_way(1), COUNTRY, Truck, 60.0),
        (Lanes::two_way(2), COUNTRY, Truck, 70.2),
        (Lanes::one_way(1), COUNTRY, Truck, 60.0),
        (
            Lanes::one_way(1).with_lane_by_kerb(true),
            COUNTRY,
            Truck,
            60.0,
        ),
        (Lanes::one_way(2), COUNTRY, Truck, 70.2),
        (Lanes::one_way(3), COUNTRY, Truck, 70.2),
        (Lanes::two_way(2), TOWN, Truck, 39.0),
        (Lanes::one_way(2), MOTORWAY, Car, 120.0),
        (Lanes::one_way(2), MOTORWAY, Van, 108.0),
        (Lanes::two_way(1), COUNTRY, Car, 90.0),
        (Lanes::two_way(1), COUNTRY, Van, 81.0),
    ] {
        let mut graph = Graph::new();
        let [a, b] = [0.0, 2500.0].map(|x| graph.add_node(x, 0.0));
        let lane = eastbound(&mut graph, a, b, lanes, limit)[0];
        let mut world = World::new(graph);
        let id = world
            .spawn_at_with(vec![lane], None, None, 0.0, class)
            .unwrap();
        run_for(&mut world, 75.0);
        let speed = world.entities.get::<&Motion>(id).unwrap().speed * 3.6;
        assert!(
            (speed - expected).abs() < 0.1,
            "{class:?} on {lanes:?} at {speed} km/h, expected {expected}"
        );
    }
}

#[test]
fn only_trucks_brake_when_both_signs_say_90_and_the_divider_ends() {
    use VehicleClass::{Car, Truck, Van};
    for (class, first, cruising, next, expected) in [
        (Truck, MOTORWAY, 90.0, Lanes::two_way(1), 60.0),
        (Truck, MOTORWAY, 90.0, Lanes::one_way(2), 70.2),
        (Truck, COUNTRY, 70.2, Lanes::two_way(1), 60.0),
        (Van, COUNTRY, 81.0, Lanes::two_way(1), 81.0),
        (Car, COUNTRY, 90.0, Lanes::two_way(1), 90.0),
    ] {
        let mut graph = Graph::new();
        let [a, b, c] = [0.0, 400.0, 900.0].map(|x| graph.add_node(x, 0.0));
        let approach = eastbound(&mut graph, a, b, Lanes::one_way(2), first)[0];
        let exit = eastbound(&mut graph, b, c, next, COUNTRY)[0];
        let mut world = World::new(graph);
        let id = put(&mut world, vec![approach, exit], 100.0, cruising / 3.6);
        world.entities.get::<&mut Motion>(id).unwrap().class = class;
        for _ in 0..300 {
            let before = world.entities.get::<&Motion>(id).unwrap().speed;
            world.step();
            let speed = world.entities.get::<&Motion>(id).unwrap().speed;
            assert!((before - speed) / DT < 2.0, "{class:?} braked hard");
            if edge_of(&world, id) == Some(exit) {
                // Allow one step of braking either side of the crossing.
                assert!(
                    before * 3.6 <= expected + 0.72,
                    "{class:?} approached too fast"
                );
                assert!(
                    (expected - 0.72..=expected + 0.01).contains(&(speed * 3.6)),
                    "{class:?} entered at {} km/h, expected {expected}",
                    speed * 3.6
                );
                break;
            }
        }
        assert_eq!(edge_of(&world, id), Some(exit));
    }
}

/// Puts a vehicle of `class` in `lane` at `pos`, going at `speed`.
fn put_as(world: &mut World, lane: EdgeId, pos: f32, speed: f32, class: VehicleClass) -> Entity {
    let id = put(world, vec![lane], pos, speed);
    world.entities.get::<&mut Motion>(id).unwrap().class = class;
    id
}

/// What the driver of `id` does in the next step.
fn decision(world: &World, id: Entity) -> Decision {
    let lane = edge_of(world, id).unwrap();
    let traffic = world.traffic();
    let place = traffic.queues[lane.0 as usize]
        .iter()
        .position(|&other| other == id)
        .unwrap();
    traffic.decide(lane, place)
}

/// A car in the left lane that has just passed a truck in the right lane.
/// Returns the lane the car is in after half a minute.
fn after_passing(speed: f32) -> (EdgeId, Vec<EdgeId>) {
    let (mut world, lanes) = road(2, speed);
    put_as(
        &mut world,
        lanes[0],
        300.0,
        0.75 * speed,
        VehicleClass::Truck,
    );
    let car = put(&mut world, vec![lanes[1]], 340.0, speed);
    run_for(&mut world, 30.0);
    (edge_of(&world, car).unwrap(), lanes)
}

#[test]
fn a_driver_leaves_a_truck_room_to_follow_at_its_motorway_limit() {
    let changes = |gap| {
        let (mut world, lanes) = road(2, MOTORWAY);
        let speed = 90.0 / 3.6;
        put(&mut world, vec![lanes[0]], 360.0, 15.0);
        let car = put(&mut world, vec![lanes[0]], 300.0, speed);
        let behind = 300.0 - VehicleClass::Car.length() - gap;
        put_as(&mut world, lanes[1], behind, speed, VehicleClass::Truck);
        decision(&world, car).change == Some(lanes[1])
    };
    // At its limit the truck has no acceleration to spare. Cutting in
    // with a gap of 36 m would ask it to brake harder than 1 m/s².
    assert!(!changes(36.0));
    assert!(changes(50.0));
}

#[test]
fn outside_town_drivers_move_back_right_after_passing() {
    // Art. 9.3.1 and 16.6: keep right, and move back right after passing.
    let (lane, lanes) = after_passing(MOTORWAY);
    assert_eq!(lane, lanes[0]);
    // In town a driver may stay in any lane (art. 9.4).
    let (lane, lanes) = after_passing(TOWN);
    assert_eq!(lane, lanes[1]);
}

/// A car in the right lane at `speed`, with a slower truck ahead of it in
/// the lane on its left, at `truck_speed`, `gap` metres from its front.
/// Returns how hard the car speeds up, m/s².
fn beside_a_slower_truck(speed: f32, truck_speed: f32, gap: f32) -> f32 {
    let (mut world, lanes) = road(2, MOTORWAY);
    let car = put(&mut world, vec![lanes[0]], 300.0, speed);
    let truck = VehicleClass::Truck;
    let front = 300.0 + gap + truck.length();
    put_as(&mut world, lanes[1], front, truck_speed, truck);
    decision(&world, car).accel
}

#[test]
fn outside_town_a_driver_does_not_pass_a_slower_car_on_its_right_in_free_flow() {
    // Art. 16.3: overtake on the left. At 100 km/h, behind a truck on the
    // left at 90 km/h, the driver eases off rather than pass it.
    let accel = beside_a_slower_truck(100.0 / 3.6, 90.0 / 3.6, 40.0);
    assert!(accel < -0.5, "speeds up at {accel} m/s²");
    // With nobody on the left, they speed up.
    let (mut world, lanes) = road(2, MOTORWAY);
    let car = put(&mut world, vec![lanes[0]], 300.0, 100.0 / 3.6);
    assert!(decision(&world, car).accel > 0.0);
}

#[test]
fn outside_town_a_driver_may_pass_a_slower_queue_on_its_right_at_20_kmh() {
    // Art. 9.5 and 16.2: in dense traffic, lanes may run at their own pace,
    // and a lane going faster is not overtaking.
    let accel = beside_a_slower_truck(30.0 / 3.6, 20.0 / 3.6, 10.0);
    assert!(accel > 1.0, "speeds up at only {accel} m/s²");
}

#[test]
fn in_town_a_driver_may_pass_a_slower_car_on_its_right() {
    // Art. 9.4 and 16.2: in a built-up area, a lane that goes faster than
    // the one beside it is not overtaking.
    let (mut world, lanes) = road(2, TOWN);
    let car = put(&mut world, vec![lanes[0]], 300.0, 40.0 / 3.6);
    let truck = VehicleClass::Truck;
    put_as(&mut world, lanes[1], 350.0, 30.0 / 3.6, truck);
    assert!(decision(&world, car).accel > 0.0);
}

/// A truck behind a standing car tries the lane to its left.
fn truck_moves_out(speed: f32, count: u8, from: usize, code: RoadCode) -> bool {
    let (mut world, lanes) = road(count, speed);
    world.code = code;
    put(&mut world, vec![lanes[from]], 340.0, 0.0);
    if from > 0 {
        put(&mut world, vec![lanes[from - 1]], 300.0, 14.0);
    }
    let truck = put_as(&mut world, lanes[from], 300.0, 14.0, VehicleClass::Truck);
    // Lane changes to the left are weighed in even steps, as now.
    assert!(world.tick().is_multiple_of(2));
    decision(&world, truck).change == Some(lanes[from + 1])
}

#[test]
fn outside_town_trucks_keep_to_the_two_right_lanes() {
    // Art. 21.3: on a road with three or more lanes one way, trucks keep to
    // the two lanes on the right.
    assert!(!truck_moves_out(MOTORWAY, 3, 1, RoadCode::Current));
    // In town they may use any lane.
    assert!(truck_moves_out(70.0 / 3.6, 3, 1, RoadCode::Current));
}

// The next code is tested separately, without changing the game.
mod future_code {
    use super::*;

    #[test]
    fn new_and_loaded_towns_use_the_current_rules() {
        let (mut world, lanes) = road(2, MOTORWAY);
        let headway = |world: &World| world.traffic().following(lanes[0]).time_headway;
        assert_eq!(headway(&world), 1.5);
        world.code = RoadCode::Next;
        assert_eq!(headway(&world), 2.);
        let bytes = crate::save::save(&world, &crate::town::Town::new());
        let (loaded, _) = crate::save::load(&bytes).unwrap();
        assert_eq!(headway(&loaded), 1.5);
    }

    #[test]
    fn only_a_limit_above_fifty_calls_for_two_seconds() {
        // At the same speed and gap on each road, a driver comfortable
        // with 1.5 s speeds up. One aiming for 2 s drops back.
        let follows = |limit, code| {
            let (mut world, lanes) = road(1, limit);
            world.code = code;
            let target = world.traffic().following(lanes[0]).time_headway;
            let longer = code == RoadCode::Next && limit > TOWN;
            assert_eq!(target, if longer { 2. } else { 1.5 });
            let speed = 6.;
            let gap = world.params.min_gap + 1.75 * speed;
            put(
                &mut world,
                vec![lanes[0]],
                300. + gap + VEHICLE_LENGTH,
                speed,
            );
            let car = put(&mut world, vec![lanes[0]], 300., speed);
            decision(&world, car).accel
        };
        for limit in [TOWN, 51. / 3.6, 70. / 3.6, COUNTRY, MOTORWAY] {
            assert!(follows(limit, RoadCode::Current) > 0.);
            let accel = follows(limit, RoadCode::Next);
            assert_eq!(accel < 0., limit > TOWN, "{limit}: {accel}");
        }
    }

    #[test]
    fn trucks_avoid_only_the_leftmost_motorway_lane() {
        assert!(truck_moves_out(MOTORWAY, 2, 0, RoadCode::Next));
        assert!(!truck_moves_out(MOTORWAY, 3, 1, RoadCode::Next));
        assert!(!truck_moves_out(MOTORWAY, 4, 2, RoadCode::Next));
        assert!(truck_moves_out(MOTORWAY, 4, 1, RoadCode::Next));
        assert!(!truck_moves_out(MOTORWAY, 4, 1, RoadCode::Current));
    }
}
