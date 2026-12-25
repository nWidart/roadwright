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
//! hours. They walk, drive to work or catch a bus, head home and sometimes
//! go out somewhere on the way.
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
use crate::graph::{EdgeId, Graph, LANE_WIDTH, Segment, SegmentId};
use crate::progress;
use crate::route::{Door, Way, way_along, way_between};
use crate::vehicle::Leg;
use crate::world::{Arrival, DT, World};

mod areas;
mod commute;
mod economy;
mod environment;
mod exposure;
mod feedback;
pub use feedback::{Comparison, Passes, Peak};
mod frontage;
mod gate;
mod growth;
mod inspection;
mod land;
mod letters;
mod logistics;
pub use logistics::Supply;
mod memory;
mod missions;
mod neighbourhood;
mod placement;
mod report;
mod road_changes;
mod save;
mod scenarios;
mod shop_service;
mod sites;
mod through;
mod transit;
mod trips;
mod walking;

// Short walks use the same compressed clock as visits and shifts.
const WALK_SPEED: f32 = 5.;

pub use areas::AreaPlan;
pub use environment::{AIR_CAP, NOISE_CAP};
pub use gate::Gate;
use logistics::Freight;
pub use missions::{
    Challenge, Delivery, Journey, LevelUp, MET, MissionStatus, Need, PenaltyKind,
    SatisfactionPenalty, ShopOrder, Why, plot_effects, satisfaction,
};
pub use neighbourhood::Influence;
pub use report::{NeedLine, NeedState, PersonLine, Report};
pub use scenarios::OpeningTrip;
use sites::door_reach;
use through::Through;
pub use through::{Crossing, through_drivers_for};

use letters::Letter;
pub use letters::{
    ANSWERED_AT, LEAST_LOST, MOST_LETTERS, OpenLetter, QUICK_DRIVES, Thanks, WRITES_AT,
};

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
    /// Delivered raw materials waiting to be made into goods.
    stock: logistics::Stock,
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

    /// The four corners in order around the plot.
    pub fn corners(&self) -> [Vec2; 4] {
        let plot = self.plot();
        [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, y)| plot.point(x, y))
    }

    /// How much noise nearby industry adds at this building.
    pub(super) fn work_noise(&self) -> f32 {
        self.noisy_work
            .and_then(work_noise)
            .map_or(0.0, |(noise, _)| noise)
    }

    /// The site it stands on.
    pub(crate) fn site(&self) -> Site {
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
    Motorway,
    NoGroundRoad,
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
            NoSite::Motorway => "No driveways on motorways. Try a street.",
            NoSite::NoGroundRoad => "Choose a road at ground level.",
            NoSite::Incoming => "Wait for trips to this building to finish.",
            NoSite::SamePlace => "Choose a different spot.",
            NoSite::ShortRoad => "This road is too short for it.",
            NoSite::Water => "Buildings need dry land.",
            NoSite::Rock => "A mountain is in the way.",
            NoSite::Road => "A road is in the way.",
            NoSite::Building => "Something stands here already.",
            NoSite::LockedTile => "Outside unlocked land. Unlock an adjacent map tile first.",
            NoSite::NeedsFertile => "Farms need fertile green ground.",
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
    Bus(transit::Ride),
    Walking {
        from: Entity,
        to: Entity,
        started: u64,
    },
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
    /// How long a driver alone on the roads loses at junctions, s.
    fn junction_delay(&self) -> f32 {
        SLOWING_AT_JUNCTION * self.roads.saturating_sub(1) as f32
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
        self.seconds * libm::exp2f(-undriven.max(0.0) / FORGETTING)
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
    pub passes: Passes,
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
        if self.passes != Passes::default() {
            let mut notes = Vec::new();
            if self.tried > 0 {
                notes.push(format!("{} tried · {} regular", self.tried, self.uses));
            }
            if self.passes.freight > 0 {
                notes.push(format!(
                    "{} freight {}",
                    self.passes.freight,
                    if self.passes.freight == 1 {
                        "pass"
                    } else {
                        "passes"
                    }
                ));
            }
            if self.passes.buses > 0 {
                notes.push(format!(
                    "{} bus {}",
                    self.passes.buses,
                    if self.passes.buses == 1 {
                        "pass"
                    } else {
                        "passes"
                    }
                ));
            }
            return notes.join(" · ");
        }
        if !self.joined {
            return "Not joined to the town yet".to_string();
        }
        if self.tried == 0 {
            return "No recorded trips yet.".to_string();
        }
        format!(
            "{} tried it · {}",
            count(self.tried as usize, "driver"),
            count(self.uses as usize, "regular user")
        )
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
    /// A completed drive to this job that crossed between two road sections.
    pub(crate) drove_across_blocks: bool,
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
        self.fun * libm::exp2f(-since / FUN_LASTS)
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
    fn clock_in(&mut self, tick: u64) -> bool {
        if self.late_by(tick) > GRACE {
            return false;
        }
        let starts = self.bound_for.unwrap_or_else(|| self.shift_near(tick));
        self.owe(starts);
        let theirs = |mark: &&mut Mark| mark.starts == starts && self.hired_at < starts;
        if let Some(mark) = self.marks.iter_mut().flatten().find(theirs) {
            mark.on_time = true;
            return true;
        }
        false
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
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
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
    areas: Vec<areas::Area>,
    visits: std::collections::VecDeque<areas::Visit>,
    routing: memory::Routing,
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
    #[cfg(feature = "replay")]
    pub replay: Replay,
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
    /// Supplied by the web session each time it opens a town.
    generated_web: bool,
    /// Current shift clock, restored from the world on load.
    pub(crate) staff_tick: u64,
    /// Fraction of one load completed at each producer.
    production: HashMap<Entity, f32>,
    /// Last dispatch attempt failed for lack of a gap.
    blocked_exits: std::collections::HashSet<Entity>,
    land: land::Land,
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
    exposure: exposure::Exposure,
    feedback: feedback::Feedback,
    before_edit: HashMap<(Entity, Entity), f32>,
    /// Latest level-up reward, waiting to be read by the UI.
    last_level_up: Option<LevelUp>,
    /// Original departure while a missed or interrupted rider walks or drives.
    bus_starts: HashMap<Entity, commute::BusStart>,
    /// Workers who left their car at home for this shift.
    bus_returns: HashMap<Entity, Entity>,
    fleet: transit::Fleet,
    lines: Vec<transit::Line>,
    stations: Vec<transit::Station>,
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
            areas: Vec::new(),
            visits: Default::default(),
            routing: Default::default(),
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
            #[cfg(feature = "replay")]
            replay: Replay::default(),
            changed_job: Vec::new(),
            left: (0, 0),
            letters: Vec::new(),
            thanks: Vec::new(),
            no_letter_before: 0,
            gates: Vec::new(),
            through: Through::new(),
            scenario: None,
            generated_web: false,
            staff_tick: 0,
            production: Default::default(),
            blocked_exits: Default::default(),
            land: Default::default(),
            level: 1,
            deck: [0; Model::ALL.len()],
            deck_enabled: false,
            mission_hold: 0.0,
            last_level_up: None,
            commutes: HashMap::new(),
            exposure: Default::default(),
            feedback: Default::default(),
            before_edit: HashMap::new(),
            bus_starts: HashMap::new(),
            bus_returns: HashMap::new(),
            fleet: Default::default(),
            lines: Vec::new(),
            stations: Vec::new(),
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
        self.set_deck_enabled(false);
    }

    /// Clears all live cars, vans and trucks from the roads and puts drivers
    /// cleanly back at their destinations.
    pub fn clear_traffic(&mut self, world: &mut World) {
        world.clear_traffic();
        self.cars_gone(world);
    }

    /// Clears the vehicles under a brush of `radius` m drawn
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

    pub fn deliveries(&self) -> u32 {
        self.freight.inbound.values().map(|h| h.count).sum()
    }

    /// Compare only a resident's own drives to the same job, before
    /// and after the edit. The baseline is for this play session.
    pub fn start_comparison(&mut self) {
        self.feedback.edits += 1;
        self.before_edit.retain(|&(id, work), _| {
            self.entities
                .get::<&Person>(id)
                .is_ok_and(|p| p.work == Some(work))
        });
        self.before_edit.extend(self.commutes.drain());
    }

    pub fn comparison(&self) -> Option<(u32, f32, f32, u32)> {
        if self.before_edit.is_empty() {
            return None;
        }
        let (mut n, mut old, mut new, mut faster) = (0, 0.0, 0.0, 0);
        for (pair, &took) in &self.commutes {
            if let Some(&was) = self.before_edit.get(pair) {
                n += 1;
                old += was;
                new += took;
                faster += u32::from(took < was);
            }
        }
        (n > 0).then_some((n, old / n as f32, new / n as f32, faster))
    }

    /// Update doors and routes even when the editor is paused.
    pub fn sync_roads(&mut self, world: &mut World) {
        if world.road_changes() != self.road_changes {
            self.roads_changed(world);
            self.check_lines(world);
            self.restore_driveways(world);
            world.forget_settled();
        }
    }

    /// Advances the town and the traffic in it by one step.
    pub fn step(&mut self, world: &mut World) {
        self.step_with(world, &mut crate::world::plan::Plan::Local);
    }

    pub(crate) fn step_with(&mut self, world: &mut World, plan: &mut crate::world::plan::Plan) {
        self.sync_roads(world);
        let tick = world.tick();
        let mut woke = false;
        while let Some(&Reverse((at, person))) = self.agenda.peek()
            && at <= tick
        {
            self.agenda.pop();
            woke = true;
            self.wake(world, person, at, plan);
        }
        self.send_through(world);
        self.run_fleet(world);
        self.dispatch_buses(world);
        let loads_before = self.freight.active.len();
        self.step_freight(world);
        if woke || loads_before != self.freight.active.len() {
            self.refresh_activity();
        }
        if tick.is_multiple_of(GROW_EVERY) {
            self.grow(world, None);
        }
        world.record_passes = self.generated_play();
        world.step_with(plan);
        // Drives that finished earlier count for a little less.
        let kept = 1.0 - DT / COMMUTE_MEMORY;
        self.driven *= kept;
        self.slowness *= kept;
        self.drives *= kept;
        let tick = world.tick();
        self.staff_tick = tick;
        let mut loads = 0;
        let mut funding = 0;
        if self.generated_play() {
            self.observe_noise(world);
        }
        for arrival in world.arrivals() {
            if let Some(collected) = self.bus_arrived(world, arrival.vehicle) {
                funding += collected;
                continue;
            }
            if self.freight_arrived(tick, arrival) {
                loads += 1;
            } else {
                self.arrived(world.graph(), tick, arrival);
                self.crossed(world.graph(), tick, arrival);
            }
        }
        if self.generated_play() {
            if !world.arrivals().is_empty() || self.exposure.fields.next_shift == tick {
                self.refresh_activity();
            }
            self.feedback.observe(world, &self.built, loads as u32);
        } else if loads > 0 {
            self.exposure.forget_vehicles(&self.freight);
        }
        world.budget_mut().fund_service(funding);
        world.budget_mut().pay_deliveries(loads);
        self.answer_letters(world.budget_mut(), tick);
        self.check_level_up(world);
        if day(tick) != day(tick - 1) {
            self.midnight_letters(world);
            if self.generated_play() {
                self.exposure.midnight(tick);
            }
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
        let taxes = self.assess(world);
        world
            .budget_mut()
            .settle(ended, workers, on_time, crossings, taxes);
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
        (drives > 0.0).then_some((self.slowness + stuck * MOST_SLOWNESS) / drives)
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
            drive_time: (self.drives > 0.0).then_some(self.driven / self.drives),
            most_people: self.most_people,
            moved_out: self.moved_out.len() as u32,
            changed_job: self.changed_job.len() as u32,
        }
    }

    /// The person driving a vehicle.
    pub fn driver(&self, vehicle: Entity) -> Option<Entity> {
        self.driving.get(&vehicle).copied()
    }

    /// The destination and the person whose car to draw. Freight has no resident driver.
    pub fn parking_trip(&self, vehicle: Entity) -> Option<(Entity, Entity)> {
        if let Some(person) = self.driver(vehicle) {
            let p = self.entities.get::<&Person>(person).ok()?;
            if let Place::Driving(drive) = &p.place {
                return Some((drive.to, person));
            }
        }
        self.freight
            .active
            .get(&vehicle)
            .map(|load| (load.to, vehicle))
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

    /// How many people are in a building now.
    pub fn visitors(&self, building: Entity) -> u32 {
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

/// Transient observations for the generated-town replay. Never saved.
#[cfg(feature = "replay")]
#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replay {
    journeys: u32,
    work_arrivals: u32,
    first_work: Option<u64>,
    shoppers: u32,
    job_changes: u32,
    /// Optional per-window sample of completed private commutes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drives: Option<Vec<(u32, u32, u32, bool)>>,
}

#[cfg(test)]
mod tests;
