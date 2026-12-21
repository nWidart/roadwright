//! One measurement at the door, even if a rider changed lines or gave up.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Mode {
    #[default]
    Drive,
    Walk,
    Bus,
}

#[derive(Clone, Copy)]
pub(super) struct BusStart {
    pub from: Entity,
    pub to: Entity,
    pub started: u64,
}

#[derive(Clone, Copy)]
pub(super) struct Journey {
    pub mode: Mode,
    pub took: f32,
    pub reference: f32,
    pub missed: bool,
    pub late_start: bool,
    pub on_time: bool,
}

impl Journey {
    pub fn qualifies(self) -> bool {
        !self.missed
            && !self.late_start
            && self.on_time
            && self.took <= letters::ANSWERED_AT * self.reference
    }

    pub fn describe(self) -> String {
        let mode = match self.mode {
            Mode::Drive => "Drive",
            Mode::Walk => "Walk",
            Mode::Bus => "Bus including walks and waits",
        };
        let shift = if self.on_time { "on time" } else { "late" };
        let reason = if self.missed {
            "Bus service missed or interrupted."
        } else if self.late_start {
            "Left after shift start."
        } else if !self.on_time {
            "Missed the shift deadline."
        } else if !self.qualifies() {
            "Took more than twice the reference time."
        } else {
            "Meets the commute letter target."
        };
        format!(
            "{mode} to work · {:.1} s door to door, {:.1} s reference · {shift}. {reason}",
            self.took, self.reference
        )
    }
}

impl Town {
    /// Only call at a real door arrival. Other trips still use finish_trip.
    pub(super) fn record_commute(
        &mut self,
        id: Entity,
        trip: (Entity, Entity),
        tick: u64,
        mode: Mode,
        elapsed: f32,
        reference: f32,
    ) {
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        if !person.commutes(trip) {
            return;
        }
        let start = self
            .bus_starts
            .remove(&id)
            .filter(|s| (s.from, s.to) == trip);
        let missed = start.is_some() && mode != Mode::Bus;
        let took = start.map_or(elapsed, |s| tick.saturating_sub(s.started) as f32 * DT);
        person.commute = (took / reference).max(1.);
        if trip.0 == person.home {
            let journey = Journey {
                mode,
                took,
                reference,
                missed,
                late_start: person.set_off_late(tick, took),
                on_time: person.clock_in(tick),
            };
            // Only consecutive bad drives can start a new road complaint.
            person.to_work = (mode == Mode::Drive && !missed).then_some(person.commute);
            self.commutes.insert((id, trip.1), took);
            if mode != Mode::Drive {
                self.feedback
                    .finish((id, trip.0, trip.1), took, tick, false);
            }
            self.feedback.work.insert(id, journey);
            self.check_answer(id, tick, took, journey.qualifies());
        }
        self.count_drive(took, reference.min(took).max(DT));
    }
}
