//! The junction tool: the connections lane by lane through a junction,
//! traffic lights and their phases, stop and yield signs, and roundabouts.
//! Also lays out the lights and signs for drawing.

use glam::Vec2;
use sim::controls::{FEWEST_FOR_LIGHTS, GREEN, Phase, Sign, Signal, Stage};
use sim::editor;
use sim::graph::{EdgeId, Graph, LANE_WIDTH, NodeId, SegmentId};
use sim::junction::Movement;
use sim::lanes;
use sim::roundabout;
use wasm_bindgen::prelude::*;

use crate::{Sim, angle};

/// Kinds of control in `junction_controls`, as the first value of each.
const LIGHT_RED: f32 = 0.0;
const LIGHT_AMBER: f32 = 1.0;
const LIGHT_GREEN: f32 = 2.0;
/// Green, but giving way to those it crosses.
const LIGHT_PERMITTED: f32 = 3.0;
const SIGN_YIELD: f32 = 4.0;
const SIGN_STOP: f32 = 5.0;

/// The name of the compass point nearest a direction, with y pointing down.
fn compass(direction: Vec2) -> &'static str {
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
    /// the traffic it faces is going in. Kinds: 0 red, 1 amber, 2 green and
    /// 3 green that gives way, one for each lane coming into a junction
    /// with lights, at the end of the lane; 4 a yield sign and 5 a stop
    /// sign, beside the kerb where the road comes in.
    pub fn junction_controls(&self) -> Vec<f32> {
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
                out.extend([kind, point.x, point.y, angle(facing)]);
            }
        }
        for (node, road, sign) in controls.signs(graph) {
            let Some((point, facing)) = way_in(graph, node, road) else {
                continue;
            };
            let point = sign_spot(point, facing);
            let kind = match sign {
                Sign::Yield => SIGN_YIELD,
                Sign::Stop => SIGN_STOP,
            };
            out.extend([kind, point.x, point.y, angle(facing)]);
        }
        out
    }

    /// The junction within `reach` metres of a point that the junction
    /// panel can change: one where three or more roads meet, or where the
    /// lanes of a road in could go more than one way. Else -1.
    pub fn junction_at(&self, x: f32, y: f32, reach: f32) -> i32 {
        let graph = self.world.graph();
        match editor::anchor_at(graph, Vec2::new(x, y), reach) {
            editor::Anchor::Node(node)
                if graph.segments_at(node).len() >= FEWEST_FOR_LIGHTS
                    || (graph.in_edges(node).iter()).any(|&l| lanes::has_choice(graph, l)) =>
            {
                node.0 as i32
            }
            _ => -1,
        }
    }

    /// Whether lights can go at a node: enough roads meet there.
    pub fn can_have_lights(&self, node: u32) -> bool {
        let graph = self.world.graph();
        let node = NodeId(node);
        graph.node_is_live(node) && graph.segments_at(node).len() >= FEWEST_FOR_LIGHTS
    }

    /// The lanes at a junction, for drawing it: for each lane in or out,
    /// the lane, 1 if it comes in or 0 if it goes out, x, y from the node
    /// where it meets the junction, and the direction x, y its traffic
    /// goes there. Empty if the node is gone.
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
            [
                lane.0 as f32,
                flag,
                point.x,
                point.y,
                direction.x,
                direction.y,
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
        (graph.in_edges(node).iter())
            .flat_map(|&lane| graph.turns(lane).iter().map(move |t| [lane.0, t.exit.0]))
            .flatten()
            .collect()
    }

    /// Joins lane `entry` to lane `exit` through their junction, or with
    /// `on` false parts them. Returns whether it did: the last way out of a
    /// road cannot be parted.
    pub fn junction_connect(&mut self, entry: u32, exit: u32, on: bool) -> bool {
        let done = self.world.connect(EdgeId(entry), EdgeId(exit), on);
        self.write_frame();
        done
    }

    /// Whether a junction is as the game makes it: lanes joined by the
    /// rule, with no arrows, connections, lights or signs.
    pub fn junction_is_default(&self, node: u32) -> bool {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let node = NodeId(node);
        let lanes_in = graph.in_edges(node);
        graph.connections_set(node).is_none()
            && !controls.has_lights(graph, node)
            && lanes_in
                .iter()
                .all(|&lane| graph.arrows_set(lane).is_none())
            && (graph.segments_at(node).iter())
                .all(|&road| controls.sign(graph, node, road).is_none())
    }

    /// Takes a junction back to how the game makes it.
    pub fn junction_reset(&mut self, node: u32) {
        self.world.reset_junction(NodeId(node));
        self.write_frame();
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
        let sign = match sign {
            1 => Some(Sign::Yield),
            2 => Some(Sign::Stop),
            _ => None,
        };
        (self.world.controls_mut()).set_sign(NodeId(node), SegmentId(road), sign);
    }

    /// Whether there are lights at a node.
    pub fn has_lights(&self, node: u32) -> bool {
        self.world
            .controls()
            .has_lights(self.world.graph(), NodeId(node))
    }

    /// Puts up lights at a node, or takes them down.
    pub fn set_lights(&mut self, node: u32, on: bool) {
        let time = self.world.time();
        (self.world.controls_mut()).set_lights(NodeId(node), on, time);
    }

    /// The lights at a node as JSON: `phase`, the one that has or last had
    /// green; `stage`, green, amber or red; `left`, its seconds left;
    /// `cycle`, the seconds of the whole cycle; `byHand`, whether the
    /// player set the phases out; and `phases`, each with `name`, what goes;
    /// `green`, its seconds of green; `clash`, whether it lets movements
    /// cross that drivers do not expect to; and `moves`, the movements on
    /// green as the lane in, the lane out and 1 if protected or 0 if they
    /// give way. Empty without lights, or with no phases left.
    pub fn light_plan(&self, node: u32) -> String {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let node = NodeId(node);
        let phases = controls.phases(graph, node);
        let now = controls.lights_now(graph, node, self.world.time());
        if !controls.has_lights(graph, node) {
            return String::new();
        }
        let (phase, stage, left) = match &now {
            Some(now) => {
                let stage = match now.stage {
                    Stage::Green => "green",
                    Stage::Amber => "amber",
                    Stage::AllRed => "red",
                };
                (now.phase, stage, now.left.ceil())
            }
            None => (0, "red", 0.0),
        };
        let cycle: f32 = phases.iter().map(Phase::length).sum();
        let listed: Vec<String> = (phases.iter().enumerate())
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
                let moves: Vec<String> = (phase.movements.iter())
                    .map(|(m, protected)| {
                        format!("[{},{},{}]", m.entry.0, m.exit.0, *protected as u8)
                    })
                    .collect();
                format!(
                    r#"{{"name":"{name}","green":{:.0},"clash":{},"moves":[{}]}}"#,
                    phase.green,
                    phase.clash,
                    moves.join(",")
                )
            })
            .collect();
        format!(
            r#"{{"phase":{phase},"stage":"{stage}","left":{left:.0},"cycle":{cycle:.0},"byHand":{},"phases":[{}]}}"#,
            controls.phases_by_hand(graph, node),
            listed.join(",")
        )
    }

    /// Sets the seconds of green of one phase of the lights at a node.
    pub fn set_phase_green(&mut self, node: u32, phase: usize, seconds: f32) {
        self.world.set_phase_green(NodeId(node), phase, seconds);
    }

    /// Gives every way out of `lane` green in phase `index` of the lights
    /// at `node`, or red if any had green.
    pub fn phase_toggle_lane(&mut self, node: u32, index: usize, lane: u32) {
        let lane = EdgeId(lane);
        let exits: Vec<EdgeId> = (self.world.graph().turns(lane).iter())
            .map(|turn| turn.exit)
            .collect();
        self.world.edit_phases(NodeId(node), |phases| {
            let Some((on_green, _)) = phases.get_mut(index) else {
                return;
            };
            if on_green.iter().any(|m| m.entry == lane) {
                on_green.retain(|m| m.entry != lane);
            } else {
                on_green.extend(exits.iter().map(|&exit| Movement { entry: lane, exit }));
            }
        });
    }

    /// Moves phase `index` of the lights at `node` one place earlier with
    /// `by` -1, or later with 1.
    pub fn phase_move(&mut self, node: u32, index: usize, by: i32) {
        self.world.edit_phases(NodeId(node), |phases| {
            let to = index as i64 + i64::from(by);
            if index < phases.len() && (0..phases.len() as i64).contains(&to) {
                phases.swap(index, to as usize);
            }
        });
    }

    /// Takes phase `index` out of the lights at `node`.
    pub fn phase_remove(&mut self, node: u32, index: usize) {
        self.world.edit_phases(NodeId(node), |phases| {
            if index < phases.len() {
                phases.remove(index);
            }
        });
    }

    /// Adds a phase at the end of the lights at `node`, red all round until
    /// lanes are given green.
    pub fn phase_add(&mut self, node: u32) {
        self.world
            .edit_phases(NodeId(node), |phases| phases.push((Vec::new(), GREEN)));
    }

    /// Goes back to phases worked out from the roads at `node`.
    pub fn phases_work_out(&mut self, node: u32) {
        (self.world.controls_mut()).work_out_phases(NodeId(node));
    }

    /// The roundabout a click at a point would build, tab separated: x, y
    /// of its centre, the radius of its middle, 1 if it can be built or 0
    /// if not, then why not or what it goes round.
    pub fn roundabout_preview(&self, x: f32, y: f32, reach: f32) -> String {
        let plan = roundabout::plan(self.world.graph(), Vec2::new(x, y), reach);
        let size = format!("{:.0} m across", 2.0 * plan.radius);
        let note = match (plan.problem, plan.at) {
            (Some(problem), _) => problem.to_string(),
            (None, editor::Anchor::Node(_)) => format!("Roundabout here · {size}"),
            (None, editor::Anchor::Road { .. }) => format!("Roundabout on this road · {size}"),
            (None, editor::Anchor::Free(_)) => format!("Roundabout · {size}"),
        };
        let buildable = plan.problem.is_none() as u8;
        let Vec2 { x, y } = plan.centre;
        format!("{x}\t{y}\t{}\t{buildable}\t{note}", plan.radius)
    }

    /// Builds a roundabout at a point, with yield signs where roads come
    /// into it. Returns whether it was built.
    pub fn roundabout_build(&mut self, x: f32, y: f32, reach: f32) -> bool {
        let plan = roundabout::plan(self.world.graph(), Vec2::new(x, y), reach);
        if plan.problem.is_some() {
            return false;
        }
        self.tool.stop();
        self.changing_roads(|sim| {
            let entries = sim.world.edit(|graph| roundabout::build(graph, &plan));
            for (node, road) in entries {
                (sim.world.controls_mut()).set_sign(node, road, Some(Sign::Yield));
            }
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compass_points_with_y_down() {
        assert_eq!(compass(Vec2::new(1.0, 0.0)), "east");
        assert_eq!(compass(Vec2::new(0.0, 1.0)), "south");
        assert_eq!(compass(Vec2::new(0.0, -1.0)), "north");
        assert_eq!(compass(Vec2::new(-1.0, -0.01)), "west");
    }
}
