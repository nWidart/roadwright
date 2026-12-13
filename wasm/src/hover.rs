//! Read the road or junction under the pointer without changing the active tool.

use crate::Sim;
use glam::Vec2;
use sim::catalogue::{ROADS, kmh};
use sim::controls::Sign;
use sim::graph::{Graph, NodeId, Segment, SegmentId};
use sim::roundabout;

use wasm_bindgen::prelude::wasm_bindgen;

#[derive(serde::Serialize)]
struct Hover {
    kind: &'static str,
    title: String,
    detail: String,
    status: String,
    tone: &'static str,
    line: Vec<f32>,
    levels: Vec<f32>,
    width: f32,
}

#[wasm_bindgen]
impl Sim {
    /// A JSON label and highlight in map metres, or empty over open ground.
    pub fn street_hover(&self, x: f32, y: f32, reach: f32, overlay: &str) -> String {
        if !reach.is_finite() || reach < 0. || !x.is_finite() || !y.is_finite() {
            return String::new();
        }
        let point = Vec2::new(x, y);
        let graph = self.world.graph();
        let road = road_at(graph, point, reach);
        let junction = graph
            .live_nodes()
            .filter_map(|id| {
                let node = graph.node(id);
                let distance = node.pos.distance(point);
                if distance > reach.max(sim::graph::LANE_WIDTH * sim::graph::MOST_LANES as f32)
                    || !graph.is_junction(id)
                    || distance > reach.max(junction_width(graph, id) / 2.)
                {
                    return None;
                }
                // Only a deck actually under the pointer can hide a junction.
                if let Some(hit) = road
                    && hit.height > node.level as f32
                {
                    let segment = graph.segment(hit.id);
                    if segment.from != id && segment.to != id {
                        return None;
                    }
                }
                Some((id, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let hover = if let Some((node, _)) = junction {
            self.junction_hover(node)
        } else if let Some(RoadHit { id, .. }) = road {
            self.road_hover(id, point, overlay)
        } else {
            return String::new();
        };
        serde_json::to_string(&hover).unwrap()
    }
}

fn junction_width(graph: &Graph, node: NodeId) -> f32 {
    graph
        .segments_at(node)
        .iter()
        .map(|&id| graph.segment(id).lanes().width())
        .fold(0., f32::max)
}

#[derive(Clone, Copy)]
struct RoadHit {
    id: SegmentId,
    height: f32,
    distance: f32,
}

// Prefer the top surface under the pointer. In the margin around roads,
// just take the nearest one.
fn road_at(graph: &Graph, point: Vec2, reach: f32) -> Option<RoadHit> {
    graph
        .live_segments()
        .filter_map(|id| {
            let road = graph.segment(id);
            let lanes = road.lanes();
            if !road
                .centre
                .may_reach(point, reach.max(lanes.half_width()) + lanes.shift().abs())
            {
                return None;
            }
            let half = lanes.width() / 2.;
            let surface = road.surface();
            let (along, distance) = surface.nearest_within(point, reach.max(half))?;
            let height = if distance <= half {
                graph.height(id, surface.param_at(along))
            } else {
                f32::NEG_INFINITY
            };
            Some(RoadHit {
                id,
                height,
                distance,
            })
        })
        .max_by(|a, b| {
            a.height
                .total_cmp(&b.height)
                .then(b.distance.total_cmp(&a.distance))
        })
}

impl Sim {
    fn road_hover(&self, id: SegmentId, point: Vec2, overlay: &str) -> Hover {
        let graph = self.world.graph();
        let road = graph.segment(id);
        let lanes = road.lanes();
        let speed = kmh(road.speed_limit);
        let title = if roundabout::is_ring(graph, id) {
            "Roundabout"
        } else {
            ROADS
                .iter()
                .find(|r| {
                    r.speed == speed
                        && (r.lanes == lanes.kind() || (lanes.backward > 0 && r.lanes.backward > 0))
                })
                .map_or("Road", |r| r.name)
        };
        let direction = match (lanes.forward, lanes.backward) {
            (1, 0) => "1 lane one-way".into(),
            (n, 0) => format!("{n} lanes one-way"),
            (1, 1) => "1 lane each way".into(),
            (n, m) if n == m => format!("{n} lanes each way"),
            (n, m) => format!("{n}+{m} lanes two-way"),
        };
        let (status, tone) = self.road_status(road, point, overlay);
        let surface = road.surface();
        Hover {
            kind: "road",
            title: title.into(),
            detail: format!("{speed} km/h · {direction}"),
            status,
            tone,
            line: surface.points().iter().flat_map(|p| p.to_array()).collect(),
            levels: surface
                .params()
                .iter()
                .map(|&t| graph.height(id, t))
                .collect(),
            width: lanes.width(),
        }
    }

    fn road_status(&self, road: &Segment, point: Vec2, overlay: &str) -> (String, &'static str) {
        let graph = self.world.graph();
        let nearest = || {
            road.edges()
                .map(|edge| (edge, graph.edge(edge).path.nearest(point).1))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap()
                .0
        };
        if overlay == "none" && road.lanes().bus.contains(&true) && graph.bus_only(nearest()) {
            return ("Bus lane · Buses only between junctions".into(), "neutral");
        }
        if overlay == "usage" {
            let status = match self.world.lane_usage(nearest()) {
                0 => "Empty lane".into(),
                1 => "1 vehicle on this lane".into(),
                n => format!("{n} vehicles on this lane"),
            };
            return (status, "neutral");
        }
        if overlay == "congestion" {
            let ratio = self.road_ratio(road);
            let status = format!("{ratio:.1}× free-flow time");
            return (status, tone(ratio, 1.25, 3.));
        }
        let (label, delay) = if overlay == "traffic" {
            ("This lane", self.world.delay(nearest()))
        } else {
            (
                "Worst lane",
                road.edges()
                    .map(|edge| self.world.delay(edge))
                    .fold(0., f32::max),
            )
        };
        let lost = if delay == 0. {
            "No delay".into()
        } else if delay < 1. {
            "<1 s lost".into()
        } else {
            format!("{delay:.0} s lost")
        };
        (format!("{label} · {lost}"), tone(delay, 6., 35.))
    }

    fn junction_hover(&self, node: NodeId) -> Hover {
        let graph = self.world.graph();
        let roads = graph.segments_at(node);
        let controls = self.world.controls();
        let title = if roads.iter().any(|&id| roundabout::is_ring(graph, id)) {
            "Roundabout entry".into()
        } else if graph.motorway_at(node) {
            "Motorway junction".into()
        } else {
            format!("{}-way junction", roads.len())
        };
        let has_sign = |sign| {
            roads
                .iter()
                .any(|&id| controls.sign(graph, node, id) == Some(sign))
        };
        let detail = if controls.has_lights(graph, node) {
            "Traffic lights"
        } else if has_sign(Sign::Stop) {
            "Stop signs"
        } else if has_sign(Sign::Yield) {
            "Yield signs"
        } else if roads.iter().any(|&id| controls.leads(graph, node, id)) {
            "Priority road"
        } else {
            "Priority to the right"
        };
        let waiting = self.world.waiting_at(node);
        let status = match waiting {
            0 => "No queue".into(),
            1 => "1 vehicle waiting".into(),
            n => format!("{n} vehicles waiting"),
        };
        Hover {
            kind: "junction",
            title,
            detail: detail.into(),
            status,
            tone: if waiting == 0 { "good" } else { "warn" },
            line: graph.node(node).pos.to_array().to_vec(),
            levels: vec![graph.node(node).level.into()],
            width: junction_width(graph, node),
        }
    }
}

// First green and first red bands of the two scales in theme.ts.
fn tone(value: f32, warn: f32, bad: f32) -> &'static str {
    if value < warn {
        "good"
    } else if value < bad {
        "warn"
    } else {
        "bad"
    }
}

#[cfg(test)]
mod tests {
    use crate::{Bezier, Motion, Sim, Town, World};
    use serde_json::Value;
    use sim::graph::Graph;

    fn hover(sim: &Sim, x: f32, y: f32, overlay: &str) -> Value {
        serde_json::from_str(&sim.street_hover(x, y, 5., overlay)).unwrap()
    }

    #[test]
    fn lane_overlays_follow_the_pointer_but_road_values_use_the_worst_lane() {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(100., 0.);
        let c = graph.add_node(200., 0.);
        let (ab, _) = graph.add_road(a, b, 30. / 3.6);
        let (bc, _) = graph.add_road(b, c, 30. / 3.6);
        let mut sim = Sim::with(World::new(graph), Town::new());
        assert!(sim.street_hover(50., 40., 5., "").is_empty());
        assert_eq!(hover(&sim, 100., 0., "")["kind"], "road");
        let car = sim.world.spawn(vec![ab, bc]).unwrap();
        for _ in 0..500 {
            sim.world.step();
            let mut motion = sim.world.entities().get::<&mut Motion>(car).unwrap();
            motion.pos = 10.;
            motion.speed = 0.;
        }
        let road = hover(&sim, 50., -2., "");
        assert_eq!(road["title"], "Street");
        assert_eq!(road["detail"], "30 km/h · 1 lane each way");
        assert_eq!(road["width"], sim.roads()[2]);
        assert_eq!(
            road["line"],
            serde_json::json!(&sim.roads()[3..3 + 2 * sim.roads()[0] as usize])
        );
        let delay = sim.lane_delays()[0];
        assert!(delay > 6.);
        assert_eq!(road["status"], format!("Worst lane · {delay:.0} s lost"));
        assert_eq!(
            hover(&sim, 50., 2., "traffic")["status"],
            format!("This lane · {delay:.0} s lost")
        );
        assert_eq!(
            hover(&sim, 50., -2., "traffic")["status"],
            "This lane · No delay"
        );
        assert_eq!(
            hover(&sim, 50., 2., "usage")["status"],
            "1 vehicle on this lane"
        );
        assert_eq!(hover(&sim, 50., -2., "usage")["status"], "Empty lane");
        assert_eq!(
            hover(&sim, 50., -2., "congestion")["status"],
            format!("{:.1}× free-flow time", sim.road_slowness()[0])
        );
    }

    #[test]
    fn an_added_lane_shifts_the_highlight_but_keeps_the_road_type() {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(100., 0.);
        let lanes = crate::Lanes::two_way(1).with_lane_by_kerb(true);
        graph.add_segment_with(
            a,
            b,
            Bezier::straight(graph.node(a).pos, graph.node(b).pos),
            30. / 3.6,
            lanes,
        );
        let sim = Sim::with(World::new(graph), Town::new());
        let y = lanes.half_width() - 0.1;
        let road: Value = serde_json::from_str(&sim.street_hover(50., y, 1., "")).unwrap();
        assert_eq!(road["title"], "Street");
        assert_eq!(road["detail"], "30 km/h · 2+1 lanes two-way");
        assert_eq!(
            serde_json::from_value::<Vec<f32>>(road["line"].clone()).unwrap(),
            &sim.roads()[3..]
        );
        assert_eq!(road["width"], lanes.width());
    }

    fn crossing(bridge: bool) -> Sim {
        let mut graph = Graph::new();
        let mid = graph.add_node(0., 0.);
        let mut roads = vec![];
        for (x, y) in [(-100., 0.), (100., 0.), (0., 100.), (0., -100.)] {
            let end = graph.add_node(x, y);
            roads.push(graph.add_road(end, mid, 30. / 3.6));
        }
        if bridge {
            let a = graph.add_node_at_level(-100., 2., 1);
            let b = graph.add_node_at_level(100., 2., 1);
            graph.add_segment(
                a,
                b,
                Bezier::straight(graph.node(a).pos, graph.node(b).pos),
                50. / 3.6,
                false,
            );
        }
        let mut sim = Sim::with(World::new(graph), Town::new());
        sim.world.spawn(vec![roads[0].0, roads[1].1]).unwrap();
        sim.world.spawn(vec![roads[2].0]).unwrap();
        let moving = sim.world.spawn(vec![roads[3].0, roads[2].1]).unwrap();
        sim.world
            .entities()
            .get::<&mut Motion>(moving)
            .unwrap()
            .speed = 1.;
        sim
    }

    #[test]
    fn a_junction_counts_each_waiting_driver_once_even_with_lights() {
        let mut sim = crossing(false);
        let close: Value = serde_json::from_str(&sim.street_hover(2., 0., 0.3, "")).unwrap();
        assert_eq!(close["kind"], "junction");
        sim.set_sign(0, 0, 2);
        let junction = hover(&sim, 1., 0., "");
        assert_eq!(junction["kind"], "junction");
        assert_eq!(junction["line"], serde_json::json!([0., 0.]));
        assert_eq!(junction["detail"], "Stop signs");
        sim.set_lights(0, true);
        let lit = hover(&sim, 0., 0., "traffic");
        assert_eq!(lit["detail"], "Traffic lights");
        assert_eq!(lit["status"], "1 vehicle waiting");
    }

    #[test]
    fn the_bridge_covers_the_junction_only_inside_its_kerbs() {
        let sim = crossing(true);
        let road = hover(&sim, 0., 0., "");
        assert_eq!(road["title"], "Slip road");
        assert_eq!(road["levels"], serde_json::json!([1., 1.]));
        assert_eq!(road["detail"], "50 km/h · 1 lane one-way");
        assert_eq!(hover(&sim, 0., -4., "")["kind"], "junction");
    }
}
