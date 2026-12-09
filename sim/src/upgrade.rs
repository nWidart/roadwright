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
use crate::catalogue::ROADS;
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
}

impl Trouble {
    /// Where on the map the trouble is.
    pub fn at(&self) -> Option<Vec2> {
        match *self {
            Trouble::Locked { .. } => None,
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

/// A speed in m/s as the road tool shows it: whole km/h.
fn kmh(speed: f32) -> u32 {
    (speed * 3.6).round() as u32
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
        Unlock::road(kind)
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

/// Preview and plan for adding 1 lane to one side of an existing road.
#[derive(Clone, Debug)]
pub struct AddLane {
    pub upgrade: Upgrade,
    pub segment: SegmentId,
    /// Where along the road's centreline the pointer sits, m.
    pub along: f32,
    /// Which side of the road the new lane sits on: `+1.0` for right
    /// (forward direction), `-1.0` for left (backward direction).
    pub side: f32,
    /// Distance from the road's centreline to the existing kerb on that
    /// side, m. The new lane spans `[kerb, kerb + LANE_WIDTH]`.
    pub kerb: f32,
    /// Point on the existing kerb nearest the pointer, for drawing the
    /// width bracket and "Add lane" chip.
    pub anchor: Vec2,
    /// Unit outward normal pointing from the road into the new lane.
    pub outward: Vec2,
    /// Points along the middle of the new lane strip, for the blue hover
    /// highlight.
    pub strip: Vec<Vec2>,
}

/// Plans adding 1 lane to whichever side of the nearest road `point` hovers
/// over. Works on two-way roads (making asymmetric roads such as `2+1` or
/// `1+2`) and one-way roads (widening up to `MOST_LANES`).
pub fn plan_add_lane(graph: &Graph, town: &Town, point: Vec2, reach: f32) -> Option<AddLane> {
    let (segment, along) = graph.nearest_segment(point, reach)?;
    let road = graph.segment(segment);
    let len = road.centre.length();
    let (start, end) = graph.setbacks(segment);
    if len <= start + end {
        return None;
    }
    let along = along.clamp(start, len - end);
    let mid = road.centre.point_at(along);
    let dir = road.centre.direction_at(along);
    let right_normal = dir.perp();
    let right_side = (point - mid).dot(right_normal) >= 0.0;

    let had = road.lanes();
    let (next_lanes, side, kerb) = if had.backward > 0 {
        if right_side {
            if had.forward >= MOST_LANES {
                return None;
            }
            let kerb = f32::from(had.forward) * LANE_WIDTH;
            (
                Lanes {
                    forward: had.forward + 1,
                    backward: had.backward,
                    added: had.added,
                },
                1.0,
                kerb,
            )
        } else {
            if had.backward >= MOST_LANES {
                return None;
            }
            let kerb = f32::from(had.backward) * LANE_WIDTH;
            (
                Lanes {
                    forward: had.forward,
                    backward: had.backward + 1,
                    added: had.added,
                },
                -1.0,
                kerb,
            )
        }
    } else {
        if had.forward >= MOST_LANES {
            return None;
        }
        let half = f32::from(had.forward) * LANE_WIDTH / 2.0;
        let side = if right_side { 1.0 } else { -1.0 };
        (
            Lanes {
                forward: had.forward + 1,
                backward: 0,
                added: had.added,
            },
            side,
            half,
        )
    };

    let change = Change {
        segment,
        was: had,
        speed_was: road.speed_limit,
        kind: next_lanes,
        lanes: next_lanes,
        speed: road.speed_limit,
        reversed: false,
    };
    let changes = vec![change];
    let mut trial = graph.clone();
    let edit = rebuild(&mut trial, &changes);
    let lines = edit
        .added_segments
        .iter()
        .map(|&seg| trial.segment(seg).centre.clone())
        .collect();
    let problem = edit
        .added_segments
        .iter()
        .find_map(|&seg| road_problem(&mut trial, seg));
    let room = town.make_room(&trial, &edit);
    let cost = budget::cost(&trial, &edit);

    let outward = right_normal * side;
    let anchor = mid + outward * kerb;
    let strip_offset = side * (kerb + LANE_WIDTH / 2.0);
    let strip = Path::along(&road.curve, strip_offset).points().to_vec();

    Some(AddLane {
        upgrade: Upgrade {
            picked: 1,
            lanes: next_lanes,
            changes,
            speed_limit: road.speed_limit,
            lines,
            room,
            cost,
            problem,
        },
        segment,
        along,
        side,
        kerb,
        anchor,
        outward,
        strip,
    })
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
        let plan = roundabout::plan(&graph, Vec2::ZERO, 5.0);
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
}
