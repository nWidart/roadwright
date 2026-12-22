use super::*;
use crate::{BusEdit, classic_town};
use serde_json::json;

fn day(date: u32, change: serde_json::Value) -> Day {
    let mut day = json!({
        "day": date, "partial": false, "from": null, "boarded": 0, "shopping": 0,
        "completed": 0, "avgWait": null, "cars": null, "connections": 0,
        "missedConnections": 0, "missed": 0, "departures": 0, "full": 0, "left": 0,
        "pressure": [], "fares": null, "funding": null, "costs": null,
        "partialFinances": false,
    });
    for (key, value) in change.as_object().unwrap() {
        day[key] = value.clone();
    }
    serde_json::from_value(day).unwrap()
}

#[test]
fn a_chart_compares_the_days_and_marks_those_that_are_not_whole() {
    let history = [
        day(3, json!({ "avgWait": 0.1, "partial": true })),
        day(4, json!({ "avgWait": 2., "missed": 5 })),
        day(5, json!({})),
    ];
    let wait = MEASURES[3].chart(&history, &history[1]);
    assert_eq!(
        (wait.value.as_str(), wait.title.as_str()),
        ("12 min", "Average wait")
    );
    assert_eq!(wait.caption, "5 gave up waiting");
    let bars: Vec<_> = (wait.bars.iter())
        .map(|bar| (bar.value.as_str(), bar.label.as_str(), bar.height))
        .collect();
    assert_eq!(bars, [("<1", "3*", 0.05), ("12", "4", 1.), ("—", "5*", 0.)]);
    assert_eq!(wait.bars[0].spoken, "Day 3, Average wait: <1 min");
    assert_eq!(wait.bars[2].spoken, "Day 5, Average wait: unavailable");
    let cars = MEASURES[2].chart(&history, &history[2]);
    assert_eq!(
        (cars.value.as_str(), cars.caption.as_str()),
        ("—", "Missing departure data")
    );
}

#[test]
fn the_stop_that_leaves_the_most_people_behind_comes_first() {
    let line: Line = serde_json::from_value(json!({
        "id": 1, "name": "Line 1", "colour": null, "paused": false, "broken": false,
        "unfunded": false, "hour": 3, "periods": [], "scheduled": 1, "result": 0.,
        "stops": [[0., 0.], [9., 0.], [20., 5.], [30., 5.]], "interval": 10, "seats": 12,
        "waiting": [2, 0, 0, 0], "buses": [], "boarded": 0, "completed": 0, "missed": 0,
    }))
    .unwrap();
    let day = day(
        1,
        json!({ "pressure": [
            { "stop": 1, "full": 2, "left": 0, "missed": 1, "missedConnections": 1 },
            { "stop": 2, "full": 1, "left": 4, "missed": 0, "missedConnections": 0 },
        ]}),
    );
    let names: Vec<String> = ["A", "B", "C", "D"].map(String::from).into();
    let said = |today| -> Vec<_> {
        let rows = pressure(&line, &day, today, &names).into_iter();
        rows.map(|row| (row.number, row.name, row.detail)).collect()
    };
    let c = (3, "C".to_string(), "1 full · 4 left behind".to_string());
    let b = (
        2,
        "B".into(),
        "2 full · 1 gave up · 1 missed a connection".into(),
    );
    assert_eq!(said(false), [c.clone(), b.clone()]);
    assert_eq!(said(true), [c, b, (1, "A".into(), "2 waiting now".into())]);
}

#[test]
fn a_line_reports_its_day_and_keeps_to_the_days_it_has() {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let made = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 1],
        interval: 10,
    });
    assert_eq!(made.id, 1, "{}", made.problem);
    let first = game.bus_report(1, None).unwrap();
    assert_eq!(first.days.len(), 1);
    assert!(first.charts_note.contains("start at midnight"), "{first:?}");
    assert_eq!(first.no_pressure, "No departures recorded.");
    game.advance(3000);
    let now = game.bus_report(1, None).unwrap();
    assert_eq!(now.days.len(), 2);
    assert_eq!(now.day, now.days[1].day);
    assert!(now.days[0].title.ends_with(" · partial"));
    assert!(now.days[1].title.ends_with(" · so far"));
    assert!(now.summary.starts_with("1 bus · 2 stops · "));
    assert!(now.charts_note.starts_with("Select a bar "));
    assert_eq!((now.charts.len(), now.guide.len()), (6, 3));
    assert!(now.notes.is_empty(), "only numbered towns split the riders");
    assert!(now.money.is_some());

    let before = game.bus_report(1, Some(now.days[0].day)).unwrap();
    assert_eq!(before.day, now.days[0].day);
    assert!(before.charts_note.starts_with("Recording began at "));
    assert_eq!(game.bus_report(1, Some(99)).unwrap().day, now.day);
    assert!(game.bus_report(2, None).is_none());
}

#[test]
fn a_numbered_town_splits_commuters_from_shoppers() {
    let game = Game::generated(0);
    let street = game.suggest_street().unwrap();
    crate::generated_tests::settle(&game);
    game.0.lock().unwrap().sim.set_free_build(true);
    let y = street.from_y;
    let made = game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![street.from_x + 40., y, street.to_x - 40., y],
        periods: vec![0, 1],
        interval: 10,
    });
    assert_eq!(made.id, 1, "{}", made.problem);
    let notes = game.bus_report(1, None).unwrap().notes;
    assert!(notes[0].contains(" · 0 commute boardings · 0 shopping boardings"));
    assert!(notes[1].starts_with("The $6 bonus depends on"));
}
