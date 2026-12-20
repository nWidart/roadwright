use super::*;
use crate::catalogue::Area;
use crate::graph::EdgeId;
use crate::testing::{arm_ends, on_motorway};
use crate::world::World;
use crate::{elevation, route::shortest_route, terrain::Tiles};

#[test]
fn every_arm_can_reach_every_other_without_turning_round() {
    for shape in Shape::ALL {
        let mut graph = Graph::new();
        let p = plan(&graph, Vec2::ZERO, 10., shape, 0.);
        assert_eq!(p.problem, None);
        let edit = p.build(&mut graph);
        let (entering, leaving) = arm_ends(&graph);
        let arms = if shape == Shape::Trumpet { 3 } else { 4 };
        assert_eq!((entering.len(), leaving.len()), (arms, arms), "{shape:?}");
        for &start in &entering {
            let from = graph.node(start);
            assert_eq!(from.level, 0);
            for &end in &leaving {
                let to = graph.node(end);
                if from.pos.distance(to.pos) < 40. {
                    continue;
                }
                let route = shortest_route(&graph, start, end, |e| graph.free_flow_time(e))
                    .unwrap_or_else(|| panic!("{shape:?} {:?} to {:?}", from.pos, to.pos));
                let straight = from.pos.normalize().dot(to.pos.normalize()) < -0.9;
                // A turn leaves the motorway or the street for the other,
                // by a ramp. One-way roads are no sign of a ramp: a
                // diverging diamond splits its street in two.
                let on_motorway = on_motorway(&graph);
                let ramps = route.iter().any(on_motorway) && !route.iter().all(on_motorway);
                assert_eq!(ramps, !straight, "{shape:?} {:?} to {:?}", from.pos, to.pos);
                assert!(
                    route
                        .windows(2)
                        .all(|pair| graph.edge(pair[0]).segment != graph.edge(pair[1]).segment)
                );
                let mut world = World::new(graph.clone());
                world.sign_every_junction();
                world.spawn(route).unwrap();
                while world.vehicle_count() > 0 && world.time() < 120. {
                    world.step();
                }
                assert_eq!(
                    world.arrivals().len(),
                    1,
                    "{shape:?} {:?} to {:?}",
                    from.pos,
                    to.pos
                );
            }
        }
        graph.revert(&edit);
        assert_eq!(graph.live_nodes().count(), 0);
        assert_eq!(graph.live_segments().count(), 0);
    }
}

#[test]
fn only_bridges_cross_and_each_ramp_has_room_to_climb() {
    for shape in Shape::ALL {
        let mut graph = Graph::new();
        let p = plan(&graph, Vec2::new(210., 420.), 12., shape, 0.63);
        p.build(&mut graph);
        let mut crossings = 0;
        for node in graph.live_nodes() {
            assert_eq!(
                crate::editor::motorway::problem(&graph, node),
                None,
                "{shape:?}"
            );
        }
        for a in graph.live_segments() {
            let road = graph.segment(a);
            if graph.is_ramp(a) {
                assert!(road.centre.length() >= elevation::RAMP_LENGTH);
            }
            for b in graph.live_segments().filter(|b| b.0 < a.0) {
                let other = graph.segment(b);
                for (u, v) in road.centre.crossings(&other.centre) {
                    let at = road.centre.point_at(u);
                    if [road.from, road.to].iter().any(|&node| {
                        [other.from, other.to].contains(&node)
                            && graph.node(node).pos.distance(at) < 0.01
                    }) {
                        continue;
                    }
                    let height =
                        |id, dist| graph.height(id, graph.segment(id).centre.param_at(dist));
                    assert!(
                        (height(a, u) - height(b, v)).abs() >= elevation::CLEARANCE,
                        "{shape:?} at {:?}",
                        road.centre.point_at(u)
                    );
                    crossings += 1;
                }
            }
        }
        assert_eq!(
            crossings,
            // Each carriageway of a diverging diamond's street has a
            // bridge of its own.
            if matches!(
                shape,
                Shape::Cloverleaf | Shape::Trumpet | Shape::DivergingDiamond
            ) {
                4
            } else {
                2
            },
            "{shape:?}"
        );
    }
}

#[test]
fn snapping_to_a_motorway_keeps_both_carriageways_connected() {
    for shape in Shape::ALL {
        let mut graph = Graph::new();
        let ends = [1., -1.].map(|sign| {
            let [a, b] = [-390., 390.].map(|y| Vec2::new(-12.137, y) * sign);
            let start = graph.add_node(a.x, a.y);
            let end = graph.add_node(b.x, b.y);
            graph.add_segment_with(
                start,
                end,
                Bezier::straight(a, b),
                120. / 3.6,
                Lanes::one_way(2),
            );
            (start, end)
        });
        let p = plan(&graph, Vec2::new(-11., 0.), 10., shape, 0.);
        assert_eq!(p.problem, None);
        let edit = p.build(&mut graph);
        assert_eq!(edit.removed_segments.len(), 2);
        for n in graph.live_nodes() {
            if graph.node(n).pos.length() < 140. {
                assert!(
                    graph.segments_at(n).len() > 1,
                    "disconnected {shape:?} at {:?}",
                    graph.node(n)
                );
            }
        }
        for (start, end) in ends {
            let through = shortest_route(&graph, start, end, |e| graph.free_flow_time(e)).unwrap();
            assert!(through.len() >= 3);
            assert!(
                through
                    .iter()
                    .all(|&id| graph.area_of(id) == Area::Motorway)
            );
        }
        graph.revert(&edit);
        assert_eq!(graph.live_segments().count(), 2);
    }
}

#[test]
fn refuses_other_roads_and_locked_land_even_away_from_the_centre() {
    let mut graph = Graph::new();
    graph.terrain_mut().tiles = Tiles::around(Vec2::ZERO);
    let at = |g: &Graph, x| plan(g, Vec2::new(x, 0.), 10., Shape::Diamond, 0.);
    assert!(at(&graph, 420.).problem.is_some());
    let a = graph.add_node(105., -250.);
    let b = graph.add_node(105., 250.);
    graph.add_road(a, b, 10.);
    assert!(at(&graph, 0.).problem.is_some());
}

#[test]
fn a_short_road_crossing_the_middle_of_a_straight_is_in_the_way() {
    let mut graph = Graph::new();
    let a = graph.add_node(63., 0.);
    let b = graph.add_node(63., 20.);
    graph.add_road(a, b, 10.);
    let p = plan(&graph, Vec2::ZERO, 10., Shape::Diamond, 0.);
    assert!(p.problem.is_some());
    assert!(p.build(&mut graph).is_empty());
}

#[test]
fn loops_clear_the_other_ramps_on_narrow_and_wide_motorways() {
    for shape in Shape::ALL {
        for gap in [5., 9., 16.] {
            let plan = Plan {
                roads: shapes::roads(shape, gap),
                ..Plan::default()
            };
            let mut graph = Graph::new();
            plan.build(&mut graph);
            for a in graph.live_segments() {
                let road = graph.segment(a);
                if road.lanes() != Lanes::one_way(1) {
                    continue;
                }
                for b in graph.live_segments().filter(|b| b.0 < a.0) {
                    let other = graph.segment(b);
                    if other.lanes() != Lanes::one_way(1)
                        || [road.from, road.to]
                            .iter()
                            .any(|n| [other.from, other.to].contains(n))
                    {
                        continue;
                    }
                    for &p in road.centre.points() {
                        assert!(
                            other.centre.nearest_within(p, 7.99).is_none(),
                            "{shape:?} gap {gap}, at {p:?} near {:?}",
                            other.curve
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn inserting_a_layout_keeps_the_speed_and_lanes_of_the_highway() {
    for shape in Shape::ALL {
        for (limit, lanes) in [(90., 2), (90., 3), (120., 3)] {
            let mut graph = Graph::new();
            let ends = [1., -1.].map(|sign| {
                let [a, b] = [-400., 400.].map(|x| Vec2::new(x, 9.) * sign);
                let from = graph.add_node(a.x, a.y);
                let to = graph.add_node(b.x, b.y);
                graph.add_segment_with(
                    from,
                    to,
                    Bezier::straight(a, b),
                    limit / 3.6,
                    Lanes::one_way(lanes),
                );
                (from, to)
            });
            let p = plan(&graph, Vec2::ZERO, 4., shape, 0.);
            assert_eq!(p.problem, None, "{shape:?} {limit} {lanes}");
            assert_eq!(p.build(&mut graph).removed_segments.len(), 2);
            for (from, to) in ends {
                let route = shortest_route(&graph, from, to, |e| graph.free_flow_time(e)).unwrap();
                assert!(route.len() >= 3);
                for edge in route {
                    let road = graph.segment(graph.edge(edge).segment);
                    assert_eq!(road.lanes(), Lanes::one_way(lanes));
                    assert_eq!(road.speed_limit, limit / 3.6);
                }
            }
        }
    }
}

#[test]
fn motorway_merges_keep_yield_signs_and_leave_street_controls_editable() {
    use crate::controls::{Sign, can_have_lights};

    for shape in Shape::ALL {
        let mut graph = Graph::new();
        plan(&graph, Vec2::ZERO, 10., shape, 0.).build(&mut graph);
        let mut world = World::new(graph);
        world.sign_every_junction();
        let mut merges = 0;
        let mut town = 0;
        let graph = world.graph().clone();
        for node in graph.live_nodes().filter(|&n| graph.is_junction(n)) {
            let main = graph
                .in_edges(node)
                .iter()
                .copied()
                .find(|&e| graph.area_of(e) == Area::Motorway);
            let onto = graph
                .out_edges(node)
                .iter()
                .any(|&e| graph.area_of(e) == Area::Motorway);
            if main.is_none() && !onto {
                town += 1;
                assert!(can_have_lights(&graph, node));
                world.set_lights(node, true, 0.);
                assert!(world.controls().has_lights(&graph, node));
                continue;
            }
            assert!(!can_have_lights(&graph, node), "{shape:?} {node:?}");
            let Some(main) = main else { continue };
            let Some(ramp) = graph
                .in_edges(node)
                .iter()
                .copied()
                .find(|&e| graph.area_of(e) != Area::Motorway)
            else {
                continue;
            };
            merges += 1;
            let ramp = graph.edge(ramp).segment;
            let road = graph.edge(main).segment;
            let signed = |world: &World| {
                let controls = world.controls();
                assert!(!controls.has_lights(&graph, node));
                assert_eq!(controls.sign(&graph, node, road), None);
                assert_eq!(controls.sign(&graph, node, ramp), Some(Sign::Yield));
                assert_eq!(
                    controls
                        .signs(&graph)
                        .filter(|&(n, _, _)| n == node)
                        .collect::<Vec<_>>(),
                    vec![(node, ramp, Sign::Yield)]
                );
            };
            signed(&world);
            // Old controls survive for undo, but cannot reverse motorway priority.
            world.set_lights(node, true, 0.);
            world.controls_mut().set_sign(node, road, Some(Sign::Stop));
            world.controls_mut().set_sign(node, ramp, Some(Sign::Stop));
            world.controls_mut().set_priority(ramp, Some(true));
            signed(&world);
            world.reset_junction(node);
            signed(&world);
            assert!(world.junction_is_default(node));
        }
        assert!(merges >= 2, "{shape:?}");
        if shape == Shape::Diamond {
            assert_eq!(town, 2);
        }
    }
}

#[test]
fn short_highway_marks_only_the_missing_end() {
    let mut graph = Graph::new();
    let a = graph.add_node(-400., 0.);
    let b = graph.add_node(200., 0.);
    graph.add_segment_with(
        a,
        b,
        Bezier::straight(Vec2::new(-400., 0.), Vec2::new(200., 0.)),
        120. / 3.6,
        Lanes::one_way(2),
    );
    let p = plan(&graph, Vec2::ZERO, 10., Shape::Diamond, 0.);
    assert!(p.snapped() && p.problem.unwrap().contains("240 m"));
    assert_eq!(p.conflicts.len(), 1);
    let (index, point, _) = p.conflicts[0];
    assert!(p.roads[index].through);
    assert!(point.distance(Vec2::new(END, 0.)) < SAME_END);
}

/// Only a diverging diamond has crossovers.
#[test]
fn no_other_interchange_has_a_crossover() {
    for shape in Shape::ALL {
        if shape == Shape::DivergingDiamond {
            continue;
        }
        let mut graph = Graph::new();
        plan(&graph, Vec2::ZERO, 10., shape, 0.).build(&mut graph);
        let crossovers = graph
            .live_nodes()
            .filter(|&n| crate::junction::is_crossover(&graph, n));
        assert_eq!(crossovers.count(), 0, "{shape:?}");
    }
}

/// Between its two crossovers a diverging diamond keeps its traffic on the
/// left, so a left turn onto or off the motorway crosses no oncoming
/// traffic: it only merges and splits, and goes straight over one X.
/// Traffic through it is in `world::tests::benchmarks`.
#[test]
fn a_diverging_diamond_swaps_sides_at_two_crossovers() {
    let mut graph = Graph::new();
    plan(&graph, Vec2::ZERO, 10., Shape::DivergingDiamond, 0.).build(&mut graph);
    let crossovers: Vec<_> = graph
        .live_nodes()
        .filter(|&n| crate::junction::ways_cross(&graph, n))
        .collect();
    assert_eq!(crossovers.len(), 2);
    for &node in &crossovers {
        assert_eq!(graph.node(node).level, 0);
        // It is a crossover, and so takes only the room where its roads
        // lie across each other.
        assert!(crate::junction::is_crossover(&graph, node));
        let roads = graph.segments_at(node);
        assert_eq!(roads.len(), 4);
        for &id in &roads {
            let (start, end) = graph.setbacks(id);
            let setback = if graph.segment(id).to == node {
                end
            } else {
                start
            };
            assert!(setback < 12., "{setback} m of room at the X");
        }
        let entering: Vec<_> = (roads.iter())
            .filter(|&&id| graph.segment(id).to == node)
            .map(|&id| graph.segment(id).direction_from(node))
            .collect();
        assert_eq!(entering.len(), 2);
        let across = entering[0].dot(entering[1]).abs().acos().to_degrees();
        assert!((40. ..=50.).contains(&across), "crossing at {across}°");
        for &id in &roads {
            let kmh = graph.segment(id).speed_limit * 3.6;
            assert!((40. ..=55.).contains(&kmh), "{kmh} km/h through the X");
        }
    }
    let [a, b] = [0, 1].map(|i| graph.node(crossovers[i]).pos);
    assert!((180. ..=230.).contains(&a.distance(b)), "{a:?} to {b:?}");

    // Each way crosses the motorway on the left: northbound on the west.
    for road in graph.live_segments().map(|id| graph.segment(id)) {
        if graph.node(road.from).level == 1 && graph.node(road.to).level == 1 {
            let (from, to) = (graph.node(road.from).pos, graph.node(road.to).pos);
            assert_eq!(
                from.x < 0.,
                to.y < from.y,
                "{from:?} to {to:?} should keep left"
            );
        }
    }

    let (entering, leaving) = arm_ends(&graph);
    let mut turns = 0;
    for &start in &entering {
        for &end in &leaving {
            let (from, to) = (graph.node(start).pos, graph.node(end).pos);
            if from.distance(to) < 40. {
                continue;
            }
            let route = shortest_route(&graph, start, end, |e| graph.free_flow_time(e)).unwrap();
            let mut passed = 0;
            for pair in route.windows(2) {
                let (a, b) = (graph.edge(pair[0]), graph.edge(pair[1]));
                if crossovers.contains(&a.to) {
                    passed += 1;
                    let ahead = a.path.end_direction().dot(b.path.start_direction());
                    assert!(ahead > 0.99, "{from:?} to {to:?} turns at a crossover");
                } else if graph.is_junction(a.to) {
                    assert!(
                        crate::junction::is_fork(&graph, a.to),
                        "{from:?} to {to:?} turns at {:?}",
                        graph.node(a.to).pos
                    );
                }
            }
            let motorway = route
                .iter()
                .filter(|&&id| graph.area_of(id) == Area::Motorway);
            match motorway.count() {
                0 => assert_eq!(passed, 2),
                n if n < route.len() => {
                    turns += 1;
                    assert!(passed <= 1, "{from:?} to {to:?} crosses {passed} times");
                }
                _ => assert_eq!(passed, 0),
            }
        }
    }
    assert_eq!(turns, 8);
}

/// The lights at the two crossovers of a diverging diamond are timed as a
/// pair. Traffic along the street gets green at the second crossover half
/// a cycle after it gets green at the first, about when it gets there, so
/// that it need not stop again, both ways.
#[test]
fn a_diverging_diamond_gives_its_street_a_green_wave_both_ways() {
    let mut graph = Graph::new();
    plan(&graph, Vec2::ZERO, 10., Shape::DivergingDiamond, 0.).build(&mut graph);
    let mut world = World::new(graph);
    world.sign_every_junction();
    let (graph, controls) = (world.graph(), world.controls());
    let (entering, leaving) = arm_ends(graph);
    let mut ways = 0;
    for &start in &entering {
        for &end in &leaving {
            let Some(route) = shortest_route(graph, start, end, |e| graph.free_flow_time(e)) else {
                continue;
            };
            let crossing: Vec<_> = (route.windows(2))
                .enumerate()
                .filter(|(_, pair)| crate::junction::is_crossover(graph, graph.edge(pair[0]).to))
                .collect();
            let [(first, a), (second, b)] = crossing[..] else {
                continue;
            };
            // When the way over each crossover turns green, s into the
            // cycle, which is as long at both.
            let green_at = |pair: &[EdgeId]| {
                let movement = crate::junction::Movement {
                    entry: pair[0],
                    exit: pair[1],
                };
                let phases = controls.phases(graph, graph.edge(pair[0]).to);
                let lengths: Vec<f32> = phases.iter().map(|phase| phase.length()).collect();
                let at = (phases.iter())
                    .position(|phase| phase.movements.iter().any(|&(m, _)| m == movement))
                    .unwrap();
                (
                    lengths[..at].iter().sum::<f32>(),
                    lengths.iter().sum::<f32>(),
                )
            };
            let ((green_a, cycle), (green_b, other_cycle)) = (green_at(a), green_at(b));
            assert_eq!(cycle, other_cycle);
            let later = (green_b - green_a).rem_euclid(cycle);
            assert_eq!(later, cycle / 2.);
            let drive: f32 = (route[first + 1..=second].iter())
                .map(|&e| graph.free_flow_time(e))
                .sum();
            assert!(
                (drive..drive + 8.).contains(&later),
                "green {later} s later for a drive of {drive} s"
            );
            ways += 1;
        }
    }
    assert_eq!(ways, 2);
}

/// A diverging diamond with its junctions signed, and its two crossovers.
fn diamond_with_lights() -> (World, NodeId, NodeId) {
    let mut graph = Graph::new();
    plan(&graph, Vec2::ZERO, 10., Shape::DivergingDiamond, 0.).build(&mut graph);
    let mut world = World::new(graph);
    world.sign_every_junction();
    let crossovers: Vec<NodeId> = (world.graph().live_nodes())
        .filter(|&node| crate::junction::is_crossover(world.graph(), node))
        .collect();
    let [first, second] = crossovers[..] else {
        panic!("{crossovers:?}");
    };
    (world, first, second)
}

/// Whether the lights at `a` and `b` are at the same point of their cycles.
fn in_step(world: &World, a: NodeId, b: NodeId) -> bool {
    let now = |node| {
        let lights = (world.controls())
            .lights_now(world.graph(), node, world.time())
            .expect("lights");
        (lights.phase, lights.stage, lights.left)
    };
    now(a) == now(b)
}

/// The wave needs both crossovers to start their cycles together. Lights
/// put up again at one of them later, as by a reset, keep in step with the
/// other's.
#[test]
fn lights_put_up_again_at_one_crossover_keep_in_step_with_the_other() {
    let (mut world, first, second) = diamond_with_lights();
    world.set_lights(second, false, 0.0);
    while world.time() < 37.0 {
        world.step();
    }
    world.reset_junction(second);
    assert!(in_step(&world, first, second));
}

/// So do lights the player puts back up by hand, which leaves the
/// junction as the game makes it.
#[test]
fn lights_put_back_by_hand_at_one_crossover_keep_in_step_with_the_other() {
    let (mut world, first, second) = diamond_with_lights();
    world.set_lights(second, false, 0.0);
    while world.time() < 37.0 {
        world.step();
    }
    world.set_lights(second, true, world.time());
    assert!(in_step(&world, first, second));
    assert!(world.junction_is_default(second));
}

/// A crossover whose lights are out of step with its pair's is not as the
/// game makes it, so that a reset can put the wave back.
#[test]
fn a_crossover_out_of_step_with_its_pair_is_not_as_the_game_makes_it() {
    let (mut world, first, second) = diamond_with_lights();
    world.controls_mut().post_lights(second, false, 0.0);
    world.controls_mut().post_lights(second, true, 37.0);
    assert!(!world.junction_is_default(second));
    world.reset_junction(second);
    assert!(in_step(&world, first, second));
    assert!(world.junction_is_default(second));
}
