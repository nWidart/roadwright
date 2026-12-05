//! Runs a few days of the demo town with no display and prints how the town
//! grew, how its traffic went and how fast the simulation ran.
//!
//! cargo run --release --example headless

use std::time::Instant;

use sim::maps;
use sim::town::{self, DAY, time};
use sim::world::{DT, World};

const DAYS: u32 = 16;

fn main() {
    let mut world = World::new(maps::demo_country());
    let mut town = town::demo(world.graph());
    let steps_per_day = (DAY / DT) as u64;

    let started = Instant::now();
    println!("day  people  jobs  trips  mean min  slowness  most cars  braking  town");
    for _ in 0..DAYS {
        let (mut trips, mut driven) = (0u32, 0.0f64);
        let mut most_on_road = 0;
        let mut hardest_braking: f32 = 0.0;
        let mut busiest = 0.0;
        for _ in 0..steps_per_day {
            town.step(&mut world);
            trips += world.arrivals().len() as u32;
            driven += world
                .arrivals()
                .iter()
                .map(|arrival| arrival.travel_time as f64)
                .sum::<f64>();
            if world.vehicle_count() > most_on_road {
                most_on_road = world.vehicle_count();
                busiest = town.summary(&world).clock;
            }
            hardest_braking = hardest_braking.max(world.hardest_braking());
        }
        let summary = town.summary(&world);
        println!(
            "{:>3}  {:>6}  {:>4}  {:>5}  {:>8.1}  {:>8}  {:>3} at {}  {:>7.1}  {}",
            summary.day - 1,
            summary.people,
            summary.jobs,
            trips,
            driven / trips.max(1) as f64 / 60.0 * 60.0,
            summary
                .commute
                .map_or("-".to_string(), |commute| format!("{commute:.2}")),
            most_on_road,
            time(busiest),
            hardest_braking,
            summary.growth,
        );
    }
    let elapsed = started.elapsed().as_secs_f64();
    let simulated = DAYS as f64 * DAY as f64;
    println!(
        "wall time {:.0} ms for {simulated} s, {:.0} times real time",
        elapsed * 1000.0,
        simulated / elapsed
    );
}
