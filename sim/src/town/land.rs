//! Scout sites on demand. Only the advance and its repayment survive a save.
//! All advice is recomputed against the player's current roads and plots.

use super::{Building, Graph, Model, Site, Town, Vec2, World};
use crate::terrain::Tiles;
use serde::Serialize;

mod survey;
use survey::Survey;

type Tile = (i32, i32);

#[derive(Default)]
pub(super) struct Land {
    debt: u32,
    // Keep borrowed tiles in place and prevent another claim after a demolition.
    borrowed: Vec<Tile>,
    claimed: u32,
    legacy: bool,
    permit: Option<(Model, Vec2)>,
}
crate::save::saved!(Land {
    debt,
    borrowed,
    claimed,
    legacy,
    permit
});

impl Land {
    fn left_of(&self, award: u32) -> u32 {
        award.saturating_sub(self.debt)
    }

    pub(super) fn repay(&mut self, award: u32) -> u32 {
        let left = self.left_of(award);
        self.debt -= award - left;
        self.borrowed.clear();
        self.claimed = 0;
        self.permit = None;
        left
    }
}

#[derive(Clone, Serialize)]
pub struct Guide {
    model: &'static str,
    point: [f32; 2],
    street: Option<[[f32; 2]; 2]>,
}

#[derive(Serialize)]
pub struct Advice {
    nearby: [bool; 3],
    sites: Vec<Guide>,
    warning: Option<Route>,
    exchanges: Vec<Tile>,
    debt: u32,
}

#[derive(Serialize)]
pub struct Route {
    model: &'static str,
    next: Tile,
    path: Vec<Tile>,
    site: Guide,
    permit: bool,
    #[serde(skip)]
    kind: Model,
}

impl Town {
    /// Old maps predate the resource screen. Only a tiled finite town can
    /// ever need a legacy permit. The web session still decides its mode.
    pub(crate) fn legacy_land(&mut self, graph: &Graph) {
        self.land.legacy =
            self.deck_enabled && self.scenario.is_none() && graph.terrain().tiles.enabled;
    }

    /// The tile tokens to repay before the next one is for the player.
    pub fn land_debt(&self) -> u32 {
        self.land.debt
    }

    /// Help the player find borrowed land or a permitted plot again after
    /// reloading. Check the frontage again in case a road has moved.
    pub fn land_guide(&self, graph: &Graph) -> Option<Guide> {
        if !self.generated_play() || self.land.claimed == 0 {
            return None;
        }
        let mut survey = Survey::new(self, graph);
        for model in Model::ALL {
            if self.land.claimed & (1 << model.index()) == 0 || self.deck_count(model) == 0 {
                continue;
            }
            if let Some((kind, point)) = self.land.permit
                && kind == model
            {
                let tile = graph.terrain().tiles.tile_at(point);
                if graph.terrain().tiles.contains(point) {
                    return survey.site(tile, model);
                }
            }
            for &tile in &self.land.borrowed {
                if let Some(site) = survey.site(tile, model) {
                    return Some(site);
                }
            }
        }
        None
    }

    pub(super) fn mine_permit(&self, site: &Site) -> bool {
        self.generated_play()
            && self.land.legacy
            && self.deck_count(site.model) > 0
            && self
                .land
                .permit
                .is_some_and(|(model, point)| site.model == model && site.pos.distance(point) <= 6.)
    }

    /// Check the map before a new numeric web session. Early levels give
    /// one token each. A harbour needs a site by level two, copper by four.
    pub(crate) fn viable_land(&self, graph: &Graph) -> bool {
        let mut survey = Survey::new(self, graph);
        let mut tiles = graph.terrain().tiles.clone();
        let mut required = [0; Model::ALL.len()];
        for level in 1..=5 {
            let spec = crate::progress::level_spec(level);
            tiles.tokens += spec.tile_tokens;
            for (model, count) in spec.buildings {
                if !model.is_flexible() {
                    continue;
                }
                let index = if model == Model::IronMine {
                    Model::CopperMine
                } else {
                    model
                }
                .index();
                required[index] += count;
                let count = required[index];
                if let Some(route) = survey.route(&tiles, model, count) {
                    if route.path.len() > tiles.tokens as usize {
                        return false;
                    }
                    tiles.tokens -= route.path.len() as u32;
                    tiles.unlocked.extend(route.path);
                } else if !survey.enough(&tiles, model, count) {
                    return false;
                }
            }
        }
        true
    }

    /// A preview is advisory. Let the player deliberately take the risk.
    pub fn scout(&self, graph: &Graph, tile: Tile) -> Option<Advice> {
        let tiles = &graph.terrain().tiles;
        if !self.generated_play() || !tiles.unlockable().contains(&tile) {
            return None;
        }
        let mut survey = Survey::new(self, graph);
        let mut after = tiles.clone();
        after.unlocked.push(tile);
        after.tokens = after.tokens.saturating_sub(1);
        let warning = survey.shortage(&after).and_then(|(model, count)| {
            survey
                .route(tiles, model, count)
                .filter(|route| route.next != tile)
        });
        let sites = [
            Model::Farm,
            Model::FishingHarbour,
            Model::CopperMine,
            Model::IronMine,
        ]
        .into_iter()
        .filter_map(|m| survey.site(tile, m))
        .collect();
        let exchanges = tiles
            .unlocked
            .iter()
            .copied()
            .filter(|&old| self.can_exchange(graph, old, tile))
            .filter(|old| {
                let mut swap = after.clone();
                swap.tokens = tiles.tokens;
                swap.unlocked.retain(|t| t != old);
                survey.shortage(&swap).is_none()
            })
            .collect();
        Some(Advice {
            nearby: survey.nearby(tile),
            sites,
            warning,
            exchanges,
            debt: self.land.debt,
        })
    }

    /// Offer a specific route only when current tokens cannot cover the deck.
    pub fn relief(&self, graph: &Graph) -> Option<Route> {
        let tiles = &graph.terrain().tiles;
        if !self.generated_play() || !tiles.enabled {
            return None;
        }
        let mut survey = Survey::new(self, graph);
        let (model, count) = survey.shortage(tiles)?;
        if self.land.claimed & (1 << model.index()) != 0 {
            return None;
        }
        if let Some(route) = survey.route(tiles, model, count) {
            return (route.path.len() > tiles.tokens as usize).then_some(route);
        }
        if self.land.legacy && matches!(model, Model::CopperMine | Model::IronMine) {
            return survey.dry_site(tiles, model);
        }
        None
    }

    /// The tokens that the player keeps from a level award, once it has paid
    /// back an advance.
    pub fn tokens_left_of(&self, award: u32) -> u32 {
        if self.generated_play() {
            self.land.left_of(award)
        } else {
            award
        }
    }

    /// Never issue a spendable token. Buy only the verified route, using
    /// saved tokens first, then deduct the shortfall from future awards.
    pub fn advance_land(&mut self, world: &mut World, next: Tile) -> bool {
        let Some(route) = self.relief(world.graph()).filter(|r| r.next == next) else {
            return false;
        };
        let tiles = &mut world.terrain_mut().tiles;
        let paid = tiles.tokens.min(route.path.len() as u32);
        tiles.tokens -= paid;
        self.land.debt += route.path.len() as u32 - paid;
        self.land.claimed |= 1 << route.kind.index();
        self.land.borrowed.extend(&route.path);
        tiles.unlocked.extend(route.path);
        if route.permit {
            self.land.permit = Some((route.kind, Vec2::from_array(route.site.point)));
        }
        true
    }

    fn can_exchange(&self, graph: &Graph, old: Tile, new: Tile) -> bool {
        let tiles = &graph.terrain().tiles;
        if !self.generated_play()
            || old == (0, 0)
            || self.land.borrowed.contains(&old)
            || self
                .land
                .permit
                .is_some_and(|(_, p)| tiles.tile_at(p) == old)
            || !tiles.unlocked.contains(&old)
            || !tiles.unlockable().contains(&new)
        {
            return false;
        }
        let outer = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .iter()
            .any(|&(dx, dy)| !tiles.unlocked.contains(&(old.0 + dx, old.1 + dy)));
        if !outer {
            return false;
        }
        let mut remaining = tiles.clone();
        remaining.unlocked.retain(|&t| t != old);
        if !connected(&remaining) || !remaining.unlockable().contains(&new) {
            return false;
        }
        let (low, high) = tiles.bounds(old.0, old.1);
        // Include the whole kerb and curved pieces crossing the tile with
        // both ends outside. Conservative bounds also protect corner plots.
        let overlaps = |a: Vec2, b: Vec2, margin: f32| {
            (a.min(b) - Vec2::splat(margin)).cmple(high).all()
                && (a.max(b) + Vec2::splat(margin)).cmpge(low).all()
        };
        if graph.live_segments().any(|id| {
            let road = graph.segment(id);
            road.centre
                .points()
                .windows(2)
                .any(|p| overlaps(p[0], p[1], road.lanes().half_width()))
        }) {
            return false;
        }
        !self
            .entities
            .query::<&Building>()
            .iter()
            .any(|b| overlaps(b.pos, b.pos, b.size.length() / 2.))
    }

    /// Exchange is atomic. Recheck occupancy and connectivity even for undo.
    pub fn exchange(&self, world: &mut World, old: Tile, new: Tile) -> bool {
        if !self.can_exchange(world.graph(), old, new) {
            return false;
        }
        let tiles = &mut world.terrain_mut().tiles;
        tiles.unlocked.retain(|&t| t != old);
        tiles.unlocked.push(new);
        true
    }
}

fn connected(tiles: &Tiles) -> bool {
    let mut seen = vec![(0, 0)];
    let mut i = 0;
    while i < seen.len() {
        let (x, y) = seen[i];
        for &(a, b) in &tiles.unlocked {
            if a.abs_diff(x) <= 1 && b.abs_diff(y) <= 1 && !seen.contains(&(a, b)) {
                seen.push((a, b));
            }
        }
        i += 1;
    }
    seen.len() == tiles.unlocked.len()
}

#[cfg(test)]
mod tests;
