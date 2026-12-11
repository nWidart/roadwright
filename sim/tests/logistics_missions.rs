//! Integration tests for the resource-production, light-logistics, map-tile,
//! asymmetric lane and mission-level gameplay loop.

use glam::Vec2;
use sim::budget::Budget;
use sim::catalogue::{Model, Placement};
use sim::graph::{Graph, Lanes};
use sim::maps;
use sim::progress;
use sim::terrain::{self, MOUNTAIN_REACH, TILE_SIZE, WATER_REACH};
use sim::town::{NoSite, PenaltyKind, Town};
use sim::upgrade;
use sim::world::{DT, World};

/// The buildings of the Level 1 deck, one by one, biggest first, so that
/// the big ones find room before the small ones fill the roadside.
fn level_one_models() -> Vec<Model> {
    let mut models: Vec<Model> = (progress::level_spec(1).buildings.into_iter())
        .flat_map(|(model, count)| std::iter::repeat_n(model, count as usize))
        .collect();
    models.sort_by(|a, b| (b.size().x * b.size().y).total_cmp(&(a.size().x * a.size().y)));
    models
}

/// Puts up each of `models` at the first of `samples` where it can stand.
fn place_all(town: &mut Town, graph: &Graph, samples: &[Vec2], models: &[Model]) {
    for &model in models {
        let site = (samples.iter())
            .filter_map(|&pos| town.site_near(graph, pos, model))
            .find(|site| town.problem(graph, site).is_none())
            .unwrap_or_else(|| panic!("no room for {model:?}"));
        town.place(graph, site)
            .unwrap_or_else(|e| panic!("failed to place {model:?}: {e:?}"));
    }
}

/// A grid of 30 km/h streets, as a player lays out at Level 1: six streets
/// 512 m long, each `gap` m on from the last from `corner` (up the map for
/// a gap below zero), joined every 128 m.
fn street_grid(graph: &mut Graph, corner: Vec2, gap: f32) {
    let rows: Vec<Vec<_>> = (0..6)
        .map(|row| {
            (0..5)
                .map(|col| {
                    graph.add_node(corner.x + col as f32 * 128.0, corner.y + row as f32 * gap)
                })
                .collect()
        })
        .collect();
    for row in &rows {
        for pair in row.windows(2) {
            graph.add_road(pair[0], pair[1], 30.0 / 3.6);
        }
    }
    for pair in rows.windows(2) {
        for (&from, &to) in pair[0].iter().zip(&pair[1]) {
            graph.add_road(from, to, 30.0 / 3.6);
        }
    }
}

/// Points every few metres over the blocks of a `street_grid`.
fn grid_samples(corner: Vec2, gap: f32) -> Vec<Vec2> {
    (0..=60)
        .flat_map(|x| {
            (0..=20).map(move |y| corner + Vec2::new(x as f32 * 9.0, y as f32 * gap / 4.0))
        })
        .collect()
}

fn flat_street(length: f32) -> Graph {
    let mut graph = Graph::new();
    let a = graph.add_node(0.0, 0.0);
    let b = graph.add_node(length, 0.0);
    graph.add_road(a, b, 30.0 / 3.6);
    graph
}

#[test]
fn starter_city_has_fixed_deck_confined_tile_and_relocatable_buildings() {
    let graph = maps::hamlet();
    let mut town = sim::town::hamlet();

    assert_eq!(town.level(), 1);
    assert!(town.deck_enabled());
    assert_eq!(town.unplaced_buildings() as usize, level_one_models().len());
    let homes = town.deck_count(Model::SmallResidential);
    assert!(homes >= 4);
    assert!(town.deck_count(Model::Farm) >= 1);

    // Building a road outside the unlocked starting tile is refused.
    let tiles = &graph.terrain().tiles;
    assert!(tiles.enabled);
    assert!(tiles.contains(Vec2::new(220.0, 480.0)));
    assert!(!tiles.contains(Vec2::new(220.0 + TILE_SIZE, 480.0)));

    // The map starts with no roads: the player lays the first ones.
    assert_eq!(graph.live_segments().count(), 0);

    // Placing a SmallResidential decrements the deck; removing it gives it back.
    let graph = maps::hamlet_with_lanes();
    let site = town
        .site_near(&graph, Vec2::new(200.0, 460.0), Model::SmallResidential)
        .expect("site near main street");
    let id = town.place(&graph, site).expect("places residential");
    assert_eq!(town.deck_count(Model::SmallResidential), homes - 1);
    assert!(town.remove(&graph, id, 0));
    assert_eq!(town.deck_count(Model::SmallResidential), homes);
}

#[test]
fn terrain_placement_rules_are_enforced_for_farm_mines_and_harbour() {
    let mut graph = Graph::new();
    let country = terrain::demo();
    graph.set_terrain(country);
    // Lay roads across dry land (far from fertile/mountain/water), fertile meadow,
    // near the north-west mountain and near the river.
    let dry_a = graph.add_node(400.0, 760.0);
    let dry_b = graph.add_node(640.0, 760.0);
    graph.add_road(dry_a, dry_b, 10.0);

    let farm_a = graph.add_node(260.0, 310.0);
    let farm_b = graph.add_node(440.0, 310.0);
    graph.add_road(farm_a, farm_b, 10.0);

    let mtn_a = graph.add_node(-120.0, -220.0);
    let mtn_b = graph.add_node(-120.0, -40.0);
    graph.add_road(mtn_a, mtn_b, 10.0);

    let riv_a = graph.add_node(-105.0, 380.0);
    let riv_b = graph.add_node(-105.0, 560.0);
    graph.add_road(riv_a, riv_b, 10.0);

    let town = Town::new();

    // Farm refused on dry non-fertile land, accepted on green fertile meadow.
    let bad_farm = town
        .site_near(&graph, Vec2::new(520.0, 790.0), Model::Farm)
        .unwrap();
    assert_eq!(town.problem(&graph, &bad_farm), Some(NoSite::NeedsFertile));
    let good_farm = town
        .site_near(&graph, Vec2::new(350.0, 340.0), Model::Farm)
        .unwrap();
    assert_eq!(town.problem(&graph, &good_farm), None);

    // Copper mine refused away from mountains, accepted near mountain.
    let bad_mine = town
        .site_near(&graph, Vec2::new(520.0, 790.0), Model::CopperMine)
        .unwrap();
    assert_eq!(town.problem(&graph, &bad_mine), Some(NoSite::NeedsMountain));
    let good_mine = town
        .site_near(&graph, Vec2::new(-90.0, -130.0), Model::CopperMine)
        .unwrap();
    assert!(
        graph
            .terrain()
            .near_mountain(good_mine.pos, 52.0, MOUNTAIN_REACH)
    );
    assert_eq!(town.problem(&graph, &good_mine), None);

    // Fishing harbour refused inland, accepted beside the river.
    let bad_harbour = town
        .site_near(&graph, Vec2::new(520.0, 790.0), Model::FishingHarbour)
        .unwrap();
    assert_eq!(town.problem(&graph, &bad_harbour), Some(NoSite::NeedsWater));
    let good_harbour = town
        .site_near(&graph, Vec2::new(-75.0, 470.0), Model::FishingHarbour)
        .unwrap();
    assert!(
        graph
            .terrain()
            .near_water(good_harbour.pos, 48.0, WATER_REACH)
    );
    assert_eq!(town.problem(&graph, &good_harbour), None);
    assert_eq!(Model::Farm.spec().placement, Placement::Fertile);
}

#[test]
fn add_lane_tool_widens_one_side_asymmetrically_and_charges_money() {
    let graph = flat_street(240.0);
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    let before_money = world.budget().money();
    let town = Town::new();

    // Drag along the right side (+y) of the eastbound street, end to
    // end -> 2 forward, 1 backward.
    let (west, east) = (Vec2::new(5.0, 6.0), Vec2::new(235.0, 6.0));
    let right = upgrade::plan_add_lane(world.graph(), &town, west, east, 12.0)
        .expect("dragging along the right kerb plans +1 lane");
    assert_eq!(right.upgrade.lanes.forward, 2);
    assert_eq!(right.upgrade.lanes.backward, 1);
    assert!(right.upgrade.cost > 0);
    assert!(upgrade::build_add_lane(&mut world, &right));
    assert_eq!(world.budget().money(), before_money - right.upgrade.cost);

    // Drag along the left side (-y) -> now 2 forward, 2 backward.
    let (east, west) = (Vec2::new(235.0, -6.0), Vec2::new(5.0, -6.0));
    let left = upgrade::plan_add_lane(world.graph(), &town, east, west, 12.0)
        .expect("dragging along the left kerb plans +1 lane");
    assert_eq!(left.upgrade.lanes.forward, 2);
    assert_eq!(left.upgrade.lanes.backward, 2);
    assert!(upgrade::build_add_lane(&mut world, &left));

    // Confirm segment is now 2+2.
    let seg = world.graph().live_segments().next().unwrap();
    assert_eq!(world.graph().segment(seg).lanes(), Lanes::two_way(2));
}

#[test]
fn continuous_freight_pollution_clear_traffic_and_level_up_work_end_to_end() {
    // Streets up the map from the x axis, with open land south of it.
    let mut graph = Graph::new();
    street_grid(&mut graph, Vec2::ZERO, -64.0);
    let mut world = World::new(graph);
    world.budget_mut().set_free(false);
    let mut town = Town::new();
    town.init_level_one_deck();

    // Place every Level 1 building in the blocks of the grid.
    let samples = grid_samples(Vec2::new(0.0, -10.0), -64.0);
    place_all(&mut town, world.graph(), &samples, &level_one_models());
    assert_eq!(town.unplaced_buildings(), 0);

    // Run simulation: residents settle, commute, and Farm dispatches continuous
    // grain trucks to SmallCommercial until Level 1 clears -> Level 2!
    let mut saw_freight = false;
    let mut levelled = None;
    for _ in 0..(3.0 * 240.0 / DT) as u32 {
        town.step(&mut world);
        if town.active_freight_count() > 0 {
            saw_freight = true;
        }
        if let Some(lu) = town.take_level_up() {
            levelled = Some(lu);
            break;
        }
    }
    assert!(
        saw_freight,
        "farm should dispatch freight trucks continuously"
    );
    let lu = levelled.unwrap_or_else(|| panic!("no Level 2: {:?}", town.mission_status(&world)));
    assert_eq!(lu.new_level, 2);
    assert_eq!(lu.money_awarded, progress::level_spec(2).money_reward);
    assert_eq!(lu.tile_tokens, 1);
    assert!(
        town.unplaced_buildings() > 0,
        "Level 2 grants new buildings"
    );

    // Clear traffic empties live vehicles cleanly.
    town.clear_traffic(&mut world);
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(town.active_freight_count(), 0);

    // Placing a SteelMill right next to Residential & Farm creates air and
    // noise pollution penalties with focus coordinates.
    town.set_deck_enabled(false);
    let mill_site = town
        .site_near(world.graph(), Vec2::new(120.0, 40.0), Model::SteelMill)
        .expect("mill fits");
    town.place(world.graph(), mill_site).expect("mill placed");
    let status = town.mission_status(&world);
    assert!(
        status
            .penalties
            .iter()
            .any(|p| p.kind == PenaltyKind::AirPollution && p.focus.is_some()),
        "steel mill near homes should report air pollution penalty: {:?}",
        status.penalties
    );
    assert!(Budget::default().money() > 0);
}

#[test]
fn terrain_extractors_adapt_their_size_to_fit_tight_terrain() {
    let mut graph = Graph::new();
    graph.set_terrain(terrain::demo());
    // A short 55 m road along the fertile meadow at (340, 340): a full
    // 64x48 m Farm is wider than the road, so it adapts down to fit cleanly.
    let a = graph.add_node(312.0, 340.0);
    let b = graph.add_node(367.0, 340.0);
    graph.add_road(a, b, 10.0);

    let mut town = Town::new();
    let site = town
        .site_near(&graph, Vec2::new(340.0, 320.0), Model::Farm)
        .expect("road is near");
    assert_eq!(town.problem(&graph, &site), None);
    assert!(
        site.size.x < Model::Farm.size().x,
        "expected adapted width < {}, got {:?}",
        Model::Farm.size().x,
        site.size
    );
    let id = town
        .place(&graph, site)
        .expect("adapted farm places cleanly");
    let placed = town.entities().get::<&sim::town::Building>(id).unwrap();
    assert_eq!(placed.size, site.size);
}

#[test]
fn short_turn_and_three_click_grid_build_cleanly() {
    let mut graph = Graph::new();
    let a = graph.add_node(0.0, 200.0);
    let b = graph.add_node(0.0, 100.0);
    graph.add_road(a, b, 10.0);

    let opts = sim::editor::Options {
        reach: 6.0,
        assist: true,
        straight: false,
        lanes: Lanes::default(),
        level: 0,
        flipped: false,
        slip_lane: true,
        hold: None,
    };

    // Short turn heading north (0, -1) turning east toward (140, 68) makes a
    // tight 90-degree corner + straight horizontal exit.
    let turn = sim::editor::short_turn(
        &graph,
        Vec2::new(0.0, 100.0),
        Vec2::new(0.0, -1.0),
        Vec2::new(140.0, 68.0),
        opts,
    )
    .expect("short turn plans cleanly");
    assert_eq!(turn.angle_deg, 90.0);
    assert!(turn.pieces.len() >= 2);
    let edit = sim::editor::build_layout(&mut graph, &turn.pieces, 10.0, Lanes::default());
    assert!(!edit.added_segments.is_empty());

    // Three-click grid: baseline (200, 0) -> (440, 0), expanded south to (440, 160).
    let grid = sim::editor::grid_from_axis(
        &graph,
        Vec2::new(200.0, 0.0),
        Vec2::new(440.0, 0.0),
        Vec2::new(440.0, 160.0),
        80.0,
        opts,
    );
    assert_eq!(grid.blocks, (3, 1));
    let styled: Vec<_> = grid.pieces.into_iter().zip(grid.piece_lanes).collect();
    let grid_edit = sim::editor::build_layout_with_lanes(&mut graph, &styled, 10.0);
    assert!(grid_edit.added_segments.len() >= 8);
}

#[test]
fn grid_one_way_keeps_perimeter_two_way_and_sizes_fit_two_buildings_wide() {
    let opts = sim::editor::Options {
        reach: 6.0,
        assist: true,
        straight: false,
        lanes: Lanes::default(),
        level: 0,
        flipped: false,
        slip_lane: true,
        hold: None,
    };

    // 1. One-way grid: outer perimeter stays two-way; interior parallel ribs
    //    are one-way, with NO interior cross-streets cutting across the strips.
    let mut graph = Graph::new();
    let block = sim::editor::GRID_NARROW;
    let one_way = sim::editor::Options {
        lanes: Lanes::one_way(1),
        ..opts
    };
    let grid = sim::editor::grid_from_axis(
        &graph,
        Vec2::new(0.0, 0.0),
        Vec2::new(block * 3.0, 0.0),
        Vec2::new(block * 3.0, block * 2.0),
        block,
        one_way,
    );
    assert_eq!(grid.blocks, (3, 1));
    let styled: Vec<_> = grid.pieces.into_iter().zip(grid.piece_lanes).collect();
    let edit = sim::editor::build_layout_with_lanes(&mut graph, &styled, 10.0);
    assert!(!edit.added_segments.is_empty());

    let mut outer_two_way = 0;
    let mut inner_one_way = 0;
    let max_x = block * 3.0;
    let max_y = block * 2.0;
    for &seg_id in &edit.added_segments {
        let seg = graph.segment(seg_id);
        let mid = seg.curve.point(0.5);
        let on_outer = mid.x < 18.0 || mid.x > max_x - 18.0 || mid.y < 18.0 || mid.y > max_y - 18.0;
        let is_one_way = seg.lanes().backward == 0;
        if on_outer {
            assert!(
                !is_one_way,
                "outer perimeter segment at {mid:?} should stay two-way"
            );
            outer_two_way += 1;
        } else {
            assert!(
                is_one_way,
                "interior rib segment at {mid:?} should be one-way"
            );
            // Every interior rib must run along Y (no horizontal cross-bars).
            let dir = (seg.curve.end() - seg.curve.start()).normalize_or_zero();
            assert!(
                dir.y.abs() > 0.9,
                "unexpected interior cross-street at {mid:?} (dir {dir:?})"
            );
            inner_one_way += 1;
        }
    }
    assert!(outer_two_way >= 8, "expected outer perimeter segments");
    assert_eq!(inner_one_way, 2, "expected exactly 2 interior one-way ribs");

    // 2. For the same dragged baseline length (~200 m), Narrow, Medium and Wide
    //    produce strictly distinct fixed strip interspacings (64 m < 92 m < 128 m).
    let empty = Graph::new();
    let narrow_g = sim::editor::grid_from_axis(
        &empty,
        Vec2::ZERO,
        Vec2::new(200.0, 0.0),
        Vec2::new(200.0, 140.0),
        sim::editor::GRID_NARROW,
        opts,
    );
    let medium_g = sim::editor::grid_from_axis(
        &empty,
        Vec2::ZERO,
        Vec2::new(200.0, 0.0),
        Vec2::new(200.0, 140.0),
        sim::editor::GRID_MEDIUM,
        opts,
    );
    let wide_g = sim::editor::grid_from_axis(
        &empty,
        Vec2::ZERO,
        Vec2::new(200.0, 0.0),
        Vec2::new(200.0, 140.0),
        sim::editor::GRID_WIDE,
        opts,
    );
    assert_eq!(narrow_g.size.0, sim::editor::GRID_NARROW);
    assert_eq!(medium_g.size.0, sim::editor::GRID_MEDIUM);
    assert_eq!(wide_g.size.0, sim::editor::GRID_WIDE);
    assert!(narrow_g.size.0 < medium_g.size.0 && medium_g.size.0 < wide_g.size.0);
    assert_eq!(narrow_g.blocks.0, 3);
    assert_eq!(medium_g.blocks.0, 2);

    // 3. Each density (Narrow, Medium, Wide) fits 2 buildings of its size
    //    back-to-back across a single strip cleanly.
    for (density, model) in [
        (sim::editor::GRID_NARROW, Model::SmallCommercial),
        (sim::editor::GRID_MEDIUM, Model::MediumCommercial),
        (sim::editor::GRID_WIDE, Model::LargeCommercial),
    ] {
        let mut g = Graph::new();
        let gr = sim::editor::grid_from_axis(
            &g,
            Vec2::new(0.0, 0.0),
            Vec2::new(density * 2.0, 0.0),
            Vec2::new(density * 2.0, density * 1.6),
            density,
            opts,
        );
        let pieces: Vec<_> = gr.pieces.into_iter().zip(gr.piece_lanes).collect();
        let e = sim::editor::build_layout_with_lanes(&mut g, &pieces, 10.0);
        assert!(!e.added_segments.is_empty());

        let mut town = Town::new();
        // Place two buildings back-to-back across the strip (one facing the
        // left road at x = 0, one facing the right rib at x = density).
        let mid_y = density * 0.8;
        let first_pos = Vec2::new(14.0, mid_y);
        let second_pos = Vec2::new(density - 14.0, mid_y);
        let s1 = town
            .site_near(&g, first_pos, model)
            .unwrap_or_else(|| panic!("first {model:?} site in {density}m block"));
        assert_eq!(
            town.problem(&g, &s1),
            None,
            "first {model:?} failed in {density}m block"
        );
        town.place(&g, s1).expect("place first building");

        let s2 = town
            .site_near(&g, second_pos, model)
            .unwrap_or_else(|| panic!("second {model:?} site in {density}m block"));
        assert_eq!(
            town.problem(&g, &s2),
            None,
            "second {model:?} failed width-wise beside first in {density}m block"
        );
        town.place(&g, s2).expect("place second building");
    }
}

#[test]
fn level_one_buildings_all_get_staffed_and_trigger_level_two() {
    // A small grid of streets inside the starting tile, as a player lays
    // out before placing the Level 1 deck.
    let mut graph = sim::maps::hamlet();
    let corner = Vec2::new(-120.0, 330.0);
    street_grid(&mut graph, corner, 64.0);
    let mut town = sim::town::hamlet();
    let mut world = World::new(graph);
    town.set_deck_enabled(true);

    // Place every Level 1 building in its blocks.
    let samples = grid_samples(corner - Vec2::new(0.0, 20.0), 64.0);
    place_all(&mut town, world.graph(), &samples, &level_one_models());
    town.end_stroke();

    // Run up to 3 simulated days (every building gets staffed, trips complete,
    // and City Level 2 unlocks).
    let mut leveled = false;
    for _ in 0..8_000 {
        town.step(&mut world);
        if town.take_level_up().is_some() || town.level() >= 2 {
            leveled = true;
            break;
        }
    }
    let summary: Vec<_> = town
        .entities()
        .query::<&sim::town::Building>()
        .iter()
        .map(|b| (b.model, b.pos, b.taken, b.places, b.has_trip))
        .collect();
    assert!(
        leveled,
        "expected hamlet Level 1 to reach Level 2, status: {:?}, buildings: {:?}",
        town.mission_status(&world),
        summary,
    );
}
