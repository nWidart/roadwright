//! Keep a week of service events with the line. The worker and the page
//! both run these events as part of the same simulation step.
use super::*;
use crate::save::{LoadError, Reader, Saved, saved};
use serde::Serialize;
use serde_json::{Value, json};

const DAYS: u32 = 7;

#[derive(Clone, Debug, Default)]
pub(in crate::town) struct History {
    since: u64,
    pub(super) credit: u32,
    pub(super) unfunded: bool,
    days: Vec<Day>,
}

// Earlier saves did not record whether this trip could have been walked.
#[derive(Clone, Copy, Debug)]
pub(in crate::town) struct DriveInstead(pub Option<bool>);

#[derive(Clone, Debug, Default)]
pub(super) struct Day {
    day: u32,
    boarded: u32,
    wait: u64,
    completed: u32,
    cars: u32,
    unknown: bool,
    connections: u32,
    missed: u32,
    missed_connections: u32,
    departures: u32,
    full: u32,
    left: u32,
    pressure: Vec<Pressure>,
    pub(super) money: Money,
    hourly: Hourly,
    shopping: Shopping,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Pressure {
    stop: usize,
    full: u32,
    left: u32,
    missed: u32,
    missed_connections: u32,
}

impl History {
    pub(super) fn new(since: u64) -> Self {
        Self {
            since,
            ..Self::default()
        }
    }

    pub(super) fn result(&self, tick: u64) -> i64 {
        self.days
            .last()
            .filter(|d| d.day == day(tick))
            .map_or(0, |d| {
                i64::from(d.money.fares) + i64::from(d.money.funding) - i64::from(d.money.costs)
            })
    }

    pub(super) fn today(&mut self, tick: u64) -> &mut Day {
        let today = day(tick);
        if self.days.last().is_none_or(|d| d.day != today) {
            self.days.retain(|d| today - d.day < DAYS);
            self.days.push(Day {
                day: today,
                ..Day::default()
            });
        }
        self.days.last_mut().unwrap()
    }

    // Only keep stop details for places still served. Line totals survive edits.
    pub(super) fn reroute(&mut self, old: &[Vec2], new: &[Vec2]) {
        for d in &mut self.days {
            d.pressure.retain_mut(|p| {
                let Some(i) = new.iter().position(|&s| s == old[p.stop]) else {
                    return false;
                };
                p.stop = i;
                true
            });
        }
    }

    pub(super) fn valid(&self, tick: u64, stops: usize) -> bool {
        self.since <= tick
            && self.days.len() <= DAYS as usize
            && self.days.windows(2).all(|pair| pair[0].day < pair[1].day)
            && self.days.iter().all(|d| {
                (day(self.since)..=day(tick)).contains(&d.day)
                    && d.shopping.0 <= d.boarded
                    && d.pressure.len() <= stops
                    && d.pressure.iter().all(|p| p.stop < stops)
            })
    }

    fn view(&self, tick: u64, finances_from: u64) -> Vec<Value> {
        let today = day(tick);
        let first = day(self.since);
        let quiet = Day::default();
        // Include quiet days, but never invent days before recording began.
        (first.max(today.saturating_sub(DAYS - 1))..=today).map(|date| {
            let d = self.days.iter().find(|d| d.day == date).unwrap_or(&quiet);
            let partial = date == first && (first == 1 || self.since > step_at(first, 0.));
            json!({
                "hourly": d.hourly.0, "shopping": d.shopping.0,
                "day": date, "partial": partial, "from": partial.then(|| time(clock(self.since))),
                "boarded": d.boarded, "completed": d.completed,
                "avgWait": (d.boarded > 0).then_some(d.wait as f64 * DT as f64 / d.boarded as f64),
                "cars": (!d.unknown).then_some(d.cars),
                "connections": d.connections, "missedConnections": d.missed_connections,
                "missed": d.missed, "departures": d.departures, "full": d.full,
                "left": d.left, "pressure": d.pressure,
                "costs": (date >= day(finances_from)).then_some(d.money.costs),
                "fares": (date >= day(finances_from)).then_some(d.money.fares),
                "funding": (date >= day(finances_from)).then_some(d.money.funding),
                "partialFinances": date == day(finances_from) && finances_from > step_at(date, 0.),
            })
        }).collect()
    }
}

impl Day {
    fn stop(&mut self, stop: usize) -> &mut Pressure {
        if let Some(i) = self.pressure.iter().position(|p| p.stop == stop) {
            return &mut self.pressure[i];
        }
        self.pressure.push(Pressure {
            stop,
            ..Pressure::default()
        });
        self.pressure.last_mut().unwrap()
    }

    pub(super) fn depart(&mut self, stop: usize, seats: usize, queue: usize, tick: u64) {
        let row = &mut self.hourly.0[schedule::hour(tick)];
        row[2] = row[2].max((SEATS - seats + queue) as u32);
        self.departures += 1;
        if queue >= seats {
            let left = (queue - seats) as u32;
            self.full += 1;
            self.left += left;
            let p = self.stop(stop);
            p.full += 1;
            p.left += left;
        }
    }

    pub(super) fn board(&mut self, ride: &Ride, tick: u64) {
        self.hourly.0[schedule::hour(tick)][0] += 1;
        self.boarded += 1;
        self.shopping.0 += u32::from(ride.shopping);
        self.wait += tick - ride.ready;
        self.connections += u32::from(matches!(ride.transfer, Transfer::Onward));
    }

    pub(super) fn timeout(&mut self, ride: &Ride) {
        self.hourly.0[schedule::hour(ride.ready)][1] += 1;
        let change = u32::from(matches!(ride.transfer, Transfer::Onward));
        self.missed += 1;
        self.missed_connections += change;
        let p = self.stop(ride.start);
        p.missed += 1;
        p.missed_connections += change;
    }

    pub(super) fn finish(&mut self, drive: DriveInstead) {
        self.completed += 1;
        match drive.0 {
            Some(by_car) => self.cars += u32::from(by_car),
            None => self.unknown = true,
        }
    }
}

saved!(Pressure {
    stop,
    full,
    left,
    missed,
    missed_connections
});
saved!(Day {
    day,
    boarded,
    wait,
    completed,
    cars,
    unknown,
    connections,
    missed,
    missed_connections,
    departures,
    full,
    left,
    pressure,
    money,
    hourly,
    shopping
});

#[derive(Clone, Debug, Default)]
struct Shopping(u32);

impl Saved for Shopping {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < crate::save::BUS_SHOPPING {
            return Ok(Self::default());
        }
        Ok(Self(Saved::read(from)?))
    }
}

// Boardings, missed rides and highest load including those left behind.
#[derive(Clone, Debug, Default)]
struct Hourly([[u32; 3]; 24]);

impl Saved for Hourly {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < crate::save::BUS_SCHEDULES {
            return Ok(Self::default());
        }
        Ok(Self(Saved::read(from)?))
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Money {
    pub fares: u32,
    pub funding: u32,
    pub costs: u32,
}

impl Saved for Money {
    fn write(&self, out: &mut Vec<u8>) {
        self.fares.write(out);
        self.funding.write(out);
        self.costs.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 20 {
            return Ok(Self::default());
        }
        Ok(Self {
            fares: Saved::read(from)?,
            funding: Saved::read(from)?,
            costs: Saved::read(from)?,
        })
    }
}

impl Saved for History {
    fn write(&self, out: &mut Vec<u8>) {
        self.since.write(out);
        self.days.write(out);
        self.credit.write(out);
        self.unfunded.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 19 {
            return Ok(Self::default());
        }
        Ok(Self {
            since: Saved::read(from)?,
            days: Saved::read(from)?,
            credit: if from.version < 20 {
                0
            } else {
                Saved::read(from)?
            },
            unfunded: from.version >= 20 && bool::read(from)?,
        })
    }
}

impl Saved for DriveInstead {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self(if from.version < 19 {
            None
        } else {
            Saved::read(from)?
        }))
    }
}

impl Town {
    // The line manager refreshes often. Only read the history when a chart needs it.
    pub fn bus_history(&self, world: &World, id: u32) -> Vec<Value> {
        self.lines
            .iter()
            .find(|line| line.id == id)
            .map_or_else(Vec::new, |line| {
                line.history.view(world.tick(), self.fleet.since)
            })
    }

    pub(crate) fn start_bus_history(&mut self, tick: u64) {
        for line in &mut self.lines {
            line.history = History::new(tick);
        }
    }
}
