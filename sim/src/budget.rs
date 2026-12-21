//! Roads and buses share the town treasury. Each road edit keeps its
//! original cost so undo can give back exactly what the player paid.

use crate::graph::{Edit, Graph, SegmentId};
use crate::town::{BEARABLE_COMMUTE, SLOW_COMMUTE};

mod save;
mod statement;
pub(crate) use statement::{Assessment, Statement, upkeep};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Ledger {
    pub roads: i32,
    pub fares: u32,
    pub funding: u32,
    pub costs: u32,
    pub purchases: u32,
    pub deliveries: u32,
    pub letters: u32,
    pub grants: u32,
}
crate::save::saved!(Ledger {
    roads,
    fares,
    funding,
    costs,
    purchases,
    deliveries,
    letters,
    grants
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Accounts {
    pub today: Ledger,
    pub last: Option<Ledger>,
    pub days: [Option<Statement>; 7],
}

impl Accounts {
    pub(crate) fn latest(&self) -> Option<&Statement> {
        self.days.last()?.as_ref()
    }
}

/// Enough for a starter road network or a small fleet.
pub const START: i32 = 3000;
pub const DOLLARS_PER_METRE: f32 = 1.0;

/// A stranded town can always afford repairs after a few days. Early
/// commuters pay more to help a small town get established.
pub const FLOOR: u32 = 80;
pub const FULL_RATE_WORKERS: u32 = 50;
pub const FOR_EACH_ON_TIME: f32 = 4.0;
pub const FOR_EACH_EXTRA: u32 = 1;
pub const FOR_EACH_LOAD: i32 = 3;
pub const FOR_A_LETTER: u32 = 150;

/// Income from punctual shifts, before tax, tolls and upkeep.
pub fn worker_pay(on_time: u32) -> u32 {
    (FOR_EACH_ON_TIME * on_time.min(FULL_RATE_WORKERS) as f32).round() as u32
        + FOR_EACH_EXTRA * on_time.saturating_sub(FULL_RATE_WORKERS)
}

/// The metres a through driver's crossing pays at midnight, the toll, if
/// it took up to `BEARABLE_COMMUTE` times as long as it would alone on the
/// roads: as quick a drive as a resident does not mind. More makes the
/// gates worth opening; less keeps the workers the main pay. See
/// `Crossings`.
pub const TOLL_IN_GOOD_TIME: u32 = 2;

/// The metres a crossing pays if it took longer than that, up to
/// `SLOW_COMMUTE` times as long: as slow as residents' drives get before
/// nobody moves to town. A slower crossing pays nothing.
pub const TOLL_IN_FAIR_TIME: u32 = 1;

/// How much more a metre of road costs for each lane beyond the two of a
/// plain street, as a share of a metre of street. More keeps wide roads
/// for where they are needed; less makes the widest road the one to build.
pub const EXTRA_LANE: f32 = 0.5;

/// How much more a metre of road costs for each level it is above the
/// ground, as a share of the cost on the ground. A ramp counts as half way
/// up. More makes a crossing over a road something to save up for; less
/// makes it the answer to every junction.
pub const RAISED: f32 = 4.0;

/// The share of what a road would cost now that taking it away gives back.
/// More makes a mistake cheap to put right; less makes where a road goes
/// matter.
pub const GIVEN_BACK: f32 = 0.7;

/// What one piece of road costs to build, in dollars: its length times
/// `DOLLARS_PER_METRE`, weighted by its lanes and its elevation level.
pub fn road_cost(graph: &Graph, segment: SegmentId) -> f32 {
    let road = graph.segment(segment);
    let lanes = road.lanes();
    let extra_lanes = (lanes.forward + lanes.backward).saturating_sub(2);
    // A ramp climbs evenly, so half way along it is at its mean height.
    let level = graph.height(segment, 0.5);
    road.centre.length()
        * DOLLARS_PER_METRE
        * (1.0 + EXTRA_LANE * extra_lanes as f32)
        * (1.0 + RAISED * level)
        + road.centre.length() * BUS_PAINT * lanes.bus.into_iter().filter(|on| *on).count() as f32
}

/// Construction value of the current network. Removed roads remain in
/// the graph for undo and no longer require maintenance.
pub fn network_value(graph: &Graph) -> f32 {
    graph.live_segments().map(|id| road_cost(graph, id)).sum()
}

/// Estimate the change in the midnight bill from a quoted edit. A
/// demolition refunds only part of the construction value it removes.
pub fn upkeep_change(value: f32, price: i32) -> i32 {
    let change = if price < 0 {
        price as f32 / GIVEN_BACK
    } else {
        price as f32
    };
    upkeep(value + change) as i32 - upkeep(value) as i32
}

/// Dollars per metre of reserved kerb, independent of bridge height.
pub const BUS_PAINT: f32 = 0.1;

/// What a change to the roads costs, in whole metres, on the roads as they
/// are after it: the roads it put in less those it took away. So a road
/// that is cut in two costs nothing, and a road changed in place costs the
/// difference. A change that leaves less road gives back `GIVEN_BACK` of
/// the difference, as a cost below zero.
pub fn cost(graph: &Graph, edit: &Edit) -> i32 {
    let sum = |roads: &[SegmentId]| -> f32 {
        roads.iter().map(|&segment| road_cost(graph, segment)).sum()
    };
    let more = sum(&edit.added_segments) - sum(&edit.removed_segments);
    let paint = edit
        .bus_lanes
        .iter()
        .map(|&(edge, on)| {
            let length = graph.segment(graph.edge(edge).segment).centre.length();
            length * if on { BUS_PAINT } else { -BUS_PAINT }
        })
        .sum::<f32>();
    difference(more + paint)
}

pub(crate) fn difference(more: f32) -> i32 {
    let cost = if more < 0.0 { more * GIVEN_BACK } else { more };
    cost.round() as i32
}

/// The crossings by through drivers that ended in a day, counted in the
/// bands of the toll: how long each took as a share of how long it would
/// take alone on the roads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crossings {
    /// All the crossings that ended. A driver who crossed in the morning
    /// and back in the evening counts twice.
    pub all: u32,
    /// Those that took up to `BEARABLE_COMMUTE` times as long as alone.
    pub in_good_time: u32,
    /// Those that took longer, up to `SLOW_COMMUTE` times as long.
    pub in_fair_time: u32,
}

impl Crossings {
    /// Counts crossings, each given as how many times as long as alone on
    /// the roads it took.
    pub fn count(times_as_long: impl IntoIterator<Item = f32>) -> Self {
        let mut crossings = Self::default();
        for times in times_as_long {
            crossings.all += 1;
            if times <= BEARABLE_COMMUTE {
                crossings.in_good_time += 1;
            } else if times <= SLOW_COMMUTE {
                crossings.in_fair_time += 1;
            }
        }
        crossings
    }

    /// The metres of road the crossings pay.
    pub fn toll(&self) -> u32 {
        self.in_good_time * TOLL_IN_GOOD_TIME + self.in_fair_time * TOLL_IN_FAIR_TIME
    }
}

/// How one day went, and what it paid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    /// Which day, counting from 1.
    pub day: u32,
    /// The workers who had a shift that day.
    pub workers: u32,
    /// How many of them got to work by the start of it.
    pub on_time: u32,
    /// Gross midnight income, including tax and tolls, before road upkeep.
    pub earned: u32,
    /// The crossings by through drivers that ended that day.
    pub crossings: Crossings,
    /// The toll included in `earned`.
    pub toll: u32,
}

/// The metres of road the crew can build, and what the changes to the
/// roads cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Budget {
    metres: i32,
    /// Whether roads cost nothing: see `set_free`.
    free: bool,
    last_day: Option<Day>,
    pub(crate) accounts: Accounts,
}

/// A budget of `START` metres, with free build on: roads cost nothing
/// until `set_free(false)`. The game turns free build off; tests and
/// examples build what they like.
impl Default for Budget {
    fn default() -> Self {
        Self {
            metres: START,
            free: true,
            last_day: None,
            accounts: Accounts::default(),
        }
    }
}

impl Budget {
    /// The money ($) the city can spend on roads.
    pub fn money(&self) -> i32 {
        self.metres
    }

    /// Alias kept for older callers: returns the current road budget ($).
    pub fn metres(&self) -> i32 {
        self.metres
    }

    /// Awards a level-up money payout. Nothing with free build on.
    pub fn award_level(&mut self, amount: i32) -> i32 {
        if self.free || amount <= 0 {
            return 0;
        }
        self.metres = self.metres.saturating_add(amount);
        self.accounts.today.grants += amount as u32;
        amount
    }

    /// Whether roads cost nothing.
    pub fn is_free(&self) -> bool {
        self.free
    }

    /// Turns free build on or off. While it is on every road is free and
    /// no day pays, so the budget stays as it is. Undo still gives back
    /// what a change did cost when it was made, and redo takes it again.
    /// A road built free still gives metres back when it is taken away
    /// once roads cost again.
    pub fn set_free(&mut self, free: bool) {
        self.free = free;
    }

    /// What the crew would pay for a change that costs `cost` metres:
    /// nothing with free build on.
    pub fn price(&self, cost: i32) -> i32 {
        if self.free { 0 } else { cost }
    }

    /// Whether the crew can make a change that costs `cost` metres.
    pub fn covers(&self, cost: i32) -> bool {
        self.price(cost) <= self.metres
    }

    /// Pays for a change to the roads that costs `cost` metres. Returns
    /// what was paid, for undo to give back. `None` if the budget does not
    /// cover it: nothing is paid then, and the change must not be made.
    pub(crate) fn pay(&mut self, cost: i32) -> Option<i32> {
        let price = self.price(cost);
        self.give_back(-price).then_some(price)
    }

    pub(crate) fn pay_for_buses(&mut self, cost: i32) -> Option<()> {
        let price = self.price(cost);
        self.covers(cost).then(|| {
            self.metres -= price;
            self.accounts.today.purchases += price as u32;
        })
    }

    // One dollar buys a block of service time. Free build skips this.
    pub(crate) fn pay_for_service(&mut self) -> bool {
        if self.metres < 1 {
            return false;
        }
        self.metres -= 1;
        self.accounts.today.costs += 1;
        true
    }

    pub(crate) fn collect_fare(&mut self, fare: u32) {
        self.metres = self.metres.saturating_add(fare as i32);
        self.accounts.today.fares += fare;
    }

    pub(crate) fn fund_service(&mut self, funding: u32) {
        self.metres = self.metres.saturating_add(funding as i32);
        self.accounts.today.funding += funding;
    }

    /// Adds `metres` to the budget, or takes them away below zero. The
    /// budget never goes below zero. For testing the game.
    pub fn add(&mut self, metres: i32) {
        self.metres = self.metres.saturating_add(metres).max(0);
    }

    /// Reversing a road edit uses its original price. The player might
    /// already have spent a refund on the fleet.
    pub(crate) fn give_back(&mut self, paid: i32) -> bool {
        if self.metres < -paid {
            return false;
        }
        self.metres += paid;
        self.accounts.today.roads -= paid;
        true
    }

    /// Ends day `day`, in which `on_time` of the `workers` who had a shift
    /// got to work by the start of it and through drivers made
    /// `crossings`, and pays the crew for it: the floor, more for each
    /// worker on time, and the toll on top. Nothing with free build on.
    /// Returns how the day went, which `last_day` then gives.
    pub fn end_day(&mut self, day: u32, workers: u32, on_time: u32, crossings: Crossings) -> Day {
        self.settle(day, workers, on_time, crossings, Assessment::default())
    }

    pub(crate) fn settle(
        &mut self,
        day: u32,
        workers: u32,
        on_time: u32,
        crossings: Crossings,
        assessment: Assessment,
    ) -> Day {
        let mut report = Statement {
            day,
            free: self.free,
            activity: std::mem::take(&mut self.accounts.today),
            ..Default::default()
        };
        if !self.free {
            report.base = FLOOR;
            report.workers = worker_pay(on_time);
            report.toll = crossings.toll();
            report.assessment = assessment;
            self.metres = self.metres.saturating_add(report.settle(self.metres));
        }
        let day = Day {
            day,
            workers,
            on_time,
            earned: report.income(),
            crossings,
            toll: report.toll,
        };
        self.last_day = Some(day);
        self.accounts.last = Some(report.activity);
        self.accounts.days.rotate_left(1);
        *self.accounts.days.last_mut().unwrap() = Some(report);
        day
    }

    pub fn pay_deliveries(&mut self, loads: i32) {
        if !self.free {
            self.add(loads * FOR_EACH_LOAD);
            self.accounts.today.deliveries += (loads * FOR_EACH_LOAD) as u32;
        }
    }

    /// Pays the crew for a letter from a resident that was answered.
    /// Nothing with free build on. Returns the metres paid.
    pub fn pay_for_a_letter(&mut self) -> u32 {
        let paid = if self.free { 0 } else { FOR_A_LETTER };
        self.metres += paid as i32;
        self.accounts.today.letters += paid;
        paid
    }

    /// How the last day that ended went. `None` on the first day.
    pub fn last_day(&self) -> Option<Day> {
        self.last_day
    }

    /// What the crew paid for road upkeep at midnight, after repair relief.
    /// Older towns have day results but no upkeep bill.
    pub fn last_upkeep(&self) -> u32 {
        self.accounts
            .latest()
            .map_or(0, |d| d.assessment.maintenance.saturating_sub(d.relief))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::editor;
    use crate::graph::Lanes;
    use crate::testing::straight;
    use crate::town::Town;
    use crate::upgrade;
    use crate::world::World;
    use glam::Vec2;

    /// A graph with one straight road `length` metres long, with `lanes`,
    /// between nodes at `levels`.
    fn road(length: f32, lanes: Lanes, levels: [i8; 2]) -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        let a = graph.add_node_at_level(0.0, 0.0, levels[0]);
        let b = graph.add_node_at_level(length, 0.0, levels[1]);
        straight(&mut graph, a, b, lanes);
        (graph, SegmentId(0))
    }

    fn cost_of(length: f32, lanes: Lanes, levels: [i8; 2]) -> f32 {
        let (graph, segment) = road(length, lanes, levels);
        road_cost(&graph, segment)
    }

    /// A world with nothing built where roads cost metres, and `metres` to
    /// build with.
    pub(super) fn paying_world(metres: i32) -> World {
        let mut world = World::new(Graph::new());
        world.budget_mut().set_free(false);
        world.budget_mut().metres = metres;
        world
    }

    /// The change that builds a straight street from `from` to `to`.
    fn street(from: (f32, f32), to: (f32, f32)) -> impl FnOnce(&mut Graph) -> (Edit, ()) {
        let street = [Bezier::straight(from.into(), to.into())];
        move |graph| {
            let edit = editor::build_layout(graph, &street, 14.0, Lanes::two_way(1));
            (edit, ())
        }
    }

    /// Builds a straight street from `from` to `to` as one change. `None`
    /// if the budget did not cover it.
    pub(super) fn build(world: &mut World, from: (f32, f32), to: (f32, f32)) -> Option<()> {
        world.try_edit(street(from, to))
    }

    #[test]
    fn a_road_costs_by_its_length_its_lanes_and_its_level() {
        let street = Lanes::two_way(1);
        // A plain street on the ground costs a metre for each metre.
        assert!((cost_of(100.0, street, [0, 0]) - 100.0).abs() < 0.01);
        // Twice the length costs twice as much.
        let twice = cost_of(200.0, street, [0, 0]);
        assert!((twice - 2.0 * cost_of(100.0, street, [0, 0])).abs() < 0.01);
        // A wider road costs more, and a still wider one more again.
        let avenue = cost_of(100.0, Lanes::two_way(2), [0, 0]);
        let boulevard = cost_of(100.0, Lanes::two_way(3), [0, 0]);
        assert!(avenue > 100.5 && boulevard > avenue + 0.5);
        // A one-way road of one lane is as wide as a street.
        assert_eq!(
            cost_of(100.0, Lanes::one_way(1), [0, 0]),
            cost_of(100.0, street, [0, 0])
        );
        // A raised road costs more than one on the ground, and a ramp is
        // between the two.
        let (ramp, raised) = (
            cost_of(100.0, street, [0, 1]),
            cost_of(100.0, street, [1, 1]),
        );
        assert!(ramp > 100.5 && raised > ramp + 0.5);
        assert!(cost_of(100.0, street, [2, 2]) > raised + 0.5);
    }

    #[test]
    fn a_change_the_budget_cannot_pay_for_is_refused_and_changes_nothing() {
        let mut world = paying_world(150);
        assert!(build(&mut world, (0.0, 0.0), (100.0, 0.0)).is_some());
        assert_eq!(world.budget().metres(), 50);
        let (roads, changes) = (world.graph().live_segments().count(), world.road_changes());
        let nodes = world.graph().node_count();

        assert!(build(&mut world, (0.0, 50.0), (100.0, 50.0)).is_none());
        assert_eq!(world.budget().metres(), 50);
        assert_eq!(world.graph().live_segments().count(), roads);
        assert_eq!(world.graph().node_count(), nodes);
        assert_eq!(world.road_changes(), changes);
        // It is not there to undo either: undo takes back the first road.
        assert!(world.undo() && !world.undo());
        assert_eq!(world.budget().metres(), 150);
    }

    #[test]
    fn undo_gives_the_metres_back_and_redo_spends_them_again() {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        let after = *world.budget();
        assert_eq!(after.metres(), 50);

        assert!(world.undo());
        assert_eq!(world.budget().metres(), 150);
        assert!(world.redo());
        assert_eq!(*world.budget(), after);
    }

    #[test]
    fn undo_and_redo_cannot_spend_a_refund_twice() {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        assert!(world.undo());
        world.budget_mut().add(-100);
        assert!(!world.redo());
        assert_eq!(world.graph().live_segments().count(), 0);
        world.budget_mut().add(50);
        assert!(world.redo());
        assert_eq!(world.budget().money(), 0);
        let id = world.graph().live_segments().next().unwrap();
        world.try_edit(|g| (editor::demolish(g, id), ())).unwrap();
        world.budget_mut().add(-70);
        assert!(!world.undo());
        assert_eq!(world.budget().money(), 0);
        world.budget_mut().add(70);
        assert!(world.undo());
        assert_eq!(world.budget().money(), 0);
    }

    #[test]
    fn accounts_include_net_road_cost_after_a_refund_and_a_reload() {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        let id = world.graph().live_segments().next().unwrap();
        world.try_edit(|g| (editor::demolish(g, id), ())).unwrap();
        let bytes = crate::save::save(&world, &crate::town::Town::new());
        let (mut world, town) = crate::save::load(&bytes).unwrap();
        assert_eq!(town.bus_finances(&world)["today"]["roads"], 30);
        world.budget_mut().end_day(1, 0, 0, Crossings::default());
        assert_eq!(town.bus_finances(&world)["today"]["roads"], 0);
        assert_eq!(town.bus_finances(&world)["last"]["roads"], 30);
    }

    #[test]
    fn taking_a_road_away_gives_back_the_set_share_and_undo_takes_it_back() {
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        let segment = world.graph().live_segments().next().unwrap();
        world
            .try_edit(|graph| (editor::demolish(graph, segment), ()))
            .expect("taking a road away costs nothing");
        let given_back = (100.0 * GIVEN_BACK) as i32;
        assert!(given_back > 0 && given_back < 100);
        assert_eq!(world.budget().metres(), 50 + given_back);

        assert!(world.undo());
        assert_eq!(world.budget().metres(), 50);
        assert!(world.redo());
        assert_eq!(world.budget().metres(), 50 + given_back);
    }

    #[test]
    fn a_road_that_a_new_one_cuts_in_two_costs_nothing_more() {
        let mut world = paying_world(1000);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        assert_eq!(world.budget().metres(), 900);
        // A street across the middle of the first: four pieces of road
        // where there was one, and only the new street to pay for.
        build(&mut world, (50.0, -40.0), (50.0, 40.0)).unwrap();
        assert_eq!(world.graph().live_segments().count(), 4);
        assert_eq!(world.budget().metres(), 820);
    }

    #[test]
    #[should_panic(expected = "cannot refuse")]
    fn a_change_made_as_one_the_budget_cannot_refuse_must_be_one() {
        let mut world = paying_world(50);
        world.edit(street((0.0, 0.0), (100.0, 0.0)));
    }

    #[test]
    fn an_upgrade_in_place_costs_the_difference() {
        let mut world = paying_world(1000);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        let before = world.budget().metres();
        let segment = world.graph().live_segments().next().unwrap();
        let (street, avenue) = (
            road_cost(world.graph(), segment),
            cost_of(100.0, Lanes::two_way(2), [0, 0]),
        );

        let change_to = |world: &World, lanes: Lanes| {
            let picks = upgrade::picks(world.graph(), &[Vec2::new(50.0, 0.0)], 5.0);
            upgrade::plan(world.graph(), &Town::new(), u32::MAX, &picks, lanes, 14.0)
        };
        let plan = change_to(&world, Lanes::two_way(2));
        assert!(upgrade::build(&mut world, &plan));
        let paid = before - world.budget().metres();
        assert_eq!(paid, (avenue - street).round() as i32);
        assert_eq!(plan.cost, paid);

        // Made a street again, it gives back the set share of the
        // difference.
        let narrow = change_to(&world, Lanes::two_way(1));
        let given_back = (paid as f32 * GIVEN_BACK).round() as i32;
        assert!(given_back > 0 && given_back < paid);
        assert_eq!(narrow.cost, -given_back);
        assert!(upgrade::build(&mut world, &narrow));
        assert_eq!(world.budget().metres(), before - paid + given_back);

        // One that the budget cannot pay for is refused.
        let mut poor = paying_world(110);
        build(&mut poor, (0.0, 0.0), (100.0, 0.0)).unwrap();
        let plan = change_to(&poor, Lanes::two_way(2));
        assert!(!upgrade::build(&mut poor, &plan));
        assert_eq!(poor.budget().metres(), 10);
        let road = poor.graph().live_segments().next().unwrap();
        assert_eq!(poor.graph().segment(road).lanes(), Lanes::two_way(1));
    }

    #[test]
    fn with_free_build_on_roads_cost_nothing_and_the_budget_does_not_change() {
        // A world is made with free build on.
        let mut world = World::new(Graph::new());
        assert!(world.budget().is_free());
        let start = world.budget().metres();
        build(&mut world, (0.0, 0.0), (5000.0, 0.0)).expect("free");
        assert_eq!(world.budget().metres(), start);
        world
            .budget_mut()
            .end_day(1, 10, 10, Crossings::count([1.0]));
        assert!(world.undo() && world.redo());
        assert_eq!(world.budget().metres(), start);

        // What was built for nothing gives nothing back once roads cost
        // metres again.
        world.budget_mut().set_free(false);
        assert!(world.undo());
        assert_eq!(world.budget().metres(), start);

        // And a road that was paid for gives back what it cost, with free
        // build on or not.
        let mut world = paying_world(150);
        build(&mut world, (0.0, 0.0), (100.0, 0.0)).unwrap();
        world.budget_mut().set_free(true);
        assert!(world.undo());
        assert_eq!(world.budget().metres(), 150);
        assert!(world.redo());
        assert_eq!(world.budget().metres(), 50);
    }

    #[test]
    fn a_day_pays_the_floor_and_more_for_each_worker_on_time() {
        let mut budget = paying();
        let start = budget.metres();
        assert_eq!(budget.last_day(), None);

        // Nobody on time: the floor.
        let jammed = budget.end_day(3, 40, 0, Crossings::default());
        assert_eq!(jammed.earned, FLOOR);
        const { assert!(FLOOR > 0) };
        assert_eq!(budget.metres(), start + FLOOR as i32);

        let good = budget.end_day(4, 40, 35, Crossings::default());
        assert_eq!(good.earned, jammed.earned + 35 * 4);
        let mut delivery = paying();
        let before = delivery.metres();
        delivery.pay_deliveries(2);
        assert_eq!(delivery.metres(), before + 6);
        delivery.set_free(true);
        delivery.pay_deliveries(1);
        assert_eq!(delivery.metres(), before + 6);
        let record = Day {
            day: 4,
            workers: 40,
            on_time: 35,
            earned: good.earned,
            crossings: Crossings::default(),
            toll: 0,
        };
        assert_eq!(budget.last_day(), Some(record));
        assert_eq!(budget.metres(), start + FLOOR as i32 + good.earned as i32);
    }

    #[test]
    fn growth_still_pays_after_the_first_fifty_workers() {
        let mut budget = paying();
        assert_eq!(START, 3000);
        assert_eq!(budget.end_day(2, 100, 50, Crossings::default()).earned, 280);
        assert_eq!(budget.end_day(3, 100, 90, Crossings::default()).earned, 320);
        assert_eq!(crate::progress::level_spec(6).money_reward, 690);
    }

    /// A budget where roads cost metres.
    fn paying() -> Budget {
        Budget {
            free: false,
            ..Budget::default()
        }
    }

    #[test]
    fn a_faster_crossing_pays_a_higher_toll() {
        // The same ten crossings, at 1.2, 1.8 and 2.5 times as long as
        // alone on the roads.
        let tolls = [1.2, 1.8, 2.5].map(|times| {
            let crossings = Crossings::count([times; 10]);
            let day = paying().end_day(2, 40, 30, crossings);
            let without = paying().end_day(2, 40, 30, Crossings::default());
            assert_eq!(day.crossings, crossings);
            assert_eq!(day.earned, without.earned + day.toll);
            day.toll
        });
        assert_eq!(tolls, [20, 10, 0]);
        assert_eq!([TOLL_IN_GOOD_TIME, TOLL_IN_FAIR_TIME], [2, 1]);

        // The bands are those of residents' drives, and take in their ends.
        let bands = Crossings::count([BEARABLE_COMMUTE, SLOW_COMMUTE, SLOW_COMMUTE + 0.01]);
        let wanted = Crossings {
            all: 3,
            in_good_time: 1,
            in_fair_time: 1,
        };
        assert_eq!(bands, wanted);
        assert_eq!(bands.toll(), 3);
    }

    #[test]
    fn with_free_build_on_crossings_pay_no_toll() {
        let mut budget = Budget::default();
        let start = budget.metres();
        let crossings = Crossings::count([1.0; 10]);
        let day = budget.end_day(2, 40, 30, crossings);
        assert_eq!((day.earned, day.toll), (0, 0));
        assert_eq!(day.crossings, crossings);
        assert_eq!(budget.metres(), start);
    }

    #[test]
    fn jammed_crossings_pay_nothing_and_never_lower_the_pay() {
        for on_time in [0, 10] {
            let shut = paying().end_day(2, 40, on_time, Crossings::default());
            let jammed = paying().end_day(2, 40, on_time, Crossings::count([3.0; 20]));
            assert_eq!(jammed.toll, 0);
            assert_eq!(jammed.earned, shut.earned);
            assert!(shut.earned >= FLOOR);
        }
    }
}

#[cfg(test)]
mod maintenance_tests {
    use super::*;
    #[test]
    fn upkeep_exempts_the_first_five_hundred_and_scales_with_construction_value() {
        assert_eq!(upkeep(500.), 0);
        assert_eq!(upkeep(1500.), 20);
        assert_eq!(upkeep(2500.), 40);
        assert_eq!(upkeep(30_500.), 600);
        assert_eq!(upkeep(31_500.), 610);
    }

    #[test]
    fn a_shortfall_does_not_consume_the_repair_reserve_or_become_normal_income() {
        let mut b = Budget::default();
        let assessment = Assessment {
            maintenance: 500,
            ..Default::default()
        };
        b.settle(1, 0, 0, Crossings::default(), assessment);
        assert_eq!(b.money(), START);
        b.set_free(false);
        b.add(10 - START);
        b.settle(2, 0, 0, Crossings::default(), assessment);
        assert_eq!(b.money(), FLOOR as i32);
        let report = b.accounts.latest().unwrap();
        assert_eq!(report.relief, 490);
        assert_eq!(b.last_upkeep(), 10);
        assert_eq!(report.operating(), -420);
        assert_eq!(report.net(), 70);
    }
}
