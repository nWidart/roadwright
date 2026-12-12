use glam::Vec2;
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;
use sim::curve::{Bezier, Path};
use sim::graph::Graph;
use sim::route::shortest_route;
use sim::save::{load, save};
use sim::town::Town;
use sim::world::World;

fn curve() -> impl Strategy<Value = Bezier> {
    let point = (-100.0f32..100.0, -100.0f32..100.0);
    prop::array::uniform4(point).prop_map(|points| Bezier(points.map(Vec2::from)))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn split_halves_trace_the_original(curve in curve(), cut in 0.0f32..1.0, t in 0.0f32..1.0) {
        let (first, second) = curve.split(cut);
        prop_assert_eq!(first.start(), curve.start());
        prop_assert_eq!(second.end(), curve.end());
        prop_assert_eq!(first.end(), second.start());
        prop_assert!(first.end().distance(curve.point(cut)) < 1e-4);
        prop_assert!(first.point(t).distance(curve.point(cut * t)) < 1e-3);
        prop_assert!(second.point(t).distance(curve.point(cut + (1.0 - cut) * t)) < 1e-3);
    }

    #[test]
    fn reversing_a_curve_traces_it_backwards(curve in curve(), t in 0.0f32..1.0) {
        let back = curve.reversed();
        prop_assert_eq!(back.reversed(), curve);
        prop_assert!(back.point(1.0 - t).distance(curve.point(t)) < 1e-3);
    }

    #[test]
    fn reversed_path_mirrors_distances(
        x in 30.0f32..120.0, y in 30.0f32..120.0, offset in -3.0f32..3.0, t in 0.0f32..1.0,
    ) {
        let turn = Bezier::around(Vec2::ZERO, Vec2::new(x, 0.0), Vec2::new(x, y));
        let path = Path::along(&turn, offset);
        let back = path.reversed();
        prop_assert_eq!(back.length(), path.length());
        for distance in [0.0, t * path.length(), path.length()] {
            let mirrored = path.length() - distance;
            prop_assert!(back.point_at(mirrored).distance(path.point_at(distance)) < 1e-3);
            prop_assert!(back.direction_at(mirrored).distance(-path.direction_at(distance)) < 1e-3);
        }
    }

    #[test]
    fn a_saved_street_keeps_its_routes(
        roads in prop::collection::vec((40u16..200, 5u8..25, any::<bool>()), 1..=8),
    ) {
        let mut graph = Graph::new();
        let start = graph.add_node(0.0, 0.0);
        let mut end = start;
        let mut x = 0.0;
        let mut outward = Vec::new();
        let mut inward = Vec::new();
        for (length, speed, two_way) in roads {
            x += f32::from(length);
            let next = graph.add_node(x, 0.0);
            if two_way {
                let (there, back) = graph.add_road(end, next, f32::from(speed));
                outward.push(there);
                inward.push(back);
            } else {
                outward.push(graph.add_edge(end, next, f32::from(speed)));
            }
            end = next;
        }
        // A single one-way stretch rules out the whole return trip.
        inward.reverse();
        let return_trip = (inward.len() == outward.len()).then_some(inward);
        let bytes = save(&World::new(graph), &Town::new());
        let (world, town) = load(&bytes).unwrap();
        prop_assert_eq!(save(&world, &town), bytes);
        let graph = world.graph();
        let route = |a, b| shortest_route(graph, a, b, |edge| graph.free_flow_time(edge));
        prop_assert_eq!(route(start, end), Some(outward));
        prop_assert_eq!(route(end, start), return_trip);
    }
}
