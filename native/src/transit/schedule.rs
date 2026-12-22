//! The demand of each hour beside the periods of a schedule. See
//! `app/src/transit/schedule.ts`.
use super::planning::{BusProposal, Line, Plan};
use crate::Game;
use crate::words::{count, round};
use serde::Deserialize;
use sim_wasm::Sim;

#[derive(Deserialize)]
struct Day {
    /// For each hour: boardings, missed trips and the peak load.
    hourly: Vec<[u32; 3]>,
}

/// What each period of a schedule is called, by how many there are.
fn period_names(periods: usize) -> Vec<String> {
    let names: &[&str] = match periods {
        1 => &["All day"],
        3 => &["Daytime", "Evening", "Night"],
        4 => &["Morning", "Daytime", "Evening", "Night"],
        5 => &["Morning", "Daytime", "Evening", "Late", "Night"],
        _ => return (1..=periods).map(|n| format!("Period {n}")).collect(),
    };
    names.iter().map(|name| (*name).into()).collect()
}

/// The period that an hour falls in. The last one runs past midnight.
fn period_at(starts: &[u32], hour: u32) -> usize {
    match starts.iter().position(|&start| start > hour) {
        None | Some(0) => starts.len() - 1,
        Some(next) => next - 1,
    }
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusDemand {
    /// Trips for each hour of the day once the line has carried people,
    /// before that the shifts that start or end in reach.
    pub hours: Vec<u32>,
    /// "Boardings + missed trips · 3 days" or where the estimate comes from.
    pub legend: String,
    /// "08:00 · 12 trips · Peak load 75% · Morning" for each hour.
    pub readings: Vec<String>,
    /// "Morning", "Daytime" and so on, for each period.
    pub names: Vec<String>,
    /// The period of the town clock.
    pub current: u32,
    /// Why the chart is empty: "No commuters in reach yet".
    pub nobody: String,
}

/// `history` is that of a line with this many seats in a bus, or empty.
fn describe(history: &[Day], seats: u32, shifts: Vec<u32>, starts: &[u32], now: u32) -> BusDemand {
    let of_hour = |hour: usize| history.iter().map(move |day| day.hourly[hour]);
    let riders: Vec<u32> = (0..24)
        .map(|hour| {
            let trips = of_hour(hour).map(|[boarded, missed, _]| boarded + missed);
            trips.sum()
        })
        .collect();
    let measured = riders.iter().any(|&n| n > 0);
    let hours = if measured { riders } else { shifts };
    let names = period_names(starts.len());
    let readings = hours.iter().enumerate().map(|(hour, n)| {
        let what = if measured {
            let peak = of_hour(hour).map(|row| row[2]).max().unwrap_or(0);
            let load = round(100. * f64::from(peak) / f64::from(seats));
            format!("{n} trips · Peak load {load}%")
        } else {
            format!("{n} shifts")
        };
        let period = &names[period_at(starts, hour as u32)];
        format!("{hour:02}:00 · {what} · {period}")
    });
    BusDemand {
        readings: readings.collect(),
        legend: if measured {
            let days = count(history.len() as u32, "day", "days");
            format!("Boardings + missed trips · {days}")
        } else {
            "Estimated shift starts and ends within reach".into()
        },
        nobody: if hours.iter().any(|&n| n > 0) {
            String::new()
        } else {
            "No commuters in reach yet".into()
        },
        current: period_at(starts, now) as u32,
        hours,
        names,
    }
}

fn demand(sim: &Sim, draft: &BusProposal) -> BusDemand {
    let plan = Plan::read(sim, &draft.stops, draft.id);
    let line = Line::read(sim).into_iter().find(|line| line.id == draft.id);
    let (history, seats) = match line {
        Some(line) => {
            let history = serde_json::from_str(&sim.bus_history(line.id));
            (history.expect("the history of this build"), line.seats)
        }
        None => (Vec::new(), 1),
    };
    let periods = draft.periods.as_chunks::<2>().0.iter();
    let starts: Vec<u32> = periods.map(|period| period[0].into()).collect();
    // The clock reads "Day 3 07:12".
    let clock = sim.clock();
    let hour = clock.rsplit(' ').next().and_then(|time| time.get(..2));
    let now = hour.and_then(|hour| hour.parse().ok()).unwrap_or(0);
    describe(&history, seats, plan.shifts, &starts, now)
}

#[uniffi::export]
impl Game {
    /// The demand of each hour for a draft, with the names of its periods.
    /// None for what `bus_draft_notes` refuses too.
    pub fn bus_demand(&self, draft: BusProposal) -> Option<BusDemand> {
        draft
            .valid()
            .then(|| demand(&self.0.lock().unwrap().sim, &draft))
    }
}

#[cfg(test)]
mod tests;
