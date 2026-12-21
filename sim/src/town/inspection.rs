//! Describe roads, buildings and residents for the inspector.

use super::{
    BORED, Building, Choice, Feeling, HEARD_ROAD, Held, Person, Place, Town, WANTS_OUT, WORKDAY,
    Whereabouts, clock, commute_cost, logistics, time, whole,
};
use crate::catalogue::{Kind, Model};
use crate::graph::SegmentId;
use crate::world::World;
use hecs::Entity;

impl Town {
    /// Live traffic and the trips residents remember on one road.
    pub fn describe_road(&self, world: &World, road: SegmentId) -> Option<String> {
        let graph = world.graph();
        if !graph.segment_is_live(road) {
            return None;
        }
        let lanes: Vec<_> = graph.segment(road).edges().collect();
        let flow: f32 = lanes.iter().map(|&lane| world.flow(lane)).sum();
        let delay = lanes
            .iter()
            .map(|&lane| world.delay(lane))
            .fold(0.0, f32::max);
        let mut tried = 0;
        let mut usual = 0;
        for person in self.entities.query::<&Person>().iter() {
            if person.mind.has_driven(&lanes) {
                tried += 1;
                usual += usize::from(person.mind.usually_takes(&lanes));
            }
        }
        let mut count = 0;
        let mut destinations = std::collections::BTreeMap::new();
        for (vehicle, route) in world
            .entities()
            .query::<(Entity, &crate::vehicle::Route)>()
            .iter()
        {
            if !lanes.contains(&route.edge()) {
                continue;
            }
            count += 1;
            if let Some(person) = self.driver(vehicle)
                && let Ok(person) = self.entities.get::<&Person>(person)
                && let Place::Driving(drive) = &person.place
                && let Some(place) = self.building(drive.to)
            {
                *destinations.entry(place.model.spec().name).or_insert(0) += 1;
            }
        }
        let mut note = format!(
            "Road traffic\n{count} here · {flow:.1} exits/min · {delay:.1} s worst lane delay\n{tried} residents tried it · {usual} use it regularly"
        );
        if let Some((name, n)) = destinations.iter().max_by_key(|(_, n)| **n) {
            note.push_str(&format!("\nMost common destination now · {name} ({n})"));
        }
        Some(note)
    }

    /// One line about a building. `None` if it is not one.
    pub fn describe_building(&self, world: &World, building: Entity) -> Option<String> {
        let found = self.building(building)?;
        let Building {
            model,
            places,
            taken,
            ..
        } = found;
        let pollution = self.pollution(building, &found);
        let air_pollution = pollution.air;
        let noisy_work = pollution.work;
        let spec = model.spec();
        let name = spec.name;
        Some(match spec.kind {
            Kind::Residential => {
                let mut around = String::new();
                if air_pollution > 0.04 {
                    around += " Air pollution nearby.";
                }
                if let Some(work) = noisy_work {
                    let work = work.spec().name.to_lowercase();
                    around += &format!(" A {work} is near: noisy.");
                }
                if self.generated_play() {
                    around += &format!(" {}", self.noise_note(building, world.tick()));
                } else if self.road_noise(building, world) >= HEARD_ROAD {
                    around += " A busy road is near: noisy.";
                }
                format!("{name}: {taken} of {places} residents.{around}")
            }
            Kind::Office => format!("{name}: {taken} of {places} workers."),
            Kind::Commercial if self.generated_play() => {
                let inside = self.inside_shop(building);
                let free = inside.limit(model, true).saturating_sub(inside.customers);
                format!(
                    "{name}: {} of {taken} assigned workers on site · {} shoppers · {free} free.",
                    inside.staff, inside.customers
                )
            }
            Kind::Commercial => {
                let shoppers = self.visitors(building);
                format!(
                    "{name}: {taken} of {places} workers · {shoppers} of {} shoppers.",
                    spec.shoppers
                )
            }
            Kind::Production => {
                let mut parts = vec![format!("{name}: {taken} of {places} workers")];
                if !spec.inputs.is_empty() {
                    let ins: Vec<&str> = spec.inputs.iter().map(|r| r.name()).collect();
                    parts.push(format!("takes {}", ins.join(" / ")));
                }
                if let Some(out) = spec.output {
                    parts.push(format!("produces {}", out.name()));
                }
                if model == Model::Farm && air_pollution > 0.04 {
                    parts.push("affected by air pollution".to_string());
                }
                format!("{}.", parts.join(" · "))
            }
        })
    }

    /// Where a person is, and the places they go between.
    pub fn whereabouts(&self, world: &World, person: Entity) -> Option<Whereabouts> {
        let person = self.entities.get::<&Person>(person).ok()?;
        let at = |building: Entity| self.building(building).map(|building| building.pos);
        let home = at(person.home)?;
        let (now, driving) = match &person.place {
            Place::At(building) => (at(*building).unwrap_or(home), None),
            Place::Walking { from, to, started } => (
                self.walker_position(world, *from, *to, *started)
                    .unwrap_or(home),
                None,
            ),
            Place::Bus(ride) => (self.rider_position(world, ride).unwrap_or(home), None),
            Place::Driving(drive) => {
                let line = world.route_ahead(drive.vehicle);
                let front = line.and_then(|line| line.first().copied());
                (
                    front.unwrap_or(home),
                    at(drive.to).map(|to| (to, drive.vehicle)),
                )
            }
        };
        Some(Whereabouts {
            now,
            home,
            work: person.work.and_then(at),
            driving,
        })
    }

    /// Who a person is, what they are doing, and why they drive the way they
    /// do, a line for each. `None` if there is no such person.
    pub fn describe(&self, world: &World, id: Entity) -> Option<String> {
        let person = self.entities.get::<&Person>(id).ok()?;
        let tick = world.tick();

        let mut lines = Vec::new();
        lines.push(match person.work {
            Some(_) => format!(
                "{}. Works {} to {}.",
                person.name(),
                time(person.shift),
                time(person.shift + WORKDAY)
            ),
            None => format!("{}. Has no job yet.", person.name()),
        });
        lines.push(self.doing(&person, tick, self.held_route_exists(&person, world)));

        let thinking = match &person.place {
            Place::Driving(drive) => {
                if drive.waited >= 1.0 {
                    lines.push(format!("Waited {:.0} s to pull out.", drive.waited));
                }
                Some(drive.thinking)
            }
            Place::Walking { .. } | Place::Bus(_) => None,
            Place::At(_) => person.last,
        };

        if let Some(thinking) = thinking {
            let driving = matches!(person.place, Place::Driving(_));
            lines.push(match (thinking.choice, driving) {
                (Choice::New, true) => {
                    "First time on this trip: taking what looks quickest.".to_string()
                }
                (Choice::New, false) => {
                    "Last trip was a first: took what looked quickest.".to_string()
                }
                (Choice::Usual, true) => "Taking the usual way.".to_string(),
                (Choice::Usual, false) => "Last trip: the usual way.".to_string(),
                (Choice::UsualAnyway(saving), _) => format!(
                    "{} the usual way. Another looks {} s quicker: not enough to change a habit.",
                    if driving { "Taking" } else { "Last trip:" },
                    whole(saving)
                ),
                (Choice::Changed(saving), _) => format!(
                    "{} a new way: the usual one has got slow, and this looks {} s quicker.",
                    if driving { "Trying" } else { "Last trip tried" },
                    whole(saving)
                ),
                (Choice::Rerouted, _) => format!(
                    "The usual way is gone. {} another.",
                    if driving { "Trying" } else { "Last trip tried" }
                ),
            });
            lines.push(format!(
                "{} a drive of {} s. On empty roads it takes {} s.",
                if driving { "Expects" } else { "Expected" },
                whole(thinking.expected),
                whole(thinking.empty_roads)
            ));
            lines.push(format!(
                "Had driven {} of the {} roads on the way before.",
                thinking.known, thinking.roads
            ));
        }
        let by_a_park = self
            .building(person.home)
            .is_some_and(|home| home.by_a_park);
        lines.push(
            match self.feeling(&person, world) {
                Feeling::Happy if by_a_park => "Happy: lives by a park.",
                Feeling::Happy => "Happy.",
                Feeling::AllRight => "All right. Would like to go out.",
                Feeling::Leaving => "Bored: has had no fun for days. Moves out if it lasts.",
                Feeling::Bored => "Bored: has had no fun for days.",
            }
            .to_string(),
        );
        if self.generated_play() {
            if let Some(trip) = self.feedback.work.get(&id) {
                lines.push(trip.describe());
            }
            if commute_cost(person.commute) > 0.0 {
                lines.push(format!(
                    "Unhappy about the last commute. It took {:.1}× the reference time.",
                    person.commute
                ));
            }
        } else if commute_cost(person.commute) > 0.0 {
            lines.push(format!(
                "Unhappy about the drive to work: it took {:.1}× as long as on empty roads.",
                person.commute
            ));
        }
        let remembered = person.mind.delays.values().map(|delay| delay.at(tick));
        let worst = remembered.fold(0.0, f32::max);
        if worst >= 5.0 {
            lines.push(format!(
                "Knows {} roads. Worst hold-up remembered: {} s.",
                person.mind.delays.len(),
                worst.round()
            ));
        }
        Some(lines.join("\n"))
    }

    /// An edit can open or cut the route before the driver tries again.
    pub(super) fn held_route_exists(&self, person: &Person, world: &World) -> bool {
        let (Place::At(at), Some((to, _))) = (&person.place, person.held) else {
            return true;
        };
        let Some((from, to)) = self.building(*at).zip(self.building(to)) else {
            return false;
        };
        logistics::fast_way(world, from.door, to.door).is_some()
    }

    pub(super) fn doing(&self, person: &Person, tick: u64, has_route: bool) -> String {
        let kind_of = |building: Entity| self.building(building).map(|building| building.kind);
        let name_of = |building: Entity| match kind_of(building) {
            Some(Kind::Office | Kind::Production) => "work",
            Some(Kind::Commercial) => "commercial",
            _ => "home",
        };
        let building = match &person.place {
            Place::Walking { to, .. } => return format!("Walking to {}.", name_of(*to)),
            Place::Bus(ride) => return ride.describe(self, tick, name_of(ride.to)),
            Place::Driving(drive) => return format!("Driving to {}.", name_of(drive.to)),
            Place::At(building) => *building,
        };
        let until = time(clock(person.wake_at.max(tick)));
        match (person.held, kind_of(building)) {
            (Some((to, _)), _) if !has_route => {
                format!("Wants to drive to {}. No road goes there.", name_of(to))
            }
            (Some((to, Held::NoGap { .. })), _) => format!(
                "Wants to drive to {}. Waiting for a gap in the traffic.",
                name_of(to)
            ),
            (Some((to, Held::NoWay)), _) => {
                format!("Route to {} restored. Trying again shortly.", name_of(to))
            }
            (None, Some(Kind::Office | Kind::Production)) => format!("At work until {until}."),
            (None, Some(Kind::Commercial)) if person.work == Some(building) => {
                format!("At work until {until}.")
            }
            (None, Some(Kind::Commercial)) => format!("Shopping until {until}."),
            (None, _) if person.work.is_some() => format!("At home. Leaves for work at {until}."),
            (None, _) => "At home.".to_string(),
        }
    }

    /// How a person feels now. Whether they would like to go out goes by
    /// their mood less their garden, as it does when they decide.
    pub(super) fn feeling(&self, person: &Person, world: &World) -> Feeling {
        let fun = person.fun_left(world.tick());
        if self.mood_out(person, world, fun) >= WANTS_OUT {
            Feeling::Happy
        } else if self.mood(person, world) >= BORED {
            Feeling::AllRight
        } else if person.bored_since.is_some() {
            Feeling::Leaving
        } else {
            Feeling::Bored
        }
    }
}
