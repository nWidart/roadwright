use super::*;

#[test]
fn a_wide_road_ending_on_a_street_is_drawn_inside_the_street_at_the_junction() {
    // A street west to east through the origin, and a boulevard, three
    // lanes each way, from the origin south.
    let mut graph = sim::graph::Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    for (x, y) in [(-100.0, 0.0), (100.0, 0.0)] {
        let end = graph.add_node(x, y);
        graph.add_road(end, middle, 10.0);
    }
    let south = graph.add_node(0.0, 100.0);
    let curve = sim::curve::Bezier::straight(Vec2::ZERO, Vec2::new(0.0, 100.0));
    graph.add_segment_with(middle, south, curve, 14.0, Lanes::two_way(3));
    let sim = Sim::with(World::new(graph), Town::new());

    let junctions = sim.junctions();
    let (mut at, mut found) = (0, false);
    while at < junctions.len() {
        let (count, radius) = (junctions[at] as usize, junctions[at + 1]);
        let points = &junctions[at + 5..at + 5 + 2 * count];
        let middle = points.chunks(2).all(|point| point[0].abs() < 50.0);
        if count > 2 && middle {
            found = true;
            // The round part is no wider than the street, and the rest
            // reaches no further north than the street's kerb.
            assert_eq!(radius, LANE_WIDTH);
            for point in points.chunks(2) {
                assert!(point[1] >= -LANE_WIDTH - 0.01, "{point:?}");
            }
        }
        at += 5 + 2 * count;
    }
    assert!(found, "{junctions:?}");
}

#[test]
fn a_dead_end_stops_square_where_the_road_was_drawn_to() {
    // A street east from the origin, and one a metre long.
    let mut graph = sim::graph::Graph::new();
    for (from, to) in [(0.0, 100.0), (200.0, 201.0)] {
        let [a, b] = [from, to].map(|x| graph.add_node(x, 0.0));
        graph.add_road(a, b, 10.0);
    }
    let sim = Sim::with(World::new(graph), Town::new());

    // Each end has no round patch, and no corner of its patch is past
    // the end.
    let junctions = sim.junctions();
    let mut at = 0;
    let mut ends = 0;
    while at < junctions.len() {
        let (count, radius, x) = (junctions[at] as usize, junctions[at + 1], junctions[at + 3]);
        assert_eq!(radius, 0.0);
        let corners = &junctions[at + 5..at + 5 + 2 * count];
        // West ends look west, east ends east.
        let outward = if x == 0.0 || x == 200.0 { -1.0 } else { 1.0 };
        for corner in corners.chunks(2) {
            assert!(
                (corner[0] - x) * outward < 0.01,
                "{corner:?} past the end at {x}"
            );
        }
        ends += 1;
        at += 5 + 2 * count;
    }
    assert_eq!(ends, 4);
}

#[test]
fn a_corner_of_two_wide_roads_is_drawn_out_to_their_kerbs() {
    // Boulevards east and south from the origin.
    let mut graph = sim::graph::Graph::new();
    let corner = graph.add_node(0.0, 0.0);
    let mut east = None;
    for end in [Vec2::new(100.0, 0.0), Vec2::new(0.0, 100.0)] {
        let node = graph.add_node(end.x, end.y);
        let curve = sim::curve::Bezier::straight(Vec2::ZERO, end);
        let segment = graph.add_segment_with(corner, node, curve, 14.0, Lanes::two_way(3));
        east.get_or_insert(segment);
    }
    let half_width = Lanes::two_way(3).half_width();
    let setback = graph.setbacks(east.unwrap()).0;
    assert!(setback > half_width, "{setback}");
    let sim = Sim::with(World::new(graph), Town::new());

    // Along the outer kerb of the east road, between the corner and
    // where its surface starts, the patch at the corner covers the road.
    let junctions = sim.junctions();
    let (count, radius) = (junctions[0] as usize, junctions[1]);
    let corners: Vec<Vec2> = junctions[5..5 + 2 * count]
        .chunks(2)
        .map(|point| Vec2::new(point[0], point[1]))
        .collect();
    // The corners go round anticlockwise, so the inside is on the left of each side.
    let inside = |point: Vec2| {
        point.length() < radius
            || corners
                .iter()
                .zip(corners.iter().cycle().skip(1))
                .all(|(&a, &b)| (b - a).perp_dot(point - a) >= 0.0)
    };
    for along in [0.5, 0.75] {
        let point = Vec2::new(along * setback, -half_width + 0.2);
        assert!(inside(point), "{point:?} in {corners:?}");
    }
}

#[test]
fn the_country_round_the_town_is_laid_out_for_drawing() {
    let sim = demo_sim();
    // Five lakes, eight mountains, a river and eight fertile meadows.
    assert_eq!(shapes(&sim.terrain(), 3, 2), 22);
    assert!(sim.trees().len() > 3 * 600);
    // The river runs under two roads of the town.
    assert_eq!(shapes(&sim.bridges(), 2, 0), 2);
}

#[test]
fn interchanges_unlock_with_motorways_and_build_as_one_purchase() {
    for shape in 0..sim::interchange::Shape::ALL.len() {
        let mut sim = Sim::game(World::new(Graph::new()), Town::new());
        assert_eq!(sim.interchange_unlocks_at(), 5);
        let build = |sim: &mut Sim| sim.interchange_build(0., 0., 12., shape, 0.3);
        assert!(!build(&mut sim));
        sim.unlock_everything();
        sim.add_budget(-sim.budget());
        sim.interchange_preview(0., 0., 12., shape, 0.3);
        assert!(sim.preview_note().contains("Costs"));
        assert!(!build(&mut sim));
        assert!(!sim.can_undo());
        sim.add_budget(20000);
        sim.interchange_preview(0., 0., 12., shape, 0.3);
        assert!(sim.preview_buildable());
        assert!(sim.preview_sidewalks().iter().all(|&s| s == 0));
        let count = shapes(&sim.preview_lines(), 1, 0);
        let cost = sim.preview_cost();
        assert!(cost > 0 && count > 10);
        assert!(build(&mut sim));
        assert!(sim.sidewalks().is_empty());
        assert_eq!(sim.budget(), 20000 - cost);
        assert_eq!(sim.world.graph().live_segments().count(), count);
        assert!(!build(&mut sim));
        assert!(sim.undo());
        assert_eq!(sim.budget(), 20000);
        assert_eq!(sim.world.graph().live_segments().count(), 0);
        assert!(sim.redo());
        let loaded = Sim::load(&sim.save()).unwrap();
        assert_eq!(loaded.world.graph().live_segments().count(), count);
        assert_eq!(loaded.raised_roads(), sim.raised_roads());
    }
}

#[test]
fn an_interchange_cannot_push_a_building_out_of_the_way() {
    let mut graph = Graph::new();
    let a = graph.add_node(-100., 162.);
    let b = graph.add_node(100., 162.);
    graph.add_road(a, b, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    sim.interchange_preview(0., 0., 10., 0, 0.);
    assert!(sim.preview_buildable());
    assert!(sim.build_place(0., 142., 3) && sim.build_end());
    sim.interchange_preview(0., 0., 10., 0, 0.);
    assert!(
        sim.preview_note().contains("building"),
        "{}",
        sim.preview_note()
    );
    assert!(!sim.interchange_conflicts().is_empty());
    assert!(!sim.interchange_build(0., 0., 10., 0, 0.));
    assert_eq!(sim.world.graph().live_segments().count(), 1);
}

#[test]
fn a_change_of_road_type_has_a_straight_seam_but_a_bend_keeps_its_corner() {
    for (y, round) in [(0., false), (100., true)] {
        let mut graph = Graph::new();
        let a = graph.add_node(-100., 0.);
        let b = graph.add_node(0., 0.);
        let c = graph.add_node(100., y);
        for (from, to, speed) in [(a, b, 120.), (b, c, 50.)] {
            let path = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, path, speed / 3.6, Lanes::one_way(2));
        }
        let patches = crate::junction_patches(&graph, b);
        assert_eq!(patches[0].1 > 0., round);
    }
}

#[test]
fn junction_tools_recheck_new_buildings_even_in_free_build() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(300., 0.);
    graph.add_road(a, b, 10.);
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    assert!(sim.turn_lanes_preview(150., 0., 6., 0).starts_with("1\t"));
    assert!(sim.build_place(150., 15., 0) && sim.build_end());
    let saved = sim.save();
    assert!(sim.turn_lanes_preview(150., 0., 6., 0).contains("building"));
    assert!(!sim.turn_lanes_build(150., 0., 6., 0));
    assert!(sim.roundabout_preview(150., 0., 6., 0).contains("building"));
    assert!(!sim.roundabout_build(150., 0., 6., 0));
    assert_eq!(saved, sim.save());
}

#[test]
fn standalone_diamond_marks_only_blocked_ends_and_rechecks_after_rotation() {
    for water in [true, false] {
        let mut graph = Graph::new();
        if water {
            graph.terrain_mut().rivers.push(sim::terrain::River {
                line: vec![Vec2::new(215., -40.), Vec2::new(215., 40.)],
                width: 20.,
            });
        } else {
            let a = graph.add_node(215., -40.);
            let b = graph.add_node(215., 40.);
            graph.add_road(a, b, 10.);
        }
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.unlock_everything();
        sim.set_free_build(true);
        let before = sim.world.graph().live_segments().count();
        sim.interchange_preview(0., 0., 10., 0, 0.);
        assert!(!sim.preview_buildable());
        assert!(
            sim.preview_note()
                .contains(if water { "water" } else { "2 m" })
        );
        let hits = sim.interchange_conflicts();
        assert_eq!(hits.len(), 6);
        for hit in hits.as_chunks::<3>().0 {
            assert!((200.0..230.0).contains(&hit[0]));
            assert!(hit[1].abs() < 12.);
        }
        assert!(!sim.interchange_build(0., 0., 10., 0, 0.));
        let turn = std::f32::consts::FRAC_PI_2;
        sim.interchange_preview(0., 0., 10., 0, turn);
        assert!(sim.preview_buildable());
        assert!(sim.interchange_conflicts().is_empty());
        assert!(sim.interchange_build(0., 0., 10., 0, turn));
        assert!(sim.undo());
        assert_eq!(sim.world.graph().live_segments().count(), before);
    }
}

#[test]
fn a_lane_comes_off_a_road_at_a_junction_whose_lights_came_down_again() {
    let (graph, middle, _) = super::wide_crossroads();
    let mut sim = Sim::with(World::new(graph), Town::new());
    sim.unlock_everything();
    // The outer lane on one side of the road to the east.
    let tap = Vec2::new(100.0, 1.5 * LANE_WIDTH);
    let check = "Check signs, lights and lane rules at both ends first.";
    sim.set_lights(middle.0, true);
    let refused = sim.remove_kerb_lane(tap.x, tap.y, 2.0, false);
    assert_eq!(refused.err().as_deref(), Some(check));
    sim.set_lights(middle.0, false);
    let allowed = sim.remove_kerb_lane(tap.x, tap.y, 2.0, false);
    assert!(allowed.is_ok(), "{allowed:?}");
}

#[test]
fn a_turn_the_rule_leaves_out_is_listed_and_the_player_can_join_it() {
    // A street west to east through the origin, and a road that leaves it
    // 25 degrees from its west half.
    let mut graph = sim::graph::Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let angle = 25.0f32.to_radians();
    for (x, y) in [
        (-200.0, 0.0),
        (200.0, 0.0),
        (-200.0 * angle.cos(), -200.0 * angle.sin()),
    ] {
        let end = graph.add_node(x, y);
        graph.add_road(end, middle, 10.0);
    }
    let mut sim = Sim::with(World::new(graph), Town::new());
    let node = middle.0;
    let cut = sim.junction_cut_off(node);
    // Two turns, each as the lane in, the lane out and the angle.
    assert_eq!(cut.len(), 6, "{cut:?}");
    assert!((cut[2] - 25.0).abs() < 1.0);
    // Joining the lanes by hand allows the turn, and what is chosen stands.
    let (entry, exit) = (cut[0] as u32, cut[1] as u32);
    assert!(sim.junction_connect(entry, exit, true));
    assert_eq!(sim.junction_cut_off(node), Vec::<f32>::new());
    assert!(!sim.junction_is_default(node));
    assert!(sim.junction_cut_off(u32::MAX).is_empty());
}
