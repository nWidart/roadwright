use super::*;

fn street() -> Sim {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(160., 0.);
    graph.add_road(a, b, 8.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    assert!(sim.build_place(80., 16., 0));
    assert!(sim.build_end());
    sim
}

#[test]
fn marquee_requires_whole_roads_and_plots_in_either_direction() {
    let mut sim = street();
    assert_eq!(sim.area_preview(170., 50., -10., -10., true, true), [1, 1]);
    let centre = sim.buildings()[1];
    assert_eq!(sim.area_preview(1., -10., 170., centre, true, true), [0, 0]);
    assert!(sim.copy_area(-10., -10., 170., 50., true, false, false));
    assert!(sim.paste_area(80., 150.));
    assert_eq!(sim.world.graph().live_segments().count(), 2);
    assert_eq!(sim.buildings().len(), 6);
    assert!(sim.copy_area(-10., -10., 170., 50., false, true, false));
    let designs = sim.building_designs();
    sim.paste_preview(85., 165.);
    assert_eq!(sim.paste_designs(), designs);
    assert!(sim.paste_area(80., 165.));
    assert_eq!(sim.building_designs(), [designs[0], designs[0]]);
    assert_eq!(sim.buildings().len(), 12);
    assert_eq!(sim.world.graph().live_segments().count(), 2);
}

#[test]
fn cut_and_each_paste_are_single_edits_and_the_copy_survives_undo() {
    let mut sim = street();
    assert!(sim.copy_area(-10., -10., 170., 50., true, true, true));
    assert!(sim.buildings().is_empty());
    assert_eq!(sim.world.graph().live_segments().count(), 0);
    assert!(sim.undo());
    assert_eq!(sim.buildings().len(), 6);
    assert_eq!(sim.world.graph().live_segments().count(), 1);
    assert!(sim.redo());
    assert!(sim.paste_area(80., 150.));
    assert!(sim.undo());
    assert!(sim.buildings().is_empty());
    assert_eq!(sim.world.graph().live_segments().count(), 0);
    assert!(sim.redo());
    assert!(sim.paste_area(80., 300.));
    assert_eq!(sim.world.graph().live_segments().count(), 2);
    assert_eq!(sim.buildings().len(), 12);
    let loaded = Sim::load(&sim.save()).unwrap();
    assert_eq!(loaded.buildings(), sim.buildings());
}

#[test]
fn refusal_leaves_everything_including_history_untouched() {
    let mut sim = street();
    assert!(sim.copy_area(-10., -10., 170., 50., true, true, false));
    assert!(!sim.copy_area(300., 200., 400., 300., true, true, true));
    assert!(!sim.paste_area(80., 0.));
    sim.town.set_deck_enabled(true);
    let before = sim.save();
    let revision = sim.edit_revision();
    sim.paste_preview(80., 200.);
    assert!(!sim.preview_buildable());
    assert!(!sim.paste_area(80., 200.));
    assert_eq!(sim.edit_revision(), revision);
    assert_eq!(sim.save(), before);
}

#[test]
fn a_complete_junction_keeps_turns_and_light_phases_on_fresh_lanes() {
    let mut sim = Sim::with(World::new(four_roads()), Town::new());
    let graph = sim.world.graph();
    let node = NodeId(0);
    let links = lanes::links(graph, node);
    assert!(sim.world.connect(links[0].0, links[0].1, true));
    sim.set_lights(0, true);
    sim.phase_move(0, 0, 1);
    sim.set_phase_green(0, 0, 24.);
    assert!(sim.copy_area(-210., -210., 210., 210., true, true, false));
    sim.set_lights(0, false);
    assert!(sim.paste_area(600., 0.), "{}", sim.preview_note());
    assert!(sim.undo());
    assert!(sim.redo());
    let graph = sim.world.graph();
    let new = NodeId(5);
    assert!(sim.has_lights(new.0));
    assert!(!sim.has_lights(node.0));
    let copied = graph.connections_set(new).unwrap();
    assert_eq!(copied.len(), links.len());
    assert!(
        copied
            .iter()
            .all(|&(a, b)| graph.edge(a).to == new && graph.edge(b).from == new)
    );
    assert!(sim.world.controls().phases_by_hand(graph, new));
    assert_eq!(sim.world.controls().phases(graph, new)[0].green, 24.);
}

#[test]
fn price_is_checked_again_at_placement_and_undo_returns_the_money() {
    let mut sim = street();
    sim.set_free_build(false);
    assert!(sim.copy_area(-10., -10., 170., 50., true, true, false));
    sim.paste_preview(80., 200.);
    let ghost = sim.paste_buildings();
    assert_eq!(ghost.len(), 6);
    assert_eq!(&ghost[2..], &sim.buildings()[2..]);
    assert_eq!(sim.preview_heights(), [0., 0.]);
    let cost = sim.preview_cost();
    assert!(cost > 0);
    sim.add_budget(cost - 1 - sim.budget());
    assert!(!sim.paste_area(80., 200.));
    assert_eq!(sim.world.graph().live_segments().count(), 1);
    assert_eq!(sim.buildings().len(), 6);
    sim.add_budget(1);
    assert!(sim.paste_area(80., 200.));
    assert_eq!(sim.budget(), 0);
    assert!(sim.undo());
    assert_eq!(sim.budget(), cost);
}

#[test]
fn a_curve_must_fit_the_box_and_keeps_its_shape_direction_and_level() {
    let mut graph = Graph::new();
    let a = graph.add_node_at_level(0., 0., 1);
    let b = graph.add_node_at_level(160., 0., 1);
    let curve = Bezier([
        Vec2::ZERO,
        Vec2::new(40., 40.),
        Vec2::new(120., 40.),
        Vec2::new(160., 0.),
    ]);
    graph.add_segment_with(a, b, curve, 14., Lanes::one_way(2));
    let mut sim = Sim::with(World::new(graph), Town::new());
    assert!(!sim.copy_area(-1., -1., 161., 20., true, false, false));
    assert!(sim.copy_area(-1., -1., 161., 40., true, false, false));
    assert!(!sim.paste_area(80., 200.));
    sim.unlock_everything();
    assert!(sim.paste_area(80., 200.));
    let graph = sim.world.graph();
    let road = graph.segment(SegmentId(1));
    assert_eq!(road.lanes(), Lanes::one_way(2));
    assert_eq!(road.speed_limit, 14.);
    assert_eq!(graph.node(road.from).level, 1);
    assert_eq!(road.curve.0, curve.0.map(|p| p + Vec2::new(0., 200.)));
}

#[test]
fn selection_shows_the_plots_levels_and_combined_cut_refund() {
    let mut sim = street();
    sim.set_free_build(false);
    // Two 101 m roads refund $141 together, but $142 separately.
    for y in [100., 200.] {
        sim.road_click(0., y, 4., true, true, 8.);
        assert!(sim.road_click(101., y, 4., true, true, 8.));
        sim.road_stop();
    }
    let (a, b, c, d) = (-10., -10., 170., 250.);
    assert_eq!(sim.area_preview(a, b, c, d, true, true), [3, 1]);
    assert_eq!(sim.preview_heights(), [0.; 6]);
    assert_eq!(sim.paste_buildings(), sim.buildings());
    let cost = sim.preview_cost();
    assert_eq!(cost, -253);
    let money = sim.budget();
    assert!(sim.copy_area(a, b, c, d, true, true, true));
    assert_eq!(sim.budget(), money - cost);
}

#[test]
fn three_of_four_arms_keep_road_priority_but_leave_junction_rules_behind() {
    let mut sim = Sim::with(World::new(four_roads()), Town::new());
    let links = lanes::links(sim.world.graph(), NodeId(0));
    assert!(sim.world.connect(links[0].0, links[0].1, true));
    sim.set_priority_road(0, true);
    sim.set_lights(0, true);
    assert!(sim.has_lights(0));
    assert!(sim.copy_area(-210., -10., 210., 210., true, false, false));
    assert!(sim.paste_area(600., 100.), "{}", sim.preview_note());
    let graph = sim.world.graph();
    let new = NodeId(5);
    assert_eq!(graph.segments_at(new).len(), 3);
    assert!(!sim.has_lights(new.0));
    assert!(graph.connections_set(new).is_none());
    assert_eq!(sim.world.controls().priority_mark(SegmentId(4)), Some(true));
}
