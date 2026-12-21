//! Keep doors, memories and new road labels in step with road edits.

use super::{Act, Building, Mind, NEW_FOR, NewRoad, Person, Place, Town, is_new, reaches_a_door};
use crate::graph::{EdgeId, Edit, Graph, SegmentId};
use crate::world::{DT, World};
use hecs::Entity;
use std::collections::{BTreeMap, BTreeSet, HashMap};

impl Town {
    /// Notes the new roads that `edit` built in `graph` at step `tick`, so
    /// that `new_roads` tells how drivers take to them. A road rebuilt or
    /// split is not new: drivers know it, and if it was new, what is in its
    /// place still is. A road that `carries_on` the one built last, a piece
    /// drawn on from it, is part of it.
    pub fn roads_built(&mut self, graph: &Graph, edit: &Edit, tick: u64, carries_on: bool) {
        self.built.retain(|&(_, at)| is_new(at, tick));
        let mut in_place = Vec::new();
        for &road in &edit.removed_segments {
            let mut pieces: Vec<SegmentId> = (graph.segment(road).edges())
                .flat_map(|lane| graph.lanes_in_place_of(lane))
                .map(|lane| graph.edge(lane).segment)
                .collect();
            pieces.sort();
            pieces.dedup();
            for (roads, _) in &mut self.built {
                if roads.contains(&road) {
                    roads.extend(&pieces);
                }
            }
            in_place.extend(pieces);
        }
        let new: Vec<SegmentId> = (edit.added_segments.iter().copied())
            .filter(|road| !in_place.contains(road))
            .collect();
        if self.generated_play() {
            // Exclude the unchanged stretches either side of a new crossing.
            let changed = if new.is_empty() {
                &edit.added_segments
            } else {
                &new
            };
            self.feedback.edit(tick, changed, carries_on);
        }
        if new.is_empty() {
            return;
        }
        match self.built.last_mut().filter(|_| carries_on) {
            Some((roads, at)) => {
                roads.extend(new);
                *at = tick;
            }
            None => self.built.push((new, tick)),
        }
    }

    /// The roads built not long ago that are still there at step `tick`,
    /// and how many drivers have tried each and made it their way.
    pub fn new_roads(&self, graph: &Graph, tick: u64) -> Vec<NewRoad> {
        // Most of the time no road is new: skip the walk over the town.
        if !self.built.iter().any(|&(_, at)| is_new(at, tick)) {
            return Vec::new();
        }
        let mut people = self.entities.query::<&Person>();
        let minds: Vec<&Mind> = people.iter().map(|person| &person.mind).collect();
        let through: Vec<&Mind<usize>> = self.through_minds().collect();
        let mut buildings = self.entities.query::<&Building>();
        let mut doors: BTreeSet<SegmentId> = buildings.iter().map(|b| b.door.segment).collect();
        // Through drivers get on at an open gate.
        if self.gates_open() {
            doors.extend(self.gates.iter().flat_map(|gate| gate.roads(graph)));
        }
        (self.built.iter())
            .filter(|&&(_, at)| is_new(at, tick))
            .filter_map(|(roads, at)| {
                let passes = roads
                    .first()
                    .filter(|_| self.generated_play())
                    .map_or(Default::default(), |road| self.feedback.passes(*road));
                let roads: Vec<SegmentId> = (roads.iter().copied())
                    .filter(|&road| graph.segment_is_live(road))
                    .collect();
                let lanes: Vec<EdgeId> = (roads.iter())
                    .flat_map(|&road| graph.segment(road).edges())
                    .collect();
                let tried = minds.iter().filter(|mind| mind.has_driven(&lanes));
                let uses = tried.clone().filter(|mind| mind.usually_takes(&lanes));
                let through_tried = through.iter().filter(|mind| mind.has_driven(&lanes));
                let through_uses =
                    (through_tried.clone()).filter(|mind| mind.usually_takes(&lanes));
                let age = tick.saturating_sub(*at) as f32 * DT;
                let joined = reaches_a_door(graph, &roads, &doors);
                (!roads.is_empty()).then(|| NewRoad {
                    joined,
                    passes,
                    tried: (tried.count() + through_tried.count()) as u32,
                    uses: (uses.count() + through_uses.count()) as u32,
                    left: 1.0 - age / NEW_FOR,
                    roads,
                })
            })
            .collect()
    }

    /// Hands on what people knew of lanes that were taken away to the lanes
    /// in their place, if there are any: see `Mind::hand_on`.
    /// Only the lanes of `dead`, the roads one change took away, are handed
    /// on, and only to lanes of `born`, the roads that change put in: a
    /// road pulled up and then drawn again is a new road.
    fn hand_on_lanes(&mut self, graph: &Graph, dead: &[SegmentId], born: &[SegmentId]) {
        let in_place: BTreeMap<EdgeId, Vec<EdgeId>> = (dead.iter())
            .flat_map(|&road| graph.segment(road).edges())
            .map(|lane| (lane, graph.lanes_in_place_of(lane)))
            .filter(|(_, lanes)| {
                let born_with = |lane: &EdgeId| born.contains(&graph.edge(*lane).segment);
                !lanes.is_empty() && lanes.iter().all(born_with)
            })
            .collect();
        if in_place.is_empty() {
            return;
        }
        for person in self.entities.query_mut::<&mut Person>() {
            person.mind.hand_on(&in_place);
        }
        self.through_hand_on(&in_place);
        if self.generated_play() {
            self.exposure.hand_on_passes(graph, &in_place);
        }
    }

    /// For each home, how many times as long as alone the drives to work of
    /// those who live there take on average. Only those who have driven to
    /// work count: until then a newcomer's drive would look as quick as
    /// alone.
    pub(super) fn measured_drives(&self) -> HashMap<Entity, f32> {
        let mut drives: HashMap<Entity, (f32, u32)> = HashMap::new();
        for person in self.entities.query::<&Person>().iter() {
            if person.commute_measured() {
                let (sum, count) = drives.entry(person.home).or_default();
                *sum += person.commute;
                *count += 1;
            }
        }
        drives
            .into_iter()
            .map(|(home, (sum, count))| (home, sum / count as f32))
            .collect()
    }

    /// Drivers whose car went off the road, with its road or by the Clear
    /// tool, walk the rest of the way. Through drivers and freight let go of
    /// theirs.
    pub(super) fn cars_gone(&mut self, world: &World) {
        let graph = world.graph();
        let tick = world.tick();
        let mut on_foot: Vec<(Entity, Entity)> = self
            .driving
            .iter()
            .filter(|&(&vehicle, _)| !world.entities().contains(vehicle))
            .map(|(&vehicle, &person)| (vehicle, person))
            .collect();
        on_foot.sort();
        for (vehicle, id) in on_foot {
            self.driving.remove(&vehicle);
            let to = match self
                .entities
                .get::<&Person>(id)
                .map(|person| person.place.clone())
            {
                Ok(Place::Driving(drive)) => drive.to,
                _ => continue,
            };
            self.trip_ended(id, tick, false);
            self.arrive_at(graph, id, to, tick);
        }
        self.buses_gone(world);
        self.through_cars_gone(world);
        self.freight_cars_gone(world);
        self.exposure.forget_vehicles(&self.freight);
    }

    /// Fits the town to roads that have just changed.
    pub(super) fn roads_changed(&mut self, world: &World) {
        let graph = world.graph();
        let tick = world.tick();
        for (dead, born) in world.settled_since(self.road_changes) {
            self.hand_on_lanes(graph, dead, born);
        }
        self.routing.roads_changed();
        self.road_changes = world.road_changes();

        self.cars_gone(world);

        let buildings: Vec<(Entity, Building)> = self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, *building))
            .collect();
        for (id, building) in buildings {
            // Road edits make room for themselves first (see
            // `make_room_for_roads`); this catches any that do not.
            if building.plot().run_over(graph, graph.live_segments()) {
                self.pull_down(graph, id, tick);
            }
        }
        self.reconnect_doors(graph, None);

        // Roads that came or went may be heard, or no longer, from homes.
        self.look_round(graph);
    }

    /// Repair live driveways from older saves. Leave a removed road
    /// alone until its pending edit is processed by the next step.
    pub(crate) fn repair_legacy_doors(&mut self, graph: &Graph) {
        for building in self.entities.query_mut::<&mut Building>() {
            if graph.segment_is_live(building.door.segment) && building.reconnect(graph) {
                self.building_changes += 1;
            }
        }
    }

    /// Preview a single road without cloning the graph on every pointer move.
    pub fn demolition_access_loss(&self, graph: &Graph, road: SegmentId) -> usize {
        if super::sites::access_problem(graph, road).is_some() {
            return 0;
        }
        self.entities
            .query::<&Building>()
            .iter()
            .filter(|building| {
                building.door.segment == road
                    && building.site().replacement(graph, Some(road)).is_none()
            })
            .count()
    }

    /// Count only driveways that cannot reconnect on the map after this cut.
    pub fn lost_access(&self, graph: &Graph, edit: &Edit) -> usize {
        self.entities
            .query::<&Building>()
            .iter()
            .filter(|building| {
                edit.removed_segments.contains(&building.door.segment)
                    && !graph.segment_is_live(building.site().reconnected(graph).door.segment)
            })
            .count()
    }

    pub(super) fn reconnect_doors(&mut self, graph: &Graph, edit: Option<&Edit>) {
        for building in self.entities.query_mut::<&mut Building>() {
            let from = building.site();
            if edit.is_some_and(|edit| !edit.removed_segments.contains(&from.door.segment)) {
                continue;
            }
            if building.reconnect(graph) {
                // A side street stays live on undo, so remember which
                // driveway switched to it even if the plot stayed put.
                if edit.is_some_and(|edit| !edit.added_segments.contains(&building.door.segment)) {
                    self.stroke.push(Act::Moved {
                        from,
                        to: building.site(),
                    });
                }
                self.building_changes += 1;
            }
        }
    }
}

impl Building {
    fn reconnect(&mut self, graph: &Graph) -> bool {
        let to = self.site().reconnected(graph);
        if self.door == to.door {
            return false;
        }
        self.door = to.door;
        self.facing = to.facing;
        true
    }
}
