//! The demo town over many days, as the player first sees it.

use sim::maps;
use sim::town::{self, DAY};
use sim::vehicle::Trip;
use sim::world::{DT, World};

/// The most anyone in the demo town may wait to pull out of their drive, s.
/// The town has waits of up to about ten minutes at its busiest; this is
/// a fair way above that, so the test fails when someone is shut in for
/// good, not when the traffic shifts a little.
const LONGEST_WAIT: f32 = 900.0;
/// Three game days leave room above the 637 s baseline but catch a
/// driver sent round the same queues for over 1100 s by repeated detours.
const LONGEST_TRIP: f32 = 3.0 * DAY;
/// The hardest anyone may brake, m/s²: the hard braking of a driver who
/// stops for a junction, with half a metre a second squared to spare. Harder
/// than that is an emergency stop.
const HARDEST_BRAKING: f32 = 6.5;
const DAYS: u32 = 16;
/// How often the longest wait to pull out is looked at, in steps.
const LOOK_EVERY: u64 = 100;

/// How a day went: the people at its end, the most cars on the roads at
/// once, how many times as long as alone drives to work took at its end,
/// how many moved out and how many changed job.
struct Day {
    people: u32,
    most_cars: usize,
    commute: f32,
    moved_out: u32,
    changed_job: u32,
}

/// The demo town is jammed by its second day. People who are bored of it
/// move out and people with bad drives change job, so it should shrink a
/// little and calm down, and then settle rather than keep emptying.
#[test]
fn the_demo_town_runs_sixteen_days_with_no_lock_up_and_settles_after_a_jam() {
    let mut world = World::new(maps::demo_country());
    // The yield signs the road tool would put up where the streets meet
    // the faster ring road.
    world.sign_every_junction();
    let mut town = town::demo(world.graph());
    let steps_per_day = (DAY / DT) as u64;
    let mut days = Vec::new();
    for day in 1..=DAYS {
        let mut trips = 0;
        let mut longest = 0_f32;
        let mut braking: f32 = 0.0;
        let mut most_cars = 0;
        for step in 0..steps_per_day {
            town.step(&mut world);
            for trip in world.arrivals() {
                trips += 1;
                longest = longest.max(trip.travel_time);
            }
            braking = braking.max(world.hardest_braking());
            most_cars = most_cars.max(world.vehicle_count());
            if step % LOOK_EVERY == 0 {
                let wait = town.longest_wait_to_pull_out(world.tick());
                assert!(
                    wait <= LONGEST_WAIT,
                    "day {day}: waited {wait} s to pull out"
                );
            }
        }
        // A town that has locked up makes few trips: on a good day it
        // makes about 500. The first day makes fewer, as most of those who
        // live here start work on the second.
        let fewest = if day == 1 { 100 } else { 150 };
        assert!(trips > fewest, "day {day}: only {trips} trips");
        // A stranded driver never appears in the arrivals.
        for trip in world.entities().query::<&Trip>().iter() {
            longest = longest.max((world.tick() - trip.spawn_tick) as f32 * DT);
        }
        assert!(
            longest <= LONGEST_TRIP,
            "day {day}: a trip took {longest} s"
        );
        assert!(
            braking <= HARDEST_BRAKING,
            "day {day}: braked at {braking} m/s²"
        );
        // Nobody drives into a junction with no room to leave it.
        assert_eq!(world.entries_without_room(), 0, "day {day}");
        let summary = town.summary(&world);
        days.push(Day {
            people: summary.people,
            most_cars,
            commute: summary.commute.expect("people drive"),
            moved_out: summary.moved_out,
            changed_job: summary.changed_job,
        });
    }

    let most = town.summary(&world).most_people;
    let people: Vec<u32> = days.iter().map(|day| day.people).collect();
    // Some leave, but the town keeps three in four of its most people. The
    // better the traffic flows, the more move in at first, and the more of
    // them busy roads make unhappy later.
    assert!(days.iter().map(|day| day.moved_out).sum::<u32>() > 0);
    let fewest = *people.iter().min().unwrap();
    assert!(fewest * 4 >= most * 3, "{people:?}");
    // It settles: over its last six days it neither empties nor fills by
    // more than 3 in a hundred of its most people.
    let last_six = &people[people.len() - 6..];
    let (low, high) = (
        last_six.iter().min().unwrap(),
        last_six.iter().max().unwrap(),
    );
    assert!((high - low) * 100 <= 3 * most, "{people:?}");

    // And it is calmer than in its jam. A town where nobody leaves or
    // changes job still has at its end about the most cars of its jam, and
    // drives that take 3 times as long as alone where the worst of the jam
    // took 3.3 times as long.
    let (jam, late) = (&days[1..4], &days[days.len() - 4..]);
    let most_cars = |days: &[Day]| days.iter().map(|day| day.most_cars).max().unwrap();
    let (cars_late, cars_jam) = (most_cars(late), most_cars(jam));
    assert!(
        cars_late * 100 <= cars_jam * 95,
        "{cars_late} cars after {cars_jam}"
    );
    let worst_jam = jam.iter().map(|day| day.commute).fold(0.0, f32::max);
    let mean_late = late.iter().map(|day| day.commute).sum::<f32>() / late.len() as f32;
    // Fast-adapting drivers keep the initial jam milder (~2.6x vs old 3.3x),
    // and the town still calms noticeably as it settles.
    assert!(
        mean_late <= 0.9 * worst_jam,
        "{mean_late} after {worst_jam}"
    );

    // People change job now and then: late on, fewer than 3 in a hundred
    // a day.
    let last_six = &days[days.len() - 6..];
    let changes: u32 = last_six.iter().map(|day| day.changed_job).sum();
    let people_late: u32 = last_six.iter().map(|day| day.people).sum();
    assert!(changes > 0);
    assert!(
        changes * 100 < 3 * people_late,
        "{changes} changes in 6 days"
    );
}
