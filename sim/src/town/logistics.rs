//! Freight between producers and the buildings that take their goods.
//!
//! Mines, farms, fishing harbours and factories load a van or a truck as
//! their workers make goods: a building with no workers makes nothing, and
//! a big, full one makes the most. A factory spends one delivered input
//! when a load leaves its driveway. A load goes only where it is wanted: to
//! a nearby building, giving priority to overdue orders. An idle producer can
//! offer a substitute early. Each order may have one load on the
//! way. Loading and delivery times are in `tuning/freight.json`.
//! Trucks use live delays to adapt to bypasses and jams.

use std::collections::{HashMap, HashSet};

use hecs::Entity;

use crate::catalogue::{Model, Resource};
use crate::graph::EdgeId;
use crate::route::{Door, Reach, Way, way_between};
use crate::tuning;
use crate::vehicle::VehicleClass;
use crate::world::{Arrival, DT, SpawnError, World};

use super::{Building, DAY, MOST_SLOWNESS, Person, Place, Town, WORKDAY, ticks};

/// One worker can finish a load during a short shift. Only the work
/// above the minimum loading time can be divided among more hands.
pub(super) fn staffed_load_time(workers: u32) -> f32 {
    tuning::with(|t| {
        let minimum = t.freight.quickest_load;
        let solo = t.freight.work_per_load * WORKDAY / DAY;
        minimum + (solo - minimum).max(0.) / workers as f32
    })
}

impl Town {
    pub(super) fn working_at(&self, person: &Person) -> Option<Entity> {
        let Place::At(at) = person.place else {
            return None;
        };
        let start = person.bound_for?;
        (person.work == Some(at)
            && person.held.is_none()
            && (start..start.saturating_add(ticks(WORKDAY))).contains(&self.staff_tick))
        .then_some(at)
    }

    /// Count all workplaces in one pass, independent of the display frame rate.
    pub(super) fn staff_on_site(&self) -> HashMap<Entity, u32> {
        let mut staff = HashMap::new();
        for person in self.entities.query::<&Person>().iter() {
            if let Some(at) = self.working_at(person) {
                *staff.entry(at).or_default() += 1;
            }
        }
        staff.retain(|&id, _| {
            self.entities
                .get::<&Building>(id)
                .is_ok_and(|b| b.taken > 0 && b.model.has_jobs())
        });
        staff
    }

    /// Credit only this step. Keep at most one finished load, including
    /// while the exit is blocked or there is no buyer.
    fn make_loads(&mut self, producers: &[(Entity, Building, Resource)]) -> HashMap<Entity, u32> {
        let staff = self.staff_on_site();
        for &(id, source, _) in producers {
            if let Some(&workers) = staff.get(&id)
                && (!source.model.spec().processes() || source.stock.0 > 0)
            {
                let work = self.production.entry(id).or_default();
                *work = (*work + DT / staffed_load_time(workers)).min(1.);
            }
        }
        staff
    }
}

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

/// Grain and fish are interchangeable at a food factory. The other
/// factories each take just one kind of ore.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Stock(pub u8);

impl Stock {
    pub const CAPACITY: u8 = 2;

    pub fn full(self) -> bool {
        self.0 == Self::CAPACITY
    }
}

/// A shop orders each product separately unless it accepts substitutes.
/// A shared order (None) also keeps grain and fish in one factory queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Order(pub Entity, pub Option<Resource>);

impl Order {
    pub(super) fn for_load(id: Entity, model: Model, resource: Resource) -> Self {
        Self(id, model.separate_orders().then_some(resource))
    }

    pub fn at(id: Entity, model: Model) -> impl Iterator<Item = Self> {
        let products = model.spec().inputs;
        let count = if model.separate_orders() {
            products.len()
        } else {
            1
        };
        products
            .iter()
            .take(count)
            .map(move |&r| Self::for_load(id, model, r))
    }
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
    /// Next dispatch attempt. Outside generated play this also times production.
    pub next_dispatch: HashMap<Entity, u64>,
    /// Recent outbound delivery health per producer building.
    pub outbound: HashMap<Entity, DeliveryHealth>,
    /// Recent inbound delivery health for each order.
    pub inbound: HashMap<Order, DeliveryHealth>,
    /// Delivery health from one supplier to one buyer, for the freight
    /// map. Not saved: it fills again as loads arrive.
    pub links: HashMap<(Entity, Entity), DeliveryHealth>,
}

impl Freight {
    pub fn new() -> Self {
        Self::default()
    }

    fn ready_in(
        &self,
        other: Entity,
        source: Building,
        tick: u64,
        first_order: bool,
    ) -> Option<f32> {
        let ready = self.next_dispatch.get(&other).copied().unwrap_or(0);
        let mut wait = ready.saturating_sub(tick) as f32 * DT;
        if source.model.spec().processes() && source.stock.0 == 0 {
            // Include a factory whose next input is already on the road.
            let load = self.active.values().find(|t| t.to == other)?;
            let elapsed = tick.saturating_sub(load.departed) as f32 * DT;
            if elapsed > delivery_fresh() {
                return None;
            }
            wait = wait.max(load.free_time - elapsed);
        } else if ready > tick && first_order {
            return None;
        }
        Some(wait)
    }

    pub fn remove_building(&mut self, id: Entity) {
        self.next_dispatch.remove(&id);
        self.outbound.remove(&id);
        self.inbound.retain(|order, _| order.0 != id);
        self.links.retain(|&(from, to), _| from != id && to != id);
        self.active
            .retain(|_, trip| trip.from != id && trip.to != id);
    }
}

impl DeliveryHealth {
    pub fn record(&mut self, tick: u64, ratio: f32) {
        self.last_tick = tick;
        self.slowness = if self.count == 0 {
            ratio
        } else {
            self.slowness * 0.4 + ratio * 0.6
        };
        self.count += 1;
    }
}

/// What the freight map knows about loads from one supplier to one buyer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Supply {
    /// A load arrived `age` seconds ago. Health is free-flow time over the
    /// time it took, from just above 0 to 1.
    Delivered { health: f32, age: f32 },
    /// A load is on the road and none arrived lately.
    OnTheWay,
    /// The buyer's store is full, so it takes nothing for now.
    Full,
    /// No road leads from the supplier to the buyer.
    NoRoute,
}

/// Live lane travel time in seconds, reacting immediately to current road
/// delays so every freight vehicle adapts quickly to bypasses and jams.
pub(super) fn live_lane_cost(world: &World, edge: EdgeId) -> f32 {
    let lane = world.graph().edge(edge);
    let free = lane.length / lane.speed_limit.max(1.0);
    free + world.routing_delay(edge)
}

/// Shortest-time way between two doors using live road delays.
pub(super) fn fast_way(world: &World, from: Door, to: Door) -> Option<Way> {
    let graph = world.graph();
    way_between(graph, from, to, |edge| live_lane_cost(world, edge)).map(|(way, _)| way)
}

impl Town {
    pub(super) fn orders_on_the_way(&self) -> HashSet<Order> {
        self.freight
            .active
            .values()
            .filter_map(|trip| {
                let model = self.building(trip.to)?.model;
                Some(Order::for_load(trip.to, model, trip.resource))
            })
            .collect()
    }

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
            // An empty factory waits for an arrival, even if its loading
            // time has passed. Farms, harbours and mines need no inputs.
            if let Some(output) = spec.output {
                producers.push((id, *building, output));
            }
            if !spec.inputs.is_empty() && !building.stock.full() {
                consumers.push((id, *building));
            }
        }
        producers.sort_by_key(|(id, ..)| *id);
        consumers.sort_by_key(|(id, _)| *id);

        let staffed = self.generated_play() && !producers.is_empty();
        let staff = if staffed {
            self.make_loads(&producers)
        } else {
            HashMap::new()
        };

        // Many orders ask about the same supplier. Turns stay fixed during
        // this step, even as departing trucks change the live travel times.
        let mut reach = HashMap::new();
        let mut awaited: Option<HashSet<Order>> = None;
        for &(from_id, from_bldg, resource) in &producers {
            let due = self
                .freight
                .next_dispatch
                .get(&from_id)
                .copied()
                .unwrap_or(0);
            if tick < due || (from_bldg.model.spec().processes() && from_bldg.stock.0 == 0) {
                continue;
            }
            if staffed
                && (!staff.contains_key(&from_id) || self.production.get(&from_id) != Some(&1.))
            {
                continue;
            }
            self.blocked_exits.remove(&from_id);
            let retry = |seconds: f32| tick + ticks(seconds);
            if from_bldg.taken == 0 {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_IDLE));
                continue;
            }

            // A steel truck reserves only the steel order at a large shop.
            let awaited = awaited.get_or_insert_with(|| self.orders_on_the_way());
            let mut takers: Vec<_> = consumers
                .iter()
                .filter_map(|&(id, b)| {
                    let order = Order::for_load(id, b.model, resource);
                    (id != from_id
                        && b.model.spec().inputs.contains(&resource)
                        && !awaited.contains(&order))
                    .then_some((order, b))
                })
                .collect();
            if takers.is_empty() {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_IDLE));
                continue;
            }
            let last_load = |order| self.freight.inbound.get(&order).map(|h| h.last_tick);
            // Group orders by how many delivery intervals they have waited.
            // Within a group a local shop comes first. An older group always
            // wins, so a remote shop still gets its turn.
            takers.sort_by_cached_key(|&(order, building)| {
                let age = last_load(order).map_or(u64::MAX, |at| {
                    tick.saturating_sub(at) / ticks(want_after).max(1)
                });
                let distance = from_bldg.pos.distance_squared(building.pos);
                (std::cmp::Reverse(age), distance.to_bits())
            });

            // Keep the idle producer fallback for shared orders. Extra
            // suppliers cannot sell the same product to a shop twice early.
            let waited = |last: Option<u64>| {
                last.is_none_or(|at| tick.saturating_sub(at) as f32 * DT >= want_after)
            };
            let idle = waited(self.freight.outbound.get(&from_id).map(|h| h.last_tick));
            let mut can_supply = |from: Door, to: Door| {
                // On one street the exact positions on the driving lane matter.
                if from.segment == to.segment {
                    return fast_way(world, from, to).is_some();
                }
                let graph = world.graph();
                reach
                    .entry(from.segment)
                    .or_insert_with(|| Reach::from(graph, from.segment))
                    .allows(graph, from, to)
            };
            let wanted = takers
                .iter()
                .filter(|&&(order, _)| (idle && order.1.is_none()) || waited(last_load(order)))
                // Let a closer supplier fill this order if it can load
                // sooner than the extra drive would take. Fall back to
                // anyone who can deliver if supply is already overdue.
                .filter(|&&(order, bldg)| {
                    if last_load(order)
                        .is_some_and(|at| tick.saturating_sub(at) >= ticks(delivery_fresh()))
                    {
                        return true;
                    }
                    let distance = from_bldg.pos.distance(bldg.pos);
                    !producers.iter().any(|&(other, source, goods)| {
                        if source.taken == 0
                            || other == from_id
                            || !bldg.model.spec().inputs.contains(&goods)
                            || Order::for_load(order.0, bldg.model, goods) != order
                        {
                            return false;
                        }
                        if staffed && !staff.contains_key(&other) {
                            return false;
                        }
                        let Some(mut wait) =
                            self.freight
                                .ready_in(other, source, tick, last_load(order).is_none())
                        else {
                            return false;
                        };
                        if staffed {
                            let remaining =
                                1. - self.production.get(&other).copied().unwrap_or_default();
                            if remaining > 0. && last_load(order).is_none() {
                                return false;
                            }
                            let loading = remaining * staffed_load_time(staff[&other]);
                            wait = if source.model.spec().processes() && source.stock.0 == 0 {
                                wait + loading
                            } else {
                                wait.max(loading)
                            };
                        }
                        // Approximate travel at 36 km/h before checking connectivity.
                        source.pos.distance(bldg.pos) + wait * 10. < distance
                            && can_supply(source.door, bldg.door)
                    })
                })
                .find_map(|&(order, bldg)| {
                    fast_way(world, from_bldg.door, bldg.door).map(|way| (order, way))
                });
            let Some((order, way)) = wanted else {
                self.freight
                    .next_dispatch
                    .insert(from_id, retry(RETRY_NOT_WANTED));
                continue;
            };
            if self.dispatch_freight(world, from_id, from_bldg, order.0, resource, way) {
                awaited.insert(order);
            }
        }
    }

    /// Sends a load from `from_id` to `to_id`, and says whether it went.
    fn dispatch_freight(
        &mut self,
        world: &mut World,
        from_id: Entity,
        from_bldg: Building,
        to_id: Entity,
        resource: Resource,
        way: Way,
    ) -> bool {
        let tick = world.tick();
        let class = if resource.is_heavy() {
            VehicleClass::Truck
        } else {
            VehicleClass::Van
        };
        let free_time = way.free_drive_time(world.graph(), class);
        let destination = self.building(to_id).expect("delivery address");
        let (wait, sent) =
            match world.spawn_between(way, 5.0, class, from_bldg.into(), destination.into()) {
                Ok(vehicle) => {
                    // A blocked driveway must never waste a load.
                    if from_bldg.model.spec().processes() {
                        let factory = self
                            .entities
                            .query_one_mut::<&mut Building>(from_id)
                            .unwrap();
                        factory.stock.0 -= 1;
                    }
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
                    self.production.remove(&from_id);
                    if self.generated_play() {
                        self.freight.next_dispatch.remove(&from_id);
                        return true;
                    }
                    let jitter = self.rng.between(0.85, 1.15);
                    let load_time =
                        tuning::with(|tuning| tuning.freight.load_time(from_bldg.taken));
                    (load_time * jitter, true)
                }
                Err(SpawnError::Blocked) => {
                    if self.generated_play() {
                        self.blocked_exits.insert(from_id);
                    }
                    (RETRY_BLOCKED, false)
                }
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
        let model = self.building(trip.to).expect("delivery address").model;
        let order = Order::for_load(trip.to, model, trip.resource);
        self.freight
            .outbound
            .entry(trip.from)
            .or_default()
            .record(tick, ratio);
        self.freight
            .inbound
            .entry(order)
            .or_default()
            .record(tick, ratio);
        self.freight
            .links
            .entry((trip.from, trip.to))
            .or_default()
            .record(tick, ratio);
        self.count_farm_delivery(trip.from, trip.to);
        self.delivered(order, tick);
        // Mark both producer and consumer as active for the level mission.
        for id in [trip.from, trip.to] {
            if let Ok(bldg) = self.entities.query_one_mut::<&mut Building>(id) {
                bldg.has_trip = true;
                if id == trip.to && bldg.model.spec().processes() {
                    debug_assert!(bldg.model.spec().inputs.contains(&trip.resource));
                    debug_assert!(!bldg.stock.full());
                    bldg.stock.0 += 1;
                }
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

    /// Every building that makes or takes freight, in the order of the
    /// rows of `supply_sites`, with its output bit and its input bits.
    fn freight_sites(&self) -> Vec<(Entity, Building, u32, u32)> {
        let bit = |resource: Resource| 1u32 << resource as u32;
        let mut sites = Vec::new();
        for (id, building) in self.entities.query::<(Entity, &Building)>().iter() {
            let model = building.model.spec();
            let output = model.output.map_or(0, bit);
            let inputs = model.inputs.iter().fold(0, |mask, &r| mask | bit(r));
            if output | inputs != 0 {
                sites.push((id, *building, output, inputs));
            }
        }
        sites
    }

    /// One row per freight building. Resources are bits so the map can
    /// group nearby sites before matching suppliers to their customers.
    pub fn supply_sites(&self, world: &World) -> Vec<(glam::Vec2, u32, u32, f32)> {
        let tick = world.tick();
        let fresh = delivery_fresh();
        let (mut full, mut room) = (0, 0);
        let mut sites: Vec<_> = self
            .freight_sites()
            .into_iter()
            .map(|(id, building, output, inputs)| {
                if building.stock.full() {
                    full |= inputs;
                } else {
                    room |= inputs;
                }
                let health = self
                    .freight
                    .outbound
                    .get(&id)
                    .filter(|h| tick.saturating_sub(h.last_tick) as f32 * DT <= fresh)
                    .map_or(0.0, |h| (1.0 / h.slowness.max(1.0)).clamp(0.0, 1.0));
                (building.pos, output, inputs, health)
            })
            .collect();
        // The overlay colours links by supplier. A mine with every mill
        // full is waiting for an order, even after its last trip ages out.
        for (_, output, _, health) in &mut sites {
            if *output & full & !room != 0 {
                *health = -1.;
            }
        }
        sites
    }

    /// What is known about loads between each supplier and each building
    /// that takes its goods, as rows of `supply_sites`. A pair left out has
    /// a route, but no load came or is coming lately: a supplier could
    /// deliver there. Routes are checked by reach, never searched, and
    /// once for each supplier's street.
    pub fn supply_pairs(&self, world: &World) -> Vec<(usize, usize, Supply)> {
        let graph = world.graph();
        let tick = world.tick();
        let fresh = delivery_fresh();
        let sites = self.freight_sites();
        let on_the_way: HashSet<_> = self
            .freight
            .active
            .values()
            .map(|trip| (trip.from, trip.to))
            .collect();
        let mut reach = HashMap::new();
        let mut pairs = Vec::new();
        for (i, &(from_id, from, output, _)) in sites.iter().enumerate() {
            if output == 0 {
                continue;
            }
            let street = from.door.segment;
            let live = graph.segment_is_live(street);
            for (j, &(to_id, to, _, inputs)) in sites.iter().enumerate() {
                if i == j || inputs & output == 0 {
                    continue;
                }
                let routed = live
                    && reach
                        .entry(street)
                        .or_insert_with(|| Reach::from(graph, street))
                        .allows(graph, from.door, to.door);
                let delivered = self
                    .freight
                    .links
                    .get(&(from_id, to_id))
                    .map(|h| (h, tick.saturating_sub(h.last_tick) as f32 * DT))
                    .filter(|&(_, age)| age <= fresh);
                let supply = if !routed {
                    Supply::NoRoute
                } else if let Some((health, age)) = delivered {
                    Supply::Delivered {
                        health: 1.0 / health.slowness.max(1.0),
                        age,
                    }
                } else if on_the_way.contains(&(from_id, to_id)) {
                    Supply::OnTheWay
                } else if to.stock.full() {
                    Supply::Full
                } else {
                    continue;
                };
                pairs.push((i, j, supply));
            }
        }
        pairs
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
    use crate::town::tests::{put, street};

    mod production;
    mod supply_control;
    mod supply_map;
    mod supply_trials;

    /// A street with a farm on its south side and two shops on its
    /// north side, the farm with `workers`.
    fn farm_and_shops(workers: u32) -> (World, Town, Entity, [Entity; 2]) {
        let graph = street();
        let mut town = Town::new();
        let farm = put(&mut town, &graph, 60.0, 30.0, Model::Farm);
        let shops =
            [100.0, 220.0].map(|x| put(&mut town, &graph, x, -12.0, Model::SmallCommercial));
        town.end_stroke();
        town.set_deck_enabled(true);
        town.entities
            .query_one_mut::<&mut Building>(farm)
            .unwrap()
            .taken = workers;
        (World::new(graph), town, farm, shops)
    }

    fn run(town: &mut Town, world: &mut World, seconds: f32, mut look: impl FnMut(&Town, u64)) {
        for _ in 0..ticks(seconds) {
            town.step(world);
            look(town, world.tick());
        }
    }

    // Keep a known crew at work for the opening shift, without commute traffic.
    fn staff(town: &mut Town, world: &World, site: Entity, x: f32, count: u32) -> Vec<Entity> {
        let graph = world.graph();
        let door = town.building(site).unwrap().door;
        let y = graph.segment(door.segment).centre.point_at(door.along).y;
        let plot = town
            .site_near(graph, glam::Vec2::new(x, y - 12.), Model::SmallResidential)
            .unwrap();
        let home = town.put_up(graph, plot);
        town.entities
            .query_one_mut::<&mut Building>(home)
            .unwrap()
            .places = count;
        town.entities
            .query_one_mut::<&mut Building>(site)
            .unwrap()
            .taken = 0;
        for _ in 0..count {
            town.move_in(world.graph(), home, 0);
        }
        let people = town.residents(home);
        for &id in &people {
            town.take_job(world.graph(), id, site, 0);
            let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            p.shift = crate::town::DAWN;
            p.bound_for = Some(0);
            p.place = Place::At(site);
            p.wake_at = ticks(WORKDAY);
            town.agenda.push(std::cmp::Reverse((p.wake_at, id)));
        }
        people
    }

    fn start_suppliers(town: &mut Town, suppliers: &[Entity]) {
        town.end_stroke();
        town.set_deck_enabled(true);
        for &id in suppliers {
            town.entities
                .query_one_mut::<&mut Building>(id)
                .unwrap()
                .taken = 3;
        }
    }

    fn chain(
        source: Model,
        processor: Model,
        shop: Model,
    ) -> (World, Town, Entity, Entity, Entity) {
        let graph = street();
        let mut town = Town::new();
        let supplier = put(&mut town, &graph, 50., 30., source);
        let factory = put(&mut town, &graph, 155., 30., processor);
        let customer = put(&mut town, &graph, 246., 24., shop);
        start_suppliers(&mut town, &[supplier, factory]);
        (World::new(graph), town, supplier, factory, customer)
    }

    #[test]
    fn a_nearby_factory_receiving_materials_can_beat_a_cross_town_delivery() {
        let mut graph = street();
        let other = graph.add_node(2000., 0.);
        graph.add_road(crate::graph::NodeId(1), other, 10.);
        let mut town = Town::new();
        let farm = put(&mut town, &graph, 55., 30., Model::Farm);
        let near = put(&mut town, &graph, 155., 30., Model::FoodFactory);
        let shop = put(&mut town, &graph, 245., 24., Model::MediumCommercial);
        let far = put(&mut town, &graph, 1800., 30., Model::FoodFactory);
        start_suppliers(&mut town, &[farm, near, far]);
        let mut world = World::new(graph);
        town.step_freight(&mut world);
        town.entities
            .query_one_mut::<&mut Building>(far)
            .unwrap()
            .stock = Stock(1);
        town.step_freight(&mut world);
        assert!(town.freight.active.values().any(|t| t.to == near));
        assert!(!town.freight.active.values().any(|t| t.to == shop));
        run(&mut town, &mut world, 50., |_, _| {});
        assert!(
            town.freight
                .inbound
                .contains_key(&Order(shop, Some(Resource::Food)))
        );
    }

    #[test]
    fn changing_a_turn_changes_which_supplier_can_take_the_order() {
        let mut graph = crate::graph::Graph::new();
        let junction = graph.add_node(0., 0.);
        let east = graph.add_node(300., 0.);
        let north = graph.add_node(0., 300.);
        let south = graph.add_node(0., -300.);
        let (street, _) = graph.add_road(junction, east, 10.);
        let entry = graph.add_edge(north, junction, 10.);
        graph.add_edge(junction, south, 10.);
        let mut town = Town::new();
        let far = put(&mut town, &graph, 245., 30., Model::Farm);
        let near = put(&mut town, &graph, 30., 65., Model::Farm);
        let shop = put(&mut town, &graph, 80., -12., Model::SmallCommercial);
        start_suppliers(&mut town, &[near, far]);
        let mut world = World::new(graph);
        // The farther farm gets first choice, but must yield to a nearer
        // supplier only while that supplier can turn onto the shop's street.
        assert!(far < near);
        for (allowed, supplier) in [(true, near), (false, far), (true, near)] {
            assert!(world.connect(entry, street, allowed));
            town.step_freight(&mut world);
            assert_eq!(town.active_freight_count(), 1);
            let trip = town.freight.active.values().next().unwrap();
            assert_eq!((trip.from, trip.to), (supplier, shop));
            town.clear_traffic(&mut world);
            town.freight.next_dispatch.clear();
        }
    }

    #[test]
    fn a_closer_supplier_past_the_shop_on_a_one_way_street_cannot_take_the_order() {
        let mut graph = crate::graph::Graph::new();
        let west = graph.add_node(0., 0.);
        let east = graph.add_node(400., 0.);
        graph.add_edge(west, east, 10.);
        let mut town = Town::new();
        let far = put(&mut town, &graph, 55., 30., Model::Farm);
        let near = put(&mut town, &graph, 310., 30., Model::Farm);
        let shop = put(&mut town, &graph, 235., -12., Model::SmallCommercial);
        start_suppliers(&mut town, &[near, far]);
        let mut world = World::new(graph);
        town.step_freight(&mut world);
        assert!(
            town.freight
                .active
                .values()
                .any(|t| t.from == far && t.to == shop)
        );
    }

    #[test]
    fn a_shop_orders_local_fish_before_distant_grain() {
        let graph = street();
        let mut town = Town::new();
        let far = put(&mut town, &graph, 35., 30., Model::Farm);
        let near = put(&mut town, &graph, 205., 30., Model::FishingHarbour);
        put(&mut town, &graph, 240., -12., Model::SmallCommercial);
        start_suppliers(&mut town, &[near, far]);
        let mut world = World::new(graph);
        town.step_freight(&mut world);
        assert!(town.freight.active.values().any(|t| t.from == near));
    }

    #[test]
    fn equally_due_deliveries_go_to_the_nearer_shop_first() {
        let graph = street();
        let mut town = Town::new();
        let farm = put(&mut town, &graph, 60., 30., Model::Farm);
        put(&mut town, &graph, 220., -12., Model::SmallCommercial);
        let near = put(&mut town, &graph, 100., -12., Model::SmallCommercial);
        town.end_stroke();
        town.set_deck_enabled(true);
        town.entities
            .query_one_mut::<&mut Building>(farm)
            .unwrap()
            .taken = 3;
        let mut world = World::new(graph);
        town.step_freight(&mut world);
        assert!(town.freight.active.values().any(|t| t.to == near));
    }

    #[test]
    fn a_lone_truck_is_not_a_traffic_jam() {
        let (mut world, mut town, _, _, _) = chain(
            Model::CopperMine,
            Model::CopperFactory,
            Model::MediumCommercial,
        );
        town.step_freight(&mut world);
        assert_eq!(town.active_freight_count(), 1);
        while world.arrivals().is_empty() && world.time() < 60. {
            world.step();
        }
        let arrival = &world.arrivals()[0];
        let alone = town.freight.active[&arrival.vehicle].free_time;
        assert!(
            (0.95..1.05).contains(&(arrival.travel_time / alone)),
            "{} vs {alone}",
            arrival.travel_time
        );
        assert!(town.freight_arrived(world.tick(), arrival));
        assert!(town.traffic_flow(&world) > 0.95);
    }

    #[test]
    fn shop_orders_accept_different_goods_in_parallel_and_pay_for_each_arrival() {
        use Model::*;
        let graph = street();
        let mut town = Town::new();
        let shop = put(&mut town, &graph, 244., 26., LargeCommercial);
        for (x, y, model) in [
            (45., 30., FoodFactory),
            (125., 30., CopperFactory),
            (200., -30., SteelMill),
            (78., -30., FoodFactory),
        ] {
            let id = put(&mut town, &graph, x, y, model);
            let b = town.entities.query_one_mut::<&mut Building>(id).unwrap();
            b.taken = 3;
            b.stock = Stock(1);
        }
        town.end_stroke();
        town.set_deck_enabled(true);
        let mut world = World::new(graph);
        world.budget_mut().set_free(false);
        let before = world.budget().metres();
        town.step(&mut world);
        assert_eq!(town.active_freight_count(), 3, "{:?}", town.freight.active);
        assert_eq!(town.deliveries(), 0);
        let report = town.report(&world, shop).unwrap();
        for product in ["Food", "Copper goods", "Steel"] {
            let line = report.needs.iter().find(|n| n.title == product).unwrap();
            assert!(line.why.contains("on the way") && line.cost > 0.);
        }
        let bytes = crate::save::save(&world, &town);
        let (mut world, mut town) = crate::save::load(&bytes).unwrap();
        run(&mut town, &mut world, 65., |_, _| {});
        assert_eq!(town.deliveries(), 3, "a second food load must wait");
        assert_eq!(
            world.budget().metres() - before,
            3 * crate::budget::FOR_EACH_LOAD
        );
        let bytes = crate::save::save(&world, &town);
        let (mut world, mut town) = crate::save::load(&bytes).unwrap();
        let report = town.report(&world, shop).unwrap();
        for product in ["Food", "Copper goods", "Steel"] {
            let line = report.needs.iter().find(|n| n.title == product).unwrap();
            assert!(line.why.contains("last load"), "{line:?}");
        }
        // Only the second food factory has stock for a later order.
        run(&mut town, &mut world, 155., |_, _| {});
        assert_eq!(town.deliveries(), 4);
        for need in town.needs(&world, shop) {
            if let Some(goods) = need.product {
                assert_eq!(
                    matches!(
                        need.why,
                        crate::town::Why::Freight {
                            delivery: crate::town::Delivery::Recent { .. },
                            ..
                        }
                    ),
                    goods == Resource::Food,
                    "{need:?}"
                );
            }
        }
        town.remove(world.graph(), shop, world.tick());
        assert_eq!(town.deliveries(), 0);
    }

    #[test]
    fn shop_orders_score_only_the_goods_received() {
        use Model::*;
        for (model, count) in [(MediumCommercial, 2), (LargeCommercial, 3)] {
            let (mut world, mut town, _, _, shop) = chain(Farm, FoodFactory, model);
            let supply = |town: &Town, world: &World| {
                town.report(world, shop)
                    .unwrap()
                    .needs
                    .into_iter()
                    .filter(|n| ["Food", "Copper goods", "Steel"].contains(&n.title))
                    .collect::<Vec<_>>()
            };
            let missing = supply(&town, &world);
            assert_eq!(missing.len(), count);
            assert!((missing.iter().map(|n| n.cost).sum::<f32>() - 0.26).abs() < 0.001);
            run(&mut town, &mut world, 250., |_, _| {});
            for line in supply(&town, &world) {
                if line.title == "Food" {
                    assert!(line.why.contains("last load"));
                    assert!(line.cost < 0.26 / count as f32);
                } else {
                    assert!(line.why.contains("No supplier"));
                    assert!((line.cost - 0.26 / count as f32).abs() < 0.001);
                }
            }
        }
    }

    #[test]
    fn factories_wait_for_an_input_and_use_each_delivery_once() {
        use Model::*;
        for (supplier, processor, shop) in [
            (Farm, FoodFactory, MediumCommercial),
            (FishingHarbour, FoodFactory, MediumCommercial),
            (CopperMine, CopperFactory, MediumCommercial),
            (IronMine, SteelMill, LargeCommercial),
        ] {
            let (mut world, mut town, source, factory, customer) = chain(supplier, processor, shop);
            town.step(&mut world);
            assert!(town.freight.active.values().any(|t| t.to == factory));
            assert!(
                !town.freight.active.values().any(|t| t.from == factory),
                "{processor:?} shipped before its input arrived"
            );
            town.entities
                .query_one_mut::<&mut Building>(source)
                .unwrap()
                .taken = 0;
            run(&mut town, &mut world, 300., |_, _| {});
            assert_eq!(town.freight.inbound[&Order(factory, None)].count, 1);
            assert_eq!(
                town.freight.inbound[&Order(customer, processor.spec().output)].count,
                1
            );
        }
    }

    #[test]
    fn a_blocked_driveway_preserves_the_next_load() {
        let (mut world, mut town, source, factory, shop) = chain(
            Model::CopperMine,
            Model::CopperFactory,
            Model::MediumCommercial,
        );
        town.remove(world.graph(), source, world.tick());
        town.entities
            .query_one_mut::<&mut Building>(factory)
            .unwrap()
            .stock = Stock(2);
        let b = town.building(factory).unwrap();
        let dest = town.building(shop).unwrap();
        // Another van has just pulled out of the same drive.
        let way = fast_way(&world, b.door, dest.door).unwrap();
        world
            .spawn_between(way, 5., VehicleClass::Van, b.into(), dest.into())
            .unwrap();
        town.step_freight(&mut world);
        assert!(town.freight.active.is_empty());
        assert_eq!(town.building(factory).unwrap().stock, Stock(2));
        run(&mut town, &mut world, 300., |_, _| {});
        assert_eq!(
            town.freight.inbound[&Order(shop, Some(Resource::CopperGoods))].count,
            2
        );
        assert_eq!(town.building(factory).unwrap().stock, Stock(0));
    }

    #[test]
    fn an_interrupted_input_does_not_feed_a_factory() {
        let (mut world, mut town, source, factory, _) = chain(
            Model::CopperMine,
            Model::CopperFactory,
            Model::MediumCommercial,
        );
        town.step(&mut world);
        assert!(town.freight.active.values().any(|t| t.to == factory));
        town.clear_traffic(&mut world);
        town.remove(world.graph(), source, world.tick());
        run(&mut town, &mut world, 180., |_, _| {});
        assert_eq!(town.deliveries(), 0);
        let stock = town.report(&world, factory).unwrap().stock.unwrap();
        assert!(
            stock.contains("0 of 2") && stock.contains("copper ore"),
            "{stock}"
        );
    }

    #[test]
    fn a_full_factory_stops_ordering_until_a_customer_appears() {
        let (mut world, mut town, mine, factory, customer) =
            chain(Model::IronMine, Model::SteelMill, Model::LargeCommercial);
        town.remove(world.graph(), customer, world.tick());
        run(&mut town, &mut world, 420., |_, _| {});
        assert_eq!(town.freight.inbound[&Order(factory, None)].count, 2);
        assert_eq!(town.supply_links(&world)[0].2, -1., "the mill is full");
        for id in [mine, factory] {
            let report = town.report(&world, id).unwrap();
            let need = report
                .needs
                .iter()
                .find(|need| need.title.starts_with("Goods"))
                .unwrap();
            assert_eq!(need.cost, 0., "{need:?}");
        }
        let stock = town.report(&world, factory).unwrap().stock.unwrap();
        assert!(
            stock.contains("2 of 2") && stock.contains("No buyer"),
            "{stock}"
        );
        let (mut world, mut town) = crate::save::load(&crate::save::save(&world, &town)).unwrap();
        assert!(town.building(factory).unwrap().stock.full());
        town.set_deck_enabled(false);
        let shop = put(&mut town, world.graph(), 246., 24., Model::LargeCommercial);
        town.set_deck_enabled(true);
        run(&mut town, &mut world, 10., |_, _| {});
        let mill = town.building(factory).unwrap().pos;
        let incoming = town
            .supply_links(&world)
            .into_iter()
            .find(|link| link.1 == mill)
            .unwrap();
        assert!(incoming.2 >= 0., "the mill has room again");
        run(&mut town, &mut world, 290., |_, _| {});
        assert!(town.freight.inbound[&Order(shop, Some(Resource::Steel))].count > 2);
        assert!(town.freight.inbound[&Order(factory, None)].count > 2);
    }

    #[test]
    fn a_producer_with_no_workers_sends_no_loads() {
        let (mut world, mut town, ..) = farm_and_shops(0);
        run(&mut town, &mut world, 300.0, |town, _| {
            assert_eq!(town.active_freight_count(), 0);
        });
    }

    #[test]
    fn a_load_goes_only_to_a_building_that_wants_one_and_keeps_it_supplied() {
        let (mut world, mut town, _, shops) = farm_and_shops(3);
        let (want_after, fresh) =
            tuning::with(|tuning| (tuning.freight.want_after, tuning.freight.delivery_fresh));
        let seconds = 900.0;
        run(&mut town, &mut world, seconds, |town, tick| {
            for shop in shops {
                let on_the_way = town.freight.active.values().filter(|trip| trip.to == shop);
                assert!(on_the_way.count() <= 1, "two loads on the way to one shop");
                if let Some(health) = town.freight.inbound.get(&Order(shop, None)) {
                    let waited = tick.saturating_sub(health.last_tick) as f32 * DT;
                    assert!(waited <= fresh, "a shop waited {waited} s");
                }
            }
        });
        for shop in shops {
            let loads = town
                .freight
                .inbound
                .get(&Order(shop, None))
                .map_or(0, |health| health.count);
            let most = (seconds / want_after) as u32 + 1;
            assert!((1..=most).contains(&loads), "{loads} loads to one shop");
        }
    }
}
