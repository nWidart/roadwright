//! The town in a save: its buildings, its people with what each remembers
//! of the roads, how it has been doing, and the letters from its people
//! with the thanks for those answered.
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
    to_work,
    bored_since,
    hired_at,
    marks
});
saved!(Mark { starts, on_time });
saved!(Letter {
    writer,
    times,
    seconds,
    at_the_drive,
    quick,
    latest
});
saved!(Thanks {
    name,
    work,
    seconds,
    paid,
    at,
    home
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
        // Every field is named, so that a new one is saved or left out on
        // purpose.
        let Town {
            entities,
            agenda,
            driving,
            rng,
            road_changes,
            building_changes,
            stroke: _,
            done: _,
            undone: _,
            driven,
            slowness,
            drives,
            most_people,
            happiness,
            growth,
            people_ever,
            built,
            homes_grown,
            last_grown,
            moved_out,
            changed_job,
            left,
            letters,
            thanks,
            no_letter_before,
        } = self;
        // The handles that are free, in the order they are given out, then
        // the buildings and the people in the order the town holds them.
        entities.freelist().collect::<Vec<_>>().write(out);
        let mut buildings = entities.query::<(Entity, &Building, &Heard)>();
        buildings.iter().len().write(out);
        for (id, building, heard) in buildings.iter() {
            id.write(out);
            building.write(out);
            heard.0.write(out);
        }
        let mut people = entities.query::<(Entity, &Person)>();
        people.iter().len().write(out);
        for (id, person) in people.iter() {
            id.write(out);
            person.write(out);
        }
        // Soonest first: the same bytes however the agenda was filled.
        let mut agenda: Vec<(u64, Entity)> = agenda.iter().map(|due| due.0).collect();
        agenda.sort();
        agenda.write(out);
        driving.write(out);
        rng.write(out);
        road_changes.write(out);
        building_changes.write(out);
        driven.write(out);
        slowness.write(out);
        drives.write(out);
        most_people.write(out);
        happiness.write(out);
        growth.write(out);
        people_ever.write(out);
        built.write(out);
        homes_grown.write(out);
        last_grown.write(out);
        moved_out.write(out);
        changed_job.write(out);
        left.write(out);
        letters.write(out);
        thanks.write(out);
        no_letter_before.write(out);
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
            left: Saved::read(from)?,
            letters: Saved::read(from)?,
            thanks: Saved::read(from)?,
            no_letter_before: Saved::read(from)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::editor::build_layout;
    use crate::graph::{Lanes, NodeId};
    use crate::maps::{self, DEMO_STREET_SPEED};
    use crate::save::tests::{damaged, runs_on_the_same};
    use crate::save::{load, save};
    use crate::town::letters::tests::workers;
    use crate::vehicle::Leg;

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

    /// A hamlet where roads cost metres, saved in the afternoon of its
    /// second day: shifts of the day are counted, on time and missed,
    /// someone who had one has left town, and metres are spent. Midnight
    /// pays it as it pays the one that was never saved.
    #[test]
    fn a_town_saved_in_the_middle_of_a_day_pays_the_same_at_midnight() {
        let mut world = World::new(maps::hamlet());
        world.budget_mut().set_free(false);
        let mut town = hamlet(world.graph()).expect("the hamlet fits");
        for _ in 0..ticks(1.4 * DAY) {
            town.step(&mut world);
        }
        let today = day(world.tick());
        assert_eq!(today, 2);

        // A new road on from the end of the lane north.
        let before = world.budget().metres();
        let end = world.graph().node(NodeId(4)).pos;
        let piece = Bezier::straight(end, end + Vec2::new(120.0, -40.0));
        let built = world.try_edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        let built = built.expect("the budget covers it");
        town.roads_built(world.graph(), &built, world.tick(), false);
        assert!(world.budget().metres() < before);

        // The home of someone who got in on time today comes down.
        let home = {
            let mut people = town.entities.query::<&Person>();
            let on_time = |person: &&Person| person.shift_on(today) == Some(true);
            people.iter().find(on_time).expect("a shift on time").home
        };
        assert!(town.remove(world.graph(), home, world.tick()));
        town.end_stroke();
        assert!(town.left.1 > 0);
        let counted = town.shifts_on(today);

        let (world, town) = runs_on_the_same((world, town), 0.5 * DAY);
        assert_eq!(day(world.tick()), today + 1);
        let paid = world.budget().last_day().expect("a day has ended");
        assert_eq!(paid.day, today);
        // Those counted at the save are in the pay, the one who left too.
        assert!(paid.workers >= counted.0 && paid.on_time >= counted.1);
        assert!(paid.earned > crate::budget::FLOOR);
        assert_eq!(town.left, (0, 0));
    }

    /// A hamlet with a past, saved while much is under way: people bored
    /// with nowhere to go, a road built not long ago that one driver has
    /// tried, and offices that have stood empty nearly long enough to
    /// close.
    #[test]
    fn a_town_with_a_past_runs_on_the_same_while_people_move_out_and_work_closes() {
        let mut world = World::new(maps::hamlet());
        let mut town = hamlet(world.graph()).expect("the hamlet fits");
        let fun: Vec<Entity> = (town.entities.query::<(Entity, &Building)>().iter())
            .filter(|(_, building)| building.kind == Kind::Leisure)
            .map(|(id, _)| id)
            .collect();
        for building in fun {
            town.remove(world.graph(), building, world.tick());
        }
        town.end_stroke();
        for _ in 0..ticks(2.25 * DAY) {
            town.step(&mut world);
        }

        // A new road on from the end of the lane north, with offices on it.
        let end = world.graph().node(NodeId(4)).pos;
        let piece = Bezier::straight(end, end + Vec2::new(120.0, -40.0));
        let built = world.edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        town.roads_built(world.graph(), &built, world.tick(), false);
        let beside = end + Vec2::new(60.0, -34.0);
        let site = (town.site_near(world.graph(), beside, Model::Offices)).expect("a road is near");
        let offices = town.place(world.graph(), site).expect("room for offices");
        town.end_stroke();
        for _ in 0..ticks(0.1 * DAY) {
            town.step(&mut world);
        }
        // One driver has tried the new road.
        let lane = world.graph().segment(built.added_segments[0]).forward[0];
        let drove = Arrival {
            vehicle: offices,
            travel_time: 10.0,
            legs: vec![Leg {
                edge: lane,
                seconds: 10.0,
                share: 1.0,
            }],
        };
        let (graph, tick) = (world.graph(), world.tick());
        for person in town.entities.query_mut::<&mut Person>().into_iter().take(1) {
            person
                .mind
                .learn(graph, (person.home, offices), &drove, tick);
        }
        // Nobody has come to work at the offices in nearly three days.
        let found = town.entities.query_one_mut::<&mut Building>(offices);
        found.expect("the offices stand").empty_for = EMPTY_FOR - 0.02 * DAY;

        let bored = |town: &Town| {
            let mut people = town.entities.query::<&Person>();
            people.iter().any(|person| person.bored_since.is_some())
        };
        assert!(bored(&town));
        assert!(matches!(town.growth, Growth::Growing(_)));
        assert!(!town.building(offices).expect("the offices stand").closed());
        let new_roads = town.new_roads(graph, tick);
        assert_eq!((new_roads[0].tried, new_roads[0].uses), (1, 0));

        let (world, mut town) = runs_on_the_same((world, town), 2.1 * DAY);
        assert!(town.building(offices).expect("the offices stand").closed());
        assert!(town.summary(&world).moved_out > 0);

        // Saved again, now that people have moved out over the last day,
        // and as if one had changed job just now.
        town.changed_job.push(world.tick());
        let (world, town) = runs_on_the_same((world, town), 0.2 * DAY);
        assert_eq!(town.summary(&world).changed_job, 1);
    }

    /// The hamlet after a day and a half, as it is saved: a letter has
    /// just been answered, and three more are open, each a quick drive to
    /// work short of its answer.
    fn hamlet_with_letters() -> (World, Town) {
        let mut world = World::new(maps::hamlet());
        world.budget_mut().set_free(false);
        let mut town = hamlet(world.graph()).expect("the hamlet fits");
        for _ in 0..ticks(1.5 * DAY) {
            town.step(&mut world);
        }
        let workers = workers(&town);
        let letter = |writer: Entity, quick: u32, at_the_drive: bool| Letter {
            writer,
            times: 3.0,
            seconds: 60.0,
            at_the_drive,
            quick,
            latest: 20.0,
        };
        // As if the first writer's last two drives to work had been quick.
        town.letters.push(letter(workers[0], QUICK_DRIVES, false));
        let tick = world.tick();
        town.answer_letters(world.budget_mut(), tick);
        for (place, &writer) in workers[1..4].iter().enumerate() {
            town.letters.push(letter(writer, 1, place == 0));
        }
        assert_eq!((town.letters.len(), town.thanks.len()), (3, 1));
        (world, town)
    }

    #[test]
    fn a_town_saved_with_letters_open_and_one_just_answered_runs_on_the_same() {
        let (world, town) = hamlet_with_letters();
        let saved = world.tick();
        assert_eq!(town.thanks[0].at, saved);
        assert_eq!(town.letters(world.graph(), saved).len(), 3);
        let before = world.budget().metres();

        let (world, town) = runs_on_the_same((world, town), 1.2 * DAY);
        // A letter was answered since the load, and paid, at the same
        // step as in the game that was never saved.
        let answered = town.thanks.iter().filter(|thanks| thanks.at > saved);
        let paid: u32 = answered.map(|thanks| thanks.paid).sum();
        assert!(paid > 0 && town.letters.len() < 3);
        let days = world.budget().last_day().expect("midnight has passed");
        assert_eq!(
            world.budget().metres(),
            before + (paid + days.earned) as i32
        );
    }

    /// The hamlet with a road and two factories of the player's, grown
    /// until its early shift fills the lanes and someone writes about it.
    /// As it is saved, that letter has just been answered and everyone
    /// else is one slow drive to work short of writing. The rush hour is
    /// still on.
    #[test]
    fn a_letter_is_written_after_a_load_at_the_same_step_as_in_a_town_never_saved() {
        let mut world = World::new(maps::hamlet());
        let mut town = hamlet(world.graph()).expect("the hamlet fits");
        let piece = Bezier::straight(Vec2::new(400.0, 500.0), Vec2::new(520.0, 560.0));
        let built = world.edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        town.roads_built(world.graph(), &built, world.tick(), false);
        for beside in [Vec2::new(430.0, 534.0), Vec2::new(470.0, 526.0)] {
            let site = town.site_near(world.graph(), beside, Model::Factory);
            (town.place(world.graph(), site.expect("a road is near"))).expect("room for it");
        }
        town.end_stroke();
        while town.letters.is_empty() {
            assert!(day(world.tick()) < 9, "no letter in eight days");
            town.step(&mut world);
        }
        town.letters[0].quick = QUICK_DRIVES;
        let tick = world.tick();
        town.answer_letters(world.budget_mut(), tick);
        // As if the wait for the next letter were over, and everyone's
        // last drive to work had been slow.
        town.no_letter_before = tick;
        for person in town.entities.query_mut::<&mut Person>() {
            person.to_work = person.to_work.map(|_| 2.0 * WRITES_AT);
        }
        assert!(town.letters.is_empty());

        let (world, town) = runs_on_the_same((world, town), 0.5 * DAY);
        let letters = town.letters(world.graph(), world.tick());
        assert!(!letters.is_empty());
        assert!(letters.iter().all(|letter| letter.times >= WRITES_AT));
    }

    /// Damage to the letters and the thanks that the checksum does not
    /// catch gives an error, or a game that steps and tells of its
    /// letters.
    #[test]
    fn damaged_letters_give_an_error_or_a_game_and_no_panic() {
        let (world, town) = hamlet_with_letters();
        let bytes = save(&world, &town);
        // The letters come last in the save.
        let mut last = Vec::new();
        town.letters.write(&mut last);
        town.thanks.write(&mut last);
        town.no_letter_before.write(&mut last);
        assert!(bytes.ends_with(&last));

        let (mut errors, mut games) = (0, 0);
        for at in bytes.len() - last.len()..bytes.len() {
            for flip in [0x01, 0x80, 0xff] {
                let Ok((mut world, mut town)) = load(&damaged(&bytes, at, flip)) else {
                    errors += 1;
                    continue;
                };
                games += 1;
                for _ in 0..ticks(0.02 * DAY) {
                    town.step(&mut world);
                }
                for letter in town.letters(world.graph(), world.tick()) {
                    assert!(!letter.said().is_empty());
                }
                for thanks in town.thanks(world.tick()) {
                    assert!(!thanks.said().is_empty());
                }
            }
        }
        assert!(errors > 0 && games > 0, "{errors} errors, {games} games");
    }
}
