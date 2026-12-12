use super::*;

#[test]
fn a_slip_road_drawn_with_its_lane_turned_off_leaves_the_road_the_lanes_it_had() {
    let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| point(x, 0.0));
    for (lanes, leaving) in [Lanes::two_way(2), Lanes::one_way(2)]
        .into_iter()
        .flat_map(|lanes| [(lanes, true), (lanes, false)])
    {
        let case = format!("{lanes:?}, leaving: {leaving}");
        let mut world = long_road(lanes);
        let mut tool = RoadTool::default();
        let beside = point(0.0, lanes.kerbs().0 + 1.0);
        let away = point(if leaving { 120.0 } else { -120.0 }, 50.0);
        let (from, to) = if leaving {
            (beside, away)
        } else {
            (away, beside)
        };
        tool.click(&mut world, from, bare(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), to, bare(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{case}: {}", plan.summary());
        let (length, which) = (plan.line.length(), if leaving { "off" } else { "on" });
        let arc = arc_of(&plan);
        let (radius, turn) = (arc.radius, arc.turn.abs().to_degrees());
        assert_eq!(
            plan.summary(),
            format!(
                "{length:.0} m · Radius {radius:.0} m, {turn:.0}° · Slip road {which}, no lane"
            ),
            "{case}"
        );
        // The preview shows the way onto or off the slip road, and no
        // lane beside it.
        assert!(plan.links.iter().any(|(_, new)| *new), "{case}");
        assert_eq!(plan.slips[0].lane_end(world.graph()), None, "{case}");
        assert!(tool.click(&mut world, to, bare(1), SPEED), "{case}");

        // The road is only cut where the slip road meets it, and both
        // pieces have the lanes it had.
        let graph = world.graph();
        assert_eq!(graph.live_segments().count(), 3, "{case}");
        let before = graph.segment(road_between(graph, west, middle));
        let after = graph.segment(road_between(graph, middle, east));
        assert_eq!((before.lanes(), after.lanes()), (lanes, lanes), "{case}");
        let slip = graph.segment(road_between(graph, middle, away)).forward[0];
        // Each lane goes straight on. The kerb lane also leads onto a
        // slip road off, and a slip road on leads into the kerb lane.
        let (kerb, inner) = (before.forward[0], before.forward[1]);
        let mut from_kerb = vec![after.forward[0]];
        from_kerb.extend(leaving.then_some(slip));
        from_kerb.sort();
        assert_eq!(onward(graph, kerb), from_kerb, "{case}");
        assert_eq!(onward(graph, inner), [after.forward[1]], "{case}");
        if !leaving {
            assert_eq!(exits(graph, slip), [after.forward[0]], "{case}");
        }
        // No lane starts empty or ends there.
        let node = node_at(graph, middle);
        for &lane in graph.out_edges(node) {
            assert!(!starts_empty(graph, lane), "{case}: {lane:?}");
        }
        for &lane in graph.in_edges(node) {
            assert!(!ends(graph, lane), "{case}: {lane:?}");
        }
        // The traffic the other way cannot turn into the slip road.
        for &lane in &after.backward {
            assert!(!exits(graph, lane).contains(&slip), "{case}");
        }
        // Cars can drive onto it and off it, and only the right way.
        let [west, east, away] = [west, east, away].map(|at| node_at(graph, at));
        let (onto, off) = if leaving { (west, away) } else { (away, east) };
        assert!(can_drive(graph, onto, off), "{case}");
        assert!(!can_drive(graph, off, onto), "{case}");

        let sign = (!leaving).then_some(crate::controls::Sign::Yield);
        let road = graph.edge(slip).segment;
        assert_eq!(world.controls().sign(graph, node, road), sign, "{case}");
        assert!(world.undo());
        assert_eq!(world.graph().live_segments().count(), 1, "{case}");
        assert_eq!(world.controls().signs(world.graph()).count(), 0);
        assert!(world.redo());
        assert_eq!(
            world.controls().sign(world.graph(), node, road),
            sign,
            "{case}"
        );
    }
}

#[test]
fn a_slip_road_too_near_a_junction_for_its_lane_is_built_with_none() {
    // Too near the junction behind it, the lane would be too short to
    // slow down in.
    let mut world = long_road(Lanes::two_way(2));
    let start = anchor_at(world.graph(), point(-280.0, 1.0), 6.0);
    let slip = plan(world.graph(), start, None, point(-160.0, 50.0), one_way(1));
    assert_eq!(slip.problem, None, "{}", slip.summary());
    assert_eq!(slip.slips[0].no_lane, Some(NoLane::NearJunction));
    assert_eq!(
        slip.summary(),
        "133 m · Radius 169 m, 45° · Slip road off, no lane: too near a junction"
    );
    // Built, it cuts the road in two, and both pieces keep its lanes.
    world.edit(|graph| (build_with(graph, &slip, SPEED, Lanes::one_way(1)).0, ()));
    let graph = world.graph();
    let roads = graph
        .live_segments()
        .map(|road| graph.segment(road).lanes());
    let kept = roads.filter(|&lanes| lanes == Lanes::two_way(2)).count();
    assert_eq!((graph.live_segments().count(), kept), (3, 2));

    // To the left of the traffic it is no slip road.
    let world = long_road(Lanes::two_way(2));
    let start = anchor_at(world.graph(), point(0.0, -1.0), 6.0);
    let slip = plan(world.graph(), start, None, point(120.0, -50.0), one_way(1));
    assert!(slip.slips.is_empty());
}
/// Whether a lane is on a road along the x axis: a piece of the long
/// road.
fn on_the_long_road(graph: &Graph, lane: EdgeId) -> bool {
    let road = graph.segment(graph.edge(lane).segment);
    [road.from, road.to]
        .iter()
        .all(|&node| graph.node(node).pos.y.abs() < 0.01)
}

#[test]
fn a_slip_road_on_a_one_way_road_leaves_its_lanes_where_they_were() {
    for (own, leaving) in [1, 2, 3]
        .into_iter()
        .flat_map(|own| [(own, true), (own, false)])
    {
        let case = format!("{own} lanes, leaving: {leaving}");
        let mut world = long_road(Lanes::one_way(own));
        let mut tool = RoadTool::default();
        let beside = point(0.0, Lanes::one_way(own).kerbs().0 + 1.0);
        let away = point(if leaving { 120.0 } else { -120.0 }, 50.0);
        let (from, to) = if leaving {
            (beside, away)
        } else {
            (away, beside)
        };
        tool.click(&mut world, from, one_way(1), SPEED);
        assert!(tool.click(&mut world, to, one_way(1), SPEED), "{case}");

        let graph = world.graph();
        let slip = graph.segment(road_between(graph, point(0.0, 0.0), away));
        let slip = slip.forward.clone();
        // The lane added beside the slip road: the one by the kerb
        // where the road has a lane more.
        let added = |lane: EdgeId| {
            graph.lanes_beside(lane).len() > own as usize && graph.edge(lane).lane == 0
        };
        let lanes_in = (graph.live_nodes())
            .filter(|&node| !graph.out_edges(node).is_empty())
            .flat_map(|node| graph.in_edges(node).iter().copied())
            .filter(|&lane| on_the_long_road(graph, lane));
        let mut into_added = Vec::new();
        for entry in lanes_in {
            let lane = graph.edge(entry);
            let end = lane.path.point_at(lane.length);
            let ahead: Vec<&crate::graph::Turn> = (graph.turns(entry).iter())
                .filter(|turn| on_the_long_road(graph, turn.exit))
                .collect();
            for turn in &ahead {
                // Each lane runs on into the lane straight ahead of it,
                // with no step to the side, at the speed of the road.
                let step = end.distance(graph.edge(turn.exit).path.point_at(0.0));
                assert!(step < 0.01, "{case}: a step of {step} m");
                assert!(turn.speed >= lane.speed_limit, "{case}: {}", turn.speed);
                if added(turn.exit) {
                    into_added.push(entry);
                }
            }
            if !added(entry) {
                // A lane the road had goes on along the road, and
                // nowhere else.
                assert_eq!(ahead.len(), 1, "{case}");
                assert_eq!(graph.turns(entry).len(), 1, "{case}");
            } else if leaving {
                // The added lane leads only to the slip road.
                assert_eq!(exits(graph, entry), slip, "{case}");
            } else {
                // The added lane ends.
                assert!(exits(graph, entry).is_empty(), "{case}");
            }
        }
        // No lane of the road leads into the added lane: it starts
        // empty, or takes the slip road in.
        assert!(into_added.is_empty(), "{case}");
        if !leaving {
            let joins = exits(graph, slip[0]);
            assert!(joins.len() == 1 && added(joins[0]), "{case}");
        }
    }
}

#[test]
fn the_lane_beside_a_slip_road_runs_on_through_a_junction_where_the_road_carries_on() {
    // A road east, with a street off it to the north at the origin.
    let mut graph = Graph::new();
    let [west, middle, east, north] =
        [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (0.0, -200.0)].map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, west, middle, Lanes::two_way(2));
    straight(&mut graph, middle, east, Lanes::two_way(2));
    straight(&mut graph, middle, north, Lanes::two_way(1));
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    // A slip road off 30 m past the junction: its lane is 49 m long,
    // so it starts 19 m before the junction.
    tool.click(&mut world, point(30.0, 8.0), one_way(1), SPEED);
    assert!(tool.click(&mut world, point(150.0, 50.0), one_way(1), SPEED));
    let graph = world.graph();
    let wide = Lanes {
        forward: 3,
        ..Lanes::two_way(2)
    };
    let before = graph.segment(road_between(graph, point(-19.0, 0.0), point(0.0, 0.0)));
    let after = graph.segment(road_between(graph, point(0.0, 0.0), point(30.0, 0.0)));
    assert_eq!((before.lanes(), after.lanes()), (wide, wide));
    // The lane runs on through the junction.
    assert_eq!(exits(graph, before.forward[0]), [after.forward[0]]);
}

#[test]
fn the_lane_beside_a_slip_road_stops_where_the_road_splits_evenly_in_two() {
    // A road from the west that splits at the origin into two, each
    // 20 degrees off its line.
    let mut graph = Graph::new();
    let way = |degrees: f32| Vec2::from_angle(degrees.to_radians());
    let ends = [
        point(-300.0, 0.0),
        Vec2::ZERO,
        300.0 * way(-20.0),
        300.0 * way(20.0),
    ];
    let [west, middle, left, right] = ends.map(|at| graph.add_node(at.x, at.y));
    straight(&mut graph, west, middle, Lanes::two_way(2));
    straight(&mut graph, middle, left, Lanes::two_way(2));
    straight(&mut graph, middle, right, Lanes::two_way(2));
    let mut world = World::new(graph);
    let mut tool = RoadTool::default();
    // A slip road off the road built last, 30 m past the split. Its
    // lane would be 49 m long, but it stops at the split, where the
    // junction leaves it 18 m: too short.
    let along = |far: f32, beside: f32| far * way(20.0) + beside * way(110.0);
    tool.click(&mut world, along(30.0, 8.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), along(150.0, 50.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.slips[0].no_lane, Some(NoLane::NearJunction));
}

#[test]
fn the_lane_beside_a_slip_road_runs_on_along_the_road_past_another_slip_road() {
    let mut world = long_road(Lanes::two_way(2));
    let mut tool = RoadTool::default();
    let kerb = 2.0 * LANE_WIDTH + 1.0;
    // A slip road off at the middle of the road.
    tool.click(&mut world, point(0.0, kerb), one_way(1), SPEED);
    assert!(tool.click(&mut world, point(120.0, 50.0), one_way(1), SPEED));
    tool.stop();
    // A street across the road further on: the piece of road past the
    // slip road is built again, so it is newer than the slip road.
    tool.click(&mut world, point(200.0, -80.0), HELP, SPEED);
    assert!(tool.click(&mut world, point(200.0, 80.0), HELP, SPEED));
    tool.stop();
    // A slip road on, 25 m before the first leaves. Its lane is 49 m
    // long, so it runs on 24 m past there, along the road.
    tool.click(&mut world, point(-65.0, 50.0), one_way(1), SPEED);
    let beside = point(-25.0, kerb + LANE_WIDTH);
    let Preview::Road(plan) = tool.preview(world.graph(), beside, one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    let end = plan.slips[0].lane_end(world.graph()).unwrap();
    assert!(end.distance(point(24.0, 0.0)) < 1.0, "{end}");
    assert!(tool.click(&mut world, beside, one_way(1), SPEED));
    // The first slip road is as it was, and the road has the lane.
    let graph = world.graph();
    let off = graph.segment(road_between(graph, point(0.0, 0.0), point(120.0, 50.0)));
    assert_eq!(off.lanes(), Lanes::one_way(1));
    let on = graph.segment(road_between(graph, point(0.0, 0.0), point(24.0, 0.0)));
    assert_eq!((on.forward.len(), on.backward.len()), (3, 2));
}

#[test]
fn a_slip_road_has_no_lane_where_its_lane_would_run_onto_a_road_with_all_its_lanes() {
    // Three lanes each way, with three more east from 30 m before the
    // origin to 20 m past it.
    let mut graph = Graph::new();
    let [west, wider, narrower, east] =
        [-300.0, -30.0, 20.0, 300.0].map(|x| graph.add_node(x, 0.0));
    let full = Lanes {
        forward: MOST_LANES,
        ..Lanes::two_way(3)
    };
    straight(&mut graph, west, wider, Lanes::two_way(3));
    straight(&mut graph, wider, narrower, full);
    straight(&mut graph, narrower, east, Lanes::two_way(3));
    let mut world = World::new(graph);
    // A slip road off 30 m further on. Its lane is 49 m long, so it
    // would run back 19 m onto the piece that can have no more lanes.
    let mut tool = RoadTool::default();
    let beside = point(50.0, 3.0 * LANE_WIDTH + 1.0);
    tool.click(&mut world, beside, one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(170.0, 60.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert_eq!(plan.slips[0].no_lane, Some(NoLane::Full));
    assert_eq!(
        plan.summary(),
        "139 m · Radius 150 m, 53° · Slip road off, no lane: the road is full"
    );
    // Built, it leaves every piece of the road the lanes it had.
    assert!(tool.click(&mut world, point(170.0, 60.0), one_way(1), SPEED));
    let graph = world.graph();
    let lanes = |from: f32, to: f32| {
        graph
            .segment(road_between(graph, point(from, 0.0), point(to, 0.0)))
            .lanes()
    };
    assert_eq!(lanes(-30.0, 20.0), full);
    assert_eq!(lanes(20.0, 50.0), Lanes::two_way(3));
    assert_eq!(lanes(50.0, 300.0), Lanes::two_way(3));
}

#[test]
fn the_lane_beside_a_slip_road_stops_where_the_road_on_has_no_lanes_its_way() {
    // A fast street from the west meets the end of a one-way road that
    // comes from the east.
    let mut graph = Graph::new();
    let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
    let line = |from: f32, to: f32| Bezier::straight(point(from, 0.0), point(to, 0.0));
    graph.add_segment_with(west, middle, line(-300.0, 0.0), 20.0, Lanes::two_way(1));
    let against = graph.add_segment_with(east, middle, line(300.0, 0.0), 20.0, Lanes::one_way(1));
    let mut world = World::new(graph);
    // A slip road onto the street 60 m before its end. Its lane would
    // be 100 m long, but the one-way road has no lanes east for it.
    let mut tool = RoadTool::default();
    let beside = point(-60.0, LANE_WIDTH + 1.0);
    tool.click(&mut world, point(-180.0, 50.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), beside, one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(plan.slips[0].lane_end(world.graph()).unwrap().x < 0.0);
    assert!(tool.click(&mut world, beside, one_way(1), SPEED));
    let graph = world.graph();
    assert!(graph.segment_is_live(against));
    assert_eq!(graph.segment(against).lanes(), Lanes::one_way(1));
}

#[test]
fn a_road_more_than_60_degrees_off_the_traffic_is_no_slip_road() {
    let world = long_road(Lanes::two_way(2));
    let graph = world.graph();
    // To the right of the traffic east, this many degrees off it.
    let out = |degrees: f32| Vec2::from_angle(degrees.to_radians()) * 100.0;
    let on_road = anchor_at(graph, point(0.0, 1.0), 6.0);
    let off = |degrees: f32| plan(graph, on_road, None, out(degrees), one_way(1));
    assert_eq!(off(55.0).slips.len(), 1);
    assert!(off(65.0).slips.is_empty());
    // A plain road says only how long it is.
    let plain = off(65.0);
    assert_eq!(plain.summary(), format!("{:.0} m", plain.line.length()));

    // The same for a road onto it from behind on the right.
    let onto = |degrees: f32| {
        let from = point(-out(degrees).x, out(degrees).y);
        free_plan(graph, from, point(0.0, 1.0), one_way(1))
    };
    assert_eq!(onto(55.0).slips.len(), 1);
    assert!(onto(65.0).slips.is_empty());
}

#[test]
fn a_slip_road_with_no_room_for_its_lane_on_one_side_of_a_junction_moves_across_it() {
    let (mut world, [_, past]) = street_round_a_corner();
    // A slip road off, started just before the junction. On that side
    // the lane before it has only the 30 m to the corner, less the
    // room that two junctions take. Past the junction, its lane runs
    // back through the junction and has room.
    let mut tool = RoadTool::default();
    tool.click(&mut world, point(-2.0, LANE_WIDTH + 1.0), one_way(1), SPEED);
    let Preview::Road(plan) = tool.preview(world.graph(), point(110.0, 50.0), one_way(1)) else {
        panic!("not drawing");
    };
    assert_eq!(plan.problem, None, "{}", plan.summary());
    assert!(matches!(plan.start, Anchor::Road { segment, .. } if segment == past));
    assert_eq!(plan.slips[0].lane(world.graph()).len(), 2);
}
