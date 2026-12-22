use super::*;

fn hamlet() -> Arc<Game> {
    restore(sim_wasm::Sim::new().save()).unwrap()
}

/// A town with streets, homes and work, and nobody on the road yet.
pub(crate) fn demo() -> Arc<Game> {
    let world = sim::world::World::new(sim::maps::demo_country());
    let town = sim::town::demo(world.graph());
    restore(sim::save::save(&world, &town)).unwrap()
}

// Two river crossings linked by a 100 m ramp, with one car going each way.
pub(crate) fn ramp_traffic() -> Arc<Game> {
    let mut graph = sim::graph::Graph::new();
    graph.set_terrain(sim::terrain::demo());
    let a = graph.add_node(-400., 200.);
    let b = graph.add_node(0., 200.);
    let c = graph.add_node_at_level(0., 300., 1);
    let d = graph.add_node_at_level(-400., 300., 1);
    graph.add_road(a, b, 14.);
    let (up, down) = graph.add_road(b, c, 14.);
    graph.add_road(c, d, 14.);
    let mut world = sim::world::World::new(graph);
    world.spawn(vec![up]).unwrap();
    world.spawn(vec![down]).unwrap();
    restore(sim::save::save(&world, &sim::town::Town::new())).unwrap()
}

/// A town with free building and no deck, and a street from 400, 500 to
/// `end`, 500 with a limit in km/h.
pub(crate) fn one_street(end: f32, limit: f32) -> Sim {
    let mut sim = Sim::new();
    sim.set_free_build(true);
    sim.set_deck_enabled(false);
    sim.road_click(400., 500., 6., false, true, limit / 3.6);
    assert!(sim.road_click(end, 500., 6., false, true, limit / 3.6));
    sim.road_stop();
    sim
}

#[test]
fn orbit_map_adds_ground_and_raised_geometry_only_on_request() {
    let game = ramp_traffic();
    let flat = game.map();
    assert!(flat.orbit.is_none());
    game.enable_orbit();
    game.enable_orbit();
    let map = game.map();
    assert_eq!(map.surfaces, flat.surfaces);
    assert_eq!(map.patches, flat.patches);
    assert_eq!(map.markings, flat.markings);
    assert_eq!(map.bridges, flat.bridges);
    assert!(restore(game.save()).unwrap().map().orbit.is_none());

    let orbit = map.orbit.unwrap();
    let web = Sim::from_bytes(&game.save()).unwrap();
    assert_eq!(orbit.level_height, web.level_height());
    assert_eq!(orbit.sidewalks, web.sidewalks());
    assert_eq!(orbit.pavement, web.pavement(true));
    assert_eq!(orbit.junctions, web.junctions_for_view(true));
    assert_eq!(orbit.markings, web.markings_for_view(true));
    assert_eq!(orbit.bridges, web.bridges_for_view(true));
    assert_eq!(orbit.raised, web.raised_pavement());
    assert_eq!(orbit.raised_junctions, web.raised_junctions());
    assert!(!orbit.raised.is_empty() && !orbit.raised_junctions.is_empty());
    assert!(!orbit.bridges.is_empty() && orbit.bridges.len() < web.bridges_for_view(false).len());
}

#[test]
fn orbit_parking_uses_the_same_plot_and_paint_ids_as_the_web() {
    let game = hamlet();
    assert!(game.advance(0).parked.is_empty());
    game.enable_orbit();
    let map = game.map();
    let web = Sim::from_bytes(&game.save()).unwrap();
    let plots = map.orbit.unwrap().parking_plots;
    assert_eq!(plots.len(), map.buildings.len() / 6);
    assert_eq!(plots, web.parking_plots());
    assert_eq!(game.advance(0).parked, web.parked_people());
}

#[test]
fn orbit_heights_and_grades_follow_vehicle_positions_in_metres() {
    let game = ramp_traffic();
    let flat = game.advance(0);
    assert!(flat.orbit.is_empty());
    game.enable_orbit();
    let paused = game.advance(0);
    assert_eq!(paused.positions, flat.positions);
    assert_eq!(paused.motion, flat.motion);
    assert_eq!(paused.orbit.len(), 6);

    let frame = game.advance(30);
    assert_eq!(frame.positions.len(), 10);
    assert_eq!(frame.motion.len(), 10);
    assert_eq!(frame.orbit.len(), 6);
    let slope = sim::elevation::LEVEL_HEIGHT / 100.;
    for (i, &[previous, current, grade]) in frame.orbit.as_chunks::<3>().0.iter().enumerate() {
        let y = frame.positions[i * 5 + 1];
        let last_y = frame.motion[i * 5 + 1];
        assert_ne!(y, last_y);
        assert!((previous - (last_y - 200.) * slope).abs() < 0.0001);
        assert!((current - (y - 200.) * slope).abs() < 0.0001);
        assert!((grade - (y - last_y).signum() * slope).abs() < 0.0001);
    }
}

#[test]
fn preview_requires_confirmation_and_cannot_outlive_a_step_or_cancel() {
    let game = hamlet();
    let before = game.save();
    let preview = game
        .preview_street(400., 500., 520., 560., 6., StreetShape::Straight)
        .unwrap();
    assert!(preview.allowed, "{}", preview.note);
    assert!(!preview.line.is_empty());
    assert_eq!(game.save(), before);
    game.cancel_street();
    assert!(!game.build_street(preview.id));
    let preview = game
        .preview_street(400., 500., 520., 560., 6., StreetShape::Straight)
        .unwrap();
    game.advance(1);
    assert!(!game.build_street(preview.id));
    assert!(game.map().roads.is_empty());
}

#[test]
fn only_the_latest_legal_preview_can_be_built_and_undone() {
    let game = hamlet();
    let before = game.advance(0);
    let stale = game
        .preview_street(400., 500., 520., 560., 6., StreetShape::Straight)
        .unwrap();
    let short = game
        .preview_street(400., 500., 400., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(!short.allowed);
    assert!(!game.build_street(short.id));
    assert!(!game.build_street(stale.id));
    assert!(
        game.preview_street(f32::NAN, 1., 2., 3., 6., StreetShape::Straight)
            .is_none()
    );
    let preview = game
        .preview_street(400., 500., 520., 560., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(preview.id));
    assert!(!game.build_street(preview.id));
    assert_eq!(game.advance(0).budget, before.budget - preview.cost);
    let web = sim_wasm::Sim::from_bytes(&game.save()).unwrap();
    assert_eq!(web.roads(), game.map().roads);
    assert!(!web.roads().is_empty());
    assert!(game.undo());
    assert!(game.map().roads.is_empty());
    assert_eq!(before.budget, game.advance(0).budget);
}

fn street_at(game: &Game, y: f32) -> StreetPreview {
    let street = game
        .preview_street(400., y, 560., y, 6., StreetShape::Straight)
        .unwrap();
    assert!(street.allowed, "{}", street.note);
    street
}

#[test]
fn road_removal_previews_the_web_refund_and_saves_only_the_committed_town() {
    let game = hamlet();
    let street = street_at(&game, 500.);
    assert!(game.build_street(street.id));
    let before = game.save();
    let budget = game.advance(0).budget;
    let map = game.map();
    let target = game.road_removal(480., 504., 6.).unwrap();
    assert_eq!(target.lost_access, 0);
    assert_eq!(target.line, street.line);
    assert_eq!(target.width, map.roads[2]);
    assert_eq!(target.revision, map.revision);
    assert!(target.refund > 0);
    assert_eq!(game.save(), before);
    assert!(!game.advance(0).can_redo);

    assert!(game.remove_road(target.road, target.revision));
    let web = Sim::from_bytes(&game.save()).unwrap();
    assert!(web.roads().is_empty());
    assert_eq!(web.budget(), budget + target.refund);
    assert!(game.undo());
    assert_eq!(game.map().roads, map.roads);
    let undone = game.advance(0);
    assert_eq!(undone.budget, budget);
    assert!(undone.can_undo && undone.can_redo);
    let loaded = restore(game.save()).unwrap().advance(0);
    assert!(!loaded.can_undo && !loaded.can_redo);
    assert!(game.redo());
    assert!(game.map().roads.is_empty());
    let redone = game.advance(0);
    assert_eq!(redone.budget, web.budget());
    assert!(!redone.can_redo && !game.redo());
}

#[test]
fn road_removal_rejects_bad_picks_dead_roads_and_stale_previews() {
    let (game, _) = crossing();
    for (x, y, reach) in [
        (f32::NAN, 400., 6.),
        (250., f32::INFINITY, 6.),
        (250., 400., 0.),
        (250., 400., 101.),
        (250., 420., 6.),
    ] {
        assert!(game.road_removal(x, y, reach).is_none());
    }
    let bridge = game.road_removal(250., 400., 6.).unwrap();
    assert!(!game.remove_road(u32::MAX, bridge.revision));
    assert!(game.remove_road(bridge.road, bridge.revision));
    let removed = game.save();
    assert!(!game.remove_road(bridge.road, game.map().revision));
    assert_eq!(game.save(), removed);
    assert!(game.undo());
    let fresh = game.road_removal(250., 400., 6.).unwrap();
    assert_eq!(fresh.road, bridge.road);
    assert!(!game.remove_road(bridge.road, bridge.revision));
    assert!(game.advance(0).can_redo);
    assert!(game.remove_road(fresh.road, fresh.revision));
    assert!(!game.advance(0).can_redo);
}

#[test]
fn removal_and_redo_cancel_street_drafts_even_without_a_refund() {
    let mut sim = Sim::new();
    sim.set_free_build(true);
    let game = Game::with(sim);
    assert!(game.build_street(street_at(&game, 500.).id));
    let target = game.road_removal(480., 500., 6.).unwrap();
    assert_eq!(target.refund, 0);
    let pending = street_at(&game, 560.).id;
    assert!(game.remove_road(target.road, target.revision));
    assert!(!game.build_street(pending));
    assert!(game.undo());
    let pending = street_at(&game, 560.).id;
    assert!(game.redo());
    assert!(!game.build_street(pending));
    let pending = street_at(&game, 560.).id;
    assert!(!game.redo());
    assert!(!game.build_street(pending));
}

#[test]
fn checked_restore_tests_a_copy_and_keeps_building_designs() {
    let game = Game::with(Sim::scenario("river").unwrap());
    let bytes = game.save();
    let people = game.advance(0).people;
    let designs = vec![123; game.designs().len()];
    assert!(!designs.is_empty());
    assert!(open_town(bytes.clone(), people + 1, designs.clone(), vec![], false).is_none());
    let loaded = open_town(bytes.clone(), people, designs.clone(), vec![], false).unwrap();
    assert_eq!(loaded.save(), bytes);
    assert_eq!(loaded.designs(), designs);
}
#[test]
fn native_and_web_towns_can_resume_each_other() {
    let game = Game::new(37);
    game.advance(100);
    let bytes = game.save();
    let (mut world, mut town) = sim::save::load(&bytes).unwrap();
    let copy = restore(bytes).unwrap();
    town.step(&mut world);
    assert_eq!(copy.advance(1).tick, 101);
    assert_eq!(copy.save(), sim::save::save(&world, &town));
    assert!(restore(vec![0; 20]).is_none());
}

#[test]
fn streets_cannot_demolish_homes_or_overdraw_the_budget() {
    let mut sim = Sim::scenario("river").unwrap();
    sim.add_budget(100 - sim.budget());
    let game = Game::with(sim);
    let before = game.save();
    let crossing = game
        .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(!crossing.allowed && crossing.note.contains("$240"));
    assert!(!game.build_street(crossing.id));
    let home = game
        .preview_street(75., 305., 130., 305., 6., StreetShape::Straight)
        .unwrap();
    assert!(!home.allowed && home.note.contains("demolishing"));
    assert!(!game.build_street(home.id));
    assert_eq!(before, game.save());
}

#[test]
fn the_target_shows_where_the_street_will_start() {
    let game = Game::with(Sim::scenario("river").unwrap());
    let before = game.save();
    let target = game.street_target(137., 400., 12.).unwrap();
    assert!(target.allowed && target.snapped);
    let bridge = game
        .preview_street(130., 400., 369., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(bridge.allowed && bridge.snapped);
    let free = game
        .preview_street(130., 400., 320., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(!free.snapped, "a snapped start is not a snapped endpoint");
    assert_eq!(target.note, "Snaps to road");
    assert_eq!(target.x, 130.);
    let wet = game.street_target(250., 400., 12.).unwrap();
    assert!(!wet.allowed && !wet.snapped);
    assert_eq!(game.save(), before);
}

#[test]
fn drag_bends_the_first_street_and_carries_on_from_the_end() {
    let game = hamlet();
    let preview = |shape| {
        game.preview_street(400., 500., 560., 500., 6., shape)
            .unwrap()
    };
    let straight = preview(StreetShape::Straight);
    let bend = preview(StreetShape::Bend { x: 480., y: 430. });
    assert!(bend.allowed, "{}", bend.note);
    assert!(bend.line.as_chunks::<2>().0.iter().any(|p| p[1] < 470.));
    assert!(bend.cost > straight.cost);
    assert!(!game.build_street(straight.id));
    assert!(game.build_street(bend.id));
    let before = game.map().roads;
    let budget = game.advance(0).budget;
    assert_eq!(&before[3..], bend.line.as_slice());
    let saved = game.save();
    assert_eq!(restore(saved).unwrap().map().roads, before);
    let flat = game
        .preview_street(560., 500., 700., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(flat.allowed, "{}", flat.note);
    let [x, y] = flat.line[flat.line.len() - 2..] else {
        panic!()
    };
    assert!(
        flat.line
            .as_chunks::<2>()
            .0
            .iter()
            .all(|p| ((p[0] - 560.) * (y - 500.) - (p[1] - 500.) * (x - 560.)).abs() < 0.1)
    );
    let smooth = game
        .preview_street(560., 500., 700., 500., 6., StreetShape::Follow)
        .unwrap();
    assert!(smooth.allowed, "{}", smooth.note);
    assert!(smooth.line.as_chunks::<2>().0.iter().any(|p| p[1] > 515.));
    assert!(game.build_street(smooth.id));
    assert_eq!(game.advance(0).budget, budget - smooth.cost);
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
    assert_eq!(game.advance(0).budget, budget);
    assert!(game.undo());
    assert!(game.map().roads.is_empty());
    assert!(
        game.preview_street(
            400.,
            500.,
            560.,
            500.,
            6.,
            StreetShape::Bend { x: f32::NAN, y: 0. }
        )
        .is_none()
    );
}

#[test]
fn building_tools_respect_the_deck_and_undo_each_change() {
    let game = Game::with(Sim::scenario("river").unwrap());
    let before = game.save();
    assert_eq!(game.building_catalogue()[0].remaining, Some(0));
    let place = |commit| game.building_site(150., 405., 0, None, commit);
    assert!(!place(true).allowed);
    assert_eq!(before, game.save());
    game.allow_all_buildings();
    assert_eq!(game.building_catalogue()[0].remaining, None);
    let initial = game.map().buildings;
    assert!(!game.building_site(114., 305., 0, None, true).allowed);
    assert!(!game.building_site(150., 405., u32::MAX, None, true).allowed);
    let ghost = place(false);
    assert!(ghost.allowed);
    assert_eq!(initial, game.map().buildings);
    assert!(place(true).allowed);
    let home = game.building_target(146., 405.).unwrap();
    assert_eq!(home.plot, ghost.plot.unwrap());
    let seed = game.designs();
    let move_home = |x, y| game.building_site(x, y, 0, Some(home.clone()), true);
    assert!(!move_home(114., 305.).allowed);
    assert!(move_home(150., 470.).allowed);
    assert_eq!(seed, game.designs());
    assert!(!game.remove_building(home.clone()));
    assert!(!move_home(150., 350.).allowed);
    let moved = game.building_target(146., 470.).unwrap();
    assert!(game.remove_building(moved.clone()));
    assert!(!game.remove_building(moved));
    assert!(game.undo());
    assert!(game.building_target(146., 470.).is_some());
    assert!(game.undo());
    assert!(game.building_target(146., 405.).is_some());
    assert!(game.undo());
    assert!(game.building_target(146., 405.).is_none());
    assert_eq!(initial.len(), game.map().buildings.len());
}

#[test]
fn road_cards_follow_city_levels_and_never_substitute_a_street() {
    let game = hamlet();
    let cards = road_catalogue();
    assert_eq!(cards.len(), 12);
    assert_eq!(cards[0].name, "Street");
    assert_eq!(cards[1].level, 2);
    assert_eq!(cards[11].speed, 120);
    assert!(cards[11].divided);
    for card in &cards {
        assert_eq!(
            game.select_road(card.index, false),
            card.level <= game.advance(0).level
        );
    }
    assert!(!game.select_road(0, true));
    assert!(!game.select_road(u32::MAX, false));
    assert!(
        game.preview_street(400., 500., 600., 500., 6., StreetShape::Straight)
            .is_none()
    );
    assert!(game.select_road(3, false));
    let old = game
        .preview_street(400., 500., 600., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(old.allowed);
    assert!(game.select_road(4, false));
    assert!(!game.build_street(old.id));
}

#[test]
fn each_road_builds_with_the_chosen_speed_width_and_direction() {
    for card in road_catalogue() {
        let game = hamlet();
        game.unlock_tools();
        assert!(game.select_road(card.index, false));
        let before = game.advance(0);
        let preview = game
            .preview_street(400., 500., 560., 500., 6., StreetShape::Straight)
            .unwrap();
        assert!(preview.allowed, "{}: {}", card.name, preview.note);
        assert!(game.build_street(preview.id));
        let map = restore(game.save()).unwrap().map();
        assert_eq!(map.roads[1], (card.speed as f64 / 3.6) as f32);
        assert_eq!(map.roads[2], card.width);
        assert_eq!(map.one_way, [card.backward == 0]);
        assert_eq!(game.advance(0).budget, before.budget - preview.cost);
        assert!(game.undo());
        assert!(game.map().roads.is_empty());
    }
}

#[test]
fn paired_highway_has_a_median_pin_and_two_opposing_curved_roads() {
    let game = hamlet();
    game.unlock_tools();
    assert!(game.select_road(11, true));
    let budget = game.advance(0).budget;
    let preview = game
        .preview_street(
            400.,
            500.,
            600.,
            500.,
            6.,
            StreetShape::Bend { x: 500., y: 545. },
        )
        .unwrap();
    assert!(preview.allowed, "{}", preview.note);
    assert_eq!(preview.paths.len(), 2);
    assert!(preview.paths[0].len() > 4);
    assert_eq!(preview.line, [400., 500., 600., 500.]);
    assert!(game.build_street(preview.id));
    let map = game.map();
    assert_eq!(map.one_way, [true, true]);
    assert_eq!(game.advance(0).budget, budget - preview.cost);
    let second = 3 + map.roads[0] as usize * 2;
    assert!(map.roads[3] < map.roads[second - 2]);
    assert!(map.roads[second + 3] > map.roads[map.roads.len() - 2]);
    let next = game.street_target(601., 501., 8.).unwrap();
    assert!((next.x - 600.).abs() < 0.1 && (next.y - 500.).abs() < 0.1);
    let extension = game
        .preview_street(next.x, next.y, 750., 480., 6., StreetShape::Follow)
        .unwrap();
    assert!(next.snapped && !extension.snapped);
    assert!(extension.allowed, "{}", extension.note);
    assert!(game.build_street(extension.id));
    assert!(game.undo());
    assert_eq!(game.map().roads, map.roads);
    assert!(game.undo());
    assert!(game.map().roads.is_empty());
}

fn crossing() -> (Arc<Game>, u32) {
    let game = Arc::new(Game::with(Sim::scenario("river").unwrap()));
    assert!(game.map().junctions.is_empty());
    let bridge = game
        .preview_street(130., 400., 370., 400., 8., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(bridge.id));
    let points = game.map().junctions;
    assert_eq!(points.len(), 2);
    let node = points.iter().find(|j| j.x == 130.).unwrap().node;
    (game, node)
}

#[test]
fn junction_edits_use_current_arms_and_share_the_web_save_and_undo() {
    use JunctionEdit::*;
    let (game, node) = crossing();
    let j = game.junction(node).unwrap();
    assert!(j.can_light && j.phases.is_empty());
    assert!(j.lanes.iter().any(|lane| lane.incoming && lane.sign == 1));
    let arm = j.lanes.iter().find(|l| l.incoming).unwrap();
    let road = arm.road;
    assert!(!game.change_junction(
        node,
        j.revision,
        Sign {
            road: u32::MAX,
            kind: 2
        }
    ));
    assert!(!game.change_junction(node, j.revision, Sign { road, kind: 3 }));
    assert!(game.change_junction(node, j.revision, Sign { road, kind: 2 }));
    assert!(!game.change_junction(node, j.revision, Reset));
    assert_eq!(
        Sim::from_bytes(&game.save()).unwrap().sign_at(node, road),
        2
    );
    assert!(
        game.map()
            .signs
            .as_chunks::<6>()
            .0
            .iter()
            .any(|p| p[0] == 5.)
    );
    let edit = |change| game.change_junction(node, game.junction(node).unwrap().revision, change);
    // A light hides the sign while it is active. Do not silently change a
    // hidden sign or create an Undo entry for a refused edit.
    assert!(edit(Lights { on: true }));
    assert!(!edit(Sign { road, kind: 1 }));
    assert!(game.undo());
    assert_eq!(
        Sim::from_bytes(&game.save()).unwrap().sign_at(node, road),
        2
    );
    assert!(edit(Sign { road, kind: 1 }));
    assert!(edit(Priority { road, on: true }));
    assert!(game.undo());
    assert!(edit(Reset));
    assert!(game.junction(node).unwrap().standard);
    assert!(game.undo());
    assert_eq!(
        Sim::from_bytes(&game.save()).unwrap().sign_at(node, road),
        1
    );
    for _ in 0..3 {
        assert!(game.undo());
    }
    assert!(game.junction(node).is_none());
    assert!(game.junction(u32::MAX).is_none());
}

#[test]
fn an_edit_counts_only_if_it_starts_a_comparison() {
    for generated in [false, true] {
        let game = Game::with(Sim::new());
        game.0.lock().unwrap().sim.set_generated_play(generated);
        assert_eq!(game.generated_play(), generated);
        for (from, to) in [([380., 500.], [560., 500.]), ([470., 420.], [470., 580.])] {
            let road = game
                .preview_street(from[0], from[1], to[0], to[1], 6., StreetShape::Straight)
                .unwrap();
            assert!(game.build_street(road.id), "{}", road.note);
        }
        let node = game
            .map()
            .junctions
            .iter()
            .find(|j| j.x == 470.)
            .unwrap()
            .node;
        let built = game.road_edits();
        let j = game.junction(node).unwrap();
        assert!(game.change_junction(node, j.revision, JunctionEdit::Lights { on: true }));
        let lit = game.road_edits();
        assert!(lit > built);
        // An older town goes on with the same comparison after this undo.
        assert!(game.undo());
        assert_eq!(game.road_edits() > lit, generated);
    }
}

#[test]
fn lights_and_lane_changes_are_scoped_to_the_picked_junction() {
    use JunctionEdit::*;
    let (game, node) = crossing();
    let edit = |change| game.change_junction(node, game.junction(node).unwrap().revision, change);
    let arm = game
        .junction(node)
        .unwrap()
        .lanes
        .into_iter()
        .find(|l| l.incoming && l.exits.len() >= 2)
        .unwrap();
    let entry = arm.id;
    assert!(!edit(Link { entry, exit: entry }));
    for &exit in &arm.exits[..arm.exits.len() - 1] {
        assert!(edit(Link { entry, exit }));
    }
    assert!(!edit(Link {
        entry,
        exit: *arm.exits.last().unwrap()
    }));
    assert!(edit(Reset));
    assert!(edit(Lights { on: true }));
    let j = game.junction(node).unwrap();
    assert!(j.lit && !j.phases.is_empty());
    assert!(
        j.phases
            .iter()
            .all(|p| p.peak.is_none() && p.used_percent.is_none())
    );
    let web = Sim::from_bytes(&game.save())
        .unwrap()
        .light_program(node)
        .unwrap();
    for (phase, expected) in j.phases.iter().zip(web.phases) {
        let turns: Vec<_> = phase
            .movements
            .iter()
            .map(|m| (m.entry, m.exit, u8::from(m.protected)))
            .collect();
        assert_eq!(turns, expected.moves);
    }
    let initial = game.advance(0).lamps;
    assert!(!initial.is_empty());
    assert_ne!(
        initial,
        game.advance((j.phases[0].seconds * 10 + 5) as u16).lamps
    );
    assert!(
        game.junction(node)
            .unwrap()
            .phases
            .iter()
            .any(|p| p.used_percent == Some(0))
    );
    assert!(edit(Green {
        phase: 0,
        seconds: 22
    }));
    assert!(
        game.junction(node)
            .unwrap()
            .phases
            .iter()
            .all(|p| p.peak.is_none())
    );
    assert!(!edit(Green {
        phase: 99,
        seconds: 20
    }));
    assert!(edit(Green {
        phase: 0,
        seconds: 27
    }));
    assert_eq!(game.junction(node).unwrap().phases[0].seconds, 27);
    let phase = j.phases.len() as u32;
    assert!(edit(AddPhase));
    assert!(!edit(Toggle {
        phase,
        entry: u32::MAX
    }));
    assert!(edit(Toggle { phase, entry }));
    assert!(edit(Move {
        phase,
        earlier: true
    }));
    let saved = restore(game.save()).unwrap();
    assert!(
        saved.junction(node).unwrap().phases[phase as usize - 1]
            .movements
            .iter()
            .any(|m| m.entry == entry)
    );
    assert!(edit(Remove { phase }));
    assert!(edit(Automatic));
    assert!(!game.junction(node).unwrap().manual);
    assert!(edit(Lights { on: false }));
    assert!(!edit(AddPhase));
}

#[test]
fn classic_towns_use_the_web_layouts_and_keep_their_challenges() {
    let game = classic_town(None).unwrap();
    assert_eq!(game.save(), Sim::new().save());
    assert_eq!(game.scenario_name(), "");
    assert!(classic_town(Some("unknown".into())).is_none());
    for name in ["river", "freight", "peak"] {
        let game = classic_town(Some(name.into())).unwrap();
        assert_eq!(game.save(), Sim::scenario(name).unwrap().save());
        let copy = restore(game.save()).unwrap();
        assert_eq!(copy.scenario_name(), name);
    }
}

#[test]
fn layout_choices_follow_web_unlocks_and_guard_refusals() {
    let game = hamlet();
    let choices = layout_catalogue();
    assert_eq!(
        choices.iter().map(|c| c.level).collect::<Vec<_>>(),
        [1, 1, 2, 5, 5, 5, 5, 5, 1, 1]
    );
    let before = game.save();
    for choice in choices.iter().filter(|c| c.level > 1) {
        let draft = game
            .preview_layout(choice.index, 370., 390., 8., 0.)
            .unwrap();
        assert!(!draft.allowed && draft.note.contains("lock"));
        assert!(!game.build_layout(draft.id));
    }
    assert!(
        game.preview_layout(choices.len() as u32, 0., 0., 8., 0.)
            .is_none()
    );
    assert!(game.preview_layout(0, 0., 0., 8., f32::NAN).is_none());
    assert_eq!(before, game.save());

    let mut sim = Sim::scenario("river").unwrap();
    sim.add_budget(1 - sim.budget());
    let game = Game::with(sim);
    let dry = game.preview_layout(0, 130., 230., 8., 0.).unwrap();
    assert!(
        !dry.allowed && dry.cost > 1 && dry.note.contains('$'),
        "{}",
        dry.note
    );
    assert!(!game.build_layout(dry.id));
    let wet = game.preview_layout(0, 250., 400., 8., 0.).unwrap();
    assert!(!wet.allowed && !wet.note.is_empty());
    assert!(!game.build_layout(wet.id));
    let home = game.preview_layout(0, 130., 400., 8., 0.).unwrap();
    assert!(
        !home.allowed && home.note.contains("building"),
        "{}",
        home.note
    );
    assert!(!game.build_layout(home.id));
}

#[test]
fn layouts_match_web_geometry_price_reload_and_one_step_undo() {
    for choice in layout_catalogue().into_iter().filter(|c| c.turn.is_none()) {
        let mut sim = Sim::new();
        sim.unlock_everything();
        sim.add_budget(100_000);
        let game = Game::with(sim);
        let before = game.save();
        let budget = game.advance(0).budget;
        let draft = game
            .preview_layout(choice.index, 370., 390., 8., 0.52)
            .unwrap();
        assert!(
            draft.allowed && draft.cost > 0,
            "{}: {}",
            choice.name,
            draft.note
        );
        assert_eq!(game.save(), before);
        let mut web = Sim::from_bytes(&before).unwrap();
        let i = choice.index as usize;
        if i < 3 {
            assert!(draft.ring.unwrap().radius > 10.);
            assert!(web.roundabout_build(370., 390., 8., i));
        } else {
            assert!(draft.roads.iter().any(|r| r.raised));
            assert!(draft.roads.iter().any(|r| r.one_way && r.points.len() >= 4));
            assert!(web.interchange_build(370., 390., 8., i - 3, 0.52));
        }
        assert!(game.build_layout(draft.id));
        assert!(!game.build_layout(draft.id));
        assert_eq!(game.advance(0).budget, budget - draft.cost);
        assert_eq!(restore(game.save()).unwrap().map().roads, web.roads());
        assert!(game.undo());
        assert!(game.map().roads.is_empty());
        assert_eq!(game.advance(0).budget, budget);
    }
}

#[test]
fn layout_confirmation_expires_on_motion_cancel_or_play() {
    let game = hamlet();
    let preview = || game.preview_layout(1, 400., 500., 6., 0.).unwrap().id;
    let first = preview();
    let second = preview();
    assert!(!game.build_layout(first));
    game.cancel_street();
    assert!(!game.build_layout(second));
    let third = preview();
    game.advance(1);
    assert!(!game.build_layout(third));
    let fourth = preview();
    game.preview_street(400., 500., 600., 500., 6., StreetShape::Straight);
    assert!(!game.build_layout(fourth));
    assert!(game.map().roads.is_empty());
}

#[test]
fn layouts_snap_to_a_street_and_a_paired_highway() {
    let game = hamlet();
    let street = game
        .preview_street(400., 500., 600., 500., 8., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(street.id));
    let preview = game.preview_layout(0, 500., 504., 8., 0.).unwrap();
    assert!(preview.allowed, "{}", preview.note);
    let ring = preview.ring.unwrap();
    assert_eq!(ring.y, 500.);
    assert_eq!(ring.meets.len(), 4);
    assert!(game.build_layout(preview.id));
    assert!(!game.map().signs.is_empty());

    let mut sim = Sim::new();
    sim.unlock_everything();
    sim.add_budget(100_000);
    let game = Game::with(sim);
    assert!(game.select_road(11, true));
    let road = game
        .preview_street(65., 390., 675., 390., 8., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(road.id), "{}", road.note);
    let before = game.map().roads;
    let short = game.preview_layout(3, 175., 390., 8., 0.).unwrap();
    assert!(
        !short.allowed && short.note.contains("240 m"),
        "{}",
        short.note
    );
    let snapped = game.preview_layout(3, 370., 390., 8., 1.).unwrap();
    assert!(
        snapped.allowed && snapped.note == "On highway",
        "{}",
        snapped.note
    );
    assert!(game.build_layout(snapped.id));
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
}

#[test]
fn land_uses_real_tokens_and_survives_road_history_and_restore() {
    let game = classic_town(Some("river".into())).unwrap();
    let opening = game.map();
    assert_eq!(opening.unlockable.len(), 16);
    assert!(!game.unlock_tile(1, 0, opening.revision));
    let bridge = game
        .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(bridge.id));
    assert_eq!(game.advance(4000).level, 2);
    let earned = game.map();
    assert_eq!(earned.tiles[5], 1.);
    assert!(!game.unlock_tile(1, 0, opening.revision));
    assert!(!game.unlock_tile(2, 0, earned.revision));
    assert!(!game.unlock_tile(0, 0, game.map().revision));
    assert!(game.unlock_tile(-1, 1, game.map().revision));
    assert!(!game.unlock_tile(1, 0, game.map().revision));
    let after = game.map();
    assert_eq!(after.tiles[5], 0.);
    assert_eq!(after.unlocked, [0, 0, -1, 1]);
    assert!(after.unlockable.as_chunks::<2>().0.contains(&[-2, 2]));
    assert!(game.undo());
    assert_eq!(game.map().unlocked, after.unlocked);
    assert!(game.redo());
    let saved = restore(game.save()).unwrap().map();
    assert_eq!(saved.tiles, after.tiles);
    assert_eq!(saved.unlocked, after.unlocked);
    game.unlock_tools();
    assert!(game.map().unlockable.is_empty());
}

#[test]
fn a_junction_says_which_turn_the_usual_rules_leave_out() {
    // The street of the web test, with a road that leaves it 25 degrees
    // from its west half.
    let mut graph = sim::graph::Graph::new();
    let middle = graph.add_node(0., 0.);
    let angle = 25_f32.to_radians();
    let west = (-200. * angle.cos(), -200. * angle.sin());
    for (x, y) in [(-200., 0.), (200., 0.), west] {
        let end = graph.add_node(x, y);
        graph.add_road(end, middle, 10.);
    }
    let world = sim::world::World::new(graph);
    let game = restore(sim::save::save(&world, &sim::town::Town::new())).unwrap();
    let node = middle.0;
    let state = || game.junction(node).unwrap().state;
    assert_eq!(
        state(),
        "No automatic turn at 25°. Pick an incoming lane and tap the dashed way out to allow it."
    );
    let edit = |change| game.change_junction(node, game.junction(node).unwrap().revision, change);
    let cut = Sim::from_bytes(&game.save())
        .unwrap()
        .junction_cut_off(node);
    let (entry, exit) = (cut[0] as u32, cut[1] as u32);
    assert!(edit(JunctionEdit::Link { entry, exit }));
    assert_eq!(state(), "Changed by you.");
    assert!(edit(JunctionEdit::Lights { on: true }));
    assert_eq!(state(), "Changed by you, with traffic lights.");
}

#[test]
fn an_ordinary_junction_says_that_the_game_joined_its_lanes() {
    let game = demo();
    let junctions = game.map().junctions;
    let plain = junctions
        .iter()
        .find_map(|j| game.junction(j.node).filter(|j| j.standard));
    assert_eq!(
        plain.unwrap().state,
        "Default: lanes joined by the game, the usual rules of the road."
    );
}
