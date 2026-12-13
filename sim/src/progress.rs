//! City levels, mission targets, building batches, money payouts and road
//! tool unlocks.
//!
//! Each level hands the player a finite batch of large buildings and sets
//! mission requirements: place all buildings, complete a trip at every new
//! building, keep traffic flow high and keep building satisfaction high.
//! Clearing a level awards money, unlocks more buildings and road tools, and
//! grants map tile unlock tokens.

use crate::catalogue::{Area, Kind, Model, ROADS};
use crate::dice::Rng;
use crate::graph::Lanes;
use crate::tuning::{self, Building, Buildings, Curve, JobShares, Sizes};

/// Road tools that unlock as the city reaches higher levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    OneWay,
    Avenue,
    Boulevard,
    OneWayTwoLanes,
    OneWayThreeLanes,
    CountryRoad,
    Motorway,
    Elevation,
}

impl Unlock {
    pub const ALL: [Unlock; 8] = [
        Unlock::OneWay,
        Unlock::Avenue,
        Unlock::Boulevard,
        Unlock::OneWayTwoLanes,
        Unlock::OneWayThreeLanes,
        Unlock::CountryRoad,
        Unlock::Motorway,
        Unlock::Elevation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Unlock::Elevation => "Raised roads",
            _ => ROADS
                .iter()
                .find(|road| Unlock::road(road.lanes, road.area) == Some(self))
                .map_or("", |road| road.name),
        }
    }

    /// What has to be unlocked to build a road with `lanes` in `area`, if
    /// anything.
    pub fn road(lanes: Lanes, area: Area) -> Option<Unlock> {
        match (area, lanes.forward, lanes.backward) {
            (Area::Country, 3, 0) => Some(Unlock::OneWayThreeLanes),
            (Area::Country, ..) => Some(Unlock::CountryRoad),
            (Area::Motorway, ..) => Some(Unlock::Motorway),
            (_, 1, 1) => None,
            (_, 2, 2) => Some(Unlock::Avenue),
            (_, _, b) if b > 0 => Some(Unlock::Boulevard),
            (_, 1, _) => Some(Unlock::OneWay),
            (_, 2, _) => Some(Unlock::OneWayTwoLanes),
            _ => Some(Unlock::OneWayThreeLanes),
        }
    }

    /// City level at which this road tool becomes available.
    pub fn level(self) -> u32 {
        match self {
            Unlock::OneWay => 1,
            Unlock::Avenue | Unlock::OneWayTwoLanes => 2,
            Unlock::CountryRoad => 3,
            Unlock::Boulevard | Unlock::OneWayThreeLanes => 4,
            // With raised roads, to cross a motorway without a junction.
            Unlock::Motorway | Unlock::Elevation => 5,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    /// Most of the early levels, then fewer, but never none.
    Small,
    /// More over the levels after it comes, up to a limit.
    Medium,
    /// More and more over the levels after it comes, up to a higher limit.
    Large,
    /// The same at every level, but only a few in one batch: one at first,
    /// and one more each `more_production_every` levels after it comes: see
    /// `tuning::Batch`.
    Production,
    /// Never picked on its own: it comes with a factory that uses what it
    /// makes, as a mine comes with the factory that takes its ore.
    Supplier,
}

impl Size {
    /// How the weight of a building of this size changes over the levels
    /// since it first comes.
    fn curve(self, sizes: &Sizes) -> Curve {
        match self {
            Size::Small => sizes.small,
            Size::Medium => sizes.medium,
            Size::Large => sizes.large,
            Size::Production => sizes.production,
            Size::Supplier => Curve {
                start: 0.0,
                step: 0.0,
                stop: 0.0,
            },
        }
    }
}

/// Every building that levels hand out, with its numbers, by the level it
/// first comes at.
fn pool(tuned: &Buildings) -> Vec<(Model, Building)> {
    let mut pool: Vec<(Model, Building)> = Model::ALL.into_iter().zip(tuned.models).collect();
    pool.sort_by_key(|(_, building)| building.level);
    pool
}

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

/// How the places of work in shops and offices of a level are shared out
/// between them.
fn job_shares(shares: JobShares) -> [(Kind, f32); 2] {
    [
        (Kind::Commercial, shares.commercial),
        (Kind::Office, shares.office),
    ]
}

/// Picks the batches of every game: the same level always gets the same
/// buildings.
const SEED: u64 = 0x6c65_7665_6c73;

/// How likely `building` is to be picked at `level`, against the others
/// of its kind.
fn weight(building: &Building, sizes: &Sizes, level: u32) -> f32 {
    if level < building.level {
        return 0.0;
    }
    let Curve { start, step, stop } = building.size.curve(sizes);
    let weight = start + step * (level - building.level) as f32;
    let weight = if step < 0.0 {
        weight.max(stop)
    } else {
        weight.min(stop)
    };
    building.weight * weight
}

/// The places of work in shops and offices that `level` hands out.
fn job_budget(batch: &tuning::Batch, level: u32) -> u32 {
    (batch.first_jobs + batch.more_jobs * (level - 1)).min(batch.most_jobs)
}

/// The traffic flow that `level` needs to pass.
pub fn target_flow(level: u32) -> f32 {
    let levels = tuning::with(|tuning| tuning.levels);
    let more = levels.more_flow * level.saturating_sub(levels.easy_levels) as f32;
    (levels.first_flow + more).min(levels.most_target)
}

/// The building satisfaction that `level` needs to pass.
pub fn target_satisfaction(level: u32) -> f32 {
    let levels = tuning::with(|tuning| tuning.levels);
    let more = levels.more_satisfaction * (level.max(1) - 1) as f32;
    (levels.first_satisfaction + more).min(levels.most_target)
}

/// The badge shown at `level`: the theme of the level after it.
pub fn next_badge(level: u32) -> &'static str {
    THEMES[(level as usize).min(THEMES.len() - 1)]
}

/// A batch of buildings as it is put together, for `level`.
struct Batch {
    level: u32,
    tuned: Buildings,
    pool: Vec<(Model, Building)>,
    counts: [u32; Model::ALL.len()],
    people: u32,
    jobs: u32,
}

impl Batch {
    fn new(level: u32) -> Self {
        let tuned = tuning::with(|tuning| tuning.buildings.clone());
        Batch {
            level,
            pool: pool(&tuned),
            tuned,
            counts: [0; Model::ALL.len()],
            people: 0,
            jobs: 0,
        }
    }

    fn add(&mut self, model: Model) {
        self.counts[model.index()] += 1;
        let spec = model.spec();
        match spec.kind {
            Kind::Residential => self.people += spec.places,
            _ => self.jobs += spec.places,
        }
    }

    /// The buildings of `kind` in the batch.
    fn buildings_of(&self, kind: Kind) -> u32 {
        (Model::ALL.iter())
            .filter(|model| model.spec().kind == kind)
            .map(|model| self.counts[model.index()])
            .sum()
    }

    /// The places of work of `kind` in the batch.
    fn jobs_of(&self, kind: Kind) -> u32 {
        (Model::ALL.iter())
            .filter(|model| model.spec().kind == kind)
            .map(|model| self.counts[model.index()] * model.spec().places)
            .sum()
    }

    /// One of the buildings of `kind` that the level hands out, picked by
    /// their weights, if the batch can take one more of any. Only those
    /// with at most `room` places are picked, or the smallest if none has.
    fn pick(&self, rng: &mut Rng, kind: Kind, room: u32) -> Option<Model> {
        let (level, every) = (self.level, self.tuned.batch.more_production_every);
        let mut choices: Vec<(Model, f32)> = (self.pool.iter())
            .filter(|(model, _)| model.spec().kind == kind)
            .filter(|(model, building)| {
                building.size != Size::Production
                    || self.counts[model.index()] < 1 + level.saturating_sub(building.level) / every
            })
            .map(|(model, building)| (*model, weight(building, &self.tuned.sizes, level)))
            .filter(|&(_, weight)| weight > 0.0)
            .collect();
        let smallest = (choices.iter().map(|(model, _)| model.spec().places)).min();
        let room = smallest.map_or(room, |smallest| room.max(smallest));
        choices.retain(|(model, _)| model.spec().places <= room);
        let weights: Vec<f32> = choices.iter().map(|&(_, weight)| weight).collect();
        (!choices.is_empty()).then(|| choices[rng.weighted(&weights)].0)
    }

    /// Adds `model`, and with it a building that makes one of its inputs,
    /// if it makes goods from others.
    fn add_with_supply(&mut self, rng: &mut Rng, model: Model) {
        self.add(model);
        let spec = model.spec();
        if spec.kind != Kind::Production || spec.inputs.is_empty() {
            return;
        }
        let input = spec.inputs[rng.below(spec.inputs.len() as u32) as usize];
        let maker = (self.pool.iter()).find(|(maker, building)| {
            building.level <= self.level && maker.spec().output == Some(input)
        });
        if let Some(&(maker, _)) = maker {
            self.add(maker);
        }
    }
}

// A large building batch should not pay for an entire fleet. Pay the
// normal rate on 20 jobs, a third on the next 60, then stop.
fn level_grant(jobs: u32, rate: i32) -> i32 {
    let extra = jobs.saturating_sub(20).min(60) as i64;
    ((jobs.min(20) as i64 * 3 + extra) * rate as i64 / 3).min(i32::MAX as i64) as i32
}

/// Specification for any 1-based city `level`. Every building new at the
/// level comes once, unless its weight is nothing, then more production
/// until the level has `production_buildings` of it. Each factory comes
/// with a building that supplies it. Then come shops and offices, of the
/// kind furthest below its share of `job_budget`, until each has its
/// share: a building too big for what is left of it comes only if none is
/// smaller. Then come homes for a few more people than
/// all those jobs.
pub fn level_spec(level: u32) -> LevelSpec {
    let level = level.max(1);
    let mut rng = Rng::new(SEED ^ u64::from(level));
    let mut batch = Batch::new(level);
    let new: Vec<Model> = (batch.pool.iter())
        .filter(|(_, building)| {
            building.level == level && building.size != Size::Supplier && building.weight > 0.0
        })
        .map(|&(model, _)| model)
        .collect();
    for model in new {
        batch.add_with_supply(&mut rng, model);
    }
    let rules = batch.tuned.batch;
    while batch.buildings_of(Kind::Production) < rules.production_buildings {
        // With no production left to hand out, the level has less.
        let Some(model) = batch.pick(&mut rng, Kind::Production, u32::MAX) else {
            break;
        };
        batch.add_with_supply(&mut rng, model);
    }
    let budget = job_budget(&rules, level);
    let shares = job_shares(rules.job_shares);
    let mut open = shares.map(|_| true);
    loop {
        let short = |at: usize| {
            let (kind, share) = shares[at];
            share * budget as f32 - batch.jobs_of(kind) as f32
        };
        let furthest = (0..shares.len())
            .filter(|&at| open[at] && short(at) > 0.0)
            .max_by(|&a, &b| short(a).total_cmp(&short(b)));
        // With every kind at its share, or used up, the batch is done.
        let Some(at) = furthest else { break };
        let room = short(at).ceil() as u32;
        match batch.pick(&mut rng, shares[at].0, room) {
            Some(model) => batch.add(model),
            None => open[at] = false,
        }
    }
    let (want, most) = (
        batch.jobs as f32 * rules.people_per_job,
        batch.jobs as f32 * rules.most_people_per_job,
    );
    while (batch.people as f32) < want {
        // With no home to hand out, the batch stays short of people.
        let Some(mut home) = batch.pick(&mut rng, Kind::Residential, u32::MAX) else {
            break;
        };
        if (batch.people + home.spec().places) as f32 > most {
            home = Model::SmallResidential;
        }
        batch.add(home);
    }
    let money_per_job = tuning::with(|tuning| tuning.levels.money_per_job);
    LevelSpec {
        level,
        target_flow: target_flow(level),
        target_satisfaction: target_satisfaction(level),
        money_reward: if level == 1 {
            crate::budget::START
        } else {
            level_grant(batch.jobs, money_per_job)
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
    use crate::tuning::Levels;

    #[test]
    fn grants_taper_after_twenty_jobs_and_stop_at_forty_full_rates() {
        assert_eq!(level_grant(10, 30), 300);
        assert_eq!(level_grant(29, 30), 690);
        assert_eq!(level_grant(100, 30), 1200);
        assert_eq!(level_grant(50, 0), 0);
    }

    fn levels() -> Levels {
        tuning::with(|tuning| tuning.levels)
    }

    fn buildings() -> Buildings {
        tuning::with(|tuning| tuning.buildings.clone())
    }

    /// Each building that levels hand out, and the level it first comes at.
    fn firsts() -> Vec<(Model, u32)> {
        let pool = pool(&buildings()).into_iter();
        pool.map(|(model, building)| (model, building.level))
            .collect()
    }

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
            assert!(next.target_flow <= levels().most_target);
            assert!(next.target_satisfaction <= levels().most_target);
            assert!(next.tile_tokens >= 1);
            assert!(
                job_budget(&buildings().batch, level + 1) >= job_budget(&buildings().batch, level)
            );
        }
        assert!(is_unlocked(Unlock::OneWay, 1));
        assert!(!is_unlocked(Unlock::Avenue, 1));
        assert!(is_unlocked(Unlock::Avenue, 2));
        assert!(!is_unlocked(Unlock::Elevation, 4));
        assert!(is_unlocked(Unlock::Elevation, 5));
        assert_eq!(last_unlock_level(), 5);
        assert_eq!(level_spec(3).unlocks, [Unlock::CountryRoad]);
        assert_eq!(level_spec(5).unlocks, [Unlock::Motorway, Unlock::Elevation]);
        assert_eq!(Unlock::Motorway.name(), "Motorway");
        // The first levels ask for little flow, while the player learns.
        let Levels {
            easy_levels,
            first_flow,
            ..
        } = levels();
        for level in 1..=easy_levels {
            assert_eq!(level_spec(level).target_flow, first_flow);
        }
        assert!(level_spec(easy_levels + 1).target_flow > first_flow);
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
        let batch = buildings().batch;
        for level in 1..=100 {
            let (people, jobs) = places(&level_spec(level));
            let share = people as f32 / jobs as f32;
            assert!(
                (batch.people_per_job..=batch.most_people_per_job).contains(&share),
                "level {level}: {people} people, {jobs} jobs"
            );
            assert!(jobs >= job_budget(&batch, level), "level {level}");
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
        assert!((4..=6).contains(&count(Model::SmallResidential)));
        assert!(count(Model::SmallCommercial) >= 1);
        assert!(count(Model::SmallOffice) >= 1);
        assert!(count(Model::Farm) >= 1);
        assert_eq!(spec.money_reward, crate::budget::START);
        assert_eq!(spec.tile_tokens, 0);
    }

    #[test]
    fn each_building_comes_at_its_level_and_every_factory_with_a_supplier() {
        let firsts = firsts();
        for level in 1..=100 {
            let spec = level_spec(level);
            let has = |want: Model| spec.buildings.iter().any(|&(model, _)| model == want);
            for &(model, from) in &firsts {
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
        let firsts = firsts();
        for &(model, from) in &firsts {
            let inputs = model.spec().inputs;
            let made = (firsts.iter()).any(|&(maker, made_from)| {
                made_from <= from && maker.spec().output.is_some_and(|out| inputs.contains(&out))
            });
            assert!(
                inputs.is_empty() || made,
                "{model:?} comes before what it needs"
            );
        }
    }

    /// Every level has shops, offices and production, its shops and offices
    /// at their share of `job_budget` and at most one building over it, its
    /// production buildings, and the factory of every mine it hands out.
    #[test]
    fn each_level_keeps_to_its_job_shares_and_every_mine_has_a_factory() {
        let batch = buildings().batch;
        for level in 1..=100 {
            let spec = level_spec(level);
            let has = |want: Model| spec.buildings.iter().any(|&(model, _)| model == want);
            let of = |kind: Kind| {
                (spec.buildings.iter()).filter(move |(model, _)| model.spec().kind == kind)
            };
            let jobs_of = |kind: Kind| -> u32 {
                of(kind)
                    .map(|&(model, count)| model.spec().places * count)
                    .sum()
            };
            let budget = job_budget(&batch, level) as f32;
            for (kind, share) in job_shares(batch.job_shares) {
                let (jobs, want) = (jobs_of(kind) as f32, share * budget);
                let biggest = of(kind)
                    .map(|&(model, _)| model.spec().places)
                    .max()
                    .unwrap_or(0);
                assert!(jobs >= want, "{kind:?} short of its share at level {level}");
                assert!(
                    jobs < want + biggest as f32,
                    "too much {kind:?} at level {level}"
                );
            }
            let production: u32 = of(Kind::Production).map(|&(_, count)| count).sum();
            // Level 1 has only the farm to hand out.
            assert!(
                level == 1 || production >= batch.production_buildings,
                "level {level}"
            );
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
