//! Repeatable traffic samples for changes to the driving rules.
//! cargo test -p sim --lib traffic_baseline -- --ignored --nocapture

use super::*;
use crate::controls::Sign;
use crate::interchange::{self, Shape};
use crate::town::{self, DAY, Model, Town};

#[derive(Default)]
struct Sample {
    times: Vec<f32>,
    peak: usize,
    braking: f32,
    emergencies: usize,
}

impl Sample {
    fn observe(&mut self, world: &World) {
        for trip in world.arrivals() {
            self.times.push(trip.travel_time);
        }
        self.peak = self.peak.max(world.vehicle_count());
        self.braking = self.braking.max(world.hardest_braking());
        self.emergencies += usize::from(world.hardest_braking() > 6.5);
    }

    // Take the first duration that covers each share of completed trips.
    // Report unfinished trips separately so a stuck driver cannot disappear.
    fn slow_trips(&mut self, world: &World) -> (f32, f32, f32, f32) {
        assert!(!self.times.is_empty());
        self.times.sort_unstable_by(f32::total_cmp);
        let percentile = |p: usize| self.times[(p * self.times.len()).div_ceil(100) - 1];
        let oldest_ticks = world
            .entities()
            .query::<&Trip>()
            .iter()
            .map(|trip| world.tick() - trip.spawn_tick)
            .max()
            .unwrap_or(0);
        (
            percentile(95),
            percentile(99),
            percentile(100),
            oldest_ticks as f32 * DT,
        )
    }

    fn report(&mut self, name: &str, world: &World, deliveries: u32) {
        let (p95, p99, longest, oldest) = self.slow_trips(world);
        let mean = self.times.iter().copied().map(f64::from).sum::<f64>() / self.times.len() as f64;
        println!(
            "{name}: {} arrivals ({deliveries} deliveries), mean {mean:.1}s, longest {longest:.1}s, peak {}, braking {:.2} m/s², {} emergency ticks, {} entries without room, {} still driving, {}/{} priority overrides",
            self.times.len(),
            self.peak,
            self.braking,
            self.emergencies,
            world.entries_without_room(),
            world.vehicle_count(),
            world.priority_overrides,
            world.junction_entries
        );
        let long = self.times.iter().filter(|&&time| time > 300.).count();
        println!(
            "{name}: p95 {p95:.1}s, p99 {p99:.1}s, oldest unfinished {oldest:.1}s, {long} trips over 300s"
        );
    }
}

#[test]
fn unfinished_trips_stay_out_of_completed_trip_percentiles() {
    let mut graph = Graph::new();
    let (_, route) = street(&mut graph, &[(0., 0.), (2000., 0.)], 10.);
    let mut world = World::new(graph);
    world.spawn(route).unwrap();
    for _ in 0..100 {
        world.step();
    }
    let mut sample = Sample::default();
    sample.times.extend((1..=101).rev().map(|t| t as f32));
    assert_eq!(sample.slow_trips(&world), (96., 100., 101., 10.));
    sample.times = vec![1.];
    assert_eq!(sample.slow_trips(&world), (1., 1., 1., 10.));
}

fn town_sample(name: &str, mut world: World, mut town: Town, days: u32) {
    world.sign_every_junction();
    let mut sample = Sample::default();
    for _ in 0..(days as f32 * DAY / DT) as usize {
        town.step(&mut world);
        sample.observe(&world);
    }
    sample.report(name, &world, town.deliveries());
}

// Feed each arm in turn from every other arm. Include heavy freight.
// Stop adding traffic after three minutes and give the last queue time to clear.
fn interchange_sample(shape: Shape, code: RoadCode) -> Sample {
    let mut graph = Graph::new();
    let plan = interchange::plan(&graph, Vec2::ZERO, 10., shape, 0.);
    assert_eq!(plan.problem, None);
    plan.build(&mut graph);
    let ends: Vec<_> = graph
        .live_nodes()
        .filter(|&n| graph.segments_at(n).len() == 1)
        .collect();
    let mut arms = Vec::new();
    for &from in &ends {
        if graph.out_edges(from).is_empty() {
            continue;
        }
        let mut routes = Vec::new();
        for &to in &ends {
            if graph.in_edges(to).is_empty()
                || graph.node(from).pos.distance(graph.node(to).pos) < 40.
            {
                continue;
            }
            routes.push(shortest_route(&graph, from, to, |e| graph.free_flow_time(e)).unwrap());
        }
        arms.push(routes);
    }
    let mut world = World::new(graph);
    world.code = code;
    world.sign_every_junction();
    let mut sample = Sample::default();
    let mut sent = 0;
    for wave in 0..45 {
        let class = if wave % 5 == 0 {
            VehicleClass::Truck
        } else {
            VehicleClass::Car
        };
        for routes in &arms {
            let route = &routes[wave % routes.len()];
            match world.spawn_at_with(route.clone(), None, None, 0., class) {
                Ok(_) => sent += 1,
                Err(SpawnError::Blocked) => (),
                Err(SpawnError::InvalidRoute) => panic!("broken route in {shape:?}"),
            }
        }
        for _ in 0..(4. / DT) as usize {
            world.step();
            sample.observe(&world);
        }
    }
    println!(
        "{shape:?}: {sent} started, {} through in 180s",
        sample.times.len()
    );
    while world.vehicle_count() > 0 && world.time() < 780. {
        world.step();
        sample.observe(&world);
    }
    sample.report(&format!("{shape:?}"), &world, 0);
    assert!(
        sent * 4 >= 3 * 45 * arms.len(),
        "{shape:?}: only {sent} started"
    );
    assert_eq!(sample.times.len(), sent);
    assert_eq!(world.entries_without_room(), 0);
    sample
}

// Count wrong first entries at an otherwise empty junction. Both cars have
// stopped at the line. The one turning left has to wait with either sign.
fn priority_sample() {
    let mut wrong = 0;
    for from in 0..4 {
        let opposite = (from + 2) % 4;
        for signs in [[Sign::Stop, Sign::Yield], [Sign::Yield, Sign::Stop]] {
            let c = crossroads([10.; 4]);
            let mut world = World::new(c.graph.clone());
            let left = c.route(opposite, (opposite + 1) % 4);
            let mut cars = Vec::new();
            for (route, sign) in [c.route(from, opposite), left].into_iter().zip(signs) {
                let lane = c.graph.edge(route[0]);
                world
                    .controls_mut()
                    .set_sign(lane.to, lane.segment, Some(sign));
                let id = put(&mut world, route, lane.lane_end() - STOP_MARGIN, 0.);
                world
                    .entities
                    .query_one_mut::<&mut GiveWay>(id)
                    .unwrap()
                    .stopped = true;
                cars.push(id);
            }
            let line = c.graph.edge(c.into[from]).lane_end();
            loop {
                world.step();
                assert!(world.time() < 30.);
                let entered = |id| world.entities.get::<&Motion>(id).unwrap().pos > line;
                if entered(cars[1]) || entered(cars[0]) {
                    wrong += usize::from(entered(cars[1]));
                    break;
                }
            }
        }
    }
    println!("Signed crossroads: {wrong}/8 wrong first entries");
}

#[test]
#[ignore = "four days in each town and sustained traffic on all interchange layouts"]
fn traffic_baseline() {
    priority_sample();
    let hamlet = World::new(maps::hamlet_with_lanes());
    let mut village = Town::new();
    village.unlock_everything();
    for (model, pos) in [
        (Model::FoodFactory, Vec2::new(200., 460.)),
        (Model::SmallCommercial, Vec2::new(350., 500.)),
    ] {
        let site = village.site_near(hamlet.graph(), pos, model).unwrap();
        village.place(hamlet.graph(), site).unwrap();
    }
    village.settle(hamlet.graph(), 12);
    town_sample("Hamlet", hamlet, village, 4);
    let demo = World::new(maps::demo_country());
    let town = town::demo(demo.graph());
    town_sample("Demo", demo, town, 4);
    for shape in Shape::ALL {
        interchange_sample(shape, RoadCode::Current);
    }
}

#[test]
#[ignore = "sixteen days of demo traffic"]
fn long_demo_sample() {
    let demo = World::new(maps::demo_country());
    let town = town::demo(demo.graph());
    town_sample("Demo 16 days", demo, town, 16);
}

/// Run the same traffic as today, with the longer following distance.
#[test]
#[ignore = "sustained traffic with the next code's following and truck lane rules"]
fn future_code_interchanges() {
    for shape in Shape::ALL {
        interchange_sample(shape, RoadCode::Next);
    }
}

#[test]
fn motorway_ramps_leave_room_for_fast_traffic_with_a_mix_of_cars_and_trucks() {
    for shape in Shape::ALL {
        let sample = interchange_sample(shape, RoadCode::Current);
        assert!(
            sample.emergencies == 0,
            "{shape:?}: peak braking {}",
            sample.braking
        );
    }
}
