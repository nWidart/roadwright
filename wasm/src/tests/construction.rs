use super::*;

#[test]
fn the_road_tool_shows_the_homes_a_fast_road_would_be_loud_for() {
    let mut sim = demo_sim();
    let noisy = |sim: &mut Sim, forward, kmh: f32| {
        sim.set_road_lanes(forward, forward);
        assert!(!sim.road_click(225.0, 150.0, 6.0, true, false, kmh / 3.6));
        sim.road_preview(225.0, 300.0, 6.0, true, false, kmh / 3.6);
        sim.tool.stop();
        let buildings = sim.preview_buildings();
        let footprints = buildings.as_chunks::<6>().0.iter();
        let count = footprints.filter(|footprint| footprint[5] == 2.0).count();
        (count, sim.preview_note())
    };
    let (count, note) = noisy(&mut sim, 1, 30.0);
    assert_eq!(count, 0, "{note}");
    let (count, note) = noisy(&mut sim, 3, 70.0);
    assert!(count > 0, "{note}");
    assert!(
        note.ends_with(&format!(" · {} made noisy", town::count(count, "home"))),
        "{note}"
    );
}

#[test]
fn a_road_through_homes_shows_them_coming_down_and_undo_brings_them_back() {
    let mut sim = demo_sim();
    let before = standing(&sim);
    let (reach, speed) = (6.0, 8.0);
    // Across a block, through the buildings on its north and south
    // sides.
    assert!(!sim.road_click(225.0, 150.0, reach, true, false, speed));
    sim.road_preview(225.0, 300.0, reach, true, false, speed);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    let removed = removed(&sim);
    assert!(removed >= 2, "{removed} removed");
    let note = sim.preview_note();
    assert!(
        note.ends_with(&format!(" · {removed} buildings removed")),
        "{note}"
    );

    assert!(sim.road_click(225.0, 300.0, reach, true, false, speed));
    let after = standing(&sim);
    assert_eq!(after.len(), before.len() - removed);
    // The town finds nothing more on the road to pull down.
    for _ in 0..10 {
        sim.step();
    }
    assert_eq!(standing(&sim).len(), after.len());

    // One undo takes back the road and the buildings.
    assert!(sim.undo() && !sim.can_undo());
    assert_eq!(standing(&sim), before);
    assert!(sim.redo());
    assert_eq!(standing(&sim), after);
}

#[test]
fn a_grid_over_homes_shows_them_coming_down_and_undo_brings_them_back() {
    let mut sim = demo_sim();
    let before = standing(&sim);
    // One block of the town cut into four.
    let grid = (165.0, 165.0, 285.0, 285.0, 60.0, 6.0, true);
    sim.grid_preview(grid.0, grid.1, grid.2, grid.3, grid.4, grid.5, grid.6, 8.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    let removed = removed(&sim);
    assert!(removed > 0, "{}", sim.preview_note());
    assert!(sim.grid_build(grid.0, grid.1, grid.2, grid.3, grid.4, grid.5, grid.6, 8.0));
    assert_eq!(standing(&sim).len(), before.len() - removed);
    assert!(sim.undo() && !sim.can_undo());
    assert_eq!(standing(&sim), before);
}

#[test]
fn junction_changes_are_undone_one_at_a_time_in_order_with_road_edits() {
    let mut sim = demo_sim();
    let (reach, speed) = (6.0, 8.0);
    let node = sim.junction_at(150.0, 150.0, reach) as u32;
    let by_hand = |sim: &Sim| sim.light_plan(node).contains(r#""byHand":true"#);
    let phases = |sim: &Sim| sim.light_plan(node).matches(r#""name""#).count();
    // The road from the west into the next junction east.
    let approach = sim.approach_at(280.0, 150.0, reach);
    let (other, road) = (approach[0] as u32, approach[1] as u32);
    let links = sim.junction_links(other);

    sim.set_lights(node, true);
    let worked_out = phases(&sim);
    sim.phase_add(node);
    assert!(by_hand(&sim) && phases(&sim) == worked_out + 1);
    sim.set_sign(other, road, 2);
    assert!(sim.junction_connect(links[0], links[1], false));
    // A road into the junction with lights: the phases set by hand no
    // longer fit, and are worked out again.
    assert!(!sim.road_click(150.0, 150.0, reach, true, false, speed));
    assert!(sim.road_click(300.0, 300.0, reach, true, false, speed));
    assert!(!by_hand(&sim));
    // Setting what is there already is no change to undo.
    let changes = sim.done.len();
    sim.set_sign(other, road, 2);
    assert_eq!(sim.done.len(), changes);

    // The road, and the phases set by hand fit again.
    assert!(sim.undo());
    assert!(by_hand(&sim) && phases(&sim) == worked_out + 1);
    // The connection.
    assert!(sim.undo());
    assert_eq!(sim.junction_links(other), links);
    // The sign.
    assert!(sim.undo());
    assert_eq!(sim.sign_at(other, road), 0);
    // The phase added.
    assert!(sim.undo());
    assert!(!by_hand(&sim) && phases(&sim) == worked_out);
    // The lights.
    assert!(sim.undo());
    assert!(!sim.has_lights(node) && !sim.can_undo());

    for _ in 0..5 {
        assert!(sim.redo());
    }
    assert!(!sim.can_redo());
    assert!(sim.has_lights(node) && sim.sign_at(other, road) == 2);
    assert_ne!(sim.junction_links(other), links);
    assert!(!by_hand(&sim));
}

#[test]
fn a_car_or_a_home_can_be_picked_and_tells_about_its_person() {
    let mut sim = demo_sim();
    assert!(sim.clock().starts_with("Day 1, 06:00"), "{}", sim.clock());
    assert!(sim.town_status().contains(" people · "));
    assert_eq!(sim.inspect(), "");
    while sim.vehicle_count() == 0 {
        sim.step();
    }
    let (x, y) = (sim.frame[0], sim.frame[1]);
    assert!(sim.pick(x, y, 3.0));
    let told = sim.inspect();
    assert!(told.contains("Driving to "), "{told}");
    let route = sim.inspect_route();
    assert!(route.len() >= 4);
    assert!((route[0] - x).abs() < 0.01 && (route[1] - y).abs() < 0.01);
    let marks = sim.inspect_marks();
    let here = &marks[marks.len() - 3..];
    assert_eq!(here, [x, y, MARK_HERE]);
    assert_eq!(marks[2], MARK_HOME);

    // Picking their home twice goes on to someone else who lives there,
    // or comes back to them if they live alone.
    let (home_x, home_y) = (marks[0], marks[1]);
    assert!(sim.pick(home_x, home_y, 3.0));
    assert!(sim.pick(home_x, home_y, 3.0));
    assert_ne!(sim.inspect(), "");
    // Open ground: nothing to pick.
    assert!(!sim.pick(-500.0, -500.0, 3.0));
    assert_eq!(sim.inspect(), "");
    assert!(sim.inspect_marks().is_empty() && sim.inspect_route().is_empty());
}

#[test]
fn motorway_build_and_move_previews_explain_why_the_click_will_fail() {
    let mut graph = Graph::new();
    for (y, speed) in [(0., 120.), (100., 90.)] {
        let [a, b] = [0., 300.].map(|x| graph.add_node(x, y));
        graph.add_road(a, b, speed / 3.6);
    }
    let mut sim = Sim::with(World::new(graph), Town::new());
    let model = Model::SmallResidential.index();
    assert!(sim.build_place(80., 110., model) && sim.build_end());
    let before = sim.buildings();
    let id = sim
        .town
        .building_at(Vec2::new(before[0], before[1]))
        .unwrap()
        .to_bits()
        .to_string();

    assert_eq!(sim.build_preview(100., 11., model)[5], 0.);
    assert!(sim.build_note().contains("motorway"));
    assert!(!sim.build_place(100., 11., model) && !sim.build_end());
    assert_eq!(sim.move_preview(&id, 100., 11.)[5], 0.);
    assert!(sim.build_note().contains("motorway"));
    assert!(!sim.move_building(&id, 100., 11.));
    assert_eq!(sim.buildings(), before);
    assert_eq!(sim.move_preview(&id, 150., 110.)[5], 1.);
    assert!(sim.build_note().is_empty());
}

#[test]
fn motorway_upgrade_and_undo_switch_driveways_even_when_the_plot_stays_put() {
    let mut graph = Graph::new();
    for y in [0., 36.] {
        let [a, b] = [0., 300.].map(|x| graph.add_node(x, y));
        graph.add_road(a, b, 10.);
    }
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    sim.set_free_build(true);
    let home = Model::SmallResidential.index();
    assert!(sim.build_place(100., 10., home) && sim.build_end());
    let before = sim.buildings();
    let id = sim
        .town
        .building_at(Vec2::new(before[0], before[1]))
        .unwrap();
    let road = |sim: &Sim| {
        sim.town
            .entities()
            .get::<&Building>(id)
            .unwrap()
            .door
            .segment
    };
    assert_eq!(road(&sim), SegmentId(0));
    sim.demolish(0);
    assert_eq!(road(&sim), SegmentId(1));
    assert!(sim.undo());
    assert_eq!(road(&sim), SegmentId(0));
    sim.set_road_lanes(2, 0);
    assert!(
        sim.upgrade_build(&[150., 0.], 5., 120. / 3.6),
        "{}",
        sim.preview_note()
    );
    assert_eq!(road(&sim), SegmentId(1));
    assert!(sim.undo());
    assert_eq!(road(&sim), SegmentId(0));
    assert_eq!(sim.buildings(), before);
    assert!(sim.redo());
    assert_eq!(road(&sim), SegmentId(1));
}
