use super::*;

#[test]
fn a_solid_line_parts_lanes_with_different_arrows_before_a_junction() {
    // Art. 72.2 and 77.1: by the rule, the kerb lane into a crossroads
    // goes on or turns right and the other goes on or turns left. The
    // line between them is dashed, then solid over the last stretch.
    // Between the lanes out, to a dead end, it is dashed to the end.
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let arms = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)].map(|(x, y)| {
        let end = graph.add_node(x, y);
        let curve = Bezier::straight(graph.node(end).pos, Vec2::ZERO);
        graph.add_segment_with(end, middle, curve, 14.0, Lanes::two_way(2))
    });
    let world = World::new(graph);
    let mut lines: Vec<(f32, f32)> = Vec::new();
    road_markings(&world, arms[2], &mut |kind, points: &[Vec2]| {
        if kind == MARKING_LANE || kind == MARKING_SOLID {
            lines.push((kind, points[0].distance(points[points.len() - 1])));
        }
    });
    let painted: Vec<f32> = lines.iter().map(|&(kind, _)| kind).collect();
    assert_eq!(painted, [MARKING_LANE, MARKING_SOLID, MARKING_LANE]);
    assert!((lines[1].1 - lanes::SOLID_LINE).abs() < 0.1, "{lines:?}");
}

#[test]
fn no_stop_line_is_painted_where_a_road_only_gains_or_loses_a_lane() {
    // Two lanes each way, a third east for 60 m, then two again, and a
    // street off to the south at the end of the third lane.
    let mut graph = Graph::new();
    let [west, widen, narrow, east, south] = [
        (-200.0, 0.0),
        (0.0, 0.0),
        (60.0, 0.0),
        (260.0, 0.0),
        (60.0, 200.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
        let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, curve, 14.0, lanes)
    };
    let lopsided = Lanes::two_way(2).with_lane_by_kerb(true);
    let [before, wide, _, _] = [
        road(west, widen, Lanes::two_way(2)),
        road(widen, narrow, lopsided),
        road(narrow, east, Lanes::two_way(2)),
        road(south, narrow, Lanes::two_way(1)),
    ];
    let world = World::new(graph);
    let stop_lines = |segment: SegmentId| {
        let mut count = 0;
        road_markings(&world, segment, &mut |kind, _| {
            count += usize::from(kind == MARKING_STOP);
        });
        count
    };
    // Where the road only widens, nobody stops: there is no line on the
    // way in, nor on the way back out of the wide stretch.
    assert_eq!(stop_lines(before), 0);
    // At the junction with the street, the traffic on the wide stretch
    // waits.
    assert_eq!(stop_lines(wide), 1);
}

#[test]
fn the_shoulder_fills_only_the_unused_side_even_with_a_lane_added() {
    for lanes in [
        Lanes::one_way(1),
        Lanes::one_way(1).with_lane_by_kerb(true),
        Lanes::one_way(2),
        Lanes::two_way(1),
    ] {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(100., 0.);
        let curve = Bezier::straight(Vec2::ZERO, Vec2::X * 100.);
        let road = graph.add_segment_with(a, b, curve, 50. / 3.6, lanes);
        let world = World::new(graph);
        let mut count = 0;
        road_markings(&world, road, &mut |kind, points| {
            if kind == MARKING_SHOULDER {
                count += 1;
                assert!(points.iter().all(|p| (p.y + LANE_WIDTH / 2.).abs() < 0.001));
            }
        });
        assert_eq!(count, usize::from(lanes.kind() == Lanes::one_way(1)));
    }
}

#[test]
fn highway_edges_follow_the_kerbs_and_arrows_keep_the_speed_on_both_levels() {
    use crate::forks::tests::lines;

    for limit in [70., 90., 120.] {
        let mut graph = Graph::new();
        let speed = limit / 3.6;
        let a = graph.add_node_at_level(0., 0., 1);
        let b = graph.add_node_at_level(100., 0., 1);
        let curve = Bezier::straight(Vec2::ZERO, Vec2::X * 100.);
        graph.add_segment_with(a, b, curve, speed, Lanes::one_way(3));
        let sim = Sim::with(World::new(graph), Town::new());
        let signs = sim.turn_arrows();
        assert_eq!(signs.len(), 3 * sim.floats_per_lane());
        for sign in signs.chunks_exact(sim.floats_per_lane()) {
            assert_eq!(sign[6], speed);
            assert_eq!(sign[7], 1.);
        }
        for (paint, head, step, offset) in
            [(sim.markings(), 3, 2, 0.), (sim.raised_roads(), 4, 3, 1.)]
        {
            let mut sides = Vec::new();
            for (info, points) in lines(&paint, head, step) {
                let kind = info[1] - offset;
                assert_eq!(info[head - 1], speed);
                if kind == MARKING_EDGE {
                    assert!(points.iter().all(|p| (p.y.abs() - 4.75).abs() < 0.01));
                    sides.push(points[0].y.signum() as i32);
                }
            }
            sides.sort();
            assert_eq!(sides, if limit >= 90. { vec![-1, 1] } else { vec![] });
        }
    }
}

#[test]
fn the_motorway_edge_breaks_for_a_slip_road() {
    let mut graph = Graph::new();
    let west = graph.add_node(-200., 0.);
    let fork = graph.add_node(0., 0.);
    let east = graph.add_node(200., 0.);
    for (a, b) in [(west, fork), (fork, east)] {
        let path = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, path, 120. / 3.6, Lanes::one_way(2));
    }
    let off = graph.add_node(120., 50.);
    let bend = Bezier::arc_to(Vec2::ZERO, Vec2::X, graph.node(off).pos);
    let slip = graph.add_segment_with(fork, off, bend, 50. / 3.6, Lanes::one_way(1));
    let gap = graph.setbacks(slip).0;
    assert!(gap > 10.);
    let sim = Sim::with(World::new(graph), Town::new());
    let edges = forks::tests::lines(&sim.markings(), 3, 2)
        .into_iter()
        .filter(|(head, _)| head[1] == MARKING_EDGE)
        .map(|(_, points)| points[0])
        .collect::<Vec<_>>();
    assert!(edges.iter().any(|p| p.y > 0. && p.x >= gap - 0.1));
    assert!(edges.iter().any(|p| p.y < 0. && p.x.abs() < 0.1));
}

#[test]
fn the_highway_edge_stops_before_a_new_lane_eases_across_it() {
    let mut graph = Graph::new();
    let [a, b, c] = [-150., 0., 150.].map(|x| graph.add_node(x, 0.));
    let lanes = Lanes::one_way(2);
    let mut build = |from: NodeId, to: NodeId, layout: Lanes| {
        let path = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
        graph.add_segment_with(from, to, path, 90. / 3.6, layout)
    };
    let before = build(a, b, lanes);
    let wide = build(b, c, lanes.with_lane_by_kerb(true));
    let stop = -graph.setbacks(before).1;
    let start = tapers::road_strips(&graph, wide)[1].points[0].x;
    assert!(start < stop - 1.);
    let world = World::new(graph);
    let mut ends = Vec::new();
    road_markings(&world, before, &mut |kind, points| {
        if kind == MARKING_EDGE {
            ends.push(*points.last().unwrap());
        }
    });
    assert!(ends.iter().any(|p| p.y > 0. && (p.x - start).abs() < 0.01));
    assert!(ends.iter().any(|p| p.y < 0. && (p.x - stop).abs() < 0.01));
    let mut bridged = false;
    road_markings(&world, wide, &mut |kind, points| {
        if kind == MARKING_EDGE && points[0].y < 0. && (points[0].x - stop).abs() < 0.01 {
            bridged = points.last().unwrap().x >= -stop - 0.01;
        }
    });
    assert!(
        bridged,
        "the opposite edge stays continuous across the setback"
    );
}

#[test]
fn sidewalk_follows_the_road_kind_even_with_extra_lanes() {
    for road in sim::catalogue::ROADS {
        let expected = matches!(
            road.name,
            "Street" | "Avenue" | "One-way street" | "Two-lane one-way"
        );
        let speed = road.speed as f32 / 3.6;
        for lanes in [road.lanes, road.lanes.with_lane_by_kerb(true)] {
            assert_eq!(
                crate::sidewalks::town_street(lanes, speed),
                expected,
                "{}",
                road.name
            );
        }
    }
}

#[test]
fn sidewalks_join_across_the_back_of_a_tee_but_leave_the_side_road_open() {
    let mut graph = Graph::new();
    let node = graph.add_node(0., 0.);
    for (x, y) in [(0., 100.), (100., 0.), (-100., 0.)] {
        let end = graph.add_node(x, y);
        graph.add_segment_with(
            node,
            end,
            Bezier::straight(Vec2::ZERO, Vec2::new(x, y)),
            30. / 3.6,
            Lanes::two_way(1),
        );
    }
    let sim = Sim::with(World::new(graph), Town::new());
    let lines = sim.sidewalks();
    let mut rest = &lines[..];
    let mut joins = vec![];
    while let [n, data @ ..] = rest {
        let (points, tail) = data.split_at(*n as usize * 2);
        for pair in points.windows(4).step_by(2) {
            if pair[0] * pair[2] < 0. {
                joins.push(pair[1]);
            }
        }
        rest = tail;
    }
    assert_eq!(joins.len(), 1);
    assert!((joins[0] + LANE_WIDTH).abs() < 0.001);
}

#[test]
fn the_sidewalk_follows_a_lane_that_eases_out() {
    let mut graph = Graph::new();
    let [a, b, c] = [-100., 0., 100.].map(|x| graph.add_node(x, 0.));
    for (from, to, lanes) in [(a, b, Lanes::two_way(1)), (b, c, Lanes::two_way(2))] {
        let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
        graph.add_segment_with(from, to, line, 30. / 3.6, lanes);
    }
    let sim = Sim::with(World::new(graph), Town::new());
    let lines = sim.sidewalks();
    let mut rest = &lines[..];
    let mut bends = 0;
    while let [n, data @ ..] = rest {
        let (points, tail) = data.split_at(*n as usize * 2);
        bends += points
            .as_chunks::<2>()
            .0
            .iter()
            .filter(|p| p[1].abs() > 3.6 && p[1].abs() < 6.9)
            .count();
        rest = tail;
    }
    assert!(bends > 5);
}

#[test]
fn bus_lane_marks_the_divider_and_faces_drivers_on_each_side() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(80., 0.);
    let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
    let mut lanes = Lanes::two_way(2);
    lanes.bus = [true, true];
    let id = graph.add_segment_with(a, b, curve, 14., lanes);
    let world = World::new(graph);
    let mut signs = Vec::new();
    let mut dividers = Vec::new();
    road_markings(&world, id, &mut |kind, points| {
        if kind == MARKING_BUS {
            dividers.push(points[0].y);
        }
        if kind == MARKING_BUS_INK {
            signs.push(points.to_vec());
        }
    });
    assert_eq!(dividers, [LANE_WIDTH, -LANE_WIDTH]);
    assert_eq!(signs.len(), 6);
    for letters in signs.chunks(3) {
        let b = letters[0][0];
        let s = letters[2][0];
        let dir = b.y.signum();
        assert!((b.x - s.x) * dir > 3.);
        assert!((letters[0][1].x - b.x) * dir > 2.);
        // Leave the middle free for the merge arrow in either direction.
        assert!(letters.iter().flatten().all(|p| (40. - p.x) * dir > 5.));
    }
}

#[test]
fn the_shortest_bus_bay_still_has_room_for_bus() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(300., 0.);
    graph.add_road(a, b, 10.);
    let mut sim = Sim::game(World::new(graph), Town::new());
    assert!(sim.add_lane_build(140., 4., 160., 4., 6., true).is_some());
    let bay = sim
        .world
        .graph()
        .nearest_segment(Vec2::new(150., 0.), 2.)
        .unwrap()
        .0;
    let mut letters = 0;
    road_markings(&sim.world, bay, &mut |kind, _| {
        if kind == MARKING_BUS_INK {
            letters += 1;
        }
    });
    assert_eq!(letters, 3);
}

#[test]
fn native_decks_keep_the_same_tapers_sweeps_and_patches_as_the_map() {
    use crate::forks::tests::{lines, sim_of, slip_road};
    for leaving in [true, false] {
        let (graph, _) = slip_road(Lanes::one_way(2), leaving, 1);
        let sim = sim_of(graph);
        let mut levels = Vec::new();
        let strips = sim.layered_pavement(false, |ends| levels.push(ends));
        assert_eq!(strips, sim.pavement(false));
        let paths = lines(&strips, 4, 2);
        let original = sim.road_surfaces();
        let legacy = lines(&original, 3, 2);
        assert_eq!(paths.len(), legacy.len());
        for ((head, points), (old, line)) in paths.iter().zip(legacy) {
            assert_eq!(head[2], old[2]);
            assert_eq!(head[1].min(head[3]), old[1]);
            assert_eq!(*points, line);
        }
        assert_eq!(levels.len(), paths.len());
        assert!(
            paths
                .iter()
                .zip(&levels)
                .any(|((head, _), ends)| { head[2] < 2. * LANE_WIDTH && *ends == [1, 1] })
        );
        let slope = if leaving { [1, 0] } else { [0, 1] };
        assert!(levels.contains(&slope));
        let mut decks = Vec::new();
        let patches = sim.layered_junctions(false, |level| decks.push(level));
        assert_eq!(patches, sim.junctions());
        assert_eq!(decks.len(), lines(&patches, 5, 2).len());
        assert!(decks.contains(&0) && decks.contains(&1));
    }
}

#[test]
fn shallow_highway_ramps_paint_the_wedge_beyond_the_turn() {
    for guided in [false, true] {
        for entering in [false, true] {
            let mut sim = Sim::game(World::new(Graph::new()), Town::new());
            sim.unlock_everything();
            sim.set_free_build(true);
            sim.set_road_lanes(2, 0);
            sim.road_click(-350., 0., 4., false, true, 120. / 3.6);
            assert!(sim.road_click(350., 0., 4., false, true, 120. / 3.6));
            sim.road_stop();
            let (id, _, edge) = sim.ramp_kerbs().next().unwrap();
            let y = edge[1];
            let x = if entering { -120. } else { 120. };
            if guided {
                assert!(sim.guided_ramp(id, &[0., y, x, y + 15.], 5., entering, true));
            } else {
                sim.set_road_lanes(1, 0);
                sim.set_slip_lane(true);
                sim.set_road_flipped(entering);
                sim.road_click(0., y, 5., true, false, 14.);
                assert!(sim.road_click(x, y + 15., 5., true, false, 14.));
            }
            let markings = sim.markings();
            let paths = forks::tests::lines(&markings, 3, 2);
            assert!(
                paths.iter().any(|(head, points)| {
                    let (edge, far) = if entering {
                        (*points.last().unwrap(), points[0])
                    } else {
                        (points[0], *points.last().unwrap())
                    };
                    head[1] == MARKING_EDGE
                        && edge.x.abs() < 0.1
                        && (edge.y - (y + LANE_WIDTH - 0.5)).abs() < 0.1
                        && far.x * x > 0.
                }),
                "the outer stripe follows the ramp"
            );
            let (_, shoulder) = paths
                .iter()
                .find(|(head, _)| head[1] == MARKING_SHOULDER)
                .unwrap();
            assert!(shoulder.iter().all(|p| p.y >= y + LANE_WIDTH / 2. - 0.1));
            let stripes: Vec<_> = paths
                .into_iter()
                .filter(|(head, points)| head[1] == MARKING_EDGE && points.len() == 3)
                .collect();
            assert!(!stripes.is_empty(), "guided={guided}, entering={entering}");
            for (_, points) in stripes {
                assert!(
                    points
                        .iter()
                        .all(|p| p.x * x > 0. && p.y >= y && p.y <= y + LANE_WIDTH)
                );
            }
        }
    }
}

#[test]
fn fast_roads_have_a_long_painted_taper_with_room_for_the_opposite_end() {
    for length in [40., 240.] {
        let mut graph = Graph::new();
        let [a, b, c] = [-length, 0., 150.].map(|x| graph.add_node(x, 0.));
        let lanes = Lanes::one_way(2);
        let mut add = |from, to, layout| {
            let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, curve, 120. / 3.6, layout)
        };
        let narrow = add(a, b, lanes);
        let wide = add(b, c, lanes.with_lane_by_kerb(true));
        let tip = tapers::road_strips(&graph, wide)[1].points[0].x;
        let end = graph.setbacks(wide).0;
        assert!(tip >= -(length + graph.setbacks(narrow).1) / 2. - 0.01);
        if length > 100. {
            assert!(end - tip >= 14. * LANE_WIDTH);
        }
        let sim = forks::tests::sim_of(graph);
        assert!(
            forks::tests::lines(&sim.markings(), 3, 2)
                .iter()
                .any(|(head, p)| {
                    head[1] == MARKING_EDGE
                        && (p[0].x - tip).abs() < 0.01
                        && (p.last().unwrap().x - end).abs() < 0.01
                        && (p[0].y - 3.).abs() < 0.01
                        && (p.last().unwrap().y - 6.5).abs() < 0.01
                })
        );
    }
}

#[test]
fn ramp_colour_follows_traffic_between_the_two_surfaces() {
    for leaving in [true, false] {
        let (graph, _) = forks::tests::slip_road(Lanes::one_way(2), leaving, 0);
        let sim = forks::tests::sim_of(graph);
        let pavement = sim.pavement(false);
        let transitions: Vec<_> = forks::tests::lines(&pavement, 4, 2)
            .into_iter()
            .filter(|(head, _)| head[1] != head[3])
            .map(|(head, _)| [head[1], head[3]])
            .collect();
        assert_eq!(transitions, [if leaving { [14., 8.] } else { [8., 14.] }]);
    }
}
