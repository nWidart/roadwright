//! A town that grows beside its roads, and the people who live in it.
//!
//! Buildings stand beside a road: homes, places of work and places to have
//! fun, in a few models each. Anyone can be put up by hand. Homes also go up
//! by themselves, next to what stands already, for as long as there are jobs
//! to move here for, the drive to work is bearable and people are happy: the
//! more jobs are open, the faster. Work and fun do not build themselves.
//!
//! People who only work get bored. A visit to a café or a sports ground
//! cheers them up for a couple of days, and a park near home does so for
//! good. A bored town stops growing.
//!
//! Everyone who lives in the town has a home, most have a job with fixed
//! hours, and each drives their own car: to work in time for their shift,
//! home again, and now and then out somewhere on the way.
//!
//! People do not know the town the way a map does. Each remembers how much
//! time they lost on the roads they have driven, takes a road they have never
//! driven to be slower than it is, and keeps to the way they usually go until
//! another looks clearly better. What they remember of a road they no longer
//! drive fades, so that in time they try it again. Why someone went the way
//! they did is kept, so that it can be told.
//!
//! The clock runs much faster than the cars: a day lasts `DAY` seconds, six
//! minutes of it to the second, so that the roads are busy all the time a
//! player watches. A drive across town takes hours by that clock. What is
//! said about drives is therefore in the seconds they take, as the cars
//! move, and not in time of day.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};
use std::fmt;

use glam::Vec2;
use hecs::Entity;

pub use crate::catalogue::{Kind, Model, Placement, Resource};
use crate::dice::Rng;
use crate::elevation;
use crate::graph::{EdgeId, Edit, Graph, LANE_WIDTH, MAX_LANES, MOST_LANES, Segment, SegmentId};
use crate::progress;
use crate::route::{Door, Way, way_along, way_between};
use crate::terrain::{Ground, MOUNTAIN_REACH, WATER_REACH};
use crate::vehicle::Leg;
use crate::world::{Arrival, DT, World};

mod frontage;
mod gate;
mod letters;
mod logistics;
mod missions;
mod report;
mod save;
mod scenarios;
mod through;

pub use gate::Gate;
use logistics::Freight;
pub use missions::{LevelUp, MissionStatus, PenaltyKind, SatisfactionPenalty};
pub use report::{NeedLine, PersonLine, Report};
use through::Through;
pub use through::{Crossing, through_drivers_for};

pub use letters::{
    ANSWERED_AT, LEAST_LOST, MOST_LETTERS, OpenLetter, QUICK_DRIVES, Thanks, WRITES_AT,
};
use letters::{Letter, ToWork};

/// Length of a day, s. Short, so that everyone's drive to work and back
/// comes round every few minutes of play, and long enough for those drives:
/// with a day much shorter than this, people in a town of any size spend
/// it all on the road and no longer keep their hours.
pub const DAY: f32 = 240.0;
const HOUR: f32 = DAY / 24.0;
const MINUTE: f32 = HOUR / 60.0;
/// The time of day at which the simulation starts.
const DAWN: f32 = 6.0 * HOUR;
/// How long a shift at work lasts.
const WORKDAY: f32 = 8.0 * HOUR;
/// How long before their shift people mean to arrive, s.
const EARLY: f32 = 3.0;
/// How long after the start of their shift someone still counts as on
/// time for the day's pay, s. People allow for the drive and not for the
/// wait for a gap to pull out into, so on a quiet lane a few get in a
/// second or two late. More pays for drives that are only nearly good;
/// less makes the pay a matter of luck.
const GRACE: f32 = 5.0;
/// How long after the time to set off for a shift someone who gets home
/// still goes in, s: they would be late, with an hour of the shift left to
/// work.
const STILL_GOES_IN: f32 = WORKDAY - HOUR;

/// Side of the square that the smallest building stands on, m.
pub const BUILDING_SIZE: f32 = 10.0;
/// Width of the pavement between a road and the buildings on it, m.
pub const PAVEMENT: f32 = 2.5;
/// The least room between two buildings, m.
const GAP: f32 = 2.0;
/// How far behind where a building would stand the pointer can be and still
/// put it on that road, m.
const SITE_REACH: f32 = 25.0;
/// Buildings are placed along a road in steps of this, m.
const SITE_STEP: f32 = 1.0;
/// No building is nearer the kerb of a road than this, m.
const KERB_CLEARANCE: f32 = 0.5;
/// A building that a road comes nearer than this to, from its kerb, is
/// pulled down, m. A little less than a new building needs, so that one
/// that was just allowed stays.
const RUN_OVER: f32 = KERB_CLEARANCE - 1.0;
/// How much further back than its road has grown wider a building that a
/// road runs over can be pushed, m, and in what steps.
const MOST_PUSH: f32 = 8.0;
const PUSH_STEP: f32 = 0.5;
/// How far from a building that stands a new home looks for room, m.
const GROWS_WITHIN: f32 = 70.0;
/// Places tried for a new home before giving up for now.
const LOT_TRIES: u32 = 40;
/// Free places to find before choosing one of them.
const LOT_CHOICES: usize = 5;
/// How strongly a building with the slowest drives to work draws new homes
/// to it, beside one whose drives are as quick as alone, which draws 1.
const LEAST_DRAW: f32 = 0.05;

/// Steps between two looks at whether anyone moves to town: 144 looks a day.
const GROW_EVERY: u64 = (DAY / 144.0 / DT) as u64;
/// Drives to and from work that take longer than `BEARABLE_COMMUTE` times
/// as long as alone slow the town's growth, until a little short of this
/// many times nobody moves in (see `LEAST_SHARE`). The measure lags by half a day, so a town that grows fast goes
/// a little past this before it stops.
pub const SLOW_COMMUTE: f32 = 2.2;
/// A town whose drives cut its growth to less than this share of what it
/// would be grows slowly.
const SLOWLY: f32 = 0.5;
/// A share of growth left by drives that is less than this, too small to
/// show as a hundredth in the growth sum, is none.
const LEAST_SHARE: f32 = 0.005;
/// How long a finished drive counts in the town's measure of its commutes, s.
/// After this long it counts for about a third of what it did. Half a day:
/// long enough to hold a whole rush hour and the quiet hours after it, so
/// that the measure does not swing with the time of day, and short enough
/// that the town stops growing before its roads have filled right up.
const COMMUTE_MEMORY: f32 = DAY / 2.0;
/// How long, s, someone looks for a gap to pull out into on the way to or
/// from work before they count in the town's measure of its commutes as a
/// drive at `MOST_SLOWNESS`. A minute is longer than most drives in a small
/// town take alone.
const STUCK: f32 = 60.0;
/// The most that one drive counts for in the town's measure of its commutes,
/// as a multiple of the time it would take alone on the roads.
const MOST_SLOWNESS: f32 = 4.0;
/// What a driver alone on the roads loses on a trip by pulling out of a
/// drive and pulling in at the other end, s.
const PULLING_OUT_AND_IN: f32 = 4.0;
/// What a driver alone on the roads loses at each junction on the way, s:
/// some they turn at slowly, some they drive straight over.
const SLOWING_AT_JUNCTION: f32 = 2.0;

/// People who move in each day when no job is open beyond theirs, and how
/// many more for each open job. Set by how many people a building holds,
/// so that a level's jobs fill in a day or two.
const MOVE_IN_A_DAY: f32 = 1.0;
const MOVE_IN_FOR_A_JOB: f32 = 0.5;
/// The most people who move in in a day.
const MOST_MOVE_IN_A_DAY: f32 = 25.0;

/// How long it takes the good of having had fun to halve, s.
const FUN_LASTS: f32 = 2.0 * DAY;
/// How happy someone new in town is.
const NEW_IN_TOWN: f32 = 0.6;
/// Someone less happy than this goes out after work, if there is anywhere
/// and they have the time before their next shift.
const WANTS_OUT: f32 = 0.7;
/// Someone less happy than this is bored, and so is a town that is less
/// happy than this on average: nobody moves to it.
pub const BORED: f32 = 0.4;
/// How near a park has to be (kept for legacy WASM export).
pub const PARK_REACH: f32 = 120.0;
/// How much happier a small residential garden makes its residents.
const GARDEN: f32 = 0.15;
/// How much less happy a road as loud as they come, a boulevard full of
/// traffic, makes the homes beside it, and how far it is heard, m, from
/// the middle of a home to the kerb. A raised road is as loud as one on
/// the ground: the noise comes down to the homes below.
const ROAD_NOISE: f32 = 0.3;
pub const ROAD_REACH: f32 = 40.0;
/// Speed limits at and below which a road makes no noise, and at and above
/// which it is as loud as its lanes let it be, km/h.
const QUIET_SPEED: f32 = 40.0;
const LOUD_SPEED: f32 = 70.0;
/// The lanes, both ways together, of a road as wide as they come.
const LOUD_LANES: f32 = 6.0;
/// Cars a minute, both ways together, on a road as busy as it gets for
/// its noise.
const BUSY_ROAD: f32 = 20.0;
/// How loud a road with no traffic is, as a share of a busy one.
const EMPTY_ROAD: f32 = 0.4;
/// Road noise below this is not worth telling about.
const HEARD_ROAD: f32 = 0.05;
/// A drive to or from work that takes up to this many times as long as it
/// would alone on the roads costs no happiness, and does not slow the
/// town's growth.
pub const BEARABLE_COMMUTE: f32 = 1.5;
/// How much less happy a longer drive to or from work makes someone, for
/// each time over that it takes as long as alone, and the most it costs.
const COMMUTE_COST: f32 = 0.2;
const MOST_COMMUTE_COST: f32 = 0.35;

/// Drivers adapt quickly to new roads and bypasses: no penalty for trying
/// a new road, fast learning and rapid forgetting of cleared jams.
const UNFAMILIAR: f32 = 1.0;
/// How long a new road is labelled with the drivers who tried it, s.
const NEW_FOR: f32 = DAY;
/// The share of the usual way's time that another way must save before a
/// driver switches immediately.
const WORTH_CHANGING: f32 = 0.02;
/// How much the latest drive along a road updates remembered delay.
const LEARNING: f32 = 0.85;
/// How quickly remembered delays fade so cleared jams are retried quickly, s.
const FORGETTING: f32 = 0.15 * DAY;
/// How long after the end of a shift its people leave work, s: an hour of
/// the clock, long enough for a car to pull out every few seconds.
const LEAVING_OVER: f32 = HOUR;
/// How long a driver who found no gap to pull out into waits to look again, s.
const LOOK_AGAIN: f32 = 2.0;
/// How long someone with no way to where they are going waits to try again, s.
const TRY_AGAIN: f32 = 30.0;
/// Someone bored for this long moves out, s.
const MOVES_OUT_AFTER: f32 = 2.0 * DAY;
/// Someone bored for this long goes out after work whatever the time, s.
/// Their next chance is a day off, so a day short of `MOVES_OUT_AFTER`
/// is the latest that keeps them in town. This is a few hours sooner:
/// the next chance may come late, or the place may be full. Sooner still
/// and people miss shifts for outings that could wait.
///
/// Measured on ten demo towns left alone for sixteen days: the town
/// shrinks and settles as `tests/demo_town.rs` asks in eight to ten of
/// them at 0.25 to 1 day, and in fewer the longer the wait beyond that,
/// down to none at a day and a half. The town of that test passes from
/// 0.6 of a day to 1.
const GOES_OUT_BORED_FOR: f32 = 0.8 * DAY;
/// Someone whose drive to work takes more than this many times as long as
/// alone on the roads looks now and then for a job with a quicker drive.
const BAD_DRIVE: f32 = 2.0;
/// The least time someone stays in a job before they change it, s.
const STAYS_IN_A_JOB: f32 = 3.0 * DAY;
/// How often, on average, someone with a bad drive to work looks for
/// another job, s.
const LOOKS_FOR_WORK_EVERY: f32 = 3.0 * DAY;
/// How much quicker the drive to another job must look, as a share of the
/// drive to work now, for someone to change to it.
const QUICKER_BY: f32 = 0.3;
/// How many open jobs someone hears of when they look for work.
const JOBS_HEARD_OF: u32 = 3;
/// How many homes with room a newcomer looks at, the nearest an open job.
const HOMES_LOOKED_AT: usize = 3;

const NAMES: [&str; 32] = [
    "Ada", "Bram", "Cleo", "Dov", "Elin", "Femi", "Gus", "Hana", "Ivo", "Jun", "Kai", "Lena",
    "Milo", "Noor", "Otto", "Pia", "Quin", "Rosa", "Sven", "Tess", "Udo", "Vera", "Wim", "Xena",
    "Yara", "Zeno", "Anouk", "Basil", "Carmen", "Dario", "Esme", "Finn",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Building {
    pub model: Model,
    pub kind: Kind,
    /// The middle of the building.
    pub pos: Vec2,
    /// Unit direction from the building to its road.
    pub facing: Vec2,
    /// Width along the road and depth back from it, m. Terrain extractors
    /// adapt their size to fit available ground.
    pub size: Vec2,
    /// Where its drive meets the road.
    pub door: Door,
    /// Residents (for Residential) or jobs (for all other kinds).
    pub places: u32,
    /// Residents living here or jobs currently filled.
    pub taken: u32,
    /// Legacy park flag (kept for save/UI compatibility).
    pub by_a_park: bool,
    /// Loudest nearby noisy industrial building, if any.
    pub noisy_work: Option<Model>,
    /// Air pollution level at this building (0.0..=1.0), refreshed in `look_round`.
    pub air_pollution: f32,
    /// City level when this building was placed.
    pub placed_at_level: u32,
    /// Whether this building has completed at least one commuter, shopper or
    /// freight trip since being placed.
    pub has_trip: bool,
    /// Legacy empty timer.
    empty_for: f32,
}

/// The fast roads that a home is near enough to hear, worked out again by
/// `look_round` whenever the roads or the buildings change. How loud each
/// is depends on its traffic, which changes all the time, so that is worked
/// out when asked: see `Town::road_noise`.
struct Heard(Vec<SegmentId>);

impl Building {
    /// Buildings from a finite deck never close permanently on their own.
    pub fn closed(&self) -> bool {
        false
    }

    fn plot(&self) -> Plot {
        Plot::of_size(self.size, self.pos, self.facing)
    }

    /// How much noise nearby industry adds at this building.
    pub(super) fn work_noise(&self) -> f32 {
        self.noisy_work
            .and_then(work_noise)
            .map_or(0.0, |(noise, _)| noise)
    }

    /// The site it stands on.
    fn site(&self) -> Site {
        Site {
            model: self.model,
            pos: self.pos,
            facing: self.facing,
            size: self.size,
            door: self.door,
        }
    }
}

/// Somewhere a building can stand: beside a road and facing it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub model: Model,
    /// The middle of the building.
    pub pos: Vec2,
    /// Unit direction from the building to its road.
    pub facing: Vec2,
    /// Width along the road and depth back from it, m.
    pub size: Vec2,
    /// Where its drive meets the road.
    pub door: Door,
}

impl Site {
    fn plot(&self) -> Plot {
        Plot::of_size(self.size, self.pos, self.facing)
    }
}

/// Why a building cannot stand on a site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSite {
    /// The road is too short to have it beside it.
    ShortRoad,
    Incoming,
    SamePlace,
    Water,
    Rock,
    /// A road runs through the site.
    Road,
    /// Another building is in the way.
    Building,
    /// Outside unlocked map tiles.
    LockedTile,
    /// Farm needs green fertile soil.
    NeedsFertile,
    /// Mine needs to be placed near a mountain.
    NeedsMountain,
    /// Fishing harbour needs to be placed near water.
    NeedsWater,
    /// No buildings of this model left in the player's deck.
    NotInDeck,
}

impl fmt::Display for NoSite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            NoSite::Incoming => "Wait for trips to this building to finish.",
            NoSite::SamePlace => "Choose a different spot.",
            NoSite::ShortRoad => "This road is too short for it.",
            NoSite::Water => "Buildings need dry land.",
            NoSite::Rock => "A mountain is in the way.",
            NoSite::Road => "A road is in the way.",
            NoSite::Building => "Something stands here already.",
            NoSite::LockedTile => "Outside unlocked land. Unlock an adjacent map tile first.",
            NoSite::NeedsFertile => "Farms need striped green ground.",
            NoSite::NeedsMountain => "Mines must be placed near a mountain.",
            NoSite::NeedsWater => "Fishing harbours must be placed near water.",
            NoSite::NotInDeck => "None left in your building deck. Level up to unlock more.",
        })
    }
}

/// The ground that a building covers: a rectangle with one side along its
/// road.
#[derive(Clone, Copy, Debug)]
struct Plot {
    pos: Vec2,
    /// Unit direction towards the road.
    facing: Vec2,
    /// Half the width along the road, and half the depth.
    half: Vec2,
}

impl Plot {
    fn of_size(size: Vec2, pos: Vec2, facing: Vec2) -> Self {
        Self {
            pos,
            facing,
            half: size / 2.0,
        }
    }

    /// A point of the plot: `across` from -1 at one end of its front to 1
    /// at the other, `back` from -1 at the back to 1 at the road side.
    fn point(&self, across: f32, back: f32) -> Vec2 {
        self.pos + self.facing.perp() * across * self.half.x + self.facing * back * self.half.y
    }

    /// Points all over the plot, its corners among them, no further apart
    /// than a road is wide.
    fn points(&self) -> impl Iterator<Item = Vec2> + '_ {
        let steps = |half: f32| (half * 2.0 / 5.0).ceil().max(1.0) as i32;
        let (columns, rows) = (steps(self.half.x), steps(self.half.y));
        (0..=columns).flat_map(move |column| {
            (0..=rows).map(move |row| {
                self.point(
                    2.0 * column as f32 / columns as f32 - 1.0,
                    2.0 * row as f32 / rows as f32 - 1.0,
                )
            })
        })
    }

    /// Whether a point is on the plot or within `margin` of it.
    fn covers(&self, point: Vec2, margin: f32) -> bool {
        let from = point - self.pos;
        from.dot(self.facing.perp()).abs() <= self.half.x + margin
            && from.dot(self.facing).abs() <= self.half.y + margin
    }

    /// How far the plot reaches from its middle along a direction.
    fn reach(&self, axis: Vec2) -> f32 {
        self.half.x * self.facing.perp().dot(axis).abs() + self.half.y * self.facing.dot(axis).abs()
    }

    /// Whether two plots are less than `gap` apart.
    fn crowds(&self, other: &Plot, gap: f32) -> bool {
        let apart = other.pos - self.pos;
        let axes = [
            self.facing,
            self.facing.perp(),
            other.facing,
            other.facing.perp(),
        ];
        axes.iter()
            .all(|&axis| apart.dot(axis).abs() < self.reach(axis) + other.reach(axis) + gap)
    }

    /// Whether a road, at any height, comes within `margin` of the plot,
    /// measured from the kerb of the road: nothing is built under a
    /// raised road.
    fn on_a_road(&self, graph: &Graph, margin: f32) -> bool {
        self.on_one_of(graph, graph.live_segments(), margin, f32::INFINITY)
    }

    /// Whether one of `roads` runs over the plot: comes within `RUN_OVER`
    /// of it low enough to hit it. A raised road passes over.
    fn run_over(&self, graph: &Graph, roads: impl Iterator<Item = SegmentId>) -> bool {
        self.on_one_of(graph, roads, RUN_OVER, elevation::CLEARANCE)
    }

    /// Whether one of `roads` comes within `margin` of the plot, measured
    /// from its kerb, where it is less than `below` levels up.
    fn on_one_of(
        &self,
        graph: &Graph,
        mut roads: impl Iterator<Item = SegmentId>,
        margin: f32,
        below: f32,
    ) -> bool {
        roads.any(|segment| {
            let road = graph.segment(segment);
            let clearance = road.lanes().half_width() + margin;
            road.centre
                .may_reach(self.pos, self.half.length() + clearance)
                && self.points().any(|point| {
                    road.centre
                        .nearest_within(point, clearance)
                        .is_some_and(|(along, _)| {
                            graph.height(segment, road.centre.param_at(along)) < below
                        })
                })
        })
    }
}

/// Where a person is.
#[derive(Clone, Debug)]
pub enum Place {
    At(Entity),
    Driving(Drive),
}

/// A trip that a person is on.
#[derive(Clone, Debug)]
pub struct Drive {
    pub vehicle: Entity,
    pub from: Entity,
    pub to: Entity,
    pub thinking: Thinking,
    /// How long they waited for a gap to pull out into before they could
    /// set off, s.
    pub waited: f32,
}

/// Why a driver went the way they did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thinking {
    pub choice: Choice,
    /// How long they expect the trip to take, s.
    pub expected: f32,
    /// How long the quickest way would take with nobody else about and every
    /// road known, s.
    pub empty_roads: f32,
    /// How many of the roads on their way they have driven before.
    pub known: u32,
    pub roads: u32,
}

impl Thinking {
    /// How long the trip would take a driver alone on the roads, s. More than
    /// `empty_roads`, which is every road at its speed limit from end to end:
    /// a real drive starts from a stand, ends at parking speed and slows for
    /// the junctions between.
    fn alone(&self) -> f32 {
        let junctions = self.roads.saturating_sub(1) as f32;
        self.empty_roads + PULLING_OUT_AND_IN + SLOWING_AT_JUNCTION * junctions
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// Never made this trip: took what looks quickest.
    New,
    /// The usual way, and nothing looks better.
    Usual,
    /// The usual way, although another looks quicker by this many seconds:
    /// not enough to change a habit for.
    UsualAnyway(f32),
    /// A different way, which looks quicker than the usual one by this many
    /// seconds.
    Changed(f32),
    /// The usual way is no longer there.
    Rerouted,
}

/// What is keeping someone from setting off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// No gap in the traffic to pull out into, since the first try at
    /// this step.
    NoGap { since: u64 },
    /// No way by road to where they want to go.
    NoWay,
}

/// What a person remembers of a lane they have driven.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Delay {
    /// The time the lane cost them beyond driving it at the speed limit, s,
    /// as they knew it when they last drove it.
    seconds: f32,
    /// The step at which they last drove it.
    learnt: u64,
}

impl Delay {
    /// What is left of the delay at step `now`. It keeps for a day, since
    /// most roads are driven once a day, and then fades: it halves with
    /// every `FORGETTING` that the lane goes undriven.
    fn at(&self, now: u64) -> f32 {
        let undriven = now.saturating_sub(self.learnt) as f32 * DT - DAY;
        self.seconds * 0.5_f32.powf(undriven.max(0.0) / FORGETTING)
    }
}

/// What a person knows of the roads. A trip is known by `Trip`: for
/// someone who lives in the town, the building they set off from and the
/// one they drive to.
#[derive(Clone, Debug)]
pub struct Mind<Trip = (Entity, Entity)> {
    /// What they remember of each lane they have driven.
    delays: HashMap<EdgeId, Delay>,
    /// The way they usually take on each trip.
    habits: HashMap<Trip, Vec<EdgeId>>,
    /// How long each trip takes them, s.
    took: HashMap<Trip, f32>,
}

impl<Trip> Default for Mind<Trip> {
    fn default() -> Self {
        Self {
            delays: HashMap::new(),
            habits: HashMap::new(),
            took: HashMap::new(),
        }
    }
}

impl Mind {
    /// Forgets the trips between two buildings both ways: the way they
    /// usually take and how long it takes.
    fn forget_trips(&mut self, a: Entity, b: Entity) {
        for trip in [(a, b), (b, a)] {
            self.habits.remove(&trip);
            self.took.remove(&trip);
        }
    }
}

impl<Trip: Copy + Eq + std::hash::Hash> Mind<Trip> {
    /// How long a lane takes at step `now`, as far as this person can tell.
    fn felt(&self, graph: &Graph, edge: EdgeId, now: u64) -> f32 {
        let empty = graph.free_flow_time(edge);
        match self.delays.get(&edge) {
            Some(delay) => empty + delay.at(now),
            None => empty * UNFAMILIAR,
        }
    }

    /// How long the quickest drive from one door to another would take at
    /// step `now`, as far as this person can tell, s. `None` if there is no
    /// way.
    fn drive_time(&self, graph: &Graph, from: Door, to: Door, now: u64) -> Option<f32> {
        way_between(graph, from, to, |edge| self.felt(graph, edge, now)).map(|(_, time)| time)
    }

    /// The way this person would take from one door to another at step
    /// `now`, reacting immediately to live lane delays as well as remembered
    /// delays. `None` if there is no way.
    fn choose_live(
        &self,
        graph: &Graph,
        from: Door,
        to: Door,
        trip: Trip,
        now: u64,
        live_delay: impl Fn(EdgeId) -> f32,
    ) -> Option<(Way, Thinking)> {
        let felt = |edge| {
            let empty = graph.free_flow_time(edge);
            let live = live_delay(edge);
            let remembered = self.delays.get(&edge).map_or(0.0, |delay| delay.at(now));
            empty + live.max(remembered * 0.5)
        };
        let (best, best_time) = way_between(graph, from, to, felt)?;
        let (_, empty_roads) = way_between(graph, from, to, |edge| graph.free_flow_time(edge))?;
        let habit = self.habits.get(&trip);
        let usual = habit.and_then(|edges| way_along(graph, from, to, edges));
        let (way, choice) = match (habit, usual) {
            (None, _) => (best, Choice::New),
            (Some(_), None) => (best, Choice::Rerouted),
            (Some(_), Some(usual)) if usual.edges == best.edges => (usual, Choice::Usual),
            (Some(_), Some(usual)) => {
                let usual_time = usual.time(graph, felt);
                let saving = usual_time - best_time;
                if saving > WORTH_CHANGING * usual_time {
                    (best, Choice::Changed(saving))
                } else {
                    (usual, Choice::UsualAnyway(saving))
                }
            }
        };
        let known = way
            .edges
            .iter()
            .filter(|edge| self.delays.contains_key(edge))
            .count();
        let thinking = Thinking {
            choice,
            expected: way.time(graph, felt),
            empty_roads,
            known: known as u32,
            roads: way.edges.len() as u32,
        };
        Some((way, thinking))
    }

    /// The way this person would take from one door to another at step
    /// `now`, and why. `None` if there is no way.
    fn choose(
        &self,
        graph: &Graph,
        from: Door,
        to: Door,
        trip: Trip,
        now: u64,
    ) -> Option<(Way, Thinking)> {
        self.choose_live(graph, from, to, trip, now, |_| 0.0)
    }

    /// Takes in what a trip that finished at step `now` showed of the roads.
    fn learn(&mut self, graph: &Graph, trip: Trip, arrival: &Arrival, now: u64) {
        for leg in &arrival.legs {
            let delay = hold_up(graph, leg);
            // What was known counts for as much as is left of it by now.
            let seconds = match self.delays.get(&leg.edge).map(|known| known.at(now)) {
                Some(known) => known + LEARNING * (delay - known),
                None => delay,
            };
            let learnt = now;
            self.delays.insert(leg.edge, Delay { seconds, learnt });
        }
        self.took
            .entry(trip)
            .and_modify(|took| *took += 0.5 * (arrival.travel_time - *took))
            .or_insert(arrival.travel_time);
    }

    /// Hands on what this person knew of lanes that were taken away to the
    /// lanes in their place, `in_place` as `Graph::lanes_in_place_of` gives
    /// them, so that a road rebuilt or split is not a road they never drove.
    /// What they learnt since of a lane in place counts over it.
    fn hand_on(&mut self, in_place: &BTreeMap<EdgeId, Vec<EdgeId>>) {
        for (old, lanes) in in_place {
            let Some(&delay) = self.delays.get(old) else {
                continue;
            };
            for lane in lanes {
                let newer =
                    (self.delays.get(lane)).is_some_and(|known| known.learnt >= delay.learnt);
                if !newer {
                    self.delays.insert(*lane, delay);
                }
            }
        }
        for edges in self.habits.values_mut() {
            if edges.iter().any(|edge| in_place.contains_key(edge)) {
                *edges = (edges.iter())
                    .flat_map(|edge| in_place.get(edge).cloned().unwrap_or_else(|| vec![*edge]))
                    .collect();
            }
        }
    }

    /// Whether this person has driven any of `lanes`.
    fn has_driven(&self, lanes: &[EdgeId]) -> bool {
        lanes.iter().any(|lane| self.delays.contains_key(lane))
    }

    /// Whether any of `lanes` is on a way this person usually takes.
    fn usually_takes(&self, lanes: &[EdgeId]) -> bool {
        (self.habits.values().flatten()).any(|edge| lanes.contains(edge))
    }
}

/// Whether any way at all leads from `roads` to a road with a building's
/// door on it, so that drivers can get onto them. Worked out when asked, so
/// that it is right after any edit. It stops at the first door it finds,
/// and a road cut off from the town is only as big as it is.
fn reaches_a_door(graph: &Graph, roads: &[SegmentId], doors: &BTreeSet<SegmentId>) -> bool {
    let mut ahead = roads.to_vec();
    let mut reached = BTreeSet::new();
    while let Some(road) = ahead.pop() {
        if doors.contains(&road) {
            return true;
        }
        if !reached.insert(road) {
            continue;
        }
        let road = graph.segment(road);
        ahead.extend(
            [road.from, road.to]
                .into_iter()
                .flat_map(|node| graph.segments_at(node))
                .filter(|next| !reached.contains(next)),
        );
    }
    false
}

/// A road built not long ago, and how the drivers took to it.
#[derive(Clone, Debug, PartialEq)]
pub struct NewRoad {
    /// Its pieces that are still there, in the order built.
    pub roads: Vec<SegmentId>,
    /// How many people have driven it.
    pub tried: u32,
    /// How many of them have it on a way they usually take.
    pub uses: u32,
    /// How much of the time it is new for is still to come, from 1 just
    /// after it was built to 0.
    pub left: f32,
    /// Whether it can be driven to from a building, so that drivers can
    /// get onto it.
    pub joined: bool,
}

impl NewRoad {
    /// What the drivers made of it, in a few words.
    pub fn said(&self) -> String {
        if !self.joined {
            return "Not joined to the town yet".to_string();
        }
        if self.tried == 0 {
            return "Unused yet. Drivers switch for a saving over 2%.".to_string();
        }
        let uses = match self.uses {
            0 => "nobody uses it yet".to_string(),
            uses => format!("{uses} now uses it"),
        };
        format!("{} tried it, {uses}", count(self.tried as usize, "driver"))
    }
}

#[derive(Clone, Debug)]
pub struct Person {
    /// Index into the list of names.
    name: u32,
    pub home: Entity,
    pub work: Option<Entity>,
    /// When their shift starts, as seconds into the day.
    pub shift: f32,
    pub place: Place,
    /// The step at which they next decide what to do.
    wake_at: u64,
    /// Where they are trying to set off for, and what is keeping them.
    held: Option<(Entity, Held)>,
    pub mind: Mind,
    /// The thinking behind the last trip they finished.
    last: Option<Thinking>,
    /// How happy the fun they last had left them, from 0 to 1, and the step
    /// at which that was. It wears off: see `FUN_LASTS`.
    fun: f32,
    fun_at: u64,
    /// How many times as long as alone on the roads their last drive to or
    /// from work took. Long ones make them less happy: see `COMMUTE_COST`.
    commute: f32,
    /// The same for their last drive to work alone, which letters go by:
    /// see `letters`. `None` until they have driven to the job they have.
    to_work: Option<f32>,
    /// The step since which they have been bored, if they are. Someone
    /// bored for `MOVES_OUT_AFTER` moves out.
    bored_since: Option<u64>,
    /// The step at which they took the job they have.
    hired_at: u64,
    /// The step at which the shift starts that they next set off for, or
    /// last set off for: early or late, they are so for that one. `None`
    /// with no job, and from a new job until they are next at home.
    bound_for: Option<u64>,
    /// How their shifts went, for the day's pay: the last two that have
    /// a mark, each on a day of its own. Someone who gets in before
    /// midnight for a shift to come is then still on time for today's. A
    /// shift with no mark by the midnight after it was missed, unless
    /// they took the job that day: see `shift_on`.
    marks: [Option<Mark>; 2],
}

/// How a shift that someone had went. A day has one at most. Only the
/// end in time of the drive to that shift changes it, to on time: not a
/// new job, and once the shift has started not the loss of this one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mark {
    /// The step at which the shift started. It belongs to the day that
    /// step is in.
    starts: u64,
    /// Whether a drive of theirs got them to work in time for it. False
    /// from when they set off until that drive ends in time.
    on_time: bool,
}

/// The name with a number in the list of names, which starts again
/// after the last.
fn name(index: u32) -> &'static str {
    NAMES[index as usize % NAMES.len()]
}

impl Person {
    pub fn name(&self) -> &'static str {
        name(self.name)
    }

    /// Whether they are at home with nothing keeping them, so that they can
    /// move out or change job without leaving anything half done.
    fn at_home(&self) -> bool {
        matches!(self.place, Place::At(at) if at == self.home) && self.held.is_none()
    }

    /// Whether they have driven to work, so that `commute` is measured:
    /// until then it reads as quick as alone.
    fn commute_measured(&self) -> bool {
        (self.work).is_some_and(|work| self.mind.took.contains_key(&(self.home, work)))
    }

    /// Whether their drive to work has been measured and takes more than
    /// `BAD_DRIVE` times as long as alone on the roads.
    fn drives_badly(&self) -> bool {
        self.commute_measured() && self.commute > BAD_DRIVE
    }

    /// How much of the fun they last had is left at step `tick`: it halves
    /// every `FUN_LASTS`.
    fn fun_left(&self, tick: u64) -> f32 {
        let since = tick.saturating_sub(self.fun_at) as f32 * DT;
        self.fun * 0.5_f32.powf(since / FUN_LASTS)
    }

    /// The step at which their shift starts on day `day_wanted`.
    fn starts_on(&self, day_wanted: u32) -> u64 {
        step_at(day_wanted, self.shift)
    }

    /// The mark for the shift of day `day_wanted`, if there is one.
    fn mark_on(&self, day_wanted: u32) -> Option<Mark> {
        let on_that_day = |mark: &&Mark| day(mark.starts) == day_wanted;
        self.marks.iter().flatten().find(on_that_day).copied()
    }

    /// The step at which the shift nearest step `tick` starts: the one
    /// that someone who gets to work at that step is early or late for.
    fn shift_near(&self, tick: u64) -> u64 {
        let late = lateness(tick, self.shift);
        let near = tick.saturating_add_signed(-(late / DT).round() as i64);
        self.starts_on(day(near))
    }

    /// Notes the shift that started or starts at step `starts` as theirs,
    /// and missed so far. Not if they took the job once it had started, as
    /// that shift was not theirs, and not if its day has a mark: a day
    /// counts one shift, and what comes after it changes nothing. The
    /// mark takes the place of the older of the two there are: only
    /// today's shift and one to come are still to be paid for.
    fn owe(&mut self, starts: u64) {
        if self.hired_at < starts && self.mark_on(day(starts)).is_none() {
            let older = self
                .marks
                .iter_mut()
                .min_by_key(|mark| mark.map(|mark| mark.starts));
            *older.expect("there are two") = Some(Mark {
                starts,
                on_time: false,
            });
        }
    }

    /// When someone who is home at step `tick`, and allows `drive` for the
    /// way to work, sets off, and the step at which the shift starts that
    /// they set off for: in time to be in a little early. If the time to
    /// set off for a shift of theirs is past by no more than
    /// `STILL_GOES_IN`, they set off at once and are late for it. On the
    /// day they took the job a shift is theirs only if they set off in
    /// time for it, so they do not go in late that day.
    fn next_shift(&self, tick: u64, drive: f32) -> (u64, u64) {
        let lead = drive + EARLY;
        // How long ago they should have set off for the shift that is
        // on, or was last, and when that one starts.
        let past = (clock(tick) - (self.shift - lead)).rem_euclid(DAY);
        let on = tick as i64 + ((lead - past) / DT).round() as i64;
        let theirs = u64::try_from(on).is_ok_and(|on| day(self.hired_at) < day(on));
        if past <= STILL_GOES_IN && theirs {
            (tick + 1, self.shift_near(on as u64))
        } else {
            let next = on + ticks(DAY) as i64;
            (tick + ticks(DAY - past), self.shift_near(next as u64))
        }
    }

    /// How long after the start of the shift they are bound for step
    /// `tick` is, s: below zero before it. With none noted, the shift
    /// that starts nearest that step.
    fn late_by(&self, tick: u64) -> f32 {
        match self.bound_for {
            Some(starts) => ((tick as f64 - starts as f64) * DT as f64) as f32,
            None => lateness(tick, self.shift),
        }
    }

    /// Whether a drive to work that ended at step `tick`, `took` s after
    /// they first tried to set off, began once the shift that they are
    /// bound for had started.
    fn set_off_late(&self, tick: u64, took: f32) -> bool {
        self.bound_for.is_some() && self.late_by(tick) > took
    }

    /// They first try to set off for work at step `tick`. The shift they
    /// are bound for is theirs from then, even on the day they took the
    /// job: missed, unless the drive ends in time for it. With none
    /// noted, they are bound for the next to start.
    fn set_out(&mut self, tick: u64) {
        let starts = self.bound_for.unwrap_or_else(|| {
            let today = self.starts_on(day(tick));
            match today >= tick {
                true => today,
                false => self.starts_on(day(tick) + 1),
            }
        });
        self.bound_for = Some(starts);
        self.owe(starts);
    }

    /// Their drive to work has ended at step `tick`. By the start of the
    /// shift they set off for, or a little after, they are on time for
    /// it. Nothing else makes a shift on time.
    fn clock_in(&mut self, tick: u64) {
        if self.late_by(tick) > GRACE {
            return;
        }
        let starts = self.bound_for.unwrap_or_else(|| self.shift_near(tick));
        self.owe(starts);
        let theirs = |mark: &&mut Mark| mark.starts == starts && self.hired_at < starts;
        if let Some(mark) = self.marks.iter_mut().flatten().find(theirs) {
            mark.on_time = true;
        }
    }

    /// Their job ends at step `tick`. A shift that has not started is no
    /// longer theirs, however early they were in for it. One that started
    /// today and has no mark was missed, if they had the job before today:
    /// it stays so in a new job.
    fn job_ends(&mut self, tick: u64) {
        if self.work.is_none() {
            return;
        }
        self.bound_for = None;
        for mark in &mut self.marks {
            *mark = mark.filter(|mark| mark.starts <= tick);
        }
        let starts = self.starts_on(day(tick));
        if starts <= tick && day(self.hired_at) < day(tick) {
            self.owe(starts);
        }
    }

    /// Whether they had a shift on day `day_wanted`, and if so whether
    /// they were at work in time for it. Call when the day has ended.
    /// With no mark for the day, someone who has had their job since
    /// before the day began had a shift, and missed it. On the day they
    /// took the job, the shift is theirs only if they set off for it.
    fn shift_on(&self, day_wanted: u32) -> Option<bool> {
        if let Some(mark) = self.mark_on(day_wanted) {
            return Some(mark.on_time);
        }
        let owed = self.work.is_some() && day(self.hired_at) < day_wanted;
        owed.then_some(false)
    }

    /// The lanes of the way they usually take to work, if they have a job
    /// and have driven to it.
    fn usual_way_to_work(&self) -> Option<&Vec<EdgeId>> {
        self.mind.habits.get(&(self.home, self.work?))
    }

    /// Whether a trip is their drive to work or home from it.
    fn commutes(&self, (from, to): (Entity, Entity)) -> bool {
        self.work
            .is_some_and(|work| (from, to) == (self.home, work) || (from, to) == (work, self.home))
    }
}

/// How fast people move to a town, as a sum: so many a day for the jobs
/// that are open, times a share for how happy the town is and a share for
/// how long its drives take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rate {
    /// People a day that the open jobs bring.
    pub for_jobs: f32,
    /// What happiness makes of that, from 0.5 to 1.5.
    pub happiness: f32,
    /// What drives to and from work make of that, from 0 to 1.
    pub drives: f32,
}

impl Rate {
    /// People who move in a day.
    pub fn per_day(&self) -> f32 {
        self.for_jobs * self.happiness * self.drives
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Open jobs {:.1} a day × happiness {:.2} × drives {:.2} = {:.2} people a day",
            self.for_jobs,
            self.happiness,
            self.drives,
            self.per_day()
        )
    }
}

/// How the town is doing at growing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Growth {
    Growing(Rate),
    /// Every job is taken: there is nothing to move here for.
    NoJobs,
    /// There is no room beside a road for another home.
    NoRoom,
    /// Nobody moves in while the drive to work takes this long.
    SlowCommutes,
    /// Nobody moves to a town where people are bored.
    Bored,
}

impl fmt::Display for Growth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Growth::Growing(rate) if rate.drives < SLOWLY => "Growing slowly: drives take long",
            Growth::Growing(_) => "Growing",
            Growth::NoJobs => "Not growing: build a place of work",
            Growth::NoRoom => "Not growing: needs road for homes",
            Growth::SlowCommutes => "Not growing: drives take too long",
            Growth::Bored => "Not growing: people are bored",
        };
        f.write_str(text)
    }
}

/// The town in figures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    /// Days since the start, counting from 1.
    pub day: u32,
    /// Time of day, as seconds since midnight.
    pub clock: f32,
    pub people: u32,
    pub jobs: u32,
    /// People with a job.
    pub workers: u32,
    /// How long drives to and from work took over the last half day or so,
    /// with the wait to pull out, as a multiple of the time they would take
    /// a driver alone on the roads. `None` until someone has driven.
    pub commute: Option<f32>,
    /// How happy people are on average, from 0 to 1. `None` in an empty
    /// town.
    pub happiness: Option<f32>,
    pub growth: Growth,
    /// How long a drive to or from work took on average over the last half
    /// day or so, with the wait to pull out, s. `None` until someone has
    /// driven.
    pub drive_time: Option<f32>,
    /// The most people who have ever lived in the town at once. Milestones
    /// go by this, so that what they unlock stays unlocked.
    pub most_people: u32,
    /// How many people moved out over the last day, as they were bored.
    pub moved_out: u32,
    /// How many people changed job over the last day, for a quicker drive.
    pub changed_job: u32,
}

/// How a person feels, from best to worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Feeling {
    /// Happy enough not to want to go out.
    Happy,
    /// All right, but would like to go out.
    AllRight,
    /// Has had no fun for days.
    Bored,
    /// Bored for long enough to move out if it lasts.
    Leaving,
}

/// Places that matter to one person, for showing on the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whereabouts {
    pub now: Vec2,
    pub home: Vec2,
    pub work: Option<Vec2>,
    /// Where they are driving to, and in what.
    pub driving: Option<(Vec2, Entity)>,
}

/// A building that was put up, pulled down or moved by hand.
#[derive(Clone, Copy, Debug)]
enum Act {
    Stand { site: Site, put_up: bool },
    Moved { from: Site, to: Site },
    Relocated { from: Site, to: Site },
}

/// What making room for changed roads does to the buildings in their way.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    /// Buildings pushed back from their road, each with where it goes.
    pub moved: Vec<(Entity, Site)>,
    /// Buildings with no room to move back, which come down.
    pub removed: Vec<Entity>,
    /// Homes that a fast road added would be loud for, louder than any
    /// road they hear now.
    pub noisy: Vec<Entity>,
}

impl Room {
    /// What to tell the player: how many buildings move back and how many
    /// come down, as "2 buildings moved back" and "1 building removed".
    pub fn said(&self) -> Vec<String> {
        let mut said = Vec::new();
        if !self.moved.is_empty() {
            said.push(format!(
                "{} moved back",
                count(self.moved.len(), "building")
            ));
        }
        if !self.removed.is_empty() {
            said.push(format!("{} removed", count(self.removed.len(), "building")));
        }
        if !self.noisy.is_empty() {
            said.push(format!("{} made noisy", count(self.noisy.len(), "home")));
        }
        said
    }
}

/// `count` of `thing`, as "1 road" or "3 roads".
pub fn count(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    }
}

pub struct Town {
    /// Buildings and people.
    entities: hecs::World,
    /// When each person next decides what to do, soonest first.
    agenda: BinaryHeap<Reverse<(u64, Entity)>>,
    /// Who is driving each vehicle.
    driving: HashMap<Entity, Entity>,
    rng: Rng,
    /// The count of road changes that the town has caught up with.
    road_changes: u32,
    building_changes: u32,
    /// What has been built and pulled down by hand since the last stroke
    /// ended, then the strokes that can be taken back, then those that
    /// were.
    stroke: Vec<Act>,
    done: Vec<Vec<Act>>,
    undone: Vec<Vec<Act>>,
    /// The time that finished drives took, s. Old drives count for less:
    /// see `COMMUTE_MEMORY`.
    driven: f32,
    /// How many times as long as alone on the roads each of those drives
    /// took, at most `MOST_SLOWNESS`, added up in the same way.
    slowness: f32,
    /// How many drives those were, counted in the same way.
    drives: f32,
    /// The most people who have ever lived in the town at once.
    most_people: u32,
    /// How happy people were on average when the town last looked.
    happiness: Option<f32>,
    growth: Growth,
    people_ever: u32,
    /// Roads built not long ago, each with the step it was built at: see
    /// `new_roads`.
    built: Vec<(Vec<SegmentId>, u64)>,
    /// How many homes the town has put up by itself, and where the last one
    /// stands.
    homes_grown: u32,
    last_grown: Vec2,
    /// The steps at which people moved out, and at which people changed
    /// job, over the last day.
    moved_out: Vec<u64>,
    changed_job: Vec<u64>,
    /// The shifts of the day that is running of those who have left town
    /// since: how many, and how many of them were made on time. The day's
    /// pay counts them.
    left: (u32, u32),
    /// The open letters from residents, oldest first, the thanks for those
    /// answered over the last day or so, and the step before which nobody
    /// writes another: see `letters`.
    letters: Vec<Letter>,
    thanks: Vec<Thanks>,
    no_letter_before: u64,
    /// The ways out of town: see `gate`.
    gates: Vec<Gate>,
    /// The people who cross the town from one gate to the other: see
    /// `through`.
    through: Through,
    scenario: Option<scenarios::Scenario>,
    /// Current City Level (1-based).
    level: u32,
    /// Unplaced buildings remaining in the player's deck, indexed by `Model::index`.
    deck: [u32; Model::ALL.len()],
    /// Whether the finite building deck and mission progression are active.
    deck_enabled: bool,
    /// How long all mission conditions have been continuously met, s.
    mission_hold: f32,
    /// Measured commutes this session, by resident and workplace.
    commutes: HashMap<(Entity, Entity), f32>,
    before_edit: HashMap<(Entity, Entity), f32>,
    /// Latest level-up reward, waiting to be read by the UI.
    last_level_up: Option<LevelUp>,
    /// Continuous unlimited freight dispatch and delivery health.
    freight: Freight,
}

impl Default for Town {
    fn default() -> Self {
        Self::new()
    }
}

impl Town {
    /// A town with nothing built and nobody in it.
    pub fn new() -> Self {
        Self {
            entities: hecs::World::new(),
            agenda: BinaryHeap::new(),
            driving: HashMap::new(),
            rng: Rng::from_state(0x9e37_79b9_7f4a_7c15),
            road_changes: 0,
            building_changes: 0,
            stroke: Vec::new(),
            done: Vec::new(),
            undone: Vec::new(),
            driven: 0.0,
            slowness: 0.0,
            drives: 0.0,
            most_people: 0,
            happiness: None,
            growth: Growth::NoJobs,
            people_ever: 0,
            built: Vec::new(),
            homes_grown: 0,
            last_grown: Vec2::ZERO,
            moved_out: Vec::new(),
            changed_job: Vec::new(),
            left: (0, 0),
            letters: Vec::new(),
            thanks: Vec::new(),
            no_letter_before: 0,
            gates: Vec::new(),
            through: Through::new(),
            scenario: None,
            level: 1,
            deck: [0; Model::ALL.len()],
            deck_enabled: false,
            mission_hold: 0.0,
            last_level_up: None,
            commutes: HashMap::new(),
            before_edit: HashMap::new(),
            freight: Freight::new(),
        }
    }

    /// Buildings and people, for queries. A building is an entity with a
    /// `Building`, a person one with a `Person`.
    pub fn entities(&self) -> &hecs::World {
        &self.entities
    }

    /// The most people who have ever lived in the town at once.
    pub fn most_people(&self) -> u32 {
        self.most_people
    }

    /// Unlocks all road tools and turns off the finite building deck.
    pub fn unlock_everything(&mut self) {
        self.level = self.level.max(progress::last_unlock_level());
        self.deck_enabled = false;
    }

    /// Clears all live cars, vans and trucks from the roads and puts drivers
    /// cleanly back at their destinations.
    pub fn clear_traffic(&mut self, world: &mut World) {
        world.clear_traffic();
        self.cars_gone(world);
    }

    /// Clears the cars, vans and trucks under a brush of `radius` m drawn
    /// along `stroke`, as `clear_traffic` clears them all. Returns how many
    /// went.
    pub fn clear_traffic_under(
        &mut self,
        world: &mut World,
        stroke: &[Vec2],
        radius: f32,
    ) -> usize {
        let cleared = world.clear_traffic_under(stroke, radius);
        if cleared > 0 {
            self.cars_gone(world);
        }
        cleared
    }

    /// How the town is doing at growing, as of its last look.
    pub fn growth(&self) -> Growth {
        self.growth
    }

    /// Goes up every time a building goes up, comes down or changes.
    pub fn building_changes(&self) -> u32 {
        self.building_changes
    }

    /// How many homes the town has put up by itself, and the middle of the
    /// last one. Homes the player puts up do not count.
    pub fn homes_grown(&self) -> (u32, Vec2) {
        (self.homes_grown, self.last_grown)
    }

    /// Where a building of `model` would stand if it were put beside the
    /// road nearest `point`, on the side that `point` is on. It keeps clear
    /// of the junctions at the ends of the road. `None` if no road is near.
    /// Terrain extractors automatically adapt their width and depth to fit
    /// the available terrain if the full footprint does not fit.
    /// The site may still not be free: see `problem`.
    pub fn site_near(&self, graph: &Graph, point: Vec2, model: Model) -> Option<Site> {
        let base = model.size();
        let full = site_with_size(graph, point, model, base)?;
        if !model.is_flexible() || self.problem(graph, &full).is_none() {
            return Some(full);
        }
        // Try progressively smaller width/depth shapes sorted roughly by area
        // so extractors hug tight coastlines, meadows, and mountain edges.
        const SCALES: [(f32, f32); 18] = [
            (1.0, 0.88),
            (0.88, 1.0),
            (0.88, 0.88),
            (1.0, 0.76),
            (0.76, 1.0),
            (0.88, 0.76),
            (0.76, 0.88),
            (1.0, 0.64),
            (0.64, 1.0),
            (0.76, 0.76),
            (0.88, 0.64),
            (0.64, 0.88),
            (1.0, 0.52),
            (0.52, 1.0),
            (0.76, 0.60),
            (0.60, 0.76),
            (0.62, 0.62),
            (0.50, 0.50),
        ];
        for (sw, sd) in SCALES {
            let adapted = Vec2::new((base.x * sw).round(), (base.y * sd).round());
            if let Some(site) = site_with_size(graph, point, model, adapted)
                && self.problem(graph, &site).is_none()
            {
                return Some(site);
            }
        }
        Some(full)
    }

    /// Why a building cannot stand on a site, if it cannot.
    pub fn problem(&self, graph: &Graph, site: &Site) -> Option<NoSite> {
        self.problem_except(graph, site, None)
    }

    fn problem_except(&self, graph: &Graph, site: &Site, ignore: Option<Entity>) -> Option<NoSite> {
        let plot = site.plot();
        let road = graph.segment(site.door.segment);
        let (from_start, from_end) = graph.setbacks(site.door.segment);
        let margin = plot.half.x + 1.0;
        if road.centre.length() - from_start - from_end < 2.0 * margin {
            return Some(NoSite::ShortRoad);
        }
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let others = buildings
            .iter()
            .filter(|(id, _)| Some(*id) != ignore)
            .map(|(_, other)| other.plot());
        no_room(graph, site.model, &plot, others)
            .or_else(|| self.on_a_gate(&plot).then_some(NoSite::Building))
    }

    /// Keep the same plot size and leave the building standing until the
    /// player confirms. Only the old plot may overlap the proposed site.
    pub fn relocation(
        &self,
        graph: &Graph,
        id: Entity,
        point: Vec2,
    ) -> Option<(Site, Option<NoSite>)> {
        let building = self.building(id)?;
        let site = site_with_size(graph, point, building.model, building.size)?;
        let problem = if site.pos.distance(building.pos) < 0.1 {
            Some(NoSite::SamePlace)
        } else if self.incoming(id) {
            Some(NoSite::Incoming)
        } else {
            self.problem_except(graph, &site, Some(id))
        };
        Some((site, problem))
    }

    fn incoming(&self, id: Entity) -> bool {
        self.freight.active.values().any(|trip| trip.to == id)
            || self
                .entities
                .query::<&Person>()
                .iter()
                .any(|p| matches!(&p.place, Place::Driving(d) if d.to == id))
    }

    // A town can grow into the old plot between moving and undoing.
    fn can_repeat_move(&self, stroke: &[Act], forward: bool) -> bool {
        let [Act::Relocated { from, to }] = stroke else {
            return true;
        };
        let (from, to) = if forward { (from, to) } else { (to, from) };
        self.standing_at(from).is_some_and(|id| {
            !self.incoming(id)
                && !self
                    .entities
                    .query::<(Entity, &Building)>()
                    .iter()
                    .any(|(other, b)| other != id && to.plot().crowds(&b.plot(), GAP))
        })
    }

    pub fn relocate(&mut self, graph: &Graph, id: Entity, point: Vec2) -> bool {
        let Some((to, None)) = self.relocation(graph, id, point) else {
            return false;
        };
        let from = self.building(id).unwrap().site();
        self.stroke.push(Act::Relocated { from, to });
        self.relocate_to(id, to);
        self.look_round(graph);
        true
    }

    fn relocate_to(&mut self, id: Entity, site: Site) {
        self.move_to(id, site);
        // Keep memories of the roads, but measure trips to the new door afresh.
        for (person_id, person) in self.entities.query_mut::<(Entity, &mut Person)>() {
            person.mind.habits.retain(|&(a, b), _| a != id && b != id);
            person.mind.took.retain(|&(a, b), _| a != id && b != id);
            if let Some(work) = person.work
                && (person.home == id || work == id)
            {
                person.commute = 1.0;
                person.to_work = None;
                self.commutes.remove(&(person_id, work));
                self.before_edit.remove(&(person_id, work));
            }
        }
    }

    /// The building that stands at exactly `site`, if one does.
    fn standing_at(&self, site: &Site) -> Option<Entity> {
        self.building_at(site.pos)
            .filter(|&id| self.building(id).is_some_and(|found| found.pos == site.pos))
    }

    /// What a change to the roads, which made `graph` as `edit` says, does
    /// to the buildings that the roads it added would run over. Each is
    /// pushed straight back from its road: by as much as its road is now
    /// wider, and further if a new road is still in the way, as far as
    /// `MOST_PUSH`. It comes down only if there is no room there: another
    /// building, a road, water or rock is in the way, or its road is no
    /// longer the one nearest it.
    pub fn make_room(&self, graph: &Graph, edit: &Edit) -> Room {
        let roads = &edit.added_segments;
        let mut buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, *building))
            .collect();
        buildings.sort_by_key(|(id, _)| *id);
        let (movers, staying): (Vec<_>, Vec<_>) = buildings
            .into_iter()
            .partition(|(_, building)| building.plot().run_over(graph, roads.iter().copied()));
        let mut room = Room::default();
        for (id, building) in movers {
            let pushed = pushed_back(graph, &building).find(|site| {
                let others = (staying.iter().map(|(_, other)| other.plot()))
                    .chain(room.moved.iter().map(|(_, moved)| moved.plot()));
                let nearest = graph.nearest_segment(site.pos, door_reach(site.model));
                no_room(graph, site.model, &site.plot(), others).is_none()
                    && !self.on_a_gate(&site.plot())
                    && nearest.is_some_and(|(road, _)| road == site.door.segment)
            });
            match pushed {
                Some(site) => room.moved.push((id, site)),
                None => room.removed.push(id),
            }
        }
        let loud: Vec<SegmentId> = (roads.iter().copied())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        if loud.is_empty() {
            return room;
        }
        // A road that went is still in the graph, to look up, so what a home
        // hears now is how loud its roads were. What it would hear is the
        // loudest road still there, the new ones among them, from where it
        // would stand.
        let all_loud: Vec<SegmentId> = (graph.live_segments())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        let mut homes = self.entities.query::<(Entity, &Building, &Heard)>();
        let mut noisy: Vec<Entity> = homes
            .iter()
            .filter(|&(id, building, heard)| {
                let moved = room.moved.iter().find(|&&(moved, _)| moved == id);
                let pos = moved.map_or(building.pos, |(_, site)| site.pos);
                building.kind == Kind::Residential
                    && !room.removed.contains(&id)
                    && loud.iter().any(|&road| hears(graph, road, pos))
                    && loudest(graph, &all_loud, pos) > loudest(graph, &heard.0, building.pos)
            })
            .map(|(id, ..)| id)
            .collect();
        noisy.sort();
        room.noisy = noisy;
        room
    }

    /// Makes room for the roads that `edit` added to make `graph`, as
    /// `make_room` works it out, as one stroke. Those who live and work in
    /// a building that moves stay with it. Returns whether any building
    /// moved or came down, in which case it can be undone. `tick` is the
    /// step it is now.
    pub fn make_room_for_roads(&mut self, graph: &Graph, edit: &Edit, tick: u64) -> bool {
        if edit.added_segments.is_empty() {
            return false;
        }
        let room = self.make_room(graph, edit);
        for &(id, to) in &room.moved {
            let found = self.building(id).expect("building stands");
            self.stroke.push(Act::Moved {
                from: found.site(),
                to,
            });
            self.move_to(id, to);
        }
        for &id in &room.removed {
            self.remove(graph, id, tick);
        }
        self.look_round(graph);
        self.end_stroke()
    }

    /// Notes the new roads that `edit` built in `graph` at step `tick`, so
    /// that `new_roads` tells how drivers take to them. A road rebuilt or
    /// split is not new: drivers know it, and if it was new, what is in its
    /// place still is. A road that `carries_on` the one built last, a piece
    /// drawn on from it, is part of it.
    pub fn roads_built(&mut self, graph: &Graph, edit: &Edit, tick: u64, carries_on: bool) {
        self.built.retain(|&(_, at)| is_new(at, tick));
        let mut in_place = Vec::new();
        for &road in &edit.removed_segments {
            let mut pieces: Vec<SegmentId> = (graph.segment(road).edges())
                .flat_map(|lane| graph.lanes_in_place_of(lane))
                .map(|lane| graph.edge(lane).segment)
                .collect();
            pieces.sort();
            pieces.dedup();
            for (roads, _) in &mut self.built {
                if roads.contains(&road) {
                    roads.extend(&pieces);
                }
            }
            in_place.extend(pieces);
        }
        let new: Vec<SegmentId> = (edit.added_segments.iter().copied())
            .filter(|road| !in_place.contains(road))
            .collect();
        if new.is_empty() {
            return;
        }
        match self.built.last_mut().filter(|_| carries_on) {
            Some((roads, at)) => {
                roads.extend(new);
                *at = tick;
            }
            None => self.built.push((new, tick)),
        }
    }

    /// The roads built not long ago that are still there at step `tick`,
    /// and how many drivers have tried each and made it their way.
    pub fn new_roads(&self, graph: &Graph, tick: u64) -> Vec<NewRoad> {
        // Most of the time no road is new: skip the walk over the town.
        if !self.built.iter().any(|&(_, at)| is_new(at, tick)) {
            return Vec::new();
        }
        let mut people = self.entities.query::<&Person>();
        let minds: Vec<&Mind> = people.iter().map(|person| &person.mind).collect();
        let through: Vec<&Mind<usize>> = self.through_minds().collect();
        let mut buildings = self.entities.query::<&Building>();
        let mut doors: BTreeSet<SegmentId> = buildings.iter().map(|b| b.door.segment).collect();
        // Through drivers get on at an open gate.
        if self.gates_open() {
            doors.extend(self.gates.iter().flat_map(|gate| gate.roads(graph)));
        }
        (self.built.iter())
            .filter(|&&(_, at)| is_new(at, tick))
            .filter_map(|(roads, at)| {
                let roads: Vec<SegmentId> = (roads.iter().copied())
                    .filter(|&road| graph.segment_is_live(road))
                    .collect();
                let lanes: Vec<EdgeId> = (roads.iter())
                    .flat_map(|&road| graph.segment(road).edges())
                    .collect();
                let tried = minds.iter().filter(|mind| mind.has_driven(&lanes));
                let uses = tried.clone().filter(|mind| mind.usually_takes(&lanes));
                let through_tried = through.iter().filter(|mind| mind.has_driven(&lanes));
                let through_uses =
                    (through_tried.clone()).filter(|mind| mind.usually_takes(&lanes));
                let age = tick.saturating_sub(*at) as f32 * DT;
                let joined = reaches_a_door(graph, &roads, &doors);
                (!roads.is_empty()).then(|| NewRoad {
                    joined,
                    tried: (tried.count() + through_tried.count()) as u32,
                    uses: (uses.count() + through_uses.count()) as u32,
                    left: 1.0 - age / NEW_FOR,
                    roads,
                })
            })
            .collect()
    }

    /// Puts a standing building at another site. Call `look_round` after.
    fn move_to(&mut self, id: Entity, site: Site) {
        let building = self
            .entities
            .query_one_mut::<&mut Building>(id)
            .expect("building stands");
        (building.pos, building.facing, building.size, building.door) =
            (site.pos, site.facing, site.size, site.door);
        self.building_changes += 1;
    }

    /// Does an act again, or takes it back.
    fn act(&mut self, graph: &Graph, act: Act, forward: bool, tick: u64) {
        match act {
            Act::Stand { site, put_up } => self.set_standing(graph, site, put_up == forward, tick),
            Act::Moved { from, to } | Act::Relocated { from, to } => {
                let (from, to) = if forward { (from, to) } else { (to, from) };
                if let Some(id) = self.standing_at(&from) {
                    if matches!(act, Act::Relocated { .. }) {
                        self.relocate_to(id, to);
                    } else {
                        self.move_to(id, to);
                    }
                }
            }
        }
    }
    /// Puts up a building by hand, as part of a stroke that `end_stroke`
    /// ends. When the building deck is active, takes 1 copy of `site.model`
    /// from the deck.
    pub fn place(&mut self, graph: &Graph, site: Site) -> Result<Entity, NoSite> {
        if self.deck_enabled && self.deck[site.model.index()] == 0 {
            return Err(NoSite::NotInDeck);
        }
        if let Some(problem) = self.problem(graph, &site) {
            return Err(problem);
        }
        if self.deck_enabled {
            self.deck[site.model.index()] -= 1;
        }
        self.stroke.push(Act::Stand { site, put_up: true });
        Ok(self.put_up(graph, site))
    }

    /// Pulls down a building by hand, as part of a stroke. Those who live
    /// in it leave town, and those who work in it lose their jobs, at step
    /// `tick`. Returns whether there was such a building.
    pub fn remove(&mut self, graph: &Graph, building: Entity, tick: u64) -> bool {
        let Some(found) = self.building(building) else {
            return false;
        };
        self.stroke.push(Act::Stand {
            site: found.site(),
            put_up: false,
        });
        self.pull_down(graph, building, tick);
        true
    }

    /// Ends the stroke of building or pulling down by hand. Returns whether
    /// it changed anything, in which case it can now be undone.
    pub fn end_stroke(&mut self) -> bool {
        if self.stroke.is_empty() {
            return false;
        }
        self.done.push(std::mem::take(&mut self.stroke));
        self.undone.clear();
        true
    }

    /// Takes back the latest stroke: what it put up comes down, and what it
    /// pulled down stands again, empty. Returns whether there was one.
    /// `tick` is the step it is now.
    pub fn undo(&mut self, graph: &Graph, tick: u64) -> bool {
        let Some(stroke) = self.done.pop() else {
            return false;
        };
        if !self.can_repeat_move(&stroke, false) {
            self.done.push(stroke);
            return false;
        }
        for &act in stroke.iter().rev() {
            self.act(graph, act, false, tick);
        }
        self.look_round(graph);
        self.undone.push(stroke);
        true
    }

    /// Does the stroke that was last taken back again.
    pub fn redo(&mut self, graph: &Graph, tick: u64) -> bool {
        let Some(stroke) = self.undone.pop() else {
            return false;
        };
        if !self.can_repeat_move(&stroke, true) {
            self.undone.push(stroke);
            return false;
        }
        for &act in &stroke {
            self.act(graph, act, true, tick);
        }
        self.look_round(graph);
        self.done.push(stroke);
        true
    }

    /// Puts up the building of a site if it is to stand and there is room
    /// for it still, or pulls it down if it is not to stand and it does.
    fn set_standing(&mut self, graph: &Graph, site: Site, standing: bool, tick: u64) {
        match (standing, self.standing_at(&site)) {
            (false, Some(id)) => self.pull_down(graph, id, tick),
            (true, None) => {
                let road = graph.segment_is_live(site.door.segment);
                let has_card = !self.deck_enabled || self.deck[site.model.index()] > 0;
                if road && has_card && self.problem(graph, &site).is_none() {
                    if self.deck_enabled {
                        self.deck[site.model.index()] -= 1;
                    }
                    self.put_up(graph, site);
                }
            }
            _ => {}
        }
    }

    pub fn deliveries(&self) -> u32 {
        self.freight.inbound.values().map(|h| h.count).sum()
    }

    /// Compare only a resident's own drives to the same job, before
    /// and after the edit. The baseline is for this play session.
    pub fn start_comparison(&mut self) {
        self.before_edit.retain(|&(id, work), _| {
            self.entities
                .get::<&Person>(id)
                .is_ok_and(|p| p.work == Some(work))
        });
        self.before_edit.extend(self.commutes.drain());
    }

    pub fn comparison(&self) -> Option<(u32, f32, f32, u32)> {
        let (mut n, mut old, mut new, mut faster) = (0, 0.0, 0.0, 0);
        for (pair, &took) in &self.commutes {
            if let Some(&was) = self.before_edit.get(pair) {
                n += 1;
                old += was;
                new += took;
                faster += u32::from(took < was);
            }
        }
        (n > 0).then(|| (n, old / n as f32, new / n as f32, faster))
    }

    /// Update doors and routes even when the editor is paused.
    pub fn sync_roads(&mut self, world: &mut World) {
        if world.road_changes() != self.road_changes {
            self.roads_changed(world);
            world.forget_settled();
        }
    }

    /// Advances the town and the traffic in it by one step.
    pub fn step(&mut self, world: &mut World) {
        self.sync_roads(world);
        let tick = world.tick();
        while let Some(&Reverse((at, person))) = self.agenda.peek()
            && at <= tick
        {
            self.agenda.pop();
            self.wake(world, person, at);
        }
        self.send_through(world);
        self.step_freight(world);
        if tick.is_multiple_of(GROW_EVERY) {
            self.grow(world, None);
        }
        world.step();
        // Drives that finished earlier count for a little less.
        let kept = 1.0 - DT / COMMUTE_MEMORY;
        self.driven *= kept;
        self.slowness *= kept;
        self.drives *= kept;
        let tick = world.tick();
        let mut loads = 0;
        for arrival in world.arrivals() {
            if self.freight_arrived(tick, arrival) {
                loads += 1;
            } else {
                self.arrived(world.graph(), tick, arrival);
                self.crossed(world.graph(), tick, arrival);
            }
        }
        world.budget_mut().pay_deliveries(loads);
        self.answer_letters(world.budget_mut(), tick);
        self.check_level_up(world);
        if day(tick) != day(tick - 1) {
            self.midnight_letters(world);
            self.pay_for_the_day(world);
        }
    }

    /// Pays the crew at midnight for the day that has ended, with the toll
    /// for the crossings of through drivers: see `Budget::end_day`.
    fn pay_for_the_day(&mut self, world: &mut World) {
        let ended = day(world.tick() - 1);
        let (workers, on_time) = self.shifts_on(ended);
        self.left = (0, 0);
        let crossings = self.through_day_ended(ended);
        world
            .budget_mut()
            .end_day(ended, workers, on_time, crossings);
        self.through_new_day(world.tick());
    }

    /// The shifts of the day that is ending, `today`, and how many of
    /// them their worker was on time for. Each shift counts once, on the
    /// day it started, and so does that of someone who left town after it
    /// started.
    fn shifts_on(&self, today: u32) -> (u32, u32) {
        let mut people = self.entities.query::<&Person>();
        let shifts = people.iter().filter_map(|person| person.shift_on(today));
        shifts.fold(self.left, |(workers, on_time), in_time| {
            (workers + 1, on_time + u32::from(in_time))
        })
    }

    /// How long drives to and from work took over the last half day or so,
    /// as a multiple of the time they would take a driver alone on the
    /// roads: the mean of each drive's own multiple, each at most
    /// `MOST_SLOWNESS`, so that a few very slow drives do not outweigh many
    /// that went well. Someone who has looked for a gap to pull out into on
    /// the way to or from work for `STUCK` or longer counts as a drive at
    /// the most, until they get out. `None` until someone has driven.
    fn commute(&self, tick: u64) -> Option<f32> {
        let stuck = self
            .entities
            .query::<&Person>()
            .iter()
            .filter(|person| {
                let (Place::At(here), Some((to, Held::NoGap { since }))) =
                    (&person.place, person.held)
                else {
                    return false;
                };
                person.commutes((*here, to)) && tick.saturating_sub(since) >= ticks(STUCK)
            })
            .count() as f32;
        let drives = self.drives + stuck;
        (drives > 0.0).then(|| (self.slowness + stuck * MOST_SLOWNESS) / drives)
    }

    /// How long the person who has looked longest for a gap to pull out
    /// into has been looking, s. Zero if nobody is waiting.
    pub fn longest_wait_to_pull_out(&self, tick: u64) -> f32 {
        self.entities
            .query::<&Person>()
            .iter()
            .filter_map(|person| match person.held {
                Some((_, Held::NoGap { since })) => Some(tick.saturating_sub(since) as f32 * DT),
                _ => None,
            })
            .fold(0.0, f32::max)
    }

    /// Lets the town grow at once, as far as its roads and jobs allow, until
    /// `people` live there. For setting up a town that has a past.
    pub fn settle(&mut self, graph: &Graph, people: u32) {
        // Nobody is on the roads yet.
        let world = World::new(graph.clone());
        let mut idle = 0;
        while self.census().people < people && idle < 10 {
            let before = self.census().people;
            self.grow(&world, Some(people));
            idle = if self.census().people == before {
                idle + 1
            } else {
                0
            };
        }
    }

    pub fn summary(&self, world: &World) -> Summary {
        let census = self.census();
        Summary {
            day: day(world.tick()),
            clock: clock(world.tick()),
            people: census.people,
            jobs: census.jobs,
            workers: census.workers,
            commute: self.commute(world.tick()),
            happiness: self.happiness,
            growth: self.growth,
            drive_time: (self.drives > 0.0).then(|| self.driven / self.drives),
            most_people: self.most_people,
            moved_out: self.moved_out.len() as u32,
            changed_job: self.changed_job.len() as u32,
        }
    }

    /// The person driving a vehicle.
    pub fn driver(&self, vehicle: Entity) -> Option<Entity> {
        self.driving.get(&vehicle).copied()
    }

    /// The building that covers a point.
    pub fn building_at(&self, point: Vec2) -> Option<Entity> {
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        buildings
            .iter()
            .filter(|(_, building)| building.plot().covers(point, 1.0))
            .map(|(id, building)| (id, building.pos.distance(point)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    }

    /// How happy a person is now, from 0 to 1: as happy as the fun they
    /// last had left them, less what has worn off since, or as happy as a
    /// park near home keeps them. A garden adds to that; noisy work and a
    /// busy fast road near home take away from it.
    pub fn mood(&self, person: &Person, world: &World) -> f32 {
        self.mood_with(person, world, person.fun_left(world.tick()))
    }

    /// How happy a person would be now with `fun` left of the fun they
    /// last had.
    fn mood_with(&self, person: &Person, world: &World, fun: f32) -> f32 {
        let garden = self
            .building(person.home)
            .filter(|home| home.model == Model::SmallResidential)
            .map_or(0.0, |_| GARDEN);
        (self.mood_out(person, world, fun) + garden).clamp(0.0, 1.0)
    }

    /// How happy a person is with `fun` left of the fun they last had.
    fn mood_out(&self, person: &Person, world: &World, fun: f32) -> f32 {
        let Some(home) = self.building(person.home) else {
            return fun;
        };
        let noise = home.work_noise() + self.road_noise(person.home, world) + home.air_pollution;
        fun - noise - commute_cost(person.commute)
    }

    /// How much less happy the loudest fast road that a home hears makes
    /// those who live there now: more the faster and wider it is, and more
    /// the more cars use it. Worked out from the traffic of the moment, as
    /// the world counts it.
    pub fn road_noise(&self, home: Entity, world: &World) -> f32 {
        self.loudest_road(home, world)
            .map_or(0.0, |(_, noise)| noise)
    }

    /// The loudest fast road that a home hears now, and how much less happy
    /// it makes those who live there: see `road_noise`.
    fn loudest_road(&self, home: Entity, world: &World) -> Option<(SegmentId, f32)> {
        let heard = self.entities.get::<&Heard>(home).ok()?;
        let graph = world.graph();
        let noise = |road: SegmentId| {
            let segment = graph.segment(road);
            let cars: f32 = segment.edges().map(|edge| world.flow(edge)).sum();
            let busy = (cars / BUSY_ROAD).min(1.0);
            ROAD_NOISE * loudness(segment) * (EMPTY_ROAD + (1.0 - EMPTY_ROAD) * busy)
        };
        (heard.0.iter().copied())
            .filter(|&road| graph.segment_is_live(road))
            .map(|road| (road, noise(road)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How many people are in a building now.
    fn visitors(&self, building: Entity) -> u32 {
        let mut people = self.entities.query::<&Person>();
        people
            .iter()
            .filter(|person| matches!(person.place, Place::At(at) if at == building))
            .count() as u32
    }

    /// The people who live in a building, in a fixed order.
    pub fn residents(&self, home: Entity) -> Vec<Entity> {
        self.people_where(|person| person.home == home)
    }

    /// The people who work in a building, in a fixed order.
    pub fn workers(&self, building: Entity) -> Vec<Entity> {
        self.people_where(|person| person.work == Some(building))
    }

    /// The people for whom `wanted` holds, in a fixed order.
    fn people_where(&self, wanted: impl Fn(&Person) -> bool) -> Vec<Entity> {
        let mut people = self.entities.query::<(Entity, &Person)>();
        let mut found: Vec<Entity> = (people.iter())
            .filter(|(_, person)| wanted(person))
            .map(|(id, _)| id)
            .collect();
        found.sort();
        found
    }

    /// Live traffic and the trips residents remember on one road.
    pub fn describe_road(&self, world: &World, road: SegmentId) -> Option<String> {
        let graph = world.graph();
        if !graph.segment_is_live(road) {
            return None;
        }
        let lanes: Vec<_> = graph.segment(road).edges().collect();
        let flow: f32 = lanes.iter().map(|&lane| world.flow(lane)).sum();
        let delay = lanes
            .iter()
            .map(|&lane| world.delay(lane))
            .fold(0.0, f32::max);
        let mut tried = 0;
        let mut usual = 0;
        for person in self.entities.query::<&Person>().iter() {
            if person.mind.has_driven(&lanes) {
                tried += 1;
                usual += usize::from(person.mind.usually_takes(&lanes));
            }
        }
        let mut count = 0;
        let mut destinations = std::collections::BTreeMap::new();
        for (vehicle, route) in world
            .entities()
            .query::<(Entity, &crate::vehicle::Route)>()
            .iter()
        {
            if !lanes.contains(&route.edge()) {
                continue;
            }
            count += 1;
            if let Some(person) = self.driver(vehicle)
                && let Ok(person) = self.entities.get::<&Person>(person)
                && let Place::Driving(drive) = &person.place
                && let Some(place) = self.building(drive.to)
            {
                *destinations.entry(place.model.spec().name).or_insert(0) += 1;
            }
        }
        let mut note = format!(
            "Road traffic\n{count} here · {flow:.1} exits/min · {delay:.1} s worst lane delay\n{tried} residents tried it · {usual} use it regularly"
        );
        if let Some((name, n)) = destinations.iter().max_by_key(|(_, n)| **n) {
            note.push_str(&format!("\nMost common destination now · {name} ({n})"));
        }
        Some(note)
    }

    /// One line about a building. `None` if it is not one.
    pub fn describe_building(&self, world: &World, building: Entity) -> Option<String> {
        let Building {
            model,
            places,
            taken,
            noisy_work,
            air_pollution,
            ..
        } = self.building(building)?;
        let spec = model.spec();
        let name = spec.name;
        Some(match spec.kind {
            Kind::Residential => {
                let mut around = String::new();
                if air_pollution > 0.04 {
                    around += " Air pollution nearby.";
                }
                if let Some(work) = noisy_work {
                    let work = work.spec().name.to_lowercase();
                    around += &format!(" A {work} is near: noisy.");
                }
                if self.road_noise(building, world) >= HEARD_ROAD {
                    around += " A busy road is near: noisy.";
                }
                format!("{name}: {taken} of {places} residents.{around}")
            }
            Kind::Office => format!("{name}: {taken} of {places} workers."),
            Kind::Commercial => {
                let shoppers = self.visitors(building);
                format!(
                    "{name}: {taken} of {places} workers · {shoppers} of {} shoppers.",
                    spec.shoppers
                )
            }
            Kind::Production => {
                let mut parts = vec![format!("{name}: {taken} of {places} workers")];
                if !spec.inputs.is_empty() {
                    let ins: Vec<&str> = spec.inputs.iter().map(|r| r.name()).collect();
                    parts.push(format!("takes {}", ins.join(" / ")));
                }
                if let Some(out) = spec.output {
                    parts.push(format!("produces {}", out.name()));
                }
                if model == Model::Farm && air_pollution > 0.04 {
                    parts.push("affected by air pollution".to_string());
                }
                format!("{}.", parts.join(" · "))
            }
        })
    }

    /// Where a person is, and the places they go between.
    pub fn whereabouts(&self, world: &World, person: Entity) -> Option<Whereabouts> {
        let person = self.entities.get::<&Person>(person).ok()?;
        let at = |building: Entity| self.building(building).map(|building| building.pos);
        let home = at(person.home)?;
        let (now, driving) = match &person.place {
            Place::At(building) => (at(*building).unwrap_or(home), None),
            Place::Driving(drive) => {
                let line = world.route_ahead(drive.vehicle);
                let front = line.and_then(|line| line.first().copied());
                (
                    front.unwrap_or(home),
                    at(drive.to).map(|to| (to, drive.vehicle)),
                )
            }
        };
        Some(Whereabouts {
            now,
            home,
            work: person.work.and_then(at),
            driving,
        })
    }

    /// Who a person is, what they are doing, and why they drive the way they
    /// do, a line for each. `None` if there is no such person.
    pub fn describe(&self, world: &World, id: Entity) -> Option<String> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let tick = world.tick();

        let mut lines = Vec::new();
        lines.push(match person.work {
            Some(_) => format!(
                "{}. Works {} to {}.",
                person.name(),
                time(person.shift),
                time(person.shift + WORKDAY)
            ),
            None => format!("{}. Has no job yet.", person.name()),
        });
        lines.push(self.doing(&person, tick, self.held_route_exists(&person, world)));

        let thinking = match &person.place {
            Place::Driving(drive) => {
                if drive.waited >= 1.0 {
                    lines.push(format!("Waited {:.0} s to pull out.", drive.waited));
                }
                Some(drive.thinking)
            }
            Place::At(_) => person.last,
        };

        if let Some(thinking) = thinking {
            let driving = matches!(person.place, Place::Driving(_));
            lines.push(match (thinking.choice, driving) {
                (Choice::New, true) => {
                    "First time on this trip: taking what looks quickest.".to_string()
                }
                (Choice::New, false) => {
                    "Last trip was a first: took what looked quickest.".to_string()
                }
                (Choice::Usual, true) => "Taking the usual way.".to_string(),
                (Choice::Usual, false) => "Last trip: the usual way.".to_string(),
                (Choice::UsualAnyway(saving), _) => format!(
                    "{} the usual way. Another looks {} s quicker: not enough to change a habit.",
                    if driving { "Taking" } else { "Last trip:" },
                    whole(saving)
                ),
                (Choice::Changed(saving), _) => format!(
                    "{} a new way: the usual one has got slow, and this looks {} s quicker.",
                    if driving { "Trying" } else { "Last trip tried" },
                    whole(saving)
                ),
                (Choice::Rerouted, _) => format!(
                    "The usual way is gone. {} another.",
                    if driving { "Trying" } else { "Last trip tried" }
                ),
            });
            lines.push(format!(
                "{} a drive of {} s. On empty roads it takes {} s.",
                if driving { "Expects" } else { "Expected" },
                whole(thinking.expected),
                whole(thinking.empty_roads)
            ));
            lines.push(format!(
                "Had driven {} of the {} roads on the way before.",
                thinking.known, thinking.roads
            ));
        }
        let by_a_park = self
            .building(person.home)
            .is_some_and(|home| home.by_a_park);
        lines.push(
            match self.feeling(&person, world) {
                Feeling::Happy if by_a_park => "Happy: lives by a park.",
                Feeling::Happy => "Happy.",
                Feeling::AllRight => "All right. Would like to go out.",
                Feeling::Leaving => "Bored: has had no fun for days. Moves out if it lasts.",
                Feeling::Bored => "Bored: has had no fun for days.",
            }
            .to_string(),
        );
        if commute_cost(person.commute) > 0.0 {
            lines.push(format!(
                "Unhappy about the drive to work: it took {:.1}× as long as on empty roads.",
                person.commute
            ));
        }
        let remembered = person.mind.delays.values().map(|delay| delay.at(tick));
        let worst = remembered.fold(0.0, f32::max);
        if worst >= 5.0 {
            lines.push(format!(
                "Knows {} roads. Worst hold-up remembered: {} s.",
                person.mind.delays.len(),
                worst.round()
            ));
        }
        Some(lines.join("\n"))
    }

    /// An edit can open or cut the route before the driver tries again.
    fn held_route_exists(&self, person: &Person, world: &World) -> bool {
        let (Place::At(at), Some((to, _))) = (&person.place, person.held) else {
            return true;
        };
        let Some((from, to)) = self.building(*at).zip(self.building(to)) else {
            return false;
        };
        logistics::fast_way(world, from.door, to.door).is_some()
    }

    fn doing(&self, person: &Person, tick: u64, has_route: bool) -> String {
        let kind_of = |building: Entity| self.building(building).map(|building| building.kind);
        let name_of = |building: Entity| match kind_of(building) {
            Some(Kind::Office | Kind::Production) => "work",
            Some(Kind::Commercial) => "commercial",
            _ => "home",
        };
        let building = match &person.place {
            Place::Driving(drive) => return format!("Driving to {}.", name_of(drive.to)),
            Place::At(building) => *building,
        };
        let until = time(clock(person.wake_at.max(tick)));
        match (person.held, kind_of(building)) {
            (Some((to, _)), _) if !has_route => {
                format!("Wants to drive to {}. No road goes there.", name_of(to))
            }
            (Some((to, Held::NoGap { .. })), _) => format!(
                "Wants to drive to {}. Waiting for a gap in the traffic.",
                name_of(to)
            ),
            (Some((to, Held::NoWay)), _) => {
                format!("Route to {} restored. Trying again shortly.", name_of(to))
            }
            (None, Some(Kind::Office | Kind::Production)) => format!("At work until {until}."),
            (None, Some(Kind::Commercial)) if person.work == Some(building) => {
                format!("At work until {until}.")
            }
            (None, Some(Kind::Commercial)) => format!("Shopping until {until}."),
            (None, _) if person.work.is_some() => format!("At home. Leaves for work at {until}."),
            (None, _) => "At home.".to_string(),
        }
    }

    /// How a person feels now. Whether they would like to go out goes by
    /// their mood less their garden, as it does when they decide.
    fn feeling(&self, person: &Person, world: &World) -> Feeling {
        let fun = person.fun_left(world.tick());
        if self.mood_out(person, world, fun) >= WANTS_OUT {
            Feeling::Happy
        } else if self.mood(person, world) >= BORED {
            Feeling::AllRight
        } else if person.bored_since.is_some() {
            Feeling::Leaving
        } else {
            Feeling::Bored
        }
    }

    fn building(&self, id: Entity) -> Option<Building> {
        self.entities.get::<&Building>(id).ok().map(|found| *found)
    }

    fn census(&self) -> Census {
        let mut census = Census::default();
        for building in self.entities.query::<&Building>().iter() {
            match building.kind {
                Kind::Residential => census.homes += 1,
                Kind::Commercial | Kind::Office | Kind::Production => {
                    census.jobs += building.places
                }
            }
        }
        for person in self.entities.query::<&Person>().iter() {
            census.people += 1;
            census.workers += person.work.is_some() as u32;
        }
        census
    }

    /// Whether the shift that each person is bound for is one of theirs:
    /// they have a job, and its shift starts at that step. A save that
    /// says otherwise is damaged. The shift may be days off, for someone
    /// who allows more than a day for a drive through a jam, but not so
    /// far off that a sum with its step could overflow.
    pub(crate) fn shifts_make_sense(&self) -> bool {
        let sound = |person: &Person| match person.bound_for {
            Some(starts) => {
                person.work.is_some()
                    && u32::try_from(starts).is_ok()
                    && starts == person.starts_on(day(starts))
            }
            None => true,
        };
        self.entities.query::<&Person>().iter().all(sound)
    }

    /// A person's time to decide has come.
    fn wake(&mut self, world: &mut World, id: Entity, at: u64) {
        let Ok(person) = self.entities.get::<&Person>(id) else {
            return; // They have left town.
        };
        let Place::At(here) = person.place else {
            return;
        };
        if person.wake_at != at {
            return; // They have made other plans since.
        }
        let (home, work, held) = (person.home, person.work, person.held);
        let tick = world.tick();
        let wants_out = self.mood_out(&person, world, person.fun_left(tick)) < WANTS_OUT;
        drop(person);

        let Some(Building { kind, .. }) = self.building(here) else {
            // Where they were has been pulled down: they are home.
            self.arrive_at(world.graph(), id, home, tick);
            return;
        };
        let at_work = work == Some(here);
        let to = match (held, kind) {
            (Some((to, _)), _) => Some(to),
            (None, Kind::Residential) => work.or_else(|| self.somewhere_out(home, wants_out)),
            (None, Kind::Commercial) if !at_work => Some(home),
            (None, Kind::Office | Kind::Production | Kind::Commercial) => {
                let out = self.somewhere_out(home, wants_out);
                let goes = |&out: &Entity| {
                    self.has_time_to_go_out(world, id, here, out)
                        || self.must_go_out(world, id, out)
                };
                Some(out.filter(goes).unwrap_or(home))
            }
        };
        match to.filter(|&to| to != here && self.entities.contains(to)) {
            Some(to) => self.set_off(world, id, here, to),
            // Nowhere to go: stay in for today.
            None => self.arrive_at(world.graph(), id, here, tick),
        }
    }

    /// Whether someone goes out to `out` after work whether they have the
    /// time or not, and may miss the next shift for it: they have been
    /// bored for `GOES_OUT_BORED_FOR`, as `look_at_people` reckons it,
    /// and the fun to be had there would end it. So nobody moves out
    /// bored for want of the time to go out, and nobody is late for work
    /// over an outing that can wait. Someone kept happy by a park or a
    /// garden is not sent out, and nor is someone whom the noise or the
    /// drive to work would leave bored all the same.
    fn must_go_out(&self, world: &World, id: Entity, out: Entity) -> bool {
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let (Some(since), Some(out)) = (person.bored_since, self.building(out)) else {
            return false;
        };
        let (fun, ..) = outing(out.model);
        world.tick() - since >= ticks(GOES_OUT_BORED_FOR)
            && self.mood_with(&person, world, fun) >= BORED
    }

    /// Whether someone who leaves `here` now has the time to go out to
    /// `out` before their next shift starts: to drive there, stay as long
    /// as people there do at the least, drive home, and drive to work to
    /// be in a little early. For the drives out and home they allow a
    /// guess, so after a jam on the way they go straight home and keep
    /// their hours, until the jam is gone or they have forgotten it.
    fn has_time_to_go_out(&self, world: &World, id: Entity, here: Entity, out: Entity) -> bool {
        let (graph, tick) = (world.graph(), world.tick());
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let (Some(work), Some(place)) = (person.work, self.building(out)) else {
            return true;
        };
        let guess = |from, to| self.guess_with_room(graph, &person.mind, from, to, tick);
        let (_, shortest, _) = outing(place.model);
        let outing = guess(here, out) + shortest + guess(out, person.home);
        let back_at_work = outing + self.allows(graph, &person, work, tick) + EARLY;
        back_at_work <= (person.shift - clock(tick)).rem_euclid(DAY)
    }

    /// Somewhere to have fun for someone who wants to go out: of a few
    /// places with room that they hear of, the nearest to home.
    fn somewhere_out(&mut self, home: Entity, wants_out: bool) -> Option<Entity> {
        if !wants_out {
            return None;
        }
        let home = self.building(home)?.pos;
        let mut inside: HashMap<Entity, u32> = HashMap::new();
        for person in self.entities.query::<&Person>().iter() {
            if let Place::At(at) = person.place {
                *inside.entry(at).or_default() += 1;
            }
        }
        let mut places: Vec<(Entity, Vec2)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .filter(|(id, building)| {
                building.kind == Kind::Commercial
                    && inside.get(id).copied().unwrap_or(0) < building.model.spec().shoppers
            })
            .map(|(id, building)| (id, building.pos))
            .collect();
        if places.is_empty() {
            return None;
        }
        places.sort_by_key(|&(id, _)| id);
        let heard_of = (0..3).map(|_| places[self.rng.below(places.len() as u32) as usize]);
        heard_of
            .min_by(|a, b| a.1.distance(home).total_cmp(&b.1.distance(home)))
            .map(|(id, _)| id)
    }

    /// Puts a person on the road from one building to another, or has them
    /// try again shortly if they cannot go.
    fn set_off(&mut self, world: &mut World, id: Entity, from: Entity, to: Entity) {
        let doors = self.building(from).zip(self.building(to));
        let (from_door, to_door) = doors
            .map(|(from, to)| (from.door, to.door))
            .expect("both stand");
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        let tick = world.tick();
        // Held at the drive, they have set off for this shift already.
        if person.work == Some(to) && person.held.is_none() {
            person.set_out(tick);
        }
        // A driver who is still looking for a gap has been waiting since
        // they first looked.
        let since = match person.held {
            Some((_, Held::NoGap { since })) => since,
            _ => tick,
        };
        let waited = (tick - since) as f32 * DT;
        let chosen = person.mind.choose_live(
            world.graph(),
            from_door,
            to_door,
            (from, to),
            tick,
            |edge| world.delay(edge),
        );
        let started = chosen.ok_or(Held::NoWay).and_then(|(way, thinking)| {
            match world.spawn_way(way.clone(), waited) {
                Ok(vehicle) => Ok((way, thinking, vehicle)),
                Err(_) => Err(Held::NoGap { since }),
            }
        });
        match started {
            Ok((way, thinking, vehicle)) => {
                person.mind.habits.insert((from, to), way.edges);
                person.held = None;
                person.place = Place::Driving(Drive {
                    vehicle,
                    from,
                    to,
                    thinking,
                    waited,
                });
                self.driving.insert(vehicle, id);
            }
            Err(held) => {
                let wait = match held {
                    Held::NoGap { .. } => LOOK_AGAIN,
                    Held::NoWay => TRY_AGAIN,
                };
                let repeated = matches!(held, Held::NoWay)
                    && matches!(person.held, Some((dest, Held::NoWay)) if dest == to)
                    && person.commutes((from, to));
                let to_work = person.work == Some(to);
                person.held = Some((to, held));
                person.wake_at = tick + ticks(wait);
                self.agenda.push(Reverse((person.wake_at, id)));
                if repeated {
                    self.still_no_way(id, to_work, tick);
                }
            }
        }
    }

    /// A vehicle has reached the end of its trip.
    fn arrived(&mut self, graph: &Graph, tick: u64, arrival: &Arrival) {
        let Some(id) = self.driving.remove(&arrival.vehicle) else {
            return;
        };
        let Ok(person) = self.entities.query_one_mut::<&mut Person>(id) else {
            return; // They left town on the way.
        };
        let Place::Driving(drive) = &person.place else {
            return;
        };
        let (trip, thinking) = ((drive.from, drive.to), drive.thinking);
        // The wait at the drive counts: a side street that nobody can pull
        // out of is slow, however fast the drive is once on the road.
        let waited = drive.waited;
        let took = waited + arrival.travel_time;
        // A drive to work that set off once its shift had started is not
        // the drive of the hour that they plan for: it leaves what they
        // allow for the way as it was.
        let late = person.work == Some(trip.1) && person.set_off_late(tick, took);
        let allowed = person.mind.took.get(&trip).copied().filter(|_| late);
        person.mind.learn(graph, trip, arrival, tick);
        if let Some(allowed) = allowed {
            person.mind.took.insert(trip, allowed);
        }
        person.last = Some(thinking);
        // Only a drive that got there makes a shift on time: someone
        // whose car went with its road is put at work, but did not drive
        // there.
        if person.work == Some(trip.1) {
            person.clock_in(tick);
        }
        // Only drives between home and work count: those are what people
        // move to a town for.
        // The drive to work is the one that people write letters about.
        let to_work = person.work == Some(trip.1) && person.home == trip.0;
        let before = person.to_work;
        if to_work {
            person.to_work = Some(took / thinking.alone());
            self.commutes.insert((id, trip.1), took);
        }
        if person.commutes(trip) {
            person.commute = took / thinking.alone();
            self.count_drive(took, thinking.alone());
        }
        if to_work {
            let drove = ToWork {
                took,
                alone: thinking.alone(),
                before,
                at_the_drive: waited > longest_hold_up(graph, arrival),
                late,
            };
            self.drove_to_work(graph, id, drove, tick);
        }
        self.trip_ended(id, tick, true);
        // Mark both origin and destination as having completed a live trip.
        for bldg_id in [trip.0, trip.1] {
            if let Ok(bldg) = self.entities.query_one_mut::<&mut Building>(bldg_id) {
                bldg.has_trip = true;
            }
        }
        self.arrive_at(graph, id, trip.1, tick);
    }

    /// Adds a finished drive to the town's measure of its commutes, from the
    /// time it took and the time it would have taken a driver alone on the
    /// roads, s: the time it took, and how many times as long as alone that
    /// was, at most `MOST_SLOWNESS`.
    fn count_drive(&mut self, took: f32, alone: f32) {
        self.driven += took;
        self.slowness += (took / alone).min(MOST_SLOWNESS);
        self.drives += 1.0;
    }

    /// Puts a person in a building and settles when they next do something.
    /// If the building is gone they are at home instead.
    fn arrive_at(&mut self, graph: &Graph, id: Entity, building: Entity, tick: u64) {
        let home = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .home;
        let (building, kind, model, shoppers) = match self.building(building) {
            Some(found) => (
                building,
                found.kind,
                found.model,
                found.model.spec().shoppers,
            ),
            None => (home, Kind::Residential, Model::SmallResidential, 0),
        };
        let is_work = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .work
            == Some(building);
        let is_shopping = kind == Kind::Commercial && !is_work;
        // Shoppers enjoy commercial visits while there is room.
        let room = is_shopping && self.visitors(building) < shoppers;
        let fun = room.then(|| outing(model));
        // How late they are for the shift they came for, and at home, when
        // they set off for the next one and when it starts.
        let (late, shift) = {
            let person = self.entities.get::<&Person>(id).expect("person exists");
            let work = person.work.filter(|_| kind == Kind::Residential);
            let allows = |work| self.allows(graph, &person, work, tick);
            let shift = work.map(|work| person.next_shift(tick, allows(work)));
            (person.late_by(tick), shift)
        };
        let wake_at = match kind {
            Kind::Commercial if is_shopping => match fun {
                Some((_, shortest, longest)) => tick + ticks(self.rng.between(shortest, longest)),
                None => tick + ticks(2.0 * MINUTE),
            },
            Kind::Office | Kind::Production | Kind::Commercial => {
                let leaving = self.rng.between(0.0, LEAVING_OVER);
                tick + ticks((WORKDAY - late).max(HOUR) + leaving)
            }
            Kind::Residential => match shift {
                Some((sets_off, _)) => sets_off,
                None => next_time(tick, self.rng.between(13.0 * HOUR, 17.0 * HOUR)),
            },
        };
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        person.place = Place::At(building);
        person.held = None;
        person.wake_at = wake_at;
        if let Some((_, starts)) = shift {
            person.bound_for = Some(starts);
        }
        if let Some((fun, ..)) = fun {
            person.fun = fun.max(person.fun_left(tick));
            person.fun_at = tick;
        }
        self.agenda.push(Reverse((wake_at, id)));
    }

    /// How long a person allows for the drive to work: what it took them
    /// lately, or a guess if they have never been.
    fn allows(&self, graph: &Graph, person: &Person, work: Entity, tick: u64) -> f32 {
        match person.mind.took.get(&(person.home, work)) {
            Some(&took) => took,
            None => self.guess_with_room(graph, &person.mind, person.home, work, tick),
        }
    }

    /// How long someone with `mind` allows at step `tick` for a drive that
    /// they do not go by the time of: a guess from the roads as they
    /// remember them now, with room to pull out and in. What they
    /// remember of a jam fades, and a road that is new to them is a road
    /// they do not know, so the guess keeps up with the roads. An hour if
    /// there is no way.
    fn guess_with_room(
        &self,
        graph: &Graph,
        mind: &Mind,
        from: Entity,
        to: Entity,
        tick: u64,
    ) -> f32 {
        self.guessed_drive(graph, mind, from, to, tick)
            .map_or(HOUR, |time| time * 1.2 + 5.0)
    }

    /// How long the drive from one building to another would take, as
    /// someone with `mind` sees the roads at step `tick`, s: a guess that
    /// leaves out pulling out and in and the wait at the drive. `None` if
    /// either is gone or there is no way.
    fn guessed_drive(
        &self,
        graph: &Graph,
        mind: &Mind,
        from: Entity,
        to: Entity,
        tick: u64,
    ) -> Option<f32> {
        let (from, to) = self.building(from).zip(self.building(to))?;
        mind.drive_time(graph, from.door, to.door, tick)
    }

    /// Lets people act on how they are getting on (see `look_at_people`),
    /// finds jobs for those without, and moves people to town if there is
    /// reason to come: into a home with room, or into a new one put up next
    /// to what stands already. Settling, `settle_to` people move in at once,
    /// and nobody acts.
    fn grow(&mut self, world: &World, settle_to: Option<u32>) {
        let (graph, tick) = (world.graph(), world.tick());
        let moods = self.moods(world);
        self.happiness = (!moods.is_empty())
            .then(|| moods.iter().map(|(_, mood)| mood).sum::<f32>() / moods.len() as f32);
        if settle_to.is_none() && !self.deck_enabled {
            self.look_at_people(graph, tick, &moods);
        }
        self.hire(graph, tick);

        // In finite-deck mode, homes never auto-spawn: placed residential
        // buildings rapidly fill with residents so traffic starts immediately.
        if self.deck_enabled {
            let homes = self.with_room(Kind::Residential);
            for (home_id, home) in homes {
                let room = home.places.saturating_sub(home.taken);
                let move_in = room.min(3);
                for _ in 0..move_in {
                    self.move_in(graph, home_id, tick);
                }
            }
            self.hire(graph, tick);
            self.growth = Growth::Growing(Rate {
                for_jobs: 1.0,
                happiness: self.happiness.unwrap_or(NEW_IN_TOWN),
                drives: self.commute(tick).map_or(1.0, drive_share),
            });
            return;
        }

        let census = self.census();
        let free_jobs = census.jobs.saturating_sub(census.workers);

        if free_jobs == 0 {
            self.growth = Growth::NoJobs;
            return;
        }
        // A home that stands with room, or the site for a new one.
        let site = if self.with_room(Kind::Residential).is_empty() {
            // Bigger homes go up more often as the town grows, up to one
            // in two.
            let medium = self.rng.chance((census.people as f32 / 200.0).min(0.5));
            let model = if medium {
                Model::MediumResidential
            } else {
                Model::SmallResidential
            };
            let Some(site) = self.free_site(graph, model) else {
                self.growth = Growth::NoRoom;
                return;
            };
            Some(site)
        } else {
            None
        };
        // The more jobs are open, the happier the town and the quicker its
        // drives, the faster people come.
        let happiness = self.happiness.unwrap_or(NEW_IN_TOWN);
        let rate = Rate {
            for_jobs: (MOVE_IN_A_DAY + MOVE_IN_FOR_A_JOB * free_jobs as f32)
                .min(MOST_MOVE_IN_A_DAY),
            happiness: 0.5 + happiness,
            drives: self.commute(tick).map_or(1.0, drive_share),
        };
        self.growth = if rate.drives < LEAST_SHARE {
            Growth::SlowCommutes
        } else if happiness < BORED {
            Growth::Bored
        } else {
            Growth::Growing(rate)
        };
        if settle_to.is_none() {
            if !matches!(self.growth, Growth::Growing(_)) {
                return;
            }
            // They come two at a time on average.
            let looks_per_day = DAY / (GROW_EVERY as f32 * DT);
            if !self.rng.chance(rate.per_day() / 2.0 / looks_per_day) {
                return;
            }
        }
        let home = match site {
            None => self.nearest_work(graph),
            Some(site) => {
                self.homes_grown += 1;
                self.last_grown = site.pos;
                self.put_up(graph, site)
            }
        };
        let room = self
            .building(home)
            .map_or(0, |home| home.places - home.taken);
        let wanted = settle_to.map_or(u32::MAX, |people| people - census.people);
        let household = (1 + self.rng.below(3)).min(room).min(free_jobs).min(wanted);
        for _ in 0..household {
            self.move_in(graph, home, tick);
        }
        self.hire(graph, tick);
    }

    /// How happy each person is now, in a fixed order.
    fn moods(&self, world: &World) -> Vec<(Entity, f32)> {
        let mut people = self.entities.query::<(Entity, &Person)>();
        let mut moods: Vec<(Entity, f32)> = (people.iter())
            .map(|(id, person)| (id, self.mood(person, world)))
            .collect();
        moods.sort_by_key(|&(id, _)| id);
        moods
    }

    /// The buildings of a kind with room for more people, to live or to
    /// work in, in the order built.
    fn with_room(&self, kind: Kind) -> Vec<(Entity, Building)> {
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let mut found: Vec<(Entity, Building)> = (buildings.iter())
            .filter(|(_, building)| building.kind == kind && building.taken < building.places)
            .map(|(id, building)| (id, *building))
            .collect();
        found.sort_by_key(|&(id, _)| id);
        found
    }

    /// All workplaces (offices, commercial, production) with open jobs, in
    /// the order built.
    fn with_room_jobs(&self) -> Vec<(Entity, Building)> {
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let mut found: Vec<(Entity, Building)> = (buildings.iter())
            .filter(|(_, building)| building.model.has_jobs() && building.taken < building.places)
            .map(|(id, building)| (id, *building))
            .collect();
        found.sort_by_key(|&(id, _)| id);
        found
    }

    /// The home with room nearest work for a newcomer.
    fn nearest_work(&self, graph: &Graph) -> Entity {
        let homes = self.with_room(Kind::Residential);
        let open = self.with_room_jobs();
        let nearest_job = |home: &Building| {
            (open.iter())
                .map(|(_, work)| (work.door, work.pos.distance(home.pos)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let mut near: Vec<(Entity, Door, Door, f32)> = (homes.iter())
            .filter_map(|(id, home)| {
                nearest_job(home).map(|(work, apart)| (*id, home.door, work, apart))
            })
            .collect();
        near.sort_by(|a, b| a.3.total_cmp(&b.3));
        near.truncate(HOMES_LOOKED_AT);
        let empty_roads = |edge| graph.free_flow_time(edge);
        (near.into_iter())
            .map(|(id, home, work, apart)| {
                let time = way_between(graph, home, work, empty_roads).map(|(_, time)| time);
                (id, (time.unwrap_or(f32::INFINITY), apart))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).expect("no NaN"))
            .map_or(homes[0].0, |(id, _)| id)
    }

    /// Adds a person to a home.
    fn move_in(&mut self, graph: &Graph, home: Entity, tick: u64) {
        let person = self.entities.spawn((Person {
            name: self.people_ever + self.rng.below(7),
            home,
            work: None,
            shift: 0.0,
            place: Place::At(home),
            wake_at: 0,
            held: None,
            mind: Mind::default(),
            last: None,
            fun: NEW_IN_TOWN,
            fun_at: tick,
            commute: 1.0,
            to_work: None,
            bored_since: None,
            hired_at: tick,
            bound_for: None,
            marks: [None; 2],
        },));
        self.people_ever += 7;
        self.entities
            .query_one_mut::<&mut Building>(home)
            .expect("home stands")
            .taken += 1;
        self.most_people = self.most_people.max(self.census().people);
        self.arrive_at(graph, person, home, tick);
    }

    /// Gives a job to everyone without one, while there are jobs. Each takes
    /// the one with the quickest drive from home of a few they hear of, so
    /// not all work round the corner. Their hours are those of the place.
    fn hire(&mut self, graph: &Graph, tick: u64) {
        let mut jobless: Vec<Entity> = self
            .entities
            .query::<(Entity, &Person)>()
            .iter()
            .filter(|(_, person)| person.work.is_none())
            .map(|(id, _)| id)
            .collect();
        if !jobless.is_empty() {
            jobless.sort();
            let mut open = self.with_room_jobs();
            for id in jobless {
                if open.is_empty() {
                    break;
                }
                // In progression (deck) mode, give unstaffed workplaces their first
                // worker before piling extra staff into closer workplaces so newly
                // built farms, mines and factories come alive promptly.
                let pick = if self.deck_enabled && open.iter().any(|(_, b)| b.taken == 0) {
                    let empty_indices: Vec<usize> = open
                        .iter()
                        .enumerate()
                        .filter(|(_, (_, b))| b.taken == 0)
                        .map(|(i, _)| i)
                        .collect();
                    let empty_open: Vec<(Entity, Building)> =
                        empty_indices.iter().map(|&i| open[i]).collect();
                    match self.quickest_job(graph, id, &empty_open, tick) {
                        Some((sub, Some(_))) => Some(empty_indices[sub]),
                        _ => self.quickest_job(graph, id, &open, tick).map(|(p, _)| p),
                    }
                } else {
                    self.quickest_job(graph, id, &open, tick).map(|(p, _)| p)
                };
                let Some(pick) = pick else {
                    continue;
                };
                let work = open[pick].0;
                open[pick].1.taken += 1;
                if open[pick].1.taken == open[pick].1.places {
                    open.swap_remove(pick);
                }
                self.take_job(graph, id, work, tick);
            }
        }

        // If every resident already had a job when a new workplace was placed
        // in progression mode, let one worker from a multi-staffed workplace
        // transfer to each newly opened reachable workplace.
        if self.deck_enabled {
            let unstaffed: Vec<(Entity, Building)> = self
                .with_room_jobs()
                .into_iter()
                .filter(|(_, b)| b.taken == 0)
                .collect();
            for (new_work, new_bldg) in unstaffed {
                let donor = self
                    .entities
                    .query::<(Entity, &Person)>()
                    .iter()
                    .filter_map(|(pid, p)| {
                        let old_work = p.work?;
                        let old_bldg = self.building(old_work)?;
                        if old_bldg.taken < 2 {
                            return None;
                        }
                        let home = self.building(p.home)?;
                        let drive = p.mind.drive_time(graph, home.door, new_bldg.door, tick)?;
                        Some((pid, old_work, old_bldg.taken, drive))
                    })
                    .min_by(|a, b| {
                        b.2.cmp(&a.2)
                            .then_with(|| a.3.total_cmp(&b.3))
                            .then_with(|| a.0.cmp(&b.0))
                    });
                if let Some((pid, old_work, _, _)) = donor {
                    if let Ok(old_bldg) = self.entities.query_one_mut::<&mut Building>(old_work) {
                        old_bldg.taken = old_bldg.taken.saturating_sub(1);
                    }
                    self.take_job(graph, pid, new_work, tick);
                }
            }
        }
    }

    /// Of a few of the places of work `open` that someone hears of, the one
    /// with the quickest drive from their home as they know the roads: a
    /// road they have never driven looks slower than it is, and one they
    /// remember as jammed looks jammed. The nearest as the crow flies if
    /// there is no way to any. Gives its place in `open` and the drive, s,
    /// if there is a way. `None` if their home is gone or none is open.
    fn quickest_job(
        &mut self,
        graph: &Graph,
        id: Entity,
        open: &[(Entity, Building)],
        tick: u64,
    ) -> Option<(usize, Option<f32>)> {
        if open.is_empty() {
            return None;
        }
        let mut heard_of: Vec<usize> = (0..JOBS_HEARD_OF)
            .map(|_| self.rng.below(open.len() as u32) as usize)
            .collect();
        heard_of.sort();
        heard_of.dedup();
        let person = self.entities.get::<&Person>(id).ok()?;
        let home = self.building(person.home)?;
        let drive = |index: usize| {
            let work = &open[index].1;
            let time = person.mind.drive_time(graph, home.door, work.door, tick);
            (index, time, work.pos.distance(home.pos))
        };
        let by_time = |time: Option<f32>| time.unwrap_or(f32::INFINITY);
        (heard_of.into_iter())
            .map(drive)
            .min_by(|a, b| {
                (by_time(a.1), a.2)
                    .partial_cmp(&(by_time(b.1), b.2))
                    .expect("no NaN")
            })
            .map(|(index, time, _)| (index, time))
    }

    /// Gives someone a job at `work`, with the hours of the place.
    fn take_job(&mut self, graph: &Graph, id: Entity, work: Entity, tick: u64) {
        let workplace = self
            .entities
            .query_one_mut::<&mut Building>(work)
            .expect("workplace stands");
        workplace.taken += 1;
        let quarters = |hour: f32, spread: u32, rng: &mut Rng| {
            hour * HOUR + rng.below(spread) as f32 * 15.0 * MINUTE
        };
        let shift = match workplace.model {
            // Heavy industry and factories clock in early together.
            Model::SteelMill | Model::CopperFactory | Model::FoodFactory => {
                quarters(6.0, 3, &mut self.rng)
            }
            // Offices have a classic morning commuter peak.
            Model::SmallOffice | Model::MediumOffice | Model::LargeOffice => {
                quarters(7.5, 9, &mut self.rng)
            }
            // Extractors & commercial run spread shifts across the day.
            _ => match self.rng.below(10) {
                0..=6 => quarters(6.5, 13, &mut self.rng),
                7..=8 => quarters(13.0, 9, &mut self.rng),
                _ => quarters(21.0, 9, &mut self.rng),
            },
        };
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        debug_assert!(person.work.is_none(), "quit the old job first");
        person.work = Some(work);
        person.shift = shift;
        person.hired_at = tick;
        // Someone sitting at home now has a shift to get up for.
        if person.at_home() {
            let home = person.home;
            self.arrive_at(graph, id, home, tick);
        }
    }

    /// Sees how people are getting on, and lets them act on it: someone
    /// bored for `MOVES_OUT_AFTER` moves out, and someone whose drive to
    /// work is bad now and then takes a job with a quicker drive. Both wait
    /// until they are at home with nothing keeping them.
    /// `moods` is how happy each is now.
    fn look_at_people(&mut self, graph: &Graph, tick: u64, moods: &[(Entity, f32)]) {
        let a_day_ago = tick.saturating_sub(ticks(DAY));
        self.moved_out.retain(|&at| at > a_day_ago);
        self.changed_job.retain(|&at| at > a_day_ago);

        let (mut leaving, mut looking) = (Vec::new(), Vec::new());
        for &(id, mood) in moods {
            let person = (self.entities)
                .query_one_mut::<&mut Person>(id)
                .expect("person exists");
            person.bored_since = (mood < BORED).then(|| person.bored_since.unwrap_or(tick));
            if !person.at_home() {
                continue;
            }
            let bored_for = person.bored_since.map_or(0, |since| tick - since);
            if bored_for >= ticks(MOVES_OUT_AFTER) {
                leaving.push(id);
            } else if person.drives_badly() && tick - person.hired_at >= ticks(STAYS_IN_A_JOB) {
                looking.push(id);
            }
        }
        for id in leaving {
            self.leave_town(id, tick);
            self.moved_out.push(tick);
        }
        // Each looks now and then, so that a change of job is rare.
        let chance = GROW_EVERY as f32 * DT / LOOKS_FOR_WORK_EVERY;
        for id in looking {
            if self.rng.chance(chance) && self.change_job(graph, id, tick) {
                self.changed_job.push(tick);
            }
        }
    }

    /// Takes a job with a quicker drive from home, if someone hears of one
    /// that looks quicker by `QUICKER_BY` than the drive to their work.
    /// Returns whether they changed.
    fn change_job(&mut self, graph: &Graph, id: Entity, tick: u64) -> bool {
        let Some(old) = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .work
        else {
            return false;
        };
        let open: Vec<(Entity, Building)> = (self.with_room_jobs().into_iter())
            .filter(|&(work, _)| work != old)
            .collect();
        let Some((pick, Some(drive))) = self.quickest_job(graph, id, &open, tick) else {
            return false;
        };
        // Like is weighed with like: the guess at the drive to the job they
        // have, not how it went, since a guess leaves out the wait.
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let now = self.guessed_drive(graph, &person.mind, person.home, old, tick);
        drop(person);
        if drive >= (1.0 - QUICKER_BY) * now.unwrap_or(f32::INFINITY) {
            return false;
        }
        self.quit_job(id, tick);
        self.take_job(graph, id, open[pick].0, tick);
        true
    }

    /// Takes someone out of their job: the place is free for another, and
    /// the trips to it are forgotten, so that its way is not kept as the
    /// usual one and the drive to it no longer weighs on them. How a
    /// shift that started before step `tick` went is kept: see `job_ends`.
    /// A letter they wrote about the drive to it goes.
    fn quit_job(&mut self, id: Entity, tick: u64) {
        self.drop_letter(id);
        let person = (self.entities)
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        person.job_ends(tick);
        let Some(work) = person.work.take() else {
            return;
        };
        self.commutes.remove(&(id, work));
        self.before_edit.remove(&(id, work));
        person.mind.forget_trips(person.home, work);
        // The next drive to work is yet to be measured.
        person.commute = 1.0;
        person.to_work = None;
        if let Ok(work) = self.entities.query_one_mut::<&mut Building>(work) {
            work.taken -= 1;
        }
    }

    /// Takes someone out of town: their job and their place at home are
    /// free for others, and their plans go with them. A car they were
    /// driving drives on to the end of its trip with nobody to arrive.
    /// How their shifts went is kept for the day's pay. A letter they
    /// wrote goes with them.
    fn leave_town(&mut self, id: Entity, tick: u64) {
        self.drop_letter(id);
        let Ok(mut person) = self.entities.remove_one::<Person>(id) else {
            return;
        };
        person.job_ends(tick);
        if let Some(work) = person.work {
            self.commutes.remove(&(id, work));
            self.before_edit.remove(&(id, work));
        }
        if let Some(mark) = person.mark_on(day(tick)) {
            self.left.0 += 1;
            self.left.1 += u32::from(mark.on_time);
        }
        if let Place::Driving(drive) = &person.place {
            self.driving.remove(&drive.vehicle);
        }
        for building in [Some(person.home), person.work].into_iter().flatten() {
            if let Ok(building) = self.entities.query_one_mut::<&mut Building>(building) {
                building.taken -= 1;
            }
        }
        self.entities.despawn(id).expect("person exists");
        self.agenda.retain(|&Reverse((_, who))| who != id);
    }

    fn put_up(&mut self, graph: &Graph, site: Site) -> Entity {
        self.building_changes += 1;
        let spec = site.model.spec();
        let building = self.entities.spawn((
            Building {
                model: site.model,
                kind: spec.kind,
                pos: site.pos,
                facing: site.facing,
                size: site.size,
                door: site.door,
                places: spec.places,
                taken: 0,
                by_a_park: false,
                noisy_work: None,
                air_pollution: 0.0,
                placed_at_level: self.level,
                has_trip: false,
                empty_for: 0.0,
            },
            Heard(Vec::new()),
        ));
        self.look_round(graph);
        building
    }

    /// Works out again what each building has near it: air pollution, noisy
    /// industry and fast roads heard by residential blocks.
    fn look_round(&mut self, graph: &Graph) {
        let mut noisy = Vec::new();
        let mut polluters = Vec::new();
        for building in self.entities.query::<&Building>().iter() {
            let spec = building.model.spec();
            if spec.noise_pollution.0 > 0.0 {
                noisy.push((building.pos, building.model, spec.noise_pollution));
            }
            if spec.air_pollution.0 > 0.0 {
                polluters.push((building.pos, spec.air_pollution));
            }
        }
        let loud: Vec<SegmentId> = (graph.live_segments())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        for (building, heard) in self.entities.query_mut::<(&mut Building, &mut Heard)>() {
            let pos = building.pos;
            building.by_a_park = false;
            building.noisy_work = (noisy.iter())
                .filter(|(at, _, (_, reach))| at.distance(pos) <= *reach)
                .max_by(|a, b| a.2.0.total_cmp(&b.2.0))
                .map(|&(_, model, _)| model);
            building.air_pollution = polluters
                .iter()
                .filter_map(|&(at, (strength, reach))| {
                    let dist = at.distance(pos);
                    (dist > 0.1 && dist <= reach).then(|| strength * (1.0 - dist / reach))
                })
                .sum::<f32>()
                .min(1.0);
            heard.0.clear();
            if building.kind == Kind::Residential {
                heard
                    .0
                    .extend(loud.iter().filter(|&&road| hears(graph, road, pos)));
            }
        }
    }

    /// Closes the places of work that have been empty for `EMPTY_FOR`. The
    /// time adds up only over looks at which the town grows, when people
    /// could have come to work there, and starts again once someone does.
    /// A closed one offers no jobs and makes no noise, and stays closed
    /// until it is pulled down.
    #[allow(dead_code)]
    fn close_empty_work(&mut self, _graph: &Graph) {}

    /// A free site for a home near what stands already, and most likely
    /// near homes with quick drives to work. Of the few it comes across, the
    /// one nearest a building, so that the town grows outwards from what is
    /// there.
    fn free_site(&mut self, graph: &Graph, model: Model) -> Option<Site> {
        let drives = self.measured_drives();
        let mut standing: Vec<(Entity, Vec2, f32)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, building.pos, draw(drives.get(&id).copied())))
            .collect();
        if standing.is_empty() {
            return None;
        }
        standing.sort_by_key(|&(id, ..)| id);
        let from_the_rest = |site: &Site| {
            let apart = standing.iter().map(|(_, pos, _)| pos.distance(site.pos));
            apart.fold(f32::INFINITY, f32::min)
        };
        let draws: Vec<f32> = standing.iter().map(|&(.., draw)| draw).collect();
        let mut found: Vec<Site> = Vec::new();
        for _ in 0..LOT_TRIES {
            let (_, from, _) = standing[self.rng.weighted(&draws)];
            let reach = Vec2::splat(GROWS_WITHIN);
            let point = from - reach + 2.0 * reach * Vec2::new(self.rng.unit(), self.rng.unit());
            let site = self.site_near(graph, point, model);
            found.extend(site.filter(|site| self.problem(graph, site).is_none()));
            if found.len() == LOT_CHOICES {
                break;
            }
        }
        found
            .into_iter()
            .min_by(|a, b| from_the_rest(a).total_cmp(&from_the_rest(b)))
    }

    /// Hands on what people knew of lanes that were taken away to the lanes
    /// in their place, if there are any: see `Mind::hand_on`.
    /// Only the lanes of `dead`, the roads one change took away, are handed
    /// on, and only to lanes of `born`, the roads that change put in: a
    /// road pulled up and then drawn again is a new road.
    fn hand_on_lanes(&mut self, graph: &Graph, dead: &[SegmentId], born: &[SegmentId]) {
        let in_place: BTreeMap<EdgeId, Vec<EdgeId>> = (dead.iter())
            .flat_map(|&road| graph.segment(road).edges())
            .map(|lane| (lane, graph.lanes_in_place_of(lane)))
            .filter(|(_, lanes)| {
                let born_with = |lane: &EdgeId| born.contains(&graph.edge(*lane).segment);
                !lanes.is_empty() && lanes.iter().all(born_with)
            })
            .collect();
        if in_place.is_empty() {
            return;
        }
        for person in self.entities.query_mut::<&mut Person>() {
            person.mind.hand_on(&in_place);
        }
        self.through_hand_on(&in_place);
    }

    /// For each home, how many times as long as alone the drives to work of
    /// those who live there take on average. Only those who have driven to
    /// work count: until then a newcomer's drive would look as quick as
    /// alone.
    fn measured_drives(&self) -> HashMap<Entity, f32> {
        let mut drives: HashMap<Entity, (f32, u32)> = HashMap::new();
        for person in self.entities.query::<&Person>().iter() {
            if person.commute_measured() {
                let (sum, count) = drives.entry(person.home).or_default();
                *sum += person.commute;
                *count += 1;
            }
        }
        drives
            .into_iter()
            .map(|(home, (sum, count))| (home, sum / count as f32))
            .collect()
    }

    /// Drivers whose car went off the road, with its road or by the Clear
    /// tool, walk the rest of the way. Through drivers and freight let go of
    /// theirs.
    fn cars_gone(&mut self, world: &World) {
        let graph = world.graph();
        let tick = world.tick();
        let mut on_foot: Vec<(Entity, Entity)> = self
            .driving
            .iter()
            .filter(|&(&vehicle, _)| !world.entities().contains(vehicle))
            .map(|(&vehicle, &person)| (vehicle, person))
            .collect();
        on_foot.sort();
        for (vehicle, id) in on_foot {
            self.driving.remove(&vehicle);
            let to = match self
                .entities
                .get::<&Person>(id)
                .map(|person| person.place.clone())
            {
                Ok(Place::Driving(drive)) => drive.to,
                _ => continue,
            };
            self.trip_ended(id, tick, false);
            self.arrive_at(graph, id, to, tick);
        }
        self.through_cars_gone(world);
        self.freight_cars_gone(world);
    }

    /// Fits the town to roads that have just changed.
    fn roads_changed(&mut self, world: &World) {
        let graph = world.graph();
        let tick = world.tick();
        for (dead, born) in world.settled_since(self.road_changes) {
            self.hand_on_lanes(graph, dead, born);
        }
        self.road_changes = world.road_changes();

        self.cars_gone(world);

        let buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, *building))
            .collect();
        for (id, building) in buildings {
            // Road edits make room for themselves first (see
            // `make_room_for_roads`); this catches any that do not.
            if building.plot().run_over(graph, graph.live_segments()) {
                self.pull_down(graph, id, tick);
            } else if !graph.segment_is_live(building.door.segment) {
                // Its road went. If another is in its place the drive leads
                // to that one. If not, the building waits for a road.
                let reach = door_reach(building.model);
                if let Some((segment, along)) = graph.nearest_segment(building.pos, reach) {
                    let kerb = graph.segment(segment).centre.point_at(along);
                    let found = self
                        .entities
                        .query_one_mut::<&mut Building>(id)
                        .expect("building stands");
                    found.door = Door { segment, along };
                    found.facing = (kerb - building.pos).normalize_or(building.facing);
                    self.building_changes += 1;
                }
            }
        }

        // Roads that came or went may be heard, or no longer, from homes.
        self.look_round(graph);
    }

    /// Takes a building away. When the finite deck is active, returns the
    /// building to the player's deck so it can be relocated freely.
    fn pull_down(&mut self, graph: &Graph, id: Entity, tick: u64) {
        let model = self.building(id).map(|b| b.model);
        let people: Vec<(Entity, bool)> = self
            .entities
            .query::<(Entity, &Person)>()
            .iter()
            .filter(|(_, person)| person.home == id || person.work == Some(id))
            .map(|(person_id, person)| (person_id, person.home == id))
            .collect();
        for (person_id, lives_here) in people {
            if lives_here {
                self.leave_town(person_id, tick);
            } else {
                self.quit_job(person_id, tick);
            }
        }
        self.freight.remove_building(id);
        self.entities.despawn(id).expect("building stands");
        if self.deck_enabled
            && let Some(model) = model
        {
            self.deck[model.index()] += 1;
        }
        self.building_changes += 1;
        self.look_round(graph);
    }
}

/// The sites straight back from a building's road that it could be
/// pushed to, nearest first, in steps of `PUSH_STEP`: from as much as
/// its road is now wider than it was, in `graph`, to `MOST_PUSH` more.
/// Its door is on the road that is in the place of its road now, the
/// same one or one built along the same line. None if there is no
/// such road.
fn pushed_back<'a>(graph: &'a Graph, building: &'a Building) -> impl Iterator<Item = Site> + 'a {
    // A road that went is still in the graph, to look up.
    let was = graph.segment(building.door.segment);
    let kerb = was.centre.point_at(building.door.along);
    let now = graph.nearest_segment(kerb, 0.5).map(|(road, _)| road);
    let wider = now.map_or(0.0, |now| {
        let half_width = |road: SegmentId| graph.segment(road).lanes().half_width();
        (half_width(now) - was.lanes().half_width()).max(0.0)
    });
    let steps = (MOST_PUSH / PUSH_STEP) as usize;
    now.into_iter().flat_map(move |now| {
        (0..=steps).map(move |step| {
            let pos = building.pos - building.facing * (wider + step as f32 * PUSH_STEP);
            let (along, _) = graph.segment(now).centre.nearest(pos);
            Site {
                pos,
                door: Door {
                    segment: now,
                    along,
                },
                ..building.site()
            }
        })
    })
}

/// Candidate site for `model` at a specific `(width, depth)` footprint.
fn site_with_size(graph: &Graph, point: Vec2, model: Model, size: Vec2) -> Option<Site> {
    let setback = |half_width: f32| half_width + PAVEMENT + size.y / 2.0;
    let reach = |half_width: f32| setback(half_width) + size.y / 2.0 + SITE_REACH;
    let widest = MOST_LANES as f32 * LANE_WIDTH;
    let (segment, along) = graph.nearest_segment(point, reach(widest))?;
    let half_width = graph.segment(segment).lanes().half_width();
    let road = &graph.segment(segment).centre;
    if road.point_at(along).distance(point) > reach(half_width) {
        return None;
    }
    let setback = setback(half_width);
    let (from_start, from_end) = graph.setbacks(segment);
    let margin = size.x / 2.0 + 1.0;
    let (first, last) = (from_start + margin, road.length() - from_end - margin);
    let along = ((along / SITE_STEP).round() * SITE_STEP).clamp(first.min(last), last.max(first));
    let (kerb, across) = (road.point_at(along), road.direction_at(along).perp());
    let side = if (point - kerb).dot(across) < 0.0 {
        -1.0
    } else {
        1.0
    };
    Some(Site {
        model,
        pos: kerb + across * side * setback,
        facing: -across * side,
        size,
        door: Door { segment, along },
    })
}

/// Why `plot` has no room: locked map tile, terrain rule (fertile/mountain/
/// water), dry land check, a road on it, or another building too close.
fn no_room(
    graph: &Graph,
    model: Model,
    plot: &Plot,
    mut others: impl Iterator<Item = Plot>,
) -> Option<NoSite> {
    let terrain = graph.terrain();
    let span = plot.half.x.max(plot.half.y) * 2.0;
    if !terrain.tiles.footprint_unlocked(plot.pos, span) {
        return Some(NoSite::LockedTile);
    }
    if !terrain.is_flat() {
        let corners = [
            (0.0, 0.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ];
        for (across, back) in corners {
            match terrain.ground_at(plot.point(across, back)) {
                Ground::Land => {}
                Ground::Water => return Some(NoSite::Water),
                Ground::Rock => return Some(NoSite::Rock),
            }
        }
    }
    match model.spec().placement {
        Placement::DryLand => {}
        Placement::Fertile => {
            if !terrain.is_fertile(plot.pos, span) {
                return Some(NoSite::NeedsFertile);
            }
        }
        Placement::NearMountain => {
            if !terrain.near_mountain(plot.pos, span, MOUNTAIN_REACH) {
                return Some(NoSite::NeedsMountain);
            }
        }
        Placement::NearWater => {
            if !terrain.near_water(plot.pos, span, WATER_REACH) {
                return Some(NoSite::NeedsWater);
            }
        }
    }
    if plot.on_a_road(graph, KERB_CLEARANCE) {
        return Some(NoSite::Road);
    }
    let crowded = others.any(|other| plot.crowds(&other, GAP));
    crowded.then_some(NoSite::Building)
}

/// How far from the middle of a building of `model` its road may be.
fn door_reach(model: Model) -> f32 {
    MAX_LANES as f32 * LANE_WIDTH + PAVEMENT + model.size().y / 2.0 + 4.0
}

/// A town for the demo map: work in the middle, two blocks to go out in,
/// homes round them, and the first few hundred people already moved in:
/// nearly as many as there are jobs, so that it is busy enough to jam.
pub fn demo(graph: &Graph) -> Town {
    const BLOCK: f32 = 150.0;
    let mut town = Town::new();
    for column in 0..5 {
        for row in 0..5 {
            let models = match (column, row) {
                (2, 1..=3) | (1 | 3, 2) => {
                    [Model::SmallOffice, Model::MediumOffice, Model::SmallOffice]
                }
                (1, 1) | (3, 3) => [
                    Model::SmallCommercial,
                    Model::MediumCommercial,
                    Model::SmallCommercial,
                ],
                _ => continue,
            };
            // Three along each side of the block.
            let middle = (Vec2::new(column as f32, row as f32) + 0.5) * BLOCK;
            for side in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                for (place, model) in models.into_iter().enumerate() {
                    let along = (place as f32 - 1.0) * 36.0;
                    let point = middle + side * (BLOCK / 2.0 - 12.0) + side.perp() * along;
                    let site = town.site_near(graph, point, model).expect("a road is near");
                    if town.problem(graph, &site).is_none() {
                        town.put_up(graph, site);
                    }
                }
            }
        }
    }
    town.settle(graph, 310);
    town.unlock_everything();
    town
}

/// The starting city on `maps::hamlet` or a made-up map: begins at City
/// Level 1 with no buildings and the fixed Level 1 building deck ready to
/// place.
pub fn hamlet() -> Town {
    let mut town = Town::new();
    town.init_level_one_deck();
    town
}

#[derive(Clone, Copy, Debug, Default)]
struct Census {
    people: u32,
    workers: u32,
    jobs: u32,
    /// Buildings with homes in them.
    homes: u32,
}

/// What drives to and from work that take `commute` times as long as alone
/// make of the town's growth: all of it up to `BEARABLE_COMMUTE`, falling
/// smoothly to none at `SLOW_COMMUTE`.
fn drive_share(commute: f32) -> f32 {
    let over = (commute - BEARABLE_COMMUTE) / (SLOW_COMMUTE - BEARABLE_COMMUTE);
    let over = over.clamp(0.0, 1.0);
    1.0 - over * over * (3.0 - 2.0 * over)
}

/// How strongly a building draws new homes to go up near it, from how many
/// times as long as alone the drives to work from it take: 1 for drives as
/// quick as alone, `LEAST_DRAW` for `SLOW_COMMUTE` and slower. One with no
/// drives measured draws as one whose drives are just bearable.
fn draw(commute: Option<f32>) -> f32 {
    let commute = commute.unwrap_or(BEARABLE_COMMUTE);
    let quick = ((SLOW_COMMUTE - commute) / (SLOW_COMMUTE - 1.0)).clamp(0.0, 1.0);
    LEAST_DRAW + (1.0 - LEAST_DRAW) * quick * quick
}

/// How much less happy a drive to or from work that takes `commute` times
/// as long as alone on the roads makes someone.
fn commute_cost(commute: f32) -> f32 {
    ((commute - BEARABLE_COMMUTE) * COMMUTE_COST).clamp(0.0, MOST_COMMUTE_COST)
}

/// How much noise a building of `model` makes and how far it reaches, m.
fn work_noise(model: Model) -> Option<(f32, f32)> {
    let (strength, reach) = model.spec().noise_pollution;
    (strength > 0.0).then_some((strength, reach))
}

/// How far what a building of `model` radiates (air or noise pollution), m.
pub fn reach(model: Model) -> f32 {
    let spec = model.spec();
    spec.air_pollution.1.max(spec.noise_pollution.1)
}

/// How loud a road is for its speed and its lanes, from 0 for a street at
/// `QUIET_SPEED` or slower to 1 for a boulevard. Its traffic makes it
/// louder still: see `Town::road_noise`.
fn loudness(road: &Segment) -> f32 {
    let kmh = road.speed_limit * 3.6;
    let fast = ((kmh - QUIET_SPEED) / (LOUD_SPEED - QUIET_SPEED)).clamp(0.0, 1.0);
    let lanes = road.edges().count() as f32 / LOUD_LANES;
    fast * lanes.min(1.0)
}

/// How loud the loudest of `roads` that can be heard from `pos` is: see
/// `loudness`.
fn loudest(graph: &Graph, roads: &[SegmentId], pos: Vec2) -> f32 {
    (roads.iter().copied())
        .filter(|&road| hears(graph, road, pos))
        .map(|road| loudness(graph.segment(road)))
        .fold(0.0, f32::max)
}

/// Whether a road can be heard from `pos`: whether its kerb is within
/// `ROAD_REACH`.
fn hears(graph: &Graph, road: SegmentId, pos: Vec2) -> bool {
    let road = graph.segment(road);
    let reach = road.lanes().half_width() + ROAD_REACH;
    road.centre.nearest_within(pos, reach).is_some()
}

/// The time that one lane of a drive cost beyond driving it at the speed
/// limit, s.
fn hold_up(graph: &Graph, leg: &Leg) -> f32 {
    (leg.seconds - leg.share * graph.free_flow_time(leg.edge)).max(0.0)
}

/// The most time that any one lane of a drive cost in that way, s.
fn longest_hold_up(graph: &Graph, arrival: &Arrival) -> f32 {
    let lost = |leg| hold_up(graph, leg);
    arrival.legs.iter().map(lost).fold(0.0, f32::max)
}

/// Time of day at a step, as seconds since midnight.
fn clock(tick: u64) -> f32 {
    ((tick as f64 * DT as f64 + DAWN as f64) % DAY as f64) as f32
}

/// The day a step is in, counting from 1.
fn day(tick: u64) -> u32 {
    ((tick as f64 * DT as f64 + DAWN as f64) / DAY as f64) as u32 + 1
}

/// The step at which it is `time_of_day` on day `day_wanted`, counting as
/// `day` does. The first step, if that is before the town began.
fn step_at(day_wanted: u32, time_of_day: f32) -> u64 {
    let seconds = (day_wanted - 1) as f64 * DAY as f64 + (time_of_day - DAWN) as f64;
    (seconds / DT as f64).round().max(0.0) as u64
}

/// How long after the start of a shift at `shift` into the day a step is,
/// s: below zero before it. The start is the nearest one, so never more
/// than half a day off.
fn lateness(tick: u64, shift: f32) -> f32 {
    (clock(tick) - shift + DAY / 2.0).rem_euclid(DAY) - DAY / 2.0
}

/// Whether a road built at step `at` is still new at step `tick`.
fn is_new(at: u64, tick: u64) -> bool {
    (tick.saturating_sub(at) as f32 * DT) < NEW_FOR
}

fn ticks(seconds: f32) -> u64 {
    (seconds / DT).round().max(1.0) as u64
}

/// The fun to be had at a place of leisure, from 0 to 1, and the shortest
/// and the longest stay there, s.
fn outing(model: Model) -> (f32, f32, f32) {
    match model {
        Model::LargeCommercial => (1.0, 1.0 * HOUR, 2.0 * HOUR),
        Model::MediumCommercial => (0.92, 0.75 * HOUR, 1.5 * HOUR),
        _ => (0.85, 0.5 * HOUR, HOUR),
    }
}

/// The first step after `tick` at which it is `time_of_day`.
fn next_time(tick: u64, time_of_day: f32) -> u64 {
    let wait = (time_of_day - clock(tick)).rem_euclid(DAY);
    tick + ticks(if wait < 1.0 { wait + DAY } else { wait })
}

/// A length of time in whole seconds, as the town tells it: no drive
/// takes 0 s.
fn whole(seconds: f32) -> f32 {
    seconds.round().max(1.0)
}

/// A time of day as it shows on a clock.
pub fn time(seconds: f32) -> String {
    let minutes = (seconds.rem_euclid(DAY) / MINUTE).round() as u32 % (24 * 60);
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::graph::{Edit, Lanes, NodeId};
    use crate::maps;
    use crate::upgrade;
    use crate::vehicle::Leg;

    /// Distance from the middle of a road to the middle of a small building
    /// on it, m.
    const SETBACK: f32 = LANE_WIDTH + PAVEMENT + BUILDING_SIZE / 2.0;

    /// A street 300 m long from the origin east, with nothing on it.
    pub(super) fn street() -> Graph {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        graph.add_road(west, east, 10.0);
        graph
    }

    /// Puts up a building beside the road nearest a point.
    pub(super) fn put(town: &mut Town, graph: &Graph, x: f32, y: f32, model: Model) -> Entity {
        let site = town.site_near(graph, Vec2::new(x, y), model).unwrap();
        town.place(graph, site).unwrap()
    }

    /// That street with cottages along its north side and workshops along
    /// its south side, and people moved in.
    pub(super) fn street_town() -> (World, Town) {
        let graph = street();
        let mut town = Town::new();
        for place in 0..7 {
            put(
                &mut town,
                &graph,
                40.0 + 36.0 * place as f32,
                -12.0,
                Model::SmallResidential,
            );
        }
        for place in 0..4 {
            put(
                &mut town,
                &graph,
                60.0 + 60.0 * place as f32,
                12.0,
                Model::SmallOffice,
            );
        }
        town.end_stroke();
        town.settle(&graph, 16);
        (World::new(graph), town)
    }

    fn buildings(town: &Town) -> Vec<Building> {
        let mut buildings = town.entities.query::<&Building>();
        buildings.iter().copied().collect()
    }

    fn people(town: &Town) -> Vec<Person> {
        let mut people = town.entities.query::<&Person>();
        people.iter().cloned().collect()
    }

    fn run_until(town: &mut Town, world: &mut World, day_wanted: u32, time_of_day: f32) {
        while day(world.tick()) < day_wanted || clock(world.tick()) < time_of_day {
            town.step(world);
        }
    }

    #[test]
    fn the_town_counts_the_homes_it_puts_up_by_itself() {
        let graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 100.0, -12.0, Model::SmallOffice);
        put(&mut town, &graph, 60.0, 12.0, Model::SmallResidential);
        town.end_stroke();
        assert_eq!(town.homes_grown().0, 0);

        town.settle(&graph, 20);
        let homes: Vec<Building> = buildings(&town)
            .into_iter()
            .filter(|building| building.kind == Kind::Residential)
            .collect();
        let (grown, last) = town.homes_grown();
        // Every home but the one put up by hand.
        assert!(grown > 0);
        assert_eq!(grown as usize, homes.len() - 1);
        assert!(homes.iter().any(|home| home.pos == last));
    }

    #[test]
    fn buildings_keep_to_dry_land() {
        let graph = maps::demo_country();
        let terrain = graph.terrain();
        let mut town = demo(&graph);
        assert!(buildings(&town).len() > 60);
        for building in buildings(&town) {
            for (across, back) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let corner = building.plot().point(across, back);
                assert_eq!(terrain.ground_at(corner), Ground::Land, "{building:?}");
            }
        }

        // Where the southern road crosses the river, nothing can stand
        // beside it.
        let beside = |x: f32| Vec2::new(x, 750.0 + SETBACK);
        let wet = (0..750)
            .map(|x| beside(x as f32))
            .find(|&point| terrain.ground_at(point) == Ground::Water)
            .expect("the road crosses the river");
        let site = town
            .site_near(&graph, wet, Model::SmallResidential)
            .unwrap();
        assert_eq!(town.problem(&graph, &site), Some(NoSite::Water));
        assert_eq!(town.place(&graph, site), Err(NoSite::Water));
        assert_eq!(NoSite::Water.to_string(), "Buildings need dry land.");
    }

    #[test]
    fn buildings_stand_back_from_a_wide_road_by_its_width() {
        // A boulevard, three lanes each way, 300 m east from the origin.
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        let curve = Bezier::straight(Vec2::ZERO, Vec2::new(300.0, 0.0));
        let boulevard = graph.add_segment_with(west, east, curve, 14.0, Lanes::two_way(3));
        let mut town = Town::new();
        let half_width = 3.0 * LANE_WIDTH;

        let site = town
            .site_near(&graph, Vec2::new(100.0, 30.0), Model::SmallResidential)
            .unwrap();
        assert_eq!(site.door.segment, boulevard);
        let depth = Model::SmallResidential.size().y;
        let setback = half_width + PAVEMENT + depth / 2.0;
        assert!((site.pos - Vec2::new(100.0, setback)).length() < 0.01);
        assert_eq!(town.problem(&graph, &site), None);
        // A building on the outer lanes would be refused.
        let on_it = Site {
            pos: Vec2::new(150.0, half_width + depth / 2.0 - 1.0),
            ..site
        };
        assert_eq!(town.problem(&graph, &on_it), Some(NoSite::Road));

        // One that stood beside a street comes down when the street is made
        // into a boulevard in its place.
        let mut world = World::new(street());
        let cottage = put(
            &mut town,
            world.graph(),
            200.0,
            12.0,
            Model::SmallResidential,
        );
        town.end_stroke();
        world.edit(|graph| {
            let (from, to) = (graph.add_node(0.0, 1.0), graph.add_node(300.0, 1.0));
            let curve = Bezier::straight(Vec2::new(0.0, 1.0), Vec2::new(300.0, 1.0));
            let segment = graph.add_segment_with(from, to, curve, 14.0, Lanes::two_way(3));
            let edit = Edit {
                added_nodes: vec![from, to],
                added_segments: vec![segment],
                ..Edit::default()
            };
            (edit, ())
        });
        town.roads_changed(&world);
        assert_eq!(town.building(cottage), None);
    }

    #[test]
    fn undoing_a_move_never_overlaps_a_home_that_grew_in_its_place() {
        let graph = street();
        let mut town = Town::new();
        let id = put(&mut town, &graph, 80.0, 12.0, Model::SmallResidential);
        town.end_stroke();
        let old = town.building(id).unwrap().site();
        assert!(town.relocate(&graph, id, Vec2::new(140.0, 12.0)));
        town.end_stroke();
        let grown = town.put_up(&graph, old);
        assert!(!town.undo(&graph, 0));
        assert_eq!(town.standing_at(&old), Some(grown));
        town.pull_down(&graph, grown, 0);
        assert!(town.undo(&graph, 0));
        assert_eq!(town.standing_at(&old), Some(id));
    }

    #[test]
    fn a_building_is_put_beside_the_nearest_road_and_can_be_taken_back() {
        let graph = street();
        let mut town = Town::new();
        // Too far from the street to be put on it.
        assert_eq!(
            town.site_near(&graph, Vec2::new(150.0, 80.0), Model::SmallResidential),
            None
        );

        // It goes on the side of the street that the pointer is on, facing it.
        let site = town
            .site_near(&graph, Vec2::new(100.3, 30.0), Model::SteelMill)
            .unwrap();
        let depth = Model::SteelMill.size().y;
        assert_eq!(
            site.pos,
            Vec2::new(100.0, LANE_WIDTH + PAVEMENT + depth / 2.0)
        );
        assert_eq!(site.facing, Vec2::new(0.0, -1.0));
        assert_eq!(site.door.along, 100.0);
        let factory = town.place(&graph, site).unwrap();
        assert_eq!(town.building(factory).unwrap().places, 12);

        // Nothing goes where it stands, nor right up against it.
        let beside = town
            .site_near(&graph, Vec2::new(149.0, 12.0), Model::SmallResidential)
            .unwrap();
        assert_eq!(town.problem(&graph, &beside), Some(NoSite::Building));
        let clear = town
            .site_near(&graph, Vec2::new(151.0, 12.0), Model::SmallResidential)
            .unwrap();
        assert_eq!(town.problem(&graph, &clear), None);
        // The other side of the street is free.
        let cottage = put(&mut town, &graph, 100.0, -12.0, Model::SmallResidential);
        let home_setback = LANE_WIDTH + PAVEMENT + Model::SmallResidential.size().y / 2.0;
        assert_eq!(
            town.building_at(Vec2::new(100.0, -home_setback)),
            Some(cottage)
        );
        // At the end of the street it keeps clear of the junction.
        let end = town
            .site_near(&graph, Vec2::new(-20.0, 12.0), Model::SmallResidential)
            .unwrap();
        assert!(
            end.door.along >= Model::SmallResidential.size().x / 2.0,
            "{end:?}"
        );
        assert_eq!(town.problem(&graph, &end), None);

        // One stroke, taken back and done again as one.
        assert!(town.end_stroke() && !town.end_stroke());
        assert!(town.undo(&graph, 0) && !town.undo(&graph, 0));
        assert_eq!(buildings(&town).len(), 0);
        assert!(town.redo(&graph, 0) && !town.redo(&graph, 0));
        assert_eq!(buildings(&town).len(), 2);

        // Pulled down by hand, and back again.
        let factory = town.building_at(site.pos).unwrap();
        assert!(town.remove(&graph, factory, 0) && !town.remove(&graph, factory, 0));
        assert!(town.end_stroke());
        assert_eq!(town.building_at(site.pos), None);
        assert!(town.undo(&graph, 0));
        let back = town.building_at(site.pos).unwrap();
        assert_eq!(town.building(back).unwrap().model, Model::SteelMill);
    }

    #[test]
    fn buildings_stand_beside_a_road_facing_it_and_apart() {
        let graph = maps::demo();
        let town = demo(&graph);
        let buildings = buildings(&town);
        let census = town.census();
        assert!(census.people >= 240, "{} people", census.people);
        assert!(census.jobs >= census.workers && census.workers > 200);
        assert!(
            buildings
                .iter()
                .any(|building| building.kind == Kind::Commercial)
        );

        for (index, building) in buildings.iter().enumerate() {
            let size = building.model.size();
            let setback = LANE_WIDTH + PAVEMENT + size.y / 2.0;
            let road = &graph.segment(building.door.segment).centre;
            let kerb = road.point_at(building.door.along);
            assert!((kerb.distance(building.pos) - setback).abs() < 0.01);
            assert!((building.facing - (kerb - building.pos) / setback).length() < 0.01);
            // Clear of the junctions at both ends of its road.
            let (from_start, from_end) = graph.setbacks(building.door.segment);
            assert!(building.door.along - size.x / 2.0 > from_start);
            assert!(building.door.along + size.x / 2.0 < road.length() - from_end);
            assert!(!building.plot().on_a_road(&graph, 0.0));
            for other in &buildings[index + 1..] {
                let crowded = building.plot().crowds(&other.plot(), GAP - 0.01);
                assert!(!crowded, "{building:?} and {other:?}");
            }
        }
        // The figures on the buildings match the people.
        let people = people(&town);
        let residents: u32 = buildings
            .iter()
            .filter(|building| building.kind == Kind::Residential)
            .map(|building| building.taken)
            .sum();
        let filled: u32 = buildings
            .iter()
            .filter(|building| building.model.has_jobs())
            .map(|building| {
                assert!(building.taken <= building.places);
                building.taken
            })
            .sum();
        assert_eq!(residents as usize, people.len());
        assert_eq!(filled, census.workers);
    }

    #[test]
    fn homes_go_up_by_themselves_where_there_are_jobs_to_move_here_for() {
        let graph = street();
        let mut town = Town::new();
        town.settle(&graph, 10);
        assert_eq!(buildings(&town).len(), 0);
        assert_eq!(town.growth, Growth::NoJobs);

        // Jobs: homes go up near them, until every job is taken.
        let workshop = put(&mut town, &graph, 150.0, 12.0, Model::SmallOffice);
        town.settle(&graph, 10);
        let census = town.census();
        assert_eq!((census.people, census.workers, census.jobs), (4, 4, 4));
        assert_eq!(town.growth, Growth::NoJobs);
        assert_eq!(
            town.growth.to_string(),
            "Not growing: build a place of work"
        );
        let work = town.building(workshop).unwrap().pos;
        for home in buildings(&town)
            .iter()
            .filter(|building| building.kind == Kind::Residential)
        {
            assert!(home.pos.distance(work) < 2.0 * GROWS_WITHIN, "{home:?}");
        }

        // A home put up by hand fills before another goes up.
        let flats = put(&mut town, &graph, 250.0, -12.0, Model::LargeResidential);
        put(&mut town, &graph, 60.0, 12.0, Model::MediumOffice);
        let homes = town.census().homes;
        town.settle(&graph, 20);
        assert_eq!(town.census().homes, homes);
        assert!(town.building(flats).unwrap().taken >= 4);
    }

    #[test]
    fn the_more_jobs_are_open_the_faster_people_move_in() {
        let grown = |factory: bool| {
            let (mut world, mut town) = street_town();
            world.edit(|graph| {
                let east = NodeId(1);
                let far = graph.add_node(700.0, 0.0);
                let (lane, _) = graph.add_road(east, far, 10.0);
                let edit = Edit {
                    added_nodes: vec![far],
                    added_segments: vec![graph.edge(lane).segment],
                    ..Edit::default()
                };
                (edit, ())
            });
            // A few jobs are open either way.
            put(&mut town, world.graph(), 620.0, 30.0, Model::SmallOffice);
            if factory {
                put(&mut town, world.graph(), 420.0, 30.0, Model::LargeOffice);
            }
            // There are homes to move into: no waiting for one to go up.
            put(
                &mut town,
                world.graph(),
                420.0,
                -20.0,
                Model::LargeResidential,
            );
            put(
                &mut town,
                world.graph(),
                520.0,
                -20.0,
                Model::LargeResidential,
            );
            run_until(&mut town, &mut world, 1, 20.0 * HOUR);
            town.census().people
        };
        let (few, many) = (grown(false), grown(true));
        assert!(few > 16 && many >= few + 3, "{few} then {many}");
    }

    #[test]
    fn a_long_drive_to_work_makes_people_less_happy_and_the_town_grow_slower() {
        // A drive a little slower than alone costs nothing; a longer one
        // costs more the longer it is, up to a limit.
        assert_eq!(commute_cost(1.0), 0.0);
        assert_eq!(commute_cost(BEARABLE_COMMUTE), 0.0);
        assert!((commute_cost(2.5) - 0.2).abs() < 1e-6);
        assert_eq!(commute_cost(10.0), MOST_COMMUTE_COST);

        // Drives on the street are short: those who have driven to work
        // since moving in are about as happy as before. A few seconds' wait
        // to pull out makes a drive of a few seconds look slow, but costs
        // little.
        let (mut world, mut town) = street_town();
        run_until(&mut town, &mut world, 2, 12.0 * HOUR);
        let commuters: Vec<Person> = people(&town)
            .into_iter()
            .filter(|person| person.work.is_some())
            .collect();
        assert!(commuters.len() >= 14);
        let mean_cost: f32 = commuters
            .iter()
            .map(|person| commute_cost(person.commute))
            .sum::<f32>()
            / commuters.len() as f32;
        assert!(mean_cost < 0.08, "mean commute cost {mean_cost}");

        // The same person with a drive two and a half times as long as alone
        // is less happy, and says why.
        let (id, mut person) = {
            let mut all = town.entities.query::<(Entity, &Person)>();
            let (id, person) = all.iter().find(|(_, p)| p.work.is_some()).unwrap();
            (id, person.clone())
        };
        person.commute = 1.0;
        let happy = town.mood(&person, &world);
        let slow = Person {
            commute: 2.5,
            ..person.clone()
        };
        assert!((happy - town.mood(&slow, &world) - 0.2).abs() < 1e-6 || happy < 0.2);
        town.entities
            .query_one_mut::<&mut Person>(id)
            .unwrap()
            .commute = 2.5;
        let said = town.describe(&world, id).unwrap();
        assert!(said.contains("Unhappy about the drive to work"), "{said}");

        // A town whose drives to work take that long is less happy, and
        // people move to it more slowly: it takes more looks to fill its
        // jobs.
        let looks_to_grow = |slow: bool| {
            let (mut world, mut town) = street_town();
            world.edit(|graph| {
                let east = NodeId(1);
                let far = graph.add_node(700.0, 0.0);
                let (lane, _) = graph.add_road(east, far, 10.0);
                let edit = Edit {
                    added_nodes: vec![far],
                    added_segments: vec![graph.edge(lane).segment],
                    ..Edit::default()
                };
                (edit, ())
            });
            put(&mut town, world.graph(), 420.0, 30.0, Model::SteelMill);
            put(
                &mut town,
                world.graph(),
                420.0,
                -20.0,
                Model::LargeResidential,
            );
            put(
                &mut town,
                world.graph(),
                520.0,
                -20.0,
                Model::LargeResidential,
            );
            let mut looks = 0;
            while town.census().people < 27 && looks < 5000 {
                if slow {
                    for person in town.entities.query_mut::<&mut Person>() {
                        person.commute = 2.5;
                    }
                }
                town.grow(&world, None);
                looks += 1;
            }
            (looks, town.happiness.unwrap())
        };
        let ((quick, happy), (slow, unhappy)) = (looks_to_grow(false), looks_to_grow(true));
        assert!(unhappy < happy - 0.1, "{happy} then {unhappy}");
        assert!(slow > quick, "{quick} looks then {slow}");
    }

    #[test]
    fn growth_slows_as_drives_get_longer_and_stops_only_when_they_are_very_slow() {
        // All of it while drives are bearable, then less and less with no
        // sudden drop, and none at all only at the end.
        assert_eq!(drive_share(1.0), 1.0);
        assert_eq!(drive_share(BEARABLE_COMMUTE), 1.0);
        let mut last = 1.0;
        let mut commute = BEARABLE_COMMUTE + 0.01;
        while commute < SLOW_COMMUTE - 0.005 {
            let share = drive_share(commute);
            assert!(share > 0.0 && share < last, "{commute}: {share}");
            assert!(last - share < 0.05, "{commute}: {share} after {last}");
            last = share;
            commute += 0.01;
        }
        assert_eq!(drive_share(SLOW_COMMUTE), 0.0);
        assert_eq!(drive_share(3.0), 0.0);

        // A town whose drives are slow grows slowly, and says so before it
        // says it is not growing.
        let (mut world, mut town) = street_town();
        world.edit(|graph| {
            let east = NodeId(1);
            let far = graph.add_node(500.0, 0.0);
            let (lane, _) = graph.add_road(east, far, 10.0);
            let edit = Edit {
                added_nodes: vec![far],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, ())
        });
        put(&mut town, world.graph(), 400.0, 30.0, Model::LargeOffice);
        let mut growth_at = |commute: f32| {
            town.slowness = commute * 1000.0;
            town.drives = 1000.0;
            town.grow(&world, None);
            town.growth
        };
        let Growth::Growing(quick) = growth_at(1.2) else {
            panic!("not growing on quick roads");
        };
        assert_eq!(Growth::Growing(quick).to_string(), "Growing");
        let Growth::Growing(slow) = growth_at(2.0) else {
            panic!("not growing on slow roads");
        };
        assert!(slow.per_day() > 0.0 && slow.per_day() < 0.3 * quick.per_day());
        assert_eq!(
            Growth::Growing(slow).to_string(),
            "Growing slowly: drives take long"
        );
        assert!(slow.to_string().starts_with("Open jobs "), "{slow}");
        // A small share still shows.
        let crawling = Rate {
            drives: drive_share(2.15),
            ..slow
        };
        let share = format!("× drives {:.2} ", crawling.drives);
        assert!(crawling.drives > LEAST_SHARE, "{crawling}");
        assert!(crawling.to_string().contains(&share), "{crawling}");
        assert_eq!(growth_at(SLOW_COMMUTE + 0.1), Growth::SlowCommutes);
        // Just short of the end, drives leave a share too small to show:
        // that is no growth, and the chip says so.
        assert!(drive_share(SLOW_COMMUTE - 0.01) > 0.0);
        assert_eq!(growth_at(SLOW_COMMUTE - 0.01), Growth::SlowCommutes);
        let Growth::Growing(last) = growth_at(SLOW_COMMUTE - 0.03) else {
            panic!("not growing just short of the end");
        };
        assert!(!last.to_string().contains(" 0.00"), "{last}");
    }

    #[test]
    fn a_building_with_no_drives_measured_draws_new_homes_less_than_quick_drives_do() {
        let (quick, slow, unknown) = (draw(Some(1.0)), draw(Some(SLOW_COMMUTE)), draw(None));
        assert_eq!(quick, 1.0);
        assert_eq!(slow, LEAST_DRAW);
        assert!(slow < unknown && unknown < 0.5 * quick, "{unknown}");
    }

    #[test]
    fn new_homes_go_up_nearer_homes_with_quick_drives_to_work() {
        // Sites for new homes, when the drives to work from the homes at the
        // west end of the street are quick and from the east end slow, or
        // the other way round: how many are at the west end, of how many.
        let sites_west = |quick_west: bool| {
            let (mut world, mut town) = street_town();
            run_until(&mut town, &mut world, 2, 12.0 * HOUR);
            let at: HashMap<Entity, f32> = town
                .entities
                .query::<(Entity, &Building)>()
                .iter()
                .map(|(id, building)| (id, building.pos.x))
                .collect();
            for person in town.entities.query_mut::<&mut Person>() {
                let west = at[&person.home] < 150.0;
                person.commute = if west == quick_west {
                    1.0
                } else {
                    SLOW_COMMUTE
                };
            }
            assert!(town.measured_drives().len() >= 5);
            let sites: Vec<Site> = (0..200)
                .filter_map(|_| town.free_site(world.graph(), Model::SmallResidential))
                .collect();
            let west = sites.iter().filter(|site| site.pos.x < 150.0).count();
            (west, sites.len())
        };
        let (west_quick, all) = sites_west(true);
        let (west_slow, _) = sites_west(false);
        assert!(all > 150, "{all}");
        assert!(
            west_quick > west_slow + all / 4,
            "{west_quick} then {west_slow} of {all}"
        );
        // Slow drives keep some pull: no building draws none.
        assert!(
            west_slow > 0 && west_quick < all,
            "{west_quick} {west_slow}"
        );
    }

    #[test]
    fn a_shift_does_not_leave_work_at_one_moment() {
        // A factory: everyone clocks in at one of three times.
        let graph = street();
        let mut town = Town::new();
        let factory = put(&mut town, &graph, 200.0, 30.0, Model::SteelMill);
        put(&mut town, &graph, 60.0, -12.0, Model::LargeResidential);
        town.settle(&graph, 20);
        let mut world = World::new(graph);
        run_until(&mut town, &mut world, 2, 10.0 * HOUR);
        let mut leaving: Vec<u64> = people(&town)
            .iter()
            .filter(|person| matches!(person.place, Place::At(at) if at == factory))
            .map(|person| person.wake_at)
            .collect();
        assert!(leaving.len() >= 10, "{leaving:?}");
        // They leave over a while, hardly two at the same moment.
        leaving.sort();
        assert!(
            leaving[leaving.len() - 1] - leaving[0] > ticks(LEAVING_OVER / 2.0),
            "{leaving:?}"
        );
        let all = leaving.len();
        leaving.dedup();
        assert!(leaving.len() > all * 3 / 4, "{leaving:?}");
    }

    #[test]
    fn only_drives_between_home_and_work_count_as_drives_to_work() {
        let (mut world, mut town) = street_town();
        let cafe = put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
        run_until(&mut town, &mut world, 1, 12.0 * HOUR);
        let (id, home, work) = {
            let mut all = town.entities.query::<(Entity, &Person)>();
            let (id, person) = all
                .iter()
                .find(|(_, person)| person.work.is_some())
                .unwrap();
            (id, person.home, person.work.unwrap())
        };
        let thinking = Thinking {
            choice: Choice::New,
            expected: 20.0,
            empty_roads: 16.0,
            known: 0,
            roads: 1,
        };
        // A drive that took five times as long as alone on the roads.
        let drive = |town: &mut Town, from: Entity, to: Entity| {
            let vehicle = Entity::DANGLING;
            let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            person.commute = 1.0;
            person.place = Place::Driving(Drive {
                vehicle,
                from,
                to,
                thinking,
                waited: 0.0,
            });
            town.driving.insert(vehicle, id);
            let drives = town.drives;
            let arrival = Arrival {
                vehicle,
                travel_time: 5.0 * thinking.alone(),
                legs: Vec::new(),
            };
            town.arrived(world.graph(), world.tick(), &arrival);
            let person = town.entities.get::<&Person>(id).unwrap();
            (person.commute, town.drives > drives)
        };
        assert_eq!(drive(&mut town, work, cafe), (1.0, false));
        assert_eq!(drive(&mut town, cafe, home), (1.0, false));
        assert_eq!(drive(&mut town, home, work), (5.0, true));
        assert_eq!(drive(&mut town, work, home), (5.0, true));
    }

    #[test]
    fn removing_the_road_while_waiting_for_a_gap_changes_the_reason() {
        let (mut world, mut town) = street_town();
        let (person, home) = town
            .entities
            .query_mut::<(Entity, &mut Person)>()
            .into_iter()
            .find_map(|(id, p)| {
                let work = p.work?;
                p.place = Place::At(p.home);
                p.held = Some((work, Held::NoGap { since: 0 }));
                Some((id, p.home))
            })
            .unwrap();
        let road = town.building(home).unwrap().door.segment;
        assert!(
            town.describe(&world, person)
                .unwrap()
                .contains("Waiting for a gap")
        );
        world.edit(|graph| {
            graph.remove_segment(road);
            (
                Edit {
                    removed_segments: vec![road],
                    ..Edit::default()
                },
                (),
            )
        });
        town.sync_roads(&mut world);
        assert!(town.describe(&world, person).unwrap().contains("No road"));
        assert!(
            town.report(&world, home)
                .unwrap()
                .people
                .iter()
                .any(|p| p.doing.contains("No road"))
        );
        world.undo();
        town.sync_roads(&mut world);
        assert!(
            town.describe(&world, person)
                .unwrap()
                .contains("Waiting for a gap")
        );
    }

    #[test]
    fn a_driver_who_cannot_pull_out_on_the_way_to_work_counts_as_slow_while_they_wait() {
        let (mut world, mut town) = street_town();
        for _ in 0..ticks(150.0) {
            town.step(&mut world);
        }
        let tick = world.tick();
        let before = town.commute(tick).unwrap();
        assert!(before < 2.0, "{before}");
        // Everyone at home who is due at work has been looking for a gap for
        // two minutes.
        let mut stuck = 0;
        for person in town.entities.query_mut::<&mut Person>() {
            if let (Some(work), Place::At(at)) = (person.work, &person.place)
                && *at == person.home
            {
                person.held = Some((
                    work,
                    Held::NoGap {
                        since: tick - ticks(120.0),
                    },
                ));
                stuck += 1;
            }
        }
        assert!(stuck >= 3, "{stuck}");
        let after = town.commute(tick).unwrap();
        assert!(after > before + 0.5, "{before} then {after}");
        // Waiting a moment is not slow yet.
        for person in town.entities.query_mut::<&mut Person>() {
            if let Some((to, Held::NoGap { .. })) = person.held {
                person.held = Some((
                    to,
                    Held::NoGap {
                        since: tick - ticks(2.0),
                    },
                ));
            }
        }
        assert_eq!(town.commute(tick).unwrap(), before);
    }

    #[test]
    fn a_driver_who_waits_for_a_gap_counts_as_slow() {
        let (mut world, mut town) = street_town();
        // Late in the evening, when everyone is home from work.
        for _ in 0..ticks(160.0) {
            town.step(&mut world);
        }
        // Someone at home who has not yet left for work has been looking for
        // a gap to pull out into for a minute.
        let tick = world.tick();
        let (id, work) = {
            let mut all = town.entities.query::<(Entity, &Person)>();
            let (id, person) = all
                .iter()
                .find(|(_, person)| {
                    person.work.is_some()
                        && person.held.is_none()
                        && matches!(person.place, Place::At(at) if at == person.home)
                })
                .expect("someone is at home");
            (id, person.work.unwrap())
        };
        let before = town.commute(tick);
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let since = tick - ticks(60.0);
        person.held = Some((work, Held::NoGap { since }));
        person.wake_at = tick + 1;
        town.agenda.push(Reverse((tick + 1, id)));
        for _ in 0..2 {
            town.step(&mut world);
        }
        let said = town.describe(&world, id).unwrap();
        assert!(said.contains("Waited 60 s to pull out."), "{said}");

        let at_work = |town: &Town| {
            let person = town.entities.get::<&Person>(id).unwrap();
            matches!(person.place, Place::At(at) if at == work)
        };
        while !at_work(&town) && world.tick() < tick + ticks(120.0) {
            town.step(&mut world);
        }
        assert!(at_work(&town));
        // The drive along the street is short, but the wait makes it slow.
        let person = town.entities.get::<&Person>(id).unwrap();
        assert!(person.commute > 3.0, "{}", person.commute);
        assert!(
            town.commute(world.tick()).unwrap() > before.unwrap_or(1.0),
            "{before:?} then {:?}",
            town.commute(world.tick())
        );
    }

    #[test]
    fn the_town_remembers_the_most_people_it_has_had() {
        let (world, mut town) = street_town();
        let summary = town.summary(&world);
        let most = summary.people;
        assert!(most >= 16);
        assert_eq!(summary.most_people, most);
        assert_eq!(summary.drive_time, None);

        // Pulling down homes empties them, but the milestones reached stay.
        let homes: Vec<Entity> = town
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .filter(|(_, building)| building.kind == Kind::Residential)
            .map(|(id, _)| id)
            .collect();
        for home in homes {
            town.remove(world.graph(), home, world.tick());
        }
        let summary = town.summary(&world);
        assert_eq!(summary.people, 0);
        assert_eq!(summary.most_people, most);

        // Drives give an average time.
        town.count_drive(30.0, 20.0);
        town.count_drive(50.0, 40.0);
        let summary = town.summary(&world);
        assert_eq!(summary.drive_time, Some(40.0));
    }

    #[test]
    fn people_with_nowhere_to_have_fun_get_bored_until_there_is_somewhere() {
        let (mut world, mut town) = street_town();
        run_until(&mut town, &mut world, 4, 12.0 * HOUR);
        let happiness = town.summary(&world).happiness.unwrap();
        assert!(happiness < BORED, "{happiness}");
        // There are jobs to move here for, and nobody comes.
        put(&mut town, world.graph(), 280.0, 12.0, Model::MediumOffice);
        for _ in 0..GROW_EVERY {
            town.step(&mut world);
        }
        assert_eq!(town.growth, Growth::Bored);
        assert_eq!(town.growth.to_string(), "Not growing: people are bored");
        let anyone = people(&town)[0].clone();
        let text = town
            .describe(&world, town.residents(anyone.home)[0])
            .unwrap();
        assert!(text.contains("Bored"), "{text}");

        // A café: people drive there after work, and are happy for a while.
        let cafe = put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
        run_until(&mut town, &mut world, 6, 12.0 * HOUR);
        // Less the noise of the workshops across the street.
        let happiness = town.summary(&world).happiness.unwrap();
        assert!(happiness > WANTS_OUT - 0.1 - 0.05, "{happiness}");
        assert_ne!(town.growth, Growth::Bored);
        assert!(people(&town).iter().all(|person| person.fun_at > 0));
        assert!(town.visitors(cafe) <= 8);
    }

    #[test]
    fn a_factory_has_one_early_shift_and_is_noisy_for_the_homes_near_it() {
        let graph = street();
        let mut town = Town::new();
        let factory = put(&mut town, &graph, 150.0, 30.0, Model::SteelMill);
        let near = put(&mut town, &graph, 150.0, -12.0, Model::MediumResidential);
        let far = put(&mut town, &graph, 280.0, -12.0, Model::MediumResidential);
        town.settle(&graph, 12);
        assert_eq!(
            town.building(near).unwrap().noisy_work,
            Some(Model::SteelMill)
        );
        assert!(town.building(near).unwrap().air_pollution > 0.1);
        assert_eq!(town.building(far).unwrap().noisy_work, None);
        let world = World::new(graph);
        for person in people(&town) {
            assert_eq!(person.work, Some(factory));
            assert!(
                (6.0 * HOUR..=6.5 * HOUR).contains(&person.shift),
                "{person:?}"
            );
            let home = town.building(person.home).unwrap();
            let expected = (NEW_IN_TOWN - home.work_noise() - home.air_pollution).max(0.0);
            assert!((town.mood(&person, &world) - expected).abs() < 1e-5);
        }
        let about = town.describe_building(&world, near).unwrap();
        assert!(about.contains("A steel mill is near: noisy."), "{about}");
        assert!(about.contains("Air pollution nearby."), "{about}");
    }

    #[test]
    fn someone_new_in_a_cottage_is_all_right_and_would_like_to_go_out() {
        let graph = street();
        let mut town = Town::new();
        let home = put(&mut town, &graph, 150.0, -12.0, Model::SmallResidential);
        put(&mut town, &graph, 150.0, 12.0, Model::MediumOffice);
        town.settle(&graph, 1);
        let world = World::new(graph);
        let id = town.residents(home)[0];
        let person = town.entities.get::<&Person>(id).unwrap().clone();
        // Their garden makes them happier, but they still go out.
        assert!(town.mood(&person, &world) >= WANTS_OUT);
        assert!(town.mood_out(&person, &world, person.fun_left(world.tick())) < WANTS_OUT);
        let said = town.describe(&world, id).unwrap();
        assert!(said.contains("All right. Would like to go out."), "{said}");
    }

    #[test]
    fn a_workshop_is_a_little_noisy_for_the_homes_right_by_it() {
        let graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 150.0, 20.0, Model::CopperFactory);
        let near = put(&mut town, &graph, 150.0, -12.0, Model::MediumResidential);
        let far = put(&mut town, &graph, 280.0, -12.0, Model::MediumResidential);
        put(&mut town, &graph, 40.0, 12.0, Model::MediumOffice);
        town.settle(&graph, 24);
        assert_eq!(
            town.building(near).unwrap().noisy_work,
            Some(Model::CopperFactory)
        );
        assert_eq!(town.building(far).unwrap().noisy_work, None);
        let world = World::new(graph);
        let mood = |home| home_mood(&town, &world, home);
        assert!(mood(far) > mood(near) + 0.2);
        let about = town.describe_building(&world, near).unwrap();
        assert!(
            about.contains("A copper factory is near: noisy."),
            "{about}"
        );
    }

    /// A street east from the origin with terraces on its north side at
    /// x = 50 and x = 250, and a road of `lanes` at `kmh` behind the first,
    /// 48 m north of the street and 200 m long, joined to nothing. Returns
    /// the world, the town, the two homes and the lanes of the road behind.
    fn homes_by_a_road(lanes: Lanes, kmh: f32) -> (World, Town, Entity, Entity, SegmentId) {
        let mut graph = street();
        let middle = graph.add_node(100.0, -48.0);
        let behind = road(&mut graph, (0.0, -48.0), middle, lanes, kmh);
        road(&mut graph, (200.0, -48.0), middle, lanes, kmh);
        let mut town = Town::new();
        let near = put(&mut town, &graph, 50.0, -12.0, Model::MediumResidential);
        let far = put(&mut town, &graph, 250.0, -12.0, Model::MediumResidential);
        put(&mut town, &graph, 150.0, 12.0, Model::LargeOffice);
        town.end_stroke();
        town.settle(&graph, 12);
        (World::new(graph), town, near, far, behind)
    }

    /// A straight road from a new node at `from` to `to`, with `lanes` at
    /// `kmh`.
    fn road(graph: &mut Graph, from: (f32, f32), to: NodeId, lanes: Lanes, kmh: f32) -> SegmentId {
        let from = graph.add_node(from.0, from.1);
        let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
        graph.add_segment_with(from, to, curve, kmh / 3.6, lanes)
    }

    fn home_mood(town: &Town, world: &World, home: Entity) -> f32 {
        let person = people(town)
            .into_iter()
            .find(|person| person.home == home)
            .unwrap();
        town.mood(&person, world)
    }

    #[test]
    fn a_home_beside_a_boulevard_is_less_happy_than_one_beside_a_street() {
        // A street at 30 behind a home makes no noise.
        let (world, town, near, far, _) = homes_by_a_road(Lanes::two_way(1), 30.0);
        assert_eq!(town.road_noise(near, &world), 0.0);
        assert!((home_mood(&town, &world, near) - home_mood(&town, &world, far)).abs() < 1e-6);

        // An empty boulevard does, a little.
        let (mut world, mut town, near, far, behind) = homes_by_a_road(Lanes::two_way(3), 70.0);
        let quiet = town.road_noise(near, &world);
        assert!((quiet - ROAD_NOISE * EMPTY_ROAD).abs() < 1e-6, "{quiet}");
        assert_eq!(town.road_noise(far, &world), 0.0);
        let lost = home_mood(&town, &world, far) - home_mood(&town, &world, near);
        assert!((lost - quiet).abs() < 1e-6, "{lost}");
        let about = town.describe_building(&world, near).unwrap();
        assert!(about.contains("A busy road is near: noisy."), "{about}");
        assert!(
            !town
                .describe_building(&world, far)
                .unwrap()
                .contains("road")
        );

        // A busy one hurts more.
        let lanes = world.graph().segment(behind).forward.clone();
        let next = world.graph().edge(lanes[0]).to;
        let on = world
            .graph()
            .out_edges(next)
            .iter()
            .copied()
            .find(|&edge| world.graph().edge(edge).segment != behind)
            .unwrap();
        while world.time() < 120.0 {
            if world.tick().is_multiple_of(20) {
                let _ = world.spawn(vec![lanes[0], on]);
            }
            world.step();
        }
        let busy = town.road_noise(near, &world);
        assert!(busy > 1.5 * quiet, "{quiet} then {busy}");

        // Taking the road away takes the noise away too.
        world.edit(|graph| (crate::editor::demolish(graph, behind), ()));
        town.step(&mut world);
        assert_eq!(town.road_noise(near, &world), 0.0);
        // An undo brings it back, even when something was built in
        // between, which made the home look round without the road.
        put(
            &mut town,
            world.graph(),
            280.0,
            12.0,
            Model::SmallCommercial,
        );
        assert!(world.undo());
        town.step(&mut world);
        assert!(town.road_noise(near, &world) > 0.0);
    }

    #[test]
    fn a_home_pushed_back_out_of_hearing_is_not_made_noisy() {
        let mut graph = street();
        let mut town = Town::new();
        let home = put(&mut town, &graph, 150.0, -12.0, Model::SmallResidential);
        town.end_stroke();
        // The street made much wider at the same speed, which pushes the
        // home back, and a boulevard beyond the street, which the home
        // would hear from where it stands now but not from where it goes.
        let street = graph.live_segments().next().unwrap();
        let mut edit = crate::editor::demolish(&mut graph, street);
        let west = graph.add_node(0.0, 0.0);
        let wide = road(&mut graph, (300.0, 0.0), west, Lanes::two_way(3), 36.0);
        let end = graph.add_node(300.0, 32.0);
        let boulevard = road(&mut graph, (0.0, 32.0), end, Lanes::two_way(3), 70.0);
        edit.added_segments.extend([wide, boulevard]);
        let pos = town.building(home).unwrap().pos;
        assert!(hears(&graph, boulevard, pos));
        let room = town.make_room(&graph, &edit);
        let (_, site) = room.moved.iter().find(|(id, _)| *id == home).unwrap();
        assert!(!hears(&graph, boulevard, site.pos));
        assert_eq!(room.noisy, []);
    }

    #[test]
    fn cutting_or_slowing_a_loud_road_makes_no_home_noisy() {
        // The road behind the homes, put in again in two pieces with
        // `lanes` at `kmh`, as a road drawn across it or an upgrade does.
        // The homes it would make noisy, and the home beside it.
        let rebuilt = |was: (Lanes, f32), lanes: Lanes, kmh: f32| {
            let (world, town, near, _, behind) = homes_by_a_road(was.0, was.1);
            let mut trial = world.graph().clone();
            let to = trial.segment(behind).to;
            let mut edit = crate::editor::demolish(&mut trial, behind);
            let middle = trial.add_node(50.0, -48.0);
            let curve = Bezier::straight(trial.node(middle).pos, trial.node(to).pos);
            edit.added_segments.extend([
                road(&mut trial, (0.0, -48.0), middle, lanes, kmh),
                trial.add_segment_with(middle, to, curve, kmh / 3.6, lanes),
            ]);
            (town.make_room(&trial, &edit).noisy, near)
        };
        let boulevard = (Lanes::two_way(3), 70.0);
        let (noisy, _) = rebuilt(boulevard, Lanes::two_way(3), 70.0);
        assert_eq!(noisy, []);
        let (noisy, _) = rebuilt(boulevard, Lanes::two_way(2), 50.0);
        assert_eq!(noisy, []);
        // Made louder, it does make the home noisy.
        let (noisy, near) = rebuilt((Lanes::two_way(2), 50.0), Lanes::two_way(3), 70.0);
        assert_eq!(noisy, [near]);
    }

    #[test]
    fn the_road_tool_shows_the_homes_a_new_fast_road_would_make_noisy() {
        let (world, town, near, _, _) = homes_by_a_road(Lanes::two_way(1), 30.0);
        let lay = |kmh: f32, lanes: Lanes| {
            let mut trial = world.graph().clone();
            let end = trial.add_node(200.0, -45.0);
            let road = road(&mut trial, (0.0, -45.0), end, lanes, kmh);
            let edit = Edit {
                added_segments: vec![road],
                ..Edit::default()
            };
            town.make_room(&trial, &edit)
        };
        let room = lay(70.0, Lanes::two_way(3));
        assert_eq!(room.noisy, vec![near]);
        assert!(
            room.said().contains(&"1 home made noisy".to_string()),
            "{:?}",
            room.said()
        );
        assert!(lay(30.0, Lanes::two_way(1)).noisy.is_empty());
    }

    #[test]
    fn a_place_of_work_that_stays_empty_for_three_days_closes() {
        let graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
        let busy = put(&mut town, &graph, 100.0, 12.0, Model::SmallOffice);
        town.end_stroke();
        town.settle(&graph, 8);
        // Player-placed workplaces stay open even when empty so deck
        // buildings are never lost permanently.
        let empty = put(&mut town, &graph, 200.0, 12.0, Model::SmallOffice);
        town.end_stroke();
        assert_eq!(town.census().jobs, 8);
        let looks_a_day = (DAY / (GROW_EVERY as f32 * DT)).round() as u32;
        let rate = Rate {
            for_jobs: 5.0,
            happiness: 1.0,
            drives: 1.0,
        };
        town.growth = Growth::Growing(rate);
        for _ in 0..4 * looks_a_day {
            town.close_empty_work(&graph);
        }
        let stood = town.building(empty).unwrap();
        assert!(!stood.closed());
        assert!(!town.building(busy).unwrap().closed());
        assert_eq!(town.census().jobs, 8);

        // Taking back the stroke that put it up takes it away; doing it
        // again puts up an open one.
        assert!(town.undo(&graph, 0));
        assert_eq!(town.building_at(stood.pos), None);
        assert!(town.redo(&graph, 0));
        let again = town.building_at(stood.pos).unwrap();
        assert!(!town.building(again).unwrap().closed());
        assert_eq!(town.census().jobs, 8);
    }

    #[test]
    fn a_home_by_a_park_still_goes_out_now_and_then() {
        let (mut world, mut town) = street_town();
        put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
        put(
            &mut town,
            world.graph(),
            280.0,
            12.0,
            Model::SmallCommercial,
        );
        town.end_stroke();
        let start = world.tick();
        run_until(&mut town, &mut world, 4, 0.0);
        let went_out = people(&town)
            .iter()
            .filter(|person| person.fun_at > start)
            .count();
        assert!(went_out > 0, "residents went out shopping");
        // Small residential homes keep the good of their gardens all the while.
        for cottage in people(&town) {
            let home = town.building(cottage.home).unwrap();
            if home.model != Model::SmallResidential {
                continue;
            }
            let garden = town.mood(&cottage, &world)
                - town.mood_out(&cottage, &world, cottage.fun_left(world.tick()));
            assert!((garden - GARDEN).abs() < 1e-5, "{garden}");
        }
    }

    #[test]
    fn people_take_the_job_with_the_quicker_drive_not_the_nearer_one() {
        // A street, and a back street joined to it only at its east end.
        let mut graph = Graph::new();
        let corners = [(0.0, 0.0), (300.0, 0.0), (300.0, 60.0), (0.0, 60.0)];
        let nodes: Vec<NodeId> = (corners.iter())
            .map(|&(x, y)| graph.add_node(x, y))
            .collect();
        for pair in nodes.windows(2) {
            graph.add_road(pair[0], pair[1], 10.0);
        }
        let mut town = Town::new();
        let flats = put(&mut town, &graph, 30.0, -12.0, Model::LargeResidential);
        // Just across from the flats as the crow flies, but the drive goes
        // round by the east end.
        let behind = put(&mut town, &graph, 30.0, 76.0, Model::MediumOffice);
        // Further away, on the same street.
        let along = put(&mut town, &graph, 220.0, 12.0, Model::MediumOffice);
        let pos = |id| town.building(id).unwrap().pos;
        assert!(pos(flats).distance(pos(behind)) < pos(flats).distance(pos(along)));
        for _ in 0..8 {
            town.move_in(&graph, flats, 0);
        }
        town.hire(&graph, 0);
        let works_at = |work| {
            (people(&town).iter())
                .filter(|person| person.work == Some(work))
                .count()
        };
        assert!(works_at(along) >= 6, "{} along", works_at(along));
        assert_eq!(works_at(along) + works_at(behind), 8);
    }

    #[test]
    fn newcomers_move_into_the_home_with_room_nearest_work() {
        let graph = street();
        let mut town = Town::new();
        let far = put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
        put(&mut town, &graph, 260.0, 12.0, Model::SmallOffice);
        let near = put(&mut town, &graph, 260.0, -12.0, Model::MediumResidential);
        town.end_stroke();
        let world = World::new(graph);
        town.grow(&world, Some(3));
        assert!(town.building(near).unwrap().taken > 0);
        assert_eq!(town.building(far).unwrap().taken, 0);
    }

    #[test]
    fn someone_bored_for_two_days_moves_out_and_leaves_nothing_behind() {
        // Nowhere to shop or go out: medium residential residents get bored.
        let graph = street();
        let mut town = Town::new();
        for x in [60.0, 150.0, 240.0] {
            put(&mut town, &graph, x, -12.0, Model::MediumResidential);
        }
        for x in [60.0, 150.0, 240.0] {
            put(&mut town, &graph, x, 12.0, Model::SmallOffice);
        }
        town.end_stroke();
        town.settle(&graph, 20);
        let mut world = World::new(graph);
        let everyone = town.summary(&world).people;
        while !people(&town)
            .iter()
            .any(|person| person.bored_since.is_some())
        {
            town.step(&mut world);
        }
        let bored = (town.entities.query::<(Entity, &Person)>().iter())
            .find(|(_, person)| person.bored_since.is_some())
            .map(|(id, _)| id)
            .unwrap();
        let said = town.describe(&world, bored).unwrap();
        assert!(said.contains("Moves out if it lasts"), "{said}");

        // Nobody leaves before two days are up.
        let first = world.tick();
        while world.tick() < first + ticks(MOVES_OUT_AFTER) - GROW_EVERY {
            town.step(&mut world);
        }
        assert_eq!(town.summary(&world).moved_out, 0);
        let homes: Vec<Entity> = people(&town).iter().map(|person| person.home).collect();
        while world.tick() < first + ticks(MOVES_OUT_AFTER + DAY / 2.0) {
            town.step(&mut world);
        }
        let summary = town.summary(&world);
        assert!(summary.moved_out > 0);
        // What they unlocked stays unlocked, and their homes stand.
        assert!(summary.people < summary.most_people);
        assert!(summary.most_people >= everyone);
        assert!(homes.iter().all(|&home| town.building(home).is_some()));

        // Their places at home and at work are free, and nobody waits on
        // their plans.
        for building in town.entities.query::<(Entity, &Building)>().iter() {
            let (id, building) = building;
            let using = (people(&town).iter())
                .filter(|person| person.home == id || person.work == Some(id))
                .count();
            assert_eq!(building.taken as usize, using, "{building:?}");
        }
        let census = town.census();
        assert_eq!(census.workers, summary.workers);
        assert!(
            (town.agenda.iter()).all(|&Reverse((_, who))| town.entities.contains(who)),
            "plans of people who left"
        );
        // They come back as there is reason to: a café to go out to.
        put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
        let day_now = day(world.tick());
        run_until(&mut town, &mut world, day_now + 3, 12.0 * HOUR);
        assert!(town.summary(&world).people > summary.people);
    }

    #[test]
    fn someone_with_a_bad_drive_to_work_now_and_then_takes_a_job_with_a_quicker_one() {
        let graph = street();
        let mut town = Town::new();
        let home = put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
        let far = put(&mut town, &graph, 280.0, 12.0, Model::SmallOffice);
        town.end_stroke();
        let mut world = World::new(graph);
        town.move_in(world.graph(), home, 0);
        town.hire(world.graph(), 0);
        let id = town.residents(home)[0];
        assert_eq!(people(&town)[0].work, Some(far));
        // Their drive to work is measured, and slow.
        let set_drive = |town: &mut Town, commute: f32| {
            let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            person.commute = commute;
            // Not so bored that they would rather move out.
            person.fun = 1.0;
            person.fun_at = 0;
            person.mind.took.insert((home, far), 300.0);
            person.mind.took.insert((far, home), 300.0);
            person.mind.habits.insert((home, far), Vec::new());
        };
        set_drive(&mut town, 3.0);
        // Enough calls that someone who would change job is all but sure to
        // look, and to hear of the job, whatever the dice say.
        let looks = |town: &mut Town, world: &World| {
            for _ in 0..5000 {
                let moods = town.moods(world);
                town.look_at_people(world.graph(), world.tick(), &moods);
            }
            people(town)[0].work
        };
        // Not in their first days in the job.
        assert_eq!(looks(&mut town, &world), Some(far));
        for _ in 0..ticks(STAYS_IN_A_JOB) {
            world.step();
        }
        // Back from an outing.
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.fun_at = world.tick();
        // Not if the drive is fine.
        set_drive(&mut town, 1.5);
        assert_eq!(looks(&mut town, &world), Some(far));
        // Not for a job whose drive looks hardly quicker than the drive to
        // the one they have, however slow that drive turned out to be.
        put(&mut town, world.graph(), 250.0, 12.0, Model::SmallOffice);
        set_drive(&mut town, 3.0);
        assert_eq!(looks(&mut town, &world), Some(far));
        // For one whose drive looks much quicker.
        let near = put(&mut town, world.graph(), 60.0, 12.0, Model::SmallOffice);
        set_drive(&mut town, 3.0);
        assert_eq!(looks(&mut town, &world), Some(near));

        assert_eq!(town.building(far).unwrap().taken, 0);
        assert_eq!(town.building(near).unwrap().taken, 1);
        let person = people(&town)[0].clone();
        assert_eq!(person.hired_at, world.tick());
        // The old way to work is not kept as the usual one.
        for trip in [(home, far), (far, home)] {
            assert!(!person.mind.habits.contains_key(&trip));
            assert!(!person.mind.took.contains_key(&trip));
        }
        assert_eq!(town.summary(&world).changed_job, 1);
    }

    #[test]
    fn the_game_starts_with_a_hamlet_that_wants_more_jobs() {
        assert_eq!(maps::hamlet().live_segments().count(), 0);
        let mut world = World::new(maps::hamlet_with_lanes());
        let mut town = hamlet();
        // Starter city begins empty with a fixed Level 1 building deck.
        assert_eq!(buildings(&town).len(), 0);
        assert_eq!(town.level(), 1);
        assert!(town.deck_enabled());
        for (model, count) in progress::level_spec(1).buildings {
            assert_eq!(town.deck_count(model), count, "{model:?}");
        }

        // Its lanes wind: none is straight.
        for segment in world.graph().live_segments() {
            let road = &world.graph().segment(segment).centre;
            let ends = road.point_at(0.0).distance(road.point_at(road.length()));
            assert!(road.length() > ends + 0.3, "{segment:?}");
        }

        // Placing residential, office and commercial fills them and starts commutes.
        for (pos, model) in [
            (Vec2::new(115.0, 480.0), Model::SmallResidential),
            (Vec2::new(265.0, 480.0), Model::SmallOffice),
            (Vec2::new(185.0, 525.0), Model::SmallCommercial),
        ] {
            let site = town
                .site_near(world.graph(), pos, model)
                .expect("a road is near");
            town.place(world.graph(), site).expect("room for starter");
        }
        town.end_stroke();
        run_until(&mut town, &mut world, 2, 12.0 * HOUR);
        let summary = town.summary(&world);
        assert_eq!(summary.people, 3);
        assert_eq!(summary.workers, 3);
        assert!(summary.commute.is_some_and(|commute| commute < 2.0));
    }

    #[test]
    fn a_made_up_hamlet_starts_as_the_built_in_one_does() {
        for seed in [1, 2, 3] {
            let (graph, town) = maps::made_up(seed);
            let world = World::new(graph);
            let census = town.census();
            assert_eq!((census.people, census.jobs), (0, 0), "seed {seed}");
            assert_eq!(town.level(), 1, "seed {seed}");
            assert_eq!(town.deck(), hamlet().deck(), "seed {seed}");
            assert_eq!(world.graph().live_segments().count(), 0, "seed {seed}");
        }
    }

    #[test]
    fn people_are_at_work_during_their_shift_and_home_at_night() {
        let (mut world, mut town) = street_town();
        let count = people(&town).len();
        assert!(count >= 16);
        let is_at = |town: &Town, person: &Person, kind: Kind| match person.place {
            Place::At(building) => town.building(building).unwrap().kind == kind,
            Place::Driving(_) => false,
        };
        // Not those who took their job that day: its shift is not theirs.
        let on_days = |person: &&Person| {
            person.work.is_some() && person.shift < 10.0 * HOUR && day(person.hired_at) < 2
        };

        // The second day, by when everyone has had a morning to set off in.
        run_until(&mut town, &mut world, 2, 11.0 * HOUR);
        let everyone = people(&town);
        let on_days_count = everyone.iter().filter(on_days).count();
        assert!(on_days_count > count / 2, "{on_days_count} of {count}");
        for person in everyone.iter().filter(on_days) {
            assert!(is_at(&town, person, Kind::Office), "{person:?}");
            // They got there on time, give or take a few minutes.
            let on_time = person.mark_on(2).map(|mark| mark.on_time);
            assert_eq!(on_time, Some(true), "{person:?}");
            assert!(person.last.is_some());
        }

        run_until(&mut town, &mut world, 2, 21.0 * HOUR);
        for person in people(&town).iter().filter(on_days) {
            assert!(is_at(&town, person, Kind::Residential), "{person:?}");
        }
        // Each drive there and back was told to the town.
        assert!(
            town.commute(world.tick())
                .is_some_and(|commute| (1.0..2.5).contains(&commute))
        );
        assert_eq!(town.driving.len(), world.vehicle_count());
    }

    #[test]
    fn drivers_still_know_a_road_after_it_is_upgraded() {
        let (mut world, mut town) = street_town();
        run_until(&mut town, &mut world, 1, 11.0 * HOUR);
        let street = world.graph().live_segments().next().unwrap();
        let old: Vec<EdgeId> = world.graph().segment(street).edges().collect();
        let knew = |person: &Person| old.iter().any(|lane| person.mind.delays.contains_key(lane));
        assert!(people(&town).iter().any(knew));

        let picks = upgrade::picks(world.graph(), &[Vec2::new(150.0, 0.0)], 6.0);
        let plan = upgrade::plan(world.graph(), &town, 1000, &picks, Lanes::two_way(2), 14.0);
        assert!(upgrade::build(&mut world, &plan));
        let edit = world.last_edit().unwrap().clone();
        town.make_room_for_roads(world.graph(), &edit, world.tick());
        town.roads_built(world.graph(), &edit, world.tick(), false);
        town.step(&mut world);
        let graph = world.graph();
        // Each lane in place of one they knew is known as well as that was.
        for person in people(&town).iter().filter(|person| knew(person)) {
            for (&lane, delay) in person
                .mind
                .delays
                .iter()
                .filter(|(lane, _)| old.contains(lane))
            {
                for new in graph.lanes_in_place_of(lane) {
                    let known = person.mind.delays.get(&new);
                    assert!(known.is_some_and(|known| known.learnt >= delay.learnt));
                }
            }
        }
        let habits_live = |town: &Town, graph: &Graph| {
            people(town).iter().all(|person| {
                (person.mind.habits.values().flatten()).all(|&edge| graph.edge_is_live(edge))
            })
        };
        assert!(habits_live(&town, graph));
        // An upgrade is not a new road.
        assert!(town.new_roads(graph, world.tick()).is_empty());

        // Undone, what they learnt goes back to the lanes as they were.
        world.undo();
        town.step(&mut world);
        assert!(habits_live(&town, world.graph()));
        assert!(people(&town).iter().any(knew));
    }

    #[test]
    fn the_drivers_who_tried_a_new_road_are_counted() {
        let (mut world, mut town) = street_town();
        let east = world.graph().segment(SegmentId(0)).to;
        let lane = world.edit(|graph| {
            let far = graph.add_node(400.0, 0.0);
            let (lane, _) = graph.add_road(east, far, 10.0);
            let edit = Edit {
                added_nodes: vec![far],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, lane)
        });
        let edit = world.last_edit().unwrap().clone();
        town.roads_built(world.graph(), &edit, world.tick(), false);
        let counted = |town: &Town, world: &World| {
            let roads = town.new_roads(world.graph(), world.tick());
            roads
                .first()
                .map(|road| (road.tried, road.uses, road.said()))
        };
        let nobody = "Unused yet. Drivers switch for a saving over 2%.".to_string();
        assert_eq!(counted(&town, &world), Some((0, 0, nobody)));

        // One driver tries it, then makes it their usual way.
        let mut found = town.entities.query::<(Entity, &Person)>();
        let (id, home) = found
            .iter()
            .map(|(id, person)| (id, person.home))
            .next()
            .unwrap();
        drop(found);
        let trip = (home, home);
        let drove = Arrival {
            vehicle: id,
            travel_time: 10.0,
            legs: vec![Leg {
                edge: lane,
                seconds: 10.0,
                share: 1.0,
            }],
        };
        let tick = world.tick();
        let mut person = town.entities.get::<&mut Person>(id).unwrap();
        person.mind.learn(world.graph(), trip, &drove, tick);
        drop(person);
        let tried = "1 driver tried it, nobody uses it yet".to_string();
        assert_eq!(counted(&town, &world), Some((1, 0, tried)));
        let mut person = town.entities.get::<&mut Person>(id).unwrap();
        person.mind.habits.insert(trip, vec![lane]);
        drop(person);
        let uses = "1 driver tried it, 1 now uses it".to_string();
        assert_eq!(counted(&town, &world), Some((1, 1, uses)));

        // It is new for a day, and not at all once it is taken back.
        for _ in 0..ticks(DAY) / 2 {
            world.step();
        }
        assert!(counted(&town, &world).is_some());
        world.undo();
        assert!(counted(&town, &world).is_none());
        world.redo();
        for _ in 0..ticks(DAY) / 2 + 1 {
            world.step();
        }
        assert!(counted(&town, &world).is_none());
    }

    #[test]
    fn a_road_pulled_up_and_drawn_again_later_is_new() {
        // Whether the town steps between the two, or is paused.
        for stepped in [true, false] {
            pull_up_and_draw_again(stepped);
        }
    }

    fn pull_up_and_draw_again(stepped: bool) {
        let (mut world, mut town) = street_town();
        run_until(&mut town, &mut world, 1, 11.0 * HOUR);
        let street = world.graph().segment(SegmentId(0)).clone();
        let knew = |person: &Person| person.mind.delays.contains_key(&street.forward[0]);
        assert!(people(&town).iter().any(knew));

        let pull_up = Edit {
            removed_segments: vec![SegmentId(0)],
            ..Edit::default()
        };
        world.edit(|graph| {
            graph.remove_segment(SegmentId(0));
            (pull_up, ())
        });
        if stepped {
            town.step(&mut world);
        }
        let again = world.edit(|graph| {
            let road = graph.add_segment_with(
                street.from,
                street.to,
                street.curve,
                10.0,
                Lanes::two_way(1),
            );
            let edit = Edit {
                added_segments: vec![road],
                ..Edit::default()
            };
            (edit, road)
        });
        let edit = world.last_edit().unwrap().clone();
        town.roads_built(world.graph(), &edit, world.tick(), false);
        town.step(&mut world);

        // Nobody has driven the new road, whatever they knew of the old.
        let lanes: Vec<EdgeId> = world.graph().segment(again).edges().collect();
        assert!(
            people(&town)
                .iter()
                .all(|person| !person.mind.has_driven(&lanes))
        );
        let roads = town.new_roads(world.graph(), world.tick());
        assert_eq!(roads.len(), 1, "stepped: {stepped}");
        assert_eq!(roads[0].tried, 0, "stepped: {stepped}");
    }

    #[test]
    fn what_was_learnt_last_counts_when_a_lane_is_handed_on() {
        let (old, new) = (EdgeId(0), EdgeId(1));
        let mut mind: Mind = Mind::default();
        let learnt = |seconds: f32, learnt: u64| Delay { seconds, learnt };
        mind.delays.insert(old, learnt(5.0, 100));
        let in_place = BTreeMap::from([(old, vec![new])]);

        // What they learnt of the lane in place since counts over it.
        mind.delays.insert(new, learnt(9.0, 200));
        mind.hand_on(&in_place);
        assert_eq!(mind.delays[&new], learnt(9.0, 200));
        // What they knew of it before does not.
        mind.delays.insert(new, learnt(9.0, 50));
        mind.hand_on(&in_place);
        assert_eq!(mind.delays[&new], learnt(5.0, 100));
    }

    #[test]
    fn each_road_built_has_a_label_of_its_own_unless_it_carries_one_on() {
        let (mut world, mut town) = street_town();
        let east = world.graph().segment(SegmentId(0)).to;
        let build =
            |world: &mut World, town: &mut Town, from: NodeId, x: f32, y: f32, carries_on| {
                let (road, end) = world.edit(|graph| {
                    let end = graph.add_node(x, y);
                    let (lane, _) = graph.add_road(from, end, 10.0);
                    let road = graph.edge(lane).segment;
                    let edit = Edit {
                        added_nodes: vec![end],
                        added_segments: vec![road],
                        ..Edit::default()
                    };
                    (edit, (road, end))
                });
                let edit = world.last_edit().unwrap().clone();
                town.roads_built(world.graph(), &edit, world.tick(), carries_on);
                (road, end)
            };
        let (first, end) = build(&mut world, &mut town, east, 400.0, 0.0, false);
        // Another road from its end is another road.
        let (branch, _) = build(&mut world, &mut town, end, 400.0, 100.0, false);
        // A piece drawn on from the branch is part of it.
        let (on, _) = build(&mut world, &mut town, end, 500.0, 0.0, true);
        let roads: Vec<Vec<SegmentId>> = (town.new_roads(world.graph(), world.tick()).iter())
            .map(|road| road.roads.clone())
            .collect();
        assert_eq!(roads, [vec![first], vec![branch, on]]);

        // A road that meets no other says so.
        let far = world.edit(|graph| {
            let start = graph.add_node(0.0, 400.0);
            (
                Edit {
                    added_nodes: vec![start],
                    ..Edit::default()
                },
                start,
            )
        });
        let (_, far_end) = build(&mut world, &mut town, far, 100.0, 400.0, false);
        // Nor does a road built on from it later: it meets a road, but not
        // the town, so drivers still cannot get onto it.
        build(&mut world, &mut town, far_end, 200.0, 400.0, false);
        let said: Vec<String> = (town.new_roads(world.graph(), world.tick()).iter())
            .map(|road| road.said())
            .collect();
        assert_eq!(said[2], "Not joined to the town yet");
        assert_eq!(said[3], "Not joined to the town yet");
        assert_eq!(said[0], "Unused yet. Drivers switch for a saving over 2%.");
    }

    #[test]
    fn a_road_is_joined_to_the_town_through_any_building_not_only_homes() {
        // A street with a workshop on it and no homes.
        let graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 150.0, 12.0, Model::SmallOffice);
        let east = graph.segment(SegmentId(0)).to;
        let mut world = World::new(graph);
        let build = |world: &mut World, town: &mut Town, from: NodeId, x: f32, y: f32| {
            let end = world.edit(|graph| {
                let end = graph.add_node(x, y);
                let (lane, _) = graph.add_road(from, end, 10.0);
                let edit = Edit {
                    added_nodes: vec![end],
                    added_segments: vec![graph.edge(lane).segment],
                    ..Edit::default()
                };
                (edit, end)
            });
            let edit = world.last_edit().unwrap().clone();
            town.roads_built(world.graph(), &edit, world.tick(), false);
            end
        };
        build(&mut world, &mut town, east, 400.0, 0.0);
        // A cut-off block of two roads, with nothing built on it.
        let far = world.edit(|graph| {
            let start = graph.add_node(0.0, 400.0);
            let edit = Edit {
                added_nodes: vec![start],
                ..Edit::default()
            };
            (edit, start)
        });
        let far_end = build(&mut world, &mut town, far, 100.0, 400.0);
        build(&mut world, &mut town, far_end, 200.0, 400.0);
        let joined: Vec<bool> = (town.new_roads(world.graph(), world.tick()).iter())
            .map(|road| road.joined)
            .collect();
        assert_eq!(joined, [true, false, false]);
    }

    /// A direct street from `a` to `b`, a longer way round by `c`, and a
    /// street at either end with a door on it.
    fn two_ways() -> (Graph, Door, Door, EdgeId) {
        let mut graph = Graph::new();
        let points = [
            (-100.0, 0.0),
            (0.0, 0.0),
            (200.0, 0.0),
            (300.0, 0.0),
            (100.0, 80.0),
        ];
        let nodes: Vec<NodeId> = points.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
        let mut road = |from: usize, to: usize| graph.add_road(nodes[from], nodes[to], 10.0).0;
        let (near, direct, far) = (road(0, 1), road(1, 2), road(2, 3));
        road(1, 4);
        road(4, 2);
        let door = |edge: EdgeId| Door {
            segment: graph.edge(edge).segment,
            along: 50.0,
        };
        let (from, to) = (door(near), door(far));
        (graph, from, to, direct)
    }

    #[test]
    fn a_driver_keeps_to_the_usual_way_until_it_is_clearly_slower() {
        let (graph, from, to, direct) = two_ways();
        let mut scratch = hecs::World::new();
        let trip = (scratch.spawn(()), scratch.spawn(()));
        let mut mind: Mind = Mind::default();
        let drove_direct_in = |seconds: f32| Arrival {
            vehicle: trip.0,
            travel_time: seconds + 10.0,
            legs: vec![Leg {
                edge: direct,
                seconds,
                share: 1.0,
            }],
        };

        // Knowing nothing, the direct street looks quickest: 30 s of driving.
        let (way, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
        assert_eq!(thinking.choice, Choice::New);
        assert!(way.edges.contains(&direct));
        assert_eq!((thinking.known, thinking.roads), (0, 3));
        assert!((thinking.empty_roads - 30.0).abs() < 0.1);
        assert!((thinking.expected - 30.0).abs() < 0.2);
        mind.habits.insert(trip, way.edges.clone());

        // A clear run: now it is the usual way, and a known road.
        mind.learn(&graph, trip, &drove_direct_in(21.0), 0);
        let (_, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
        assert_eq!(thinking.choice, Choice::Usual);
        assert_eq!(thinking.known, 1);
        assert!((mind.took[&trip] - 31.0).abs() < 0.01);

        // A hold-up longer than the bypass makes drivers adapt right away.
        mind.learn(&graph, trip, &drove_direct_in(36.0), 0);
        let (taken, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
        assert!(
            matches!(thinking.choice, Choice::Changed(saving) if saving > 0.0),
            "{thinking:?}"
        );
        assert!(!taken.edges.contains(&direct));
        assert_eq!(taken.edges.len(), 4);
    }

    #[test]
    fn a_driver_goes_back_to_a_road_they_gave_up_only_after_days_away_from_it() {
        let (graph, from, to, direct) = two_ways();
        let mut scratch = hecs::World::new();
        let trip = (scratch.spawn(()), scratch.spawn(()));
        let mut mind: Mind = Mind::default();
        let day = |day: u32| ticks(day as f32 * DAY);
        // A drive along `edges` on which each lane takes `seconds`, or as
        // long as it does at its speed limit.
        let drove = |edges: &[EdgeId], seconds: Option<f32>| Arrival {
            vehicle: trip.0,
            travel_time: 60.0,
            legs: edges
                .iter()
                .map(|&edge| Leg {
                    edge,
                    seconds: seconds.unwrap_or(graph.free_flow_time(edge)),
                    share: 1.0,
                })
                .collect(),
        };

        // The direct street is the usual way, until a hold-up of 50 s on it
        // sends them the way round.
        let (usual, _) = mind.choose(&graph, from, to, trip, 0).unwrap();
        mind.habits.insert(trip, usual.edges.clone());
        mind.learn(&graph, trip, &drove(&[direct], Some(70.0)), 0);
        let (round, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
        assert!(
            matches!(thinking.choice, Choice::Changed(_)),
            "{thinking:?}"
        );
        assert!(!round.edges.contains(&direct));
        mind.habits.insert(trip, round.edges.clone());

        // They drive the way round once a day and it is always clear. The
        // hold-up fades, and one day the direct street looks worth trying.
        let mut back_on = None;
        for today in 0..30 {
            mind.learn(&graph, trip, &drove(&round.edges, None), day(today));
            let (taken, thinking) = mind.choose(&graph, from, to, trip, day(today)).unwrap();
            if taken.edges.contains(&direct) {
                assert!(
                    matches!(thinking.choice, Choice::Changed(_)),
                    "{thinking:?}"
                );
                back_on = Some(today);
                break;
            }
            assert_eq!(taken.edges, round.edges, "day {today}");
        }
        // With fast adaptation, the hold-up fades quickly so they retry
        // the direct street within a couple of days.
        let back_on = back_on.expect("goes back in the end");
        assert!((1..=3).contains(&back_on), "back on day {back_on}");
        assert_eq!(mind.delays[&direct].seconds, 50.0);
        let left = mind.delays[&direct].at(day(back_on));
        assert!(left < 6.0, "{left} s left");

        // The street is clear now. They take it in, starting from what was
        // left of the hold-up and not from all of it, and stay.
        mind.habits.insert(trip, usual.edges.clone());
        mind.learn(&graph, trip, &drove(&usual.edges, None), day(back_on));
        assert!(mind.delays[&direct].seconds < left);
        let tomorrow = day(back_on + 1);
        let (taken, thinking) = mind.choose(&graph, from, to, trip, tomorrow).unwrap();
        assert_eq!(thinking.choice, Choice::Usual);
        assert_eq!(taken.edges, usual.edges);
    }

    #[test]
    fn drivers_alone_on_the_roads_take_about_the_time_reckoned_for_them() {
        let mut world = World::new(maps::demo());
        let town = demo(world.graph());
        let commutes: Vec<(Door, Door)> = people(&town)
            .iter()
            .filter_map(|person| Some((person.home, person.work?)))
            .map(|(home, work)| {
                let door = |building| town.building(building).unwrap().door;
                (door(home), door(work))
            })
            .take(60)
            .collect();
        assert_eq!(commutes.len(), 60);

        let (mut took, mut alone, mut empty_roads) = (0.0, 0.0, 0.0);
        for (from, to) in commutes {
            let trip = (Entity::DANGLING, Entity::DANGLING);
            let chosen = Mind::default().choose(world.graph(), from, to, trip, 0);
            let (way, thinking) = chosen.unwrap();
            world.spawn_way(way, 0.0).unwrap();
            took += loop {
                world.step();
                if let Some(arrival) = world.arrivals().first() {
                    break arrival.travel_time;
                }
            };
            alone += thinking.alone();
            empty_roads += thinking.empty_roads;
        }
        // A drive takes a good deal longer than its roads do at their speed
        // limits, and that is allowed for.
        assert!(took > 1.15 * empty_roads, "{took} s, {empty_roads} s");
        assert!(
            (0.95..1.05).contains(&(took / alone)),
            "{took} s, {alone} s"
        );
    }

    #[test]
    fn a_few_slow_drives_at_a_quiet_hour_do_not_make_the_town_slow() {
        let mut world = World::new(Graph::new());
        let mut town = Town::new();
        assert_eq!(town.commute(world.tick()), None);

        // Each drive counts by its own multiple, and a very slow one counts
        // as no slower than `MOST_SLOWNESS`.
        town.count_drive(20.0, 20.0);
        town.count_drive(120.0, 60.0);
        town.count_drive(400.0, 40.0);
        let commute = town.commute(world.tick()).unwrap();
        assert!((commute - (1.0 + 2.0 + MOST_SLOWNESS) / 3.0).abs() < 1e-5);
        let mut town = Town::new();

        // A rush hour in which drives take half as long again as alone.
        for _ in 0..150 {
            town.count_drive(60.0, 40.0);
        }
        assert!((town.commute(world.tick()).unwrap() - 1.5).abs() < 0.01);
        // Three quiet hours, and then the last few get out of a queue that
        // held each of them up for two minutes.
        for _ in 0..ticks(3.0 * HOUR) {
            town.step(&mut world);
        }
        assert!((town.commute(world.tick()).unwrap() - 1.5).abs() < 0.01);
        for _ in 0..8 {
            town.count_drive(160.0, 40.0);
        }
        let commute = town.commute(world.tick()).unwrap();
        assert!((1.6..1.75).contains(&commute), "{commute}");

        // A rush hour in which everyone is held up like that does show.
        for _ in 0..150 {
            town.count_drive(160.0, 40.0);
        }
        let commute = town.commute(world.tick()).unwrap();
        assert!(commute > SLOW_COMMUTE + 0.5, "{commute}");
        // And is forgotten after a few days of clear roads.
        for _ in 0..3 {
            for _ in 0..ticks(DAY) {
                town.step(&mut world);
            }
            for _ in 0..150 {
                town.count_drive(44.0, 40.0);
            }
        }
        let commute = town.commute(world.tick()).unwrap();
        assert!((1.1..1.2).contains(&commute), "{commute}");
    }

    #[test]
    fn the_demo_town_does_not_find_its_drives_too_slow_on_its_first_morning() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let mut slowest: f32 = 0.0;
        // Through the rush hour and on to the quiet middle of the day.
        while clock(world.tick()) < 13.0 * HOUR {
            town.step(&mut world);
            assert_ne!(town.growth, Growth::SlowCommutes);
            slowest = slowest.max(town.commute(world.tick()).unwrap_or(0.0));
        }
        // There is a queue or two in the rush hour, and it shows, but most
        // people get to work with little trouble. Most of those who live
        // here start work on the second day, so the queues are short.
        assert!((1.03..SLOW_COMMUTE - 0.3).contains(&slowest), "{slowest}");
    }

    #[test]
    fn a_road_built_over_buildings_pulls_them_down_and_a_cut_road_keeps_its_doors() {
        let (mut world, mut town) = street_town();
        let before = buildings(&town).len();
        let homes_before = town.census().homes;
        assert!(homes_before > 3 && before > homes_before as usize);

        // A new road along the north side, through the row of homes.
        world.edit(|graph| {
            let (from, to) = (
                graph.add_node(0.0, -SETBACK),
                graph.add_node(300.0, -SETBACK),
            );
            let (lane, _) = graph.add_road(from, to, 10.0);
            let edit = Edit {
                added_nodes: vec![from, to],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, ())
        });
        // Before anyone new moves to town.
        town.roads_changed(&world);
        let census = town.census();
        assert_eq!((census.homes, census.people, census.workers), (0, 0, 0));
        let left = buildings(&town);
        assert_eq!(left.len(), before - homes_before as usize);
        assert!(left.iter().all(|building| building.taken == 0));

        // The street cut in two: every door is on one of the pieces.
        let street = left[0].door.segment;
        let edit = world.edit(|graph| {
            let road = graph.segment(street).clone();
            let middle = graph.add_node(150.0, 0.0);
            graph.remove_segment(street);
            let pieces = [(road.from, middle), (middle, road.to)].map(|(from, to)| {
                let (lane, _) = graph.add_road(from, to, 10.0);
                graph.edge(lane).segment
            });
            let edit = Edit {
                removed_segments: vec![street],
                added_nodes: vec![middle],
                added_segments: pieces.to_vec(),
                ..Edit::default()
            };
            (edit.clone(), edit)
        });
        town.step(&mut world);
        for building in buildings(&town) {
            assert!(edit.added_segments.contains(&building.door.segment));
            let kerb = world
                .graph()
                .segment(building.door.segment)
                .centre
                .point_at(building.door.along);
            let setback = LANE_WIDTH + PAVEMENT + building.model.size().y / 2.0;
            assert!((kerb.distance(building.pos) - setback).abs() < 0.01);
        }
        // And back on the whole street when the cut is undone.
        assert!(world.undo());
        town.step(&mut world);
        assert!(
            buildings(&town)
                .iter()
                .all(|building| building.door.segment == street)
        );
    }

    /// The people of a town who have a job, each with where they work.
    fn workers(town: &Town) -> Vec<(Entity, Entity)> {
        let mut people = town.entities.query::<(Entity, &Person)>();
        let mut workers: Vec<(Entity, Entity)> = (people.iter())
            .filter_map(|(id, person)| Some((id, person.work?)))
            .collect();
        workers.sort();
        workers
    }

    /// Sets the time of day at which someone's shift starts.
    fn set_shift(town: &mut Town, id: Entity, shift: f32) {
        town.entities.get::<&mut Person>(id).unwrap().shift = shift;
    }

    /// The first worker of the street town, with a shift that is made to
    /// start at `shift`, and where they work.
    fn worker(town: &mut Town, shift: f32) -> (Entity, Entity) {
        let (id, work) = workers(town)[0];
        set_shift(town, id, shift);
        (id, work)
    }

    /// Someone's drive from home to their work ends at step `tick`. They
    /// set off for the shift that starts nearest then.
    fn drive_in(town: &mut Town, graph: &Graph, id: Entity, tick: u64) {
        town.entities.get::<&mut Person>(id).unwrap().bound_for = None;
        ends_drive_in(town, graph, id, tick);
    }

    /// Someone's drive from home to their work ends at step `tick`, for
    /// the shift that they are bound for.
    fn ends_drive_in(town: &mut Town, graph: &Graph, id: Entity, tick: u64) {
        let vehicle = Entity::DANGLING;
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.place = Place::Driving(Drive {
            vehicle,
            from: person.home,
            to: person.work.expect("they have a job"),
            thinking: Thinking {
                choice: Choice::New,
                expected: 20.0,
                empty_roads: 16.0,
                known: 0,
                roads: 1,
            },
            waited: 0.0,
        });
        town.driving.insert(vehicle, id);
        let arrival = Arrival {
            vehicle,
            travel_time: 20.0,
            legs: Vec::new(),
        };
        town.arrived(graph, tick, &arrival);
    }

    /// Whether someone had a shift on a day, and was on time for it.
    fn shift_on(town: &Town, id: Entity, day_wanted: u32) -> Option<bool> {
        let person = town.entities.get::<&Person>(id).unwrap();
        person.shift_on(day_wanted)
    }

    #[test]
    fn a_shift_counts_on_the_day_it_starts_however_early_its_worker_gets_in() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, _) = worker(&mut town, 6.0 * HOUR);
        // They have the job since the start, and have not been in: a
        // shift on the second day, and late for it.
        assert_eq!(shift_on(&town, id, 2), Some(false));
        // In half an hour before the shift: on time.
        drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
        assert_eq!(shift_on(&town, id, 2), Some(true));

        // After a jam someone sets off before midnight for the morning. In
        // at ten to midnight, they are on time for the shift of the third
        // day, and still on time for that of the second.
        drive_in(&mut town, graph, id, step_at(2, 23.8 * HOUR));
        assert_eq!(shift_on(&town, id, 2), Some(true));
        assert_eq!(shift_on(&town, id, 3), Some(true));
        // Nobody came on the fourth day.
        assert_eq!(shift_on(&town, id, 4), Some(false));

        // A little after the start is on time, and more than that is not.
        let start = |day_wanted: u32| step_at(day_wanted, 6.0 * HOUR);
        drive_in(&mut town, graph, id, start(5) + ticks(GRACE) + 5);
        assert_eq!(shift_on(&town, id, 5), Some(false));
        drive_in(&mut town, graph, id, start(6) + ticks(GRACE) - 5);
        assert_eq!(shift_on(&town, id, 6), Some(true));

        // Someone with no way to work for a day and a half, who gets in
        // before the next shift starts, is on time for that one only.
        drive_in(&mut town, graph, id, step_at(9, 5.0 * HOUR));
        assert_eq!(shift_on(&town, id, 7), Some(false));
        assert_eq!(shift_on(&town, id, 8), Some(false));
        assert_eq!(shift_on(&town, id, 9), Some(true));
    }

    #[test]
    fn setting_off_two_days_ahead_for_a_long_drive_leaves_the_mark_of_today() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, work) = worker(&mut town, 6.0 * HOUR);
        let start = |day_wanted: u32| step_at(day_wanted, 6.0 * HOUR);
        // In on time on the second day.
        drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
        // After a jam they allow more than a day for the drive. Home at
        // 15:00, the time to set off for the shift of the third day is
        // long past: they set off before midnight for that of the fourth.
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let home = person.home;
        person.mind.took.insert((home, work), DAY + 6.0 * HOUR);
        town.arrive_at(graph, id, home, step_at(2, 15.0 * HOUR));
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let sets_off = person.wake_at;
        assert_eq!((day(sets_off), person.bound_for), (2, Some(start(4))));
        person.set_out(sets_off);
        // The fourth day has its mark, and the second keeps its own until
        // the pay at midnight. Nobody came on the third.
        let missed = Mark {
            starts: start(4),
            on_time: false,
        };
        assert_eq!(person.mark_on(4), Some(missed));
        assert_eq!(person.shift_on(2), Some(true));
        assert_eq!(person.shift_on(3), Some(false));
        // In on time for the fourth day, they are on time for it.
        ends_drive_in(&mut town, graph, id, start(4) - 5);
        assert_eq!(shift_on(&town, id, 4), Some(true));
    }

    /// Someone sets off for work at step `tick`, for the next shift to
    /// start.
    fn set_out(town: &mut Town, id: Entity, tick: u64) {
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.bound_for = None;
        person.set_out(tick);
    }

    #[test]
    fn the_day_a_job_is_taken_counts_only_a_shift_they_set_off_for() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let all = workers(&town);
        // Everyone has their job from the first step, at 06:00 on the
        // first day. One has a shift at 09:00 and never sets off for it:
        // not counted that day, and counted the next.
        let (idle, _) = all[0];
        set_shift(&mut town, idle, 9.0 * HOUR);
        assert_eq!(shift_on(&town, idle, 1), None);
        assert_eq!(shift_on(&town, idle, 2), Some(false));
        // One sets off for it. Still on the road at midnight, or in an
        // hour late, they are a worker that day, and late.
        let (late, _) = all[1];
        set_shift(&mut town, late, 9.0 * HOUR);
        set_out(&mut town, late, step_at(1, 8.9 * HOUR));
        assert_eq!(shift_on(&town, late, 1), Some(false));
        drive_in(&mut town, graph, late, step_at(1, 10.0 * HOUR));
        assert_eq!(shift_on(&town, late, 1), Some(false));
        // One who sets off and gets in for 09:00 is on time.
        let (prompt, _) = all[2];
        set_shift(&mut town, prompt, 9.0 * HOUR);
        set_out(&mut town, prompt, step_at(1, 8.8 * HOUR));
        drive_in(&mut town, graph, prompt, step_at(1, 8.9 * HOUR));
        assert_eq!(shift_on(&town, prompt, 1), Some(true));
        // One whose shift starts as they take the job has no shift that
        // day, even if they set off: it was not theirs when it started.
        let (new, _) = all[3];
        set_shift(&mut town, new, 6.0 * HOUR);
        set_out(&mut town, new, step_at(1, 6.1 * HOUR));
        assert_eq!(shift_on(&town, new, 1), None);
        assert_eq!(shift_on(&town, new, 2), Some(false));

        // The same on a later day, for someone taken on two hours before
        // their shift starts. They do not set off: not counted that day.
        let (id, old) = all[4];
        town.quit_job(id, step_at(3, 2.0 * HOUR));
        town.take_job(graph, id, other_work(&town, old), step_at(3, 4.0 * HOUR));
        set_shift(&mut town, id, 6.0 * HOUR);
        assert_eq!(shift_on(&town, id, 3), None);
        assert_eq!(shift_on(&town, id, 4), Some(false));
        // They do set off, and get in late: one worker, late.
        set_out(&mut town, id, step_at(3, 5.9 * HOUR));
        assert_eq!(shift_on(&town, id, 3), Some(false));
        drive_in(&mut town, graph, id, step_at(3, 7.0 * HOUR));
        assert_eq!(shift_on(&town, id, 3), Some(false));
    }

    #[test]
    fn the_first_day_in_the_hamlet_counts_those_who_set_off_and_none_is_late() {
        let (mut world, mut town) = gate::tests::hamlet();
        world.budget_mut().set_free(false);
        // Someone on the way to work has the shift from when they set
        // off, and has not made it yet.
        let on_the_way = |town: &Town| {
            let mut people = town.entities.query::<&Person>();
            (people.iter())
                .find(|p| matches!(&p.place, Place::Driving(d) if Some(d.to) == p.work))
                .cloned()
        };
        let driver = loop {
            town.step(&mut world);
            assert_eq!(day(world.tick()), 1, "nobody drove to work");
            if let Some(driver) = on_the_way(&town) {
                break driver;
            }
        };
        assert_eq!(driver.mark_on(1).map(|mark| mark.on_time), Some(false));

        // Nobody builds, so the lanes are as good as empty.
        run_until(&mut town, &mut world, 2, 0.0);
        let record = world.budget().last_day().expect("a day has ended");

        // Those who set off for work have a mark, and each was on time.
        let people = people(&town);
        let set_off = people.iter().filter(|p| p.mark_on(1).is_some()).count() as u32;
        assert!(set_off > 0);
        assert_eq!(
            (record.day, record.workers, record.on_time),
            (1, set_off, set_off)
        );
        // The rest could not have set off in time: they have a job, and
        // are not counted.
        let workers = people.iter().filter(|p| p.work.is_some()).count() as u32;
        assert!(set_off < workers);
    }

    /// A place of work in a town other than `not`.
    fn other_work(town: &Town, not: Entity) -> Entity {
        let mut places = town.entities.query::<(Entity, &Building)>();
        let mut work = places
            .iter()
            .filter(|(_, place)| place.kind == Kind::Office);
        work.find(|&(place, _)| place != not).unwrap().0
    }

    #[test]
    fn a_shift_made_on_time_stays_made_when_the_job_goes_later_that_day() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let all = workers(&town);

        // On time in the morning, and a new job that afternoon with a
        // shift that evening, which they miss.
        let (id, old) = worker(&mut town, 6.0 * HOUR);
        drive_in(&mut town, graph, id, step_at(2, 5.9 * HOUR));
        town.quit_job(id, step_at(2, 15.0 * HOUR));
        assert_eq!(shift_on(&town, id, 2), Some(true));
        let new = other_work(&town, old);
        town.take_job(graph, id, new, step_at(2, 15.0 * HOUR));
        set_shift(&mut town, id, 21.0 * HOUR);
        assert_eq!(shift_on(&town, id, 2), Some(true));
        // From the next day the new job has a shift every day.
        assert_eq!(shift_on(&town, id, 3), Some(false));
        drive_in(&mut town, graph, id, step_at(3, 20.9 * HOUR));
        assert_eq!(shift_on(&town, id, 3), Some(true));

        // On time in the morning, and their place of work is pulled down
        // in the evening.
        let &(other, place) = all.iter().find(|&&(_, work)| work != old).unwrap();
        set_shift(&mut town, other, 6.0 * HOUR);
        drive_in(&mut town, graph, other, step_at(2, 5.9 * HOUR));
        assert!(town.remove(graph, place, step_at(2, 18.0 * HOUR)));
        assert_eq!(
            people(&town)
                .iter()
                .filter(|p| p.work == Some(place))
                .count(),
            0
        );
        assert_eq!(shift_on(&town, other, 2), Some(true));
        let before = town.shifts_on(2);

        // On time in the morning, and gone from town by the evening: the
        // day still counts their shift, once.
        town.leave_town(other, step_at(2, 19.0 * HOUR));
        assert_eq!(town.shifts_on(2), before);
    }

    #[test]
    fn a_shift_missed_stays_missed_when_the_place_of_work_is_built_again() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, work) = worker(&mut town, 6.0 * HOUR);
        // Not in by 15:00 on the second day, when their place of work is
        // pulled down.
        let site = town.building(work).unwrap().site();
        assert!(town.remove(graph, work, step_at(2, 15.0 * HOUR)));
        assert_eq!(shift_on(&town, id, 2), Some(false));
        let before = town.shifts_on(2);

        // It is built again, they are taken on again with a shift that
        // evening, and are on time for it. The day counts them once, as
        // late.
        let again = town.place(graph, site).unwrap();
        town.take_job(graph, id, again, step_at(2, 16.0 * HOUR));
        set_shift(&mut town, id, 21.0 * HOUR);
        drive_in(&mut town, graph, id, step_at(2, 20.9 * HOUR));
        assert_eq!(shift_on(&town, id, 2), Some(false));
        assert_eq!(town.shifts_on(2), before);
        // The next day is a new one.
        drive_in(&mut town, graph, id, step_at(3, 20.9 * HOUR));
        assert_eq!(shift_on(&town, id, 3), Some(true));
    }

    #[test]
    fn a_shift_is_theirs_only_if_they_have_the_job_when_it_starts() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, old) = worker(&mut town, 6.0 * HOUR);
        // Out of work before the shift starts: no shift that day, even
        // for someone who was in early for it.
        drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
        town.quit_job(id, step_at(2, 5.8 * HOUR));
        assert_eq!(shift_on(&town, id, 2), None);

        // Taken on at 10:00 for a job that starts at 06:30: no shift that
        // day, on time or late, whenever they get in.
        let new = other_work(&town, old);
        town.take_job(graph, id, new, step_at(2, 10.0 * HOUR));
        set_shift(&mut town, id, 6.5 * HOUR);
        assert_eq!(shift_on(&town, id, 2), None);
        drive_in(&mut town, graph, id, step_at(2, 11.0 * HOUR));
        assert_eq!(shift_on(&town, id, 2), None);
        assert_eq!(shift_on(&town, id, 3), Some(false));

        // Taken on before the shift starts, they have it that day if they
        // set off for it.
        town.quit_job(id, step_at(4, 3.0 * HOUR));
        assert_eq!(shift_on(&town, id, 4), None);
        town.take_job(graph, id, old, step_at(4, 3.0 * HOUR));
        set_shift(&mut town, id, 6.0 * HOUR);
        assert_eq!(shift_on(&town, id, 4), None);
        drive_in(&mut town, graph, id, step_at(4, 5.9 * HOUR));
        assert_eq!(shift_on(&town, id, 4), Some(true));
    }

    #[test]
    fn a_driver_whose_car_a_road_edit_takes_away_is_not_on_time() {
        let (mut world, mut town) = street_town();
        // Until someone is on the way to work with their shift yet to
        // start.
        let on_the_way = |town: &Town, tick: u64| {
            let mut people = town.entities.query::<(Entity, &Person)>();
            people.iter().find_map(|(id, person)| match &person.place {
                Place::Driving(drive)
                    if Some(drive.to) == person.work && lateness(tick, person.shift) < 0.0 =>
                {
                    Some((id, drive.to))
                }
                _ => None,
            })
        };
        let (id, work) = loop {
            town.step(&mut world);
            assert!(day(world.tick()) < 3, "nobody drove to work");
            if let Some(found) = on_the_way(&town, world.tick()) {
                break found;
            }
        };
        let today = day(world.tick());

        // Every road is taken away, and their car with it.
        let roads: Vec<SegmentId> = world.graph().live_segments().collect();
        for road in roads {
            world.edit(|graph| (crate::editor::demolish(graph, road), ()));
        }
        town.step(&mut world);

        // They are at work, before the shift starts, but did not drive
        // there: a worker that day, and not on time.
        let person = town.entities.get::<&Person>(id).unwrap().clone();
        assert!(matches!(person.place, Place::At(at) if at == work));
        assert!(lateness(world.tick(), person.shift) < 0.0);
        assert_eq!(person.shift_on(today), Some(false));
    }

    /// The street town with a café, at its first step, 06:00, and its
    /// first worker at work at the end of a shift. They would like to go
    /// out, and are not so bored that they must. They have never driven
    /// to the café or home from it, and the drive to work takes them 20
    /// s. Their next shift starts `spare` s later than an outing to the
    /// café lets them be in for it, as they guess the drives on roads
    /// they know nothing of. Gives the worker and the café too.
    fn after_work(spare: f32) -> (World, Town, Entity, Entity) {
        let (world, mut town) = street_town();
        let cafe = put(
            &mut town,
            world.graph(),
            280.0,
            12.0,
            Model::SmallCommercial,
        );
        town.end_stroke();
        let (id, work) = workers(&town)[0];
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let home = person.home;
        person.place = Place::At(work);
        (person.fun, person.fun_at) = (0.65, 0);
        person.mind.took.insert((home, work), 20.0);
        person.wake_at = 0;
        let mind = person.mind.clone();
        let guess = |from, to| town.guess_with_room(world.graph(), &mind, from, to, 0);
        let (_, shortest, _) = outing(Model::SmallCommercial);
        let least = guess(work, cafe) + shortest + guess(cafe, home) + 20.0 + EARLY;
        set_shift(&mut town, id, DAWN + least + spare);
        assert!(!town.must_go_out(&world, id, cafe));
        (world, town, id, cafe)
    }

    /// Where someone whose time to decide has come heads for.
    fn heads_for(town: &mut Town, world: &mut World, id: Entity) -> Option<Entity> {
        let at = town.entities.get::<&Person>(id).unwrap().wake_at;
        town.wake(world, id, at);
        let person = town.entities.get::<&Person>(id).unwrap();
        match &person.place {
            Place::Driving(drive) => Some(drive.to),
            Place::At(_) => person.held.map(|(to, _)| to),
        }
    }

    #[test]
    fn someone_goes_out_after_work_only_if_they_have_the_time_before_the_next_shift() {
        // Time for the drives, the shortest stay at the café and a second
        // more: they go.
        let (mut world, mut town, id, cafe) = after_work(1.0);
        assert_eq!(heads_for(&mut town, &mut world, id), Some(cafe));
        // A second short of that, and so with time for the drives and
        // most of the stay: straight home, to set off for work in time.
        let (mut world, mut town, id, _) = after_work(-1.0);
        let home = town.entities.get::<&Person>(id).unwrap().home;
        assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
        // The time to set off for the next shift passed a second ago.
        // That is no day to spare: home, and in to work late.
        let (mut world, mut town, id, _) = after_work(0.0);
        set_shift(&mut town, id, DAWN + 20.0 + EARLY - 1.0);
        assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
        // The next shift starts in half a second. That is no day to
        // spare either.
        let (mut world, mut town, id, _) = after_work(0.0);
        set_shift(&mut town, id, DAWN + 0.5);
        assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
    }

    #[test]
    fn someone_who_stayed_in_for_a_jam_goes_out_again_once_the_jam_is_forgotten() {
        // Half an hour to spare on clear roads, and a drive to the café
        // at the first step that lost four hours on its first lane.
        let jammed = || {
            let (world, mut town, id, cafe) = after_work(0.5 * HOUR);
            let graph = world.graph();
            let work = town.entities.get::<&Person>(id).unwrap().work.unwrap();
            let door = |building: Entity| town.building(building).unwrap().door;
            let alone = |lane| graph.free_flow_time(lane);
            let (way, clear) = way_between(graph, door(work), door(cafe), alone).unwrap();
            let lost = |place: usize| if place == 0 { 4.0 * HOUR } else { 0.0 };
            let drove = Arrival {
                vehicle: Entity::DANGLING,
                travel_time: clear + lost(0),
                legs: (way.edges.iter().enumerate())
                    .map(|(place, &edge)| Leg {
                        edge,
                        seconds: alone(edge) + lost(place),
                        share: 1.0,
                    })
                    .collect(),
            };
            let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            person.mind.learn(graph, (work, cafe), &drove, 0);
            (world, town, id, cafe)
        };
        // With the jam in mind there is no time: home.
        let (mut world, mut town, id, _) = jammed();
        let home = town.entities.get::<&Person>(id).unwrap().home;
        assert_eq!(heads_for(&mut town, &mut world, id), Some(home));

        // Fifteen days on, at the same hour, they have all but forgotten
        // it, and go out. Nothing forces them: they are as happy as then.
        let (mut world, mut town, id, cafe) = jammed();
        for _ in 0..ticks(15.0 * DAY) {
            world.step();
        }
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        (person.fun_at, person.wake_at) = (world.tick(), world.tick());
        assert!(!town.must_go_out(&world, id, cafe));
        assert_eq!(heads_for(&mut town, &mut world, id), Some(cafe));
    }

    #[test]
    fn someone_a_day_from_moving_out_bored_goes_out_after_work_whatever_the_time() {
        // The second day, with the time to set off for the next shift
        // just past: no time for an outing, and little left of their
        // last fun. They have been bored for `bored_for` s, their drive
        // to work takes `commute` times as long as alone, and their home
        // is `changed`. Gives whether they go out.
        let goes_out = |bored_for: Option<f32>, commute: f32, changed: &dyn Fn(&mut Building)| {
            let (mut world, mut town, id, cafe) = after_work(0.0);
            for _ in 0..ticks(1.5 * DAY) {
                world.step();
            }
            let tick = world.tick();
            set_shift(&mut town, id, clock(tick) + 20.0 + EARLY - 1.0);
            let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            (person.fun, person.fun_at, person.wake_at) = (0.1, tick, tick);
            person.bored_since = bored_for.map(|bored_for| tick - ticks(bored_for));
            person.commute = commute;
            let home = person.home;
            changed(town.entities.query_one_mut::<&mut Building>(home).unwrap());
            heads_for(&mut town, &mut world, id) == Some(cafe)
        };
        let as_it_is = |_: &mut Building| {};
        // Bored for that long: tomorrow may be too late.
        assert!(goes_out(Some(GOES_OUT_BORED_FOR + 1.0), 1.0, &as_it_is));
        // Not yet: it can wait, and they keep their hours.
        assert!(!goes_out(Some(GOES_OUT_BORED_FOR - 1.0), 1.0, &as_it_is));
        // As little fun left, by a park that keeps them from being bored.
        assert!(!goes_out(None, 1.0, &|home| home.by_a_park = true));
        // Bored for a day in a terrace by a factory, with a bad drive to
        // work: the café would not end it, so there is no help in going.
        const { assert!(GOES_OUT_BORED_FOR < DAY) };
        let noisy = |home: &mut Building| {
            (home.model, home.noisy_work) = (Model::MediumResidential, Some(Model::SteelMill));
        };
        assert!(!goes_out(Some(DAY), 4.0, &noisy));
    }

    #[test]
    fn someone_home_after_the_time_to_set_off_goes_in_late_while_the_shift_is_worth_it() {
        let (_, mut town) = street_town();
        // A shift at 08:00 and a drive of 20 s: they set off at 05:42.
        let (id, _) = worker(&mut town, 8.0 * HOUR);
        let mut person = Person::clone(&town.entities.get::<&Person>(id).unwrap());
        let at = |day_wanted: u32, hour: f32| step_at(day_wanted, hour * HOUR);
        let in_time = |day_wanted: u32| {
            let sets_off = step_at(day_wanted, 8.0 * HOUR - 20.0 - EARLY);
            (sets_off, at(day_wanted, 8.0))
        };
        // Home before that: they wait for the time, however near it is.
        assert_eq!(person.next_shift(at(2, 5.5), 20.0), in_time(2));
        assert_eq!(person.next_shift(in_time(2).0 - 5, 20.0), in_time(2));
        // Home after it: they set off at once, late for today's shift.
        let late = |tick: u64| (tick + 1, at(2, 8.0));
        assert_eq!(person.next_shift(at(2, 6.0), 20.0), late(at(2, 6.0)));
        // Up to seven hours after: they would be in with an hour left.
        assert_eq!(person.next_shift(at(2, 12.6), 20.0), late(at(2, 12.6)));
        assert_eq!(person.next_shift(at(2, 12.8), 20.0), in_time(3));
        // Not on the day they took the job, and again the day after.
        person.hired_at = at(2, 0.5);
        assert_eq!(person.next_shift(at(2, 6.0), 20.0), in_time(3));
        let tick = at(3, 6.0);
        assert_eq!(person.next_shift(tick, 20.0), (tick + 1, at(3, 8.0)));
        // A shift at 01:00 is tomorrow's by the time they set off for it.
        (person.hired_at, person.shift) = (0, HOUR);
        let tick = at(1, 23.0);
        assert_eq!(person.next_shift(tick, 20.0), (tick + 1, at(2, 1.0)));
    }

    #[test]
    fn someone_who_gets_home_late_for_their_shift_sets_off_at_once() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, work) = worker(&mut town, 8.0 * HOUR);
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let home = person.home;
        person.mind.took.insert((home, work), 20.0);
        let plans = |town: &mut Town, tick: u64| {
            town.arrive_at(graph, id, home, tick);
            let person = town.entities.get::<&Person>(id).unwrap();
            (person.wake_at, person.bound_for)
        };
        // Home at 06:00 on the second day, after the time to set off.
        let late = step_at(2, 6.0 * HOUR);
        let today = Some(step_at(2, 8.0 * HOUR));
        assert_eq!(plans(&mut town, late), (late + 1, today));
        // Home at 13:00, with the shift nearly over: tomorrow, in time.
        let too_late = step_at(2, 13.0 * HOUR);
        let in_time = step_at(3, 8.0 * HOUR - 20.0 - EARLY);
        let tomorrow = Some(step_at(3, 8.0 * HOUR));
        assert_eq!(plans(&mut town, too_late), (in_time, tomorrow));
    }

    #[test]
    fn someone_who_goes_in_late_is_late_for_that_shift_however_long_the_drive_takes() {
        let (world, mut town) = street_town();
        let graph = world.graph();
        let (id, work) = worker(&mut town, 8.0 * HOUR);
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let home = person.home;
        person.mind.took.insert((home, work), 18.0);
        // Home at 12:30 on the second day: they set off at once, and the
        // shift of that day is theirs, and missed so far.
        let home_at = step_at(2, 12.5 * HOUR);
        town.arrive_at(graph, id, home, home_at);
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        assert_eq!(person.wake_at, home_at + 1);
        person.set_out(home_at + 1);
        let person = person.clone();
        let missed = |day_wanted: u32| Mark {
            starts: step_at(day_wanted, 8.0 * HOUR),
            on_time: false,
        };
        assert_eq!(
            [2, 3].map(|day| person.mark_on(day)),
            [Some(missed(2)), None]
        );

        // A jam on the way: they are in at 20:06, twelve hours late and
        // nearer the next shift than their own. Still late for their own,
        // not early for the next, and they stay an hour or two, not the
        // night and the day after.
        let in_at = step_at(2, 20.1 * HOUR);
        ends_drive_in(&mut town, graph, id, in_at);
        let person = Person::clone(&town.entities.get::<&Person>(id).unwrap());
        assert_eq!(
            [2, 3].map(|day| person.mark_on(day)),
            [Some(missed(2)), None]
        );
        assert_eq!(person.shift_on(2), Some(false));
        let stays = (person.wake_at - in_at) as f32 * DT;
        assert!(stays <= HOUR + LEAVING_OVER + DT, "{stays} s");
        // What the way took them at that hour, 20 s, is not what they
        // allow for it in the morning.
        assert_eq!(person.mind.took[&(home, work)], 18.0);
    }

    #[test]
    fn the_same_town_plays_out_the_same_way_every_time() {
        let play = || {
            let mut world = World::new(maps::demo());
            let mut town = demo(world.graph());
            for _ in 0..9000 {
                town.step(&mut world);
            }
            let mut vehicles = world.entities().query::<&crate::vehicle::Motion>();
            let along: f32 = vehicles.iter().map(|motion| motion.pos).sum();
            (town.summary(&world), world.vehicle_count(), along)
        };
        let (first, second) = (play(), play());
        assert!(first.1 > 10, "{} vehicles", first.1);
        assert_eq!(first, second);
    }

    #[test]
    fn the_inspector_says_who_someone_is_and_why_they_drive_as_they_do() {
        let mut world = World::new(maps::demo());
        let mut town = demo(world.graph());
        // Until someone is on the road.
        while world.vehicle_count() == 0 {
            town.step(&mut world);
        }
        let (&vehicle, &person) = town.driving.iter().next().unwrap();
        assert_eq!(town.driver(vehicle), Some(person));
        let text = town.describe(&world, person).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("Works "), "{text}");
        assert!(lines[1].starts_with("Driving to "), "{text}");
        assert!(lines[2].starts_with("First time on this trip"), "{text}");
        assert!(lines[3].starts_with("Expects "), "{text}");

        let places = town.whereabouts(&world, person).unwrap();
        let (_to, in_vehicle) = places.driving.unwrap();
        assert_eq!(in_vehicle, vehicle);
        assert!(places.now.distance(places.home) < 40.0);

        let home = town.entities.get::<&Person>(person).unwrap().home;
        assert!(town.residents(home).contains(&person));
        assert_eq!(town.building_at(places.home), Some(home));
        assert!(
            town.describe_building(&world, home)
                .unwrap()
                .contains("residents.")
        );
    }
}
