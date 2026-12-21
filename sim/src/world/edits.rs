//! Keep traffic on the network when roads change or an edit is undone.

use super::routing::settle_next;
use super::{Fading, ROOM_TO_CHANGE, RoadChange, Spot, World, room_near, spots};
use crate::graph::{EdgeId, Edit, Graph, SegmentId};
use crate::route::Search;
use crate::vehicle::{Motion, Route, Trip};
use crate::{authority, budget};
use hecs::Entity;
use std::collections::{HashMap, VecDeque};

impl World {
    /// Changes the road network. `change` makes the change and returns the
    /// record of what it did, with anything else the caller wants back.
    /// Traffic is moved to fit, and the change can be undone. The budget
    /// pays what the change costs. `None` if it cannot: the roads are then
    /// left as they were.
    pub fn try_edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> (Edit, T)) -> Option<T> {
        if self.budget.is_free() {
            return Some(self.edit(change));
        }
        // The change is made on a copy, as its cost is only known once it
        // is made, and one that costs too much must leave no mark.
        let mut graph = self.graph.clone();
        let (edit, result) = change(&mut graph);
        let paid = self.budget.pay(budget::cost(&graph, &edit))?;
        self.graph = graph;
        self.changed(edit, paid);
        Some(result)
    }

    /// Changes the road network as `try_edit` does, but with no copy of
    /// the roads. Only for a change that the budget cannot refuse: one
    /// that only takes road away, or any change with free build on.
    /// Panics on a change that the budget does not cover.
    pub fn edit<T>(&mut self, change: impl FnOnce(&mut Graph) -> (Edit, T)) -> T {
        let (edit, result) = change(&mut self.graph);
        let paid = (self.budget.pay(budget::cost(&self.graph, &edit)))
            .expect("a change that the budget cannot refuse");
        self.changed(edit, paid);
        result
    }

    /// Moves the traffic to fit a change that was made to the roads and
    /// paid for, carries the controls on roads that went over to the roads
    /// in their place, has the road authority sign the junctions at the
    /// ends of the new roads, and notes it all as the next to undo.
    fn changed(&mut self, edit: Edit, paid: i32) {
        if edit.is_empty() {
            return;
        }
        let (dead, born) = (&edit.removed_segments, &edit.added_segments);
        self.controls.carry(&self.graph, dead, born);
        self.settle(dead, born);
        let ends = born.iter().flat_map(|&road| {
            let road = self.graph.segment(road);
            [road.from, road.to]
        });
        let time = self.time();
        let posts = authority::sign(&self.graph, &mut self.controls, ends, time);
        self.done.push(RoadChange { edit, paid, posts });
        self.undone.clear();
    }

    /// Takes back the latest change to the roads, and gives back what it
    /// cost. Returns whether there was one. Vehicles that a change removed
    /// do not come back.
    pub fn undo(&mut self) -> bool {
        let Some(change) = self.done.pop() else {
            return false;
        };
        if !self.budget.give_back(change.paid) {
            self.done.push(change);
            return false;
        }
        self.graph.revert(&change.edit);
        let time = self.time();
        for post in change.posts.iter().rev() {
            post.apply(&self.graph, &mut self.controls, false, time);
        }
        self.settle(&change.edit.added_segments, &change.edit.removed_segments);
        self.undone.push(change);
        true
    }

    /// Makes the change that was last taken back again, and pays for it
    /// again. Returns whether there was one.
    pub fn redo(&mut self) -> bool {
        let Some(change) = self.undone.pop() else {
            return false;
        };
        if !self.budget.give_back(-change.paid) {
            self.undone.push(change);
            return false;
        }
        self.graph.apply(&change.edit);
        let time = self.time();
        for &post in &change.posts {
            post.apply(&self.graph, &mut self.controls, true, time);
        }
        self.settle(&change.edit.removed_segments, &change.edit.added_segments);
        self.done.push(change);
        true
    }

    /// Roads that will come back with the next undo or redo.
    pub fn restored_roads(&self, forward: bool) -> &[SegmentId] {
        if forward {
            self.undone.last().map_or(&[], |c| &c.edit.added_segments)
        } else {
            self.done.last().map_or(&[], |c| &c.edit.removed_segments)
        }
    }

    /// The latest change to the roads, the one that undo would take back.
    pub fn last_edit(&self) -> Option<&Edit> {
        self.done.last().map(|change| &change.edit)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Goes up every time the roads change, whichever way.
    pub fn road_changes(&self) -> u32 {
        self.road_changes
    }

    /// The segments that each change to the roads made since
    /// `road_changes` was `changes` took away and those it put in, in
    /// order. An undo takes away what its change put in and puts back what
    /// it took away.
    pub fn settled_since(
        &self,
        changes: u32,
    ) -> impl Iterator<Item = (&[SegmentId], &[SegmentId])> + '_ {
        let from = self.settled.partition_point(|&(at, ..)| at <= changes);
        (self.settled[from..].iter()).map(|(_, dead, born)| (dead.as_slice(), born.as_slice()))
    }

    /// Forgets what `settled_since` would give, once the town has caught up
    /// with it.
    pub fn forget_settled(&mut self) {
        self.settled.clear();
    }

    /// Fits the traffic to roads that have just changed: the segments in
    /// `dead` went and those in `born` came.
    pub(super) fn settle(&mut self, dead: &[SegmentId], born: &[SegmentId]) {
        self.signal_history.clear();
        self.road_changes += 1;
        if !dead.is_empty() {
            (self.settled).push((self.road_changes, dead.to_vec(), born.to_vec()));
        }
        // Drives on changed roads may be gone: those still waiting ask again.
        self.waiting.clear();
        self.queues
            .resize_with(self.graph.edge_count(), VecDeque::new);
        self.delays
            .resize(self.graph.edge_count(), Fading::default());
        self.flows
            .resize(self.graph.edge_count(), Fading::default());
        let edges_of = |segments: &[SegmentId]| -> Vec<EdgeId> {
            segments
                .iter()
                .flat_map(|&segment| self.graph.segment(segment).edges())
                .collect()
        };
        let (dead, born_edges) = (edges_of(dead), edges_of(born));
        // Demolition discards the road's readings. When roads are replaced,
        // keep the dated readings on the old lanes so Undo can recover them.
        // Live traffic scores skip removed lanes, and the readings still fade.
        if born_edges.is_empty() {
            for &edge in &dead {
                self.delays[edge.0 as usize] = Fading::default();
                self.flows[edge.0 as usize] = Fading::default();
            }
        }
        let (moved, mut gone) = self.move_over(&dead, born, &born_edges);

        // Anyone whose way ahead is no longer there finds another to where
        // they were going.
        let graph = &self.graph;
        let vehicles = self
            .entities
            .query_mut::<(Entity, &mut Route, &Motion, &mut Trip)>();
        for (id, route, motion, trip) in vehicles {
            let here = moved.get(&id).map(|&(edge, _)| edge);
            let ahead = &route.edges[route.leg..];
            let intact = ahead.iter().all(|&edge| graph.edge_is_live(edge))
                && ahead
                    .windows(2)
                    .all(|pair| graph.leads_for(pair[0], pair[1], route.bus));
            // A vehicle that is in `gone` already is on a dead edge.
            if intact || (here.is_none() && !graph.edge_is_live(route.edge())) {
                continue;
            }
            let last = *route.edges.last().expect("not empty");
            let goal = if graph.edge_is_live(last) {
                Some((last, route.stop))
            } else {
                // The end of the trip moves with the road, as the vehicle does.
                let at = route.stop.unwrap_or(graph.edge(last).length);
                spots(graph, born, &born_edges, last, at)
                    .first()
                    .map(|spot| (spot.lane, route.stop.map(|_| spot.pos)))
            };
            let here = here.unwrap_or(route.edge());
            let free = |edge| graph.free_flow_time(edge);
            let rest = match goal {
                Some((goal, stop)) if goal == here && stop.is_none_or(|stop| stop > motion.pos) => {
                    Some((Vec::new(), stop))
                }
                Some((goal, stop)) => Search::new(route.bus)
                    .between_edges(graph, here, goal, free)
                    .map(|mut rest| {
                        rest.push(goal);
                        (rest, stop)
                    }),
                // The last road is gone. A trip to the end of it can still
                // get to where that was; one to a door on it cannot.
                None => Some(graph.edge(last).to)
                    .filter(|&end| route.stop.is_none() && graph.node_is_live(end))
                    .and_then(|end| Search::new(route.bus).on(graph, here, end, free))
                    .map(|rest| (rest, None)),
            };
            let Some((rest, stop)) = rest else {
                gone.push(id);
                continue;
            };
            if moved.contains_key(&id) {
                route.edges = vec![here];
                route.leg = 0;
                trip.share = 1.0 - motion.pos / graph.edge(here).length;
            } else {
                route.edges.truncate(route.leg + 1);
            }
            route.edges.extend(rest);
            route.stop = stop;
            // The town will supply the door on its new road.
            route.drive = route
                .drive
                .filter(|drive| graph.segment_is_live(drive.door.segment));
        }

        for &id in &gone {
            self.entities.despawn(id).expect("vehicle exists");
            self.vehicle_count -= 1;
        }
        if !gone.is_empty() {
            for queue in &mut self.queues {
                queue.retain(|id| !gone.contains(id));
            }
        }
        // Front first, as on every edge.
        let mut moved: Vec<(Entity, EdgeId, f32)> = moved
            .into_iter()
            .filter(|(id, _)| !gone.contains(id))
            .map(|(id, (edge, pos))| (id, edge, pos))
            .collect();
        moved.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
        for (id, edge, _) in moved {
            self.queues[edge.0 as usize].push_back(id);
        }
        // The lanes at a junction that changed may lead elsewhere now.
        for (route, motion) in self.entities.query_mut::<(&mut Route, &Motion)>() {
            // Finish a turn already under way. If the destination lane
            // just became bus-only the driver will merge out afterwards.
            let here = route.edge();
            if motion.pos > graph.edge(here).lane_end()
                && route
                    .next()
                    .is_some_and(|next| graph.turn(here, next).is_some())
            {
                continue;
            }
            settle_next(graph, route);
        }
    }

    /// Moves the vehicles in the lanes `dead` of roads that went to the
    /// roads `born`, whose lanes are `born_edges`. Returns where each one
    /// that found a place went, and those that found none.
    fn move_over(
        &mut self,
        dead: &[EdgeId],
        born: &[SegmentId],
        born_edges: &[EdgeId],
    ) -> (HashMap<Entity, (EdgeId, f32)>, Vec<Entity>) {
        // Vehicles on a road that went move to a new one in the same place,
        // front first, each in the nearest lane with room for it.
        let mut moving: Vec<(Entity, Vec<Spot>)> = Vec::new();
        for &edge in dead {
            for id in std::mem::take(&mut self.queues[edge.0 as usize]) {
                let pos = self
                    .entities
                    .query_one_mut::<&Motion>(id)
                    .expect("queued vehicle exists")
                    .pos;
                moving.push((id, spots(&self.graph, born, born_edges, edge, pos)));
            }
        }
        let front = |spots: &[Spot]| spots.first().map_or(f32::NEG_INFINITY, |spot| spot.pos);
        moving.sort_by(|a, b| front(&b.1).total_cmp(&front(&a.1)));
        let mut moved: HashMap<Entity, (EdgeId, f32)> = HashMap::new();
        let mut gone: Vec<Entity> = Vec::new();
        // The vehicles put in each lane so far.
        let mut placed: HashMap<EdgeId, Vec<Motion>> = HashMap::new();
        for (id, spots) in moving {
            // Where it was, or else the nearest place with room for it.
            let bus = self.entities.get::<&Route>(id).unwrap().bus;
            let fits = spots.iter().filter_map(|spot| {
                if !bus && self.graph.bus_only(spot.lane) {
                    return None;
                }
                let others = placed.get(&spot.lane).map_or(&[][..], Vec::as_slice);
                let length = self.graph.edge(spot.lane).length;
                room_near(others, spot.pos, length).map(|at| (*spot, at))
            });
            let pushed = |&(spot, at): &(Spot, f32)| (spot.pos - at).abs();
            let best = (fits.clone().find(|fit| pushed(fit) < ROOM_TO_CHANGE))
                .or_else(|| fits.min_by(|a, b| pushed(a).total_cmp(&pushed(b))));
            let Some((spot, at)) = best else {
                gone.push(id);
                continue;
            };
            let motion = self
                .entities
                .query_one_mut::<&mut Motion>(id)
                .expect("queued vehicle exists");
            if spot.turned {
                // Turned round where it stood.
                motion.speed = 0.0;
                motion.shift = spot.shift;
            } else {
                motion.shift += spot.shift;
            }
            let others = placed.entry(spot.lane).or_default();
            // Moved up behind another: no faster than that one.
            let ahead = others.iter().filter(|other| other.pos > at);
            if let Some(ahead) = ahead.min_by(|a, b| a.pos.total_cmp(&b.pos)) {
                motion.speed = motion.speed.min(ahead.speed);
            }
            motion.pos = at;
            others.push(*motion);
            moved.insert(id, (spot.lane, at));
        }
        (moved, gone)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paused_undo_restores_the_original_lanes_flow_reading() {
        let mut graph = Graph::new();
        let start = graph.add_node(0.0, 0.0);
        let end = graph.add_node(100.0, 0.0);
        let (edge, _) = graph.add_road(start, end, 10.0);
        let mut world = World::new(graph);
        world.flows[edge.0 as usize].value = 1.0;
        world.delays[edge.0 as usize].value = 2.0;
        let before = world.live_flow();
        assert!(before.is_some());

        let town = crate::town::Town::new();
        let picks = crate::upgrade::picks(world.graph(), &[glam::Vec2::new(50.0, 0.0)], 6.0);
        let plan = crate::upgrade::plan(
            world.graph(),
            &town,
            1000,
            &picks,
            crate::graph::Lanes::two_way(2),
            14.0,
        );
        assert!(crate::upgrade::build(&mut world, &plan));
        assert_eq!(world.live_flow(), None);
        assert!(world.undo());
        assert_eq!(world.live_flow(), before);
        assert!(world.redo());
        assert_eq!(world.live_flow(), None);
    }
}
