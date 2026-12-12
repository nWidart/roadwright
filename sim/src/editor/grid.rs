//! Fit a grid of blocks to a drag or a chosen axis.

use super::snapping::{arms, on_ground, roomy_anchor};
use super::{Anchor, COVERED, GRID_ALIGN, MOST_BLOCKS, Options, STREET_ROOM};
use crate::curve::{Bezier, Path};
use crate::graph::{Graph, Lanes, SegmentId};
use glam::Vec2;

/// Standard grid block spacings, m: each fits two buildings of its size
/// across a strip with kerb clearance and room to spare.
pub const GRID_NARROW: f32 = 64.0;
pub const GRID_MEDIUM: f32 = 92.0;
pub const GRID_WIDE: f32 = 128.0;

/// A block of streets dragged out from one corner to the other.
#[derive(Clone, Debug)]
pub struct Grid {
    /// The corner the drag started from.
    pub corner: Vec2,
    /// How many blocks there are each way, and how big they are, m: first
    /// along the road the grid lines up with, then across it.
    pub blocks: (u32, u32),
    pub size: (f32, f32),
    /// Each line of the grid, leaving out what is road already.
    pub pieces: Vec<Bezier>,
    /// Lane configuration for each entry in `pieces` (matching index-for-index).
    pub piece_lanes: Vec<Lanes>,
}

/// Lays out a grid from `from` to the pointer, of blocks about `block`
/// metres across. The grid lines up with the road it starts on, or else the
/// nearest road. With help, a corner dragged onto a road fits the blocks in
/// up to it.
pub fn grid(graph: &Graph, from: Vec2, pointer: Vec2, block: f32, options: Options) -> Grid {
    let start = roomy_anchor(graph, from, options.reach());
    let corner = start.point(graph);
    let along = grid_direction(graph, start, corner);
    let (far, fitted) = match roomy_anchor(graph, pointer, options.reach()) {
        Anchor::Free(_) => (pointer, false),
        _ if !options.assist => (pointer, false),
        end => (end.point(graph), true),
    };
    // The number of blocks, their size and the way they go, one side at a
    // time.
    let side = |direction: Vec2| {
        let extent = (far - corner).dot(direction);
        let way = if extent < 0.0 { -direction } else { direction };
        let count = (extent.abs() / block).round().clamp(1.0, MOST_BLOCKS);
        let fit = extent.abs() / count;
        let size = if fitted && fit >= STREET_ROOM {
            fit
        } else {
            block
        };
        (count as u32, size, way)
    };
    let (count_along, size_along, way_along) = side(along);
    let (count_across, size_across, way_across) = side(along.perp());
    let (long, wide) = (
        way_along * size_along * count_along as f32,
        way_across * size_across * count_across as f32,
    );

    // Every other line runs the other way, so that a grid of one-way
    // streets takes traffic both ways.
    let line = |at: Vec2, to: Vec2, step: u32| {
        if step.is_multiple_of(2) {
            (at, to)
        } else {
            (to, at)
        }
    };
    let mut lines = Vec::new();
    for step in 0..=count_along {
        let at = corner + way_along * size_along * step as f32;
        lines.push(line(at, at + wide, step));
    }
    for step in 0..=count_across {
        let at = corner + way_across * size_across * step as f32;
        lines.push(line(at, at + long, step));
    }
    let pieces: Vec<Bezier> = lines
        .into_iter()
        .flat_map(|(from, to)| open_stretches(graph, from, to))
        .map(|(from, to)| Bezier::straight(from, to))
        .collect();
    let piece_lanes = vec![options.lanes; pieces.len()];
    Grid {
        corner,
        blocks: (count_along, count_across),
        size: (size_along, size_across),
        pieces,
        piece_lanes,
    }
}

/// Lays out a 3-click grid from a player-dragged baseline (`origin` to
/// `axis_end`) expanded perpendicularly toward `expand_to`, with blocks
/// at least `block` metres wide and rounded outer corners when space allows.
///
/// With one-way lanes in `options`, only the streets inside are one-way:
/// the roads round the edge (with their rounded corners) are two-way.
pub fn grid_from_axis(
    graph: &Graph,
    origin: Vec2,
    axis_end: Vec2,
    expand_to: Vec2,
    block: f32,
    options: Options,
) -> Grid {
    let start = roomy_anchor(graph, origin, options.reach());
    let corner = start.point(graph);
    let raw_axis = axis_end - corner;
    let axis_len = raw_axis.length();
    let along = if axis_len > 1.0 {
        raw_axis / axis_len
    } else {
        Vec2::X
    };
    let min_block = block.max(STREET_ROOM);
    let count_along = (axis_len / min_block).round().clamp(1.0, MOST_BLOCKS) as u32;
    // Keep strip interspacing fixed at the chosen density so Narrow, Medium
    // and Wide always produce distinct, predictable block widths.
    let size_along = min_block;
    let perp = along.perp();
    let across_signed = (expand_to - corner).dot(perp);
    let way_across = if across_signed < 0.0 { -perp } else { perp };
    let across_len = across_signed.abs();
    // Click 3 extrudes the parallel grid strips to the dragged length without
    // adding interior cross-streets parallel to the baseline.
    let count_across = 1u32;
    let size_across = across_len.max(min_block);

    let long_len = size_along * count_along as f32;
    let wide_len = size_across;
    let long = along * long_len;
    let wide = way_across * wide_len;

    let lanes_per_dir = options.lanes.forward.max(1);
    let one_way = options.lanes.backward == 0;
    let outer_lanes = if one_way {
        Lanes::two_way(lanes_per_dir)
    } else {
        options.lanes
    };
    let inner_lanes = if one_way {
        Lanes::one_way(lanes_per_dir)
    } else {
        outer_lanes
    };

    // Round the four outer corners when each block is spacious enough that
    // the corner fillet leaves clean room before the first interior junction.
    let fillet = (size_along.min(size_across) * 0.18).clamp(12.0, 16.0);
    let round_corners = size_along >= fillet + STREET_ROOM + 4.0
        && size_across >= fillet + STREET_ROOM + 4.0
        && long_len >= 2.0 * fillet + STREET_ROOM
        && wide_len >= 2.0 * fillet + STREET_ROOM;

    let orient = |at: Vec2, to: Vec2, step: u32| {
        if step.is_multiple_of(2) {
            (at, to)
        } else {
            (to, at)
        }
    };

    let mut pieces = Vec::new();
    let mut piece_lanes = Vec::new();
    let mut push_line = |a: Vec2, b: Vec2, lanes: Lanes| {
        for (from, to) in open_stretches(graph, a, b) {
            pieces.push(Bezier::straight(from, to));
            piece_lanes.push(lanes);
        }
    };

    // 1. Lay the outer perimeter first so all outer edges are built with
    //    `outer_lanes` (always two-way) before interior ribs join them.
    for step in [0, count_along] {
        let base = corner + along * (size_along * step as f32);
        let (a, b) = if round_corners {
            (
                base + way_across * fillet,
                base + wide - way_across * fillet,
            )
        } else {
            (base, base + wide)
        };
        let (from, to) = orient(a, b, step);
        push_line(from, to, outer_lanes);
    }
    for step in [0, 1] {
        let base = corner + way_across * (wide_len * step as f32);
        let (a, b) = if round_corners {
            (base + along * fillet, base + long - along * fillet)
        } else {
            (base, base + long)
        };
        let (from, to) = orient(a, b, step);
        push_line(from, to, outer_lanes);
    }
    // 2. Lay interior parallel ribs (spaced by density along the baseline,
    //    one-way alternating when the lanes are one-way) with NO interior
    //    cross-streets cutting across them.
    for step in 1..count_along {
        let base = corner + along * (size_along * step as f32);
        let (from, to) = orient(base, base + wide, step);
        push_line(from, to, inner_lanes);
    }

    if round_corners {
        // Four exact quarter-circle fillets connecting the outer edges (two-way).
        let k = 0.5522848 * fillet;
        let c00 = corner;
        let c10 = corner + long;
        let c01 = corner + wide;
        let c11 = corner + long + wide;
        let corners = [
            (
                c00 + way_across * fillet,
                -way_across,
                c00 + along * fillet,
                along,
            ),
            (
                c10 - along * fillet,
                along,
                c10 + way_across * fillet,
                way_across,
            ),
            (
                c11 - way_across * fillet,
                way_across,
                c11 - along * fillet,
                -along,
            ),
            (
                c01 + along * fillet,
                -along,
                c01 - way_across * fillet,
                -way_across,
            ),
        ];
        for (p0, d0, p3, d1) in corners {
            pieces.push(Bezier([p0, p0 + d0 * k, p3 - d1 * k, p3]));
            piece_lanes.push(outer_lanes);
        }
    }

    Grid {
        corner,
        blocks: (count_along, count_across),
        size: (size_along, size_across),
        pieces,
        piece_lanes,
    }
}

/// The way a grid that starts at `anchor` lines up.
fn grid_direction(graph: &Graph, anchor: Anchor, corner: Vec2) -> Vec2 {
    let on_road =
        |segment: SegmentId, along: f32| graph.segment(segment).centre.direction_at(along);
    match anchor {
        Anchor::Road { segment, along } => on_road(segment, along),
        Anchor::Node(_) => arms(graph, anchor).first().copied().unwrap_or(Vec2::X),
        Anchor::Free(_) => graph
            .nearest_segment(corner, GRID_ALIGN)
            .map_or(Vec2::X, |(segment, along)| on_road(segment, along)),
    }
}

/// The stretches of the straight line from `from` to `to` that no road
/// runs along already, each long enough to be a road.
fn open_stretches(graph: &Graph, from: Vec2, to: Vec2) -> Vec<(Vec2, Vec2)> {
    let (direction, length) = ((to - from).normalize(), from.distance(to));
    // Only roads that come near the line can run along it.
    let middle = from.lerp(to, 0.5);
    let near: Vec<&Path> = graph
        .live_segments()
        .filter(|&segment| on_ground(graph, segment))
        .map(|segment| &graph.segment(segment).centre)
        .filter(|centre| centre.may_reach(middle, length / 2.0 + COVERED))
        .collect();
    if near.is_empty() {
        return vec![(from, to)];
    }
    let steps = length.ceil() as usize;
    let points: Vec<(Vec2, bool)> = (0..=steps)
        .map(|step| {
            let point = from.lerp(to, step as f32 / steps as f32);
            let covered = near.iter().any(|centre| {
                centre
                    .nearest_within(point, COVERED)
                    .is_some_and(|(along, _)| {
                        centre.direction_at(along).dot(direction).abs() > 0.99
                    })
            });
            (point, covered)
        })
        .collect();
    let mut stretches = Vec::new();
    let mut first = 0;
    for run in points.chunk_by(|a, b| a.1 == b.1) {
        if !run[0].1 {
            // Reach one step into the road on either side, so as to join it.
            let last = (first + run.len()).min(points.len() - 1);
            stretches.push((points[first.saturating_sub(1)].0, points[last].0));
        }
        first += run.len();
    }
    stretches.retain(|(from, to)| from.distance(*to) >= STREET_ROOM);
    stretches
}
