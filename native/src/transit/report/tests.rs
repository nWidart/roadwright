use super::*;
use crate::{BusEdit, classic_town};
use serde_json::{Value, json};

fn day(change: Value) -> Day {
    let mut day = json!({
        "day": 2, "partial": false, "fares": 30., "funding": 27., "costs": 60.,
        "partialFinances": false, "from": null, "boarded": 10, "shopping": 4,
        "completed": 7, "avgWait": 2., "cars": 5, "connections": 3,
        "missedConnections": 1, "missed": 2, "departures": 9, "full": 2, "left": 6,
        "pressure": [],
    });
    for (key, value) in change.as_object().unwrap() {
        day[key] = value.clone();
    }
    serde_json::from_value(day).unwrap()
}

#[test]
fn the_six_charts_read_as_on_the_web() {
    let read = |day: &Day| -> Vec<(String, String)> {
        let rows = figures(day).into_iter();
        rows.map(|row| (row.value, row.caption)).collect()
    };
    let text = |value: &str, caption: &str| (value.to_string(), caption.to_string());
    assert_eq!(
        read(&day(json!({}))),
        [
            text("10", "3 from another line"),
            text("7", "At the destination door"),
            text("5", "Excludes walkable trips"),
            text("12 min", "2 gave up waiting"),
            text("2", "9 departures · 6 left behind"),
            text("1", "3 connections made"),
        ]
    );
    let gaps = figures(&day(json!({ "cars": null, "avgWait": null })));
    assert_eq!(
        (gaps[2].value.as_str(), gaps[2].caption.as_str()),
        ("—", "Missing departure data")
    );
    assert_eq!((gaps[3].value.as_str(), gaps[3].amount), ("—", None));
    let quick = figures(&day(json!({ "avgWait": 0.1 })));
    assert_eq!(
        (quick[3].value.as_str(), quick[3].short.as_str()),
        ("<1 min", "<1")
    );
    assert_eq!(figures(&day(json!({ "avgWait": 0. })))[3].value, "0 min");
}

#[test]
fn a_day_shows_its_result_only_with_all_its_records() {
    let sums = money(&day(json!({})));
    assert_eq!(sums[3].value, "−$3");
    assert!(sums[3].loss && !sums[2].loss);
    assert_eq!(money(&day(json!({ "costs": 40. })))[3].value, "+$17");
    assert!(money(&day(json!({ "fares": null }))).is_empty());
}

fn line(change: Value) -> Line {
    let mut line = json!({
        "id": 1, "paused": false, "broken": false, "buses": [], "waiting": [0, 0],
        "stops": [[0., 0.], [9., 0.]], "boarded": 8, "completed": 5, "missed": 1,
    });
    for (key, value) in change.as_object().unwrap() {
        line[key] = value.clone();
    }
    serde_json::from_value(line).unwrap()
}

#[test]
fn a_numbered_town_tells_commutes_from_shopping() {
    let read = |change, generated| words(&line(json!({})), &[], &[day(change)], generated);
    let said = read(json!({}), true);
    assert_eq!(
        said.days[0].trips,
        "6 commute boardings · 4 shopping boardings, including returns and transfers. Only commutes earn funding."
    );
    assert!(
        said.rules
            .starts_with("The $6 bonus depends on reaching the final stop")
    );
    // A classic town pays for every trip.
    let said = read(json!({}), false);
    assert!(said.days[0].trips.is_empty() && said.rules.is_empty());
}

#[test]
fn the_money_says_when_its_records_are_not_whole() {
    let note = |change| {
        let report = words(&line(json!({})), &[], &[day(change)], false);
        report.days[0].money_note.clone()
    };
    let riders =
        "Riders pay once. Each line earns funding at drop-off. Purchases are in City finances.";
    assert_eq!(note(json!({})), riders);
    assert_eq!(
        note(json!({ "partialFinances": true })),
        format!("Recorded since loading. {riders}")
    );
    assert_eq!(
        note(json!({ "fares": null, "partialFinances": true })),
        "Financial records start after this day."
    );
}

#[test]
fn the_summary_says_first_why_a_line_does_not_run() {
    let summary = |change| words(&line(change), &[], &[day(json!({}))], false).summary;
    let rest = "0 buses · 2 stops · 8 total boardings · 5 completed · 1 gave up waiting";
    assert_eq!(summary(json!({})), rest);
    assert_eq!(
        summary(json!({ "broken": true })),
        format!("No route · {rest}")
    );
    let both = json!({ "paused": true, "broken": true });
    assert_eq!(summary(both), format!("Paused · {rest}"));
}

#[test]
fn the_stop_that_leaves_most_people_behind_comes_first() {
    let line = line(json!({
        "waiting": [0, 5, 0, 2],
        "stops": [[0., 0.], [9., 0.], [18., 0.], [27., 0.]],
    }));
    let stations: Vec<Station> = (["A", "B", "C", "D"].iter().enumerate())
        .map(|(i, name)| Station {
            name: name.to_string(),
            pos: line.stops[i],
        })
        .collect();
    let day = day(json!({ "pressure": [
        { "stop": 2, "full": 2, "left": 6, "missed": 1, "missedConnections": 1 },
        { "stop": 3, "full": 0, "left": 0, "missed": 2, "missedConnections": 0 },
        { "stop": 7, "full": 9, "left": 9, "missed": 9, "missedConnections": 9 },
    ] }));
    let rows = |today| -> Vec<(u32, String, String)> {
        let rows = pressure(&line, &day, today, &stations).into_iter();
        rows.map(|row| (row.number, row.name, row.detail)).collect()
    };
    let row = |number, name: &str, detail: &str| (number, name.to_string(), detail.to_string());
    let worst = row(
        3,
        "C",
        "2 full · 6 left behind · 1 gave up · 1 missed a connection",
    );
    assert_eq!(
        rows(true),
        [
            worst.clone(),
            row(4, "D", "2 waiting now · 2 gave up"),
            row(2, "B", "5 waiting now")
        ]
    );
    assert_eq!(rows(false), [worst, row(4, "D", "2 gave up")]);
}

#[test]
fn stops_that_left_as_many_behind_go_by_who_waits_then_by_full_buses() {
    let line = line(json!({
        "waiting": [0, 1, 3, 3],
        "stops": [[0., 0.], [9., 0.], [18., 0.], [27., 0.]],
    }));
    let tied = |stop, full| json!({ "stop": stop, "full": full, "left": 4, "missed": 1, "missedConnections": 0 });
    let day = day(json!({ "pressure": [tied(0, 1), tied(1, 7), tied(2, 1), tied(3, 2)] }));
    let order = |today| -> Vec<u32> {
        let rows = pressure(&line, &day, today, &[]).into_iter();
        rows.map(|row| row.number).collect()
    };
    assert_eq!(order(true), [4, 3, 2, 1]);
    // Nobody counts as waiting on a day that is over, so full buses decide.
    // Stops that are the same in all of it keep the order of the route.
    assert_eq!(order(false), [2, 4, 1, 3]);
}

#[test]
fn a_new_line_has_one_day_and_says_when_it_began() {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let made = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 2],
        interval: 10,
    });
    assert!(made.problem.is_empty(), "{}", made.problem);
    let said = game.bus_report(1).unwrap();
    assert_eq!(
        said.summary,
        "2 buses · 2 stops · 0 total boardings · 0 completed · 0 gave up waiting"
    );
    assert_eq!(said.days.len(), 1);
    let today = &said.days[0];
    assert!(today.title.ends_with(" · so far") && today.partial);
    assert!(today.recording.starts_with("Recording began at "));
    assert!(
        today
            .recording
            .contains("Daily comparisons start at midnight.")
    );
    assert_eq!(today.no_pressure, "No departures recorded.");
    assert!(today.trips.is_empty() && said.rules.is_empty());

    game.advance(sim_wasm::steps_per_day() as u16 * 2);
    let said = game.bus_report(1).unwrap();
    assert!(said.days.len() > 1);
    assert!(said.days[0].title.ends_with(" · partial"));
    assert!(
        said.days[0]
            .recording
            .contains("Select a bar to compare days.")
    );
    assert!(game.bus_report(2).is_none());
}
