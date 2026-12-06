//! What can be built in a town: three kinds of building, and a few models of
//! each that differ in size and in what they do for the town; and the kinds
//! of road that the road tool lays.

use glam::Vec2;

use crate::graph::Lanes;

/// What a building is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Homes,
    Work,
    Leisure,
}

/// A building that can be put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    Cottage,
    Terrace,
    Flats,
    Workshop,
    Factory,
    Offices,
    Park,
    Cafe,
    SportsGround,
}

/// What there is to know about a model before it is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub kind: Kind,
    /// How much of the road it takes up, m.
    pub width: f32,
    /// How far back from the road it goes, m.
    pub depth: f32,
    /// The people who can live there, the jobs, or the room for visitors.
    pub places: u32,
    /// What it does for the town, a few words each.
    pub facts: &'static [&'static str],
}

impl Model {
    /// Every model: homes, then work, then leisure.
    pub const ALL: [Model; 9] = [
        Model::Cottage,
        Model::Terrace,
        Model::Flats,
        Model::Workshop,
        Model::Factory,
        Model::Offices,
        Model::Park,
        Model::Cafe,
        Model::SportsGround,
    ];

    /// Where the model is in `ALL`.
    pub fn index(self) -> usize {
        Model::ALL
            .iter()
            .position(|&model| model == self)
            .expect("every model is listed")
    }

    pub fn spec(self) -> Spec {
        let spec = |name, kind, (width, depth), places, facts| Spec {
            name,
            kind,
            width,
            depth,
            places,
            facts,
        };
        match self {
            Model::Cottage => spec(
                "Cottage",
                Kind::Homes,
                (10.0, 10.0),
                3,
                &["3 people", "Garden: happier at home"],
            ),
            Model::Terrace => spec(
                "Terrace",
                Kind::Homes,
                (16.0, 10.0),
                6,
                &["6 people", "Twice the people of a cottage"],
            ),
            Model::Flats => spec(
                "Flats",
                Kind::Homes,
                (16.0, 14.0),
                16,
                &["16 people", "Most people on the least road"],
            ),
            Model::Workshop => spec(
                "Workshop",
                Kind::Work,
                (12.0, 10.0),
                6,
                &[
                    "6 jobs",
                    "Shifts all round the clock",
                    "A little noisy for homes within 30 m",
                ],
            ),
            Model::Factory => spec(
                "Factory",
                Kind::Work,
                (28.0, 20.0),
                30,
                &[
                    "30 jobs",
                    "One early shift: a rush hour",
                    "Noisy for homes within 70 m",
                ],
            ),
            Model::Offices => spec(
                "Offices",
                Kind::Work,
                (16.0, 16.0),
                16,
                &["16 jobs", "Flexible hours: a softer rush"],
            ),
            Model::Park => spec(
                "Park",
                Kind::Leisure,
                (24.0, 20.0),
                0,
                &["Homes within 120 m are happy", "Nobody drives here"],
            ),
            Model::Cafe => spec(
                "Café",
                Kind::Leisure,
                (10.0, 10.0),
                8,
                &["Fun for 8 at a time", "Short visits"],
            ),
            Model::SportsGround => spec(
                "Sports ground",
                Kind::Leisure,
                (30.0, 24.0),
                40,
                &["Fun for 40 at a time", "Fun that lasts longer"],
            ),
        }
    }

    /// Width along the road and depth back from it, m.
    pub fn size(self) -> Vec2 {
        let spec = self.spec();
        Vec2::new(spec.width, spec.depth)
    }
}

/// A group of roads in the road tool: the roads in it are alike, and differ
/// in how wide and how fast they are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadGroup {
    TwoWay,
    OneWay,
}

impl RoadGroup {
    /// Every group, in the order the road tool shows them.
    pub const ALL: [RoadGroup; 2] = [RoadGroup::TwoWay, RoadGroup::OneWay];

    pub fn name(self) -> &'static str {
        match self {
            RoadGroup::TwoWay => "Two-way",
            RoadGroup::OneWay => "One-way",
        }
    }
}

/// A kind of road that the road tool lays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadType {
    pub name: &'static str,
    pub group: RoadGroup,
    pub lanes: Lanes,
    /// The speed limit, km/h.
    pub speed: u32,
}

/// Every kind of road, by group, narrowest first, and the slower first of
/// two with the same lanes. What unlocks each is in `progress::Unlock::road`.
pub const ROADS: [RoadType; 7] = [
    road("Street", RoadGroup::TwoWay, Lanes::two_way(1), 30),
    road("Avenue", RoadGroup::TwoWay, Lanes::two_way(2), 50),
    road("Boulevard", RoadGroup::TwoWay, Lanes::two_way(3), 70),
    road("One-way street", RoadGroup::OneWay, Lanes::one_way(1), 30),
    // As fast as an avenue, to leave or join one without slowing down.
    road("Slip road", RoadGroup::OneWay, Lanes::one_way(1), 50),
    road("Two-lane one-way", RoadGroup::OneWay, Lanes::one_way(2), 50),
    road(
        "Three-lane one-way",
        RoadGroup::OneWay,
        Lanes::one_way(3),
        70,
    ),
];

/// The kind of road with a name, for tests.
#[cfg(test)]
pub fn road_named(name: &str) -> RoadType {
    let road = ROADS.into_iter().find(|road| road.name == name);
    road.unwrap_or_else(|| panic!("no road called {name}"))
}

const fn road(name: &'static str, group: RoadGroup, lanes: Lanes, speed: u32) -> RoadType {
    RoadType {
        name,
        group,
        lanes,
        speed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_come_in_groups_each_kind_once_and_narrowest_first() {
        let mut groups: Vec<RoadGroup> = ROADS.iter().map(|road| road.group).collect();
        groups.dedup();
        assert_eq!(groups, RoadGroup::ALL, "the roads of a group are together");
        for (at, road) in ROADS.iter().enumerate() {
            let one_way = road.lanes.backward == 0;
            assert_eq!(one_way, road.group == RoadGroup::OneWay, "{}", road.name);
            // Two kinds may have the same lanes, but not the same speed too.
            let kind = (road.lanes, road.speed);
            assert!(
                ROADS[..at]
                    .iter()
                    .all(|other| (other.lanes, other.speed) != kind),
                "{}",
                road.name
            );
            if let Some(before) = ROADS[..at].last().filter(|other| other.group == road.group) {
                assert!(before.lanes.forward <= road.lanes.forward, "{}", road.name);
                assert!(before.speed <= road.speed, "{}", road.name);
            }
        }
    }

    #[test]
    fn a_slip_road_is_a_one_way_street_as_fast_as_an_avenue() {
        let one_way = ROADS.iter().filter(|road| road.group == RoadGroup::OneWay);
        let names: Vec<&str> = one_way.map(|road| road.name).collect();
        assert_eq!(names[..2], ["One-way street", "Slip road"]);
        let slip = road_named("Slip road");
        assert_eq!(slip.lanes, Lanes::one_way(1));
        assert_eq!(slip.lanes, road_named("One-way street").lanes);
        assert_eq!(slip.speed, 50);
        assert_eq!(slip.speed, road_named("Avenue").speed);
    }

    #[test]
    fn there_are_three_models_of_each_kind_in_order() {
        let kinds: Vec<Kind> = Model::ALL.iter().map(|model| model.spec().kind).collect();
        let three = |kind| [kind; 3];
        let expected = [three(Kind::Homes), three(Kind::Work), three(Kind::Leisure)].concat();
        assert_eq!(kinds, expected);
        for (index, model) in Model::ALL.into_iter().enumerate() {
            assert_eq!(model.index(), index);
            assert!(!model.spec().facts.is_empty());
        }
    }
}
