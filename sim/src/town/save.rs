//! The town in a save: its buildings, its people with what each remembers
//! of the roads, how it has been doing, its gates, and the letters from
//! its people with the thanks for those answered.
//!
//! Left out: what was built and pulled down by hand, which can be undone
//! until a load.

use super::letters::Subject;
use super::logistics::{DeliveryHealth, Freight, FreightTrip, Order};
use super::transit::{Bus, Line, LineSettings, Ride, Station, Transfer};
use super::*;
use crate::catalogue::Resource;
use crate::save::{LoadError, Reader, Saved, check_handles, saved, saved_as_choice};

saved_as_choice!(Model: Model::ALL);
saved_as_choice!(Kind: [Kind::Residential, Kind::Commercial, Kind::Office, Kind::Production]);
saved_as_choice!(Resource: Resource::ALL);
saved!(Door { segment, along });
saved!(Building {
    model,
    kind,
    pos,
    facing,
    size,
    door,
    places,
    taken,
    by_a_park,
    noisy_work,
    air_pollution,
    placed_at_level,
    has_trip,
    empty_for,
    stock
});

impl Saved for logistics::Stock {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        // Old deliveries could already have supplied any number of loads.
        // Start empty and let trucks on the road finish their trips.
        let loads = if from.version < 13 {
            0
        } else {
            u8::read(from)?
        };
        if loads > Self::CAPACITY {
            return Err(LoadError::Damaged);
        }
        Ok(Self(loads))
    }
}

impl Saved for Order {
    fn write(&self, out: &mut Vec<u8>) {
        self.0.write(out);
        self.1.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        // Old saves counted arrivals but never recorded the product.
        // Keep the count without crediting it to any specific product.
        let id = Entity::read(from)?;
        let product = if from.version < 14 {
            None
        } else {
            Saved::read(from)?
        };
        Ok(Self(id, product))
    }
}

saved!(FreightTrip {
    from,
    to,
    resource,
    free_time,
    departed
});
saved!(DeliveryHealth {
    last_tick,
    slowness,
    count
});
// The map observes individual links for the current session.
saved!(Freight {
    active,
    next_dispatch,
    outbound,
    inbound
} default { links });
saved!(Thinking {
    choice,
    expected,
    empty_roads,
    known,
    roads
});
saved!(commute::BusStart { from, to, started });
impl Saved for areas::Visit {
    fn write(&self, out: &mut Vec<u8>) {
        self.tick.write(out);
        self.home.write(out);
        self.shop.write(out);
        self.bus.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            tick: Saved::read(from)?,
            home: Saved::read(from)?,
            shop: Saved::read(from)?,
            bus: from.version >= crate::save::BUS_SHOPPING && bool::read(from)?,
        })
    }
}

impl Saved for Ride {
    fn write(&self, out: &mut Vec<u8>) {
        self.line.write(out);
        self.bus.write(out);
        self.from.write(out);
        self.to.write(out);
        self.start.write(out);
        self.end.write(out);
        self.started.write(out);
        self.ready.write(out);
        self.leaving_stop.write(out);
        self.alone.write(out);
        self.transfer.write(out);
        self.drive_instead.write(out);
        self.reference.write(out);
        self.shopping.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let line = Saved::read(from)?;
        let bus = Saved::read(from)?;
        let origin = Saved::read(from)?;
        let to = Saved::read(from)?;
        let start = Saved::read(from)?;
        let end = Saved::read(from)?;
        let started = Saved::read(from)?;
        let ready = Saved::read(from)?;
        let leaving_stop = Saved::read(from)?;
        let alone = Saved::read(from)?;
        let transfer = Saved::read(from)?;
        let drive_instead = Saved::read(from)?;
        let reference = if from.version >= crate::save::BUS_COMMUTES {
            Option::<f32>::read(from)?
        } else {
            None
        };
        if reference.is_some_and(|r| !r.is_finite() || r <= 0. || r > alone * 1.5 + 5.) {
            return Err(LoadError::Damaged);
        }
        Ok(Self {
            line,
            bus,
            from: origin,
            to,
            start,
            end,
            started,
            ready,
            leaving_stop,
            alone,
            transfer,
            drive_instead,
            reference,
            shopping: from.version >= crate::save::BUS_SHOPPING && bool::read(from)?,
        })
    }
}

impl Saved for Transfer {
    fn write(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Direct => 0u8.write(out),
            Self::Change {
                line,
                start,
                end,
                wait,
            } => {
                1u8.write(out);
                (line, start, end).write(out);
                wait.write(out);
            }
            Self::Onward => 2u8.write(out),
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 18 {
            return Ok(Self::Direct);
        }
        Ok(match u8::read(from)? {
            0 => Self::Direct,
            1 => Self::Change {
                line: Saved::read(from)?,
                start: Saved::read(from)?,
                end: Saved::read(from)?,
                wait: Saved::read(from)?,
            },
            2 => Self::Onward,
            _ => return Err(LoadError::Damaged),
        })
    }
}

impl Saved for Station {
    fn write(&self, out: &mut Vec<u8>) {
        self.id.write(out);
        self.pos.write(out);
        self.name.as_bytes().to_vec().write(out);
        self.transfers.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            id: Saved::read(from)?,
            pos: Saved::read(from)?,
            name: read_name(from)?,
            transfers: Saved::read(from)?,
        })
    }
}

saved!(Bus {
    leg,
    vehicle,
    ready
});
saved!(Line {
    id,
    stops,
    buses,
    interval,
    next,
    boarded,
    completed,
    missed,
    settings,
    history,
    schedule
});

fn read_name(from: &mut Reader) -> Result<String, LoadError> {
    let name = String::from_utf8(Vec::read(from)?).map_err(|_| LoadError::Damaged)?;
    if name.chars().count() > 32 || name.chars().any(char::is_control) {
        return Err(LoadError::Damaged);
    }
    Ok(name)
}

impl Saved for LineSettings {
    fn write(&self, out: &mut Vec<u8>) {
        self.name.as_bytes().to_vec().write(out);
        self.colour.write(out);
        self.paused.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 16 {
            return Ok(Self::default());
        }
        let name = read_name(from)?;
        Ok(Self {
            name,
            colour: Saved::read(from)?,
            paused: Saved::read(from)?,
        })
    }
}
saved!(Drive {
    vehicle,
    from,
    to,
    thinking,
    waited
});
saved!(Delay { seconds, learnt });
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
    bound_for,
    marks
} default { drove_across_blocks });
saved!(Mark { starts, on_time });
impl Saved for Subject {
    fn write(&self, out: &mut Vec<u8>) {
        match self {
            Self::Commute => 0u8.write(out),
            Self::Noise => 1u8.write(out),
            Self::Delivery(product) => {
                2u8.write(out);
                product.write(out);
            }
            Self::ToWork => 3u8.write(out),
            Self::Home => 4u8.write(out),
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 10 {
            return Ok(Self::Commute);
        }
        match u8::read(from)? {
            0 => Ok(Self::Commute),
            1 => Ok(Self::Noise),
            2 => Ok(Self::Delivery(if from.version < 14 {
                None
            } else {
                Saved::read(from)?
            })),
            3 => Ok(Self::ToWork),
            4 => Ok(Self::Home),
            _ => Err(LoadError::Damaged),
        }
    }
}

saved!(Letter {
    subject,
    writer,
    times,
    seconds,
    at_the_drive,
    quick,
    latest
});
impl Saved for Thanks {
    fn write(&self, out: &mut Vec<u8>) {
        self.subject.write(out);
        self.name.write(out);
        self.work.write(out);
        self.before.write(out);
        self.seconds.write(out);
        self.paid.write(out);
        self.at.write(out);
        self.home.write(out);
        match self.mode {
            commute::Mode::Drive => 0u8,
            commute::Mode::Walk => 1,
            commute::Mode::Bus => 2,
        }
        .write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let subject = Saved::read(from)?;
        let name = Saved::read(from)?;
        let work = Saved::read(from)?;
        let before = Saved::read(from)?;
        let seconds = Saved::read(from)?;
        let paid = Saved::read(from)?;
        let at = Saved::read(from)?;
        let home = Saved::read(from)?;
        let mode = if from.version >= crate::save::BUS_COMMUTES {
            match u8::read(from)? {
                0 => commute::Mode::Drive,
                1 => commute::Mode::Walk,
                2 => commute::Mode::Bus,
                _ => return Err(LoadError::Damaged),
            }
        } else {
            commute::Mode::Drive
        };
        Ok(Self {
            subject,
            name,
            work,
            before,
            seconds,
            paid,
            at,
            home,
            mode,
        })
    }
}
saved!(Gate {
    pos,
    heading,
    name,
    open
});
saved!(Rate {
    for_jobs,
    happiness,
    drives
});

impl<Trip: Saved + Ord + std::hash::Hash> Saved for Mind<Trip> {
    fn write(&self, out: &mut Vec<u8>) {
        self.delays.write(out);
        self.habits.write(out);
        self.took.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            delays: Saved::read(from)?,
            habits: Saved::read(from)?,
            took: Saved::read(from)?,
        })
    }
}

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
            Place::Walking { from, to, started } => (3u8, (*from, *to), *started).write(out),
            Place::Bus(r) => (2u8, *r).write(out),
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
            3 if from.version >= 17 => Place::Walking {
                from: Saved::read(from)?,
                to: Saved::read(from)?,
                started: Saved::read(from)?,
            },
            2 if from.version >= 15 => Place::Bus(Saved::read(from)?),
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

impl Saved for areas::Area {
    fn write(&self, out: &mut Vec<u8>) {
        self.id.write(out);
        self.parent.write(out);
        self.name.as_bytes().to_vec().write(out);
        self.cells.write(out);
        self.market.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            id: Saved::read(from)?,
            parent: Saved::read(from)?,
            name: read_name(from)?,
            cells: Saved::read(from)?,
            market: Saved::read(from)?,
        })
    }
}

impl Saved for Town {
    fn write(&self, out: &mut Vec<u8>) {
        // Every field is named, so that a new one is saved or left out on
        // purpose.
        let Town {
            areas,
            visits,
            routing: _,
            scenario,
            generated_web: _,
            staff_tick: _,
            production,
            blocked_exits: _,
            land,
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
            #[cfg(feature = "replay")]
                replay: _,
            changed_job,
            left,
            letters,
            thanks,
            no_letter_before,
            gates,
            through,
            level,
            deck,
            deck_enabled,
            mission_hold,
            last_level_up: _,
            commutes: _,
            exposure,
            feedback: _,
            before_edit: _,
            freight,
            lines,
            fleet,
            stations,
            bus_starts,
            bus_returns,
        } = self;
        scenario.write(out);
        land.write(out);
        exposure.write(out);
        bus_starts.write(out);
        production.write(out);
        areas.write(out);
        visits.write(out);
        fleet.write(out);
        stations.write(out);
        lines.write(out);
        bus_returns.write(out);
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
        level.write(out);
        deck.to_vec().write(out);
        deck_enabled.write(out);
        mission_hold.write(out);
        freight.write(out);
        through.write(out);
        // Before the letters, which stay last.
        gates.write(out);
        letters.write(out);
        thanks.write(out);
        no_letter_before.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let scenario = if from.version < 10 {
            None
        } else {
            Saved::read(from)?
        };
        let land = if from.version >= crate::save::LAND {
            land::Land::read(from)?
        } else {
            Default::default()
        };
        let exposure = if from.version >= crate::save::EXPOSURE {
            exposure::Exposure::read(from)?
        } else {
            Default::default()
        };
        let bus_starts = if from.version >= crate::save::BUS_COMMUTES {
            Saved::read(from)?
        } else {
            Default::default()
        };
        let production: HashMap<Entity, f32> = if from.version >= crate::save::PRODUCTION {
            Saved::read(from)?
        } else {
            Default::default()
        };
        let (areas, visits) = if from.version >= 24 {
            let areas = Vec::read(from)?;
            Self::validate_areas(&areas).map_err(|_| LoadError::Damaged)?;
            (areas, Saved::read(from)?)
        } else {
            Default::default()
        };
        let fleet = if from.version >= 20 {
            Saved::read(from)?
        } else {
            Default::default()
        };
        let stations = if from.version >= 18 {
            Some(Vec::<Station>::read(from)?)
        } else {
            None
        };
        let lines = if from.version >= 15 {
            Saved::read(from)?
        } else {
            Vec::new()
        };
        let bus_returns = if from.version >= 15 {
            Saved::read(from)?
        } else {
            HashMap::new()
        };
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
        if production.iter().any(|(&id, work)| {
            !(0.0..=1.0).contains(work)
                || !entities
                    .get::<&Building>(id)
                    .is_ok_and(|b| b.model.spec().output.is_some())
        }) {
            return Err(LoadError::Damaged);
        }
        entities.set_freelist(&free);
        let agenda = Vec::<(u64, Entity)>::read(from)?;
        Ok(Self {
            scenario,
            generated_web: false,
            staff_tick: 0,
            production,
            blocked_exits: Default::default(),
            land,
            areas,
            visits,
            entities,
            routing: Default::default(),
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
            #[cfg(feature = "replay")]
            replay: Default::default(),
            changed_job: Saved::read(from)?,
            left: Saved::read(from)?,
            level: Saved::read(from)?,
            deck: {
                let raw = Vec::<u32>::read(from)?;
                raw.try_into().map_err(|_| LoadError::Damaged)?
            },
            deck_enabled: Saved::read(from)?,
            mission_hold: Saved::read(from)?,
            last_level_up: None,
            commutes: Default::default(),
            exposure,
            feedback: Default::default(),
            before_edit: Default::default(),
            bus_starts,
            bus_returns,
            freight: Saved::read(from)?,
            through: Saved::read(from)?,
            gates: Saved::read(from)?,
            letters: Saved::read(from)?,
            thanks: Saved::read(from)?,
            no_letter_before: Saved::read(from)?,
            fleet,
            stations: stations.unwrap_or_else(|| Station::from_lines(&lines)),
            lines,
        })
    }
}

#[cfg(test)]
impl Town {
    pub(crate) fn strip_production(&self, world: &World, bytes: &mut Vec<u8>) {
        let mut prefix = vec![0; crate::save::HEADER];
        world.write(&mut prefix);
        self.scenario.write(&mut prefix);
        self.land.write(&mut prefix);
        self.exposure.write(&mut prefix);
        self.bus_starts.write(&mut prefix);
        let mut work = Vec::new();
        self.production.write(&mut work);
        assert_eq!(
            bytes
                .drain(prefix.len()..prefix.len() + work.len())
                .collect::<Vec<_>>(),
            work
        );
    }

    pub(crate) fn strip_exposure(&self, bytes: &mut Vec<u8>) {
        let mut town = Vec::new();
        self.write(&mut town);
        let mut prefix = Vec::new();
        self.scenario.write(&mut prefix);
        self.land.write(&mut prefix);
        let mut exposure = Vec::new();
        self.exposure.write(&mut exposure);
        self.bus_starts.write(&mut exposure);
        self.production.write(&mut exposure);
        let start = bytes.len() - town.len() + prefix.len();
        assert_eq!(
            bytes
                .drain(start..start + exposure.len())
                .collect::<Vec<_>>(),
            exposure
        );
    }

    pub(crate) fn strip_land(&self, bytes: &mut Vec<u8>) {
        let mut town = Vec::new();
        self.write(&mut town);
        let mut prefix = Vec::new();
        self.scenario.write(&mut prefix);
        let mut land = Vec::new();
        self.land.write(&mut land);
        self.exposure.write(&mut land);
        self.bus_starts.write(&mut land);
        self.production.write(&mut land);
        let start = bytes.len() - town.len() + prefix.len();
        assert_eq!(
            bytes.drain(start..start + land.len()).collect::<Vec<_>>(),
            land
        );
    }

    // Older test fixtures start the line list immediately after the scenario.
    pub(crate) fn strip_fleet(&self, world: &World, bytes: &mut Vec<u8>, remove_stations: bool) {
        crate::save::tests::without_lights_taken_down(world, bytes);
        let start = crate::save::tests::legacy_world(world).len();
        let mut accounts = Vec::new();
        world.budget().accounts.write(&mut accounts);
        assert_eq!(
            bytes
                .drain(start..start + accounts.len())
                .collect::<Vec<_>>(),
            accounts
        );
        let mut town = Vec::new();
        self.write(&mut town);
        let mut prefix = Vec::new();
        self.scenario.write(&mut prefix);
        let start = bytes.len() - town.len() + prefix.len();
        let mut stations = Vec::new();
        self.land.write(&mut stations);
        self.exposure.write(&mut stations);
        self.bus_starts.write(&mut stations);
        self.production.write(&mut stations);
        self.areas.write(&mut stations);
        self.visits.write(&mut stations);
        self.fleet.write(&mut stations);
        if remove_stations {
            self.stations.write(&mut stations);
        }
        assert_eq!(
            bytes
                .drain(start..start + stations.len())
                .collect::<Vec<_>>(),
            stations
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::FOR_A_LETTER;
    use crate::controls::Sign;
    use crate::curve::Bezier;
    use crate::editor::build_layout;
    use crate::graph::{Lanes, NodeId, SegmentId};
    use crate::maps::DEMO_STREET_SPEED;
    use crate::save::tests::{damaged, runs_on_the_same};
    use crate::save::{load, save};
    use crate::town::letters::ANSWERED_AT;
    use crate::town::letters::tests::{drives_to_work, workers};
    use crate::vehicle::Leg;

    #[test]
    fn pre_production_saves_start_without_free_loads() {
        let graph = crate::town::tests::street();
        let mut town = Town::new();
        let farm = crate::town::tests::put(&mut town, &graph, 60., 30., Model::Farm);
        town.production.insert(farm, 0.75);
        town.freight.next_dispatch.insert(farm, 10);
        let world = World::new(graph);
        let mut bytes = save(&world, &town);
        town.strip_production(&world, &mut bytes);
        let legacy = crate::save::tests::as_version(&bytes, crate::save::BUS_SHOPPING);
        let (_, restored) = load(&legacy).unwrap();
        assert!(restored.production.is_empty());
        assert_eq!(restored.freight.next_dispatch[&farm], 10);
    }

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

    fn populated_hamlet() -> (World, Town) {
        crate::town::gate::tests::hamlet()
    }

    #[test]
    fn a_person_who_knew_a_road_before_the_save_still_knows_it_after_the_load() {
        let (mut world, mut town) = populated_hamlet();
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
        let (mut world, mut town) = populated_hamlet();
        world.budget_mut().set_free(false);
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
        let (mut world, mut town) = populated_hamlet();
        let fun: Vec<Entity> = (town.entities.query::<(Entity, &Building)>().iter())
            .filter(|(_, building)| building.kind == Kind::Commercial)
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
        let site =
            (town.site_near(world.graph(), beside, Model::MediumOffice)).expect("a road is near");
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
        found.expect("the offices stand").empty_for = 2.98 * DAY;

        let bored = |town: &Town| {
            let mut people = town.entities.query::<&Person>();
            people.iter().any(|person| person.bored_since.is_some())
        };
        assert!(bored(&town));
        assert!(matches!(town.growth, Growth::Growing(_) | Growth::Bored));
        assert!(!town.building(offices).expect("the offices stand").closed());
        let new_roads = town.new_roads(graph, tick);
        assert_eq!((new_roads[0].tried, new_roads[0].uses), (1, 0));

        let (world, mut town) = runs_on_the_same((world, town), 2.1 * DAY);
        assert!(town.summary(&world).moved_out > 0);

        // Saved again, now that people have moved out over the last day,
        // and as if one had changed job just now.
        town.changed_job.push(world.tick());
        let (world, town) = runs_on_the_same((world, town), 0.2 * DAY);
        assert_eq!(town.summary(&world).changed_job, 1);
    }

    /// The hamlet an hour before the dawn of its second day, as it is
    /// saved: a letter has just been answered, and three more are open,
    /// each a quick drive to work short of its answer. Roads cost metres,
    /// or with `free` they do not.
    fn hamlet_with_letters(free: bool) -> (World, Town) {
        let (mut world, mut town) = populated_hamlet();
        world.budget_mut().set_free(free);
        for _ in 0..ticks(DAY - HOUR) {
            town.step(&mut world);
        }
        let workers = workers(&town);
        let letter = |writer: Entity, quick: u32, at_the_drive: bool| Letter {
            subject: Subject::Commute,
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

    /// Before version 14 a receipt only named the building.
    fn without_products(world: &World, town: &Town) -> Vec<u8> {
        let mut bytes = crate::save::tests::before_buses(world, town);
        let mut tail = Vec::new();
        town.through.write(&mut tail);
        town.gates.write(&mut tail);
        town.letters.write(&mut tail);
        town.thanks.write(&mut tail);
        town.no_letter_before.write(&mut tail);
        let mut receipts = Vec::new();
        town.freight.inbound.write(&mut receipts);
        bytes.truncate(bytes.len() - tail.len() - receipts.len());
        let old: HashMap<_, _> = town
            .freight
            .inbound
            .iter()
            .map(|(order, h)| (order.0, *h))
            .collect();
        old.write(&mut bytes);
        bytes.extend(tail);
        bytes
    }

    #[test]
    fn version_thirteen_keeps_delivery_counts_without_guessing_shop_products() {
        use crate::town::tests::{put, street};
        let graph = street();
        let mut town = Town::new();
        let shop = put(&mut town, &graph, 140., 25., Model::LargeCommercial);
        let small = put(&mut town, &graph, 210., 15., Model::SmallCommercial);
        for id in [shop, small] {
            town.freight
                .inbound
                .entry(Order(id, None))
                .or_default()
                .record(0, 1.);
        }
        let bytes = without_products(&World::new(graph), &town);
        let (_, town) = load(&crate::save::tests::as_version(&bytes, 13)).unwrap();
        assert_eq!(town.deliveries(), 2);
        assert!(town.freight.inbound.contains_key(&Order(small, None)));
        for order in Order::at(shop, Model::LargeCommercial) {
            assert!(!town.freight.inbound.contains_key(&order));
        }
    }

    /// Rebuild the building records as they were before factories kept stock.
    fn without_stock(world: &World, town: &Town) -> Vec<u8> {
        let mut bytes = without_products(world, town);
        let mut prefix = crate::save::tests::legacy_world(world);
        town.scenario.write(&mut prefix);
        town.entities
            .freelist()
            .collect::<Vec<_>>()
            .write(&mut prefix);
        let mut buildings = town.entities.query::<(Entity, &Building, &Heard)>();
        buildings.iter().len().write(&mut prefix);
        for (id, building, heard) in buildings.iter() {
            id.write(&mut prefix);
            building.write(&mut prefix);
            assert_eq!(bytes.remove(prefix.len() - 1), prefix.pop().unwrap());
            heard.0.write(&mut prefix);
        }
        bytes
    }

    #[test]
    fn version_twelve_factories_start_empty_and_keep_trucks_on_the_road() {
        use crate::town::tests::{put, street};
        let graph = street();
        let mut town = Town::new();
        let mine = put(&mut town, &graph, 55., 30., Model::CopperMine);
        let factory = put(&mut town, &graph, 155., 30., Model::CopperFactory);
        town.entities
            .query_one_mut::<&mut Building>(mine)
            .unwrap()
            .taken = 3;
        let mut world = World::new(graph);
        town.step(&mut world);
        assert_eq!(town.active_freight_count(), 1);
        let bytes = without_stock(&world, &town);
        let (mut world, mut town) = load(&crate::save::tests::as_version(&bytes, 12)).unwrap();
        assert_eq!(town.building(factory).unwrap().stock.0, 0);
        for _ in 0..ticks(60.) {
            town.step(&mut world);
        }
        assert_eq!(town.building(factory).unwrap().stock.0, 1);
    }

    #[test]
    fn version_nine_letters_and_thanks_are_about_slow_drives() {
        let (mut world, town) = hamlet_with_letters(false);
        // Keep this old letter fixture free of the newer vehicle records.
        world.clear_traffic();
        let mut bytes = without_stock(&world, &town);
        crate::save::tests::remove_scenario_flag(&world, &mut bytes);
        let mut tail = Vec::new();
        town.letters.write(&mut tail);
        town.thanks.write(&mut tail);
        town.no_letter_before.write(&mut tail);
        bytes.truncate(bytes.len() - tail.len());
        // The old records had no subject.
        town.letters.len().write(&mut bytes);
        for l in &town.letters {
            (l.writer, l.times, l.seconds).write(&mut bytes);
            (l.at_the_drive, l.quick, l.latest).write(&mut bytes);
        }
        town.thanks.len().write(&mut bytes);
        for t in &town.thanks {
            (t.name, t.work, t.before).write(&mut bytes);
            (t.seconds, t.paid, t.at).write(&mut bytes);
            t.home.write(&mut bytes);
        }
        town.no_letter_before.write(&mut bytes);
        let (_, loaded) = load(&crate::save::tests::as_version(&bytes, 9)).unwrap();
        assert_eq!(loaded.letters, town.letters);
        assert_eq!(loaded.thanks, town.thanks);
    }

    #[test]
    fn a_town_saved_with_letters_open_and_one_just_answered_runs_on_the_same() {
        let (world, town) = hamlet_with_letters(false);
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
        let bill = world.budget().accounts.latest().unwrap();
        let costs = bill.assessment.maintenance - bill.relief;
        assert_eq!(
            world.budget().metres(),
            before + (paid + days.earned) as i32 - costs as i32
        );
    }

    /// The hamlet with a road and four factories of the player's, as a
    /// player might build on the first day: it grows, and its early shift
    /// fills the lanes.
    fn grown_hamlet() -> (World, Town) {
        let (mut world, mut town) = populated_hamlet();
        world.budget_mut().set_free(false);
        let piece = Bezier::straight(Vec2::new(400.0, 500.0), Vec2::new(580.0, 560.0));
        let built = world.edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        town.roads_built(world.graph(), &built, world.tick(), false);
        for beside in [
            Vec2::new(445.0, 540.0),
            Vec2::new(535.0, 515.0),
            Vec2::new(445.0, 490.0),
            Vec2::new(535.0, 575.0),
        ] {
            let site = town.site_near(world.graph(), beside, Model::SteelMill);
            (town.place(world.graph(), site.expect("a road is near"))).expect("room for it");
        }
        town.end_stroke();
        // A yield sign on the lane that ends at each T-junction, so that
        // the main street flows as it did before priority to the right
        // ruled there (art. 12.3.1): the letters below need its old jams.
        let graph = world.graph();
        let stems: Vec<(NodeId, SegmentId)> = (graph.live_nodes())
            .filter(|&node| graph.segments_at(node).len() == 3)
            .flat_map(|node| {
                let roads = graph.segments_at(node).into_iter();
                roads
                    .filter(move |&road| graph.carries_on(node, road).is_none())
                    .map(move |road| (node, road))
            })
            .collect();
        for (node, road) in stems {
            world.controls_mut().set_sign(node, road, Some(Sign::Yield));
        }
        (world, town)
    }

    /// That hamlet, grown until someone writes about the early shift. As
    /// it is saved, that letter has just been answered and everyone else
    /// is one slow drive to work short of writing. The rush hour is still
    /// on.
    #[test]
    fn a_letter_is_written_after_a_load_at_the_same_step_as_in_a_town_never_saved() {
        let (mut world, mut town) = grown_hamlet();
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

    /// The grown hamlet, stepped until someone has written about the
    /// early shift and their next drive to work was quick: one more quick
    /// one answers the letter. If `quiet`, every home but the writer's and
    /// every factory but the one they work at come down when the letter
    /// is written, and the roads are all but empty from then on, so that
    /// every letter and every drive in it is the town's own. If not, the
    /// rush hour goes on, and the quick drive is set by hand: whether the
    /// writer has one in a jam is down to luck. Either way the writer,
    /// bored of the jam, is not about to move out before their letter is
    /// answered.
    fn one_quick_drive_from_an_answer(quiet: bool) -> (World, Town) {
        let (mut world, mut town) = grown_hamlet();
        let step_until = |world: &mut World, town: &mut Town, there: fn(&Town) -> bool| {
            while !there(town) {
                assert!(day(world.tick()) < 9, "not in eight days");
                town.step(world);
            }
        };
        step_until(&mut world, &mut town, |town| !town.letters.is_empty());
        let writer = town.letters[0].writer;
        (town.entities.query_one_mut::<&mut Person>(writer))
            .unwrap()
            .bored_since = None;
        if quiet {
            let (home, work) = {
                let writer = town.entities.get::<&Person>(writer).unwrap();
                (writer.home, writer.work)
            };
            let mut buildings: Vec<(Entity, Building)> = (town.entities)
                .query::<(Entity, &Building)>()
                .iter()
                .map(|(id, building)| (id, *building))
                .collect();
            buildings.sort_by_key(|&(id, _)| id);
            for (id, building) in buildings {
                let in_the_way = building.kind == Kind::Residential && id != home;
                let idle = building.model == Model::SteelMill && Some(id) != work;
                if idle || in_the_way {
                    assert!(town.remove(world.graph(), id, world.tick()));
                }
            }
            town.end_stroke();
            step_until(&mut world, &mut town, |town| {
                town.letters.first().is_none_or(|letter| letter.quick > 0)
            });
            assert_eq!(town.letters[0].quick, 1);
        } else {
            town.letters[0].quick = 1;
        }
        (world, town)
    }

    #[test]
    fn two_quick_drives_with_a_save_between_them_answer_the_letter_at_the_same_step() {
        let (world, town) = one_quick_drive_from_an_answer(true);
        let saved = world.tick();
        let before = world.budget().metres();
        assert!(town.thanks.is_empty());

        let (world, town) = runs_on_the_same((world, town), 1.2 * DAY);
        assert!(town.letters.is_empty());
        assert_eq!(town.thanks.len(), 1);
        let thanks = town.thanks[0];
        assert!(thanks.at > saved && thanks.seconds < thanks.before);
        assert_eq!(thanks.paid, FOR_A_LETTER);
        let days = world.budget().last_day().expect("midnight has passed");
        let bill = world.budget().accounts.latest().unwrap();
        let costs = bill.assessment.maintenance - bill.relief;
        assert_eq!(
            world.budget().metres(),
            before + (thanks.paid + days.earned) as i32 - costs as i32
        );
    }

    #[test]
    fn a_slow_drive_after_a_load_sets_the_count_of_quick_drives_back() {
        let (world, town) = one_quick_drive_from_an_answer(false);
        let letter = town.letters[0];

        // Saved and loaded, and then the writer drives to work slowly.
        // Whether a drive in the town's own rush hour is slow is down to
        // luck, so this one is set by hand, as the quick one was.
        let (mut world, mut town) = runs_on_the_same((world, town), 0.0);
        let tick = world.tick();
        drives_to_work(
            &mut town,
            &mut world,
            letter.writer,
            2.0 * ANSWERED_AT,
            tick,
        );
        // The same letter is open, and its writer has driven to work
        // again: too slowly to count.
        let now = town.letters[0];
        assert_eq!((now.writer, now.seconds), (letter.writer, letter.seconds));
        assert_eq!(now.quick, 0);
        assert!(now.latest != letter.latest);
        // Another letter may have been answered by now, and not theirs.
        let name = town.entities.get::<&Person>(now.writer).unwrap().name;
        assert!(town.thanks.iter().all(|thanks| thanks.name != name));
    }

    #[test]
    fn a_thank_you_that_paid_nothing_is_saved_as_it_is() {
        let (world, town) = hamlet_with_letters(true);
        assert_eq!(town.thanks[0].paid, 0);
        let (loaded_world, loaded) = load(&save(&world, &town)).expect("it loads");
        assert_eq!(loaded.thanks, town.thanks);
        assert_eq!(
            loaded.letters(loaded_world.graph(), loaded_world.tick()),
            town.letters(world.graph(), world.tick())
        );
    }

    #[test]
    fn letters_that_a_town_can_never_hold_give_an_error() {
        let loads = |change: &dyn Fn(&World, &mut Town)| {
            let (world, mut town) = hamlet_with_letters(false);
            change(&world, &mut town);
            load(&save(&world, &town)).is_ok()
        };
        assert!(loads(&|_, _| {}));
        // More than are ever open.
        assert!(!loads(&|_, town| {
            let writer = workers(town)[4];
            let fourth = Letter {
                writer,
                ..town.letters[0]
            };
            town.letters.push(fourth);
        }));
        // Two from one writer.
        assert!(!loads(&|_, town| {
            town.letters[2].writer = town.letters[1].writer;
        }));
        // One from a building, and one from someone with no job.
        assert!(!loads(&|_, town| {
            let writer = town.letters[0].writer;
            let home = town.entities.get::<&Person>(writer).unwrap().home;
            town.letters[0].writer = home;
        }));
        assert!(!loads(&|_, town| {
            let writer = town.letters[0].writer;
            let person = town.entities.query_one_mut::<&mut Person>(writer);
            person.unwrap().work = None;
        }));
        // Quick drives that would have answered it, or that no sum holds.
        for quick in [QUICK_DRIVES, u32::MAX] {
            assert!(!loads(&|_, town| town.letters[1].quick = quick));
        }
        // A thank-you from after now, and a wait longer than any is.
        assert!(!loads(&|world, town| town.thanks[0].at = world.tick() + 1));
        assert!(!loads(&|world, town| {
            town.no_letter_before = world.tick() + ticks(DAY);
        }));
    }

    #[test]
    fn a_shift_that_someone_cannot_be_bound_for_gives_an_error() {
        let loads = |change: &dyn Fn(&mut Person)| {
            let (world, mut town) = hamlet_with_letters(false);
            let no_letter = |id: &Entity| town.letters.iter().all(|letter| letter.writer != *id);
            let id = workers(&town).into_iter().find(no_letter).unwrap();
            let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            assert!(person.bound_for.is_some());
            change(person);
            load(&save(&world, &town)).is_ok()
        };
        assert!(loads(&|_| {}));
        // A shift three days off: they allow more than a day for a drive
        // through a jam, and set off for the shift after the next.
        assert!(loads(&|person| person.bound_for = Some(person.starts_on(4))));
        // A step at which no shift of theirs starts.
        assert!(!loads(&|person| {
            person.bound_for = person.bound_for.map(|starts| starts + 1);
        }));
        assert!(!loads(&|person| person.bound_for = Some(u64::MAX)));
        // A shift, and no job.
        assert!(!loads(&|person| person.work = None));
    }

    /// Damage to the letters and the thanks that the checksum does not
    /// catch gives an error, or a game that steps through a morning, with
    /// its people driving to work, and tells of its letters.
    #[test]
    fn damaged_letters_give_an_error_or_a_game_and_no_panic() {
        let (world, town) = hamlet_with_letters(false);
        let saved = world.tick();
        let bytes = save(&world, &town);
        // The letters come last in the save.
        let mut last = Vec::new();
        town.letters.write(&mut last);
        town.thanks.write(&mut last);
        town.no_letter_before.write(&mut last);
        assert!(bytes.ends_with(&last));

        let (mut errors, mut games, mut answered) = (0, 0, 0);
        for at in bytes.len() - last.len()..bytes.len() {
            for flip in [0x01, 0x80, 0xff] {
                let Ok((mut world, mut town)) = load(&damaged(&bytes, at, flip)) else {
                    errors += 1;
                    continue;
                };
                games += 1;
                for _ in 0..ticks(4.0 * HOUR) {
                    town.step(&mut world);
                }
                for letter in town.letters(world.graph(), world.tick()) {
                    assert!(!letter.said().is_empty());
                }
                for thanks in town.thanks(world.tick()) {
                    assert!(!thanks.said().is_empty());
                }
                // A writer got to work, and their drive was counted.
                answered += usize::from(town.thanks.iter().any(|thanks| thanks.at > saved));
            }
        }
        assert!(errors > 0 && games > 0, "{errors} errors, {games} games");
        assert!(answered > 0);
    }
}
