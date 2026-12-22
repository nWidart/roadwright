//! The chance numbers of the web map: `noise` of `map/draw.ts`, and the
//! noise that its shaders fix to the ground, from `map/noise.ts`.
use super::{Point, smoothstep};

/// A number from 0 up to 1 that looks random and is always the same for the
/// same seed.
pub fn noise(seed: i64) -> f64 {
    let mut bits = (seed as u32).wrapping_add(0x9e37_79b9);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x85eb_ca6b);
    bits = (bits ^ (bits >> 13)).wrapping_mul(0xc2b2_ae35);
    f64::from((bits ^ (bits >> 16)) >> 8) / f64::from(1 << 24)
}

fn hash([x, y]: Point) -> f64 {
    let fract = |x: f64| x - x.floor();
    let mut a = [fract(x * 0.1031), fract(y * 0.1030), fract(x * 0.0973)];
    let mixed = a[0] * (a[1] + 33.33) + a[1] * (a[2] + 33.33) + a[2] * (a[0] + 33.33);
    a = a.map(|part| part + mixed);
    fract((a[0] + a[1]) * a[2])
}

/// Patches about one unit across.
pub fn mottling([x, y]: Point) -> f64 {
    let (column, row) = (x.floor(), y.floor());
    let (s, t) = (smoothstep(0., 1., x - column), smoothstep(0., 1., y - row));
    let at = |i: f64, j: f64| hash([column + i, row + j]);
    let mix = |a: f64, b: f64, t: f64| a + (b - a) * t;
    mix(
        mix(at(0., 0.), at(1., 0.), s),
        mix(at(0., 1.), at(1., 1.), s),
        t,
    )
}

/// Two layers of patches turned against each other, which hides their grid.
pub fn soft([x, y]: Point) -> f64 {
    let turned = [0.8 * x + 0.6 * y + 17.3, -0.6 * x + 0.8 * y + 17.3];
    0.5 * (mottling([x, y]) + mottling(turned))
}
