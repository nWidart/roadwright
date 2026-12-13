//! Recurring income and bills are kept apart from capital spending and awards.
use super::{FLOOR, Ledger};
use crate::save::saved;
use serde::Serialize;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Assessment {
    pub residential: u32,
    pub commercial: u32,
    pub maintenance: u32,
}
saved!(Assessment {
    residential,
    commercial,
    maintenance
});

/// The first $500 of infrastructure is maintained for free. Round once
/// across the whole network so splitting roads can't reduce the bill.
pub(crate) fn upkeep(value: f32) -> u32 {
    // After $30,000 of maintained roads, shared crews halve the
    // marginal cost. Existing streets still cost the same.
    let paid = (value - 500.).max(0.);
    ((paid + paid.min(30_000.)) * 0.01).round() as u32
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Statement {
    pub day: u32,
    pub free: bool,
    pub activity: Ledger,
    pub base: u32,
    pub workers: u32,
    pub toll: u32,
    pub assessment: Assessment,
    pub relief: u32,
}
saved!(Statement {
    day,
    free,
    activity,
    base,
    workers,
    toll,
    assessment,
    relief
});

impl Statement {
    pub(super) fn income(&self) -> u32 {
        self.base
            + self.workers
            + self.toll
            + self.assessment.residential
            + self.assessment.commercial
    }

    pub(super) fn settle(&mut self, cash: i32) -> i32 {
        let due = self.assessment.maintenance;
        let available = (cash as u32)
            .saturating_add(self.income())
            .saturating_sub(FLOOR);
        self.relief = due.saturating_sub(available);
        self.income() as i32 - (due - self.relief) as i32
    }

    pub(crate) fn operating(&self) -> i64 {
        let a = self.activity;
        self.income() as i64 + a.deliveries as i64 + a.fares as i64 + a.funding as i64
            - a.costs as i64
            - self.assessment.maintenance as i64
    }

    pub(crate) fn net(&self) -> i64 {
        let a = self.activity;
        self.operating() + a.letters as i64 + a.grants as i64 + self.relief as i64
            - a.purchases as i64
            - a.roads as i64
    }
}
