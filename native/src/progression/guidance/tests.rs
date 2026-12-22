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
    assert_eq!(hint(), "Leaves 06:48");
    let worker = || {
        game.progression()
            .mission
            .unwrap()
            .challenge
            .unwrap()
            .action
    };
    let Some(NextStep::Resident { id }) = worker() else {
        panic!("no worker to follow");
    };
    game.advance(40);
    assert!(matches!(worker(), Some(NextStep::Resident { id: moving }) if moving == id));
    let moving = game.progression();
    assert_eq!(moving.mission.unwrap().challenge.unwrap().tally, "0/6");
    assert_eq!(moving.objective.unwrap().hint, "Worker en route");
    // Keep the original deadline. A departure alone cannot award a crossing.
    game.advance(740);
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
            "250 m west of the farms",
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

fn established_town(sim: &Sim, level: u32) -> MissionStatus {
    let mut m = sim.mission_status();
    m.level = level;
    m.target_flow = sim::progress::target_flow(level);
    m.target_satisfaction = sim::progress::target_satisfaction(level);
    m.measured = true;
    m.waiting.clear();
    m.inactive_building = None;
    m.all_new_active = true;
    m.traffic_flow = 1.;
    m.satisfaction = 1.;
    m.challenge = None;
    m.penalties.clear();
    m
}

#[test]
fn later_challenges_explain_the_live_tally_and_focus_the_delay() {
    let sim = Sim::scenario("river").unwrap();
    let mut m = established_town(&sim, 3);
    m.challenge = Some(Challenge {
        goal: "Supply 3 in 4 shops",
        tally: "2/4".into(),
        focus: None,
        done: false,
    });
    let supply = objective(&sim, &m, None);
    assert!(supply.text.contains("2/4") && supply.text.contains("Logistics"));
    assert!(matches!(supply.action, NextStep::Logistics));

    m.level = 4;
    m.challenge = Some(Challenge {
        goal: "Worst junction under 120 s/min",
        tally: "140".into(),
        focus: None,
        done: false,
    });
    let worst = JunctionDelay {
        x: 7.,
        y: 8.,
        level: 0.,
        lost: 140.,
    };
    m.traffic_flow = 0.;
    let jam = objective(&sim, &m, Some(&worst));
    assert!(matches!(jam.action, NextStep::Locate { x: 7., y: 8. }));
    assert!(jam.text.contains("140") && jam.text.contains("120"));
    assert!(!jam.text.contains("raised"));
    m.challenge.as_mut().unwrap().done = true;
    assert!(
        objective(&sim, &m, Some(&worst))
            .text
            .contains("Congestion")
    );
    let without_junction = objective(&sim, &m, None);
    assert!(matches!(without_junction.action, NextStep::Road));
    assert!(!without_junction.text.contains("raised"));
    m.level = 5;
    assert!(objective(&sim, &m, Some(&worst)).text.contains("raised"));
}

#[test]
fn later_satisfaction_advice_matches_the_focused_loss() {
    use sim::town::PenaltyKind;
    let sim = Sim::scenario("river").unwrap();
    let mut m = established_town(&sim, 5);
    m.satisfaction = 0.;
    for (kind, advice) in [
        (PenaltyKind::AirPollution, "Air pollution"),
        (PenaltyKind::NoisePollution, "Noise"),
        (PenaltyKind::WorkplaceAccess, "Bus demand"),
        (PenaltyKind::SupplyDelivery, "Logistics"),
        (PenaltyKind::NearbyCommercial, "nearby shop"),
        (PenaltyKind::WorkerAccess, "workers"),
        (PenaltyKind::MapWideAccess, "Trip access"),
    ] {
        m.penalties = vec![SatisfactionPenalty {
            kind,
            impact: 0.3,
            focus: Some(Default::default()),
        }];
        m.penalties[0].focus.as_mut().unwrap().x = 42.;
        let loss = objective(&sim, &m, None);
        assert!(matches!(loss.action, NextStep::Inspect { x: 42., y: 0. }));
        assert!(loss.text.contains(advice), "{}", loss.text);
    }
    m.satisfaction = 1.;
    assert!(matches!(objective(&sim, &m, None).action, NextStep::Wait));
}

#[test]
fn the_steps_use_the_words_of_the_web() {
    let farm = place(Model::Farm);
    assert_eq!(
        farm.text,
        "Place a farm on green farmland. Trucks need a route to the shops."
    );
    let first = |name: &str| {
        let game = Game::with(Sim::scenario(name).unwrap());
        game.progression().objective.unwrap().text
    };
    assert!(
        first("river").starts_with(
            "Connect the two banks. A street over water makes a bridge automatically."
        )
    );
    assert_eq!(
        first("freight"),
        "Link both western streets to the eastern farms. Workers need a way back."
    );
    assert_eq!(
        first("peak"),
        "Link both housing streets to the offices up north. Try splitting the morning rush."
    );
}
