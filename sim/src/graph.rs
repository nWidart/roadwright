//! The road network.
//!
//! A *segment* is one piece of road between two nodes, shaped by a curve. It
//! has one, two or three lanes in each direction, or in one direction only.
//! Each lane is an *edge* of its own. The lanes of a road that go the same way
//! lie side by side to the right of its middle, and are numbered from the
//! kerb: lane 0 is the one on the right. A one-way road with more than one
//! lane has its lanes either side of its middle.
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
use std::f32::consts::{PI, TAU};

use glam::Vec2;

use crate::curve::{Bezier, Path};
use crate::elevation;
use crate::lanes::{self, Arrows};
use crate::terrain::Terrain;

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
/// The most of a lane that the junction at one end may take up.
const MOST_OF_LANE: f32 = 0.45;
/// Where a road runs on into a wider or a narrower one, the junction takes
/// this many metres from each for every metre that their kerbs are apart, so
/// that lanes can drift across smoothly.
const TAPER: f32 = 2.0;
/// Roads that leave a node closer together than this angle, radians, as
/// where a road splits, run side by side at first: each is cut back to
/// where their kerbs part (20 degrees).
const SIDE_BY_SIDE: f32 = 20.0 * PI / 180.0;
/// The step at which to look for where two roads side by side part, m.
const APART_STEP: f32 = 1.0;
/// A road runs on into another where the way out is within this angle of
/// the way in, as the cosine of the angle (30 degrees).
const RUNS_ON: f32 = 0.866;
/// How far from the middle of a road that was taken away every point of the
/// middle of a road in its place may be, m.
const ON_THE_LINE: f32 = 1.0;

/// Whether a road whose traffic arrives heading `arriving` runs on into one
/// that leaves heading `leaving`, rather than turning off.
pub fn runs_on(arriving: Vec2, leaving: Vec2) -> bool {
    arriving.dot(leaving) >= RUNS_ON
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
        }
    }

    /// A one-way road with `lanes` lanes.
    pub const fn one_way(lanes: u8) -> Self {
        Self {
            forward: lanes,
            backward: 0,
        }
    }

    /// Whether the lanes lie either side of the middle of the road: on a
    /// one-way road with more than one lane.
    fn centred(&self) -> bool {
        self.backward == 0 && self.forward > 1
    }

    /// From the middle of the road to the kerb on the right of the lanes
    /// forward, and to the kerb on the left, m. A road with more lanes one
    /// way than the other is wider on that side. A one-way road with one
    /// lane is as wide as a two-way one, with its lane on the right.
    pub fn kerbs(&self) -> (f32, f32) {
        if self.centred() {
            let half = self.forward as f32 * LANE_WIDTH / 2.0;
            (half, half)
        } else if self.backward == 0 {
            (LANE_WIDTH, LANE_WIDTH)
        } else {
            let width = |lanes: u8| lanes as f32 * LANE_WIDTH;
            (width(self.forward), width(self.backward))
        }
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
    /// surface lies, m: none unless it has more lanes one way.
    pub fn shift(&self) -> f32 {
        let (right, left) = self.kerbs();
        (right - left) / 2.0
    }

    /// How far to the right of the middle of the road lane `lane` of the
    /// `count` lanes going one way lies, m.
    pub fn offset(&self, count: u8, lane: u8) -> f32 {
        let from_kerb = lane as f32 * LANE_WIDTH;
        if self.centred() {
            (count as f32 - 1.0) * LANE_WIDTH / 2.0 - from_kerb
        } else {
            (count as f32 - 0.5) * LANE_WIDTH - from_kerb
        }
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
    pub segment: SegmentId,
    /// Which of the lanes of its road going its way this is, from 0 at the
    /// kerb.
    pub lane: u8,
    /// The middle of the lane, from node to node. Positions on the edge are
    /// distances along it.
    pub path: Path,
    /// How much of each end of the lane lies inside a junction, m.
    start_trim: f32,
    end_trim: f32,
    /// Stretches that are too sharp to drive at the speed limit, in order.
    pub bends: Vec<Bend>,
}

impl Edge {
    /// Where the lane comes out of the junction at its start, as a position
    /// on the edge. A vehicle that turns onto the edge starts here.
    pub fn lane_start(&self) -> f32 {
        self.start_trim
    }

    /// Where the lane reaches the junction at its end. A vehicle that has to
    /// wait stops before here, and one that goes on leaves the lane here.
    pub fn lane_end(&self) -> f32 {
        self.length - self.end_trim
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

    pub fn lanes(&self) -> Lanes {
        Lanes {
            forward: self.forward.len() as u8,
            backward: self.backward.len() as u8,
        }
    }

    /// The middle of the surface of the road, from kerb to kerb: the middle
    /// of the road, unless it has more lanes one way than the other.
    pub fn surface(&self) -> Cow<'_, Path> {
        match self.lanes().shift() {
            0.0 => Cow::Borrowed(&self.centre),
            shift => Cow::Owned(Path::along(&self.curve, shift)),
        }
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
        self.added_nodes.extend(later.added_nodes);
        self.added_segments.extend(later.added_segments);
    }
}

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
        let lanes = Lanes {
            forward: 1,
            backward: two_way as u8,
        };
        self.add_segment_with(from, to, curve, speed_limit, lanes)
    }

    /// Adds a piece of road shaped by `curve`, which must run from the
    /// position of `from` to that of `to`. Panics if the two nodes are the
    /// same, if the speed limit is not a positive finite number, or if there
    /// is no lane forward or more than `MOST_LANES` either way.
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
        assert!(
            (1..=MOST_LANES).contains(&lanes.forward) && lanes.backward <= MOST_LANES,
            "a road cannot have {lanes:?}"
        );
        debug_assert!(curve.start().distance(self.node(from).pos) < 0.01);
        debug_assert!(curve.end().distance(self.node(to).pos) < 0.01);

        let id = SegmentId(self.segments.len() as u32);
        let back = curve.reversed();
        let forward = (0..lanes.forward)
            .map(|lane| {
                let offset = lanes.offset(lanes.forward, lane);
                self.push_edge((from, to), speed_limit, (id, lane), &curve, offset)
            })
            .collect();
        let backward = (0..lanes.backward)
            .map(|lane| {
                let offset = lanes.offset(lanes.backward, lane);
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
        self.edges.push(Edge {
            from,
            to,
            length,
            speed_limit,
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
        self.set_all(&edit.removed_segments, &edit.removed_nodes, false);
        self.set_all(&edit.added_segments, &edit.added_nodes, true);
    }

    /// Takes a recorded change back.
    pub fn revert(&mut self, edit: &Edit) {
        self.set_all(&edit.added_segments, &edit.added_nodes, false);
        self.set_all(&edit.removed_segments, &edit.removed_nodes, true);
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
        ends.into_iter().for_each(|node| self.shape_junction(node));
    }

    /// Works out how much room the junction at `node` takes from each road
    /// that meets there, and the turns through it.
    fn shape_junction(&mut self, node: NodeId) {
        // The roads in order round the node, by the angle they leave it at.
        let mut arms: Vec<(f32, SegmentId, f32)> = self
            .segments_at(node)
            .into_iter()
            .map(|segment| {
                let road = self.segment(segment);
                let direction = road.direction_from(node);
                let angle = direction.y.atan2(direction.x);
                (angle, segment, road.lanes().half_width())
            })
            .collect();
        arms.sort_by(|a, b| a.0.total_cmp(&b.0));

        // The way each arm heads a little way out from the node: a road
        // that peels off beside another leaves in the same direction, and
        // only shows it turns away further out.
        let out: Vec<Vec2> = arms
            .iter()
            .map(|&(_, segment, _)| {
                let road = self.segment(segment);
                let length = road.centre.length();
                let along = (2.0 * LANE_WIDTH).min(length / 2.0);
                let at = if road.from == node {
                    along
                } else {
                    length - along
                };
                (road.centre.point_at(at) - self.node(node).pos).normalize_or_zero()
            })
            .collect();
        // The arm that each arm runs most straight on into, if they run on.
        let ahead: Vec<Option<usize>> = (0..arms.len())
            .map(|place| {
                let back = -out[place];
                (0..arms.len())
                    .filter(|&other| other != place && runs_on(back, out[other]))
                    .max_by(|&a, &b| back.dot(out[a]).total_cmp(&back.dot(out[b])))
            })
            .collect();
        let straight_through: Vec<bool> = (0..arms.len())
            .map(|place| ahead[place].is_some_and(|other| ahead[other] == Some(place)))
            .collect();

        // Where a road peels off beside a road that goes straight through,
        // the lane it takes is the kerb lane, and the lanes beside go on
        // where they are: no room is needed for them to move across.
        let peeling = straight_through.iter().any(|&through| !through)
            && straight_through.iter().any(|&through| through);

        for (place, &(angle, segment, half_width)) in arms.iter().enumerate() {
            // The road is cut back to where its kerb meets the kerb of a
            // neighbour, the wider of the two, and a little more for the
            // rounded corner. Between roads in a straight line there is
            // nothing to cut, unless one is wider: then the lanes need room
            // to move across.
            let count = arms.len();
            let neighbours = [(place + 1) % count, (place + count - 1) % count];
            let setback = if count < 2 {
                0.0
            } else {
                neighbours
                    .into_iter()
                    .map(|other| {
                        let (other_angle, _, other_half_width) = arms[other];
                        let apart = (other_angle - angle).rem_euclid(TAU);
                        let gap = apart.min(TAU - apart);
                        // A road that goes straight through is not cut back
                        // for a road that peels off beside it, as a slip road
                        // does: that road alone is cut back to where it comes
                        // apart.
                        let peels_off = straight_through[place] && !straight_through[other];
                        let corner = if gap < SIDE_BY_SIDE && peels_off {
                            0.0
                        } else if gap < SIDE_BY_SIDE {
                            let (_, other, _) = arms[other];
                            self.comes_apart(node, segment, other, half_width + other_half_width)
                        } else if gap < PI {
                            (half_width.max(other_half_width) + CORNER) / (gap / 2.0).tan()
                        } else {
                            0.0
                        };
                        // Coming in along this road, going out along the other.
                        let straight =
                            runs_on(-Vec2::from_angle(angle), Vec2::from_angle(other_angle));
                        let taper = if straight && !peeling {
                            TAPER * (half_width - other_half_width).abs()
                        } else {
                            0.0
                        };
                        corner.max(taper)
                    })
                    .fold(0.0, f32::max)
            };
            let road = &self.segments[segment.0 as usize];
            let (leaving, arriving) = if road.from == node {
                (road.forward.clone(), road.backward.clone())
            } else {
                (road.backward.clone(), road.forward.clone())
            };
            for edge in leaving {
                let edge = &mut self.edges[edge.0 as usize];
                edge.start_trim = setback.min(MOST_OF_LANE * edge.length);
            }
            for edge in arriving {
                let edge = &mut self.edges[edge.0 as usize];
                edge.end_trim = setback.min(MOST_OF_LANE * edge.length);
            }
        }

        for entry in self.in_edges(node).to_vec() {
            self.turns[entry.0 as usize].clear();
        }
        for (entry, exit) in lanes::links(self, node) {
            let (lane_in, lane_out) = (self.edge(entry), self.edge(exit));
            let (from, to) = (lane_in.lane_end(), lane_out.lane_start());
            let curve = Bezier::between(
                lane_in.path.point_at(from),
                lane_in.path.direction_at(from),
                lane_out.path.point_at(to),
                lane_out.path.direction_at(to),
            );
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
        (lane.start_trim, lane.end_trim)
    }

    /// The turn from the end of `entry` onto `exit`, if they meet.
    pub fn turn(&self, entry: EdgeId, exit: EdgeId) -> Option<&Turn> {
        self.turns[entry.0 as usize]
            .iter()
            .find(|turn| turn.exit == exit)
    }

    /// The turn from the end of `entry` onto any lane beside `way`, if there
    /// is one.
    pub fn turn_into(&self, entry: EdgeId, way: EdgeId) -> Option<&Turn> {
        let way = self.edge(way);
        self.turns[entry.0 as usize].iter().find(|turn| {
            let exit = self.edge(turn.exit);
            exit.segment == way.segment && exit.from == way.from
        })
    }

    /// Every turn from the end of `entry`.
    pub fn turns(&self, entry: EdgeId) -> &[Turn] {
        &self.turns[entry.0 as usize]
    }

    /// Whether a driver on the road of `entry` can carry on along the road
    /// of `exit` from one lane or another.
    pub fn leads_to(&self, entry: EdgeId, exit: EdgeId) -> bool {
        let way = self.way_of(exit);
        self.lanes_beside(entry)
            .iter()
            .any(|&lane| self.turn_into(lane, way).is_some())
    }

    /// The ways that `lane` leads at its end, as arrows.
    pub fn arrows(&self, lane: EdgeId) -> Arrows {
        (self.turns(lane).iter())
            .map(|turn| lanes::turning(self, lane, turn.exit))
            .collect()
    }

    /// The arrows the player painted on `lane`, if they still fit the
    /// junction at its end: if the lane could go the same ways as when they
    /// were painted.
    pub fn arrows_set(&self, lane: EdgeId) -> Option<Arrows> {
        let &(arrows, offered) = self.arrows.get(&lane)?;
        (offered == lanes::offered(self, lane)).then_some(arrows)
    }

    /// Paints `arrows` on a live lane, or with `None` leaves it to the rule,
    /// and works out the turns at its end again. Arrows for ways the lane
    /// cannot go are left out.
    pub fn set_arrows(&mut self, lane: EdgeId, arrows: Option<Arrows>) {
        assert!(self.edge_is_live(lane), "{lane:?} is not live");
        let offered = lanes::offered(self, lane);
        match arrows {
            Some(arrows) => self
                .arrows
                .insert(lane, (Arrows(arrows.0 & offered.0), offered)),
            None => self.arrows.remove(&lane),
        };
        self.shape_junction(self.edge(lane).to);
    }

    /// Every lane in to and out of `node`, in order.
    fn lanes_at(&self, node: NodeId) -> Vec<EdgeId> {
        let mut lanes = [self.in_edges(node), self.out_edges(node)].concat();
        lanes.sort_by_key(|lane| lane.0);
        lanes
    }

    /// The connections the player chose at `node`, as pairs of the lane in
    /// and the lane out, if they still fit the junction: if the lanes there
    /// are the same as when they were chosen.
    pub fn connections_set(&self, node: NodeId) -> Option<&[(EdgeId, EdgeId)]> {
        let (links, lanes) = self.connections.get(&node)?;
        (*lanes == self.lanes_at(node)).then_some(links.as_slice())
    }

    /// Joins the lanes at a live node as `links` say, in place of the rule
    /// and the arrows, or with `None` leaves them to those again, and works
    /// out the turns there again. Pairs that are not a lane into the node
    /// and a lane out of it are left out.
    pub fn set_connections(&mut self, node: NodeId, links: Option<Links>) {
        assert!(self.node_is_live(node), "{node:?} is not live");
        match links {
            Some(mut links) => {
                links.retain(|&(entry, exit)| {
                    self.in_edges(node).contains(&entry) && self.out_edges(node).contains(&exit)
                });
                links.sort_by_key(|&(entry, exit)| (entry.0, exit.0));
                links.dedup();
                self.connections.insert(node, (links, self.lanes_at(node)));
            }
            None => {
                self.connections.remove(&node);
            }
        }
        self.shape_junction(node);
    }

    /// What the player chose for the lanes at a live node, to put back
    /// with `set_lane_rules`.
    pub fn lane_rules(&self, node: NodeId) -> LaneRules {
        LaneRules {
            arrows: (self.in_edges(node).iter())
                .map(|&lane| (lane, self.arrows.get(&lane).copied()))
                .collect(),
            connections: self.connections.get(&node).cloned(),
        }
    }

    /// Puts back what the player chose for the lanes at a live node, as
    /// `lane_rules` gave it when the lanes in were the same, and works out
    /// the turns there again.
    pub fn set_lane_rules(&mut self, node: NodeId, rules: &LaneRules) {
        for &(lane, arrows) in &rules.arrows {
            match arrows {
                Some(arrows) => self.arrows.insert(lane, arrows),
                None => self.arrows.remove(&lane),
            };
        }
        match &rules.connections {
            Some(connections) => self.connections.insert(node, connections.clone()),
            None => self.connections.remove(&node),
        };
        self.shape_junction(node);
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
        direction.y.atan2(direction.x)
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
mod tests {
    use super::*;
    use crate::testing::straight;

    /// A two-way bend from the origin east and round to the south.
    fn bend(graph: &mut Graph) -> SegmentId {
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(40.0, 40.0));
        let curve = Bezier::around(Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.0, 40.0));
        graph.add_segment(a, b, curve, 10.0, true)
    }

    #[test]
    fn a_rebuilt_or_split_road_has_lanes_in_place_of_the_old_ones() {
        let mut graph = Graph::new();
        let road = bend(&mut graph);
        let (a, b) = (graph.segment(road).from, graph.segment(road).to);
        let old = graph.segment(road).clone();
        let (out, back) = (old.forward[0], old.backward[0]);
        assert!(graph.lanes_in_place_of(out).is_empty());

        // Rebuilt with two lanes each way: each old lane is by the kerb.
        graph.remove_segment(road);
        let wide = graph.add_segment_with(a, b, old.curve, 10.0, Lanes::two_way(2));
        let wide = graph.segment(wide).clone();
        assert_eq!(graph.lanes_in_place_of(out), vec![wide.forward[0]]);
        assert_eq!(graph.lanes_in_place_of(back), vec![wide.backward[0]]);
        // The outer lane of the wide road goes back to the only lane.
        graph.remove_segment(graph.edge(wide.forward[0]).segment);
        let narrow = graph.add_segment_with(a, b, old.curve, 10.0, Lanes::two_way(1));
        let narrow = graph.segment(narrow).clone();
        assert_eq!(
            graph.lanes_in_place_of(wide.forward[1]),
            vec![narrow.forward[0]]
        );

        // Split in two at a new junction half way: a lane in each piece, in
        // the order driven.
        graph.remove_segment(graph.edge(narrow.forward[0]).segment);
        let middle = old.curve.point(0.5);
        let c = graph.add_node(middle.x, middle.y);
        let first = old.curve.part(0.0, 0.5).pinned(graph.node(a).pos, middle);
        let second = old.curve.part(0.5, 1.0).pinned(middle, graph.node(b).pos);
        let first = graph.add_segment_with(a, c, first, 10.0, Lanes::two_way(1));
        let second = graph.add_segment_with(c, b, second, 10.0, Lanes::two_way(1));
        let (first, second) = (graph.segment(first).clone(), graph.segment(second).clone());
        assert_eq!(
            graph.lanes_in_place_of(out),
            vec![first.forward[0], second.forward[0]]
        );
        assert_eq!(
            graph.lanes_in_place_of(back),
            vec![second.backward[0], first.backward[0]]
        );

        // A road from one end to somewhere else is not in its place.
        graph.remove_segment(graph.edge(second.forward[0]).segment);
        let d = graph.add_node(80.0, 0.0);
        graph.add_road(c, d, 10.0);
        assert!(graph.lanes_in_place_of(out).is_empty());
    }

    #[test]
    fn only_a_road_along_the_old_one_its_way_and_at_its_level_is_in_its_place() {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
        let line = Bezier::straight(Vec2::ZERO, Vec2::new(100.0, 0.0));
        let old = graph.add_segment_with(a, b, line, 10.0, Lanes::two_way(1));
        let (out, back) = (
            graph.segment(old).forward[0],
            graph.segment(old).backward[0],
        );
        graph.remove_segment(old);
        let try_road = |graph: &mut Graph, from, to, curve, lanes| {
            let road = graph.add_segment_with(from, to, curve, 10.0, lanes);
            let found = (graph.lanes_in_place_of(out), graph.lanes_in_place_of(back));
            graph.remove_segment(road);
            found
        };

        // One-way the other way: nothing for the way out, the lane for the
        // way back.
        let reversed = Bezier::straight(Vec2::new(100.0, 0.0), Vec2::ZERO);
        let (found_out, found_back) = try_road(&mut graph, b, a, reversed, Lanes::one_way(1));
        assert!(found_out.is_empty());
        assert_eq!(found_back.len(), 1);

        // A two-way road made one-way: nothing for the way it lost.
        let (found_out, found_back) = try_road(&mut graph, a, b, line, Lanes::one_way(2));
        assert_eq!(found_out.len(), 1);
        assert!(found_back.is_empty());

        // An S-bend between the same ends that crosses the old line half way.
        let s_bend = Bezier([
            Vec2::ZERO,
            Vec2::new(33.0, 30.0),
            Vec2::new(66.0, -30.0),
            Vec2::new(100.0, 0.0),
        ]);
        let found = try_road(&mut graph, a, b, s_bend, Lanes::two_way(1));
        assert_eq!(found, (Vec::new(), Vec::new()));

        // Pieces that meet over the middle a level up.
        let c = graph.add_node_at_level(50.0, 0.0, 1);
        let first = Bezier::straight(Vec2::ZERO, Vec2::new(50.0, 0.0));
        let second = Bezier::straight(Vec2::new(50.0, 0.0), Vec2::new(100.0, 0.0));
        graph.add_segment_with(a, c, first, 10.0, Lanes::two_way(1));
        graph.add_segment_with(c, b, second, 10.0, Lanes::two_way(1));
        assert!(graph.lanes_in_place_of(out).is_empty());
    }

    #[test]
    fn lanes_of_a_bend_lie_either_side_and_differ_in_length() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        let segment = graph.segment(segment).clone();
        let (forward, backward) = (segment.forward[0], segment.backward[0]);

        // Turning right, the lane out is the inside one.
        assert!(graph.edge(forward).length < segment.centre.length());
        assert!(graph.edge(backward).length > segment.centre.length());
        // Heading east at the start, right is south.
        let start = graph.lane_point(forward, 0.0);
        assert!(start.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
        // The lane back ends beside it, on the north side, heading west.
        let length = graph.edge(backward).length;
        let end = graph.lane_point(backward, length);
        assert!(end.distance(Vec2::new(0.0, -LANE_WIDTH / 2.0)) < 1e-3);
        assert!((graph.heading(backward, length).abs() - std::f32::consts::PI).abs() < 1e-3);
        // The inside lane is shorter than the straight line between the nodes.
        assert!(graph.least_time(segment.from, segment.to) <= graph.free_flow_time(forward));
    }

    #[test]
    fn removed_parts_leave_the_network_and_come_back_unchanged() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        let (from, to) = (graph.segment(segment).from, graph.segment(segment).to);
        let forward = graph.segment(segment).forward[0];

        graph.remove_segment(segment);
        graph.remove_node(to);
        let edit = Edit {
            removed_segments: vec![segment],
            removed_nodes: vec![to],
            ..Edit::default()
        };
        assert!(!graph.edge_is_live(forward) && !graph.node_is_live(to));
        assert!(graph.out_edges(from).is_empty() && graph.segments_at(from).is_empty());
        assert_eq!(graph.live_nodes().collect::<Vec<_>>(), [from]);
        // The data is still there for whoever holds the id.
        assert_eq!(graph.edge(forward).to, to);

        graph.revert(&edit);
        assert!(graph.edge_is_live(forward) && graph.node_is_live(to));
        assert_eq!(graph.out_edges(from), [forward]);
        assert_eq!(graph.segments_at(to), [segment]);

        graph.apply(&edit);
        assert_eq!(graph.live_segments().count(), 0);
    }

    /// Four 100 m streets meeting at the origin. Returns the lanes in to the
    /// middle and out of it, for the arms to the east, south, west and north.
    fn crossroads(graph: &mut Graph) -> ([EdgeId; 4], [EdgeId; 4]) {
        let middle = graph.add_node(0.0, 0.0);
        let mut lanes = ([EdgeId(0); 4], [EdgeId(0); 4]);
        for (arm, (x, y)) in [(100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)]
            .into_iter()
            .enumerate()
        {
            let end = graph.add_node(x, y);
            (lanes.0[arm], lanes.1[arm]) = graph.add_road(end, middle, 10.0);
        }
        lanes
    }

    #[test]
    fn junction_takes_room_and_turns_join_the_lanes() {
        let mut graph = Graph::new();
        let (into, out) = crossroads(&mut graph);
        let (east, south, west, north) = (0, 1, 2, 3);

        // Each lane stops a lane and a rounded corner short of the middle,
        // and starts as far out. At the far end of the street nothing is cut.
        let setback = LANE_WIDTH + CORNER;
        assert!((graph.edge(into[west]).lane_end() - (100.0 - setback)).abs() < 1e-3);
        assert!((graph.edge(out[east]).lane_start() - setback).abs() < 1e-3);
        assert_eq!(graph.edge(into[west]).lane_start(), 0.0);
        assert_eq!(graph.edge(out[east]).lane_end(), 100.0);

        // Driving east: straight on, right to the south, left to the north.
        let turn = |exit: usize| graph.turn(into[west], out[exit]).unwrap();
        assert!((turn(east).length - 2.0 * setback).abs() < 1e-3);
        assert!(turn(east).speed.is_infinite());
        let quarter = std::f32::consts::FRAC_PI_2;
        let (tight, wide) = (setback - LANE_WIDTH / 2.0, setback + LANE_WIDTH / 2.0);
        assert!((turn(south).length - tight * quarter).abs() < 0.05);
        assert!((turn(north).length - wide * quarter).abs() < 0.05);
        assert!((turn(south).speed - comfortable_speed(tight)).abs() < 0.2);
        assert!(turn(north).speed > turn(south).speed);
        // Back the way it came is a turn too.
        assert!(graph.turn(into[west], out[west]).is_some());
        assert!(graph.turn(into[west], into[east]).is_none());

        // Half way round the left turn a vehicle is inside the junction,
        // facing north-east.
        let lane_end = graph.edge(into[west]).lane_end();
        let middle_of_turn = lane_end + turn(north).length / 2.0;
        let (point, facing) = graph.place(into[west], Some(out[north]), middle_of_turn);
        assert!(point.length() < setback, "{point}");
        assert!(
            facing.distance(Vec2::new(1.0, -1.0).normalize()) < 0.01,
            "{facing}"
        );
        // Before the end of the lane it is on the lane, facing east.
        let (point, facing) = graph.place(into[west], Some(out[north]), lane_end - 1.0);
        assert!(point.distance(Vec2::new(-setback - 1.0, LANE_WIDTH / 2.0)) < 1e-3);
        assert!(facing.distance(Vec2::X) < 1e-4);
    }

    #[test]
    fn a_road_with_more_lanes_one_way_is_wider_on_that_side() {
        let lopsided = Lanes {
            forward: 3,
            backward: 2,
        };
        assert_eq!(lopsided.kerbs(), (3.0 * LANE_WIDTH, 2.0 * LANE_WIDTH));
        assert_eq!(lopsided.half_width(), 3.0 * LANE_WIDTH);
        assert_eq!(
            Lanes::two_way(2).kerbs(),
            (2.0 * LANE_WIDTH, 2.0 * LANE_WIDTH)
        );
        // A one-way road with one lane is as wide as a street, with its lane
        // on the right; with more it has them either side of its middle.
        assert_eq!(Lanes::one_way(1).kerbs(), (LANE_WIDTH, LANE_WIDTH));
        assert_eq!(Lanes::one_way(2).kerbs(), (LANE_WIDTH, LANE_WIDTH));
        assert_eq!(Lanes::one_way(1).shift(), 0.0);
        // The surface of a lopsided road lies half a lane to the wide side.
        assert_eq!(lopsided.shift(), LANE_WIDTH / 2.0);
    }

    #[test]
    fn a_road_that_peels_off_beside_one_that_carries_on_is_cut_back_to_where_they_come_apart() {
        // A long road east, and a one-way road that leaves it heading east
        // too and bends off to the south.
        let mut graph = Graph::new();
        let [west, fork, east, south] = [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (120.0, 50.0)]
            .map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, west, fork, Lanes::two_way(2));
        let (lanes, _) = straight(&mut graph, fork, east, Lanes::two_way(2));
        let on = graph.edge(lanes[0]).segment;
        let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(120.0, 50.0));
        let ramp = graph.add_segment_with(fork, south, curve, 14.0, Lanes::one_way(1));

        // The road that carries straight on is not cut back, so the
        // junction does not eat into it. The ramp that peels off is cut back
        // to where their kerbs part, not to most of its length.
        let (on_setback, ramp_setback) = (graph.setbacks(on).0, graph.setbacks(ramp).0);
        assert!(on_setback < 1.0, "{on_setback}");
        assert!(ramp_setback < 80.0, "{ramp_setback}");
        let road = graph.segment(ramp);
        let parted = road.centre.point_at(ramp_setback);
        let apart = graph.segment(on).centre.nearest(parted).1;
        assert!(apart > 2.0 * LANE_WIDTH + LANE_WIDTH - 0.5, "{apart}");
    }

    #[test]
    fn junction_is_reshaped_when_a_road_goes() {
        let mut graph = Graph::new();
        let (into, out) = crossroads(&mut graph);
        let (east, south, west, north) = (0, 1, 2, 3);
        for arm in [south, north] {
            graph.remove_segment(graph.edge(into[arm]).segment);
        }
        // What is left is one straight street: nothing to cut, nothing to turn.
        assert!((graph.edge(into[west]).lane_end() - 100.0).abs() < 1e-3);
        assert!(graph.edge(out[east]).lane_start() < 1e-3);
        assert!(graph.turn(into[west], out[east]).unwrap().length < 1e-3);
        assert!(graph.turn(into[west], out[south]).is_none());
        let (point, _) = graph.place(into[west], Some(out[east]), 100.0);
        assert!(point.distance(Vec2::new(0.0, LANE_WIDTH / 2.0)) < 1e-3);
    }

    #[test]
    fn sharp_bends_are_marked_with_the_speed_to_take_them_at() {
        // The same 40 m radius bend as a fast road and as a slow street.
        let mut graph = Graph::new();
        let mut bend_at = |y: f32, speed_limit: f32| {
            let (a, b) = (graph.add_node(0.0, y), graph.add_node(40.0, y + 40.0));
            let curve = Bezier::around(
                Vec2::new(0.0, y),
                Vec2::new(40.0, y),
                Vec2::new(40.0, y + 40.0),
            );
            let segment = graph.add_segment(a, b, curve, speed_limit, true);
            let segment = graph.segment(segment);
            let slowest = |edge: EdgeId| {
                let bends = &graph.edge(edge).bends;
                bends
                    .iter()
                    .map(|bend| bend.speed)
                    .fold(f32::INFINITY, f32::min)
            };
            (slowest(segment.forward[0]), slowest(segment.backward[0]))
        };

        // The inside lane is tighter, so slower.
        let (inside, outside) = bend_at(0.0, 20.0);
        let expected = comfortable_speed(40.0 - LANE_WIDTH / 2.0);
        assert!((inside - expected).abs() < 0.3, "{inside} m/s");
        assert!(outside > inside && outside < 20.0);
        // At a limit below what the bend allows there is nothing to mark.
        assert_eq!(bend_at(100.0, 8.0), (f32::INFINITY, f32::INFINITY));
        // Nor on a straight street.
        let (a, b) = (graph.add_node(0.0, 300.0), graph.add_node(90.0, 300.0));
        let straight = graph.add_road(a, b, 30.0).0;
        assert!(graph.edge(straight).bends.is_empty());
    }

    #[test]
    #[should_panic(expected = "a road still ends at")]
    fn node_with_a_road_cannot_be_removed() {
        let mut graph = Graph::new();
        let segment = bend(&mut graph);
        graph.remove_node(graph.segment(segment).from);
    }
}
