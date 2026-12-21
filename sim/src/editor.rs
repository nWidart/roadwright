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
//! - A road drawn across others makes a junction with each. A one-way road
//!   clicked onto a one-way road that comes at it nearly head-on, which it
//!   could only cross, goes on across with no new click, as it would if
//!   drawn past it: so the two carriageways of a diverging diamond cross
//!   over.
//! - A plan that cannot be built says exactly why and where.
//! - Faint guide lines carry on from the junctions and road ends that are
//!   there, straight on and at right angles, and the end of a road sticks
//!   to them, but a junction or road within reach of the pointer comes
//!   first. None come from where a road only bends.
//! - A one-way road drawn from the end of another one-way road carries on
//!   from it, and one drawn onto the start of one runs into it, even where
//!   another road already does: that splits a wide road into narrower ones,
//!   or joins narrow ones into a wide one, lane by lane. Roads in a fork may
//!   leave each other at any angle, as long as they come apart. The preview
//!   shows which lanes lead into which. A road drawn off a one-way road at a
//!   node, or onto it, runs with its traffic only where it is drawn within
//!   `SLIP_ANGLE` of it; further round to either side, as an exit to the
//!   left, it leaves or arrives as drawn rather than loop round. A piece
//!   that arrives is judged by the way it would arrive round its bend.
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
//! - A road that bends says its radius, and an arc how far it turns. An arc
//!   that carries on from a bend sticks to the circle of that bend while
//!   the pointer is close to it, so that a bend can go on round one circle.
//! - The player can hold a radius. A road that has a direction to leave in
//!   is then the arc of that radius, and the pointer picks only the side and
//!   how far round. Its end joins a junction or a road only where its circle
//!   goes there: the radius does not give way. So the four loops of a
//!   cloverleaf can all be the same.
//!
//! - The player picks the level of the next point, and a road between
//!   points at different levels is a ramp (see `elevation`). The pointer
//!   sticks only to junctions and roads at that level, and a road crosses
//!   those at other levels with no junction.
//!
//! The grid and the parallel road are layouts: several pieces of road worked
//! out together, tried on a copy of the roads, and built as one change.

use std::fmt;

use glam::Vec2;

use crate::curve::{Arc, Bezier, Path};
use crate::elevation;
use crate::graph::{Graph, LANE_WIDTH, LEAST_LANE, Lanes, NodeId, SegmentId, runs_on, square_room};
use crate::junction;
use crate::terrain::LONGEST_BRIDGE;

mod bends;
mod build;
mod clearance;
mod cut_off;
mod grid;
mod highway;
mod layouts;
pub(crate) mod motorway;
mod parallel;
mod ramp_cleanup;
pub use ramp_cleanup::auxiliary_lane;
pub(crate) use ramp_cleanup::trim_lanes;
mod short_turn;
mod slip;
mod snapping;
mod tool;

pub use bends::hold_step;
use bends::{held_arc, leaves_along, on_bend_before, shape};
pub use build::{Built, build, build_with, demolish, remove_piece};
pub(crate) use build::{add_piece, remove_bare_nodes, try_piece};
use clearance::{crossings, problem};
pub use grid::{GRID_MEDIUM, GRID_NARROW, GRID_WIDE, Grid, grid, grid_from_axis};
pub use highway::{Highway, HighwayEnd};
pub use layouts::{
    Layout, build_layout, build_layout_with_lanes, lay_with_lanes, plan_layout,
    plan_layout_with_lanes, try_build_layout,
};
pub use parallel::{Parallel, parallel};
pub use short_turn::{ShortTurn, short_turn};
use slip::slip_at;
pub use slip::{LanePiece, NoLane, Slip};
pub use snapping::{
    anchor_at, anchor_at_level, anchor_level, kerb_toward, roomy_anchor, segment_at,
};
use snapping::{
    arms_but, fork_branches, guides, guides_through, narrowest, one_way_fork, one_way_traffic_at,
    slip_anchor, slip_heading, snap_to_guides,
};
pub use tool::{Preview, RoadTool};

/// How far a one-way road may cross a one-way road coming the other way
/// from head-on, in degrees, and still look meant as a crossover. Past
/// `junction::CROSSOVER` and up to this, the preview says how to make one.
const NEAR_CROSSOVER: f32 = 80.0;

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
    /// A motorway can only carry on, split or merge.
    Motorway {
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
            | Problem::Motorway { at }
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
            Problem::Motorway { .. } => write!(
                out,
                "Use a one-way slip road with the motorway traffic, or cross on another level."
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
    /// Where a one-way road crosses a one-way road coming the other way
    /// nearly head-on, but too steeply to cross over (see
    /// `NEAR_CROSSOVER`), and the angle there in degrees.
    pub near_crossover: Option<(Vec2, f32)>,
    /// Where the road leaves cars with no turn between it and a road it
    /// meets or crosses at a shallow angle, and the angle there in degrees.
    /// See `lanes::cut_off`. The player can still join the lanes by hand.
    pub cut_off: Option<(Vec2, f32)>,
    pub problem: Option<Problem>,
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
        // Keep the exit and merge side by side in the note.
        let both = self.slips.len() == 2;
        for slip in &self.slips {
            summary += match (both, slip.leaving) {
                (true, true) => " · Exit",
                (true, false) => " · Merge",
                (false, true) => " · Slip road off",
                (false, false) => " · Slip road on",
            };
            summary += match slip.no_lane {
                None if both => " +1 lane",
                None => ", adds a lane",
                Some(NoLane::Off) => ", no lane",
                Some(NoLane::Full) if both => ", no lane (road full)",
                Some(NoLane::NearJunction) if both => ", no lane (near junction)",
                Some(NoLane::Full) => ", no lane: the road is full",
                Some(NoLane::NearJunction) => ", no lane: too near a junction",
            };
        }
        let over_water = self.over_water();
        if over_water > 0.0 {
            summary += &format!(" · bridge {over_water:.0} m");
        }
        if let Some((_, degrees)) = self.near_crossover {
            summary += &format!(
                " · crosses at {degrees:.0}°: cross at less than {:.0}° to make a crossover",
                junction::CROSSOVER
            );
        }
        if let Some((_, degrees)) = self.cut_off {
            summary += &format!(
                " · cars cannot turn between the roads at {degrees:.0}°: widen the angle, or join the lanes by hand"
            );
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
        self.line
            .params()
            .iter()
            .map(|&t| self.height_at(t))
            .collect()
    }

    /// Height at a parameter along the planned road, including any flat ends.
    pub fn height_at(&self, t: f32) -> f32 {
        ramp_height(self.levels, self.ramp, t)
    }
}

/// How high a road between `levels` is at `t` along its shape, in levels,
/// where it climbs evenly over the stretch `ramp` and is flat before it and
/// after it.
fn ramp_height(levels: [i8; 2], ramp: [f32; 2], t: f32) -> f32 {
    elevation::between(levels[0], levels[1], (t - ramp[0]) / (ramp[1] - ramp[0]))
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
    (start, level): (Anchor, i8),
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
) -> Plan {
    plan_at_speed(graph, (start, level), heading, pointer, options, 1.0)
}

fn plan_at_speed(
    graph: &Graph,
    (start, level): (Anchor, i8),
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
    speed: f32,
) -> Plan {
    // A road that would meet another too near a junction at the end of
    // it, with too little room between the two, joins that junction
    // instead where it can: first at the pointer, then at its start.
    let between = |start: Anchor, end_across: bool| {
        let plan = plan_between(graph, (start, level), heading, pointer, options, end_across);
        let at_pointer = if options.runs_back() {
            plan.start
        } else {
            plan.end
        };
        let buildable = |plan: &Plan| plan.problem.is_none();
        junction_instead(graph, at_pointer, plan.problem)
            .map(|node| {
                let pointer = graph.node(node).pos;
                plan_between(graph, (start, level), heading, pointer, options, end_across)
            })
            .filter(buildable)
            .or_else(|| {
                junction_instead(graph, start, plan.problem).map(|node| {
                    let start = (Anchor::Node(node), graph.node(node).level);
                    plan_between(graph, start, heading, pointer, options, end_across)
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
    // Check turns only for the chosen plan.
    check_joins(graph, &mut plan, options.lanes, speed);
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

/// `plan_from`, with the end moved across the junction it is next to if
/// `end_across`, and without the ways through its forks (`Plan::links`).
fn plan_between(
    graph: &Graph,
    (start, level): (Anchor, i8),
    heading: Option<Vec2>,
    pointer: Vec2,
    options: Options,
    end_across: bool,
) -> Plan {
    let from = start.point(graph);
    let across = |end: Anchor| match end_across {
        true => across_junction(graph, end).unwrap_or(end),
        false => end,
    };
    // The road that the pointer is beside, if the new road is one-way.
    let beside = (options.lanes.backward == 0)
        .then(|| slip_anchor(graph, pointer, options, options.level))
        .flatten();
    // A one-way road joins the side of that road if it would be a slip road
    // there.
    let end = beside
        .filter(|&end| slip_heading(graph, end, pointer - from, from, options, false).is_some())
        .map(across)
        .unwrap_or_else(|| snapping::end_anchor(graph, start, pointer, options));
    let guides = if options.assist && end.is_free() {
        guides(graph, Some(from), pointer)
    } else {
        Vec::new()
    };
    let end = match end {
        Anchor::Free(point) => Anchor::Free(snap_to_guides(&guides, point, options.reach())),
        end => end,
    };
    let heading = heading
        .or_else(|| slip_heading(graph, start, pointer - from, pointer, options, true))
        .or_else(|| leaves_along(graph, start, pointer, options));
    let beside = beside.map(across);
    // A road that keeps to a circle: the one of the radius held, or else
    // the one of the bend that it carries on from, in open ground.
    let round = heading.and_then(|heading| {
        let sticks = end.is_free() && beside.is_none();
        held_arc(graph, start, heading, pointer, [Some(end), beside], options)
            .or_else(|| on_bend_before(graph, start, heading, pointer, options).filter(|_| sticks))
    });
    let (curve, end, guide) = match round {
        Some((arc, end)) => (arc, end, None),
        None => shape(graph, start, heading, end, beside, &guides, options),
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
    apply_slip_lane(&mut plan, options);
    plan.guide = guide;
    if let Anchor::Free(point) = end {
        plan.guides = guides_through(&guides, point);
    }
    plan
}

fn apply_slip_lane(plan: &mut Plan, options: Options) {
    if !options.slip_lane {
        // Nothing else about the road depends on the lane beside it.
        for slip in &mut plan.slips {
            slip.no_lane = Some(NoLane::Off);
        }
    }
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
    let branches = |anchor, direction, leaving| {
        if let Some(slip) = slips.iter().find(|slip| slip.leaving == leaving) {
            // At a shared join the opposite ramp and the through road
            // all meet along the same tangent.
            return match anchor {
                Anchor::Node(node) => graph.segments_at(node),
                _ => vec![slip.segment],
            };
        }
        fork_branches(graph, anchor, direction, leaving, lanes)
    };
    let skip_start = branches(start, leaving, true);
    let skip_end = branches(end, arriving, false);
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
        near_crossover: None,
        cut_off: None,
        problem: None,
    };
    if lanes.backward == 0 {
        plan.near_crossover = near_crossover(graph, &plan);
    }
    plan.problem = problem(graph, &plan, lanes, [&skip_start, &skip_end]);
    plan
}

/// Where the one-way road of `plan` crosses a one-way road coming the other
/// way too steeply to cross over, but not by much: the place and the angle,
/// in degrees. See `Plan::near_crossover`. Only where it runs on through,
/// making a node of four one-way roads that each carry on through it, as
/// a crossover has. Not where it starts or ends: there it leaves or meets
/// the road, as one street meets another in a grid of one-way streets.
fn near_crossover(graph: &Graph, plan: &Plan) -> Option<(Vec2, f32)> {
    plan.crossings.iter().find_map(|crossing| {
        let traffic = one_way_traffic_at(graph, crossing.on)?;
        let degrees = traffic
            .angle_to(-plan.line.direction_at(crossing.along))
            .abs()
            .to_degrees();
        (junction::CROSSOVER < degrees && degrees <= NEAR_CROSSOVER)
            .then(|| (plan.line.point_at(crossing.along), degrees))
    })
}

/// Try the joins on a copy to check motorway turns and show which lanes
/// lead where at a fork. For a slip road show just the ways onto or off it.
fn check_joins(graph: &Graph, plan: &mut Plan, lanes: Lanes, speed: f32) {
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
    plan.cut_off = None;
    if plan.problem.is_some()
        || (ends.is_empty()
            && !motorway::needs_check(graph, plan, speed, lanes)
            && !cut_off::meets_shallow(graph, plan))
    {
        return;
    }
    let mut trial = graph.clone();
    let Some((edit, built)) = build::try_piece(&mut trial, plan, speed, lanes) else {
        return;
    };
    let pieces = &edit.added_segments[built.pieces..];
    plan.cut_off = cut_off::warning(graph, &trial, pieces);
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
    plan.links = links;
}

#[cfg(test)]
mod tests;
