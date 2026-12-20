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
use crate::graph::{Edit, Graph, Lanes, MOST_LANES, NodeId, SegmentId};
use crate::progress::{self, Unlock};
use crate::roundabout;
use crate::town::{Room, Town, count};
use crate::world::World;

mod add_lane;
mod bus;
pub use bus::{bus_lanes, bus_road_at};

pub use add_lane::{AddLane, Stretch, build_add_lane, plan_add_lane, plan_lane, road_side_at};
pub(crate) use add_lane::{one_more, widen};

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
    picks_by(graph, path, |_, point| graph.nearest_segment(point, reach))
}

/// A projected view can resolve the visible deck before asking which way
/// the stroke ran. Keep the same click and chain rules in both views.
pub fn picks_by(
    graph: &Graph,
    path: &[Vec2],
    nearest: impl Fn(usize, Vec2) -> Option<(SegmentId, f32)>,
) -> Vec<Pick> {
    let Some(&last) = path.last() else {
        return Vec::new();
    };
    if path.iter().all(|point| point.distance(path[0]) < CLICK) {
        return nearest(path.len() - 1, last)
            .map(|(segment, along)| click(graph, last, segment, along))
            .into_iter()
            .collect();
    }
    // Each road, with where along it the pointer first and last was.
    let mut found: Vec<(SegmentId, f32, f32)> = Vec::new();
    for (index, &point) in path.iter().enumerate() {
        let Some((segment, along)) = nearest(index, point) else {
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
fn click(graph: &Graph, point: Vec2, segment: SegmentId, along: f32) -> Pick {
    let road = graph.segment(segment);
    let forward = (!road.backward.is_empty()).then(|| {
        let direction = road.centre.direction_at(along);
        (point - road.centre.point_at(along)).dot(direction.perp()) >= 0.0
    });
    Pick { segment, forward }
}

/// What one road becomes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub segment: SegmentId,
    /// The kind of road it is now: its lanes without those added beside
    /// slip roads.
    pub was: Lanes,
    pub bus_lanes_removed: usize,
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
        let mut built = (0..kept).fold(lanes, |lanes, _| lanes.with_lane_by_kerb(true));
        if !catalogue::area(speed_limit).outside_town() {
            built.bus = [
                built.forward >= 2 && had.bus[usize::from(reversed && had.backward > 0)],
                built.backward >= 2 && had.bus[1],
            ];
        }
        let painted = |lanes: Lanes| lanes.bus.into_iter().filter(|on| *on).count();
        (!same).then_some(Change {
            bus_lanes_removed: painted(had).saturating_sub(painted(built)),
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
        let lost = self
            .changes
            .iter()
            .map(|change| change.bus_lanes_removed)
            .sum();
        if lost > 0 {
            said.push(format!("{} removed", count(lost, "bus lane")));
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
    checked_plan(graph, town, most_people, picks, lanes, speed_limit, changes)
}

/// Unlike an upgrade, removing a marked lane keeps the through lanes in place.
pub fn remove_auxiliary(graph: &Graph, town: &Town, level: u32, pick: Pick) -> Upgrade {
    let road = graph.segment(pick.segment);
    let lanes = road.lanes().without_auxiliary();
    let kind = lanes.kind();
    let speed = road.speed_limit;
    let change = Change {
        segment: pick.segment,
        was: kind,
        kind,
        lanes,
        speed,
        speed_was: speed,
        reversed: false,
        bus_lanes_removed: 0,
    };
    checked_plan(graph, town, level, &[pick], kind, speed, vec![change])
}

fn checked_plan(
    graph: &Graph,
    town: &Town,
    most_people: u32,
    picks: &[Pick],
    lanes: Lanes,
    speed_limit: f32,
    changes: Vec<Change>,
) -> Upgrade {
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
    if let Some(problem) = editor::motorway::road_problem(graph, segment) {
        return Some(Trouble::Road(problem));
    }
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
mod tests;
