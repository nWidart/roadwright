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
