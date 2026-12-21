//! Opening challenges. After Level 1 these towns grow like any other.

use super::missions::{Challenge, MissionStatus};
use super::{
    Building, Entity, Graph, Held, Kind, Model, Person, Place, Town, Vec2, clock, day, time,
};
use crate::maps;
use crate::save::{saved, saved_as_choice};
use crate::terrain::River;

#[derive(Clone, Copy, PartialEq)]
enum Map {
    River,
    Freight,
    Peak,
}

#[derive(Clone, Copy)]
pub(super) struct Scenario {
    map: Map,
    loads: u32,
}

saved_as_choice!(Map: [Map::River, Map::Freight, Map::Peak]);
saved!(Scenario { map, loads });

// The river runs the full height of the starting tile, with this line
// under water all the way. A drive between banks must cross it.
const CHANNEL: f32 = 250.;

/// A trip relevant to the opening goal, sampled only when a hint is requested.
pub enum OpeningTrip {
    Scheduled { time: String, tomorrow: bool },
    Underway,
    WaitingForGap,
}

fn across_river(home: &Building, job: &Building) -> bool {
    (home.pos.x < CHANNEL) != (job.pos.x < CHANNEL)
}

impl Town {
    fn westbound_delivery(&self, from: Entity, to: Entity) -> bool {
        self.building(from)
            .zip(self.building(to))
            .is_some_and(|(farm, shop)| {
                farm.model == Model::Farm
                    && shop.kind == Kind::Commercial
                    && farm.pos.x - shop.pos.x >= 250.
            })
    }

    pub fn opening_trip(&self, tick: u64, status: &MissionStatus) -> Option<OpeningTrip> {
        self.opening_journey(tick, status).0
    }

    pub fn river_worker(&self, tick: u64, status: &MissionStatus) -> Option<Entity> {
        if self.scenario_name() != "river"
            || status.level != 1
            || status.route_blocked
            || status.challenge.as_ref().is_none_or(|c| c.done)
        {
            return None;
        }
        self.opening_journey(tick, status).1
    }

    // Only the first departure changes. Keep the assigned shift, normal route
    // choice and arrival accounting. Old agenda entries are ignored by wake().
    pub(super) fn early_crossing(&mut self, world: &crate::world::World) {
        let tick = world.tick();
        if self.scenario_name() != "river"
            || self.level != 1
            || day(tick) != 1
            || !self.deck_enabled
        {
            return;
        }
        // The web clock may already be running when the bridge opens.
        if self.road_changes == 0
            || self
                .entities
                .query::<&Person>()
                .iter()
                .any(Person::commute_measured)
        {
            return;
        }
        let Some(id) = self.river_worker(tick, &self.mission_status(world)) else {
            return;
        };
        let mut person = self.entities.get::<&mut Person>(id).unwrap();
        let early = tick + super::ticks(8.);
        if person.at_home() && day(person.wake_at) == 1 && person.wake_at > early {
            person.wake_at = early;
            self.agenda.push(std::cmp::Reverse((early, id)));
        }
    }

    fn opening_journey(
        &self,
        tick: u64,
        status: &MissionStatus,
    ) -> (Option<OpeningTrip>, Option<Entity>) {
        // After the opening goal, look for a trip serving an unfinished building.
        let opening = status.level == 1 && status.challenge.as_ref().is_some_and(|c| !c.done);
        let map = self.scenario.filter(|_| opening).map(|s| s.map);
        if map == Some(Map::Freight) {
            return (
                self.freight
                    .active
                    .values()
                    .any(|trip| self.westbound_delivery(trip.from, trip.to))
                    .then_some(OpeningTrip::Underway),
                None,
            );
        }
        let mut next = None;
        let mut queued = false;
        for (id, person) in self.entities.query::<(Entity, &Person)>().iter() {
            let Some(work) = person.work else { continue };
            let Some((home, job)) = self.building(person.home).zip(self.building(work)) else {
                continue;
            };
            let relevant = match map {
                Some(Map::River) => !person.commute_measured() && across_river(&home, &job),
                Some(Map::Peak) => job.kind == Kind::Office,
                Some(Map::Freight) => unreachable!(),
                None if opening => home.door.segment != job.door.segment,
                None => [home, job]
                    .iter()
                    .any(|b| b.placed_at_level >= status.level && !b.has_trip),
            };
            if !relevant {
                continue;
            }
            match &person.place {
                Place::Driving(drive) if drive.from == person.home && drive.to == work => {
                    return (Some(OpeningTrip::Underway), Some(id));
                }
                Place::Walking { from, to, .. }
                    if map.is_some() && *from == person.home && *to == work =>
                {
                    return (Some(OpeningTrip::Underway), Some(id));
                }
                Place::Bus(ride)
                    if map.is_some() && ride.from == person.home && ride.to == work =>
                {
                    return (Some(OpeningTrip::Underway), Some(id));
                }
                Place::At(at) if *at == person.home => match person.held {
                    Some((to, Held::NoGap { .. })) if to == work => queued = true,
                    // A retry or a visit is not a scheduled departure for work.
                    None if person.bound_for.is_some() && person.wake_at >= tick => {
                        let candidate = (person.wake_at, id);
                        next = Some(next.unwrap_or(candidate).min(candidate));
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if queued {
            return (Some(OpeningTrip::WaitingForGap), None);
        }
        let Some((at, id)) = next else {
            return (None, None);
        };
        (
            Some(OpeningTrip::Scheduled {
                time: time(clock(at)),
                tomorrow: day(at) > day(tick),
            }),
            Some(id),
        )
    }
}

impl Town {
    pub fn scenario_name(&self) -> &'static str {
        match self.scenario.map(|s| s.map) {
            Some(Map::River) => "river",
            Some(Map::Freight) => "freight",
            Some(Map::Peak) => "peak",
            None => "",
        }
    }

    /// The streets and buildings are part of the starting map. They can be
    /// moved or taken down, but there is no opening move to undo.
    pub fn scenario(name: &str) -> Option<(Graph, Self)> {
        use Model::{
            Farm, SmallCommercial as Shop, SmallOffice as Office, SmallResidential as Home,
        };
        let mut graph = maps::hamlet();
        let mut plots = Vec::new();
        let mut street = |x, y, end_x, end_y| {
            let from = graph.add_node(x as f32, y as f32);
            let to = graph.add_node(end_x as f32, end_y as f32);
            graph.add_road(from, to, maps::DEMO_STREET_SPEED);
        };
        let map = match name {
            "river" => {
                street(130, 270, 130, 530);
                street(370, 270, 370, 530);
                graph.terrain_mut().rivers = vec![River {
                    line: vec![
                        Vec2::new(240., -600.),
                        Vec2::new(258., 210.),
                        Vec2::new(242., 420.),
                        Vec2::new(260., 690.),
                        Vec2::new(240., 1400.),
                    ],
                    width: 52.,
                }];
                for y in [305, 345, 385, 445, 485] {
                    plots.push((Home, 115, y));
                }
                plots.extend([
                    (Shop, 385, 305),
                    (Office, 385, 345),
                    (Shop, 385, 385),
                    (Farm, 390, 465),
                ]);
                Map::River
            }
            "freight" => {
                street(-20, 300, 160, 300);
                street(-20, 520, 160, 520);
                street(530, 250, 530, 570);
                for x in [15, 55, 95] {
                    plots.push((Home, x, 535));
                    plots.push((Shop, x, 285));
                }
                plots.extend([
                    (Home, 15, 315),
                    (Home, 95, 315),
                    (Farm, 550, 345),
                    (Farm, 550, 475),
                ]);
                Map::Freight
            }
            "peak" => {
                street(110, 290, 390, 290);
                street(60, 480, 215, 480);
                street(285, 480, 440, 480);
                for x in [150, 190, 230, 270, 310, 350] {
                    plots.push((Office, x, 275));
                }
                for x in [85, 120, 155, 190, 310, 345, 380, 415] {
                    plots.push((Home, x, 495));
                }
                Map::Peak
            }
            _ => return None,
        };
        let mut town = Self::new();
        town.deck_enabled = true;
        town.scenario = Some(Scenario { map, loads: 0 });
        for (model, x, y) in plots {
            // Admin tuning can change the sizes. Leave any building that
            // no longer fits in the player's deck.
            let point = Vec2::new(x as f32, y as f32);
            if let Some(site) = town.site_near(&graph, point, model)
                && town.problem(&graph, &site).is_none()
            {
                town.put_up(&graph, site);
            } else {
                town.deck[model.index()] += 1;
            }
        }
        Some((graph, town))
    }

    pub(super) fn count_farm_delivery(&mut self, from: Entity, to: Entity) {
        if self.level == 1
            && let Some(mut scenario) = self.scenario
            && scenario.map == Map::Freight
            && self.westbound_delivery(from, to)
        {
            scenario.loads = scenario.loads.saturating_add(1);
            self.scenario = Some(scenario);
        }
    }
}

impl Scenario {
    pub(super) fn challenge(self, town: &Town, tick: u64) -> Challenge {
        let (goal, count, target) = match self.map {
            Map::River => {
                let commuters = town
                    .entities
                    .query::<&Person>()
                    .iter()
                    .filter(|p| p.commute_measured())
                    .filter_map(|p| town.building(p.home).zip(town.building(p.work?)))
                    .filter(|(home, job)| across_river(home, job))
                    .count();
                ("Workers across the river", commuters as u32, 6)
            }
            Map::Freight => ("Farm deliveries 250 m west", self.loads, 6),
            Map::Peak => {
                let today = day(tick);
                let on_time = town
                    .entities
                    .query::<&Person>()
                    .iter()
                    .filter(|p| p.shift_on(today) == Some(true))
                    .filter_map(|p| town.building(p.work?))
                    .filter(|job| job.kind == Kind::Office)
                    .count();
                ("Office shifts on time today", on_time as u32, 8)
            }
        };
        Challenge {
            goal,
            done: count >= target,
            focus: None,
            tally: format!("{count}/{target}"),
        }
    }
}
