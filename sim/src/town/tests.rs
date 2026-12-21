use super::*;

mod buildings;
mod commutes;
mod environment;
mod growth;
mod happiness;
mod job_trial;
mod jobs;
mod outings;
mod roads;
mod routes;
mod shifts;
mod shop_service;

use crate::curve::Bezier;
use crate::graph::{Edit, Lanes, NodeId};
use crate::maps;
use crate::upgrade;
use crate::vehicle::Leg;

/// Distance from the middle of a road to the middle of a small building
/// on it, m.
const SETBACK: f32 = LANE_WIDTH + PAVEMENT + BUILDING_SIZE / 2.0;

/// A street 300 m long from the origin east, with nothing on it.
pub(super) fn street() -> Graph {
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
    graph.add_road(west, east, 10.0);
    graph
}

/// Puts up a building beside the road nearest a point.
pub(super) fn put(town: &mut Town, graph: &Graph, x: f32, y: f32, model: Model) -> Entity {
    let site = town.site_near(graph, Vec2::new(x, y), model).unwrap();
    town.place(graph, site).unwrap()
}

/// That street with cottages along its north side and workshops along
/// its south side, and people moved in.
pub(super) fn street_town() -> (World, Town) {
    let graph = street();
    let mut town = Town::new();
    for place in 0..7 {
        put(
            &mut town,
            &graph,
            40.0 + 36.0 * place as f32,
            -12.0,
            Model::SmallResidential,
        );
    }
    for place in 0..4 {
        put(
            &mut town,
            &graph,
            60.0 + 60.0 * place as f32,
            12.0,
            Model::SmallOffice,
        );
    }
    town.end_stroke();
    town.settle(&graph, 16);
    (World::new(graph), town)
}

fn buildings(town: &Town) -> Vec<Building> {
    let mut buildings = town.entities.query::<&Building>();
    buildings.iter().copied().collect()
}

fn people(town: &Town) -> Vec<Person> {
    let mut people = town.entities.query::<&Person>();
    people.iter().cloned().collect()
}

fn run_until(town: &mut Town, world: &mut World, day_wanted: u32, time_of_day: f32) {
    while day(world.tick()) < day_wanted || clock(world.tick()) < time_of_day {
        town.step(world);
    }
}

#[test]
fn a_road_built_over_buildings_pulls_them_down_and_a_cut_road_keeps_its_doors() {
    let (mut world, mut town) = street_town();
    let before = buildings(&town).len();
    let homes_before = town.census().homes;
    assert!(homes_before > 3 && before > homes_before as usize);

    // A new road along the north side, through the row of homes.
    world.edit(|graph| {
        let (from, to) = (
            graph.add_node(0.0, -SETBACK),
            graph.add_node(300.0, -SETBACK),
        );
        let (lane, _) = graph.add_road(from, to, 10.0);
        let edit = Edit {
            added_nodes: vec![from, to],
            added_segments: vec![graph.edge(lane).segment],
            ..Edit::default()
        };
        (edit, ())
    });
    // Before anyone new moves to town.
    town.roads_changed(&world);
    let census = town.census();
    assert_eq!((census.homes, census.people, census.workers), (0, 0, 0));
    let left = buildings(&town);
    assert_eq!(left.len(), before - homes_before as usize);
    assert!(left.iter().all(|building| building.taken == 0));

    // The street cut in two: every door is on one of the pieces.
    let street = left[0].door.segment;
    let edit = world.edit(|graph| {
        let road = graph.segment(street).clone();
        let middle = graph.add_node(150.0, 0.0);
        graph.remove_segment(street);
        let pieces = [(road.from, middle), (middle, road.to)].map(|(from, to)| {
            let (lane, _) = graph.add_road(from, to, 10.0);
            graph.edge(lane).segment
        });
        let edit = Edit {
            removed_segments: vec![street],
            added_nodes: vec![middle],
            added_segments: pieces.to_vec(),
            ..Edit::default()
        };
        (edit.clone(), edit)
    });
    town.step(&mut world);
    for building in buildings(&town) {
        assert!(edit.added_segments.contains(&building.door.segment));
        let kerb = world
            .graph()
            .segment(building.door.segment)
            .centre
            .point_at(building.door.along);
        let setback = LANE_WIDTH + PAVEMENT + building.model.size().y / 2.0;
        assert!((kerb.distance(building.pos) - setback).abs() < 0.01);
    }
    // And back on the whole street when the cut is undone.
    assert!(world.undo());
    town.step(&mut world);
    assert!(
        buildings(&town)
            .iter()
            .all(|building| building.door.segment == street)
    );
}

/// The people of a town who have a job, each with where they work.
fn workers(town: &Town) -> Vec<(Entity, Entity)> {
    let mut people = town.entities.query::<(Entity, &Person)>();
    let mut workers: Vec<(Entity, Entity)> = (people.iter())
        .filter_map(|(id, person)| Some((id, person.work?)))
        .collect();
    workers.sort();
    workers
}

/// Sets the time of day at which someone's shift starts.
fn set_shift(town: &mut Town, id: Entity, shift: f32) {
    town.entities.get::<&mut Person>(id).unwrap().shift = shift;
}

/// The first worker of the street town, with a shift that is made to
/// start at `shift`, and where they work.
fn worker(town: &mut Town, shift: f32) -> (Entity, Entity) {
    let (id, work) = workers(town)[0];
    set_shift(town, id, shift);
    (id, work)
}

/// Someone's drive from home to their work ends at step `tick`. They
/// set off for the shift that starts nearest then.
fn drive_in(town: &mut Town, graph: &Graph, id: Entity, tick: u64) {
    town.entities.get::<&mut Person>(id).unwrap().bound_for = None;
    ends_drive_in(town, graph, id, tick);
}

/// Someone's drive from home to their work ends at step `tick`, for
/// the shift that they are bound for.
fn ends_drive_in(town: &mut Town, graph: &Graph, id: Entity, tick: u64) {
    let vehicle = Entity::DANGLING;
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    person.place = Place::Driving(Drive {
        vehicle,
        from: person.home,
        to: person.work.expect("they have a job"),
        thinking: Thinking {
            choice: Choice::New,
            expected: 20.0,
            empty_roads: 16.0,
            known: 0,
            roads: 1,
        },
        waited: 0.0,
    });
    town.driving.insert(vehicle, id);
    let arrival = Arrival {
        vehicle,
        travel_time: 20.0,
        legs: Vec::new(),
    };
    town.arrived(graph, tick, &arrival);
}

/// Whether someone had a shift on a day, and was on time for it.
fn shift_on(town: &Town, id: Entity, day_wanted: u32) -> Option<bool> {
    let person = town.entities.get::<&Person>(id).unwrap();
    person.shift_on(day_wanted)
}

#[test]
fn the_same_town_plays_out_the_same_way_every_time() {
    let play = || {
        let mut world = World::new(maps::demo());
        let mut town = demo(world.graph());
        for _ in 0..9000 {
            town.step(&mut world);
        }
        let mut vehicles = world.entities().query::<&crate::vehicle::Motion>();
        let along: f32 = vehicles.iter().map(|motion| motion.pos).sum();
        (town.summary(&world), world.vehicle_count(), along)
    };
    let (first, second) = (play(), play());
    assert!(first.1 > 10, "{} vehicles", first.1);
    assert_eq!(first, second);
}

#[test]
fn the_inspector_says_who_someone_is_and_why_they_drive_as_they_do() {
    let mut world = World::new(maps::demo());
    let mut town = demo(world.graph());
    // Until someone is on the road.
    while world.vehicle_count() == 0 {
        town.step(&mut world);
    }
    let (&vehicle, &person) = town.driving.iter().next().unwrap();
    assert_eq!(town.driver(vehicle), Some(person));
    let text = town.describe(&world, person).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].contains("Works "), "{text}");
    assert!(lines[1].starts_with("Driving to "), "{text}");
    assert!(lines[2].starts_with("First time on this trip"), "{text}");
    assert!(lines[3].starts_with("Expects "), "{text}");

    let places = town.whereabouts(&world, person).unwrap();
    let (_to, in_vehicle) = places.driving.unwrap();
    assert_eq!(in_vehicle, vehicle);
    assert!(places.now.distance(places.home) < 40.0);

    let home = town.entities.get::<&Person>(person).unwrap().home;
    assert!(town.residents(home).contains(&person));
    assert_eq!(town.building_at(places.home), Some(home));
    assert!(
        town.describe_building(&world, home)
            .unwrap()
            .contains("residents.")
    );
}
mod walking;
