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
    assert!(plan.buildings.as_chunks::<6>().0.iter().any(|b| b[5] == 1.));
    assert_eq!(before, game.save());
}

#[test]
fn painting_follows_the_kerb_and_reopening_refunds_the_paint() {
    let game = streets(true);
    let paint = |commit| {
        game.change_road(
            RoadEdit::Paint {
                path: vec![80., 5., 500., 5.],
            },
            6.,
            commit,
        )
        .unwrap()
    };
    assert!(!paint(true).allowed);
    assert!(game.select_road(1, false));
    assert!(
        game.change_road(upgrade(&[80., 0., 500., 0.]), 6., true)
            .unwrap()
            .allowed
    );
    let before = game.map();
    let money = game.advance(0).budget;
    let quote = paint(false);
    assert!(quote.allowed, "{}", quote.note);
    assert_eq!(quote.cost, 60);
    assert_eq!(quote.roads.len(), 2);
    assert!(quote.roads.iter().all(|r| r.one_way && r.line[1] > 0.));
    assert_eq!(game.map().markings, before.markings);
    assert!(paint(true).allowed);
    let painted = game.map().markings;
    assert_ne!(painted, before.markings);
    assert_eq!(game.advance(0).budget, money - quote.cost);
    assert_eq!(crate::restore(game.save()).unwrap().map().markings, painted);
    let restore = paint(true);
    assert!(restore.allowed && restore.cost < 0);
    assert_eq!(game.map().markings, before.markings);
    assert!(game.undo());
    assert_eq!(game.map().markings, painted);
    assert!(game.undo());
    assert_eq!(game.advance(0).budget, money);
}

#[test]
fn lane_pick_is_free_and_both_kinds_widen_only_the_chosen_stretch() {
    for bus in [false, true] {
        let game = streets(false);
        let before = game.save();
        let lane = |x, commit| {
            game.change_road(
                RoadEdit::Lane {
                    a: 80.,
                    b: 3.,
                    x,
                    y: 3.,
                    bus,
                },
                6.,
                commit,
            )
            .unwrap()
        };
        let pick = lane(80., true);
        assert!(pick.allowed && pick.anchor.is_some() && pick.roads.is_empty());
        let plan = lane(180., false);
        assert!(plan.allowed, "{}", plan.note);
        assert_eq!(plan.roads.len(), 1);
        assert!(plan.roads[0].line.len() >= 4 && plan.cost > 0);
        assert_eq!(game.save(), before);
        let money = game.advance(0).budget;
        assert!(lane(180., true).allowed);
        assert_eq!(game.advance(0).budget, money - plan.cost);
        let web = sim_wasm::Sim::from_bytes(&game.save()).unwrap();
        let mut original = sim_wasm::Sim::from_bytes(&before).unwrap();
        assert!(
            original
                .add_lane_build(80., 3., 180., 3., 6., bus)
                .is_some()
        );
        assert_eq!(web.roads(), original.roads());
        assert_eq!(web.markings(), original.markings());
        assert!(game.undo());
        assert_eq!(
            game.map().roads,
            crate::restore(before).unwrap().map().roads
        );
    }
}

#[test]
fn grid_has_two_way_edges_and_undoes_in_one_step() {
    let game = streets(false);
    assert!(game.select_road(3, false));
    let before = game.save();
    let grid = |block, commit| {
        game.change_road(
            RoadEdit::Grid {
                a: 0.,
                b: 100.,
                x: 256.,
                y: 100.,
                far_x: 256.,
                far_y: 260.,
                block,
            },
            5.,
            commit,
        )
    };
    assert!(grid(0., true).is_none());
    for block in [64., 92., 128.] {
        let plan = grid(block, false).unwrap();
        assert!(plan.allowed, "{}", plan.note);
        assert!(plan.roads.iter().any(|r| r.one_way));
        assert!(plan.roads.iter().any(|r| !r.one_way));
    }
    assert_eq!(game.save(), before);
    let money = game.advance(0).budget;
    let built = grid(64., true).unwrap();
    assert!(built.allowed && built.cost > 0);
    assert_eq!(game.advance(0).budget, money - built.cost);
    let roads = game.map().roads;
    assert!(game.undo() && !game.advance(0).can_undo);
    assert_eq!(game.advance(0).budget, money);
    assert!(game.redo());
    assert_eq!(game.map().roads, roads);
}

#[test]
fn brush_matches_the_web_without_recording_a_road_edit() {
    let mut web = sim_wasm::Sim::scenario("peak").unwrap();
    for (x, y, a, b) in [(215., 480., 285., 480.), (250., 480., 250., 290.)] {
        web.road_click(x, y, 6., true, true, 30. / 3.6);
        assert!(web.road_click(a, b, 6., true, true, 30. / 3.6));
        web.road_stop();
    }
    for _ in 0..2100 {
        web.step();
    }
    let before = web.save();
    let game = crate::restore(before.clone()).unwrap();
    let path = web.vehicle_positions()[..2].to_vec();
    let hits = web.clear_brush_preview(&path, 18.);
    assert!(!hits.is_empty());
    assert_eq!(game.traffic_brush(path.clone(), false), hits);
    assert!(game.traffic_brush(vec![0., f32::NAN], true).is_empty());
    assert_eq!(game.save(), before);
    assert_eq!(game.traffic_brush(path.clone(), true), hits);
    web.clear_brush(&path, 18.);
    assert_eq!(game.save(), web.save());
    assert!(!game.advance(0).can_undo);
}

fn approaches(game: &Game, x: f32, y: f32) -> usize {
    let point = game
        .map()
        .junctions
        .into_iter()
        .find(|j| (j.x - x).hypot(j.y - y) < 0.1);
    point
        .and_then(|j| game.junction(j.node))
        .map_or(0, |j| j.lanes.iter().filter(|l| l.incoming).count())
}

fn gap() -> std::sync::Arc<Game> {
    let game = streets(false);
    let road = game
        .preview_street(150., 100., 150., 15., 5., crate::StreetShape::Straight)
        .unwrap();
    assert!(road.allowed && game.build_street(road.id), "{}", road.note);
    game
}

#[test]
fn reshape_cannot_leave_a_false_join() {
    let game = gap();
    let before = game.save();
    let reshape = |y, commit| {
        let edit = RoadEdit::Reshape {
            a: 150.,
            b: 15.,
            x: 150.,
            y,
        };
        game.change_road(edit, 16., commit).unwrap()
    };
    for y in [0., 1.5, 6.] {
        for commit in [false, true] {
            let plan = reshape(y, commit);
            assert!(!plan.allowed && plan.note.contains("join"), "{}", plan.note);
            assert_eq!(game.save(), before);
        }
    }
    let clear = reshape(12., true);
    assert!(clear.allowed, "{}", clear.note);
}

#[test]
fn tapping_a_nearby_street_closes_the_gap() {
    let game = gap();
    let preview = |y| {
        game.preview_street(150., 15., 150., y, 16., crate::StreetShape::Straight)
            .unwrap()
    };
    assert!(!preview(15.).allowed);
    assert!(!preview(14.).allowed);
    let link = preview(1.);
    assert!(link.allowed && link.snapped, "{}", link.note);
    assert!(game.build_street(link.id));
    assert_eq!(approaches(&game, 150., 0.), 3);
    assert!(game.undo());
    assert_eq!(approaches(&game, 150., 0.), 0);
    assert!(game.redo());
    assert_eq!(approaches(&game, 150., 0.), 3);
}

fn grid(game: &Game, a: f32, b: f32, x: f32, far_y: f32) {
    let edit = || RoadEdit::Grid {
        a,
        b,
        x,
        y: b,
        far_x: x,
        far_y,
        block: 64.,
    };
    let preview = game.change_road(edit(), 7., false).unwrap();
    assert!(preview.allowed, "{}", preview.note);
    let built = game.change_road(edit(), 7., true).unwrap();
    assert!(built.allowed, "{}", built.note);
    assert_eq!(built.cost, preview.cost);
}

#[test]
fn grid_corner_joins_an_existing_bend() {
    let game = crate::classic_town(Some("river".into())).unwrap();
    let road = game
        .preview_street(130., 270., 370., 270., 7., crate::StreetShape::Straight)
        .unwrap();
    assert!(game.build_street(road.id));
    grid(&game, 130., 270., 2., 142.);
    assert_eq!(approaches(&game, 130., 270.), 4);
    assert!(game.undo());
    assert_eq!(approaches(&game, 130., 270.), 0);
    assert!(game.redo());
    assert_eq!(approaches(&game, 130., 270.), 4);
}

#[test]
fn adjacent_grid_shares_the_existing_edge() {
    let game = streets(false);
    grid(&game, 0., 100., 192., 228.);
    let before = game.advance(0).budget;
    // Also draw backwards with the first tap slightly off the junction.
    for (a, b, x) in [(64., 228., 128.), (128., 230., 64.)] {
        grid(&game, a, b, x, 292.);
        // Only three sides, with the two free corners still rounded.
        assert_eq!(before - game.advance(0).budget, 182);
        for x in [64., 128.] {
            assert_eq!(approaches(&game, x, 228.), 4);
        }
        assert!(game.undo());
    }
}

#[test]
fn piece_and_brush_warn_about_the_same_lost_driveway() {
    let game = streets(false);
    game.allow_all_buildings();
    assert!(game.select_road(0, false));
    assert!(game.building_site(150., 12., 0, None, true).allowed);
    let road = game.road_removal(150., 0., 5.).unwrap();
    assert_eq!(road.lost_access, 1);
    let cut = RoadEdit::Brush {
        path: vec![80., 0., 220., 0.],
        large: false,
    };
    let plan = game.change_road(cut, 5., false).unwrap();
    assert!(plan.allowed && plan.note.contains("1 building will lose road access"));
    assert!(game.remove_road(road.road, road.revision));
    assert!(game.undo());
    assert_eq!(game.road_removal(150., 0., 5.).unwrap().lost_access, 1);
    assert!(!game.remove_road(road.road, road.revision));
}

#[test]
fn road_brush_quotes_only_the_cut_and_undo_restores_the_street() {
    let game = streets(false);
    assert!(game.select_road(0, false));
    let before = game.map().roads;
    let cut = |commit| {
        game.change_road(
            RoadEdit::Brush {
                path: vec![150., 0.],
                large: false,
            },
            5.,
            commit,
        )
        .unwrap()
    };
    let preview = cut(false);
    assert!(preview.allowed && preview.roads.len() == 1);
    assert!(preview.cost < 0);
    assert_eq!(game.map().roads, before);
    assert!(cut(true).allowed);
    assert_ne!(game.map().roads, before);
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
}

#[test]
fn matching_slips_are_one_native_edit() {
    let mut graph = Graph::new();
    let centre = graph.add_node(0., 0.);
    for (x, y) in [(200., 0.), (0., 200.), (-200., 0.), (0., -200.)] {
        let end = graph.add_node(x, y);
        graph.add_road(end, centre, 14.);
    }
    let game = crate::restore(sim::save::save(&World::new(graph), &Town::new())).unwrap();
    game.unlock_tools();
    assert!(game.0.lock().unwrap().sim.roundabout_build(0., 0., 5., 1));
    let slip = crate::road_catalogue()
        .into_iter()
        .find(|r| r.name == "Slip road")
        .unwrap();
    assert!(game.select_road(slip.index, false));
    let before = game.map().roads;
    let slips = |commit| {
        game.change_road(RoadEdit::Slips { x: 0., y: 0. }, 6., commit)
            .unwrap()
    };
    assert_eq!(slips(false).roads.len(), 4);
    assert_eq!(game.map().roads, before);
    assert!(slips(true).allowed);
    assert!(game.undo());
    assert_eq!(game.map().roads, before);
}

#[test]
fn remove_only_the_selected_kerb_lane_and_undo_it() {
    let game = streets(false);
    let remove = |y, commit| {
        game.change_road(RoadEdit::RemoveLane { x: 120., y }, 5., commit)
            .unwrap()
    };
    assert!(!remove(3., true).allowed);
    let lane = RoadEdit::Lane {
        a: 80.,
        b: 3.,
        x: 180.,
        y: 3.,
        bus: false,
    };
    assert!(game.change_road(lane, 5., true).unwrap().allowed);
    let before = game.save();
    let wide = game.map().roads;
    assert!(!remove(-3., true).allowed);
    let plan = remove(5., false);
    assert!(plan.allowed, "{}", plan.note);
    assert!(plan.roads[0].line[1] > 3.);
    assert_eq!(before, game.save());
    assert!(remove(5., true).allowed);
    assert_ne!(game.map().roads, wide);
    assert!(!remove(5., true).allowed);
    assert!(game.undo());
    assert_eq!(game.map().roads, wide);
}

#[test]
fn automatic_t_junction_has_no_green_for_u_turns_alone() {
    let game = streets(true);
    assert!(game.select_road(1, false));
    assert!(
        game.change_road(upgrade(&[150., 0.]), 5., true)
            .unwrap()
            .allowed
    );
    let node = game.map().junctions[0].node;
    let j = game.junction(node).unwrap();
    assert!(game.change_junction(node, j.revision, crate::JunctionEdit::Lights { on: true }));
    let j = game.junction(node).unwrap();
    assert!(j.demand.contains("Waiting"));
    assert!(j.phases.iter().any(|phase| phase.turns.contains(&0)));
    assert!(
        j.phases
            .iter()
            .all(|phase| phase.turns.iter().any(|&t| t != 0))
    );
    assert!(
        j.phases
            .iter()
            .any(|p| p.turns.contains(&1) && p.turns.contains(&0))
    );
}

#[test]
fn orbit_picks_keep_the_visible_road_on_stacked_decks() {
    let mut graph = Graph::new();
    let a = graph.add_node(150., -150.);
    let b = graph.add_node(150., 150.);
    graph.add_road(a, b, 10.);
    let c = graph.add_node_at_level(0., 0., 2);
    let d = graph.add_node_at_level(300., 0., 2);
    graph.add_road(c, d, 10.);
    let game = crate::restore(sim::save::save(&World::new(graph), &Town::new())).unwrap();
    game.enable_orbit();
    game.unlock_tools();
    assert!(game.select_road(1, false));
    let ids = game.map().orbit.unwrap().road_ids;
    let [bottom, top] = ids[..] else { panic!() };
    let edit = |tool, id| RoadEdit::Projected {
        tool,
        path: vec![150., 0.],
        roads: vec![id],
    };
    let preview = game
        .change_road(edit(ProjectedTool::Upgrade, top), 5., false)
        .unwrap();
    assert!(preview.allowed, "{}", preview.note);
    assert_eq!(preview.roads[0].heights, [2., 2.]);
    let initial = game.save();
    for (tool, road) in [
        (ProjectedTool::Upgrade, u32::MAX),
        (ProjectedTool::Reshape, top),
    ] {
        assert!(
            !game
                .change_road(edit(tool, road), 5., true)
                .unwrap()
                .allowed
        );
    }
    assert_eq!(initial, game.save());
    let removal = game.road_removal_by_id(top).unwrap();
    assert!(game.road_removal_by_id(u32::MAX).is_none());
    assert!(game.remove_road(top, removal.revision));
    assert!(game.road_removal_by_id(top).is_none());
    assert_eq!(game.map().orbit.unwrap().road_ids, [bottom]);
}
