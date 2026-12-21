use super::*;

#[test]
fn vehicle_drives_its_route_and_leaves() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)], 10.0);
    let mut world = World::new(graph);
    let id = world.spawn(route).unwrap();

    let mut arrival = None;
    while arrival.is_none() && world.time() < 120.0 {
        world.step();
        arrival = world.arrivals().first().cloned();
    }

    let arrival = arrival.expect("vehicle never arrived");
    assert_eq!(arrival.vehicle, id);
    // 400 m at 10 m/s is 40 s; starting from rest costs a few more.
    assert!(
        (40.0..50.0).contains(&arrival.travel_time),
        "took {} s",
        arrival.travel_time
    );
    assert_eq!(world.vehicle_count(), 0);
    assert!(!world.entities().contains(id));
}

#[test]
fn a_lane_shows_the_time_lost_on_it_and_forgets_it_when_traffic_goes() {
    // A side road gives way to a busy main road: the faster road that
    // crosses it, a priority road.
    let roads = crossroads([13.9, 8.3, 13.9, 8.3]);
    let main = roads.route(WEST, EAST);
    let side = roads.route(SOUTH, NORTH);
    let mut world = World::new(roads.graph);
    world.sign_every_junction();
    let (main_in, side_in) = (main[0], side[0]);
    assert_eq!(world.delay(side_in), 0.0);

    while world.time() < 240.0 {
        let _ = world.spawn(main.clone());
        if world.tick().is_multiple_of(80) {
            let _ = world.spawn(side.clone());
        }
        world.step();
    }
    let (flowing, waiting) = (world.delay(main_in), world.delay(side_in));
    // Starting from rest costs those on the main road a few seconds.
    assert!(flowing < 10.0, "the main road lost {flowing} s");
    assert!(waiting > 60.0, "the side road lost only {waiting} s");

    // With the roads empty again, what was lost fades.
    while world.time() < 800.0 {
        world.step();
    }
    assert_eq!(world.vehicle_count(), 0);
    assert!(
        world.delay(side_in) < waiting / 8.0,
        "{}",
        world.delay(side_in)
    );
}

#[test]
fn a_lane_counts_the_cars_that_drive_it_and_forgets_them_when_they_stop() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 13.9);
    let mut world = World::new(graph);
    assert_eq!(world.flow(route[0]), 0.0);

    // One car every 6 s is 10 a minute.
    while world.time() < 400.0 {
        if world.tick().is_multiple_of(60) {
            world.spawn(route.clone()).unwrap();
        }
        world.step();
    }
    let flow = world.flow(route[0]);
    assert!((9.0..11.0).contains(&flow), "{flow} cars a minute");
    // Cars leave the road at the end of the last lane, not drive out of it.
    assert_eq!(world.flow(route[1]), 0.0);

    while world.time() < 700.0 {
        world.step();
    }
    assert!(
        world.flow(route[0]) < flow / 8.0,
        "{}",
        world.flow(route[0])
    );
}

#[test]
fn a_lane_brought_back_by_an_undo_has_no_traffic_of_its_own() {
    let mut graph = Graph::new();
    let points = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)];
    let (_, route) = street(&mut graph, &points, 13.9);
    let mut world = World::new(graph);
    while world.time() < 120.0 {
        if world.tick().is_multiple_of(60) {
            world.spawn(route.clone()).unwrap();
        }
        world.step();
    }
    assert!(world.flow(route[0]) > 5.0);

    let segment = world.graph().edge(route[0]).segment;
    world.edit(|graph| (crate::editor::demolish(graph, segment), ()));
    assert!(world.undo());
    assert!(world.graph().edge_is_live(route[0]));
    assert_eq!(world.flow(route[0]), 0.0);
    assert_eq!(world.delay(route[0]), 0.0);
}

#[test]
fn level_four_uses_the_worst_junction_even_below_the_map_filter() {
    let (mut world, [_, worst], [_, routes]) = busy_and_quiet_crossroads();
    let mut town = crate::town::Town::new();
    town.init_level_one_deck();
    for _ in 1..4 {
        town.advance_level(&mut world);
    }
    let lane = routes[0][0].0 as usize;
    // One departure per minute makes the lane delay equal the junction loss.
    world.flows[lane].value = 1.0 / std::f32::consts::LN_2;
    assert_eq!(world.flow(routes[0][0]), 1.0);
    for (loss, tally, done) in [
        (119.0, "119", true),
        (119.99, "119", true),
        (120.0, "120", false),
        (150.0, "150", false),
        (180.0, "180", false),
    ] {
        world.delays[lane].value = loss;
        let goal = town.mission_status(&world).challenge.unwrap();
        assert_eq!(goal.tally, tally);
        let position = world.graph().node(worst).pos.to_array();
        assert_eq!(goal.focus, (!done).then_some(position));
        assert_eq!(goal.done, done);
        assert_eq!(world.worst_junctions(1).is_empty(), loss < 180.0);
    }
}

#[test]
fn a_junction_with_a_queue_is_the_worst_and_the_list_follows_a_road_edit() {
    let (mut world, [busy, quiet], [busy_routes, quiet_routes]) = busy_and_quiet_crossroads();
    while world.time() < 240.0 {
        let _ = world.spawn(busy_routes[0].clone());
        if world.tick().is_multiple_of(80) {
            let _ = world.spawn(busy_routes[1].clone());
        }
        if world.tick().is_multiple_of(200) {
            let _ = world.spawn(quiet_routes[0].clone());
            let _ = world.spawn(quiet_routes[1].clone());
        }
        world.step();
    }
    let (queue, calm) = (world.time_lost(busy), world.time_lost(quiet));
    assert!(
        queue > 5.0 * calm,
        "{queue} s lost a minute, {calm} at the quiet one"
    );
    let worst = world.worst_junctions(5);
    assert_eq!(
        worst.first().map(|&(node, _)| node),
        Some(busy),
        "{worst:?}"
    );

    // Take the main road's west arm away at the busy crossroads: it is
    // still a junction, but with no stream to wait for the side road
    // loses little, and the list follows.
    let graph = world.graph();
    let west = graph.edge(busy_routes[0][0]).segment;
    world.edit(|graph| (crate::editor::demolish(graph, west), ()));
    assert!(can_have_lights(world.graph(), busy));
    while world.time() < 540.0 {
        if world.tick().is_multiple_of(80) {
            let _ = world.spawn(busy_routes[1].clone());
        }
        world.step();
    }
    let after = world.time_lost(busy);
    assert!(
        after < queue / 3.0,
        "{after} s lost a minute, {queue} before"
    );
    let worst = world.worst_junctions(5);
    assert!(worst.iter().all(|&(node, _)| node != busy), "{worst:?}");
}

#[test]
fn one_car_waiting_for_a_gap_at_a_quiet_junction_is_not_worth_showing() {
    let roads = crossroads([13.9, 8.3, 13.9, 8.3]);
    let (main, side) = (roads.route(WEST, EAST), roads.route(SOUTH, NORTH));
    let mut world = World::new(roads.graph);
    // A car on the main road every 10 s, and one on the side road that
    // waits a few seconds for a gap.
    while world.time() < 120.0 {
        if world.tick().is_multiple_of(100) {
            let _ = world.spawn(main.clone());
        }
        if world.tick() == 300 {
            world.spawn(side.clone()).unwrap();
        }
        world.step();
        let worst = world.worst_junctions(5);
        assert!(worst.is_empty(), "at {} s: {worst:?}", world.time());
    }
}

#[test]
fn drivers_avoid_a_new_queue_before_anyone_has_driven_the_lane() {
    let mut graph = Graph::new();
    let (nodes, direct) = street(&mut graph, &[(0., 0.), (150., 0.)], 10.);
    let side = graph.add_node(75., 60.);
    let around = vec![
        graph.add_edge(nodes[0], side, 10.),
        graph.add_edge(side, nodes[1], 10.),
    ];
    let mut world = World::new(graph);
    let route = |world: &World| {
        shortest_route(world.graph(), nodes[0], nodes[1], |edge| {
            world.graph().free_flow_time(edge) + world.routing_delay(edge)
        })
        .unwrap()
    };
    assert_eq!(route(&world), direct);
    let mut queue = Vec::new();
    for pos in [120., 113.5, 107., 100.5] {
        queue.push(put(&mut world, direct.clone(), pos, 0.));
    }
    assert_eq!(route(&world), around);
    for id in queue {
        hold(&mut world, id, 10.);
    }
    assert_eq!(route(&world), direct);
}

#[test]
fn drivers_allow_for_traffic_heading_for_the_same_exit_at_a_junction() {
    let c = crossroads([10.; 4]);
    let mut world = World::new(c.graph.clone());
    put(&mut world, c.route(WEST, EAST), 120., 10.);
    put(&mut world, c.route(NORTH, EAST), 120., 10.);
    assert!(world.routing_delay(c.out[EAST]) > 0.);
    assert_eq!(world.routing_delay(c.out[SOUTH]), 0.);
    assert_eq!(world.delay(c.out[EAST]), 0.);
}

#[test]
fn free_flowing_traffic_on_a_continuous_road_adds_no_wait() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0., 0.), (150., 0.), (300., 0.)], 10.);
    let mut world = World::new(graph);
    put(&mut world, route.clone(), 120., 10.);
    assert_eq!(world.routing_delay(route[1]), 0.);
}

#[test]
fn one_jammed_lane_counts_even_among_many_clear_lanes() {
    let mut graph = Graph::new();
    let points: Vec<_> = (0..=50).map(|i| (i as f32 * 200., 0.)).collect();
    let (_, lanes) = street(&mut graph, &points, 10.);
    let mut world = World::new(graph);
    let town = crate::town::Town::new();
    world.flows.fill(Fading { value: 1., tick: 0 });
    assert_eq!(town.traffic_flow(&world), 1.);
    world.delays[lanes[0].0 as usize] = Fading {
        value: 60.,
        tick: 0,
    };
    assert!(world.flow(lanes[0]) > 0.);
    let flow = town.traffic_flow(&world);
    assert!((flow - 0.5).abs() < 0.01, "{flow}");
    // After one half-life the delay is back at the jam threshold.
    // It still costs time, but no longer caps the whole network.
    world.tick = (DELAY_HALF_LIFE / DT) as u64;
    let recovered = town.traffic_flow(&world);
    assert!((0.95..1.).contains(&recovered), "{recovered}");
}

#[test]
fn a_stalled_lane_counts_before_the_first_vehicle_gets_out() {
    let mut graph = Graph::new();
    let (_, lanes) = street(&mut graph, &[(0., 0.), (150., 0.), (300., 0.)], 10.);
    let mut world = World::new(graph);
    let town = crate::town::Town::new();
    put(&mut world, lanes.clone(), 140., 0.);
    world.tick = (25. / DT) as u64;
    assert!(!town.mission_status(&world).measured);
    world.tick = (90. / DT) as u64;
    assert_eq!(world.flow(lanes[0]), 0.);
    assert!(world.delay(lanes[0]) > JAM_SECONDS);
    let flow = town.traffic_flow(&world);
    assert!(flow < 0.9, "{flow}");
}

#[test]
fn a_long_stop_part_way_along_a_lane_counts_until_traffic_clears() {
    let mut graph = Graph::new();
    let (_, lanes) = street(&mut graph, &[(0., 0.), (1500., 0.)], 10.);
    let mut world = World::new(graph);
    let town = crate::town::Town::new();
    world
        .spawn_way(
            Way {
                edges: lanes,
                start: 600.,
                stop: 900.,
            },
            0.,
        )
        .unwrap();
    world.tick = (90. / DT) as u64;
    assert!(world.delay(EdgeId(0)) > JAM_SECONDS);
    assert!(town.traffic_flow(&world) < 0.9);
    world.clear_traffic();
    assert!(!town.mission_status(&world).measured);
}

#[test]
fn a_truck_driving_at_its_own_limit_does_not_report_a_queue() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0., 0.), (1100., 0.), (1400., 0.)], 8.3);
    let mut world = World::new(graph);
    let first = route[0];
    world
        .spawn_way_with(
            Way {
                edges: route,
                start: 12.,
                stop: 125.,
            },
            0.,
            VehicleClass::Truck,
        )
        .unwrap();
    let mut worst = 0f32;
    while world.vehicle_count() > 0 && world.time() < 300. {
        world.step();
        worst = worst.max(world.delay(first));
    }
    assert!(worst < 10., "a truck alone lost {worst}s");
}

#[test]
fn time_driving_a_tight_turn_at_its_limit_is_not_waiting_time() {
    let c = crossroads([14.; 4]);
    let (entry, exit) = (c.into[WEST], c.out[WEST]);
    let mut world = World::new(c.graph);
    let lane = world.graph.edge(entry);
    let turn = world.graph.turn(entry, exit).unwrap();
    let at = lane.lane_end() + turn.length * 0.9;
    let driving = (lane.lane_end() - lane.lane_start() - VEHICLE_LENGTH) / lane.speed_limit
        + turn.length * 0.9 / turn.speed;
    put(&mut world, vec![entry, exit], at, 0.);
    world.tick = ((driving + 35.) / DT).round() as u64;
    assert!(
        (world.delay(entry) - 35.).abs() <= DT,
        "{}",
        world.delay(entry)
    );
}
