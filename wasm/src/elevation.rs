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

use crate::{SEAM, Sim, junction_patch, options, road_markings};

/// Kinds of line in `raised_roads`, as the second value of each.
const RAISED_SURFACE: f32 = 0.0;
/// A painted line is 1 more than its kind in `Sim::markings`.
const RAISED_MARKING: f32 = 1.0;
/// The middle of a lane of a one-way road, to draw its arrows along.
const RAISED_ONE_WAY: f32 = 4.0;

/// The highest level a road reaches.
fn top_level(graph: &Graph, segment: SegmentId) -> f32 {
    let road = graph.segment(segment);
    graph
        .node(road.from)
        .level
        .max(graph.node(road.to).level)
        .into()
}

/// How high a road is beside `point`, in levels.
fn height_near(graph: &Graph, segment: SegmentId, point: Vec2) -> f32 {
    let centre = &graph.segment(segment).centre;
    graph.height(segment, centre.param_at(centre.nearest(point).0))
}

impl Sim {
    /// How the road tool is to build, at the level chosen.
    pub(crate) fn road_options(&self, reach: f32, assist: bool, straight: bool) -> Options {
        Options {
            level: self.road_level,
            ..options(reach, assist, straight, self.road_lanes)
        }
    }
}

#[wasm_bindgen]
impl Sim {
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

    /// The highest level a road can be at.
    pub fn highest_level(&self) -> i32 {
        HIGHEST.into()
    }

    /// The number of people at which raised roads unlock.
    pub fn elevation_unlocks_at(&self) -> u32 {
        progress::unlocks_at(Unlock::Elevation).unwrap_or(0)
    }

    /// How high the planned road is at each point of `preview_line`, in
    /// levels.
    pub fn preview_heights(&self) -> Vec<f32> {
        self.shown.heights.clone()
    }

    /// The roads that leave the ground, as lines with a height at every
    /// point. For each: the number of points, a kind, the width kerb to kerb
    /// in metres, the speed limit in m/s, then x, y and the height in
    /// levels for each point. The kind is 0 for the surface between the
    /// junctions at its ends, 1 more than its kind in `markings` for a
    /// painted line, and 4 for the middle of a lane of a one-way road.
    pub fn raised_roads(&self) -> Vec<f32> {
        let graph = self.world.graph();
        let mut lines = Vec::new();
        for segment in graph.live_segments().filter(|&s| top_level(graph, s) > 0.0) {
            let road = graph.segment(segment);
            let (width, speed) = (road.lanes().width(), road.speed_limit);
            let mut line = |kind: f32, points: &[Vec2]| {
                lines.extend([points.len() as f32, kind, width, speed]);
                for &point in points {
                    let height = height_near(graph, segment, point);
                    lines.extend([point.x, point.y, height]);
                }
            };
            let (from_start, from_end) = graph.setbacks(segment);
            let (from_start, from_end) = ((from_start - SEAM).max(0.0), (from_end - SEAM).max(0.0));
            let length = road.centre.length();
            line(
                RAISED_SURFACE,
                &road.surface_between(from_start, length - from_end),
            );
            road_markings(graph, segment, &mut |kind, points| {
                line(RAISED_MARKING + kind, points)
            });
            if road.backward.is_empty() {
                for &edge in &road.forward {
                    let lane = graph.edge(edge);
                    line(
                        RAISED_ONE_WAY,
                        &lane.path.stretch(lane.lane_start(), lane.lane_end()),
                    );
                }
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
            let Some((corners, radius, speed)) = junction_patch(graph, node) else {
                continue;
            };
            let at = graph.node(node);
            junctions.extend([corners.len() as f32, at.level.into(), radius, speed]);
            junctions.extend([at.pos.x, at.pos.y]);
            junctions.extend(corners.iter().flat_map(|point| [point.x, point.y]));
        }
        junctions
    }
}

#[cfg(test)]
mod tests {
    use sim::maps;
    use sim::town;
    use sim::world::World;

    use super::*;
    use crate::MARK_PASS;

    const SPEED: f32 = 30.0 / 3.6;

    #[test]
    fn raised_roads_wait_for_their_milestone() {
        let mut sim = Sim::new();
        assert_eq!(sim.elevation_unlocks_at(), 200);
        sim.set_road_level(1);
        assert_eq!(sim.road_level(), 0);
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
