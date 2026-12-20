use super::*;
use crate::testing::straight;

/// A two-way bend from the origin east and round to the south.
fn bend(graph: &mut Graph) -> SegmentId {
    let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(40.0, 40.0));
    let curve = Bezier::around(Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.0, 40.0));
    graph.add_segment(a, b, curve, 10.0, true)
}

#[test]
fn a_rebuilt_or_split_road_has_lanes_in_place_of_the_old_ones() {
    let mut graph = Graph::new();
    let road = bend(&mut graph);
    let (a, b) = (graph.segment(road).from, graph.segment(road).to);
    let old = graph.segment(road).clone();
    let (out, back) = (old.forward[0], old.backward[0]);
    assert!(graph.lanes_in_place_of(out).is_empty());

    // Rebuilt with two lanes each way: each old lane is by the kerb.
    graph.remove_segment(road);
    let wide = graph.add_segment_with(a, b, old.curve, 10.0, Lanes::two_way(2));
    let wide = graph.segment(wide).clone();
    assert_eq!(graph.lanes_in_place_of(out), vec![wide.forward[0]]);
    assert_eq!(graph.lanes_in_place_of(back), vec![wide.backward[0]]);
    // The outer lane of the wide road goes back to the only lane.
    graph.remove_segment(graph.edge(wide.forward[0]).segment);
    let narrow = graph.add_segment_with(a, b, old.curve, 10.0, Lanes::two_way(1));
    let narrow = graph.segment(narrow).clone();
    assert_eq!(
        graph.lanes_in_place_of(wide.forward[1]),
        vec![narrow.forward[0]]
    );

    // Split in two at a new junction half way: a lane in each piece, in
    // the order driven.
    graph.remove_segment(graph.edge(narrow.forward[0]).segment);
    let middle = old.curve.point(0.5);
    let c = graph.add_node(middle.x, middle.y);
    let first = old.curve.part(0.0, 0.5).pinned(graph.node(a).pos, middle);
    let second = old.curve.part(0.5, 1.0).pinned(middle, graph.node(b).pos);
    let first = graph.add_segment_with(a, c, first, 10.0, Lanes::two_way(1));
    let second = graph.add_segment_with(c, b, second, 10.0, Lanes::two_way(1));
    let (first, second) = (graph.segment(first).clone(), graph.segment(second).clone());
    assert_eq!(
        graph.lanes_in_place_of(out),
        vec![first.forward[0], second.forward[0]]
    );
    assert_eq!(
        graph.lanes_in_place_of(back),
        vec![second.backward[0], first.backward[0]]
    );

    // A road from one end to somewhere else is not in its place.
    graph.remove_segment(graph.edge(second.forward[0]).segment);
    let d = graph.add_node(80.0, 0.0);
    graph.add_road(c, d, 10.0);
    assert!(graph.lanes_in_place_of(out).is_empty());
}

#[test]
fn only_a_road_along_the_old_one_its_way_and_at_its_level_is_in_its_place() {
    let mut graph = Graph::new();
    let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
    let line = Bezier::straight(Vec2::ZERO, Vec2::new(100.0, 0.0));
    let old = graph.add_segment_with(a, b, line, 10.0, Lanes::two_way(1));
    let (out, back) = (
        graph.segment(old).forward[0],
        graph.segment(old).backward[0],
    );
    graph.remove_segment(old);
    let try_road = |graph: &mut Graph, from, to, curve, lanes| {
        let road = graph.add_segment_with(from, to, curve, 10.0, lanes);
        let found = (graph.lanes_in_place_of(out), graph.lanes_in_place_of(back));
        graph.remove_segment(road);
        found
    };

    // One-way the other way: nothing for the way out, the lane for the
    // way back.
    let reversed = Bezier::straight(Vec2::new(100.0, 0.0), Vec2::ZERO);
    let (found_out, found_back) = try_road(&mut graph, b, a, reversed, Lanes::one_way(1));
    assert!(found_out.is_empty());
    assert_eq!(found_back.len(), 1);

    // A two-way road made one-way: nothing for the way it lost.
    let (found_out, found_back) = try_road(&mut graph, a, b, line, Lanes::one_way(2));
    assert_eq!(found_out.len(), 1);
    assert!(found_back.is_empty());

    // An S-bend between the same ends that crosses the old line half way.
    let s_bend = Bezier([
        Vec2::ZERO,
        Vec2::new(33.0, 30.0),
        Vec2::new(66.0, -30.0),
        Vec2::new(100.0, 0.0),
    ]);
    let found = try_road(&mut graph, a, b, s_bend, Lanes::two_way(1));
    assert_eq!(found, (Vec::new(), Vec::new()));

    // Pieces that meet over the middle a level up.
    let c = graph.add_node_at_level(50.0, 0.0, 1);
    let first = Bezier::straight(Vec2::ZERO, Vec2::new(50.0, 0.0));
    let second = Bezier::straight(Vec2::new(50.0, 0.0), Vec2::new(100.0, 0.0));
    graph.add_segment_with(a, c, first, 10.0, Lanes::two_way(1));
    graph.add_segment_with(c, b, second, 10.0, Lanes::two_way(1));
    assert!(graph.lanes_in_place_of(out).is_empty());
}

#[test]
fn lanes_of_a_bend_lie_either_side_and_differ_in_length() {
    let mut graph = Graph::new();
    let segment = bend(&mut graph);
    let segment = graph.segment(segment).clone();
    let (forward, backward) = (segment.forward[0], segment.backward[0]);

    // Turning right, the lane out is the inside one.
    assert!(graph.edge(forward).length < segment.centre.length());
    assert!(graph.edge(backward).length > segment.centre.length());
    // Heading east at the start, right is south.
    let start = graph.lane_point(forward, 0.0);
    assert!(start.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
    // The lane back ends beside it, on the north side, heading west.
    let length = graph.edge(backward).length;
    let end = graph.lane_point(backward, length);
    assert!(end.distance(Vec2::new(0.0, -LANE_WIDTH / 2.0)) < 1e-3);
    assert!((graph.heading(backward, length).abs() - std::f32::consts::PI).abs() < 1e-3);
    // The inside lane is shorter than the straight line between the nodes.
    assert!(graph.least_time(segment.from, segment.to) <= graph.free_flow_time(forward));
}

#[test]
fn removed_parts_leave_the_network_and_come_back_unchanged() {
    let mut graph = Graph::new();
    let segment = bend(&mut graph);
    let (from, to) = (graph.segment(segment).from, graph.segment(segment).to);
    let forward = graph.segment(segment).forward[0];

    graph.remove_segment(segment);
    graph.remove_node(to);
    let edit = Edit {
        removed_segments: vec![segment],
        removed_nodes: vec![to],
        ..Edit::default()
    };
    assert!(!graph.edge_is_live(forward) && !graph.node_is_live(to));
    assert!(graph.out_edges(from).is_empty() && graph.segments_at(from).is_empty());
    assert_eq!(graph.live_nodes().collect::<Vec<_>>(), [from]);
    // The data is still there for whoever holds the id.
    assert_eq!(graph.edge(forward).to, to);

    graph.revert(&edit);
    assert!(graph.edge_is_live(forward) && graph.node_is_live(to));
    assert_eq!(graph.out_edges(from), [forward]);
    assert_eq!(graph.segments_at(to), [segment]);

    graph.apply(&edit);
    assert_eq!(graph.live_segments().count(), 0);
}

/// Four 100 m streets meeting at the origin. Returns the lanes in to the
/// middle and out of it, for the arms to the east, south, west and north.
fn crossroads(graph: &mut Graph) -> ([EdgeId; 4], [EdgeId; 4]) {
    let middle = graph.add_node(0.0, 0.0);
    let mut lanes = ([EdgeId(0); 4], [EdgeId(0); 4]);
    for (arm, (x, y)) in [(100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)]
        .into_iter()
        .enumerate()
    {
        let end = graph.add_node(x, y);
        (lanes.0[arm], lanes.1[arm]) = graph.add_road(end, middle, 10.0);
    }
    lanes
}

#[test]
fn a_bend_keeps_the_u_turn_as_round_as_at_a_dead_end() {
    let mut graph = Graph::new();
    let road = bend(&mut graph);
    let corner = graph.segment(road).to;
    let east = graph.add_node(140.0, 40.0);
    graph.add_road(corner, east, 10.0);

    // Cut back by the same distance, the two lanes on the bend no longer
    // face exactly opposite ways. The U-turn should be much like the one
    // at the dead end, where the lanes still line up.
    let road = graph.segment(road);
    let (a, b) = (road.forward[0], road.backward[0]);
    let turn = graph.turn(a, b).unwrap();
    let dead_end = graph.turn(b, a).unwrap();
    assert!((turn.speed - dead_end.speed).abs() < 0.2, "{}", turn.speed);
    assert!(
        (turn.length - dead_end.length).abs() < 0.1,
        "{}",
        turn.length
    );
}

#[test]
fn junction_takes_room_and_turns_join_the_lanes() {
    let mut graph = Graph::new();
    let (into, out) = crossroads(&mut graph);
    let (east, south, west, north) = (0, 1, 2, 3);

    // Each lane stops a lane and a rounded corner short of the middle,
    // and starts as far out. At the far end of the street nothing is cut.
    let setback = LANE_WIDTH + CORNER;
    assert!((graph.edge(into[west]).lane_end() - (100.0 - setback)).abs() < 1e-3);
    assert!((graph.edge(out[east]).lane_start() - setback).abs() < 1e-3);
    assert_eq!(graph.edge(into[west]).lane_start(), 0.0);
    assert_eq!(graph.edge(out[east]).lane_end(), 100.0);

    // Driving east: straight on, right to the south, left to the north.
    let turn = |exit: usize| graph.turn(into[west], out[exit]).unwrap();
    assert!((turn(east).length - 2.0 * setback).abs() < 1e-3);
    assert!(turn(east).speed.is_infinite());
    let quarter = std::f32::consts::FRAC_PI_2;
    let (tight, wide) = (setback - LANE_WIDTH / 2.0, setback + LANE_WIDTH / 2.0);
    assert!((turn(south).length - tight * quarter).abs() < 0.05);
    assert!((turn(north).length - wide * quarter).abs() < 0.05);
    assert!((turn(south).speed - comfortable_speed(tight)).abs() < 0.2);
    assert!(turn(north).speed > turn(south).speed);
    // Back the way it came is a turn too.
    assert!(graph.turn(into[west], out[west]).is_some());
    assert!(graph.turn(into[west], into[east]).is_none());

    // Half way round the left turn a vehicle is inside the junction,
    // facing north-east.
    let lane_end = graph.edge(into[west]).lane_end();
    let middle_of_turn = lane_end + turn(north).length / 2.0;
    let (point, facing) = graph.place(into[west], Some(out[north]), middle_of_turn);
    assert!(point.length() < setback, "{point}");
    assert!(
        facing.distance(Vec2::new(1.0, -1.0).normalize()) < 0.01,
        "{facing}"
    );
    // Before the end of the lane it is on the lane, facing east.
    let (point, facing) = graph.place(into[west], Some(out[north]), lane_end - 1.0);
    assert!(point.distance(Vec2::new(-setback - 1.0, LANE_WIDTH / 2.0)) < 1e-3);
    assert!(facing.distance(Vec2::X) < 1e-4);
}

#[test]
fn a_road_with_more_lanes_one_way_is_wider_on_that_side() {
    let lopsided = Lanes::two_way(2).with_lane_by_kerb(true);
    assert_eq!(lopsided.kerbs(), (3.0 * LANE_WIDTH, 2.0 * LANE_WIDTH));
    assert_eq!(lopsided.half_width(), 3.0 * LANE_WIDTH);
    assert_eq!(
        Lanes::two_way(2).kerbs(),
        (2.0 * LANE_WIDTH, 2.0 * LANE_WIDTH)
    );
    // A one-way road with one lane is as wide as a street, with its lane
    // on the right; with more it has them either side of its middle.
    assert_eq!(Lanes::one_way(1).kerbs(), (LANE_WIDTH, LANE_WIDTH));
    assert_eq!(Lanes::one_way(2).kerbs(), (LANE_WIDTH, LANE_WIDTH));
    assert_eq!(Lanes::one_way(1).shift(), 0.0);
    // The surface of a lopsided road lies half a lane to the wide side.
    assert_eq!(lopsided.shift(), LANE_WIDTH / 2.0);
}

#[test]
fn a_road_that_peels_off_beside_one_that_carries_on_is_cut_back_to_where_they_come_apart() {
    // A long road east, and a one-way road that leaves it heading east
    // too and bends off to the south.
    let mut graph = Graph::new();
    let [west, fork, east, south] =
        [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (120.0, 50.0)].map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, west, fork, Lanes::two_way(2));
    let (lanes, _) = straight(&mut graph, fork, east, Lanes::two_way(2));
    let on = graph.edge(lanes[0]).segment;
    let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(120.0, 50.0));
    let ramp = graph.add_segment_with(fork, south, curve, 14.0, Lanes::one_way(1));

    // The road that carries straight on is not cut back, so the
    // junction does not eat into it. The ramp that peels off is cut back
    // to where their kerbs part, not to most of its length.
    let (on_setback, ramp_setback) = (graph.setbacks(on).0, graph.setbacks(ramp).0);
    assert!(on_setback < 1.0, "{on_setback}");
    assert!(ramp_setback < 80.0, "{ramp_setback}");
    let road = graph.segment(ramp);
    let parted = road.centre.point_at(ramp_setback);
    let apart = graph.segment(on).centre.nearest(parted).1;
    assert!(apart > 2.0 * LANE_WIDTH + LANE_WIDTH - 0.5, "{apart}");
}

/// Asserts that every lane at `node` that runs on into a lane which
/// lies to one side of it has room to move across: `TAPER` metres from
/// each road for each metre.
fn assert_lanes_have_room_to_move_across(graph: &Graph, node: NodeId) {
    for &entry in graph.in_edges(node) {
        let lane = graph.edge(entry);
        let heading = lane.path.end_direction();
        let end = lane.path.point_at(lane.lane_end());
        for turn in graph.turns(entry) {
            let exit = graph.edge(turn.exit);
            if !runs_on(heading, exit.path.start_direction()) {
                continue;
            }
            let start = exit.path.point_at(exit.lane_start());
            let across = (start - end).dot(heading.perp()).abs();
            assert!(
                turn.length >= 2.0 * TAPER * across - 0.1,
                "{entry:?} to {:?}: {across} m across in {} m",
                turn.exit,
                turn.length
            );
        }
    }
}

#[test]
fn lanes_that_move_across_where_a_slip_road_joins_have_room_for_it() {
    // Two lanes east, joined from the right by a slip road to make
    // three: the lanes of a one-way road lie either side of its middle,
    // so the two move half a lane to the left.
    let mut graph = Graph::new();
    let [start, slip, join, end] = [(-300.0, 0.0), (-300.0, 60.0), (0.0, 0.0), (300.0, 0.0)]
        .map(|(x, y)| graph.add_node(x, y));
    let main = straight(&mut graph, start, join, Lanes::one_way(2)).0;
    straight(&mut graph, slip, join, Lanes::one_way(1));
    let three = straight(&mut graph, join, end, Lanes::one_way(3)).0;
    assert!(graph.turn(main[0], three[1]).is_some());
    assert_lanes_have_room_to_move_across(&graph, join);
}

#[test]
fn lanes_that_move_across_where_a_road_splits_have_room_for_it() {
    // Two lanes east split into one lane straight on and one that bears
    // right. The lane on the left runs on into a lane to the right of
    // the middle of its road, a whole lane across.
    let mut graph = Graph::new();
    let [start, fork, left, right] =
        [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (300.0, 60.0)].map(|(x, y)| graph.add_node(x, y));
    let trunk = straight(&mut graph, start, fork, Lanes::one_way(2)).0;
    let on = straight(&mut graph, fork, left, Lanes::one_way(1)).0;
    straight(&mut graph, fork, right, Lanes::one_way(1));
    assert!(graph.turn(trunk[1], on[0]).is_some());
    assert_lanes_have_room_to_move_across(&graph, fork);
}

#[test]
fn roads_that_split_are_each_cut_back_to_where_their_kerbs_part() {
    // Three lanes east split into two lanes bearing left and one
    // bearing right.
    let mut graph = Graph::new();
    let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -30.0), (200.0, 30.0)]
        .map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, start, fork, Lanes::one_way(3));
    let two = straight(&mut graph, fork, left, Lanes::one_way(2)).0;
    let one = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
    let [two, one] = [two[0], one[0]].map(|lane| graph.edge(lane).segment);
    let kerb_to_kerb = Lanes::one_way(2).half_width() + Lanes::one_way(1).half_width();
    for (road, other) in [(two, one), (one, two)] {
        // Not most of the road, and not less than it takes to come
        // clear of the other.
        let setback = graph.setbacks(road).0;
        let most = MOST_OF_LANE * graph.segment(road).centre.length();
        assert!(setback < most - 1.0, "{setback}");
        let parted = graph.segment(road).centre.point_at(setback);
        let apart = graph.segment(other).centre.nearest(parted).1;
        assert!(apart > kerb_to_kerb - 0.5, "{apart}");
    }
}

#[test]
fn a_road_that_changes_width_at_a_side_street_has_room_for_its_kerb_to_move_across() {
    // One lane each way from the west runs on into three each way to
    // the east, where a street joins from the south.
    let mut graph = Graph::new();
    let [middle, west, east, south] =
        [(0.0, 0.0), (-200.0, 0.0), (200.0, 0.0), (0.0, 200.0)].map(|(x, y)| graph.add_node(x, y));
    let narrow = straight(&mut graph, west, middle, Lanes::two_way(1)).0;
    let wide = straight(&mut graph, middle, east, Lanes::two_way(3)).0;
    let side = straight(&mut graph, south, middle, Lanes::two_way(1)).0;
    let [narrow, wide, side] = [narrow[0], wide[0], side[0]].map(|lane| graph.edge(lane));
    // The kerb moves two lanes across, and each road gives `TAPER`
    // metres for each metre of that. The street is cut back to the
    // kerb of the wide road and the rounded corner.
    let taper = TAPER * 2.0 * LANE_WIDTH;
    assert!(
        (narrow.end_trim - taper).abs() < 1e-3,
        "{}",
        narrow.end_trim
    );
    assert!(
        (wide.start_trim - taper).abs() < 1e-3,
        "{}",
        wide.start_trim
    );
    let corner = 3.0 * LANE_WIDTH + CORNER;
    assert!((side.end_trim - corner).abs() < 1e-3, "{}", side.end_trim);
}

#[test]
fn a_road_carries_on_round_its_bend_past_a_road_that_leaves_beside_it() {
    // A road that bends to the north, cut in two half way, and a road
    // that leaves it there along it and bends less, to the south.
    let mut graph = Graph::new();
    let [a, c] = [(0.0, 0.0), (100.0, -100.0)].map(|(x, y)| graph.add_node(x, y));
    let bend = Bezier::around(Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(100.0, -100.0));
    let (first, second) = bend.split(0.5);
    let b = graph.add_node(second.start().x, second.start().y);
    let side = graph.add_node(second.start().x + 150.0, second.start().y);
    let before = graph.add_segment_with(a, b, first, 14.0, Lanes::two_way(1));
    // Built first, so that it has the lower number.
    let leaves = Bezier::arc_to(second.start(), second.direction(0.0), graph.node(side).pos);
    let ramp = graph.add_segment_with(b, side, leaves, 14.0, Lanes::one_way(1));
    let after = graph.add_segment_with(b, c, second, 14.0, Lanes::two_way(1));
    assert_eq!(graph.carries_on(b, before), Some(after));
    assert_eq!(graph.carries_on(b, after), Some(before));
    assert_eq!(graph.carries_on(b, ramp), None);
}

/// A road from the west to a node at the origin, and a road on from
/// there for each of `ways`: how many degrees to the right of east it
/// heads. Returns the node, the first road and the roads on.
fn road_that_splits(ways: &[f32]) -> (Graph, NodeId, SegmentId, Vec<SegmentId>) {
    let mut graph = Graph::new();
    let (west, middle) = (graph.add_node(-100.0, 0.0), graph.add_node(0.0, 0.0));
    let line = Bezier::straight(Vec2::new(-100.0, 0.0), Vec2::ZERO);
    let trunk = graph.add_segment_with(west, middle, line, 14.0, Lanes::two_way(1));
    let branches = ways
        .iter()
        .map(|way| {
            let end = 100.0 * Vec2::from_angle(way.to_radians());
            let node = graph.add_node(end.x, end.y);
            let line = Bezier::straight(Vec2::ZERO, end);
            graph.add_segment_with(middle, node, line, 14.0, Lanes::two_way(1))
        })
        .collect();
    (graph, middle, trunk, branches)
}

#[test]
fn a_road_carries_on_into_a_road_no_more_than_30_degrees_off_its_line() {
    for (way, carries) in [(29.0, true), (-29.0, true), (31.0, false), (-31.0, false)] {
        let (graph, node, trunk, branches) = road_that_splits(&[way]);
        let branch = branches[0];
        assert_eq!(
            graph.carries_on(node, trunk),
            carries.then_some(branch),
            "{way}"
        );
        assert_eq!(
            graph.carries_on(node, branch),
            carries.then_some(trunk),
            "{way}"
        );
    }
}

#[test]
fn a_road_that_splits_carries_on_into_the_road_nearer_its_line_or_into_neither() {
    // Whichever of the two was built first.
    for ways in [[15.0, -25.0], [-25.0, 15.0]] {
        let (graph, node, trunk, branches) = road_that_splits(&ways);
        let nearer = branches[ways.iter().position(|&way| way == 15.0).unwrap()];
        assert_eq!(graph.carries_on(node, trunk), Some(nearer), "{ways:?}");
        assert_eq!(graph.carries_on(node, nearer), Some(trunk), "{ways:?}");
    }
    // Two roads as near its line as each other: neither is the road
    // on, so a lane beside a slip road stops there.
    for ways in [[20.0, -20.0], [-20.0, 20.0]] {
        let (graph, node, trunk, branches) = road_that_splits(&ways);
        assert_eq!(graph.carries_on(node, trunk), None, "{ways:?}");
        for branch in branches {
            assert_eq!(graph.carries_on(node, branch), None, "{ways:?}");
        }
    }
}

#[test]
fn a_road_carries_on_round_its_bend_into_a_short_piece_past_a_road_that_bends_beside_it() {
    // A bend of 60 m radius to the right, cut 12 m before its end, and
    // a road that leaves it there and bends the same way, a little
    // more tightly.
    let on_bend =
        |radius: f32, angle: f32| Vec2::new(radius * angle.sin(), radius * (1.0 - angle.cos()));
    let mut graph = Graph::new();
    let [a, b, c, side] = [
        on_bend(60.0, -0.8),
        Vec2::ZERO,
        on_bend(60.0, 12.0 / 60.0),
        on_bend(56.0, 0.6),
    ]
    .map(|at| graph.add_node(at.x, at.y));
    let pos = |graph: &Graph, node: NodeId| graph.node(node).pos;
    let first = Bezier::arc_to(Vec2::ZERO, -Vec2::X, pos(&graph, a)).reversed();
    let second = Bezier::arc_to(Vec2::ZERO, Vec2::X, pos(&graph, c));
    let leaves = Bezier::arc_to(Vec2::ZERO, Vec2::X, pos(&graph, side));
    let before = graph.add_segment_with(a, b, first, 14.0, Lanes::one_way(2));
    let after = graph.add_segment_with(b, c, second, 14.0, Lanes::one_way(2));
    let ramp = graph.add_segment_with(b, side, leaves, 14.0, Lanes::one_way(1));
    assert_eq!(graph.carries_on(b, before), Some(after));
    assert_eq!(graph.carries_on(b, after), Some(before));
    assert_eq!(graph.carries_on(b, ramp), None);
}

/// Builds a road with `lanes`.
fn build_road_with(lanes: Lanes) {
    let mut graph = Graph::new();
    let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
    let line = Bezier::straight(Vec2::ZERO, Vec2::new(100.0, 0.0));
    graph.add_segment_with(a, b, line, 14.0, lanes);
}

#[test]
#[should_panic(expected = "a road cannot have")]
fn a_two_way_road_cannot_have_lanes_added_by_its_kerb() {
    build_road_with(Lanes {
        added: 1,
        bus: [false; 2],
        ..Lanes::two_way(2)
    });
}

#[test]
#[should_panic(expected = "a road cannot have")]
fn a_one_way_road_cannot_have_only_lanes_added_by_its_kerb() {
    build_road_with(Lanes {
        added: 2,
        bus: [false; 2],
        ..Lanes::one_way(2)
    });
}

#[test]
fn lanes_added_by_the_kerb_of_a_one_way_road_lie_outside_the_kerb_it_had() {
    for own in 1..=3 {
        let road = Lanes::one_way(own);
        let wider = road.with_lane_by_kerb(true);
        assert_eq!((wider.forward, wider.added), (own + 1, 1));
        // The lanes that were there stay where they were, and the new
        // one lies a lane further out than the one by the kerb.
        for lane in 0..own {
            assert_eq!(wider.offset(true, lane + 1), road.offset(true, lane));
        }
        assert_eq!(wider.offset(true, 0), road.offset(true, 0) + LANE_WIDTH);
        let ((right, left), (was_right, was_left)) = (wider.kerbs(), road.kerbs());
        assert_eq!((right, left), (was_right + LANE_WIDTH, was_left));
    }
    // A two-way road is only wider on that side.
    let wider = Lanes::two_way(2).with_lane_by_kerb(false);
    assert_eq!((wider.forward, wider.backward, wider.added), (2, 3, 0));
    assert_eq!(wider.offset(false, 0), 2.5 * LANE_WIDTH);
}

#[test]
fn the_surface_of_a_road_wider_on_one_side_keeps_to_that_side_round_a_bend() {
    // Three lanes out and two back, round a bend to the left. The
    // junction at each end takes 10 m of the road.
    let mut graph = Graph::new();
    let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(80.0, -80.0));
    let curve = Bezier::around(Vec2::ZERO, Vec2::new(80.0, 0.0), Vec2::new(80.0, -80.0));
    let lanes = Lanes::two_way(2).with_lane_by_kerb(true);
    let road = graph.add_segment_with(a, b, curve, 14.0, lanes);
    let road = graph.segment(road);
    // The middle of the surface lies half a lane to the right of the
    // middle of the road all along, on the outside of the bend.
    let surface = road.surface();
    for &point in surface.points() {
        let (along, apart) = road.centre.nearest(point);
        assert!((apart - LANE_WIDTH / 2.0).abs() < 0.05, "{apart}");
        let right = road.centre.direction_at(along).perp();
        assert!((point - road.centre.point_at(along)).dot(right) > 0.0);
    }
    assert!(surface.length() > road.centre.length() + 2.0);

    // Cut where the junctions end, it ends level with those places on
    // the middle of the road, not short of them.
    let length = road.centre.length();
    let (from, to) = (10.0, length - 10.0);
    let cut = road.surface_between(from, to);
    for (end, along) in [(cut[0], from), (cut[cut.len() - 1], to)] {
        let level =
            road.centre.point_at(along) + road.centre.direction_at(along).perp() * LANE_WIDTH / 2.0;
        assert!(end.distance(level) < 0.1, "{}", end.distance(level));
    }
}

#[test]
fn junction_is_reshaped_when_a_road_goes() {
    let mut graph = Graph::new();
    let (into, out) = crossroads(&mut graph);
    let (east, south, west, north) = (0, 1, 2, 3);
    for arm in [south, north] {
        graph.remove_segment(graph.edge(into[arm]).segment);
    }
    // What is left is one straight street: nothing to cut, nothing to turn.
    assert!((graph.edge(into[west]).lane_end() - 100.0).abs() < 1e-3);
    assert!(graph.edge(out[east]).lane_start() < 1e-3);
    assert!(graph.turn(into[west], out[east]).unwrap().length < 1e-3);
    assert!(graph.turn(into[west], out[south]).is_none());
    let (point, _) = graph.place(into[west], Some(out[east]), 100.0);
    assert!(point.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
}

#[test]
fn sharp_bends_are_marked_with_the_speed_to_take_them_at() {
    // The same 40 m radius bend as a fast road and as a slow street.
    let mut graph = Graph::new();
    let mut bend_at = |y: f32, speed_limit: f32| {
        let (a, b) = (graph.add_node(0.0, y), graph.add_node(40.0, y + 40.0));
        let curve = Bezier::around(
            Vec2::new(0.0, y),
            Vec2::new(40.0, y),
            Vec2::new(40.0, y + 40.0),
        );
        let segment = graph.add_segment(a, b, curve, speed_limit, true);
        let segment = graph.segment(segment);
        let slowest = |edge: EdgeId| {
            let bends = &graph.edge(edge).bends;
            bends
                .iter()
                .map(|bend| bend.speed)
                .fold(f32::INFINITY, f32::min)
        };
        (slowest(segment.forward[0]), slowest(segment.backward[0]))
    };

    // The inside lane is tighter, so slower.
    let (inside, outside) = bend_at(0.0, 20.0);
    let expected = comfortable_speed(40.0 - LANE_WIDTH / 2.0);
    assert!((inside - expected).abs() < 0.3, "{inside} m/s");
    assert!(outside > inside && outside < 20.0);
    // At a limit below what the bend allows there is nothing to mark.
    assert_eq!(bend_at(100.0, 8.0), (f32::INFINITY, f32::INFINITY));
    // Nor on a straight street.
    let (a, b) = (graph.add_node(0.0, 300.0), graph.add_node(90.0, 300.0));
    let straight = graph.add_road(a, b, 30.0).0;
    assert!(graph.edge(straight).bends.is_empty());
}

#[test]
#[should_panic(expected = "a road still ends at")]
fn node_with_a_road_cannot_be_removed() {
    let mut graph = Graph::new();
    let segment = bend(&mut graph);
    graph.remove_node(graph.segment(segment).from);
}

#[test]
fn replacing_a_road_updates_the_rules_at_both_ends() {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(200., 0.);
    for road in ["Street", "Motorway", "Country road"] {
        let kind = catalogue::road_named(road);
        let id = graph.add_segment_with(
            a,
            b,
            Bezier::straight(graph.node(a).pos, graph.node(b).pos),
            kind.speed as f32 / 3.6,
            kind.lanes,
        );
        for lane in graph.segment(id).edges() {
            assert_eq!(graph.area_of(lane), kind.area);
        }
        for node in [a, b] {
            assert_eq!(graph.motorway_at(node), kind.area == Area::Motorway);
        }
        graph.remove_segment(id);
        assert!(!graph.motorway_at(a) && !graph.motorway_at(b));
    }
}

#[test]
fn a_wide_corner_does_not_make_drivers_crawl_for_half_a_minute() {
    let mut g = Graph::new();
    let west = g.add_node(-68., 40.);
    let at = g.add_node(197., 61.);
    let east = g.add_node(386., 94.);
    let north = g.add_node(160., -280.);
    g.add_segment(
        west,
        at,
        Bezier::around(g.node(west).pos, Vec2::new(56., -61.), g.node(at).pos),
        30. / 3.6,
        true,
    );
    let avenue = g.add_segment_with(
        at,
        east,
        Bezier::straight(g.node(at).pos, g.node(east).pos),
        50. / 3.6,
        Lanes::two_way(2),
    );
    g.add_segment_with(
        north,
        at,
        Bezier::straight(g.node(north).pos, g.node(at).pos),
        70. / 3.6,
        Lanes::two_way(3),
    );
    for &lane in &g.segment(avenue).backward {
        for turn in g.turns(lane) {
            assert!(
                turn.length / turn.speed < 15.,
                "{} m at {} m/s",
                turn.length,
                turn.speed
            );
        }
    }
}

#[test]
fn saved_arrows_that_no_longer_fit_a_slip_road_give_way_to_the_rule() {
    // Arrows painted on the lane west past a slip road that leaves to the
    // south-east, when it was a way the lane offered: left into it, and
    // ahead. Saved and loaded, they no longer fit, and the lane goes as
    // the rule says.
    let mut graph = Graph::new();
    let [west, middle, east, far] = [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (100.0, 100.0)]
        .map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, west, middle, Lanes::two_way(1));
    let (_, into) = straight(&mut graph, middle, east, Lanes::two_way(1));
    straight(&mut graph, middle, far, Lanes::one_way(1));
    let lane = into[0];
    let rule = crate::testing::exits(&graph, lane);
    let painted = Arrows::LEFT | Arrows::AHEAD;
    graph.arrows.insert(lane, (painted, painted));
    let mut bytes = Vec::new();
    crate::save::Saved::write(&graph, &mut bytes);
    let graph =
        <Graph as crate::save::Saved>::read(&mut crate::save::Reader::current(&bytes)).unwrap();
    assert_eq!(graph.arrows_set(lane), None);
    assert_eq!(crate::testing::exits(&graph, lane), rule);
}

#[test]
fn reshaping_a_slip_road_shapes_again_where_the_lane_beside_it_starts() {
    // Whether drivers turn round where the lane starts depends on the slip
    // road, so a reshape must work that node out again, and say so, for
    // the check that the lanes through it stay joined as they were.
    let (mut graph, fork) = crate::testing::slip_road(Lanes::two_way(1), true);
    let roads = graph.segments_at(fork);
    let slip = *roads
        .iter()
        .find(|&&road| graph.segment(road).backward.is_empty())
        .unwrap();
    let wider = *roads
        .iter()
        .find(|&&road| graph.segment(road).forward.len() == 2)
        .unwrap();
    let start = graph.segment(wider).from;
    let mut curve = graph.segment(slip).curve;
    curve.0[2] += Vec2::new(0.0, 10.0);
    let shaped = graph.reshape(&[(slip, curve)], None);
    assert!(shaped.contains(&start), "{shaped:?}");
}

#[test]
fn a_crossover_takes_only_the_room_where_its_roads_lie_across_each_other() {
    for (degrees, lanes) in [(44.0, 1), (30.0, 1), (50.0, 2)] {
        let lanes = Lanes::one_way(lanes);
        let (graph, node, _) = crate::testing::crossover(degrees, lanes);
        // Each road reaches as far as its far kerb crosses the near kerb
        // of the other, and no further.
        let half_angle = (degrees / 2.0_f32).to_radians();
        let across = lanes.half_width() / libm::tanf(half_angle);
        for road in graph.segments_at(node) {
            let (start, end) = graph.setbacks(road);
            let setback = start.max(end);
            assert!(
                (setback - across).abs() < 0.01,
                "{degrees}°: {setback}, not {across}"
            );
        }
    }
    // Only a crossover takes so little room, and every crossover does.
    for degrees in (10..=90).step_by(5).map(|d| d as f32) {
        let lanes = Lanes::one_way(1);
        let (graph, node, _) = crate::testing::crossover(degrees, lanes);
        let across = lanes.half_width() / libm::tanf((degrees / 2.0).to_radians());
        let road = graph.segments_at(node)[0];
        let (start, end) = graph.setbacks(road);
        let compact = (start.max(end) - across).abs() < 0.01;
        assert_eq!(
            compact,
            crate::junction::is_crossover(&graph, node),
            "{degrees}°"
        );
    }
    // One-way streets that cross square on are no crossover: their
    // corners are rounded as at any junction.
    let (graph, middle, _) = crate::testing::crossover(90.0, Lanes::one_way(1));
    let road = graph.segments_at(middle)[0];
    let (start, end) = graph.setbacks(road);
    assert!(start.max(end) > square_room(LANE_WIDTH) - 0.01);
}
