//! Traffic on roads outside a built-up area, where drivers keep right and
//! pass only on the left, against the same traffic in town, where they may
//! use any lane.

use super::tests::{edge_of, put, run_for};
use super::*;
use crate::curve::Bezier;
use crate::graph::Lanes;
use crate::vehicle::VehicleClass;

const MOTORWAY: f32 = 120.0 / 3.6;
/// A two-lane one-way road in town.
const TOWN: f32 = 50.0 / 3.6;

/// A straight one-way road 2 km east with `lanes` and a limit of `speed`.
/// Returns its lanes from the kerb out.
fn road(lanes: u8, speed: f32) -> (World, Vec<EdgeId>) {
    let mut graph = Graph::new();
    let [west, east] = [0.0, 2000.0].map(|x| graph.add_node(x, 0.0));
    let curve = Bezier::straight(graph.node(west).pos, graph.node(east).pos);
    let road = graph.add_segment_with(west, east, curve, speed, Lanes::one_way(lanes));
    let lanes = graph.segment(road).forward.clone();
    (World::new(graph), lanes)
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

/// A truck in the middle lane of a road with three lanes, stuck behind a
/// standing car, with a car beside it in the right lane. Returns whether it
/// moves out to the left lane.
fn truck_moves_out(speed: f32) -> bool {
    let (mut world, lanes) = road(3, speed);
    put(&mut world, vec![lanes[1]], 340.0, 0.0);
    put(&mut world, vec![lanes[0]], 300.0, 14.0);
    let truck = put_as(&mut world, lanes[1], 300.0, 14.0, VehicleClass::Truck);
    // Lane changes to the left are weighed in even steps, as now.
    assert!(world.tick().is_multiple_of(2));
    decision(&world, truck).change == Some(lanes[2])
}

#[test]
fn outside_town_trucks_keep_to_the_two_right_lanes() {
    // Art. 21.3: on a road with three or more lanes one way, trucks keep to
    // the two lanes on the right.
    assert!(!truck_moves_out(MOTORWAY));
    // In town they may use any lane.
    assert!(truck_moves_out(70.0 / 3.6));
}
