use super::*;

#[test]
fn a_flipped_road_pulled_out_of_the_side_of_a_road_and_back_is_a_slip_road_on() {
    let world = long_road(Lanes::two_way(2));
    // From the south side of the road, out to the right of the traffic
    // east and back against it.
    let (out, back) = (point(0.0, 1.0), point(-120.0, 50.0));
    let (plan, world) = drawn(&world, out, back, flipped(1));
    // Its traffic comes from the pointer and runs into the road along it.
    assert!(matches!(plan.end, Anchor::Road { .. }));
    assert!(plan.curve.start().distance(back) < 1e-3);
    assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert_eq!(plan.slips.len(), 1);
    assert!(!plan.slips[0].leaving);
    assert_eq!(
        plan.summary(),
        "133 m · Radius 169 m, 45° · Slip road on, adds a lane"
    );

    let graph = world.graph();
    let [west, east, far] =
        [point(-300.0, 0.0), point(300.0, 0.0), back].map(|at| node_at(graph, at));
    assert!(can_drive(graph, far, east));
    assert!(!can_drive(graph, west, far));
    assert!(!can_drive(graph, east, far));
    // The road has the lane to speed up in after it.
    let slip = lanes_between(graph, back, point(0.0, 0.0));
    let wide = graph.edge(exits(graph, slip[0])[0]).segment;
    assert_eq!(
        graph.segment(wide).lanes(),
        Lanes::two_way(2).with_lane_by_kerb(true)
    );
}

#[test]
fn a_flipped_road_ended_on_the_side_of_a_road_is_a_slip_road_off() {
    let world = long_road(Lanes::two_way(2));
    // From open ground to the south side of the road, against the
    // traffic east.
    let (far, side) = (point(120.0, 50.0), point(0.0, 1.0));
    let (plan, world) = drawn(&world, far, side, flipped(1));
    assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
    assert_eq!(plan.slips.len(), 1);
    assert!(plan.slips[0].leaving);

    let graph = world.graph();
    let [west, east, far] =
        [point(-300.0, 0.0), point(300.0, 0.0), far].map(|at| node_at(graph, at));
    assert!(can_drive(graph, west, far));
    assert!(!can_drive(graph, far, east));
    assert!(!can_drive(graph, far, west));
}

#[test]
fn a_flipped_road_is_the_road_drawn_the_other_way_round() {
    let world = long_road(Lanes::two_way(2));
    let side = point(0.0, 1.0);
    // A slip road on from the south-west, and a slip road off to the
    // south-east.
    let ways = [
        (point(-120.0, 50.0), side),
        (side, point(120.0, 50.0)),
        (point(-120.0, 80.0), point(120.0, 80.0)),
    ];
    for (from, to) in ways {
        let (plain, built) = drawn(&world, from, to, one_way(1));
        let (turned, built_turned) = drawn(&world, to, from, flipped(1));
        assert_eq!((turned.start, turned.end), (plain.start, plain.end));
        assert_eq!(turned.slips, plain.slips);
        assert_eq!(turned.levels, plain.levels);
        assert_eq!(roads(built_turned.graph()), roads(built.graph()));
    }
}

#[test]
fn a_flipped_road_between_two_levels_is_at_the_level_of_each_click_where_it_was_clicked() {
    let world = World::new(Graph::new());
    let (low, high) = (point(0.0, 0.0), point(200.0, 0.0));
    // A ramp up, and the same ramp drawn from its top.
    let (plain, built) = drawn_between_levels(&world, [(low, 0), (high, 1)], one_way(1));
    let (turned, built_turned) = drawn_between_levels(&world, [(high, 1), (low, 0)], flipped(1));
    assert_eq!(plain.levels, [0, 1]);
    assert_eq!(turned.levels, plain.levels);
    assert_eq!((turned.start, turned.end), (plain.start, plain.end));
    for graph in [built.graph(), built_turned.graph()] {
        let level = |at: Vec2| graph.node(node_at(graph, at)).level;
        assert_eq!((level(low), level(high)), (0, 1));
        let (low, high) = (node_at(graph, low), node_at(graph, high));
        assert!(can_drive(graph, low, high) && !can_drive(graph, high, low));
    }

    // A ramp down that is flipped: its traffic climbs to the first click.
    let (plan, built) = drawn_between_levels(&world, [(low, 1), (high, 0)], flipped(1));
    assert_eq!(plan.levels, [0, 1]);
    let graph = built.graph();
    assert_eq!(graph.node(node_at(graph, low)).level, 1);
    assert_eq!(graph.node(node_at(graph, high)).level, 0);
}

/// A street east that turns north round a corner 30 m past a junction
/// with a street to the north, in a world: `street_round_a_corner` the
/// other way round. Returns the piece of it before the junction and the
/// piece past it too.
fn street_into_a_corner() -> (World, [SegmentId; 2]) {
    let mut graph = Graph::new();
    let [west, middle, corner, far, north] = [
        (-300.0, 0.0),
        (0.0, 0.0),
        (30.0, 0.0),
        (30.0, -200.0),
        (0.0, -200.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let (before, _) = straight(&mut graph, west, middle, Lanes::two_way(1));
    let (past, _) = straight(&mut graph, middle, corner, Lanes::two_way(1));
    straight(&mut graph, corner, far, Lanes::two_way(1));
    straight(&mut graph, middle, north, Lanes::two_way(1));
    let pieces = [before, past].map(|lanes| graph.edge(lanes[0]).segment);
    (World::new(graph), pieces)
}

#[test]
fn a_flipped_slip_road_with_no_room_for_its_lane_on_one_side_of_a_junction_moves_across_it() {
    let kerb = LANE_WIDTH + 1.0;
    // A slip road on that joins just past the junction, where the lane
    // after it has only the 30 m to the corner: flipped, it is started
    // there. And a slip road off that leaves just before the junction,
    // 30 m after the corner: flipped, it is ended there. Each moves
    // across the junction for its lane, as the same road drawn the way
    // of its traffic does.
    let (joins, [before, _]) = street_into_a_corner();
    let (leaves, [_, past]) = street_round_a_corner();
    let cases = [
        (joins, point(-110.0, 50.0), point(2.0, kerb), before),
        (leaves, point(-2.0, kerb), point(110.0, 50.0), past),
    ];
    for (world, from, to, across) in cases {
        let (plain, built) = drawn(&world, from, to, one_way(1));
        let (turned, built_turned) = drawn(&world, to, from, flipped(1));
        let [slip] = turned.slips[..] else {
            panic!("{}", turned.summary());
        };
        assert_eq!(slip.segment, across, "{}", turned.summary());
        assert_eq!(slip.no_lane, None, "{}", turned.summary());
        assert_eq!(slip.lane(world.graph()).len(), 2);
        assert_eq!((turned.start, turned.end), (plain.start, plain.end));
        assert_eq!(turned.slips, plain.slips);
        assert_eq!(roads(built_turned.graph()), roads(built.graph()));
    }
}

#[test]
fn a_flipped_road_runs_into_the_start_of_a_one_way_road_and_on_from_the_end_of_one() {
    // Two lanes east for 200 m, with nothing at either end.
    let mut graph = Graph::new();
    let (start, end) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
    straight(&mut graph, start, end, Lanes::one_way(2));
    let world = World::new(graph);

    // Pulled out of its start, to the south-west: traffic comes in
    // along it.
    let (plan, built) = drawn(&world, point(1.0, 1.0), point(-200.0, 60.0), flipped(2));
    assert_eq!(plan.end, Anchor::Node(start));
    assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    let graph = built.graph();
    let far = node_at(graph, point(-200.0, 60.0));
    assert!(can_drive(graph, far, end) && !can_drive(graph, end, far));

    // Ended on its end, from the south-east: traffic carries on from it.
    let (plan, built) = drawn(&world, point(400.0, 60.0), point(199.0, 1.0), flipped(2));
    assert_eq!(plan.start, Anchor::Node(end));
    assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
    let graph = built.graph();
    let far = node_at(graph, point(400.0, 60.0));
    assert!(can_drive(graph, start, far) && !can_drive(graph, far, start));
}

#[test]
fn a_flipped_chain_of_pieces_is_one_one_way_road_towards_the_first_click() {
    let mut world = World::new(Graph::new());
    let mut tool = RoadTool::default();
    let [first, second, third] = [point(0.0, 0.0), point(100.0, 0.0), point(180.0, 60.0)];
    tool.click(&mut world, first, flipped(1), SPEED);
    assert!(tool.click(&mut world, second, flipped(1), SPEED));
    // The next piece starts where the pointer was, and carries on
    // smoothly: its traffic arrives there the way the first piece goes
    // on.
    assert!(tool.carries_on());
    let next = planned(&tool, world.graph(), third, flipped(1));
    assert_eq!(next.end, Anchor::Node(node_at(world.graph(), second)));
    assert!(next.curve.start().distance(third) < 1e-3);
    assert!(next.curve.direction(1.0).distance(-Vec2::X) < 1e-4);
    assert!(tool.click(&mut world, third, flipped(1), SPEED));

    let graph = world.graph();
    let [first, second, third] = [first, second, third].map(|at| node_at(graph, at));
    assert!(can_drive(graph, third, first));
    assert!(!can_drive(graph, first, third));
    assert!(!can_drive(graph, first, second));
    for segment in graph.live_segments() {
        assert_eq!(graph.segment(segment).lanes(), Lanes::one_way(1));
    }

    // Undo takes the last piece away and goes back to where it started.
    assert!(world.undo());
    tool.step_back(world.graph());
    let again = planned(&tool, world.graph(), point(180.0, 40.0), flipped(1));
    assert_eq!(again.end, Anchor::Node(second));
    assert_eq!(world.graph().live_segments().count(), 1);
}

#[test]
fn the_first_piece_of_a_road_can_be_flipped_after_it_is_started() {
    // Two lanes east into a junction, and three on from there.
    let mut graph = Graph::new();
    let [start, join, end] =
        [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, start, join, Lanes::one_way(2));
    straight(&mut graph, join, end, Lanes::one_way(3));
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    // Started on the junction, the road carries on from the road in.
    tool.click(&mut world, point(1.0, 1.0), one_way(1), SPEED);
    let plain = planned(&tool, world.graph(), point(200.0, 60.0), one_way(1));
    assert!(plain.curve.direction(0.0).distance(Vec2::X) < 1e-3);
    // Flipped before the next click, it runs into the road out, lane by
    // lane.
    let turned = planned(&tool, world.graph(), point(-200.0, 60.0), flipped(1));
    assert_eq!(turned.problem, None, "{}", turned.summary());
    assert_eq!(turned.end, Anchor::Node(join));
    assert!(turned.curve.direction(1.0).distance(Vec2::X) < 1e-3);
    assert_eq!(turned.links.iter().filter(|(_, new)| *new).count(), 1);
}

#[test]
fn the_flip_changes_nothing_for_a_two_way_road() {
    let (graph, _) = street();
    let world = World::new(graph);
    let turned = Options {
        flipped: true,
        ..HELP
    };
    let (from, to) = (point(50.0, 80.0), point(120.0, 1.0));
    let (plain, built) = drawn(&world, from, to, HELP);
    let (same, built_same) = drawn(&world, from, to, turned);
    assert_eq!((same.start, same.end), (plain.start, plain.end));
    assert_eq!(same.curve.start(), plain.curve.start());
    assert_eq!(roads(built_same.graph()), roads(built.graph()));
    let graph = built_same.graph();
    let [from, to] = [from, point(120.0, 0.0)].map(|at| node_at(graph, at));
    assert!(can_drive(graph, from, to) && can_drive(graph, to, from));
}

#[test]
fn a_flipped_slip_road_drawn_with_its_lane_turned_off_joins_with_no_lane() {
    let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| point(x, 0.0));
    let lanes = Lanes::two_way(2);
    let world = long_road(lanes);
    // Pulled out of the side of the road, back along it: its traffic
    // runs to the first click, so it is a slip road on.
    let beside = point(0.0, lanes.kerbs().0 + 1.0);
    let away = point(-120.0, 50.0);
    let options = Options {
        slip_lane: false,
        ..flipped(1)
    };
    let (plan, built) = drawn(&world, beside, away, options);
    let [slip] = plan.slips[..] else {
        panic!("{}", plan.summary());
    };
    assert!(!slip.leaving);
    assert_eq!(slip.no_lane, Some(NoLane::Off));
    assert_eq!(slip.lane_end(world.graph()), None);
    assert!(plan.summary().ends_with("Slip road on, no lane"));

    // The road is only cut where the slip road meets it, and both
    // pieces have the lanes it had.
    let graph = built.graph();
    assert_eq!(graph.live_segments().count(), 3);
    let before = graph.segment(road_between(graph, west, middle));
    let after = graph.segment(road_between(graph, middle, east));
    assert_eq!((before.lanes(), after.lanes()), (lanes, lanes));
    // The slip road leads into the kerb lane, and cars drive it that way
    // only.
    let slip = graph.segment(road_between(graph, middle, away)).forward[0];
    assert_eq!(exits(graph, slip), [after.forward[0]]);
    let [away, east] = [away, east].map(|at| node_at(graph, at));
    assert!(can_drive(graph, away, east) && !can_drive(graph, east, away));

    // With the lane, the same road gives the road a lane after it.
    let (plan, built) = drawn(&world, beside, point(-120.0, 50.0), flipped(1));
    assert_eq!(plan.slips[0].no_lane, None);
    let graph = built.graph();
    let wider = lanes.with_lane_by_kerb(true);
    assert!(
        graph
            .live_segments()
            .any(|road| graph.segment(road).lanes() == wider)
    );
}

#[test]
fn a_slip_road_with_no_lane_to_gain_across_a_junction_stays_where_it_is() {
    let (mut world, [before, _]) = street_round_a_corner();
    // A slip road off, started just before the junction, that turns
    // away before it. From past the junction it would be no slip road,
    // so it stays on the side where the player put it, with no lane.
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(-2.0, LANE_WIDTH + 1.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(2.0, 25.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(matches!(plan.start, Anchor::Road { segment, .. } if segment == before));
    assert_eq!(plan.slips[0].no_lane, Some(NoLane::NearJunction));
}
