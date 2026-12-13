use super::*;

fn hamlet() -> Arc<Game> {
    restore(sim_wasm::Sim::new().save()).unwrap()
}

#[test]
fn preview_requires_confirmation_and_cannot_outlive_a_step_or_cancel() {
    let game = hamlet();
    let before = game.save();
    let preview = game.preview_street(400., 500., 520., 560., 6.).unwrap();
    assert!(preview.allowed, "{}", preview.note);
    assert!(!preview.line.is_empty());
    assert_eq!(game.save(), before);
    game.cancel_street();
    assert!(!game.build_street(preview.id));
    let preview = game.preview_street(400., 500., 520., 560., 6.).unwrap();
    game.advance(1);
    assert!(!game.build_street(preview.id));
    assert!(game.map().roads.is_empty());
}

#[test]
fn only_the_latest_legal_preview_can_be_built_and_undone() {
    let game = hamlet();
    let before = game.advance(0);
    let stale = game.preview_street(400., 500., 520., 560., 6.).unwrap();
    let short = game.preview_street(400., 500., 400., 500., 6.).unwrap();
    assert!(!short.allowed);
    assert!(!game.build_street(short.id));
    assert!(!game.build_street(stale.id));
    assert!(game.preview_street(f32::NAN, 1., 2., 3., 6.).is_none());
    let preview = game.preview_street(400., 500., 520., 560., 6.).unwrap();
    assert!(game.build_street(preview.id));
    assert!(!game.build_street(preview.id));
    assert_eq!(game.advance(0).budget, before.budget - preview.cost);
    let web = sim_wasm::Sim::from_bytes(&game.save()).unwrap();
    assert_eq!(web.roads(), game.map().roads);
    assert!(!web.roads().is_empty());
    assert!(game.undo_street());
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
    let crossing = game.preview_street(130., 400., 370., 400., 6.).unwrap();
    assert!(!crossing.allowed && crossing.note.contains("$240"));
    assert!(!game.build_street(crossing.id));
    let home = game.preview_street(75., 305., 130., 305., 6.).unwrap();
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
