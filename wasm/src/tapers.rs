//! How the surface of a road looks where it gains or loses width: where a
//! lane starts or ends at the kerb of a road that carries on.
//!
//! A lane that no lane leads into starts empty, and a lane that leads into
//! no lane ends. Where the road carries on there, and the lane lies outside
//! the kerbs of the road it carries on into, the kerb eases across in a
//! smooth S, longer on faster roads. It does so before the lane starts and after
//! it ends: beside the road that has no such lane, and through the room of
//! the junction between the two. So the piece that has the lane is laid
//! kerb to kerb from end to end, and a car in the lane is on the road
//! wherever it is.
//!
//! A road that leaves a fork or joins one is as wide as it is from the
//! start: its width comes in along the sweep of its lanes (see `forks`).
//!
//! All of it is worked out when asked, from the turns at the ends of the
//! road.

use glam::Vec2;
use sim::graph::{Graph, LANE_WIDTH, NodeId, Segment, SegmentId};
use sim::lanes;

use crate::SEAM;

/// In town a lane opens one metre across for every six along the road.
const EASE: f32 = 6.0;
/// The longest step between two points of a strip that eases across, m.
const EASE_STEP: f32 = 2.0;
/// How wide the strip of a lane that eases across is, m: the lane, and a
/// little of what it eases from.
const EASED_WIDTH: f32 = LANE_WIDTH + SEAM;

/// How far across a part of a road is when it is `share` of the way along
/// its ease, as a share of all the way across: a smooth S, level at both
/// ends.
pub(crate) fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// A strip of the surface of a road: a line down its middle, and how wide
/// it is, m.
pub(crate) struct Strip {
    pub points: Vec<Vec2>,
    pub width: f32,
    /// For a strip that eases across beside another road: that road, and
    /// how many of the points, from the first, lie beside it. The rest lie
    /// on the road of the strip.
    beside: Option<(SegmentId, usize)>,
}

impl Strip {
    /// Whether this is the strip of a lane that eases across beside
    /// another road.
    pub fn eases_across(&self) -> bool {
        self.beside.is_some()
    }

    /// The road that the point at `at` lies on or beside, for a strip of
    /// the road `own`.
    pub fn road_at(&self, at: usize, own: SegmentId) -> SegmentId {
        match self.beside {
            Some((road, points)) if at < points => road,
            _ => own,
        }
    }
}

/// The road that another carries on into at one of its ends.
struct Next<'a> {
    id: SegmentId,
    road: &'a Segment,
    /// Whether it starts at the node where the two meet.
    leaves: bool,
    /// Whether its traffic forward drives the same way as that of the
    /// other road.
    same_way: bool,
}

impl<'a> Next<'a> {
    /// The road that `segment` carries on into at `node`, if any.
    fn of(graph: &'a Graph, segment: SegmentId, node: NodeId) -> Option<Self> {
        let id = graph.carries_on(node, segment)?;
        let road = graph.segment(id);
        let leaves = road.from == node;
        Some(Next {
            id,
            road,
            leaves,
            same_way: leaves != (graph.segment(segment).from == node),
        })
    }

    /// Its kerbs as the other road has them: to the right of the lanes
    /// forward of that road, and to the left.
    fn kerbs(&self) -> (f32, f32) {
        let (right, left) = self.road.lanes().kerbs();
        if self.same_way {
            (right, left)
        } else {
            (left, right)
        }
    }

    /// The room that the junction where the two meet takes from it, and
    /// how much of it lies clear of the junctions at its ends, m.
    fn room(&self, graph: &Graph) -> (f32, f32) {
        let (from_start, from_end) = graph.setbacks(self.id);
        let clear = self.road.centre.length() - from_start - from_end;
        let taken = if self.leaves { from_start } else { from_end };
        (taken, clear.max(0.0))
    }
}

/// One lane of the width of a road.
struct Part {
    /// How far to the right of the middle of the road its middle lies, m.
    offset: f32,
    /// Whether it starts or ends at the `from` end of the road, and at the
    /// `to` end.
    eases: [bool; 2],
}

/// The lanes of a road, from the kerb on the right of its lanes forward to
/// the kerb on the left.
fn parts(graph: &Graph, segment: SegmentId) -> Vec<Part> {
    let road = graph.segment(segment);
    let lanes = road.lanes();
    // A lane eases where the road carries on and the lane lies outside
    // the kerbs of the road it carries on into. Inside them the ground is
    // road already, as beside the one lane of a one-way road.
    let eases = |node: NodeId, offset: f32| {
        let kerbs = Next::of(graph, segment, node).map(|next| next.kerbs());
        kerbs.is_some_and(|(right, left)| offset > right || offset < -left)
    };
    let forward = road.forward.iter().enumerate().map(|(lane, &edge)| {
        let offset = lanes.offset(true, lane as u8);
        Part {
            offset,
            eases: [
                eases(road.from, offset) && lanes::starts_empty(graph, edge),
                eases(road.to, offset) && lanes::ends(graph, edge),
            ],
        }
    });
    // The lanes back lie from the middle out to the left kerb, and start
    // where the lanes forward end.
    let backward = road.backward.iter().enumerate().rev();
    let backward = backward.map(|(lane, &edge)| {
        let offset = -lanes.offset(false, lane as u8);
        Part {
            offset,
            eases: [
                eases(road.from, offset) && lanes::ends(graph, edge),
                eases(road.to, offset) && lanes::starts_empty(graph, edge),
            ],
        }
    });
    forward.chain(backward).collect()
}

/// How a road eases at one of its ends.
struct Ease {
    /// How many of its lanes ease, from the kerb on the right and from the
    /// kerb on the left.
    right: usize,
    left: usize,
    /// How far they take to ease across, m. Zero where nothing eases.
    length: f32,
}

impl Ease {
    /// How `parts`, those of a road, ease at its `from` end if `end` is 0,
    /// else at its `to` end, with at most `room` metres to do it in. Only
    /// the lanes by a kerb ease, and never all of them.
    fn at(parts: &[Part], end: usize, room: f32, run: f32) -> Ease {
        let eases = |part: &&Part| part.eases[end];
        let right = parts.iter().take_while(eases).count();
        let left = parts.iter().rev().take_while(eases).count();
        if right + left >= parts.len() {
            return Ease {
                right: 0,
                left: 0,
                length: 0.0,
            };
        }
        let across = right.max(left) as f32 * LANE_WIDTH;
        Ease {
            right,
            left,
            length: (run * across).min(room),
        }
    }

    /// The places in `parts` of the lanes that ease, `count` lanes in all,
    /// each with the side of the road it is on: 1 for the right, -1 for
    /// the left.
    fn eased(&self, count: usize) -> impl Iterator<Item = (usize, f32)> {
        let right = (0..self.right).map(|part| (part, 1.0));
        right.chain((count - self.left..count).map(|part| (part, -1.0)))
    }

    /// The kerbs of a road with kerbs `right` and `left` metres from its
    /// middle, without the lanes that ease.
    fn kerbs(&self, (right, left): (f32, f32)) -> (f32, f32) {
        (
            right - self.right as f32 * LANE_WIDTH,
            left - self.left as f32 * LANE_WIDTH,
        )
    }
}

/// How a road eases at each of its ends. The ease has the room that the
/// junction there takes from the two roads, and a share of the road it
/// lies beside.
fn eases(graph: &Graph, segment: SegmentId, parts: &[Part]) -> [Ease; 2] {
    let road = graph.segment(segment);
    // Allow 42 m per lane at 90 km/h and 56 m at 120 km/h.
    // Leave at least half the clear approach for a taper at the far end.
    let (run, share) = if road.area().outside_town() {
        (road.speed_limit * 0.48, 0.5)
    } else {
        (EASE, 1. / 3.)
    };
    let (from_start, from_end) = graph.setbacks(segment);
    [(road.from, from_start), (road.to, from_end)]
        .into_iter()
        .enumerate()
        .map(|(end, (node, own))| {
            let room = Next::of(graph, segment, node).map_or(0.0, |next| {
                let (taken, clear) = next.room(graph);
                own + taken + share * clear
            });
            Ease::at(parts, end, room, run)
        })
        .collect::<Vec<Ease>>()
        .try_into()
        .unwrap_or_else(|_| unreachable!("a road has two ends"))
}

/// How far a new lane on the next road reaches back beside this road,
/// on the right and left looking away from the node along this road.
pub(crate) fn beside(graph: &Graph, segment: SegmentId, node: NodeId) -> [f32; 2] {
    let Some(next) = Next::of(graph, segment, node) else {
        return [0.; 2];
    };
    let (right, left) = graph.segment(segment).lanes().kerbs();
    let (r, l) = next.kerbs();
    if r <= right && l <= left {
        return [0.; 2];
    }
    let end = usize::from(!next.leaves);
    let ease = &eases(graph, next.id, &parts(graph, next.id))[end];
    let (taken, _) = next.room(graph);
    let reach = (ease.length - taken).max(0.);
    let mut gaps = [ease.right, ease.left].map(|count| if count > 0 { reach } else { 0. });
    if next.leaves {
        gaps.reverse();
    }
    gaps
}

/// From the middle of `segment` to the kerbs of the patch where it meets
/// the junction at `node`, one of its ends: to the kerb on the right of
/// its lanes forward, and to the kerb on the left, m. Less than the road
/// is wide where a lane of it starts or ends there: the kerb of that lane
/// is the edge of the strip that eases it across.
pub(crate) fn kerbs_at(graph: &Graph, segment: SegmentId, node: NodeId) -> (f32, f32) {
    let road = graph.segment(segment);
    let eases = eases(graph, segment, &parts(graph, segment));
    eases[usize::from(road.from != node)].kerbs(road.lanes().kerbs())
}

/// The surface of a piece of road between the junctions at its ends, and a
/// little into them so that no seam shows, as strips: the road itself, kerb
/// to kerb, as one strip. Then, for each lane that starts or ends at an
/// end of it, a strip that eases the lane across: from under the kerb of
/// the road it carries on into, along that road and through the junction,
/// to the place of the lane where the road itself starts.
pub(crate) fn road_strips(graph: &Graph, segment: SegmentId) -> Vec<Strip> {
    let road = graph.segment(segment);
    let length = road.centre.length();
    let (from_start, from_end) = graph.setbacks(segment);
    let (right, left) = road.lanes().kerbs();
    let ends = (
        (from_start - SEAM).max(0.0),
        (length - from_end + SEAM).min(length),
    );
    let mut strips = vec![Strip {
        points: road.line_between((right - left) / 2.0, ends.0, ends.1),
        width: right + left,
        beside: None,
    }];
    tapers(graph, segment, None, |_, _, beside, points| {
        strips.push(Strip {
            points,
            width: EASED_WIDTH,
            beside: Some(beside),
        });
    });
    strips
}

/// The same sweep supplies both the asphalt and its outer kerb. For a
/// sidewalk, follow only the outermost lane and omit the seam at its end.
pub(crate) fn easing_kerbs(
    graph: &Graph,
    segment: SegmentId,
    mut visit: impl FnMut(NodeId, bool, Vec<Vec2>),
) {
    tapers(graph, segment, Some(0.), |node, right, _, points| {
        visit(node, right, points)
    });
}

/// Paint just inside the same outer curve as the asphalt.
pub(crate) fn edge_lines(graph: &Graph, segment: SegmentId, mut visit: impl FnMut(&[Vec2])) {
    tapers(graph, segment, Some(0.5), |_, _, _, points| visit(&points));
}

fn tapers(
    graph: &Graph,
    segment: SegmentId,
    inset: Option<f32>,
    mut emit: impl FnMut(NodeId, bool, (SegmentId, usize), Vec<Vec2>),
) {
    let road = graph.segment(segment);
    let (from_start, from_end) = graph.setbacks(segment);
    let parts = parts(graph, segment);
    let eases = eases(graph, segment, &parts);
    let at_ends = [(road.from, from_start), (road.to, from_end)];
    for (end, (ease, (node, own))) in eases.iter().zip(at_ends).enumerate() {
        let Some(next) = Next::of(graph, segment, node).filter(|_| ease.length > 0.0) else {
            continue;
        };
        // A place `into` metres into this road from the node, or as far
        // back along the other road if less than nothing, and `offset`
        // metres to the right of the lanes forward of this road.
        let place = |into: f32, offset: f32| {
            let (centre, from_node, way) = if into >= 0.0 {
                (&road.centre, end == 0, 1.0)
            } else {
                let way = if next.same_way { 1.0 } else { -1.0 };
                (&next.road.centre, next.leaves, way)
            };
            let at = if from_node {
                into.abs()
            } else {
                centre.length() - into.abs()
            };
            centre.point_at(at) + centre.direction_at(at).perp() * offset * way
        };
        // How far along its ease each point of a strip is, and how far
        // into this road.
        let steps = (ease.length / EASE_STEP).ceil() as usize;
        let shares = (0..=steps).map(|step| step as f32 / steps as f32);
        let along: Vec<(f32, f32)> = shares
            .map(|share| (share, own - ease.length * (1.0 - share)))
            .collect();
        let beside = along.iter().take_while(|(_, into)| *into < 0.0).count();
        let (kerb_right, kerb_left) = next.kerbs();
        // Bridge the opposite edge across both setbacks where a lane
        // changes only one side of the highway.
        if let Some(inset) = inset.filter(|&d| d > 0.)
            && next.road.area().outside_town()
            && graph.segments_at(node).len() == 2
        {
            let (r, l) = road.lanes().kerbs();
            let offset = if ease.right > 0 && l == kerb_left {
                Some(inset - l)
            } else if ease.left > 0 && r == kerb_right {
                Some(r - inset)
            } else {
                None
            };
            if let Some(offset) = offset {
                let (taken, _) = next.room(graph);
                let points = vec![place(-taken, offset), place(own, offset)];
                emit(node, (offset > 0.) == (end == 0), (next.id, 1), points);
            }
        }
        for (part, side) in ease.eased(parts.len()) {
            // From under the kerb of the other road to the place of the
            // lane, and a little wider on the side it comes from, so that
            // no kerb shows between it and the rest of the road.
            if inset.is_some() && part != 0 && part != parts.len() - 1 {
                continue;
            }
            let start = if side > 0.0 { kerb_right } else { kerb_left };
            let (from, to) = (side * (start - LANE_WIDTH / 2.0), parts[part].offset);
            let lap = side * inset.map_or(-SEAM / 2., |d| LANE_WIDTH / 2. - d);
            let eased =
                |&(share, into): &(f32, f32)| place(into, from + (to - from) * smooth(share) + lap);
            let mut points: Vec<Vec2> = along.iter().map(eased).collect();
            if inset.is_none() {
                points.push(place(own + SEAM, to + lap));
            }
            emit(node, (side > 0.) == (end == 0), (next.id, beside), points);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use glam::Vec3;
    use sim::curve::Bezier;
    use sim::graph::Lanes;
    use sim::terrain::Ground;

    use super::*;
    use crate::Sim;
    use crate::forks::tests::{clear_of, lines, reaches, sim_of, slip_road, surface_strips};

    /// The road at `node` with a lane more by its kerb than `lanes`.
    fn wider_road(graph: &Graph, node: NodeId, lanes: Lanes) -> SegmentId {
        let wider = lanes.with_lane_by_kerb(true);
        let mut roads = graph.segments_at(node).into_iter();
        roads
            .find(|&road| graph.segment(road).lanes() == wider)
            .unwrap()
    }

    /// The strips of `road_surfaces()` `width` metres wide that start at
    /// `from` and end at `to`, give or take the seam along the road and
    /// across it.
    fn strips(sim: &Sim, width: f32, from: Vec2, to: Vec2) -> Vec<Vec<Vec2>> {
        let surfaces = sim.road_surfaces();
        let near = |a: Vec3, b: Vec2| a.truncate().distance(b) < 2.0 * SEAM;
        let strips = lines(&surfaces, 3, 2).into_iter();
        strips
            .filter(|(head, _)| head[2] == width)
            .filter(|(_, points)| near(points[0], from) && near(points[points.len() - 1], to))
            .map(|(_, points)| points.iter().map(|point| point.truncate()).collect())
            .collect()
    }

    /// The corners of the patches of `junctions()` at `at`.
    fn corners_at(sim: &Sim, at: Vec2) -> Vec<Vec3> {
        let junctions = sim.junctions();
        let patches = lines(&junctions, 5, 2).into_iter();
        patches
            .filter(|(head, _)| Vec2::new(head[3], head[4]).distance(at) < 0.01)
            .flat_map(|(_, corners)| corners)
            .collect()
    }

    /// A bend to the left of 200 m radius, two lanes one way, with a lane
    /// more on the outside for its last 60 m and a slip road off the end
    /// of it: the graph, the piece before the lane and the piece with it.
    fn bend() -> (Graph, SegmentId, SegmentId) {
        let on_bend = |angle: f32| Vec2::new(200.0 * angle.sin(), -200.0 * (1.0 - angle.cos()));
        let heading = |angle: f32| Vec2::new(angle.cos(), -angle.sin());
        let mut graph = Graph::new();
        let places = [on_bend(-0.9), on_bend(-0.3), Vec2::ZERO, on_bend(0.8)];
        let [a, widens, fork, c] = places.map(|at| graph.add_node(at.x, at.y));
        let far = graph.add_node(130.0, 40.0);
        let lanes = Lanes::one_way(2);
        let arc = |from: usize, to: usize, angle: f32| {
            Bezier::arc_to(places[from], heading(angle), places[to])
        };
        let before = graph.add_segment_with(a, widens, arc(0, 1, -0.9), 14.0, lanes);
        let wider = lanes.with_lane_by_kerb(true);
        let wide = graph.add_segment_with(widens, fork, arc(1, 2, -0.3), 14.0, wider);
        graph.add_segment_with(fork, c, arc(2, 3, 0.0), 14.0, lanes);
        let away = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(130.0, 40.0));
        graph.add_segment_with(fork, far, away, 8.0, Lanes::one_way(1));
        (graph, before, wide)
    }

    /// One lane each way that runs on at the origin into two each way: the
    /// graph, and the wide piece.
    fn widens() -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        let [a, b, c] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 10.0, lanes)
        };
        road(a, b, Lanes::two_way(1));
        let wide = road(b, c, Lanes::two_way(2));
        (graph, wide)
    }

    /// Places to either side of the middle of every lane in `graph`, a
    /// metre apart from where the lane starts to where it ends: nearly
    /// half a lane out, so further than the side of a car in the lane.
    pub(crate) fn sides_of_lanes(graph: &Graph) -> Vec<Vec2> {
        let mut places = Vec::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            for &lane in road.forward.iter().chain(&road.backward) {
                let lane = graph.edge(lane);
                let (from, to) = (lane.lane_start(), lane.lane_end());
                let steps = (to - from).ceil().max(1.0) as usize;
                for step in 0..=steps {
                    let at = from + (to - from) * step as f32 / steps as f32;
                    let middle = lane.path.point_at(at);
                    let across = lane.path.direction_at(at).perp() * (LANE_WIDTH / 2.0 - 0.05);
                    places.extend([middle + across, middle - across]);
                }
            }
        }
        places
    }

    #[test]
    fn every_lane_is_paved_from_where_it_starts_to_where_it_ends() {
        let mut cases: Vec<(String, Graph)> = Vec::new();
        for lanes in [Lanes::one_way(2), Lanes::two_way(2), Lanes::one_way(1)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                cases.push((case, slip_road(lanes, leaving, 0).0));
            }
        }
        cases.push(("a bend".into(), bend().0));
        cases.push(("a road that widens".into(), widens().0));
        for (case, graph) in cases {
            let places = sides_of_lanes(&graph);
            let sim = sim_of(graph);
            let strips = surface_strips(&sim);
            for place in places {
                let clear = clear_of(&strips, place);
                assert!(clear <= 0.0, "{case}: {place} is {clear} m off the road");
            }
        }
    }

    #[test]
    fn the_kerb_eases_across_beside_the_road_before_a_lane_starts_or_after_it_ends() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                let (graph, fork) = slip_road(lanes, leaving, 0);
                let wider = wider_road(&graph, fork, lanes);
                let (kerb, _) = graph.segment(wider).lanes().kerbs();
                let (narrow_kerb, _) = lanes.kerbs();
                // The lane starts 60 m before the slip road leaves, or ends
                // 60 m after it joins, less the room of the junction there:
                // from there on the road with the lane is laid kerb to kerb.
                let (from_start, from_end) = graph.setbacks(wider);
                let side = if leaving { -1.0 } else { 1.0 };
                let node = Vec2::new(side * 60.0, 0.0);
                let whole = node.x - side * from_start.max(from_end);
                let laid = road_strips(&graph, wider);
                assert_eq!(laid[0].width, kerb + graph.segment(wider).lanes().kerbs().1);
                let sim = sim_of(graph);

                // The patch between the two roads is as wide as the road
                // without the lane: the kerb there is that of the lane as
                // it eases across.
                let corners = corners_at(&sim, node);
                assert!(!corners.is_empty(), "{case}");
                let least = corners
                    .iter()
                    .fold(Vec3::INFINITY, |least, &at| least.min(at));
                let most = (corners.iter()).fold(Vec3::NEG_INFINITY, |most, &at| most.max(at));
                assert!(most.y <= narrow_kerb + 0.01, "{case}: {most}");
                let mut strips = surface_strips(&sim);
                let middle = (least.y + most.y) / 2.0;
                let patch = vec![Vec2::new(least.x, middle), Vec2::new(most.x, middle)];
                strips.push((patch, most.y - least.y));

                // The kerb, a metre apart from 45 m before the lane is
                // there to 5 m after, seen from the middle of the lane by
                // the kerb of the road without it.
                let inside = narrow_kerb - LANE_WIDTH / 2.0;
                let kerbs: Vec<Vec2> = (0..=50)
                    .map(|step| {
                        let x = whole + side * (45.0 - step as f32);
                        let reach = reaches(&strips, Vec2::new(x, inside), Vec2::Y);
                        Vec2::new(x, inside + reach)
                    })
                    .collect();
                // Level with the narrow road until 21 m before the lane,
                // level with the wide one where the lane starts, and across
                // in between with no step and no sudden turn.
                for kerb in &kerbs[..=23] {
                    assert!((kerb.y - narrow_kerb).abs() < 0.02, "{case}: {kerb}");
                }
                assert!(kerbs[30].y > narrow_kerb + 0.3, "{case}: {}", kerbs[30]);
                for wide in &kerbs[45..] {
                    assert!((wide.y - kerb).abs() < 0.02, "{case}: {wide}");
                }
                for pair in kerbs.windows(2) {
                    let step = pair[1].y - pair[0].y;
                    assert!((-0.01..0.35).contains(&step), "{case}: a step of {step} m");
                }
                for three in kerbs.windows(3) {
                    let turn = (three[1] - three[0]).angle_to(three[2] - three[1]).abs();
                    assert!(turn < 0.1, "{case}: a turn of {turn}");
                }
            }
        }
    }

    #[test]
    fn a_lane_eases_in_along_the_curve_of_the_road_before_it() {
        let (graph, before, wide) = bend();
        let (road, narrow) = (graph.segment(wide).clone(), graph.segment(before).clone());
        let (start, room) = (graph.setbacks(wide).0, graph.setbacks(before).1);
        let lane = road.lanes().offset(true, 0);
        let sim = sim_of(graph);

        // The lane is there from the start of its piece. It eases in over
        // the 21 m before that: through the room of the junction, and
        // beside the road before it.
        let length = EASE * LANE_WIDTH;
        assert!(start + room < length);
        let place = |road: &sim::graph::Segment, along: f32, offset: f32| {
            road.centre.point_at(along) + road.centre.direction_at(along).perp() * offset
        };
        let tip = narrow.centre.length() - (length - start);
        let strips = strips(
            &sim,
            EASED_WIDTH,
            place(&narrow, tip, lane - LANE_WIDTH),
            place(&road, start, lane),
        );
        assert_eq!(strips.len(), 1);
        // The middle of the lane at each point lies to the outside of the
        // middle of the two roads, and further out than at the one before.
        let out: Vec<f32> = (strips[0].iter())
            .map(|&point| {
                let off = narrow
                    .centre
                    .nearest(point)
                    .1
                    .min(road.centre.nearest(point).1);
                off + SEAM / 2.0
            })
            .collect();
        assert!((out[0] - (lane - LANE_WIDTH)).abs() < 0.05, "{}", out[0]);
        assert!((out[out.len() - 1] - lane).abs() < 0.05);
        for pair in out.windows(2) {
            let step = pair[1] - pair[0];
            assert!((-0.01..0.6).contains(&step), "a step of {step} m");
        }
    }

    #[test]
    fn both_kerbs_ease_across_before_a_two_way_road_widens() {
        let (graph, wide) = widens();
        let start = graph.setbacks(wide).0;
        let sim = sim_of(graph);
        let length = EASE * LANE_WIDTH;
        for side in [1.0, -1.0] {
            let (from, to) = (
                Vec2::new(start - length, side * 0.5 * LANE_WIDTH),
                Vec2::new(start, side * 1.5 * LANE_WIDTH),
            );
            assert_eq!(strips(&sim, EASED_WIDTH, from, to).len(), 1, "{side}");
        }
        for corner in corners_at(&sim, Vec2::ZERO) {
            assert!(corner.y.abs() <= LANE_WIDTH + 0.01, "{corner}");
        }
    }

    #[test]
    fn a_lane_that_starts_inside_the_kerbs_of_the_road_before_does_not_ease_in() {
        // A one-way road with one lane is as wide as two. Here it runs on
        // into two lanes, and back into one.
        let mut graph = Graph::new();
        let [a, b, c, d] = [(-200.0, 0.0), (-40.0, 0.0), (40.0, 0.0), (200.0, 0.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 10.0, lanes)
        };
        road(a, b, Lanes::one_way(1));
        let wide = road(b, c, Lanes::one_way(2));
        road(c, d, Lanes::one_way(1));
        let lanes = graph.segment(wide).forward.clone();
        assert!(lanes.iter().any(|&lane| lanes::starts_empty(&graph, lane)));
        assert!(lanes.iter().any(|&lane| lanes::ends(&graph, lane)));

        // The ground for the lane is road already on both sides of it, so
        // the road keeps its width from end to end.
        for node in [b, c] {
            assert_eq!(kerbs_at(&graph, wide, node), Lanes::one_way(2).kerbs());
        }
        assert_eq!(road_strips(&graph, wide).len(), 1);
    }

    #[test]
    fn a_lane_that_eases_across_beside_a_bridge_has_a_deck_under_it() {
        // A road that bends to the left over a lake of the demo, and gains
        // a lane on the outside of the bend 12 m before the far bank.
        let terrain = sim::terrain::demo();
        let on_bend =
            |angle: f32| Vec2::new(790.0 + 400.0 * angle.sin(), 870.0 + 400.0 * angle.cos());
        let wet = |point: Vec2| terrain.ground_at(point) == Ground::Water;
        let angles = (0..400).map(|step| 0.4 + step as f32 * 0.005);
        let last_wet = angles.rev().find(|&angle| wet(on_bend(angle)));
        let lane_starts = last_wet.expect("a lake under the bend") - 0.03;
        let mut graph = Graph::new();
        graph.set_terrain(terrain.clone());
        let angles = [0.4, lane_starts, 2.4];
        let nodes = angles.map(|angle| graph.add_node(on_bend(angle).x, on_bend(angle).y));
        for (piece, lanes) in [
            (0, Lanes::one_way(2)),
            (1, Lanes::one_way(2).with_lane_by_kerb(true)),
        ] {
            let (from, to) = (angles[piece], angles[piece + 1]);
            let heading = Vec2::new(from.cos(), -from.sin());
            let curve = Bezier::arc_to(on_bend(from), heading, on_bend(to));
            graph.add_segment_with(nodes[piece], nodes[piece + 1], curve, 14.0, lanes);
        }
        let sim = sim_of(graph);
        let bridges = sim.bridges();
        let decks: Vec<(Vec<Vec2>, f32)> = (lines(&bridges, 2, 2).into_iter())
            .map(|(head, points)| {
                (
                    points.iter().map(|point| point.truncate()).collect(),
                    head[1],
                )
            })
            .collect();
        // Every place over water along both edges of the strip that eases
        // the lane across has a deck under it.
        let mut over_water = 0;
        let strips = surface_strips(&sim).into_iter();
        for (points, width) in strips.filter(|(_, width)| *width == EASED_WIDTH) {
            for (at, &point) in points.iter().enumerate() {
                let (before, after) = (at.saturating_sub(1), (at + 1).min(points.len() - 1));
                let across = (points[after] - points[before]).normalize().perp();
                for side in [-1.0, 1.0] {
                    let edge = point + across * side * (width / 2.0 - 0.05);
                    if wet(edge) {
                        let off = clear_of(&decks, edge);
                        assert!(off <= 0.0, "{edge} is {off} m off the deck");
                        over_water += 1;
                    }
                }
            }
        }
        assert!(over_water > 10);
    }
}
