//! How the surface of a road looks where it gains or loses width: where a
//! lane starts or ends at the kerb, and where the spare half of a one-way
//! road with one lane starts or ends at a fork.
//!
//! A lane that no lane leads into starts empty, and a lane that leads into
//! no lane ends. Where the road carries on there, or splits or merges at a
//! fork, the kerb eases across in a smooth S over about 1 in 6, inside the
//! piece that has the lane: for that stretch the piece is laid without the
//! lane, and the lane as a strip that eases from the place of the lane
//! beside it to its own. So no surface lies outside the ground the road
//! was built on.
//!
//! A one-way road with one lane is as wide as a street, with its lane on
//! the right. At a fork only its lane is swept (see `forks`), so where it
//! leaves or joins another road there, its spare half eases in the same
//! way.
//!
//! All of it is worked out when asked, from the turns at the ends of the
//! road.

use glam::Vec2;
use sim::graph::{EdgeId, Graph, LANE_WIDTH, NodeId, SegmentId};
use sim::junction;
use sim::lanes;

use crate::SEAM;

/// How far along the road a part of it takes to ease across, for each
/// metre across: 1 in 6.
const EASE: f32 = 6.0;
/// The most of a piece of road that the ease at one of its ends takes.
const MOST_EASED: f32 = 1.0 / 3.0;
/// The longest step between two points of a strip that eases across, m.
const EASE_STEP: f32 = 2.0;
/// How wide the strip of a part that eases across is, m: the part, and a
/// little of the part it eases from.
const EASED_WIDTH: f32 = LANE_WIDTH + SEAM;

/// A strip of the surface of a road: a line down its middle, and how wide
/// it is, m.
pub(crate) struct Strip {
    pub points: Vec<Vec2>,
    pub width: f32,
}

/// One part of the width of a road: a lane, or the spare half of a one-way
/// road with one lane. Each is a lane wide.
struct Part {
    /// How far to the right of the middle of the road its middle lies, m.
    offset: f32,
    /// Whether it starts or ends at the `from` end of the road, and at the
    /// `to` end.
    eases: [bool; 2],
}

/// The parts of the width of a road, from the kerb on the right of its
/// lanes forward to the kerb on the left.
fn parts(graph: &Graph, segment: SegmentId) -> Vec<Part> {
    let road = graph.segment(segment);
    let lanes = road.lanes();
    let on = |node: NodeId| graph.carries_on(node, segment).is_some();
    // A lane eases where its road carries on, and at a fork, where each
    // lane is laid on its own.
    let eases_at = |node: NodeId| on(node) || junction::is_fork(graph, node);
    let (at_from, at_to) = (eases_at(road.from), eases_at(road.to));
    let forward = road.forward.iter().enumerate().map(|(lane, &edge)| Part {
        offset: lanes.offset(true, lane as u8),
        eases: [
            at_from && lanes::starts_empty(graph, edge),
            at_to && lanes::ends(graph, edge),
        ],
    });
    // The lanes back lie from the middle out to the left kerb, and start
    // where the lanes forward end.
    let backward = road.backward.iter().enumerate().rev();
    let backward = backward.map(|(lane, &edge)| Part {
        offset: -lanes.offset(false, lane as u8),
        eases: [
            at_from && lanes::ends(graph, edge),
            at_to && lanes::starts_empty(graph, edge),
        ],
    });
    let mut parts: Vec<Part> = forward.chain(backward).collect();
    if lanes.backward == 0 && lanes.kind().forward == 1 {
        let leaves = |node: NodeId| junction::is_fork(graph, node) && !on(node);
        parts.push(Part {
            offset: LANE_WIDTH / 2.0 - lanes.kerbs().1,
            eases: [leaves(road.from), leaves(road.to)],
        });
    }
    parts
}

/// How a road eases at one of its ends.
struct Ease {
    /// How many of its parts ease, from the kerb on the right and from the
    /// kerb on the left.
    right: usize,
    left: usize,
    /// How far along the road they take to ease across, m. None where
    /// nothing eases.
    length: f32,
}

impl Ease {
    /// How `parts`, those of a road, ease at its `from` end if `end` is 0,
    /// else at its `to` end, with `room` metres of road between the
    /// junctions at its ends. Only the parts by a kerb ease, and never all
    /// of them.
    fn at(parts: &[Part], end: usize, room: f32) -> Ease {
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
            length: (EASE * across).min(MOST_EASED * room),
        }
    }

    /// The parts that ease, each as its place in `parts` and the place of
    /// the part it eases from: the nearest one that stays.
    fn eased(&self, count: usize) -> impl Iterator<Item = (usize, usize)> {
        let right = (0..self.right).map(|part| (part, self.right));
        let stays = count - 1 - self.left;
        right.chain((stays + 1..count).map(move |part| (part, stays)))
    }

    /// The kerbs of a road with kerbs `right` and `left` metres from its
    /// middle, without the parts that ease.
    fn kerbs(&self, (right, left): (f32, f32)) -> (f32, f32) {
        (
            right - self.right as f32 * LANE_WIDTH,
            left - self.left as f32 * LANE_WIDTH,
        )
    }
}

/// The stretch of a road between the junctions at its ends, as distances
/// along its middle, and how it eases at each end.
fn eases(graph: &Graph, segment: SegmentId, parts: &[Part]) -> ((f32, f32), [Ease; 2]) {
    let (from_start, from_end) = graph.setbacks(segment);
    let (start, end) = (
        from_start,
        graph.segment(segment).centre.length() - from_end,
    );
    let eases = [0, 1].map(|at| Ease::at(parts, at, end - start));
    ((start, end), eases)
}

/// From the middle of `segment` to its kerbs where its surface meets the
/// junction at `node`, one of its ends: to the kerb on the right of its
/// lanes forward, and to the kerb on the left, m. Less than the road is
/// wide where a part of it starts or ends there.
pub(crate) fn kerbs_at(graph: &Graph, segment: SegmentId, node: NodeId) -> (f32, f32) {
    let road = graph.segment(segment);
    let (_, eases) = eases(graph, segment, &parts(graph, segment));
    eases[usize::from(road.from != node)].kerbs(road.lanes().kerbs())
}

/// The surface of a piece of road between the junctions at its ends, and a
/// little into them so that no seam shows, as strips. One strip, kerb to
/// kerb, for a road that keeps its width. Where a part of it starts or ends
/// at an end of the road, the road is laid without that part for a
/// stretch, and the part as a strip that eases across to its place.
pub(crate) fn road_strips(graph: &Graph, segment: SegmentId) -> Vec<Strip> {
    let road = graph.segment(segment);
    let parts = parts(graph, segment);
    let ((start, end), eases) = eases(graph, segment, &parts);
    let surface = |(right, left): (f32, f32), from: f32, to: f32| Strip {
        points: road.line_between((right - left) / 2.0, from, to),
        width: right + left,
    };
    let kerbs = road.lanes().kerbs();
    let ends = [
        (start - SEAM).max(0.0),
        (end + SEAM).min(road.centre.length()),
    ];
    // Where the road is as wide as it is, from the eases in.
    let wide = [start + eases[0].length, end - eases[1].length];
    let whole = [0, 1].map(|at| {
        if eases[at].length > 0.0 {
            wide[at]
        } else {
            ends[at]
        }
    });
    let mut strips = vec![surface(kerbs, whole[0], whole[1])];
    for (at, ease) in eases
        .iter()
        .enumerate()
        .filter(|(_, ease)| ease.length > 0.0)
    {
        // Out from the end of the road if it is the start, else back.
        let out = if at == 0 { 1.0 } else { -1.0 };
        let (narrow, lapped) = (ends[at], wide[at] + out * SEAM);
        let narrow = surface(ease.kerbs(kerbs), narrow.min(lapped), narrow.max(lapped));
        strips.push(narrow);
        let steps = (ease.length / EASE_STEP).ceil();
        for (part, from) in ease.eased(parts.len()) {
            let (from, to) = (parts[from].offset, parts[part].offset);
            // A little wider than the part, on the side it eases from, so
            // that no kerb shows between it and the rest of the road.
            let lap = (from - to).signum() * SEAM / 2.0;
            let place = |along: f32, offset: f32| {
                let across = road.centre.direction_at(along).perp();
                road.centre.point_at(along) + across * (offset + lap)
            };
            let mut points: Vec<Vec2> = (0..=steps as usize)
                .map(|step| {
                    let share = step as f32 / steps;
                    let eased = share * share * (3.0 - 2.0 * share);
                    let along = wide[at] - out * ease.length * (1.0 - share);
                    place(along, from + (to - from) * eased)
                })
                .collect();
            points.push(place(lapped, to));
            strips.push(Strip {
                points,
                width: EASED_WIDTH,
            });
        }
    }
    strips
}

/// The stretch of a lane of a one-way road where the lane is all there, as
/// distances along it: between the junctions at its ends, and clear of
/// where it eases in or out.
pub(crate) fn whole_lane(graph: &Graph, lane: EdgeId) -> (f32, f32) {
    let edge = graph.edge(lane);
    let road = graph.segment(edge.segment);
    let parts = parts(graph, edge.segment);
    let ((start, end), eases) = eases(graph, edge.segment, &parts);
    let eased = |ease: &Ease| {
        let mut eased = ease.eased(parts.len());
        eased.any(|(part, _)| part == usize::from(edge.lane))
    };
    let clear = |ease: &Ease| if eased(ease) { ease.length } else { 0.0 };
    // The same place on the lane as a place on the middle of the road.
    let on_lane = |centre: f32| edge.path.distance_at_param(road.centre.param_at(centre));
    (
        on_lane(start + clear(&eases[0])),
        on_lane(end - clear(&eases[1])),
    )
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use sim::curve::Bezier;
    use sim::graph::Lanes;

    use super::*;
    use crate::Sim;
    use crate::forks::tests::{lines, runs_between, sim_of, slip_road, slip_way};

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

    #[test]
    fn the_kerb_eases_across_where_a_lane_starts_or_ends_beside_a_slip_road() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for leaving in [true, false] {
                let case = format!("{lanes:?}, leaving: {leaving}");
                let (graph, fork) = slip_road(lanes, leaving, 0);
                let wider = wider_road(&graph, fork, lanes);
                let road = graph.segment(wider).clone();
                let (kerb, _) = road.lanes().kerbs();
                let (narrow_kerb, _) = lanes.kerbs();
                // The lane starts 60 m before the slip road leaves, or ends
                // 60 m after it joins, less the room of the junction there.
                let (from_start, from_end) = graph.setbacks(wider);
                let room = road.centre.length() - from_start - from_end;
                let length = (EASE * LANE_WIDTH).min(room / 3.0);
                assert!((15.0..=21.0).contains(&length), "{case}: {length}");
                let side = if leaving { -1.0 } else { 1.0 };
                let tip = side * (60.0 - from_start.max(from_end));
                let in_place = tip - side * length;
                let sim = sim_of(graph);

                // The lane is a strip that eases from the place of the lane
                // beside it, at the tip, to its own place.
                let lane = road.lanes().offset(true, 0);
                let (from, to) = (Vec2::new(tip, lane - LANE_WIDTH), Vec2::new(in_place, lane));
                let strips = strips(&sim, EASED_WIDTH, from, to);
                assert_eq!(strips.len(), 1, "{case}");
                // Its kerb starts level with the narrow road, ends level
                // with the wide one, and moves across with no step between.
                let kerbs: Vec<f32> = (strips[0].iter())
                    .map(|point| point.y + EASED_WIDTH / 2.0)
                    .collect();
                assert!((kerbs[0] - narrow_kerb).abs() < 0.01, "{case}");
                assert!((kerbs[kerbs.len() - 1] - kerb).abs() < 0.01, "{case}");
                for pair in kerbs.windows(2) {
                    let step = pair[1] - pair[0];
                    assert!((0.0..0.6).contains(&step), "{case}: a step of {step} m");
                }

                // For that stretch the road is laid without the lane, and
                // meets the narrow road with no notch.
                let surfaces = sim.road_surfaces();
                let narrow_width = lanes.width();
                let laid_narrow = lines(&surfaces, 3, 2).into_iter().any(|(head, points)| {
                    let ends = [tip, in_place].map(|x| Vec2::new(x, lanes.shift()));
                    let either_way = runs_between(&points, ends[0], ends[1])
                        || runs_between(&points, ends[1], ends[0]);
                    head[2] == narrow_width && either_way
                });
                assert!(laid_narrow, "{case}");
                let corners = corners_at(&sim, Vec2::new(side * 60.0, 0.0));
                assert!(!corners.is_empty(), "{case}");
                for corner in corners {
                    assert!(corner.y <= narrow_kerb + 0.01, "{case}: {corner}");
                }
            }
        }
    }

    #[test]
    fn a_lane_eases_in_along_the_curve_of_a_bend() {
        // A bend to the left of 200 m radius, two lanes one way, with a
        // lane more on the outside for its last 60 m and a slip road off
        // the end of it.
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
        graph.add_segment_with(a, widens, arc(0, 1, -0.9), 14.0, lanes);
        let wider = lanes.with_lane_by_kerb(true);
        let wide = graph.add_segment_with(widens, fork, arc(1, 2, -0.3), 14.0, wider);
        graph.add_segment_with(fork, c, arc(2, 3, 0.0), 14.0, lanes);
        let away = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(130.0, 40.0));
        graph.add_segment_with(fork, far, away, 8.0, Lanes::one_way(1));
        let road = graph.segment(wide).clone();
        let start = graph.setbacks(wide).0;
        let sim = sim_of(graph);

        let lane = wider.offset(true, 0);
        let place = |along: f32, offset: f32| {
            road.centre.point_at(along) + road.centre.direction_at(along).perp() * offset
        };
        let length = (road.centre.length() - start) / 3.0;
        let strips = strips(
            &sim,
            EASED_WIDTH,
            place(start, lane - LANE_WIDTH),
            place(start + length, lane),
        );
        assert_eq!(strips.len(), 1);
        // The middle of the lane at each point lies to the outside of the
        // middle of the road, and further out than at the one before.
        let out: Vec<f32> = (strips[0].iter())
            .map(|&point| road.centre.nearest(point).1 + SEAM / 2.0)
            .collect();
        assert!((out[0] - (lane - LANE_WIDTH)).abs() < 0.05, "{}", out[0]);
        assert!((out[out.len() - 1] - lane).abs() < 0.05);
        for pair in out.windows(2) {
            let step = pair[1] - pair[0];
            assert!((-0.01..0.6).contains(&step), "a step of {step} m");
        }
    }

    #[test]
    fn both_kerbs_ease_across_where_a_two_way_road_widens() {
        // One lane each way runs on into two each way.
        let mut graph = Graph::new();
        let [a, b, c] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 10.0, lanes)
        };
        road(a, b, Lanes::two_way(1));
        let wide = road(b, c, Lanes::two_way(2));
        let start = graph.setbacks(wide).0;
        let sim = sim_of(graph);
        let length = EASE * LANE_WIDTH;
        for side in [1.0, -1.0] {
            let (from, to) = (
                Vec2::new(start, side * 0.5 * LANE_WIDTH),
                Vec2::new(start + length, side * 1.5 * LANE_WIDTH),
            );
            assert_eq!(strips(&sim, EASED_WIDTH, from, to).len(), 1, "{side}");
        }
        for corner in corners_at(&sim, Vec2::ZERO) {
            assert!(corner.y.abs() <= LANE_WIDTH + 0.01, "{corner}");
        }
    }

    #[test]
    fn a_slip_road_is_as_wide_as_its_lane_at_the_fork_and_its_spare_half_eases_in() {
        for leaving in [true, false] {
            let (graph, fork) = slip_road(Lanes::one_way(2), leaving, 0);
            let way = slip_way(&graph, fork);
            let lane = if leaving { way.exit } else { way.entry };
            let edge = graph.edge(lane).clone();
            let slip = graph.segment(edge.segment).clone();
            let (from_start, from_end) = graph.setbacks(edge.segment);
            // Where the slip road comes clear of the road, and where it is
            // as wide as it is, as distances along its middle.
            let length = EASE * LANE_WIDTH;
            let (tip, in_place) = if leaving {
                (from_start, from_start + length)
            } else {
                let end = slip.centre.length() - from_end;
                (end, end - length)
            };
            let place = |along: f32, offset: f32| {
                slip.centre.point_at(along) + slip.centre.direction_at(along).perp() * offset
            };
            let sim = sim_of(graph);
            // Its lane lies half a lane to the right of its middle, and
            // its spare half as far to the left.
            let half = LANE_WIDTH / 2.0;
            let narrow = strips(&sim, LANE_WIDTH, place(tip, half), place(in_place, half));
            let back = strips(&sim, LANE_WIDTH, place(in_place, half), place(tip, half));
            assert_eq!(narrow.len() + back.len(), 1, "leaving: {leaving}");
            let spare = strips(&sim, EASED_WIDTH, place(tip, half), place(in_place, -half));
            assert_eq!(spare.len(), 1, "leaving: {leaving}");
        }
    }

    #[test]
    fn a_lane_that_starts_empty_at_a_fork_where_no_road_carries_on_eases_in() {
        // Two lanes east split into two lanes bearing left and one bearing
        // right. One lane leads onto each road, so the other lane of the
        // road to the left starts empty.
        let lanes = Lanes::one_way(2);
        let mut graph = Graph::new();
        let [start, fork, left, right] = [(-200.0, 0.0), (0.0, 0.0), (200.0, -28.0), (200.0, 28.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 14.0, lanes)
        };
        road(start, fork, lanes);
        let wide = road(fork, left, lanes);
        road(fork, right, Lanes::one_way(1));
        assert!(junction::is_fork(&graph, fork));
        assert_eq!(graph.carries_on(fork, wide), None);
        let piece = graph.segment(wide).clone();
        assert!(lanes::starts_empty(&graph, piece.forward[1]));

        // The road is as wide as the lane by its kerb where it starts...
        let (right, left) = lanes.kerbs();
        assert_eq!(kerbs_at(&graph, wide, fork), (right, left - LANE_WIDTH));
        // ...and its other lane eases in from there.
        let (tip, _) = graph.setbacks(wide);
        let place = |along: f32, offset: f32| {
            piece.centre.point_at(along) + piece.centre.direction_at(along).perp() * offset
        };
        let [kerb, inner] = [0, 1].map(|lane| lanes.offset(true, lane));
        let (from, to) = (place(tip, kerb), place(tip + EASE * LANE_WIDTH, inner));
        let sim = sim_of(graph);
        assert_eq!(strips(&sim, EASED_WIDTH, from, to).len(), 1);
    }

    #[test]
    fn the_arrows_of_a_lane_that_eases_in_start_where_the_lane_is_all_there() {
        let lanes = Lanes::one_way(2);
        let (graph, fork) = slip_road(lanes, true, 0);
        let wider = wider_road(&graph, fork, lanes);
        let road = graph.segment(wider).clone();
        let added = graph.edge(road.forward[0]).clone();
        let length = (added.lane_end() - added.lane_start()) / 3.0;
        let (from, to) = whole_lane(&graph, road.forward[0]);
        assert!((from - (added.lane_start() + length)).abs() < 0.01);
        assert_eq!(to, added.lane_end());
        // The lanes beside it are whole all along.
        let beside = graph.edge(road.forward[1]);
        assert_eq!(
            whole_lane(&graph, road.forward[1]),
            (beside.lane_start(), beside.lane_end())
        );
        let (start, end) = (added.path.point_at(from), added.path.point_at(to));
        let sim = sim_of(graph);
        let arrows = sim.one_way_lanes();
        let found = lines(&arrows, 1, 2).into_iter();
        let found = found.filter(|(_, points)| {
            (points[0].truncate().distance(start) < 0.01)
                && points[points.len() - 1].truncate().distance(end) < 0.01
        });
        assert_eq!(found.count(), 1);
    }
}
