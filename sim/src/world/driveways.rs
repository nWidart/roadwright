//! A building trip enters or leaves by the lane nearest its driveway.
//! A driver turning across the other direction needs a gap in every lane.

use super::{PARKING_SPEED, SAFETY_TIME, SpawnError, Traffic, World, settle_next};
use crate::graph::{EdgeId, Graph, LANE_WIDTH};
use crate::route::{Door, Way, route_between};
use crate::town::Building;
use crate::vehicle::{GiveWay, Route, VehicleClass};
use glam::Vec2;
use hecs::Entity;

/// The building and the foot of its drive. The town supplies these again
/// after a road edit or load. A gate has no driveway.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Driveway {
    pub door: Door,
    pub building: Vec2,
}

impl From<Building> for Driveway {
    fn from(building: Building) -> Self {
        Self {
            door: building.door,
            building: building.pos,
        }
    }
}

impl Driveway {
    fn left_of(self, graph: &Graph, lane: EdgeId) -> bool {
        let road = graph.segment(self.door.segment);
        let point = road.centre.point_at(self.door.along);
        let right = road.centre.direction_at(self.door.along).perp();
        let forward = graph.edge(lane).from == road.from;
        ((self.building - point).dot(right) < 0.) == forward
    }

    pub(super) fn lane(self, graph: &Graph, lane: EdgeId) -> EdgeId {
        let lanes = graph.lanes_beside(lane);
        if self.left_of(graph, lane) {
            *lanes.last().unwrap()
        } else {
            graph.general_lane(lanes[0])
        }
    }

    /// A left turn starts short of the driveway. The car leaves its
    /// lane as it turns across the oncoming lanes towards the building.
    pub(super) fn turn_line(self, graph: &Graph, lane: EdgeId, stop: f32) -> f32 {
        if self.crossed(graph, lane).is_empty() {
            return stop;
        }
        let available = (stop - graph.edge(lane).lane_start()).max(0.);
        stop - (2. * LANE_WIDTH).min(available / 2.)
    }

    fn crossed(self, graph: &Graph, lane: EdgeId) -> &[EdgeId] {
        let road = graph.segment(self.door.segment);
        if !self.left_of(graph, lane) {
            let lanes = graph.lanes_beside(lane);
            &lanes[..usize::from(graph.bus_only(lanes[0]) && lane != lanes[0])]
        } else if graph.edge(lane).from == road.from {
            &road.backward
        } else {
            &road.forward
        }
    }
}

impl World {
    pub(crate) fn spawn_between(
        &mut self,
        mut way: Way,
        waited: f32,
        class: VehicleClass,
        from: Driveway,
        to: Driveway,
    ) -> Result<Entity, SpawnError> {
        let Some(&first) = way.edges.first() else {
            return Err(SpawnError::InvalidRoute);
        };
        let graph = &self.graph;
        if !graph.edge_is_live(first)
            || graph.edge(first).segment != from.door.segment
            || !way.edges.last().is_some_and(|&last| {
                graph.edge_is_live(last) && graph.edge(last).segment == to.door.segment
            })
        {
            return Err(SpawnError::InvalidRoute);
        }
        let lane = from.lane(graph, first);
        if !from.crossed(graph, lane).is_empty()
            && self.traffic().driveway_blocked(from, lane, class)
        {
            return Err(SpawnError::Blocked);
        }
        way.edges[0] = lane;
        way.start = from.door.on(graph, lane);
        way.stop = to.door.on(graph, *way.edges.last().unwrap());
        // Opposite buildings can be so close the driver would have
        // to start turning into the second drive immediately.
        if way.edges.len() == 1
            && way.start >= to.turn_line(graph, lane, way.stop)
            && self.traffic().driveway_blocked(to, lane, class)
        {
            return Err(SpawnError::Blocked);
        }
        let id = self.spawn_way_with(way, waited, class)?;
        let route = self.entities.query_one_mut::<&mut Route>(id).unwrap();
        route.drive = Some(to);
        settle_next(&self.graph, route);
        Ok(id)
    }

    /// Opposing queues can block each other's driveways. After a long
    /// wait, go round and return on the building side if the roads allow it.
    pub(super) fn try_other_side(&mut self, id: Entity) -> bool {
        let route = self.entities.query_one_mut::<&mut Route>(id).unwrap();
        if route.next().is_some() {
            return false;
        }
        let Some(drive) = route.drive else {
            return false;
        };
        let here = route.edge();
        if !drive.left_of(&self.graph, here) {
            return true;
        }
        let Some(&other) = drive.crossed(&self.graph, here).first() else {
            return true;
        };
        let other = self.graph.general_lane(other);
        if let Some(between) =
            route_between(&self.graph, here, other, |e| self.graph.free_flow_time(e))
        {
            route.edges.extend(between);
            route.edges.push(other);
            route.stop = Some(drive.door.on(&self.graph, other));
            settle_next(&self.graph, route);
            // The wait at the drive does not count at the next junction.
            *self.entities.query_one_mut::<&mut GiveWay>(id).unwrap() = GiveWay::default();
        }
        true
    }

    pub(crate) fn set_driveway(&mut self, id: Entity, drive: Driveway) {
        let Ok(route) = self.entities.query_one_mut::<&mut Route>(id) else {
            return;
        };
        let Some(&last) = route.edges.last() else {
            return;
        };
        if !self.graph.edge_is_live(last) || self.graph.edge(last).segment != drive.door.segment {
            route.drive = None;
            return;
        }
        route.drive = Some(drive);
    }
}

impl Traffic<'_> {
    /// Check the nearest bumpers on either side of the drive, including a
    /// driver still coming through the junction at the start of a short lane.
    pub(super) fn driveway_blocked(
        &self,
        drive: Driveway,
        lane: EdgeId,
        class: VehicleClass,
    ) -> bool {
        let lanes = drive.crossed(self.graph, lane);
        // Allow time to clear the crossing at driveway speed, including the rear.
        let seconds =
            (class.length() + lanes.len() as f32 * LANE_WIDTH) / PARKING_SPEED + SAFETY_TIME;
        lanes.iter().any(|&other| {
            let at = drive.door.on(self.graph, other);
            let edge = self.graph.edge(other);
            let (place, ahead, _) = self.neighbours(other, at);
            if ahead.is_some_and(|car| car.pos - car.length() < at + LANE_WIDTH / 2.) {
                return true;
            }
            for &id in self.queues[other.0 as usize].iter().skip(place) {
                let oncoming = self.get(id);
                let car = oncoming.motion;
                // Look past a driver turning off before the crossing.
                if car.pos < at - LANE_WIDTH / 2.
                    && oncoming.route.next().is_none()
                    && let (Some(theirs), Some(stop)) = (oncoming.route.drive, oncoming.route.stop)
                    && theirs.turn_line(self.graph, other, stop) < at - LANE_WIDTH / 2.
                {
                    continue;
                }
                return self.time_to_cover(
                    at - car.pos - LANE_WIDTH / 2.,
                    car.speed,
                    edge.speed_limit,
                ) <= seconds;
            }
            let remaining = seconds - (at - edge.lane_start()) / edge.speed_limit;
            remaining > 0.
                && (self
                    .crossing(edge.from)
                    .any(|car| !car.on_exit && car.movement.exit == other)
                    || self.approaching(edge.from, remaining, |car| car.exit == Some(other)))
        })
    }
}
