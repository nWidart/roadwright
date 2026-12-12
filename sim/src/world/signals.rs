//! Recent observations only. Never keep a light plan or lane IDs across steps.

use super::*;
use crate::controls::{Phase, Stage};

const WINDOW: usize = (120.0 / DT) as usize;

#[derive(Default)]
pub(super) struct History {
    phases: Vec<VecDeque<Sample>>,
    waiting: Vec<u32>,
}

struct Sample {
    waiting: u32,
    green: bool,
    used: bool,
}

/// Times are counts of simulation steps. With no green yet there is no
/// use fraction. With green but no traffic the fraction is zero.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Default, serde::Serialize)]
pub struct PhaseHistory {
    pub samples: usize,
    pub peak: u32,
    pub green: usize,
    pub used: usize,
}

impl World {
    /// Count each waiting vehicle once in every phase serving its turn.
    /// Its route may name another lane of the same outgoing road.
    pub fn phase_queues(&self, node: NodeId, phases: &[Phase], waiting: &mut Vec<u32>) {
        waiting.clear();
        waiting.resize(phases.len(), 0);
        let vehicles = self.entities.view::<(&Route, &Motion)>();
        for &entry in self.graph.in_edges(node) {
            for &id in &self.queues[entry.0 as usize] {
                let (route, motion) = vehicles.get(id).expect("queued vehicle exists");
                if motion.speed >= 1.0 {
                    continue;
                }
                let Some(exit) = route.next() else { continue };
                for (at, phase) in phases.iter().enumerate() {
                    if phase.movements.iter().any(|(m, _)| {
                        m.entry == entry && self.graph.way_of(m.exit) == self.graph.way_of(exit)
                    }) {
                        waiting[at] += 1;
                    }
                }
            }
        }
    }

    pub(super) fn observe_signals(
        &self,
        traffic: &Traffic,
        history: &mut HashMap<NodeId, History>,
    ) {
        for (&node, now) in &traffic.lights {
            let recent = history.entry(node).or_default();
            self.phase_queues(node, &now.phases, &mut recent.waiting);
            recent.phases.resize_with(now.phases.len(), VecDeque::new);
            for (at, samples) in recent.phases.iter_mut().enumerate() {
                let green = at == now.phase
                    && now.stage == Stage::Green
                    && !now.phases[at].movements.is_empty();
                let used = green
                    && traffic.crossing(node).any(|car| {
                        car.speed >= 1.0 && matches!(now.signal(car.movement), Signal::Green { .. })
                    });
                if samples.len() == WINDOW {
                    samples.pop_front();
                }
                samples.push_back(Sample {
                    waiting: recent.waiting[at],
                    green,
                    used,
                });
            }
        }
    }

    /// The last two simulated minutes, or less after a change or reload.
    pub fn phase_history(&self, node: NodeId, index: usize) -> PhaseHistory {
        let Some(samples) = self
            .signal_history
            .get(&node)
            .and_then(|h| h.phases.get(index))
        else {
            return PhaseHistory::default();
        };
        PhaseHistory {
            samples: samples.len(),
            peak: samples.iter().map(|s| s.waiting).max().unwrap_or(0),
            green: samples.iter().filter(|s| s.green).count(),
            used: samples.iter().filter(|s| s.used).count(),
        }
    }
}
