//! The town in a save: its buildings, its people with what each remembers
//! of the roads, and how it has been doing.
//!
//! Left out: what was built and pulled down by hand, which can be undone
//! until a load.

use super::*;
use crate::save::{LoadError, Reader, Saved, check_handles, saved, saved_as_choice};

saved_as_choice!(Model: Model::ALL);
saved_as_choice!(Kind: [Kind::Homes, Kind::Work, Kind::Leisure]);
saved!(Door { segment, along });
saved!(Building {
    model,
    kind,
    pos,
    facing,
    door,
    places,
    taken,
    by_a_park,
    noisy_work,
    empty_for
});
saved!(Thinking {
    choice,
    expected,
    empty_roads,
    known,
    roads
});
saved!(Drive {
    vehicle,
    from,
    to,
    thinking,
    waited
});
saved!(Delay { seconds, learnt });
saved!(Mind {
    delays,
    habits,
    took
});
saved!(Person {
    name,
    home,
    work,
    shift,
    place,
    wake_at,
    held,
    mind,
    last,
    fun,
    fun_at,
    commute,
    bored_since,
    hired_at
});
saved!(Rate {
    for_jobs,
    happiness,
    drives
});

impl Saved for Choice {
    fn write(&self, out: &mut Vec<u8>) {
        match *self {
            Choice::New => 0u8.write(out),
            Choice::Usual => 1u8.write(out),
            Choice::UsualAnyway(saving) => (2u8, saving).write(out),
            Choice::Changed(saving) => (3u8, saving).write(out),
            Choice::Rerouted => 4u8.write(out),
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(match u8::read(from)? {
            0 => Choice::New,
            1 => Choice::Usual,
            2 => Choice::UsualAnyway(Saved::read(from)?),
            3 => Choice::Changed(Saved::read(from)?),
            4 => Choice::Rerouted,
            _ => return Err(LoadError::Damaged),
        })
    }
}

impl Saved for Place {
    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Place::At(building) => (0u8, *building).write(out),
            Place::Driving(drive) => {
                1u8.write(out);
                drive.write(out);
            }
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(match u8::read(from)? {
            0 => Place::At(Saved::read(from)?),
            1 => Place::Driving(Saved::read(from)?),
            _ => return Err(LoadError::Damaged),
        })
    }
}

impl Saved for Held {
    fn write(&self, out: &mut Vec<u8>) {
        match *self {
            Held::NoGap { since } => (0u8, since).write(out),
            Held::NoWay => 1u8.write(out),
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(match u8::read(from)? {
            0 => Held::NoGap {
                since: Saved::read(from)?,
            },
            1 => Held::NoWay,
            _ => return Err(LoadError::Damaged),
        })
    }
}

impl Saved for Growth {
    fn write(&self, out: &mut Vec<u8>) {
        match *self {
            Growth::Growing(rate) => (0u8, rate).write(out),
            Growth::NoJobs => 1u8.write(out),
            Growth::NoRoom => 2u8.write(out),
            Growth::SlowCommutes => 3u8.write(out),
            Growth::Bored => 4u8.write(out),
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(match u8::read(from)? {
            0 => Growth::Growing(Saved::read(from)?),
            1 => Growth::NoJobs,
            2 => Growth::NoRoom,
            3 => Growth::SlowCommutes,
            4 => Growth::Bored,
            _ => return Err(LoadError::Damaged),
        })
    }
}

impl Saved for Town {
    fn write(&self, out: &mut Vec<u8>) {
        // The handles that are free, in the order they are given out, then
        // the buildings and the people in the order the town holds them.
        self.entities.freelist().collect::<Vec<_>>().write(out);
        let mut buildings = self.entities.query::<(Entity, &Building, &Heard)>();
        buildings.iter().len().write(out);
        for (id, building, heard) in buildings.iter() {
            id.write(out);
            building.write(out);
            heard.0.write(out);
        }
        let mut people = self.entities.query::<(Entity, &Person)>();
        people.iter().len().write(out);
        for (id, person) in people.iter() {
            id.write(out);
            person.write(out);
        }
        // Soonest first: the same bytes however the agenda was filled.
        let mut agenda: Vec<(u64, Entity)> = (self.agenda.iter().map(|due| due.0)).collect();
        agenda.sort();
        agenda.write(out);
        self.driving.write(out);
        self.rng.write(out);
        self.road_changes.write(out);
        self.building_changes.write(out);
        self.driven.write(out);
        self.slowness.write(out);
        self.drives.write(out);
        self.most_people.write(out);
        self.happiness.write(out);
        self.growth.write(out);
        self.people_ever.write(out);
        self.built.write(out);
        self.homes_grown.write(out);
        self.last_grown.write(out);
        self.moved_out.write(out);
        self.changed_job.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let free = Vec::<Entity>::read(from)?;
        let buildings = Vec::<(Entity, Building, Vec<SegmentId>)>::read(from)?;
        let people = Vec::<(Entity, Person)>::read(from)?;
        let handles = (buildings.iter().map(|building| building.0))
            .chain(people.iter().map(|person| person.0));
        check_handles(handles, &free)?;
        // Buildings first, as in every town: nobody lives in one without
        // a home.
        let mut entities = hecs::World::new();
        for (id, building, heard) in buildings {
            entities.spawn_at(id, (building, Heard(heard)));
        }
        for (id, person) in people {
            entities.spawn_at(id, (person,));
        }
        entities.set_freelist(&free);
        let agenda = Vec::<(u64, Entity)>::read(from)?;
        Ok(Self {
            entities,
            agenda: agenda.into_iter().map(Reverse).collect(),
            driving: Saved::read(from)?,
            rng: Saved::read(from)?,
            road_changes: Saved::read(from)?,
            building_changes: Saved::read(from)?,
            stroke: Vec::new(),
            done: Vec::new(),
            undone: Vec::new(),
            driven: Saved::read(from)?,
            slowness: Saved::read(from)?,
            drives: Saved::read(from)?,
            most_people: Saved::read(from)?,
            happiness: Saved::read(from)?,
            growth: Saved::read(from)?,
            people_ever: Saved::read(from)?,
            built: Saved::read(from)?,
            homes_grown: Saved::read(from)?,
            last_grown: Saved::read(from)?,
            moved_out: Saved::read(from)?,
            changed_job: Saved::read(from)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maps;
    use crate::save::{load, save};

    /// Everyone's memory: the lanes they have driven, the ways they
    /// usually take and how long their trips take.
    type Minds = Vec<(Entity, Vec<(EdgeId, Delay)>, usize, usize)>;

    fn minds(town: &Town) -> Minds {
        let mut people = town.entities.query::<(Entity, &Person)>();
        (people.iter())
            .map(|(id, person)| {
                let mind = &person.mind;
                let mut delays: Vec<(EdgeId, Delay)> = mind
                    .delays
                    .iter()
                    .map(|(&lane, &delay)| (lane, delay))
                    .collect();
                delays.sort_by_key(|&(lane, _)| lane);
                (id, delays, mind.habits.len(), mind.took.len())
            })
            .collect()
    }

    #[test]
    fn a_person_who_knew_a_road_before_the_save_still_knows_it_after_the_load() {
        let mut world = World::new(maps::hamlet());
        let mut town = hamlet(world.graph()).expect("the hamlet fits");
        for _ in 0..ticks(2.0 * DAY) {
            town.step(&mut world);
        }
        let (id, knew) = {
            let mut people = town.entities.query::<(Entity, &Person)>();
            let found = (people.iter()).find(|(_, person)| !person.mind.delays.is_empty());
            let (id, person) = found.expect("someone has driven by now");
            let lanes: Vec<EdgeId> = person.mind.delays.keys().copied().collect();
            assert!(!person.mind.habits.is_empty());
            (id, lanes)
        };

        let (world, loaded) = load(&save(&world, &town)).expect("a save loads");
        let person = loaded.entities.get::<&Person>(id).expect("they are there");
        assert!(knew.iter().all(|&lane| person.mind.has_driven(&[lane])));
        // And they take the lane to be as slow as before.
        let before = town.entities.get::<&Person>(id).expect("they are there");
        for &lane in &knew {
            let felt = |person: &Person| person.mind.felt(world.graph(), lane, world.tick());
            assert_eq!(felt(&person), felt(&before));
        }
        assert_eq!(person.mind.habits, before.mind.habits);
        assert_eq!(person.mind.took, before.mind.took);
        assert_eq!(minds(&loaded), minds(&town));
    }
}
