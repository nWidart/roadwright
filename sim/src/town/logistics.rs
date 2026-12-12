//! Freight between producers and the buildings that take their goods.
//!
//! Mines, farms, fishing harbours and factories load a van or a truck as
//! their workers make goods: a building with no workers makes nothing, and
//! a big, full one makes the most. A load goes only where it is wanted: to
//! the building that has waited longest since its last delivery, and only
//! once that wait passes `want_after`. One load at a time goes to each
//! building. The numbers are in `tuning/freight.json`. Trucks route using live lane delays so they adapt immediately
//! to new roads, bypasses and added lanes.

use std::collections::{HashMap, HashSet};

use hecs::Entity;

use crate::catalogue::Resource;
use crate::graph::{EdgeId, Graph};
use crate::route::{Door, Way, way_between};
use crate::tuning;
use crate::vehicle::VehicleClass;
use crate::world::{Arrival, DT, SpawnError, World};

use super::{Building, MOST_SLOWNESS, PULLING_OUT_AND_IN, SLOWING_AT_JUNCTION, Town, ticks};

/// Retry interval when a producer's driveway is momentarily blocked, s.
const RETRY_BLOCKED: f32 = 3.0;
/// How long a producer with a load waits before it looks again for a
/// building that wants it, s.
const RETRY_NOT_WANTED: f32 = 5.0;
/// How long a producer with no workers, or no building to take its goods,
/// waits before it looks again, s.
const RETRY_IDLE: f32 = 8.0;
/// How long a delivery counts as recent for supply satisfaction, s.
pub(super) fn delivery_fresh() -> f32 {
    tuning::with(|tuning| tuning.freight.delivery_fresh)
}

/// One freight vehicle currently on the road.
#[derive(Clone, Copy, Debug)]
pub(super) struct FreightTrip {
    pub from: Entity,
    pub to: Entity,
    pub resource: Resource,
    pub free_time: f32,
    pub departed: u64,
}

/// Recent freight delivery health recorded for one building.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DeliveryHealth {
    /// Step of the most recent completed delivery (outbound or inbound).
    pub last_tick: u64,
    /// Exponentially smoothed travel-time slowness (1.0 = free flow).
    pub slowness: f32,
    /// Total completed deliveries.
    pub count: u32,
}

/// All live freight vehicles and recent delivery health across the city.
#[derive(Clone, Debug, Default)]
pub(super) struct Freight {
    /// Live freight vehicles keyed by their world vehicle entity.
    pub active: HashMap<Entity, FreightTrip>,
    /// Next step at which each producer building has a load ready.
    pub next_dispatch: HashMap<Entity, u64>,
    /// Recent outbound delivery health per producer building.
    pub outbound: HashMap<Entity, DeliveryHealth>,
    /// Recent inbound delivery health per consumer building.
    pub inbound: HashMap<Entity, DeliveryHealth>,
}

impl Freight {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn remove_building(&mut self, id: Entity) {
        self.next_dispatch.remove(&id);
        self.outbound.remove(&id);
        self.inbound.remove(&id);
        self.active
            .retain(|_, trip| trip.from != id && trip.to != id);
    }

    pub fn record_outbound(&mut self, building: Entity, tick: u64, ratio: f32) {
        let entry = self.outbound.entry(building).or_default();
        entry.last_tick = tick;
        entry.slowness = if entry.count == 0 {
            ratio
        } else {
            entry.slowness * 0.4 + ratio * 0.6
        };
        entry.count += 1;
    }

    pub fn record_inbound(&mut self, building: Entity, tick: u64, ratio: f32) {
        let entry = self.inbound.entry(building).or_default();
        entry.last_tick = tick;
        entry.slowness = if entry.count == 0 {
            ratio
        } else {
            entry.slowness * 0.4 + ratio * 0.6
        };
        entry.count += 1;
    }
}

/// Live lane travel time in seconds, reacting immediately to current road
/// delays so every freight vehicle adapts quickly to bypasses and jams.
pub(super) fn live_lane_cost(world: &World, edge: EdgeId) -> f32 {
    let lane = world.graph().edge(edge);
    let free = lane.length / lane.speed_limit.max(1.0);
    free + world.routing_delay(edge)
}

/// Shortest-time way between two doors using live road delays.
pub(super) fn fast_way(world: &World, from: Door, to: Door) -> Option<(Way, f32)> {
    let graph = world.graph();
    let (way, _) = way_between(graph, from, to, |edge| live_lane_cost(world, edge))?;
    let free_time = free_drive_time(graph, &way);
    Some((way, free_time))
}

/// How long `way` takes alone on empty roads, s.
pub(super) fn free_drive_time(graph: &Graph, way: &Way) -> f32 {
    let mut time = PULLING_OUT_AND_IN;
    for (index, &edge) in way.edges.iter().enumerate() {
        let lane = graph.edge(edge);
        let share = if way.edges.len() == 1 {
            ((way.stop - way.start).max(0.0) / lane.length).clamp(0.0, 1.0)
        } else if index == 0 {
            ((lane.length - way.start).max(0.0) / lane.length).clamp(0.0, 1.0)
        } else if index + 1 == way.edges.len() {
            (way.stop.max(0.0) / lane.length).clamp(0.0, 1.0)
        } else {
            1.0
        };
        time += share * (lane.length / lane.speed_limit.max(1.0));
        if index > 0 {
            time += SLOWING_AT_JUNCTION;
        }
    }
    time.max(2.0)
}

impl Town {
    /// Sends out the loads that producers have ready, to buildings that
    /// want them.
    pub(super) fn step_freight(&mut self, world: &mut World) {
        let tick = world.tick();
        let graph = world.graph();
        let want_after = tuning::with(|tuning| tuning.freight.want_after);

        // Gather all standing buildings on live roads.
        let mut producers: Vec<(Entity, Building, Resource)> = Vec::new();
        let mut consumers: Vec<(Entity, Building)> = Vec::new();
        for (id, building) in self.entities.query::<(Entity, &Building)>().iter() {
            if !graph.segment_is_live(building.door.segment) {
                continue;
            }
            let spec = building.model.spec();
            if let Some(output) = spec.output {
                producers.push((id, *building, output));
            }
            if !spec.inputs.is_empty() {
                consumers.push((id, *building));
            }
        }
        producers.sort_by_key(|(id, ..)| *id);
        consumers.sort_by_key(|(id, _)| *id);

        let mut awaited: Option<HashSet<Entity>> = None;
        for (from_id, from_bldg, resource) in producers {
            let due = self
                .freight
                .next_dispatch
                .get(&from_id)
                .copied()
                .unwrap_or(0);
            if tick < due {
                continue;
            }
            let retry = |seconds: f32| tick + ticks(seconds);
            if from_bldg.taken == 0 {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_IDLE));
                continue;
            }

            // Buildings that take `resource` and have no load on the way,
            // the longest waiting first.
            let awaited = awaited
                .get_or_insert_with(|| self.freight.active.values().map(|trip| trip.to).collect());
            let last_load = |id: Entity| self.freight.inbound.get(&id).map(|h| h.last_tick);
            let mut takers: Vec<(Entity, Building)> = consumers
                .iter()
                .filter(|&&(to_id, to_bldg)| {
                    to_id != from_id
                        && !awaited.contains(&to_id)
                        && to_bldg.model.spec().inputs.contains(&resource)
                })
                .copied()
                .collect();
            if takers.is_empty() {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_IDLE));
                continue;
            }
            takers.sort_by_cached_key(|&(id, _)| last_load(id));

            // A producer that has sent nothing for a while sends to the
            // longest waiting building, wanted or not, so that it keeps
            // its own trade going.
            let waited = |last: Option<u64>| {
                last.is_none_or(|at| tick.saturating_sub(at) as f32 * DT >= want_after)
            };
            let idle = waited(self.freight.outbound.get(&from_id).map(|h| h.last_tick));
            let wanted = takers
                .iter()
                .filter(|&&(id, _)| idle || waited(last_load(id)))
                .find_map(|&(id, bldg)| {
                    fast_way(world, from_bldg.door, bldg.door).map(|way| (id, way))
                });
            let Some((to_id, (way, free_time))) = wanted else {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_NOT_WANTED));
                continue;
            };
            if self.dispatch_freight(world, from_id, from_bldg, to_id, resource, way, free_time) {
                awaited.insert(to_id);
            }
        }
    }

    /// Sends a load from `from_id` to `to_id`, and says whether it went.
    #[allow(clippy::too_many_arguments)]
    fn dispatch_freight(
        &mut self,
        world: &mut World,
        from_id: Entity,
        from_bldg: Building,
        to_id: Entity,
        resource: Resource,
        way: Way,
        free_time: f32,
    ) -> bool {
        let tick = world.tick();
        let class = if resource.is_heavy() {
            VehicleClass::Truck
        } else {
            VehicleClass::Van
        };
        let destination = self.building(to_id).expect("delivery address");
        let (wait, sent) =
            match world.spawn_between(way, 5.0, class, from_bldg.into(), destination.into()) {
                Ok(vehicle) => {
                    self.freight.active.insert(
                        vehicle,
                        FreightTrip {
                            from: from_id,
                            to: to_id,
                            resource,
                            free_time,
                            departed: tick,
                        },
                    );
                    let jitter = self.rng.between(0.85, 1.15);
                    let load_time =
                        tuning::with(|tuning| tuning.freight.load_time(from_bldg.taken));
                    (load_time * jitter, true)
                }
                Err(SpawnError::Blocked) => (RETRY_BLOCKED, false),
                Err(SpawnError::InvalidRoute) => (RETRY_IDLE, false),
            };
        self.freight
            .next_dispatch
            .insert(from_id, tick + ticks(wait));
        sent
    }

    /// Handles a freight vehicle finishing its trip.
    pub(super) fn freight_arrived(&mut self, tick: u64, arrival: &Arrival) -> bool {
        let Some(trip) = self.freight.active.remove(&arrival.vehicle) else {
            return false;
        };
        let ratio = (arrival.travel_time / trip.free_time.max(1.0)).clamp(1.0, MOST_SLOWNESS);
        self.freight.record_outbound(trip.from, tick, ratio);
        self.freight.record_inbound(trip.to, tick, ratio);
        self.count_farm_delivery(trip.from, trip.to);
        self.delivered(trip.to, tick);
        // Mark both producer and consumer as active for the level mission.
        for id in [trip.from, trip.to] {
            if let Ok(bldg) = self.entities.query_one_mut::<&mut Building>(id) {
                bldg.has_trip = true;
            }
        }
        // Freight travel times count directly in overall city traffic flow.
        self.driven += arrival.travel_time;
        self.slowness += ratio;
        self.drives += 1.0;
        true
    }

    /// Cleans up freight trips whose vehicles disappeared after a road edit
    /// or Clear Traffic.
    pub(super) fn freight_cars_gone(&mut self, world: &World) {
        self.freight
            .active
            .retain(|vehicle, _| world.entities().contains(*vehicle));
    }

    /// Number of freight trucks/vans currently on the roads.
    pub fn active_freight_count(&self) -> usize {
        self.freight.active.len()
    }

    /// Description of a freight vehicle for the inspector, if `vehicle` is one.
    pub fn freight_note(&self, vehicle: Entity) -> Option<String> {
        let trip = self.freight.active.get(&vehicle)?;
        let from = self
            .building(trip.from)
            .map_or("producer", |b| b.model.spec().name);
        let to = self
            .building(trip.to)
            .map_or("destination", |b| b.model.spec().name);
        let kind = if trip.resource.is_heavy() {
            "Freight truck"
        } else {
            "Delivery van"
        };
        Some(format!(
            "{kind} carrying {} from {from} to {to}.",
            trip.resource.name()
        ))
    }

    /// One row per freight building. Resources are bits so the map can
    /// group nearby sites before matching suppliers to their customers.
    pub fn supply_sites(&self, world: &World) -> Vec<(glam::Vec2, u32, u32, f32)> {
        let tick = world.tick();
        let fresh = delivery_fresh();
        let bit = |resource: Resource| 1u32 << resource as u32;
        let mut sites = Vec::new();
        for (id, building) in self.entities.query::<(Entity, &Building)>().iter() {
            let model = building.model.spec();
            let output = model.output.map_or(0, bit);
            let inputs = model.inputs.iter().fold(0, |mask, &r| mask | bit(r));
            if output | inputs == 0 {
                continue;
            }
            let health = self
                .freight
                .outbound
                .get(&id)
                .filter(|h| tick.saturating_sub(h.last_tick) as f32 * DT <= fresh)
                .map_or(0.0, |h| (1.0 / h.slowness.max(1.0)).clamp(0.0, 1.0));
            sites.push((building.pos, output, inputs, health));
        }
        sites
    }

    /// All individual supply lines for diagnostics.
    pub fn supply_links(&self, world: &World) -> Vec<(glam::Vec2, glam::Vec2, f32)> {
        let sites = self.supply_sites(world);
        let mut links = Vec::new();
        for (i, &(from, output, _, health)) in sites.iter().enumerate() {
            if output == 0 {
                continue;
            }
            for (j, &(to, _, inputs, _)) in sites.iter().enumerate() {
                if i != j && inputs & output != 0 {
                    links.push((from, to, health));
                }
            }
        }
        links
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::Model;
    use crate::town::tests::{put, street};

    /// A street with a food factory on its south side and two shops on its
    /// north side, the factory with `workers`.
    fn factory_and_shops(workers: u32) -> (World, Town, Entity, [Entity; 2]) {
        let graph = street();
        let mut town = Town::new();
        let factory = put(&mut town, &graph, 60.0, 30.0, Model::FoodFactory);
        let shops =
            [100.0, 220.0].map(|x| put(&mut town, &graph, x, -12.0, Model::SmallCommercial));
        town.end_stroke();
        town.entities
            .query_one_mut::<&mut Building>(factory)
            .unwrap()
            .taken = workers;
        (World::new(graph), town, factory, shops)
    }

    fn run(town: &mut Town, world: &mut World, seconds: f32, mut look: impl FnMut(&Town, u64)) {
        for _ in 0..ticks(seconds) {
            town.step(world);
            look(town, world.tick());
        }
    }

    #[test]
    fn a_producer_with_no_workers_sends_no_loads() {
        let (mut world, mut town, ..) = factory_and_shops(0);
        run(&mut town, &mut world, 300.0, |town, _| {
            assert_eq!(town.active_freight_count(), 0);
        });
    }

    #[test]
    fn a_load_goes_only_to_a_building_that_wants_one_and_keeps_it_supplied() {
        let (mut world, mut town, _, shops) = factory_and_shops(7);
        let (want_after, fresh) =
            tuning::with(|tuning| (tuning.freight.want_after, tuning.freight.delivery_fresh));
        let seconds = 900.0;
        run(&mut town, &mut world, seconds, |town, tick| {
            for shop in shops {
                let on_the_way = town.freight.active.values().filter(|trip| trip.to == shop);
                assert!(on_the_way.count() <= 1, "two loads on the way to one shop");
                if let Some(health) = town.freight.inbound.get(&shop) {
                    let waited = tick.saturating_sub(health.last_tick) as f32 * DT;
                    assert!(waited <= fresh, "a shop waited {waited} s");
                }
            }
        });
        for shop in shops {
            let loads = town
                .freight
                .inbound
                .get(&shop)
                .map_or(0, |health| health.count);
            let most = (seconds / want_after) as u32 + 1;
            assert!((1..=most).contains(&loads), "{loads} loads to one shop");
        }
    }
}
