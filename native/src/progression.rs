//! The town sheet reads a live survey. Goal actions point into that same town.
mod daily;
mod guidance;
mod guide;
mod level_up;
mod street;
use crate::{DayReport, Game, money, reports};
pub use daily::{DayResult, JunctionDelay, Midnight};
pub use guidance::{NextStep, Objective};
pub use guide::{GoalCard, GoalRow, GoalTone, GuideAction, GuideItem, GuideStep};
pub use level_up::{LevelUpWindow, NewBuilding, NewTool, NewUnlock};
use sim::{progress, town};
use sim_wasm::Sim;
pub use street::SuggestedStreet;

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
    /// The next step in a town without the rules of numbered maps. A
    /// numbered town has its guide in `card` instead.
    pub objective: Option<Objective>,
    /// The goal card with the words of the web game. None with all tools.
    pub card: Option<GoalCard>,
    /// The last day with deliveries and buses. It replaces `last_day`.
    pub day_report: Option<DayReport>,
    /// The line about pay, also before the first midnight.
    pub pay_record: String,
    /// How the town earns money. Empty with free build on.
    pub pay_rules: String,
}

#[derive(uniffi::Record)]
pub struct MissionProgress {
    pub unplaced: u32,
    pub unplaced_model: Option<u32>,
    pub inactive: Option<NextStep>,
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
    pub action: NextStep,
}

#[derive(uniffi::Record)]
pub struct SatisfactionLoss {
    pub reason: String,
    pub impact: f32,
    pub action: Option<NextStep>,
}

#[derive(uniffi::Record)]
pub struct MissionChallenge {
    pub goal: String,
    pub tally: String,
    pub done: bool,
    pub action: Option<NextStep>,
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

/// The model of the first card that is left, as the web picks it.
fn next_card(sim: &Sim) -> Option<u32> {
    let card = sim.deck_counts().iter().position(|&n| n > 0)?;
    Some(card as u32)
}

fn mission(
    sim: &Sim,
    status: town::MissionStatus,
    objective: Option<&Objective>,
    worst: Option<&JunctionDelay>,
) -> MissionProgress {
    let next = progress::level_spec(status.level + 1);
    let worker = sim.river_worker(&status);
    MissionProgress {
        unplaced: status.unplaced_count,
        // Prefer the same card as Next step, even when other models remain.
        unplaced_model: match objective.map(|o| &o.action) {
            Some(&NextStep::Place { model }) => Some(model),
            _ if !status.all_placed => next_card(sim),
            _ => None,
        },
        inactive: status
            .inactive_building
            .map(|at| NextStep::Inspect { x: at.x, y: at.y }),
        completed: status.completed,
        total: status.total,
        waiting: status
            .waiting
            .into_iter()
            .map(|(reason, count, at)| TripWait {
                reason: reason.into(),
                count,
                action: NextStep::Inspect { x: at.x, y: at.y },
            })
            .collect(),
        challenge: status.challenge.map(|c| MissionChallenge {
            goal: c.goal.into(),
            tally: c.tally,
            done: c.done,
            action: match status.level {
                1 if worker.is_some() => worker.map(|id| NextStep::Resident { id }),
                1 if !c.done && sim.scenario_name().is_empty() => {
                    let id = sim.block_commuter();
                    (!id.is_empty()).then_some(NextStep::Resident { id })
                }
                4 if status.measured && !c.done => {
                    worst.map(|j| NextStep::Locate { x: j.x, y: j.y })
                }
                _ => None,
            },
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
                action: p.focus.map(|at| NextStep::Inspect { x: at.x, y: at.y }),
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
            tile_tokens: sim.tokens_left_of(next.tile_tokens),
            buildings_added: next.buildings.iter().map(|(_, n)| n).sum(),
        }
        .into(),
    }
}

#[derive(uniffi::Record)]
pub struct CommuteSample {
    pub count: u32,
    pub before: f32,
    pub after: f32,
    pub faster: u32,
}

#[uniffi::export]
impl Game {
    pub fn commute_sample(&self) -> Option<CommuteSample> {
        let state = self.0.lock().unwrap();
        let (count, before, after, faster) = state.sim.commute_comparison()?;
        Some(CommuteSample {
            count,
            before,
            after,
            faster,
        })
    }

    /// Goes up with every road edit of this visit that commutes are compared
    /// across, and with nothing else. A closed comparison comes back
    /// when this changed, not when its count is 0: the people it matched may
    /// be gone.
    pub fn road_edits(&self) -> u32 {
        self.0.lock().unwrap().sim.road_edits()
    }

    pub fn progression(&self) -> TownProgress {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let summary = sim.town_summary();
        let delays = daily::delays(sim, 3);
        let mut objective = None;
        let mut card = None;
        let mission = sim.deck_enabled().then(|| {
            // One survey, so that the totals, the reasons and the guide agree.
            let status = sim.mission_survey();
            let worst = delays.first();
            card = Some(guide::card(sim, &status, worst));
            if !sim.generated_play() {
                objective = Some(guidance::objective(sim, &status, worst));
            }
            mission(sim, status, objective.as_ref(), worst)
        });
        let day_report = DayReport::read(sim);
        TownProgress {
            level: sim.city_level(),
            scenario: sim.scenario_name(),
            clock: sim.clock(),
            people: summary.people,
            happiness: summary.happiness,
            budget: sim.budget(),
            free_build: sim.free_build(),
            mission,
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
            card,
            pay_record: reports::record(sim, day_report.as_ref()),
            day_report,
            pay_rules: money::pay_rules(sim),
        }
    }

    /// Buy a tile without its scouting card. With a card, use `buy_tile`.
    pub fn unlock_tile(&self, x: i32, y: i32, revision: u32) -> bool {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision {
            return false;
        }
        if !state.edit().unlock_tile(x, y) {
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
    fn goals_keep_the_live_deck_and_the_plot_for_each_reason() {
        use super::NextStep;
        let game = Game::with(Sim::new());
        let start = game.progression().mission.unwrap();
        assert_eq!(start.unplaced_model, Some(0));
        assert!(start.challenge.unwrap().action.is_none());
        assert!(start.inactive.is_none());

        let sim = Sim::scenario("river").unwrap();
        let status = sim.mission_status();
        let game = Game::with(sim);
        let before = game.save();
        let mission = game.progression().mission.unwrap();
        assert!(mission.unplaced_model.is_none());
        assert!(mission.challenge.unwrap().action.is_none());
        let at = status.inactive_building.unwrap();
        assert!(
            matches!(mission.inactive, Some(NextStep::Inspect { x, y }) if (x, y) == (at.x, at.y))
        );
        for (reason, _, at) in status.waiting {
            let item = mission
                .waiting
                .iter()
                .find(|item| item.reason == reason)
                .unwrap();
            assert!(matches!(item.action, NextStep::Inspect { x, y } if (x, y) == (at.x, at.y)));
        }
        for loss in status.penalties {
            let item = mission
                .penalties
                .iter()
                .find(|item| item.reason == loss.kind.label())
                .unwrap();
            let at = loss.focus.unwrap();
            assert!(
                matches!(item.action, Some(NextStep::Inspect { x, y }) if (x, y) == (at.x, at.y))
            );
        }
        assert_eq!(before, game.save());
    }

    #[test]
    fn only_a_measured_unfinished_junction_challenge_has_a_target() {
        let sim = Sim::new();
        let mut status = sim.mission_status();
        status.level = 4;
        let delay = super::JunctionDelay {
            x: 8.,
            y: 9.,
            level: 0.,
            lost: 150.,
        };
        let target = |status: &sim::town::MissionStatus| {
            let objective = super::guidance::objective(&sim, status, Some(&delay));
            super::mission(&sim, status.clone(), Some(&objective), Some(&delay))
                .challenge
                .unwrap()
                .action
        };
        assert!(target(&status).is_none());
        status.measured = true;
        assert!(matches!(
            target(&status),
            Some(super::NextStep::Locate { x: 8., y: 9. })
        ));
        status.challenge.as_mut().unwrap().done = true;
        assert!(target(&status).is_none());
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
