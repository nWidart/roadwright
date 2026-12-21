//! The traffic in a save: the roads, the lights and signs, and every
//! vehicle where it is.
//!
//! Left out: what can be undone with what each change cost, scratch space
//! for a step, and how drivers follow and change lanes, which nothing
//! changes yet.

use super::*;
use crate::save::{LoadError, Reader, Saved, check, check_handles, saved, saved_as_choice};
use crate::vehicle::{Hold, VehicleClass};

saved_as_choice!(VehicleClass: VehicleClass::ALL);
saved_as_choice!(Hold: Hold::ALL);
saved!(Driveway { door, building });

impl Saved for Route {
    fn write(&self, out: &mut Vec<u8>) {
        self.edges.write(out);
        self.leg.write(out);
        self.stop.write(out);
        self.drive.write(out);
        self.let_in.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            edges: Saved::read(from)?,
            leg: Saved::read(from)?,
            stop: Saved::read(from)?,
            drive: if from.version < crate::save::DRIVEWAYS {
                None
            } else {
                Saved::read(from)?
            },
            let_in: if from.version < crate::save::DRIVEWAYS {
                None
            } else {
                Saved::read(from)?
            },
            gate_exit: false,
            bus: false,
        })
    }
}
saved!(Motion {
    pos,
    speed,
    shift,
    class
});
saved!(GiveWay {
    hold,
    waiting_since,
    stuck_since,
    stopped
});
saved!(Leg {
    edge,
    seconds,
    share
});
saved!(Trip {
    spawn_tick,
    entered_tick,
    share,
    legs
});
saved!(Arrival {
    vehicle,
    travel_time,
    legs
});
saved!(Fading { value, tick });
impl Saved for Waiting {
    fn write(&self, out: &mut Vec<u8>) {
        (self.edge, self.pos, self.until).write(out);
        self.class.write(out);
    }
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        Ok(Self {
            edge: Saved::read(from)?,
            pos: Saved::read(from)?,
            until: Saved::read(from)?,
            class: if from.version >= 17 {
                Saved::read(from)?
            } else {
                VehicleClass::Car
            },
        })
    }
}

impl Saved for World {
    fn write(&self, out: &mut Vec<u8>) {
        // Every field is named, so that a new one is saved or left out on
        // purpose.
        let World {
            graph,
            code: _,
            params: _,
            mobil: _,
            tick,
            entities,
            vehicle_count: _,
            queues,
            delays,
            flows,
            passes: _,
            record_passes: _,
            decisions: _,
            arrivals,
            hardest_braking,
            entries_without_room,
            #[cfg(test)]
                junction_entries: _,
            #[cfg(test)]
                priority_overrides: _,
            done: _,
            undone: _,
            road_changes,
            settled,
            controls,
            signal_history: _,
            waiting,
            budget,
        } = self;
        graph.write(out);
        controls.write(out);
        tick.write(out);
        // The handles that are free, in the order they are given out, then
        // the vehicles in the order the world holds them.
        entities.freelist().collect::<Vec<_>>().write(out);
        let mut vehicles = entities.query::<(Entity, &Route, &Motion, &GiveWay, &Trip)>();
        vehicles.iter().len().write(out);
        for (id, route, motion, give_way, trip) in vehicles.iter() {
            id.write(out);
            route.write(out);
            motion.write(out);
            give_way.write(out);
            trip.write(out);
        }
        queues.write(out);
        delays.write(out);
        flows.write(out);
        arrivals.write(out);
        hardest_braking.write(out);
        entries_without_room.write(out);
        road_changes.write(out);
        settled.write(out);
        waiting.write(out);
        budget.write(out);
    }

    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        let graph = Graph::read(from)?;
        let controls = Saved::read(from)?;
        let tick = Saved::read(from)?;
        let free = Vec::<Entity>::read(from)?;
        let vehicles = Vec::<(Entity, Route, Motion, GiveWay, Trip)>::read(from)?;
        check_handles(vehicles.iter().map(|vehicle| vehicle.0), &free)?;
        let vehicle_count = vehicles.len();
        let mut entities = hecs::World::new();
        for (id, mut route, motion, give_way, trip) in vehicles {
            route.bus = motion.class == VehicleClass::Bus;
            entities.spawn_at(id, (route, motion, give_way, trip));
        }
        entities.set_freelist(&free);
        let mut world = Self {
            graph,
            code: RoadCode::Current,
            params: IdmParams::default(),
            mobil: MobilParams::default(),
            tick,
            entities,
            vehicle_count,
            queues: Saved::read(from)?,
            delays: Saved::read(from)?,
            flows: Saved::read(from)?,
            passes: Vec::new(),
            record_passes: false,
            decisions: Vec::new(),
            arrivals: Saved::read(from)?,
            hardest_braking: Saved::read(from)?,
            entries_without_room: Saved::read(from)?,
            #[cfg(test)]
            junction_entries: 0,
            #[cfg(test)]
            priority_overrides: 0,
            done: Vec::new(),
            undone: Vec::new(),
            road_changes: Saved::read(from)?,
            settled: Saved::read(from)?,
            controls,
            signal_history: HashMap::new(),
            waiting: Saved::read(from)?,
            budget: Saved::read(from)?,
        };
        // Each lane has its queue, its delay and its flow.
        let lanes = world.graph.edge_count();
        check([world.queues.len(), world.delays.len(), world.flows.len()] == [lanes; 3])?;
        if from.version < crate::save::PRIORITY_ROADS {
            world.sign_every_junction();
        } else {
            let time = world.time();
            if from.version < crate::save::MERGE_SIGNS {
                authority::sign_old_merges(&world.graph, &mut world.controls, time);
            }
            if from.version < crate::save::LIGHTS_TAKEN_DOWN {
                authority::light_old_crossovers(&world.graph, &mut world.controls, time);
            }
        }
        Ok(world)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{load, save};
    use crate::town::Town;

    /// Counts that stay at nothing in a game that goes well are saved too.
    #[test]
    fn the_count_of_drivers_who_went_into_a_junction_with_no_room_survives() {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(100.0, 0.0));
        graph.add_road(a, b, 10.0);
        let mut world = World::new(graph);
        world.entries_without_room = 3;
        let (loaded, _) = load(&save(&world, &Town::new())).expect("a save loads");
        assert_eq!(loaded.entries_without_room(), 3);
    }
}
