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
//!   arc through the pointer, round to behind where it started. An arc of
//!   more than a third of a circle is built as equal pieces of one circle,
//!   so that it stays round, all with one click. Asking for a straight
//!   road, or pointing nearly all the way round, gives a straight one
//!   instead of a refusal.
//! - A road drawn across others makes a junction with each.
//! - A plan that cannot be built says exactly why and where.
//! - Faint guide lines carry on from the roads that are there, straight on
//!   and at right angles, and the end of a road sticks to them.
//! - A one-way road drawn from the end of another one-way road carries on
//!   from it, and one drawn onto the start of one runs into it, even where
//!   another road already does: that splits a wide road into narrower ones,
//!   or joins narrow ones into a wide one, lane by lane. Roads in a fork may
//!   leave each other at any angle, as long as they come apart. The preview
//!   shows which lanes lead into which.
//! - A one-way road drawn off the side of a road, out to the right of its
//!   traffic and along it, is a slip road: it leaves along the road, and the
//!   road gains a lane by the kerb before it, long enough to slow down in
//!   from the road's speed. One drawn onto the side of a road from the right
//!   joins it the same way, by a lane after it to speed up in, which then
//!   ends.
//! - A one-way road runs the way it is drawn, from the first click to the
//!   pointer. The player can flip it, to draw it from its end: its traffic
//!   then runs from the pointer to the first click. So a slip road on is
//!   pulled out of the road it joins, the same as a slip road off. A plan
//!   always runs the way of the traffic, whichever way it was drawn.
//! - A one-way road that leaves along one road, with its end brought to the
//!   side of another, snaps to the arc that runs into that road along its
//!   traffic, where there is one close by. That makes the loop of a
//!   cloverleaf in two clicks. Straight across between two roads side by
//!   side stays straight: the tool does not make a turn back of it.
//! - The player can turn that lane off. Then the slip road leaves straight
//!   from the kerb lane, or joins straight into it, and the road keeps the
//!   lanes it had. A slip road is built that way too where its lane has no
//!   room: where the road has all the lanes it can, or too near a junction.
//!   It is never refused for want of its lane.
//! - In Bend mode a piece of road is drawn by its corner: a click where it
//!   starts, a click on the corner that it aims at, and a click where it
//!   ends. It leaves the start towards the corner and arrives at the end
//!   coming from it, and never reaches the corner. A piece that carries on
//!   from a road has its corner on the line straight ahead, so the two
//!   never meet at a kink, and so has a slip road, along the traffic it
//!   leaves. With help, the second leg turns to a round angle from the
//!   first, and the end sticks to the place where both legs are as long:
//!   the bend is then very nearly an arc of a circle.
//! - A road that bends says its radius, and an arc how far it turns. An arc
//!   that carries on from a bend sticks to the circle of that bend while
//!   the pointer is close to it, so that a bend can go on round one circle.
//! - The player can hold a radius. A road that has a direction to leave in
//!   is then the arc of that radius, and the pointer picks only the side and
//!   how far round. Its end joins a junction or a road only where its circle
//!   goes there: the radius does not give way. So the four loops of a
//!   cloverleaf can all be the same. A road drawn in Bend mode takes no
//!   notice of the hold: it goes by its corner.
//!
//! - The player picks the level of the next point, and a road between
//!   points at different levels is a ramp (see `elevation`). The pointer
//!   sticks only to junctions and roads at that level, and a road crosses
//!   those at other levels with no junction.
//!
//! The grid and the parallel road are layouts: several pieces of road worked
//! out together, tried on a copy of the roads, and built as one change.

use std::f32::consts::TAU;
use std::fmt;

use glam::Vec2;

use crate::curve::{Arc, Bezier, Path};
use crate::elevation::{self, Meeting, RAMP_LENGTH};
use crate::graph::{
    Edit, Graph, LANE_WIDTH, LEAST_LANE, Lanes, MOST_LANES, NodeId, SLIP_ANGLE, Segment, SegmentId,
    roomy_length, runs_on, square_room,
};
use crate::terrain::{Ground, LONGEST_BRIDGE};
use crate::world::World;

/// Shortest road, m. A piece of road between junctions needs room for
/// them as well (see `short_between_junctions`).
pub const MIN_LENGTH: f32 = LEAST_LANE;
/// The room that the roads the game lays out itself leave between two
/// junctions of streets that meet square on, m: grids, the arcs and corners
/// of the quick turn, the lanes beside slip roads, and the arms of a
/// roundabout. The road tool lets the player go closer.
pub const STREET_ROOM: f32 = 2.0 * square_room(LANE_WIDTH) + LEAST_LANE;
/// Tightest bend, as the radius of the middle of the road, m.
pub const MIN_RADIUS: f32 = 10.0;
/// Sharpest angle at which two roads may meet, degrees.
pub const MIN_ANGLE: f32 = 20.0;
/// The most an arc turns, degrees. Further round than this it would come
/// back beside its own start, so the road is straight instead.
const MOST_TURN: f32 = 300.0;
/// The most one piece of an arc turns, degrees. One curve is within a few
/// centimetres of a circle up to here, and its lanes with it. An arc that
/// turns more is built as equal pieces.
const PIECE_TURN: f32 = 120.0;
/// An arc joins the side of a road where it arrives within this angle of
/// the traffic there, degrees.
const ROUND_JOIN: f32 = 1.0;
/// With help, an arc that carries on from a bend sticks to the circle of
/// that bend while the pointer is within this share of its reach of the
/// circle, measured across the road at the pointer. A share of the reach,
/// and not of the radius, so that the end of the road never jumps further
/// from the pointer than it does to a junction or a guide line, and so that
/// it is the same distance on screen however far the map is zoomed. Half
/// the reach leaves room to pick another radius close to that of the bend.
const BEND_PULL: f32 = 0.5;
/// The largest radius that the player can hold, m.
pub const MOST_HOLD: f32 = 500.0;
/// A road drawn from the side of one road to the side of another is not
/// made an arc that turns back: a half circle, to within this angle,
/// degrees. Between two roads side by side, straight across is the more
/// usual road.
const TURN_BACK: f32 = 15.0;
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
/// Guide lines come from junctions and road ends this close to the pointer,
/// m.
const GUIDE_RANGE: f32 = 400.0;
/// Two guide lines closer to parallel than this, as the sine of the angle
/// between them, are not worth lining up with both.
const GUIDES_PARALLEL: f32 = 0.1;
/// How close the end of a piece of a layout has to be to a junction or a
/// road to join it, m.
const JOIN: f32 = 0.5;
/// A line of a grid this close to a road that runs the same way is already
/// there, m.
const COVERED: f32 = 1.0;
/// A grid started in open ground lines up with the nearest road this close,
/// m.
const GRID_ALIGN: f32 = 150.0;
/// Most blocks along each side of a grid.
const MOST_BLOCKS: f32 = 16.0;
/// A parallel road carries on through a junction along the road that goes
/// on within this angle of straight on, degrees.
const FOLLOW: f32 = 30.0;
/// How hard drivers slow down or speed up in the lane beside a slip road,
/// m/s². Sets how long the lane is: about 50 m on a 50 km/h road.
const SLIP_ACCEL: f32 = 2.0;
/// The shortest lane beside a slip road, m.
const SHORTEST_SLIP_LANE: f32 = 20.0;
/// The corner of a bend is at least this far from where the bend starts,
/// m: any nearer, and it gives no sure direction.
const CORNER_AHEAD: f32 = 1.0;
/// The place where both legs of a bend are as long is marked while the
/// pointer is within this many times its reach of it.
const EVEN_NEAR: f32 = 4.0;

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

    pub fn is_free(&self) -> bool {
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
    /// The lanes of the road to build.
    pub lanes: Lanes,
    /// The level of the next point of the road.
    pub level: i8,
    /// Draw a one-way road from its end: its traffic runs from the pointer
    /// to where the road was started. Does nothing for a two-way road.
    pub flipped: bool,
    /// Give the road a lane beside each slip road. Without it a slip road
    /// leaves straight from the kerb lane, or joins straight into it.
    pub slip_lane: bool,
    /// The radius that the player holds, m. A road that has a direction to
    /// leave in is then the arc of this radius, and the pointer picks only
    /// the side and how far round. See `Options::held`.
    pub hold: Option<f32>,
}

impl Options {
    /// Whether the traffic of the road runs from the pointer to its start.
    fn runs_back(&self) -> bool {
        self.flipped && self.lanes.backward == 0
    }

    /// What to multiply a direction of the traffic of the road by for the
    /// direction in which the road is drawn there, and the other way round:
    /// -1 for a road drawn from its end, else 1.
    fn sign(&self) -> f32 {
        if self.runs_back() { -1.0 } else { 1.0 }
    }

    /// The radius held, m, where the hold applies: asking for a straight
    /// road, or for no help, wins over it.
    fn held(&self) -> Option<f32> {
        (self.hold)
            .filter(|_| self.assist && !self.straight)
            .map(|radius| radius.clamp(MIN_RADIUS, MOST_HOLD))
    }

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
    /// Would leave a piece of road `length` m long between two junctions,
    /// where they need it to be `needs` m.
    ShortPiece {
        at: Vec2,
        length: f32,
        needs: f32,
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
    /// Bends more tightly than a road can.
    TooTight {
        at: Vec2,
        radius: f32,
    },
    /// Climbs or drops too steeply: it is `length` m long and needs
    /// `needs` m for the levels it changes.
    Steep {
        at: Vec2,
        length: f32,
        needs: f32,
    },
    /// Crosses another road too close in height to pass over or under it,
    /// and not at the same level to meet it.
    Clash {
        at: Vec2,
    },
    /// Ends over or under another road, where it would stand on it.
    OverRoad {
        at: Vec2,
    },
    /// Runs outside the unlocked map tiles.
    LockedTile {
        at: Vec2,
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
            | Problem::LongBridge { at, .. }
            | Problem::TooTight { at, .. }
            | Problem::Steep { at, .. }
            | Problem::Clash { at }
            | Problem::OverRoad { at }
            | Problem::LockedTile { at } => Some(at),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Problem::TooShort { length } => write!(
                out,
                "Too short: {length:.1} m. A road is at least {MIN_LENGTH} m long."
            ),
            Problem::TooShallow { degrees, .. } => write!(
                out,
                "Too sharp: the roads meet at {degrees:.0}°. They need {MIN_ANGLE}° or more."
            ),
            // Rounded so that what it has is less than what it needs.
            Problem::ShortPiece { length, needs, .. } => write!(
                out,
                "Too close to a junction: {} m. Join the junction or leave {} m.",
                length.floor(),
                needs.ceil()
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
            Problem::TooTight { radius, .. } => write!(
                out,
                "Too tight: a bend of {radius:.0} m. Bends need {MIN_RADIUS} m or more."
            ),
            Problem::Steep { length, needs, .. } => write!(
                out,
                "Too steep: {length:.0} m to change level. A ramp needs {needs:.0} m."
            ),
            Problem::Clash { .. } => write!(
                out,
                "Crosses a road part way up a ramp. Cross a whole level above or below, or at the same level."
            ),
            Problem::OverRoad { .. } => write!(
                out,
                "A raised road cannot end over another road. Carry on past it."
            ),
            Problem::LockedTile { .. } => write!(
                out,
                "Outside unlocked land. Unlock an adjacent map tile first."
            ),
        }
    }
}

/// A place where a planned road crosses an existing one, or runs through
/// a junction or road end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// The road it crosses, and how far along that road's middle, or the
    /// junction it runs through.
    pub on: Anchor,
    /// Distance along the planned road, m.
    pub along: f32,
    pub point: Vec2,
    /// The level of the junction there, or of the road passed.
    pub level: i8,
}

/// The shape of the middle of a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// One curve, built as one piece of road between two junctions.
    Curve(Bezier),
    /// An arc of a circle. One that turns more than `PIECE_TURN` turns too
    /// far for one curve to be round: it is built as pieces that each turn
    /// less.
    Arc(Arc),
}

impl Shape {
    pub fn start(&self) -> Vec2 {
        self.point(0.0)
    }

    pub fn end(&self) -> Vec2 {
        self.point(1.0)
    }

    /// The point at `t`, from 0 at the start to 1 at the end.
    pub fn point(&self, t: f32) -> Vec2 {
        match self {
            Shape::Curve(curve) => curve.point(t),
            Shape::Arc(arc) => arc.point(t),
        }
    }

    /// Unit direction of travel at `t`.
    pub fn direction(&self, t: f32) -> Vec2 {
        match self {
            Shape::Curve(curve) => curve.direction(t),
            Shape::Arc(arc) => arc.direction(t),
        }
    }

    /// The same path driven the other way.
    fn reversed(&self) -> Shape {
        match self {
            Shape::Curve(curve) => Shape::Curve(curve.reversed()),
            Shape::Arc(arc) => Shape::Arc(arc.reversed()),
        }
    }

    /// The shape as a line of points. Its parameter is `t`.
    fn line(&self) -> Path {
        match self {
            Shape::Curve(curve) => Path::along(curve, 0.0),
            Shape::Arc(arc) => Path::along_arc(arc),
        }
    }

    /// The tightest turn anywhere on it, as a radius in metres.
    fn radius(&self) -> f32 {
        match self {
            Shape::Curve(curve) => curve.tightest_radius(),
            Shape::Arc(arc) => arc.radius,
        }
    }

    /// How many pieces of road the stretch from `from` to `to` is built as:
    /// the fewest equal pieces of an arc that each turn `PIECE_TURN` at
    /// most.
    fn piece_count(&self, from: f32, to: f32) -> usize {
        match self {
            Shape::Curve(_) => 1,
            Shape::Arc(arc) => pieces_to_turn(arc.turn * (to - from)),
        }
    }

    /// The curve of each piece of road that the stretch from `from` to `to`
    /// is built as, in order. The pieces of an arc are arcs of its circle,
    /// each leaving where the one before arrived, in the same direction.
    fn pieces(&self, from: f32, to: f32) -> Vec<Bezier> {
        match self {
            Shape::Curve(curve) => vec![curve.part(from, to)],
            Shape::Arc(arc) => {
                let count = self.piece_count(from, to);
                let at = |piece: usize| from + (to - from) * piece as f32 / count as f32;
                (0..count)
                    .map(|piece| (at(piece), at(piece + 1)))
                    .map(|(from, to)| {
                        Bezier::arc_to(arc.point(from), arc.direction(from), arc.point(to))
                    })
                    .collect()
            }
        }
    }
}

/// The fewest equal pieces of an arc that turns through `turn` radians for
/// each to turn `PIECE_TURN` at most. A hair over is not one piece more.
fn pieces_to_turn(turn: f32) -> usize {
    (turn.abs().to_degrees() / PIECE_TURN - 1e-3)
        .ceil()
        .max(1.0) as usize
}

/// A road worked out but not yet built.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The middle of the road, from `start` to `end`: the way its traffic
    /// runs if it is one-way.
    pub curve: Shape,
    pub start: Anchor,
    pub end: Anchor,
    /// The level of the start and of the end.
    pub levels: [i8; 2],
    /// The stretch of the road that climbs from the one level to the
    /// other, as its start and its end along `curve`, from 0 to 1. The road
    /// is flat before it and after it.
    ramp: [f32; 2],
    /// In order along the road.
    pub crossings: Vec<Crossing>,
    /// Where the road goes over or under another, in order along it.
    pub passes: Vec<Crossing>,
    /// Where it would run into the side of another road, if anywhere.
    clash: Option<Vec2>,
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
    /// The guide lines the end of the road sticks to, each from the
    /// junction it carries on from to the end.
    pub guides: Vec<(Vec2, Vec2)>,
    /// The stretches of the road that are bridges over water, as distances
    /// along it, m.
    pub bridges: Vec<(f32, f32)>,
    /// Where the road splits from or joins a one-way road: the way through
    /// the junction from each lane in to each lane out, and whether it leads
    /// from or to the new road.
    pub links: Vec<(Vec<Vec2>, bool)>,
    /// Where the road leaves or joins another as a slip road.
    pub slips: Vec<Slip>,
    /// The corner of a road drawn as a bend.
    pub bend: Option<Bend>,
    pub problem: Option<Problem>,
}

/// The corner of a road drawn as a bend, to show the player. The legs of
/// the bend are the lines from each end of the road to the corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bend {
    /// The place that the road heads for where it was started, and comes
    /// from at the pointer. The road turns before it reaches it.
    pub corner: Vec2,
    /// The place on the leg to the pointer that is as far from the corner
    /// as the start of the bend is, while the pointer is near it. An end in
    /// open ground sticks to it within reach.
    pub even: Option<Vec2>,
}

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
    fn heading(&self, graph: &Graph) -> Vec2 {
        let ahead = graph.segment(self.segment).centre.direction_at(self.along);
        if self.forward { ahead } else { -ahead }
    }
}

/// The traffic on the road at `anchor` that a one-way road with `lanes`
/// would leave or join as a slip road, travelling `travel` at the anchor with
/// its other end at `other`: the traffic that runs within `SLIP_ANGLE` of
/// the road and has `other` on its right. Whether the traffic runs from the
/// road's `from` end, and its heading.
fn slip_way(
    graph: &Graph,
    anchor: Anchor,
    travel: Vec2,
    other: Vec2,
    lanes: Lanes,
) -> Option<(bool, Vec2)> {
    let Anchor::Road { segment, along } = anchor else {
        return None;
    };
    let travel = travel.try_normalize()?;
    if lanes.backward != 0 {
        return None;
    }
    let road = graph.segment(segment);
    let (ahead, point) = (road.centre.direction_at(along), anchor.point(graph));
    [(true, ahead), (false, -ahead)]
        .into_iter()
        .find_map(|(forward, heading)| {
            let has_lanes = !road.way(forward).is_empty();
            // With y pointing down, `perp` is the right-hand side.
            let on_right = heading.perp().dot(other - point) > 0.0;
            let close = heading.dot(travel) >= SLIP_ANGLE.to_radians().cos();
            (has_lanes && on_right && close).then_some((forward, heading))
        })
}

/// The slip road that a one-way road with `lanes` would be at `anchor`, as
/// `slip_way` finds it, with the lane beside it: before it if `leaving`,
/// else after it. The lane is as long as it takes to slow down or speed up
/// from the road's speed, but keeps clear of the junction at the road's end.
/// Where the road has no room for the lane, the slip road has none.
fn slip_at(
    graph: &Graph,
    anchor: Anchor,
    travel: Vec2,
    other: Vec2,
    leaving: bool,
    lanes: Lanes,
) -> Option<Slip> {
    let Anchor::Road { segment, along } = anchor else {
        return None;
    };
    let (forward, _) = slip_way(graph, anchor, travel, other, lanes)?;
    let road = graph.segment(segment);
    let speed = road.speed_limit;
    let wanted = (speed * speed / (2.0 * SLIP_ACCEL)).max(SHORTEST_SLIP_LANE);
    let mut slip = Slip {
        segment,
        forward,
        leaving,
        along,
        length: wanted,
        no_lane: None,
    };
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

impl Plan {
    /// What to tell the player about the road: what is wrong with it, or its
    /// length, the radius of a road that bends and how far an arc turns,
    /// and what it does that a plain road would not.
    pub fn summary(&self) -> String {
        if let Some(problem) = self.problem {
            return problem.to_string();
        }
        let mut summary = format!("{:.0} m", self.line.length());
        if self.radius.is_finite() {
            summary += &format!(" · Radius {:.0} m", self.radius);
            if let Shape::Arc(arc) = self.curve {
                summary += &format!(", {:.0}°", arc.turn.abs().to_degrees());
            }
        }
        for slip in &self.slips {
            summary += if slip.leaving {
                " · Slip road off"
            } else {
                " · Slip road on"
            };
            summary += match slip.no_lane {
                None => ", adds a lane",
                Some(NoLane::Off) => ", no lane",
                Some(NoLane::Full) => ", no lane: the road is full",
                Some(NoLane::NearJunction) => ", no lane: too near a junction",
            };
        }
        let over_water = self.over_water();
        if over_water > 0.0 {
            summary += &format!(" · bridge {over_water:.0} m");
        }
        summary
    }

    /// How much of the road is bridges, m.
    pub fn over_water(&self) -> f32 {
        self.bridges.iter().map(|(from, to)| to - from).sum()
    }

    /// The places inside the road where it starts to climb or stops, along
    /// `curve`, and the level there. None on a flat road, or on one that
    /// climbs from end to end.
    fn ramp_ends(&self) -> impl Iterator<Item = (f32, i8)> {
        let climbs = self.levels[0] != self.levels[1];
        (self.ramp.into_iter().zip(self.levels)).filter(move |&(t, _)| climbs && t > 0.0 && t < 1.0)
    }

    /// How high the road is at each point of `line`, in levels.
    pub fn heights(&self) -> Vec<f32> {
        let height = |&t: &f32| ramp_height(self.levels, self.ramp, t);
        self.line.params().iter().map(height).collect()
    }
}

/// How high a road between `levels` is at `t` along its shape, in levels,
/// where it climbs evenly over the stretch `ramp` and is flat before it and
/// after it.
fn ramp_height(levels: [i8; 2], ramp: [f32; 2], t: f32) -> f32 {
    elevation::between(levels[0], levels[1], (t - ramp[0]) / (ramp[1] - ramp[0]))
}

/// What a road ending at `point` on the ground would attach to. See
/// `anchor_at_level`.
pub fn anchor_at(graph: &Graph, point: Vec2, reach: f32) -> Anchor {
    anchor_at_level(graph, point, reach, 0)
}

/// What a road ending at `point` at `level` would attach to: the nearest
/// junction at that level within `reach`, else the nearest road that is at
/// that level all along, else nothing. On a road inside the junction at
/// one of its ends, or nearly, it is that junction.
pub fn anchor_at_level(graph: &Graph, point: Vec2, reach: f32, level: i8) -> Anchor {
    let clear = |segment| clear_of_junctions(graph, segment);
    anchor_clear(graph, point, reach, level, clear)
}

/// What `point` on the ground picks, as `anchor_at` says, but on a road
/// within `STREET_ROOM` of an end it is that end. For the layouts and the
/// roundabouts that the game makes, which keep their pieces roomy, and for
/// picking a junction.
pub fn roomy_anchor(graph: &Graph, point: Vec2, reach: f32) -> Anchor {
    let clear = |segment| {
        let length = graph.segment(segment).centre.length();
        (STREET_ROOM, length - STREET_ROOM)
    };
    anchor_clear(graph, point, reach, 0, clear)
}

/// The stretch of `segment` where another road may meet it, from and to
/// how far along it: `MIN_LENGTH` clear of the junctions at its ends, each
/// where its lanes reach the junction. Whether a new junction there leaves
/// room enough for its lanes is for the plan to find out.
fn clear_of_junctions(graph: &Graph, segment: SegmentId) -> (f32, f32) {
    let (start, end) = graph.setbacks(segment);
    let length = graph.segment(segment).centre.length();
    (start + MIN_LENGTH, length - end - MIN_LENGTH)
}

/// What a road ending at `point` at `level` would attach to, as
/// `anchor_at_level` says, where `clear` gives the stretch of a road where
/// another may meet it. Outside that stretch, it is the nearer end.
fn anchor_clear(
    graph: &Graph,
    point: Vec2,
    reach: f32,
    level: i8,
    clear: impl Fn(SegmentId) -> (f32, f32),
) -> Anchor {
    let at_level = |node: NodeId| graph.node(node).level == level;
    let nearest_node = graph
        .live_nodes()
        .filter(|&node| at_level(node))
        .map(|node| (node, graph.node(node).pos.distance(point)))
        .filter(|&(_, apart)| apart <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((node, _)) = nearest_node {
        return Anchor::Node(node);
    }
    let nearest_road = graph
        .live_segments()
        .filter(|&segment| at_level_all_along(graph, segment, level))
        .filter_map(|segment| {
            let (along, apart) = graph.segment(segment).centre.nearest_within(point, reach)?;
            Some((segment, along, apart))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2));
    let Some((segment, along, _)) = nearest_road else {
        return Anchor::Free(point);
    };
    // Too near an end to leave a piece of road in between: use the end.
    let (low, high) = clear(segment);
    if along < low || along > high {
        return Anchor::Node(nearer_end(graph, segment, along));
    }
    Anchor::Road { segment, along }
}

/// Whether a road is at `level` all along.
fn at_level_all_along(graph: &Graph, segment: SegmentId, level: i8) -> bool {
    let road = graph.segment(segment);
    graph.node(road.from).level == level && graph.node(road.to).level == level
}

/// Where a slip road ending at `point` at `level` would meet the side of a
/// road: the road at that level that `point` is beside, not on, with its
/// kerb within `reach`. A slip road meets the side of a road, so on a wide
/// road the pointer need not reach its middle. It is in the outer lane or
/// beyond the kerb. A junction in the middle of the road does not take it:
/// it moves along to leave room for a piece of road in between.
fn slip_anchor(graph: &Graph, point: Vec2, reach: f32, level: i8) -> Option<Anchor> {
    let (segment, along, _) = graph
        .live_segments()
        .filter(|&segment| at_level_all_along(graph, segment, level))
        .filter_map(|segment| {
            let road = graph.segment(segment);
            let widest = road.lanes().half_width();
            let (along, apart) = road.centre.nearest_within(point, reach + widest)?;
            let middle = road.centre.point_at(along);
            let kerb = kerb_toward(graph, segment, along, point).distance(middle);
            // In the outer lane or beyond it.
            let beside = apart >= kerb - LANE_WIDTH && apart - kerb <= reach;
            beside.then_some((segment, along, apart - kerb))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    let road = graph.segment(segment);
    let length = road.centre.length();
    // Only off a junction in the middle of a two-way road: the end of a
    // one-way road splits or joins at the junction itself.
    let slides = |node: NodeId| road.lanes().backward > 0 && graph.segments_at(node).len() > 1;
    let off = off_junction(graph, segment);
    let along = if along < off && slides(road.from) {
        off
    } else if length - along < off && slides(road.to) {
        length - off
    } else {
        along
    };
    (along >= STREET_ROOM && length - along >= STREET_ROOM)
        .then_some(Anchor::Road { segment, along })
}

/// The level of `anchor`, or `free` for open ground.
pub fn anchor_level(graph: &Graph, anchor: Anchor, free: i8) -> i8 {
    match anchor {
        Anchor::Free(_) => free,
        Anchor::Node(node) => graph.node(node).level,
        Anchor::Road { segment, along } => {
            let t = graph.segment(segment).centre.param_at(along);
            graph.height(segment, t).round() as i8
        }
    }
}

/// The point on the kerb of `segment`, `along` its middle, on the side of
/// `toward`.
pub fn kerb_toward(graph: &Graph, segment: SegmentId, along: f32, toward: Vec2) -> Vec2 {
    let road = graph.segment(segment);
    let point = road.centre.point_at(along);
    // With y pointing down, `perp` is the right-hand side.
    let right = road.centre.direction_at(along).perp();
    let (right_kerb, left_kerb) = road.lanes().kerbs();
    if right.dot(toward - point) >= 0.0 {
        point + right * right_kerb
    } else {
        point - right * left_kerb
    }
}

/// Where a road with `lanes` would start at `point`: on what is there at
/// `level`, or else on what is there at any level. A one-way road beside a
/// road starts on its side, as a slip road. Returns the anchor and its
/// level.
fn start_at(graph: &Graph, point: Vec2, options: Options) -> (Anchor, i8) {
    let (reach, level) = (options.reach(), options.level);
    let others = (elevation::LOWEST..=elevation::HIGHEST).filter(move |&other| other != level);
    let levels = || std::iter::once(level).chain(others.clone());
    let slip = (options.lanes.backward == 0)
        .then(|| levels().find_map(|level| slip_anchor(graph, point, reach, level)))
        .flatten();
    let anchor = slip
        .or_else(|| {
            levels()
                .map(|level| anchor_at_level(graph, point, reach, level))
                .find(|anchor| !anchor.is_free())
        })
        .unwrap_or(Anchor::Free(point));
    (anchor, anchor_level(graph, anchor, level))
}

/// Whether a road is on the ground all along.
fn on_ground(graph: &Graph, segment: SegmentId) -> bool {
    at_level_all_along(graph, segment, 0)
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

/// A node where one-way roads split or join, or could: one one-way road
/// in and the rest one-way out of it, each carrying on from it, or the other
/// way round.
struct Fork {
    /// The roads other than the one that they split from or join.
    branches: Vec<SegmentId>,
    /// The direction of the traffic at the node on the road they split from
    /// or join.
    heading: Vec2,
}

/// The fork at `node` that a new one-way road `leaving` it, or else arriving
/// at it, would be a branch of.
fn fork(graph: &Graph, node: NodeId, leaving: bool) -> Option<Fork> {
    let roads = graph.segments_at(node);
    let one_way = |segment: SegmentId| graph.segment(segment).backward.is_empty();
    // Whether traffic on the road leaves the node.
    let outward = |segment: SegmentId| graph.segment(segment).from == node;
    let flow = |segment: SegmentId| {
        let out = graph.segment(segment).direction_from(node);
        if outward(segment) { out } else { -out }
    };
    let mut trunks = roads
        .iter()
        .copied()
        .filter(|&segment| one_way(segment) && outward(segment) != leaving);
    let (trunk, None) = (trunks.next()?, trunks.next()) else {
        return None;
    };
    let heading = flow(trunk);
    let branches: Vec<SegmentId> = roads.into_iter().filter(|&road| road != trunk).collect();
    let fits = branches
        .iter()
        .all(|&road| one_way(road) && outward(road) == leaving && runs_on(heading, flow(road)));
    fits.then_some(Fork { branches, heading })
}

/// The fork at `anchor` that a new road with `lanes` would be a branch of,
/// leaving it if `leaving`, else arriving there: only a one-way road can be.
/// With `direction`, only if the new road goes on from the trunk that way.
fn one_way_fork(
    graph: &Graph,
    anchor: Anchor,
    leaving: bool,
    lanes: Lanes,
    direction: Option<Vec2>,
) -> Option<Fork> {
    let Anchor::Node(node) = anchor else {
        return None;
    };
    let fork = fork(graph, node, leaving).filter(|_| lanes.backward == 0)?;
    direction
        .is_none_or(|direction| runs_on(fork.heading, direction))
        .then_some(fork)
}

/// The roads that a new road with `lanes` would be in a fork with at
/// `anchor`, leaving it in `direction` if `leaving`, else arriving there in
/// `direction`.
fn fork_branches(
    graph: &Graph,
    anchor: Anchor,
    direction: Vec2,
    leaving: bool,
    lanes: Lanes,
) -> Vec<SegmentId> {
    one_way_fork(graph, anchor, leaving, lanes, Some(direction))
        .map_or_else(Vec::new, |fork| fork.branches)
}

/// The direction in which a road is drawn at `anchor` to run with the
/// traffic of the one-way road it splits from or joins there: out of the
/// anchor if `out`, else into it.
fn fork_heading(graph: &Graph, anchor: Anchor, out: bool, options: Options) -> Option<Vec2> {
    // A road drawn from its end joins where one drawn from its start leaves.
    let leaving = out != options.runs_back();
    let fork = one_way_fork(graph, anchor, leaving, options.lanes, None)?;
    Some(fork.heading * options.sign())
}

/// The direction in which a road is drawn at `anchor` to run with the
/// traffic that it leaves or joins there as a slip road (see `slip_way`),
/// where it is drawn towards `drawn` and its other end is at `other`.
fn slip_heading(
    graph: &Graph,
    anchor: Anchor,
    drawn: Vec2,
    other: Vec2,
    options: Options,
) -> Option<Vec2> {
    let travel = drawn * options.sign();
    let (_, heading) = slip_way(graph, anchor, travel, other, options.lanes)?;
    Some(heading * options.sign())
}

/// Unit directions in which existing roads lead away from an anchor.
fn arms(graph: &Graph, anchor: Anchor) -> Vec<Vec2> {
    arms_but(graph, anchor, &[])
}

/// The same, leaving out the roads in `skip`.
fn arms_but(graph: &Graph, anchor: Anchor, skip: &[SegmentId]) -> Vec<Vec2> {
    match anchor {
        Anchor::Free(_) => Vec::new(),
        Anchor::Node(node) => graph
            .segments_at(node)
            .into_iter()
            .filter(|segment| !skip.contains(segment))
            .map(|segment| graph.segment(segment).direction_from(node))
            .collect(),
        Anchor::Road { segment, .. } if skip.contains(&segment) => Vec::new(),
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

/// A faint line that carries on from a junction or a road end: straight on
/// along a road there, or at a right angle to it.
#[derive(Clone, Copy, Debug)]
struct Guide {
    from: Vec2,
    direction: Vec2,
}

impl Guide {
    /// The place on the line nearest `point`, if that is ahead of its start.
    fn nearest(&self, point: Vec2) -> Option<Vec2> {
        let along = (point - self.from).dot(self.direction);
        (along > 0.0).then(|| self.from + self.direction * along)
    }

    /// Whether `point` is on the line, away from its start.
    fn passes(&self, point: Vec2) -> bool {
        self.nearest(point)
            .is_some_and(|on| on.distance(point) < 0.05 && on.distance(self.from) > 1.0)
    }

    /// Where the line ahead of `from` in `direction` crosses this one, if
    /// it does at a good angle.
    fn meets(&self, from: Vec2, direction: Vec2) -> Option<Vec2> {
        let sine = direction.perp_dot(self.direction);
        if sine.abs() < GUIDES_PARALLEL {
            return None;
        }
        let apart = self.from - from;
        let ahead = apart.perp_dot(self.direction) / sine;
        let on_guide = apart.perp_dot(direction) / sine;
        (ahead > 0.0 && on_guide > 0.0).then(|| from + direction * ahead)
    }
}

/// The guide lines from every junction and road end near the pointer, but
/// not from where the road being drawn starts.
fn guides(graph: &Graph, start: Vec2, pointer: Vec2) -> Vec<Guide> {
    let mut found = Vec::new();
    for node in graph.live_nodes() {
        let from = graph.node(node).pos;
        if from.distance(pointer) > GUIDE_RANGE || from.distance(start) < 1.0 {
            continue;
        }
        for segment in graph.segments_at(node) {
            let arm = graph.segment(segment).direction_from(node);
            for direction in [-arm, arm.perp(), -arm.perp()] {
                found.push(Guide { from, direction });
            }
        }
    }
    found
}

/// Moves `point` onto the guide line within `reach` of it, or onto the
/// place where two of them cross if that is close too.
fn snap_to_guides(guides: &[Guide], point: Vec2, reach: f32) -> Vec2 {
    let near: Vec<(Guide, Vec2)> = guides
        .iter()
        .filter_map(|guide| Some((*guide, guide.nearest(point)?)))
        .filter(|(_, on)| on.distance(point) <= reach)
        .collect();
    let crossing = near
        .iter()
        .flat_map(|(a, _)| {
            near.iter()
                .filter_map(|(b, _)| b.meets(a.from, a.direction))
        })
        .filter(|crossing| crossing.distance(point) <= reach)
        .min_by(|a, b| a.distance(point).total_cmp(&b.distance(point)));
    let nearest = || {
        near.iter()
            .map(|&(_, on)| on)
            .min_by(|a, b| a.distance(point).total_cmp(&b.distance(point)))
    };
    crossing.or_else(nearest).unwrap_or(point)
}

/// The place on the line ahead of `from` in `direction` nearest `to`, or
/// where a guide line crosses it, if that is within `reach` of there.
fn onto_ray(guides: &[Guide], from: Vec2, direction: Vec2, to: Vec2, reach: f32) -> Vec2 {
    let on = from + direction * (to - from).dot(direction);
    guides
        .iter()
        .filter_map(|guide| guide.meets(from, direction))
        .filter(|crossing| crossing.distance(on) <= reach)
        .min_by(|a, b| a.distance(on).total_cmp(&b.distance(on)))
        .unwrap_or(on)
}

/// The guide lines that pass through `point`, each from the junction it
/// carries on from to `point`, to show the player.
fn guides_through(guides: &[Guide], point: Vec2) -> Vec<(Vec2, Vec2)> {
    guides
        .iter()
        .filter(|guide| guide.passes(point))
        .map(|guide| (guide.from, point))
        .collect()
}

/// Where the far end at `to` of a straight line from `from` goes with
/// help: onto the guide lines within `reach`, and then onto the line from
/// `from` at a round angle to one of `arms`, if it is close to one.
fn squared_up(guides: &[Guide], from: Vec2, arms: &[Vec2], to: Vec2, reach: f32) -> Vec2 {
    let to = snap_to_guides(guides, to, reach);
    match round_direction(arms, to - from) {
        Some(direction) => onto_ray(guides, from, direction, to, reach),
        None => to,
    }
}

/// Where a click at `pointer` puts the corner of a bend from `start`, and
/// the guide lines that it sticks to there. With a `heading` to carry on
/// in, the corner is on the line ahead, a little way along it at least, so
/// that the bend leaves with no kink. Asked for a straight start, or with
/// no heading, the corner is where a straight road to the pointer would
/// end in open ground: with help, at a round angle to the roads at `start`
/// and on the guide lines.
fn corner_at(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
) -> (Vec2, Vec<(Vec2, Vec2)>) {
    let from = start.point(graph);
    let guides = if options.assist {
        guides(graph, from, pointer)
    } else {
        Vec::new()
    };
    let reach = options.reach();
    let corner = if let Some(heading) = heading.filter(|_| !options.straight) {
        let ahead = onto_ray(&guides, from, heading, pointer, reach);
        from + heading * (ahead - from).dot(heading).max(CORNER_AHEAD)
    } else if options.assist {
        squared_up(&guides, from, &arms(graph, start), pointer, reach)
    } else {
        pointer
    };
    (corner, guides_through(&guides, corner))
}

/// Where the end in open ground of a bend from `from` round `corner` goes
/// with the pointer at `pointer`, and the place where both legs are as long
/// if the pointer is near it. With help, the leg to the pointer turns to
/// a round angle from the first leg, and the end sticks to that place
/// within reach: the bend is then very nearly an arc of a circle. Further
/// from it, the end sticks to the guide lines.
fn bend_end(
    guides: &[Guide],
    from: Vec2,
    corner: Vec2,
    pointer: Vec2,
    options: Options,
) -> (Vec2, Option<Vec2>) {
    let back = [(from - corner).normalize_or_zero()];
    let leg =
        round_direction(&back, pointer - corner).or_else(|| (pointer - corner).try_normalize());
    let (Some(leg), true) = (leg, options.assist) else {
        return (pointer, None);
    };
    let reach = options.reach();
    let even = corner + leg * from.distance(corner);
    let apart = pointer.distance(even);
    if apart <= reach {
        return (even, Some(even));
    }
    let to = squared_up(guides, corner, &back, pointer, reach);
    (to, (apart <= EVEN_NEAR * reach).then_some(even))
}

/// Works out the road from `start` to the pointer. `heading` is the direction
/// the road should leave `start` in to continue smoothly from what is there.
/// A road from open ground starts at the level the options give. See
/// `plan_from`.
pub fn plan(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
) -> Plan {
    let level = anchor_level(graph, start, options.level);
    plan_from(graph, (start, level), heading, pointer, options)
}

/// Works out the road from `start`, at `level`, to the pointer, at the
/// level the options give. The plan runs the way of the traffic: from the
/// pointer to `start` for a one-way road drawn from its end (see
/// `Options::flipped`). `heading` is the way the road is drawn out of
/// `start` all the same.
pub fn plan_from(
    graph: &Graph,
    start: (Anchor, i8),
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
) -> Plan {
    plan_piece(graph, start, Leave::Along(heading), pointer, options)
}

/// How a road is drawn out of its start.
#[derive(Clone, Copy)]
enum Leave {
    /// In this direction, to continue smoothly from what is there, if in
    /// any.
    Along(Option<Vec2>),
    /// Towards this corner, which it comes to its end from: a bend.
    Round(Vec2),
}

/// `plan_from`, for a road that leaves its start as `leave` says. A bend
/// is drawn out of `start` towards its corner and comes to the pointer from
/// it. The rest is as for any road.
fn plan_piece(
    graph: &Graph,
    (start, level): (Anchor, i8),
    leave: Leave,
    pointer: Vec2,
    options: Options,
) -> Plan {
    // A road that would meet another too near a junction at the end of
    // it, with too little room between the two, joins that junction
    // instead where it can: first at the pointer, then at its start.
    let between = |start: Anchor, end_across: bool| {
        let plan = plan_between(graph, (start, level), leave, pointer, options, end_across);
        let at_pointer = if options.runs_back() {
            plan.start
        } else {
            plan.end
        };
        let buildable = |plan: &Plan| plan.problem.is_none();
        junction_instead(graph, at_pointer, plan.problem)
            .map(|node| {
                let pointer = graph.node(node).pos;
                plan_between(graph, (start, level), leave, pointer, options, end_across)
            })
            .filter(buildable)
            .or_else(|| {
                junction_instead(graph, start, plan.problem).map(|node| {
                    let start = (Anchor::Node(node), graph.node(node).level);
                    plan_between(graph, start, leave, pointer, options, end_across)
                })
            })
            .filter(buildable)
            .unwrap_or(plan)
    };
    let cramped = |plan: &Plan| {
        let near = |slip: &Slip| slip.no_lane == Some(NoLane::NearJunction);
        plan.slips.iter().any(near)
    };
    let rank = |plan: &Plan| {
        let lanes = plan.slips.iter().filter(|slip| slip.no_lane.is_none());
        plan.problem.is_none().then(|| lanes.count())
    };
    let better = |best: Plan, across: Plan| {
        if rank(&across) > rank(&best) {
            across
        } else {
            best
        }
    };
    let mut plan = between(start, false);
    // A slip road moved off a junction in the middle of a road may have no
    // room for its lane on that side of it. On the other side it may. It
    // moves across only for a lane, or where it cannot be built as it is:
    // else it stays where it is, with no lane. First its start moves
    // across, and its end only if it still wants for a lane after that.
    if cramped(&plan) {
        if let Some(start) = across_junction(graph, start) {
            plan = better(plan, between(start, false));
        }
        if cramped(&plan) || plan.problem.is_some() {
            plan = better(plan, between(start, true));
        }
    }
    // Only for the plan chosen are these found on a copy of the roads.
    plan.links = fork_links(graph, &plan, options.lanes);
    plan
}

/// The end of `segment` nearer the place `along` its middle.
fn nearer_end(graph: &Graph, segment: SegmentId, along: f32) -> NodeId {
    let road = graph.segment(segment);
    if along < road.centre.length() / 2.0 {
        road.from
    } else {
        road.to
    }
}

/// The junction that a road meeting another at `anchor` would join instead
/// when it leaves `problem`: a piece too short between a junction there and
/// the one at the nearer end of the road it meets.
fn junction_instead(graph: &Graph, anchor: Anchor, problem: Option<Problem>) -> Option<NodeId> {
    let (Anchor::Road { segment, along }, Some(Problem::ShortPiece { at, .. })) = (anchor, problem)
    else {
        return None;
    };
    let node = nearer_end(graph, segment, along);
    // The short piece lies between the two: its middle is nearer the end.
    let near = |point: Vec2| point.distance(graph.node(node).pos);
    (near(at) < near(anchor.point(graph))).then_some(node)
}

/// The same place as `anchor` on the piece of road across the junction it
/// is next to, where its road carries straight on through the junction.
fn across_junction(graph: &Graph, anchor: Anchor) -> Option<Anchor> {
    let Anchor::Road { segment, along } = anchor else {
        return None;
    };
    let road = graph.segment(segment);
    let near = |along: f32| along <= off_junction(graph, segment) + 0.5;
    let node = if near(along) {
        road.from
    } else if near(road.centre.length() - along) {
        road.to
    } else {
        return None;
    };
    let next = graph.carries_on(node, segment)?;
    let road = graph.segment(next);
    let length = road.centre.length();
    let off = off_junction(graph, next);
    let along = if road.from == node { off } else { length - off };
    (length >= 2.0 * off).then_some(Anchor::Road {
        segment: next,
        along,
    })
}

/// How far along `segment` from a junction a slip road meets it when the
/// pointer is at the junction, m: room for a junction of two streets in
/// between, and more for one of a wide road.
fn off_junction(graph: &Graph, segment: SegmentId) -> f32 {
    let half_width = graph.segment(segment).lanes().half_width();
    square_room(half_width.max(LANE_WIDTH)) + square_room(LANE_WIDTH) + LEAST_LANE + 1.0
}

/// `plan_piece`, with the end moved across the junction it is next to if
/// `end_across`, and without the ways through its forks (`Plan::links`).
fn plan_between(
    graph: &Graph,
    (start, level): (Anchor, i8),
    leave: Leave,
    pointer: Vec2,
    options: Options,
    end_across: bool,
) -> Plan {
    let from = start.point(graph);
    // The place that the road comes to the pointer from.
    let behind = match leave {
        Leave::Along(_) => from,
        Leave::Round(corner) => corner,
    };
    let across = |end: Anchor| match end_across {
        true => across_junction(graph, end).unwrap_or(end),
        false => end,
    };
    // The road that the pointer is beside, if the new road is one-way.
    let beside = (options.lanes.backward == 0)
        .then(|| slip_anchor(graph, pointer, options.reach(), options.level))
        .flatten();
    // A one-way road joins the side of that road if it would be a slip road
    // there.
    let end = beside
        .filter(|&end| slip_heading(graph, end, pointer - behind, from, options).is_some())
        .map(across)
        .unwrap_or_else(|| anchor_at_level(graph, pointer, options.reach(), options.level));
    let guides = if options.assist && end.is_free() {
        guides(graph, from, pointer)
    } else {
        Vec::new()
    };
    let (curve, end, guide, bend) = match leave {
        Leave::Round(corner) => {
            let (end, even) = match end {
                Anchor::Free(point) => {
                    let (to, even) = bend_end(&guides, from, corner, point, options);
                    (Anchor::Free(to), even)
                }
                end => (end, None),
            };
            let curve = Bezier::around(from, corner, end.point(graph));
            (Shape::Curve(curve), end, None, Some(Bend { corner, even }))
        }
        Leave::Along(heading) => {
            let end = match end {
                Anchor::Free(point) => {
                    Anchor::Free(snap_to_guides(&guides, point, options.reach()))
                }
                end => end,
            };
            let heading = heading
                .or_else(|| slip_heading(graph, start, pointer - from, pointer, options))
                .or_else(|| leaves_along(graph, start, pointer, options));
            let beside = beside.map(across);
            // A road that keeps to a circle: the one of the radius held, or
            // else the one of the bend that it carries on from, in open
            // ground.
            let round = heading.and_then(|heading| {
                let sticks = end.is_free() && beside.is_none();
                held_arc(graph, start, heading, pointer, [Some(end), beside], options).or_else(
                    || on_bend_before(graph, start, heading, pointer, options).filter(|_| sticks),
                )
            });
            let (curve, end, guide) = match round {
                Some((arc, end)) => (arc, end, None),
                None => shape(graph, start, heading, end, beside, &guides, options),
            };
            (curve, end, guide, None)
        }
    };
    // The piece that ends at the pointer takes the whole climb between two
    // levels, and the pieces before it stay at the level of the start.
    let piece = 1.0 / curve.piece_count(0.0, 1.0) as f32;
    // The plan is the road as its traffic runs.
    let lanes = options.lanes;
    let mut plan = if options.runs_back() {
        let (levels, ramp) = ([options.level, level], [0.0, piece]);
        finish_with(graph, curve.reversed(), end, start, levels, ramp, lanes)
    } else {
        let (levels, ramp) = ([level, options.level], [1.0 - piece, 1.0]);
        finish_with(graph, curve, start, end, levels, ramp, lanes)
    };
    if !options.slip_lane {
        // Nothing else about the road depends on the lane beside it.
        for slip in &mut plan.slips {
            slip.no_lane = Some(NoLane::Off);
        }
    }
    plan.guide = guide;
    plan.bend = bend;
    if let Anchor::Free(point) = end {
        plan.guides = guides_through(&guides, point);
    }
    plan
}

/// Works out everything about a road of one curve between two anchors,
/// which climbs evenly from one level to another.
pub(crate) fn finish(
    graph: &Graph,
    curve: Bezier,
    start: Anchor,
    end: Anchor,
    levels: [i8; 2],
    lanes: Lanes,
) -> Plan {
    let curve = Shape::Curve(curve);
    finish_with(graph, curve, start, end, levels, [0.0, 1.0], lanes)
}

/// Works out everything about a road of a known shape between two anchors,
/// from one level to another. It climbs over the stretch `ramp` of its
/// shape (see `Plan::ramp`).
fn finish_with(
    graph: &Graph,
    curve: Shape,
    start: Anchor,
    end: Anchor,
    levels: [i8; 2],
    ramp: [f32; 2],
    lanes: Lanes,
) -> Plan {
    let line = curve.line();
    let height = |t: f32| ramp_height(levels, ramp, t);
    let (crossings, passes, clash) = crossings(graph, &line, [start, end], height);
    let (leaving, arriving) = (curve.direction(0.0), curve.direction(1.0));
    let slips: Vec<Slip> = [
        slip_at(graph, start, leaving, curve.end(), true, lanes),
        slip_at(graph, end, arriving, curve.start(), false, lanes),
    ]
    .into_iter()
    .flatten()
    .collect();
    // A slip road starts out beside the road it leaves, as a road in a fork
    // does.
    let slipped = |leaving: bool| {
        (slips.iter())
            .filter(move |slip| slip.leaving == leaving)
            .map(|slip| slip.segment)
    };
    let mut skip_start = fork_branches(graph, start, leaving, true, lanes);
    skip_start.extend(slipped(true));
    let mut skip_end = fork_branches(graph, end, arriving, false, lanes);
    skip_end.extend(slipped(false));
    let leaves_at = narrowest(&arms_but(graph, start, &skip_start), leaving);
    let meets_at = narrowest(&arms_but(graph, end, &skip_end), -arriving);
    let bridges = graph.terrain().over_water(&line);
    let mut plan = Plan {
        radius: curve.radius(),
        curve,
        start,
        end,
        levels,
        ramp,
        crossings,
        passes,
        clash,
        line,
        leaves_at,
        meets_at,
        guide: None,
        guides: Vec::new(),
        bridges,
        links: Vec::new(),
        slips,
        bend: None,
        problem: None,
    };
    plan.problem = problem(graph, &plan, lanes, [&skip_start, &skip_end]);
    plan
}

/// Where `plan` splits from or joins a one-way road, the way from each lane
/// in to each lane out there once it is built, and whether it leads from or
/// to the new road. Where it is a slip road, only the ways onto or off it:
/// the lanes beside go straight on, which needs no showing. Built on a copy
/// to find out.
fn fork_links(graph: &Graph, plan: &Plan, lanes: Lanes) -> Vec<(Vec<Vec2>, bool)> {
    // Each end that splits or joins, whether the new road leaves there, the
    // heading of the traffic on the road it leaves or joins, and whether to
    // show only the ways onto or off the new road.
    let forks = [(plan.start, 0.0, true), (plan.end, 1.0, false)].map(|(anchor, at, leaving)| {
        let direction = Some(plan.curve.direction(at));
        one_way_fork(graph, anchor, leaving, lanes, direction)
            .map(|fork| (leaving, fork.heading, false))
    });
    let slips = plan
        .slips
        .iter()
        .map(|slip| (slip.leaving, slip.heading(graph), true));
    let ends: Vec<(bool, Vec2, bool)> = forks.into_iter().flatten().chain(slips).collect();
    if plan.problem.is_some() || ends.is_empty() {
        return Vec::new();
    }
    let mut trial = graph.clone();
    let (edit, built) = build_with(&mut trial, plan, 1.0, lanes);
    let pieces = &edit.added_segments[built.pieces..];
    let new = |lane| pieces.contains(&trial.edge(lane).segment);
    let mut links = Vec::new();
    // The ways through that run with the traffic there: from the road it
    // leaves, or into the road it joins.
    for (leaving, heading, only_new) in ends {
        let node = if leaving { built.start } else { built.end };
        for &entry in trial.in_edges(node) {
            for turn in trial.turns(entry) {
                let direction = if leaving {
                    trial.edge(entry).path.end_direction()
                } else {
                    trial.edge(turn.exit).path.start_direction()
                };
                let from_or_to_new = new(entry) || new(turn.exit);
                if runs_on(heading, direction) && (from_or_to_new || !only_new) {
                    links.push((turn.path.points().to_vec(), from_or_to_new));
                }
            }
        }
    }
    links
}

/// `curve`, if it bends no more tightly than a road can.
fn sound(curve: Bezier) -> Option<Bezier> {
    (curve.tightest_radius() >= MIN_RADIUS).then_some(curve)
}

/// The shape of a road along `arc`, if a road can go that way: no further
/// round than `MOST_TURN`, and no tighter than `MIN_RADIUS`.
fn along_arc(arc: Arc) -> Option<Shape> {
    let fits = arc.turn.abs() <= MOST_TURN.to_radians() && arc.radius >= MIN_RADIUS;
    fits.then_some(Shape::Arc(arc))
}

/// The arc that leaves `from` along `heading` and passes through `to`, if a
/// road can go that way (see `along_arc`). Straight ahead, it is a straight
/// road.
fn arc_through(from: Vec2, heading: Vec2, to: Vec2) -> Option<Shape> {
    match Arc::through(from, heading, to) {
        Some(arc) => along_arc(arc),
        None => {
            let ahead = heading.dot(to - from) >= 0.0;
            ahead.then(|| Shape::Curve(Bezier::arc_to(from, heading, to)))
        }
    }
}

/// The arc of `radius` that leaves `from` along `heading` and turns to the
/// right if `side` is 1, or to the left if it is -1, as far as the place on
/// its circle nearest `to`, and no further than `MOST_TURN`.
fn arc_round(from: Vec2, heading: Vec2, radius: f32, side: f32, to: Vec2) -> Option<Arc> {
    let heading = heading.try_normalize()?;
    // With y pointing down, `perp` is the right-hand side.
    let centre = from + heading.perp() * (radius * side);
    let spoke = (to - centre).try_normalize()?;
    // How far round the circle from `from` that place is, the way the arc
    // turns.
    let round = ((from - centre).angle_to(spoke) * side).rem_euclid(TAU);
    Some(Arc {
        start: from,
        heading,
        radius,
        turn: round.min(MOST_TURN.to_radians()) * side,
    })
}

/// The bend that a road carries on from where it leaves `start` along
/// `heading`: the radius of the road that arrives there that way, if that
/// road is an arc of a circle, and the side it turns to, 1 for the right
/// and -1 for the left. Worked out from the road each time: nothing about
/// a bend is kept.
fn bend_before(graph: &Graph, start: Anchor, heading: Vec2) -> Option<(f32, f32)> {
    let Anchor::Node(node) = start else {
        return None;
    };
    graph.segments_at(node).into_iter().find_map(|segment| {
        let road = graph.segment(segment);
        // The road as it arrives at the node.
        let arc = match road.to == node {
            true => road.curve.as_arc()?,
            false => road.curve.reversed().as_arc()?,
        };
        // To within a degree.
        let carries_on = arc.direction(1.0).dot(heading) > 0.9998;
        carries_on.then_some((arc.radius, arc.turn.signum()))
    })
}

/// Whether a road that leaves `from` along `heading` for `to` goes
/// straight ahead, to within `STRAIGHT_ON`.
fn straight_ahead(from: Vec2, heading: Vec2, to: Vec2) -> bool {
    heading.angle_to(to - from).abs().to_degrees() < STRAIGHT_ON
}

/// With help, the arc from `start` along `heading` on round the circle of
/// the bend that the road carries on from, as far as the place on it
/// nearest the pointer: where the pointer is close to that circle (see
/// `BEND_PULL`), on the side that the bend turns to, and not straight
/// ahead. Returns the arc and its end, in open ground.
fn on_bend_before(
    graph: &Graph,
    start: Anchor,
    heading: Vec2,
    pointer: Vec2,
    options: Options,
) -> Option<(Shape, Anchor)> {
    let from = start.point(graph);
    if !options.assist || options.straight || straight_ahead(from, heading, pointer) {
        return None;
    }
    let (radius, side) = bend_before(graph, start, heading)?;
    let arc = arc_round(from, heading, radius, side, pointer)?;
    let same_way = heading.perp_dot(pointer - from) * side > 0.0;
    let close = (pointer.distance(arc.centre()) - radius).abs() <= BEND_PULL * options.reach();
    let arc = along_arc(arc).filter(|_| same_way && close)?;
    Some((arc, Anchor::Free(arc.end())))
}

/// The direction in which a one-way road is drawn out of the side of the
/// road at `anchor` to leave along its traffic as a slip road, on the side
/// of the pointer, wherever on that side the pointer is. Only while a
/// radius is held: the pointer then says nothing about the direction.
fn leaves_along(graph: &Graph, anchor: Anchor, pointer: Vec2, options: Options) -> Option<Vec2> {
    let Anchor::Road { segment, along } = anchor else {
        return None;
    };
    options.held()?;
    let ahead = graph.segment(segment).centre.direction_at(along);
    [ahead, -ahead]
        .into_iter()
        .find_map(|drawn| slip_heading(graph, anchor, drawn, pointer, options))
}

/// The places between `low` and `high` where `off` changes sign, looked for
/// in `steps` equal steps: each to within a hair, on the side of `low`. A
/// place where `off` has no value is not one.
fn sign_changes(low: f32, high: f32, steps: usize, off: impl Fn(f32) -> Option<f32>) -> Vec<f32> {
    let place = |step: usize| low + (high - low) * step as f32 / steps as f32;
    let offs: Vec<Option<f32>> = (0..=steps).map(|step| off(place(step))).collect();
    let mut found = Vec::new();
    for step in 0..steps {
        let (Some(mut off_near), Some(off_far)) = (offs[step], offs[step + 1]) else {
            continue;
        };
        if off_near * off_far > 0.0 {
            continue;
        }
        let (mut near, mut far) = (place(step), place(step + 1));
        for _ in 0..16 {
            let middle = (near + far) / 2.0;
            match off(middle) {
                Some(off) if off * off_near > 0.0 => (near, off_near) = (middle, off),
                _ => far = middle,
            }
        }
        found.push(near);
    }
    found
}

/// Where the circle round `centre` meets what is at `anchor`. A junction,
/// if the circle passes within `JOIN` of it. A road, at the place nearest
/// the anchor, and within `reach` of it along the road, where the circle
/// crosses the middle of the road or comes within `JOIN` of it.
fn circle_meets(
    graph: &Graph,
    centre: Vec2,
    radius: f32,
    anchor: Anchor,
    reach: f32,
) -> Option<Anchor> {
    let off = |point: Vec2| point.distance(centre) - radius;
    let (segment, along) = match anchor {
        Anchor::Free(_) => return None,
        Anchor::Node(node) => {
            return (off(graph.node(node).pos).abs() <= JOIN).then_some(anchor);
        }
        Anchor::Road { segment, along } => (segment, along),
    };
    let middle = &graph.segment(segment).centre;
    let off_at = |along: f32| off(middle.point_at(along));
    // The places to look at: within reach, and clear of the junctions at
    // the ends of the road.
    let (low, high) = clear_of_junctions(graph, segment);
    let (low, high) = (low.max(along - reach), high.min(along + reach));
    if low > high {
        return None;
    }
    // Between a place inside the circle and one outside it, the circle
    // crosses the road.
    let steps = (high - low).ceil().max(1.0) as usize;
    let mut places = sign_changes(low, high, steps, |along| Some(off_at(along)));
    if places.is_empty() {
        // The circle may only touch the road, or stop just short of it: at
        // the place where it comes closest.
        let (mut near, mut far) = (low, high);
        for _ in 0..24 {
            let third = (far - near) / 3.0;
            if off_at(near + third).abs() < off_at(far - third).abs() {
                far -= third;
            } else {
                near += third;
            }
        }
        let closest = (near + far) / 2.0;
        if off_at(closest).abs() <= JOIN {
            places.push(closest);
        }
    }
    places
        .into_iter()
        .min_by(|a, b| (a - along).abs().total_cmp(&(b - along).abs()))
        .map(|along| Anchor::Road { segment, along })
}

/// The road from `start` to the pointer while a radius is held: the arc of
/// that radius that leaves along `heading`, on the side of the pointer, as
/// far as the place on its circle nearest the pointer. It ends on one of
/// `by`, the junction or the roads that the pointer is by, only where the
/// circle goes there: the radius does not give way. `None` with no radius
/// held, and with the pointer straight ahead, where the road is straight.
/// Returns the arc and what its end is on.
fn held_arc(
    graph: &Graph,
    start: Anchor,
    heading: Vec2,
    pointer: Vec2,
    by: [Option<Anchor>; 2],
    options: Options,
) -> Option<(Shape, Anchor)> {
    let radius = options.held()?;
    let from = start.point(graph);
    if straight_ahead(from, heading, pointer) {
        return None;
    }
    let side = heading.perp_dot(pointer - from).signum();
    let free = arc_round(from, heading, radius, side, pointer)?;
    let joined = by
        .into_iter()
        .flatten()
        .filter(|&anchor| anchor != start)
        .filter_map(|anchor| circle_meets(graph, free.centre(), radius, anchor, options.reach()))
        .find_map(|anchor| {
            let to = anchor.point(graph);
            let arc = arc_round(from, heading, radius, side, to)?;
            // Not where the arc would have to go on past `MOST_TURN`.
            (arc.point(1.0).distance(to) <= JOIN).then_some((arc, anchor))
        });
    let (arc, end) = joined.unwrap_or((free, Anchor::Free(free.point(1.0))));
    Some((Shape::Arc(arc), end))
}

/// The next radius to hold after `radius`: the next step larger if `up`,
/// else the next smaller. The steps are 5 m apart up to 50 m, 10 m apart up
/// to 200 m and 25 m apart beyond, from `MIN_RADIUS` to `MOST_HOLD`.
pub fn hold_step(radius: f32, up: bool) -> f32 {
    let step = |radius: f32| match radius {
        radius if radius < 50.0 => 5.0,
        radius if radius < 200.0 => 10.0,
        _ => 25.0,
    };
    // A hair past the radius, so that a radius on a step goes to the next.
    let radius = if up { radius + 0.01 } else { radius - 0.01 };
    let steps = radius / step(radius);
    let next = if up {
        steps.floor() + 1.0
    } else {
        steps.ceil() - 1.0
    };
    (next * step(radius)).clamp(MIN_RADIUS, MOST_HOLD)
}

/// The arc from `start` round to the side of the road that `end` is on,
/// where a one-way road drawn that way would run into that road as a slip
/// road: the place within reach of `end` along the road where the arc
/// arrives along the traffic there, within `ROUND_JOIN`. The arc leaves
/// along `heading`. With no heading, it leaves the side of the road that
/// `start` is on along its traffic, as a slip road too, but not to turn
/// back (see `TURN_BACK`). Returns the arc and where it ends.
fn round_join(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    end: Anchor,
    options: Options,
) -> Option<(Shape, Anchor)> {
    let Anchor::Road { segment, along } = end else {
        return None;
    };
    let from = start.point(graph);
    let given = heading.is_some();
    let turns_back = |arc: &Arc| (arc.turn.abs().to_degrees() - 180.0).abs() <= TURN_BACK;
    let headings = match (heading, start) {
        (Some(heading), _) => vec![heading],
        (None, Anchor::Road { segment, along }) => {
            let ahead = graph.segment(segment).centre.direction_at(along);
            vec![ahead, -ahead]
        }
        (None, _) => Vec::new(),
    };
    // An arc is on the side of its centre of every road that it leaves or
    // runs into along, so that is the side of the traffic it has to be on.
    let slips_along = |anchor: Anchor, drawn: Vec2, arc: &Arc| {
        slip_heading(graph, anchor, drawn, arc.centre(), options)
    };
    let on_road = |along: f32| Anchor::Road { segment, along };
    // How far off the traffic there the arc to the place `along` the road
    // arrives, rad.
    let off = |heading: Vec2, along: f32| {
        let arc = Arc::through(from, heading, on_road(along).point(graph))?;
        let arrives = arc.direction(1.0);
        Some(arrives.angle_to(slips_along(on_road(along), arrives, &arc)?))
    };
    // The places to look at: within reach, and with room for a piece of
    // road between each and the ends of the road.
    let room = off_junction(graph, segment);
    let low = room.max(along - options.reach());
    let high = (graph.segment(segment).centre.length() - room).min(along + options.reach());
    if low > high {
        return None;
    }
    let steps = ((high - low) / 2.0).ceil().max(1.0) as usize;
    let mut found: Option<(f32, Shape)> = None;
    for heading in headings {
        // Between two places where the arc arrives to one side of the
        // traffic and to the other, there is one where it arrives along it.
        for near in sign_changes(low, high, steps, |along| off(heading, along)) {
            let along_traffic =
                off(heading, near).is_some_and(|off| off.abs() <= ROUND_JOIN.to_radians());
            let to = on_road(near).point(graph);
            let shape = Arc::through(from, heading, to)
                .filter(|_| along_traffic)
                .filter(|arc| given || !turns_back(arc))
                .filter(|arc| {
                    !matches!(start, Anchor::Road { .. })
                        || slips_along(start, heading, arc).is_some()
                })
                .and_then(along_arc);
            let nearer = found.is_none_or(|(best, _)| (near - along).abs() < (best - along).abs());
            if let (Some(shape), true) = (shape, nearer) {
                found = Some((near, shape));
            }
        }
    }
    let (along, shape) = found?;
    Some((shape, on_road(along)))
}

/// Chooses the shape of the road, and may move a free end, or slide an end
/// along the road it is on, to straighten the road, square it up or make
/// it round. The shape runs the way the road is drawn, from `start` to
/// `end`, and so does `heading`. `beside` is the place on the side of a
/// road that the pointer is by, if the road is one-way.
fn shape(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    end: Anchor,
    beside: Option<Anchor>,
    guides: &[Guide],
    options: Options,
) -> (Shape, Anchor, Option<(Vec2, Vec2)>) {
    // A one-way road brought round to the side of a road runs into it as
    // an arc, where there is one close by.
    let round = (options.assist && !options.straight)
        .then(|| round_join(graph, start, heading, beside?, options))
        .flatten();
    if let Some((arc, end)) = round {
        return (arc, end, None);
    }
    let (from, to) = (start.point(graph), end.point(graph));
    let straight = |from: Vec2, to: Vec2| Shape::Curve(Bezier::straight(from, to));
    // The direction to arrive in to run smoothly into a road that ends here.
    let arrival = match end {
        Anchor::Node(node) if Anchor::Node(node) != start => (dead_end_heading(graph, node)
            .map(|out| -out))
        .or_else(|| fork_heading(graph, end, false, options)),
        Anchor::Road { .. } => slip_heading(graph, end, to - from, from, options),
        _ => None,
    };
    let aim = (to - from).normalize_or_zero();

    if let (Some(heading), false) = (heading, options.straight) {
        if options.assist && end.is_free() && straight_ahead(from, heading, to) {
            let ahead = onto_ray(guides, from, heading, to, options.reach());
            return (
                straight(from, ahead),
                Anchor::Free(ahead),
                Some((from, ahead)),
            );
        }
        let joined = arrival
            .and_then(|arrival| sound(Bezier::between(from, heading, to, arrival)))
            .map(Shape::Curve);
        if let Some(curve) = joined.or_else(|| arc_through(from, heading, to)) {
            return (curve, end, None);
        }
    } else if let (Some(arrival), false) = (arrival, options.straight)
        && arrival.dot(aim) >= 0.0
        && let Some(arc) = arc_through(to, -arrival, from)
    {
        return (arc.reversed(), end, None);
    }

    if options.assist {
        let round = round_direction(&arms(graph, start), to - from);
        match end {
            Anchor::Free(_) => {
                if let Some(direction) = round {
                    let to = onto_ray(guides, from, direction, to, options.reach());
                    return (straight(from, to), Anchor::Free(to), Some((from, to)));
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
                let (low, high) = clear_of_junctions(graph, segment);
                let better = spots
                    .into_iter()
                    .filter(|&along| (low..=high).contains(&along))
                    .map(|along| (along, centre.point_at(along).distance(to)))
                    .filter(|&(_, moved)| moved <= options.reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((along, _)) = better {
                    let end = Anchor::Road { segment, along };
                    let to = end.point(graph);
                    return (straight(from, to), end, Some((from, to)));
                }
            }
            Anchor::Node(_) => {}
        }
    }
    (straight(from, to), end, None)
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

/// Where a road along `line` from `start` to `end` crosses others: the
/// junctions it makes, the roads it passes over or under, and the first
/// place it would run into the side of one. `height_at` is how high the
/// road is at each parameter of `line`, in levels.
fn crossings(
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

/// What stops `plan` being built. `forked` are the roads it is in a fork
/// with at its start and at its end.
fn problem(graph: &Graph, plan: &Plan, lanes: Lanes, forked: [&[SegmentId]; 2]) -> Option<Problem> {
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
    let sin_min_angle = MIN_ANGLE.to_radians().sin();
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
    let clear_of =
        |segment, (along, point): &(f32, Vec2)| (!beside(segment, *point)).then_some(*along);
    let mut together: Vec<(SegmentId, f32, f32)> = Vec::new();
    for &segment in forked[0] {
        let clear = places.iter().find_map(|place| clear_of(segment, place));
        together.push((segment, 0.0, clear.unwrap_or(0.0)));
    }
    for &segment in forked[1] {
        let clear = places
            .iter()
            .rev()
            .find_map(|place| clear_of(segment, place));
        together.push((segment, clear.unwrap_or(length), length));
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

/// What `build` made.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// The nodes at the start and the end of the new road.
    pub start: NodeId,
    pub end: NodeId,
    /// The pieces of the new road are the roads that the edit adds from
    /// this one on.
    pub pieces: usize,
}

/// Builds a planned road as a two-way street with one lane each way. See
/// `build_with`.
pub fn build(graph: &mut Graph, plan: &Plan, speed_limit: f32) -> (Edit, Built) {
    build_with(graph, plan, speed_limit, Lanes::two_way(1))
}

/// Builds a planned road with `lanes`: a node at each new junction, every
/// crossed road cut in two there, and the new road in pieces between them.
/// A stretch of an arc between two of them that turns more than
/// `PIECE_TURN` is built as equal pieces, with a plain node between each
/// two. Panics if the plan has a problem.
pub fn build_with(graph: &mut Graph, plan: &Plan, speed_limit: f32, lanes: Lanes) -> (Edit, Built) {
    assert_eq!(plan.problem, None, "a plan with a problem cannot be built");
    let mut edit = Edit::default();

    // Every place the new road has a node, by parameter of its curve, and
    // the level there.
    let mut stops = vec![(0.0, plan.start, plan.levels[0])];
    stops.extend(plan.crossings.iter().map(|crossing| {
        let t = plan.line.param_at(crossing.along);
        (t, crossing.on, crossing.level)
    }));
    stops.push((1.0, plan.end, plan.levels[1]));
    // A plain node where the road starts to climb, and where it stops.
    let ramp_ends = plan.ramp_ends();
    stops.extend(ramp_ends.map(|(t, level)| (t, Anchor::Free(plan.curve.point(t)), level)));
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut cuts: Vec<(SegmentId, f32, NodeId)> = Vec::new();
    let nodes: Vec<NodeId> = stops
        .iter()
        .map(|&(_, anchor, level)| {
            let point = anchor.point(graph);
            match anchor {
                Anchor::Node(node) => return node,
                Anchor::Free(_) => {}
                Anchor::Road { segment, along } => {
                    let at = graph.segment(segment).centre.param_at(along);
                    cuts.push((segment, at, NodeId(graph.node_count() as u32)));
                }
            }
            let node = graph.add_node_at_level(point.x, point.y, level);
            edit.added_nodes.push(node);
            node
        })
        .collect();

    // Each slip road's lane runs from the slip road along the road it
    // leaves or joins, through any junction where the road carries straight
    // on, to a new node where the lane starts or ends. With no lane, the
    // road is only cut where the slip road meets it.
    let mut widened: Vec<(SegmentId, [NodeId; 2], bool)> = Vec::new();
    for slip in &plan.slips {
        let slipped = if slip.leaving {
            nodes[0]
        } else {
            nodes[nodes.len() - 1]
        };
        let level = graph.node(slipped).level;
        for (at, piece) in slip.lane(graph).into_iter().enumerate() {
            let road = graph.segment(piece.segment);
            let (curve, length, ends) = (road.curve, road.centre.length(), [road.from, road.to]);
            let node_at = |along: f32| match along {
                along if along <= 0.0 => Some(ends[0]),
                along if along >= length => Some(ends[1]),
                _ => None,
            };
            let start = match at {
                0 => slipped,
                _ => node_at(piece.from).expect("the lane runs on from a junction"),
            };
            let end = node_at(piece.to).unwrap_or_else(|| {
                let at = graph.segment(piece.segment).centre.param_at(piece.to);
                let point = curve.point(at);
                let node = graph.add_node_at_level(point.x, point.y, level);
                edit.added_nodes.push(node);
                cuts.push((piece.segment, at, node));
                node
            });
            widened.push((piece.segment, [start, end], piece.forward));
        }
    }
    // Each road that is cut becomes a chain of shorter ones, and each that
    // gains a lane all along is built again as it is, with the lane.
    cuts.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut changed: Vec<SegmentId> = (cuts.iter().map(|cut| cut.0))
        .chain(widened.iter().map(|lane| lane.0))
        .collect();
    changed.sort();
    changed.dedup();
    for segment in changed {
        let road = graph.segment(segment).clone();
        graph.remove_segment(segment);
        edit.removed_segments.push(segment);
        let mut from = (0.0, road.from);
        let ends = (cuts.iter().filter(|cut| cut.0 == segment)).map(|&(_, at, node)| (at, node));
        for to in ends.chain([(1.0, road.to)]) {
            let mut lanes = road.lanes();
            let lanes_beside = widened.iter().filter(|(widened, ends, _)| {
                *widened == segment && ends.contains(&from.1) && ends.contains(&to.1)
            });
            for &(_, _, forward) in lanes_beside {
                lanes = lanes.with_lane_by_kerb(forward);
            }
            edit.added_segments
                .push(add_piece(graph, &road, from, to, lanes));
            from = to;
        }
    }

    let pieces = edit.added_segments.len();
    for (stops, nodes) in stops.windows(2).zip(nodes.windows(2)) {
        let curves = plan.curve.pieces(stops[0].0, stops[1].0);
        let last = curves.len() - 1;
        let mut from = nodes[0];
        for (piece, curve) in curves.into_iter().enumerate() {
            let to = if piece == last {
                nodes[1]
            } else {
                // Only a flat stretch is long enough to be in pieces: a
                // ramp is one piece of an arc, or less.
                let (point, level) = (curve.end(), stops[0].2);
                let node = graph.add_node_at_level(point.x, point.y, level);
                edit.added_nodes.push(node);
                node
            };
            let curve = curve.pinned(graph.node(from).pos, graph.node(to).pos);
            let road = graph.add_segment_with(from, to, curve, speed_limit, lanes);
            edit.added_segments.push(road);
            from = to;
        }
    }

    let built = Built {
        start: nodes[0],
        end: *nodes.last().expect("a road has two ends"),
        pieces,
    };
    (edit, built)
}

/// Adds the piece of `road`, a road that was taken away, between two
/// nodes, each given with the parameter of the old road's curve there.
pub(crate) fn add_piece(
    graph: &mut Graph,
    road: &Segment,
    from: (f32, NodeId),
    to: (f32, NodeId),
    lanes: Lanes,
) -> SegmentId {
    let curve =
        (road.curve.part(from.0, to.0)).pinned(graph.node(from.1).pos, graph.node(to.1).pos);
    graph.add_segment_with(from.1, to.1, curve, road.speed_limit, lanes)
}

/// Removes each of `nodes` that is left with no road, and notes it in
/// `edit`.
pub(crate) fn remove_bare_nodes(
    graph: &mut Graph,
    nodes: impl IntoIterator<Item = NodeId>,
    edit: &mut Edit,
) {
    for node in nodes {
        if graph.segments_at(node).is_empty() {
            graph.remove_node(node);
            edit.removed_nodes.push(node);
        }
    }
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
    remove_bare_nodes(graph, ends, &mut edit);
    edit
}

/// Several roads worked out together: each planned against the roads there
/// would be once those before it were built.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub plans: Vec<Plan>,
}

impl Layout {
    /// The first thing that stops the whole layout being built.
    pub fn problem(&self) -> Option<Problem> {
        self.plans.iter().find_map(|plan| plan.problem)
    }

    /// What is wrong with the layout, or how much road it is.
    pub fn summary(&self) -> String {
        if let Some(problem) = self.problem() {
            return problem.to_string();
        }
        let length: f32 = self.plans.iter().map(|plan| plan.line.length()).sum();
        let mut summary = format!("{length:.0} m of road");
        let over_water: f32 = self.plans.iter().map(Plan::over_water).sum();
        if over_water > 0.0 {
            summary += &format!(" · bridge {over_water:.0} m");
        }
        summary
    }
}

/// Works out the roads with `lanes` that `pieces` would make, without
/// building them.
pub fn plan_layout(graph: &Graph, pieces: &[Bezier], lanes: Lanes) -> Layout {
    let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
    plan_layout_with_lanes(graph, &styled)
}

/// Works out the roads that `(piece, lanes)` pairs would make, without
/// building them.
pub fn plan_layout_with_lanes(graph: &Graph, pieces: &[(Bezier, Lanes)]) -> Layout {
    let mut trial = graph.clone();
    let (_, plans) = lay_with_lanes(&mut trial, pieces, 1.0);
    Layout { plans }
}

/// Builds the roads that `pieces` make with `lanes`, as one change. One-way
/// roads run the way each piece goes. Builds nothing if any of them
/// cannot be built.
pub fn build_layout(graph: &mut Graph, pieces: &[Bezier], speed_limit: f32, lanes: Lanes) -> Edit {
    let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
    build_layout_with_lanes(graph, &styled, speed_limit)
}

/// Builds the roads that `(piece, lanes)` pairs make, as one change. Builds
/// nothing if any of them cannot be built.
pub fn build_layout_with_lanes(
    graph: &mut Graph,
    pieces: &[(Bezier, Lanes)],
    speed_limit: f32,
) -> Edit {
    let (edit, plans) = lay_with_lanes(graph, pieces, speed_limit);
    if (Layout { plans }).problem().is_some() {
        graph.revert(&edit);
        return Edit::default();
    }
    edit
}

/// Plans and builds each `(piece, lanes)` pair in turn, each end joining
/// whatever is right there. A piece that cannot be built is planned but left out.
fn lay_with_lanes(
    graph: &mut Graph,
    pieces: &[(Bezier, Lanes)],
    speed_limit: f32,
) -> (Edit, Vec<Plan>) {
    let mut edit = Edit::default();
    let mut plans = Vec::new();
    for &(piece, lanes) in pieces {
        let start = roomy_anchor(graph, piece.start(), JOIN);
        let end = roomy_anchor(graph, piece.end(), JOIN);
        let curve = piece.pinned(start.point(graph), end.point(graph));
        let plan = finish(graph, curve, start, end, [0, 0], lanes);
        if plan.problem.is_none() {
            edit.then(build_with(graph, &plan, speed_limit, lanes).0);
        }
        plans.push(plan);
    }
    (edit, plans)
}

/// Standard grid block spacings, m: each fits two buildings of its size
/// across a strip with kerb clearance and room to spare.
pub const GRID_NARROW: f32 = 64.0;
pub const GRID_MEDIUM: f32 = 92.0;
pub const GRID_WIDE: f32 = 128.0;

/// A block of streets dragged out from one corner to the other.
#[derive(Clone, Debug)]
pub struct Grid {
    /// The corner the drag started from.
    pub corner: Vec2,
    /// How many blocks there are each way, and how big they are, m: first
    /// along the road the grid lines up with, then across it.
    pub blocks: (u32, u32),
    pub size: (f32, f32),
    /// Each line of the grid, leaving out what is road already.
    pub pieces: Vec<Bezier>,
    /// Lane configuration for each entry in `pieces` (matching index-for-index).
    pub piece_lanes: Vec<Lanes>,
}

/// Lays out a grid from `from` to the pointer, of blocks about `block`
/// metres across. The grid lines up with the road it starts on, or else the
/// nearest road. With help, a corner dragged onto a road fits the blocks in
/// up to it.
pub fn grid(graph: &Graph, from: Vec2, pointer: Vec2, block: f32, options: Options) -> Grid {
    let start = roomy_anchor(graph, from, options.reach());
    let corner = start.point(graph);
    let along = grid_direction(graph, start, corner);
    let (far, fitted) = match roomy_anchor(graph, pointer, options.reach()) {
        Anchor::Free(_) => (pointer, false),
        _ if !options.assist => (pointer, false),
        end => (end.point(graph), true),
    };
    // The number of blocks, their size and the way they go, one side at a
    // time.
    let side = |direction: Vec2| {
        let extent = (far - corner).dot(direction);
        let way = if extent < 0.0 { -direction } else { direction };
        let count = (extent.abs() / block).round().clamp(1.0, MOST_BLOCKS);
        let fit = extent.abs() / count;
        let size = if fitted && fit >= STREET_ROOM {
            fit
        } else {
            block
        };
        (count as u32, size, way)
    };
    let (count_along, size_along, way_along) = side(along);
    let (count_across, size_across, way_across) = side(along.perp());
    let (long, wide) = (
        way_along * size_along * count_along as f32,
        way_across * size_across * count_across as f32,
    );

    // Every other line runs the other way, so that a grid of one-way
    // streets takes traffic both ways.
    let line = |at: Vec2, to: Vec2, step: u32| {
        if step.is_multiple_of(2) {
            (at, to)
        } else {
            (to, at)
        }
    };
    let mut lines = Vec::new();
    for step in 0..=count_along {
        let at = corner + way_along * size_along * step as f32;
        lines.push(line(at, at + wide, step));
    }
    for step in 0..=count_across {
        let at = corner + way_across * size_across * step as f32;
        lines.push(line(at, at + long, step));
    }
    let pieces: Vec<Bezier> = lines
        .into_iter()
        .flat_map(|(from, to)| open_stretches(graph, from, to))
        .map(|(from, to)| Bezier::straight(from, to))
        .collect();
    let piece_lanes = vec![options.lanes; pieces.len()];
    Grid {
        corner,
        blocks: (count_along, count_across),
        size: (size_along, size_across),
        pieces,
        piece_lanes,
    }
}

/// Lays out a 3-click grid from a player-dragged baseline (`origin` to
/// `axis_end`) expanded perpendicularly toward `expand_to`, with blocks
/// at least `block` metres wide and rounded outer corners when space allows.
///
/// When `inner_one_way` is true, only the interior cross-streets are one-way;
/// the entire outer perimeter (including rounded corners) remains two-way.
pub fn grid_from_axis(
    graph: &Graph,
    origin: Vec2,
    axis_end: Vec2,
    expand_to: Vec2,
    block: f32,
    inner_one_way: bool,
    options: Options,
) -> Grid {
    let start = roomy_anchor(graph, origin, options.reach());
    let corner = start.point(graph);
    let raw_axis = axis_end - corner;
    let axis_len = raw_axis.length();
    let along = if axis_len > 1.0 {
        raw_axis / axis_len
    } else {
        Vec2::X
    };
    let min_block = block.max(STREET_ROOM);
    let count_along = (axis_len / min_block).round().clamp(1.0, MOST_BLOCKS) as u32;
    // Keep strip interspacing fixed at the chosen density so Narrow, Medium
    // and Wide always produce distinct, predictable block widths.
    let size_along = min_block;
    let perp = along.perp();
    let across_signed = (expand_to - corner).dot(perp);
    let way_across = if across_signed < 0.0 { -perp } else { perp };
    let across_len = across_signed.abs();
    // Click 3 extrudes the parallel grid strips to the dragged length without
    // adding interior cross-streets parallel to the baseline.
    let count_across = 1u32;
    let size_across = across_len.max(min_block);

    let long_len = size_along * count_along as f32;
    let wide_len = size_across;
    let long = along * long_len;
    let wide = way_across * wide_len;

    let lanes_per_dir = options.lanes.forward.max(1);
    let outer_lanes = if options.lanes.backward == 0 {
        Lanes::two_way(lanes_per_dir)
    } else {
        options.lanes
    };
    let inner_lanes = if inner_one_way {
        Lanes::one_way(lanes_per_dir)
    } else {
        outer_lanes
    };

    // Round the four outer corners when each block is spacious enough that
    // the corner fillet leaves clean room before the first interior junction.
    let fillet = (size_along.min(size_across) * 0.18).clamp(12.0, 16.0);
    let round_corners = size_along >= fillet + STREET_ROOM + 4.0
        && size_across >= fillet + STREET_ROOM + 4.0
        && long_len >= 2.0 * fillet + STREET_ROOM
        && wide_len >= 2.0 * fillet + STREET_ROOM;

    let orient = |at: Vec2, to: Vec2, step: u32| {
        if step.is_multiple_of(2) {
            (at, to)
        } else {
            (to, at)
        }
    };

    let mut pieces = Vec::new();
    let mut piece_lanes = Vec::new();
    let mut push_line = |a: Vec2, b: Vec2, lanes: Lanes| {
        for (from, to) in open_stretches(graph, a, b) {
            pieces.push(Bezier::straight(from, to));
            piece_lanes.push(lanes);
        }
    };

    // 1. Lay the outer perimeter first so all outer edges are built with
    //    `outer_lanes` (always two-way) before interior ribs join them.
    for step in [0, count_along] {
        let base = corner + along * (size_along * step as f32);
        let (a, b) = if round_corners {
            (
                base + way_across * fillet,
                base + wide - way_across * fillet,
            )
        } else {
            (base, base + wide)
        };
        let (from, to) = orient(a, b, step);
        push_line(from, to, outer_lanes);
    }
    for step in [0, 1] {
        let base = corner + way_across * (wide_len * step as f32);
        let (a, b) = if round_corners {
            (base + along * fillet, base + long - along * fillet)
        } else {
            (base, base + long)
        };
        let (from, to) = orient(a, b, step);
        push_line(from, to, outer_lanes);
    }
    // 2. Lay interior parallel ribs (spaced by density along the baseline,
    //    one-way alternating when `inner_one_way` is set) with NO interior
    //    cross-streets cutting across them.
    for step in 1..count_along {
        let base = corner + along * (size_along * step as f32);
        let (from, to) = orient(base, base + wide, step);
        push_line(from, to, inner_lanes);
    }

    if round_corners {
        // Four exact quarter-circle fillets connecting the outer edges (two-way).
        let k = 0.5522848 * fillet;
        let c00 = corner;
        let c10 = corner + long;
        let c01 = corner + wide;
        let c11 = corner + long + wide;
        let corners = [
            (
                c00 + way_across * fillet,
                -way_across,
                c00 + along * fillet,
                along,
            ),
            (
                c10 - along * fillet,
                along,
                c10 + way_across * fillet,
                way_across,
            ),
            (
                c11 - way_across * fillet,
                way_across,
                c11 - along * fillet,
                -along,
            ),
            (
                c01 + along * fillet,
                -along,
                c01 - way_across * fillet,
                -way_across,
            ),
        ];
        for (p0, d0, p3, d1) in corners {
            pieces.push(Bezier([p0, p0 + d0 * k, p3 - d1 * k, p3]));
            piece_lanes.push(outer_lanes);
        }
    }

    Grid {
        corner,
        blocks: (count_along, count_across),
        size: (size_along, size_across),
        pieces,
        piece_lanes,
    }
}

/// Result of planning a smooth short-turn road (compact circular turn + straight
/// exit leg) from a known start point and heading to the pointer.
#[derive(Clone, Debug)]
pub struct ShortTurn {
    pub pieces: Vec<Bezier>,
    pub end_anchor: Anchor,
    pub end_point: Vec2,
    pub end_heading: Vec2,
    pub angle_deg: f32,
    pub length: f32,
}

/// Splits a circular arc of radius `r` around `centre`, starting at unit radial
/// `start_radial`, turning by `sweep` radians (> 0) in direction `side` (+1 right
/// / clockwise in y-down, -1 left / counter-clockwise), into exact cubic Beziers.
fn arc_beziers(centre: Vec2, r: f32, start_radial: Vec2, sweep: f32, side: f32) -> Vec<Bezier> {
    let pieces = ((sweep.to_degrees() / 90.0).ceil() as usize).clamp(1, 3);
    let step = sweep / pieces as f32;
    let k = (4.0 / 3.0) * (step / 4.0).tan() * r;
    let mut out = Vec::with_capacity(pieces);
    for i in 0..pieces {
        let a0 = side * step * i as f32;
        let a1 = side * step * (i + 1) as f32;
        let r0 = start_radial.rotate(Vec2::from_angle(a0));
        let r1 = start_radial.rotate(Vec2::from_angle(a1));
        let t0 = r0.perp() * side;
        let t1 = r1.perp() * side;
        let p0 = centre + r0 * r;
        let p3 = centre + r1 * r;
        out.push(Bezier([p0, p0 + t0 * k, p3 - t1 * k, p3]));
    }
    out
}

/// Plans a smooth short-turn road from `from` leaving along `heading` toward
/// `pointer`: straight if nearly ahead, crisp rounded 90° turn when angle
/// snapping is on and the pointer pulls sideways, or a smooth compact circular
/// turn + tangent straight leg for any free angle.
pub fn short_turn(
    graph: &Graph,
    from: Vec2,
    heading: Vec2,
    pointer: Vec2,
    options: Options,
) -> Option<ShortTurn> {
    let end_anchor = anchor_at_level(graph, pointer, options.reach(), options.level);
    let target = end_anchor.point(graph);
    let delta = target - from;
    if delta.length() < STREET_ROOM {
        return None;
    }
    let h = heading.normalize();
    let fwd = delta.dot(h);
    let lat = delta.dot(h.perp());

    // Nearly straight ahead: build a single straight road.
    if fwd > STREET_ROOM && (lat.abs() < 4.0 || lat.abs().atan2(fwd).to_degrees() < STRAIGHT_ON) {
        let end = if end_anchor.is_free() && options.assist {
            from + h * fwd
        } else {
            target
        };
        let straight = Bezier::straight(from, end);
        let length = Path::along(&straight, 0.0).length();
        return Some(ShortTurn {
            pieces: vec![straight],
            end_anchor,
            end_point: end,
            end_heading: (end - from).normalize_or(h),
            angle_deg: 0.0,
            length,
        });
    }

    let side = if lat >= 0.0 { 1.0 } else { -1.0 };
    let perp = h.perp() * side;

    // With angle snapping on and the pointer ahead and sideways, produce a
    // crisp short-radius 90° rounded turn + straight leg (matching city-builder
    // quick-turn ergonomics).
    if options.assist && end_anchor.is_free() && fwd >= MIN_RADIUS && lat.abs() >= MIN_RADIUS {
        let r = 32.0_f32.min(fwd).min(lat.abs()).max(MIN_RADIUS);
        let mut pieces = Vec::new();
        let (t0, r_use) = if fwd - r >= STREET_ROOM {
            let t0 = from + h * (fwd - r);
            pieces.push(Bezier::straight(from, t0));
            (t0, r)
        } else {
            (from, fwd.min(36.0).min(lat.abs()).max(MIN_RADIUS))
        };
        let centre = t0 + perp * r_use;
        let arc = arc_beziers(centre, r_use, -perp, std::f32::consts::FRAC_PI_2, side);
        let t1 = arc.last().unwrap().0[3];
        pieces.extend(arc);
        let out_len = lat.abs() - r_use;
        let end = if out_len >= STREET_ROOM {
            let end = t1 + perp * out_len;
            pieces.push(Bezier::straight(t1, end));
            end
        } else {
            t1
        };
        let length: f32 = pieces.iter().map(|b| Path::along(b, 0.0).length()).sum();
        return Some(ShortTurn {
            pieces,
            end_anchor: Anchor::Free(end),
            end_point: end,
            end_heading: perp,
            angle_deg: 90.0,
            length,
        });
    }

    // Free-angle short turn: circle of compact radius tangent to `h` at `from`,
    // exiting tangentially straight toward `target`.
    let r = 30.0_f32.min(delta.length() * 0.42).max(MIN_RADIUS);
    let centre = from + perp * r;
    let to_target = target - centre;
    let dist = to_target.length();
    if dist <= r + 2.0 {
        return None;
    }
    let alpha = (r / dist).clamp(-1.0, 1.0).acos();
    let dir_to_target = to_target / dist;
    let exit_radial = dir_to_target.rotate(Vec2::from_angle(-side * alpha));
    let start_radial = -perp;
    let raw_angle = start_radial.angle_to(exit_radial) * side;
    let sweep = raw_angle.rem_euclid(TAU);
    if sweep < 0.04 || sweep.to_degrees() > 260.0 {
        return None;
    }
    let mut pieces = arc_beziers(centre, r, start_radial, sweep, side);
    let t_pt = pieces.last().unwrap().0[3];
    let exit_heading = (exit_radial.perp() * side).normalize();
    let end = if t_pt.distance(target) >= STREET_ROOM {
        pieces.push(Bezier::straight(t_pt, target));
        target
    } else {
        t_pt
    };
    let length: f32 = pieces.iter().map(|b| Path::along(b, 0.0).length()).sum();
    Some(ShortTurn {
        pieces,
        end_anchor,
        end_point: end,
        end_heading: exit_heading,
        angle_deg: sweep.to_degrees(),
        length,
    })
}

/// The way a grid that starts at `anchor` lines up.
fn grid_direction(graph: &Graph, anchor: Anchor, corner: Vec2) -> Vec2 {
    let on_road =
        |segment: SegmentId, along: f32| graph.segment(segment).centre.direction_at(along);
    match anchor {
        Anchor::Road { segment, along } => on_road(segment, along),
        Anchor::Node(_) => arms(graph, anchor).first().copied().unwrap_or(Vec2::X),
        Anchor::Free(_) => graph
            .nearest_segment(corner, GRID_ALIGN)
            .map_or(Vec2::X, |(segment, along)| on_road(segment, along)),
    }
}

/// The stretches of the straight line from `from` to `to` that no road
/// runs along already, each long enough to be a road.
fn open_stretches(graph: &Graph, from: Vec2, to: Vec2) -> Vec<(Vec2, Vec2)> {
    let (direction, length) = ((to - from).normalize(), from.distance(to));
    // Only roads that come near the line can run along it.
    let middle = from.lerp(to, 0.5);
    let near: Vec<&Path> = graph
        .live_segments()
        .filter(|&segment| on_ground(graph, segment))
        .map(|segment| &graph.segment(segment).centre)
        .filter(|centre| centre.may_reach(middle, length / 2.0 + COVERED))
        .collect();
    if near.is_empty() {
        return vec![(from, to)];
    }
    let steps = length.ceil() as usize;
    let points: Vec<(Vec2, bool)> = (0..=steps)
        .map(|step| {
            let point = from.lerp(to, step as f32 / steps as f32);
            let covered = near.iter().any(|centre| {
                centre
                    .nearest_within(point, COVERED)
                    .is_some_and(|(along, _)| {
                        centre.direction_at(along).dot(direction).abs() > 0.99
                    })
            });
            (point, covered)
        })
        .collect();
    let mut stretches = Vec::new();
    let mut first = 0;
    for run in points.chunk_by(|a, b| a.1 == b.1) {
        if !run[0].1 {
            // Reach one step into the road on either side, so as to join it.
            let last = (first + run.len()).min(points.len() - 1);
            stretches.push((points[first.saturating_sub(1)].0, points[last].0));
        }
        first += run.len();
    }
    stretches.retain(|(from, to)| from.distance(*to) >= STREET_ROOM);
    stretches
}

/// A road laid out beside one that is there.
#[derive(Clone, Debug)]
pub struct Parallel {
    /// The pieces of road it follows, in order.
    pub road: Vec<SegmentId>,
    pub pieces: Vec<Bezier>,
}

/// One piece of the road that a parallel road follows, the way it goes.
#[derive(Clone, Copy)]
struct Step {
    segment: SegmentId,
    curve: Bezier,
    from: NodeId,
    to: NodeId,
}

impl Step {
    fn of(graph: &Graph, segment: SegmentId) -> Step {
        let road = graph.segment(segment);
        Step {
            segment,
            curve: road.curve,
            from: road.from,
            to: road.to,
        }
    }

    fn reversed(self) -> Step {
        Step {
            curve: self.curve.reversed(),
            from: self.to,
            to: self.from,
            ..self
        }
    }
}

/// Lays out a road `spacing` metres from the road nearest the pointer, on
/// the side the pointer is on. It follows that road round its bends and on
/// through any junction where the road goes on nearly straight. An end at a
/// junction runs on or stops short to meet the road across there. Only
/// beside a road on the ground.
pub fn parallel(graph: &Graph, pointer: Vec2, spacing: f32) -> Option<Parallel> {
    let (segment, along) = graph.nearest_segment(pointer, 1.5 * spacing)?;
    if !on_ground(graph, segment) {
        return None;
    }
    let road = graph.segment(segment);
    let right = road.centre.direction_at(along).perp();
    let offset = spacing * (pointer - road.centre.point_at(along)).dot(right).signum();

    let mut chain = vec![Step::of(graph, segment)];
    let followed = |chain: &[Step], step: &Step| chain.iter().any(|s| s.segment == step.segment);
    loop {
        let last = chain[chain.len() - 1];
        match straight_on(graph, last.to, last.segment, last.curve.direction(1.0)) {
            Some(next) if !followed(&chain, &next) => chain.push(next),
            _ => break,
        }
    }
    loop {
        let first = chain[0];
        match straight_on(
            graph,
            first.from,
            first.segment,
            -first.curve.direction(0.0),
        ) {
            Some(next) if !followed(&chain, &next) => chain.insert(0, next.reversed()),
            _ => break,
        }
    }
    // Only as far as the new road can bend: out each way from the piece
    // pointed at, up to the first piece it would be too tight beside.
    let all: Vec<SegmentId> = chain.iter().map(|step| step.segment).collect();
    let bends = |step: &Step| {
        step.curve.tightest_radius().is_infinite()
            || step.curve.offset(offset).tightest_radius() >= MIN_RADIUS
    };
    let home = all.iter().position(|&s| s == segment).expect("followed");
    let first_kept = chain[..home]
        .iter()
        .rposition(|step| !bends(step))
        .map_or(0, |at| at + 1);
    let last_kept = chain[home + 1..]
        .iter()
        .position(|step| !bends(step))
        .map_or(chain.len(), |at| home + 1 + at);
    let chain = &chain[first_kept..last_kept];
    // A road that is not followed meets the end there.
    let at_junction = |node: NodeId| graph.segments_at(node).iter().any(|s| !all.contains(s));

    // Where the new road passes each end and each node between: square off
    // the road at an end, and on the line halfway between the two pieces at
    // a node between.
    let (first, last) = (chain[0], chain[chain.len() - 1]);
    let mut points = vec![first.curve.start() + first.curve.direction(0.0).perp() * offset];
    for pair in chain.windows(2) {
        let into = pair[0].curve.direction(1.0).perp();
        let halfway = (into + pair[1].curve.direction(0.0).perp()).normalize();
        points.push(pair[1].curve.start() + halfway * offset / halfway.dot(into));
    }
    points.push(last.curve.end() + last.curve.direction(1.0).perp() * offset);

    let mut pieces: Vec<Bezier> = chain
        .iter()
        .zip(points.windows(2))
        .map(|(step, ends)| {
            if step.curve.tightest_radius().is_infinite() {
                Bezier::straight(ends[0], ends[1])
            } else {
                step.curve.offset(offset).pinned(ends[0], ends[1])
            }
        })
        .collect();

    // An end at a junction runs on or stops short to meet the road across.
    let meet = |piece: Bezier| match meet_road_across(graph, &all, piece, spacing) {
        Some(hit) => piece.pinned(piece.start(), hit),
        None => piece,
    };
    let count = pieces.len();
    if at_junction(last.to) {
        pieces[count - 1] = meet(pieces[count - 1]);
    }
    if at_junction(first.from) {
        pieces[0] = meet(pieces[0].reversed()).reversed();
    }
    // As a one-way street it runs the way the near lane of the road beside
    // it does, or against a one-way street, so that the two make a pair.
    let beside_one_way = graph.segment(segment).backward.is_empty();
    if beside_one_way || offset < 0.0 {
        pieces = pieces.iter().rev().map(Bezier::reversed).collect();
    }
    let road = chain.iter().map(|step| step.segment).collect();
    Some(Parallel { road, pieces })
}

/// The road that carries on from `segment` through `node` within `FOLLOW`
/// of `direction`, going away from `node`.
fn straight_on(graph: &Graph, node: NodeId, segment: SegmentId, direction: Vec2) -> Option<Step> {
    let (other, _) = graph
        .segments_at(node)
        .into_iter()
        .filter(|&other| other != segment && on_ground(graph, other))
        .map(|other| {
            let leaves = graph.segment(other).direction_from(node);
            (other, direction.angle_to(leaves).abs().to_degrees())
        })
        .filter(|&(_, turn)| turn < FOLLOW)
        .min_by(|a, b| a.1.total_cmp(&b.1))?;
    let step = Step::of(graph, other);
    Some(if step.from == node {
        step
    } else {
        step.reversed()
    })
}

/// Where the line through the end of `piece` meets a road that is not one
/// of `ours`, within `reach` metres of the end either way.
fn meet_road_across(graph: &Graph, ours: &[SegmentId], piece: Bezier, reach: f32) -> Option<Vec2> {
    let (end, direction) = (piece.end(), piece.direction(1.0));
    let back = reach
        .min(Path::along(&piece, 0.0).length() - STREET_ROOM)
        .max(0.0);
    let probe = Path::along(
        &Bezier::straight(end - direction * back, end + direction * reach),
        0.0,
    );
    graph
        .live_segments()
        .filter(|&segment| !ours.contains(&segment) && on_ground(graph, segment))
        .flat_map(|segment| probe.crossings(&graph.segment(segment).centre))
        .map(|(along, _)| probe.point_at(along))
        .min_by(|a, b| a.distance(end).total_cmp(&b.distance(end)))
}

/// Where the next piece of road starts.
#[derive(Clone, Copy, Debug)]
struct Start {
    anchor: Anchor,
    /// The position of the anchor, kept in case what it names goes.
    point: Vec2,
    level: i8,
    /// The direction in which the piece before arrived here. `None` for the
    /// first piece: see `leaves`.
    heading: Option<Vec2>,
}

impl Start {
    /// The direction in which the piece of road from here is drawn to
    /// carry on smoothly from what is here.
    fn carries_on_along(&self, graph: &Graph, options: Options) -> Option<Vec2> {
        (self.heading).or_else(|| leaves(graph, self.anchor, options))
    }

    /// The piece of road from here to the pointer: a bend round `corner`,
    /// if there is one.
    fn piece(&self, graph: &Graph, corner: Option<Vec2>, pointer: Vec2, options: Options) -> Plan {
        let leave = match corner {
            Some(corner) => Leave::Round(corner),
            None => Leave::Along(self.carries_on_along(graph, options)),
        };
        plan_piece(graph, (self.anchor, self.level), leave, pointer, options)
    }

    /// The first leg of a bend from here, with the pointer at `pointer`. A
    /// one-way road that would leave the side of a road here as a slip road
    /// has its corner along the traffic, as a road that carries on has it
    /// straight ahead.
    fn leg(&self, graph: &Graph, pointer: Vec2, options: Options) -> Leg {
        let from = self.anchor.point(graph);
        let heading = self
            .carries_on_along(graph, options)
            .or_else(|| slip_heading(graph, self.anchor, pointer - from, pointer, options));
        let (corner, guides) = corner_at(graph, self.anchor, heading, pointer, options);
        Leg {
            start: self.anchor,
            from,
            corner,
            guides,
        }
    }
}

/// The first leg of a bend, before its corner is set: the line from where
/// the bend starts to where a click would put the corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub start: Anchor,
    pub from: Vec2,
    pub corner: Vec2,
    /// The guide lines the corner sticks to, each from the junction it
    /// carries on from to the corner.
    pub guides: Vec<(Vec2, Vec2)>,
}

impl Leg {
    pub fn length(&self) -> f32 {
        self.from.distance(self.corner)
    }

    /// What to tell the player about the leg: its length.
    pub fn summary(&self) -> String {
        format!("{:.0} m", self.length())
    }
}

/// The direction in which the first piece of a road is drawn out of `anchor`
/// to carry on smoothly from what is there: out of a road end, or along the
/// one-way road that it splits from or joins there. Worked out for each
/// plan, not when the road is started: the player may turn the road round
/// after that.
fn leaves(graph: &Graph, anchor: Anchor, options: Options) -> Option<Vec2> {
    let Anchor::Node(node) = anchor else {
        return None;
    };
    dead_end_heading(graph, node).or_else(|| fork_heading(graph, anchor, true, options))
}

/// What the road tool would do at the pointer.
#[derive(Clone, Debug)]
pub enum Preview {
    /// Not drawing: what a road started here would attach to.
    Start(Anchor),
    /// Drawing a bend with no corner yet: its first leg, to here.
    Leg(Leg),
    /// Drawing: the road to here.
    Road(Box<Plan>),
}

/// The road tool. A click starts a road, and each click after that builds a
/// piece and starts the next at the pointer, until the road joins another
/// there or the player stops. The pieces of a one-way road drawn from its end
/// (see `Options::flipped`) are one road that runs towards the first click.
///
/// Drawing bends, each piece takes one click more: the click before the one
/// that builds it sets its corner.
#[derive(Default)]
pub struct RoadTool {
    /// Where each piece of the road being drawn started. The last is where
    /// the next piece will start.
    starts: Vec<Start>,
    /// Whether each piece is drawn as a bend, by its corner.
    bend: bool,
    /// The corner of the piece being drawn, once it is set.
    corner: Option<Vec2>,
}

impl RoadTool {
    pub fn is_drawing(&self) -> bool {
        !self.starts.is_empty()
    }

    /// Whether a piece of the road being drawn has been built, so that the
    /// next piece carries it on.
    pub fn carries_on(&self) -> bool {
        self.starts.len() > 1
    }

    /// The level the next piece of road starts at, while drawing.
    pub fn start_level(&self) -> Option<i8> {
        self.starts.last().map(|start| start.level)
    }

    /// Sets whether the tool draws each piece as a bend, by its corner. A
    /// corner that was set goes.
    pub fn set_bend(&mut self, bend: bool) {
        self.bend = bend;
        self.corner = None;
    }

    /// Whether the next click sets the corner of a bend.
    pub fn needs_corner(&self) -> bool {
        self.bend && self.is_drawing() && self.corner.is_none()
    }

    /// Whether the corner of the piece being drawn is set.
    pub fn has_corner(&self) -> bool {
        self.corner.is_some()
    }

    /// Takes back the corner of the piece being drawn, for the player to
    /// set it again. Returns whether there was one.
    pub fn drop_corner(&mut self) -> bool {
        self.corner.take().is_some()
    }

    pub fn preview(&self, graph: &Graph, pointer: Vec2, options: Options) -> Preview {
        match self.starts.last() {
            Some(start) if self.needs_corner() => Preview::Leg(start.leg(graph, pointer, options)),
            Some(start) => {
                Preview::Road(Box::new(start.piece(graph, self.corner, pointer, options)))
            }
            None => Preview::Start(start_at(graph, pointer, options).0),
        }
    }

    /// Starts a road at the pointer, sets the corner of a bend there, or
    /// builds the piece to it. Returns whether a piece was built.
    pub fn click(
        &mut self,
        world: &mut World,
        pointer: Vec2,
        options: Options,
        speed_limit: f32,
    ) -> bool {
        let graph = world.graph();
        let Some(start) = self.starts.last() else {
            let (anchor, level) = start_at(graph, pointer, options);
            self.starts.push(Start {
                anchor,
                point: anchor.point(graph),
                level,
                heading: None,
            });
            return false;
        };
        if self.needs_corner() {
            let leg = start.leg(graph, pointer, options);
            if leg.length() >= CORNER_AHEAD {
                self.corner = Some(leg.corner);
            }
            return false;
        }
        let plan = start.piece(graph, self.corner, pointer, options);
        if plan.problem.is_some() {
            return false;
        }
        let lanes = options.lanes;
        let Some(built) = world.try_edit(|graph| build_with(graph, &plan, speed_limit, lanes))
        else {
            // The budget does not cover it: the road stays as it was drawn.
            return false;
        };
        self.corner = None;
        // The end at the pointer: the start of a road drawn from its end.
        let end = usize::from(!options.runs_back());
        if [plan.start, plan.end][end].is_free() {
            let t = end as f32;
            self.starts.push(Start {
                anchor: Anchor::Node([built.start, built.end][end]),
                point: plan.curve.point(t),
                level: plan.levels[end],
                heading: Some(plan.curve.direction(t) * options.sign()),
            });
        } else {
            // The road has joined the others: it is finished.
            self.stop();
        }
        true
    }

    /// Returns the active start point and smooth continuation heading if the
    /// road tool is currently drawing from a known direction.
    pub fn active_start(&self, graph: &Graph, options: Options) -> Option<(Vec2, Vec2)> {
        let start = self.starts.last()?;
        let heading = start.carries_on_along(graph, options)?;
        Some((start.anchor.point(graph), heading))
    }

    /// Advances the road tool's continuation anchor after an external multi-piece
    /// layout (such as `short_turn`) finished at `end_point` heading `end_heading`.
    pub fn continue_from(&mut self, graph: &Graph, end_point: Vec2, end_heading: Vec2, level: i8) {
        self.corner = None;
        if let Anchor::Node(node) = anchor_at_level(graph, end_point, 1.5, level) {
            self.starts.push(Start {
                anchor: Anchor::Node(node),
                point: graph.node(node).pos,
                level,
                heading: Some(end_heading.normalize()),
            });
        } else {
            self.stop();
        }
    }

    /// Stops drawing.
    pub fn stop(&mut self) {
        self.starts.clear();
        self.corner = None;
    }

    /// Call after a change to the roads was undone. Goes back to where the
    /// piece before started, so the player can draw it again.
    pub fn step_back(&mut self, graph: &Graph) {
        self.corner = None;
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
    use crate::curve::Arc;
    use crate::graph::EdgeId;
    use crate::lanes::{Turning, ends, starts_empty, turning};
    use crate::route::shortest_route;
    use crate::testing::{exits, straight, wide_crossroads};

    const SPEED: f32 = 10.0;
    const HELP: Options = Options {
        reach: 6.0,
        assist: true,
        straight: false,
        lanes: Lanes::two_way(1),
        level: 0,
        flipped: false,
        slip_lane: true,
        hold: None,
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

    /// Asserts that a plan has a problem of the kind `expected` matches.
    fn is(plan: &Plan, expected: fn(&Problem) -> bool) {
        assert!(
            plan.problem.as_ref().is_some_and(expected),
            "{:?}",
            plan.problem
        );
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
        assert_eq!(
            anchor_at(&graph, point(80.0, 9.0), 6.0),
            Anchor::Free(point(80.0, 9.0))
        );
        // Near a dead end, but out of reach of it: the road, as the dead
        // end takes no room from it.
        assert_eq!(
            anchor_at(&graph, point(9.0, 1.0), 6.0),
            Anchor::Road {
                segment,
                along: 9.0
            }
        );

        // On the road inside a junction, or nearly: the junction. A street
        // joins from the north at x = 100, and its junction takes 5.5 m of
        // the street either side.
        let mut graph = graph;
        let (middle, north) = (graph.add_node(100.0, 0.0), graph.add_node(100.0, -80.0));
        cut_at(&mut graph, segment, middle);
        graph.add_road(middle, north, SPEED);
        assert_eq!(
            anchor_at(&graph, point(106.0, 5.0), 6.0),
            Anchor::Node(middle)
        );
        assert!(matches!(
            anchor_at(&graph, point(107.0, 5.0), 6.0),
            Anchor::Road { along, .. } if (along - 7.0).abs() < 1e-3
        ));
    }

    /// Cuts the straight road `segment` in two at `node`, which lies on it.
    fn cut_at(graph: &mut Graph, segment: SegmentId, node: NodeId) {
        let road = graph.segment(segment).clone();
        graph.remove_segment(segment);
        for (from, to) in [(road.from, node), (node, road.to)] {
            let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, curve, road.speed_limit, road.lanes());
        }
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
        assert_eq!(plan.summary(), "100 m");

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
    fn road_drawn_through_a_junction_joins_it() {
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (100.0, 80.0)]
            .iter()
            .map(|&(x, y)| graph.add_node(x, y))
            .collect();
        for (a, b) in [(0, 1), (1, 2), (1, 3)] {
            graph.add_road(nodes[a], nodes[b], SPEED);
        }
        let plan = free_plan(&graph, point(40.0, -60.0), point(160.0, 60.0), NO_HELP);
        assert_eq!(plan.problem, None);
        assert_eq!(plan.crossings.len(), 1);
        assert_eq!(plan.crossings[0].on, Anchor::Node(nodes[1]));
        build(&mut graph, &plan, SPEED);
        assert_eq!(graph.segments_at(nodes[1]).len(), 5);
        // Too sharp against one of the roads there.
        let sliver = free_plan(&graph, point(0.0, 20.0), point(200.0, -20.0), NO_HELP);
        assert!(matches!(sliver.problem, Some(Problem::TooShallow { .. })));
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
        // Asked for straight: a straight road.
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
        // Behind the end of the street: an arc all the same, round past a
        // half circle.
        let back = plan(
            &graph,
            Anchor::Node(east),
            heading,
            point(150.0, 80.0),
            HELP,
        );
        assert!((back.radius - 55.6).abs() < 0.1, "radius {}", back.radius);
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

    /// Where an arc that leaves the east end of `street` along it, and turns
    /// right through `degrees` at `radius`, ends.
    fn round_from_the_street(degrees: f32, radius: f32) -> Vec2 {
        let turn = degrees.to_radians();
        point(200.0 + radius * turn.sin(), radius * (1.0 - turn.cos()))
    }

    /// The road from the east end of `street`, carrying on from it, to `to`.
    fn from_the_street(graph: &Graph, to: Vec2, options: Options) -> Plan {
        let east = node_at(graph, point(200.0, 0.0));
        plan(graph, Anchor::Node(east), Some(Vec2::X), to, options)
    }

    /// How many pieces of road `plan` is built as.
    fn pieces(graph: &Graph, plan: &Plan) -> usize {
        let (edit, built) = build_with(&mut graph.clone(), plan, SPEED, Lanes::two_way(1));
        edit.added_segments.len() - built.pieces
    }

    /// The roads that are in `graph` and not in `before`, in the order they
    /// were built.
    fn built_since(graph: &Graph, before: &Graph) -> Vec<SegmentId> {
        graph
            .live_segments()
            .filter(|&segment| !before.segment_is_live(segment))
            .collect()
    }

    /// Asserts that every point of `roads` is within 5 cm of the circle
    /// round `centre` with `radius`.
    fn assert_round(graph: &Graph, roads: &[SegmentId], centre: Vec2, radius: f32) {
        for &road in roads {
            let curve = graph.segment(road).curve;
            for step in 0..=20 {
                let out = curve.point(step as f32 / 20.0).distance(centre);
                assert!((out - radius).abs() < 0.05, "{out} m out, not {radius}");
            }
        }
    }

    /// The angle between two directions, degrees.
    fn degrees_between(a: Vec2, b: Vec2) -> f32 {
        a.angle_to(b).to_degrees().abs()
    }

    /// How far the road turns from end to end, degrees.
    fn turn_of(graph: &Graph, road: SegmentId) -> f32 {
        let curve = graph.segment(road).curve;
        degrees_between(curve.direction(0.0), curve.direction(1.0))
    }

    /// The level of the start and of the end of each of `roads`.
    fn levels_of(graph: &Graph, roads: &[SegmentId]) -> Vec<[i8; 2]> {
        roads
            .iter()
            .map(|&road| graph.segment(road))
            .map(|road| [road.from, road.to].map(|node| graph.node(node).level))
            .collect()
    }

    /// Asserts that `roads` are one road end to end, with no kink where two
    /// of them meet, and that none turns more than a third of a circle.
    fn assert_smooth(graph: &Graph, roads: &[SegmentId]) {
        for pair in roads.windows(2) {
            let [before, after] = [pair[0], pair[1]].map(|road| graph.segment(road));
            assert_eq!(before.to, after.from);
            let (arrives, leaves) = (before.curve.direction(1.0), after.curve.direction(0.0));
            assert!(arrives.distance(leaves) < 1e-3, "{arrives} then {leaves}");
        }
        for &road in roads {
            assert!(turn_of(graph, road) < 120.5, "{}", turn_of(graph, road));
        }
    }

    #[test]
    fn an_arc_past_a_half_circle_is_built_as_round_pieces_in_one_click() {
        let (graph, _) = street();
        let mut world = World::new(graph);
        let before = world.graph().clone();
        let east = node_at(world.graph(), point(200.0, 0.0));
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
        // Three quarters of a circle of 40 m to the right, round (200, 40):
        // the pointer is behind the end of the street.
        let end = round_from_the_street(270.0, 40.0);
        assert!(end.distance(point(160.0, 40.0)) < 1e-3);
        let plan = planned(&tool, world.graph(), end, NO_HELP);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!((plan.radius - 40.0).abs() < 0.01, "radius {}", plan.radius);
        // The preview is the whole arc: one line, with its whole length.
        let length = 40.0 * 270.0_f32.to_radians();
        assert!((plan.line.length() - length).abs() < 0.5);
        assert_eq!(plan.summary(), "188 m · Radius 40 m, 270°");
        assert!(plan.curve.direction(1.0).distance(Vec2::NEG_Y) < 1e-4);

        // One click builds it as three pieces of a quarter circle each.
        assert!(tool.click(&mut world, end, NO_HELP, SPEED));
        let graph = world.graph();
        let arc = built_since(graph, &before);
        assert_eq!(arc.len(), 3);
        assert_eq!(graph.segment(arc[0]).from, east);
        assert_round(graph, &arc, point(200.0, 40.0), 40.0);
        assert_smooth(graph, &arc);
        for &piece in &arc {
            let turn = turn_of(graph, piece);
            assert!((turn - 90.0).abs() < 0.1, "{turn}");
        }
        // A plain node between two pieces: each runs on into the next.
        let joint = graph.segment(arc[0]).to;
        assert_eq!(graph.segments_at(joint).len(), 2);
        assert_eq!(graph.carries_on(joint, arc[0]), Some(arc[1]));

        // The tool carries on from the pointer, the way the arc arrived.
        assert!(tool.carries_on());
        let next = planned(&tool, graph, point(160.0, 20.0), NO_HELP);
        assert_eq!(next.start, Anchor::Node(node_at(graph, end)));
        assert!(next.radius.is_infinite());
        assert!(next.curve.direction(0.0).distance(Vec2::NEG_Y) < 1e-4);

        // One undo takes the whole arc away, and the tool goes back to
        // where it started.
        assert!(world.undo());
        assert_eq!(world.graph().live_segments().count(), 1);
        tool.step_back(world.graph());
        let again = planned(&tool, world.graph(), end, NO_HELP);
        assert_eq!(again.start, Anchor::Node(east));
        assert_eq!(again.problem, None);
    }

    #[test]
    fn an_arc_is_one_piece_up_to_a_third_of_a_circle_and_straight_past_300_degrees() {
        let (graph, _) = street();
        let arc = |degrees: f32, radius: f32| {
            let to = round_from_the_street(degrees, radius);
            from_the_street(&graph, to, NO_HELP)
        };
        let third = arc(120.0, 40.0);
        assert_eq!(third.problem, None);
        assert_eq!(pieces(&graph, &third), 1);
        assert!((third.radius - 40.0).abs() < 1.0, "radius {}", third.radius);
        // Two pieces of 75 degrees, and four of 75.
        let wider = arc(150.0, 40.0);
        assert_eq!(wider.problem, None);
        assert_eq!(pieces(&graph, &wider), 2);
        assert!((wider.radius - 40.0).abs() < 0.01);
        let most = arc(300.0, 40.0);
        assert_eq!(pieces(&graph, &most), 3);
        assert!((most.radius - 40.0).abs() < 0.01);
        // Further round, or tighter than a road can bend: a straight road.
        assert!(arc(310.0, 40.0).radius.is_infinite());
        assert!(arc(200.0, 8.0).radius.is_infinite());
        // Asked for straight: a straight road.
        let straight = Options {
            straight: true,
            ..NO_HELP
        };
        let to = round_from_the_street(270.0, 40.0);
        assert!(from_the_street(&graph, to, straight).radius.is_infinite());
    }

    #[test]
    fn an_arc_that_the_budget_does_not_cover_all_of_is_not_built() {
        let (graph, _) = street();
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
        // Three pieces of 63 m each, and metres for two of them.
        let end = round_from_the_street(270.0, 40.0);
        let budget = world.budget_mut();
        budget.set_free(false);
        budget.add(130 - budget.metres());
        assert!(!tool.click(&mut world, end, NO_HELP, SPEED));
        assert_eq!(world.graph().live_segments().count(), 1);
        assert_eq!(world.budget().metres(), 130);
        // With metres for all of it, it is paid for once, and undo gives
        // it all back.
        world.budget_mut().add(70);
        assert!(tool.click(&mut world, end, NO_HELP, SPEED));
        assert_eq!(world.graph().live_segments().count(), 4);
        assert!((10..=12).contains(&world.budget().metres()));
        assert!(world.undo());
        assert_eq!(world.budget().metres(), 200);
    }

    #[test]
    fn a_long_arc_makes_a_junction_where_it_crosses_a_road_and_keeps_clear_of_one_beside_it() {
        let (mut graph, _) = street();
        // A street across the arc an eighth of a circle round it, square on.
        let (inside, outside) = (graph.add_node(210.0, 30.0), graph.add_node(270.0, -30.0));
        graph.add_road(inside, outside, SPEED);
        let end = round_from_the_street(270.0, 40.0);
        let plan = from_the_street(&graph, end, NO_HELP);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.crossings.len(), 1);
        let crossing = round_from_the_street(45.0, 40.0);
        assert!(plan.crossings[0].point.distance(crossing) < 0.2);

        // It is cut at the junction, as any road is, and the rest of it is
        // laid as equal pieces of no more than a third of a circle.
        let before = graph.clone();
        build(&mut graph, &plan, SPEED);
        let junction = node_at(&graph, crossing);
        assert_eq!(graph.segments_at(junction).len(), 4);
        let arc: Vec<SegmentId> = built_since(&graph, &before)
            .into_iter()
            .filter(|&road| graph.segment(road).curve.tightest_radius().is_finite())
            .collect();
        assert_eq!(arc.len(), 3);
        assert_eq!(graph.segment(arc[0]).to, junction);
        assert_smooth(&graph, &arc);

        // A street close beside the far side of the arc: the whole arc is
        // refused, and the plan says where.
        let (mut graph, _) = street();
        let (west, east) = (graph.add_node(170.0, 84.0), graph.add_node(230.0, 84.0));
        graph.add_road(west, east, SPEED);
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
        let plan = planned(&tool, world.graph(), end, NO_HELP);
        let Some(Problem::Beside { at }) = plan.problem else {
            panic!("{:?}", plan.problem);
        };
        assert!(at.distance(point(200.0, 80.0)) < 25.0, "{at}");
        assert!(!tool.click(&mut world, end, NO_HELP, SPEED));
        assert_eq!(world.graph().live_segments().count(), 2);
    }

    #[test]
    fn a_flipped_long_arc_is_one_one_way_road_towards_the_first_click() {
        let mut world = World::new(Graph::new());
        let mut tool = RoadTool::default();
        let flipped = Options {
            assist: false,
            ..flipped(1)
        };
        let [first, second] = [point(100.0, 0.0), point(200.0, 0.0)];
        tool.click(&mut world, first, flipped, SPEED);
        assert!(tool.click(&mut world, second, flipped, SPEED));
        let before = world.graph().clone();
        // The plan runs the way of the traffic: from the pointer round to
        // where the piece before starts.
        let third = round_from_the_street(270.0, 40.0);
        let plan = planned(&tool, world.graph(), third, flipped);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.start().distance(third) < 1e-3);
        assert!(plan.curve.direction(0.0).distance(Vec2::Y) < 1e-4);
        assert!(plan.curve.direction(1.0).distance(-Vec2::X) < 1e-4);
        assert!(tool.click(&mut world, third, flipped, SPEED));

        let graph = world.graph();
        let arc = built_since(graph, &before);
        assert_eq!(arc.len(), 3);
        assert_round(graph, &arc, point(200.0, 40.0), 40.0);
        assert_smooth(graph, &arc);
        for segment in graph.live_segments() {
            assert_eq!(graph.segment(segment).lanes(), Lanes::one_way(1));
        }
        let [first, third] = [first, third].map(|at| node_at(graph, at));
        assert!(can_drive(graph, third, first));
        assert!(!can_drive(graph, first, third));
        // The tool carries on from the pointer, back the way the traffic
        // comes.
        let next = planned(&tool, graph, point(160.0, 20.0), flipped);
        assert_eq!(next.end, Anchor::Node(third));
        assert!(next.curve.direction(1.0).distance(Vec2::Y) < 1e-4);
    }

    #[test]
    fn a_long_arc_between_two_levels_climbs_in_the_piece_that_ends_at_the_pointer() {
        let (graph, _) = street();
        let world = World::new(graph);
        let before = world.graph().clone();
        let clicks = |radius: f32| {
            let end = round_from_the_street(270.0, radius);
            [(point(200.0, 0.0), 0), (end, 1)]
        };
        let (plan, built) = drawn_between_levels(&world, clicks(40.0), NO_HELP);
        assert_eq!(plan.levels, [0, 1]);
        let graph = built.graph();
        let arc = built_since(graph, &before);
        assert_eq!(levels_of(graph, &arc), [[0, 0], [0, 0], [0, 1]]);
        // The preview is as high as the road will be: flat, then a ramp.
        let heights = plan.heights();
        assert_eq!(heights.len(), plan.line.points().len());
        assert_eq!(heights[heights.len() / 2], 0.0);
        assert!((heights[heights.len() * 5 / 6] - 0.5).abs() < 0.05);
        assert_eq!(heights[heights.len() - 1], 1.0);

        // Drawn from its end, the piece at the pointer is the first of the
        // traffic, and still the one that climbs.
        let flipped = Options {
            assist: false,
            ..flipped(1)
        };
        let (plan, built) = drawn_between_levels(&world, clicks(40.0), flipped);
        assert_eq!(plan.levels, [1, 0]);
        let graph = built.graph();
        let arc = built_since(graph, &before);
        assert_eq!(levels_of(graph, &arc), [[1, 0], [0, 0], [0, 0]]);

        // The ramp has only that piece to climb in: 31 m of a tighter arc
        // is too steep, though the whole arc is 94 m.
        let mut tool = RoadTool::default();
        let mut world = World::new(before.clone());
        let [(from, _), (to, _)] = clicks(20.0);
        tool.click(&mut world, from, NO_HELP, SPEED);
        let up = Options {
            level: 1,
            ..NO_HELP
        };
        let steep = planned(&tool, world.graph(), to, up);
        let Some(Problem::Steep { at, length, .. }) = steep.problem else {
            panic!("{:?}", steep.problem);
        };
        assert!((length - 31.4).abs() < 0.5, "{length}");
        assert!(
            at.distance(round_from_the_street(225.0, 20.0)) < 1.0,
            "{at}"
        );
    }

    #[test]
    fn plans_that_cannot_be_built_say_why() {
        let (mut graph, segment) = street();
        let north = graph.add_node(100.0, -80.0);
        let south = graph.add_node(100.0, 80.0);
        graph.add_road(north, south, SPEED);

        let stub = free_plan(&graph, point(20.0, 50.0), point(20.5, 50.0), NO_HELP);
        is(&stub, |problem| matches!(problem, Problem::TooShort { .. }));
        assert_eq!(
            stub.problem.unwrap().to_string(),
            "Too short: 0.5 m. A road is at least 1 m long."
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

        // 5 m from the dead end at the end of the street is no trouble:
        // the junction takes what it can of the piece beyond it.
        let near_end = free_plan(&graph, point(195.0, -40.0), point(195.0, 40.0), NO_HELP);
        assert_eq!(near_end.problem, None);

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
    fn a_road_may_be_as_short_as_a_metre() {
        let (graph, _) = street();
        let one = free_plan(&graph, point(20.0, 50.0), point(21.0, 50.0), NO_HELP);
        assert_eq!(one.problem, None);
        let mut built = graph.clone();
        let (edit, _) = build(&mut built, &one, SPEED);
        let lane = built.edge(built.segment(edit.added_segments[0]).forward[0]);
        assert!((lane.lane_end() - lane.lane_start() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_short_road_links_the_end_of_a_road_to_a_roundabout() {
        let mut graph = crate::testing::crossroads([SPEED; 4]).graph;
        let ring = crate::roundabout::plan(&graph, Vec2::ZERO, 5.0);
        assert_eq!(ring.problem, None);
        crate::roundabout::build(&mut graph, &ring);
        // A street from the south-east stops 3 m short of the ring, between
        // two of the roads into it.
        let out = Vec2::ONE.normalize();
        let (near, far) = (out * (ring.radius + 3.0), out * (ring.radius + 80.0));
        let [near_node, far_node] = [near, far].map(|at| graph.add_node(at.x, at.y));
        graph.add_road(far_node, near_node, SPEED);
        let east = node_at(&graph, point(200.0, 0.0));

        // Zoomed in, the pointer reaches less far than the gap.
        let close = Options {
            reach: 1.0,
            ..NO_HELP
        };
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, near, close, SPEED);
        let Preview::Road(link) = tool.preview(world.graph(), out * ring.radius, close) else {
            panic!("the tool is not drawing");
        };
        assert_eq!(link.problem, None, "{}", link.summary());
        assert!((link.line.length() - 3.0).abs() < 0.1);
        assert!(tool.click(&mut world, out * ring.radius, close, SPEED));
        let graph = world.graph();
        assert!(can_drive(graph, far_node, east) && can_drive(graph, east, far_node));

        // Cars drive in by it and out by it, the junction taking most of it.
        let time = |edge| graph.free_flow_time(edge);
        let ways = [(far_node, east), (east, far_node)]
            .map(|(from, to)| shortest_route(graph, from, to, time).expect("a way"));
        for way in ways {
            world.spawn(way).expect("room to start");
        }
        for _ in 0..3000 {
            world.step();
        }
        assert_eq!(world.vehicle_count(), 0);
    }

    #[test]
    fn a_road_too_near_a_junction_says_how_much_room_it_needs_or_joins_the_junction() {
        // A street joins the street from the south at x = 100.
        let (mut graph, segment) = street();
        let (middle, south) = (graph.add_node(100.0, 0.0), graph.add_node(100.0, 80.0));
        cut_at(&mut graph, segment, middle);
        graph.add_road(middle, south, SPEED);
        let west = graph.nearest_segment(point(50.0, 0.0), 1.0).unwrap().0;

        // A road from the north onto the street `short` m short of it.
        let onto = |short: f32| {
            let x = 100.0 - short;
            let (from, to) = (point(x, -40.0), point(x, 0.0));
            let end = Anchor::Road {
                segment: west,
                along: x,
            };
            let curve = Bezier::straight(from, to);
            finish(
                &graph,
                curve,
                Anchor::Free(from),
                end,
                [0, 0],
                Lanes::two_way(1),
            )
        };
        // 5 m short is too near. Two junctions of streets that meet square
        // on take 5.5 m of the piece between them each, and leave 1 m.
        let clip = onto(5.0);
        is(&clip, |problem| {
            matches!(problem, Problem::ShortPiece { length, needs, .. }
                if (*length - 5.0).abs() < 0.1 && (*needs - 12.0).abs() < 0.1)
        });
        let clip = clip.problem.unwrap();
        assert!(clip.at().unwrap().distance(point(97.5, 0.0)) < 1e-3);
        assert_eq!(
            clip.to_string(),
            "Too close to a junction: 5 m. Join the junction or leave 12 m."
        );
        // 12 m short is far enough.
        assert_eq!(onto(12.0).problem, None);

        // Drawn there, it joins the junction instead.
        let joins = free_plan(&graph, point(95.0, -40.0), point(95.0, 0.0), NO_HELP);
        assert_eq!(joins.problem, None);
        assert_eq!(joins.end, Anchor::Node(middle));
    }

    #[test]
    fn wide_roads_keep_other_roads_off_them_and_need_more_room_between_junctions() {
        // A boulevard, three lanes each way, 400 m along the x axis.
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(400.0, 0.0));
        let curve = Bezier::straight(Vec2::ZERO, point(400.0, 0.0));
        graph.add_segment_with(west, east, curve, SPEED, Lanes::two_way(3));
        let boulevard = Options {
            lanes: Lanes::two_way(3),
            ..NO_HELP
        };

        // A street 12 m from its middle overlaps the boulevard; 16 m off,
        // it runs beside it.
        let on = free_plan(&graph, point(100.0, 12.0), point(300.0, 12.0), NO_HELP);
        is(&on, |problem| matches!(problem, Problem::Beside { .. }));
        let off = free_plan(&graph, point(100.0, 16.0), point(300.0, 16.0), NO_HELP);
        assert_eq!(off.problem, None);
        // Nor may a boulevard overlap a street.
        let (streets, _) = street();
        let wide = free_plan(&streets, point(20.0, 12.0), point(180.0, 12.0), boulevard);
        is(&wide, |problem| matches!(problem, Problem::Beside { .. }));
        let clear = free_plan(&streets, point(20.0, 16.0), point(180.0, 16.0), boulevard);
        assert_eq!(clear.problem, None);

        // Across the boulevard 15 m from where a street joins it leaves
        // too short a piece for two junctions that wide, though enough for
        // two of streets.
        let side_street = |graph: &mut Graph, x: f32| {
            let end = graph.add_node(x, 80.0);
            let road = graph.nearest_segment(point(x, 0.0), 1.0).unwrap().0;
            let middle = graph.add_node(x, 0.0);
            cut_at(graph, road, middle);
            graph.add_road(middle, end, SPEED);
        };
        side_street(&mut graph, 300.0);
        let clip = free_plan(&graph, point(285.0, -40.0), point(285.0, 40.0), NO_HELP);
        is(
            &clip,
            |problem| matches!(problem, Problem::ShortPiece { needs, .. } if (*needs - 26.0).abs() < 0.1),
        );
        let mut streets = streets;
        side_street(&mut streets, 150.0);
        let narrow = free_plan(&streets, point(135.0, -40.0), point(135.0, 40.0), NO_HELP);
        assert_eq!(narrow.problem, None);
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
        let mut tool = RoadTool::default();
        let one_way = Options {
            lanes: Lanes::one_way(1),
            ..HELP
        };

        // Drawn from south to north across the street.
        tool.click(&mut world, point(100.0, 80.0), one_way, SPEED);
        assert!(tool.click(&mut world, point(100.0, -80.0), one_way, SPEED));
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
                assert!(road.backward.is_empty(), "{road:?}");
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
        assert!(!tool.click(&mut world, point(50.5, 80.0), HELP, SPEED));
        assert!(tool.click(&mut world, point(120.0, 80.0), HELP, SPEED));
        // Still drawing: the next piece bends away from the end of the first.
        let Preview::Road(next) = tool.preview(world.graph(), point(160.0, 50.0), HELP) else {
            panic!("the tool stopped drawing");
        };
        assert!(next.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        assert!(!next.radius.is_infinite());
        // Joining the street finishes the road. The bend down to it is more
        // than a third of a circle, so it is two pieces.
        assert!(tool.click(&mut world, point(160.0, 1.0), HELP, SPEED));
        assert!(!tool.is_drawing());
        assert!(!world.graph().segment_is_live(segment));
        assert_eq!(world.graph().live_segments().count(), 5);

        // Draw again, then undo the piece: back at its start, in open ground.
        tool.click(&mut world, point(50.0, -80.0), HELP, SPEED);
        tool.click(&mut world, point(120.0, -80.0), HELP, SPEED);
        assert!(world.undo());
        tool.step_back(world.graph());
        let Preview::Road(again) = tool.preview(world.graph(), point(120.0, -70.0), HELP) else {
            panic!("the tool stopped drawing");
        };
        assert_eq!(again.start, Anchor::Free(point(50.0, -80.0)));
        assert_eq!(world.graph().live_segments().count(), 5);
    }

    #[test]
    fn guide_lines_carry_on_from_road_ends_and_the_end_sticks_to_them() {
        let (mut graph, _) = street();
        // Straight on past the east end of the street.
        let ahead = free_plan(&graph, point(260.0, 70.0), point(232.0, 4.0), HELP);
        assert_eq!(ahead.end, Anchor::Free(point(232.0, 0.0)));
        assert_eq!(ahead.guides, vec![(point(200.0, 0.0), point(232.0, 0.0))]);
        // At a right angle to it, through the west end.
        let across = free_plan(&graph, point(-80.0, 60.0), point(3.0, 70.0), HELP);
        assert!(across.end.is_free());
        assert!(across.curve.end().distance(point(0.0, 70.0)) < 1e-3);
        assert_eq!(across.guides.len(), 1);
        // Without help, nothing sticks.
        let alone = free_plan(&graph, point(260.0, 70.0), point(232.0, 4.0), NO_HELP);
        assert_eq!(alone.end, Anchor::Free(point(232.0, 4.0)));
        assert!(alone.guides.is_empty());

        // A lane north of the street's east end, that ends 100 m short of
        // its line: where the two lines cross, the end sticks to both.
        let (near, far) = (graph.add_node(300.0, -100.0), graph.add_node(300.0, -250.0));
        graph.add_road(near, far, SPEED);
        let corner = free_plan(&graph, point(250.0, 80.0), point(296.0, 4.0), HELP);
        assert_eq!(corner.end, Anchor::Free(point(300.0, 0.0)));
        assert_eq!(corner.guides.len(), 2, "{:?}", corner.guides);
        // Carrying the street straight on stops where the lane's line
        // crosses it.
        let east = Anchor::Node(NodeId(1));
        let on = plan(&graph, east, Some(Vec2::X), point(297.0, 3.0), HELP);
        assert!(on.curve.end().distance(point(300.0, 0.0)) < 1e-3);
        assert!(on.radius.is_infinite());
        assert_eq!(on.problem, None);
    }

    #[test]
    fn a_grid_and_a_parallel_road_of_wide_roads_need_room_for_their_width() {
        // Blocks 20 m across are room enough for streets, not for
        // boulevards three lanes each way.
        let graph = Graph::new();
        let layout = grid(&graph, point(0.0, 0.0), point(60.0, 40.0), 20.0, HELP);
        let boulevards = Lanes::two_way(3);
        assert_eq!(
            plan_layout(&graph, &layout.pieces, Lanes::default()).problem(),
            None
        );
        assert!(
            plan_layout(&graph, &layout.pieces, boulevards)
                .problem()
                .is_some()
        );
        // Blocks 40 m across are.
        let layout = grid(&graph, point(0.0, 0.0), point(120.0, 80.0), 40.0, HELP);
        assert_eq!(
            plan_layout(&graph, &layout.pieces, boulevards).problem(),
            None
        );

        // A boulevard 12 m beside a street runs on it; one 30 m off does not.
        let (graph, _) = street();
        let near = parallel(&graph, point(100.0, 5.0), 12.0).unwrap();
        assert_eq!(
            plan_layout(&graph, &near.pieces, Lanes::default()).problem(),
            None
        );
        assert!(
            plan_layout(&graph, &near.pieces, boulevards)
                .problem()
                .is_some()
        );
        let far = parallel(&graph, point(100.0, 5.0), 30.0).unwrap();
        assert_eq!(plan_layout(&graph, &far.pieces, boulevards).problem(), None);
    }

    #[test]
    fn grid_is_laid_out_in_whole_blocks_and_undone_in_one_step() {
        let mut world = World::new(Graph::new());
        let layout = grid(
            world.graph(),
            point(0.0, 0.0),
            point(130.0, 85.0),
            40.0,
            HELP,
        );
        assert_eq!(layout.blocks, (3, 2));
        assert_eq!(layout.size, (40.0, 40.0));
        // Four lines one way and three the other, every other one drawn the
        // other way round, for one-way streets.
        assert_eq!(layout.pieces.len(), 7);
        let way = |piece: &Bezier| (piece.end() - piece.start()).normalize();
        assert!(way(&layout.pieces[0]).distance(Vec2::Y) < 1e-3);
        assert!(way(&layout.pieces[1]).distance(-Vec2::Y) < 1e-3);
        let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
        assert_eq!(planned.problem(), None);
        assert_eq!(planned.summary(), "680 m of road");

        world.edit(|graph| {
            (
                build_layout(graph, &layout.pieces, SPEED, Lanes::default()),
                (),
            )
        });
        let graph = world.graph();
        assert_eq!(graph.live_nodes().count(), 12);
        assert_eq!(graph.live_segments().count(), 17);
        let crossroads = graph
            .live_nodes()
            .filter(|&node| graph.segments_at(node).len() == 4)
            .count();
        assert_eq!(crossroads, 2);
        assert!(world.undo());
        assert_eq!(world.graph().live_segments().count(), 0);
        assert!(!world.can_undo());
        assert!(world.redo());
        assert_eq!(world.graph().live_segments().count(), 17);

        // Dragged up and to the left, the grid goes that way.
        let back = grid(
            &Graph::new(),
            point(0.0, 0.0),
            point(-50.0, -100.0),
            40.0,
            HELP,
        );
        assert_eq!(back.blocks, (1, 3));
        assert!(back.pieces.iter().all(|piece| {
            [piece.start(), piece.end()]
                .iter()
                .all(|end| end.x <= 0.0 && end.y <= 0.0)
        }));
    }

    #[test]
    fn grid_lines_up_with_the_road_it_starts_on_and_joins_it() {
        let (graph, segment) = street();
        let mut world = World::new(graph);
        // From a place on the street, with the far corner off it.
        let layout = grid(
            world.graph(),
            point(40.0, 2.0),
            point(121.0, 79.0),
            40.0,
            HELP,
        );
        assert!(layout.corner.distance(point(40.0, 0.0)) < 1e-3);
        assert_eq!(layout.blocks, (2, 2));
        // The side along the street is the street already: three lines down
        // from it and two along.
        assert_eq!(layout.pieces.len(), 5);
        let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
        assert_eq!(planned.problem(), None);
        world.edit(|graph| {
            (
                build_layout(graph, &layout.pieces, SPEED, Lanes::default()),
                (),
            )
        });
        let graph = world.graph();
        assert!(!graph.segment_is_live(segment));
        // The street in four pieces, three lines of two and two lines of two.
        assert_eq!(graph.live_segments().count(), 14);
        let on_street = graph
            .live_nodes()
            .filter(|&node| {
                graph.node(node).pos.y.abs() < 1e-3 && graph.segments_at(node).len() == 3
            })
            .count();
        assert_eq!(on_street, 3);
        assert!(world.undo());
        assert!(world.graph().segment_is_live(segment));
        assert_eq!(world.graph().live_segments().count(), 1);

        // On a slanted street the grid turns with it.
        let mut slanted = Graph::new();
        let (a, b) = (slanted.add_node(0.0, 0.0), slanted.add_node(200.0, 200.0));
        slanted.add_road(a, b, SPEED);
        let turned = grid(&slanted, point(70.0, 71.0), point(70.0, 160.0), 40.0, HELP);
        assert!(!turned.pieces.is_empty());
        for piece in &turned.pieces {
            let direction = (piece.end() - piece.start()).normalize();
            assert!(
                (direction.x.abs() - direction.y.abs()).abs() < 1e-3,
                "{direction}"
            );
        }
        assert_eq!(
            plan_layout(&slanted, &turned.pieces, Lanes::default()).problem(),
            None
        );
    }

    #[test]
    fn grid_dragged_to_a_road_fits_its_blocks_to_it_and_joins_it() {
        let (mut graph, _) = street();
        // A lane south from 20 m below the street, 110 m along from where
        // the grid starts.
        let (north, south) = (graph.add_node(150.0, 20.0), graph.add_node(150.0, 150.0));
        graph.add_road(north, south, SPEED);
        let layout = grid(&graph, point(40.0, 1.0), point(149.0, 70.0), 50.0, HELP);
        assert_eq!(layout.blocks, (2, 1));
        assert!((layout.size.0 - 55.0).abs() < 1e-3, "{:?}", layout.size);
        let planned = plan_layout(&graph, &layout.pieces, Lanes::default());
        assert_eq!(planned.problem(), None, "{}", planned.summary());
        // The far line along the grid meets the lane square on.
        let far = planned
            .plans
            .iter()
            .find(|plan| plan.curve.start().distance(point(150.0, 70.0)) < 1e-3)
            .expect("a line from the lane");
        assert!(matches!(far.start, Anchor::Road { .. }), "{:?}", far.start);
        assert_eq!(far.leaves_at.map(f32::round), Some(90.0));
        // The line down the lane is only the bit from the street to it.
        let link = planned
            .plans
            .iter()
            .find(|plan| plan.end == Anchor::Node(north))
            .expect("a street up to the end of the lane");
        assert!((link.line.length() - 20.0).abs() < 1e-3);
    }

    #[test]
    fn grid_that_cannot_be_built_says_why_and_builds_nothing() {
        let (graph, _) = street();
        let mut world = World::new(graph);
        // Started 3 m off the street with the pointer free: a line of the
        // grid runs right beside it.
        let tight = Options {
            reach: 1.0,
            ..NO_HELP
        };
        let layout = grid(
            world.graph(),
            point(40.0, -3.0),
            point(120.0, 75.0),
            40.0,
            tight,
        );
        let planned = plan_layout(world.graph(), &layout.pieces, Lanes::default());
        assert!(planned.problem().is_some());
        assert!(planned.problem().unwrap().at().is_some());
        assert!(
            planned.summary().starts_with("Too"),
            "{}",
            planned.summary()
        );
        let edit = world.edit(|graph| {
            let edit = build_layout(graph, &layout.pieces, SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        assert!(edit.is_empty());
        assert_eq!(world.graph().live_segments().count(), 1);
        assert!(!world.can_undo());

        // Over the river.
        let mut country = Graph::new();
        country.set_terrain(crate::terrain::demo());
        let wet = grid(
            &country,
            point(-260.0, 400.0),
            point(-20.0, 540.0),
            40.0,
            HELP,
        );
        let planned = plan_layout(&country, &wet.pieces, Lanes::default());
        assert!(planned.problem().is_some(), "{}", planned.summary());
    }

    #[test]
    fn parallel_road_keeps_its_distance_on_the_side_of_the_pointer() {
        let (graph, segment) = street();
        let below = parallel(&graph, point(100.0, 25.0), 40.0).unwrap();
        assert_eq!(below.road, vec![segment]);
        let [piece] = below.pieces[..] else {
            panic!("one piece, not {:?}", below.pieces);
        };
        assert!(piece.start().distance(point(0.0, 40.0)) < 1e-3);
        assert!(piece.end().distance(point(200.0, 40.0)) < 1e-3);
        // On the other side it runs the other way, like the lane beside it.
        let above = parallel(&graph, point(100.0, -25.0), 40.0).unwrap();
        assert!(above.pieces[0].start().distance(point(200.0, -40.0)) < 1e-3);
        assert!(above.pieces[0].end().distance(point(0.0, -40.0)) < 1e-3);
        // Nothing near enough to follow.
        assert!(parallel(&graph, point(100.0, 300.0), 40.0).is_none());

        let mut world = World::new(graph);
        world.edit(|graph| {
            (
                build_layout(graph, &below.pieces, SPEED, Lanes::default()),
                (),
            )
        });
        assert_eq!(world.graph().live_segments().count(), 2);
        assert!(world.graph().segment_is_live(segment));
    }

    #[test]
    fn parallel_road_follows_a_bend() {
        // A quarter circle of 100 m round (0, 100).
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 100.0));
        let curve = Bezier::arc_to(point(0.0, 0.0), Vec2::X, point(100.0, 100.0));
        graph.add_segment(a, b, curve, SPEED, true);
        let middle = point(0.0, 100.0);
        for (pointer, radius) in [(point(90.0, 20.0), 140.0), (point(50.0, 70.0), 60.0)] {
            let offset = parallel(&graph, pointer, 40.0).unwrap();
            let planned = plan_layout(&graph, &offset.pieces, Lanes::default());
            assert_eq!(planned.problem(), None);
            for plan in &planned.plans {
                for &on in plan.line.points() {
                    let off = (on.distance(middle) - radius).abs();
                    assert!(off < 0.5, "{on} is {off} m off a radius of {radius}");
                }
            }
        }
        // Too far inside the bend for a road to turn.
        let tight = parallel(&graph, point(30.0, 85.0), 96.0).unwrap();
        assert!(
            plan_layout(&graph, &tight.pieces, Lanes::default())
                .problem()
                .is_some()
        );

        // With a straight street before the bend, a road too far inside
        // the bend follows the street only, up to where the bend starts.
        let (west, street) = (graph.add_node(-200.0, 0.0), graph.segments_at(a)[0]);
        let (lane, _) = graph.add_road(west, a, SPEED);
        let before = graph.edge(lane).segment;
        let short = parallel(&graph, point(-100.0, 60.0), 120.0).unwrap();
        assert_eq!(short.road, vec![before]);
        assert!(short.pieces[0].end().distance(point(0.0, 120.0)) < 1e-3);
        assert_eq!(
            plan_layout(&graph, &short.pieces, Lanes::default()).problem(),
            None
        );
        // Outside the bend it goes all the way round.
        let round = parallel(&graph, point(-100.0, -60.0), 120.0).unwrap();
        assert_eq!(round.road, vec![before, street]);
    }

    #[test]
    fn parallel_road_carries_on_through_a_bend_and_meets_the_street_across() {
        // A main street in two pieces, with a kink of 10 degrees in the
        // middle, and a street across its east end.
        let mut graph = Graph::new();
        let west = graph.add_node(0.0, 0.0);
        let kink = graph.add_node(100.0, 0.0);
        let east = graph.add_node(200.0, 17.6);
        graph.add_road(west, kink, SPEED);
        graph.add_road(kink, east, SPEED);
        let (north, south) = (graph.add_node(200.0, -100.0), graph.add_node(200.0, 120.0));
        graph.add_road(north, east, SPEED);
        graph.add_road(east, south, SPEED);

        let offset = parallel(&graph, point(50.0, -30.0), 40.0).unwrap();
        assert_eq!(offset.road.len(), 2);
        assert_eq!(offset.pieces.len(), 2);
        assert!(offset.pieces[0].end().distance(offset.pieces[1].start()) < 1e-3);
        let planned = plan_layout(&graph, &offset.pieces, Lanes::default());
        assert_eq!(planned.problem(), None, "{}", planned.summary());
        // On the left of the street, it runs from the street across, and
        // starts on it where that is.
        let first = &planned.plans[0];
        assert!(
            matches!(first.start, Anchor::Road { .. }),
            "{:?}",
            first.start
        );
        assert!((first.curve.start().x - 200.0).abs() < 1e-3);

        let mut world = World::new(graph);
        world.edit(|graph| {
            (
                build_layout(graph, &offset.pieces, SPEED, Lanes::default()),
                (),
            )
        });
        let graph = world.graph();
        let tee = graph
            .live_nodes()
            .find(|&node| {
                let at = graph.node(node).pos;
                (at.x - 200.0).abs() < 1e-3 && at.y < 0.0 && at.y > -50.0
            })
            .expect("a junction on the street across");
        assert_eq!(graph.segments_at(tee).len(), 3);
    }

    /// A world with a stream of vehicles driving east along the street,
    /// spread over the first 150 m or so of it.
    fn busy_street() -> World {
        let (graph, segment) = street();
        let route = vec![graph.segment(segment).forward[0]];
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

    fn one_way(lanes: u8) -> Options {
        Options {
            lanes: Lanes::one_way(lanes),
            ..HELP
        }
    }

    /// A one-way road whose slip roads get no lane beside them.
    fn bare(lanes: u8) -> Options {
        Options {
            slip_lane: false,
            ..one_way(lanes)
        }
    }

    /// The lanes of the one road between two places, from the kerb out.
    fn lanes_between(graph: &Graph, from: Vec2, to: Vec2) -> Vec<EdgeId> {
        let road = graph.segment(road_between(graph, from, to));
        road.way(road.from == node_at(graph, from)).to_vec()
    }

    #[test]
    fn roads_drawn_from_the_end_of_a_wide_one_way_road_split_it_lane_by_lane() {
        // Three lanes east, ending 200 m along.
        let mut graph = Graph::new();
        let (start, fork) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
        let curve = Bezier::straight(Vec2::ZERO, point(200.0, 0.0));
        graph.add_segment_with(start, fork, curve, SPEED, Lanes::one_way(3));
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        let at_fork = point(201.0, 1.0);

        // Two lanes carry on, bearing left.
        tool.click(&mut world, at_fork, one_way(2), SPEED);
        assert!(tool.click(&mut world, point(400.0, -40.0), one_way(2), SPEED));
        tool.stop();
        // One lane bears right from the same end: a split, previewed lane by
        // lane before it is built.
        tool.click(&mut world, at_fork, one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(400.0, 40.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        let to_new = plan.links.iter().filter(|(_, new)| *new).count();
        assert_eq!((plan.links.len(), to_new), (3, 1));
        assert!(tool.click(&mut world, point(400.0, 40.0), one_way(1), SPEED));

        let graph = world.graph();
        let three = lanes_between(graph, point(0.0, 0.0), point(200.0, 0.0));
        let two = lanes_between(graph, point(200.0, 0.0), point(400.0, -40.0));
        let one = lanes_between(graph, point(200.0, 0.0), point(400.0, 40.0));
        assert_eq!(exits(graph, three[0]), one);
        assert_eq!(exits(graph, three[1]), [two[0]]);
        assert_eq!(exits(graph, three[2]), [two[1]]);

        // A two-way road cannot leave that close to the others.
        let mut tool = RoadTool::default();
        tool.click(&mut world, at_fork, HELP, SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(400.0, 20.0), HELP) else {
            panic!("not drawing");
        };
        is(&plan, |problem| {
            matches!(problem, Problem::TooShallow { .. })
        });
    }

    #[test]
    fn a_branch_that_never_comes_apart_from_the_other_cannot_be_built() {
        let mut graph = Graph::new();
        let [start, fork, end] =
            [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        let along = |a: NodeId, b: NodeId, graph: &Graph| {
            Bezier::straight(graph.node(a).pos, graph.node(b).pos)
        };
        let trunk = along(start, fork, &graph);
        graph.add_segment_with(start, fork, trunk, SPEED, Lanes::one_way(3));
        let branch = along(fork, end, &graph);
        graph.add_segment_with(fork, end, branch, SPEED, Lanes::one_way(2));
        let straight_on = Options {
            straight: true,
            assist: false,
            // Short of the branch's kerb, so as not to join it.
            reach: 1.0,
            ..one_way(1)
        };
        let plan = plan(
            &graph,
            Anchor::Node(fork),
            None,
            point(300.0, 6.0),
            straight_on,
        );
        is(&plan, |problem| matches!(problem, Problem::Beside { .. }));
    }

    #[test]
    fn an_on_ramp_drawn_onto_the_start_of_a_wide_road_joins_it_lane_by_lane() {
        // Two lanes east into a junction, and three on from there.
        let mut graph = Graph::new();
        let [start, join, end] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        for (a, b, lanes) in [(start, join, 2), (join, end, 3)] {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, SPEED, Lanes::one_way(lanes));
        }
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();

        // From the south-west onto the junction: the ramp curves round to
        // run into the wide road.
        tool.click(&mut world, point(-200.0, 60.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(1.0, 1.0), one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.end, Anchor::Node(join));
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert_eq!(plan.links.iter().filter(|(_, new)| *new).count(), 1);
        assert!(tool.click(&mut world, point(1.0, 1.0), one_way(1), SPEED));

        let graph = world.graph();
        let main = lanes_between(graph, point(-200.0, 0.0), point(0.0, 0.0));
        let ramp = lanes_between(graph, point(-200.0, 60.0), point(0.0, 0.0));
        let wide = lanes_between(graph, point(0.0, 0.0), point(200.0, 0.0));
        assert_eq!(exits(graph, ramp[0]), [wide[0]]);
        assert_eq!(exits(graph, main[0]), [wide[1]]);
        assert_eq!(exits(graph, main[1]), [wide[2]]);
    }

    /// A road with `lanes` 600 m along the x axis, at 14 m/s (50 km/h), in a
    /// world.
    fn long_road(lanes: Lanes) -> World {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(-300.0, 0.0), graph.add_node(300.0, 0.0));
        straight(&mut graph, west, east, lanes);
        World::new(graph)
    }

    /// The live road between two places, either way round.
    fn road_between(graph: &Graph, a: Vec2, b: Vec2) -> SegmentId {
        let (a, b) = (node_at(graph, a), node_at(graph, b));
        graph
            .live_segments()
            .find(|&segment| {
                let road = graph.segment(segment);
                (road.from, road.to) == (a, b) || (road.from, road.to) == (b, a)
            })
            .expect("a road is there")
    }

    #[test]
    fn a_one_way_road_drawn_off_the_side_of_a_road_leaves_it_by_a_new_lane() {
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = RoadTool::default();
        // From the middle of the road, out to the right of the traffic east.
        tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(120.0, 50.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        // It leaves along the road, and the preview shows the lanes into it.
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        assert_eq!(plan.slips.len(), 1);
        assert!(plan.links.iter().any(|(_, new)| *new));
        // The chips say its length, how it bends and that it is a slip
        // road, and no more.
        assert_eq!(
            plan.summary(),
            "133 m · Radius 169 m, 45° · Slip road off, adds a lane"
        );
        assert!(tool.click(&mut world, point(120.0, 50.0), one_way(1), SPEED));

        // The road gains a lane on the right before it, long enough to slow
        // down in from its speed.
        let graph = world.graph();
        let start = plan.slips[0].lane_end(world.graph()).unwrap().x;
        let lane_from = point(start, 0.0);
        let wide = graph.segment(road_between(graph, lane_from, point(0.0, 0.0)));
        assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
        assert!((30.0..=60.0).contains(&-start), "{start}");
        let on = graph.segment(road_between(graph, point(0.0, 0.0), point(300.0, 0.0)));
        assert_eq!(on.lanes(), Lanes::two_way(2));
        let slip = lanes_between(graph, point(0.0, 0.0), point(120.0, 50.0));
        assert_eq!(exits(graph, wide.forward[0]), slip);
        assert_eq!(exits(graph, wide.forward[1]), [on.forward[0]]);
        // The traffic the other way cannot turn back into it.
        for &lane in &on.backward {
            assert!(!exits(graph, lane).contains(&slip[0]));
        }
        assert!(can_drive(
            graph,
            node_at(graph, point(-300.0, 0.0)),
            node_at(graph, point(120.0, 50.0))
        ));

        // One step of undo takes it all away.
        world.undo();
        assert_eq!(world.graph().live_segments().count(), 1);
    }

    #[test]
    fn a_one_way_road_drawn_onto_the_side_of_a_road_joins_it_by_a_lane_that_ends() {
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = RoadTool::default();
        // From the south-west onto the road, joining the traffic east.
        tool.click(&mut world, point(-120.0, 50.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(0.0, 1.0), one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert_eq!(plan.slips.len(), 1);
        assert_eq!(
            plan.summary(),
            "133 m · Radius 169 m, 45° · Slip road on, adds a lane"
        );
        assert!(tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED));

        // The road gains a lane on the right after it, to speed up in, and the
        // lane ends: drivers in it move over before then.
        let graph = world.graph();
        let end = plan.slips[0].lane_end(world.graph()).unwrap().x;
        let wide = graph.segment(road_between(graph, point(0.0, 0.0), point(end, 0.0)));
        assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
        let on = graph.segment(road_between(graph, point(end, 0.0), point(300.0, 0.0)));
        let slip = lanes_between(graph, point(-120.0, 50.0), point(0.0, 0.0));
        assert_eq!(exits(graph, slip[0]), [wide.forward[0]]);
        assert!(exits(graph, wide.forward[0]).is_empty());
        assert_eq!(exits(graph, wide.forward[1]), [on.forward[0]]);
    }

    #[test]
    fn a_slip_road_drawn_to_the_kerb_of_the_widest_road_joins_it_by_a_fourth_lane() {
        let mut world = long_road(Lanes::two_way(3));
        let mut tool = RoadTool::default();
        // From the south-west to the south kerb of the road, which is 10.5 m
        // from its middle.
        let kerb = point(0.0, 3.0 * LANE_WIDTH - 0.5);
        tool.click(&mut world, point(-120.0, 50.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), kerb, one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.slips.len(), 1);
        // The preview shows the way onto the road it joins, and not the
        // lanes beside it going straight on.
        assert!(!plan.links.is_empty());
        assert!(plan.links.iter().all(|&(_, new)| new));
        assert!(tool.click(&mut world, kerb, one_way(1), SPEED));
        let graph = world.graph();
        let end = plan.slips[0].lane_end(world.graph()).unwrap().x;
        let wide = graph.segment(road_between(graph, point(0.0, 0.0), point(end, 0.0)));
        assert_eq!(wide.lanes(), Lanes::two_way(3).with_lane_by_kerb(true));
    }

    #[test]
    fn slip_roads_on_both_sides_of_a_road_at_one_place_both_get_their_lane() {
        // As at a diamond interchange: an on-ramp joins the south side, and
        // an off-ramp leaves the north side where the on-ramp joined.
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = RoadTool::default();
        let kerb = 2.0 * LANE_WIDTH + 1.0;
        tool.click(&mut world, point(-100.0, 40.0), one_way(1), SPEED);
        assert!(tool.click(&mut world, point(0.0, kerb), one_way(1), SPEED));
        tool.stop();

        tool.click(&mut world, point(0.0, -kerb), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(-100.0, -40.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.slips.len(), 1, "{}", plan.summary());
        assert!(tool.click(&mut world, point(-100.0, -40.0), one_way(1), SPEED));
        // Where the two lanes overlap, the road has an extra lane each way.
        let graph = world.graph();
        let both = Lanes::two_way(3);
        assert!(
            graph
                .live_segments()
                .any(|segment| graph.segment(segment).lanes() == both)
        );
    }

    #[test]
    fn a_cloverleaf_is_built_click_by_click_with_a_slip_road_at_each_end_of_each_loop() {
        // A highway of two one-way roads east and west on the ground, under
        // two one-way roads north and south on bridges.
        let mut world = World::new(Graph::new());
        let mut tool = RoadTool::default();
        let mut draw = |world: &mut World, lanes: u8, points: &[(f32, f32, i8)]| {
            let mut slips = Vec::new();
            for &(x, y, level) in points {
                let options = Options {
                    level,
                    ..one_way(lanes)
                };
                if let Preview::Road(plan) = tool.preview(world.graph(), point(x, y), options) {
                    assert_eq!(plan.problem, None, "at {x}, {y}: {}", plan.summary());
                    slips.extend(plan.slips.iter().map(|slip| slip.leaving));
                }
                tool.click(world, point(x, y), options, 70.0 / 3.6);
            }
            tool.stop();
            slips
        };
        draw(&mut world, 2, &[(-400.0, 12.0, 0), (400.0, 12.0, 0)]);
        draw(&mut world, 2, &[(400.0, -12.0, 0), (-400.0, -12.0, 0)]);
        let south = [
            (-12.0, -400.0, 0),
            (-12.0, -170.0, 1),
            (-12.0, 170.0, 1),
            (-12.0, 400.0, 0),
        ];
        draw(&mut world, 2, &south);
        let north = south.map(|(x, y, level)| (-x, -y, level));
        draw(&mut world, 2, &north);
        // Each loop turns right three times, from one road to the one it
        // crosses, climbing or dropping a level on the way.
        let kerb = 12.0 + LANE_WIDTH + 1.0;
        let loops = [
            [
                (60.0, kerb, 0),
                (105.0, 60.0, 0),
                (60.0, 105.0, 1),
                (kerb, 60.0, 1),
            ],
            [
                (-60.0, -kerb, 0),
                (-105.0, -60.0, 0),
                (-60.0, -105.0, 1),
                (-kerb, -60.0, 1),
            ],
            [
                (-kerb, 60.0, 1),
                (-60.0, 105.0, 1),
                (-105.0, 60.0, 0),
                (-60.0, kerb, 0),
            ],
            [
                (kerb, -60.0, 1),
                (60.0, -105.0, 1),
                (105.0, -60.0, 0),
                (60.0, -kerb, 0),
            ],
        ];
        for points in loops {
            assert_eq!(draw(&mut world, 1, &points), [true, false], "{points:?}");
        }
    }

    #[test]
    fn a_one_way_road_brought_round_to_the_side_of_another_road_joins_it_as_a_round_loop() {
        // Two roads that cross at the origin. The loop leaves the south
        // side of the one that runs east, 100 m past the crossing, turns
        // right three times, and joins the east side of the one that runs
        // north, 100 m before the crossing.
        let (graph, _) = wide_crossroads(300.0);
        let world = World::new(graph);
        let kerb = 2.0 * LANE_WIDTH + 1.0;
        let (off, on) = (point(100.0, kerb), point(kerb, 103.0));
        let is_loop = |plan: &Plan, graph: &Graph| {
            assert_eq!(plan.problem, None, "{}", plan.summary());
            let slips = slips_of(plan);
            assert_eq!(slips, [true, false]);
            assert_eq!(pieces(graph, plan), 3);
            // The end slid along the road to where the arc runs into it.
            assert!((plan.radius - 100.0).abs() < 0.1, "radius {}", plan.radius);
            assert!(plan.curve.start().distance(point(100.0, 0.0)) < 0.1);
            assert!(plan.curve.end().distance(point(0.0, 100.0)) < 0.1);
            assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
            let arrives = plan.curve.direction(1.0).angle_to(Vec2::NEG_Y);
            assert!(arrives.to_degrees().abs() < 1.0, "{}", arrives.to_degrees());
        };
        let (plan, built) = drawn(&world, off, on, one_way(1));
        is_loop(&plan, world.graph());
        let graph = built.graph();
        let arc: Vec<SegmentId> = graph
            .live_segments()
            .filter(|&road| graph.segment(road).lanes() == Lanes::one_way(1))
            .collect();
        assert_eq!(arc.len(), 3);
        assert_round(graph, &arc, point(100.0, 100.0), 100.0);
        assert_smooth(graph, &arc);
        // Traffic drives onto it from the one road, and off it onto the other.
        let [west, north] = [point(-300.0, 0.0), point(0.0, -300.0)].map(|at| node_at(graph, at));
        let half_way = node_at(graph, point(200.0, 100.0));
        assert!(can_drive(graph, west, half_way));
        assert!(can_drive(graph, half_way, north));

        // Drawn from its end, from the road it joins round to the road it
        // leaves, it is the same loop.
        let (off, on) = (point(97.0, kerb), point(kerb, 100.0));
        let (plan, _) = drawn(&world, on, off, flipped(1));
        is_loop(&plan, world.graph());

        // With no help, or too far along the road for an arc to run into
        // it there, the road is as it was: straight, and no slip road.
        let mut tool = RoadTool::default();
        let mut world = World::new(world.graph().clone());
        tool.click(&mut world, point(100.0, kerb), one_way(1), SPEED);
        let far = planned(&tool, world.graph(), point(kerb, 140.0), one_way(1));
        assert!(far.radius.is_infinite());
        assert!(far.slips.is_empty());
        let no_help = Options {
            assist: false,
            ..one_way(1)
        };
        let plain = planned(&tool, world.graph(), point(kerb, 103.0), no_help);
        assert!(plain.radius.is_infinite());
        assert!(plain.slips.is_empty());
    }

    #[test]
    fn a_one_way_road_straight_across_between_two_roads_side_by_side_stays_straight() {
        // Two roads 60 m apart with their traffic the other way round. A
        // half circle would leave the one along its traffic and run into
        // the other along its traffic, but straight across is the road
        // that a player who points straight across wants.
        for lanes in [Lanes::two_way(1), Lanes::one_way(2)] {
            let mut graph = Graph::new();
            for (from, to, y) in [(-300.0, 300.0, 0.0), (300.0, -300.0, 60.0)] {
                let (from, to) = (graph.add_node(from, y), graph.add_node(to, y));
                straight(&mut graph, from, to, lanes);
            }
            let world = World::new(graph);
            let kerb = LANE_WIDTH + 1.0;
            for across in [-3.0, 0.0, 3.0] {
                let (from, to) = (point(0.0, kerb), point(across, 60.0 - kerb));
                let (plan, _) = drawn(&world, from, to, one_way(1));
                let case = format!("{lanes:?}, {across} m off square: {}", plan.summary());
                assert!(plan.radius.is_infinite(), "{case}");
                assert!(plan.slips.is_empty(), "{case}");
            }
        }
    }

    /// The tool's options with `radius` held.
    fn held(radius: f32, options: Options) -> Options {
        Options {
            hold: Some(radius),
            ..options
        }
    }

    /// For each slip road of `plan`, whether it leaves the road it is on.
    fn slips_of(plan: &Plan) -> Vec<bool> {
        plan.slips.iter().map(|slip| slip.leaving).collect()
    }

    /// The arc of a circle that `plan` is.
    fn arc_of(plan: &Plan) -> Arc {
        match plan.curve {
            Shape::Arc(arc) => arc,
            Shape::Curve(_) => panic!("no arc: {}", plan.summary()),
        }
    }

    /// Asserts that `plan` is an arc round `centre` with `radius`, to
    /// within a few centimetres.
    fn assert_on_circle(plan: &Plan, centre: Vec2, radius: f32) {
        let arc = arc_of(plan);
        assert!((arc.radius - radius).abs() < 0.03, "radius {}", arc.radius);
        assert!(arc.centre().distance(centre) < 0.03, "{}", arc.centre());
    }

    #[test]
    fn the_summary_of_a_road_that_bends_names_its_radius_and_that_of_an_arc_its_turn() {
        let (mut graph, _) = street();
        let arc = |degrees: f32, radius: f32| {
            let to = round_from_the_street(degrees, radius);
            from_the_street(&graph, to, NO_HELP).summary()
        };
        assert_eq!(arc(90.0, 60.0), "94 m · Radius 60 m, 90°");
        assert_eq!(arc(270.0, 40.0), "188 m · Radius 40 m, 270°");
        // A straight road says its length, as before.
        assert_eq!(
            from_the_street(&graph, point(300.0, 0.0), HELP).summary(),
            "100 m"
        );
        // What is wrong with a road is all that it says.
        let tight = from_the_street(&graph, point(200.5, 0.0), NO_HELP);
        assert_eq!(
            tight.summary(),
            tight.problem.expect("a problem").to_string()
        );

        // A bend that is no arc says its radius, and no turn: an S-bend into
        // the end of a street that faces this one, off to the side.
        let (near, far) = (graph.add_node(300.0, 40.0), graph.add_node(400.0, 40.0));
        graph.add_road(near, far, SPEED);
        let joined = from_the_street(&graph, point(301.0, 41.0), HELP);
        let (length, radius) = (joined.line.length(), joined.radius);
        assert!(radius.is_finite());
        assert_eq!(
            joined.summary(),
            format!("{length:.0} m · Radius {radius:.0} m")
        );
    }

    #[test]
    fn with_help_an_arc_that_carries_on_from_a_bend_sticks_to_the_circle_of_that_bend() {
        // A quarter circle of 60 m to the right from the end of the street,
        // round (200, 60). The next piece carries on from (260, 60), south.
        let (graph, _) = street();
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
        let bend = round_from_the_street(90.0, 60.0);
        assert!(tool.click(&mut world, bend, NO_HELP, SPEED));
        let centre = point(200.0, 60.0);
        let graph = world.graph();

        // A little off the circle, half way round it: on the circle, at
        // the place nearest the pointer.
        for pointer in [point(203.0, 122.0), point(198.0, 118.0)] {
            let plan = planned(&tool, graph, pointer, HELP);
            assert_eq!(plan.problem, None, "{}", plan.summary());
            assert_on_circle(&plan, centre, 60.0);
            let nearest = centre + (pointer - centre).normalize() * 60.0;
            assert!(plan.curve.end().distance(nearest) < 0.01);
            assert_eq!(plan.end, Anchor::Free(plan.curve.end()));
            assert!(plan.curve.direction(0.0).distance(Vec2::Y) < 1e-4);
        }
        // Far off the circle, the arc goes through the pointer.
        for pointer in [point(190.0, 150.0), point(210.0, 100.0)] {
            let plan = planned(&tool, graph, pointer, HELP);
            assert!(plan.curve.end().distance(pointer) < 1e-3);
            assert!((plan.radius - 60.0).abs() > 5.0, "radius {}", plan.radius);
        }
        // So it does with no help, and a straight road is straight.
        let pointer = point(203.0, 122.0);
        let plain = planned(&tool, graph, pointer, NO_HELP);
        assert!(plain.curve.end().distance(pointer) < 1e-3);
        assert!((plain.radius - 60.0).abs() > 1.0, "radius {}", plain.radius);
        let straight = Options {
            straight: true,
            ..HELP
        };
        assert!(
            planned(&tool, graph, pointer, straight)
                .radius
                .is_infinite()
        );

        // A road started later at the end of the bend sticks to it too:
        // the circle is worked out from the road that is there.
        let mut later = RoadTool::default();
        let mut world = World::new(graph.clone());
        later.click(&mut world, bend, HELP, SPEED);
        let plan = planned(&later, world.graph(), pointer, HELP);
        assert_on_circle(&plan, centre, 60.0);
        // Built, the two pieces are one half circle.
        let before = World::new(Graph::new());
        assert!(later.click(&mut world, pointer, HELP, SPEED));
        let arcs: Vec<SegmentId> = built_since(world.graph(), before.graph())
            .into_iter()
            .filter(|&road| world.graph().segment(road).curve.as_arc().is_some())
            .collect();
        assert_eq!(arcs.len(), 2);
        assert_round(world.graph(), &arcs, centre, 60.0);
        assert_smooth(world.graph(), &arcs);
    }

    #[test]
    fn with_a_radius_held_a_road_that_carries_on_is_an_arc_of_that_radius_on_the_side_of_the_pointer()
     {
        let (graph, _) = street();
        let hold = held(40.0, HELP);
        // Wherever the pointer is to the right of the street, the road is
        // part of the circle of 40 m round (200, 40), as far as the place on
        // it nearest the pointer.
        let right = point(200.0, 40.0);
        for pointer in [
            point(260.0, 30.0),
            point(230.0, 200.0),
            point(120.0, 50.0),
            point(100.0, 5.0),
            point(203.0, 30.0),
        ] {
            let plan = from_the_street(&graph, pointer, hold);
            assert_on_circle(&plan, right, 40.0);
            assert_eq!(plan.radius, 40.0);
            assert!(arc_of(&plan).turn > 0.0);
            let nearest = right + (pointer - right).normalize() * 40.0;
            assert!(plan.curve.end().distance(nearest) < 0.01, "{pointer}");
            assert_eq!(plan.end, Anchor::Free(plan.curve.end()));
            assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-4);
        }
        // To the left of it, the circle is on the left.
        let left = from_the_street(&graph, point(260.0, -30.0), hold);
        assert_on_circle(&left, point(200.0, -40.0), 40.0);
        assert!(arc_of(&left).turn < 0.0);
        assert_eq!(left.summary(), "56 m · Radius 40 m, 81°");
        // Nearly all the way round, the arc stops at 300 degrees.
        let most = from_the_street(&graph, point(150.0, 2.0), hold);
        assert_eq!(most.problem, None, "{}", most.summary());
        assert!(
            most.curve
                .end()
                .distance(round_from_the_street(300.0, 40.0))
                < 0.01
        );
        assert_eq!(pieces(&graph, &most), 3);
        // Straight ahead, the road is straight, as with no radius held.
        let ahead = from_the_street(&graph, point(300.0, 4.0), hold);
        assert_eq!(ahead.curve.end(), point(300.0, 0.0));
        assert!(ahead.radius.is_infinite());

        // Asking for a straight road, or for no help, wins over the hold.
        let pointer = point(230.0, 200.0);
        let straight = Options {
            straight: true,
            ..hold
        };
        assert!(
            from_the_street(&graph, pointer, straight)
                .radius
                .is_infinite()
        );
        let no_help = from_the_street(&graph, pointer, held(40.0, NO_HELP));
        assert!(no_help.curve.end().distance(pointer) < 1e-3);
        assert!(no_help.radius > 41.0);
        // A road with no direction to leave in takes no notice of it: one
        // started on open ground, or a street off the side of the street.
        let open = free_plan(&graph, point(50.0, 80.0), point(150.0, 120.0), hold);
        assert!(open.radius.is_infinite());
        assert!(open.curve.end().distance(point(150.0, 120.0)) < 1e-3);
        let off = free_plan(&graph, point(100.0, 0.0), point(150.0, 90.0), hold);
        assert!(off.radius.is_infinite());

        // Between two levels it climbs as any arc does, and it is built,
        // paid for and undone in one.
        let world = World::new(graph);
        let before = world.graph().clone();
        let clicks = [(point(200.0, 0.0), 0), (point(160.0, 60.0), 1)];
        let (plan, mut built) = drawn_between_levels(&world, clicks, held(60.0, HELP));
        assert_eq!(plan.levels, [0, 1]);
        assert!(plan.curve.end().distance(point(140.0, 60.0)) < 0.01);
        let arc = built_since(built.graph(), &before);
        assert_eq!(levels_of(built.graph(), &arc), [[0, 0], [0, 0], [0, 1]]);
        assert_round(built.graph(), &arc, point(200.0, 60.0), 60.0);
        assert!(built.undo());
        assert_eq!(built.graph().live_segments().count(), 1);
    }

    #[test]
    fn with_a_radius_held_a_one_way_road_started_on_the_side_of_a_road_leaves_along_its_traffic() {
        let world = long_road(Lanes::two_way(2));
        let kerb = 2.0 * LANE_WIDTH + 1.0;
        let hold = held(50.0, one_way(1));
        // From the south side, wherever the pointer is on that side: out
        // square from the road, or behind where the road was started. With no
        // radius held, the first is a road straight off the side.
        for pointer in [point(60.0, 120.0), point(-80.0, 60.0)] {
            let (plan, built) = drawn(&world, point(0.0, kerb), pointer, hold);
            assert_on_circle(&plan, point(0.0, 50.0), 50.0);
            assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
            let slips = slips_of(&plan);
            assert_eq!(slips, [true], "{}", plan.summary());
            // The road gains a lane before it, as for any slip road, and
            // one step of undo takes it all away.
            let graph = built.graph();
            let lane_from = plan.slips[0].lane_end(world.graph()).unwrap();
            let wide = graph.segment(road_between(graph, lane_from, point(0.0, 0.0)));
            assert_eq!(wide.lanes(), Lanes::two_way(2).with_lane_by_kerb(true));
            let mut built = built;
            assert!(built.undo());
            assert_eq!(built.graph().live_segments().count(), 1);
        }
        let (plain, _) = drawn(&world, point(0.0, kerb), point(60.0, 120.0), one_way(1));
        assert!(plain.radius.is_infinite() && plain.slips.is_empty());
        // From the north side it leaves along the traffic there, west.
        let (north, _) = drawn(&world, point(0.0, -kerb), point(-60.0, -120.0), hold);
        assert_on_circle(&north, point(0.0, -50.0), 50.0);
        assert!(north.curve.direction(0.0).distance(Vec2::NEG_X) < 1e-3);
        assert_eq!(north.slips.len(), 1);
        // With its lane turned off, it has none.
        let bare = Options {
            slip_lane: false,
            ..hold
        };
        let (no_lane, _) = drawn(&world, point(0.0, kerb), point(60.0, 120.0), bare);
        assert_eq!(no_lane.slips[0].no_lane, Some(NoLane::Off));
        assert_eq!(no_lane.radius, 50.0);

        // Drawn from its end, it runs round into the traffic there: a slip
        // road on, of the same radius.
        let (joins, _) = drawn(
            &world,
            point(0.0, kerb),
            point(-60.0, 120.0),
            held(50.0, flipped(1)),
        );
        assert_on_circle(&joins, point(0.0, 50.0), 50.0);
        assert!(joins.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert!(joins.curve.end().distance(Vec2::ZERO) < 0.01);
        let slips = slips_of(&joins);
        assert_eq!(slips, [false]);

        // A one-way road, where the pointer is to the left of its traffic,
        // has no slip road to be: the hold does nothing.
        let world = long_road(Lanes::one_way(2));
        let mut tool = RoadTool::default();
        let mut trial = World::new(world.graph().clone());
        tool.click(&mut trial, point(0.0, -2.0), hold, SPEED);
        let left = planned(&tool, trial.graph(), point(60.0, -120.0), hold);
        assert!(left.radius.is_infinite() && left.slips.is_empty());
    }

    #[test]
    fn four_loops_of_a_cloverleaf_drawn_with_one_held_radius_all_have_that_radius() {
        // Two roads each way, 24 m apart, that cross at the origin: east
        // along y = 12, west along y = -12, north along x = 12 and south
        // along x = -12.
        let quarter = |point: Vec2, turns: usize| (0..turns).fold(point, |at, _| at.perp());
        let mut graph = Graph::new();
        for turns in 0..4 {
            let [from, to] = [point(-400.0, 12.0), point(400.0, 12.0)]
                .map(|end| quarter(end, turns))
                .map(|end| graph.add_node(end.x, end.y));
            straight(&mut graph, from, to, Lanes::one_way(2));
        }
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        // Each loop leaves the right of one road 72 m past the crossing,
        // and is brought round to the right of the road that crosses it, a
        // few metres from where its circle touches that road.
        let hold = held(60.0, one_way(1));
        let kerb = 12.0 + LANE_WIDTH + 1.0;
        for turns in 0..4 {
            let at = |x: f32, y: f32| quarter(point(x, y), turns);
            let before = world.graph().clone();
            tool.click(&mut world, at(72.0, kerb), hold, SPEED);
            let plan = planned(&tool, world.graph(), at(kerb, 76.0), hold);
            assert_eq!(plan.problem, None, "loop {turns}: {}", plan.summary());
            assert_on_circle(&plan, at(72.0, 72.0), 60.0);
            assert_eq!(plan.radius, 60.0);
            assert!(plan.summary().starts_with("283 m · Radius 60 m, 270°"));
            let slips = slips_of(&plan);
            assert_eq!(slips, [true, false], "loop {turns}");
            assert!(plan.curve.end().distance(at(12.0, 72.0)) < 0.05);
            assert!(tool.click(&mut world, at(kerb, 76.0), hold, SPEED));
            assert!(!tool.is_drawing());
            // Three round pieces of the one circle.
            let graph = world.graph();
            let arcs: Vec<SegmentId> = built_since(graph, &before)
                .into_iter()
                .filter(|&road| graph.segment(road).lanes() == Lanes::one_way(1))
                .collect();
            assert_eq!(arcs.len(), 3, "loop {turns}");
            assert_round(graph, &arcs, at(72.0, 72.0), 60.0);
            assert_smooth(graph, &arcs);
        }
        // Traffic drives round each loop from the one road onto the other.
        let graph = world.graph();
        let [east, north] = [point(-400.0, 12.0), point(12.0, -400.0)].map(|at| node_at(graph, at));
        assert!(can_drive(graph, east, north));
    }

    #[test]
    fn a_held_arc_ends_on_a_road_or_a_junction_only_where_its_circle_goes_there() {
        // A road along the x axis, and a one-way street from the south that
        // ends short of it at `from`, facing north.
        let toward_the_road = |from: Vec2| {
            let mut world = long_road(Lanes::two_way(2));
            let mut tool = RoadTool::default();
            tool.click(&mut world, point(0.0, 200.0), one_way(1), SPEED);
            assert!(tool.click(&mut world, from, one_way(1), SPEED));
            (world, tool)
        };
        let hold = held(60.0, one_way(1));

        // From 60 m off the road, the circle to the right touches the road
        // at (60, 0), where the arc arrives along its traffic. With the
        // pointer by the kerb a few metres along from there, the road ends
        // there, as a slip road on.
        let (world, tool) = toward_the_road(point(0.0, 60.0));
        let plan = planned(&tool, world.graph(), point(64.0, 8.0), hold);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_on_circle(&plan, point(60.0, 60.0), 60.0);
        assert!(plan.curve.end().distance(point(60.0, 0.0)) < 0.05);
        assert!(matches!(plan.end, Anchor::Road { .. }));
        assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert_eq!(slips_of(&plan), [false]);
        assert_eq!(
            plan.summary(),
            "94 m · Radius 60 m, 90° · Slip road on, adds a lane"
        );

        // From 50 m off the road, the circle crosses the road at (26.8, 0),
        // 34 degrees off its traffic. The road ends there, still a slip
        // road, and its radius is the one held.
        let (world, tool) = toward_the_road(point(0.0, 50.0));
        let crossing = point(60.0 - (3600.0_f32 - 2500.0).sqrt(), 0.0);
        let plan = planned(&tool, world.graph(), point(29.0, 9.0), hold);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_on_circle(&plan, point(60.0, 50.0), 60.0);
        assert!(plan.curve.end().distance(crossing) < 0.05);
        assert!(matches!(plan.end, Anchor::Road { .. }));
        assert_eq!(slips_of(&plan), [false]);
        // A two-way street that is held to the circle ends there too, at a
        // junction with the road.
        let two_way = held(60.0, HELP);
        let street = planned(&tool, world.graph(), point(29.0, 3.0), two_way);
        assert!(street.curve.end().distance(crossing) < 0.05);
        assert!(matches!(street.end, Anchor::Road { .. }));
        assert!(street.slips.is_empty());
        // Further along the road than the pointer reaches from where the
        // circle goes, the radius does not give way: the road ends on its
        // circle, not on the road.
        let pointer = point(45.0, 9.0);
        let plan = planned(&tool, world.graph(), pointer, hold);
        assert_on_circle(&plan, point(60.0, 50.0), 60.0);
        assert!(matches!(plan.end, Anchor::Free(_)));
        let nearest = point(60.0, 50.0) + (pointer - point(60.0, 50.0)).normalize() * 60.0;
        assert!(plan.curve.end().distance(nearest) < 0.01);

        // A junction that the circle passes through: the end of a street
        // at (120, 80), a half circle round from (0, 80).
        let (mut world, tool) = toward_the_road(point(0.0, 80.0));
        let mut other = RoadTool::default();
        other.click(&mut world, point(120.0, 80.0), HELP, SPEED);
        assert!(other.click(&mut world, point(200.0, 80.0), HELP, SPEED));
        let graph = world.graph();
        let end = node_at(graph, point(120.0, 80.0));
        let plan = planned(&tool, graph, point(118.0, 77.0), hold);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.end, Anchor::Node(end));
        assert_on_circle(&plan, point(60.0, 80.0), 60.0);
        // A junction off the circle is not joined: at 65 m, the same
        // junction is 10 m inside it.
        let wide = planned(&tool, graph, point(118.0, 77.0), held(65.0, one_way(1)));
        assert!(matches!(wide.end, Anchor::Free(_)));
        assert_eq!(wide.radius, 65.0);
    }

    #[test]
    fn the_held_radius_changes_in_steps_between_the_tightest_bend_and_500_metres() {
        // 5 m apart up to 50 m, 10 m apart up to 200 m, 25 m apart beyond.
        let up = |radius: f32| hold_step(radius, true);
        let down = |radius: f32| hold_step(radius, false);
        assert_eq!(
            [up(30.0), up(45.0), up(50.0), up(190.0)],
            [35.0, 50.0, 60.0, 200.0]
        );
        assert_eq!([up(200.0), up(475.0), up(500.0)], [225.0, 500.0, 500.0]);
        assert_eq!(
            [down(30.0), down(50.0), down(60.0), down(200.0)],
            [25.0, 45.0, 50.0, 190.0]
        );
        assert_eq!([down(225.0), down(500.0), down(15.0)], [200.0, 475.0, 10.0]);
        // Never under the tightest bend a road can have.
        assert_eq!(down(MIN_RADIUS), MIN_RADIUS);
        // A radius between two steps, as one taken from a road, goes to
        // the nearest step that way.
        assert_eq!(
            [up(47.3), down(47.3), up(212.0), down(212.0)],
            [50.0, 45.0, 225.0, 200.0]
        );
        assert_eq!([up(49.999), down(50.001)], [60.0, 45.0]);
        // Every step up and back down again is the same radius.
        let mut radius = MIN_RADIUS;
        while radius < MOST_HOLD {
            assert_eq!(down(up(radius)), radius);
            radius = up(radius);
        }
    }

    /// The lanes that `lane` leads on into, but for a turn back, in order.
    fn onward(graph: &Graph, lane: EdgeId) -> Vec<EdgeId> {
        let mut exits = exits(graph, lane);
        exits.retain(|&exit| turning(graph, lane, exit) != Turning::Back);
        exits.sort();
        exits
    }

    #[test]
    fn a_slip_road_drawn_with_its_lane_turned_off_leaves_the_road_the_lanes_it_had() {
        let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| point(x, 0.0));
        for (lanes, leaving) in [Lanes::two_way(2), Lanes::one_way(2)]
            .into_iter()
            .flat_map(|lanes| [(lanes, true), (lanes, false)])
        {
            let case = format!("{lanes:?}, leaving: {leaving}");
            let mut world = long_road(lanes);
            let mut tool = RoadTool::default();
            let beside = point(0.0, lanes.kerbs().0 + 1.0);
            let away = point(if leaving { 120.0 } else { -120.0 }, 50.0);
            let (from, to) = if leaving {
                (beside, away)
            } else {
                (away, beside)
            };
            tool.click(&mut world, from, bare(1), SPEED);
            let Preview::Road(plan) = tool.preview(world.graph(), to, bare(1)) else {
                panic!("not drawing");
            };
            assert_eq!(plan.problem, None, "{case}: {}", plan.summary());
            let (length, which) = (plan.line.length(), if leaving { "off" } else { "on" });
            let arc = arc_of(&plan);
            let (radius, turn) = (arc.radius, arc.turn.abs().to_degrees());
            assert_eq!(
                plan.summary(),
                format!(
                    "{length:.0} m · Radius {radius:.0} m, {turn:.0}° · Slip road {which}, no lane"
                ),
                "{case}"
            );
            // The preview shows the way onto or off the slip road, and no
            // lane beside it.
            assert!(plan.links.iter().any(|(_, new)| *new), "{case}");
            assert_eq!(plan.slips[0].lane_end(world.graph()), None, "{case}");
            assert!(tool.click(&mut world, to, bare(1), SPEED), "{case}");

            // The road is only cut where the slip road meets it, and both
            // pieces have the lanes it had.
            let graph = world.graph();
            assert_eq!(graph.live_segments().count(), 3, "{case}");
            let before = graph.segment(road_between(graph, west, middle));
            let after = graph.segment(road_between(graph, middle, east));
            assert_eq!((before.lanes(), after.lanes()), (lanes, lanes), "{case}");
            let slip = graph.segment(road_between(graph, middle, away)).forward[0];
            // Each lane goes straight on. The kerb lane also leads onto a
            // slip road off, and a slip road on leads into the kerb lane.
            let (kerb, inner) = (before.forward[0], before.forward[1]);
            let mut from_kerb = vec![after.forward[0]];
            from_kerb.extend(leaving.then_some(slip));
            from_kerb.sort();
            assert_eq!(onward(graph, kerb), from_kerb, "{case}");
            assert_eq!(onward(graph, inner), [after.forward[1]], "{case}");
            if !leaving {
                assert_eq!(exits(graph, slip), [after.forward[0]], "{case}");
            }
            // No lane starts empty or ends there.
            let node = node_at(graph, middle);
            for &lane in graph.out_edges(node) {
                assert!(!starts_empty(graph, lane), "{case}: {lane:?}");
            }
            for &lane in graph.in_edges(node) {
                assert!(!ends(graph, lane), "{case}: {lane:?}");
            }
            // The traffic the other way cannot turn into the slip road.
            for &lane in &after.backward {
                assert!(!exits(graph, lane).contains(&slip), "{case}");
            }
            // Cars can drive onto it and off it, and only the right way.
            let [west, east, away] = [west, east, away].map(|at| node_at(graph, at));
            let (onto, off) = if leaving { (west, away) } else { (away, east) };
            assert!(can_drive(graph, onto, off), "{case}");
            assert!(!can_drive(graph, off, onto), "{case}");

            // One step of undo takes it all away.
            world.undo();
            assert_eq!(world.graph().live_segments().count(), 1, "{case}");
        }
    }

    #[test]
    fn a_slip_road_too_near_a_junction_for_its_lane_is_built_with_none() {
        // Too near the junction behind it, the lane would be too short to
        // slow down in.
        let mut world = long_road(Lanes::two_way(2));
        let start = anchor_at(world.graph(), point(-280.0, 1.0), 6.0);
        let slip = plan(world.graph(), start, None, point(-160.0, 50.0), one_way(1));
        assert_eq!(slip.problem, None, "{}", slip.summary());
        assert_eq!(slip.slips[0].no_lane, Some(NoLane::NearJunction));
        assert_eq!(
            slip.summary(),
            "133 m · Radius 169 m, 45° · Slip road off, no lane: too near a junction"
        );
        // Built, it cuts the road in two, and both pieces keep its lanes.
        world.edit(|graph| (build_with(graph, &slip, SPEED, Lanes::one_way(1)).0, ()));
        let graph = world.graph();
        let roads = graph
            .live_segments()
            .map(|road| graph.segment(road).lanes());
        let kept = roads.filter(|&lanes| lanes == Lanes::two_way(2)).count();
        assert_eq!((graph.live_segments().count(), kept), (3, 2));

        // To the left of the traffic it is no slip road.
        let world = long_road(Lanes::two_way(2));
        let start = anchor_at(world.graph(), point(0.0, -1.0), 6.0);
        let slip = plan(world.graph(), start, None, point(120.0, -50.0), one_way(1));
        assert!(slip.slips.is_empty());
    }
    /// Whether a lane is on a road along the x axis: a piece of the long
    /// road.
    fn on_the_long_road(graph: &Graph, lane: EdgeId) -> bool {
        let road = graph.segment(graph.edge(lane).segment);
        [road.from, road.to]
            .iter()
            .all(|&node| graph.node(node).pos.y.abs() < 0.01)
    }

    #[test]
    fn a_slip_road_on_a_one_way_road_leaves_its_lanes_where_they_were() {
        for (own, leaving) in [1, 2, 3]
            .into_iter()
            .flat_map(|own| [(own, true), (own, false)])
        {
            let case = format!("{own} lanes, leaving: {leaving}");
            let mut world = long_road(Lanes::one_way(own));
            let mut tool = RoadTool::default();
            let beside = point(0.0, Lanes::one_way(own).kerbs().0 + 1.0);
            let away = point(if leaving { 120.0 } else { -120.0 }, 50.0);
            let (from, to) = if leaving {
                (beside, away)
            } else {
                (away, beside)
            };
            tool.click(&mut world, from, one_way(1), SPEED);
            assert!(tool.click(&mut world, to, one_way(1), SPEED), "{case}");

            let graph = world.graph();
            let slip = graph.segment(road_between(graph, point(0.0, 0.0), away));
            let slip = slip.forward.clone();
            // The lane added beside the slip road: the one by the kerb
            // where the road has a lane more.
            let added = |lane: EdgeId| {
                graph.lanes_beside(lane).len() > own as usize && graph.edge(lane).lane == 0
            };
            let lanes_in = (graph.live_nodes())
                .filter(|&node| !graph.out_edges(node).is_empty())
                .flat_map(|node| graph.in_edges(node).iter().copied())
                .filter(|&lane| on_the_long_road(graph, lane));
            let mut into_added = Vec::new();
            for entry in lanes_in {
                let lane = graph.edge(entry);
                let end = lane.path.point_at(lane.length);
                let ahead: Vec<&crate::graph::Turn> = (graph.turns(entry).iter())
                    .filter(|turn| on_the_long_road(graph, turn.exit))
                    .collect();
                for turn in &ahead {
                    // Each lane runs on into the lane straight ahead of it,
                    // with no step to the side, at the speed of the road.
                    let step = end.distance(graph.edge(turn.exit).path.point_at(0.0));
                    assert!(step < 0.01, "{case}: a step of {step} m");
                    assert!(turn.speed >= lane.speed_limit, "{case}: {}", turn.speed);
                    if added(turn.exit) {
                        into_added.push(entry);
                    }
                }
                if !added(entry) {
                    // A lane the road had goes on along the road, and
                    // nowhere else.
                    assert_eq!(ahead.len(), 1, "{case}");
                    assert_eq!(graph.turns(entry).len(), 1, "{case}");
                } else if leaving {
                    // The added lane leads only to the slip road.
                    assert_eq!(exits(graph, entry), slip, "{case}");
                } else {
                    // The added lane ends.
                    assert!(exits(graph, entry).is_empty(), "{case}");
                }
            }
            // No lane of the road leads into the added lane: it starts
            // empty, or takes the slip road in.
            assert!(into_added.is_empty(), "{case}");
            if !leaving {
                let joins = exits(graph, slip[0]);
                assert!(joins.len() == 1 && added(joins[0]), "{case}");
            }
        }
    }

    #[test]
    fn the_lane_beside_a_slip_road_runs_on_through_a_junction_where_the_road_carries_on() {
        // A road east, with a street off it to the north at the origin.
        let mut graph = Graph::new();
        let [west, middle, east, north] = [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (0.0, -200.0)]
            .map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, west, middle, Lanes::two_way(2));
        straight(&mut graph, middle, east, Lanes::two_way(2));
        straight(&mut graph, middle, north, Lanes::two_way(1));
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        // A slip road off 30 m past the junction: its lane is 49 m long,
        // so it starts 19 m before the junction.
        tool.click(&mut world, point(30.0, 8.0), one_way(1), SPEED);
        assert!(tool.click(&mut world, point(150.0, 50.0), one_way(1), SPEED));
        let graph = world.graph();
        let wide = Lanes {
            forward: 3,
            ..Lanes::two_way(2)
        };
        let before = graph.segment(road_between(graph, point(-19.0, 0.0), point(0.0, 0.0)));
        let after = graph.segment(road_between(graph, point(0.0, 0.0), point(30.0, 0.0)));
        assert_eq!((before.lanes(), after.lanes()), (wide, wide));
        // The lane runs on through the junction.
        assert_eq!(exits(graph, before.forward[0]), [after.forward[0]]);
    }

    #[test]
    fn the_lane_beside_a_slip_road_stops_where_the_road_splits_evenly_in_two() {
        // A road from the west that splits at the origin into two, each
        // 20 degrees off its line.
        let mut graph = Graph::new();
        let way = |degrees: f32| Vec2::from_angle(degrees.to_radians());
        let ends = [
            point(-300.0, 0.0),
            Vec2::ZERO,
            300.0 * way(-20.0),
            300.0 * way(20.0),
        ];
        let [west, middle, left, right] = ends.map(|at| graph.add_node(at.x, at.y));
        straight(&mut graph, west, middle, Lanes::two_way(2));
        straight(&mut graph, middle, left, Lanes::two_way(2));
        straight(&mut graph, middle, right, Lanes::two_way(2));
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        // A slip road off the road built last, 30 m past the split. Its
        // lane would be 49 m long, but it stops at the split, where the
        // junction leaves it 18 m: too short.
        let along = |far: f32, beside: f32| far * way(20.0) + beside * way(110.0);
        tool.click(&mut world, along(30.0, 8.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), along(150.0, 50.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.slips[0].no_lane, Some(NoLane::NearJunction));
    }

    #[test]
    fn the_lane_beside_a_slip_road_runs_on_along_the_road_past_another_slip_road() {
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = RoadTool::default();
        let kerb = 2.0 * LANE_WIDTH + 1.0;
        // A slip road off at the middle of the road.
        tool.click(&mut world, point(0.0, kerb), one_way(1), SPEED);
        assert!(tool.click(&mut world, point(120.0, 50.0), one_way(1), SPEED));
        tool.stop();
        // A street across the road further on: the piece of road past the
        // slip road is built again, so it is newer than the slip road.
        tool.click(&mut world, point(200.0, -80.0), HELP, SPEED);
        assert!(tool.click(&mut world, point(200.0, 80.0), HELP, SPEED));
        tool.stop();
        // A slip road on, 25 m before the first leaves. Its lane is 49 m
        // long, so it runs on 24 m past there, along the road.
        tool.click(&mut world, point(-65.0, 50.0), one_way(1), SPEED);
        let beside = point(-25.0, kerb + LANE_WIDTH);
        let Preview::Road(plan) = tool.preview(world.graph(), beside, one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        let end = plan.slips[0].lane_end(world.graph()).unwrap();
        assert!(end.distance(point(24.0, 0.0)) < 1.0, "{end}");
        assert!(tool.click(&mut world, beside, one_way(1), SPEED));
        // The first slip road is as it was, and the road has the lane.
        let graph = world.graph();
        let off = graph.segment(road_between(graph, point(0.0, 0.0), point(120.0, 50.0)));
        assert_eq!(off.lanes(), Lanes::one_way(1));
        let on = graph.segment(road_between(graph, point(0.0, 0.0), point(24.0, 0.0)));
        assert_eq!((on.forward.len(), on.backward.len()), (3, 2));
    }

    #[test]
    fn a_slip_road_has_no_lane_where_its_lane_would_run_onto_a_road_with_all_its_lanes() {
        // Three lanes each way, with three more east from 30 m before the
        // origin to 20 m past it.
        let mut graph = Graph::new();
        let [west, wider, narrower, east] =
            [-300.0, -30.0, 20.0, 300.0].map(|x| graph.add_node(x, 0.0));
        let full = Lanes {
            forward: MOST_LANES,
            ..Lanes::two_way(3)
        };
        straight(&mut graph, west, wider, Lanes::two_way(3));
        straight(&mut graph, wider, narrower, full);
        straight(&mut graph, narrower, east, Lanes::two_way(3));
        let mut world = World::new(graph);
        // A slip road off 30 m further on. Its lane is 49 m long, so it
        // would run back 19 m onto the piece that can have no more lanes.
        let mut tool = RoadTool::default();
        let beside = point(50.0, 3.0 * LANE_WIDTH + 1.0);
        tool.click(&mut world, beside, one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(170.0, 60.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.slips[0].no_lane, Some(NoLane::Full));
        assert_eq!(
            plan.summary(),
            "139 m · Radius 150 m, 53° · Slip road off, no lane: the road is full"
        );
        // Built, it leaves every piece of the road the lanes it had.
        assert!(tool.click(&mut world, point(170.0, 60.0), one_way(1), SPEED));
        let graph = world.graph();
        let lanes = |from: f32, to: f32| {
            graph
                .segment(road_between(graph, point(from, 0.0), point(to, 0.0)))
                .lanes()
        };
        assert_eq!(lanes(-30.0, 20.0), full);
        assert_eq!(lanes(20.0, 50.0), Lanes::two_way(3));
        assert_eq!(lanes(50.0, 300.0), Lanes::two_way(3));
    }

    #[test]
    fn the_lane_beside_a_slip_road_stops_where_the_road_on_has_no_lanes_its_way() {
        // A fast street from the west meets the end of a one-way road that
        // comes from the east.
        let mut graph = Graph::new();
        let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
        let line = |from: f32, to: f32| Bezier::straight(point(from, 0.0), point(to, 0.0));
        graph.add_segment_with(west, middle, line(-300.0, 0.0), 20.0, Lanes::two_way(1));
        let against =
            graph.add_segment_with(east, middle, line(300.0, 0.0), 20.0, Lanes::one_way(1));
        let mut world = World::new(graph);
        // A slip road onto the street 60 m before its end. Its lane would
        // be 100 m long, but the one-way road has no lanes east for it.
        let mut tool = RoadTool::default();
        let beside = point(-60.0, LANE_WIDTH + 1.0);
        tool.click(&mut world, point(-180.0, 50.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), beside, one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.slips[0].lane_end(world.graph()).unwrap().x < 0.0);
        assert!(tool.click(&mut world, beside, one_way(1), SPEED));
        let graph = world.graph();
        assert!(graph.segment_is_live(against));
        assert_eq!(graph.segment(against).lanes(), Lanes::one_way(1));
    }

    #[test]
    fn a_road_more_than_60_degrees_off_the_traffic_is_no_slip_road() {
        let world = long_road(Lanes::two_way(2));
        let graph = world.graph();
        // To the right of the traffic east, this many degrees off it.
        let out = |degrees: f32| Vec2::from_angle(degrees.to_radians()) * 100.0;
        let on_road = anchor_at(graph, point(0.0, 1.0), 6.0);
        let off = |degrees: f32| plan(graph, on_road, None, out(degrees), one_way(1));
        assert_eq!(off(55.0).slips.len(), 1);
        assert!(off(65.0).slips.is_empty());
        // A plain road says only how long it is.
        let plain = off(65.0);
        assert_eq!(plain.summary(), format!("{:.0} m", plain.line.length()));

        // The same for a road onto it from behind on the right.
        let onto = |degrees: f32| {
            let from = point(-out(degrees).x, out(degrees).y);
            free_plan(graph, from, point(0.0, 1.0), one_way(1))
        };
        assert_eq!(onto(55.0).slips.len(), 1);
        assert!(onto(65.0).slips.is_empty());
    }

    /// A street east that comes round a corner from the north 30 m before
    /// a junction with a street to the north, in a world. Returns the piece
    /// of it before the junction and the piece past it too.
    fn street_round_a_corner() -> (World, [SegmentId; 2]) {
        let mut graph = Graph::new();
        let [corner, far, middle, east, north] = [
            (-30.0, 0.0),
            (-30.0, -200.0),
            (0.0, 0.0),
            (300.0, 0.0),
            (0.0, -200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, far, corner, Lanes::two_way(1));
        let (before, _) = straight(&mut graph, corner, middle, Lanes::two_way(1));
        let (past, _) = straight(&mut graph, middle, east, Lanes::two_way(1));
        straight(&mut graph, middle, north, Lanes::two_way(1));
        let pieces = [before, past].map(|lanes| graph.edge(lanes[0]).segment);
        (World::new(graph), pieces)
    }

    #[test]
    fn a_slip_road_with_no_room_for_its_lane_on_one_side_of_a_junction_moves_across_it() {
        let (mut world, [_, past]) = street_round_a_corner();
        // A slip road off, started just before the junction. On that side
        // the lane before it has only the 30 m to the corner, less the
        // room that two junctions take. Past the junction, its lane runs
        // back through the junction and has room.
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(-2.0, LANE_WIDTH + 1.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(110.0, 50.0), one_way(1))
        else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(matches!(plan.start, Anchor::Road { segment, .. } if segment == past));
        assert_eq!(plan.slips[0].lane(world.graph()).len(), 2);
    }

    /// A one-way road drawn from its end.
    fn flipped(lanes: u8) -> Options {
        Options {
            flipped: true,
            ..one_way(lanes)
        }
    }

    /// The piece of road that a tool that is drawing would build to `to`.
    fn planned(tool: &RoadTool, graph: &Graph, to: Vec2, options: Options) -> Plan {
        match tool.preview(graph, to, options) {
            Preview::Road(plan) => *plan,
            other => panic!("no road: {other:?}"),
        }
    }

    /// The road that the tool would build with two clicks, and the world
    /// once it has.
    fn drawn(world: &World, from: Vec2, to: Vec2, options: Options) -> (Plan, World) {
        drawn_between_levels(world, [(from, 0), (to, 0)], options)
    }

    /// As `drawn`, with the level that the player has picked at each click.
    fn drawn_between_levels(
        world: &World,
        [(from, from_level), (to, to_level)]: [(Vec2, i8); 2],
        options: Options,
    ) -> (Plan, World) {
        let at = |level: i8| Options { level, ..options };
        let mut world = World::new(world.graph().clone());
        let mut tool = RoadTool::default();
        tool.click(&mut world, from, at(from_level), SPEED);
        let plan = planned(&tool, world.graph(), to, at(to_level));
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(tool.click(&mut world, to, at(to_level), SPEED));
        (plan, world)
    }

    /// Every road: where it runs from and to, to the nearest metre, and its
    /// lanes. In an order that does not depend on how the roads were built.
    fn roads(graph: &Graph) -> Vec<([i32; 4], Lanes)> {
        let mut roads: Vec<([i32; 4], Lanes)> = graph
            .live_segments()
            .map(|segment| {
                let road = graph.segment(segment);
                let (from, to) = (graph.node(road.from).pos, graph.node(road.to).pos);
                let ends = [from.x, from.y, to.x, to.y].map(|at| at.round() as i32);
                (ends, road.lanes())
            })
            .collect();
        roads.sort_by_key(|&(ends, _)| ends);
        roads
    }

    #[test]
    fn a_flipped_road_pulled_out_of_the_side_of_a_road_and_back_is_a_slip_road_on() {
        let world = long_road(Lanes::two_way(2));
        // From the south side of the road, out to the right of the traffic
        // east and back against it.
        let (out, back) = (point(0.0, 1.0), point(-120.0, 50.0));
        let (plan, world) = drawn(&world, out, back, flipped(1));
        // Its traffic comes from the pointer and runs into the road along it.
        assert!(matches!(plan.end, Anchor::Road { .. }));
        assert!(plan.curve.start().distance(back) < 1e-3);
        assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert_eq!(plan.slips.len(), 1);
        assert!(!plan.slips[0].leaving);
        assert_eq!(
            plan.summary(),
            "133 m · Radius 169 m, 45° · Slip road on, adds a lane"
        );

        let graph = world.graph();
        let [west, east, far] =
            [point(-300.0, 0.0), point(300.0, 0.0), back].map(|at| node_at(graph, at));
        assert!(can_drive(graph, far, east));
        assert!(!can_drive(graph, west, far));
        assert!(!can_drive(graph, east, far));
        // The road has the lane to speed up in after it.
        let slip = lanes_between(graph, back, point(0.0, 0.0));
        let wide = graph.edge(exits(graph, slip[0])[0]).segment;
        assert_eq!(
            graph.segment(wide).lanes(),
            Lanes::two_way(2).with_lane_by_kerb(true)
        );
    }

    #[test]
    fn a_flipped_road_ended_on_the_side_of_a_road_is_a_slip_road_off() {
        let world = long_road(Lanes::two_way(2));
        // From open ground to the south side of the road, against the
        // traffic east.
        let (far, side) = (point(120.0, 50.0), point(0.0, 1.0));
        let (plan, world) = drawn(&world, far, side, flipped(1));
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        assert_eq!(plan.slips.len(), 1);
        assert!(plan.slips[0].leaving);

        let graph = world.graph();
        let [west, east, far] =
            [point(-300.0, 0.0), point(300.0, 0.0), far].map(|at| node_at(graph, at));
        assert!(can_drive(graph, west, far));
        assert!(!can_drive(graph, far, east));
        assert!(!can_drive(graph, far, west));
    }

    #[test]
    fn a_flipped_road_is_the_road_drawn_the_other_way_round() {
        let world = long_road(Lanes::two_way(2));
        let side = point(0.0, 1.0);
        // A slip road on from the south-west, and a slip road off to the
        // south-east.
        let ways = [
            (point(-120.0, 50.0), side),
            (side, point(120.0, 50.0)),
            (point(-120.0, 80.0), point(120.0, 80.0)),
        ];
        for (from, to) in ways {
            let (plain, built) = drawn(&world, from, to, one_way(1));
            let (turned, built_turned) = drawn(&world, to, from, flipped(1));
            assert_eq!((turned.start, turned.end), (plain.start, plain.end));
            assert_eq!(turned.slips, plain.slips);
            assert_eq!(turned.levels, plain.levels);
            assert_eq!(roads(built_turned.graph()), roads(built.graph()));
        }
    }

    #[test]
    fn a_flipped_road_between_two_levels_is_at_the_level_of_each_click_where_it_was_clicked() {
        let world = World::new(Graph::new());
        let (low, high) = (point(0.0, 0.0), point(200.0, 0.0));
        // A ramp up, and the same ramp drawn from its top.
        let (plain, built) = drawn_between_levels(&world, [(low, 0), (high, 1)], one_way(1));
        let (turned, built_turned) =
            drawn_between_levels(&world, [(high, 1), (low, 0)], flipped(1));
        assert_eq!(plain.levels, [0, 1]);
        assert_eq!(turned.levels, plain.levels);
        assert_eq!((turned.start, turned.end), (plain.start, plain.end));
        for graph in [built.graph(), built_turned.graph()] {
            let level = |at: Vec2| graph.node(node_at(graph, at)).level;
            assert_eq!((level(low), level(high)), (0, 1));
            let (low, high) = (node_at(graph, low), node_at(graph, high));
            assert!(can_drive(graph, low, high) && !can_drive(graph, high, low));
        }

        // A ramp down that is flipped: its traffic climbs to the first click.
        let (plan, built) = drawn_between_levels(&world, [(low, 1), (high, 0)], flipped(1));
        assert_eq!(plan.levels, [0, 1]);
        let graph = built.graph();
        assert_eq!(graph.node(node_at(graph, low)).level, 1);
        assert_eq!(graph.node(node_at(graph, high)).level, 0);
    }

    /// A street east that turns north round a corner 30 m past a junction
    /// with a street to the north, in a world: `street_round_a_corner` the
    /// other way round. Returns the piece of it before the junction and the
    /// piece past it too.
    fn street_into_a_corner() -> (World, [SegmentId; 2]) {
        let mut graph = Graph::new();
        let [west, middle, corner, far, north] = [
            (-300.0, 0.0),
            (0.0, 0.0),
            (30.0, 0.0),
            (30.0, -200.0),
            (0.0, -200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let (before, _) = straight(&mut graph, west, middle, Lanes::two_way(1));
        let (past, _) = straight(&mut graph, middle, corner, Lanes::two_way(1));
        straight(&mut graph, corner, far, Lanes::two_way(1));
        straight(&mut graph, middle, north, Lanes::two_way(1));
        let pieces = [before, past].map(|lanes| graph.edge(lanes[0]).segment);
        (World::new(graph), pieces)
    }

    #[test]
    fn a_flipped_slip_road_with_no_room_for_its_lane_on_one_side_of_a_junction_moves_across_it() {
        let kerb = LANE_WIDTH + 1.0;
        // A slip road on that joins just past the junction, where the lane
        // after it has only the 30 m to the corner: flipped, it is started
        // there. And a slip road off that leaves just before the junction,
        // 30 m after the corner: flipped, it is ended there. Each moves
        // across the junction for its lane, as the same road drawn the way
        // of its traffic does.
        let (joins, [before, _]) = street_into_a_corner();
        let (leaves, [_, past]) = street_round_a_corner();
        let cases = [
            (joins, point(-110.0, 50.0), point(2.0, kerb), before),
            (leaves, point(-2.0, kerb), point(110.0, 50.0), past),
        ];
        for (world, from, to, across) in cases {
            let (plain, built) = drawn(&world, from, to, one_way(1));
            let (turned, built_turned) = drawn(&world, to, from, flipped(1));
            let [slip] = turned.slips[..] else {
                panic!("{}", turned.summary());
            };
            assert_eq!(slip.segment, across, "{}", turned.summary());
            assert_eq!(slip.no_lane, None, "{}", turned.summary());
            assert_eq!(slip.lane(world.graph()).len(), 2);
            assert_eq!((turned.start, turned.end), (plain.start, plain.end));
            assert_eq!(turned.slips, plain.slips);
            assert_eq!(roads(built_turned.graph()), roads(built.graph()));
        }
    }

    #[test]
    fn a_flipped_road_runs_into_the_start_of_a_one_way_road_and_on_from_the_end_of_one() {
        // Two lanes east for 200 m, with nothing at either end.
        let mut graph = Graph::new();
        let (start, end) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
        straight(&mut graph, start, end, Lanes::one_way(2));
        let world = World::new(graph);

        // Pulled out of its start, to the south-west: traffic comes in
        // along it.
        let (plan, built) = drawn(&world, point(1.0, 1.0), point(-200.0, 60.0), flipped(2));
        assert_eq!(plan.end, Anchor::Node(start));
        assert!(plan.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        let graph = built.graph();
        let far = node_at(graph, point(-200.0, 60.0));
        assert!(can_drive(graph, far, end) && !can_drive(graph, end, far));

        // Ended on its end, from the south-east: traffic carries on from it.
        let (plan, built) = drawn(&world, point(400.0, 60.0), point(199.0, 1.0), flipped(2));
        assert_eq!(plan.start, Anchor::Node(end));
        assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        let graph = built.graph();
        let far = node_at(graph, point(400.0, 60.0));
        assert!(can_drive(graph, start, far) && !can_drive(graph, far, start));
    }

    #[test]
    fn a_flipped_chain_of_pieces_is_one_one_way_road_towards_the_first_click() {
        let mut world = World::new(Graph::new());
        let mut tool = RoadTool::default();
        let [first, second, third] = [point(0.0, 0.0), point(100.0, 0.0), point(180.0, 60.0)];
        tool.click(&mut world, first, flipped(1), SPEED);
        assert!(tool.click(&mut world, second, flipped(1), SPEED));
        // The next piece starts where the pointer was, and carries on
        // smoothly: its traffic arrives there the way the first piece goes
        // on.
        assert!(tool.carries_on());
        let next = planned(&tool, world.graph(), third, flipped(1));
        assert_eq!(next.end, Anchor::Node(node_at(world.graph(), second)));
        assert!(next.curve.start().distance(third) < 1e-3);
        assert!(next.curve.direction(1.0).distance(-Vec2::X) < 1e-4);
        assert!(tool.click(&mut world, third, flipped(1), SPEED));

        let graph = world.graph();
        let [first, second, third] = [first, second, third].map(|at| node_at(graph, at));
        assert!(can_drive(graph, third, first));
        assert!(!can_drive(graph, first, third));
        assert!(!can_drive(graph, first, second));
        for segment in graph.live_segments() {
            assert_eq!(graph.segment(segment).lanes(), Lanes::one_way(1));
        }

        // Undo takes the last piece away and goes back to where it started.
        assert!(world.undo());
        tool.step_back(world.graph());
        let again = planned(&tool, world.graph(), point(180.0, 40.0), flipped(1));
        assert_eq!(again.end, Anchor::Node(second));
        assert_eq!(world.graph().live_segments().count(), 1);
    }

    #[test]
    fn the_first_piece_of_a_road_can_be_flipped_after_it_is_started() {
        // Two lanes east into a junction, and three on from there.
        let mut graph = Graph::new();
        let [start, join, end] =
            [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0)].map(|(x, y)| graph.add_node(x, y));
        straight(&mut graph, start, join, Lanes::one_way(2));
        straight(&mut graph, join, end, Lanes::one_way(3));
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        // Started on the junction, the road carries on from the road in.
        tool.click(&mut world, point(1.0, 1.0), one_way(1), SPEED);
        let plain = planned(&tool, world.graph(), point(200.0, 60.0), one_way(1));
        assert!(plain.curve.direction(0.0).distance(Vec2::X) < 1e-3);
        // Flipped before the next click, it runs into the road out, lane by
        // lane.
        let turned = planned(&tool, world.graph(), point(-200.0, 60.0), flipped(1));
        assert_eq!(turned.problem, None, "{}", turned.summary());
        assert_eq!(turned.end, Anchor::Node(join));
        assert!(turned.curve.direction(1.0).distance(Vec2::X) < 1e-3);
        assert_eq!(turned.links.iter().filter(|(_, new)| *new).count(), 1);
    }

    #[test]
    fn the_flip_changes_nothing_for_a_two_way_road() {
        let (graph, _) = street();
        let world = World::new(graph);
        let turned = Options {
            flipped: true,
            ..HELP
        };
        let (from, to) = (point(50.0, 80.0), point(120.0, 1.0));
        let (plain, built) = drawn(&world, from, to, HELP);
        let (same, built_same) = drawn(&world, from, to, turned);
        assert_eq!((same.start, same.end), (plain.start, plain.end));
        assert_eq!(same.curve.start(), plain.curve.start());
        assert_eq!(roads(built_same.graph()), roads(built.graph()));
        let graph = built_same.graph();
        let [from, to] = [from, point(120.0, 0.0)].map(|at| node_at(graph, at));
        assert!(can_drive(graph, from, to) && can_drive(graph, to, from));
    }

    #[test]
    fn a_flipped_slip_road_drawn_with_its_lane_turned_off_joins_with_no_lane() {
        let [west, middle, east] = [-300.0, 0.0, 300.0].map(|x| point(x, 0.0));
        let lanes = Lanes::two_way(2);
        let world = long_road(lanes);
        // Pulled out of the side of the road, back along it: its traffic
        // runs to the first click, so it is a slip road on.
        let beside = point(0.0, lanes.kerbs().0 + 1.0);
        let away = point(-120.0, 50.0);
        let options = Options {
            slip_lane: false,
            ..flipped(1)
        };
        let (plan, built) = drawn(&world, beside, away, options);
        let [slip] = plan.slips[..] else {
            panic!("{}", plan.summary());
        };
        assert!(!slip.leaving);
        assert_eq!(slip.no_lane, Some(NoLane::Off));
        assert_eq!(slip.lane_end(world.graph()), None);
        assert!(plan.summary().ends_with("Slip road on, no lane"));

        // The road is only cut where the slip road meets it, and both
        // pieces have the lanes it had.
        let graph = built.graph();
        assert_eq!(graph.live_segments().count(), 3);
        let before = graph.segment(road_between(graph, west, middle));
        let after = graph.segment(road_between(graph, middle, east));
        assert_eq!((before.lanes(), after.lanes()), (lanes, lanes));
        // The slip road leads into the kerb lane, and cars drive it that way
        // only.
        let slip = graph.segment(road_between(graph, middle, away)).forward[0];
        assert_eq!(exits(graph, slip), [after.forward[0]]);
        let [away, east] = [away, east].map(|at| node_at(graph, at));
        assert!(can_drive(graph, away, east) && !can_drive(graph, east, away));

        // With the lane, the same road gives the road a lane after it.
        let (plan, built) = drawn(&world, beside, point(-120.0, 50.0), flipped(1));
        assert_eq!(plan.slips[0].no_lane, None);
        let graph = built.graph();
        let wider = lanes.with_lane_by_kerb(true);
        assert!(
            graph
                .live_segments()
                .any(|road| graph.segment(road).lanes() == wider)
        );
    }

    #[test]
    fn a_slip_road_with_no_lane_to_gain_across_a_junction_stays_where_it_is() {
        let (mut world, [before, _]) = street_round_a_corner();
        // A slip road off, started just before the junction, that turns
        // away before it. From past the junction it would be no slip road,
        // so it stays on the side where the player put it, with no lane.
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(-2.0, LANE_WIDTH + 1.0), one_way(1), SPEED);
        let Preview::Road(plan) = tool.preview(world.graph(), point(2.0, 25.0), one_way(1)) else {
            panic!("not drawing");
        };
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(matches!(plan.start, Anchor::Road { segment, .. } if segment == before));
        assert_eq!(plan.slips[0].no_lane, Some(NoLane::NearJunction));
    }

    /// A road tool that draws bends.
    fn bend_tool() -> RoadTool {
        let mut tool = RoadTool::default();
        tool.set_bend(true);
        tool
    }

    /// The first leg of the bend that a tool is drawing, to `to`.
    fn leg(tool: &RoadTool, graph: &Graph, to: Vec2, options: Options) -> Leg {
        match tool.preview(graph, to, options) {
            Preview::Leg(leg) => leg,
            other => panic!("no first leg: {other:?}"),
        }
    }

    #[test]
    fn a_bend_is_three_clicks_start_corner_and_end() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let [start, corner, end] = [point(0.0, 0.0), point(60.0, 0.0), point(60.0, 50.0)];
        assert!(!tool.click(&mut world, start, NO_HELP, SPEED));
        // The first leg is a line to the pointer, and no road.
        assert!(tool.needs_corner());
        let first = leg(&tool, world.graph(), corner, NO_HELP);
        assert_eq!((first.start, first.corner), (Anchor::Free(start), corner));
        assert_eq!(first.length(), 60.0);
        // A click on the start itself sets no corner.
        assert!(!tool.click(&mut world, point(0.5, 0.0), NO_HELP, SPEED));
        assert!(tool.needs_corner());
        assert!(!tool.click(&mut world, corner, NO_HELP, SPEED));
        assert!(tool.has_corner() && !tool.needs_corner());
        assert_eq!(world.graph().live_segments().count(), 0);

        // The road leaves towards the corner and arrives from it, and stops
        // short of it.
        let plan = planned(&tool, world.graph(), end, NO_HELP);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(
            (plan.start, plan.end),
            (Anchor::Free(start), Anchor::Free(end))
        );
        assert_eq!(plan.bend, Some(Bend { corner, even: None }));
        assert!(tool.click(&mut world, end, NO_HELP, SPEED));
        let graph = world.graph();
        let roads: Vec<SegmentId> = graph.live_segments().collect();
        assert_eq!(roads.len(), 1);
        let curve = graph.segment(roads[0]).curve;
        assert!(curve.start().distance(start) < 1e-3 && curve.end().distance(end) < 1e-3);
        assert!(curve.direction(0.0).distance(Vec2::X) < 1e-4);
        assert!(curve.direction(1.0).distance(Vec2::Y) < 1e-4);
        let nearest = Path::along(&curve, 0.0).nearest(corner).1;
        assert!(nearest > 10.0, "{nearest} m from the corner");
        // The next piece wants its corner first.
        assert!(tool.carries_on() && tool.needs_corner());
    }

    #[test]
    fn with_help_the_end_of_a_bend_sticks_to_where_both_legs_are_as_long() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let [start, corner] = [point(0.0, 0.0), point(60.0, 0.0)];
        tool.click(&mut world, start, HELP, SPEED);
        tool.click(&mut world, corner, HELP, SPEED);
        let graph = world.graph();
        // A second leg 60 degrees round from the first, 3 m short of as
        // long: the end sticks to where it is as long.
        let leg = Vec2::from_angle(60.0_f32.to_radians());
        let even = corner + leg * 60.0;
        let plan = planned(&tool, graph, corner + leg * 57.0, HELP);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.end().distance(even) < 1e-3);
        assert!(plan.bend.unwrap().even.unwrap().distance(even) < 1e-3);
        // Further off than it sticks, it is marked while the pointer is
        // near, and the end is the pointer.
        let short = corner + leg * 45.0;
        let near = planned(&tool, graph, short, HELP);
        assert!(near.curve.end().distance(short) < 1e-3);
        assert!(near.bend.unwrap().even.unwrap().distance(even) < 1e-3);
        let far = planned(&tool, graph, corner + leg * 25.0, HELP);
        assert_eq!(far.bend.unwrap().even, None);
        // With no help the end is the pointer, and nothing is marked.
        let alone = planned(&tool, graph, corner + leg * 57.0, NO_HELP);
        assert_eq!(alone.end, Anchor::Free(corner + leg * 57.0));
        assert_eq!(alone.bend.unwrap().even, None);

        // The second leg turns to a right angle from the first within a few
        // degrees, and the end sticks along it. The bend is then a quarter
        // of the circle of 60 m round (0, 60), to within 5 cm.
        let square = planned(&tool, graph, point(63.0, 57.0), HELP);
        assert!(square.curve.end().distance(point(60.0, 60.0)) < 1e-3);
        let along = planned(&tool, graph, point(62.0, 30.0), HELP);
        assert!(along.curve.end().distance(point(60.0, 30.0)) < 1e-3);
        assert!(tool.click(&mut world, point(63.0, 57.0), HELP, SPEED));
        let graph = world.graph();
        let roads: Vec<SegmentId> = graph.live_segments().collect();
        assert_round(graph, &roads, point(0.0, 60.0), 60.0);
    }

    #[test]
    fn a_bend_that_carries_on_has_its_corner_on_the_line_ahead() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        for at in [point(0.0, 0.0), point(60.0, 0.0), point(60.0, 60.0)] {
            tool.click(&mut world, at, NO_HELP, SPEED);
        }
        // The first piece arrived heading south. The pointer is off to the
        // side: the corner is level with it on the line ahead.
        let graph = world.graph();
        let ahead = leg(&tool, graph, point(90.0, 100.0), NO_HELP);
        assert!(ahead.corner.distance(point(60.0, 100.0)) < 1e-3);
        // Behind the start, the corner is still a little way ahead.
        let behind = leg(&tool, graph, point(90.0, 20.0), NO_HELP);
        assert!(behind.corner.distance(point(60.0, 61.0)) < 1e-3);
        // Asked for a straight start, the corner is the pointer.
        let free = Options {
            straight: true,
            ..NO_HELP
        };
        assert_eq!(
            leg(&tool, graph, point(90.0, 100.0), free).corner,
            point(90.0, 100.0)
        );

        // Two clicks build the next piece, and the two meet with no kink.
        assert!(!tool.click(&mut world, point(90.0, 100.0), NO_HELP, SPEED));
        assert!(tool.click(&mut world, point(100.0, 100.0), NO_HELP, SPEED));
        let graph = world.graph();
        let roads: Vec<SegmentId> = graph.live_segments().collect();
        assert_eq!(roads.len(), 2);
        assert_smooth(graph, &roads);
        let second = graph.segment(roads[1]).curve;
        assert!(second.direction(1.0).distance(Vec2::X) < 1e-4);

        // A bend from the end of a road that was there carries it on too.
        let (graph, _) = street();
        let mut world = World::new(graph);
        let mut tool = bend_tool();
        tool.click(&mut world, point(200.0, 0.0), NO_HELP, SPEED);
        let on = leg(&tool, world.graph(), point(240.0, 30.0), NO_HELP);
        assert!(on.corner.distance(point(240.0, 0.0)) < 1e-3);
    }

    #[test]
    fn the_first_leg_of_a_bend_squares_up_and_sticks_to_guide_lines_with_help() {
        let (graph, _) = street();
        let mut world = World::new(graph);
        // From the side of the street, a few degrees off square to it.
        let mut tool = bend_tool();
        tool.click(&mut world, point(100.0, 1.0), HELP, SPEED);
        let square = leg(&tool, world.graph(), point(103.0, 60.0), HELP);
        assert!(square.corner.distance(point(100.0, 60.0)) < 1e-3);
        let alone = leg(&tool, world.graph(), point(103.0, 60.0), NO_HELP);
        assert_eq!(alone.corner, point(103.0, 60.0));
        // From open ground, the corner sticks to the line straight on past
        // the east end of the street.
        let mut tool = bend_tool();
        tool.click(&mut world, point(260.0, 70.0), HELP, SPEED);
        let on_line = leg(&tool, world.graph(), point(232.0, 4.0), HELP);
        assert_eq!(on_line.corner, point(232.0, 0.0));
        assert_eq!(on_line.guides, vec![(point(200.0, 0.0), point(232.0, 0.0))]);
        // And with nothing near, it is the pointer.
        let free = leg(&tool, world.graph(), point(232.0, 40.0), HELP);
        assert_eq!(free.corner, point(232.0, 40.0));
    }

    #[test]
    fn a_bend_off_the_side_of_a_road_along_its_traffic_leaves_as_a_slip_road() {
        for lanes in [Lanes::two_way(2), Lanes::one_way(2)] {
            let mut world = long_road(lanes);
            let mut tool = bend_tool();
            // From the south side of the road, out to the right of the
            // traffic east: the corner goes onto the line of the traffic.
            tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED);
            let first = leg(&tool, world.graph(), point(60.0, 20.0), one_way(1));
            assert!(first.corner.distance(point(60.0, 0.0)) < 1e-3);
            tool.click(&mut world, point(60.0, 20.0), one_way(1), SPEED);
            let plan = planned(&tool, world.graph(), point(120.0, 50.0), one_way(1));
            assert_eq!(plan.problem, None, "{}", plan.summary());
            assert!(plan.curve.direction(0.0).distance(Vec2::X) < 1e-3);
            assert_eq!(plan.slips.len(), 1);
            assert!(plan.slips[0].leaving);
            assert_eq!(plan.slips[0].no_lane, None);
            assert!(tool.click(&mut world, point(120.0, 50.0), one_way(1), SPEED));
            let graph = world.graph();
            let [west, east, end] = [point(-300.0, 0.0), point(300.0, 0.0), point(120.0, 50.0)]
                .map(|at| node_at(graph, at));
            assert!(can_drive(graph, west, end) && !can_drive(graph, end, east));
        }

        // Out square from the road, the corner is free, and the road is no
        // slip road.
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = bend_tool();
        tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED);
        let square = leg(&tool, world.graph(), point(10.0, 60.0), NO_HELP);
        assert_eq!(square.corner, point(10.0, 60.0));
        tool.click(&mut world, point(0.0, 60.0), one_way(1), SPEED);
        let plan = planned(&tool, world.graph(), point(60.0, 60.0), one_way(1));
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.slips.is_empty());
    }

    #[test]
    fn a_bend_brought_onto_the_side_of_a_road_along_its_traffic_joins_as_a_slip_road() {
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = bend_tool();
        // From the south-west, round a corner near the line of the road,
        // onto its south side: the second leg runs with the traffic east.
        tool.click(&mut world, point(-120.0, 60.0), one_way(1), SPEED);
        tool.click(&mut world, point(-60.0, 4.0), one_way(1), SPEED);
        let plan = planned(&tool, world.graph(), point(0.0, 1.0), one_way(1));
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(matches!(plan.end, Anchor::Road { .. }));
        assert_eq!(plan.slips.len(), 1);
        assert!(!plan.slips[0].leaving);
        let off = degrees_between(plan.curve.direction(1.0), Vec2::X);
        assert!(off < 5.0, "{off} degrees off the traffic");
        assert_eq!(
            plan.summary(),
            "137 m · Radius 124 m · Slip road on, adds a lane"
        );
        assert!(tool.click(&mut world, point(0.0, 1.0), one_way(1), SPEED));
        // The road has joined: it is finished.
        assert!(!tool.is_drawing());
        let graph = world.graph();
        let [west, east, far] = [point(-300.0, 0.0), point(300.0, 0.0), point(-120.0, 60.0)]
            .map(|at| node_at(graph, at));
        assert!(can_drive(graph, far, east));
        assert!(!can_drive(graph, west, far) && !can_drive(graph, east, far));

        // With the lane turned off, it joins with none.
        let mut world = long_road(Lanes::two_way(2));
        let mut tool = bend_tool();
        tool.click(&mut world, point(-120.0, 60.0), bare(1), SPEED);
        tool.click(&mut world, point(-60.0, 4.0), bare(1), SPEED);
        let plan = planned(&tool, world.graph(), point(0.0, 1.0), bare(1));
        assert_eq!(plan.slips[0].no_lane, Some(NoLane::Off));
    }

    #[test]
    fn a_flipped_bend_is_one_one_way_road_from_the_end_click_to_the_first() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let flipped = Options {
            assist: false,
            ..flipped(1)
        };
        let [first, corner, last] = [point(0.0, 0.0), point(60.0, 0.0), point(60.0, 60.0)];
        tool.click(&mut world, first, flipped, SPEED);
        tool.click(&mut world, corner, flipped, SPEED);
        // The plan runs the way of the traffic: from the pointer, away from
        // the corner at the end.
        let plan = planned(&tool, world.graph(), last, flipped);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert!(plan.curve.start().distance(last) < 1e-3);
        assert!(plan.curve.direction(0.0).distance(Vec2::NEG_Y) < 1e-4);
        assert!(plan.curve.direction(1.0).distance(Vec2::NEG_X) < 1e-4);
        assert!(tool.click(&mut world, last, flipped, SPEED));
        let graph = world.graph();
        let roads: Vec<SegmentId> = graph.live_segments().collect();
        assert_eq!(roads.len(), 1);
        assert_eq!(graph.segment(roads[0]).lanes(), Lanes::one_way(1));
        let [first, last] = [first, last].map(|at| node_at(graph, at));
        assert!(can_drive(graph, last, first) && !can_drive(graph, first, last));
        // It carries on from the last click, the way it was drawn.
        let next = leg(&tool, graph, point(90.0, 100.0), flipped);
        assert!(next.corner.distance(point(60.0, 100.0)) < 1e-3);
    }

    #[test]
    fn a_bend_that_is_too_tight_is_refused() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        tool.click(&mut world, point(0.0, 0.0), NO_HELP, SPEED);
        tool.click(&mut world, point(30.0, 0.0), NO_HELP, SPEED);
        // A right angle with 6 m to turn in.
        let plan = planned(&tool, world.graph(), point(30.0, 6.0), NO_HELP);
        is(&plan, |problem| matches!(problem, Problem::TooTight { .. }));
        assert!(plan.summary().starts_with("Too tight"));
        assert!(!tool.click(&mut world, point(30.0, 6.0), NO_HELP, SPEED));
        assert_eq!(world.graph().live_segments().count(), 0);
        // The corner stays, for an end further out.
        assert!(tool.has_corner());
        assert!(tool.click(&mut world, point(30.0, 30.0), NO_HELP, SPEED));
    }

    #[test]
    fn stepping_back_in_a_bend_takes_the_corner_first_and_then_the_piece() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let clicks = [
            point(0.0, 0.0),
            point(60.0, 0.0),
            point(60.0, 60.0),
            point(60.0, 100.0),
            point(100.0, 100.0),
            point(160.0, 100.0),
        ];
        for at in clicks {
            tool.click(&mut world, at, NO_HELP, SPEED);
        }
        // Two pieces, and the corner of a third.
        assert_eq!(world.graph().live_segments().count(), 2);
        assert!(tool.has_corner());
        // The corner goes first, and no road with it.
        assert!(tool.drop_corner());
        assert!(tool.needs_corner() && !tool.drop_corner());
        assert_eq!(world.graph().live_segments().count(), 2);
        // Then a piece for each undo, back to the first click.
        assert!(world.undo());
        tool.step_back(world.graph());
        assert_eq!(world.graph().live_segments().count(), 1);
        let again = leg(&tool, world.graph(), point(90.0, 100.0), NO_HELP);
        assert!(again.corner.distance(point(60.0, 100.0)) < 1e-3);
        assert!(world.undo());
        tool.step_back(world.graph());
        assert_eq!(world.graph().live_segments().count(), 0);
        assert!(tool.is_drawing() && tool.needs_corner());
        let first = leg(&tool, world.graph(), point(60.0, 30.0), NO_HELP);
        assert_eq!(first.start, Anchor::Free(point(0.0, 0.0)));
        assert_eq!(first.corner, point(60.0, 30.0));
        // A corner that is set goes with the piece before it.
        tool.click(&mut world, point(60.0, 0.0), NO_HELP, SPEED);
        tool.step_back(world.graph());
        assert!(!tool.has_corner() && !tool.is_drawing());
    }

    #[test]
    fn a_held_radius_does_not_change_a_road_drawn_as_a_bend() {
        // A bend, and a piece that carries it on. Drawn as a curve, that
        // piece would be the arc of the radius held.
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let hold = held(30.0, HELP);
        for at in [point(0.0, 0.0), point(60.0, 0.0), point(60.0, 60.0)] {
            tool.click(&mut world, at, HELP, SPEED);
        }
        let pointer = point(90.0, 100.0);
        let first_leg = |options| leg(&tool, world.graph(), pointer, options);
        assert_eq!(first_leg(hold), first_leg(HELP));
        assert!(!tool.click(&mut world, pointer, hold, SPEED));

        let graph = world.graph();
        let end = point(105.0, 104.0);
        let (with, without) = (
            planned(&tool, graph, end, hold),
            planned(&tool, graph, end, HELP),
        );
        assert_eq!(with.problem, None, "{}", with.summary());
        assert!(with.bend.is_some());
        assert_eq!((with.curve, with.end), (without.curve, without.end));
        assert_eq!(with.summary(), without.summary());
        // The note of a bend says its radius, as that of any road that
        // bends.
        assert!(with.summary().contains("Radius"), "{}", with.summary());

        // Drawn as a curve from the same place, the hold has its say.
        tool.set_bend(false);
        let arc = arc_of(&planned(&tool, graph, end, hold));
        assert!((arc.radius - 30.0).abs() < 1e-3);
    }

    #[test]
    fn a_bend_between_two_levels_climbs_from_its_start_to_its_end() {
        let mut world = World::new(Graph::new());
        let mut tool = bend_tool();
        let up = Options {
            level: 1,
            ..NO_HELP
        };
        let [start, corner, end] = [point(0.0, 0.0), point(80.0, 0.0), point(80.0, 80.0)];
        tool.click(&mut world, start, NO_HELP, SPEED);
        // The corner has no level: the level picked counts at the end.
        tool.click(&mut world, corner, up, SPEED);
        assert_eq!(tool.start_level(), Some(0));
        let plan = planned(&tool, world.graph(), end, up);
        assert_eq!(plan.problem, None, "{}", plan.summary());
        assert_eq!(plan.levels, [0, 1]);
        let heights = plan.heights();
        assert_eq!((heights[0], heights[heights.len() - 1]), (0.0, 1.0));
        assert!((heights[heights.len() / 2] - 0.5).abs() < 0.05);
        assert!(tool.click(&mut world, end, up, SPEED));
        let graph = world.graph();
        let level = |at: Vec2| graph.node(node_at(graph, at)).level;
        assert_eq!((level(start), level(end)), (0, 1));
        assert_eq!(tool.start_level(), Some(1));
        // Too short a bend for the climb is too steep.
        let mut tool = bend_tool();
        let mut world = World::new(Graph::new());
        tool.click(&mut world, start, NO_HELP, SPEED);
        tool.click(&mut world, point(15.0, 0.0), up, SPEED);
        let steep = planned(&tool, world.graph(), point(15.0, 15.0), up);
        is(&steep, |problem| matches!(problem, Problem::Steep { .. }));
    }
}
