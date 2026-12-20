//! Draw in metres about the crossing, east to the right, south down.
//! Each half turns through 180 degrees to make the opposite half.

use super::{Bezier, END, Lanes, Piece, Shape};
use crate::curve::unit_vector;
use glam::{Vec2, vec2};

/// Radius of a loop and distance to the outer slip roads, m.
const R: f32 = 40.;
const OUT: f32 = 205.;

/// A diverging diamond, in m from the motorway: each crossover, how far
/// either side of it the ramps meet the street, and where the street
/// splits in two. Real ones put the crossovers 180 to 230 m apart.
const CROSS: f32 = 112.;
const MEET: f32 = 43.;
const SPLIT: f32 = 200.;
/// From the line of the street to the middle of each carriageway, m.
const SIDE: f32 = 9.;
/// Where its ramps leave and join the motorway, m along it.
const RAMPS: f32 = 205.;
/// The two ways cross at 45 degrees, each turned half that from the street.
const SKEW: f32 = 22.5;
/// Where the bridge over the motorway starts, m from it.
const BRIDGE: f32 = 26.;

const MOTORWAY: (Lanes, f32) = (Lanes::one_way(2), 120.);
const STREET: (Lanes, f32) = (Lanes::two_way(1), 50.);
const SLIP: (Lanes, f32) = (Lanes::one_way(1), 50.);

#[derive(Default)]
struct Drawing(Vec<Piece>);

impl Drawing {
    /// Turn the roads so far through half a turn to serve the other direction.
    fn opposite_half(&mut self) {
        for i in 0..self.0.len() {
            let piece = self.0[i];
            self.0.push(Piece {
                curve: Bezier(piece.curve.0.map(|p| -p)),
                ..piece
            });
        }
    }

    fn road(&mut self, curve: Bezier, levels: [i8; 2], (lanes, kmh): (Lanes, f32)) {
        self.0.push(Piece {
            curve,
            levels,
            lanes,
            speed: kmh / 3.6,
            through: false,
        });
    }

    /// Straight road cut at each exit, entrance and change of slope.
    fn run(&mut self, kind: (Lanes, f32), point: impl Fn(f32) -> Vec2, stops: &[(f32, i8)]) {
        for &[(a, h), (b, k)] in stops.array_windows() {
            self.road(Bezier::straight(point(a), point(b)), [h, k], kind);
        }
    }

    /// The main highway can take the place of one already on the map.
    fn through(&mut self, point: impl Fn(f32) -> Vec2, stops: &[(f32, i8)]) {
        let start = self.0.len();
        self.run(MOTORWAY, point, stops);
        for piece in &mut self.0[start..] {
            piece.through = true;
        }
    }

    /// Three right turns make one left. Change level on the middle arc,
    /// clear of the merge at either end.
    fn leaf(&mut self, centre: Vec2, heading: Vec2, levels: [i8; 2]) {
        let mut dir = heading;
        for heights in [[levels[0]; 2], levels, [levels[1]; 2]] {
            let start = centre - dir.perp() * R;
            let end = centre + dir * R;
            self.road(Bezier::between(start, dir, end, dir.perp()), heights, SLIP);
            dir = dir.perp();
        }
    }

    /// The smooth curve between two headings: see `Bezier::between`.
    fn bend(&mut self, a: Vec2, from: Vec2, b: Vec2, to: Vec2) {
        self.road(Bezier::between(a, from, b, to), [0, 0], SLIP);
    }

    /// Mirror the roads so far from east to west, and run them the other
    /// way, to serve the traffic going the other way along the street.
    fn mirrored(&mut self) {
        for i in 0..self.0.len() {
            let piece = self.0[i];
            self.0.push(Piece {
                curve: Bezier(piece.curve.0.map(|p| vec2(-p.x, p.y))).reversed(),
                levels: [piece.levels[1], piece.levels[0]],
                ..piece
            });
        }
    }

    /// Leave room inside the curve for a loop.
    fn right(&mut self, a: Vec2, heading: Vec2, b: Vec2) {
        self.road(
            Bezier([a, a + heading * 44., b - heading.perp() * 44., b]),
            [0, 0],
            SLIP,
        );
    }

    /// An S bend between parallel headings.
    fn diagonal(&mut self, a: Vec2, b: Vec2, heading: Vec2) {
        let handle = heading * 58.;
        self.road(Bezier([a, a + handle, b - handle, b]), [0, 0], SLIP);
    }
}

pub(super) fn roads(shape: Shape, gap: f32) -> Vec<Piece> {
    let mut drawing = Drawing::default();
    match shape {
        Shape::Diamond => diamond(&mut drawing, gap),
        Shape::Cloverleaf => cloverleaf(&mut drawing, gap),
        Shape::PartialCloverleaf => partial_cloverleaf(&mut drawing, gap),
        Shape::Trumpet => trumpet(&mut drawing, gap),
        Shape::DivergingDiamond => diverging_diamond(&mut drawing, gap),
    }
    drawing.0
}

fn diamond(d: &mut Drawing, gap: f32) {
    let east = |x| vec2(x, gap);
    let street = |y| vec2(0., y);
    d.through(east, &[(-END, 0), (-150., 0), (150., 0), (END, 0)]);
    d.diagonal(east(-150.), street(80.), Vec2::X);
    d.diagonal(street(80.), east(150.), Vec2::X);
    d.opposite_half();
    d.run(
        STREET,
        street,
        &[
            (-145., 0),
            (-80., 0),
            (-26., 1),
            (26., 1),
            (80., 0),
            (145., 0),
        ],
    );
}

fn cloverleaf(d: &mut Drawing, gap: f32) {
    let east = |x| vec2(x, gap);
    let south = |y| vec2(-gap, y);
    let leaf = R + gap;
    d.through(
        east,
        &[
            (-END, 0),
            (-OUT, 0),
            (-leaf, 0),
            (leaf, 0),
            (OUT, 0),
            (END, 0),
        ],
    );
    d.run(
        MOTORWAY,
        south,
        &[
            (-END, 0),
            (-OUT, 0),
            (-110., 0),
            (-leaf, 1),
            (leaf, 1),
            (110., 0),
            (OUT, 0),
            (END, 0),
        ],
    );
    d.leaf(vec2(leaf, leaf), Vec2::X, [0, 1]);
    d.leaf(vec2(-leaf, leaf), Vec2::Y, [1, 0]);
    d.right(east(-OUT), Vec2::X, south(OUT));
    d.right(south(-OUT), Vec2::Y, -east(OUT));
    d.opposite_half();
}

fn partial_cloverleaf(d: &mut Drawing, gap: f32) {
    let east = |x| vec2(x, gap);
    let street = |y| vec2(0., y);
    let leaf = R + gap;
    d.through(east, &[(-END, 0), (-OUT, 0), (R, 0), (OUT, 0), (END, 0)]);
    d.leaf(vec2(R, leaf), Vec2::X, [0, 1]);
    d.right(east(-OUT), Vec2::X, street(OUT));
    d.diagonal(street(130.), east(OUT), Vec2::X);
    d.opposite_half();
    d.run(
        STREET,
        street,
        &[
            (-END, 0),
            (-OUT, 0),
            (-130., 0),
            (-leaf, 1),
            (leaf, 1),
            (130., 0),
            (OUT, 0),
            (END, 0),
        ],
    );
}

fn trumpet(d: &mut Drawing, gap: f32) {
    let leaf = R + gap;
    let east = |x| vec2(x, gap);
    let west = |x| vec2(x, -gap);
    let north = |y| vec2(gap, y);
    let south = |y| vec2(-gap, y);
    d.through(east, &[(-END, 0), (-150., 0), (150., 0), (END, 0)]);
    d.through(west, &[(END, 0), (-leaf, 0), (-OUT, 0), (-END, 0)]);
    d.run(MOTORWAY, north, &[(END, 0), (150., 0)]);
    d.run(MOTORWAY, south, &[(150., 0), (END, 0)]);
    d.right(east(-150.), Vec2::X, south(150.));
    d.right(north(150.), -Vec2::Y, east(150.));
    d.run(SLIP, north, &[(150., 0), (leaf, 1), (-leaf, 1)]);
    d.run(SLIP, south, &[(-leaf, 1), (leaf, 1), (150., 0)]);
    d.leaf(vec2(-leaf, -leaf), -Vec2::X, [0, 1]);
    // The other left turn sweeps round the outside of the loop.
    let top = vec2(-leaf, -2. * leaf - gap);
    d.road(
        Bezier::between(north(-leaf), -Vec2::Y, top, -Vec2::X),
        [1, 0],
        SLIP,
    );
    d.diagonal(top, west(-OUT), -Vec2::X);
}

/// The street splits into two one-way carriageways that cross over, so
/// that between the crossovers traffic keeps left. Each ramp meets the
/// street on both sides of a crossover: turns to the left between them,
/// turns to the right outside them. So no turn crosses oncoming traffic.
fn diverging_diamond(d: &mut Drawing, gap: f32) {
    let (north, south) = (-Vec2::Y, Vec2::Y);
    // Northbound, south of the motorway, from the street to the bridge.
    let cross = vec2(0., CROSS);
    let skew = unit_vector(-(90. + SKEW).to_radians());
    // Where the ramps meet the street outside the crossover, and inside it.
    let outer = vec2(SIDE, CROSS + MEET);
    let inner = vec2(-SIDE, CROSS - MEET);
    d.bend(vec2(0., SPLIT), north, outer, north);
    // Straight through the X, then a bend into each carriageway where
    // the line of the X reaches it.
    let reach = SIDE / libm::sinf(SKEW.to_radians());
    let (before, after) = (cross - skew * reach, cross + skew * reach);
    for curve in [
        [outer, before, before.lerp(cross, 0.5), cross],
        [cross, cross.lerp(after, 0.5), after, inner],
    ] {
        d.road(Bezier(curve), [0, 0], SLIP);
    }
    d.run(SLIP, |y| vec2(-SIDE, y), &[(inner.y, 0), (BRIDGE, 1)]);
    // The eastbound exit splits to meet both carriageways west of the
    // street, one each side of the crossover.
    let split = vec2(-SIDE - MEET, CROSS);
    d.bend(vec2(-RAMPS, gap), Vec2::X, split, Vec2::X);
    d.bend(split, Vec2::X, inner, north);
    d.bend(split, Vec2::X, vec2(-outer.x, outer.y), south);
    // Southbound, and the entrance east of the street.
    d.mirrored();
    d.through(
        |x| vec2(x, gap),
        &[(-END, 0), (-RAMPS, 0), (RAMPS, 0), (END, 0)],
    );
    d.run(STREET, |y| vec2(0., y), &[(END, 0), (SPLIT, 0)]);
    d.opposite_half();
    d.run(SLIP, |y| vec2(-SIDE, y), &[(BRIDGE, 1), (-BRIDGE, 1)]);
    d.run(SLIP, |y| vec2(SIDE, y), &[(-BRIDGE, 1), (BRIDGE, 1)]);
}
