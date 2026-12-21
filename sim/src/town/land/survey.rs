//! Test frontage with the real street planner and building placement rules.
//! The scratch graph never goes back to the player. A sample can prove a
//! site works, but an empty sample is not proof the terrain is unusable.

use super::{Graph, Guide, Model, Route, Tile, Tiles, Town, Vec2};
use crate::editor::{self, Anchor, Options};
use crate::graph::Lanes;
use crate::terrain::{MOUNTAIN_REACH, WATER_REACH};
use crate::town::{NoSite, sites::no_room};
use std::collections::{BTreeMap, VecDeque};

pub(super) struct Survey<'a> {
    town: &'a Town,
    graph: Graph,
    sites: BTreeMap<(Tile, usize, u32), Vec<Guide>>,
}

impl<'a> Survey<'a> {
    pub fn new(town: &'a Town, graph: &Graph) -> Self {
        Self {
            town,
            graph: graph.clone(),
            sites: BTreeMap::new(),
        }
    }

    pub fn nearby(&self, tile: Tile) -> [bool; 3] {
        let terrain = self.graph.terrain();
        let (low, high) = terrain.tiles.bounds(tile.0, tile.1);
        let near = |p: Vec2, reach: f32| p.distance(p.clamp(low, high)) <= reach;
        let blobs = |list: &[crate::terrain::Blob], reach: f32| {
            list.iter()
                .any(|b| near(b.centre, reach) || b.outline().into_iter().any(|p| near(p, reach)))
        };
        [
            blobs(&terrain.lakes, WATER_REACH)
                || terrain
                    .rivers
                    .iter()
                    .any(|r| r.line.iter().any(|&p| near(p, WATER_REACH + r.width / 2.))),
            blobs(&terrain.fertile, 0.),
            blobs(&terrain.mountains, MOUNTAIN_REACH),
        ]
    }

    fn plots(&mut self, tile: Tile, model: Model, count: u32) -> &[Guide] {
        let count = count.max(self.town.deck_count(model)).max(1);
        let key = (tile, model.index(), count);
        if !self.sites.contains_key(&key) {
            let sites = self.find(tile, model, count, false);
            self.sites.insert(key, sites);
        }
        &self.sites[&key]
    }

    pub fn site(&mut self, tile: Tile, model: Model) -> Option<Guide> {
        self.plots(tile, model, 1).first().cloned()
    }

    pub fn enough(&mut self, tiles: &Tiles, model: Model, count: u32) -> bool {
        let mut left = count;
        for &tile in &tiles.unlocked {
            left = left.saturating_sub(self.plots(tile, model, count).len() as u32);
            if left == 0 {
                return true;
            }
        }
        false
    }

    pub fn shortage(&mut self, tiles: &Tiles) -> Option<(Model, u32)> {
        let mut planned = tiles.clone();
        for model in Model::ALL {
            if !model.is_flexible() {
                continue;
            }
            let mut count = self.town.deck_count(model);
            if count == 0 {
                continue;
            }
            // Iron and copper have the same footprint and cannot both use
            // the same plot. Reserve enough mine sites for the whole batch.
            if model == Model::IronMine {
                count += self.town.deck_count(Model::CopperMine);
            }
            if self.enough(&planned, model, count) {
                continue;
            }
            let Some(route) = self.route(&planned, model, count) else {
                return Some((model, count));
            };
            if route.path.len() > planned.tokens as usize {
                return Some((model, count));
            }
            planned.tokens -= route.path.len() as u32;
            planned.unlocked.extend(route.path);
        }
        None
    }

    pub fn route(&mut self, tiles: &Tiles, model: Model, count: u32) -> Option<Route> {
        let mut planned = tiles.clone();
        let mut route = None;
        while !self.enough(&planned, model, count) {
            let leg = self.nearest(&planned, model)?;
            planned.unlocked.extend(&leg.path);
            route.get_or_insert(leg);
        }
        let mut route = route?;
        route.path = planned.unlocked.split_off(tiles.unlocked.len());
        Some(route)
    }

    // Same eight neighbours as a normal purchase. Include intermediate
    // tiles only if there really is a site at the end of the route.
    fn nearest(&mut self, tiles: &Tiles, model: Model) -> Option<Route> {
        let mut seen = tiles.unlocked.clone();
        let mut queue = VecDeque::from([Vec::<Tile>::new()]);
        while let Some(path) = queue.pop_front() {
            let mut here = tiles.clone();
            here.unlocked.extend(&path);
            for tile in here.unlockable() {
                if seen.contains(&tile) {
                    continue;
                }
                seen.push(tile);
                let mut path = path.clone();
                path.push(tile);
                if let Some(site) = self.site(tile, model) {
                    return Some(Route {
                        model: model.spec().name,
                        next: path[0],
                        path,
                        site,
                        permit: false,
                        kind: model,
                    });
                }
                queue.push_back(path);
            }
        }
        None
    }

    pub fn dry_site(&mut self, tiles: &Tiles, model: Model) -> Option<Route> {
        let site = tiles
            .unlocked
            .iter()
            .flat_map(|&tile| self.find(tile, model, 1, true))
            .collect::<Vec<_>>()
            .into_iter()
            .min_by(|a, b| self.distance(a).total_cmp(&self.distance(b)))?;
        Some(Route {
            model: model.spec().name,
            next: tiles.tile_at(Vec2::from_array(site.point)),
            path: vec![],
            site,
            permit: true,
            kind: model,
        })
    }

    fn distance(&self, site: &Guide) -> f32 {
        let terrain = self.graph.terrain();
        let p = Vec2::from_array(site.point);
        if terrain.mountains.is_empty() {
            p.distance(terrain.tiles.origin)
        } else {
            terrain.mountain_distance(p)
        }
    }

    fn find(&mut self, tile: Tile, model: Model, count: u32, permit: bool) -> Vec<Guide> {
        let graph = &mut self.graph;
        let tiles = &mut graph.terrain_mut().tiles;
        let original = tiles.unlocked.len();
        if !tiles.unlocked.contains(&tile) {
            tiles.unlocked.push(tile);
        }
        let (low, high) = tiles.bounds(tile.0, tile.1);
        let terrain = graph.terrain();
        let size = model.size().max_element();
        let potential = |p: Vec2| match model {
            Model::Farm => terrain.is_fertile_point(p),
            Model::FishingHarbour => terrain.water_distance(p) <= WATER_REACH + size,
            _ => {
                permit
                    || self
                        .town
                        .land
                        .permit
                        .is_some_and(|(m, q)| m == model && p.distance(q) <= size)
                    || terrain.mountain_distance(p) <= MOUNTAIN_REACH + size
            }
        };
        let mut candidates = Vec::new();
        // Existing streets first, including narrow sites that fit only an
        // adapted footprint. Ignore elevated and motorway access as usual.
        for id in graph.live_segments() {
            let road = &graph.segment(id).centre;
            for step in 0..=(road.length() / 12.) as usize {
                let along = step as f32 * 12.;
                for side in [-16., 16.] {
                    let p = road.point_at(along) + road.direction_at(along).perp() * side;
                    if terrain.tiles.tile_at(p) == tile && potential(p) {
                        candidates.push((p, true));
                    }
                }
            }
        }
        let centre = (low + high) * 0.5;
        let n = ((high.x - low.x) / 40.).ceil().clamp(1., 32.) as i32;
        for y in 0..n {
            for x in 0..n {
                let p = low
                    + (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * (high - low) / n as f32;
                if potential(p) {
                    candidates.push((p, false));
                }
            }
        }
        let rank = |p: Vec2| {
            if permit && !terrain.mountains.is_empty() {
                terrain.mountain_distance(p)
            } else {
                centre.distance_squared(p)
            }
        };
        candidates.sort_by(|(a, existing), (b, other)| {
            other
                .cmp(existing)
                .then_with(|| rank(*a).total_cmp(&rank(*b)))
        });
        let mut found = Vec::new();
        for (p, existing) in candidates {
            if found
                .iter()
                .any(|g: &Guide| p.distance(Vec2::from_array(g.point)) < 150.)
            {
                continue;
            }
            let check = |graph: &Graph, street: Option<[[f32; 2]; 2]>| {
                let site = self.town.site_near(graph, p, model)?;
                if street.is_some() && site.pos.distance(p) > model.size().y * 0.5 {
                    return None;
                }
                let problem = self.town.problem(graph, &site);
                if permit && problem == Some(NoSite::NeedsMountain) {
                    let mut buildings = self.town.entities.query::<&super::Building>();
                    if no_room(
                        graph,
                        model,
                        &site.plot(),
                        buildings.iter().map(|b| b.plot()),
                        true,
                    )
                    .is_some()
                        || self.town.on_a_gate(&site.plot())
                    {
                        return None;
                    }
                } else if problem.is_some() {
                    return None;
                }
                let tiles = &graph.terrain().tiles;
                // A route may be planned for an exchange. Do not rely on an
                // adjoining plot or road that could be returned in that swap.
                let margin = Vec2::splat(site.size.max_element() * 0.5);
                if tiles.tile_at(site.pos - margin) != tile
                    || tiles.tile_at(site.pos + margin) != tile
                {
                    return None;
                }
                Some(Guide {
                    model: model.spec().name,
                    point: site.pos.to_array(),
                    street,
                })
            };
            let site = if existing {
                check(graph, None)
            } else {
                [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y]
                    .into_iter()
                    .find_map(|axis| {
                        let kerb = p + axis.perp() * (model.size().y * 0.5 + 6.);
                        let [a, b] = [kerb - axis * 48., kerb + axis * 48.];
                        let tiles = &graph.terrain().tiles;
                        if tiles.tile_at(a) != tile
                            || tiles.tile_at(b) != tile
                            || graph.nearest_segment(kerb, 52.).is_some()
                        {
                            return None;
                        }
                        let options = Options {
                            reach: 4.,
                            assist: false,
                            straight: true,
                            lanes: Lanes::two_way(1),
                            level: 0,
                            flipped: false,
                            slip_lane: false,
                            hold: None,
                        };
                        let plan = editor::plan(graph, Anchor::Free(a), None, b, options);
                        if plan.problem.is_some()
                            || !plan.end.is_free()
                            || !plan.crossings.is_empty()
                        {
                            return None;
                        }
                        let (edit, _) = editor::build(graph, &plan, crate::maps::DEMO_STREET_SPEED);
                        let site = if self.town.hits_building(graph, &edit) {
                            None
                        } else {
                            check(graph, Some([a.to_array(), b.to_array()]))
                        };
                        graph.revert(&edit);
                        site
                    })
            };
            if let Some(site) = site {
                found.push(site);
                if found.len() >= count as usize {
                    break;
                }
            }
        }
        graph.terrain_mut().tiles.unlocked.truncate(original);
        found
    }
}
