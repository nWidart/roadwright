use super::*;
use crate::JunctionEdit;
use std::sync::Arc;

/// A numbered town with lights at its first junction.
fn lit() -> (Arc<Game>, u32) {
    town(true)
}

/// The same town, opened from its save as a phone does it. `generated` turns
/// the rules of a numbered map on.
fn town(generated: bool) -> (Arc<Game>, u32) {
    let game = crate::tests::demo();
    game.0.lock().unwrap().sim.set_deck_enabled(true);
    let game = crate::restore_town(game.save(), generated).unwrap();
    assert_eq!(game.generated_play(), generated);
    let node = {
        let sim = &mut game.0.lock().unwrap().sim;
        let nodes: Vec<u32> = sim.junction_targets().map(|n| n.0).collect();
        let dark = |&n: &u32| sim.can_have_lights(n) && !sim.has_lights(n);
        nodes.into_iter().find(dark).unwrap()
    };
    assert!(game.open_lights(node).is_none());
    assert!(edit(&game, node, JunctionEdit::Lights { on: true }));
    (game, node)
}

fn edit(game: &Game, node: u32, change: JunctionEdit) -> bool {
    let revision = game.junction(node).unwrap().revision;
    game.change_junction(node, revision, change)
}

fn longer(game: &Game, node: u32) {
    let seconds = game.junction(node).unwrap().phases[0].seconds + 2;
    assert!(edit(game, node, JunctionEdit::Green { phase: 0, seconds }));
}

#[test]
fn new_lights_have_no_measure_yet() {
    let (game, node) = lit();
    let now = game.lights_now(node).unwrap();
    assert_eq!(now.sample, "Run to measure up to 120 s");
    let phase = &now.phases[0];
    assert!(
        phase.queue.ends_with(" waiting · Peak —"),
        "{}",
        phase.queue
    );
    assert_eq!(phase.green, "No green measured yet");
    assert_eq!((phase.used, phase.before.as_str()), (None, ""));
    assert!(
        phase.share.starts_with("Planned green · "),
        "{}",
        phase.share
    );
}

#[test]
fn the_figures_match_the_light_plan_of_the_web() {
    let (game, node) = lit();
    for _ in 0..5 {
        game.advance(250);
    }
    let now = game.lights_now(node).unwrap();
    let plan = game.0.lock().unwrap().sim.light_program(node).unwrap();
    assert_eq!(now.sample, "Last 120 s (120 s max)");
    assert_eq!(now.sample_seconds, 120.);
    assert_eq!(now.cycle, format!("Cycle {} s", plan.cycle));
    assert_eq!(now.left, plan.left);
    assert!(now.current.ends_with(&format!(" · {} s left", plan.left)));
    assert_eq!(now.phases.len(), plan.phases.len());
    for (at, phase) in now.phases.iter().enumerate() {
        let history = &plan.history[at];
        assert_eq!(
            phase.queue,
            format!("{} waiting · Peak {}", plan.waiting[at], history.peak)
        );
        let used = 100. * history.used as f64 / history.green as f64;
        assert_eq!(phase.used, Some(used));
        assert_eq!(
            phase.green,
            format!(
                "Green · {}% used · {} of {} s",
                (used + 0.5).floor(),
                history.used as f64 / 10.,
                history.green as f64 / 10.
            )
        );
        let back = plan.phases[at]
            .moves
            .iter()
            .any(|m| game.0.lock().unwrap().sim.lane_turning(m.0, m.1) == 0);
        assert_eq!(back, phase.turns.contains("U-turn"));
        assert_eq!(
            back,
            phase.turns.ends_with(
                "U-turn · U-turns give way. Each lane can use only its connected exits."
            )
        );
        assert_eq!(phase.status.is_empty(), !phase.active);
    }
}

#[test]
fn several_presses_keep_the_reading_from_before_the_first() {
    let (game, node) = lit();
    longer(&game, node);
    assert_eq!(game.lights_now(node).unwrap().phases[0].before, "");
    for _ in 0..5 {
        game.advance(250);
    }
    let green = game.junction(node).unwrap().phases[0].seconds;
    longer(&game, node);
    let first = game.lights_now(node).unwrap();
    assert_eq!(first.sample, "Run to measure up to 120 s");
    let before = &first.phases[0].before;
    assert!(
        before.starts_with(&format!("Before · {green} s green · Peak ")),
        "{before}"
    );
    assert!(before.ends_with(" over 120 s"), "{before}");
    assert!(!first.phases[1].before.is_empty());

    game.advance(100);
    longer(&game, node);
    assert_eq!(&game.lights_now(node).unwrap().phases[0].before, before);
    // An edit that is refused keeps it too.
    assert!(!edit(
        &game,
        node,
        JunctionEdit::Green {
            phase: 99,
            seconds: 20
        }
    ));
    assert_eq!(&game.lights_now(node).unwrap().phases[0].before, before);

    assert!(edit(
        &game,
        node,
        JunctionEdit::Move {
            phase: 0,
            earlier: false
        }
    ));
    assert_eq!(game.lights_now(node).unwrap().phases[1].before, "");
    assert!(game.undo());
    assert_eq!(game.lights_now(node).unwrap().phases[0].before, "");
}

// The web shows the reading from before only in a numbered town.
#[test]
fn a_town_without_the_rules_compares_nothing() {
    let changed = |generated| {
        let (game, node) = town(generated);
        for _ in 0..5 {
            game.advance(250);
        }
        longer(&game, node);
        let now = game.lights_now(node).unwrap();
        now.phases.iter().any(|phase| !phase.before.is_empty())
    };
    assert!(changed(true));
    assert!(!changed(false));
}

#[test]
fn opening_the_lights_again_forgets_the_last_change() {
    let (game, node) = lit();
    game.advance(250);
    longer(&game, node);
    assert!(!game.lights_now(node).unwrap().phases[0].before.is_empty());
    assert_eq!(game.open_lights(node).unwrap().phases[0].before, "");
    assert_eq!(game.lights_now(node).unwrap().phases[0].before, "");
}

#[test]
fn a_phase_without_turns_holds_all_lanes_on_red() {
    let (game, node) = lit();
    assert!(edit(&game, node, JunctionEdit::AddPhase));
    let added = game.junction(node).unwrap().phases.len() as u32 - 1;
    let lanes = game.junction(node).unwrap().lanes;
    let green = |phase: u32| -> Vec<u32> {
        let view = game.junction(node).unwrap();
        let moves = &view.phases[phase as usize].movements;
        lanes
            .iter()
            .map(|l| l.id)
            .filter(|&id| moves.iter().any(|m| m.entry == id))
            .collect()
    };
    for entry in green(added) {
        assert!(edit(
            &game,
            node,
            JunctionEdit::Toggle {
                phase: added,
                entry
            }
        ));
    }
    let now = game.lights_now(node).unwrap();
    let phase = &now.phases[added as usize];
    assert_eq!(phase.queue, "All red · no turns served");
    assert_eq!(phase.green, "No green to measure");
    assert_eq!(phase.share, "Hold all lanes on red");
    assert_eq!(phase.turns, "");
}
