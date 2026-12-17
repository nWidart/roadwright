use super::*;
use crate::{Game, StreetShape};

fn link(game: &Game, from: (f32, f32), to: (f32, f32)) {
    let street = game
        .preview_street(from.0, from.1, to.0, to.1, 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(street.id), "{}", street.note);
}

#[test]
fn a_bridge_must_reach_the_other_street() {
    let game = Game::with(Sim::scenario("river").unwrap());
    link(&game, (130., 400.), (330., 400.));
    let blocked = game.progression().objective.unwrap();
    assert!(matches!(blocked.action, NextStep::Road));
    assert_eq!(blocked.hint, "Check both ends");
    assert!(blocked.text.contains("both streets"));
    link(&game, (330., 400.), (370., 400.));
    let open = game.progression().objective.unwrap();
    assert!(matches!(open.action, NextStep::Run));
    assert!(open.hint.contains("Route open"));
    assert!(game.undo());
    assert!(matches!(
        game.progression().objective.unwrap().action,
        NextStep::Road
    ));
}

#[test]
fn river_timeline() {
    let game = Game::with(Sim::scenario("river").unwrap());
    link(&game, (130., 400.), (370., 400.));
    let waiting = game.progression().objective.unwrap();
    assert!(!waiting.hint.contains(':'));
    game.advance(60);
    let hint = || game.progression().objective.unwrap().hint;
    assert_eq!(hint(), "Leaves 08:40");
    game.advance(120);
    // A delivery on this road is not a commuter.
    assert_eq!(hint(), "Leaves 08:40");
    game.advance(180);
    let moving = game.progression();
    assert_eq!(moving.mission.unwrap().challenge.unwrap().tally, "0/6");
    assert_eq!(moving.objective.unwrap().hint, "Worker en route");
    game.advance(480);
    let arrived = game.progression();
    assert_eq!(arrived.mission.unwrap().challenge.unwrap().tally, "1/6");
    assert!(arrived.objective.unwrap().text.contains("1/6"));
    game.advance(1740);
    let met = game.progression();
    assert!(met.mission.unwrap().challenge.unwrap().done);
    assert!(met.objective.unwrap().text.contains("8/9"));
}

#[test]
fn removing_the_bridge_after_an_arrival_restores_the_road_step() {
    let game = Game::with(Sim::scenario("river").unwrap());
    link(&game, (130., 400.), (370., 400.));
    game.advance(1800);
    let cut = game.road_removal(250., 400., 6.).unwrap();
    assert!(game.remove_road(cut.road, cut.revision));
    let after = game.progression();
    assert!(after.mission.unwrap().completed > 0);
    assert!(matches!(after.objective.unwrap().action, NextStep::Road));
}

#[test]
fn normal_town_explains_waits_and_hides_hints_in_sandbox() {
    // Give this town just two plots and turn on goals once both stand.
    let world = sim::world::World::new(sim::maps::hamlet());
    let game = crate::restore(sim::save::save(&world, &sim::town::Town::new())).unwrap();
    link(&game, (210., 500.), (560., 500.));
    link(&game, (380., 500.), (380., 250.));
    for (x, y, model) in [(430., 520., 0), (395., 300., 3)] {
        assert!(game.building_site(x, y, model, None, true).allowed);
    }
    game.0.lock().unwrap().sim.set_deck_enabled(true);
    let initial = game.progression().objective.unwrap();
    assert!(matches!(initial.action, NextStep::Run), "{}", initial.text);
    game.advance(60);
    let state = game.0.lock().unwrap();
    let sim = &state.sim;
    let mut m = sim.mission_status();
    assert!(m.all_placed);
    let next = objective(sim, &m, None);
    assert!(matches!(next.action, NextStep::Run), "{}", next.text);
    assert!(next.text.contains("junction"));
    m.level = 2;
    let next = objective(sim, &m, None);
    assert!(next.text.contains("trip"), "{}", next.text);
    drop(state);
    game.unlock_tools();
    assert!(game.progression().objective.is_none());
}

#[test]
fn the_second_level_explains_the_midnight_check() {
    let sim = Sim::scenario("river").unwrap();
    let mut m = sim.mission_status();
    m.level = 2;
    m.measured = true;
    m.waiting.clear();
    m.inactive_building = None;
    m.all_new_active = true;
    m.traffic_flow = 1.;
    m.satisfaction = 1.;
    let challenge = m.challenge.as_mut().unwrap();
    challenge.tally = "Pending".into();
    challenge.goal = "40% of workers on time";
    let next = objective(&sim, &m, None);
    assert!(matches!(next.action, NextStep::Run));
    assert!(next.text.contains("midnight"));
    m.challenge.as_mut().unwrap().tally = "1/4 yesterday".into();
    let missed = objective(&sim, &m, None);
    assert!(matches!(missed.action, NextStep::Access));
    assert!(missed.text.contains("1/4 yesterday"));
}

#[test]
fn other_scenarios_explain_what_counts() {
    for (name, roads, rule) in [
        (
            "peak",
            [((110., 290.), (60., 480.)), ((390., 290.), (440., 480.))],
            "today",
        ),
        (
            "freight",
            [((160., 300.), (530., 300.)), ((160., 520.), (530., 520.))],
            "250 m west",
        ),
    ] {
        let game = Game::with(Sim::scenario(name).unwrap());
        for (start, end) in roads {
            assert!(matches!(
                game.progression().objective.unwrap().action,
                NextStep::Road
            ));
            link(&game, start, end);
        }
        let next = game.progression().objective.unwrap();
        assert!(matches!(next.action, NextStep::Run));
        assert!(next.text.contains(rule), "{}", next.text);
        if name == "freight" {
            game.advance(340);
            let state = game.0.lock().unwrap();
            let sim = &state.sim;
            let mut m = sim.mission_status();
            assert_eq!(objective(sim, &m, None).hint, "Truck en route");
            // Once the delivery goal is met, a truck cannot explain a worker's shift.
            m.challenge.as_mut().unwrap().done = true;
            assert!(m.waiting.iter().any(|row| row.0 == "Waiting for a shift"));
            assert!(matches!(
                sim.opening_trip(&m),
                Some(OpeningTrip::Scheduled { .. })
            ));
        }
    }
}
