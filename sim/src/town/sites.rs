//! Find room for a building beside a road.

use super::{
    Building, GAP, KERB_CLEARANCE, MOST_PUSH, NoSite, PAVEMENT, PUSH_STEP, Plot, SITE_REACH,
    SITE_STEP, Site,
};
use crate::catalogue::{Area, Model, Placement};
use crate::graph::{Graph, LANE_WIDTH, MAX_LANES, SegmentId};
use crate::route::Door;
use crate::terrain::{Ground, MOUNTAIN_REACH, WATER_REACH};
use glam::Vec2;

// A removed road normally marks a disconnected building. In an old save
// its only road can still be live but barred to driveways. This id is
// never live, so routes and deliveries treat both cases alike.
const DISCONNECTED: SegmentId = SegmentId(u32::MAX);

pub(super) fn access_problem(graph: &Graph, segment: SegmentId) -> Option<NoSite> {
    if !graph.segment_is_live(segment) {
        return Some(NoSite::NoGroundRoad);
    }
    let road = graph.segment(segment);
    if road.area() == Area::Motorway {
        return Some(NoSite::Motorway);
    }
    (graph.node(road.from).level != 0 || graph.node(road.to).level != 0)
        .then_some(NoSite::NoGroundRoad)
}

fn nearby_doors(
    graph: &Graph,
    point: Vec2,
    reach: impl Fn(f32) -> f32,
) -> impl Iterator<Item = (Door, f32)> {
    graph.live_segments().filter_map(move |segment| {
        let road = graph.segment(segment);
        let (along, distance) = road
            .centre
            .nearest_within(point, reach(road.lanes().half_width()))?;
        Some((Door { segment, along }, distance))
    })
}

fn roads_in_reach(graph: &Graph, pos: Vec2, model: Model) -> impl Iterator<Item = (Door, f32)> {
    let reach = door_reach(model);
    nearby_doors(graph, pos, move |_| reach)
        .filter(|(door, _)| access_problem(graph, door.segment).is_none())
}

impl Site {
    /// Keep a standing building when its road goes or becomes a motorway.
    pub(super) fn reconnected(mut self, graph: &Graph) -> Self {
        if access_problem(graph, self.door.segment).is_none() {
            return self;
        }
        if let Some(site) = self.replacement(graph, None) {
            return site;
        }
        if graph.segment_is_live(self.door.segment) {
            self.door.segment = DISCONNECTED;
        }
        self
    }

    /// During a single-road preview, ignore that road for both access and clearance.
    pub(super) fn replacement(self, graph: &Graph, removed: Option<SegmentId>) -> Option<Site> {
        roads_in_reach(graph, self.pos, self.model)
            .filter(|(door, _)| Some(door.segment) != removed)
            .filter_map(|(door, distance)| {
                let kerb = graph.segment(door.segment).centre.point_at(door.along);
                let facing = (kerb - self.pos).normalize_or(self.facing);
                let turned = Site {
                    door,
                    facing,
                    ..self
                };
                // A wide building turned sideways can stick out into traffic.
                let fits = facing == self.facing
                    || facing == -self.facing
                    || !turned.plot().run_over(
                        graph,
                        graph.live_segments().filter(|&id| Some(id) != removed),
                    );
                fits.then_some((turned, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(site, _)| site)
    }
}

/// The sites straight back from a building's road that it could be
/// pushed to, nearest first, in steps of `PUSH_STEP`: from as much as
/// its road is now wider than it was, in `graph`, to `MOST_PUSH` more.
/// The road along the old line determines the push. If it is a motorway,
/// the building needs another road for its drive.
pub(super) fn pushed_back<'a>(
    graph: &'a Graph,
    building: &'a Building,
) -> impl Iterator<Item = Site> + 'a {
    // A road that went is still in the graph, to look up.
    let (now, wider) = if building.door.segment == DISCONNECTED {
        let nearest = graph.nearest_segment(building.pos, door_reach(building.model));
        (nearest.map(|(road, _)| road), 0.0)
    } else {
        let was = graph.segment(building.door.segment);
        let kerb = was.centre.point_at(building.door.along);
        let now = graph.nearest_segment(kerb, 0.5).map(|(road, _)| road);
        let wider = now.map_or(0.0, |now| {
            (graph.segment(now).lanes().half_width() - was.lanes().half_width()).max(0.0)
        });
        (now, wider)
    };
    let steps = (MOST_PUSH / PUSH_STEP) as usize;
    now.into_iter().flat_map(move |now| {
        (0..=steps).filter_map(move |step| {
            let pos = building.pos - building.facing * (wider + step as f32 * PUSH_STEP);
            let (along, _) = graph.segment(now).centre.nearest(pos);
            let site = Site {
                pos,
                door: Door {
                    segment: now,
                    along,
                },
                ..building.site()
            };
            if access_problem(graph, now).is_some() {
                return Some(site.reconnected(graph));
            }
            let nearest = roads_in_reach(graph, pos, site.model).min_by(|a, b| a.1.total_cmp(&b.1));
            nearest
                .is_some_and(|(door, _)| door.segment == now)
                .then_some(site)
        })
    })
}

/// Candidate site for `model` at a specific `(width, depth)` footprint.
pub(super) fn site_with_size(graph: &Graph, point: Vec2, model: Model, size: Vec2) -> Option<Site> {
    let setback = |half_width: f32| half_width + PAVEMENT + size.y / 2.0;
    let reach = |half_width: f32| setback(half_width) + size.y / 2.0 + SITE_REACH;
    // Keep a barred road only to show why the building cannot go there.
    let (Door { segment, along }, ..) = nearby_doors(graph, point, reach)
        .map(|(door, distance)| {
            let barred = access_problem(graph, door.segment).is_some();
            (door, barred, distance)
        })
        .min_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))?;
    let half_width = graph.segment(segment).lanes().half_width();
    let road = &graph.segment(segment).centre;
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
    mine_permit: bool,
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
            if !(terrain.near_mountain(plot.pos, span, MOUNTAIN_REACH)
                || mine_permit && terrain.is_dry(plot.pos, span))
            {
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
