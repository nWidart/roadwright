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
//! - Unless the lanes lie otherwise: where a road gains a lane by the kerb,
//!   as before a slip road leaves, each lane goes on where it lies and the
//!   new lane starts empty.
//!
//! Roads that turn off are reached from the lanes on their side: the lane by
//! the kerb turns right and the lane next to the middle turns left. Where
//! there is no way ahead, the lanes share the turns out between them, the
//! right ones turning right and the left ones turning left. A U-turn is made
//! from the lane next to the middle.
//!
//! Every road in is joined to every road out by at least one lane, so that a
//! route through the node can always be driven, except a road out that runs
//! back beside the road in: a slip road is no way to turn round.
//!
//! The player can say otherwise, lane by lane, with the arrows painted on a
//! lane before a junction: left, ahead, right, or any of them together. A
//! lane's arrows are kept with the lane, along with the ways it could go
//! when they were set. Once the roads at the junction change so that the
//! lane could go other ways, the arrows no longer fit and the rule above
//! applies again. Turns back are always left to the rule. With arrows a turn
//! can be taken from no lane at all: then no one makes it.
//!
//! Most precisely, the player can choose every connection at a junction,
//! lane in to lane out, which then stands in place of both the rule and the
//! arrows. The connections are kept with every lane at the junction when
//! they were chosen; once a road there is added, taken away or rebuilt, they
//! no longer fit and the rule and arrows apply again.

use glam::Vec2;

use crate::graph::{EdgeId, Graph, LANE_WIDTH, NodeId, runs_on};
use crate::roundabout;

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

/// A set of the ways a lane leads at a junction, as painted on it. Turns
/// back are not among them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrows(pub u8);

impl Arrows {
    pub const LEFT: Arrows = Arrows(1);
    pub const AHEAD: Arrows = Arrows(2);
    pub const RIGHT: Arrows = Arrows(4);

    /// The arrow for one way, or none for a turn back.
    pub fn of(turning: Turning) -> Arrows {
        match turning {
            Turning::Left => Arrows::LEFT,
            Turning::Ahead => Arrows::AHEAD,
            Turning::Right => Arrows::RIGHT,
            Turning::Back => Arrows(0),
        }
    }

    pub fn has(self, turning: Turning) -> bool {
        self.0 & Arrows::of(turning).0 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every arrow here is among `others`.
    pub fn within(self, others: Arrows) -> bool {
        self.0 & !others.0 == 0
    }
}

impl std::ops::BitOr for Arrows {
    type Output = Arrows;
    fn bitor(self, other: Arrows) -> Arrows {
        Arrows(self.0 | other.0)
    }
}

/// The arrows for a number of turns.
impl FromIterator<Turning> for Arrows {
    fn from_iter<T: IntoIterator<Item = Turning>>(turnings: T) -> Arrows {
        turnings
            .into_iter()
            .fold(Arrows::default(), |arrows, turning| {
                arrows | Arrows::of(turning)
            })
    }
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

/// Whether `lane` starts empty: no lane leads into it at its start, but for
/// a turn back along its own road. So it is with a lane added by the kerb,
/// which traffic moves into from the lane beside it.
pub fn starts_empty(graph: &Graph, lane: EdgeId) -> bool {
    let node = graph.edge(lane).from;
    let mut ways_in = graph.in_edges(node).iter().flat_map(|&entry| {
        let turns = graph.turns(entry).iter();
        turns.map(move |turn| (entry, turn.exit))
    });
    !ways_in.any(|(entry, exit)| exit == lane && turning(graph, entry, exit) != Turning::Back)
}

/// Whether `lane` ends: it leads into no lane at its end, but for a turn
/// back along its own road. Traffic in it has to move over before then.
pub fn ends(graph: &Graph, lane: EdgeId) -> bool {
    let mut exits = graph.turns(lane).iter().map(|turn| turn.exit);
    !exits.any(|exit| turning(graph, lane, exit) != Turning::Back)
}

/// Whether `lane` ends where its road runs on narrower, so that drivers in
/// it merge into the lane beside by the zipper in slow traffic (art.
/// 12bis). Not a lane added by the kerb beside a slip road, as those who
/// join from a slip road give way, nor a lane that ends at a junction, where
/// a lane beside turns off.
pub fn narrows(graph: &Graph, lane: EdgeId) -> bool {
    let edge = graph.edge(lane);
    edge.lane >= graph.segment(edge.segment).lanes().added
        && ends(graph, lane)
        && (graph.lanes_beside(lane).iter()).all(|&other| graph.arrows(other).within(Arrows::AHEAD))
}

/// The lanes of one road going one way at a node.
struct Way<'g> {
    /// From the kerb out.
    lanes: &'g [EdgeId],
    /// Unit direction of travel at the node.
    direction: Vec2,
}

/// Every pair of lanes at `node` that a turn joins, as the lane in and the
/// lane out: as the player connected them if that still fits, else by the
/// rule, except where the player's arrows on a lane still fit.
pub fn links(graph: &Graph, node: NodeId) -> Vec<(EdgeId, EdgeId)> {
    if let Some(chosen) = graph.connections_set(node) {
        return chosen.to_vec();
    }
    let mut links = default_links(graph, node);
    let kerbs = graph.in_edges(node).iter().copied();
    for road in kerbs.filter(|&edge| graph.edge(edge).lane == 0) {
        let lanes = graph.lanes_beside(road);
        let chosen: Vec<Option<Arrows>> = lanes.iter().map(|&l| graph.arrows_set(l)).collect();
        if chosen.iter().all(Option::is_none) {
            continue;
        }
        let arrows: Vec<Arrows> = lanes
            .iter()
            .zip(&chosen)
            .map(|(&lane, chosen)| chosen.unwrap_or_else(|| arrows_in(graph, &links, lane)))
            .collect();
        let of = |lane: EdgeId| arrows[graph.edge(lane).lane as usize];
        // Turns back stay, and so do the ways ahead that the arrows keep. The
        // turns off are shared out again below.
        links.retain(|&(from, to)| {
            !lanes.contains(&from)
                || match turning(graph, from, to) {
                    Turning::Back => true,
                    Turning::Ahead => of(from).has(Turning::Ahead),
                    Turning::Left | Turning::Right => false,
                }
        });
        // A lane that the rule did not send ahead goes on into the lane out
        // that lies nearest it across the road.
        for &lane in lanes {
            let ahead = |&(from, to): &(EdgeId, EdgeId)| {
                from == lane && turning(graph, from, to) == Turning::Ahead
            };
            if !of(lane).has(Turning::Ahead) || links.iter().any(ahead) {
                continue;
            }
            let heading = graph.edge(lane).path.end_direction();
            let side =
                |edge: EdgeId, arriving: bool| mouth(graph, edge, arriving).dot(heading.perp());
            let nearest = graph
                .out_edges(node)
                .iter()
                .filter(|&&exit| turning(graph, lane, exit) == Turning::Ahead)
                .min_by(|&&a, &&b| {
                    let apart = |exit| (side(lane, true) - side(exit, false)).abs();
                    apart(a).total_cmp(&apart(b))
                });
            links.extend(nearest.map(|&exit| (lane, exit)));
        }
        // The lanes that turn each way, from the kerb for a right turn and
        // from the middle for a left one, take the lanes of the road they
        // turn into in the same order.
        let ways_out = graph.out_edges(node).iter().copied();
        for exit in ways_out.filter(|&edge| graph.edge(edge).lane == 0) {
            let turn = turning(graph, road, exit);
            if !matches!(turn, Turning::Left | Turning::Right) {
                continue;
            }
            let mut turning_lanes: Vec<EdgeId> =
                lanes.iter().copied().filter(|&l| of(l).has(turn)).collect();
            if turn == Turning::Left {
                turning_lanes.reverse();
            }
            let exit_lanes = graph.lanes_beside(exit);
            let last = exit_lanes.len() - 1;
            for (rank, lane) in turning_lanes.into_iter().enumerate() {
                let to = if turn == Turning::Right {
                    rank.min(last)
                } else {
                    last - rank.min(last)
                };
                links.push((lane, exit_lanes[to]));
            }
        }
    }
    // Keep ordinary turns available beside a bus lane. At a widening
    // or narrowing, also let buses follow the kerb through the taper.
    // A short bay may have no room to change lanes before its stop.
    for i in 0..links.len() {
        let (entry, exit) = links[i];
        let ordinary = (graph.general_lane(entry), graph.general_lane(exit));
        let pair = if ordinary != (entry, exit) {
            ordinary
        } else {
            let kerbs = (graph.way_of(entry), graph.way_of(exit));
            if !(graph.bus_only(kerbs.0) || graph.bus_only(kerbs.1))
                || entry != graph.general_lane(kerbs.0)
                || exit != graph.general_lane(kerbs.1)
                || graph.is_junction(node)
                || turning(graph, entry, exit) != Turning::Ahead
            {
                continue;
            }
            kerbs
        };
        if links.contains(&pair) {
            continue;
        }
        let turn = turning(graph, entry, exit);
        if pair.0 != entry && graph.arrows_set(pair.0).is_some_and(|a| !a.has(turn)) {
            continue;
        }
        links.push(pair);
    }
    links
}

/// The arrows of the turns in `links` from `lane`.
fn arrows_in(graph: &Graph, links: &[(EdgeId, EdgeId)], lane: EdgeId) -> Arrows {
    links
        .iter()
        .filter(|&&(from, _)| from == lane)
        .map(|&(from, to)| turning(graph, from, to))
        .collect()
}

/// How far before a junction a solid line parts two lanes that lead
/// different ways, m, where the road is long enough: about where the arrows
/// are painted, and room for a few cars waiting.
pub const SOLID_LINE: f32 = 30.0;
/// The most of a lane that the solid line takes, so that a short road
/// leaves room to move over before it.
const MOST_SOLID: f32 = 1.0 / 3.0;

/// How far before its end `lane` is parted from `other` beside it by a solid
/// line, m, which no one crosses (art. 72.2): over the last stretch before
/// a junction, where the two lead different ways, and drivers follow the
/// ways their lane leads (art. 77.1). 0 where they lead the same ways, where
/// either leads on nowhere, as a lane that drops, which its drivers leave up
/// to its end, and on the ring of a roundabout, which drivers leave from
/// the lane by its kerb. Worked out when asked, so that it is right after
/// any edit.
pub fn solid_line(graph: &Graph, lane: EdgeId, other: EdgeId) -> f32 {
    // No arrows: the lane leads on nowhere, as `ends` says. The ring last,
    // as it costs most.
    let arrows = graph.arrows(lane);
    if arrows.is_empty() {
        return 0.0;
    }
    let others = graph.arrows(other);
    if arrows == others || others.is_empty() || roundabout::is_ring(graph, graph.edge(lane).segment)
    {
        return 0.0;
    }
    let long = |lane: EdgeId| {
        let lane = graph.edge(lane);
        lane.lane_end() - lane.lane_start()
    };
    SOLID_LINE.min(long(lane).min(long(other)) * MOST_SOLID)
}

/// Whether a solid line parts `lane` from `other` beside it `at` metres
/// along `lane`. See `solid_line`.
pub fn parted(graph: &Graph, lane: EdgeId, other: EdgeId, at: f32) -> bool {
    let to_end = graph.edge(lane).lane_end() - at;
    // Far from the end, before working out the line.
    to_end < SOLID_LINE && to_end < solid_line(graph, lane, other)
}

/// The ways that the road of `lane` leads at its end: an arrow for each way
/// that a road leaves the junction there.
pub fn offered(graph: &Graph, lane: EdgeId) -> Arrows {
    let road = graph.way_of(lane);
    let node = graph.edge(lane).to;
    let ways_out = graph.out_edges(node).iter().copied();
    ways_out
        .filter(|&edge| graph.edge(edge).lane == 0)
        .map(|exit| turning(graph, road, exit))
        .collect()
}

/// Whether the road of `lane` could go more than one way at its end, so
/// that its arrows say something.
pub fn has_choice(graph: &Graph, lane: EdgeId) -> bool {
    offered(graph, lane).0.count_ones() > 1
}

/// The arrows that the rule gives `lane`, whatever the player said.
pub fn default_arrows(graph: &Graph, lane: EdgeId) -> Arrows {
    arrows_in(graph, &default_links(graph, graph.edge(lane).to), lane)
}

/// The pairs of lanes at `node` that the rule alone joins. See `links`.
fn default_links(graph: &Graph, node: NodeId) -> Vec<(EdgeId, EdgeId)> {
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
    // A road out that runs back beside the road in, as a slip road does
    // beside the traffic the other way, is no way to go.
    let doubles_back = |entry: &Way, exit: &Way| {
        let segment = |way: &Way| graph.edge(way.lanes[0]).segment;
        runs_on(entry.direction, -exit.direction) && segment(entry) != segment(exit)
    };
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
        // Every lane of the group, from the right, with how far to the
        // right it lies.
        let across = |ways: &[Way], members: &[usize], arriving: bool| {
            let mut lanes: Vec<(f32, EdgeId)> = members
                .iter()
                .flat_map(|&at| ways[at].lanes.iter())
                .map(|&lane| (side(lane, heading, arriving), lane))
                .collect();
            lanes.sort_by(|a, b| b.0.total_cmp(&a.0));
            lanes
        };
        let (lanes_in, lanes_out) = (across(&ins, &into, true), across(&outs, &out_of, false));
        links.extend(line_up(&lanes_in, &lanes_out));
        into.iter().for_each(|&at| runs_on[at] = true);
    }

    for (at, entry) in ins.iter().enumerate() {
        let count = entry.lanes.len();
        let related = |wanted: Turning| {
            outs.iter().filter(move |exit| {
                turn_between(entry, exit) == wanted && !doubles_back(entry, exit)
            })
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

    // A road out that a road in got none of the lanes of: join the two
    // lanes that lie nearest each other across the road.
    for entry in &ins {
        for exit in &outs {
            let joined = links
                .iter()
                .any(|&(from, to)| entry.lanes.contains(&from) && exit.lanes.contains(&to));
            if joined || doubles_back(entry, exit) {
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

/// Lines up the lanes in and the lanes out of a group of roads that run on
/// into each other, each from the right with how far to the right it lies,
/// and pairs them. With fewer lanes out, they are lined up on the left and
/// the lanes on the right end; with more, on the right and the lanes on the
/// left start empty. Where the lanes lie across the road says otherwise, as
/// where a lane is added on the right, they are lined up where they lie.
fn line_up(lanes_in: &[(f32, EdgeId)], lanes_out: &[(f32, EdgeId)]) -> Vec<(EdgeId, EdgeId)> {
    let more_in = lanes_in.len() >= lanes_out.len();
    let (fewer, more) = if more_in {
        (lanes_out, lanes_in)
    } else {
        (lanes_in, lanes_out)
    };
    let extra = more.len() - fewer.len();
    let apart = |skip: usize| -> f32 {
        let pairs = fewer.iter().zip(&more[skip..]);
        pairs.map(|(a, b)| (a.0 - b.0).abs()).sum()
    };
    let usual = if more_in { extra } else { 0 };
    let best = (0..=extra)
        .min_by(|&a, &b| apart(a).total_cmp(&apart(b)))
        .unwrap_or(usual);
    let skip = if apart(best) < apart(usual) - LANE_WIDTH / 2.0 {
        best
    } else {
        usual
    };
    let pairs = fewer.iter().zip(&more[skip..]);
    pairs
        .map(|(a, b)| if more_in { (b.1, a.1) } else { (a.1, b.1) })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::graph::Lanes;
    use crate::testing::{exits, slip_road, straight, wide_crossroads};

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
    fn a_lane_added_on_the_right_starts_empty_and_leaves_by_a_slip_road() {
        // Two lanes each way, then a third lane east added on the right,
        // which leaves by a one-way slip road that bends off to the south.
        let mut graph = Graph::new();
        let [west, widen, fork, east, south] = [
            (-300.0, 0.0),
            (-60.0, 0.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (100.0, 40.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let (narrow, _) = straight(&mut graph, west, widen, Lanes::two_way(2));
        let lopsided = Lanes::two_way(2).with_lane_by_kerb(true);
        let (wide, _) = straight(&mut graph, widen, fork, lopsided);
        let (on, _) = straight(&mut graph, fork, east, Lanes::two_way(2));
        let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(100.0, 40.0));
        let slip = graph.add_segment_with(fork, south, curve, 14.0, Lanes::one_way(1));
        let slip = graph.segment(slip).forward.clone();

        // The lanes go straight on, and the added kerb lane starts empty.
        assert_eq!(exits(&graph, narrow[0]), [wide[1]]);
        let mut inner = exits(&graph, narrow[1]);
        inner.retain(|&exit| graph.edge(exit).segment == graph.edge(wide[0]).segment);
        assert_eq!(inner, [wide[2]]);
        // The kerb lane leaves by the slip road and the others go on.
        assert_eq!(exits(&graph, wide[0]), slip);
        assert_eq!(exits(&graph, wide[1]), [on[0]]);
        let mut inner = exits(&graph, wide[2]);
        inner.retain(|&exit| graph.edge(exit).segment == graph.edge(on[0]).segment);
        assert_eq!(inner, [on[1]]);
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

        // One lane each way runs on into two, which adds a lane by the kerb:
        // the lane goes on next to the middle, where it lies.
        let d = graph.add_node(600.0, 0.0);
        let (narrow, _) = straight(&mut graph, c, d, Lanes::two_way(1));
        let e = graph.add_node(800.0, 0.0);
        let (wide, _) = straight(&mut graph, d, e, Lanes::two_way(2));
        let mut ahead = exits(&graph, narrow[0]);
        ahead.retain(|&exit| graph.edge(exit).segment != graph.edge(narrow[0]).segment);
        assert_eq!(ahead, [wide[1]]);
    }

    #[test]
    fn a_lane_that_no_lane_leads_into_starts_empty_and_one_that_leads_nowhere_ends() {
        // One lane each way runs on into two each way. Going out, the lane
        // by the kerb of the wide road starts empty; coming back, it ends.
        // The turn back from the wide road into its kerb lane does not
        // count.
        let mut graph = Graph::new();
        let [a, b, c] = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let (narrow, narrow_back) = straight(&mut graph, a, b, Lanes::two_way(1));
        let (wide, wide_back) = straight(&mut graph, b, c, Lanes::two_way(2));
        assert!(exits(&graph, wide_back[1]).contains(&wide[0]));
        assert!(starts_empty(&graph, wide[0]));
        assert!(!starts_empty(&graph, wide[1]));
        assert!(ends(&graph, wide_back[0]));
        assert!(!ends(&graph, wide_back[1]));
        assert!(!ends(&graph, narrow[0]));
        assert!(!starts_empty(&graph, narrow_back[0]));

        // The lane before a slip road starts empty and leads into the slip
        // road; the lane after one is led into and ends.
        for leaving in [true, false] {
            let (graph, fork) = slip_road(Lanes::one_way(2), leaving);
            let wider = (graph.segments_at(fork).into_iter())
                .find(|&road| graph.segment(road).lanes().added == 1)
                .unwrap();
            let lanes = graph.segment(wider).forward.clone();
            assert_eq!(starts_empty(&graph, lanes[0]), leaving);
            assert_eq!(ends(&graph, lanes[0]), !leaving);
            for &lane in &lanes[1..] {
                assert!(!starts_empty(&graph, lane) && !ends(&graph, lane));
            }
        }
    }

    #[test]
    fn a_dropped_lane_narrows_but_not_one_beside_a_slip_road_or_at_a_junction() {
        // Art. 12bis: the zipper is for a lane that ends where the road runs
        // on narrower.
        let mut graph = Graph::new();
        let [a, b, c] = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let three = straight(&mut graph, a, b, Lanes::one_way(3)).0;
        straight(&mut graph, b, c, Lanes::one_way(2));
        assert!(narrows(&graph, three[0]));
        assert!(!narrows(&graph, three[1]) && !narrows(&graph, three[2]));

        // Those who join from a slip road give way, and the lane added for
        // them ends.
        let (graph, fork) = slip_road(Lanes::one_way(2), false);
        let wider = (graph.segments_at(fork).into_iter())
            .find(|&road| graph.segment(road).lanes().added == 1)
            .unwrap();
        let added = graph.segment(wider).forward[0];
        assert!(ends(&graph, added) && !narrows(&graph, added));

        // A lane that leads nowhere at a crossroads, where the one beside
        // turns too.
        let (mut graph, arms) = wide_crossroads(200.0);
        let (kerb, inner) = (arms[2].0[0], arms[2].0[1]);
        graph.set_arrows(kerb, Some(Arrows(0)));
        graph.set_arrows(inner, Some(Arrows::LEFT | Arrows::AHEAD | Arrows::RIGHT));
        assert!(ends(&graph, kerb) && !narrows(&graph, kerb));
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

    fn sorted(mut edges: Vec<EdgeId>) -> Vec<EdgeId> {
        edges.sort();
        edges
    }

    #[test]
    fn arrows_on_a_lane_decide_where_it_leads() {
        let (mut graph, arms) = wide_crossroads(200.0);
        let (east, south, west, north) = (&arms[0], &arms[1], &arms[2], &arms[3]);
        let (kerb, inner) = (west.0[0], west.0[1]);
        // Driving east: the kerb lane only turns right, and the inner lane
        // goes on or turns right too. No one turns left.
        graph.set_arrows(kerb, Some(Arrows::RIGHT));
        graph.set_arrows(inner, Some(Arrows::AHEAD | Arrows::RIGHT));
        assert_eq!(exits(&graph, kerb), [south.1[0]]);
        // Into the inner lane of the road to the right, beside the kerb one.
        assert_eq!(
            sorted(exits(&graph, inner)),
            sorted(vec![east.1[1], south.1[1], west.1[0]])
        );
        assert_eq!(graph.arrows(kerb), Arrows::RIGHT);
        assert_eq!(graph.arrows(inner), Arrows::AHEAD | Arrows::RIGHT);
        assert!(!graph.leads_to(kerb, north.1[0]));
        assert!(graph.leads_to(kerb, east.1[0]));

        // Both lanes turning left take both lanes of the road to the left,
        // side by side.
        graph.set_arrows(kerb, Some(Arrows::LEFT));
        graph.set_arrows(inner, Some(Arrows::LEFT));
        assert_eq!(exits(&graph, kerb), [north.1[0]]);
        assert_eq!(
            sorted(exits(&graph, inner)),
            sorted(vec![north.1[1], west.1[0]])
        );
        assert!(!graph.leads_to(kerb, east.1[0]));

        // Back to the rule.
        graph.set_arrows(kerb, None);
        graph.set_arrows(inner, None);
        assert_eq!(graph.arrows(kerb), Arrows::AHEAD | Arrows::RIGHT);
        assert_eq!(graph.arrows(inner), Arrows::AHEAD | Arrows::LEFT);
    }

    #[test]
    fn a_lane_that_drops_can_be_sent_on_into_the_lane_beside() {
        let mut graph = Graph::new();
        let [a, b, c] = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let three = straight(&mut graph, a, b, Lanes::one_way(3)).0;
        let two = straight(&mut graph, b, c, Lanes::one_way(2)).0;
        graph.set_arrows(three[0], Some(Arrows::AHEAD));
        assert_eq!(exits(&graph, three[0]), [two[0]]);
        assert_eq!(exits(&graph, three[1]), [two[0]]);
    }

    #[test]
    fn arrows_last_through_other_changes_and_give_way_to_the_rule_when_the_junction_changes() {
        // A T junction: west, east and south arms, one lane each way.
        let mut graph = Graph::new();
        let [middle, east, south, west] = [(0.0, 0.0), (200.0, 0.0), (0.0, 200.0), (-200.0, 0.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let into = straight(&mut graph, west, middle, Lanes::two_way(1)).0[0];
        let to_east = straight(&mut graph, middle, east, Lanes::two_way(1)).0[0];
        let to_south = straight(&mut graph, middle, south, Lanes::two_way(1)).0[0];
        graph.set_arrows(into, Some(Arrows::RIGHT));
        assert_eq!(graph.arrows(into), Arrows::RIGHT);
        assert!(graph.turn(into, to_east).is_none());

        // A road on from the far end of the east arm leaves the junction as
        // it was.
        let far = graph.add_node(400.0, 0.0);
        straight(&mut graph, east, far, Lanes::two_way(1));
        assert_eq!(graph.arrows_set(into), Some(Arrows::RIGHT));
        assert_eq!(graph.arrows(into), Arrows::RIGHT);

        // A road to the north gives the lane a way it had not: the arrows no
        // longer fit, and the rule applies.
        let north = graph.add_node(0.0, -200.0);
        let (to_north, _) = straight(&mut graph, middle, north, Lanes::two_way(1));
        assert_eq!(graph.arrows_set(into), None);
        let mut expected = vec![to_east, to_south, to_north[0]];
        expected.retain(|&exit| graph.turn(into, exit).is_some());
        assert_eq!(expected.len(), 3, "the rule leads every way");

        // Without it, they fit again.
        graph.remove_segment(graph.edge(to_north[0]).segment);
        assert_eq!(graph.arrows_set(into), Some(Arrows::RIGHT));
        assert_eq!(graph.arrows(into), Arrows::RIGHT);
    }

    #[test]
    fn a_solid_line_parts_lanes_with_different_arrows_before_a_junction() {
        // Art. 72.2 and 77.1: over the last stretch before a junction a
        // solid line, which no one crosses, parts lanes that lead different
        // ways.
        let (mut graph, arms) = wide_crossroads(200.0);
        let (kerb, inner) = (arms[2].0[0], arms[2].0[1]);
        // By the rule the kerb lane goes on or turns right, and the inner
        // one goes on or turns left.
        assert_eq!(solid_line(&graph, kerb, inner), SOLID_LINE);
        assert_eq!(solid_line(&graph, inner, kerb), SOLID_LINE);
        // Lanes that lead the same ways have a dashed line to the end.
        graph.set_arrows(kerb, Some(Arrows::AHEAD));
        graph.set_arrows(inner, Some(Arrows::AHEAD));
        assert_eq!(solid_line(&graph, kerb, inner), 0.0);
    }

    #[test]
    fn the_solid_line_leaves_most_of_a_short_road_to_move_over_on() {
        let (graph, arms) = wide_crossroads(50.0);
        let (kerb, inner) = (arms[2].0[0], arms[2].0[1]);
        let lane = graph.edge(kerb);
        let long = lane.lane_end() - lane.lane_start();
        let solid = solid_line(&graph, kerb, inner);
        assert!(
            solid > 0.0 && solid <= long / 3.0 + 1e-3,
            "{solid} of {long}"
        );
    }

    #[test]
    fn no_solid_line_parts_a_lane_that_drops_from_the_lane_beside() {
        // Three lanes go on into two: the one by the kerb ends, and its
        // drivers merge into the one beside it up to its end.
        let mut graph = Graph::new();
        let [a, b, c] = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let three = straight(&mut graph, a, b, Lanes::one_way(3)).0;
        straight(&mut graph, b, c, Lanes::one_way(2));
        assert!(ends(&graph, three[0]));
        assert_eq!(solid_line(&graph, three[0], three[1]), 0.0);
        assert_eq!(solid_line(&graph, three[1], three[2]), 0.0);
    }
}
