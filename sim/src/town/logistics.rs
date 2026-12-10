//! Continuous, unlimited freight dispatch between producers and consumers.
//!
//! Mines, farms, fishing harbours and factories have no stock or truck caps:
//! they steadily send delivery vans and heavy trucks along the road network
//! to connected buildings that accept their resource. Trucks route using live
//! lane delays so they adapt immediately to new roads, bypasses and added
//! lanes.

use std::collections::HashMap;

use hecs::Entity;

use crate::catalogue::Resource;
use crate::graph::{EdgeId, Graph};
use crate::route::{Door, Way, way_between};
use crate::vehicle::VehicleClass;
use crate::world::{Arrival, DT, SpawnError, World};

use super::{Building, MOST_SLOWNESS, PULLING_OUT_AND_IN, SLOWING_AT_JUNCTION, Town};

/// Base interval between freight dispatches from one producer building, s.
/// Larger buildings (more jobs) dispatch slightly faster.
const DISPATCH_BASE: f32 = 22.0;
const DISPATCH_MIN: f32 = 9.0;
/// Retry interval when a producer's driveway is momentarily blocked, s.
const RETRY_BLOCKED: f32 = 3.0;
/// Retry interval when no consumer is connected yet, s.
const RETRY_NO_WAY: f32 = 8.0;
/// How long a delivery counts as "recent" for supply satisfaction, s.
pub(super) const DELIVERY_FRESH: f32 = 120.0;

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
    /// Next step at which each producer building dispatches a truck.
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

    pub fn clear_vehicles(&mut self) {
        self.active.clear();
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
    free + world.delay(edge)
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
    /// Steps continuous freight dispatching for all producer buildings.
    pub(super) fn step_freight(&mut self, world: &mut World) {
        let tick = world.tick();
        let graph = world.graph();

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

            // Pick among consumers that accept `resource`.
            let matching: Vec<(Entity, Building)> = consumers
                .iter()
                .filter(|&&(to_id, to_bldg)| {
                    to_id != from_id && to_bldg.model.spec().inputs.contains(&resource)
                })
                .copied()
                .collect();

            if matching.is_empty() {
                let next = tick + (RETRY_NO_WAY / DT) as u64;
                self.freight.next_dispatch.insert(from_id, next);
                continue;
            }

            // Pick a consumer weighted toward closer ones while spreading
            // deliveries across all matching destinations.
            let pick_index = (self.rng.below(matching.len() as u32)) as usize;
            let (to_id, to_bldg) = matching[pick_index];

            let Some((way, free_time)) = fast_way(world, from_bldg.door, to_bldg.door) else {
                // Try any other matching consumer that IS reachable.
                let fallback = matching
                    .iter()
                    .find_map(|&(cid, cb)| Some((cid, fast_way(world, from_bldg.door, cb.door)?)));
                let Some((cid, (way, free_time))) = fallback else {
                    let next = tick + (RETRY_NO_WAY / DT) as u64;
                    self.freight.next_dispatch.insert(from_id, next);
                    continue;
                };
                self.dispatch_freight(world, from_id, from_bldg, cid, resource, way, free_time);
                continue;
            };

            self.dispatch_freight(world, from_id, from_bldg, to_id, resource, way, free_time);
        }
    }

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
    ) {
        let tick = world.tick();
        let class = if resource.is_heavy() {
            VehicleClass::Truck
        } else {
            VehicleClass::Van
        };
        match world.spawn_way_with(way, 5.0, class) {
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
                // Scale dispatch cadence by building size & staffing — never
                // capped by a stock buffer.
                let staffing = if from_bldg.places > 0 {
                    0.5 + 0.5 * (from_bldg.taken as f32 / from_bldg.places as f32).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let scale = (from_bldg.places as f32 / 8.0).clamp(0.8, 2.5);
                let interval =
                    (DISPATCH_BASE / (scale * staffing)).clamp(DISPATCH_MIN, DISPATCH_BASE);
                let jitter = self.rng.between(0.85, 1.15);
                let next = tick + ((interval * jitter) / DT) as u64;
                self.freight.next_dispatch.insert(from_id, next);
            }
            Err(SpawnError::Blocked) => {
                let next = tick + (RETRY_BLOCKED / DT) as u64;
                self.freight.next_dispatch.insert(from_id, next);
            }
            Err(SpawnError::InvalidRoute) => {
                let next = tick + (RETRY_NO_WAY / DT) as u64;
                self.freight.next_dispatch.insert(from_id, next);
            }
        }
    }

    /// Handles a freight vehicle finishing its trip.
    pub(super) fn freight_arrived(&mut self, tick: u64, arrival: &Arrival) -> bool {
        let Some(trip) = self.freight.active.remove(&arrival.vehicle) else {
            return false;
        };
        let ratio = (arrival.travel_time / trip.free_time.max(1.0)).clamp(1.0, MOST_SLOWNESS);
        self.freight.record_outbound(trip.from, tick, ratio);
        self.freight.record_inbound(trip.to, tick, ratio);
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

    /// Supply-line links `(from_pos, to_pos, health 0..=1)` between active
    /// producers and consumers, for map overlays and diagnostics.
    pub fn supply_links(&self, world: &World) -> Vec<(glam::Vec2, glam::Vec2, f32)> {
        let tick = world.tick();
        let mut links = Vec::new();
        let buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, b)| (id, *b))
            .collect();
        for &(from_id, from_b) in &buildings {
            let Some(out) = from_b.model.spec().output else {
                continue;
            };
            let health = self
                .freight
                .outbound
                .get(&from_id)
                .filter(|h| tick.saturating_sub(h.last_tick) as f32 * DT <= DELIVERY_FRESH)
                .map_or(0.0, |h| (1.0 / h.slowness.max(1.0)).clamp(0.0, 1.0));
            for &(to_id, to_b) in &buildings {
                if to_id != from_id && to_b.model.spec().inputs.contains(&out) {
                    links.push((from_b.pos, to_b.pos, health));
                }
            }
        }
        links
    }
}
