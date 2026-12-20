//! Paint whole segments without rebuilding streets or resetting junction controls.
use crate::graph::{EdgeId, Edit, Graph, SegmentId};
use glam::Vec2;

/// Test the road surface even when zoomed in so far that the kerb
/// is outside the normal snapping distance from the centre line.
fn nearest(
    graph: &Graph,
    roads: impl Iterator<Item = SegmentId>,
    point: Vec2,
    reach: f32,
) -> Option<(SegmentId, f32, bool)> {
    roads
        .filter_map(|id| {
            let road = graph.segment(id);
            let (along, apart) = road
                .centre
                .nearest_within(point, reach.max(road.lanes().half_width()))?;
            // Where streets overlap, the deck covers the street beneath.
            let right = (point - road.centre.point_at(along))
                .dot(road.centre.direction_at(along).perp())
                >= 0.;
            let height = if apart <= super::add_lane::kerb_on(road.lanes(), right) {
                graph.height(id, road.centre.param_at(along))
            } else {
                f32::NEG_INFINITY
            };
            Some(((id, along, right), apart, height))
        })
        .max_by(|a, b| a.2.total_cmp(&b.2).then(b.1.total_cmp(&a.1)))
        .map(|(hit, ..)| hit)
}

pub fn bus_road_at(graph: &Graph, point: Vec2, reach: f32) -> Option<SegmentId> {
    nearest(graph, graph.live_segments(), point, reach).map(|p| p.0)
}

/// Fill the gaps between pointer events. After the first pick only
/// inspect adjoining roads, ignoring the mouths of crossing streets.
fn trace(graph: &Graph, path: &[Vec2], reach: f32) -> Result<Vec<EdgeId>, &'static str> {
    let hint = "Point at the side of a wide town road";
    let &point = path.first().ok_or(hint)?;
    let (first, _, right) = nearest(graph, graph.live_segments(), point, reach).ok_or(hint)?;
    let road = graph.segment(first);
    let mut lanes = vec![road.way(right || road.backward.is_empty())[0]];
    let mut nearby = Vec::new();
    for pair in path.windows(2) {
        let steps = (pair[0].distance(pair[1]) / 4.).ceil().clamp(1., 1024.) as usize;
        for i in 1..=steps {
            let at = pair[0].lerp(pair[1], i as f32 / steps as f32);
            let previous = graph.edge(*lanes.last().unwrap());
            if nearby.is_empty() {
                nearby = graph.segments_at(previous.from);
                nearby.extend(
                    graph
                        .segments_at(previous.to)
                        .into_iter()
                        .filter(|&id| id != previous.segment),
                );
            }
            let Some((id, along, _)) = nearest(graph, nearby.iter().copied(), at, reach) else {
                continue;
            };
            if id == previous.segment {
                continue;
            }
            let road = graph.segment(id);
            let (start, end) = graph.setbacks(id);
            if along < start || along > road.centre.length() - end {
                continue;
            }
            nearby.clear();
            if let Some(back) = lanes
                .iter()
                .position(|&lane| graph.edge(lane).segment == id)
            {
                lanes.truncate(back + 1);
                continue;
            }
            let forward = previous.to == road.from || previous.from == road.to;
            lanes.push(
                *road
                    .way(forward)
                    .first()
                    .ok_or("One-way traffic runs the other way")?,
            );
        }
    }
    Ok(lanes)
}

pub(super) fn allowed(graph: &Graph, id: SegmentId) -> Result<(), &'static str> {
    if graph.segment(id).area().outside_town() {
        return Err("Choose a town road instead of a highway");
    }
    if crate::roundabout::is_ring(graph, id) {
        return Err("Choose a road outside the roundabout");
    }
    Ok(())
}

/// The first kerb chooses add or remove for the whole stroke. Already
/// matching segments can be crossed without paying for them again.
pub fn bus_lanes(graph: &Graph, path: &[Vec2], reach: f32) -> Result<Edit, &'static str> {
    let lanes = trace(graph, path, reach)?;
    let reserve = !graph.bus_only(lanes[0]);
    let mut edit = Edit::default();
    for lane in lanes {
        let id = graph.edge(lane).segment;
        if reserve {
            allowed(graph, id)?;
        }
        if reserve && graph.lanes_beside(lane).len() < 2 {
            return Err("Need two lanes this way · Upgrade or add a lane first");
        }
        if graph.bus_only(lane) != reserve {
            edit.bus_lanes.push((lane, reserve));
        }
    }
    Ok(edit)
}
