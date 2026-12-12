//! Where a slip road meets the kerb and how far its extra lane runs.

use super::snapping::kerb_toward;
use super::{Anchor, SHORTEST_SLIP_LANE, SLIP_ACCEL, STREET_ROOM};
use crate::graph::{Graph, Lanes, MOST_LANES, NodeId, SLIP_ANGLE, SegmentId, runs_on};
use glam::Vec2;

/// Why a slip road has no lane beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoLane {
    /// The player turned the lane off.
    Off,
    /// The road, or a piece of it that the lane would run on along, has
    /// `MOST_LANES` lanes that way.
    Full,
    /// Too near a junction for a lane of `SHORTEST_SLIP_LANE`.
    NearJunction,
}

/// Where a new one-way road leaves the side of a road, or joins it, as a
/// slip road, and the lane the road gains beside it, if any.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slip {
    pub segment: SegmentId,
    /// Whether the traffic the slip road leaves or joins goes from the
    /// road's `from` end to its `to` end.
    pub forward: bool,
    /// Whether the slip road leaves the road, else joins it.
    pub leaving: bool,
    /// Where the slip road meets the road, as a distance along its middle,
    /// m.
    pub along: f32,
    /// How long the lane beside the slip road is, m, where it has one.
    pub length: f32,
    /// Why the road gains no lane beside the slip road, if it gains none.
    pub no_lane: Option<NoLane>,
}

/// A stretch of one piece of road that the lane beside a slip road runs
/// along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LanePiece {
    pub segment: SegmentId,
    /// Whether the traffic beside the lane goes from the road's `from` end
    /// to its `to` end.
    pub forward: bool,
    /// Where the lane starts and ends on this piece, from the slip road's
    /// end, as distances along the middle of the road, m.
    pub from: f32,
    pub to: f32,
}

impl Slip {
    /// The other side of a two-way road where a slip road already meets it.
    /// The two ramps share a node and run with opposite streams of traffic.
    pub fn opposite(graph: &Graph, node: NodeId) -> Option<Self> {
        let mut roads = graph.segments_at(node);
        roads.sort_by_key(|&id| graph.segment(id).backward.is_empty());
        let [a, b, branch] = roads[..] else {
            return None;
        };
        let ramp = graph.segment(branch);
        if graph.segment(b).backward.is_empty()
            || !ramp.backward.is_empty()
            || graph.carries_on(node, a) != Some(b)
            || !crate::junction::is_fork(graph, node)
        {
            return None;
        }
        // The extra lanes run away from the bend, along the same piece.
        let segment = [a, b].into_iter().find(|&id| {
            runs_on(
                -ramp.direction_from(node),
                graph.segment(id).direction_from(node),
            )
        })?;
        let road = graph.segment(segment);
        let leaving = ramp.to == node;
        Some(Self {
            segment,
            leaving,
            forward: (road.to == node) == leaving,
            along: if road.from == node {
                0.0
            } else {
                road.centre.length()
            },
            length: 0.0,
            no_lane: None,
        })
    }

    /// The pieces of road that the lane beside the slip road runs along,
    /// from the slip road out. The lane lies further along than the slip
    /// road where the traffic it is for comes from that way. It runs on
    /// through junctions where the road carries straight on, as far as its
    /// length, the last of the road, or a one-way road that runs the other
    /// way. None where the slip road has no lane.
    pub fn lane(&self, graph: &Graph) -> Vec<LanePiece> {
        let mut pieces = Vec::new();
        if self.no_lane.is_some() {
            return pieces;
        }
        let (mut segment, mut from) = (self.segment, self.along);
        // Whether the lane runs on towards the road's `to` end.
        let mut onward = self.forward != self.leaving;
        let mut left = self.length;
        loop {
            let road = graph.segment(segment);
            let room = if onward {
                road.centre.length() - from
            } else {
                from
            };
            let run = left.min(room);
            let to = if onward { from + run } else { from - run };
            pieces.push(LanePiece {
                segment,
                // The lane before a slip road off runs back against the
                // traffic; the lane after a slip road on runs with it.
                forward: onward != self.leaving,
                from,
                to,
            });
            left -= run;
            let node = if onward { road.to } else { road.from };
            // Round a loop of road, it would come back to where it started.
            let Some(next) = (left > 0.0)
                .then(|| graph.carries_on(node, segment))
                .flatten()
                .filter(|next| pieces.iter().all(|piece| piece.segment != *next))
            else {
                return pieces;
            };
            let next_road = graph.segment(next);
            onward = next_road.from == node;
            // A one-way road that runs the other way has no lanes for it.
            if next_road.way(onward != self.leaving).is_empty() {
                return pieces;
            }
            from = if onward {
                0.0
            } else {
                next_road.centre.length()
            };
            segment = next;
        }
    }

    /// The point where the lane beside the slip road starts or ends, away
    /// from the slip road, if it has a lane.
    pub fn lane_end(&self, graph: &Graph) -> Option<Vec2> {
        let last = *self.lane(graph).last()?;
        Some(graph.segment(last.segment).centre.point_at(last.to))
    }

    /// Where the slip road meets the kerb of the road.
    pub fn kerb(&self, graph: &Graph) -> Vec2 {
        let point = graph.segment(self.segment).centre.point_at(self.along);
        let right = point + self.heading(graph).perp();
        kerb_toward(graph, self.segment, self.along, right)
    }

    /// The direction of the traffic that the slip road leaves or joins,
    /// where it meets it.
    pub(super) fn heading(&self, graph: &Graph) -> Vec2 {
        let ahead = graph.segment(self.segment).centre.direction_at(self.along);
        if self.forward { ahead } else { -ahead }
    }
}

/// The traffic on the road at `anchor` that a one-way road with `lanes`
/// would leave or join as a slip road, travelling `travel` at the anchor with
/// its other end at `other`: the traffic that runs within `SLIP_ANGLE` of
/// the road and has `other` on its right. The extra lane is worked out later.
pub(super) fn slip_way(
    graph: &Graph,
    anchor: Anchor,
    travel: Vec2,
    other: Vec2,
    lanes: Lanes,
    leaving: bool,
) -> Option<Slip> {
    if lanes.backward != 0 {
        return None;
    }
    let travel = travel.try_normalize()?;
    let point = anchor.point(graph);
    let fits = |heading: Vec2| {
        heading.perp().dot(other - point) > 0.0
            && heading.dot(travel) >= libm::cosf(SLIP_ANGLE.to_radians())
    };
    match anchor {
        Anchor::Free(_) => None,
        Anchor::Node(node) => Slip::opposite(graph, node)
            .filter(|slip| slip.leaving == leaving && fits(slip.heading(graph))),
        Anchor::Road { segment, along } => {
            let road = graph.segment(segment);
            let ahead = road.centre.direction_at(along);
            let forward = [(true, ahead), (false, -ahead)]
                .into_iter()
                .find(|&(forward, heading)| !road.way(forward).is_empty() && fits(heading))?
                .0;
            Some(Slip {
                segment,
                along,
                forward,
                leaving,
                length: 0.0,
                no_lane: None,
            })
        }
    }
}

/// The slip road that a one-way road with `lanes` would be at `anchor`, as
/// `slip_way` finds it, with the lane beside it: before it if `leaving`,
/// else after it. The lane is as long as it takes to slow down or speed up
/// from the road's speed, but keeps clear of the junction at the road's end.
/// Where the road has no room for the lane, the slip road has none.
pub(super) fn slip_at(
    graph: &Graph,
    anchor: Anchor,
    travel: Vec2,
    other: Vec2,
    leaving: bool,
    lanes: Lanes,
) -> Option<Slip> {
    let mut slip = slip_way(graph, anchor, travel, other, lanes, leaving)?;
    let road = graph.segment(slip.segment);
    let speed = road.speed_limit;
    slip.length = (speed * speed / (2.0 * SLIP_ACCEL)).max(SHORTEST_SLIP_LANE);
    // A cut for the lane on the other side can serve both lanes.
    // Allow for rounding when the road was cut from a curve.
    if let Anchor::Node(node) = anchor
        && let Some(inner) = graph.carries_on(node, slip.segment)
        && (SHORTEST_SLIP_LANE - 0.1..=slip.length + 0.1).contains(&road.centre.length())
    {
        let inner = graph.segment(inner);
        let other_lanes = inner.way((inner.to == node) == leaving).len();
        if road.way(!slip.forward).len() > other_lanes {
            slip.length = road.centre.length();
            if road.way(slip.forward).len() >= MOST_LANES as usize {
                slip.no_lane = Some(NoLane::Full);
            }
            return Some(slip);
        }
    }
    // The lane ends clear of the junctions on either side of where it ends,
    // so that a piece of road fits in between. Each try ends it before the
    // junction it was too near, so a few tries are enough.
    for _ in 0..8 {
        let lane = slip.lane(graph);
        let last = lane[lane.len() - 1];
        let length = graph.segment(last.segment).centre.length();
        let ahead = if last.to >= last.from {
            length - last.to
        } else {
            last.to
        };
        let behind = (last.to - last.from).abs();
        // A little to spare, so that a lane that ends just clear stays clear.
        let spare = 0.5;
        let short = if lane.len() > 1 && behind < STREET_ROOM {
            behind + STREET_ROOM + spare
        } else if ahead < STREET_ROOM - 0.01 {
            STREET_ROOM - ahead + spare
        } else {
            break;
        };
        let reached: f32 = lane.iter().map(|piece| (piece.to - piece.from).abs()).sum();
        slip.length = (reached - short).max(0.0);
        if slip.length == 0.0 {
            break;
        }
    }
    // Every piece of road that the lane runs along gains a lane.
    let full = |piece: &LanePiece| {
        let lanes = graph.segment(piece.segment).way(piece.forward).len();
        lanes >= MOST_LANES as usize
    };
    if slip.lane(graph).iter().any(full) {
        slip.no_lane = Some(NoLane::Full);
    } else if slip.length < SHORTEST_SLIP_LANE {
        slip.no_lane = Some(NoLane::NearJunction);
    }
    Some(slip)
}
