//! Keep the plot in place and the driveway on the same road.

use super::*;
use crate::curve::Bezier;
use crate::route::Reach;

const AMBIGUOUS: &str = "Another road would be as close or closer to a driveway.";
// The same tolerance used to tell roads apart by a gate.
const AS_NEAR: f32 = 0.05;

impl Town {
    pub(crate) fn frontages(
        &self,
        old: &Graph,
        graph: &Graph,
        roads: &[(SegmentId, Bezier)],
        saved: &BTreeMap<Entity, Door>,
    ) -> Result<BTreeMap<Entity, Door>, &'static str> {
        let changed = || roads.iter().map(|&(road, _)| road);
        let mut doors = BTreeMap::new();
        let mut buildings = self.entities.query::<(Entity, &Building)>();
        for (id, b) in buildings.iter() {
            if b.plot().run_over(graph, changed()) {
                return Err("Keep the new road clear of buildings.");
            }
            let road = b.door.segment;
            if !graph.segment_is_live(road) {
                continue;
            }
            let line = &graph.segment(road).centre;
            let moved = changed().any(|r| r == road);
            if !moved {
                let reach = b.pos.distance(line.point_at(b.door.along)) + AS_NEAR;
                if changed().any(|other| {
                    graph
                        .segment(other)
                        .centre
                        .nearest_within(b.pos, reach)
                        .is_some()
                        && old
                            .segment(other)
                            .centre
                            .nearest_within(b.pos, reach)
                            .is_none()
                }) {
                    return Err(AMBIGUOUS);
                }
                // A bend can change the space a junction takes from
                // another arm without changing that arm's centre line.
                if old.setbacks(road) == graph.setbacks(road) {
                    continue;
                }
            }
            let mut door = b.door;
            if let Some(&known) = saved.get(&id) {
                door = known;
            } else if moved {
                let (along, distance) = line.nearest(b.pos);
                if distance > door_reach(b.model)
                    || (line.point_at(along) - b.pos).dot(b.facing) <= 0.
                {
                    return Err("Keep the road within reach of each driveway.");
                }
                if graph.live_segments().any(|other| {
                    other != road
                        && graph
                            .segment(other)
                            .centre
                            .nearest_within(b.pos, distance + AS_NEAR)
                            .is_some()
                }) {
                    return Err(AMBIGUOUS);
                }
                door.along = along;
            }
            let margin = b.size.x / 2. + 1.;
            let (start, end) = graph.setbacks(road);
            if !saved.contains_key(&id)
                && (door.along < start + margin || door.along > line.length() - end - margin)
            {
                return Err("Leave more room between a driveway and the junction.");
            }
            doors.insert(id, door);
        }

        // All turns still exist. Only trips along a single street can
        // lose their route, if two doors swap order or get too close.
        for (&id, &from) in &doors {
            for (&other, &to) in &doors {
                if id == other
                    || from.segment != to.segment
                    || (saved.contains_key(&id) && saved.contains_key(&other))
                {
                    continue;
                }
                let a = self.building(id).unwrap().door;
                let b = self.building(other).unwrap().door;
                if graph.segment(from.segment).ways().any(|lane| {
                    way_along(old, a, b, &[lane]).is_some()
                        && way_along(graph, from, to, &[lane]).is_none()
                }) && !Reach::from(graph, from.segment).allows(graph, from, to)
                {
                    return Err("Keep the route between these driveways open.");
                }
            }
        }
        Ok(doors)
    }

    pub(crate) fn set_frontages(&mut self, doors: &BTreeMap<Entity, Door>) {
        for (&id, &door) in doors {
            self.entities
                .query_one_mut::<&mut Building>(id)
                .unwrap()
                .door = door;
            self.building_changes += 1;
        }
    }

    /// Residents and deliveries name their destination. For a trip with
    /// only a stop distance, never guess between two doors opposite each other.
    pub(crate) fn trip_door(
        &self,
        vehicle: Entity,
        doors: &BTreeMap<Entity, Door>,
        old: &Graph,
        lane: EdgeId,
        stop: f32,
    ) -> Result<Option<Door>, &'static str> {
        let road = old.edge(lane).segment;
        if let Some(id) = self.destination(vehicle) {
            let door = doors.get(&id).copied();
            if door.is_some_and(|d| d.segment != road) {
                return Err("Let traffic reach its destination first.");
            }
            return Ok(door);
        }
        let mut matches = doors.iter().filter_map(|(&id, &door)| {
            if door.segment != road || self.building(id)?.door.on(old, lane) != stop {
                return None;
            }
            Some(door)
        });
        let first = matches.next();
        if matches.any(|door| Some(door) != first) {
            return Err("Let traffic reach its destination before separating these driveways.");
        }
        Ok(first)
    }

    /// A trip in a save names its building. Use the same door after
    /// loading or moving a road as a new trip would use.
    pub(crate) fn restore_driveways(&self, world: &mut World) {
        for &vehicle in self.driving.keys().chain(self.freight.active.keys()) {
            if let Some(building) = self.destination(vehicle).and_then(|id| self.building(id)) {
                world.set_driveway(vehicle, building.into());
            }
        }
    }

    fn destination(&self, vehicle: Entity) -> Option<Entity> {
        if let Some(trip) = self.freight.active.get(&vehicle) {
            return Some(trip.to);
        }
        let person = self.entities.get::<&Person>(self.driver(vehicle)?).ok()?;
        match &person.place {
            Place::Driving(drive) => Some(drive.to),
            _ => None,
        }
    }
}
