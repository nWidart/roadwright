//! What to say while the player plans a bus line. The web works this out in
//! `app/src/transit/finance.ts`, `timetable.ts` and `buses.ts`.
use super::valid_stops;
use crate::Game;
use crate::money::Finances;
use crate::words::{count, dollars, duration};
use serde::Deserialize;
use sim_wasm::Sim;

/// `Sim::bus_plan`, without what only the map draws.
#[derive(Deserialize)]
pub(super) struct Plan {
    pub problem: Option<String>,
    pub residents: Vec<u32>,
    pub jobs: Vec<u32>,
    pub demand: u32,
    pub connections: u32,
    pub gained: u32,
    pub lost: u32,
    /// A round trip.
    pub seconds: f64,
    /// From the first stop to each stop.
    pub times: Vec<f64>,
    /// Shift starts and ends in reach, for each hour.
    pub shifts: Vec<u32>,
}

impl Plan {
    pub fn read(sim: &Sim, stops: &[f32], line: u32) -> Self {
        serde_json::from_str(&sim.bus_plan(stops, Some(line))).expect("a plan of this build")
    }
}

/// A line in `Sim::bus_lines`.
#[derive(Deserialize)]
pub(super) struct Line {
    pub id: u32,
    pub name: String,
    pub colour: Option<u32>,
    pub paused: bool,
    pub broken: bool,
    pub unfunded: bool,
    pub hour: f64,
    /// The hour each period starts and its buses. Empty for one service all day.
    pub periods: Vec<(u32, u32)>,
    pub scheduled: u32,
    pub result: f64,
    pub stops: Vec<[f32; 2]>,
    pub interval: u32,
    pub seats: u32,
    pub buses: Vec<Bus>,
    pub waiting: Vec<u32>,
    pub boarded: u32,
    pub completed: u32,
    pub missed: u32,
}

#[derive(Deserialize)]
pub(super) struct Bus {
    pub load: u32,
    pub next: u32,
    pub at: u32,
    pub moving: bool,
}

impl Line {
    pub fn read(sim: &Sim) -> Vec<Self> {
        serde_json::from_str(&sim.bus_lines()).expect("the lines of this build")
    }

    pub fn fleet(&self) -> u32 {
        self.buses.len() as u32
    }

    /// The periods, with one that starts at midnight for a service all day.
    pub fn service(&self) -> Vec<(u32, u32)> {
        if self.periods.is_empty() {
            vec![(0, self.fleet())]
        } else {
            self.periods.clone()
        }
    }
}

/// Seconds between departures.
pub(super) fn gap(seconds: f64, buses: u32, interval: u32) -> f64 {
    (seconds / f64::from(buses)).max(interval.into())
}

/// What the buses of these periods cost in a full day.
pub(super) fn daily_cost(periods: &[(u32, u32)], daily: f64) -> f64 {
    let end = |i: usize| periods.get(i + 1).map_or(periods[0].0 + 24, |next| next.0);
    let hours = periods.iter().enumerate();
    let hours = hours.map(|(i, &(start, buses))| buses * (end(i) - start));
    f64::from(hours.sum::<u32>()) * daily / 24.
}

/// How long people wait for a bus, on average, while there is service.
fn wait_estimate(seconds: f64, interval: u32, periods: &[(u32, u32)]) -> String {
    let running = periods.iter().filter(|period| period.1 > 0);
    let waits = running.map(|period| gap(seconds, period.1, interval) / 2.);
    let (fast, slow) = waits.fold((f64::MAX, 0.), |(low, high): (f64, f64), wait| {
        (low.min(wait), high.max(wait))
    });
    let (fast, slow) = (duration(fast), duration(slow));
    if fast == slow {
        fast
    } else {
        format!("{fast}–{slow}")
    }
}

/// What it takes to run this many buses, for a line that has some now.
pub(super) struct Quote {
    pub changes: String,
    pub price: f64,
    pub short: bool,
    total: String,
}

impl Quote {
    pub fn new(f: &Finances, size: u32, assigned: u32) -> Self {
        let extra = size.saturating_sub(assigned);
        let reuse = extra.min(f.available);
        let buy = extra - reuse;
        let price = if f.free { 0. } else { f64::from(buy) * f.price };
        let left = f.cash - price;
        let mut changes = Vec::new();
        if reuse > 0 {
            changes.push(format!("Use {reuse} available"));
        }
        if buy > 0 {
            changes.push(format!("Buy {buy}"));
        }
        if size < assigned {
            changes.push(format!("Release {}", assigned - size));
        }
        Self {
            changes: changes.join(" · "),
            price,
            short: price > 0. && left < 0.,
            total: if left < 0. {
                format!("{} short", dollars(-left))
            } else {
                format!("{} left", dollars(left))
            },
        }
    }

    /// The payment, `when` it is due: "now" or "on save".
    pub fn payment(&self, when: &str) -> String {
        if self.price > 0. {
            format!("{} {when} · {}", dollars(self.price), self.total)
        } else {
            "No purchase".into()
        }
    }
}

fn break_even(f: &Finances, daily: f64, generated: bool) -> String {
    let best = (daily / (f.fare + f.funding)).ceil();
    let slow = (daily / (f.fare + f.base_funding)).ceil();
    let range = if best == slow {
        best.to_string()
    } else {
        format!("{best}–{slow}")
    };
    format!(
        "{}/day · {range} direct {} to break even",
        dollars(daily),
        if generated { "commutes" } else { "trips" }
    )
}

fn reach_text(plan: &Plan) -> String {
    let n = plan.demand + plan.connections;
    format!("{} in reach", count(n, "commuter", "commuters"))
}

/// A line can offer a new way to work without reaching any new household.
fn coverage(plan: &Plan, editing: bool) -> String {
    let mut change = Vec::new();
    if plan.gained > 0 {
        change.push(count(plan.gained, "gains access", "gain access"));
    }
    if plan.lost > 0 {
        change.push(count(plan.lost, "loses access", "lose access"));
    }
    if !change.is_empty() {
        return change.join(" · ");
    }
    match plan.demand + plan.connections {
        0 => "Connect homes to jobs or a shared stop".into(),
        _ if editing => "Coverage unchanged".into(),
        1 => "Already has access".into(),
        all => format!("All {all} already have access"),
    }
}

/// A line that the player is planning, with the fields of `BusEdit::Service`.
#[derive(Clone, uniffi::Record)]
pub struct BusProposal {
    /// 0 for a new line.
    pub id: u32,
    pub stops: Vec<f32>,
    /// The hour each period starts and its buses. `[0, buses]` for all day.
    pub periods: Vec<u8>,
    pub interval: u32,
}

impl BusProposal {
    /// Whether a draft can have these stops and periods.
    pub(super) fn valid(&self) -> bool {
        let hours = self.periods.as_chunks::<2>();
        let ordered = hours.0.is_sorted_by(|a, b| a[0] < b[0]);
        let day = hours.0.last().is_some_and(|last| last[0] < 24);
        valid_stops(&self.stops) && hours.1.is_empty() && ordered && day
    }
}

/// The name and the colour that a line starts with.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusLabel {
    pub name: String,
    /// A place in the palette.
    pub colour: u8,
}

/// How many colours a line can take.
const COLOURS: u32 = 8;
/// The longest name of a line, in UTF-16 units, as the web counts.
const NAME: usize = 32;

/// A new line takes the next number and a colour that no line has yet.
fn new_label(lines: &[Line], copied: Option<&Line>) -> BusLabel {
    let next = 1 + lines.iter().map(|line| line.id).max().unwrap_or(0);
    let used = |colour| {
        let of = |line: &Line| line.colour.unwrap_or(line.id - 1) % COLOURS;
        lines.iter().any(|line| of(line) == colour)
    };
    let free = (0..COLOURS).find(|&colour| !used(colour));
    let mut name = match copied {
        Some(line) => format!("Copy of {}", line.name),
        None => format!("Line {next}"),
    };
    while name.encode_utf16().count() > NAME {
        name.pop();
    }
    BusLabel {
        name,
        colour: free.unwrap_or((next - 1) % COLOURS) as u8,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum CoverageChange {
    Same,
    Gain,
    Loss,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct PeriodNotes {
    /// The gap between buses: "1 h", "Off" with no buses, or "—" without a
    /// route.
    pub every: String,
    /// More buses would not come more often: "At limit".
    pub at_limit: bool,
}

/// The words beside a draft. A text is empty where the web shows none.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusDraftNotes {
    /// "12 residents · 4 jobs" for each stop.
    pub stops: Vec<String>,
    /// "3 commuters in reach", once there is a route.
    pub reach: String,
    /// "2 via transfer".
    pub transfer: String,
    pub coverage: String,
    pub coverage_change: CoverageChange,
    pub periods: Vec<PeriodNotes>,
    /// The most buses that the route and the gap have use for.
    pub limit: u32,
    /// Under the periods.
    pub schedule: String,
    /// Why this draft has no service: "Run at least one bus in one period."
    pub no_service: String,
    /// "Estimated service every 40 min", for one service all day.
    pub service: String,
    /// The round trip and the wait.
    pub wait: String,
    pub advice: String,
    /// "$120/day · 11–30 direct commutes to break even".
    pub break_even: String,
    pub fare: String,
    /// "Peak 2 buses · $120/day".
    pub peak: String,
    /// "Use 1 available · Buy 1", "Same fleet" or "Buses assigned on resume".
    pub fleet: String,
    /// The same in the schedule: "Fleet assigned on resume" for a paused line.
    pub fleet_in_schedule: String,
    /// "$250 now · $90 left".
    pub payment: String,
    /// The same in a schedule that is not saved yet: "$250 on save · $90 left".
    pub payment_on_save: String,
    /// There is too little money for this fleet.
    pub short: bool,
    pub can_save: bool,
    /// "Use schedule" puts the periods in the draft. It costs nothing yet, so
    /// only the save asks for the money.
    pub can_use_schedule: bool,
}

fn draft_notes(sim: &Sim, draft: &BusProposal) -> BusDraftNotes {
    let f = Finances::read(sim);
    // Reading the lines counts every rider. A new line is not among them.
    let line = (draft.id != 0)
        .then(|| Line::read(sim).into_iter().find(|line| line.id == draft.id))
        .flatten();
    let line = line.as_ref();
    let plan = Plan::read(sim, &draft.stops, draft.id);
    let generated = sim.generated_play();
    let periods: Vec<(u32, u32)> = (draft.periods.as_chunks::<2>().0.iter())
        .map(|&[start, buses]| (start.into(), buses.into()))
        .collect();
    let buses = periods.iter().map(|period| period.1).max().unwrap_or(0);
    let valid = draft.stops.len() >= 4 && plan.problem.is_none();
    let running = valid && buses > 0;
    let paused = line.is_some_and(|line| line.paused);
    let assigned = line.filter(|line| !line.paused).map_or(0, Line::fleet);
    let quote = Quote::new(&f, buses, assigned);
    let short = !paused && quote.short;
    let changes = if quote.changes.is_empty() {
        "Same fleet".into()
    } else {
        quote.changes.clone()
    };
    let daily = daily_cost(&periods, f.daily);
    let limit = ((plan.seconds / f64::from(draft.interval.max(1))).ceil() as u32).max(1);
    let changed = line.is_none_or(|line| {
        line.interval != draft.interval
            || line.service() != periods
            || line.stops.as_flattened() != draft.stops
    });
    let text = |shown: bool, text: String| if shown { text } else { String::new() };
    BusDraftNotes {
        stops: (plan.residents.iter().zip(&plan.jobs))
            .map(|(residents, jobs)| format!("{residents} residents · {jobs} jobs"))
            .collect(),
        reach: text(valid, reach_text(&plan)),
        transfer: text(
            valid && plan.connections > 0,
            format!("{} via transfer", plan.connections),
        ),
        coverage: text(
            valid,
            format!(
                "{}{}",
                if paused { "If resumed · " } else { "" },
                coverage(&plan, line.is_some())
            ),
        ),
        coverage_change: match (plan.lost, plan.gained) {
            (1.., _) => CoverageChange::Loss,
            (0, 1..) => CoverageChange::Gain,
            _ => CoverageChange::Same,
        },
        periods: (periods.iter())
            .map(|&(_, buses)| PeriodNotes {
                every: match buses {
                    0 => "Off".into(),
                    _ if !valid => "—".into(),
                    _ => duration(gap(plan.seconds, buses, draft.interval)),
                },
                at_limit: valid && buses >= limit,
            })
            .collect(),
        limit,
        schedule: if valid && buses >= limit {
            "The minimum gap limits service. Extra buses won’t shorten the wait."
        } else {
            "Each period runs until the next starts. Set 0 buses for no service."
        }
        .into(),
        no_service: text(buses == 0, "Run at least one bus in one period.".into()),
        service: text(
            running && periods.len() == 1,
            format!(
                "Estimated service every {}",
                duration(gap(plan.seconds, buses, draft.interval))
            ),
        ),
        wait: if running && generated {
            format!(
                "Round trip {} · Estimated wait {} while running.",
                duration(plan.seconds),
                wait_estimate(plan.seconds, draft.interval, &periods)
            )
        } else {
            String::new()
        },
        advice: text(
            running && generated,
            if plan.demand + plan.connections > 0 {
                "Reach counts possible commuters. A long wait can make walking or driving faster. Try a shorter route or more buses at shift changes."
            } else {
                "No commutes covered. Place stops near both homes and workplaces."
            }
            .into(),
        ),
        break_even: text(!f.free, break_even(&f, daily, generated)),
        fare: text(
            !f.free,
            format!(
                "{} fare + up to {} funding per {}",
                dollars(f.fare),
                dollars(f.funding),
                if generated { "commute" } else { "trip" }
            ),
        ),
        peak: format!(
            "Peak {}{}",
            count(buses, "bus", "buses"),
            text(!f.free, format!(" · {}/day", dollars(daily)))
        ),
        fleet: if f.free {
            String::new()
        } else if paused {
            "Buses assigned on resume".into()
        } else {
            changes.clone()
        },
        fleet_in_schedule: if paused {
            "Fleet assigned on resume".into()
        } else if f.free {
            String::new()
        } else {
            changes
        },
        payment: text(!f.free && !paused, quote.payment("now")),
        payment_on_save: text(!f.free && !paused, quote.payment("on save")),
        short,
        can_save: buses > 0 && (valid || !changed) && !short,
        can_use_schedule: running,
    }
}

#[uniffi::export]
impl Game {
    /// The buses of a new line before the player changes them.
    pub fn default_bus_fleet(&self) -> u32 {
        if self.0.lock().unwrap().sim.free_build() {
            3
        } else {
            2
        }
    }

    /// Ask when the draft changes, and about once a second while it is open.
    /// None for stops or periods that no draft can have.
    pub fn bus_draft_notes(&self, draft: BusProposal) -> Option<BusDraftNotes> {
        draft
            .valid()
            .then(|| draft_notes(&self.0.lock().unwrap().sim, &draft))
    }

    /// The name and colour of a new line before the player changes them. It
    /// is a copy when `copied` is the number of a line, and 0 for none.
    pub fn new_bus_label(&self, copied: u32) -> BusLabel {
        let lines = Line::read(&self.0.lock().unwrap().sim);
        new_label(&lines, lines.iter().find(|line| line.id == copied))
    }
}

#[cfg(test)]
mod tests;
