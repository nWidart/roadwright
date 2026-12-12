use super::*;
use crate::terrain::Ground;

#[test]
fn the_town_counts_the_homes_it_puts_up_by_itself() {
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 100.0, -12.0, Model::SmallOffice);
    put(&mut town, &graph, 60.0, 12.0, Model::SmallResidential);
    town.end_stroke();
    assert_eq!(town.homes_grown().0, 0);

    town.settle(&graph, 20);
    let homes: Vec<Building> = buildings(&town)
        .into_iter()
        .filter(|building| building.kind == Kind::Residential)
        .collect();
    let (grown, last) = town.homes_grown();
    // Every home but the one put up by hand.
    assert!(grown > 0);
    assert_eq!(grown as usize, homes.len() - 1);
    assert!(homes.iter().any(|home| home.pos == last));
}

#[test]
fn buildings_keep_to_dry_land() {
    let graph = maps::demo_country();
    let terrain = graph.terrain();
    let mut town = demo(&graph);
    assert!(buildings(&town).len() > 60);
    for building in buildings(&town) {
        for (across, back) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = building.plot().point(across, back);
            assert_eq!(terrain.ground_at(corner), Ground::Land, "{building:?}");
        }
    }

    // Where the southern road crosses the river, nothing can stand
    // beside it.
    let beside = |x: f32| Vec2::new(x, 750.0 + SETBACK);
    let wet = (0..750)
        .map(|x| beside(x as f32))
        .find(|&point| terrain.ground_at(point) == Ground::Water)
        .expect("the road crosses the river");
    let site = town
        .site_near(&graph, wet, Model::SmallResidential)
        .unwrap();
    assert_eq!(town.problem(&graph, &site), Some(NoSite::Water));
    assert_eq!(town.place(&graph, site), Err(NoSite::Water));
    assert_eq!(NoSite::Water.to_string(), "Buildings need dry land.");
}

#[test]
fn buildings_stand_back_from_a_wide_road_by_its_width() {
    // A boulevard, three lanes each way, 300 m east from the origin.
    let mut graph = Graph::new();
    let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
    let curve = Bezier::straight(Vec2::ZERO, Vec2::new(300.0, 0.0));
    let boulevard = graph.add_segment_with(west, east, curve, 14.0, Lanes::two_way(3));
    let mut town = Town::new();
    let half_width = 3.0 * LANE_WIDTH;

    let site = town
        .site_near(&graph, Vec2::new(100.0, 30.0), Model::SmallResidential)
        .unwrap();
    assert_eq!(site.door.segment, boulevard);
    let depth = Model::SmallResidential.size().y;
    let setback = half_width + PAVEMENT + depth / 2.0;
    assert!((site.pos - Vec2::new(100.0, setback)).length() < 0.01);
    assert_eq!(town.problem(&graph, &site), None);
    // A building on the outer lanes would be refused.
    let on_it = Site {
        pos: Vec2::new(150.0, half_width + depth / 2.0 - 1.0),
        ..site
    };
    assert_eq!(town.problem(&graph, &on_it), Some(NoSite::Road));

    // One that stood beside a street comes down when the street is made
    // into a boulevard in its place.
    let mut world = World::new(street());
    let cottage = put(
        &mut town,
        world.graph(),
        200.0,
        12.0,
        Model::SmallResidential,
    );
    town.end_stroke();
    world.edit(|graph| {
        let (from, to) = (graph.add_node(0.0, 1.0), graph.add_node(300.0, 1.0));
        let curve = Bezier::straight(Vec2::new(0.0, 1.0), Vec2::new(300.0, 1.0));
        let segment = graph.add_segment_with(from, to, curve, 14.0, Lanes::two_way(3));
        let edit = Edit {
            added_nodes: vec![from, to],
            added_segments: vec![segment],
            ..Edit::default()
        };
        (edit, ())
    });
    town.roads_changed(&world);
    assert_eq!(town.building(cottage), None);
}

#[test]
fn undoing_a_move_never_overlaps_a_home_that_grew_in_its_place() {
    let graph = street();
    let mut town = Town::new();
    let id = put(&mut town, &graph, 80.0, 12.0, Model::SmallResidential);
    town.end_stroke();
    let old = town.building(id).unwrap().site();
    assert!(town.relocate(&graph, id, Vec2::new(140.0, 12.0)));
    town.end_stroke();
    let grown = town.put_up(&graph, old);
    assert!(!town.undo(&graph, 0));
    assert_eq!(town.standing_at(&old), Some(grown));
    town.pull_down(&graph, grown, 0);
    assert!(town.undo(&graph, 0));
    assert_eq!(town.standing_at(&old), Some(id));
}

#[test]
fn a_building_is_put_beside_the_nearest_road_and_can_be_taken_back() {
    let graph = street();
    let mut town = Town::new();
    // Too far from the street to be put on it.
    assert_eq!(
        town.site_near(&graph, Vec2::new(150.0, 80.0), Model::SmallResidential),
        None
    );

    // It goes on the side of the street that the pointer is on, facing it.
    let site = town
        .site_near(&graph, Vec2::new(100.3, 30.0), Model::SteelMill)
        .unwrap();
    let depth = Model::SteelMill.size().y;
    assert_eq!(
        site.pos,
        Vec2::new(100.0, LANE_WIDTH + PAVEMENT + depth / 2.0)
    );
    assert_eq!(site.facing, Vec2::new(0.0, -1.0));
    assert_eq!(site.door.along, 100.0);
    let factory = town.place(&graph, site).unwrap();
    assert_eq!(town.building(factory).unwrap().places, 12);

    // Nothing goes where it stands, nor right up against it.
    let beside = town
        .site_near(&graph, Vec2::new(149.0, 12.0), Model::SmallResidential)
        .unwrap();
    assert_eq!(town.problem(&graph, &beside), Some(NoSite::Building));
    let clear = town
        .site_near(&graph, Vec2::new(151.0, 12.0), Model::SmallResidential)
        .unwrap();
    assert_eq!(town.problem(&graph, &clear), None);
    // The other side of the street is free.
    let cottage = put(&mut town, &graph, 100.0, -12.0, Model::SmallResidential);
    let home_setback = LANE_WIDTH + PAVEMENT + Model::SmallResidential.size().y / 2.0;
    assert_eq!(
        town.building_at(Vec2::new(100.0, -home_setback)),
        Some(cottage)
    );
    // At the end of the street it keeps clear of the junction.
    let end = town
        .site_near(&graph, Vec2::new(-20.0, 12.0), Model::SmallResidential)
        .unwrap();
    assert!(
        end.door.along >= Model::SmallResidential.size().x / 2.0,
        "{end:?}"
    );
    assert_eq!(town.problem(&graph, &end), None);

    // One stroke, taken back and done again as one.
    assert!(town.end_stroke() && !town.end_stroke());
    assert!(town.undo(&graph, 0) && !town.undo(&graph, 0));
    assert_eq!(buildings(&town).len(), 0);
    assert!(town.redo(&graph, 0) && !town.redo(&graph, 0));
    assert_eq!(buildings(&town).len(), 2);

    // Pulled down by hand, and back again.
    let factory = town.building_at(site.pos).unwrap();
    assert!(town.remove(&graph, factory, 0) && !town.remove(&graph, factory, 0));
    assert!(town.end_stroke());
    assert_eq!(town.building_at(site.pos), None);
    assert!(town.undo(&graph, 0));
    let back = town.building_at(site.pos).unwrap();
    assert_eq!(town.building(back).unwrap().model, Model::SteelMill);
}

#[test]
fn buildings_stand_beside_a_road_facing_it_and_apart() {
    let graph = maps::demo();
    let town = demo(&graph);
    let buildings = buildings(&town);
    let census = town.census();
    assert!(census.people >= 240, "{} people", census.people);
    assert!(census.jobs >= census.workers && census.workers > 200);
    assert!(
        buildings
            .iter()
            .any(|building| building.kind == Kind::Commercial)
    );

    for (index, building) in buildings.iter().enumerate() {
        let size = building.model.size();
        let setback = LANE_WIDTH + PAVEMENT + size.y / 2.0;
        let road = &graph.segment(building.door.segment).centre;
        let kerb = road.point_at(building.door.along);
        assert!((kerb.distance(building.pos) - setback).abs() < 0.01);
        assert!((building.facing - (kerb - building.pos) / setback).length() < 0.01);
        // Clear of the junctions at both ends of its road.
        let (from_start, from_end) = graph.setbacks(building.door.segment);
        assert!(building.door.along - size.x / 2.0 > from_start);
        assert!(building.door.along + size.x / 2.0 < road.length() - from_end);
        assert!(!building.plot().on_a_road(&graph, 0.0));
        for other in &buildings[index + 1..] {
            let crowded = building.plot().crowds(&other.plot(), GAP - 0.01);
            assert!(!crowded, "{building:?} and {other:?}");
        }
    }
    // The figures on the buildings match the people.
    let people = people(&town);
    let residents: u32 = buildings
        .iter()
        .filter(|building| building.kind == Kind::Residential)
        .map(|building| building.taken)
        .sum();
    let filled: u32 = buildings
        .iter()
        .filter(|building| building.model.has_jobs())
        .map(|building| {
            assert!(building.taken <= building.places);
            building.taken
        })
        .sum();
    assert_eq!(residents as usize, people.len());
    assert_eq!(filled, census.workers);
}
