use super::*;

/// How far to the driver's right of the lane centre the front bumper appears.
fn offset(world: &World, id: Entity) -> f32 {
    let route = world.entities.get::<&Route>(id).unwrap();
    let motion = world.entities.get::<&Motion>(id).unwrap();
    let (centre, direction) = world.graph.place(route.edge(), route.next(), motion.pos);
    let (front, facing) = world.place(&route, &motion);
    assert_eq!(facing, direction);
    (front - centre).dot(facing.perp())
}

fn road(forward: u8, backward: u8) -> (World, Vec<EdgeId>, Vec<EdgeId>) {
    let mut graph = Graph::new();
    let [a, b] = [0., 300.].map(|x| graph.add_node(x, 0.));
    let (east, west) = straight(
        &mut graph,
        a,
        b,
        Lanes {
            forward,
            backward,
            added: 0,
        },
    );
    (World::new(graph), east, west)
}

#[test]
fn the_leftmost_lane_keeps_left_and_all_others_keep_right() {
    let (mut world, east, west) = road(3, 2);
    for lanes in [east, west] {
        let cars: Vec<_> = lanes
            .iter()
            .map(|&lane| put(&mut world, vec![lane], 150., 1.))
            .collect();
        for (i, &id) in cars.iter().enumerate() {
            let side = if i + 1 == lanes.len() { -1. } else { 1. };
            assert!((0.4..=0.8).contains(&(side * offset(&world, id))));
        }
    }
}

#[test]
fn only_nearby_slow_traffic_in_the_same_direction_counts() {
    let (mut world, east, west) = road(2, 1);
    let lone = put(&mut world, vec![east[1]], 150., 0.);
    let passing = put(&mut world, vec![east[0]], 150., 12.);
    let far = put(&mut world, vec![east[1]], 80., 0.);
    let oncoming = put(&mut world, vec![west[0]], 150., 0.);
    let behind = put(&mut world, vec![west[0]], 143., 0.);
    for id in [lone, passing, far, oncoming, behind] {
        assert_eq!(offset(&world, id), 0.);
    }
    hold(&mut world, passing, 0.);
    assert!(offset(&world, lone) < -0.4);
    assert!(offset(&world, passing) > 0.4);
}

#[test]
fn a_queue_in_one_lane_opens_the_corridor_and_releases_it_gradually() {
    let (mut world, east, _) = road(2, 0);
    let lane = east[0];
    let first = put(&mut world, vec![lane], 160., 0.);
    let last = put(&mut world, vec![lane], 153., 0.);
    let full = offset(&world, first);
    assert!(full > 0.4 && offset(&world, last) > 0.4);
    let mut previous = full;
    for tenth in 1..=80 {
        hold(&mut world, first, tenth as f32 / 10.);
        let now = offset(&world, last);
        assert!(now <= previous && previous - now < 0.05);
        previous = now;
    }
    assert_eq!(previous, 0.);
    hold(&mut world, first, 0.);
    assert_eq!(offset(&world, last), full);
    set_motion(&mut world, first, 169., 0.);
    let part = offset(&world, last);
    assert!(part > 0. && part < full);
    set_motion(&mut world, first, 200., 0.);
    assert_eq!(offset(&world, last), 0.);
}

#[test]
fn a_queued_driver_can_still_move_over_for_a_turn() {
    let (graph, arms) = wide_crossroads();
    let west = &arms[WEST].0;
    let mut world = World::new(graph);
    put(&mut world, vec![west[0], arms[EAST].1[0]], 168., 0.);
    let id = put(&mut world, vec![west[0], arms[NORTH].1[0]], 160., 0.);
    let before = offset(&world, id);
    assert!(before > 0.4);
    world.step();
    assert_eq!(edge_of(&world, id), Some(west[1]));
    assert!((offset(&world, id) - LANE_WIDTH - before).abs() < 0.05);
    assert_eq!(run_for(&mut world, 60.).0.len(), 2);
}

#[test]
fn placement_survives_a_save_matches_the_brush_and_stops_at_the_turn() {
    let (graph, arms) = wide_crossroads();
    let lane = arms[WEST].0[1];
    let end = graph.edge(lane).lane_end();
    let mut world = World::new(graph);
    let id = put(
        &mut world,
        vec![lane, arms[NORTH].1[0]],
        end - STOP_MARGIN,
        0.,
    );
    put(&mut world, vec![lane], end - 8., 0.);
    let shift = offset(&world, id);
    assert!(shift < -0.4);
    let bytes = crate::save::save(&world, &crate::town::Town::new());
    let (mut loaded, _) = crate::save::load(&bytes).unwrap();
    assert_eq!(offset(&loaded, id), shift);
    let front = loaded.graph.lane_point(lane, end - STOP_MARGIN) + Vec2::Y * shift;
    assert_eq!(loaded.traffic_under(&[front], 0.1).len(), 1);
    set_motion(&mut loaded, id, end + 0.1, 1.);
    assert_eq!(offset(&loaded, id), 0.);
}

#[test]
fn freight_keeps_inside_its_lane() {
    let (mut world, east, _) = road(2, 0);
    let [van, truck] =
        [(east[0], VehicleClass::Van), (east[1], VehicleClass::Truck)].map(|(lane, class)| {
            world
                .spawn_at_with(vec![lane], Some(100.), None, 0., class)
                .unwrap()
        });
    for (id, width) in [(van, 2.15), (truck, 2.35)] {
        let shift = offset(&world, id).abs();
        assert!(shift > 0.4 && shift + width / 2. < LANE_WIDTH / 2.);
    }
}

#[test]
fn the_queue_on_a_bend_is_measured_across_the_lanes() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(100., 100.);
    let bend = crate::curve::Bezier::around(Vec2::ZERO, Vec2::new(100., 0.), Vec2::splat(100.));
    let segment = graph.add_segment_with(a, b, bend, 25., Lanes::one_way(3));
    let lanes = &graph.segment(segment).forward;
    let (right, left) = (lanes[0], lanes[2]);
    let at = graph.across(right, left, 120.);
    let mut world = World::new(graph);
    let car = put(&mut world, vec![right], 120., 0.);
    put(&mut world, vec![left], at + 12., 0.);
    assert!(offset(&world, car) > 0.6);
}
