//! Mountains seen from above: `drawTerrain` and `drawPeak` of
//! `app/src/map/scenery.ts`.
use super::noise::noise;
use super::water::{MOUNTAIN, Shape};
use super::{Coat, CoatKind, Point, lay, middle_of};
use crate::theme::{INK, ROCK, mix};

/// How far the shadow of a mountain falls, m, and how dark it is.
const SHADOW: f64 = 12.;
const SHADE: f64 = 0.16;
/// Each level above the foot: its size as a share of the foot, and how far
/// towards the light it sits, as a share of the size.
const LEVELS: [(f64, f64); 3] = [(0.7, 0.05), (0.45, 0.09), (0.23, 0.12)];

pub fn mountains(shapes: &[Shape]) -> Vec<Coat> {
    let mut shadows = Vec::new();
    let mut hills = Vec::new();
    for Shape { points, .. } in shapes.iter().filter(|shape| shape.kind == MOUNTAIN) {
        lay(
            &mut shadows,
            points.iter().map(|[x, y]| [x + SHADOW, y + SHADOW]),
        );
        let mut foot = Vec::new();
        lay(&mut foot, points.iter().copied());
        // Back to the start and on to the next corner, so that the line
        // has a join where it closes.
        let round: Vec<_> = points.iter().chain(&points[..2]).copied().collect();
        let mut outline = Vec::new();
        lay(&mut outline, round.into_iter());
        hills.push(Coat::new(CoatKind::Fill, foot, ROCK[0]));
        hills.push(Coat::line(outline, 1.4, INK));
        hills.push(Coat::new(CoatKind::Triangles, peak(points), 0));
    }
    if !hills.is_empty() {
        hills.insert(
            0,
            Coat::new(CoatKind::Fill, shadows, 0x00_0000).alpha(SHADE),
        );
    }
    hills
}

/// The faces between the ridges, as a colour and three corners each.
pub fn peak(points: &[Point]) -> Vec<f32> {
    let mut faces = Vec::new();
    let mut triangle = |a: Point, b: Point, c: Point, colour: u32| {
        faces.push(colour as f32);
        faces.extend([a, b, c].as_flattened().iter().map(|&v| v as f32));
    };
    let ([x, y], size) = middle_of(points);
    let seed = (x * 31. + y + 0.5).floor() as i64;
    let mut base: Vec<_> = points.iter().step_by(2).copied().collect();
    let count = base.len();
    for (level, (share, lean)) in LEVELS.into_iter().enumerate() {
        let layer = 100 * level as i64;
        let ridge: Vec<Point> = (0..count)
            .map(|i| {
                let at = i as i64;
                let spur = if i % 2 == 0 { 0.12 } else { 0. };
                let scale = share * (0.76 + 0.32 * noise(seed + layer + at) + spur);
                let twist = (noise(seed + 500 + at + layer) - 0.5) * 0.17;
                let (dx, dy) = (points[2 * i][0] - x, points[2 * i][1] - y);
                [
                    x + (dx - dy * twist) * scale - lean * size,
                    y + (dy + dx * twist) * scale - lean * size,
                ]
            })
            .collect();
        for (i, &a) in base.iter().enumerate() {
            let j = (i + 1) % count;
            let away = (x - a[0]).hypot(y - a[1]);
            let light = (x - a[0] + y - a[1]) / away;
            let shade = 0.17 - light * 0.11 + 0.14 * noise(seed + i as i64);
            let snow = level == LEVELS.len() - 1;
            let rock = ROCK[level + 1];
            // Snow reaches farther down some faces than their neighbours.
            let lower = if snow && noise(seed + 300 + i as i64) < 0.65 {
                ROCK[level]
            } else {
                rock
            };
            triangle(a, base[j], ridge[j], mix(lower, INK, shade + 0.06));
            let upper = if snow { shade * 0.48 } else { shade };
            triangle(a, ridge[j], ridge[i], mix(rock, INK, upper));
        }
        base = ridge;
    }
    let summit = [x - size * 0.12, y - size * 0.12];
    for (i, &a) in base.iter().enumerate() {
        let lit = a[0] + a[1] < summit[0] + summit[1];
        let snow = if lit { 0xff_fdf5 } else { 0xe0_e8f7 };
        triangle(a, base[(i + 1) % count], summit, snow);
    }
    faces
}
