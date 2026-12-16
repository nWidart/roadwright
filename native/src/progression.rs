//! The town sheet asks for one survey while paused. Playback only needs
//! a notice at midnight or when the city level changes.
mod daily;
mod guidance;
use crate::Game;
pub use daily::{DayResult, JunctionDelay, Midnight};
pub use guidance::{NextStep, Objective};
use sim::{progress, town};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct TownProgress {
    pub level: u32,
    pub scenario: String,
    pub clock: String,
    pub people: u32,
    pub happiness: Option<f32>,
    pub budget: i32,
    pub free_build: bool,
    pub mission: Option<MissionProgress>,
    pub last_day: Option<DayResult>,
    pub commute: Option<f32>,
    pub drive_time: Option<f32>,
    pub comparison: String,
    pub slows: f32,
    pub stops: f32,
    pub growth: String,
    pub delays: Vec<JunctionDelay>,
    pub objective: Option<Objective>,
}

#[derive(uniffi::Record)]
pub struct MissionProgress {
    pub unplaced: u32,
    pub completed: u32,
    pub total: u32,
    pub waiting: Vec<TripWait>,
    pub challenge: Option<MissionChallenge>,
    pub flow: Option<f32>,
    pub target_flow: f32,
    pub satisfaction: Option<f32>,
    pub target_satisfaction: f32,
    pub penalties: Vec<SatisfactionLoss>,
    pub hold: f32,
    pub next: LevelReward,
}

#[derive(uniffi::Record)]
pub struct TripWait {
    pub reason: String,
    pub count: u32,
}

#[derive(uniffi::Record)]
pub struct SatisfactionLoss {
    pub reason: String,
    pub impact: f32,
}

#[derive(uniffi::Record)]
pub struct MissionChallenge {
    pub goal: String,
    pub tally: String,
    pub done: bool,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LevelReward {
    pub level: u32,
    pub theme: String,
    pub money: i32,
    pub tile_tokens: u32,
    pub buildings: u32,
    pub unlocks: Vec<String>,
}

impl From<town::LevelUp> for LevelReward {
    fn from(event: town::LevelUp) -> Self {
        Self {
            level: event.new_level,
            theme: progress::next_badge(event.new_level - 1).into(),
            money: event.money_awarded,
            tile_tokens: event.tile_tokens,
            buildings: event.buildings_added,
            // A single unlock can open several roads in the native picker.
            unlocks: crate::road_catalogue()
                .into_iter()
                .filter(|road| road.level == event.new_level)
                .map(|road| road.name)
                .collect(),
        }
    }
}

fn mission(sim: &Sim, status: town::MissionStatus) -> MissionProgress {
    let next = progress::level_spec(status.level + 1);
    MissionProgress {
        unplaced: status.unplaced_count,
        completed: status.completed,
        total: status.total,
        waiting: status
            .waiting
            .into_iter()
            .map(|(reason, count, _)| TripWait {
                reason: reason.into(),
                count,
            })
            .collect(),
        challenge: status.challenge.map(|c| MissionChallenge {
            goal: c.goal.into(),
            tally: if status.measured || status.level == 1 {
                c.tally
            } else {
                "Pending".into()
            },
            done: status.measured && c.done,
        }),
        flow: status.measured.then_some(status.traffic_flow),
        target_flow: status.target_flow,
        // A loss can explain a low score even before the first trip.
        satisfaction: (status.measured || !status.penalties.is_empty())
            .then_some(status.satisfaction),
        target_satisfaction: status.target_satisfaction,
        penalties: status
            .penalties
            .into_iter()
            .map(|p| SatisfactionLoss {
                reason: p.kind.label().into(),
                impact: p.impact,
            })
            .collect(),
        hold: status.hold_progress,
        next: town::LevelUp {
            new_level: next.level,
            money_awarded: if sim.free_build() {
                0
            } else {
                next.money_reward
            },
            tile_tokens: next.tile_tokens,
            buildings_added: next.buildings.iter().map(|(_, n)| n).sum(),
        }
        .into(),
    }
}

#[uniffi::export]
impl Game {
    pub fn progression(&self) -> TownProgress {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let summary = sim.town_summary();
        let delays = daily::delays(sim, 3);
        let status = sim.deck_enabled().then(|| sim.mission_status());
        let objective = status
            .as_ref()
            .map(|m| guidance::objective(sim, m, delays.first()));
        TownProgress {
            level: sim.city_level(),
            scenario: sim.scenario_name(),
            clock: sim.clock(),
            people: summary.people,
            happiness: summary.happiness,
            budget: sim.budget(),
            free_build: sim.free_build(),
            mission: status.map(|m| mission(sim, m)),
            last_day: daily::result(sim),
            commute: summary.commute,
            drive_time: summary.drive_time,
            comparison: sim.commute_change(),
            slows: sim_wasm::growth_slows_at(),
            stops: sim_wasm::growth_stops_at(),
            growth: match summary.growth {
                town::Growth::Growing(rate) => rate.to_string(),
                other => other.to_string(),
            },
            delays,
            objective,
        }
    }

    pub fn unlock_tile(&self, x: i32, y: i32, revision: u32) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision || !state.sim.unlock_tile(x, y) {
            return false;
        }
        state.cancel();
        true
    }

    pub fn take_reward(&self) -> Option<LevelReward> {
        self.0
            .lock()
            .unwrap()
            .sim
            .take_level_reward()
            .map(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Game, restore};
    use sim_wasm::Sim;

    #[test]
    fn highway_unlocks_include_every_new_choice_in_the_native_picker() {
        let next = super::LevelReward::from(sim::town::LevelUp {
            new_level: 3,
            money_awarded: 0,
            tile_tokens: 0,
            buildings_added: 0,
        });
        assert_eq!(next.unlocks, ["Country road", "Expressway"]);
    }

    #[test]
    fn opening_goals_are_live_even_before_the_first_trip() {
        for (scenario, tally) in [("river", "0/6"), ("peak", "0/8"), ("freight", "0/6")] {
            let game = Game::with(Sim::scenario(scenario).unwrap());
            let before = game.save();
            let town = game.progression();
            assert_eq!(town.scenario, scenario);
            assert!(town.happiness.is_none() && town.last_day.is_none());
            let mission = town.mission.unwrap();
            let goal = mission.challenge.unwrap();
            assert_eq!(goal.tally, tally);
            assert!(!goal.done && mission.flow.is_none());
            assert_eq!(mission.completed, 0);
            assert_eq!(mission.next.unlocks, Sim::level_unlock_labels(2));
            assert_eq!(before, game.save());
            assert!(game.take_reward().is_none());
        }
        let game = Game::with(Sim::new());
        let mission = game.progression().mission.unwrap();
        assert!(mission.challenge.unwrap().goal.contains("two blocks"));
        assert_eq!(mission.total, mission.unplaced);
        assert!(mission.satisfaction.is_none());
        game.unlock_tools();
        assert!(game.progression().mission.is_none());
        assert!(game.take_reward().is_none());
    }

    #[test]
    fn free_build_never_promises_or_awards_cash() {
        let mut sim = Sim::scenario("river").unwrap();
        sim.set_free_build(true);
        let game = Game::with(sim);
        let crossing = game
            .preview_street(130., 400., 370., 400., 6., crate::StreetShape::Straight)
            .unwrap();
        assert!(game.build_street(crossing.id));
        let next = game.progression().mission.unwrap().next;
        assert_eq!(next.money, 0);
        game.advance(4000);
        let town = game.progression();
        assert_eq!(town.level, 2);
        assert_eq!(town.last_day.unwrap().earned, 0);
        assert_eq!(game.take_reward().unwrap(), next);
        assert!(game.take_reward().is_none());
        assert!(restore(game.save()).unwrap().take_reward().is_none());
    }
}

#[cfg(test)]
mod daily_tests;
