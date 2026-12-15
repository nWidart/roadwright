//! One fleet belongs to the town. Lines keep their requested size while
//! paused, but their vehicles are available to any other route.
use super::*;
use crate::save::saved;
use serde_json::{Value, json};

pub(super) const BUS_PRICE: i32 = 800;
pub(super) const DAILY_COST: i32 = 60;
pub(super) const FARE: u32 = 3;
const BASE: u32 = 3;
const BONUS: u32 = 6;

// Give the feeder its share at the interchange. The time limit includes
// both waits, the access walk and both rides, ending at the last stop.
pub(super) fn grant(transfer: Transfer, elapsed: f32, alone: f32) -> u32 {
    let bonus = if elapsed <= 2. * alone + HOUR {
        BONUS
    } else {
        0
    };
    match transfer {
        Transfer::Direct => BASE + bonus,
        Transfer::Change { .. } => 1,
        Transfer::Onward => BASE - 1 + bonus,
    }
}

#[derive(Clone, Debug, Default)]
pub(in crate::town) struct Fleet {
    pub owned: u32,
    pub since: u64,
}
saved!(Fleet { owned, since });

impl Town {
    fn assigned(&self) -> u32 {
        self.lines
            .iter()
            .filter(|l| !l.settings.paused)
            .map(|l| l.buses.len() as u32)
            .sum()
    }

    pub(in crate::town) fn daily_service_cost(&self) -> f64 {
        let active = self
            .running_lines()
            .map(|line| {
                (0..24)
                    .map(|h| line.scheduled(step_at(2, h as f32 * HOUR)))
                    .sum::<usize>()
            })
            .sum::<usize>();
        active as f64 * DAILY_COST as f64 / 24.
    }

    pub(in crate::town) fn unfunded_lines(&self) -> usize {
        self.lines.iter().filter(|l| l.history.unfunded).count()
    }

    pub fn bus_finances(&self, world: &World) -> Value {
        let working = self
            .running_lines()
            .map(|l| l.scheduled(world.tick()))
            .sum::<usize>();
        json!({
            "cash": world.budget().money(), "free": world.budget().is_free(),
            "owned": self.fleet.owned, "available": self.fleet.owned - self.assigned(),
            "running": working, "price": BUS_PRICE, "daily": DAILY_COST,
            "fare": FARE, "funding": BASE + BONUS, "baseFunding": BASE,
            "today": world.budget().accounts.today, "last": world.budget().accounts.last,
            "midnight": world.budget().accounts.latest().map(|d| json!({
                "residential":d.assessment.residential,"commercial":d.assessment.commercial,
                "maintenance":d.assessment.maintenance,"relief":d.relief,"toll":d.toll,
                "workers":d.workers,"base":d.base
            })),
            "unfunded": self.unfunded_lines(),
        })
    }

    // Only called after every route and settings check. Failure leaves the
    // old service, passengers, stops and treasury untouched.
    pub(super) fn acquire(&mut self, world: &mut World, extra: usize) -> Result<(), String> {
        let available = self.fleet.owned - self.assigned();
        let buy = (extra as u32).saturating_sub(available);
        if buy > 0 {
            let cost = buy as i32 * BUS_PRICE;
            world.budget_mut().pay_for_buses(cost).ok_or_else(|| {
                format!(
                    "Buying {buy} more costs ${cost}. You have ${}.",
                    world.budget().money()
                )
            })?;
            self.fleet.owned += buy;
        }
        Ok(())
    }

    /// Move the last bus so that every other bus keeps its number and
    /// passengers. Recheck occupancy because time passes in the manager.
    pub fn move_bus(&mut self, world: &mut World, from: u32, to: u32) -> bool {
        let find = |id| {
            self.lines
                .iter()
                .position(|l| l.id == id && !l.settings.paused)
        };
        let (Some(source), Some(target)) = (find(from), find(to)) else {
            return false;
        };
        let last = self.lines[source].buses.len() - 1;
        let next = &self.lines[target];
        if source == target
            || last == 0
            || next.buses[0].ready == u64::MAX
            || !Line::settings_ok(next.buses.len() + 1, next.interval)
            || self
                .entities
                .query::<&Person>()
                .iter()
                .any(|p| matches!(p.place, Place::Bus(r) if r.line == from && r.bus == Some(last)))
        {
            return false;
        }
        for [_, count] in &mut self.lines[source].schedule.periods {
            *count = (*count).min(last as u8);
        }
        let peak = self.lines[target].buses.len() as u8;
        for [_, count] in &mut self.lines[target].schedule.periods {
            if *count == peak {
                *count += 1;
            }
        }
        self.lines[source].withdraw(world, last);
        self.lines[target].buses.push(Bus::parked(world.tick()));
        self.lines[source].respace(world);
        self.lines[target].respace(world);
        true
    }

    /// Buy service in whole dollars. A dollar covers 40 bus steps at
    /// today's rates. Keep unused time through edits, pauses and saves.
    pub(in crate::town) fn run_fleet(&mut self, world: &mut World) {
        if world.budget().is_free() {
            return;
        }
        let now = world.tick();
        let per_day = ticks(DAY) as u32;
        for i in 0..self.lines.len() {
            let line = &mut self.lines[i];
            if line.settings.paused || line.buses[0].ready == u64::MAX {
                continue;
            }
            let units = line.scheduled(now) as u32 * DAILY_COST as u32;
            let history = &mut line.history;
            if history.credit < units {
                if !world.budget_mut().pay_for_service() {
                    let id = line.id;
                    self.pause_line(world, id, true);
                    self.lines[i].history.unfunded = true;
                    continue;
                }
                history.credit += per_day;
                history.today(now).money.costs += 1;
            }
            history.credit -= units;
        }
    }

    pub(crate) fn inherit_fleet(&mut self, tick: u64) {
        self.fleet.owned = self.lines.iter().map(|l| l.buses.len() as u32).sum();
        self.fleet.since = tick;
    }

    pub(super) fn fleet_valid(&self, tick: u64) -> bool {
        self.fleet.since <= tick
            && self.assigned() <= self.fleet.owned
            && self.lines.iter().all(|l| {
                l.history.credit < ticks(DAY) as u32 && (!l.history.unfunded || l.settings.paused)
            })
    }
}
