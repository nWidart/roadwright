//! Live delays, queues, deliveries and the traffic brush.

use super::{Selected, Sim, points};
use sim::graph::Segment;
use sim::town::{Building, Supply};
use sim::world::DT;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Sim {
    /// The time that traffic is losing on each lane now, beyond driving it
    /// at its speed limit, in seconds: one value for each lane of `lanes()`,
    /// in the same order.
    pub fn lane_delays(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .flat_map(|segment| graph.segment(segment).edges())
            .map(|edge| self.world.delay(edge))
            .collect()
    }

    /// Vehicles on each lane now, including trips that turn off early.
    pub fn lane_usage(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .flat_map(|id| graph.segment(id).edges())
            .map(|e| self.world.lane_usage(e) as f32)
            .collect()
    }

    /// x, y, current air strength and radius, current noise strength and radius.
    pub fn environment_sources(&self) -> Vec<f32> {
        self.town.environment_sources()
    }

    /// Street estimates: strength, radius, point count and x/y pairs in metres.
    pub fn environment_roads(&self) -> Vec<f32> {
        self.town.environment_roads(&self.world)
    }

    pub fn building_effects(&self) -> Vec<f32> {
        if let Some((tick, edit, values)) = &*self.effects.borrow()
            && *tick == self.world.tick()
            && *edit == self.edit_revision
        {
            return values.clone();
        }
        self.town.building_effects(&self.world)
    }

    /// The junctions where drivers lose the most time now, worst first, at
    /// most `count` of them. For each: its x, y, its level and the time
    /// drivers lose there, in seconds a minute.
    pub fn worst_junctions(&self, count: usize) -> Vec<f32> {
        let graph = self.world.graph();
        self.world
            .worst_junctions(count)
            .into_iter()
            .flat_map(|(node, lost)| {
                let node = graph.node(node);
                [node.pos.x, node.pos.y, node.level as f32, lost]
            })
            .collect()
    }

    /// Clears all live traffic from the road network cleanly.
    pub fn clear_traffic(&mut self) {
        self.edit_revision += 1;
        self.town.clear_traffic(&mut self.world);
        self.last_position.clear();
        self.write_frame();
    }

    /// Where each vehicle is that a stroke of the Clear brush, `radius`
    /// metres round, along `stroke` would take off the road: x, y pairs.
    /// `stroke` is x, y pairs; one pair is a dab.
    pub fn clear_brush_preview(&self, stroke: &[f32], radius: f32) -> Vec<f32> {
        let under = self.world.traffic_under(&points(stroke), radius);
        under.iter().flat_map(|point| [point.x, point.y]).collect()
    }

    /// Takes the vehicles that `clear_brush_preview` shows off the road,
    /// and puts their drivers where they were going. Returns how many went.
    pub fn clear_brush(&mut self, stroke: &[f32], radius: f32) -> u32 {
        let cleared = self
            .town
            .clear_traffic_under(&mut self.world, &points(stroke), radius);
        if cleared > 0 {
            self.edit_revision += 1;
            self.write_frame();
        }
        cleared as u32
    }

    /// Freight sites as x, y, output bit, input bits and delivery health.
    /// A supplier whose buyers are all full has health -1.
    pub fn supply_sites(&self) -> Vec<f32> {
        self.town
            .supply_sites(&self.world)
            .into_iter()
            .flat_map(|(pos, output, inputs, health)| {
                [pos.x, pos.y, output as f32, inputs as f32, health]
            })
            .collect()
    }

    /// What is known about loads from one freight site to another, as
    /// rows of from, to, reading and age. The rows index `supply_sites`.
    /// The reading is -3 with no route, -2 when the buyer is full, 0 while
    /// a load is on the way, and the health of a recent delivery above 0.
    /// The age is how many seconds ago that delivery arrived, else -1. A
    /// pair left out has a route but no load lately.
    pub fn supply_pairs(&self) -> Vec<f32> {
        self.town
            .supply_pairs(&self.world)
            .into_iter()
            .flat_map(|(from, to, supply)| {
                let (reading, age) = match supply {
                    Supply::NoRoute => (-3., -1.),
                    Supply::Full => (-2., -1.),
                    Supply::OnTheWay => (0., -1.),
                    Supply::Delivered { health, age } => (health, age),
                };
                [from as f32, to as f32, reading, age]
            })
            .collect()
    }

    /// Where the picked building stands, x and y, when it makes or takes
    /// freight; else nothing. The freight map shows only its links.
    pub fn supply_focus(&self) -> Vec<f32> {
        let Some(Selected::Building(id)) = self.selected else {
            return Vec::new();
        };
        let Ok(building) = self.town.entities().get::<&Building>(id) else {
            return Vec::new();
        };
        let spec = building.model.spec();
        if spec.output.is_none() && spec.inputs.is_empty() {
            return Vec::new();
        }
        vec![building.pos.x, building.pos.y]
    }

    /// Live supply-chain connections `[from_x, from_y, to_x, to_y, health, ...]`.
    pub fn supply_links(&self) -> Vec<f32> {
        self.town
            .supply_links(&self.world)
            .into_iter()
            .flat_map(|(from, to, health)| [from.x, from.y, to.x, to.y, health])
            .collect()
    }

    /// How slow each piece of road is now: how many times as long as at its
    /// speed limit traffic takes to drive its slower lane. 1 on a road that
    /// flows freely. One value for each road of `roads()`, in the same order.
    pub fn road_slowness(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .map(|segment| self.road_ratio(graph.segment(segment)))
            .collect()
    }
}

impl Sim {
    pub fn clear_brush_levels(&self, stroke: &[f32], radius: f32) -> Vec<f32> {
        self.world
            .traffic_under_with_levels(&points(stroke), radius)
            .into_iter()
            .flat_map(|(p, level)| [p.x, p.y, level])
            .collect()
    }

    pub(super) fn road_ratio(&self, road: &Segment) -> f32 {
        road.edges()
            .map(|edge| {
                let free = self.world.graph().free_flow_time(edge).max(DT);
                1.0 + self.world.delay(edge) / free
            })
            .fold(1.0, f32::max)
    }
}
