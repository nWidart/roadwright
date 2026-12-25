//! What the building panel shows of a building: how satisfied it is, what
//! it needs and what would fix it, and the people who live or work there.
//!
//! Like the mission card, it is worked out when asked from the live town,
//! so a road edit can never leave it stale.

use glam::Vec2;
use hecs::Entity;
use serde::Serialize;

use crate::catalogue::{Kind, Model, Resource};
use crate::world::World;

use super::missions::{Delivery, MET, Need, Survey, Why, satisfaction};
use super::{Building, Feeling, HOUR, PenaltyKind, Person, Place, Town};

/// A need that costs less than this is half met.
const HALF_MET: f32 = 0.15;

/// A building as the panel shows it.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Report {
    /// Which building it is: the bits of its entity, written out, as
    /// JavaScript numbers do not hold every 64-bit whole number.
    pub id: String,
    /// The number of its model, as `Model::index` gives it.
    pub model: usize,
    pub name: &'static str,
    /// Its middle.
    pub at: [f32; 2],
    /// Home, shop, office or industry.
    pub kind: Kind,
    /// Residents for a home, jobs for any other, and how many are taken.
    pub places: u32,
    pub taken: u32,
    /// Current limit and occupancy. Generated shops count only customers.
    pub shoppers: u32,
    pub shopping: u32,
    /// Workers on site when shop capacity depends on staffing.
    pub shop_staff: Option<u32>,
    /// What it takes in and what it makes, by name.
    pub takes: Vec<&'static str>,
    pub makes: Option<&'static str>,
    /// Products recently delivered to a shop that orders each separately.
    pub supplied: Option<Vec<&'static str>>,
    /// Factory stock or the local shop’s regional market status.
    pub stock: Option<String>,
    /// How satisfied it is (0.0..=1.0), as the mission card counts it.
    pub satisfaction: f32,
    pub has_trip: bool,
    /// Its needs, those that cost the most first.
    pub needs: Vec<NeedLine>,
    /// Those who live there, for a home, or work there, for any other.
    pub people: Vec<PersonLine>,
}

/// One need of a building, in words.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NeedLine {
    pub title: &'static str,
    /// Pending, met, half met or unmet.
    pub state: NeedState,
    /// The share of its satisfaction it costs (0.0..=1.0).
    pub cost: f32,
    pub why: String,
    /// What would help, when it costs something.
    pub fix: Option<&'static str>,
    /// Where on the map the cause is, when it is in one place.
    pub focus: Option<[f32; 2]>,
}

/// One person who lives or works in a building.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PersonLine {
    /// Who they are, for picking them, as `Report::id` is written.
    pub id: String,
    pub name: &'static str,
    /// What they are doing now.
    pub doing: String,
    /// Whether something keeps them from setting off: no gap to pull out
    /// into, or no way to go.
    pub stuck: bool,
    /// How many times as long as on empty roads their drive to work takes,
    /// once measured.
    pub drive: Option<f32>,
    pub feeling: Feeling,
    /// Whether they have a letter open.
    pub letter: bool,
    /// Whether they have a job, are driving, and are in this building now.
    pub works: bool,
    pub driving: bool,
    pub here: bool,
    /// Where they are now, and the other end of their commute: work for a
    /// resident, home for a worker.
    pub now: [f32; 2],
    pub other: Option<[f32; 2]>,
}

#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NeedState {
    Pending,
    Met,
    Half,
    Unmet,
}

impl Need {
    /// Use the same thresholds in the panel and on the map.
    pub fn state(&self) -> NeedState {
        match self.cost {
            cost if cost < MET
                && matches!(
                    self.why,
                    Why::Drives(None) | Why::Staff { drives: None, .. }
                ) =>
            {
                NeedState::Pending
            }
            cost if cost < MET => NeedState::Met,
            cost if cost < HALF_MET => NeedState::Half,
            _ => NeedState::Unmet,
        }
    }
}

impl Town {
    /// What the building panel shows of a building. `None` if it is not one.
    pub fn report(&self, world: &World, id: Entity) -> Option<Report> {
        let building = self.building(id)?;
        let spec = building.model.spec();
        let (mut needs, survey) = self.surveyed_needs(world, id, &building);
        let satisfaction = satisfaction(&needs);
        let supplied = building.model.separate_orders().then(|| {
            needs
                .iter()
                .filter_map(|need| match need.why {
                    Why::Freight {
                        delivery: Delivery::Recent { .. },
                        ..
                    } => need.product.map(Resource::name),
                    _ => None,
                })
                .collect()
        });
        needs.sort_by(|a, b| b.cost.total_cmp(&a.cost));
        let people = match building.kind {
            Kind::Residential => self.residents(id),
            _ => self.workers(id),
        };
        let shop = (building.kind == Kind::Commercial && self.generated_play())
            .then(|| self.inside_shop(id));
        Some(Report {
            id: bits(id),
            model: building.model.index(),
            name: spec.name,
            at: [building.pos.x, building.pos.y],
            kind: building.kind,
            places: building.places,
            taken: building.taken,
            shoppers: shop.map_or(spec.shoppers, |s| s.limit(building.model, true)),
            shopping: shop.map_or_else(|| self.visitors(id), |s| s.customers),
            shop_staff: shop.map(|s| s.staff),
            takes: spec.inputs.iter().map(|resource| resource.name()).collect(),
            makes: spec.output.map(|resource| resource.name()),
            supplied,
            stock: if shop.is_some() {
                Some(self.market_note(id, &building, world.tick()))
            } else {
                self.production_note(id, &building, &survey, &people)
            },
            satisfaction,
            has_trip: building.has_trip,
            needs: (needs.iter())
                .map(|need| self.need_line(world, id, &building, need, &people))
                .collect(),
            people: (people.iter())
                .filter_map(|&person| self.person_line(world, person, &building, id, &survey))
                .collect(),
        })
    }

    fn production_note(
        &self,
        id: Entity,
        building: &Building,
        survey: &Survey,
        workers: &[Entity],
    ) -> Option<String> {
        let stock = self.stock_note(id, building, survey);
        if !self.generated_play() {
            return stock;
        }
        let spec = building.model.spec();
        let output = spec.output?;
        let staff = workers
            .iter()
            .filter(|&&worker| {
                self.entities
                    .get::<&Person>(worker)
                    .is_ok_and(|p| self.working_at(&p) == Some(id))
            })
            .count() as u32;
        let mut note = format!("{staff} on site · {} assigned. ", building.taken);
        if let Some(stock) = stock {
            note.push_str(stock.trim());
            note.push(' ');
        }
        if staff == 0 {
            note.push_str("Waiting for workers.");
        } else if !spec.processes() || building.stock.0 > 0 {
            let mut buyers = survey
                .buyers(output)
                .filter(|&to| survey.can(id, to))
                .peekable();
            if buyers.peek().is_none() {
                note.push_str("No reachable buyer. ");
            } else if buyers.all(|to| self.building(to).is_some_and(|b| b.stock.full())) {
                note.push_str("Buyers have full stock. ");
            } else if self.blocked_exits.contains(&id) {
                note.push_str("Exit blocked. ");
            } else if self.production.get(&id) == Some(&1.) {
                note.push_str("Load ready. Waiting for an order. ");
            }
            let rate = HOUR / super::logistics::staffed_load_time(staff);
            note.push_str(&format!("Capacity · {rate:.2} loads/game hour."));
        }
        Some(note.trim_end().to_owned())
    }

    fn stock_note(&self, id: Entity, building: &Building, survey: &Survey) -> Option<String> {
        let spec = building.model.spec();
        let output = spec.output?;
        if spec.inputs.is_empty() {
            return None;
        }
        let mut state = if let Some(trip) = self.freight.active.values().find(|trip| trip.to == id)
        {
            format!("{} on the way.", trip.resource.name())
        } else if building.stock.0 == 0 {
            let inputs = spec
                .inputs
                .iter()
                .map(|r| r.name().to_lowercase())
                .collect::<Vec<_>>();
            format!("Waiting for {}.", inputs.join(" or "))
        } else if !survey.has_buyer(output) && !self.generated_play() {
            format!("No buyer for {} yet.", output.name().to_lowercase())
        } else if building.taken == 0 && !self.generated_play() {
            "Waiting for workers.".into()
        } else if self.generated_play() {
            String::new()
        } else {
            "Each shipment uses one load.".into()
        };
        if output == Resource::Steel && self.generated_play() && !survey.has_buyer(output) {
            let shop = Model::LargeCommercial;
            let offer = crate::tuning::with(|t| t.buildings.models[shop.index()]);
            if self.deck_count(shop) > 0 {
                state.push_str(" Place your large shop and connect it to the mill.");
            } else if self.level() < offer.level && offer.weight > 0. {
                state.push_str(&format!(
                    " Your first steel buyer is the Level {} large shop.",
                    offer.level
                ));
            }
        }
        Some(format!(
            "Inputs in stock · {} of {} loads. {state}",
            building.stock.0,
            super::logistics::Stock::CAPACITY
        ))
    }

    /// A need of a building in words. `people` are those who live or work
    /// there.
    fn need_line(
        &self,
        world: &World,
        id: Entity,
        building: &Building,
        need: &Need,
        people: &[Entity],
    ) -> NeedLine {
        if self.generated_play() && matches!(need.why, Why::Air | Why::Noise { .. }) {
            return self.environment_line(world, id, need);
        }
        let travel = |drives: Option<f32>, whose| {
            if self.generated_play() {
                drives.map_or_else(
                    || "No measured commute yet.".into(),
                    |times| format!("Commutes take {times:.1}× the reference time for each mode."),
                )
            } else {
                drives_words(drives, whose)
            }
        };
        let (why, fix) = match need.why {
            Why::NoRoad => ("It stands on no road.".into(), "Join it to a road."),
            Why::Blocked(from, to) => {
                let name = |id| {
                    self.building(id)
                        .map_or("building", |b| b.model.spec().name)
                };
                (
                    format!("No route from {} to {}.", name(from), name(to)),
                    "Check for a missing road, then check one-way streets and allowed turns.",
                )
            }
            Why::Near => ("A shop is near.".into(), ""),
            Why::TooFar => ("No shop is near enough.".into(), "Place a shop near it."),
            Why::Drives(drives) => (
                travel(drives, "Drives to work"),
                "Ease the worst hold-up on their way, or give them another way.",
            ),
            Why::Staff { filled, drives } => (
                format!(
                    "{} of {} jobs filled. {}",
                    building.taken,
                    building.places,
                    travel(drives, "Their drives")
                ),
                match filled < 1.0 {
                    true => "Place homes that can reach it.",
                    false => "Ease the worst hold-up on its workers' way.",
                },
            ),
            Why::Reaches(share) => (
                format!("Its roads reach {:.0}% of the town.", share * 100.0),
                "Join its roads to the rest of the town.",
            ),
            Why::Air => (
                match self.smokiest(building) {
                    Some((model, _))
                        if need.cost >= MET && model.spec().kind == Kind::Commercial =>
                    {
                        format!("Exhaust near a {}.", model.spec().name.to_lowercase())
                    }
                    Some((model, _)) if need.cost >= MET => {
                        format!("Smoke from a {} nearby.", model.spec().name.to_lowercase())
                    }
                    _ => "The air is clean.".into(),
                },
                "Leave more space between this plot and the pollution source.",
            ),
            Why::Noise { road } => match (need.cost >= MET, road, building.noisy_work) {
                (false, ..) => ("Quiet.".into(), ""),
                (true, Some(_), _) | (true, None, None) => (
                    "A busy fast road is near.".into(),
                    "Calm the road: lower its speed, or send traffic another way.",
                ),
                (true, None, Some(work)) => (
                    format!("A {} is near: noisy.", work.spec().name.to_lowercase()),
                    "Leave a buffer between homes and noisy workplaces.",
                ),
            },
            Why::NoSupplier => (
                "No supplier in town.".into(),
                match need.product {
                    Some(Resource::Food) => {
                        "Place a food factory and supply it with grain or fish."
                    }
                    Some(Resource::CopperGoods) => "Supply a copper factory with copper ore.",
                    Some(Resource::Steel) => "Supply a steel mill with iron ore.",
                    _ => "Add a supplier.",
                },
            ),
            Why::Freight { out, delivery } => (
                delivery_words(out, delivery),
                match delivery {
                    Delivery::Recent { .. } => "Ease the way its trucks take.",
                    Delivery::Incoming => "",
                    _ if need.product.is_some() => {
                        "Check the supplier’s workers and raw materials."
                    }
                    _ => "Join its roads to a building that trades with it.",
                },
            ),
        };
        let costs = need.cost >= MET;
        NeedLine {
            title: need
                .product
                .map(Resource::name)
                .unwrap_or_else(|| match need.why {
                    Why::Drives(_) if self.generated_play() => "Quick commute",
                    Why::Drives(_) => "Quick drive to work",
                    Why::Freight { out: true, .. } => "Goods going out",
                    Why::Freight { out: false, .. } => "Goods coming in",
                    _ => title(need.kind),
                }),
            state: need.state(),
            cost: need.cost,
            why,
            fix: (costs && !fix.is_empty()).then_some(fix),
            focus: costs
                .then(|| self.cause(world, building, need, people))
                .flatten()
                .map(|at| [at.x, at.y]),
        }
    }

    /// Explain what reaches this particular plot. Two yards of the same
    /// kind can have different shifts, distances and amounts of stock.
    fn environment_line(&self, world: &World, id: Entity, need: &Need) -> NeedLine {
        let noise = need.kind == PenaltyKind::NoisePollution;
        let mut sources: Vec<_> = self
            .neighbours(id)
            .filter_map(|(source, distance)| {
                let (air, sound) = source.at(distance);
                let amount = if noise { sound } else { air };
                (amount > 0.).then_some((amount, source, distance))
            })
            .collect();
        sources.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut focus = sources.first().map(|(_, source, _)| source.pos);
        let mut why = String::new();
        let mut fix = "Leave more space between this plot and the pollution source.";
        if noise {
            why = self.noise_note(id, world.tick());
            let road = self.road_noise(id, world);
            if road > 0. {
                why += &format!(" Road noise at home {:.1}%.", road * 100.);
                why += " Street estimates can differ from this home's history.";
            }
            if let Why::Noise { road: Some(road) } = need.why {
                focus = Some(world.graph().segment(road).centre.middle());
                fix = "Divert traffic away from homes.";
            } else {
                fix = "Leave a buffer around noisy workplaces.";
            }
        } else if sources.is_empty() {
            why = "The air is clean.".into();
        }
        for (amount, source, metres) in sources {
            if !why.is_empty() {
                why.push(' ');
            }
            why += &format!(
                "{} · {metres:.0} m · {:.1}%.",
                source.model.spec().name,
                amount * 100.
            );
        }
        NeedLine {
            title: title(need.kind),
            state: need.state(),
            cost: need.cost,
            why,
            fix: (need.cost >= MET).then_some(fix),
            focus: focus.filter(|_| need.cost >= MET).map(|pos| pos.to_array()),
        }
    }

    /// Where on the map the cause of a need is: the worst hold-up on the
    /// drives to work of `people`, the loudest road, the noisy or smoky
    /// building near.
    fn cause(
        &self,
        world: &World,
        building: &Building,
        need: &Need,
        people: &[Entity],
    ) -> Option<Vec2> {
        match need.why {
            Why::Blocked(from, to) => {
                let dest = self.building(to)?;
                Some(if dest.pos == building.pos {
                    self.building(from)?.pos
                } else {
                    dest.pos
                })
            }
            Why::Drives(_)
            | Why::Staff {
                drives: Some(_), ..
            } => self.worst_hold_up(world, people),
            Why::Noise { road: Some(road) } => {
                let centre = &world.graph().segment(road).centre;
                Some(centre.point_at(centre.length() / 2.0))
            }
            Why::Noise { road: None } => {
                let work = building.noisy_work?;
                let reach = work.spec().noise_pollution.1;
                let mut buildings = self.entities.query::<&Building>();
                (buildings.iter())
                    .filter(|other| {
                        other.model == work && other.pos.distance(building.pos) <= reach
                    })
                    .map(|other| other.pos)
                    .min_by(|a, b| {
                        a.distance(building.pos)
                            .total_cmp(&b.distance(building.pos))
                    })
            }
            Why::Air => self.smokiest(building).map(|(_, at)| at),
            _ => None,
        }
    }

    /// The middle of the lane that held these people up the most, of those
    /// they remember and that are still there.
    fn worst_hold_up(&self, world: &World, people: &[Entity]) -> Option<Vec2> {
        let (graph, tick) = (world.graph(), world.tick());
        let worst_of = |person: &Person| {
            (person.mind.delays.iter())
                .map(|(&edge, delay)| (edge, delay.at(tick)))
                .filter(|&(edge, delay)| delay >= 1.0 && graph.edge_is_live(edge))
                .max_by(|a, b| a.1.total_cmp(&b.1))
        };
        let (edge, _) = (people.iter())
            .filter_map(|&id| worst_of(&*self.entities.get::<&Person>(id).ok()?))
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let path = &graph.edge(edge).path;
        Some(path.point_at(path.length() / 2.0))
    }

    /// The building whose smoke reaches this one most, as `look_round`
    /// measures smoke, and where it stands.
    fn smokiest(&self, building: &Building) -> Option<(Model, Vec2)> {
        let mut buildings = self.entities.query::<&Building>();
        (buildings.iter())
            .filter_map(|other| {
                let (strength, reach) = other.model.spec().air_pollution;
                let apart = other.pos.distance(building.pos);
                (strength > 0.0 && apart > 0.1 && apart <= reach).then_some((
                    other.model,
                    other.pos,
                    strength * (1.0 - apart / reach),
                ))
            })
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(model, at, _)| (model, at))
    }

    /// A person who lives or works in `building`, in a line.
    fn person_line(
        &self,
        world: &World,
        id: Entity,
        building: &Building,
        building_id: Entity,
        survey: &Survey,
    ) -> Option<PersonLine> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let places = self.whereabouts(world, id)?;
        let other = match building.kind {
            Kind::Residential => places.work,
            _ => (person.home != building_id).then_some(places.home),
        };
        let has_route = match (&person.place, person.held) {
            (Place::At(at), Some((to, _))) => survey.can(*at, to),
            _ => true,
        };
        Some(PersonLine {
            id: bits(id),
            name: person.name(),
            doing: self.doing(&person, world.tick(), has_route),
            stuck: !has_route || matches!(person.held, Some((_, super::Held::NoGap { .. }))),
            drive: person.commute_measured().then_some(person.commute),
            feeling: self.feeling(&person, world),
            letter: self.has_letter(id),
            works: person.work.is_some(),
            driving: matches!(person.place, Place::Driving(_)),
            here: matches!(person.place, Place::At(at) if at == building_id),
            now: [places.now.x, places.now.y],
            other: other.map(|at| [at.x, at.y]),
        })
    }
}

/// An entity as `Report::id` writes it.
fn bits(id: Entity) -> String {
    id.to_bits().get().to_string()
}

/// The title of a need of a kind.
fn title(kind: PenaltyKind) -> &'static str {
    match kind {
        PenaltyKind::NearbyCommercial => "Shop nearby",
        PenaltyKind::WorkplaceAccess => "Way to work",
        PenaltyKind::MapWideAccess => "Joined to the whole town",
        PenaltyKind::WorkerAccess => "Workers",
        PenaltyKind::SupplyDelivery => "Goods",
        PenaltyKind::AirPollution => "Clean air",
        PenaltyKind::NoisePollution => "Quiet street",
    }
}

/// How long drives take, as a sentence that starts with `whose`.
fn drives_words(drives: Option<f32>, whose: &str) -> String {
    match drives {
        Some(times) => format!("{whose} take {times:.1}× as long as on empty roads."),
        None => "No one has driven to work yet.".to_string(),
    }
}

/// How the last load in, or out, went.
fn delivery_words(out: bool, delivery: Delivery) -> String {
    let way = if out { "gone out" } else { "come in" };
    match delivery {
        Delivery::Stocked if out => "All buyers have full stores.".into(),
        Delivery::Stocked => "Raw materials in stock.".into(),
        Delivery::Incoming => "A load is on the way.".into(),
        Delivery::None => format!("No goods have {way} yet."),
        Delivery::Stale(ago) => format!("The last load was {} ago.", hours(ago)),
        Delivery::Recent { ago, slowness } => format!(
            "The last load was {} ago. Trucks take {slowness:.1}× as long as on empty roads.",
            hours(ago)
        ),
    }
}

/// A time on the game's clock, s, in hours or minutes.
fn hours(seconds: f32) -> String {
    let hours = seconds / HOUR;
    match hours >= 1.0 {
        true => format!("{:.0} h", hours.round()),
        false => format!("{:.0} min", (hours * 60.0).round().max(1.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Graph;
    use crate::town::tests::{put, street_town};

    #[test]
    fn a_building_is_as_satisfied_as_the_mission_card_counts_it() {
        let (mut world, mut town) = street_town();
        for _ in 0..2000 {
            town.step(&mut world);
        }
        let ids: Vec<Entity> = (town.entities.query::<(Entity, &Building)>().iter())
            .map(|(id, _)| id)
            .collect();
        let each: f32 = (ids.iter())
            .map(|&id| town.report(&world, id).unwrap().satisfaction)
            .sum();
        let mean = each / ids.len() as f32;
        let card = town.mission_status(&world).satisfaction;
        assert!((mean - card).abs() < 1e-4, "{mean} {card}");
    }

    #[test]
    fn a_home_lists_its_residents_and_a_workplace_its_workers() {
        let (world, town) = street_town();
        let mut homes = 0;
        let mut workplaces = 0;
        for (id, building) in town.entities.query::<(Entity, &Building)>().iter() {
            let report = town.report(&world, id).unwrap();
            let json = serde_json::to_value(&report).unwrap();
            assert_eq!(json["id"], id.to_bits().get().to_string());
            for person in json["people"].as_array().unwrap() {
                assert!(person["id"].is_string());
                assert_eq!(person["now"].as_array().unwrap().len(), 2);
            }
            let ids: Vec<&str> = report
                .people
                .iter()
                .map(|person| person.id.as_str())
                .collect();
            let want = match building.kind {
                Kind::Residential => {
                    homes += 1;
                    town.residents(id)
                }
                _ => {
                    workplaces += 1;
                    town.workers(id)
                }
            };
            let want: Vec<String> = want
                .iter()
                .map(|id| id.to_bits().get().to_string())
                .collect();
            assert_eq!(ids, want);
            assert_eq!(report.taken as usize, want.len());
        }
        assert!(homes > 0 && workplaces > 0);
    }

    #[test]
    fn a_home_far_from_any_shop_says_so_and_what_it_costs() {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(900.0, 0.0));
        graph.add_road(west, east, 10.0);
        let mut town = Town::new();
        let home = put(&mut town, &graph, 40.0, -12.0, Model::SmallResidential);
        put(&mut town, &graph, 860.0, 12.0, Model::SmallCommercial);
        let world = World::new(graph);

        let report = town.report(&world, home).unwrap();
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["kind"], "home");
        assert_eq!(json["needs"][0]["state"], "unmet");
        let shop = (report.needs.iter())
            .find(|need| need.title == "Shop nearby")
            .unwrap();
        assert!((shop.cost - 0.22).abs() < 1e-5, "{shop:?}");
        assert_eq!(shop.why, "No shop is near enough.");
        assert!(shop.fix.is_some());
        assert!((report.satisfaction - 0.78).abs() < 1e-4, "{report:?}");
        // Needs that cost the most come first, and those that cost nothing
        // ask for no fix.
        assert_eq!(report.needs[0].title, "Shop nearby");
        assert!(report.needs[1..].iter().all(|need| need.fix.is_none()));
    }

    #[test]
    fn a_home_on_a_road_of_its_own_is_cut_off() {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0.0, 0.0), graph.add_node(200.0, 0.0));
        graph.add_road(a, b, 10.0);
        let (c, d) = (graph.add_node(0.0, 600.0), graph.add_node(200.0, 600.0));
        graph.add_road(c, d, 10.0);
        let mut town = Town::new();
        let home = put(&mut town, &graph, 100.0, -12.0, Model::SmallResidential);
        put(&mut town, &graph, 100.0, 612.0, Model::SmallOffice);
        let world = World::new(graph);

        let report = town.report(&world, home).unwrap();
        let work = (report.needs.iter())
            .find(|need| need.title == "Way to work")
            .unwrap();
        assert!(work.why.starts_with("No route"));
        assert!(work.focus.is_some_and(|[_, y]| y > 600.0));
        assert!((work.cost - 0.30).abs() < 1e-5);
    }
}
