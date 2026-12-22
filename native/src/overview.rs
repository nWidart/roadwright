//! The numbers of the town overview, in the order and the words of the web
//! game. See `app/src/progress/vitals.ts`, `card.ts` and `pay.ts`.
use crate::money::Finances;
use crate::readings::ReadingLayer;
use crate::statistics::TownReading;
use crate::words::{count, dollars, round, signed, tenths, whole_percent};
use crate::{DayReport, Game};
use sim_wasm::Sim;

/// From the oldest reading at 0 to the latest at 1, and from the highest at 0
/// down to the lowest at 1.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct TrendPoint {
    pub x: f32,
    pub y: f32,
}

/// One number of the town. Its row is a button for the map layer that shows
/// where the number comes from.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct TownVital {
    pub title: String,
    pub value: String,
    /// What the number means, or what changed it. Can be empty.
    pub note: String,
    pub layer: ReadingLayer,
    /// The lines of the trend since the town was opened, with a gap wherever
    /// there was no reading. Empty until there are two readings to join.
    pub trend: Vec<Vec<TrendPoint>>,
}

/// How fast a town without city levels grows.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct GrowthNotes {
    pub title: String,
    /// When traffic slows the growth down.
    pub pace: String,
    /// How the rate adds up. Can be empty.
    pub sum: String,
}

/// The last day that ended. Any text can be empty.
#[derive(Debug, Default, PartialEq, uniffi::Record)]
pub struct LastDay {
    /// "Yesterday" and "Day 12".
    pub title: String,
    pub day: String,
    /// The operating result.
    pub result: String,
    pub loss: bool,
    /// "199 of 239", and the same as a share from 0 to 1.
    pub on_time: String,
    pub share: f32,
    /// What late arrivals cost, or why there is nothing to show.
    pub note: String,
    pub warning: String,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct TownGlance {
    /// "306 people", for a phone that says it nowhere else.
    pub people: String,
    /// Happiness, average trip, cars on the road and jobs filled.
    pub vitals: Vec<TownVital>,
    /// None in a town with city levels: its goals say more.
    pub growth: Option<GrowthNotes>,
    /// None before the first midnight of free build.
    pub last_day: Option<LastDay>,
}

/// `chartFor` in `charts.ts` with `plot` in `history.ts`.
fn trend(readings: Vec<Option<f64>>) -> Vec<Vec<TrendPoint>> {
    let known = || readings.iter().flatten().copied();
    if known().count() < 2 {
        return vec![];
    }
    let low = known().fold(f64::INFINITY, f64::min);
    let high = known().fold(f64::NEG_INFINITY, f64::max);
    let last = (readings.len() - 1) as f64;
    let mut lines = vec![];
    let mut line = vec![];
    for (i, reading) in readings.iter().enumerate() {
        let Some(value) = reading else {
            lines.extend((!line.is_empty()).then(|| std::mem::take(&mut line)));
            continue;
        };
        line.push(TrendPoint {
            x: (i as f64 / last) as f32,
            // A steady line stands halfway up.
            y: if high == low {
                0.5
            } else {
                ((high - value) / (high - low)) as f32
            },
        });
    }
    lines.extend((!line.is_empty()).then_some(line));
    lines
}

fn vitals(sim: &Sim, samples: &[TownReading]) -> Vec<TownVital> {
    let town = sim.town_summary();
    let queued = sim.queued_vehicles() as u32;
    let line = |read: fn(&TownReading) -> Option<f64>| trend(samples.iter().map(read).collect());
    vec![
        TownVital {
            title: "Happiness".into(),
            value: town.happiness.map_or("–".into(), whole_percent),
            note: if town.moved_out > 0 {
                format!("{} moved out, bored, in the last day", town.moved_out)
            } else if town.happiness.is_none() {
                "No residents".into()
            } else {
                String::new()
            },
            layer: ReadingLayer::Mood,
            trend: line(|s| s.happiness),
        },
        TownVital {
            title: "Average trip".into(),
            value: town
                .drive_time
                .map_or("–".into(), |s| format!("{} s", round(s.into()))),
            note: match (town.drive_time, town.commute) {
                (None, _) => "No completed trips".into(),
                (_, None) => String::new(),
                (_, Some(times)) => format!("{}× empty-road time", tenths(times.into())),
            },
            layer: ReadingLayer::Traffic,
            trend: line(|s| s.trips),
        },
        TownVital {
            title: "On the road".into(),
            value: format!("{} cars", sim.vehicle_count()),
            note: if queued > 0 {
                format!("{queued} in queues")
            } else {
                String::new()
            },
            layer: ReadingLayer::Usage,
            trend: line(|s| Some(s.vehicles.into())),
        },
        TownVital {
            title: "Jobs filled".into(),
            value: format!("{} of {}", town.workers, town.jobs),
            note: if town.changed_job > 0 {
                format!(
                    "{} changed job for a quicker drive in the last day",
                    town.changed_job
                )
            } else {
                String::new()
            },
            layer: ReadingLayer::Access,
            trend: vec![],
        },
    ]
}

fn growth(sim: &Sim) -> Option<GrowthNotes> {
    if sim.deck_enabled() {
        return None;
    }
    let status = sim.town_status();
    Some(GrowthNotes {
        // The last thing the town says about itself is whether it grows.
        title: status.rsplit(" · ").next().unwrap_or_default().into(),
        pace: match sim.town_summary().commute {
            None => "Waiting for commutes or deliveries.".into(),
            Some(_) => format!(
                "Growth slows when trips take {}× as long as on empty roads, and stops at {}×.",
                tenths(sim_wasm::growth_slows_at().into()),
                tenths(sim_wasm::growth_stops_at().into())
            ),
        },
        sum: sim.growth_sum(),
    })
}

fn last_day(day: Option<&DayReport>, paid: bool, free: bool, unfunded: u32) -> Option<LastDay> {
    let warning = if !free && unfunded > 0 {
        "Bus service paused for lack of funds. Resume it under Transport, in Lines.".into()
    } else {
        String::new()
    };
    let Some(day) = day else {
        return (!free).then(|| LastDay {
            note: "The first daily result arrives at midnight.".into(),
            warning,
            ..LastDay::default()
        });
    };
    Some(LastDay {
        title: "Yesterday".into(),
        day: format!("Day {}", day.day),
        result: signed(day.operating),
        loss: day.operating < 0.,
        on_time: if day.workers > 0 {
            format!("{} of {}", day.on_time, day.workers)
        } else {
            String::new()
        },
        share: day.on_time as f32 / day.workers.max(1) as f32,
        note: match day.missed {
            _ if !paid => "Free build was on at midnight, so the day paid nothing.".into(),
            Some(missed) if missed > 0 => {
                format!("Late arrivals cost the town {}.", dollars(missed.into()))
            }
            _ => String::new(),
        },
        warning,
    })
}

#[uniffi::export]
impl Game {
    /// Read it again while the overview is open. The longest queue comes from
    /// `queue_advice`, once on opening.
    pub fn town_glance(&self) -> TownGlance {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let paid = sim
            .last_day_with_upkeep()
            .is_some_and(|(day, _)| day.earned > 0);
        TownGlance {
            people: count(sim.town_summary().people, "person", "people"),
            vitals: vitals(sim, state.history.samples()),
            growth: growth(sim),
            last_day: last_day(
                DayReport::read(sim).as_ref(),
                paid,
                sim.free_build(),
                Finances::read(sim).unfunded,
            ),
        }
    }
}

#[cfg(test)]
mod tests;
