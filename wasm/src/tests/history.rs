use super::*;

#[test]
fn frame_has_one_row_per_vehicle_and_remembers_the_previous_position() {
    let mut sim = demo_sim();
    let mut moved = 0;
    for _ in 0..3000 {
        let before = positions(&sim);
        sim.step();
        assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);

        let rows = sim.frame.as_chunks::<FLOATS_PER_VEHICLE>().0;
        let motion = sim.vehicle_motion();
        assert_eq!(motion.len(), rows.len() * 5);
        for (row, native) in rows.iter().zip(motion.as_chunks::<5>().0) {
            assert_eq!(*native, [row[2], row[3], row[9], row[11], row[12]]);
        }
        for (id, row) in ids(&sim).into_iter().zip(rows) {
            let now = [row[0], row[1], row[4], row[7]];
            let previous = [row[2], row[3], row[9], row[10]];
            match before.get(&id) {
                Some(&was) => {
                    assert_eq!(previous, was, "vehicle {id:?} at {} s", sim.time());
                    moved += (now[..2] != previous[..2]) as u32;
                }
                None => assert_eq!(previous, now, "new vehicle {id:?}"),
            }
        }
    }
    assert!(moved > 10_000, "vehicles barely moved: {moved}");
}

#[test]
fn building_and_undoing_while_traffic_runs_keeps_the_frame_in_step() {
    let mut sim = demo_with_space();
    for _ in 0..600 {
        sim.step();
    }
    // A new street across the middle of the town, corner to corner of a
    // block, crossing nothing.
    let (reach, speed) = (6.0, 8.0);
    sim.road_preview(150.0, 150.0, reach, true, false, 8.0);
    assert_eq!(sim.preview_marks(), [150.0, 150.0, MARK_JUNCTION]);
    assert!(!sim.road_click(150.0, 150.0, reach, true, false, speed));
    sim.road_preview(300.0, 300.0, reach, true, false, 8.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(
        sim.preview_note().starts_with("212 m"),
        "{}",
        sim.preview_note()
    );
    assert!(sim.road_click(300.0, 300.0, reach, true, false, speed));
    assert!(!sim.road_drawing());
    let changes = sim.road_changes();
    // It is labelled as new, half way along.
    let label = sim.new_roads();
    assert_eq!(label.len(), 3);
    assert!(Vec2::new(label[0], label[1]).distance(Vec2::splat(225.0)) < 1.0);
    let nobody = "No recorded trips yet.";
    assert_eq!(sim.new_road_notes(), [nobody]);

    // Then one that cuts streets in two under the traffic on them.
    assert!(!sim.road_click(75.0, 200.0, reach, true, false, speed));
    sim.road_preview(680.0, 200.0, reach, true, false, 8.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(sim.road_click(680.0, 200.0, reach, true, false, speed));
    assert!(sim.road_changes() > changes);
    // A road of its own. The streets it cut are not new, but the first
    // road, which it cut, is still all of the first.
    assert_eq!(sim.new_roads().len(), 6);
    assert_eq!(sim.new_road_notes(), [nobody, nobody]);
    let new = sim.town.new_roads(sim.world.graph(), sim.world.tick());
    let cut = |x: f32, y: f32| SegmentId(sim.road_at(x, y, reach) as u32);
    assert!(new[0].roads.contains(&cut(160.0, 160.0)));
    assert!(new[0].roads.contains(&cut(250.0, 250.0)));
    assert!(new[1].roads.contains(&cut(500.0, 200.0)));
    let graph = sim.world.graph();
    let middles = |road: &town::NewRoad| -> Vec<Vec2> {
        (road.roads.iter())
            .filter(|&&piece| graph.segment_is_live(piece))
            .map(|&piece| graph.segment(piece).centre.middle())
            .collect()
    };
    assert!(
        middles(&new[0])
            .iter()
            .all(|middle| (middle.x - middle.y).abs() < 1.0)
    );
    assert!(
        middles(&new[1])
            .iter()
            .all(|middle| (middle.y - 200.0).abs() < 1.0)
    );
    for _ in 0..600 {
        sim.step();
        assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);
    }
    let road = sim.road_at(200.0, 200.0, reach);
    assert!(road >= 0);
    sim.demolish(road as u32);
    assert!(sim.undo() && sim.undo() && sim.undo());
    assert!(!sim.can_undo() && sim.can_redo());
    let mut most_cars = 0;
    for _ in 0..600 {
        sim.step();
        assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);
        most_cars = most_cars.max(sim.vehicle_count());
    }
    assert!(most_cars > 0);
}

#[test]
fn roads_and_buildings_are_undone_in_the_order_they_were_changed() {
    let mut sim = demo_sim();
    assert!(!sim.can_undo());
    let buildings = sim.buildings();
    assert!(
        buildings.len() / 4 > 50,
        "{} buildings",
        buildings.len() / 4
    );

    // A café on the ring road, a road built, and a row of cottages in
    // one stroke.
    assert!(sim.build_place(40.0, -20.0, 3) && sim.build_end());
    let with_cafe = sim.buildings();
    assert!(!sim.road_click(850.0, 300.0, 6.0, true, false, 8.0));
    assert!(sim.road_click(850.0, 550.0, 6.0, true, false, 8.0));
    sim.road_stop();
    let roads = sim.roads();
    for place in 0..8 {
        sim.build_place(834.0, 320.0 + 30.0 * place as f32, 0);
    }
    assert!(sim.build_end());
    let with_row = sim.buildings();
    assert!(with_row.len() >= with_cafe.len() + 3 * 4);
    // A stroke that builds nothing leaves nothing to undo.
    assert!(!sim.build_place(-500.0, -500.0, 0) && !sim.build_end());

    assert!(sim.undo());
    assert_eq!(sim.buildings(), with_cafe);
    assert_eq!(sim.roads(), roads);
    assert!(sim.undo());
    assert_ne!(sim.roads(), roads);
    assert_eq!(sim.buildings(), with_cafe);
    assert!(sim.undo() && !sim.undo());
    assert_eq!(sim.buildings(), buildings);
    assert!(sim.redo() && sim.redo() && sim.redo() && !sim.redo());
    assert_eq!(sim.roads(), roads);
    assert_eq!(sim.buildings().len(), with_row.len());
}

#[test]
fn a_grid_and_a_parallel_road_are_previewed_built_and_undone_in_one_step() {
    let mut sim = demo_sim();
    let roads = sim.roads();
    // Out to the east of the town.
    sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, 6.0, true, 8.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(sim.preview_note().starts_with("3 × 3 blocks of 40 m · "));
    assert_eq!(shapes(&sim.preview_lines(), 1, 0), 8);
    assert!(sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, 6.0, true, 8.0));
    let with_grid = sim.roads();
    assert!(sim.undo());
    assert_eq!(sim.roads(), roads);
    assert!(!sim.can_undo());
    assert!(sim.redo());
    assert_eq!(sim.roads(), with_grid);

    // Beside the north side of the ring road, outside the town.
    sim.parallel_preview(300.0, -30.0, 40.0, 8.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(sim.preview_note().starts_with("40 m apart · "));
    assert!(sim.parallel_build(300.0, -30.0, 40.0, 8.0));
    assert!(sim.undo());
    assert_eq!(sim.roads(), with_grid);
}

#[test]
fn road_history_cannot_demolish_a_home_that_appeared_after_the_edit() {
    for redo in [false, true] {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(300., 0.);
        graph.add_road(a, b, 10.);
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.unlock_everything();
        sim.road_click(150., 0., 6., true, true, 8.);
        assert!(sim.road_click(150., 120., 6., true, true, 8.));
        sim.road_stop();
        if redo {
            assert!(sim.undo());
        } else {
            sim.demolish(sim.road_at(150., 75., 6.) as u32);
        }
        // Like automatic growth, put a home here without recording a player edit.
        assert!(sim.build_place(150., 15., 0));
        sim.town.end_stroke();
        let before = sim.save();
        assert!(!if redo { sim.redo() } else { sim.undo() });
        assert!(sim.build_note().contains("building"));
        assert_eq!(before, sim.save());
        assert!(if redo { sim.can_redo() } else { sim.can_undo() });
    }
}

#[test]
fn repair_evidence_is_local_to_a_generated_session() {
    let mut sim = demo_with_space();
    sim.set_deck_enabled(true);
    sim.set_generated_play(true);
    for _ in 0..steps_per_day() {
        sim.step();
    }
    let node = sim.junction_at(150., 150., 6.);
    assert!(node >= 0);
    sim.set_lights(node as u32, !sim.has_lights(node as u32));
    assert!(sim.town.repair().unwrap().missing > 0);
    assert!(sim.undo());
    assert!(sim.redo());
    assert_eq!(sim.town.repair().unwrap().matched, 0);
    for _ in 0..steps_per_day() {
        sim.step();
    }
    assert!(sim.town.repair().unwrap().matched > 0);
    let mut copy = Sim::from_bytes(&sim.save()).unwrap();
    copy.set_generated_play(true);
    assert!(copy.town.repair().is_none());
    assert!(copy.town.rush(copy.world.graph()).is_none());
    let mut other = Sim::made_up(0);
    other.set_generated_play(true);
    assert!(other.town.repair().is_none());
    sim.set_generated_play(false);
    assert!(sim.road_report().is_empty());
}
