use super::*;
use crate::{StreetShape, classic_town, restore};

const WEST: &str = r#"[{"id":1,"name":"West","parent":0,"market":1,"cells":[[1,2],[-1,2]]},{"id":2,"name":"Bay","parent":1,"market":3,"cells":[[-1,2]]}]"#;

#[test]
fn areas_share_history_with_roads_and_survive_a_save() {
    let game = classic_town(Some("river".into())).unwrap();
    let preview = game
        .preview_street(130., 400., 370., 400., 12., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(preview.id));
    let before = game.map();
    assert!(game.set_areas(WEST.into(), before.revision).is_empty());
    let after = game.map();
    assert_eq!(after.revision, before.revision + 1);
    assert_eq!(after.roads, before.roads);
    assert!(after.town_pins.contains("West") && !after.town_pins.contains("Bay"));
    assert!(game.area_report().contains("Bay"));
    let copy = restore(game.save()).unwrap();
    assert_eq!(copy.map().town_pins, after.town_pins);
    assert!(!copy.undo());
    assert!(game.undo());
    assert_eq!(game.map().town_pins, "[]");
    assert_eq!(game.map().roads, before.roads);
    assert!(game.undo());
    assert_ne!(game.map().roads, before.roads);
    assert!(game.redo() && game.redo());
    let before_removal = game.save();
    assert_eq!(game.map().town_pins, after.town_pins);
    assert!(game.set_areas("[]".into(), game.map().revision).is_empty());
    assert_eq!(game.map().town_pins, "[]");
    assert!(game.undo());
    assert!(game.save() == before_removal);
}

#[test]
fn rejected_or_stale_edits_leave_the_plan_and_history_alone() {
    let game = classic_town(None).unwrap();
    let revision = game.map().revision;
    assert!(game.set_areas(WEST.into(), revision).is_empty());
    let saved = game.save();
    assert!(!game.set_areas("[]".into(), revision).is_empty());
    assert_eq!(
        game.set_areas(WEST.replace("[[-1,2]]", "[[0,2]]"), revision + 1),
        "Districts must stay inside their town."
    );
    assert_eq!(game.save(), saved);
    assert_eq!(game.map().revision, revision + 1);
    assert!(game.undo() && !game.undo());
}

#[test]
fn the_report_of_a_numbered_town_has_arrivals_bus_visits_and_the_second_town() {
    use serde_json::Value;
    let read = |game: &crate::Game| -> Value { serde_json::from_str(&game.area_report()).unwrap() };
    let game = crate::Game::generated(0);
    crate::generated_tests::settle(&game);
    game.advance(5000);
    let report = read(&game);
    let arrivals = report["arrivals"].as_array().unwrap();
    assert!(!arrivals.is_empty(), "someone reached work today");
    assert_eq!(arrivals[0][0].as_array().unwrap().len(), 2);
    assert!(report["busVisits"].is_array() && report["visits"].is_array());
    // The ring has a place on the map while the report has a plan for it.
    if !report["plan"].is_null() {
        assert!(report.get("focus").is_some());
    }
    let older = read(&classic_town(None).unwrap());
    assert!(older["arrivals"].is_null() && older["busVisits"].is_null());
    assert!(older.get("focus").is_none_or(Value::is_null));
}

/// West has a district, Bay, on its left cell. East is on its own. A pair
/// goes from a home to a job or a shop, in metres.
fn crossings(numbered: bool) -> Vec<AreaNotes> {
    let (west, bay, east, wild) = ([30., 60.], [-10., 60.], [130., 60.], [500., 500.]);
    let mut report = serde_json::json!({
        "areas": [
            {"id": 1, "name": "West", "parent": 0, "cells": [[1, 2], [-1, 2]]},
            {"id": 2, "name": "Bay", "parent": 1, "cells": [[-1, 2]]},
            {"id": 3, "name": "East", "parent": 0, "cells": [[5, 2]]}
        ],
        "commutes": [[west, wild], [west, east], [east, west], [bay, east], [bay, west]],
        "visits": [[west, bay], [east, bay], [bay, bay]],
    });
    if numbered {
        report["arrivals"] = serde_json::json!([[east, west]]);
        report["busVisits"] = serde_json::json!([[east, bay]]);
    }
    let report: Report = serde_json::from_value(report).unwrap();
    report.areas.iter().map(|a| notes(&report, a)).collect()
}

fn lines(notes: &AreaNotes) -> Vec<String> {
    let line = |border: &AreaBorderNotes| {
        let counts = border.counts.iter();
        let counts: Vec<_> = counts.map(|c| format!("{} {}", c.label, c.value)).collect();
        format!("{}: {}", border.name, counts.join(", "))
    };
    notes.borders.iter().map(line).collect()
}

#[test]
fn an_area_counts_who_crosses_its_border() {
    let notes = crossings(true);
    assert_eq!(
        lines(&notes[0]),
        [
            "Unassigned: Jobs 0 in · 1 out, Arrivals 0 in · 0 out, Visits 0 in · 0 out",
            "East: Jobs 1 in · 2 out, Arrivals 1 in · 0 out, Visits 1 in · 0 out",
        ]
    );
    // A district names the rest of its own town.
    assert_eq!(
        lines(&notes[1]),
        [
            "East: Jobs 0 in · 1 out, Arrivals 0 in · 0 out, Visits 1 in · 0 out",
            "Rest of town: Jobs 0 in · 1 out, Arrivals 0 in · 0 out, Visits 1 in · 0 out",
        ]
    );
    assert_eq!(notes[1].no_borders, "");
    assert_eq!(
        notes[1].bus_visits,
        "Shop visits by bus · 1 of 3 admissions here in the last 24 game hours, including local shoppers."
    );
    assert!(notes[2].bus_visits.contains("0 of 0 admissions"));
    assert!(
        notes[0]
            .note
            .starts_with("Jobs show current assignments. Arrivals count")
    );
}

#[test]
fn an_older_town_counts_workers_and_no_bus_visits() {
    let notes = crossings(false);
    assert_eq!(
        lines(&notes[2]),
        ["West: Workers 2 in · 1 out, Visits 0 in · 1 out"]
    );
    assert_eq!(notes[2].bus_visits, "");
    assert!(
        notes[2]
            .note
            .starts_with("Workers show current job assignments. Visits count")
    );
}

#[test]
fn the_notes_follow_the_areas_of_the_report() {
    let game = classic_town(Some("river".into())).unwrap();
    assert!(game.noted_areas().notes.is_empty());
    assert!(game.set_areas(WEST.into(), game.map().revision).is_empty());
    let NotedAreas { report, notes } = game.noted_areas();
    assert_eq!(report, game.area_report());
    assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(
        notes[0].no_borders,
        "No cross-border jobs or shop visits yet."
    );
}

/// The web game writes these words. A phone must not drift from them.
#[test]
fn the_markets_have_the_words_of_the_web() {
    let web = concat!(
        include_str!("../../../app/src/progress/region.ts"),
        include_str!("../../../app/src/progress/areas.ts")
    );
    for market in area_markets() {
        assert!(
            web.contains(&format!("'{}'", market.name)),
            "{}",
            market.name
        );
        assert!(web.contains(&market.supply), "{}", market.supply);
    }
}
