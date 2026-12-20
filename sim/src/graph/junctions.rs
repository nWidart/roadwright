//! Fit the ends of roads together where they meet.

use super::{
    APART_STEP, Arm, EdgeId, Graph, LANE_WIDTH, LEAST_LANE, Lanes, MOST_OF_LANE, NodeId, RUNS_ON,
    SAME_WAY, SIDE_BY_SIDE, STRAIGHT, SegmentId, TAPER, Turn, comfortable_speed, square_room,
};
use crate::curve::{Bezier, Path};
use crate::lanes;
use crate::lanes::Turning;
use std::f32::consts::{PI, TAU};

impl Graph {
    /// Shapes the junctions at `nodes` again, and each node along the roads
    /// that run on from them with the same lanes each way where a road only
    /// runs on: whether drivers turn round there depends on a slip road at
    /// the end of that stretch of road (`lanes::turns_round`). Gives every
    /// node shaped.
    pub(super) fn shape_junctions(&mut self, nodes: &[NodeId]) -> Vec<NodeId> {
        let graph: &Graph = self;
        let mut shaped = nodes.to_vec();
        for &node in nodes {
            for road in graph.segments_at(node) {
                let (passed, end, _) = lanes::stretch(graph, node, road);
                let along = passed.into_iter().chain([end]);
                shaped.extend(along.filter(|&node| graph.segments_at(node).len() == 2));
            }
        }
        shaped.sort();
        shaped.dedup();
        shaped.iter().for_each(|&node| self.shape_junction(node));
        shaped
    }

    /// Works out how much room the junction at `node` takes from each road
    /// that meets there, and the turns through it.
    pub(super) fn shape_junction(&mut self, node: NodeId) {
        // The roads in order round the node, by the angle they leave it at.
        let mut arms: Vec<Arm> = self
            .segments_at(node)
            .into_iter()
            .map(|segment| {
                let road = self.segment(segment);
                let direction = road.direction_from(node);
                let angle = libm::atan2f(direction.y, direction.x);
                (angle, segment, road.lanes().half_width())
            })
            .collect();
        arms.sort_by(|a, b| a.0.total_cmp(&b.0));

        // Where the lanes meet the junction says which leads into which,
        // and how far apart the lanes that are joined lie says how much
        // room the junction takes. So the roads are cut back first as if no
        // lane had to move across, and then again for the lanes as joined.
        let first = self.room_taken(node, &arms, None);
        self.cut_back(node, &arms, &first);
        let mut links = lanes::links(self, node);
        let setbacks = self.room_taken(node, &arms, Some(&links));
        if setbacks != first {
            self.cut_back(node, &arms, &setbacks);
            links = lanes::links(self, node);
        }

        for entry in self.in_edges(node).to_vec() {
            self.turns[entry.0 as usize].clear();
        }
        for (entry, exit) in links {
            let (lane_in, lane_out) = (self.edge(entry), self.edge(exit));
            let (from, to) = (lane_in.lane_end(), lane_out.lane_start());
            let start = lane_in.path.point_at(from);
            let end = lane_out.path.point_at(to);
            let arriving = lane_in.path.direction_at(from);
            let leaving = lane_out.path.direction_at(to);
            let curve = if lane_in.segment == lane_out.segment {
                // Nearly opposite headings can give Bezier::between tiny
                // handles. Keep the same reach as on a straight road, or
                // more where a driver can pull forward to wait.
                let reach = if self.wide_u_turn(entry, exit) {
                    LANE_WIDTH
                } else {
                    start.distance(end) / 3.0
                };
                Bezier([start, start + arriving * reach, end - leaving * reach, end])
            } else {
                let curve = Bezier::between(start, arriving, end, leaving);
                // At a skew junction the tangents can meet right beside
                // one kerb. A tiny handle there makes drivers crawl for
                // the entire crossing. Try sharing the bend more evenly.
                let reach = start.distance(end) / 3.;
                if curve.0[1].distance(start).min(curve.0[2].distance(end)) < reach {
                    let even =
                        Bezier([start, start + arriving * reach, end - leaving * reach, end]);
                    if even.tightest_radius() > curve.tightest_radius() {
                        even
                    } else {
                        curve
                    }
                } else {
                    curve
                }
            };
            let path = Path::along(&curve, 0.0);
            let turn = Turn {
                exit,
                length: path.length(),
                speed: comfortable_speed(curve.tightest_radius()),
                path,
            };
            self.turns[entry.0 as usize].push(turn);
        }
    }

    /// On a road with one lane each way a U-turn swings further into
    /// the junction. At a dead end or a bend it stays tight.
    pub(crate) fn wide_u_turn(&self, entry: EdgeId, exit: EdgeId) -> bool {
        let lane = self.edge(entry);
        lane.segment == self.edge(exit).segment
            && self.segment(lane.segment).lanes() == Lanes::two_way(1)
            && self.is_junction(lane.to)
    }

    /// How much room the junction at `node` takes from each of `arms`, m.
    /// `links` are the lanes joined there; without them, as if no lane had
    /// to move across.
    fn room_taken(
        &self,
        node: NodeId,
        arms: &[Arm],
        links: Option<&[(EdgeId, EdgeId)]>,
    ) -> Vec<f32> {
        let count = arms.len();
        if count < 2 {
            return vec![0.0; count];
        }
        if let Some(room) = self.crossover_room(node, arms) {
            return room;
        }
        // The arm that each arm carries straight on into, and how far the
        // kerb of the lanes between the two moves across the road.
        let on: Vec<Option<(usize, f32)>> = arms
            .iter()
            .map(|&(_, segment, _)| {
                let ahead = self.carries_on(node, segment)?;
                let moved = links.map_or(0.0, |links| {
                    let out = self.kerb_moves(node, segment, ahead, links);
                    out.max(self.kerb_moves(node, ahead, segment, links))
                });
                let place = arms.iter().position(|arm| arm.1 == ahead)?;
                Some((place, moved))
            })
            .collect();
        // Whether the lanes of each arm go straight on through the node,
        // each where it lies.
        let straight_through: Vec<bool> = on
            .iter()
            .map(|on| on.is_some_and(|(_, moved)| moved < STRAIGHT))
            .collect();

        (arms.iter().enumerate())
            .map(|(place, &(angle, segment, half_width))| {
                // The road is cut back to where its kerb meets the kerb of a
                // neighbour, the wider of the two, and a little more for the
                // rounded corner. Between roads in a straight line there is
                // nothing to cut, unless the lanes between them have to
                // move across: then they need room for that.
                let neighbours = [(place + 1) % count, (place + count - 1) % count];
                neighbours
                    .into_iter()
                    .map(|other| {
                        let (other_angle, other_segment, other_half_width) = arms[other];
                        let apart = (other_angle - angle).rem_euclid(TAU);
                        let gap = apart.min(TAU - apart);
                        // A road whose lanes go straight through is not cut
                        // back for a road that peels off beside it, as a
                        // slip road does: that road alone is cut back to
                        // where it comes apart. Where roads split and no
                        // lane goes straight through, each is.
                        let peels_off = straight_through[place] && !straight_through[other];
                        let corner = if gap < SIDE_BY_SIDE && peels_off {
                            0.0
                        } else if gap < SIDE_BY_SIDE {
                            let apart = half_width + other_half_width;
                            self.comes_apart(node, segment, other_segment, apart)
                        } else if gap < PI {
                            square_room(half_width.max(other_half_width)) / libm::tanf(gap / 2.0)
                        } else {
                            0.0
                        };
                        let taper = match on[place] {
                            Some((ahead, moved)) if ahead == other => TAPER * moved,
                            _ => 0.0,
                        };
                        corner.max(taper)
                    })
                    .fold(0.0, f32::max)
            })
            .collect()
    }

    /// Whether `node` is shaped as a crossover (see `junction::is_crossover`):
    /// four one-way roads, where each two opposite round the node are one
    /// road in and one out that carry on into each other, and the roads in
    /// come at each other nearly head-on. Worked out from the shape of the
    /// roads alone, so that it can be asked before the lanes through the
    /// node are laid.
    pub fn crosses_over(&self, node: NodeId) -> bool {
        let roads = self.segments_at(node);
        if roads.len() != 4 || !roads.iter().all(|&road| self.segment(road).is_one_way()) {
            return false;
        }
        let out = |road: SegmentId| self.segment(road).direction_from(node);
        // Round the node, each road's angle worked out once.
        let mut round: Vec<(f32, SegmentId)> = (roads.iter())
            .map(|&road| (libm::atan2f(out(road).y, out(road).x), road))
            .collect();
        round.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pairs = [[round[0].1, round[2].1], [round[1].1, round[3].1]];
        let way_in =
            |[a, b]: [SegmentId; 2]| match (self.comes_into(a, node), self.comes_into(b, node)) {
                (true, false) => Some(a),
                (false, true) => Some(b),
                _ => None,
            };
        let (Some(a), Some(b)) = (way_in(pairs[0]), way_in(pairs[1])) else {
            return false;
        };
        crate::junction::head_on(-out(a), -out(b))
            && (pairs.iter()).all(|&[a, b]| self.carries_on(node, a) == Some(b))
    }

    /// At a crossover (see `crosses_over`) the room each road needs: only as
    /// far as it lies across the other, since no lane turns there. So the
    /// crossover is no wider than the two roads crossing. `None` at any
    /// other node.
    fn crossover_room(&self, node: NodeId, arms: &[Arm]) -> Option<Vec<f32>> {
        if arms.len() != 4 || !self.crosses_over(node) {
            return None;
        }
        // The angle between the two roads, and how far each lies across
        // the other: as far as its far kerb reaches the near kerb of the
        // other.
        let gap = (arms[1].0 - arms[0].0).rem_euclid(PI);
        let crossing = gap.min(PI - gap);
        let room = (0..4).map(|place| {
            let half_width = arms[place].2;
            let other = arms[(place + 1) % 4].2.max(arms[(place + 3) % 4].2);
            other / libm::sinf(crossing) + half_width / libm::tanf(crossing)
        });
        Some(room.collect())
    }

    /// Cuts each of `arms` back from `node` by its setback, or by as much
    /// of each lane as a junction may take (see `Edge::lane_start`).
    fn cut_back(&mut self, node: NodeId, arms: &[Arm], setbacks: &[f32]) {
        for (&(_, segment, _), &setback) in arms.iter().zip(setbacks) {
            let road = &self.segments[segment.0 as usize];
            let (leaving, arriving) = (road.way(road.from == node), road.way(road.to == node));
            for &edge in leaving {
                self.edges[edge.0 as usize].start_trim = setback;
            }
            for &edge in arriving {
                self.edges[edge.0 as usize].end_trim = setback;
            }
        }
    }

    /// The two roads at `node` where one road only runs on through it,
    /// straight or round a bend: no junction and no road end.
    pub fn bend(&self, node: NodeId) -> Option<[SegmentId; 2]> {
        let [a, b] = self.segments_at(node)[..] else {
            return None;
        };
        (self.carries_on(node, a) == Some(b)).then_some([a, b])
    }

    /// The road that `segment` carries straight on into through `node`,
    /// one of its ends: the road there that it runs most smoothly on into,
    /// if that one runs most smoothly on into it too. A road that leaves
    /// beside another, as a slip road does, is not the one: the road it
    /// leaves carries on. Where it splits into two roads that it runs on
    /// into as smoothly as each other, it carries on into neither. Worked
    /// out when asked, so that it is right after any edit.
    pub fn carries_on(&self, node: NodeId, segment: SegmentId) -> Option<SegmentId> {
        let roads = self.segments_at(node);
        // The way a road heads a little way out from the node: a road that
        // peels off beside another leaves in the same direction, and only
        // shows it turns away further out. As far out for each road, so
        // that roads on one bend head the same way, and no further than
        // half way along the shortest.
        let reach = (roads.iter())
            .map(|&road| self.segment(road).centre.length() / 2.0)
            .fold(2.0 * LANE_WIDTH, f32::min);
        let out = |road: SegmentId| {
            let road = self.segment(road);
            let at = if road.from == node {
                reach
            } else {
                road.centre.length() - reach
            };
            (road.centre.point_at(at) - self.node(node).pos).normalize_or_zero()
        };
        let ahead = |from: SegmentId| {
            // The way the road would head past the node if it kept to its
            // line, or to its bend, and how far off that each road it runs
            // on into heads, rad.
            let leaves = self.segment(from).direction_from(node);
            let on = out(from) - 2.0 * out(from).dot(leaves) * leaves;
            let off: Vec<(SegmentId, f32)> = (roads.iter())
                .filter(|&&other| other != from)
                .map(|&other| (other, out(other)))
                .filter(|&(_, out)| on.dot(out) >= RUNS_ON)
                .map(|(other, out)| (other, on.angle_to(out).abs()))
                .collect();
            let least = off.iter().map(|&(_, off)| off).fold(f32::MAX, f32::min);
            let mut nearest = off.iter().filter(|&&(_, off)| off <= least + SAME_WAY);
            match (nearest.next(), nearest.next()) {
                (Some(&(other, _)), None) => Some(other),
                _ => None,
            }
        };
        ahead(segment).filter(|&other| ahead(other) == Some(segment))
    }

    /// How far the kerb of the traffic that runs on from road `from`
    /// through `node` into road `to` moves across the road, m: how far
    /// apart the lanes by the kerb of the two lie. A lane that only leads
    /// on into another road, as into a slip road, or is only led into from
    /// another, is not one of them. A lane that leads straight on into no
    /// road, or that none leads straight on into, is one: where no lane
    /// runs on from the one road into the other, this is how far apart
    /// their lanes by the kerb lie. Zero if either road has no such lane.
    fn kerb_moves(
        &self,
        node: NodeId,
        from: SegmentId,
        to: SegmentId,
        links: &[(EdgeId, EdgeId)],
    ) -> f32 {
        let ahead: Vec<(EdgeId, EdgeId)> = (links.iter().copied())
            .filter(|&(entry, exit)| lanes::turning(self, entry, exit) == Turning::Ahead)
            .collect();
        // How far to the right the first lane from the kerb of `road` lies
        // that is not taken up by a road other than `other`.
        let kerb = |road: SegmentId, other: SegmentId, arriving: bool| {
            let road = self.segment(road);
            let forward = if arriving {
                road.to == node
            } else {
                road.from == node
            };
            let lane = road.way(forward).iter().position(|&lane| {
                let mut joined = (ahead.iter())
                    .filter(|&&(entry, exit)| lane == if arriving { entry } else { exit })
                    .map(|&(entry, exit)| self.edge(if arriving { exit } else { entry }).segment)
                    .peekable();
                joined.peek().is_none() || joined.any(|segment| segment == other)
            })?;
            Some(road.lanes().offset(forward, lane as u8))
        };
        match (kerb(from, to, true), kerb(to, from, false)) {
            (Some(kerb_in), Some(kerb_out)) => (kerb_in - kerb_out).abs(),
            _ => 0.0,
        }
    }

    /// How far from `node` the middle of `segment` first lies `apart` metres
    /// from the middle of `other`, which leaves the node beside it: where
    /// their kerbs part. As far as a junction may reach if they part no
    /// sooner.
    fn comes_apart(&self, node: NodeId, segment: SegmentId, other: SegmentId, apart: f32) -> f32 {
        let (road, other) = (self.segment(segment), &self.segment(other).centre);
        let length = road.centre.length();
        let most = MOST_OF_LANE * length;
        let steps = (most / APART_STEP).ceil() as u32;
        (1..=steps)
            .map(|step| (step as f32 * APART_STEP).min(most))
            .find(|&along| {
                let at = if road.from == node {
                    along
                } else {
                    length - along
                };
                other.nearest(road.centre.point_at(at)).1 >= apart
            })
            .unwrap_or(most)
    }

    /// How long a road would have to be, m, to have room for the junctions
    /// at its ends and `LEAST_LANE` of plain lane between them, measured
    /// down its middle for its shortest lane. Between two junctions each
    /// wants all the room it takes, though no more than one where the roads
    /// meet square on: one at a sharper angle wants more, and they share
    /// what there is. With a junction at one end only, and a dead end or a
    /// road that just carries on at the other, the junction takes as much
    /// of the road as it may (see `Edge::lane_start`). Worked out when
    /// asked, so that it is right after any edit.
    pub fn needs(&self, id: SegmentId) -> f32 {
        let road = self.segment(id);
        // At each end, whether it is a junction, and the most room a
        // junction there may count on.
        let end = |node: NodeId| {
            let junction = self.is_junction(node)
                || (self.segments_at(node).len() == 2 && self.carries_on(node, id).is_none());
            (junction, square_room(self.widest_at(node)))
        };
        let (from, to) = (end(road.from), end(road.to));
        let length = road.centre.length();
        road.edges()
            .map(|lane| {
                let lane = self.edge(lane);
                let ((start, start_most), (end, end_most)) = match lane.from == road.from {
                    true => (from, to),
                    false => (to, from),
                };
                let needs = if start && end {
                    lane.start_trim.min(start_most) + lane.end_trim.min(end_most) + LEAST_LANE
                } else {
                    lane.needs_squeezed()
                };
                needs * length / lane.length
            })
            .fold(0.0, f32::max)
    }

    /// How far the widest road at `node` is from its middle to its kerb, m.
    pub fn widest_at(&self, node: NodeId) -> f32 {
        (self.segments_at(node).into_iter())
            .map(|segment| self.segment(segment).lanes().half_width())
            .fold(0.0, f32::max)
    }
}
