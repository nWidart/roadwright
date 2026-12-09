//! City levels, mission targets, building batches, money payouts and road
//! tool unlocks.
//!
//! Each level hands the player a finite batch of large buildings and sets
//! mission requirements: place all buildings, complete a trip at every new
//! building, keep traffic flow high and keep building satisfaction high.
//! Clearing a level awards money, unlocks more buildings and road tools, and
//! grants map tile unlock tokens.

use crate::catalogue::{Kind, Model, ROADS};
use crate::dice::Rng;
use crate::graph::Lanes;

/// Road tools that unlock as the city reaches higher levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    OneWay,
    Avenue,
    Boulevard,
    OneWayTwoLanes,
    OneWayThreeLanes,
    Elevation,
}

impl Unlock {
    pub const ALL: [Unlock; 6] = [
        Unlock::OneWay,
        Unlock::Avenue,
        Unlock::Boulevard,
        Unlock::OneWayTwoLanes,
        Unlock::OneWayThreeLanes,
        Unlock::Elevation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Unlock::Elevation => "Raised roads",
            _ => ROADS
                .iter()
                .find(|road| Unlock::road(road.lanes) == Some(self))
                .map_or("", |road| road.name),
        }
    }

    /// What has to be unlocked to build a road with `lanes`, if anything.
    pub fn road(lanes: Lanes) -> Option<Unlock> {
        match (lanes.forward, lanes.backward) {
            (1, 1) => None,
            (2, 2) => Some(Unlock::Avenue),
            (_, b) if b > 0 => Some(Unlock::Boulevard),
            (1, _) => Some(Unlock::OneWay),
            (2, _) => Some(Unlock::OneWayTwoLanes),
            _ => Some(Unlock::OneWayThreeLanes),
        }
    }

    /// City level at which this road tool becomes available.
    pub fn level(self) -> u32 {
        match self {
            Unlock::OneWay => 1,
            Unlock::Avenue | Unlock::OneWayTwoLanes => 2,
            Unlock::Boulevard | Unlock::OneWayThreeLanes => 4,
            Unlock::Elevation => 5,
        }
    }
}

/// One city level: its mission thresholds and what clearing the previous
/// level awards when entering it.
#[derive(Clone, Debug, PartialEq)]
pub struct LevelSpec {
    pub level: u32,
    /// Minimum traffic flow percentage (0.0..=1.0) required to pass.
    pub target_flow: f32,
    /// Minimum building satisfaction (0.0..=1.0) required to pass.
    pub target_satisfaction: f32,
    /// Money awarded upon entering this level (or starting money at level 1).
    pub money_reward: i32,
    /// Map tile unlock tokens awarded upon entering this level.
    pub tile_tokens: u32,
    /// Buildings added to the player's deck upon entering this level, in
    /// `Model::ALL` order.
    pub buildings: Vec<(Model, u32)>,
    /// Road tools newly unlocked at this level.
    pub unlocks: Vec<Unlock>,
    /// Name of the upcoming biome/tier badge shown on the mission card.
    pub next_badge: &'static str,
}

/// How a building's share of a level's batch changes as the city grows.
#[derive(Clone, Copy, PartialEq)]
enum Size {
    /// Most of the early levels, then fewer, but never none.
    Small,
    /// More over the levels after it comes, up to a limit.
    Medium,
    /// More and more over the levels after it comes, up to a higher limit.
    Large,
    /// The same at every level, but only a few in one batch: one at first,
    /// and one more each `MORE_PRODUCTION_EVERY` levels after it comes.
    Production,
    /// Never picked on its own: it comes with a factory that uses what it
    /// makes, as a mine comes with the factory that takes its ore.
    Supplier,
}

impl Size {
    /// How the weight of a building of this size changes over the levels
    /// since it first comes: where it starts, how much it changes each
    /// level, and where it stops changing.
    fn curve(self) -> (f32, f32, f32) {
        match self {
            Size::Small => (1.0, -0.1, 0.3),
            Size::Medium => (0.5, 0.25, 1.0),
            Size::Large => (0.4, 0.2, 1.5),
            Size::Production => (1.0, 0.0, 1.0),
            Size::Supplier => (0.0, 0.0, 0.0),
        }
    }
}

/// Every building that levels hand out: the level it first comes at, how
/// its share changes, and how much more or less often it comes than others
/// of its size. A new building is one more line here.
const POOL: [(Model, u32, Size, f32); 16] = [
    (Model::SmallResidential, 1, Size::Small, 1.0),
    (Model::SmallCommercial, 1, Size::Small, 1.0),
    (Model::SmallOffice, 1, Size::Small, 1.0),
    // Grain and fish go to the shops as they are, as well as to food
    // factories, so farms and harbours come on their own too.
    (Model::Farm, 1, Size::Production, 1.0),
    (Model::MediumResidential, 2, Size::Medium, 1.0),
    (Model::FishingHarbour, 2, Size::Production, 0.7),
    (Model::MediumOffice, 3, Size::Medium, 1.0),
    // Every shop sells food: more food factories than other factories.
    (Model::FoodFactory, 3, Size::Production, 2.0),
    (Model::MediumCommercial, 4, Size::Medium, 1.0),
    (Model::CopperMine, 4, Size::Supplier, 1.0),
    (Model::CopperFactory, 4, Size::Production, 1.0),
    (Model::LargeResidential, 5, Size::Large, 1.0),
    (Model::IronMine, 5, Size::Supplier, 1.0),
    (Model::SteelMill, 5, Size::Production, 1.0),
    (Model::LargeCommercial, 6, Size::Large, 1.0),
    (Model::LargeOffice, 7, Size::Large, 1.0),
];

/// The theme of each level from 1, shown as the badge of the level before
/// it. Levels past the list have the last one.
const THEMES: [&str; 9] = [
    "Starter",
    "Harbour & Avenues",
    "Food Processing",
    "Copper Industry",
    "Steel & Bridges",
    "Commercial Hub",
    "High-Density Core",
    "Heavy Logistics",
    "Metropolis",
];

/// Places of work that Level 1 hands out.
const FIRST_JOBS: u32 = 52;
/// Places of work that each level hands out more than the one before.
const MORE_JOBS: u32 = 6;
/// The most places of work a level hands out.
const MOST_JOBS: u32 = 160;
/// How the places of work of a level are shared out between shops,
/// offices and production.
const JOB_SHARES: [(Kind, f32); 3] = [
    (Kind::Commercial, 0.35),
    (Kind::Office, 0.45),
    (Kind::Production, 0.2),
];
/// A level has homes for at least this many people for each place of work,
/// and at most `MOST_PEOPLE_PER_JOB`.
const PEOPLE_PER_JOB: f32 = 1.1;
const MOST_PEOPLE_PER_JOB: f32 = 1.25;
/// Money a level hands out for each of its places of work.
const MONEY_PER_JOB: i32 = 75;
/// Traffic flow needed up to `EASY_LEVELS`, while the player learns the
/// menus, roads and buildings, how much more each level after needs, and
/// the most any level needs.
const FIRST_FLOW: f32 = 0.60;
const EASY_LEVELS: u32 = 4;
const MORE_FLOW: f32 = 0.03;
/// Satisfaction needed at Level 1, how much more each level after needs.
const FIRST_SATISFACTION: f32 = 0.70;
const MORE_SATISFACTION: f32 = 0.02;
/// The most flow or satisfaction any level needs.
const MOST_TARGET: f32 = 0.88;
/// See `Size::Production`.
const MORE_PRODUCTION_EVERY: u32 = 5;
/// Picks the batches of every game: the same level always gets the same
/// buildings.
const SEED: u64 = 0x6c65_7665_6c73;

/// How likely a building of `size` that first comes at `from` is to be
/// picked at `level`, against the others of its kind, before its own
/// weight.
fn weight(size: Size, from: u32, level: u32) -> f32 {
    if level < from {
        return 0.0;
    }
    let (start, step, stop) = size.curve();
    let weight = start + step * (level - from) as f32;
    if step < 0.0 {
        weight.max(stop)
    } else {
        weight.min(stop)
    }
}

/// The places of work that `level` hands out, before the homes for them.
fn job_budget(level: u32) -> u32 {
    (FIRST_JOBS + MORE_JOBS * (level - 1)).min(MOST_JOBS)
}

/// The traffic flow that `level` needs to pass.
pub fn target_flow(level: u32) -> f32 {
    (FIRST_FLOW + MORE_FLOW * level.saturating_sub(EASY_LEVELS) as f32).min(MOST_TARGET)
}

/// The building satisfaction that `level` needs to pass.
pub fn target_satisfaction(level: u32) -> f32 {
    (FIRST_SATISFACTION + MORE_SATISFACTION * (level.max(1) - 1) as f32).min(MOST_TARGET)
}

/// The badge shown at `level`: the theme of the level after it.
pub fn next_badge(level: u32) -> &'static str {
    THEMES[(level as usize).min(THEMES.len() - 1)]
}

/// A batch of buildings as it is put together.
struct Batch {
    counts: [u32; Model::ALL.len()],
    people: u32,
    jobs: u32,
}

impl Batch {
    fn add(&mut self, model: Model) {
        self.counts[model.index()] += 1;
        let spec = model.spec();
        match spec.kind {
            Kind::Residential => self.people += spec.places,
            _ => self.jobs += spec.places,
        }
    }

    /// The places of work of `kind` in the batch.
    fn jobs_of(&self, kind: Kind) -> u32 {
        (Model::ALL.iter())
            .filter(|model| model.spec().kind == kind)
            .map(|model| self.counts[model.index()] * model.spec().places)
            .sum()
    }

    /// One of the buildings of `kind` that `level` hands out, picked by
    /// their weights, if the batch can take one more of any.
    fn pick(&self, rng: &mut Rng, kind: Kind, level: u32) -> Option<Model> {
        let choices: Vec<(Model, f32)> = (POOL.iter())
            .filter(|(model, ..)| model.spec().kind == kind)
            .filter(|&&(model, from, size, _)| {
                size != Size::Production
                    || self.counts[model.index()]
                        < 1 + level.saturating_sub(from) / MORE_PRODUCTION_EVERY
            })
            .map(|&(model, from, size, scale)| (model, scale * weight(size, from, level)))
            .filter(|&(_, weight)| weight > 0.0)
            .collect();
        let weights: Vec<f32> = choices.iter().map(|&(_, weight)| weight).collect();
        (!choices.is_empty()).then(|| choices[rng.weighted(&weights)].0)
    }

    /// Adds `model`, and with it a building that makes one of its inputs,
    /// if it makes goods from others.
    fn add_with_supply(&mut self, rng: &mut Rng, model: Model, level: u32) {
        self.add(model);
        let spec = model.spec();
        if spec.kind != Kind::Production || spec.inputs.is_empty() {
            return;
        }
        let input = spec.inputs[rng.below(spec.inputs.len() as u32) as usize];
        let maker = (POOL.iter())
            .find(|&&(maker, from, ..)| from <= level && maker.spec().output == Some(input));
        if let Some(&(maker, ..)) = maker {
            self.add(maker);
        }
    }
}

/// Specification for any 1-based city `level`. Every building new at the
/// level comes once, then places of work of the kind furthest below its
/// share of `JOB_SHARES`, until the level has `job_budget` of them. Each
/// factory comes with a building that supplies it. Then come homes for a
/// few more people than that.
pub fn level_spec(level: u32) -> LevelSpec {
    let level = level.max(1);
    let mut rng = Rng::new(SEED ^ u64::from(level));
    let mut batch = Batch {
        counts: [0; Model::ALL.len()],
        people: 0,
        jobs: 0,
    };
    let new = (POOL.iter()).filter(|&&(_, from, size, _)| from == level && size != Size::Supplier);
    for &(model, ..) in new {
        batch.add_with_supply(&mut rng, model, level);
    }
    let budget = job_budget(level);
    let mut open = [true; JOB_SHARES.len()];
    while batch.jobs < budget {
        let short = |at: usize| {
            let (kind, share) = JOB_SHARES[at];
            share * budget as f32 - batch.jobs_of(kind) as f32
        };
        let furthest = (0..JOB_SHARES.len())
            .filter(|&at| open[at])
            .max_by(|&a, &b| short(a).total_cmp(&short(b)));
        // With every kind used up, the batch stays short of its budget.
        let Some(at) = furthest else { break };
        match batch.pick(&mut rng, JOB_SHARES[at].0, level) {
            Some(model) => batch.add_with_supply(&mut rng, model, level),
            None => open[at] = false,
        }
    }
    let (want, most) = (
        batch.jobs as f32 * PEOPLE_PER_JOB,
        batch.jobs as f32 * MOST_PEOPLE_PER_JOB,
    );
    while (batch.people as f32) < want {
        let picked = batch.pick(&mut rng, Kind::Residential, level);
        let mut home = picked.expect("small homes come at every level");
        if (batch.people + home.spec().places) as f32 > most {
            home = Model::SmallResidential;
        }
        batch.add(home);
    }
    LevelSpec {
        level,
        target_flow: target_flow(level),
        target_satisfaction: target_satisfaction(level),
        money_reward: if level == 1 {
            crate::budget::START
        } else {
            MONEY_PER_JOB * batch.jobs as i32
        },
        tile_tokens: u32::from(level > 1),
        buildings: (Model::ALL.iter())
            .map(|&model| (model, batch.counts[model.index()]))
            .filter(|&(_, count)| count > 0)
            .collect(),
        unlocks: (Unlock::ALL.iter())
            .copied()
            .filter(|unlock| unlock.level() == level)
            .collect(),
        next_badge: next_badge(level),
    }
}

/// The level at which `unlock` becomes available, or `None` if open at Level 1.
pub fn unlocks_at(unlock: Unlock) -> Option<u32> {
    let at = unlock.level();
    (at > 1).then_some(at)
}

/// Whether `unlock` is available at `city_level`.
pub fn is_unlocked(unlock: Unlock, city_level: u32) -> bool {
    city_level >= unlock.level()
}

/// Highest level that unlocks a new road tool.
pub fn last_unlock_level() -> u32 {
    Unlock::ALL
        .iter()
        .map(|unlock| unlock.level())
        .max()
        .unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Places in homes and places of work in a level's batch.
    fn places(spec: &LevelSpec) -> (u32, u32) {
        let (mut people, mut jobs) = (0, 0);
        for &(model, count) in &spec.buildings {
            let model = model.spec();
            match model.kind {
                Kind::Residential => people += model.places * count,
                _ => jobs += model.places * count,
            }
        }
        (people, jobs)
    }

    #[test]
    fn levels_increase_targets_and_hand_out_buildings_and_money() {
        for level in 1..=100 {
            let (spec, next) = (level_spec(level), level_spec(level + 1));
            assert_eq!(spec.level, level);
            assert!(spec.money_reward > 0);
            assert!(!spec.buildings.is_empty());
            assert!(next.target_flow >= spec.target_flow);
            assert!(next.target_satisfaction >= spec.target_satisfaction);
            assert!(next.target_flow <= MOST_TARGET);
            assert!(next.target_satisfaction <= MOST_TARGET);
            assert!(next.tile_tokens >= 1);
            assert!(job_budget(level + 1) >= job_budget(level));
        }
        assert!(is_unlocked(Unlock::OneWay, 1));
        assert!(!is_unlocked(Unlock::Avenue, 1));
        assert!(is_unlocked(Unlock::Avenue, 2));
        assert!(!is_unlocked(Unlock::Elevation, 4));
        assert!(is_unlocked(Unlock::Elevation, 5));
        assert_eq!(last_unlock_level(), 5);
        // The first levels ask for little flow, while the player learns.
        for level in 1..=EASY_LEVELS {
            assert_eq!(level_spec(level).target_flow, FIRST_FLOW);
        }
        assert!(level_spec(EASY_LEVELS + 1).target_flow > FIRST_FLOW);
        assert_eq!(
            level_spec(2).unlocks,
            [Unlock::Avenue, Unlock::OneWayTwoLanes]
        );
    }

    #[test]
    fn a_level_hands_out_the_same_batch_in_every_game() {
        for level in [1, 2, 9, 40, 100] {
            assert_eq!(level_spec(level), level_spec(level));
        }
    }

    /// Each level brings homes for a few more people than it brings jobs,
    /// so that new places of work can fill up and no one waits long for work.
    #[test]
    fn each_level_brings_a_few_more_homes_than_jobs() {
        for level in 1..=100 {
            let (people, jobs) = places(&level_spec(level));
            let share = people as f32 / jobs as f32;
            assert!(
                (PEOPLE_PER_JOB..=MOST_PEOPLE_PER_JOB).contains(&share),
                "level {level}: {people} people, {jobs} jobs"
            );
            assert!(jobs >= job_budget(level), "level {level}");
        }
    }

    #[test]
    fn the_first_level_is_a_street_of_small_homes_and_their_work() {
        let spec = level_spec(1);
        let count = |want| {
            (spec.buildings.iter())
                .find(|&&(model, _)| model == want)
                .map_or(0, |&(_, count)| count)
        };
        assert!((10..=12).contains(&count(Model::SmallResidential)));
        assert!(count(Model::SmallCommercial) >= 1);
        assert!(count(Model::SmallOffice) >= 1);
        assert!(count(Model::Farm) >= 1);
        assert_eq!(spec.money_reward, crate::budget::START);
        assert_eq!(spec.tile_tokens, 0);
    }

    #[test]
    fn each_building_comes_at_its_level_and_every_factory_with_a_supplier() {
        for level in 1..=100 {
            let spec = level_spec(level);
            let has = |want: Model| spec.buildings.iter().any(|&(model, _)| model == want);
            for &(model, from, ..) in &POOL {
                assert!(from != level || has(model), "{model:?} at level {level}");
                assert!(
                    from <= level || !has(model),
                    "{model:?} early at level {level}"
                );
            }
            for &(model, _) in &spec.buildings {
                let inputs = model.spec().inputs;
                if model.spec().kind == Kind::Production && !inputs.is_empty() {
                    let supplied = (spec.buildings.iter()).any(|&(maker, _)| {
                        maker.spec().output.is_some_and(|out| inputs.contains(&out))
                    });
                    assert!(supplied, "{model:?} at level {level} has no supplier");
                }
            }
        }
    }

    /// Small buildings stay in the batches as the city grows, and large
    /// ones come more often.
    #[test]
    fn small_buildings_keep_coming_and_large_ones_come_more() {
        let share = |levels: std::ops::RangeInclusive<u32>, model: Model| {
            let (mut of, mut all) = (0, 0);
            for level in levels {
                for (each, count) in level_spec(level).buildings {
                    all += count;
                    of += if each == model { count } else { 0 };
                }
            }
            of as f32 / all as f32
        };
        assert!(share(60..=100, Model::SmallResidential) > 0.02);
        assert!(share(60..=100, Model::SmallOffice) > 0.02);
        assert!(share(60..=100, Model::LargeOffice) > share(7..=20, Model::LargeOffice));
    }

    /// Whatever the seed, nothing in the pool that takes goods comes before
    /// a building that makes one of them: any one of its inputs will do.
    #[test]
    fn every_building_that_takes_goods_comes_after_one_that_makes_them() {
        for &(model, from, ..) in &POOL {
            let inputs = model.spec().inputs;
            let made = (POOL.iter()).any(|&(maker, made_from, ..)| {
                made_from <= from && maker.spec().output.is_some_and(|out| inputs.contains(&out))
            });
            assert!(
                inputs.is_empty() || made,
                "{model:?} comes before what it needs"
            );
        }
    }

    /// Every level has shops and production, its places of work near
    /// `JOB_SHARES`, and the factory of every mine it hands out.
    #[test]
    fn each_level_keeps_near_its_job_shares_and_every_mine_has_a_factory() {
        let last_new = POOL.iter().map(|&(_, from, ..)| from).max().unwrap();
        for level in 1..=100 {
            let spec = level_spec(level);
            let has = |want: Model| spec.buildings.iter().any(|&(model, _)| model == want);
            let jobs_of = |kind: Kind| -> u32 {
                (spec.buildings.iter())
                    .filter(|(model, _)| model.spec().kind == kind)
                    .map(|&(model, count)| model.spec().places * count)
                    .sum()
            };
            let jobs = places(&spec).1 as f32;
            for (kind, share) in JOB_SHARES {
                assert!(jobs_of(kind) > 0, "no {kind:?} at level {level}");
                // Once every building has come: the first of each comes
                // whatever the shares.
                if level > last_new {
                    let off = (jobs_of(kind) as f32 / jobs - share).abs();
                    assert!(
                        off < 0.15,
                        "{kind:?} is {off} off its share at level {level}"
                    );
                }
            }
            for (mine, factory) in [
                (Model::CopperMine, Model::CopperFactory),
                (Model::IronMine, Model::SteelMill),
            ] {
                assert!(
                    !has(mine) || has(factory),
                    "{mine:?} alone at level {level}"
                );
            }
        }
    }
}
