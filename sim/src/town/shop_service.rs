//! Count the staff and customers at the door, both when choosing a shop
//! and when arriving. A shift ending never cuts a visit short.
use super::{Entity, HashMap, Model, Person, Place, Town};

#[derive(Default, Copy, Clone)]
pub(super) struct Inside {
    pub staff: u32,
    pub customers: u32,
}

// Keep at least 70% of the seats between shifts. Round the
// remaining share to the nearest seat as workers arrive.
pub(super) fn capacity(model: Model, staff: u32) -> u32 {
    let spec = model.spec();
    let jobs = spec.places.max(1);
    let extra = spec.shoppers * 3 / 10;
    spec.shoppers - extra + (extra * staff.min(jobs) + jobs / 2) / jobs
}

impl Inside {
    fn count(&mut self, town: &Town, p: &Person, at: Entity, generated: bool) {
        if !generated {
            self.customers += 1;
        } else if p.held.is_none() {
            if p.work == Some(at) {
                self.staff += u32::from(town.working_at(p) == Some(at));
            } else {
                self.customers += 1;
            }
        }
    }

    pub fn limit(self, model: Model, generated: bool) -> u32 {
        if generated {
            capacity(model, self.staff)
        } else {
            model.spec().shoppers
        }
    }

    pub fn has_room(self, model: Model, generated: bool) -> bool {
        self.customers < self.limit(model, generated)
    }
}

impl Town {
    /// One pass over residents for all the shops on a shortlist.
    pub(super) fn shops_with_room(&self) -> impl Fn(Entity, Model) -> bool + use<> {
        let mut counts = HashMap::<Entity, Inside>::new();
        let generated = self.generated_play();
        for p in self.entities.query::<&Person>().iter() {
            if let Place::At(at) = p.place {
                counts.entry(at).or_default().count(self, p, at, generated);
            }
        }
        move |shop, model| {
            counts
                .get(&shop)
                .copied()
                .unwrap_or_default()
                .has_room(model, generated)
        }
    }

    pub(super) fn inside_shop(&self, shop: Entity) -> Inside {
        let mut inside = Inside::default();
        let generated = self.generated_play();
        for p in self.entities.query::<&Person>().iter() {
            if matches!(p.place, Place::At(at) if at == shop) {
                inside.count(self, p, shop, generated);
            }
        }
        inside
    }
}
