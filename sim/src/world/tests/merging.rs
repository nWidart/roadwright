use super::*;

#[test]
fn a_driver_looks_beyond_the_empty_lane_before_passing() {
    // The left lane looks clear up to the join. A stopped car on
    // the next stretch can still make it unsafe to pass.
    for (beyond, passes) in [(7., false), (120., true)] {
        let mut graph = Graph::new();
        let [a, b, c] = [0., 200., 400.].map(|x| graph.add_node(x, 0.));
        let (before, _) = straight(&mut graph, a, b, Lanes::one_way(2));
        let (after, _) = straight(&mut graph, b, c, Lanes::one_way(2));
        let mut world = World::new(graph);
        put(&mut world, vec![after[1]], beyond, 0.);
        put(&mut world, vec![before[0], after[0]], 196., 10.);
        let driver = put(&mut world, vec![before[0], after[0]], 168., 14.);
        world.step();
        let expected = if passes { before[1] } else { before[0] };
        world.step();
        assert_eq!(edge_of(&world, driver), Some(expected), "{beyond}");
        assert!(world.hardest_braking() <= world.mobil.safe_braking);
    }
}

#[test]
fn a_driver_moves_out_to_pass_a_slow_car_but_not_to_cut_in() {
    let (_, arms) = wide_crossroads();
    let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
    let behind_a_standing_car = |turning_right: bool| {
        let mut world = World::new(wide_crossroads().0);
        let exit = if turning_right { south.1[0] } else { east.1[0] };
        put(&mut world, vec![west.0[0], exit], 240.0, 0.0);
        put(&mut world, vec![west.0[0], exit], 200.0, 14.0);
        world
    };
    // Going straight on, either lane will do: it moves out.
    let world = behind_a_standing_car(false);
    assert_eq!(world.traffic().decide(west.0[0], 1).change, Some(west.0[1]));
    // Turning right, only the kerb lane will do, and the junction is
    // near: it stays.
    let world = behind_a_standing_car(true);
    assert_eq!(world.traffic().decide(west.0[0], 1).change, None);
    // With a fast car just behind in the other lane, moving out would
    // make that one brake hard: it stays.
    let mut world = behind_a_standing_car(false);
    put(&mut world, vec![west.0[1], east.1[1]], 190.0, 14.0);
    assert_eq!(world.traffic().decide(west.0[0], 1).change, None);
}

#[test]
fn a_driver_who_must_change_lanes_makes_no_one_brake_harder_than_comfortably() {
    // At 33.95 m the gap is wide enough when the drivers decide, but
    // closes just too far by the end of the step. At 28 m it never fits.
    for (gap, can_move) in [(34.0, true), (33.95, false), (28.0, false)] {
        let (graph, arms) = wide_crossroads();
        let (east, west, north) = (&arms[0], &arms[2], &arms[3]);
        let mut world = World::new(graph);
        // The driver in the kerb lane needs the inner lane to turn left.
        let turning = put(&mut world, vec![west.0[0], north.1[0]], 160.0, 10.0);
        let behind = put(
            &mut world,
            vec![west.0[1], east.1[1]],
            160.0 - VEHICLE_LENGTH - gap,
            14.0,
        );
        run_for(&mut world, DT);
        let moved = edge_of(&world, turning) == Some(west.0[1]);
        let braking = braking_of(&mut world, behind, 6.0, None);
        assert!(
            braking <= 2.001,
            "braked at {braking} m/s² with {gap} m free"
        );
        assert_eq!(moved, can_move, "with {gap} m free");
        let (arrivals, _) = run_for(&mut world, 90.0);
        assert_eq!(arrivals.len(), 2);
    }
}

#[test]
fn drivers_move_to_a_lane_for_their_turn_before_the_junction() {
    let (graph, arms) = wide_crossroads();
    let (south, west, north) = (&arms[1], &arms[2], &arms[3]);
    let mut world = World::new(graph);
    // Driving east: one in the inner lane turns right, one in the kerb
    // lane turns left.
    let right = world.spawn(vec![west.0[1], south.1[0]]).unwrap();
    let left = world.spawn(vec![west.0[0], north.1[0]]).unwrap();
    let mut came_from = HashMap::new();
    while world.vehicle_count() > 0 && world.time() < 120.0 {
        run_for(&mut world, DT);
        for (id, route) in world.entities.query::<(Entity, &Route)>().iter() {
            if let Some(from) = route.previous() {
                came_from.entry(id).or_insert(from);
            }
        }
    }
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(came_from[&right], west.0[0]);
    assert_eq!(came_from[&left], west.0[1]);
}

#[test]
fn busy_crossroads_of_wide_roads_never_overlap_or_cross_and_all_arrive() {
    let (graph, arms) = wide_crossroads();
    let (east, south, west, north) = (&arms[0], &arms[1], &arms[2], &arms[3]);
    let routes = [
        vec![west.0[0], east.1[0]],
        vec![west.0[1], north.1[0]],
        vec![north.0[0], west.1[0]],
        vec![north.0[1], south.1[0]],
        vec![east.0[0], south.1[0]],
        vec![south.0[1], east.1[0]],
    ];
    let mut world = World::new(graph);
    let (spawned, braking) = busy(&mut world, &routes, 120.0);
    assert!(spawned > 100, "only {spawned} drove");
    assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
}

#[test]
fn a_wide_road_splits_and_drivers_take_the_lanes_for_their_branch() {
    let mut graph = Graph::new();
    let [start, fork, left, right] = [(-400.0, 0.0), (0.0, 0.0), (300.0, -45.0), (300.0, 45.0)]
        .map(|(x, y)| graph.add_node(x, y));
    let three = straight(&mut graph, start, fork, Lanes::one_way(3)).0;
    let two = straight(&mut graph, fork, left, Lanes::one_way(2)).0;
    let one = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
    // From every lane to each branch: some have to move over.
    let routes: Vec<Vec<EdgeId>> = three
        .iter()
        .flat_map(|&lane| [vec![lane, two[0]], vec![lane, one[0]]])
        .collect();
    let mut world = World::new(graph);
    let (spawned, braking) = busy(&mut world, &routes, 120.0);
    assert!(spawned > 60, "only {spawned} drove");
    assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
}

#[test]
fn a_slip_road_joins_and_the_extra_lane_drops_with_drivers_merging_in_time() {
    // Two lanes east, joined from the right by a slip road to make three,
    // then back down to two: the lane on the right ends.
    let mut graph = Graph::new();
    let [start, slip, join, drop, end] = [
        (-300.0, 0.0),
        (-300.0, 60.0),
        (0.0, 0.0),
        (300.0, 0.0),
        (600.0, 0.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let main = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let ramp = straight(&mut graph, slip, join, Lanes::one_way(1)).0;
    let three = straight(&mut graph, join, drop, Lanes::one_way(3)).0;
    let two = straight(&mut graph, drop, end, Lanes::one_way(2)).0;
    assert!(
        graph.turns(three[0]).is_empty(),
        "the lane on the right ends"
    );
    let routes = [
        vec![main[0], three[0], two[0]],
        vec![main[1], three[0], two[0]],
        vec![ramp[0], three[0], two[0]],
    ];
    let mut world = World::new(graph);
    let (spawned, braking) = busy(&mut world, &routes, 120.0);
    assert!(spawned > 60, "only {spawned} drove");
    assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");
}

/// A one-way road east with two lanes, 300 m, that runs on as one lane
/// for 300 m: one of the two lanes ends. Returns the world, the lane
/// that ends and the one that goes on, and the lane after.
fn lane_drop() -> (World, [EdgeId; 2], EdgeId) {
    let mut graph = Graph::new();
    let [start, drop, end] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
    let mut two = straight(&mut graph, start, drop, Lanes::one_way(2)).0;
    let one = straight(&mut graph, drop, end, Lanes::one_way(1)).0;
    two.sort_by_key(|&lane| !graph.turns(lane).is_empty());
    assert!(graph.turns(two[0]).is_empty() && !graph.turns(two[1]).is_empty());
    (World::new(graph), [two[0], two[1]], one[0])
}

#[test]
fn a_driver_at_a_lane_drop_can_move_in_front_of_one_already_stopped_for_them() {
    let (mut world, [ending, through], after) = lane_drop();
    let at = world.graph.edge(ending).lane_end() - STOP_MARGIN;
    put(&mut world, vec![ending, after], at, 0.0);
    // Just enough room to move over. The through driver waits for the
    // other, who cannot drive on until they have changed lanes.
    put(
        &mut world,
        vec![through, after],
        at - VEHICLE_LENGTH - 1.1,
        0.0,
    );
    let (arrivals, _) = run_for(&mut world, 60.0);
    assert_eq!(arrivals.len(), 2);
}

/// A drop as `lane_drop`, with drivers coming into both lanes as fast as
/// there is room for them for four minutes, so that a queue builds up
/// before the drop. Returns how far before the end of the lane that ends
/// each driver in it moved over once the queue had built up, m, and the
/// lane each came through by while it stood, in the order they came
/// through. Checks that all get through in the end.
fn through_a_jammed_lane_drop() -> (Vec<f32>, Vec<EdgeId>) {
    let (mut world, lanes, after) = lane_drop();
    let end = world.graph.edge(lanes[0]).lane_end();
    let (mut moved_over, mut order) = (Vec::new(), Vec::new());
    let mut was: HashMap<Entity, (EdgeId, EdgeId, f32)> = HashMap::new();
    while world.vehicle_count() > 0 || world.time() < 240.0 {
        if world.time() < 240.0 {
            for lane in lanes {
                let _ = world.spawn(vec![lane, after]);
            }
        }
        run_for(&mut world, DT);
        let queued = (60.0..240.0).contains(&world.time());
        for (id, route, motion) in world.entities.query_mut::<(Entity, &Route, &Motion)>() {
            let edge = route.edge();
            let (came_by, before, pos) = *was.entry(id).or_insert((edge, edge, motion.pos));
            if queued && before == lanes[0] && edge == lanes[1] {
                moved_over.push(end - pos);
            }
            if queued && before != after && edge == after {
                order.push(came_by);
            }
            was.insert(id, (came_by, edge, motion.pos));
        }
        assert!(world.time() < 1800.0, "not all came through");
    }
    (moved_over, order)
}

#[test]
fn in_a_jam_drivers_in_a_lane_that_ends_drive_to_its_end_before_moving_over() {
    // Art. 12bis: in heavily slowed traffic, drivers in a lane that ends
    // move over only just before the narrowing.
    let (moved_over, _) = through_a_jammed_lane_drop();
    assert!(!moved_over.is_empty());
    let earliest = moved_over.iter().copied().fold(0.0, f32::max);
    assert!(
        earliest <= 12.0,
        "one moved over {earliest} m before the end"
    );
}

#[test]
fn at_a_lane_drop_in_a_jam_the_two_lanes_take_turns() {
    // Art. 12bis: drivers in the lane that goes on let those in the lane
    // that ends in one by one, in turn.
    let (_, order) = through_a_jammed_lane_drop();
    assert!(order.len() > 40, "only {} came through", order.len());
    let twice = (order.windows(2)).filter(|pair| pair[0] == pair[1]).count();
    assert!(twice <= 2, "{twice} times one lane went twice: {order:?}");
}

#[test]
fn in_free_flow_drivers_still_move_over_early() {
    // Art. 12bis asks for the zipper only in heavily slowed traffic.
    // Otherwise moving over is a lane change like any other.
    let (mut world, lanes, after) = lane_drop();
    let end = world.graph.edge(lanes[0]).lane_end();
    for n in 0..4 {
        put(
            &mut world,
            vec![lanes[1], after],
            end - 100.0 - 50.0 * n as f32,
            14.0,
        );
    }
    let id = put(&mut world, vec![lanes[0], after], end - 230.0, 14.0);
    while edge_of(&world, id) == Some(lanes[0]) {
        run_for(&mut world, DT);
    }
    let pos = world.entities.get::<&Motion>(id).unwrap().pos;
    assert!(
        end - pos > 50.0,
        "moved over {} m before the end",
        end - pos
    );
}

/// A one-way road east with one lane, and a faster slip road that
/// joins straight into that lane with no lane of its own beside it.
/// Returns the route along the road and the route from the slip road
/// onto it.
fn slip_road_onto_a_lane() -> (World, [Vec<EdgeId>; 2]) {
    let speeds = [14.0, 20.0];
    let (graph, fork) = testing::slip_road_with_no_lane(Lanes::one_way(1), false, speeds);
    let [road, slip]: [EdgeId; 2] = graph.in_edges(fork).try_into().unwrap();
    let on = graph.out_edges(fork)[0];
    let mut world = World::new(graph);
    world.sign_every_junction();
    (world, [vec![road, on], vec![slip, on]])
}

/// Drives until each of `ids` is past the junction at the end of its
/// first lane. Returns the slowest each went on the way, and when it
/// came out of the junction, s.
fn through_the_fork(world: &mut World, ids: &[Entity]) -> Vec<(f32, f32)> {
    let mut seen = vec![(f32::INFINITY, f32::INFINITY); ids.len()];
    while world.time() < 60.0 && seen.iter().any(|&(_, out)| out.is_infinite()) {
        run_for(world, DT);
        let time = world.time();
        for (&id, (slowest, out)) in ids.iter().zip(&mut seen) {
            let (route, motion) = world
                .entities
                .query_one_mut::<(&Route, &Motion)>(id)
                .unwrap();
            if route.leg == 0 {
                *slowest = slowest.min(motion.speed);
            } else {
                *out = out.min(time);
            }
        }
    }
    seen
}

#[test]
fn a_driver_on_the_road_does_not_slow_for_an_empty_slip_road_that_joins_their_lane() {
    let (mut world, [road, _]) = slip_road_onto_a_lane();
    let line = world.graph.edge(road[0]).lane_end();
    let id = put(&mut world, road, line - 80.0, 14.0);
    let (slowest, out) = through_the_fork(&mut world, &[id])[0];
    assert!(out.is_finite(), "never came through");
    assert!(slowest > 13.5, "slowed to {slowest} m/s");
}

/// A driver who has passed the line of a slip road in a town is merging,
/// as on a motorway ramp: the driver on the road follows them from then.
#[test]
fn a_driver_on_the_road_follows_one_already_merging_from_a_slip_road() {
    let (mut world, [road, slip]) = slip_road_onto_a_lane();
    let line = |world: &World, route: &[EdgeId]| world.graph.edge(route[0]).lane_end();
    let (on_road, on_slip) = (line(&world, &road) - 40.0, line(&world, &slip) + 25.0);
    put(&mut world, slip, on_slip, 10.0);
    put(&mut world, road, on_road, 14.0);
    let mut hardest: f32 = 0.0;
    while world.vehicle_count() > 0 && world.time() < 60.0 {
        world.step();
        hardest = hardest.max(world.hardest_braking());
    }
    assert_eq!(world.vehicle_count(), 0);
    assert!(hardest < 6.5, "braked at {hardest} m/s²");
}

/// Only the driver on the road follows one merging from the slip road.
/// The one on the slip road never follows a driver on the road behind
/// them, or each would wait for the other.
#[test]
fn a_driver_merging_from_a_slip_road_does_not_wait_for_one_behind_on_the_road() {
    let (mut world, [road, slip]) = slip_road_onto_a_lane();
    let line = |world: &World, route: &[EdgeId]| world.graph.edge(route[0]).lane_end();
    let (on_road, on_slip) = (line(&world, &road) + 2.0, line(&world, &slip) + 15.0);
    let first = slip[0];
    let merging = put(&mut world, slip, on_slip, 10.0);
    let behind = put(&mut world, road, on_road, 10.0);
    assert!(world.traffic().leader(first, 0).is_none());
    let seen = through_the_fork(&mut world, &[merging, behind]);
    for (slowest, out) in seen {
        assert!(out.is_finite(), "never came through");
        assert!(slowest > 5.0, "slowed to {slowest} m/s");
    }
}

#[test]
fn removing_the_merge_sign_lets_the_driver_on_the_right_go_first() {
    for signed in [true, false] {
        let (mut world, [road, slip]) = slip_road_onto_a_lane();
        if !signed {
            let lane = world.graph.edge(slip[0]);
            world.controls.set_sign(lane.to, lane.segment, None);
        }
        // Both 60 m from the fork at the speed of the road: they would
        // reach it together.
        let line = |world: &World, route: &[EdgeId]| world.graph.edge(route[0]).lane_end();
        let (on_road, on_slip) = (line(&world, &road) - 60.0, line(&world, &slip) - 60.0);
        let ids = [
            put(&mut world, road, on_road, 14.0),
            put(&mut world, slip, on_slip, 14.0),
        ];
        let seen = through_the_fork(&mut world, &ids);
        let ((road_slowest, road_out), (slip_slowest, slip_out)) = (seen[0], seen[1]);
        assert!(road_out.is_finite() && slip_out.is_finite(), "{seen:?}");
        if signed {
            assert!(road_out < slip_out, "{seen:?}");
            assert!(road_slowest > 13.5 && slip_slowest < 12.0, "{seen:?}");
        } else {
            assert!(slip_out < road_out, "{seen:?}");
            assert!(road_slowest < 12.0, "{seen:?}");
        }
    }
}

#[test]
fn the_zipper_keeps_its_turn_after_a_save() {
    let (mut world, [ending, through], after) = lane_drop();
    let at = world.graph.edge(ending).lane_end() - 3.;
    let car = put(&mut world, vec![ending, after], at, 0.);
    world.change_lanes(car, through);
    let waits = |world: &World| world.traffic().zip_waits(ending, through, at - 6., 9.);
    assert!(waits(&world));
    let bytes = crate::save::save(&world, &crate::town::Town::new());
    let (copy, _) = crate::save::load(&bytes).unwrap();
    assert!(waits(&copy));
}

fn motorway_merge() -> (World, EdgeId, EdgeId, EdgeId) {
    let road = crate::catalogue::road_named("Motorway");
    let slip = crate::catalogue::road_named("Slip road");
    let (graph, join) = testing::slip_road_with_no_lane(
        road.lanes,
        false,
        [road.speed as f32 / 3.6, slip.speed as f32 / 3.6],
    );
    let [right, _, ramp]: [EdgeId; 3] = graph.in_edges(join).try_into().unwrap();
    let exit = graph.out_edges(join)[0];
    assert!(graph.turn(right, exit).is_some() && graph.turn(ramp, exit).is_some());
    (World::new(graph), right, ramp, exit)
}

#[test]
fn motorway_traffic_leaves_gaps_for_a_busy_ramp() {
    // One car every four seconds on the motorway, one every eight on
    // the ramp. Keep blocked starts waiting so both streams get their turn.
    let (mut world, right, ramp, exit) = motorway_merge();
    let mut sent = [0; 2];
    let mut arrived = [0; 2];
    let mut peak = 0.0_f32;
    while world.time() < 220. {
        for (i, (entry, interval)) in [(right, 4), (ramp, 8)].into_iter().enumerate() {
            let due = sent[i] * interval;
            if due < 180 && due as f32 <= world.time() {
                match world.spawn(vec![entry, exit]) {
                    Ok(_) => sent[i] += 1,
                    Err(SpawnError::Blocked) => (),
                    Err(SpawnError::InvalidRoute) => panic!("broken merge"),
                }
            }
        }
        let (_, braking) = run_for(&mut world, DT);
        peak = peak.max(braking);
        for trip in world.arrivals() {
            arrived[usize::from(trip.legs[0].edge == ramp)] += 1;
        }
        if world.tick() == (180. / DT) as u64 {
            println!("Motorway and ramp at 180s: {sent:?} started, {arrived:?} arrived");
            assert!(arrived[0] >= 36 && arrived[1] >= 18, "{arrived:?}");
        }
        if arrived == [45, 23] {
            break;
        }
    }
    println!(
        "Cleared at {:.1}s, peak braking {peak:.2} m/s²",
        world.time()
    );
    assert_eq!(arrived, [45, 23]);
    assert!(peak <= FIRM_BRAKING);
    assert_eq!(world.entries_without_room(), 0);
}

#[test]
fn motorway_drivers_make_room_only_when_it_helps_and_the_gap_is_safe() {
    let (mut world, right, ramp, exit) = motorway_merge();
    let left = world.graph.lane_beside(right, 1).unwrap();
    let inner = world.graph.lane_beside(exit, 1).unwrap();
    let at = world.graph.edge(right).lane_end() - 120.;
    let line = world.graph.edge(ramp).lane_end() - STOP_MARGIN;
    put(&mut world, vec![right, exit], at, 25.);
    let change = |world: &World| world.traffic().decide(right, 0).change;
    assert_eq!(change(&world), None, "empty ramp");
    put(&mut world, vec![ramp, exit], line, 0.);
    assert_eq!(change(&world), Some(left));

    // The player can feed the same exit from both motorway lanes.
    assert!(world.connect(left, exit, true));
    assert_eq!(change(&world), None, "moving left would not free the exit");
    assert!(world.connect(left, exit, false));
    assert_eq!(change(&world), Some(left));
    put(&mut world, vec![left, inner], at - 20., 30.);
    assert_eq!(change(&world), None, "would cut in on a faster car");
}
