//! The day's pay: metres of road for the workers who got to work on time,
//! and the toll for the crossings of through drivers.

use glam::Vec2;
use sim::budget::{Crossings, Day, FLOOR, FOR_EACH_ON_TIME};
use sim::graph::{Graph, Lanes};
use sim::maps;
use sim::town::{self, Model, Town};
use sim::upgrade;
use sim::world::World;

/// The speed limit of the street, m/s.
const SPEED: f32 = 10.0;

/// A street 300 m long from the origin east, with cottages along its north
/// side and workshops along its south side, and people moved in. Roads
/// cost metres there, as in the game.
fn street_town() -> (World, Town) {
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
    graph.add_road(west, east, SPEED);
    let mut town = Town::new();
    let mut put = |x: f32, y: f32, model: Model| {
        let site = town.site_near(&graph, Vec2::new(x, y), model).unwrap();
        town.place(&graph, site).unwrap();
    };
    for place in 0..7 {
        put(40.0 + 36.0 * place as f32, -12.0, Model::Cottage);
    }
    for place in 0..4 {
        put(60.0 + 60.0 * place as f32, 12.0, Model::Workshop);
    }
    town.end_stroke();
    town.settle(&graph, 20);
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    (world, town)
}

/// Runs the town to the midnight that ends day `day`. Returns how that day
/// went.
fn run_day(town: &mut Town, world: &mut World, day: u32) -> Day {
    while town.summary(world).day <= day {
        town.step(world);
    }
    world.budget().last_day().expect("a day has ended")
}

/// Makes the street a road that is driven at `speed` m/s.
fn slow_the_street(town: &Town, world: &mut World, speed: f32) {
    let picks = upgrade::picks(world.graph(), &[Vec2::new(150.0, 0.0)], 5.0);
    let slower = upgrade::plan(
        world.graph(),
        town,
        u32::MAX,
        &picks,
        Lanes::two_way(1),
        speed,
    );
    assert_eq!(slower.cost, 0, "the same road, only slower");
    assert!(upgrade::build(world, &slower), "{}", slower.summary());
}

#[test]
fn the_record_of_a_day_names_the_day_and_counts_its_workers() {
    let (mut world, mut town) = street_town();
    let start = world.budget().metres();
    assert_eq!(world.budget().last_day(), None);

    let first = run_day(&mut town, &mut world, 1);
    assert_eq!(first.day, 1);
    let workers = town.summary(&world).workers;
    let second = run_day(&mut town, &mut world, 2);
    assert_eq!(second.day, 2);

    // Everyone who has a job when a day begins has a shift that day, and
    // so has someone who takes a job that day and sets off for its
    // shift. On a quiet street they know by the second day, nearly all
    // get in on time.
    assert!(workers >= 15, "{workers} workers");
    let by_night = town.summary(&world).workers;
    assert!((workers..=by_night).contains(&second.workers));
    assert!(second.on_time <= second.workers);
    assert!(
        second.on_time * 10 >= second.workers * 9,
        "{} of {} on time",
        second.on_time,
        second.workers
    );
    // The crew has what the two days paid.
    let earned = (first.earned + second.earned) as i32;
    assert_eq!(world.budget().metres(), start + earned);
}

#[test]
fn a_town_where_more_workers_get_in_on_time_earns_more() {
    let (mut world, mut town) = street_town();
    run_day(&mut town, &mut world, 1);
    let quick = run_day(&mut town, &mut world, 2);

    // The same town, with a street that has become slow overnight: people
    // set off when they always did, and most get in late.
    let (mut world, mut town) = street_town();
    run_day(&mut town, &mut world, 1);
    let workers = town.summary(&world).workers;
    slow_the_street(&town, &mut world, 1.0);
    let slow = run_day(&mut town, &mut world, 2);

    // Those who had a job when the day began have a shift on both
    // streets. Someone who takes a job that day may set off for one too.
    assert!(slow.workers >= workers && quick.workers >= workers);
    assert!(
        slow.on_time < quick.on_time,
        "{} on time on the slow street, {} on the quick one",
        slow.on_time,
        quick.on_time
    );
    assert!(slow.earned < quick.earned);
}

#[test]
fn a_jammed_town_where_nobody_is_on_time_still_earns_the_floor() {
    let (mut world, mut town) = street_town();
    run_day(&mut town, &mut world, 1);
    let before = world.budget().metres();
    // A street that hardly moves: nobody gets to work that day.
    slow_the_street(&town, &mut world, 0.05);
    let jammed = run_day(&mut town, &mut world, 2);

    assert!(jammed.workers >= 15, "{} workers", jammed.workers);
    assert_eq!(jammed.on_time, 0);
    assert_eq!(jammed.earned, FLOOR);
    const { assert!(FLOOR > 0) };
    assert_eq!(world.budget().metres(), before + FLOOR as i32);
}

#[test]
fn the_toll_for_crossings_is_paid_on_top_of_the_pay_and_not_with_free_build() {
    for free in [false, true] {
        let mut world = World::new(maps::hamlet());
        let mut town = town::hamlet(world.graph()).expect("the hamlet fits");
        world.budget_mut().set_free(free);
        assert!(town.set_gate_open(0, true) && town.set_gate_open(1, true));
        run_day(&mut town, &mut world, 1);
        let before = world.budget().metres();
        let day = run_day(&mut town, &mut world, 2);

        // Through drivers crossed in good time on the hamlet's quiet roads.
        assert!(day.crossings.in_good_time > 0, "{day:?}");
        if free {
            assert_eq!((day.earned, day.toll), (0, 0));
            assert_eq!(world.budget().metres(), before);
            continue;
        }
        assert_eq!(day.toll, day.crossings.toll());
        let for_workers = FLOOR + (FOR_EACH_ON_TIME * day.on_time as f32).round() as u32;
        assert_eq!(day.earned, for_workers + day.toll);
        assert_eq!(world.budget().metres(), before + day.earned as i32);
    }
}

#[test]
fn with_the_gates_shut_a_day_pays_no_toll() {
    let mut world = World::new(maps::hamlet());
    let mut town = town::hamlet(world.graph()).expect("the hamlet fits");
    world.budget_mut().set_free(false);
    assert_eq!(town.gates().len(), 2);
    assert!(town.gates().iter().all(|gate| !gate.open));
    for ended in 1..=2 {
        let day = run_day(&mut town, &mut world, ended);
        assert_eq!((day.crossings, day.toll), (Crossings::default(), 0));
        let for_workers = FLOOR + (FOR_EACH_ON_TIME * day.on_time as f32).round() as u32;
        assert_eq!(day.earned, for_workers);
    }
}
