use super::*;
use sim::graph::Graph;
use sim::town::Town;
use sim::world::World;

fn streets(arms: bool) -> std::sync::Arc<Game> {
    let mut graph = Graph::new();
    let centre = graph.add_node(300., 0.);
    for (x, y) in [(0., 0.), (600., 0.), (300., -300.)] {
        let end = graph.add_node(x, y);
        graph.add_road(centre, end, 10.);
        if !arms {
            break;
        }
    }
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    let game = crate::restore(sim::save::save(&world, &Town::new())).unwrap();
    game.unlock_tools();
    game
}

fn upgrade(path: &[f32]) -> RoadEdit {
    RoadEdit::Upgrade {
        path: path.to_vec(),
    }
}

#[test]
fn upgrade_prices_a_chain_and_undo_restores_both_roads() {
    let game = streets(true);
    let before = game.map();
    let budget = game.advance(0).budget;
    assert!(game.select_road(1, false));
    let change = |commit| {
        game.change_road(upgrade(&[150., 0., 450., 0.]), 5., commit)
            .unwrap()
    };
    let plan = change(false);
    assert!(plan.allowed, "{}", plan.note);
    assert_eq!(plan.roads.len(), 2);
    assert_eq!(plan.cost, 600);
    assert!(
        plan.roads
            .iter()
            .all(|road| !road.one_way && road.width == crate::road_catalogue()[1].width)
    );
    assert_eq!(game.map().roads, before.roads);
    assert!(!game.advance(0).can_undo);
    assert!(change(true).allowed);
    assert_eq!(game.advance(0).budget, budget - plan.cost);
    assert!(!change(true).allowed);
    assert!(game.undo());
    assert_eq!(game.map().roads, before.roads);
    assert_eq!(game.advance(0).budget, budget);
}

#[test]
fn a_drag_sets_direction_and_a_tap_reverses_it() {
    let game = streets(false);
    assert!(game.select_road(3, false));
    for (path, start) in [(&[50., 0., 250., 0.][..], 0.), (&[150., 0.][..], 300.)] {
        let plan = game.change_road(upgrade(path), 5., true).unwrap();
        assert!(plan.allowed, "{}", plan.note);
        assert!(plan.roads[0].one_way);
        assert_eq!(plan.roads[0].line[0], start);
        assert_eq!(game.map().roads[3], start);
    }
}

#[test]
fn reshape_snaps_to_an_arm_or_the_whole_junction_and_matches_the_saved_map() {
    let game = streets(true);
    for (a, count) in [(150., 1), (303., 3)] {
        let before = game.map().roads;
        let budget = game.advance(0).budget;
        let edit = || RoadEdit::Reshape {
            a,
            b: 2.,
            x: a,
            y: 25.,
        };
        let plan = game.change_road(edit(), 6., false).unwrap();
        assert!(plan.allowed, "{}", plan.note);
        assert_eq!(plan.roads.len(), count);
        assert_eq!(plan.anchor.unwrap().junction, count == 3);
        assert!(plan.cost > 0);
        assert_eq!(game.map().roads, before);
        assert!(game.change_road(edit(), 6., true).unwrap().allowed);
        assert_eq!(game.advance(0).budget, budget - plan.cost);
        let saved = crate::restore(game.save()).unwrap().map();
        for road in plan.roads {
            assert!(
                saved
                    .roads
                    .windows(road.line.len())
                    .any(|line| line == road.line)
            );
        }
        assert!(game.undo());
        assert_eq!(game.map().roads, before);
        assert_eq!(game.advance(0).budget, budget);
    }
}

#[test]
fn invalid_strokes_and_expensive_changes_never_edit_the_town() {
    let game = streets(false);
    assert!(game.select_road(1, false));
    game.0.lock().unwrap().sim.add_budget(-100_000);
    let before = game.save();
    for path in [&[][..], &[150., 0., 1.], &[150., f32::NAN]] {
        assert!(game.change_road(upgrade(path), 5., true).is_none());
    }
    let plan = game.change_road(upgrade(&[150., 0.]), 5., true).unwrap();
    assert!(!plan.allowed && plan.note.contains("$300"), "{}", plan.note);
    let miss = game.change_road(upgrade(&[150., 100.]), 5., true).unwrap();
    assert!(!miss.allowed && !miss.note.is_empty());
    assert_eq!(before, game.save());
}

#[test]
fn widening_cannot_demolish_a_home_and_bending_cannot_break_its_driveway() {
    let game = streets(false);
    {
        let mut state = game.0.lock().unwrap();
        assert!(state.sim.build_place(150., 15., 0));
        assert!(state.sim.build_end());
    }
    let before = game.save();
    let bend = RoadEdit::Reshape {
        a: 150.,
        b: 0.,
        x: 150.,
        y: -50.,
    };
    let plan = game.change_road(bend, 5., true).unwrap();
    assert!(
        !plan.allowed && plan.note.contains("driveway"),
        "{}",
        plan.note
    );
    assert_eq!(before, game.save());
    // A parallel street leaves space for the house but none to push it back.
    let street = game
        .preview_street(0., 32., 300., 32., 4., crate::StreetShape::Straight)
        .unwrap();
    assert!(
        street.allowed && game.build_street(street.id),
        "{}",
        street.note
    );
    assert!(game.select_road(2, false));
    let before = game.save();
    let plan = game.change_road(upgrade(&[150., 0.]), 5., true).unwrap();
    assert!(
        !plan.allowed && plan.note.contains("demolish"),
        "{}",
        plan.note
    );
    assert_eq!(before, game.save());
}
