use super::*;

#[test]
fn a_one_way_road_drawn_off_the_side_of_a_road_leaves_it_by_a_new_lane() {
    let mut world = long_road(Lanes::two_way(2));
    let mut tool = RoadTool::default();
    // From the middle of the road, out to the right of the traffic east.
    tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(120.0, 50.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    // It leaves along the road, and the preview shows the lanes into it.
    assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
    assert_eq!(plan.slips.len(), 1);
    assert!(plan.links.iter().any(|(_, new)| *new));
    // The chips say its length, how it bends and that it is a slip
    // road, and no more.
    assert_eq!(
        plan.summary(),
        "133 m · Radius 169 m, 45° · Slip road off, adds a lane"
    );
    assert!(tool.click(&mut world, point(120.0, 50.0), one_way(1), SPEED));

    // The road gains a lane on the right before it, long enough to slow
    // down in from its speed.
    let graph = world.graph();
    let start = plan.slips[0].lane_end(world.graph()).unwrap().x;
    let lane_from = point(start, 0.0);
    let wide = graph.segment(road_between(graph, lane_from, point(0.0, 0.0)));
    assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
    assert!((30.0..=60.0).contains(&-start), "{start}");
    let on = graph.segment(road_between(graph, point(0.0, 0.0), point(300.0, 0.0)));
    assert_eq!(on.lanes(), Lanes::two_way(2));
    let slip = lanes_between(graph, point(0.0, 0.0), point(120.0, 50.0));
    assert_eq!(exits(graph, wide.forward[0]), slip);
    assert_eq!(exits(graph, wide.forward[1]), [on.forward[0]]);
    // The traffic the other way cannot turn back into it.
    for &lane in &on.backward {
        assert!(!exits(graph, lane).contains(&slip[0]));
    }
    // Nobody turns round where it meets the road, nor where the lane
    // beside it starts.
    for node in [node_at(graph, point(0.0, 0.0)), node_at(graph, lane_from)] {
        for &entry in graph.in_edges(node) {
            for exit in exits(graph, entry) {
                let back = crate::lanes::turning(graph, entry, exit) == crate::lanes::Turning::Back;
                assert!(!back, "{node:?}");
            }
        }
    }
    assert!(can_drive(
        graph,
        node_at(graph, point(-300.0, 0.0)),
        node_at(graph, point(120.0, 50.0))
    ));

    // One step of undo takes it all away.
    world.undo();
    assert_eq!(world.graph().live_segments().count(), 1);
}

#[test]
fn a_one_way_road_drawn_onto_the_side_of_a_road_joins_it_by_a_lane_that_ends() {
    let mut world = long_road(Lanes::two_way(2));
    let mut tool = RoadTool::default();
    // From the south-west onto the road, joining the traffic east.
    tool.click(&mut world, point(-120.0, 50.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(0.0, 1.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert_eq!(plan.slips.len(), 1);
    assert_eq!(
        plan.summary(),
        "133 m · Radius 169 m, 45° · Slip road on, adds a lane"
    );
    assert!(tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED));

    // The road gains a lane on the right after it, to speed up in, and the
    // lane ends: drivers in it move over before then.
    let graph = world.graph();
    let end = plan.slips[0].lane_end(world.graph()).unwrap().x;
    let wide = graph.segment(road_between(graph, point(0.0, 0.0), point(end, 0.0)));
    assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
    let on = graph.segment(road_between(graph, point(end, 0.0), point(300.0, 0.0)));
    let slip = lanes_between(graph, point(-120.0, 50.0), point(0.0, 0.0));
    assert_eq!(exits(graph, slip[0]), [wide.forward[0]]);
    assert!(exits(graph, wide.forward[0]).is_empty());
    assert_eq!(exits(graph, wide.forward[1]), [on.forward[0]]);
}

#[test]
fn a_slip_road_drawn_to_the_kerb_of_the_widest_road_joins_it_by_a_fourth_lane() {
    let mut world = long_road(Lanes::two_way(3));
    let mut tool = RoadTool::default();
    // From the south-west to the south kerb of the road, which is 10.5 m
    // from its middle.
    let kerb = point(0.0, 3.0 * LANE_WIDTH - 0.5);
    tool.click(&mut world, point(-120.0, 50.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), kerb, one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.slips.len(), 1);
    // The preview shows the way onto the road it joins, and not the
    // lanes beside it going straight on.
    assert!(!plan.links.is_empty());
    assert!(plan.links.iter().all(|&(_, new)| new));
    assert!(tool.click(&mut world, kerb, one_way(1), SPEED));
    let graph = world.graph();
    let end = plan.slips[0].lane_end(world.graph()).unwrap().x;
    let wide = graph.segment(road_between(graph, point(0.0, 0.0), point(end, 0.0)));
    assert_eq!(wide.lanes(), Lanes::two_way(3).with_lane_by_kerb(true));
}

#[test]
fn slip_roads_on_both_sides_of_a_road_at_one_place_both_get_their_lane() {
    // As at a diamond interchange: an on-ramp joins the south side, and
    // an off-ramp leaves the north side where the on-ramp joined.
    let mut world = long_road(Lanes::two_way(2));
    let mut tool = RoadTool::default();
    let kerb = 2.0 * LANE_WIDTH + 1.0;
    tool.click(&mut world, point(-100.0, 40.0), one_way(1), SPEED);
    assert!(tool.click(&mut world, point(0.0, kerb), one_way(1), SPEED));
    tool.stop();

    tool.click(&mut world, point(0.0, -kerb), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(-100.0, -40.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.slips.len(), 1, "{}", plan.summary());
    assert!(tool.click(&mut world, point(-100.0, -40.0), one_way(1), SPEED));
    // The second ramp shares the first one's join and the far end of its lane.
    assert_eq!(plan.start, Anchor::Node(node_at(world.graph(), Vec2::ZERO)));
    assert_eq!(world.graph().live_nodes().count(), 6);
    // Where the two lanes overlap, the road has an extra lane each way.
    let graph = world.graph();
    let both = Lanes::two_way(3);
    assert!(
        graph
            .live_segments()
            .any(|segment| graph.segment(segment).lanes() == both)
    );
}

#[test]
fn a_cloverleaf_is_built_click_by_click_with_a_slip_road_at_each_end_of_each_loop() {
    // A highway of two one-way roads east and west on the ground, under
    // two one-way roads north and south on bridges.
    let mut world = World::new(Graph::new());
    let mut tool = RoadTool::default();
    let mut draw = |world: &mut World, lanes: u8, points: &[(f32, f32, i8)]| {
        let mut slips = Vec::new();
        for &(x, y, level) in points {
            let options = Options {
                level,
                ..one_way(lanes)
            };
            if let Preview::Road(plan) = tool.preview(world.graph(), point(x, y), options) {
                assert_eq!(plan.problem, None, "at {x}, {y}: {}", plan.summary());
                slips.extend(plan.slips.iter().map(|slip| slip.leaving));
            }
            tool.click(world, point(x, y), options, 70.0 / 3.6);
        }
        tool.stop();
        slips
    };
    draw(&mut world, 2, &[(-400.0, 12.0, 0), (400.0, 12.0, 0)]);
    draw(&mut world, 2, &[(400.0, -12.0, 0), (-400.0, -12.0, 0)]);
    let south = [
        (-12.0, -400.0, 0),
        (-12.0, -170.0, 1),
        (-12.0, 170.0, 1),
        (-12.0, 400.0, 0),
    ];
    draw(&mut world, 2, &south);
    let north = south.map(|(x, y, level)| (-x, -y, level));
    draw(&mut world, 2, &north);
    // Each loop turns right three times, from one road to the one it
    // crosses, climbing or dropping a level on the way.
    let kerb = 12.0 + LANE_WIDTH + 1.0;
    let loops = [
        [
            (60.0, kerb, 0),
            (105.0, 60.0, 0),
            (60.0, 105.0, 1),
            (kerb, 60.0, 1),
        ],
        [
            (-60.0, -kerb, 0),
            (-105.0, -60.0, 0),
            (-60.0, -105.0, 1),
            (-kerb, -60.0, 1),
        ],
        [
            (-kerb, 60.0, 1),
            (-60.0, 105.0, 1),
            (-105.0, 60.0, 0),
            (-60.0, kerb, 0),
        ],
        [
            (kerb, -60.0, 1),
            (60.0, -105.0, 1),
            (105.0, -60.0, 0),
            (60.0, -kerb, 0),
        ],
    ];
    for points in loops {
        assert_eq!(draw(&mut world, 1, &points), [true, false], "{points:?}");
    }
}

#[test]
fn a_one_way_road_brought_round_to_the_side_of_another_road_joins_it_as_a_round_loop() {
    // Two roads that cross at the origin. The loop leaves the south
    // side of the one that runs east, 100 m past the crossing, turns
    // right three times, and joins the east side of the one that runs
    // north, 100 m before the crossing.
    let (graph, _) = wide_crossroads(300.0);
    let world = World::new(graph);
    let kerb = 2.0 * LANE_WIDTH + 1.0;
    let (off, on) = (point(100.0, kerb), point(kerb, 103.0));
    let is_loop = |plan: &Plan, graph: &Graph| {
        assert_eq!(plan.problem, None, "{}", plan.summary());
        let slips = slips_of(plan);
        assert_eq!(slips, [true, false]);
        assert_eq!(pieces(graph, plan), 3);
        // The end slid along the road to where the arc runs into it.
        assert!((plan.radius - 100.0).abs() < 0.1, "radius {}", plan.radius);
        assert!(plan.curve.start().distance(point(100.0, 0.0)) < 0.1);
        assert!(plan.curve.end().distance(point(0.0, 100.0)) < 0.1);
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        let arrives = plan.curve.direction(1.0).angle_to(Vec2::NEG_Y);
        assert!(arrives.to_degrees().abs() < 1.0, "{}", arrives.to_degrees());
    };
    let (plan, built) = drawn(&world, off, on, one_way(1));
    is_loop(&plan, world.graph());
    let graph = built.graph();
    let arc: Vec<SegmentId> = graph
        .live_segments()
        .filter(|&road| graph.segment(road).lanes() == Lanes::one_way(1))
        .collect();
    assert_eq!(arc.len(), 3);
    assert_round(graph, &arc, point(100.0, 100.0), 100.0);
    assert_smooth(graph, &arc);
    // Traffic drives onto it from the one road, and off it onto the other.
    let [west, north] = [point(-300.0, 0.0), point(0.0, -300.0)].map(|at| node_at(graph, at));
    let half_way = node_at(graph, point(200.0, 100.0));
    assert!(can_drive(graph, west, half_way));
    assert!(can_drive(graph, half_way, north));

    // Drawn from its end, from the road it joins round to the road it
    // leaves, it is the same loop.
    let (off, on) = (point(97.0, kerb), point(kerb, 100.0));
    let (plan, _) = drawn(&world, on, off, flipped(1));
    is_loop(&plan, world.graph());

    // With no help, or too far along the road for an arc to run into
    // it there, the road is as it was: straight, and no slip road.
    let mut tool = RoadTool::default();
    let mut world = World::new(world.graph().clone());
    tool.click(&mut world, point(100.0, kerb), one_way(1), SPEED);
    let far = planned(&tool, world.graph(), point(kerb, 140.0), one_way(1));
    assert!(far.radius.is_infinite());
    assert!(far.slips.is_empty());
    let no_help = Options {
        assist: false,
        ..one_way(1)
    };
    let plain = planned(&tool, world.graph(), point(kerb, 103.0), no_help);
    assert!(plain.radius.is_infinite());
    assert!(plain.slips.is_empty());
}

#[test]
fn a_one_way_road_straight_across_between_two_roads_side_by_side_stays_straight() {
    // Two roads 60 m apart with their traffic the other way round. A
    // half circle would leave the one along its traffic and run into
    // the other along its traffic, but straight across is the road
    // that a player who points straight across wants.
    for lanes in [Lanes::two_way(1), Lanes::one_way(2)] {
        let mut graph = Graph::new();
        for (from, to, y) in [(-300.0, 300.0, 0.0), (300.0, -300.0, 60.0)] {
            let (from, to) = (graph.add_node(from, y), graph.add_node(to, y));
            straight(&mut graph, from, to, lanes);
        }
        let world = World::new(graph);
        let kerb = LANE_WIDTH + 1.0;
        for across in [-3.0, 0.0, 3.0] {
            let (from, to) = (point(0.0, kerb), point(across, 60.0 - kerb));
            let (plan, _) = drawn(&world, from, to, one_way(1));
            let case = format!("{lanes:?}, {across} m off square: {}", plan.summary());
            assert!(plan.radius.is_infinite(), "{case}");
            assert!(plan.slips.is_empty(), "{case}");
        }
    }
}

#[test]
fn a_slip_road_can_bypass_each_corner_of_a_roundabout() {
    for distance in [120.0, 145.0] {
        let (mut graph, _) = wide_crossroads(300.0);
        let ring = crate::roundabout::plan(
            &graph,
            Vec2::ZERO,
            HELP.reach,
            crate::roundabout::Size::Large,
        );
        assert_eq!(ring.problem, None);
        crate::roundabout::build(&mut graph, &ring);
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        let kerb = 2.0 * LANE_WIDTH + 1.0;
        // Build opposite corners first. The next two can share the joins
        // or peel off a little further out, past the earlier ramps.
        for (arm, distance) in [
            (Vec2::X, 120.0),
            (-Vec2::X, 120.0),
            (Vec2::Y, distance),
            (-Vec2::Y, distance),
        ] {
            let next = -arm.perp();
            let from = arm * distance + next * kerb;
            let to = next * distance + arm * kerb;
            tool.click(&mut world, from, one_way(1), SPEED);
            let plan = planned(&tool, world.graph(), to, one_way(1));
            assert_eq!(plan.problem, None, "{arm} {}", plan.summary());
            assert!(plan.curve.start().distance(arm * distance) < 0.1);
            assert!(plan.curve.end().distance(next * distance) < 0.1);
            assert_eq!(plan.links.len(), 2);
            assert!(plan.crossings.is_empty());
            assert_eq!(slips_of(&plan), [true, false]);
            assert!(tool.click(&mut world, to, one_way(1), SPEED));
        }
    }
}
