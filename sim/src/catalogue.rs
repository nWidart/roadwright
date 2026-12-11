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
    /// Lines for tooltips, besides those that `lines` makes from the
    /// numbers.
    pub facts: &'static [&'static str],
}

/// What there is to know about a model that the tuning does not change.
struct Untuned {
    name: &'static str,
    kind: Kind,
    placement: Placement,
    inputs: &'static [Resource],
    output: Option<Resource>,
    facts: &'static [&'static str],
}

impl Spec {
    /// Short lines for tooltips: where it may stand, what it holds and
    /// makes, then its `facts`.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.placement != Placement::DryLand {
            lines.push(format!("{} only", self.placement.label()));
        }
        let places = self.places;
        lines.push(match (self.kind, self.output) {
            (Kind::Residential, _) => format!("{places} residents"),
            (Kind::Commercial, _) => format!("{places} jobs · {} shoppers", self.shoppers),
            (Kind::Office, _) => format!("{places} jobs"),
            (Kind::Production, None) => format!("{places} workers"),
            (Kind::Production, Some(output)) if self.inputs.is_empty() => {
                format!(
                    "{places} workers · produces {}",
                    output.name().to_lowercase()
                )
            }
            (Kind::Production, Some(output)) => {
                let inputs: Vec<&str> = self.inputs.iter().map(|input| input.name()).collect();
                format!(
                    "{places} workers · {} → {}",
                    inputs.join(" or "),
                    output.name()
                )
            }
        });
        lines.extend(self.facts.iter().map(|fact| fact.to_string()));
        lines
    }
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

    /// What there is to know about the model before it is built, with the
    /// numbers it is tuned by: see `tuning`.
    pub fn spec(self) -> Spec {
        let tuned = crate::tuning::with(|tuning| tuning.buildings.models[self.index()]);
        let untuned = self.untuned();
        Spec {
            name: untuned.name,
            kind: untuned.kind,
            placement: untuned.placement,
            width: tuned.width,
            depth: tuned.depth,
            places: tuned.places,
            shoppers: tuned.shoppers,
            inputs: untuned.inputs,
            output: untuned.output,
            air_pollution: tuned.air,
            noise_pollution: tuned.noise,
            facts: untuned.facts,
        }
    }

    /// The name of the model in `tuning/buildings.json`, such as
    /// `small_residential`.
    pub fn key(self) -> String {
        self.untuned().name.to_lowercase().replace(' ', "_")
    }

    /// What does not change with the tuning.
    fn untuned(self) -> Untuned {
        match self {
            Model::SmallResidential => Untuned {
                name: "Small residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Produces commuters and shoppers"],
            },
            Model::MediumResidential => Untuned {
                name: "Medium residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Needs nearby commercial and clean air"],
            },
            Model::LargeResidential => Untuned {
                name: "Large residential",
                kind: Kind::Residential,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Heavy rush-hour traffic source"],
            },
            Model::SmallCommercial => Untuned {
                name: "Small commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                inputs: &[Resource::Food, Resource::Grain, Resource::Fish],
                output: None,
                facts: &["Accepts food, grain or fish"],
            },
            Model::MediumCommercial => Untuned {
                name: "Medium commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                inputs: &[Resource::Food, Resource::CopperGoods],
                output: None,
                facts: &["Needs food and copper goods"],
            },
            Model::LargeCommercial => Untuned {
                name: "Large commercial",
                kind: Kind::Commercial,
                placement: Placement::DryLand,
                inputs: &[Resource::Food, Resource::CopperGoods, Resource::Steel],
                output: None,
                facts: &["Major freight and shopper hub"],
            },
            Model::SmallOffice => Untuned {
                name: "Small office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Needs access to workers"],
            },
            Model::MediumOffice => Untuned {
                name: "Medium office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Sharp rush-hour commuter demand"],
            },
            Model::LargeOffice => Untuned {
                name: "Large office",
                kind: Kind::Office,
                placement: Placement::DryLand,
                inputs: &[],
                output: None,
                facts: &["Massive commuter destination"],
            },
            Model::Farm => Untuned {
                name: "Farm",
                kind: Kind::Production,
                placement: Placement::Fertile,
                inputs: &[],
                output: Some(Resource::Grain),
                facts: &["Sensitive to air pollution"],
            },
            Model::CopperMine => Untuned {
                name: "Copper mine",
                kind: Kind::Production,
                placement: Placement::NearMountain,
                inputs: &[],
                output: Some(Resource::CopperOre),
                facts: &["Air and noise pollution"],
            },
            Model::IronMine => Untuned {
                name: "Iron mine",
                kind: Kind::Production,
                placement: Placement::NearMountain,
                inputs: &[],
                output: Some(Resource::IronOre),
                facts: &["Air and noise pollution"],
            },
            Model::FishingHarbour => Untuned {
                name: "Fishing harbour",
                kind: Kind::Production,
                placement: Placement::NearWater,
                inputs: &[],
                output: Some(Resource::Fish),
                facts: &[],
            },
            Model::FoodFactory => Untuned {
                name: "Food factory",
                kind: Kind::Production,
                placement: Placement::DryLand,
                inputs: &[Resource::Grain, Resource::Fish],
                output: Some(Resource::Food),
                facts: &["Light air and noise pollution"],
            },
            Model::CopperFactory => Untuned {
                name: "Copper factory",
                kind: Kind::Production,
                placement: Placement::DryLand,
                inputs: &[Resource::CopperOre],
                output: Some(Resource::CopperGoods),
                facts: &["Pollutes air and makes noise"],
            },
            Model::SteelMill => Untuned {
                name: "Steel mill",
                kind: Kind::Production,
                placement: Placement::DryLand,
                inputs: &[Resource::IronOre],
                output: Some(Resource::Steel),
                facts: &["Heavy air and noise pollution"],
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
            assert!(spec.lines().len() >= 2, "{model:?}");
            assert!(spec.width >= 24.0 && spec.depth >= 20.0, "{model:?}");
            assert!(spec.places > 0, "{model:?}");
        }
        assert_eq!(Model::Farm.spec().placement, Placement::Fertile);
        assert_eq!(Model::CopperMine.spec().placement, Placement::NearMountain);
        assert_eq!(Model::IronMine.spec().placement, Placement::NearMountain);
        assert_eq!(Model::FishingHarbour.spec().placement, Placement::NearWater);
        assert_eq!(Model::SteelMill.spec().output, Some(Resource::Steel));
    }

    #[test]
    fn tooltip_lines_say_where_a_building_stands_and_what_it_holds_and_makes() {
        let lines = |model: Model| model.spec().lines().join(" · ");
        assert_eq!(
            lines(Model::SmallResidential),
            "3 residents · Produces commuters and shoppers"
        );
        assert_eq!(
            lines(Model::SmallCommercial),
            "3 jobs · 5 shoppers · Accepts food, grain or fish"
        );
        assert_eq!(
            lines(Model::Farm),
            "Green fertile soil only · 3 workers · produces grain · Sensitive to air pollution"
        );
        assert_eq!(
            lines(Model::FishingHarbour),
            "Near water only · 3 workers · produces fish"
        );
        assert_eq!(
            lines(Model::FoodFactory),
            "7 workers · Grain or Fish → Food · Light air and noise pollution"
        );
    }
}
