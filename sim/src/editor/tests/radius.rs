use super::*;

#[test]
fn the_summary_of_a_road_that_bends_names_its_radius_and_that_of_an_arc_its_turn() {
    let (mut graph, _) = street();
    let arc = |degrees: f32, radius: f32| {
        let to = round_from_the_street(degrees, radius);
        from_the_street(&graph, to, NO_HELP).summary()
    };
    assert_eq!(arc(90.0, 60.0), "94 m · Radius 60 m, 90°");
    assert_eq!(arc(270.0, 40.0), "188 m · Radius 40 m, 270°");
    // A straight road says its length, as before.
    assert_eq!(
        from_the_street(&graph, point(300.0, 0.0), HELP).summary(),
        "100 m"
    );
    // What is wrong with a road is all that it says.
    let tight = from_the_street(&graph, point(200.5, 0.0), NO_HELP);
    assert_eq!(
        tight.summary(),
        tight.problem.expect("a problem").to_string()
    );

    // A bend that is no arc says its radius, and no turn: an S-bend into
    // the end of a street that faces this one, off to the side.
    let (near, far) = (graph.add_node(300.0, 40.0), graph.add_node(400.0, 40.0));
    graph.add_road(near, far, SPEED);
    let joined = from_the_street(&graph, point(301.0, 41.0), HELP);
    let (length, radius) = (joined.line.length(), joined.radius);
    assert!(radius.is_finite());
    assert_eq!(
        joined.summary(),
        format!("{length:.0} m · Radius {radius:.0} m")
    );
}

#[test]
fn with_help_an_arc_that_carries_on_from_a_bend_sticks_to_the_circle_of_that_bend() {
    // A quarter circle of 60 m to the right from the end of the street,
    // round (200, 60). The next piece carries on from (260, 60), south.
    let (graph, _) = street();
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
    let bend = round_from_the_street(90.0, 60.0);
    assert!(tool.click(&mut world, bend, NO_HELP, SPEED));
    let centre = point(200.0, 60.0);
    let graph = world.graph();

    // A little off the circle, half way round it: on the circle, at
    // the place nearest the pointer.
    for pointer in [point(203.0, 122.0), point(198.0, 118.0)] {
        let plan = planned(&tool, graph, pointer, HELP);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_on_circle(&plan, centre, 60.0);
        let nearest = centre + (pointer - centre).normalize() * 60.0;
        assert!(plan.curve.end().distance(nearest) < 0.01);
        assert_eq!(plan.end, Anchor::Free(plan.curve.end()));
        assert!(plan.curve.direction(0.0).distance(Vec2::Y) < 1e-4);
    }
    // Far off the circle, the arc goes through the pointer.
    for pointer in [point(190.0, 150.0), point(210.0, 100.0)] {
        let plan = planned(&tool, graph, pointer, HELP);
        assert!(plan.curve.end().distance(pointer) < 1e-3);
        assert!((plan.radius - 60.0).abs() > 5.0, "radius {}", plan.radius);
    }
    // So it does with no help, and a straight road is straight.
    let pointer = point(203.0, 122.0);
    let plain = planned(&tool, graph, pointer, NO_HELP);
    assert!(plain.curve.end().distance(pointer) < 1e-3);
    assert!((plain.radius - 60.0).abs() > 1.0, "radius {}", plain.radius);
    let straight = Options {
        straight: true,
        ..HELP
    };
    assert!(
        planned(&tool, graph, pointer, straight)
            .radius
            .is_infinite()
    );

    // A road started later at the end of the bend sticks to it too:
    // the circle is worked out from the road that is there.
    let mut later = RoadTool::default();
    let mut world = World::new(graph.clone());
    later.click(&mut world, bend, HELP, SPEED);
    let plan = planned(&later, world.graph(), pointer, HELP);
    assert_on_circle(&plan, centre, 60.0);
    // Built, the two pieces are one half circle.
    let before = World::new(Graph::new());
    assert!(later.click(&mut world, pointer, HELP, SPEED));
    let arcs: Vec<SegmentId> = built_since(world.graph(), before.graph())
        .into_iter()
        .filter(|&road| world.graph().segment(road).curve.as_arc().is_some())
        .collect();
    assert_eq!(arcs.len(), 2);
    assert_round(world.graph(), &arcs, centre, 60.0);
    assert_smooth(world.graph(), &arcs);
}

#[test]
fn with_a_radius_held_a_road_that_carries_on_is_an_arc_of_that_radius_on_the_side_of_the_pointer() {
    let (graph, _) = street();
    let hold = held(40.0, HELP);
    // Wherever the pointer is to the right of the street, the road is
    // part of the circle of 40 m round (200, 40), as far as the place on
    // it nearest the pointer.
    let right = point(200.0, 40.0);
    for pointer in [
        point(260.0, 30.0),
        point(230.0, 200.0),
        point(120.0, 50.0),
        point(100.0, 5.0),
        point(203.0, 30.0),
    ] {
        let plan = from_the_street(&graph, pointer, hold);
        assert_on_circle(&plan, right, 40.0);
        assert_eq!(plan.radius, 40.0);
        assert!(arc_of(&plan).turn > 0.0);
        let nearest = right + (pointer - right).normalize() * 40.0;
        assert!(plan.curve.end().distance(nearest) < 0.01, "{pointer}");
        assert_eq!(plan.end, Anchor::Free(plan.curve.end()));
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-4);
    }
    // To the left of it, the circle is on the left.
    let left = from_the_street(&graph, point(260.0, -30.0), hold);
    assert_on_circle(&left, point(200.0, -40.0), 40.0);
    assert!(arc_of(&left).turn < 0.0);
    assert_eq!(left.summary(), "56 m · Radius 40 m, 81°");
    // Nearly all the way round, the arc stops at 300 degrees.
    let most = from_the_street(&graph, point(150.0, 2.0), hold);
    assert_eq!(most.problem, None, "{}", most.summary());
    assert!(
        most.curve
            .end()
            .distance(round_from_the_street(300.0, 40.0))
            < 0.01
    );
    assert_eq!(pieces(&graph, &most), 3);
    // Straight ahead, the road is straight, as with no radius held.
    let ahead = from_the_street(&graph, point(300.0, 4.0), hold);
    assert_eq!(ahead.curve.end(), point(300.0, 0.0));
    assert!(ahead.radius.is_infinite());

    // Asking for a straight road, or for no help, wins over the hold.
    let pointer = point(230.0, 200.0);
    let straight = Options {
        straight: true,
        ..hold
    };
    assert!(
        from_the_street(&graph, pointer, straight)
            .radius
            .is_infinite()
    );
    let no_help = from_the_street(&graph, pointer, held(40.0, NO_HELP));
    assert!(no_help.curve.end().distance(pointer) < 1e-3);
    assert!(no_help.radius > 41.0);
    // A road with no direction to leave in takes no notice of it: one
    // started on open ground, or a street off the side of the street.
    let open = free_plan(&graph, point(50.0, 80.0), point(150.0, 120.0), hold);
    assert!(open.radius.is_infinite());
    assert!(open.curve.end().distance(point(150.0, 120.0)) < 1e-3);
    let off = free_plan(&graph, point(100.0, 0.0), point(150.0, 90.0), hold);
    assert!(off.radius.is_infinite());

    // Between two levels it climbs as any arc does, and it is built,
    // paid for and undone in one.
    let world = World::new(graph);
    let before = world.graph().clone();
    let clicks = [(point(200.0, 0.0), 0), (point(160.0, 60.0), 1)];
    let (plan, mut built) = drawn_between_levels(&world, clicks, held(60.0, HELP));
    assert_eq!(plan.levels, [0, 1]);
    assert!(plan.curve.end().distance(point(140.0, 60.0)) < 0.01);
    let arc = built_since(built.graph(), &before);
    assert_eq!(levels_of(built.graph(), &arc), [[0, 0], [0, 0], [0, 1]]);
    assert_round(built.graph(), &arc, point(200.0, 60.0), 60.0);
    assert!(built.undo());
    assert_eq!(built.graph().live_segments().count(), 1);
}

#[test]
fn with_a_radius_held_a_one_way_road_started_on_the_side_of_a_road_leaves_along_its_traffic() {
    let world = long_road(Lanes::two_way(2));
    let kerb = 2.0 * LANE_WIDTH + 1.0;
    let hold = held(50.0, one_way(1));
    // From the south side, wherever the pointer is on that side: out
    // square from the road, or behind where the road was started. With no
    // radius held, the first is a road straight off the side.
    for pointer in [point(60.0, 120.0), point(-80.0, 60.0)] {
        let (plan, built) = drawn(&world, point(0.0, kerb), pointer, hold);
        assert_on_circle(&plan, point(0.0, 50.0), 50.0);
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        let slips = slips_of(&plan);
        assert_eq!(slips, [true], "{}", plan.summary());
        // The road gains a lane before it, as for any slip road, and
        // one step of undo takes it all away.
        let graph = built.graph();
        let lane_from = plan.slips[0].lane_end(world.graph()).unwrap();
        let wide = graph.segment(road_between(graph, lane_from, point(0.0, 0.0)));
        assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
        let mut built = built;
        assert!(built.undo());
        assert_eq!(built.graph().live_segments().count(), 1);
    }
    let (plain, _) = drawn(&world, point(0.0, kerb), point(60.0, 120.0), one_way(1));
    assert!(plain.radius.is_infinite() && plain.slips.is_empty());
    // From the north side it leaves along the traffic there, west.
    let (north, _) = drawn(&world, point(0.0, -kerb), point(-60.0, -120.0), hold);
    assert_on_circle(&north, point(0.0, -50.0), 50.0);
    assert!(north.curve.direction(0.0).distance(Vec2::NEG_X) < 1e-3);
    assert_eq!(north.slips.len(), 1);
    // With its lane turned off, it has none.
    let bare = Options {
        slip_lane: false,
        ..hold
    };
    let (no_lane, _) = drawn(&world, point(0.0, kerb), point(60.0, 120.0), bare);
    assert_eq!(no_lane.slips[0].no_lane, Some(NoLane::Off));
    assert_eq!(no_lane.radius, 50.0);

    // Drawn from its end, it runs round into the traffic there: a slip
    // road on, of the same radius.
    let (joins, _) = drawn(
        &world,
        point(0.0, kerb),
        point(-60.0, 120.0),
        held(50.0, flipped(1)),
    );
    assert_on_circle(&joins, point(0.0, 50.0), 50.0);
    assert!(joins.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert!(joins.curve.end().distance(Vec2::ZERO) < 0.01);
    let slips = slips_of(&joins);
    assert_eq!(slips, [false]);

    // A one-way road, where the pointer is to the left of its traffic,
    // has no slip road to be: the hold does nothing.
    let world = long_road(Lanes::one_way(2));
    let mut tool = RoadTool::default();
    let mut trial = World::new(world.graph().clone());
    tool.click(&mut trial, point(0.0, -2.0), hold, SPEED);
    let left = planned(&tool, trial.graph(), point(60.0, -120.0), hold);
    assert!(left.radius.is_infinite() && left.slips.is_empty());
}

#[test]
fn four_loops_of_a_cloverleaf_drawn_with_one_held_radius_all_have_that_radius() {
    // Two roads each way, 24 m apart, that cross at the origin: east
    // along y = 12, west along y = -12, north along x = 12 and south
    // along x = -12.
    let quarter = |point: Vec2, turns: usize| (0..turns).fold(point, |at, _| at.perp());
    let mut graph = Graph::new();
    for turns in 0..4 {
        let [from, to] = [point(-400.0, 12.0), point(400.0, 12.0)]
            .map(|end| quarter(end, turns))
            .map(|end| graph.add_node(end.x, end.y));
        straight(&mut graph, from, to, Lanes::one_way(2));
    }
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    // Each loop leaves the right of one road 72 m past the crossing,
    // and is brought round to the right of the road that crosses it, a
    // few metres from where its circle touches that road.
    let hold = held(60.0, one_way(1));
    let kerb = 12.0 + LANE_WIDTH + 1.0;
    for turns in 0..4 {
        let at = |x: f32, y: f32| quarter(point(x, y), turns);
        let before = world.graph().clone();
        tool.click(&mut world, at(72.0, kerb), hold, SPEED);
        let plan = planned(&tool, world.graph(), at(kerb, 76.0), hold);
        assert_eq!(plan.problem, None, "loop {turns}: {}", plan.summary());
        assert_on_circle(&plan, at(72.0, 72.0), 60.0);
        assert_eq!(plan.radius, 60.0);
        assert!(plan.summary().starts_with("283 m · Radius 60 m, 270°"));
        let slips = slips_of(&plan);
        assert_eq!(slips, [true, false], "loop {turns}");
        assert!(plan.curve.end().distance(at(12.0, 72.0)) < 0.05);
        assert!(tool.click(&mut world, at(kerb, 76.0), hold, SPEED));
        assert!(!tool.is_drawing());
        // Three round pieces of the one circle.
        let graph = world.graph();
        let arcs: Vec<SegmentId> = built_since(graph, &before)
            .into_iter()
            .filter(|&road| graph.segment(road).lanes() == Lanes::one_way(1))
            .collect();
        assert_eq!(arcs.len(), 3, "loop {turns}");
        assert_round(graph, &arcs, at(72.0, 72.0), 60.0);
        assert_smooth(graph, &arcs);
    }
    // Traffic drives round each loop from the one road onto the other.
    let graph = world.graph();
    let [east, north] = [point(-400.0, 12.0), point(12.0, -400.0)].map(|at| node_at(graph, at));
    assert!(can_drive(graph, east, north));
}

#[test]
fn a_held_arc_ends_on_a_road_or_a_junction_only_where_its_circle_goes_there() {
    // A road along the x axis, and a one-way street from the south that
    // ends short of it at `from`, facing north.
    let toward_the_road = |from: Vec2| {
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(0.0, 200.0), one_way(1), SPEED);
        assert!(tool.click(&mut world, from, one_way(1), SPEED));
        (world, tool)
    };
    let hold = held(60.0, one_way(1));

    // From 60 m off the road, the circle to the right touches the road
    // at (60, 0), where the arc arrives along its traffic. With the
    // pointer by the kerb a few metres along from there, the road ends
    // there, as a slip road on.
    let (world, tool) = toward_the_road(point(0.0, 60.0));
    let plan = planned(&tool, world.graph(), point(64.0, 8.0), hold);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_on_circle(&plan, point(60.0, 60.0), 60.0);
    assert!(plan.curve.end().distance(point(60.0, 0.0)) < 0.05);
    assert!(matches!(plan.end, Anchor::Road { .. }));
    assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert_eq!(slips_of(&plan), [false]);
    assert_eq!(
        plan.summary(),
        "94 m · Radius 60 m, 90° · Slip road on, adds a lane"
    );

    // From 50 m off the road, the circle crosses the road at (26.8, 0),
    // 34 degrees off its traffic. The road ends there, still a slip
    // road, and its radius is the one held.
    let (world, tool) = toward_the_road(point(0.0, 50.0));
    let crossing = point(60.0 - (3600.0_f32 - 2500.0).sqrt(), 0.0);
    let plan = planned(&tool, world.graph(), point(29.0, 9.0), hold);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_on_circle(&plan, point(60.0, 50.0), 60.0);
    assert!(plan.curve.end().distance(crossing) < 0.05);
    assert!(matches!(plan.end, Anchor::Road { .. }));
    assert_eq!(slips_of(&plan), [false]);
    // A two-way street that is held to the circle ends there too, at a
    // junction with the road.
    let two_way = held(60.0, HELP);
    let street = planned(&tool, world.graph(), point(29.0, 3.0), two_way);
    assert!(street.curve.end().distance(crossing) < 0.05);
    assert!(matches!(street.end, Anchor::Road { .. }));
    assert!(street.slips.is_empty());
    // Further along the road than the pointer reaches from where the
    // circle goes, the radius does not give way: the road ends on its
    // circle, not on the road.
    let pointer = point(45.0, 9.0);
    let plan = planned(&tool, world.graph(), pointer, hold);
    assert_on_circle(&plan, point(60.0, 50.0), 60.0);
    assert!(matches!(plan.end, Anchor::Free(_)));
    let nearest = point(60.0, 50.0) + (pointer - point(60.0, 50.0)).normalize() * 60.0;
    assert!(plan.curve.end().distance(nearest) < 0.01);

    // A junction that the circle passes through: the end of a street
    // at (120, 80), a half circle round from (0, 80).
    let (mut world, tool) = toward_the_road(point(0.0, 80.0));
    let mut other = RoadTool::default();
    other.click(&mut world, point(120.0, 80.0), HELP, SPEED);
    assert!(other.click(&mut world, point(200.0, 80.0), HELP, SPEED));
    let graph = world.graph();
    let end = node_at(graph, point(120.0, 80.0));
    let plan = planned(&tool, graph, point(118.0, 77.0), hold);
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.end, Anchor::Node(end));
    assert_on_circle(&plan, point(60.0, 80.0), 60.0);
    // A junction off the circle is not joined: at 65 m, the same
    // junction is 10 m inside it.
    let wide = planned(&tool, graph, point(118.0, 77.0), held(65.0, one_way(1)));
    assert!(matches!(wide.end, Anchor::Free(_)));
    assert_eq!(wide.radius, 65.0);
}

#[test]
fn the_held_radius_changes_in_steps_between_the_tightest_bend_and_500_metres() {
    // 5 m apart up to 50 m, 10 m apart up to 200 m, 25 m apart beyond.
    let up = |radius: f32| hold_step(radius, true);
    let down = |radius: f32| hold_step(radius, false);
    assert_eq!(
        [up(30.0), up(45.0), up(50.0), up(190.0)],
        [35.0, 50.0, 60.0, 200.0]
    );
    assert_eq!([up(200.0), up(475.0), up(500.0)], [225.0, 500.0, 500.0]);
    assert_eq!(
        [down(30.0), down(50.0), down(60.0), down(200.0)],
        [25.0, 45.0, 50.0, 190.0]
    );
    assert_eq!([down(225.0), down(500.0), down(15.0)], [200.0, 475.0, 10.0]);
    // Never under the tightest bend a road can have.
    assert_eq!(down(MIN_RADIUS), MIN_RADIUS);
    // A radius between two steps, as one taken from a road, goes to
    // the nearest step that way.
    assert_eq!(
        [up(47.3), down(47.3), up(212.0), down(212.0)],
        [50.0, 45.0, 225.0, 200.0]
    );
    assert_eq!([up(49.999), down(50.001)], [60.0, 45.0]);
    // Every step up and back down again is the same radius.
    let mut radius = MIN_RADIUS;
    while radius < MOST_HOLD {
        assert_eq!(down(up(radius)), radius);
        radius = up(radius);
    }
}
