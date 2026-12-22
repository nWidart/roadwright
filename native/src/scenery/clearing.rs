//! The room that roads and buildings take from the trees: `Clearing` of
//! `app/src/map/clearing.ts` and `Trees` of `map/scenery.ts`.
use super::noise::noise;
use super::{PI, Point, lines, wide};
use std::collections::HashMap;

/// Side of the squares that roads and plots are filed under, m.
const BLOCK: f64 = 32.;
/// The widest margin that anything keeps from a road or a plot, m.
const REACH: f64 = 8.;
/// How far the crown of a tree stays from a road or a plot, m.
const TREE_ROOM: f64 = 3.;
/// Two leafy trees and a fir, which stands straight.
const KINDS: f64 = 3.;
const FIR: f64 = 2.;

enum Thing {
    /// A straight piece of road, and half its width.
    Piece(Point, Point, f64),
    /// A plot, or the ground where roads meet.
    Outline(Vec<Point>),
}

pub struct Clearing {
    things: Vec<Thing>,
    squares: HashMap<(i32, i32), Vec<usize>>,
}

fn square(v: f64) -> i32 {
    (v / BLOCK).floor() as i32
}

impl Clearing {
    /// Everything as the simulation lays it out: the roads, the sidewalks
    /// and the width of their slabs, the patches where roads meet on the
    /// ground, and the buildings.
    pub fn new(
        roads: &[f32],
        sidewalks: &[f32],
        pavement: f32,
        junctions: &[f32],
        buildings: &[f32],
    ) -> Self {
        let mut clearing = Self {
            things: Vec::new(),
            squares: HashMap::new(),
        };
        for road in lines(roads, 2) {
            clearing.add_line(road.points, f64::from(road.extra[1]) / 2.);
        }
        // Half the slabs' width either side of the kerb covers them: the
        // other half lies on the road.
        for walk in lines(sidewalks, 0) {
            clearing.add_line(walk.points, pavement.into());
        }
        for patch in lines(junctions, 4).filter(|patch| patch.points.len() >= 3) {
            clearing.add_outline(patch.points.iter().copied().map(wide).collect());
        }
        for &[x, y, facing, _, width, depth] in buildings.as_chunks::<6>().0 {
            let (sin, cos) = f64::from(facing).sin_cos();
            let (deep, wide) = (f64::from(depth) / 2., f64::from(width) / 2.);
            clearing.add_outline(
                [(deep, wide), (deep, -wide), (-deep, -wide), (-deep, wide)]
                    .map(|(f, a)| {
                        [
                            f64::from(x) + cos * f - sin * a,
                            f64::from(y) + sin * f + cos * a,
                        ]
                    })
                    .to_vec(),
            );
        }
        clearing
    }

    fn add_line(&mut self, points: &[[f32; 2]], half: f64) {
        for pair in points.windows(2) {
            let (a, b) = (wide(pair[0]), wide(pair[1]));
            self.file(&[a, b], half + REACH);
            self.things.push(Thing::Piece(a, b, half));
        }
    }

    fn add_outline(&mut self, corners: Vec<Point>) {
        self.file(&corners, REACH);
        self.things.push(Thing::Outline(corners));
    }

    /// Files the next thing under every square that it reaches.
    fn file(&mut self, points: &[Point], reach: f64) {
        let span = |axis: usize| {
            let values = points.iter().map(|p| p[axis]);
            let low = values.clone().fold(f64::INFINITY, f64::min);
            let high = values.fold(f64::NEG_INFINITY, f64::max);
            square(low - reach)..=square(high + reach)
        };
        for column in span(0) {
            for row in span(1) {
                self.squares
                    .entry((column, row))
                    .or_default()
                    .push(self.things.len());
            }
        }
    }

    /// Whether a place is on a road, a sidewalk or a plot, or nearer to one
    /// than `margin` metres.
    fn taken(&self, at: Point, margin: f64) -> bool {
        let near = self.squares.get(&(square(at[0]), square(at[1])));
        near.into_iter()
            .flatten()
            .any(|&thing| match &self.things[thing] {
                Thing::Piece(a, b, half) => within(*a, *b, at, half + margin),
                Thing::Outline(corners) => {
                    let mut inside = false;
                    let mut last = corners[corners.len() - 1];
                    for &corner in corners {
                        if within(corner, last, at, margin) {
                            return true;
                        }
                        if (corner[1] > at[1]) != (last[1] > at[1])
                            && at[0]
                                < corner[0]
                                    + (last[0] - corner[0]) * (at[1] - corner[1])
                                        / (last[1] - corner[1])
                        {
                            inside = !inside;
                        }
                        last = corner;
                    }
                    inside
                }
            })
    }
}

/// Whether a place is within `reach` of a straight piece.
fn within(a: Point, b: Point, at: Point, reach: f64) -> bool {
    let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    let length = dx * dx + dy * dy;
    let along = (at[0] - a[0]) * dx + (at[1] - a[1]) * dy;
    let t = if length > 0. {
        (along / length).clamp(0., 1.)
    } else {
        0.
    };
    let away = [a[0] + dx * t - at[0], a[1] + dy * t - at[1]];
    away[0] * away[0] + away[1] * away[1] <= reach * reach
}

/// x, y, radius, kind and turn of each tree that stands. The look of a tree
/// goes by its place among all of them, so it stays when others fall.
pub fn standing(trees: &[f32], clearing: &Clearing) -> Vec<f32> {
    let mut standing = Vec::new();
    for (i, &[x, y, radius]) in trees.as_chunks::<3>().0.iter().enumerate() {
        if clearing.taken(wide([x, y]), f64::from(radius) + TREE_ROOM) {
            continue;
        }
        let at = 3 * i as i64;
        let kind = (noise(at) * KINDS).floor();
        let turn = if kind == FIR { 0. } else { noise(at + 2) * PI };
        standing.extend([x, y, radius, kind as f32, turn as f32]);
    }
    standing
}
