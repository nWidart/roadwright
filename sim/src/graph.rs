//! The road network.
//!
//! A *segment* is one piece of road between two nodes, shaped by a curve. It
//! has one, two or three lanes in each direction, or in one direction only.
//! Each lane is an *edge* of its own. The lanes of a road that go the same way
//! lie side by side to the right of its middle, and are numbered from the
//! kerb: lane 0 is the one on the right. A one-way road with more than one
//! lane has its lanes either side of its middle. A lane added to it beside
//! a slip road lies outside the kerb it had, so that its other lanes stay
//! where they were.
//!
//! Lanes being edges of their own lets a wide road split into narrower ones
//! lane by lane, or narrower ones join into a wide one. A route names one
//! lane of each road, the one by the kerb, and a vehicle moves between the
//! lanes of a road as it likes; so a wide road costs the route search no more
//! than a narrow one.
//!
//! Where roads meet, the junction takes up room. Each lane stops short of the
//! node, at the edge of the junction, and a *turn* leads from the end of a
//! lane in to the start of a lane out. Which lanes are joined is up to the
//! rules in `lanes`, the arrows the player painted on the lanes, and the
//! connections the player chose lane by lane. How much room a junction
//! takes, and its turns, are worked out again whenever a road is added or
//! removed there.
//!
//! Nothing is ever deleted. A removed node or segment is marked dead and keeps
//! its number and its data. That makes undoing a removal a matter of marking
//! it live again, and lets a route that still names a dead edge find out.
//!
//! Coordinates are in metres with x to the right and y downwards, as on a
//! screen. Traffic keeps right.

use std::borrow::Cow;
use std::collections::HashMap;
use std::f32::consts::PI;

use glam::Vec2;

use crate::catalogue::{self, Area};
use crate::curve::{Bezier, Path};
use crate::elevation;
use crate::lanes::Arrows;
use crate::terrain::Terrain;

mod junctions;
mod save;
mod turns;

/// Width of one lane, m.
pub const LANE_WIDTH: f32 = 3.5;
/// The most lanes a kind of road has in one direction.
pub const MAX_LANES: u8 = 3;
/// The most lanes any piece of road has in one direction: more than a kind
/// of road has, where lanes beside slip roads are added to it.
pub const MOST_LANES: u8 = 6;
/// Sideways acceleration that drivers are comfortable with in a bend, m/s².
/// Gives walking pace round a tight corner and 50 km/h at a 65 m radius.
pub const LATERAL_ACCEL: f32 = 3.0;
/// How far the kerb at a corner between two roads is rounded off, m.
const CORNER: f32 = 2.0;
/// The most of a lane that the junction at one end may take up. On a lane
/// too short for the junctions at its ends, each takes this much of it, and
/// its turns are a little tighter than they would like.
const MOST_OF_LANE: f32 = 0.45;
/// The least plain lane that a road keeps between the junctions at its
/// ends, m: room for a car to come out of one before it is in the next.
pub const LEAST_LANE: f32 = 1.0;
/// A lane at least this long, m, keeps `LEAST_LANE` of plain lane whatever
/// the junctions at its ends want of it.
pub const ROOMY_LANE: f32 = LEAST_LANE / (1.0 - 2.0 * MOST_OF_LANE);

/// How far a junction where roads meet square on reaches into each of
/// them, m, where the widest of them is `half_width` m from its middle to
/// its kerb.
pub const fn square_room(half_width: f32) -> f32 {
    half_width + CORNER
}

/// A road at least this long, m, measured by its shortest lane, has room
/// for the junctions at its ends wherever its ends are, where the widest
/// road at either end is `half_width` m from its middle to its kerb (see
/// `Graph::needs`).
pub fn roomy_length(half_width: f32) -> f32 {
    ROOMY_LANE.max(2.0 * square_room(half_width) + LEAST_LANE)
}
/// Where a road runs on into a wider or a narrower one, the junction takes
/// this many metres from each for every metre that the kerb of the lanes
/// between them moves across, so that lanes can drift across smoothly.
const TAPER: f32 = 2.0;
/// Roads that leave a node closer together than this angle, radians, as
/// where a road splits, run side by side at first: each is cut back to
/// where their kerbs part (20 degrees).
const SIDE_BY_SIDE: f32 = 20.0 * PI / 180.0;
/// The step at which to look for where two roads side by side part, m.
const APART_STEP: f32 = 1.0;
/// Lanes that move less than this far across the road between two roads go
/// straight on, m.
const STRAIGHT: f32 = 0.1;
/// A road runs on into another where the way out is within this angle of
/// the way in, as the cosine of the angle (30 degrees).
const RUNS_ON: f32 = 0.866;
/// A one-way road that leaves the side of a road, or joins it, within this
/// angle of its traffic is a slip road, degrees.
pub const SLIP_ANGLE: f32 = 60.0;
/// Two roads whose ways out are within this angle of each other, rad, head
/// the same way: a road that could run on into either carries on into
/// neither.
const SAME_WAY: f32 = 0.001;
/// How far from the middle of a road that was taken away every point of the
/// middle of a road in its place may be, m.
const ON_THE_LINE: f32 = 1.0;

/// Whether a road whose traffic arrives heading `arriving` runs on into one
/// that leaves heading `leaving`, rather than turning off.
pub fn runs_on(arriving: Vec2, leaving: Vec2) -> bool {
    arriving.dot(leaving) >= RUNS_ON
}

/// Whether two directions are within `SLIP_ANGLE` of each other, as a slip
/// road and the traffic it leaves or joins.
pub fn within_slip_angle(a: Vec2, b: Vec2) -> bool {
    a.dot(b) >= libm::cosf(SLIP_ANGLE.to_radians())
}

/// The fastest that is comfortable round a bend of this radius, m/s.
pub fn comfortable_speed(radius: f32) -> f32 {
    (LATERAL_ACCEL * radius).sqrt()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EdgeId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SegmentId(pub u32);

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub pos: Vec2,
    /// How high it is, in whole levels above the ground (see `elevation`).
    /// Every road that ends at a node is at its level there.
    pub level: i8,
}

/// How many lanes a road has each way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lanes {
    /// Lanes from the `from` end of the road to the `to` end.
    pub forward: u8,
    /// Lanes back again. None on a one-way road.
    pub backward: u8,
    /// How many of the lanes of a one-way road were added by its kerb,
    /// beside slip roads. They lie outside the kerb the road had, so that
    /// its own lanes stay where they were. None on a two-way road: a lane
    /// more by its kerb moves no other lane.
    pub added: u8,
    /// The forward and backward kerbs reserved for buses.
    pub bus: [bool; 2],
}

/// One lane each way.
impl Default for Lanes {
    fn default() -> Self {
        Self::two_way(1)
    }
}

impl Lanes {
    /// A road with `lanes` lanes each way.
    pub const fn two_way(lanes: u8) -> Self {
        Self {
            forward: lanes,
            backward: lanes,
            added: 0,
            bus: [false; 2],
        }
    }

    /// A one-way road with `lanes` lanes.
    pub const fn one_way(lanes: u8) -> Self {
        Self {
            forward: lanes,
            backward: 0,
            added: 0,
            bus: [false; 2],
        }
    }

    /// Whether a road can have these lanes: one forward at least, no more
    /// than `MOST_LANES` either way, and none added by the kerb of a
    /// two-way road, nor every lane of a one-way one.
    pub(crate) fn fit_a_road(&self) -> bool {
        let added = if self.backward == 0 {
            self.added < self.forward
        } else {
            self.added == 0
        };
        (1..=MOST_LANES).contains(&self.forward)
            && self.backward <= MOST_LANES
            && added
            && (!self.bus[0] || self.forward >= 2)
            && (!self.bus[1] || self.backward >= 2)
    }

    /// The kind of road these are the lanes of: the lanes without those
    /// added by the kerb beside slip roads.
    pub const fn kind(self) -> Self {
        Lanes {
            forward: self.forward - self.added,
            backward: self.backward,
            added: 0,
            bus: [false; 2],
        }
    }

    /// The same road with one lane more by the kerb, beside a slip road:
    /// on the right of the lanes forward if `forward`, else of the lanes
    /// back.
    pub fn with_lane_by_kerb(mut self, forward: bool) -> Self {
        if forward {
            self.forward += 1;
            self.added += (self.backward == 0) as u8;
        } else {
            self.backward += 1;
        }
        self
    }

    /// Drop only an auxiliary lane. Never turn a through lane into one.
    pub(crate) fn without_auxiliary(mut self) -> Self {
        if self.added > 0 {
            self.added -= 1;
            self.forward -= 1;
        }
        self
    }

    /// From the middle of the road to the kerb on the right of the lanes
    /// forward, and to the kerb on the left, m. A road with more lanes one
    /// way than the other is wider on that side. A one-way road has its own
    /// lanes either side of its middle, or its one lane on the right of a
    /// road as wide as a two-way one, and the lanes added by its kerb
    /// beyond them.
    pub fn kerbs(&self) -> (f32, f32) {
        let width = |lanes: u8| lanes as f32 * LANE_WIDTH;
        if self.backward > 0 {
            return (width(self.forward), width(self.backward));
        }
        let half = width((self.forward - self.added).max(2)) / 2.0;
        (half + width(self.added), half)
    }

    /// From the middle of the road to the kerb further from it, m.
    pub fn half_width(&self) -> f32 {
        let (right, left) = self.kerbs();
        right.max(left)
    }

    /// From kerb to kerb, m.
    pub fn width(&self) -> f32 {
        let (right, left) = self.kerbs();
        right + left
    }

    /// How far to the right of the middle of the road the middle of its
    /// surface lies, m: none unless it is wider on one side.
    pub fn shift(&self) -> f32 {
        let (right, left) = self.kerbs();
        (right - left) / 2.0
    }

    /// How far to the right of the middle of the road, as its traffic sees
    /// it, lane `lane` lies, m: of the lanes forward if `forward`, else of
    /// the lanes back. The lanes lie side by side in from the kerb.
    pub fn offset(&self, forward: bool, lane: u8) -> f32 {
        let (right, left) = self.kerbs();
        let kerb = if forward { right } else { left };
        kerb - (lane as f32 + 0.5) * LANE_WIDTH
    }
}

/// One lane of travel in one direction.
#[derive(Clone, Debug)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    /// Length of the lane, m. On a bend the inside lane is the shorter one.
    pub length: f32,
    pub speed_limit: f32,
    // A speed change rebuilds the lane. Work out its road rules once,
    // when building or loading it, instead of for every approaching car.
    area: Area,
    pub segment: SegmentId,
    /// Which of the lanes of its road going its way this is, from 0 at the
    /// kerb.
    pub lane: u8,
    /// The middle of the lane, from node to node. Positions on the edge are
    /// distances along it.
    pub path: Path,
    /// How far into each end of the lane the junction there reaches, m, on
    /// a lane long enough for it. A short lane gives it less (see
    /// `lane_start`).
    start_trim: f32,
    end_trim: f32,
    /// Stretches that are too sharp to drive at the speed limit, in order.
    pub bends: Vec<Bend>,
}

impl Edge {
    /// Where the lane comes out of the junction at its start, as a position
    /// on the edge. A vehicle that turns onto the edge starts here.
    pub fn lane_start(&self) -> f32 {
        self.start_trim.min(MOST_OF_LANE * self.length)
    }

    /// Where the lane reaches the junction at its end. A vehicle that has to
    /// wait stops before here, and one that goes on leaves the lane here.
    pub fn lane_end(&self) -> f32 {
        self.length - self.end_trim.min(MOST_OF_LANE * self.length)
    }

    /// How long the lane would have to be, m, to keep `LEAST_LANE` of plain
    /// lane where the junctions at its ends take as much of it as they may:
    /// what they want of it, or `MOST_OF_LANE` of it if that is less.
    fn needs_squeezed(&self) -> f32 {
        let (start, end) = (self.start_trim, self.end_trim);
        let plain = |length: f32| {
            length - start.min(MOST_OF_LANE * length) - end.min(MOST_OF_LANE * length)
        };
        // The plain lane grows with the length, and in a straight line
        // between the lengths where a junction starts to get all it wants:
        // so the least length is one of these.
        let squeezed = 1.0 - MOST_OF_LANE;
        [
            start + end + LEAST_LANE,
            (start + LEAST_LANE) / squeezed,
            (end + LEAST_LANE) / squeezed,
            ROOMY_LANE,
        ]
        .into_iter()
        .filter(|&length| plain(length) >= LEAST_LANE - 1e-3)
        .fold(f32::INFINITY, f32::min)
    }
}

/// A stretch of a lane with a speed that is comfortable all along it.
#[derive(Clone, Copy, Debug)]
pub struct Bend {
    pub from: f32,
    pub to: f32,
    pub speed: f32,
}

/// The way through a junction from the end of one lane to the start of
/// another.
#[derive(Clone, Debug)]
pub struct Turn {
    pub exit: EdgeId,
    pub path: Path,
    pub length: f32,
    /// The fastest that is comfortable round the turn, m/s. Infinite for a
    /// turn that goes straight on.
    pub speed: f32,
}

/// One piece of road between two nodes.
#[derive(Clone, Debug)]
pub struct Segment {
    pub from: NodeId,
    pub to: NodeId,
    /// The middle of the road.
    pub curve: Bezier,
    /// The curve as a line of points, for measuring against.
    pub centre: Path,
    pub speed_limit: f32,
    /// The lanes from `from` to `to`, from the kerb out.
    pub forward: Vec<EdgeId>,
    /// The lanes back again, from the kerb out. Empty on a one-way road.
    pub backward: Vec<EdgeId>,
    /// How many of the lanes were added by the kerb: see `Lanes`.
    added: u8,
    bus: [bool; 2],
}

impl Segment {
    /// Every lane, both ways.
    pub fn edges(&self) -> impl Iterator<Item = EdgeId> + '_ {
        self.forward.iter().chain(&self.backward).copied()
    }

    /// The lane by the kerb each way: the lanes that routes name.
    pub fn ways(&self) -> impl Iterator<Item = EdgeId> + '_ {
        [self.forward.first(), self.backward.first()]
            .into_iter()
            .flatten()
            .copied()
    }

    /// Whether all its lanes run one way. A one-way road keeps its lanes
    /// forward, the way its curve runs.
    pub fn is_one_way(&self) -> bool {
        self.backward.is_empty()
    }

    /// The direction its traffic runs in at `t` along its curve, if it is
    /// one-way.
    pub fn one_way_traffic(&self, t: f32) -> Option<Vec2> {
        self.is_one_way().then(|| self.curve.direction(t))
    }

    /// Where the road runs, from its speed limit: see `catalogue::area`.
    pub fn area(&self) -> Area {
        catalogue::area(self.speed_limit)
    }

    pub fn lanes(&self) -> Lanes {
        Lanes {
            forward: self.forward.len() as u8,
            backward: self.backward.len() as u8,
            added: self.added,
            bus: self.bus,
        }
    }

    /// The middle of the surface of the road, from kerb to kerb: the middle
    /// of the road, unless it is wider on one side.
    pub fn surface(&self) -> Cow<'_, Path> {
        match self.lanes().shift() {
            0.0 => Cow::Borrowed(&self.centre),
            shift => Cow::Owned(Path::along(&self.curve, shift)),
        }
    }

    /// The middle of the surface between two places, each given as a
    /// distance along the middle of the road, as points.
    pub fn surface_between(&self, from: f32, to: f32) -> Vec<Vec2> {
        self.line_between(self.lanes().shift(), from, to)
    }

    /// The line `offset` metres to the right of the middle of the road
    /// between two places, each given as a distance along the middle, as
    /// points. On a bend such a line is longer or shorter than the middle,
    /// so the same place is not as far along it.
    pub fn line_between(&self, offset: f32, from: f32, to: f32) -> Vec<Vec2> {
        let line = match offset {
            0.0 => Cow::Borrowed(&self.centre),
            offset => Cow::Owned(Path::along(&self.curve, offset)),
        };
        let along = |centre: f32| line.distance_at_param(self.centre.param_at(centre));
        line.stretch(along(from), along(to))
    }

    /// The lanes from the `from` end to the `to` end if `forward`, else the
    /// lanes back, from the kerb out.
    pub fn way(&self, forward: bool) -> &[EdgeId] {
        if forward {
            &self.forward
        } else {
            &self.backward
        }
    }

    /// Unit direction in which the road leaves `node`, one of its two ends.
    pub fn direction_from(&self, node: NodeId) -> Vec2 {
        if node == self.from {
            self.curve.direction(0.0)
        } else {
            -self.curve.direction(1.0)
        }
    }
}

/// A change to the network: what it took away and what it put in. Kept so the
/// change can be taken back and made again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edit {
    /// Each kerb that changes use, and whether it becomes bus-only.
    pub bus_lanes: Vec<(EdgeId, bool)>,
    pub removed_segments: Vec<SegmentId>,
    pub removed_nodes: Vec<NodeId>,
    pub added_nodes: Vec<NodeId>,
    pub added_segments: Vec<SegmentId>,
}

impl Edit {
    pub fn is_empty(&self) -> bool {
        *self == Edit::default()
    }

    /// Adds a change made after this one, so that the two are undone as one.
    /// What the later change took away of what this one put in was never
    /// there before either, so it drops out of both.
    pub fn then(&mut self, later: Edit) {
        fn cancel<T: PartialEq>(added: &mut Vec<T>, removed: &mut Vec<T>, later: Vec<T>) {
            for item in later {
                match added.iter().position(|other| *other == item) {
                    Some(at) => {
                        added.remove(at);
                    }
                    None => removed.push(item),
                }
            }
        }
        cancel(
            &mut self.added_segments,
            &mut self.removed_segments,
            later.removed_segments,
        );
        cancel(
            &mut self.added_nodes,
            &mut self.removed_nodes,
            later.removed_nodes,
        );
        self.bus_lanes.extend(later.bus_lanes);
        self.added_nodes.extend(later.added_nodes);
        self.added_segments.extend(later.added_segments);
    }
}

/// A road at a node: the angle it leaves at, the road, and its half width.
type Arm = (f32, SegmentId, f32);

/// Pairs of lanes joined at a junction, as the lane in and the lane out.
pub type Links = Vec<(EdgeId, EdgeId)>;

/// What the player chose for the lanes at one junction, as it is kept,
/// fitting the junction or not: the arrows on each lane in, and the
/// connections.
#[derive(Clone, Debug, PartialEq)]
pub struct LaneRules {
    arrows: Vec<(EdgeId, Option<(Arrows, Arrows)>)>,
    connections: Option<(Links, Vec<EdgeId>)>,
}

/// Cloned to try out a change before making it.
#[derive(Clone)]
pub struct Graph {
    nodes: Vec<Node>,
    node_live: Vec<bool>,
    edges: Vec<Edge>,
    segments: Vec<Segment>,
    segment_live: Vec<bool>,
    /// Live edges that start at each node.
    out_edges: Vec<Vec<EdgeId>>,
    /// Live edges that end at each node.
    in_edges: Vec<Vec<EdgeId>>,
    /// The turns out of each live edge at the node where it ends.
    turns: Vec<Vec<Turn>>,
    /// The arrows the player painted on lanes, each with the ways the lane
    /// could go when they were painted. Kept while the lane is gone, for
    /// when an undo brings it back.
    arrows: HashMap<EdgeId, (Arrows, Arrows)>,
    /// The connections the player chose at junctions, each as the pairs of
    /// lanes joined and every lane at the junction when they were chosen.
    /// Kept while the junction changes, for when an undo brings it back.
    connections: HashMap<NodeId, (Links, Vec<EdgeId>)>,
    max_speed: f32,
    /// The smallest ratio, over every edge ever added, of the length of the
    /// edge to the straight distance between its nodes. At most 1. The inside
    /// lane of a tight bend is a little shorter than that distance.
    least_stretch: f32,
    /// The ground the roads are built on.
    terrain: Terrain,
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

impl Graph {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            node_live: Vec::new(),
            edges: Vec::new(),
            segments: Vec::new(),
            segment_live: Vec::new(),
            out_edges: Vec::new(),
            in_edges: Vec::new(),
            turns: Vec::new(),
            arrows: HashMap::new(),
            connections: HashMap::new(),
            max_speed: 0.0,
            least_stretch: 1.0,
            terrain: Terrain::default(),
        }
    }

    /// Adds a node on the ground.
    pub fn add_node(&mut self, x: f32, y: f32) -> NodeId {
        self.add_node_at_level(x, y, 0)
    }

    /// Adds a node `level` levels above the ground.
    pub fn add_node_at_level(&mut self, x: f32, y: f32, level: i8) -> NodeId {
        self.nodes.push(Node {
            pos: Vec2::new(x, y),
            level,
        });
        self.node_live.push(true);
        self.out_edges.push(Vec::new());
        self.in_edges.push(Vec::new());
        NodeId((self.nodes.len() - 1) as u32)
    }

    /// Adds a piece of road shaped by `curve` with one lane each way, or
    /// only one lane from `from` to `to`. See `add_segment_with`.
    pub fn add_segment(
        &mut self,
        from: NodeId,
        to: NodeId,
        curve: Bezier,
        speed_limit: f32,
        two_way: bool,
    ) -> SegmentId {
        let lanes = if two_way {
            Lanes::two_way(1)
        } else {
            Lanes::one_way(1)
        };
        self.add_segment_with(from, to, curve, speed_limit, lanes)
    }

    /// Adds a piece of road shaped by `curve`, which must run from the
    /// position of `from` to that of `to`. Panics if the two nodes are the
    /// same, if the speed limit is not a positive finite number, if there
    /// is no lane forward or more than `MOST_LANES` either way, or if lanes
    /// are added by the kerb of a two-way road or are all a road has.
    pub fn add_segment_with(
        &mut self,
        from: NodeId,
        to: NodeId,
        curve: Bezier,
        speed_limit: f32,
        lanes: Lanes,
    ) -> SegmentId {
        assert!(
            speed_limit.is_finite() && speed_limit > 0.0,
            "speed limit must be positive and finite, got {speed_limit}"
        );
        assert!(from != to, "a road needs two distinct ends");
        assert!(lanes.fit_a_road(), "a road cannot have {lanes:?}");
        debug_assert!(curve.start().distance(self.node(from).pos) < 0.01);
        debug_assert!(curve.end().distance(self.node(to).pos) < 0.01);

        let id = SegmentId(self.segments.len() as u32);
        let back = curve.reversed();
        let forward = (0..lanes.forward)
            .map(|lane| {
                let offset = lanes.offset(true, lane);
                self.push_edge((from, to), speed_limit, (id, lane), &curve, offset)
            })
            .collect();
        let backward = (0..lanes.backward)
            .map(|lane| {
                let offset = lanes.offset(false, lane);
                self.push_edge((to, from), speed_limit, (id, lane), &back, offset)
            })
            .collect();
        self.segments.push(Segment {
            from,
            to,
            curve,
            centre: Path::along(&curve, 0.0),
            speed_limit,
            forward,
            backward,
            added: lanes.added,
            bus: if catalogue::area(speed_limit).outside_town() {
                [false; 2]
            } else {
                lanes.bus
            },
        });
        self.segment_live.push(false);
        self.set_segment(id, true);
        id
    }

    /// Adds a lane between `ends`, `offset` metres to the right of `curve`,
    /// as lane `lane` of `segment`.
    fn push_edge(
        &mut self,
        (from, to): (NodeId, NodeId),
        speed_limit: f32,
        (segment, lane): (SegmentId, u8),
        curve: &Bezier,
        offset: f32,
    ) -> EdgeId {
        let path = Path::along(curve, offset);
        let length = path.length();
        assert!(length > 0.0, "a road needs two distinct points");
        self.max_speed = self.max_speed.max(speed_limit);
        self.least_stretch = self.least_stretch.min(length / self.distance(from, to));
        let bends = Self::speed_limits(&path, speed_limit);
        self.edges.push(Edge {
            from,
            to,
            length,
            speed_limit,
            area: catalogue::area(speed_limit),
            segment,
            lane,
            path,
            start_trim: 0.0,
            end_trim: 0.0,
            bends,
        });
        self.turns.push(Vec::new());
        EdgeId((self.edges.len() - 1) as u32)
    }

    fn speed_limits(path: &Path, speed_limit: f32) -> Vec<Bend> {
        let mut bends: Vec<Bend> = Vec::new();
        for (from, to, bend) in path.bends() {
            let speed = comfortable_speed(1.0 / bend);
            match bends.last_mut() {
                _ if speed >= speed_limit => {}
                Some(last) if last.to == from => {
                    last.to = to;
                    last.speed = last.speed.min(speed);
                }
                _ => bends.push(Bend { from, to, speed }),
            }
        }
        bends
    }

    /// Keep every lane and its rules. Rebuild the turns only after all
    /// the arms have moved, including those at the far ends of the arms.
    /// Gives every node whose turns were rebuilt.
    pub(crate) fn reshape(
        &mut self,
        roads: &[(SegmentId, Bezier)],
        junction: Option<(NodeId, Vec2)>,
    ) -> Vec<NodeId> {
        if let Some((id, pos)) = junction {
            self.nodes[id.0 as usize].pos = pos;
        }
        let mut ends = Vec::new();
        for &(id, curve) in roads {
            let road = &mut self.segments[id.0 as usize];
            road.curve = curve;
            road.centre = Path::along(&curve, 0.);
            let lanes = road.lanes();
            let back = curve.reversed();
            let distance = curve.start().distance(curve.end());
            for lane in road.edges() {
                let edge = &mut self.edges[lane.0 as usize];
                let forward = edge.from == road.from;
                let offset = lanes.offset(forward, edge.lane);
                edge.path = Path::along(if forward { &curve } else { &back }, offset);
                edge.length = edge.path.length();
                edge.bends = Self::speed_limits(&edge.path, edge.speed_limit);
                self.least_stretch = self.least_stretch.min(edge.length / distance);
            }
            ends.extend([road.from, road.to]);
        }
        ends.sort();
        ends.dedup();
        self.shape_junctions(&ends)
    }

    /// Adds a straight one-way street.
    pub fn add_edge(&mut self, from: NodeId, to: NodeId, speed_limit: f32) -> EdgeId {
        let curve = Bezier::straight(self.node(from).pos, self.node(to).pos);
        let segment = self.add_segment(from, to, curve, speed_limit, false);
        self.segment(segment).forward[0]
    }

    /// Adds a straight two-way street. Returns the lane from `a` to `b`, then
    /// the lane back.
    pub fn add_road(&mut self, a: NodeId, b: NodeId, speed_limit: f32) -> (EdgeId, EdgeId) {
        let curve = Bezier::straight(self.node(a).pos, self.node(b).pos);
        let segment = self.add_segment(a, b, curve, speed_limit, true);
        let segment = self.segment(segment);
        (segment.forward[0], segment.backward[0])
    }

    /// Takes a live segment out of the network.
    pub fn remove_segment(&mut self, id: SegmentId) {
        self.set_segment(id, false);
    }

    /// Takes a live node out of the network. Panics if a road still ends there.
    pub fn remove_node(&mut self, id: NodeId) {
        self.set_node(id, false);
    }

    /// Makes a recorded change again after it was taken back.
    pub fn apply(&mut self, edit: &Edit) {
        for &(edge, reserved) in &edit.bus_lanes {
            self.reserve(edge, reserved);
        }
        self.set_all(&edit.removed_segments, &edit.removed_nodes, false);
        self.set_all(&edit.added_segments, &edit.added_nodes, true);
    }

    /// Takes a recorded change back.
    pub fn revert(&mut self, edit: &Edit) {
        self.set_all(&edit.added_segments, &edit.added_nodes, false);
        self.set_all(&edit.removed_segments, &edit.removed_nodes, true);
        for &(edge, reserved) in edit.bus_lanes.iter().rev() {
            self.reserve(edge, !reserved);
        }
    }

    pub fn bus_only(&self, id: EdgeId) -> bool {
        let edge = self.edge(id);
        let road = self.segment(edge.segment);
        edge.lane == 0 && road.bus[usize::from(edge.from == road.to)]
    }

    /// Keep a normal lane available even on a street with bus priority.
    pub fn general_lane(&self, id: EdgeId) -> EdgeId {
        if self.bus_only(id) {
            self.lanes_beside(id)[1]
        } else {
            id
        }
    }

    /// The lane used to plan a trip and to remember its travel time.
    pub(crate) fn route_lane(&self, id: EdgeId, bus: bool) -> EdgeId {
        let kerb = self.way_of(id);
        if bus { kerb } else { self.general_lane(kerb) }
    }

    fn reserve(&mut self, id: EdgeId, reserved: bool) {
        let edge = self.edge(id);
        let (from, to, segment) = (edge.from, edge.to, edge.segment);
        assert!(edge.lane == 0 && self.lanes_beside(id).len() >= 2);
        let road = &mut self.segments[segment.0 as usize];
        road.bus[usize::from(from == road.to)] = reserved;
        self.shape_junction(from);
        self.shape_junction(to);
    }

    fn set_all(&mut self, segments: &[SegmentId], nodes: &[NodeId], live: bool) {
        // A road can only be where both its nodes are.
        if live {
            nodes.iter().for_each(|&node| self.set_node(node, true));
        }
        segments
            .iter()
            .for_each(|&segment| self.set_segment(segment, live));
        if !live {
            nodes.iter().for_each(|&node| self.set_node(node, false));
        }
    }

    fn set_segment(&mut self, id: SegmentId, live: bool) {
        let was = std::mem::replace(&mut self.segment_live[id.0 as usize], live);
        assert_ne!(was, live, "{id:?} is already {}", state(live));
        let segment = &self.segments[id.0 as usize];
        assert!(
            self.node_live[segment.from.0 as usize] && self.node_live[segment.to.0 as usize],
            "{id:?} ends at a dead node"
        );
        for edge_id in segment.edges() {
            let edge = &self.edges[edge_id.0 as usize];
            let (leaving, arriving) = (
                &mut self.out_edges[edge.from.0 as usize],
                &mut self.in_edges[edge.to.0 as usize],
            );
            if live {
                leaving.push(edge_id);
                arriving.push(edge_id);
            } else {
                leaving.retain(|&other| other != edge_id);
                arriving.retain(|&other| other != edge_id);
                self.turns[edge_id.0 as usize].clear();
            }
        }
        let ends = [segment.from, segment.to];
        self.shape_junctions(&ends);
    }

    fn set_node(&mut self, id: NodeId, live: bool) {
        let was = std::mem::replace(&mut self.node_live[id.0 as usize], live);
        assert_ne!(was, live, "{id:?} is already {}", state(live));
        assert!(
            self.out_edges(id).is_empty() && self.in_edges(id).is_empty(),
            "a road still ends at {id:?}"
        );
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0 as usize]
    }

    pub fn edge(&self, id: EdgeId) -> &Edge {
        &self.edges[id.0 as usize]
    }

    pub fn segment(&self, id: SegmentId) -> &Segment {
        &self.segments[id.0 as usize]
    }

    /// Every lane of the road of `edge` that goes the same way, from the kerb
    /// out. `edge` is one of them.
    pub fn lanes_beside(&self, edge: EdgeId) -> &[EdgeId] {
        let lane = self.edge(edge);
        let road = self.segment(lane.segment);
        if lane.from == road.from {
            &road.forward
        } else {
            &road.backward
        }
    }

    /// The lane `step` lanes out from `edge`, towards the middle of the road
    /// if `step` is positive, going the same way, if there is one.
    pub fn lane_beside(&self, edge: EdgeId, step: i32) -> Option<EdgeId> {
        let lane = usize::try_from(self.edge(edge).lane as i32 + step).ok()?;
        self.lanes_beside(edge).get(lane).copied()
    }

    /// Where the road of lane `edge` runs: see `Segment::area`.
    pub fn area_of(&self, edge: EdgeId) -> Area {
        self.edge(edge).area
    }

    /// The lane by the kerb of the road of `edge`, going the same way: the
    /// lane that a route names for any of them.
    pub fn way_of(&self, edge: EdgeId) -> EdgeId {
        self.lanes_beside(edge)[0]
    }

    pub fn node_is_live(&self, id: NodeId) -> bool {
        self.node_live.get(id.0 as usize).copied().unwrap_or(false)
    }

    pub fn segment_is_live(&self, id: SegmentId) -> bool {
        self.segment_live
            .get(id.0 as usize)
            .copied()
            .unwrap_or(false)
    }

    /// Whether the edge exists and is part of a live segment.
    pub fn edge_is_live(&self, id: EdgeId) -> bool {
        self.edges
            .get(id.0 as usize)
            .is_some_and(|edge| self.segment_is_live(edge.segment))
    }

    pub fn live_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        (0..self.nodes.len() as u32)
            .map(NodeId)
            .filter(|&node| self.node_is_live(node))
    }

    pub fn live_segments(&self) -> impl Iterator<Item = SegmentId> + '_ {
        (0..self.segments.len() as u32)
            .map(SegmentId)
            .filter(|&segment| self.segment_is_live(segment))
    }

    /// Live edges that start at `node`.
    pub fn out_edges(&self, node: NodeId) -> &[EdgeId] {
        &self.out_edges[node.0 as usize]
    }

    /// Live edges that end at `node`.
    pub fn in_edges(&self, node: NodeId) -> &[EdgeId] {
        &self.in_edges[node.0 as usize]
    }

    /// Whether traffic meets at `node` and has to sort itself out: three
    /// roads or more meet there. Where two meet, one runs on into the
    /// other.
    pub fn is_junction(&self, node: NodeId) -> bool {
        self.segments_at(node).len() > 2
    }

    /// Whether a motorway runs through or ends at this node.
    pub fn motorway_at(&self, node: NodeId) -> bool {
        self.node_is_live(node)
            && self
                .in_edges(node)
                .iter()
                .chain(self.out_edges(node))
                .any(|&edge| self.area_of(edge) == Area::Motorway)
    }

    /// Whether traffic on `road` comes into `node`: a lane of it ends there.
    pub fn comes_into(&self, road: SegmentId, node: NodeId) -> bool {
        (self.segment(road).edges()).any(|lane| self.edge(lane).to == node)
    }

    /// Live segments with an end at `node`.
    pub fn segments_at(&self, node: NodeId) -> Vec<SegmentId> {
        let mut segments: Vec<SegmentId> = self
            .out_edges(node)
            .iter()
            .chain(self.in_edges(node))
            .map(|&edge| self.edge(edge).segment)
            .collect();
        segments.sort();
        segments.dedup();
        segments
    }

    /// The live lanes that lie where `lane`, one that was taken away, lay,
    /// in the order a driver meets them: the lane in its place on a road
    /// that was rebuilt between the same junctions, or on each piece of a
    /// road that was split. Each is at the same place from the kerb, or the
    /// lane furthest out if the new road has fewer. A road in its place
    /// keeps to the old line all along and to the levels of its ends. Empty
    /// if `lane` is live or the road is gone from there.
    pub fn lanes_in_place_of(&self, lane: EdgeId) -> Vec<EdgeId> {
        let old = self.edge(lane);
        if self.segment_is_live(old.segment) {
            return Vec::new();
        }
        let road = self.segment(old.segment);
        let line = &road.centre;
        let [from, to] = [road.from, road.to].map(|node| self.node(node).level);
        let levels = from.min(to)..=from.max(to);
        let on_line = |point: Vec2| line.nearest_within(point, ON_THE_LINE);
        let along = |node: NodeId| {
            let node = self.node(node);
            (on_line(node.pos).filter(|_| levels.contains(&node.level))).map(|(along, _)| along)
        };
        let Some(end) = along(old.to) else {
            return Vec::new();
        };
        let left = |node: NodeId| along(node).map(|at| (end - at).abs());
        let mut lanes = Vec::new();
        let mut at = old.from;
        while at != old.to {
            let here = left(at).unwrap_or(f32::INFINITY);
            let next = self.segments_at(at).into_iter().find_map(|piece| {
                let road = self.segment(piece);
                let next = if road.from == at { road.to } else { road.from };
                let closer = left(next).is_some_and(|left| left < here);
                let all_along =
                    || (road.centre.points().iter()).all(|&point| on_line(point).is_some());
                (closer && all_along()).then_some((road, next))
            });
            let Some((road, next)) = next else {
                return Vec::new();
            };
            let way = if road.from == at {
                &road.forward
            } else {
                &road.backward
            };
            let Some(&lane) = way.get(old.lane as usize).or(way.last()) else {
                return Vec::new();
            };
            lanes.push(lane);
            at = next;
        }
        lanes
    }

    /// The ground the roads are built on. Flat land until `set_terrain`.
    pub fn terrain(&self) -> &Terrain {
        &self.terrain
    }

    /// Mutable access to the ground, e.g. to unlock map tiles.
    pub fn terrain_mut(&mut self) -> &mut Terrain {
        &mut self.terrain
    }

    /// Puts the roads on other ground. The roads already built stay as they
    /// are, whatever is now under them.
    pub fn set_terrain(&mut self, terrain: Terrain) {
        self.terrain = terrain;
    }

    /// The live segment whose middle is nearest `point` and within `reach`,
    /// and how far along its middle the nearest place is.
    pub fn nearest_segment(&self, point: Vec2, reach: f32) -> Option<(SegmentId, f32)> {
        self.live_segments()
            .filter_map(|segment| {
                let (along, apart) = self.segment(segment).centre.nearest_within(point, reach)?;
                Some((segment, along, apart))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(segment, along, _)| (segment, along))
    }

    /// Nodes ever added, dead ones included: one more than the highest id.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Edges ever added, dead ones included: one more than the highest id.
    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// Highest speed limit of any edge ever added. Zero for an empty graph.
    pub fn max_speed(&self) -> f32 {
        self.max_speed
    }

    pub fn distance(&self, a: NodeId, b: NodeId) -> f32 {
        self.node(a).pos.distance(self.node(b).pos)
    }

    /// A time that no drive from `from` to `to` at the speed limits can beat.
    pub fn least_time(&self, from: NodeId, to: NodeId) -> f32 {
        self.distance(from, to) * self.least_stretch / self.max_speed
    }

    /// How much of each end of a segment lies inside a junction, m: at its
    /// `from` node, then at its `to` node.
    pub fn setbacks(&self, id: SegmentId) -> (f32, f32) {
        let lane = self.edge(self.segment(id).forward[0]);
        (lane.lane_start(), lane.length - lane.lane_end())
    }

    /// Whether a segment climbs from one level to another: a ramp, which
    /// cannot end part way up.
    pub fn is_ramp(&self, id: SegmentId) -> bool {
        let road = self.segment(id);
        self.node(road.from).level != self.node(road.to).level
    }

    /// How high a road is at parameter `t` of its curve, in levels. A road
    /// between nodes at different levels is a ramp that climbs evenly from
    /// one to the other.
    pub fn height(&self, id: SegmentId, t: f32) -> f32 {
        let road = self.segment(id);
        elevation::between(self.node(road.from).level, self.node(road.to).level, t)
    }

    /// How high a lane is `distance` metres along it, in levels.
    pub fn lane_height(&self, id: EdgeId, distance: f32) -> f32 {
        let lane = self.edge(id);
        let (from, to) = (self.node(lane.from).level, self.node(lane.to).level);
        if from == to {
            return from.into();
        }
        elevation::between(from, to, lane.path.param_at(distance))
    }

    /// A turn stays at the junction level. Sample a ramp on its own lane
    /// so a second road crossing the same point cannot change the result.
    pub fn path_level(&self, id: EdgeId, point: Vec2, turning: bool) -> f32 {
        let lane = self.edge(id);
        let to = self.node(lane.to).level;
        if turning || self.node(lane.from).level == to {
            f32::from(to)
        } else {
            self.lane_height(id, lane.path.nearest(point).0)
        }
    }

    /// The point `distance` metres along the middle of the edge's lane.
    pub fn lane_point(&self, id: EdgeId, distance: f32) -> Vec2 {
        self.edge(id).path.point_at(distance)
    }

    /// Where a vehicle is, and the unit direction it faces, when its position
    /// on `edge` is `distance` and it goes on to `next`. Past the end of the
    /// lane it is on the turn onto `next`.
    pub fn place(&self, edge: EdgeId, next: Option<EdgeId>, distance: f32) -> (Vec2, Vec2) {
        let lane = self.edge(edge);
        let into_turn = distance - lane.lane_end();
        let path = match next.and_then(|next| self.turn(edge, next)) {
            Some(turn) if into_turn > 0.0 && turn.length > 0.0 => {
                return (
                    turn.path.point_at(into_turn),
                    turn.path.direction_at(into_turn),
                );
            }
            _ => &lane.path,
        };
        (path.point_at(distance), path.direction_at(distance))
    }

    /// The same place as `distance` metres along `from`, on `to`, a lane of
    /// the same road beside it.
    pub fn across(&self, from: EdgeId, to: EdgeId, distance: f32) -> f32 {
        let param = self.edge(from).path.param_at(distance);
        self.edge(to).path.distance_at_param(param)
    }

    /// Direction of travel `distance` metres along the edge, in radians
    /// clockwise from the x axis.
    pub fn heading(&self, id: EdgeId, distance: f32) -> f32 {
        let direction = self.edge(id).path.direction_at(distance);
        libm::atan2f(direction.y, direction.x)
    }

    /// Time to drive the edge at its speed limit with no other traffic.
    pub fn free_flow_time(&self, id: EdgeId) -> f32 {
        let edge = self.edge(id);
        edge.length / edge.speed_limit
    }
}

fn state(live: bool) -> &'static str {
    if live { "live" } else { "dead" }
}

#[cfg(test)]
mod tests;
