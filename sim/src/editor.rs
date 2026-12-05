//! Building roads.
//!
//! Drawing a road is two steps that share one piece of code. `plan` works out
//! the road that the pointer asks for: what its ends attach to, its shape,
//! where it crosses other roads, and whether it can be built. `build` makes a
//! plan real. The preview shown while the pointer moves is a plan, so what is
//! shown is what gets built.
//!
//! The rules that keep building pleasant:
//! - The pointer sticks to junctions and roads only when it is close, and
//!   never to something that could not be built.
//! - A road that continues another leaves it in the same direction, as an
//!   arc. Asking for a straight road, or pointing too far round, gives a
//!   straight one instead of a refusal.
//! - A road drawn across others makes a junction with each.
//! - A plan that cannot be built says exactly why and where.

use std::fmt;

use glam::Vec2;

use crate::curve::{Bezier, Path};
use crate::graph::{Edit, Graph, LANE_WIDTH, NodeId, SegmentId};
use crate::terrain::{Ground, LONGEST_BRIDGE};
use crate::world::World;

/// Shortest piece of road between two junctions, m: about the room a
/// junction of two streets and one waiting car take up.
pub const MIN_LENGTH: f32 = 12.0;
/// Tightest bend, as the radius of the middle of the road, m.
pub const MIN_RADIUS: f32 = 10.0;
/// Sharpest angle at which two roads may meet, degrees.
pub const MIN_ANGLE: f32 = 20.0;
/// A straight road leaving another turns to the nearest multiple of this
/// angle from it when it is within `ANGLE_PULL`, degrees.
const ANGLE_STEP: f32 = 45.0;
const ANGLE_PULL: f32 = 5.0;
/// A road that continues another within this angle of straight on is made
/// exactly straight, degrees.
const STRAIGHT_ON: f32 = 6.0;
/// A crossing this close to an end of the new road, m, with a road that the
/// end joins anyway, is that join and not a crossing.
const TOUCH: f32 = 1.0;
/// Spacing of the points at which a new road is checked for running beside
/// another, m.
const BESIDE_SPACING: f32 = 4.0;
/// How far from a junction two roads at the sharpest allowed angle are a lane
/// apart, m. Closer in than this they are expected to be close.
const BESIDE_CLEAR: f32 = 11.0;

/// What an end of a road is attached to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Anchor {
    /// Open ground.
    Free(Vec2),
    /// An existing junction or road end.
    Node(NodeId),
    /// Part way along an existing road, `along` metres from its start down
    /// the middle. Building here cuts that road in two.
    Road { segment: SegmentId, along: f32 },
}

impl Anchor {
    pub fn point(&self, graph: &Graph) -> Vec2 {
        match *self {
            Anchor::Free(point) => point,
            Anchor::Node(node) => graph.node(node).pos,
            Anchor::Road { segment, along } => {
                let road = graph.segment(segment);
                road.curve.point(road.centre.param_at(along))
            }
        }
    }

    fn is_live(&self, graph: &Graph) -> bool {
        match *self {
            Anchor::Free(_) => true,
            Anchor::Node(node) => graph.node_is_live(node),
            Anchor::Road { segment, .. } => graph.segment_is_live(segment),
        }
    }

    fn is_free(&self) -> bool {
        matches!(self, Anchor::Free(_))
    }
}

/// How the player wants the tool to behave right now.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// How close the pointer has to be to a junction or road to attach to
    /// it, m. Set from the zoom, so that it is the same distance on screen.
    pub reach: f32,
    /// Help with straight lines and right angles, and a generous reach.
    /// Without it the pointer attaches only to a road it is on.
    pub assist: bool,
    /// Draw a straight road even where a curve would join on smoothly.
    pub straight: bool,
}

impl Options {
    fn reach(&self) -> f32 {
        if self.assist {
            self.reach
        } else {
            self.reach.min(LANE_WIDTH)
        }
    }
}

/// Why a planned road cannot be built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Problem {
    TooShort {
        length: f32,
    },
    /// Meets or crosses another road at too sharp an angle.
    TooShallow {
        at: Vec2,
        degrees: f32,
    },
    /// Would leave a piece of road this short between two junctions.
    ShortPiece {
        at: Vec2,
        length: f32,
    },
    /// Runs alongside another road without room between them.
    Beside {
        at: Vec2,
    },
    /// Runs onto a mountain.
    Rock {
        at: Vec2,
    },
    /// Ends over water, or meets another road there.
    JoinsOverWater {
        at: Vec2,
    },
    /// Stays over water for longer than a bridge can.
    LongBridge {
        at: Vec2,
        length: f32,
    },
}

impl Problem {
    /// Where on the map the trouble is.
    pub fn at(&self) -> Option<Vec2> {
        match *self {
            Problem::TooShort { .. } => None,
            Problem::TooShallow { at, .. }
            | Problem::ShortPiece { at, .. }
            | Problem::Beside { at }
            | Problem::Rock { at }
            | Problem::JoinsOverWater { at }
            | Problem::LongBridge { at, .. } => Some(at),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Problem::TooShort { length } => write!(
                out,
                "Too short: {length:.0} m. A road is at least {MIN_LENGTH} m long."
            ),
            Problem::TooShallow { degrees, .. } => write!(
                out,
                "Too sharp: the roads meet at {degrees:.0}°. They need {MIN_ANGLE}° or more."
            ),
            Problem::ShortPiece { length, .. } => write!(
                out,
                "Too close to a junction: {length:.0} m. Join the junction or stay {MIN_LENGTH} m away."
            ),
            Problem::Beside { .. } => write!(
                out,
                "Too close beside another road. Cross it, join it, or keep clear."
            ),
            Problem::Rock { .. } => write!(out, "A mountain is in the way. Go round it."),
            Problem::JoinsOverWater { .. } => write!(
                out,
                "Roads cannot end or meet over water. Carry on to dry land."
            ),
            Problem::LongBridge { length, .. } => write!(
                out,
                "Too far over water: {length:.0} m. A bridge is at most {LONGEST_BRIDGE} m long."
            ),
        }
    }
}

/// A place where a planned road crosses an existing one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub segment: SegmentId,
    /// Distance along the middle of the crossed road, m.
    pub along_road: f32,
    /// Distance along the planned road, m.
    pub along: f32,
    pub point: Vec2,
}

/// A road worked out but not yet built.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The middle of the road, from `start` to `end`.
    pub curve: Bezier,
    pub start: Anchor,
    pub end: Anchor,
    /// In order along the road.
    pub crossings: Vec<Crossing>,
    /// The curve as a line of points.
    pub line: Path,
    /// Radius of the tightest bend, m. Infinite for a straight road.
    pub radius: f32,
    /// Smallest angle to a road at the start and at the end, degrees. `None`
    /// at an end in open ground.
    pub leaves_at: Option<f32>,
    pub meets_at: Option<f32>,
    /// A line the road was straightened onto, to show the player.
    pub guide: Option<(Vec2, Vec2)>,
    /// The stretches of the road that are bridges over water, as distances
    /// along it, m.
    pub bridges: Vec<(f32, f32)>,
    pub problem: Option<Problem>,
}

impl Plan {
    /// What to tell the player about the road: what is wrong with it, or its
    /// length, its tightest bend, and the angles at which it joins others.
    pub fn summary(&self) -> String {
        if let Some(problem) = self.problem {
            return problem.to_string();
        }
        let mut summary = format!("{:.0} m", self.line.length());
        if self.radius.is_finite() {
            summary += &format!(" · bend radius {:.0} m", self.radius);
        }
        // Straight on from the end of a road is no angle worth reporting.
        if let Some(degrees) = self.leaves_at.filter(|&degrees| degrees < 179.5) {
            summary += &format!(" · leaves at {degrees:.0}°");
        }
        if let Some(degrees) = self.meets_at.filter(|&degrees| degrees < 179.5) {
            summary += &format!(" · meets at {degrees:.0}°");
        }
        let over_water: f32 = self.bridges.iter().map(|(from, to)| to - from).sum();
        if over_water > 0.0 {
            summary += &format!(" · bridge {over_water:.0} m");
        }
        summary
    }
}

/// What a road ending at `point` would attach to: the nearest junction within
/// `reach`, else the nearest road, else nothing.
pub fn anchor_at(graph: &Graph, point: Vec2, reach: f32) -> Anchor {
    let nearest_node = graph
        .live_nodes()
        .map(|node| (node, graph.node(node).pos.distance(point)))
        .filter(|&(_, apart)| apart <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((node, _)) = nearest_node {
        return Anchor::Node(node);
    }
    let Some((segment, along)) = graph.nearest_segment(point, reach) else {
        return Anchor::Free(point);
    };
    let road = graph.segment(segment);
    // Too near an end to leave a piece of road in between: use the end.
    let to_end = road.centre.length() - along;
    if along.min(to_end) < MIN_LENGTH {
        return Anchor::Node(if along < to_end { road.from } else { road.to });
    }
    Anchor::Road { segment, along }
}

/// The road whose middle is nearest `point` and within `reach`.
pub fn segment_at(graph: &Graph, point: Vec2, reach: f32) -> Option<SegmentId> {
    graph
        .nearest_segment(point, reach)
        .map(|(segment, _)| segment)
}

/// The direction in which a road would carry on out of a node that is the
/// end of exactly one road.
fn dead_end_heading(graph: &Graph, node: NodeId) -> Option<Vec2> {
    match graph.segments_at(node)[..] {
        [only] => Some(-graph.segment(only).direction_from(node)),
        _ => None,
    }
}

/// Unit directions in which existing roads lead away from an anchor.
fn arms(graph: &Graph, anchor: Anchor) -> Vec<Vec2> {
    match anchor {
        Anchor::Free(_) => Vec::new(),
        Anchor::Node(node) => graph
            .segments_at(node)
            .into_iter()
            .map(|segment| graph.segment(segment).direction_from(node))
            .collect(),
        Anchor::Road { segment, along } => {
            let direction = graph.segment(segment).centre.direction_at(along);
            vec![direction, -direction]
        }
    }
}

/// The smallest angle between `direction` and any of `arms`, degrees.
fn narrowest(arms: &[Vec2], direction: Vec2) -> Option<f32> {
    arms.iter()
        .map(|arm| arm.dot(direction).clamp(-1.0, 1.0).acos().to_degrees())
        .min_by(f32::total_cmp)
}

/// The direction nearest `aim` that makes a round angle with one of `arms`,
/// if `aim` is close to one and a road could be built that way.
fn round_direction(arms: &[Vec2], aim: Vec2) -> Option<Vec2> {
    let aim = aim.try_normalize()?;
    arms.iter()
        .filter_map(|&arm| {
            let angle = arm.angle_to(aim).to_degrees();
            let round = (angle / ANGLE_STEP).round() * ANGLE_STEP;
            let direction = Vec2::from_angle(round.to_radians()).rotate(arm);
            let buildable = narrowest(arms, direction).is_none_or(|angle| angle >= MIN_ANGLE);
            ((angle - round).abs() < ANGLE_PULL && buildable)
                .then_some(((angle - round).abs(), direction))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, direction)| direction)
}

/// Works out the road from `start` to the pointer. `heading` is the direction
/// the road should leave `start` in to continue smoothly from what is there.
pub fn plan(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
) -> Plan {
    let end = anchor_at(graph, pointer, options.reach());
    let (curve, end, guide) = shape(graph, start, heading, end, options);
    let line = Path::along(&curve, 0.0);
    let crossings = crossings(graph, &line, start, end);
    let leaves_at = narrowest(&arms(graph, start), curve.direction(0.0));
    let meets_at = narrowest(&arms(graph, end), -curve.direction(1.0));
    let bridges = graph.terrain().over_water(&line);
    let mut plan = Plan {
        radius: curve.tightest_radius(),
        curve,
        start,
        end,
        crossings,
        line,
        leaves_at,
        meets_at,
        guide,
        bridges,
        problem: None,
    };
    plan.problem = problem(graph, &plan);
    plan
}

/// Chooses the shape of the road, and may move a free end, or slide an end
/// along the road it is on, to straighten the road or square it up.
fn shape(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    end: Anchor,
    options: Options,
) -> (Bezier, Anchor, Option<(Vec2, Vec2)>) {
    let (from, to) = (start.point(graph), end.point(graph));
    let sound = |curve: Bezier| (curve.tightest_radius() >= MIN_RADIUS).then_some(curve);
    // The direction to arrive in to run smoothly into a road that ends here.
    let arrival = match end {
        Anchor::Node(node) if Anchor::Node(node) != start => {
            dead_end_heading(graph, node).map(|out| -out)
        }
        _ => None,
    };
    let aim = (to - from).normalize_or_zero();

    if let (Some(heading), false) = (heading, options.straight) {
        if options.assist && end.is_free() && heading.angle_to(aim).abs().to_degrees() < STRAIGHT_ON
        {
            let ahead = from + heading * (to - from).dot(heading);
            return (
                Bezier::straight(from, ahead),
                Anchor::Free(ahead),
                Some((from, ahead)),
            );
        }
        let joined = arrival.and_then(|arrival| sound(Bezier::between(from, heading, to, arrival)));
        // An arc can turn through half a circle at most.
        let arc = || (heading.dot(aim) >= 0.0).then(|| Bezier::arc_to(from, heading, to));
        if let Some(curve) = joined.or_else(|| arc().and_then(sound)) {
            return (curve, end, None);
        }
    } else if let (Some(arrival), false) = (arrival, options.straight)
        && arrival.dot(aim) >= 0.0
        && let Some(curve) = sound(Bezier::arc_to(to, -arrival, from))
    {
        return (curve.reversed(), end, None);
    }

    if options.assist {
        let round = round_direction(&arms(graph, start), to - from);
        match end {
            Anchor::Free(_) => {
                if let Some(direction) = round {
                    let to = from + direction * (to - from).dot(direction);
                    return (
                        Bezier::straight(from, to),
                        Anchor::Free(to),
                        Some((from, to)),
                    );
                }
            }
            Anchor::Road { segment, .. } => {
                let centre = &graph.segment(segment).centre;
                // Two better places close by on the same road: where the new
                // road would meet it square on, and where the round direction
                // from the start hits it.
                let mut spots = vec![centre.nearest(from).0];
                if let Some(direction) = round {
                    let far = from + direction * (from.distance(to) + options.reach);
                    let ray = Path::along(&Bezier::straight(from, far), 0.0);
                    spots.extend(ray.crossings(centre).into_iter().map(|(_, along)| along));
                }
                let better = spots
                    .into_iter()
                    .filter(|&along| along.min(centre.length() - along) >= MIN_LENGTH)
                    .map(|along| (along, centre.point_at(along).distance(to)))
                    .filter(|&(_, moved)| moved <= options.reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((along, _)) = better {
                    let end = Anchor::Road { segment, along };
                    let to = end.point(graph);
                    return (Bezier::straight(from, to), end, Some((from, to)));
                }
            }
            Anchor::Node(_) => {}
        }
    }
    (Bezier::straight(from, to), end, None)
}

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

fn crossings(graph: &Graph, line: &Path, start: Anchor, end: Anchor) -> Vec<Crossing> {
    let mut found = Vec::new();
    for segment in graph.live_segments() {
        let road = graph.segment(segment);
        for (along, along_road) in line.crossings(&road.centre) {
            let at_start = along < TOUCH && joins(graph, start, segment);
            let at_end = line.length() - along < TOUCH && joins(graph, end, segment);
            if !at_start && !at_end {
                found.push(Crossing {
                    segment,
                    along_road,
                    along,
                    point: road.curve.point(road.centre.param_at(along_road)),
                });
            }
        }
    }
    found.sort_by(|a, b| a.along.total_cmp(&b.along));
    found
}

fn problem(graph: &Graph, plan: &Plan) -> Option<Problem> {
    let length = plan.line.length();
    if length < MIN_LENGTH || (!plan.start.is_free() && plan.start == plan.end) {
        return Some(Problem::TooShort { length });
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
        let road = graph
            .segment(crossing.segment)
            .centre
            .direction_at(crossing.along_road);
        let direction = plan.line.direction_at(crossing.along);
        shallow(crossing.point, narrowest(&[road, -road], direction))
    });
    if let Some(problem) = shallow(plan.curve.start(), plan.leaves_at)
        .or(shallow(plan.curve.end(), plan.meets_at))
        .or(at_crossing)
    {
        return Some(problem);
    }

    // Lengths of the pieces that the new junctions would leave: of the new
    // road, then of each road it cuts.
    let short = |mut cuts: Vec<(f32, Vec2)>, length: f32| {
        cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ends = cuts.first().into_iter().chain(cuts.last());
        let mut pieces: Vec<(f32, Vec2)> = cuts
            .windows(2)
            .map(|pair| (pair[1].0 - pair[0].0, pair[1].1))
            .collect();
        pieces.extend(
            ends.zip([0.0, length])
                .map(|(&(along, at), end)| ((end - along).abs(), at)),
        );
        pieces
            .into_iter()
            .find(|&(piece, _)| piece < MIN_LENGTH)
            .map(|(length, at)| Problem::ShortPiece { at, length })
    };
    let own_cuts = plan
        .crossings
        .iter()
        .map(|crossing| (crossing.along, crossing.point))
        .collect();
    if let Some(problem) = short(own_cuts, length) {
        return Some(problem);
    }
    let mut road_cuts: Vec<(SegmentId, f32, Vec2)> = plan
        .crossings
        .iter()
        .map(|crossing| (crossing.segment, crossing.along_road, crossing.point))
        .collect();
    for anchor in [plan.start, plan.end] {
        if let Anchor::Road { segment, along } = anchor {
            road_cuts.push((segment, along, anchor.point(graph)));
        }
    }
    road_cuts.sort_by_key(|cut| cut.0);
    for cuts in road_cuts.chunk_by(|a, b| a.0 == b.0) {
        let road_length = graph.segment(cuts[0].0).centre.length();
        let cuts = cuts.iter().map(|&(_, along, at)| (along, at)).collect();
        if let Some(problem) = short(cuts, road_length) {
            return Some(problem);
        }
    }

    // Running beside another road, away from the junctions with it.
    let mut junctions: Vec<f32> = plan
        .crossings
        .iter()
        .map(|crossing| crossing.along)
        .collect();
    if !plan.start.is_free() {
        junctions.push(0.0);
    }
    if !plan.end.is_free() {
        junctions.push(length);
    }
    let steps = (length / BESIDE_SPACING).ceil() as u32;
    (0..=steps)
        .map(|step| length * step as f32 / steps as f32)
        .filter(|along| {
            junctions
                .iter()
                .all(|junction| (along - junction).abs() >= BESIDE_CLEAR)
        })
        .map(|along| plan.line.point_at(along))
        .find(|&point| graph.nearest_segment(point, LANE_WIDTH).is_some())
        .map(|at| Problem::Beside { at })
}

/// What is wrong with the ground under a planned road.
fn ground_problem(graph: &Graph, plan: &Plan) -> Option<Problem> {
    let terrain = graph.terrain();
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

/// What `build` made.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// The node at the end of the new road.
    pub end: NodeId,
    /// The direction in which the road arrives there.
    pub heading: Vec2,
}

/// Builds a planned road as a two-way street: a node at each new junction,
/// every crossed road cut in two there, and the new road in pieces between
/// them. Panics if the plan has a problem.
pub fn build(graph: &mut Graph, plan: &Plan, speed_limit: f32) -> (Edit, Built) {
    build_road(graph, plan, speed_limit, true)
}

/// Builds a planned road, as a two-way street or as a one-way street with a
/// single lane that traffic drives in the direction it was drawn: from its
/// start to its end. Roads it crosses keep the lanes they had.
fn build_road(graph: &mut Graph, plan: &Plan, speed_limit: f32, two_way: bool) -> (Edit, Built) {
    assert_eq!(plan.problem, None, "a plan with a problem cannot be built");
    let mut edit = Edit::default();

    // Every place the new road has a node, by parameter of its curve.
    let mut stops = vec![(0.0, plan.start)];
    stops.extend(plan.crossings.iter().map(|crossing| {
        let anchor = Anchor::Road {
            segment: crossing.segment,
            along: crossing.along_road,
        };
        (plan.line.param_at(crossing.along), anchor)
    }));
    stops.push((1.0, plan.end));

    let mut cuts: Vec<(SegmentId, f32, NodeId)> = Vec::new();
    let nodes: Vec<NodeId> = stops
        .iter()
        .map(|&(_, anchor)| {
            let point = anchor.point(graph);
            match anchor {
                Anchor::Node(node) => return node,
                Anchor::Free(_) => {}
                Anchor::Road { segment, along } => {
                    let at = graph.segment(segment).centre.param_at(along);
                    cuts.push((segment, at, NodeId(graph.node_count() as u32)));
                }
            }
            let node = graph.add_node(point.x, point.y);
            edit.added_nodes.push(node);
            node
        })
        .collect();

    // Each cut road becomes a chain of shorter ones.
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for cuts in cuts.chunk_by(|a, b| a.0 == b.0) {
        let segment = cuts[0].0;
        let road = graph.segment(segment).clone();
        graph.remove_segment(segment);
        edit.removed_segments.push(segment);
        let mut from = (0.0, road.from);
        let ends = cuts.iter().map(|&(_, at, node)| (at, node));
        for to in ends.chain([(1.0, road.to)]) {
            let curve = road
                .curve
                .part(from.0, to.0)
                .pinned(graph.node(from.1).pos, graph.node(to.1).pos);
            let two_way = road.backward.is_some();
            edit.added_segments.push(graph.add_segment(
                from.1,
                to.1,
                curve,
                road.speed_limit,
                two_way,
            ));
            from = to;
        }
    }

    for (stops, nodes) in stops.windows(2).zip(nodes.windows(2)) {
        let curve = plan
            .curve
            .part(stops[0].0, stops[1].0)
            .pinned(graph.node(nodes[0]).pos, graph.node(nodes[1]).pos);
        edit.added_segments.push(graph.add_segment(
            nodes[0],
            nodes[1],
            curve,
            speed_limit,
            two_way,
        ));
    }

    let built = Built {
        end: *nodes.last().expect("a road has two ends"),
        heading: plan.curve.direction(1.0),
    };
    (edit, built)
}

/// Removes one piece of road, and any node left with no road.
pub fn demolish(graph: &mut Graph, segment: SegmentId) -> Edit {
    let road = graph.segment(segment);
    let ends = [road.from, road.to];
    graph.remove_segment(segment);
    let mut edit = Edit {
        removed_segments: vec![segment],
        ..Edit::default()
    };
    for node in ends {
        if graph.segments_at(node).is_empty() {
            graph.remove_node(node);
            edit.removed_nodes.push(node);
        }
    }
    edit
}

/// Where the next piece of road starts.
#[derive(Clone, Copy, Debug)]
struct Start {
    anchor: Anchor,
    /// The position of the anchor, kept in case what it names goes.
    point: Vec2,
    heading: Option<Vec2>,
}

/// What the road tool would do at the pointer.
#[derive(Clone, Debug)]
pub enum Preview {
    /// Not drawing: what a road started here would attach to.
    Start(Anchor),
    /// Drawing: the road to here.
    Road(Box<Plan>),
}

/// The road tool. A click starts a road, and each click after that builds a
/// piece and starts the next where it ended, until the road joins another or
/// the player stops.
#[derive(Default)]
pub struct RoadTool {
    /// Where each piece of the road being drawn started. The last is where
    /// the next piece will start.
    starts: Vec<Start>,
    /// Whether the pieces it builds are one-way streets.
    pub one_way: bool,
}

impl RoadTool {
    pub fn is_drawing(&self) -> bool {
        !self.starts.is_empty()
    }

    pub fn preview(&self, graph: &Graph, pointer: Vec2, options: Options) -> Preview {
        match self.starts.last() {
            Some(start) => Preview::Road(Box::new(plan(
                graph,
                start.anchor,
                start.heading,
                pointer,
                options,
            ))),
            None => Preview::Start(anchor_at(graph, pointer, options.reach())),
        }
    }

    /// Starts a road at the pointer, or builds the piece to it. Returns
    /// whether a piece was built.
    pub fn click(
        &mut self,
        world: &mut World,
        pointer: Vec2,
        options: Options,
        speed_limit: f32,
    ) -> bool {
        let graph = world.graph();
        let Some(start) = self.starts.last() else {
            let anchor = anchor_at(graph, pointer, options.reach());
            let heading = match anchor {
                Anchor::Node(node) => dead_end_heading(graph, node),
                _ => None,
            };
            self.starts.push(Start {
                anchor,
                point: anchor.point(graph),
                heading,
            });
            return false;
        };
        let plan = plan(graph, start.anchor, start.heading, pointer, options);
        if plan.problem.is_some() {
            return false;
        }
        let two_way = !self.one_way;
        let built = world.edit(|graph| build_road(graph, &plan, speed_limit, two_way));
        if plan.end.is_free() {
            self.starts.push(Start {
                anchor: Anchor::Node(built.end),
                point: plan.curve.end(),
                heading: Some(built.heading),
            });
        } else {
            // The road has joined the others: it is finished.
            self.stop();
        }
        true
    }

    /// Stops drawing.
    pub fn stop(&mut self) {
        self.starts.clear();
    }

    /// Call after a change to the roads was undone. Goes back to where the
    /// piece before started, so the player can draw it again.
    pub fn step_back(&mut self, graph: &Graph) {
        self.starts.pop();
        if let Some(start) = self.starts.last_mut()
            && !start.anchor.is_live(graph)
        {
            start.anchor = Anchor::Free(start.point);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::EdgeId;
    use crate::route::shortest_route;

    const SPEED: f32 = 10.0;
    const HELP: Options = Options {
        reach: 6.0,
        assist: true,
        straight: false,
    };
    const NO_HELP: Options = Options {
        assist: false,
        ..HELP
    };

    fn point(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// A 200 m street along the x axis from the origin.
    fn street() -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
        let (lane, _) = graph.add_road(west, east, SPEED);
        let segment = graph.edge(lane).segment;
        (graph, segment)
    }

    fn free_plan(graph: &Graph, from: Vec2, to: Vec2, options: Options) -> Plan {
        plan(
            graph,
            anchor_at(graph, from, options.reach()),
            None,
            to,
            options,
        )
    }

    fn can_drive(graph: &Graph, from: NodeId, to: NodeId) -> bool {
        shortest_route(graph, from, to, |edge| graph.free_flow_time(edge)).is_some()
    }

    #[test]
    fn pointer_attaches_to_junctions_first_then_roads() {
        let (graph, segment) = street();
        let west = graph.segment(segment).from;
        assert_eq!(anchor_at(&graph, point(3.0, 4.0), 6.0), Anchor::Node(west));
        assert_eq!(
            anchor_at(&graph, point(80.0, 4.0), 6.0),
            Anchor::Road {
                segment,
                along: 80.0
            }
        );
        // On the road but too near its end to leave a piece: the end.
        assert_eq!(anchor_at(&graph, point(9.0, 1.0), 6.0), Anchor::Node(west));
        assert_eq!(
            anchor_at(&graph, point(80.0, 9.0), 6.0),
            Anchor::Free(point(80.0, 9.0))
        );
    }

    #[test]
    fn road_ending_on_another_cuts_it_and_undo_puts_it_back() {
        let (graph, segment) = street();
        let mut world = World::new(graph);
        let plan = free_plan(world.graph(), point(80.0, 100.0), point(80.0, 2.0), NO_HELP);
        assert_eq!(plan.problem, None);
        assert_eq!(
            plan.end,
            Anchor::Road {
                segment,
                along: 80.0
            }
        );
        assert_eq!(plan.meets_at.map(f32::round), Some(90.0));
        assert_eq!(plan.summary(), "100 m · meets at 90°");

        let built = world.edit(|graph| build(graph, &plan, SPEED));
        let graph = world.graph();
        assert!(!graph.segment_is_live(segment));
        assert_eq!(graph.live_segments().count(), 3);
        assert!(graph.node(built.end).pos.distance(point(80.0, 0.0)) < 1e-3);
        assert_eq!(graph.segments_at(built.end).len(), 3);
        // From the far end of the new road to both ends of the old one.
        let top = graph
            .live_nodes()
            .find(|&node| graph.node(node).pos.y == 100.0)
            .unwrap();
        assert!(can_drive(graph, top, NodeId(0)) && can_drive(graph, NodeId(1), top));

        assert!(world.undo());
        let graph = world.graph();
        assert!(graph.segment_is_live(segment));
        assert_eq!(graph.live_segments().count(), 1);
        assert_eq!(graph.live_nodes().count(), 2);
        assert!(world.redo());
        assert_eq!(world.graph().live_segments().count(), 3);
        assert!(!world.redo());
    }

    #[test]
    fn road_drawn_across_others_makes_a_junction_with_each() {
        let (mut graph, _) = street();
        let (west, east) = (graph.add_node(0.0, 60.0), graph.add_node(200.0, 60.0));
        graph.add_road(west, east, SPEED);

        let plan = free_plan(&graph, point(100.0, -40.0), point(100.0, 100.0), NO_HELP);
        assert_eq!(plan.problem, None);
        let places: Vec<Vec2> = plan
            .crossings
            .iter()
            .map(|crossing| crossing.point)
            .collect();
        assert_eq!(places.len(), 2);
        assert!(places[0].distance(point(100.0, 0.0)) < 1e-3, "{places:?}");
        assert!(places[1].distance(point(100.0, 60.0)) < 1e-3, "{places:?}");

        let (edit, _) = build(&mut graph, &plan, SPEED);
        // Two streets cut in two, and the new road in three pieces.
        assert_eq!(edit.removed_segments.len(), 2);
        assert_eq!(edit.added_segments.len(), 7);
        assert_eq!(edit.added_nodes.len(), 4);
        assert_eq!(graph.live_segments().count(), 7);
        let crossroads = graph
            .live_nodes()
            .filter(|&node| graph.segments_at(node).len() == 4)
            .count();
        assert_eq!(crossroads, 2);
        let bottom = graph
            .live_nodes()
            .find(|&node| graph.node(node).pos.y == 100.0)
            .unwrap();
        assert!(can_drive(&graph, west, bottom) && can_drive(&graph, bottom, NodeId(1)));
    }

    #[test]
    fn help_squares_a_road_up_and_no_help_leaves_it_alone() {
        let (graph, segment) = street();
        // Nearly, but not quite, straight down onto the street.
        let (from, to) = (point(80.0, 100.0), point(83.0, 1.0));
        let helped = free_plan(&graph, from, to, HELP);
        assert_eq!(
            helped.end,
            Anchor::Road {
                segment,
                along: 80.0
            }
        );
        assert!(helped.guide.is_some());
        let alone = free_plan(&graph, from, to, NO_HELP);
        assert_eq!(
            alone.end,
            Anchor::Road {
                segment,
                along: 83.0
            }
        );

        // Leaving the street at 87 degrees becomes 90; at 70 it is left alone.
        let start = Anchor::Road {
            segment,
            along: 80.0,
        };
        let squared = plan(&graph, start, None, point(85.0, 100.0), HELP);
        assert!(squared.curve.end().distance(point(80.0, 100.0)) < 0.2);
        assert_eq!(squared.leaves_at.map(f32::round), Some(90.0));
        let slanted = plan(&graph, start, None, point(116.0, 100.0), HELP);
        assert_eq!(slanted.curve.end(), point(116.0, 100.0));
        assert_eq!(slanted.guide, None);
    }

    #[test]
    fn road_continuing_another_leaves_it_smoothly() {
        let (graph, segment) = street();
        let east = graph.segment(segment).to;
        let heading = dead_end_heading(&graph, east);
        assert_eq!(heading, Some(Vec2::X));

        // Off to one side: an arc that starts out along the street.
        let bend = plan(
            &graph,
            Anchor::Node(east),
            heading,
            point(260.0, 60.0),
            HELP,
        );
        assert_eq!(bend.problem, None);
        assert!(bend.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        assert!((bend.radius - 60.0).abs() < 1.0, "radius {}", bend.radius);
        assert_eq!(bend.leaves_at.map(f32::round), Some(180.0));
        // Nearly straight on: exactly straight on.
        let ahead = plan(&graph, Anchor::Node(east), heading, point(300.0, 4.0), HELP);
        assert_eq!(ahead.curve.end(), point(300.0, 0.0));
        assert!(ahead.radius.is_infinite());
        // Asked for straight, or too far round for an arc: a straight road.
        let straight = Options {
            straight: true,
            ..HELP
        };
        let corner = plan(
            &graph,
            Anchor::Node(east),
            heading,
            point(260.0, 60.0),
            straight,
        );
        assert!(corner.radius.is_infinite());
        let back = plan(
            &graph,
            Anchor::Node(east),
            heading,
            point(150.0, 80.0),
            HELP,
        );
        assert!(back.radius.is_infinite());
        assert_eq!(back.problem, None);
        // Too tight to be a bend: straight rather than refused.
        let tight = plan(
            &graph,
            Anchor::Node(east),
            heading,
            point(203.0, 14.0),
            HELP,
        );
        assert!(tight.radius.is_infinite());
        assert_eq!(tight.problem, None);
    }

    #[test]
    fn road_runs_smoothly_into_a_road_end() {
        let (mut graph, segment) = street();
        let east = graph.segment(segment).to;
        // Another street further on that ends facing this one, off to the side.
        let (near, far) = (graph.add_node(300.0, 40.0), graph.add_node(400.0, 40.0));
        graph.add_road(near, far, SPEED);

        let joined = plan(
            &graph,
            Anchor::Node(east),
            Some(Vec2::X),
            point(301.0, 41.0),
            HELP,
        );
        assert_eq!(joined.end, Anchor::Node(near));
        assert_eq!(joined.problem, None);
        assert!(joined.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        assert!(joined.curve.direction(1.0).distance(Vec2::X) < 1e-4);
        // From open ground: an arc that arrives heading along the street.
        let arrive = free_plan(&graph, point(250.0, 90.0), point(300.0, 40.0), HELP);
        assert_eq!(arrive.end, Anchor::Node(near));
        assert!(arrive.curve.direction(1.0).distance(Vec2::X) < 1e-4);
        assert!(!arrive.radius.is_infinite());
    }

    #[test]
    fn plans_that_cannot_be_built_say_why() {
        let (mut graph, segment) = street();
        let north = graph.add_node(100.0, -80.0);
        let south = graph.add_node(100.0, 80.0);
        graph.add_road(north, south, SPEED);
        let is = |plan: &Plan, expected: fn(&Problem) -> bool| {
            assert!(
                plan.problem.as_ref().is_some_and(expected),
                "{:?}",
                plan.problem
            );
        };

        let stub = free_plan(&graph, point(20.0, 50.0), point(25.0, 50.0), NO_HELP);
        is(&stub, |problem| matches!(problem, Problem::TooShort { .. }));
        assert!(
            stub.problem
                .unwrap()
                .to_string()
                .starts_with("Too short: 5 m.")
        );

        // Leaving the street at about 10 degrees.
        let start = Anchor::Road {
            segment,
            along: 40.0,
        };
        let sliver = plan(&graph, start, None, point(90.0, 9.0), NO_HELP);
        is(
            &sliver,
            |problem| matches!(problem, Problem::TooShallow { degrees, .. } if *degrees < 11.0),
        );

        // Crossing the street 5 m from the end of it.
        let clip = free_plan(&graph, point(195.0, -40.0), point(195.0, 40.0), NO_HELP);
        is(
            &clip,
            |problem| matches!(problem, Problem::ShortPiece { length, .. } if (*length - 5.0).abs() < 0.1),
        );
        assert!(
            clip.problem
                .unwrap()
                .at()
                .unwrap()
                .distance(point(195.0, 0.0))
                < 1e-3
        );

        // Past the end of the street, 3 m beyond it, without touching it.
        let beside = free_plan(&graph, point(203.0, -40.0), point(203.0, 40.0), NO_HELP);
        is(&beside, |problem| matches!(problem, Problem::Beside { .. }));

        // Straight through the crossroads without joining it.
        let through = free_plan(&graph, point(60.0, -40.0), point(140.0, 40.0), NO_HELP);
        assert!(through.problem.is_some());
        // The same road by way of the junction can be built.
        let to_middle = free_plan(&graph, point(60.0, -40.0), point(99.0, -1.0), HELP);
        assert_eq!(to_middle.problem, None, "{:?}", to_middle.end);
    }

    #[test]
    fn roads_bridge_water_and_keep_off_mountains() {
        let mut graph = Graph::new();
        graph.set_terrain(crate::terrain::demo());

        // Across the river: a bridge.
        let bridge = free_plan(&graph, point(-260.0, 470.0), point(-60.0, 470.0), NO_HELP);
        assert_eq!(bridge.problem, None);
        let [(from, to)] = bridge.bridges[..] else {
            panic!("one bridge, not {:?}", bridge.bridges);
        };
        assert!((16.0..32.0).contains(&(to - from)), "bridge {from} to {to}");
        assert!(
            bridge.summary().contains(" · bridge 1"),
            "{}",
            bridge.summary()
        );

        // Stopping half way over.
        let wet = free_plan(&graph, point(-260.0, 470.0), point(-150.0, 470.0), NO_HELP);
        assert!(matches!(wet.problem, Some(Problem::JoinsOverWater { .. })));

        // The whole way across the lake.
        let far = free_plan(&graph, point(1090.0, 520.0), point(1090.0, 1250.0), NO_HELP);
        let Some(Problem::LongBridge { length, .. }) = far.problem else {
            panic!("expected a bridge too long, not {:?}", far.problem);
        };
        assert!(length > LONGEST_BRIDGE);

        // Up a mountain.
        let climb = free_plan(
            &graph,
            point(-640.0, -190.0),
            point(-330.0, -190.0),
            NO_HELP,
        );
        let Some(Problem::Rock { at }) = climb.problem else {
            panic!("expected rock in the way, not {:?}", climb.problem);
        };
        assert!(at.x < -400.0, "rock first met at {at}");

        // A built bridge can be crossed on dry land but not joined over water.
        let (_, _) = build(&mut graph, &bridge, SPEED);
        let onto = free_plan(&graph, point(-150.0, 380.0), point(-150.0, 470.0), HELP);
        assert!(matches!(onto.problem, Some(Problem::JoinsOverWater { .. })));
    }

    #[test]
    fn a_one_way_street_runs_the_way_it_was_drawn_and_leaves_crossed_roads_two_way() {
        let (graph, street) = street();
        let (west, east) = (graph.segment(street).from, graph.segment(street).to);
        let mut world = World::new(graph);
        let mut tool = RoadTool {
            one_way: true,
            ..RoadTool::default()
        };

        // Drawn from south to north across the street.
        tool.click(&mut world, point(100.0, 80.0), HELP, SPEED);
        assert!(tool.click(&mut world, point(100.0, -80.0), HELP, SPEED));
        tool.stop();
        let graph = world.graph();
        let south = node_at(graph, point(100.0, 80.0));
        let north = node_at(graph, point(100.0, -80.0));
        let middle = node_at(graph, point(100.0, 0.0));

        // Its pieces have a single lane, from where the drawing started on.
        let mut one_way = 0;
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            if road.from == south || road.to == north {
                assert!(road.backward.is_none(), "{road:?}");
                one_way += 1;
            }
        }
        assert_eq!(one_way, 2);
        assert!(can_drive(graph, south, north));
        assert!(!can_drive(graph, north, south));
        assert!(!can_drive(graph, middle, south));

        // The street it crossed is cut but still runs both ways.
        assert!(can_drive(graph, west, east) && can_drive(graph, east, west));
        assert!(can_drive(graph, south, east) && can_drive(graph, south, west));
    }

    fn node_at(graph: &Graph, at: Vec2) -> NodeId {
        graph
            .live_nodes()
            .find(|&node| graph.node(node).pos.distance(at) < 1.0)
            .expect("a node is there")
    }

    #[test]
    fn tool_draws_a_road_piece_by_piece_and_steps_back_on_undo() {
        let (graph, segment) = street();
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();

        assert!(matches!(
            tool.preview(world.graph(), point(50.0, 80.0), HELP),
            Preview::Start(Anchor::Free(_))
        ));
        assert!(!tool.click(&mut world, point(50.0, 80.0), HELP, SPEED));
        assert!(tool.is_drawing());
        // A click too close by builds nothing and keeps the start.
        assert!(!tool.click(&mut world, point(52.0, 80.0), HELP, SPEED));
        assert!(tool.click(&mut world, point(120.0, 80.0), HELP, SPEED));
        // Still drawing: the next piece bends away from the end of the first.
        let Preview::Road(next) = tool.preview(world.graph(), point(160.0, 50.0), HELP) else {
            panic!("the tool stopped drawing");
        };
        assert!(next.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        assert!(!next.radius.is_infinite());
        // Joining the street finishes the road.
        assert!(tool.click(&mut world, point(160.0, 1.0), HELP, SPEED));
        assert!(!tool.is_drawing());
        assert!(!world.graph().segment_is_live(segment));
        assert_eq!(world.graph().live_segments().count(), 4);

        // Draw again, then undo the piece: back at its start, in open ground.
        tool.click(&mut world, point(50.0, -80.0), HELP, SPEED);
        tool.click(&mut world, point(120.0, -80.0), HELP, SPEED);
        assert!(world.undo());
        tool.step_back(world.graph());
        let Preview::Road(again) = tool.preview(world.graph(), point(120.0, -70.0), HELP) else {
            panic!("the tool stopped drawing");
        };
        assert_eq!(again.start, Anchor::Free(point(50.0, -80.0)));
        assert_eq!(world.graph().live_segments().count(), 4);
    }

    /// A world with a stream of vehicles driving east along the street,
    /// spread over the first 150 m or so of it.
    fn busy_street() -> World {
        let (graph, segment) = street();
        let route = vec![graph.segment(segment).forward];
        let mut world = World::new(graph);
        for _ in 0..200 {
            let _ = world.spawn(route.clone());
            world.step();
        }
        world
    }

    fn positions(world: &World) -> Vec<Vec2> {
        let graph = world.graph();
        let mut vehicles = world
            .entities()
            .query::<(&crate::vehicle::Route, &crate::vehicle::Motion)>();
        let mut positions: Vec<Vec2> = vehicles
            .iter()
            .map(|(route, motion)| graph.lane_point(route.edge(), motion.pos))
            .collect();
        positions.sort_by(|a, b| a.x.total_cmp(&b.x));
        positions
    }

    #[test]
    fn traffic_carries_on_when_its_road_is_cut_and_when_the_cut_is_undone() {
        let mut world = busy_street();
        let before = positions(&world);
        let count = before.len();
        assert!(count >= 5, "only {count} vehicles on the street");
        assert!(
            before[0].x < 70.0 && before[count - 1].x > 90.0,
            "{before:?}"
        );

        let plan = free_plan(world.graph(), point(80.0, 100.0), point(80.0, 2.0), NO_HELP);
        world.edit(|graph| build(graph, &plan, SPEED));
        let after = positions(&world);
        assert_eq!(after.len(), count);
        for (was, is) in before.iter().zip(&after) {
            assert!(was.distance(*is) < 0.01, "{was} moved to {is}");
        }
        let mut arrived = 0;
        for _ in 0..50 {
            world.step();
            arrived += world.arrivals().len();
        }
        world.undo();
        assert_eq!(world.vehicle_count(), count - arrived);
        assert_eq!(world.graph().live_segments().count(), 1);

        for _ in 0..600 {
            world.step();
            arrived += world.arrivals().len();
        }
        assert_eq!(arrived, count);
    }

    #[test]
    fn traffic_on_a_removed_road_goes_and_the_rest_finds_another_way() {
        // A square block; the trip is along the top side.
        let mut graph = Graph::new();
        let corners: Vec<NodeId> = [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)]
            .iter()
            .map(|&(x, y)| graph.add_node(x, y))
            .collect();
        let sides: Vec<(EdgeId, EdgeId)> = (0..4)
            .map(|side| graph.add_road(corners[side], corners[(side + 1) % 4], SPEED))
            .collect();
        let top = graph.edge(sides[0].0).segment;
        let mut world = World::new(graph);
        // One vehicle about to drive the top side, one already on it.
        world.spawn(vec![sides[0].0]).unwrap();
        for _ in 0..100 {
            world.step();
        }
        let waiting = world.spawn(vec![sides[3].0, sides[0].0]).unwrap();
        world.step();
        assert_eq!(world.vehicle_count(), 2);

        world.edit(|graph| (demolish(graph, top), ()));
        assert_eq!(world.vehicle_count(), 1);
        assert!(world.entities().contains(waiting));
        // The other way round the block: three sides after the one it is on.
        let route = world
            .entities()
            .get::<&crate::vehicle::Route>(waiting)
            .unwrap();
        assert_eq!(route.edges.len(), 4);
        assert_eq!(
            world.graph().edge(*route.edges.last().unwrap()).to,
            corners[1]
        );
        drop(route);

        // Nothing left to drive on at all: the last vehicle goes too.
        for side in &sides[1..] {
            let segment = world.graph().edge(side.0).segment;
            world.edit(|graph| (demolish(graph, segment), ()));
        }
        assert_eq!(world.vehicle_count(), 0);
        assert_eq!(world.graph().live_nodes().count(), 0);
        world.step();
        while world.undo() {}
        assert_eq!(world.graph().live_segments().count(), 4);
    }
}
