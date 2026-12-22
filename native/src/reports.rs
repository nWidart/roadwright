//! The day card and the road report, with the sums and the words of the web
//! game. See `app/src/progress/pay.ts` and `progress/road-report.ts`.
use crate::Game;
use crate::money::Finances;
use crate::words::{count, dollars, held_up, signed};
use serde::Deserialize;
use sim::budget::Day;
use sim_wasm::Sim;

/// Where a tap on the note of a day goes.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum DayLink {
    Junction { x: f32, y: f32 },
    RoadReport,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DayNote {
    pub text: String,
    pub link: DayLink,
}

/// How a day went, with deliveries and buses in the result.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct DayReport {
    pub day: u32,
    pub workers: u32,
    pub on_time: u32,
    pub operating: f64,
    pub deliveries: f64,
    pub buses: f64,
    pub relief: f64,
    /// None without the rules of numbered maps, and with free build on.
    pub missed: Option<u32>,
    /// One line for the overview.
    pub record: String,
    /// The card: "Day 3 is done", who came in on time and what it paid.
    pub title: String,
    pub attendance: String,
    pub paid: String,
    pub note: Option<DayNote>,
}

fn share(workers: u32, on_time: u32, ending: &str) -> String {
    if workers == 0 {
        return "Nobody had a shift.".into();
    }
    format!(
        "{on_time} of {} {ending}.",
        count(workers, "worker", "workers")
    )
}

/// The sums of the last day that ended, without the words.
pub(crate) struct DaySums {
    pub day: Day,
    pub operating: f64,
    pub deliveries: f64,
    pub buses: f64,
    pub relief: f64,
    pub missed: Option<u32>,
}

impl DaySums {
    pub fn read(sim: &Sim, money: &Finances) -> Option<Self> {
        let (day, _) = sim.last_day_with_upkeep()?;
        let (upkeep, relief) =
            (money.midnight.as_ref()).map_or((0., 0.), |night| (night.maintenance, night.relief));
        let deliveries = money.last.map_or(0., |last| last.deliveries);
        let buses = money.last.map_or(0., |last| last.buses());
        Some(Self {
            day,
            operating: f64::from(day.earned) - upkeep + deliveries + buses,
            deliveries,
            buses,
            relief,
            missed: sim.missed_pay(),
        })
    }
}

impl DayReport {
    /// The last day that ended. Read it soon after midnight for the note.
    pub(crate) fn read(sim: &Sim) -> Option<Self> {
        let money = Finances::read(sim);
        let DaySums {
            day,
            operating,
            deliveries,
            buses,
            relief,
            missed,
        } = DaySums::read(sim, &money)?;

        let free = if day.earned == 0 {
            " Free build at midnight."
        } else {
            ""
        };
        let balance = format!("Operating result {}.{free}", signed(operating));
        let mut paid = balance.clone();
        let mut parts = Vec::new();
        if deliveries != 0. {
            parts.push(format!("deliveries {}", signed(deliveries)));
        }
        if money.last.is_some_and(|last| last.had_buses()) {
            parts.push(format!("buses {}", signed(buses)));
        }
        if !parts.is_empty() {
            paid += &format!(" Includes {}.", parts.join(" and "));
        }
        if relief != 0. {
            paid += &format!(" Separate repair relief {}.", signed(relief));
        }
        if let Some(missed) = missed.filter(|&missed| missed > 0) {
            paid += &format!(" Missed shift income: {}.", dollars(missed.into()));
        }
        Some(Self {
            day: day.day,
            workers: day.workers,
            on_time: day.on_time,
            operating,
            deliveries,
            buses,
            relief,
            missed,
            record: format!(
                "Day {} · {} {balance}",
                day.day,
                share(day.workers, day.on_time, "on time")
            ),
            title: format!("Day {} is done", day.day),
            attendance: share(day.workers, day.on_time, "got in on time"),
            paid,
            note: note(sim),
        })
    }
}

fn note(sim: &Sim) -> Option<DayNote> {
    if let Some(roads) = Roads::read(sim) {
        let text = roads.daily(sim);
        return (!text.is_empty()).then_some(DayNote {
            text,
            link: DayLink::RoadReport,
        });
    }
    let &[x, y, _, lost] = sim.worst_junctions(1).first_chunk()?;
    Some(DayNote {
        text: format!("Worst junction: {}", held_up(lost)),
        link: DayLink::Junction { x, y },
    })
}

/// The line about pay in the overview, also before the first midnight.
pub(crate) fn record(sim: &Sim, last: Option<&DayReport>) -> String {
    match last {
        Some(day) => day.record.clone(),
        None if sim.free_build() => "Free build is on.".into(),
        None if sim.deck_enabled() => "Level up to earn more money and unlock map tiles.".into(),
        None => "The crew gets paid at the end of each day.".into(),
    }
}

#[derive(Clone, Deserialize)]
struct Peak {
    day: u32,
    time: String,
    node: Option<u32>,
    x: f32,
    y: f32,
    approach: String,
    exit: String,
    lane: u32,
    queue: u32,
}

impl Peak {
    fn describe(&self) -> String {
        format!(
            "Day {} at {} · {} queued from {} to {} · lane {}",
            self.day, self.time, self.queue, self.approach, self.exit, self.lane
        )
    }
}

/// `Sim::road_report`.
#[derive(Deserialize)]
struct Roads {
    repair: Option<RoadRepair>,
    recent: bool,
    peak: Option<Peak>,
    original: Option<Peak>,
    loads: u32,
}

/// The same people on the same commute, before and after a road edit.
#[derive(Clone, Debug, PartialEq, Deserialize, uniffi::Record)]
pub struct RoadRepair {
    pub matched: u32,
    pub before: f32,
    pub after: f32,
    pub faster: u32,
    pub slower: u32,
    pub missing: u32,
    pub new: u32,
    /// People who changed home or job.
    pub unmatched: u32,
    pub used: u32,
    pub used_faster: u32,
}

/// Which rush a queue belongs to. A report has each kind once at most.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum QueueKind {
    BeforeEdit,
    LastRush,
}

/// A queue at its longest. The label is for the button that leads there.
/// Find the queue again by its kind, never by the words of the label.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct QueuePeak {
    pub kind: QueueKind,
    pub label: String,
    pub x: f32,
    pub y: f32,
    /// Open the lanes of this junction. None if it is gone: show the place.
    pub node: Option<u32>,
}

/// The panel "Road report". The lines go in this order, with the
/// queues before the loads.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct RoadReport {
    pub repair: Option<RoadRepair>,
    /// Empty without a repair.
    pub counts: String,
    pub users: String,
    /// The rush before the edit, then the last one.
    pub queues: Vec<QueuePeak>,
    pub loads: String,
    /// The averages of `repair` in one line, for the overview.
    pub change: String,
}

impl Roads {
    fn read(sim: &Sim) -> Option<Self> {
        serde_json::from_str(&sim.road_report()).ok()
    }

    /// One line for the card at midnight.
    fn daily(&self, sim: &Sim) -> String {
        if let Some(repair) = self.repair.as_ref().filter(|_| self.recent) {
            let change = sim.commute_change();
            return if repair.matched > 0 {
                format!(
                    "Townwide · {change}. {} of {} drove on the edited roads.",
                    repair.used, repair.matched
                )
            } else {
                change
            };
        }
        match &self.peak {
            Some(peak) => peak.describe(),
            None if self.loads > 0 => format!("{} loads delivered today.", self.loads),
            None => String::new(),
        }
    }

    fn report(self, change: String) -> Option<RoadReport> {
        if self.repair.is_none()
            && self.peak.is_none()
            && self.original.is_none()
            && self.loads == 0
        {
            return None;
        }
        let (counts, users) = self
            .repair
            .as_ref()
            .map(|r| {
                let recovery = if r.missing > 0 {
                    " Check Trip access for gaps. After a repair, wait for the next shift to see who returns."
                } else {
                    ""
                };
                (
                    format!(
                        "Townwide · {} slower · {} missing · {} new · {} changed home or job. Only repeat trips count in both averages.{recovery}",
                        r.slower, r.missing, r.new, r.unmatched
                    ),
                    format!(
                        "{} of {} repeat commuters drove on the edited roads. {} were faster.",
                        r.used, r.matched, r.used_faster
                    ),
                )
            })
            .unwrap_or_default();
        let queues = [
            (QueueKind::BeforeEdit, "Before edit", self.original),
            (QueueKind::LastRush, "Last rush", self.peak),
        ];
        Some(RoadReport {
            repair: self.repair,
            counts,
            users,
            queues: queues
                .into_iter()
                .filter_map(|(kind, label, peak)| {
                    let peak = peak?;
                    let action = if peak.node.is_some() {
                        "Open lanes"
                    } else {
                        "Show former location"
                    };
                    Some(QueuePeak {
                        kind,
                        label: format!("{label} · {} · {action}", peak.describe()),
                        x: peak.x,
                        y: peak.y,
                        node: peak.node,
                    })
                })
                .collect(),
            loads: format!("{} loads delivered last day.", self.loads),
            change,
        })
    }
}

#[uniffi::export]
impl Game {
    /// None without the rules of numbered maps, and while there is nothing to
    /// report. Read it again on a tap: a road can go before the finger lands.
    pub fn road_report(&self) -> Option<RoadReport> {
        let sim = &self.0.lock().unwrap().sim;
        Roads::read(sim)?.report(sim.commute_change())
    }
}

#[cfg(test)]
mod tests;
