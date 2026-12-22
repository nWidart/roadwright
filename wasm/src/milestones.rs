//! Report town growth, unlocks, missions and tile ownership.

use super::{Sim, road_unlocks_at};
use hecs::Entity;
use sim::catalogue::{Area, ROADS};
use sim::graph::Lanes;
use sim::town::{Growth, Person};
use sim::{progress, town};
use wasm_bindgen::prelude::wasm_bindgen;

// Native callers can read the same values without decoding the web card.
impl Sim {
    pub fn commute_comparison(&self) -> Option<(u32, f32, f32, u32)> {
        self.town.comparison()
    }

    /// Goes up with every road edit of this visit that commutes are compared
    /// across, and with nothing else.
    pub fn road_edits(&self) -> u32 {
        self.town.road_edits()
    }

    pub fn town_summary(&self) -> town::Summary {
        self.town.summary(&self.world)
    }

    pub fn mission_status(&self) -> town::MissionStatus {
        self.town.mission_status(&self.world)
    }

    /// The status with the details that only the mission card shows. Keep the
    /// plot colours of this visit, so the map does not survey the town again.
    pub fn mission_survey(&self) -> town::MissionStatus {
        let mut effects = Vec::new();
        let status = self.town.mission_survey(&self.world, Some(&mut effects));
        self.effects
            .replace(Some((self.world.tick(), self.edit_revision, effects)));
        status
    }

    /// The tile tokens that the player keeps from a level award.
    pub fn tokens_left_of(&self, award: u32) -> u32 {
        self.town.tokens_left_of(award)
    }

    pub fn take_level_reward(&mut self) -> Option<town::LevelUp> {
        self.town.take_level_up()
    }

    pub fn last_day_with_upkeep(&self) -> Option<(sim::budget::Day, u32)> {
        let budget = self.world.budget();
        Some((budget.last_day()?, budget.last_upkeep()))
    }
}

#[derive(serde::Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub(super) struct MissionCard {
    numbers: [f32; 16],
    badge: &'static str,
    worker: Option<String>,
    shift_hint: Option<(String, [f32; 2])>,
    journey: Option<town::Journey>,
    shops: Vec<town::ShopOrder>,
    challenge: Option<town::Challenge>,
    waiting: Vec<(&'static str, u32, f32, f32)>,
    penalties: Vec<f32>,
}

#[wasm_bindgen]
impl Sim {
    /// The day and the time of day, as on a clock that moves ten minutes at
    /// a time: the day is short, and single minutes would only flicker.
    pub fn clock(&self) -> String {
        let summary = self.town.summary(&self.world);
        let ten_minutes = town::DAY / 144.0;
        let shown = (summary.clock / ten_minutes).floor() * ten_minutes;
        format!("Day {}, {}", summary.day, town::time(shown))
    }

    /// The town in a line: how many live and work there, how happy they are,
    /// and whether it is growing.
    pub fn town_status(&self) -> String {
        let summary = self.town.summary(&self.world);
        let happy = summary.happiness.map_or(String::new(), |happiness| {
            format!(" · {:.0}% happy", happiness * 100.0)
        });
        let mut moves = String::new();
        if summary.moved_out > 0 {
            moves += &format!(" · {} moved out, bored, in the last day", summary.moved_out);
        }
        if summary.changed_job > 0 {
            moves += &format!(
                " · {} changed job for a quicker drive in the last day",
                summary.changed_job
            );
        }
        format!(
            "{} people · {} of {} jobs filled{happy}{moves} · {}",
            summary.people, summary.workers, summary.jobs, summary.growth
        )
    }

    /// How fast people move to town and why, as a short sum. Empty while
    /// the town is not growing.
    pub fn growth_sum(&self) -> String {
        match self.town.growth() {
            Growth::Growing(rate) => rate.to_string(),
            _ => String::new(),
        }
    }

    /// The number of people at which a road in town with `forward` and
    /// `backward` lanes unlocks, or 0 if it can be built from the start.
    pub fn road_unlocks_at(&self, forward: u8, backward: u8) -> u32 {
        let lanes = Lanes {
            forward,
            backward,
            added: 0,
            bus: [false; 2],
        };
        road_unlocks_at(lanes, Area::Town)
    }

    /// The number of people at which a kind of road unlocks, by its number
    /// in `road_type_name`, or 0 if it can be built from the start.
    pub fn road_type_unlocks_at(&self, road: usize) -> u32 {
        ROADS
            .get(road)
            .map_or(0, |road| road_unlocks_at(road.lanes, road.area))
    }

    /// Building models are governed by the player's deck, not a population gate.
    pub fn model_unlocks_at(&self, _model: usize) -> u32 {
        0
    }

    /// Summary progress vector kept compatible with the page glance.
    pub fn progress(&self) -> Vec<f32> {
        let mut numbers = self.glance();
        numbers.insert(3, self.town.traffic_flow(&self.world));
        numbers
    }

    /// The town's readings for the page, -1 where there is none yet. The
    /// glance does not need the lane survey the mission card already ran.
    pub fn glance(&self) -> Vec<f32> {
        let summary = self.town.summary(&self.world);
        let level = self.town.level();
        let next = if level >= progress::last_unlock_level() {
            0.0
        } else {
            (level + 1) as f32
        };
        vec![
            summary.people as f32,
            level as f32,
            next,
            summary.commute.unwrap_or(-1.0),
            summary.drive_time.unwrap_or(-1.0),
            summary.happiness.unwrap_or(-1.0),
            f32::from(u8::from(matches!(summary.growth, Growth::Growing(_)))),
            summary.workers as f32,
            summary.jobs as f32,
            summary.moved_out as f32,
            summary.changed_job as f32,
        ]
    }

    /// Unlocks every road tool, disables the finite deck and opens all map tiles.
    pub fn unlock_everything(&mut self) {
        self.edit_revision += 1;
        self.town.unlock_everything();
        self.world.terrain_mut().tiles.unlock_all();
    }

    /// What the next city level unlocks, by name.
    pub fn next_unlocks(&self) -> Vec<String> {
        let spec = progress::level_spec(self.town.level() + 1);
        spec.unlocks
            .iter()
            .map(|unlock| unlock.name().to_string())
            .collect()
    }

    /// Current 1-based City Level.
    pub fn city_level(&self) -> u32 {
        self.town.level()
    }

    /// Remaining unplaced building counts in `Model::ALL` order.
    pub fn deck_counts(&self) -> Vec<u32> {
        self.town.deck().to_vec()
    }

    pub fn generated_play(&self) -> bool {
        self.town.generated_play()
    }

    pub fn set_generated_play(&mut self, generated: bool) {
        self.town.set_generated_play(generated);
        self.edit_revision += 1;
    }

    /// Whether the finite building deck is active.
    pub fn deck_enabled(&self) -> bool {
        self.town.deck_enabled()
    }

    /// Enables or disables the finite building deck.
    pub fn set_deck_enabled(&mut self, enabled: bool) {
        self.edit_revision += 1;
        self.town.set_deck_enabled(enabled);
    }

    pub fn delivery_count(&self) -> u32 {
        self.town.deliveries()
    }

    /// A worker whose home and job can count for the two-block commute.
    pub fn block_commuter(&self) -> String {
        self.town
            .entities()
            .query::<(Entity, &Person)>()
            .iter()
            .find(|(_, person)| self.town.job_across_blocks(person).is_some())
            .map_or_else(String::new, |(id, _)| id.to_bits().get().to_string())
    }

    #[cfg(feature = "replay")]
    pub fn progression_sample(&self) -> String {
        self.town.progression_sample(&self.world)
    }

    #[cfg(feature = "replay")]
    pub fn sample_private_drives(&mut self) {
        self.town.replay.drives = Some(Vec::new());
    }

    #[cfg(feature = "replay")]
    pub fn take_replay_counts(&mut self) -> String {
        serde_json::to_string(&std::mem::take(&mut self.town.replay)).unwrap()
    }

    pub fn first_resident(&self) -> String {
        self.town
            .entities()
            .query::<(Entity, &Person)>()
            .iter()
            .min_by_key(|(id, _)| *id)
            .map_or_else(String::new, |(id, p)| {
                format!("{}|{}", id.to_bits().get(), p.name())
            })
    }

    /// Copy only observations from the synthetic town that supplied this save.
    #[cfg(feature = "replay")]
    pub fn replay_baseline(&mut self, source: &Sim) {
        self.town.replay_baseline(&source.town, self.world.tick());
    }

    pub fn road_report(&self) -> String {
        if !self.generated_play() {
            return String::new();
        }
        let graph = self.world.graph();
        serde_json::json!({
            "repair":self.town.repair(),
            "recent":self.town.recent_repair(self.world.tick()),
            "peak":self.town.rush(graph),
            "original":self.town.original_rush(graph),
            "loads":self.town.last_loads(),
        })
        .to_string()
    }

    pub fn commute_change(&self) -> String {
        if self.generated_play() {
            let Some(r) = self.town.repair() else {
                return String::new();
            };
            if r.matched == 0 {
                return "Waiting for the same people to make the same commute again.".into();
            }
            return format!(
                "{} repeat commutes · {} faster · average {:.1} s → {:.1} s",
                r.matched, r.faster, r.before, r.after
            );
        }
        self.commute_comparison().map_or_else(String::new, |(n, old, new, faster)| {
            format!("Since the road edit · {n} repeat commuters · {old:.1} s → {new:.1} s · {faster} faster")
        })
    }

    /// Live Mission Card numbers:
    /// `[level, all_placed, unplaced_count, placed_count, all_new_active,
    ///   has_inactive, inactive_x, inactive_y, target_flow, traffic_flow,
    ///   target_satisfaction, satisfaction, hold_progress, completed, total, measured]`.
    pub fn mission_numbers(&self) -> Vec<f32> {
        let status = self.town.mission_status(&self.world);
        mission_numbers(&status).to_vec()
    }

    /// The UI reads one survey so the totals, reasons and pins agree.
    pub fn mission_card(&self) -> String {
        let status = self.mission_survey();
        let card = MissionCard {
            numbers: mission_numbers(&status),
            badge: status.next_badge,
            penalties: mission_penalties(&status),
            worker: self.river_worker(&status),
            shift_hint: status.shift_hint,
            journey: status.journey,
            shops: status.shops,
            challenge: status.challenge,
            waiting: status
                .waiting
                .into_iter()
                .map(|(why, count, at)| (why, count, at.x, at.y))
                .collect(),
        };
        // Keep the original JSON key order and full precision of f32 values as JS numbers.
        serde_json::to_value(card).unwrap().to_string()
    }

    /// Badge name shown in the top-right corner of the Mission Card.
    pub fn mission_badge(&self) -> String {
        progress::next_badge(self.town.level()).to_string()
    }

    /// Itemized satisfaction penalties, worst first: 5 floats each
    /// `[code, impact, has_focus, focus_x, focus_y]`.
    pub fn mission_penalties(&self) -> Vec<f32> {
        let status = self.town.mission_status(&self.world);
        mission_penalties(&status)
    }

    /// Consumes the latest level-up notice, if any:
    /// `[new_level, money_awarded, tile_tokens, buildings_added]`.
    pub fn take_level_up(&mut self) -> Vec<f32> {
        self.take_level_reward().map_or_else(Vec::new, |lu| {
            vec![
                lu.new_level as f32,
                lu.money_awarded as f32,
                lu.tile_tokens as f32,
                lu.buildings_added as f32,
            ]
        })
    }

    /// Building batch awarded on reaching `level`: `[model_index, count, ...]`.
    pub fn level_building_batch(level: u32) -> Vec<u32> {
        sim::progress::level_spec(level)
            .buildings
            .iter()
            .flat_map(|&(model, count)| [model.index() as u32, count])
            .collect()
    }

    /// What `level` asks and pays: `[target_flow, target_satisfaction,
    /// money_reward, tile_tokens]`.
    pub fn level_numbers(level: u32) -> Vec<f32> {
        let spec = sim::progress::level_spec(level);
        vec![
            spec.target_flow,
            spec.target_satisfaction,
            spec.money_reward as f32,
            spec.tile_tokens as f32,
        ]
    }

    /// Names of road/feature unlocks granted on reaching `level`.
    pub fn level_unlock_labels(level: u32) -> Vec<String> {
        sim::progress::level_spec(level)
            .unlocks
            .iter()
            .map(|unlock| unlock.name().to_string())
            .collect()
    }

    /// Map tile grid info: `[enabled, origin_x, origin_y, size, radius, tokens]`.
    pub fn tile_info(&self) -> Vec<f32> {
        let t = &self.world.graph().terrain().tiles;
        vec![
            f32::from(u8::from(t.enabled)),
            t.origin.x,
            t.origin.y,
            t.size,
            t.radius as f32,
            t.tokens as f32,
        ]
    }

    /// Coordinates `[tx, ty, ...]` of all unlocked map tiles.
    pub fn unlocked_tiles(&self) -> Vec<i32> {
        self.world
            .graph()
            .terrain()
            .tiles
            .unlocked
            .iter()
            .flat_map(|&(tx, ty)| [tx, ty])
            .collect()
    }

    /// Coordinates `[tx, ty, ...]` of all locked adjacent tiles that can be unlocked.
    pub fn unlockable_tiles(&self) -> Vec<i32> {
        self.world
            .graph()
            .terrain()
            .tiles
            .unlockable()
            .into_iter()
            .flat_map(|(tx, ty)| [tx, ty])
            .collect()
    }

    /// Availability depends on current buildings and roads. Never keep
    /// survey results across an edit.
    pub fn tile_preview(&self, x: i32, y: i32) -> String {
        serde_json::to_string(&self.town.scout(self.world.graph(), (x, y))).unwrap()
    }

    pub fn land_guide(&self) -> String {
        serde_json::to_string(&self.town.land_guide(self.world.graph())).unwrap()
    }

    pub fn land_relief(&self) -> String {
        serde_json::to_string(&self.town.relief(self.world.graph())).unwrap()
    }

    pub fn advance_land(&mut self, x: i32, y: i32) -> bool {
        if !self.town.advance_land(&mut self.world, (x, y)) {
            return false;
        }
        self.edit_revision += 1;
        true
    }

    pub fn exchange_tile(&mut self, x: i32, y: i32, tx: i32, ty: i32) -> bool {
        let (old, new) = ((x, y), (tx, ty));
        if !self.town.exchange(&mut self.world, old, new) {
            return false;
        }
        self.record(super::Change::Exchange { old, new });
        true
    }

    /// Spends one tile unlock token to unlock adjacent tile `(tx, ty)`.
    pub fn unlock_tile(&mut self, tx: i32, ty: i32) -> bool {
        self.edit_revision += 1;
        self.world.terrain_mut().tiles.unlock(tx, ty)
    }
}

fn mission_numbers(status: &town::MissionStatus) -> [f32; 16] {
    let (has_in, ix, iy) = match status.inactive_building {
        Some(pos) => (1.0, pos.x, pos.y),
        None => (0.0, 0.0, 0.0),
    };
    [
        status.level as f32,
        f32::from(u8::from(status.all_placed)),
        status.unplaced_count as f32,
        status.placed_count as f32,
        f32::from(u8::from(status.all_new_active)),
        has_in,
        ix,
        iy,
        status.target_flow,
        status.traffic_flow,
        status.target_satisfaction,
        status.satisfaction,
        status.hold_progress,
        status.completed as f32,
        status.total as f32,
        u8::from(status.measured) as f32,
    ]
}

fn mission_penalties(status: &town::MissionStatus) -> Vec<f32> {
    status
        .penalties
        .iter()
        .flat_map(|p| {
            let (has, x, y) = match p.focus {
                Some(pos) => (1.0, pos.x, pos.y),
                None => (0.0, 0.0, 0.0),
            };
            [p.kind.code() as f32, p.impact, has, x, y]
        })
        .collect()
}
