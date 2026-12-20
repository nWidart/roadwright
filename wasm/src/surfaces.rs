//! Draw roads, terrain, bridges and lane markings.

use super::{
    BRIDGE_ABUTMENT, MARKED_SETBACK, MARKING_CENTRE, MARKING_EDGE, MARKING_LANE, MARKING_SHOULDER,
    MARKING_SOLID, MARKING_STOP, SEAM, SHAPE_FERTILE, SHAPE_LAKE, SHAPE_MOUNTAIN, SHAPE_RIVER, Sim,
    forks, tapers,
};
use glam::Vec2;
use sim::curve::Path;
use sim::graph::{Graph, LANE_WIDTH, Lanes, NodeId, SegmentId};
use sim::terrain::{Ground, Terrain};
use sim::world::World;
use sim::{junction, lanes};
use wasm_bindgen::prelude::wasm_bindgen;

impl Sim {
    /// Native maps draw each road deck over the paint on the one below.
    pub fn layered_markings(&self, ground_only: bool, mut record: impl FnMut(u8)) -> Vec<f32> {
        let graph = self.world.graph();
        let mut markings = Vec::new();
        let mut line = |level: f32, kind: f32, speed: f32, points: &[Vec2]| {
            record(level as u8);
            markings.extend([points.len() as f32, kind, speed]);
            markings.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for segment in graph.live_segments() {
            let level = super::elevation::top_level(graph, segment);
            if ground_only && level > 0.0 {
                continue;
            }
            let speed = graph.segment(segment).speed_limit;
            road_markings(&self.world, segment, &mut |kind, points| {
                line(level, kind, speed, points)
            });
        }
        for node in graph.live_nodes() {
            for (kind, painted) in forks::paint(graph, node) {
                if ground_only && painted.is_raised() {
                    continue;
                }
                let level = painted.heights.iter().copied().fold(0., f32::max).ceil();
                line(level, kind, painted.speed, &painted.points);
            }
        }
        markings
    }

    /// Original surface records with one speed per strip.
    pub fn layered_surfaces(&self, ground_only: bool, record: impl FnMut([u8; 2])) -> Vec<f32> {
        self.surface_strips(ground_only, false, record)
    }

    /// Native maps need the two end levels of every strip for ramp colours.
    pub fn layered_pavement(&self, ground_only: bool, record: impl FnMut([u8; 2])) -> Vec<f32> {
        self.surface_strips(ground_only, true, record)
    }

    fn surface_strips(
        &self,
        ground_only: bool,
        blend: bool,
        mut record: impl FnMut([u8; 2]),
    ) -> Vec<f32> {
        let graph = self.world.graph();
        let mut surfaces = Vec::new();
        let mut surface = |[from, to]: [f32; 2], width: f32, points: &[Vec2]| {
            if blend {
                surfaces.extend([points.len() as f32, from, width, to]);
            } else {
                surfaces.extend([points.len() as f32, from.min(to), width]);
            }
            surfaces.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for segment in graph.live_segments() {
            if ground_only && super::elevation::top_level(graph, segment) > 0.0 {
                continue;
            }
            let road = graph.segment(segment);
            for strip in tapers::road_strips(graph, segment) {
                let levels = if strip.eases_across() {
                    // A taper can run backwards beside a different road.
                    [0, strip.points.len() - 1].map(|i| {
                        super::elevation::height_near(
                            graph,
                            strip.road_at(i, segment),
                            strip.points[i],
                        )
                        .ceil() as u8
                    })
                } else {
                    [road.from, road.to].map(|id| graph.node(id).level as u8)
                };
                record(levels);
                surface([road.speed_limit; 2], strip.width, &strip.points);
            }
        }
        for node in graph.live_nodes() {
            for sweep in forks::sweeps(graph, node) {
                if ground_only && sweep.line.is_raised() {
                    continue;
                }
                let heights = &sweep.line.heights;
                record([heights[0], heights[heights.len() - 1]].map(|h| h.ceil() as u8));
                surface(sweep.speeds, sweep.width, &sweep.line.points);
            }
        }
        surfaces
    }

    /// Each patch belongs to the deck of its node.
    pub fn layered_junctions(&self, ground_only: bool, mut record: impl FnMut(u8)) -> Vec<f32> {
        let graph = self.world.graph();
        let mut junctions = Vec::new();
        for node in graph.live_nodes() {
            if ground_only && graph.node(node).level != 0 {
                continue;
            }
            let at = graph.node(node).pos;
            for (corners, radius, speed) in junction_patches(graph, node) {
                record(graph.node(node).level as u8);
                junctions.extend([corners.len() as f32, radius, speed, at.x, at.y]);
                junctions.extend(corners.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        junctions
    }
}

#[wasm_bindgen]
impl Sim {
    /// Open ends and one-way arrows for the road tool. Each row gives
    /// x, y, level, unit direction and length. Ends have zero length.
    pub fn road_targets(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut targets = Vec::new();
        for id in graph.live_nodes() {
            if graph.segments_at(id).len() == 1 {
                let node = graph.node(id);
                targets.extend([node.pos.x, node.pos.y, node.level.into(), 0., 0., 0.]);
            }
        }
        for id in graph.live_segments() {
            let road = graph.segment(id);
            if road.backward.is_empty() {
                let path = road.surface();
                let middle = path.length() / 2.;
                let point = path.point_at(middle);
                let dir = path.direction_at(middle);
                let level = graph.height(id, path.param_at(middle));
                targets.extend([point.x, point.y, level, dir.x, dir.y, path.length()]);
            }
        }
        targets
    }

    /// The middle of every piece of road. For each: the number of points,
    /// the speed limit in m/s, the width kerb to kerb in metres, then x, y
    /// for each point.
    pub fn roads(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut roads = Vec::new();
        for segment in graph.live_segments() {
            let road = graph.segment(segment);
            let surface = road.surface();
            roads.extend([
                surface.points().len() as f32,
                road.speed_limit,
                road.lanes().width(),
            ]);
            roads.extend(surface.points().iter().flat_map(|point| [point.x, point.y]));
        }
        roads
    }

    /// The surface of every piece of road between the junctions at its
    /// ends, which `junctions()` covers, as strips, and the sweeps of the
    /// lanes that leave or join a road at a fork (see `forks`). For each:
    /// the number of points, the speed limit in m/s, the width in metres,
    /// then x, y for each point down the middle. A road is one strip, kerb
    /// to kerb, and more where a lane starts or ends at its kerb: those ease
    /// the lane across beside the road before it or after it (see
    /// `tapers`). A sweep is as wide as the road that leaves or joins, and
    /// more strips where its edge eases out; it has the lower speed limit
    /// of the two roads that its lanes join.
    pub fn road_surfaces(&self) -> Vec<f32> {
        self.surfaces_for_view(false)
    }

    /// Leave out the raised pieces when the camera shows their solid decks.
    pub fn surfaces_for_view(&self, ground_only: bool) -> Vec<f32> {
        self.layered_surfaces(ground_only, |_| {})
    }

    /// Count, start speed, width, end speed, then x/y pairs. The two
    /// colours follow the traffic direction through a split or merge.
    pub fn pavement(&self, ground_only: bool) -> Vec<f32> {
        self.layered_pavement(ground_only, |_| {})
    }

    /// Where the roads at each node meet, between the ends of their
    /// surfaces. For each patch: the number of points, the radius of a
    /// round patch there (the narrowest half of any road, which rounds off
    /// a dead end and the outside of a corner), the highest speed limit
    /// there, the x, y of the node, then x, y for each point round the
    /// patch: the least that takes in the kerbs of each road, where its
    /// surface ends and level with the node. A fork has a patch only for
    /// each road that carries on through it. A dead end has no round patch:
    /// the road stops square at its node, as far as it was drawn, so that
    /// a gap cut in a road shows as wide as it is.
    pub fn junctions(&self) -> Vec<f32> {
        self.junctions_for_view(false)
    }

    /// Leave out the raised pieces when the camera shows their solid decks.
    pub fn junctions_for_view(&self, ground_only: bool) -> Vec<f32> {
        self.layered_junctions(ground_only, |_| {})
    }

    /// How wide the roads that the road tool builds are, kerb to kerb, m.
    pub fn road_tool_width(&self) -> f32 {
        self.road_lanes.width()
    }

    /// The lakes, mountains and rivers. For each: its kind (0 a lake, 1 a
    /// mountain, 2 a river), the width of a river in metres or 0, the number
    /// of points, then x, y for each point: round the edge of a lake or a
    /// mountain, down the middle of a river. They never change.
    pub fn terrain(&self) -> Vec<f32> {
        let terrain = self.world.graph().terrain();
        let mut shapes = Vec::new();
        let mut shape = |kind: f32, width: f32, points: &[Vec2]| {
            shapes.extend([kind, width, points.len() as f32]);
            shapes.extend(points.iter().flat_map(|point| [point.x, point.y]));
        };
        for lake in &terrain.lakes {
            shape(SHAPE_LAKE, 0.0, &lake.outline());
        }
        for mountain in &terrain.mountains {
            shape(SHAPE_MOUNTAIN, 0.0, &mountain.outline());
        }
        for river in &terrain.rivers {
            shape(SHAPE_RIVER, river.width, &river.line);
        }
        for fertile in &terrain.fertile {
            shape(SHAPE_FERTILE, 0.0, &fertile.outline());
        }
        shapes
    }

    /// What the ground is at a point: 0 land, 1 water, 2 a mountain.
    pub fn ground_at(&self, x: f32, y: f32) -> u32 {
        match self.world.graph().terrain().ground_at(Vec2::new(x, y)) {
            Ground::Land => 0,
            Ground::Water => 1,
            Ground::Rock => 2,
        }
    }

    /// Every tree: x, y and the radius of its crown. They never change; the
    /// page leaves out those that roads and buildings have taken the place of.
    pub fn trees(&self) -> Vec<f32> {
        let terrain = self.world.graph().terrain();
        // River Crossing replaces the channel after the woods are planted.
        // Leave submerged trees out of the picture, including in old saves.
        let moved_river = self.town.scenario_name() == "river";
        terrain
            .trees
            .iter()
            .filter(|tree| !moved_river || terrain.ground_at(tree.pos) != Ground::Water)
            .flat_map(|tree| [tree.pos.x, tree.pos.y, tree.size])
            .collect()
    }

    /// The stretches of road that are bridges over water. For each: the
    /// number of points, the width of the road in metres, then x, y for each
    /// point down the middle of it. A lane that eases across beside a road
    /// has a bridge of its own, as wide as its strip.
    pub fn bridges(&self) -> Vec<f32> {
        self.bridge_lines(false, false)
    }

    /// Like bridges(), with the speed limit in m/s after the width so the
    /// renderer can choose the structure. Raised decks have their own mesh.
    pub fn bridges_for_view(&self, ground_only: bool) -> Vec<f32> {
        self.bridge_lines(ground_only, true)
    }

    fn bridge_lines(&self, ground_only: bool, with_speed: bool) -> Vec<f32> {
        let graph = self.world.graph();
        let mut bridges = Vec::new();
        for segment in graph.live_segments() {
            if ground_only && super::elevation::top_level(graph, segment) > 0.0 {
                continue;
            }
            let road = graph.segment(segment);
            let wet = graph.terrain().over_water(&road.centre);
            let surface = |from: f32, to: f32| road.surface_between(from, to);
            let speed = with_speed.then_some(road.speed_limit);
            lay_bridges(
                &mut bridges,
                &road.centre,
                &wet,
                road.lanes(),
                speed,
                surface,
            );
            // A lane that eases across beside a road over water lies off
            // the deck of that road, and has one of its own.
            let strips = tapers::road_strips(graph, segment).into_iter();
            for strip in strips.filter(|strip| strip.eases_across()) {
                for points in over_water(graph.terrain(), &strip.points) {
                    bridges.extend([points.len() as f32, strip.width]);
                    bridges.extend(speed);
                    bridges.extend(points.iter().flat_map(|point| [point.x, point.y]));
                }
            }
        }
        bridges
    }

    /// For each line painted on the road: the number of points, a kind,
    /// the speed limit in m/s, then x, y for each point. 0 for the middle
    /// of a two-way road and 2 between two lanes that go the same way,
    /// both of which stop short of junctions, and 1 for the line across the
    /// lanes where traffic waits to enter a junction. 3 for a solid line
    /// between two lanes that part or come together at a fork, from the
    /// fork to where their kerbs part, and between two lanes that lead
    /// different ways over the last stretch before a junction. A line
    /// between lanes goes on through a node where no ways cross.
    /// 5 is the middle of the unused shoulder and 6 is a line just
    /// inside a highway kerb. 7 is the broad dashed divider of a bus lane, 8 its lettering.
    pub fn markings(&self) -> Vec<f32> {
        self.markings_for_view(false)
    }

    /// Leave out the raised pieces when the camera shows their solid decks.
    pub fn markings_for_view(&self, ground_only: bool) -> Vec<f32> {
        self.layered_markings(ground_only, |_| {})
    }

    /// The middle of every lane, between the junctions at its ends. For
    /// each: the number of points, then x, y for each point. The same until
    /// the roads change.
    pub fn lanes(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lanes = Vec::new();
        for segment in graph.live_segments() {
            for edge in graph.segment(segment).edges() {
                let lane = graph.edge(edge);
                let points = lane.path.stretch(lane.lane_start(), lane.lane_end());
                lanes.push(points.len() as f32);
                lanes.extend(points.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        lanes
    }
}

/// The corners of the least convex shape round `points`, anticlockwise with
/// y up (Andrew's monotone chain).
fn convex_hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut hull: Vec<Vec2> = Vec::with_capacity(points.len() + 1);
    let mut half = |pass: &mut dyn Iterator<Item = &Vec2>| {
        let start = hull.len();
        for &point in pass {
            while hull.len() >= start + 2 && {
                let (a, b) = (hull[hull.len() - 2], hull[hull.len() - 1]);
                (b - a).perp_dot(point - a) <= 0.0
            } {
                hull.pop();
            }
            hull.push(point);
        }
        // The last of each half is the first of the other.
        hull.pop();
    };
    // The lower half left to right, then the upper half back.
    half(&mut points.iter());
    half(&mut points.iter().rev());
    hull
}

/// The patches where roads meet at `node`, between the ends of their
/// surfaces, as `Sim::junctions` lays them out: for each, the points round
/// it, the radius of the round patch there and the highest speed limit.
/// One patch for all the roads there, but at a fork only one for each road
/// that carries on through it (see `forks`).
pub(super) fn junction_patches(graph: &Graph, node: NodeId) -> Vec<(Vec<Vec2>, f32, f32)> {
    let Some(through) = forks::roads_through(graph, node) else {
        let roads = graph.segments_at(node);
        return junction_patch(graph, node, &roads, 0.0)
            .into_iter()
            .collect();
    };
    // A fork takes no room from a straight road that carries on through
    // it: the patch reaches a little way along each piece, so that no seam
    // shows where they meet.
    let patches = through.iter();
    patches
        .filter_map(|pair| junction_patch(graph, node, pair, SEAM))
        .collect()
}

/// The patch where `roads` meet at `node`, which reaches at least `reach`
/// metres along each. `None` where there are none.
fn junction_patch(
    graph: &Graph,
    node: NodeId,
    roads: &[SegmentId],
    reach: f32,
) -> Option<(Vec<Vec2>, f32, f32)> {
    let (mut kerbs, mut radius, mut speed) = (Vec::new(), f32::INFINITY, 0.0_f32);
    for &segment in roads {
        let road = graph.segment(segment);
        let (right, left) = tapers::kerbs_at(graph, segment, node);
        radius = radius.min(right.min(left));
        speed = speed.max(road.speed_limit);
        let (from_start, from_end) = graph.setbacks(segment);
        let (end, along) = if road.from == node {
            (0.0, from_start.max(reach))
        } else {
            let length = road.centre.length();
            (length, length - from_end.max(reach))
        };
        for along in [end, along] {
            let (middle, across) = (
                road.centre.point_at(along),
                road.centre.direction_at(along).perp(),
            );
            kerbs.extend([middle + across * right, middle - across * left]);
        }
    }
    // Leave a square end at a dead end or a through seam. A disc here
    // would paint a half circle of the faster surface over the next road.
    if roads.len() == 1
        || (roads.len() == 2
            && graph
                .segment(roads[0])
                .direction_from(node)
                .dot(graph.segment(roads[1]).direction_from(node))
                < -0.98)
    {
        radius = 0.0;
    }
    (!kerbs.is_empty()).then(|| (convex_hull(kerbs), radius, speed))
}

/// How far back to stop each edge stripe, right then left looking out
/// from the node. Leave room for new lanes and for roads that peel away
/// beside this one, even when the through road has no setback of its own.
pub(super) fn edge_gaps(graph: &Graph, segment: SegmentId, node: NodeId, setback: f32) -> [f32; 2] {
    let mut gaps = tapers::beside(graph, segment, node).map(|reach| reach.max(setback));
    let out = graph.segment(segment).direction_from(node);
    for other in graph.segments_at(node) {
        let branch = graph.segment(other);
        if other == segment || out.dot(branch.direction_from(node)) <= 0.0 {
            continue;
        }
        let (a, b) = graph.setbacks(other);
        let (gap, at) = if branch.from == node {
            (a, a)
        } else {
            (b, branch.centre.length() - b)
        };
        let across = branch.centre.point_at(at) - graph.node(node).pos;
        let side = usize::from(out.perp_dot(across) < 0.);
        gaps[side] = gaps[side].max(gap);
    }
    gaps
}

/// Keep the shaded half of a slip road off the through lanes. On a
/// shallow fork its inside kerb can stay under the highway past the turn.
fn shoulder_limit(graph: &Graph, id: SegmentId, node: NodeId, mut at: f32, limit: f32) -> f32 {
    if !junction::is_fork(graph, node) || graph.carries_on(node, id).is_some() {
        return at;
    }
    let ramp = graph.segment(id);
    let step = if node == ramp.from { 1. } else { -1. };
    let Some(main) = graph.segments_at(node).into_iter().find(|&other| {
        let road = graph.segment(other);
        road.area().outside_town()
            && road.direction_from(node).dot(ramp.direction_from(node)) > 0.
            && graph.carries_on(node, other).is_some()
    }) else {
        return at;
    };
    let road = graph.segment(main);
    let (right, left) = road.lanes().kerbs();
    while (limit - at) * step > 0. {
        let kerb = ramp.centre.point_at(at) - ramp.centre.direction_at(at).perp() * LANE_WIDTH;
        let (along, distance) = road.centre.nearest(kerb);
        let side = road
            .centre
            .direction_at(along)
            .perp_dot(kerb - road.centre.point_at(along));
        let reach = if side > 0. { right } else { left };
        if distance >= reach {
            return at;
        }
        at += step;
    }
    limit
}

/// The lines painted on one road, each given to `line` with its kind, as
/// `Sim::markings` lays them out.
pub(super) fn road_markings(
    world: &World,
    segment: SegmentId,
    line: &mut impl FnMut(f32, &[Vec2]),
) {
    let (graph, controls) = (world.graph(), world.controls());
    let road = graph.segment(segment);
    let layout = road.lanes();
    let (start, end) = graph.setbacks(segment);
    let last = road.centre.length() - end;
    if road.backward.is_empty() {
        // A single lane runs on the right of a two-lane strip. Extra
        // lanes by its right kerb leave the unused half on its left.
        if layout.kind() == Lanes::one_way(1) {
            let from = shoulder_limit(graph, segment, road.from, start, last);
            let to = shoulder_limit(graph, segment, road.to, last, from);
            if to > from {
                line(
                    MARKING_SHOULDER,
                    &road.line_between(-LANE_WIDTH / 2., from, to),
                );
            }
        }
    } else {
        line(MARKING_CENTRE, &road.centre.stretch(start, last));
    }
    if road.area().outside_town() {
        tapers::edge_lines(graph, segment, |points| line(MARKING_EDGE, points));
        let (right, left) = layout.kerbs();
        let [r0, l0] = edge_gaps(graph, segment, road.from, start);
        let [l1, r1] = edge_gaps(graph, segment, road.to, end);
        for (offset, from, back) in [(right - 0.5, r0, r1), (0.5 - left, l0, l1)] {
            let to = road.centre.length() - back;
            if to > from {
                line(MARKING_EDGE, &road.line_between(offset, from, to));
            }
        }
    }
    let ways = [
        (true, &road.forward, road.curve),
        (false, &road.backward, road.curve.reversed()),
    ];
    for (forward, lanes, curve) in ways {
        // Halfway between each two lanes side by side: dashed, then solid
        // over the last stretch before a junction where the two lead
        // different ways (art. 72.2 and 77.1).
        for (lane, pair) in (1..).zip(lanes.windows(2)) {
            let halfway = (layout.offset(forward, lane) + layout.offset(forward, lane - 1)) / 2.0;
            let edge = graph.edge(pair[1]);
            let points = Path::along(&curve, halfway);
            let solid_from = edge.lane_end() - lanes::solid_line(graph, pair[1], pair[0]);
            let kind = if graph.bus_only(pair[0]) {
                super::MARKING_BUS
            } else {
                MARKING_LANE
            };
            line(kind, &points.stretch(edge.lane_start(), solid_from));
            if solid_from < edge.lane_end() {
                line(MARKING_SOLID, &points.stretch(solid_from, edge.lane_end()));
            }
        }
        // Traffic waits across all the lanes that arrive at a real
        // junction: not where the road only gains or loses a lane. At a
        // fork it only splits or merges, and waits only where lights or a
        // sign on this road hold its drivers: there the line is painted
        // though the fork takes no room from a road that carries on.
        let (Some(&kerb), Some(&middle)) = (lanes.first(), lanes.last()) else {
            continue;
        };
        if graph.bus_only(kerb) {
            bus_markings(graph.edge(kerb), line);
        }
        let (kerb, middle) = (graph.edge(kerb), graph.edge(middle));
        let node = kerb.to;
        let held =
            || controls.has_lights(graph, node) || controls.sign(graph, node, segment).is_some();
        let waits = if junction::is_fork(graph, node) {
            held()
        } else {
            graph.is_junction(node) && kerb.length - kerb.lane_end() > MARKED_SETBACK
        };
        if waits {
            let at = kerb.lane_end();
            // With y pointing down, `perp` is the right-hand side.
            let side = kerb.path.direction_at(at).perp() * LANE_WIDTH / 2.0;
            let from = middle.path.point_at(middle.lane_end()) - side;
            line(MARKING_STOP, &[from, kerb.path.point_at(at) + side]);
        }
    }
}

/// Stack the letters in travel order, facing the driver. Keep the
/// middle of short lanes and the last 60 m of long ones for arrows.
fn bus_markings(lane: &sim::graph::Edge, line: &mut impl FnMut(f32, &[Vec2])) {
    let length = lane.lane_end() - lane.lane_start();
    if length < 5. {
        return;
    }
    // A 20 m bay has only 6 m between its tapers.
    let scale = (length / 11.).min(1.);
    let first = (length * 0.25).clamp(5.5 * scale, 18.);
    let repeats = ((length - first - 70.) / 100.) as usize;
    for i in 0..=repeats {
        let centre = lane.lane_start() + first + i as f32 * 100.;
        let mut stroke = |ahead: f32, points: &[(f32, f32)]| {
            let points: Vec<_> = points
                .iter()
                .map(|&(x, y)| {
                    let at = centre + (ahead + 1.25 - y) * scale;
                    lane.path.point_at(at) + lane.path.direction_at(at).perp() * (x - 0.9)
                })
                .collect();
            line(super::MARKING_BUS_INK, &points);
        };
        stroke(
            3.2,
            &[
                (0., 2.5),
                (0., 0.),
                (1.45, 0.),
                (1.8, 0.3),
                (1.8, 0.95),
                (1.45, 1.25),
                (0., 1.25),
                (1.45, 1.25),
                (1.8, 1.55),
                (1.8, 2.2),
                (1.45, 2.5),
                (0., 2.5),
            ],
        );
        stroke(
            0.,
            &[
                (0., 0.),
                (0., 2.1),
                (0.4, 2.5),
                (1.4, 2.5),
                (1.8, 2.1),
                (1.8, 0.),
            ],
        );
        stroke(
            -3.2,
            &[
                (1.8, 0.),
                (0.3, 0.),
                (0., 0.3),
                (0., 0.95),
                (0.3, 1.25),
                (1.5, 1.25),
                (1.8, 1.55),
                (1.8, 2.2),
                (1.5, 2.5),
                (0., 2.5),
            ],
        );
    }
}

/// Adds the stretches of a road between each pair of distances in `wet`
/// along `line`, its middle, and a little of the bank at each end, to
/// `bridges`. `surface` gives the middle of its surface between two
/// distances along `line`.
pub(super) fn lay_bridges(
    bridges: &mut Vec<f32>,
    line: &Path,
    wet: &[(f32, f32)],
    lanes: Lanes,
    speed: Option<f32>,
    surface: impl Fn(f32, f32) -> Vec<Vec2>,
) {
    for &(from, to) in wet {
        let from = (from - BRIDGE_ABUTMENT).max(0.0);
        let to = (to + BRIDGE_ABUTMENT).min(line.length());
        let points = surface(from, to);
        bridges.extend([points.len() as f32, lanes.width()]);
        bridges.extend(speed);
        bridges.extend(points.iter().flat_map(|point| [point.x, point.y]));
    }
}

/// The stretches of a line of `points` that are over water, each with the
/// points on the bank within reach of a bridge at each end.
fn over_water<'a>(terrain: &Terrain, points: &'a [Vec2]) -> Vec<&'a [Vec2]> {
    let wet = |at: usize| terrain.ground_at(points[at]) == Ground::Water;
    let near = |at: usize, end: usize| points[at].distance(points[end]) <= BRIDGE_ABUTMENT;
    let (mut stretches, mut at) = (Vec::new(), 0);
    while at < points.len() {
        if !wet(at) {
            at += 1;
            continue;
        }
        let dry = (at..points.len()).find(|&next| !wet(next));
        let last = dry.unwrap_or(points.len()) - 1;
        let from = (0..at).find(|&bank| near(bank, at)).unwrap_or(at);
        let to = (last + 1..points.len()).take_while(|&bank| near(bank, last));
        let to = to.last().unwrap_or(last);
        stretches.push(&points[from..=to]);
        at = to + 1;
    }
    stretches
}
