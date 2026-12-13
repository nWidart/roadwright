//! The road budget in a save: the metres, whether roads are free, and how
//! the last day went, with its through traffic.

use super::{Accounts, Budget, Crossings, Day};
use crate::save::saved;
use crate::save::{LoadError, Reader, Saved};

saved!(Crossings {
    all,
    in_good_time,
    in_fair_time
});
saved!(Day {
    day,
    workers,
    on_time,
    earned,
    crossings,
    toll
});
saved!(Budget {
    metres,
    free,
    last_day,
    accounts
});

impl Saved for Accounts {
    fn write(&self, out: &mut Vec<u8>) {
        self.today.write(out);
        self.last.write(out);
        self.days.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        if from.version < 20 {
            return Ok(Self::default());
        }
        Ok(Self {
            today: Saved::read(from)?,
            last: Saved::read(from)?,
            days: if from.version < crate::save::CITY_ACCOUNTS {
                Default::default()
            } else {
                Saved::read(from)?
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::Crossings;
    use super::super::tests::{build, paying_world};
    use crate::save::{load, save};
    use crate::town::Town;
    use crate::world::World;

    /// A world where roads cost metres, with 100 m of street built out of
    /// 150 m and a day paid, with a toll for three crossings.
    fn spent_and_paid() -> World {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).expect("the budget covers it");
        world
            .budget_mut()
            .end_day(1, 4, 3, Crossings::count([1.2, 1.8, 2.5]));
        world
    }

    fn loaded(world: &World) -> World {
        load(&save(world, &Town::new())).expect("a save loads").0
    }

    #[test]
    fn the_metres_the_switch_and_the_last_day_are_there_after_a_load() {
        let world = spent_and_paid();
        let loaded = loaded(&world);
        let budget = loaded.budget();
        let day = budget.last_day().expect("a day has ended");
        assert_eq!((day.day, day.workers, day.on_time), (1, 4, 3));
        assert!(day.earned > 0);
        assert_eq!(day.crossings, Crossings::count([1.2, 1.8, 2.5]));
        assert_eq!(day.toll, 3);
        assert_eq!(budget.metres(), 50 + day.earned as i32);
        assert!(!budget.is_free());
        assert_eq!(budget, world.budget());
    }

    #[test]
    fn a_save_made_with_free_build_on_loads_with_it_on_and_one_with_it_off_with_it_off() {
        for free in [true, false] {
            let mut world = spent_and_paid();
            world.budget_mut().set_free(free);
            let loaded = loaded(&world);
            assert_eq!(loaded.budget().is_free(), free);
            assert_eq!(loaded.budget().metres(), world.budget().metres());
        }
    }

    #[test]
    fn a_build_that_the_budget_refused_before_a_save_is_refused_after_the_load() {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).expect("the budget covers it");
        assert!(build(&mut world, (0.0, 50.0), (100.0, 50.0)).is_none());

        let mut loaded = loaded(&world);
        let roads = loaded.graph().live_segments().count();
        assert!(build(&mut loaded, (0.0, 50.0), (100.0, 50.0)).is_none());
        assert_eq!(loaded.budget().metres(), 50);
        assert_eq!(loaded.graph().live_segments().count(), roads);
        // A shorter street, that the metres left do cover, is built.
        assert!(build(&mut loaded, (0.0, 50.0), (40.0, 50.0)).is_some());
        assert_eq!(loaded.budget().metres(), 10);
        // What the first road cost is not there to give back: undo takes
        // back the new street only.
        assert!(loaded.undo() && !loaded.undo());
        assert_eq!(loaded.budget().metres(), 50);
    }
}
