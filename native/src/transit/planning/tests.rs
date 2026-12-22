use super::*;
use crate::{BusEdit, classic_town};

fn money(cash: f64, available: u32) -> Finances {
    serde_json::from_value(serde_json::json!({
        "cash": cash, "free": false, "price": 250, "daily": 60, "fare": 2,
        "funding": 9, "baseFunding": 3, "owned": available, "available": available,
        "last": null, "midnight": null,
    }))
    .unwrap()
}

#[test]
fn a_quote_uses_spare_buses_before_it_buys() {
    let quote = |cash, available, size, assigned| {
        let q = Quote::new(&money(cash, available), size, assigned);
        (q.changes.clone(), q.payment("now"), q.short)
    };
    assert_eq!(
        quote(600., 1, 3, 0),
        (
            "Use 1 available · Buy 2".into(),
            "$500 now · $100 left".into(),
            false
        )
    );
    assert_eq!(
        quote(400., 0, 4, 2),
        ("Buy 2".into(), "$500 now · $100 short".into(), true)
    );
    assert_eq!(
        quote(0., 0, 1, 3),
        ("Release 2".into(), "No purchase".into(), false)
    );
    assert_eq!(
        quote(-50., 2, 2, 2),
        (String::new(), "No purchase".into(), false)
    );
}

#[test]
fn times_waits_and_costs_follow_the_periods() {
    assert_eq!(duration(5.), "30 min");
    assert_eq!(duration(10.), "1 h");
    assert_eq!(duration(12.5), "1 h 15 min");
    assert_eq!(gap(100., 2, 10), 50.);
    assert_eq!(gap(15., 3, 10), 10.);
    let day = [(6, 2), (12, 0), (20, 1)];
    // Two for six hours and one for ten, as the last period runs until 06:00.
    assert_eq!(daily_cost(&day, 60.), 55.);
    assert_eq!(daily_cost(&[(0, 2)], 60.), 120.);
    assert_eq!(wait_estimate(100., 10, &day), "2 h 30 min–5 h");
    assert_eq!(wait_estimate(100., 10, &[(0, 2)]), "2 h 30 min");
}

#[test]
fn the_break_even_range_is_one_number_when_both_ends_agree() {
    let f = money(0., 0);
    assert_eq!(
        break_even(&f, 120., true),
        "$120/day · 11–24 direct commutes to break even"
    );
    assert_eq!(
        break_even(&f, 2., false),
        "$2/day · 1 direct trips to break even"
    );
}

#[test]
fn coverage_tells_what_a_line_changes() {
    let said = |demand, gained, lost, editing| {
        let plan = Plan {
            problem: None,
            residents: vec![],
            jobs: vec![],
            demand,
            connections: 0,
            gained,
            lost,
            seconds: 0.,
            times: vec![],
        };
        coverage(&plan, editing)
    };
    assert_eq!(said(4, 1, 2, false), "1 gains access · 2 lose access");
    assert_eq!(
        said(0, 0, 0, true),
        "Connect homes to jobs or a shared stop"
    );
    assert_eq!(said(4, 0, 0, true), "Coverage unchanged");
    assert_eq!(said(1, 0, 0, false), "Already has access");
    assert_eq!(said(4, 0, 0, false), "All 4 already have access");
}

fn river() -> (std::sync::Arc<Game>, BusProposal) {
    let game = classic_town(Some("river".into())).unwrap();
    let draft = BusProposal {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 2],
        interval: 10,
    };
    (game, draft)
}

fn build(game: &Game, draft: &BusProposal) -> u32 {
    let made = game.change_bus(BusEdit::Service {
        id: draft.id,
        stops: draft.stops.clone(),
        periods: draft.periods.clone(),
        interval: draft.interval,
    });
    assert!(made.problem.is_empty(), "{}", made.problem);
    made.id
}

#[test]
fn a_new_line_names_its_price_before_it_starts() {
    let (game, mut draft) = river();
    game.0.lock().unwrap().sim.set_free_build(false);
    assert_eq!(game.default_bus_fleet(), 2);
    let said = game.bus_draft_notes(draft.clone()).unwrap();
    assert_eq!(said.stops.len(), 2);
    assert!(said.stops[0].contains(" residents · "));
    assert!(said.fleet.starts_with("Buy 2"));
    assert!(said.payment.contains(" now · ") && said.payment_on_save.contains(" on save · "));
    assert!(said.break_even.ends_with("direct trips to break even"));
    assert!(said.fare.ends_with(" funding per trip"));
    assert!(said.peak.starts_with("Peak 2 buses · $"));
    assert!(said.service.starts_with("Estimated service every "));
    assert_eq!(said.can_save, !said.short);
    assert_eq!(said.fleet_in_schedule, said.fleet);
    assert_eq!(said.no_service, "");

    // A schedule goes in the draft without the money. The save needs it.
    draft.periods = vec![0, 6];
    let dear = game.bus_draft_notes(draft.clone()).unwrap();
    assert!(dear.short && !dear.can_save, "{dear:?}");
    assert!(dear.can_use_schedule);
    draft.periods = vec![0, 2];
    assert_eq!(said.wait, "", "only numbered towns tell the wait");

    // One stop has no route yet.
    draft.stops.truncate(2);
    let said = game.bus_draft_notes(draft.clone()).unwrap();
    assert!(!said.can_save && said.reach.is_empty() && said.coverage.is_empty());
    assert_eq!(said.periods[0].every, "—");

    // Nothing that a phone sends by mistake may reach the planner.
    for periods in [
        vec![],
        vec![0],
        vec![6, 1, 6, 2],
        vec![9, 1, 6, 2],
        vec![24, 1],
    ] {
        let odd = BusProposal {
            periods,
            ..draft.clone()
        };
        assert!(game.bus_draft_notes(odd).is_none());
    }
    draft.stops = vec![f32::NAN, 0.];
    assert!(game.bus_draft_notes(draft).is_none());
}

#[test]
fn a_saved_line_reports_only_what_changes() {
    let (game, mut draft) = river();
    game.0.lock().unwrap().sim.set_free_build(true);
    assert_eq!(game.default_bus_fleet(), 3);
    draft.id = build(&game, &draft);
    game.0.lock().unwrap().sim.set_free_build(false);
    let same = game.bus_draft_notes(draft.clone()).unwrap();
    assert_eq!(
        (same.fleet.as_str(), same.payment.as_str()),
        ("Same fleet", "No purchase")
    );
    assert!(same.can_save);

    draft.periods = vec![6, 1, 12, 0, 20, 1];
    let fewer = game.bus_draft_notes(draft.clone()).unwrap();
    assert_eq!(fewer.fleet, "Release 1");
    assert_eq!(fewer.periods[1].every, "Off");
    assert!(fewer.schedule.starts_with("Each period runs"));
    assert_eq!(fewer.service, "");

    // The route is short, so more buses than the limit bring nothing.
    draft.periods = vec![0, fewer.limit as u8];
    let most = game.bus_draft_notes(draft.clone()).unwrap();
    assert!(most.periods[0].at_limit);
    assert!(most.schedule.starts_with("The minimum gap limits"));

    draft.periods = vec![0, 0];
    let none = game.bus_draft_notes(draft.clone()).unwrap();
    assert!(!none.can_save);
    assert!(!none.can_use_schedule);
    assert_eq!(none.no_service, "Run at least one bus in one period.");
    assert!(none.schedule.starts_with("Each period runs"));

    game.change_bus(BusEdit::Pause {
        id: draft.id,
        paused: true,
    });
    draft.periods = vec![0, 2];
    let paused = game.bus_draft_notes(draft).unwrap();
    assert_eq!(paused.fleet, "Buses assigned on resume");
    assert_eq!(paused.fleet_in_schedule, "Fleet assigned on resume");
    assert!(paused.can_save && paused.can_use_schedule);
    assert!(paused.coverage.starts_with("If resumed · "));
    assert!(paused.payment.is_empty() && !paused.short);
}

#[test]
fn a_numbered_town_tells_the_wait_and_gives_advice() {
    let game = Game::generated(0);
    let street = game.suggest_street().unwrap();
    crate::generated_tests::settle(&game);
    let y = street.from_y;
    let draft = BusProposal {
        id: 0,
        stops: vec![street.from_x + 40., y, street.to_x - 40., y],
        periods: vec![0, 2],
        interval: 10,
    };
    let said = game.bus_draft_notes(draft).unwrap();
    assert!(said.wait.starts_with("Round trip "), "{said:?}");
    assert!(said.wait.contains(" · Estimated wait ") && said.wait.ends_with(" while running."));
    assert!(!said.advice.is_empty());
    assert!(said.break_even.ends_with("direct commutes to break even"));
    assert!(said.fare.ends_with(" funding per commute"));
}
