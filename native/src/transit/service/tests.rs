use super::*;
use crate::classic_town;
use serde_json::{Value, json};

fn labels(lines: Value) -> Vec<Label> {
    serde_json::from_value(lines).unwrap()
}

#[test]
fn a_new_line_takes_the_next_number_and_a_free_colour() {
    let new = |lines: &[Label], copy| {
        let line = new_line(lines, copy);
        (line.name, line.colour)
    };
    assert_eq!(new(&[], 0), ("Line 1".into(), 0));
    // Line 2 has no colour of its own, so it shows the second one.
    let lines = labels(json!([
        { "id": 2, "name": "East", "colour": null },
        { "id": 4, "name": "The long way around the old harbour", "colour": 0 },
    ]));
    assert_eq!(new(&lines, 0), ("Line 5".into(), 2));
    assert_eq!(new(&lines, 2), ("Copy of East".into(), 2));
    assert_eq!(new(&lines, 4).0, "Copy of The long way around the ");
    let all: Vec<_> = (0..8)
        .map(|i| json!({ "id": i + 1, "name": "", "colour": i }))
        .collect();
    assert_eq!(new(&labels(all.into()), 0), ("Line 9".into(), 0));
}

#[test]
fn a_longer_gap_skips_the_buses_that_bring_nothing() {
    let step = |buses, limit| {
        let steps = steps(0, 4, buses, limit);
        (steps.more, steps.fewer, steps.longer)
    };
    assert_eq!(step(0, 3), (Some(1), None, None));
    assert_eq!(step(2, 3), (Some(3), Some(1), Some(1)));
    assert_eq!(step(3, 3), (None, Some(2), Some(2)));
    assert_eq!(step(6, 3), (None, Some(5), Some(2)));
    assert_eq!(step(6, 9), (None, Some(5), Some(5)));
    assert_eq!(
        (label(3, 5), label(0, 1)),
        ("Late".into(), "All day".into())
    );
}

#[test]
fn an_hour_tells_its_trips_and_its_peak_load() {
    let day = |first: [u32; 3]| {
        let mut hourly = vec![[0; 3]; 24];
        hourly[7] = first;
        History { hourly }
    };
    let periods = [(6, 2), (10, 1), (16, 2), (20, 0)];
    let shifts = vec![1; 24];
    let days = [day([3, 1, 5]), day([2, 0, 11])];
    let (bars, measured) = hours(&days, 12, &shifts, &periods);
    assert!(measured);
    assert_eq!(bars[7].demand, 6);
    assert_eq!(bars[7].reading, "07:00 · 6 trips · Peak load 92% · Morning");
    // The night runs on until the first period starts.
    assert_eq!(bars[3].reading, "03:00 · 0 trips · Peak load 0% · Night");
    assert_eq!(bars[3].period, 3);
    let (bars, measured) = hours(&[day([0; 3])], 12, &shifts, &periods);
    assert!(!measured);
    assert_eq!(bars[12].reading, "12:00 · 1 shifts · Daytime");
}

fn river() -> (std::sync::Arc<Game>, BusProposal) {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let draft = BusProposal {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 2],
        interval: 10,
    };
    (game, draft)
}

#[test]
fn a_new_name_leaves_the_buses_and_their_riders_alone() {
    let (game, mut draft) = river();
    let saved = game.save_bus_line(draft.clone(), " River ".into(), 3);
    assert_eq!((saved.id, saved.problem.as_str()), (1, ""));
    assert_eq!(game.new_bus_line(0).name, "Line 2");
    game.advance(700);
    let read = || -> Value { serde_json::from_str(&game.bus_lines()).unwrap() };
    let before = read();
    assert_eq!(
        (&before[0]["name"], &before[0]["colour"]),
        (&json!("River"), &json!(3))
    );
    draft.id = 1;
    assert_eq!(game.save_bus_line(draft.clone(), "East".into(), 4).id, 1);
    let mut after = read();
    assert_eq!(after[0]["name"], "East");
    after[0]["name"] = before[0]["name"].clone();
    after[0]["colour"] = before[0]["colour"].clone();
    assert_eq!(after, before);

    // A refused service keeps the old name too.
    draft.periods = vec![0, 2, 8, 1];
    let refused = game.save_bus_line(draft.clone(), "West".into(), 5);
    assert!(!refused.problem.is_empty());
    assert_eq!(read()[0]["name"], "East");
    draft.periods = vec![6, 1, 16, 2, 20, 0];
    assert_eq!(game.save_bus_line(draft, "West".into(), 5).id, 1);
    assert_eq!(read()[0]["periods"], json!([[6, 1], [16, 2], [20, 0]]));
}

#[test]
fn a_draft_has_a_schedule_and_a_saved_line_can_give_a_bus_away() {
    let (game, mut draft) = river();
    let plan = game.bus_schedule(draft.clone()).unwrap();
    assert_eq!((plan.hours.len(), plan.periods.len()), (24, 1));
    assert_eq!(plan.legend, "Estimated shift starts and ends within reach");
    draft.periods = vec![9, 1, 6, 1];
    assert!(game.bus_schedule(draft.clone()).is_none());
    draft.periods = vec![0, 2];
    assert_eq!(game.save_bus_line(draft.clone(), String::new(), 0).id, 1);
    assert!(game.bus_move(1).is_none(), "there is no other line");
    draft.periods = vec![0, 1];
    assert_eq!(game.save_bus_line(draft, "East".into(), 1).id, 2);
    let step = game.bus_move(1).unwrap();
    assert_eq!((step.bus.as_str(), step.wait.as_str()), ("Bus 2", ""));
    assert_eq!(
        (step.targets[0].id, step.targets[0].name.as_str()),
        (2, "East")
    );
    assert!(game.bus_move(2).is_none(), "its only bus stays");
}

#[test]
fn a_draft_without_a_route_can_have_every_bus() {
    let (game, mut draft) = river();
    let more = |draft: &BusProposal| game.bus_schedule(draft.clone()).unwrap().periods[0].more;
    draft.periods = vec![0, 5];
    // The route and the gap leave no use for a sixth bus.
    assert_eq!(more(&draft), None);
    // One stop has no route yet, and nor has a line that has none at all.
    draft.stops.truncate(2);
    assert_eq!(more(&draft), Some(6));
    draft.stops.clear();
    assert_eq!(more(&draft), Some(6));
    draft.periods = vec![0, 6];
    assert_eq!(more(&draft), None);
}

#[test]
fn only_an_empty_bus_moves_and_only_to_a_line_with_room() {
    let line = |id: u32, fleet: usize, change: Value| -> Line {
        let bus = json!({ "load": 0, "next": 0, "at": 0, "moving": false });
        let mut line = json!({
            "id": id, "name": format!("Line {id}"), "paused": false, "broken": false,
            "unfunded": false, "hour": 9, "periods": [], "scheduled": fleet, "result": 0.,
            "stops": [[0., 0.], [9., 0.]], "interval": 10, "seats": 12, "waiting": [0, 0],
            "buses": vec![bus; fleet],
        });
        for (key, value) in change.as_object().unwrap() {
            line[key] = value.clone();
        }
        serde_json::from_value(line).unwrap()
    };
    let mut lines = vec![
        line(1, 3, json!({})),
        line(2, 1, json!({ "paused": true })),
        line(3, 1, json!({ "broken": true })),
        line(4, 6, json!({})),
        line(5, 5, json!({})),
    ];
    let said = bus_move(&lines, 1).unwrap();
    let targets: Vec<_> = said.targets.iter().map(|line| line.id).collect();
    assert_eq!((said.bus.as_str(), targets), ("Bus 3", vec![5]));
    assert!(said.wait.is_empty());

    // Only the last bus moves, so only its riders matter.
    lines[0].buses[0].load = 2;
    assert!(bus_move(&lines, 1).unwrap().wait.is_empty());
    lines[0].buses[2].load = 1;
    assert_eq!(
        bus_move(&lines, 1).unwrap().wait,
        "Wait for Bus 3 to empty before moving it."
    );
    lines[0].paused = true;
    assert!(bus_move(&lines, 1).is_none());
}
