//! Runs a few days of the demo town with no display and prints how the town
//! grew, how its traffic went, what each day paid, the letters its people
//! wrote and how fast the simulation ran.
//!
//! cargo run --release --example headless
//!
//! Add `hamlet` to start from the hamlet that the game starts with instead.
//! Add `grow` to give it a road with two factories on it, as a player
//! might on the first day: it grows, and its early shift fills the lanes.
//! Add `fix` to have the crew answer the first letter that comes: it makes
//! the writer's usual way to work two lanes each way, as a player would who
//! clicked the letter and ran the upgrade tool along the way it shows.

use std::collections::HashSet;
use std::time::Instant;

use glam::Vec2;
use hecs::Entity;
use sim::curve::Bezier;
use sim::editor::build_layout;
use sim::graph::Lanes;
use sim::maps::{self, DEMO_STREET_SPEED};
use sim::town::{self, DAY, Kind, Model, Place, Town, time};
use sim::upgrade;
use sim::world::{DT, World};

const DAYS: u32 = 16;
/// How often the longest wait to pull out and the letters are looked at, in
/// steps.
const LOOK_EVERY: u64 = 100;

/// Makes every road on someone's usual way to work two lanes each way, if
/// the budget covers it. Returns what it cost, in metres of road.
fn widen_way_to_work(world: &mut World, town: &mut Town, person: Entity) -> Option<i32> {
    let way = town.usual_way(world.graph(), person)?;
    let picks = upgrade::picks(world.graph(), &way, 6.0);
    let speed = world.graph().segment(picks.first()?.segment).speed_limit;
    let wider = Lanes::two_way(2);
    let plan = upgrade::plan(world.graph(), town, u32::MAX, &picks, wider, speed);
    if !upgrade::build(world, &plan) {
        return None;
    }
    let (graph, tick) = (world.graph(), world.tick());
    let edit = world.last_edit().expect("the roads just changed");
    town.make_room_for_roads(graph, edit, tick);
    town.roads_built(graph, edit, tick, false);
    Some(plan.cost)
}

/// Builds a road south of the hamlet, with two factories on it.
fn build_factories(world: &mut World, town: &mut Town) {
    let road = Bezier::straight(Vec2::new(400.0, 500.0), Vec2::new(520.0, 560.0));
    let built = world.edit(|graph| {
        let edit = build_layout(graph, &[road], DEMO_STREET_SPEED, Lanes::default());
        (edit.clone(), edit)
    });
    town.roads_built(world.graph(), &built, world.tick(), false);
    for beside in [Vec2::new(430.0, 534.0), Vec2::new(470.0, 526.0)] {
        let site = town.site_near(world.graph(), beside, Model::SteelMill);
        let site = site.expect("the new road is near");
        town.place(world.graph(), site).expect("room for a factory");
    }
    town.end_stroke();
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hamlet = args.iter().any(|arg| arg == "hamlet");
    let mut fix = args.iter().any(|arg| arg == "fix");
    let mut world = World::new(if hamlet {
        maps::hamlet_with_lanes()
    } else {
        maps::demo_country()
    });
    let mut town = if hamlet {
        town::hamlet()
    } else {
        town::demo(world.graph())
    };
    if hamlet && args.iter().any(|arg| arg == "grow") {
        build_factories(&mut world, &mut town);
    }
    // Roads cost metres, as in the game, so that the days' pay adds up.
    world.budget_mut().set_free(false);
    let steps_per_day = (DAY / DT) as u64;

    let started = Instant::now();
    println!(
        "day  people  jobs  trips  outings  happy  mean min  slowness  most cars  braking  wait s  no room  left  new job  on time  earned  letters  answered  paid  budget  town"
    );
    // What the letters and the thanks said, and when; who has a letter open;
    // and the step of the last look.
    let mut said = Vec::new();
    let mut writers = HashSet::new();
    let mut looked = 0;
    for _ in 0..DAYS {
        let (mut trips, mut driven) = (0u32, 0.0f64);
        let mut most_on_road = 0;
        let mut hardest_braking: f32 = 0.0;
        let mut longest_wait: f32 = 0.0;
        let mut busiest = 0.0;
        let no_room_before = world.entries_without_room();
        let mut outings = 0u32;
        let (mut answered, mut for_letters) = (0u32, 0u32);
        for step in 0..steps_per_day {
            // The cars on their way somewhere to have fun.
            let going_out: HashSet<_> = town
                .entities()
                .query::<&town::Person>()
                .iter()
                .filter_map(|person| match &person.place {
                    Place::Driving(drive) => Some((drive.to, drive.vehicle)),
                    Place::At(_) | Place::Bus(_) | Place::Walking { .. } => None,
                })
                .filter(|&(to, _)| {
                    let to = town.entities().get::<&town::Building>(to);
                    to.is_ok_and(|to| to.kind == Kind::Commercial)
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
            if step % LOOK_EVERY == 0 || step + 1 == steps_per_day {
                let tick = world.tick();
                longest_wait = longest_wait.max(town.longest_wait_to_pull_out(tick));
                // The letters written and answered since the last look.
                let summary = town.summary(&world);
                let now = format!("day {:>2} {}", summary.day, time(summary.clock));
                let open = town.letters(world.graph(), tick);
                for letter in &open {
                    if writers.insert(letter.writer) {
                        said.push(format!("{now}  {}", letter.said()));
                    }
                }
                if let Some(letter) = open.first().filter(|_| fix)
                    && let Some(cost) = widen_way_to_work(&mut world, &mut town, letter.writer)
                {
                    fix = false;
                    let name = letter.name;
                    said.push(format!(
                        "{now}  The crew widens {name}'s way to work: {cost} m of road."
                    ));
                }
                writers.retain(|writer| open.iter().any(|letter| letter.writer == *writer));
                for thanks in town.thanks(tick) {
                    if thanks.at > looked {
                        answered += 1;
                        for_letters += thanks.paid;
                        said.push(format!("{now}  {} +{} m", thanks.said(), thanks.paid));
                    }
                }
                looked = tick;
            }
        }
        let summary = town.summary(&world);
        // The day that ended at the midnight in this row.
        let pay = (world.budget().last_day()).expect("midnight has passed");
        println!(
            "{:>3}  {:>6}  {:>4}  {:>5}  {:>7}  {:>5}  {:>8.1}  {:>8}  {:>3} at {}  {:>7.1}  {:>6.0}  {:>7}  {:>4}  {:>7}  {:>7}  {:>6}  {:>7}  {:>8}  {:>4}  {:>6}  {}",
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
            // The letters open at midnight, those answered in the day, and
            // what they paid.
            writers.len(),
            answered,
            for_letters,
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
    println!("letters and thanks, as they came:");
    for line in &said {
        println!("  {line}");
    }
}
