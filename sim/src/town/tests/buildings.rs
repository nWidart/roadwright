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

fn parallel_road(graph: &mut Graph, y: f32, level: i8, kmh: f32) -> SegmentId {
    let [a, b] = [0., 300.].map(|x| graph.add_node_at_level(x, y, level));
    let (lane, _) = graph.add_road(a, b, kmh / 3.6);
    graph.edge(lane).segment
}

#[test]
fn motorway_and_bridge_do_not_hide_a_reachable_ground_road() {
    let mut graph = Graph::new();
    let motorway = parallel_road(&mut graph, 0., 0, 120.);
    parallel_road(&mut graph, 0., 1, 50.);
    let street = parallel_road(&mut graph, 32., 0, 90.);
    let mut town = Town::new();
    let home = Model::SmallResidential;
    let site = town.site_near(&graph, Vec2::new(80., 10.), home).unwrap();
    assert_eq!(site.door.segment, street);
    let mut wrong = site;
    wrong.door.segment = motorway;
    assert_eq!(town.place(&graph, wrong), Err(NoSite::Motorway));
    let id = town.place(&graph, site).unwrap();
    assert!(town.relocate(&graph, id, Vec2::new(160., 10.)));
    assert_eq!(town.building(id).unwrap().door.segment, street);
    let gate = Gate {
        pos: Vec2::new(80., 0.),
        heading: Vec2::X,
        name: 0,
        open: true,
    };
    assert_eq!(gate.door(&graph).unwrap().segment, motorway);
}

#[test]
fn a_motorway_only_town_keeps_its_people_but_grows_no_more_homes() {
    let (mut world, mut town) = street_town();
    let before = workers(&town);
    let before_buildings = buildings(&town);
    let picks = upgrade::picks(world.graph(), &[Vec2::new(150., 0.)], 6.);
    let plan = upgrade::plan(
        world.graph(),
        &town,
        1000,
        &picks,
        Lanes::one_way(2),
        120. / 3.6,
    );
    assert!(upgrade::build(&mut world, &plan));
    town.make_room_for_roads(world.graph(), world.last_edit().unwrap(), 0);
    town.sync_roads(&mut world);
    assert_eq!(workers(&town), before);
    assert!(
        buildings(&town)
            .iter()
            .all(|b| !world.graph().segment_is_live(b.door.segment))
    );
    assert!(
        town.free_site(world.graph(), Model::SmallResidential)
            .is_none()
    );
    assert!(world.undo());
    town.sync_roads(&mut world);
    assert_eq!(buildings(&town), before_buildings);
}

#[test]
fn legacy_motorway_doors_are_repaired_before_the_first_tick() {
    use crate::save::{load, save};
    for nearby in [false, true] {
        let mut graph = Graph::new();
        parallel_road(&mut graph, 0., 0, 120.);
        parallel_road(&mut graph, 0., 1, 30.);
        let other = parallel_road(&mut graph, if nearby { 36. } else { 100. }, 0, 30.);
        let mut town = Town::new();
        // The old game let a cottage face segment 0 even on a motorway.
        let site = town
            .site_near(&street(), Vec2::new(100., 10.), Model::SmallResidential)
            .unwrap();
        let id = town.put_up(&graph, site);
        town.move_in(&graph, id, 0);
        let bytes = save(&World::new(graph), &town);
        let (mut world, mut loaded) = load(&bytes).unwrap();
        let home = loaded.building(id).unwrap();
        assert_eq!((home.pos, home.taken), (site.pos, 1));
        assert_eq!(world.graph().segment_is_live(home.door.segment), nearby);
        if nearby {
            assert_eq!(home.door.segment, other);
        }
        let bytes = save(&world, &loaded);
        let (again, still) = load(&bytes).unwrap();
        assert_eq!(save(&again, &still), bytes);
        assert!(loaded.remove(world.graph(), id, 0) && loaded.end_stroke());
        assert!(loaded.undo(world.graph(), 0));
        assert!(loaded.building_at(site.pos).is_some());
        loaded.step(&mut world);
    }
}

#[test]
fn widening_into_a_motorway_can_push_a_home_towards_a_side_street() {
    for nearby in [false, true] {
        let mut graph = street();
        let other = parallel_road(&mut graph, if nearby { 35. } else { 100. }, 0, 30.);
        let mut town = Town::new();
        let id = put(&mut town, &graph, 100., 12., Model::SmallResidential);
        town.end_stroke();
        town.move_in(&graph, id, 0);
        let before = town.building(id).unwrap();
        let mut world = World::new(graph);
        let picks = upgrade::picks(world.graph(), &[Vec2::new(150., 0.)], 6.);
        let plan = upgrade::plan(
            world.graph(),
            &town,
            1000,
            &picks,
            Lanes::one_way(4),
            120. / 3.6,
        );
        assert!(plan.room.removed.is_empty());
        assert_eq!(plan.room.moved.len(), 1);
        assert!(upgrade::build(&mut world, &plan));
        assert!(town.make_room_for_roads(world.graph(), world.last_edit().unwrap(), 0));
        town.sync_roads(&mut world);
        let moved = town.building(id).unwrap();
        assert_eq!(moved.taken, 1);
        assert_eq!(world.graph().segment_is_live(moved.door.segment), nearby);
        if nearby {
            assert_eq!(moved.door.segment, other);
        }
        assert!(world.undo() && town.undo(world.graph(), 0));
        town.sync_roads(&mut world);
        assert_eq!(town.building(id), Some(before));
        assert!(world.redo() && town.redo(world.graph(), 0));
        town.sync_roads(&mut world);
        assert_eq!(town.building(id), Some(moved));
    }
}

#[test]
fn turning_to_face_a_side_road_must_not_put_the_plot_on_the_motorway() {
    let mut graph = street();
    let mut town = Town::new();
    let id = put(&mut town, &graph, 100., 20., Model::LargeOffice);
    let [a, b] = [0., 300.].map(|y| graph.add_node(134., y));
    graph.add_road(a, b, 10.);
    let mut world = World::new(graph);
    world.edit(|graph| {
        graph.remove_segment(SegmentId(0));
        let motorway = parallel_road(graph, 0., 0, 120.);
        (
            Edit {
                removed_segments: vec![SegmentId(0)],
                added_segments: vec![motorway],
                ..Edit::default()
            },
            (),
        )
    });
    town.sync_roads(&mut world);
    let office = town.building(id).unwrap();
    assert!(!world.graph().segment_is_live(office.door.segment));
    assert!(
        !office
            .plot()
            .run_over(world.graph(), world.graph().live_segments())
    );
}

#[test]
fn a_motorway_behind_a_home_does_not_prevent_widening_its_street() {
    let mut graph = street();
    parallel_road(&mut graph, 35., 0, 120.);
    let mut town = Town::new();
    let id = put(&mut town, &graph, 100., 12., Model::SmallResidential);
    let picks = upgrade::picks(&graph, &[Vec2::new(150., 0.)], 6.);
    let plan = upgrade::plan(&graph, &town, 1000, &picks, Lanes::two_way(2), 14.);
    assert!(plan.room.removed.is_empty());
    let [(moved, site)] = plan.room.moved.as_slice() else {
        panic!("the home should move back")
    };
    assert_eq!(*moved, id);
    assert_eq!(site.facing, town.building(id).unwrap().facing);
}

#[test]
fn removal_warns_only_for_plots_without_another_driveway() {
    for (level, speed, lost) in [(0, 30., 1), (1, 30., 2), (0, 120., 2)] {
        let mut graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 100., 12., Model::SmallResidential);
        put(&mut town, &graph, 200., -12., Model::SmallResidential);
        town.end_stroke();
        parallel_road(&mut graph, 30., level, speed);
        assert_eq!(town.demolition_access_loss(&graph, SegmentId(0)), lost);
        let mut trial = graph.clone();
        let edit = crate::editor::demolish(&mut trial, SegmentId(0));
        assert_eq!(town.lost_access(&trial, &edit), lost);
        town.make_room_for_roads(&trial, &edit, 0);
        let disconnected = buildings(&town)
            .iter()
            .filter(|b| !trial.segment_is_live(b.door.segment))
            .count();
        assert_eq!(disconnected, lost);
        let next = crate::editor::demolish(&mut trial, SegmentId(1));
        assert_eq!(town.lost_access(&trial, &next), 2 - lost);
    }
}
