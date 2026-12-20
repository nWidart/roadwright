use super::*;

#[test]
fn road_start_shows_both_guides_at_a_corner() {
    let mut graph = Graph::new();
    let west = graph.add_node(0., 0.);
    let east = graph.add_node(200., 0.);
    graph.add_road(west, east, 10.);
    let north = graph.add_node(300., -100.);
    let far = graph.add_node(300., -250.);
    graph.add_road(north, far, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());

    sim.road_preview(296., 4., 6., true, false, 10.);
    assert_eq!(sim.preview_marks(), [300., 0., MARK_OPEN_GROUND]);
    assert_eq!(sim.preview_guides().len(), 8);
    sim.road_preview(296., 4., 6., false, false, 10.);
    assert!(sim.preview_guides().is_empty());
    assert_eq!(sim.preview_marks(), [296., 4., MARK_OPEN_GROUND]);
}

#[test]
fn a_slip_road_drawn_with_its_lane_turned_off_shows_no_lane_and_adds_none() {
    // Two lanes each way, 600 m east along the x axis.
    let lanes = Lanes::two_way(2);
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(-300.0, 0.0), graph.add_node(300.0, 0.0));
    let line = Bezier::straight(graph.node(west).pos, graph.node(east).pos);
    graph.add_segment_with(west, east, line, 14.0, lanes);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.road_lanes = Lanes::one_way(1);
    let (reach, speed) = (6.0, 14.0);
    // A slip road off its south side. Hovering shows a bar from the
    // kerb out. Once drawn, the lane goes 49 m west from the bar.
    let kerb = lanes.kerbs().0;
    sim.road_preview(0.0, kerb + 1.0, reach, true, false, speed);
    assert_eq!(sim.preview_slips(), [0.0, 0.0, 0.0, 1.0]);
    sim.road_click(0.0, kerb + 1.0, reach, true, false, speed);
    sim.road_preview(120.0, 50.0, reach, true, false, speed);
    assert!(sim.preview_note().contains("Slip road off, adds a lane"));
    assert_eq!(sim.preview_slip_speeds(), [14.]);
    let strip = sim.preview_slips();
    assert_eq!(&strip[..4], &[2.0, 0.0, 0.0, 1.0]);
    let middle = kerb + LANE_WIDTH / 2.0;
    assert!(strip[4].abs() < 0.001 && (strip[6] + 49.0).abs() < 0.001);
    assert_eq!((strip[5], strip[7]), (middle, middle));
    assert_eq!(sim.preview_marks().len(), 6);
    let path = sim.preview_slip_path();
    assert!((path[1] - middle).abs() < 0.001);
    assert!(path.iter().all(|value| value.is_finite()));

    // Without the extra lane the bar points into the kerb lane.
    sim.set_slip_lane(false);
    sim.road_preview(120.0, 50.0, reach, true, false, speed);
    assert_eq!(sim.preview_slips(), [0.0, 0.0, 0.0, -1.0]);
    assert!(sim.preview_note().contains("Slip road off, no lane"));
    assert!((sim.preview_slip_path()[1] - (kerb - LANE_WIDTH / 2.0)).abs() < 0.001);
    assert!(sim.road_click(120.0, 50.0, reach, true, false, speed));
    // The road is cut in two, and both pieces have the lanes it had.
    let graph = sim.world.graph();
    let roads: Vec<Lanes> = (graph.live_segments())
        .map(|road| graph.segment(road).lanes())
        .collect();
    assert_eq!(roads.len(), 3);
    assert_eq!(roads.iter().filter(|&&road| road == lanes).count(), 2);
}

#[test]
fn a_slip_lane_preview_follows_the_traffic_across_a_reversed_piece() {
    let mut graph = Graph::new();
    let [west, join, east] = [-300.0, -20.0, 300.0].map(|x| graph.add_node(x, 0.0));
    for to in [west, east] {
        let line = Bezier::straight(graph.node(join).pos, graph.node(to).pos);
        graph.add_segment_with(join, to, line, 14.0, Lanes::two_way(2));
    }
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.road_lanes = Lanes::one_way(1);
    // Joining westbound traffic on the north side.
    sim.road_click(120.0, -50.0, 6.0, true, false, 14.0);
    sim.road_preview(0.0, -8.0, 6.0, true, false, 14.0);
    let strip = sim.preview_slips();
    assert_eq!(&strip[..4], &[4.0, 1.0, 0.0, -1.0]);
    for (pair, x) in strip[4..]
        .as_chunks::<2>()
        .0
        .iter()
        .zip([0.0, -20.0, -20.0, -49.0])
    {
        assert!((pair[0] - x).abs() < 0.001 && (pair[1] + 2.5 * LANE_WIDTH).abs() < 0.001);
    }
    sim.road_preview(140.0, -90.0, 6.0, true, false, 14.0);
    assert!(sim.preview_slips().is_empty());
}

#[test]
fn both_ends_of_a_loop_show_their_own_slip_lane() {
    let mut sim = Sim::with(World::new(four_roads()), Town::new());
    sim.set_road_curve_mode(0);
    sim.road_lanes = Lanes::one_way(1);
    sim.road_click(100.0, 4.0, 6.0, true, false, 14.0);
    sim.road_preview(4.0, 103.0, 6.0, true, false, 14.0);
    let strips = sim.preview_slips();
    assert_eq!(strips.len(), 16, "{}", sim.preview_note());
    assert_eq!(&strips[..4], &[2.0, 0.0, 0.0, 1.0]);
    assert_eq!(&strips[8..12], &[2.0, 1.0, 1.0, 0.0]);
    assert!(strips[6] < strips[4] && strips[15] < strips[13]);
    let path = sim.preview_slip_path();
    assert!((path[1] - strips[5]).abs() < 0.001);
    assert!((path[path.len() - 2] - strips[12]).abs() < 0.001);
    assert!(sim.preview_note().ends_with("Exit +1 lane · Merge +1 lane"));
    sim.set_slip_lane(false);
    sim.road_preview(4.0, 103.0, 6.0, true, false, 14.0);
    assert!(
        sim.preview_note()
            .ends_with("Exit, no lane · Merge, no lane")
    );
}

#[test]
fn the_pieces_of_a_road_drawn_click_by_click_have_one_label() {
    let mut sim = Sim::with(World::new(Graph::new()), Town::new());
    let (reach, speed) = (6.0, 8.0);
    let click = |sim: &mut Sim, x: f32, y: f32| {
        sim.road_preview(x, y, reach, false, false, 8.0);
        sim.road_click(x, y, reach, false, false, speed)
    };
    // A road first, then another drawn in three pieces from its end.
    assert!(!click(&mut sim, 0.0, 0.0));
    assert!(click(&mut sim, 100.0, 0.0));
    sim.road_stop();
    assert_eq!(sim.new_roads().len(), 3);
    assert!(!click(&mut sim, 100.0, 0.0));
    assert!(click(&mut sim, 200.0, 0.0));
    assert!(click(&mut sim, 300.0, 0.0));
    assert!(click(&mut sim, 400.0, 0.0));
    assert_eq!(sim.new_roads().len(), 6);
    // A piece taken back and drawn again is still part of it.
    assert!(sim.undo());
    assert!(sim.road_drawing());
    assert!(click(&mut sim, 400.0, 50.0));
    assert_eq!(sim.new_roads().len(), 6);
    let new = sim.town.new_roads(sim.world.graph(), sim.world.tick());
    assert_eq!(new[1].roads.len(), 3);
}

#[test]
fn a_flipped_one_way_road_runs_to_its_first_click_and_the_flip_ends_with_the_road() {
    let mut sim = Sim::with(World::new(Graph::new()), Town::new());
    let click = |sim: &mut Sim, x: f32| sim.road_click(x, 0.0, 6.0, false, false, 8.0);
    // An empty town has not unlocked the one-way street.
    sim.road_lanes = Lanes::one_way(1);
    sim.set_road_flipped(true);
    assert!(!click(&mut sim, 0.0));
    // The preview runs the way of the traffic: from the pointer.
    sim.road_preview(100.0, 0.0, 6.0, false, false, 8.0);
    let line = sim.preview_line();
    assert_eq!((line[0], line[line.len() - 2]), (100.0, 0.0));
    // The flip can change until the first piece is built, and not after.
    sim.set_road_flipped(false);
    assert!(!sim.road_flipped());
    sim.set_road_flipped(true);
    assert!(click(&mut sim, 100.0));
    sim.set_road_flipped(false);
    assert!(sim.road_flipped() && !sim.road_can_flip());
    assert!(click(&mut sim, 200.0));
    let graph = sim.world.graph();
    for segment in graph.live_segments() {
        let road = graph.segment(segment);
        assert!(road.backward.is_empty());
        assert!(graph.node(road.to).pos.x < graph.node(road.from).pos.x);
    }
    // Stopping the road ends the flip.
    sim.road_stop();
    assert!(!sim.road_flipped());

    // So does a road that joins another: pulled out of the end of the
    // first, and back to its start. Out straight: the pointer is behind
    // the end of the road, where a bend would be a loop.
    sim.set_road_flipped(true);
    assert!(!click(&mut sim, 0.0));
    assert!(sim.road_click(100.0, 80.0, 6.0, false, true, 8.0));
    assert!(sim.road_flipped());
    assert!(click(&mut sim, 200.0));
    assert!(!sim.road_drawing());
    assert!(!sim.road_flipped());

    // And a road started and then lost to an undo.
    sim.set_road_flipped(true);
    assert!(!sim.road_click(0.0, 300.0, 6.0, false, false, 8.0));
    assert!(sim.undo());
    assert!(!sim.road_drawing());
    assert!(!sim.road_flipped());
}

#[test]
fn the_road_tool_holds_a_radius_from_one_road_to_the_next_until_it_is_turned_off() {
    let mut sim = Sim::with(World::new(Graph::new()), Town::new());
    let (reach, speed) = (6.0, 8.0);
    assert_eq!(sim.road_hold(), 0.0);
    // The keys for its steps do nothing while no radius is held.
    sim.step_road_hold(true);
    // Turned on with no bend in the preview: 30 m the first time.
    sim.set_road_hold(true, true);
    assert_eq!(sim.road_hold(), 30.0);
    sim.step_road_hold(true);
    sim.step_road_hold(true);
    assert_eq!(sim.road_hold(), 40.0);
    sim.step_road_hold(false);
    assert_eq!(sim.road_hold(), 35.0);

    // A street east, and on from its end: the road is the arc of the
    // radius held, wherever the pointer is on that side, and the note
    // says so.
    assert!(!sim.road_click(0.0, 0.0, reach, true, false, speed));
    assert!(sim.road_click(100.0, 0.0, reach, true, false, speed));
    sim.road_preview(150.0, 90.0, reach, true, false, speed);
    assert_eq!(sim.preview_note(), "84 m · Radius 35 m, 138°");
    // Shift, and Snap off, win over the hold for as long as they apply.
    sim.road_preview(150.0, 90.0, reach, true, true, speed);
    assert_eq!(sim.preview_note(), "103 m");
    sim.road_preview(150.0, 90.0, reach, false, false, speed);
    assert!(sim.preview_note().contains("Radius 59 m"));
    // It stays on when the road is built, and when it is stopped.
    assert!(sim.road_click(150.0, 90.0, reach, true, false, speed));
    sim.road_stop();
    assert_eq!(sim.road_hold(), 35.0);

    // Turned off, the road goes through the pointer again. Turned on
    // again with that bend in the preview, it holds the radius of the
    // bend. With no bend there, it holds the radius it held last.
    sim.set_road_hold(false, true);
    assert_eq!(sim.road_hold(), 0.0);
    assert!(!sim.road_click(0.0, 0.0, reach, false, false, speed));
    sim.road_preview(-60.0, 60.0, reach, false, false, speed);
    assert!(sim.preview_note().contains("Radius 60 m, 90°"));
    // Not from a preview that the player no longer has before them.
    sim.set_road_hold(true, false);
    assert_eq!(sim.road_hold(), 35.0);
    sim.set_road_hold(false, true);
    sim.set_road_hold(true, true);
    assert_eq!(sim.road_hold(), 60.0);
    sim.set_road_hold(false, true);
    sim.road_preview(-100.0, 0.0, reach, true, false, speed);
    sim.set_road_hold(true, true);
    assert_eq!(sim.road_hold(), 60.0);
    // Its steps stop at the tightest bend and at 500 m.
    for _ in 0..40 {
        sim.step_road_hold(false);
    }
    assert_eq!(sim.road_hold(), editor::MIN_RADIUS);
    for _ in 0..60 {
        sim.step_road_hold(true);
    }
    assert_eq!(sim.road_hold(), editor::MOST_HOLD);
}

#[test]
fn the_centre_of_a_roundabout_builds_matching_slip_roads_in_one_edit() {
    let mut sim = Sim::with(World::new(four_roads()), Town::new());
    sim.unlock_everything();
    sim.set_free_build(false);
    assert!(sim.roundabout_build(0., 0., 5., 1));
    let before = sim.world.graph().live_segments().count();
    let speed = 50.0 / 3.6;
    assert!(!sim.roundabout_slips_preview(0., 0., speed));
    sim.set_road_lanes(1, 0);
    assert!(!sim.roundabout_slips_preview(25., 0., speed));
    assert!(sim.roundabout_slips_preview(2., -2., speed));
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(sim.preview_note().contains("4 slip roads"));
    let preview = sim.preview_lines();
    assert_eq!(shapes(&preview, 1, 0), 4);
    assert_eq!(shapes(&sim.preview_slips(), 4, 0), 8);
    assert_eq!(sim.preview_marks().len(), 8 * 3);
    let cost = sim.preview_cost();
    assert!(cost > 0);
    assert_eq!(sim.world.graph().live_segments().count(), before);

    let money = sim.budget();
    sim.add_budget(cost - 1 - money);
    assert!(!sim.roundabout_slips_build(0., 0., speed));
    assert_eq!(sim.world.graph().live_segments().count(), before);
    sim.add_budget(1);
    assert!(
        sim.roundabout_slips_build(0., 0., speed),
        "{}",
        sim.preview_note()
    );
    assert_eq!(sim.budget(), 0);
    let graph = sim.world.graph();
    let ramps: Vec<_> = graph
        .live_segments()
        .filter(|&id| graph.segment(id).backward.is_empty() && !roundabout::is_ring(graph, id))
        .collect();
    assert_eq!(ramps.len(), 4);
    let first = &graph.segment(ramps[0]).curve;
    let mut line = preview.as_slice();
    for &id in &ramps {
        let road = graph.segment(id);
        let turn = road.curve.start().normalize();
        let start = first.start().normalize();
        let rotate = Vec2::new(start.dot(turn), start.perp_dot(turn));
        for t in [0., 0.25, 0.5, 0.75, 1.] {
            assert!(road.curve.point(t).distance(rotate.rotate(first.point(t))) < 0.01);
        }
        let lane = road.forward[0];
        let entry = graph
            .in_edges(road.from)
            .iter()
            .find_map(|&entry| graph.turn(entry, lane))
            .unwrap();
        assert_eq!(graph.turns(lane).len(), 1);
        let last = 2 * line[0] as usize;
        assert_eq!(&line[1..3], &entry.path.points()[0].to_array());
        assert_eq!(
            &line[last - 1..=last],
            &graph.turns(lane)[0]
                .path
                .points()
                .last()
                .unwrap()
                .to_array()
        );
        line = &line[last + 1..];
        assert!(
            ramps
                .iter()
                .any(|&next| graph.segment(next).from == road.to)
        );
    }
    let saved = sim.save();
    let mut loaded = Sim::load(&saved).unwrap();
    loaded.set_road_lanes(1, 0);
    assert!(loaded.roundabout_slips_preview(0., 0., speed));
    assert!(loaded.preview_note().contains("already here"));
    assert!(!sim.roundabout_slips_build(0., 0., speed));
    assert!(sim.undo());
    assert_eq!(sim.budget(), cost);
    assert_eq!(sim.world.graph().live_segments().count(), before);
    assert!(sim.redo());
    assert!(
        ramps
            .into_iter()
            .all(|id| sim.world.graph().segment_is_live(id))
    );
}

#[test]
fn matching_slips_keep_the_first_two_and_respect_the_lane_switch() {
    let mut sim = Sim::with(World::new(four_roads()), Town::new());
    sim.unlock_everything();
    assert!(sim.roundabout_build(0., 0., 5., 1));
    sim.set_road_lanes(1, 0);
    sim.set_slip_lane(false);
    for side in [-1., 1.] {
        sim.road_click(92. * side, -4. * side, 5., true, false, 14.);
        assert!(
            sim.road_click(4. * side, -92. * side, 5., true, false, 14.),
            "{}",
            sim.preview_note()
        );
    }
    let before: Vec<_> = sim.world.graph().live_segments().collect();
    assert!(sim.roundabout_slips_preview(0., 0., 14.));
    assert!(
        sim.preview_note().contains("2 slip roads"),
        "{}",
        sim.preview_note()
    );
    assert!(sim.roundabout_slips_build(0., 0., 14.));
    let graph = sim.world.graph();
    assert!(before.iter().all(|&id| graph.segment_is_live(id)));
    assert_eq!(graph.live_segments().count(), before.len() + 2);
    for id in graph.live_segments() {
        let road = graph.segment(id);
        if !road.backward.is_empty() {
            assert_eq!(road.lanes(), Lanes::two_way(1));
        } else if !roundabout::is_ring(graph, id) {
            assert!((road.curve.start().length() - 92.).abs() < 0.1);
            assert!((road.curve.end().length() - 92.).abs() < 0.1);
        }
    }
    assert!(sim.undo());
    assert_eq!(
        sim.world.graph().live_segments().collect::<Vec<_>>(),
        before
    );
}

#[test]
fn one_blocked_corner_stops_the_whole_set_of_slip_roads() {
    let mut graph = four_roads();
    let a = graph.add_node(-28., -28.);
    let b = graph.add_node(-54., -54.);
    graph.add_road(a, b, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    assert!(sim.roundabout_build(0., 0., 5., 1));
    sim.set_road_lanes(1, 0);
    let before = sim.road_changes();
    assert!(sim.roundabout_slips_preview(0., 0., 14.));
    assert!(!sim.preview_buildable());
    assert!(!sim.roundabout_slips_build(0., 0., 14.));
    assert_eq!(sim.road_changes(), before);
}

#[test]
fn bus_lane_preview_accounts_for_paint_and_keeps_each_side_independent() {
    let mut sim = Sim::game(World::new(Graph::new()), Town::new());
    sim.road_lanes = Lanes::two_way(2);
    sim.set_road_bus_lanes(1);
    let point = |sim: &mut Sim, x| sim.road_click(x, 0., 5., false, true, 14.);
    assert!(!point(&mut sim, 0.));
    sim.road_preview(100., 0., 5., false, true, 14.);
    assert_eq!(sim.preview_cost(), 210);
    assert!(!sim.preview_bus_lanes().is_empty());
    let start = sim.budget();
    assert!(point(&mut sim, 100.));
    sim.road_stop();
    assert_eq!(sim.budget(), start - 210);
    let segment = sim.world.graph().live_segments().next().unwrap();
    let sides = |sim: &Sim| sim.world.graph().segment(segment).lanes().bus;
    assert_eq!(sides(&sim), [true, false]);
    let other = &[50., -5.];
    sim.bus_lane_preview(other, 5.);
    assert_eq!(sim.preview_cost(), 10);
    assert!(sim.bus_lane_build(other, 5.));
    assert_eq!(sides(&sim), [true, true]);
    assert!(sim.undo());
    assert_eq!(sides(&sim), [true, false]);
    assert!(sim.redo());
    sim.bus_lane_preview(other, 5.);
    assert_eq!(sim.preview_cost(), -7);
    assert!(sim.bus_lane_build(other, 5.));
    assert_eq!(sides(&sim), [true, false]);
    sim.add_budget(-sim.budget());
    assert!(!sim.bus_lane_build(other, 5.));
    assert_eq!(sides(&sim), [true, false]);
    assert!(sim.preview_note().contains("$10"));
}

#[test]
fn bus_lane_crossing_only_highlights_new_lanes_and_warns_before_narrowing() {
    let mut sim = Sim::game(World::new(Graph::new()), Town::new());
    sim.road_lanes = Lanes::two_way(2);
    sim.set_road_bus_lanes(1);
    let point = |sim: &mut Sim, x, y| sim.road_click(x, y, 5., false, true, 14.);
    assert!(!point(&mut sim, -100., 0.));
    assert!(point(&mut sim, 100., 0.));
    sim.road_stop();
    assert!(!point(&mut sim, 0., -100.));
    sim.road_preview(0., 100., 5., false, true, 14.);
    let data = sim.preview_bus_lanes();
    let mut lanes = data.as_slice();
    let mut count = 0;
    while !lanes.is_empty() {
        let n = lanes[0] as usize;
        assert!(
            lanes[1..=3 * n]
                .as_chunks::<3>()
                .0
                .iter()
                .all(|p| p[0].abs() < 10.)
        );
        lanes = &lanes[1 + 3 * n..];
        count += 1;
    }
    assert_eq!(count, 2);
    assert!(point(&mut sim, 0., 100.));
    sim.road_stop();
    let graph = sim.world.graph();
    assert!(
        graph
            .live_segments()
            .all(|id| graph.segment(id).lanes().bus == [true, false])
    );
    sim.set_road_lanes(1, 1);
    sim.upgrade_preview(&[50., 0.], 5., 14.);
    assert!(
        sim.preview_note().contains("bus lane removed"),
        "{}",
        sim.preview_note()
    );
}

#[test]
fn added_bus_lane_fits_each_town_road_and_never_a_highway() {
    for road in sim::catalogue::ROADS {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(300., 0.);
        let line = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        let id = graph.add_segment_with(a, b, line, road.speed as f32 / 3.6, road.lanes);
        let mut sim = Sim::game(World::new(graph), Town::new());
        let before = sim.budget();
        let quote = sim.add_lane_preview(80., 3., 180., 3., 5., true);
        if road.area.outside_town() {
            assert!(quote.is_empty());
            assert!(sim.preview_note().contains("town road"));
            assert!(sim.add_lane_build(80., 3., 180., 3., 5., true).is_none());
            assert!(!sim.bus_lane_build(&[120., 3.], 5.));
            assert_eq!(sim.budget(), before);
            continue;
        }
        assert!(
            sim.preview_buildable(),
            "{} {}",
            road.name,
            sim.preview_note()
        );
        // The base cost covers the first two lanes, including on one-way streets.
        let price = if road.lanes == Lanes::one_way(1) {
            10
        } else {
            60
        };
        assert_eq!(quote[1], price as f32);
        assert!(sim.add_lane_build(80., 3., 180., 3., 5., true).is_some());
        assert_eq!(sim.budget(), before - price);
        let graph = sim.world.graph();
        let at = |x| {
            graph
                .segment(graph.nearest_segment(Vec2::new(x, 0.), 2.).unwrap().0)
                .lanes()
        };
        assert_eq!(at(55.), road.lanes);
        assert_eq!(at(210.), road.lanes);
        let widened = at(125.);
        assert_eq!(widened.bus, [true, false]);
        assert_eq!(widened.forward, road.lanes.forward + 1);
        assert_eq!(widened.offset(true, 1), road.lanes.offset(true, 0));
        let bay = graph.nearest_segment(Vec2::new(125., 0.), 2.).unwrap().0;
        let kerb = graph.segment(bay).forward[0];
        assert!(
            sim.turn_arrows()
                .chunks_exact(sim.floats_per_lane())
                .any(|arrow| arrow[0] == kerb.0 as f32 && arrow[5] == 32.)
        );
        assert_eq!(
            sim.junction_controls()
                .as_chunks::<6>()
                .0
                .iter()
                .filter(|control| control[0] == 7.)
                .count(),
            1
        );
        assert!(sim.undo());
        assert!(sim.world.graph().segment_is_live(id));
        assert_eq!(sim.budget(), before);
        assert!(sim.redo());
    }
}

#[test]
fn added_bus_lane_extends_without_widening_twice_and_can_leave_gaps() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(400., 0.);
    graph.add_road(a, b, 14.);
    let mut sim = Sim::game(World::new(graph), Town::new());
    for (a, b) in [(50., 120.), (110., 180.), (250., 320.)] {
        assert!(
            sim.add_lane_build(a, -4., b, -4., 5., true).is_some(),
            "{}",
            sim.preview_note()
        );
    }
    let graph = sim.world.graph();
    for x in [80., 145., 280.] {
        let road = graph.segment(graph.nearest_segment(Vec2::new(x, 0.), 2.).unwrap().0);
        assert_eq!(road.lanes().bus, [false, true]);
        assert_eq!(road.backward.len(), 2);
    }
    let gap = graph.segment(graph.nearest_segment(Vec2::new(210., 0.), 2.).unwrap().0);
    assert_eq!(gap.lanes(), Lanes::two_way(1));
    assert_eq!(
        sim.junction_controls()
            .as_chunks::<6>()
            .0
            .iter()
            .filter(|c| c[0] == 7.)
            .count(),
        2
    );
}

#[test]
fn added_bus_lane_preview_follows_the_ramp_in_travel_order() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node_at_level(300., 0., 1);
    graph.add_road(a, b, 14.);
    let mut sim = Sim::game(World::new(graph), Town::new());
    let quote = sim.add_lane_preview(80., -3., 180., -3., 5., true);
    let heights = sim.preview_heights();
    assert_eq!(heights.len(), quote[6] as usize + 1);
    assert!((heights[0] - 0.6).abs() < 0.01);
    assert_eq!(heights[1], 1.);
    assert_eq!(heights.last(), Some(&0.));
}

#[test]
fn holding_a_radius_overrides_short_turn_for_preview_and_build() {
    let draw = |mode| {
        let mut sim = Sim::with(World::new(Graph::new()), Town::new());
        sim.set_road_curve_mode(mode);
        assert!(!sim.road_click(0., 0., 6., true, false, 8.));
        assert!(sim.road_click(100., 0., 6., true, false, 8.));
        sim.set_road_hold(true, false);
        sim.step_road_hold(true);
        sim.road_preview(150., 90., 6., true, false, 8.);
        assert!(
            sim.preview_note().contains("Radius 35 m"),
            "{}",
            sim.preview_note()
        );
        assert!(sim.road_click(150., 90., 6., true, false, 8.));
        sim.road_line(1)
    };
    assert_eq!(draw(0), draw(1));
}

#[test]
fn road_targets_follow_extensions_and_undo() {
    let mut sim = Sim::new();
    for x in [90., 240., 460.] {
        sim.road_click(x, 425., 3., false, true, 10.);
    }
    sim.road_stop();
    let targets = sim.road_targets();
    assert_eq!(targets.len(), 12);
    assert_eq!([targets[0], targets[6]], [90., 460.]);
    assert!(sim.undo());
    let targets = sim.road_targets();
    assert_eq!(targets.len(), 12);
    assert_eq!([targets[0], targets[6]], [90., 240.]);
}

#[test]
fn one_way_target_points_along_traffic() {
    let mut sim = Sim::new();
    sim.unlock_everything();
    sim.road_lanes = Lanes::one_way(1);
    sim.road_click(460., 425., 3., false, true, 10.);
    sim.road_click(90., 425., 3., false, true, 10.);
    let targets = sim.road_targets();
    assert_eq!(targets.len(), 18);
    assert!(targets[15] < -0.99 && targets[17] > 360.);
}

#[test]
fn a_drag_handle_can_be_cleared_without_moving_the_pin() {
    let mut sim = Sim::with(World::new(Graph::new()), Town::new());
    sim.road_click(0., 0., 5., false, true, 8.);
    sim.street_corner(60., 40.);
    sim.road_preview(120., 0., 5., false, true, 8.);
    assert!(sim.preview_line().len() > 4);
    sim.clear_street_corner();
    sim.road_preview(120., 0., 5., false, true, 8.);
    assert_eq!(sim.preview_line(), [0., 0., 120., 0.]);
    assert!(sim.road_click(120., 0., 5., false, true, 8.));
    sim.road_stop();
    sim.road_click(150., 40., 5., false, true, 8.);
    sim.road_preview(170., 40., 5., false, true, 8.);
    assert_eq!(sim.parallel_gap(), None);
    sim.road_preview(20., 40., 5., false, true, 8.);
    assert_eq!(sim.parallel_gap(), Some(40));
}
