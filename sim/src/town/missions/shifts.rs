use crate::town::{GRACE, Person, Town, day, ticks, time};
use hecs::Entity;

impl Person {
    // Only the most recent settled deadline at this job. A new hire
    // who did not owe this shift contributes neither a pass nor a miss.
    fn latest_shift(&self, tick: u64) -> Option<(u64, bool)> {
        self.work?;
        let cutoff = tick.checked_sub(ticks(GRACE))?;
        let mut date = day(cutoff);
        if self.starts_on(date) > cutoff {
            if date == 1 {
                return None;
            }
            date -= 1;
        }
        let start = self.starts_on(date);
        if start <= self.hired_at {
            return None;
        }
        if let Some(mark) = self.mark_on(date) {
            return (mark.starts == start).then_some((start, mark.on_time));
        }
        // Both slots can already belong to later shifts.
        if self
            .marks
            .iter()
            .all(|m| m.is_some_and(|m| m.starts > start))
        {
            return None;
        }
        self.shift_on(date).map(|ok| (start, ok))
    }
}

#[cfg(feature = "replay")]
impl super::Town {
    pub fn progression_sample(&self, world: &crate::world::World) -> String {
        use crate::catalogue::Kind;
        use crate::town::{HOUR, clock};
        let tick = world.tick();
        let mut hours = [[0u32; 6]; 24];
        for p in self.entities.query::<&Person>().iter() {
            let Some((at, ok)) = p.latest_shift(tick) else {
                continue;
            };
            let Some(job) = p.work.and_then(|id| self.building(id)) else {
                continue;
            };
            let fresh = job.placed_at_level == self.level
                || self
                    .building(p.home)
                    .is_some_and(|home| home.placed_at_level == self.level);
            let row = &mut hours[(clock(at) / HOUR) as usize % 24];
            row[0] += 1;
            row[1] += ok as u32;
            row[2] += fresh as u32;
            row[3] += (fresh && ok) as u32;
            row[4] += (job.kind == Kind::Office) as u32;
            row[5] += (job.kind == Kind::Production) as u32;
        }
        let status = self.mission_status(world);
        serde_json::json!({
            "hours": hours,
            "history": self.commute(tick).map(|r| r.max(1.).recip()),
            "live": world.live_flow(),
            "blocked": status.route_blocked,
            "challenge": status.challenge,
        })
        .to_string()
    }
}

// A short-lived tally in the web survey, never a condition for promotion.
#[derive(Default)]
pub(super) struct Shifts(std::collections::BTreeMap<(Entity, u32), Attendance>);

#[derive(Default)]
struct Attendance {
    workers: u32,
    repeated: u32,
    last: u64,
}

impl Shifts {
    pub(super) fn record(&mut self, p: &Person, tick: u64) {
        let Some((at, ok)) = p.latest_shift(tick) else {
            return;
        };
        let shift = p.shift.to_bits();
        let row = self.0.entry((p.work.unwrap(), shift)).or_default();
        row.workers += 1;
        if !ok
            && day(at) > 1
            && p.mark_on(day(at) - 1).is_some_and(|m| {
                !m.on_time && m.starts > p.hired_at && m.starts == p.starts_on(day(at) - 1)
            })
        {
            row.repeated += 1;
            row.last = row.last.max(at);
        }
    }

    pub(super) fn hint(&self, town: &Town) -> Option<(String, [f32; 2])> {
        let (&(work, _), row) = self
            .0
            .iter()
            .filter(|(_, row)| row.repeated > 0)
            .max_by_key(|(_, row)| (row.repeated, row.last))?;
        let site = town.building(work)?;
        let shift = crate::town::clock(row.last);
        let note = format!(
            "{} · {} shift · {}/{} missed two start deadlines. Check arrivals by {} next shift.",
            site.model.spec().name,
            time(shift),
            row.repeated,
            row.workers,
            time(shift + GRACE)
        );
        Some((note, site.pos.to_array()))
    }
}

#[cfg(test)]
mod tests {
    use crate::town::{GRACE, HOUR, Person, tests::street_town, ticks};

    #[test]
    fn recurring_misses_clear_on_arrival_and_job_change() {
        let (_, town) = street_town();
        let mut people = town.entities.query::<&mut Person>();
        let p = people.iter().find(|p| p.work.is_some()).unwrap();
        p.shift = 23. * HOUR;
        let first = p.starts_on(2);
        let second = p.starts_on(3);
        p.owe(first);
        p.owe(second);
        let tick = second + ticks(GRACE);
        let observe = |p: &Person| {
            let mut shifts = super::Shifts::default();
            shifts.record(p, tick);
            shifts.hint(&town)
        };
        let (note, pin) = observe(p).unwrap();
        assert!(note.contains("23:00") && note.contains("23:30"));
        assert_eq!(pin, town.building(p.work.unwrap()).unwrap().pos.to_array());
        p.hired_at = first + 1;
        assert!(observe(p).is_none());
        p.hired_at = 0;
        p.bound_for = Some(second);
        assert!(p.clock_in(second));
        assert!(observe(p).is_none());
    }

    #[test]
    fn count_a_missed_shift_only_after_grace_and_drop_old_jobs() {
        let (_, town) = street_town();
        let mut people = town.entities.query::<&mut Person>();
        let p = people.iter().find(|p| p.work.is_some()).unwrap();
        p.shift = 22. * HOUR;
        let starts = p.starts_on(2);
        let deadline = starts + ticks(GRACE);
        assert!(p.latest_shift(deadline - 1).is_none());
        assert_eq!(p.latest_shift(deadline), Some((starts, false)));
        p.owe(starts);
        p.marks.iter_mut().flatten().next().unwrap().on_time = true;
        assert_eq!(p.latest_shift(deadline), Some((starts, true)));
        p.hired_at = starts + 1;
        assert_eq!(p.latest_shift(deadline), None);
    }
}
