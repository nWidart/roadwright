//! Leave room between the leftmost lane and the rest as traffic queues
//! (art. 9.8). Only the drawn position changes. A lane change still needs
//! Motion::shift to tell when the driver has finished moving across.

use super::{DT, STOP_MARGIN, World};
use crate::graph::{Edge, EdgeId, Graph, LANE_WIDTH};
use crate::vehicle::{Motion, Route, Trip, VehicleClass};

/// Bumper gap in a tight queue, m. Fade out over the next 8 m.
const CLOSE: f32 = 7.5;
const FADE: f32 = 8.;
const TRUCK_CLOSE: f32 = 55.;

/// The lane runs straight on through a join between pieces of the same
/// road. Stop at turns, junctions and changes of lane count.
fn continuation(graph: &Graph, edge: EdgeId, ahead: bool) -> Option<EdgeId> {
    let lane = graph.edge(edge);
    let node = if ahead { lane.to } else { lane.from };
    let others = if ahead {
        graph.out_edges(node)
    } else {
        graph.in_edges(node)
    };
    others.iter().copied().find(|&other| {
        let next = graph.edge(other);
        let (from, to) = if ahead { (edge, other) } else { (other, edge) };
        next.segment != lane.segment
            && next.lane == lane.lane
            && graph.lanes_beside(edge).len() == graph.lanes_beside(other).len()
            && graph.turn(from, to).is_some_and(|turn| turn.length < 0.001)
            && !graph.is_junction(node)
    })
}

/// Keep fully to one side up to 2 m/s and return to the centre by 5 m/s.
/// Leave more room to ease back before a turn when still moving.
fn queuing(graph: &Graph, edge: EdgeId, motion: &Motion) -> f32 {
    let slow = ((5. - motion.speed) / 3.).clamp(0., 1.);
    let on_lane = |edge, pos: f32| {
        let lane = graph.edge(edge);
        let mut amount = slow;
        let start = (pos - lane.lane_start()) / motion.length();
        let end = (lane.lane_end() - pos) / (STOP_MARGIN + 0.4 * motion.speed);
        if start < amount && continuation(graph, edge, false).is_none() {
            amount = start.max(0.);
        }
        if end < amount && continuation(graph, edge, true).is_none() {
            amount = end.max(0.);
        }
        amount
    };
    let here = on_lane(edge, motion.pos);
    // On a bend the two stop lines can be different distances ahead.
    // Start the lane change with the old lane's offset.
    if motion.shift != 0.
        && let Some(old) = graph.lane_beside(edge, -motion.shift.signum() as i32)
    {
        let before = on_lane(old, graph.across(edge, old, motion.pos));
        return here + (before - here) * (motion.shift.abs() / LANE_WIDTH).min(1.);
    }
    here
}

/// The lane the driver appears in, counting from the right.
fn position(lane: &Edge, motion: &Motion) -> f32 {
    lane.lane as f32 - motion.shift / LANE_WIDTH
}

/// Trucks following each other stop 50 m apart outside town and 15 m
/// apart on bridges. Allow another 5 m for a crawl.
fn truck_gap(graph: &Graph, behind: EdgeId) -> f32 {
    let lane = graph.edge(behind);
    if graph.area_of(behind).outside_town() {
        TRUCK_CLOSE
    } else if graph.node(lane.from).level > 0 || graph.node(lane.to).level > 0 {
        20.
    } else {
        CLOSE
    }
}

fn proximity(
    graph: &Graph,
    edge: EdgeId,
    me: &Motion,
    other: EdgeId,
    them: &Motion,
    distance: f32,
) -> f32 {
    let (front, behind) = if distance > 0. {
        (them, edge)
    } else {
        (me, other)
    };
    let gap = distance.abs() - front.length();
    let close = |tight: f32| (tight + FADE - gap) / FADE;

    // Cars abreast can just be picking up speed together. Count them
    // fully at a crawl, but no longer by 3 m/s. Blend the two rules
    // as one driver changes lanes.
    let crawl = (3. - me.speed.max(them.speed)) / 2.;
    let apart = position(graph.edge(edge), me) - position(graph.edge(other), them);
    let following = if me.class == VehicleClass::Truck && them.class == VehicleClass::Truck {
        close(truck_gap(graph, behind))
    } else {
        close(CLOSE)
    };
    close(CLOSE).min(crawl).max(following.min(1. - apart.abs()))
}

impl World {
    pub(super) fn rescue_corridor(&self, edge: EdgeId, motion: &Motion) -> f32 {
        let lanes = self.graph.lanes_beside(edge);
        if lanes.len() < 2 || motion.speed >= 5. {
            return 0.;
        }
        let lane = self.graph.edge(edge);
        let own = queuing(&self.graph, edge, motion);
        if own == 0. {
            return 0.;
        }

        let vehicles = self.entities.view::<(&Motion, &Route, &Trip)>();
        let get = |id| vehicles.get(id).expect("queued vehicle exists");
        let reach = VehicleClass::Truck.length()
            + FADE
            + if motion.class == VehicleClass::Truck {
                TRUCK_CLOSE
            } else {
                CLOSE
            };
        let mut nearby = 0_f32;
        let mut check = |other: EdgeId, at: f32| {
            let queue = &self.queues[other.0 as usize];
            let first = queue.partition_point(|&id| get(id).0.pos > at + reach);
            for &id in queue.range(first..) {
                let (them, route, trip) = get(id);
                let distance = them.pos - at;
                if distance < -reach {
                    break;
                }
                if them.speed >= 5. || (other == edge && them.pos == motion.pos) {
                    continue;
                }
                let mut close = proximity(&self.graph, edge, motion, other, them, distance);
                // Give a car pulling out of a driveway two seconds to
                // reach 3 m/s. If still slow, ease in its effect over
                // a second. Ease it out again as the car parks.
                if let Some(stop) = route.stop {
                    let age = self.tick.saturating_sub(trip.spawn_tick) as f32 * DT;
                    close = close.min(age - 2.);
                    if route.next().is_none() {
                        close = close.min((stop - them.pos) / them.length());
                    }
                }
                if close > nearby {
                    nearby = nearby.max(close.min(queuing(&self.graph, other, them)));
                    if nearby >= own {
                        return true;
                    }
                }
            }
            false
        };

        // Look both ways, even across several short pieces of road.
        'lanes: for &other in lanes {
            let at = if other == edge {
                motion.pos
            } else {
                self.graph.across(edge, other, motion.pos)
            };
            if check(other, at) {
                break;
            }
            for ahead in [false, true] {
                let mut current = other;
                let mut distance = if ahead {
                    self.graph.edge(other).length - at
                } else {
                    at
                };
                while distance < reach {
                    let Some(next) = continuation(&self.graph, current, ahead) else {
                        break;
                    };
                    let length = self.graph.edge(next).length;
                    if next == other || length <= 0. {
                        break;
                    }
                    if check(next, if ahead { -distance } else { length + distance }) {
                        break 'lanes;
                    }
                    distance += length;
                    current = next;
                }
            }
        }

        // Lanes count from the right. Follow the driver's drawn position
        // across the dividing line during a lane change.
        let from_left = (lanes.len() - 1) as f32 - position(lane, motion);
        let side = 2. * from_left.clamp(0., 1.) - 1.;
        // Leave the wider bodies of vans and trucks inside their lane.
        let room = match motion.class {
            VehicleClass::Car => 0.7,
            VehicleClass::Van => 0.6,
            VehicleClass::Truck => 0.5,
        };
        side * room * own.min(nearby)
    }
}
