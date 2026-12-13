//! Trace the kerb across roads and widen just the chosen stretch.

use super::{LEAST_STRETCH, MOST_ROADS, SNAP, Trouble, Upgrade, road_problem};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, MOST_LANES, NodeId, SegmentId};
use crate::town::{Room, Town};
use crate::world::World;
use crate::{budget, editor};
use glam::Vec2;

/// The stretch of one road that gets a lane more by its kerb, in metres
/// along the middle of the road from its `from` end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub segment: SegmentId,
    pub from: f32,
    pub to: f32,
    /// The lanes the road has along the stretch.
    pub lanes: Lanes,
}

/// A lane worked out to be added by the kerb of a stretch of road, from
/// where the player first clicked to where the pointer is, but not added
/// yet.
#[derive(Clone, Debug)]
pub struct AddLane {
    /// What the lane costs, does to the buildings beside the road, and what
    /// is wrong with it. Its `changes` are empty: build it with
    /// `build_add_lane`, which cuts the roads where the lane starts and
    /// ends.
    pub upgrade: Upgrade,
    /// The stretch of each road that gets the lane, in the order the roads
    /// lie along the line. Empty before the first click, when the start and
    /// the end are the same place.
    pub stretches: Vec<Stretch>,
    /// The place on the kerb nearest the pointer, where the lane would end.
    pub anchor: Vec2,
    /// Unit direction across the road from the kerb out into the new lane,
    /// at `anchor`.
    pub outward: Vec2,
    /// Points along the middle of the new lane, from one end to the other.
    pub strip: Vec<Vec2>,
    /// Heights in levels at the anchor, then at each point of the strip.
    pub heights: Vec<f32>,
    /// Whether the new lane runs on into a lane that a road on the line
    /// has by its kerb already, such as one beside a slip road: the lane
    /// is made longer, not added beside it.
    pub extends: bool,
}

impl AddLane {
    /// Whether the lane can be built: it has a stretch of road and nothing
    /// is wrong with it.
    pub fn buildable(&self) -> bool {
        self.upgrade.problem.is_none() && !self.stretches.is_empty()
    }
}

/// How far out from the middle of a road with `lanes` its kerb is on the
/// right, as seen from its `from` end, if `right`, else on the left, m.
pub(super) fn kerb_on(lanes: Lanes, right: bool) -> f32 {
    let (right_kerb, left_kerb) = lanes.kerbs();
    if right { right_kerb } else { left_kerb }
}

/// The road whose side `point` is over: over the road, or over the place
/// beside its kerb where a lane added there would go, or within `reach` of
/// that. Returns the road, how far along its middle the place nearest the
/// pointer is, and whether the pointer is on the right of the road, as seen
/// from its `from` end. Where two roads are in reach, the one whose kerb
/// the pointer is least far beyond is the one.
pub fn road_side_at(graph: &Graph, point: Vec2, reach: f32) -> Option<(SegmentId, f32, bool)> {
    graph
        .live_segments()
        .filter_map(|segment| {
            let road = graph.segment(segment);
            let lanes = road.lanes();
            let most = lanes.half_width() + LANE_WIDTH + reach;
            let (along, apart) = road.centre.nearest_within(point, most)?;
            let across = road.centre.direction_at(along).perp();
            let right = (point - road.centre.point_at(along)).dot(across) >= 0.0;
            let beyond = apart - kerb_on(lanes, right);
            (beyond <= LANE_WIDTH + reach).then_some((segment, along, right, beyond))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(segment, along, right, _)| (segment, along, right))
}

/// One road of the line of roads that a lane is added along.
#[derive(Clone, Copy, Debug)]
struct Link {
    segment: SegmentId,
    /// Whether the road runs against the line: from its `to` end.
    flipped: bool,
    /// How far along the line the road starts, m.
    start: f32,
    length: f32,
}

impl Link {
    /// How far from the end of the road the line comes in by a place is,
    /// given how far it is from its `from` end, or the other way round.
    fn flip(&self, distance: f32) -> f32 {
        if self.flipped {
            self.length - distance
        } else {
            distance
        }
    }

    /// How far along the line a place `along` the middle of the road is.
    fn on_line(&self, along: f32) -> f32 {
        self.start + self.flip(along)
    }

    /// How far along the middle of the road a place `on_line` is.
    fn along(&self, on_line: f32) -> f32 {
        self.flip(on_line - self.start)
    }
}

/// The roads that `first` carries straight on into through nodes where
/// only two roads meet, one after the other, going on from `node`, its end
/// `ahead` of it on the line or behind. Each comes with whether it runs
/// against the line. A road comes in only if `fits`, given it and that,
/// says it may. Stops where the line comes round to a road in `seen`, or
/// at `MOST_ROADS`.
fn walk(
    graph: &Graph,
    first: SegmentId,
    mut node: NodeId,
    ahead: bool,
    seen: &mut Vec<SegmentId>,
    fits: impl Fn(SegmentId, bool) -> bool,
) -> Vec<(SegmentId, bool)> {
    let (mut roads, mut here) = (Vec::new(), first);
    while seen.len() < MOST_ROADS && graph.segments_at(node).len() == 2 {
        let Some(next) = graph.carries_on(node, here) else {
            break;
        };
        let road = graph.segment(next);
        // Ahead, a road that runs with the line leaves the node; behind,
        // it comes to it.
        let flipped = (road.from == node) != ahead;
        if seen.contains(&next) || !fits(next, flipped) {
            break;
        }
        seen.push(next);
        roads.push((next, flipped));
        node = if road.from == node {
            road.to
        } else {
            road.from
        };
        here = next;
    }
    roads
}

/// `first`, and the roads it carries straight on into both ways (see
/// `walk`), in a line from one end to the other that runs the way of
/// `first`. Returns the line, and where `first` is in it.
fn line_through(
    graph: &Graph,
    first: SegmentId,
    fits: impl Fn(SegmentId, bool) -> bool,
) -> (Vec<Link>, usize) {
    let road = graph.segment(first);
    let mut seen = vec![first];
    let ahead = walk(graph, first, road.to, true, &mut seen, &fits);
    let behind = walk(graph, first, road.from, false, &mut seen, &fits);
    let at = behind.len();
    let mut start = 0.0;
    let line = (behind.into_iter().rev())
        .chain([(first, false)])
        .chain(ahead)
        .map(|(segment, flipped)| {
            let length = graph.segment(segment).centre.length();
            let link = Link {
                segment,
                flipped,
                start,
                length,
            };
            start += length;
            link
        })
        .collect();
    (line, at)
}

/// Where a lane added along part of a road `length` long, with `setbacks`
/// inside the junctions at its ends, starts or ends, given `at` metres
/// along it: at an end of the road if that would leave less than `SNAP`
/// of road beyond the junction there.
fn snap(at: f32, length: f32, (start, end): (f32, f32)) -> f32 {
    let (before, after) = (at - start, length - end - at);
    if before.min(after) >= SNAP {
        at
    } else if before < after {
        0.0
    } else {
        length
    }
}

/// The same lanes with one lane more by the kerb: forward if `forward`,
/// else back. Unlike `Lanes::with_lane_by_kerb`, a one-way road gets the
/// lane as one of its own, not as one beside a slip road.
pub(crate) fn one_more(lanes: Lanes, forward: bool) -> Lanes {
    if forward {
        Lanes {
            forward: lanes.forward + 1,
            ..lanes
        }
    } else {
        Lanes {
            backward: lanes.backward + 1,
            ..lanes
        }
    }
}

/// Whether `far`, the road next to `near` along the line, has the lane
/// that would be added to `near` already: its lanes are those of `near`
/// with one more by the kerb, on the `right` side or not of a line whose
/// lanes `forward` get it. Returns whether that lane is one beside slip
/// roads, if it has it.
fn has_the_lane(
    graph: &Graph,
    near: &Link,
    far: &Link,
    forward: bool,
    right: bool,
) -> Option<bool> {
    // Lanes as seen along the line.
    let lanes = |link: &Link| {
        let mut lanes = graph.segment(link.segment).lanes();
        lanes.bus = [false; 2];
        match link.flipped {
            true => Lanes {
                forward: lanes.backward,
                backward: lanes.forward,
                ..lanes
            },
            false => lanes,
        }
    };
    let (near, far) = (lanes(near), lanes(far));
    // Slip road lanes lie by the right kerb of a one-way road.
    let beside_slip = near.backward == 0 && right && far == near.with_lane_by_kerb(true);
    (beside_slip || far == one_more(near, forward)).then_some(beside_slip)
}

/// Plans adding a lane by the kerb of a road, from `start`, where the
/// player first clicked, to `end`, where the pointer is now. `start` picks
/// the road and its side (see `road_side_at`). On a two-way road the side
/// says which way the lane runs: traffic keeps right. A one-way road gets
/// one lane more on the side picked.
///
/// The lane runs along the road to the place on it nearest `end`, and on
/// through plain joins into the roads the road carries straight on into,
/// on the same side as its traffic sees it. It stops before a road that
/// has `MOST_LANES` that way already, or is not the same kind, one-way or
/// two-way. It stops before a road that has the lane already, one more by
/// that kerb, and runs on into it when it reaches it: the lane there is
/// made longer. Where `start` is on a road, not beyond its kerb, and the
/// road has a lane by that kerb that a road next to it lacks, the lane
/// runs on from where that lane ends, the end nearer `start`. Where it starts and ends part way along a
/// road, that road is cut there, unless the cut is near an end of the road (see `snap`); a
/// ramp is not cut, and gets the lane all along. The lane opens beside the
/// old lanes where it starts and merges back into them where it ends.
///
/// With `start` and `end` the same, as before the first click, the plan
/// has no stretch, only the place where the lane would start. `None` if
/// no road is there, or if it has as many lanes that way as a road can.
pub fn plan_add_lane(
    graph: &Graph,
    town: &Town,
    start: Vec2,
    end: Vec2,
    reach: f32,
) -> Option<AddLane> {
    plan_lane(graph, town, start, end, reach, false).ok()
}

/// Plan either kind of extra lane. A bus lane always goes on the
/// traffic's right so the normal lanes keep their positions.
pub fn plan_lane(
    graph: &Graph,
    town: &Town,
    start: Vec2,
    end: Vec2,
    reach: f32,
    bus: bool,
) -> Result<AddLane, &'static str> {
    let (first, along, right) = road_side_at(graph, start, reach).ok_or("Point beside a road")?;
    let road = graph.segment(first);
    let had = road.lanes();
    let two_way = had.backward > 0;
    let right = right || (bus && !two_way);
    if bus {
        super::bus::allowed(graph, first)?;
    }
    // Which way of `first` gets the lane.
    let forward = !two_way || right;
    let fits = |segment: SegmentId, flipped: bool| {
        let lanes = graph.segment(segment).lanes();
        let way = if forward != flipped {
            lanes.forward
        } else {
            lanes.backward
        };
        (lanes.backward > 0) == two_way
            && (two_way || !flipped)
            && way < MOST_LANES
            && (!bus || super::bus::allowed(graph, segment).is_ok())
    };
    if !fits(first, false) {
        return Err("No room for another lane this way");
    }
    let (mut line, at) = line_through(graph, first, fits);
    // Clicked first on a road, on the side of a lane by its kerb that a
    // road next to it on the line lacks, the lane starts where that lane
    // ends (see above).
    let here = line[at].on_line(along);
    let inside = road.centre.nearest(start).1 <= kerb_on(had, right);
    let reserved =
        |link: &Link| graph.segment(link.segment).lanes().bus[usize::from(forward == link.flipped)];
    let lacks = |i: usize| {
        if bus {
            !reserved(&line[i])
        } else {
            has_the_lane(graph, &line[i], &line[at], forward, right).is_some()
        }
    };
    let nearer = (inside && (!bus || reserved(&line[at])))
        .then(|| {
            let behind = (at > 0 && lacks(at - 1)).then(|| (at - 1, line[at].start));
            let ahead = (at + 1 < line.len() && lacks(at + 1))
                .then(|| (at + 1, line[at].start + line[at].length));
            (behind.into_iter().chain(ahead))
                .min_by(|a, b| (a.1 - here).abs().total_cmp(&(b.1 - here).abs()))
        })
        .flatten();
    if bus && reserved(&line[at]) && nearer.is_none() {
        return Err("Already a bus lane · Start beside its end to extend it");
    }
    let (at, begins) = nearer.unwrap_or((at, here));
    // A road on the line that has the lane already is where the new lane
    // runs on into it: the line stops before it. Each end says whether
    // that lane is one beside slip roads, if there is one.
    let joins = |near: &Link, far: &Link| {
        if bus {
            reserved(far).then_some(false)
        } else {
            has_the_lane(graph, near, far, forward, right)
        }
    };
    let ahead =
        (at + 1..line.len()).find_map(|i| joins(&line[i - 1], &line[i]).map(|slip| (i, slip)));
    if let Some((next, _)) = ahead {
        line.truncate(next);
    }
    let behind = (0..at)
        .rev()
        .find_map(|i| joins(&line[i + 1], &line[i]).map(|slip| (i, slip)));
    if let Some((next, _)) = behind {
        line.drain(..=next);
    }
    let ends_at = if start == end {
        begins
    } else {
        (line.iter())
            .map(|link| {
                let (along, apart) = graph.segment(link.segment).centre.nearest(end);
                (link.on_line(along), apart)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(begins, |(on_line, _)| on_line)
    };

    // The stretch of each road along the line between the two, with the
    // road's place in the line.
    let (low, high) = (begins.min(ends_at), begins.max(ends_at));
    let mut stretches: Vec<(&Link, Stretch)> = (line.iter())
        .filter_map(|link| {
            let [a, b] = [low, high].map(|on_line| link.along(on_line).clamp(0.0, link.length));
            let (from, to) = (a.min(b), a.max(b));
            if to <= from {
                return None;
            }
            let (from, to) = if graph.is_ramp(link.segment) {
                (0.0, link.length)
            } else {
                let setbacks = graph.setbacks(link.segment);
                (
                    snap(from, link.length, setbacks),
                    snap(to, link.length, setbacks),
                )
            };
            (to > from).then(|| {
                let had = graph.segment(link.segment).lanes();
                let along = forward != link.flipped;
                let lanes = if bus {
                    let mut widened = had.with_lane_by_kerb(along);
                    widened.bus[usize::from(!along)] = true;
                    widened
                } else {
                    one_more(had, along)
                };
                let segment = link.segment;
                (
                    link,
                    Stretch {
                        segment,
                        from,
                        to,
                        lanes,
                    },
                )
            })
        })
        .collect();

    // The lane runs on into one it reaches at an end of the line. Beside
    // slip roads, it is one of those, so that the lanes line up.
    // Whether a stretch runs to the end of its road at that end of the line.
    let to_the_end = |stretch: Option<&(&Link, Stretch)>, link: &Link, ahead: bool| {
        stretch.is_some_and(|(on, stretch)| {
            on.segment == link.segment
                && if ahead != link.flipped {
                    stretch.to >= link.length
                } else {
                    stretch.from <= 0.0
                }
        })
    };
    let joined = [
        behind.filter(|_| to_the_end(stretches.first(), &line[0], false)),
        ahead.filter(|_| to_the_end(stretches.last(), &line[line.len() - 1], true)),
    ];
    let extends = joined.iter().any(Option::is_some);
    let by_kerb = joined.iter().flatten().any(|&(_, slip)| slip);
    if by_kerb {
        for (_, stretch) in &mut stretches {
            stretch.lanes = graph
                .segment(stretch.segment)
                .lanes()
                .with_lane_by_kerb(true);
        }
    }

    // Which side of each road the lane is on, as seen from its `from` end,
    // and how far out from its middle the kerb there is.
    let side = |link: &Link| {
        let right = right != link.flipped;
        let kerb = kerb_on(graph.segment(link.segment).lanes(), right);
        (if right { 1.0 } else { -1.0 }, kerb)
    };
    let mut heights = vec![0.];
    let mut strip: Vec<Vec2> = (stretches.iter())
        .flat_map(|&(link, stretch)| {
            let (sign, kerb) = side(link);
            let offset = sign * (kerb + LANE_WIDTH / 2.0);
            let mut points =
                (graph.segment(stretch.segment)).line_between(offset, stretch.from, stretch.to);
            if link.flipped {
                points.reverse();
            }
            let road = graph.segment(stretch.segment);
            if graph.is_ramp(stretch.segment) {
                heights.extend(points.iter().map(|&point| {
                    let along = road.centre.nearest(point).0;
                    graph.height(stretch.segment, road.centre.param_at(along))
                }));
            } else {
                heights.resize(
                    heights.len() + points.len(),
                    f32::from(graph.node(road.from).level),
                );
            }
            points
        })
        .collect();
    if bus && !forward {
        strip.reverse();
        heights[1..].reverse();
    }
    let link = (line.iter())
        .find(|link| ends_at <= link.start + link.length)
        .unwrap_or(&line[line.len() - 1]);
    let along = link.along(ends_at).clamp(0.0, link.length);
    let (sign, kerb) = side(link);
    let centre = &graph.segment(link.segment).centre;
    let outward = centre.direction_at(along).perp() * sign;
    let anchor = centre.point_at(along) + outward * kerb;
    heights[0] = graph.height(link.segment, centre.param_at(along));

    let stretches: Vec<Stretch> = stretches.into_iter().map(|(_, stretch)| stretch).collect();
    let length: f32 = stretches
        .iter()
        .map(|stretch| stretch.to - stretch.from)
        .sum();
    let mut upgrade = Upgrade {
        picked: stretches.len(),
        lanes: if nearer.is_some() && extends {
            had
        } else if by_kerb {
            had.with_lane_by_kerb(true)
        } else {
            one_more(had, forward)
        },
        changes: Vec::new(),
        speed_limit: road.speed_limit,
        lines: Vec::new(),
        room: Room::default(),
        cost: 0,
        problem: (start != end && length < LEAST_STRETCH).then_some(Trouble::Short),
    };
    if !stretches.is_empty() {
        let mut trial = graph.clone();
        let (edit, widened) = widen(&mut trial, &stretches);
        upgrade.problem = upgrade.problem.or_else(|| {
            (edit.added_segments.iter()).find_map(|&segment| road_problem(&mut trial, segment))
        });
        upgrade.lines = (widened.iter())
            .map(|&segment| trial.segment(segment).centre.clone())
            .collect();
        upgrade.room = town.make_room(&trial, &edit);
        upgrade.cost = budget::cost(&trial, &edit);
    }
    Ok(AddLane {
        upgrade,
        stretches,
        anchor,
        outward,
        strip,
        heights,
        extends,
    })
}

/// Adds the lane worked out, as one change of the roads. Returns whether it
/// did: not if it cannot be built, or if the budget does not cover it.
/// `Town::make_room_for_roads` then moves and pulls down the buildings in
/// its way.
pub fn build_add_lane(world: &mut World, plan: &AddLane) -> bool {
    plan.buildable()
        && world
            .try_edit(|graph| (widen(graph, &plan.stretches).0, ()))
            .is_some()
}

/// Gives each stretch its new lanes: its road is built again in its place,
/// cut where the stretch starts and ends part way along it, with the old
/// lanes on either side. Returns the change, and the new pieces of road
/// that have the new lanes, in the order of `stretches`.
pub(crate) fn widen(graph: &mut Graph, stretches: &[Stretch]) -> (Edit, Vec<SegmentId>) {
    let mut edit = Edit::default();
    let mut widened = Vec::new();
    for stretch in stretches {
        let road = graph.segment(stretch.segment).clone();
        graph.remove_segment(stretch.segment);
        edit.removed_segments.push(stretch.segment);
        let length = road.centre.length();
        let level = graph.node(road.from).level;
        // Each end of a piece: how far along the old road, the parameter
        // of its curve there, and the node.
        let mut cut = |along: f32, graph: &mut Graph| {
            if along <= 0.0 {
                return (0.0, 0.0, road.from);
            }
            if along >= length {
                return (length, 1.0, road.to);
            }
            let t = road.centre.param_at(along);
            let point = road.curve.point(t);
            let node = graph.add_node_at_level(point.x, point.y, level);
            edit.added_nodes.push(node);
            (along, t, node)
        };
        let from = cut(stretch.from, graph);
        let to = cut(stretch.to, graph);
        let ends = [(0.0, 0.0, road.from), from, to, (length, 1.0, road.to)];
        let old = road.lanes();
        let pieces = ends.windows(2).zip([old, stretch.lanes, old]);
        for (index, (pair, lanes)) in pieces.enumerate() {
            let [(a, ta, na), (b, tb, nb)] = [pair[0], pair[1]];
            if b <= a {
                continue;
            }
            let piece = editor::add_piece(graph, &road, (ta, na), (tb, nb), lanes);
            edit.added_segments.push(piece);
            if index == 1 {
                widened.push(piece);
            }
        }
    }
    (edit, widened)
}
