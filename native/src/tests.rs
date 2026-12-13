use super::*;

fn hamlet() -> Arc<Game> {
    restore(sim_wasm::Sim::new().save()).unwrap()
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

#[test]
fn checked_restore_tests_a_copy_and_keeps_building_designs() {
    let game = Game::with(Sim::scenario("river").unwrap());
    let bytes = game.save();
    let people = game.advance(0).people;
    let designs = vec![123; game.designs().len()];
    assert!(!designs.is_empty());
    assert!(open_town(bytes.clone(), people + 1, designs.clone(), vec![]).is_none());
    let loaded = open_town(bytes.clone(), people, designs.clone(), vec![]).unwrap();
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
    assert!(target.allowed);
    assert_eq!(target.note, "Snaps to road");
    assert_eq!(target.x, 130.);
    let wet = game.street_target(250., 400., 12.).unwrap();
    assert!(!wet.allowed);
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
    assert!(extension.allowed, "{}", extension.note);
    assert!(game.build_street(extension.id));
    assert!(game.undo());
    assert_eq!(game.map().roads, map.roads);
    assert!(game.undo());
    assert!(game.map().roads.is_empty());
}
