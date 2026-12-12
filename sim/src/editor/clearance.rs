//! Check crossings and room for junctions, bridges and short roads.

use super::build::build_with;
use super::snapping::{arms, narrowest};
use super::{
    Anchor, BESIDE_SPACING, Crossing, MIN_ANGLE, MIN_LENGTH, MIN_RADIUS, Plan, Problem, Slip, TOUCH,
};
use crate::curve::Path;
use crate::elevation;
use crate::elevation::{Meeting, RAMP_LENGTH};
use crate::graph::{Graph, Lanes, NodeId, SegmentId, roomy_length};
use crate::terrain::{Ground, LONGEST_BRIDGE};
use glam::Vec2;

fn joins(graph: &Graph, anchor: Anchor, segment: SegmentId) -> bool {
    match anchor {
        Anchor::Free(_) => false,
        Anchor::Node(node) => {
            let road = graph.segment(segment);
            road.from == node || road.to == node
        }
        Anchor::Road {
            segment: joined, ..
        } => joined == segment,
    }
}

/// Where a road along `line` from `start` to `end` crosses others: the
/// junctions it makes, the roads it passes over or under, and the first
/// place it would run into the side of one. `height_at` is how high the
/// road is at each parameter of `line`, in levels.
pub(super) fn crossings(
    graph: &Graph,
    line: &Path,
    [start, end]: [Anchor; 2],
    height_at: impl Fn(f32) -> f32,
) -> (Vec<Crossing>, Vec<Crossing>, Option<Vec2>) {
    let length = line.length();
    let height = |along: f32| height_at(line.param_at(along));
    let (mut found, mut passes, mut clash) = (Vec::new(), Vec::new(), None);
    let mut sort =
        |crossing: Crossing, other: f32| match elevation::meeting(height(crossing.along), other) {
            Meeting::Join(level) => found.push(Crossing { level, ..crossing }),
            Meeting::Pass => passes.push(Crossing {
                level: other.round() as i8,
                ..crossing
            }),
            Meeting::Clash => {
                clash.get_or_insert(crossing.point);
            }
        };
    // Junctions and road ends the road runs through, away from its own ends.
    for node in graph.live_nodes() {
        let point = graph.node(node).pos;
        let Some((along, _)) = line.nearest_within(point, TOUCH) else {
            continue;
        };
        if along >= TOUCH && length - along >= TOUCH {
            let crossing = Crossing {
                on: Anchor::Node(node),
                along,
                point,
                level: 0,
            };
            sort(crossing, graph.node(node).level as f32);
        }
    }
    for segment in graph.live_segments() {
        let road = graph.segment(segment);
        let road_length = road.centre.length();
        for (along, along_road) in line.crossings(&road.centre) {
            let at_start = along < TOUCH && joins(graph, start, segment);
            let at_end = length - along < TOUCH && joins(graph, end, segment);
            // At an end of the road crossed, it is the node there.
            let at_node = along_road < TOUCH || road_length - along_road < TOUCH;
            if !at_start && !at_end && !at_node {
                let t = road.centre.param_at(along_road);
                let crossing = Crossing {
                    on: Anchor::Road {
                        segment,
                        along: along_road,
                    },
                    along,
                    point: road.curve.point(t),
                    level: 0,
                };
                sort(crossing, graph.height(segment, t));
            }
        }
    }
    found.sort_by(|a, b| a.along.total_cmp(&b.along));
    passes.sort_by(|a, b| a.along.total_cmp(&b.along));
    (found, passes, clash)
}

/// A slip road can still be pulling away when a change of width or a
/// ramp on the opposite kerb cuts the road it follows. Stop at any other
/// junction. Only the through road counts towards how long they overlap.
fn through_fork(
    graph: &Graph,
    node: NodeId,
    road: SegmentId,
    leaving: bool,
) -> Option<(SegmentId, Option<SegmentId>)> {
    let next = graph.carries_on(node, road)?;
    if graph.is_ramp(next) || graph.segment(next).backward.is_empty() {
        return None;
    }
    if !graph.is_junction(node) {
        return Some((next, None));
    }
    let other = Slip::opposite(graph, node)?;
    if other.segment != road || other.leaving != leaving {
        return None;
    }
    let ramp = graph
        .segments_at(node)
        .into_iter()
        .find(|&id| id != road && id != next);
    Some((next, ramp))
}

/// What stops `plan` being built. `forked` are the roads it is in a fork
/// with at its start and at its end.
pub(super) fn problem(
    graph: &Graph,
    plan: &Plan,
    lanes: Lanes,
    forked: [&[SegmentId]; 2],
) -> Option<Problem> {
    let length = plan.line.length();
    if length < MIN_LENGTH || (!plan.start.is_free() && plan.start == plan.end) {
        return Some(Problem::TooShort { length });
    }

    if plan.radius < MIN_RADIUS - 0.5 {
        return Some(Problem::TooTight {
            at: plan.line.point_at(length / 2.0),
            radius: plan.radius,
        });
    }

    // Only the stretch that climbs is a ramp.
    let [from, to] = plan.levels;
    let needs = (to - from).abs() as f32 * RAMP_LENGTH;
    let ramp = plan.ramp.map(|t| plan.line.distance_at_param(t));
    if ramp[1] - ramp[0] < needs {
        return Some(Problem::Steep {
            at: plan.line.point_at((ramp[0] + ramp[1]) / 2.0),
            length: ramp[1] - ramp[0],
            needs,
        });
    }
    if let Some(at) = plan.clash {
        return Some(Problem::Clash { at });
    }

    if let Some(problem) = ground_problem(graph, plan) {
        return Some(problem);
    }

    // Angles at every junction the road would make.
    let shallow = |at: Vec2, degrees: Option<f32>| {
        degrees
            .filter(|&degrees| degrees < MIN_ANGLE)
            .map(|degrees| Problem::TooShallow { at, degrees })
    };
    let at_crossing = plan.crossings.iter().find_map(|crossing| {
        let direction = plan.line.direction_at(crossing.along);
        let roads = arms(graph, crossing.on);
        let degrees = narrowest(&roads, direction).zip(narrowest(&roads, -direction));
        shallow(crossing.point, degrees.map(|(ahead, back)| ahead.min(back)))
    });
    if let Some(problem) = shallow(plan.curve.start(), plan.leaves_at)
        .or(shallow(plan.curve.end(), plan.meets_at))
        .or(at_crossing)
    {
        return Some(problem);
    }

    // How far apart the middles of the new road and `segment` have to be for
    // the two to lie side by side, kerb to kerb.
    let half_width = |segment: SegmentId| graph.segment(segment).lanes().half_width();
    let apart = |segment: SegmentId| lanes.half_width() + half_width(segment);
    // A raised end would stand on the road it is over, and the end of a
    // ramp would block the road it passes.
    let over_road = plan.passes.iter().find(|pass| {
        let clear = match pass.on {
            Anchor::Road { segment, .. } => apart(segment),
            Anchor::Node(node) => graph
                .segments_at(node)
                .into_iter()
                .map(apart)
                .fold(0.0, f32::max),
            Anchor::Free(_) => 0.0,
        };
        pass.along.min(length - pass.along) < clear
    });
    if let Some(pass) = over_road {
        return Some(Problem::OverRoad { at: pass.point });
    }

    // Running beside another road so close that the two overlap, away from
    // the junctions with it and from where it passes over or under it: near
    // one, two roads at the sharpest angle allowed are that close anyway.
    let mut junctions: Vec<f32> = plan
        .crossings
        .iter()
        .chain(&plan.passes)
        .map(|crossing| crossing.along)
        .collect();

    if !plan.start.is_free() {
        junctions.push(0.0);
    }
    if !plan.end.is_free() {
        junctions.push(length);
    }
    let sin_min_angle = libm::sinf(MIN_ANGLE.to_radians());
    let steps = (length / BESIDE_SPACING).ceil() as u32;
    let places: Vec<(f32, Vec2)> = (0..=steps)
        .map(|step| length * step as f32 / steps as f32)
        .map(|along| (along, plan.line.point_at(along)))
        .collect();
    let beside = |segment: SegmentId, point: Vec2| {
        graph
            .segment(segment)
            .centre
            .nearest_within(point, apart(segment))
            .is_some()
    };
    // A road in a fork starts out beside the others, and may stay beside
    // each until it first comes clear of it.
    let mut together = Vec::new();
    for (end, branches) in forked.into_iter().enumerate() {
        let leaving = end == 0;
        for &segment in branches {
            let slip = plan
                .slips
                .iter()
                .find(|slip| slip.leaving == leaving && slip.segment == segment);
            let mut roads = vec![segment];
            let mut ramps = Vec::new();
            let mut forward = slip.map(|slip| slip.forward == leaving);
            let mut clear = |&(along, point): &(f32, Vec2)| {
                if !roads.iter().any(|&id| beside(id, point)) {
                    return Some(along);
                }
                let id = *roads.last().unwrap();
                let road = graph.segment(id);
                let node = if forward? { road.to } else { road.from };
                if graph.node(node).pos.distance(point) <= apart(id)
                    && let Some((next, ramp)) = through_fork(graph, node, id, leaving)
                    && !roads.contains(&next)
                {
                    roads.push(next);
                    ramps.extend(ramp);
                    forward = Some(graph.segment(next).from == node);
                }
                None
            };
            let span = if leaving {
                places.iter().find_map(&mut clear).map(|to| (0.0, to))
            } else {
                places
                    .iter()
                    .rev()
                    .find_map(&mut clear)
                    .map(|from| (from, length))
            };
            if let Some((from, to)) = span {
                together.extend(roads.into_iter().chain(ramps).map(|id| (id, from, to)));
            }
        }
    }
    let alongside = places.into_iter().find_map(|(along, point)| {
        graph.live_segments().find_map(|segment| {
            let clear = apart(segment) / sin_min_angle;
            let near_junction = junctions
                .iter()
                .any(|junction| (along - junction).abs() < clear);
            let in_fork = together
                .iter()
                .any(|&(road, from, to)| road == segment && (from..=to).contains(&along));
            (!near_junction && !in_fork && beside(segment, point))
                .then_some(Problem::Beside { at: point })
        })
    });
    alongside.or_else(|| {
        may_be_short(graph, plan, lanes)
            .then(|| short_between_junctions(graph, plan, lanes))
            .flatten()
    })
}

/// Whether some piece of road might be too short for the junctions at its
/// ends once `plan` is built: a piece of the new road, of a road it cuts,
/// or a road at a junction it joins. Only then is it worth building the
/// plan on a copy of the roads to find out. Each piece is measured by its
/// shortest lane, against the length that always has room
/// (`graph::roomy_length`) for the widest road there.
fn may_be_short(graph: &Graph, plan: &Plan, lanes: Lanes) -> bool {
    let ends = [plan.start, plan.end];
    let anchors: Vec<Anchor> = (plan.crossings.iter().map(|crossing| crossing.on))
        .chain(ends)
        .collect();
    let mut cuts: Vec<(SegmentId, f32)> = (anchors.iter())
        .filter_map(|&on| match on {
            Anchor::Road { segment, along } => Some((segment, along)),
            _ => None,
        })
        .collect();
    cuts.sort_by_key(|cut| cut.0);
    let joined: Vec<SegmentId> = (anchors.iter())
        .flat_map(|&on| match on {
            Anchor::Node(node) => graph.segments_at(node),
            _ => Vec::new(),
        })
        .collect();
    let mut nodes: Vec<NodeId> = (cuts.iter().map(|cut| cut.0))
        .chain(joined.iter().copied())
        .flat_map(|segment| {
            let road = graph.segment(segment);
            [road.from, road.to]
        })
        .collect();
    nodes.sort();
    nodes.dedup();
    let widest = (nodes.into_iter())
        .map(|node| graph.widest_at(node))
        .fold(lanes.half_width(), f32::max);
    let roomy = roomy_length(widest);

    // How much of the length of the middle of a road its shortest lane is.
    let lane_share = |segment: SegmentId| {
        let road = graph.segment(segment);
        let shortest = road.edges().map(|lane| graph.edge(lane).length);
        shortest.fold(f32::INFINITY, f32::min) / road.centre.length()
    };
    // Whether any piece between `cuts` along a road `length` m long, each
    // cut as how far along the road it is, is short.
    let any_short = |mut cuts: Vec<f32>, length: f32, share: f32| {
        cuts.sort_by(f32::total_cmp);
        let ends: Vec<f32> = [0.0].into_iter().chain(cuts).chain([length]).collect();
        ends.windows(2)
            .any(|pair| (pair[1] - pair[0]) * share < roomy)
    };
    // The node where a road starts to climb cuts it too.
    let ramp_ends = plan
        .ramp_ends()
        .map(|(t, _)| plan.line.distance_at_param(t));
    let own_cuts = plan.crossings.iter().map(|crossing| crossing.along);
    let own_share = (1.0 - lanes.half_width() / plan.radius).max(0.0);
    any_short(
        own_cuts.chain(ramp_ends).collect(),
        plan.line.length(),
        own_share,
    ) || cuts.chunk_by(|a, b| a.0 == b.0).any(|cuts| {
        let segment = cuts[0].0;
        let length = graph.segment(segment).centre.length();
        let along = cuts.iter().map(|cut| cut.1).collect();
        any_short(along, length, lane_share(segment))
    }) || (joined.iter())
        .any(|&segment| lane_share(segment) * graph.segment(segment).centre.length() < roomy)
}

/// What stops `plan` being built for want of room between junctions: a
/// piece of road shorter than the junctions at its ends need (see
/// `Graph::needs`). That is a piece of the new road, a piece of a road it
/// cuts, or a road at a junction it joins that now needs more. A road that
/// was short already and needs no more is no problem. Built on a copy of
/// the roads to find out.
fn short_between_junctions(graph: &Graph, plan: &Plan, lanes: Lanes) -> Option<Problem> {
    let mut trial = graph.clone();
    let (edit, _) = build_with(&mut trial, plan, 1.0, lanes);
    let mut roads: Vec<SegmentId> = (edit.added_segments.iter())
        .flat_map(|&segment| {
            let road = trial.segment(segment);
            [trial.segments_at(road.from), trial.segments_at(road.to)].concat()
        })
        .collect();
    roads.sort();
    roads.dedup();
    roads.into_iter().find_map(|segment| {
        let road = trial.segment(segment);
        let (length, needs) = (road.centre.length(), trial.needs(segment));
        let short = length < needs - 1e-3;
        let no_worse = || graph.segment_is_live(segment) && needs <= graph.needs(segment) + 1e-3;
        (short && !no_worse()).then(|| Problem::ShortPiece {
            at: road.centre.point_at(length / 2.0),
            length,
            needs,
        })
    })
}

/// What is wrong with the ground under a planned road.
fn ground_problem(graph: &Graph, plan: &Plan) -> Option<Problem> {
    let terrain = graph.terrain();
    if let Some(at) = terrain.locked_under(&plan.line) {
        return Some(Problem::LockedTile { at });
    }
    if let Some(at) = terrain.rock_under(&plan.line) {
        return Some(Problem::Rock { at });
    }
    let ends = [plan.curve.start(), plan.curve.end()];
    let crossings = plan.crossings.iter().map(|crossing| crossing.point);
    let mut junctions = ends.into_iter().chain(crossings);
    if let Some(at) = junctions.find(|&point| terrain.ground_at(point) == Ground::Water) {
        return Some(Problem::JoinsOverWater { at });
    }
    plan.bridges
        .iter()
        .find(|(from, to)| to - from > LONGEST_BRIDGE)
        .map(|&(from, to)| Problem::LongBridge {
            at: plan.line.point_at((from + to) / 2.0),
            length: to - from,
        })
}
