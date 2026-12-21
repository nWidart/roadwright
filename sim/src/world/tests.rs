use super::*;
use crate::controls::can_have_lights;
use crate::junction;
use crate::lanes::Arrows;
use crate::route::Way;
use crate::vehicle::VehicleClass;

mod benchmarks;
mod bus_lanes;
mod crossovers;
mod delays;
mod driveways;
mod lane_choice;
mod lights;
mod merging;
mod priority;
mod queues;
mod rescue_corridor;
mod signal_trials;
mod trucks;

use crate::graph::Lanes;
use crate::maps;
use crate::route::shortest_route;
use crate::testing::{self, Arm, Crossroads, EAST, NORTH, SOUTH, WEST, crossroads, straight};

/// A ready-made interchange of `shape` on its own, and the shortest route
/// from each arm in to each arm out that is not beside it, by the arm in.
pub(super) fn interchange_routes(
    shape: crate::interchange::Shape,
) -> (Graph, Vec<Vec<Vec<EdgeId>>>) {
    let mut graph = Graph::new();
    let plan = crate::interchange::plan(&graph, Vec2::ZERO, 10., shape, 0.);
    assert_eq!(plan.problem, None);
    plan.build(&mut graph);
    let (entering, leaving) = testing::arm_ends(&graph);
    let arms = (entering.iter())
        .map(|&from| {
            (leaving.iter())
                .filter(|&&to| graph.node(from).pos.distance(graph.node(to).pos) >= 40.)
                .map(|&to| shortest_route(&graph, from, to, |e| graph.free_flow_time(e)).unwrap())
                .collect()
        })
        .collect();
    (graph, arms)
}

/// A one-way street through `points`, and the route along all of it.
fn street(graph: &mut Graph, points: &[(f32, f32)], speed: f32) -> (Vec<NodeId>, Vec<EdgeId>) {
    let nodes: Vec<NodeId> = points.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
    let route = nodes
        .windows(2)
        .map(|pair| graph.add_edge(pair[0], pair[1], speed))
        .collect();
    (nodes, route)
}

/// Panics if any vehicle overlaps the one ahead of it on the same edge.
fn assert_no_overlap_within_edges(world: &World) {
    for (edge_index, queue) in world.queues.iter().enumerate() {
        for place in 1..queue.len() {
            let gap = world
                .traffic()
                .leader(EdgeId(edge_index as u32), place)
                .unwrap()
                .gap;
            assert!(
                gap > 0.0,
                "overlap of {gap} m on edge {edge_index} at {} s",
                world.time()
            );
        }
    }
}

/// The most a car can brake, m/s². More means a vehicle was stopped dead.
pub(super) const FULL_BRAKING: f32 = 9.8;

/// Panics if two vehicles whose paths conflict are inside one junction.
/// Two that leave by the same lane may be, once the one in front is on it,
/// and one who waits inside to turn may be, with their front
/// `WAITING_CLEARANCE` from the way of the other.
fn assert_no_conflict_in_junctions(world: &World) {
    let traffic = world.traffic();
    // Whether `waiter` waits inside with their front that far from the
    // way of `other`, give or take a little.
    let waits_short_of = |waiter: &Crossing, other: &Crossing| {
        let Movement { entry, exit } = waiter.movement;
        let turn = world
            .graph
            .turn(entry, exit)
            .expect("in the junction")
            .length;
        let front = turn + VEHICLE_LENGTH - waiter.to_clear;
        let clearance = WAITING_CLEARANCE - 0.25;
        waiter.waits
            && front
                <= junction::room_short_of(&world.graph, waiter.movement, other.movement, clearance)
    };
    for node in world.graph.live_nodes() {
        let crossing: Vec<Crossing> = traffic.crossing(node).collect();
        for (index, a) in crossing.iter().enumerate() {
            for b in &crossing[index + 1..] {
                let following = a.movement.exit == b.movement.exit && (a.on_exit || b.on_exit);
                let short_of = waits_short_of(a, b) || waits_short_of(b, a);
                assert!(
                    following
                        || short_of
                        || !junction::conflict(&world.graph, a.movement, b.movement),
                    "{:?} and {:?} cross together at {node:?} at {} s",
                    a.movement,
                    b.movement,
                    world.time()
                );
            }
        }
    }
}

/// Steps for `seconds`, checking after each step that nothing overlaps.
/// Returns the travel time of every arrival and the hardest braking seen.
pub(super) fn run_for(world: &mut World, seconds: f32) -> (Vec<f32>, f32) {
    let mut travel_times = Vec::new();
    let mut hardest_braking: f32 = 0.0;
    for _ in 0..(seconds / DT).round() as u32 {
        world.step();
        travel_times.extend(world.arrivals().iter().map(|arrival| arrival.travel_time));
        hardest_braking = hardest_braking.max(world.hardest_braking());
        assert_no_overlap_within_edges(world);
        assert_no_conflict_in_junctions(world);
        assert_turns_taken_slowly(world);
    }
    (travel_times, hardest_braking)
}

/// Panics if a vehicle is in a turn at well over the speed that is
/// comfortable for it.
fn assert_turns_taken_slowly(world: &World) {
    let graph = &world.graph;
    let mut vehicles = world.entities.query::<(&Route, &Motion)>();
    for (route, motion) in vehicles.iter() {
        let Some(turn) = route.next().and_then(|next| graph.turn(route.edge(), next)) else {
            continue;
        };
        let in_turn = motion.pos > graph.edge(route.edge()).lane_end();
        assert!(
            !in_turn || motion.speed <= 1.1 * turn.speed,
            "{} m/s round a turn for {} m/s at {} s",
            motion.speed,
            turn.speed,
            world.time()
        );
    }
}

/// Has a vehicle go on at `speed`, as one that leads a slow queue.
fn hold(world: &mut World, id: Entity, speed: f32) {
    world
        .entities
        .query_one_mut::<&mut Motion>(id)
        .unwrap()
        .speed = speed;
}

/// Keeps a vehicle standing at `pos`, as one that has broken down.
fn stand(world: &mut World, id: Entity, pos: f32) {
    set_motion(world, id, pos, 0.0);
}

/// A crossroads with a car broken down at the start of the way out to
/// the east, so that there is no room on it for another.
fn crossroads_blocked_to_the_east(speeds: [f32; 4]) -> (World, Crossroads, Entity, f32) {
    let roads = crossroads(speeds);
    let out_east = roads.out[EAST];
    let pos = roads.graph.edge(out_east).lane_start() + VEHICLE_LENGTH + 3.0;
    let mut world = World::new(roads.graph.clone());
    let broken_down = put(&mut world, vec![out_east], pos, 0.0);
    (world, roads, broken_down, pos)
}

/// The hardest that `id` braked in one step of `seconds`, while
/// `broken_down` stands at `pos`, if given.
fn braking_of(
    world: &mut World,
    id: Entity,
    seconds: f32,
    broken_down: Option<(Entity, f32)>,
) -> f32 {
    let mut hardest: f32 = 0.0;
    for _ in 0..(seconds / DT).round() as u32 {
        if let Some((broken_down, pos)) = broken_down {
            stand(world, broken_down, pos);
        }
        let before = world.entities.get::<&Motion>(id).map(|motion| motion.speed);
        run_for(world, DT);
        if let (Ok(before), Ok(motion)) = (before, world.entities.get::<&Motion>(id)) {
            hardest = hardest.max((before - motion.speed) / DT);
        }
    }
    hardest
}

pub(super) fn wide_crossroads() -> (Graph, Vec<Arm>) {
    testing::wide_crossroads(300.0)
}

/// Puts a vehicle on `route` at `pos` going at `speed`.
pub(super) fn put(world: &mut World, route: Vec<EdgeId>, pos: f32, speed: f32) -> Entity {
    let id = world.spawn(route).unwrap();
    set_motion(world, id, pos, speed);
    id
}

/// The edge a vehicle is on, if it is still on the road.
pub(super) fn edge_of(world: &World, id: Entity) -> Option<EdgeId> {
    world
        .entities
        .get::<&Route>(id)
        .ok()
        .map(|route| route.edge())
}

/// Moves a vehicle to `pos` and has it go at `speed`.
pub(super) fn set_motion(world: &mut World, id: Entity, pos: f32, speed: f32) {
    *world.entities.query_one_mut::<&mut Motion>(id).unwrap() = Motion {
        pos,
        speed,
        shift: 0.0,
        class: VehicleClass::Car,
    };
}

/// Spawns vehicles on `routes` whenever there is room, for `seconds`,
/// then lets them all arrive. Checks that nothing overlaps or crosses in
/// a junction on the way. Returns how many drove and the hardest braking.
pub(super) fn busy(world: &mut World, routes: &[Vec<EdgeId>], seconds: f32) -> (usize, f32) {
    let (mut spawned, mut arrived) = (0, 0);
    let mut hardest_braking: f32 = 0.0;
    while world.time() < seconds {
        for route in routes {
            spawned += world.spawn(route.clone()).is_ok() as usize;
        }
        let (travel_times, braking) = run_for(world, DT);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);
    }
    // Then until everyone has arrived, or it is clear some never will.
    while world.vehicle_count() > 0 && world.time() < seconds + 1200.0 {
        let (travel_times, braking) = run_for(world, 10.0);
        arrived += travel_times.len();
        hardest_braking = hardest_braking.max(braking);
    }
    let left = world.vehicle_count();
    assert_eq!(arrived, spawned, "{left} still on the road");
    (spawned, hardest_braking)
}

/// Two crossroads apart: at the first a busy main road crosses a side
/// road that has to wait for gaps, at the second a few cars go by. The
/// middle of each, and the routes across them from west to east and from
/// south to north.
fn busy_and_quiet_crossroads() -> (World, [NodeId; 2], [[Vec<EdgeId>; 2]; 2]) {
    let mut graph = Graph::new();
    let mut cross = |x: f32| {
        let middle = graph.add_node(x, 0.0);
        let ends = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)];
        let speeds = [13.9, 8.3, 13.9, 8.3];
        let arms: Vec<(EdgeId, EdgeId)> = ends
            .iter()
            .zip(speeds)
            .map(|(&(dx, dy), speed)| {
                let end = graph.add_node(x + dx, dy);
                graph.add_road(end, middle, speed)
            })
            .collect();
        let route = |from: usize, to: usize| vec![arms[from].0, arms[to].1];
        (middle, [route(WEST, EAST), route(SOUTH, NORTH)])
    };
    let (busy, busy_routes) = cross(0.0);
    let (quiet, quiet_routes) = cross(1000.0);
    (
        World::new(graph),
        [busy, quiet],
        [busy_routes, quiet_routes],
    )
}
