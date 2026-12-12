//! Plan a tight bend followed by a straight road to the pointer.

use super::snapping::anchor_at_level;
use super::{Anchor, MIN_RADIUS, Options, STRAIGHT_ON, STREET_ROOM};
use crate::curve::{Bezier, Path};
use crate::graph::Graph;
use glam::Vec2;
use std::f32::consts::TAU;

/// Result of planning a smooth short-turn road (compact circular turn + straight
/// exit leg) from a known start point and heading to the pointer.
#[derive(Clone, Debug)]
pub struct ShortTurn {
    pub pieces: Vec<Bezier>,
    pub end_anchor: Anchor,
    pub end_point: Vec2,
    pub end_heading: Vec2,
    pub angle_deg: f32,
    pub length: f32,
}

/// Splits a circular arc of radius `r` around `centre`, starting at unit radial
/// `start_radial`, turning by `sweep` radians (> 0) in direction `side` (+1 right
/// / clockwise in y-down, -1 left / counter-clockwise), into exact cubic Beziers.
fn arc_beziers(centre: Vec2, r: f32, start_radial: Vec2, sweep: f32, side: f32) -> Vec<Bezier> {
    let pieces = ((sweep.to_degrees() / 90.0).ceil() as usize).clamp(1, 3);
    let step = sweep / pieces as f32;
    let k = (4.0 / 3.0) * libm::tanf(step / 4.0) * r;
    let mut out = Vec::with_capacity(pieces);
    for i in 0..pieces {
        let a0 = side * step * i as f32;
        let a1 = side * step * (i + 1) as f32;
        let r0 = start_radial.rotate(Vec2::from_angle(a0));
        let r1 = start_radial.rotate(Vec2::from_angle(a1));
        let t0 = r0.perp() * side;
        let t1 = r1.perp() * side;
        let p0 = centre + r0 * r;
        let p3 = centre + r1 * r;
        out.push(Bezier([p0, p0 + t0 * k, p3 - t1 * k, p3]));
    }
    out
}

/// Plans a smooth short-turn road from `from` leaving along `heading` toward
/// `pointer`: straight if nearly ahead, crisp rounded 90° turn when angle
/// snapping is on and the pointer pulls sideways, or a smooth compact circular
/// turn + tangent straight leg for any free angle.
pub fn short_turn(
    graph: &Graph,
    from: Vec2,
    heading: Vec2,
    pointer: Vec2,
    options: Options,
) -> Option<ShortTurn> {
    let end_anchor = anchor_at_level(graph, pointer, options.reach(), options.level);
    turn_to(from, heading, end_anchor.point(graph), end_anchor, options)
}

pub(super) fn turn_to(
    from: Vec2,
    heading: Vec2,
    target: Vec2,
    end_anchor: Anchor,
    options: Options,
) -> Option<ShortTurn> {
    let delta = target - from;
    if delta.length() < STREET_ROOM {
        return None;
    }
    let h = heading.normalize();
    let fwd = delta.dot(h);
    let lat = delta.dot(h.perp());

    // Nearly straight ahead: build a single straight road.
    if fwd > STREET_ROOM
        && (lat.abs() < 4.0 || libm::atan2f(lat.abs(), fwd).to_degrees() < STRAIGHT_ON)
    {
        let end = if end_anchor.is_free() && options.assist {
            from + h * fwd
        } else {
            target
        };
        let straight = Bezier::straight(from, end);
        let length = Path::along(&straight, 0.0).length();
        return Some(ShortTurn {
            pieces: vec![straight],
            end_anchor,
            end_point: end,
            end_heading: (end - from).normalize_or(h),
            angle_deg: 0.0,
            length,
        });
    }

    let side = if lat >= 0.0 { 1.0 } else { -1.0 };
    let perp = h.perp() * side;

    // With angle snapping on and the pointer ahead and sideways, produce a
    // crisp short-radius 90° rounded turn + straight leg (matching city-builder
    // quick-turn ergonomics).
    if options.assist && end_anchor.is_free() && fwd >= MIN_RADIUS && lat.abs() >= MIN_RADIUS {
        let r = 32.0_f32.min(fwd).min(lat.abs()).max(MIN_RADIUS);
        let mut pieces = Vec::new();
        let (t0, r_use) = if fwd - r >= STREET_ROOM {
            let t0 = from + h * (fwd - r);
            pieces.push(Bezier::straight(from, t0));
            (t0, r)
        } else {
            (from, fwd.min(36.0).min(lat.abs()).max(MIN_RADIUS))
        };
        let centre = t0 + perp * r_use;
        let arc = arc_beziers(centre, r_use, -perp, std::f32::consts::FRAC_PI_2, side);
        let t1 = arc.last().unwrap().0[3];
        pieces.extend(arc);
        let out_len = lat.abs() - r_use;
        let end = if out_len >= STREET_ROOM {
            let end = t1 + perp * out_len;
            pieces.push(Bezier::straight(t1, end));
            end
        } else {
            t1
        };
        let length: f32 = pieces.iter().map(|b| Path::along(b, 0.0).length()).sum();
        return Some(ShortTurn {
            pieces,
            end_anchor: Anchor::Free(end),
            end_point: end,
            end_heading: perp,
            angle_deg: 90.0,
            length,
        });
    }

    // Free-angle short turn: circle of compact radius tangent to `h` at `from`,
    // exiting tangentially straight toward `target`.
    let r = 30.0_f32.min(delta.length() * 0.42).max(MIN_RADIUS);
    let centre = from + perp * r;
    let to_target = target - centre;
    let dist = to_target.length();
    if dist <= r + 2.0 {
        return None;
    }
    let alpha = libm::acosf((r / dist).clamp(-1.0, 1.0));
    let dir_to_target = to_target / dist;
    let exit_radial = dir_to_target.rotate(Vec2::from_angle(-side * alpha));
    let start_radial = -perp;
    let raw_angle = start_radial.angle_to(exit_radial) * side;
    let sweep = raw_angle.rem_euclid(TAU);
    if sweep < 0.04 || sweep.to_degrees() > 260.0 {
        return None;
    }
    let mut pieces = arc_beziers(centre, r, start_radial, sweep, side);
    let t_pt = pieces.last().unwrap().0[3];
    let exit_heading = (exit_radial.perp() * side).normalize();
    let end = if t_pt.distance(target) >= STREET_ROOM {
        pieces.push(Bezier::straight(t_pt, target));
        target
    } else {
        t_pt
    };
    let length: f32 = pieces.iter().map(|b| Path::along(b, 0.0).length()).sum();
    Some(ShortTurn {
        pieces,
        end_anchor,
        end_point: end,
        end_heading: exit_heading,
        angle_deg: sweep.to_degrees(),
        length,
    })
}
