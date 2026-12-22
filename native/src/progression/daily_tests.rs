use super::*;
use crate::{StreetShape, restore};

#[test]
fn midnight_belongs_only_to_the_batch_that_crossed_it() {
    let mut sim = Sim::scenario("river").unwrap();
    sim.set_free_build(true);
    let game = Game::with(sim);
    assert!(game.advance(1799).midnight.is_none());
    let report = game.advance(3).midnight.unwrap();
    assert_eq!(report.result.day, 1);
    assert_eq!(report.result.earned, 0);
    assert!(report.worst.is_none());
    assert!(game.advance(0).midnight.is_none());
    assert!(game.advance(3).midnight.is_none());
    let copy = restore(game.save()).unwrap();
    assert_eq!(copy.progression().last_day.unwrap().day, 1);
    assert!(copy.advance(3).midnight.is_none());
    assert_eq!(copy.advance(2400).midnight.unwrap().result.day, 2);
}

#[test]
fn opening_advice_follows_access_and_the_deck() {
    let game = Game::with(Sim::new());
    let opening = game.progression();
    assert!(opening.commute.is_none() && opening.drive_time.is_none());
    assert!(opening.comparison.is_empty() && opening.delays.is_empty());
    assert!(matches!(opening.objective.unwrap().action, NextStep::Road));
    let road = game
        .preview_street(210., 500., 560., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(road.id));
    assert!(matches!(
        game.progression().objective.unwrap().action,
        NextStep::Place { model: 0 }
    ));
    // The farm completes the introduction. Continue with the remaining cards.
    for (x, y, model, next) in [(430., 520., 0, 3), (515., 520., 3, 9), (240., 464., 9, 0)] {
        let placed = game.building_site(x, y, model, None, true);
        assert!(placed.allowed, "{}", placed.note);
        assert!(matches!(
            game.progression().objective.unwrap().action,
            NextStep::Place { model } if model == next
        ));
    }
    game.allow_all_buildings();
    let unlimited = game.progression();
    assert!(unlimited.objective.is_none());
    assert_eq!(unlimited.slows, sim_wasm::growth_slows_at());
    assert_eq!(unlimited.stops, sim_wasm::growth_stops_at());

    let game = Game::with(Sim::scenario("river").unwrap());
    assert!(matches!(
        game.progression().objective.unwrap().action,
        NextStep::Road
    ));
    let bridge = game
        .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(bridge.id));
    assert!(matches!(
        game.progression().objective.unwrap().action,
        NextStep::Run
    ));
    assert!(game.undo());
    assert!(matches!(
        game.progression().objective.unwrap().action,
        NextStep::Road
    ));
}

#[test]
fn rank_and_compare_only_measured_traffic() {
    let world = sim::world::World::new(sim::maps::demo_country());
    let town = town::demo(world.graph());
    let game = restore(sim::save::save(&world, &town)).unwrap();
    game.advance(3000);
    let report = game.progression();
    assert!(report.commute.is_some() && report.drive_time.is_some());
    let web = game.0.lock().unwrap().sim.worst_junctions(3);
    assert!(!report.delays.is_empty());
    assert_eq!(report.delays.len(), web.len() / 4);
    for (row, chunk) in report.delays.iter().zip(web.as_chunks::<4>().0) {
        assert_eq!([row.x, row.y, row.level, row.lost], *chunk);
    }
    assert!(report.comparison.is_empty());
    assert!(game.commute_sample().is_none());
    let road = game
        .preview_street(400., 900., 560., 900., 6., StreetShape::Straight)
        .unwrap();
    let edits = game.road_edits();
    assert!(game.build_street(road.id), "{}", road.note);
    let built = game.road_edits();
    assert!(built > edits);
    assert!(game.progression().comparison.is_empty());
    assert!(game.commute_sample().is_none());
    game.advance(3000);
    let after = game.progression();
    let sample = game.commute_sample().unwrap();
    assert!(sample.count >= 3);
    assert_eq!(
        after.comparison,
        format!(
            "Since the road edit · {} repeat commuters · {:.1} s → {:.1} s · {} faster",
            sample.count, sample.before, sample.after, sample.faster
        )
    );
    assert!(restore(game.save()).unwrap().commute_sample().is_none());
    assert!(after.comparison.contains("repeat commuters"));
    assert_eq!(
        after.comparison,
        game.0.lock().unwrap().sim.commute_change()
    );
    assert!(
        restore(game.save())
            .unwrap()
            .progression()
            .comparison
            .is_empty()
    );
    // Time and a building that goes are no road edits, taking a road back is.
    let (x, y) = game
        .0
        .lock()
        .unwrap()
        .sim
        .buildings()
        .chunks(6)
        .map(|b| (b[0], b[1]))
        .next()
        .unwrap();
    assert!(game.remove_building(game.building_target(x, y).unwrap()));
    assert_eq!(game.road_edits(), built);
    assert!(game.undo());
    assert_eq!(game.road_edits(), built);
    assert!(game.undo());
    assert!(game.road_edits() > built);
    assert!(game.commute_sample().is_none());
}

#[test]
fn only_a_road_edit_starts_the_comparison_again() {
    for generated in [false, true] {
        let game = Game::with(Sim::new());
        game.0.lock().unwrap().sim.set_generated_play(generated);
        let road = |y| {
            let road = game
                .preview_street(380., 500., 560., y, 6., StreetShape::Straight)
                .unwrap();
            assert!(game.build_street(road.id), "{}", road.note);
        };
        assert_eq!(game.road_edits(), 0);
        road(500.);
        let first = game.road_edits();
        assert!(first > 0);

        // A block that comes or goes leaves the roads as they are.
        assert!(game.building_site(515., 520., 0, None, true).allowed);
        let home = game.building_target(515., 520.).unwrap();
        assert!(game.remove_building(home));
        assert!(game.undo() && game.undo());
        game.advance(100);
        assert_eq!(game.road_edits(), first);

        assert!(game.undo());
        let undone = game.road_edits();
        assert!(undone > first);
        assert!(game.redo());
        assert!(game.road_edits() > undone);
        assert_eq!(restore(game.save()).unwrap().road_edits(), 0);
    }
}

#[test]
fn no_success_advice_before_trips_are_measured_or_goals_are_met() {
    let sim = Sim::scenario("river").unwrap();
    let mut status = sim.mission_status();
    status.level = 2;
    status.challenge = None;
    status.inactive_building = None;
    status.waiting.clear();
    status.all_new_active = true;
    status.traffic_flow = status.target_flow;
    status.satisfaction = status.target_satisfaction;
    let action = |m: &town::MissionStatus| guidance::objective(&sim, m, None).action;
    assert!(matches!(action(&status), NextStep::Run));
    status.measured = true;
    assert!(matches!(action(&status), NextStep::Wait));
    status.traffic_flow -= 0.001;
    assert!(matches!(action(&status), NextStep::Road));
    let worst = JunctionDelay {
        x: 8.,
        y: 9.,
        level: 0.,
        lost: 100.,
    };
    assert!(matches!(
        guidance::objective(&sim, &status, Some(&worst)).action,
        NextStep::Locate { x: 8., y: 9. }
    ));
}

#[test]
fn the_map_tip_tracks_the_first_street_and_the_scenario() {
    let game = Game::with(Sim::new());
    let tip = || game.progression().objective.unwrap().hint;
    assert_eq!(tip(), "Draw your first street");
    let road = game
        .preview_street(400., 500., 560., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(road.id));
    assert_eq!(tip(), "Place a home");
    assert!(game.undo());
    assert_eq!(tip(), "Draw your first street");

    let river = Game::with(Sim::scenario("river").unwrap());
    assert_eq!(
        river.progression().objective.unwrap().hint,
        "Bridge the river"
    );
    let bridge = river
        .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(river.build_street(bridge.id));
    assert_eq!(river.progression().objective.unwrap().hint, "Route open");
    river.advance(4000);
    let next = river.progression();
    assert_eq!(next.level, 2);
    assert!(matches!(
        next.objective.unwrap().action,
        NextStep::Place { .. }
    ));
}
