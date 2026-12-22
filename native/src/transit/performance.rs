//! How a line did on one day, in charts and words. See
//! `app/src/transit/performance.ts`.
use super::planning::Line;
use crate::Game;
use crate::words::{count, dollars, round, signed};
use serde::Deserialize;
use sim_wasm::Sim;

/// A row of `Sim::bus_history`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    day: u32,
    partial: bool,
    from: Option<String>,
    boarded: u32,
    shopping: u32,
    completed: u32,
    /// Seconds.
    avg_wait: Option<f64>,
    cars: Option<u32>,
    connections: u32,
    missed_connections: u32,
    missed: u32,
    departures: u32,
    full: u32,
    left: u32,
    pressure: Vec<Pressure>,
    fares: Option<f64>,
    funding: Option<f64>,
    costs: Option<f64>,
    partial_finances: bool,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pressure {
    stop: usize,
    full: u32,
    left: u32,
    missed: u32,
    missed_connections: u32,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusReportDay {
    pub day: u32,
    /// "Day 3", "Day 3 · partial" or, for today, "Day 3 · so far".
    pub title: String,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusReportMoney {
    pub fares: String,
    pub funding: String,
    pub costs: String,
    pub result: String,
    pub loss: bool,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusChart {
    pub title: String,
    /// The figure of the chosen day: "12", "8 min", or "—" without a reading.
    pub value: String,
    pub caption: String,
    /// One for each day, the oldest first.
    pub bars: Vec<BusBar>,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusBar {
    pub day: u32,
    pub value: String,
    /// From 0 to 1, against the best day.
    pub height: f32,
    /// "3", with a star when the day is not whole.
    pub label: String,
    /// "Day 3, Average wait: 8 min", for a screen reader.
    pub spoken: String,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct StopPressure {
    /// The place of the stop on the line, from 1.
    pub number: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// "3 waiting now · 2 full · 5 left behind".
    pub detail: String,
}

/// A text is empty where the web shows none.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusReport {
    pub day: u32,
    pub days: Vec<BusReportDay>,
    /// "2 buses · 3 stops · 40 total boardings · …".
    pub summary: String,
    /// None before the first day with financial records.
    pub money: Option<BusReportMoney>,
    pub money_note: String,
    /// Commutes and shopping, and what the bonus depends on. Only a numbered
    /// town has them.
    pub notes: Vec<String>,
    pub charts: Vec<BusChart>,
    pub charts_note: String,
    /// "Stop pressure · Day 3".
    pub pressure_title: String,
    pub pressure: Vec<StopPressure>,
    /// Why there is no row.
    pub no_pressure: String,
    /// The paragraphs under "How we count".
    pub guide: Vec<String>,
}

/// The reading of a chart: its title, its value and what stands below.
struct Measure {
    title: &'static str,
    read: fn(&Day) -> Option<f64>,
    caption: fn(&Day) -> String,
    minutes: bool,
}

const MEASURES: [Measure; 6] = [
    Measure {
        title: "Boardings",
        read: |d| Some(d.boarded.into()),
        caption: |d| format!("{} from another line", d.connections),
        minutes: false,
    },
    Measure {
        title: "Completed trips",
        read: |d| Some(d.completed.into()),
        caption: |_| "At the destination door".into(),
        minutes: false,
    },
    Measure {
        title: "Est. car trips avoided",
        read: |d| d.cars.map(f64::from),
        caption: |d| match d.cars {
            None => "Missing departure data".into(),
            Some(_) => "Excludes walkable trips".into(),
        },
        minutes: false,
    },
    Measure {
        title: "Average wait",
        read: |d| d.avg_wait,
        caption: |d| format!("{} gave up waiting", d.missed),
        minutes: true,
    },
    Measure {
        title: "Full departures",
        read: |d| Some(d.full.into()),
        caption: |d| format!("{} departures · {} left behind", d.departures, d.left),
        minutes: false,
    },
    Measure {
        title: "Missed connections",
        read: |d| Some(d.missed_connections.into()),
        caption: |d| format!("{} connections made", d.connections),
        minutes: false,
    },
];

impl Measure {
    fn figure(&self, day: &Day) -> String {
        match (self.read)(day) {
            None => "—".into(),
            // A second of the simulation is six minutes on the town clock.
            Some(wait) if self.minutes && wait > 0. && wait * 6. < 1. => "<1".into(),
            Some(wait) if self.minutes => round(wait * 6.).to_string(),
            Some(value) => value.to_string(),
        }
    }

    fn with_unit(&self, day: &Day) -> String {
        let unit = self.minutes && (self.read)(day).is_some();
        format!("{}{}", self.figure(day), if unit { " min" } else { "" })
    }

    fn chart(&self, history: &[Day], chosen: &Day) -> BusChart {
        let value = |day| (self.read)(day).unwrap_or(0.);
        let best = history.iter().map(value).fold(0., f64::max);
        let last = history.len() - 1;
        let bars = history.iter().enumerate().map(|(i, day)| {
            let whole = !day.partial && i != last;
            let said = match (self.read)(day) {
                None => "unavailable".into(),
                Some(_) => self.with_unit(day),
            };
            BusBar {
                day: day.day,
                value: self.figure(day),
                height: if best > 0. {
                    (value(day) / best) as f32
                } else {
                    0.
                },
                label: format!("{}{}", day.day, if whole { "" } else { "*" }),
                spoken: format!("Day {}, {}: {said}", day.day, self.title),
            }
        });
        BusChart {
            title: self.title.into(),
            value: self.with_unit(chosen),
            caption: (self.caption)(chosen),
            bars: bars.collect(),
        }
    }
}

/// The stops with full buses, long waits or people waiting now, the worst
/// first. `names` are those of the stops of the line.
fn pressure(line: &Line, day: &Day, today: bool, names: &[String]) -> Vec<StopPressure> {
    let mut rows: Vec<_> = (0..line.stops.len())
        .map(|stop| {
            let waiting = if today { line.waiting[stop] } else { 0 };
            let row = day.pressure.iter().find(|row| row.stop == stop);
            (stop, waiting, row.cloned().unwrap_or_default())
        })
        .filter(|(_, waiting, row)| *waiting > 0 || row.full > 0 || row.missed > 0)
        .collect();
    rows.sort_by_key(|(_, waiting, row)| {
        std::cmp::Reverse((row.left, row.missed, *waiting, row.full))
    });
    let row = |(stop, waiting, row): (usize, u32, Pressure)| {
        let parts = [
            (waiting, "waiting now"),
            (row.full, "full"),
            (row.left, "left behind"),
            (row.missed, "gave up"),
            (row.missed_connections, "missed a connection"),
        ];
        let parts = parts.iter().filter(|part| part.0 > 0);
        let parts: Vec<_> = parts.map(|(n, what)| format!("{n} {what}")).collect();
        StopPressure {
            number: stop as u32 + 1,
            name: names[stop].clone(),
            x: line.stops[stop][0],
            y: line.stops[stop][1],
            detail: parts.join(" · "),
        }
    };
    rows.into_iter().map(row).collect()
}

const GUIDE: [&str; 3] = [
    "Every boarding counts, including the second bus. Only the final line gets a completed trip when the rider reaches the door. We estimate one car trip avoided per completed trip if a driving route existed and walking the whole way was unavailable at departure.",
    "Wait runs from reaching the queue to boarding, in game minutes. Giving up counts separately. A connection is made on the second boarding and missed only when that wait times out.",
    "Full buses count each time they leave a stop with no seats free. Left behind counts riders still waiting in that direction each time. Line totals include former stops. Only current stops appear below the charts.",
];

fn report(sim: &Sim, id: u32, day: Option<u32>) -> Option<BusReport> {
    let line = Line::read(sim).into_iter().find(|line| line.id == id)?;
    let history: Vec<Day> =
        serde_json::from_str(&sim.bus_history(id)).expect("the history of this build");
    let last = history.last()?;
    let chosen = history.iter().find(|d| Some(d.day) == day).unwrap_or(last);
    let today = chosen.day == last.day;
    let names = super::status::stop_names(sim, &line);
    let pressure = pressure(&line, chosen, today, &names);
    let money = match (chosen.fares, chosen.funding, chosen.costs) {
        (Some(fares), Some(funding), Some(costs)) => Some(BusReportMoney {
            fares: dollars(fares),
            funding: dollars(funding),
            costs: dollars(costs),
            result: signed(fares + funding - costs),
            loss: fares + funding < costs,
        }),
        _ => None,
    };
    let state = if line.paused {
        "Paused · "
    } else if line.broken {
        "No route · "
    } else {
        ""
    };
    Some(BusReport {
        day: chosen.day,
        days: (history.iter())
            .map(|d| BusReportDay {
                day: d.day,
                title: format!(
                    "Day {}{}",
                    d.day,
                    if d.day == last.day {
                        " · so far"
                    } else if d.partial {
                        " · partial"
                    } else {
                        ""
                    }
                ),
            })
            .collect(),
        summary: format!(
            "{state}{} · {} stops · {} total boardings · {} completed · {} gave up waiting",
            count(line.fleet(), "bus", "buses"),
            line.stops.len(),
            line.boarded,
            line.completed,
            line.missed
        ),
        money_note: if money.is_none() {
            "Financial records start after this day.".into()
        } else {
            format!(
                "{}Riders pay once. Each line earns funding at drop-off. Purchases are in Town accounts.",
                if chosen.partial_finances {
                    "Recorded since loading. "
                } else {
                    ""
                }
            )
        },
        money,
        notes: if sim.generated_play() {
            vec![
                format!(
                    "Day {} · {} commute boardings · {} shopping boardings, including returns and transfers. Only commutes earn funding.",
                    chosen.day,
                    chosen.boarded - chosen.shopping,
                    chosen.shopping
                ),
                "The $6 bonus depends on reaching the final stop within twice the empty-road drive plus 10 s. Shift attendance depends on reaching work. Commute ratings include both walks, waits and transfers. Less frequent buses get no extra allowance.".into(),
            ]
        } else {
            Vec::new()
        },
        charts: (MEASURES.iter())
            .map(|measure| measure.chart(&history, chosen))
            .collect(),
        charts_note: format!(
            "{}{} A dash means no reading.",
            (chosen.from.as_ref())
                .map(|from| format!("Recording began at {from}. "))
                .unwrap_or_default(),
            // The web pauses under this window. The phones do not.
            if history.len() == 1 {
                "Daily comparisons start at midnight."
            } else {
                "Select a bar to compare days. * Partial day."
            }
        ),
        pressure_title: format!("Stop pressure · Day {}", chosen.day),
        no_pressure: if !pressure.is_empty() {
            String::new()
        } else if chosen.departures > 0 {
            "No full buses or timeouts at current stops.".into()
        } else {
            "No departures recorded.".into()
        },
        pressure,
        guide: GUIDE.map(String::from).into(),
    })
}

#[uniffi::export]
impl Game {
    /// How a line did on a day of its history, or today for None or a day
    /// that is not in it. None once the line is gone.
    pub fn bus_report(&self, id: u32, day: Option<u32>) -> Option<BusReport> {
        report(&self.0.lock().unwrap().sim, id, day)
    }
}

#[cfg(test)]
mod tests;
