//! Traffic under load through crossovers: a diverging diamond's, and one
//! on its own.

use super::*;
use crate::catalogue::Area;
use crate::interchange::{self, Shape};

/// What became of the traffic sent through a layout.
#[derive(Debug)]
struct Load {
    /// Vehicles that got onto the road.
    sent: usize,
    /// Vehicles that reached the end of their route.
    through: usize,
    /// Mean time those took, s.
    mean: f32,
    /// How long the vehicle on the road longest at the end has been, s.
    oldest: f32,
}

/// Drives `world` for `seconds`. `send` puts traffic on the road before
/// each step, and says how many got on. Checks every step that no two
/// vehicles in a junction are in each other's way.
fn run(world: &mut World, seconds: f32, mut send: impl FnMut(&mut World) -> usize) -> Load {
    let (mut sent, mut through, mut total) = (0, 0, 0.0);
    while world.time() < seconds {
        sent += send(world);
        world.step();
        assert_no_conflict_in_junctions(world);
        for arrival in world.arrivals() {
            through += 1;
            total += arrival.travel_time;
        }
    }
    let mut trips = world.entities().query::<&Trip>();
    let oldest = trips
        .iter()
        .map(|trip| world.tick() - trip.spawn_tick)
        .max();
    Load {
        sent,
        through,
        mean: total / through.max(1) as f32,
        oldest: oldest.unwrap_or(0) as f32 * DT,
    }
}

/// Whether the step about to be taken starts a whole number of `every` s.
fn on_the(world: &World, every: f32) -> bool {
    world.tick().is_multiple_of((every / DT).round() as u64)
}

/// Sends a vehicle along `route` on the step that starts each `every` s.
/// Returns 1 if it got onto the road, else 0.
fn send(world: &mut World, every: f32, route: &[EdgeId]) -> usize {
    usize::from(on_the(world, every) && world.spawn(route.to_vec()).is_ok())
}

/// The traffic a commuter street carries through a ready-made layout: a
/// car north along the street every 8 s, one south every 15 s, and one
/// onto or off the motorway every 10 s, in turn by each ramp, for ten
/// minutes. As the morning rush through a diverging diamond in a town.
fn rush_hour(shape: Shape) -> Load {
    let mut graph = Graph::new();
    let plan = interchange::plan(&graph, Vec2::ZERO, 10., shape, 0.);
    assert_eq!(plan.problem, None);
    plan.build(&mut graph);
    let ends: Vec<_> = graph
        .live_nodes()
        .filter(|&n| graph.segments_at(n).len() == 1)
        .collect();
    let route = |from: NodeId, to: NodeId| {
        let far = graph.node(from).pos.distance(graph.node(to).pos) > 40.;
        let ways = !graph.out_edges(from).is_empty() && !graph.in_edges(to).is_empty();
        (far && ways)
            .then(|| shortest_route(&graph, from, to, |e| graph.free_flow_time(e)).unwrap())
    };
    let routes = ends
        .iter()
        .flat_map(|&a| ends.iter().filter_map(move |&b| route(a, b)));
    let on_motorway = |&id: &EdgeId| graph.area_of(id) == Area::Motorway;
    let (mut north, mut south, mut ramps) = (None, None, Vec::new());
    for route in routes {
        if route.iter().all(on_motorway) {
            continue;
        } else if route.iter().any(on_motorway) {
            ramps.push(route);
        } else if graph.edge(route[0]).path.start_direction().y < 0. {
            north = Some(route);
        } else {
            south = Some(route);
        }
    }
    let (north, south) = (north.unwrap(), south.unwrap());
    let mut world = World::new(graph);
    world.sign_every_junction();
    let mut next_ramp = ramps.iter().cycle();
    run(&mut world, 600., |world| {
        let ramp = on_the(world, 10.).then(|| next_ramp.next().unwrap());
        send(world, 8., &north) + send(world, 15., &south) + ramp.map_or(0, |r| send(world, 10., r))
    })
}

/// The two crossovers of a diverging diamond let a steady stream along
/// its street through, with traffic onto and off the motorway, and move at
/// least as many cars as a diamond. The lights of the two are timed as a
/// pair, so that a car let through at one finds green at the other.
#[test]
fn a_diverging_diamond_keeps_a_rush_hour_on_its_street_moving() {
    let diverging = rush_hour(Shape::DivergingDiamond);
    let diamond = rush_hour(Shape::Diamond);
    assert!(
        diverging.through >= diamond.through,
        "{diverging:?} {diamond:?}"
    );
    assert!(
        diverging.through * 10 >= diverging.sent * 9,
        "{diverging:?}"
    );
    assert!(diverging.mean < 75., "{diverging:?}");
    assert!(diverging.oldest < 100., "{diverging:?}");
}

/// A lit crossover on its own takes a car each way every 12 s, and nobody
/// waits long for it.
#[test]
fn a_lit_crossover_takes_steady_traffic_both_ways() {
    let (graph, node, ways) = crate::testing::crossover(45.0, Lanes::one_way(1));
    let mut world = World::new(graph);
    world.sign_every_junction();
    assert!(world.controls().has_lights(world.graph(), node));
    let routes = ways.map(|(into, out)| vec![into[0], out[0]]);
    let load = run(&mut world, 600., |world| {
        routes.iter().map(|route| send(world, 12., route)).sum()
    });
    assert_eq!(load.sent, 100, "{load:?}");
    assert!(load.through + 5 >= load.sent, "{load:?}");
    assert!(load.oldest < 60., "{load:?}");
}
