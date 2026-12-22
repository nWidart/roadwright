//! What the traffic lights of one junction do now, how well each green is
//! used, and how that was before the player changed a green. Follows
//! junctions/lights-dialog.ts and junctions/signal-readings.ts.
use crate::{Game, Session, words::round};
use sim::controls::Stage;
use sim_wasm::{LightPlan, Sim, step_seconds};

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum SignalStage {
    Green,
    Amber,
    AllRed,
}

#[derive(uniffi::Record)]
pub struct LightsNow {
    /// The phase and stage with the seconds left, as
    /// `North and south · green · 5 s left`.
    pub current: String,
    pub stage: SignalStage,
    /// Seconds left of this stage.
    pub left: u32,
    /// `Cycle 60 s`.
    pub cycle: String,
    /// How long the figures were measured, at most 120 s.
    pub sample: String,
    pub sample_seconds: f64,
    /// In the order of `JunctionView.phases`.
    pub phases: Vec<PhaseNow>,
}

#[derive(uniffi::Record)]
pub struct PhaseNow {
    /// This phase has the lights now, in green or amber.
    pub active: bool,
    /// `green, 5 s left` while active, or empty.
    pub status: String,
    /// The turns it serves, as `Left · Straight on`, and how U-turns behave
    /// when it serves one.
    pub turns: String,
    /// `3 waiting · Peak 5`.
    pub queue: String,
    /// `Green · 40% used · 12 of 30 s`.
    pub green: String,
    /// The part of the green that traffic used, 0 to 100, for a bar. None
    /// before the first green.
    pub used: Option<f64>,
    /// `Planned green · 25% of cycle`.
    pub share: String,
    /// What was measured before the player changed a green, or empty.
    pub before: String,
}

type Moves = Vec<Vec<(u32, u32, u8)>>;

/// Phases have no ID. Only the same lanes, connections and turns in the same
/// order can be compared.
#[derive(PartialEq)]
struct Layout {
    node: u32,
    lanes: Vec<f32>,
    links: Vec<u32>,
    moves: Moves,
}

impl Layout {
    fn new(sim: &Sim, node: u32, plan: &LightPlan) -> Self {
        Self {
            node,
            lanes: sim.junction_schematic(node),
            links: sim.junction_links(node),
            moves: plan.phases.iter().map(|p| p.moves.clone()).collect(),
        }
    }
}

/// The reading of each phase from before the player changed a green.
pub(crate) struct Before {
    layout: Layout,
    phases: Vec<String>,
}

fn seconds(ticks: usize) -> f64 {
    round(ticks as f64 * f64::from(step_seconds()) * 10.) / 10.
}

fn percent(used: usize, green: usize) -> f64 {
    100. * used as f64 / green as f64
}

fn reading(plan: &LightPlan, at: usize) -> String {
    let (phase, history) = (&plan.phases[at], &plan.history[at]);
    if history.samples == 0 || phase.moves.is_empty() {
        return String::new();
    }
    let used = if history.green > 0 {
        format!("{}% used", round(percent(history.used, history.green)))
    } else {
        "No green measured".into()
    };
    format!(
        "Before · {} s green · Peak {} · {used} over {} s",
        phase.green,
        history.peak,
        seconds(history.samples)
    )
}

/// Read before a green changes.
pub(crate) fn before(sim: &Sim, node: u32) -> Option<Before> {
    if !sim.generated_play() {
        return None;
    }
    let plan = sim.light_program(node)?;
    Some(Before {
        layout: Layout::new(sim, node, &plan),
        phases: (0..plan.phases.len())
            .map(|at| reading(&plan, at))
            .collect(),
    })
}

/// Several presses in a row are compared with the reading from before the
/// first. Any other edit forgets it.
pub(crate) fn keep(kept: &mut Option<Before>, before: Option<Before>) {
    if let (Some(kept), Some(before)) = (&kept, &before)
        && kept.layout == before.layout
    {
        return;
    }
    *kept = before.filter(|b| b.phases.iter().any(|p| !p.is_empty()));
}

fn turns(sim: &Sim, moves: &[(u32, u32, u8)]) -> String {
    let has = |turn| moves.iter().any(|m| sim.lane_turning(m.0, m.1) == turn);
    [(1, "Left"), (2, "Straight on"), (3, "Right"), (0, "U-turn")]
        .into_iter()
        .filter(|(turn, _)| has(*turn))
        .map(|(_, name)| name)
        .chain(has(0).then_some("U-turns give way. Each lane can use only its connected exits."))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn read(state: &Session, node: u32) -> Option<LightsNow> {
    let sim = &state.sim;
    let plan = sim.light_program(node)?;
    let layout = Layout::new(sim, node, &plan);
    let kept = state.lights.as_ref().filter(|kept| kept.layout == layout);
    let (stage, word) = match plan.stage {
        Stage::Green => (SignalStage::Green, "green"),
        Stage::Amber => (SignalStage::Amber, "amber"),
        Stage::AllRed => (SignalStage::AllRed, "red"),
    };
    let left = plan.left;
    let now = match plan.phases.get(plan.phase) {
        Some(phase) if stage != SignalStage::AllRed && !phase.moves.is_empty() => {
            format!("{} · {word}", phase.name)
        }
        _ => "All red".into(),
    };
    let samples = plan.history.first().map_or(0, |h| h.samples);
    let sample_seconds = seconds(samples);
    let phases = plan
        .phases
        .iter()
        .zip(&plan.history)
        .enumerate()
        .map(|(at, (phase, history))| {
            let serves = !phase.moves.is_empty();
            let active = at == plan.phase && stage != SignalStage::AllRed;
            let used = (history.green > 0).then(|| percent(history.used, history.green));
            let peak = if history.samples > 0 {
                history.peak.to_string()
            } else {
                "—".into()
            };
            let (queue, green, share) = if serves {
                (
                    format!("{} waiting · Peak {peak}", plan.waiting[at]),
                    used.map_or("No green measured yet".into(), |used| {
                        format!(
                            "Green · {}% used · {} of {} s",
                            round(used),
                            seconds(history.used),
                            seconds(history.green)
                        )
                    }),
                    format!(
                        "Planned green · {}% of cycle",
                        round(100. * f64::from(phase.green) / f64::from(plan.cycle.max(1)))
                    ),
                )
            } else {
                (
                    "All red · no turns served".into(),
                    "No green to measure".into(),
                    "Hold all lanes on red".into(),
                )
            };
            PhaseNow {
                active,
                status: if active {
                    let word = if serves { word } else { "all red" };
                    format!("{word}, {left} s left")
                } else {
                    String::new()
                },
                turns: turns(sim, &phase.moves),
                queue,
                green,
                used,
                share,
                before: kept.map_or_else(String::new, |kept| kept.phases[at].clone()),
            }
        })
        .collect();
    Some(LightsNow {
        current: format!("{now} · {left} s left"),
        stage,
        left,
        cycle: format!("Cycle {} s", plan.cycle),
        sample: if samples > 0 {
            format!("Last {sample_seconds} s (120 s max)")
        } else {
            "Run to measure up to 120 s".into()
        },
        sample_seconds,
        phases,
    })
}

#[uniffi::export]
impl Game {
    /// Call when the player opens the lights of a junction. It forgets what
    /// was measured before the last change, then reads the lights.
    pub fn open_lights(&self, node: u32) -> Option<LightsNow> {
        let mut state = self.0.lock().unwrap();
        state.lights = None;
        read(&state, node)
    }

    /// The lights as they are now. Read them again while the panel is open.
    /// None when the junction has no lights.
    pub fn lights_now(&self, node: u32) -> Option<LightsNow> {
        read(&self.0.lock().unwrap(), node)
    }
}

#[cfg(test)]
mod tests;
