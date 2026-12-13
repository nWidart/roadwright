//! Estimate a drive with no other traffic or waits for right of way.

use super::{EASY_BRAKING, IdmParams, PARKING_SPEED};
use crate::graph::Graph;
use crate::route::Way;
use crate::vehicle::VehicleClass;

struct Stretch {
    metres: f32,
    limit: f32,
    exit: f32,
}

impl Way {
    /// Time between driveways, including the turns but no waits.
    pub(crate) fn free_drive_time(&self, graph: &Graph, class: VehicleClass) -> f32 {
        let factor = class.speed_factor();
        let mut stretches = Vec::with_capacity(2 * self.edges.len());
        let mut start = self.start;
        for (i, &id) in self.edges.iter().enumerate() {
            let lane = graph.edge(id);
            let limit = class.desired_speed(graph.segment(lane.segment));
            let turn = self.edges.get(i + 1).and_then(|&next| {
                // Search names the kerb lane even for a turn from an inner lane.
                graph
                    .lanes_beside(id)
                    .iter()
                    .filter(|&&entry| class == VehicleClass::Bus || !graph.bus_only(entry))
                    .find_map(|&entry| {
                        graph
                            .turns_for(entry, next, class == VehicleClass::Bus)
                            .next()
                    })
            });
            let end = if turn.is_some() {
                lane.lane_end()
            } else {
                self.stop
            };
            stretches.push(Stretch {
                metres: (end - start).max(0.),
                limit,
                exit: limit,
            });
            if let Some(turn) = turn {
                let speed = limit.min(turn.speed * factor);
                stretches.push(Stretch {
                    metres: turn.length,
                    limit: speed,
                    exit: speed,
                });
                start = graph.edge(turn.exit).lane_start();
            }
        }

        // Work back from the driveway to find how fast the driver can leave
        // each stretch and still brake in time for the next one.
        let mut speed = PARKING_SPEED * factor;
        for part in stretches.iter_mut().rev() {
            part.exit = speed.min(part.limit);
            speed = part
                .limit
                .min((part.exit * part.exit + 2. * EASY_BRAKING * part.metres).sqrt());
        }
        let accel = IdmParams::default().max_accel * class.accel_factor();
        let mut seconds = 0.;
        speed = 0.;
        for part in stretches {
            let exit = part
                .exit
                .min((speed * speed + 2. * accel * part.metres).sqrt());
            seconds += travel_time(part.metres, part.limit, speed, exit, accel);
            speed = exit;
        }
        seconds.max(1.)
    }
}

/// Accelerate to the limit, cruise, then brake. On short stretches
/// acceleration and braking meet before the driver reaches the limit.
pub(super) fn travel_time(metres: f32, limit: f32, start: f32, end: f32, accel: f32) -> f32 {
    if metres <= 0. {
        return 0.;
    }
    let brake = EASY_BRAKING;
    let peak = ((2. * metres * accel * brake + brake * start * start + accel * end * end)
        / (accel + brake))
        .sqrt()
        .min(limit);
    let up = (peak - start) / accel;
    let down = (peak - end) / brake;
    let cruise = metres - (peak + start) * up / 2. - (peak + end) * down / 2.;
    up + down + cruise.max(0.) / peak
}
