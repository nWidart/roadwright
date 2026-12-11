use super::tests::{put, run_for};
use super::*;
use crate::controls::{ALL_RED, AMBER, GREEN};
use crate::testing::{EAST, NORTH, SOUTH, WEST, crossroads};

#[test]
fn signal_history_counts_moving_turns_once_and_only_on_their_green() {
    let roads = crossroads([10.0; 4]);
    let node = roads.graph.edge(roads.into[WEST]).to;
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(node, true, 0.0);
    // Opposite streams cross together. Three more wait on red.
    for (from, to) in [(WEST, EAST), (EAST, WEST)] {
        let line = roads.graph.edge(roads.into[from]).lane_end();
        put(&mut world, roads.route(from, to), line + 0.5, 8.0);
    }
    let line = roads.graph.edge(roads.into[NORTH]).lane_end();
    for back in [0.5, 9.0, 17.5] {
        put(&mut world, roads.route(NORTH, SOUTH), line - back, 0.0);
    }
    world.step();
    let first = world.phase_history(node, 0);
    assert_eq!((first.green, first.used, first.peak), (1, 1, 0));
    let second = world.phase_history(node, 1);
    assert_eq!((second.green, second.used, second.peak), (0, 0, 3));

    run_for(&mut world, GREEN + AMBER + ALL_RED + GREEN);
    let first = world.phase_history(node, 0);
    assert_eq!(first.green, (GREEN / DT) as usize);
    assert!(first.used > 1 && first.used < first.green);
    let second = world.phase_history(node, 1);
    assert_eq!(second.peak, 3);
    assert!(second.used > 0 && second.used < second.green);
    let mut waiting = Vec::new();
    let phases = world.controls().phases(world.graph(), node);
    world.phase_queues(node, &phases, &mut waiting);
    assert_eq!(waiting[1], 0);
    run_for(&mut world, 120.0);
    let idle = world.phase_history(node, 1);
    assert_eq!(idle.samples, 1200);
    assert!(idle.green > 0);
    assert_eq!((idle.peak, idle.used), (0, 0));
}

#[test]
fn signal_history_does_not_count_red_amber_or_an_empty_phase_as_green() {
    let roads = crossroads([10.0; 4]);
    let node = roads.graph.edge(roads.into[WEST]).to;
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(node, true, -GREEN);
    world.edit_phases(node, |plan| plan[1].0.clear());
    let line = roads.graph.edge(roads.into[WEST]).lane_end();
    put(&mut world, roads.route(WEST, EAST), line + 0.5, 8.0);
    run_for(&mut world, AMBER + ALL_RED + GREEN);
    for index in 0..2 {
        let observed = world.phase_history(node, index);
        assert!(observed.samples > 0);
        assert_eq!((observed.green, observed.used), (0, 0));
    }
}

#[test]
fn a_stopped_car_or_a_turn_clearing_on_red_does_not_use_green() {
    let roads = crossroads([10.0; 4]);
    let node = roads.graph.edge(roads.into[WEST]).to;
    for (from, to, speed) in [(WEST, EAST, 0.0), (NORTH, SOUTH, 8.0)] {
        let mut world = World::new(roads.graph.clone());
        world.controls_mut().set_lights(node, true, 0.0);
        let line = roads.graph.edge(roads.into[from]).lane_end();
        put(&mut world, roads.route(from, to), line + 0.5, speed);
        world.step();
        assert_eq!(world.phase_history(node, 0).used, 0);
    }
}

/// Replay the same eastbound trips with two different green lengths.
/// The sign of the change depends on when the stream arrives.
#[test]
fn more_green_does_not_predict_a_shorter_trip_for_matched_traffic() {
    fn mean_trip(green: f32, start: usize) -> f32 {
        let roads = crossroads([10.0; 4]);
        let node = roads.graph.edge(roads.into[WEST]).to;
        let mut world = World::new(roads.graph.clone());
        world.controls_mut().set_lights(node, true, 0.0);
        world.set_phase_green(node, 0, green);
        let mut trips = Vec::new();
        for tick in 0usize..1800 {
            if (start..start + 400).contains(&tick) && (tick - start).is_multiple_of(100) {
                world.spawn(roads.route(WEST, EAST)).unwrap();
            }
            world.step();
            trips.extend(world.arrivals().iter().map(|a| a.travel_time));
        }
        assert_eq!(trips.len(), 4);
        trips.iter().sum::<f32>() / 4.0
    }

    // Four cars ten seconds apart, starting now or 30 seconds later.
    assert!(mean_trip(30.0, 0) > mean_trip(15.0, 0));
    assert!(mean_trip(30.0, 300) < mean_trip(15.0, 300));
}
