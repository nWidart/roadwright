//! Level missions, city-wide traffic flow and itemized building satisfaction.
//!
//! Everything here is worked out on demand from the live buildings, roads,
//! traffic delays and pollution fields so no per-junction or per-building
//! cache can ever go stale across road edits.

use std::collections::{HashMap, HashSet, VecDeque};

use glam::Vec2;
use hecs::Entity;

use crate::catalogue::{Kind, Model, Resource};
use crate::graph::{Graph, SegmentId};
use crate::progress::{self, LevelSpec};
use crate::world::{DT, World};

use super::logistics::DELIVERY_FRESH;
use super::{Building, Person, Town};

/// How far a commercial building counts as "nearby" for residential blocks, m.
const NEARBY_COMMERCIAL_REACH: f32 = 420.0;
/// How long all mission checks must stay met before advancing a level, s.
const LEVEL_HOLD_SECONDS: f32 = 3.0;

/// One reason why city-wide building satisfaction is below 100%.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PenaltyKind {
    NearbyCommercial,
    WorkplaceAccess,
    MapWideAccess,
    WorkerAccess,
    SupplyDelivery,
    AirPollution,
    NoisePollution,
}

impl PenaltyKind {
    pub fn label(self) -> &'static str {
        match self {
            PenaltyKind::NearbyCommercial => "Access to nearby commercial",
            PenaltyKind::WorkplaceAccess => "Access to workplace",
            PenaltyKind::MapWideAccess => "Map-wide access",
            PenaltyKind::WorkerAccess => "Access to workers",
            PenaltyKind::SupplyDelivery => "Supply delivery",
            PenaltyKind::AirPollution => "Air pollution",
            PenaltyKind::NoisePollution => "Noise pollution",
        }
    }

    pub fn code(self) -> u32 {
        match self {
            PenaltyKind::NearbyCommercial => 0,
            PenaltyKind::WorkplaceAccess => 1,
            PenaltyKind::MapWideAccess => 2,
            PenaltyKind::WorkerAccess => 3,
            PenaltyKind::SupplyDelivery => 4,
            PenaltyKind::AirPollution => 5,
            PenaltyKind::NoisePollution => 6,
        }
    }
}

/// One itemized satisfaction deduction shown under the mission card, with
/// the position of the worst-affected building for its 🔍 focus button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SatisfactionPenalty {
    pub kind: PenaltyKind,
    /// City-wide satisfaction share lost to this factor (0.0..=1.0).
    pub impact: f32,
    /// Worst-affected building's map position.
    pub focus: Option<Vec2>,
}

/// Live snapshot of the active City Level mission card.
#[derive(Clone, Debug, PartialEq)]
pub struct MissionStatus {
    pub level: u32,
    pub next_badge: &'static str,
    pub all_placed: bool,
    pub unplaced_count: u32,
    pub placed_count: u32,
    pub all_new_active: bool,
    pub inactive_building: Option<Vec2>,
    pub target_flow: f32,
    pub traffic_flow: f32,
    pub target_satisfaction: f32,
    pub satisfaction: f32,
    pub penalties: Vec<SatisfactionPenalty>,
    /// 0.0..=1.0 progress while all four mission requirements are met.
    pub hold_progress: f32,
}

/// Notice emitted once when the city levels up, so the UI can celebrate it.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelUp {
    pub new_level: u32,
    pub money_awarded: i32,
    pub tile_tokens: u32,
    pub buildings_added: u32,
}

impl Town {
    /// Current City Level (1-based).
    pub fn level(&self) -> u32 {
        self.level
    }

    /// How many buildings of `model` remain unplaced in the player's deck.
    pub fn deck_count(&self, model: Model) -> u32 {
        self.deck[model.index()]
    }

    /// All deck counts in `Model::ALL` order.
    pub fn deck(&self) -> &[u32; Model::ALL.len()] {
        &self.deck
    }

    /// Total number of unplaced buildings left in the deck.
    pub fn unplaced_buildings(&self) -> u32 {
        self.deck.iter().sum()
    }

    /// Whether the finite building deck is enforced (false in sandbox / tests).
    pub fn deck_enabled(&self) -> bool {
        self.deck_enabled
    }

    /// Enables or disables the finite building deck.
    pub fn set_deck_enabled(&mut self, enabled: bool) {
        self.deck_enabled = enabled;
    }

    /// Loads the starting Level 1 building deck and resets level progression.
    pub fn init_level_one_deck(&mut self) {
        self.level = 1;
        self.deck = [0; Model::ALL.len()];
        self.deck_enabled = true;
        self.mission_hold = 0.0;
        let spec = progress::level_spec(1);
        for &(model, count) in spec.buildings {
            self.deck[model.index()] += count;
        }
    }

    /// Consumes the latest level-up notice, if one occurred since the last check.
    pub fn take_level_up(&mut self) -> Option<LevelUp> {
        self.last_level_up.take()
    }

    /// Live city-wide traffic flow score in `0.0..=1.0` (higher is better).
    ///
    /// Calculated from the inverse of average travel slowness across all
    /// commuters and freight trucks, blended cleanly with current live lane
    /// congestion so road fixes show up immediately.
    pub fn traffic_flow(&self, world: &World) -> f32 {
        let drive_flow = self
            .commute(world.tick())
            .map(|ratio| (1.0 / ratio.max(1.0)).clamp(0.0, 1.0));
        // Live network fluidity across lanes that currently carry traffic.
        let graph = world.graph();
        let (mut free_sum, mut actual_sum) = (0.0f32, 0.0f32);
        for seg_id in graph.live_segments() {
            let seg = graph.segment(seg_id);
            for edge_id in seg.edges() {
                if world.flow(edge_id) > 0.01 {
                    let edge = graph.edge(edge_id);
                    let free = edge.length / edge.speed_limit.max(1.0);
                    let delay = world.delay(edge_id);
                    free_sum += free;
                    actual_sum += free + delay;
                }
            }
        }
        let live_flow = (actual_sum > 0.0).then(|| (free_sum / actual_sum).clamp(0.0, 1.0));
        match (drive_flow, live_flow) {
            (Some(d), Some(l)) => (0.55 * d + 0.45 * l).clamp(0.0, 1.0),
            (Some(d), None) => d,
            (None, Some(l)) => l,
            (None, None) => 1.0,
        }
    }

    /// Evaluates the current City Level mission card on demand.
    pub fn mission_status(&self, world: &World) -> MissionStatus {
        let spec: LevelSpec = progress::level_spec(self.level);
        let unplaced_count = if self.deck_enabled {
            self.unplaced_buildings()
        } else {
            0
        };
        let all_placed = unplaced_count == 0;

        let buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, b)| (id, *b))
            .collect();
        let placed_count = buildings.len() as u32;

        // Every building placed at the current level must have completed at
        // least one resident, worker, shopper or freight trip.
        let mut inactive_building: Option<Vec2> = None;
        for &(_, b) in &buildings {
            if b.placed_at_level >= self.level && !b.has_trip {
                inactive_building = Some(b.pos);
                break;
            }
        }
        let all_new_active = !buildings.is_empty() && inactive_building.is_none();

        let traffic_flow = self.traffic_flow(world);
        let (satisfaction, penalties) = self.evaluate_satisfaction(world, &buildings);

        MissionStatus {
            level: self.level,
            next_badge: spec.next_badge,
            all_placed,
            unplaced_count,
            placed_count,
            all_new_active,
            inactive_building,
            target_flow: spec.target_flow,
            traffic_flow,
            target_satisfaction: spec.target_satisfaction,
            satisfaction,
            penalties,
            hold_progress: (self.mission_hold / LEVEL_HOLD_SECONDS).clamp(0.0, 1.0),
        }
    }

    /// Checks whether the city meets all mission gates and advances to the
    /// next level once held briefly.
    pub(super) fn check_level_up(&mut self, world: &mut World) {
        if !self.deck_enabled {
            return;
        }
        let status = self.mission_status(world);
        let met = status.all_placed
            && status.all_new_active
            && status.traffic_flow >= status.target_flow
            && status.satisfaction >= status.target_satisfaction;
        if met {
            self.mission_hold += DT;
            if self.mission_hold >= LEVEL_HOLD_SECONDS {
                self.advance_level(world);
            }
        } else {
            self.mission_hold = 0.0;
        }
    }

    /// Advances to the next city level: hands out its building batch, money
    /// reward and map tile unlock token.
    pub fn advance_level(&mut self, world: &mut World) {
        self.level += 1;
        self.mission_hold = 0.0;
        let spec = progress::level_spec(self.level);
        let mut added = 0u32;
        for &(model, count) in spec.buildings {
            self.deck[model.index()] += count;
            added += count;
        }
        let money = world.budget_mut().award_level(spec.money_reward);
        world.terrain_mut().tiles.tokens += spec.tile_tokens;
        self.last_level_up = Some(LevelUp {
            new_level: self.level,
            money_awarded: money,
            tile_tokens: spec.tile_tokens,
            buildings_added: added,
        });
    }

    /// Computes city-wide building satisfaction (`0.0..=1.0`) and the
    /// breakdown of penalties with worst-affected building locations.
    fn evaluate_satisfaction(
        &self,
        world: &World,
        buildings: &[(Entity, Building)],
    ) -> (f32, Vec<SatisfactionPenalty>) {
        if buildings.is_empty() {
            return (1.0, Vec::new());
        }
        let graph = world.graph();
        let tick = world.tick();

        // Connected road components (undirected over live segments) for
        // fast map-wide reachability checks.
        let components = road_components(graph);

        let commercials: Vec<(Entity, Building)> = buildings
            .iter()
            .copied()
            .filter(|(_, b)| b.kind == Kind::Commercial)
            .collect();
        let workplaces: Vec<(Entity, Building)> = buildings
            .iter()
            .copied()
            .filter(|(_, b)| b.model.has_jobs())
            .collect();
        let residentials: Vec<(Entity, Building)> = buildings
            .iter()
            .copied()
            .filter(|(_, b)| b.kind == Kind::Residential)
            .collect();

        // Which resources currently have a supplier and/or consumer standing.
        let mut produced: HashSet<Resource> = HashSet::new();
        let mut consumed: HashSet<Resource> = HashSet::new();
        for &(_, b) in buildings {
            let spec = b.model.spec();
            if let Some(out) = spec.output {
                produced.insert(out);
            }
            for &inp in spec.inputs {
                consumed.insert(inp);
            }
        }

        // Per-home and per-workplace average commute slowness.
        let mut home_commute: HashMap<Entity, (f32, u32)> = HashMap::new();
        let mut work_commute: HashMap<Entity, (f32, u32)> = HashMap::new();
        for person in self.entities.query::<&Person>().iter() {
            if person.commute_measured() {
                let h = home_commute.entry(person.home).or_default();
                h.0 += person.commute;
                h.1 += 1;
                if let Some(work) = person.work {
                    let w = work_commute.entry(work).or_default();
                    w.0 += person.commute;
                    w.1 += 1;
                }
            }
        }

        // Track cumulative city-wide penalty share and worst building per kind.
        let mut totals: HashMap<PenaltyKind, (f32, f32, Option<Vec2>)> = HashMap::new();
        let mut add_penalty = |kind: PenaltyKind, amount: f32, pos: Vec2| {
            if amount <= 0.001 {
                return;
            }
            let entry = totals.entry(kind).or_insert((0.0, 0.0, None));
            entry.0 += amount;
            if amount > entry.1 {
                entry.1 = amount;
                entry.2 = Some(pos);
            }
        };

        let mut sat_sum = 0.0f32;
        let total_buildings = buildings.len() as f32;

        for &(id, b) in buildings {
            let my_comp = components.get(&b.door.segment).copied();
            let on_live_road = my_comp.is_some();
            let mut pen_total = 0.0f32;

            let mut apply = |kind: PenaltyKind, raw: f32| {
                let clamped = raw.clamp(0.0, 1.0 - pen_total);
                pen_total += clamped;
                add_penalty(kind, clamped / total_buildings, b.pos);
            };

            match b.kind {
                Kind::Residential => {
                    // 1. Access to nearby commercial.
                    if !commercials.is_empty() {
                        let near_connected = commercials.iter().any(|&(_, c)| {
                            on_live_road
                                && components.get(&c.door.segment).copied() == my_comp
                                && c.pos.distance(b.pos) <= NEARBY_COMMERCIAL_REACH
                        });
                        if !near_connected {
                            apply(PenaltyKind::NearbyCommercial, 0.22);
                        }
                    }

                    // 2. Access to workplace.
                    if !workplaces.is_empty() {
                        let has_road = on_live_road
                            && workplaces
                                .iter()
                                .any(|&(_, w)| components.get(&w.door.segment).copied() == my_comp);
                        if !has_road {
                            apply(PenaltyKind::WorkplaceAccess, 0.30);
                        } else if let Some(&(sum, cnt)) = home_commute.get(&id) {
                            let avg = sum / cnt as f32;
                            let slow_pen = ((avg - 1.35) * 0.18).clamp(0.0, 0.25);
                            apply(PenaltyKind::WorkplaceAccess, slow_pen);
                        }
                    }

                    // 3. Map-wide access (share of all buildings reachable).
                    if buildings.len() > 1 {
                        let reachable = if let Some(c) = my_comp {
                            buildings
                                .iter()
                                .filter(|(_, other)| {
                                    components.get(&other.door.segment).copied() == Some(c)
                                })
                                .count()
                        } else {
                            0
                        };
                        let share = reachable as f32 / total_buildings;
                        if share < 0.95 {
                            apply(PenaltyKind::MapWideAccess, (1.0 - share) * 0.25);
                        }
                    }

                    // 4. Air pollution.
                    if b.air_pollution > 0.01 {
                        apply(PenaltyKind::AirPollution, b.air_pollution.min(0.45));
                    }

                    // 5. Noise pollution (roads + nearby noisy industry).
                    let noise = self.road_noise(id, world) + b.work_noise();
                    if noise > 0.02 {
                        apply(PenaltyKind::NoisePollution, noise.min(0.35));
                    }
                }
                Kind::Office => {
                    // Office: access to workers.
                    let worker_pen = worker_access_penalty(
                        &b,
                        on_live_road,
                        my_comp,
                        &residentials,
                        &components,
                        work_commute.get(&id).copied(),
                    );
                    apply(PenaltyKind::WorkerAccess, worker_pen);
                }
                Kind::Commercial => {
                    // Commercial: workers + shoppers + goods supply.
                    let worker_pen = worker_access_penalty(
                        &b,
                        on_live_road,
                        my_comp,
                        &residentials,
                        &components,
                        work_commute.get(&id).copied(),
                    );
                    apply(PenaltyKind::WorkerAccess, worker_pen * 0.65);

                    // Supply delivery if any matching producer exists on the map.
                    let needs_supply = b
                        .model
                        .spec()
                        .inputs
                        .iter()
                        .any(|res| produced.contains(res));
                    if needs_supply {
                        let supply_pen = supply_penalty(
                            self.freight.inbound.get(&id).copied(),
                            tick,
                            on_live_road,
                        );
                        apply(PenaltyKind::SupplyDelivery, supply_pen * 0.40);
                    }
                }
                Kind::Production => {
                    // Production: workers + air pollution (for Farms) + freight supply flow.
                    let worker_pen = worker_access_penalty(
                        &b,
                        on_live_road,
                        my_comp,
                        &residentials,
                        &components,
                        work_commute.get(&id).copied(),
                    );
                    apply(PenaltyKind::WorkerAccess, worker_pen * 0.65);

                    if b.model == Model::Farm && b.air_pollution > 0.01 {
                        apply(PenaltyKind::AirPollution, (b.air_pollution * 1.2).min(0.5));
                    }

                    let spec = b.model.spec();
                    // Inbound raw inputs (for FoodFactory, CopperFactory, SteelMill).
                    let has_upstream = spec.inputs.iter().any(|res| produced.contains(res));
                    if has_upstream {
                        let in_pen = supply_penalty(
                            self.freight.inbound.get(&id).copied(),
                            tick,
                            on_live_road,
                        );
                        apply(PenaltyKind::SupplyDelivery, in_pen * 0.35);
                    }
                    // Outbound freight (if any matching consumer stands on the map).
                    let has_downstream = spec.output.is_some_and(|out| consumed.contains(&out));
                    if has_downstream {
                        let out_pen = supply_penalty(
                            self.freight.outbound.get(&id).copied(),
                            tick,
                            on_live_road,
                        );
                        apply(PenaltyKind::SupplyDelivery, out_pen * 0.30);
                    }
                }
            }

            sat_sum += (1.0 - pen_total).clamp(0.0, 1.0);
        }

        let satisfaction = (sat_sum / total_buildings).clamp(0.0, 1.0);
        let mut penalties: Vec<SatisfactionPenalty> = totals
            .into_iter()
            .filter(|&(_, (impact, _, _))| impact >= 0.005)
            .map(|(kind, (impact, _, focus))| SatisfactionPenalty {
                kind,
                impact,
                focus,
            })
            .collect();
        penalties.sort_by(|a, b| b.impact.total_cmp(&a.impact));
        (satisfaction, penalties)
    }
}

/// How much satisfaction a workplace loses due to worker staffing or slow
/// worker commutes (`0.0..=0.8`).
fn worker_access_penalty(
    b: &Building,
    on_live_road: bool,
    my_comp: Option<u32>,
    residentials: &[(Entity, Building)],
    components: &HashMap<SegmentId, u32>,
    commute: Option<(f32, u32)>,
) -> f32 {
    if !on_live_road {
        return 0.8;
    }
    let connected_homes = residentials
        .iter()
        .any(|&(_, r)| components.get(&r.door.segment).copied() == my_comp);
    if !connected_homes {
        return 0.65;
    }
    let staffing = if b.places > 0 {
        (b.taken as f32 / b.places as f32).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut pen = (1.0 - staffing) * 0.35;
    if let Some((sum, cnt)) = commute {
        let avg = sum / cnt as f32;
        pen += ((avg - 1.35) * 0.2).clamp(0.0, 0.35);
    }
    pen.clamp(0.0, 0.8)
}

/// How much satisfaction a building loses from missing or delayed freight
/// deliveries (`0.0..=1.0`).
fn supply_penalty(
    health: Option<super::logistics::DeliveryHealth>,
    tick: u64,
    on_live_road: bool,
) -> f32 {
    if !on_live_road {
        return 1.0;
    }
    let Some(h) = health else {
        return 0.65;
    };
    let age = tick.saturating_sub(h.last_tick) as f32 * DT;
    if age > DELIVERY_FRESH {
        return 0.65;
    }
    ((h.slowness - 1.3) * 0.35).clamp(0.0, 0.7)
}

/// Labels every live road segment with an undirected connected-component id.
fn road_components(graph: &Graph) -> HashMap<SegmentId, u32> {
    let mut comp = HashMap::new();
    let mut next_id = 0u32;
    let mut queue = VecDeque::new();
    for seg in graph.live_segments() {
        if comp.contains_key(&seg) {
            continue;
        }
        let cid = next_id;
        next_id += 1;
        comp.insert(seg, cid);
        queue.push_back(seg);
        while let Some(cur) = queue.pop_front() {
            let s = graph.segment(cur);
            for node in [s.from, s.to] {
                for other in graph.live_segments() {
                    if let std::collections::hash_map::Entry::Vacant(entry) = comp.entry(other) {
                        let os = graph.segment(other);
                        if os.from == node || os.to == node {
                            entry.insert(cid);
                            queue.push_back(other);
                        }
                    }
                }
            }
        }
    }
    comp
}
