//! Find the lanes that lead furthest along a route.

use super::{FAR_ENOUGH, LOOK_AHEAD};
use crate::graph::{EdgeId, Graph};
use crate::lanes;
use crate::vehicle::Route;

/// Settles which lane of the next road the lane a vehicle is in leads to:
/// of those it turns onto, the one that takes them furthest their way, by
/// `reach`, and the one their route names if no other takes them further.
/// If it leads nowhere on that road, the next edge stays a lane of that road
/// that the vehicle cannot turn into, and the vehicle has to move over before
/// the junction.
pub(super) fn settle_next(graph: &Graph, route: &mut Route) {
    let (here, leg) = (route.edge(), route.leg);
    let Some(next) = route.next() else {
        if let Some(drive) = route.drive {
            route.stop = Some(drive.door.on(graph, here));
        }
        return;
    };
    // A paint stroke may have changed the lane since this trip was planned.
    let kerb = graph.way_of(next);
    if graph.bus_only(kerb) {
        route.edges[leg + 1] = graph.route_lane(kerb, route.bus);
    }
    let next = route.edges[leg + 1];
    let mut best: Option<(u32, EdgeId)> = None;
    for turn in graph.turns_for(here, next, route.bus) {
        let far = reach_by(graph, route, leg + 1, turn.exit, 0.0);
        if best.is_none_or(|(most, _)| far > most || (far == most && turn.exit == next)) {
            best = Some((far, turn.exit));
        }
    }
    if let Some((_, exit)) = best {
        route.edges[leg + 1] = exit;
        if leg + 2 == route.edges.len()
            && let Some(drive) = route.drive
        {
            route.stop = Some(drive.door.on(graph, exit));
        }
    }
}

/// How many roads of their route a driver on `route` can follow from
/// `lane` without moving over: `FAR_ENOUGH` once that takes them
/// `LOOK_AHEAD` beyond the end of it, or to where their trip ends. There is
/// little room to move over on short pieces of road, as on a ring, so a
/// driver picks their lane before them. A lane that leads nowhere at all is
/// worse than one that only leads elsewhere.
pub(super) fn reach(graph: &Graph, route: &Route, lane: EdgeId) -> u32 {
    if (!route.bus && graph.bus_only(lane))
        || (route.next().is_some() && graph.turns(lane).is_empty())
    {
        return 0;
    }
    reach_on(graph, route, route.leg + 1, lane, 0.0)
}

/// `reach` from `lane`, counting it, with `leg` the leg of `route` after
/// it and `far` how far it ends beyond the lane the driver is in, m.
fn reach_on(graph: &Graph, route: &Route, leg: usize, lane: EdgeId, far: f32) -> u32 {
    let Some(&next) = route.edges.get(leg) else {
        // One who pulls in at the end of their trip does so from the kerb.
        let kerb = route.stop.is_none()
            || route.drive.map_or_else(
                || graph.route_lane(lane, route.bus) == lane,
                |d| d.lane(graph, lane) == lane,
            );
        return if kerb { FAR_ENOUGH } else { 1 };
    };
    let mut most = 0;
    for turn in graph.turns_for(lane, next, route.bus) {
        let far = reach_by(graph, route, leg, turn.exit, far);
        if far == FAR_ENOUGH {
            return FAR_ENOUGH;
        }
        most = most.max(far);
    }
    most + 1
}

/// `reach` from `exit`, leg `leg` of `route`, onto which a lane turns that
/// ends `far` beyond the lane the driver is in.
fn reach_by(graph: &Graph, route: &Route, leg: usize, exit: EdgeId, far: f32) -> u32 {
    let onto = graph.edge(exit);
    let end = if leg + 1 == route.edges.len()
        && let Some(drive) = route.drive
    {
        drive.door.on(graph, exit)
    } else {
        onto.lane_end()
    };
    let far = far + end - onto.lane_start();
    // Only up to a solid line on it is there room to move over (art.
    // 72.2), so a driver looks as far beyond it. Worked out only where it
    // can tell, as it costs most.
    let solid = || {
        [-1, 1]
            .into_iter()
            .filter_map(|step| graph.lane_beside(exit, step))
            .map(|other| lanes::solid_line(graph, exit, other))
            .fold(0.0, f32::max)
    };
    if far >= LOOK_AHEAD && (far >= LOOK_AHEAD + lanes::SOLID_LINE || far - solid() >= LOOK_AHEAD) {
        FAR_ENOUGH
    } else {
        reach_on(graph, route, leg + 1, exit, far)
    }
}
