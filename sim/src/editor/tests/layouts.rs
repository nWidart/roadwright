use super::*;

#[test]
fn a_grid_and_a_parallel_road_of_wide_roads_need_room_for_their_width() {
    // Blocks 20 m across are room enough for streets, not for
    // boulevards three lanes each way.
    let graph = Graph::new();
    let layout = grid(&graph, point(0.0, 0.0), point(60.0, 40.0), 20.0, HELP);
    let boulevards = Lanes::two_way(3);
    assert_eq!(
        plan_layout(&graph, &layout.pieces, Lanes::default()).problem(),
        None
    );
    assert!(
        plan_layout(&graph, &layout.pieces, boulevards)
            .problem()
            .is_some()
    );
    // Blocks 40 m across are.
    let layout = grid(&graph, point(0.0, 0.0), point(120.0, 80.0), 40.0, HELP);
    assert_eq!(
        plan_layout(&graph, &layout.pieces, boulevards).problem(),
        None
    );

    // A boulevard 12 m beside a street runs on it; one 30 m off does not.
    let (graph, _) = street();
    let near = parallel(&graph, point(100.0, 5.0), 12.0).unwrap();
    assert_eq!(
        plan_layout(&graph, &near.pieces, Lanes::default()).problem(),
        None
    );
    assert!(
        plan_layout(&graph, &near.pieces, boulevards)
            .problem()
            .is_some()
    );
    let far = parallel(&graph, point(100.0, 5.0), 30.0).unwrap();
    assert_eq!(plan_layout(&graph, &far.pieces, boulevards).problem(), None);
}

#[test]
fn grid_is_laid_out_in_whole_blocks_and_undone_in_one_step() {
    let mut world = World::new(Graph::new());
    let layout = grid(
        world.graph(),
        point(0.0, 0.0),
        point(130.0, 85.0),
        40.0,
        HELP,
    );
    assert_eq!(layout.blocks, (3, 2));
    assert_eq!(layout.size, (40.0, 40.0));
    // Four lines one way and three the other, every other one drawn the
    // other way round, for one-way streets.
    assert_eq!(layout.pieces.len(), 7);
    let way = |piece: &Bezier| (piece.end() - piece.start()).normalize();
    assert!(way(&layout.pieces[0]).distance(Vec2::Y) < 1e-3);
    assert!(way(&layout.pieces[1]).distance(-Vec2::Y) < 1e-3);
    let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
    assert_eq!(planned.problem(), None);
    assert_eq!(planned.summary(), "680 m of road");

    world.edit(|graph| {
        (
            build_layout(graph, &layout.pieces, SPEED, Lanes::default()),
            (),
        )
    });
    let graph = world.graph();
    assert_eq!(graph.live_nodes().count(), 12);
    assert_eq!(graph.live_segments().count(), 17);
    let crossroads = graph
        .live_nodes()
        .filter(|&node| graph.segments_at(node).len() == 4)
        .count();
    assert_eq!(crossroads, 2);
    assert!(world.undo());
    assert_eq!(world.graph().live_segments().count(), 0);
    assert!(!world.can_undo());
    assert!(world.redo());
    assert_eq!(world.graph().live_segments().count(), 17);

    // Dragged up and to the left, the grid goes that way.
    let back = grid(
        &Graph::new(),
        point(0.0, 0.0),
        point(-50.0, -100.0),
        40.0,
        HELP,
    );
    assert_eq!(back.blocks, (1, 3));
    assert!(back.pieces.iter().all(|piece| {
        [piece.start(), piece.end()]
            .iter()
            .all(|end| end.x <= 0.0 && end.y <= 0.0)
    }));
}

#[test]
fn grid_lines_up_with_the_road_it_starts_on_and_joins_it() {
    let (graph, segment) = street();
    let mut world = World::new(graph);
    // From a place on the street, with the far corner off it.
    let layout = grid(
        world.graph(),
        point(40.0, 2.0),
        point(121.0, 79.0),
        40.0,
        HELP,
    );
    assert!(layout.corner.distance(point(40.0, 0.0)) < 1e-3);
    assert_eq!(layout.blocks, (2, 2));
    // The side along the street is the street already: three lines down
    // from it and two along.
    assert_eq!(layout.pieces.len(), 5);
    let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
    assert_eq!(planned.problem(), None);
    world.edit(|graph| {
        (
            build_layout(graph, &layout.pieces, SPEED, Lanes::default()),
            (),
        )
    });
    let graph = world.graph();
    assert!(!graph.segment_is_live(segment));
    // The street in four pieces, three lines of two and two lines of two.
    assert_eq!(graph.live_segments().count(), 14);
    let on_street = graph
        .live_nodes()
        .filter(|&node| graph.node(node).pos.y.abs() < 1e-3 && graph.segments_at(node).len() == 3)
        .count();
    assert_eq!(on_street, 3);
    assert!(world.undo());
    assert!(world.graph().segment_is_live(segment));
    assert_eq!(world.graph().live_segments().count(), 1);

    // On a slanted street the grid turns with it.
    let mut slanted = Graph::new();
    let (a, b) = (slanted.add_node(0.0, 0.0), slanted.add_node(200.0, 200.0));
    slanted.add_road(a, b, SPEED);
    let turned = grid(&slanted, point(70.0, 71.0), point(70.0, 160.0), 40.0, HELP);
    assert!(!turned.pieces.is_empty());
    for piece in &turned.pieces {
        let direction = (piece.end() - piece.start()).normalize();
        assert!(
            (direction.x.abs() - direction.y.abs()).abs() < 1e-3,
            "{direction}"
        );
    }
    assert_eq!(
        plan_layout(&slanted, &turned.pieces, Lanes::default()).problem(),
        None
    );
}

#[test]
fn grid_dragged_to_a_road_fits_its_blocks_to_it_and_joins_it() {
    let (mut graph, _) = street();
    // A lane south from 20 m below the street, 110 m along from where
    // the grid starts.
    let (north, south) = (graph.add_node(150.0, 20.0), graph.add_node(150.0, 150.0));
    graph.add_road(north, south, SPEED);
    let layout = grid(&graph, point(40.0, 1.0), point(149.0, 70.0), 50.0, HELP);
    assert_eq!(layout.blocks, (2, 1));
    assert!((layout.size.0 - 55.0).abs() < 1e-3, "{:?}", layout.size);
    let planned = plan_layout(&graph, &layout.pieces, Lanes::default());
    assert_eq!(planned.problem(), None, "{}", planned.summary());
    // The far line along the grid meets the lane square on.
    let far = planned
        .plans
        .iter()
        .find(|plan| plan.curve.start().distance(point(150.0, 70.0)) < 1e-3)
        .expect("a line from the lane");
    assert!(matches!(far.start, Anchor::Road { .. }), "{:?}", far.start);
    assert_eq!(far.leaves_at.map(f32::round), Some(90.0));
    // The line down the lane is only the bit from the street to it.
    let link = planned
        .plans
        .iter()
        .find(|plan| plan.end == Anchor::Node(north))
        .expect("a street up to the end of the lane");
    assert!((link.line.length() - 20.0).abs() < 1e-3);
}

#[test]
fn grid_that_cannot_be_built_says_why_and_builds_nothing() {
    let (graph, _) = street();
    let mut world = World::new(graph);
    // Started 3 m off the street with the pointer free: a line of the
    // grid runs right beside it.
    let tight = Options {
        reach: 1.0,
        ..NO_HELP
    };
    let layout = grid(
        world.graph(),
        point(40.0, -3.0),
        point(120.0, 75.0),
        40.0,
        tight,
    );
    let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
    assert!(planned.problem().is_some());
    assert!(planned.problem().unwrap().at().is_some());
    assert!(
        planned.summary().starts_with("Too"),
        "{}",
        planned.summary()
    );
    let edit = world.edit(|graph| {
        let edit = build_layout(graph, &layout.pieces, SPEED, Lanes::default());
        (edit.clone(), edit)
    });
    assert!(edit.is_empty());
    assert_eq!(world.graph().live_segments().count(), 1);
    assert!(!world.can_undo());

    // Over the river.
    let mut country = Graph::new();
    country.set_terrain(crate::terrain::demo());
    let wet = grid(
        &country,
        point(-260.0, 400.0),
        point(-20.0, 540.0),
        40.0,
        HELP,
    );
    let planned = plan_layout(&country, &wet.pieces, Lanes::default());
    assert!(planned.problem().is_some(), "{}", planned.summary());
}

#[test]
fn parallel_road_keeps_its_distance_on_the_side_of_the_pointer() {
    let (graph, segment) = street();
    let below = parallel(&graph, point(100.0, 25.0), 40.0).unwrap();
    assert_eq!(below.road, vec![segment]);
    let [piece] = below.pieces[..] else {
        panic!("one piece, not {:?}", below.pieces);
    };
    assert!(piece.start().distance(point(0.0, 40.0)) < 1e-3);
    assert!(piece.end().distance(point(200.0, 40.0)) < 1e-3);
    // On the other side it runs the other way, like the lane beside it.
    let above = parallel(&graph, point(100.0, -25.0), 40.0).unwrap();
    assert!(above.pieces[0].start().distance(point(200.0, -40.0)) < 1e-3);
    assert!(above.pieces[0].end().distance(point(0.0, -40.0)) < 1e-3);
    // Nothing near enough to follow.
    assert!(parallel(&graph, point(100.0, 300.0), 40.0).is_none());

    let mut world = World::new(graph);
    world.edit(|graph| {
        (
            build_layout(graph, &below.pieces, SPEED, Lanes::default()),
            (),
        )
    });
    assert_eq!(world.graph().live_segments().count(), 2);
    assert!(world.graph().segment_is_live(segment));
}

#[test]
fn parallel_road_follows_a_bend() {
    // A quarter circle of 100 m round (0, 100).
    let mut graph = Graph::new();
    let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 100.0));
    let curve = Bezier::arc_to(point(0.0, 0.0), Vec2::X, point(100.0, 100.0));
    graph.add_segment(a, b, curve, SPEED, true);
    let middle = point(0.0, 100.0);
    for (pointer, radius) in [(point(90.0, 20.0), 140.0), (point(50.0, 70.0), 60.0)] {
        let offset = parallel(&graph, pointer, 40.0).unwrap();
        let planned = plan_layout(&graph, &offset.pieces, Lanes::default());
        assert_eq!(planned.problem(), None);
        for plan in &planned.plans {
            for &on in plan.line.points() {
                let off = (on.distance(middle) - radius).abs();
                assert!(off < 0.5, "{on} is {off} m off a radius of {radius}");
            }
        }
    }
    // Too far inside the bend for a road to turn.
    let tight = parallel(&graph, point(30.0, 85.0), 96.0).unwrap();
    assert!(
        plan_layout(&graph, &tight.pieces, Lanes::default())
            .problem()
            .is_some()
    );

    // With a straight street before the bend, a road too far inside
    // the bend follows the street only, up to where the bend starts.
    let (west, street) = (graph.add_node(-200.0, 0.0), graph.segments_at(a)[0]);
    let (lane, _) = graph.add_road(west, a, SPEED);
    let before = graph.edge(lane).segment;
    let short = parallel(&graph, point(-100.0, 60.0), 120.0).unwrap();
    assert_eq!(short.road, vec![before]);
    assert!(short.pieces[0].end().distance(point(0.0, 120.0)) < 1e-3);
    assert_eq!(
        plan_layout(&graph, &short.pieces, Lanes::default()).problem(),
        None
    );
    // Outside the bend it goes all the way round.
    let round = parallel(&graph, point(-100.0, -60.0), 120.0).unwrap();
    assert_eq!(round.road, vec![before, street]);
}

#[test]
fn parallel_road_carries_on_through_a_bend_and_meets_the_street_across() {
    // A main street in two pieces, with a kink of 10 degrees in the
    // middle, and a street across its east end.
    let mut graph = Graph::new();
    let west = graph.add_node(0.0, 0.0);
    let kink = graph.add_node(100.0, 0.0);
    let east = graph.add_node(200.0, 17.6);
    graph.add_road(west, kink, SPEED);
    graph.add_road(kink, east, SPEED);
    let (north, south) = (graph.add_node(200.0, -100.0), graph.add_node(200.0, 120.0));
    graph.add_road(north, east, SPEED);
    graph.add_road(east, south, SPEED);

    let offset = parallel(&graph, point(50.0, -30.0), 40.0).unwrap();
    assert_eq!(offset.road.len(), 2);
    assert_eq!(offset.pieces.len(), 2);
    assert!(offset.pieces[0].end().distance(offset.pieces[1].start()) < 1e-3);
    let planned = plan_layout(&graph, &offset.pieces, Lanes::default());
    assert_eq!(planned.problem(), None, "{}", planned.summary());
    // On the left of the street, it runs from the street across, and
    // starts on it where that is.
    let first = &planned.plans[0];
    assert!(
        matches!(first.start, Anchor::Road { .. }),
        "{:?}",
        first.start
    );
    assert!((first.curve.start().x - 200.0).abs() < 1e-3);

    let mut world = World::new(graph);
    world.edit(|graph| {
        (
            build_layout(graph, &offset.pieces, SPEED, Lanes::default()),
            (),
        )
    });
    let graph = world.graph();
    let tee = graph
        .live_nodes()
        .find(|&node| {
            let at = graph.node(node).pos;
            (at.x - 200.0).abs() < 1e-3 && at.y < 0.0 && at.y > -50.0
        })
        .expect("a junction on the street across");
    assert_eq!(graph.segments_at(tee).len(), 3);
}
