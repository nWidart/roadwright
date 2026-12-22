//! The window after a level up, as `showLevelUpPopup` in the web game's
//! `progress/deck.ts` fills it.
use super::LevelReward;
use crate::words::{count, dollars};
use crate::{Game, layout_catalogue, road_catalogue};
use sim::progress;
use sim_wasm::Sim;
use std::sync::LazyLock;

/// Tap to place this building. The cards are in the deck already.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct NewBuilding {
    pub model: u32,
    pub count: u32,
    /// "Farm ×2"
    pub title: String,
    /// "Place · Green farmland"
    pub hint: String,
}

/// The choice that a new tool opens. The index is that of its catalogue.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum NewTool {
    Road {
        index: u32,
    },
    Layout {
        index: u32,
    },
    /// Every level above the ground.
    RaisedRoads,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct NewUnlock {
    pub name: String,
    pub tool: NewTool,
}

/// A text is empty where the web shows no button.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LevelUpWindow {
    /// "Level Up!", or "River crossing complete".
    pub kicker: String,
    pub title: String,
    pub money: String,
    /// Opens the map tiles.
    pub expand: String,
    /// Opens the areas.
    pub second_town: String,
    /// Opens the goal card.
    pub goals: String,
    pub buildings: Vec<NewBuilding>,
    pub unlocks: Vec<NewUnlock>,
    /// The web lets a player pick a new tool from the window only at level 2.
    pub pick_tools: bool,
}

/// Where a building goes. See `Sim::model_placement`.
fn placement(model: usize) -> &'static str {
    match sim_wasm::model_placement(model) {
        0 => "Any dry land",
        1 => "Green farmland",
        2 => "Near mountain",
        3 => "Near water",
        _ => "Dry land",
    }
}

/// Everything that a level can open, with its level. The catalogues draw their
/// cards on a map of their own, so read them once. No level changes in a game.
static UNLOCKS: LazyLock<Vec<(u32, NewUnlock)>> = LazyLock::new(all_unlocks);

fn all_unlocks() -> Vec<(u32, NewUnlock)> {
    let unlock = |level, name, tool| (level, NewUnlock { name, tool });
    let roads = road_catalogue().into_iter();
    let roads = roads.map(|r| unlock(r.level, r.name, NewTool::Road { index: r.index }));
    let layouts = layout_catalogue().into_iter();
    let layouts = layouts.map(|l| unlock(l.level, l.name, NewTool::Layout { index: l.index }));
    let raised = progress::Unlock::Elevation.level();
    let raised = unlock(raised, "Raised roads".into(), NewTool::RaisedRoads);
    roads.chain(layouts).chain([raised]).collect()
}

/// Every road, layout and level that opens at `level`, in the order of the
/// web. One unlock of the simulation can open several of them.
pub(crate) fn unlocks(level: u32) -> Vec<NewUnlock> {
    (UNLOCKS.iter())
        .filter(|(at, _)| *at == level)
        .map(|(_, unlock)| unlock.clone())
        .collect()
}

fn scenario(id: &str) -> Option<&'static str> {
    Some(match id {
        "river" => "River crossing",
        "freight" => "Freight district",
        "peak" => "Morning peak",
        _ => return None,
    })
}

fn window(sim: &Sim, reward: &LevelReward, unlocks: Vec<NewUnlock>) -> LevelUpWindow {
    let level = reward.level;
    let scenario = scenario(&sim.scenario_name());
    let expand = reward.tile_tokens > 0 && sim.tile_info()[0] != 0.;
    let plan = || {
        serde_json::from_str::<serde_json::Value>(&sim.area_report())
            .is_ok_and(|areas| areas["plan"].is_string())
    };
    let challenge = sim.mission_status().challenge;
    LevelUpWindow {
        kicker: match scenario.filter(|_| level == 2) {
            Some(name) => format!("{name} complete"),
            None => "Level Up!".into(),
        },
        title: format!("City Level {level}"),
        money: if reward.money > 0 {
            format!("+{}", dollars(reward.money.into()))
        } else {
            String::new()
        },
        expand: if expand {
            format!(
                "Expand map · {}",
                count(reward.tile_tokens, "token", "tokens")
            )
        } else {
            String::new()
        },
        second_town: if expand && level >= 2 && scenario.is_none() && plan() {
            "Plan a second town".into()
        } else {
            String::new()
        },
        goals: format!(
            "Level {level} goals · {}",
            challenge.map_or("Place the new buildings", |c| c.goal)
        ),
        buildings: Sim::level_building_batch(level)
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[model, count]| NewBuilding {
                model,
                count,
                title: format!("{} ×{count}", sim_wasm::model_name(model as usize)),
                hint: format!("Place · {}", placement(model as usize)),
            })
            .collect(),
        unlocks,
        pick_tools: level == 2,
    }
}

#[uniffi::export]
impl Game {
    /// Ask right after `take_reward`, before the clock runs again.
    pub fn level_up_window(&self, reward: LevelReward) -> LevelUpWindow {
        // The first call reads the catalogues, so do it before taking the town.
        let unlocks = unlocks(reward.level);
        window(&self.0.lock().unwrap().sim, &reward, unlocks)
    }

    /// What the next level opens, for the overview. Empty with all tools.
    pub fn next_unlocks(&self) -> Vec<NewUnlock> {
        // Give the town back before the first call reads the catalogues.
        let next = {
            let sim = &self.0.lock().unwrap().sim;
            sim.deck_enabled().then(|| sim.city_level() + 1)
        };
        next.map(unlocks).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StreetShape, classic_town};

    fn names(level: u32) -> Vec<String> {
        unlocks(level).into_iter().map(|u| u.name).collect()
    }

    /// `unlockNames` in the web game, from the same numbers.
    fn web(sim: &Sim, level: u32) -> Vec<String> {
        let opens = |at: u32| at == level;
        let mut names: Vec<_> = (0..sim_wasm::road_type_count())
            .filter(|&road| opens(sim.road_type_unlocks_at(road)))
            .map(sim_wasm::road_type_name)
            .collect();
        let rings = ["Small roundabout", "Roundabout", "Two-lane roundabout"];
        for (shape, name) in rings.into_iter().enumerate() {
            if opens(sim.roundabout_unlocks_at(shape)) {
                names.push(name.into());
            }
        }
        if opens(sim.interchange_unlocks_at()) {
            names.extend(
                [
                    "Diamond",
                    "Cloverleaf",
                    "Partial cloverleaf",
                    "Trumpet",
                    "Diverging diamond",
                ]
                .map(String::from),
            );
        }
        names.extend(opens(sim.elevation_unlocks_at()).then(|| "Raised roads".into()));
        names
    }

    #[test]
    fn each_level_names_every_road_layout_and_bridge_of_the_web() {
        let sim = Sim::new();
        let mut all = 0;
        for level in 2..=20 {
            assert_eq!(names(level), web(&sim, level), "level {level}");
            all += names(level).len();
        }
        assert!(all > 10);
        assert!((2..=20).any(|level| names(level).contains(&"Raised roads".into())));
        assert_eq!(
            classic_town(None).unwrap().next_unlocks(),
            unlocks(2),
            "the overview looks one level ahead"
        );
    }

    #[test]
    fn finishing_a_scenario_names_it_and_leads_to_the_next_steps() {
        let game = classic_town(Some("river".into())).unwrap();
        let bridge = game
            .preview_street(130., 400., 370., 400., 6., StreetShape::Straight)
            .unwrap();
        assert!(game.build_street(bridge.id));
        let before = game.map();
        assert_eq!(game.advance(4000).level, 2);
        // Only the level says that the map has a new token.
        let after = game.map();
        assert_eq!(
            (after.revision, after.building_changes),
            (before.revision, before.building_changes)
        );
        assert_eq!(after.tiles[5], before.tiles[5] + 1.);
        let reward = game.take_reward().unwrap();
        let money = reward.money;
        let batch: Vec<_> = Sim::level_building_batch(2);
        let window = game.level_up_window(reward);
        assert_eq!(window.kicker, "River crossing complete");
        assert_eq!(window.title, "City Level 2");
        assert_eq!(window.money, format!("+{}", dollars(money.into())));
        assert_eq!(window.expand, "Expand map · 1 token");
        assert_eq!(window.second_town, "", "a scenario has one town");
        assert_eq!(window.goals, "Level 2 goals · 40% of workers on time");
        assert_eq!(window.buildings.len(), batch.len() / 2);
        let card = &window.buildings[0];
        assert_eq!((card.model, card.count), (batch[0], batch[1]));
        assert_eq!(
            card.title,
            format!("{} ×{}", sim_wasm::model_name(batch[0] as usize), batch[1])
        );
        assert!(card.hint.starts_with("Place · "));
        assert!(window.pick_tools && !window.unlocks.is_empty());
    }

    #[test]
    fn a_regular_town_can_plan_a_second_one() {
        let reward = |level, money, tile_tokens| LevelReward {
            level,
            theme: String::new(),
            money,
            tile_tokens,
            buildings: 0,
            unlocks: vec![],
        };
        let game = Game::generated(0);
        let state = game.0.lock().unwrap();
        let shown = window(&state.sim, &reward(3, 0, 2), vec![]);
        assert_eq!(shown.kicker, "Level Up!");
        assert_eq!((shown.money.as_str(), shown.pick_tools), ("", false));
        assert_eq!(shown.expand, "Expand map · 2 tokens");
        let plan: serde_json::Value = serde_json::from_str(&state.sim.area_report()).unwrap();
        assert_eq!(
            shown.second_town,
            if plan["plan"].is_null() {
                ""
            } else {
                "Plan a second town"
            }
        );
        let shown = window(&state.sim, &reward(3, 0, 0), vec![]);
        assert!(shown.expand.is_empty() && shown.second_town.is_empty());
        assert_eq!(placement(sim::town::Model::Farm.index()), "Green farmland");
    }
}
