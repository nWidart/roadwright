use super::*;
use crate::Sim;

fn town() -> Game {
    let mut sim = Sim::new();
    sim.unlock_everything();
    sim.add_budget(10000);
    Game::with(sim)
}

fn start(x: f32, y: f32, level: i32) -> StreetStart {
    StreetStart { x, y, level }
}

#[test]
fn levels_are_gated_and_a_bridge_passes_instead_of_joining() {
    let raised = StreetOptions {
        level: 1,
        ..Default::default()
    };
    let locked = Game::with(Sim::new());
    assert_eq!(locked.aim_street(500., 500., 6., raised).unwrap().level, 0);
    let game = town();
    let ground = game
        .preview_street(400., 500., 600., 500., 6., StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(ground.id));
    let crossing = |level| {
        game.plan_street(
            start(500., 440., level),
            500.,
            560.,
            6.,
            StreetShape::Straight,
            StreetOptions {
                level,
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert!(
        crossing(0)
            .marks
            .as_chunks::<3>()
            .0
            .iter()
            .any(|p| p[2] == 3.)
    );
    let bridge = crossing(1);
    assert!(bridge.marks.as_chunks::<3>().0.iter().any(|p| p[2] == 5.));
    assert!(game.build_street(bridge.id), "{}", bridge.note);
    assert_eq!(game.map().levels, [0, 0, 1, 1]);
    let pin = game.aim_street(500., 560., 6., Default::default()).unwrap();
    assert_eq!(pin.level, 1);
    let ramp = |y| {
        game.plan_street(
            start(500., 560., 1),
            500.,
            y,
            6.,
            StreetShape::Straight,
            StreetOptions { level: 2, ..raised },
        )
        .unwrap()
    };
    let invalid = ramp(580.);
    assert!(!invalid.allowed && !game.build_street(invalid.id));
    let budget = game.advance(0).budget;
    let valid = ramp(640.);
    assert_eq!((valid.from_level, valid.to_level), (1, 2));
    assert!(game.build_street(valid.id), "{}", valid.note);
    assert_eq!(game.advance(0).budget, budget - valid.cost);
    assert!(game.undo());
    assert_eq!(game.advance(0).budget, budget);
    assert!(game.redo());
    assert_eq!(
        Sim::from_bytes(&game.save()).unwrap().road_levels(),
        [0., 1., 2.]
    );
}

#[test]
fn options_control_guides_short_turns_and_held_arcs() {
    let game = town();
    assert!(
        game.build_street(
            game.preview_street(400., 500., 560., 500., 6., StreetShape::Straight)
                .unwrap()
                .id
        )
    );
    let plain = StreetOptions::default();
    let free = StreetOptions {
        assisted: false,
        ..plain
    };
    assert_eq!(game.aim_street(610., 504., 6., plain).unwrap().y, 500.);
    assert_eq!(game.aim_street(610., 504., 6., free).unwrap().y, 504.);
    let unsnapped = game
        .plan_street(
            start(560., 500., 0),
            660.,
            504.,
            6.,
            StreetShape::Straight,
            free,
        )
        .unwrap();
    assert!(unsnapped.line.ends_with(&[660., 504.]));
    assert!(game.build_street(unsnapped.id));
    assert!(game.map().roads.ends_with(&[660., 504.]));
    assert!(game.undo());
    let bend = |opts| {
        game.plan_street(
            start(560., 500., 0),
            640.,
            620.,
            6.,
            StreetShape::Follow,
            opts,
        )
        .unwrap()
    };
    let wide = bend(plain);
    assert!(wide.allowed && wide.paths.is_empty());
    let held = bend(StreetOptions {
        radius: Some(40.),
        ..plain
    });
    assert_ne!(wide.line, held.line);
    let short = bend(StreetOptions {
        short_turn: true,
        ..plain
    });
    assert!(short.allowed && short.paths.len() > 1, "{}", short.note);
    assert!(!game.build_street(held.id));
    assert!(game.build_street(short.id));
    assert!(game.undo());
    assert_eq!(game.map().levels.len(), 2);
}

#[test]
fn reverse_traffic_and_optional_slip_lanes_match_the_plan() {
    let game = town();
    assert!(
        game.build_street(
            game.preview_street(300., 500., 700., 500., 6., StreetShape::Straight)
                .unwrap()
                .id
        )
    );
    assert!(game.select_road(3, false));
    let slip = |slip_lane| {
        game.plan_street(
            start(500., 504., 0),
            620.,
            550.,
            6.,
            StreetShape::Follow,
            StreetOptions {
                slip_lane,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let flat = slip(true);
    assert!(!flat.slips.is_empty());
    assert!(flat.slip_lane_ends.is_empty() && flat.heights.is_empty());
    game.enable_orbit();
    let raised = slip(true);
    assert_eq!(raised.slip_lane_ends, [0]);
    assert_eq!(raised.slips, flat.slips);
    assert_eq!(raised.heights.len() * 2, raised.line.len());
    let simple = slip(false);
    assert!(
        simple.slips.is_empty() && simple.note.contains("no lane"),
        "{}",
        simple.note
    );
    let bent = game
        .plan_street(
            start(500., 504., 0),
            620.,
            550.,
            6.,
            StreetShape::Bend { x: 560., y: 500. },
            StreetOptions {
                slip_lane: false,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(
        bent.slips.is_empty() && bent.note.contains("no lane"),
        "{}",
        bent.note
    );
    assert!(game.build_street(bent.id));
    let reverse = game
        .plan_street(
            start(400., 650., 0),
            500.,
            650.,
            6.,
            StreetShape::Straight,
            StreetOptions {
                flipped: true,
                level: 1,
                ..Default::default()
            },
        )
        .unwrap();
    assert!(reverse.line.starts_with(&[500., 650.]));
    assert_eq!(reverse.heights.first(), Some(&1.));
    assert_eq!(reverse.heights.last(), Some(&0.));
    assert_eq!((reverse.from_level, reverse.to_level), (0, 1));
    assert!(game.build_street(reverse.id), "{}", reverse.note);
    assert!(game.map().levels.ends_with(&[1, 0]));
}

#[test]
fn a_new_avenue_can_reserve_both_kerbs_without_changing_later_roads() {
    let game = town();
    assert!(game.select_road(1, false));
    let draft = |y, bus_lanes| {
        game.plan_street(
            start(400., y, 0),
            600.,
            y,
            6.,
            StreetShape::Straight,
            StreetOptions {
                bus_lanes,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let ordinary = draft(500., 0);
    let reserved = draft(500., 2);
    assert!(reserved.cost > ordinary.cost && reserved.note.contains("Bus lanes both ways"));
    assert!(game.build_street(reserved.id));
    assert_eq!(draft(600., 0).cost, ordinary.cost);
}

#[test]
fn automatic_taps_follow_forward_turns_without_looping_back() {
    let game = town();
    let first = game
        .preview_street(400., 500., 520., 500., 6., StreetShape::Automatic)
        .unwrap();
    assert!(game.build_street(first.id));
    let tap = |x, y| {
        game.preview_street(520., 500., x, y, 6., StreetShape::Automatic)
            .unwrap()
    };
    for (x, y) in [(640., 500.), (520., 600.), (450., 600.)] {
        let road = tap(x, y);
        assert!(road.allowed, "{}", road.note);
        assert_eq!(road.line.len(), 4);
    }
    let turn = tap(640., 560.);
    assert!(turn.allowed && turn.line.len() > 4, "{}", turn.note);
    assert!((turn.line[3] - 500.).abs() < (turn.line[2] - 520.) * 0.15);
    assert!(game.build_street(turn.id));
}
