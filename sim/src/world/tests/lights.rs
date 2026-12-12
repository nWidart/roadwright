use super::*;

/// A crossroads with lights, and a car coming from the west at 10 m/s,
/// 12 m before the line, as the lights show it `signal` for at least
/// 2.5 s. Stopping there takes more than comfortable braking but less
/// than hard braking.
fn car_coming_up_to(signal: Signal) -> (World, Entity, EdgeId) {
    let roads = crossroads([13.9; 4]);
    let entry = roads.into[WEST];
    let middle = roads.graph.edge(entry).to;
    let route = roads.route(WEST, EAST);
    let movement = Movement {
        entry,
        exit: route[1],
    };
    let line = roads.graph.edge(entry).lane_end();
    let mut world = World::new(roads.graph);
    // Start the lights so that they show the car `signal` for a while.
    let since = (0..400)
        .map(|tenth| -(tenth as f32) / 10.0)
        .find(|&since| {
            world.controls_mut().set_lights(middle, false, 0.0);
            world.controls_mut().set_lights(middle, true, since);
            [0.0, 2.5].iter().all(|&time| {
                let now = world.controls().lights_now(&world.graph, middle, time);
                now.is_some_and(|now| now.signal(movement) == signal)
            })
        })
        .unwrap();
    world.controls_mut().set_lights(middle, false, 0.0);
    world.controls_mut().set_lights(middle, true, since);
    let car = put(&mut world, route, line - 12.0, 10.0);
    (world, car, entry)
}

#[test]
fn a_driver_who_can_stop_for_red_with_hard_braking_does_so() {
    // Art. 61.1: on red a driver does not cross the stop line.
    let (mut world, car, entry) = car_coming_up_to(Signal::Red);
    let hardest = braking_of(&mut world, car, 4.0, None);
    assert_eq!(edge_of(&world, car), Some(entry), "ran the red");
    assert!(hardest > STOP_FOR_LIGHTS, "braked at {hardest} m/s²");
    assert!(hardest <= HARD_BRAKING + 0.01, "braked at {hardest} m/s²");
}

#[test]
fn a_driver_who_cannot_stop_for_amber_comfortably_goes_on() {
    // Art. 61.1.2°: on amber a driver who cannot stop safely may go on.
    let (mut world, car, entry) = car_coming_up_to(Signal::Amber);
    run_for(&mut world, 4.0);
    assert_ne!(edge_of(&world, car), Some(entry), "stopped for amber");
}

#[test]
fn a_left_turner_at_lights_gets_through_a_steady_stream_of_oncoming_traffic() {
    // Art. 14.1: one who waits in the junction to turn left clears it
    // when the light turns.
    let roads = crossroads([13.9; 4]);
    let entry = roads.into[WEST];
    let middle = roads.graph.edge(entry).to;
    let oncoming = roads.route(EAST, WEST);
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(middle, true, 0.0);
    let left = world.spawn(roads.route(WEST, NORTH)).unwrap();
    while world.time() < 180.0 && edge_of(&world, left) == Some(entry) {
        let _ = world.spawn(oncoming.clone());
        world.step();
    }
    assert_ne!(edge_of(&world, left), Some(entry), "still waiting");
}

#[test]
fn a_u_turner_at_lights_gets_through() {
    // Art. 12.4: a U-turner gives way to everyone. On a shared green
    // they wait inside the junction for a gap and clear it when the
    // light turns, as a left turner does. On a road with one lane each
    // way there is no room for that: they wait at the line and go on
    // amber, while those they waited for stop.
    let tee = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
    let cross = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
    for arms in [&tee[..], &cross[..]] {
        for lanes in [Lanes::two_way(1), Lanes::two_way(2)] {
            let mut graph = Graph::new();
            let middle = graph.add_node(0.0, 0.0);
            for &(x, y) in arms {
                let end = graph.add_node(200.0 * x, 200.0 * y);
                straight(&mut graph, end, middle, lanes);
            }
            let ways = crate::controls::movements_at(&graph, middle);
            let road = |m: Movement| graph.edge(m.entry).segment;
            let back = |m: Movement| junction::turns_back(&graph, m);
            for &u_turn in ways.iter().filter(|&&m| back(m)) {
                let mut world = World::new(graph.clone());
                world.controls_mut().set_lights(middle, true, 0.0);
                let driver = world.spawn(vec![u_turn.entry, u_turn.exit]).unwrap();
                // Steady traffic every other way from the other roads.
                let others = (ways.iter()).filter(|&&m| road(m) != road(u_turn) && !back(m));
                while world.time() < 150.0 && edge_of(&world, driver) == Some(u_turn.entry) {
                    if world.tick().is_multiple_of(20) {
                        for way in others.clone() {
                            let _ = world.spawn(vec![way.entry, way.exit]);
                        }
                    }
                    world.step();
                    assert_no_conflict_in_junctions(&world);
                }
                let gone = edge_of(&world, driver) != Some(u_turn.entry);
                assert!(
                    gone,
                    "{} roads, {lanes:?}, {u_turn:?}: still waiting",
                    arms.len()
                );
            }
        }
    }
}

#[test]
fn the_time_lost_at_lights_does_not_swing_with_each_change() {
    let roads = crossroads([13.9; 4]);
    let middle = roads.graph.edge(roads.into[0]).to;
    let routes = [roads.route(WEST, EAST), roads.route(SOUTH, NORTH)];
    let mut world = World::new(roads.graph);
    world.controls_mut().set_lights(middle, true, 0.0);
    let (mut least, mut most) = (f32::INFINITY, 0.0f32);
    // One car each way every 20 s.
    while world.time() < 600.0 {
        if world.tick().is_multiple_of(200) {
            for route in &routes {
                let _ = world.spawn(route.clone());
            }
        }
        world.step();
        if world.time() > 300.0 {
            let lost = world.time_lost(middle);
            (least, most) = (least.min(lost), most.max(lost));
        }
    }
    // The cars standing at red are not a jam: the figure moves a little
    // as each car leaves, not by a minute for each car at each red.
    assert!(most < 3.0 * least, "from {least} to {most} s lost a minute");
}

#[test]
fn a_junction_that_nothing_gets_out_of_stays_the_worst() {
    let (mut world, [busy, _], [busy_routes, _]) = busy_and_quiet_crossroads();
    let side_in = busy_routes[1][0];
    world.controls_mut().set_lights(busy, true, 0.0);
    let traffic = |world: &mut World, until: f32| {
        while world.time() < until {
            if world.tick().is_multiple_of(40) {
                let _ = world.spawn(busy_routes[0].clone());
            }
            if world.tick().is_multiple_of(80) {
                let _ = world.spawn(busy_routes[1].clone());
            }
            world.step();
        }
    };
    traffic(&mut world, 240.0);
    assert!(world.flow(side_in) > 1.0, "{}", world.flow(side_in));

    // The side road gets no green any more: its queue never moves.
    world.edit_phases(busy, |phases| {
        for (on_green, _) in phases.iter_mut() {
            on_green.retain(|movement| movement.entry != side_in);
        }
    });
    traffic(&mut world, 1200.0);
    assert!(world.flow(side_in) < 0.1, "{}", world.flow(side_in));
    // The cars standing in the queue lose a minute every minute each.
    let standing = world.queues[side_in.0 as usize].len();
    let lost = world.time_lost(busy);
    assert!(
        standing > 10 && lost >= 60.0 * standing as f32,
        "{lost} s lost a minute with {standing} cars standing"
    );
    assert!(lost >= LOSS_WORTH_SHOWING);
    let worst = world.worst_junctions(5);
    assert_eq!(
        worst.first().map(|&(node, _)| node),
        Some(busy),
        "{worst:?}"
    );
}
