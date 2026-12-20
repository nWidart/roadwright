//! Raised roads: the level the road tool builds at, and the roads above the
//! ground laid out for drawing on top of the rest.
//!
//! The page draws every road on the ground as before, then the raised ones
//! again over them, level by level, with their shadows and pillars. So
//! only what is raised needs laying out here.

use glam::Vec2;
use sim::elevation::{HIGHEST, LOWEST};
use sim::graph::{Graph, SegmentId};
use sim::progress::{self, Unlock};
use wasm_bindgen::prelude::*;

use sim::editor::Options;

use crate::{Sim, forks, junction_patches, options, road_markings, tapers};

/// Kinds of line in `raised_roads`, as the second value of each.
const RAISED_SURFACE: f32 = 0.0;
/// A painted line is 1 more than its kind in `Sim::markings`.
const RAISED_MARKING: f32 = 1.0;

/// The highest level a road reaches.
pub(super) fn top_level(graph: &Graph, segment: SegmentId) -> f32 {
    let road = graph.segment(segment);
    graph
        .node(road.from)
        .level
        .max(graph.node(road.to).level)
        .into()
}

/// How high a road is beside `point`, in levels.
pub(super) fn height_near(graph: &Graph, segment: SegmentId, point: Vec2) -> f32 {
    let centre = &graph.segment(segment).centre;
    graph.height(segment, centre.param_at(centre.nearest(point).0))
}

impl Sim {
    pub fn live_road(&self, road: u32) -> bool {
        self.world.graph().segment_is_live(SegmentId(road))
    }

    pub fn paint_matches(&self, road: u32, x: f32, y: f32, reach: f32) -> bool {
        sim::upgrade::bus_road_at(self.world.graph(), Vec2::new(x, y), reach)
            == Some(SegmentId(road))
    }

    pub fn overlay_heights(&self, lanes: bool) -> Vec<f32> {
        let graph = self.world.graph();
        let mut heights = Vec::new();
        for id in graph.live_segments() {
            let road = graph.segment(id);
            if lanes {
                for edge in road.edges() {
                    let lane = graph.edge(edge);
                    heights.extend(
                        lane.path
                            .stretch(lane.lane_start(), lane.lane_end())
                            .into_iter()
                            .map(|p| graph.path_level(edge, p, false)),
                    );
                }
            } else {
                heights.extend(road.surface().params().iter().map(|&t| graph.height(id, t)));
            }
        }
        heights
    }

    pub fn road_ids(&self) -> Vec<u32> {
        self.world.graph().live_segments().map(|id| id.0).collect()
    }

    pub fn road_heights(&self, road: u32, line: &[f32]) -> Option<Vec<f32>> {
        let graph = self.world.graph();
        let id = SegmentId(road);
        graph.segment_is_live(id).then(|| {
            line.as_chunks::<2>()
                .0
                .iter()
                .map(|&[x, y]| height_near(graph, id, Vec2::new(x, y)))
                .collect()
        })
    }

    /// Both ends in traffic order for each centre line on the native map.
    pub fn road_end_levels(&self) -> Vec<u8> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .flat_map(|id| {
                let road = graph.segment(id);
                [road.from, road.to].map(|node| graph.node(node).level as u8)
            })
            .collect()
    }

    /// The phone recreates the tool from its pin on each drag update.
    pub fn street_radius(&mut self, radius: Option<f32>) {
        self.road_held = radius.is_some();
        if let Some(radius) = radius {
            self.road_hold = radius.clamp(sim::editor::MIN_RADIUS, sim::editor::MOST_HOLD);
        }
    }

    /// How the road tool is to build, at the level chosen.
    pub(crate) fn road_options(&self, reach: f32, assist: bool, straight: bool) -> Options {
        Options {
            level: self.road_level,
            flipped: self.road_flipped,
            slip_lane: self.slip_lane,
            hold: self.road_held.then_some(self.road_hold),
            ..options(reach, assist, straight, self.road_lanes)
        }
    }
}

#[wasm_bindgen]
impl Sim {
    /// Read the snapped level without committing a click or refreshing traffic.
    pub fn preview_start_level(&self) -> i32 {
        self.shown.start_level.unwrap_or(self.road_level).into()
    }

    /// The level of the next point the road tool puts down: 0 on the
    /// ground, 1 or 2 up.
    pub fn road_level(&self) -> i32 {
        self.road_level.into()
    }

    /// Sets the level of the next point the road tool puts down, kept
    /// between the lowest and the highest. Only the ground until raised
    /// roads unlock.
    pub fn set_road_level(&mut self, level: i32) {
        let level = level.clamp(LOWEST.into(), HIGHEST.into()) as i8;
        self.road_level = if self.is_unlocked(Unlock::Elevation) {
            level
        } else {
            0
        };
    }

    /// Metres between two road levels.
    pub fn level_height(&self) -> f32 {
        sim::elevation::LEVEL_HEIGHT
    }

    /// The highest level a road can be at.
    pub fn highest_level(&self) -> i32 {
        HIGHEST.into()
    }

    /// The number of people at which raised roads unlock.
    pub fn elevation_unlocks_at(&self) -> u32 {
        progress::unlocks_at(Unlock::Elevation).unwrap_or(0)
    }

    /// How high the planned road is at each point of `preview_line`, in
    /// levels. For a layout, the two end levels of each road in
    /// `preview_lines`, in the same order.
    pub fn preview_heights(&self) -> Vec<f32> {
        self.shown.heights.clone()
    }

    /// The roads that leave the ground, as lines with a height at every
    /// point. For each: the number of points, a kind, the width kerb to kerb
    /// in metres, the speed limit in m/s, then x, y and the height in
    /// levels for each point. The kind is 0 for the surface between the
    /// junctions at its ends and for a sweep at a fork, as in
    /// `road_surfaces`, 1 more than its kind in `markings` for a painted
    /// line. A line painted through a node has no width.
    pub fn raised_roads(&self) -> Vec<f32> {
        self.raised_paths(false)
    }

    /// Like raised_roads, with a second speed after the first to give
    /// the material at each end of a sweep.
    pub fn raised_pavement(&self) -> Vec<f32> {
        self.raised_paths(true)
    }

    fn raised_paths(&self, blend: bool) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lines = Vec::new();
        let through =
            |lines: &mut Vec<f32>, head: [f32; 2], line: &forks::Line, speeds: [f32; 2]| {
                lines.push(line.points.len() as f32);
                lines.extend(head);
                if blend {
                    lines.extend(speeds);
                } else {
                    lines.push(line.speed);
                }
                for (point, height) in line.points.iter().zip(&line.heights) {
                    lines.extend([point.x, point.y, *height]);
                }
            };
        // The sweeps come first, so that the roads they join are drawn
        // over them.
        for node in graph.live_nodes() {
            let sweeps = forks::sweeps(graph, node).into_iter();
            for sweep in sweeps.filter(|sweep| sweep.line.is_raised()) {
                through(
                    &mut lines,
                    [RAISED_SURFACE, sweep.width],
                    &sweep.line,
                    sweep.speeds,
                );
            }
        }
        for segment in graph.live_segments().filter(|&s| top_level(graph, s) > 0.0) {
            let road = graph.segment(segment);
            let (width, speed) = (road.lanes().width(), road.speed_limit);
            // A strip of this road. `road_at` tells which road each of its
            // points lies on or beside: the point is as high as that road.
            let mut strip =
                |kind: f32, width: f32, points: &[Vec2], road_at: &dyn Fn(usize) -> SegmentId| {
                    lines.extend([points.len() as f32, kind, width, speed]);
                    if blend {
                        lines.push(speed);
                    }
                    for (at, &point) in points.iter().enumerate() {
                        let height = height_near(graph, road_at(at), point);
                        lines.extend([point.x, point.y, height]);
                    }
                };
            for surface in tapers::road_strips(graph, segment) {
                let road_at = |at: usize| surface.road_at(at, segment);
                strip(RAISED_SURFACE, surface.width, &surface.points, &road_at);
            }
            let mut line = |kind: f32, points: &[Vec2]| strip(kind, width, points, &|_| segment);
            road_markings(&self.world, segment, &mut |kind, points| {
                line(RAISED_MARKING + kind, points)
            });
        }
        for node in graph.live_nodes() {
            let paint = forks::paint(graph, node).into_iter();
            for (kind, line) in paint.filter(|(_, line)| line.is_raised()) {
                through(
                    &mut lines,
                    [RAISED_MARKING + kind, 0.0],
                    &line,
                    [line.speed; 2],
                );
            }
        }
        lines
    }

    /// The highest level each road reaches, in the order of `roads`.
    pub fn road_levels(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .map(|segment| top_level(graph, segment))
            .collect()
    }

    /// The highest level each lane reaches, in the order of `lanes`.
    pub fn lane_levels(&self) -> Vec<f32> {
        let graph = self.world.graph();
        graph
            .live_segments()
            .flat_map(|segment| {
                let level = top_level(graph, segment);
                graph.segment(segment).edges().map(move |_| level)
            })
            .collect()
    }

    /// Where raised roads meet, laid out as `junctions` lays them out with
    /// the level after the number of points: the number of points, the
    /// level, the radius of the round patch, the highest speed limit, the
    /// x, y of the node, then x, y for each point round the patch.
    pub fn raised_junctions(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut junctions = Vec::new();
        for node in graph
            .live_nodes()
            .filter(|&node| graph.node(node).level != 0)
        {
            let at = graph.node(node);
            for (corners, radius, speed) in junction_patches(graph, node) {
                junctions.extend([corners.len() as f32, at.level.into(), radius, speed]);
                junctions.extend([at.pos.x, at.pos.y]);
                junctions.extend(corners.iter().flat_map(|point| [point.x, point.y]));
            }
        }
        junctions
    }
}

#[cfg(test)]
mod tests {
    use sim::graph::Lanes;
    use sim::maps;
    use sim::town;
    use sim::world::World;

    use super::*;
    use crate::{MARK_PASS, SEAM};

    const SPEED: f32 = 30.0 / 3.6;

    #[test]
    fn raised_roads_wait_for_their_milestone() {
        let mut sim = Sim::new();
        assert_eq!(sim.elevation_unlocks_at(), 5);
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 0);
    }

    #[test]
    fn the_heights_of_a_flipped_ramp_run_from_the_pointer_to_the_first_click() {
        let world = World::new(maps::demo_country());
        let town = town::demo(world.graph());
        let mut sim = Sim::with(world, town);
        sim.step();
        sim.road_lanes = Lanes::one_way(1);
        sim.set_road_flipped(true);
        // Started on the ground, with the pointer a level up: the traffic
        // runs down from the pointer. The page turns the two ends round to
        // name the levels in the order they were put down.
        sim.road_click(75.0, 30.0, 5.0, false, true, SPEED);
        sim.set_road_level(1);
        sim.road_preview(75.0, 90.0, 5.0, false, true, SPEED);
        let (line, heights) = (sim.preview_line(), sim.preview_heights());
        assert_eq!((line[0], line[1]), (75.0, 90.0));
        assert_eq!((heights.first(), heights.last()), (Some(&1.0), Some(&0.0)));
    }

    #[test]
    fn a_bridge_is_built_at_the_level_chosen_and_laid_out_to_draw() {
        let world = World::new(maps::demo_country());
        let town = town::demo(world.graph());
        let mut sim = Sim::with(world, town);
        sim.step();
        assert!(sim.town.most_people() >= 200);
        assert!(sim.raised_roads().is_empty());

        // Up a ramp, over the street along y = 150, and down again.
        sim.road_click(75.0, 30.0, 5.0, false, true, SPEED);
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 1);
        assert!(sim.road_click(75.0, 90.0, 5.0, false, true, SPEED));
        sim.road_preview(75.0, 210.0, 5.0, false, true, 8.0);
        assert_eq!(sim.preview_heights().first(), Some(&1.0));
        assert!(
            sim.preview_marks()
                .chunks(3)
                .any(|mark| mark[2] == MARK_PASS)
        );
        assert!(sim.road_click(75.0, 210.0, 5.0, false, true, SPEED));
        sim.set_road_level(0);
        assert!(sim.road_click(75.0, 270.0, 5.0, false, true, SPEED));
        sim.road_stop();

        assert!(sim.surfaces_for_view(true).len() < sim.road_surfaces().len());
        assert!(sim.markings_for_view(true).len() < sim.markings().len());
        assert!(sim.junctions_for_view(true).len() < sim.junctions().len());
        // Three pieces leave the ground, and meet at two junctions up there.
        let raised = sim.raised_roads();
        let (mut at, mut surfaces) = (0, 0);
        while at < raised.len() {
            surfaces += usize::from(raised[at + 1] == RAISED_SURFACE);
            let points = raised[at + 4..at + 4 + 3 * raised[at] as usize].chunks(3);
            assert!(
                points
                    .into_iter()
                    .all(|point| (0.0..=1.0).contains(&point[2]))
            );
            at += 4 + 3 * raised[at] as usize;
        }
        assert_eq!(surfaces, 3);
        let junctions = sim.raised_junctions();
        assert_eq!(junctions[1], 1.0);
        assert_eq!(
            sim.road_levels()
                .iter()
                .filter(|&&level| level == 1.0)
                .count(),
            3
        );
    }

    #[test]
    fn the_lane_off_a_raised_road_onto_a_slip_road_is_a_sweep_that_comes_down_with_it() {
        use crate::forks::tests::{lines, runs_between, sim_of, slip_road, slip_way};
        use sim::graph::{LANE_WIDTH, Lanes};

        let (graph, fork) = slip_road(Lanes::one_way(2), true, 1);
        let way = slip_way(&graph, fork);
        let (lane_in, lane_out) = (graph.edge(way.entry), graph.edge(way.exit));
        let (from, to) = (lane_in.lane_end(), lane_out.lane_start());
        // The sweep is the slip road carried back, and the lane of a slip
        // road lies half a lane to the right of its middle.
        let middle = |lane: &sim::graph::Edge, at: f32| {
            lane.path.point_at(at) - lane.path.direction_at(at).perp() * LANE_WIDTH / 2.0
        };
        let (start, end) = (middle(lane_in, from), middle(lane_out, to));
        let low = graph.lane_height(way.exit, to);
        assert!((0.3..0.9).contains(&low), "{low}");
        let sim = sim_of(graph);

        let painted = sim.raised_pavement();
        let colours = lines(&painted, 5, 3);
        assert_eq!(colours[0].0[2..], [2. * LANE_WIDTH, 14., 8.]);
        let raised = sim.raised_roads();
        let is_sweep = |(head, points): &(&[f32], Vec<glam::Vec3>)| {
            head[1] == RAISED_SURFACE && runs_between(points, start, end)
        };
        let laid = lines(&raised, 4, 3);
        // It is listed before the roads, which are drawn over it.
        assert!(is_sweep(&laid[0]));
        let mut sweeps = laid.into_iter().filter(is_sweep);
        let (head, points) = sweeps.next().expect("a sweep");
        assert!(sweeps.next().is_none());
        assert_eq!(head[2..], [2.0 * LANE_WIDTH, 8.0]);
        // It leaves the road at its level and comes down evenly to where
        // the slip road is by then.
        let heights: Vec<f32> = points.iter().map(|point| point.z).collect();
        assert_eq!(heights[0], 1.0);
        assert!((heights[heights.len() - 1] - low).abs() < 1e-4);
        assert!(heights.windows(2).all(|pair| pair[1] <= pair[0]));
        // The patch of the fork up there only covers the seam between
        // the pieces of the road that carries on.
        let junctions = sim.raised_junctions();
        let mut at_fork = (lines(&junctions, 6, 2).into_iter())
            .filter(|(head, _)| Vec2::new(head[4], head[5]).length() < 0.01);
        let (_, corners) = at_fork.next().expect("a patch");
        assert!(at_fork.next().is_none());
        assert!(corners.iter().all(|corner| corner.x.abs() <= SEAM + 0.01));
    }

    #[test]
    fn every_lane_of_a_raised_road_is_on_its_deck_from_where_it_starts_to_where_it_ends() {
        use crate::forks::tests::{clear_of, lines, sim_of, slip_road};
        use crate::tapers::tests::sides_of_lanes;
        use sim::graph::Lanes;

        for (lanes, leaving) in [(Lanes::one_way(2), true), (Lanes::two_way(2), false)] {
            let (graph, _) = slip_road(lanes, leaving, 1);
            let places = sides_of_lanes(&graph);
            let sim = sim_of(graph);
            let raised = sim.raised_roads();
            let strips: Vec<(Vec<Vec2>, f32)> = (lines(&raised, 4, 3).into_iter())
                .filter(|(head, _)| head[1] == RAISED_SURFACE)
                .map(|(head, points)| (points.iter().map(|at| at.truncate()).collect(), head[2]))
                .collect();
            for place in places {
                let clear = clear_of(&strips, place);
                assert!(clear <= 0.0, "{lanes:?}: {place} is {clear} m off the deck");
            }
        }
    }

    #[test]
    fn the_solid_line_beside_a_raised_slip_road_comes_down_with_it() {
        use crate::MARKING_SOLID;
        use crate::forks::tests::{lines, sim_of, slip_road};
        use sim::graph::Lanes;

        let (graph, _) = slip_road(Lanes::one_way(2), true, 1);
        let sim = sim_of(graph);
        let raised = sim.raised_roads();
        let lines = lines(&raised, 4, 3);
        let mut solid =
            (lines.iter()).filter(|(head, _)| head[1] == RAISED_MARKING + MARKING_SOLID);
        let (_, points) = solid.next().expect("a solid line");
        assert!(solid.next().is_none());
        assert!(
            sim.turn_arrows()
                .chunks_exact(sim.floats_per_lane())
                .any(|s| s[7] > 0. && s[7] < 1.)
        );
        let heights: Vec<f32> = points.iter().map(|point| point.z).collect();
        assert_eq!(heights[0], 1.0);
        assert!(heights[heights.len() - 1] < 1.0);
        assert!(heights.windows(2).all(|pair| pair[1] <= pair[0]));
    }

    #[test]
    fn the_surface_of_a_raised_bend_wider_on_one_side_ends_level_with_its_middle() {
        let (graph, road) = crate::tests::bend_wider_outside(1);
        let centre = graph.segment(road).centre.clone();
        let sim = Sim::with(World::new(graph), town::Town::new());
        let raised = sim.raised_roads();
        assert_eq!(raised[1], RAISED_SURFACE);
        let last = 4 + 3 * (raised[0] as usize - 1);
        let end = Vec2::new(raised[last], raised[last + 1]);
        let off = crate::tests::along_from(&centre, centre.length(), end);
        assert!(off < 0.2, "{off} m from the end");
    }
}
