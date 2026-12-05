//! Changing roads that are there to another kind in place, as the upgrade
//! tool of Cities: Skylines does: click a road, or drag along a chain of
//! them, and each becomes the kind of road chosen.
//!
//! A road keeps its curve and its junctions; only its lanes and its speed
//! limit change. A one-way road runs the way the pointer was dragged along
//! it. Clicked, a two-way road keeps the lane that was clicked, and a one-way
//! road chosen again is turned round.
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

use crate::curve::Path;
use crate::editor::{self, Anchor, MIN_LENGTH, Problem};
use crate::graph::{Edit, Graph, LANE_WIDTH, Lanes, NodeId, SegmentId};
use crate::progress::{self, Unlock};
use crate::town::{Room, Town, Widened};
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
    /// The lanes it has now.
    pub was: Lanes,
    pub lanes: Lanes,
    /// Whether it is rebuilt from its `to` end to its `from` end.
    pub reversed: bool,
}

impl Change {
    /// What becomes of a road that was picked, made into a road with
    /// `lanes` and `speed_limit`. `None` if it is that already.
    fn of(graph: &Graph, pick: Pick, lanes: Lanes, speed_limit: f32) -> Option<Change> {
        let road = graph.segment(pick.segment);
        let was = road.lanes();
        // A one-way road runs the way the pointer said, or, clicked, turns
        // round if it is that road already.
        let reversed =
            lanes.backward == 0 && !pick.forward.unwrap_or(was.backward > 0 || was != lanes);
        // Speeds from the page are rounded a little differently.
        let same_speed = (road.speed_limit - speed_limit).abs() < 0.01;
        let same = was == lanes && !reversed && same_speed;
        (!same).then_some(Change {
            segment: pick.segment,
            was,
            lanes,
            reversed,
        })
    }
}

/// Why an upgrade cannot be built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trouble {
    /// The road chosen is not unlocked yet.
    Locked { unlock: Unlock, people: u32 },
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
            Trouble::Locked { unlock, people } => {
                write!(out, "{} unlocks at {people} people.", unlock.name())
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
    pub lanes: Lanes,
    pub changes: Vec<Change>,
    pub speed_limit: f32,
    /// The middle of each changed road, in the order of `changes`, the way
    /// the traffic of a one-way road runs.
    pub lines: Vec<Path>,
    /// The buildings that wider roads push back or pull down.
    pub room: Room,
    pub problem: Option<Trouble>,
}

impl Upgrade {
    /// What to tell the player: what is wrong, or how much road changes and
    /// how its lanes change, each part apart from the next by " · ", or
    /// that the roads picked are of the kind chosen already.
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
        let mut was: Vec<String> = Vec::new();
        for change in self
            .changes
            .iter()
            .filter(|change| change.was != change.lanes)
        {
            let label = label(change.was);
            if !was.contains(&label) {
                was.push(label);
            }
        }
        if !was.is_empty() {
            said.push(format!("{} → {}", was.join(", "), label(self.lanes)));
        }
        // One-way roads that only change the way they run.
        let turned = (self.changes.iter())
            .filter(|change| change.reversed && change.was == change.lanes)
            .count();
        if turned > 0 {
            said.push(format!("{turned} turned round"));
        }
        let Room { moved, removed } = &self.room;
        if !moved.is_empty() {
            said.push(format!("{} moved back", count(moved.len(), "building")));
        }
        if !removed.is_empty() {
            said.push(format!("{} removed", count(removed.len(), "building")));
        }
        said.join(" · ")
    }
}

/// `count` of `thing`, as "1 road" or "3 roads".
fn count(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    }
}

/// How a road's lanes are put to the player.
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
        lanes,
        changes: Vec::new(),
        speed_limit,
        lines: Vec::new(),
        room: Room::default(),
        problem: None,
    };
    if changes.is_empty() {
        return upgrade;
    }
    let mut trial = graph.clone();
    let edit = rebuild(&mut trial, &changes, speed_limit);
    let lines = edit
        .added_segments
        .iter()
        .map(|&segment| trial.segment(segment).centre.clone())
        .collect();
    let locked = Unlock::road(lanes)
        .filter(|&unlock| !progress::is_unlocked(unlock, most_people))
        .map(|unlock| Trouble::Locked {
            unlock,
            people: progress::unlocks_at(unlock).unwrap_or(0),
        });
    let problem = locked.or_else(|| {
        edit.added_segments
            .iter()
            .find_map(|&segment| road_problem(&mut trial, segment))
    });
    let widened: Vec<Widened> = (changes.iter().zip(&edit.added_segments))
        .map(|(change, &now)| Widened {
            was: change.segment,
            now,
            by: change.lanes.half_width() - change.was.half_width(),
        })
        .filter(|road| road.by > 0.0)
        .collect();
    upgrade.room = town.make_room(&trial, &widened);
    upgrade.changes = changes;
    upgrade.lines = lines;
    upgrade.problem = problem;
    upgrade
}

/// Changes the roads as worked out, as one change of the roads, and moves
/// and pulls down the buildings in their way, as one stroke of the town.
/// Returns `None` if nothing changed, as when the upgrade has a problem,
/// or else whether any building did.
pub fn build(world: &mut World, town: &mut Town, upgrade: &Upgrade) -> Option<bool> {
    if upgrade.problem.is_some() || upgrade.changes.is_empty() {
        return None;
    }
    world.edit(|graph| (rebuild(graph, &upgrade.changes, upgrade.speed_limit), ()));
    town.make_room_for(&upgrade.room);
    Some(town.end_stroke())
}

/// Puts a new road with the new lanes in the place of each road changed,
/// between the same nodes and along the same curve.
fn rebuild(graph: &mut Graph, changes: &[Change], speed_limit: f32) -> Edit {
    let mut edit = Edit::default();
    for change in changes {
        let road = graph.segment(change.segment).clone();
        graph.remove_segment(change.segment);
        let (from, to, curve) = match change.reversed {
            true => (road.to, road.from, road.curve.reversed()),
            false => (road.from, road.to, road.curve),
        };
        let added = graph.add_segment_with(from, to, curve, speed_limit, change.lanes);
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
    let problem = editor::finish(graph, road.curve, start, end, lanes)
        .problem
        .or_else(|| short_for_junctions(graph, segment));
    graph.revert(&Edit {
        removed_segments: vec![segment],
        ..Edit::default()
    });
    problem.map(Trouble::Road)
}

/// Whether a road is too short for the junctions at its ends at its width.
/// The road tool asks this of the pieces between the junctions a new road
/// makes; a wider road asks it of its own ends too, since its junctions
/// grow. The road must be out of `graph`.
fn short_for_junctions(graph: &Graph, segment: SegmentId) -> Option<Problem> {
    let road = graph.segment(segment);
    let half_width = road.lanes().half_width();
    // The room more than a junction of two streets takes.
    let room = |node: NodeId| {
        graph
            .segments_at(node)
            .into_iter()
            .map(|other| half_width.max(graph.segment(other).lanes().half_width()) - LANE_WIDTH)
            .reduce(f32::max)
            .unwrap_or(0.0)
    };
    let length = road.centre.length();
    (length < MIN_LENGTH + room(road.from) + room(road.to)).then(|| Problem::ShortPiece {
        at: road.centre.point_at(length / 2.0),
        length,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use hecs::Entity;

    use super::*;
    use crate::catalogue::Model;
    use crate::curve::Bezier;
    use crate::graph::EdgeId;
    use crate::lanes::Arrows;
    use crate::town::Building;
    use crate::vehicle::{Motion, Route};
    use crate::world::VEHICLE_LENGTH;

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
        let picks = picks(world.graph(), path, REACH);
        let upgrade = plan(world.graph(), &Town::new(), EVERYONE, &picks, lanes, SPEED);
        build(world, &mut Town::new(), &upgrade);
        upgrade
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
        let early = plan(&graph, &Town::new(), 24, &pick, AVENUE, SPEED);
        assert_eq!(
            early.problem,
            Some(Trouble::Locked {
                unlock: Unlock::Avenue,
                people: 25
            })
        );
        assert_eq!(early.summary(), "Avenue unlocks at 25 people.");
        let mut world = World::new(graph);
        assert_eq!(build(&mut world, &mut Town::new(), &early), None);
        assert!(!world.can_undo());
        let later = plan(world.graph(), &Town::new(), 25, &pick, AVENUE, SPEED);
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

    /// A 300 m street along the x axis with cottages along its north side
    /// and workshops along its south side, people moved in, and a street
    /// 40 m north of it with a cottage behind the first. Returns the
    /// street, the cottage behind, and the other buildings.
    fn street_with_homes() -> (World, Town, SegmentId, Entity, Vec<Entity>) {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        let (lane, _) = graph.add_road(west, east, SPEED);
        let street = graph.edge(lane).segment;
        let (west, east) = (graph.add_node(0.0, -40.0), graph.add_node(300.0, -40.0));
        graph.add_road(west, east, SPEED);
        let mut town = Town::new();
        let mut put = |x: f32, y: f32, model: Model| {
            let site = town.site_near(&graph, point(x, y), model).unwrap();
            town.place(&graph, site).unwrap()
        };
        let behind = put(60.0, -30.0, Model::Cottage);
        let mut beside: Vec<Entity> = (0..6)
            .map(|at| put(60.0 + 40.0 * at as f32, -12.0, Model::Cottage))
            .collect();
        beside.extend((0..3).map(|at| put(80.0 + 70.0 * at as f32, 12.0, Model::Workshop)));
        town.end_stroke();
        town.settle(&graph, 15);
        (World::new(graph), town, street, behind, beside)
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
        assert!(
            wider.summary().ends_with(" · 9 buildings moved back"),
            "{}",
            wider.summary()
        );
        assert_eq!(build(&mut world, &mut town, &wider), Some(true));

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
        town.undo(world.graph());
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
                .ends_with(" · 8 buildings moved back · 1 building removed")
        );
        let was = building(&town, beside[0]).unwrap();
        build(&mut world, &mut town, &wider);
        assert!(building(&town, beside[0]).is_none());
        assert!(building(&town, behind).is_some());

        world.undo();
        town.undo(world.graph());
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
}
