//! Bend one road or move a junction and all its arms in one edit.

use crate::curve::{Bezier, Path};
use crate::editor::{self, Anchor};
use crate::graph::{Edit, Graph, Lanes, NodeId, SegmentId};
use crate::town::{Building, Town};
use crate::{budget, roundabout, world::World};
use glam::Vec2;

pub struct Reshape {
    roads: Vec<(SegmentId, Bezier)>,
    junction: Option<(NodeId, Vec2)>,
    pub cost: i32,
    pub problem: Option<String>,
}

impl Reshape {
    pub fn lines(&self, graph: &Graph) -> impl Iterator<Item = (Path, Lanes)> {
        self.roads
            .iter()
            .map(|(id, curve)| (Path::along(curve, 0.0), graph.segment(*id).lanes()))
    }

    pub fn build(self, world: &mut World) -> bool {
        self.problem.is_none() && world.try_edit(|g| (self.apply(g), ())).is_some()
    }

    fn apply(&self, graph: &mut Graph) -> Edit {
        let mut edit = Edit::default();
        for &(id, _) in &self.roads {
            graph.remove_segment(id);
            edit.removed_segments.push(id);
        }
        let replacement = self.junction.map(|(old, pos)| {
            graph.remove_node(old);
            edit.removed_nodes.push(old);
            let new = graph.add_node(pos.x, pos.y);
            edit.added_nodes.push(new);
            (old, new)
        });
        let end = |node| match replacement {
            Some((old, new)) if node == old => new,
            _ => node,
        };
        for &(id, curve) in &self.roads {
            let road = graph.segment(id);
            let added = graph.add_segment_with(
                end(road.from),
                end(road.to),
                curve,
                road.speed_limit,
                road.lanes(),
            );
            edit.added_segments.push(added);
        }
        edit
    }

    fn check(&self, world: &World, town: &Town) -> Result<i32, String> {
        let graph = world.graph();
        for &(id, curve) in &self.roads {
            let road = graph.segment(id);
            if [road.from, road.to]
                .iter()
                .any(|&node| !world.junction_is_default(node))
            {
                return Err("Keep custom turns and signals. Reset the junction first.".into());
            }
            if roundabout::is_ring(graph, id) || road.lanes().added > 0 {
                return Err("Choose a road outside a roundabout or slip lane.".into());
            }
            if curve.start().distance(curve.end()) < 2.0 {
                return Err("Leave more space between junctions.".into());
            }
            if graph.node(road.from).level != 0 || graph.node(road.to).level != 0 {
                return Err("Choose a ground road.".into());
            }
            if town.gates().iter().any(|g| g.door_on(graph, id).is_some()) {
                return Err("Keep the road under the town gate.".into());
            }
            if town
                .entities()
                .query::<&Building>()
                .iter()
                .any(|b| b.door.segment == id)
            {
                return Err("Move the buildings on this road first.".into());
            }
        }
        let mut trial = graph.clone();
        let edit = self.apply(&mut trial);
        for &id in &edit.added_segments {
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
        let room = town.make_room(&trial, &edit);
        if !room.moved.is_empty() || !room.removed.is_empty() {
            return Err("Keep the new road clear of buildings.".into());
        }
        Ok(budget::cost(&trial, &edit))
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
    let mut plan = Reshape {
        roads,
        junction,
        cost: 0,
        problem: None,
    };
    match plan.check(world, town) {
        Ok(cost) => plan.cost = cost,
        Err(problem) => plan.problem = Some(problem),
    }
    Some(plan)
}
