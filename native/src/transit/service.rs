//! What the bus tool does around a draft: names for a new line, saving, the
//! schedule and moving a bus. See `app/src/transit/buses.ts`, `schedule.ts`
//! and `manager.ts`.
use super::planning::Line;
use super::{BusEdit, BusProposal, BusResult};
use crate::Game;
use serde::Deserialize;
use sim_wasm::Sim;

/// The colours in `palette` of `manager.ts`.
const COLOURS: u32 = 8;
/// The most letters in the name of a line.
const NAME_LIMIT: usize = 32;
/// The most buses on a line.
pub(super) const MOST: u32 = 6;

#[derive(Deserialize)]
struct Label {
    id: u32,
    name: String,
    colour: Option<u32>,
}

impl Label {
    fn colour(&self) -> u32 {
        self.colour.unwrap_or(self.id.saturating_sub(1)) % COLOURS
    }
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct NewBusLine {
    pub name: String,
    /// A place in the eight colours.
    pub colour: u8,
}

fn new_line(lines: &[Label], copy: u32) -> NewBusLine {
    let next = 1 + lines.iter().map(|line| line.id).max().unwrap_or(0);
    let free = (0..COLOURS).find(|colour| lines.iter().all(|line| line.colour() != *colour));
    NewBusLine {
        name: match lines.iter().find(|line| line.id == copy) {
            Some(line) => {
                let name = format!("Copy of {}", line.name);
                name.chars().take(NAME_LIMIT).collect()
            }
            None => format!("Line {next}"),
        },
        colour: free.unwrap_or((next - 1) % COLOURS) as u8,
    }
}

/// How the buttons beside a period change its buses. None for a button that
/// can do nothing.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusPeriodSteps {
    /// "All day", "Morning", "Daytime", "Evening", "Late" or "Night".
    pub label: String,
    /// One bus more, which is also the next shorter gap.
    pub more: Option<u32>,
    pub fewer: Option<u32>,
    /// The buses for the next longer gap. Buses over the limit do nothing, so
    /// this skips them.
    pub longer: Option<u32>,
}

fn label(i: usize, periods: usize) -> String {
    let names: &[&str] = match periods {
        1 => &["All day"],
        3 => &["Daytime", "Evening", "Night"],
        4 => &["Morning", "Daytime", "Evening", "Night"],
        5 => &["Morning", "Daytime", "Evening", "Late", "Night"],
        _ => &[],
    };
    names
        .get(i)
        .map_or_else(|| format!("Period {}", i + 1), |name| name.to_string())
}

fn steps(i: usize, periods: usize, buses: u32, limit: u32) -> BusPeriodSteps {
    let fewer = buses.checked_sub(1);
    BusPeriodSteps {
        label: label(i, periods),
        more: (buses < MOST && buses < limit).then_some(buses + 1),
        fewer,
        longer: if buses > limit {
            Some(limit - 1)
        } else {
            fewer
        },
    }
}

/// One bar of the chart of demand.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusHour {
    pub demand: u32,
    /// "07:00 · 12 trips · Peak load 85% · Morning" or
    /// "07:00 · 3 shifts · Morning".
    pub reading: String,
    /// The place of the period that runs at this hour.
    pub period: u32,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusSchedule {
    pub periods: Vec<BusPeriodSteps>,
    /// The 24 hours of a day.
    pub hours: Vec<BusHour>,
    /// What the chart shows: "Boardings + missed trips · 3 days".
    pub legend: String,
    /// "No commuters in reach yet", for a chart without bars.
    pub no_demand: String,
}

#[derive(Deserialize)]
struct History {
    /// Boardings, missed trips and the peak load of each hour.
    hourly: Vec<[u32; 3]>,
}

#[derive(Deserialize)]
struct Shifts {
    shifts: Vec<u32>,
    seconds: f64,
}

fn period_at(periods: &[(u32, u32)], hour: u32) -> usize {
    // Before the first start the last period of the day before still runs.
    (periods.iter().rposition(|period| period.0 <= hour)).unwrap_or(periods.len() - 1)
}

fn hours(
    history: &[History],
    seats: u32,
    shifts: &[u32],
    periods: &[(u32, u32)],
) -> (Vec<BusHour>, bool) {
    let sum = |hour: usize| -> u32 {
        let days = history.iter();
        days.map(|day| day.hourly[hour][0] + day.hourly[hour][1])
            .sum()
    };
    let measured = (0..24).any(|hour| sum(hour) > 0);
    let bars = (0..24).map(|hour| {
        let period = period_at(periods, hour as u32);
        let demand = if measured { sum(hour) } else { shifts[hour] };
        let what = if measured {
            let load = history.iter().map(|day| day.hourly[hour][2]).max();
            let share = f64::from(load.unwrap_or(0)) / f64::from(seats.max(1));
            format!("trips · Peak load {}%", crate::words::round(share * 100.))
        } else {
            "shifts".into()
        };
        let label = label(period, periods.len());
        BusHour {
            demand,
            reading: format!("{hour:02}:00 · {demand} {what} · {label}"),
            period: period as u32,
        }
    });
    (bars.collect(), measured)
}

fn schedule(sim: &Sim, draft: &BusProposal) -> BusSchedule {
    let periods = draft.hours();
    let plan: Shifts = serde_json::from_str(&sim.bus_plan(&draft.stops, Some(draft.id)))
        .expect("a plan of this build");
    let line = (draft.id != 0)
        .then(|| Line::read(sim).into_iter().find(|line| line.id == draft.id))
        .flatten();
    let history: Vec<History> = if line.is_some() {
        serde_json::from_str(&sim.bus_history(draft.id)).expect("the history of this build")
    } else {
        Vec::new()
    };
    let seats = line.map_or(1, |line| line.seats);
    let (hours, measured) = hours(&history, seats, &plan.shifts, &periods);
    let limit = draft.limit(plan.seconds);
    BusSchedule {
        periods: (periods.iter().enumerate())
            .map(|(i, period)| steps(i, periods.len(), period.1, limit))
            .collect(),
        legend: if measured {
            let days = crate::words::count(history.len() as u32, "day", "days");
            format!("Boardings + missed trips · {days}")
        } else {
            "Estimated shift starts and ends within reach".into()
        },
        no_demand: if hours.iter().all(|hour| hour.demand == 0) {
            "No commuters in reach yet".into()
        } else {
            String::new()
        },
        hours,
    }
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusTarget {
    pub id: u32,
    pub name: String,
}

/// Moving the last bus of a line to another one.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusMove {
    /// "Bus 3".
    pub bus: String,
    pub targets: Vec<BusTarget>,
    /// "Wait for Bus 3 to empty before moving it." while it has passengers.
    pub wait: String,
}

pub(super) fn bus_move(lines: &[Line], id: u32) -> Option<BusMove> {
    let line = lines.iter().find(|line| line.id == id)?;
    if line.paused || line.fleet() < 2 {
        return None;
    }
    let open =
        |other: &&Line| other.id != id && !other.paused && !other.broken && other.fleet() < MOST;
    let targets: Vec<_> = (lines.iter().filter(open))
        .map(|other| BusTarget {
            id: other.id,
            name: other.name.clone(),
        })
        .collect();
    let bus = format!("Bus {}", line.fleet());
    (!targets.is_empty()).then(|| BusMove {
        wait: if line.buses.last().is_some_and(|bus| bus.load > 0) {
            format!("Wait for {bus} to empty before moving it.")
        } else {
            String::new()
        },
        bus,
        targets,
    })
}

#[uniffi::export]
impl Game {
    /// The name and colour of a new line, or of a copy of the line with this
    /// number. 0 for a line that is not a copy.
    pub fn new_bus_line(&self, copy: u32) -> NewBusLine {
        let lines = self.bus_lines();
        let lines: Vec<Label> = serde_json::from_str(&lines).expect("the lines of this build");
        new_line(&lines, copy)
    }

    /// Save a draft with its name and colour. A new name alone must not move
    /// a stop or send a passenger away, so the service stays as it is then.
    pub fn save_bus_line(&self, draft: BusProposal, name: String, colour: u8) -> BusResult {
        let same = draft.id != 0
            && Line::read(&self.0.lock().unwrap().sim).iter().any(|line| {
                let periods = line.service().into_iter();
                line.id == draft.id
                    && line.interval == draft.interval
                    && line.stops.as_flattened() == draft.stops
                    && periods
                        .flat_map(|(start, buses)| [start, buses])
                        .eq(draft.periods.iter().map(|&value| u32::from(value)))
            });
        let id = if same {
            draft.id
        } else {
            let saved = self.change_bus(BusEdit::Service {
                id: draft.id,
                stops: draft.stops,
                periods: draft.periods,
                interval: draft.interval,
            });
            if !saved.problem.is_empty() {
                return saved;
            }
            saved.id
        };
        self.change_bus(BusEdit::Label { id, name, colour })
    }

    /// The periods and the demand of a draft. None for a draft that
    /// `bus_draft_notes` refuses too.
    pub fn bus_schedule(&self, draft: BusProposal) -> Option<BusSchedule> {
        draft
            .valid()
            .then(|| schedule(&self.0.lock().unwrap().sim, &draft))
    }

    /// None when no other line can take a bus of this one.
    pub fn bus_move(&self, id: u32) -> Option<BusMove> {
        bus_move(&Line::read(&self.0.lock().unwrap().sim), id)
    }
}

#[cfg(test)]
mod tests;
