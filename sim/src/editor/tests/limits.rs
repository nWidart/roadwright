use super::*;

#[test]
fn plans_that_cannot_be_built_say_why() {
    let (mut graph, segment) = street();
    let north = graph.add_node(100.0, -80.0);
    let south = graph.add_node(100.0, 80.0);
    graph.add_road(north, south, SPEED);

    let stub = free_plan(&graph, point(20.0, 50.0), point(20.5, 50.0), NO_HELP);
    is(&stub, |problem| matches!(problem, Problem::TooShort { .. }));
    assert_eq!(
        stub.problem.unwrap().to_string(),
        "Too short: 0.5 m. A road is at least 1 m long."
    );

    // Leaving the street at about 10 degrees.
    let start = Anchor::Road {
        segment,
        along: 40.0,
    };
    let sliver = plan(&graph, start, None, point(90.0, 9.0), NO_HELP);
    is(
        &sliver,
        |problem| matches!(problem, Problem::TooShallow { degrees, .. } if *degrees < 11.0),
    );

    // 5 m from the dead end at the end of the street is no trouble:
    // the junction takes what it can of the piece beyond it.
    let near_end = free_plan(&graph, point(195.0, -40.0), point(195.0, 40.0), NO_HELP);
    assert_eq!(near_end.problem, None);

    // Past the end of the street, 3 m beyond it, without touching it.
    let beside = free_plan(&graph, point(203.0, -40.0), point(203.0, 40.0), NO_HELP);
    is(&beside, |problem| matches!(problem, Problem::Beside { .. }));

    // Straight through the crossroads without joining it.
    let through = free_plan(&graph, point(60.0, -40.0), point(140.0, 40.0), NO_HELP);
    assert!(through.problem.is_some());
    // The same road by way of the junction can be built.
    let to_middle = free_plan(&graph, point(60.0, -40.0), point(99.0, -1.0), HELP);
    assert_eq!(to_middle.problem, None, "{:?}", to_middle.end);
}

#[test]
fn a_road_may_be_as_short_as_a_metre() {
    let (graph, _) = street();
    let one = free_plan(&graph, point(20.0, 50.0), point(21.0, 50.0), NO_HELP);
    assert_eq!(one.problem, None);
    let mut built = graph.clone();
    let (edit, _) = build(&mut built, &one, SPEED);
    let lane = built.edge(built.segment(edit.added_segments[0]).forward[0]);
    assert!((lane.lane_end() - lane.lane_start() - 1.0).abs() < 1e-3);
}

#[test]
fn a_short_road_links_the_end_of_a_road_to_a_roundabout() {
    let mut graph = crate::testing::crossroads([SPEED; 4]).graph;
    let ring = crate::roundabout::plan(&graph, Vec2::ZERO, 5.0, crate::roundabout::Size::Medium);
    assert_eq!(ring.problem, None);
    crate::roundabout::build(&mut graph, &ring);
    // A street from the south-east stops 3 m short of the ring, between
    // two of the roads into it.
    let out = Vec2::ONE.normalize();
    let (near, far) = (out * (ring.radius + 3.0), out * (ring.radius + 80.0));
    let [near_node, far_node] = [near, far].map(|at| graph.add_node(at.x, at.y));
    graph.add_road(far_node, near_node, SPEED);
    let east = node_at(&graph, point(200.0, 0.0));

    // Zoomed in, the pointer reaches less far than the gap.
    let close = Options {
        reach: 1.0,
        ..NO_HELP
    };
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    tool.click(&mut world, near, close, SPEED);
    let Preview::Road(link) = tool.preview(world.graph(), out * ring.radius, close) else {
        panic!("the tool is not drawing");
    };
    assert_eq!(link.problem, None, "{}", link.summary());
    assert!((link.line.length() - 3.0).abs() < 0.1);
    assert!(tool.click(&mut world, out * ring.radius, close, SPEED));
    let graph = world.graph();
    assert!(can_drive(graph, far_node, east) && can_drive(graph, east, far_node));

    // Cars drive in by it and out by it, the junction taking most of it.
    let time = |edge| graph.free_flow_time(edge);
    let ways = [(far_node, east), (east, far_node)]
        .map(|(from, to)| shortest_route(graph, from, to, time).expect("a way"));
    for way in ways {
        world.spawn(way).expect("room to start");
    }
    for _ in 0..3000 {
        world.step();
    }
    assert_eq!(world.vehicle_count(), 0);
}

#[test]
fn a_road_too_near_a_junction_says_how_much_room_it_needs_or_joins_the_junction() {
    // A street joins the street from the south at x = 100.
    let (mut graph, segment) = street();
    let (middle, south) = (graph.add_node(100.0, 0.0), graph.add_node(100.0, 80.0));
    cut_at(&mut graph, segment, middle);
    graph.add_road(middle, south, SPEED);
    let west = graph.nearest_segment(point(50.0, 0.0), 1.0).unwrap().0;

    // A road from the north onto the street `short` m short of it.
    let onto = |short: f32| {
        let x = 100.0 - short;
        let (from, to) = (point(x, -40.0), point(x, 0.0));
        let end = Anchor::Road {
            segment: west,
            along: x,
        };
        let curve = Bezier::straight(from, to);
        finish(
            &graph,
            curve,
            Anchor::Free(from),
            end,
            [0, 0],
            Lanes::two_way(1),
        )
    };
    // 5 m short is too near. Two junctions of streets that meet square
    // on take 5.5 m of the piece between them each, and leave 1 m.
    let clip = onto(5.0);
    is(&clip, |problem| {
        matches!(problem, Problem::ShortPiece { length, needs, .. }
            if (*length - 5.0).abs() < 0.1 && (*needs - 12.0).abs() < 0.1)
    });
    let clip = clip.problem.unwrap();
    assert!(clip.at().unwrap().distance(point(97.5, 0.0)) < 1e-3);
    assert_eq!(
        clip.to_string(),
        "Too close to a junction: 5 m. Join the junction or leave 12 m."
    );
    // 12 m short is far enough.
    assert_eq!(onto(12.0).problem, None);

    // Drawn there, it joins the junction instead.
    let joins = free_plan(&graph, point(95.0, -40.0), point(95.0, 0.0), NO_HELP);
    assert_eq!(joins.problem, None);
    assert_eq!(joins.end, Anchor::Node(middle));
}

#[test]
fn wide_roads_keep_other_roads_off_them_and_need_more_room_between_junctions() {
    // A boulevard, three lanes each way, 400 m along the x axis.
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(400.0, 0.0));
    let curve = Bezier::straight(Vec2::ZERO, point(400.0, 0.0));
    graph.add_segment_with(west, east, curve, SPEED, Lanes::two_way(3));
    let boulevard = Options {
        lanes: Lanes::two_way(3),
        ..NO_HELP
    };

    // A street 12 m from its middle overlaps the boulevard; 16 m off,
    // it runs beside it.
    let on = free_plan(&graph, point(100.0, 12.0), point(300.0, 12.0), NO_HELP);
    is(&on, |problem| matches!(problem, Problem::Beside { .. }));
    let off = free_plan(&graph, point(100.0, 16.0), point(300.0, 16.0), NO_HELP);
    assert_eq!(off.problem, None);
    // Nor may a boulevard overlap a street.
    let (streets, _) = street();
    let wide = free_plan(&streets, point(20.0, 12.0), point(180.0, 12.0), boulevard);
    is(&wide, |problem| matches!(problem, Problem::Beside { .. }));
    let clear = free_plan(&streets, point(20.0, 16.0), point(180.0, 16.0), boulevard);
    assert_eq!(clear.problem, None);

    // Across the boulevard 15 m from where a street joins it leaves
    // too short a piece for two junctions that wide, though enough for
    // two of streets.
    let side_street = |graph: &mut Graph, x: f32| {
        let end = graph.add_node(x, 80.0);
        let road = graph.nearest_segment(point(x, 0.0), 1.0).unwrap().0;
        let middle = graph.add_node(x, 0.0);
        cut_at(graph, road, middle);
        graph.add_road(middle, end, SPEED);
    };
    side_street(&mut graph, 300.0);
    let clip = free_plan(&graph, point(285.0, -40.0), point(285.0, 40.0), NO_HELP);
    is(
        &clip,
        |problem| matches!(problem, Problem::ShortPiece { needs, .. } if (*needs - 26.0).abs() < 0.1),
    );
    let mut streets = streets;
    side_street(&mut streets, 150.0);
    let narrow = free_plan(&streets, point(135.0, -40.0), point(135.0, 40.0), NO_HELP);
    assert_eq!(narrow.problem, None);
}

#[test]
fn roads_bridge_water_and_keep_off_mountains() {
    let mut graph = Graph::new();
    graph.set_terrain(crate::terrain::demo());

    // Across the river: a bridge.
    let bridge = free_plan(&graph, point(-260.0, 470.0), point(-60.0, 470.0), NO_HELP);
    assert_eq!(bridge.problem, None);
    let [(from, to)] = bridge.bridges[..] else {
        panic!("one bridge, not {:?}", bridge.bridges);
    };
    assert!((16.0..32.0).contains(&(to - from)), "bridge {from} to {to}");
    assert!(
        bridge.summary().contains(" · bridge 1"),
        "{}",
        bridge.summary()
    );

    // Stopping half way over.
    let wet = free_plan(&graph, point(-260.0, 470.0), point(-150.0, 470.0), NO_HELP);
    assert!(matches!(wet.problem, Some(Problem::JoinsOverWater { .. })));

    // The whole way across the lake.
    let far = free_plan(&graph, point(1090.0, 520.0), point(1090.0, 1250.0), NO_HELP);
    let Some(Problem::LongBridge { length, .. }) = far.problem else {
        panic!("expected a bridge too long, not {:?}", far.problem);
    };
    assert!(length > LONGEST_BRIDGE);

    // Up a mountain.
    let climb = free_plan(
        &graph,
        point(-640.0, -190.0),
        point(-330.0, -190.0),
        NO_HELP,
    );
    let Some(Problem::Rock { at }) = climb.problem else {
        panic!("expected rock in the way, not {:?}", climb.problem);
    };
    assert!(at.x < -400.0, "rock first met at {at}");

    // A built bridge can be crossed on dry land but not joined over water.
    let (_, _) = build(&mut graph, &bridge, SPEED);
    let onto = free_plan(&graph, point(-150.0, 380.0), point(-150.0, 470.0), HELP);
    assert!(matches!(onto.problem, Some(Problem::JoinsOverWater { .. })));
}
