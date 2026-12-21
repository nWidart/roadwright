//! Built-in maps.

use glam::Vec2;

use crate::curve::{Bezier, unit_vector};
use crate::dice::Rng;
use crate::editor;
use crate::graph::{Graph, Lanes, NodeId};
use crate::terrain::{self, Country, Ground};
use crate::town::{self, Town};

pub const DEMO_COLS: u32 = 6;
pub const DEMO_ROWS: u32 = 6;
const DEMO_SPACING: f32 = 150.0;
/// How far round a made-up hamlet the land is looked at, m.
const ROOM_REACH: f32 = 450.0;
/// How much of the land round a made-up hamlet has to be dry for the town
/// to grow.
const DRY_SHARE: f32 = 0.7;
/// 30 km/h residential streets.
pub const DEMO_STREET_SPEED: f32 = 30.0 / 3.6;
/// 50 km/h ring road.
pub const DEMO_RING_SPEED: f32 = 50.0 / 3.6;

/// A small town: a grid of slow two-way streets inside a faster ring road.
/// Every route between two points has many equal-length alternatives, and the
/// ring is often the quicker way round.
pub fn demo() -> Graph {
    let mut graph = Graph::new();
    for row in 0..DEMO_ROWS {
        for col in 0..DEMO_COLS {
            graph.add_node(col as f32 * DEMO_SPACING, row as f32 * DEMO_SPACING);
        }
    }
    let speed = |on_ring: bool| {
        if on_ring {
            DEMO_RING_SPEED
        } else {
            DEMO_STREET_SPEED
        }
    };
    for row in 0..DEMO_ROWS {
        for col in 0..DEMO_COLS {
            if col + 1 < DEMO_COLS {
                let on_ring = row == 0 || row == DEMO_ROWS - 1;
                graph.add_road(demo_node(col, row), demo_node(col + 1, row), speed(on_ring));
            }
            if row + 1 < DEMO_ROWS {
                let on_ring = col == 0 || col == DEMO_COLS - 1;
                graph.add_road(demo_node(col, row), demo_node(col, row + 1), speed(on_ring));
            }
        }
    }
    graph
}

/// The demo town in its country: the same roads, with mountains, a river
/// and a lake round them.
pub fn demo_country() -> Graph {
    let mut graph = demo();
    graph.set_terrain(terrain::demo());
    graph
}

/// The map that the game starts on: open country on the bank of a river,
/// with no roads. The player lays the first ones.
pub fn hamlet() -> Graph {
    let mut graph = Graph::new();
    let mut country = terrain::demo();
    country.tiles = terrain::Tiles::around(Vec2::new(220.0, 480.0));
    graph.set_terrain(country);
    graph
}

/// The map of `hamlet` with a few winding lanes on it, for tests and
/// examples that want roads from the start. A main street in three pieces
/// from west to east, a lane north from its first junction and a lane south
/// from its second, in that order.
pub fn hamlet_with_lanes() -> Graph {
    let mut graph = hamlet();
    // Each lane by the places it runs between and the way it heads at each.
    let lanes = [
        ((20.0, 560.0), (1.0, -1.1), (140.0, 500.0), (1.0, -0.2)),
        ((140.0, 500.0), (1.0, -0.2), (275.0, 470.0), (1.0, 0.1)),
        ((275.0, 470.0), (1.0, 0.1), (400.0, 500.0), (1.0, 0.7)),
        ((140.0, 500.0), (0.15, -1.0), (210.0, 335.0), (0.8, -0.6)),
        ((275.0, 470.0), (0.1, 1.0), (305.0, 600.0), (-0.3, 1.0)),
    ];
    let mut nodes: Vec<(Vec2, NodeId)> = Vec::new();
    let mut node_at = |graph: &mut Graph, (x, y): (f32, f32)| {
        let pos = Vec2::new(x, y);
        let known = nodes
            .iter()
            .find(|(at, _)| *at == pos)
            .map(|&(_, node)| node);
        known.unwrap_or_else(|| {
            let node = graph.add_node(x, y);
            nodes.push((pos, node));
            node
        })
    };
    for (from, leaving, to, arriving) in lanes {
        let (start, end) = (node_at(&mut graph, from), node_at(&mut graph, to));
        let curve = Bezier::between(from.into(), leaving.into(), to.into(), arriving.into());
        graph.add_segment(start, end, curve, DEMO_STREET_SPEED, true);
    }
    graph
}

/// A new map for each game: a made-up country, picked by `seed`, with no
/// roads. The same seed always makes the same map.
pub fn made_up(seed: u32) -> (Graph, Town) {
    made_up_in(seed, false, false)
}

/// The map of `made_up` with lanes like those of `hamlet_with_lanes`, of a
/// new shape, for tests that want roads from the start.
pub fn made_up_with_lanes(seed: u32) -> (Graph, Town) {
    made_up_in(seed, true, false)
}

/// The numeric web session checks early resource access before accepting a
/// country. Existing saves always use the terrain stored in their bytes.
pub fn generated(seed: u32) -> (Graph, Town) {
    made_up_in(seed, false, true)
}

fn made_up_in(seed: u32, with_lanes: bool, scout: bool) -> (Graph, Town) {
    // Countries are made up until one can be played: nearly every seed
    // gives one at the first try.
    (0u32..)
        .find_map(|try_| {
            let mut rng = Rng::new(u64::from(seed) | u64::from(try_) << 32);
            let country = terrain::country(&mut rng);
            let lanes = if with_lanes {
                hamlet_lanes(&mut rng, &country)
            } else {
                Vec::new()
            };
            hamlet_in(country, &lanes).filter(|(graph, town)| !scout || town.viable_land(graph))
        })
        .expect("a map that can be played")
}

/// Lanes like those of `hamlet`, in the same order, round the hamlet site
/// of `country`: a bowed main street along the river in three pieces, a lane
/// away from the river from its first junction and a shorter one towards
/// the river from its second. Every length and angle is a little different.
fn hamlet_lanes(rng: &mut Rng, country: &Country) -> Vec<Bezier> {
    let along = country.along * rng.sign();
    let away = country.away;
    // A place `x` m along the river and `y` m away from it, from the site.
    let at = |x: f32, y: f32| country.site + along * x + away * y;
    // The main street bows one way or the other, as `bow * (x / 200)²`
    // m away from the river at `x` m along it, and wobbles a little.
    let bow = rng.between(35.0, 60.0) * rng.sign();
    let xs = [(-190.0, 20.0), (-60.0, 15.0), (75.0, 15.0), (200.0, 20.0)]
        .map(|(x, spread): (f32, f32)| x + rng.between(-spread, spread));
    let main = xs.map(|x| at(x, bow * (x / 200.0).powi(2) + rng.between(-5.0, 5.0)));
    let heading = |x: f32| (along + away * 2.0 * bow * x / 200.0_f32.powi(2)).normalize();
    let mut lanes: Vec<Bezier> = (0..3)
        .map(|index| {
            let (from, to) = (xs[index], xs[index + 1]);
            Bezier::between(main[index], heading(from), main[index + 1], heading(to))
        })
        .collect();
    for (from, way, length) in [
        (main[1], away, (140.0, 180.0)),
        (main[2], -away, (90.0, 120.0)),
    ] {
        let leaving = way.rotate(unit_vector(rng.between(-0.35, 0.35)));
        let bend = rng.between(0.3, 0.7) * rng.sign();
        let arriving = leaving.rotate(unit_vector(bend));
        let to = from + (leaving + arriving).normalize() * rng.between(length.0, length.1);
        lanes.push(Bezier::between(from, leaving, to, arriving));
    }
    lanes
}

/// The graph and town of a made-up hamlet with `lanes` in `country`, if it
/// can be played: every lane can be built on dry land and there is land
/// round it to grow on.
fn hamlet_in(country: Country, lanes: &[Bezier]) -> Option<(Graph, Town)> {
    let room: Vec<Vec2> = (-9..=9)
        .flat_map(|x| (-9..=9).map(move |y| Vec2::new(x as f32, y as f32) * 50.0))
        .filter(|offset| offset.length() <= ROOM_REACH)
        .map(|offset| country.site + offset)
        .collect();
    let dry = room
        .iter()
        .filter(|&&point| country.terrain.ground_at(point) == Ground::Land)
        .count();
    if (dry as f32) < DRY_SHARE * room.len() as f32 {
        return None;
    }
    let mut graph = Graph::new();
    graph.set_terrain(country.terrain);
    // It builds nothing if any lane cannot be built.
    editor::build_layout(&mut graph, lanes, DEMO_STREET_SPEED, Lanes::default());
    let roads: Vec<_> = graph.live_segments().collect();
    let wet = roads.iter().any(|&road| {
        let centre = &graph.segment(road).centre;
        !graph.terrain().over_water(centre).is_empty()
    });
    if roads.len() != lanes.len() || wet {
        return None;
    }
    Some((graph, town::hamlet()))
}

/// The node at a grid position on the demo map.
pub fn demo_node(col: u32, row: u32) -> NodeId {
    assert!(
        col < DEMO_COLS && row < DEMO_ROWS,
        "({col}, {row}) is off the demo map"
    );
    NodeId(row * DEMO_COLS + col)
}

/// Origin and destination of the `index`-th trip of a fixed stream of demo
/// traffic that spreads over the whole map. The two nodes always differ.
pub fn demo_trip(index: u32) -> (NodeId, NodeId) {
    // 6 * index is never congruent to -5 modulo 36, so the nodes never match.
    let nodes = DEMO_COLS * DEMO_ROWS;
    let index = index % nodes;
    (NodeId(index * 7 % nodes), NodeId((index * 13 + 5) % nodes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::shortest_route;

    #[test]
    fn demo_trips_go_somewhere_and_start_everywhere() {
        let nodes = DEMO_COLS * DEMO_ROWS;
        let mut origins: Vec<NodeId> = (0..nodes)
            .map(|index| {
                let (from, to) = demo_trip(index);
                assert_ne!(from, to, "trip {index}");
                from
            })
            .collect();
        origins.sort();
        origins.dedup();
        assert_eq!(origins.len() as u32, nodes);
    }

    #[test]
    fn corner_to_corner_takes_the_ring() {
        let graph = demo();
        let from = demo_node(0, 0);
        let to = demo_node(DEMO_COLS - 1, DEMO_ROWS - 1);
        let route = shortest_route(&graph, from, to, |edge| graph.free_flow_time(edge)).unwrap();

        assert_eq!(route.len() as u32, DEMO_COLS - 1 + DEMO_ROWS - 1);
        assert!(
            route
                .iter()
                .all(|&edge| graph.edge(edge).speed_limit == DEMO_RING_SPEED)
        );
    }

    #[test]
    fn every_seed_makes_a_hamlet_that_can_be_played() {
        for seed in 0..60 {
            let (graph, _) = made_up_with_lanes(seed);
            // Its lanes wind: each turns along its length.
            for segment in graph.live_segments() {
                let road = &graph.segment(segment).centre;
                let turn = road
                    .direction_at(0.0)
                    .angle_to(road.direction_at(road.length()));
                assert!(turn.abs() > 0.1, "seed {seed}: {segment:?} turns {turn}");
            }
            for node in graph.live_nodes() {
                assert!(
                    graph.terrain().is_dry(graph.node(node).pos, 20.0),
                    "seed {seed}"
                );
            }
        }
    }

    #[test]
    fn a_seed_always_makes_the_same_map_and_another_seed_another() {
        let roads = |seed| {
            let (graph, _) = made_up_with_lanes(seed);
            graph
                .live_nodes()
                .map(|node| graph.node(node).pos)
                .collect::<Vec<_>>()
        };
        assert_eq!(roads(11), roads(11));
        assert_ne!(roads(11), roads(12));
    }
}
