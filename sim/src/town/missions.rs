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
use crate::progress;
use crate::world::{DT, World};

use super::logistics::delivery_fresh;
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
        for (model, count) in spec.buildings {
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
            next_badge: progress::next_badge(self.level),
            all_placed,
            unplaced_count,
            placed_count,
            all_new_active,
            inactive_building,
            target_flow: progress::target_flow(self.level),
            traffic_flow,
            target_satisfaction: progress::target_satisfaction(self.level),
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
        for (model, count) in spec.buildings {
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
    /// breakdown of penalties with worst-affected building locations: the
    /// mean of what each building's needs leave it, as `needs` gives them.
    fn evaluate_satisfaction(
        &self,
        world: &World,
        buildings: &[(Entity, Building)],
    ) -> (f32, Vec<SatisfactionPenalty>) {
        if buildings.is_empty() {
            return (1.0, Vec::new());
        }
        let survey = self.survey(world, buildings);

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
        // One list for the needs of each building in turn, as this runs
        // every step.
        let mut needs = Vec::new();
        for (id, b) in buildings {
            needs.clear();
            self.needs_in(&survey, world, *id, b, &mut needs);
            for need in &needs {
                add_penalty(need.kind, need.cost / total_buildings, b.pos);
            }
            sat_sum += satisfaction(&needs);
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

    /// What a building needs, met or not, and what each costs it now.
    /// Empty if it is not a building.
    pub fn needs(&self, world: &World, building: Entity) -> Vec<Need> {
        let Some(found) = self.building(building) else {
            return Vec::new();
        };
        let buildings: Vec<(Entity, Building)> = (self.entities.query::<(Entity, &Building)>())
            .iter()
            .map(|(id, b)| (id, *b))
            .collect();
        let survey = self.survey(world, &buildings);
        let mut needs = Vec::new();
        self.needs_in(&survey, world, building, &found, &mut needs);
        needs
    }

    /// What the needs of every building depend on, worked out once for all
    /// of them.
    fn survey(&self, world: &World, buildings: &[(Entity, Building)]) -> Survey {
        let components = road_components(world.graph());
        let mut survey = Survey {
            buildings: buildings.len(),
            ..Survey::default()
        };
        for (_, b) in buildings {
            let spec = b.model.spec();
            survey.produced.extend(spec.output);
            survey.consumed.extend(spec.inputs.iter().copied());
            let comp = components.get(&b.door.segment).copied();
            if let Some(comp) = comp {
                *survey.on_roads.entry(comp).or_default() += 1;
            }
            match b.kind {
                Kind::Residential => survey.homes.push(comp),
                Kind::Commercial => survey.shops.push((comp, b.pos)),
                _ => {}
            }
            if b.model.has_jobs() {
                survey.workplaces.push(comp);
            }
        }
        survey.components = components;
        // How many times as long as alone the measured drives to work take,
        // summed with their count, by home and by workplace.
        for person in self.entities.query::<&Person>().iter() {
            if person.commute_measured() {
                let add = |sums: &mut HashMap<Entity, (f32, u32)>, at: Entity| {
                    let sum = sums.entry(at).or_default();
                    sum.0 += person.commute;
                    sum.1 += 1;
                };
                add(&mut survey.home_commute, person.home);
                if let Some(work) = person.work {
                    add(&mut survey.work_commute, work);
                }
            }
        }
        survey
    }

    /// Adds the needs of one building to `needs`, as `needs` gives them.
    /// Each costs no more than what those before it leave.
    fn needs_in(
        &self,
        survey: &Survey,
        world: &World,
        id: Entity,
        b: &Building,
        needs: &mut Vec<Need>,
    ) {
        let tick = world.tick();
        let comp = survey.components.get(&b.door.segment).copied();
        // Whether a building whose roads have the label `other` is joined
        // to this one by road.
        let joined = |other: Option<u32>| comp.is_some() && other == comp;
        // Why a building reaches none of a kind: it is on no road, or its
        // roads lead to none.
        let cut_off = if comp.is_some() {
            Why::NotJoined
        } else {
            Why::NoRoad
        };
        let mut lost = 0.0;
        let mut need = |kind: PenaltyKind, raw: f32, why: Why| {
            let cost = raw.clamp(0.0, 1.0 - lost);
            lost += cost;
            needs.push(Need { kind, cost, why });
        };
        let average = |sums: &HashMap<Entity, (f32, u32)>| {
            sums.get(&id).map(|&(sum, count)| sum / count as f32)
        };
        let workers = || {
            let homes = survey.homes.iter().copied();
            worker_need(
                b,
                comp,
                homes,
                joined,
                cut_off,
                average(&survey.work_commute),
            )
        };
        let freight = |out: bool| {
            if comp.is_none() {
                return (1.0, Why::NoRoad);
            }
            let health = match out {
                true => self.freight.outbound.get(&id),
                false => self.freight.inbound.get(&id),
            };
            let delivery = delivery(health.copied(), tick);
            (delivery_cost(delivery), Why::Freight { out, delivery })
        };
        let spec = b.model.spec();

        match b.kind {
            Kind::Residential => {
                if !survey.shops.is_empty() {
                    let (mut any, mut near) = (false, false);
                    for &(other, at) in &survey.shops {
                        if joined(other) {
                            any = true;
                            near |= at.distance(b.pos) <= NEARBY_COMMERCIAL_REACH;
                        }
                    }
                    let (cost, why) = match (any, near) {
                        (_, true) => (0.0, Why::Near),
                        (true, false) => (SHOP_COST, Why::TooFar),
                        (false, _) => (SHOP_COST, cut_off),
                    };
                    need(PenaltyKind::NearbyCommercial, cost, why);
                }
                if !survey.workplaces.is_empty() {
                    if survey.workplaces.iter().any(|&other| joined(other)) {
                        let drives = average(&survey.home_commute);
                        let cost =
                            drives.map_or(0.0, |avg| ((avg - FAIR_DRIVE) * 0.18).clamp(0.0, 0.25));
                        need(PenaltyKind::WorkplaceAccess, cost, Why::Drives(drives));
                    } else {
                        need(PenaltyKind::WorkplaceAccess, 0.30, cut_off);
                    }
                }
                if survey.buildings > 1 {
                    let reached = comp.map_or(0, |comp| survey.on_roads[&comp]);
                    let share = reached as f32 / survey.buildings as f32;
                    let cost = if share < 0.95 {
                        (1.0 - share) * 0.25
                    } else {
                        0.0
                    };
                    need(PenaltyKind::MapWideAccess, cost, Why::Reaches(share));
                }
                let air = b.air_pollution;
                let cost = if air > 0.01 { air.min(0.45) } else { 0.0 };
                need(PenaltyKind::AirPollution, cost, Why::Air);
                let (road, road_noise) = self
                    .loudest_road(id, world)
                    .map_or((None, 0.0), |(road, noise)| (Some(road), noise));
                let noise = road_noise + b.work_noise();
                let cost = if noise > 0.02 { noise.min(0.35) } else { 0.0 };
                let road = road.filter(|_| road_noise >= b.work_noise());
                need(PenaltyKind::NoisePollution, cost, Why::Noise { road });
            }
            Kind::Office => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost, why);
            }
            Kind::Commercial => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost * 0.65, why);
                // Supply counts once a producer of what it takes stands.
                if spec.inputs.iter().any(|res| survey.produced.contains(res)) {
                    let (cost, why) = freight(false);
                    need(PenaltyKind::SupplyDelivery, cost * 0.40, why);
                }
            }
            Kind::Production => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost * 0.65, why);
                if b.model == Model::Farm {
                    let air = b.air_pollution;
                    let cost = if air > 0.01 {
                        (air * 1.2).min(0.5)
                    } else {
                        0.0
                    };
                    need(PenaltyKind::AirPollution, cost, Why::Air);
                }
                // Raw goods in, once a supplier stands, and goods out, once
                // a building that takes them stands.
                if spec.inputs.iter().any(|res| survey.produced.contains(res)) {
                    let (cost, why) = freight(false);
                    need(PenaltyKind::SupplyDelivery, cost * 0.35, why);
                }
                if spec
                    .output
                    .is_some_and(|out| survey.consumed.contains(&out))
                {
                    let (cost, why) = freight(true);
                    need(PenaltyKind::SupplyDelivery, cost * 0.30, why);
                }
            }
        }
    }
}

/// What a home without a shop near loses.
const SHOP_COST: f32 = 0.22;
/// Drives to work that take up to this many times as long as on empty
/// roads cost nothing.
pub const FAIR_DRIVE: f32 = 1.35;
/// A need that costs less than this is met.
pub const MET: f32 = 0.005;

/// Something a building needs, and how much of its satisfaction it costs
/// now: nothing when the need is met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
    pub kind: PenaltyKind,
    /// The share of the building's satisfaction it costs (0.0..=1.0).
    pub cost: f32,
    pub why: Why,
}

/// What decides how much a need costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// The building stands on no road.
    NoRoad,
    /// Its roads lead to no building of the kind it needs.
    NotJoined,
    /// Its roads lead to a shop, but none near enough.
    TooFar,
    /// A shop is near enough, and its roads lead there.
    Near,
    /// How many times as long as on empty roads the drives to work of those
    /// who live there take. `None` until one of them has driven to work.
    Drives(Option<f32>),
    /// The share of its jobs that are filled, and how many times as long as
    /// on empty roads its workers' drives take, once measured.
    Staff { filled: f32, drives: Option<f32> },
    /// The share of the town's buildings its roads lead to.
    Reaches(f32),
    /// Smoke, from the building that `look_round` measured it from.
    Air,
    /// Noise: from the loudest fast road it hears, when that is louder than
    /// the noisy work near it.
    Noise { road: Option<SegmentId> },
    /// How its goods come in, or go out.
    Freight { out: bool, delivery: Delivery },
}

/// How a building's last delivery went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery {
    /// It has had none.
    None,
    /// The last was this long ago, s: too long to count.
    Stale(f32),
    /// The last was this long ago, s, and deliveries lately took this many
    /// times as long as on empty roads.
    Recent { ago: f32, slowness: f32 },
}

/// How satisfied a building is with these needs (0.0..=1.0).
pub fn satisfaction(needs: &[Need]) -> f32 {
    (1.0 - needs.iter().map(|need| need.cost).sum::<f32>()).clamp(0.0, 1.0)
}

/// What the needs of every building depend on.
#[derive(Default)]
struct Survey {
    /// The roads joined to each other, as `road_components` labels them.
    components: HashMap<SegmentId, u32>,
    /// How many buildings there are, and how many stand on each set of
    /// joined roads.
    buildings: usize,
    on_roads: HashMap<u32, usize>,
    /// The label of the roads of each home and workplace, and of each
    /// shop with where it stands.
    homes: Vec<Option<u32>>,
    shops: Vec<(Option<u32>, Vec2)>,
    workplaces: Vec<Option<u32>>,
    /// The resources that a building standing makes, and that one takes.
    produced: HashSet<Resource>,
    consumed: HashSet<Resource>,
    /// The sum of the measured drives to work, as times as long as alone,
    /// and how many, by home and by workplace.
    home_commute: HashMap<Entity, (f32, u32)>,
    work_commute: HashMap<Entity, (f32, u32)>,
}

/// How much satisfaction a workplace loses due to worker staffing or slow
/// worker commutes (`0.0..=0.8`), and why. `comp` is the label of its
/// roads, `homes` those of the homes, `joined` whether roads with a label
/// join its own, `cut_off` why it reaches no homes, and `drives` the
/// average of its workers' measured drives.
fn worker_need(
    b: &Building,
    comp: Option<u32>,
    mut homes: impl Iterator<Item = Option<u32>>,
    joined: impl Fn(Option<u32>) -> bool,
    cut_off: Why,
    drives: Option<f32>,
) -> (f32, Why) {
    if comp.is_none() {
        return (0.8, Why::NoRoad);
    }
    if !homes.any(joined) {
        return (0.65, cut_off);
    }
    let filled = if b.places > 0 {
        (b.taken as f32 / b.places as f32).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let mut pen = (1.0 - filled) * 0.35;
    if let Some(avg) = drives {
        pen += ((avg - FAIR_DRIVE) * 0.2).clamp(0.0, 0.35);
    }
    (pen.clamp(0.0, 0.8), Why::Staff { filled, drives })
}

/// How a building's last delivery went, from its delivery record.
fn delivery(health: Option<super::logistics::DeliveryHealth>, tick: u64) -> Delivery {
    let Some(h) = health else {
        return Delivery::None;
    };
    let ago = tick.saturating_sub(h.last_tick) as f32 * DT;
    if ago > delivery_fresh() {
        Delivery::Stale(ago)
    } else {
        Delivery::Recent {
            ago,
            slowness: h.slowness,
        }
    }
}

/// How much satisfaction a building on a road loses from missing or
/// delayed freight deliveries (`0.0..=0.7`).
fn delivery_cost(delivery: Delivery) -> f32 {
    match delivery {
        Delivery::None | Delivery::Stale(_) => 0.65,
        Delivery::Recent { slowness, .. } => ((slowness - 1.3) * 0.35).clamp(0.0, 0.7),
    }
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
