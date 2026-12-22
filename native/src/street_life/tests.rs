use super::*;
use crate::{BusEdit, classic_town, restore};

/// One row of `turn_arrows` on the ground, pointing down and to the right.
fn row(bits: u8) -> [f32; 10] {
    [0., 10., 20., 0.6, 0.8, bits as f32, 14., 0., -1., 0.]
}

/// Each shape of a traced arrow as its points x, y, height.
fn shapes(packed: &[f32]) -> Vec<Vec<[f32; 3]>> {
    let mut shapes = Vec::new();
    let mut rest = packed;
    while let [count, _, _, points @ ..] = rest {
        let (points, after) = points.split_at(*count as usize * 3);
        shapes.push(points.as_chunks::<3>().0.to_vec());
        rest = after;
    }
    shapes
}

#[test]
fn arrows_have_the_shapes_that_the_web_paints() {
    // From paintArrows in map/lanes.ts: the points of each shape, and the
    // sum of every x and y times its place in the list.
    for (bits, counts, x, y) in [
        (LEFT, "443", 689.743, 1296.078),
        (AHEAD, "43", 286.419, 572.186),
        (RIGHT, "443", 627.401, 1342.834),
        (LEFT | AHEAD | RIGHT, "434343", 2351.902, 4627.929),
        (EXIT_LEFT, "443", 674.185, 1326.786),
        (AHEAD | EXIT_LEFT, "4343", 1063.117, 2095.390),
        (AHEAD | EXIT_RIGHT, "4343", 1038.420, 2113.913),
        (EXIT_LEFT | EXIT_RIGHT, "44343", 1767.664, 3442.712),
        (MERGE_LEFT, "83", 688.580, 1316.287),
        (MERGE_RIGHT, "83", 648.433, 1346.398),
    ] {
        let mut packed = Vec::new();
        trace(&mut packed, &row(bits));
        let shapes = shapes(&packed);
        let read: String = shapes.iter().map(|s| s.len().to_string()).collect();
        assert_eq!(read, counts, "{bits}");
        let sum = |axis: usize| -> f64 {
            (shapes.iter().flatten().enumerate())
                .map(|(i, p)| f64::from(p[axis]) * (i + 1) as f64)
                .sum()
        };
        assert!((sum(0) - x).abs() < 0.01, "{bits}: {}", sum(0));
        assert!((sum(1) - y).abs() < 0.01, "{bits}: {}", sum(1));
    }
}

#[test]
fn arrows_take_light_paint_on_a_motorway_and_follow_a_ramp() {
    let mut packed = Vec::new();
    let mut ramp = row(AHEAD);
    ramp[6] = 120. / 3.6;
    ramp[7] = 1.;
    ramp[9] = 0.01;
    trace(&mut packed, &ramp);
    assert_eq!(packed[..3], [4., 1., 1.]);
    let shapes = shapes(&packed);
    let tip = shapes[1][1];
    assert!((tip[2] - 1.017).abs() < 0.0001, "{tip:?}");
    packed.clear();
    trace(&mut packed, &row(0));
    assert!(packed.is_empty());
}

#[test]
fn map_details_match_the_web_without_orbit() {
    let game = crate::tests::ramp_traffic();
    let details = game.map_details();
    let web = Sim::from_bytes(&game.save()).unwrap();
    assert_eq!(details.revision, game.map().revision);
    assert_eq!(details.raised, web.raised_pavement());
    assert_eq!(details.raised_junctions, web.raised_junctions());
    assert!(!details.raised.is_empty() && !details.raised_junctions.is_empty());
    assert_eq!(details.sidewalks, web.sidewalks());
    let town = classic_town(Some("peak".into())).unwrap();
    let web = Sim::from_bytes(&town.save()).unwrap();
    let details = town.map_details();
    assert!(!details.sidewalks.is_empty());
    assert_eq!(details.sidewalks, web.sidewalks());
    assert_eq!(details.parking_plots, web.parking_plots());
    assert!(game.map().orbit.is_none());
}

#[test]
fn permanent_arrows_and_highway_hints_stay_apart() {
    let mut graph = sim::graph::Graph::new();
    graph.set_terrain(sim::terrain::demo());
    let nodes = [-600., -300., 0.].map(|x| graph.add_node(x, 200.));
    graph.add_edge(nodes[0], nodes[1], 90. / 3.6);
    graph.add_edge(nodes[1], nodes[2], 90. / 3.6);
    let world = sim::world::World::new(graph);
    let game = restore(sim::save::save(&world, &sim::town::Town::new())).unwrap();
    let web = Sim::from_bytes(&game.save()).unwrap();
    let rows = web.turn_arrows();
    let rows = rows.as_chunks::<10>().0;
    let details = game.map_details();
    let hints: HashSet<u32> = rows
        .iter()
        .filter_map(|r| (r[8] >= 0.).then_some(r[8] as u32))
        .collect();
    assert!(!hints.is_empty());
    assert_eq!(
        details
            .directions
            .iter()
            .map(|d| d.road)
            .collect::<HashSet<_>>(),
        hints
    );
    assert_eq!(details.directions.len(), hints.len());
    let hint = rows.iter().find(|r| r[8] >= 0.).unwrap();
    assert_eq!(game.highway_at(hint[1], hint[2]), Some(hint[8] as u32));
    assert_eq!(game.highway_at(f32::NAN, 0.), None);
}

#[test]
fn raised_traffic_is_empty_until_asked_and_lists_only_cars_off_the_ground() {
    let game = crate::tests::ramp_traffic();
    assert!(game.advance(30).raised.is_empty());
    game.enable_raised_traffic();
    let status = game.advance(1);
    assert!(status.orbit.is_empty() && status.targets.is_empty() && status.parked.is_empty());
    let raised = status.raised.as_chunks::<3>().0;
    assert!(!raised.is_empty());
    let (positions, motion) = (&status.positions, &status.motion);
    for &[at, before, now] in raised {
        let at = at as usize * 5;
        // The ramp climbs one level over 100 m from y 200.
        assert!((now - (positions[at + 1] - 200.) / 100.).abs() < 0.0001);
        assert!((before - (motion[at + 1] - 200.) / 100.).abs() < 0.0001);
    }
}

#[test]
fn street_life_holds_only_the_plots_in_view() {
    let game = classic_town(Some("peak".into())).unwrap();
    game.advance(300);
    let web = Sim::from_bytes(&game.save()).unwrap();
    let all = game.street_life(-1e6, -1e6, 1e6, 1e6);
    let people: Vec<f32> = web.parked_people().iter().map(|&id| id as f32).collect();
    assert!(!people.is_empty());
    assert_eq!(all.parked.to_vec(), people);
    assert_eq!(all.time, web.time());
    let far = game.street_life(9000., 9000., 9100., 9100.);
    assert!(far.parked.is_empty() && far.arrivals.is_empty());

    let buildings = web.buildings();
    let plots = web.parking_plots();
    let at = plots.iter().position(|&p| p as f32 == people[0]).unwrap();
    let (x, y) = (buildings[at * 6], buildings[at * 6 + 1]);
    let near = game.street_life(x + 79., y - 1., x + 80., y + 1.);
    assert!(
        near.parked
            .as_chunks::<2>()
            .0
            .iter()
            .any(|p| p[0] == people[0])
    );
    assert!(near.parked.len() < all.parked.len());
}

#[test]
fn cars_that_turn_in_are_told_with_their_last_place_on_the_road() {
    let game = crate::tests::demo();
    let mut arrivals = Vec::new();
    for _ in 0..300 {
        game.advance(20);
        arrivals = game.street_life(-1e6, -1e6, 1e6, 1e6).arrivals.to_vec();
        if !arrivals.is_empty() {
            break;
        }
    }
    let life = game.street_life(-1e6, -1e6, 1e6, 1e6);
    let row = arrivals.as_chunks::<7>().0[0];
    assert!(game.map_details().parking_plots.contains(&(row[0] as u32)));
    assert!(row[6] <= life.time);
}

#[test]
fn a_shelter_stands_on_the_kerb_with_its_queue() {
    let game = classic_town(Some("river".into())).unwrap();
    assert!(game.map_details().shelters.is_empty());
    let place = game.change_bus(BusEdit::Place { x: 130., y: 360. });
    assert_eq!(place.problem, "");
    let shelters = game.map_details().shelters;
    let [stop] = &shelters[..] else {
        panic!("one shelter")
    };
    assert!((stop.along_x.hypot(stop.along_y) - 1.).abs() < 0.001);
    let away = (stop.kerb_x - stop.x) * stop.along_y - (stop.kerb_y - stop.y) * stop.along_x;
    assert!(away > 0., "the shelter stands away from the road");
    let life = game.street_life(0., 0., 1., 1.);
    assert_eq!(life.queues[stop.index as usize], 0);
    let places = waiting_places();
    assert_eq!(places.len(), 6);
    assert_eq!(places.iter().filter(|p| p.seated).count(), 4);
}

#[test]
fn closed_places_of_work_are_named_by_their_place_on_the_map() {
    let game = classic_town(Some("peak".into())).unwrap();
    let web = Sim::from_bytes(&game.save()).unwrap();
    assert_eq!(game.closed_buildings(), web.closed_buildings());
}

#[test]
fn a_home_that_grows_makes_the_details_stale() {
    // Homes grow by themselves in a town without a deck.
    let game = classic_town(None).unwrap();
    game.allow_all_buildings();
    let street = game.preview_street(400., 500., 580., 560., 6., crate::StreetShape::Straight);
    assert!(game.build_street(street.unwrap().id));
    let mill = sim::catalogue::Model::SteelMill.index() as u32;
    assert!(game.building_site(535., 515., mill, None, true).allowed);
    let details = game.map_details();
    assert_eq!(game.map().building_changes, details.buildings);
    let scenery = game.scenery_version();
    let mut status = game.advance(0);
    assert_eq!(details.buildings, status.buildings);
    for _ in 0..200 {
        if status.buildings != details.buildings {
            break;
        }
        status = game.advance(500);
    }
    assert_ne!(status.buildings, details.buildings, "no home grew");
    let now = game.map_details();
    // No edit was made, so the revision alone does not tell.
    assert_eq!(now.revision, details.revision);
    assert_eq!(now.buildings, status.buildings);
    assert_eq!(game.map().building_changes, status.buildings);
    assert_ne!(now.parking_plots, details.parking_plots);
    // The trees tell the same, and the roads did not change.
    let trees = game.standing_trees().version;
    assert_eq!(trees.roads, scenery.roads);
    assert_eq!(trees.buildings, status.buildings);
}
