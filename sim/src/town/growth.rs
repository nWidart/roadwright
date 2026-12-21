//! Move residents in and out of town and match them with jobs.

use super::{
    BORED, Building, DAY, GROW_EVERY, Growth, HOMES_LOOKED_AT, HOUR, JOBS_HEARD_OF, LEAST_SHARE,
    LOOKS_FOR_WORK_EVERY, MINUTE, MOST_MOVE_IN_A_DAY, MOVE_IN_A_DAY, MOVE_IN_FOR_A_JOB,
    MOVES_OUT_AFTER, Mind, NEW_IN_TOWN, Person, Place, QUICKER_BY, Rate, STAYS_IN_A_JOB, Town, day,
    drive_share, ticks,
};
use crate::catalogue::{Kind, Model};
use crate::dice::Rng;
use crate::graph::Graph;
use crate::route::{Door, way_between};
use crate::world::{DT, World};
use hecs::Entity;
use std::cmp::Reverse;

impl Town {
    /// Lets people act on how they are getting on (see `look_at_people`),
    /// finds jobs for those without, and moves people to town if there is
    /// reason to come: into a home with room, or into a new one put up next
    /// to what stands already. Settling, `settle_to` people move in at once,
    /// and nobody acts.
    pub(super) fn grow(&mut self, world: &World, settle_to: Option<u32>) {
        let (graph, tick) = (world.graph(), world.tick());
        let moods = self.moods(world);
        self.happiness = (!moods.is_empty())
            .then(|| moods.iter().map(|(_, mood)| mood).sum::<f32>() / moods.len() as f32);
        if settle_to.is_none() && !self.deck_enabled {
            self.look_at_people(graph, tick, &moods);
        }

        // Everyone moving into this batch of homes gets a chance to
        // apply before the new jobs fill up.
        if self.deck_enabled {
            let homes = self.with_room(Kind::Residential);
            for (home_id, home) in homes {
                let room = home.places.saturating_sub(home.taken);
                for _ in 0..room {
                    self.move_in(graph, home_id, tick);
                }
            }
            self.hire(graph, tick);
            self.early_crossing(world);
            self.growth = Growth::Growing(Rate {
                for_jobs: 1.0,
                happiness: self.happiness.unwrap_or(NEW_IN_TOWN),
                drives: self.commute(tick).map_or(1.0, drive_share),
            });
            return;
        }

        self.hire(graph, tick);
        let census = self.census();
        let free_jobs = census.jobs.saturating_sub(census.workers);

        if free_jobs == 0 {
            self.growth = Growth::NoJobs;
            return;
        }
        // A home that stands with room, or the site for a new one.
        let site = if self.with_room(Kind::Residential).is_empty() {
            // Bigger homes go up more often as the town grows, up to one
            // in two.
            let medium = self.rng.chance((census.people as f32 / 200.0).min(0.5));
            let model = if medium {
                Model::MediumResidential
            } else {
                Model::SmallResidential
            };
            let Some(site) = self.free_site(graph, model) else {
                self.growth = Growth::NoRoom;
                return;
            };
            Some(site)
        } else {
            None
        };
        // The more jobs are open, the happier the town and the quicker its
        // drives, the faster people come.
        let happiness = self.happiness.unwrap_or(NEW_IN_TOWN);
        let rate = Rate {
            for_jobs: (MOVE_IN_A_DAY + MOVE_IN_FOR_A_JOB * free_jobs as f32)
                .min(MOST_MOVE_IN_A_DAY),
            happiness: 0.5 + happiness,
            drives: self.commute(tick).map_or(1.0, drive_share),
        };
        self.growth = if rate.drives < LEAST_SHARE {
            Growth::SlowCommutes
        } else if happiness < BORED {
            Growth::Bored
        } else {
            Growth::Growing(rate)
        };
        if settle_to.is_none() {
            if !matches!(self.growth, Growth::Growing(_)) {
                return;
            }
            // They come two at a time on average.
            let looks_per_day = DAY / (GROW_EVERY as f32 * DT);
            if !self.rng.chance(rate.per_day() / 2.0 / looks_per_day) {
                return;
            }
        }
        let home = match site {
            None => self.nearest_work(graph),
            Some(site) => {
                self.homes_grown += 1;
                self.last_grown = site.pos;
                self.put_up(graph, site)
            }
        };
        let room = self
            .building(home)
            .map_or(0, |home| home.places - home.taken);
        let wanted = settle_to.map_or(u32::MAX, |people| people - census.people);
        let household = (1 + self.rng.below(3)).min(room).min(free_jobs).min(wanted);
        for _ in 0..household {
            self.move_in(graph, home, tick);
        }
        self.hire(graph, tick);
    }

    /// How happy each person is now, in a fixed order.
    pub(super) fn moods(&self, world: &World) -> Vec<(Entity, f32)> {
        let mut people = self.entities.query::<(Entity, &Person)>();
        let mut moods: Vec<(Entity, f32)> = (people.iter())
            .map(|(id, person)| (id, self.mood(person, world)))
            .collect();
        moods.sort_by_key(|&(id, _)| id);
        moods
    }

    /// The buildings of a kind with room for more people, to live or to
    /// work in, in the order built.
    fn with_room(&self, kind: Kind) -> Vec<(Entity, Building)> {
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let mut found: Vec<(Entity, Building)> = (buildings.iter())
            .filter(|(_, building)| building.kind == kind && building.taken < building.places)
            .map(|(id, building)| (id, *building))
            .collect();
        found.sort_by_key(|&(id, _)| id);
        found
    }

    /// All workplaces (offices, commercial, production) with open jobs, in
    /// the order built.
    pub(super) fn with_room_jobs(&self) -> Vec<(Entity, Building)> {
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let mut found: Vec<(Entity, Building)> = (buildings.iter())
            .filter(|(_, building)| building.model.has_jobs() && building.taken < building.places)
            .map(|(id, building)| (id, *building))
            .collect();
        found.sort_by_key(|&(id, _)| id);
        found
    }

    /// The home with room nearest work for a newcomer.
    fn nearest_work(&self, graph: &Graph) -> Entity {
        let homes = self.with_room(Kind::Residential);
        let open = self.with_room_jobs();
        let nearest_job = |home: &Building| {
            (open.iter())
                .map(|(_, work)| (work.door, work.pos.distance(home.pos)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let mut near: Vec<(Entity, Door, Door, f32)> = (homes.iter())
            .filter_map(|(id, home)| {
                nearest_job(home).map(|(work, apart)| (*id, home.door, work, apart))
            })
            .collect();
        near.sort_by(|a, b| a.3.total_cmp(&b.3));
        near.truncate(HOMES_LOOKED_AT);
        let empty_roads = |edge| graph.free_flow_time(edge);
        (near.into_iter())
            .map(|(id, home, work, apart)| {
                let time = way_between(graph, home, work, empty_roads).map(|(_, time)| time);
                (id, (time.unwrap_or(f32::INFINITY), apart))
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).expect("no NaN"))
            .map_or(homes[0].0, |(id, _)| id)
    }

    /// Adds a person to a home.
    pub(super) fn move_in(&mut self, graph: &Graph, home: Entity, tick: u64) {
        let person = self.entities.spawn((Person {
            name: self.people_ever + self.rng.below(7),
            home,
            work: None,
            shift: 0.0,
            place: Place::At(home),
            wake_at: 0,
            held: None,
            mind: Mind::default(),
            last: None,
            fun: NEW_IN_TOWN,
            fun_at: tick,
            commute: 1.0,
            to_work: None,
            drove_across_blocks: false,
            bored_since: None,
            hired_at: tick,
            bound_for: None,
            marks: [None; 2],
        },));
        self.people_ever += 7;
        self.entities
            .query_one_mut::<&mut Building>(home)
            .expect("home stands")
            .taken += 1;
        self.most_people = self.most_people.max(self.census().people);
        self.arrive_at(graph, person, home, tick);
    }

    /// Match walkable pairs first, then those with a road connection.
    /// Give each workplace a first worker before filling other vacancies.
    fn hire_locally(
        &mut self,
        graph: &Graph,
        tick: u64,
        jobless: &[Entity],
        open: &mut [(Entity, Building)],
    ) {
        let mut pairs = Vec::new();
        for &id in jobless {
            let person = self.entities.get::<&Person>(id).unwrap();
            let home = self.building(person.home).unwrap();
            for (i, &(work, building)) in open.iter().enumerate() {
                let walk = self.walk_time(graph, person.home, work);
                let distance = home.pos.distance_squared(building.pos);
                pairs.push((walk.is_none(), distance.to_bits(), id, i));
            }
        }
        pairs.sort_unstable();
        for first in [true, false] {
            for &(drive, _, id, i) in &pairs {
                let (work, building) = &mut open[i];
                if building.taken == building.places || (first && building.taken > 0) {
                    continue;
                }
                let person = self.entities.get::<&Person>(id).unwrap();
                if person.work.is_some() {
                    continue;
                }
                let home = self.building(person.home).unwrap();
                if drive
                    && person
                        .mind
                        .drive_time(graph, home.door, building.door, tick)
                        .is_none()
                {
                    continue;
                }
                drop(person);
                self.take_job(graph, id, *work, tick);
                building.taken += 1;
            }
        }
    }

    /// Fill open jobs, using the usual offers for anyone still looking.
    pub(super) fn hire(&mut self, graph: &Graph, tick: u64) {
        let mut jobless: Vec<Entity> = self
            .entities
            .query::<(Entity, &Person)>()
            .iter()
            // Hiring a shopper at their destination would turn a visit into a shift.
            .filter(|(_, person)| {
                person.work.is_none() && (!self.generated_play() || person.at_home())
            })
            .map(|(id, _)| id)
            .collect();
        if !jobless.is_empty() {
            let mut open = self.with_room_jobs();
            if self.deck_enabled {
                self.hire_locally(graph, tick, &jobless, &mut open);
                // A disconnected district can still receive a job offer.
                // Its residents will ask for the missing road.
                jobless.retain(|&id| self.entities.get::<&Person>(id).unwrap().work.is_none());
                open.retain(|(_, b)| b.taken < b.places);
            }
            jobless.sort();
            for id in jobless {
                if open.is_empty() {
                    break;
                }
                let pick = self.quickest_job(graph, id, &open, tick).map(|(p, _)| p);
                let Some(pick) = pick else {
                    continue;
                };
                let work = open[pick].0;
                open[pick].1.taken += 1;
                if open[pick].1.taken == open[pick].1.places {
                    open.swap_remove(pick);
                }
                self.take_job(graph, id, work, tick);
            }
        }

        // If every resident already had a job when a new workplace was placed
        // in progression mode, let one worker from a multi-staffed workplace
        // transfer to each newly opened reachable workplace.
        if self.deck_enabled {
            let unstaffed: Vec<(Entity, Building)> = self
                .with_room_jobs()
                .into_iter()
                .filter(|(_, b)| b.taken == 0)
                .collect();
            for (new_work, new_bldg) in unstaffed {
                let donor = self
                    .entities
                    .query::<(Entity, &Person)>()
                    .iter()
                    .filter_map(|(pid, p)| {
                        let old_work = p.work?;
                        let old_bldg = self.building(old_work)?;
                        if old_bldg.taken < 2 {
                            return None;
                        }
                        let home = self.building(p.home)?;
                        let drive = p.mind.drive_time(graph, home.door, new_bldg.door, tick)?;
                        Some((pid, old_bldg.taken, drive))
                    })
                    .min_by(|a, b| {
                        b.1.cmp(&a.1)
                            .then_with(|| a.2.total_cmp(&b.2))
                            .then_with(|| a.0.cmp(&b.0))
                    });
                if let Some((pid, _, _)) = donor {
                    self.quit_job(pid, tick);
                    self.take_job(graph, pid, new_work, tick);
                }
            }
        }
    }

    /// Of a few of the places of work `open` that someone hears of, the one
    /// with the quickest drive from their home as they know the roads: a
    /// road they have never driven looks slower than it is, and one they
    /// remember as jammed looks jammed. The nearest as the crow flies if
    /// there is no way to any. Gives its place in `open` and the drive, s,
    /// if there is a way. `None` if their home is gone or none is open.
    fn quickest_job(
        &mut self,
        graph: &Graph,
        id: Entity,
        open: &[(Entity, Building)],
        tick: u64,
    ) -> Option<(usize, Option<f32>)> {
        if open.is_empty() {
            return None;
        }
        let mut heard_of: Vec<usize> = (0..JOBS_HEARD_OF)
            .map(|_| self.rng.below(open.len() as u32) as usize)
            .collect();
        heard_of.sort();
        heard_of.dedup();
        let person = self.entities.get::<&Person>(id).ok()?;
        let home = self.building(person.home)?;
        let drive = |index: usize| {
            let work = &open[index].1;
            let time = person.mind.drive_time(graph, home.door, work.door, tick);
            (index, time, work.pos.distance(home.pos))
        };
        let by_time = |time: Option<f32>| time.unwrap_or(f32::INFINITY);
        (heard_of.into_iter())
            .map(drive)
            .min_by(|a, b| {
                (by_time(a.1), a.2)
                    .partial_cmp(&(by_time(b.1), b.2))
                    .expect("no NaN")
            })
            .map(|(index, time, _)| (index, time))
    }

    /// Gives someone a job at `work`, with the hours of the place.
    pub(super) fn take_job(&mut self, graph: &Graph, id: Entity, work: Entity, tick: u64) {
        let workplace = self
            .entities
            .query_one_mut::<&mut Building>(work)
            .expect("workplace stands");
        workplace.taken += 1;
        let quarters = |hour: f32, spread: u32, rng: &mut Rng| {
            hour * HOUR + rng.below(spread) as f32 * 15.0 * MINUTE
        };
        let shift = match workplace.model {
            // Heavy industry and factories clock in early together.
            Model::SteelMill | Model::CopperFactory | Model::FoodFactory => {
                quarters(6.0, 3, &mut self.rng)
            }
            // Offices have a classic morning commuter peak.
            Model::SmallOffice | Model::MediumOffice | Model::LargeOffice => {
                quarters(7.5, 9, &mut self.rng)
            }
            // Extractors & commercial run spread shifts across the day.
            _ => match self.rng.below(10) {
                0..=6 => quarters(6.5, 13, &mut self.rng),
                7..=8 => quarters(13.0, 9, &mut self.rng),
                _ => quarters(21.0, 9, &mut self.rng),
            },
        };
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        debug_assert!(person.work.is_none(), "quit the old job first");
        person.work = Some(work);
        person.shift = shift;
        person.hired_at = tick;
        // Someone sitting at home now has a shift to get up for.
        if person.at_home() {
            let home = person.home;
            self.arrive_at(graph, id, home, tick);
        }
    }

    /// Sees how people are getting on, and lets them act on it: someone
    /// bored for `MOVES_OUT_AFTER` moves out, and someone whose drive to
    /// work is bad now and then takes a job with a quicker drive. Both wait
    /// until they are at home with nothing keeping them.
    /// `moods` is how happy each is now.
    pub(super) fn look_at_people(&mut self, graph: &Graph, tick: u64, moods: &[(Entity, f32)]) {
        let a_day_ago = tick.saturating_sub(ticks(DAY));
        self.moved_out.retain(|&at| at > a_day_ago);
        self.changed_job.retain(|&at| at > a_day_ago);

        let (mut leaving, mut looking) = (Vec::new(), Vec::new());
        for &(id, mood) in moods {
            let person = (self.entities)
                .query_one_mut::<&mut Person>(id)
                .expect("person exists");
            person.bored_since = (mood < BORED).then(|| person.bored_since.unwrap_or(tick));
            if !person.at_home() {
                continue;
            }
            let bored_for = person.bored_since.map_or(0, |since| tick - since);
            if bored_for >= ticks(MOVES_OUT_AFTER) {
                leaving.push(id);
            } else if person.drives_badly() && tick - person.hired_at >= ticks(STAYS_IN_A_JOB) {
                looking.push(id);
            }
        }
        for id in leaving {
            self.leave_town(id, tick);
            self.moved_out.push(tick);
        }
        // Each looks now and then, so that a change of job is rare.
        let chance = GROW_EVERY as f32 * DT / LOOKS_FOR_WORK_EVERY;
        for id in looking {
            if self.rng.chance(chance) && self.change_job(graph, id, tick) {
                #[cfg(feature = "replay")]
                {
                    self.replay.job_changes += 1;
                }
                self.changed_job.push(tick);
            }
        }
    }

    /// Takes a job with a quicker drive from home, if someone hears of one
    /// that looks quicker by `QUICKER_BY` than the drive to their work.
    /// Returns whether they changed.
    fn change_job(&mut self, graph: &Graph, id: Entity, tick: u64) -> bool {
        let Some(old) = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .work
        else {
            return false;
        };
        let open: Vec<(Entity, Building)> = (self.with_room_jobs().into_iter())
            .filter(|&(work, _)| work != old)
            .collect();
        let Some((pick, Some(drive))) = self.quickest_job(graph, id, &open, tick) else {
            return false;
        };
        // Like is weighed with like: the guess at the drive to the job they
        // have, not how it went, since a guess leaves out the wait.
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let now = self.guessed_drive(graph, &person.mind, person.home, old, tick);
        drop(person);
        if drive >= (1.0 - QUICKER_BY) * now.unwrap_or(f32::INFINITY) {
            return false;
        }
        self.quit_job(id, tick);
        self.take_job(graph, id, open[pick].0, tick);
        true
    }

    /// Takes someone out of their job: the place is free for another, and
    /// the trips to it are forgotten, so that its way is not kept as the
    /// usual one and the drive to it no longer weighs on them. How a
    /// shift that started before step `tick` went is kept: see `job_ends`.
    /// A letter they wrote about the drive to it goes.
    pub(super) fn quit_job(&mut self, id: Entity, tick: u64) {
        self.bus_starts.remove(&id);
        self.bus_returns.remove(&id);
        self.drop_letter(id);
        let person = (self.entities)
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        person.job_ends(tick);
        let Some(work) = person.work.take() else {
            return;
        };
        self.commutes.remove(&(id, work));
        self.before_edit.remove(&(id, work));
        self.feedback.forget(id, false);
        person.mind.forget_trips(person.home, work);
        // The next drive to work is yet to be measured.
        person.commute = 1.0;
        person.to_work = None;
        person.drove_across_blocks = false;
        if let Ok(work) = self.entities.query_one_mut::<&mut Building>(work) {
            work.taken -= 1;
        }
    }

    /// Takes someone out of town: their job and their place at home are
    /// free for others, and their plans go with them. A car they were
    /// driving drives on to the end of its trip with nobody to arrive.
    /// How their shifts went is kept for the day's pay. A letter they
    /// wrote goes with them.
    pub(super) fn leave_town(&mut self, id: Entity, tick: u64) {
        self.bus_starts.remove(&id);
        self.bus_returns.remove(&id);
        self.drop_letter(id);
        let Ok(mut person) = self.entities.remove_one::<Person>(id) else {
            return;
        };
        person.job_ends(tick);
        if let Some(work) = person.work {
            self.commutes.remove(&(id, work));
            self.before_edit.remove(&(id, work));
            self.feedback.forget(id, false);
        }
        if let Some(mark) = person.mark_on(day(tick)) {
            self.left.0 += 1;
            self.left.1 += u32::from(mark.on_time);
        }
        if let Place::Driving(drive) = &person.place {
            self.driving.remove(&drive.vehicle);
        }
        for building in [Some(person.home), person.work].into_iter().flatten() {
            if let Ok(building) = self.entities.query_one_mut::<&mut Building>(building) {
                building.taken -= 1;
            }
        }
        self.entities.despawn(id).expect("person exists");
        self.agenda.retain(|&Reverse((_, who))| who != id);
    }
}
