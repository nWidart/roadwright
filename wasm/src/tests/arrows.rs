use super::*;

fn road(graph: &mut Graph, a: NodeId, b: NodeId, lanes: u8, limit: f32) -> SegmentId {
    let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
    graph.add_segment_with(a, b, curve, limit / 3.6, Lanes::one_way(lanes))
}

fn paint(graph: Graph) -> Vec<Vec<f32>> {
    let sim = Sim::with(World::new(graph), Town::new());
    sim.turn_arrows()
        .chunks_exact(sim.floats_per_lane())
        .filter(|s| s[8] < 0.)
        .map(|s| s.to_vec())
        .collect()
}

#[test]
fn three_lanes_carry_on_and_two_peel_right_before_a_shallow_exit() {
    let mut graph = Graph::new();
    let [a, b, c, d, e] = [(-200., 0.), (-20., 0.), (0., 0.), (200., 0.), (200., 49.)]
        .map(|(x, y)| graph.add_node_at_level(x, y, 1));
    road(&mut graph, a, b, 5, 120.);
    road(&mut graph, b, c, 5, 120.);
    road(&mut graph, c, d, 3, 120.);
    road(&mut graph, c, e, 2, 90.);
    let signs = paint(graph);
    assert_eq!(signs.len(), 5);
    for (lane, s) in signs.iter().enumerate() {
        assert!((-100. ..=-50.).contains(&s[1]), "{s:?}");
        assert_eq!(s[5], if lane < 2 { 16. } else { 2. });
        assert_eq!(s[7], 1.);
    }
}

#[test]
fn a_shared_exit_follows_the_players_connections() {
    let mut graph = Graph::new();
    let [a, b, c, d] =
        [(-200., 0.), (0., 0.), (200., 0.), (200., -49.)].map(|(x, y)| graph.add_node(x, y));
    let entry = road(&mut graph, a, b, 2, 120.);
    let through = road(&mut graph, b, c, 2, 120.);
    let exit = road(&mut graph, b, d, 1, 90.);
    let from = &graph.segment(entry).forward;
    let ahead = &graph.segment(through).forward;
    graph.set_connections(
        b,
        Some(vec![
            (from[0], ahead[0]),
            (from[1], ahead[1]),
            (from[1], graph.segment(exit).forward[0]),
        ]),
    );
    let signs = paint(graph);
    assert_eq!(signs.iter().map(|s| s[5]).collect::<Vec<_>>(), [2., 10.]);
}

#[test]
fn only_the_ending_lane_gets_a_merge_arrow() {
    for (ending, arrow) in [(0, 32.), (2, 64.)] {
        let mut graph = Graph::new();
        let [a, b, c] = [-200., 0., 200.].map(|x| graph.add_node(x, 0.));
        let entry = road(&mut graph, a, b, 3, 120.);
        let through = road(&mut graph, b, c, 2, 120.);
        let lanes = &graph.segment(entry).forward;
        let drop = lanes[ending];
        let links = lanes
            .iter()
            .copied()
            .filter(|&lane| lane != drop)
            .zip(graph.segment(through).forward.iter().copied())
            .collect();
        graph.set_connections(b, Some(links));
        let signs = paint(graph);
        assert_eq!(signs.len(), 1);
        assert_eq!((signs[0][0], signs[0][5]), (drop.0 as f32, arrow));
    }
}

#[test]
fn direction_hints_do_not_restart_at_a_join_or_a_change_of_level() {
    for (limit, lanes, rows) in [
        (30., 1, 5),
        (50., 1, 1),
        (50., 2, 5),
        (90., 2, 0),
        (120., 3, 0),
    ] {
        let mut graph = Graph::new();
        let nodes = [0., 80., 165., 330., 500.]
            .map(|x| graph.add_node_at_level(x, 0., i8::from(x >= 165.)));
        for i in [2, 0, 3, 1] {
            road(&mut graph, nodes[i], nodes[i + 1], lanes, limit);
        }
        let sim = Sim::with(World::new(graph), Town::new());
        let arrows = sim.turn_arrows();
        let (hints, paint): (Vec<_>, Vec<_>) = arrows
            .chunks_exact(sim.floats_per_lane())
            .partition(|row| row[8] >= 0.);
        assert_eq!(paint.len(), rows * lanes as usize);
        if rows == 0 {
            assert!(!hints.is_empty());
            assert!(hints.iter().all(|s| s[5] == 2. && s[6] == limit / 3.6));
        } else if rows == 1 {
            assert!((paint[0][1] - 250.).abs() < 1.);
        } else {
            for pair in paint.chunks(lanes as usize).collect::<Vec<_>>().windows(2) {
                assert!((80. ..=120.).contains(&(pair[1][0][1] - pair[0][0][1])));
            }
        }
    }
}

#[test]
fn hovering_a_short_piece_reveals_the_whole_carriageway() {
    let mut graph = Graph::new();
    let [a, b, c] = [0., 12., 205.].map(|x| graph.add_node(x, 0.));
    road(&mut graph, b, c, 2, 120.);
    road(&mut graph, a, b, 2, 120.);
    let sim = Sim::with(World::new(graph), Town::new());
    let first = sim.highway_at(5., 2.);
    assert!(first >= 0);
    assert_eq!(sim.highway_at(175., -2.), first);
    assert_eq!(sim.highway_at(175., 7.), -1);
    let arrows = sim.turn_arrows();
    assert_eq!(arrows.len(), 4 * sim.floats_per_lane());
    assert!(
        arrows
            .chunks_exact(sim.floats_per_lane())
            .all(|s| s[8] == first as f32)
    );
}

#[test]
fn a_curved_slip_road_shows_which_way_it_peels_off() {
    let (graph, _) = forks::tests::slip_road(Lanes::one_way(2), true, 1);
    let signs = paint(graph);
    let exits: Vec<_> = signs.iter().filter(|s| s[5] == 16.).collect();
    assert_eq!(exits.len(), 1);
    assert_eq!(exits[0][7], 1.);
}

#[test]
fn a_fork_with_no_main_road_points_to_both_branches() {
    let mut graph = Graph::new();
    let [a, b, c, d] =
        [(-200., 0.), (0., 0.), (200., -30.), (200., 30.)].map(|(x, y)| graph.add_node(x, y));
    road(&mut graph, a, b, 2, 120.);
    road(&mut graph, b, c, 1, 90.);
    road(&mut graph, b, d, 1, 90.);
    let signs = paint(graph);
    assert_eq!(signs.iter().map(|s| s[5]).collect::<Vec<_>>(), [16., 8.]);
}
