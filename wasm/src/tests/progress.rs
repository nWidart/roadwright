use super::*;

fn one_ways(sim: &Sim) -> Vec<Vec<Vec2>> {
    let graph = sim.world.graph();
    graph
        .live_segments()
        .map(|id| graph.segment(id))
        .filter(|road| road.backward.is_empty())
        .flat_map(|road| road.edges())
        .map(|id| graph.edge(id).path.points().to_vec())
        .collect()
}

#[test]
fn a_two_lane_roundabout_waits_for_two_lane_one_way_roads() {
    let graph = four_roads();
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.world.budget_mut().set_free(true);
    assert_eq!(sim.roundabout_unlocks_at(0), 0);
    assert_eq!(sim.roundabout_unlocks_at(1), 0);
    assert_eq!(sim.roundabout_unlocks_at(2), sim.road_unlocks_at(2, 0));
    assert!(sim.roundabout_unlocks_at(2) > 1);
    assert!(
        !sim.roundabout_build(0.0, 0.0, 5.0, 2),
        "built while locked"
    );
    sim.unlock_everything();
    assert!(sim.roundabout_build(0.0, 0.0, 5.0, 2));
}

#[test]
fn a_roundabout_upgraded_to_avenues_keeps_a_one_way_ring() {
    // Four roads that meet at the origin, and a roundabout there.
    let graph = four_roads();
    let radius = roundabout::plan(&graph, Vec2::ZERO, 5.0, roundabout::Size::Medium).radius;
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    assert!(sim.roundabout_build(0.0, 0.0, 5.0, 1));
    let before = one_ways(&sim).len();
    let round: Vec<f32> = (0..=200)
        .map(|step| {
            radius * Vec2::from_angle(0.4 - 1.9 * std::f32::consts::PI * step as f32 / 200.0)
        })
        .flat_map(|point| [point.x, point.y])
        .collect();

    sim.set_road_lanes(2, 2);
    sim.upgrade_preview(&round, 6.0, 14.0);
    assert!(sim.preview_buildable(), "{}", sim.preview_note());
    assert!(
        sim.preview_note()
            .contains("one-way, 1 lane → one-way, 2 lanes")
    );
    // The preview shows each piece of ring as wide as it will be, and
    // one-way.
    let kinds = sim.preview_line_kinds();
    assert_eq!(kinds.len(), 2 * 4);
    let wide = Lanes::one_way(2).width();
    assert!(
        kinds
            .as_chunks::<2>()
            .0
            .iter()
            .all(|&kind| kind == [wide, 1.0])
    );
    assert!(sim.upgrade_build(&round, 6.0, 14.0));

    // Twice as many one-way lanes, all going round anticlockwise: with
    // y down, the angle round the middle falls.
    let lanes = one_ways(&sim);
    assert_eq!(lanes.len(), 2 * before);
    for lane in &lanes {
        for pair in lane.windows(2) {
            assert!(pair[0].perp_dot(pair[1] - pair[0]) < 0.0, "{lane:?}");
        }
    }
    // And no line down the middle of the ring.
    for (head, points) in forks::tests::lines(&sim.markings(), 3, 2) {
        let on_ring = points
            .iter()
            .all(|p| (p.truncate().length() - radius).abs() < 6.0);
        assert!(
            !(head[1] == MARKING_CENTRE && on_ring),
            "a centre line on the ring"
        );
    }
}

#[test]
fn unlocking_everything_reaches_every_milestone_and_is_kept() {
    let mut sim = Sim::new();
    assert!(!sim.next_unlocks().is_empty());
    sim.set_road_level(1);
    assert_eq!(sim.road_level(), 0, "raised roads are locked");

    sim.unlock_everything();
    assert!(sim.next_unlocks().is_empty());
    assert_eq!(sim.progress()[2], 0.0, "no milestone is left");
    assert_eq!(sim.road_unlocks_at(3, 0), 4);
    sim.set_road_lanes(3, 0);
    sim.set_road_level(1);
    assert_eq!(sim.road_level(), 1);

    // A town saved and opened again has everything still.
    let sim = Sim::load(&sim.save()).unwrap();
    assert!(sim.next_unlocks().is_empty());
}

#[test]
fn the_hamlet_starts_at_level_one_with_one_way_streets_and_a_deck() {
    let mut sim = Sim::new();
    assert_eq!(sim.city_level(), 1);
    assert!(sim.deck_enabled());
    assert_eq!(sim.next_unlocks(), vec!["Avenue", "Two-lane one-way"]);
    assert_eq!(sim.road_unlocks_at(1, 0), 0);
    assert_eq!(sim.road_unlocks_at(2, 2), 2);
    assert_eq!(sim.model_unlocks_at(Model::SmallResidential.index()), 0);
    assert_eq!(sim.model_unlocks_at(Model::LargeResidential.index()), 0);

    // The map starts with no roads: the player lays the first ones.
    assert_eq!(sim.world.graph().live_segments().count(), 0);
    assert!(sim.road_slowness().is_empty());
    assert!(one_ways(&sim).is_empty());

    // A one-way street inside the starting tile, west to east.
    sim.set_road_lanes(1, 0);
    sim.road_click(20.0, 680.0, 5.0, false, false, 30.0 / 3.6);
    assert!(sim.road_click(140.0, 680.0, 5.0, false, false, 30.0 / 3.6));
    let lanes = one_ways(&sim);
    assert_eq!(lanes.len(), 1);
    let (first, last) = (lanes[0][0].x, lanes[0].last().unwrap().x);
    assert!(first < last, "it runs west to east");
    assert_eq!(shapes(&sim.lanes(), 1, 0), 1);
    assert_eq!(sim.road_slowness().len(), 1);
}

#[test]
fn the_town_says_it_has_stopped_growing_when_it_has_no_jobs_to_offer() {
    let mut sim = Sim::new();
    sim.set_deck_enabled(false);
    sim.town.settle(sim.world.graph(), 100);
    assert_eq!(sim.progress()[7], 0.0);
    assert!(
        sim.town_status()
            .ends_with("Not growing: build a place of work")
    );
}

#[test]
fn wider_roads_are_built_once_unlocked_and_a_grid_is_built_of_them() {
    let mut sim = Sim::new();
    assert_eq!(sim.road_unlocks_at(1, 1), 0);
    assert_eq!(sim.road_unlocks_at(2, 2), 2);
    assert_eq!(sim.road_unlocks_at(3, 3), 4);
    assert_eq!(sim.road_unlocks_at(2, 0), 2);
    assert_eq!(sim.road_unlocks_at(3, 0), 4);
    assert_eq!(sim.road_type_unlocks_at(1), 2);
    assert_eq!(sim.road_type_unlocks_at(0), 0);
    assert_eq!(sim.road_type_unlocks_at(3), 0);
    assert_eq!(sim.road_type_unlocks_at(4), 0);
    assert_eq!(sim.road_type_unlocks_at(7), 3, "the country road");
    assert_eq!(sim.road_type_unlocks_at(8), 3);
    assert_eq!(sim.road_type_unlocks_at(9), 4);
    assert_eq!(sim.road_type_unlocks_at(10), 5);
    assert_eq!(sim.road_type_unlocks_at(11), 5);
    sim.set_road_lanes(3, 3);
    assert_eq!(sim.road_lanes, Lanes::default());
    sim.set_road_lanes(1, 0);
    assert_eq!(sim.road_lanes, Lanes::one_way(1));

    let mut sim = demo_sim();
    sim.set_road_lanes(3, 3);
    let before = sim.world.graph().live_segments().count();
    assert!(sim.grid_build(800.0, 280.0, 960.0, 440.0, 80.0, 6.0, true, 70.0 / 3.6));
    let graph = sim.world.graph();
    let wide = graph
        .live_segments()
        .filter(|&segment| graph.segment(segment).lanes() == Lanes::two_way(3))
        .count();
    assert!(wide >= graph.live_segments().count() - before, "{wide}");
}

#[test]
fn the_game_starts_in_a_hamlet_and_buildings_are_put_up_and_pulled_down() {
    assert_eq!(shapes(&Sim::new().lanes(), 1, 0), 0);
    let mut sim = hamlet_sim();
    assert_eq!(shapes(&sim.lanes(), 1, 0), 10);
    assert_eq!(sim.buildings().len(), 0);
    let homes = sim.deck_counts()[0];
    assert!(homes >= 4);

    assert_eq!(model_count(), 16);
    assert_eq!(
        (model_name(15), model_kind(15)),
        ("Steel mill".to_string(), 3)
    );
    assert!(model_facts(15).contains("Iron ore → Steel"));
    assert_eq!(model_key(12), "fishing_harbour");
    assert_eq!(resource_name(0), "Grain");
    assert_eq!(resource_name(99), "");
    assert!(set_tuning("levels", "{}").contains("missing field"));
    assert_eq!(freight_load_time(3), 40.0);
    assert_eq!(model_size(15), [72.0, 52.0]);
    assert_eq!(model_name(16), "");

    assert_eq!(road_type_count(), 12);
    assert_eq!(road_group_count(), 3);
    assert_eq!(
        (road_type_name(1), road_type_group(1), road_type_speed(1)),
        ("Avenue".to_string(), 0, 50)
    );
    assert_eq!(road_type_lanes(1), [2, 2]);
    assert_eq!((road_type_group(5), road_type_lanes(5)), (1, vec![2, 0]));
    assert_eq!(road_group_name(1), "One-way");
    let kind = |road| (road_type_name(road), road_type_speed(road));
    assert_eq!(road_group_name(2), "Highways");
    assert_eq!(kind(7), ("Country road".to_string(), 90));
    assert_eq!(kind(10), ("Motorway".to_string(), 120));
    for (index, speed, lanes) in [(8, 90, 2), (9, 90, 3), (10, 120, 2), (11, 120, 3)] {
        assert_eq!(road_type_group(index), 2);
        assert_eq!(road_type_speed(index), speed);
        assert_eq!(road_type_lanes(index), [lanes, 0]);
    }
    assert_eq!((road_type_group(8), road_type_lanes(8)), (2, vec![2, 0]));
    assert_eq!(road_type_name(12), "");
    assert_eq!(kind(3), ("One-way street".to_string(), 30));
    assert_eq!(kind(4), ("Slip road".to_string(), 50));
    assert_eq!(road_type_lanes(4), road_type_lanes(3));
    assert_eq!(road_type_group(4), 1);

    let (x, y) = (120.0, 520.0);
    let preview = sim.build_preview(x, y, 0);
    assert_eq!(preview.len(), 14);
    assert_eq!((preview[3], preview[4], preview[5]), (24.0, 20.0, 1.0));
    assert_eq!(sim.build_note(), "");
    assert!(sim.build_place(x, y, 0));
    assert_eq!(sim.deck_counts()[0], homes - 1);
    assert_eq!(sim.build_preview(x, y, 0)[5], 0.0);
    assert_eq!(sim.build_note(), "Something stands here already.");
    assert!(!sim.build_place(x, y, 0));
    assert!(sim.build_preview(700.0, 100.0, 0).is_empty());
    assert_eq!(sim.build_note(), "Put it beside a road.");
    assert!(sim.build_end() && !sim.build_end());
    assert_eq!(sim.buildings().len(), 6);
    let there = sim.building_at(preview[0], preview[1]);
    assert_eq!(there[..5], preview[..5]);
    assert_eq!(there[5], 0.0);

    assert!(sim.demolish_building(preview[0], preview[1]));
    assert!(!sim.demolish_building(preview[0], preview[1]));
    assert_eq!(sim.buildings().len(), 0);
    assert_eq!(sim.deck_counts()[0], homes);
    assert!(sim.undo());
    assert_eq!(sim.buildings().len(), 6);
    assert_eq!(sim.deck_counts()[0], homes - 1);
    assert!(sim.undo() && !sim.undo());
    assert_eq!(sim.buildings().len(), 0);
    assert!(sim.redo() && sim.redo() && !sim.redo());
    assert_eq!(sim.buildings().len(), 0);
}

#[test]
fn panel_mission_card_keeps_the_flat_arrays_and_null_challenge() {
    let mut sim = Sim::new();
    let card: serde_json::Value = serde_json::from_str(&sim.mission_card()).unwrap();
    assert_eq!(card["numbers"], serde_json::json!(sim.mission_numbers()));
    assert_eq!(card["numbers"].as_array().unwrap().len(), 16);
    assert_eq!(
        card["penalties"],
        serde_json::json!(sim.mission_penalties())
    );
    assert_eq!(card["badge"], sim.mission_badge());
    assert!(card["challenge"]["done"].is_boolean());
    assert!(card["waiting"].is_array());

    sim.unlock_everything();
    let card: serde_json::Value = serde_json::from_str(&sim.mission_card()).unwrap();
    assert_eq!(card.get("challenge"), Some(&serde_json::Value::Null));
}
