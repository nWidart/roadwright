//! Runs a few days of the demo town with no display and prints how the town
//! grew, how its traffic went, what each day paid and how fast the
//! simulation ran.
//!
//! cargo run --release --example headless
//!
//! Add `hamlet` to start from the hamlet that the game starts with instead.

use std::collections::HashSet;
use std::time::Instant;

use sim::maps;
use sim::town::{self, DAY, Kind, Place, time};
use sim::world::{DT, World};

const DAYS: u32 = 16;
/// How often the longest wait to pull out is looked at, in steps.
const LOOK_EVERY: u64 = 100;

fn main() {
    let hamlet = std::env::args().nth(1).as_deref() == Some("hamlet");
    let mut world = World::new(if hamlet {
        maps::hamlet()
    } else {
        maps::demo_country()
    });
    let mut town = if hamlet {
        town::hamlet(world.graph()).expect("the hamlet fits")
    } else {
        town::demo(world.graph())
    };
    // Roads cost metres, as in the game, so that the days' pay adds up.
    world.budget_mut().set_free(false);
    let steps_per_day = (DAY / DT) as u64;

    let started = Instant::now();
    println!(
        "day  people  jobs  trips  outings  happy  mean min  slowness  most cars  braking  wait s  no room  left  new job  on time  earned  budget  town"
    );
    for _ in 0..DAYS {
        let (mut trips, mut driven) = (0u32, 0.0f64);
        let mut most_on_road = 0;
        let mut hardest_braking: f32 = 0.0;
        let mut longest_wait: f32 = 0.0;
        let mut busiest = 0.0;
        let no_room_before = world.entries_without_room();
        let mut outings = 0u32;
        for step in 0..steps_per_day {
            // The cars on their way somewhere to have fun.
            let going_out: HashSet<_> = town
                .entities()
                .query::<&town::Person>()
                .iter()
                .filter_map(|person| match &person.place {
                    Place::Driving(drive) => Some((drive.to, drive.vehicle)),
                    Place::At(_) => None,
                })
                .filter(|&(to, _)| {
                    let to = town.entities().get::<&town::Building>(to);
                    to.is_ok_and(|to| to.kind == Kind::Leisure)
                })
                .map(|(_, vehicle)| vehicle)
                .collect();
            town.step(&mut world);
            trips += world.arrivals().len() as u32;
            outings += (world.arrivals().iter())
                .filter(|arrival| going_out.contains(&arrival.vehicle))
                .count() as u32;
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
            if step % LOOK_EVERY == 0 {
                longest_wait = longest_wait.max(town.longest_wait_to_pull_out(world.tick()));
            }
        }
        let summary = town.summary(&world);
        // The day that ended at the midnight in this row.
        let pay = (world.budget().last_day()).expect("midnight has passed");
        println!(
            "{:>3}  {:>6}  {:>4}  {:>5}  {:>7}  {:>5}  {:>8.1}  {:>8}  {:>3} at {}  {:>7.1}  {:>6.0}  {:>7}  {:>4}  {:>7}  {:>7}  {:>6}  {:>6}  {}",
            summary.day - 1,
            summary.people,
            summary.jobs,
            trips,
            outings,
            summary
                .happiness
                .map_or("-".to_string(), |happy| format!("{happy:.2}")),
            driven / trips.max(1) as f64 / 60.0 * 60.0,
            summary
                .commute
                .map_or("-".to_string(), |commute| format!("{commute:.2}")),
            most_on_road,
            time(busiest),
            hardest_braking,
            longest_wait,
            world.entries_without_room() - no_room_before,
            summary.moved_out,
            summary.changed_job,
            format!("{}/{}", pay.on_time, pay.workers),
            pay.earned,
            world.budget().metres(),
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
