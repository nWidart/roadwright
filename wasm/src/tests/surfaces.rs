use super::*;

#[test]
fn a_solid_line_parts_lanes_with_different_arrows_before_a_junction() {
    // Art. 72.2 and 77.1: by the rule, the kerb lane into a crossroads
    // goes on or turns right and the other goes on or turns left. The
    // line between them is dashed, then solid over the last stretch.
    // Between the lanes out, to a dead end, it is dashed to the end.
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let arms = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)].map(|(x, y)| {
        let end = graph.add_node(x, y);
        let curve = Bezier::straight(graph.node(end).pos, Vec2::ZERO);
        graph.add_segment_with(end, middle, curve, 14.0, Lanes::two_way(2))
    });
    let world = World::new(graph);
    let mut lines: Vec<(f32, f32)> = Vec::new();
    road_markings(&world, arms[2], &mut |kind, points: &[Vec2]| {
        if kind == MARKING_LANE || kind == MARKING_SOLID {
            lines.push((kind, points[0].distance(points[points.len() - 1])));
        }
    });
    let painted: Vec<f32> = lines.iter().map(|&(kind, _)| kind).collect();
    assert_eq!(painted, [MARKING_LANE, MARKING_SOLID, MARKING_LANE]);
    assert!((lines[1].1 - lanes::SOLID_LINE).abs() < 0.1, "{lines:?}");
}

#[test]
fn no_stop_line_is_painted_where_a_road_only_gains_or_loses_a_lane() {
    // Two lanes each way, a third east for 60 m, then two again, and a
    // street off to the south at the end of the third lane.
    let mut graph = Graph::new();
    let [west, widen, narrow, east, south] = [
        (-200.0, 0.0),
        (0.0, 0.0),
        (60.0, 0.0),
        (260.0, 0.0),
        (60.0, 200.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
        let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, curve, 14.0, lanes)
    };
    let lopsided = Lanes::two_way(2).with_lane_by_kerb(true);
    let [before, wide, _, _] = [
        road(west, widen, Lanes::two_way(2)),
        road(widen, narrow, lopsided),
        road(narrow, east, Lanes::two_way(2)),
        road(south, narrow, Lanes::two_way(1)),
    ];
    let world = World::new(graph);
    let stop_lines = |segment: SegmentId| {
        let mut count = 0;
        road_markings(&world, segment, &mut |kind, _| {
            count += usize::from(kind == MARKING_STOP);
        });
        count
    };
    // Where the road only widens, nobody stops: there is no line on the
    // way in, nor on the way back out of the wide stretch.
    assert_eq!(stop_lines(before), 0);
    // At the junction with the street, the traffic on the wide stretch
    // waits.
    assert_eq!(stop_lines(wide), 1);
}
