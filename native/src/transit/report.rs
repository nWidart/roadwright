//! The performance of a bus line, day by day. See
//! `app/src/transit/performance.ts`.
use crate::Game;
use crate::words::{count, dollars, round, signed};
use serde::Deserialize;
use sim_wasm::Sim;

/// A day in `Sim::bus_history`.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    day: u32,
    partial: bool,
    fares: Option<f64>,
    funding: Option<f64>,
    costs: Option<f64>,
    partial_finances: bool,
    from: Option<String>,
    boarded: u32,
    shopping: u32,
    completed: u32,
    avg_wait: Option<f64>,
    cars: Option<u32>,
    connections: u32,
    missed_connections: u32,
    missed: u32,
    departures: u32,
    full: u32,
    left: u32,
    pressure: Vec<Pressure>,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pressure {
    stop: u32,
    full: u32,
    left: u32,
    missed: u32,
    missed_connections: u32,
}

/// The parts of a line in `Sim::bus_lines` that this report needs.
#[derive(Deserialize)]
struct Line {
    id: u32,
    paused: bool,
    broken: bool,
    stops: Vec<[f32; 2]>,
    buses: Vec<serde::de::IgnoredAny>,
    waiting: Vec<u32>,
    boarded: u32,
    completed: u32,
    missed: u32,
}

#[derive(Deserialize)]
struct Station {
    name: String,
    pos: [f32; 2],
}

/// One figure of a day. The first six are charts, in this order.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusFigure {
    /// "Boardings".
    pub title: String,
    /// "12", "14 min" or "—" without a reading.
    pub value: String,
    /// The same without a unit, over a bar.
    pub short: String,
    /// For the height of the bar. None without a reading.
    pub amount: Option<f64>,
    /// "3 from another line".
    pub caption: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusMoney {
    pub title: String,
    pub value: String,
    /// The line lost money.
    pub loss: bool,
}

/// A stop where people wait too long or buses are full.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StopPressure {
    /// The place of the stop on the line, from 1.
    pub number: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// "3 waiting now · 2 full · 4 left behind".
    pub detail: String,
}

/// One day of a line. A text is empty where the web shows none.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusReportDay {
    pub day: u32,
    /// "Day 3", "Day 4 · so far" or "Day 1 · partial".
    pub title: String,
    /// Part of a day, so write a star beside its number.
    pub partial: bool,
    /// Fares, funding, running costs and the result. Empty for a day before
    /// the records began.
    pub money: Vec<BusMoney>,
    pub money_note: String,
    /// How the boardings divide into commutes and shopping, in numbered towns.
    pub trips: String,
    pub figures: Vec<BusFigure>,
    /// Under the charts.
    pub recording: String,
    /// The worst stop first.
    pub pressure: Vec<StopPressure>,
    /// Why there is no such stop.
    pub no_pressure: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusReport {
    /// "2 buses · 3 stops · 40 total boardings · 31 completed · 2 gave up waiting".
    pub summary: String,
    /// The oldest first. The last one is today.
    pub days: Vec<BusReportDay>,
    /// How the bonus and the ratings work, in numbered towns.
    pub rules: String,
    /// The paragraphs of "How we count".
    pub guide: Vec<String>,
}

const GUIDE: [&str; 3] = [
    "Every boarding counts, including the second bus. Only the final line gets a completed trip when the rider reaches the door. We estimate one car trip avoided per completed trip if a driving route existed and walking the whole way was unavailable at departure.",
    "Wait runs from reaching the queue to boarding, in game minutes. Giving up counts separately. A connection is made on the second boarding and missed only when that wait times out.",
    "Full buses count each time they leave a stop with no seats free. Left behind counts riders still waiting in that direction each time. Line totals include former stops. Only current stops appear below the charts.",
];

const RULES: &str = "The $6 bonus depends on reaching the final stop within twice the empty-road drive plus 10 s. Shift attendance depends on reaching work. Commute ratings include both walks, waits and transfers. Less frequent buses get no extra allowance.";

/// The average wait in game minutes, "<1" for a short one.
fn wait(seconds: f64) -> String {
    let minutes = seconds * 6.;
    if minutes > 0. && minutes < 1. {
        "<1".into()
    } else {
        format!("{}", round(minutes))
    }
}

fn figures(day: &Day) -> Vec<BusFigure> {
    let number = |title: &str, amount: Option<u32>, caption: String| {
        let short = amount.map_or("—".into(), |n| n.to_string());
        BusFigure {
            title: title.into(),
            value: short.clone(),
            short,
            amount: amount.map(f64::from),
            caption,
        }
    };
    let short = day.avg_wait.map_or("—".into(), wait);
    vec![
        number(
            "Boardings",
            Some(day.boarded),
            format!("{} from another line", day.connections),
        ),
        number(
            "Completed trips",
            Some(day.completed),
            "At the destination door".into(),
        ),
        number(
            "Est. car trips avoided",
            day.cars,
            if day.cars.is_some() {
                "Excludes walkable trips"
            } else {
                "Missing departure data"
            }
            .into(),
        ),
        BusFigure {
            title: "Average wait".into(),
            value: if day.avg_wait.is_some() {
                format!("{short} min")
            } else {
                short.clone()
            },
            short,
            amount: day.avg_wait,
            caption: format!("{} gave up waiting", day.missed),
        },
        number(
            "Full departures",
            Some(day.full),
            format!("{} departures · {} left behind", day.departures, day.left),
        ),
        number(
            "Missed connections",
            Some(day.missed_connections),
            format!("{} connections made", day.connections),
        ),
    ]
}

/// The four sums, once the town kept them for the whole line.
fn money(day: &Day) -> Vec<BusMoney> {
    let (Some(fares), Some(funding), Some(costs)) = (day.fares, day.funding, day.costs) else {
        return Vec::new();
    };
    let result = fares + funding - costs;
    let row = |title: &str, value: String, loss| BusMoney {
        title: title.into(),
        value,
        loss,
    };
    vec![
        row("Fares", dollars(fares), false),
        row("Funding", dollars(funding), false),
        row("Running costs", dollars(costs), false),
        row("Operating result", signed(result), result < 0.),
    ]
}

/// People who wait now count only for today.
fn pressure(line: &Line, day: &Day, today: bool, stations: &[Station]) -> Vec<StopPressure> {
    let mut rows: Vec<(Pressure, u32)> = (0..line.stops.len())
        .map(|stop| {
            let known = day.pressure.iter().find(|p| p.stop as usize == stop);
            let record = Pressure {
                stop: stop as u32,
                ..known.cloned().unwrap_or_default()
            };
            (record, if today { line.waiting[stop] } else { 0 })
        })
        .filter(|(p, waiting)| *waiting > 0 || p.full > 0 || p.missed > 0)
        .collect();
    rows.sort_by_key(|(p, waiting)| std::cmp::Reverse((p.left, p.missed, *waiting, p.full)));
    let row = |(p, waiting): (Pressure, u32)| {
        let pos = line.stops[p.stop as usize];
        let parts = [
            (waiting, "waiting now"),
            (p.full, "full"),
            (p.left, "left behind"),
            (p.missed, "gave up"),
            (p.missed_connections, "missed a connection"),
        ];
        let parts = parts.iter().filter(|(n, _)| *n > 0);
        let parts: Vec<_> = parts.map(|(n, what)| format!("{n} {what}")).collect();
        StopPressure {
            number: p.stop + 1,
            name: (stations.iter().find(|station| station.pos == pos))
                .map(|station| station.name.clone())
                .unwrap_or_default(),
            x: pos[0],
            y: pos[1],
            detail: parts.join(" · "),
        }
    };
    rows.into_iter().map(row).collect()
}

fn report(sim: &Sim, id: u32) -> Option<BusReport> {
    let lines: Vec<Line> = serde_json::from_str(&sim.bus_lines()).expect("lines of this build");
    let line = lines.into_iter().find(|line| line.id == id)?;
    let stations: Vec<Station> =
        serde_json::from_str(&sim.bus_stops()).expect("the stops of this build");
    let history: Vec<Day> =
        serde_json::from_str(&sim.bus_history(id)).expect("the history of this build");
    Some(words(&line, &stations, &history, sim.generated_play()))
}

/// `generated` is a numbered town, where only commutes earn funding.
fn words(line: &Line, stations: &[Station], history: &[Day], generated: bool) -> BusReport {
    let single = history.len() == 1;
    let days = history.iter().enumerate().map(|(i, day)| {
        let today = i + 1 == history.len();
        let money = money(day);
        let trips = format!(
            "{} commute boardings · {} shopping boardings, including returns and transfers. Only commutes earn funding.",
            day.boarded.saturating_sub(day.shopping),
            day.shopping
        );
        let began = day.from.as_ref().map(|from| format!("Recording began at {from}. "));
        let compare = if single {
            "Daily comparisons start at midnight."
        } else {
            "Select a bar to compare days. * Partial day."
        };
        let pressure = pressure(line, day, today, stations);
        BusReportDay {
            day: day.day,
            title: format!(
                "Day {}{}",
                day.day,
                match (today, day.partial) {
                    (true, _) => " · so far",
                    (_, true) => " · partial",
                    _ => "",
                }
            ),
            partial: today || day.partial,
            money_note: if money.is_empty() {
                "Financial records start after this day.".into()
            } else {
                format!(
                    "{}Riders pay once. Each line earns funding at drop-off. Purchases are in City finances.",
                    if day.partial_finances { "Recorded since loading. " } else { "" }
                )
            },
            money,
            trips: if generated { trips } else { String::new() },
            figures: figures(day),
            recording: format!("{}{compare} A dash means no reading.", began.unwrap_or_default()),
            no_pressure: if !pressure.is_empty() {
                String::new()
            } else if day.departures > 0 {
                "No full buses or timeouts at current stops.".into()
            } else {
                "No departures recorded.".into()
            },
            pressure,
        }
    });
    BusReport {
        summary: format!(
            "{}{} · {} stops · {} total boardings · {} completed · {} gave up waiting",
            if line.paused {
                "Paused · "
            } else if line.broken {
                "No route · "
            } else {
                ""
            },
            count(line.buses.len() as u32, "bus", "buses"),
            line.stops.len(),
            line.boarded,
            line.completed,
            line.missed
        ),
        days: days.collect(),
        rules: if generated {
            RULES.into()
        } else {
            String::new()
        },
        guide: GUIDE.map(String::from).into(),
    }
}

#[uniffi::export]
impl Game {
    /// Up to seven days of a line. None once the line is gone.
    pub fn bus_report(&self, id: u32) -> Option<BusReport> {
        report(&self.0.lock().unwrap().sim, id)
    }
}

#[cfg(test)]
mod tests;
