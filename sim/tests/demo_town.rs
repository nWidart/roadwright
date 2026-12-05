//! The demo town over many days, as the player first sees it.

use sim::maps;
use sim::town::{self, DAY};
use sim::world::{DT, World};

/// The most anyone in the demo town may wait to pull out of their drive, s.
/// The town has waits of up to about ten minutes at its busiest; this is
/// a fair way above that, so the test fails when someone is shut in for
/// good, not when the traffic shifts a little.
const LONGEST_WAIT: f32 = 900.0;
/// The hardest anyone may brake, m/s²: the hard braking of a driver who
/// stops for a junction, with half a metre a second squared to spare. Harder
/// than that is an emergency stop.
const HARDEST_BRAKING: f32 = 6.5;
const DAYS: u32 = 16;
/// How often the longest wait to pull out is looked at, in steps.
const LOOK_EVERY: u64 = 100;

#[test]
fn the_demo_town_runs_sixteen_days_with_no_lock_up_and_no_long_wait_to_pull_out() {
    let mut world = World::new(maps::demo_country());
    let mut town = town::demo(world.graph());
    let steps_per_day = (DAY / DT) as u64;
    for day in 1..=DAYS {
        let mut trips = 0;
        let mut braking: f32 = 0.0;
        for step in 0..steps_per_day {
            town.step(&mut world);
            trips += world.arrivals().len();
            braking = braking.max(world.hardest_braking());
            if step % LOOK_EVERY == 0 {
                let wait = town.longest_wait_to_pull_out(world.tick());
                assert!(
                    wait <= LONGEST_WAIT,
                    "day {day}: waited {wait} s to pull out"
                );
            }
        }
        // A town that has locked up makes few trips: on a good day it
        // makes about 300.
        assert!(trips > 150, "day {day}: only {trips} trips");
        assert!(
            braking <= HARDEST_BRAKING,
            "day {day}: braked at {braking} m/s²"
        );
        // Nobody drives into a junction with no room to leave it.
        assert_eq!(world.entries_without_room(), 0, "day {day}");
    }
}
