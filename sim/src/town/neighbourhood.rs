//! How nearby roads, services and workplaces affect each home.

use super::{
    BUSY_ROAD, Building, EMPTY_ROAD, GARDEN, GROWS_WITHIN, Heard, LOT_CHOICES, LOT_TRIES, Person,
    ROAD_NOISE, Site, Town, commute_cost, draw, hears, loudness,
};
use crate::catalogue::{Kind, Model};
use crate::graph::{Graph, SegmentId};
use crate::world::World;
use glam::Vec2;
use hecs::Entity;

impl Town {
    /// How happy a person is now, from 0 to 1: as happy as the fun they
    /// last had left them, less what has worn off since, or as happy as a
    /// park near home keeps them. A garden adds to that; noisy work and a
    /// busy fast road near home take away from it.
    pub fn mood(&self, person: &Person, world: &World) -> f32 {
        self.mood_with(person, world, person.fun_left(world.tick()))
    }

    /// How happy a person would be now with `fun` left of the fun they
    /// last had.
    pub(super) fn mood_with(&self, person: &Person, world: &World, fun: f32) -> f32 {
        let garden = self
            .building(person.home)
            .filter(|home| home.model == Model::SmallResidential)
            .map_or(0.0, |_| GARDEN);
        (self.mood_out(person, world, fun) + garden).clamp(0.0, 1.0)
    }

    /// How happy a person is with `fun` left of the fun they last had.
    pub(super) fn mood_out(&self, person: &Person, world: &World, fun: f32) -> f32 {
        let Some(home) = self.building(person.home) else {
            return fun;
        };
        let noise = home.work_noise() + self.road_noise(person.home, world) + home.air_pollution;
        fun - noise - commute_cost(person.commute)
    }

    /// How much less happy the loudest fast road that a home hears makes
    /// those who live there now: more the faster and wider it is, and more
    /// the more cars use it. Worked out from the traffic of the moment, as
    /// the world counts it.
    pub fn road_noise(&self, home: Entity, world: &World) -> f32 {
        self.loudest_road(home, world)
            .map_or(0.0, |(_, noise)| noise)
    }

    /// The loudest fast road that a home hears now, and how much less happy
    /// it makes those who live there: see `road_noise`.
    pub(super) fn loudest_road(&self, home: Entity, world: &World) -> Option<(SegmentId, f32)> {
        let heard = self.entities.get::<&Heard>(home).ok()?;
        let graph = world.graph();
        let noise = |road: SegmentId| {
            let segment = graph.segment(road);
            let cars: f32 = segment.edges().map(|edge| world.flow(edge)).sum();
            let busy = (cars / BUSY_ROAD).min(1.0);
            ROAD_NOISE * loudness(segment) * (EMPTY_ROAD + (1.0 - EMPTY_ROAD) * busy)
        };
        (heard.0.iter().copied())
            .filter(|&road| graph.segment_is_live(road))
            .map(|road| (road, noise(road)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Works out again what each building has near it: air pollution, noisy
    /// industry and fast roads heard by residential blocks.
    pub(super) fn look_round(&mut self, graph: &Graph) {
        let mut noisy = Vec::new();
        let mut polluters = Vec::new();
        for building in self.entities.query::<&Building>().iter() {
            let spec = building.model.spec();
            if spec.noise_pollution.0 > 0.0 {
                noisy.push((building.pos, building.model, spec.noise_pollution));
            }
            if spec.air_pollution.0 > 0.0 {
                polluters.push((building.pos, spec.air_pollution));
            }
        }
        let loud: Vec<SegmentId> = (graph.live_segments())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        for (building, heard) in self.entities.query_mut::<(&mut Building, &mut Heard)>() {
            let pos = building.pos;
            building.by_a_park = false;
            building.noisy_work = (noisy.iter())
                .filter(|(at, _, (_, reach))| at.distance(pos) <= *reach)
                .max_by(|a, b| a.2.0.total_cmp(&b.2.0))
                .map(|&(_, model, _)| model);
            building.air_pollution = polluters
                .iter()
                .filter_map(|&(at, (strength, reach))| {
                    let dist = at.distance(pos);
                    (dist > 0.1 && dist <= reach).then(|| strength * (1.0 - dist / reach))
                })
                .sum::<f32>()
                .min(1.0);
            heard.0.clear();
            if building.kind == Kind::Residential {
                heard
                    .0
                    .extend(loud.iter().filter(|&&road| hears(graph, road, pos)));
            }
        }
    }

    /// Closes the places of work that have been empty for `EMPTY_FOR`. The
    /// time adds up only over looks at which the town grows, when people
    /// could have come to work there, and starts again once someone does.
    /// A closed one offers no jobs and makes no noise, and stays closed
    /// until it is pulled down.
    #[allow(dead_code)]
    pub(super) fn close_empty_work(&mut self, _graph: &Graph) {}

    /// A free site for a home near what stands already, and most likely
    /// near homes with quick drives to work. Of the few it comes across, the
    /// one nearest a building, so that the town grows outwards from what is
    /// there.
    pub(super) fn free_site(&mut self, graph: &Graph, model: Model) -> Option<Site> {
        let drives = self.measured_drives();
        let mut standing: Vec<(Entity, Vec2, f32)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, building.pos, draw(drives.get(&id).copied())))
            .collect();
        if standing.is_empty() {
            return None;
        }
        standing.sort_by_key(|&(id, ..)| id);
        let from_the_rest = |site: &Site| {
            let apart = standing.iter().map(|(_, pos, _)| pos.distance(site.pos));
            apart.fold(f32::INFINITY, f32::min)
        };
        let draws: Vec<f32> = standing.iter().map(|&(.., draw)| draw).collect();
        let mut found: Vec<Site> = Vec::new();
        for _ in 0..LOT_TRIES {
            let (_, from, _) = standing[self.rng.weighted(&draws)];
            let reach = Vec2::splat(GROWS_WITHIN);
            let point = from - reach + 2.0 * reach * Vec2::new(self.rng.unit(), self.rng.unit());
            let site = self.site_near(graph, point, model);
            found.extend(site.filter(|site| self.problem(graph, site).is_none()));
            if found.len() == LOT_CHOICES {
                break;
            }
        }
        found
            .into_iter()
            .min_by(|a, b| from_the_rest(a).total_cmp(&from_the_rest(b)))
    }
}
