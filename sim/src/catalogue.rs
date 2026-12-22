//! What can be built in a city: four groups of large buildings—residential,
//! commercial, offices and production—with terrain placement rules and
//! resource chains; and the kinds of road that the road tool lays.

use glam::Vec2;

use crate::graph::Lanes;

/// What a building is for.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Kind {
    /// Produces workers and shoppers.
    #[serde(rename = "home")]
    Residential,
    /// Consumes workers, shoppers and finished goods.
    #[serde(rename = "shop")]
    Commercial,
    /// Consumes workers (sharp rush hours).
    #[serde(rename = "office")]
    Office,
    /// Extracts raw resources or processes them into finished goods.
    #[serde(rename = "industry")]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
    /// Factories turn any one of their accepted inputs into their output.
    pub fn processes(&self) -> bool {
        self.output.is_some() && !self.inputs.is_empty()
    }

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
    /// Small shops and factories can use any one of their listed inputs.
    pub fn separate_orders(self) -> bool {
        matches!(self, Self::MediumCommercial | Self::LargeCommercial)
    }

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
                facts: &["Needs food, copper goods and steel"],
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

    /// The smaller sizes such a building may get where the full one does not
    /// fit, in the order to try them. None for any other building. The phones
    /// bake a picture of each.
    pub fn smaller_sizes(self) -> impl Iterator<Item = Vec2> {
        // Progressively smaller width/depth shapes sorted roughly by area
        // so extractors hug tight coastlines, meadows, and mountain edges.
        const SCALES: [(f32, f32); 18] = [
            (1.0, 0.88),
            (0.88, 1.0),
            (0.88, 0.88),
            (1.0, 0.76),
            (0.76, 1.0),
            (0.88, 0.76),
            (0.76, 0.88),
            (1.0, 0.64),
            (0.64, 1.0),
            (0.76, 0.76),
            (0.88, 0.64),
            (0.64, 0.88),
            (1.0, 0.52),
            (0.52, 1.0),
            (0.76, 0.60),
            (0.60, 0.76),
            (0.62, 0.62),
            (0.50, 0.50),
        ];
        let base = self.size();
        let scales = if self.is_flexible() { &SCALES[..] } else { &[] };
        scales
            .iter()
            .map(move |(w, d)| Vec2::new((base.x * w).round(), (base.y * d).round()))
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
    /// The roads outside a built-up area.
    Highways,
}

impl RoadGroup {
    /// Every group, in the order the road tool shows them.
    pub const ALL: [RoadGroup; 3] = [RoadGroup::TwoWay, RoadGroup::OneWay, RoadGroup::Highways];

    pub fn name(self) -> &'static str {
        match self {
            RoadGroup::TwoWay => "Two-way",
            RoadGroup::OneWay => "One-way",
            RoadGroup::Highways => "Highways",
        }
    }
}

/// Where a road runs, which says which rules of the road hold on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Area {
    /// In a built-up area. Drivers may use the lane best suited to where
    /// they go (art. 9.4), and a lane that goes faster than the one beside
    /// it is not overtaking (art. 16.2).
    #[default]
    Town,
    /// Outside a built-up area. Drivers keep right (art. 9.3.1) and move
    /// back right after passing (art. 16.6), and in free flow they pass
    /// only on the left (art. 16.3).
    Country,
    /// On a motorway, which is outside a built-up area too. Besides the
    /// rules of the country, nobody turns round on it (art. 21.4.2°), and
    /// those who join it give way to those on it.
    Motorway,
}

impl Area {
    /// Whether this is outside a built-up area.
    pub fn outside_town(self) -> bool {
        self != Area::Town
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
    pub area: Area,
}

/// Town roads are grouped by direction, highways by speed.
/// What unlocks each is in `progress::Unlock::road`.
pub const ROADS: [RoadType; 12] = [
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
    // At the limit outside a built-up area in Wallonia (art. 11).
    highway("Country road", Lanes::two_way(1), 90, Area::Country),
    // Each divided highway can be laid one carriageway at a time or both together.
    highway("Expressway", Lanes::one_way(2), 90, Area::Country),
    highway(
        "Three-lane expressway",
        Lanes::one_way(3),
        90,
        Area::Country,
    ),
    highway("Motorway", Lanes::one_way(2), 120, Area::Motorway),
    highway(
        "Three-lane motorway",
        Lanes::one_way(3),
        120,
        Area::Motorway,
    ),
];

/// Where a road with a speed limit of `speed_limit`, m/s, runs: the area of
/// the kind of road with that limit, or a town for a limit no kind has.
/// No two kinds of road with the same limit run in different areas, so the
/// limit says where any road runs, whatever is done to it later.
pub fn area(speed_limit: f32) -> Area {
    let speed = kmh(speed_limit);
    (ROADS.iter())
        .find(|road| road.speed == speed)
        .map_or(Area::Town, |road| road.area)
}

/// A speed in m/s as the road tool shows it: whole km/h.
pub fn kmh(speed: f32) -> u32 {
    (speed * 3.6).round() as u32
}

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
        area: Area::Town,
    }
}

/// A road of the "Highways" group, in `area`.
const fn highway(name: &'static str, lanes: Lanes, speed: u32, area: Area) -> RoadType {
    RoadType {
        area,
        ..road(name, RoadGroup::Highways, lanes, speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_buildings_that_need_a_kind_of_land_come_in_smaller_sizes() {
        for model in Model::ALL {
            let full = model.size();
            let sizes: Vec<_> = model.smaller_sizes().collect();
            assert_eq!(sizes.is_empty(), !model.is_flexible());
            assert!(
                sizes
                    .iter()
                    .all(|size| size.cmple(full).all() && *size != full)
            );
        }
        let farm: Vec<_> = Model::Farm.smaller_sizes().take(2).collect();
        assert_eq!(farm, [Vec2::new(64., 42.), Vec2::new(56., 48.)]);
    }

    #[test]
    fn roads_come_in_groups_each_kind_once_and_narrowest_first() {
        let mut groups: Vec<RoadGroup> = ROADS.iter().map(|road| road.group).collect();
        groups.dedup();
        assert_eq!(groups, RoadGroup::ALL, "the roads of a group are together");
        for (at, road) in ROADS.iter().enumerate() {
            let one_way = road.lanes.backward == 0;
            if road.group != RoadGroup::Highways {
                assert_eq!(one_way, road.group == RoadGroup::OneWay, "{}", road.name);
            }
            let kind = (road.lanes, road.speed);
            assert!(
                ROADS[..at]
                    .iter()
                    .all(|other| (other.lanes, other.speed) != kind),
                "{}",
                road.name
            );
            if let Some(before) = ROADS[..at].last().filter(|other| other.group == road.group) {
                if before.speed == road.speed || road.group != RoadGroup::Highways {
                    assert!(before.lanes.forward <= road.lanes.forward, "{}", road.name);
                }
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
    fn roads_out_of_town_are_the_only_ones_outside_a_built_up_area() {
        for road in ROADS {
            let outside = road.group == RoadGroup::Highways;
            assert_eq!(road.area.outside_town(), outside, "{}", road.name);
            // The speed limit says where a road runs.
            assert_eq!(area(road.speed as f32 / 3.6), road.area, "{}", road.name);
        }
        let motorway = road_named("Motorway");
        assert_eq!((motorway.area, motorway.speed), (Area::Motorway, 120));
        assert_eq!(motorway.lanes, Lanes::one_way(2));
        let country = road_named("Country road");
        assert_eq!((country.area, country.speed), (Area::Country, 90));
        assert_eq!(country.lanes, Lanes::two_way(1));
        // A limit no kind of road has, as the ring of a roundabout or a
        // road in a test may have, is in town.
        assert_eq!(area(14.0), Area::Town);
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
