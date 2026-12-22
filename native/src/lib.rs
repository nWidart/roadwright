//! Swift and Kotlin own a game handle. The web editor is also a Rust
//! library, so the same code prices, snaps, applies and undoes each road.
use sim_wasm::Sim;
use std::sync::{Arc, Mutex};

uniffi::setup_scaffolding!();

mod accounts;
mod areas;
mod buildings;
mod clipboard;
mod environment;
mod help;
mod inspection;
mod junctions;
mod land;
mod layouts;
mod letters;
mod lights;
mod money;
mod overlays;
mod overview;
mod packed;
mod placing;
mod previews;
mod progression;
mod readings;
mod reports;
mod road_edits;
mod roads;
mod scenery;
mod sounds;
mod statistics;
mod street_life;
mod theme;
mod transit;
mod words;
pub use areas::{AreaBorderNotes, AreaMarketNotes, AreaNotes, NotedAreas, area_markets};
pub use buildings::{BuildingChoice, BuildingSite, BuildingTarget, Plot};
pub use clipboard::{ClipboardPreview, ClipboardTarget};
pub use environment::{
    BuildingPotential, FieldGround, FieldMode, FieldPicture, FieldPlace, FieldProposal,
    building_potential, field_covers,
};
pub use help::{HelpEntry, HelpTopic, help_topics};
pub use inspection::{
    BuildingMood, BuildingNotes, BusReach, DrivePace, InspectedRoad, InspectionFrame,
    InspectionRequest, PanelFact, PersonNotes, VehicleTarget,
};
pub use junctions::{
    JunctionEdit, JunctionLane, JunctionPoint, JunctionView, SignalMovement, SignalPhase,
};
pub use land::{LandOffer, LandRelief, LandScout, LandSite, LandSwap, LandWarning};
pub use layouts::{LayoutChoice, LayoutPreview, LayoutRoad, RingPreview, layout_catalogue};
pub use letters::{LetterThanks, ResidentLetter, ResidentMail};
pub use money::{DayNotes, FinanceNotes};
pub use overlays::{
    FreightLayer, FreightLink, FreightMap, FreightState, TrafficLanes, TrafficLayer, park_radius,
};
pub use overview::{GrowthNotes, LastDay, TownGlance, TownVital, TrendPoint};
pub use packed::PackedFloats;
pub use placing::{BuildingRow, ChipTone, PlacingChip, PlacingNotes, PlacingReach};
pub use previews::{
    AffectedBuilding, BuildingEffect, FinishedPlan, PlannedBusLane, PlannedRoad, PlannedSlip,
    PlannedTurn, WidthBar,
};
pub use progression::{
    CommuteSample, DayResult, GoalCard, GoalRow, GoalTone, GuideAction, GuideItem, GuideStep,
    JunctionDelay, LevelReward, LevelUpWindow, Midnight, MissionChallenge, MissionProgress,
    NewBuilding, NewTool, NewUnlock, NextStep, Objective, SatisfactionLoss, SuggestedStreet,
    TownProgress, TripWait,
};
pub use readings::{
    LostTimeRing, MapReading, ReadingKind, ReadingLayer, ReadingTone, RoadNote, RoadNotes,
};
pub use reports::{DayLink, DayNote, DayReport, QueueKind, QueuePeak, RoadRepair, RoadReport};
pub use road_edits::{ChangedRoad, ProjectedTool, RoadEdit, RoadPin, RoadPlan};
pub use roads::options::{StreetOptions, StreetStart};
pub use roads::{RoadChoice, RoadRemoval, road_catalogue};
pub use scenery::{
    Coat, CoatKind, LotLook, Roadside, SceneryVersion, StandingTrees, Texture, lot_look,
};
pub use sounds::{GrownHomes, StreetSound, StreetVoice};
pub use statistics::TownReading;
pub use transit::{
    BusArrivalNotes, BusDraftNotes, BusEdit, BusFigure, BusHour, BusLineNotes, BusLinePage,
    BusMoney, BusMove, BusPeriodSteps, BusProposal, BusQueue, BusReport, BusReportDay, BusResult,
    BusSchedule, BusStopBoard, BusStopNotes, BusTarget, CoverageChange, IdleLine, NewBusLine,
    PeriodNotes, StopPressure,
};
pub use words::{TownFileNotes, town_file_notes};

#[derive(uniffi::Object)]
pub struct Game(Mutex<Session>);

struct Session {
    sim: Sim,
    orbit_enabled: bool,
    history: statistics::History,
    road: Option<sim::catalogue::RoadType>,
    paired: bool,
    next_id: u64,
    draft: Option<Draft>,
    layout: Option<layouts::Placement>,
    clipboard_preview: Option<clipboard::Pending>,
    refusal: String,
    environment: environment::Environment,
    row: Option<placing::Row>,
    raised_traffic: bool,
    verges: scenery::verge::Worn,
    lights: Option<lights::Before>,
}

fn valid_point(x: f32, y: f32, reach: f32) -> bool {
    x.abs() < 1_000_000. && y.abs() < 1_000_000. && (0.1..=100.).contains(&reach)
}

fn removes_building(sim: &Sim) -> bool {
    sim.preview_buildings()
        .as_chunks::<6>()
        .0
        .iter()
        .any(|b| b[5] == 1.)
}

struct Draft {
    id: u64,
    x: f32,
    y: f32,
    reach: f32,
    straight: bool,
    assisted: bool,
}

impl Session {
    /// Keep the reason now. A later preview writes its own in the same place.
    fn note_refusal(&mut self, refused: bool) {
        self.refusal = if refused {
            self.sim.build_note()
        } else {
            String::new()
        };
    }

    /// Before an edit. An open row of buildings ends first, so that undo
    /// takes the two back in order.
    fn cancel(&mut self) {
        self.end_row();
        self.clear_preview();
    }

    /// The town, to change it. An open row of buildings ends first. The
    /// preview stays, for an edit that builds what it shows.
    fn edit(&mut self) -> &mut Sim {
        self.end_row();
        &mut self.sim
    }

    /// Before a preview. It leaves an open row of buildings alone.
    fn clear_preview(&mut self) {
        self.draft = None;
        self.layout = None;
        self.clipboard_preview = None;
        self.sim.road_stop();
        self.sim.set_road_level(0);
        self.sim.set_road_hold(false, false);
        self.sim.set_slip_lane(true);
        self.sim.set_road_bus_lanes(0);
        self.sim.set_road_curve_mode(1);
    }
}

#[derive(uniffi::Record)]
pub struct Status {
    pub midnight: Option<Midnight>,
    pub tick: u64,
    pub mail: Option<ResidentMail>,
    pub level: u32,
    pub people: u32,
    pub vehicles: u32,
    pub budget: i32,
    pub free_build: bool,
    pub clock: String,
    pub can_undo: bool,
    pub can_redo: bool,
    pub buildings: u32,
    /// x, y, heading, paint id and class for each vehicle.
    pub positions: PackedFloats,
    /// Previous x, y, heading and the x and y curve corrections in positions order.
    pub motion: PackedFloats,
    /// Current lights, in junction_controls order.
    pub lamps: PackedFloats,
    /// Previous and current heights in metres, then grade in metres per metre,
    /// in positions order. Empty until the client enables orbit.
    pub orbit: PackedFloats,
    /// Plot and paint IDs for people currently inside buildings. Empty until
    /// the client calls enable_orbit.
    pub parked: Vec<u32>,
    pub targets: Vec<VehicleTarget>,
    /// For each vehicle that is on a raised road: its place in positions, then
    /// its previous and current height in levels. The rest are on the ground.
    /// Empty until the client calls enable_raised_traffic.
    pub raised: PackedFloats,
}

#[derive(uniffi::Record)]
pub struct RampKerb {
    pub road: u32,
    pub level: i32,
    pub points: Vec<f32>,
}

/// Ground geometry and separate raised decks. Heights in the raised arrays
/// are in levels. Multiply by level_height to get metres.
#[derive(uniffi::Record)]
pub struct OrbitMap {
    pub designs: Vec<i32>,
    pub parking_plots: Vec<u32>,
    pub sidewalks: Vec<f32>,
    pub sidewalk_width: f32,
    pub road_ids: Vec<u32>,
    pub road_heights: Vec<f32>,
    pub level_height: f32,
    pub pavement: Vec<f32>,
    pub junctions: Vec<f32>,
    pub markings: Vec<f32>,
    pub bridges: Vec<f32>,
    pub raised: Vec<f32>,
    pub raised_junctions: Vec<f32>,
}

/// The arrays follow the layouts in surfaces.rs and buildings.rs.
#[derive(uniffi::Record)]
pub struct TownMap {
    pub ramp_kerbs: Vec<RampKerb>,
    pub town_pins: String,
    pub terrain: Vec<f32>,
    pub roads: Vec<f32>,
    pub bridges: Vec<f32>,
    pub one_way: Vec<bool>,
    pub levels: Vec<u8>,
    pub lane_width: f32,
    pub surfaces: Vec<f32>,
    pub surface_levels: Vec<u8>,
    pub patches: Vec<f32>,
    pub patch_levels: Vec<u8>,
    pub marking_levels: Vec<u8>,
    pub markings: Vec<f32>,
    pub buildings: Vec<f32>,
    pub trees: Vec<f32>,
    pub tiles: Vec<f32>,
    /// Why the next city level gives no token, in a town that owes some after
    /// a land advance. Empty if it owes none.
    pub land_debt: String,
    pub unlocked: Vec<i32>,
    pub unlockable: Vec<i32>,
    /// The `edits` of the `SceneryVersion` it was made from.
    pub revision: u32,
    /// The `buildings` of the `SceneryVersion` it was made from. The list of
    /// the buildings has that name here.
    pub building_changes: u32,
    pub junctions: Vec<JunctionPoint>,
    pub signs: Vec<f32>,
    pub orbit: Option<OrbitMap>,
}

#[derive(uniffi::Record)]
pub struct StreetTarget {
    pub level: i32,
    pub guides: Vec<f32>,
    pub x: f32,
    pub y: f32,
    pub snapped: bool,
    pub allowed: bool,
    pub note: String,
    /// The bar at a slip road, and what the start would join.
    #[uniffi(default = None)]
    pub finished: Option<FinishedPlan>,
}

#[derive(uniffi::Enum)]
pub enum StreetShape {
    Automatic,
    Straight,
    Follow,
    Bend { x: f32, y: f32 },
}

#[derive(uniffi::Record)]
pub struct StreetPreview {
    pub from_level: i32,
    pub to_level: i32,
    pub flipped: bool,
    pub marks: Vec<f32>,
    pub guides: Vec<f32>,
    pub slips: Vec<Vec<f32>>,
    /// With orbit enabled, each slip touches the traffic start (0) or end (1).
    pub slip_lane_ends: Vec<u8>,
    /// Levels in traffic order, per line point or per pair of path ends.
    pub heights: Vec<f32>,
    pub pin_has_lane: bool,
    pub id: u64,
    pub line: Vec<f32>,
    pub paths: Vec<Vec<f32>>,
    pub snapped: bool,
    pub allowed: bool,
    pub note: String,
    pub cost: i32,
    /// The change in the daily upkeep, in dollars. Zero if it stays the same.
    #[uniffi(default = 0)]
    pub upkeep: i32,
    /// How it will look and what the web says about it. Nothing when there
    /// is no road to draw.
    #[uniffi(default = None)]
    pub finished: Option<FinishedPlan>,
}

impl Game {
    fn with(sim: Sim) -> Self {
        Self(Mutex::new(Session {
            history: statistics::History::new(&sim),
            sim,
            orbit_enabled: false,
            next_id: 0,
            road: Some(sim::catalogue::ROADS[0]),
            paired: false,
            draft: None,
            layout: None,
            clipboard_preview: None,
            refusal: String::new(),
            environment: Default::default(),
            row: None,
            raised_traffic: false,
            verges: Default::default(),
            lights: None,
        }))
    }
}

#[uniffi::export]
impl Game {
    #[uniffi::constructor]
    pub fn new(seed: u32) -> Self {
        Self::with(Sim::made_up(seed))
    }

    /// A fresh regular town on a numbered map, with the web game's rules for
    /// such towns. Pass `generated` when opening its save later.
    #[uniffi::constructor]
    pub fn generated(seed: u32) -> Self {
        let mut sim = Sim::generated(seed);
        sim.set_generated_play(true);
        Self::with(sim)
    }

    /// Whether this town plays by the rules of regular numbered maps. A
    /// scenario or a town with all tools never does.
    pub fn generated_play(&self) -> bool {
        self.0.lock().unwrap().sim.generated_play()
    }

    /// Call before map or advance to include 3D data for this game.
    pub fn enable_orbit(&self) {
        self.0.lock().unwrap().orbit_enabled = true;
    }

    pub fn advance(&self, steps: u16) -> Status {
        let mut state = self.0.lock().unwrap();
        if steps > 0
            && (state.draft.is_some()
                || state.layout.is_some()
                || state.clipboard_preview.is_some())
        {
            // The town runs on under a drag, as on the web: the row stays open.
            state.clear_preview();
        }
        let orbit_enabled = state.orbit_enabled;
        let raised_traffic = state.raised_traffic;
        let Session { sim, history, .. } = &mut *state;
        let mail = letters::Survey::before(sim);
        let mut midnight = None;
        let mut last = sim.last_day_with_upkeep().map(|(day, _)| day.day);
        for _ in 0..steps {
            sim.step();
            if let Some(report) = Midnight::step(sim, last) {
                last = Some(report.result.day);
                midnight = Some(report);
            }
            history.step(sim);
        }
        Status {
            midnight,
            tick: sim.tick(),
            mail: mail.after(sim),
            level: sim.city_level(),
            people: sim.glance()[0] as u32,
            vehicles: sim.vehicle_count() as u32,
            budget: sim.budget(),
            free_build: sim.free_build(),
            clock: sim.clock(),
            can_undo: sim.can_undo(),
            can_redo: sim.can_redo(),
            buildings: sim.building_changes(),
            positions: sim.vehicle_positions().into(),
            motion: sim.vehicle_motion().into(),
            lamps: sim.traffic_lamps().into(),
            parked: if orbit_enabled {
                sim.parked_people()
            } else {
                Vec::new()
            },
            targets: if orbit_enabled {
                sim.vehicle_targets(
                    |id| VehicleTarget::Moving { id },
                    |line, index| VehicleTarget::Bus { line, index },
                )
            } else {
                Vec::new()
            },
            orbit: if orbit_enabled {
                sim.vehicle_orbit().into()
            } else {
                PackedFloats::default()
            },
            raised: if raised_traffic {
                street_life::raised(sim)
            } else {
                PackedFloats::default()
            },
        }
    }

    pub fn map(&self) -> TownMap {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let mut surface_levels = Vec::new();
        let mut patch_levels = Vec::new();
        let mut marking_levels = Vec::new();
        TownMap {
            town_pins: sim.town_pins(),
            roads: sim.roads(),
            bridges: sim.bridges(),
            one_way: sim.one_way_roads(),
            levels: sim.road_end_levels(),
            ramp_kerbs: sim
                .ramp_kerbs()
                .map(|(road, level, points)| RampKerb {
                    road,
                    level,
                    points,
                })
                .collect(),
            lane_width: sim_wasm::lane_width(),
            surfaces: sim.layered_pavement(false, |ends| surface_levels.extend(ends)),
            surface_levels,
            patches: sim.layered_junctions(false, |level| patch_levels.push(level)),
            patch_levels,
            markings: sim.layered_markings(false, |level| marking_levels.push(level)),
            marking_levels,
            terrain: sim.terrain(),
            buildings: sim.buildings(),
            trees: sim.trees(),
            tiles: sim.tile_info(),
            land_debt: land::debt(sim),
            unlocked: sim.unlocked_tiles(),
            unlockable: sim.unlockable_tiles(),
            revision: sim.edit_revision(),
            building_changes: sim.building_changes(),
            signs: sim.road_signs(),
            junctions: sim
                .junction_targets()
                .map(|(node, x, y, level)| JunctionPoint { node, x, y, level })
                .collect(),
            orbit: state.orbit_enabled.then(|| OrbitMap {
                designs: sim.building_designs(),
                parking_plots: sim.parking_plots(),
                sidewalks: sim.sidewalks(),
                sidewalk_width: sim_wasm::pavement(),
                road_ids: sim.road_ids(),
                road_heights: sim.overlay_heights(false),
                level_height: sim.level_height(),
                pavement: sim.pavement(true),
                junctions: sim.junctions_for_view(true),
                markings: sim.markings_for_view(true),
                bridges: sim.bridges_for_view(true),
                raised: sim.raised_pavement(),
                raised_junctions: sim.raised_junctions(),
            }),
        }
    }

    pub fn street_target(&self, x: f32, y: f32, reach: f32) -> Option<StreetTarget> {
        self.aim_street(x, y, reach, StreetOptions::default())
    }

    pub fn preview_street(
        &self,
        start_x: f32,
        start_y: f32,
        x: f32,
        y: f32,
        reach: f32,
        shape: StreetShape,
    ) -> Option<StreetPreview> {
        self.plan_street(
            StreetStart {
                x: start_x,
                y: start_y,
                level: 0,
            },
            x,
            y,
            reach,
            shape,
            StreetOptions::default(),
        )
    }

    pub fn cancel_street(&self) {
        self.0.lock().unwrap().cancel();
    }

    pub fn build_street(&self, id: u64) -> bool {
        let mut state = self.0.lock().unwrap();
        let Some(draft) = state.draft.as_ref().filter(|d| d.id == id) else {
            return false;
        };
        let Draft {
            x,
            y,
            reach,
            straight,
            assisted,
            ..
        } = *draft;
        let Some(speed) = state.speed() else {
            return false;
        };
        let built = (state.edit()).road_click(x, y, reach, assisted, straight, speed);
        state.cancel();
        built
    }

    /// After false, `refusal` says why.
    pub fn undo(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        let done = state.sim.undo();
        let refused = !done && state.sim.can_undo();
        state.note_refusal(refused);
        done
    }

    /// After false, `refusal` says why.
    pub fn redo(&self) -> bool {
        let mut state = self.0.lock().unwrap();
        state.cancel();
        let done = state.sim.redo();
        let refused = !done && state.sim.can_redo();
        state.note_refusal(refused);
        done
    }

    /// Why the last undo or redo did not happen. Empty when it did, or when
    /// there was nothing to take back.
    pub fn refusal(&self) -> String {
        self.0.lock().unwrap().refusal.clone()
    }

    pub fn scenario_name(&self) -> String {
        self.0.lock().unwrap().sim.scenario_name()
    }

    pub fn save(&self) -> Vec<u8> {
        self.0.lock().unwrap().sim.save()
    }

    pub fn designs(&self) -> Vec<i32> {
        self.0.lock().unwrap().sim.building_designs()
    }

    pub fn boarding(&self) -> Vec<u32> {
        self.0.lock().unwrap().sim.boarding_ids()
    }
}

/// The classic Hamlet map, with an optional web scenario.
#[uniffi::export]
pub fn classic_town(scenario: Option<String>) -> Option<Arc<Game>> {
    let sim = match scenario {
        Some(name) => Sim::scenario(&name)?,
        None => Sim::new(),
    };
    Some(Arc::new(Game::with(sim)))
}

/// The save does not say which rules a town plays by. Pass `generated` for a
/// numbered map outside the sandbox, as `generatedPlay` in the web game does.
#[uniffi::export(name = "restore", default(generated = false))]
pub fn restore_town(bytes: Vec<u8>, generated: bool) -> Option<Arc<Game>> {
    let sim = load(&bytes, generated)?;
    Some(Arc::new(Game::with(sim)))
}

/// What the phones get when they leave `generated` out.
#[cfg(test)]
fn restore(bytes: Vec<u8>) -> Option<Arc<Game>> {
    restore_town(bytes, false)
}

fn load(bytes: &[u8], generated: bool) -> Option<Sim> {
    let mut sim = Sim::from_bytes(bytes).ok()?;
    if generated {
        sim.set_generated_play(true);
    }
    Some(sim)
}

#[uniffi::export]
pub fn save_version() -> u32 {
    sim::save::VERSION
}

/// Try the next five seconds on a disposable town before opening the original.
/// Both copies play by the same rules. See `restore_town` for
/// `generated`.
#[uniffi::export(default(generated = false))]
pub fn open_town(
    bytes: Vec<u8>,
    people: u32,
    designs: Vec<i32>,
    boarding: Vec<u32>,
    generated: bool,
) -> Option<Arc<Game>> {
    std::panic::catch_unwind(|| {
        let mut trial = load(&bytes, generated)?;
        if trial.glance()[0] as u32 != people {
            return None;
        }
        for _ in 0..50 {
            trial.step();
        }
        drop(trial);
        let mut sim = load(&bytes, generated)?;
        sim.restore_designs(&designs);
        sim.restore_boarding(&boarding);
        Some(Arc::new(Game::with(sim)))
    })
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod generated_tests;
