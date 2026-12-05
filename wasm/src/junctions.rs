//! The junction tool: traffic lights and their timing, stop and yield
//! signs, and roundabouts. Also lays out the lights and signs for drawing.

use glam::Vec2;
use sim::controls::{Phase, Sign, Signal, Stage};
use sim::editor;
use sim::graph::{Graph, LANE_WIDTH, NodeId, SegmentId};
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

    /// The junction within `reach` metres of a point where lights can go,
    /// or -1.
    pub fn junction_at(&self, x: f32, y: f32, reach: f32) -> i32 {
        let graph = self.world.graph();
        match editor::anchor_at(graph, Vec2::new(x, y), reach) {
            editor::Anchor::Node(node)
                if graph.segments_at(node).len() >= sim::controls::FEWEST_FOR_LIGHTS =>
            {
                node.0 as i32
            }
            _ => -1,
        }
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

    /// The phases of the lights at a node, a line each: what goes, then a
    /// tab, then the seconds of green. A first line gives the phase that
    /// has or last had green, its stage (green, amber or red), the seconds
    /// left of it and the seconds of the whole cycle, with tabs between.
    /// Empty without lights.
    pub fn light_phases(&self, node: u32) -> String {
        let (graph, controls) = (self.world.graph(), self.world.controls());
        let node = NodeId(node);
        let Some(lights) = controls.lights_now(graph, node, self.world.time()) else {
            return String::new();
        };
        let stage = match lights.stage {
            Stage::Green => "green",
            Stage::Amber => "amber",
            Stage::AllRed => "red",
        };
        let cycle: f32 = lights.phases.iter().map(Phase::length).sum();
        let mut lines = vec![format!(
            "{}\t{stage}\t{:.0}\t{cycle:.0}",
            lights.phase,
            lights.left.ceil()
        )];
        for phase in &lights.phases {
            let mut from: Vec<&str> = phase
                .roads
                .iter()
                .map(|&road| compass(graph.segment(road).direction_from(node)))
                .collect();
            from.dedup();
            let what = if phase.key.left_turns {
                "Left turns from the"
            } else {
                "From the"
            };
            lines.push(format!("{what} {}\t{:.0}", from.join(" and "), phase.green));
        }
        lines.join("\n")
    }

    /// Sets the seconds of green of one phase of the lights at a node.
    pub fn set_phase_green(&mut self, node: u32, phase: usize, seconds: f32) {
        let node = NodeId(node);
        let phases = self.world.controls().phases(self.world.graph(), node);
        if let Some(phase) = phases.get(phase) {
            let key = phase.key;
            (self.world.controls_mut()).set_green(node, key, seconds);
        }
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
