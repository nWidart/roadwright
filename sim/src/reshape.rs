//! Bend one road or move a junction and all its arms in one edit.

use crate::controls::{Kept, movements_at};
use crate::curve::{Bezier, Path};
use crate::editor::{self, Anchor};
use crate::graph::{Edit, Graph, NodeId, SegmentId};
use crate::route::Door;
use crate::town::{Building, Town};
use crate::world::{TrafficMove, World};
use crate::{budget, roundabout};
use glam::Vec2;
use hecs::Entity;
use std::collections::BTreeMap;

#[derive(Default)]
struct Shape {
    roads: Vec<(SegmentId, Bezier)>,
    junction: Option<(NodeId, Vec2)>,
    doors: BTreeMap<Entity, Door>,
    lights: Vec<(NodeId, Kept)>,
}

pub struct Reshape {
    shape: Shape,
    road_changes: u32,
    pub cost: i32,
    pub problem: Option<String>,
}

/// The roads and driveways before and after the edit. Traffic keeps
/// moving between edits, so it is fitted afresh on undo and redo.
pub struct Change {
    before: Shape,
    after: Shape,
    paid: i32,
}

impl Change {
    pub fn affects(&self, road: SegmentId) -> bool {
        self.after.roads.iter().any(|&(id, _)| id == road)
    }

    pub fn replay(
        &self,
        world: &mut World,
        town: &mut Town,
        forward: bool,
    ) -> Result<(), &'static str> {
        let target = if forward { &self.after } else { &self.before };
        let mut trial = world.graph().clone();
        trial.reshape(&target.roads, target.junction);
        let doors = town.frontages(world.graph(), &trial, &target.roads, &target.doors)?;
        let traffic = world.fit_traffic(&trial, town, &doors)?;
        if !world
            .budget_mut()
            .give_back(if forward { -self.paid } else { self.paid })
        {
            return Err("Not enough money to restore this road.");
        }
        target.apply(world, town, &doors, traffic);
        Ok(())
    }
}

pub fn check_road(graph: &Graph, id: SegmentId) -> Result<(), &'static str> {
    let road = graph.segment(id);
    if roundabout::is_ring(graph, id) || road.lanes().added > 0 {
        return Err("Choose a road outside a roundabout or slip lane.");
    }
    if graph.node(road.from).level != 0 || graph.node(road.to).level != 0 {
        return Err("Choose a ground road.");
    }
    Ok(())
}

impl Shape {
    fn apply(
        &self,
        world: &mut World,
        town: &mut Town,
        doors: &BTreeMap<Entity, Door>,
        traffic: Vec<TrafficMove>,
    ) {
        for (node, lights) in &self.lights {
            world.controls_mut().keep(*node, lights);
        }
        world.reshape(&self.roads, self.junction, traffic);
        town.set_frontages(doors);
        town.start_comparison();
        town.compare_roads(
            world.tick(),
            &self.roads.iter().map(|r| r.0).collect::<Vec<_>>(),
        );
        town.sync_roads(world);
    }

    fn check(&self, world: &World, town: &Town) -> Result<(Change, Vec<TrafficMove>), String> {
        let graph = world.graph();

        for &(id, curve) in &self.roads {
            check_road(graph, id)?;
            if curve.start().distance(curve.end()) < 2.0 {
                return Err("Leave more space between junctions.".into());
            }
        }
        let mut trial = graph.clone();
        let shaped = trial.reshape(&self.roads, self.junction);
        for &(id, _) in &self.roads {
            if town
                .gates()
                .iter()
                .any(|g| g.door_on(graph, id).is_some() || g.door_on(&trial, id).is_some())
            {
                return Err("Keep the road under the town gate.".into());
            }
        }
        let lights = Self::check_junctions(world, &trial, shaped)?;
        let doors = town.frontages(graph, &trial, &self.roads, &self.doors)?;
        let traffic = world.fit_traffic(&trial, town, &doors)?;
        let cost = budget::difference(self.price(&trial) - self.price(graph));
        self.check_geometry(trial)?;
        let after = Shape {
            roads: self.roads.clone(),
            junction: self.junction,
            doors,
            lights,
        };
        let before = after.original(world, town);
        Ok((
            Change {
                before,
                after,
                paid: cost,
            },
            traffic,
        ))
    }

    fn original(&self, world: &World, town: &Town) -> Shape {
        let graph = world.graph();
        Shape {
            roads: self
                .roads
                .iter()
                .map(|&(id, _)| (id, graph.segment(id).curve))
                .collect(),
            junction: self.junction.map(|(id, _)| (id, graph.node(id).pos)),
            doors: self
                .doors
                .keys()
                .map(|&id| (id, town.entities().get::<&Building>(id).unwrap().door))
                .collect(),
            lights: self
                .lights
                .iter()
                .map(|&(node, _)| (node, world.controls().kept(node)))
                .collect(),
        }
    }

    fn price(&self, graph: &Graph) -> f32 {
        self.roads
            .iter()
            .map(|&(id, _)| budget::road_cost(graph, id))
            .sum()
    }

    fn check_junctions(
        world: &World,
        trial: &Graph,
        shaped: Vec<NodeId>,
    ) -> Result<Vec<(NodeId, Kept)>, &'static str> {
        let graph = world.graph();
        let mut changed = Vec::new();
        for node in shaped {
            if editor::motorway::problem(trial, node).is_some() {
                return Err("Keep motorway traffic moving ahead through the join.");
            }
            if graph
                .in_edges(node)
                .iter()
                .any(|&lane| graph.arrows_set(lane) != trial.arrows_set(lane))
            {
                return Err("Keep the turns marked by the lane arrows.");
            }
            if movements_at(graph, node) != movements_at(trial, node) {
                return Err("Keep the existing lane connections through the junction.");
            }
            if let Some(lights) = world.controls().reshaped_lights(graph, trial, node)? {
                changed.push((node, lights));
            }
        }
        Ok(changed)
    }

    fn check_geometry(&self, mut trial: Graph) -> Result<(), String> {
        // Reshape keeps the same connections. A moved node must not look
        // joined to a road that still runs straight past it.
        if let Some((node, point)) = self.junction {
            let radius = self
                .roads
                .iter()
                .map(|&(id, _)| trial.segment(id).lanes().half_width())
                .fold(0.0, f32::max);
            for id in trial.live_segments() {
                let road = trial.segment(id);
                if road.from == node || road.to == node {
                    continue;
                }
                let reach = radius + road.lanes().half_width();
                if let Some((along, _)) = road.centre.nearest_within(point, reach) {
                    let height = trial.height(id, road.centre.param_at(along));
                    if crate::elevation::meeting(0., height) != crate::elevation::Meeting::Pass {
                        return Err("Draw a short road to join them.".into());
                    }
                }
            }
        }
        // Check each arm against all the others in their new places.
        for &(id, _) in &self.roads {
            trial.remove_segment(id);
            let road = trial.segment(id);
            let plan = editor::finish(
                &trial,
                road.curve,
                Anchor::Node(road.from),
                Anchor::Node(road.to),
                [0, 0],
                road.lanes(),
            );
            if let Some(problem) = plan.problem {
                return Err(problem.to_string());
            }
            if !plan.crossings.is_empty() {
                return Err("Use Curve to make a new crossing.".into());
            }
            trial.revert(&Edit {
                removed_segments: vec![id],
                ..Edit::default()
            });
        }
        Ok(())
    }
}

impl Reshape {
    pub fn lines(&self) -> impl Iterator<Item = (Path, SegmentId)> {
        self.shape
            .roads
            .iter()
            .map(|(id, curve)| (Path::along(curve, 0.0), *id))
    }

    pub fn build(self, world: &mut World, town: &mut Town) -> Option<Change> {
        if self.problem.is_some() || self.road_changes != world.road_changes() {
            return None;
        }
        let (mut change, traffic) = self.shape.check(world, town).ok()?;
        change.paid = world.budget_mut().pay(change.paid)?;
        change
            .after
            .apply(world, town, &change.after.doors, traffic);
        Some(change)
    }
}

/// Keep each arm's bend when moving a node. On a single road the pointer
/// sets the midpoint's offset from the line between its ends.
pub fn plan(world: &World, town: &Town, pick: Vec2, point: Vec2, reach: f32) -> Option<Reshape> {
    let graph = world.graph();
    let mut roads = Vec::new();
    let mut junction = None;
    if !point.is_finite() || !pick.is_finite() {
        return None;
    }
    match editor::anchor_at(graph, pick, reach) {
        Anchor::Free(_) => return None,
        Anchor::Node(node) => {
            let delta = point - graph.node(node).pos;
            if delta.length() < 0.1 {
                return None;
            }
            junction = Some((node, point));
            for id in graph.segments_at(node) {
                let road = graph.segment(id);
                let mut curve = road.curve;
                for (i, p) in curve.0.iter_mut().enumerate() {
                    let t = i as f32 / 3.0;
                    *p += delta * if road.from == node { 1.0 - t } else { t };
                }
                roads.push((id, curve));
            }
        }
        Anchor::Road { segment, .. } => {
            let old = graph.segment(segment).curve;
            let (a, b) = (old.start(), old.end());
            let normal = (b - a).normalize().perp();
            let offset = normal.dot(point - a);
            let mut curve = Bezier::straight(a, b);
            for i in [1, 2] {
                curve.0[i] += normal * offset * (4.0 / 3.0);
            }
            if curve.0.iter().zip(old.0).all(|(p, q)| p.distance(q) < 0.1) {
                return None;
            }
            roads.push((segment, curve));
        }
    }
    if roads.is_empty() {
        return None;
    }
    let shape = Shape {
        roads,
        junction,
        ..Shape::default()
    };
    let (cost, problem) = match shape.check(world, town) {
        Ok((change, _)) => (change.paid, None),
        Err(problem) => (0, Some(problem)),
    };
    Some(Reshape {
        shape,
        road_changes: world.road_changes(),
        cost,
        problem,
    })
}
