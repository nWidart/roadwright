use super::*;
use crate::{classic_town, generated_tests::settle};

fn day(workers: u32, on_time: u32, operating: f64, missed: Option<u32>) -> DayReport {
    let game = classic_town(Some("peak".into())).unwrap();
    let night = game.advance(4000).midnight.unwrap();
    DayReport {
        day: 12,
        workers,
        on_time,
        operating,
        missed,
        ..night.report.unwrap()
    }
}

#[test]
fn the_overview_starts_with_four_numbers_and_their_layers() {
    let game = Game::generated(0);
    let glance = game.town_glance();
    let said: Vec<_> = glance
        .vitals
        .iter()
        .map(|v| [v.title.as_str(), &v.value, &v.note])
        .collect();
    assert_eq!(
        said,
        [
            ["Happiness", "–", "No residents"],
            ["Average trip", "–", "No completed trips"],
            ["On the road", "0 cars", ""],
            ["Jobs filled", "0 of 0", ""],
        ]
    );
    use ReadingLayer::{Access, Mood, Traffic, Usage};
    let layers: Vec<_> = glance.vitals.iter().map(|v| v.layer).collect();
    assert!(layers == [Mood, Traffic, Usage, Access]);
    assert!(glance.vitals.iter().all(|v| v.trend.is_empty()));
    assert_eq!(glance.people, "0 people");
    // City levels say more than the growth, and the day has not ended.
    assert!(glance.growth.is_none());
    let waiting = glance.last_day.unwrap();
    assert_eq!(waiting.note, "The first daily result arrives at midnight.");
    assert!(waiting.title.is_empty() && waiting.result.is_empty());
}

#[test]
fn the_numbers_follow_the_town_and_change_nothing_in_it() {
    let game = Game::generated(0);
    settle(&game);
    let mut seen_trip = false;
    for _ in 0..60 {
        game.advance(100);
        let before = game.save();
        let glance = game.town_glance();
        assert_eq!(before, game.save());
        let state = game.0.lock().unwrap();
        let web = state.sim.glance();
        assert_eq!(glance.people, count(web[0] as u32, "person", "people"));
        let [happy, trip, cars, jobs] = &glance.vitals[..] else {
            panic!("four numbers");
        };
        if web[5] >= 0. {
            assert_eq!(happy.value, whole_percent(web[5]));
        }
        if web[4] >= 0. {
            seen_trip = true;
            assert_eq!(trip.value, format!("{} s", (web[4] + 0.5).floor()));
            assert!(trip.note.ends_with("× empty-road time"));
        }
        assert_eq!(cars.value, format!("{} cars", state.sim.vehicle_count()));
        assert_eq!(cars.note.is_empty(), state.sim.queued_vehicles() == 0);
        assert_eq!(jobs.value, format!("{} of {}", web[7], web[8]));
        assert!(jobs.trend.is_empty());
        assert_eq!(
            cars.trend.iter().map(Vec::len).sum::<usize>(),
            state.history.samples().len()
        );
    }
    assert!(seen_trip, "nobody drove");
}

#[test]
fn a_trend_joins_readings_and_leaves_gaps() {
    let at = |x, y| TrendPoint { x, y };
    assert!(trend(vec![]).is_empty());
    assert!(trend(vec![None, Some(3.), None]).is_empty());
    assert_eq!(
        trend(vec![Some(4.), Some(4.)]),
        [[at(0., 0.5), at(1., 0.5)]]
    );
    assert_eq!(
        trend(vec![None, Some(10.), Some(30.), None, Some(20.)]),
        [vec![at(0.25, 1.), at(0.5, 0.)], vec![at(1., 0.5)]]
    );
}

#[test]
fn the_last_day_says_what_late_arrivals_cost() {
    let said =
        |report, paid, free, unfunded| last_day(Some(&report), paid, free, unfunded).unwrap();
    let late = said(day(239, 199, 489., Some(40)), true, false, 0);
    assert_eq!((&*late.title, &*late.day), ("Yesterday", "Day 12"));
    assert_eq!((&*late.result, late.loss), ("+$489", false));
    assert_eq!(late.on_time, "199 of 239");
    assert!((late.share - 199. / 239.).abs() < 1e-6);
    assert_eq!(late.note, "Late arrivals cost the town $40.");
    assert!(late.warning.is_empty());

    let quiet = said(day(0, 0, -20., Some(0)), true, false, 2);
    assert_eq!((&*quiet.result, quiet.loss), ("−$20", true));
    assert!(quiet.on_time.is_empty() && quiet.note.is_empty() && quiet.share == 0.);
    assert_eq!(
        quiet.warning,
        "Bus service paused for lack of funds. Resume it under Transport, in Lines."
    );

    let free = said(day(5, 5, 0., None), false, true, 2);
    assert_eq!(
        free.note,
        "Free build was on at midnight, so the day paid nothing."
    );
    assert!(free.warning.is_empty());
    assert_eq!(last_day(None, false, true, 0), None);
}

#[test]
fn a_town_without_levels_says_how_it_grows() {
    let game = classic_town(Some("river".into())).unwrap();
    assert!(game.town_glance().growth.is_none());
    game.unlock_tools();
    let growth = game.town_glance().growth.unwrap();
    assert_eq!(growth.pace, "Waiting for commutes or deliveries.");
    assert!(!growth.title.is_empty() && !growth.title.contains(" · "));
    game.advance(4000);
    assert_eq!(
        game.town_glance().growth.unwrap().pace,
        "Growth slows when trips take 1.5× as long as on empty roads, and stops at 2.2×."
    );
}
