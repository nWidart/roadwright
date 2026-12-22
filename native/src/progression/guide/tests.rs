use super::*;
use crate::{Game, classic_town, generated_tests::settle};
use sim::town::{Challenge, PenaltyKind, SatisfactionPenalty, ShopOrder};
use std::sync::Arc;

fn journey(state: &'static str) -> Journey {
    Journey {
        worker: "7".into(),
        name: "Ada",
        state,
        shift: "Day 1 · 08:00".into(),
        home: [1., 2.],
        job: [3., 4.],
        workplace: "Small shop",
        junction: Some([5., 6.]),
    }
}

/// A town that has every kind of building, at a level of its own.
fn at_level(level: u32) -> (Sim, MissionStatus) {
    let game = Game::generated(0);
    settle(&game);
    let sim = crate::load(&game.save(), true).unwrap();
    let mut status = sim.mission_survey();
    status.level = level;
    status.all_placed = true;
    status.unplaced_count = 0;
    status.journey = None;
    status.waiting.clear();
    (sim, status)
}

fn labels(items: &[GuideItem]) -> Vec<String> {
    items
        .iter()
        .flat_map(|item| match item {
            GuideItem::Heading { text } | GuideItem::Text { text } => vec![text.clone()],
            GuideItem::Stops { stops: all } | GuideItem::Buttons { buttons: all } => {
                all.iter().map(|a| a.label.clone()).collect()
            }
            GuideItem::Preview { label, .. } => vec![label.clone()],
        })
        .collect()
}

fn game_with(sim: &Sim) -> Arc<Game> {
    crate::restore_town(sim.save(), true).unwrap()
}

#[test]
fn a_new_numbered_town_starts_with_a_street_and_no_older_card() {
    let game = Game::generated(0);
    let town = game.progression();
    assert!(town.objective.is_none());
    let card = town.card.unwrap();
    assert_eq!(
        labels(&card.guide),
        ["Draw a two-way street near farmland", "Preview a street"]
    );
    assert_eq!((card.goals, card.goal_count), (0, 5));
    assert_eq!(card.summary, "0/5 goals");
    let mission = town.mission.unwrap();
    assert!(
        card.targets
            .starts_with(&format!("0/{} placed · 0/", mission.total))
    );
    assert!(card.targets.ends_with(" · Drive to work across two blocks"));
    // The other goals wait under a closed heading.
    assert_eq!(card.rows.len(), 1);
    assert!(card.other_rows.contains(&GoalRow::Goal {
        done: false,
        label: format!("Place {} more buildings", mission.unplaced),
        value: String::new(),
        tone: GoalTone::Plain,
        show: Some(place(Model::SmallResidential)),
    }));
}

#[test]
fn the_first_street_leads_to_a_home_a_shop_a_farm_and_a_second_block() {
    let game = Game::generated(0);
    let street = game.suggest_street().unwrap();
    let mut state = game.0.lock().unwrap();
    let sim = &mut state.sim;
    let next = |sim: &Sim| labels(&guide(sim, &sim.mission_survey()));
    for x in [street.from_x, street.to_x] {
        sim.road_click(x, street.from_y, 4., false, true, 30. / 3.6);
    }
    sim.road_stop();
    assert_eq!(next(sim), ["Place a home beside the street"]);
    let middle = street.from_x + 175.;
    assert!(sim.build_place(middle - 90., street.from_y - 18., 0));
    assert_eq!(next(sim), ["Add a shop for jobs and visits"]);
    assert!(sim.build_place(middle - 40., street.from_y - 18., 3));
    assert_eq!(
        next(sim)[0],
        "Place a farm on green farmland for shop deliveries"
    );
    assert!(sim.build_place(middle + 110., street.from_y - 20., 9));
    sim.build_end();
    let left: u32 = sim.deck_counts().iter().sum();
    assert_eq!(
        next(sim).last().unwrap(),
        &format!("Place {left} more"),
        "the count is the web's"
    );

    // With the deck used up, the town still needs two blocks.
    let mut status = sim.mission_survey();
    status.all_placed = true;
    status.unplaced_count = 0;
    status.journey = None;
    status.waiting.clear();
    assert_eq!(
        labels(&guide(sim, &status)),
        ["Let residents move in and find work."]
    );
    while sim.first_resident().is_empty() {
        sim.step();
    }
    assert_eq!(
        labels(&guide(sim, &status)),
        ["Add a side street between homes and jobs"]
    );
}

#[test]
fn every_state_of_a_trip_has_the_words_of_the_web() {
    let (sim, mut status) = at_level(1);
    for (state, words, fast) in [
        ("arrived", "Arrived at work across two blocks.", false),
        ("driving", "Driving to work. Only arrivals count.", false),
        ("walking", "Walking to work.", false),
        ("riding", "Taking the bus to work.", false),
        ("gap", "Waiting for a gap in traffic.", false),
        ("away", "Route open. Usual shift at Day 1 · 08:00.", true),
        ("scheduled", "Route open. Shift starts Day 1 · 08:00.", true),
    ] {
        status.journey = Some(journey(state));
        let mut expected = vec![
            "Ada · Small shop",
            words,
            "Home",
            "Junction",
            "Job",
            "Follow worker",
        ];
        expected.extend(fast.then_some("Run fast"));
        assert_eq!(labels(&guide(&sim, &status)), expected, "{state}");
    }
    let items = guide(&sim, &status);
    assert_eq!(
        items[2],
        GuideItem::Stops {
            stops: vec![
                plain("Home", GuideStep::People { x: 1., y: 2. }),
                plain("Junction", locate(5., 6.)),
                plain("Job", GuideStep::People { x: 3., y: 4. }),
            ]
        }
    );
}

#[test]
fn a_broken_trip_comes_first_and_opens_the_end_that_is_cut_off() {
    let (sim, mut status) = at_level(1);
    for (state, label, at) in [
        (
            "outbound",
            "No route to work · Check gaps and turns",
            (1., 2.),
        ),
        ("return", "No route home · Check gaps and turns", (3., 4.)),
    ] {
        status.journey = Some(journey(state));
        assert_eq!(
            guide(&sim, &status),
            [
                heading("Ada · Small shop".into()),
                main_button(label, inspect(at.0, at.1))
            ]
        );
    }
    status.journey = Some(journey("driving"));
    status.waiting = vec![
        ("Needs workers", 1, [1., 1.].into()),
        ("No route", 1, [8., 9.].into()),
    ];
    assert_eq!(
        guide(&sim, &status),
        [main_button(
            "No route · Check gaps and turns",
            inspect(8., 9.)
        )]
    );
}

#[test]
fn levels_two_and_three_show_their_tally_then_what_is_left() {
    let (sim, mut status) = at_level(2);
    let goal = |tally: &str| {
        Some(Challenge {
            goal: "Goal",
            done: false,
            tally: tally.into(),
            focus: None,
        })
    };
    status.challenge = goal("Pending");
    status.waiting = vec![("Needs workers", 2, [8., 9.].into())];
    assert_eq!(
        labels(&guide(&sim, &status)),
        ["On time · No shifts yesterday", "Needs workers"]
    );
    status.challenge = goal("3/8 yesterday");
    status.journey = Some(journey("arrived"));
    let items = labels(&guide(&sim, &status));
    assert_eq!(
        items[..2],
        ["On time · 3/8 yesterday", "Shift at a new home or job"]
    );
    assert_eq!(items.last().unwrap(), "Other buildings · Needs workers");
    status.journey = Some(journey("walking"));
    assert_eq!(
        labels(&guide(&sim, &status)).last().unwrap(),
        "Follow worker",
        "one trip at a time"
    );

    status.level = 3;
    status.journey = None;
    status.waiting.clear();
    status.challenge = goal("1/2");
    status.shops = [(true, false), (false, true)]
        .map(|(supplied, incoming)| ShopOrder {
            shop: "Shop",
            at: [1., 2.],
            incoming,
            supplied,
        })
        .into();
    assert_eq!(
        labels(&guide(&sim, &status)),
        [
            "Shops supplied · 1/2",
            "Shop 1 · Supplied",
            "Shop 2 · Needs supplies · Delivery underway"
        ]
    );
}

#[test]
fn rows_explain_what_is_missing_and_where_to_look() {
    let (sim, mut status) = at_level(5);
    status.measured = true;
    status.all_new_active = false;
    (status.completed, status.total) = (3, 4);
    (status.traffic_flow, status.target_flow) = (0.625, 0.7);
    (status.satisfaction, status.target_satisfaction) = (0.8, 0.75);
    status.challenge = None;
    status.shift_hint = Some(("Farm · 08:00 shift".into(), [6., 7.]));
    status.waiting = vec![
        ("Waiting for a shift", 2, [1., 2.].into()),
        ("Needs workers", 1, [3., 4.].into()),
    ];
    status.penalties = vec![SatisfactionPenalty {
        kind: PenaltyKind::AirPollution,
        impact: 0.031,
        focus: Some([8., 9.].into()),
    }];
    let worst = JunctionDelay {
        x: 4.,
        y: 5.,
        level: 0.,
        lost: 90.,
    };
    let card = card(&sim, &status, Some(&worst));
    assert!(card.guide.is_empty() && card.other_rows.is_empty());
    assert_eq!((card.goals, card.goal_count), (2, 4));
    let part = |value: &str, label: &str, show, show_label: &str| GoalRow::Part {
        value: value.into(),
        label: label.into(),
        show: Some(show),
        show_label: show_label.into(),
    };
    assert_eq!(
        card.rows[1..],
        [
            goal(
                false,
                "3 of 4 new buildings with a trip".into(),
                status.inactive_building.map(|at| inspect(at.x, at.y)),
            ),
            note("To level up, finish a trip at each new building. Deliveries count too."),
            part(
                "",
                "2 · Waiting for a shift",
                people([1., 2.]),
                "Show Waiting for a shift"
            ),
            part(
                "",
                "1 · Needs workers",
                inspect(3., 4.),
                "Show Needs workers"
            ),
            measured_goal(
                true,
                false,
                "70% traffic flow".into(),
                "62.5%".into(),
                Some(locate(4., 5.))
            ),
            part(
                "",
                "Farm · 08:00 shift",
                people([6., 7.]),
                "Show workplace and workers"
            ),
            GoalRow::Button {
                action: button("Review traffic", GuideStep::ReviewTraffic)
            },
            measured_goal(
                true,
                true,
                "75% building satisfaction".into(),
                "80.0%".into(),
                Some(inspect(8., 9.))
            ),
            part(
                "−3.1%",
                "Air pollution",
                inspect(8., 9.),
                "Focus Air pollution"
            ),
        ]
    );
    status.measured = false;
    let rows = super::card(&sim, &status, None).rows;
    assert!(rows.iter().any(
        |row| matches!(row, GoalRow::Goal { value, tone: GoalTone::Plain, .. } if value == "Waiting for trips")
    ));
}

#[test]
fn a_played_town_fills_its_own_guide() {
    // A played town, so that the survey fills the details itself.
    let game = Game::generated(0);
    settle(&game);
    game.advance(2500);
    let sim = &game.0.lock().unwrap().sim;
    let status = sim.mission_survey();
    let journey = status.journey.as_ref().expect("a worker with a shift");
    let card = card(sim, &status, None);
    let items = labels(&card.guide);
    assert!(items.contains(&format!("{} · {}", journey.name, journey.workplace)));
    assert!(items.contains(&format!("Place {} more", status.unplaced_count)));
    assert_eq!(game_with(sim).progression().card.unwrap(), card);
}

#[test]
fn the_river_counts_arrivals_and_keeps_the_older_next_step() {
    let game = classic_town(Some("river".into())).unwrap();
    let town = game.progression();
    assert!(town.objective.is_some());
    let card = town.card.unwrap();
    assert!(card.guide.is_empty());
    assert_eq!(card.crossing, "0/6 arrived");
    assert!(card.rows.contains(&note(
        "Each worker counts once across all days, even if late. Daily results count only on-time shifts."
    )));
    assert!(!card.other_rows.is_empty());

    let card = classic_town(None).unwrap().progression().card.unwrap();
    assert!(card.other_rows.is_empty());
    assert!(card.rows.contains(&note(
        "A worker must drive through a junction between home and work."
    )));
}
