//! Place, move and remove buildings, and undo those changes.

use super::sites::{access_problem, no_room, pushed_back, site_with_size};
use super::{
    Act, Building, GAP, Heard, NoSite, Person, Place, Room, Site, Town, hears, loudest, loudness,
};
use crate::catalogue::{Kind, Model};
use crate::graph::{Edit, Graph, SegmentId};
use glam::Vec2;
use hecs::Entity;

impl Town {
    /// Whether a layout would have to move or remove any building.
    pub fn hits_building(&self, graph: &Graph, edit: &Edit) -> bool {
        self.entities.query::<&Building>().iter().any(|building| {
            building
                .plot()
                .run_over(graph, edit.added_segments.iter().copied())
        })
    }

    /// Locate the plot blocking each new road, in the order it was drawn.
    pub fn blocked_roads(&self, graph: &Graph, edit: &Edit) -> Vec<(usize, Vec2)> {
        let mut hits = vec![None; edit.added_segments.len()];
        for building in self.entities.query::<&Building>().iter() {
            let plot = building.plot();
            for (hit, &id) in hits.iter_mut().zip(&edit.added_segments) {
                if hit.is_none() && plot.run_over(graph, std::iter::once(id)) {
                    let line = &graph.segment(id).centre;
                    *hit = Some(line.point_at(line.nearest(plot.pos).0));
                }
            }
        }
        hits.into_iter()
            .enumerate()
            .filter_map(|(i, hit)| Some((i, hit?)))
            .collect()
    }

    /// Where a building of `model` would stand if it were put beside the
    /// road nearest `point`, on the side that `point` is on. It keeps clear
    /// of the junctions at the ends of the road. `None` if no road is near.
    /// Terrain extractors automatically adapt their width and depth to fit
    /// the available terrain if the full footprint does not fit.
    /// The site may still not be free: see `problem`.
    pub fn site_near(&self, graph: &Graph, point: Vec2, model: Model) -> Option<Site> {
        let base = model.size();
        let full = site_with_size(graph, point, model, base)?;
        if !model.is_flexible() || self.problem(graph, &full).is_none() {
            return Some(full);
        }
        // Try progressively smaller width/depth shapes sorted roughly by area
        // so extractors hug tight coastlines, meadows, and mountain edges.
        const SCALES: [(f32, f32); 18] = [
            (1.0, 0.88),
            (0.88, 1.0),
            (0.88, 0.88),
            (1.0, 0.76),
            (0.76, 1.0),
            (0.88, 0.76),
            (0.76, 0.88),
            (1.0, 0.64),
            (0.64, 1.0),
            (0.76, 0.76),
            (0.88, 0.64),
            (0.64, 0.88),
            (1.0, 0.52),
            (0.52, 1.0),
            (0.76, 0.60),
            (0.60, 0.76),
            (0.62, 0.62),
            (0.50, 0.50),
        ];
        for (sw, sd) in SCALES {
            let adapted = Vec2::new((base.x * sw).round(), (base.y * sd).round());
            if let Some(site) = site_with_size(graph, point, model, adapted)
                && self.problem(graph, &site).is_none()
            {
                return Some(site);
            }
        }
        Some(full)
    }

    /// Why a building cannot stand on a site, if it cannot.
    pub fn problem(&self, graph: &Graph, site: &Site) -> Option<NoSite> {
        self.problem_except(graph, site, None)
    }

    fn problem_except(&self, graph: &Graph, site: &Site, ignore: Option<Entity>) -> Option<NoSite> {
        if let Some(problem) = access_problem(graph, site.door.segment) {
            return Some(problem);
        }
        let road = graph.segment(site.door.segment);
        let (from_start, from_end) = graph.setbacks(site.door.segment);
        let margin = site.size.x / 2.0 + 1.0;
        if road.centre.length() - from_start - from_end < 2.0 * margin {
            return Some(NoSite::ShortRoad);
        }
        self.plot_problem(graph, site, ignore)
    }

    fn plot_problem(&self, graph: &Graph, site: &Site, ignore: Option<Entity>) -> Option<NoSite> {
        let plot = site.plot();
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        let others = buildings
            .iter()
            .filter(|(id, _)| Some(*id) != ignore)
            .map(|(_, other)| other.plot());
        no_room(graph, site.model, &plot, others, self.mine_permit(site))
            .or_else(|| self.on_a_gate(&plot).then_some(NoSite::Building))
    }

    /// A copied plot keeps its door on the copied street. If that street
    /// was left out, fit the plot beside a road at the destination.
    pub(crate) fn copied_site(
        &self,
        graph: &Graph,
        mut site: Site,
        road: Option<SegmentId>,
    ) -> Option<Site> {
        if let Some(segment) = road {
            site.door.segment = segment;
            Some(site)
        } else {
            site_with_size(graph, site.pos, site.model, site.size)
        }
    }

    /// Check the whole batch before spending a card or putting anything up.
    pub(crate) fn batch_problem(&self, graph: &Graph, sites: &[Site]) -> Option<NoSite> {
        let mut left = self.deck;
        for (i, site) in sites.iter().enumerate() {
            if self.deck_enabled {
                let count = &mut left[site.model.index()];
                if *count == 0 {
                    return Some(NoSite::NotInDeck);
                }
                *count -= 1;
            }
            if let Some(problem) = self.problem(graph, site) {
                return Some(problem);
            }
            if sites[..i]
                .iter()
                .any(|other| site.plot().crowds(&other.plot(), GAP))
            {
                return Some(NoSite::Building);
            }
        }
        None
    }

    /// Keep the same plot size and leave the building standing until the
    /// player confirms. Only the old plot may overlap the proposed site.
    pub fn relocation(
        &self,
        graph: &Graph,
        id: Entity,
        point: Vec2,
    ) -> Option<(Site, Option<NoSite>)> {
        let building = self.building(id)?;
        let site = site_with_size(graph, point, building.model, building.size)?;
        let problem = if site.pos.distance(building.pos) < 0.1 {
            Some(NoSite::SamePlace)
        } else if self.incoming(id) {
            Some(NoSite::Incoming)
        } else {
            self.problem_except(graph, &site, Some(id))
        };
        Some((site, problem))
    }

    fn incoming(&self, id: Entity) -> bool {
        self.freight.active.values().any(|trip| trip.to == id)
            || self.entities.query::<&Person>().iter().any(|p| {
                matches!(&p.place, Place::Driving(d) if d.to == id)
                    || matches!(p.place, Place::Walking{to,..} if to == id)
                    || matches!(p.place, Place::Bus(r) if r.to == id)
            })
    }

    /// Check the plots as they will stand after any driveway moves in
    /// the same edit. The town may have grown since the roads were built.
    pub fn can_restore_roads(
        &self,
        world: &crate::world::World,
        forward: bool,
        moved: bool,
    ) -> bool {
        let roads = world.restored_roads(forward);
        if roads.is_empty() && !moved {
            return true;
        }
        let history = if forward { &self.undone } else { &self.done };
        let stroke = if moved {
            let Some(stroke) = history.last() else {
                return false;
            };
            stroke.as_slice()
        } else {
            &[]
        };
        let moves: Vec<_> = stroke
            .iter()
            .filter_map(|act| {
                let Act::Moved { from, to } = act else {
                    return None;
                };
                Some(if forward { (from, to) } else { (to, from) })
            })
            .collect();
        let mut plots = Vec::new();
        for building in self.entities.query::<&Building>().iter() {
            let target = moves.iter().find(|(from, _)| from.pos == building.pos);
            let plot = target.map_or_else(|| building.plot(), |(_, to)| to.plot());
            if plot.run_over(world.graph(), roads.iter().copied()) {
                return false;
            }
            if !moves.is_empty() {
                plots.push((plot, target.is_some()));
            }
        }
        plots.iter().enumerate().all(|(i, (plot, moved))| {
            !moved
                || plots
                    .iter()
                    .enumerate()
                    .all(|(j, (other, _))| i == j || !plot.crowds(other, GAP))
        })
    }

    // A town can grow into the old plot between moving and undoing.
    fn can_repeat_move(&self, stroke: &[Act], forward: bool) -> bool {
        let [Act::Relocated { from, to }] = stroke else {
            return true;
        };
        let (from, to) = if forward { (from, to) } else { (to, from) };
        self.standing_at(from).is_some_and(|id| {
            !self.incoming(id)
                && !self
                    .entities
                    .query::<(Entity, &Building)>()
                    .iter()
                    .any(|(other, b)| other != id && to.plot().crowds(&b.plot(), GAP))
        })
    }

    pub fn relocate(&mut self, graph: &Graph, id: Entity, point: Vec2) -> bool {
        let Some((to, None)) = self.relocation(graph, id, point) else {
            return false;
        };
        let from = self.building(id).unwrap().site();
        self.stroke.push(Act::Relocated { from, to });
        self.relocate_to(id, to);
        self.look_round(graph);
        true
    }

    fn relocate_to(&mut self, id: Entity, site: Site) {
        self.move_to(id, site);
        // Keep memories of the roads, but measure trips to the new door afresh.
        for (person_id, person) in self.entities.query_mut::<(Entity, &mut Person)>() {
            person.mind.habits.retain(|&(a, b), _| a != id && b != id);
            person.mind.took.retain(|&(a, b), _| a != id && b != id);
            if let Some(work) = person.work
                && (person.home == id || work == id)
            {
                person.commute = 1.0;
                person.to_work = None;
                person.drove_across_blocks = false;
                self.bus_starts.remove(&person_id);
                self.commutes.remove(&(person_id, work));
                self.before_edit.remove(&(person_id, work));
                self.feedback.forget(person_id, true);
            }
        }
    }

    /// The building that stands at exactly `site`, if one does.
    pub(super) fn standing_at(&self, site: &Site) -> Option<Entity> {
        self.building_at(site.pos)
            .filter(|&id| self.building(id).is_some_and(|found| found.pos == site.pos))
    }

    /// What a change to the roads, which made `graph` as `edit` says, does
    /// to the buildings that the roads it added would run over. Each is
    /// pushed straight back from its road: by as much as its road is now
    /// wider, and further if a new road is still in the way, as far as
    /// `MOST_PUSH`. It comes down only if there is no room there: another
    /// building, a road, water or rock is in the way, or its road is no
    /// longer the one nearest it.
    pub fn make_room(&self, graph: &Graph, edit: &Edit) -> Room {
        let roads = &edit.added_segments;
        if roads.is_empty() {
            return Room::default();
        }
        let mut buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, *building))
            .collect();
        buildings.sort_by_key(|(id, _)| *id);
        let (movers, staying): (Vec<_>, Vec<_>) = buildings
            .into_iter()
            .partition(|(_, building)| building.plot().run_over(graph, roads.iter().copied()));
        let mut room = Room::default();
        for (id, building) in movers {
            let pushed = pushed_back(graph, &building).find(|site| {
                let others = (staying.iter().map(|(_, other)| other.plot()))
                    .chain(room.moved.iter().map(|(_, moved)| moved.plot()));
                no_room(
                    graph,
                    site.model,
                    &site.plot(),
                    others,
                    self.mine_permit(site),
                )
                .is_none()
                    && !self.on_a_gate(&site.plot())
            });
            match pushed {
                Some(site) => room.moved.push((id, site)),
                None => room.removed.push(id),
            }
        }
        let loud: Vec<SegmentId> = (roads.iter().copied())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        if loud.is_empty() {
            return room;
        }
        // A road that went is still in the graph, to look up, so what a home
        // hears now is how loud its roads were. What it would hear is the
        // loudest road still there, the new ones among them, from where it
        // would stand.
        let all_loud: Vec<SegmentId> = (graph.live_segments())
            .filter(|&road| loudness(graph.segment(road)) > 0.0)
            .collect();
        let mut homes = self.entities.query::<(Entity, &Building, &Heard)>();
        let mut noisy: Vec<Entity> = homes
            .iter()
            .filter(|&(id, building, heard)| {
                let moved = room.moved.iter().find(|&&(moved, _)| moved == id);
                let pos = moved.map_or(building.pos, |(_, site)| site.pos);
                building.kind == Kind::Residential
                    && !room.removed.contains(&id)
                    && loud.iter().any(|&road| hears(graph, road, pos))
                    && loudest(graph, &all_loud, pos) > loudest(graph, &heard.0, building.pos)
            })
            .map(|(id, ..)| id)
            .collect();
        noisy.sort();
        room.noisy = noisy;
        room
    }

    /// Makes room for the roads that `edit` added to make `graph`, as
    /// `make_room` works it out, as one stroke. Those who live and work in
    /// a building that moves stay with it. Returns whether any building
    /// moved, changed driveways or came down, in which case it can be
    /// undone. `tick` is the step it is now.
    pub fn make_room_for_roads(&mut self, graph: &Graph, edit: &Edit, tick: u64) -> bool {
        let room = self.make_room(graph, edit);
        for &(id, to) in &room.moved {
            let found = self.building(id).expect("building stands");
            self.stroke.push(Act::Moved {
                from: found.site(),
                to,
            });
            self.move_to(id, to);
        }
        for &id in &room.removed {
            self.remove(graph, id, tick);
        }
        if !edit.removed_segments.is_empty() {
            self.reconnect_doors(graph, Some(edit));
        }
        self.look_round(graph);
        self.end_stroke()
    }

    /// Puts a standing building at another site. Call `look_round` after.
    fn move_to(&mut self, id: Entity, site: Site) {
        self.blocked_exits.remove(&id);
        let building = self
            .entities
            .query_one_mut::<&mut Building>(id)
            .expect("building stands");
        (building.pos, building.facing, building.size, building.door) =
            (site.pos, site.facing, site.size, site.door);
        self.building_changes += 1;
    }

    /// Does an act again, or takes it back.
    fn act(&mut self, graph: &Graph, act: Act, forward: bool, tick: u64) {
        match act {
            Act::Stand { site, put_up } => self.set_standing(graph, site, put_up == forward, tick),
            Act::Moved { from, to } | Act::Relocated { from, to } => {
                let (from, to) = if forward { (from, to) } else { (to, from) };
                if let Some(id) = self.standing_at(&from) {
                    if matches!(act, Act::Relocated { .. }) {
                        self.relocate_to(id, to);
                    } else {
                        self.move_to(id, to);
                    }
                }
            }
        }
    }
    /// Puts up a building by hand, as part of a stroke that `end_stroke`
    /// ends. When the building deck is active, takes 1 copy of `site.model`
    /// from the deck.
    pub fn place(&mut self, graph: &Graph, site: Site) -> Result<Entity, NoSite> {
        if self.deck_enabled && self.deck[site.model.index()] == 0 {
            return Err(NoSite::NotInDeck);
        }
        if let Some(problem) = self.problem(graph, &site) {
            return Err(problem);
        }
        if self.deck_enabled {
            self.deck[site.model.index()] -= 1;
        }
        self.stroke.push(Act::Stand { site, put_up: true });
        Ok(self.put_up(graph, site))
    }

    /// Pulls down a building by hand, as part of a stroke. Those who live
    /// in it leave town, and those who work in it lose their jobs, at step
    /// `tick`. Returns whether there was such a building.
    pub fn remove(&mut self, graph: &Graph, building: Entity, tick: u64) -> bool {
        let Some(found) = self.building(building) else {
            return false;
        };
        self.stroke.push(Act::Stand {
            site: found.site(),
            put_up: false,
        });
        self.pull_down(graph, building, tick);
        true
    }

    /// Ends the stroke of building or pulling down by hand. Returns whether
    /// it changed anything, in which case it can now be undone.
    pub fn end_stroke(&mut self) -> bool {
        if self.stroke.is_empty() {
            return false;
        }
        self.done.push(std::mem::take(&mut self.stroke));
        self.undone.clear();
        true
    }

    /// Takes back the latest stroke: what it put up comes down, and what it
    /// pulled down stands again, empty. Returns whether there was one.
    /// `tick` is the step it is now.
    pub fn undo(&mut self, graph: &Graph, tick: u64) -> bool {
        let Some(stroke) = self.done.pop() else {
            return false;
        };
        if !self.can_repeat_move(&stroke, false) {
            self.done.push(stroke);
            return false;
        }
        for &act in stroke.iter().rev() {
            self.act(graph, act, false, tick);
        }
        self.look_round(graph);
        self.undone.push(stroke);
        true
    }

    /// Does the stroke that was last taken back again.
    pub fn redo(&mut self, graph: &Graph, tick: u64) -> bool {
        let Some(stroke) = self.undone.pop() else {
            return false;
        };
        if !self.can_repeat_move(&stroke, true) {
            self.undone.push(stroke);
            return false;
        }
        for &act in &stroke {
            self.act(graph, act, true, tick);
        }
        self.look_round(graph);
        self.done.push(stroke);
        true
    }

    /// Puts up the building of a site if it is to stand and there is room
    /// for it still, or pulls it down if it is not to stand and it does.
    fn set_standing(&mut self, graph: &Graph, site: Site, standing: bool, tick: u64) {
        match (standing, self.standing_at(&site)) {
            (false, Some(id)) => self.pull_down(graph, id, tick),
            (true, None) => {
                let site = site.reconnected(graph);
                // Undo can put back a building that was already disconnected.
                let problem = if graph.segment_is_live(site.door.segment) {
                    self.problem(graph, &site)
                } else {
                    self.plot_problem(graph, &site, None)
                };
                let has_card = !self.deck_enabled || self.deck[site.model.index()] > 0;
                if has_card && problem.is_none() {
                    if self.deck_enabled {
                        self.deck[site.model.index()] -= 1;
                    }
                    self.put_up(graph, site);
                }
            }
            _ => {}
        }
    }

    pub(super) fn new_building(&self, site: Site) -> Building {
        let spec = site.model.spec();
        Building {
            model: site.model,
            kind: spec.kind,
            pos: site.pos,
            facing: site.facing,
            size: site.size,
            door: site.door,
            places: spec.places,
            taken: 0,
            by_a_park: false,
            noisy_work: None,
            air_pollution: 0.0,
            placed_at_level: self.level,
            has_trip: false,
            empty_for: 0.0,
            stock: Default::default(),
        }
    }

    pub(super) fn put_up(&mut self, graph: &Graph, site: Site) -> Entity {
        self.building_changes += 1;
        let building = self
            .entities
            .spawn((self.new_building(site), Heard(Vec::new())));
        self.look_round(graph);
        building
    }

    /// Takes a building away. When the finite deck is active, returns the
    /// building to the player's deck so it can be relocated freely.
    pub(super) fn pull_down(&mut self, graph: &Graph, id: Entity, tick: u64) {
        let model = self.building(id).map(|b| b.model);
        let people: Vec<(Entity, bool)> = self
            .entities
            .query::<(Entity, &Person)>()
            .iter()
            .filter(|(_, person)| person.home == id || person.work == Some(id))
            .map(|(person_id, person)| (person_id, person.home == id))
            .collect();
        for (person_id, lives_here) in people {
            if lives_here {
                self.leave_town(person_id, tick);
            } else {
                self.quit_job(person_id, tick);
            }
        }
        self.forget_noise(id);
        self.freight.remove_building(id);
        self.production.remove(&id);
        self.blocked_exits.remove(&id);
        self.exposure.forget_vehicles(&self.freight);
        self.entities.despawn(id).expect("building stands");
        if self.deck_enabled
            && let Some(model) = model
        {
            self.deck[model.index()] += 1;
        }
        self.building_changes += 1;
        self.look_round(graph);
    }
}
