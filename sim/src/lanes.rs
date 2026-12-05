//! Which lane leads to which at a junction: the rule the game uses until the
//! player says otherwise.
//!
//! The roads at a node that run on into each other, at no more than a
//! shallow angle, are lined up lane by lane by where the lanes lie across the
//! road. That is how a wide road splits into narrower ones, narrower ones
//! join into a wide one, and a lane is added or dropped:
//! - With as many lanes out as in, each lane goes on into the one beside it.
//! - With fewer lanes out, the lanes on the left go on and those on the
//!   right have nowhere to go: drivers in them have to move over first.
//! - With more lanes out, the lanes on the right go on and those on the left
//!   start empty.
//!
//! Roads that turn off are reached from the lanes on their side: the lane by
//! the kerb turns right and the lane next to the middle turns left. Where
//! there is no way ahead, the lanes share the turns out between them, the
//! right ones turning right and the left ones turning left. A U-turn is made
//! from the lane next to the middle.
//!
//! Every road in is joined to every road out by at least one lane, so that a
//! route through the node can always be driven.

use glam::Vec2;

use crate::graph::{EdgeId, Graph, NodeId, runs_on};

/// Which way a driver goes at a junction, from going in by one lane to
/// coming out by another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turning {
    /// Back along the road it came by.
    Back,
    Left,
    Ahead,
    Right,
}

/// Which way the turn from lane `entry` into lane `exit` goes.
pub fn turning(graph: &Graph, entry: EdgeId, exit: EdgeId) -> Turning {
    let (entry, exit) = (graph.edge(entry), graph.edge(exit));
    let (arriving, leaving) = (entry.path.end_direction(), exit.path.start_direction());
    if entry.segment == exit.segment {
        Turning::Back
    } else if runs_on(arriving, leaving) {
        Turning::Ahead
    } else if arriving.perp_dot(leaving) > 0.0 {
        // With y pointing down, positive when the exit points to the right.
        Turning::Right
    } else {
        Turning::Left
    }
}

/// Where a lane meets the junction at one of its ends, from the node there:
/// at its end if `arriving`, else at its start.
pub fn mouth(graph: &Graph, edge: EdgeId, arriving: bool) -> Vec2 {
    let lane = graph.edge(edge);
    let (at, node) = if arriving {
        (lane.lane_end(), lane.to)
    } else {
        (lane.lane_start(), lane.from)
    };
    lane.path.point_at(at) - graph.node(node).pos
}

/// The lanes of one road going one way at a node.
struct Way<'g> {
    /// From the kerb out.
    lanes: &'g [EdgeId],
    /// Unit direction of travel at the node.
    direction: Vec2,
}

/// Every pair of lanes at `node` that a turn joins, as the lane in and the
/// lane out. Worked out from the shape of the roads alone.
pub fn links(graph: &Graph, node: NodeId) -> Vec<(EdgeId, EdgeId)> {
    let ways = |edges: &[EdgeId], arriving: bool| -> Vec<Way> {
        edges
            .iter()
            .filter(|&&edge| graph.edge(edge).lane == 0)
            .map(|&edge| {
                let path = &graph.edge(edge).path;
                Way {
                    lanes: graph.lanes_beside(edge),
                    direction: if arriving {
                        path.end_direction()
                    } else {
                        path.start_direction()
                    },
                }
            })
            .collect()
    };
    let (ins, outs) = (
        ways(graph.in_edges(node), true),
        ways(graph.out_edges(node), false),
    );
    let turn_between = |entry: &Way, exit: &Way| turning(graph, entry.lanes[0], exit.lanes[0]);
    // How far to the right of `heading` a lane meets the junction.
    // With y pointing down, `perp` is the right-hand side.
    let side = |edge: EdgeId, heading: Vec2, arriving: bool| {
        mouth(graph, edge, arriving).dot(heading.perp())
    };
    let mut links = Vec::new();

    // Roads that run on into each other, in groups: a group holds every road
    // in and out that one of the others runs on into.
    let mut group: Vec<usize> = (0..ins.len() + outs.len()).collect();
    fn root(group: &mut [usize], mut at: usize) -> usize {
        while group[at] != at {
            at = group[at];
        }
        at
    }
    for (a, entry) in ins.iter().enumerate() {
        for (b, exit) in outs.iter().enumerate() {
            if turn_between(entry, exit) == Turning::Ahead {
                let (a, b) = (root(&mut group, a), root(&mut group, ins.len() + b));
                group[a] = b;
            }
        }
    }
    let roots: Vec<usize> = (0..group.len()).map(|at| root(&mut group, at)).collect();
    let mut runs_on = vec![false; ins.len()];
    for leader in 0..group.len() {
        let members = |range: std::ops::Range<usize>, offset: usize| {
            range
                .filter(|&at| roots[at + offset] == leader)
                .collect::<Vec<_>>()
        };
        let (into, out_of) = (members(0..ins.len(), 0), members(0..outs.len(), ins.len()));
        if into.is_empty() || out_of.is_empty() {
            continue;
        }
        let heading = into
            .iter()
            .map(|&at| ins[at].direction)
            .chain(out_of.iter().map(|&at| outs[at].direction))
            .sum::<Vec2>()
            .normalize();
        // Every lane of the group, from the right.
        let across = |ways: &[Way], members: &[usize], arriving: bool| {
            let mut lanes: Vec<(f32, EdgeId)> = members
                .iter()
                .flat_map(|&at| ways[at].lanes.iter())
                .map(|&lane| (side(lane, heading, arriving), lane))
                .collect();
            lanes.sort_by(|a, b| b.0.total_cmp(&a.0));
            lanes.into_iter().map(|(_, lane)| lane).collect::<Vec<_>>()
        };
        let (lanes_in, lanes_out) = (across(&ins, &into, true), across(&outs, &out_of, false));
        let (count_in, count_out) = (lanes_in.len(), lanes_out.len());
        if count_in >= count_out {
            // Lined up on the left: the lanes on the right end here.
            let skip = count_in - count_out;
            links.extend(lanes_in[skip..].iter().copied().zip(lanes_out));
        } else {
            // Lined up on the right: the lanes on the left start here.
            links.extend(lanes_in.into_iter().zip(lanes_out));
        }
        into.iter().for_each(|&at| runs_on[at] = true);
    }

    for (at, entry) in ins.iter().enumerate() {
        let count = entry.lanes.len();
        let related = |wanted: Turning| {
            outs.iter()
                .filter(move |exit| turn_between(entry, exit) == wanted)
        };
        let (rights, lefts) = (
            related(Turning::Right).count(),
            related(Turning::Left).count(),
        );
        // Which lanes turn right and which turn left, from the kerb.
        let all = 0..count;
        let (right_lanes, left_lanes) = if runs_on[at] {
            (0..1, count - 1..count)
        } else if rights > 0 && lefts > 0 {
            (0..count.div_ceil(2), count / 2..count)
        } else {
            (all.clone(), all.clone())
        };
        // At a dead end every lane turns back; elsewhere only the one next
        // to the middle does. A turn back swings out wide, so the lane next
        // to the middle leads to the kerb lane back.
        let dead_end = !runs_on[at] && rights == 0 && lefts == 0;
        let back_lanes = if dead_end { all } else { count - 1..count };
        // The first of `lanes` goes to the kerb lane of each exit, or to the
        // lane next to the middle if `from_the_middle`, and each one after to
        // the lane beside the last while there is one.
        let mut join = |turn: Turning, lanes: Vec<usize>, from_the_middle: bool| {
            for exit in related(turn) {
                let last = exit.lanes.len() - 1;
                for (k, &lane) in lanes.iter().enumerate() {
                    let to = if from_the_middle {
                        last - k.min(last)
                    } else {
                        k.min(last)
                    };
                    links.push((entry.lanes[lane], exit.lanes[to]));
                }
            }
        };
        join(Turning::Right, right_lanes.collect(), false);
        join(Turning::Left, left_lanes.rev().collect(), true);
        join(Turning::Back, back_lanes.rev().collect(), false);
    }

    // A road out that a road in runs on into but got none of its lanes: join
    // the two lanes that lie nearest each other across the road.
    for entry in &ins {
        for exit in &outs {
            let joined = links
                .iter()
                .any(|&(from, to)| entry.lanes.contains(&from) && exit.lanes.contains(&to));
            if joined {
                continue;
            }
            let nearest = entry
                .lanes
                .iter()
                .flat_map(|&from| exit.lanes.iter().map(move |&to| (from, to)))
                .min_by(|a, b| {
                    let apart = |(from, to): (EdgeId, EdgeId)| {
                        (side(from, entry.direction, true) - side(to, entry.direction, false)).abs()
                    };
                    apart(*a).total_cmp(&apart(*b))
                });
            links.extend(nearest);
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Lanes;
    use crate::testing::straight;

    /// The lanes out of `entry` that a turn leads to, and whether any do.
    fn exits(graph: &Graph, entry: EdgeId) -> Vec<EdgeId> {
        graph.turns(entry).iter().map(|turn| turn.exit).collect()
    }

    #[test]
    fn at_a_crossroads_of_wide_roads_the_kerb_lane_turns_right_and_the_inner_one_left() {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        // The arms to the east, south, west and north, each as the lanes in
        // to the middle and the lanes out.
        let arms: Vec<(Vec<EdgeId>, Vec<EdgeId>)> =
            [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)]
                .into_iter()
                .map(|(x, y)| {
                    let end = graph.add_node(x, y);
                    straight(&mut graph, end, middle, Lanes::two_way(2))
                })
                .collect();
        let (east, south, west, north) = (&arms[0], &arms[1], &arms[2], &arms[3]);
        // Driving east from the west arm.
        let (kerb, inner) = (west.0[0], west.0[1]);
        let mut from_kerb = exits(&graph, kerb);
        from_kerb.sort();
        let mut expected = vec![east.1[0], south.1[0]];
        expected.sort();
        assert_eq!(from_kerb, expected);
        let mut from_inner = exits(&graph, inner);
        from_inner.sort();
        // Ahead, left into the inner lane, and back into the kerb lane.
        let mut expected = vec![east.1[1], north.1[1], west.1[0]];
        expected.sort();
        assert_eq!(from_inner, expected);
    }

    #[test]
    fn with_no_way_ahead_the_lanes_share_the_turns() {
        // A two-lane road from the south ends at a road across.
        let mut graph = Graph::new();
        let [middle, east, west, south] = [(0.0, 0.0), (200.0, 0.0), (-200.0, 0.0), (0.0, 200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let to_east = straight(&mut graph, middle, east, Lanes::two_way(1)).0;
        let to_west = straight(&mut graph, middle, west, Lanes::two_way(1)).0;
        let up = straight(&mut graph, south, middle, Lanes::two_way(2)).0;
        assert_eq!(exits(&graph, up[0]), to_east);
        let mut from_inner = exits(&graph, up[1]);
        from_inner.retain(|&exit| graph.edge(exit).segment != graph.edge(up[1]).segment);
        assert_eq!(from_inner, to_west);
    }

    #[test]
    fn a_wide_one_way_road_splits_lane_by_lane() {
        // Three lanes east split into two lanes bearing left and one bearing
        // right.
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -30.0), (200.0, 30.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let wide = straight(&mut graph, start, fork, Lanes::one_way(3)).0;
        let two = straight(&mut graph, fork, left, Lanes::one_way(2)).0;
        let one = straight(&mut graph, fork, right, Lanes::one_way(1)).0;
        assert_eq!(exits(&graph, wide[0]), one);
        assert_eq!(exits(&graph, wide[1]), [two[0]]);
        assert_eq!(exits(&graph, wide[2]), [two[1]]);
    }

    #[test]
    fn narrow_roads_join_into_a_wide_one_lane_by_lane() {
        // A slip road from the right joins two lanes, making three.
        let mut graph = Graph::new();
        let [start, slip, join, end] = [(-200.0, 0.0), (-200.0, 40.0), (0.0, 0.0), (200.0, 0.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let main = straight(&mut graph, start, join, Lanes::one_way(2)).0;
        let ramp = straight(&mut graph, slip, join, Lanes::one_way(1)).0;
        let wide = straight(&mut graph, join, end, Lanes::one_way(3)).0;
        assert_eq!(exits(&graph, ramp[0]), [wide[0]]);
        assert_eq!(exits(&graph, main[0]), [wide[1]]);
        assert_eq!(exits(&graph, main[1]), [wide[2]]);
    }

    #[test]
    fn a_dropped_lane_leads_nowhere_and_an_added_one_starts_empty() {
        let mut graph = Graph::new();
        let [a, b, c] = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let three = straight(&mut graph, a, b, Lanes::one_way(3)).0;
        let two = straight(&mut graph, b, c, Lanes::one_way(2)).0;
        assert!(exits(&graph, three[0]).is_empty());
        assert_eq!(exits(&graph, three[1]), [two[0]]);
        assert_eq!(exits(&graph, three[2]), [two[1]]);

        // One lane each way runs on into two: the kerb lane goes on.
        let d = graph.add_node(600.0, 0.0);
        let (narrow, _) = straight(&mut graph, c, d, Lanes::two_way(1));
        let e = graph.add_node(800.0, 0.0);
        let (wide, _) = straight(&mut graph, d, e, Lanes::two_way(2));
        let mut ahead = exits(&graph, narrow[0]);
        ahead.retain(|&exit| graph.edge(exit).segment != graph.edge(narrow[0]).segment);
        assert_eq!(ahead, [wide[0]]);
    }

    #[test]
    fn every_road_in_reaches_every_road_out() {
        let graph = crate::maps::demo();
        for node in graph.live_nodes() {
            for &entry in graph.in_edges(node) {
                for &exit in graph.out_edges(node) {
                    let way = graph.way_of(exit);
                    let reached = graph
                        .lanes_beside(entry)
                        .iter()
                        .any(|&lane| graph.turn_into(lane, way).is_some());
                    assert!(reached, "{entry:?} to {exit:?}");
                }
            }
        }
    }
}
