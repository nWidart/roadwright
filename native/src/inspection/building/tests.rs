use super::*;
use crate::{InspectionFrame, InspectionRequest, classic_town, generated_tests::settle};
use serde_json::{Value, json};

fn read(value: Value) -> Report {
    serde_json::from_value(value).unwrap()
}

fn shop() -> Value {
    json!({
        "at": [10.0, 20.0], "kind": "shop", "places": 8, "taken": 6, "shoppers": 9,
        "shopping": 4, "shop_staff": 3, "takes": ["Food", "Steel"], "supplied": ["Food"],
        "satisfaction": 0.65, "has_trip": true,
        "needs": [{"title": "Supply Delivery", "state": "unmet", "cost": 0.25}],
        "people": [],
    })
}

fn worker(id: &str, feeling: &str, stuck: bool, drive: Option<f64>) -> Value {
    json!({
        "id": id, "name": "Ada", "doing": "At work", "stuck": stuck, "drive": drive,
        "feeling": feeling, "works": true, "driving": false, "here": true,
    })
}

#[test]
fn a_shop_tells_its_staff_its_room_and_its_largest_deduction() {
    let sources = [10., 20., 0.254, 119.6, 0., 0.];
    let notes = describe(&read(shop()), &sources, true);
    assert_eq!(notes.summary, "6 of 8 jobs filled · 3 on site");
    assert_eq!(notes.products, "1 of 2 products supplied");
    assert_eq!(
        notes.capacity[..2],
        [
            "4 shopping · 5 free",
            "Current capacity with 3 on site is 9 shoppers."
        ]
    );
    assert_eq!(notes.emissions, "Emissions now · Air 25% · 120 m");
    assert_eq!((notes.score, notes.mood), (65, BuildingMood::Fair));
    assert_eq!(notes.verdict, "Fairly satisfied");
    assert_eq!(
        notes.reason,
        "Largest deduction · supply delivery (−25 points)."
    );
    assert_eq!(notes.score_label, "Building satisfaction");

    let mut full = shop();
    full["shopping"] = json!(9);
    full["shop_staff"] = Value::Null;
    let notes = describe(&read(full.clone()), &[], false);
    assert_eq!(notes.summary, "6 of 8 workers · 9 of 9 here now");
    assert!(notes.capacity.is_empty() && notes.emissions.is_empty());
    full["shop_staff"] = json!(3);
    assert_eq!(
        describe(&read(full), &[], true).capacity[0],
        "9 shopping · Full"
    );
}

#[test]
fn a_score_without_trips_is_provisional() {
    let mut home = shop();
    home["kind"] = json!("home");
    home["satisfaction"] = json!(1.0);
    home["needs"] = json!([{"title": "Work", "state": "pending", "cost": 0.0}]);
    let notes = describe(&read(home.clone()), &[], true);
    assert_eq!(notes.mood, BuildingMood::Pending);
    assert_eq!(notes.verdict, "Waiting for trips");
    assert_eq!(notes.reason, "No measured commute yet.");
    assert_eq!(notes.score_label, "Building satisfaction · Provisional");
    let notes = describe(&read(home.clone()), &[], false);
    assert_eq!(notes.reason, "No measured drive to work yet.");
    home["needs"] = json!([]);
    home["has_trip"] = json!(false);
    let notes = describe(&read(home.clone()), &[], true);
    assert_eq!(notes.reason, "No completed trip yet.");
    home["has_trip"] = json!(true);
    let notes = describe(&read(home), &[], true);
    assert_eq!(
        (notes.verdict.as_str(), notes.reason.as_str()),
        ("Satisfied", "It has all it needs.")
    );
}

#[test]
fn people_come_worst_off_first_with_feelings_in_words() {
    let mut place = shop();
    place["people"] = json!([
        worker("1", "happy", false, Some(3.0)),
        worker("2", "bored", false, Some(1.04)),
        worker("3", "leaving", false, None),
        worker("4", "bored", true, None),
        worker("5", "bored", false, Some(1.25)),
    ]);
    let notes = describe(&read(place.clone()), &[], true);
    let order: Vec<_> = notes.people.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(order, ["3", "4", "5", "2", "1"]);
    let [first, _, fifth, ..] = &notes.people[..] else {
        panic!();
    };
    assert_eq!(first.feeling, "Bored for so long they may move out");
    assert_eq!((first.drive.as_str(), first.pace), ("—", DrivePace::None));
    assert_eq!(first.drive_note, "No measured commute yet");
    assert_eq!(fifth.drive, "1.3×");
    assert_eq!(
        fifth.label,
        "Ada. Bored. At work Commute: 1.3× the reference time."
    );
    assert_eq!(notes.people[4].pace, DrivePace::Bad);
    let facts: Vec<_> = notes
        .facts
        .iter()
        .map(|f| (f.value.as_str(), f.label.as_str()))
        .collect();
    assert_eq!(
        facts,
        [
            ("6 / 8", "jobs filled"),
            ("1.8×", "commute"),
            ("5", "at work now")
        ]
    );
    let older = describe(&read(place), &[], false);
    assert_eq!(older.facts[1].label, "drive to work");
    assert_eq!(
        older.people[2].label,
        "Ada. Bored. At work Drive to work: 1.3× as long as on empty roads."
    );
}

fn picks(game: &Game) -> Vec<InspectionFrame> {
    let rows = game.map().buildings;
    rows.as_chunks::<6>()
        .0
        .iter()
        .map(|&[x, y, ..]| {
            game.inspect(InspectionRequest::Building { x, y })
                .expect("a building")
        })
        .collect()
}

#[test]
fn every_building_of_a_played_town_has_its_notes() {
    let game = Game::generated(0);
    settle(&game);
    game.advance(5000);
    let mut emitting = 0;
    let mut staffed = 0;
    for frame in picks(&game) {
        let report: Value = serde_json::from_str(&frame.report).unwrap();
        let notes = frame.building.unwrap();
        assert_eq!(
            notes.people.len(),
            report["people"].as_array().unwrap().len()
        );
        assert!(frame.noise_route.is_empty(), "no letter is open here");
        emitting += u32::from(!notes.emissions.is_empty());
        staffed += u32::from(!notes.capacity.is_empty());
        let at = &report["at"];
        let reach = game.bus_reach(
            at[0].as_f64().unwrap() as f32,
            at[1].as_f64().unwrap() as f32,
        );
        assert_eq!(
            reach.is_some(),
            report["people"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["works"] == true)
        );
    }
    assert!(staffed > 0);
    assert!(emitting > 0, "the farm is at work");
    assert!(game.bus_reach(f32::NAN, 0.).is_none());

    // The older towns have neither.
    let game = classic_town(Some("river".into())).unwrap();
    for frame in picks(&game) {
        let notes = frame.building.unwrap();
        assert!(notes.emissions.is_empty() && notes.capacity.is_empty());
    }
}
