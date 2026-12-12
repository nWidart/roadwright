//! Changing roads that are there to another kind in place, as the upgrade
//! tool of Cities: Skylines does: click a road, or drag along a chain of
//! them, and each becomes the kind of road chosen.
//!
//! A road keeps its curve and its junctions; only its lanes and its speed
//! limit change. A road is the kind chosen already only if both are those
//! of that kind: a one-way street made a slip road changes its speed alone.
//! A one-way road runs the way the pointer was dragged along it. Clicked, a
//! two-way road keeps the lane that was clicked, and a one-way road chosen
//! again is turned round.
//!
//! The lanes added by the kerb of a one-way road beside slip roads are not
//! part of the kind of road it is. It keeps them when it changes, unless it
//! is turned round.
//!
//! Like a planned road, an upgrade is worked out first and built only if it
//! can be: a wider road must keep clear of the roads beside it and have
//! room for its junctions. The buildings along it are pushed back to make
//! room, with the people in them, or pulled down where there is no room
//! behind them (see `Town::make_room`). The traffic on a changed road moves
//! over to its new lanes (see `world`). Its new lanes start without the
//! arrows painted on the old ones, which come back with them on undo.

use std::fmt;

use glam::Vec2;

use crate::budget;
use crate::catalogue::{self, ROADS, kmh};
use crate::curve::Path;
use crate::editor::{self, Anchor, Problem};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, MOST_LANES, NodeId, SegmentId};
use crate::progress::{self, Unlock};
use crate::roundabout;
use crate::town::{Room, Town, count};
use crate::world::World;

/// A pointer that moves less than this, m, clicks rather than drags.
const CLICK: f32 = 1.0;

/// A road the pointer went over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub segment: SegmentId,
    /// Whether a one-way road made of it should run from its `from` end to
    /// its `to` end, if the pointer said.
    pub forward: Option<bool>,
}

/// The roads that a pointer which went through `path` picks, in the order
/// it came to them. Each is the road within `reach` of a point of the path,
/// away from the junctions at its ends. A path that hardly moves is a click
/// on the road nearest its end.
pub fn picks(graph: &Graph, path: &[Vec2], reach: f32) -> Vec<Pick> {
    let Some(&last) = path.last() else {
        return Vec::new();
    };
    if path.iter().all(|point| point.distance(path[0]) < CLICK) {
        return click(graph, last, reach).into_iter().collect();
    }
    // Each road, with where along it the pointer first and last was.
    let mut found: Vec<(SegmentId, f32, f32)> = Vec::new();
    for &point in path {
        let Some((segment, along)) = graph.nearest_segment(point, reach) else {
            continue;
        };
        let (start, end) = graph.setbacks(segment);
        if along < start || along > graph.segment(segment).centre.length() - end {
            continue;
        }
        match found.iter_mut().find(|(other, ..)| *other == segment) {
            Some((_, _, last)) => *last = along,
            None => found.push((segment, along, along)),
        }
    }
    // Where the pointer did not go along a road, the way from the road
    // before or to the road after says which way it went.
    let shared = |a: SegmentId, b: SegmentId| -> Option<NodeId> {
        let (a, b) = (graph.segment(a), graph.segment(b));
        [a.from, a.to]
            .into_iter()
            .find(|&node| node == b.from || node == b.to)
    };
    (0..found.len())
        .map(|index| {
            let (segment, first, last) = found[index];
            let road = graph.segment(segment);
            let before = index.checked_sub(1).map(|before| found[before].0);
            let after = found.get(index + 1).map(|after| after.0);
            let forward = if (last - first).abs() >= CLICK {
                Some(last > first)
            } else if let Some(node) = before.and_then(|before| shared(segment, before)) {
                Some(node == road.from)
            } else {
                after
                    .and_then(|after| shared(segment, after))
                    .map(|node| node == road.to)
            };
            Pick { segment, forward }
        })
        .collect()
}

/// The road clicked at `point`. On a two-way road, the side clicked says
/// which way a one-way road made of it would run: traffic keeps right.
fn click(graph: &Graph, point: Vec2, reach: f32) -> Option<Pick> {
    let (segment, along) = graph.nearest_segment(point, reach)?;
    let road = graph.segment(segment);
    let forward = (!road.backward.is_empty()).then(|| {
        let direction = road.centre.direction_at(along);
        (point - road.centre.point_at(along)).dot(direction.perp()) >= 0.0
    });
    Some(Pick { segment, forward })
}

/// What one road becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub segment: SegmentId,
    /// The kind of road it is now: its lanes without those added beside
    /// slip roads.
    pub was: Lanes,
    /// Its speed limit now, m/s.
    pub speed_was: f32,
    /// The kind of road it becomes: the kind chosen, or, on the ring of a
    /// roundabout, a one-way road (see `kind_built`).
    pub kind: Lanes,
    /// The lanes it gets: those of its new kind and, if it still runs the
    /// way it did, those it had beside slip roads.
    pub lanes: Lanes,
    /// The speed limit it gets, m/s: the one chosen, or, on the ring of a
    /// roundabout, the one it had, as a ring stays slow.
    pub speed: f32,
    /// Whether it is rebuilt from its `to` end to its `from` end.
    pub reversed: bool,
}

impl Change {
    /// What becomes of a road that was picked, made into a road with
    /// `lanes` and `speed_limit`. `None` if it is that already.
    fn of(graph: &Graph, pick: Pick, lanes: Lanes, speed_limit: f32) -> Option<Change> {
        let road = graph.segment(pick.segment);
        let had = road.lanes();
        let was = had.kind();
        let ring = roundabout::is_ring(graph, pick.segment);
        let lanes = kind_built(lanes, ring);
        let speed_limit = if ring { road.speed_limit } else { speed_limit };
        // Two kinds of road may have the same lanes and differ in speed.
        // Speeds from the page are rounded a little differently.
        let same_speed = (road.speed_limit - speed_limit).abs() < 0.01;
        let already = was == lanes && same_speed;
        // A one-way road runs the way the pointer said, or, clicked, turns
        // round if it is that road already. The ring of a roundabout always
        // runs the way it goes round.
        let reversed =
            !ring && lanes.backward == 0 && !pick.forward.unwrap_or(was.backward > 0 || !already);
        let same = already && !reversed;
        // The lanes beside its slip roads stay by the kerb, so that the
        // slip roads keep their lanes and the lanes that go on stay where
        // they are. Turned round, the road has its slip roads at the wrong
        // end, and a road has no more than `MOST_LANES` lanes one way.
        let kept = if reversed {
            0
        } else {
            had.added.min(MOST_LANES - lanes.forward)
        };
        let built = (0..kept).fold(lanes, |lanes, _| lanes.with_lane_by_kerb(true));
        (!same).then_some(Change {
            segment: pick.segment,
            was,
            speed_was: road.speed_limit,
            kind: lanes,
            lanes: built,
            speed: speed_limit,
            reversed,
        })
    }
}

/// The kind of road that a road gets when `lanes` are chosen for it: the
/// ring of a roundabout stays one-way, with as many lanes as the kind
/// chosen has each way.
fn kind_built(lanes: Lanes, ring: bool) -> Lanes {
    if ring {
        Lanes::one_way(lanes.forward)
    } else {
        lanes
    }
}

/// Why an upgrade cannot be built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    /// The road chosen, by its name in the road tool, is not unlocked yet.
    Locked { name: &'static str, people: u32 },
    /// A changed road would not be allowed, as a new road would not.
    Road(Problem),
    /// A lane added by the kerb would run along less than `LEAST_STRETCH`
    /// of road.
    Short,
}

impl Trouble {
    /// Where on the map the trouble is.
    pub fn at(&self) -> Option<Vec2> {
        match *self {
            Trouble::Locked { .. } | Trouble::Short => None,
            Trouble::Road(problem) => problem.at(),
        }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Trouble::Locked { name, people } => {
                write!(out, "{name} unlocks at City Level {people}.")
            }
            Trouble::Road(problem) => problem.fmt(out),
            Trouble::Short => write!(out, "A new lane needs {LEAST_STRETCH:.0} m of road."),
        }
    }
}

/// Roads worked out to be changed, but not changed yet.
#[derive(Clone, Debug)]
pub struct Upgrade {
    /// How many roads the pointer picked, changed or not.
    pub picked: usize,
    /// The kind of road chosen, or, if no road changes, the kind of the
    /// first road picked, which may differ from it on the ring of a
    /// roundabout.
    pub lanes: Lanes,
    pub changes: Vec<Change>,
    pub speed_limit: f32,
    /// The middle of each changed road, in the order of `changes`, the way
    /// the traffic of a one-way road runs.
    pub lines: Vec<Path>,
    /// The buildings that wider roads push back or pull down.
    pub room: Room,
    /// What the change costs, in metres of road: see `budget::cost`.
    pub cost: i32,
    pub problem: Option<Trouble>,
}

impl Upgrade {
    /// What to tell the player: what is wrong, or how much road changes and
    /// how its lanes change, or its speed limit if its lanes stay, each
    /// part apart from the next by " · ", or that the roads picked are of
    /// the kind chosen already.
    pub fn summary(&self) -> String {
        if let Some(problem) = self.problem {
            return problem.to_string();
        }
        if self.changes.is_empty() {
            return match self.picked {
                0 => String::new(),
                _ => format!("Already {}", label(self.lanes)),
            };
        }
        let length: f32 = self.lines.iter().map(Path::length).sum();
        let mut said = vec![count(self.changes.len(), "road"), format!("{length:.0} m")];
        let (kept, changed): (Vec<&Change>, Vec<&Change>) =
            (self.changes.iter()).partition(|change| change.was == change.kind);
        // Each kind of road built, after the kinds of road made into it.
        for built in once(changed.iter().map(|change| label(change.kind))) {
            let into = changed.iter().filter(|change| label(change.kind) == built);
            let was = once(into.map(|change| label(change.was)));
            said.push(format!("{} → {built}", was.join(", ")));
        }
        // Roads that keep their lanes and get another speed limit: the
        // kinds of road that differ in speed alone.
        let speed = kmh(self.speed_limit);
        let slower_or_faster = (kept.iter())
            .map(|change| kmh(change.speed_was))
            .filter(|&was| was != speed);
        let was = once(slower_or_faster.map(|was| was.to_string()));
        if !was.is_empty() {
            said.push(format!("{} → {speed} km/h", was.join(", ")));
        }
        // One-way roads that only change the way they run.
        let turned = kept.iter().filter(|change| change.reversed).count();
        if turned > 0 {
            said.push(format!("{turned} turned round"));
        }
        said.extend(self.room.said());
        said.join(" · ")
    }
}

/// Each of `things` once, in the order they first come.
fn once(things: impl Iterator<Item = String>) -> Vec<String> {
    let mut found = Vec::new();
    for thing in things {
        if !found.contains(&thing) {
            found.push(thing);
        }
    }
    found
}

/// How a kind of road is put to the player, by its lanes.
pub fn label(lanes: Lanes) -> String {
    match (lanes.forward, lanes.backward) {
        (1, 0) => "one-way, 1 lane".to_string(),
        (forward, 0) => format!("one-way, {forward} lanes"),
        (forward, backward) => format!("{forward}+{backward} lanes"),
    }
}

/// Works out what making each road of `picks` a road with `lanes` and
/// `speed_limit` would do, in a town that has had `most_people`.
pub fn plan(
    graph: &Graph,
    town: &Town,
    most_people: u32,
    picks: &[Pick],
    lanes: Lanes,
    speed_limit: f32,
) -> Upgrade {
    let changes: Vec<Change> = picks
        .iter()
        .filter_map(|&pick| Change::of(graph, pick, lanes, speed_limit))
        .collect();
    let mut upgrade = Upgrade {
        picked: picks.len(),
        // With no road to change, each road picked is the kind it would
        // become already: the first says what that is.
        lanes: match (changes.is_empty(), picks.first()) {
            (true, Some(pick)) => graph.segment(pick.segment).lanes().kind(),
            _ => lanes,
        },
        changes: Vec::new(),
        speed_limit,
        lines: Vec::new(),
        room: Room::default(),
        cost: 0,
        problem: None,
    };
    if changes.is_empty() {
        return upgrade;
    }
    let mut trial = graph.clone();
    let edit = rebuild(&mut trial, &changes);
    let lines = edit
        .added_segments
        .iter()
        .map(|&segment| trial.segment(segment).centre.clone())
        .collect();
    // Each road changed must be a kind that is unlocked: the ring of a
    // roundabout is checked as the one-way road it stays.
    let locked = changes.iter().find_map(|change| {
        let kind = change.kind;
        Unlock::road(kind, catalogue::area(change.speed))
            .filter(|&unlock| !progress::is_unlocked(unlock, most_people))
            .map(|unlock| Trouble::Locked {
                // Roads that unlock together have the same lanes: the speed
                // says which of them was chosen.
                name: (ROADS.iter())
                    .find(|road| road.lanes == kind && road.speed == kmh(speed_limit))
                    .map_or(unlock.name(), |road| road.name),
                people: progress::unlocks_at(unlock).unwrap_or(0),
            })
    });
    let problem = locked.or_else(|| {
        edit.added_segments
            .iter()
            .find_map(|&segment| road_problem(&mut trial, segment))
    });
    upgrade.room = town.make_room(&trial, &edit);
    upgrade.cost = budget::cost(&trial, &edit);
    upgrade.changes = changes;
    upgrade.lines = lines;
    upgrade.problem = problem;
    upgrade
}

/// The least length of road, m, that a lane added by its kerb may run
/// along: room for the lane to open, some lane, and room to merge again.
pub const LEAST_STRETCH: f32 = 20.0;

/// A lane added along part of a road that would end less than this, m,
/// from an end of the road runs on to that end instead, so that the road
/// is not left with a piece too short to drive.
const SNAP: f32 = 15.0;

/// The most roads in a line that a lane added along a road runs through.
const MOST_ROADS: usize = 32;

/// The stretch of one road that gets a lane more by its kerb, in metres
/// along the middle of the road from its `from` end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    pub segment: SegmentId,
    pub from: f32,
    pub to: f32,
    /// The lanes the road has along the stretch.
    pub lanes: Lanes,
}

/// A lane worked out to be added by the kerb of a stretch of road, from
/// where the player first clicked to where the pointer is, but not added
/// yet.
#[derive(Clone, Debug)]
pub struct AddLane {
    /// What the lane costs, does to the buildings beside the road, and what
    /// is wrong with it. Its `changes` are empty: build it with
    /// `build_add_lane`, which cuts the roads where the lane starts and
    /// ends.
    pub upgrade: Upgrade,
    /// The stretch of each road that gets the lane, in the order the roads
    /// lie along the line. Empty before the first click, when the start and
    /// the end are the same place.
    pub stretches: Vec<Stretch>,
    /// The place on the kerb nearest the pointer, where the lane would end.
    pub anchor: Vec2,
    /// Unit direction across the road from the kerb out into the new lane,
    /// at `anchor`.
    pub outward: Vec2,
    /// Points along the middle of the new lane, from one end to the other.
    pub strip: Vec<Vec2>,
    /// Whether the new lane runs on into a lane that a road on the line
    /// has by its kerb already, such as one beside a slip road: the lane
    /// is made longer, not added beside it.
    pub extends: bool,
}

impl AddLane {
    /// Whether the lane can be built: it has a stretch of road and nothing
    /// is wrong with it.
    pub fn buildable(&self) -> bool {
        self.upgrade.problem.is_none() && !self.stretches.is_empty()
    }
}

/// How far out from the middle of a road with `lanes` its kerb is on the
/// right, as seen from its `from` end, if `right`, else on the left, m.
fn kerb_on(lanes: Lanes, right: bool) -> f32 {
    let (right_kerb, left_kerb) = lanes.kerbs();
    if right { right_kerb } else { left_kerb }
}

/// The road whose side `point` is over: over the road, or over the place
/// beside its kerb where a lane added there would go, or within `reach` of
/// that. Returns the road, how far along its middle the place nearest the
/// pointer is, and whether the pointer is on the right of the road, as seen
/// from its `from` end. Where two roads are in reach, the one whose kerb
/// the pointer is least far beyond is the one.
pub fn road_side_at(graph: &Graph, point: Vec2, reach: f32) -> Option<(SegmentId, f32, bool)> {
    graph
        .live_segments()
        .filter_map(|segment| {
            let road = graph.segment(segment);
            let lanes = road.lanes();
            let most = lanes.half_width() + LANE_WIDTH + reach;
            let (along, apart) = road.centre.nearest_within(point, most)?;
            let across = road.centre.direction_at(along).perp();
            let right = (point - road.centre.point_at(along)).dot(across) >= 0.0;
            let beyond = apart - kerb_on(lanes, right);
            (beyond <= LANE_WIDTH + reach).then_some((segment, along, right, beyond))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .map(|(segment, along, right, _)| (segment, along, right))
}

/// One road of the line of roads that a lane is added along.
#[derive(Clone, Copy, Debug)]
struct Link {
    segment: SegmentId,
    /// Whether the road runs against the line: from its `to` end.
    flipped: bool,
    /// How far along the line the road starts, m.
    start: f32,
    length: f32,
}

impl Link {
    /// How far from the end of the road the line comes in by a place is,
    /// given how far it is from its `from` end, or the other way round.
    fn flip(&self, distance: f32) -> f32 {
        if self.flipped {
            self.length - distance
        } else {
            distance
        }
    }

    /// How far along the line a place `along` the middle of the road is.
    fn on_line(&self, along: f32) -> f32 {
        self.start + self.flip(along)
    }

    /// How far along the middle of the road a place `on_line` is.
    fn along(&self, on_line: f32) -> f32 {
        self.flip(on_line - self.start)
    }
}

/// The roads that `first` carries straight on into through nodes where
/// only two roads meet, one after the other, going on from `node`, its end
/// `ahead` of it on the line or behind. Each comes with whether it runs
/// against the line. A road comes in only if `fits`, given it and that,
/// says it may. Stops where the line comes round to a road in `seen`, or
/// at `MOST_ROADS`.
fn walk(
    graph: &Graph,
    first: SegmentId,
    mut node: NodeId,
    ahead: bool,
    seen: &mut Vec<SegmentId>,
    fits: impl Fn(SegmentId, bool) -> bool,
) -> Vec<(SegmentId, bool)> {
    let (mut roads, mut here) = (Vec::new(), first);
    while seen.len() < MOST_ROADS && graph.segments_at(node).len() == 2 {
        let Some(next) = graph.carries_on(node, here) else {
            break;
        };
        let road = graph.segment(next);
        // Ahead, a road that runs with the line leaves the node; behind,
        // it comes to it.
        let flipped = (road.from == node) != ahead;
        if seen.contains(&next) || !fits(next, flipped) {
            break;
        }
        seen.push(next);
        roads.push((next, flipped));
        node = if road.from == node {
            road.to
        } else {
            road.from
        };
        here = next;
    }
    roads
}

/// `first`, and the roads it carries straight on into both ways (see
/// `walk`), in a line from one end to the other that runs the way of
/// `first`. Returns the line, and where `first` is in it.
fn line_through(
    graph: &Graph,
    first: SegmentId,
    fits: impl Fn(SegmentId, bool) -> bool,
) -> (Vec<Link>, usize) {
    let road = graph.segment(first);
    let mut seen = vec![first];
    let ahead = walk(graph, first, road.to, true, &mut seen, &fits);
    let behind = walk(graph, first, road.from, false, &mut seen, &fits);
    let at = behind.len();
    let mut start = 0.0;
    let line = (behind.into_iter().rev())
        .chain([(first, false)])
        .chain(ahead)
        .map(|(segment, flipped)| {
            let length = graph.segment(segment).centre.length();
            let link = Link {
                segment,
                flipped,
                start,
                length,
            };
            start += length;
            link
        })
        .collect();
    (line, at)
}

/// Where a lane added along part of a road `length` long, with `setbacks`
/// inside the junctions at its ends, starts or ends, given `at` metres
/// along it: at an end of the road if that would leave less than `SNAP`
/// of road beyond the junction there.
fn snap(at: f32, length: f32, (start, end): (f32, f32)) -> f32 {
    let (before, after) = (at - start, length - end - at);
    if before.min(after) >= SNAP {
        at
    } else if before < after {
        0.0
    } else {
        length
    }
}

/// The same lanes with one lane more by the kerb: forward if `forward`,
/// else back. Unlike `Lanes::with_lane_by_kerb`, a one-way road gets the
/// lane as one of its own, not as one beside a slip road.
pub(crate) fn one_more(lanes: Lanes, forward: bool) -> Lanes {
    if forward {
        Lanes {
            forward: lanes.forward + 1,
            ..lanes
        }
    } else {
        Lanes {
            backward: lanes.backward + 1,
            ..lanes
        }
    }
}

/// Whether `far`, the road next to `near` along the line, has the lane
/// that would be added to `near` already: its lanes are those of `near`
/// with one more by the kerb, on the `right` side or not of a line whose
/// lanes `forward` get it. Returns whether that lane is one beside slip
/// roads, if it has it.
fn has_the_lane(
    graph: &Graph,
    near: &Link,
    far: &Link,
    forward: bool,
    right: bool,
) -> Option<bool> {
    // Lanes as seen along the line.
    let lanes = |link: &Link| {
        let lanes = graph.segment(link.segment).lanes();
        match link.flipped {
            true => Lanes {
                forward: lanes.backward,
                backward: lanes.forward,
                ..lanes
            },
            false => lanes,
        }
    };
    let (near, far) = (lanes(near), lanes(far));
    // Slip road lanes lie by the right kerb of a one-way road.
    let beside_slip = near.backward == 0 && right && far == near.with_lane_by_kerb(true);
    (beside_slip || far == one_more(near, forward)).then_some(beside_slip)
}

/// Plans adding a lane by the kerb of a road, from `start`, where the
/// player first clicked, to `end`, where the pointer is now. `start` picks
/// the road and its side (see `road_side_at`). On a two-way road the side
/// says which way the lane runs: traffic keeps right. A one-way road gets
/// one lane more on the side picked.
///
/// The lane runs along the road to the place on it nearest `end`, and on
/// through plain joins into the roads the road carries straight on into,
/// on the same side as its traffic sees it. It stops before a road that
/// has `MOST_LANES` that way already, or is not the same kind, one-way or
/// two-way. It stops before a road that has the lane already, one more by
/// that kerb, and runs on into it when it reaches it: the lane there is
/// made longer. Where `start` is on a road, not beyond its kerb, and the
/// road has a lane by that kerb that a road next to it lacks, the lane
/// runs on from where that lane ends, the end nearer `start`. Where it starts and ends part way along a
/// road, that road is cut there, unless the cut is near an end of the road (see `snap`); a
/// ramp is not cut, and gets the lane all along. The lane opens beside the
/// old lanes where it starts and merges back into them where it ends.
///
/// With `start` and `end` the same, as before the first click, the plan
/// has no stretch, only the place where the lane would start. `None` if
/// no road is there, or if it has as many lanes that way as a road can.
pub fn plan_add_lane(
    graph: &Graph,
    town: &Town,
    start: Vec2,
    end: Vec2,
    reach: f32,
) -> Option<AddLane> {
    let (first, along, right) = road_side_at(graph, start, reach)?;
    let road = graph.segment(first);
    let had = road.lanes();
    let two_way = had.backward > 0;
    // Which way of `first` gets the lane.
    let forward = !two_way || right;
    let fits = |segment: SegmentId, flipped: bool| {
        let lanes = graph.segment(segment).lanes();
        let way = if forward != flipped {
            lanes.forward
        } else {
            lanes.backward
        };
        (lanes.backward > 0) == two_way && (two_way || !flipped) && way < MOST_LANES
    };
    if !fits(first, false) {
        return None;
    }
    let (mut line, at) = line_through(graph, first, fits);
    // Clicked first on a road, on the side of a lane by its kerb that a
    // road next to it on the line lacks, the lane starts where that lane
    // ends (see above).
    let here = line[at].on_line(along);
    let inside = road.centre.nearest(start).1 <= kerb_on(had, right);
    let lacks = |i: usize| has_the_lane(graph, &line[i], &line[at], forward, right).is_some();
    let nearer = inside
        .then(|| {
            let behind = (at > 0 && lacks(at - 1)).then(|| (at - 1, line[at].start));
            let ahead = (at + 1 < line.len() && lacks(at + 1))
                .then(|| (at + 1, line[at].start + line[at].length));
            (behind.into_iter().chain(ahead))
                .min_by(|a, b| (a.1 - here).abs().total_cmp(&(b.1 - here).abs()))
        })
        .flatten();
    let (at, begins) = nearer.unwrap_or((at, here));
    // A road on the line that has the lane already is where the new lane
    // runs on into it: the line stops before it. Each end says whether
    // that lane is one beside slip roads, if there is one.
    let ahead = (at + 1..line.len()).find_map(|i| {
        has_the_lane(graph, &line[i - 1], &line[i], forward, right).map(|slip| (i, slip))
    });
    if let Some((next, _)) = ahead {
        line.truncate(next);
    }
    let behind = (0..at).rev().find_map(|i| {
        has_the_lane(graph, &line[i + 1], &line[i], forward, right).map(|slip| (i, slip))
    });
    if let Some((next, _)) = behind {
        line.drain(..=next);
    }
    let ends_at = if start == end {
        begins
    } else {
        (line.iter())
            .map(|link| {
                let (along, apart) = graph.segment(link.segment).centre.nearest(end);
                (link.on_line(along), apart)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(begins, |(on_line, _)| on_line)
    };

    // The stretch of each road along the line between the two, with the
    // road's place in the line.
    let (low, high) = (begins.min(ends_at), begins.max(ends_at));
    let mut stretches: Vec<(&Link, Stretch)> = (line.iter())
        .filter_map(|link| {
            let [a, b] = [low, high].map(|on_line| link.along(on_line).clamp(0.0, link.length));
            let (from, to) = (a.min(b), a.max(b));
            if to <= from {
                return None;
            }
            let (from, to) = if graph.is_ramp(link.segment) {
                (0.0, link.length)
            } else {
                let setbacks = graph.setbacks(link.segment);
                (
                    snap(from, link.length, setbacks),
                    snap(to, link.length, setbacks),
                )
            };
            (to > from).then(|| {
                let lanes = one_more(graph.segment(link.segment).lanes(), forward != link.flipped);
                let segment = link.segment;
                (
                    link,
                    Stretch {
                        segment,
                        from,
                        to,
                        lanes,
                    },
                )
            })
        })
        .collect();

    // The lane runs on into one it reaches at an end of the line. Beside
    // slip roads, it is one of those, so that the lanes line up.
    // Whether a stretch runs to the end of its road at that end of the line.
    let to_the_end = |stretch: Option<&(&Link, Stretch)>, link: &Link, ahead: bool| {
        stretch.is_some_and(|(on, stretch)| {
            on.segment == link.segment
                && if ahead != link.flipped {
                    stretch.to >= link.length
                } else {
                    stretch.from <= 0.0
                }
        })
    };
    let joined = [
        behind.filter(|_| to_the_end(stretches.first(), &line[0], false)),
        ahead.filter(|_| to_the_end(stretches.last(), &line[line.len() - 1], true)),
    ];
    let extends = joined.iter().any(Option::is_some);
    let by_kerb = joined.iter().flatten().any(|&(_, slip)| slip);
    if by_kerb {
        for (_, stretch) in &mut stretches {
            stretch.lanes = graph
                .segment(stretch.segment)
                .lanes()
                .with_lane_by_kerb(true);
        }
    }

    // Which side of each road the lane is on, as seen from its `from` end,
    // and how far out from its middle the kerb there is.
    let side = |link: &Link| {
        let right = right != link.flipped;
        let kerb = kerb_on(graph.segment(link.segment).lanes(), right);
        (if right { 1.0 } else { -1.0 }, kerb)
    };
    let strip = (stretches.iter())
        .flat_map(|&(link, stretch)| {
            let (sign, kerb) = side(link);
            let offset = sign * (kerb + LANE_WIDTH / 2.0);
            let mut points =
                (graph.segment(stretch.segment)).line_between(offset, stretch.from, stretch.to);
            if link.flipped {
                points.reverse();
            }
            points
        })
        .collect();
    let link = (line.iter())
        .find(|link| ends_at <= link.start + link.length)
        .unwrap_or(&line[line.len() - 1]);
    let along = link.along(ends_at).clamp(0.0, link.length);
    let (sign, kerb) = side(link);
    let centre = &graph.segment(link.segment).centre;
    let outward = centre.direction_at(along).perp() * sign;
    let anchor = centre.point_at(along) + outward * kerb;

    let stretches: Vec<Stretch> = stretches.into_iter().map(|(_, stretch)| stretch).collect();
    let length: f32 = stretches
        .iter()
        .map(|stretch| stretch.to - stretch.from)
        .sum();
    let mut upgrade = Upgrade {
        picked: stretches.len(),
        lanes: if nearer.is_some() && extends {
            had
        } else if by_kerb {
            had.with_lane_by_kerb(true)
        } else {
            one_more(had, forward)
        },
        changes: Vec::new(),
        speed_limit: road.speed_limit,
        lines: Vec::new(),
        room: Room::default(),
        cost: 0,
        problem: (start != end && length < LEAST_STRETCH).then_some(Trouble::Short),
    };
    if !stretches.is_empty() {
        let mut trial = graph.clone();
        let (edit, widened) = widen(&mut trial, &stretches);
        upgrade.problem = upgrade.problem.or_else(|| {
            (edit.added_segments.iter()).find_map(|&segment| road_problem(&mut trial, segment))
        });
        upgrade.lines = (widened.iter())
            .map(|&segment| trial.segment(segment).centre.clone())
            .collect();
        upgrade.room = town.make_room(&trial, &edit);
        upgrade.cost = budget::cost(&trial, &edit);
    }
    Some(AddLane {
        upgrade,
        stretches,
        anchor,
        outward,
        strip,
        extends,
    })
}

/// Adds the lane worked out, as one change of the roads. Returns whether it
/// did: not if it cannot be built, or if the budget does not cover it.
/// `Town::make_room_for_roads` then moves and pulls down the buildings in
/// its way.
pub fn build_add_lane(world: &mut World, plan: &AddLane) -> bool {
    plan.buildable()
        && world
            .try_edit(|graph| (widen(graph, &plan.stretches).0, ()))
            .is_some()
}

/// Gives each stretch its new lanes: its road is built again in its place,
/// cut where the stretch starts and ends part way along it, with the old
/// lanes on either side. Returns the change, and the new pieces of road
/// that have the new lanes, in the order of `stretches`.
pub(crate) fn widen(graph: &mut Graph, stretches: &[Stretch]) -> (Edit, Vec<SegmentId>) {
    let mut edit = Edit::default();
    let mut widened = Vec::new();
    for stretch in stretches {
        let road = graph.segment(stretch.segment).clone();
        graph.remove_segment(stretch.segment);
        edit.removed_segments.push(stretch.segment);
        let length = road.centre.length();
        let level = graph.node(road.from).level;
        // Each end of a piece: how far along the old road, the parameter
        // of its curve there, and the node.
        let mut cut = |along: f32, graph: &mut Graph| {
            if along <= 0.0 {
                return (0.0, 0.0, road.from);
            }
            if along >= length {
                return (length, 1.0, road.to);
            }
            let t = road.centre.param_at(along);
            let point = road.curve.point(t);
            let node = graph.add_node_at_level(point.x, point.y, level);
            edit.added_nodes.push(node);
            (along, t, node)
        };
        let from = cut(stretch.from, graph);
        let to = cut(stretch.to, graph);
        let ends = [(0.0, 0.0, road.from), from, to, (length, 1.0, road.to)];
        let old = road.lanes();
        let pieces = ends.windows(2).zip([old, stretch.lanes, old]);
        for (index, (pair, lanes)) in pieces.enumerate() {
            let [(a, ta, na), (b, tb, nb)] = [pair[0], pair[1]];
            if b <= a {
                continue;
            }
            let piece = editor::add_piece(graph, &road, (ta, na), (tb, nb), lanes);
            edit.added_segments.push(piece);
            if index == 1 {
                widened.push(piece);
            }
        }
    }
    (edit, widened)
}

/// Changes the roads as worked out, as one change of the roads. Returns
/// whether it did: not if the upgrade has a problem or changes nothing, or
/// if the budget does not cover it.
/// `Town::make_room_for_roads` then moves and pulls down the buildings in
/// their way.
pub fn build(world: &mut World, upgrade: &Upgrade) -> bool {
    if upgrade.problem.is_some() || upgrade.changes.is_empty() {
        return false;
    }
    world
        .try_edit(|graph| (rebuild(graph, &upgrade.changes), ()))
        .is_some()
}

/// Puts a new road with the new lanes in the place of each road changed,
/// between the same nodes and along the same curve.
fn rebuild(graph: &mut Graph, changes: &[Change]) -> Edit {
    let mut edit = Edit::default();
    for change in changes {
        let road = graph.segment(change.segment).clone();
        graph.remove_segment(change.segment);
        let (from, to, curve) = match change.reversed {
            true => (road.to, road.from, road.curve.reversed()),
            false => (road.from, road.to, road.curve),
        };
        let added = graph.add_segment_with(from, to, curve, change.speed, change.lanes);
        edit.removed_segments.push(change.segment);
        edit.added_segments.push(added);
    }
    edit
}

/// What is wrong with a changed road, as the road tool would find if it
/// were built new between the same junctions.
fn road_problem(graph: &mut Graph, segment: SegmentId) -> Option<Trouble> {
    graph.remove_segment(segment);
    let road = graph.segment(segment);
    let lanes = road.lanes();
    let (start, end) = (Anchor::Node(road.from), Anchor::Node(road.to));
    let levels = [graph.node(road.from).level, graph.node(road.to).level];
    let problem = editor::finish(graph, road.curve, start, end, levels, lanes).problem;
    graph.revert(&Edit {
        removed_segments: vec![segment],
        ..Edit::default()
    });
    problem.map(Trouble::Road)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hecs::Entity;

    use super::*;
    use crate::catalogue::{Model, road_named};
    use crate::curve::Bezier;
    use crate::graph::EdgeId;
    use crate::lanes::Arrows;
    use crate::route;
    use crate::town::Building;
    use crate::vehicle::{Motion, Route};
    use crate::world::VEHICLE_LENGTH;
    use std::f32::consts::PI;

    const SPEED: f32 = 14.0;
    /// Enough people for every road.
    const EVERYONE: u32 = 1000;
    const AVENUE: Lanes = Lanes::two_way(2);
    const REACH: f32 = 6.0;

    fn point(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    /// A street along the x axis from the origin through nodes every 100 m
    /// to x = 300, the middle piece curving, and a side street south from
    /// x = 100. Returns the three pieces from west to east.
    fn chain() -> (Graph, [SegmentId; 3]) {
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = [0.0, 100.0, 200.0, 300.0]
            .iter()
            .map(|&x| graph.add_node(x, 0.0))
            .collect();
        let straight = |graph: &Graph, a: NodeId, b: NodeId| {
            Bezier::straight(graph.node(a).pos, graph.node(b).pos)
        };
        let bend = Vec2::new(1.0, -0.2).normalize();
        let curve = Bezier::between(point(100.0, 0.0), bend, point(200.0, 0.0), bend);
        let one_lane = Lanes::two_way(1);
        let first = straight(&graph, nodes[0], nodes[1]);
        let last = straight(&graph, nodes[2], nodes[3]);
        let pieces = [
            graph.add_segment_with(nodes[0], nodes[1], first, SPEED, one_lane),
            graph.add_segment_with(nodes[1], nodes[2], curve, SPEED, one_lane),
            graph.add_segment_with(nodes[2], nodes[3], last, SPEED, one_lane),
        ];
        let south = graph.add_node(100.0, 100.0);
        graph.add_road(nodes[1], south, SPEED);
        (graph, pieces)
    }

    /// A pointer dragged in a straight line from one point to another.
    fn drag(from: Vec2, to: Vec2) -> Vec<Vec2> {
        (0..=60)
            .map(|step| from.lerp(to, step as f32 / 60.0))
            .collect()
    }

    fn upgrade(world: &mut World, path: &[Vec2], lanes: Lanes) -> Upgrade {
        upgrade_at(world, path, lanes, SPEED)
    }

    /// Makes the roads along `path` roads with `lanes` and a speed limit.
    fn upgrade_at(world: &mut World, path: &[Vec2], lanes: Lanes, speed: f32) -> Upgrade {
        let picks = picks(world.graph(), path, REACH);
        let upgrade = plan(world.graph(), &Town::new(), EVERYONE, &picks, lanes, speed);
        build(world, &upgrade);
        upgrade
    }

    /// Makes the roads along `path` the kind of road with a name in the
    /// road tool.
    fn upgrade_to(world: &mut World, path: &[Vec2], name: &str) -> Upgrade {
        let kind = road_named(name);
        upgrade_at(world, path, kind.lanes, kind.speed as f32 / 3.6)
    }

    /// The live road between two nodes, either way round.
    fn road_between(graph: &Graph, a: NodeId, b: NodeId) -> SegmentId {
        graph
            .live_segments()
            .find(|&segment| {
                let road = graph.segment(segment);
                [road.from, road.to] == [a, b] || [road.from, road.to] == [b, a]
            })
            .expect("a road between them")
    }

    #[test]
    fn a_drag_along_a_chain_of_roads_changes_each_in_place_and_undoes_in_one_step() {
        let (graph, pieces) = chain();
        let before: Vec<_> = pieces.iter().map(|&s| graph.segment(s).clone()).collect();
        let mut world = World::new(graph);
        let done = upgrade(
            &mut world,
            &drag(point(20.0, 1.0), point(280.0, 1.0)),
            AVENUE,
        );
        assert_eq!(done.problem, None);
        assert_eq!(done.changes.len(), 3);
        assert!(
            done.summary().ends_with(" · 1+1 lanes → 2+2 lanes"),
            "{}",
            done.summary()
        );
        assert!(done.summary().starts_with("3 roads · "));

        let graph = world.graph();
        for old in &before {
            let new = graph.segment(road_between(graph, old.from, old.to));
            assert_eq!((new.from, new.to), (old.from, old.to));
            assert_eq!(new.lanes(), AVENUE);
            assert!(new.curve.point(0.3).distance(old.curve.point(0.3)) < 1e-4);
        }
        // The side street still meets the road.
        assert_eq!(graph.segments_at(before[0].to).len(), 3);
        assert_eq!(graph.live_segments().count(), 4);

        world.undo();
        let graph = world.graph();
        assert!(pieces.iter().all(|&segment| graph.segment_is_live(segment)));
        assert_eq!(graph.live_segments().count(), 4);
        assert!(!world.can_undo());
    }

    #[test]
    fn a_road_of_the_kind_chosen_already_does_not_change() {
        let (graph, _) = chain();
        let mut world = World::new(graph);
        let path = drag(point(20.0, 1.0), point(80.0, 1.0));
        let same = upgrade(&mut world, &path, Lanes::two_way(1));
        assert!(same.changes.is_empty());
        assert_eq!(same.summary(), "Already 1+1 lanes");
        assert!(!world.can_undo());
    }

    #[test]
    fn one_way_roads_run_the_way_of_the_drag_and_turn_round_when_clicked_again() {
        let (graph, pieces) = chain();
        let (west, east) = (graph.segment(pieces[0]).from, graph.segment(pieces[0]).to);
        let mut world = World::new(graph);
        let one_way = Lanes::one_way(1);

        // Dragged west along the first piece: it runs west.
        let made = upgrade(
            &mut world,
            &drag(point(80.0, 1.0), point(20.0, 1.0)),
            one_way,
        );
        assert_eq!(
            made.summary(),
            "1 road · 100 m · 1+1 lanes → one-way, 1 lane"
        );
        let road = world
            .graph()
            .segment(road_between(world.graph(), west, east));
        assert_eq!((road.from, road.to, road.lanes()), (east, west, one_way));

        // Clicked again with one-way chosen: it turns round.
        let turned = upgrade(&mut world, &[point(50.0, 0.5)], one_way);
        assert_eq!(turned.summary(), "1 road · 100 m · 1 turned round");
        let road = world
            .graph()
            .segment(road_between(world.graph(), west, east));
        assert_eq!((road.from, road.to), (west, east));

        // A two-way road clicked keeps the lane clicked: traffic keeps
        // right, so the north side of a road along x is the way west.
        let last = world.graph().segment(pieces[2]);
        let (from, to) = (last.from, last.to);
        upgrade(&mut world, &[point(250.0, -1.0)], one_way);
        let road = world.graph().segment(road_between(world.graph(), from, to));
        assert_eq!((road.from, road.to), (to, from));

        // A chain dragged east runs east all along, the curve too.
        upgrade(
            &mut world,
            &drag(point(20.0, 1.0), point(280.0, 1.0)),
            one_way,
        );
        let graph = world.graph();
        for piece in pieces {
            let old = graph.segment(piece);
            let road = graph.segment(road_between(graph, old.from, old.to));
            assert!(
                road.from == old.from && road.backward.is_empty(),
                "{piece:?}"
            );
        }
    }

    /// A roundabout of radius `radius` round the middle of a crossroads,
    /// with its pieces of ring: one between each two roads in.
    fn roundabout() -> (World, f32, Vec<SegmentId>) {
        let mut graph = crate::testing::crossroads([SPEED; 4]).graph;
        let plan = roundabout::plan(&graph, Vec2::ZERO, 5.0, roundabout::Size::Medium);
        let (edit, _) = roundabout::build(&mut graph, &plan);
        let ring = (edit.added_segments.iter().copied())
            .filter(|&segment| graph.segment(segment).backward.is_empty())
            .collect();
        (World::new(graph), plan.radius, ring)
    }

    /// The pointer dragged round the ring of a roundabout from `from`
    /// through `turn`, rad, on the map, where the angle falls anticlockwise.
    fn round(radius: f32, from: f32, turn: f32) -> Vec<Vec2> {
        (0..=200)
            .map(|step| radius * Vec2::from_angle(from + turn * step as f32 / 200.0))
            .collect()
    }

    /// Each piece of ring as it is now: its ends and its lanes.
    fn ring_now(world: &World, ring: &[SegmentId], old: &Graph) -> Vec<(NodeId, NodeId, Lanes)> {
        let graph = world.graph();
        (ring.iter())
            .map(|&piece| {
                let old = old.segment(piece);
                let road = graph.segment(road_between(graph, old.from, old.to));
                (road.from, road.to, road.lanes())
            })
            .collect()
    }

    #[test]
    fn the_ring_of_a_roundabout_stays_one_way_and_runs_the_same_way() {
        let (mut world, radius, ring) = roundabout();
        let old = world.graph().clone();
        let before = ring_now(&world, &ring, &old);
        let wider = |before: &[(NodeId, NodeId, Lanes)]| -> Vec<(NodeId, NodeId, Lanes)> {
            (before.iter())
                .map(|&(from, to, _)| (from, to, Lanes::one_way(2)))
                .collect()
        };

        // One piece clicked with a two-way road chosen gets as many lanes
        // as that road has each way, and runs as it did.
        let one = upgrade(&mut world, &[radius * Vec2::from_angle(-PI / 4.0)], AVENUE);
        assert_eq!(one.problem, None);
        assert!(
            one.summary().contains("one-way, 1 lane → one-way, 2 lanes"),
            "{}",
            one.summary()
        );
        let now = ring_now(&world, &ring, &old);
        assert_eq!(
            now.iter()
                .filter(|piece| piece.2 == Lanes::one_way(2))
                .count(),
            1
        );
        assert!(
            now.iter()
                .zip(&before)
                .all(|(a, b)| a.0 == b.0 && a.1 == b.1)
        );
        assert!(world.undo());
        assert_eq!(ring_now(&world, &ring, &old), before);

        // Dragged all round the way the traffic goes, the whole ring. It
        // keeps the speed of a ring, whatever road was chosen.
        let whole = upgrade(&mut world, &round(radius, PI / 8.0, -1.9 * PI), AVENUE);
        assert_eq!(whole.changes.len(), 4, "{}", whole.summary());
        assert_eq!(ring_now(&world, &ring, &old), wider(&before));
        let graph = world.graph();
        for &(from, to, _) in &before {
            let piece = graph.segment(road_between(graph, from, to));
            assert_eq!(piece.speed_limit, old.segment(ring[0]).speed_limit);
        }
        assert!(world.undo());
        assert_eq!(ring_now(&world, &ring, &old), before);

        // Dragged round against the traffic, the ring is not turned round.
        upgrade(&mut world, &round(radius, PI / 8.0, 1.9 * PI), AVENUE);
        assert_eq!(ring_now(&world, &ring, &old), wider(&before));

        // Clicked again, a piece is that already and is not turned round.
        let again = upgrade(&mut world, &[radius * Vec2::from_angle(-PI / 4.0)], AVENUE);
        assert!(again.changes.is_empty());
        assert_eq!(again.summary(), "Already one-way, 2 lanes");
        let again = upgrade(
            &mut world,
            &[radius * Vec2::from_angle(-PI / 4.0)],
            Lanes::one_way(2),
        );
        assert!(again.changes.is_empty());
        assert_eq!(ring_now(&world, &ring, &old), wider(&before));
    }

    #[test]
    fn a_ring_made_as_wide_as_an_avenue_unlocks_with_the_avenue() {
        let (world, radius, _) = roundabout();
        let graph = world.graph();
        let picks = picks(graph, &[radius * Vec2::from_angle(-PI / 4.0)], REACH);
        let at = |level| plan(graph, &Town::new(), level, &picks, AVENUE, SPEED).problem;
        assert_eq!(at(2), None);
        assert!(matches!(at(1), Some(Trouble::Locked { people: 2, .. })));
    }

    #[test]
    fn a_ring_made_as_wide_as_a_boulevard_unlocks_with_the_boulevard() {
        let (world, radius, _) = roundabout();
        let graph = world.graph();
        let picks = picks(graph, &[radius * Vec2::from_angle(-PI / 4.0)], REACH);
        let boulevard = Lanes::two_way(3);
        let at = |level| plan(graph, &Town::new(), level, &picks, boulevard, SPEED).problem;
        assert_eq!(at(4), None);
        assert!(matches!(at(3), Some(Trouble::Locked { people: 4, .. })));
    }

    #[test]
    fn a_one_way_street_still_becomes_a_two_way_road() {
        let (graph, pieces) = chain();
        let (west, east) = (graph.segment(pieces[0]).from, graph.segment(pieces[0]).to);
        let mut world = World::new(graph);
        upgrade(&mut world, &[point(50.0, 1.0)], Lanes::one_way(1));
        let made = upgrade(&mut world, &[point(50.0, 1.0)], AVENUE);
        assert_eq!(
            made.summary(),
            "1 road · 100 m · one-way, 1 lane → 2+2 lanes"
        );
        let graph = world.graph();
        assert_eq!(
            graph.segment(road_between(graph, west, east)).lanes(),
            AVENUE
        );
    }

    #[test]
    fn a_one_way_street_becomes_a_slip_road_by_its_speed_alone() {
        let (graph, pieces) = chain();
        let (west, east) = (graph.segment(pieces[0]).from, graph.segment(pieces[0]).to);
        let mut world = World::new(graph);
        let road = |world: &World| {
            let graph = world.graph();
            graph.segment(road_between(graph, west, east)).clone()
        };
        let along = drag(point(20.0, 1.0), point(80.0, 1.0));
        let click = [point(50.0, 0.5)];
        upgrade_to(&mut world, &along, "One-way street");
        assert_eq!(road(&world).speed_limit, 30.0 / 3.6);

        // Clicked with the slip road chosen: it is not that road yet, so
        // it gets faster and runs the way it did.
        let faster = upgrade_to(&mut world, &click, "Slip road");
        assert_eq!(faster.summary(), "1 road · 100 m · 30 → 50 km/h");
        let slip = road(&world);
        assert_eq!((slip.from, slip.to), (west, east));
        assert_eq!(slip.lanes(), Lanes::one_way(1));
        assert_eq!(slip.speed_limit, 50.0 / 3.6);

        // A slip road is a slip road already.
        let same = upgrade_to(&mut world, &along, "Slip road");
        assert!(same.changes.is_empty());
        assert_eq!(same.summary(), "Already one-way, 1 lane");

        // Clicked again, it turns round, as any one-way road chosen again.
        let turned = upgrade_to(&mut world, &click, "Slip road");
        assert_eq!(turned.summary(), "1 road · 100 m · 1 turned round");
        assert_eq!((road(&world).from, road(&world).to), (east, west));

        // Dragged back the other way as a one-way street: slower, and
        // turned round.
        let slower = upgrade_to(&mut world, &along, "One-way street");
        assert_eq!(
            slower.summary(),
            "1 road · 100 m · 50 → 30 km/h · 1 turned round"
        );
        assert_eq!((road(&world).from, road(&world).to), (west, east));
        assert_eq!(road(&world).speed_limit, 30.0 / 3.6);
    }

    #[test]
    fn a_drag_through_a_junction_leaves_the_road_across_alone() {
        let (graph, pieces) = chain();
        let picked = picks(&graph, &drag(point(20.0, 1.0), point(180.0, 1.0)), REACH);
        let segments: Vec<SegmentId> = picked.iter().map(|pick| pick.segment).collect();
        assert_eq!(segments, pieces[..2]);
        assert!(picked.iter().all(|pick| pick.forward == Some(true)));
    }

    #[test]
    fn arrows_painted_on_a_changed_road_go_with_it_and_come_back_on_undo() {
        let (mut graph, pieces) = chain();
        // Into the junction with the side street from the west, and from
        // the side street.
        let west = graph.segment(pieces[0]).forward[0];
        let junction = graph.segment(pieces[0]).to;
        let side = graph
            .live_segments()
            .find(|&segment| segment.0 > pieces[2].0)
            .unwrap();
        let north = graph.segment(side).backward[0];
        assert_eq!(graph.edge(north).to, junction);
        graph.set_arrows(west, Some(Arrows::AHEAD));
        graph.set_arrows(north, Some(Arrows::RIGHT));
        let mut world = World::new(graph);

        upgrade(
            &mut world,
            &drag(point(20.0, 1.0), point(80.0, 1.0)),
            AVENUE,
        );
        let graph = world.graph();
        let road = graph.segment(road_between(graph, graph.edge(west).from, junction));
        assert!(road.edges().all(|lane| graph.arrows_set(lane).is_none()));
        // The ways out of the side street are the same as before.
        assert_eq!(graph.arrows_set(north), Some(Arrows::RIGHT));

        world.undo();
        assert_eq!(world.graph().arrows_set(west), Some(Arrows::AHEAD));
    }

    #[test]
    fn roads_that_are_not_unlocked_cannot_be_applied() {
        let (graph, pieces) = chain();
        let pick = [Pick {
            segment: pieces[0],
            forward: None,
        }];
        let early = plan(&graph, &Town::new(), 1, &pick, AVENUE, SPEED);
        assert_eq!(
            early.problem,
            Some(Trouble::Locked {
                name: "Avenue",
                people: 2
            })
        );
        assert_eq!(early.summary(), "Avenue unlocks at City Level 2.");
        let blvd = road_named("Boulevard");
        let speed = blvd.speed as f32 / 3.6;
        let early_blvd = plan(&graph, &Town::new(), 3, &pick, blvd.lanes, speed);
        assert_eq!(early_blvd.summary(), "Boulevard unlocks at City Level 4.");
        let mut world = World::new(graph);
        assert!(!build(&mut world, &early));
        assert!(!world.can_undo());
        let later = plan(world.graph(), &Town::new(), 2, &pick, AVENUE, SPEED);
        assert_eq!(later.problem, None);
    }

    #[test]
    fn a_wider_road_keeps_clear_of_roads_and_has_room_for_its_junctions() {
        let boulevard = Lanes::two_way(3);
        let problem = |graph: &Graph, x: f32, y: f32| {
            let picked = picks(graph, &[point(x, y)], REACH);
            plan(graph, &Town::new(), EVERYONE, &picked, boulevard, SPEED).problem
        };

        // A street 12 m north of the first piece, out of the way of streets
        // but not of a boulevard.
        let (mut graph, _) = chain();
        let (a, b) = (graph.add_node(10.0, -12.0), graph.add_node(90.0, -12.0));
        graph.add_road(a, b, SPEED);
        assert!(matches!(
            problem(&graph, 50.0, 0.0),
            Some(Trouble::Road(Problem::Beside { .. }))
        ));
        assert_eq!(problem(&graph, 250.0, 0.0), None);

        // A short piece between two junctions has room for streets meeting
        // but not for boulevards.
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = [0.0, 100.0, 115.0, 215.0]
            .iter()
            .map(|&x| graph.add_node(x, 0.0))
            .collect();
        for pair in nodes.windows(2) {
            graph.add_road(pair[0], pair[1], SPEED);
        }
        for (at, y) in [(1, 100.0), (2, -100.0)] {
            let end = graph.add_node(graph.node(nodes[at]).pos.x, y);
            graph.add_road(nodes[at], end, SPEED);
        }
        assert!(matches!(
            problem(&graph, 107.0, 0.0),
            Some(Trouble::Road(Problem::ShortPiece { .. }))
        ));
    }

    #[test]
    fn a_short_bend_between_two_roads_that_carry_on_can_be_widened() {
        // A street east to the origin, a bend of 19 m round to the south,
        // and a street on south: the joints at the ends of the bend are no
        // junctions. Before roads could be short, a wider bend wanted 19 m
        // and a little more.
        let mut graph = Graph::new();
        let radius = 38.0 / PI;
        let [west, corner, bent, south] =
            [(-100.0, 0.0), (0.0, 0.0), (radius, radius), (radius, 100.0)]
                .map(|(x, y)| graph.add_node(x, y));
        graph.add_road(west, corner, SPEED);
        let bend = Bezier::arc_to(Vec2::ZERO, Vec2::X, point(radius, radius));
        let bend = graph.add_segment_with(corner, bent, bend, SPEED, Lanes::two_way(1));
        graph.add_road(bent, south, SPEED);
        assert!((graph.segment(bend).centre.length() - 19.0).abs() < 0.1);

        let middle = graph.segment(bend).centre.point_at(9.5);
        let picked = picks(&graph, &[middle], REACH);
        assert_eq!(picked.len(), 1);
        let wider = plan(&graph, &Town::new(), EVERYONE, &picked, AVENUE, SPEED);
        assert_eq!(wider.problem, None);
        let mut world = World::new(graph);
        assert!(build(&mut world, &wider));
    }

    /// A 300 m street along the x axis with cottages along its north side
    /// and workshops along its south side, people moved in, and a street
    /// 40 m north of it with a cottage behind the first. Returns the
    /// street, the cottage behind, and the other buildings.
    fn street_with_homes() -> (World, Town, SegmentId, Entity, Vec<Entity>) {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        let (lane, _) = graph.add_road(west, east, SPEED);
        let street = graph.edge(lane).segment;
        let (west, east) = (graph.add_node(0.0, -59.5), graph.add_node(340.0, -59.5));
        graph.add_road(west, east, SPEED);
        let mut town = Town::new();
        let mut put = |x: f32, y: f32, model: Model| {
            let site = town.site_near(&graph, point(x, y), model).unwrap();
            town.place(&graph, site).unwrap()
        };
        let behind = put(40.0, -44.0, Model::SmallResidential);
        let mut beside: Vec<Entity> = (0..6)
            .map(|at| put(40.0 + 48.0 * at as f32, -20.0, Model::SmallResidential))
            .collect();
        beside.extend((0..3).map(|at| put(80.0 + 70.0 * at as f32, 20.0, Model::SmallOffice)));
        town.end_stroke();
        town.settle(&graph, 15);
        (World::new(graph), town, street, behind, beside)
    }

    /// Builds an upgrade and makes room for it, as the game does. Returns
    /// whether any building moved or came down.
    fn build_with_room(world: &mut World, town: &mut Town, upgrade: &Upgrade) -> bool {
        assert!(build(world, upgrade));
        town.make_room_for_roads(world.graph(), world.last_edit().unwrap(), world.tick())
    }

    fn building(town: &Town, id: Entity) -> Option<Building> {
        town.entities().get::<&Building>(id).ok().map(|b| *b)
    }

    #[test]
    fn widening_a_street_pushes_the_buildings_beside_it_back_with_their_people() {
        let (mut world, mut town, street, behind, beside) = street_with_homes();
        let before: Vec<_> = beside
            .iter()
            .map(|&id| building(&town, id).unwrap())
            .collect();
        let people: Vec<_> = beside.iter().map(|&id| town.residents(id)).collect();
        assert!(people.iter().any(|people| !people.is_empty()));

        let pick = [Pick {
            segment: street,
            forward: None,
        }];
        let wider = plan(world.graph(), &town, EVERYONE, &pick, AVENUE, SPEED);
        assert_eq!(wider.problem, None);
        assert_eq!(wider.room.moved.len(), beside.len());
        assert!(wider.room.removed.is_empty());
        // The homes pushed back hear the wider road from where they go.
        for (id, _) in &wider.room.moved {
            let home = building(&town, *id).unwrap().kind == crate::town::Kind::Residential;
            assert_eq!(wider.room.noisy.contains(id), home, "{id:?}");
        }
        assert!(
            wider.summary().contains(" · 9 buildings moved back · "),
            "{}",
            wider.summary()
        );
        assert!(build_with_room(&mut world, &mut town, &wider));

        let road = road_between(
            world.graph(),
            world.graph().segment(street).from,
            world.graph().segment(street).to,
        );
        for ((&id, was), people) in beside.iter().zip(&before).zip(&people) {
            let now = building(&town, id).expect("still stands");
            // Straight back by the 3.5 m the road is wider each side.
            assert!((now.pos - (was.pos - was.facing * LANE_WIDTH)).length() < 1e-3);
            assert_eq!(now.facing, was.facing);
            assert_eq!(now.door.segment, road);
            assert_eq!(&town.residents(id), people);
        }
        assert!(building(&town, behind).is_some());
        // The town finds nothing on the road to pull down.
        let standing = town.entities().query::<&Building>().iter().count();
        for _ in 0..10 {
            town.step(&mut world);
        }
        let after = town.entities().query::<&Building>().iter().count();
        assert_eq!(after, standing);

        // Undone in one step of each: the street and the buildings as were.
        world.undo();
        town.undo(world.graph(), world.tick());
        for (&id, was) in beside.iter().zip(&before) {
            let now = building(&town, id).unwrap();
            assert_eq!((now.pos, now.door), (was.pos, was.door));
        }
    }

    #[test]
    fn a_building_with_no_room_behind_it_comes_down_and_back_on_undo() {
        let (mut world, mut town, street, behind, beside) = street_with_homes();
        let pick = [Pick {
            segment: street,
            forward: None,
        }];
        // A boulevard pushes the first cottage 7 m back, too near the one
        // behind it. An avenue would not.
        let avenue = plan(world.graph(), &town, EVERYONE, &pick, AVENUE, SPEED);
        assert!(avenue.room.removed.is_empty());
        let boulevard = Lanes::two_way(3);
        let wider = plan(world.graph(), &town, EVERYONE, &pick, boulevard, SPEED);
        assert_eq!(wider.room.removed, [beside[0]]);
        assert!(
            wider
                .summary()
                .ends_with(" · 8 buildings moved back · 1 building removed · 6 homes made noisy"),
            "{}",
            wider.summary()
        );
        let was = building(&town, beside[0]).unwrap();
        build_with_room(&mut world, &mut town, &wider);
        assert!(building(&town, beside[0]).is_none());
        assert!(building(&town, behind).is_some());

        world.undo();
        town.undo(world.graph(), world.tick());
        let back = town.building_at(was.pos).and_then(|id| building(&town, id));
        assert_eq!(back.map(|back| back.pos), Some(was.pos));
    }

    /// The vehicles in each lane, by how far along it they are, back first.
    fn lanes(world: &World) -> HashMap<EdgeId, Vec<f32>> {
        let mut lanes: HashMap<EdgeId, Vec<f32>> = HashMap::new();
        let mut vehicles = world.entities().query::<(&Route, &Motion)>();
        for (route, motion) in vehicles.iter() {
            lanes.entry(route.edge()).or_default().push(motion.pos);
        }
        lanes
            .values_mut()
            .for_each(|lane| lane.sort_by(f32::total_cmp));
        lanes
    }

    /// Panics if two vehicles in one lane overlap.
    fn assert_apart(world: &World) {
        for (lane, positions) in lanes(world) {
            for pair in positions.windows(2) {
                assert!(
                    pair[1] - pair[0] >= VEHICLE_LENGTH,
                    "overlap on {lane:?}: {positions:?}"
                );
            }
        }
    }

    /// A 300 m avenue with traffic both ways in both lanes.
    fn busy_avenue() -> World {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        let curve = Bezier::straight(Vec2::ZERO, point(300.0, 0.0));
        let segment = graph.add_segment_with(west, east, curve, SPEED, AVENUE);
        let road = graph.segment(segment).clone();
        let mut world = World::new(graph);
        for step in 0..300 {
            let lane = step / 3 % 2;
            for way in [&road.forward, &road.backward] {
                let _ = world.spawn(vec![way[lane]]);
            }
            world.step();
        }
        world
    }

    #[test]
    fn traffic_moves_to_the_new_lanes_without_going_or_overlapping() {
        let mut world = busy_avenue();
        let count = world.vehicle_count();
        assert!(count >= 20, "only {count} vehicles");
        assert_eq!(lanes(&world).len(), 4);
        assert_apart(&world);

        // Down to a street: two lanes each way into one.
        let path = drag(point(20.0, 1.0), point(280.0, 1.0));
        upgrade(&mut world, &path, Lanes::two_way(1));
        assert_eq!(world.vehicle_count(), count);
        assert_eq!(lanes(&world).len(), 2);
        assert_apart(&world);

        // To a one-way street east: the traffic going west turns round.
        upgrade(&mut world, &path, Lanes::one_way(1));
        assert_eq!(world.vehicle_count(), count);
        assert_eq!(lanes(&world).len(), 1);
        assert_apart(&world);

        // Undone twice, back to an avenue.
        world.undo();
        world.undo();
        assert_eq!(world.vehicle_count(), count);
        assert_apart(&world);
        for _ in 0..200 {
            world.step();
            assert_apart(&world);
        }
    }

    /// A one-way road of `own` lanes east along the x axis, through nodes
    /// every 100 m from the origin to x = 300, and a slip road that leaves
    /// it at x = 200, with a lane added beside it along the middle piece.
    /// Returns the nodes of the road from west to east, and the slip road.
    fn road_with_a_slip_road(own: u8) -> (Graph, [NodeId; 4], SegmentId) {
        let mut graph = Graph::new();
        let nodes = [0.0, 100.0, 200.0, 300.0].map(|x| graph.add_node(x, 0.0));
        let kind = Lanes::one_way(own);
        for (at, lanes) in [kind, kind.with_lane_by_kerb(true), kind]
            .into_iter()
            .enumerate()
        {
            let (from, to) = (nodes[at], nodes[at + 1]);
            let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, line, SPEED, lanes);
        }
        let away = graph.add_node(300.0, 50.0);
        let line = Bezier::straight(point(200.0, 0.0), point(300.0, 50.0));
        let slip = graph.add_segment_with(nodes[2], away, line, SPEED, Lanes::one_way(1));
        (graph, nodes, slip)
    }

    /// Checks that the road of `road_with_a_slip_road`, of `own` lanes
    /// now, has its lane beside the slip road: the lane by the kerb leads
    /// only into the slip road, and each lane of its own runs on along the
    /// road with no step to the side.
    fn assert_the_slip_road_has_its_lane(
        graph: &Graph,
        nodes: [NodeId; 4],
        slip: SegmentId,
        own: u8,
    ) {
        let piece = |at: usize| graph.segment(road_between(graph, nodes[at], nodes[at + 1]));
        let (west, beside, east) = (piece(0), piece(1), piece(2));
        assert_eq!(beside.lanes(), Lanes::one_way(own).with_lane_by_kerb(true));
        let exits = |lane: EdgeId| -> Vec<EdgeId> {
            graph.turns(lane).iter().map(|turn| turn.exit).collect()
        };
        assert_eq!(exits(beside.forward[0]), graph.segment(slip).forward);
        for lane in 0..own as usize {
            for (entry, exit) in [
                (west.forward[lane], beside.forward[lane + 1]),
                (beside.forward[lane + 1], east.forward[lane]),
            ] {
                assert_eq!(exits(entry), [exit]);
                let (entry, exit) = (graph.edge(entry), graph.edge(exit));
                let step = (entry.path.point_at(entry.length)).distance(exit.path.point_at(0.0));
                assert!(step < 0.01, "a step of {step} m");
            }
        }
    }

    #[test]
    fn a_road_with_a_lane_beside_a_slip_road_is_the_kind_of_road_it_was() {
        let (graph, nodes, slip) = road_with_a_slip_road(2);
        assert_the_slip_road_has_its_lane(&graph, nodes, slip, 2);
        let mut world = World::new(graph);
        let kind = Lanes::one_way(2);

        // Dragged the way it runs, with its kind chosen: nothing changes.
        let path = drag(point(120.0, 1.0), point(180.0, 1.0));
        let same = upgrade(&mut world, &path, kind);
        assert!(same.changes.is_empty());
        assert_eq!(same.summary(), "Already one-way, 2 lanes");
        assert!(!world.can_undo());

        // Clicked, it turns round. The slip road is at its start now, so
        // the lane beside it goes.
        let turned = upgrade(&mut world, &[point(150.0, 0.5)], kind);
        assert_eq!(turned.summary(), "1 road · 100 m · 1 turned round");
        let graph = world.graph();
        let road = graph.segment(road_between(graph, nodes[1], nodes[2]));
        assert_eq!((road.from, road.to), (nodes[2], nodes[1]));
        assert_eq!(road.lanes(), kind);
    }

    #[test]
    fn a_road_changed_to_another_kind_keeps_its_lane_beside_a_slip_road() {
        let (graph, nodes, slip) = road_with_a_slip_road(2);
        let mut world = World::new(graph);
        let wide = Lanes::one_way(3);
        let path = drag(point(20.0, 1.0), point(280.0, 1.0));

        let done = upgrade(&mut world, &path, wide);
        assert_eq!(done.problem, None);
        assert_eq!(
            done.summary(),
            "3 roads · 300 m · one-way, 2 lanes → one-way, 3 lanes"
        );
        assert_the_slip_road_has_its_lane(world.graph(), nodes, slip, 3);

        // The same when only its speed limit changes.
        let faster = upgrade_at(&mut world, &path, wide, 20.0);
        assert_eq!(faster.summary(), "3 roads · 300 m · 50 → 72 km/h");
        assert!(world.can_undo());
        assert_the_slip_road_has_its_lane(world.graph(), nodes, slip, 3);
    }

    #[test]
    fn a_lane_beside_a_slip_road_is_kept_only_where_the_new_road_has_room_for_it_that_way() {
        let lanes_of = |world: &World, nodes: [NodeId; 4]| {
            let graph = world.graph();
            graph
                .segment(road_between(graph, nodes[1], nodes[2]))
                .lanes()
        };

        // Made two-way, the road still has the lane by the kerb the
        // traffic ran along, and the chip names the kind chosen.
        let (graph, nodes, _) = road_with_a_slip_road(2);
        let mut world = World::new(graph);
        let street = upgrade(&mut world, &[point(150.0, 0.5)], Lanes::two_way(1));
        assert_eq!(
            street.summary(),
            "1 road · 100 m · one-way, 2 lanes → 1+1 lanes"
        );
        let kept = Lanes::two_way(1).with_lane_by_kerb(true);
        assert_eq!(lanes_of(&world, nodes), kept);

        // Dragged against its traffic, a road is turned round, and the
        // lane goes.
        let (graph, nodes, _) = road_with_a_slip_road(2);
        let mut world = World::new(graph);
        let wide = Lanes::one_way(3);
        upgrade(
            &mut world,
            &drag(point(180.0, 1.0), point(120.0, 1.0)),
            wide,
        );
        assert_eq!(lanes_of(&world, nodes), wide);

        // A road has at most `MOST_LANES` lanes one way: the lanes over
        // that are left out.
        for (chosen, built) in [
            (wide, (6, 0, 3)),
            (Lanes::two_way(3), (6, 3, 0)),
            (Lanes::one_way(1), (6, 0, 5)),
        ] {
            let mut graph = Graph::new();
            let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
            let line = Bezier::straight(point(0.0, 0.0), point(100.0, 0.0));
            let full = Lanes {
                forward: 6,
                backward: 0,
                added: 5,
            };
            graph.add_segment_with(a, b, line, SPEED, full);
            let mut world = World::new(graph);
            let path = drag(point(20.0, 1.0), point(80.0, 1.0));
            let done = upgrade(&mut world, &path, chosen);
            assert_eq!(done.problem, None, "{chosen:?}");
            let lanes = world
                .graph()
                .segment(road_between(world.graph(), a, b))
                .lanes();
            assert_eq!(
                (lanes.forward, lanes.backward, lanes.added),
                built,
                "{chosen:?}"
            );
        }
    }

    /// A street east along the x axis, through a node at each of `xs`,
    /// with one lane each way. Each piece runs east, or west where `west`
    /// says.
    fn street_through(xs: &[f32], west: &[bool]) -> World {
        let mut graph = Graph::new();
        let nodes: Vec<NodeId> = xs.iter().map(|&x| graph.add_node(x, 0.0)).collect();
        for (at, pair) in nodes.windows(2).enumerate() {
            let (from, to) = match west.get(at) == Some(&true) {
                true => (pair[1], pair[0]),
                false => (pair[0], pair[1]),
            };
            let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
            graph.add_segment_with(from, to, line, SPEED, Lanes::two_way(1));
        }
        World::new(graph)
    }

    /// Plans a lane by the kerb from `start` to `end` and builds it.
    fn add_lane(world: &mut World, start: Vec2, end: Vec2) -> AddLane {
        let plan =
            plan_add_lane(world.graph(), &Town::new(), start, end, 1.0).expect("a road there");
        assert!(build_add_lane(world, &plan), "{:?}", plan.upgrade.problem);
        plan
    }

    /// Every road, west to east, as where it starts and ends along the x
    /// axis, rounded to a metre, and its lanes east and west.
    fn pieces(graph: &Graph) -> Vec<(f32, f32, u8, u8)> {
        let mut pieces: Vec<(f32, f32, u8, u8)> = (graph.live_segments())
            .map(|segment| {
                let road = graph.segment(segment);
                let [a, b] = [road.from, road.to].map(|node| graph.node(node).pos.x.round());
                let lanes = road.lanes();
                match a < b {
                    true => (a, b, lanes.forward, lanes.backward),
                    false => (b, a, lanes.backward, lanes.forward),
                }
            })
            .collect();
        pieces.sort_by(|a, b| a.0.total_cmp(&b.0));
        pieces
    }

    #[test]
    fn the_road_is_found_from_beside_its_kerb_where_the_lane_would_go() {
        let world = street_through(&[0.0, 200.0], &[]);
        let graph = world.graph();
        // The kerb is 3.5 m out; the new lane would reach 7 m out.
        let beside = point(100.0, 6.0);
        assert_eq!(graph.nearest_segment(beside, 1.0), None);
        let found = road_side_at(graph, beside, 1.0).map(|(_, along, right)| (along, right));
        assert_eq!(found, Some((100.0, true)));
        assert_eq!(
            road_side_at(graph, point(100.0, -7.5), 1.0).map(|f| f.2),
            Some(false)
        );
        assert_eq!(road_side_at(graph, point(100.0, 8.5), 1.0), None);
    }

    #[test]
    fn of_two_roads_side_by_side_the_one_whose_kerb_is_nearer_is_found() {
        let mut graph = Graph::new();
        let nodes = [(0.0, 0.0), (200.0, 0.0), (0.0, 14.0), (200.0, 14.0)]
            .map(|(x, y)| graph.add_node(x, y));
        let near = graph.add_segment_with(
            nodes[0],
            nodes[1],
            Bezier::straight(point(0.0, 0.0), point(200.0, 0.0)),
            SPEED,
            Lanes::two_way(1),
        );
        let wide = graph.add_segment_with(
            nodes[2],
            nodes[3],
            Bezier::straight(point(0.0, 14.0), point(200.0, 14.0)),
            SPEED,
            Lanes::two_way(2),
        );
        // Between their kerbs, 3.5 m apart: nearer the kerb of the street,
        // then nearer that of the wider road.
        assert_eq!(
            road_side_at(&graph, point(100.0, 4.5), 1.0).map(|f| f.0),
            Some(near)
        );
        assert_eq!(
            road_side_at(&graph, point(100.0, 6.0), 1.0).map(|f| f.0),
            Some(wide)
        );
    }

    #[test]
    fn before_the_first_click_the_plan_shows_only_where_the_lane_starts() {
        let world = street_through(&[0.0, 200.0], &[]);
        let at = point(100.0, 5.0);
        let plan = plan_add_lane(world.graph(), &Town::new(), at, at, 1.0).expect("a road");
        assert!(plan.stretches.is_empty());
        assert!(plan.strip.is_empty());
        assert!(!plan.buildable());
        assert_eq!(plan.upgrade.problem, None);
        assert!(
            plan.anchor.distance(point(100.0, 3.5)) < 1e-3,
            "{}",
            plan.anchor
        );
        assert!(plan.outward.distance(point(0.0, 1.0)) < 1e-3);
    }

    #[test]
    fn a_lane_too_short_cannot_be_built() {
        let world = street_through(&[0.0, 200.0], &[]);
        let plan = plan_add_lane(
            world.graph(),
            &Town::new(),
            point(100.0, 5.0),
            point(110.0, 5.0),
            1.0,
        )
        .expect("a road");
        assert_eq!(plan.upgrade.problem, Some(Trouble::Short));
        assert!(!plan.buildable());
    }

    #[test]
    fn a_lane_along_the_middle_of_a_street_leaves_its_ends_as_they_were() {
        let mut world = street_through(&[0.0, 300.0], &[]);
        // On the south side, eastbound traffic gets the lane; dragged west.
        let plan = add_lane(&mut world, point(200.0, 5.0), point(100.0, 6.0));
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 100.0, 1, 1),
                (100.0, 200.0, 2, 1),
                (200.0, 300.0, 1, 1)
            ]
        );
        // The strip runs down the middle of the new lane, and the anchor
        // is on the kerb where the pointer is.
        assert!(
            plan.strip
                .iter()
                .all(|p| (p.y - 5.25).abs() < 1e-3 && (99.9..=200.1).contains(&p.x))
        );
        assert!(
            plan.anchor.distance(point(100.0, 3.5)) < 1e-3,
            "{}",
            plan.anchor
        );

        // The north side gets a lane for westbound traffic.
        add_lane(&mut world, point(150.0, -5.0), point(250.0, -5.0));
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 100.0, 1, 1),
                (100.0, 150.0, 2, 1),
                (150.0, 200.0, 2, 2),
                (200.0, 250.0, 1, 2),
                (250.0, 300.0, 1, 1)
            ]
        );
    }

    #[test]
    fn a_lane_that_would_end_near_the_end_of_a_road_runs_to_it() {
        let mut world = street_through(&[0.0, 300.0], &[]);
        add_lane(&mut world, point(10.0, 5.0), point(100.0, 5.0));
        assert_eq!(
            pieces(world.graph()),
            [(0.0, 100.0, 2, 1), (100.0, 300.0, 1, 1)]
        );
        // Each new end is no nearer than `SNAP` to an end of the road.
        add_lane(&mut world, point(110.0, -5.0), point(290.0, -5.0));
        assert_eq!(
            pieces(world.graph()),
            [(0.0, 100.0, 2, 1), (100.0, 300.0, 1, 2)]
        );
        add_lane(&mut world, point(150.0, 5.0), point(280.0, 5.0));
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 100.0, 2, 1),
                (100.0, 150.0, 1, 2),
                (150.0, 280.0, 2, 2),
                (280.0, 300.0, 1, 2)
            ]
        );
    }

    #[test]
    fn a_lane_runs_on_through_a_plain_join_on_the_same_side_of_the_traffic() {
        // The second piece runs west, so eastbound traffic drives its
        // lanes back.
        let mut world = street_through(&[0.0, 100.0, 300.0], &[false, true]);
        let plan = add_lane(&mut world, point(50.0, 5.0), point(200.0, 5.0));
        assert_eq!(plan.stretches.len(), 2);
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 50.0, 1, 1),
                (50.0, 100.0, 2, 1),
                (100.0, 200.0, 2, 1),
                (200.0, 300.0, 1, 1)
            ]
        );
        // One strip, on the south side all along, from west to east.
        assert!(
            plan.strip.iter().all(|p| (p.y - 5.25).abs() < 1e-3),
            "{:?}",
            plan.strip
        );
        assert!(
            plan.strip
                .windows(2)
                .all(|pair| pair[1].x >= pair[0].x - 1e-3)
        );
    }

    #[test]
    fn a_lane_that_reaches_the_lane_beside_a_slip_road_makes_it_longer() {
        let (graph, nodes, _) = road_with_a_slip_road(2);
        let mut world = World::new(graph);
        // Pointed on into the road with the lane, the lane stops where it
        // starts and runs on into it.
        let plan = add_lane(&mut world, point(30.0, 5.0), point(150.0, 5.0));
        assert!(plan.extends);
        let slip_lane = Lanes::one_way(2).with_lane_by_kerb(true);
        assert_eq!(plan.upgrade.lanes, slip_lane);
        assert_eq!(plan.stretches.len(), 1);
        let graph = world.graph();
        let cut = (graph.live_nodes())
            .find(|&node| graph.node(node).pos.distance(point(30.0, 0.0)) < 0.5)
            .expect("a cut where the lane starts");
        let lanes = |a, b| graph.segment(road_between(graph, a, b)).lanes();
        assert_eq!(lanes(nodes[0], cut), Lanes::one_way(2));
        assert_eq!(lanes(cut, nodes[1]), slip_lane);
        // Each lane of the new piece runs on into the same lane beside the
        // slip road, with no step between them.
        let new = graph.segment(road_between(graph, cut, nodes[1]));
        let beside = graph.segment(road_between(graph, nodes[1], nodes[2]));
        for (&entry, &exit) in new.forward.iter().zip(&beside.forward) {
            let exits: Vec<EdgeId> = graph.turns(entry).iter().map(|turn| turn.exit).collect();
            assert_eq!(exits, [exit]);
            let (entry, exit) = (graph.edge(entry), graph.edge(exit));
            let step = (entry.path.point_at(entry.length)).distance(exit.path.point_at(0.0));
            assert!(step < 0.01, "a step of {step} m");
        }
        // The strip lies where the lane beside the slip road lies.
        assert!(plan.strip.iter().all(|p| (p.y - 5.25).abs() < 1e-3));
    }

    #[test]
    fn a_lane_that_stops_short_of_a_lane_ahead_does_not_extend_it() {
        let (graph, _, _) = road_with_a_slip_road(2);
        let plan = plan_add_lane(
            &graph,
            &Town::new(),
            point(20.0, 5.0),
            point(60.0, 5.0),
            1.0,
        )
        .expect("a road");
        assert!(!plan.extends);
        assert_eq!(plan.upgrade.lanes, Lanes::one_way(3));
    }

    /// Two lanes east as far as x = 200, then one, and one lane west.
    const WIDE: Lanes = Lanes {
        forward: 2,
        backward: 1,
        added: 0,
    };

    /// A street with `WIDE` lanes from x = 0 to 200, and one lane each way
    /// from there to 300.
    fn street_with_a_lane_that_ends() -> Graph {
        let mut graph = Graph::new();
        let nodes = [0.0, 200.0, 300.0].map(|x| graph.add_node(x, 0.0));
        for (pair, lanes) in nodes.windows(2).zip([WIDE, Lanes::two_way(1)]) {
            let line = Bezier::straight(graph.node(pair[0]).pos, graph.node(pair[1]).pos);
            graph.add_segment_with(pair[0], pair[1], line, SPEED, lanes);
        }
        graph
    }

    #[test]
    fn a_lane_started_inside_the_lane_beside_a_slip_road_makes_it_longer() {
        let (graph, nodes, _) = road_with_a_slip_road(2);
        let mut world = World::new(graph);
        // Clicked first in the lane beside the slip road, then back along
        // the road: the lane runs back from where it starts now.
        let plan = add_lane(&mut world, point(150.0, 5.0), point(30.0, 5.0));
        assert!(plan.extends);
        let slip_lane = Lanes::one_way(2).with_lane_by_kerb(true);
        assert_eq!(plan.upgrade.lanes, slip_lane);
        let graph = world.graph();
        let cut = (graph.live_nodes())
            .find(|&node| graph.node(node).pos.distance(point(30.0, 0.0)) < 0.5)
            .expect("a cut where the lane starts");
        let lanes = |a, b| graph.segment(road_between(graph, a, b)).lanes();
        assert_eq!(lanes(nodes[0], cut), Lanes::one_way(2));
        assert_eq!(lanes(cut, nodes[1]), slip_lane);
        assert_eq!(lanes(nodes[1], nodes[2]), slip_lane);
    }

    #[test]
    fn a_lane_started_inside_a_lane_a_street_has_makes_it_longer() {
        let graph = street_with_a_lane_that_ends();
        let mut world = World::new(graph);
        // Before the first click, the lane would start where the lane the
        // street has ends.
        let ready = plan_add_lane(
            world.graph(),
            &Town::new(),
            point(150.0, 5.0),
            point(150.0, 5.0),
            1.0,
        )
        .expect("a road");
        assert!(
            ready.anchor.distance(point(200.0, 3.5)) < 0.5,
            "{}",
            ready.anchor
        );
        // Clicked on the street's own lane, on that side, it is the same.
        let plan = add_lane(&mut world, point(150.0, 2.0), point(270.0, 5.0));
        assert!(plan.extends);
        assert_eq!(plan.upgrade.lanes, WIDE);
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 200.0, 2, 1),
                (200.0, 270.0, 2, 1),
                (270.0, 300.0, 1, 1)
            ]
        );
    }

    #[test]
    fn a_lane_started_beyond_the_kerb_of_a_wider_street_is_one_more() {
        let graph = street_with_a_lane_that_ends();
        let plan = plan_add_lane(
            &graph,
            &Town::new(),
            point(150.0, 9.0),
            point(50.0, 9.0),
            1.0,
        )
        .expect("a road");
        assert!(!plan.extends);
        assert_eq!(plan.upgrade.lanes.forward, 3);
    }

    #[test]
    fn a_lane_runs_back_into_a_lane_a_street_has_behind_it() {
        let graph = street_with_a_lane_that_ends();
        let mut world = World::new(graph);
        let plan = add_lane(&mut world, point(270.0, 5.0), point(100.0, 5.0));
        assert!(plan.extends);
        assert_eq!(
            pieces(world.graph()),
            [
                (0.0, 200.0, 2, 1),
                (200.0, 270.0, 2, 1),
                (270.0, 300.0, 1, 1)
            ]
        );
    }

    #[test]
    fn a_lane_stops_before_a_road_with_the_most_lanes_that_way() {
        let mut graph = Graph::new();
        let nodes = [0.0, 100.0, 200.0].map(|x| graph.add_node(x, 0.0));
        let full = Lanes {
            forward: MOST_LANES,
            backward: 1,
            added: 0,
        };
        for (pair, lanes) in nodes.windows(2).zip([Lanes::two_way(1), full]) {
            let line = Bezier::straight(graph.node(pair[0]).pos, graph.node(pair[1]).pos);
            graph.add_segment_with(pair[0], pair[1], line, SPEED, lanes);
        }
        let mut world = World::new(graph);
        // Hovered, the full road has no room for a lane that way.
        let town = Town::new();
        assert!(
            plan_add_lane(
                world.graph(),
                &town,
                point(150.0, 15.0),
                point(150.0, 15.0),
                1.0
            )
            .is_none()
        );
        let plan = add_lane(&mut world, point(40.0, 5.0), point(180.0, 5.0));
        assert_eq!(plan.stretches.len(), 1);
        assert_eq!(
            pieces(world.graph())[..2],
            [(0.0, 40.0, 1, 1), (40.0, 100.0, 2, 1)]
        );
    }

    #[test]
    fn a_lane_added_along_part_of_a_street_comes_off_again_in_one_undo() {
        let mut world = street_through(&[0.0, 300.0], &[]);
        let road = world.graph().live_segments().next().expect("a road");
        add_lane(&mut world, point(100.0, 5.0), point(200.0, 5.0));
        assert_eq!(world.graph().live_nodes().count(), 4);
        assert!(world.undo());
        assert!(!world.can_undo());
        assert!(world.graph().segment_is_live(road));
        assert_eq!(pieces(world.graph()), [(0.0, 300.0, 1, 1)]);
        assert_eq!(world.graph().live_nodes().count(), 2);
        assert!(world.redo());
        assert_eq!(pieces(world.graph()).len(), 3);
    }

    #[test]
    fn traffic_drives_through_a_lane_added_along_part_of_a_street() {
        let mut world = street_through(&[0.0, 600.0], &[]);
        // Cars on the street first, so that some are on the stretch when
        // it is rebuilt.
        let road = world
            .graph()
            .segment(world.graph().live_segments().next().unwrap())
            .clone();
        let mut spawned = 0;
        let mut spawn = |world: &mut World, ways: [&EdgeId; 2]| {
            for &lane in ways {
                spawned += usize::from(world.spawn(vec![lane]).is_ok());
            }
        };
        for step in 0..200 {
            if step % 20 == 0 {
                spawn(&mut world, [&road.forward[0], &road.backward[0]]);
            }
            world.step();
        }
        add_lane(&mut world, point(200.0, 5.0), point(400.0, 5.0));
        let graph = world.graph();
        let [west, east] = [0.0, 600.0].map(|x| {
            graph
                .live_nodes()
                .find(|&node| graph.node(node).pos.x == x)
                .expect("an end")
        });
        let free = |edge| graph.free_flow_time(edge);
        let routes = [
            route::shortest_route(graph, west, east, free).expect("a way east"),
            route::shortest_route(graph, east, west, free).expect("a way west"),
        ];
        let mut arrived = 0;
        for step in 0..4000 {
            if step < 1000 && step % 25 == 0 {
                for route in &routes {
                    spawned += usize::from(world.spawn(route.clone()).is_ok());
                }
            }
            world.step();
            arrived += world.arrivals().len();
        }
        assert!(spawned >= 40, "only {spawned} spawned");
        assert_eq!(arrived, spawned, "{} still driving", world.vehicle_count());
    }
}
