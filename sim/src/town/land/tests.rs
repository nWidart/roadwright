use super::*;
use crate::{curve::Bezier, maps, save};

fn stranded() -> (World, Town) {
    let (graph, mut town) = maps::made_up(2);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    for _ in 1..4 {
        town.advance_level(&mut world);
    }
    for (x, y) in [(-1, 0), (0, 1)] {
        assert!(world.terrain_mut().tiles.unlock(x, y));
    }
    (world, town)
}

#[test]
fn warn_before_last_token_then_recover_and_repay_once_across_reload() {
    let (mut world, mut town) = stranded();
    let bad = (-1, 1);
    let advice = town.scout(world.graph(), bad).unwrap();
    let warning = advice.warning.unwrap();
    assert_eq!(warning.model, "Copper mine");
    assert_ne!(warning.next, bad);
    let good = town.scout(world.graph(), warning.next).unwrap();
    assert!(good.warning.is_none());
    assert!(good.sites.iter().any(|site| site.model == "Copper mine"));
    assert!(world.terrain_mut().tiles.unlock(-1, 1));
    let bytes = save::save(&world, &town);
    let (mut loaded, mut copy) = save::load(&bytes).unwrap();
    assert!(copy.scout(loaded.graph(), warning.next).is_none());
    copy.set_generated_play(true);
    assert!(!copy.advance_land(&mut loaded, bad));
    assert!(copy.advance_land(&mut loaded, warning.next));
    assert_eq!(copy.land.debt, 1);
    assert_eq!(loaded.graph().terrain().tiles.tokens, 0);
    assert!(!copy.exchange(&mut loaded, warning.next, (0, -1)));
    (world, town) = save::load(&save::save(&loaded, &copy)).unwrap();
    town.set_generated_play(true);
    assert!(!town.advance_land(&mut world, (0, -1)));
    assert_eq!(town.land.debt, 1);
    town.advance_level(&mut world);
    assert_eq!(town.take_level_up().unwrap().tile_tokens, 0);
    assert_eq!(world.graph().terrain().tiles.tokens, 0);
    town.advance_level(&mut world);
    assert_eq!(world.graph().terrain().tiles.tokens, 1);
}

#[test]
fn exchanges_keep_the_centre_links_roads_and_tokens() {
    let (mut world, town) = stranded();
    assert!(world.terrain_mut().tiles.unlock(-2, 0));
    assert!(!town.exchange(&mut world, (0, 0), (1, 0)));
    assert!(!town.exchange(&mut world, (-1, 0), (1, 0)));
    assert!(!town.exchange(&mut world, (-2, 0), (-2, 2)));
    assert!(town.exchange(&mut world, (-2, 0), (1, 1)));
    assert_eq!(world.graph().terrain().tiles.tokens, 0);
    let (mut graph, town) = maps::made_up(2);
    let centre = graph.terrain().tiles.origin;
    graph
        .terrain_mut()
        .tiles
        .unlocked
        .extend([(-1, 0), (-2, 0), (0, 1), (-1, 1)]);
    let a = centre - Vec2::X * 2000.;
    let start = graph.add_node(a.x, a.y);
    let end = graph.add_node(centre.x, centre.y);
    graph.add_segment(start, end, Bezier::straight(a, centre), 8., true);
    let mut world = World::new(graph);
    let mut town = town;
    assert!(!town.exchange(&mut world, (0, 1), (1, 0)));
    town.set_generated_play(true);
    assert!(!town.exchange(&mut world, (-1, 0), (1, 0)));
    assert_eq!(world.graph().live_segments().count(), 1);
}

#[test]
fn old_save_keeps_progress_and_gets_only_a_local_mine_exception() {
    let (mut world, town) = stranded();
    world.terrain_mut().mountains.clear();
    assert!(world.terrain_mut().tiles.unlock(-1, 1));
    let bytes = crate::save::tests::before_land(&world, &town);
    let (mut world, mut town) = save::load(&bytes).unwrap();
    assert_eq!(town.level(), 4);
    assert_eq!(world.graph().terrain().tiles.unlocked.len(), 4);
    assert_eq!(town.land.debt, 0);
    town.set_generated_play(true);
    let relief = town.relief(world.graph()).unwrap();
    assert!(relief.path.is_empty());
    let guide = relief.site;
    assert!(town.advance_land(&mut world, relief.next));
    assert_eq!(town.land.debt, 0);
    let (world, mut town) = save::load(&save::save(&world, &town)).unwrap();
    town.set_generated_play(true);
    let mut graph = world.graph().clone();
    let point = Vec2::from_array(guide.point);
    assert_eq!(town.land_guide(&graph).unwrap().point, guide.point);
    assert!(town.site_near(&graph, point, Model::CopperMine).is_none());
    let [a, b] = guide.street.unwrap().map(Vec2::from_array);
    let start = graph.add_node(a.x, a.y);
    let end = graph.add_node(b.x, b.y);
    graph.add_segment(start, end, Bezier::straight(a, b), 30. / 3.6, true);
    let site = town.site_near(&graph, point, Model::CopperMine).unwrap();
    assert_eq!(town.problem(&graph, &site), None);
    let iron = town.site_near(&graph, point, Model::IronMine).unwrap();
    assert_eq!(
        town.problem(&graph, &iron),
        Some(super::super::NoSite::NeedsMountain)
    );
    town.place(&graph, site).unwrap();
    assert!(town.problem(&graph, &site).is_some());
}

#[test]
fn fresh_web_maps_support_the_early_chain_and_keep_viable_seeds() {
    for seed in 0..=100 {
        let (original, town) = maps::made_up(seed);
        let (graph, generated) = maps::generated(seed);
        assert!(generated.viable_land(&graph), "seed {seed}");
        if town.viable_land(&original) {
            assert_eq!(graph.terrain().tiles, original.terrain().tiles);
        }
    }
}

#[test]
fn no_advance_when_the_mine_is_already_placed_or_reachable() {
    let (mut world, mut town) = stranded();
    assert!(town.relief(world.graph()).is_none());
    assert!(world.terrain_mut().tiles.unlock(-1, 1));
    town.deck[Model::CopperMine.index()] = 0;
    assert!(town.relief(world.graph()).is_none());
}

#[test]
fn a_new_town_does_not_get_a_legacy_mine_permit() {
    let (mut world, town) = stranded();
    assert!(world.terrain_mut().tiles.unlock(-1, 1));
    world.terrain_mut().mountains.clear();
    assert!(town.relief(world.graph()).is_none());
}

#[test]
fn legal_placement_after_bad_purchases_on_every_flagged_map() {
    // The geometric screen in tools/landscape/screen.mjs flagged these
    // possible choices on seeds 1–100. This is a Level 4 fixture, not a
    // playthrough. The separate seed 2 replay earns every batch.
    for seed in [
        2, 7, 10, 15, 17, 18, 27, 28, 30, 33, 35, 36, 38, 40, 41, 43, 58, 60, 64, 67, 69, 73, 85,
        88, 91, 92, 93,
    ] {
        let (graph, mut town) = maps::made_up(seed);
        town.set_generated_play(true);
        let mut world = World::new(graph);
        world.budget_mut().set_free(false);
        for _ in 1..4 {
            town.advance_level(&mut world);
        }
        let mut survey = Survey::new(&town, world.graph());
        let bad: Vec<_> = world
            .graph()
            .terrain()
            .tiles
            .unlockable()
            .into_iter()
            .filter(|&tile| survey.site(tile, Model::CopperMine).is_none())
            .take(3)
            .collect();
        assert_eq!(bad.len(), 3, "seed {seed}");
        for (x, y) in bad {
            assert!(world.terrain_mut().tiles.unlock(x, y));
        }
        let route = town
            .relief(world.graph())
            .unwrap_or_else(|| panic!("seed {seed}"));
        assert_eq!(route.kind, Model::CopperMine, "seed {seed}");
        assert!(!route.permit);
        assert!(town.advance_land(&mut world, route.next));
        assert_eq!(town.land.debt as usize, route.path.len());
        let [a, b] = route.site.street.unwrap().map(Vec2::from_array);
        let mut tool = crate::editor::RoadTool::default();
        for p in [a, b] {
            let options = crate::editor::Options {
                reach: 4.,
                assist: false,
                straight: true,
                lanes: crate::graph::Lanes::two_way(1),
                level: 0,
                flipped: false,
                slip_lane: false,
                hold: None,
            };
            assert_eq!(
                tool.click(&mut world, p, options, maps::DEMO_STREET_SPEED),
                p == b,
                "seed {seed}"
            );
        }
        let site = town
            .site_near(
                world.graph(),
                Vec2::from_array(route.site.point),
                route.kind,
            )
            .unwrap();
        town.place(world.graph(), site)
            .unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
    }
}

#[test]
fn the_last_path_can_require_two_purchases_and_two_repayments() {
    let (mut graph, mut town) = maps::made_up(2);
    town.set_generated_play(true);
    town.deck.fill(0);
    town.deck[Model::CopperMine.index()] = 1;
    let centre = graph.terrain().tiles.origin;
    let land = graph.terrain_mut();
    land.mountains.truncate(1);
    land.mountains[0].centre = centre + Vec2::X * (2. * land.tiles.size);
    land.tiles.tokens = 2;
    let mut world = World::new(graph);
    let alternative = town.scout(world.graph(), (-1, 0)).unwrap().warning.unwrap();
    assert_eq!(alternative.path.len(), 2);
    assert_eq!(alternative.next.0, 1);
    assert!(town.relief(world.graph()).is_none());
    world.terrain_mut().tiles.tokens = 0;
    assert!(town.advance_land(&mut world, alternative.next));
    assert_eq!(town.land.debt, 2);
    assert_eq!(world.graph().terrain().tiles.unlocked.len(), 3);
    for expected in [1, 0] {
        town.advance_level(&mut world);
        assert_eq!(town.land.debt, expected);
        assert_eq!(world.graph().terrain().tiles.tokens, 0);
    }
}

#[test]
fn two_resources_cannot_spend_the_same_last_token() {
    let (mut graph, mut town) = maps::made_up(2);
    town.set_generated_play(true);
    town.deck.fill(0);
    town.deck[Model::CopperMine.index()] = 1;
    town.deck[Model::Farm.index()] = 1;
    let land = graph.terrain_mut();
    let centre = land.tiles.origin;
    land.fertile.truncate(1);
    land.fertile[0].centre = centre - Vec2::X * land.tiles.size;
    land.mountains.truncate(1);
    land.mountains[0].centre = centre + Vec2::X * land.tiles.size;
    land.tiles.tokens = 2;
    assert!(town.scout(&graph, (0, -1)).unwrap().warning.is_some());
    assert!(town.scout(&graph, (1, 0)).unwrap().warning.is_none());
}
