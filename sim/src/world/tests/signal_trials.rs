//! Matched timing experiments. No player town or saved plan is changed.
use super::*;
use crate::controls::{ALL_RED, AMBER, GREEN, Stage};

#[test]
fn signal_pair_requires_matching_cycles_and_undo_restores_the_clock() {
    let (mut world, [a, b], routes) = street_trial(196., false);
    let link = routes[0][1];
    let before = world.junction_setup(b);
    let travel = world.graph.free_flow_time(link);
    coordinate(&mut world, link, 2.).unwrap();
    assert_eq!(world.controls().lights_since(a), Some(0.));
    assert_eq!(world.controls().lights_since(b), Some(travel + 2.));
    let saved = crate::save::save(&world, &crate::town::Town::new());
    let (loaded, _) = crate::save::load(&saved).unwrap();
    assert_eq!(loaded.controls().lights_since(b), Some(travel + 2.));
    world.set_junction_setup(b, &before);
    assert_eq!(world.controls().lights_since(b), Some(0.));
    world.set_phase_green(a, 0, GREEN + 2.);
    assert!(coordinate(&mut world, link, 0.).is_none());
    assert_eq!(world.controls().lights_since(b), Some(0.));
}

#[test]
fn signal_skip_keeps_clearance_and_serves_a_late_arrival() {
    check_clearance(true);
    check_clearance(false);
}

fn check_clearance(late_arrival: bool) {
    let (mut world, [a, _], routes) = street_trial(0., false);
    let mut skipped = false;
    let mut stages = [0; 3];
    for tick in 0..510 {
        if tick == 150 || tick == 310 {
            world.spawn(routes[0].clone()).unwrap();
        }
        if late_arrival && tick == 171 {
            world.spawn(routes[2].clone()).unwrap();
        }
        try_skip(&mut world, a, &mut skipped);
        let now = world
            .controls()
            .lights_now(&world.graph, a, world.time())
            .unwrap();
        assert_eq!(now.phase, usize::from(tick >= 340));
        stages[match now.stage {
            Stage::Green => 0,
            Stage::Amber => 1,
            Stage::AllRed => 2,
        }] += 1;
        world.step();
        assert_no_conflict_in_junctions(&world);
    }
    assert_eq!(
        stages,
        [GREEN, AMBER, ALL_RED].map(|s| (s / DT) as usize * 3)
    );
}

#[test]
fn signal_skip_refuses_approaching_traffic_and_pairs() {
    for pair in [false, true] {
        let (mut world, [a, _], routes) = street_trial(if pair { 196. } else { 0. }, false);
        run_for(&mut world, 17.);
        world.spawn(routes[0].clone()).unwrap();
        if !pair {
            world.spawn(routes[2].clone()).unwrap();
        }
        try_skip(&mut world, a, &mut false);
        assert_eq!(world.controls().lights_since(a), Some(0.));
    }
}

// A straight corridor or a single crossing. Keep the same gates when
// replacing lights with rings. Routes run east, west, then south at each light.
fn street_trial(length: f32, rings: bool) -> (World, [NodeId; 2], Vec<Vec<EdgeId>>) {
    use crate::{controls::Sign, roundabout};
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let pair = length > 0.;
    let b = if pair { graph.add_node(length, 0.) } else { a };
    let west = graph.add_node(-168., 0.);
    let east = graph.add_node(graph.node(b).pos.x + 168., 0.);
    let lanes = Lanes::two_way(1);
    straight(&mut graph, west, a, lanes);
    if pair {
        straight(&mut graph, a, b, lanes);
    }
    straight(&mut graph, b, east, lanes);
    let mut gates = vec![(west, east), (east, west)];
    let nodes = if pair { vec![a, b] } else { vec![a] };
    for &node in &nodes {
        let x = graph.node(node).pos.x;
        let north = graph.add_node(x, -168.);
        let south = graph.add_node(x, 168.);
        straight(&mut graph, north, node, lanes);
        straight(&mut graph, node, south, lanes);
        gates.push((north, south));
    }
    let mut world = World::new(graph);
    for node in nodes {
        if rings {
            let plan = roundabout::plan(
                &world.graph,
                world.graph.node(node).pos,
                5.,
                roundabout::Size::Medium,
            );
            assert_eq!(plan.problem, None);
            for (at, road) in world.edit(|graph| roundabout::build(graph, &plan)) {
                world.controls_mut().set_sign(at, road, Some(Sign::Yield));
            }
        } else {
            world.set_lights(node, true, 0.);
        }
    }
    let graph = &world.graph;
    let routes = gates
        .into_iter()
        .map(|(from, to)| shortest_route(graph, from, to, |e| graph.free_flow_time(e)).unwrap())
        .collect();
    (world, [a, b], routes)
}

// Only retime untouched two-phase lights. No crossover or custom plan
// may lose its clock. Apply the offset before traffic starts.
fn eligible(world: &World, node: NodeId) -> bool {
    world.controls.has_lights(&world.graph, node)
        && world.controls.lights_as_timed(node)
        && !junction::is_crossover(&world.graph, node)
        && world.controls.phases(&world.graph, node).len() == 2
}

fn restart(world: &mut World, node: NodeId, since: f32) {
    world.controls.post_lights(node, false, 0.);
    world.controls.post_lights(node, true, since);
}

fn coordinate(world: &mut World, link: EdgeId, trim: f32) -> Option<()> {
    use crate::lanes::{Turning, turning};
    let graph = &world.graph;
    let (a, b) = (graph.edge(link).from, graph.edge(link).to);
    if world.tick() != 0 || trim.abs() > 2. || !eligible(world, a) || !eligible(world, b) {
        return None;
    }
    let start = |node, leaving| {
        let mut elapsed = 0.;
        for phase in world.controls.phases(graph, node) {
            if phase.movements.iter().any(|(m, _)| {
                (if leaving { m.exit } else { m.entry }) == link
                    && turning(graph, m.entry, m.exit) == Turning::Ahead
            }) {
                return Some(elapsed);
            }
            elapsed += phase.length();
        }
        None
    };
    let since = world.controls.lights_since(a)? + start(a, true)? + graph.free_flow_time(link)
        - start(b, false)?
        + trim;
    restart(world, b, since);
    Some(())
}

// Check only after a full green, amber and all red. Repeat the previous
// phase at most once, even if the other approach stays empty.
fn try_skip(world: &mut World, node: NodeId, skipped: &mut bool) {
    let ticks = ((GREEN + AMBER + ALL_RED) / DT) as u64;
    if world.tick() == 0 || !world.tick().is_multiple_of(ticks) || !eligible(world, node) {
        return;
    }
    let graph = &world.graph;
    if graph
        .in_edges(node)
        .iter()
        .any(|&e| world.controls.has_lights(graph, graph.edge(e).from))
        || graph
            .out_edges(node)
            .iter()
            .any(|&e| world.controls.has_lights(graph, graph.edge(e).to))
    {
        return;
    }
    let now = world
        .controls
        .lights_now(graph, node, world.time())
        .unwrap();
    assert_eq!(now.stage, Stage::Green);
    assert_eq!(now.left, GREEN);
    let demand = |i: usize| {
        now.phases[i]
            .movements
            .iter()
            .any(|(m, _)| !world.queues[m.entry.0 as usize].is_empty())
    };
    *skipped = !*skipped && !demand(now.phase) && demand(1 - now.phase);
    if *skipped {
        restart(
            world,
            node,
            world.time() - (1 - now.phase) as f32 * (GREEN + AMBER + ALL_RED),
        );
    }
}

#[test]
#[ignore = "full matched traffic replay, see docs/signals.md"]
fn signal_matched_trials() {
    for length in [0., 98., 196., 294.] {
        for start in [0, 170] {
            for plan in [Fixed, Longer, Rings] {
                replay(length, start, plan);
            }
            if length > 0. {
                for trim in [-2, 0, 2] {
                    replay(length, start, Wave(trim));
                }
                replay(length, start, West);
            } else {
                replay(length, start, Skip);
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Plan {
    Fixed,
    Longer,
    Rings,
    Wave(i8),
    West,
    Skip,
}
use Plan::*;

#[derive(Debug)]
struct TripSample {
    id: Entity,
    gate: usize,
    bus: bool,
    moving: bool,
    stopped: usize,
    seen: bool,
}

#[test]
fn signal_extra_greens_can_cost_completions() {
    assert!(replay(0., 170, Skip) < replay(0., 170, Fixed));
    assert!(replay(294., 0, Wave(0)) < replay(294., 0, Fixed));
}

fn replay(length: f32, start: u64, plan: Plan) -> usize {
    let (mut world, [a, b], routes) = street_trial(length, matches!(plan, Rings));
    match plan {
        Longer => {
            world.set_phase_green(a, 0, GREEN + 6.);
            if a != b {
                world.set_phase_green(b, 0, GREEN + 6.);
            }
        }
        West => coordinate(&mut world, routes[1][1], 0.).unwrap(),
        Wave(trim) => coordinate(&mut world, routes[0][1], trim as f32).unwrap(),
        _ => {}
    }
    let mut skipped = false;
    let mut repeats = 0;
    let mut trips = Vec::new();
    let mut peaks = [0; 4];
    let mut buses = vec![];
    let mut served = 0;
    let mut stops = [0; 4];
    let mut counts = [0; 4];
    let mut worst_side = 0;
    let mut green = 0;
    let mut crossings = 0;
    for tick in 0..start + 5000 {
        if let Some(t) = tick.checked_sub(start).filter(|&t| t < 1800) {
            for (i, route) in routes.iter().enumerate() {
                let (offset, interval) = [(0, 60), (20, 110), (50, 370), (130, 410)][i];
                if t < offset || !(t - offset).is_multiple_of(interval) {
                    continue;
                }
                let bus = i == 0 && t.is_multiple_of(360);
                let class = if bus {
                    VehicleClass::Bus
                } else {
                    VehicleClass::Car
                };
                let id = world
                    .spawn_at_with(route.clone(), None, None, 0., class)
                    .unwrap();
                trips.push(TripSample {
                    id,
                    gate: i,
                    bus,
                    moving: false,
                    stopped: 0,
                    seen: false,
                });
                counts[i] += 1;
            }
        }
        if matches!(plan, Skip) {
            let previous = skipped;
            try_skip(&mut world, a, &mut skipped);
            repeats += usize::from(!previous && skipped);
        }
        let mut waiting = [0; 4];
        for trip in &mut trips {
            let (id, i) = (trip.id, trip.gate);
            let Ok(motion) = world.entities.get::<&Motion>(id) else {
                continue;
            };
            trip.moving |= motion.speed >= 1.;
            if trip.moving && motion.speed < 1. {
                stops[i] += 1;
                waiting[i] += 1;
                peaks[i] = peaks[i].max(waiting[i]);
                trip.stopped += 1;
                if i >= 2 {
                    worst_side = worst_side.max(trip.stopped);
                }
            }
            if length > 0.
                && i == 0
                && !matches!(plan, Rings)
                && !trip.seen
                && edge_of(&world, id) == Some(routes[0][1])
                && world.graph.edge(routes[0][1]).lane_end() - motion.pos <= 10.
            {
                trip.seen = true;
                crossings += 1;
                let now = world
                    .controls
                    .lights_now(&world.graph, b, world.time())
                    .unwrap();
                green += usize::from(now.phase == 0 && now.stage == Stage::Green);
            }
        }
        if tick >= start + 1800 && trips.is_empty() {
            break;
        }
        world.step();
        assert_no_conflict_in_junctions(&world);
        assert_no_overlap_within_edges(&world);
        for arrival in world.arrivals() {
            let index = trips.iter().position(|t| t.id == arrival.vehicle).unwrap();
            if trips.swap_remove(index).bus {
                buses.push(arrival.travel_time);
            }
            served += usize::from(tick < start + 2100);
        }
    }
    assert!(trips.is_empty(), "{plan:?} {trips:?}");
    assert_eq!(buses.len(), 5);
    let means: Vec<_> = (0..routes.len())
        .map(|i| stops[i] as f32 * DT / counts[i] as f32)
        .collect();
    println!(
        "length={length} start={} {plan:?} served={served}/{} stopped={means:.1?} peak={peaks:?} worst_side={:.1} bus={buses:.1?} green={green}/{crossings} repeats={repeats}",
        start / 10,
        counts.iter().sum::<usize>(),
        worst_side as f32 * DT
    );
    served
}
