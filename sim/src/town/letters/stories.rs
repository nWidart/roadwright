//! One other story can run alongside the slow drives. A neighbour speaks
//! for a noisy street, a worker for a missed delivery or a broken route.
//! They thank the player only when the change reaches them.

use super::*;
use logistics::Order;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::town) enum Subject {
    Commute,
    Noise,
    Delivery(Option<Resource>),
    ToWork,
    Home,
}

impl Subject {
    pub(super) fn workplace(self, model: Model) -> String {
        let spec = model.spec();
        if self != Self::Commute && spec.kind == Kind::Commercial {
            return "shop".into();
        }
        spec.name.to_lowercase()
    }

    pub(super) fn problem(self, work: &str) -> Option<String> {
        Some(match self {
            Self::Commute => return None,
            Self::Noise => {
                "the road noise by my home is loud even at midnight. Could we slow the traffic?"
                    .into()
            }
            Self::Delivery(Some(product)) => format!(
                "our delivery of {} is overdue at the {work}.",
                product.name().to_lowercase()
            ),
            Self::Delivery(None) => {
                format!("we used to get supplies at the {work}. Our next delivery is overdue.")
            }
            Self::ToWork => format!(
                "I tried to get to work twice. I couldn't find a way from home to the {work}."
            ),
            Self::Home => {
                format!("my shift at the {work} ended and I couldn't find a way home.")
            }
        })
    }

    pub(super) fn answer(self, work: &str) -> Option<String> {
        Some(match self {
            Self::Commute => return None,
            Self::Noise => "The roads by my home are quiet tonight.".into(),
            Self::Delivery(Some(product)) => format!(
                "Our delivery of {} reached the {work}.",
                product.name().to_lowercase()
            ),
            Self::Delivery(None) => format!("A delivery reached us at the {work}."),
            Self::ToWork => format!("I made it to work at the {work}."),
            Self::Home => format!("I made it home from the {work}."),
        })
    }
}

impl Town {
    fn room_for_story(&self, tick: u64) -> bool {
        day(tick) > 1
            && tick >= self.no_letter_before
            && self.letters.len() < MOST_LETTERS
            && self.letters.iter().all(|l| l.subject == Subject::Commute)
    }

    fn write_story(&mut self, writer: Entity, subject: Subject, tick: u64) {
        self.letters.push(Letter {
            writer,
            subject,
            times: 0.0,
            seconds: 0.0,
            latest: 0.0,
            at_the_drive: false,
            quick: 0,
        });
        self.no_letter_before = tick + ticks(PAUSE);
    }

    fn finish_story(&mut self, place: usize, tick: u64) {
        let letter = self.letters.remove(place);
        self.thank(letter, tick, None);
        self.no_letter_before = tick + ticks(PAUSE);
    }

    // One missed turn while roads are being built is no cause for a letter.
    pub(in crate::town) fn still_no_way(&mut self, id: Entity, to_work: bool, tick: u64) {
        if self.room_for_story(tick) && !self.has_letter(id) {
            let subject = if to_work {
                Subject::ToWork
            } else {
                Subject::Home
            };
            self.write_story(id, subject, tick);
        }
    }

    pub(in crate::town) fn trip_ended(&mut self, writer: Entity, tick: u64, drove: bool) {
        let Some(place) = self.letters.iter().position(|l| {
            l.writer == writer && matches!(l.subject, Subject::ToWork | Subject::Home)
        }) else {
            return;
        };
        if drove {
            self.finish_story(place, tick);
        } else {
            // Clear and road edits can put someone there on foot.
            self.letters.remove(place);
        }
    }

    pub(in crate::town) fn delivered(&mut self, Order(to, product): Order, tick: u64) {
        if let Some(place) = self.letters.iter().position(|l| {
            matches!(l.subject, Subject::Delivery(goods) if goods.is_none() || goods == product)
                && self
                    .entities
                    .get::<&Person>(l.writer)
                    .is_ok_and(|p| p.work == Some(to))
        }) {
            self.finish_story(place, tick);
        }
    }

    pub(super) fn story_is_valid(&self, subject: Subject, person: &Person, work: Entity) -> bool {
        match subject {
            Subject::Delivery(product) => {
                self.freight.inbound.contains_key(&Order(work, product))
                    && self.building(work).is_some()
            }
            Subject::ToWork | Subject::Home => {
                let trip = if subject == Subject::ToWork {
                    (person.home, work)
                } else {
                    (work, person.home)
                };
                match &person.place {
                    Place::At(at) => {
                        *at == trip.0 && person.held.is_some_and(|(to, _)| to == trip.1)
                    }
                    Place::Walking { from, to, .. } => (*from, *to) == trip,
                    Place::Bus(r) => (r.from, r.to) == trip,
                    Place::Driving(d) => (d.from, d.to) == trip,
                }
            }
            Subject::Noise => true,
            Subject::Commute => false,
        }
    }

    pub(in crate::town) fn midnight_letters(&mut self, world: &World) {
        let tick = world.tick();
        if let Some(place) = self
            .letters
            .iter()
            .position(|l| l.subject == Subject::Noise)
        {
            let home = self
                .entities
                .get::<&Person>(self.letters[place].writer)
                .unwrap()
                .home;
            let writer = self.letters[place].writer;
            if self.generated_play() && self.start_noise_day(home) {
                return;
            }
            if self.daily_noise(home, world) < HEARD_ROAD
                && (!self.generated_play() || self.quiet_service(world, writer))
            {
                self.close_noise(writer);
                self.finish_story(place, tick);
            }
            return;
        }
        if !self.room_for_story(tick) {
            return;
        }
        // A late delivery needs a past arrival and no load already on the way.
        let fresh = logistics::delivery_fresh();
        let underway = self.orders_on_the_way();
        let wanted =
            |(id, person): (Entity, &Person)| {
                let work = person.work?;
                if self.has_letter(id) {
                    return None;
                }
                let building = self.building(work)?;
                if building.stock.0 == 0 {
                    for order in Order::at(work, building.model) {
                        if self.freight.inbound.get(&order).is_some_and(|last| {
                            tick.saturating_sub(last.last_tick) as f32 * DT > fresh
                        }) && !underway.contains(&order)
                        {
                            return Some((id, Subject::Delivery(order.1)));
                        }
                    }
                }
                // Start well above the quiet threshold so a small change in
                // passing traffic cannot keep opening and closing a letter.
                (self.daily_noise(person.home, world) >= 2.0 * HEARD_ROAD)
                    .then_some((id, Subject::Noise))
            };
        let next = self
            .entities
            .query::<(Entity, &Person)>()
            .iter()
            .filter_map(wanted)
            .min_by_key(|(id, _)| *id);
        if let Some((writer, subject)) = next {
            if self.generated_play() && subject == Subject::Noise {
                let home = self.entities.get::<&Person>(writer).unwrap().home;
                self.start_noise_day(home);
            }
            self.write_story(writer, subject, tick);
        }
    }

    /// The inspector reads the current roads, even while the clock is stopped.
    pub fn letter_help(&self, world: &World, writer: Entity) -> String {
        let Some(letter) = self.letters.iter().find(|l| l.writer == writer) else {
            return String::new();
        };
        let Ok(person) = self.entities.get::<&Person>(writer) else {
            return String::new();
        };
        match letter.subject {
            Subject::Commute => String::new(),
            Subject::Noise if self.generated_play() => self.noise_help(person.home, world.tick()),
            Subject::Noise => {
                let road = self
                    .loudest_road(person.home, world)
                    .filter(|(_, noise)| *noise >= HEARD_ROAD);
                let now = match road {
                    Some((id, _)) => {
                        let speed = world.graph().segment(id).speed_limit * 3.6;
                        format!(
                            "The loudest road here allows {speed:.0} km/h. Slow it or divert traffic."
                        )
                    }
                    None => "Quiet by this home now.".into(),
                };
                format!("{now} Checked at midnight.")
            }
            Subject::Delivery(product) => {
                let work = person.work.unwrap();
                if let Some(trip) = self
                    .freight
                    .active
                    .values()
                    .find(|trip| trip.to == work && product.is_none_or(|r| r == trip.resource))
                {
                    return format!(
                        "{} is on the way. The delivery must reach the pin.",
                        trip.resource.name()
                    );
                }
                let inputs = match product {
                    Some(_) => product.as_slice(),
                    None => self.building(work).unwrap().model.spec().inputs,
                };
                let goods = inputs
                    .iter()
                    .map(|r| r.name().to_lowercase())
                    .collect::<Vec<_>>()
                    .join(" or ");
                format!(
                    "Check the route from a staffed supplier. A load of {goods} must reach the pin."
                )
            }
            Subject::ToWork | Subject::Home => {
                let name = person.name();
                let state = match person.place {
                    Place::Bus(_) | Place::Driving(_) => format!("{name} is on the way."),
                    _ if self.held_route_exists(&person, world) => {
                        format!("Route open. {name} is waiting to leave.")
                    }
                    _ => {
                        "No road through. Check for gaps, one-way streets and blocked turns.".into()
                    }
                };
                format!("The pin marks work. {state} This letter closes when {name} arrives.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::curve::Bezier;
    use crate::editor::demolish;
    use crate::graph::Lanes;
    use crate::save::{load, save};
    use crate::town::tests::{put, street};

    #[track_caller]
    fn until(world: &mut World, town: &mut Town, done: impl Fn(&Town) -> bool) {
        for _ in 0..ticks(3.0 * DAY) {
            town.step(world);
            if done(town) {
                return;
            }
        }
        panic!("no change in three days");
    }

    fn reload(world: &mut World, town: &mut Town) {
        let bytes = save(world, town);
        (*world, *town) = load(&bytes).unwrap();
        assert_eq!(save(world, town), bytes);
    }

    fn one_letter(world: &World, town: &Town, words: &str, pin: Entity) -> Entity {
        let letters = town.letters(world.graph(), world.tick());
        assert_eq!(letters.len(), 1);
        let letter = letters[0];
        assert!(letter.said().contains(words), "{}", letter.said());
        assert_eq!(letter.pin(), town.building(pin).unwrap().pos);
        letter.writer
    }

    fn answered(world: &mut World, town: &mut Town, words: &str) {
        assert!(town.letters.is_empty());
        reload(world, town);
        for _ in 0..ticks(20.0) {
            town.step(world);
        }
        let thanks = town.thanks(world.tick());
        assert_eq!(thanks.len(), 1);
        assert!(thanks[0].said().contains(words), "{}", thanks[0].said());
        assert_eq!(thanks[0].paid, 0);
    }

    #[test]
    fn noise_is_checked_at_midnight_even_after_removal_and_undo() {
        let mut graph = street();
        let a = graph.add_node(0.0, -48.0);
        let b = graph.add_node(100.0, -48.0);
        let line = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        let road = graph.add_segment_with(a, b, line, 70.0 / 3.6, Lanes::two_way(3));
        let mut town = Town::new();
        let home = put(&mut town, &graph, 50.0, -12.0, Model::SmallResidential);
        put(&mut town, &graph, 160.0, 12.0, Model::SmallOffice);
        town.settle(&graph, 2);
        let mut world = World::new(graph);
        until(&mut world, &mut town, |town| !town.letters.is_empty());
        assert_eq!(world.tick(), step_at(2, 0.0));
        let writer = one_letter(&world, &town, "noise", home);
        reload(&mut world, &mut town);
        world.edit(|graph| (demolish(graph, road), ()));
        town.sync_roads(&mut world);
        assert!(town.letter_help(&world, writer).contains("Quiet"));
        assert!(world.undo());
        town.sync_roads(&mut world);
        assert!(town.letter_help(&world, writer).contains("70 km/h"));
        while day(world.tick()) < 3 {
            town.step(&mut world);
        }
        assert_eq!(one_letter(&world, &town, "noise", home), writer);
        assert!(town.thanks.is_empty());
        assert!(world.redo());
        until(&mut world, &mut town, |town| !town.thanks.is_empty());
        assert_eq!(world.tick(), step_at(4, 0.0));
        answered(&mut world, &mut town, "quiet");
    }

    #[test]
    fn a_steel_shortage_survives_a_food_delivery_and_a_reload() {
        use logistics::Order;
        let graph = street();
        let mut town = Town::new();
        let shop = put(&mut town, &graph, 160., 26., Model::LargeCommercial);
        let home = put(&mut town, &graph, 220., -12., Model::SmallResidential);
        town.move_in(&graph, home, 0);
        town.hire(&graph, 0);
        let mut world = World::new(graph);
        while day(world.tick()) < 3 {
            town.step(&mut world);
        }
        let steel = Order(shop, Some(Resource::Steel));
        let food = Order(shop, Some(Resource::Food));
        town.freight.inbound.entry(steel).or_default().record(0, 1.);
        town.freight
            .inbound
            .entry(food)
            .or_default()
            .record(world.tick(), 1.);
        town.midnight_letters(&world);
        let writer = one_letter(&world, &town, "steel", shop);
        assert!(town.letter_help(&world, writer).contains("steel"));
        reload(&mut world, &mut town);
        town.delivered(food, world.tick());
        assert!(town.has_letter(writer));
        town.delivered(steel, world.tick());
        assert!(!town.has_letter(writer));
    }

    #[test]
    fn a_shop_that_lost_its_supply_needs_a_real_delivery_to_that_shop() {
        let graph = street();
        let mut town = Town::new();
        let shop = put(&mut town, &graph, 160.0, 12.0, Model::SmallCommercial);
        let home = put(&mut town, &graph, 220.0, -12.0, Model::SmallResidential);
        town.move_in(&graph, home, 0);
        town.hire(&graph, 0);
        let mut world = World::new(graph);
        while day(world.tick()) < 2 {
            town.step(&mut world);
        }
        assert!(town.letters.is_empty(), "never supplied");
        let farm = put(&mut town, world.graph(), 50.0, 30.0, Model::Farm);
        until(&mut world, &mut town, |town| town.deliveries() > 0);
        town.remove(world.graph(), farm, world.tick());
        until(&mut world, &mut town, |town| !town.letters.is_empty());
        let writer = one_letter(&world, &town, "delivery", shop);
        assert!(town.letter_help(&world, writer).contains("food"));
        reload(&mut world, &mut town);
        put(&mut town, world.graph(), 50.0, 30.0, Model::Farm);
        until(&mut world, &mut town, |town| {
            town.active_freight_count() > 0
        });
        assert!(town.letter_help(&world, writer).contains("on the way"));
        town.clear_traffic(&mut world);
        assert!(town.has_letter(writer) && town.thanks.is_empty());
        world.budget_mut().set_free(false);
        let before = world.budget().metres();
        until(&mut world, &mut town, |town| !town.thanks.is_empty());
        assert_eq!(town.deliveries(), 2);
        assert_eq!(
            world.budget().metres() - before,
            crate::budget::FOR_EACH_LOAD
        );
        answered(&mut world, &mut town, "delivery");
    }

    #[test]
    fn losing_the_way_home_after_a_shift_is_a_different_trip() {
        let graph = street();
        let mut town = Town::new();
        let home = put(&mut town, &graph, 50.0, -12.0, Model::SmallResidential);
        let work = put(&mut town, &graph, 250.0, 12.0, Model::SmallCommercial);
        // Keep a single worker so another shift cannot write first.
        town.entities
            .query_one_mut::<&mut Building>(home)
            .unwrap()
            .places = 1;
        town.settle(&graph, 1);
        town.set_deck_enabled(true);
        let writer = town.residents(home)[0];
        let mut world = World::new(graph);
        until(
            &mut world,
            &mut town,
            |town| matches!(town.entities.get::<&Person>(writer).unwrap().place, Place::At(at) if at == work),
        );
        let road = town.building(home).unwrap().door.segment;
        world.edit(|graph| (demolish(graph, road), ()));
        until(&mut world, &mut town, |town| !town.letters.is_empty());
        assert_eq!(one_letter(&world, &town, "way home", work), writer);
        let (copy, mut removed) = load(&save(&world, &town)).unwrap();
        removed.remove(copy.graph(), work, copy.tick());
        assert!(removed.letters.is_empty() && removed.thanks.is_empty());
        assert!(world.undo());
        until(&mut world, &mut town, |town| !town.thanks.is_empty());
        answered(&mut world, &mut town, "home from the shop");
    }

    #[test]
    fn a_broken_commute_needs_the_writers_own_arrival() {
        let mut graph = Graph::new();
        let nodes = [0.0, 100.0, 200.0, 300.0].map(|x| graph.add_node(x, 0.0));
        graph.add_road(nodes[0], nodes[1], 10.0);
        let (link, _) = graph.add_road(nodes[1], nodes[2], 10.0);
        let link = graph.edge(link).segment;
        graph.add_road(nodes[2], nodes[3], 10.0);
        let mut town = Town::new();
        put(&mut town, &graph, 50.0, -12.0, Model::SmallResidential);
        let work = put(&mut town, &graph, 250.0, 12.0, Model::SmallOffice);
        town.settle(&graph, 2);
        let mut world = World::new(graph);
        world.edit(|graph| (demolish(graph, link), ()));
        until(&mut world, &mut town, |town| !town.letters.is_empty());
        assert!(day(world.tick()) >= 2);
        let writer = one_letter(&world, &town, "to work", work);
        assert!(town.letter_help(&world, writer).contains("one-way"));
        for _ in 0..ticks(DAY) {
            town.step(&mut world);
        }
        assert_eq!(one_letter(&world, &town, "to work", work), writer);
        assert!(world.undo());
        town.sync_roads(&mut world);
        assert!(town.has_letter(writer) && town.thanks.is_empty());
        assert!(town.letter_help(&world, writer).contains("Route open"));
        assert!(world.redo());
        town.sync_roads(&mut world);
        assert!(town.letter_help(&world, writer).contains("one-way"));
        assert!(world.undo());
        town.sync_roads(&mut world);
        until(&mut world, &mut town, |town| {
            town.driving.values().any(|&id| id == writer)
        });
        reload(&mut world, &mut town);
        assert!(town.letter_help(&world, writer).contains("on the way"));
        let (mut copy, mut cleared) = load(&save(&world, &town)).unwrap();
        cleared.clear_traffic(&mut copy);
        assert!(!cleared.has_letter(writer) && cleared.thanks.is_empty());
        until(&mut world, &mut town, |town| !town.thanks.is_empty());
        assert!(
            matches!(town.entities.get::<&Person>(writer).unwrap().place, Place::At(at) if at == work)
        );
        answered(&mut world, &mut town, "made it to work");
    }
}
