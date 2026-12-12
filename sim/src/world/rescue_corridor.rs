//! Leave room between the leftmost lane and the rest as traffic queues
//! (art. 9.8). Only the drawn position changes. A lane change still needs
//! Motion::shift to tell when the driver has finished moving across.

use super::{STOP_MARGIN, World};
use crate::graph::{Edge, EdgeId, LANE_WIDTH};
use crate::vehicle::{Motion, VehicleClass};

/// Distance between fronts in a tight queue, m. Ease back to the
/// centre as they pull apart, up to REACH.
const CLOSE: f32 = 12.;
const REACH: f32 = 20.;

/// Keep fully to one side up to 2 m/s and return to the centre by 5 m/s.
/// Ease in and out at the ends of the lane to meet the turn on its path.
fn queuing(lane: &Edge, motion: &Motion) -> f32 {
    let slow = (5. - motion.speed) / 3.;
    let start = (motion.pos - lane.lane_start()) / motion.length();
    let end = (lane.lane_end() - motion.pos) / STOP_MARGIN;
    slow.min(start).min(end).clamp(0., 1.)
}

impl World {
    pub(super) fn rescue_corridor(&self, edge: EdgeId, motion: &Motion) -> f32 {
        let lanes = self.graph.lanes_beside(edge);
        if lanes.len() < 2 {
            return 0.;
        }
        let lane = self.graph.edge(edge);
        let own = queuing(lane, motion);
        if own == 0. {
            return 0.;
        }

        // Look only at the nearby part of each queue, including drivers
        // behind us. A lone driver waiting at a light stays in the middle.
        let vehicles = self.entities.view::<&Motion>();
        let get = |id| vehicles.get(id).expect("queued vehicle exists");
        let mut nearby = 0_f32;
        'lanes: for &other in lanes {
            let queue = &self.queues[other.0 as usize];
            if queue.is_empty() {
                continue;
            }
            let at = if other == edge {
                motion.pos
            } else {
                self.graph.across(edge, other, motion.pos)
            };
            let first = queue.partition_point(|&id| get(id).pos > at + REACH);
            for &id in queue.range(first..) {
                let them = get(id);
                if them.pos < at - REACH {
                    break;
                }
                if other == edge && them.pos == motion.pos {
                    continue;
                }
                let close = (REACH - (them.pos - at).abs()) / (REACH - CLOSE);
                nearby = nearby.max(close.min(queuing(self.graph.edge(other), them)));
                if nearby >= own {
                    break 'lanes;
                }
            }
        }

        // Lanes count from the right. Follow the driver's drawn position
        // across the dividing line during a lane change.
        let from_left = (lanes.len() - 1 - lane.lane as usize) as f32 + motion.shift / LANE_WIDTH;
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
