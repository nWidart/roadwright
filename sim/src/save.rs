//! Writing a whole game out to bytes, and reading it back.
//!
//! A save holds what makes a game run on the same after a load: the land,
//! the roads, the lights and signs, the traffic, the town, and what each
//! driver remembers. A loaded game steps exactly as the saved one would
//! have, to the bit.
//!
//! The bytes are the version, then a checksum of all that follows, then the
//! world and the town. Whole numbers take as few bytes as they need, seven
//! bits to a byte with the low bits first. A number with a fraction takes
//! four bytes, bit for bit, and so do the metres of the road budget, which
//! are a whole number that can be below zero. A list is how many things it
//! holds, then each of them. A table is written in the order of its keys,
//! so that the same game always gives the same bytes.
//!
//! Only what cannot be worked out again is written. The land is: a later
//! version of the game may make another country up from the same seed, and
//! a save has to keep its own. Lanes and junctions are not: `Graph` builds
//! them again from the roads, with the code that built them first.
//!
//! Entities keep their handles, so that everything that names one, in the
//! world or in the town, still names the same one: the driver of a
//! vehicle, a person's home and work. Each world gets its entities back in
//! the order it held them, and its free handles in the order it would give
//! them out, so that a loaded game also gives new entities the handles the
//! saved one would have.
//!
//! Left out, as a loaded game starts without them:
//!
//! - What can be undone and redone, of roads and of buildings. After a
//!   load there is nothing to undo. What each change to the roads cost
//!   goes with it: the budget in the save has paid for them all, and with
//!   nothing to undo there is nothing to give back.
//! - Scratch space for one step.
//! - How drivers follow and change lanes (`IdmParams`, `MobilParams`):
//!   nothing changes them yet.
//!
//! A road that was taken away stays in the save, as it stays in the graph:
//! lanes are numbered in the order built, and what drivers remember goes
//! by those numbers.
//!
//! What a module keeps to itself is written by a `save` module under it,
//! such as `town/save.rs`. A struct is read back field by field with every
//! field named, so a new field does not compile until it is saved too, or
//! left out on purpose. Change `VERSION` with every change to the bytes,
//! and have `Reader::version` tell the old bytes from the new.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::hash::Hash;

use glam::Vec2;
use hecs::Entity;

use crate::town::Town;
use crate::world::World;

/// The version of the bytes that `save` writes. `load` reads it and every
/// version back to `OLDEST`.
pub const VERSION: u32 = 31;
/// Completed two-block commutes for the opening mission.
const TWO_BLOCK_COMMUTES: u32 = 31;
/// Work already done on the next freight load.
pub(crate) const PRODUCTION: u32 = 30;
/// Trip purpose, shopping boardings and visits by bus.
pub(crate) const BUS_SHOPPING: u32 = 29;
/// Frozen bus comparisons, missed connections and commute thank-you modes.
pub(crate) const BUS_COMMUTES: u32 = 28;
/// The first version with rolling traffic exposure and service evidence.
pub(crate) const EXPOSURE: u32 = 27;
/// The first version with land advances and legacy mine permits.
pub(crate) const LAND: u32 = 26;
/// The first version that remembers where the player took lights down.
pub(crate) const LIGHTS_TAKEN_DOWN: u32 = 25;
/// The first version with daily financial statements.
pub(crate) const CITY_ACCOUNTS: u32 = 23;
/// The first version with bus schedules and hourly ridership.
pub(crate) const BUS_SCHEDULES: u32 = 22;
/// The first version with reserved kerb lanes.
pub(crate) const BUS_LANES: u32 = 21;
/// The first version with explicit yield signs at ordinary merges.
pub(crate) const MERGE_SIGNS: u32 = 12;
/// Routes keep their driveway and whose turn it is at a lane drop.
pub(crate) const DRIVEWAYS: u32 = 11;
/// The oldest version that `load` reads.
const OLDEST: u32 = 8;
/// The first version with priority roads. A save from before gets the
/// priority roads and yield signs the road tool would have put up (see
/// `World::sign_every_junction`), so that its town flows as it did.
pub(crate) const PRIORITY_ROADS: u32 = 9;
/// How many bytes come before the game: the version and the checksum.
pub(crate) const HEADER: usize = 12;

/// Why bytes could not be read back as a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// They were written by a version of the game that this one cannot
    /// read.
    Version(u32),
    /// They were cut short, or changed since they were written.
    Damaged,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Version(version) => write!(
                f,
                "This save is from version {version} of the game, and this is version {VERSION}."
            ),
            LoadError::Damaged => f.write_str("This save is damaged."),
        }
    }
}

impl std::error::Error for LoadError {}

/// The whole game as bytes, for `load` to read back.
pub fn save(world: &World, town: &Town) -> Vec<u8> {
    let mut bytes = vec![0; HEADER];
    world.write(&mut bytes);
    town.write(&mut bytes);
    // Only the opening mission uses this evidence. Keep the optional list
    // separate so later levels need no extra scan or bytes per resident.
    if town.level() == 1 {
        let mut crossed: Vec<_> = town
            .entities()
            .query::<(Entity, &crate::town::Person)>()
            .iter()
            .filter_map(|(id, person)| person.drove_across_blocks.then_some(id))
            .collect();
        if !crossed.is_empty() {
            crossed.sort_unstable();
            crossed.write(&mut bytes);
        }
    }
    let sum = checksum(&bytes[HEADER..]);
    bytes[..4].copy_from_slice(&VERSION.to_le_bytes());
    bytes[4..HEADER].copy_from_slice(&sum.to_le_bytes());
    bytes
}

/// The game that `save` wrote out as `bytes`.
///
/// It gives an error, and does not panic, for bytes of a version it cannot
/// read and for bytes that were cut short or changed by accident: the
/// checksum catches those. Behind the checksum it checks only what it needs to put
/// the game together: that the roads are roads and that each entity has
/// a handle of its own.
///
/// It does not check that the game makes sense in itself: that a route or
/// a queue names lanes and vehicles that are there, that a person's home
/// is a building, or that a phase of the lights names lanes of its
/// junction. Bytes changed on purpose and given a checksum to match can so
/// load as a game that panics on a later step.
pub fn load(bytes: &[u8]) -> Result<(World, Town), LoadError> {
    let mut from = Reader::current(bytes);
    let version = u32::from_le_bytes(from.take()?);
    if !(OLDEST..=VERSION).contains(&version) {
        return Err(LoadError::Version(version));
    }
    from.version = version;
    if u64::from_le_bytes(from.take()?) != checksum(from.bytes) {
        return Err(LoadError::Damaged);
    }
    let (mut world, mut town) = (World::read(&mut from)?, Town::read(&mut from)?);
    if version >= TWO_BLOCK_COMMUTES && !from.bytes.is_empty() {
        for id in Vec::<Entity>::read(&mut from)? {
            let mut person = town
                .entities()
                .get::<&mut crate::town::Person>(id)
                .map_err(|_| LoadError::Damaged)?;
            person.drove_across_blocks = true;
        }
    }
    check(from.bytes.is_empty())?;
    if version < LAND {
        town.legacy_land(world.graph());
    }
    check(town.letters_make_sense(world.tick()))?;
    check(town.exposure_makes_sense(&world))?;
    check(town.shifts_make_sense())?;
    town.staff_tick = world.tick();
    town.restore_loads(&world);
    if version < 19 {
        town.start_bus_history(world.tick());
    }
    if version < 20 {
        town.inherit_fleet(world.tick());
    }
    check(town.transit_makes_sense(&world))?;
    check(town.gates_make_sense())?;
    check(town.through_makes_sense(&world))?;
    town.restore_gate_exits(&world);
    town.repair_legacy_doors(world.graph());
    if version < 24 {
        town.look_round(world.graph());
    }
    if version < DRIVEWAYS {
        town.restore_driveways(&mut world);
    }
    Ok((world, town))
}

/// A number that is another one when any one of `bytes` is (FNV-1a).
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, &byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Something that is written into a save and read back.
pub(crate) trait Saved: Sized {
    fn write(&self, out: &mut Vec<u8>);
    fn read(from: &mut Reader) -> Result<Self, LoadError>;
}

/// The bytes of a save that are still to be read, and the version they
/// were written by.
pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    pub(crate) version: u32,
}

impl<'a> Reader<'a> {
    pub(crate) fn current(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            version: VERSION,
        }
    }

    /// The next `N` bytes.
    fn take<const N: usize>(&mut self) -> Result<[u8; N], LoadError> {
        let (taken, rest) = self.bytes.split_first_chunk().ok_or(LoadError::Damaged)?;
        self.bytes = rest;
        Ok(*taken)
    }
}

/// Saves a struct as its fields, in the order given. Every field has to be
/// named.
macro_rules! saved {
    ($type:ty { $($field:ident),+ $(,)? } $(default { $($default:ident),+ })?) => {
        impl $crate::save::Saved for $type {
            fn write(&self, out: &mut Vec<u8>) {
                $($crate::save::Saved::write(&self.$field, out);)+
            }

            fn read(from: &mut $crate::save::Reader) -> Result<Self, $crate::save::LoadError> {
                Ok(Self {
                    $($field: $crate::save::Saved::read(from)?,)+
                    $($($default: Default::default(),)+)?
                })
            }
        }
    };
}
pub(crate) use saved;

/// Saves a struct that wraps one thing as that thing.
macro_rules! saved_as_inside {
    ($($type:ty),+) => {
        $(impl $crate::save::Saved for $type {
            fn write(&self, out: &mut Vec<u8>) {
                $crate::save::Saved::write(&self.0, out);
            }

            fn read(from: &mut $crate::save::Reader) -> Result<Self, $crate::save::LoadError> {
                Ok(Self($crate::save::Saved::read(from)?))
            }
        })+
    };
}
pub(crate) use saved_as_inside;

/// Saves an enum whose variants hold nothing as the place of the variant
/// in the list given. The list keeps its order from one version of the
/// bytes to the next.
macro_rules! saved_as_choice {
    ($type:ty: $all:expr) => {
        impl $crate::save::Saved for $type {
            fn write(&self, out: &mut Vec<u8>) {
                let place = $all.iter().position(|choice| choice == self);
                let place = place.expect("every variant is in the list") as u8;
                $crate::save::Saved::write(&place, out);
            }

            fn read(from: &mut $crate::save::Reader) -> Result<Self, $crate::save::LoadError> {
                let place: u8 = $crate::save::Saved::read(from)?;
                let choice = $all.get(usize::from(place)).copied();
                choice.ok_or($crate::save::LoadError::Damaged)
            }
        }
    };
}
pub(crate) use saved_as_choice;

impl Saved for u8 {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(*self);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(from.take::<1>()?[0])
    }
}

impl Saved for i8 {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(*self as u8);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(u8::read(from)? as i8)
    }
}

impl Saved for i32 {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.to_le_bytes());
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(i32::from_le_bytes(from.take()?))
    }
}

impl Saved for bool {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        match u8::read(from)? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(LoadError::Damaged),
        }
    }
}

impl Saved for u64 {
    fn write(&self, out: &mut Vec<u8>) {
        let mut left = *self;
        while left >= 0x80 {
            out.push(left as u8 | 0x80);
            left >>= 7;
        }
        out.push(left as u8);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let mut number = 0;
        for shift in (0..u64::BITS).step_by(7) {
            let byte = u8::read(from)?;
            number |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Ok(number);
            }
        }
        Err(LoadError::Damaged)
    }
}

impl Saved for u32 {
    fn write(&self, out: &mut Vec<u8>) {
        u64::from(*self).write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        u64::read(from)?.try_into().or(Err(LoadError::Damaged))
    }
}

impl Saved for usize {
    fn write(&self, out: &mut Vec<u8>) {
        (*self as u64).write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        u64::read(from)?.try_into().or(Err(LoadError::Damaged))
    }
}

impl Saved for f32 {
    fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.to_bits().to_le_bytes());
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(f32::from_bits(u32::from_le_bytes(from.take()?)))
    }
}

impl Saved for Vec2 {
    fn write(&self, out: &mut Vec<u8>) {
        (self.x, self.y).write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Vec2::new(Saved::read(from)?, Saved::read(from)?))
    }
}

/// A handle as the two halves of its bits: both are small numbers, and
/// take a byte or two each.
impl Saved for Entity {
    fn write(&self, out: &mut Vec<u8>) {
        let bits = self.to_bits().get();
        (bits as u32, (bits >> 32) as u32).write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let (low, high) = <(u32, u32)>::read(from)?;
        Entity::from_bits(u64::from(high) << 32 | u64::from(low)).ok_or(LoadError::Damaged)
    }
}

impl<T: Saved> Saved for Option<T> {
    fn write(&self, out: &mut Vec<u8>) {
        self.is_some().write(out);
        if let Some(inside) = self {
            inside.write(out);
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(match bool::read(from)? {
            true => Some(T::read(from)?),
            false => None,
        })
    }
}

impl<T: Saved, const N: usize> Saved for [T; N] {
    fn write(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|item| item.write(out));
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let items: Vec<T> = (0..N).map(|_| T::read(from)).collect::<Result<_, _>>()?;
        items.try_into().or(Err(LoadError::Damaged))
    }
}

macro_rules! saved_tuple {
    ($($part:ident)+) => {
        impl<$($part: Saved),+> Saved for ($($part,)+) {
            #[allow(non_snake_case)]
            fn write(&self, out: &mut Vec<u8>) {
                let ($($part,)+) = self;
                $($part.write(out);)+
            }

            fn read(from: &mut Reader) -> Result<Self, LoadError> {
                Ok(($($part::read(from)?,)+))
            }
        }
    };
}
saved_tuple!(A B);
saved_tuple!(A B C);
saved_tuple!(A B C D E);

/// Writes how many `items` there are, then each of them.
fn write_all<'a, T: Saved + 'a>(items: impl ExactSizeIterator<Item = &'a T>, out: &mut Vec<u8>) {
    items.len().write(out);
    items.for_each(|item| item.write(out));
}

impl<T: Saved> Saved for Vec<T> {
    fn write(&self, out: &mut Vec<u8>) {
        write_all(self.iter(), out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let count = usize::read(from)?;
        // Each thing takes a byte at least, so damaged bytes cannot ask
        // for more room than they are long.
        let mut items = Vec::with_capacity(count.min(from.bytes.len()));
        for _ in 0..count {
            items.push(T::read(from)?);
        }
        Ok(items)
    }
}

impl<T: Saved> Saved for VecDeque<T> {
    fn write(&self, out: &mut Vec<u8>) {
        write_all(self.iter(), out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Vec::read(from).map(VecDeque::from)
    }
}

/// A table, in the order of its keys.
impl<K: Saved + Ord + Hash, V: Saved> Saved for HashMap<K, V> {
    fn write(&self, out: &mut Vec<u8>) {
        let mut pairs: Vec<(&K, &V)> = self.iter().collect();
        pairs.sort_by_key(|&(key, _)| key);
        pairs.len().write(out);
        for (key, value) in pairs {
            key.write(out);
            value.write(out);
        }
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Vec::read(from).map(HashMap::from_iter)
    }
}

/// A set, in order.
impl<T: Saved + Ord + Hash> Saved for HashSet<T> {
    fn write(&self, out: &mut Vec<u8>) {
        let mut items: Vec<&T> = self.iter().collect();
        items.sort();
        write_all(items.into_iter(), out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Vec::read(from).map(HashSet::from_iter)
    }
}

/// An error unless the bytes read so far make `sense`.
pub(crate) fn check(sense: bool) -> Result<(), LoadError> {
    sense.then_some(()).ok_or(LoadError::Damaged)
}

/// Checks that the handles of one world's entities, those `alive` and
/// those `free` to be given out again, are ones that a world gives out:
/// numbered from 0, none left out and none twice. Others would have the
/// world make room for every number up to the highest.
pub(crate) fn check_handles(
    alive: impl Iterator<Item = Entity>,
    free: &[Entity],
) -> Result<(), LoadError> {
    let handles: Vec<Entity> = alive.chain(free.iter().copied()).collect();
    let mut seen = vec![false; handles.len()];
    for handle in handles {
        let seen = seen.get_mut(handle.id() as usize);
        if std::mem::replace(seen.ok_or(LoadError::Damaged)?, true) {
            return Err(LoadError::Damaged);
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use glam::Vec2;
    use hecs::Entity;

    use super::*;
    use crate::budget::Budget;
    use crate::controls::Sign;
    use crate::curve::Bezier;
    use crate::editor;
    use crate::graph::{EdgeId, Graph, Lanes, NodeId};
    use crate::lanes::Arrows;
    use crate::maps::{self, DEMO_STREET_SPEED};
    use crate::route::Door;
    use crate::terrain::Terrain;
    use crate::town::{
        self, Building, DAY, Gate, Growth, Kind, NewRoad, OpenLetter, Person, Summary, Thanks,
    };
    use crate::vehicle::{Motion, Route};
    use crate::world::{Arrival, DT};

    /// Takes out of the bytes of a save of `world` the lights that the
    /// player took down, which older saves did not have: the last of the
    /// controls, an empty set in these fixtures.
    pub(crate) fn without_lights_taken_down(world: &World, bytes: &mut Vec<u8>) {
        let mut before = Vec::new();
        world.graph().write(&mut before);
        world.controls().write(&mut before);
        assert_eq!(bytes.remove(HEADER + before.len() - 1), 0);
    }

    // Before version 20 the world ended just before the daily accounts.
    pub(crate) fn legacy_world(world: &World) -> Vec<u8> {
        let mut prefix = vec![0; HEADER];
        world.write(&mut prefix);
        without_lights_taken_down(world, &mut prefix);
        let mut accounts = Vec::new();
        world.budget().accounts.write(&mut accounts);
        assert!(prefix.ends_with(&accounts));
        prefix.truncate(prefix.len() - accounts.len());
        prefix
    }

    pub(crate) fn before_land(world: &World, town: &Town) -> Vec<u8> {
        let mut bytes = save(world, town);
        town.strip_land(&mut bytes);
        as_version(&bytes, LAND - 1)
    }

    pub(crate) fn before_buses(world: &World, town: &Town) -> Vec<u8> {
        let mut bytes = save(world, town);
        town.strip_fleet(world, &mut bytes, true);
        let prefix = legacy_world(world);
        assert!(town.scenario_name().is_empty());
        assert_eq!(
            bytes
                .drain(prefix.len() + 1..prefix.len() + 3)
                .collect::<Vec<_>>(),
            [0, 0]
        );
        bytes
    }

    pub(crate) fn remove_scenario_flag(world: &World, bytes: &mut Vec<u8>) {
        // Before scenarios, the town did not start with a scenario flag.
        assert_eq!(bytes.remove(legacy_world(world).len()), 0);
    }

    /// `bytes` as written by `version` of the game, with the checksum to
    /// match.
    pub(crate) fn as_version(bytes: &[u8], version: u32) -> Vec<u8> {
        let mut bytes = bytes.to_vec();
        bytes[..4].copy_from_slice(&version.to_le_bytes());
        let sum = checksum(&bytes[HEADER..]);
        bytes[4..HEADER].copy_from_slice(&sum.to_le_bytes());
        bytes
    }

    /// The steps in `seconds`.
    fn steps(seconds: f32) -> u64 {
        (seconds / DT) as u64
    }

    fn run(world: &mut World, town: &mut Town, seconds: f32) {
        for _ in 0..steps(seconds) {
            town.step(world);
        }
    }

    /// Where a vehicle is: its lane, how far along its route that is, and
    /// its place, speed and shift to the bit.
    type Car = (Entity, EdgeId, usize, [u32; 3]);

    /// The open letters from residents, and the thanks for those answered.
    type Letters = (Vec<OpenLetter>, Vec<Thanks>);

    /// What two games that run the same have the same: the town in
    /// figures, the step, each vehicle with where it is, the road budget
    /// with what the last day paid, and the letters.
    fn state(world: &World, town: &Town) -> (Summary, u64, usize, Vec<Car>, Budget, Letters) {
        let mut vehicles = world.entities().query::<(Entity, &Route, &Motion)>();
        let cars = (vehicles.iter())
            .map(|(id, route, motion)| {
                let place = [motion.pos, motion.speed, motion.shift].map(f32::to_bits);
                (id, route.edge(), route.leg, place)
            })
            .collect();
        (
            town.summary(world),
            world.tick(),
            world.vehicle_count(),
            cars,
            *world.budget(),
            (
                town.letters(world.graph(), world.tick()),
                town.thanks(world.tick()),
            ),
        )
    }

    /// What a game shows of itself that `state` leaves out, and that no
    /// step goes by: nothing here may be lost in a save either.
    #[derive(Debug, PartialEq)]
    struct Shown {
        /// The time lost on each lane and the flow of cars out of it.
        lanes: Vec<(f32, f32)>,
        hardest_braking: f32,
        entries_without_room: u32,
        arrivals: Vec<Arrival>,
        road_changes: u32,
        trees: Vec<(Vec2, f32)>,
        building_changes: u32,
        homes_grown: (u32, Vec2),
        growth: Growth,
        new_roads: Vec<NewRoad>,
        longest_wait: f32,
        /// What the game says of each building.
        buildings: Vec<(Entity, Option<String>)>,
        /// Each person's name, and what the game says of them: where they
        /// are, their last trip and their mood.
        people: Vec<(Entity, &'static str, Option<String>)>,
        /// Each gate, with the town it leads to and its door.
        gates: Vec<(Gate, &'static str, Option<Door>)>,
    }

    fn shown(world: &World, town: &Town) -> Shown {
        let graph = world.graph();
        let mut buildings = town.entities().query::<(Entity, &Building)>();
        let mut people = town.entities().query::<(Entity, &Person)>();
        Shown {
            lanes: (0..graph.edge_count() as u32)
                .map(|lane| (world.delay(EdgeId(lane)), world.flow(EdgeId(lane))))
                .collect(),
            hardest_braking: world.hardest_braking(),
            entries_without_room: world.entries_without_room(),
            arrivals: world.arrivals().to_vec(),
            road_changes: world.road_changes(),
            trees: (graph.terrain().trees.iter())
                .map(|tree| (tree.pos, tree.size))
                .collect(),
            building_changes: town.building_changes(),
            homes_grown: town.homes_grown(),
            growth: town.growth(),
            new_roads: town.new_roads(graph, world.tick()),
            longest_wait: town.longest_wait_to_pull_out(world.tick()),
            buildings: (buildings.iter())
                .map(|(id, _)| (id, town.describe_building(world, id)))
                .collect(),
            people: (people.iter())
                .map(|(id, person)| (id, person.name(), town.describe(world, id)))
                .collect(),
            gates: (town.gates().iter())
                .map(|gate| (*gate, gate.name(), gate.door(graph)))
                .collect(),
        }
    }

    /// Steps a game and its copy for `seconds`, and checks after each step
    /// that they are the same, and at the end that they show the same.
    fn run_both(game: &mut (World, Town), copy: &mut (World, Town), seconds: f32) {
        for _ in 0..steps(seconds) {
            game.1.step(&mut game.0);
            copy.1.step(&mut copy.0);
            let tick = game.0.tick();
            assert_eq!(
                state(&game.0, &game.1),
                state(&copy.0, &copy.1),
                "step {tick}"
            );
        }
        assert_eq!(shown(&game.0, &game.1), shown(&copy.0, &copy.1));
    }

    /// The game after `seconds`, and then some if need be for cars to be
    /// on the road and one to have just arrived.
    fn played(mut world: World, mut town: Town, seconds: f32) -> (World, Town) {
        run(&mut world, &mut town, seconds);
        while world.vehicle_count() < 2 || world.arrivals().is_empty() {
            town.step(&mut world);
        }
        (world, town)
    }

    /// Saves a game, and checks that the game read back is the same and
    /// runs on the same as the one that was never saved, for `seconds`.
    /// Gives the game that was read back, as it is after that.
    pub(crate) fn runs_on_the_same(mut game: (World, Town), seconds: f32) -> (World, Town) {
        let bytes = save(&game.0, &game.1);
        let mut copy = load(&bytes).expect("a save loads");
        assert_eq!(save(&copy.0, &copy.1), bytes);
        assert_eq!(junctions(&game.0), junctions(&copy.0));
        assert_eq!(state(&game.0, &game.1), state(&copy.0, &copy.1));
        assert_eq!(shown(&game.0, &game.1), shown(&copy.0, &copy.1));
        run_both(&mut game, &mut copy, seconds);
        copy
    }

    /// `bytes` with one of them changed, and the checksum that then goes
    /// with them: damage that the checksum does not catch.
    pub(crate) fn damaged(bytes: &[u8], at: usize, flip: u8) -> Vec<u8> {
        let mut damaged = bytes.to_vec();
        damaged[at] ^= flip;
        let sum = checksum(&damaged[HEADER..]);
        damaged[4..HEADER].copy_from_slice(&sum.to_le_bytes());
        damaged
    }

    /// A live lane with where it leaves and reaches its junctions, and
    /// each turn from its end with its length and speed.
    type Lane = (EdgeId, f32, f32, Vec<(EdgeId, f32, f32)>);

    /// The junctions as they are built: every live lane, and the lanes out
    /// of and in to every live node, in the order the node holds them.
    fn junctions(world: &World) -> (Vec<Lane>, Vec<[Vec<EdgeId>; 2]>) {
        let graph = world.graph();
        let lanes = (0..graph.edge_count() as u32)
            .map(EdgeId)
            .filter(|&lane| graph.edge_is_live(lane))
            .map(|lane| {
                let turns = (graph.turns(lane).iter())
                    .map(|turn| (turn.exit, turn.length, turn.speed))
                    .collect();
                let edge = graph.edge(lane);
                (lane, edge.lane_start(), edge.lane_end(), turns)
            })
            .collect();
        let nodes = (graph.live_nodes())
            .map(|node| {
                [
                    graph.out_edges(node).to_vec(),
                    graph.in_edges(node).to_vec(),
                ]
            })
            .collect();
        (lanes, nodes)
    }

    fn populate(world: &mut World, town: &mut Town) {
        world.terrain_mut().tiles.unlock_all();
        town.set_deck_enabled(false);
        let graph = world.graph();
        let segs: Vec<_> = graph.live_segments().collect();
        let models = [
            crate::catalogue::Model::SmallResidential,
            crate::catalogue::Model::SmallResidential,
            crate::catalogue::Model::SmallOffice,
            crate::catalogue::Model::SmallOffice,
            crate::catalogue::Model::SmallCommercial,
        ];
        for (idx, model) in models.into_iter().enumerate() {
            let mut placed = false;
            'search: for &seg in segs.iter().cycle().skip(idx % segs.len()).take(segs.len()) {
                let road = &graph.segment(seg).centre;
                let len = road.length();
                for frac in [0.25, 0.5, 0.75, 0.35, 0.65] {
                    let pt = road.point_at(len * frac);
                    let dir = road.direction_at(len * frac);
                    let side = Vec2::new(-dir.y, dir.x);
                    for sign in [1.0, -1.0] {
                        let cand = pt + side * (sign * 20.0);
                        if let Some(site) = town.site_near(graph, cand, model)
                            && town.place(graph, site).is_ok()
                        {
                            placed = true;
                            break 'search;
                        }
                    }
                }
            }
            assert!(placed, "could not place {model:?}");
        }
        town.end_stroke();
        town.settle(world.graph(), 12);
    }

    fn hamlet() -> (World, Town) {
        let mut world = World::new(maps::hamlet_with_lanes());
        let mut town = town::hamlet();
        populate(&mut world, &mut town);
        (world, town)
    }

    /// The hamlet after a day and a half, with cars on the road.
    fn played_hamlet() -> (World, Town) {
        let (world, town) = hamlet();
        played(world, town, 1.5 * DAY)
    }

    #[test]
    fn a_saved_and_loaded_hamlet_runs_on_the_same_as_one_that_was_not() {
        runs_on_the_same(played_hamlet(), 1.2 * DAY);
    }

    #[test]
    fn a_saved_and_loaded_made_up_map_runs_on_the_same_as_one_that_was_not() {
        for seed in [3, 8] {
            let (graph, mut town) = maps::made_up_with_lanes(seed);
            let mut world = World::new(graph);
            populate(&mut world, &mut town);
            runs_on_the_same(played(world, town, 0.8 * DAY), 1.2 * DAY);
        }
    }

    /// The demo town is busy, with queues at its junctions. Here with
    /// lights, signs, arrows and connections set by hand, a road taken
    /// away, a change taken back and a home pulled down.
    #[test]
    fn a_saved_and_loaded_busy_town_with_junctions_set_by_hand_runs_on_the_same() {
        let mut world = World::new(maps::demo_country());
        let town = town::demo(world.graph());
        let node = |col, row| maps::demo_node(col, row);
        world.set_lights(node(2, 2), true, 0.0);
        world.add_phase(node(2, 2));
        world.set_lights(node(3, 3), true, 0.0);
        world.set_phase_green(node(3, 3), 0, 20.0);
        let road = world.graph().segments_at(node(1, 1))[0];
        (world.controls_mut()).set_sign(node(1, 1), road, Some(Sign::Stop));
        let lane = world.graph().in_edges(node(4, 2))[0];
        world.set_arrows(lane, Some(Arrows::AHEAD));
        let (entry, exit) = {
            let graph = world.graph();
            let entry = graph.in_edges(node(2, 4))[0];
            (entry, graph.turns(entry)[0].exit)
        };
        assert!(world.connect(entry, exit, false));
        // A road goes, another goes and comes back: the roads now hold
        // dead pieces, and their lanes are no longer in the order built.
        let gone = world.graph().segments_at(node(4, 4))[0];
        world.edit(|graph| (editor::demolish(graph, gone), ()));
        let back = world.graph().segments_at(node(1, 3))[0];
        world.edit(|graph| (editor::demolish(graph, back), ()));
        assert!(world.undo());
        let (world, mut town) = played(world, town, 0.3 * DAY);
        // A home comes down and those in it leave, so that the town has
        // handles free to give out again, as the world has from cars that
        // have arrived.
        let home = {
            let mut buildings = town.entities().query::<(Entity, &Building)>();
            let lived_in =
                |building: &Building| building.kind == Kind::Residential && building.taken > 0;
            let mut homes = buildings.iter().filter(|(_, building)| lived_in(building));
            homes.next().expect("someone lives here").0
        };
        assert!(town.remove(world.graph(), home, world.tick()));
        assert!(town.entities().freelist().len() > 1);
        assert!(world.entities().freelist().len() > 1);
        runs_on_the_same((world, town), 1.2 * DAY);
    }

    #[test]
    fn a_loaded_game_takes_a_road_edit_and_the_town_notices_as_in_one_never_saved() {
        let (world, town) = played_hamlet();
        let bytes = save(&world, &town);
        let mut game = (world, town);
        let mut copy = load(&bytes).expect("a save loads");
        let mut left_alone = load(&bytes).expect("a save loads");

        for (world, town) in [&mut game, &mut copy] {
            // A new road from the end of the lane north, and the lane
            // south, with the cottage on it, taken away.
            let end = world.graph().node(NodeId(4)).pos;
            let piece = Bezier::straight(end, end + Vec2::new(120.0, -40.0));
            let built = world.edit(|graph| {
                let lanes = Lanes::default();
                let edit = editor::build_layout(graph, &[piece], DEMO_STREET_SPEED, lanes);
                (edit.clone(), edit)
            });
            assert!(!built.added_segments.is_empty());
            town.make_room_for_roads(world.graph(), &built, world.tick());
            town.roads_built(world.graph(), &built, world.tick(), false);
            let south = world.graph().live_segments().nth(4).expect("five lanes");
            world.edit(|graph| (editor::demolish(graph, south), ()));
        }
        let new_roads = |(world, town): &(World, Town)| town.new_roads(world.graph(), world.tick());
        assert_eq!(new_roads(&copy).len(), 1);
        assert_eq!(new_roads(&game), new_roads(&copy));

        run_both(&mut game, &mut copy, 1.2 * DAY);
        assert_eq!(new_roads(&game), new_roads(&copy));
        // The edit told: a game loaded from the same bytes and left alone
        // has gone another way.
        run(&mut left_alone.0, &mut left_alone.1, 1.2 * DAY);
        assert_ne!(state(&copy.0, &copy.1), state(&left_alone.0, &left_alone.1));
    }

    /// A save made between a change to the roads and the next step holds
    /// what the town has still to catch up with.
    #[test]
    fn a_game_saved_just_after_a_road_edit_runs_on_the_same() {
        let (mut world, town) = played_hamlet();
        let main_street = world.graph().live_segments().nth(1).expect("five lanes");
        world.edit(|graph| (editor::demolish(graph, main_street), ()));
        let copy = load(&save(&world, &town)).expect("a save loads");
        run_both(&mut (world, town), &mut { copy }, 1.2 * DAY);
    }

    /// A slip road, built with the road tool, and the lane the road gains
    /// beside it: the lanes, the junctions and the turns come back as the
    /// tool left them.
    #[test]
    fn a_slip_road_and_the_lane_beside_it_are_the_same_after_a_load() {
        // A one-way road of two lanes, 600 m along the x axis, and a slip
        // road that leaves it to the right of its traffic.
        let lanes = Lanes::one_way(2);
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(-300.0, 0.0), graph.add_node(300.0, 0.0));
        let line = Bezier::straight(graph.node(west).pos, graph.node(east).pos);
        graph.add_segment_with(west, east, line, DEMO_STREET_SPEED, lanes);
        let mut world = World::new(graph);
        let options = editor::Options {
            reach: 6.0,
            assist: true,
            straight: false,
            lanes: Lanes::one_way(1),
            level: 0,
            flipped: false,
            slip_lane: true,
            hold: None,
        };
        let mut tool = editor::RoadTool::default();
        let beside = Vec2::new(0.0, lanes.kerbs().0 + 1.0);
        tool.click(&mut world, beside, options, DEMO_STREET_SPEED);
        assert!(tool.click(
            &mut world,
            Vec2::new(120.0, 50.0),
            options,
            DEMO_STREET_SPEED
        ));
        let graph = world.graph();
        let added = |road| graph.segment(road).lanes().added;
        assert!(graph.live_segments().any(|road| added(road) > 0));

        runs_on_the_same((world, Town::new()), 60.0);
    }

    #[test]
    fn what_was_set_at_a_junction_is_there_after_a_load() {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        let mut roads = Vec::new();
        for (x, y) in [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)] {
            let end = graph.add_node(x, y);
            let curve = Bezier::straight(Vec2::new(x, y), Vec2::ZERO);
            roads.push(graph.add_segment_with(end, middle, curve, 14.0, Lanes::two_way(2)));
        }
        let far = NodeId(1);
        let mut world = World::new(graph);
        let lane = world.graph().segment(roads[0]).forward[1];
        world.set_arrows(lane, Some(Arrows::LEFT));
        world.set_lights(middle, true, 3.0);
        world.add_phase(middle);
        let added = world.controls().phases(world.graph(), middle).len() - 1;
        world.toggle_lane_in_phase(added, lane);
        world.set_phase_green(middle, 0, 25.0);
        (world.controls_mut()).set_sign(far, roads[0], Some(Sign::Yield));
        assert!(world.controls().phases_by_hand(world.graph(), middle));
        for _ in 0..70 {
            world.step();
        }

        let (loaded, _) = load(&save(&world, &Town::new())).expect("a save loads");
        let (graph, controls) = (loaded.graph(), loaded.controls());
        assert!(controls.phases_by_hand(graph, middle));
        let now = |world: &World| {
            let lights = (world.controls()).lights_now(world.graph(), middle, world.time());
            let lights = lights.expect("lights work here");
            let phases: Vec<_> = (lights.phases.iter())
                .map(|phase| (phase.key, phase.movements.clone(), phase.green))
                .collect();
            (phases, lights.phase, lights.stage, lights.left)
        };
        assert_eq!(now(&loaded), now(&world));
        assert!(!now(&loaded).0[added].1.is_empty());
        assert_eq!(controls.sign_kept(graph, far, roads[0]), Some(Sign::Yield));
        assert_eq!(graph.arrows_set(lane), Some(Arrows::LEFT));
        assert_eq!(junctions(&loaded), junctions(&world));
    }

    #[test]
    fn saving_twice_gives_the_same_bytes_and_so_does_saving_a_loaded_game() {
        let (world, town) = played_hamlet();
        let bytes = save(&world, &town);
        assert_eq!(save(&world, &town), bytes);
        let (world, town) = load(&bytes).expect("a save loads");
        assert_eq!(save(&world, &town), bytes);
    }

    #[test]
    fn bytes_of_another_version_cut_short_or_damaged_give_an_error() {
        let (world, town) = played_hamlet();
        let bytes = save(&world, &town);
        assert!(load(&bytes).is_ok());

        let mut newer = bytes.clone();
        newer[..4].copy_from_slice(&(VERSION + 1).to_le_bytes());
        assert_eq!(load(&newer).err(), Some(LoadError::Version(VERSION + 1)));

        for length in [0, 1, 3, 4, 11, 12, 13, bytes.len() / 2, bytes.len() - 1] {
            assert!(load(&bytes[..length]).is_err(), "cut to {length} bytes");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(load(&longer).err(), Some(LoadError::Damaged));

        // The first bytes one by one, then bytes all through the save.
        for at in (0..64).chain((64..bytes.len()).step_by(7)) {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x10;
            assert!(load(&damaged).is_err(), "byte {at} flipped");
        }
    }

    /// The checksum is the guard against damage. Behind it, the load
    /// itself still does not panic on a save with a byte changed.
    #[test]
    fn damage_that_the_checksum_misses_gives_an_error_or_a_game_and_no_panic() {
        // On flat land with no trees, so that most bytes are roads, cars
        // and people.
        let mut graph = maps::hamlet_with_lanes();
        graph.set_terrain(Terrain::default());
        let mut town = town::hamlet();
        let mut world = World::new(graph);
        populate(&mut world, &mut town);
        let (world, town) = played(world, town, 1.5 * DAY);
        let bytes = save(&world, &town);
        let mut errors = 0;
        for at in HEADER..bytes.len() {
            for flip in [0x01, 0xff] {
                errors += load(&damaged(&bytes, at, flip)).is_err() as u32;
            }
        }
        assert!(errors > 0);
    }
}
