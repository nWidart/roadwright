//! Like the browser, keep just the current session's last day of readings.
use crate::Game;
use sim_wasm::Sim;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TownReading {
    pub clock: String,
    pub people: u32,
    pub vehicles: u32,
    pub trips: Option<f64>,
    pub queues: u32,
    pub money: i32,
    pub happiness: Option<f64>,
}

pub(super) struct History {
    samples: Vec<TownReading>,
    steps: u32,
    interval: u32,
}

impl History {
    pub fn new(sim: &Sim) -> Self {
        let mut history = Self {
            samples: Vec::with_capacity(49),
            steps: 0,
            interval: (sim_wasm::steps_per_day() + 24) / 48,
        };
        history.record(sim);
        history
    }

    pub fn samples(&self) -> &[TownReading] {
        &self.samples
    }

    pub fn step(&mut self, sim: &Sim) {
        self.steps += 1;
        if self.steps == self.interval {
            self.steps = 0;
            self.record(sim);
        }
    }

    fn record(&mut self, sim: &Sim) {
        let glance = sim.glance();
        if self.samples.len() == 49 {
            self.samples.remove(0);
        }
        self.samples.push(TownReading {
            clock: sim.clock(),
            people: glance[0] as u32,
            vehicles: sim.vehicle_count() as u32,
            trips: (glance[4] >= 0.).then(|| (f64::from(glance[4]) * 10.).round() / 10.),
            queues: sim.queued_vehicles() as u32,
            money: sim.budget(),
            happiness: (glance[5] >= 0.).then(|| (f64::from(glance[5]) * 100.).round()),
        });
    }
}

#[uniffi::export]
impl Game {
    pub fn statistics(&self) -> Vec<TownReading> {
        self.0.lock().unwrap().history.samples.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_both_ends_of_one_day_and_leaves_missing_readings_blank() {
        let mut sim = Sim::new();
        let mut history = History::new(&sim);
        assert_eq!(history.samples[0].trips, None);
        assert_eq!(history.samples[0].happiness, None);
        let mut start = String::new();
        for step in 1..=history.interval * 50 {
            sim.step();
            history.step(&sim);
            if step == 2 * history.interval {
                start = sim.clock();
            }
        }
        assert_eq!(history.samples.len(), 49);
        assert_eq!(history.samples[0].clock, start);
        assert_eq!(history.samples.last().unwrap().clock, sim.clock());
    }

    #[test]
    fn history_follows_steps_inside_batches_and_resets_on_open() {
        let game = Game::with(sim_wasm::Sim::scenario("peak").unwrap());
        let stride = (sim_wasm::steps_per_day() + 24) / 48;
        let first = game.statistics();
        assert_eq!(first.len(), 1);
        game.advance(stride as u16 - 1);
        assert_eq!(game.statistics(), first);
        game.advance(2);
        let mut web = sim_wasm::Sim::scenario("peak").unwrap();
        for _ in 0..stride {
            web.step();
        }
        let readings = game.statistics();
        assert_eq!(readings.len(), 2);
        assert_eq!(readings[1].clock, web.clock());
        assert_eq!(readings[1].queues, web.queued_vehicles() as u32);
        assert_eq!(readings[1].vehicles, web.vehicle_count() as u32);
        assert_eq!(readings[1].money, web.budget());
        let before = game.save();
        let reopened = Game::with(sim_wasm::Sim::from_bytes(&before).unwrap());
        assert_eq!(reopened.statistics().len(), 1);
        assert_eq!(reopened.save(), before);
    }
}
