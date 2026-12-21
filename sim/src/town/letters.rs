//! Letters about slow drives to work pay for putting them right. Other
//! stories share the pins, pause and thanks, but pay nothing. See `stories`.
//!
//! Someone writes as they get to work from a drive that took `WRITES_AT`
//! times as long as alone on the roads and lost them `LEAST_LOST` seconds,
//! if their drive to work before it was as many times as long too: one
//! bad morning is not a letter. At most `MOST_LETTERS` are
//! open, one from each writer and no two about the same jam, and a new one
//! waits a while after the last. Nobody writes on the first day of a town.
//!
//! The writer needs `QUICK_DRIVES` quick trips to work in a row. Generated
//! web towns also count walks and bus rides, and check shift attendance.
//! Other towns count drives against the empty-road time. The answer
//! pays metres of road at once (see `budget::FOR_A_LETTER`) and leaves a
//! thank-you. A letter never runs out. It goes away, with no pay and no
//! thank-you, when its writer leaves town or leaves the job it is about.
//!
//! A letter keeps only who wrote it and how their drives went. Which
//! stretch of the way is the slow one, where it is and who shares it is
//! worked out when asked, from what the writer remembers of the roads, so
//! that it is right after any edit. While the roads do not make the
//! writer's way, as just after an edit to a road of it, the letter has no
//! slow stretch.

mod stories;
pub(super) use stories::Subject;

use super::*;
use crate::budget::Budget;

/// The most letters that are open at once. More is a list of chores.
pub const MOST_LETTERS: usize = 3;
/// Someone writes about a drive to work that takes at least this many
/// times as long as alone on the roads, twice running. More than
/// `BAD_DRIVE`, at which people start to look for another job: a letter
/// is for a drive that is plainly bad. Less makes letters of drives that a
/// full road explains; more leaves a jammed street with nobody to speak
/// for it.
pub const WRITES_AT: f32 = 2.5;
/// And that drive must have taken at least this much longer than alone on
/// the roads, s: time that a person would mind losing. Half the drives to
/// work that are slow enough to write about take 25 to 30 s alone, in a
/// grown hamlet and in the demo town, so this is a usual drive lost on top
/// of the drive. Less lets someone write whose drive is a few seconds
/// long and who waits a few more to pull out; more keeps quiet a wait of
/// half a minute at the drive, which is a jam to anyone who watches it.
pub const LEAST_LOST: f32 = 30.0;
/// A drive to work that takes no more than this many times as long as
/// alone on the roads is quick enough to answer a letter: the longest
/// drive that nobody looks for another job over. Below `WRITES_AT`, so
/// that a drive that hovers round one of the two neither writes nor
/// answers by turns.
///
/// Measured on 130 letters in grown hamlets and in the demo town, each
/// tried with the changes a player might make at the jam and with none.
/// At the 1.5 times of a drive that costs no happiness, 65 in 100 were
/// answered within five days of one of the changes, and 10 in 100 with
/// none: a road that is full at the rush stays a little slow. At this,
/// 80 and 15, and 52 in 100 within three days of a change. At 2.5 too
/// many are answered that nothing was done about: 27 in 100 in five
/// days, 33 in eight.
pub const ANSWERED_AT: f32 = BAD_DRIVE;
/// How many drives to work running must be that quick. One could be luck,
/// and often is: after a slow drive people set off far too early the next
/// time, before the rush, and that drive is quick whatever the roads are
/// like. One quick drive would answer one letter in three within three
/// days in a town left alone. With three the thank-you comes days after
/// the road that earned it, for 23 letters in 100 within three days of a
/// change: someone with a slow drive gets to work about seven days in
/// ten in a hamlet and five in the demo town.
///
/// A drive that set off once its shift had started is not one of them,
/// however quick: the rush is over by then. Someone who gets home late
/// goes in late, and two such drives would else answer a letter about a
/// jam that is still there. With this, 20 letters in 100 are answered
/// within eight days in a town left alone, and 6 within three.
pub const QUICK_DRIVES: u32 = 2;
/// How long after a letter is written or answered no other is written, s.
/// Half a day: the rest of that rush hour brings no more, so that letters
/// come one at a time.
const PAUSE: f32 = DAY / 2.0;
/// How long a thank-you is there to be shown, s.
const THANKS_FOR: f32 = DAY;

/// An open letter, as the town keeps it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Letter {
    pub(super) subject: Subject,
    pub(super) writer: Entity,
    /// How many times as long as alone on the roads the drive took that
    /// it was written after, and how long that was, s.
    pub(super) times: f32,
    pub(super) seconds: f32,
    /// Whether on that drive the wait to pull out of their drive cost them
    /// more than any lane of the way did.
    pub(super) at_the_drive: bool,
    /// How many of the writer's drives to work since were quick, running
    /// up to the latest, and how long the latest took, s.
    pub(super) quick: u32,
    pub(super) latest: f32,
}

/// A drive to work that has just ended.
#[derive(Clone, Copy, Debug)]
pub(super) struct ToWork {
    /// How long it took, with the wait to pull out, and how long it takes
    /// a driver alone on the roads, s.
    pub(super) took: f32,
    pub(super) alone: f32,
    /// How many times as long as alone their drive to work before this
    /// one took, if they have driven there before.
    pub(super) before: Option<f32>,
    /// Whether the wait to pull out of their drive cost them more than any
    /// lane of the way did.
    pub(super) at_the_drive: bool,
    /// Whether they set off once the shift had started.
    pub(super) late: bool,
}

/// An open letter, with what there is to show and tell of it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenLetter {
    measured_noise: bool,
    subject: Subject,
    pub writer: Entity,
    pub name: &'static str,
    /// The model of the writer's place of work.
    pub work: Model,
    /// How many times as long as alone on the roads the drive to work took
    /// that the letter was written after, and how long that was, s.
    pub times: f32,
    pub seconds: f32,
    /// How long the writer's latest drive to work took, s.
    pub latest: f32,
    /// How many of their drives to work since the letter, running up to
    /// the latest, were quick: `QUICK_DRIVES` answer it.
    pub quick: u32,
    /// Whether the wait to pull out of their drive cost them more, on the
    /// drive the letter was written after, than any lane of the way did.
    /// The slow stretch is then the lane they pull out into.
    pub at_the_drive: bool,
    /// How many others take the slow stretch on their usual way to work.
    /// None while there is no such stretch.
    pub shared_by: u32,
    /// The middle of the writer's home and of their place of work.
    pub home: Vec2,
    pub work_at: Vec2,
    /// The middle of the slow stretch: the lane on their usual way to work
    /// that they remember losing the most time on, or the lane they pull
    /// out into. `None` while the roads do not make that way.
    pub stretch: Option<Vec2>,
}

impl OpenLetter {
    pub fn blocked_trip(&self) -> bool {
        matches!(self.subject, Subject::ToWork | Subject::Home)
    }

    /// The building or slow stretch this letter points to.
    pub fn pin(&self) -> Vec2 {
        match self.subject {
            Subject::Commute => self.stretch.unwrap_or(self.home),
            Subject::Noise => self.home,
            _ => self.work_at,
        }
    }

    /// The letter in the writer's words.
    pub fn said(&self) -> String {
        let work = self.subject.workplace(self.work);
        if self.measured_noise {
            return format!(
                "{}: the road noise by my home gets loud during the day. Could traffic go another way?",
                self.name
            );
        }
        if let Some(words) = self.subject.problem(&work) {
            return format!("{}: {words}", self.name);
        }
        let shared = match self.shared_by {
            0 => String::new(),
            1 => " 1 person shares my road.".to_string(),
            others => format!(" {others} people share my road."),
        };
        format!(
            "{}: my drive to the {work} takes {:.1} times as long as on empty roads.{shared}",
            self.name, self.times
        )
    }
}

/// The thanks for a letter that was answered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thanks {
    pub(super) mode: commute::Mode,
    pub(super) subject: Subject,
    /// Index into the list of names.
    pub(super) name: u32,
    /// The model of the writer's place of work.
    pub work: Model,
    /// How long the drive to work took that the letter was written after,
    /// and how long it takes now, s.
    pub before: f32,
    pub seconds: f32,
    /// The metres of road it paid: none with free build on.
    pub paid: u32,
    /// The step at which the letter was answered.
    pub at: u64,
    /// The middle of the writer's home.
    pub home: Vec2,
}

impl Thanks {
    pub fn name(&self) -> &'static str {
        name(self.name)
    }

    /// How much of the time it is there to be shown is still to come at
    /// step `tick`, from 1 just after the answer to 0.
    pub fn left(&self, tick: u64) -> f32 {
        1.0 - tick.saturating_sub(self.at) as f32 * DT / THANKS_FOR
    }

    /// The thanks in the writer's words.
    pub fn said(&self) -> String {
        let work = self.subject.workplace(self.work);
        if let Some(words) = self.subject.answer(&work) {
            return format!("{}: thank you. {words}", self.name());
        }
        let trip = match self.mode {
            commute::Mode::Drive => "drive",
            commute::Mode::Bus => "bus trip",
            commute::Mode::Walk => "walk",
        };
        if self.mode != commute::Mode::Drive {
            return format!(
                "{}: thank you. My drive to the {work} took {} s. My {trip} takes {} s now.",
                self.name(),
                whole(self.before),
                whole(self.seconds)
            );
        }
        format!(
            "{}: thank you. My drive to the {work} took {} s, and takes {} s now.",
            self.name(),
            whole(self.before),
            whole(self.seconds)
        )
    }
}

impl Town {
    /// Count visible mail without surveying the roads people share.
    pub fn letter_counts(&self, tick: u64) -> (usize, usize) {
        (
            self.letters.len(),
            self.thanks.iter().filter(|t| t.left(tick) > 0.0).count(),
        )
    }

    /// The open letters, oldest first.
    pub fn letters(&self, graph: &Graph, tick: u64) -> Vec<OpenLetter> {
        let stretches: Vec<Option<EdgeId>> = (self.letters.iter())
            .map(|letter| match letter.subject {
                Subject::Commute => {
                    self.slow_stretch(graph, letter.writer, letter.at_the_drive, tick)
                }
                _ => None,
            })
            .collect();
        let shared_by = self.shared_by(&stretches);
        let told = |(place, letter): (usize, &Letter)| {
            let person = self.entities.get::<&Person>(letter.writer).ok()?;
            let (home, work) = self
                .building(person.home)
                .zip(self.building(person.work?))?;
            let stretch = stretches[place];
            let middle = |lane| graph.lane_point(lane, graph.edge(lane).length / 2.0);
            Some(OpenLetter {
                measured_noise: self.generated_play() && letter.subject == Subject::Noise,
                subject: letter.subject,
                writer: letter.writer,
                name: person.name(),
                work: work.model,
                times: letter.times,
                seconds: letter.seconds,
                latest: letter.latest,
                quick: letter.quick,
                at_the_drive: letter.at_the_drive,
                shared_by: shared_by[place],
                home: home.pos,
                work_at: work.pos,
                stretch: stretch.map(middle),
            })
        };
        self.letters.iter().enumerate().filter_map(told).collect()
    }

    /// Whether someone has a letter open.
    pub fn has_letter(&self, person: Entity) -> bool {
        self.letters.iter().any(|letter| letter.writer == person)
    }

    /// The thanks for the letters answered over the last day, oldest first.
    pub fn thanks(&self, tick: u64) -> Vec<Thanks> {
        let new = self.thanks.iter().filter(|thanks| thanks.left(tick) > 0.0);
        new.copied().collect()
    }

    /// The way someone usually takes to work, as a line from their drive
    /// to that of their work. `None` if they have never driven there, or
    /// the roads no longer make that way.
    pub fn usual_way(&self, graph: &Graph, person: Entity) -> Option<Vec<Vec2>> {
        let person = self.entities.get::<&Person>(person).ok()?;
        Some(self.whole_way_to_work(graph, &person)?.line(graph))
    }

    /// One level per point of the usual route, including turns.
    pub fn usual_levels(&self, graph: &Graph, person: Entity) -> Option<Vec<f32>> {
        let person = self.entities.get::<&Person>(person).ok()?;
        Some(
            self.whole_way_to_work(graph, &person)?
                .line_for(graph, false, |p, id, turning| {
                    graph.path_level(id, p, turning)
                }),
        )
    }

    /// The way someone usually takes to work, if its lanes are all still
    /// there and each still leads to the next. Just after an edit to a
    /// road of it they are not: the town hands the way on to the new
    /// lanes on its next step.
    fn whole_way_to_work(&self, graph: &Graph, person: &Person) -> Option<Way> {
        let lanes = person.usual_way_to_work()?;
        let (home, work) = self
            .building(person.home)
            .zip(self.building(person.work?))?;
        way_along(graph, home.door, work.door, lanes)
    }

    /// The slow stretch of someone's usual way to work, as of step `tick`:
    /// the lane they pull out into if the wait `at_the_drive` is what
    /// holds them up, and if not the lane that they remember losing the
    /// most time on, the first of those that cost them as much. `None` if
    /// the roads do not make that way: no other lane is theirs.
    fn slow_stretch(
        &self,
        graph: &Graph,
        id: Entity,
        at_the_drive: bool,
        tick: u64,
    ) -> Option<EdgeId> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let way = self.whole_way_to_work(graph, &person)?.edges;
        if at_the_drive {
            return way.first().copied();
        }
        let lost = |lane: &EdgeId| {
            let known = person.mind.delays.get(lane);
            known.map_or(0.0, |delay| delay.at(tick))
        };
        // From the end, since of equals the last counts.
        (way.iter().rev())
            .max_by(|a, b| lost(a).total_cmp(&lost(b)))
            .copied()
    }

    /// For the slow stretch of each open letter, how many people other
    /// than its writer take it on their usual way to work: one look at
    /// everyone for all of them.
    fn shared_by(&self, stretches: &[Option<EdgeId>]) -> Vec<u32> {
        let mut shared_by = vec![0; stretches.len()];
        let mut people = self.entities.query::<(Entity, &Person)>();
        for (id, person) in people.iter() {
            let Some(way) = person.usual_way_to_work() else {
                continue;
            };
            for (place, letter) in self.letters.iter().enumerate() {
                let takes = stretches[place].is_some_and(|lane| way.contains(&lane));
                shared_by[place] += u32::from(takes && letter.writer != id);
            }
        }
        shared_by
    }

    /// Whether the letters and the thanks are ones that a town can hold
    /// at step `tick`. A save that says otherwise is damaged: a letter
    /// from nobody would keep its place for ever, and one with its quick
    /// drives already counted would pay with no drive.
    pub(crate) fn letters_make_sense(&self, tick: u64) -> bool {
        let sound = |letter: &Letter| {
            let Ok(person) = self.entities.get::<&Person>(letter.writer) else {
                return false;
            };
            let Some(work) = person.work else {
                return false;
            };
            match letter.subject {
                Subject::Commute => letter.quick < QUICK_DRIVES,
                _ => letter.quick == 0 && self.story_is_valid(letter.subject, &person, work),
            }
        };
        let once = |(place, letter): (usize, &Letter)| {
            let earlier = &self.letters[..place];
            earlier.iter().all(|other| other.writer != letter.writer)
        };
        self.letters.len() <= MOST_LETTERS
            && self.letters.iter().all(sound)
            && self
                .letters
                .iter()
                .filter(|l| l.subject != Subject::Commute)
                .count()
                <= 1
            && self.letters.iter().enumerate().all(once)
            && self.thanks.iter().all(|thanks| {
                thanks.at <= tick && (thanks.subject == Subject::Commute || thanks.paid == 0)
            })
            && self.no_letter_before <= tick.saturating_add(ticks(PAUSE))
    }

    pub(super) fn check_answer(&mut self, id: Entity, tick: u64, took: f32, quick: bool) {
        let Some(letter) = self
            .letters
            .iter_mut()
            .find(|l| l.writer == id && l.subject == Subject::Commute)
        else {
            return;
        };
        letter.quick = if quick {
            letter.quick.saturating_add(1)
        } else {
            0
        };
        letter.latest = took;
        if letter.quick >= QUICK_DRIVES {
            self.no_letter_before = tick + ticks(PAUSE);
        }
    }

    /// Someone got to work at step `tick` from the drive `drove`. It counts
    /// towards the answer to their letter if they have one open, unless
    /// it was quick only because they set off late. If they have none,
    /// and it was slow as the one before, they write one.
    ///
    /// A letter that this drive answers is answered when the step is over
    /// (see `answer_letters`), and the wait for the next letter starts
    /// here: someone who gets to work later in the same step does not
    /// write.
    pub(super) fn drove_to_work(&mut self, graph: &Graph, id: Entity, drove: ToWork, tick: u64) {
        let ToWork {
            took,
            alone,
            before,
            at_the_drive,
            late,
        } = drove;
        let times = took / alone;
        if self.has_letter(id) {
            if !self.generated_play() && !(times <= ANSWERED_AT && late) {
                self.check_answer(id, tick, took, times <= ANSWERED_AT);
            }
            return;
        }
        let slow_again = times >= WRITES_AT && before.is_some_and(|before| before >= WRITES_AT);
        let lost_enough = took - alone >= LEAST_LOST;
        let room = self.letters.len() < MOST_LETTERS && tick >= self.no_letter_before;
        if !slow_again || !lost_enough || !room || day(tick) == 1 {
            return;
        }
        // A jam is at the junction its lane leads to: no two letters are
        // about the same one.
        let jam = |writer: Entity, at_the_drive: bool| {
            let stretch = self.slow_stretch(graph, writer, at_the_drive, tick);
            stretch.map(|lane| graph.edge(lane).to)
        };
        let Some(here) = jam(id, at_the_drive) else {
            return;
        };
        let told = |letter: &Letter| {
            letter.subject == Subject::Commute
                && jam(letter.writer, letter.at_the_drive) == Some(here)
        };
        if self.letters.iter().any(told) {
            return;
        }
        self.letters.push(Letter {
            subject: Subject::Commute,
            writer: id,
            times,
            seconds: took,
            at_the_drive,
            quick: 0,
            latest: took,
        });
        self.no_letter_before = tick + ticks(PAUSE);
    }

    /// Answers the letters whose writers' drives have been quick for long
    /// enough, at step `tick`: each pays the crew and leaves its thanks.
    /// The wait for the next letter began when the last of those drives
    /// was counted: see `drove_to_work`.
    pub(super) fn answer_letters(&mut self, budget: &mut Budget, tick: u64) {
        let answered =
            |letter: &Letter| letter.subject == Subject::Commute && letter.quick >= QUICK_DRIVES;
        while let Some(place) = self.letters.iter().position(answered) {
            let letter = self.letters.remove(place);
            self.thank(letter, tick, Some(budget));
        }
    }

    fn thank(&mut self, letter: Letter, tick: u64, budget: Option<&mut Budget>) {
        let Ok(person) = self.entities.get::<&Person>(letter.writer) else {
            return;
        };
        let work = person.work.and_then(|work| self.building(work));
        let Some((home, work)) = self.building(person.home).zip(work) else {
            return;
        };
        self.thanks.retain(|thanks| thanks.left(tick) > 0.0);
        self.thanks.push(Thanks {
            mode: self
                .feedback
                .work
                .get(&letter.writer)
                .map_or(commute::Mode::Drive, |j| j.mode),
            subject: letter.subject,
            name: person.name,
            work: work.model,
            before: letter.seconds,
            seconds: letter.latest,
            paid: budget.map_or(0, Budget::pay_for_a_letter),
            at: tick,
            home: home.pos,
        });
    }

    /// Takes away the letter that someone wrote, if they have one open:
    /// they are leaving town or their job.
    pub(super) fn drop_letter(&mut self, writer: Entity) {
        if self
            .letters
            .iter()
            .any(|l| l.writer == writer && l.subject == Subject::Noise)
        {
            self.close_noise(writer);
        }
        self.letters.retain(|letter| letter.writer != writer);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{put, street_town};
    use super::*;
    use std::collections::BTreeMap;

    use crate::budget::FOR_A_LETTER;
    use crate::curve::Bezier;
    use crate::editor::build_layout;
    use crate::graph::{Lanes, NodeId};
    use crate::maps::{self, DEMO_STREET_SPEED};
    use crate::upgrade;
    use crate::vehicle::{Leg, VehicleClass};

    /// How many times as long as alone on the roads a slow drive takes in
    /// these tests. Slow enough to write about, however short the drive:
    /// even the shortest of these drives loses more than `LEAST_LOST`.
    const SLOW: f32 = 20.0;

    /// Where a drive lost its time.
    #[derive(Clone, Copy)]
    enum Lost {
        /// All of it on one lane of the way, counted from the first.
        On(usize),
        /// Most of it waiting to pull out of the drive, and the rest on
        /// the last lane of the way.
        AtTheDrive,
    }

    /// The step at which it is `hour` o'clock on day `day_wanted`.
    fn at(day_wanted: u32, hour: f32) -> u64 {
        step_at(day_wanted, hour * HOUR)
    }

    /// Everyone with a job, in a fixed order.
    pub(in crate::town) fn workers(town: &Town) -> Vec<Entity> {
        let mut people = town.entities.query::<(Entity, &Person)>();
        let mut workers: Vec<Entity> = (people.iter())
            .filter(|(_, person)| person.work.is_some())
            .map(|(id, _)| id)
            .collect();
        workers.sort();
        workers
    }

    /// Puts up one more workshop, at the east end of the street, in a
    /// stroke of its own: jobs that nobody has yet.
    fn open_work(town: &mut Town, graph: &Graph) {
        put(town, graph, 280.0, 12.0, Model::SmallOffice);
        assert!(town.end_stroke());
    }

    /// Someone's home and their place of work: their trip to work.
    fn to_work(town: &Town, id: Entity) -> (Entity, Entity) {
        let person = town.entities.get::<&Person>(id).unwrap();
        (person.home, person.work.unwrap())
    }

    /// The quickest way from one building to another on empty roads, and
    /// how long it takes.
    fn way(town: &Town, graph: &Graph, (from, to): (Entity, Entity)) -> (Way, f32) {
        let door = |building: Entity| town.building(building).unwrap().door;
        let (way, _) = way_between(graph, door(from), door(to), |lane| {
            graph.free_flow_time(lane)
        })
        .unwrap();
        let alone = way.free_drive_time(graph, VehicleClass::Car);
        (way, alone)
    }

    /// The quickest way to work of someone, on empty roads, and how long
    /// it takes.
    fn way_to_work(town: &Town, graph: &Graph, id: Entity) -> (Way, f32) {
        way(town, graph, to_work(town, id))
    }

    /// Has someone get to work at step `tick` from a drive that took
    /// `times` as long as alone on the roads. All the time they lost, they
    /// lost on the first lane of their way.
    pub(in crate::town) fn drives_to_work(
        town: &mut Town,
        world: &mut World,
        id: Entity,
        times: f32,
        tick: u64,
    ) {
        let trip = to_work(town, id);
        drives(town, world, id, trip, times, tick, Lost::On(0));
    }

    /// Has someone end the drive `trip` at step `tick`. It took `times` as
    /// long as alone on the roads, and they `lost` that time where it
    /// says. The letters that this answers are answered.
    fn drives(
        town: &mut Town,
        world: &mut World,
        id: Entity,
        trip: (Entity, Entity),
        times: f32,
        tick: u64,
        lost: Lost,
    ) {
        arrives(town, world.graph(), id, trip, times, tick, lost);
        town.answer_letters(world.budget_mut(), tick);
    }

    /// The same, as far as the town hears of the drive: the step is not
    /// over, and no letter is answered yet.
    fn arrives(
        town: &mut Town,
        graph: &Graph,
        id: Entity,
        trip: (Entity, Entity),
        times: f32,
        tick: u64,
        lost: Lost,
    ) {
        // They set off in time for the shift that starts nearest then.
        town.entities.get::<&mut Person>(id).unwrap().bound_for = None;
        ends_drive(town, graph, id, trip, times, tick, lost);
    }

    /// The same, for someone who set off for the shift they are bound for.
    fn ends_drive(
        town: &mut Town,
        graph: &Graph,
        id: Entity,
        trip: (Entity, Entity),
        times: f32,
        tick: u64,
        lost: Lost,
    ) {
        let (way, empty_roads) = way(town, graph, trip);
        let thinking = Thinking {
            choice: Choice::Usual,
            expected: empty_roads,
            empty_roads,
            known: 0,
            roads: way.edges.len() as u32,
        };
        let took = times * empty_roads;
        let late = (took - empty_roads).max(0.0);
        let (waited, slow_lane) = match lost {
            Lost::On(lane) => (0.0, lane),
            Lost::AtTheDrive => (0.6 * late, way.edges.len() - 1),
        };
        let legs = (way.edges.iter().enumerate())
            .map(|(place, &edge)| Leg {
                edge,
                seconds: graph.free_flow_time(edge)
                    + if place == slow_lane {
                        late - waited
                    } else {
                        0.0
                    },
                share: 1.0,
            })
            .collect();
        let vehicle = Entity::DANGLING;
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.mind.habits.insert(trip, way.edges);
        person.place = Place::Driving(Drive {
            vehicle,
            from: trip.0,
            to: trip.1,
            thinking,
            waited,
        });
        town.driving.insert(vehicle, id);
        let arrival = Arrival {
            vehicle,
            travel_time: took - waited,
            legs,
        };
        town.arrived(graph, tick, &arrival);
    }

    /// Has someone drive to work slowly on the mornings of days 2 and 3:
    /// once is a bad morning, twice is how it usually goes.
    fn drives_slowly(town: &mut Town, world: &mut World, id: Entity) {
        for day_wanted in [2, 3] {
            drives_to_work(town, world, id, SLOW, at(day_wanted, 7.0));
        }
    }

    /// The writers of the open letters.
    fn writers(town: &Town, world: &World) -> Vec<Entity> {
        let letters = town.letters(world.graph(), world.tick());
        letters.iter().map(|letter| letter.writer).collect()
    }

    /// A street town where roads cost metres, with a letter open from one
    /// of its people, and that person.
    fn town_with_a_letter() -> (World, Town, Entity) {
        let (mut world, mut town) = street_town();
        world.budget_mut().set_free(false);
        let rosa = workers(&town)[0];
        drives_slowly(&mut town, &mut world, rosa);
        assert_eq!(writers(&town, &world), [rosa]);
        (world, town, rosa)
    }

    #[test]
    fn switching_to_a_walk_retires_a_driving_complaint_on_arrival() {
        let (mut world, mut town, writer) = town_with_a_letter();
        town.deck_enabled = true;
        town.level = 2;
        let (home, work) = to_work(&town, writer);
        assert!(town.try_walk(&world, writer, home, work));
        assert_eq!(writers(&town, &world), [writer]);
        let at = town.entities.get::<&Person>(writer).unwrap().wake_at;
        while world.tick() < at {
            world.step();
        }
        town.finish_walk(&world, writer, home, work, 0);
        assert!(writers(&town, &world).is_empty());
        assert!(town.thanks.is_empty());
    }

    #[test]
    fn a_letter_comes_from_someone_whose_drive_to_work_is_slow_and_says_who_and_how_slow() {
        let (mut world, mut town) = street_town();
        let rosa = workers(&town)[0];
        // One bad morning is not a letter.
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(2, 7.0));
        assert!(writers(&town, &world).is_empty());
        // The next morning it is how the drive usually goes.
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(3, 7.0));
        let letters = town.letters(world.graph(), at(3, 7.0));
        assert_eq!(letters.len(), 1);
        let letter = &letters[0];

        let person = town.entities.get::<&Person>(rosa).unwrap();
        let (home, work) = (person.home, person.work.unwrap());
        assert_eq!((letter.writer, letter.name), (rosa, person.name()));
        assert_eq!(letter.work, Model::SmallOffice);
        assert!((letter.times - SLOW).abs() < 0.01, "{}", letter.times);
        assert_eq!(letter.home, town.building(home).unwrap().pos);
        assert_eq!(letter.work_at, town.building(work).unwrap().pos);
        // The stretch they lost their time on is the first of their way.
        let (way, _) = way_to_work(&town, world.graph(), rosa);
        let lane = world.graph().edge(way.edges[0]);
        assert_eq!(letter.stretch, Some(lane.path.point_at(lane.length / 2.0)));
        // Nobody else has driven it yet.
        assert_eq!(letter.shared_by, 0);
        let name = person.name();
        assert_eq!(
            letter.said(),
            format!(
                "{name}: my drive to the small office takes {SLOW:.1} times as long as on empty roads."
            )
        );
    }

    #[test]
    fn a_letter_about_the_wait_to_pull_out_is_about_the_road_at_the_drive() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let lanes = |id: Entity| way_to_work(&town, world.graph(), id).0.edges;
        let far = (workers(&town).into_iter()).find(|&id| lanes(id).len() > 2);
        let (far, lanes) = (far.unwrap(), lanes(far.unwrap()));
        let middle = |world: &World, lane: EdgeId| {
            let lane = world.graph().edge(lane);
            Some(lane.path.point_at(lane.length / 2.0))
        };
        // They wait long to pull out, and lose less on the last lane.
        let trip = to_work(&town, far);
        for day_wanted in [2, 3] {
            let tick = at(day_wanted, 7.0);
            drives(
                &mut town,
                &mut world,
                far,
                trip,
                SLOW,
                tick,
                Lost::AtTheDrive,
            );
        }
        let letter = town.letters(world.graph(), at(3, 7.0))[0];
        assert!(letter.at_the_drive);
        assert_eq!(letter.stretch, middle(&world, lanes[0]));

        // Someone else's letter, written after such a wait: by the time it
        // is looked at, the wait is not what holds them up.
        let other = town.letters.first_mut().unwrap();
        other.at_the_drive = false;
        let letter = town.letters(world.graph(), at(3, 7.0))[0];
        assert!(!letter.at_the_drive);
        assert_eq!(letter.stretch, middle(&world, lanes[lanes.len() - 1]));
    }

    #[test]
    fn a_letter_tells_how_many_others_take_the_slow_stretch_to_work() {
        let (mut world, mut town) = street_town();
        let all = workers(&town);
        let first_lane = |id: Entity| way_to_work(&town, world.graph(), id).0.edges[0];
        let same_way: Vec<Entity> = (all.iter().copied())
            .filter(|&id| first_lane(id) == first_lane(all[0]))
            .collect();
        let (rosa, others) = (same_way[0], &same_way[1..3]);
        let other_way = (all.iter().copied()).find(|id| !same_way.contains(id));
        // The others get to work in good time, along the same lane, and
        // one more who sets off the other way.
        for &other in others.iter().chain(&other_way) {
            drives_to_work(&mut town, &mut world, other, 1.0, at(2, 6.5));
        }
        assert!(other_way.is_some());
        drives_slowly(&mut town, &mut world, rosa);
        let letters = town.letters(world.graph(), at(3, 7.0));
        assert_eq!(letters[0].shared_by, 2);
        assert!(letters[0].said().ends_with(" 2 people share my road."));
    }

    #[test]
    fn no_letter_comes_while_drives_are_quick_and_none_on_the_first_day() {
        let (mut world, mut town) = street_town();
        let all = workers(&town);
        // A little quicker than slow enough to write about, day after day.
        for day_wanted in 2..6 {
            let quick = WRITES_AT - 0.1;
            drives_to_work(&mut town, &mut world, all[0], quick, at(day_wanted, 7.0));
        }
        assert!(writers(&town, &world).is_empty());

        // Slow twice on the first day: the town has only just begun.
        for hour in [7.0, 9.0] {
            drives_to_work(&mut town, &mut world, all[1], SLOW, at(1, hour));
        }
        assert!(writers(&town, &world).is_empty());
        // Slow again on the second.
        drives_to_work(&mut town, &mut world, all[1], SLOW, at(2, 7.0));
        assert_eq!(writers(&town, &world), [all[1]]);
    }

    /// People of the demo town whose ways to work start on lanes that
    /// lead to different junctions, so that no two of them lose their
    /// time on the same stretch.
    fn apart(town: &Town, graph: &Graph, count: usize) -> Vec<Entity> {
        let mut junctions = BTreeSet::new();
        let mut found = Vec::new();
        for id in workers(town) {
            let (way, _) = way_to_work(town, graph, id);
            if junctions.insert(graph.edge(way.edges[0]).to) {
                found.push(id);
            }
        }
        assert!(found.len() >= count);
        found.truncate(count);
        found
    }

    #[test]
    fn no_more_than_three_are_open_and_one_person_writes_one() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let slow = apart(&town, world.graph(), 4);
        // Each has one slow morning, and then another, a day apart.
        for &id in &slow {
            drives_to_work(&mut town, &mut world, id, SLOW, at(2, 7.0));
        }
        for (place, &id) in slow.iter().enumerate() {
            drives_to_work(&mut town, &mut world, id, SLOW, at(3 + place as u32, 7.0));
        }
        assert_eq!(MOST_LETTERS, 3);
        assert_eq!(writers(&town, &world), slow[..3]);
    }

    #[test]
    fn someone_with_a_letter_open_writes_no_other_about_another_stretch() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let lanes = |id: Entity| way_to_work(&town, world.graph(), id).0.edges.len();
        let far = (workers(&town).into_iter()).find(|&id| lanes(id) > 2);
        let (far, last) = (far.unwrap(), lanes(far.unwrap()) - 1);
        let trip = to_work(&town, far);
        // What holds them up is the wait to pull out.
        for day_wanted in [2, 3] {
            let tick = at(day_wanted, 7.0);
            drives(
                &mut town,
                &mut world,
                far,
                trip,
                SLOW,
                tick,
                Lost::AtTheDrive,
            );
        }
        assert_eq!(writers(&town, &world), [far]);
        // Days later it is the last lane of their way, at another junction.
        for day_wanted in 5..8 {
            let tick = at(day_wanted, 7.0);
            drives(&mut town, &mut world, far, trip, SLOW, tick, Lost::On(last));
        }
        assert_eq!(town.letters.len(), 1);
        assert_eq!(writers(&town, &world), [far]);
    }

    #[test]
    fn nobody_writes_about_a_drive_that_loses_little_time() {
        let (mut world, mut town) = street_town();
        let rosa = workers(&town)[0];
        let (way, alone) = way_to_work(&town, world.graph(), rosa);
        assert_eq!(way.edges.len(), 1);
        // Many times as long as alone, and still not much time lost.
        let little = (alone + 0.9 * LEAST_LOST) / alone;
        assert!(little >= WRITES_AT, "{little}");
        for day_wanted in 2..5 {
            drives_to_work(&mut town, &mut world, rosa, little, at(day_wanted, 7.0));
        }
        assert!(writers(&town, &world).is_empty());
        // A little more lost is worth a letter.
        let enough = (alone + 1.1 * LEAST_LOST) / alone;
        drives_to_work(&mut town, &mut world, rosa, enough, at(5, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);
    }

    #[test]
    fn only_drives_to_work_are_written_about_and_answer_a_letter() {
        let (mut world, mut town) = street_town();
        let rosa = workers(&town)[0];
        let (home, work) = to_work(&town, rosa);
        let home_slowly = |town: &mut Town, world: &mut World, tick: u64| {
            drives(town, world, rosa, (work, home), SLOW, tick, Lost::On(0));
        };
        // Slow to work once, and slow home that evening.
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(2, 7.0));
        home_slowly(&mut town, &mut world, at(2, 17.0));
        assert!(writers(&town, &world).is_empty());
        // Quick to work, and slow home again: the slow drives home are not
        // what the next slow morning follows.
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(3, 7.0));
        home_slowly(&mut town, &mut world, at(3, 17.0));
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(4, 7.0));
        home_slowly(&mut town, &mut world, at(4, 17.0));
        assert!(writers(&town, &world).is_empty());
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(5, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);

        // A slow drive home between two quick mornings does not keep the
        // letter open.
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(6, 7.0));
        home_slowly(&mut town, &mut world, at(6, 17.0));
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(7, 7.0));
        assert!(writers(&town, &world).is_empty());
        assert_eq!(town.thanks(at(7, 7.0)).len(), 1);
    }

    #[test]
    fn a_slow_drive_out_is_not_written_about() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let id = workers(&town)[0];
        let home = to_work(&town, id).0;
        let out = {
            let mut buildings = town.entities.query::<(Entity, &Building)>();
            let mut out: Vec<Entity> = (buildings.iter())
                .filter(|(_, building)| building.kind == Kind::Commercial)
                .map(|(id, _)| id)
                .collect();
            out.sort();
            out[0]
        };
        // They know their way to work, and the drive there is quick.
        drives_to_work(&mut town, &mut world, id, 1.0, at(2, 7.0));
        for day_wanted in 2..5 {
            let tick = at(day_wanted, 19.0);
            drives(
                &mut town,
                &mut world,
                id,
                (home, out),
                SLOW,
                tick,
                Lost::On(0),
            );
        }
        assert!(writers(&town, &world).is_empty());
    }

    #[test]
    fn a_slow_drive_to_the_last_job_is_not_the_first_of_two_to_the_new_one() {
        let (mut world, mut town) = street_town();
        open_work(&mut town, world.graph());
        let rosa = workers(&town)[0];
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(2, 7.0));
        let old = to_work(&town, rosa).1;
        let open = town.with_room_jobs();
        let (new, _) = open.iter().find(|&&(work, _)| work != old).unwrap();
        town.quit_job(rosa, at(2, 12.0));
        town.take_job(world.graph(), rosa, *new, at(2, 12.0));
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(3, 7.0));
        assert!(writers(&town, &world).is_empty());
        drives_to_work(&mut town, &mut world, rosa, SLOW, at(4, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);
    }

    #[test]
    fn a_new_letter_waits_a_while_after_one_is_written_and_after_one_is_answered() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let slow = apart(&town, world.graph(), 3);
        for &id in &slow {
            drives_to_work(&mut town, &mut world, id, SLOW, at(2, 7.0));
        }
        // Two more slow mornings, half an hour apart: one letter.
        drives_to_work(&mut town, &mut world, slow[0], SLOW, at(3, 7.0));
        drives_to_work(&mut town, &mut world, slow[1], SLOW, at(3, 7.5));
        assert_eq!(writers(&town, &world), [slow[0]]);
        // The second writes the next morning.
        drives_to_work(&mut town, &mut world, slow[1], SLOW, at(4, 7.0));
        assert_eq!(writers(&town, &world), [slow[0], slow[1]]);

        // The first letter is answered. The third person, slow again half
        // an hour later, does not write yet.
        for day_wanted in [5, 6] {
            drives_to_work(&mut town, &mut world, slow[0], 1.0, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [slow[1]]);
        drives_to_work(&mut town, &mut world, slow[2], SLOW, at(6, 7.5));
        assert_eq!(writers(&town, &world), [slow[1]]);
        drives_to_work(&mut town, &mut world, slow[2], SLOW, at(7, 7.5));
        assert_eq!(writers(&town, &world), [slow[1], slow[2]]);
    }

    #[test]
    fn two_letters_are_not_about_the_same_stretch_of_road() {
        let (mut world, mut town) = street_town();
        let all = workers(&town);
        let first_lane = |id: Entity| way_to_work(&town, world.graph(), id).0.edges[0];
        // Two who set off along the same lane, and one who goes the other
        // way.
        let east = first_lane(all[0]);
        let same = (all[1..].iter().copied()).find(|&id| first_lane(id) == east);
        let other = (all[1..].iter().copied()).find(|&id| first_lane(id) != east);
        let (same, other) = (same.unwrap(), other.unwrap());

        drives_slowly(&mut town, &mut world, all[0]);
        assert_eq!(writers(&town, &world), [all[0]]);
        // The second is as slow, days later: it is the same jam.
        for day_wanted in [5, 6] {
            drives_to_work(&mut town, &mut world, same, SLOW, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [all[0]]);
        // The third loses their time elsewhere, and writes.
        for day_wanted in [7, 8] {
            drives_to_work(&mut town, &mut world, other, SLOW, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [all[0], other]);
    }

    #[test]
    fn two_letters_are_not_about_two_lanes_that_lead_to_the_same_junction() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        // Two people whose ways to work reach one junction along
        // different roads, each with the place of that lane in their way.
        let pair = {
            let graph = world.graph();
            let mut reached: BTreeMap<NodeId, (Entity, usize, EdgeId)> = BTreeMap::new();
            let mut pair = None;
            for id in workers(&town) {
                let (way, _) = way_to_work(&town, graph, id);
                for (place, &lane) in way.edges.iter().enumerate() {
                    match reached.get(&graph.edge(lane).to) {
                        Some(&(other, other_place, other_lane))
                            if other != id && other_lane != lane =>
                        {
                            pair = pair.or(Some(((other, other_place), (id, place))));
                        }
                        Some(_) => {}
                        None => {
                            reached.insert(graph.edge(lane).to, (id, place, lane));
                        }
                    }
                }
            }
            pair.expect("two roads to one junction")
        };
        let ((first, first_lane), (second, second_lane)) = pair;
        let trip = to_work(&town, first);
        for day_wanted in [2, 3] {
            let (tick, lost) = (at(day_wanted, 7.0), Lost::On(first_lane));
            drives(&mut town, &mut world, first, trip, SLOW, tick, lost);
        }
        assert_eq!(writers(&town, &world), [first]);
        // The second is held up on another road into the same junction.
        let trip = to_work(&town, second);
        for day_wanted in [5, 6] {
            let (tick, lost) = (at(day_wanted, 7.0), Lost::On(second_lane));
            drives(&mut town, &mut world, second, trip, SLOW, tick, lost);
        }
        assert_eq!(writers(&town, &world), [first]);
    }

    #[test]
    fn a_letter_answered_in_a_step_keeps_another_from_being_written_in_that_step() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let slow = apart(&town, world.graph(), 2);
        let (first, second) = (slow[0], slow[1]);
        drives_slowly(&mut town, &mut world, first);
        assert_eq!(writers(&town, &world), [first]);
        // The first has a quick morning, and the second a slow one.
        drives_to_work(&mut town, &mut world, first, 1.0, at(4, 7.0));
        drives_to_work(&mut town, &mut world, second, SLOW, at(4, 7.0));
        assert_eq!(writers(&town, &world), [first]);

        // The next morning both get to work in the same step: the first
        // quick again, the second slow again.
        let tick = at(5, 7.0);
        for (id, times) in [(first, 1.0), (second, SLOW)] {
            let trip = to_work(&town, id);
            arrives(&mut town, world.graph(), id, trip, times, tick, Lost::On(0));
        }
        town.answer_letters(world.budget_mut(), tick);
        assert_eq!(town.thanks(tick).len(), 1);
        assert!(writers(&town, &world).is_empty());
        // The second writes once the wait after the answer is over.
        drives_to_work(&mut town, &mut world, second, SLOW, at(6, 7.0));
        assert_eq!(writers(&town, &world), [second]);
    }

    #[test]
    fn a_letter_has_no_stretch_while_the_roads_do_not_make_its_writers_way() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let lanes = |id: Entity| way_to_work(&town, world.graph(), id).0.edges;
        let all = workers(&town);
        let (far, first, shares) = (all.iter().copied())
            .find_map(|id| {
                let way = lanes(id);
                if way.len() <= 2 {
                    return None;
                }
                let first = way[0];
                let shares = all
                    .iter()
                    .copied()
                    .find(|&other| other != id && lanes(other).contains(&first))?;
                let lane = world.graph().edge(first);
                let pin = lane.path.point_at(lane.length / 2.0);
                let speed = world.graph().segment(lane.segment).speed_limit;
                let picks = upgrade::picks(world.graph(), &[pin], 6.0);
                let plan = upgrade::plan(
                    world.graph(),
                    &town,
                    u32::MAX,
                    &picks,
                    Lanes::two_way(2),
                    speed,
                );
                let home = town.entities.get::<&Person>(id).ok()?.home;
                if plan.room.removed.contains(&home) {
                    return None;
                }
                Some((id, first, shares))
            })
            .expect("a worker whose home survives widening");
        // Someone else takes the lane at the writer's drive to work.
        drives_to_work(&mut town, &mut world, shares, 1.0, at(2, 6.5));
        let trip = to_work(&town, far);
        for day_wanted in [2, 3] {
            let tick = at(day_wanted, 7.0);
            drives(
                &mut town,
                &mut world,
                far,
                trip,
                SLOW,
                tick,
                Lost::AtTheDrive,
            );
        }
        let tick = at(3, 7.0);
        let before = town.letters(world.graph(), tick)[0];
        let lane = world.graph().edge(first);
        let pin = lane.path.point_at(lane.length / 2.0);
        assert_eq!((before.stretch, before.shared_by), (Some(pin), 1));
        assert!(town.usual_way(world.graph(), far).is_some());

        // The player makes the road at the writer's drive wider, with the
        // game paused: the town has yet to take the change in.
        let speed = world.graph().segment(lane.segment).speed_limit;
        let picks = upgrade::picks(world.graph(), &[pin], 6.0);
        let wider = Lanes::two_way(2);
        let plan = upgrade::plan(world.graph(), &town, u32::MAX, &picks, wider, speed);
        assert!(upgrade::build(&mut world, &plan));
        let edit = world.last_edit().unwrap().clone();
        town.make_room_for_roads(world.graph(), &edit, tick);
        assert!(town.entities.contains(far) && !world.graph().edge_is_live(first));
        // The pin is not on another lane of the way: it is at the home.
        let letter = town.letters(world.graph(), tick)[0];
        assert_eq!((letter.stretch, letter.shared_by), (None, 0));
        assert!(letter.at_the_drive);
        assert!(town.usual_way(world.graph(), far).is_none());

        // A step on, the way is along the new lanes.
        town.step(&mut world);
        let letter = town.letters(world.graph(), tick)[0];
        let stretch = letter.stretch.expect("the way is whole again");
        assert!(stretch.distance(pin) < 2.0 * LANE_WIDTH, "{stretch} {pin}");
        assert_eq!(letter.shared_by, 1);
        assert!(town.usual_way(world.graph(), far).is_some());
    }

    #[test]
    fn the_usual_way_runs_from_the_home_to_the_place_of_work_on_every_road() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let all = workers(&town);
        for &id in &all {
            drives_to_work(&mut town, &mut world, id, 1.0, at(2, 7.0));
        }
        let graph = world.graph();
        for &id in &all {
            let (way, _) = way_to_work(&town, graph, id);
            let (first, last) = (way.edges[0], way.edges[way.edges.len() - 1]);
            let line = town.usual_way(graph, id).expect("they have driven to work");
            assert_eq!(line[0], graph.lane_point(first, way.start));
            assert_eq!(line[line.len() - 1], graph.lane_point(last, way.stop));
            // It is about as long as the lanes of the way: no stretch is
            // left out, and none is crossed twice.
            let driven = way.time(graph, |lane| graph.edge(lane).length);
            let pieces = line.windows(2);
            let length: f32 = pieces.map(|pair| pair[0].distance(pair[1])).sum();
            assert!((0.9 * driven - 20.0..1.1 * driven + 20.0).contains(&length));
        }
    }

    #[test]
    fn a_letter_is_answered_when_the_drive_is_quick_twice_running_and_not_by_one_lucky_drive() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        // One quick morning, then one that is only nearly quick enough.
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(4, 7.0));
        let nearly = ANSWERED_AT + 0.1;
        drives_to_work(&mut town, &mut world, rosa, nearly, at(5, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);
        // A quick one after that is the first of two again.
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(6, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);
        let letter = &town.letters(world.graph(), at(6, 7.0))[0];
        assert_eq!((letter.quick, QUICK_DRIVES), (1, 2));
        assert!(town.thanks(at(6, 7.0)).is_empty());

        drives_to_work(&mut town, &mut world, rosa, 1.0, at(7, 7.0));
        assert!(writers(&town, &world).is_empty());
        assert_eq!(town.thanks(at(7, 7.0)).len(), 1);
    }

    #[test]
    fn a_quick_drive_that_set_off_after_the_shift_had_started_answers_no_letter() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        let trip @ (home, work) = to_work(&town, rosa);
        let person = town.entities.query_one_mut::<&mut Person>(rosa).unwrap();
        person.shift = 8.0 * HOUR;
        person.mind.took.insert(trip, 20.0);
        // Rosa gets home at 12:30, long after the time to set off, goes
        // in at once, and is there an hour later, after a drive that
        // took `times` as long as alone on the roads.
        let goes_in_late = |town: &mut Town, world: &mut World, day_wanted: u32, times: f32| {
            let home_at = at(day_wanted, 12.5);
            town.arrive_at(world.graph(), rosa, home, home_at);
            let person = town.entities.query_one_mut::<&mut Person>(rosa).unwrap();
            assert_eq!(person.wake_at, home_at + 1);
            person.set_out(home_at + 1);
            let in_at = home_at + ticks(HOUR);
            ends_drive(town, world.graph(), rosa, trip, times, in_at, Lost::On(0));
            town.answer_letters(world.budget_mut(), in_at);
        };
        // Two days running she has the road to herself. The rush is as
        // it was, for all she has seen of it: the letter is open, with no
        // quick drive to its name, and she allows as long for the way as
        // before.
        goes_in_late(&mut town, &mut world, 4, 1.0);
        goes_in_late(&mut town, &mut world, 5, 1.0);
        let open =
            |town: &Town, world: &World, tick: u64| town.letters(world.graph(), tick)[0].quick;
        assert_eq!(open(&town, &world, at(5, 14.0)), 0);
        assert!(town.thanks(at(5, 14.0)).is_empty());
        let person = town.entities.get::<&Person>(rosa).unwrap();
        assert_eq!(person.mind.took[&trip], 20.0);
        assert_eq!(person.work, Some(work));
        drop(person);

        // A slow drive that set off late still sets the count back.
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(6, 7.0));
        assert_eq!(open(&town, &world, at(6, 7.0)), 1);
        goes_in_late(&mut town, &mut world, 6, SLOW);
        assert_eq!(open(&town, &world, at(6, 14.0)), 0);
    }

    #[test]
    fn a_drive_that_nobody_would_change_job_over_is_quick_enough_to_answer_a_letter() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        assert_eq!(ANSWERED_AT, BAD_DRIVE);
        // Nearly twice as long as alone, two mornings running: the road
        // is full, and the jam is gone.
        drives_to_work(&mut town, &mut world, rosa, 1.9, at(4, 7.0));
        assert_eq!(writers(&town, &world), [rosa]);
        drives_to_work(&mut town, &mut world, rosa, 1.9, at(5, 7.0));
        assert!(writers(&town, &world).is_empty());
        assert_eq!(town.thanks(at(5, 7.0)).len(), 1);
    }

    #[test]
    fn an_answer_pays_the_metres_once_and_leaves_a_thank_you() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        let before = world.budget().metres();
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(4, 7.0));
        assert_eq!(world.budget().metres(), before);
        drives_to_work(&mut town, &mut world, rosa, 1.0, at(5, 7.0));
        assert_eq!(world.budget().metres(), before + FOR_A_LETTER as i32);

        let thanks = town.thanks(at(5, 7.0));
        assert_eq!(thanks.len(), 1);
        let person = town.entities.get::<&Person>(rosa).unwrap();
        let (name, home) = (person.name(), person.home);
        drop(person);
        // As long as alone on the roads: their way is one lane long.
        let (way, seconds) = way_to_work(&town, world.graph(), rosa);
        assert_eq!(way.edges.len(), 1);
        assert_eq!(thanks[0].name(), name);
        assert_eq!(
            (thanks[0].work, thanks[0].paid),
            (Model::SmallOffice, FOR_A_LETTER)
        );
        assert_eq!(thanks[0].home, town.building(home).unwrap().pos);
        assert!((thanks[0].seconds - seconds).abs() < 0.01);
        // The drive before was the slow one that the letter was about.
        let slow = SLOW * seconds;
        assert!((thanks[0].before - slow).abs() < 0.01);
        assert_eq!(
            thanks[0].said(),
            format!(
                "{name}: thank you. My drive to the small office took {slow:.0} s, \
                 and takes {seconds:.0} s now."
            )
        );
        // It is new for a day, and then it is gone.
        assert_eq!(thanks[0].left(at(5, 7.0)), 1.0);
        assert!((thanks[0].left(at(5, 19.0)) - 0.5).abs() < 0.01);
        assert!(town.thanks(at(6, 7.0)).is_empty());

        // More quick mornings pay nothing more.
        for day_wanted in 6..9 {
            drives_to_work(&mut town, &mut world, rosa, 1.0, at(day_wanted, 7.0));
        }
        assert_eq!(world.budget().metres(), before + FOR_A_LETTER as i32);
    }

    #[test]
    fn with_free_build_on_an_answer_pays_nothing_and_the_thank_you_still_comes() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        world.budget_mut().set_free(true);
        let before = world.budget().metres();
        for day_wanted in [4, 5] {
            drives_to_work(&mut town, &mut world, rosa, 1.0, at(day_wanted, 7.0));
        }
        assert_eq!(world.budget().metres(), before);
        let thanks = town.thanks(at(5, 7.0));
        assert_eq!(thanks.len(), 1);
        assert_eq!(thanks[0].paid, 0);
    }

    /// The letter is gone, with no thank-you and no pay, and quick drives
    /// by those who are still there bring neither.
    fn gone_unpaid(mut world: World, mut town: Town, rosa: Entity, before: i32) {
        // Not kept either: it would take the place of another.
        assert!(town.letters.is_empty());
        if town.entities.contains(rosa) {
            let has_work = |town: &Town| town.entities.get::<&Person>(rosa).unwrap().work.is_some();
            if !has_work(&town) {
                town.hire(world.graph(), at(4, 0.0));
            }
            assert!(has_work(&town));
            for day_wanted in [4, 5] {
                drives_to_work(&mut town, &mut world, rosa, 1.0, at(day_wanted, 7.0));
            }
        }
        assert!(town.thanks(at(5, 7.0)).is_empty());
        assert_eq!(world.budget().metres(), before);
    }

    #[test]
    fn pulling_the_home_down_takes_the_letter_away_and_pays_nothing() {
        let (world, mut town, rosa) = town_with_a_letter();
        let before = world.budget().metres();
        let home = town.entities.get::<&Person>(rosa).unwrap().home;
        assert!(town.remove(world.graph(), home, at(3, 12.0)));
        assert!(!town.entities.contains(rosa));
        gone_unpaid(world, town, rosa, before);
    }

    #[test]
    fn a_writer_who_moves_out_or_loses_or_changes_their_job_takes_the_letter_with_them() {
        // They move out.
        let (world, mut town, rosa) = town_with_a_letter();
        let before = world.budget().metres();
        town.leave_town(rosa, at(3, 12.0));
        gone_unpaid(world, town, rosa, before);

        // Their place of work comes down.
        let (world, mut town, rosa) = town_with_a_letter();
        open_work(&mut town, world.graph());
        let work = town.entities.get::<&Person>(rosa).unwrap().work.unwrap();
        assert!(town.remove(world.graph(), work, at(3, 12.0)));
        gone_unpaid(world, town, rosa, before);

        // They take a job somewhere else.
        let (world, mut town, rosa) = town_with_a_letter();
        open_work(&mut town, world.graph());
        let old = town.entities.get::<&Person>(rosa).unwrap().work.unwrap();
        let open = town.with_room_jobs();
        let (new, _) = open.iter().find(|&&(work, _)| work != old).unwrap();
        town.quit_job(rosa, at(3, 12.0));
        town.take_job(world.graph(), rosa, *new, at(3, 12.0));
        gone_unpaid(world, town, rosa, before);
    }

    #[test]
    fn taking_back_the_stroke_that_built_the_home_takes_the_letter_away() {
        let (mut world, mut town) = street_town();
        world.budget_mut().set_free(false);
        open_work(&mut town, world.graph());
        // One more cottage, in a stroke of its own, and someone in it who
        // works in the town that was there.
        let site = town.site_near(
            world.graph(),
            Vec2::new(286.0, -20.0),
            Model::SmallResidential,
        );
        let home = town.place(world.graph(), site.unwrap()).unwrap();
        assert!(town.end_stroke());
        town.move_in(world.graph(), home, world.tick());
        town.hire(world.graph(), world.tick());
        let new = (workers(&town).into_iter())
            .find(|&id| to_work(&town, id).0 == home)
            .expect("someone with a job moved in");
        drives_slowly(&mut town, &mut world, new);
        assert_eq!(writers(&town, &world), [new]);

        let before = world.budget().metres();
        assert!(town.undo(world.graph(), at(3, 12.0)));
        assert!(!town.entities.contains(new) && town.building(home).is_none());
        // Built again, the home is empty: nobody is there to thank.
        assert!(town.redo(world.graph(), at(3, 13.0)));
        gone_unpaid(world, town, new, before);
    }

    #[test]
    fn a_road_built_through_the_home_takes_the_letter_away() {
        let (mut world, mut town, rosa) = town_with_a_letter();
        let home = to_work(&town, rosa).0;
        let pos = town.building(home).unwrap().pos;
        // A road north from the street, through the middle of the home.
        let piece = Bezier::straight(Vec2::new(pos.x, 0.0), Vec2::new(pos.x, -80.0));
        let built = world.edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        let before = world.budget().metres();
        assert!(town.make_room_for_roads(world.graph(), &built, at(3, 12.0)));
        assert!(!town.entities.contains(rosa));
        gone_unpaid(world, town, rosa, before);
    }
}
