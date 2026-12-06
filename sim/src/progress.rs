//! What the player works towards: milestones of people living in town, each
//! of which unlocks more to build with.
//!
//! There is no money and no research. The town only has to grow, and it
//! grows slower as its drives get slower, so the roads are what hold it
//! back.
//! What a milestone unlocks stays unlocked if people later leave.

use crate::catalogue::{Model, ROADS};
use crate::graph::Lanes;

/// Something the player cannot build with from the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlock {
    /// The roads that traffic drives one way only, in one lane: the
    /// one-way street and the slip road.
    OneWay,
    /// The faster road, two lanes each way.
    Avenue,
    /// Three lanes each way.
    Boulevard,
    /// One-way roads of two lanes and of three.
    OneWayTwoLanes,
    OneWayThreeLanes,
    /// Roads above the ground: bridges, overpasses and ramps.
    Elevation,
    Building(Model),
}

impl Unlock {
    pub fn name(self) -> &'static str {
        match self {
            Unlock::Building(model) => model.spec().name,
            Unlock::Elevation => "Raised roads",
            // A road by the name the road tool gives it: the first of the
            // roads with its lanes.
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
}

/// A number of people, and what the town gets for reaching it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Milestone {
    pub people: u32,
    pub unlocks: &'static [Unlock],
}

/// Every milestone, smallest first.
pub const MILESTONES: [Milestone; 5] = [
    Milestone {
        people: 10,
        unlocks: &[Unlock::OneWay],
    },
    Milestone {
        people: 25,
        unlocks: &[Unlock::Avenue, Unlock::OneWayTwoLanes],
    },
    Milestone {
        people: 50,
        unlocks: &[
            Unlock::Boulevard,
            Unlock::OneWayThreeLanes,
            Unlock::Building(Model::Offices),
        ],
    },
    Milestone {
        people: 100,
        unlocks: &[
            Unlock::Building(Model::Flats),
            Unlock::Building(Model::SportsGround),
        ],
    },
    Milestone {
        people: 200,
        unlocks: &[Unlock::Elevation],
    },
];

/// The number of people at which something unlocks. `None` for what can be
/// built from the start.
pub fn unlocks_at(unlock: Unlock) -> Option<u32> {
    MILESTONES
        .iter()
        .find(|milestone| milestone.unlocks.contains(&unlock))
        .map(|milestone| milestone.people)
}

/// The number of people at which a building unlocks, or `None` if it can be
/// built from the start.
pub fn building_unlocks_at(model: Model) -> Option<u32> {
    unlocks_at(Unlock::Building(model))
}

/// Whether something can be built in a town that has once had `most_people`
/// living in it.
pub fn is_unlocked(unlock: Unlock, most_people: u32) -> bool {
    unlocks_at(unlock).is_none_or(|people| most_people >= people)
}

/// The people at the last milestone: a town that has once had as many
/// has everything unlocked.
pub fn last_milestone() -> u32 {
    MILESTONES[MILESTONES.len() - 1].people
}

/// The next milestone for a town that has once had `most_people`, or `None`
/// when every one is reached.
pub fn next_milestone(most_people: u32) -> Option<&'static Milestone> {
    MILESTONES
        .iter()
        .find(|milestone| most_people < milestone.people)
}

/// How far the town has come from the last milestone it reached towards the
/// next, from 0 to 1. 1 when every one is reached.
pub fn progress(most_people: u32) -> f32 {
    let Some(next) = next_milestone(most_people) else {
        return 1.0;
    };
    let last = MILESTONES
        .iter()
        .rev()
        .find(|milestone| milestone.people <= most_people)
        .map_or(0, |milestone| milestone.people);
    (most_people - last) as f32 / (next.people - last) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::road_named;

    #[test]
    fn one_way_streets_unlock_first_and_the_rest_comes_as_the_town_grows() {
        assert_eq!(MILESTONES[0].people, 10);
        assert_eq!(MILESTONES[0].unlocks, &[Unlock::OneWay]);
        assert_eq!(unlocks_at(Unlock::OneWay), Some(10));
        assert!(!is_unlocked(Unlock::OneWay, 9));
        assert!(is_unlocked(Unlock::OneWay, 10));
        assert!(!is_unlocked(Unlock::Avenue, 24));
        assert!(is_unlocked(Unlock::Avenue, 25));

        // Homes, the first jobs and the first fun are there from the start.
        for model in [Model::Cottage, Model::Workshop, Model::Park, Model::Cafe] {
            assert_eq!(building_unlocks_at(model), None, "{model:?}");
            assert!(is_unlocked(Unlock::Building(model), 0));
        }
        assert_eq!(building_unlocks_at(Model::Flats), Some(100));
        // Raised roads come late: they are for interchanges.
        assert_eq!(unlocks_at(Unlock::Elevation), Some(200));
        assert!(!is_unlocked(Unlock::Elevation, 199));

        // Milestones grow, and each unlocks something new.
        for pair in MILESTONES.windows(2) {
            assert!(pair[0].people < pair[1].people);
        }
        assert!(
            MILESTONES
                .iter()
                .all(|milestone| !milestone.unlocks.is_empty())
        );
    }

    #[test]
    fn wider_roads_unlock_as_the_town_grows() {
        let at = |lanes| Unlock::road(lanes).and_then(unlocks_at);
        assert_eq!(at(Lanes::two_way(1)), None);
        assert_eq!(at(Lanes::one_way(1)), Some(10));
        assert_eq!(at(Lanes::two_way(2)), Some(25));
        assert_eq!(at(Lanes::two_way(3)), Some(50));
        // With the avenue and the boulevard, so that the ring of a
        // roundabout can be made as wide as them.
        assert_eq!(at(Lanes::one_way(2)), Some(25));
        assert_eq!(at(Lanes::one_way(3)), Some(50));
        // Each is called what the road tool calls the first road it unlocks.
        let mut named: Vec<Unlock> = Vec::new();
        for road in ROADS {
            if let Some(unlock) = Unlock::road(road.lanes).filter(|unlock| !named.contains(unlock))
            {
                assert_eq!(unlock.name(), road.name);
                named.push(unlock);
            }
        }
    }

    #[test]
    fn a_slip_road_unlocks_with_the_one_way_street() {
        let named = |name| Unlock::road(road_named(name).lanes);
        assert_eq!(named("One-way street"), Some(Unlock::OneWay));
        assert_eq!(named("Slip road"), Some(Unlock::OneWay));
        assert_eq!(Unlock::OneWay.name(), "One-way street");
        // No milestone is for the slip road alone.
        let unlocks = MILESTONES.iter().flat_map(|milestone| milestone.unlocks);
        assert_eq!(
            unlocks.filter(|&&unlock| unlock == Unlock::OneWay).count(),
            1
        );
    }

    #[test]
    fn progress_runs_from_one_milestone_to_the_next() {
        assert_eq!(next_milestone(0).unwrap().people, 10);
        assert_eq!(progress(0), 0.0);
        assert_eq!(progress(5), 0.5);
        assert_eq!(next_milestone(10).unwrap().people, 25);
        assert_eq!(progress(10), 0.0);
        assert!((progress(20) - 10.0 / 15.0).abs() < 1e-6);
        assert_eq!(next_milestone(100).unwrap().people, 200);
        assert_eq!(next_milestone(200), None);

        assert_eq!(progress(400), 1.0);
    }
}
