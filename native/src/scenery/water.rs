//! Fertile fields, lakes and rivers: `drawTerrain` of
//! `app/src/map/scenery.ts`, and the still look of the shaders in
//! `map/fields.ts` and `map/water.ts`.
use super::noise::mottling;
use super::theme::{SAND, SHALLOWS, WATER_EDGE, rgb};
use super::{Coat, CoatKind, Point, Texture, lay, lines, middle_of, smoothstep, wide};

pub const LAKE: u32 = 0;
pub const MOUNTAIN: u32 = 1;
pub const RIVER: u32 = 2;
const FERTILE: u32 = 3;

/// Width of the beach round water, m.
const BEACH: f64 = 9.;
/// How far the edge of a field fades out across, m.
const FEATHER: f64 = 7.;
/// How many coats the fading edge of a field is laid in.
const FIELD_COATS: u32 = 6;
/// How many shades the water has from the bank to the deep. A lake is wide
/// enough for the steps between only a few to show.
const RIVER_SHADES: u32 = 8;
const LAKE_SHADES: u32 = 28;

pub struct Shape {
    pub kind: u32,
    pub width: f64,
    pub points: Vec<Point>,
}

/// Reads the terrain as `Sim::terrain` lays it out: kind, width, count.
pub fn shapes(mut terrain: &[f32]) -> Vec<Shape> {
    let mut shapes = Vec::new();
    while let [kind, width, rest @ ..] = terrain {
        let size = 1 + 2 * rest[0] as usize;
        shapes.extend(lines(&rest[..size], 0).map(|line| Shape {
            kind: *kind as u32,
            width: (*width).into(),
            points: line.points.iter().copied().map(wide).collect(),
        }));
        terrain = &rest[size..];
    }
    shapes
}

fn of_kind(shapes: &[Shape], kind: u32) -> impl Iterator<Item = &Shape> {
    shapes.iter().filter(move |shape| shape.kind == kind)
}

/// Lush ground whose edge wavers and fades. Each coat reaches a little less
/// far than the one before, and together they fade as the shader does.
pub fn fields(shapes: &[Shape]) -> Vec<Coat> {
    let edges: Vec<_> = of_kind(shapes, FERTILE)
        .map(|field| edge(&field.points))
        .collect();
    if edges.is_empty() {
        return Vec::new();
    }
    (0..FIELD_COATS)
        .map(|coat| {
            // The middle of this coat's share of the fade.
            let limit = fades_to((f64::from(coat) + 0.5) / f64::from(FIELD_COATS));
            let mut outlines = Vec::new();
            for edge in &edges {
                lay(
                    &mut outlines,
                    edge.iter()
                        .map(|&(at, out)| reach(at, out, limit))
                        .collect::<Vec<_>>()
                        .into_iter(),
                );
            }
            Coat {
                texture: Some(Texture::Field),
                ..Coat::new(CoatKind::Fill, outlines, field_colour())
            }
            .alpha(1. / f64::from(FIELD_COATS - coat))
        })
        .collect()
}

pub fn field_colour() -> u32 {
    rgb([(0.42 + 0.51) / 2., (0.66 + 0.74) / 2., (0.34 + 0.38) / 2.])
}

/// The outline of a field in short steps, with the way out at each point.
fn edge(points: &[Point]) -> Vec<(Point, Point)> {
    let corners = normals(points);
    let mut edge = Vec::new();
    for (i, &(a, from)) in corners.iter().enumerate() {
        let (b, to) = corners[(i + 1) % corners.len()];
        let steps = ((b[0] - a[0]).hypot(b[1] - a[1]) / 1.5).ceil().max(1.);
        for step in 0..steps as u32 {
            let t = f64::from(step) / steps;
            let between = |p: Point, q: Point| [0, 1].map(|k| p[k] + (q[k] - p[k]) * t);
            edge.push((between(a, b), between(from, to)));
        }
    }
    edge
}

/// Out across the outline at each point, half way between the pieces on
/// either side.
pub fn normals(points: &[Point]) -> Vec<(Point, Point)> {
    let ([x, y], _) = middle_of(points);
    let count = points.len();
    (0..count)
        .map(|i| {
            let (at, before) = (points[i], points[(i + count - 1) % count]);
            let after = points[(i + 1) % count];
            let (nx, ny) = (after[1] - before[1], before[0] - after[0]);
            let mut length = nx.hypot(ny);
            if length == 0. {
                length = 1.;
            }
            if nx * (at[0] - x) + ny * (at[1] - y) < 0. {
                length = -length;
            }
            (at, [nx / length, ny / length])
        })
        .collect()
}

/// How far beyond the edge a place counts as, once the edge wavers. `edge`
/// is the distance out from the outline, in widths of the fade.
pub fn away(at: Point, edge: f64) -> f64 {
    let waver = 0.65 * mottling(at.map(|v| v / 11.)) + 0.35 * mottling(at.map(|v| v / 3.7 + 5.));
    edge + 0.9 * (waver - 0.5)
}

/// Where `away` is when the field is `alpha` strong: the inverse of
/// 1 - smoothstep(-0.1, 0.55, away).
pub fn fades_to(alpha: f64) -> f64 {
    let eased = 1. - alpha;
    let t = 0.5 - ((1. - 2. * eased).asin() / 3.).sin();
    -0.1 + 0.65 * t
}

/// The outermost place on the way out from `at` where the field is as
/// strong as at `limit`.
fn reach(at: Point, out: Point, limit: f64) -> Point {
    let place = |distance: f64| [at[0] + out[0] * distance, at[1] + out[1] * distance];
    let beyond = |distance: f64| away(place(distance), distance / FEATHER) - limit;
    // The noise moves the edge by at most 0.45 widths either way.
    let (mut outer, mut far) = (FEATHER, beyond(FEATHER));
    while outer > -FEATHER {
        let inner = outer - 0.5;
        let near = beyond(inner);
        if near <= 0. {
            let t = if far > 0. { far / (far - near) } else { 0. };
            return place(outer - 0.5 * t);
        }
        (outer, far) = (inner, near);
    }
    place(outer)
}

/// Beach, bank and shallows, each over all the water at once so that a
/// river runs into a lake with no line between them. Then the water in
/// shades that deepen towards the middle, and its ripples: first every
/// river, then the lakes, which cover the ends of the rivers.
pub fn water(shapes: &[Shape]) -> Vec<Coat> {
    let lakes: Vec<_> = of_kind(shapes, LAKE).collect();
    let mut coats = Vec::new();
    for (extra, colour) in [(BEACH, SAND), (1.2, WATER_EDGE), (0., SHALLOWS)] {
        if !lakes.is_empty() {
            if extra > 0. {
                let mut closed = Vec::new();
                for lake in &lakes {
                    let points = lake.points.iter().chain(&lake.points[..2]);
                    lay(&mut closed, points.copied().collect::<Vec<_>>().into_iter());
                }
                coats.push(Coat::line(closed, 2. * extra, colour));
            }
            coats.push(lake_coat(&lakes, 1., colour));
        }
        coats.extend(of_kind(shapes, RIVER).map(|river| Coat {
            round_ends: true,
            ..river_coat(river, river.width + 2. * extra, colour)
        }));
    }
    for river in of_kind(shapes, RIVER) {
        let (from, to) = (river.points[0], river.points[river.points.len() - 1]);
        let angle = (to[1] - from[1]).atan2(to[0] - from[0]);
        coats.extend(deep(angle, RIVER_SHADES, |share, colour| {
            river_coat(river, river.width * share, colour)
        }));
    }
    if !lakes.is_empty() {
        coats.extend(deep(0., LAKE_SHADES, |share, colour| {
            lake_coat(&lakes, share, colour)
        }));
    }
    coats
}

/// The shades of deep water, then the ripples, each by `coat` for the part
/// within a share of the way from the middle to the bank.
fn deep(angle: f64, shades: u32, coat: impl Fn(f64, u32) -> Coat) -> Vec<Coat> {
    // The shader fades into the shallows over the last 8 percent.
    const BANK: f64 = 0.96;
    const DEEP: f64 = 0.35;
    let step = (BANK - DEEP) / f64::from(shades);
    let mut coats: Vec<_> = (0..=shades)
        .map(|shade| BANK - step * f64::from(shade))
        .map(|share| coat(share, water_colour(share - step / 2.)))
        .collect();
    coats.push(Coat {
        colour: None,
        texture: Some(Texture::Water),
        angle: angle as f32,
        ..coat(BANK, 0)
    });
    coats
}

fn lake_coat(lakes: &[&Shape], share: f64, colour: u32) -> Coat {
    let mut outlines = Vec::new();
    for lake in lakes {
        lay(&mut outlines, scaled(&lake.points, share).into_iter());
    }
    Coat::new(CoatKind::Fill, outlines, colour)
}

fn river_coat(river: &Shape, width: f64, colour: u32) -> Coat {
    let mut line = Vec::new();
    lay(&mut line, river.points.iter().copied());
    Coat::line(line, width, colour)
}

/// The water at a share of the way from the middle to the bank, half way
/// between its lighter and its darker patches.
pub fn water_colour(edge: f64) -> u32 {
    let bank = smoothstep(0.35, 1.07, edge);
    let shallow = [0.52, 0.89, 0.87];
    let blue = [(0.18 + 0.27) / 2., (0.61 + 0.74) / 2., (0.82 + 0.89) / 2.];
    rgb([0, 1, 2].map(|i| blue[i] + (shallow[i] - blue[i]) * bank))
}

fn scaled(points: &[Point], size: f64) -> Vec<Point> {
    let ([x, y], _) = middle_of(points);
    points
        .iter()
        .map(|p| [x + (p[0] - x) * size, y + (p[1] - y) * size])
        .collect()
}
