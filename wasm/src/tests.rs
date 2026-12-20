use super::*;
use sim::curve::Path;
use sim::graph::{Graph, LANE_WIDTH};
use sim::lanes;
use sim::town::Model;

mod arrows;
mod clipboard;
mod construction;
mod drawing;
mod highways;
mod history;
mod junctions;
mod panel_types;
mod progress;
mod surfaces;
mod traffic;

use std::collections::HashMap;

/// A road `level` levels up that bends to the left for 800 m through
/// the country of the demo, over a lake, with a lane more on its right,
/// the outside of the bend.
pub(crate) fn bend_wider_outside(level: i8) -> (Graph, SegmentId) {
    let mut graph = Graph::new();
    graph.set_terrain(sim::terrain::demo());
    let on_bend = |angle: f32| Vec2::new(790.0 + 400.0 * angle.sin(), 870.0 + 400.0 * angle.cos());
    let (start, end) = (on_bend(0.4), on_bend(2.4));
    let [a, b] = [start, end].map(|at| graph.add_node_at_level(at.x, at.y, level));
    let heading = Vec2::new(0.4_f32.cos(), -0.4_f32.sin());
    let curve = Bezier::arc_to(start, heading, end);
    let lanes = Lanes::one_way(2).with_lane_by_kerb(true);
    let road = graph.add_segment_with(a, b, curve, 14.0, lanes);
    (graph, road)
}

/// How far along a road `point` lies from the place `at` metres along
/// `centre`, its middle, m.
pub(crate) fn along_from(centre: &Path, at: f32, point: Vec2) -> f32 {
    (point - centre.point_at(at))
        .dot(centre.direction_at(at))
        .abs()
}

#[test]
fn the_bridge_view_carries_the_road_speed_and_skips_raised_decks_on_request() {
    for level in [0, 1] {
        let (graph, road) = bend_wider_outside(level);
        let speed = graph.segment(road).speed_limit;
        let sim = Sim::with(World::new(graph), Town::new());
        let mut expected = sim.bridges();
        expected.insert(2, speed);
        assert_eq!(sim.bridges_for_view(false), expected);
        if level == 0 {
            assert_eq!(sim.bridges_for_view(true), expected);
        } else {
            assert!(sim.bridges_for_view(true).is_empty());
        }
    }
}

#[test]
fn the_surface_and_the_bridge_of_a_bend_wider_on_one_side_end_level_with_its_middle() {
    let (graph, road) = bend_wider_outside(0);
    let centre = graph.segment(road).centre.clone();
    let wet = graph.terrain().over_water(&centre);
    assert_eq!(wet.len(), 1);
    let (from, to) = wet[0];
    let sim = Sim::with(World::new(graph), Town::new());
    // The first and the last point of the one shape in a list.
    let ends = |list: &[f32], head: usize| {
        assert_eq!(shapes(list, head, 0), 1);
        let point = |at: usize| Vec2::new(list[at], list[at + 1]);
        [point(head), point(list.len() - 2)]
    };
    let places = [
        (ends(&sim.road_surfaces(), 3), [0.0, centre.length()]),
        (
            ends(&sim.bridges(), 2),
            [from - BRIDGE_ABUTMENT, to + BRIDGE_ABUTMENT],
        ),
    ];
    for (points, along) in places {
        for (point, at) in points.into_iter().zip(along) {
            let off = along_from(&centre, at, point);
            assert!(off < 0.2, "{off} m from the place {at} m along");
        }
    }
}

/// Every vehicle, in the order of the rows of the frame.
fn ids(sim: &Sim) -> Vec<Entity> {
    let mut vehicles = sim.world.entities().query::<(Entity, &Motion)>();
    vehicles.iter().map(|(id, _)| id).collect()
}

/// Position, heading and level after the last step of every vehicle.
fn positions(sim: &Sim) -> HashMap<Entity, [f32; 4]> {
    let rows = sim.frame.as_chunks::<FLOATS_PER_VEHICLE>().0;
    ids(sim)
        .into_iter()
        .zip(rows)
        .map(|(id, row)| (id, [row[0], row[1], row[4], row[7]]))
        .collect()
}

/// How many shapes there are in a list where each starts with `head`
/// values, the one at `points` of them the number of points that follow.
fn shapes(list: &[f32], head: usize, points: usize) -> usize {
    let (mut at, mut count) = (0, 0);
    while at < list.len() {
        at += head + 2 * list[at + points] as usize;
        count += 1;
    }
    assert_eq!(at, list.len(), "a shape runs off the end of the list");
    count
}

/// The town of the old demo: a grid of streets with a few hundred people.
pub(crate) fn demo_sim() -> Sim {
    let world = World::new(maps::demo_country());
    let town = town::demo(world.graph());
    Sim::with(world, town)
}

/// Clear the test corridors before starting traffic or recording history.
fn demo_with_space() -> Sim {
    let mut sim = demo_sim();
    for [x, y, a, b] in [[150., 150., 300., 300.], [75., 200., 680., 200.]] {
        sim.road_click(x, y, 6., true, false, 8.);
        sim.road_preview(a, b, 6., true, false, 8.);
        for plot in sim.preview_buildings().as_chunks::<6>().0 {
            if plot[5] == 1. {
                assert!(sim.demolish_building(plot[0], plot[1]));
            }
        }
        sim.road_stop();
    }
    Sim::with(sim.world, sim.town)
}

/// A new game as `Sim::new` starts it, but with the winding lanes of
/// `maps::hamlet_with_lanes` already laid, for tests that need roads.
pub(crate) fn hamlet_sim() -> Sim {
    Sim::game(World::new(maps::hamlet_with_lanes()), town::hamlet())
}

#[test]
fn town_queues_count_slow_vehicles_with_a_turn_ahead_once_each() {
    let mut graph = Graph::new();
    let a = graph.add_node(0.0, 0.0);
    let b = graph.add_node(200.0, 0.0);
    let c = graph.add_node(400.0, 0.0);
    let d = graph.add_node(600.0, 0.0);
    let (ab, _) = graph.add_road(a, b, 14.0);
    let (bc, _) = graph.add_road(b, c, 14.0);
    let (cd, _) = graph.add_road(c, d, 14.0);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.world.spawn(vec![cd]).unwrap();
    assert_eq!(sim.queued_vehicles(), 0);
    sim.world.spawn(vec![bc, cd]).unwrap();
    let car = sim.world.spawn(vec![ab, bc, cd]).unwrap();
    sim.world.entities().get::<&mut Motion>(car).unwrap().speed = 0.99;
    assert_eq!(sim.queued_vehicles(), 2);
    sim.world.entities().get::<&mut Motion>(car).unwrap().speed = 1.0;
    assert_eq!(sim.queued_vehicles(), 1);
}

/// A crossroads at the origin of roads two lanes each way, from the east,
/// south, west and north ends, 200 m out.
pub(crate) fn wide_crossroads() -> (Graph, NodeId, [SegmentId; 4]) {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let arms = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)].map(|(x, y)| {
        let end = graph.add_node(x, y);
        let curve = Bezier::straight(graph.node(end).pos, Vec2::ZERO);
        graph.add_segment_with(end, middle, curve, 14.0, Lanes::two_way(2))
    });
    (graph, middle, arms)
}

/// Four roads that meet at the origin.
fn four_roads() -> Graph {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    for (x, y) in [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)] {
        let end = graph.add_node(x, y);
        graph.add_road(end, middle, 14.0);
    }
    graph
}

/// Where each building stands, in order, to compare towns whose
/// buildings were put up again in another order.
fn standing(sim: &Sim) -> Vec<[u32; 6]> {
    let buildings = sim.buildings();
    let mut standing: Vec<[u32; 6]> = (buildings.as_chunks::<6>().0.iter())
        .map(|building| building.map(f32::to_bits))
        .collect();
    standing.sort();
    standing
}

/// How many buildings a preview pulls down.
fn removed(sim: &Sim) -> usize {
    let buildings = sim.preview_buildings();
    let footprints = buildings.as_chunks::<6>().0.iter();
    footprints.filter(|footprint| footprint[5] == 1.0).count()
}

#[test]
fn parked_cars_follow_people_and_arrive_in_their_road_colour() {
    let mut sim = demo_sim();
    let mut left = HashMap::new();
    for _ in 0..6000 {
        sim.step();
        for (person, p) in sim
            .town
            .entities()
            .query::<(Entity, &town::Person)>()
            .iter()
        {
            if let town::Place::Driving(drive) = &p.place {
                let pose = sim.last_position[drive.vehicle.id() as usize].unwrap();
                assert_eq!(sim.frame[pose.row + 6], person.id() as f32);
                left.insert(person.id(), pose.position);
            }
        }
        let arrivals = sim.parking_arrivals();
        if let Some(row) = arrivals.as_chunks::<7>().0.iter().find(|r| r[2] == 0.) {
            let paint = row[1] as u32;
            assert_eq!(left[&paint].to_array(), [row[3], row[4]]);
            assert!(
                sim.parked_people()
                    .as_chunks::<2>()
                    .0
                    .contains(&[row[0] as u32, paint])
            );
            assert_eq!(
                sim.parked_people(),
                Sim::load(&sim.save()).unwrap().parked_people()
            );
            return;
        }
    }
    panic!("no drive ended");
}
