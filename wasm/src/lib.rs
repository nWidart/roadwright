//! Browser shell around the simulation. Runs a town from a hamlet up, lets
//! the page change its roads and its buildings, and lays out what the page
//! needs to draw in plain float arrays.

use glam::Vec2;
use hecs::Entity;
use sim::budget::Budget;
use sim::catalogue::Area;
use sim::curve::Bezier;
use sim::editor::{self, Options, RoadTool};
use sim::graph::{Lanes, NodeId, SegmentId};
use sim::maps;
use sim::progress::{self, Unlock};
#[cfg(test)]
use sim::roundabout;
use sim::town::{self, Building, Kind, Room, Town};

use sim::vehicle::{Motion, Route};
use sim::world::{JunctionSetup, World};
use wasm_bindgen::prelude::*;

mod arrows;
mod brush;
mod budget;
mod building_hover;
mod buildings;
mod catalogue;
mod clipboard;
mod demand;
mod designs;
mod elevation;
mod forks;
mod hover;
mod inspection;
mod interchanges;
mod junctions;
mod layouts;
mod letters;
mod milestones;
mod preview;
mod queues;
mod reshape;
mod road_tool;
mod saving;
mod scenarios;
mod sidewalks;
mod surfaces;
mod tapers;
mod traffic;
mod transit;
mod upgrades;

pub use arrows::{EXIT_LEFT, EXIT_RIGHT, MERGE_LEFT, MERGE_RIGHT};
pub use catalogue::{
    floats_per_vehicle, freight_load_time, growth_slows_at, growth_stops_at, lane_width,
    model_count, model_facts, model_key, model_kind, model_name, model_placement, model_reach,
    model_size, park_reach, pavement, penalty_label, resource_name, road_group_count,
    road_group_name, road_type_count, road_type_group, road_type_lanes, road_type_name,
    road_type_speed, set_tuning, step_seconds, steps_per_day, vehicle_length,
};
pub use junctions::{LightPlan, TurnLanesPreview};
pub use preview::road_style;
use surfaces::{junction_patches, road_markings};

/// Values in the frame buffer for each vehicle: x, y, previous x, previous y,
/// heading, speed as a fraction of the speed limit, a whole number that
/// stays with the vehicle, to pick its paint by, how high it is, in levels,
/// and its vehicle class (0 car, 1 delivery van, 2 heavy freight truck, 3 bus).
/// Then the previous heading and height, the x and y correction for
/// acceleration and the road grade in levels per metre.
const FLOATS_PER_VEHICLE: usize = 14;

#[derive(Clone, Copy)]
struct Pose {
    parking: Option<(Entity, Entity)>,
    vehicle: Entity,
    velocity: Vec2,
    position: Vec2,
    heading: f32,
    height: f32,
    row: usize,
}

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
const MARKING_SHOULDER: f32 = 5.0;
const MARKING_EDGE: f32 = 6.0;
const MARKING_BUS: f32 = 7.0;
const MARKING_BUS_INK: f32 = 8.0;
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
    Exchange {
        old: (i32, i32),
        new: (i32, i32),
    },
    Areas(sim::town::AreaPlan),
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
    Bus(u32, usize),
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
    interchange_conflicts: Vec<f32>,
    aligned: bool,
    /// Level inherited from a road under the first touch.
    start_level: Option<i8>,
    bus_lanes: Vec<f32>,
    /// The middle of the planned road as x, y pairs.
    line: Vec<f32>,
    /// How high the planned road is at each point of `line`, in levels.
    heights: Vec<f32>,
    /// x, y, kind for each end, crossing and problem.
    marks: Vec<f32>,
    /// Bars and lanes at the kerb, as in `preview_slips`.
    slips: Vec<f32>,
    slip_speeds: Vec<f32>,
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
    styles: Vec<f32>,
    pass_label: &'static str,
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
    /// Models and sidewalks for drawing 3D previews.
    paste_buildings: Vec<f32>,
    plot_designs: Vec<i32>,
    line_sidewalks: Vec<u8>,
    /// What the change costs, in metres of road: see `Sim::preview_cost`.
    cost: i32,
    /// The radius of the planned road, m, if it bends and is long enough to
    /// be a road.
    bend: Option<f32>,
    too_short: bool,
    prompt: bool,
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
    // Invalidates steps running ahead in the worker, including when a
    // change leaves the number of roads and buildings the same.
    edit_revision: u32,
    // Plot values from the last card, tagged with the tick and edit.
    effects: std::cell::RefCell<Option<(u64, u32, Vec<f32>)>>,
    world: World,
    town: Town,
    /// Changes made to roads and buildings, oldest first, and those taken
    /// back.
    done: Vec<Change>,
    undone: Vec<Change>,
    /// Why the building last previewed cannot be built, or empty.
    build_note: String,
    designs: designs::Designs,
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
    last_position: Vec<Option<Pose>>,
    frame: Vec<f32>,
    parking: Vec<(Entity, [f32; 7])>,
    boarding: Vec<transit::Boarding>,
    clipboard: Option<sim::clipboard::Clipboard>,
    tool: RoadTool,
    /// The lanes of the roads the road tool builds.
    road_lanes: Lanes,
    highway_pair: bool,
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
    road_value: Option<(u32, f32)>,
    /// What the grid or parallel road that `shown` shows was worked out
    /// with.
    laid: Option<Laid>,
    /// Paths of the last preview, read by the browser immediately after planning.
    turn_lanes: Option<TurnLanesPreview>,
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

    /// A fresh regular web map. Do not reroll saves or sandbox maps.
    pub fn generated(seed: u32) -> Sim {
        let (graph, town) = maps::generated(seed);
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
            edit_revision: 0,
            effects: Default::default(),
            designs: designs::Designs::new(&town),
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
            parking: Vec::new(),
            boarding: Vec::new(),
            clipboard: None,
            tool: RoadTool::default(),
            road_lanes: Lanes::default(),
            highway_pair: false,
            road_level: 0,
            road_flipped: false,
            slip_lane: true,
            road_held: false,
            road_hold: FIRST_HOLD,
            road_curve_mode: 1,
            shown: Shown::default(),
            road_value: None,
            laid: None,
            turn_lanes: None,
        }
    }

    pub fn town_pins(&self) -> String {
        self.town.town_pins().to_string()
    }

    pub fn area_report(&self) -> String {
        self.town.planning_report(&self.world).to_string()
    }
    pub fn set_areas(&mut self, data: &str) -> String {
        match self.town.set_areas(data) {
            Ok(()) => {
                self.edit_revision += 1;
                String::new()
            }
            Err(reason) => reason.into(),
        }
    }

    /// Number of changes made by the player, independent of the clock.
    pub fn edit_revision(&self) -> u32 {
        self.edit_revision
    }

    /// Advance the background copy without drawing it.
    pub fn plan_step(&mut self) -> Vec<u8> {
        self.town.plan_step(&mut self.world)
    }

    /// Apply a worker reply only at the step and revision it belongs to.
    pub fn follow_step(&mut self, revision: u32, choices: &[u8]) -> bool {
        if revision != self.edit_revision || !self.town.follow_step(&mut self.world, choices) {
            return false;
        }
        self.finish_step();
        true
    }

    /// Advances the simulation by `step_seconds()` and rewrites the frame.
    pub fn step(&mut self) {
        self.town.step(&mut self.world);
        self.finish_step();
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
            self.town
                .compare_roads(self.world.tick(), &self.world.graph().segments_at(node));
            self.record(Change::Junction {
                node,
                before: Box::new(before),
                after: Box::new(after),
            });
        }
        result
    }

    /// Makes a change again with `forward`, or takes it back.
    fn make(&mut self, change: &mut Change, forward: bool) -> bool {
        match change {
            Change::Exchange { old, new } => {
                let (give, take) = if forward { (*old, *new) } else { (*new, *old) };
                if !self.town.exchange(&mut self.world, give, take) {
                    self.build_note = "The tile is in use or would cut off another tile.".into();
                    return false;
                }
            }
            Change::Areas(plan) => self.town.swap_areas(plan),
            Change::Reshape(edit) => {
                if let Err(problem) = edit.replay(&mut self.world, &mut self.town, forward) {
                    self.build_note = problem.into();
                    return false;
                }
                self.finish_reshape(edit);
            }
            Change::Roads { buildings } => {
                if !self
                    .town
                    .can_restore_roads(&self.world, forward, *buildings)
                {
                    self.build_note = "A building is in the way of these roads.".into();
                    return false;
                }
                let restored = self.world.restored_roads(forward).to_vec();
                let changed = if forward {
                    self.world.redo()
                } else {
                    self.world.undo()
                };
                if !changed {
                    self.build_note = "Not enough money to restore these roads.".into();
                    return false;
                }
                if forward {
                    self.tool.stop();
                } else {
                    self.tool.step_back(self.world.graph());
                }
                self.end_flip();
                if *buildings {
                    self.make(&mut Change::Buildings, forward);
                }
                self.town.start_comparison();
                self.town.compare_roads(self.world.tick(), &restored);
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
                self.town
                    .compare_roads(self.world.tick(), &self.world.graph().segments_at(*node));
                self.write_frame();
            }
            Change::Priority { on, marks } => {
                self.town.compare_roads(
                    self.world.tick(),
                    &marks.iter().map(|m| m.0).collect::<Vec<_>>(),
                );
                for &(road, before) in marks.iter() {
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
        self.edit_revision += 1;
        self.done.push(change);
        self.undone.clear();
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

    /// Includes stationary buses, which have left the traffic queues.
    pub fn draw_count(&self) -> usize {
        self.frame.len() / FLOATS_PER_VEHICLE
    }

    /// Address in WASM memory of the frame: `floats_per_vehicle()` floats for
    /// each of `draw_count()` vehicles, giving the front bumper's position
    /// after the last step and after the one before. The address and the
    /// memory behind it can change on every call that takes `&mut self`.
    pub fn frame_ptr(&self) -> *const f32 {
        self.frame.as_ptr()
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
        let Some(mut change) = self.done.pop() else {
            return false;
        };
        if !self.make(&mut change, false) {
            self.done.push(change);
            return false;
        }
        self.edit_revision += 1;
        self.undone.push(change);
        true
    }

    /// Makes the change that was last taken back again.
    pub fn redo(&mut self) -> bool {
        let Some(mut change) = self.undone.pop() else {
            return false;
        };
        if !self.make(&mut change, true) {
            self.undone.push(change);
            return false;
        }
        self.edit_revision += 1;
        self.done.push(change);
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    // Keep the last road pose across frames that advance several ticks.
    // Only completed trips turn into a plot. Clearing traffic is not an arrival.
    fn finish_step(&mut self) {
        let now = self.time();
        self.parking
            .retain(|(_, row)| now - row[6] < if row[2] == 0. { 5. } else { 18. });
        for arrival in self.world.arrivals() {
            let Some(pose) = self
                .last_position
                .get(arrival.vehicle.id() as usize)
                .copied()
                .flatten()
                .filter(|p| p.vehicle == arrival.vehicle)
            else {
                continue;
            };
            if let Some((building, paint)) = pose.parking {
                self.parking.push((
                    building,
                    [
                        building.id() as f32,
                        paint.id() as f32,
                        self.frame[pose.row + 8],
                        pose.position.x,
                        pose.position.y,
                        pose.heading,
                        now,
                    ],
                ));
            }
        }
        self.write_frame();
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
            let pace = motion.speed / graph.edge(edge).speed_limit;
            let heading = facing.y.atan2(facing.x);
            let height = graph.lane_height(edge, motion.pos);
            let previous = self.last_position[slot].filter(|p| p.vehicle == id);
            let parking = previous.map_or_else(|| self.town.parking_trip(id), |p| p.parking);
            let pose = Pose {
                parking,
                vehicle: id,
                velocity: facing * motion.speed,
                position: now,
                heading,
                height,
                row: self.frame.len(),
            };
            // A new vehicle may reuse the slot of one that left.
            self.last_position[slot] = Some(pose);
            let last = previous.unwrap_or(pose);
            // Under constant acceleration the offset from a straight blend
            // is (v0 - v1) * dt / 2 times t(1 - t). Limit it to the actual
            // distance travelled in case a driver had to stop early.
            let curve = (last.velocity - pose.velocity) * (sim::world::DT / 2.);
            let curve = if curve.length_squared() > now.distance_squared(last.position) {
                curve.normalize_or_zero() * now.distance(last.position)
            } else {
                curve
            };
            // Use the road under both bumpers so a stopped car stays tilted.
            let length = motion.length();
            let grade = (height - graph.lane_height(edge, motion.pos - length)) / length;
            self.frame.extend([
                now.x,
                now.y,
                last.position.x,
                last.position.y,
                heading,
                pace,
                parking.map_or(id, |(_, paint)| paint).id() as f32,
                height,
                motion.class.code(),
                last.heading,
                last.height,
                curve.x,
                curve.y,
                grade,
            ]);
        }
        drop(vehicles);
        self.draw_boarding_buses(&[]);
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
}

/// The points of a line given as x, y pairs.
fn points(pairs: &[f32]) -> Vec<Vec2> {
    pairs.as_chunks::<2>().0.iter().map(|&p| p.into()).collect()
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

// Native clients link this crate as Rust. Keep raw pointers and JS errors
// on the browser side of the bridge.
impl Sim {
    /// The native map refreshes its pins on Undo and Redo.
    pub fn edit_areas(&mut self, data: &str) -> Result<(), &'static str> {
        let previous = self.town.replace_areas(data)?;
        self.record(Change::Areas(previous));
        Ok(())
    }

    /// One flag per centre line in roads(), in live segment order.
    pub fn one_way_roads(&self) -> Vec<bool> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .map(|id| graph.segment(id).backward.is_empty())
            .collect()
    }

    pub fn tick(&self) -> u64 {
        self.world.tick()
    }

    /// Previous pose and acceleration correction in vehicle_positions order.
    pub fn vehicle_motion(&self) -> Vec<f32> {
        self.frame
            .as_chunks::<FLOATS_PER_VEHICLE>()
            .0
            .iter()
            .flat_map(|row| [row[2], row[3], row[9], row[11], row[12]])
            .collect()
    }

    /// Previous and current heights in metres and grade in metres per metre,
    /// in vehicle_positions order, including buses at stops.
    pub fn vehicle_orbit(&self) -> Vec<f32> {
        let metres = self.level_height();
        self.frame
            .as_chunks::<FLOATS_PER_VEHICLE>()
            .0
            .iter()
            .flat_map(|row| [row[10] * metres, row[7] * metres, row[13] * metres])
            .collect()
    }

    /// Previous and current heights in levels, in vehicle_positions order.
    pub fn vehicle_levels(&self) -> impl Iterator<Item = [f32; 2]> {
        let rows = self.frame.as_chunks::<FLOATS_PER_VEHICLE>().0;
        rows.iter().map(|row| [row[10], row[7]])
    }

    pub fn vehicle_positions(&self) -> Vec<f32> {
        self.frame
            .as_chunks::<FLOATS_PER_VEHICLE>()
            .0
            .iter()
            .flat_map(|row| [row[0], row[1], row[4], row[6], row[8]])
            .collect()
    }
}

#[cfg(test)]
mod tests;
