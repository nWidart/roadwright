//! City levels, mission targets, building batches, money payouts and road
//! tool unlocks.
//!
//! Each level hands the player a finite batch of large buildings and sets
//! mission requirements: place all buildings, complete a trip at every new
//! building, keep traffic flow high and keep building satisfaction high.
//! Clearing a level awards money, unlocks more buildings and road tools, and
//! grants map tile unlock tokens.

use crate::catalogue::{Model, ROADS};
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
#[derive(Clone, Copy, Debug, PartialEq)]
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
    /// Buildings added to the player's deck upon entering this level.
    pub buildings: &'static [(Model, u32)],
    /// Road tools newly unlocked at this level.
    pub unlocks: &'static [Unlock],
    /// Name of the upcoming biome/tier badge shown on the mission card.
    pub next_badge: &'static str,
}

pub const LEVELS: [LevelSpec; 9] = [
    LevelSpec {
        level: 1,
        target_flow: 0.70,
        target_satisfaction: 0.70,
        money_reward: 1500,
        tile_tokens: 0,
        buildings: &[
            (Model::SmallResidential, 10),
            (Model::SmallCommercial, 3),
            (Model::SmallOffice, 4),
            (Model::Farm, 1),
        ],
        unlocks: &[Unlock::OneWay],
        next_badge: "Harbour & Avenues",
    },
    LevelSpec {
        level: 2,
        target_flow: 0.74,
        target_satisfaction: 0.74,
        money_reward: 1200,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 4),
            (Model::MediumResidential, 1),
            (Model::SmallCommercial, 1),
            (Model::SmallOffice, 3),
            (Model::FishingHarbour, 1),
        ],
        unlocks: &[Unlock::Avenue, Unlock::OneWayTwoLanes],
        next_badge: "Food Processing",
    },
    LevelSpec {
        level: 3,
        target_flow: 0.76,
        target_satisfaction: 0.76,
        money_reward: 1500,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 5),
            (Model::MediumResidential, 2),
            (Model::SmallCommercial, 1),
            (Model::SmallOffice, 1),
            (Model::MediumOffice, 1),
            (Model::FoodFactory, 1),
            (Model::Farm, 1),
        ],
        unlocks: &[],
        next_badge: "Copper Industry",
    },
    LevelSpec {
        level: 4,
        target_flow: 0.78,
        target_satisfaction: 0.78,
        money_reward: 1800,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 4),
            (Model::MediumResidential, 2),
            (Model::MediumCommercial, 1),
            (Model::SmallOffice, 1),
            (Model::CopperMine, 1),
            (Model::CopperFactory, 1),
        ],
        unlocks: &[Unlock::Boulevard, Unlock::OneWayThreeLanes],
        next_badge: "Steel & Bridges",
    },
    LevelSpec {
        level: 5,
        target_flow: 0.80,
        target_satisfaction: 0.80,
        money_reward: 2200,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 4),
            (Model::MediumResidential, 1),
            (Model::LargeResidential, 1),
            (Model::SmallCommercial, 1),
            (Model::MediumOffice, 1),
            (Model::IronMine, 1),
            (Model::SteelMill, 1),
        ],
        unlocks: &[Unlock::Elevation],
        next_badge: "Commercial Hub",
    },
    LevelSpec {
        level: 6,
        target_flow: 0.82,
        target_satisfaction: 0.82,
        money_reward: 2500,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 2),
            (Model::MediumResidential, 1),
            (Model::LargeResidential, 1),
            (Model::SmallCommercial, 1),
            (Model::LargeCommercial, 1),
            (Model::FoodFactory, 1),
            (Model::FishingHarbour, 1),
        ],
        unlocks: &[],
        next_badge: "High-Density Core",
    },
    LevelSpec {
        level: 7,
        target_flow: 0.84,
        target_satisfaction: 0.84,
        money_reward: 2800,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 3),
            (Model::MediumResidential, 2),
            (Model::LargeResidential, 1),
            (Model::MediumCommercial, 1),
            (Model::LargeOffice, 1),
            (Model::CopperMine, 1),
            (Model::CopperFactory, 1),
        ],
        unlocks: &[],
        next_badge: "Heavy Logistics",
    },
    LevelSpec {
        level: 8,
        target_flow: 0.86,
        target_satisfaction: 0.86,
        money_reward: 3200,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 2),
            (Model::MediumResidential, 2),
            (Model::LargeResidential, 2),
            (Model::LargeCommercial, 1),
            (Model::SmallOffice, 1),
            (Model::MediumOffice, 1),
            (Model::IronMine, 1),
            (Model::SteelMill, 1),
        ],
        unlocks: &[],
        next_badge: "Desert",
    },
    LevelSpec {
        level: 9,
        target_flow: 0.88,
        target_satisfaction: 0.88,
        money_reward: 3600,
        tile_tokens: 1,
        buildings: &[
            (Model::SmallResidential, 2),
            (Model::MediumResidential, 1),
            (Model::LargeResidential, 2),
            (Model::SmallCommercial, 1),
            (Model::LargeCommercial, 1),
            (Model::LargeOffice, 1),
            (Model::Farm, 1),
        ],
        unlocks: &[],
        next_badge: "Metropolis",
    },
];

/// Endless expansion batch for levels past `LEVELS`.
const ENDLESS_BUILDINGS: [(Model, u32); 7] = [
    (Model::SmallResidential, 2),
    (Model::MediumResidential, 1),
    (Model::LargeResidential, 2),
    (Model::LargeCommercial, 1),
    (Model::SmallOffice, 1),
    (Model::LargeOffice, 1),
    (Model::FoodFactory, 1),
];

/// Specification for any 1-based city `level`.
pub fn level_spec(level: u32) -> LevelSpec {
    let level = level.max(1);
    if let Some(&spec) = LEVELS.get((level - 1) as usize) {
        return spec;
    }
    LevelSpec {
        level,
        target_flow: 0.88,
        target_satisfaction: 0.88,
        money_reward: 4000,
        tile_tokens: 1,
        buildings: &ENDLESS_BUILDINGS,
        unlocks: &[],
        next_badge: "Metropolis",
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
    LEVELS
        .iter()
        .rev()
        .find(|spec| !spec.unlocks.is_empty())
        .map_or(1, |spec| spec.level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_increase_targets_and_hand_out_buildings_and_money() {
        assert_eq!(LEVELS[0].level, 1);
        assert!(LEVELS[0].money_reward > 0);
        assert!(!LEVELS[0].buildings.is_empty());
        for pair in LEVELS.windows(2) {
            assert_eq!(pair[1].level, pair[0].level + 1);
            assert!(pair[1].target_flow >= pair[0].target_flow);
            assert!(pair[1].target_satisfaction >= pair[0].target_satisfaction);
            assert!(pair[1].tile_tokens >= 1);
        }
        assert!(is_unlocked(Unlock::OneWay, 1));
        assert!(!is_unlocked(Unlock::Avenue, 1));
        assert!(is_unlocked(Unlock::Avenue, 2));
        assert!(!is_unlocked(Unlock::Elevation, 4));
        assert!(is_unlocked(Unlock::Elevation, 5));
        assert_eq!(level_spec(12).level, 12);
    }

    /// Each level brings homes for a few more people than it brings jobs,
    /// so that new places of work can fill up and no one waits long for work.
    #[test]
    fn each_level_brings_a_few_more_homes_than_jobs() {
        use crate::catalogue::Kind;
        for level in 1..=LEVELS.len() as u32 + 1 {
            let (mut people, mut jobs) = (0, 0);
            for &(model, count) in level_spec(level).buildings {
                let spec = model.spec();
                match spec.kind {
                    Kind::Residential => people += spec.places * count,
                    _ => jobs += spec.places * count,
                }
            }
            let share = people as f32 / jobs as f32;
            assert!(
                (1.0..=1.25).contains(&share),
                "level {level}: {people} people, {jobs} jobs"
            );
        }
    }
}
