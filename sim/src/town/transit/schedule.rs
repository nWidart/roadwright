//! A line reserves its peak fleet. Each period starts on a town clock
//! hour and ends when the next begins, including the wrap over midnight.
use super::*;
use crate::save::{LoadError, Reader, Saved};

#[derive(Clone, Debug, Default)]
pub(in crate::town) struct Schedule {
    // An empty list means the whole fleet runs all day, as in older towns.
    pub(super) periods: Vec<[u8; 2]>,
    pub(super) last_departure: Option<u64>,
}

impl Schedule {
    pub(super) fn valid(&self, fleet: usize, now: u64) -> bool {
        let p = &self.periods;
        self.last_departure.is_none_or(|tick| tick <= now)
            && (p.is_empty()
                || ((3..=5).contains(&p.len())
                    && p.iter().all(|[start, _]| *start < 24)
                    && p.windows(2).all(|pair| pair[0][0] < pair[1][0])
                    && p.iter().map(|period| period[1] as usize).max() == Some(fleet)))
    }
}

impl Saved for Schedule {
    fn write(&self, out: &mut Vec<u8>) {
        self.periods.write(out);
        self.last_departure.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < crate::save::BUS_SCHEDULES {
            return Ok(Self::default());
        }
        Ok(Self {
            periods: Saved::read(from)?,
            last_departure: Saved::read(from)?,
        })
    }
}

pub(super) fn hour(tick: u64) -> usize {
    (clock(tick) / HOUR) as usize % 24
}

impl Line {
    pub(super) fn scheduled(&self, tick: u64) -> usize {
        let periods = &self.schedule.periods;
        if periods.is_empty() {
            return self.buses.len();
        }
        let hour = hour(tick);
        periods
            .iter()
            .rev()
            .find(|p| p[0] as usize <= hour)
            .unwrap_or_else(|| periods.last().unwrap())[1] as usize
    }

    // A bus that goes off duty before reaching a stop will only drop
    // riders off. Exclude it from the shelter's next pickup estimates.
    pub(super) fn serves_until(&self, tick: u64, index: usize, seconds: f32) -> bool {
        let now = clock(tick);
        self.schedule.periods.iter().all(|&[start, count]| {
            let at = start as f32 * HOUR;
            index < count as usize || seconds < if at <= now { at + DAY - now } else { at - now }
        })
    }

    pub(super) fn spacing(&self, times: &[f32], now: u64) -> f32 {
        (times.iter().sum::<f32>() / self.scheduled(now).max(1) as f32).max(self.interval as f32)
    }

    // Recalculate from the last actual departure. A faster period should
    // not inherit a long wait, nor should an edit send two buses together.
    pub(super) fn respace(&mut self, world: &World) {
        if let Some(last) = self.schedule.last_departure
            && let Some(times) = self.travel_times(world)
        {
            self.next = last + ticks(self.spacing(&times, world.tick()));
        }
    }
}
