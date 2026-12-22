//! The native panel reads the live lanes and uses the web editor's undo stack.
use super::Game;
use crate::{lights, words::round};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct JunctionPoint {
    pub node: u32,
    pub x: f32,
    pub y: f32,
    pub level: u8,
}

#[derive(uniffi::Record)]
pub struct JunctionView {
    pub node: u32,
    pub revision: u32,
    pub demand: String,
    pub ring: Option<JunctionPoint>,
    pub standard: bool,
    /// Whether the player changed the junction, or a turn that the usual
    /// rules leave out and how to allow it.
    pub state: String,
    pub motorway: bool,
    pub can_light: bool,
    pub lanes: Vec<JunctionLane>,
    pub lit: bool,
    pub manual: bool,
    pub cycle: u32,
    pub phases: Vec<SignalPhase>,
}

#[derive(uniffi::Record)]
pub struct JunctionLane {
    pub id: u32,
    pub road: u32,
    pub incoming: bool,
    pub dx: f32,
    pub dy: f32,
    pub index: u32,
    pub count: u32,
    pub sign: u32,
    pub priority: bool,
    pub exits: Vec<u32>,
    // Each turn is in the same order as the outgoing lanes.
    pub turns: Vec<u32>,
}

#[derive(uniffi::Record)]
pub struct SignalMovement {
    pub entry: u32,
    pub exit: u32,
    pub protected: bool,
}

#[derive(uniffi::Record)]
pub struct SignalPhase {
    pub name: String,
    pub seconds: u32,
    pub clash: bool,
    pub movements: Vec<SignalMovement>,
    pub turns: Vec<u32>,
    pub waiting: u32,
    pub peak: Option<u32>,
    pub used_percent: Option<u32>,
}

#[derive(uniffi::Enum)]
pub enum JunctionEdit {
    Sign { road: u32, kind: u32 },
    Priority { road: u32, on: bool },
    Link { entry: u32, exit: u32 },
    Lights { on: bool },
    Green { phase: u32, seconds: u32 },
    Toggle { phase: u32, entry: u32 },
    Move { phase: u32, earlier: bool },
    Remove { phase: u32 },
    AddPhase,
    Automatic,
    Reset,
}

fn state(sim: &Sim, node: u32, standard: bool, lit: bool) -> String {
    if !standard {
        return format!(
            "Changed by you{}",
            if lit { ", with traffic lights." } else { "." }
        );
    }
    match sim.junction_cut_off(node)[..] {
        [_, _, degrees, ..] => format!(
            "No automatic turn at {}°. Pick an incoming lane and tap the dashed way out to allow it.",
            round(degrees.into())
        ),
        _ => "Default: lanes joined by the game, the usual rules of the road.".into(),
    }
}

fn view(sim: &Sim, node: u32) -> Option<JunctionView> {
    if !sim.editable_junction(node) {
        return None;
    }
    let links = sim.junction_links(node);
    let ends = sim.junction_schematic(node);
    let (ends, _) = ends.as_chunks::<9>();
    let lanes = ends
        .iter()
        .map(|&[lane, coming, _, _, dx, dy, road, index, count]| {
            let id = lane as u32;
            let road = road as u32;
            let incoming = coming == 1.;
            JunctionLane {
                id,
                road,
                incoming,
                dx,
                dy,
                index: index as u32,
                count: count as u32,
                sign: sim.sign_at(node, road),
                priority: sim.is_priority(road),
                exits: links
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .filter_map(|&[a, b]| (a == id).then_some(b))
                    .collect(),
                turns: ends
                    .iter()
                    .filter(|e| incoming && e[1] == 0.)
                    .map(|e| sim.lane_turning(id, e[0] as u32))
                    .collect(),
            }
        })
        .collect();
    let plan = sim.light_program(node);
    let mut phases = Vec::new();
    if let Some(plan) = &plan {
        for (i, p) in plan.phases.iter().enumerate() {
            let history = &plan.history[i];
            phases.push(SignalPhase {
                name: p.name.clone(),
                turns: p
                    .moves
                    .iter()
                    .map(|&(entry, exit, _)| sim.lane_turning(entry, exit))
                    .collect(),
                seconds: p.green,
                clash: p.clash,
                movements: p
                    .moves
                    .iter()
                    .map(|&(entry, exit, protected)| SignalMovement {
                        entry,
                        exit,
                        protected: protected != 0,
                    })
                    .collect(),
                waiting: plan.waiting[i],
                peak: (history.samples > 0).then_some(history.peak),
                used_percent: (history.green > 0)
                    .then(|| ((100 * history.used + history.green / 2) / history.green) as u32),
            });
        }
    }
    let standard = sim.junction_is_default(node);
    let lit = plan.is_some();
    Some(JunctionView {
        node,
        revision: sim.edit_revision(),
        demand: sim.junction_demand(node, -1),
        ring: sim.ring_centre(node).map(|(x, y)| JunctionPoint {
            node,
            x,
            y,
            level: 0,
        }),
        standard,
        state: state(sim, node, standard, lit),
        motorway: sim.motorway_at(node),
        can_light: sim.can_have_lights(node),
        lanes,
        lit,
        manual: plan.as_ref().is_some_and(|p| p.by_hand),
        cycle: plan.map_or(0, |p| p.cycle),
        phases,
    })
}

#[uniffi::export]
impl Game {
    pub fn junction(&self, node: u32) -> Option<JunctionView> {
        view(&self.0.lock().unwrap().sim, node)
    }

    pub fn change_junction(&self, node: u32, revision: u32, change: JunctionEdit) -> bool {
        use JunctionEdit::*;
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision {
            return false;
        }
        let Some(j) = view(&state.sim, node) else {
            return false;
        };
        state.cancel();
        // The end of a row of buildings counts as an edit of its own.
        let revision = state.sim.edit_revision();
        let before = matches!(change, Green { .. })
            .then(|| lights::before(&state.sim, node))
            .flatten();
        let sim = &mut state.sim;
        let approach = |road| j.lanes.iter().any(|l| l.incoming && l.road == road);
        let incoming = |id| j.lanes.iter().find(|l| l.incoming && l.id == id);
        let count = j.phases.len() as u32;
        match change {
            Sign { road, kind } if !j.motorway && !j.lit && kind <= 2 && approach(road) => {
                sim.set_sign(node, road, kind)
            }
            Priority { road, on } if approach(road) => sim.set_priority_road(road, on),
            Link { entry, exit } if j.lanes.iter().any(|l| !l.incoming && l.id == exit) => {
                let Some(lane) = incoming(entry) else {
                    return false;
                };
                sim.junction_connect(entry, exit, !lane.exits.contains(&exit));
            }
            Lights { on } if j.can_light && j.lit != on => sim.set_lights(node, on),
            Green { phase, seconds } if phase < count => {
                sim.set_phase_green(node, phase as usize, seconds as f32)
            }
            Toggle { phase, entry } if phase < count && incoming(entry).is_some() => {
                sim.phase_toggle_lane(phase as usize, entry)
            }
            Move {
                phase,
                earlier: true,
            } if (1..count).contains(&phase) => sim.phase_move(node, phase as usize, -1),
            Move {
                phase,
                earlier: false,
            } if phase < count.saturating_sub(1) => sim.phase_move(node, phase as usize, 1),
            Remove { phase } if phase < count && count > 1 => {
                sim.phase_remove(node, phase as usize)
            }
            AddPhase if j.lit => sim.phase_add(node),
            Automatic if j.manual => sim.phases_work_out(node),
            Reset if !j.standard => sim.junction_reset(node),
            _ => return false,
        }
        let changed = sim.edit_revision() != revision;
        if changed {
            lights::keep(&mut state.lights, before);
        }
        changed
    }
}
