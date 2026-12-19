//! Through drivers: people who live outside the town and cross it, from
//! one gate to the other.
//!
//! Each lives beyond one of the two gates. They come in through it in the
//! morning rush and leave by the other gate, and come back the same way
//! in the evening rush. They know the town as well as the people who live
//! in it: each has a `Mind` of their own, which learns the roads as a
//! resident's does and chooses a way by the same rules.
//!
//! They are not people of the town. They are not counted as people or
//! workers, the town does not grow or shrink for them, and they write no
//! letters. Their cars are cars, so they are heard on a fast road as
//! any car is; there is no rule of its own for them on a slow street.
//!
//! At midnight each crossing of the day pays a toll by how quick it was
//! (see `budget::Crossings`), and the number of drivers follows the
//! roads: more come after a day of quick crossings, and fewer after a
//! slow one. So a road that speeds the crossing pays more within days,
//! not only for each crossing.
//!
//! They only cross while both gates are open. While a gate is shut
//! nobody sets off, and nothing here touches the town's dice, the
//! handles of its buildings and people, or the order of anything, so the
//! town plays as a town with no gates. A driver who is in town when a
//! gate shuts finishes the crossing.

use super::*;
use crate::budget::Crossings;

/// How many people of the town there are for each through driver.
const PEOPLE_EACH: u32 = 8;
/// The fewest through drivers there are while the gates are open.
const FEWEST: u32 = 3;
/// After a day on which at least this share of crossings were in good
/// time, one more driver comes. More makes the pool slower to grow.
const MORE_AFTER: f32 = 0.8;
/// After a day on which less than this share were, one goes, down to
/// `through_drivers_for` the town. Less lets a slow crossing keep its
/// drivers longer.
const FEWER_BELOW: f32 = 0.5;
/// When through drivers set off in the morning, from and to, as seconds
/// into the day: while the town drives to work, whose shifts mostly
/// start between 6:00 and 9:30.
const MORNING: (f32, f32) = (6.0 * HOUR, 9.0 * HOUR);
/// When they set off back in the evening: as the town drives home, eight
/// hours after the shifts start and a little more.
const EVENING: (f32, f32) = (14.5 * HOUR, 18.0 * HOUR);

/// How many through drivers cross a town where `people` live.
pub fn through_drivers_for(people: u32) -> u32 {
    (people / PEOPLE_EACH).max(FEWEST)
}

/// The through traffic of a town.
#[derive(Clone, Debug)]
pub(super) struct Through {
    drivers: Vec<Driver>,
    /// The crossings that ended today, in the order they ended.
    crossings: Vec<Crossing>,
    /// Their own dice, so that the town's are never touched.
    rng: Rng,
    /// The day on which the number of drivers was last fitted to the
    /// town. 0 to fit it at the next step.
    fitted_on: u32,
    /// How many drivers there have been, which numbers the next.
    ever: u32,
    /// How many more drivers there are than `through_drivers_for` the
    /// town: one more for each day of quick crossings, one less for each
    /// slow one.
    extra: u32,
}

/// Someone who lives outside the town and crosses it.
#[derive(Clone, Debug)]
struct Driver {
    id: u32,
    /// The gate they live beyond, 0 or 1: they come in through it in the
    /// morning, and leave through it in the evening.
    home: usize,
    /// When they set off in the morning and in the evening, as seconds
    /// into the day.
    morning: f32,
    evening: f32,
    /// What they know of the roads. A trip is known by the gate they come
    /// in through: gates never go, and have no handle.
    mind: Mind<usize>,
    /// The crossing they are on.
    crossing: Option<OnTheWay>,
    /// The step at which they next set off, and the gate they come in
    /// through. `None` to work it out at the next step.
    next: Option<(u64, usize)>,
    /// The step since which they have looked for a gap to pull in at the
    /// gate, if they are.
    held: Option<u64>,
}

/// A crossing that is on.
#[derive(Clone, Copy, Debug)]
struct OnTheWay {
    vehicle: Entity,
    /// The gate they came in through.
    from: usize,
    thinking: Thinking,
    /// How long they waited for a gap to pull in, s.
    waited: f32,
}

/// A crossing that ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    /// Who drove it, by number.
    pub driver: u32,
    /// The gate they came in through, as its place in the list. They left
    /// through the other.
    pub from: usize,
    /// How long it took, with the wait to pull in at the gate, s.
    pub took: f32,
    /// How long it would take a driver alone on the roads, s.
    pub alone: f32,
    /// The step at which it ended.
    pub at: u64,
}

impl Through {
    pub(super) fn new() -> Self {
        Self {
            drivers: Vec::new(),
            crossings: Vec::new(),
            rng: Rng::new(0x7468_726f_7567_6800),
            fitted_on: 0,
            ever: 0,
            extra: 0,
        }
    }

    /// Fits the number of drivers to a town where `people` live, with the
    /// extra the roads have earned: new drivers come, or drivers who are
    /// not on the road go, the newest first. Someone on the road goes at a
    /// later fit.
    fn fit(&mut self, people: u32) {
        let wanted = (through_drivers_for(people) + self.extra) as usize;
        while self.drivers.len() < wanted {
            let id = self.ever;
            self.ever += 1;
            self.drivers.push(Driver {
                id,
                home: id as usize % 2,
                morning: self.rng.between(MORNING.0, MORNING.1),
                evening: self.rng.between(EVENING.0, EVENING.1),
                mind: Mind::default(),
                crossing: None,
                next: None,
                held: None,
            });
        }
        while self.drivers.len() > wanted {
            let Some(last) = self.drivers.iter().rposition(|d| d.crossing.is_none()) else {
                break;
            };
            self.drivers.remove(last);
        }
    }
}

impl Driver {
    /// The step after `tick` at which they next set off, and the gate
    /// they come in through.
    fn next_after(&self, tick: u64) -> (u64, usize) {
        let (morning, evening) = (next_time(tick, self.morning), next_time(tick, self.evening));
        match morning <= evening {
            true => (morning, self.home),
            false => (evening, 1 - self.home),
        }
    }
}

impl Town {
    /// The crossings by through drivers that ended today.
    pub fn crossings(&self) -> &[Crossing] {
        &self.through.crossings
    }

    /// Whether a vehicle on the road is travelling between the gates.
    pub fn crossing_town(&self, vehicle: Entity) -> bool {
        self.through
            .drivers
            .iter()
            .any(|driver| driver.crossing.is_some_and(|trip| trip.vehicle == vehicle))
    }

    /// How many through drivers there are, on the road or not.
    pub fn through_drivers(&self) -> usize {
        self.through.drivers.len()
    }

    /// The crossings that have ended so far on the day of step `tick`,
    /// counted in the bands of the toll.
    pub fn crossings_today(&self, tick: u64) -> Crossings {
        self.crossings_on(day(tick))
    }

    /// The crossings that ended on day `on`, counted in the bands of the
    /// toll. A crossing counts on the day it ended.
    fn crossings_on(&self, on: u32) -> Crossings {
        let crossings = (self.through.crossings.iter())
            .filter(|crossing| day(crossing.at) == on)
            .map(|crossing| crossing.took / crossing.alone);
        Crossings::count(crossings)
    }

    /// The way that most through drivers who come in by gate `from`
    /// usually take to the other gate, as a line from gate to gate, on
    /// `graph` as it is now. Of ways as common, the one held by the driver
    /// who came first. `None` while nobody has crossed from that gate, or
    /// the roads no longer make any of their ways.
    ///
    /// Cheap enough to ask often: no search for a way. A way is still
    /// theirs if its first lane is on a road at this gate and its last on
    /// a road at the other, and each of its lanes still leads to the next.
    pub fn usual_way_through(&self, graph: &Graph, from: usize) -> Option<Vec<Vec2>> {
        let gate = self.gates.get(from)?;
        let other = self.gates.get(1usize.checked_sub(from)?)?;
        let mut held: Vec<(&Vec<EdgeId>, usize)> = Vec::new();
        let habits = self
            .through_minds()
            .filter_map(|mind| mind.habits.get(&from));
        for habit in habits {
            match held.iter_mut().find(|(way, _)| *way == habit) {
                Some((_, count)) => *count += 1,
                None => held.push((habit, 1)),
            }
        }
        // Most held first; a stable sort keeps the first come first.
        held.sort_by_key(|&(_, count)| Reverse(count));
        let laid = |edges: &Vec<EdgeId>| {
            let (&first, &last) = (edges.first()?, edges.last()?);
            let road = |edge: EdgeId| graph.edge_is_live(edge).then(|| graph.edge(edge).segment);
            let way_in = gate.door_on(graph, road(first)?)?;
            let way_out = other.door_on(graph, road(last)?)?;
            way_along(graph, way_in, way_out, edges)
        };
        (held.into_iter())
            .find_map(|(edges, _)| laid(edges))
            .map(|way| way.line(graph))
    }

    /// Whether through drivers may cross: both gates are open.
    pub(super) fn gates_open(&self) -> bool {
        self.gates.len() >= 2 && self.gates[..2].iter().all(|gate| gate.open)
    }

    /// A gate was opened or shut. Nobody waits at a gate that shut, and
    /// when the gates are open again the number of drivers is fitted to
    /// the town, and each sets off at their next time.
    pub(super) fn gates_changed(&mut self) {
        self.through.fitted_on = 0;
        for driver in &mut self.through.drivers {
            driver.next = None;
            driver.held = None;
        }
    }

    /// Sends off the through drivers whose time has come, while both
    /// gates are open. Fits their number to the town first on the first
    /// step of each day.
    pub(super) fn send_through(&mut self, world: &mut World) {
        if !self.gates_open() {
            return;
        }
        let tick = world.tick();
        if self.through.fitted_on != day(tick) {
            let people = self.census().people;
            self.through.fit(people);
            self.through.fitted_on = day(tick);
        }
        // The way through from each gate, worked out at most once a step.
        let mut ways: [Option<Option<(Door, Door)>>; 2] = [None, None];
        for index in 0..self.through.drivers.len() {
            let driver = &mut self.through.drivers[index];
            if driver.crossing.is_some() {
                continue;
            }
            let (at, from) = driver.next.unwrap_or_else(|| driver.next_after(tick));
            driver.next = Some((at, from));
            if at <= tick {
                let (gate, other) = (&self.gates[from], &self.gates[1 - from]);
                let way = *ways[from].get_or_insert_with(|| gate.way_through(world.graph(), other));
                self.cross(world, index, from, way);
            }
        }
    }

    /// Puts a through driver on the road from gate `from` to the other,
    /// between `doors`, the way through (see `Gate::way_through`). With no
    /// way they do not come until their next time; with no gap to pull in
    /// they look again shortly.
    fn cross(&mut self, world: &mut World, index: usize, from: usize, doors: Option<(Door, Door)>) {
        let tick = world.tick();
        let graph = world.graph();
        let driver = &mut self.through.drivers[index];
        let chosen = doors.and_then(|(way_in, way_out)| {
            (driver.mind).choose_through(graph, way_in, way_out, from, tick)
        });
        let Some((way, thinking)) = chosen else {
            driver.next = None;
            driver.held = None;
            return;
        };
        let since = driver.held.unwrap_or(tick);
        let waited = (tick - since) as f32 * DT;
        match world.spawn_through(way.clone(), waited) {
            Ok(vehicle) => {
                driver.mind.habits.insert(from, way.edges);
                driver.crossing = Some(OnTheWay {
                    vehicle,
                    from,
                    thinking,
                    waited,
                });
                driver.next = None;
                driver.held = None;
            }
            Err(_) => {
                driver.held = Some(since);
                driver.next = Some((tick + ticks(LOOK_AGAIN), from));
            }
        }
    }

    /// A vehicle has reached the end of its trip: if a through driver
    /// drove it, they take in what the crossing showed of the roads, and
    /// it is noted.
    pub(super) fn crossed(&mut self, graph: &Graph, tick: u64, arrival: &Arrival) {
        let drove = |driver: &&mut Driver| {
            (driver.crossing).is_some_and(|crossing| crossing.vehicle == arrival.vehicle)
        };
        let Some(driver) = self.through.drivers.iter_mut().find(drove) else {
            return;
        };
        let crossing = driver.crossing.take().expect("they are on the road");
        driver.mind.learn(graph, crossing.from, arrival, tick);
        self.through.crossings.push(Crossing {
            driver: driver.id,
            from: crossing.from,
            took: crossing.waited + arrival.travel_time,
            alone: crossing.thinking.empty_roads + crossing.thinking.junction_delay(),
            at: tick,
        });
    }

    /// Through drivers whose car went with its road are out of town: the
    /// crossing is not noted, and they set off again at their next time,
    /// as a resident whose car went is put where they were going.
    pub(super) fn through_cars_gone(&mut self, world: &World) {
        for driver in &mut self.through.drivers {
            let gone = |crossing: &OnTheWay| !world.entities().contains(crossing.vehicle);
            if driver.crossing.as_ref().is_some_and(gone) {
                driver.crossing = None;
            }
        }
    }

    /// Hands on what through drivers knew of lanes that were taken away:
    /// see `Mind::hand_on`.
    pub(super) fn through_hand_on(&mut self, in_place: &BTreeMap<EdgeId, Vec<EdgeId>>) {
        for driver in &mut self.through.drivers {
            driver.mind.hand_on(in_place);
        }
    }

    /// The minds of the through drivers.
    pub(super) fn through_minds(&self) -> impl Iterator<Item = &Mind<usize>> {
        self.through.drivers.iter().map(|driver| &driver.mind)
    }

    /// Day `ended` is over: counts its crossings in the bands of the toll,
    /// and fits the extra drivers to how they went. Each crossing is
    /// counted on the day it ended. A day with no crossings changes
    /// nothing.
    pub(super) fn through_day_ended(&mut self, ended: u32) -> Crossings {
        let crossings = self.crossings_on(ended);
        let through = &mut self.through;
        if crossings.all > 0 {
            let in_good_time = crossings.in_good_time as f32 / crossings.all as f32;
            if in_good_time >= MORE_AFTER {
                through.extra += 1;
            } else if in_good_time < FEWER_BELOW {
                through.extra = through.extra.saturating_sub(1);
            }
        }
        crossings
    }

    /// A new day has begun at step `tick`: the crossings of the days
    /// before are forgotten.
    pub(super) fn through_new_day(&mut self, tick: u64) {
        (self.through.crossings).retain(|crossing| day(crossing.at) == day(tick));
    }

    /// The crossing already says which cars leave through a gate.
    pub(crate) fn restore_gate_exits(&self, world: &World) {
        for driver in &self.through.drivers {
            if let Some(trip) = driver.crossing {
                world.mark_gate_exit(trip.vehicle);
            }
        }
    }

    /// Whether the through traffic read from a save is something the town
    /// can hold: each gate named is one of the two, each car on the road
    /// has one driver, no wait began and no crossing ended after now, and
    /// the times to set off are times of day. There are no more extra
    /// drivers than days have ended, as at most one comes a day. A car on
    /// the road is in
    /// `world`, unless a change to the roads took it away since the last
    /// step: the next step sees to that, as for residents.
    pub(crate) fn through_makes_sense(&self, world: &World) -> bool {
        let tick = world.tick();
        let gate = |gate: usize| gate < 2;
        let time = |time: f32| (0.0..DAY).contains(&time);
        let caught_up = world.road_changes() == self.road_changes;
        let mut cars: Vec<Entity> = self.driving.keys().copied().collect();
        let drivers = self.through.drivers.iter().all(|driver| {
            let crossing = driver.crossing.is_none_or(|crossing| {
                cars.push(crossing.vehicle);
                gate(crossing.from) && (!caught_up || world.entities().contains(crossing.vehicle))
            });
            crossing
                && gate(driver.home)
                && time(driver.morning)
                && time(driver.evening)
                && driver.next.is_none_or(|(_, from)| gate(from))
                && driver.held.is_none_or(|since| since <= tick)
        });
        let count = cars.len();
        cars.sort();
        cars.dedup();
        let crossings = (self.through.crossings.iter()).all(|c| gate(c.from) && c.at <= tick);
        let extra = self.through.extra < day(tick);
        drivers && crossings && extra && cars.len() == count
    }
}

crate::save::saved!(Through {
    drivers,
    crossings,
    rng,
    fitted_on,
    ever,
    extra
});
crate::save::saved!(Driver {
    id,
    home,
    morning,
    evening,
    mind,
    crossing,
    next,
    held
});
crate::save::saved!(OnTheWay {
    vehicle,
    from,
    thinking,
    waited
});
crate::save::saved!(Crossing {
    driver,
    from,
    took,
    alone,
    at
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::Day;
    use crate::curve::Bezier;
    use crate::editor::demolish;
    use crate::graph::Edit;
    use crate::save::tests::runs_on_the_same;
    use crate::save::{Saved, load, save};
    use crate::town::gate::tests::{grown_hamlet, hamlet, widen};
    use crate::vehicle::{Leg, Motion, Route};

    /// Opens both gates of a town.
    fn open(town: &mut Town) {
        assert!(town.set_gate_open(0, true) && town.set_gate_open(1, true));
    }

    /// Steps a town for `seconds`, and gives the crossings that ended.
    fn run(world: &mut World, town: &mut Town, seconds: f32) -> Vec<Crossing> {
        let mut ended = Vec::new();
        for _ in 0..ticks(seconds) {
            town.step(world);
            let now = |crossing: &&Crossing| crossing.at == world.tick();
            ended.extend(town.crossings().iter().filter(now));
        }
        ended
    }

    /// Steps a town until it is `time_of_day` on day `day_wanted`, and
    /// gives the crossings that ended.
    fn run_until(world: &mut World, town: &mut Town, day_wanted: u32, time: f32) -> Vec<Crossing> {
        let mut ended = Vec::new();
        while day(world.tick()) < day_wanted || clock(world.tick()) < time {
            ended.extend(run(world, town, DT));
        }
        ended
    }

    /// Steps a town until a through driver is on the road.
    fn until_one_crosses(world: &mut World, town: &mut Town) {
        while !town.through.drivers.iter().any(|d| d.crossing.is_some()) {
            town.step(world);
        }
    }

    /// The time of day at which a crossing first tried to set off.
    fn set_off(crossing: &Crossing) -> f32 {
        clock(crossing.at - ticks(crossing.took))
    }

    /// A town with nobody in it on a street 400 m long from west to east,
    /// with a gate 30 m from each end and a way round from 100 m to
    /// 300 m. Gives the lane east along the street between those, which
    /// is quicker than the way round.
    fn bypass() -> (World, Town, EdgeId) {
        let mut graph = Graph::new();
        let at = |graph: &mut Graph, x: f32, y: f32| graph.add_node(x, y);
        let (a, b, c, d) = (
            at(&mut graph, 0.0, 0.0),
            at(&mut graph, 100.0, 0.0),
            at(&mut graph, 300.0, 0.0),
            at(&mut graph, 400.0, 0.0),
        );
        let round = at(&mut graph, 200.0, 120.0);
        graph.add_road(a, b, 10.0);
        let (east, _) = graph.add_road(b, c, 10.0);
        graph.add_road(c, d, 10.0);
        graph.add_road(b, round, 10.0);
        graph.add_road(round, c, 10.0);
        let world = World::new(graph);
        let mut town = Town::new();
        for x in [30.0, 370.0] {
            assert!(town.put_gate(world.graph(), Vec2::new(x, 0.0)));
        }
        (world, town, east)
    }

    /// A town with nobody in it on a street from 60 m to 400 m east, and
    /// a gate at each end. At the west end the street parts in two one-way
    /// roads, one into town from the south-west and one out of it to the
    /// north-west, and the gate stands across the way in, 4 m from the
    /// way out. Gives the roads in and out.
    fn one_way_pair() -> (World, Town, SegmentId, SegmentId) {
        let mut graph = Graph::new();
        let (start, join, end) = (
            graph.add_node(0.0, -6.0),
            graph.add_node(60.0, 0.0),
            graph.add_node(0.0, 6.0),
        );
        let east = graph.add_node(400.0, 0.0);
        let straight = |from: Vec2, to: Vec2| Bezier::straight(from, to);
        let (from, to) = (Vec2::new(0.0, -6.0), Vec2::new(60.0, 0.0));
        let way_in = graph.add_segment(start, join, straight(from, to), 10.0, false);
        let (from, to) = (Vec2::new(60.0, 0.0), Vec2::new(0.0, 6.0));
        let way_out = graph.add_segment(join, end, straight(from, to), 10.0, false);
        graph.add_road(join, east, 10.0);
        let world = World::new(graph);
        let mut town = Town::new();
        for point in [Vec2::new(20.0, -4.0), Vec2::new(370.0, 0.0)] {
            assert!(town.put_gate(world.graph(), point));
        }
        assert_eq!(town.gates()[0].door(world.graph()).unwrap().segment, way_in);
        (world, town, way_in, way_out)
    }

    fn gated_road(graph: Graph, start: Vec2, stop: Vec2) -> (World, Town) {
        let mut town = Town::new();
        assert!(town.put_gate(&graph, start));
        assert!(town.put_gate(&graph, stop));
        open(&mut town);
        town.through.fit(0);
        (World::new(graph), town)
    }

    fn set_off_now(world: &mut World, town: &mut Town) -> Option<Entity> {
        town.through.drivers[0].next = Some((world.tick(), 0));
        town.send_through(world);
        town.through.drivers[0].crossing.map(|trip| trip.vehicle)
    }

    fn straight_road() -> (World, Town) {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0., 0.), graph.add_node(400., 0.));
        graph.add_road(a, b, 20.);
        gated_road(graph, Vec2::new(50., 0.), Vec2::new(310., 0.))
    }

    #[test]
    fn a_car_enters_at_road_speed_and_leaves_at_the_gate_without_parking() {
        let (mut world, mut town) = straight_road();
        let car = set_off_now(&mut world, &mut town).unwrap();
        let start = *world.entities().get::<&Motion>(car).unwrap();
        assert!((start.pos - 50.).abs() < 0.01);
        assert_eq!(start.speed, 20.);
        town.set_gate_open(0, false);
        // The second gate is 260 m away, or 13 s at the limit.
        run(&mut world, &mut town, 13. - DT);
        let last = *world.entities().get::<&Motion>(car).unwrap();
        assert!((last.pos - 308.).abs() < 0.01);
        assert_eq!(last.speed, 20.);
        town.step(&mut world);
        assert!(!world.entities().contains(car));
        assert_eq!(town.crossings().len(), 1);
        // No time to pull out or park in the toll's comparison either.
        assert!(
            (town.crossings()[0].alone - 13.).abs() < 0.01,
            "{:?}",
            town.crossings()
        );
    }

    #[test]
    fn a_gate_exit_stays_at_speed_after_a_road_edit_and_a_save() {
        let (mut world, mut town) = straight_road();
        let car = set_off_now(&mut world, &mut town).unwrap();
        town.set_gate_open(0, false);
        widen(&mut world, &mut town, Vec2::new(300., 0.));
        let (mut world, mut town) = load(&save(&world, &town)).unwrap();
        let mut last = *world.entities().get::<&Motion>(car).unwrap();
        for _ in 0..300 {
            town.step(&mut world);
            let Ok(motion) = world.entities().get::<&Motion>(car) else {
                break;
            };
            last = *motion;
        }
        assert_eq!(town.crossings().len(), 1);
        assert!((308.5..310.).contains(&last.pos), "{last:?}");
        assert!(last.speed > 13., "{last:?}");
    }

    #[test]
    fn a_gate_needs_room_and_a_car_enters_slowly_behind_a_queue() {
        let (mut world, mut town) = straight_road();
        let ahead = world
            .spawn_way(
                Way {
                    edges: vec![EdgeId(0)],
                    start: 56.,
                    stop: 350.,
                },
                0.,
            )
            .unwrap();
        assert!(set_off_now(&mut world, &mut town).is_none());
        world.entities().get::<&mut Motion>(ahead).unwrap().pos = 60.;
        let car = set_off_now(&mut world, &mut town).unwrap();
        let speed = world.entities().get::<&Motion>(car).unwrap().speed;
        assert!(speed > 0. && speed < 4., "{speed}");
        world.step();
        assert!(world.hardest_braking() < 2.1, "{}", world.hardest_braking());
    }

    #[test]
    fn a_gate_on_a_bend_observes_its_speed() {
        let mut graph = Graph::new();
        let (a, b) = (graph.add_node(0., 0.), graph.add_node(40., 40.));
        let curve = Bezier::around(Vec2::ZERO, Vec2::new(40., 0.), Vec2::new(40., 40.));
        let road = graph.add_segment(a, b, curve, 25., false);
        let centre = &graph.segment(road).centre;
        let (start, stop) = (centre.point_at(20.), centre.point_at(50.));
        let (mut world, mut town) = gated_road(graph, start, stop);
        let car = set_off_now(&mut world, &mut town).unwrap();
        let speed = world.entities().get::<&Motion>(car).unwrap().speed;
        assert!((10.0..12.0).contains(&speed), "{speed}");
    }

    #[test]
    fn a_gate_before_a_slower_road_leaves_room_to_slow_or_stop() {
        let mut graph = Graph::new();
        let (a, b, c) = (
            graph.add_node(0., 0.),
            graph.add_node(100., 0.),
            graph.add_node(300., 0.),
        );
        let first = graph.add_edge(a, b, 25.);
        graph.add_edge(b, c, 8.);
        let road = graph.edge(first).segment;
        let (mut world, mut town) = gated_road(graph, Vec2::new(90., 0.), Vec2::new(250., 0.));
        let car = set_off_now(&mut world, &mut town).unwrap();
        let speed = world.entities().get::<&Motion>(car).unwrap().speed;
        assert!((8.0..10.0).contains(&speed), "{speed}");
        world.clear_traffic();
        town.through_cars_gone(&world);
        world
            .controls_mut()
            .set_sign(b, road, Some(crate::controls::Sign::Stop));
        let car = set_off_now(&mut world, &mut town).unwrap();
        let speed = world.entities().get::<&Motion>(car).unwrap().speed;
        assert!(speed > 0. && speed < 6.5, "{speed}");
        for _ in 0..60 {
            world.step();
            assert!(world.hardest_braking() <= 6.);
            if world.entities().get::<&Motion>(car).unwrap().speed < 0.5 {
                assert_eq!(world.entities().get::<&Route>(car).unwrap().edge(), first);
                return;
            }
        }
        panic!("drove past the stop sign");
    }

    #[test]
    fn through_drivers_cross_from_gate_to_gate_in_the_morning_and_back_in_the_evening() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        run_until(&mut world, &mut town, 2, 0.0);
        let drivers: Vec<(u32, usize)> = (town.through.drivers.iter())
            .map(|driver| (driver.id, driver.home))
            .collect();
        let people = town.summary(&world).people;
        assert_eq!(drivers.len() as u32, through_drivers_for(people));
        assert!(drivers.len() >= 3);

        // A crossing takes hours by the clock: those that set off today.
        let crossed = run(&mut world, &mut town, 1.5 * DAY);
        let today = |c: &&Crossing| day(c.at - ticks(c.took)) == 2;
        for &(id, home) in &drivers {
            let theirs: Vec<&Crossing> = (crossed.iter().filter(today))
                .filter(|c| c.driver == id)
                .collect();
            assert_eq!(theirs.len(), 2, "driver {id}: {theirs:?}");
            // In through the gate they live beyond in the morning rush,
            // and back in through the other in the evening rush.
            let (morning, evening) = (theirs[0], theirs[1]);
            assert_eq!((morning.from, evening.from), (home, 1 - home));
            let within = |(from, to): (f32, f32), time: f32| (from - DT..to + DT).contains(&time);
            assert!(within(MORNING, set_off(morning)), "{morning:?}");
            assert!(within(EVENING, set_off(evening)), "{evening:?}");
            for crossing in [morning, evening] {
                assert!(crossing.took >= crossing.alone * 0.9, "{crossing:?}");
            }
        }
        // Each of them knows the roads from driving them.
        for &(id, _) in &drivers {
            let driver = town.through.drivers.iter().find(|d| d.id == id);
            assert!(!driver.unwrap().mind.delays.is_empty(), "driver {id}");
        }
    }

    #[test]
    fn the_usual_way_through_runs_from_gate_to_gate_once_drivers_have_crossed() {
        let (mut world, mut town) = hamlet();
        assert_eq!(town.usual_way_through(world.graph(), 0), None);
        assert_eq!(town.usual_way_through(world.graph(), 2), None);
        open(&mut town);
        let crossed = run_until(&mut world, &mut town, 1, 12.0 * HOUR);
        for from in [0, 1] {
            assert!(crossed.iter().any(|crossing| crossing.from == from));
            let way = town.usual_way_through(world.graph(), from).expect("a way");
            let (start, end) = (way[0], *way.last().unwrap());
            let gates = town.gates();
            assert!(
                start.distance(gates[from].pos) < 10.0,
                "{start} from {from}"
            );
            assert!(
                end.distance(gates[1 - from].pos) < 10.0,
                "{end} from {from}"
            );
        }
        // Today's crossings are those counted for the toll at midnight.
        let today = town.crossings_today(world.tick());
        assert_eq!(today.all as usize, crossed.len());
        assert_eq!(today, town.through_day_ended(day(world.tick())));
    }

    /// Whether a line from gate to gate goes the way round of `bypass`.
    fn goes_round(line: &[Vec2]) -> bool {
        line.iter().any(|point| point.y > 50.0)
    }

    #[test]
    fn the_usual_way_through_is_the_one_most_drivers_keep_to_and_follows_the_roads() {
        let (mut world, mut town, east) = bypass();
        open(&mut town);
        run_until(&mut world, &mut town, 1, 12.0 * HOUR);
        let graph = world.graph();
        let straight = (town.through.drivers.iter())
            .find_map(|driver| driver.mind.habits.get(&0).cloned())
            .expect("someone came in from the west");
        assert!(straight.contains(&east));
        let (way_in, way_out) = town.gates()[0]
            .way_through(graph, &town.gates()[1])
            .unwrap();
        let cost = |edge| match edge == east {
            true => 1e6,
            false => graph.free_flow_time(edge),
        };
        let round = way_between(graph, way_in, way_out, cost).unwrap().0.edges;
        assert!(!round.contains(&east));

        // Two go round and one straight: round. One each: the first
        // driver's way.
        let hold = |town: &mut Town, ways: &[&Vec<EdgeId>]| {
            for (index, driver) in town.through.drivers.iter_mut().enumerate() {
                match ways.get(index) {
                    Some(&way) => driver.mind.habits.insert(0, way.clone()),
                    None => driver.mind.habits.remove(&0),
                };
            }
        };
        assert!(town.through.drivers.len() >= 3);
        hold(&mut town, &[&straight, &round, &round]);
        assert!(goes_round(&town.usual_way_through(graph, 0).unwrap()));
        hold(&mut town, &[&straight, &round]);
        assert!(!goes_round(&town.usual_way_through(graph, 0).unwrap()));
        hold(&mut town, &[&round, &straight]);
        assert!(goes_round(&town.usual_way_through(graph, 0).unwrap()));
        hold(&mut town, &[]);
        assert_eq!(town.usual_way_through(graph, 0), None);
        assert_eq!(town.usual_way_through(graph, 2), None);

        // The street taken away, nobody's way is there; built again, it is.
        hold(&mut town, &[&straight]);
        let road = world.graph().edge(east).segment;
        world.edit(|graph| (demolish(graph, road), ()));
        assert_eq!(town.usual_way_through(world.graph(), 0), None);
        assert!(world.undo());
        let way = town
            .usual_way_through(world.graph(), 0)
            .expect("the street is back");
        assert!(!goes_round(&way));
    }

    #[test]
    fn a_through_driver_learns_a_way_round_a_jam_as_a_resident_does() {
        let (mut world, mut town, east) = bypass();
        open(&mut town);
        run_until(&mut world, &mut town, 1, 12.0 * HOUR);
        let from_the_west: Vec<usize> = (0..town.through.drivers.len())
            .filter(|&index| town.through.drivers[index].home == 0)
            .collect();
        assert!(!from_the_west.is_empty());
        // Straight along the street: the way round is longer.
        for &index in &from_the_west {
            assert!(town.through.drivers[index].mind.habits[&0].contains(&east));
        }

        // Each of them is held up on it for a minute, a few times over, as
        // in a jam that lasts some days: what they knew counts too.
        let graph = world.graph();
        let jam = Arrival {
            vehicle: Entity::DANGLING,
            travel_time: 80.0,
            legs: vec![Leg {
                edge: east,
                seconds: graph.free_flow_time(east) + 60.0,
                share: 1.0,
            }],
        };
        for &index in &from_the_west {
            let driver = &mut town.through.drivers[index];
            for _ in 0..4 {
                driver.mind.learn(graph, 0, &jam, world.tick());
            }
        }

        // The next morning they go round.
        let crossed = run_until(&mut world, &mut town, 2, 16.0 * HOUR);
        for &index in &from_the_west {
            let driver = &town.through.drivers[index];
            let went = |c: &&Crossing| c.driver == driver.id && c.from == 0;
            assert!(crossed.iter().any(|c| went(&c)));
            assert!(!driver.mind.habits[&0].contains(&east));
        }
    }

    #[test]
    fn a_wider_road_on_the_way_cuts_the_crossing_time() {
        let mean = |crossed: &[Crossing]| {
            assert!(!crossed.is_empty());
            crossed.iter().map(|c| c.took).sum::<f32>() / crossed.len() as f32
        };
        let (mut world, mut town) = hamlet();
        open(&mut town);
        run_until(&mut world, &mut town, 2, 0.0);
        let before = mean(&run(&mut world, &mut town, DAY));

        // The main street, from gate to gate, two lanes each way and
        // faster.
        let main: Vec<Vec2> = (world.graph().live_segments().take(3))
            .map(|road| world.graph().segment(road).centre.point_at(20.0))
            .collect();
        for point in main {
            widen(&mut world, &mut town, point);
        }
        run(&mut world, &mut town, DAY);
        let after = mean(&run(&mut world, &mut town, DAY));
        assert!(after < 0.9 * before, "{before} s before, {after} s after");
    }

    #[test]
    fn through_drivers_are_not_people_of_the_town_and_change_none_of_its_figures() {
        let (mut world, mut town, _) = bypass();
        let (mut shut_world, mut shut, _) = bypass();
        open(&mut town);
        world.budget_mut().set_free(false);
        shut_world.budget_mut().set_free(false);
        let (mut crossed, mut tolls) = (0, 0);
        for _ in 0..ticks(2.0 * DAY) {
            crossed += run(&mut world, &mut town, DT).len();
            shut.step(&mut shut_world);
            let summary = town.summary(&world);
            assert_eq!(summary, shut.summary(&shut_world));
            if day(world.tick()) != day(world.tick() - 1) {
                tolls += world.budget().last_day().unwrap().toll;
            }
        }
        assert!(crossed >= 2 * 2 * 3, "{crossed} crossings");
        let summary = town.summary(&world);
        assert_eq!((summary.people, summary.workers), (0, 0));
        assert!(town.letters.is_empty() && town.thanks.is_empty());
        // The budget is the same, but for the toll on top.
        let (paid, unpaid) = (world.budget(), shut_world.budget());
        assert!(tolls > 0);
        assert_eq!(paid.metres(), unpaid.metres() + tolls as i32);
        let day = paid.last_day().unwrap();
        let without_toll = Day {
            earned: day.earned - day.toll,
            crossings: Crossings::default(),
            toll: 0,
            ..day
        };
        assert_eq!(Some(without_toll), unpaid.last_day());

        // In a town with people, the census leaves them out as well.
        let (mut world, mut town) = grown_hamlet();
        open(&mut town);
        run(&mut world, &mut town, 1.5 * DAY);
        assert!(town.through_drivers() > 0);
        let census = town.census();
        let people = town.entities.query::<&Person>().iter().count() as u32;
        assert_eq!(census.people, people);
        assert_eq!(
            town.driving.len() + on_the_road(&town),
            world.vehicle_count()
        );
    }

    /// How many through drivers are on the road.
    fn on_the_road(town: &Town) -> usize {
        (town.through.drivers.iter())
            .filter(|driver| driver.crossing.is_some())
            .count()
    }

    #[test]
    fn a_gate_shut_while_through_drivers_are_in_town_lets_them_finish_and_sends_nobody_new() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        until_one_crosses(&mut world, &mut town);
        let on_the_way = on_the_road(&town);
        assert!(town.set_gate_open(0, false));

        let crossed = run(&mut world, &mut town, 1.5 * DAY);
        assert_eq!(crossed.len(), on_the_way);
        assert_eq!(on_the_road(&town), 0);
        assert_eq!(town.driving.len(), world.vehicle_count());
        // Nobody waits at the gate either.
        assert!(town.through.drivers.iter().all(|d| d.held.is_none()));

        // Open again, they come.
        assert!(town.set_gate_open(0, true));
        assert!(!run(&mut world, &mut town, DAY).is_empty());
    }

    #[test]
    fn of_a_pair_of_one_way_roads_at_a_gate_drivers_come_in_by_one_and_leave_by_the_other() {
        let (mut world, mut town, way_in, way_out) = one_way_pair();
        let graph = world.graph();
        let (west, east) = (town.gates()[0], town.gates()[1]);
        // At the other end both are the door of the street.
        let door = east.door(graph).unwrap();
        let road = |(a, b): (Door, Door)| (a.segment, b.segment);
        let west_east = west.way_through(graph, &east).map(road);
        let east_west = east.way_through(graph, &west).map(road);
        assert_eq!(west_east, Some((way_in, door.segment)));
        assert_eq!(east_west, Some((door.segment, way_out)));

        open(&mut town);
        let crossed = run(&mut world, &mut town, 2.0 * DAY);
        assert!(crossed.iter().any(|c| c.from == 0) && crossed.iter().any(|c| c.from == 1));
        let graph = world.graph();
        let road = |lane: &EdgeId| graph.edge(*lane).segment;
        let mut checked = 0;
        for driver in &town.through.drivers {
            let habits = &driver.mind.habits;
            // A driver who came after a day in good time may not have
            // crossed both ways yet.
            let (Some(from_west), Some(from_east)) = (habits.get(&0), habits.get(&1)) else {
                continue;
            };
            assert_eq!(road(&from_west[0]), way_in);
            assert_eq!(road(from_east.last().unwrap()), way_out);
            checked += 1;
        }
        assert!(checked >= 3);
    }

    #[test]
    fn a_gate_whose_road_goes_while_drivers_are_on_it_sends_nobody_until_it_is_built_again() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        // Until someone is on the road of the west gate.
        let road = town.gates()[0].door(world.graph()).unwrap().segment;
        let lanes: Vec<EdgeId> = world.graph().segment(road).edges().collect();
        let on_it = |world: &World, driver: &Driver| {
            driver.crossing.is_some_and(|crossing| {
                let route = world
                    .entities()
                    .get::<&crate::vehicle::Route>(crossing.vehicle);
                route.is_ok_and(|route| lanes.contains(&route.edge()))
            })
        };
        while !town
            .through
            .drivers
            .iter()
            .any(|driver| on_it(&world, driver))
        {
            town.step(&mut world);
        }
        let was_on_it: Vec<u32> = (town.through.drivers.iter())
            .filter(|driver| on_it(&world, driver))
            .map(|driver| driver.id)
            .collect();
        let still_on_the_way: Vec<u32> = (town.through.drivers.iter())
            .filter(|driver| driver.crossing.is_some() && !was_on_it.contains(&driver.id))
            .map(|driver| driver.id)
            .collect();
        world.edit(|graph| (demolish(graph, road), ()));
        town.step(&mut world);
        // Those on it are out of town, with no crossing noted.
        for driver in &town.through.drivers {
            assert_eq!(
                driver.crossing.is_some(),
                still_on_the_way.contains(&driver.id)
            );
        }

        // Only those still on the way finish a crossing. Nobody sets off,
        // and nobody is held at a gate or on the road.
        let crossed = run(&mut world, &mut town, DAY);
        assert!(crossed.iter().all(|c| still_on_the_way.contains(&c.driver)));
        assert_eq!(on_the_road(&town), 0);
        assert!(town.through.drivers.iter().all(|d| d.held.is_none()));
        assert_eq!(town.driving.len(), world.vehicle_count());

        // Built again, they cross again.
        assert!(world.undo());
        assert!(!run(&mut world, &mut town, DAY).is_empty());
    }

    #[test]
    fn through_drivers_keep_their_habits_when_a_road_on_their_way_is_upgraded_or_split() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        run_until(&mut world, &mut town, 2, 0.0);
        let ways = |world: &World, town: &Town| -> Vec<bool> {
            let graph = world.graph();
            let (west, east) = (town.gates()[0], town.gates()[1]);
            let ways = [
                west.way_through(graph, &east),
                east.way_through(graph, &west),
            ];
            // A driver who came today has no habits yet.
            (town.through.drivers.iter())
                .flat_map(|driver| {
                    (0..2).filter_map(move |from| {
                        let habit = driver.mind.habits.get(&from)?;
                        let (way_in, way_out) = ways[from].unwrap();
                        Some(way_along(graph, way_in, way_out, habit).is_some())
                    })
                })
                .collect()
        };
        // Each driver crossed both ways yesterday, and has a habit for
        // each way that follows the roads.
        let before = ways(&world, &town);
        assert_eq!(before.len(), 2 * town.through_drivers());
        assert!(before.len() >= 6 && before.iter().all(|&kept| kept));

        // The middle of the main street made wider.
        let middle = world.graph().live_segments().nth(1).unwrap();
        let point = world.graph().segment(middle).centre.point_at(30.0);
        let knew: Vec<EdgeId> = world.graph().segment(middle).edges().collect();
        widen(&mut world, &mut town, point);
        town.step(&mut world);
        assert_eq!(ways(&world, &town), before);
        let graph = world.graph();
        for driver in &town.through.drivers {
            for lane in knew
                .iter()
                .filter(|lane| driver.mind.delays.contains_key(lane))
            {
                let handed_on = graph.lanes_in_place_of(*lane);
                assert!(!handed_on.is_empty());
                assert!(
                    handed_on
                        .iter()
                        .all(|new| driver.mind.delays.contains_key(new))
                );
            }
        }

        // A road built across the main street splits it.
        let centre = &world.graph().segment(SegmentId(0)).centre;
        let cut = centre.point_at(centre.length() / 2.0);
        let piece = Bezier::straight(cut + Vec2::new(0.0, -40.0), cut + Vec2::new(0.0, 40.0));
        let built = world.edit(|graph| {
            let lanes = crate::graph::Lanes::default();
            let edit = crate::editor::build_layout(graph, &[piece], 8.0, lanes);
            (edit.clone(), edit)
        });
        assert!(!built.removed_segments.is_empty());
        town.step(&mut world);
        assert_eq!(ways(&world, &town), before);
    }

    #[test]
    fn a_town_saved_with_through_drivers_on_the_road_runs_on_the_same() {
        let (mut world, mut town) = grown_hamlet();
        open(&mut town);
        run_until(&mut world, &mut town, 2, 7.5 * HOUR);
        until_one_crosses(&mut world, &mut town);
        assert!(!town.through.drivers[0].mind.delays.is_empty());
        let (_, loaded) = runs_on_the_same((world, town), 0.5 * DAY);
        assert!(loaded.through_drivers() > 0);
    }

    #[test]
    fn through_traffic_that_a_town_can_never_hold_gives_an_error() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        until_one_crosses(&mut world, &mut town);
        let loads = |change: &dyn Fn(&mut Town)| {
            let mut town = load(&save(&world, &town)).unwrap().1;
            change(&mut town);
            load(&save(&world, &town)).is_ok()
        };
        let on_the_road = |town: &mut Town| -> usize {
            (town.through.drivers.iter())
                .position(|driver| driver.crossing.is_some())
                .unwrap()
        };
        assert!(loads(&|_| {}));
        assert!(!loads(&|town| town.through.drivers[0].home = 2));
        assert!(!loads(&|town| town.through.drivers[0].morning = f32::NAN));
        assert!(!loads(&|town| town.through.drivers[0].evening = DAY));
        assert!(!loads(&|town| town.through.drivers[0].next = Some((0, 5))));
        assert!(!loads(&|town| town.through.drivers[0].held = Some(u64::MAX)));
        // More extra drivers than days have ended: the first day is on.
        assert_eq!(day(world.tick()), 1);
        assert!(!loads(&|town| town.through.extra = 1));
        assert!(!loads(&|town| town.through.extra = u32::MAX));
        // A crossing that ends after now.
        let crossing = |at| Crossing {
            driver: 0,
            from: 0,
            took: 10.0,
            alone: 10.0,
            at,
        };
        let tick = world.tick();
        assert!(loads(&|town| town.through.crossings.push(crossing(tick))));
        assert!(!loads(&|town| town
            .through
            .crossings
            .push(crossing(tick + 1))));
        assert!(!loads(&|town| town
            .through
            .crossings
            .push(crossing(u64::MAX))));
        assert!(!loads(&|town| {
            let index = on_the_road(town);
            town.through.drivers[index].crossing.as_mut().unwrap().from = 2;
        }));
        assert!(!loads(&|town| {
            let index = on_the_road(town);
            town.through.drivers[index]
                .crossing
                .as_mut()
                .unwrap()
                .vehicle = Entity::DANGLING;
        }));
        // One car with two drivers.
        assert!(!loads(&|town| {
            let index = on_the_road(town);
            let crossing = town.through.drivers[index].crossing;
            let other = (index + 1) % town.through.drivers.len();
            town.through.drivers[other].crossing = crossing;
        }));
        assert!(!loads(&|town| {
            let index = on_the_road(town);
            let vehicle = town.through.drivers[index].crossing.unwrap().vehicle;
            let someone = town.entities.iter().next().unwrap().entity();
            town.driving.insert(vehicle, someone);
        }));
    }

    /// Damage to the through traffic that the checksum does not catch
    /// gives an error, or a game that steps on past midnight.
    #[test]
    fn damaged_through_traffic_gives_an_error_or_a_game_and_no_panic() {
        let (mut world, mut town, _) = bypass();
        open(&mut town);
        run_until(&mut world, &mut town, 1, 20.0 * HOUR);
        assert!(!town.through.crossings.is_empty());
        assert!(on_the_road(&town) > 0);
        let bytes = save(&world, &town);
        // The through traffic comes just before the gates and the letters,
        // which come last.
        let (mut through, mut rest) = (Vec::new(), Vec::new());
        town.through.write(&mut through);
        town.gates.write(&mut rest);
        town.letters.write(&mut rest);
        town.thanks.write(&mut rest);
        town.no_letter_before.write(&mut rest);
        assert!(bytes.ends_with(&[through.clone(), rest.clone()].concat()));

        let first = bytes.len() - rest.len() - through.len();
        let (mut errors, mut games) = (0, 0);
        for at in first..first + through.len() {
            for flip in [0x01, 0x40, 0x80, 0xff] {
                let damaged = crate::save::tests::damaged(&bytes, at, flip);
                let Ok((mut world, mut town)) = load(&damaged) else {
                    errors += 1;
                    continue;
                };
                games += 1;
                while day(world.tick()) == 1 {
                    town.step(&mut world);
                }
                town.step(&mut world);
            }
        }
        assert!(errors > 0 && games > 0, "{errors} errors, {games} games");
    }

    #[test]
    fn a_game_saved_just_after_a_road_edit_took_a_through_car_away_runs_on_the_same() {
        let (mut world, mut town) = hamlet();
        open(&mut town);
        until_one_crosses(&mut world, &mut town);
        let road = {
            let driver = town.through.drivers.iter().find(|d| d.crossing.is_some());
            let vehicle = driver.unwrap().crossing.unwrap().vehicle;
            let route = world
                .entities()
                .get::<&crate::vehicle::Route>(vehicle)
                .unwrap();
            world.graph().edge(route.edge()).segment
        };
        world.edit(|graph| (demolish(graph, road), ()));
        runs_on_the_same((world, town), 0.5 * DAY);
    }

    /// Two streets with no way between them, each through a gate.
    fn two_towns() -> (World, Town) {
        let mut graph = Graph::new();
        for y in [0.0, 200.0] {
            let (west, east) = (graph.add_node(0.0, y), graph.add_node(300.0, y));
            graph.add_road(west, east, 10.0);
        }
        let world = World::new(graph);
        let mut town = Town::new();
        for point in [Vec2::new(150.0, 0.0), Vec2::new(150.0, 200.0)] {
            assert!(town.put_gate(world.graph(), point));
        }
        (world, town)
    }

    #[test]
    fn gates_with_no_way_between_them_send_nobody_and_nobody_is_stuck() {
        let (mut world, mut town) = two_towns();
        open(&mut town);
        let crossed = run(&mut world, &mut town, 1.5 * DAY);
        assert!(crossed.is_empty());
        assert_eq!(town.through_drivers(), 3);
        assert_eq!(world.vehicle_count(), 0);
        let waiting = |driver: &Driver| driver.crossing.is_some() || driver.held.is_some();
        assert!(!town.through.drivers.iter().any(waiting));
    }

    /// Gates at each end of a street of two roads, in reach of both, where
    /// each nearer road leads only to the farther road at the other gate:
    /// the nearer road at the west gate runs 1 m from it and ends 7 m from
    /// the east gate, and the other the other way round.
    fn crossed_roads() -> (World, Town, [SegmentId; 4]) {
        let mut graph = Graph::new();
        let road = |graph: &mut Graph, points: [Vec2; 4]| -> [SegmentId; 3] {
            let nodes = points.map(|point| graph.add_node(point.x, point.y));
            [0, 1, 2].map(|piece| {
                let (lane, _) = graph.add_road(nodes[piece], nodes[piece + 1], 10.0);
                graph.edge(lane).segment
            })
        };
        let north = road(
            &mut graph,
            [(-40.0, 1.0), (40.0, 1.0), (260.0, 7.0), (340.0, 7.0)].map(Vec2::from),
        );
        let south = road(
            &mut graph,
            [(-40.0, -7.0), (40.0, -7.0), (260.0, -1.0), (340.0, -1.0)].map(Vec2::from),
        );
        let world = World::new(graph);
        let mut town = Town::new();
        for point in [Vec2::new(0.0, 0.0), Vec2::new(300.0, 0.0)] {
            assert!(town.put_gate(world.graph(), point));
        }
        (world, town, [north[0], south[0], south[2], north[2]])
    }

    #[test]
    fn the_way_through_pairs_a_way_in_with_a_way_out_that_it_leads_to() {
        let (mut world, mut town, [west_near, west_far, east_near, east_far]) = crossed_roads();
        let graph = world.graph();
        let (west, east) = (town.gates()[0], town.gates()[1]);
        assert_eq!(west.door(graph).unwrap().segment, west_near);
        assert_eq!(east.door(graph).unwrap().segment, east_near);
        let road = |pair: Option<(Door, Door)>| pair.map(|(a, b)| (a.segment, b.segment));
        assert_eq!(
            road(west.way_through(graph, &east)),
            Some((west_near, east_far))
        );
        assert_eq!(
            road(east.way_through(graph, &west)),
            Some((east_near, west_far))
        );

        open(&mut town);
        let crossed = run(&mut world, &mut town, DAY);
        assert!(crossed.iter().any(|c| c.from == 0) && crossed.iter().any(|c| c.from == 1));
    }

    #[test]
    fn a_road_from_gate_to_gate_is_joined_to_the_town_while_the_gates_are_open() {
        // A street the long way round, and then a straight road across.
        let mut graph = Graph::new();
        let at = |graph: &mut Graph, x: f32, y: f32| graph.add_node(x, y);
        let (a, b) = (at(&mut graph, 0.0, 0.0), at(&mut graph, 100.0, 0.0));
        let (round, c) = (at(&mut graph, 200.0, 150.0), at(&mut graph, 300.0, 0.0));
        let d = at(&mut graph, 400.0, 0.0);
        for (from, to) in [(a, b), (b, round), (round, c), (c, d)] {
            graph.add_road(from, to, 10.0);
        }
        let mut world = World::new(graph);
        let mut town = Town::new();
        for x in [30.0, 370.0] {
            assert!(town.put_gate(world.graph(), Vec2::new(x, 0.0)));
        }
        let built = world.edit(|graph| {
            let (lane, _) = graph.add_road(b, c, 10.0);
            let edit = Edit {
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit.clone(), edit)
        });
        town.roads_built(world.graph(), &built, world.tick(), false);
        let new = |world: &World, town: &Town| town.new_roads(world.graph(), world.tick());
        assert!(!new(&world, &town)[0].joined);

        open(&mut town);
        assert!(new(&world, &town)[0].joined);
        run_until(&mut world, &mut town, 1, 14.0 * HOUR);
        let road = &new(&world, &town)[0];
        assert!(road.tried > 0 && road.uses > 0, "{road:?}");

        // One gate shut, it is not joined.
        assert!(town.set_gate_open(1, false));
        assert!(!new(&world, &town)[0].joined);
    }

    #[test]
    fn fewer_drivers_go_from_those_off_the_road_and_those_on_it_at_a_later_fit() {
        let mut through = Through::new();
        through.fit(8 * 6);
        assert_eq!(through.drivers.len(), 6);
        let on_the_road = OnTheWay {
            vehicle: Entity::DANGLING,
            from: 0,
            thinking: Thinking {
                choice: Choice::New,
                expected: 1.0,
                empty_roads: 1.0,
                known: 0,
                roads: 1,
            },
            waited: 0.0,
        };
        // Four on the road, and the fewest there are is three.
        for index in [1, 2, 4, 5] {
            through.drivers[index].crossing = Some(on_the_road);
        }
        let ids =
            |through: &Through| -> Vec<u32> { through.drivers.iter().map(|d| d.id).collect() };
        through.fit(0);
        assert_eq!(ids(&through), [1, 2, 4, 5]);
        // The newest gets off the road: they go at the next fit.
        through.drivers[3].crossing = None;
        through.fit(0);
        assert_eq!(ids(&through), [1, 2, 4]);
    }

    #[test]
    fn the_crossings_of_a_day_go_at_midnight_but_one_that_ends_on_its_first_step() {
        let (_, mut town, _) = bypass();
        let midnight = step_at(2, 0.0);
        assert_eq!(day(midnight), 2);
        assert_eq!(day(midnight - 1), 1);
        for at in [midnight - 100, midnight - 1, midnight] {
            town.through.crossings.push(Crossing {
                driver: 0,
                from: 0,
                took: 10.0,
                alone: 10.0,
                at,
            });
        }
        town.through_new_day(midnight);
        let left: Vec<u64> = town.crossings().iter().map(|c| c.at).collect();
        assert_eq!(left, [midnight]);
    }

    #[test]
    fn a_driver_still_on_the_road_at_their_evening_time_does_not_come_back_that_day() {
        let (mut world, mut town, _) = bypass();
        open(&mut town);
        town.step(&mut world);
        // The first driver sets off at 6:30 and would come back at 7:00,
        // while still on the way in.
        let driver = &mut town.through.drivers[0];
        (driver.morning, driver.evening, driver.next) = (6.5 * HOUR, 7.0 * HOUR, None);
        let (id, home) = (driver.id, driver.home);
        let crossed = run_until(&mut world, &mut town, 3, 0.0);
        let theirs: Vec<&Crossing> = crossed.iter().filter(|c| c.driver == id).collect();
        assert_eq!(theirs.len(), 2, "{theirs:?}");
        assert!(theirs.iter().all(|c| c.from == home));
        assert!(
            theirs
                .iter()
                .all(|c| (6.5 * HOUR - DT..6.5 * HOUR + DT).contains(&set_off(c)))
        );
    }

    /// Notes a crossing that ended at step `at` and took `times` as long
    /// as alone on the roads.
    fn crossed_at(town: &mut Town, at: u64, times: f32) {
        town.through.crossings.push(Crossing {
            driver: 0,
            from: 0,
            took: 10.0 * times,
            alone: 10.0,
            at,
        });
    }

    #[test]
    fn the_pool_grows_after_a_day_in_good_time_and_shrinks_after_a_slow_one() {
        let (_, mut town, _) = bypass();
        let base = through_drivers_for(0);
        let mut pool_after = |good: usize, slow: usize| -> usize {
            let at = step_at(1, 12.0 * HOUR);
            for _ in 0..good {
                crossed_at(&mut town, at, 1.2);
            }
            for _ in 0..slow {
                crossed_at(&mut town, at, 3.0);
            }
            // A crossing of another day does not count.
            crossed_at(&mut town, step_at(2, 0.0), 3.0);
            let crossings = town.through_day_ended(1);
            assert_eq!(crossings.all as usize, good + slow);
            town.through.crossings.clear();
            town.through.fit(0);
            town.through_drivers()
        };
        let base = base as usize;
        // 9 in 10 in good time, then 8 in 10: one more each.
        assert_eq!(pool_after(9, 1), base + 1);
        assert_eq!(pool_after(8, 2), base + 2);
        // Between: it stays. With no crossings: it stays.
        assert_eq!(pool_after(7, 3), base + 2);
        assert_eq!(pool_after(5, 5), base + 2);
        assert_eq!(pool_after(0, 0), base + 2);
        // Fewer than half: one less each, down to the base and no lower.
        assert_eq!(pool_after(4, 6), base + 1);
        assert_eq!(pool_after(0, 3), base);
        assert_eq!(pool_after(0, 3), base);
        assert!(base >= 3);
    }

    #[test]
    fn a_town_saved_with_extra_drivers_and_a_toll_paid_loads_with_them() {
        let (mut world, mut town) = grown_hamlet();
        world.budget_mut().set_free(false);
        open(&mut town);
        run_until(&mut world, &mut town, 3, 0.1 * HOUR);
        let day = world.budget().last_day().unwrap();
        assert!(town.through.extra > 0 && day.toll > 0, "{day:?}");
        let (loaded_world, loaded) = load(&save(&world, &town)).unwrap();
        assert_eq!(loaded.through.extra, town.through.extra);
        assert_eq!(loaded_world.budget(), world.budget());
    }

    /// The toll each day pays in the grown hamlet with the gates open, from
    /// day 2 to day 6, with `change` made to the roads as day 2 begins.
    fn tolls(change: &dyn Fn(&mut World, &mut Town)) -> Vec<u32> {
        let (mut world, mut town) = grown_hamlet();
        world.budget_mut().set_free(false);
        world.budget_mut().add(1000);
        open(&mut town);
        run_until(&mut world, &mut town, 2, 0.0);
        change(&mut world, &mut town);
        (2..=6)
            .map(|ended| {
                run_until(&mut world, &mut town, ended + 1, 0.0);
                let day = world.budget().last_day().unwrap();
                assert_eq!(day.day, ended);
                day.toll
            })
            .collect()
    }

    #[test]
    fn a_wider_main_street_raises_the_toll_within_five_days() {
        let alone = tolls(&|_, _| {});
        let wider = tolls(&|world, town| {
            let main: Vec<Vec2> = (world.graph().live_segments().take(3))
                .map(|road| world.graph().segment(road).centre.point_at(20.0))
                .collect();
            for point in main {
                widen(world, town, point);
            }
        });
        let sum = |tolls: &[u32]| tolls.iter().sum::<u32>();
        assert!(
            sum(&wider) > sum(&alone) * 3 / 2,
            "{wider:?} with a wider main street, {alone:?} left alone"
        );
        assert!(wider[4] > alone[4], "{wider:?} against {alone:?}");
    }
}
