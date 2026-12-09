//! What can be built in a city: four groups of large buildings—residential,
//! commercial, offices and production—with terrain placement rules and
//! resource chains; and the kinds of road that the road tool lays.

use glam::Vec2;

use crate::graph::Lanes;

/// What a building is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Produces workers and shoppers.
    Residential,
    /// Consumes workers, shoppers and finished goods.
    Commercial,
    /// Consumes workers (sharp rush hours).
    Office,
    /// Extracts raw resources or processes them into finished goods.
    Production,
}

/// Where a building may stand on the terrain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Any dry land inside unlocked map tiles.
    DryLand,
    /// Must stand on green fertile soil.
    Fertile,
    /// Must stand on dry land near a mountain.
    NearMountain,
    /// Must stand on dry land near a river or lake.
    NearWater,
}

impl Placement {
    pub fn label(self) -> &'static str {
        match self {
            Placement::DryLand => "Dry land",
            Placement::Fertile => "Green fertile soil",
            Placement::NearMountain => "Near a mountain",
            Placement::NearWater => "Near water",
        }
    }
}

/// A resource carried by freight vehicles between buildings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Resource {
    Grain,
    Fish,
    CopperOre,
    IronOre,
    Food,
    CopperGoods,
    Steel,
}

impl Resource {
    pub const ALL: [Resource; 7] = [
        Resource::Grain,
        Resource::Fish,
        Resource::CopperOre,
        Resource::IronOre,
        Resource::Food,
        Resource::CopperGoods,
        Resource::Steel,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Resource::Grain => "Grain",
            Resource::Fish => "Fish",
            Resource::CopperOre => "Copper ore",
            Resource::IronOre => "Iron ore",
            Resource::Food => "Food",
            Resource::CopperGoods => "Copper goods",
            Resource::Steel => "Steel",
        }
    }

    /// Whether this resource travels in heavy 11 m trucks rather than 6.5 m
    /// delivery vans.
    pub fn is_heavy(self) -> bool {
        matches!(
            self,
            Resource::CopperOre | Resource::IronOre | Resource::Steel | Resource::Grain
        )
    }
}

/// A building that can be put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Model {
    // Residential (traffic producers)
    SmallResidential,
    MediumResidential,
    LargeResidential,
    // Commercial (traffic + goods consumers)
    SmallCommercial,
    MediumCommercial,
    LargeCommercial,
    // Offices (commuter consumers)
    SmallOffice,
    MediumOffice,
    LargeOffice,
    // Item producers (terrain-bound extractors)
    Farm,
    CopperMine,
    IronMine,
    FishingHarbour,
    // Combined (workers + raw inputs -> finished goods)
    FoodFactory,
    CopperFactory,
    SteelMill,
}

/// What there is to know about a model before it is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spec {
    pub name: &'static str,
    pub kind: Kind,
    pub placement: Placement,
    /// How much of the road it takes up, m.
    pub width: f32,
    /// How far back from the road it goes, m.
    pub depth: f32,
    /// Residents (for Residential) or jobs (for all other kinds).
    pub places: u32,
    /// Shoppers that can visit at once (Commercial only).
    pub shoppers: u32,
    /// Resources this building consumes (any connected supplier satisfies it).
    pub inputs: &'static [Resource],
    /// Resource this building dispatches continuously along roads.
    pub output: Option<Resource>,
    /// Air pollution: `(strength 0..1, reach m)`.
    pub air_pollution: (f32, f32),
    /// Noise pollution: `(strength 0..1, reach m)`.
    pub noise_pollution: (f32, f32),
    /// Short stat lines for tooltips.
    pub facts: &'static [&'static str],
}

impl Model {
    /// Every model, grouped by kind.
    pub const ALL: [Model; 16] = [
        Model::SmallResidential,
        Model::MediumResidential,
        Model::LargeResidential,
        Model::SmallCommercial,
        Model::MediumCommercial,
        Model::LargeCommercial,
        Model::SmallOffice,
        Model::MediumOffice,
        Model::LargeOffice,
        Model::Farm,
        Model::CopperMine,
        Model::IronMine,
        Model::FishingHarbour,
        Model::FoodFactory,
        Model::CopperFactory,
        Model::SteelMill,
    ];

    /// Where the model is in `ALL`.
    pub fn index(self) -> usize {
        Model::ALL
            .iter()
            .position(|&model| model == self)
            .expect("every model is listed")
    }

    pub fn spec(self) -> Spec {
        match self {
            Model::SmallResidential => Spec {
                name: "Small residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                width: 24.0,
                depth: 20.0,
                places: 6,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["6 residents", "Produces commuters and shoppers"],
            },
            Model::MediumResidential => Spec {
                name: "Medium residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                width: 36.0,
                depth: 26.0,
                places: 14,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["14 residents", "Needs nearby commercial and clean air"],
            },
            Model::LargeResidential => Spec {
                name: "Large residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                width: 50.0,
                depth: 36.0,
                places: 28,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["28 residents", "Heavy rush-hour traffic source"],
            },
            Model::SmallCommercial => Spec {
                name: "Small commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                width: 26.0,
                depth: 22.0,
                places: 6,
                shoppers: 10,
                inputs: &[Resource::Food, Resource::Grain, Resource::Fish],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.04, 30.0),
                facts: &["6 jobs · 10 shoppers", "Accepts food, grain or fish"],
            },
            Model::MediumCommercial => Spec {
                name: "Medium commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                width: 40.0,
                depth: 30.0,
                places: 12,
                shoppers: 22,
                inputs: &[Resource::Food, Resource::CopperGoods],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.08, 45.0),
                facts: &["12 jobs · 22 shoppers", "Needs food and copper goods"],
            },
            Model::LargeCommercial => Spec {
                name: "Large commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                width: 58.0,
                depth: 40.0,
                places: 22,
                shoppers: 40,
                inputs: &[Resource::Food, Resource::CopperGoods, Resource::Steel],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.12, 60.0),
                facts: &["22 jobs · 40 shoppers", "Major freight and shopper hub"],
            },
            Model::SmallOffice => Spec {
                name: "Small office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                width: 26.0,
                depth: 22.0,
                places: 8,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["8 jobs", "Needs access to workers"],
            },
            Model::MediumOffice => Spec {
                name: "Medium office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                width: 40.0,
                depth: 30.0,
                places: 18,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["18 jobs", "Sharp rush-hour commuter demand"],
            },
            Model::LargeOffice => Spec {
                name: "Large office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                width: 56.0,
                depth: 38.0,
                places: 34,
                shoppers: 0,
                inputs: &[],
                output: None,
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.0, 0.0),
                facts: &["34 jobs", "Massive commuter destination"],
            },
            Model::Farm => Spec {
                name: "Farm",
                kind: Kind::Production,
                placement: Placement::Fertile,
                width: 64.0,
                depth: 48.0,
                places: 6,
                shoppers: 0,
                inputs: &[],
                output: Some(Resource::Grain),
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.05, 35.0),
                facts: &[
                    "Green fertile soil only",
                    "6 workers · produces grain",
                    "Sensitive to air pollution",
                ],
            },
            Model::CopperMine => Spec {
                name: "Copper mine",
                kind: Kind::Production,
                placement: Placement::NearMountain,
                width: 52.0,
                depth: 40.0,
                places: 8,
                shoppers: 0,
                inputs: &[],
                output: Some(Resource::CopperOre),
                air_pollution: (0.2, 110.0),
                noise_pollution: (0.2, 90.0),
                facts: &[
                    "Near a mountain only",
                    "8 workers · produces copper ore",
                    "Air and noise pollution",
                ],
            },
            Model::IronMine => Spec {
                name: "Iron mine",
                kind: Kind::Production,
                placement: Placement::NearMountain,
                width: 52.0,
                depth: 40.0,
                places: 10,
                shoppers: 0,
                inputs: &[],
                output: Some(Resource::IronOre),
                air_pollution: (0.25, 120.0),
                noise_pollution: (0.22, 95.0),
                facts: &[
                    "Near a mountain only",
                    "10 workers · produces iron ore",
                    "Air and noise pollution",
                ],
            },
            Model::FishingHarbour => Spec {
                name: "Fishing harbour",
                kind: Kind::Production,
                placement: Placement::NearWater,
                width: 48.0,
                depth: 36.0,
                places: 6,
                shoppers: 0,
                inputs: &[],
                output: Some(Resource::Fish),
                air_pollution: (0.0, 0.0),
                noise_pollution: (0.08, 45.0),
                facts: &["Near water only", "6 workers · produces fish"],
            },
            Model::FoodFactory => Spec {
                name: "Food factory",
                kind: Kind::Production,
                placement: Placement::DryLand,
                width: 60.0,
                depth: 44.0,
                places: 14,
                shoppers: 0,
                inputs: &[Resource::Grain, Resource::Fish],
                output: Some(Resource::Food),
                air_pollution: (0.08, 65.0),
                noise_pollution: (0.14, 75.0),
                facts: &[
                    "14 workers · Grain or Fish → Food",
                    "Light air and noise pollution",
                ],
            },
            Model::CopperFactory => Spec {
                name: "Copper factory",
                kind: Kind::Production,
                placement: Placement::DryLand,
                width: 60.0,
                depth: 44.0,
                places: 16,
                shoppers: 0,
                inputs: &[Resource::CopperOre],
                output: Some(Resource::CopperGoods),
                air_pollution: (0.28, 130.0),
                noise_pollution: (0.22, 95.0),
                facts: &[
                    "16 workers · Copper ore → Copper goods",
                    "Pollutes air and makes noise",
                ],
            },
            Model::SteelMill => Spec {
                name: "Steel mill",
                kind: Kind::Production,
                placement: Placement::DryLand,
                width: 72.0,
                depth: 52.0,
                places: 24,
                shoppers: 0,
                inputs: &[Resource::IronOre],
                output: Some(Resource::Steel),
                air_pollution: (0.4, 170.0),
                noise_pollution: (0.3, 120.0),
                facts: &[
                    "24 workers · Iron ore → Steel",
                    "Heavy air and noise pollution",
                ],
            },
        }
    }

    /// Width along the road and depth back from it, m.
    pub fn size(self) -> Vec2 {
        let spec = self.spec();
        Vec2::new(spec.width, spec.depth)
    }

    /// Whether this building is a terrain extractor whose footprint adapts
    /// dynamically to fit the available terrain (fertile soil, coastline, or
    /// mountain foot).
    pub fn is_flexible(self) -> bool {
        matches!(
            self,
            Model::Farm | Model::CopperMine | Model::IronMine | Model::FishingHarbour
        )
    }

    /// Whether this building employs workers.
    pub fn has_jobs(self) -> bool {
        self.spec().kind != Kind::Residential && self.spec().places > 0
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
    fn every_model_is_indexed_large_and_has_valid_production_rules() {
        for (index, model) in Model::ALL.into_iter().enumerate() {
            assert_eq!(model.index(), index);
            let spec = model.spec();
            assert!(!spec.facts.is_empty());
            assert!(spec.width >= 24.0 && spec.depth >= 20.0, "{model:?}");
            assert!(spec.places > 0, "{model:?}");
        }
        assert_eq!(Model::Farm.spec().placement, Placement::Fertile);
        assert_eq!(Model::CopperMine.spec().placement, Placement::NearMountain);
        assert_eq!(Model::IronMine.spec().placement, Placement::NearMountain);
        assert_eq!(Model::FishingHarbour.spec().placement, Placement::NearWater);
        assert_eq!(Model::SteelMill.spec().output, Some(Resource::Steel));
    }
}
