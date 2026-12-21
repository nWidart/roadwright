use super::*;

#[test]
fn every_lane_has_a_line_and_a_delay_and_busy_ones_lose_time() {
    let mut sim = demo_sim();
    let lanes = shapes(&sim.lanes(), 1, 0);
    // Two lanes to each of the sixty roads of the demo town.
    assert_eq!(lanes, 120);
    assert!(sim.lane_delays().iter().all(|&delay| delay == 0.0));

    // 9 am on the second day, once most residents have a shift.
    for _ in 0..steps_per_day() + steps_per_day() / 8 {
        sim.step();
    }
    let delays = sim.lane_delays();
    assert_eq!(delays.len(), lanes);
    let slow = delays.iter().filter(|&&delay| delay > 2.0).count();
    assert!(slow >= 3, "only {slow} lanes lost time: {delays:?}");
    assert!(delays.iter().all(|&delay| (0.0..600.0).contains(&delay)));
}

#[test]
fn the_worst_junctions_of_the_demo_town_come_worst_first() {
    let mut sim = demo_sim();
    assert!(sim.worst_junctions(5).is_empty());

    // Into the thick of the morning rush hour.
    for _ in 0..3000 {
        sim.step();
    }
    let worst = sim.worst_junctions(5);
    assert_eq!(worst.len() % 4, 0);
    let lost: Vec<f32> = worst.chunks(4).map(|junction| junction[3]).collect();
    assert!(!lost.is_empty() && lost.len() <= 5, "{worst:?}");
    assert!(lost.windows(2).all(|pair| pair[0] >= pair[1]), "{lost:?}");
}

#[test]
fn advice_follows_a_live_queue_and_expires_when_its_road_goes() {
    let mut graph = Graph::new();
    let centre = graph.add_node(0., 0.);
    let mut arm = |x, y, speed| {
        let end = graph.add_node(x, y);
        graph.add_road(end, centre, speed)
    };
    let (west, left) = arm(-200., 0., 13.9);
    let (_, east) = arm(200., 0., 13.9);
    let (south, _) = arm(0., 200., 8.3);
    let (_, ahead) = arm(0., -200., 8.3);
    let mut world = World::new(graph);
    world.sign_every_junction();
    let mut sim = Sim::with(world, Town::new());
    assert!(sim.queue_advice().is_none());
    for tick in 0..1800 {
        let _ = sim.world.spawn(vec![west, east]);
        if tick % 80 == 0 {
            let _ = sim
                .world
                .spawn(vec![south, if tick % 160 == 0 { left } else { ahead }]);
        }
        sim.world.step();
    }
    let before = sim.save();
    let report = sim.queue_advice().expect("side road blocked");
    assert_eq!(report.node, centre.0);
    assert!(report.evidence.contains("south"), "{}", report.evidence);
    assert!(report.idea.contains("turn lane"), "{}", report.idea);
    assert_eq!(before, sim.save());
    sim.demolish(sim.world.graph().edge(south).segment.0);
    assert!(sim.queue_advice().is_none());
}

#[test]
fn environment_feeds_follow_generated_web_play_and_live_geometry() {
    let (graph, road) = bend_wider_outside(0);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.set_deck_enabled(true);
    assert!(sim.environment_roads().is_empty());
    sim.set_generated_play(true);
    let roads = sim.environment_roads();
    let points = sim.world.graph().segment(road).centre.points();
    assert!(roads[0] > 0. && roads[0] <= 0.045);
    assert_eq!(roads[2] as usize, points.len());
    assert_eq!(
        &roads[3..],
        points.iter().flat_map(|p| p.to_array()).collect::<Vec<_>>()
    );
    sim.set_deck_enabled(false);
    assert!(sim.environment_roads().is_empty());
    let mut sim = demo_with_space();
    sim.set_deck_enabled(true);
    sim.set_generated_play(true);
    let sources = sim.environment_sources();
    assert!(!sources.is_empty() && sources.len().is_multiple_of(6));
    let mut copy = Sim::from_bytes(&sim.save()).unwrap();
    assert!(copy.environment_sources().is_empty());
    copy.set_generated_play(true);
    assert_eq!(copy.environment_sources(), sources);
    for mut scenario in [Sim::new(), Sim::scenario("freight").unwrap()] {
        if !scenario.scenario_name().is_empty() {
            scenario.set_generated_play(true);
        }
        assert!(scenario.environment_sources().is_empty());
        assert!(scenario.environment_roads().is_empty());
    }
}

#[test]
fn environment_reach_excludes_the_zero_strength_boundary() {
    let mut graph = Graph::new();
    let [a, b] = [0., 500.].map(|x| graph.add_node(x, 0.));
    graph.add_road(a, b, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    assert!(sim.build_place(75., -12., Model::SmallResidential.index()) && sim.build_end());
    let home = sim.buildings();
    let mill = Model::SteelMill.index();
    assert_eq!(sim.homes_in_reach(home[0] + 170., home[1], mill), 1);
    sim.set_deck_enabled(true);
    sim.set_generated_play(true);
    assert_eq!(sim.homes_in_reach(home[0] + 170., home[1], mill), 0);
    assert_eq!(sim.homes_in_reach(home[0] + 169., home[1], mill), 1);
}

#[test]
fn freight_pairs_mark_a_cut_off_farm_and_focus_the_picked_building() {
    let mut sim = Sim::scenario("freight").unwrap();
    assert!(sim.supply_focus().is_empty());
    // The farm in the freight scenario has no road to any buyer.
    assert!(sim.pick_building(550., 345.));
    let focus = sim.supply_focus();
    let sites = sim.supply_sites();
    let farm = sites
        .chunks(5)
        .position(|site| site[..2] == focus[..])
        .unwrap();
    let pairs = sim.supply_pairs();
    let buyers = sites
        .chunks(5)
        .filter(|site| site[3] as u32 & sites[farm * 5 + 2] as u32 != 0)
        .count();
    let cut_off: Vec<_> = pairs
        .chunks(4)
        .filter(|pair| pair[0] as usize == farm)
        .collect();
    assert!(buyers > 0 && cut_off.len() == buyers);
    assert!(cut_off.iter().all(|pair| pair[2] == -3. && pair[3] < 0.));
    sim.deselect();
    assert!(sim.supply_focus().is_empty());
}
