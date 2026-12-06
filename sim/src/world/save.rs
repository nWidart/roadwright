//! The traffic in a save: the roads, the lights and signs, and every
//! vehicle where it is.
//!
//! Left out: what can be undone, scratch space for a step, and how drivers
//! follow and change lanes, which nothing changes yet.

use super::*;
use crate::save::{LoadError, Reader, Saved, check, check_handles, saved};

saved!(Route { edges, leg, stop });
saved!(Motion { pos, speed, shift });
saved!(GiveWay {
    holding_back,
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
saved!(Waiting { edge, pos, until });

impl Saved for World {
    fn write(&self, out: &mut Vec<u8>) {
        self.graph.write(out);
        self.controls.write(out);
        self.tick.write(out);
        // The handles that are free, in the order they are given out, then
        // the vehicles in the order the world holds them.
        self.entities.freelist().collect::<Vec<_>>().write(out);
        let mut vehicles = (self.entities).query::<(Entity, &Route, &Motion, &GiveWay, &Trip)>();
        vehicles.iter().len().write(out);
        for (id, route, motion, give_way, trip) in vehicles.iter() {
            id.write(out);
            route.write(out);
            motion.write(out);
            give_way.write(out);
            trip.write(out);
        }
        self.queues.write(out);
        self.delays.write(out);
        self.flows.write(out);
        self.arrivals.write(out);
        self.hardest_braking.write(out);
        self.entries_without_room.write(out);
        self.road_changes.write(out);
        self.settled.write(out);
        self.waiting.write(out);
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
        for (id, route, motion, give_way, trip) in vehicles {
            entities.spawn_at(id, (route, motion, give_way, trip));
        }
        entities.set_freelist(&free);
        let world = Self {
            graph,
            params: IdmParams::default(),
            mobil: MobilParams::default(),
            tick,
            entities,
            vehicle_count,
            queues: Saved::read(from)?,
            delays: Saved::read(from)?,
            flows: Saved::read(from)?,
            decisions: Vec::new(),
            arrivals: Saved::read(from)?,
            hardest_braking: Saved::read(from)?,
            entries_without_room: Saved::read(from)?,
            done: Vec::new(),
            undone: Vec::new(),
            road_changes: Saved::read(from)?,
            settled: Saved::read(from)?,
            controls,
            waiting: Saved::read(from)?,
        };
        // Each lane has its queue, its delay and its flow.
        let lanes = world.graph.edge_count();
        check([world.queues.len(), world.delays.len(), world.flows.len()] == [lanes; 3])?;
        Ok(world)
    }
}
