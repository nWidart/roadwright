//! Letters from residents: one person's slow drive to work, told to the
//! player, with metres of road for putting it right.
//!
//! Someone writes as they get to work from a drive that took `WRITES_AT`
//! times as long as alone on the roads, if their drive to work before it
//! did too: one bad morning is not a letter. At most `MOST_LETTERS` are
//! open, one from each writer and no two about the same jam, and a new one
//! waits a while after the last. Nobody writes on the first day of a town.
//!
//! A letter is answered by its writer's own drives to work: `QUICK_DRIVES`
//! running that take no more than `ANSWERED_AT` times as long as alone. It
//! pays metres of road at once (see `budget::FOR_A_LETTER`) and leaves a
//! thank-you. A letter never runs out. It goes away, with no pay and no
//! thank-you, when its writer leaves town or leaves the job it is about.
//!
//! A letter keeps only who wrote it and how their drives went. Which
//! stretch of the way is the slow one, where it is and who shares it is
//! worked out when asked, from what the writer remembers of the roads, so
//! that it is right after any edit.

use super::*;
use crate::budget::Budget;
use crate::vehicle::Route;
use crate::world::line_ahead;

/// The most letters that are open at once. More is a list of chores.
pub const MOST_LETTERS: usize = 3;
/// Someone writes about a drive to work that takes at least this many
/// times as long as alone on the roads, twice running. More than
/// `BAD_DRIVE`, at which people start to look for another job: a letter
/// is for a drive that is plainly bad. Less makes letters of drives that a
/// full road explains; more leaves a jammed street with nobody to speak
/// for it.
pub const WRITES_AT: f32 = 2.5;
/// A drive to work that takes no more than this many times as long as
/// alone on the roads is quick enough to answer a letter: the longest
/// drive that costs no happiness. Well below `WRITES_AT`, so that a drive
/// that hovers round one of the two neither writes nor answers by turns.
pub const ANSWERED_AT: f32 = BEARABLE_COMMUTE;
/// How many drives to work running must be that quick. One could be luck;
/// with more the thank-you comes days after the road that earned it.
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
}

/// An open letter, with what there is to show and tell of it now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenLetter {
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
    pub shared_by: u32,
    /// The middle of the writer's home and of their place of work.
    pub home: Vec2,
    pub work_at: Vec2,
    /// The middle of the slow stretch: the lane on their usual way to work
    /// that they remember losing the most time on, or the lane they pull
    /// out into. `None` if that way is no longer there.
    pub stretch: Option<Vec2>,
}

impl OpenLetter {
    /// The letter in the writer's words.
    pub fn said(&self) -> String {
        let work = self.work.spec().name.to_lowercase();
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
    /// Index into the list of names.
    pub(super) name: u32,
    /// The model of the writer's place of work.
    pub work: Model,
    /// How long their drive to work takes now, s.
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
        let work = self.work.spec().name.to_lowercase();
        format!(
            "{}: thank you. My drive to the {work} is back to {:.0} s.",
            self.name(),
            self.seconds
        )
    }
}

impl Town {
    /// The open letters, oldest first.
    pub fn letters(&self, graph: &Graph, tick: u64) -> Vec<OpenLetter> {
        let told = |letter: &Letter| {
            let person = self.entities.get::<&Person>(letter.writer).ok()?;
            let (home, work) = self
                .building(person.home)
                .zip(self.building(person.work?))?;
            let stretch = self.slow_stretch(graph, letter.writer, letter.at_the_drive, tick);
            let middle = |lane| graph.lane_point(lane, graph.edge(lane).length / 2.0);
            Some(OpenLetter {
                writer: letter.writer,
                name: person.name(),
                work: work.model,
                times: letter.times,
                seconds: letter.seconds,
                latest: letter.latest,
                quick: letter.quick,
                at_the_drive: letter.at_the_drive,
                shared_by: stretch.map_or(0, |lane| self.others_on(lane, letter.writer)),
                home: home.pos,
                work_at: work.pos,
                stretch: stretch.map(middle),
            })
        };
        self.letters.iter().filter_map(told).collect()
    }

    /// The thanks for the letters answered over the last day, oldest first.
    pub fn thanks(&self, tick: u64) -> Vec<Thanks> {
        let new = self.thanks.iter().filter(|thanks| thanks.left(tick) > 0.0);
        new.copied().collect()
    }

    /// The way someone usually takes to work, as a line from their drive
    /// to that of their work. `None` if they have never driven there, or
    /// the roads of that way are no longer there.
    pub fn usual_way(&self, graph: &Graph, person: Entity) -> Option<Vec<Vec2>> {
        let person = self.entities.get::<&Person>(person).ok()?;
        let lanes = person.usual_way_to_work()?;
        let (home, work) = self
            .building(person.home)
            .zip(self.building(person.work?))?;
        let way = way_along(graph, home.door, work.door, lanes)?;
        let route = Route {
            edges: way.edges,
            leg: 0,
            stop: Some(way.stop),
        };
        Some(line_ahead(graph, &route, way.start))
    }

    /// The slow stretch of someone's usual way to work, as of step `tick`:
    /// the lane they pull out into if the wait `at_the_drive` is what
    /// holds them up, and if not the lane that they remember losing the
    /// most time on, the first of those that cost them as much. `None` if
    /// they have no such way.
    fn slow_stretch(
        &self,
        graph: &Graph,
        id: Entity,
        at_the_drive: bool,
        tick: u64,
    ) -> Option<EdgeId> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let way = person.usual_way_to_work()?;
        let mut lanes = way.iter().filter(|&&lane| graph.edge_is_live(lane));
        if at_the_drive {
            return lanes.next().copied();
        }
        let lost = |lane: &EdgeId| {
            let known = person.mind.delays.get(lane);
            known.map_or(0.0, |delay| delay.at(tick))
        };
        // From the end, since of equals the last counts.
        (lanes.rev())
            .max_by(|a, b| lost(a).total_cmp(&lost(b)))
            .copied()
    }

    /// How many people other than `writer` take `lane` on their usual way
    /// to work.
    fn others_on(&self, lane: EdgeId, writer: Entity) -> u32 {
        let takes = |person: &Person| {
            let way = person.usual_way_to_work();
            way.is_some_and(|way| way.contains(&lane))
        };
        let mut people = self.entities.query::<(Entity, &Person)>();
        let others = people.iter().filter(|&(id, _)| id != writer);
        others.filter(|(_, person)| takes(person)).count() as u32
    }

    /// Someone got to work at step `tick` from the drive `drove`. It counts
    /// towards the answer to their letter if they have one open. If not,
    /// and it was slow as the one before, they write one.
    pub(super) fn drove_to_work(&mut self, graph: &Graph, id: Entity, drove: ToWork, tick: u64) {
        let ToWork {
            took,
            alone,
            before,
            at_the_drive,
        } = drove;
        let times = took / alone;
        if let Some(letter) = self.letters.iter_mut().find(|letter| letter.writer == id) {
            letter.quick = if times <= ANSWERED_AT {
                letter.quick + 1
            } else {
                0
            };
            letter.latest = took;
            return;
        }
        let slow_again = times >= WRITES_AT && before.is_some_and(|before| before >= WRITES_AT);
        let room = self.letters.len() < MOST_LETTERS && tick >= self.no_letter_before;
        if !slow_again || !room || day(tick) == 1 {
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
        let told = |letter: &Letter| jam(letter.writer, letter.at_the_drive) == Some(here);
        if self.letters.iter().any(told) {
            return;
        }
        self.letters.push(Letter {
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
    pub(super) fn answer_letters(&mut self, budget: &mut Budget, tick: u64) {
        let answered = |letter: &Letter| letter.quick >= QUICK_DRIVES;
        while let Some(place) = self.letters.iter().position(answered) {
            let letter = self.letters.remove(place);
            self.no_letter_before = tick + ticks(PAUSE);
            // The writer is in town and in the job: the letter goes when
            // they are not.
            let Ok(person) = self.entities.get::<&Person>(letter.writer) else {
                continue;
            };
            let work = person.work.and_then(|work| self.building(work));
            let Some((home, work)) = self.building(person.home).zip(work) else {
                continue;
            };
            let thanks = Thanks {
                name: person.name,
                work: work.model,
                seconds: letter.latest,
                paid: budget.pay_for_a_letter(),
                at: tick,
                home: home.pos,
            };
            drop(person);
            self.thanks.retain(|thanks| thanks.left(tick) > 0.0);
            self.thanks.push(thanks);
        }
    }

    /// Takes away the letter that someone wrote, if they have one open:
    /// they are leaving town or their job.
    pub(super) fn drop_letter(&mut self, writer: Entity) {
        self.letters.retain(|letter| letter.writer != writer);
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::street_town;
    use super::*;
    use crate::budget::FOR_A_LETTER;
    use crate::maps;
    use crate::vehicle::Leg;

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

    /// The quickest way to work of someone, on empty roads, and how long
    /// it takes.
    fn way_to_work(town: &Town, graph: &Graph, id: Entity) -> (Way, f32) {
        let person = town.entities.get::<&Person>(id).unwrap();
        let home = town.building(person.home).unwrap().door;
        let work = town.building(person.work.unwrap()).unwrap().door;
        way_between(graph, home, work, |lane| graph.free_flow_time(lane)).unwrap()
    }

    /// Has someone get to work at step `tick` from a drive that took
    /// `times` as long as alone on the roads. All the time they lost, they
    /// lost on the first lane of their way.
    fn drives_to_work(town: &mut Town, world: &mut World, id: Entity, times: f32, tick: u64) {
        drives(town, world, id, times, tick, false);
    }

    /// The same. With `waits`, they lost most of the time waiting to pull
    /// out of their drive, and the rest on the last lane of their way.
    fn drives(town: &mut Town, world: &mut World, id: Entity, times: f32, tick: u64, waits: bool) {
        let graph = world.graph();
        let (way, empty_roads) = way_to_work(town, graph, id);
        let thinking = Thinking {
            choice: Choice::Usual,
            expected: empty_roads,
            empty_roads,
            known: 0,
            roads: way.edges.len() as u32,
        };
        let took = times * thinking.alone();
        let lost = (took - empty_roads).max(0.0);
        let waited = if waits { 0.6 * lost } else { 0.0 };
        let slow_lane = if waits { way.edges.len() - 1 } else { 0 };
        let legs = (way.edges.iter().enumerate())
            .map(|(place, &edge)| Leg {
                edge,
                seconds: graph.free_flow_time(edge)
                    + if place == slow_lane {
                        lost - waited
                    } else {
                        0.0
                    },
                share: 1.0,
            })
            .collect();
        let vehicle = Entity::DANGLING;
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        let (from, to) = (person.home, person.work.unwrap());
        person.mind.habits.insert((from, to), way.edges);
        person.place = Place::Driving(Drive {
            vehicle,
            from,
            to,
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
        town.answer_letters(world.budget_mut(), tick);
    }

    /// Has someone drive to work slowly on the mornings of days 2 and 3:
    /// once is a bad morning, twice is how it usually goes.
    fn drives_slowly(town: &mut Town, world: &mut World, id: Entity) {
        for day_wanted in [2, 3] {
            drives_to_work(town, world, id, 3.0, at(day_wanted, 7.0));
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
    fn a_letter_comes_from_someone_whose_drive_to_work_is_slow_and_says_who_and_how_slow() {
        let (mut world, mut town) = street_town();
        let rosa = workers(&town)[0];
        // One bad morning is not a letter.
        drives_to_work(&mut town, &mut world, rosa, 3.0, at(2, 7.0));
        assert!(writers(&town, &world).is_empty());
        // The next morning it is how the drive usually goes.
        drives_to_work(&mut town, &mut world, rosa, 3.0, at(3, 7.0));
        let letters = town.letters(world.graph(), at(3, 7.0));
        assert_eq!(letters.len(), 1);
        let letter = &letters[0];

        let person = town.entities.get::<&Person>(rosa).unwrap();
        let (home, work) = (person.home, person.work.unwrap());
        assert_eq!((letter.writer, letter.name), (rosa, person.name()));
        assert_eq!(letter.work, Model::Workshop);
        assert!((letter.times - 3.0).abs() < 0.01, "{}", letter.times);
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
            format!("{name}: my drive to the workshop takes 3.0 times as long as on empty roads.")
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
        for day_wanted in [2, 3] {
            drives(&mut town, &mut world, far, 3.0, at(day_wanted, 7.0), true);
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
        // The others get to work in good time, along the same lane.
        for &other in others {
            drives_to_work(&mut town, &mut world, other, 1.0, at(2, 6.5));
        }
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
            drives_to_work(&mut town, &mut world, all[1], 3.0, at(1, hour));
        }
        assert!(writers(&town, &world).is_empty());
        // Slow again on the second.
        drives_to_work(&mut town, &mut world, all[1], 3.0, at(2, 7.0));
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
            drives_to_work(&mut town, &mut world, id, 3.0, at(2, 7.0));
        }
        for (place, &id) in slow.iter().enumerate() {
            drives_to_work(&mut town, &mut world, id, 3.0, at(3 + place as u32, 7.0));
        }
        assert_eq!(MOST_LETTERS, 3);
        assert_eq!(writers(&town, &world), slow[..3]);

        // The first writer has more slow mornings: still one letter.
        for day_wanted in 8..11 {
            drives_to_work(&mut town, &mut world, slow[0], 3.0, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), slow[..3]);
    }

    #[test]
    fn a_new_letter_waits_a_while_after_one_is_written_and_after_one_is_answered() {
        let mut world = World::new(maps::demo_country());
        let mut town = demo(world.graph());
        let slow = apart(&town, world.graph(), 3);
        for &id in &slow {
            drives_to_work(&mut town, &mut world, id, 3.0, at(2, 7.0));
        }
        // Two more slow mornings, half an hour apart: one letter.
        drives_to_work(&mut town, &mut world, slow[0], 3.0, at(3, 7.0));
        drives_to_work(&mut town, &mut world, slow[1], 3.0, at(3, 7.5));
        assert_eq!(writers(&town, &world), [slow[0]]);
        // The second writes the next morning.
        drives_to_work(&mut town, &mut world, slow[1], 3.0, at(4, 7.0));
        assert_eq!(writers(&town, &world), [slow[0], slow[1]]);

        // The first letter is answered. The third person, slow again half
        // an hour later, does not write yet.
        for day_wanted in [5, 6] {
            drives_to_work(&mut town, &mut world, slow[0], 1.0, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [slow[1]]);
        drives_to_work(&mut town, &mut world, slow[2], 3.0, at(6, 7.5));
        assert_eq!(writers(&town, &world), [slow[1]]);
        drives_to_work(&mut town, &mut world, slow[2], 3.0, at(7, 7.5));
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
            drives_to_work(&mut town, &mut world, same, 3.0, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [all[0]]);
        // The third loses their time elsewhere, and writes.
        for day_wanted in [7, 8] {
            drives_to_work(&mut town, &mut world, other, 3.0, at(day_wanted, 7.0));
        }
        assert_eq!(writers(&town, &world), [all[0], other]);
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
        let (way, empty_roads) = way_to_work(&town, world.graph(), rosa);
        assert_eq!(way.edges.len(), 1);
        let seconds = empty_roads + PULLING_OUT_AND_IN;
        assert_eq!(thanks[0].name(), name);
        assert_eq!(
            (thanks[0].work, thanks[0].paid),
            (Model::Workshop, FOR_A_LETTER)
        );
        assert_eq!(thanks[0].home, town.building(home).unwrap().pos);
        assert!((thanks[0].seconds - seconds).abs() < 0.01);
        assert_eq!(
            thanks[0].said(),
            format!("{name}: thank you. My drive to the workshop is back to {seconds:.0} s.")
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
        let work = town.entities.get::<&Person>(rosa).unwrap().work.unwrap();
        assert!(town.remove(world.graph(), work, at(3, 12.0)));
        gone_unpaid(world, town, rosa, before);

        // They take a job somewhere else.
        let (world, mut town, rosa) = town_with_a_letter();
        let old = town.entities.get::<&Person>(rosa).unwrap().work.unwrap();
        let open = town.with_room(Kind::Work);
        let (new, _) = open.iter().find(|&&(work, _)| work != old).unwrap();
        town.quit_job(rosa, at(3, 12.0));
        town.take_job(world.graph(), rosa, *new, at(3, 12.0));
        gone_unpaid(world, town, rosa, before);
    }
}
