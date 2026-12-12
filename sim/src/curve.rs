//! Road geometry: a cubic Bezier for the shape of a road, and the line of
//! points that everything measured in metres along a lane is read from.

use glam::Vec2;
use lyon_geom::LineSegment;

/// Squared distance to a segment, including a brush dab with both ends together.
pub(crate) fn squared_gap(point: Vec2, a: Vec2, b: Vec2) -> f32 {
    let line = LineSegment {
        from: a.to_array().into(),
        to: b.to_array().into(),
    };
    line.square_distance_to_point(point.to_array().into())
}

/// Two directions closer than this (as the sine of the angle between them)
/// count as parallel.
const PARALLEL: f32 = 1e-3;
/// Ends of a curve closer to running the same way than this, as the sine
/// of the angle between them, give no sure length for its handles.
const HANDLES_PARALLEL: f32 = 0.1;
/// A curve is an arc of a circle where it stays within this share of the
/// radius of the circle: a little more than the most that one curve
/// strays from an arc of a third of a circle.
const ROUND: f32 = 0.005;
/// Longest piece of a sampled curve, m. At a 20 m radius a 2 m chord strays
/// 2.5 cm from the true curve.
const SAMPLE_SPACING: f32 = 2.0;
/// Most pieces a single curve is sampled into.
const MOST_SAMPLES: usize = 96;

/// A cubic Bezier curve: starts at the first point heading for the second,
/// ends at the fourth coming from the third.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bezier(pub [Vec2; 4]);

impl Bezier {
    pub fn straight(start: Vec2, end: Vec2) -> Self {
        Self([
            start,
            start.lerp(end, 1.0 / 3.0),
            start.lerp(end, 2.0 / 3.0),
            end,
        ])
    }

    /// The smooth curve that leaves `start` heading along `start_dir` and
    /// reaches `end` heading along `end_dir`. Where the two headings meet at
    /// equal distances from both ends this is, very nearly, a circular arc.
    pub fn between(start: Vec2, start_dir: Vec2, end: Vec2, end_dir: Vec2) -> Self {
        let (start_dir, end_dir) = (start_dir.normalize_or_zero(), end_dir.normalize_or_zero());
        let chord = end - start;
        let distance = chord.length();
        // Where the line ahead of the start meets the line behind the end.
        let sine = start_dir.perp_dot(end_dir);
        let (mut ahead, mut behind) = (distance, distance);
        let mut handle_ratio = 1.0 / 3.0;
        if sine.abs() > PARALLEL {
            let to_meeting = chord.perp_dot(end_dir) / sine;
            let from_meeting = start_dir.perp_dot(chord) / sine;
            if to_meeting > 0.0 && from_meeting > 0.0 {
                // Keep a handle from running far past a meeting point that
                // lies way off to one side.
                ahead = to_meeting.clamp(0.1 * distance, distance);
                behind = from_meeting.clamp(0.1 * distance, distance);
                // For a circular arc turning through `angle`, the handle is
                // 4/3 tan(angle / 4) radii and the meeting point is
                // tan(angle / 2) radii away.
                let angle = start_dir.angle_to(end_dir).abs();
                handle_ratio = 4.0 / 3.0 * (angle / 4.0).tan() / (angle / 2.0).tan();
            }
        }
        Self([
            start,
            start + start_dir * ahead * handle_ratio,
            end - end_dir * behind * handle_ratio,
            end,
        ])
    }

    /// The curve from `start` to `end` that bends towards `corner`: it leaves
    /// `start` heading for `corner` and arrives at `end` coming from it.
    pub fn around(start: Vec2, corner: Vec2, end: Vec2) -> Self {
        Self::between(start, corner - start, end, end - corner)
    }

    /// The circular arc that leaves `start` heading along `start_dir` and
    /// passes through `end`. A good fit for turns up to a half circle.
    pub fn arc_to(start: Vec2, start_dir: Vec2, end: Vec2) -> Self {
        let start_dir = start_dir.normalize_or_zero();
        let chord = (end - start).normalize_or_zero();
        // An arc leaves its chord at the same angle as it met it.
        let end_dir = 2.0 * start_dir.dot(chord) * chord - start_dir;
        // The handle that best fits a circle is 4/3 tan(turn / 4) radii long.
        // Measured against the chord, which the heading meets at angle `a`,
        // that is chord / (3 cos²(a / 2)) = 2 chord / (3 (1 + cos a)).
        let cosine = start_dir.dot(chord).max(-0.5);
        let handle = 2.0 * start.distance(end) / (3.0 * (1.0 + cosine));
        Self([
            start,
            start + start_dir * handle,
            end - end_dir * handle,
            end,
        ])
    }

    pub fn start(&self) -> Vec2 {
        self.0[0]
    }

    pub fn end(&self) -> Vec2 {
        self.0[3]
    }

    /// The point a fraction `t` of the way along, by the curve's own
    /// parameter. Equal steps of `t` are not equal distances.
    pub fn point(&self, t: f32) -> Vec2 {
        let [a, b, c, d] = self.0;
        let u = 1.0 - t;
        a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
    }

    /// Rate of change of position with `t`. Points along the curve.
    pub fn velocity(&self, t: f32) -> Vec2 {
        let [a, b, c, d] = self.0;
        let u = 1.0 - t;
        (b - a) * (3.0 * u * u) + (c - b) * (6.0 * u * t) + (d - c) * (3.0 * t * t)
    }

    /// Unit direction of travel at `t`. Falls back to the direction between
    /// the ends where the curve has no velocity, as at the end of a curve
    /// whose handle has zero length.
    pub fn direction(&self, t: f32) -> Vec2 {
        self.velocity(t)
            .try_normalize()
            .or_else(|| (self.end() - self.start()).try_normalize())
            .unwrap_or(Vec2::X)
    }

    /// How sharply the curve turns at `t`, in radians per metre: one over the
    /// radius of the turn. Positive turns right (y points down).
    pub fn curvature(&self, t: f32) -> f32 {
        let [a, b, c, d] = self.0;
        let velocity = self.velocity(t);
        let acceleration = (c - 2.0 * b + a) * (6.0 * (1.0 - t)) + (d - 2.0 * c + b) * (6.0 * t);
        let speed = velocity.length();
        if speed < 1e-6 {
            return 0.0;
        }
        velocity.perp_dot(acceleration) / (speed * speed * speed)
    }

    /// The tightest turn anywhere on the curve, as a radius in metres.
    /// Infinite for a straight line.
    pub fn tightest_radius(&self) -> f32 {
        if self.is_straight() {
            return f32::INFINITY;
        }
        let sharpest = (0..=32)
            .map(|step| self.curvature(step as f32 / 32.0).abs())
            .fold(0.0, f32::max);
        1.0 / sharpest
    }

    /// Cuts the curve in two at `t`. Each half traces exactly the same path
    /// as the part of the original it replaces.
    pub fn split(&self, t: f32) -> (Bezier, Bezier) {
        let [a, b, c, d] = self.0;
        let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
        let (abc, bcd) = (ab.lerp(bc, t), bc.lerp(cd, t));
        let middle = abc.lerp(bcd, t);
        (Bezier([a, ab, abc, middle]), Bezier([middle, bcd, cd, d]))
    }

    /// The stretch of the curve from `from` to `to`, as a curve of its own.
    pub fn part(&self, from: f32, to: f32) -> Bezier {
        if to <= 0.0 {
            return self.split(0.0).0;
        }
        self.split(to).0.split(from / to).1
    }

    /// The same shape with its ends moved to `start` and `end`. For closing
    /// the last few centimetres between a curve and the nodes it joins.
    pub fn pinned(&self, start: Vec2, end: Vec2) -> Bezier {
        let [a, b, c, d] = self.0;
        Bezier([start, b + (start - a), c + (end - d), end])
    }

    /// Very nearly the curve `offset` metres to the right of this one. Its
    /// ends and its middle are exactly that far out, and it leaves and
    /// arrives in the same directions.
    pub fn offset(&self, offset: f32) -> Bezier {
        let out_at = |t: f32| self.point(t) + self.direction(t).perp() * offset;
        let (start, middle, end) = (out_at(0.0), out_at(0.5), out_at(1.0));
        let (leaves, arrives) = (self.direction(0.0), self.direction(1.0));
        // The middle of a curve is half way between its ends plus 3/8 of
        // each handle: solve for handle lengths that put it on `middle`.
        // Where the ends run nearly the same way, keep the handles as they
        // are.
        let wanted = (middle - (start + end) / 2.0) * 8.0 / 3.0;
        let sine = leaves.perp_dot(-arrives);
        let [a, b, c, d] = self.0;
        let (mut ahead, mut behind) = (a.distance(b), c.distance(d));
        if sine.abs() > HANDLES_PARALLEL {
            let along = wanted.perp_dot(-arrives) / sine;
            let back = leaves.perp_dot(wanted) / sine;
            if along > 0.0 && back > 0.0 {
                (ahead, behind) = (along, back);
            }
        }
        Bezier([start, start + leaves * ahead, end - arrives * behind, end])
    }

    /// The arc of a circle that the curve is, if it is one: the arc that
    /// leaves its start as it does and passes through its end, where the
    /// curve stays within `ROUND` of that arc and arrives as it does.
    /// `None` for a straight line.
    pub fn as_arc(&self) -> Option<Arc> {
        let arc = Arc::through(self.start(), self.direction(0.0), self.end())?;
        let centre = arc.centre();
        let on_circle = |t: f32| {
            let out = self.point(t).distance(centre);
            (out - arc.radius).abs() <= ROUND * arc.radius
        };
        let round = [0.25, 0.5, 0.75].into_iter().all(on_circle);
        // To within two degrees.
        let arrives = self.direction(1.0).dot(arc.direction(1.0)) > 0.9994;
        (round && arrives).then_some(arc)
    }

    /// The same path driven the other way.
    pub fn reversed(&self) -> Bezier {
        let [a, b, c, d] = self.0;
        Bezier([d, c, b, a])
    }

    fn is_straight(&self) -> bool {
        let [a, b, c, d] = self.0;
        let chord = d - a;
        let tolerance = PARALLEL * chord.length_squared();
        chord.perp_dot(b - a).abs() <= tolerance && chord.perp_dot(c - a).abs() <= tolerance
    }
}

/// Part of a circle: it leaves `start` along `heading` and turns through
/// `turn` radians at `radius` metres from the centre. A turn of more than
/// zero is to the right (y points down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub start: Vec2,
    /// Unit direction of travel at the start.
    pub heading: Vec2,
    pub radius: f32,
    pub turn: f32,
}

impl Arc {
    /// The arc that leaves `start` heading along `heading` and passes
    /// through `end`. `None` where `end` is straight ahead, straight behind
    /// or at `start`: no circle goes that way.
    pub fn through(start: Vec2, heading: Vec2, end: Vec2) -> Option<Arc> {
        let heading = heading.try_normalize()?;
        let chord = end - start;
        // An arc turns through twice the angle between its heading and its
        // chord.
        let angle = heading.angle_to(chord);
        let sine = angle.sin().abs();
        (sine > PARALLEL).then(|| Arc {
            start,
            heading,
            radius: chord.length() / (2.0 * sine),
            turn: 2.0 * angle,
        })
    }

    pub fn centre(&self) -> Vec2 {
        // With y pointing down, `perp` is the right-hand side.
        self.start + self.heading.perp() * (self.radius * self.turn.signum())
    }

    pub fn length(&self) -> f32 {
        self.radius * self.turn.abs()
    }

    /// The point a fraction `t` of the way round. Equal steps of `t` are
    /// equal distances.
    pub fn point(&self, t: f32) -> Vec2 {
        let centre = self.centre();
        centre + Vec2::from_angle(self.turn * t).rotate(self.start - centre)
    }

    /// Unit direction of travel at `t`.
    pub fn direction(&self, t: f32) -> Vec2 {
        Vec2::from_angle(self.turn * t).rotate(self.heading)
    }

    /// The same path driven the other way.
    pub fn reversed(&self) -> Arc {
        Arc {
            start: self.point(1.0),
            heading: -self.direction(1.0),
            radius: self.radius,
            turn: -self.turn,
        }
    }
}

/// How many pieces to sample a bend about `length` metres long into.
fn samples(length: f32) -> usize {
    ((length / SAMPLE_SPACING).ceil() as usize).clamp(4, MOST_SAMPLES)
}

/// A path as a chain of points, with the distance along it to each one.
/// Positions on a lane are distances along one of these.
#[derive(Clone, Debug)]
pub struct Path {
    points: Vec<Vec2>,
    /// Unit direction of travel at each point.
    directions: Vec<Vec2>,
    /// Distance from the start to each point, m.
    distances: Vec<f32>,
    /// The curve parameter each point was sampled at.
    params: Vec<f32>,
    /// Corners of the smallest upright box round all the points.
    bounds: (Vec2, Vec2),
}

impl Path {
    /// Samples `curve`, shifted `offset` metres to the right of its direction
    /// of travel. A lane is the middle of its road shifted to one side.
    pub fn along(curve: &Bezier, offset: f32) -> Self {
        let pieces = if curve.is_straight() {
            1
        } else {
            let [a, b, c, d] = curve.0;
            samples(a.distance(b) + b.distance(c) + c.distance(d))
        };
        Self::sampled(pieces, |t| {
            let direction = curve.direction(t);
            // With y pointing down, `perp` is the right-hand side.
            (curve.point(t) + direction.perp() * offset, direction)
        })
    }

    /// Samples `arc`. Its parameter is the fraction of the way round.
    pub fn along_arc(arc: &Arc) -> Self {
        Self::sampled(samples(arc.length()), |t| (arc.point(t), arc.direction(t)))
    }

    /// The path in `pieces` equal steps of a parameter from 0 to 1. `at`
    /// gives the point and the direction of travel at each.
    fn sampled(pieces: usize, at: impl Fn(f32) -> (Vec2, Vec2)) -> Self {
        let mut path = Path {
            points: Vec::with_capacity(pieces + 1),
            directions: Vec::with_capacity(pieces + 1),
            distances: Vec::with_capacity(pieces + 1),
            params: Vec::with_capacity(pieces + 1),
            bounds: (Vec2::INFINITY, Vec2::NEG_INFINITY),
        };
        let mut distance = 0.0;
        for step in 0..=pieces {
            let t = step as f32 / pieces as f32;
            let (point, direction) = at(t);
            if let Some(&last) = path.points.last() {
                distance += last.distance(point);
            }
            path.bounds = (path.bounds.0.min(point), path.bounds.1.max(point));
            path.points.push(point);
            path.directions.push(direction);
            path.distances.push(distance);
            path.params.push(t);
        }
        path
    }

    /// The same path driven the other way.
    pub fn reversed(&self) -> Path {
        let length = self.length();
        Path {
            points: self.points.iter().rev().copied().collect(),
            directions: self
                .directions
                .iter()
                .rev()
                .map(|&direction| -direction)
                .collect(),
            distances: self
                .distances
                .iter()
                .rev()
                .map(|&distance| length - distance)
                .collect(),
            params: self.params.iter().rev().map(|&t| 1.0 - t).collect(),
            bounds: self.bounds,
        }
    }

    pub fn length(&self) -> f32 {
        *self.distances.last().expect("a path has points")
    }

    /// The path from `from` metres along to `to` metres along, as points.
    pub fn stretch(&self, from: f32, to: f32) -> Vec<Vec2> {
        let inside = self
            .distances
            .iter()
            .zip(&self.points)
            .filter(|&(&distance, _)| distance > from && distance < to)
            .map(|(_, &point)| point);
        let mut points = vec![self.point_at(from)];
        points.extend(inside);
        points.push(self.point_at(to));
        points
    }

    /// Each piece between two points of the path: where it starts and ends,
    /// in metres along, and how sharply it turns, in radians per metre.
    pub fn bends(&self) -> impl Iterator<Item = (f32, f32, f32)> + '_ {
        (0..self.points.len() - 1).map(|piece| {
            let (from, to) = (self.distances[piece], self.distances[piece + 1]);
            let turned = self.directions[piece]
                .angle_to(self.directions[piece + 1])
                .abs();
            (from, to, if to > from { turned / (to - from) } else { 0.0 })
        })
    }

    pub fn points(&self) -> &[Vec2] {
        &self.points
    }

    /// The parameter of the sampled curve at each point.
    pub fn params(&self) -> &[f32] {
        &self.params
    }

    /// The point `distance` metres along. Distances beyond either end give
    /// the end.
    pub fn point_at(&self, distance: f32) -> Vec2 {
        let (index, part) = self.locate(distance);
        self.points[index].lerp(self.points[index + 1], part)
    }

    /// The point half way along.
    pub fn middle(&self) -> Vec2 {
        self.point_at(self.length() / 2.0)
    }

    /// Unit direction of travel `distance` metres along.
    pub fn direction_at(&self, distance: f32) -> Vec2 {
        let (index, part) = self.locate(distance);
        self.directions[index]
            .lerp(self.directions[index + 1], part)
            .normalize_or(self.directions[index])
    }

    /// The parameter of the sampled curve at `distance` metres along.
    pub fn param_at(&self, distance: f32) -> f32 {
        let (index, part) = self.locate(distance);
        self.params[index] + (self.params[index + 1] - self.params[index]) * part
    }

    /// How far along the path the sampled curve is at parameter `t`. The
    /// opposite of `param_at`.
    pub fn distance_at_param(&self, t: f32) -> f32 {
        let after = self.params.partition_point(|&param| param <= t);
        let index = after.clamp(1, self.params.len() - 1) - 1;
        let (from, to) = (self.params[index], self.params[index + 1]);
        let part = ((t - from) / (to - from)).clamp(0.0, 1.0);
        self.distances[index] + (self.distances[index + 1] - self.distances[index]) * part
    }

    /// Unit direction of travel at the start.
    pub fn start_direction(&self) -> Vec2 {
        self.directions[0]
    }

    /// Unit direction of travel at the end.
    pub fn end_direction(&self) -> Vec2 {
        *self.directions.last().expect("a path has points")
    }

    /// Whether any of the path could be within `reach` metres of `point`.
    /// Cheap, and never wrongly says no.
    pub fn may_reach(&self, point: Vec2, reach: f32) -> bool {
        let (low, high) = self.bounds;
        point.cmpge(low - reach).all() && point.cmple(high + reach).all()
    }

    /// As `nearest`, but only if that place is within `reach` metres.
    pub fn nearest_within(&self, point: Vec2, reach: f32) -> Option<(f32, f32)> {
        if !self.may_reach(point, reach) {
            return None;
        }
        Some(self.nearest(point)).filter(|&(_, apart)| apart <= reach)
    }

    /// The place on the path closest to `point`: how far along it is, and how
    /// far from `point`.
    pub fn nearest(&self, point: Vec2) -> (f32, f32) {
        let mut best = (0.0, f32::INFINITY);
        for index in 0..self.points.len() - 1 {
            let (from, to) = (self.points[index], self.points[index + 1]);
            let piece = to - from;
            let part = ((point - from).dot(piece) / piece.length_squared()).clamp(0.0, 1.0);
            let apart = point.distance(from + piece * part);
            if apart < best.1 {
                let along = self.distances[index]
                    + (self.distances[index + 1] - self.distances[index]) * part;
                best = (along, apart);
            }
        }
        best
    }

    /// Every place where this path crosses `other`, as the distance along
    /// each, in order along this one.
    pub fn crossings(&self, other: &Path) -> Vec<(f32, f32)> {
        let mut found = Vec::new();
        if self.bounds.0.cmpgt(other.bounds.1).any() || other.bounds.0.cmpgt(self.bounds.1).any() {
            return found;
        }
        for mine in 0..self.points.len() - 1 {
            let (a, b) = (self.points[mine], self.points[mine + 1]);
            for theirs in 0..other.points.len() - 1 {
                let (c, d) = (other.points[theirs], other.points[theirs + 1]);
                let (ab, cd) = (b - a, d - c);
                let denominator = ab.perp_dot(cd);
                if denominator.abs() < f32::EPSILON {
                    continue; // Parallel pieces never cross at one point.
                }
                let part_mine = (c - a).perp_dot(cd) / denominator;
                let part_theirs = (c - a).perp_dot(ab) / denominator;
                // Half-open, so a crossing at a shared point is found once.
                if (0.0..1.0).contains(&part_mine) && (0.0..1.0).contains(&part_theirs) {
                    let along = |path: &Path, index: usize, part: f32| {
                        path.distances[index]
                            + (path.distances[index + 1] - path.distances[index]) * part
                    };
                    found.push((
                        along(self, mine, part_mine),
                        along(other, theirs, part_theirs),
                    ));
                }
            }
        }
        found.sort_by(|left, right| left.0.total_cmp(&right.0));
        found
    }

    /// The piece that `distance` falls in, and how far through it, 0 to 1.
    fn locate(&self, distance: f32) -> (usize, f32) {
        let last_piece = self.points.len() - 2;
        let index = self
            .distances
            .partition_point(|&reached| reached <= distance);
        let index = index.saturating_sub(1).min(last_piece);
        let (from, to) = (self.distances[index], self.distances[index + 1]);
        // A path can be a single point: a turn between two lanes that meet.
        let part = if to > from {
            ((distance - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (index, part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn close(a: Vec2, b: Vec2, tolerance: f32) -> bool {
        a.distance(b) <= tolerance
    }

    #[test]
    fn quarter_turn_is_nearly_a_circular_arc() {
        // East along y = 0, then north (-y) along x = 50: radius 50 about (0, -50).
        let curve = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(50.0, -50.0), Vec2::NEG_Y);
        let centre = Vec2::new(0.0, -50.0);
        for step in 0..=20 {
            let radius = curve.point(step as f32 / 20.0).distance(centre);
            assert!(
                (radius - 50.0).abs() < 0.02,
                "radius {radius} at step {step}"
            );
        }
        assert!(
            (curve.tightest_radius() - 50.0).abs() < 1.0,
            "{}",
            curve.tightest_radius()
        );
        let path = Path::along(&curve, 0.0);
        assert!(
            (path.length() - 50.0 * FRAC_PI_2).abs() < 0.05,
            "length {}",
            path.length()
        );
    }

    #[test]
    fn curve_keeps_the_headings_it_was_given() {
        let (start_dir, end_dir) = (
            Vec2::new(1.0, 0.3).normalize(),
            Vec2::new(0.2, 1.0).normalize(),
        );
        let curve = Bezier::between(
            Vec2::new(5.0, 5.0),
            start_dir,
            Vec2::new(90.0, 40.0),
            end_dir,
        );
        assert!(close(curve.direction(0.0), start_dir, 1e-4));
        assert!(close(curve.direction(1.0), end_dir, 1e-4));
        // Parallel headings that never meet still give a usable S-bend.
        let bend = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(60.0, 20.0), Vec2::X);
        assert!(close(bend.direction(0.0), Vec2::X, 1e-4));
        assert!(close(bend.direction(1.0), Vec2::X, 1e-4));
    }

    #[test]
    fn an_arc_goes_round_its_circle_to_the_point_it_was_given() {
        // East from the origin and round to the right to (-30, 30): three
        // quarters of a circle of radius 30 about (0, 30).
        let end = Vec2::new(-30.0, 30.0);
        let arc = Arc::through(Vec2::ZERO, Vec2::X, end).unwrap();
        assert!((arc.radius - 30.0).abs() < 1e-3);
        assert!((arc.turn - 3.0 * FRAC_PI_2).abs() < 1e-4);
        assert!(close(arc.centre(), Vec2::new(0.0, 30.0), 1e-3));
        assert!((arc.length() - 45.0 * PI).abs() < 1e-2);
        assert!(close(arc.point(1.0 / 3.0), Vec2::new(30.0, 30.0), 1e-3));
        assert!(close(arc.direction(1.0 / 3.0), Vec2::Y, 1e-4));
        assert!(close(arc.point(1.0), end, 1e-3));
        assert!(close(arc.direction(1.0), Vec2::NEG_Y, 1e-4));
        // To the left, it turns the other way.
        let left = Arc::through(Vec2::ZERO, Vec2::X, Vec2::new(30.0, -30.0)).unwrap();
        assert!((left.turn + FRAC_PI_2).abs() < 1e-4);
        assert!(close(left.centre(), Vec2::new(0.0, -30.0), 1e-3));
        // Driven the other way, it is the same circle.
        let back = arc.reversed();
        assert!(close(back.start, end, 1e-3));
        assert!(close(back.heading, Vec2::Y, 1e-4));
        assert!(close(back.point(1.0), Vec2::ZERO, 1e-3));
        assert!(close(back.centre(), arc.centre(), 1e-3));
        // Its path is as long as the arc, and measured in parts of it.
        let path = Path::along_arc(&arc);
        assert!((path.length() - arc.length()).abs() < 0.1);
        assert!((path.param_at(arc.length() / 3.0) - 1.0 / 3.0).abs() < 1e-3);
        // No circle goes straight on, or straight back.
        assert_eq!(
            Arc::through(Vec2::ZERO, Vec2::X, Vec2::new(40.0, 0.0)),
            None
        );
        assert_eq!(
            Arc::through(Vec2::ZERO, Vec2::X, Vec2::new(-40.0, 0.0)),
            None
        );
    }

    #[test]
    fn arc_passes_through_its_end_point_as_a_circle() {
        // Leaving the origin eastwards and reaching (30, 30): a quarter circle
        // of radius 30 about (0, 30), arriving heading south.
        let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(30.0, 30.0));
        assert!(close(curve.direction(1.0), Vec2::Y, 1e-4));
        let radius = curve.point(0.5).distance(Vec2::new(0.0, 30.0));
        assert!((radius - 30.0).abs() < 0.02, "radius {radius}");
        // Straight ahead is a straight line.
        assert!(Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(40.0, 0.0)).is_straight());
    }

    #[test]
    fn a_curve_knows_the_arc_of_a_circle_that_it_is() {
        // A third of a circle of 40 m to the right, round (0, 40).
        let turn = 120.0_f32.to_radians();
        let end = Vec2::new(40.0 * turn.sin(), 40.0 * (1.0 - turn.cos()));
        let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, end);
        let arc = curve.as_arc().expect("an arc");
        assert!((arc.radius - 40.0).abs() < 1e-3, "{}", arc.radius);
        assert!((arc.turn - turn).abs() < 1e-4);
        assert!(close(arc.centre(), Vec2::new(0.0, 40.0), 1e-3));
        // Part of it is part of the same circle, and so is it driven the
        // other way, turning left.
        let part = curve.part(0.25, 1.0).as_arc().expect("an arc");
        assert!((part.radius - 40.0).abs() < 0.5, "{}", part.radius);
        let back = curve.reversed().as_arc().expect("an arc");
        assert!((back.radius - 40.0).abs() < 1e-3 && back.turn < 0.0);
        assert!(close(back.centre(), Vec2::new(0.0, 40.0), 1e-3));
        // A straight line, an S-bend and a half circle of one curve, which
        // is half a metre off round, are no arcs.
        assert_eq!(Bezier::straight(Vec2::ZERO, end).as_arc(), None);
        let bend = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(60.0, 20.0), Vec2::X);
        assert_eq!(bend.as_arc(), None);
        let half = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(0.0, 60.0));
        assert_eq!(half.as_arc(), None);
    }

    #[test]
    fn split_halves_trace_the_original() {
        let curve = Bezier::around(Vec2::ZERO, Vec2::new(80.0, 0.0), Vec2::new(80.0, 60.0));
        let (first, second) = curve.split(0.3);
        assert!(close(first.end(), curve.point(0.3), 1e-4));
        assert!(close(second.start(), curve.point(0.3), 1e-4));
        for step in 0..=10 {
            let t = step as f32 / 10.0;
            assert!(close(first.point(t), curve.point(0.3 * t), 1e-3));
            assert!(close(second.point(t), curve.point(0.3 + 0.7 * t), 1e-3));
        }
    }

    #[test]
    fn half_circle_arc_stays_round() {
        // Leaving east and coming back 40 m to the south: radius 20 about (0, 20).
        let curve = Bezier::arc_to(Vec2::ZERO, Vec2::X, Vec2::new(0.0, 40.0));
        assert!(close(curve.direction(1.0), Vec2::NEG_X, 1e-4));
        for step in 0..=10 {
            let radius = curve
                .point(step as f32 / 10.0)
                .distance(Vec2::new(0.0, 20.0));
            assert!(
                (radius - 20.0).abs() < 0.5,
                "radius {radius} at step {step}"
            );
        }
    }

    #[test]
    fn part_and_pinned_keep_the_shape() {
        let curve = Bezier::around(Vec2::ZERO, Vec2::new(80.0, 0.0), Vec2::new(80.0, 60.0));
        let part = curve.part(0.25, 0.75);
        for step in 0..=10 {
            let t = step as f32 / 10.0;
            assert!(close(part.point(t), curve.point(0.25 + 0.5 * t), 1e-3));
        }
        let pinned = part.pinned(part.start() + Vec2::splat(0.02), part.end());
        assert_eq!(pinned.start(), part.start() + Vec2::splat(0.02));
        assert_eq!(pinned.end(), part.end());
        assert!(close(pinned.direction(0.0), part.direction(0.0), 1e-4));
    }

    #[test]
    fn straight_path_is_two_points_and_measures_exactly() {
        let path = Path::along(&Bezier::straight(Vec2::ZERO, Vec2::new(30.0, 40.0)), 0.0);
        assert_eq!(path.points().len(), 2);
        assert_eq!(path.length(), 50.0);
        assert!(close(path.point_at(25.0), Vec2::new(15.0, 20.0), 1e-4));
        assert!(close(path.direction_at(10.0), Vec2::new(0.6, 0.8), 1e-5));
        // Off either end gives the end.
        assert!(close(path.point_at(-5.0), Vec2::ZERO, 1e-5));
        assert!(close(path.point_at(80.0), Vec2::new(30.0, 40.0), 1e-5));
    }

    #[test]
    fn offset_path_runs_to_the_right_and_changes_length_on_a_bend() {
        // Heading east, right is south (+y).
        let straight = Path::along(&Bezier::straight(Vec2::ZERO, Vec2::new(10.0, 0.0)), 2.0);
        assert!(close(straight.point_at(0.0), Vec2::new(0.0, 2.0), 1e-5));

        // A left turn (east, then north): the right-hand lane is the outside.
        let turn = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(50.0, -50.0), Vec2::NEG_Y);
        let (inside, outside) = (Path::along(&turn, -2.0), Path::along(&turn, 2.0));
        assert!(
            (outside.length() - 52.0 * FRAC_PI_2).abs() < 0.1,
            "{}",
            outside.length()
        );
        assert!(
            (inside.length() - 48.0 * FRAC_PI_2).abs() < 0.1,
            "{}",
            inside.length()
        );
    }

    #[test]
    fn distances_along_a_bend_are_evenly_spaced() {
        let turn = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(50.0, -50.0), Vec2::NEG_Y);
        let path = Path::along(&turn, 0.0);
        let centre = Vec2::new(0.0, -50.0);
        // 10 m along a 50 m radius is 0.2 radians round the centre.
        let angle_at = |distance: f32| {
            let spoke = path.point_at(distance) - centre;
            spoke.x.atan2(spoke.y)
        };
        for tenth in 0..7 {
            let swept = angle_at((tenth + 1) as f32 * 10.0) - angle_at(tenth as f32 * 10.0);
            assert!(
                (swept - 0.2).abs() < 0.002,
                "swept {swept} in tenth {tenth}"
            );
        }
        assert!(close(path.direction_at(path.length()), Vec2::NEG_Y, 1e-3));
        // Every piece of a 50 m radius turns 1/50 radians per metre.
        for (from, to, bend) in path.bends() {
            assert!(
                to > from && (bend - 0.02).abs() < 0.001,
                "{bend} from {from} m"
            );
        }
    }

    #[test]
    fn reversed_path_mirrors_distances() {
        let turn = Bezier::around(Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.0, 40.0));
        let path = Path::along(&turn, 1.5);
        let back = path.reversed();
        assert_eq!(back.length(), path.length());
        for distance in [0.0, 7.0, 31.0, path.length()] {
            assert!(close(
                back.point_at(path.length() - distance),
                path.point_at(distance),
                1e-3
            ));
            assert!(close(
                back.direction_at(path.length() - distance),
                -path.direction_at(distance),
                1e-3
            ));
        }
    }

    #[test]
    fn nearest_and_crossings_find_the_right_places() {
        let east = Path::along(&Bezier::straight(Vec2::ZERO, Vec2::new(100.0, 0.0)), 0.0);
        let (along, apart) = east.nearest(Vec2::new(40.0, 7.0));
        assert!((along - 40.0).abs() < 1e-4 && (apart - 7.0).abs() < 1e-4);
        assert!(east.nearest_within(Vec2::new(40.0, 7.0), 8.0).is_some());
        assert!(east.nearest_within(Vec2::new(40.0, 7.0), 6.0).is_none());
        let stretch = east.stretch(10.0, 60.0);
        assert_eq!(stretch.len(), 2);
        assert!(close(stretch[0], Vec2::new(10.0, 0.0), 1e-4));
        assert!(close(stretch[1], Vec2::new(60.0, 0.0), 1e-4));

        let south = Path::along(
            &Bezier::straight(Vec2::new(30.0, -20.0), Vec2::new(30.0, 50.0)),
            0.0,
        );
        let crossings = east.crossings(&south);
        assert_eq!(crossings.len(), 1, "{crossings:?}");
        assert!((crossings[0].0 - 30.0).abs() < 1e-3 && (crossings[0].1 - 20.0).abs() < 1e-3);
        // A loop crossing the same road twice.
        let over = Bezier::around(
            Vec2::new(10.0, -10.0),
            Vec2::new(50.0, 90.0),
            Vec2::new(90.0, -10.0),
        );
        let crossings = east.crossings(&Path::along(&over, 0.0));
        assert_eq!(crossings.len(), 2, "{crossings:?}");
        assert!(crossings[0].0 < 50.0 && crossings[1].0 > 50.0);
        // Roads that only run alongside never cross.
        let beside = Path::along(
            &Bezier::straight(Vec2::new(0.0, 5.0), Vec2::new(100.0, 5.0)),
            0.0,
        );
        assert!(east.crossings(&beside).is_empty());
    }
}
