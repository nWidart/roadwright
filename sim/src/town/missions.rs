//! Level missions, city-wide traffic flow and itemized building satisfaction.
//!
//! Everything here is worked out on demand from the live buildings, roads,
//! traffic delays and pollution fields so no per-junction or per-building
//! cache can ever go stale across road edits.
mod journey;
mod shifts;

use std::collections::{HashMap, HashSet};

use glam::Vec2;
use hecs::Entity;

use crate::catalogue::{Kind, Model, Resource};
use crate::graph::SegmentId;
use crate::progress;
use crate::route::Access;
use crate::world::{DT, World};

use super::environment::Pollution;
use super::logistics::{Order, delivery_fresh};
use super::{Building, Influence, Person, Site, Town, hears, loudness};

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

#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Challenge {
    pub goal: &'static str,
    pub done: bool,
    pub tally: String,
    /// Where to look for the problem shown by this tally.
    pub focus: Option<[f32; 2]>,
}

#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Journey {
    pub worker: String,
    pub name: &'static str,
    pub state: &'static str,
    pub shift: String,
    pub home: [f32; 2],
    pub job: [f32; 2],
    pub workplace: &'static str,
    pub junction: Option<[f32; 2]>,
}

#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ShopOrder {
    pub shop: &'static str,
    pub at: [f32; 2],
    pub incoming: bool,
    pub supplied: bool,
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
    /// Includes buildings that lost access after completing a trip.
    pub route_blocked: bool,
    pub shift_hint: Option<(String, [f32; 2])>,
    pub journey: Option<Journey>,
    pub shops: Vec<ShopOrder>,
    pub inactive_building: Option<Vec2>,
    pub challenge: Option<Challenge>,
    pub measured: bool,
    pub completed: u32,
    pub total: u32,
    pub waiting: Vec<(&'static str, u32, Vec2)>,
    pub target_flow: f32,
    pub traffic_flow: f32,
    pub target_satisfaction: f32,
    pub satisfaction: f32,
    pub penalties: Vec<SatisfactionPenalty>,
    /// 0.0..=1.0 progress while all mission requirements are met.
    pub hold_progress: f32,
}

impl MissionStatus {
    /// Traffic flows as well as the level asks.
    pub fn flow_met(&self) -> bool {
        self.measured && self.traffic_flow >= self.target_flow
    }

    /// The buildings are as content as the level asks.
    pub fn satisfied(&self) -> bool {
        self.placed_count > 0 && self.satisfaction >= self.target_satisfaction
    }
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
    pub(super) fn shop_supplied(&self, id: Entity, shop: &Building, tick: u64) -> bool {
        Order::at(id, shop.model).all(|order| {
            matches!(
                delivery(self.freight.inbound.get(&order).copied(), tick),
                Delivery::Recent { .. }
            )
        })
    }

    /// Current City Level (1-based).
    pub fn level(&self) -> u32 {
        self.level
    }

    /// Only regular generated web towns use the new progression rules.
    pub fn generated_play(&self) -> bool {
        self.generated_web && self.deck_enabled && self.scenario.is_none()
    }

    pub fn set_generated_play(&mut self, generated: bool) {
        self.generated_web = generated;
        self.rebuild_fields();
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
        self.rebuild_fields();
    }

    /// Loads the starting Level 1 building deck and resets level progression.
    pub fn init_level_one_deck(&mut self) {
        self.level = 1;
        self.deck = [0; Model::ALL.len()];
        self.set_deck_enabled(true);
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
        self.measured_flow(world).unwrap_or(1.0)
    }

    fn measured_flow(&self, world: &World) -> Option<f32> {
        let drive_flow = self
            .commute(world.tick())
            .map(|ratio| (1.0 / ratio.max(1.0)).clamp(0.0, 1.0));
        Some(match (drive_flow, world.live_flow()) {
            (Some(d), Some(l)) => (0.55 * d + 0.45 * l).clamp(0.0, 1.0),
            (Some(d), None) => d,
            (None, Some(l)) => l,
            (None, None) => return None,
        })
    }

    /// A job on another section of road can count for the opening goal.
    pub fn job_across_blocks(&self, person: &Person) -> Option<Entity> {
        let work = person.work?;
        let home = self.building(person.home)?;
        let job = self.building(work)?;
        (home.door.segment != job.door.segment).then_some(work)
    }

    /// A transport goal for each of the first four levels. Use trip
    /// records already in the save, so older towns can keep playing.
    fn challenge(&self, world: &World, buildings: &[(Entity, Building)]) -> Option<Challenge> {
        if self.level == 1
            && let Some(scenario) = self.scenario
        {
            return Some(scenario.challenge(self, world.tick()));
        }
        let mut focus = None;
        let (goal, done, tally) = match self.level {
            1 => {
                let crossed = self
                    .entities
                    .query::<&Person>()
                    .iter()
                    .any(|person| person.drove_across_blocks);
                ("Drive to work across two blocks", crossed, String::new())
            }
            2 => {
                let day = world.budget().last_day();
                let worked = day.filter(|day| day.workers > 0);
                (
                    "40% of workers on time",
                    worked.is_some_and(|d| d.on_time * 5 >= d.workers * 2),
                    worked.map_or("Pending".into(), |d| {
                        format!("{}/{} yesterday", d.on_time, d.workers)
                    }),
                )
            }
            3 => {
                let shops = buildings.iter().filter(|(_, b)| b.kind == Kind::Commercial);
                let count = shops.clone().count();
                let supplied = shops
                    .filter(|(id, b)| self.shop_supplied(*id, b, world.tick()))
                    .count();
                (
                    "Supply 3 in 4 shops",
                    count > 0 && supplied * 4 >= count * 3,
                    format!("{supplied}/{count}"),
                )
            }
            4 => {
                let worst = world.worst_junction();
                // Count whole seconds so a passing 119.9 never reads as 120.
                let loss = worst.map_or(0.0, |(_, loss)| loss.floor());
                let done = loss < 120.0;
                if !done {
                    focus = worst.map(|(node, _)| world.graph().node(node).pos.to_array());
                }
                ("Worst junction under 120 s/min", done, loss.to_string())
            }
            _ => return None,
        };
        Some(Challenge {
            goal,
            done,
            tally,
            focus,
        })
    }

    /// Evaluates the current City Level mission card on demand.
    pub fn mission_status(&self, world: &World) -> MissionStatus {
        self.mission_survey(world, None)
    }

    /// The map can collect plot colours while the card visits each building.
    /// The level check itself needs only the totals.
    pub fn mission_survey(&self, world: &World, effects: Option<&mut Vec<f32>>) -> MissionStatus {
        let unplaced_count = if self.deck_enabled {
            self.unplaced_buildings()
        } else {
            0
        };
        let all_placed = unplaced_count == 0;

        let buildings = self.standing_buildings();
        let placed_count = buildings.len() as u32;

        // Every building placed at the current level must have completed at
        // least one resident, worker, shopper or freight trip.
        let mut total = unplaced_count;
        let mut completed = 0;
        for (_, b) in &buildings {
            if b.placed_at_level >= self.level {
                total += 1;
                completed += u32::from(b.has_trip);
            }
        }
        let all_new_active = total > 0 && completed == total;
        let flow = self.measured_flow(world);
        let mut waiting = Vec::new();
        // Only the web card needs these details. The simulation also checks
        // the gates on every step while a level is ready to advance.
        let guide = effects.is_some() && self.generated_play();
        let mut shifts = shifts::Shifts::default();
        let show_shifts = guide && self.level >= 5;
        let survey = self.survey(world, &buildings, show_shifts.then_some(&mut shifts));
        let journey = if guide && self.level <= 2 {
            self.first_journey(world, &survey)
        } else {
            None
        };
        let mut shops = Vec::new();
        if guide && self.level == 3 {
            for (id, b) in &buildings {
                if b.placed_at_level == self.level && b.kind == Kind::Commercial {
                    shops.push(ShopOrder {
                        shop: b.model.spec().name,
                        at: b.pos.to_array(),
                        incoming: b
                            .model
                            .spec()
                            .inputs
                            .iter()
                            .any(|&item| survey.incoming.contains(&(*id, item))),
                        supplied: self.shop_supplied(*id, b, world.tick()),
                    });
                }
            }
        }
        let (satisfaction, penalties, route_blocked) =
            self.evaluate_satisfaction(world, &survey, &buildings, &mut waiting, effects);
        let inactive_building = waiting.first().map(|row| row.2);

        MissionStatus {
            level: self.level,
            next_badge: progress::next_badge(self.level),
            all_placed,
            unplaced_count,
            placed_count,
            all_new_active,
            inactive_building,
            route_blocked,
            shift_hint: shifts.hint(self),
            journey,
            shops,
            completed,
            total,
            waiting,
            target_flow: progress::target_flow(self.level),
            traffic_flow: flow.unwrap_or(0.0),
            challenge: self.challenge(world, &buildings),
            measured: completed > 0 && flow.is_some(),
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
        // Satisfaction cannot advance the level until the last trip.
        if self.unplaced_buildings() > 0
            || self
                .entities
                .query::<&Building>()
                .iter()
                .any(|b| b.placed_at_level >= self.level && !b.has_trip)
        {
            self.mission_hold = 0.0;
            return;
        }
        let status = self.mission_status(world);
        let met = status.all_placed
            && status.challenge.as_ref().is_none_or(|goal| goal.done)
            && status.all_new_active
            && status.flow_met()
            && status.satisfied();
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
        let tile_tokens = if self.generated_play() {
            self.land.repay(spec.tile_tokens)
        } else {
            spec.tile_tokens
        };
        world.terrain_mut().tiles.tokens += tile_tokens;
        self.last_level_up = Some(LevelUp {
            new_level: self.level,
            money_awarded: money,
            tile_tokens,
            buildings_added: added,
        });
    }

    /// Computes city-wide building satisfaction (`0.0..=1.0`) and the
    /// breakdown of penalties with worst-affected building locations: the
    /// mean of what each building's needs leave it, as `needs` gives them.
    fn evaluate_satisfaction(
        &self,
        world: &World,
        survey: &Survey,
        buildings: &[(Entity, Building)],
        waiting: &mut Vec<(&'static str, u32, Vec2)>,
        mut effects: Option<&mut Vec<f32>>,
    ) -> (f32, Vec<SatisfactionPenalty>, bool) {
        if buildings.is_empty() {
            return (1.0, Vec::new(), false);
        }

        // Track cumulative city-wide penalty share and worst building per kind.
        let mut totals: HashMap<PenaltyKind, (f32, f32, Option<Vec2>)> = HashMap::new();
        let mut add_penalty = |kind: PenaltyKind, amount: f32, pos: Vec2| {
            if amount <= 0.0 {
                return;
            }
            let entry = totals.entry(kind).or_insert((0.0, 0.0, None));
            entry.0 += amount;
            if amount > entry.1 {
                entry.1 = amount;
                entry.2 = Some(pos);
            }
        };

        let mut route_blocked = false;
        let mut sat_sum = 0.0f32;
        let total_buildings = buildings.len() as f32;
        // One list for the needs of each building in turn, as this runs
        // every step.
        let mut needs = Vec::new();
        for (id, b) in buildings {
            needs.clear();
            self.needs_in(survey, world, *id, b, &mut needs);
            if let Some(plots) = &mut effects {
                plots.extend(plot_effects(&needs));
            }
            if b.placed_at_level >= self.level && !b.has_trip {
                let reason = survey.trip_state(*id, b, &needs);
                if let Some(row) = waiting.iter_mut().find(|row| row.0 == reason) {
                    row.1 += 1;
                } else {
                    waiting.push((reason, 1, b.pos));
                }
            }
            for need in &needs {
                route_blocked |= need.blocked();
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
        (satisfaction, penalties, route_blocked)
    }

    /// Score a proposed door without putting up a building or spending a card.
    /// A move keeps the tenants and stock, but starts commute measurements over.
    pub fn site_outlook(
        &self,
        world: &World,
        site: Site,
        moving: Option<Entity>,
        buildable: bool,
    ) -> (Vec<Need>, Vec<Influence>) {
        let mut sources = self.preview_sources(moving);
        // Keep the boundary visible just outside its reach, too.
        sources.retain(|source| {
            source.pos.distance(site.pos) <= source.air.1.max(source.noise.1) + 60.
        });
        if !buildable {
            return (Vec::new(), sources);
        }
        let mut buildings = self.standing_buildings();
        let id = moving.unwrap_or(Entity::DANGLING);
        let mut b = if let Some(id) = moving {
            let Some(mut found) = self.building(id) else {
                return (Vec::new(), sources);
            };
            buildings.retain(|(other, _)| *other != id);
            found.pos = site.pos;
            found.door = site.door;
            found
        } else {
            self.new_building(site)
        };
        let pollution = if self.generated_play() {
            Pollution::at(sources.iter().map(|s| (s, s.pos.distance(site.pos))))
        } else {
            b.set_pollution(&sources);
            Pollution::legacy(&b)
        };
        buildings.push((id, b));
        let survey = if moving.is_some() {
            let mut survey = self.survey(world, &buildings, None);
            survey.home_commute.remove(&id);
            survey.work_commute.remove(&id);
            survey
        } else {
            // Nobody lives or works at a new door yet.
            Self::survey_sites(world, &buildings)
        };
        let graph = world.graph();
        let road = if b.kind == Kind::Residential && self.generated_play() {
            self.predicted_road(world, site.pos)
        } else if b.kind == Kind::Residential {
            Self::loudest_of(
                world,
                graph.live_segments().filter(|&road| {
                    loudness(graph.segment(road)) > 0. && hears(graph, road, site.pos)
                }),
            )
        } else {
            None
        };
        let mut needs = Vec::new();
        self.needs_at(&survey, world, id, &b, (road, pollution), &mut needs);
        (needs, sources)
    }

    /// What a building needs, met or not, and what each costs it now.
    /// Empty if it is not a building.
    pub fn needs(&self, world: &World, building: Entity) -> Vec<Need> {
        let Some(found) = self.building(building) else {
            return Vec::new();
        };
        self.surveyed_needs(world, building, &found).0
    }

    /// The people and the needs in a panel use the same route checks.
    pub(super) fn surveyed_needs(
        &self,
        world: &World,
        building: Entity,
        found: &Building,
    ) -> (Vec<Need>, Survey) {
        let buildings = self.standing_buildings();
        let survey = self.survey(world, &buildings, None);
        let mut needs = Vec::new();
        self.needs_in(&survey, world, building, found, &mut needs);
        (needs, survey)
    }

    fn standing_buildings(&self) -> Vec<(Entity, Building)> {
        self.entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, b)| (id, *b))
            .collect()
    }

    /// For each plot, whether a needed route is blocked, then the shares of
    /// satisfaction lost to noise and air pollution. -1 means no such need.
    pub fn building_effects(&self, world: &World) -> Vec<f32> {
        let buildings = self.standing_buildings();
        let survey = self.survey(world, &buildings, None);
        let mut effects = Vec::with_capacity(buildings.len() * 3);
        let mut needs = Vec::new();
        for (id, b) in buildings {
            needs.clear();
            self.needs_in(&survey, world, id, &b, &mut needs);
            effects.extend(plot_effects(&needs));
        }
        effects
    }

    /// What the needs of every building depend on, worked out once for all
    /// of them.
    fn survey_sites(world: &World, buildings: &[(Entity, Building)]) -> Survey {
        let doors: Vec<_> = buildings.iter().map(|(_, b)| b.door).collect();
        let mut survey = Survey {
            access: Access::new(world.graph(), &doors),
            ..Survey::default()
        };
        for (index, &(id, b)) in buildings.iter().enumerate() {
            survey.buildings.insert(id, index);
            let spec = b.model.spec();
            if let Some(output) = spec.output {
                survey.produced.entry(output).or_default().push(id);
            }
            for &input in spec.inputs {
                survey.consumed.entry(input).or_default().push(id);
            }
            match b.kind {
                Kind::Residential => survey.homes.push(id),
                Kind::Commercial => {
                    survey.shops.push(id);
                    survey.shop_sites.push((index, b.pos));
                }
                _ => {}
            }
            if b.model.has_jobs() {
                survey.workplaces.push(id);
            }
        }
        survey
    }

    fn survey(
        &self,
        world: &World,
        buildings: &[(Entity, Building)],
        mut shifts: Option<&mut shifts::Shifts>,
    ) -> Survey {
        let mut survey = Self::survey_sites(world, buildings);
        for trip in self.freight.active.values() {
            survey.freight.extend([trip.from, trip.to]);
            survey.incoming.insert((trip.to, trip.resource));
        }
        // How many times as long as alone the measured drives to work take,
        // summed with their count, by home and by workplace.
        for person in self.entities.query::<&Person>().iter() {
            if let Some(work) = person.work {
                if let Some(tally) = shifts.as_deref_mut() {
                    tally.record(person, world.tick());
                }
                survey.assigned.entry(person.home).or_default().push(work);
                survey.assigned.entry(work).or_default().push(person.home);
            }
            match &person.place {
                super::Place::Walking { from, to, .. } => survey.driving.extend([*from, *to]),
                super::Place::Bus(ride) => {
                    survey.driving.extend([ride.from, ride.to]);
                }
                super::Place::Driving(drive) => {
                    survey.driving.extend([drive.from, drive.to]);
                }
                super::Place::At(at) => {
                    if let Some((to, held)) = person.held {
                        if !survey.can(*at, to) {
                            survey.blocked.insert(person.home, (*at, to));
                        } else if matches!(held, super::Held::NoGap { .. }) {
                            survey.queued.extend([*at, to]);
                        }
                    }
                }
            }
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

    fn needs_in(
        &self,
        survey: &Survey,
        world: &World,
        id: Entity,
        b: &Building,
        needs: &mut Vec<Need>,
    ) {
        let road = self.loudest_road(id, world);
        self.needs_at(survey, world, id, b, (road, self.pollution(id, b)), needs);
    }

    /// Adds the needs of one building to `needs`, as `needs` gives them.
    /// Each costs no more than what those before it leave.
    fn needs_at(
        &self,
        survey: &Survey,
        world: &World,
        id: Entity,
        b: &Building,
        (loudest, pollution): (Option<(SegmentId, f32)>, Pollution),
        needs: &mut Vec<Need>,
    ) {
        let tick = world.tick();
        let live = world.graph().segment_is_live(b.door.segment);
        let round_trip = |other| survey.can(id, other) && survey.can(other, id);
        let blocked = |other| {
            if !live {
                Why::NoRoad
            } else if survey.can(id, other) {
                Why::Blocked(other, id)
            } else {
                Why::Blocked(id, other)
            }
        };
        // Once jobs have been assigned, a route to some other workplace
        // does not help the resident get to this one.
        let missing = |choices: &[Entity]| {
            if let Some(assigned) = survey.assigned.get(&id) {
                assigned.iter().copied().find(|&other| !round_trip(other))
            } else {
                choices
                    .first()
                    .copied()
                    .filter(|_| !choices.iter().copied().any(round_trip))
            }
        };
        let mut lost = 0.0;
        let mut record = |kind: PenaltyKind, raw: f32, why: Why, product| {
            let cost = raw.clamp(0.0, 1.0 - lost);
            lost += cost;
            needs.push(Need {
                kind,
                cost,
                why,
                product,
            });
        };
        let mut need = |kind, raw, why| record(kind, raw, why, None);
        let average = |sums: &HashMap<Entity, (f32, u32)>| {
            sums.get(&id).map(|&(sum, count)| sum / count as f32)
        };
        let workers = || {
            if !live {
                return (0.8, Why::NoRoad);
            }
            if let Some(home) = missing(&survey.homes) {
                return (0.65, blocked(home));
            }
            worker_need(b, average(&survey.work_commute))
        };
        let freight = |out: bool, product: Option<Resource>| {
            if !live {
                return (1.0, Why::NoRoad);
            }
            let spec = b.model.spec();
            let alternatives: Vec<Entity>;
            let partners = if out {
                &survey.consumed[&spec.output.unwrap()]
            } else if let Some(goods) = product {
                let Some(producers) = survey.produced.get(&goods) else {
                    return (0.65, Why::NoSupplier);
                };
                producers
            } else {
                alternatives = spec
                    .inputs
                    .iter()
                    .filter_map(|input| survey.produced.get(input))
                    .flatten()
                    .copied()
                    .collect();
                &alternatives
            };
            let pair = |other| if out { (id, other) } else { (other, id) };
            if !partners.iter().any(|&other| {
                let (from, to) = pair(other);
                survey.can(from, to)
            }) {
                let (from, to) = pair(partners[0]);
                return (0.65, Why::Blocked(from, to));
            }
            // Stores that have stopped ordering should not make either
            // end of a working route look overdue.
            let stocked = if out {
                partners
                    .iter()
                    .all(|&other| self.building(other).is_some_and(|buyer| buyer.stock.full()))
            } else {
                b.stock.0 > 0
            };
            let delivery = if stocked {
                Delivery::Stocked
            } else {
                let health = if out {
                    self.freight.outbound.get(&id)
                } else {
                    self.freight.inbound.get(&Order(id, product))
                };
                match delivery(health.copied(), tick) {
                    Delivery::None | Delivery::Stale(_)
                        if product.is_some_and(|r| survey.incoming.contains(&(id, r))) =>
                    {
                        Delivery::Incoming
                    }
                    status => status,
                }
            };
            (delivery_cost(delivery), Why::Freight { out, delivery })
        };
        let spec = b.model.spec();

        match b.kind {
            Kind::Residential => {
                if !survey.shops.is_empty() {
                    let (mut any, mut near) = (false, false);
                    let home = survey.buildings[&id];
                    for &(shop, at) in &survey.shop_sites {
                        if survey.access.can(home, shop) && survey.access.can(shop, home) {
                            any = true;
                            near = at.distance(b.pos) <= NEARBY_COMMERCIAL_REACH;
                            if near {
                                break;
                            }
                        }
                    }
                    let shop_trip = survey.blocked.get(&id).filter(|(from, to)| {
                        [from, to].iter().any(|place| survey.shops.contains(place))
                    });
                    let (cost, why) = if let Some(&(from, to)) = shop_trip {
                        (SHOP_COST, Why::Blocked(from, to))
                    } else {
                        match (any, near) {
                            (_, true) => (0.0, Why::Near),
                            (true, false) => (SHOP_COST, Why::TooFar),
                            (false, _) => (SHOP_COST, blocked(survey.shops[0])),
                        }
                    };
                    need(PenaltyKind::NearbyCommercial, cost, why);
                }
                if !survey.workplaces.is_empty() {
                    if let Some(other) = missing(&survey.workplaces) {
                        need(PenaltyKind::WorkplaceAccess, 0.30, blocked(other));
                    } else {
                        let drives = average(&survey.home_commute);
                        let cost =
                            drives.map_or(0.0, |avg| ((avg - FAIR_DRIVE) * 0.18).clamp(0.0, 0.25));
                        need(PenaltyKind::WorkplaceAccess, cost, Why::Drives(drives));
                    }
                }
                if survey.buildings.len() > 1 {
                    let reached = survey.access.round_trips(survey.buildings[&id]);
                    let share = reached as f32 / survey.buildings.len() as f32;
                    let cost = if share < 0.95 {
                        (1.0 - share) * 0.25
                    } else {
                        0.0
                    };
                    need(PenaltyKind::MapWideAccess, cost, Why::Reaches(share));
                }
                let (road, road_noise) =
                    loudest.map_or((None, 0.0), |(road, noise)| (Some(road), noise));
                let (mut air, mut noise) = pollution.home_costs(road_noise);
                if !self.generated_play() {
                    if air <= 0.01 {
                        air = 0.;
                    }
                    if noise <= 0.02 {
                        noise = 0.;
                    }
                }
                need(PenaltyKind::AirPollution, air, Why::Air);
                let road = road.filter(|_| road_noise >= pollution.loudest);
                need(PenaltyKind::NoisePollution, noise, Why::Noise { road });
            }
            Kind::Office => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost, why);
            }
            Kind::Commercial => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost * 0.65, why);
                // Share the usual supply penalty across the products.
                // Removing a supplier must not erase the shop's demand.
                if b.model.separate_orders() {
                    for &goods in spec.inputs {
                        let (cost, why) = freight(false, Some(goods));
                        record(
                            PenaltyKind::SupplyDelivery,
                            cost * 0.40 / spec.inputs.len() as f32,
                            why,
                            Some(goods),
                        );
                    }
                } else if spec
                    .inputs
                    .iter()
                    .any(|res| survey.produced.contains_key(res))
                {
                    let (cost, why) = freight(false, None);
                    need(PenaltyKind::SupplyDelivery, cost * 0.40, why);
                }
            }
            Kind::Production => {
                let (cost, why) = workers();
                need(PenaltyKind::WorkerAccess, cost * 0.65, why);
                if b.model == Model::Farm {
                    let air = pollution.air;
                    let cost = if self.generated_play() || air > 0.01 {
                        (air * 1.2).min(0.5)
                    } else {
                        0.0
                    };
                    need(PenaltyKind::AirPollution, cost, Why::Air);
                }
                // Raw goods in, once a supplier stands, and goods out, once
                // a building that takes them stands.
                if spec
                    .inputs
                    .iter()
                    .any(|res| survey.produced.contains_key(res))
                {
                    let (cost, why) = freight(false, None);
                    need(PenaltyKind::SupplyDelivery, cost * 0.35, why);
                }
                if spec.output.is_some_and(|out| survey.has_buyer(out)) {
                    let (cost, why) = freight(true, None);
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
    /// Which product this shop needs, if it orders each one separately.
    pub product: Option<Resource>,
    pub kind: PenaltyKind,
    /// The share of the building's satisfaction it costs (0.0..=1.0).
    pub cost: f32,
    pub why: Why,
}

impl Need {
    fn blocked(&self) -> bool {
        matches!(self.why, Why::Blocked(..) | Why::NoRoad)
    }
}

/// What decides how much a need costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// The building stands on no road.
    NoRoad,
    /// Its roads lead to no building of the kind it needs.
    Blocked(Entity, Entity),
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
    /// No building makes the product this shop orders.
    NoSupplier,
    /// How its goods come in, or go out.
    Freight { out: bool, delivery: Delivery },
}

/// How a building's last delivery went.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Delivery {
    /// The factory has raw material in store, or all buyers are full.
    Stocked,
    /// An outstanding shop order has a load on the way.
    Incoming,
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

/// Access, noise and air readings for the map. Negative means unavailable.
pub fn plot_effects(needs: &[Need]) -> [f32; 3] {
    let mut values = [-1.0; 3];
    for need in needs {
        match need.kind {
            PenaltyKind::NoisePollution => values[1] = need.cost,
            PenaltyKind::AirPollution => values[2] = need.cost,
            _ => {
                if need.blocked() {
                    values[0] = 1.0;
                } else if values[0] < 0.0 && !matches!(need.why, Why::Reaches(_)) {
                    values[0] = 0.0;
                }
            }
        }
    }
    values
}

/// What the needs of every building depend on.
#[derive(Default)]
pub(super) struct Survey {
    buildings: HashMap<Entity, usize>,
    access: Access,
    shop_sites: Vec<(usize, Vec2)>,
    homes: Vec<Entity>,
    shops: Vec<Entity>,
    workplaces: Vec<Entity>,
    assigned: HashMap<Entity, Vec<Entity>>,
    blocked: HashMap<Entity, (Entity, Entity)>,
    driving: HashSet<Entity>,
    queued: HashSet<Entity>,
    freight: HashSet<Entity>,
    incoming: HashSet<(Entity, Resource)>,
    produced: HashMap<Resource, Vec<Entity>>,
    consumed: HashMap<Resource, Vec<Entity>>,
    /// The sum of the measured drives to work, as times as long as alone,
    /// and how many, by home and by workplace.
    home_commute: HashMap<Entity, (f32, u32)>,
    work_commute: HashMap<Entity, (f32, u32)>,
}

impl Survey {
    pub(super) fn has_buyer(&self, resource: Resource) -> bool {
        self.consumed.contains_key(&resource)
    }

    pub(super) fn buyers(&self, output: Resource) -> impl Iterator<Item = Entity> + '_ {
        self.consumed.get(&output).into_iter().flatten().copied()
    }

    pub(super) fn can(&self, from: Entity, to: Entity) -> bool {
        let (Some(a), Some(b)) = (self.buildings.get(&from), self.buildings.get(&to)) else {
            return false;
        };
        self.access.can(*a, *b)
    }

    fn trip_state(&self, id: Entity, b: &Building, needs: &[Need]) -> &'static str {
        if needs.iter().any(Need::blocked) {
            "No route"
        } else if self.driving.contains(&id) {
            "Trip underway"
        } else if self.freight.contains(&id) {
            "Delivery underway"
        } else if self.queued.contains(&id) {
            "Waiting for a gap"
        } else if b.model.has_jobs() && b.taken == 0 {
            "Needs workers"
        } else if self.assigned.contains_key(&id) {
            "Waiting for a shift"
        } else if b.kind == Kind::Residential {
            "Waiting for a job or visit"
        } else {
            "Waiting for a trip"
        }
    }
}

fn worker_need(b: &Building, drives: Option<f32>) -> (f32, Why) {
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
        Delivery::Stocked => 0.,
        Delivery::Incoming | Delivery::None | Delivery::Stale(_) => 0.65,
        Delivery::Recent { slowness, .. } => ((slowness - 1.3) * 0.35).clamp(0.0, 0.7),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::tests::street_town;

    #[test]
    fn paused_junction_does_not_turn_a_past_drive_into_a_two_block_commute() {
        use crate::editor::{Options, RoadTool};
        use crate::graph::Lanes;
        use crate::town::{
            HOUR,
            tests::{put, street},
        };
        let graph = street();
        let mut town = Town::new();
        put(&mut town, &graph, 55.0, -12.0, Model::SmallResidential);
        put(&mut town, &graph, 245.0, 12.0, Model::SmallOffice);
        town.settle(&graph, 4);
        town.set_deck_enabled(true);
        let mut world = World::new(graph);
        while world.time() < 12.0 * HOUR {
            town.step(&mut world);
        }
        let done = |town: &Town, world: &World| town.mission_status(world).challenge.unwrap().done;
        assert!(
            town.entities
                .query::<&Person>()
                .iter()
                .any(Person::commute_measured)
        );
        assert!(!done(&town, &world));

        let mut tool = RoadTool::default();
        let options = Options {
            reach: 6.0,
            assist: true,
            straight: true,
            lanes: Lanes::two_way(1),
            level: 0,
            flipped: false,
            slip_lane: true,
            hold: None,
        };
        assert!(!tool.click(&mut world, Vec2::new(150.0, 80.0), options, 10.0));
        assert!(tool.click(&mut world, Vec2::new(150.0, 0.0), options, 10.0));
        town.roads_changed(&world);
        assert!(
            town.entities
                .query::<&Person>()
                .iter()
                .any(|p| { p.usual_way_to_work().is_some_and(|route| route.len() > 1) })
        );
        assert!(!done(&town, &world));
        assert!(world.undo());
        town.roads_changed(&world);
        assert!(!done(&town, &world));
        assert!(world.redo());
        town.roads_changed(&world);
        assert!(!done(&town, &world));

        let bytes = crate::save::save(&world, &town);
        let legacy = crate::save::tests::as_version(&bytes, 30);
        let (old_world, old_town) = crate::save::load(&legacy).unwrap();
        assert!(!done(&old_town, &old_world));

        while !done(&town, &world) && world.time() < 2.0 * crate::town::DAY {
            town.step(&mut world);
        }
        assert!(done(&town, &world));
        let (world, town) = crate::save::load(&crate::save::save(&world, &town)).unwrap();
        assert!(done(&town, &world));
    }

    #[test]
    fn only_repeated_drives_to_the_same_job_are_compared() {
        let (_, mut town) = street_town();
        let id = Entity::from_bits(1 << 32).unwrap();
        let work = Entity::from_bits((1 << 32) + 1).unwrap();
        town.commutes.insert((id, work), 48.0);
        town.start_comparison();
        assert_eq!(town.comparison(), None);
        town.commutes.insert((work, id), 13.0);
        assert_eq!(town.comparison(), None);
        town.commutes.insert((id, work), 30.0);
        assert_eq!(town.comparison(), Some((1, 48.0, 30.0, 1)));
    }

    #[test]
    fn punctuality_and_supply_use_real_counts() {
        let (mut world, mut town) = street_town();
        town.level = 2;
        for (workers, arrivals, done) in [
            (0, 0, false),
            (5, 2, true),
            (33, 13, false),
            (33, 14, true),
            (33, 16, true),
        ] {
            world
                .budget_mut()
                .end_day(2, workers, arrivals, Default::default());
            let goal = town.mission_status(&world).challenge.unwrap();
            assert_eq!(goal.done, done, "{arrivals}/{workers}");
            if workers == 0 {
                assert_eq!(goal.tally, "Pending");
            } else {
                assert_eq!(goal.tally, format!("{arrivals}/{workers} yesterday"));
            }
        }
        town.level = 3;
        let mut shops: Vec<_> = town
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .take(4)
            .map(|(id, b)| (id, *b))
            .collect();
        for (_, b) in &mut shops {
            b.kind = Kind::Commercial;
            b.model = Model::SmallCommercial;
        }
        for (index, (id, _)) in shops.iter().enumerate() {
            town.freight
                .inbound
                .entry(Order(*id, None))
                .or_default()
                .record(world.tick(), 1.0);
            assert_eq!(town.challenge(&world, &shops).unwrap().done, index >= 2);
        }
        town.level = 4;
        assert!(town.challenge(&world, &shops).unwrap().done);
        town.level = 5;
        assert!(town.challenge(&world, &shops).is_none());
    }
}
