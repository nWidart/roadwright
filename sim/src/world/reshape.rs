//! Keep vehicles on their lanes, including those part-way through a turn.

use super::*;
use crate::curve::Bezier;
use crate::route::Door;
use crate::town::Town;
use std::collections::BTreeMap;

pub(crate) struct TrafficMove {
    id: Entity,
    pos: f32,
    stop: Option<f32>,
}

fn along(old: &Graph, new: &Graph, lane: EdgeId, pos: f32) -> f32 {
    let a = old.edge(lane);
    let b = new.edge(lane);
    if a.lane_start() == b.lane_start() && a.lane_end() == b.lane_end() {
        return pos;
    }
    let share = (pos - a.lane_start()) / (a.lane_end() - a.lane_start());
    b.lane_start() + share.clamp(0., 1.) * (b.lane_end() - b.lane_start())
}

impl World {
    pub(crate) fn fit_traffic(
        &self,
        graph: &Graph,
        town: &Town,
        doors: &BTreeMap<Entity, Door>,
    ) -> Result<Vec<TrafficMove>, &'static str> {
        let old = &self.graph;
        let mut moves = Vec::new();
        for queue in &self.queues {
            let mut rear = f32::INFINITY;
            let mut old_rear = f32::INFINITY;
            for &id in queue {
                let route = self.entities.get::<&Route>(id).unwrap();
                let motion = self.entities.get::<&Motion>(id).unwrap();
                let lane = route.edge();
                let past = motion.pos - old.edge(lane).lane_end();
                let pos = if past > 0.
                    && let Some(next) = route.next()
                {
                    let before = old
                        .turn(lane, next)
                        .ok_or("Let traffic finish turning first.")?;
                    let after = graph
                        .turn(lane, next)
                        .ok_or("Keep the turn open for traffic.")?;
                    if before.length == after.length
                        && old.edge(lane).lane_end() == graph.edge(lane).lane_end()
                    {
                        motion.pos
                    } else {
                        let share = past / before.length;
                        graph.edge(lane).lane_end() + share.min(1.) * after.length
                    }
                } else {
                    along(old, graph, lane, motion.pos)
                };
                if pos > rear && (pos != motion.pos || rear != old_rear) {
                    return Err("Leave more room for the traffic on this road.");
                }
                rear = pos - motion.length();
                old_rear = motion.pos - motion.length();
                let stop = if let Some(at) = route.stop {
                    let last = graph.way_of(*route.edges.last().unwrap());
                    let to = town.trip_door(id, doors, old, last, at)?;
                    Some(
                        to.map_or_else(|| along(old, graph, last, at), |door| door.on(graph, last)),
                    )
                } else {
                    None
                };
                if pos == motion.pos && stop == route.stop {
                    continue;
                }
                if route.next().is_none() && stop.is_some_and(|s| s <= pos) {
                    return Err("Let traffic arrive at the driveway first.");
                }
                moves.push(TrafficMove { id, pos, stop });
            }
        }
        Ok(moves)
    }

    pub(crate) fn reshape(
        &mut self,
        roads: &[(SegmentId, Bezier)],
        junction: Option<(NodeId, Vec2)>,
        traffic: Vec<TrafficMove>,
    ) {
        self.graph.reshape(roads, junction);
        for TrafficMove { id, pos, stop } in traffic {
            let (motion, route) = self
                .entities
                .query_one_mut::<(&mut Motion, &mut Route)>(id)
                .unwrap();
            motion.pos = pos;
            route.stop = stop;
        }
        self.signal_history.clear();
        self.waiting.clear();
        self.road_changes += 1;
    }
}
