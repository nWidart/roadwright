//! Scout map tiles, swap them and help a town that has no site left. The
//! words are those of `app/src/progress/land.ts`. Only numbered towns scout.
use crate::Game;
use crate::words::count;
use serde::Deserialize;
use sim_wasm::Sim;

type Tile = (i32, i32);

#[derive(Clone, Deserialize)]
struct Site {
    model: String,
    point: [f32; 2],
    street: Option<[[f32; 2]; 2]>,
}

#[derive(Deserialize)]
struct Route {
    model: String,
    next: Tile,
    path: Vec<Tile>,
    site: Site,
    permit: bool,
}

/// `Sim::tile_preview`.
#[derive(Deserialize)]
struct Advice {
    nearby: [bool; 3],
    sites: Vec<Site>,
    warning: Option<Route>,
    exchanges: Vec<Tile>,
    debt: u32,
}

/// A place where a building fits. Mark it on the map, with its street.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct LandSite {
    pub model: String,
    pub x: f32,
    pub y: f32,
    /// Two points. Empty if the site is beside an existing street.
    pub street: Vec<f32>,
    /// "needs a street" or "existing street", for the list.
    pub note: String,
    /// The label at the mark on the map.
    pub label: String,
    /// What to say when the map moves to the site.
    pub hint: String,
}

/// A bought tile that can go back in exchange for the scouted one.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LandSwap {
    pub x: i32,
    pub y: i32,
    pub label: String,
}

/// Buying the scouted tile may leave a building in the deck without a site.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LandWarning {
    pub title: String,
    pub text: String,
    /// The tile to look at instead.
    pub x: i32,
    pub y: i32,
    pub button: String,
}

/// A way out for a town whose tokens cannot reach a site.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LandRelief {
    pub title: String,
    pub text: String,
    /// Calls `advance_land` for the scouted tile, then shows `site`.
    pub button: String,
    pub site: LandSite,
}

/// The card of one tile. A text is empty where the web shows none.
#[derive(Debug, Default, PartialEq, uniffi::Record)]
pub struct LandScout {
    pub x: i32,
    pub y: i32,
    /// Pass these two back with a purchase. The card is stale once the town
    /// has changed.
    pub revision: u32,
    pub level: u32,
    pub title: String,
    pub relief: Option<LandRelief>,
    /// "Water · Mountain", under the heading "Nearby terrain".
    pub terrain: String,
    /// Beside the heading "Verified sites".
    pub sites_note: String,
    pub sites: Vec<LandSite>,
    pub warning: Option<LandWarning>,
    /// Under the closed heading "Exchange an empty outer tile".
    pub swaps: Vec<LandSwap>,
    pub tokens: u32,
    pub owed: u32,
    pub balance: String,
    /// The button that calls `buy_tile`. Empty without a token. If there is
    /// a warning, ask for `land_offer` after the purchase.
    pub unlock: String,
}

/// What to show first when the land view opens.
#[derive(Debug, PartialEq, uniffi::Enum)]
#[expect(
    clippy::large_enum_variant,
    reason = "a phone asks for one at a time and gets it as bytes"
)]
pub enum LandOffer {
    /// Open this card.
    Relief { scout: LandScout },
    /// Mark this site.
    Site { site: LandSite },
}

fn name((x, y): Tile) -> String {
    format!("({x}, {y})")
}

fn tokens(n: u32) -> String {
    count(n, "token", "tokens")
}

impl Site {
    fn show(self, locked: bool) -> LandSite {
        let street = self.street.is_some();
        LandSite {
            label: format!(
                "{} · {}",
                self.model,
                if street {
                    "Proposed street in white"
                } else {
                    "Existing street"
                }
            ),
            model: self.model,
            x: self.point[0],
            y: self.point[1],
            street: self.street.iter().flatten().flatten().copied().collect(),
            note: if street {
                "needs a street"
            } else {
                "existing street"
            }
            .into(),
            hint: if locked {
                "Unlock this tile before building."
            } else if street {
                "Build a two-way street along the line, then connect it to town."
            } else {
                "Site beside an existing street."
            }
            .into(),
        }
    }
}

fn relief(route: Route, left: u32) -> LandRelief {
    let text = if route.permit {
        "No regular mine site found on this older map. Allow this mine at one dry site with street access.".into()
    } else {
        let path: Vec<_> = route.path.iter().copied().map(name).collect();
        let spend = if left > 0 {
            format!("Spend {} now. ", tokens(left))
        } else {
            String::new()
        };
        format!(
            "Open {}. {spend}Repay {} from future levels.",
            path.join(" and "),
            tokens((path.len() as u32).saturating_sub(left))
        )
    };
    LandRelief {
        title: format!("{} needs a site", route.model),
        text,
        button: if route.permit {
            "Allow this site"
        } else {
            "Take land advance"
        }
        .into(),
        site: route.site.show(false),
    }
}

fn scout(sim: &Sim, tile: Tile, route: Option<Route>) -> Option<LandScout> {
    let advice: Option<Advice> = serde_json::from_str(&sim.tile_preview(tile.0, tile.1)).ok()?;
    if advice.is_none() && !route.as_ref().is_some_and(|route| route.permit) {
        return None;
    }
    let left = sim.tile_info()[5] as u32;
    let mut card = LandScout {
        x: tile.0,
        y: tile.1,
        revision: sim.edit_revision(),
        level: sim.city_level(),
        title: format!("Tile {}", name(tile)),
        relief: route.map(|route| relief(route, left)),
        tokens: left,
        ..LandScout::default()
    };
    let Some(advice) = advice else {
        return Some(card);
    };
    let near: Vec<_> = ["Water", "Fertile land", "Mountain"]
        .into_iter()
        .zip(advice.nearby)
        .filter_map(|(what, near)| near.then_some(what))
        .collect();
    card.terrain = if near.is_empty() {
        "No resource spotted".into()
    } else {
        near.join(" · ")
    };
    card.sites_note = if advice.sites.is_empty() {
        "None found"
    } else {
        "Select to locate"
    }
    .into();
    card.sites = advice.sites.into_iter().map(|s| s.show(true)).collect();
    card.owed = advice.debt;
    card.balance = format!("{} available", tokens(left));
    if advice.debt > 0 {
        card.balance += &format!(" · {} owed", tokens(advice.debt));
    }
    card.swaps = advice
        .exchanges
        .into_iter()
        .map(|old| LandSwap {
            x: old.0,
            y: old.1,
            label: format!("Swap {} for {}", name(old), name(tile)),
        })
        .collect();
    if left > 0 {
        card.unlock = if advice.warning.is_some() {
            "Unlock anyway · 1 token"
        } else {
            "Unlock tile · 1 token"
        }
        .into();
        card.warning = advice.warning.map(|route| LandWarning {
            title: format!("Keep a route to the {}", route.model.to_lowercase()),
            text: "After this purchase, your tokens may not reach a verified site.".into(),
            x: route.next.0,
            y: route.next.1,
            button: format!("Show tile {}", name(route.next)),
        });
    }
    Some(card)
}

/// What the next levels do for a town that owes tokens. Only the phones say
/// this without a scouted tile, whose card has the count in `balance`.
pub(crate) fn debt(sim: &Sim) -> String {
    match sim.land_debt() {
        0 => String::new(),
        1 => "The next city level repays the token your town owes.".into(),
        owed => format!(
            "The next city levels repay the {} your town owes.",
            tokens(owed)
        ),
    }
}

impl Game {
    /// Make a purchase only while the town still matches its card.
    fn change_land(
        &self,
        revision: u32,
        level: u32,
        change: impl FnOnce(&mut Sim) -> bool,
    ) -> String {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision || state.sim.city_level() != level {
            return "The town changed. Scout the tile again.".into();
        }
        if !change(state.edit()) {
            return "Tile unavailable. Scout the map again.".into();
        }
        state.cancel();
        String::new()
    }
}

#[uniffi::export]
impl Game {
    /// Survey a tile beside the player's land, also without a token. None for
    /// any other tile, and in a town without the rules of numbered maps.
    pub fn scout_tile(&self, x: i32, y: i32) -> Option<LandScout> {
        scout(&self.0.lock().unwrap().sim, (x, y), None)
    }

    pub fn land_offer(&self) -> Option<LandOffer> {
        let sim = &self.0.lock().unwrap().sim;
        let route: Option<Route> = serde_json::from_str(&sim.land_relief()).ok()?;
        if let Some(route) = route {
            let scout = scout(sim, route.next, Some(route))?;
            return Some(LandOffer::Relief { scout });
        }
        let site: Option<Site> = serde_json::from_str(&sim.land_guide()).ok()?;
        site.map(|site| LandOffer::Site {
            site: site.show(false),
        })
    }

    /// Buy the scouted tile with a token. Returns what went wrong, or an empty
    /// text. A level up can put a building in the deck that needs this token
    /// elsewhere, so it makes the card stale too.
    pub fn buy_tile(&self, x: i32, y: i32, revision: u32, level: u32) -> String {
        self.change_land(revision, level, |sim| sim.unlock_tile(x, y))
    }

    /// Take the relief of a scouted tile. Undo does not give it back. Returns
    /// what went wrong, or an empty text.
    pub fn advance_land(&self, x: i32, y: i32, revision: u32, level: u32) -> String {
        self.change_land(revision, level, |sim| sim.advance_land(x, y))
    }

    /// Give back the tile `x`, `y` for the scouted tile. Undo swaps them back.
    /// Returns what went wrong, or an empty text.
    pub fn exchange_tile(
        &self,
        x: i32,
        y: i32,
        scouted_x: i32,
        scouted_y: i32,
        revision: u32,
        level: u32,
    ) -> String {
        self.change_land(revision, level, |sim| {
            sim.exchange_tile(x, y, scouted_x, scouted_y)
        })
    }
}

#[cfg(test)]
mod tests;
