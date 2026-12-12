//! Traffic at junctions with lights, signs and roundabouts.

use glam::Vec2;

use super::tests::{FULL_BRAKING, busy, edge_of, put, run_for, set_motion, wide_crossroads};
use super::*;
use crate::controls::{ALL_RED, AMBER, GREEN, LEAST_GREEN, Phase, Sign, Signal};
use crate::curve::Bezier;
use crate::editor;
use crate::graph::{Edit, Lanes, SegmentId};
use crate::junction;
use crate::roundabout;
use crate::route::shortest_route;
use crate::testing::{Crossroads, EAST, NORTH, SOUTH, WEST, crossroads};
use crate::turn_lanes;

fn middle_of(roads: &Crossroads) -> NodeId {
    roads.graph.edge(roads.into[0]).to
}

/// Where a vehicle is and how fast it goes, if it is still on the road.
fn motion(world: &World, id: Entity) -> Option<Motion> {
    world.entities.get::<&Motion>(id).ok().map(|motion| *motion)
}

/// Steps until the vehicle's front passes the end of the lane it starts on,
/// or it leaves the road. Returns the time it passed, and the slowest it
/// went within `near` metres before the end.
fn drive_to_junction(world: &mut World, id: Entity, lane_end: f32, near: f32) -> (f32, f32) {
    let mut slowest = f32::INFINITY;
    while world.time() < 300.0 {
        run_for(world, DT);
        let Some(motion) = motion(world, id) else {
            break;
        };
        let route = world.entities.get::<&Route>(id).unwrap().leg;
        if route > 0 || motion.pos > lane_end {
            return (world.time(), slowest);
        }
        if lane_end - motion.pos < near {
            slowest = slowest.min(motion.speed);
        }
    }
    panic!("never reached the junction");
}

#[test]
fn drivers_stop_on_red_and_go_on_green() {
    let roads = crossroads([10.0; 4]);
    let middle = middle_of(&roads);
    let route = roads.route(NORTH, SOUTH);
    let lane_end = roads.graph.edge(route[0]).lane_end();
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(middle, true, 0.0);
    // East and west go first.
    let lights = world
        .controls()
        .lights_now(world.graph(), middle, 0.0)
        .unwrap();
    assert_eq!(lights.signal(roads.go(NORTH, SOUTH)), Signal::Red);
    assert!(matches!(
        lights.signal(roads.go(WEST, EAST)),
        Signal::Green { protected: true }
    ));

    let id = put(&mut world, route, 100.0, 10.0);
    let (entered, slowest) = drive_to_junction(&mut world, id, lane_end, 5.0);
    let green_at = GREEN + AMBER + ALL_RED;
    assert!(entered >= green_at, "went in at {entered} s on red");
    assert!(entered < green_at + 5.0, "waited till {entered} s");
    assert!(slowest < CRAWL, "never stopped: {slowest} m/s");
}

#[test]
fn a_driver_too_close_to_stop_goes_on_amber() {
    let roads = crossroads([14.0; 4]);
    let middle = middle_of(&roads);
    let route = roads.route(WEST, EAST);
    let lane_end = roads.graph.edge(route[0]).lane_end();
    let mut world = World::new(roads.graph.clone());
    // Amber starts as the driver is 10 m from the line at 14 m/s.
    world
        .controls_mut()
        .set_lights(middle, true, -(GREEN - 0.05));
    let id = put(&mut world, route, lane_end - 10.0, 14.0);
    let (entered, slowest) = drive_to_junction(&mut world, id, lane_end, 10.0);
    assert!(entered < GREEN, "went in at {entered} s");
    assert!(slowest > 10.0, "braked to {slowest} m/s");
}

#[test]
fn a_permitted_left_turn_waits_for_oncoming_traffic() {
    let roads = crossroads([10.0; 4]);
    let middle = middle_of(&roads);
    let (left, oncoming) = (roads.route(WEST, NORTH), roads.route(EAST, WEST));
    let lane_end = roads.graph.edge(left[0]).lane_end();
    let mut world = World::new(roads.graph.clone());
    // East and west have green.
    world.controls_mut().set_lights(middle, true, 0.0);
    let turner = put(&mut world, left.clone(), lane_end - 0.6, 0.0);
    let straight = put(&mut world, oncoming, lane_end - 30.0, 10.0);
    // The turner may move up into the junction (art. 14.1), but not round
    // the turn.
    while edge_of(&world, turner) == Some(left[0]) {
        run_for(&mut world, DT);
    }
    let turned = world.time();
    // By then the oncoming car is through.
    let through = world
        .entities
        .get::<&Route>(straight)
        .map_or(true, |route| route.leg > 0);
    assert!(
        through,
        "turned left at {turned} s ahead of oncoming traffic"
    );
}

/// What the lights at `middle` show to `movement` now.
fn signal_now(world: &World, middle: NodeId, movement: Movement) -> Signal {
    let lights = world
        .controls()
        .lights_now(world.graph(), middle, world.time());
    lights.unwrap().signal(movement)
}

/// Whether a vehicle stands inside the junction at the end of `entry`.
fn stands_inside(world: &World, id: Entity, entry: EdgeId) -> bool {
    let lane_end = world.graph().edge(entry).lane_end();
    edge_of(world, id) == Some(entry)
        && motion(world, id).is_some_and(|motion| motion.pos > lane_end && motion.speed < CRAWL)
}

/// Runs a junction with lights for a cycle and on until `turn` has a green
/// that it shares with oncoming traffic, with `streams` spawned all the
/// while and the vehicles `held` kept standing where they are.
fn a_cycle_till_green_for(
    world: &mut World,
    turn: Movement,
    streams: &[Vec<EdgeId>],
    held: &[Entity],
) {
    let middle = world.graph().edge(turn.entry).to;
    let lights = world.controls().lights_now(world.graph(), middle, 0.0);
    let cycle: f32 = lights.unwrap().phases.iter().map(Phase::length).sum();
    let held: Vec<(Entity, f32)> = (held.iter())
        .map(|&id| (id, motion(world, id).unwrap().pos))
        .collect();
    while world.time() < cycle
        || signal_now(world, middle, turn) != (Signal::Green { protected: false })
    {
        assert!(world.time() < cycle * 2.0, "no shared green for {turn:?}");
        for stream in streams {
            let _ = world.spawn(stream.clone());
        }
        for &(id, pos) in &held {
            set_motion(world, id, pos, 0.0);
        }
        run_for(world, DT);
    }
}

#[test]
fn a_left_turner_waits_inside_the_junction_and_clears_it_on_red() {
    wait_inside_on_green(NORTH);
}

#[test]
fn a_u_turner_waits_inside_on_a_shared_green_and_lets_oncoming_cars_pass() {
    wait_inside_on_green(WEST);
}

fn wait_inside_on_green(to: usize) {
    // Art. 14.1 and 61.1: on green a driver turning left or back enters the
    // junction and waits there for a gap in oncoming traffic. When the
    // light turns they clear the junction, and cross traffic waits for
    // them.
    let roads = crossroads([13.9; 4]);
    let middle = middle_of(&roads);
    let turn = roads.go(WEST, to);
    let oncoming = roads.route(EAST, WEST);
    let lane_end = roads.graph.edge(turn.entry).lane_end();
    let mut world = World::new(roads.graph.clone());
    // East and west have green, with a steady stream from the east.
    world.controls_mut().set_lights(middle, true, 0.0);
    a_cycle_till_green_for(&mut world, turn, std::slice::from_ref(&oncoming), &[]);
    let turner = put(&mut world, roads.route(WEST, to), lane_end - 10.0, 0.0);
    // Cross traffic waiting at red for the next green.
    let across = roads.route(NORTH, SOUTH);
    let cross_end = roads.graph.edge(across[0]).lane_end();
    let crosser = put(&mut world, across.clone(), cross_end - 0.6, 0.0);
    let (mut waited_inside, mut passed_while_waiting) = (false, 0);
    while world.time() < 60.0 && edge_of(&world, turner) == Some(turn.entry) {
        let _ = world.spawn(oncoming.clone());
        let inside = stands_inside(&world, turner, turn.entry);
        if inside && matches!(signal_now(&world, middle, turn), Signal::Green { .. }) {
            waited_inside = true;
        }
        let gone_by = |world: &World| world.queues[oncoming[1].0 as usize].len();
        let before = gone_by(&world);
        run_for(&mut world, DT);
        if inside && gone_by(&world) > before {
            passed_while_waiting += 1;
        }
    }
    assert!(waited_inside, "never waited inside the junction on green");
    assert!(passed_while_waiting > 0, "oncoming traffic did not pass");
    assert_eq!(edge_of(&world, turner), Some(turn.exit), "still waiting");
    assert!(
        !matches!(signal_now(&world, middle, turn), Signal::Green { .. }),
        "turned on green through a steady stream"
    );
    // The crosser is still at its line, behind the one who cleared.
    assert_eq!(edge_of(&world, crosser), Some(across[0]));
    assert!(motion(&world, crosser).unwrap().pos <= cross_end);
}

#[test]
fn passing_a_waiting_u_turner_takes_two_spaces_on_the_exit() {
    let roads = crossroads([13.9; 4]);
    let turn = roads.go(WEST, WEST);
    let oncoming = roads.go(EAST, WEST);
    let mut world = World::new(roads.graph.clone());
    world
        .controls_mut()
        .set_lights(middle_of(&roads), true, 0.0);
    let start = roads.graph.edge(turn.exit).lane_start();
    let stopped = put(&mut world, vec![turn.exit], start + 14.0, 0.0);
    let at = world.traffic().waiting_place(turn).unwrap();
    let line = roads.graph.edge(turn.entry).lane_end();
    let driver = put(&mut world, roads.route(WEST, WEST), line + at, 0.0);
    world
        .entities
        .query_one_mut::<&mut GiveWay>(driver)
        .unwrap()
        .hold = Hold::Inside;

    let may_pass = |world: &World| {
        world
            .traffic()
            .room_to_leave(oncoming.entry, turn.exit, CRAWL, None)
    };
    assert!(!may_pass(&world));
    set_motion(&mut world, stopped, start + 20.0, 0.0);
    assert!(may_pass(&world));
}

#[test]
fn a_driver_still_before_the_line_stops_for_amber() {
    stop_at_amber(NORTH, false);
}

#[test]
fn a_u_turner_still_at_the_line_stops_for_amber() {
    stop_at_amber(WEST, false);
    stop_at_amber(WEST, true);
}

fn stop_at_amber(to: usize, protected: bool) {
    // Art. 61.1.2°: on amber a driver who can stop safely does not cross
    // the line, even when waiting for a gap.
    let roads = crossroads([13.9; 4]);
    let middle = middle_of(&roads);
    let turn = roads.go(WEST, to);
    let lane_end = roads.graph.edge(turn.entry).lane_end();
    let mut world = World::new(roads.graph.clone());
    // Amber for the west approach.
    world
        .controls_mut()
        .set_lights(middle, true, -(GREEN + 0.05));
    if protected {
        // A driver with a green to themselves never waits inside.
        world.edit_phases(middle, |phases| {
            phases[0].0.retain(|m| m.entry == turn.entry)
        });
    }
    assert_eq!(signal_now(&world, middle, turn), Signal::Amber);
    let turner = put(&mut world, roads.route(WEST, to), lane_end - 0.6, 0.0);
    while edge_of(&world, turner) == Some(turn.entry) && world.time() < 60.0 {
        let green = signal_now(&world, middle, turn) == Signal::Green { protected };
        run_for(&mut world, DT);
        let crossed = edge_of(&world, turner) != Some(turn.entry)
            || motion(&world, turner).is_some_and(|motion| motion.pos > lane_end);
        assert!(
            green || !crossed,
            "crossed the line at {} s on amber or red",
            world.time()
        );
    }
    assert_eq!(edge_of(&world, turner), Some(turn.exit));
}

#[test]
fn a_u_turner_too_close_to_stop_on_amber_lets_the_last_oncoming_car_pass() {
    let roads = crossroads([13.9; 4]);
    let middle = middle_of(&roads);
    let turn = roads.go(WEST, WEST);
    let line = roads.graph.edge(turn.entry).lane_end();
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(middle, true, -GREEN);
    let driver = put(&mut world, roads.route(WEST, WEST), line - 0.3, 1.8);
    let other = put(&mut world, roads.route(EAST, WEST), line - 10.0, 9.0);
    let (_, hardest) = run_for(&mut world, 2.5);
    assert!(hardest < FULL_BRAKING);
    assert!(stands_inside(&world, driver, turn.entry));
    assert_eq!(edge_of(&world, other), Some(turn.exit));
    run_for(&mut world, 6.0);
    assert_eq!(edge_of(&world, driver), Some(turn.exit));
}

#[test]
fn a_left_turner_on_their_way_in_when_the_light_turns_stops_at_the_waiting_place() {
    // Art. 14.1: one moving up into the junction to wait there, who is too
    // near the line to stop when amber comes, waits inside all the same. An
    // oncoming driver too near to stop for amber passes in front of them,
    // and nobody has to stop dead.
    let roads = crossroads([13.9; 4]);
    let middle = middle_of(&roads);
    let left = roads.go(WEST, NORTH);
    let lane_end = roads.graph.edge(left.entry).lane_end();
    let oncoming = roads.route(EAST, WEST);
    let oncoming_end = roads.graph.edge(oncoming[0]).lane_end();
    // Amber comes at each step in turn as the turner nears the line.
    for steps in 1..=12 {
        let amber_in = steps as f32 * DT;
        let mut world = World::new(roads.graph.clone());
        world
            .controls_mut()
            .set_lights(middle, true, -(GREEN - amber_in));
        let turner = put(&mut world, roads.route(WEST, NORTH), lane_end - 1.5, 1.5);
        put(
            &mut world,
            oncoming.clone(),
            oncoming_end - 4.0 - 8.0 * amber_in,
            8.0,
        );
        let (_, hardest) = run_for(&mut world, 5.0);
        assert!(
            hardest < FULL_BRAKING,
            "amber in {amber_in} s: braked at {hardest} m/s²"
        );
        assert_eq!(
            edge_of(&world, turner),
            Some(left.entry),
            "amber in {amber_in} s"
        );
    }
}

#[test]
fn opposing_left_turners_wait_inside_nose_to_nose_and_turn_together() {
    // Art. 19.3: each gives way to oncoming traffic, not to each other:
    // they pass in front of each other, as their paths do not cross.
    let (graph, arms) = wide_crossroads();
    let middle = graph.edge(arms[0].0[0]).to;
    let (east, west) = (&arms[EAST], &arms[WEST]);
    let (north, south) = (&arms[NORTH], &arms[SOUTH]);
    let lefts = [vec![west.0[1], north.1[1]], vec![east.0[1], south.1[1]]];
    let streams = [vec![west.0[0], east.1[0]], vec![east.0[0], west.1[0]]];
    let mut world = World::new(graph);
    world.controls_mut().set_lights(middle, true, 0.0);
    let turners = lefts.clone().map(|route| {
        let lane_end = world.graph().edge(route[0]).lane_end();
        put(&mut world, route, lane_end - 10.0, 0.0)
    });
    let left = Movement {
        entry: lefts[0][0],
        exit: lefts[0][1],
    };
    a_cycle_till_green_for(&mut world, left, &streams, &turners);
    let mut both_inside = false;
    let mut turned = [None; 2];
    let start = world.time();
    while world.time() < start + 60.0 && turned.contains(&None) {
        for stream in &streams {
            let _ = world.spawn(stream.clone());
        }
        let inside = [0, 1].map(|k| stands_inside(&world, turners[k], lefts[k][0]));
        both_inside |= inside == [true, true];
        run_for(&mut world, DT);
        for k in 0..2 {
            if turned[k].is_none() && edge_of(&world, turners[k]) != Some(lefts[k][0]) {
                turned[k] = Some(world.time());
            }
        }
    }
    assert!(both_inside, "never both waited inside");
    let [Some(a), Some(b)] = turned else {
        panic!("did not both turn: {turned:?}");
    };
    assert!((a - b).abs() < 2.0, "turned at {a} s and {b} s");
}

#[test]
fn a_left_turner_does_not_move_into_the_junction_with_no_room_beyond() {
    wait_for_room(NORTH);
}

#[test]
fn a_u_turner_stays_out_when_the_exit_is_blocked() {
    wait_for_room(WEST);
}

fn wait_for_room(to: usize) {
    // Art. 14.2: even on green, a driver does not go into a junction where
    // they would have to stop in the way of cross traffic.
    let roads = crossroads([13.9; 4]);
    let middle = middle_of(&roads);
    let turn = roads.go(WEST, to);
    let lane_end = roads.graph.edge(turn.entry).lane_end();
    let exit = turn.exit;
    let pos = roads.graph.edge(exit).lane_start() + VEHICLE_LENGTH + 3.0;
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_lights(middle, true, 0.0);
    let broken_down = put(&mut world, vec![exit], pos, 0.0);
    let turner = put(&mut world, roads.route(WEST, to), lane_end - 10.0, 0.0);
    // Through the first green, before oncoming traffic comes.
    while world.time() < GREEN {
        let _ = world.spawn(roads.route(EAST, WEST));
        set_motion(&mut world, broken_down, pos, 0.0);
        run_for(&mut world, DT);
        let at = motion(&world, turner).unwrap().pos;
        assert!(at <= lane_end, "went {} m into the junction", at - lane_end);
    }
}

#[test]
fn busy_crossroads_with_lights_never_overlap_or_cross_and_all_arrive() {
    let (graph, arms) = wide_crossroads();
    let middle = graph.edge(arms[0].0[0]).to;
    let mut world = World::new(graph);
    world.controls_mut().set_lights(middle, true, 0.0);
    // From each arm, straight on and right from the kerb lane, and left
    // from the inner one. The arms go round the compass clockwise.
    let routes: Vec<Vec<EdgeId>> = (0..4)
        .flat_map(|from| {
            let (ahead, right, left) = ((from + 2) % 4, (from + 3) % 4, (from + 1) % 4);
            [
                vec![arms[from].0[0], arms[ahead].1[0]],
                vec![arms[from].0[0], arms[right].1[0]],
                vec![arms[from].0[1], arms[left].1[0]],
            ]
        })
        .collect();
    let (spawned, hardest_braking) = busy(&mut world, &routes, 200.0);
    assert!(spawned > 100, "only {spawned} drove");
    assert!(
        hardest_braking < FULL_BRAKING,
        "braked at {hardest_braking} m/s²"
    );
}

/// Which of two drivers, each going from one arm of a crossroads to
/// another as `ways` gives them, gets into the junction first, with `sign`
/// on the road from the south: 0 for the first, 1 for the second.
fn first_through(ways: [(usize, usize); 2], sign: Option<Sign>) -> usize {
    let roads = crossroads([10.0; 4]);
    let middle = middle_of(&roads);
    let south_road = roads.graph.edge(roads.into[SOUTH]).segment;
    let lane_end = roads.graph.edge(roads.into[WEST]).lane_end();
    let mut world = World::new(roads.graph.clone());
    world.controls_mut().set_sign(middle, south_road, sign);
    let [a, b] =
        ways.map(|(from, to)| put(&mut world, roads.route(from, to), lane_end - 40.0, 8.0));
    while world.time() < 60.0 {
        run_for(&mut world, DT);
        let into = |id| {
            let route = world
                .entities
                .get::<&Route>(id)
                .map_or(1, |route| route.leg);
            route > 0 || motion(&world, id).is_some_and(|motion| motion.pos > lane_end)
        };
        match (into(a), into(b)) {
            (true, false) => return 0,
            (false, true) => return 1,
            (true, true) => panic!("both went in together"),
            _ => {}
        }
    }
    panic!("neither went");
}

#[test]
fn signs_change_who_gives_way() {
    // Driving east, the driver from the south is on the right.
    let ways = [(WEST, EAST), (SOUTH, NORTH)];
    assert_eq!(first_through(ways, None), 1);
    assert_eq!(first_through(ways, Some(Sign::Yield)), 0);
    assert_eq!(first_through(ways, Some(Sign::Stop)), 0);
}

#[test]
fn with_stop_and_yield_signs_the_left_turner_waits_for_oncoming_traffic() {
    for (west, east) in [(Sign::Stop, Sign::Yield), (Sign::Yield, Sign::Stop)] {
        let roads = crossroads([10.0; 4]);
        let middle = middle_of(&roads);
        let mut world = World::new(roads.graph.clone());
        for (arm, sign) in [(WEST, west), (EAST, east)] {
            let road = roads.graph.edge(roads.into[arm]).segment;
            world.controls_mut().set_sign(middle, road, Some(sign));
        }

        let lane_end = roads.graph.edge(roads.into[WEST]).lane_end();
        let left = put(&mut world, roads.route(EAST, SOUTH), lane_end - 40.0, 8.0);
        let ahead = put(&mut world, roads.route(WEST, EAST), lane_end - 40.0, 8.0);
        let (_, ahead_speed) = drive_to_junction(&mut world, ahead, lane_end, AT_THE_LINE);
        assert_eq!(edge_of(&world, left), Some(roads.into[EAST]));
        assert!(motion(&world, left).unwrap().pos <= lane_end);
        let (_, left_speed) = drive_to_junction(&mut world, left, lane_end, AT_THE_LINE);
        let stop_speed = if west == Sign::Stop {
            ahead_speed
        } else {
            left_speed
        };
        assert!(stop_speed < CRAWL, "never stopped: {stop_speed} m/s");
    }
}

#[test]
fn a_driver_making_a_u_turn_gives_way_whatever_the_rules_and_signs() {
    // Art. 12.4: a U-turn is a manoeuvre, and the driver making it gives
    // way to everyone. Driving east, the driver from the north is on the
    // left, and the driver from the south has a sign.
    let u_turn = (WEST, WEST);
    assert_eq!(first_through([u_turn, (NORTH, WEST)], None), 1);
    for sign in [Sign::Yield, Sign::Stop] {
        assert_eq!(first_through([u_turn, (SOUTH, WEST)], Some(sign)), 1);
    }
}

#[test]
fn a_driver_who_cannot_make_a_u_turn_for_a_stream_that_never_ends_goes_another_way() {
    // Art. 12.4 has the driver making a U-turn give way to the stream from
    // the east into the lane they turn into. When it never ends, they go
    // round another way, as a driver would round the block.
    let roads = crossroads([10.0; 4]);
    let lane_end = roads.graph.edge(roads.into[WEST]).lane_end();
    let mut world = World::new(roads.graph.clone());
    let stream = roads.route(EAST, WEST);
    let flow = |world: &mut World| {
        let _ = world.spawn(stream.clone());
        run_for(world, DT);
    };
    while world.time() < 30.0 {
        flow(&mut world);
    }
    let u_turn = roads.route(WEST, WEST);
    let driver = put(&mut world, u_turn.clone(), lane_end - STOP_MARGIN, 0.0);
    while edge_of(&world, driver) == Some(u_turn[0]) {
        assert!(world.time() < 90.0, "the driver never went");
        flow(&mut world);
    }
    assert_ne!(edge_of(&world, driver), Some(u_turn[1]));
}

#[test]
fn a_stop_sign_brings_drivers_to_a_stand_with_no_one_about() {
    let slowest = |sign| {
        let roads = crossroads([10.0; 4]);
        let middle = middle_of(&roads);
        let route = roads.route(WEST, EAST);
        let lane_end = roads.graph.edge(route[0]).lane_end();
        let road = roads.graph.edge(route[0]).segment;
        let mut world = World::new(roads.graph.clone());
        world.controls_mut().set_sign(middle, road, sign);
        let id = put(&mut world, route, 50.0, 10.0);
        drive_to_junction(&mut world, id, lane_end, 3.0).1
    };
    assert!(slowest(Some(Sign::Stop)) < CRAWL);
    assert!(slowest(Some(Sign::Yield)) > 5.0);
}

/// A crossroads with a roundabout in the middle, with yield signs where
/// the roads come in, and every route from one arm to another.
fn roundabout_town() -> (World, Vec<Vec<EdgeId>>) {
    ring_town(crossroads([14.0; 4]).graph, 1)
}

/// The same round the middle of `graph`, with `lanes` lanes on the ring.
pub(super) fn ring_town(graph: Graph, lanes: u8) -> (World, Vec<Vec<EdgeId>>) {
    let mut world = World::new(graph);
    // Two lanes is the tool's own two-lane ring; three is widened by hand.
    let size = match lanes {
        2 => roundabout::Size::Large,
        _ => roundabout::Size::Medium,
    };
    let plan = roundabout::plan(world.graph(), Vec2::ZERO, 5.0, size);
    let entries = world.edit(|graph| roundabout::build(graph, &plan));
    let ring_nodes: Vec<NodeId> = entries.iter().map(|&(node, _)| node).collect();
    for (node, road) in entries {
        world.controls_mut().set_sign(node, road, Some(Sign::Yield));
    }
    if lanes > size.lanes().forward {
        world.edit(|graph| {
            let ring: Vec<SegmentId> = (graph.live_segments())
                .filter(|&road| {
                    let road = graph.segment(road);
                    ring_nodes.contains(&road.from) && ring_nodes.contains(&road.to)
                })
                .collect();
            let mut edit = Edit::default();
            for road in ring {
                let old = graph.segment(road).clone();
                graph.remove_segment(road);
                edit.removed_segments.push(road);
                let wide = Lanes::one_way(lanes);
                let (from, to) = (old.from, old.to);
                let new = graph.add_segment_with(from, to, old.curve, old.speed_limit, wide);
                edit.added_segments.push(new);
            }
            (edit, ())
        });
    }
    let graph = world.graph();
    let ends: Vec<NodeId> = (graph.live_nodes())
        .filter(|&node| graph.segments_at(node).len() == 1)
        .collect();
    let routes = ends
        .iter()
        .flat_map(|&from| {
            ends.iter()
                .filter(move |&&to| to != from)
                .map(move |&to| (from, to))
        })
        .map(|(from, to)| {
            shortest_route(graph, from, to, |edge| graph.free_flow_time(edge)).unwrap()
        })
        .collect();
    (world, routes)
}

#[test]
fn roundabout_entries_yield_to_the_ring() {
    let (world, _) = roundabout_town();
    let graph = world.graph();
    let mut checked = 0;
    for (node, road, sign) in world.controls().signs(graph) {
        assert_eq!(sign, Sign::Yield);
        let way_in = graph
            .segment(road)
            .edges()
            .find(|&e| graph.edge(e).to == node)
            .unwrap();
        let ring_in = graph
            .in_edges(node)
            .iter()
            .copied()
            .find(|&e| graph.edge(e).segment != road)
            .unwrap();
        for turn in graph.turns(way_in) {
            let joining = Movement {
                entry: way_in,
                exit: turn.exit,
            };
            for ring_turn in graph.turns(ring_in) {
                let going_round = Movement {
                    entry: ring_in,
                    exit: ring_turn.exit,
                };
                if junction::conflict(graph, joining, going_round) {
                    assert!(world.controls().gives_way(graph, joining, going_round));
                    assert!(!world.controls().gives_way(graph, going_round, joining));
                    checked += 1;
                }
            }
        }
    }
    assert!(checked >= 4, "only {checked} conflicts");
}

#[test]
fn busy_roundabout_never_overlaps_or_crosses_and_all_arrive() {
    let (mut world, routes) = roundabout_town();
    let (spawned, hardest_braking) = busy(&mut world, &routes, 200.0);
    assert!(spawned > 100, "only {spawned} drove");
    assert!(
        hardest_braking < FULL_BRAKING,
        "braked at {hardest_braking} m/s²"
    );
}

/// The longest way through a ring town: in from an arm, three lanes
/// of the ring, and out.
fn round_the_ring(routes: &[Vec<EdgeId>]) -> Vec<EdgeId> {
    let longest = routes.iter().max_by_key(|route| route.len()).unwrap();
    assert_eq!(longest.len(), 5);
    longest.clone()
}

/// The route in from a road onto the last ring lane of `ring`.
fn joining<'r>(routes: &'r [Vec<EdgeId>], ring: &[EdgeId]) -> &'r Vec<EdgeId> {
    routes
        .iter()
        .find(|route| route[1] == ring[3] && route[0] != ring[2])
        .unwrap()
}

/// Whether a vehicle held back for the junction ahead in the last step.
fn holding_back(world: &World, id: Entity) -> bool {
    (world.entities.get::<&GiveWay>(id)).is_ok_and(|give_way| give_way.hold.holds_back())
}

/// Steps `world` until `id` is on `edge` or has left the road, and returns
/// the time. Panics if a driver in `never_held` holds back on the way.
fn time_onto(world: &mut World, id: Entity, edge: EdgeId, never_held: &[Entity]) -> f32 {
    while world.time() < 120.0 {
        run_for(world, DT);
        for &other in never_held {
            let held = holding_back(world, other);
            assert!(!held, "a driver on the ring held back at {}", world.time());
        }
        if edge_of(world, id).is_none_or(|now| now == edge) {
            return world.time();
        }
    }
    panic!("never got there");
}

/// Checks that a driver standing at the line on the way in, in lane
/// `lane`, waits for one in the same lane of the ring who is still two
/// ring lanes back, and that the one on the ring is not slowed.
fn coming_in_waits_for_one_still_on_the_ring_lane_before(
    town: impl Fn() -> (World, Vec<Vec<EdgeId>>),
    lane: usize,
) {
    let (world, routes) = town();
    let ring = round_the_ring(&routes);
    let in_lane = |route: &[EdgeId]| -> Vec<EdgeId> {
        route
            .iter()
            .map(|&edge| lane_of(&world, edge, lane))
            .collect()
    };
    // One goes round from the first ring lane, two lanes back from where the
    // other comes in from their road onto the third. In the outer lane they
    // go on out; inner lanes lead only round.
    let going_round = if lane == 0 {
        ring[1..].to_vec()
    } else {
        in_lane(&ring[1..4])
    };
    let joining = joining(&routes, &ring);
    let joining = if lane == 0 {
        joining.clone()
    } else {
        in_lane(&joining[..2])
    };
    drop(world);
    let ring_car_reaches = |with_joining: bool| {
        let (mut world, _) = town();
        let graph = world.graph();
        let first = graph.edge(going_round[0]);
        let (start, speed) = (first.lane_end() - 15.0, first.speed_limit);
        let way_in_end = graph.edge(joining[0]).lane_end();
        let round = put(&mut world, going_round.clone(), start, speed);
        let comes_in =
            with_joining.then(|| put(&mut world, joining.clone(), way_in_end - 1.0, 0.0));
        let at = time_onto(&mut world, round, going_round[2], &[round]);
        let in_yet = comes_in.is_some_and(|id| edge_of(&world, id) != Some(joining[0]));
        (at, in_yet)
    };
    let (alone, _) = ring_car_reaches(false);
    let (shared, came_in_first) = ring_car_reaches(true);
    assert!(!came_in_first, "the driver coming in went first");
    assert_eq!(shared, alone, "the driver on the ring was slowed");
}

#[test]
fn a_driver_coming_in_waits_for_one_still_on_the_ring_lane_before() {
    coming_in_waits_for_one_still_on_the_ring_lane_before(roundabout_town, 0);
}

#[test]
fn on_a_wide_ring_a_driver_coming_in_waits_for_one_in_any_lane() {
    for lanes in [2, 3] {
        for lane in 0..2 {
            coming_in_waits_for_one_still_on_the_ring_lane_before(
                || wide_roundabout_town(lanes),
                lane,
            );
        }
    }
}

#[test]
fn busy_ways_in_do_not_slow_the_ring() {
    let (_, routes) = roundabout_town();
    let ring = round_the_ring(&routes);
    // Every other way in that joins the ring lanes this route drives.
    let joining: Vec<Vec<EdgeId>> = routes
        .iter()
        .filter(|route| route[0] != ring[0] && ring[2..4].contains(&route[1]))
        .cloned()
        .collect();
    assert!(!joining.is_empty());
    let ring_times = |with_joining: bool| {
        let (mut world, _) = roundabout_town();
        let mut ring_ids = Vec::new();
        let mut times = Vec::new();
        while world.time() < 400.0 {
            if world.time() < 120.0 {
                // Every 8 s: gaps long enough for others to come in.
                if world.tick.is_multiple_of(80) {
                    ring_ids.push(world.spawn(ring.clone()).unwrap());
                }
                if with_joining {
                    for route in &joining {
                        let _ = world.spawn(route.clone());
                    }
                }
            }
            run_for(&mut world, DT);
            for &id in &ring_ids {
                let on_ring = edge_of(&world, id).is_some_and(|edge| ring[1..4].contains(&edge));
                let held = on_ring && holding_back(&world, id);
                assert!(!held, "a driver on the ring held back at {}", world.time());
            }
            times.extend(
                world
                    .arrivals()
                    .iter()
                    .filter(|arrival| ring_ids.contains(&arrival.vehicle))
                    .map(|arrival| arrival.travel_time),
            );
        }
        assert_eq!(world.vehicle_count(), 0, "vehicles left on the road");
        times
    };
    let alone = ring_times(false);
    let shared = ring_times(true);
    assert_eq!(alone.len(), shared.len());
    let worst = alone
        .iter()
        .zip(&shared)
        .map(|(alone, shared)| shared - alone)
        .fold(0.0, f32::max);
    // One who comes in well ahead is followed, which may cost a little.
    assert!(worst < 1.0, "a driver on the ring lost {worst} s");
}

#[test]
fn a_driver_with_a_yield_sign_does_not_go_before_one_on_the_ring_who_waited_for_room() {
    let (mut world, routes) = roundabout_town();
    let ring = round_the_ring(&routes);
    let joining = joining(&routes, &ring).clone();
    let way_in = joining[0];
    let graph = world.graph();
    let lane_out = graph.edge(ring[3]);
    let blocked_at = lane_out.lane_start() + VEHICLE_LENGTH + 1.0;
    let (ring_end, speed) = (
        graph.edge(ring[2]).lane_end(),
        graph.edge(ring[2]).speed_limit,
    );
    let way_in_end = graph.edge(joining[0]).lane_end();
    // One standing on the lane both make for leaves no room there.
    let blocker = put(&mut world, ring[3..].to_vec(), blocked_at, 0.0);
    // The driver coming in is at the line first; the one on the ring comes
    // up to it and stops there too, for room.
    let comes_in = put(&mut world, joining, way_in_end - 1.0, 0.0);
    let round = put(&mut world, ring[2..].to_vec(), ring_end - 20.0, speed);
    let mut stood_for = 0.0;
    while stood_for < 2.0 {
        assert!(world.time() < 60.0, "the driver on the ring never stopped");
        set_motion(&mut world, blocker, blocked_at, 0.0);
        run_for(&mut world, DT);
        let at = motion(&world, round).unwrap();
        stood_for = if at.speed < CRAWL && ring_end - at.pos < AT_THE_LINE {
            stood_for + DT
        } else {
            0.0
        };
    }
    assert_eq!(edge_of(&world, comes_in), Some(way_in));
    // Room comes back.
    time_onto(&mut world, round, ring[3], &[]);
    assert_eq!(
        edge_of(&world, comes_in),
        Some(way_in),
        "the driver coming in went first"
    );
}

#[test]
fn one_turning_onto_an_empty_lane_leaves_room_for_the_next() {
    let (mut world, routes) = roundabout_town();
    let ring = round_the_ring(&routes);
    let graph = world.graph();
    let (end, speed) = (
        graph.edge(ring[1]).lane_end(),
        graph.edge(ring[1]).speed_limit,
    );
    let first = put(&mut world, ring[1..].to_vec(), end - 5.0, speed);
    let next = put(&mut world, ring[1..].to_vec(), end - 20.0, speed);
    time_onto(&mut world, next, ring[2], &[first, next]);
}

/// `roundabout_town` with roads of two lanes each way, and `lanes` lanes
/// on the ring.
pub(super) fn wide_roundabout_town(lanes: u8) -> (World, Vec<Vec<EdgeId>>) {
    ring_town(wide_crossroads().0, lanes)
}

/// The lane of `lane`'s road `k` lanes from the kerb.
fn lane_of(world: &World, lane: EdgeId, k: usize) -> EdgeId {
    world.graph().lanes_beside(lane)[k]
}

#[test]
fn no_solid_line_parts_the_lanes_of_a_ring() {
    // Before each way off a ring with two lanes, the lane by its kerb turns
    // off and the other goes round. Drivers on a ring move over to leave
    // it, so no solid line parts its lanes (art. 72.2 is for the roads
    // into a junction).
    let (world, _) = wide_roundabout_town(2);
    let graph = world.graph();
    let mut differ = false;
    for road in graph.live_segments() {
        if roundabout::is_ring(graph, road) {
            let lanes = &graph.segment(road).forward;
            differ |= graph.arrows(lanes[0]) != graph.arrows(lanes[1]);
            assert_eq!(lanes::solid_line(graph, lanes[0], lanes[1]), 0.0);
        }
    }
    assert!(differ, "the lanes of the ring lead the same ways");
}

#[test]
fn on_a_wide_ring_one_taking_the_first_way_out_keeps_to_the_outer_lane() {
    for lanes in [2, 3] {
        let (mut world, routes) = wide_roundabout_town(lanes);
        let first_out = routes.iter().find(|route| route.len() == 3).unwrap();
        let ring_lane = first_out[1];
        // Starts in the inner lane of the road in.
        let mut route = first_out.clone();
        route[0] = lane_of(&world, route[0], 1);
        let id = put(&mut world, route, 100.0, 10.0);
        let mut on_ring = false;
        while let Some(edge) = edge_of(&world, id) {
            assert!(world.time() < 120.0, "never got out");
            if world.graph().edge(edge).segment == world.graph().edge(ring_lane).segment {
                on_ring = true;
                assert_eq!(
                    world.graph().edge(edge).lane,
                    0,
                    "in an inner lane of the ring"
                );
            }
            run_for(&mut world, DT);
        }
        assert!(on_ring);
    }
}

#[test]
fn on_a_wide_ring_one_going_further_moves_out_and_leaves_from_the_outer_lane() {
    for lanes in [2, 3] {
        let (mut world, routes) = wide_roundabout_town(lanes);
        let ring = round_the_ring(&routes);
        let graph = world.graph();
        let speed = graph.edge(ring[1]).speed_limit;
        let start = graph.edge(ring[1]).lane_start() + VEHICLE_LENGTH + 1.0;
        let last_ring_lane = graph.edge(ring[3]).segment;
        // In the inner lane of the first ring lane, with one level with
        // them in the outer lane, both going round to the third way out.
        let mut inner = ring[1..].to_vec();
        inner[0] = lane_of(&world, inner[0], 1);
        let id = put(&mut world, inner, start, speed);
        put(&mut world, ring[1..].to_vec(), start, speed);
        let (mut lane_on_last, mut legs) = (None, None);
        while world.vehicle_count() > 0 {
            assert!(world.time() < 120.0, "never got out");
            if let Some(edge) = edge_of(&world, id)
                && world.graph().edge(edge).segment == last_ring_lane
            {
                lane_on_last = Some(world.graph().edge(edge).lane);
            }
            // Neither moving over nor letting them in takes more than firm
            // braking.
            let (_, braking) = run_for(&mut world, DT);
            assert!(braking <= FIRM_BRAKING, "braked at {braking} m/s²");
            if let Some(arrival) = world
                .arrivals()
                .iter()
                .find(|arrival| arrival.vehicle == id)
            {
                legs = Some(arrival.legs.len());
            }
        }
        assert_eq!(lane_on_last, Some(0), "left from an inner lane");
        // Three ring lanes and the way out: not once more round.
        assert_eq!(legs, Some(4), "went round again");
    }
}

/// Every route of a wide roundabout town, from both lanes of the road in.
fn from_both_lanes(world: &World, routes: &[Vec<EdgeId>]) -> Vec<Vec<EdgeId>> {
    routes
        .iter()
        .flat_map(|route| {
            (0..2).map(move |k| {
                let mut route = route.clone();
                route[0] = lane_of(world, route[0], k);
                route
            })
        })
        .collect()
}

#[test]
fn busy_wide_rings_never_overlap_or_cross_and_all_arrive() {
    for lanes in [2, 3] {
        let (mut world, routes) = wide_roundabout_town(lanes);
        let routes = from_both_lanes(&world, &routes);
        let (spawned, hardest_braking) = busy(&mut world, &routes, 200.0);
        assert!(spawned > 150, "only {spawned} drove on {lanes} lanes");
        assert!(
            hardest_braking < FULL_BRAKING,
            "braked at {hardest_braking} m/s² on {lanes} lanes"
        );
    }
}

#[test]
fn controls_carry_over_cut_roads_and_come_back_with_undo() {
    let roads = crossroads([10.0; 4]);
    let middle = middle_of(&roads);
    let road = |k: usize| roads.graph.edge(roads.into[k]).segment;
    let (south, north, east, west) = (road(SOUTH), road(NORTH), road(EAST), road(WEST));
    let mut world = World::new(roads.graph.clone());
    world
        .controls_mut()
        .set_sign(middle, west, Some(Sign::Stop));
    world.controls_mut().set_lights(middle, true, 0.0);
    let lead = world.controls().phases(world.graph(), middle)[0].key;
    assert_eq!(lead.road, east);
    world.controls_mut().set_green(middle, lead, 30.0);

    // A road across the east and the west arms cuts both in two.
    let cross = |x: f32| Bezier::straight(Vec2::new(x, -60.0), Vec2::new(x, 60.0));
    world.edit(|graph| {
        let pieces = [cross(100.0), cross(-100.0)];
        (
            editor::build_layout(graph, &pieces, 10.0, Lanes::default()),
            (),
        )
    });
    let graph = world.graph();
    assert!(!graph.segment_is_live(east) && !graph.segment_is_live(west));
    let new_west = graph
        .segments_at(middle)
        .into_iter()
        .find(|&s| graph.segment(s).direction_from(middle).x < -0.9)
        .unwrap();
    assert_eq!(
        world.controls().sign_kept(graph, middle, new_west),
        Some(Sign::Stop)
    );
    let phases = world.controls().phases(graph, middle);
    assert_eq!(phases.len(), 2);
    assert_eq!(phases[0].green, 30.0);

    // Down to two roads, lights do nothing; undone, they are back.
    world.edit(|graph| (editor::demolish(graph, north), ()));
    assert!(world.controls().has_lights(world.graph(), middle));
    world.edit(|graph| (editor::demolish(graph, south), ()));
    assert!(!world.controls().has_lights(world.graph(), middle));
    assert!(
        world
            .controls()
            .lights_now(world.graph(), middle, 1.0)
            .is_none()
    );
    world.undo();
    assert!(world.controls().has_lights(world.graph(), middle));
    world.undo();
    world.undo();
    assert_eq!(
        world.controls().sign_kept(world.graph(), middle, west),
        Some(Sign::Stop)
    );
    assert_eq!(
        world.controls().sign_kept(world.graph(), middle, new_west),
        None
    );
    assert_eq!(
        world.controls().phases(world.graph(), middle)[0].green,
        30.0
    );
}

#[test]
fn controls_adapt_to_upgraded_roads_and_come_back_with_undo() {
    use crate::town::Town;
    use crate::upgrade::{self, Pick};

    let (graph, arms) = wide_crossroads();
    let road = |arm: usize| graph.edge(arms[arm].0[0]).segment;
    let (east, north) = (road(EAST), road(NORTH));
    let middle = graph.edge(arms[0].0[0]).to;
    let speed = graph.segment(east).speed_limit;
    let mut world = World::new(graph);
    for road in [east, north] {
        world
            .controls_mut()
            .set_sign(middle, road, Some(Sign::Stop));
    }
    world.controls_mut().set_lights(middle, true, 0.0);
    let phases = world.controls().phases(world.graph(), middle);
    let north_south = phases
        .iter()
        .find(|phase| !phase.key.left_turns && phase.roads.contains(&north))
        .unwrap()
        .key;
    world.controls_mut().set_green(middle, north_south, 30.0);
    let upgrade = |world: &mut World, segment, forward, lanes| {
        let picks = [Pick { segment, forward }];
        let plan = upgrade::plan(world.graph(), &Town::new(), 1000, &picks, lanes, speed);
        assert!(upgrade::build(world, &plan), "{:?}", plan.problem);
    };

    // The north road widened: its sign and its green stay with it.
    upgrade(&mut world, north, None, Lanes::two_way(3));
    // The east road made one-way out of the junction: nothing comes in
    // from the east, so its sign goes, and the lights only time the roads
    // that still come in.
    upgrade(&mut world, east, Some(false), Lanes::one_way(1));
    let graph = world.graph();
    let now_at = |from: Vec2| {
        (graph.segments_at(middle).into_iter())
            .find(|&s| graph.segment(s).direction_from(middle).dot(from) > 0.9)
            .unwrap()
    };
    let (new_north, new_east) = (now_at(Vec2::NEG_Y), now_at(Vec2::X));
    assert!(!graph.segment_is_live(north) && !graph.segment_is_live(east));
    let controls = world.controls();
    assert_eq!(
        controls.sign_kept(graph, middle, new_north),
        Some(Sign::Stop)
    );
    assert_eq!(controls.sign_kept(graph, middle, new_east), None);
    let phases = controls.phases(graph, middle);
    for phase in &phases {
        for (movement, _) in &phase.movements {
            assert!(graph.edge_is_live(movement.entry) && graph.edge_is_live(movement.exit));
            assert_ne!(graph.edge(movement.entry).segment, new_east);
        }
    }
    let green_of = |phases: &[crate::controls::Phase], road| {
        (phases.iter())
            .find(|phase| !phase.key.left_turns && phase.roads.contains(&road))
            .unwrap()
            .green
    };
    assert_eq!(green_of(&phases, new_north), 30.0);
    // Traffic still flows through the lights.
    let (west_in, south_out) = (arms[WEST].0[0], arms[SOUTH].1[0]);
    world.spawn(vec![west_in, south_out]).unwrap();
    run_for(&mut world, 120.0);
    assert_eq!(world.vehicle_count(), 0);

    world.undo();
    world.undo();
    let (graph, controls) = (world.graph(), world.controls());
    assert_eq!(controls.sign_kept(graph, middle, east), Some(Sign::Stop));
    assert_eq!(controls.sign_kept(graph, middle, north), Some(Sign::Stop));
    assert_eq!(green_of(&controls.phases(graph, middle), north), 30.0);
    assert!(
        controls
            .phases(graph, middle)
            .iter()
            .any(|p| p.roads.contains(&east))
    );
}

/// The lanes `lane` is joined to at its end.
fn exits(world: &World, lane: EdgeId) -> Vec<EdgeId> {
    let graph = world.graph();
    graph.turns(lane).iter().map(|turn| turn.exit).collect()
}

#[test]
fn connections_chosen_lane_by_lane_route_drivers_and_drop_when_the_junction_changes() {
    use crate::town::Town;
    use crate::upgrade::{self, Pick};

    let (graph, arms) = wide_crossroads();
    let middle = graph.edge(arms[0].0[0]).to;
    let (west_kerb, west_inner) = (arms[WEST].0[0], arms[WEST].0[1]);
    let north_out = &arms[NORTH].1;
    let mut world = World::new(graph);
    // By the rule the inner lane turns left; the kerb lane does not.
    assert!(
        exits(&world, west_inner)
            .iter()
            .any(|e| north_out.contains(e))
    );
    assert!(
        !exits(&world, west_kerb)
            .iter()
            .any(|e| north_out.contains(e))
    );

    // Left from the kerb lane instead, into the far lane of the north road.
    assert!(world.connect(west_kerb, north_out[1], true));
    for &exit in north_out {
        world.connect(west_inner, exit, false);
    }
    assert_eq!(
        exits(&world, west_kerb)
            .iter()
            .filter(|e| north_out.contains(e))
            .count(),
        1
    );
    assert!(
        !exits(&world, west_inner)
            .iter()
            .any(|e| north_out.contains(e))
    );
    // The last way out of a road cannot be parted.
    let south_in = &arms[SOUTH].0;
    for &lane in south_in {
        for exit in exits(&world, lane) {
            world.connect(lane, exit, false);
        }
    }
    assert!(
        south_in
            .iter()
            .map(|&lane| exits(&world, lane).len())
            .sum::<usize>()
            >= 1
    );

    // A driver starting in the inner lane moves over to the kerb lane to
    // turn left.
    let id = world.spawn(vec![west_inner, north_out[0]]).unwrap();
    let mut was_in_kerb_lane = false;
    while world.vehicle_count() > 0 && world.time() < 120.0 {
        run_for(&mut world, DT);
        if let Ok(route) = world.entities.get::<&Route>(id) {
            was_in_kerb_lane |= route.edge() == west_kerb;
        }
    }
    assert_eq!(world.vehicle_count(), 0);
    assert!(was_in_kerb_lane);

    // The north road rebuilt wider: the junction is not the same, and the
    // rule joins its lanes again. Undone, the connections are back.
    let north = world.graph().edge(north_out[0]).segment;
    let speed = world.graph().segment(north).speed_limit;
    let picks = [Pick {
        segment: north,
        forward: None,
    }];
    let plan = upgrade::plan(
        world.graph(),
        &Town::new(),
        1000,
        &picks,
        Lanes::two_way(3),
        speed,
    );
    assert!(upgrade::build(&mut world, &plan));
    assert!(world.graph().connections_set(middle).is_none());
    let graph = world.graph();
    let turns_left = |lane| {
        graph.turns(lane).iter().any(|turn| {
            crate::lanes::turning(graph, lane, turn.exit) == crate::lanes::Turning::Left
        })
    };
    assert!(turns_left(west_inner) && !turns_left(west_kerb));
    world.undo();
    assert!(world.graph().connections_set(middle).is_some());
    assert!(exits(&world, west_kerb).contains(&north_out[1]));

    // Back to default: no connections, no controls.
    world.controls_mut().set_lights(middle, true, 0.0);
    world.reset_junction(middle);
    assert!(world.graph().connections_set(middle).is_none());
    assert!(!world.controls().has_lights(world.graph(), middle));
    assert!(!exits(&world, west_kerb).contains(&north_out[1]));
}

#[test]
fn phases_set_by_hand_run_warn_of_clashes_and_drop_when_the_movements_change() {
    let (graph, arms) = wide_crossroads();
    let middle = graph.edge(arms[0].0[0]).to;
    let mut world = World::new(graph);
    world.controls_mut().set_lights(middle, true, 0.0);
    let auto = world.controls().phases(world.graph(), middle);
    assert!(auto.iter().all(|phase| !phase.clash));

    // The last phase first, and one more that sends the west and the north
    // roads together.
    let west_in = arms[WEST].0.clone();
    let north_in = arms[NORTH].0.clone();
    let graph = world.graph().clone();
    let from = |lanes: &[EdgeId]| -> Vec<Movement> {
        (lanes.iter())
            .flat_map(|&entry| {
                graph.turns(entry).iter().map(move |t| Movement {
                    entry,
                    exit: t.exit,
                })
            })
            .collect()
    };
    let together = [from(&west_in), from(&north_in)].concat();
    world.controls_mut().edit_phases(&graph, middle, |phases| {
        let last = phases.pop().unwrap();
        phases.insert(0, last);
        phases.push((together.clone(), 1.0));
    });
    let controls = world.controls();
    assert!(controls.phases_by_hand(&graph, middle));
    let phases = controls.phases(&graph, middle);
    assert_eq!(phases.len(), auto.len() + 1);
    let sorted = |phase: &crate::controls::Phase| {
        let mut movements = phase.movements.clone();
        movements.sort_by_key(|(m, _)| (m.entry.0, m.exit.0));
        movements
    };
    assert_eq!(sorted(&phases[0]), sorted(auto.last().unwrap()));
    let added = phases.last().unwrap();
    assert!(added.clash);
    assert_eq!(added.green, LEAST_GREEN);
    // It runs: at the start the first phase has green.
    let now = controls.lights_now(&graph, middle, 0.5).unwrap();
    assert_eq!(now.phase, 0);

    // Traffic through phases set by hand still never overlaps.
    let across = |from: usize, to: usize| vec![arms[from].0[0], arms[to].1[0]];
    let routes = [
        across(WEST, EAST),
        across(NORTH, SOUTH),
        across(EAST, WEST),
        across(SOUTH, NORTH),
    ];
    let (spawned, braking) = busy(&mut world, &routes, 90.0);
    assert!(spawned > 20, "only {spawned} drove");
    assert!(braking < FULL_BRAKING, "braked at {braking} m/s²");

    // A connection changed: the movements are not the same, and the phases
    // are worked out again.
    let (west_kerb, north_out) = (arms[WEST].0[0], arms[NORTH].1[1]);
    assert!(world.connect(west_kerb, north_out, true));
    assert!(!world.controls().phases_by_hand(world.graph(), middle));
    world.connect(west_kerb, north_out, false);
    assert!(world.controls().phases_by_hand(world.graph(), middle));
}

#[test]
fn phases_are_moved_taken_out_added_and_lanes_given_green_one_by_one() {
    let (graph, arms) = wide_crossroads();
    let middle = graph.edge(arms[0].0[0]).to;
    let mut world = World::new(graph);
    world.controls_mut().set_lights(middle, true, 0.0);
    let roads = |world: &World| -> Vec<Vec<SegmentId>> {
        let phases = world.controls().phases(world.graph(), middle);
        phases.into_iter().map(|phase| phase.roads).collect()
    };
    let before = roads(&world);
    world.move_phase(middle, 0, 1);
    let after = roads(&world);
    assert_eq!((&after[0], &after[1]), (&before[1], &before[0]));
    world.remove_phase(middle, 0);
    assert_eq!(roads(&world).len(), before.len() - 1);
    world.add_phase(middle);
    let phases = world.controls().phases(world.graph(), middle);
    assert!(phases.last().unwrap().movements.is_empty());
    // The kerb lane from the west given green in the new phase, then red.
    let (last, kerb) = (phases.len() - 1, arms[WEST].0[0]);
    world.toggle_lane_in_phase(last, kerb);
    let phases = world.controls().phases(world.graph(), middle);
    let entries: Vec<EdgeId> = phases[last]
        .movements
        .iter()
        .map(|(m, _)| m.entry)
        .collect();
    assert!(!entries.is_empty() && entries.iter().all(|&entry| entry == kerb));
    world.toggle_lane_in_phase(last, kerb);
    assert!(
        world.controls().phases(world.graph(), middle)[last]
            .movements
            .is_empty()
    );
    world.work_out_phases(middle);
    assert_eq!(roads(&world), before);
}

/// How long after it starts a driver from the west going straight on gets
/// through a crossroads, with a driver in front of them turning left there
/// into a steady stream of traffic coming the other way, and with turn
/// lanes put on the crossroads or not.
fn through_behind_a_left_turner(with_turn_lanes: bool) -> f32 {
    let roads = crossroads([14.0; 4]);
    let middle = middle_of(&roads);
    let mut graph = roads.graph.clone();
    if with_turn_lanes {
        let plan = turn_lanes::plan(&graph, Vec2::ZERO, 5.0, turn_lanes::Shape::Crossroads);
        turn_lanes::build(&mut graph, &plan).expect("room for turn lanes");
    }
    let end = |k: usize| roads.graph.edge(roads.into[k]).from;
    let route = |from: usize, to: usize| {
        shortest_route(&graph, end(from), end(to), |lane| graph.edge(lane).length).unwrap()
    };
    let (left, ahead, oncoming) = (route(WEST, NORTH), route(WEST, EAST), route(EAST, WEST));
    let mut world = World::new(graph.clone());
    put(&mut world, left, 20.0, 10.0);
    let through = put(&mut world, ahead, 5.0, 10.0);
    while world.time() < 120.0 {
        // A car from the east every two seconds for the first minute: too
        // close together to turn left between.
        if world.time() < 60.0 && ((world.time() / DT).round() as u32).is_multiple_of(20) {
            let _ = world.spawn(oncoming.clone());
        }
        run_for(&mut world, DT);
        let gone_through =
            edge_of(&world, through).is_none_or(|lane| world.graph().edge(lane).from == middle);
        if gone_through {
            return world.time();
        }
    }
    f32::INFINITY
}

#[test]
fn a_driver_waiting_in_a_turn_lane_to_turn_left_holds_up_nobody_going_straight_on() {
    // With no turn lane, the driver going straight on waits behind the one
    // turning left until the stream from the east has gone by.
    assert!(through_behind_a_left_turner(false) > 60.0);
    // With one, they drive on past.
    assert!(through_behind_a_left_turner(true) < 30.0);
}

#[test]
fn motorway_lane_edits_cannot_create_a_crossing() {
    let mut graph = Graph::new();
    let [a, b, c] = [-200., 0., 200.].map(|x| graph.add_node(x, 0.));
    let mut road = |a, b| {
        let id = graph.add_segment_with(
            a,
            b,
            Bezier::straight(graph.node(a).pos, graph.node(b).pos),
            120. / 3.6,
            Lanes::one_way(3),
        );
        graph.segment(id).forward.clone()
    };
    let (from, to) = (road(a, b), road(b, c));
    let mut world = World::new(graph);
    assert!(!world.connect(from[0], to[2], true));
    assert!(world.junction_is_default(b));
    assert!(world.connect(from[0], to[1], true));
    assert!(world.graph().turn(from[0], to[1]).is_some());
}
