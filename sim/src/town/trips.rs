//! Decide when to go out, choose a destination and record the trip.

use super::letters::ToWork;
use super::{
    BORED, Building, DAY, Drive, EARLY, GOES_OUT_BORED_FOR, HOUR, Held, LEAVING_OVER, LOOK_AGAIN,
    MINUTE, MOST_SLOWNESS, Mind, Person, Place, TRY_AGAIN, Town, WANTS_OUT, WORKDAY, clock,
    longest_hold_up, next_time, outing, ticks,
};
use crate::catalogue::{Kind, Model};
use crate::graph::Graph;
use crate::vehicle::VehicleClass;
use crate::world::plan::Plan;
use crate::world::{Arrival, DT, World};
use glam::Vec2;
use hecs::Entity;
use std::cmp::Reverse;

impl Town {
    /// A person's time to decide has come.
    pub(super) fn wake(&mut self, world: &mut World, id: Entity, at: u64, plan: &mut Plan) {
        let Ok(person) = self.entities.get::<&Person>(id) else {
            return; // They have left town.
        };
        if let Place::Walking { from, to, started } = person.place {
            if person.wake_at == at {
                drop(person);
                self.finish_walk(world, id, from, to, started);
            }
            return;
        }
        if let Place::Bus(ride) = person.place {
            if person.wake_at != at || ride.bus.is_some() {
                return;
            }
            drop(person);
            self.bus_wake(world, id, ride, plan);
            return;
        }
        let Place::At(here) = person.place else {
            return;
        };
        if person.wake_at != at {
            return; // They have made other plans since.
        }
        let (home, work, held) = (person.home, person.work, person.held);
        // A withdrawn line leaves a held trip at the original door.
        let can_walk =
            held.is_none_or(|(to, _)| self.generated_play() && !person.commutes((here, to)));
        let tick = world.tick();
        let wants_out = self.mood_out(&person, world, person.fun_left(tick)) < WANTS_OUT;
        drop(person);

        let Some(Building { kind, .. }) = self.building(here) else {
            // Where they were has been pulled down: they are home.
            self.arrive_at(world.graph(), id, home, tick);
            return;
        };
        let at_work = work == Some(here);
        let to = match (held, kind) {
            (Some((to, _)), _) => Some(to),
            (None, _)
                if !self.generated_play()
                    && !wants_out
                    && self.bus_returns.get(&id) == Some(&here) =>
            {
                Some(home)
            }
            (None, Kind::Residential) => {
                work.or_else(|| self.outing_destination(world, id, here, wants_out))
            }
            (None, Kind::Commercial) if !at_work => Some(home),
            (None, Kind::Office | Kind::Production | Kind::Commercial) => {
                let out = self.outing_destination(world, id, here, wants_out);
                let goes = |&out: &Entity| {
                    self.has_time_to_go_out(world, id, here, out)
                        || self.must_go_out(world, id, out)
                };
                Some(out.filter(goes).unwrap_or(home))
            }
        };
        match to.filter(|&to| to != here && self.entities.contains(to)) {
            Some(to) if held.is_none() && self.try_bus(world, id, here, to) => (),
            Some(to) if can_walk && self.try_walk(world, id, here, to) => (),
            Some(to) => self.set_off(world, id, here, to, plan),
            // Nowhere to go: stay in for today.
            None => self.arrive_at(world.graph(), id, here, tick),
        }
    }

    /// Whether someone goes out to `out` after work whether they have the
    /// time or not, and may miss the next shift for it: they have been
    /// bored for `GOES_OUT_BORED_FOR`, as `look_at_people` reckons it,
    /// and the fun to be had there would end it. So nobody moves out
    /// bored for want of the time to go out, and nobody is late for work
    /// over an outing that can wait. Someone kept happy by a park or a
    /// garden is not sent out, and nor is someone whom the noise or the
    /// drive to work would leave bored all the same.
    pub(super) fn must_go_out(&self, world: &World, id: Entity, out: Entity) -> bool {
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let (Some(since), Some(out)) = (person.bored_since, self.building(out)) else {
            return false;
        };
        let (fun, ..) = outing(out.model);
        world.tick() - since >= ticks(GOES_OUT_BORED_FOR)
            && self.mood_with(&person, world, fun) >= BORED
    }

    /// Leave enough time for a visit, the trip home and the next shift.
    /// When planning around a timetable, allow for the longest stay so
    /// the last bus does not leave while the resident is still shopping.
    fn has_time_to_go_out(&self, world: &World, id: Entity, here: Entity, out: Entity) -> bool {
        let (graph, tick) = (world.graph(), world.tick());
        let person = self.entities.get::<&Person>(id).expect("person exists");
        let (Some(work), Some(place)) = (person.work, self.building(out)) else {
            return true;
        };
        let guess = |from, to| self.guess_with_room(graph, &person.mind, from, to, tick);
        let (_, shortest, longest) = outing(place.model);
        let outing = if self.generated_play() && !self.lines.is_empty() {
            let Some(travel) = self.outing_travel(world, &person, here, out, longest) else {
                return false;
            };
            travel + longest
        } else {
            guess(here, out) + shortest + guess(out, person.home)
        };
        let back_at_work = outing + self.allows(graph, &person, work, tick) + EARLY;
        back_at_work <= (person.shift - clock(tick)).rem_euclid(DAY)
    }

    /// Somewhere to have fun for someone who wants to go out: of a few
    /// places with room that they hear of, the nearest to home.
    pub(super) fn somewhere_out(
        &mut self,
        graph: &Graph,
        home: Entity,
        here: Entity,
        wants_out: bool,
    ) -> Option<Entity> {
        if !wants_out {
            return None;
        }
        let home_pos = self.building(home)?.pos;
        let has_room = self.shops_with_room();
        let mut places: Vec<(Entity, Vec2)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .filter(|(id, building)| {
                // Choosing their own shop would start another shift.
                *id != here && building.kind == Kind::Commercial && has_room(*id, building.model)
            })
            .map(|(id, building)| (id, building.pos))
            .collect();
        if places.is_empty() {
            return None;
        }
        // A shop within walking distance should not become harder to
        // find each time a new district opens across town.
        if self.deck_enabled {
            places.sort_by(|(a, x), (b, y)| {
                x.distance_squared(home_pos)
                    .total_cmp(&y.distance_squared(home_pos))
                    .then(a.cmp(b))
            });
            // Prefer a shop they can walk to and walk home from.
            if let Some(&(id, _)) = places.iter().find(|&&(id, _)| {
                self.walk_time(graph, home, id).is_some()
                    && (here == home || self.walk_time(graph, here, id).is_some())
            }) {
                return Some(id);
            }
            places.truncate(3);
        } else {
            places.sort_by_key(|&(id, _)| id);
        }
        let heard_of = (0..3).map(|_| places[self.rng.below(places.len() as u32) as usize]);
        heard_of
            .min_by(|a, b| a.1.distance(home_pos).total_cmp(&b.1.distance(home_pos)))
            .map(|(id, _)| id)
    }

    /// Puts a person on the road from one building to another, or has them
    /// try again shortly if they cannot go.
    pub(super) fn set_off(
        &mut self,
        world: &mut World,
        id: Entity,
        from: Entity,
        to: Entity,
        plan: &mut Plan,
    ) {
        self.bus_returns.remove(&id);
        let generated = self.generated_play();
        let (origin, destination) = self
            .building(from)
            .zip(self.building(to))
            .expect("both stand");
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        let tick = world.tick();
        // Held at the drive, they have set off for this shift already.
        if person.work == Some(to) && person.held.is_none() {
            person.set_out(tick);
        }
        // A driver who is still looking for a gap has been waiting since
        // they first looked.
        let since = match person.held {
            Some((_, Held::NoGap { since })) => since,
            _ => tick,
        };
        let waited = (tick - since) as f32 * DT;
        let chosen = plan.choose(id, || {
            person.mind.choose_live(
                world.graph(),
                (origin.door, destination.door),
                &mut self.routing,
                (from, to),
                tick,
                |edge| world.routing_delay(edge),
            )
        });
        let started = chosen.ok_or(Held::NoWay).and_then(|(way, thinking)| {
            match world.spawn_between(
                way.clone(),
                waited,
                VehicleClass::Car,
                origin.into(),
                destination.into(),
            ) {
                Ok(vehicle) => Ok((way, thinking, vehicle)),
                Err(_) => Err(Held::NoGap { since }),
            }
        });
        match started {
            Ok((way, thinking, vehicle)) => {
                person.mind.habits.insert((from, to), way.edges);
                person.held = None;
                person.place = Place::Driving(Drive {
                    vehicle,
                    from,
                    to,
                    thinking,
                    waited,
                });
                self.driving.insert(vehicle, id);
            }
            // An optional outing may lose its only route after departure.
            // End it safely without granting a visit or a work arrival.
            Err(Held::NoWay) if generated && !person.commutes((from, to)) => {
                let home = person.home;
                self.arrive_at(world.graph(), id, home, tick);
            }
            Err(held) => {
                let wait = match held {
                    Held::NoGap { .. } => LOOK_AGAIN,
                    Held::NoWay => TRY_AGAIN,
                };
                let repeated = matches!(held, Held::NoWay)
                    && matches!(person.held, Some((dest, Held::NoWay)) if dest == to)
                    && person.commutes((from, to));
                let to_work = person.work == Some(to);
                person.held = Some((to, held));
                person.wake_at = tick + ticks(wait);
                self.agenda.push(Reverse((person.wake_at, id)));
                if repeated {
                    self.still_no_way(id, to_work, tick);
                }
            }
        }
    }

    /// A vehicle has reached the end of its trip.
    pub(super) fn arrived(&mut self, graph: &Graph, tick: u64, arrival: &Arrival) {
        let generated = self.generated_play();
        let opening_mission = self.deck_enabled && self.level == 1 && self.scenario.is_none();
        let Some(id) = self.driving.remove(&arrival.vehicle) else {
            return;
        };
        let Ok(person) = self.entities.query_one_mut::<&mut Person>(id) else {
            return; // They left town on the way.
        };
        let Place::Driving(drive) = &person.place else {
            return;
        };
        let (trip, thinking) = ((drive.from, drive.to), drive.thinking);
        // The wait at the drive counts: a side street that nobody can pull
        // out of is slow, however fast the drive is once on the road.
        let waited = drive.waited;
        let took = waited + arrival.travel_time;
        // A drive to work that set off once its shift had started is not
        // the drive of the hour that they plan for: it leaves what they
        // allow for the way as it was.
        let late = person.work == Some(trip.1) && person.set_off_late(tick, took);
        let allowed = person.mind.took.get(&trip).copied().filter(|_| late);
        person.mind.learn(graph, trip, arrival, tick);
        if let Some(allowed) = allowed {
            person.mind.took.insert(trip, allowed);
        }
        person.last = Some(thinking);
        // Only a drive that got there makes a shift on time: someone
        // whose car went with its road is put at work, but did not drive
        // there.
        if person.work == Some(trip.1) && (!generated || person.home != trip.0) {
            person.clock_in(tick);
        }
        // Only drives between home and work count: those are what people
        // move to a town for.
        // The drive to work is the one that people write letters about.
        let to_work = person.work == Some(trip.1) && person.home == trip.0;
        if to_work && opening_mission && !person.drove_across_blocks {
            // Record the sections driven at arrival. Road edits can rewrite a
            // remembered route, even while the clock is paused.
            person.drove_across_blocks = arrival.legs.windows(2).any(|pair| {
                let from = graph.edge(pair[0].edge);
                let to = graph.edge(pair[1].edge);
                from.segment != to.segment
                    && from.to == to.from
                    && pair.iter().all(|leg| leg.share > 0.0)
            });
        }
        let before = person.to_work;
        let missed = generated && self.bus_starts.contains_key(&id);
        if generated {
            self.record_commute(
                id,
                trip,
                tick,
                super::commute::Mode::Drive,
                took,
                thinking.empty_roads,
            );
            if to_work {
                let used = arrival
                    .legs
                    .iter()
                    .any(|leg| self.feedback.includes(graph.edge(leg.edge).segment));
                #[cfg(feature = "replay")]
                if let Some(drives) = &mut self.replay.drives {
                    drives.push((id.id(), trip.0.id(), trip.1.id(), used));
                }
                self.feedback.finish(
                    (id, trip.0, trip.1),
                    self.commutes[&(id, trip.1)],
                    tick,
                    used,
                );
            }
        } else {
            if to_work {
                person.to_work = Some(took / thinking.empty_roads);
                self.commutes.insert((id, trip.1), took);
            }
            if person.commutes(trip) {
                person.commute = took / thinking.empty_roads;
                self.count_drive(took, thinking.empty_roads);
            }
        }
        if to_work && !missed {
            let drove = ToWork {
                took,
                alone: thinking.empty_roads,
                before,
                at_the_drive: waited > longest_hold_up(graph, arrival),
                late,
            };
            self.drove_to_work(graph, id, drove, tick);
        }
        self.finish_trip(graph, id, trip, tick);
    }

    /// The person reached the door, by car or after walking from the bus.
    pub(super) fn finish_trip(
        &mut self,
        graph: &Graph,
        id: Entity,
        trip: (Entity, Entity),
        tick: u64,
    ) {
        #[cfg(feature = "replay")]
        {
            self.replay.journeys += 1;
            if self
                .entities
                .get::<&Person>(id)
                .is_ok_and(|p| p.work == Some(trip.1))
            {
                self.replay.work_arrivals += 1;
                self.replay.first_work.get_or_insert(tick);
            }
        }
        self.record_work_arrival(id, trip, tick);
        if !self.generated_play()
            || self
                .entities
                .get::<&Person>(id)
                .is_ok_and(|p| p.commutes(trip))
        {
            self.trip_ended(id, tick, true);
        }
        // Mark both origin and destination as having completed a live trip.
        for bldg_id in [trip.0, trip.1] {
            if let Ok(bldg) = self.entities.query_one_mut::<&mut Building>(bldg_id) {
                bldg.has_trip = true;
            }
        }
        self.settle_at(graph, id, trip.1, tick, true);
    }

    /// Adds a finished drive to the town's measure of its commutes, from the
    /// time it took and the time it would have taken a driver alone on the
    /// roads, s: the time it took, and how many times as long as alone that
    /// was, at most `MOST_SLOWNESS`.
    pub(super) fn count_drive(&mut self, took: f32, alone: f32) {
        self.driven += took;
        self.slowness += (took / alone).min(MOST_SLOWNESS);
        self.drives += 1.0;
    }

    /// Puts a person in a building and settles when they next do something.
    /// If the building is gone they are at home instead.
    pub(super) fn arrive_at(&mut self, graph: &Graph, id: Entity, building: Entity, tick: u64) {
        self.settle_at(graph, id, building, tick, false);
    }

    fn settle_at(
        &mut self,
        graph: &Graph,
        id: Entity,
        building: Entity,
        tick: u64,
        completed: bool,
    ) {
        self.bus_starts.remove(&id);
        let home = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .home;
        let (building, kind, model) = match self.building(building) {
            Some(found) => (building, found.kind, found.model),
            None => (home, Kind::Residential, Model::SmallResidential),
        };
        let is_work = self
            .entities
            .get::<&Person>(id)
            .expect("person exists")
            .work
            == Some(building);
        // A cancelled drive may leave someone at work without completing
        // their commute. They cannot contribute to this shift.
        let generated = self.generated_play();
        let cancelled = !completed && is_work && generated;
        let is_shopping = kind == Kind::Commercial && !is_work;
        // Shoppers enjoy commercial visits while there is room.
        // Returning to the shop after an interrupted walk is not a second admission.
        let room = is_shopping
            && (completed || !generated)
            && self.inside_shop(building).has_room(model, generated);
        if room {
            #[cfg(feature = "replay")]
            {
                self.replay.shoppers += 1;
            }
            let bus = matches!(self.entities.get::<&Person>(id).unwrap().place, Place::Bus(r) if r.shopping);
            self.record_visit(home, building, tick, bus);
        }
        let fun = room.then(|| outing(model));
        // How late they are for the shift they came for, and at home, when
        // they set off for the next one and when it starts.
        let (late, shift) = {
            let person = self.entities.get::<&Person>(id).expect("person exists");
            let work = person.work.filter(|_| kind == Kind::Residential);
            let allows = |work| self.allows(graph, &person, work, tick);
            let shift = work.map(|work| person.next_shift(tick, allows(work)));
            (person.late_by(tick), shift)
        };
        let wake_at = match kind {
            Kind::Commercial if is_shopping => match fun {
                Some((_, shortest, longest)) => tick + ticks(self.rng.between(shortest, longest)),
                None => tick + ticks(2.0 * MINUTE),
            },
            Kind::Office | Kind::Production | Kind::Commercial => {
                let leaving = self.rng.between(0.0, LEAVING_OVER);
                tick + ticks((WORKDAY - late).max(HOUR) + leaving)
            }
            Kind::Residential => match shift {
                Some((sets_off, _)) => sets_off,
                None => next_time(tick, self.rng.between(13.0 * HOUR, 17.0 * HOUR)),
            },
        };
        let person = self
            .entities
            .query_one_mut::<&mut Person>(id)
            .expect("person exists");
        person.place = Place::At(building);
        person.held = None;
        person.wake_at = wake_at;
        if cancelled {
            person.bound_for = None;
        }
        if let Some((_, starts)) = shift {
            person.bound_for = Some(starts);
        }
        if let Some((fun, ..)) = fun {
            person.fun = fun.max(person.fun_left(tick));
            person.fun_at = tick;
        }
        self.agenda.push(Reverse((wake_at, id)));
    }

    /// How long a person allows for the drive to work: what it took them
    /// lately, or a guess if they have never been.
    pub(super) fn allows(&self, graph: &Graph, person: &Person, work: Entity, tick: u64) -> f32 {
        if let Some(time) = self.walk_time(graph, person.home, work) {
            return time;
        }
        match person.mind.took.get(&(person.home, work)) {
            Some(&took) => took,
            None => self.guess_with_room(graph, &person.mind, person.home, work, tick),
        }
    }

    /// How long someone with `mind` allows at step `tick` for a drive that
    /// they do not go by the time of: a guess from the roads as they
    /// remember them now, with room to pull out and in. What they
    /// remember of a jam fades, and a road that is new to them is a road
    /// they do not know, so the guess keeps up with the roads. An hour if
    /// there is no way.
    pub(super) fn guess_with_room(
        &self,
        graph: &Graph,
        mind: &Mind,
        from: Entity,
        to: Entity,
        tick: u64,
    ) -> f32 {
        if let Some(time) = self.walk_time(graph, from, to) {
            return time;
        }
        self.guessed_drive(graph, mind, from, to, tick)
            .map_or(HOUR, |time| time * 1.2 + 5.0)
    }

    /// How long the drive from one building to another would take, as
    /// someone with `mind` sees the roads at step `tick`, s: a guess that
    /// leaves out pulling out and in and the wait at the drive. `None` if
    /// either is gone or there is no way.
    pub(super) fn guessed_drive(
        &self,
        graph: &Graph,
        mind: &Mind,
        from: Entity,
        to: Entity,
        tick: u64,
    ) -> Option<f32> {
        let (from, to) = self.building(from).zip(self.building(to))?;
        mind.drive_time(graph, from.door, to.door, tick)
    }
}
