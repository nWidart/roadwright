use super::*;
use sim::{graph::Graph, town::Town, world::World};

/// The index of the first turn-lane layout: the crossroads, then the T.
const TURN: u32 = TURN_START as u32;

fn street(junction: bool) -> std::sync::Arc<Game> {
    let mut graph = Graph::new();
    let centre = graph.add_node(0., 0.);
    for (x, y) in [(300., 0.), (-300., 0.), (0., -300.), (0., 300.)] {
        let end = graph.add_node(x, y);
        graph.add_road(centre, end, 10.);
        if !junction {
            break;
        }
    }
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    let game = crate::restore(sim::save::save(&world, &Town::new())).unwrap();
    game.unlock_tools();
    game
}

fn confirm(game: &Game, draft: LayoutPreview, web: Sim) {
    let before = game.map().roads;
    let budget = game.advance(0).budget;
    assert!(draft.allowed && draft.cost > 0, "{}", draft.note);
    assert!(game.build_layout(draft.id));
    assert!(!game.build_layout(draft.id));
    assert_eq!(game.advance(0).budget, budget - draft.cost);
    assert_eq!(
        crate::restore(game.save()).unwrap().map().roads,
        web.roads()
    );
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
    assert_eq!(game.advance(0).budget, budget);
    assert!(!game.undo());
    assert!(game.redo());
    assert_eq!(game.map().roads, web.roads());
    assert_eq!(game.advance(0).budget, budget - draft.cost);
}

#[test]
fn interchange_roads_keep_both_end_levels_in_traffic_order() {
    let game = street(false);
    for index in 3..=6 {
        let draft = game.preview_layout(index, -500., 0., 6., 0.7).unwrap();
        let mut web = Sim::new();
        web.interchange_preview(-500., 0., 6., (index - 3) as usize, 0.7);
        let levels: Vec<_> = draft
            .roads
            .iter()
            .map(|road| [road.from_level, road.to_level])
            .collect();
        assert!(levels.contains(&[0., 1.]) && levels.contains(&[1., 0.]));
        assert_eq!(levels.as_flattened(), web.preview_heights());
    }
}

#[test]
fn parallel_uses_the_selected_road_and_the_side_of_the_touch() {
    for (side, spacing) in [(-1., 40.), (1., 60.), (1., 80.), (-1., 120.)] {
        let game = street(false);
        assert!(game.select_road(5, false));
        let before = game.save();
        let draft = game.preview_parallel(130., side, spacing).unwrap();
        assert_eq!(game.save(), before);
        let road = &draft.roads[0];
        assert_eq!([road.from_level, road.to_level], [0., 0.]);
        assert!(road.one_way && road.width == crate::road_catalogue()[5].width);
        let (start, end) = if side < 0. { (300., 0.) } else { (0., 300.) };
        assert_eq!(&road.points[..2], &[start, side * spacing]);
        assert_eq!(
            &road.points[road.points.len() - 2..],
            &[end, side * spacing]
        );
        let mut web = Sim::from_bytes(&before).unwrap();
        web.set_road_lanes(2, 0);
        assert!(web.parallel_build(130., side, spacing, (50_f64 / 3.6) as f32));
        confirm(&game, draft, web);
    }
}

#[test]
fn turn_lanes_snap_to_a_road_or_existing_junction_and_keep_the_t_side() {
    let (cross, tee) = (TURN, TURN + 1);
    for (index, side, junction) in [
        (cross, 2., false),
        (tee, -2., false),
        (tee, 2., false),
        (tee, 2., true),
    ] {
        let game = street(junction);
        let x = if junction { 1. } else { 150.1 };
        let before = game.save();
        let draft = game.preview_layout(index, x, side, 6., 1.).unwrap();
        assert_eq!(game.save(), before);
        assert!(draft.allowed, "{}", draft.note);
        assert!(
            draft
                .roads
                .iter()
                .all(|r| [r.from_level, r.to_level] == [0., 0.])
        );
        assert_eq!(
            draft.lanes.len(),
            if junction || index == cross { 4 } else { 2 }
        );
        if index == tee && !junction {
            let points = draft.roads.iter().flat_map(|r| r.points.as_chunks::<2>().0);
            assert!(points.clone().any(|&p| p == [150., side.signum() * 60.]));
            assert!(points.filter(|p| p[1].abs() > 5.).all(|p| side * p[1] > 0.));
        }
        let mut web = Sim::from_bytes(&before).unwrap();
        assert!(web.turn_lanes_build(x, side, 6., (index - cross) as usize));
        confirm(&game, draft, web);
    }
}

#[test]
fn changing_the_preview_or_having_too_little_money_prevents_building() {
    let game = street(false);
    let first = game.preview_parallel(150., 3., 60.).unwrap();
    let next = game.preview_layout(TURN, 150., 0., 6., 0.).unwrap();
    assert!(first.allowed && next.allowed && !game.build_layout(first.id));
    assert!(game.preview_parallel(150., 2., 41.).is_none());
    assert!(!game.build_layout(next.id));
    assert!(game.preview_parallel(f32::NAN, 2., 60.).is_none());
    game.0.lock().unwrap().sim.add_budget(-100_000);
    let before = game.save();
    for draft in [
        game.preview_parallel(150., 3., 60.).unwrap(),
        game.preview_layout(TURN, 150., 0., 6., 0.).unwrap(),
    ] {
        assert!(
            !draft.allowed && draft.cost > 0 && draft.note.contains('$'),
            "{}",
            draft.note
        );
        assert!(!game.build_layout(draft.id));
    }
    assert_eq!(game.save(), before);
}

#[test]
fn turn_lanes_cannot_tear_down_a_home() {
    let game = street(false);
    {
        let mut state = game.0.lock().unwrap();
        assert!(state.sim.build_place(150., 15., 0));
        assert!(state.sim.build_end());
    }
    let before = game.save();
    let draft = game.preview_layout(TURN, 150., 0., 6., 0.).unwrap();
    assert!(
        !draft.allowed && draft.note.contains("building"),
        "{}",
        draft.note
    );
    assert!(!game.build_layout(draft.id));
    assert_eq!(game.save(), before);
}

#[test]
fn parallel_shows_the_crossing_and_undo_restores_the_whole_street() {
    let game = street(true);
    let mut web = Sim::from_bytes(&game.save()).unwrap();
    let draft = game.preview_parallel(130., 8., 60.).unwrap();
    assert!(draft.allowed, "{}", draft.note);
    assert_eq!(draft.roads.len(), 2);
    assert!(
        draft
            .meets
            .as_chunks::<2>()
            .0
            .iter()
            .any(|p| p[0].abs() < 0.01 && (p[1] - 60.).abs() < 0.01)
    );
    assert!(web.parallel_build(130., 8., 60., (30_f64 / 3.6) as f32));
    confirm(&game, draft, web);
}

#[test]
fn one_way_pair_runs_in_opposite_directions_on_either_side() {
    let game = crate::Game::with(Sim::new());
    game.unlock_tools();
    assert!(game.select_road(3, false));
    let road = game
        .preview_street(400., 500., 600., 500., 6., crate::StreetShape::Straight)
        .unwrap();
    assert!(road.allowed && game.build_street(road.id));
    for y in [495., 505.] {
        let draft = game.preview_parallel(500., y, 40.).unwrap();
        assert!(draft.allowed, "{}", draft.note);
        let line = &draft.roads[0].points;
        assert!(draft.roads[0].one_way && line[0] > line[line.len() - 2]);
        game.cancel_street();
        assert!(!game.build_layout(draft.id));
    }
}

#[test]
fn the_converted_crossroads_offers_slips_at_the_ring_centre() {
    let game = street(true);
    let before = game.map().roads;
    let draft = game.preview_layout(1, 0., 0., 3., 0.).unwrap();
    assert!(
        draft.allowed && game.build_layout(draft.id),
        "{}",
        draft.note
    );
    let ring = game.map();
    let panel = game.junction(ring.junctions[0].node).unwrap();
    let centre = panel.ring.unwrap();
    assert!(centre.x.hypot(centre.y) < 0.01);
    let slip = crate::road_catalogue()
        .iter()
        .position(|r| r.name == "Slip road")
        .unwrap();
    assert!(game.select_road(slip as u32, false));
    let edit = || crate::RoadEdit::Slips {
        x: centre.x,
        y: centre.y,
    };
    let plan = game.change_road(edit(), 3., false).unwrap();
    assert!(plan.allowed, "{}", plan.note);
    assert!(game.change_road(edit(), 3., true).unwrap().allowed);
    assert_ne!(game.map().roads, ring.roads);
    assert!(game.undo());
    assert_eq!(game.map().roads, ring.roads);
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
}

#[test]
fn diamond_reports_the_blocked_arm_and_discards_cancelled_turns() {
    let game = street(false);
    game.set_free_build(true);
    let at = |angle| game.preview_layout(3, -200., 0., 6., angle).unwrap();
    let blocked = at(0.);
    assert!(!blocked.allowed && !blocked.conflicts.is_empty());
    assert!(
        blocked
            .conflicts
            .as_chunks::<3>()
            .0
            .iter()
            .all(|p| p[0] >= -12.)
    );
    assert!(!game.build_layout(blocked.id));
    let clear = at(std::f32::consts::FRAC_PI_2);
    assert!(clear.allowed && clear.conflicts.is_empty());
    game.cancel_street();
    assert!(!game.build_layout(clear.id));
}
