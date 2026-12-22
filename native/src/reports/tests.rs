use super::*;
use crate::{classic_town, generated_tests::settle, restore};

fn roads(json: serde_json::Value) -> Roads {
    serde_json::from_value(json).unwrap()
}

fn repair(matched: u32, missing: u32) -> serde_json::Value {
    serde_json::json!({
        "matched": matched, "before": 40.0, "after": 31.5, "faster": 3, "slower": 1,
        "missing": missing, "new": 2, "unmatched": 5, "used": 2, "used_faster": 1,
    })
}

fn peak(node: Option<u32>) -> serde_json::Value {
    serde_json::json!({
        "node": node, "x": 8.0, "y": 9.0, "day": 4, "time": "08:10", "approach": "north",
        "exit": "east", "lane": 2, "queue": 7, "samples": 3,
    })
}

#[test]
fn a_day_adds_up_like_the_statement_of_the_town() {
    let game = Game::generated(0);
    settle(&game);
    assert!(game.progression().day_report.is_none());
    assert_eq!(
        game.progression().pay_record,
        "Level up to earn more money and unlock map tiles."
    );
    let mut nights = 0;
    for _ in 0..4 {
        let Some(night) = game.advance(2400).midnight else {
            continue;
        };
        nights += 1;
        let report = night.report.unwrap();
        let accounts: serde_json::Value = serde_json::from_str(&game.accounts()).unwrap();
        let day = accounts["days"].as_array().unwrap().last().unwrap();
        assert_eq!(report.day, day["day"].as_u64().unwrap() as u32);
        assert_eq!(report.operating, day["operating"].as_f64().unwrap());
        assert_eq!(report.relief, day["relief"].as_f64().unwrap());
        assert_eq!(
            report.deliveries,
            day["activity"]["deliveries"].as_f64().unwrap()
        );
        let said = format!("Operating result {}.", signed(report.operating));
        assert!(report.paid.starts_with(&said) && report.record.ends_with(&said));
        assert_eq!(game.progression().day_report.unwrap().paid, report.paid);
        assert_eq!(game.progression().pay_record, report.record);
        assert_eq!(report.title, format!("Day {} is done", report.day));
        assert!(report.missed.is_some());
    }
    assert!(nights >= 3);
    // The day report is worked out again after a reload.
    let paid = game.progression().day_report.unwrap().paid;
    let copy = crate::restore_town(game.save(), true).unwrap();
    assert_eq!(copy.progression().day_report.unwrap().paid, paid);
}

#[test]
fn deliveries_buses_relief_and_missed_income_are_named_apart() {
    // Farm trucks arrive in this scenario, so a day has deliveries.
    let game = Game::generated(0);
    settle(&game);
    let mut seen = false;
    for _ in 0..8 {
        if let Some(report) = game.advance(2400).midnight.and_then(|n| n.report) {
            assert_eq!(
                report.paid.contains("Includes deliveries +$"),
                report.deliveries > 0.
            );
            seen |= report.deliveries > 0.;
            assert_eq!(
                report.paid.contains(" Missed shift income: $"),
                report.missed.is_some_and(|m| m > 0)
            );
        }
    }
    assert!(seen, "no farm truck arrived");
}

#[test]
fn an_older_town_names_its_worst_junction_and_free_build_pays_nothing() {
    let game = classic_town(Some("peak".into())).unwrap();
    assert!(game.road_report().is_none());
    game.set_free_build(true);
    assert_eq!(game.progression().pay_record, "Free build is on.");
    assert_eq!(game.progression().pay_rules, "");
    let night = game.advance(4000).midnight.unwrap().report.unwrap();
    assert!(night.record.ends_with("$0. Free build at midnight."));
    assert_eq!(night.missed, None);
    if let Some(note) = night.note {
        assert!(note.text.starts_with("Worst junction: "));
        assert!(matches!(note.link, DayLink::Junction { .. }));
    }
    let tools = restore(game.save()).unwrap();
    tools.unlock_tools();
    tools.set_free_build(false);
    let state = tools.0.lock().unwrap();
    assert_eq!(
        record(&state.sim, None),
        "The crew gets paid at the end of each day."
    );
}

#[test]
fn the_road_report_counts_who_came_back_and_where_they_queued() {
    let read = |repair, original, peak, loads| {
        roads(serde_json::json!({
            "repair": repair, "recent": true, "peak": peak, "original": original, "loads": loads,
        }))
        .report("change".into())
    };
    let none = serde_json::Value::Null;
    assert!(read(none.clone(), none.clone(), none.clone(), 0).is_none());
    let report = read(repair(4, 1), peak(None), peak(Some(3)), 6).unwrap();
    assert_eq!(
        report.counts,
        "Townwide · 1 slower · 1 missing · 2 new · 5 changed home or job. Only repeat trips count in both averages. Check Trip access for gaps. After a repair, wait for the next shift to see who returns."
    );
    assert_eq!(
        report.users,
        "2 of 4 repeat commuters drove on the edited roads. 1 were faster."
    );
    let labels: Vec<_> = report.queues.iter().map(|q| q.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Before edit · Day 4 at 08:10 · 7 queued from north to east · lane 2 · Show former location",
            "Last rush · Day 4 at 08:10 · 7 queued from north to east · lane 2 · Open lanes",
        ]
    );
    assert_eq!(report.loads, "6 loads delivered last day.");
    let report = read(none.clone(), none.clone(), none, 2).unwrap();
    assert!(report.counts.is_empty() && report.queues.is_empty());
}

#[test]
fn the_card_at_midnight_prefers_a_recent_repair_then_the_rush() {
    let sim = &Game::generated(0).0.into_inner().unwrap().sim;
    let daily = |repair, recent, peak, loads| {
        roads(serde_json::json!({
            "repair": repair, "recent": recent, "peak": peak, "original": null, "loads": loads,
        }))
        .daily(sim)
    };
    let none = serde_json::Value::Null;
    let change = sim.commute_change();
    assert_eq!(
        daily(repair(4, 0), true, peak(None), 0),
        format!("Townwide · {change}. 2 of 4 drove on the edited roads.")
    );
    assert_eq!(daily(repair(0, 0), true, peak(None), 0), change);
    assert_eq!(
        daily(repair(4, 0), false, peak(None), 0),
        "Day 4 at 08:10 · 7 queued from north to east · lane 2"
    );
    assert_eq!(
        daily(none.clone(), false, none.clone(), 3),
        "3 loads delivered today."
    );
    assert_eq!(daily(none.clone(), false, none, 0), "");
}

#[test]
fn a_repair_in_a_played_town_reaches_the_report() {
    let game = Game::generated(0);
    settle(&game);
    game.advance(5000);
    let street = {
        let state = game.0.lock().unwrap();
        let roads = state.sim.buildings();
        (roads[0], roads[1])
    };
    let removal = game.road_removal(street.0, street.1 + 18., 30.).unwrap();
    assert!(game.remove_road(removal.road, removal.revision) && game.undo());
    game.advance(5000);
    let report = game.road_report().unwrap();
    let change = game.0.lock().unwrap().sim.commute_change();
    assert_eq!(report.change, change);
    if let Some(repair) = &report.repair {
        assert!(report.counts.starts_with("Townwide · "));
        assert!(repair.used <= repair.matched);
    }
}

#[test]
fn every_priced_edit_says_what_it_adds_to_the_daily_upkeep() {
    use crate::{ClipboardTarget, RoadEdit, StreetShape};
    let game = classic_town(Some("river".into())).unwrap();
    let web = |cost: i32| {
        let mut sim = Sim::from_bytes(&game.save()).unwrap();
        sim.upkeep_change(cost)
    };
    let bridge = game
        .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
        .unwrap();
    assert!(bridge.upkeep > 0);
    assert_eq!(bridge.upkeep, web(bridge.cost));
    // The first $500 of roads need no upkeep, so build past that first.
    assert!(game.build_street(bridge.id));
    assert!(web(500) > 0);

    let removal = game.road_removal(250., 400., 16.).unwrap();
    assert!(removal.upkeep < 0);
    assert_eq!(removal.upkeep, web(-removal.refund));

    let ring = game.preview_layout(1, 130., 600., 6., 0.).unwrap();
    assert!(ring.cost > 0, "{}", ring.note);
    assert_eq!(ring.upkeep, web(ring.cost));

    let brush = RoadEdit::Brush {
        path: vec![200., 400., 300., 400.],
        large: true,
    };
    let brushed = game.change_road(brush, 6., false).unwrap();
    assert!(brushed.cost < 0);
    assert_eq!(brushed.upkeep, web(brushed.cost));

    let cut = game
        .preview_clipboard(ClipboardTarget::Box {
            ax: 60.,
            ay: 300.,
            bx: 450.,
            by: 500.,
            roads: true,
            buildings: false,
        })
        .unwrap();
    assert!(cut.cost < 0);
    assert_eq!(cut.upkeep, web(cut.cost));

    game.set_free_build(true);
    let free = game.road_removal(250., 400., 16.).unwrap();
    assert_eq!((free.refund, free.upkeep), (0, 0));
}
