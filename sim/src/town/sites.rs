//! Find room for a building beside a road.

use super::{
    Building, GAP, KERB_CLEARANCE, MOST_PUSH, NoSite, PAVEMENT, PUSH_STEP, Plot, SITE_REACH,
    SITE_STEP, Site,
};
use crate::catalogue::{Model, Placement};
use crate::graph::{Graph, LANE_WIDTH, MAX_LANES, MOST_LANES, SegmentId};
use crate::route::Door;
use crate::terrain::{Ground, MOUNTAIN_REACH, WATER_REACH};
use glam::Vec2;

/// The sites straight back from a building's road that it could be
/// pushed to, nearest first, in steps of `PUSH_STEP`: from as much as
/// its road is now wider than it was, in `graph`, to `MOST_PUSH` more.
/// Its door is on the road that is in the place of its road now, the
/// same one or one built along the same line. None if there is no
/// such road.
pub(super) fn pushed_back<'a>(
    graph: &'a Graph,
    building: &'a Building,
) -> impl Iterator<Item = Site> + 'a {
    // A road that went is still in the graph, to look up.
    let was = graph.segment(building.door.segment);
    let kerb = was.centre.point_at(building.door.along);
    let now = graph.nearest_segment(kerb, 0.5).map(|(road, _)| road);
    let wider = now.map_or(0.0, |now| {
        let half_width = |road: SegmentId| graph.segment(road).lanes().half_width();
        (half_width(now) - was.lanes().half_width()).max(0.0)
    });
    let steps = (MOST_PUSH / PUSH_STEP) as usize;
    now.into_iter().flat_map(move |now| {
        (0..=steps).map(move |step| {
            let pos = building.pos - building.facing * (wider + step as f32 * PUSH_STEP);
            let (along, _) = graph.segment(now).centre.nearest(pos);
            Site {
                pos,
                door: Door {
                    segment: now,
                    along,
                },
                ..building.site()
            }
        })
    })
}

/// Candidate site for `model` at a specific `(width, depth)` footprint.
pub(super) fn site_with_size(graph: &Graph, point: Vec2, model: Model, size: Vec2) -> Option<Site> {
    let setback = |half_width: f32| half_width + PAVEMENT + size.y / 2.0;
    let reach = |half_width: f32| setback(half_width) + size.y / 2.0 + SITE_REACH;
    let widest = MOST_LANES as f32 * LANE_WIDTH;
    let (segment, along) = graph.nearest_segment(point, reach(widest))?;
    let half_width = graph.segment(segment).lanes().half_width();
    let road = &graph.segment(segment).centre;
    if road.point_at(along).distance(point) > reach(half_width) {
        return None;
    }
    let setback = setback(half_width);
    let (from_start, from_end) = graph.setbacks(segment);
    let margin = size.x / 2.0 + 1.0;
    let (first, last) = (from_start + margin, road.length() - from_end - margin);
    let along = ((along / SITE_STEP).round() * SITE_STEP).clamp(first.min(last), last.max(first));
    let (kerb, across) = (road.point_at(along), road.direction_at(along).perp());
    let side = if (point - kerb).dot(across) < 0.0 {
        -1.0
    } else {
        1.0
    };
    Some(Site {
        model,
        pos: kerb + across * side * setback,
        facing: -across * side,
        size,
        door: Door { segment, along },
    })
}

/// Why `plot` has no room: locked map tile, terrain rule (fertile/mountain/
/// water), dry land check, a road on it, or another building too close.
pub(super) fn no_room(
    graph: &Graph,
    model: Model,
    plot: &Plot,
    mut others: impl Iterator<Item = Plot>,
) -> Option<NoSite> {
    let terrain = graph.terrain();
    let span = plot.half.x.max(plot.half.y) * 2.0;
    if !terrain.tiles.footprint_unlocked(plot.pos, span) {
        return Some(NoSite::LockedTile);
    }
    if !terrain.is_flat() {
        let corners = [
            (0.0, 0.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ];
        for (across, back) in corners {
            match terrain.ground_at(plot.point(across, back)) {
                Ground::Land => {}
                Ground::Water => return Some(NoSite::Water),
                Ground::Rock => return Some(NoSite::Rock),
            }
        }
    }
    match model.spec().placement {
        Placement::DryLand => {}
        Placement::Fertile => {
            if !terrain.is_fertile(plot.pos, span) {
                return Some(NoSite::NeedsFertile);
            }
        }
        Placement::NearMountain => {
            if !terrain.near_mountain(plot.pos, span, MOUNTAIN_REACH) {
                return Some(NoSite::NeedsMountain);
            }
        }
        Placement::NearWater => {
            if !terrain.near_water(plot.pos, span, WATER_REACH) {
                return Some(NoSite::NeedsWater);
            }
        }
    }
    if plot.on_a_road(graph, KERB_CLEARANCE) {
        return Some(NoSite::Road);
    }
    let crowded = others.any(|other| plot.crowds(&other, GAP));
    crowded.then_some(NoSite::Building)
}

/// How far from the middle of a building of `model` its road may be.
pub(super) fn door_reach(model: Model) -> f32 {
    MAX_LANES as f32 * LANE_WIDTH + PAVEMENT + model.size().y / 2.0 + 4.0
}
