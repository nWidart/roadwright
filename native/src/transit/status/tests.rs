use super::*;
use crate::{BusEdit, classic_town};
use serde_json::{Value, json};

fn line(change: Value) -> Line {
    let mut line = json!({
        "id": 1, "name": "Line 1", "paused": false, "broken": false, "unfunded": false,
        "hour": 3, "periods": [[6, 1], [12, 0], [20, 2]], "scheduled": 0, "result": 0.,
        "stops": [[0., 0.], [9., 0.]], "interval": 10, "seats": 12, "waiting": [0, 0],
        "buses": [],
    });
    for (key, value) in change.as_object().unwrap() {
        line[key] = value.clone();
    }
    serde_json::from_value(line).unwrap()
}

#[test]
fn a_line_without_service_tells_when_it_starts_again() {
    assert_eq!(resumes(&line(json!({}))), "06:00");
    assert_eq!(resumes(&line(json!({ "hour": 13 }))), "20:00");
    assert_eq!(resumes(&line(json!({ "hour": 22 }))), "06:00");
    assert_eq!(inactive(&line(json!({ "hour": 13 }))), "From 20:00");
    assert_eq!(inactive(&line(json!({ "scheduled": 1 }))), "No estimate");
    assert_eq!(inactive(&line(json!({ "paused": true }))), "Paused");
    let broken = json!({ "paused": true, "broken": true });
    assert_eq!(inactive(&line(broken)), "No route");
}

#[test]
fn an_arrival_reads_as_on_the_web() {
    let time = |seconds: f64, here: bool, starts: bool| {
        Visit {
            line: 1,
            bus: 0,
            towards: String::new(),
            seconds,
            here,
            starts,
            queue: vec![],
        }
        .time()
    };
    assert_eq!(time(9., true, false), "Here");
    assert_eq!(time(0.1, false, true), "Now");
    assert_eq!(time(0.1, false, false), "Due");
    assert_eq!(time(2., false, false), "≈ 12 min");
}

fn shuttle() -> std::sync::Arc<Game> {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let made = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 2],
        interval: 10,
    });
    assert_eq!(made.id, 1, "{}", made.problem);
    game
}

#[test]
fn a_running_line_a_paused_line_and_a_cut_line_have_their_own_words() {
    let game = shuttle();
    game.advance(300);
    let said = game.bus_line_notes(1).unwrap();
    assert!(said.status.starts_with("2 stops · ≈ every "), "{said:?}");
    assert_eq!(said.service, "2 of 2 scheduled");
    assert_eq!((said.buses.len(), said.off_duty), (2, vec![false; 2]));
    let known = |bus: &String| bus.starts_with("To stop ") || bus.starts_with("At stop ");
    assert!(said.buses.iter().all(known), "{:?}", said.buses);
    assert!(said.times[0].is_empty() && said.times[1].starts_with('+'));
    assert!(said.money.is_empty() && said.problem.is_empty());
    assert_eq!(
        said.pause_question,
        "Pause Line 1? Buses return to the fleet. Riders will try driving."
    );

    let pause = |paused| game.change_bus(BusEdit::Pause { id: 1, paused });
    assert!(pause(true).problem.is_empty());
    let said = game.bus_line_notes(1).unwrap();
    assert_eq!(said.status, "2 stops · Paused");
    assert_eq!(said.service, "Service paused");
    assert_eq!(said.tip, "Resume to assign 2 from the town fleet.");
    assert_eq!(said.delete_question, "Delete Line 1?");
    // Its own buses are free again, so it resumes at no cost.
    assert!(said.resume.is_empty() && said.resume_question.is_empty());
    let board = game.bus_stop_board(1).unwrap();
    assert_eq!(board.summary, "Line 1 · Paused");

    assert!(pause(false).problem.is_empty());
    let cut = game.road_removal(130., 410., 6.).unwrap();
    assert!(game.remove_road(cut.road, cut.revision));
    let said = game.bus_line_notes(1).unwrap();
    assert!(said.problem.starts_with("Service suspended. "), "{said:?}");
    assert_eq!(said.status, "2 stops · No route");
    assert_eq!(said.round_trip, "No route");
    assert!(game.bus_line_notes(2).is_none());
}

#[test]
fn a_bus_is_off_duty_when_there_is_nothing_left_to_look_at() {
    let buses = json!([
        { "load": 0, "next": 1, "at": 0, "moving": true },
        { "load": 0, "next": 1, "at": 1, "moving": false },
        { "load": 3, "next": 0, "at": 1, "moving": false },
        { "load": 0, "next": 0, "at": 0, "moving": false },
    ]);
    let states = |change: Value| {
        let mut change = change;
        change["buses"] = buses.clone();
        bus_states(&line(change))
    };
    let said = |state: &str, off_duty| (state.to_string(), off_duty);
    assert_eq!(
        states(json!({ "scheduled": 2 })),
        [
            said("To stop 2", false),
            said("At stop 2", false),
            said("Finishing trip", false),
            said("Off duty", true),
        ]
    );
    let broken = states(json!({ "scheduled": 4, "broken": true }));
    assert!(broken.iter().all(|bus| *bus == said("Off duty", true)));
    assert!(states(json!({ "paused": true })).is_empty());
}

#[test]
fn resuming_asks_first_only_when_it_costs_money() {
    let game = shuttle();
    game.change_bus(BusEdit::Pause {
        id: 1,
        paused: true,
    });
    // A second line takes the spare buses.
    let second = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 2],
        interval: 10,
    });
    assert!(second.problem.is_empty(), "{}", second.problem);
    game.0.lock().unwrap().sim.set_free_build(false);
    let said = game.bus_line_notes(1).unwrap();
    assert!(said.resume.starts_with("To resume · Buy 2 · $"), "{said:?}");
    assert!(said.resume_question.starts_with("Resume Line 1? Buy 2 · $"));
    assert!(said.money.starts_with("$0/day · "));
}

#[test]
fn a_stop_tells_who_comes_and_who_waits() {
    let game = shuttle();
    let place = game.change_bus(BusEdit::Place { x: 130., y: 400. });
    assert!(place.problem.is_empty(), "{}", place.problem);
    let stops = game.bus_stop_notes();
    let spare = stops.iter().find(|stop| stop.id == place.id).unwrap();
    assert_eq!(spare.status, "Unassigned");
    assert!(spare.lines.is_empty());
    let board = game.bus_stop_board(place.id).unwrap();
    assert!(board.unassigned.starts_with("Unassigned stop · "));
    assert_eq!(board.summary, "Unassigned bus stop");
    assert_eq!(board.waiting, "Nobody waiting");
    assert_eq!(board.transfers, "0 transfers");

    let served = stops.iter().find(|stop| stop.lines == [1]).unwrap();
    assert_eq!(served.status, "0 waiting");
    let board = game.bus_stop_board(served.id).unwrap();
    let next = &board.arrivals[0];
    assert!(next.bus.starts_with("Line 1 · Bus "));
    assert!(next.seats.starts_with("0/"));
    assert!(board.summary.starts_with("Line 1 → "));
    assert!(board.summary_status.ends_with(" · 0 waiting"));
    assert!(board.idle.is_empty() && board.unassigned.is_empty());
    assert!(game.bus_stop_board(99).is_none());
}

/// The phones draw these reports themselves, so every field that the web
/// reads must stay. See `transit/map.ts`, `performance.ts` and `schedule.ts`.
#[test]
fn the_raw_reports_keep_every_field_the_web_shows() {
    let game = shuttle();
    game.advance(3000);
    let has = |value: &Value, keys: &str| {
        for key in keys.split(' ') {
            assert!(value.get(key).is_some(), "{key} is missing");
        }
    };
    let read = |text: String| -> Value { serde_json::from_str(&text).unwrap() };
    let lines = read(game.bus_lines());
    has(
        &lines[0],
        "id name colour paused broken unfunded result boarded stops buses seats interval periods scheduled hour waiting completed missed",
    );
    has(&lines[0]["buses"][0], "pos load next at moving");
    has(&read(game.bus_stops())[0], "id name pos transfers");
    let plan = game.bus_plan(vec![130., 360., 130., 460.], 1).unwrap();
    has(
        &read(plan),
        "legs shifts paths times problem residents jobs demand connections gained lost seconds reach",
    );
    let history = read(game.bus_history(1));
    has(
        &history[0],
        "day partial from hourly shopping boarded completed avgWait cars connections missedConnections missed departures full left pressure fares funding costs partialFinances",
    );
    // Boardings, missed trips and the peak load of each hour.
    assert_eq!(history[0]["hourly"].as_array().unwrap().len(), 24);
    assert_eq!(history[0]["hourly"][0].as_array().unwrap().len(), 3);
    has(
        &read(game.bus_finances()),
        "cash free owned available running unfunded price daily fare funding baseFunding today last midnight",
    );
    has(
        &read(game.bus_arrivals(1))[0],
        "line bus towards seconds here starts queue",
    );
}

#[test]
fn a_line_page_says_what_its_three_parts_say() {
    let game = shuttle();
    let other = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 460., 130., 360.],
        periods: vec![0, 1],
        interval: 10,
    });
    assert_eq!(other.id, 2, "{}", other.problem);
    game.advance(100);
    let page = game.bus_line_page(1);
    assert_eq!(page.lines, game.bus_lines());
    assert_eq!(page.notes, game.bus_line_notes(1));
    assert_eq!(page.step, game.bus_move(1));
    assert!(page.notes.is_some() && page.step.is_some());

    let gone = game.bus_line_page(9);
    assert_eq!((gone.notes, gone.step), (None, None));
}
