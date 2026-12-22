use crate::{DayReport, Game};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct JunctionDelay {
    pub x: f32,
    pub y: f32,
    pub level: f32,
    pub lost: f32,
}

pub(super) fn delays(sim: &Sim, count: usize) -> Vec<JunctionDelay> {
    sim.worst_junctions(count)
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[x, y, level, lost]| JunctionDelay { x, y, level, lost })
        .collect()
}

#[derive(uniffi::Record)]
pub struct DayResult {
    pub day: u32,
    pub workers: u32,
    pub on_time: u32,
    pub earned: u32,
    pub upkeep: u32,
}

pub(super) fn result(sim: &Sim) -> Option<DayResult> {
    let (day, upkeep) = sim.last_day_with_upkeep()?;
    Some(DayResult {
        day: day.day,
        workers: day.workers,
        on_time: day.on_time,
        earned: day.earned,
        upkeep,
    })
}

#[derive(uniffi::Record)]
pub struct Midnight {
    pub revision: u32,
    pub result: DayResult,
    pub worst: Option<JunctionDelay>,
    /// The card for this day. It replaces `result` and `worst`.
    #[uniffi(default = None)]
    pub report: Option<DayReport>,
}

impl Midnight {
    // Capture the junction on the step that paid the crew, even in a batch.
    pub(crate) fn step(sim: &Sim, previous: Option<u32>) -> Option<Self> {
        let result = result(sim)?;
        (Some(result.day) != previous).then(|| Self {
            revision: sim.edit_revision(),
            result,
            worst: delays(sim, 1).pop(),
            report: DayReport::read(sim),
        })
    }
}

#[derive(uniffi::Record)]
pub struct QueueAdvice {
    pub clock: String,
    pub node: u32,
    pub x: f32,
    pub y: f32,
    /// The title and the detail in one line. Read those instead.
    pub evidence: String,
    pub idea: String,
    /// How many wait, and which side they come from.
    #[uniffi(default = "")]
    pub title: String,
    /// "At 00:30, 86 s lane delay." and where they are going.
    #[uniffi(default = "")]
    pub detail: String,
}

/// The queue stays on screen while the clock runs, so say when it was read.
fn read_at(clock: &str, detail: &str) -> String {
    let time = clock.rsplit(", ").next().unwrap_or(clock);
    format!("At {time}, {detail}")
}

#[uniffi::export]
impl Game {
    pub fn queue_advice(&self) -> Option<QueueAdvice> {
        let state = self.0.lock().unwrap();
        let report = state.sim.queue_advice()?;
        let clock = state.sim.clock();
        Some(QueueAdvice {
            detail: read_at(&clock, &report.detail),
            clock,
            node: report.node,
            x: report.x,
            y: report.y,
            evidence: format!("{} · {}", report.title, report.detail),
            idea: report.idea,
            title: report.title,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::read_at;

    #[test]
    fn a_queue_says_when_it_was_read() {
        assert_eq!(
            read_at("Day 13, 00:30", "86 s lane delay."),
            "At 00:30, 86 s lane delay."
        );
    }
}
