//! Browser shell around the simulation. Runs a town from a hamlet up, lets
//! the page change its roads and its buildings, and lays out what the page
//! needs to draw in plain float arrays.

use std::collections::HashMap;

use glam::Vec2;
use hecs::Entity;
use sim::budget::Budget;
use sim::catalogue::{Area, ROADS, RoadGroup};
use sim::curve::{Bezier, Path};
use sim::editor::{self, Anchor, Layout, Options, Plan, Preview, Problem, RoadTool};
use sim::graph::{EdgeId, Edit, Graph, LANE_WIDTH, Lanes, NodeId, SegmentId};
use sim::junction;
use sim::lanes;
use sim::maps;
use sim::progress::{self, Unlock};
use sim::roundabout;
use sim::terrain::{Ground, Terrain};
use sim::town::{
    self, Building, Growth, Kind, Model, PARK_REACH, PAVEMENT, PenaltyKind, Person, Placement,
    Room, Site, Town,
};
use sim::turn_lanes;
use sim::upgrade::{self, AddLane, Upgrade};
use sim::vehicle::{Motion, Route};
use sim::world::{DT, JunctionSetup, VEHICLE_LENGTH, World};
use wasm_bindgen::prelude::*;

mod brush;
mod budget;
mod elevation;
mod forks;
mod junctions;
mod letters;
mod reshape;
mod saving;
mod scenarios;
mod tapers;

/// Values in the frame buffer for each vehicle: x, y, previous x, previous y,
/// heading, speed as a fraction of the speed limit, a whole number that
/// stays with the vehicle, to pick its paint by, how high it is, in levels,
/// and its vehicle class (0 car, 1 delivery van, 2 heavy freight truck).
const FLOATS_PER_VEHICLE: usize = 9;

/// Kinds of shape in the terrain, as the first value of each.
const SHAPE_LAKE: f32 = 0.0;
const SHAPE_MOUNTAIN: f32 = 1.0;
const SHAPE_RIVER: f32 = 2.0;
const SHAPE_FERTILE: f32 = 3.0;
/// How far a bridge is drawn onto the banks at each end, m.
const BRIDGE_ABUTMENT: f32 = 4.0;

/// Kinds of mark on what the inspector shows, as the third value of each.
const MARK_HERE: f32 = 0.0;
const MARK_HOME: f32 = 1.0;
const MARK_WORK: f32 = 2.0;
const MARK_GOING_TO: f32 = 3.0;

/// Kinds of line painted on the roads.
const MARKING_CENTRE: f32 = 0.0;
const MARKING_STOP: f32 = 1.0;
const MARKING_LANE: f32 = 2.0;
/// A solid line between two lanes that part or come together at a fork, or
/// that lead different ways at the junction ahead.
const MARKING_SOLID: f32 = 3.0;
/// How far the surface of a road reaches into the junctions at its ends, m.
const SEAM: f32 = 0.3;
/// A junction that takes less room than this from a road is a bend in it,
/// not a place to wait, m.
const MARKED_SETBACK: f32 = 2.0;

/// Kinds of mark in a preview, as the third value of each mark.
const MARK_OPEN_GROUND: f32 = 0.0;
const MARK_JUNCTION: f32 = 1.0;
const MARK_ON_ROAD: f32 = 2.0;
const MARK_CROSSING: f32 = 3.0;
const MARK_PROBLEM: f32 = 4.0;
/// Where the road goes over or under another.
const MARK_PASS: f32 = 5.0;

#[wasm_bindgen]
pub fn step_seconds() -> f32 {
    DT
}

#[wasm_bindgen]
pub fn steps_per_day() -> u32 {
    (town::DAY / DT).round() as u32
}

#[wasm_bindgen]
pub fn lane_width() -> f32 {
    LANE_WIDTH
}

#[wasm_bindgen]
pub fn vehicle_length() -> f32 {
    VEHICLE_LENGTH
}

#[wasm_bindgen]
pub fn floats_per_vehicle() -> usize {
    FLOATS_PER_VEHICLE
}

/// Width of the pavement between a road and the buildings on it, m.
#[wasm_bindgen]
pub fn pavement() -> f32 {
    PAVEMENT
}

/// How near a park has to be to a home to keep it happy, m.
#[wasm_bindgen]
pub fn park_reach() -> f32 {
    PARK_REACH
}

/// How far what a model of building, by its number, does to the homes
/// round it reaches, m: the good of a park or the noise of work. 0 for one
/// that does nothing to them.
#[wasm_bindgen]
pub fn model_reach(model: usize) -> f32 {
    model_number(model).map_or(0.0, town::reach)
}

/// How many times as long as on empty roads drives to and from work can
/// take before nobody moves to town.
#[wasm_bindgen]
pub fn growth_stops_at() -> f32 {
    town::SLOW_COMMUTE
}

/// How many times as long as on empty roads drives to and from work can
/// take before the town grows slower.
#[wasm_bindgen]
pub fn growth_slows_at() -> f32 {
    town::BEARABLE_COMMUTE
}

/// How many models of building there are. They are numbered from 0: homes,
/// then work, then leisure.
#[wasm_bindgen]
pub fn model_count() -> usize {
    Model::ALL.len()
}

/// Tunes the game by `json`, the tuning file of the admin panel's `page`
/// (`buildings`, `levels` or `freight`): see `sim::tuning`. A new game uses it. Says
/// what is wrong with the file, or nothing if it fits.
#[wasm_bindgen]
pub fn set_tuning(page: &str, json: &str) -> String {
    sim::tuning::set(page, json).err().unwrap_or_default()
}

/// How long a producer with `workers` takes to make a load of goods, s.
#[wasm_bindgen]
pub fn freight_load_time(workers: u32) -> f32 {
    sim::tuning::with(|tuning| tuning.freight.load_time(workers))
}

/// The name of a model in `tuning/buildings.json`, such as
/// `small_residential`. Empty if there is no such model.
#[wasm_bindgen]
pub fn model_key(model: usize) -> String {
    model_number(model).map_or(String::new(), Model::key)
}

/// The name of a model. Empty if there is no such model.
#[wasm_bindgen]
pub fn model_name(model: usize) -> String {
    model_number(model).map_or(String::new(), |model| model.spec().name.to_string())
}

/// What a model is for: 0 residential, 1 commercial, 2 office, 3 production.
#[wasm_bindgen]
pub fn model_kind(model: usize) -> u32 {
    model_number(model).map_or(0, |model| kind_number(model.spec().kind) as u32)
}

/// Terrain rule for a model: 0 dry land, 1 fertile green soil, 2 near mountain,
/// 3 near water.
#[wasm_bindgen]
pub fn model_placement(model: usize) -> u32 {
    model_number(model).map_or(0, |model| match model.spec().placement {
        Placement::DryLand => 0,
        Placement::Fertile => 1,
        Placement::NearMountain => 2,
        Placement::NearWater => 3,
    })
}

/// Human-readable label for a satisfaction penalty code.
#[wasm_bindgen]
pub fn penalty_label(code: u32) -> String {
    match code {
        0 => PenaltyKind::NearbyCommercial.label(),
        1 => PenaltyKind::WorkplaceAccess.label(),
        2 => PenaltyKind::MapWideAccess.label(),
        3 => PenaltyKind::WorkerAccess.label(),
        4 => PenaltyKind::SupplyDelivery.label(),
        5 => PenaltyKind::AirPollution.label(),
        6 => PenaltyKind::NoisePollution.label(),
        _ => "",
    }
    .to_string()
}

/// What a model does for the town: a few words each, with " · " between.
#[wasm_bindgen]
pub fn model_facts(model: usize) -> String {
    model_number(model).map_or(String::new(), |model| model.spec().lines().join(" · "))
}

/// The width of a model along its road and its depth back from it, m.
#[wasm_bindgen]
pub fn model_size(model: usize) -> Vec<f32> {
    model_number(model).map_or(Vec::new(), |model| model.size().to_array().to_vec())
}

fn model_number(model: usize) -> Option<Model> {
    Model::ALL.get(model).copied()
}

/// How many kinds of road the road tool lays. They are numbered from 0,
/// group by group, narrowest first.
#[wasm_bindgen]
pub fn road_type_count() -> usize {
    ROADS.len()
}

/// The name of a kind of road. Empty if there is no such kind.
#[wasm_bindgen]
pub fn road_type_name(road: usize) -> String {
    ROADS
        .get(road)
        .map_or(String::new(), |road| road.name.to_string())
}

/// The group a kind of road is in, by its number in `road_group_name`.
#[wasm_bindgen]
pub fn road_type_group(road: usize) -> usize {
    ROADS.get(road).map_or(0, |road| {
        RoadGroup::ALL
            .iter()
            .position(|&group| group == road.group)
            .unwrap_or(0)
    })
}

/// The lanes of a kind of road each way: forward, then backward, which is 0
/// on a one-way road.
#[wasm_bindgen]
pub fn road_type_lanes(road: usize) -> Vec<u8> {
    ROADS.get(road).map_or(Vec::new(), |road| {
        vec![road.lanes.forward, road.lanes.backward]
    })
}

/// The speed limit of a kind of road, km/h.
#[wasm_bindgen]
pub fn road_type_speed(road: usize) -> u32 {
    ROADS.get(road).map_or(0, |road| road.speed)
}

/// How many groups of road there are.
#[wasm_bindgen]
pub fn road_group_count() -> usize {
    RoadGroup::ALL.len()
}

/// The name of a group of road. Empty if there is no such group.
#[wasm_bindgen]
pub fn road_group_name(group: usize) -> String {
    RoadGroup::ALL
        .get(group)
        .map_or(String::new(), |group| group.name().to_string())
}

/// The number of people at which a road with `lanes` in `area` unlocks, or
/// 0 if it can be built from the start.
fn road_unlocks_at(lanes: Lanes, area: Area) -> u32 {
    Unlock::road(lanes, area)
        .and_then(progress::unlocks_at)
        .unwrap_or(0)
}

/// A direction as radians clockwise from the x axis.
fn angle(direction: Vec2) -> f32 {
    direction.y.atan2(direction.x)
}

/// A change that can be undone.
enum Change {
    /// The roads, and with `buildings` those moved back or pulled down to
    /// make room for them.
    Roads {
        buildings: bool,
    },
    Reshape(Box<sim::reshape::Change>),
    /// Buildings put up or pulled down by hand.
    Buildings,
    /// What the player set at a junction: lane connections, signs, lights
    /// or phases, as they were before and after.
    Junction {
        node: NodeId,
        before: Box<JunctionSetup>,
        after: Box<JunctionSetup>,
    },
    /// Roads marked as priority roads by hand, with `on`, or the mark
    /// taken off: each with its mark before.
    Priority {
        on: bool,
        marks: Vec<(SegmentId, Option<bool>)>,
    },
}

/// What the inspector is looking at.
#[derive(Clone, Copy, PartialEq)]
enum Selected {
    Person(Entity),
    Building(Entity),
    Freight(Entity),
    Road(SegmentId),
}

fn kind_number(kind: Kind) -> f32 {
    match kind {
        Kind::Residential => 0.0,
        Kind::Commercial => 1.0,
        Kind::Office => 2.0,
        Kind::Production => 3.0,
    }
}

/// What the road tool would do at the pointer, laid out for drawing.
#[derive(Default)]
struct Shown {
    /// The middle of the planned road as x, y pairs.
    line: Vec<f32>,
    /// How high the planned road is at each point of `line`, in levels.
    heights: Vec<f32>,
    /// x, y, kind for each end, crossing and problem.
    marks: Vec<f32>,
    /// Bars and lanes at the kerb, as in `preview_slips`.
    slips: Vec<f32>,
    /// A single lane through a slip road, including its turns.
    slip_path: Vec<f32>,
    /// x1, y1, x2, y2 of the line the road was straightened onto, or empty.
    guide: Vec<f32>,
    /// x1, y1, x2, y2 of each guide line the end of the road sticks to.
    guides: Vec<f32>,
    /// The roads of a grid or a parallel road: for each, the number of
    /// points, then x, y for each point.
    lines: Vec<f32>,
    /// For each of `lines` that is not of the kind the road tool builds, as
    /// a road the upgrade tool changes may not be: its width kerb to kerb,
    /// m, then 1 if it is one-way, else 0. Empty if each is of that kind.
    line_kinds: Vec<f32>,
    /// The stretches of the planned road over water, laid out as `bridges`.
    bridges: Vec<f32>,
    /// Where the planned road splits from or joins a one-way road, the way
    /// from each lane in to each lane out: for each, the number of points,
    /// 1 if it leads from or to the new road else 0, then x, y for each point.
    links: Vec<f32>,
    /// The buildings that the roads previewed move, pull down or make
    /// noisy: for each, x, y of its middle, the direction it faces, its
    /// width and depth, then 0 if it moves there, 1 if it comes down where
    /// it stands or 2 if it is a home that the roads would be loud for.
    buildings: Vec<f32>,
    /// What the change costs, in metres of road: see `Sim::preview_cost`.
    cost: i32,
    /// The radius of the planned road, m, if it bends and is long enough to
    /// be a road.
    bend: Option<f32>,
    note: String,
    buildable: bool,
}

/// The buildings that `room` moves, pulls down or makes noisy, laid out
/// as `Shown::buildings`.
fn footprints(town: &Town, room: &Room) -> Vec<f32> {
    let footprint = |pos: Vec2, facing: Vec2, size: Vec2, what: f32| {
        [pos.x, pos.y, angle(facing), size.x, size.y, what]
    };
    let moved =
        (room.moved.iter()).map(|(_, site)| footprint(site.pos, site.facing, site.size, 0.0));
    let entities = town.entities();
    let standing = |ids: &'_ [Entity], what: f32| {
        (ids.iter())
            .filter_map(|&id| entities.get::<&Building>(id).ok())
            .map(move |found| footprint(found.pos, found.facing, found.size, what))
            .collect::<Vec<_>>()
    };
    let removed = standing(&room.removed, 1.0);
    let noisy = standing(&room.noisy, 2.0);
    moved.chain(removed).chain(noisy).flatten().collect()
}

/// What a grid or a parallel road was worked out with. While all of it
/// is the same, so is what the preview shows.
#[derive(PartialEq)]
struct Laid {
    pieces: Vec<Bezier>,
    piece_lanes: Vec<Lanes>,
    /// The roads and the buildings, as counted by `road_changes` and
    /// `building_changes`.
    roads: u32,
    buildings: u32,
    speed_limit: f32,
    budget: Budget,
}

#[wasm_bindgen]
pub struct Sim {
    world: World,
    town: Town,
    /// Changes made to roads and buildings, oldest first, and those taken
    /// back.
    done: Vec<Change>,
    undone: Vec<Change>,
    /// Why the building last previewed cannot be built, or empty.
    build_note: String,
    /// What is on the label of each road that `new_roads` last gave.
    new_road_notes: Vec<String>,
    /// The writers of the letters that `letters` last gave, and what each
    /// letter said, in that order; and what each of the thanks said that
    /// `thanks` last gave.
    letter_writers: Vec<Entity>,
    letter_notes: Vec<String>,
    thanks_notes: Vec<String>,
    selected: Option<Selected>,
    /// Which vehicle used each entity slot after the previous step, and
    /// where it was.
    last_position: Vec<Option<(Entity, Vec2)>>,
    frame: Vec<f32>,
    tool: RoadTool,
    /// The lanes of the roads the road tool builds.
    road_lanes: Lanes,
    /// The level of the next point the road tool puts down.
    road_level: i8,
    /// Whether the road tool draws a one-way road from its end: see
    /// `set_road_flipped`.
    road_flipped: bool,
    /// Whether a slip road that the road tool builds gets a lane beside it.
    slip_lane: bool,
    /// Whether the road tool holds a radius, and the radius that it holds
    /// or held last, m: see `set_road_hold`.
    road_held: bool,
    road_hold: f32,
    /// Curve mode when drawing roads: 0 = short turn (compact fillet + straight
    /// exit), 1 = big curve (sweeping circular arc).
    road_curve_mode: u8,
    shown: Shown,
    /// What the grid or parallel road that `shown` shows was worked out
    /// with.
    laid: Option<Laid>,
    /// The roundabout last priced and what it costs, with the roads it
    /// was worked out on, as counted by `road_changes`.
    ring: Option<(roundabout::Plan, u32, i32)>,
    /// The junction with turn lanes last worked out, with the roads it was
    /// worked out on, as counted by `road_changes`, and what building it
    /// would do: see `TurnLanesPreview`.
    turn_lanes: Option<(turn_lanes::Plan, u32, junctions::TurnLanesPreview)>,
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Sim {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Sim {
        let world = World::new(maps::hamlet());
        let town = town::hamlet();
        Sim::game(world, town)
    }

    /// A game on a map made up from `seed`: the same seed always gives the
    /// same map.
    pub fn made_up(seed: u32) -> Sim {
        let (graph, town) = maps::made_up(seed);
        Sim::game(World::new(graph), town)
    }

    /// A game: roads cost metres of the budget. A world is made with free
    /// build on, and `with` alone leaves it so.
    fn game(mut world: World, town: Town) -> Sim {
        world.budget_mut().set_free(false);
        Sim::with(world, town)
    }

    fn with(world: World, town: Town) -> Sim {
        Sim {
            town,
            world,
            done: Vec::new(),
            undone: Vec::new(),
            build_note: String::new(),
            new_road_notes: Vec::new(),
            letter_writers: Vec::new(),
            letter_notes: Vec::new(),
            thanks_notes: Vec::new(),
            selected: None,
            last_position: Vec::new(),
            frame: Vec::new(),
            tool: RoadTool::default(),
            road_lanes: Lanes::default(),
            road_level: 0,
            road_flipped: false,
            slip_lane: true,
            road_held: false,
            road_hold: FIRST_HOLD,
            road_curve_mode: 1,
            shown: Shown::default(),
            laid: None,
            ring: None,
            turn_lanes: None,
        }
    }

    /// Advances the simulation by `step_seconds()` and rewrites the frame.
    pub fn step(&mut self) {
        self.town.step(&mut self.world);
        self.write_frame();
    }

    /// Notes a change to the roads, if `change` made one, so that it is the
    /// next thing to undo, with the buildings that it moved back or pulled
    /// down to make room. A change that `carries_on` the road built last, a
    /// piece drawn on from it, has the same label as new.
    fn changing_roads<T>(&mut self, carries_on: bool, change: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.world.road_changes();
        let result = change(self);
        if self.world.road_changes() != before {
            let edit = self.world.last_edit().expect("a change to undo");
            let buildings =
                (self.town).make_room_for_roads(self.world.graph(), edit, self.world.tick());
            (self.town).roads_built(self.world.graph(), edit, self.world.tick(), carries_on);
            self.town.start_comparison();
            self.town.sync_roads(&mut self.world);
            self.record(Change::Roads { buildings });
        }
        self.write_frame();
        result
    }

    /// Notes a change to what the player set at the junction at `node`, if
    /// `change` made one, so that it is the next thing to undo. Changes
    /// nothing where there is no junction, as when a closed panel asks.
    fn changing_junction<T: Default>(
        &mut self,
        node: NodeId,
        change: impl FnOnce(&mut Self) -> T,
    ) -> T {
        if !self.world.graph().node_is_live(node) {
            return T::default();
        }
        let before = self.world.junction_setup(node);
        let result = change(self);
        let after = self.world.junction_setup(node);
        if after != before {
            self.town.start_comparison();
            self.record(Change::Junction {
                node,
                before: Box::new(before),
                after: Box::new(after),
            });
        }
        result
    }

    /// Makes a change again with `forward`, or takes it back.
    fn make(&mut self, change: &Change, forward: bool) -> bool {
        match change {
            Change::Reshape(edit) => {
                if let Err(problem) = edit.replay(&mut self.world, &mut self.town, forward) {
                    self.build_note = problem.into();
                    return false;
                }
                self.finish_reshape(edit);
            }
            Change::Roads { buildings } => {
                if forward {
                    self.world.redo();
                    self.tool.stop();
                } else {
                    self.world.undo();
                    self.tool.step_back(self.world.graph());
                }
                self.end_flip();
                if *buildings {
                    self.make(&Change::Buildings, forward);
                }
                self.town.start_comparison();
                self.town.sync_roads(&mut self.world);
                self.write_frame();
            }
            Change::Buildings => {
                let done = if forward {
                    self.town.redo(self.world.graph(), self.world.tick())
                } else {
                    self.town.undo(self.world.graph(), self.world.tick())
                };
                if !done {
                    self.build_note = "Move blocked by another plot or an incoming trip.".into();
                }
                return done;
            }
            Change::Junction {
                node,
                before,
                after,
            } => {
                let setup = if forward { after } else { before };
                self.world.set_junction_setup(*node, setup);
                self.write_frame();
            }
            Change::Priority { on, marks } => {
                for &(road, before) in marks {
                    let mark = if forward { Some(*on) } else { before };
                    self.world.controls_mut().set_priority(road, mark);
                }
                self.write_frame();
            }
        }
        true
    }

    /// Notes a change as the next thing to undo.
    fn record(&mut self, change: Change) {
        self.done.push(change);
        self.undone.clear();
    }

    /// The middle of every piece of road. For each: the number of points,
    /// the speed limit in m/s, the width kerb to kerb in metres, then x, y
    /// for each point.
    pub fn roads(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut roads = Vec::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            let surface = road.surface();
            roads.extend([
                surface.points().len() as f32,
                road.speed_limit,
                road.lanes().width(),
            ]);
            roads.extend(surface.points().iter().flat_map(|point| [point.x, point.y]));
        }
        roads
    }

    /// The surface of every piece of road between the junctions at its
    /// ends, which `junctions()` covers, as strips, and the sweeps of the
    /// lanes that leave or join a road at a fork (see `forks`). For each:
    /// the number of points, the speed limit in m/s, the width in metres,
    /// then x, y for each point down the middle. A road is one strip, kerb
    /// to kerb, and more where a lane starts or ends at its kerb: those ease
    /// the lane across beside the road before it or after it (see
    /// `tapers`). A sweep is as wide as the road that leaves or joins, and
    /// more strips where its edge eases out; it has the lower speed limit
    /// of the two roads that its lanes join.
    pub fn road_surfaces(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut surfaces = Vec::new();
        let mut surface = |speed: f32, width: f32, points: &[Vec2]| {
            surfaces.extend([points.len() as f32, speed, width]);
            surfaces.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for segment in graph.live_segments() {
            let speed = graph.segment(segment).speed_limit;
            for strip in tapers::road_strips(graph, segment) {
                surface(speed, strip.width, &strip.points);
            }
        }
        for node in graph.live_nodes() {
            for sweep in forks::sweeps(graph, node) {
                surface(sweep.speed, sweep.width, &sweep.line.points);
            }
        }
        surfaces
    }

    /// Where the roads at each node meet, between the ends of their
    /// surfaces. For each patch: the number of points, the radius of a
    /// round patch there (the narrowest half of any road, which rounds off
    /// a dead end and the outside of a corner), the highest speed limit
    /// there, the x, y of the node, then x, y for each point round the
    /// patch: the least that takes in the kerbs of each road, where its
    /// surface ends and level with the node. A fork has a patch only for
    /// each road that carries on through it. A dead end has no round patch:
    /// the road stops square at its node, as far as it was drawn, so that
    /// a gap cut in a road shows as wide as it is.
    pub fn junctions(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut junctions = Vec::new();
        for node in graph.live_nodes() {
            let at = graph.node(node).pos;
            for (corners, radius, speed) in junction_patches(graph, node) {
                junctions.extend([corners.len() as f32, radius, speed, at.x, at.y]);
                junctions.extend(corners.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        junctions
    }

    /// How wide the roads that the road tool builds are, kerb to kerb, m.
    pub fn road_tool_width(&self) -> f32 {
        self.road_lanes.width()
    }

    /// The lakes, mountains and rivers. For each: its kind (0 a lake, 1 a
    /// mountain, 2 a river), the width of a river in metres or 0, the number
    /// of points, then x, y for each point: round the edge of a lake or a
    /// mountain, down the middle of a river. They never change.
    pub fn terrain(&self) -> Vec<f32> {
        let terrain = self.world.graph().terrain();
        let mut shapes = Vec::new();
        let mut shape = |kind: f32, width: f32, points: &[Vec2]| {
            shapes.extend([kind, width, points.len() as f32]);
            shapes.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for lake in &terrain.lakes {
            shape(SHAPE_LAKE, 0.0, &lake.outline());
        }
        for mountain in &terrain.mountains {
            shape(SHAPE_MOUNTAIN, 0.0, &mountain.outline());
        }
        for river in &terrain.rivers {
            shape(SHAPE_RIVER, river.width, &river.line);
        }
        for fertile in &terrain.fertile {
            shape(SHAPE_FERTILE, 0.0, &fertile.outline());
        }
        shapes
    }

    /// What the ground is at a point: 0 land, 1 water, 2 a mountain.
    pub fn ground_at(&self, x: f32, y: f32) -> u32 {
        match self.world.graph().terrain().ground_at(Vec2::new(x, y)) {
            Ground::Land => 0,
            Ground::Water => 1,
            Ground::Rock => 2,
        }
    }

    /// Every tree: x, y and the radius of its crown. They never change; the
    /// page leaves out those that roads and buildings have taken the place of.
    pub fn trees(&self) -> Vec<f32> {
        let trees = &self.world.graph().terrain().trees;
        trees
            .iter()
            .flat_map(|tree| [tree.pos.x, tree.pos.y, tree.size])
            .collect()
    }

    /// The stretches of road that are bridges over water. For each: the
    /// number of points, the width of the road in metres, then x, y for each
    /// point down the middle of it. A lane that eases across beside a road
    /// has a bridge of its own, as wide as its strip.
    pub fn bridges(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut bridges = Vec::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            let wet = graph.terrain().over_water(&road.centre);
            let surface = |from: f32, to: f32| road.surface_between(from, to);
            lay_bridges(&mut bridges, &road.centre, &wet, road.lanes(), surface);
            // A lane that eases across beside a road over water lies off
            // the deck of that road, and has one of its own.
            let strips = tapers::road_strips(graph, segment).into_iter();
            for strip in strips.filter(|strip| strip.eases_across()) {
                for points in over_water(graph.terrain(), &strip.points) {
                    bridges.extend([points.len() as f32, strip.width]);
                    bridges.extend(points.iter().flat_map(|point| [point.x, point.y]));
                }
            }
        }
        bridges
    }

    /// The lines painted on the roads, for each: the number of points, a
    /// kind, then x, y for each point. 0 for the line down the middle of a
    /// two-way road and 2 for a line between two lanes that go the same way,
    /// both of which stop short of junctions, and 1 for the line across the
    /// lanes where traffic waits to enter a junction. 3 for a solid line
    /// between two lanes that part or come together at a fork, from the
    /// fork to where their kerbs part, and between two lanes that lead
    /// different ways over the last stretch before a junction. A line
    /// between lanes goes on through a node where no ways cross.
    pub fn markings(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut markings = Vec::new();
        let mut line = |kind: f32, points: &[Vec2]| {
            markings.extend([points.len() as f32, kind]);
            markings.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for segment in graph.live_segments() {
            road_markings(&self.world, segment, &mut line);
        }
        for node in graph.live_nodes() {
            for (kind, painted) in forks::paint(graph, node) {
                line(kind, &painted.points);
            }
        }
        markings
    }

    /// The middle of every lane, between the junctions at its ends. For
    /// each: the number of points, then x, y for each point. The same until
    /// the roads change.
    pub fn lanes(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lanes = Vec::new();
        for segment in graph.live_segments() {
            for edge in graph.segment(segment).edges() {
                let lane = graph.edge(edge);
                let points = lane.path.stretch(lane.lane_start(), lane.lane_end());
                lanes.push(points.len() as f32);
                lanes.extend(points.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        lanes
    }

    /// The time that traffic is losing on each lane now, beyond driving it
    /// at its speed limit, in seconds: one value for each lane of `lanes()`,
    /// in the same order.
    pub fn lane_delays(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .flat_map(|segment| graph.segment(segment).edges())
            .map(|edge| self.world.delay(edge))
            .collect()
    }

    /// Vehicles on each lane now, including trips that turn off early.
    pub fn lane_usage(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut count = vec![0.0; graph.edge_count()];
        for route in self.world.entities().query::<&Route>().iter() {
            count[route.edge().0 as usize] += 1.0;
        }
        graph
            .live_segments()
            .flat_map(|id| graph.segment(id).edges())
            .map(|e| count[e.0 as usize])
            .collect()
    }

    pub fn building_effects(&self) -> Vec<f32> {
        self.town.building_effects(&self.world)
    }

    /// The junctions where drivers lose the most time now, worst first, at
    /// most `count` of them. For each: its x, y, its level and the time
    /// drivers lose there, in seconds a minute.
    pub fn worst_junctions(&self, count: usize) -> Vec<f32> {
        let graph = self.world.graph();
        self.world
            .worst_junctions(count)
            .into_iter()
            .flat_map(|(node, lost)| {
                let node = graph.node(node);
                [node.pos.x, node.pos.y, node.level as f32, lost]
            })
            .collect()
    }

    /// Goes up every time the roads change. `roads()` is the same until then.
    pub fn road_changes(&self) -> u32 {
        self.world.road_changes()
    }

    /// Simulated time since the start, s.
    pub fn time(&self) -> f32 {
        self.world.time()
    }

    pub fn vehicle_count(&self) -> usize {
        self.world.vehicle_count()
    }

    /// The same waiting vehicles as in junction demand, across the town.
    pub fn queued_vehicles(&self) -> usize {
        self.world
            .entities()
            .query::<(&Route, &Motion)>()
            .iter()
            .filter(|(route, motion)| motion.speed < 1.0 && route.next().is_some())
            .count()
    }

    /// Address in WASM memory of the frame: `floats_per_vehicle()` floats for
    /// each of `vehicle_count()` vehicles, giving the front bumper's position
    /// after the last step and after the one before. The address and the
    /// memory behind it can change on every call that takes `&mut self`.
    pub fn frame_ptr(&self) -> *const f32 {
        self.frame.as_ptr()
    }

    /// Sets the road curve mode: 0 = short turn (tight rounded corner +
    /// straight leg), 1 = wide curve (sweeping circular arc).
    pub fn set_road_curve_mode(&mut self, mode: u8) {
        self.road_curve_mode = mode.min(1);
    }

    pub fn road_curve_mode(&self) -> u8 {
        self.road_curve_mode
    }

    /// Works out what the road tool would do with the pointer at `x`, `y`,
    /// for the `preview_*` calls to report. `reach` is how close in metres
    /// the pointer must be to a junction or road to attach to it.
    pub fn road_preview(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        assist: bool,
        straight: bool,
        speed_limit: f32,
    ) {
        let options = self.road_options(reach, assist, straight);
        let pointer = Vec2::new(x, y);
        // Short-turn curve mode: when extending on the ground from a known
        // road heading, build a compact rounded turn + straight leg.
        if self.road_curve_mode == 0
            && !straight
            && self.road_level == 0
            && self.tool.start_level() == Some(0)
            && !self.road_flipped
            && let Some((from, heading)) = self.tool.active_start(self.world.graph(), options)
            && let Some(turn) =
                editor::short_turn(self.world.graph(), from, heading, pointer, options)
        {
            let about = if turn.angle_deg > 1.0 {
                format!("{:.0} m · {:.0}°", turn.length, turn.angle_deg)
            } else {
                format!("{:.0} m", turn.length)
            };
            self.show_pieces(turn.pieces, &about, speed_limit);
            return;
        }
        let graph = self.world.graph();
        match self.tool.preview(graph, pointer, options) {
            Preview::Start(anchor) => self.show(show_start(graph, anchor, pointer, options)),
            Preview::Road(plan) => {
                let shown = show(graph, &plan, self.road_lanes);
                self.show(shown);
                if plan.problem.is_none() {
                    let lanes = self.road_lanes;
                    self.show_room(|trial, shown| {
                        let (edit, built) = editor::build_with(trial, &plan, speed_limit, lanes);
                        if lanes == Lanes::one_way(1)
                            && plan.levels == [0, 0]
                            && !plan.slips.is_empty()
                        {
                            let roads = &edit.added_segments[built.pieces..];
                            shown.slip_path = slip_path(trial, &plan, roads);
                        }
                        edit
                    });
                }
            }
        }
    }

    /// Starts a road at the pointer, or builds the piece to it. Returns whether a piece was built. If it
    /// tried to build one and could not, the preview is the one for this
    /// click, so that its note says why: a finger taps with no preview
    /// first. The other calls that build roads do the same.
    pub fn road_click(
        &mut self,
        x: f32,
        y: f32,
        reach: f32,
        assist: bool,
        straight: bool,
        speed_limit: f32,
    ) -> bool {
        let options = self.road_options(reach, assist, straight);
        let was_drawing = self.tool.is_drawing();
        let pointer = Vec2::new(x, y);
        if self.road_curve_mode == 0
            && !straight
            && self.road_level == 0
            && self.tool.start_level() == Some(0)
            && !self.road_flipped
            && let Some((from, heading)) = self.tool.active_start(self.world.graph(), options)
            && let Some(turn) =
                editor::short_turn(self.world.graph(), from, heading, pointer, options)
        {
            let lanes = self.road_lanes;
            let built = self.changing_roads(self.tool.carries_on(), |sim| {
                let edit = sim.world.try_edit(|graph| {
                    let edit = editor::build_layout(graph, &turn.pieces, speed_limit, lanes);
                    (edit.clone(), edit)
                });
                edit.is_some_and(|e| !e.is_empty())
            });
            if built {
                if turn.end_anchor.is_free() {
                    self.tool.continue_from(
                        self.world.graph(),
                        turn.end_point,
                        turn.end_heading,
                        0,
                    );
                } else {
                    self.tool.stop();
                }
                self.end_flip();
                return true;
            }
            self.road_preview(x, y, reach, assist, straight, speed_limit);
            return false;
        }
        let built = self.changing_roads(self.tool.carries_on(), |sim| {
            sim.tool
                .click(&mut sim.world, Vec2::new(x, y), options, speed_limit)
        });
        // A road started on a raised end carries on at its level. A click
        // that built nothing leaves the level chosen for the next point.
        if (built || !was_drawing)
            && let Some(level) = self.tool.start_level()
        {
            self.road_level = level;
        }
        if was_drawing && !built {
            self.road_preview(x, y, reach, assist, straight, speed_limit);
        }
        self.end_flip();
        built
    }

    /// Whether a road has been started and not yet finished.
    pub fn road_drawing(&self) -> bool {
        self.tool.is_drawing()
    }

    /// Stops drawing the road. What was built of it stays.
    pub fn road_stop(&mut self) {
        self.tool.stop();
        self.end_flip();
        self.show(Shown::default());
    }

    /// The flip ends with the road: call after anything that may leave the
    /// road tool not drawing. The next road is drawn from its start.
    fn end_flip(&mut self) {
        if !self.tool.is_drawing() {
            self.road_flipped = false;
        }
    }

    /// Sets whether the road tool draws a one-way road from its end: its
    /// traffic then runs from the pointer to where the road was started.
    /// It does nothing for a two-way road. Goes off when the road is
    /// finished or stopped. Changes nothing once a piece of the road being
    /// drawn is built, so that a road never turns round half way.
    pub fn set_road_flipped(&mut self, flipped: bool) {
        if self.road_can_flip() {
            self.road_flipped = flipped;
        }
    }

    /// Whether `set_road_flipped` would change anything now.
    pub fn road_can_flip(&self) -> bool {
        !self.tool.carries_on()
    }

    /// Whether the road tool draws a one-way road from its end.
    pub fn road_flipped(&self) -> bool {
        self.road_flipped
    }

    /// The middle of the planned road as x, y pairs. Empty when not drawing.
    pub fn preview_line(&self) -> Vec<f32> {
        self.shown.line.clone()
    }

    /// x, y, kind for each mark: 0 an end in open ground, 1 an end on a
    /// junction, 2 an end on a road, 3 a crossing, 4 the place of a problem,
    /// 5 where the road goes over or under another.
    pub fn preview_marks(&self) -> Vec<f32> {
        self.shown.marks.clone()
    }

    /// The path cars take through a one-lane slip road on the ground,
    /// as x, y pairs. Empty when the full road and its links should show.
    pub fn preview_slip_path(&self) -> Vec<f32> {
        self.shown.slip_path.clone()
    }

    /// For each slip road end: point count, index of the end in
    /// `preview_marks`, unit direction x, y across the lane from the kerb,
    /// then x, y along the middle of the added lane. Without an added lane
    /// the bar points into the road. Before the first click only a bar shows.
    pub fn preview_slips(&self) -> Vec<f32> {
        self.shown.slips.clone()
    }

    /// x1, y1, x2, y2 of the line the road was straightened onto, or empty.
    pub fn preview_guide(&self) -> Vec<f32> {
        self.shown.guide.clone()
    }

    /// The stretches of the planned road over water, laid out as `bridges`.
    pub fn preview_bridges(&self) -> Vec<f32> {
        self.shown.bridges.clone()
    }

    /// Length and angles of the planned road, or why it cannot be built.
    pub fn preview_note(&self) -> String {
        self.shown.note.clone()
    }

    pub fn preview_buildable(&self) -> bool {
        self.shown.buildable
    }

    /// x1, y1, x2, y2 of each guide line that the end of the planned road
    /// sticks to, from the junction it carries on from.
    pub fn preview_guides(&self) -> Vec<f32> {
        self.shown.guides.clone()
    }

    /// Where the planned road splits from or joins a one-way road, the way
    /// from each lane in to each lane out there: for each, the number of
    /// points, 1 if it leads from or to the new road else 0, then x, y for
    /// each point.
    pub fn preview_links(&self) -> Vec<f32> {
        self.shown.links.clone()
    }

    /// The roads of the grid or parallel road previewed: for each, the
    /// number of points, then x, y for each point.
    pub fn preview_lines(&self) -> Vec<f32> {
        self.shown.lines.clone()
    }

    /// How wide each road of `preview_lines` is and whether it is one-way,
    /// laid out as `Shown::line_kinds`.
    pub fn preview_line_kinds(&self) -> Vec<f32> {
        self.shown.line_kinds.clone()
    }

    /// The buildings that the roads previewed move or pull down, laid out
    /// as `Shown::buildings`.
    pub fn preview_buildings(&self) -> Vec<f32> {
        self.shown.buildings.clone()
    }

    /// Works out the grid of blocks about `block` metres across dragged from
    /// `x0`, `y0` to the pointer, for the `preview_*` calls to report.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_preview(
        &mut self,
        x0: f32,
        y0: f32,
        x: f32,
        y: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) {
        let options = options(reach, assist, false, self.road_lanes);
        let (from, to) = (Vec2::new(x0, y0), Vec2::new(x, y));
        let grid = editor::grid(self.world.graph(), from, to, block, options);
        let (across, down) = grid.blocks;
        let size = match grid.size {
            (along, wide) if (along - wide).abs() < 0.5 => format!("{along:.0} m"),
            (along, wide) => format!("{along:.0} × {wide:.0} m"),
        };
        let about = format!("{across} × {down} blocks of {size}");
        self.show_pieces(grid.pieces, &about, speed_limit);
    }

    /// Builds the grid that `grid_preview` shows, as one change. Returns
    /// whether it was built.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_build(
        &mut self,
        x0: f32,
        y0: f32,
        x: f32,
        y: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) -> bool {
        let options = options(reach, assist, false, self.road_lanes);
        let (from, to) = (Vec2::new(x0, y0), Vec2::new(x, y));
        let grid = editor::grid(self.world.graph(), from, to, block, options);
        let built = self.build_pieces(&grid.pieces, speed_limit);
        if !built {
            self.grid_preview(x0, y0, x, y, block, reach, assist, speed_limit);
        }
        built
    }

    /// Previews a 3-click grid from baseline `(x0, y0) -> (x1, y1)` expanded
    /// toward `(x2, y2)` with block spacing `block`. With a one-way road
    /// chosen, the streets inside are one-way and the roads round the edge
    /// two-way.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_axis_preview(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) {
        let options = options(reach, assist, false, self.road_lanes);
        let grid = editor::grid_from_axis(
            self.world.graph(),
            Vec2::new(x0, y0),
            Vec2::new(x1, y1),
            Vec2::new(x2, y2),
            block,
            options,
        );
        let (across, _) = grid.blocks;
        let about = format!(
            "{across} block{} · {:.0} m",
            if across == 1 { "" } else { "s" },
            grid.size.1
        );
        self.show_pieces_with_lanes(grid.pieces, grid.piece_lanes, &about, speed_limit);
    }

    /// Builds the 3-click grid previewed by `grid_axis_preview`.
    #[allow(clippy::too_many_arguments)]
    pub fn grid_axis_build(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        block: f32,
        reach: f32,
        assist: bool,
        speed_limit: f32,
    ) -> bool {
        let options = options(reach, assist, false, self.road_lanes);
        let grid = editor::grid_from_axis(
            self.world.graph(),
            Vec2::new(x0, y0),
            Vec2::new(x1, y1),
            Vec2::new(x2, y2),
            block,
            options,
        );
        let styled: Vec<(Bezier, Lanes)> = grid.pieces.into_iter().zip(grid.piece_lanes).collect();
        let built = self.build_pieces_with_lanes(&styled, speed_limit);
        if !built {
            self.grid_axis_preview(x0, y0, x1, y1, x2, y2, block, reach, assist, speed_limit);
        }
        built
    }

    /// Works out the road `spacing` metres from the road nearest the
    /// pointer, on the side the pointer is on.
    pub fn parallel_preview(&mut self, x: f32, y: f32, spacing: f32, speed_limit: f32) {
        match editor::parallel(self.world.graph(), Vec2::new(x, y), spacing) {
            Some(parallel) => {
                let about = format!("{spacing:.0} m apart");
                self.show_pieces(parallel.pieces, &about, speed_limit)
            }
            None => self.show(Shown::default()),
        }
    }

    /// Builds the road that `parallel_preview` shows. Returns whether it was
    /// built.
    pub fn parallel_build(&mut self, x: f32, y: f32, spacing: f32, speed_limit: f32) -> bool {
        let built = match editor::parallel(self.world.graph(), Vec2::new(x, y), spacing) {
            Some(parallel) => self.build_pieces(&parallel.pieces, speed_limit),
            None => false,
        };
        if !built {
            self.parallel_preview(x, y, spacing, speed_limit);
        }
        built
    }

    fn show(&mut self, shown: Shown) {
        self.shown = shown;
        self.laid = None;
    }

    /// Shows the roads that `pieces` would make. Works them out again only
    /// when the pieces, the roads, the buildings, the kind of road or the
    /// budget have changed: a grid or a parallel road stays the same over
    /// many moves of the pointer.
    fn show_pieces(&mut self, pieces: Vec<Bezier>, about: &str, speed_limit: f32) {
        let piece_lanes = vec![self.road_lanes; pieces.len()];
        self.show_pieces_with_lanes(pieces, piece_lanes, about, speed_limit);
    }

    fn show_pieces_with_lanes(
        &mut self,
        pieces: Vec<Bezier>,
        piece_lanes: Vec<Lanes>,
        about: &str,
        speed_limit: f32,
    ) {
        let laid = Laid {
            pieces,
            piece_lanes,
            roads: self.world.road_changes(),
            buildings: self.town.building_changes(),
            speed_limit,
            budget: *self.world.budget(),
        };
        if self.laid.as_ref() == Some(&laid) {
            return;
        }
        let styled: Vec<(Bezier, Lanes)> = laid
            .pieces
            .iter()
            .copied()
            .zip(laid.piece_lanes.iter().copied())
            .collect();
        let graph = self.world.graph();
        let layout = editor::plan_layout_with_lanes(graph, &styled);
        self.shown = show_layout_with_lanes(graph, &layout, about, &laid.piece_lanes);
        if self.shown.buildable {
            self.show_room(|trial, _| editor::build_layout_with_lanes(trial, &styled, speed_limit));
        }
        self.laid = Some(laid);
    }

    /// Adds to what is shown the buildings that the roads `build` builds
    /// would move back or pull down, as the preview of an upgrade shows
    /// them, and says how many in the note. Adds what the roads cost too.
    fn show_room(&mut self, build: impl FnOnce(&mut Graph, &mut Shown) -> Edit) {
        let mut trial = self.world.graph().clone();
        let edit = build(&mut trial, &mut self.shown);
        let room = self.town.make_room(&trial, &edit);
        self.shown.buildings = footprints(&self.town, &room);
        for said in room.said() {
            self.shown.note += &format!(" · {said}");
        }
        self.price(sim::budget::cost(&trial, &edit));
    }

    fn build_pieces(&mut self, pieces: &[Bezier], speed_limit: f32) -> bool {
        let lanes = self.road_lanes;
        let styled: Vec<(Bezier, Lanes)> = pieces.iter().map(|&p| (p, lanes)).collect();
        self.build_pieces_with_lanes(&styled, speed_limit)
    }

    fn build_pieces_with_lanes(&mut self, pieces: &[(Bezier, Lanes)], speed_limit: f32) -> bool {
        self.building(|sim| {
            let edit = sim.world.try_edit(|graph| {
                let edit = editor::build_layout_with_lanes(graph, pieces, speed_limit);
                (edit.clone(), edit)
            });
            // Not built if the budget does not cover it.
            edit.is_some_and(|edit| !edit.is_empty())
        })
    }

    /// Makes a change to the roads with a tool other than the road tool.
    /// `build` returns whether it built anything. If it did, a road being
    /// drawn is stopped, as its start may be gone; if not, as when the
    /// budget does not cover the change, the road tool is left as it was.
    pub(crate) fn building(&mut self, build: impl FnOnce(&mut Self) -> bool) -> bool {
        let built = self.changing_roads(false, build);
        if built {
            self.tool.stop();
            self.end_flip();
        }
        built
    }

    /// The piece of road within `reach` metres of a point, or -1.
    pub fn road_at(&self, x: f32, y: f32, reach: f32) -> i32 {
        editor::segment_at(self.world.graph(), Vec2::new(x, y), reach)
            .map_or(-1, |segment| segment.0 as i32)
    }

    /// The roads built not long ago, for a label on each: x and y of the
    /// middle of the road, and how much of the time it is labelled for is
    /// left, from 1 to 0. `new_road_notes` then says what is on each label.
    pub fn new_roads(&mut self) -> Vec<f32> {
        let graph = self.world.graph();
        let roads = self.town.new_roads(graph, self.world.tick());
        self.new_road_notes = roads.iter().map(|road| road.said()).collect();
        (roads.iter())
            .flat_map(|road| {
                let middle = graph
                    .segment(road.roads[road.roads.len() / 2])
                    .centre
                    .middle();
                [middle.x, middle.y, road.left]
            })
            .collect()
    }

    /// What drivers made of each road that `new_roads` last gave, in the
    /// same order.
    pub fn new_road_notes(&self) -> Vec<String> {
        self.new_road_notes.clone()
    }

    /// How wide one piece of road is, kerb to kerb, m.
    pub fn road_width(&self, road: u32) -> f32 {
        self.world.graph().segment(SegmentId(road)).lanes().width()
    }

    /// The middle of one piece of road as x, y pairs.
    pub fn road_line(&self, road: u32) -> Vec<f32> {
        let centre = &self.world.graph().segment(SegmentId(road)).centre;
        centre
            .points()
            .iter()
            .flat_map(|point| [point.x, point.y])
            .collect()
    }

    /// Removes one piece of road, with the vehicles on it. The crew gets
    /// some of its metres back.
    pub fn demolish(&mut self, road: u32) {
        if self.world.graph().segment_is_live(SegmentId(road)) {
            // Taking road away gives metres back, so nothing can refuse it.
            self.changing_roads(false, |sim| {
                sim.world
                    .edit(|graph| (editor::demolish(graph, SegmentId(road)), ()))
            });
        }
    }

    /// Takes back the latest change to the roads, the buildings or a
    /// junction. Returns whether there was anything to take back.
    pub fn undo(&mut self) -> bool {
        let Some(change) = self.done.pop() else {
            return false;
        };
        if !self.make(&change, false) {
            self.done.push(change);
            return false;
        }
        self.undone.push(change);
        true
    }

    /// Makes the change that was last taken back again.
    pub fn redo(&mut self) -> bool {
        let Some(change) = self.undone.pop() else {
            return false;
        };
        if !self.make(&change, true) {
            self.undone.push(change);
            return false;
        }
        self.done.push(change);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Where a building of `model` would go if the pointer were clicked at a
    /// point: x and y of its middle, the direction it faces, its width and
    /// depth, and 1 if it can be built there or 0 if not. Empty if no road
    /// is near enough to put it beside. `build_note` says what is wrong.
    pub fn build_preview(&mut self, x: f32, y: f32, model: usize) -> Vec<f32> {
        let Some(site) = self.site(x, y, model) else {
            self.build_note = "Put it beside a road.".to_string();
            return Vec::new();
        };
        let problem = self.town.problem(self.world.graph(), &site);
        self.show_site(site, problem)
    }

    pub fn move_preview(&mut self, id: &str, x: f32, y: f32) -> Vec<f32> {
        let plan = id.parse().ok().and_then(Entity::from_bits).and_then(|id| {
            self.town
                .relocation(self.world.graph(), id, Vec2::new(x, y))
        });
        let Some((site, problem)) = plan else {
            self.build_note = "Choose a spot beside a road.".to_string();
            return Vec::new();
        };
        self.show_site(site, problem)
    }

    pub fn move_building(&mut self, id: &str, x: f32, y: f32) -> bool {
        let Some(id) = id.parse().ok().and_then(Entity::from_bits) else {
            return false;
        };
        self.town.relocate(self.world.graph(), id, Vec2::new(x, y)) && self.build_end()
    }

    fn show_site(&mut self, site: Site, problem: Option<town::NoSite>) -> Vec<f32> {
        self.build_note = problem.map_or(String::new(), |problem| problem.to_string());
        let size = site.size;
        vec![
            site.pos.x,
            site.pos.y,
            angle(site.facing),
            size.x,
            size.y,
            problem.is_none() as u32 as f32,
        ]
    }

    /// Why the building last previewed cannot be built. Empty if it can.
    pub fn build_note(&self) -> String {
        self.build_note.clone()
    }

    /// Puts up a building of `model` beside the road nearest a point, if it
    /// can stand there. Part of one stroke until `build_end`. Returns
    /// whether it was built.
    pub fn build_place(&mut self, x: f32, y: f32, model: usize) -> bool {
        let Some(site) = self.site(x, y, model) else {
            return false;
        };
        self.town.place(self.world.graph(), site).is_ok()
    }

    /// Ends the stroke of building. Returns whether anything was built.
    pub fn build_end(&mut self) -> bool {
        let changed = self.town.end_stroke();
        if changed {
            self.record(Change::Buildings);
        }
        changed
    }

    /// The building at a point, laid out as `build_preview` with the number
    /// of its model last. Empty if there is none.
    pub fn building_at(&self, x: f32, y: f32) -> Vec<f32> {
        let building = self.town.building_at(Vec2::new(x, y));
        let found = building.and_then(|id| self.town.entities().get::<&Building>(id).ok());
        found.map_or(Vec::new(), |building| {
            let size = building.size;
            vec![
                building.pos.x,
                building.pos.y,
                angle(building.facing),
                size.x,
                size.y,
                building.model.index() as f32,
            ]
        })
    }

    /// Pulls down the building at a point. Those who live in it leave town.
    /// Returns whether there was one.
    pub fn demolish_building(&mut self, x: f32, y: f32) -> bool {
        let building = self.town.building_at(Vec2::new(x, y));
        let (graph, tick) = (self.world.graph(), self.world.tick());
        building.is_some_and(|building| self.town.remove(graph, building, tick)) && self.build_end()
    }

    fn site(&self, x: f32, y: f32, model: usize) -> Option<Site> {
        self.town
            .site_near(self.world.graph(), Vec2::new(x, y), model_number(model)?)
    }

    /// Goes up every time a building goes up, comes down or turns to face
    /// another road. `buildings()` is the same until then.
    pub fn building_changes(&self) -> u32 {
        self.town.building_changes()
    }

    /// How many homes the town has put up by itself, then x and y of the
    /// middle of the last one.
    pub fn homes_grown(&self) -> Vec<f32> {
        let (count, at) = self.town.homes_grown();
        vec![count as f32, at.x, at.y]
    }

    /// Every building: x and y of its middle, the direction it faces in
    /// radians clockwise from the x axis, the number of its model, and its
    /// actual width and depth in metres (which adapt for terrain extractors).
    pub fn buildings(&self) -> Vec<f32> {
        let mut buildings = self.town.entities().query::<&Building>();
        buildings
            .iter()
            .flat_map(|building| {
                [
                    building.pos.x,
                    building.pos.y,
                    angle(building.facing),
                    building.model.index() as f32,
                    building.size.x,
                    building.size.y,
                ]
            })
            .collect()
    }

    /// How happy the people who live in each building are on average, from
    /// 0 to 1, in the order of `buildings()`. -1 where nobody lives.
    pub fn building_moods(&self) -> Vec<f32> {
        let mut moods: HashMap<Entity, (f32, u32)> = HashMap::new();
        for person in self.town.entities().query::<&Person>().iter() {
            let home = moods.entry(person.home).or_default();
            home.0 += self.town.mood(person, &self.world);
            home.1 += 1;
        }
        let mut buildings = self.town.entities().query::<(Entity, &Building)>();
        buildings
            .iter()
            .map(|(id, _)| {
                moods
                    .get(&id)
                    .map_or(-1.0, |&(sum, count)| sum / count as f32)
            })
            .collect()
    }

    /// The places of work that have closed, as nobody came to work there,
    /// by their place in the order of `buildings()`.
    pub fn closed_buildings(&self) -> Vec<u32> {
        let mut buildings = self.town.entities().query::<&Building>();
        (buildings.iter().enumerate())
            .filter(|(_, building)| building.closed())
            .map(|(at, _)| at as u32)
            .collect()
    }

    /// The day and the time of day, as on a clock that moves ten minutes at
    /// a time: the day is short, and single minutes would only flicker.
    pub fn clock(&self) -> String {
        let summary = self.town.summary(&self.world);
        let ten_minutes = town::DAY / 144.0;
        let shown = (summary.clock / ten_minutes).floor() * ten_minutes;
        format!("Day {}, {}", summary.day, town::time(shown))
    }

    /// The town in a line: how many live and work there, how happy they are,
    /// and whether it is growing.
    pub fn town_status(&self) -> String {
        let summary = self.town.summary(&self.world);
        let happy = summary.happiness.map_or(String::new(), |happiness| {
            format!(" · {:.0}% happy", happiness * 100.0)
        });
        let mut moves = String::new();
        if summary.moved_out > 0 {
            moves += &format!(" · {} moved out, bored, in the last day", summary.moved_out);
        }
        if summary.changed_job > 0 {
            moves += &format!(
                " · {} changed job for a quicker drive in the last day",
                summary.changed_job
            );
        }
        format!(
            "{} people · {} of {} jobs filled{happy}{moves} · {}",
            summary.people, summary.workers, summary.jobs, summary.growth
        )
    }

    /// How fast people move to town and why, as a short sum. Empty while
    /// the town is not growing.
    pub fn growth_sum(&self) -> String {
        match self.town.growth() {
            Growth::Growing(rate) => rate.to_string(),
            _ => String::new(),
        }
    }

    /// Picks what the inspector looks at: the car within `reach` metres of a
    /// point, or the building there. Returns whether there was anything to
    /// pick.
    pub fn pick(&mut self, x: f32, y: f32, reach: f32) -> bool {
        let point = Vec2::new(x, y);
        let picked_vehicle = {
            let mut vehicles = self.world.entities().query::<(Entity, &Route, &Motion)>();
            vehicles
                .iter()
                .map(|(id, route, motion)| {
                    let (front, facing) = self.world.place(route, motion);
                    let len = motion.length();
                    let middle = front - facing * len / 2.0;
                    (id, middle.distance(point), len)
                })
                .filter(|&(_, apart, len)| apart <= reach.max(len / 2.0))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(vehicle, ..)| vehicle)
        };
        self.selected = picked_vehicle
            .and_then(|vehicle| {
                self.town.driver(vehicle).map(Selected::Person).or_else(|| {
                    self.town
                        .freight_note(vehicle)
                        .map(|_| Selected::Freight(vehicle))
                })
            })
            .or_else(|| self.town.building_at(point).map(Selected::Building))
            .or_else(|| {
                self.world
                    .graph()
                    .nearest_segment(point, reach)
                    .map(|(s, _)| Selected::Road(s))
            });
        self.selected.is_some()
    }

    pub fn pick_building(&mut self, x: f32, y: f32) -> bool {
        self.selected = self
            .town
            .building_at(Vec2::new(x, y))
            .map(Selected::Building);
        self.selected.is_some()
    }

    /// Picks a person, or a building, by the id that `inspect_building`
    /// gave it. Returns whether it is still there.
    pub fn pick_by_id(&mut self, id: &str) -> bool {
        let entities = self.town.entities();
        let picked = id.parse().ok().and_then(Entity::from_bits).and_then(|id| {
            if entities.get::<&Person>(id).is_ok() {
                Some(Selected::Person(id))
            } else {
                entities
                    .get::<&Building>(id)
                    .ok()
                    .map(|_| Selected::Building(id))
            }
        });
        if picked.is_some() {
            self.selected = picked;
        }
        picked.is_some()
    }

    /// What the building panel shows of the building picked, as JSON: see
    /// `sim::town::Report`. Empty when no building is picked.
    pub fn inspect_building(&self) -> String {
        let Some(Selected::Building(building)) = self.selected else {
            return String::new();
        };
        (self.town.report(&self.world, building))
            .and_then(|report| serde_json::to_string(&report).ok())
            .unwrap_or_default()
    }

    /// Stops inspecting.
    pub fn deselect(&mut self) {
        self.selected = None;
    }

    /// What there is to say about what was picked, a line for each thing.
    /// Empty when nothing is picked or it is no longer there.
    pub fn inspect(&self) -> String {
        match self.selected {
            Some(Selected::Person(person)) => self.town.describe(&self.world, person),
            Some(Selected::Building(building)) => {
                self.town.describe_building(&self.world, building)
            }
            Some(Selected::Road(road)) => self.town.describe_road(&self.world, road),
            Some(Selected::Freight(vehicle)) => self.town.freight_note(vehicle),
            None => None,
        }
        .unwrap_or_default()
    }

    /// Places to mark for the person picked, as x, y, kind: 0 where they
    /// are, 1 their home, 2 their work, 3 where they are driving to.
    pub fn inspect_marks(&self) -> Vec<f32> {
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        let Some(places) = self.town.whereabouts(&self.world, person) else {
            return Vec::new();
        };
        let going_to = places.driving.map(|(to, _)| to);
        let mut marks = Vec::new();
        marks.extend(mark(places.home, MARK_HOME));
        if let Some(work) = places.work {
            marks.extend(mark(work, MARK_WORK));
        }
        if let Some(to) = going_to.filter(|&to| to != places.home && Some(to) != places.work) {
            marks.extend(mark(to, MARK_GOING_TO));
        }
        marks.extend(mark(places.now, MARK_HERE));
        marks
    }

    /// The selected road or the way ahead of a driver, as x, y pairs.
    pub fn inspect_route(&self) -> Vec<f32> {
        if let Some(Selected::Road(road)) = self.selected
            && self.world.graph().segment_is_live(road)
        {
            return self.road_line(road.0);
        }
        let Some(Selected::Person(person)) = self.selected else {
            return Vec::new();
        };
        self.town
            .whereabouts(&self.world, person)
            .and_then(|places| places.driving)
            .and_then(|(_, vehicle)| self.world.route_ahead(vehicle))
            .map_or_else(Vec::new, |line| {
                line.iter().flat_map(|point| [point.x, point.y]).collect()
            })
    }

    fn write_frame(&mut self) {
        let graph = self.world.graph();
        self.frame.clear();
        let mut vehicles = self.world.entities().query::<(Entity, &Route, &Motion)>();
        for (id, route, motion) in vehicles.iter() {
            let slot = id.id() as usize;
            if self.last_position.len() <= slot {
                self.last_position.resize(slot + 1, None);
            }
            let edge = route.edge();
            let (now, facing) = self.world.place(route, motion);
            // A vehicle that has just appeared has nowhere to move from.
            let last = match self.last_position[slot] {
                Some((vehicle, position)) if vehicle == id => position,
                _ => now,
            };
            let pace = motion.speed / graph.edge(edge).speed_limit;
            let heading = facing.y.atan2(facing.x);
            let height = graph.lane_height(edge, motion.pos);
            self.frame.extend([
                now.x,
                now.y,
                last.x,
                last.y,
                heading,
                pace,
                id.id() as f32,
                height,
                motion.class.code(),
            ]);
            self.last_position[slot] = Some((id, now));
        }
    }
}

/// The game's milestones, how slow its drives are, and the one-way streets and
/// the congestion overlay that go with them.
#[wasm_bindgen]
impl Sim {
    /// Whether something can be built yet at the current city level.
    fn is_unlocked(&self, unlock: Unlock) -> bool {
        progress::is_unlocked(unlock, self.town.level())
    }

    /// Whether a road in town with `lanes` can be built yet at the current
    /// city level.
    fn lanes_unlocked(&self, lanes: Lanes) -> bool {
        Unlock::road(lanes, Area::Town).is_none_or(|unlock| self.is_unlocked(unlock))
    }

    /// Sets how many lanes the roads that the road tool builds have each
    /// way. Zero `backward` makes them one-way.
    /// Roads the town has not yet unlocked are built as streets instead.
    pub fn set_road_lanes(&mut self, forward: u8, backward: u8) {
        let lanes = Lanes {
            forward,
            backward,
            added: 0,
        };
        self.road_lanes = if self.lanes_unlocked(lanes) {
            lanes
        } else {
            Lanes::default()
        };
    }

    /// Sets whether a slip road that the road tool builds gets a lane
    /// beside it, on the road it leaves or joins. Without one it leaves
    /// straight from the kerb lane, or joins straight into it.
    pub fn set_slip_lane(&mut self, on: bool) {
        self.slip_lane = on;
    }

    /// Sets whether the road tool holds a radius. While it does, a road
    /// that has a direction to leave in is the arc of that radius, and the
    /// pointer picks only the side and how far round. Turned on while the
    /// preview is a road that bends, it holds the radius of that road. At
    /// any other time it holds the radius held last, or 30 m the first
    /// time. It stays on from one road to the next until it is turned off.
    /// `previewing` is whether the player has the preview in front of
    /// them: the last one worked out is left over once the pointer is off
    /// the map.
    pub fn set_road_hold(&mut self, on: bool, previewing: bool) {
        if on
            && previewing
            && !self.road_held
            && let Some(radius) = self.shown.bend
        {
            self.road_hold = radius.clamp(editor::MIN_RADIUS, editor::MOST_HOLD);
        }
        self.road_held = on;
    }

    /// The radius that the road tool holds, m, or 0 while it holds none.
    pub fn road_hold(&self) -> f32 {
        if self.road_held { self.road_hold } else { 0.0 }
    }

    /// Makes the radius held one step larger if `up`, else one step
    /// smaller (see `editor::hold_step`). Does nothing while none is held.
    pub fn step_road_hold(&mut self, up: bool) {
        if self.road_held {
            self.road_hold = editor::hold_step(self.road_hold, up);
        }
    }

    /// The number of people at which a road in town with `forward` and
    /// `backward` lanes unlocks, or 0 if it can be built from the start.
    pub fn road_unlocks_at(&self, forward: u8, backward: u8) -> u32 {
        let lanes = Lanes {
            forward,
            backward,
            added: 0,
        };
        road_unlocks_at(lanes, Area::Town)
    }

    /// The number of people at which a kind of road unlocks, by its number
    /// in `road_type_name`, or 0 if it can be built from the start.
    pub fn road_type_unlocks_at(&self, road: usize) -> u32 {
        ROADS
            .get(road)
            .map_or(0, |road| road_unlocks_at(road.lanes, road.area))
    }

    /// Building models are governed by the player's deck, not a population gate.
    pub fn model_unlocks_at(&self, _model: usize) -> u32 {
        0
    }

    /// Summary progress vector kept compatible with the page glance.
    pub fn progress(&self) -> Vec<f32> {
        let mut numbers = self.glance();
        numbers.insert(3, self.town.traffic_flow(&self.world));
        numbers
    }

    /// The glance does not need the lane survey the mission card already ran.
    pub fn glance(&self) -> Vec<f32> {
        let summary = self.town.summary(&self.world);
        let level = self.town.level();
        let next = if level >= progress::last_unlock_level() {
            0.0
        } else {
            (level + 1) as f32
        };
        vec![
            summary.people as f32,
            level as f32,
            next,
            summary.commute.unwrap_or(-1.0),
            summary.drive_time.unwrap_or(-1.0),
            summary.happiness.unwrap_or(-1.0),
            f32::from(u8::from(matches!(summary.growth, Growth::Growing(_)))),
        ]
    }

    /// Unlocks every road tool, disables the finite deck and opens all map tiles.
    pub fn unlock_everything(&mut self) {
        self.town.unlock_everything();
        self.world.terrain_mut().tiles.unlock_all();
    }

    /// What the next city level unlocks, by name.
    pub fn next_unlocks(&self) -> Vec<String> {
        let spec = progress::level_spec(self.town.level() + 1);
        spec.unlocks
            .iter()
            .map(|unlock| unlock.name().to_string())
            .collect()
    }

    /// Current 1-based City Level.
    pub fn city_level(&self) -> u32 {
        self.town.level()
    }

    /// Remaining unplaced building counts in `Model::ALL` order.
    pub fn deck_counts(&self) -> Vec<u32> {
        self.town.deck().to_vec()
    }

    /// Whether the finite building deck is active.
    pub fn deck_enabled(&self) -> bool {
        self.town.deck_enabled()
    }

    /// Enables or disables the finite building deck.
    pub fn set_deck_enabled(&mut self, enabled: bool) {
        self.town.set_deck_enabled(enabled);
    }

    pub fn delivery_count(&self) -> u32 {
        self.town.deliveries()
    }

    pub fn first_resident(&self) -> String {
        self.town
            .entities()
            .query::<(Entity, &Person)>()
            .iter()
            .min_by_key(|(id, _)| *id)
            .map_or_else(String::new, |(id, p)| {
                format!("{}|{}", id.to_bits().get(), p.name())
            })
    }

    pub fn commute_change(&self) -> String {
        self.town.comparison().map_or_else(String::new, |(n, old, new, faster)| {
            format!("Since the road edit · {n} repeat commuters · {old:.1} s → {new:.1} s · {faster} faster")
        })
    }

    /// Live Mission Card numbers:
    /// `[level, all_placed, unplaced_count, placed_count, all_new_active,
    ///   has_inactive, inactive_x, inactive_y, target_flow, traffic_flow,
    ///   target_satisfaction, satisfaction, hold_progress, completed, total, measured]`.
    pub fn mission_numbers(&self) -> Vec<f32> {
        let status = self.town.mission_status(&self.world);
        mission_numbers(&status)
    }

    /// The UI reads one survey so the totals, reasons and pins agree.
    pub fn mission_card(&self) -> String {
        let status = self.town.mission_status(&self.world);
        let waiting: Vec<_> = status
            .waiting
            .iter()
            .map(|(why, count, at)| (why, count, at.x, at.y))
            .collect();
        serde_json::json!({
            "numbers": mission_numbers(&status),
            "badge": status.next_badge,
            "challenge": status.challenge,
            "waiting": waiting,
            "penalties": mission_penalties(&status),
        })
        .to_string()
    }

    /// Badge name shown in the top-right corner of the Mission Card.
    pub fn mission_badge(&self) -> String {
        progress::next_badge(self.town.level()).to_string()
    }

    /// Itemized satisfaction penalties, worst first: 5 floats each
    /// `[code, impact, has_focus, focus_x, focus_y]`.
    pub fn mission_penalties(&self) -> Vec<f32> {
        let status = self.town.mission_status(&self.world);
        mission_penalties(&status)
    }

    /// Consumes the latest level-up notice, if any:
    /// `[new_level, money_awarded, tile_tokens, buildings_added]`.
    pub fn take_level_up(&mut self) -> Vec<f32> {
        self.town.take_level_up().map_or_else(Vec::new, |lu| {
            vec![
                lu.new_level as f32,
                lu.money_awarded as f32,
                lu.tile_tokens as f32,
                lu.buildings_added as f32,
            ]
        })
    }

    /// Building batch awarded on reaching `level`: `[model_index, count, ...]`.
    pub fn level_building_batch(level: u32) -> Vec<u32> {
        sim::progress::level_spec(level)
            .buildings
            .iter()
            .flat_map(|&(model, count)| [model.index() as u32, count])
            .collect()
    }

    /// What `level` asks and pays: `[target_flow, target_satisfaction,
    /// money_reward, tile_tokens]`.
    pub fn level_numbers(level: u32) -> Vec<f32> {
        let spec = sim::progress::level_spec(level);
        vec![
            spec.target_flow,
            spec.target_satisfaction,
            spec.money_reward as f32,
            spec.tile_tokens as f32,
        ]
    }

    /// Names of road/feature unlocks granted on reaching `level`.
    pub fn level_unlock_labels(level: u32) -> Vec<String> {
        sim::progress::level_spec(level)
            .unlocks
            .iter()
            .map(|unlock| unlock.name().to_string())
            .collect()
    }

    /// Map tile grid info: `[enabled, origin_x, origin_y, size, radius, tokens]`.
    pub fn tile_info(&self) -> Vec<f32> {
        let t = &self.world.graph().terrain().tiles;
        vec![
            f32::from(u8::from(t.enabled)),
            t.origin.x,
            t.origin.y,
            t.size,
            t.radius as f32,
            t.tokens as f32,
        ]
    }

    /// Coordinates `[tx, ty, ...]` of all unlocked map tiles.
    pub fn unlocked_tiles(&self) -> Vec<i32> {
        self.world
            .graph()
            .terrain()
            .tiles
            .unlocked
            .iter()
            .flat_map(|&(tx, ty)| [tx, ty])
            .collect()
    }

    /// Coordinates `[tx, ty, ...]` of all locked adjacent tiles that can be unlocked.
    pub fn unlockable_tiles(&self) -> Vec<i32> {
        self.world
            .graph()
            .terrain()
            .tiles
            .unlockable()
            .into_iter()
            .flat_map(|(tx, ty)| [tx, ty])
            .collect()
    }

    /// Spends one tile unlock token to unlock adjacent tile `(tx, ty)`.
    pub fn unlock_tile(&mut self, tx: i32, ty: i32) -> bool {
        self.world.terrain_mut().tiles.unlock(tx, ty)
    }

    /// Clears all live traffic from the road network cleanly.
    pub fn clear_traffic(&mut self) {
        self.town.clear_traffic(&mut self.world);
        self.last_position.clear();
        self.write_frame();
    }

    /// Where each vehicle is that a stroke of the Clear brush, `radius`
    /// metres round, along `stroke` would take off the road: x, y pairs.
    /// `stroke` is x, y pairs; one pair is a dab.
    pub fn clear_brush_preview(&self, stroke: &[f32], radius: f32) -> Vec<f32> {
        let under = self.world.traffic_under(&points(stroke), radius);
        under.iter().flat_map(|point| [point.x, point.y]).collect()
    }

    /// Takes the vehicles that `clear_brush_preview` shows off the road,
    /// and puts their drivers where they were going. Returns how many went.
    pub fn clear_brush(&mut self, stroke: &[f32], radius: f32) -> u32 {
        let cleared = self
            .town
            .clear_traffic_under(&mut self.world, &points(stroke), radius);
        if cleared > 0 {
            self.write_frame();
        }
        cleared as u32
    }

    /// Live supply-chain connections `[from_x, from_y, to_x, to_y, health, ...]`.
    pub fn supply_links(&self) -> Vec<f32> {
        self.town
            .supply_links(&self.world)
            .into_iter()
            .flat_map(|(from, to, health)| [from.x, from.y, to.x, to.y, health])
            .collect()
    }

    /// Preview for the add lane tool: a lane by the kerb of a road from
    /// the first click at `(from_x, from_y)` to the pointer at `(x, y)`.
    /// Before the first click, pass the pointer as both: the plan then
    /// has no stretch, only the place where the lane would start, and the
    /// note is empty. Returns empty if no road is in reach or it has as
    /// many lanes that way as a road can; otherwise `[buildable, cost,
    /// anchor_x, anchor_y, outward_x, outward_y, strip_count, sx0, sy0,
    /// ...]`, with the anchor on the kerb nearest the pointer and the strip
    /// along the middle of the new lane.
    pub fn add_lane_preview(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
    ) -> Vec<f32> {
        let Some(plan) = self.add_lane(from_x, from_y, x, y, reach) else {
            self.show(Shown::default());
            return Vec::new();
        };
        let marks = plan
            .upgrade
            .problem
            .and_then(|p| p.at())
            .map_or_else(Vec::new, |at| mark(at, MARK_PROBLEM).to_vec());
        let buildings = footprints(&self.town, &plan.upgrade.room);
        let buildable = plan.buildable();
        self.show(Shown {
            marks,
            buildings,
            note: match (buildable, plan.upgrade.problem) {
                (true, _) => format!(
                    "{} · {}",
                    if plan.extends {
                        "Extend lane"
                    } else {
                        "Add lane"
                    },
                    upgrade::label(plan.upgrade.lanes)
                ),
                (false, Some(problem)) => problem.to_string(),
                (false, None) => String::new(),
            },
            buildable,
            ..Shown::default()
        });
        if self.shown.buildable {
            self.price(plan.upgrade.cost);
        }
        let price = self.world.budget().price(plan.upgrade.cost);
        let mut out = vec![
            f32::from(u8::from(self.shown.buildable)),
            price as f32,
            plan.anchor.x,
            plan.anchor.y,
            plan.outward.x,
            plan.outward.y,
            plan.strip.len() as f32,
        ];
        out.extend(plan.strip.iter().flat_map(|p| [p.x, p.y]));
        out
    }

    /// Adds the lane that `add_lane_preview` shows for the same points.
    /// Returns what it did, a lane added or one made longer; if nothing,
    /// the preview is shown again.
    pub fn add_lane_build(
        &mut self,
        from_x: f32,
        from_y: f32,
        x: f32,
        y: f32,
        reach: f32,
    ) -> Option<String> {
        let plan = self.add_lane(from_x, from_y, x, y, reach)?;
        if !self.building(|sim| upgrade::build_add_lane(&mut sim.world, &plan)) {
            self.add_lane_preview(from_x, from_y, x, y, reach);
            return None;
        }
        Some(
            if plan.extends {
                "Lane extended"
            } else {
                "Lane added"
            }
            .to_string(),
        )
    }

    /// Every lane of every one-way street, between the junctions at its ends,
    /// in the way traffic drives it. Laid out as `lanes()`.
    pub fn one_way_lanes(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lanes = Vec::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            if !road.backward.is_empty() {
                continue;
            }
            for &lane in &road.forward {
                let lane = graph.edge(lane);
                let points = lane.path.stretch(lane.lane_start(), lane.lane_end());
                lanes.push(points.len() as f32);
                lanes.extend(points.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        lanes
    }

    /// How slow each piece of road is now: how many times as long as at its
    /// speed limit traffic takes to drive its slower lane. 1 on a road that
    /// flows freely. One value for each road of `roads()`, in the same order.
    pub fn road_slowness(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .map(|segment| {
                graph
                    .segment(segment)
                    .edges()
                    .map(|edge| {
                        let free = graph.free_flow_time(edge).max(DT);
                        1.0 + self.world.delay(edge) / free
                    })
                    .fold(1.0, f32::max)
            })
            .collect()
    }
}

/// The upgrade tool: roads that are there changed to the kind chosen.
#[wasm_bindgen]
impl Sim {
    /// Works out what the upgrade tool would do for a pointer that went
    /// through `path`, x, y pairs, for the `preview_*` calls to report: the
    /// roads that change in `preview_lines`, each the way its traffic runs,
    /// the place of a problem in `preview_marks`, and what changes, or what
    /// is wrong, in `preview_note`.
    pub fn upgrade_preview(&mut self, path: &[f32], reach: f32, speed_limit: f32) {
        let upgrade = self.upgrade(path, reach, speed_limit);
        let mut lines = Vec::new();
        let mut line_kinds = Vec::new();
        for (line, change) in upgrade.lines.iter().zip(&upgrade.changes) {
            lines.push(line.points().len() as f32);
            lines.extend(line.points().iter().flat_map(|point| [point.x, point.y]));
            let one_way = change.lanes.backward == 0;
            line_kinds.extend([change.lanes.width(), f32::from(u8::from(one_way))]);
        }
        let marks = (upgrade.problem.and_then(|problem| problem.at()))
            .map_or_else(Vec::new, |at| mark(at, MARK_PROBLEM).to_vec());
        let buildings = footprints(&self.town, &upgrade.room);
        self.show(Shown {
            lines,
            line_kinds,
            marks,
            buildings,
            note: upgrade.summary(),
            buildable: upgrade.problem.is_none() && !upgrade.changes.is_empty(),
            ..Shown::default()
        });
        if self.shown.buildable {
            self.price(upgrade.cost);
        }
    }

    /// Changes the roads that `upgrade_preview` shows, and the buildings
    /// in their way, as one change. Returns whether any road changed.
    pub fn upgrade_build(&mut self, path: &[f32], reach: f32, speed_limit: f32) -> bool {
        let upgrade = self.upgrade(path, reach, speed_limit);
        let built = self.building(|sim| upgrade::build(&mut sim.world, &upgrade));
        if !built {
            self.upgrade_preview(path, reach, speed_limit);
        }
        built
    }
}

impl Sim {
    /// The lane by the kerb that the add lane tool would add from
    /// `(from_x, from_y)` to `(x, y)`.
    fn add_lane(&self, from_x: f32, from_y: f32, x: f32, y: f32, reach: f32) -> Option<AddLane> {
        let (from, to) = (Vec2::new(from_x, from_y), Vec2::new(x, y));
        upgrade::plan_add_lane(self.world.graph(), &self.town, from, to, reach)
    }

    fn upgrade(&self, path: &[f32], reach: f32, speed_limit: f32) -> Upgrade {
        let graph = self.world.graph();
        let picks = upgrade::picks(graph, &points(path), reach);
        let level = self.town.level();
        upgrade::plan(
            graph,
            &self.town,
            level,
            &picks,
            self.road_lanes,
            speed_limit,
        )
    }
}

/// The points of a line given as x, y pairs.
fn points(pairs: &[f32]) -> Vec<Vec2> {
    pairs.as_chunks::<2>().0.iter().map(|&p| p.into()).collect()
}

/// The corners of the least convex shape round `points`, anticlockwise with
/// y up (Andrew's monotone chain).
fn convex_hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut hull: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    let mut half = |pass: &mut dyn Iterator<Item = &Vec2>| {
        let start = hull.len();
        for &point in pass {
            while hull.len() >= start + 2 && {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                (b - a).perp_dot(point - a) <= 0.0
            } {
                hull.pop();
            }
            hull.push(point);
        }
        // The last of each half is the first of the other.
        hull.pop();
    };
    // The lower half left to right, then the upper half back.
    half(&mut points.iter());
    half(&mut points.iter().rev());
    hull
}

/// The radius that the road tool holds the first time, m.
const FIRST_HOLD: f32 = 30.0;

fn options(reach: f32, assist: bool, straight: bool, lanes: Lanes) -> Options {
    Options {
        reach,
        assist,
        straight,
        lanes,
        level: 0,
        flipped: false,
        slip_lane: true,
        hold: None,
    }
}

/// The patches where roads meet at `node`, between the ends of their
/// surfaces, as `Sim::junctions` lays them out: for each, the points round
/// it, the radius of the round patch there and the highest speed limit.
/// One patch for all the roads there, but at a fork only one for each road
/// that carries on through it (see `forks`).
fn junction_patches(graph: &Graph, node: NodeId) -> Vec<(Vec<Vec2>, f32, f32)> {
    let Some(through) = forks::roads_through(graph, node) else {
        let roads = graph.segments_at(node);
        return junction_patch(graph, node, &roads, 0.0)
            .into_iter()
            .collect();
    };
    // A fork takes no room from a straight road that carries on through
    // it: the patch reaches a little way along each piece, so that no seam
    // shows where they meet.
    let patches = through.iter();
    patches
        .filter_map(|pair| junction_patch(graph, node, pair, SEAM))
        .collect()
}

/// The patch where `roads` meet at `node`, which reaches at least `reach`
/// metres along each. `None` where there are none.
fn junction_patch(
    graph: &Graph,
    node: NodeId,
    roads: &[SegmentId],
    reach: f32,
) -> Option<(Vec<Vec2>, f32, f32)> {
    let (mut kerbs, mut radius, mut speed) = (Vec::new(), f32::INFINITY, 0.0_f32);
    for &segment in roads {
        let road = graph.segment(segment);
        let (right, left) = tapers::kerbs_at(graph, segment, node);
        radius = radius.min(right.min(left));
        speed = speed.max(road.speed_limit);
        let (from_start, from_end) = graph.setbacks(segment);
        let (end, along) = if road.from == node {
            (0.0, from_start.max(reach))
        } else {
            let length = road.centre.length();
            (length, length - from_end.max(reach))
        };
        for along in [end, along] {
            let (middle, across) = (
                road.centre.point_at(along),
                road.centre.direction_at(along).perp(),
            );
            kerbs.extend([middle + across * right, middle - across * left]);
        }
    }
    // A dead end has no round: the road stops square at its node.
    if roads.len() == 1 {
        radius = 0.0;
    }
    (!kerbs.is_empty()).then(|| (convex_hull(kerbs), radius, speed))
}

/// The lines painted on one road, each given to `line` with its kind, as
/// `Sim::markings` lays them out.
fn road_markings(world: &World, segment: SegmentId, line: &mut impl FnMut(f32, &[Vec2])) {
    let (graph, controls) = (world.graph(), world.controls());
    let road = graph.segment(segment);
    if !road.backward.is_empty() {
        let (start, end) = graph.setbacks(segment);
        line(
            MARKING_CENTRE,
            &road.centre.stretch(start, road.centre.length() - end),
        );
    }
    let layout = road.lanes();
    let ways = [
        (true, &road.forward, road.curve),
        (false, &road.backward, road.curve.reversed()),
    ];
    for (forward, lanes, curve) in ways {
        // Halfway between each two lanes side by side: dashed, then solid
        // over the last stretch before a junction where the two lead
        // different ways (art. 72.2 and 77.1).
        for (lane, pair) in (1..).zip(lanes.windows(2)) {
            let halfway = (layout.offset(forward, lane) + layout.offset(forward, lane - 1)) / 2.0;
            let edge = graph.edge(pair[1]);
            let points = Path::along(&curve, halfway);
            let solid_from = edge.lane_end() - lanes::solid_line(graph, pair[1], pair[0]);
            line(MARKING_LANE, &points.stretch(edge.lane_start(), solid_from));
            if solid_from < edge.lane_end() {
                line(MARKING_SOLID, &points.stretch(solid_from, edge.lane_end()));
            }
        }
        // Traffic waits across all the lanes that arrive at a real
        // junction: not where the road only gains or loses a lane. At a
        // fork it only splits or merges, and waits only where lights or a
        // sign on this road hold its drivers: there the line is painted
        // though the fork takes no room from a road that carries on.
        let (Some(&kerb), Some(&middle)) = (lanes.first(), lanes.last()) else {
            continue;
        };
        let (kerb, middle) = (graph.edge(kerb), graph.edge(middle));
        let node = kerb.to;
        let held =
            || controls.has_lights(graph, node) || controls.sign(graph, node, segment).is_some();
        let waits = if junction::is_fork(graph, node) {
            held()
        } else {
            graph.is_junction(node) && kerb.length - kerb.lane_end() > MARKED_SETBACK
        };
        if waits {
            let at = kerb.lane_end();
            // With y pointing down, `perp` is the right-hand side.
            let side = kerb.path.direction_at(at).perp() * LANE_WIDTH / 2.0;
            let from = middle.path.point_at(middle.lane_end()) - side;
            line(MARKING_STOP, &[from, kerb.path.point_at(at) + side]);
        }
    }
}

/// Adds the stretches of a road between each pair of distances in `wet`
/// along `line`, its middle, and a little of the bank at each end, to
/// `bridges`. `surface` gives the middle of its surface between two
/// distances along `line`.
fn lay_bridges(
    bridges: &mut Vec<f32>,
    line: &Path,
    wet: &[(f32, f32)],
    lanes: Lanes,
    surface: impl Fn(f32, f32) -> Vec<Vec2>,
) {
    for &(from, to) in wet {
        let from = (from - BRIDGE_ABUTMENT).max(0.0);
        let to = (to + BRIDGE_ABUTMENT).min(line.length());
        let points = surface(from, to);
        bridges.extend([points.len() as f32, lanes.width()]);
        bridges.extend(points.iter().flat_map(|point| [point.x, point.y]));
    }
}

/// The stretches of a line of `points` that are over water, each with the
/// points on the bank within reach of a bridge at each end.
fn over_water<'a>(terrain: &Terrain, points: &'a [Vec2]) -> Vec<&'a [Vec2]> {
    let wet = |at: usize| terrain.ground_at(points[at]) == Ground::Water;
    let near = |at: usize, end: usize| points[at].distance(points[end]) <= BRIDGE_ABUTMENT;
    let (mut stretches, mut at) = (Vec::new(), 0);
    while at < points.len() {
        if !wet(at) {
            at += 1;
            continue;
        }
        let dry = (at..points.len()).find(|&next| !wet(next));
        let last = dry.unwrap_or(points.len()) - 1;
        let from = (0..at).find(|&bank| near(bank, at)).unwrap_or(at);
        let to = (last + 1..points.len()).take_while(|&bank| near(bank, last));
        let to = to.last().unwrap_or(last);
        stretches.push(&points[from..=to]);
        at = to + 1;
    }
    stretches
}

fn mark(point: Vec2, kind: f32) -> [f32; 3] {
    [point.x, point.y, kind]
}

/// A line between two points, as x1, y1, x2, y2.
fn line_between(from: Vec2, to: Vec2) -> [f32; 4] {
    [from.x, from.y, to.x, to.y]
}

/// Lines between pairs of points, each laid out as `line_between`.
fn lines_between(ends: &[(Vec2, Vec2)]) -> Vec<f32> {
    ends.iter()
        .flat_map(|&(from, to)| line_between(from, to))
        .collect()
}

fn anchor_mark(anchor: Anchor) -> f32 {
    match anchor {
        Anchor::Free(_) => MARK_OPEN_GROUND,
        Anchor::Node(_) => MARK_JUNCTION,
        Anchor::Road { .. } => MARK_ON_ROAD,
    }
}

/// A one-way road can start by the kerb. Show the bar there even
/// before the first click, while the player is still choosing a side.
fn show_start(graph: &Graph, anchor: Anchor, pointer: Vec2, options: Options) -> Shown {
    let mut point = anchor.point(graph);
    let mut slips = Vec::new();
    if let Anchor::Road { segment, along } = anchor
        && options.lanes.backward == 0
    {
        point = editor::kerb_toward(graph, segment, along, pointer);
        let centre = graph.segment(segment).centre.point_at(along);
        let out = (point - centre).normalize();
        let across = if options.slip_lane { out } else { -out };
        slips.extend([0.0, 0.0, across.x, across.y]);
    }
    Shown {
        marks: mark(point, anchor_mark(anchor)).to_vec(),
        slips,
        buildable: true,
        ..Shown::default()
    }
}

/// Follow the turns at the ends, then the lane between them. The trial
/// build already knows exactly where each turn meets the lane.
fn slip_path(graph: &Graph, plan: &Plan, roads: &[SegmentId]) -> Vec<f32> {
    // At a fork with several choices keep the separate lane links visible.
    if plan.links.len() != plan.slips.len() {
        return Vec::new();
    }
    let mut start = None;
    let mut end = None;
    for (slip, (turn, _)) in plan.slips.iter().zip(&plan.links) {
        if slip.leaving {
            start = Some(turn.as_slice());
        } else {
            end = Some(turn.as_slice());
        }
    }
    let mut path = Vec::new();
    if let Some(points) = start {
        path.extend_from_slice(points);
    }
    for (i, &road) in roads.iter().enumerate() {
        let lane = graph.edge(graph.segment(road).forward[0]);
        let from = if i == 0 && start.is_some() {
            lane.lane_start()
        } else {
            0.0
        };
        let to = if i + 1 == roads.len() && end.is_some() {
            lane.lane_end()
        } else {
            lane.length
        };
        path.extend(lane.path.stretch(from, to));
    }
    if let Some(points) = end {
        path.extend_from_slice(points);
    }
    path.dedup_by(|a, b| a.distance_squared(*b) < 1e-6);
    path.into_iter()
        .flat_map(|point| point.to_array())
        .collect()
}

/// The bar across the lane and the strip beside the road, from the
/// slip road out. Each piece may run the other way or have a different width.
fn show_slip(graph: &Graph, slip: &editor::Slip, kerb: Vec2, slips: &mut Vec<f32>) {
    let centre = &graph.segment(slip.segment).centre;
    let out = (kerb - centre.point_at(slip.along)).normalize();
    let across = if slip.no_lane.is_some() { -out } else { out };
    let at = slips.len();
    slips.extend([0.0, f32::from(!slip.leaving), across.x, across.y]);
    for piece in slip.lane(graph) {
        let road = graph.segment(piece.segment);
        let (right, left) = road.lanes().kerbs();
        let half = LANE_WIDTH / 2.0;
        let offset = if piece.forward {
            right + half
        } else {
            -left - half
        };
        let (from, to) = (piece.from, piece.to);
        let mut points = road.line_between(offset, from.min(to), from.max(to));
        if from > to {
            points.reverse();
        }
        slips[at] += points.len() as f32;
        slips.extend(points.iter().flat_map(|point| [point.x, point.y]));
    }
}

fn show(graph: &Graph, plan: &Plan, lanes: Lanes) -> Shown {
    let mut marks = mark(plan.curve.start(), anchor_mark(plan.start)).to_vec();
    marks.extend(mark(plan.curve.end(), anchor_mark(plan.end)));
    for crossing in &plan.crossings {
        marks.extend(mark(crossing.point, MARK_CROSSING));
    }
    for pass in &plan.passes {
        marks.extend(mark(pass.point, MARK_PASS));
    }
    if let Some(at) = plan.problem.and_then(|problem| problem.at()) {
        marks.extend(mark(at, MARK_PROBLEM));
    }
    let mut bridges = Vec::new();
    let along = |from: f32, to: f32| plan.line.stretch(from, to);
    lay_bridges(&mut bridges, &plan.line, &plan.bridges, lanes, along);
    let points = plan.line.points().iter().copied();
    let mut line: Vec<(Vec2, f32)> = points.zip(plan.heights()).collect();
    // A slip road is drawn from the kerb it leaves or joins, not from the
    // middle of the road.
    let mut slips = Vec::new();
    for slip in &plan.slips {
        let road = &graph.segment(slip.segment).centre;
        let kerb = slip.kerb(graph);
        let at = if slip.leaving { 0 } else { 3 };
        marks[at..at + 2].copy_from_slice(&kerb.to_array());
        show_slip(graph, slip, kerb, &mut slips);
        let width = kerb.distance(road.point_at(slip.along));
        let inside = |&(point, _): &(Vec2, f32)| road.nearest_within(point, width).is_some();
        if slip.leaving {
            let height = line[0].1;
            let outside = line
                .iter()
                .position(|end| !inside(end))
                .unwrap_or(line.len());
            line.splice(..outside, [(kerb, height)]);
        } else {
            let height = line[line.len() - 1].1;
            let outside = line
                .iter()
                .rposition(|end| !inside(end))
                .map_or(0, |at| at + 1);
            line.splice(outside.., [(kerb, height)]);
        }
    }
    let too_short = matches!(plan.problem, Some(Problem::TooShort { .. }));
    Shown {
        bridges,
        bend: Some(plan.radius).filter(|radius| radius.is_finite() && !too_short),
        line: line
            .iter()
            .flat_map(|(point, _)| [point.x, point.y])
            .collect(),
        heights: line.iter().map(|&(_, height)| height).collect(),

        marks,
        slips,
        guide: plan
            .guide
            .map_or_else(Vec::new, |(from, to)| line_between(from, to).to_vec()),
        guides: lines_between(&plan.guides),
        links: plan
            .links
            .iter()
            .flat_map(|(points, new)| {
                let head = [points.len() as f32, f32::from(*new)];
                head.into_iter()
                    .chain(points.iter().flat_map(|point| [point.x, point.y]))
            })
            .collect(),
        note: plan.summary(),
        buildable: plan.problem.is_none(),
        ..Shown::default()
    }
}

/// A grid or a parallel road laid out for drawing. `about` is put before
/// the length when it can be built. Marks show where it joins the roads in
/// `graph`, and where any problem is.
fn show_layout_with_lanes(
    graph: &Graph,
    layout: &Layout,
    about: &str,
    piece_lanes: &[Lanes],
) -> Shown {
    let mut lines = Vec::new();
    let mut line_kinds = Vec::new();
    let mut bridges = Vec::new();
    let mut marks = Vec::new();
    // A place on one of the roads that are there now.
    let on_a_road = |point: Vec2| graph.nearest_segment(point, 0.5).is_some();
    for (idx, plan) in layout.plans.iter().enumerate() {
        let lanes = piece_lanes.get(idx).copied().unwrap_or_default();
        let points = plan.line.points();
        lines.push(points.len() as f32);
        lines.extend(points.iter().flat_map(|point| [point.x, point.y]));
        line_kinds.push(lanes.width());
        line_kinds.push(f32::from(u8::from(lanes.backward == 0)));
        let along = |from: f32, to: f32| plan.line.stretch(from, to);
        lay_bridges(&mut bridges, &plan.line, &plan.bridges, lanes, along);
        for end in [plan.curve.start(), plan.curve.end()] {
            if on_a_road(end) {
                marks.extend(mark(end, MARK_ON_ROAD));
            }
        }
        for crossing in plan.crossings.iter().filter(|c| on_a_road(c.point)) {
            marks.extend(mark(crossing.point, MARK_CROSSING));
        }
    }
    let problem = layout.problem();
    if let Some(at) = problem.and_then(|problem| problem.at()) {
        marks.extend(mark(at, MARK_PROBLEM));
    }
    let note = match problem {
        Some(_) => layout.summary(),
        None => format!("{about} · {}", layout.summary()),
    };
    Shown {
        lines,
        line_kinds,
        bridges,
        marks,
        note,
        buildable: problem.is_none() && !layout.plans.is_empty(),
        ..Shown::default()
    }
}

/// How far before the end of a lane its arrows are painted, m.
const ARROWS_BACK: f32 = 7.0;
/// Values for each lane that `turn_arrows` gives.
const FLOATS_PER_LANE: usize = 6;

/// The arrows painted on the lanes before the junctions.
#[wasm_bindgen]
impl Sim {
    /// The arrows painted on each lane before a junction where its road
    /// could go more than one way, or where the player painted them. For
    /// each lane, `floats_per_lane()` values as `lane_sign` lays them out,
    /// with x, y where the arrows are painted.
    pub fn turn_arrows(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut signs = Vec::new();
        for segment in graph.live_segments() {
            for lane in graph.segment(segment).edges() {
                let edge = graph.edge(lane);
                let worth = lanes::has_choice(graph, lane) || graph.arrows_set(lane).is_some();
                let at = edge.lane_end() - ARROWS_BACK;
                if worth && at > edge.lane_start() + ARROWS_BACK / 2.0 {
                    signs.extend(lane_sign(graph, lane, at));
                }
            }
        }
        signs
    }

    /// How many values `turn_arrows` gives for each lane.
    pub fn floats_per_lane(&self) -> usize {
        FLOATS_PER_LANE
    }
}

/// What `turn_arrows` gives for `lane`, with x, y the place `at` metres
/// along it: the lane, x, y and the unit direction x, y there, and its
/// arrows (1 left, 2 ahead, 4 right, added up).
fn lane_sign(graph: &Graph, lane: EdgeId, at: f32) -> [f32; FLOATS_PER_LANE] {
    let edge = graph.edge(lane);
    let (point, direction) = (edge.path.point_at(at), edge.path.direction_at(at));
    [
        lane.0 as f32,
        point.x,
        point.y,
        direction.x,
        direction.y,
        f32::from(graph.arrows(lane).0),
    ]
}

fn mission_numbers(status: &town::MissionStatus) -> Vec<f32> {
    let (has_in, ix, iy) = match status.inactive_building {
        Some(pos) => (1.0, pos.x, pos.y),
        None => (0.0, 0.0, 0.0),
    };
    vec![
        status.level as f32,
        f32::from(u8::from(status.all_placed)),
        status.unplaced_count as f32,
        status.placed_count as f32,
        f32::from(u8::from(status.all_new_active)),
        has_in,
        ix,
        iy,
        status.target_flow,
        status.traffic_flow,
        status.target_satisfaction,
        status.satisfaction,
        status.hold_progress,
        status.completed as f32,
        status.total as f32,
        u8::from(status.measured) as f32,
    ]
}

fn mission_penalties(status: &town::MissionStatus) -> Vec<f32> {
    status
        .penalties
        .iter()
        .flat_map(|p| {
            let (has, x, y) = match p.focus {
                Some(pos) => (1.0, pos.x, pos.y),
                None => (0.0, 0.0, 0.0),
            };
            [p.kind.code() as f32, p.impact, has, x, y]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn a_solid_line_parts_lanes_with_different_arrows_before_a_junction() {
        // Art. 72.2 and 77.1: by the rule, the kerb lane into a crossroads
        // goes on or turns right and the other goes on or turns left. The
        // line between them is dashed, then solid over the last stretch.
        // Between the lanes out, to a dead end, it is dashed to the end.
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        let arms = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)].map(|(x, y)| {
            let end = graph.add_node(x, y);
            let curve = Bezier::straight(graph.node(end).pos, Vec2::ZERO);
            graph.add_segment_with(end, middle, curve, 14.0, Lanes::two_way(2))
        });
        let world = World::new(graph);
        let mut lines: Vec<(f32, f32)> = Vec::new();
        road_markings(&world, arms[2], &mut |kind, points: &[Vec2]| {
            if kind == MARKING_LANE || kind == MARKING_SOLID {
                lines.push((kind, points[0].distance(points[points.len() - 1])));
            }
        });
        let painted: Vec<f32> = lines.iter().map(|&(kind, _)| kind).collect();
        assert_eq!(painted, [MARKING_LANE, MARKING_SOLID, MARKING_LANE]);
        assert!((lines[1].1 - lanes::SOLID_LINE).abs() < 0.1, "{lines:?}");
    }

    #[test]
    fn no_stop_line_is_painted_where_a_road_only_gains_or_loses_a_lane() {
        // Two lanes each way, a third east for 60 m, then two again, and a
        // street off to the south at the end of the third lane.
        let mut graph = Graph::new();
        let [west, widen, narrow, east, south] = [
            (-200.0, 0.0),
            (0.0, 0.0),
            (60.0, 0.0),
            (260.0, 0.0),
            (60.0, 200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let mut road = |a: NodeId, b: NodeId, lanes: Lanes| {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 14.0, lanes)
        };
        let lopsided = Lanes::two_way(2).with_lane_by_kerb(true);
        let [before, wide, _, _] = [
            road(west, widen, Lanes::two_way(2)),
            road(widen, narrow, lopsided),
            road(narrow, east, Lanes::two_way(2)),
            road(south, narrow, Lanes::two_way(1)),
        ];
        let world = World::new(graph);
        let stop_lines = |segment: SegmentId| {
            let mut count = 0;
            road_markings(&world, segment, &mut |kind, _| {
                count += usize::from(kind == MARKING_STOP);
            });
            count
        };
        // Where the road only widens, nobody stops: there is no line on the
        // way in, nor on the way back out of the wide stretch.
        assert_eq!(stop_lines(before), 0);
        // At the junction with the street, the traffic on the wide stretch
        // waits.
        assert_eq!(stop_lines(wide), 1);
    }

    /// A road `level` levels up that bends to the left for 800 m through
    /// the country of the demo, over a lake, with a lane more on its right,
    /// the outside of the bend.
    pub(crate) fn bend_wider_outside(level: i8) -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        graph.set_terrain(sim::terrain::demo());
        let on_bend =
            |angle: f32| Vec2::new(790.0 + 400.0 * angle.sin(), 870.0 + 400.0 * angle.cos());
        let (start, end) = (on_bend(0.4), on_bend(2.4));
        let [a, b] = [start, end].map(|at| graph.add_node_at_level(at.x, at.y, level));
        let heading = Vec2::new(0.4_f32.cos(), -0.4_f32.sin());
        let curve = Bezier::arc_to(start, heading, end);
        let lanes = Lanes::one_way(2).with_lane_by_kerb(true);
        let road = graph.add_segment_with(a, b, curve, 14.0, lanes);
        (graph, road)
    }

    /// How far along a road `point` lies from the place `at` metres along
    /// `centre`, its middle, m.
    pub(crate) fn along_from(centre: &Path, at: f32, point: Vec2) -> f32 {
        (point - centre.point_at(at))
            .dot(centre.direction_at(at))
            .abs()
    }

    #[test]
    fn the_surface_and_the_bridge_of_a_bend_wider_on_one_side_end_level_with_its_middle() {
        let (graph, road) = bend_wider_outside(0);
        let centre = graph.segment(road).centre.clone();
        let wet = graph.terrain().over_water(&centre);
        assert_eq!(wet.len(), 1);
        let (from, to) = wet[0];
        let sim = Sim::with(World::new(graph), Town::new());
        // The first and the last point of the one shape in a list.
        let ends = |list: &[f32], head: usize| {
            assert_eq!(shapes(list, head, 0), 1);
            let point = |at: usize| Vec2::new(list[at], list[at + 1]);
            [point(head), point(list.len() - 2)]
        };
        let places = [
            (ends(&sim.road_surfaces(), 3), [0.0, centre.length()]),
            (
                ends(&sim.bridges(), 2),
                [from - BRIDGE_ABUTMENT, to + BRIDGE_ABUTMENT],
            ),
        ];
        for (points, along) in places {
            for (point, at) in points.into_iter().zip(along) {
                let off = along_from(&centre, at, point);
                assert!(off < 0.2, "{off} m from the place {at} m along");
            }
        }
    }

    /// Every vehicle, in the order of the rows of the frame.
    fn ids(sim: &Sim) -> Vec<Entity> {
        let mut vehicles = sim.world.entities().query::<(Entity, &Motion)>();
        vehicles.iter().map(|(id, _)| id).collect()
    }

    /// Position after the last step of every vehicle in the frame.
    fn positions(sim: &Sim) -> HashMap<Entity, (f32, f32)> {
        let rows = sim.frame.as_chunks::<FLOATS_PER_VEHICLE>().0;
        ids(sim)
            .into_iter()
            .zip(rows)
            .map(|(id, row)| (id, (row[0], row[1])))
            .collect()
    }

    /// How many shapes there are in a list where each starts with `head`
    /// values, the one at `points` of them the number of points that follow.
    fn shapes(list: &[f32], head: usize, points: usize) -> usize {
        let (mut at, mut count) = (0, 0);
        while at < list.len() {
            at += head + 2 * list[at + points] as usize;
            count += 1;
        }
        assert_eq!(at, list.len(), "a shape runs off the end of the list");
        count
    }

    /// The town of the old demo: a grid of streets with a few hundred people.
    pub(crate) fn demo_sim() -> Sim {
        let world = World::new(maps::demo_country());
        let town = town::demo(world.graph());
        Sim::with(world, town)
    }

    /// A new game as `Sim::new` starts it, but with the winding lanes of
    /// `maps::hamlet_with_lanes` already laid, for tests that need roads.
    pub(crate) fn hamlet_sim() -> Sim {
        Sim::game(World::new(maps::hamlet_with_lanes()), town::hamlet())
    }

    #[test]
    fn a_slip_road_drawn_with_its_lane_turned_off_shows_no_lane_and_adds_none() {
        // Two lanes each way, 600 m east along the x axis.
        let lanes = Lanes::two_way(2);
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(-300.0, 0.0), graph.add_node(300.0, 0.0));
        let line = Bezier::straight(graph.node(west).pos, graph.node(east).pos);
        graph.add_segment_with(west, east, line, 14.0, lanes);
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.road_lanes = Lanes::one_way(1);
        let (reach, speed) = (6.0, 14.0);
        // A slip road off its south side. Hovering shows a bar from the
        // kerb out. Once drawn, the lane goes 49 m west from the bar.
        let kerb = lanes.kerbs().0;
        sim.road_preview(0.0, kerb + 1.0, reach, true, false, speed);
        assert_eq!(sim.preview_slips(), [0.0, 0.0, 0.0, 1.0]);
        sim.road_click(0.0, kerb + 1.0, reach, true, false, speed);
        sim.road_preview(120.0, 50.0, reach, true, false, speed);
        assert!(sim.preview_note().contains("Slip road off, adds a lane"));
        let strip = sim.preview_slips();
        assert_eq!(&strip[..4], &[2.0, 0.0, 0.0, 1.0]);
        let middle = kerb + LANE_WIDTH / 2.0;
        assert!(strip[4].abs() < 0.001 && (strip[6] + 49.0).abs() < 0.001);
        assert_eq!((strip[5], strip[7]), (middle, middle));
        assert_eq!(sim.preview_marks().len(), 6);
        let path = sim.preview_slip_path();
        assert!((path[1] - middle).abs() < 0.001);
        assert!(path.iter().all(|value| value.is_finite()));

        // Without the extra lane the bar points into the kerb lane.
        sim.set_slip_lane(false);
        sim.road_preview(120.0, 50.0, reach, true, false, speed);
        assert_eq!(sim.preview_slips(), [0.0, 0.0, 0.0, -1.0]);
        assert!(sim.preview_note().contains("Slip road off, no lane"));
        assert!((sim.preview_slip_path()[1] - (kerb - LANE_WIDTH / 2.0)).abs() < 0.001);
        assert!(sim.road_click(120.0, 50.0, reach, true, false, speed));
        // The road is cut in two, and both pieces have the lanes it had.
        let graph = sim.world.graph();
        let roads: Vec<Lanes> = (graph.live_segments())
            .map(|road| graph.segment(road).lanes())
            .collect();
        assert_eq!(roads.len(), 3);
        assert_eq!(roads.iter().filter(|&&road| road == lanes).count(), 2);
    }

    #[test]
    fn a_slip_lane_preview_follows_the_traffic_across_a_reversed_piece() {
        let mut graph = Graph::new();
        let [west, join, east] = [-300.0, -20.0, 300.0].map(|x| graph.add_node(x, 0.0));
        for to in [west, east] {
            let line = Bezier::straight(graph.node(join).pos, graph.node(to).pos);
            graph.add_segment_with(join, to, line, 14.0, Lanes::two_way(2));
        }
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.road_lanes = Lanes::one_way(1);
        // Joining westbound traffic on the north side.
        sim.road_click(120.0, -50.0, 6.0, true, false, 14.0);
        sim.road_preview(0.0, -8.0, 6.0, true, false, 14.0);
        let strip = sim.preview_slips();
        assert_eq!(&strip[..4], &[4.0, 1.0, 0.0, -1.0]);
        for (pair, x) in strip[4..]
            .as_chunks::<2>()
            .0
            .iter()
            .zip([0.0, -20.0, -20.0, -49.0])
        {
            assert!((pair[0] - x).abs() < 0.001 && (pair[1] + 2.5 * LANE_WIDTH).abs() < 0.001);
        }
        sim.road_preview(140.0, -90.0, 6.0, true, false, 14.0);
        assert!(sim.preview_slips().is_empty());
    }

    #[test]
    fn both_ends_of_a_loop_show_their_own_slip_lane() {
        let mut sim = Sim::with(World::new(four_roads()), Town::new());
        sim.road_lanes = Lanes::one_way(1);
        sim.road_click(100.0, 4.0, 6.0, true, false, 14.0);
        sim.road_preview(4.0, 103.0, 6.0, true, false, 14.0);
        let strips = sim.preview_slips();
        assert_eq!(strips.len(), 16, "{}", sim.preview_note());
        assert_eq!(&strips[..4], &[2.0, 0.0, 0.0, 1.0]);
        assert_eq!(&strips[8..12], &[2.0, 1.0, 1.0, 0.0]);
        assert!(strips[6] < strips[4] && strips[15] < strips[13]);
        let path = sim.preview_slip_path();
        assert!((path[1] - strips[5]).abs() < 0.001);
        assert!((path[path.len() - 2] - strips[12]).abs() < 0.001);
        assert!(sim.preview_note().ends_with("Exit +1 lane · Merge +1 lane"));
        sim.set_slip_lane(false);
        sim.road_preview(4.0, 103.0, 6.0, true, false, 14.0);
        assert!(
            sim.preview_note()
                .ends_with("Exit, no lane · Merge, no lane")
        );
    }

    #[test]
    fn the_pieces_of_a_road_drawn_click_by_click_have_one_label() {
        let mut sim = Sim::with(World::new(Graph::new()), Town::new());
        let (reach, speed) = (6.0, 8.0);
        let click = |sim: &mut Sim, x: f32, y: f32| {
            sim.road_preview(x, y, reach, false, false, 8.0);
            sim.road_click(x, y, reach, false, false, speed)
        };
        // A road first, then another drawn in three pieces from its end.
        assert!(!click(&mut sim, 0.0, 0.0));
        assert!(click(&mut sim, 100.0, 0.0));
        sim.road_stop();
        assert_eq!(sim.new_roads().len(), 3);
        assert!(!click(&mut sim, 100.0, 0.0));
        assert!(click(&mut sim, 200.0, 0.0));
        assert!(click(&mut sim, 300.0, 0.0));
        assert!(click(&mut sim, 400.0, 0.0));
        assert_eq!(sim.new_roads().len(), 6);
        // A piece taken back and drawn again is still part of it.
        assert!(sim.undo());
        assert!(sim.road_drawing());
        assert!(click(&mut sim, 400.0, 50.0));
        assert_eq!(sim.new_roads().len(), 6);
        let new = sim.town.new_roads(sim.world.graph(), sim.world.tick());
        assert_eq!(new[1].roads.len(), 3);
    }

    #[test]
    fn a_flipped_one_way_road_runs_to_its_first_click_and_the_flip_ends_with_the_road() {
        let mut sim = Sim::with(World::new(Graph::new()), Town::new());
        let click = |sim: &mut Sim, x: f32| sim.road_click(x, 0.0, 6.0, false, false, 8.0);
        // An empty town has not unlocked the one-way street.
        sim.road_lanes = Lanes::one_way(1);
        sim.set_road_flipped(true);
        assert!(!click(&mut sim, 0.0));
        // The preview runs the way of the traffic: from the pointer.
        sim.road_preview(100.0, 0.0, 6.0, false, false, 8.0);
        let line = sim.preview_line();
        assert_eq!((line[0], line[line.len() - 2]), (100.0, 0.0));
        // The flip can change until the first piece is built, and not after.
        sim.set_road_flipped(false);
        assert!(!sim.road_flipped());
        sim.set_road_flipped(true);
        assert!(click(&mut sim, 100.0));
        sim.set_road_flipped(false);
        assert!(sim.road_flipped() && !sim.road_can_flip());
        assert!(click(&mut sim, 200.0));
        let graph = sim.world.graph();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            assert!(road.backward.is_empty());
            assert!(graph.node(road.to).pos.x < graph.node(road.from).pos.x);
        }
        // Stopping the road ends the flip.
        sim.road_stop();
        assert!(!sim.road_flipped());

        // So does a road that joins another: pulled out of the end of the
        // first, and back to its start. Out straight: the pointer is behind
        // the end of the road, where a bend would be a loop.
        sim.set_road_flipped(true);
        assert!(!click(&mut sim, 0.0));
        assert!(sim.road_click(100.0, 80.0, 6.0, false, true, 8.0));
        assert!(sim.road_flipped());
        assert!(click(&mut sim, 200.0));
        assert!(!sim.road_drawing());
        assert!(!sim.road_flipped());

        // And a road started and then lost to an undo.
        sim.set_road_flipped(true);
        assert!(!sim.road_click(0.0, 300.0, 6.0, false, false, 8.0));
        assert!(sim.undo());
        assert!(!sim.road_drawing());
        assert!(!sim.road_flipped());
    }

    #[test]
    fn the_road_tool_holds_a_radius_from_one_road_to_the_next_until_it_is_turned_off() {
        let mut sim = Sim::with(World::new(Graph::new()), Town::new());
        let (reach, speed) = (6.0, 8.0);
        assert_eq!(sim.road_hold(), 0.0);
        // The keys for its steps do nothing while no radius is held.
        sim.step_road_hold(true);
        // Turned on with no bend in the preview: 30 m the first time.
        sim.set_road_hold(true, true);
        assert_eq!(sim.road_hold(), 30.0);
        sim.step_road_hold(true);
        sim.step_road_hold(true);
        assert_eq!(sim.road_hold(), 40.0);
        sim.step_road_hold(false);
        assert_eq!(sim.road_hold(), 35.0);

        // A street east, and on from its end: the road is the arc of the
        // radius held, wherever the pointer is on that side, and the note
        // says so.
        assert!(!sim.road_click(0.0, 0.0, reach, true, false, speed));
        assert!(sim.road_click(100.0, 0.0, reach, true, false, speed));
        sim.road_preview(150.0, 90.0, reach, true, false, speed);
        assert_eq!(sim.preview_note(), "84 m · Radius 35 m, 138°");
        // Shift, and Snap off, win over the hold for as long as they apply.
        sim.road_preview(150.0, 90.0, reach, true, true, speed);
        assert_eq!(sim.preview_note(), "103 m");
        sim.road_preview(150.0, 90.0, reach, false, false, speed);
        assert!(sim.preview_note().contains("Radius 59 m"));
        // It stays on when the road is built, and when it is stopped.
        assert!(sim.road_click(150.0, 90.0, reach, true, false, speed));
        sim.road_stop();
        assert_eq!(sim.road_hold(), 35.0);

        // Turned off, the road goes through the pointer again. Turned on
        // again with that bend in the preview, it holds the radius of the
        // bend. With no bend there, it holds the radius it held last.
        sim.set_road_hold(false, true);
        assert_eq!(sim.road_hold(), 0.0);
        assert!(!sim.road_click(0.0, 0.0, reach, false, false, speed));
        sim.road_preview(-60.0, 60.0, reach, false, false, speed);
        assert!(sim.preview_note().contains("Radius 60 m, 90°"));
        // Not from a preview that the player no longer has before them.
        sim.set_road_hold(true, false);
        assert_eq!(sim.road_hold(), 35.0);
        sim.set_road_hold(false, true);
        sim.set_road_hold(true, true);
        assert_eq!(sim.road_hold(), 60.0);
        sim.set_road_hold(false, true);
        sim.road_preview(-100.0, 0.0, reach, true, false, speed);
        sim.set_road_hold(true, true);
        assert_eq!(sim.road_hold(), 60.0);
        // Its steps stop at the tightest bend and at 500 m.
        for _ in 0..40 {
            sim.step_road_hold(false);
        }
        assert_eq!(sim.road_hold(), editor::MIN_RADIUS);
        for _ in 0..60 {
            sim.step_road_hold(true);
        }
        assert_eq!(sim.road_hold(), editor::MOST_HOLD);
    }

    #[test]
    fn every_lane_has_a_line_and_a_delay_and_busy_ones_lose_time() {
        let mut sim = demo_sim();
        let lanes = shapes(&sim.lanes(), 1, 0);
        // Two lanes to each of the sixty roads of the demo town.
        assert_eq!(lanes, 120);
        assert!(sim.lane_delays().iter().all(|&delay| delay == 0.0));

        // Through the morning rush hour.
        for _ in 0..1500 {
            sim.step();
        }
        let delays = sim.lane_delays();
        assert_eq!(delays.len(), lanes);
        let slow = delays.iter().filter(|&&delay| delay > 2.0).count();
        assert!(slow >= 3, "only {slow} lanes lost time: {delays:?}");
        assert!(delays.iter().all(|&delay| (0.0..600.0).contains(&delay)));
    }

    #[test]
    fn the_worst_junctions_of_the_demo_town_come_worst_first() {
        let mut sim = demo_sim();
        assert!(sim.worst_junctions(5).is_empty());

        // Into the thick of the morning rush hour.
        for _ in 0..3000 {
            sim.step();
        }
        let worst = sim.worst_junctions(5);
        assert_eq!(worst.len() % 4, 0);
        let lost: Vec<f32> = worst.chunks(4).map(|junction| junction[3]).collect();
        assert!(!lost.is_empty() && lost.len() <= 5, "{worst:?}");
        assert!(lost.windows(2).all(|pair| pair[0] >= pair[1]), "{lost:?}");
    }

    #[test]
    fn a_wide_road_ending_on_a_street_is_drawn_inside_the_street_at_the_junction() {
        // A street west to east through the origin, and a boulevard, three
        // lanes each way, from the origin south.
        let mut graph = sim::graph::Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        for (x, y) in [(-100.0, 0.0), (100.0, 0.0)] {
            let end = graph.add_node(x, y);
            graph.add_road(end, middle, 10.0);
        }
        let south = graph.add_node(0.0, 100.0);
        let curve = sim::curve::Bezier::straight(Vec2::ZERO, Vec2::new(0.0, 100.0));
        graph.add_segment_with(middle, south, curve, 14.0, Lanes::two_way(3));
        let sim = Sim::with(World::new(graph), Town::new());

        let junctions = sim.junctions();
        let (mut at, mut found) = (0, false);
        while at < junctions.len() {
            let (count, radius) = (junctions[at] as usize, junctions[at + 1]);
            let points = &junctions[at + 5..at + 5 + 2 * count];
            let middle = points.chunks(2).all(|point| point[0].abs() < 50.0);
            if count > 2 && middle {
                found = true;
                // The round part is no wider than the street, and the rest
                // reaches no further north than the street's kerb.
                assert_eq!(radius, LANE_WIDTH);
                for point in points.chunks(2) {
                    assert!(point[1] >= -LANE_WIDTH - 0.01, "{point:?}");
                }
            }
            at += 5 + 2 * count;
        }
        assert!(found, "{junctions:?}");
    }

    #[test]
    fn a_dead_end_stops_square_where_the_road_was_drawn_to() {
        // A street east from the origin, and one a metre long.
        let mut graph = sim::graph::Graph::new();
        for (from, to) in [(0.0, 100.0), (200.0, 201.0)] {
            let [a, b] = [from, to].map(|x| graph.add_node(x, 0.0));
            graph.add_road(a, b, 10.0);
        }
        let sim = Sim::with(World::new(graph), Town::new());

        // Each end has no round patch, and no corner of its patch is past
        // the end.
        let junctions = sim.junctions();
        let mut at = 0;
        let mut ends = 0;
        while at < junctions.len() {
            let (count, radius, x) = (junctions[at] as usize, junctions[at + 1], junctions[at + 3]);
            assert_eq!(radius, 0.0);
            let corners = &junctions[at + 5..at + 5 + 2 * count];
            // West ends look west, east ends east.
            let outward = if x == 0.0 || x == 200.0 { -1.0 } else { 1.0 };
            for corner in corners.chunks(2) {
                assert!(
                    (corner[0] - x) * outward < 0.01,
                    "{corner:?} past the end at {x}"
                );
            }
            ends += 1;
            at += 5 + 2 * count;
        }
        assert_eq!(ends, 4);
    }

    #[test]
    fn a_corner_of_two_wide_roads_is_drawn_out_to_their_kerbs() {
        // Boulevards east and south from the origin.
        let mut graph = sim::graph::Graph::new();
        let corner = graph.add_node(0.0, 0.0);
        let mut east = None;
        for end in [Vec2::new(100.0, 0.0), Vec2::new(0.0, 100.0)] {
            let node = graph.add_node(end.x, end.y);
            let curve = sim::curve::Bezier::straight(Vec2::ZERO, end);
            let segment = graph.add_segment_with(corner, node, curve, 14.0, Lanes::two_way(3));
            east.get_or_insert(segment);
        }
        let half_width = Lanes::two_way(3).half_width();
        let setback = graph.setbacks(east.unwrap()).0;
        assert!(setback > half_width, "{setback}");
        let sim = Sim::with(World::new(graph), Town::new());

        // Along the outer kerb of the east road, between the corner and
        // where its surface starts, the patch at the corner covers the road.
        let junctions = sim.junctions();
        let (count, radius) = (junctions[0] as usize, junctions[1]);
        let corners: Vec<Vec2> = junctions[5..5 + 2 * count]
            .chunks(2)
            .map(|point| Vec2::new(point[0], point[1]))
            .collect();
        // The corners go round anticlockwise, so the inside is on the left of each side.
        let inside = |point: Vec2| {
            point.length() < radius
                || corners
                    .iter()
                    .zip(corners.iter().cycle().skip(1))
                    .all(|(&a, &b)| (b - a).perp_dot(point - a) >= 0.0)
        };
        for along in [0.5, 0.75] {
            let point = Vec2::new(along * setback, -half_width + 0.2);
            assert!(inside(point), "{point:?} in {corners:?}");
        }
    }

    #[test]
    fn the_country_round_the_town_is_laid_out_for_drawing() {
        let sim = demo_sim();
        // Five lakes, eight mountains, a river and eight fertile meadows.
        assert_eq!(shapes(&sim.terrain(), 3, 2), 22);
        assert!(sim.trees().len() > 3 * 600);
        // The river runs under two roads of the town.
        assert_eq!(shapes(&sim.bridges(), 2, 0), 2);
    }

    #[test]
    fn town_queues_count_slow_vehicles_with_a_turn_ahead_once_each() {
        let mut graph = Graph::new();
        let a = graph.add_node(0.0, 0.0);
        let b = graph.add_node(200.0, 0.0);
        let c = graph.add_node(400.0, 0.0);
        let d = graph.add_node(600.0, 0.0);
        let (ab, _) = graph.add_road(a, b, 14.0);
        let (bc, _) = graph.add_road(b, c, 14.0);
        let (cd, _) = graph.add_road(c, d, 14.0);
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.world.spawn(vec![cd]).unwrap();
        assert_eq!(sim.queued_vehicles(), 0);
        sim.world.spawn(vec![bc, cd]).unwrap();
        let car = sim.world.spawn(vec![ab, bc, cd]).unwrap();
        sim.world.entities().get::<&mut Motion>(car).unwrap().speed = 0.99;
        assert_eq!(sim.queued_vehicles(), 2);
        sim.world.entities().get::<&mut Motion>(car).unwrap().speed = 1.0;
        assert_eq!(sim.queued_vehicles(), 1);
    }

    /// Four roads that meet at the origin.
    fn four_roads() -> Graph {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        for (x, y) in [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)] {
            let end = graph.add_node(x, y);
            graph.add_road(end, middle, 14.0);
        }
        graph
    }

    #[test]
    fn a_two_lane_roundabout_waits_for_two_lane_one_way_roads() {
        let graph = four_roads();
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.world.budget_mut().set_free(true);
        assert_eq!(sim.roundabout_unlocks_at(0), 0);
        assert_eq!(sim.roundabout_unlocks_at(1), 0);
        assert_eq!(sim.roundabout_unlocks_at(2), sim.road_unlocks_at(2, 0));
        assert!(sim.roundabout_unlocks_at(2) > 1);
        assert!(
            !sim.roundabout_build(0.0, 0.0, 5.0, 2),
            "built while locked"
        );
        sim.unlock_everything();
        assert!(sim.roundabout_build(0.0, 0.0, 5.0, 2));
    }

    #[test]
    fn a_roundabout_upgraded_to_avenues_keeps_a_one_way_ring() {
        // Four roads that meet at the origin, and a roundabout there.
        let graph = four_roads();
        let radius = roundabout::plan(&graph, Vec2::ZERO, 5.0, roundabout::Size::Medium).radius;
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.unlock_everything();
        assert!(sim.roundabout_build(0.0, 0.0, 5.0, 1));
        let ring = |sim: &Sim| -> Vec<Vec<Vec2>> {
            let lanes = sim.one_way_lanes();
            let mut lines = Vec::new();
            let mut at = 0;
            while at < lanes.len() {
                let count = lanes[at] as usize;
                let points = lanes[at + 1..at + 1 + 2 * count].as_chunks::<2>().0;
                lines.push(points.iter().map(|&point| point.into()).collect());
                at += 1 + 2 * count;
            }
            lines
        };
        let before = ring(&sim).len();
        let round: Vec<f32> = (0..=200)
            .map(|step| {
                radius * Vec2::from_angle(0.4 - 1.9 * std::f32::consts::PI * step as f32 / 200.0)
            })
            .flat_map(|point| [point.x, point.y])
            .collect();

        sim.set_road_lanes(2, 2);
        sim.upgrade_preview(&round, 6.0, 14.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(
            sim.preview_note()
                .contains("one-way, 1 lane → one-way, 2 lanes")
        );
        // The preview shows each piece of ring as wide as it will be, and
        // one-way.
        let kinds = sim.preview_line_kinds();
        assert_eq!(kinds.len(), 2 * 4);
        let wide = Lanes::one_way(2).width();
        assert!(
            kinds
                .as_chunks::<2>()
                .0
                .iter()
                .all(|&kind| kind == [wide, 1.0])
        );
        assert!(sim.upgrade_build(&round, 6.0, 14.0));

        // Twice as many one-way lanes, all going round anticlockwise: with
        // y down, the angle round the middle falls.
        let lanes = ring(&sim);
        assert_eq!(lanes.len(), 2 * before);
        for lane in &lanes {
            for pair in lane.windows(2) {
                assert!(pair[0].perp_dot(pair[1] - pair[0]) < 0.0, "{lane:?}");
            }
        }
        // And no line down the middle of the ring.
        let markings = sim.markings();
        let mut at = 0;
        while at < markings.len() {
            let count = markings[at] as usize;
            let points = markings[at + 2..at + 2 + 2 * count].as_chunks::<2>().0;
            let on_ring = points
                .iter()
                .all(|&[x, y]| (Vec2::new(x, y).length() - radius).abs() < 6.0);
            assert!(
                !(markings[at + 1] == 0.0 && on_ring),
                "a centre line on the ring"
            );
            at += 2 + 2 * count;
        }
    }

    #[test]
    fn unlocking_everything_reaches_every_milestone_and_is_kept() {
        let mut sim = Sim::new();
        assert!(!sim.next_unlocks().is_empty());
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 0, "raised roads are locked");

        sim.unlock_everything();
        assert!(sim.next_unlocks().is_empty());
        assert_eq!(sim.progress()[2], 0.0, "no milestone is left");
        assert_eq!(sim.road_unlocks_at(3, 0), 4);
        sim.set_road_lanes(3, 0);
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 1);

        // A town saved and opened again has everything still.
        let sim = Sim::load(&sim.save()).unwrap();
        assert!(sim.next_unlocks().is_empty());
    }

    #[test]
    fn the_hamlet_starts_at_level_one_with_one_way_streets_and_a_deck() {
        let mut sim = Sim::new();
        assert_eq!(sim.city_level(), 1);
        assert!(sim.deck_enabled());
        assert_eq!(sim.next_unlocks(), vec!["Avenue", "Two-lane one-way"]);
        assert_eq!(sim.road_unlocks_at(1, 0), 0);
        assert_eq!(sim.road_unlocks_at(2, 2), 2);
        assert_eq!(sim.model_unlocks_at(Model::SmallResidential.index()), 0);
        assert_eq!(sim.model_unlocks_at(Model::LargeResidential.index()), 0);

        // The map starts with no roads: the player lays the first ones.
        assert_eq!(sim.world.graph().live_segments().count(), 0);
        assert!(sim.road_slowness().is_empty());
        assert!(sim.one_way_lanes().is_empty());

        // A one-way street inside the starting tile, west to east.
        sim.set_road_lanes(1, 0);
        sim.road_click(20.0, 680.0, 5.0, false, false, 30.0 / 3.6);
        assert!(sim.road_click(140.0, 680.0, 5.0, false, false, 30.0 / 3.6));
        let lanes = sim.one_way_lanes();
        assert_eq!(shapes(&lanes, 1, 0), 1);
        let (first, last) = (lanes[1], lanes[lanes.len() - 2]);
        assert!(first < last, "it runs west to east");
        assert_eq!(shapes(&sim.lanes(), 1, 0), 1);
        assert_eq!(sim.road_slowness().len(), 1);
    }

    #[test]
    fn the_town_says_it_has_stopped_growing_when_it_has_no_jobs_to_offer() {
        let mut sim = Sim::new();
        sim.set_deck_enabled(false);
        sim.town.settle(sim.world.graph(), 100);
        assert_eq!(sim.progress()[7], 0.0);
        assert!(
            sim.town_status()
                .ends_with("Not growing: build a place of work")
        );
    }

    #[test]
    fn wider_roads_are_built_once_unlocked_and_a_grid_is_built_of_them() {
        let mut sim = Sim::new();
        assert_eq!(sim.road_unlocks_at(1, 1), 0);
        assert_eq!(sim.road_unlocks_at(2, 2), 2);
        assert_eq!(sim.road_unlocks_at(3, 3), 4);
        assert_eq!(sim.road_unlocks_at(2, 0), 2);
        assert_eq!(sim.road_unlocks_at(3, 0), 4);
        assert_eq!(sim.road_type_unlocks_at(1), 2);
        assert_eq!(sim.road_type_unlocks_at(0), 0);
        assert_eq!(sim.road_type_unlocks_at(3), 0);
        assert_eq!(sim.road_type_unlocks_at(4), 0);
        assert_eq!(sim.road_type_unlocks_at(7), 3, "the country road");
        assert_eq!(sim.road_type_unlocks_at(8), 5, "the motorway");
        sim.set_road_lanes(3, 3);
        assert_eq!(sim.road_lanes, Lanes::default());
        sim.set_road_lanes(1, 0);
        assert_eq!(sim.road_lanes, Lanes::one_way(1));

        let mut sim = demo_sim();
        sim.set_road_lanes(3, 3);
        let before = sim.world.graph().live_segments().count();
        assert!(sim.grid_build(800.0, 280.0, 960.0, 440.0, 80.0, 6.0, true, 70.0 / 3.6));
        let graph = sim.world.graph();
        let wide = graph
            .live_segments()
            .filter(|&segment| graph.segment(segment).lanes() == Lanes::two_way(3))
            .count();
        assert!(wide >= graph.live_segments().count() - before, "{wide}");
    }

    #[test]
    fn the_game_starts_in_a_hamlet_and_buildings_are_put_up_and_pulled_down() {
        assert_eq!(shapes(&Sim::new().lanes(), 1, 0), 0);
        let mut sim = hamlet_sim();
        assert_eq!(shapes(&sim.lanes(), 1, 0), 10);
        assert_eq!(sim.buildings().len(), 0);
        let homes = sim.deck_counts()[0];
        assert!(homes >= 4);

        assert_eq!(model_count(), 16);
        assert_eq!(
            (model_name(15), model_kind(15)),
            ("Steel mill".to_string(), 3)
        );
        assert!(model_facts(15).contains("Iron ore → Steel"));
        assert_eq!(model_key(12), "fishing_harbour");
        assert!(set_tuning("levels", "{}").contains("missing field"));
        assert_eq!(freight_load_time(3), 40.0);
        assert_eq!(model_size(15), [72.0, 52.0]);
        assert_eq!(model_name(16), "");

        assert_eq!(road_type_count(), 9);
        assert_eq!(road_group_count(), 3);
        assert_eq!(
            (road_type_name(1), road_type_group(1), road_type_speed(1)),
            ("Avenue".to_string(), 0, 50)
        );
        assert_eq!(road_type_lanes(1), [2, 2]);
        assert_eq!((road_type_group(5), road_type_lanes(5)), (1, vec![2, 0]));
        assert_eq!(road_group_name(1), "One-way");
        let kind = |road| (road_type_name(road), road_type_speed(road));
        assert_eq!(road_group_name(2), "Out of town");
        assert_eq!(kind(7), ("Country road".to_string(), 90));
        assert_eq!(kind(8), ("Motorway".to_string(), 120));
        assert_eq!((road_type_group(8), road_type_lanes(8)), (2, vec![2, 0]));
        assert_eq!(road_type_name(9), "");
        assert_eq!(kind(3), ("One-way street".to_string(), 30));
        assert_eq!(kind(4), ("Slip road".to_string(), 50));
        assert_eq!(road_type_lanes(4), road_type_lanes(3));
        assert_eq!(road_type_group(4), 1);

        let (x, y) = (120.0, 520.0);
        let preview = sim.build_preview(x, y, 0);
        assert_eq!(preview.len(), 6);
        assert_eq!((preview[3], preview[4], preview[5]), (24.0, 20.0, 1.0));
        assert_eq!(sim.build_note(), "");
        assert!(sim.build_place(x, y, 0));
        assert_eq!(sim.deck_counts()[0], homes - 1);
        assert_eq!(sim.build_preview(x, y, 0)[5], 0.0);
        assert_eq!(sim.build_note(), "Something stands here already.");
        assert!(!sim.build_place(x, y, 0));
        assert!(sim.build_preview(700.0, 100.0, 0).is_empty());
        assert_eq!(sim.build_note(), "Put it beside a road.");
        assert!(sim.build_end() && !sim.build_end());
        assert_eq!(sim.buildings().len(), 6);
        let there = sim.building_at(preview[0], preview[1]);
        assert_eq!(there[..5], preview[..5]);
        assert_eq!(there[5], 0.0);

        assert!(sim.demolish_building(preview[0], preview[1]));
        assert!(!sim.demolish_building(preview[0], preview[1]));
        assert_eq!(sim.buildings().len(), 0);
        assert_eq!(sim.deck_counts()[0], homes);
        assert!(sim.undo());
        assert_eq!(sim.buildings().len(), 6);
        assert_eq!(sim.deck_counts()[0], homes - 1);
        assert!(sim.undo() && !sim.undo());
        assert_eq!(sim.buildings().len(), 0);
        assert!(sim.redo() && sim.redo() && !sim.redo());
        assert_eq!(sim.buildings().len(), 0);
    }

    #[test]
    fn frame_has_one_row_per_vehicle_and_remembers_the_previous_position() {
        let mut sim = demo_sim();
        let mut moved = 0;
        for _ in 0..3000 {
            let before = positions(&sim);
            sim.step();
            assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);

            let rows = sim.frame.as_chunks::<FLOATS_PER_VEHICLE>().0;
            for (id, row) in ids(&sim).into_iter().zip(rows) {
                let (now, previous) = ((row[0], row[1]), (row[2], row[3]));
                match before.get(&id) {
                    Some(&was) => {
                        assert_eq!(previous, was, "vehicle {id:?} at {} s", sim.time());
                        moved += (now != previous) as u32;
                    }
                    None => assert_eq!(previous, now, "new vehicle {id:?}"),
                }
            }
        }
        assert!(moved > 10_000, "vehicles barely moved: {moved}");
    }

    #[test]
    fn building_and_undoing_while_traffic_runs_keeps_the_frame_in_step() {
        let mut sim = demo_sim();
        for _ in 0..600 {
            sim.step();
        }
        // A new street across the middle of the town, corner to corner of a
        // block, crossing nothing.
        let (reach, speed) = (6.0, 8.0);
        sim.road_preview(150.0, 150.0, reach, true, false, 8.0);
        assert_eq!(sim.preview_marks(), [150.0, 150.0, MARK_JUNCTION]);
        assert!(!sim.road_click(150.0, 150.0, reach, true, false, speed));
        sim.road_preview(300.0, 300.0, reach, true, false, 8.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(
            sim.preview_note().starts_with("212 m"),
            "{}",
            sim.preview_note()
        );
        assert!(sim.road_click(300.0, 300.0, reach, true, false, speed));
        assert!(!sim.road_drawing());
        let changes = sim.road_changes();
        // It is labelled as new, half way along.
        let label = sim.new_roads();
        assert_eq!(label.len(), 3);
        assert!(Vec2::new(label[0], label[1]).distance(Vec2::splat(225.0)) < 1.0);
        let nobody = "Unused yet. Drivers switch for a saving over 2%.";
        assert_eq!(sim.new_road_notes(), [nobody]);

        // Then one that cuts streets in two under the traffic on them.
        assert!(!sim.road_click(75.0, 200.0, reach, true, false, speed));
        sim.road_preview(680.0, 200.0, reach, true, false, 8.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(sim.road_click(680.0, 200.0, reach, true, false, speed));
        assert!(sim.road_changes() > changes);
        // A road of its own. The streets it cut are not new, but the first
        // road, which it cut, is still all of the first.
        assert_eq!(sim.new_roads().len(), 6);
        assert_eq!(sim.new_road_notes(), [nobody, nobody]);
        let new = sim.town.new_roads(sim.world.graph(), sim.world.tick());
        let cut = |x: f32, y: f32| SegmentId(sim.road_at(x, y, reach) as u32);
        assert!(new[0].roads.contains(&cut(160.0, 160.0)));
        assert!(new[0].roads.contains(&cut(250.0, 250.0)));
        assert!(new[1].roads.contains(&cut(500.0, 200.0)));
        let graph = sim.world.graph();
        let middles = |road: &town::NewRoad| -> Vec<Vec2> {
            (road.roads.iter())
                .filter(|&&piece| graph.segment_is_live(piece))
                .map(|&piece| graph.segment(piece).centre.middle())
                .collect()
        };
        assert!(
            middles(&new[0])
                .iter()
                .all(|middle| (middle.x - middle.y).abs() < 1.0)
        );
        assert!(
            middles(&new[1])
                .iter()
                .all(|middle| (middle.y - 200.0).abs() < 1.0)
        );
        for _ in 0..600 {
            sim.step();
            assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);
        }
        let road = sim.road_at(200.0, 200.0, reach);
        assert!(road >= 0);
        sim.demolish(road as u32);
        assert!(sim.undo() && sim.undo() && sim.undo());
        assert!(!sim.can_undo() && sim.can_redo());
        let mut most_cars = 0;
        for _ in 0..600 {
            sim.step();
            assert_eq!(sim.frame.len(), sim.vehicle_count() * FLOATS_PER_VEHICLE);
            most_cars = most_cars.max(sim.vehicle_count());
        }
        assert!(most_cars > 0);
    }

    #[test]
    fn roads_and_buildings_are_undone_in_the_order_they_were_changed() {
        let mut sim = demo_sim();
        assert!(!sim.can_undo());
        let buildings = sim.buildings();
        assert!(
            buildings.len() / 4 > 50,
            "{} buildings",
            buildings.len() / 4
        );

        // A café on the ring road, a road built, and a row of cottages in
        // one stroke.
        assert!(sim.build_place(40.0, -20.0, 3) && sim.build_end());
        let with_cafe = sim.buildings();
        assert!(!sim.road_click(850.0, 300.0, 6.0, true, false, 8.0));
        assert!(sim.road_click(850.0, 550.0, 6.0, true, false, 8.0));
        sim.road_stop();
        let roads = sim.roads();
        for place in 0..8 {
            sim.build_place(834.0, 320.0 + 30.0 * place as f32, 0);
        }
        assert!(sim.build_end());
        let with_row = sim.buildings();
        assert!(with_row.len() >= with_cafe.len() + 3 * 4);
        // A stroke that builds nothing leaves nothing to undo.
        assert!(!sim.build_place(-500.0, -500.0, 0) && !sim.build_end());

        assert!(sim.undo());
        assert_eq!(sim.buildings(), with_cafe);
        assert_eq!(sim.roads(), roads);
        assert!(sim.undo());
        assert_ne!(sim.roads(), roads);
        assert_eq!(sim.buildings(), with_cafe);
        assert!(sim.undo() && !sim.undo());
        assert_eq!(sim.buildings(), buildings);
        assert!(sim.redo() && sim.redo() && sim.redo() && !sim.redo());
        assert_eq!(sim.roads(), roads);
        assert_eq!(sim.buildings().len(), with_row.len());
    }

    #[test]
    fn a_grid_and_a_parallel_road_are_previewed_built_and_undone_in_one_step() {
        let mut sim = demo_sim();
        let roads = sim.roads();
        // Out to the east of the town.
        sim.grid_preview(800.0, 280.0, 920.0, 400.0, 40.0, 6.0, true, 8.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(sim.preview_note().starts_with("3 × 3 blocks of 40 m · "));
        assert_eq!(shapes(&sim.preview_lines(), 1, 0), 8);
        assert!(sim.grid_build(800.0, 280.0, 920.0, 400.0, 40.0, 6.0, true, 8.0));
        let with_grid = sim.roads();
        assert!(sim.undo());
        assert_eq!(sim.roads(), roads);
        assert!(!sim.can_undo());
        assert!(sim.redo());
        assert_eq!(sim.roads(), with_grid);

        // Beside the north side of the ring road, outside the town.
        sim.parallel_preview(300.0, -30.0, 40.0, 8.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        assert!(sim.preview_note().starts_with("40 m apart · "));
        assert!(sim.parallel_build(300.0, -30.0, 40.0, 8.0));
        assert!(sim.undo());
        assert_eq!(sim.roads(), with_grid);
    }

    /// Where each building stands, in order, to compare towns whose
    /// buildings were put up again in another order.
    fn standing(sim: &Sim) -> Vec<[u32; 6]> {
        let buildings = sim.buildings();
        let mut standing: Vec<[u32; 6]> = (buildings.as_chunks::<6>().0.iter())
            .map(|building| building.map(f32::to_bits))
            .collect();
        standing.sort();
        standing
    }

    /// How many buildings a preview pulls down.
    fn removed(sim: &Sim) -> usize {
        let buildings = sim.preview_buildings();
        let footprints = buildings.as_chunks::<6>().0.iter();
        footprints.filter(|footprint| footprint[5] == 1.0).count()
    }

    #[test]
    fn the_road_tool_shows_the_homes_a_fast_road_would_be_loud_for() {
        let mut sim = demo_sim();
        let noisy = |sim: &mut Sim, forward, kmh: f32| {
            sim.set_road_lanes(forward, forward);
            assert!(!sim.road_click(225.0, 150.0, 6.0, true, false, kmh / 3.6));
            sim.road_preview(225.0, 300.0, 6.0, true, false, kmh / 3.6);
            sim.tool.stop();
            let buildings = sim.preview_buildings();
            let footprints = buildings.as_chunks::<6>().0.iter();
            let count = footprints.filter(|footprint| footprint[5] == 2.0).count();
            (count, sim.preview_note())
        };
        let (count, note) = noisy(&mut sim, 1, 30.0);
        assert_eq!(count, 0, "{note}");
        let (count, note) = noisy(&mut sim, 3, 70.0);
        assert!(count > 0, "{note}");
        assert!(
            note.ends_with(&format!(" · {} made noisy", town::count(count, "home"))),
            "{note}"
        );
    }

    #[test]
    fn a_road_through_homes_shows_them_coming_down_and_undo_brings_them_back() {
        let mut sim = demo_sim();
        let before = standing(&sim);
        let (reach, speed) = (6.0, 8.0);
        // Across a block, through the buildings on its north and south
        // sides.
        assert!(!sim.road_click(225.0, 150.0, reach, true, false, speed));
        sim.road_preview(225.0, 300.0, reach, true, false, speed);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        let removed = removed(&sim);
        assert!(removed >= 2, "{removed} removed");
        let note = sim.preview_note();
        assert!(
            note.ends_with(&format!(" · {removed} buildings removed")),
            "{note}"
        );

        assert!(sim.road_click(225.0, 300.0, reach, true, false, speed));
        let after = standing(&sim);
        assert_eq!(after.len(), before.len() - removed);
        // The town finds nothing more on the road to pull down.
        for _ in 0..10 {
            sim.step();
        }
        assert_eq!(standing(&sim).len(), after.len());

        // One undo takes back the road and the buildings.
        assert!(sim.undo() && !sim.can_undo());
        assert_eq!(standing(&sim), before);
        assert!(sim.redo());
        assert_eq!(standing(&sim), after);
    }

    #[test]
    fn a_grid_over_homes_shows_them_coming_down_and_undo_brings_them_back() {
        let mut sim = demo_sim();
        let before = standing(&sim);
        // One block of the town cut into four.
        let grid = (165.0, 165.0, 285.0, 285.0, 60.0, 6.0, true);
        sim.grid_preview(grid.0, grid.1, grid.2, grid.3, grid.4, grid.5, grid.6, 8.0);
        assert!(sim.preview_buildable(), "{}", sim.preview_note());
        let removed = removed(&sim);
        assert!(removed > 0, "{}", sim.preview_note());
        assert!(sim.grid_build(grid.0, grid.1, grid.2, grid.3, grid.4, grid.5, grid.6, 8.0));
        assert_eq!(standing(&sim).len(), before.len() - removed);
        assert!(sim.undo() && !sim.can_undo());
        assert_eq!(standing(&sim), before);
    }

    #[test]
    fn junction_changes_are_undone_one_at_a_time_in_order_with_road_edits() {
        let mut sim = demo_sim();
        let (reach, speed) = (6.0, 8.0);
        let node = sim.junction_at(150.0, 150.0, reach) as u32;
        let by_hand = |sim: &Sim| sim.light_plan(node).contains(r#""byHand":true"#);
        let phases = |sim: &Sim| sim.light_plan(node).matches(r#""name""#).count();
        // The road from the west into the next junction east.
        let approach = sim.approach_at(280.0, 150.0, reach);
        let (other, road) = (approach[0] as u32, approach[1] as u32);
        let links = sim.junction_links(other);

        sim.set_lights(node, true);
        let worked_out = phases(&sim);
        sim.phase_add(node);
        assert!(by_hand(&sim) && phases(&sim) == worked_out + 1);
        sim.set_sign(other, road, 2);
        assert!(sim.junction_connect(links[0], links[1], false));
        // A road into the junction with lights: the phases set by hand no
        // longer fit, and are worked out again.
        assert!(!sim.road_click(150.0, 150.0, reach, true, false, speed));
        assert!(sim.road_click(300.0, 300.0, reach, true, false, speed));
        assert!(!by_hand(&sim));
        // Setting what is there already is no change to undo.
        let changes = sim.done.len();
        sim.set_sign(other, road, 2);
        assert_eq!(sim.done.len(), changes);

        // The road, and the phases set by hand fit again.
        assert!(sim.undo());
        assert!(by_hand(&sim) && phases(&sim) == worked_out + 1);
        // The connection.
        assert!(sim.undo());
        assert_eq!(sim.junction_links(other), links);
        // The sign.
        assert!(sim.undo());
        assert_eq!(sim.sign_at(other, road), 0);
        // The phase added.
        assert!(sim.undo());
        assert!(!by_hand(&sim) && phases(&sim) == worked_out);
        // The lights.
        assert!(sim.undo());
        assert!(!sim.has_lights(node) && !sim.can_undo());

        for _ in 0..5 {
            assert!(sim.redo());
        }
        assert!(!sim.can_redo());
        assert!(sim.has_lights(node) && sim.sign_at(other, road) == 2);
        assert_ne!(sim.junction_links(other), links);
        assert!(!by_hand(&sim));
    }

    #[test]
    fn a_car_or_a_home_can_be_picked_and_tells_about_its_person() {
        let mut sim = demo_sim();
        assert!(sim.clock().starts_with("Day 1, 06:00"), "{}", sim.clock());
        assert!(sim.town_status().contains(" people · "));
        assert_eq!(sim.inspect(), "");
        while sim.vehicle_count() == 0 {
            sim.step();
        }
        let (x, y) = (sim.frame[0], sim.frame[1]);
        assert!(sim.pick(x, y, 3.0));
        let told = sim.inspect();
        assert!(told.contains("Driving to "), "{told}");
        let route = sim.inspect_route();
        assert!(route.len() >= 4);
        assert!((route[0] - x).abs() < 0.01 && (route[1] - y).abs() < 0.01);
        let marks = sim.inspect_marks();
        let here = &marks[marks.len() - 3..];
        assert_eq!(here, [x, y, MARK_HERE]);
        assert_eq!(marks[2], MARK_HOME);

        // Picking their home twice goes on to someone else who lives there,
        // or comes back to them if they live alone.
        let (home_x, home_y) = (marks[0], marks[1]);
        assert!(sim.pick(home_x, home_y, 3.0));
        assert!(sim.pick(home_x, home_y, 3.0));
        assert_ne!(sim.inspect(), "");
        // Open ground: nothing to pick.
        assert!(!sim.pick(-500.0, -500.0, 3.0));
        assert_eq!(sim.inspect(), "");
        assert!(sim.inspect_marks().is_empty() && sim.inspect_route().is_empty());
    }
}
