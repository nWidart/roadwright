//! The numbers the game is tuned by. They are kept in the JSON files of
//! `tuning/` at the top of the project, one for each page of the admin
//! panel (`app/admin.html`), so that they can be changed without touching
//! the code.
//!
//! - `buildings.json`: how big each building is, how many it holds, how
//!   much it pollutes, the level it first comes at and how often it comes,
//!   and how a level's batch of buildings is put together.
//! - `levels.json`: what each level asks of the town, and what clearing
//!   it pays.
//! - `freight.json`: how fast producers make loads of goods, and how often
//!   the buildings that take them want one.
//!
//! The simulation starts with the files as they were when it was built.
//! The game hands it the files as they are when it starts, and the admin
//! panel hands it the numbers being tried, with `set`. A new game is made
//! with the numbers of the time; a game going on is not made to fit them.
//!
//! The numbers are kept for each thread, as there is one in the browser.
//! That keeps tests apart: a test that changes them changes them only for
//! itself.

use std::cell::RefCell;
use std::collections::BTreeMap;

use garde::Validate;
use serde::Deserialize;

use crate::catalogue::Model;
use crate::progress::Size;

/// The files, as they were when the simulation was built.
const BUILDINGS: &str = include_str!("../../tuning/buildings.json");
const LEVELS: &str = include_str!("../../tuning/levels.json");
const FREIGHT: &str = include_str!("../../tuning/freight.json");

/// Every number the game is tuned by.
#[derive(Clone, Debug, PartialEq)]
pub struct Tuning {
    pub buildings: Buildings,
    pub levels: Levels,
    pub freight: Freight,
}

/// The numbers of `buildings.json`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "BuildingsFile")]
pub struct Buildings {
    /// Each model's numbers, in `Model::ALL` order.
    pub models: [Building; Model::ALL.len()],
    pub sizes: Sizes,
    pub batch: Batch,
}

/// The numbers of one model of building.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Building {
    /// How much of the road it takes up, m.
    #[garde(range(min = 1.0))]
    pub width: f32,
    /// How far back from the road it goes, m.
    #[garde(range(min = 1.0))]
    pub depth: f32,
    /// Residents in a home, or jobs in any other building.
    #[garde(range(min = 1))]
    pub places: u32,
    /// Shoppers that a shop can take at once.
    #[garde(skip)]
    pub shoppers: u32,
    /// Air pollution: strength from 0 to 1, and reach in m.
    #[garde(custom(pollution))]
    pub air: (f32, f32),
    /// Noise, the same way.
    #[garde(custom(pollution))]
    pub noise: (f32, f32),
    /// The level it first comes at.
    #[garde(range(min = 1))]
    pub level: u32,
    /// How its share of a batch changes over the levels.
    #[garde(skip)]
    pub size: Size,
    /// How much more or less often it comes than others of its size.
    #[garde(range(min = 0.0))]
    pub weight: f32,
}

/// How the weight of a size of building changes over the levels since it
/// first comes. Suppliers have none: they never come on their own.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Sizes {
    #[garde(dive)]
    pub small: Curve,
    #[garde(dive)]
    pub medium: Curve,
    #[garde(dive)]
    pub large: Curve,
    #[garde(dive)]
    pub production: Curve,
}

/// A weight that starts at `start`, changes by `step` each level, and
/// changes no more once it gets to `stop`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Curve {
    #[garde(range(min = 0.0))]
    pub start: f32,
    #[garde(range(min = f32::MIN))]
    pub step: f32,
    #[garde(range(min = 0.0))]
    pub stop: f32,
}

/// How a level's batch of buildings is put together.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    /// Places of work in shops and offices that Level 1 hands out.
    #[garde(skip)]
    pub first_jobs: u32,
    /// How many more of them each level hands out than the one before.
    #[garde(skip)]
    pub more_jobs: u32,
    /// The most of them a level hands out.
    #[garde(skip)]
    pub most_jobs: u32,
    /// How they are shared out between shops and offices.
    #[garde(dive)]
    pub job_shares: JobShares,
    /// A level brings the production buildings that are new at it, then
    /// more until it has at least this many, each factory with a building
    /// that supplies it.
    #[garde(skip)]
    pub production_buildings: u32,
    /// A level has homes for at least this many people for each place of
    /// work, and at most `most_people_per_job`.
    #[garde(range(min = 0.1))]
    pub people_per_job: f32,
    #[garde(range(min = self.people_per_job))]
    pub most_people_per_job: f32,
    /// A batch has one of each production building at first, and one more
    /// each this many levels after it comes.
    #[garde(range(min = 1))]
    pub more_production_every: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct JobShares {
    #[garde(range(min = 0.0))]
    pub commercial: f32,
    #[garde(range(min = 0.0))]
    pub office: f32,
}

/// The numbers of `levels.json`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    /// Traffic flow, from 0 to 1, needed up to `easy_levels`, while the
    /// player learns the game, and how much more each level after needs.
    #[garde(range(min = 0.0, max = 1.0))]
    pub first_flow: f32,
    #[garde(skip)]
    pub easy_levels: u32,
    #[garde(range(min = 0.0, max = 1.0))]
    pub more_flow: f32,
    /// Satisfaction, from 0 to 1, needed at Level 1, and how much more
    /// each level after needs.
    #[garde(range(min = 0.0, max = 1.0))]
    pub first_satisfaction: f32,
    #[garde(range(min = 0.0, max = 1.0))]
    pub more_satisfaction: f32,
    /// The most flow or satisfaction any level needs.
    #[garde(range(min = 0.0, max = 1.0))]
    pub most_target: f32,
    /// Money a level pays for each of its places of work.
    #[garde(range(min = 0))]
    pub money_per_job: i32,
}

/// The numbers of `freight.json`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Freight {
    /// Work that goes into one load, in seconds of one worker.
    #[garde(range(min = 1.0))]
    pub work_per_load: f32,
    /// The quickest any producer makes a load, s.
    #[garde(range(min = 1.0))]
    pub quickest_load: f32,
    /// A building wants a load this long after its last one came, s. A
    /// producer sends one anyway if it has sent none for this long, so
    /// that one that shares its buildings with others still trades.
    // Waiting longer would leave the building short before it orders again.
    #[garde(range(min = 0.0, max = self.delivery_fresh))]
    pub want_after: f32,
    /// How long a delivery counts as recent, for the satisfaction of the
    /// buildings at both ends, s.
    #[garde(range(min = 1.0))]
    pub delivery_fresh: f32,
}

impl Freight {
    /// How long a producer with `workers` takes to make a load, s: the
    /// more workers, the quicker. One with none makes nothing.
    pub fn load_time(&self, workers: u32) -> f32 {
        (self.work_per_load / workers.max(1) as f32).max(self.quickest_load)
    }
}

/// `buildings.json` as it is written, with the models by name.
#[derive(Deserialize, Validate)]
#[serde(deny_unknown_fields)]
struct BuildingsFile {
    #[garde(dive)]
    models: BTreeMap<String, Building>,
    #[garde(dive)]
    sizes: Sizes,
    #[garde(dive)]
    batch: Batch,
}

impl TryFrom<BuildingsFile> for Buildings {
    type Error = String;

    fn try_from(mut file: BuildingsFile) -> Result<Self, String> {
        let models = Model::ALL.map(|model| file.models.remove(&model.key()));
        if let Some(name) = file.models.keys().next() {
            return Err(format!("there is no building called {name}"));
        }
        if let Some(at) = models.iter().position(Option::is_none) {
            return Err(format!("{} is missing", Model::ALL[at].key()));
        }
        Ok(Buildings {
            models: models.map(Option::unwrap),
            sizes: file.sizes,
            batch: file.batch,
        })
    }
}

/// The two numbers in a pollution setting have different units.
fn pollution(&(strength, reach): &(f32, f32), _: &()) -> garde::Result {
    if !(0.0..=1.0).contains(&strength) {
        return Err(garde::Error::new("strength must be between 0 and 1"));
    }
    if !(0.0..=f32::MAX).contains(&reach) {
        return Err(garde::Error::new("reach must be at least 0"));
    }
    Ok(())
}

/// Read and check the whole page before changing any live settings.
fn read<T: for<'de> Deserialize<'de> + Validate<Context = ()>>(
    page: &str,
    json: &str,
) -> Result<T, String> {
    let file: T = serde_json::from_str(json).map_err(|error| format!("{page}.json: {error}"))?;
    file.validate().map_err(|errors| {
        let (path, error) = &errors.into_inner()[0];
        format!("{} {error}", path.to_string().replace(['_', '.'], " "))
    })?;
    Ok(file)
}

fn read_buildings(json: &str) -> Result<Buildings, String> {
    read::<BuildingsFile>("buildings", json)?.try_into()
}

impl Default for Tuning {
    /// The files as they were when the simulation was built.
    fn default() -> Self {
        Tuning {
            buildings: read_buildings(BUILDINGS).unwrap_or_else(|error| panic!("{error}")),
            levels: read("levels", LEVELS).unwrap_or_else(|error| panic!("{error}")),
            freight: read("freight", FREIGHT).unwrap_or_else(|error| panic!("{error}")),
        }
    }
}

thread_local! {
    static TUNING: RefCell<Tuning> = RefCell::new(Tuning::default());
}

/// Calls `look` with the numbers the game is tuned by.
pub fn with<R>(look: impl FnOnce(&Tuning) -> R) -> R {
    TUNING.with_borrow(look)
}

/// Tunes the game by `json`, the file of the admin panel's `page`:
/// `buildings`, `levels` or `freight`. Says what is wrong, and changes nothing, if the
/// file does not fit.
pub fn set(page: &str, json: &str) -> Result<(), String> {
    match page {
        "buildings" => {
            let buildings = read_buildings(json)?;
            TUNING.with_borrow_mut(|tuning| tuning.buildings = buildings);
        }
        "levels" => {
            let levels = read(page, json)?;
            TUNING.with_borrow_mut(|tuning| tuning.levels = levels);
        }
        "freight" => {
            let freight = read(page, json)?;
            TUNING.with_borrow_mut(|tuning| tuning.freight = freight);
        }
        _ => return Err(format!("there is no page called {page}")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::level_spec;

    #[test]
    fn the_files_fit_and_name_every_building() {
        assert_eq!(set("buildings", BUILDINGS), Ok(()));
        assert_eq!(set("levels", LEVELS), Ok(()));
        assert_eq!(set("freight", FREIGHT), Ok(()));
    }

    #[test]
    fn a_file_that_does_not_fit_changes_nothing() {
        let before = with(Clone::clone);
        let missing = BUILDINGS.replace("\"steel_mill\"", "\"steel_works\"");
        let error = set("buildings", &missing).unwrap_err();
        assert!(error.contains("steel_works"), "{error}");
        let error = set("levels", &LEVELS.replace("0.88", "1.5")).unwrap_err();
        assert!(error.contains("most target"), "{error}");
        assert!(set("levels", "{").is_err());
        let error = set(
            "freight",
            &FREIGHT.replace("\"want_after\": 72", "\"want_after\": 500"),
        )
        .unwrap_err();
        assert!(error.contains("want after"), "{error}");
        assert!(set("roads", LEVELS).is_err());
        assert_eq!(with(Clone::clone), before);
    }

    #[test]
    fn nested_limits_name_the_bad_setting_and_leave_the_town_alone() {
        let before = with(Clone::clone);
        for (old, new, field) in [
            ("\"width\": 24", "\"width\": 0.9", "small residential width"),
            ("\"air\": [0, 0]", "\"air\": [1.01, 0]", "air strength"),
            ("\"noise\": [0, 0]", "\"noise\": [1, -1]", "noise reach"),
            ("\"step\": -0.1", "\"step\": 1e40", "step"),
            (
                "\"most_people_per_job\": 1.25",
                "\"most_people_per_job\": 1",
                "most people per job",
            ),
            (
                "\"more_production_every\": 5",
                "\"more_production_every\": 0",
                "more production every",
            ),
        ] {
            let error = set("buildings", &BUILDINGS.replacen(old, new, 1)).unwrap_err();
            assert!(error.contains(field), "{error}");
            assert_eq!(with(Clone::clone), before);
        }
        assert!(set("freight", &FREIGHT.replace("72", "180")).is_ok());
    }

    #[test]
    fn the_numbers_set_are_the_ones_the_game_uses() {
        let bigger = BUILDINGS.replace(
            "\"small_residential\": {\"width\": 24, \"depth\": 20, \"places\": 3",
            "\"small_residential\": {\"width\": 30, \"depth\": 20, \"places\": 4",
        );
        set("buildings", &bigger).unwrap();
        let home = Model::SmallResidential.spec();
        assert_eq!((home.width, home.places), (30.0, 4));

        set("levels", &LEVELS.replace("0.6", "0.5")).unwrap();
        assert_eq!(level_spec(1).target_flow, 0.5);

        set(
            "freight",
            &FREIGHT.replace("\"work_per_load\": 120", "\"work_per_load\": 60"),
        )
        .unwrap();
        assert_eq!(with(|tuning| tuning.freight.load_time(3)), 20.0);
    }

    #[test]
    fn a_building_with_no_weight_is_never_handed_out() {
        let before = (1..=20).any(|level| {
            let buildings = level_spec(level).buildings;
            buildings
                .iter()
                .any(|&(model, _)| model == Model::MediumOffice)
        });
        assert!(before);
        let file = BUILDINGS.replace(
            "\"level\": 3, \"size\": \"medium\", \"weight\": 1",
            "\"level\": 3, \"size\": \"medium\", \"weight\": 0",
        );
        set("buildings", &file).unwrap();
        for level in 1..=20 {
            let buildings = level_spec(level).buildings;
            assert!(
                buildings
                    .iter()
                    .all(|&(model, _)| model != Model::MediumOffice),
                "level {level}"
            );
        }
    }
}
