//! Copy a piece of town. Keep the shapes and the connections, independent
//! of later changes to the source roads, and give every paste fresh ids.

use crate::controls::Kept;
use crate::curve::Bezier;
use crate::editor::{self, Anchor};
use crate::graph::{EdgeId, Edit, Graph, NodeId, Segment, SegmentId};
use crate::lanes::Arrows;
use crate::progress::{self, Unlock};
use crate::town::{Building, Site, Town};
use crate::world::World;
use glam::Vec2;
use hecs::Entity;
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Selection {
    pub roads: Vec<SegmentId>,
    pub buildings: Vec<(Entity, Site)>,
}

impl Selection {
    pub fn within(graph: &Graph, town: &Town, a: Vec2, b: Vec2) -> Self {
        let (min, max) = (a.min(b), a.max(b));
        let inside = |p: Vec2| p.cmpge(min).all() && p.cmple(max).all();
        let roads = graph
            .live_segments()
            .filter(|&id| {
                graph
                    .segment(id)
                    .centre
                    .points()
                    .iter()
                    .copied()
                    .all(inside)
            })
            .collect();
        let mut buildings: Vec<_> = town
            .entities()
            .query::<(Entity, &Building)>()
            .iter()
            .filter(|(_, building)| building.corners().into_iter().all(inside))
            .map(|(id, building)| (id, building.site()))
            .collect();
        buildings.sort_by_key(|(id, _)| *id);
        Self { roads, buildings }
    }

    pub fn copy(&self, world: &World) -> Option<Clipboard> {
        if self.roads.is_empty() && self.buildings.is_empty() {
            return None;
        }
        let graph = world.graph();
        let mut nodes = BTreeMap::new();
        let roads = self
            .roads
            .iter()
            .map(|&id| {
                let road = graph.segment(id);
                for end in [road.from, road.to] {
                    nodes.insert(end, *graph.node(end));
                }
                (id, road.clone(), world.controls().priority_mark(id))
            })
            .collect();
        // Only copy turn rules where all the arms go with the junction.
        let junctions = nodes
            .keys()
            .copied()
            .filter(|&node| {
                graph
                    .segments_at(node)
                    .iter()
                    .all(|id| self.roads.contains(id))
            })
            .map(|node| Junction {
                node,
                controls: world.controls().kept(node),
                arrows: graph
                    .in_edges(node)
                    .iter()
                    .filter_map(|&id| Some((id, graph.arrows_set(id)?)))
                    .collect(),
                links: graph.connections_set(node).map(<[_]>::to_vec),
            })
            .collect();
        let sites = self
            .buildings
            .iter()
            .map(|(_, site)| *site)
            .collect::<Vec<_>>();
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = -min;
        for point in nodes
            .values()
            .map(|n| n.pos)
            .chain(sites.iter().map(|s| s.pos))
        {
            min = min.min(point);
            max = max.max(point);
        }
        Some(Clipboard {
            nodes,
            roads,
            junctions,
            sites,
            centre: (min + max) * 0.5,
        })
    }
}

struct Junction {
    node: NodeId,
    controls: Kept,
    arrows: Vec<(EdgeId, Arrows)>,
    links: Option<Vec<(EdgeId, EdgeId)>>,
}

pub struct Clipboard {
    nodes: BTreeMap<NodeId, crate::graph::Node>,
    roads: Vec<(SegmentId, Segment, Option<bool>)>,
    junctions: Vec<Junction>,
    sites: Vec<Site>,
    centre: Vec2,
}

pub struct Paste {
    pub sites: Vec<Site>,
    pub problem: Option<String>,
    graph: Graph,
    edit: Edit,
    priority: Vec<(SegmentId, Option<bool>)>,
    controls: Vec<(NodeId, Kept)>,
}

impl Clipboard {
    /// Both ends keep their level when the player moves the paste preview.
    pub fn levels(&self, road: &Segment) -> [i8; 2] {
        [self.nodes[&road.from].level, self.nodes[&road.to].level]
    }

    pub fn roads(&self, at: Vec2) -> impl Iterator<Item = (&Segment, Vec2)> {
        self.roads
            .iter()
            .map(move |(_, road, _)| (road, at - self.centre))
    }

    /// Check against the existing town. The relative positions of the
    /// copied roads are fixed, including forks and grade-separated passes.
    pub fn plan(&self, graph: &Graph, town: &Town, at: Vec2) -> Paste {
        let offset = at - self.centre;
        let mut paste = Paste {
            sites: self
                .sites
                .iter()
                .map(|s| Site {
                    pos: s.pos + offset,
                    ..*s
                })
                .collect(),
            problem: None,
            graph: graph.clone(),
            edit: Edit::default(),
            priority: Vec::new(),
            controls: Vec::new(),
        };
        paste.problem = self.lay(graph, town, offset, &mut paste).err();
        paste
    }

    fn lay(
        &self,
        graph: &Graph,
        town: &Town,
        offset: Vec2,
        paste: &mut Paste,
    ) -> Result<(), String> {
        let mut nodes = HashMap::new();
        let mut roads = HashMap::new();
        let mut lanes = HashMap::new();
        let trial = &mut paste.graph;
        let unlocked = |tool| progress::is_unlocked(tool, town.level());
        for (&old, node) in &self.nodes {
            if node.level != 0 && !unlocked(Unlock::Elevation) {
                return Err("Raised roads are still locked.".into());
            }
            let p = node.pos + offset;
            let new = trial.add_node_at_level(p.x, p.y, node.level);
            nodes.insert(old, new);
            paste.edit.added_nodes.push(new);
        }
        for &(old, ref road, priority) in &self.roads {
            if let Some(tool) = Unlock::road(road.lanes(), road.area())
                && !unlocked(tool)
            {
                return Err(format!("{} is still locked.", tool.name()));
            }
            let curve = Bezier(road.curve.0.map(|p| p + offset));
            let levels = [self.nodes[&road.from].level, self.nodes[&road.to].level];
            let plan = editor::finish(
                graph,
                curve,
                Anchor::Free(curve.start()),
                Anchor::Free(curve.end()),
                levels,
                road.lanes(),
            );
            if let Some(problem) = plan.problem {
                return Err(problem.to_string());
            }
            if !plan.crossings.is_empty() {
                return Err("Leave room between the copy and existing roads.".into());
            }
            let new = trial.add_segment_with(
                nodes[&road.from],
                nodes[&road.to],
                curve,
                road.speed_limit,
                road.lanes(),
            );
            roads.insert(old, new);
            lanes.extend(road.edges().zip(trial.segment(new).edges()));
            paste.edit.added_segments.push(new);
            paste.priority.push((new, priority));
        }
        if town.hits_building(trial, &paste.edit) {
            return Err("A building is in the way.".into());
        }
        for site in &mut paste.sites {
            *site = town
                .copied_site(trial, *site, roads.get(&site.door.segment).copied())
                .ok_or("Put the buildings beside a road.")?;
        }
        if let Some(problem) = town.batch_problem(trial, &paste.sites) {
            return Err(problem.to_string());
        }
        for junction in &self.junctions {
            let node = nodes[&junction.node];
            for &(id, arrows) in &junction.arrows {
                trial.set_arrows(lanes[&id], Some(arrows));
            }
            if let Some(links) = &junction.links {
                trial.set_connections(
                    node,
                    Some(links.iter().map(|(a, b)| (lanes[a], lanes[b])).collect()),
                );
            }
            paste
                .controls
                .push((node, junction.controls.copied(&roads, &lanes)));
        }
        Ok(())
    }
}

impl Paste {
    pub fn cost(&self) -> i32 {
        crate::budget::cost(&self.graph, &self.edit)
    }

    pub fn build(self, world: &mut World, town: &mut Town) -> bool {
        if self.problem.is_some() || !world.budget().covers(self.cost()) {
            return false;
        }
        if !self.edit.is_empty() {
            // Install the signs before the road authority fills in any gaps.
            for (id, mark) in self.priority {
                world.controls_mut().set_priority(id, mark);
            }
            for (id, setup) in self.controls {
                world.controls_mut().keep(id, &setup);
            }
            world.edit(|graph| {
                *graph = self.graph;
                (self.edit, ())
            });
        }
        for site in self.sites {
            town.place(world.graph(), site)
                .expect("all plots and cards checked together");
        }
        true
    }
}
