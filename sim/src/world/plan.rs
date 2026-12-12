//! A second copy of the game can run a few steps ahead in a worker.
//! It sends just the expensive choices, in the order the drivers make
//! them. The page still owns the clock, editor, undo history and saves.
//! These messages are private to two copies of the same running build.

use super::{Decision, World};
use crate::route::Way;
use crate::save::{Reader, Saved, saved};
use crate::town::Town;
use hecs::Entity;

saved!(Way { edges, start, stop });
#[cfg(not(test))]
saved!(Decision {
    accel,
    hold,
    patience,
    change,
    goes_round,
    enters_without_room
});
#[cfg(test)]
saved!(Decision {
    accel,
    hold,
    patience,
    change,
    goes_round,
    enters_without_room,
    takes_priority
});

pub(crate) enum Plan<'a> {
    Local,
    Record(&'a mut Vec<u8>),
    Follow(Reader<'a>),
}

impl Plan<'_> {
    pub(crate) fn choose<T: Saved>(&mut self, driver: Entity, local: impl FnOnce() -> T) -> T {
        match self {
            Self::Local => local(),
            Self::Record(bytes) => {
                let choice = local();
                driver.write(bytes);
                choice.write(bytes);
                choice
            }
            Self::Follow(input) => {
                if Entity::read(input) == Ok(driver)
                    && let Ok(choice) = T::read(input)
                {
                    return choice;
                }
                // Never give the next driver's choice to this one.
                *self = Self::Local;
                local()
            }
        }
    }
}

impl Town {
    /// Advance the worker's town by one step and record the decisions.
    pub fn plan_step(&mut self, world: &mut World) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(world.vehicle_count() * 14 + 64);
        world.tick().write(&mut bytes);
        self.step_with(world, &mut Plan::Record(&mut bytes));
        bytes
    }

    /// The caller checks that the player hasn't changed the town since
    /// sending it to the worker. A late reply can't advance the clock.
    pub fn follow_step(&mut self, world: &mut World, bytes: &[u8]) -> bool {
        let mut input = Reader::current(bytes);
        if u64::read(&mut input) != Ok(world.tick()) {
            return false;
        }
        self.step_with(world, &mut Plan::Follow(input));
        true
    }
}
