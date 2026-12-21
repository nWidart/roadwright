//! Pick one trip for the web card from the same access survey as the goals.

use super::{Journey, Survey};
use crate::town::{Held, Person, Place, Town, clock, day, time};
use crate::world::World;
use hecs::Entity;

impl Town {
    pub(super) fn first_journey(&self, world: &World, survey: &Survey) -> Option<Journey> {
        let mut people = self.entities.query::<(Entity, &Person)>();
        let (id, person, work, state, _) = people
            .iter()
            .filter_map(|(id, p)| {
                let work = p.work?;
                let home = self.building(p.home)?;
                let job = self.building(work)?;
                if self.level == 1 {
                    if !p.drove_across_blocks && home.door.segment == job.door.segment {
                        return None;
                    }
                } else if ![home, job].iter().any(|b| b.placed_at_level == self.level) {
                    return None;
                }

                // Keep a recorded success visible even when the first hint was
                // skipped. For an unfinished trip check both directions today.
                let (rank, state) = if self.level == 1 && p.drove_across_blocks {
                    (0, "arrived")
                } else if !survey.can(p.home, work) {
                    (1, "outbound")
                } else if !survey.can(work, p.home) {
                    (1, "return")
                } else {
                    match &p.place {
                        Place::Driving(d) if d.from == p.home && d.to == work => (2, "driving"),
                        Place::Walking { from, to, .. } if *from == p.home && *to == work => {
                            (2, "walking")
                        }
                        Place::Bus(ride) if ride.from == p.home && ride.to == work => (2, "riding"),
                        Place::At(at)
                            if *at == p.home
                                && matches!(p.held, Some((to, Held::NoGap { .. })) if to == work) =>
                        {
                            (3, "gap")
                        }
                        Place::At(at)
                            if *at == p.home && p.bound_for.is_some() && p.held.is_none() =>
                        {
                            (4, "scheduled")
                        }
                        // A road edit can split the blocks while a worker is away.
                        // Their assignment still needs no further construction.
                        _ if self.level == 1 => (5, "away"),
                        _ => return None,
                    }
                };
                let when = if rank == 0 { 0 } else { p.wake_at };
                Some((id, p, work, state, (rank, when, id)))
            })
            .min_by_key(|row| row.4)?;
        let home = self.building(person.home)?;
        let job = self.building(work)?;
        let graph = world.graph();
        // Show the actual turn when driving, and a possible turn before departure.
        let first = if matches!(state, "driving" | "arrived") {
            person
                .usual_way_to_work()
                .and_then(|route| route.first())
                .copied()
        } else if self.level == 1 && matches!(state, "scheduled" | "gap" | "away") {
            crate::route::way_between(graph, home.door, job.door, |e| graph.free_flow_time(e))
                .and_then(|(way, _)| (way.edges.len() > 1).then(|| way.edges[0]))
        } else {
            None
        };
        let junction = first
            .filter(|&e| graph.edge_is_live(e))
            .map(|e| graph.node(graph.edge(e).to).pos.to_array());
        Some(Journey {
            worker: id.to_bits().get().to_string(),
            name: person.name(),
            state,
            shift: person.bound_for.map_or_else(
                || time(person.shift),
                |at| format!("Day {} · {}", day(at), time(clock(at))),
            ),
            home: home.pos.to_array(),
            job: job.pos.to_array(),
            workplace: job.model.spec().name,
            junction,
        })
    }
}
