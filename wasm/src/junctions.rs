//! The junction tool: the connections lane by lane through a junction,
//! traffic lights and their phases, stop and yield signs, priority roads,
//! and roundabouts. Also lays out the lights and signs for drawing.

use glam::Vec2;
use sim::authority;
use sim::catalogue::Area;
use sim::controls::{Phase, Sign, Signal, Stage, can_have_lights, movements_at};
use sim::curve::Path;
use sim::editor;
use sim::graph::{EdgeId, Edit, Graph, LANE_WIDTH, NodeId, SegmentId};
use sim::lanes;
use sim::roundabout;
use sim::turn_lanes;
use wasm_bindgen::prelude::*;

use crate::{Sim, angle, road_unlocks_at};

#[derive(serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LightPlan {
    pub waiting: Vec<u32>,
    pub history: Vec<sim::world::PhaseHistory>,
    pub phase: usize,
    pub stage: Stage,
    pub left: u32,
    pub cycle: u32,
    pub by_hand: bool,
    pub phases: Vec<PlanPhase>,
}

#[derive(serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct PlanPhase {
    pub name: String,
    pub green: u32,
    pub clash: bool,
    pub moves: Vec<(u32, u32, u8)>,
}

/// Kinds of control in `junction_controls`, as the first value of each.
const LIGHT_RED: f32 = 0.0;
const LIGHT_AMBER: f32 = 1.0;
const LIGHT_GREEN: f32 = 2.0;
/// Green, but giving way to those it crosses.
const LIGHT_PERMITTED: f32 = 3.0;
const SIGN_YIELD: f32 = 4.0;
const SIGN_STOP: f32 = 5.0;
const SIGN_PRIORITY: f32 = 6.0;
const SIGN_BUS: f32 = 7.0;

/// The name of the compass point nearest a direction, with y pointing down.
pub(super) fn compass(direction: Vec2) -> &'static str {
    const POINTS: [&str; 8] = [
        "east",
        "south-east",
        "south",
        "south-west",
        "west",
        "north-west",
        "north",
        "north-east",
    ];
    let eighth = (angle(direction) / (std::f32::consts::TAU / 8.0)).round() as i32;
    POINTS[eighth.rem_euclid(8) as usize]
}

/// Where a road comes into `node`: the end of its lane by the kerb, and the
/// direction the traffic in it faces there.
fn way_in(graph: &Graph, node: NodeId, road: SegmentId) -> Option<(Vec2, Vec2)> {
    let segment = graph.segment(road);
    let kerb = segment.edges().find(|&edge| {
        let lane = graph.edge(edge);
        lane.to == node && lane.lane == 0
    })?;
    let lane = graph.edge(kerb);
    let at = lane.lane_end();
    Some((lane.path.point_at(at), lane.path.direction_at(at)))
}

/// Where a sign stands for traffic coming in at `point`, facing `facing`:
/// beside the kerb, just short of the end of the lane.
fn sign_spot(point: Vec2, facing: Vec2) -> Vec2 {
    // With y pointing down, `perp` is the right-hand side.
    point + facing.perp() * (LANE_WIDTH / 2.0 + 1.6) - facing * 1.0
}

fn describe_approach(graph: &Graph, node: NodeId, road: SegmentId) -> Vec<f32> {
    let Some((point, facing)) = way_in(graph, node, road) else {
        return Vec::new();
    };
    let sign = sign_spot(point, facing);
    vec![
        node.0 as f32,
        road.0 as f32,
        point.x,
        point.y,
        angle(facing),
        sign.x,
        sign.y,
    ]
}

fn sign_number(sign: Option<Sign>) -> u32 {
    match sign {
        None => 0,
        Some(Sign::Yield) => 1,
        Some(Sign::Stop) => 2,
    }
}

#[wasm_bindgen]
impl Sim {
    /// The lights and signs to draw, each as kind, x, y and the direction
    /// the traffic it faces is going in, height in levels and lane number
    /// from the kerb (zero for signs). Kinds: 0 red, 1 amber, 2 green and
    /// 3 green that gives way, one for each lane coming into a junction
    /// with lights, at the end of the lane; 4 a yield sign, 5 a stop sign
    /// and 6 a priority road sign, beside the kerb where the road comes in.
    /// A priority road has its sign only where a road gives way to it.
    /// 7 is the F17 sign at a bus lane entrance.
    pub fn junction_controls(&self) -> Vec<f32> {
        let mut out = self.traffic_lamps();
        out.extend(self.road_signs());
        out
    }
}

impl Sim {
    // Only the lamps need an update on each native traffic frame.
    pub fn traffic_lamps(&self) -> Vec<f32> {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let mut out = Vec::new();
        for node in controls.lit(graph) {
            let Some(lights) = controls.lights_now(graph, node, self.world.time()) else {
                continue;
            };
            for &entry in graph.in_edges(node) {
                let kind = match lights.lane_signal(graph, entry) {
                    Signal::Red => LIGHT_RED,
                    Signal::Amber => LIGHT_AMBER,
                    Signal::Green { protected: true } => LIGHT_GREEN,
                    Signal::Green { protected: false } => LIGHT_PERMITTED,
                };
                let lane = graph.edge(entry);
                let at = lane.lane_end();
                let facing = lane.path.direction_at(at);
                let point = lane.path.point_at(at);
                let h = crate::elevation::height_near(graph, lane.segment, point);
                out.extend([kind, point.x, point.y, angle(facing), h, lane.lane as f32]);
            }
        }
        out
    }

    pub fn road_signs(&self) -> Vec<f32> {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let mut out = Vec::new();
        for (node, road, sign) in controls.signs(graph) {
            let Some((point, facing)) = way_in(graph, node, road) else {
                continue;
            };
            let point = sign_spot(point, facing);
            let kind = match sign {
                Sign::Yield => SIGN_YIELD,
                Sign::Stop => SIGN_STOP,
            };
            let h = crate::elevation::height_near(graph, road, point);
            out.extend([kind, point.x, point.y, angle(facing), h, 0.]);
        }
        for road in graph.live_segments() {
            let segment = graph.segment(road);
            for kerb in segment.ways().filter(|&lane| graph.bus_only(lane)) {
                let lane = graph.edge(kerb);
                // Repeat after crossings, but not at seams along a bend.
                if !graph.is_junction(lane.from)
                    && graph.in_edges(lane.from).iter().any(|&entry| {
                        graph.edge(entry).segment != road
                            && graph.bus_only(entry)
                            && graph.turn(entry, kerb).is_some()
                    })
                {
                    continue;
                }
                let at =
                    lane.lane_start() + 5.0_f32.min((lane.lane_end() - lane.lane_start()) / 3.);
                let facing = lane.path.direction_at(at);
                let point = lane.path.point_at(at) + facing.perp() * (LANE_WIDTH / 2. + 1.6);
                out.extend([
                    SIGN_BUS,
                    point.x,
                    point.y,
                    angle(facing),
                    graph.lane_height(kerb, at),
                    0.,
                ]);
            }
            if !controls.is_priority(graph, road) {
                continue;
            }
            for node in [segment.from, segment.to] {
                // Where it leads, a road gives way to it if it does not lead.
                let others_give_way = || {
                    (graph.segments_at(node).into_iter())
                        .any(|other| other != road && !controls.leads(graph, node, other))
                };
                if !controls.leads(graph, node, road) || !others_give_way() {
                    continue;
                }
                if let Some((point, facing)) = way_in(graph, node, road) {
                    let point = sign_spot(point, facing);
                    let h = crate::elevation::height_near(graph, road, point);
                    out.extend([SIGN_PRIORITY, point.x, point.y, angle(facing), h, 0.]);
                }
            }
        }
        out
    }
}

#[wasm_bindgen]
impl Sim {
    /// The roads that make up the road `road` is part of, from end to end,
    /// as the priority road tool marks them all at once.
    pub fn priority_road(&self, road: u32) -> Vec<u32> {
        let graph = self.world.graph();
        if !graph.segment_is_live(SegmentId(road)) {
            return Vec::new();
        }
        let pieces = authority::road_through(graph, SegmentId(road), |_| true);
        pieces.into_iter().map(|piece| piece.0).collect()
    }

    /// Whether `road` is marked as a priority road.
    pub fn is_priority(&self, road: u32) -> bool {
        let graph = self.world.graph();
        (self.world.controls()).is_priority(graph, SegmentId(road))
    }

    /// Marks the road that `road` is part of, from end to end, as a
    /// priority road, or takes the mark off, as one change to undo.
    pub fn set_priority_road(&mut self, road: u32, on: bool) {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        if !graph.segment_is_live(SegmentId(road)) {
            return;
        }
        let pieces = authority::road_through(graph, SegmentId(road), |_| true);
        let marks: Vec<_> = (pieces.into_iter())
            .map(|piece| (piece, controls.priority_mark(piece)))
            .filter(|&(_, before)| before != Some(on))
            .collect();
        if marks.is_empty() {
            return;
        }
        let mut change = crate::Change::Priority { on, marks };
        self.make(&mut change, true);
        self.record(change);
    }

    /// The junction within `reach` metres of a point that the junction
    /// panel can change: one where three or more roads meet, or where the
    /// lanes of a road in could go more than one way. Else -1.
    pub fn junction_at(&self, x: f32, y: f32, reach: f32) -> i32 {
        let graph = self.world.graph();
        match editor::roomy_anchor(graph, Vec2::new(x, y), reach) {
            editor::Anchor::Node(node) if self.editable_junction(node.0) => node.0 as i32,
            _ => -1,
        }
    }

    /// Count slow vehicles that plan to cross this junction. Those pulling
    /// into a driveway before the junction do not belong in its queue.
    pub fn junction_demand(&self, node: u32, picked: i32) -> String {
        let graph = self.world.graph();
        let node = NodeId(node);
        if !graph.node_is_live(node) {
            return String::new();
        }
        let mut queues = std::collections::BTreeMap::new();
        let mut flow = 0.0;
        for &edge in graph.in_edges(node) {
            queues.insert(graph.edge(edge).segment, 0);
            flow += self.world.flow(edge);
        }
        let mut turns = [0; 4];
        for (route, motion) in self
            .world
            .entities()
            .query::<(&crate::Route, &crate::Motion)>()
            .iter()
        {
            let lane = graph.edge(route.edge());
            if lane.to != node {
                continue;
            }
            let Some(exit) = route.next() else {
                continue;
            };
            if motion.speed < 1.0 {
                *queues.entry(lane.segment).or_default() += 1;
            }
            if picked < 0 || route.edge().0 as i32 == picked {
                turns[self.lane_turning(route.edge().0, exit.0) as usize] += 1;
            }
        }
        let waiting = queues
            .iter()
            .map(|(&road, n)| format!("{} {n}", compass(graph.segment(road).direction_from(node))))
            .collect::<Vec<_>>()
            .join(" · ");
        let lost: f32 = graph
            .in_edges(node)
            .iter()
            .map(|&e| self.world.flow(e) * self.world.remembered_delay(e))
            .sum();
        let delay = if flow > 0.01 {
            format!("{:.1} s mean delay", lost / flow)
        } else {
            "delay pending".to_string()
        };
        let scope = if picked < 0 {
            "Approaching"
        } else {
            "Picked lane"
        };
        let [back, left, ahead, right] = turns;
        format!(
            "{flow:.1} vehicles/min · {delay}\nWaiting · {waiting}\n{scope} · ← {left} ↑ {ahead} → {right} ↩ {back}"
        )
    }

    /// Motorway junctions keep their own controls, including ramp yields.
    pub fn motorway_at(&self, node: u32) -> bool {
        self.world.graph().motorway_at(NodeId(node))
    }

    /// Whether ordinary junction lights can go here.
    pub fn can_have_lights(&self, node: u32) -> bool {
        can_have_lights(self.world.graph(), NodeId(node))
    }

    /// The lanes at a junction, for drawing it: for each lane in or out,
    /// the lane, 1 if it comes in or 0 if it goes out, x, y from the node
    /// where it meets the junction, the direction x, y its traffic goes
    /// there, its road, its place across the road from the kerb out, and
    /// how many lanes go that way on the road. Empty if the node is gone.
    pub fn junction_schematic(&self, node: u32) -> Vec<f32> {
        let graph = self.world.graph();
        let node = NodeId(node);
        if !graph.node_is_live(node) {
            return Vec::new();
        }
        let centre = graph.node(node).pos;
        let ends = (graph.in_edges(node).iter().map(|&lane| (lane, true)))
            .chain(graph.out_edges(node).iter().map(|&lane| (lane, false)));
        ends.flat_map(|(lane, coming_in)| {
            let edge = graph.edge(lane);
            let at = if coming_in {
                edge.lane_end()
            } else {
                edge.lane_start()
            };
            let (point, direction) = (edge.path.point_at(at) - centre, edge.path.direction_at(at));
            let flag = if coming_in { 1.0 } else { 0.0 };
            let beside = graph.lanes_beside(lane);
            let across = beside.iter().position(|&other| other == lane).unwrap_or(0);
            [
                lane.0 as f32,
                flag,
                point.x,
                point.y,
                direction.x,
                direction.y,
                edge.segment.0 as f32,
                across as f32,
                beside.len() as f32,
            ]
        })
        .collect()
    }

    /// Every connection through a junction, as pairs of the lane in and the
    /// lane out.
    pub fn junction_links(&self, node: u32) -> Vec<u32> {
        let graph = self.world.graph();
        let node = NodeId(node);
        if !graph.node_is_live(node) {
            return Vec::new();
        }
        (movements_at(graph, node).into_iter())
            .flat_map(|m| [m.entry.0, m.exit.0])
            .collect()
    }

    /// The turns at a junction that the rule leaves out, though drivers
    /// could expect them, as the lane in, the lane out and the angle
    /// between the two roads in degrees, for each. Join the two lanes with
    /// `junction_connect` to allow the turn. Nothing where the player chose
    /// the connections: those stand.
    pub fn junction_cut_off(&self, node: u32) -> Vec<f32> {
        let graph = self.world.graph();
        let node = NodeId(node);
        if !graph.node_is_live(node) {
            return Vec::new();
        }
        (lanes::cut_off(graph, node).into_iter())
            .flat_map(|cut| [cut.entry.0 as f32, cut.exit.0 as f32, cut.degrees])
            .collect()
    }

    /// Which way the turn from lane `entry` into lane `exit` goes: 0 back
    /// along the road it came by, 1 left, 2 ahead, 3 right. 0 too if a
    /// lane is gone.
    pub fn lane_turning(&self, entry: u32, exit: u32) -> u32 {
        let graph = self.world.graph();
        if !graph.edge_is_live(EdgeId(entry)) || !graph.edge_is_live(EdgeId(exit)) {
            return 0;
        }
        match lanes::turning(graph, EdgeId(entry), EdgeId(exit)) {
            lanes::Turning::Back => 0,
            lanes::Turning::Left => 1,
            lanes::Turning::Ahead => 2,
            lanes::Turning::Right => 3,
        }
    }

    /// Joins lane `entry` to lane `exit` through their junction, or with
    /// `on` false parts them. Returns whether it did: the last way out of a
    /// road cannot be parted.
    pub fn junction_connect(&mut self, entry: u32, exit: u32, on: bool) -> bool {
        let graph = self.world.graph();
        if !graph.edge_is_live(EdgeId(entry)) || !graph.edge_is_live(EdgeId(exit)) {
            return false;
        }
        let node = graph.edge(EdgeId(entry)).to;
        let done = self.changing_junction(node, |sim| {
            sim.world.connect(EdgeId(entry), EdgeId(exit), on)
        });
        self.write_frame();
        done
    }

    /// Whether a junction is as the game makes it: lanes joined by the
    /// rule, with no arrows, connections, lights or signs.
    pub fn junction_is_default(&self, node: u32) -> bool {
        self.world.junction_is_default(NodeId(node))
    }

    /// Takes a junction back to how the game makes it.
    pub fn junction_reset(&mut self, node: u32) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.reset_junction(node));
        self.write_frame();
    }

    /// An empty array for a junction outside a ring.
    #[wasm_bindgen(js_name = ring_centre)]
    pub fn ring_position(&self, node: u32) -> Vec<f32> {
        self.ring_centre(node)
            .map_or_else(Vec::new, |(x, y)| vec![x, y])
    }

    /// x, y of a node.
    pub fn node_position(&self, node: u32) -> Vec<f32> {
        self.world
            .graph()
            .node(NodeId(node))
            .pos
            .to_array()
            .to_vec()
    }

    /// The road coming into a junction nearest a point within `reach`
    /// metres, on the half of the road nearer the junction: the node, the
    /// road, then x, y and the direction of the traffic where it comes in,
    /// then x, y of where a sign there stands. Empty if there is none.
    pub fn approach_at(&self, x: f32, y: f32, reach: f32) -> Vec<f32> {
        let graph = self.world.graph();
        let Some((road, along)) = graph.nearest_segment(Vec2::new(x, y), reach) else {
            return Vec::new();
        };
        let segment = graph.segment(road);
        let node = if along < segment.centre.length() / 2.0 {
            segment.from
        } else {
            segment.to
        };
        if graph.segments_at(node).len() < 2 {
            return Vec::new();
        }
        describe_approach(graph, node, road)
    }

    /// The player picked the face of a sign. Its post can be nearer a
    /// different road, or outside the pointer's reach at high zoom.
    pub fn approach_at_post(&self, x: f32, y: f32) -> Vec<f32> {
        let graph = self.world.graph();
        for (node, road, _) in self.world.controls().signs(graph) {
            if let Some((point, facing)) = way_in(graph, node, road)
                && sign_spot(point, facing) == Vec2::new(x, y)
            {
                return describe_approach(graph, node, road);
            }
        }
        Vec::new()
    }

    /// The sign where `road` comes into `node`: 0 none, 1 yield, 2 stop.
    pub fn sign_at(&self, node: u32, road: u32) -> u32 {
        let graph = self.world.graph();
        sign_number(
            self.world
                .controls()
                .sign(graph, NodeId(node), SegmentId(road)),
        )
    }

    /// Puts up a sign where `road` comes into `node`: 0 none, 1 yield,
    /// 2 stop.
    pub fn set_sign(&mut self, node: u32, road: u32, sign: u32) {
        if self.motorway_at(node) {
            return;
        }
        let sign = match sign {
            1 => Some(Sign::Yield),
            2 => Some(Sign::Stop),
            _ => None,
        };
        let node = NodeId(node);
        self.changing_junction(node, |sim| {
            (sim.world.controls_mut()).set_sign(node, SegmentId(road), sign)
        });
    }

    /// Whether there are lights at a node.
    pub fn has_lights(&self, node: u32) -> bool {
        self.world
            .controls()
            .has_lights(self.world.graph(), NodeId(node))
    }

    /// Puts up lights at a node, or takes them down.
    pub fn set_lights(&mut self, node: u32, on: bool) {
        if on && !self.can_have_lights(node) {
            return;
        }
        let (node, time) = (NodeId(node), self.world.time());
        self.changing_junction(node, |sim| sim.world.set_lights(node, on, time));
    }

    /// The lights at a node as JSON: `phase`, the one that has or last had
    /// green; `stage`, green, amber or red; `left`, its seconds left;
    /// `cycle`, the seconds of the whole cycle; `byHand`, whether the
    /// player set the phases out; and `phases`, each with `name`, what goes;
    /// `green`, its seconds of green; `clash`, whether it lets movements
    /// cross that drivers do not expect to; and `moves`, the movements on
    /// green as the lane in, the lane out and 1 if protected or 0 if they
    /// give way. `waiting` and `history` follow the same phase order.
    /// The history gives peak vehicles and counts of steps sampled,
    /// green and used. Empty string without lights.
    pub fn light_plan(&self, node: u32) -> String {
        self.light_program(node)
            .map(|plan| serde_json::to_string(&plan).unwrap())
            .unwrap_or_default()
    }
}

impl Sim {
    /// The phone needs the ring and its connections as numbers. Check the
    /// same trial for both the price and buildings, even in free build.
    pub fn checked_roundabout(
        &self,
        x: f32,
        y: f32,
        reach: f32,
        size: usize,
    ) -> (roundabout::Plan, i32, Option<String>) {
        let plan = self.ring_plan(x, y, reach, size);
        if let Some(problem) = plan.problem {
            return (plan, 0, Some(problem.into()));
        }
        let mut trial = if plan.arms.is_empty() {
            Graph::new()
        } else {
            self.world.graph().clone()
        };
        let (edit, _) = roundabout::build(&mut trial, &plan);
        if self.town.hits_building(&trial, &edit) {
            return (
                plan,
                0,
                Some("A building is in the way of the roundabout".into()),
            );
        }
        let cost = self.world.budget().price(sim::budget::cost(&trial, &edit));
        (plan, cost, self.too_dear(cost))
    }

    /// Native placement checks for demolition on the same trial that
    /// supplies the lane paths. Buildings can change without a road edit.
    pub fn checked_turn_lanes(&self, x: f32, y: f32, reach: f32, shape: usize) -> TurnLanesPreview {
        let graph = self.world.graph();
        let plan = turn_lanes::plan(graph, Vec2::new(x, y), reach, lanes_shape(shape));
        let mut preview = TurnLanesPreview::of(graph, &plan, &self.town);
        preview.cost = self.world.budget().price(preview.cost);
        if preview.note.is_ok()
            && let Some(why) = self.too_dear(preview.cost)
        {
            preview.note = Err(why);
        }
        preview
    }

    /// Find the centre from a live ring arc, even when the player
    /// selected an entrance instead of tapping inside the circle.
    pub fn ring_centre(&self, id: u32) -> Option<(f32, f32)> {
        let graph = self.world.graph();
        let node = NodeId(id);
        if !graph.node_is_live(node) {
            return None;
        }
        graph.segments_at(node).into_iter().find_map(|road| {
            let arc = graph.segment(road).curve.as_arc()?;
            roundabout::is_ring(graph, road).then(|| (arc.centre().x, arc.centre().y))
        })
    }

    pub fn editable_junction(&self, id: u32) -> bool {
        let graph = self.world.graph();
        let node = NodeId(id);
        graph.node_is_live(node)
            && (graph.is_junction(node)
                || graph
                    .in_edges(node)
                    .iter()
                    .any(|&lane| lanes::has_choice(graph, lane)))
    }

    pub fn junction_targets(&self) -> impl Iterator<Item = (u32, f32, f32, u8)> + '_ {
        let graph = self.world.graph();
        graph
            .live_nodes()
            .filter(|n| self.editable_junction(n.0))
            .map(|n| {
                let at = graph.node(n);
                (n.0, at.pos.x, at.pos.y, at.level as u8)
            })
    }

    pub fn light_program(&self, node: u32) -> Option<LightPlan> {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let node = NodeId(node);
        if !controls.has_lights(graph, node) {
            return None;
        }
        let (phases, phase, stage, left) = match controls.lights_now(graph, node, self.world.time())
        {
            Some(now) => (now.phases, now.phase, now.stage, now.left.ceil() as u32),
            // No phases left, or none with any length.
            None => (controls.phases(graph, node), 0, Stage::AllRed, 0),
        };
        let cycle: f32 = phases.iter().map(Phase::length).sum();
        // Keep counts separate from the plan so a changing queue never
        // replaces the controls under the player's pointer.
        let mut waiting = Vec::new();
        self.world.phase_queues(node, &phases, &mut waiting);
        let history: Vec<_> = (0..phases.len())
            .map(|index| self.world.phase_history(node, index))
            .collect();
        let phases = phases
            .iter()
            .enumerate()
            .map(|(at, phase)| {
                let mut from: Vec<&str> = (phase.roads.iter())
                    .map(|&road| compass(graph.segment(road).direction_from(node)))
                    .collect();
                from.sort();
                from.dedup();
                let name = match (from.is_empty(), phase.key.left_turns) {
                    (true, _) => format!("Phase {}: all red", at + 1),
                    (false, true) => format!("Left turns from the {}", from.join(" and ")),
                    (false, false) => format!("From the {}", from.join(" and ")),
                };
                PlanPhase {
                    name,
                    green: phase.green.round_ties_even() as u32,
                    clash: phase.clash,
                    moves: phase
                        .movements
                        .iter()
                        .map(|(m, protected)| (m.entry.0, m.exit.0, u8::from(*protected)))
                        .collect(),
                }
            })
            .collect();
        Some(LightPlan {
            waiting,
            history,
            phase,
            stage,
            left,
            cycle: cycle.round_ties_even() as u32,
            by_hand: controls.phases_by_hand(graph, node),
            phases,
        })
    }
}

#[wasm_bindgen]
impl Sim {
    /// Sets the seconds of green of one phase of the lights at a node.
    pub fn set_phase_green(&mut self, node: u32, phase: usize, seconds: f32) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.set_phase_green(node, phase, seconds));
    }

    /// Gives every way out of `lane` green in phase `index` of the lights
    /// at its end, or red if any had green.
    pub fn phase_toggle_lane(&mut self, index: usize, lane: u32) {
        if !self.world.graph().edge_is_live(EdgeId(lane)) {
            return;
        }
        let node = self.world.graph().edge(EdgeId(lane)).to;
        self.changing_junction(node, |sim| {
            sim.world.toggle_lane_in_phase(index, EdgeId(lane))
        });
    }

    /// Moves phase `index` of the lights at `node` one place earlier with
    /// `by` -1, or later with 1.
    pub fn phase_move(&mut self, node: u32, index: usize, by: i32) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.move_phase(node, index, by as isize));
    }

    /// Takes phase `index` out of the lights at `node`.
    pub fn phase_remove(&mut self, node: u32, index: usize) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.remove_phase(node, index));
    }

    /// Adds a phase at the end of the lights at `node`, red all round.
    pub fn phase_add(&mut self, node: u32) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.add_phase(node));
    }

    /// Goes back to phases worked out from the roads at `node`.
    pub fn phases_work_out(&mut self, node: u32) {
        let node = NodeId(node);
        self.changing_junction(node, |sim| sim.world.work_out_phases(node));
    }

    /// The number of the City Level at which roundabouts of `size`, by its
    /// number in `roundabout::Size::ALL`, unlock, or 0 if they can be built
    /// from the start: as roads with the lanes of their ring.
    pub fn roundabout_unlocks_at(&self, size: usize) -> u32 {
        road_unlocks_at(ring_size(size).lanes(), Area::Town)
    }

    /// The roundabout of `size` that a click at a point asks for. One of a
    /// size not yet unlocked cannot be built.
    fn ring_plan(&self, x: f32, y: f32, reach: f32, size: usize) -> roundabout::Plan {
        let mut plan =
            roundabout::plan(self.world.graph(), Vec2::new(x, y), reach, ring_size(size));
        if !self.lanes_unlocked(plan.size.lanes()) {
            plan.problem = Some("This roundabout is not unlocked yet");
        }
        plan
    }

    /// The roundabout of `size`, by its number in `roundabout::Size::ALL`,
    /// that a click at a point would build, tab separated: x, y
    /// of its centre, the radius of its middle, the width of the ring, 1 if
    /// it can be built or 0
    /// if not, why not or what it goes round, then what it costs in metres
    /// of road, as `preview_cost` gives it: 0 if it has a problem. Then x,
    /// y of each place where a road meets the ring.
    pub fn roundabout_preview(&mut self, x: f32, y: f32, reach: f32, size: usize) -> String {
        let (plan, cost, problem) = self.checked_roundabout(x, y, reach, size);
        let size = format!("{:.0} m across", 2.0 * plan.radius);
        let buildable = u8::from(problem.is_none());
        let note = problem.unwrap_or_else(|| match plan.at {
            editor::Anchor::Node(_) => format!("Roundabout here · {size}"),
            editor::Anchor::Road { .. } => format!("Roundabout on this road · {size}"),
            editor::Anchor::Free(_) => format!("Roundabout · {size}"),
        });
        let Vec2 { x, y } = plan.centre;
        let width = plan.size.lanes().width();
        let mut preview = format!(
            "{x}\t{y}\t{}\t{width}\t{buildable}\t{note}\t{cost}",
            plan.radius
        );
        for meet in plan.meets() {
            preview += &format!("\t{}\t{}", meet.x, meet.y);
        }
        preview
    }

    /// Builds a roundabout of `size` at a point, with yield signs where
    /// roads come into it. Returns whether it was built.
    pub fn roundabout_build(&mut self, x: f32, y: f32, reach: f32, size: usize) -> bool {
        let (plan, _, problem) = self.checked_roundabout(x, y, reach, size);
        if problem.is_some() {
            return false;
        }
        self.building(|sim| {
            // Not built if the budget does not cover it.
            let entries = (sim.world).try_edit(|graph| roundabout::build(graph, &plan));
            for &(node, road) in entries.iter().flatten() {
                (sim.world.controls_mut()).set_sign(node, road, Some(Sign::Yield));
            }
            entries.is_some()
        })
    }

    /// The junction with turn lanes of `shape`, by its number in
    /// `turn_lanes::Shape::ALL`, that a click at a point would build, tab
    /// separated: 1 if it can be built or 0 if not, why not or what it is,
    /// then what it costs in metres of road, as `preview_cost` gives it: 0
    /// if it has a problem. `turn_lanes_roads` and `turn_lanes_lanes` then
    /// give where its roads and its turn lanes go.
    pub fn turn_lanes_preview(&mut self, x: f32, y: f32, reach: f32, shape: usize) -> String {
        let preview = self.checked_turn_lanes(x, y, reach, shape);
        let text = match &preview.note {
            Err(problem) => format!("0\t{problem}\t0"),
            Ok(note) => format!("1\t{note}\t{}", preview.cost),
        };
        self.turn_lanes = Some(preview);
        text
    }

    /// The new pieces of road of the junction with turn lanes last shown by
    /// `turn_lanes_preview`: for each, how many points there are along its
    /// middle, and the x, y of each.
    pub fn turn_lanes_roads(&self) -> Vec<f32> {
        self.turn_lanes
            .as_ref()
            .map_or(Vec::new(), |preview| preview.roads.clone())
    }

    /// Road paint in the same order as `turn_lanes_roads`.
    pub fn turn_lanes_styles(&self) -> Vec<f32> {
        self.turn_lanes
            .as_ref()
            .map_or_else(Vec::new, |preview| preview.styles.clone())
    }

    /// How wide each of `turn_lanes_roads` is, m.
    pub fn turn_lanes_widths(&self) -> Vec<f32> {
        self.turn_lanes
            .as_ref()
            .map_or(Vec::new(), |preview| preview.widths.clone())
    }

    /// The turn lanes of the junction last shown by `turn_lanes_preview`:
    /// for each, how many points there are along its middle, and the x, y
    /// of each.
    pub fn turn_lanes_lanes(&self) -> Vec<f32> {
        self.turn_lanes
            .as_ref()
            .map_or(Vec::new(), |preview| preview.lanes.clone())
    }

    /// Builds the junction with turn lanes of `shape` at a point. Returns
    /// whether it was built.
    pub fn turn_lanes_build(&mut self, x: f32, y: f32, reach: f32, shape: usize) -> bool {
        let plan = turn_lanes::plan(
            self.world.graph(),
            Vec2::new(x, y),
            reach,
            lanes_shape(shape),
        );
        if TurnLanesPreview::of(self.world.graph(), &plan, &self.town)
            .note
            .is_err()
        {
            return false;
        }
        self.building(|sim| {
            // Not built if the budget does not cover it.
            let built = sim
                .world
                .try_edit(|graph| match turn_lanes::build(graph, &plan) {
                    Ok((edit, _)) => (edit, true),
                    Err(_) => (Edit::default(), false),
                });
            built == Some(true)
        })
    }
}

/// What building a junction with turn lanes would do, worked out on a copy
/// of the roads.
pub struct TurnLanesPreview {
    /// What it is, or why it cannot be built.
    pub note: Result<String, String>,
    pub cost: i32,
    /// As `turn_lanes_roads` and `turn_lanes_lanes` give them.
    pub roads: Vec<f32>,
    pub widths: Vec<f32>,
    pub styles: Vec<f32>,
    pub one_way: Vec<bool>,
    pub lanes: Vec<f32>,
}

impl TurnLanesPreview {
    fn of(graph: &Graph, plan: &turn_lanes::Plan, town: &sim::town::Town) -> Self {
        let mut trial = graph.clone();
        let (edit, built) = match turn_lanes::build(&mut trial, plan) {
            Ok(done) => done,
            Err(problem) => {
                return Self {
                    note: Err(problem),
                    cost: 0,
                    roads: Vec::new(),
                    widths: Vec::new(),
                    styles: Vec::new(),
                    lanes: Vec::new(),
                    one_way: Vec::new(),
                };
            }
        };
        let line = |into: &mut Vec<f32>, path: &Path| {
            into.push(path.points().len() as f32);
            into.extend(path.points().iter().flat_map(|point| [point.x, point.y]));
        };
        let (mut roads, mut widths, mut lanes) = (Vec::new(), Vec::new(), Vec::new());
        let mut one_way = Vec::new();
        let mut styles = Vec::new();
        // Widening a new arm splits it. Include the short outer piece
        // on the phone, but leave the unchanged approaches unpainted.
        let mut shown = built.roads;
        if !plan.arms.is_empty() {
            for &id in &edit.added_segments {
                let middle = trial.segment(id).centre.middle();
                let on_old_road = edit.removed_segments.iter().any(|&old| {
                    graph
                        .segment(old)
                        .centre
                        .nearest_within(middle, 0.5)
                        .is_some()
                });
                if !on_old_road && !shown.contains(&id) {
                    shown.push(id);
                }
            }
        }
        for road in shown {
            let road = trial.segment(road);
            widths.push(road.lanes().width());
            styles.extend(crate::preview::road_style(road.lanes(), road.speed_limit));
            one_way.push(road.lanes().backward == 0);
            line(&mut roads, &road.centre);
        }
        for &lane in &built.turn_lanes {
            line(&mut lanes, &trial.edge(lane).path);
        }
        let what = match (plan.at, plan.arms.len()) {
            (editor::Anchor::Node(_), _) => "Turn lanes here",
            (_, 1) => "T-junction",
            _ => "Crossroads",
        };
        let count = sim::town::count(built.turn_lanes.len(), "turn lane");
        let mut label = format!("{what} · {count}");
        let room = town.make_room(&trial, &edit);
        let note = if room.removed.is_empty() {
            for said in room.said() {
                label.push_str(&format!(" · {said}"));
            }
            Ok(label)
        } else {
            Err("This junction would demolish a building.".into())
        };
        Self {
            note,
            cost: sim::budget::cost(&trial, &edit),
            roads,
            widths,
            styles,
            one_way,
            lanes,
        }
    }
}

/// A shape of junction with turn lanes by its number in
/// `turn_lanes::Shape::ALL`: a crossroads for any other.
fn lanes_shape(shape: usize) -> turn_lanes::Shape {
    (turn_lanes::Shape::ALL.get(shape).copied()).unwrap_or(turn_lanes::Shape::Crossroads)
}

/// A size of roundabout by its number in `roundabout::Size::ALL`: the
/// middle one for any other.
fn ring_size(size: usize) -> roundabout::Size {
    (roundabout::Size::ALL.get(size).copied()).unwrap_or(roundabout::Size::Medium)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raised_signals_have_a_deck_height_and_a_position_across_the_road() {
        let mut graph = Graph::new();
        let node = graph.add_node_at_level(0., 0., 1);
        for (x, y) in [(0., 100.), (100., 0.), (-100., 0.), (0., -100.)] {
            let end = graph.add_node_at_level(x, y, 1);
            graph.add_segment_with(
                node,
                end,
                sim::curve::Bezier::straight(Vec2::ZERO, Vec2::new(x, y)),
                50. / 3.6,
                sim::graph::Lanes::two_way(2),
            );
        }
        let mut sim = Sim::with(sim::world::World::new(graph), sim::town::Town::new());
        assert_eq!(sim.junction_targets().next(), Some((node.0, 0., 0., 1)));
        sim.set_lights(node.0, true);
        let controls = sim.junction_controls();
        assert_eq!(controls.len(), 8 * 6);
        for lane in [0., 1.] {
            assert_eq!(
                controls
                    .as_chunks::<6>()
                    .0
                    .iter()
                    .filter(|row| row[4] == 1. && row[5] == lane)
                    .count(),
                4
            );
        }
    }

    #[test]
    fn motorway_controls_are_visible_and_cannot_be_overridden() {
        let mut graph = Graph::new();
        let diamond = sim::interchange::Shape::Diamond;
        sim::interchange::plan(&graph, Vec2::ZERO, 10., diamond, 0.).build(&mut graph);
        let ramp = graph
            .live_segments()
            .find(|&r| {
                let road = graph.segment(r);
                road.area() != Area::Motorway
                    && graph
                        .out_edges(road.to)
                        .iter()
                        .any(|&e| graph.area_of(e) == Area::Motorway)
            })
            .unwrap();
        let node = graph.segment(ramp).to;
        let point = graph.node(node).pos;
        let mut sim = Sim::with(sim::world::World::new(graph), sim::town::Town::new());
        assert_eq!(sim.junction_at(point.x, point.y, 5.), node.0 as i32);
        assert_eq!(sim.sign_at(node.0, ramp.0), 1);
        assert_eq!(
            sim.junction_controls()
                .as_chunks::<6>()
                .0
                .iter()
                .filter(|c| c[0] == SIGN_YIELD)
                .count(),
            2
        );
        sim.set_lights(node.0, true);
        sim.set_sign(node.0, ramp.0, 2);
        sim.set_sign(node.0, ramp.0, 0);
        assert!(!sim.has_lights(node.0));
        assert_eq!(sim.sign_at(node.0, ramp.0), 1);
        assert!(!sim.undo(), "refused changes must leave history alone");
    }

    #[test]
    fn compass_points_with_y_down() {
        assert_eq!(compass(Vec2::new(1.0, 0.0)), "east");
        assert_eq!(compass(Vec2::new(0.0, 1.0)), "south");
        assert_eq!(compass(Vec2::new(0.0, -1.0)), "north");
        assert_eq!(compass(Vec2::new(-1.0, -0.01)), "west");
    }

    #[test]
    fn a_change_to_a_junction_that_is_not_there_does_nothing() {
        let mut sim = crate::tests::demo_sim();
        // What a closed junction panel passes: its -1 as a whole number.
        let gone = u32::MAX;
        sim.set_lights(gone, true);
        sim.junction_reset(gone);
        sim.set_sign(gone, 0, 2);
        sim.set_phase_green(gone, 0, 10.0);
        sim.phase_move(gone, 0, 1);
        sim.phase_remove(gone, 0);
        sim.phase_add(gone);
        sim.phases_work_out(gone);
        // The same for a lane that is not there.
        assert!(!sim.junction_connect(gone, gone, true));
        sim.phase_toggle_lane(0, gone);
        assert_eq!(sim.lane_turning(gone, gone), 0);
        assert!(!sim.has_lights(gone));
        assert!(
            !sim.undo(),
            "nothing was changed, so there is nothing to undo"
        );
    }

    /// A sim with a straight road from west to east in two pieces, and a
    /// street at 30 that crosses it in the middle.
    fn crossroads_sim(speed: f32) -> (Sim, [u32; 2]) {
        let mut graph = Graph::new();
        let [west, middle, east, north, south] = [
            (-200.0, 0.0),
            (0.0, 0.0),
            (200.0, 0.0),
            (0.0, -200.0),
            (0.0, 200.0),
        ]
        .map(|(x, y)| graph.add_node(x, y));
        let road = |graph: &mut Graph, a, b, speed| {
            let (lane, _) = graph.add_road(a, b, speed);
            graph.edge(lane).segment.0
        };
        let pieces = [
            road(&mut graph, west, middle, speed),
            road(&mut graph, middle, east, speed),
        ];
        for end in [north, south] {
            road(&mut graph, end, middle, 30.0 / 3.6);
        }
        let mut world = sim::world::World::new(graph);
        world.sign_every_junction();
        (crate::Sim::with(world, sim::town::Town::new()), pieces)
    }

    #[test]
    fn signal_trial_blocked_ring_explains_the_obstruction_and_keeps_the_street() {
        let (mut sim, _) = crossroads_sim(30.0 / 3.6);
        let before = sim.save();
        let preview = sim.roundabout_preview(25., 25., 5., 1);
        let fields: Vec<_> = preview.split('\t').collect();
        assert_eq!(
            &fields[4..6],
            ["0", "Another road is in the way of the roundabout"]
        );
        assert!(!sim.roundabout_build(25., 25., 5., 1));
        assert_eq!(sim.save(), before);
    }

    #[test]
    fn turn_lanes_go_on_a_crossroads_as_shown_and_come_off_with_undo() {
        let (mut sim, _) = crossroads_sim(30.0 / 3.6);
        let roads = sim.world.graph().live_segments().count();
        let preview = sim.turn_lanes_preview(0.0, 0.0, 5.0, 0);
        let fields: Vec<&str> = preview.split('\t').collect();
        assert_eq!(&fields[..2], ["1", "Turn lanes here · 4 turn lanes"]);
        // A stretch of each of the four roads widened for its turn lane.
        let lines = |values: Vec<f32>| {
            let mut count = 0;
            let mut at = 0;
            while at < values.len() {
                count += 1;
                at += 1 + 2 * values[at] as usize;
            }
            count
        };
        assert_eq!(lines(sim.turn_lanes_roads()), 4);
        assert_eq!(sim.turn_lanes_widths().len(), 4);
        assert_eq!(lines(sim.turn_lanes_lanes()), 4);
        assert!(sim.turn_lanes_build(0.0, 0.0, 5.0, 0));
        assert_eq!(sim.world.graph().live_segments().count(), roads + 4);
        // Nothing more to add there.
        assert!(sim.turn_lanes_preview(0.0, 0.0, 5.0, 0).starts_with("0\t"));
        assert!(!sim.turn_lanes_build(0.0, 0.0, 5.0, 0));
        assert!(sim.undo());
        assert_eq!(sim.world.graph().live_segments().count(), roads);
    }

    #[test]
    fn panel_light_plan_keeps_whole_seconds_and_lane_triples() {
        let (mut sim, _) = crossroads_sim(10.0);
        let node = sim.junction_at(0.0, 0.0, 4.0) as u32;
        assert_eq!(sim.light_plan(node), "");
        sim.set_lights(node, true);
        sim.set_phase_green(node, 0, 20.5);
        let plan: serde_json::Value = serde_json::from_str(&sim.light_plan(node)).unwrap();
        assert_eq!(plan["byHand"], false);
        assert_eq!(plan["phases"][0]["green"], 20);
        assert!(plan["cycle"].is_u64());
        assert!(plan["left"].is_u64());
        let moves = plan["phases"][0]["moves"].as_array().unwrap();
        assert!(!moves.is_empty());
        for entry in moves {
            assert_eq!(entry.as_array().unwrap().len(), 3);
            assert!(matches!(entry[2].as_u64(), Some(0 | 1)));
        }
    }

    #[test]
    fn signal_history_starts_over_after_edits_undo_redo_and_load() {
        let (mut sim, [west, _]) = crossroads_sim(10.0);
        let node = sim.junction_at(0.0, 0.0, 4.0) as u32;
        sim.set_lights(node, true);
        let check = |sim: &mut Sim| {
            let plan = |sim: &Sim| {
                serde_json::from_str::<serde_json::Value>(&sim.light_plan(node)).unwrap()
            };
            assert_eq!(plan(sim)["history"][0]["samples"], 0);
            for _ in 0..10 {
                sim.step();
            }
            let measured = plan(sim);
            assert_eq!(measured["history"][0]["samples"], 10);
            assert_eq!(measured["history"][0]["used"], 0);
            assert_eq!(measured["history"][0]["peak"], 0);
        };
        check(&mut sim);
        sim.set_phase_green(node, 0, 20.0);
        check(&mut sim);
        sim.set_phase_green(node, 0, 20.0);
        assert_eq!(sim.world.phase_history(NodeId(node), 0).samples, 10);
        sim.phase_move(node, 0, 1);
        check(&mut sim);
        assert!(sim.undo());
        check(&mut sim);
        assert!(sim.redo());
        check(&mut sim);
        sim.demolish(west);
        check(&mut sim);
        assert!(sim.undo());
        check(&mut sim);
        assert!(sim.redo());
        check(&mut sim);
        sim = Sim::load(&sim.save()).unwrap();
        check(&mut sim);
        sim.set_lights(node, false);
        assert_eq!(sim.light_plan(node), "");
        assert!(sim.undo());
        check(&mut sim);
    }

    fn priority_signs(sim: &Sim) -> usize {
        let controls = sim.junction_controls();
        controls
            .chunks(6)
            .filter(|control| control[0] == SIGN_PRIORITY)
            .count()
    }

    #[test]
    fn a_road_marked_by_hand_is_a_priority_road_from_end_to_end_until_undone() {
        // Equal roads: no priority road, until the player marks one.
        let (mut sim, [west, east]) = crossroads_sim(30.0 / 3.6);
        assert!(!sim.is_priority(west) && priority_signs(&sim) == 0);
        sim.set_priority_road(west, true);
        assert!(sim.is_priority(west) && sim.is_priority(east));
        // A sign for the traffic on each piece coming into the crossroads.
        assert_eq!(priority_signs(&sim), 2);
        assert!(sim.undo());
        assert!(!sim.is_priority(west) && !sim.is_priority(east));
        assert!(sim.redo());
        assert!(sim.is_priority(east));
        // Taken off by hand, as one change.
        sim.set_priority_road(east, false);
        assert!(!sim.is_priority(west) && priority_signs(&sim) == 0);
        assert!(sim.undo());
        assert!(sim.is_priority(west));
    }

    #[test]
    fn a_road_that_crosses_a_slower_one_shows_priority_road_signs() {
        let (sim, [west, east]) = crossroads_sim(50.0 / 3.6);
        assert!(sim.is_priority(west) && sim.is_priority(east));
        assert_eq!(priority_signs(&sim), 2);
    }

    #[test]
    fn the_schematic_gives_each_lane_its_road_and_place_across_it() {
        let sim = crate::tests::demo_sim();
        let graph = sim.world.graph();
        let node = (0..graph.node_count() as u32)
            .find(|&node| sim.can_have_lights(node))
            .expect("the demo town has a junction");
        let values = sim.junction_schematic(node);
        assert!(!values.is_empty());
        for lane in values.chunks(9) {
            let edge = graph.edge(EdgeId(lane[0] as u32));
            assert_eq!(lane[6] as u32, edge.segment.0);
            let beside = graph.lanes_beside(EdgeId(lane[0] as u32));
            assert_eq!(lane[8] as usize, beside.len());
            assert_eq!(beside[lane[7] as usize], EdgeId(lane[0] as u32));
        }
    }
}
