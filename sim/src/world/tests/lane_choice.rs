use super::*;

/// The wide crossroads, with the lanes driving east from the west arm
/// painted so that the kerb lane only turns right and the inner lane
/// only goes on.
fn painted_crossroads() -> (Graph, Vec<Arm>) {
    let (mut graph, arms) = wide_crossroads();
    let west = &arms[2];
    graph.set_arrows(west.0[0], Some(Arrows::RIGHT));
    graph.set_arrows(west.0[1], Some(Arrows::AHEAD));
    (graph, arms)
}

/// Runs until no one is left, or for at most `seconds`. Returns the road
/// each vehicle went on to from its first one.
fn first_turns(world: &mut World, seconds: f32) -> HashMap<Entity, EdgeId> {
    let mut turned_into = HashMap::new();
    while world.vehicle_count() > 0 && world.time() < seconds {
        run_for(world, DT);
        for (id, route) in world.entities.query::<(Entity, &Route)>().iter() {
            if route.leg == 1 {
                turned_into
                    .entry(id)
                    .or_insert(world.graph.way_of(route.edge()));
            }
        }
    }
    turned_into
}

#[test]
fn drivers_move_to_the_lane_painted_for_their_way() {
    let (graph, arms) = painted_crossroads();
    let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
    let mut world = World::new(graph);
    // Going on from the kerb lane, and right from the inner one: both
    // have to move over.
    let ahead = world.spawn(vec![west.0[0], east.1[0]]).unwrap();
    let right = world.spawn(vec![west.0[1], south.1[0]]).unwrap();
    let turned_into = first_turns(&mut world, 120.0);
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(turned_into[&ahead], east.1[0]);
    assert_eq!(turned_into[&right], south.1[0]);
}

/// The way a vehicle is on, if it is still on the road.
fn way_of(world: &World, id: Entity) -> Option<EdgeId> {
    edge_of(world, id).map(|edge| world.graph.way_of(edge))
}

#[test]
fn a_driver_in_the_wrong_lane_follows_its_arrow_and_finds_a_new_way() {
    // Art. 77.1: at the junction drivers follow a way painted on the
    // lane they are in. One coming fast down the kerb lane, which only
    // turns right, is too near its end to move over for the way on.
    // They turn right without stopping, and find a new way from there.
    let (graph, arms) = painted_crossroads();
    let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
    let mut world = World::new(graph);
    let end = world.graph.edge(west.0[0]).lane_end();
    let driver = put(&mut world, vec![west.0[0], east.1[0]], end - 15.0, 10.0);
    let mut slowest = f32::INFINITY;
    while edge_of(&world, driver) == Some(west.0[0]) {
        assert!(world.time() < 10.0, "the driver never left the lane");
        run_for(&mut world, DT);
        slowest = slowest.min(world.entities.get::<&Motion>(driver).unwrap().speed);
    }
    assert_eq!(way_of(&world, driver), Some(south.1[0]));
    assert!(slowest > CRAWL, "the driver stopped at the line");
    while world.vehicle_count() > 0 {
        assert!(world.time() < 300.0, "the driver never got there");
        run_for(&mut world, DT);
    }
}

#[test]
fn nobody_waits_at_the_line_in_a_lane_that_leads_somewhere() {
    // Art. 77.1. Side by side at the end of the lanes, each in the lane
    // the other needs: neither can move over.
    let (graph, arms) = painted_crossroads();
    let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
    let mut world = World::new(graph);
    let end = world.graph.edge(west.0[0]).lane_end() - STOP_MARGIN;
    let ahead = put(&mut world, vec![west.0[0], east.1[0]], end, 0.0);
    let right = put(&mut world, vec![west.0[1], south.1[0]], end, 0.0);
    // Each soon sets off into the junction, the way their lane leads,
    // and goes round to where they were going.
    while [ahead, right]
        .iter()
        .any(|&id| world.entities.get::<&Motion>(id).unwrap().pos < end + STOP_MARGIN)
    {
        assert!(world.time() < 3.0, "a driver waited at the line");
        run_for(&mut world, DT);
    }
    let turned_into = first_turns(&mut world, 300.0);
    assert_eq!(world.vehicle_count(), 0);
    assert_eq!(turned_into[&ahead], south.1[0]);
    assert_eq!(turned_into[&right], east.1[0]);
}

#[test]
fn no_lane_change_across_the_solid_line_before_a_junction() {
    // Art. 72.2: no one crosses the solid line between lanes that lead
    // different ways before a junction. A driver bound east in the kerb
    // lane, which only turns right, is past where the line starts and
    // slow enough to move over: they stay in their lane, follow its
    // arrow (art. 77.1) and find a new way from there.
    let (graph, arms) = painted_crossroads();
    let (east, south, west) = (&arms[0], &arms[1], &arms[2]);
    let mut world = World::new(graph);
    let end = world.graph.edge(west.0[0]).lane_end();
    let driver = put(&mut world, vec![west.0[0], east.1[0]], end - 25.0, 3.0);
    while edge_of(&world, driver)
        .is_some_and(|edge| world.graph.edge(edge).segment == world.graph.edge(west.0[0]).segment)
    {
        assert!(world.time() < 20.0, "the driver never left the road");
        assert_eq!(edge_of(&world, driver), Some(west.0[0]), "moved over");
        run_for(&mut world, DT);
    }
    assert_eq!(way_of(&world, driver), Some(south.1[0]));
}

#[test]
fn no_one_overtakes_across_the_solid_line_before_a_junction() {
    // Art. 72.2. Both lanes lead east, but the kerb lane turns right
    // as well: a solid line parts them. A driver queued behind a car
    // standing at the line does not pass it by the empty kerb lane.
    let (mut graph, arms) = wide_crossroads();
    let (east, west) = (&arms[0], &arms[2]);
    graph.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
    graph.set_arrows(west.0[1], Some(Arrows::AHEAD));
    let mut world = World::new(graph);
    let end = world.graph.edge(west.0[1]).lane_end() - STOP_MARGIN;
    let standing = put(&mut world, vec![west.0[1], east.1[1]], end, 0.0);
    let driver = put(&mut world, vec![west.0[1], east.1[1]], end - 20.0, 0.0);
    while world.time() < 10.0 {
        stand(&mut world, standing, end);
        run_for(&mut world, DT);
        assert_eq!(edge_of(&world, driver), Some(west.0[1]), "moved over");
    }
}

#[test]
fn drivers_move_over_before_a_short_road_whose_solid_line_leaves_little_room() {
    // Two lanes east run on into a road 120 m long, whose kerb lane
    // only turns right at its end and whose other lane only goes on. The
    // solid line before that junction (art. 72.2) leaves too little of
    // the short road to move over on, so a driver bound east moves over
    // before they reach it.
    let mut graph = Graph::new();
    let [start, join, cross, east, south] = [
        (-500.0, 0.0),
        (-120.0, 0.0),
        (0.0, 0.0),
        (300.0, 0.0),
        (0.0, 300.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let long = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let short = straight(&mut graph, join, cross, Lanes::one_way(2)).0;
    let ahead = straight(&mut graph, cross, east, Lanes::one_way(1)).0;
    straight(&mut graph, cross, south, Lanes::one_way(1));
    graph.set_arrows(short[0], Some(Arrows::RIGHT));
    graph.set_arrows(short[1], Some(Arrows::AHEAD));
    let mut world = World::new(graph);
    let driver = put(&mut world, vec![long[0], short[0], ahead[0]], 20.0, 14.0);
    let mut last = long[0];
    while let Some(edge) = edge_of(&world, driver)
        && world.graph.edge(edge).segment == world.graph.edge(long[0]).segment
    {
        assert!(world.time() < 60.0, "the driver never left the road");
        last = edge;
        run_for(&mut world, DT);
    }
    assert_eq!(last, long[1]);
}

#[test]
fn a_driver_in_the_wrong_lane_takes_a_way_it_leads_that_has_room() {
    // The kerb lane from the west goes on or turns right, and a driver
    // at its end is bound north. They take whichever of the two ways
    // has room.
    for (full, taken) in [(SOUTH, EAST), (EAST, SOUTH)] {
        let (mut graph, arms) = wide_crossroads();
        let (west, north) = (&arms[2], &arms[3]);
        graph.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
        graph.set_arrows(west.0[1], Some(Arrows::LEFT));
        let mut world = World::new(graph);
        // A car broken down at the start of each lane out the full way.
        let broken_down: Vec<(Entity, f32)> = (arms[full].1.iter())
            .map(|&lane| {
                let pos = world.graph.edge(lane).lane_start() + VEHICLE_LENGTH + 3.0;
                (put(&mut world, vec![lane], pos, 0.0), pos)
            })
            .collect();
        let end = world.graph.edge(west.0[0]).lane_end() - STOP_MARGIN;
        let driver = put(&mut world, vec![west.0[0], north.1[0]], end, 0.0);
        while edge_of(&world, driver) == Some(west.0[0]) {
            assert!(world.time() < 10.0, "the driver never left the lane");
            for &(id, pos) in &broken_down {
                stand(&mut world, id, pos);
            }
            run_for(&mut world, DT);
        }
        assert_eq!(way_of(&world, driver), Some(arms[taken].1[0]));
    }
}

#[test]
fn a_driver_sent_round_the_block_by_their_lane_moves_over_in_time_the_next_time() {
    // Two lanes east into a junction: the kerb lane only turns right,
    // round a block back to the start of the road, and the other only
    // turns left, the driver's way. A driver at the end of the kerb
    // lane goes round the block once, not for ever.
    let mut graph = Graph::new();
    let [start, join, up, down, back] = [
        (-300.0, 0.0),
        (0.0, 0.0),
        (0.0, -300.0),
        (0.0, 300.0),
        (-300.0, 300.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let left = straight(&mut graph, join, up, Lanes::one_way(1)).0;
    let right = straight(&mut graph, join, down, Lanes::one_way(1)).0;
    straight(&mut graph, down, back, Lanes::one_way(1));
    straight(&mut graph, back, start, Lanes::one_way(1));
    graph.set_connections(join, Some(vec![(two[0], right[0]), (two[1], left[0])]));
    let mut world = World::new(graph);
    let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
    let driver = put(&mut world, vec![two[0], left[0]], end, 0.0);
    let mut rounds = 0;
    let mut was = edge_of(&world, driver);
    while world.vehicle_count() > 0 {
        assert!(world.time() < 300.0, "the driver never got there");
        run_for(&mut world, DT);
        let now = edge_of(&world, driver);
        rounds += (now == Some(right[0]) && was != now) as u32;
        was = now;
    }
    assert_eq!(rounds, 1);
}

#[test]
fn a_driver_whose_lane_leads_only_to_where_their_way_cannot_go_waits_to_move_over() {
    // Two lanes east into a fork: the kerb lane turns right, the other
    // goes on left, and neither road goes anywhere from there. A driver
    // bound left at the end of the kerb lane cannot follow it and find
    // a new way, so they move over.
    let mut graph = Graph::new();
    let [start, fork, left, right] = [(-300.0, 0.0), (0.0, 0.0), (300.0, -45.0), (300.0, 45.0)]
        .map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, fork, Lanes::one_way(2)).0;
    let up = straight(&mut graph, fork, left, Lanes::one_way(1)).0;
    let down = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
    graph.set_connections(fork, Some(vec![(two[0], down[0]), (two[1], up[0])]));
    let mut world = World::new(graph);
    let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
    let driver = put(&mut world, vec![two[0], up[0]], end, 0.0);
    while edge_of(&world, driver) != Some(up[0]) {
        assert!(world.time() < 30.0, "the driver never got their way");
        assert_ne!(edge_of(&world, driver), Some(down[0]));
        run_for(&mut world, DT);
    }
}

#[test]
fn a_driver_in_a_lane_with_no_way_out_moves_over_even_if_their_way_is_not_from_there() {
    // Two lanes east into a junction with two roads out, east and south.
    // The kerb lane leads nowhere, and the other only east, so no lane
    // leads south. East goes round to where south leads.
    let mut graph = Graph::new();
    let [start, join, east, south, end] = [
        (-300.0, 0.0),
        (0.0, 0.0),
        (300.0, 0.0),
        (0.0, 300.0),
        (0.0, 600.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let ahead = straight(&mut graph, join, east, Lanes::one_way(1)).0;
    let down = straight(&mut graph, join, south, Lanes::one_way(1)).0;
    straight(&mut graph, east, south, Lanes::one_way(1));
    let on = straight(&mut graph, south, end, Lanes::one_way(1)).0;
    graph.set_connections(join, Some(vec![(two[1], ahead[0])]));
    let mut world = World::new(graph);
    // Standing at the end of the kerb lane, on the way south.
    let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
    let driver = put(&mut world, vec![two[0], down[0], on[0]], end, 0.0);
    while edge_of(&world, driver) != Some(ahead[0]) {
        assert!(world.time() < 60.0, "the driver never got out of the lane");
        run_for(&mut world, DT);
    }
}

#[test]
fn two_drivers_bound_for_the_same_lane_out_take_turns() {
    // Two lanes east into a junction, and two lanes out to the right.
    // The kerb lane is joined to both lanes out, the other to the left
    // one only. One driver stands at the end of each, both bound for
    // the left lane out.
    let mut graph = Graph::new();
    let [start, join, south] =
        [(-300.0, 0.0), (0.0, 0.0), (0.0, 300.0)].map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let out = straight(&mut graph, join, south, Lanes::one_way(2)).0;
    graph.set_connections(
        join,
        Some(vec![(two[0], out[0]), (two[0], out[1]), (two[1], out[1])]),
    );
    let mut world = World::new(graph);
    let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
    let drivers = [0, 1].map(|k| put(&mut world, vec![two[k], out[1]], end, 0.0));
    while drivers
        .iter()
        .any(|&id| edge_of(&world, id).is_some_and(|edge| two.contains(&edge)))
    {
        assert!(world.time() < 30.0, "neither went");
        run_for(&mut world, DT);
    }
}

#[test]
fn a_driver_picks_their_lane_before_short_pieces_of_road_that_leave_no_room_to_move_over() {
    // Two lanes north, then 4 m and 84 m more of them, into a junction
    // where only the left lane turns left. Drivers pick their lane in
    // time, on the long road, not in the queue on the short one.
    let mut graph = Graph::new();
    let [start, a, b, join, west, east] = [
        (0.0, 600.0),
        (0.0, 200.0),
        (0.0, 196.0),
        (0.0, 112.0),
        (-300.0, 112.0),
        (300.0, 112.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let first = straight(&mut graph, start, a, Lanes::one_way(2)).0;
    let piece = straight(&mut graph, a, b, Lanes::one_way(2)).0;
    let arm = straight(&mut graph, b, join, Lanes::one_way(2)).0;
    let left = straight(&mut graph, join, west, Lanes::one_way(1)).0;
    let right = straight(&mut graph, join, east, Lanes::one_way(1)).0;
    graph.set_connections(join, Some(vec![(arm[0], right[0]), (arm[1], left[0])]));
    let mut world = World::new(graph);
    let driver = put(
        &mut world,
        vec![first[0], piece[0], arm[0], left[0]],
        50.0,
        10.0,
    );
    while edge_of(&world, driver).is_some_and(|edge| first.contains(&edge)) {
        assert!(world.time() < 60.0, "the driver never left the first road");
        run_for(&mut world, DT);
    }
    assert_eq!(
        edge_of(&world, driver),
        Some(piece[1]),
        "the driver left the long road in the wrong lane"
    );
}

#[test]
fn a_driver_moves_over_to_a_lane_that_leads_their_way_even_if_they_must_move_over_again_after() {
    // Two lanes north into a junction: the kerb lane turns west, the
    // other goes on east, into the left lane of a short road with two
    // lanes. At its end only its kerb lane goes on east.
    let mut graph = Graph::new();
    let [start, join, west, east, far, up] = [
        (0.0, 300.0),
        (0.0, 0.0),
        (-300.0, 0.0),
        (100.0, 0.0),
        (400.0, 0.0),
        (100.0, -300.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let left = straight(&mut graph, join, west, Lanes::one_way(1)).0;
    let short = straight(&mut graph, join, east, Lanes::one_way(2)).0;
    let on = straight(&mut graph, east, far, Lanes::one_way(1)).0;
    let turn = straight(&mut graph, east, up, Lanes::one_way(1)).0;
    graph.set_connections(join, Some(vec![(two[0], left[0]), (two[1], short[1])]));
    graph.set_connections(east, Some(vec![(short[0], on[0]), (short[1], turn[0])]));
    let mut world = World::new(graph);
    let driver = put(&mut world, vec![two[0], short[0], on[0]], 100.0, 0.0);
    while edge_of(&world, driver) != Some(on[0]) {
        assert!(world.time() < 60.0, "the driver never got their way");
        assert_ne!(
            edge_of(&world, driver),
            Some(left[0]),
            "the driver went another way"
        );
        run_for(&mut world, DT);
    }
}

#[test]
fn a_truck_in_a_lane_that_leads_nowhere_moves_over_into_a_standing_queue() {
    // Two lanes east down to one, with the kerb lane joined to nothing,
    // as a player may leave a junction: all in it have to move over.
    let mut graph = Graph::new();
    let [start, join, end] =
        [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
    let two = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    let one = straight(&mut graph, join, end, Lanes::one_way(1)).0;
    graph.set_connections(join, Some(vec![(two[1], one[0])]));
    let mut world = World::new(graph);
    // A truck standing at the end of the kerb lane, and a queue standing
    // beside and behind it in the other lane, its first car level with
    // the back of the truck.
    let end = world.graph.edge(two[0]).lane_end() - STOP_MARGIN;
    let truck = put(&mut world, vec![two[0], one[0]], end, 0.0);
    world
        .entities
        .query_one_mut::<&mut Motion>(truck)
        .unwrap()
        .class = VehicleClass::Truck;
    let length = VehicleClass::Truck.length();
    for at in 0..8 {
        put(
            &mut world,
            vec![two[1], one[0]],
            end - length - at as f32 * 6.5,
            0.0,
        );
    }
    while edge_of(&world, truck) == Some(two[0]) {
        assert!(world.time() < 60.0, "the truck never moved over");
        run_for(&mut world, DT);
    }
}

/// Sends one vehicle of each of `classes` down each of `routes`, each
/// as soon as there is room at its start, and steps until all have
/// arrived or `seconds` have gone by, checking as `run_for` does. Checks
/// too that no vehicle jumps: in each step each moves no further than
/// it could drive. Returns how many arrived.
fn send_through(
    world: &mut World,
    routes: &[Vec<EdgeId>],
    classes: &[VehicleClass],
    seconds: f32,
) -> usize {
    let mut waiting: Vec<(Vec<EdgeId>, VehicleClass)> = (classes.iter())
        .flat_map(|&class| routes.iter().map(move |route| (route.clone(), class)))
        .collect();
    let mut arrived = 0;
    let mut was: HashMap<Entity, Vec2> = HashMap::new();
    let most = world.graph.max_speed() * DT * 1.2 + 0.05;
    for _ in 0..(seconds / DT).round() as u32 {
        waiting.retain(|(route, class)| {
            let spawned = world.spawn_at_with(route.clone(), None, None, 0.0, *class);
            assert!(
                matches!(spawned, Ok(_) | Err(SpawnError::Blocked)),
                "{spawned:?}"
            );
            spawned == Err(SpawnError::Blocked)
        });
        arrived += run_for(world, DT).0.len();
        let mut vehicles = world.entities.query::<(Entity, &Route, &Motion)>();
        let now: HashMap<Entity, Vec2> = (vehicles.iter())
            .map(|(id, route, motion)| (id, world.place(route, motion).0))
            .collect();
        for (id, at) in &now {
            let moved = was.get(id).map_or(0.0, |before| before.distance(*at));
            assert!(
                moved <= most,
                "{id:?} jumped {moved} m at {} s",
                world.time()
            );
        }
        was = now;
        if waiting.is_empty() && world.vehicle_count() == 0 {
            break;
        }
    }
    arrived
}

/// Every class of vehicle, and a car more.
const EVERY_CLASS: [VehicleClass; 4] = [
    VehicleClass::ALL[0],
    VehicleClass::ALL[1],
    VehicleClass::ALL[2],
    VehicleClass::Car,
];

#[test]
fn traffic_drives_through_a_road_a_metre_or_two_long() {
    for short in [1.0, 2.0] {
        let mut graph = Graph::new();
        let nodes = [-200.0, 0.0, short, 200.0].map(|x| graph.add_node(x, 0.0));
        let lanes = Lanes::two_way(1);
        let roads: Vec<(Vec<EdgeId>, Vec<EdgeId>)> = (nodes.windows(2))
            .map(|pair| straight(&mut graph, pair[0], pair[1], lanes))
            .collect();
        let middle = graph.edge(roads[1].0[0]);
        assert!((middle.lane_end() - middle.lane_start() - short).abs() < 1e-3);
        let east: Vec<EdgeId> = roads.iter().map(|road| road.0[0]).collect();
        let west: Vec<EdgeId> = roads.iter().rev().map(|road| road.1[0]).collect();
        let mut world = World::new(graph);
        let arrived = send_through(&mut world, &[east, west], &EVERY_CLASS, 300.0);
        assert_eq!(arrived, 8, "{short} m");
    }
}

#[test]
fn traffic_drives_through_the_shortest_piece_between_two_junctions() {
    // A street east, with a street from the south at the origin and one
    // to the north 12 m on: two junctions of streets that meet square
    // on, with 1 m of plain lane between them.
    let mut graph = Graph::new();
    let lanes = Lanes::two_way(1);
    let [west, here, there, east, south, north] = [
        (-200.0, 0.0),
        (0.0, 0.0),
        (12.0, 0.0),
        (200.0, 0.0),
        (0.0, 200.0),
        (12.0, -200.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let w = straight(&mut graph, west, here, lanes);
    let piece = straight(&mut graph, here, there, lanes);
    let e = straight(&mut graph, there, east, lanes);
    let s = straight(&mut graph, south, here, lanes);
    let n = straight(&mut graph, there, north, lanes);
    let segment = graph.edge(piece.0[0]).segment;
    assert!(
        graph.needs(segment) <= 12.0 + 1e-3,
        "{}",
        graph.needs(segment)
    );
    // Each junction takes no more than its share of the piece.
    let lane = graph.edge(piece.0[0]);
    let plain = lane.lane_end() - lane.lane_start();
    assert!((1.0..1.5).contains(&plain), "{plain}");

    let routes = [
        vec![w.0[0], piece.0[0], e.0[0]],
        vec![s.0[0], piece.0[0], n.0[0]],
        vec![n.1[0], piece.1[0], w.1[0]],
        vec![e.1[0], piece.1[0], s.1[0]],
        vec![s.0[0], piece.0[0], e.0[0]],
    ];
    let mut world = World::new(graph);
    let arrived = send_through(&mut world, &routes, &EVERY_CLASS, 600.0);
    assert_eq!(arrived, routes.len() * EVERY_CLASS.len());
}

#[test]
fn drivers_find_another_way_when_their_turn_is_painted_out() {
    let (graph, arms) = wide_crossroads();
    let (north, west) = (&arms[3], &arms[2]);
    let mut world = World::new(graph);
    let left = world.spawn(vec![west.0[0], north.1[0]]).unwrap();
    // No more left turns from the west.
    world.set_arrows(west.0[0], Some(Arrows::AHEAD | Arrows::RIGHT));
    world.set_arrows(west.0[1], Some(Arrows::AHEAD));
    let turned_into = first_turns(&mut world, 300.0);
    assert_eq!(world.vehicle_count(), 0);
    assert_ne!(turned_into[&left], north.1[0]);
}
