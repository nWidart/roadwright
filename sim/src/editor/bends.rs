//! Fit a straight line or a bend between the ends of a road.

use super::snapping::{
    Guide, arms, clear_of_junctions, dead_end_heading, fork_heading, onto_ray, round_direction,
    slip_heading,
};
use super::{
    Anchor, BEND_PULL, JOIN, MIN_RADIUS, MOST_HOLD, MOST_TURN, Options, ROUND_JOIN, STRAIGHT_ON,
    Shape, TURN_BACK, off_junction,
};
use crate::curve::{Arc, Bezier, Path};
use crate::graph::Graph;
use glam::Vec2;
use std::f32::consts::TAU;

/// `curve`, if it bends no more tightly than a road can.
fn sound(curve: Bezier) -> Option<Bezier> {
    (curve.tightest_radius() >= MIN_RADIUS).then_some(curve)
}

/// The shape of a road along `arc`, if a road can go that way: no further
/// round than `MOST_TURN`, and no tighter than `MIN_RADIUS`.
fn along_arc(arc: Arc) -> Option<Shape> {
    let fits = arc.turn.abs() <= MOST_TURN.to_radians() && arc.radius >= MIN_RADIUS;
    fits.then_some(Shape::Arc(arc))
}

/// The arc that leaves `from` along `heading` and passes through `to`, if a
/// road can go that way (see `along_arc`). Straight ahead, it is a straight
/// road.
fn arc_through(from: Vec2, heading: Vec2, to: Vec2) -> Option<Shape> {
    match Arc::through(from, heading, to) {
        Some(arc) => along_arc(arc),
        None => {
            let ahead = heading.dot(to - from) >= 0.0;
            ahead.then(|| Shape::Curve(Bezier::arc_to(from, heading, to)))
        }
    }
}

/// The arc of `radius` that leaves `from` along `heading` and turns to the
/// right if `side` is 1, or to the left if it is -1, as far as the place on
/// its circle nearest `to`, and no further than `MOST_TURN`.
fn arc_round(from: Vec2, heading: Vec2, radius: f32, side: f32, to: Vec2) -> Option<Arc> {
    let heading = heading.try_normalize()?;
    // With y pointing down, `perp` is the right-hand side.
    let centre = from + heading.perp() * (radius * side);
    let spoke = (to - centre).try_normalize()?;
    // How far round the circle from `from` that place is, the way the arc
    // turns.
    let round = ((from - centre).angle_to(spoke) * side).rem_euclid(TAU);
    Some(Arc {
        start: from,
        heading,
        radius,
        turn: round.min(MOST_TURN.to_radians()) * side,
    })
}

/// The bend that a road carries on from where it leaves `start` along
/// `heading`: the radius of the road that arrives there that way, if that
/// road is an arc of a circle, and the side it turns to, 1 for the right
/// and -1 for the left. Worked out from the road each time: nothing about
/// a bend is kept.
fn bend_before(graph: &Graph, start: Anchor, heading: Vec2) -> Option<(f32, f32)> {
    let Anchor::Node(node) = start else {
        return None;
    };
    graph.segments_at(node).into_iter().find_map(|segment| {
        let road = graph.segment(segment);
        // The road as it arrives at the node.
        let arc = match road.to == node {
            true => road.curve.as_arc()?,
            false => road.curve.reversed().as_arc()?,
        };
        // To within a degree.
        let carries_on = arc.direction(1.0).dot(heading) > 0.9998;
        carries_on.then_some((arc.radius, arc.turn.signum()))
    })
}

/// Whether a road that leaves `from` along `heading` for `to` goes
/// straight ahead, to within `STRAIGHT_ON`.
fn straight_ahead(from: Vec2, heading: Vec2, to: Vec2) -> bool {
    heading.angle_to(to - from).abs().to_degrees() < STRAIGHT_ON
}

/// With help, the arc from `start` along `heading` on round the circle of
/// the bend that the road carries on from, as far as the place on it
/// nearest the pointer: where the pointer is close to that circle (see
/// `BEND_PULL`), on the side that the bend turns to, and not straight
/// ahead. Returns the arc and its end, in open ground.
pub(super) fn on_bend_before(
    graph: &Graph,
    start: Anchor,
    heading: Vec2,
    pointer: Vec2,
    options: Options,
) -> Option<(Shape, Anchor)> {
    let from = start.point(graph);
    if !options.assist || options.straight || straight_ahead(from, heading, pointer) {
        return None;
    }
    let (radius, side) = bend_before(graph, start, heading)?;
    let arc = arc_round(from, heading, radius, side, pointer)?;
    let same_way = heading.perp_dot(pointer - from) * side > 0.0;
    let close = (pointer.distance(arc.centre()) - radius).abs() <= BEND_PULL * options.reach();
    let arc = along_arc(arc).filter(|_| same_way && close)?;
    Some((arc, Anchor::Free(arc.end())))
}

/// The direction in which a one-way road is drawn out of the side of the
/// road at `anchor` to leave along its traffic as a slip road, on the side
/// of the pointer, wherever on that side the pointer is. Only while a
/// radius is held: the pointer then says nothing about the direction.
pub(super) fn leaves_along(
    graph: &Graph,
    anchor: Anchor,
    pointer: Vec2,
    options: Options,
) -> Option<Vec2> {
    let Anchor::Road { segment, along } = anchor else {
        return None;
    };
    options.held()?;
    let ahead = graph.segment(segment).centre.direction_at(along);
    [ahead, -ahead]
        .into_iter()
        .find_map(|drawn| slip_heading(graph, anchor, drawn, pointer, options, true))
}

/// The places between `low` and `high` where `off` changes sign, looked for
/// in `steps` equal steps: each to within a hair, on the side of `low`. A
/// place where `off` has no value is not one.
fn sign_changes(low: f32, high: f32, steps: usize, off: impl Fn(f32) -> Option<f32>) -> Vec<f32> {
    let place = |step: usize| low + (high - low) * step as f32 / steps as f32;
    let offs: Vec<Option<f32>> = (0..=steps).map(|step| off(place(step))).collect();
    let mut found = Vec::new();
    for step in 0..steps {
        let (Some(mut off_near), Some(off_far)) = (offs[step], offs[step + 1]) else {
            continue;
        };
        if off_near * off_far > 0.0 {
            continue;
        }
        let (mut near, mut far) = (place(step), place(step + 1));
        for _ in 0..16 {
            let middle = (near + far) / 2.0;
            match off(middle) {
                Some(off) if off * off_near > 0.0 => (near, off_near) = (middle, off),
                _ => far = middle,
            }
        }
        found.push(near);
    }
    found
}

/// Where the circle round `centre` meets what is at `anchor`. A junction,
/// if the circle passes within `JOIN` of it. A road, at the place nearest
/// the anchor, and within `reach` of it along the road, where the circle
/// crosses the middle of the road or comes within `JOIN` of it.
fn circle_meets(
    graph: &Graph,
    centre: Vec2,
    radius: f32,
    anchor: Anchor,
    reach: f32,
) -> Option<Anchor> {
    let off = |point: Vec2| point.distance(centre) - radius;
    let (segment, along) = match anchor {
        Anchor::Free(_) => return None,
        Anchor::Node(node) => {
            return (off(graph.node(node).pos).abs() <= JOIN).then_some(anchor);
        }
        Anchor::Road { segment, along } => (segment, along),
    };
    let middle = &graph.segment(segment).centre;
    let off_at = |along: f32| off(middle.point_at(along));
    // The places to look at: within reach, and clear of the junctions at
    // the ends of the road.
    let (low, high) = clear_of_junctions(graph, segment);
    let (low, high) = (low.max(along - reach), high.min(along + reach));
    if low > high {
        return None;
    }
    // Between a place inside the circle and one outside it, the circle
    // crosses the road.
    let steps = (high - low).ceil().max(1.0) as usize;
    let mut places = sign_changes(low, high, steps, |along| Some(off_at(along)));
    if places.is_empty() {
        // The circle may only touch the road, or stop just short of it: at
        // the place where it comes closest.
        let (mut near, mut far) = (low, high);
        for _ in 0..24 {
            let third = (far - near) / 3.0;
            if off_at(near + third).abs() < off_at(far - third).abs() {
                far -= third;
            } else {
                near += third;
            }
        }
        let closest = (near + far) / 2.0;
        if off_at(closest).abs() <= JOIN {
            places.push(closest);
        }
    }
    places
        .into_iter()
        .min_by(|a, b| (a - along).abs().total_cmp(&(b - along).abs()))
        .map(|along| Anchor::Road { segment, along })
}

/// The road from `start` to the pointer while a radius is held: the arc of
/// that radius that leaves along `heading`, on the side of the pointer, as
/// far as the place on its circle nearest the pointer. It ends on one of
/// `by`, the junction or the roads that the pointer is by, only where the
/// circle goes there: the radius does not give way. `None` with no radius
/// held, and with the pointer straight ahead, where the road is straight.
/// Returns the arc and what its end is on.
pub(super) fn held_arc(
    graph: &Graph,
    start: Anchor,
    heading: Vec2,
    pointer: Vec2,
    by: [Option<Anchor>; 2],
    options: Options,
) -> Option<(Shape, Anchor)> {
    let radius = options.held()?;
    let from = start.point(graph);
    if straight_ahead(from, heading, pointer) {
        return None;
    }
    let side = heading.perp_dot(pointer - from).signum();
    let free = arc_round(from, heading, radius, side, pointer)?;
    let joined = by
        .into_iter()
        .flatten()
        .filter(|&anchor| anchor != start)
        .filter_map(|anchor| circle_meets(graph, free.centre(), radius, anchor, options.reach()))
        .find_map(|anchor| {
            let to = anchor.point(graph);
            let arc = arc_round(from, heading, radius, side, to)?;
            // Not where the arc would have to go on past `MOST_TURN`.
            (arc.point(1.0).distance(to) <= JOIN).then_some((arc, anchor))
        });
    let (arc, end) = joined.unwrap_or((free, Anchor::Free(free.point(1.0))));
    Some((Shape::Arc(arc), end))
}

/// The next radius to hold after `radius`: the next step larger if `up`,
/// else the next smaller. The steps are 5 m apart up to 50 m, 10 m apart up
/// to 200 m and 25 m apart beyond, from `MIN_RADIUS` to `MOST_HOLD`.
pub fn hold_step(radius: f32, up: bool) -> f32 {
    let step = |radius: f32| match radius {
        radius if radius < 50.0 => 5.0,
        radius if radius < 200.0 => 10.0,
        _ => 25.0,
    };
    // A hair past the radius, so that a radius on a step goes to the next.
    let radius = if up { radius + 0.01 } else { radius - 0.01 };
    let steps = radius / step(radius);
    let next = if up {
        steps.floor() + 1.0
    } else {
        steps.ceil() - 1.0
    };
    (next * step(radius)).clamp(MIN_RADIUS, MOST_HOLD)
}

/// The arc from `start` round to the side of the road that `end` is on,
/// where a one-way road drawn that way would run into that road as a slip
/// road: the place within reach of `end` along the road where the arc
/// arrives along the traffic there, within `ROUND_JOIN`. The arc leaves
/// along `heading`. With no heading, it leaves the side of the road that
/// `start` is on along its traffic, as a slip road too, but not to turn
/// back (see `TURN_BACK`). Returns the arc and where it ends.
fn round_join(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    end: Anchor,
    options: Options,
) -> Option<(Shape, Anchor)> {
    let Anchor::Road { segment, along } = end else {
        return None;
    };
    let from = start.point(graph);
    let given = heading.is_some();
    let turns_back = |arc: &Arc| (arc.turn.abs().to_degrees() - 180.0).abs() <= TURN_BACK;
    let headings = match (heading, start) {
        (Some(heading), _) => vec![heading],
        (None, Anchor::Road { segment, along }) => {
            let ahead = graph.segment(segment).centre.direction_at(along);
            vec![ahead, -ahead]
        }
        (None, _) => Vec::new(),
    };
    // An arc is on the side of its centre of every road that it leaves or
    // runs into along, so that is the side of the traffic it has to be on.
    let slips_along = |anchor: Anchor, drawn: Vec2, arc: &Arc| {
        slip_heading(graph, anchor, drawn, arc.centre(), options, anchor == start)
    };
    let on_road = |along: f32| Anchor::Road { segment, along };
    // How far off the traffic there the arc to the place `along` the road
    // arrives, rad.
    let off = |heading: Vec2, along: f32| {
        let arc = Arc::through(from, heading, on_road(along).point(graph))?;
        let arrives = arc.direction(1.0);
        Some(arrives.angle_to(slips_along(on_road(along), arrives, &arc)?))
    };
    // The places to look at: within reach, and with room for a piece of
    // road between each and the ends of the road.
    let room = off_junction(graph, segment);
    let low = room.max(along - options.reach());
    let high = (graph.segment(segment).centre.length() - room).min(along + options.reach());
    if low > high {
        return None;
    }
    let steps = ((high - low) / 2.0).ceil().max(1.0) as usize;
    let mut found: Option<(f32, Shape)> = None;
    for heading in headings {
        // Between two places where the arc arrives to one side of the
        // traffic and to the other, there is one where it arrives along it.
        for near in sign_changes(low, high, steps, |along| off(heading, along)) {
            let along_traffic =
                off(heading, near).is_some_and(|off| off.abs() <= ROUND_JOIN.to_radians());
            let to = on_road(near).point(graph);
            let shape = Arc::through(from, heading, to)
                .filter(|_| along_traffic)
                .filter(|arc| given || !turns_back(arc))
                .filter(|arc| {
                    !matches!(start, Anchor::Road { .. })
                        || slips_along(start, heading, arc).is_some()
                })
                .and_then(along_arc);
            let nearer = found.is_none_or(|(best, _)| (near - along).abs() < (best - along).abs());
            if let (Some(shape), true) = (shape, nearer) {
                found = Some((near, shape));
            }
        }
    }
    let (along, shape) = found?;
    Some((shape, on_road(along)))
}

/// Chooses the shape of the road, and may move a free end, or slide an end
/// along the road it is on, to straighten the road, square it up or make
/// it round. The shape runs the way the road is drawn, from `start` to
/// `end`, and so does `heading`. `beside` is the place on the side of a
/// road that the pointer is by, if the road is one-way. A free end stays
/// within reach of `pointer`.
#[allow(clippy::too_many_arguments)]
pub(super) fn shape(
    graph: &Graph,
    start: Anchor,
    heading: Option<Vec2>,
    end: Anchor,
    beside: Option<Anchor>,
    guides: &[Guide],
    pointer: Vec2,
    options: Options,
) -> (Shape, Anchor, Option<(Vec2, Vec2)>) {
    // A one-way road brought round to the side of a road runs into it as
    // an arc, where there is one close by.
    let round = (options.assist && !options.straight)
        .then(|| round_join(graph, start, heading, beside?, options))
        .flatten();
    if let Some((arc, end)) = round {
        return (arc, end, None);
    }
    let (from, to) = (start.point(graph), end.point(graph));
    let straight = |from: Vec2, to: Vec2| Shape::Curve(Bezier::straight(from, to));
    // The direction to arrive in to run smoothly into a road that ends here.
    let arrival = match end {
        Anchor::Node(node) if Anchor::Node(node) != start => {
            (dead_end_heading(graph, node, options.lanes).map(|out| -out))
                .or_else(|| fork_heading(graph, end, to - from, false, options))
                .or_else(|| slip_heading(graph, end, to - from, from, options, false))
        }
        Anchor::Road { .. } => slip_heading(graph, end, to - from, from, options, false),
        _ => None,
    };
    let aim = (to - from).normalize_or_zero();

    // A free end moves onto a line that straightens the road or squares it
    // up only where that is close: no further from the pointer than it
    // would jump to a junction, so that the end lands where the player
    // aims, however long the road.
    let onto = |direction: Vec2| {
        let moved = onto_ray(guides, from, direction, to, options.reach());
        (moved.distance(pointer) <= options.reach()).then_some(moved)
    };
    if let (Some(heading), false) = (heading, options.straight) {
        if options.assist
            && end.is_free()
            && straight_ahead(from, heading, to)
            && let Some(ahead) = onto(heading)
        {
            return (
                straight(from, ahead),
                Anchor::Free(ahead),
                Some((from, ahead)),
            );
        }
        let joined = arrival
            .and_then(|arrival| sound(Bezier::between(from, heading, to, arrival)))
            .map(Shape::Curve);
        if let Some(curve) = joined.or_else(|| arc_through(from, heading, to)) {
            return (curve, end, None);
        }
    } else if let (Some(arrival), false) = (arrival, options.straight)
        && arrival.dot(aim) >= 0.0
        && let Some(arc) = arc_through(to, -arrival, from)
    {
        return (arc.reversed(), end, None);
    }

    if options.assist {
        let round = round_direction(&arms(graph, start), to - from);
        match end {
            Anchor::Free(_) => {
                if let Some(to) = round.and_then(onto) {
                    return (straight(from, to), Anchor::Free(to), Some((from, to)));
                }
            }
            Anchor::Road { segment, .. } => {
                let centre = &graph.segment(segment).centre;
                // Two better places close by on the same road: where the new
                // road would meet it square on, and where the round direction
                // from the start hits it.
                let mut spots = vec![centre.nearest(from).0];
                if let Some(direction) = round {
                    let far = from + direction * (from.distance(to) + options.reach);
                    let ray = Path::along(&Bezier::straight(from, far), 0.0);
                    spots.extend(ray.crossings(centre).into_iter().map(|(_, along)| along));
                }
                let (low, high) = clear_of_junctions(graph, segment);
                let better = spots
                    .into_iter()
                    .filter(|&along| (low..=high).contains(&along))
                    .map(|along| (along, centre.point_at(along).distance(to)))
                    .filter(|&(_, moved)| moved <= options.reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((along, _)) = better {
                    let end = Anchor::Road { segment, along };
                    let to = end.point(graph);
                    return (straight(from, to), end, Some((from, to)));
                }
            }
            Anchor::Node(_) => {}
        }
    }
    (straight(from, to), end, None)
}
