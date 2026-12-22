//! How a line runs and who comes to a stop, in words. See
//! `app/src/transit/manager.ts`, `arrivals.ts` and `stops.ts`.
use super::BusMove;
use super::planning::{Line, Plan, Quote, daily_cost, gap};
use super::service::bus_move;
use crate::Game;
use crate::money::Finances;
use crate::words::{count, dollars, duration, signed};
use serde::Deserialize;
use sim_wasm::Sim;

/// When the next period with buses starts, for a line with none now.
fn resumes(line: &Line) -> String {
    let running = || line.periods.iter().filter(|period| period.1 > 0);
    let next = running().find(|period| f64::from(period.0) > line.hour);
    let start = next.or_else(|| running().next()).map_or(0, |next| next.0);
    format!("{start:02}:00")
}

/// Why no bus is on its way to a stop.
fn inactive(line: &Line) -> String {
    if line.broken {
        "No route".into()
    } else if line.paused {
        "Paused".into()
    } else if line.scheduled > 0 {
        "No estimate".into()
    } else {
        format!("From {}", resumes(line))
    }
}

/// The words in the panel of one line. A text is empty where the web shows
/// none.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusLineNotes {
    /// "3 stops · ≈ every 40 min", "… · Paused", "… · No route" or
    /// "… · Off until 06:00".
    pub status: String,
    /// "Service suspended. …" when the roads no longer join the stops.
    pub problem: String,
    /// Shown when the town ran out of money.
    pub unfunded: String,
    /// "2 of 3 scheduled" or "Service paused".
    pub service: String,
    /// "3 owned · 1 available".
    pub town_fleet: String,
    /// "$120/day · +$8 today".
    pub money: String,
    /// What the player can do with the fleet.
    pub tip: String,
    /// For each bus: "To stop 2", "At stop 1", "Finishing trip" or "Off duty".
    /// Empty while paused.
    pub buses: Vec<String>,
    /// Whether each of those buses is off duty, so there is nothing to look at.
    pub off_duty: Vec<bool>,
    /// For each stop: "+12 min" from the first one.
    pub times: Vec<String>,
    /// "≈ 1 h 20 min" or "No route".
    pub round_trip: String,
    /// How many workers it reaches: "12", and "+3" with one change.
    pub direct_reach: String,
    pub transfer_reach: String,
    /// "To resume · Buy 2 · $500 now · $90 left", when that costs money.
    pub resume: String,
    /// There is too little money to resume.
    pub short: bool,
    pub pause_question: String,
    pub delete_question: String,
    /// Ask this before a line resumes. Empty when it resumes without a
    /// purchase, and then there is nothing to ask.
    pub resume_question: String,
}

/// All that the open page of a line reads from the town, from one look at the
/// lines.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusLinePage {
    /// The same text as `bus_lines`.
    pub lines: String,
    /// None once the line is gone.
    pub notes: Option<BusLineNotes>,
    /// None when no other line can take a bus of this one.
    pub step: Option<BusMove>,
}

/// What each bus does, and whether it is off duty.
fn bus_states(line: &Line) -> Vec<(String, bool)> {
    if line.paused {
        return Vec::new();
    }
    let buses = line.buses.iter().enumerate();
    let state = buses.map(|(i, bus)| {
        let finishing = i as u32 >= line.scheduled;
        let off_duty = line.broken || (finishing && !bus.moving && bus.load == 0);
        let state = if off_duty {
            "Off duty".into()
        } else if finishing {
            "Finishing trip".into()
        } else if bus.moving {
            format!("To stop {}", bus.next + 1)
        } else {
            format!("At stop {}", bus.at + 1)
        };
        (state, off_duty)
    });
    state.collect()
}

fn line_notes(sim: &Sim, line: &Line) -> BusLineNotes {
    let f = Finances::read(sim);
    let plan = Plan::read(sim, line.stops.as_flattened(), line.id);
    let fleet = line.fleet();
    let still = line.paused || line.broken;
    let daily = if still {
        0.
    } else {
        daily_cost(&line.service(), f.daily)
    };
    let quote = Quote::new(&f, fleet, 0);
    let purchase = line.paused && quote.price > 0.;
    let cost = format!("{} · {}", quote.changes, quote.payment("now"));
    let ask = |action: &str| {
        let after = if line.paused {
            ""
        } else {
            " Buses return to the fleet. Riders will try driving."
        };
        format!("{action} {}?{after}", line.name)
    };
    let (buses, off_duty) = bus_states(line).into_iter().unzip();
    let state = if line.paused {
        "Paused".into()
    } else if plan.problem.is_some() {
        "No route".into()
    } else if line.scheduled == 0 {
        format!("Off until {}", resumes(line))
    } else {
        let every = gap(plan.seconds, line.scheduled, line.interval);
        format!("≈ every {}", duration(every))
    };
    BusLineNotes {
        status: format!("{} stops · {state}", line.stops.len()),
        problem: (plan.problem.as_ref())
            .map(|problem| format!("Service suspended. {problem}"))
            .unwrap_or_default(),
        unfunded: if line.unfunded {
            "Service paused when funds ran out. Resume when ready.".into()
        } else {
            String::new()
        },
        service: if still {
            "Service paused".into()
        } else {
            format!("{} of {fleet} scheduled", line.scheduled)
        },
        town_fleet: format!("{} owned · {} available", f.owned, f.available),
        money: if f.free {
            String::new()
        } else {
            format!("{}/day · {} today", dollars(daily), signed(line.result))
        },
        tip: if line.paused {
            format!("Resume to assign {fleet} from the town fleet.")
        } else {
            "Edit or pause this line to free buses for another route.".into()
        },
        buses,
        off_duty,
        times: (0..line.stops.len())
            .map(|i| match plan.times.get(i) {
                Some(&time) if time > 0. => format!("+{}", duration(time)),
                _ => String::new(),
            })
            .collect(),
        direct_reach: plan.demand.to_string(),
        transfer_reach: format!("+{}", plan.connections),
        round_trip: if plan.problem.is_some() {
            "No route".into()
        } else {
            format!("≈ {}", duration(plan.seconds))
        },
        resume: if purchase {
            format!("To resume · {cost}")
        } else {
            String::new()
        },
        short: purchase && quote.short,
        pause_question: ask("Pause"),
        delete_question: ask("Delete"),
        resume_question: if purchase {
            format!("Resume {}? {cost}", line.name)
        } else {
            String::new()
        },
    }
}

#[derive(Deserialize)]
struct Station {
    id: u32,
    name: String,
    pos: [f32; 2],
    transfers: u32,
}

/// A row of `Sim::bus_arrivals`.
#[derive(Deserialize)]
struct Visit {
    line: u32,
    bus: u32,
    towards: String,
    seconds: f64,
    here: bool,
    starts: bool,
    queue: Vec<(String, u32)>,
}

impl Visit {
    fn time(&self) -> String {
        if self.here {
            "Here".into()
        } else if self.seconds >= 1. / 6. {
            format!("≈ {}", duration(self.seconds))
        } else if self.starts {
            "Now".into()
        } else {
            "Due".into()
        }
    }
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusArrivalNotes {
    pub line: u32,
    /// "Line 1 · Bus 2".
    pub bus: String,
    pub towards: String,
    /// "3/12".
    pub seats: String,
    /// The bus begins its trip here: write "Starts" before the time.
    pub starts: bool,
    /// "Here", "Now", "Due" or "≈ 12 min".
    pub time: String,
    /// "To Main Street" and how many wait to go there.
    pub queue: Vec<BusQueue>,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusQueue {
    pub to: String,
    pub waiting: u32,
}

/// A line at this stop with no bus on its way.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct IdleLine {
    pub line: u32,
    pub name: String,
    /// "No route", "Paused", "No estimate" or "From 06:00".
    pub reason: String,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusStopNotes {
    pub id: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub lines: Vec<u32>,
    /// For the list of stops: "3 waiting" or "Unassigned".
    pub status: String,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BusStopBoard {
    /// Why the board is empty, for a stop without lines.
    pub unassigned: String,
    pub arrivals: Vec<BusArrivalNotes>,
    pub idle: Vec<IdleLine>,
    /// "3 waiting" or "Nobody waiting".
    pub waiting: String,
    /// "1 transfer" or "2 transfers".
    pub transfers: String,
    /// Two short lines for the card of a stop on the map.
    pub summary: String,
    pub summary_status: String,
}

/// The lines that call at a stop, with how many wait for each.
fn calling<'a>(lines: &'a [Line], at: &[f32; 2]) -> Vec<(&'a Line, u32)> {
    let find = |line: &'a Line| {
        let stop = line.stops.iter().position(|stop| stop == at)?;
        Some((line, line.waiting[stop]))
    };
    lines.iter().filter_map(find).collect()
}

fn stations(sim: &Sim) -> Vec<Station> {
    serde_json::from_str(&sim.bus_stops()).expect("the stops of this build")
}

fn stop_notes(sim: &Sim) -> Vec<BusStopNotes> {
    let lines = Line::read(sim);
    let stops = stations(sim).into_iter().map(|stop| {
        let calling = calling(&lines, &stop.pos);
        BusStopNotes {
            id: stop.id,
            name: stop.name,
            x: stop.pos[0],
            y: stop.pos[1],
            status: if calling.is_empty() {
                "Unassigned".into()
            } else {
                let waiting: u32 = calling.iter().map(|line| line.1).sum();
                format!("{waiting} waiting")
            },
            lines: calling.iter().map(|line| line.0.id).collect(),
        }
    });
    stops.collect()
}

/// The name of a stop and its board.
pub(crate) fn stop_board(sim: &Sim, id: u32) -> Option<(String, BusStopBoard)> {
    let stop = stations(sim).into_iter().find(|stop| stop.id == id)?;
    let lines = Line::read(sim);
    let calling = calling(&lines, &stop.pos);
    let waiting: u32 = calling.iter().map(|line| line.1).sum();
    let visits: Vec<Visit> =
        serde_json::from_str(&sim.bus_arrivals(id)).expect("the arrivals of this build");
    let idle = (calling.iter()).filter(|(line, _)| visits.iter().all(|v| v.line != line.id));
    let idle = idle.map(|(line, _)| IdleLine {
        line: line.id,
        name: line.name.clone(),
        reason: inactive(line),
    });
    let idle = idle.collect();
    let arrivals: Vec<_> = (visits.iter())
        .filter_map(|visit| {
            let (line, _) = calling.iter().find(|(line, _)| line.id == visit.line)?;
            let load = line.buses.get(visit.bus as usize)?.load;
            Some(BusArrivalNotes {
                line: line.id,
                bus: format!("{} · Bus {}", line.name, visit.bus + 1),
                towards: visit.towards.clone(),
                seats: format!("{load}/{}", line.seats),
                starts: visit.starts,
                time: visit.time(),
                queue: (visit.queue.iter())
                    .map(|(name, waiting)| BusQueue {
                        to: format!("To {name}"),
                        waiting: *waiting,
                    })
                    .collect(),
            })
        })
        .collect();
    let (summary, summary_status) = match (arrivals.first(), calling.first()) {
        (Some(next), _) => {
            let line = calling.iter().find(|(line, _)| line.id == next.line);
            let name = line.map_or("", |(line, _)| &line.name);
            let starts = if next.starts { "Starts " } else { "" };
            (
                format!("{name} → {}", next.towards),
                format!(
                    "{starts}{} · {} aboard · {waiting} waiting",
                    next.time, next.seats
                ),
            )
        }
        (None, Some((first, _))) => {
            let more = match calling.len() - 1 {
                0 => String::new(),
                more => format!(" +{more}"),
            };
            (
                format!("{} · {}{more}", first.name, inactive(first)),
                format!("{waiting} waiting"),
            )
        }
        (None, None) => ("Unassigned bus stop".into(), format!("{waiting} waiting")),
    };
    let board = BusStopBoard {
        unassigned: if calling.is_empty() {
            "Unassigned stop · Start a line here or add this stop to a route.".into()
        } else {
            String::new()
        },
        arrivals,
        idle,
        waiting: if waiting > 0 {
            format!("{waiting} waiting")
        } else {
            "Nobody waiting".into()
        },
        transfers: count(stop.transfers, "transfer", "transfers"),
        summary,
        summary_status,
    };
    Some((stop.name, board))
}

#[uniffi::export]
impl Game {
    /// The words for the selected line. None once the line is gone.
    pub fn bus_line_notes(&self, id: u32) -> Option<BusLineNotes> {
        let sim = &self.0.lock().unwrap().sim;
        let lines = Line::read(sim);
        let line = lines.iter().find(|line| line.id == id)?;
        Some(line_notes(sim, line))
    }

    /// The lines, with what `bus_line_notes` and `bus_move` say about one. A
    /// page that stays open calls this one, because all three take their time
    /// in a large town.
    pub fn bus_line_page(&self, id: u32) -> BusLinePage {
        let sim = &self.0.lock().unwrap().sim;
        let text = sim.bus_lines();
        let lines = Line::parse(&text);
        let line = lines.iter().find(|line| line.id == id);
        BusLinePage {
            notes: line.map(|line| line_notes(sim, line)),
            step: bus_move(&lines, id),
            lines: text,
        }
    }

    /// The list of stops.
    pub fn bus_stop_notes(&self) -> Vec<BusStopNotes> {
        stop_notes(&self.0.lock().unwrap().sim)
    }

    /// The board of one stop. None once the stop is gone.
    pub fn bus_stop_board(&self, id: u32) -> Option<BusStopBoard> {
        let (_, board) = stop_board(&self.0.lock().unwrap().sim, id)?;
        Some(board)
    }
}

#[cfg(test)]
mod tests;
