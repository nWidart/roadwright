//! The flat map's country as the web game draws it: fertile fields, water
//! and mountains, which never change, and the verges, bridges and trees,
//! which follow the roads and buildings. The phones get coats of paint to
//! lay in order. The pictures and colours that are the same for every town
//! come from `ios/map-art.mjs` instead.
//!
//! The rules are ports of `app/src/map`. `app/test/native-scenery.test.mjs`
//! writes numbers from the TypeScript code that the tests here check, and
//! fails when the two drift apart.
use super::{Game, PackedFloats, packed::lines};
use std::{
    f64::consts::{FRAC_1_SQRT_2, PI},
    mem,
};

mod clearing;
pub(crate) mod decks;
mod noise;
mod peaks;
pub(crate) mod verge;
pub(crate) mod water;

/// What a coat paints.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum CoatKind {
    /// Closed outlines. For each: the number of points, then x, y for each.
    /// Fill them all as one path by the non-zero rule, so that two that
    /// overlap are no darker.
    Fill,
    /// Lines `width` wide with round joins, laid out as for `Fill`. Stroke
    /// them all as one path.
    Line,
    /// Discs: x, y and radius for each. Fill them as one path.
    Dots,
    /// Triangles: a colour as 0xRRGGBB, then x, y for each corner. They
    /// share edges, so go round each with a hairline of its own colour.
    Triangles,
}

/// Ground with a texture of its own, under `ground` in `art.json`.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum Texture {
    Field,
    Water,
}

/// One coat of paint, in metres on the map.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Coat {
    pub kind: CoatKind,
    pub shapes: PackedFloats,
    /// 0xRRGGBB. A coat without one only lays its texture.
    pub colour: Option<u32>,
    /// Lay this ground's pictures inside the shapes, over the colour.
    pub texture: Option<Texture>,
    /// How far the pictures are turned about the middle of the map, in
    /// radians: ripples run along a river.
    pub angle: f32,
    /// For the colour and the texture together.
    pub alpha: f32,
    /// Of a line, in metres.
    pub width: f32,
    /// Whether lines have round ends. Otherwise they stop square.
    pub round_ends: bool,
}

impl Coat {
    fn new(kind: CoatKind, shapes: Vec<f32>, colour: u32) -> Self {
        Self {
            kind,
            shapes: shapes.into(),
            colour: Some(colour),
            texture: None,
            angle: 0.,
            alpha: 1.,
            width: 0.,
            round_ends: false,
        }
    }

    fn line(shapes: Vec<f32>, width: f64, colour: u32) -> Self {
        Self {
            width: width as f32,
            ..Self::new(CoatKind::Line, shapes, colour)
        }
    }

    fn alpha(self, alpha: f64) -> Self {
        Self {
            alpha: alpha as f32,
            ..self
        }
    }
}

/// Counts that go up when the town changes, and never come back to an earlier
/// value, not even with an undo. They say whether what was read from this
/// game still holds. They mean nothing for another game.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct SceneryVersion {
    /// Goes up with each edit, undo and redo, also one that moves nothing.
    pub edits: u32,
    pub roads: u32,
    pub buildings: u32,
}

/// The ground beside and under the roads.
#[derive(Clone, Debug, uniffi::Record)]
pub struct Roadside {
    /// The `roads` of the `SceneryVersion` it was made from.
    pub roads: u32,
    /// In the order to paint them.
    pub coats: Vec<Coat>,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct StandingTrees {
    pub version: SceneryVersion,
    /// For each: x, y, the radius of its crown in metres, its kind, which is
    /// a place in `trees` of `art.json`, and how far to turn the crown in
    /// radians.
    pub trees: PackedFloats,
}

/// Which of the baked looks in `lots.json` a building has.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct LotLook {
    /// A place in the lot's `seeds`, which names one of its `looks`.
    pub seed: u32,
    /// How light a slope is that faces the way the building does, from 0 in
    /// the shade to 4 in the sun: a place in the `front` of a fill.
    pub front: u32,
    /// The same for a slope that faces a quarter turn further: a place in
    /// the `side` of a fill.
    pub side: u32,
}

/// The look of a building from its saved design and its facing in radians.
/// The tilted map on iOS picks the same look by the same rule.
#[uniffi::export]
pub fn lot_look(design: i32, facing: f32) -> LotLook {
    // Regularly spaced plots often share low bits in older towns.
    let mixed = (design as u32).wrapping_mul(0x9e37_79b9);
    let (sin, cos) = f64::from(facing).sin_cos();
    // The light comes from the north west. The web rounds it to halves, with
    // a tie towards the light.
    let light = |x: f64, y: f64| (2. - 2. * FRAC_1_SQRT_2 * (x + y) + 0.5).floor() as u32;
    LotLook {
        seed: ((u64::from(mixed) * 8) >> 32) as u32,
        front: light(cos, sin),
        side: light(-sin, cos),
    }
}

#[uniffi::export]
impl Game {
    /// The fields, the water and the mountains, in the order to paint them
    /// over the grass. They never change: read them once for each town.
    pub fn country(&self) -> Vec<Coat> {
        let terrain = self.0.lock().unwrap().sim.terrain();
        let shapes = water::shapes(&terrain);
        let mut coats = water::fields(&shapes);
        coats.extend(water::water(&shapes));
        coats.extend(peaks::mountains(&shapes));
        coats
    }

    /// What a reading of the map would be made from now. Cheap: ask
    /// after every edit and every batch of steps, as homes grow by
    /// themselves.
    pub fn scenery_version(&self) -> SceneryVersion {
        version(&self.0.lock().unwrap().sim)
    }

    /// The worn ground beside the roads, then the bridges over water, to
    /// paint over the country and under the lots and the roads. Read them
    /// again when `roads` in `scenery_version` changes. Work on this away
    /// from the main thread, and drop a result whose `roads` is not the
    /// latest any more.
    pub fn roadside(&self) -> Roadside {
        let mut state = self.0.lock().unwrap();
        // Another reading at the same time only has more to work out.
        let mut worn = mem::take(&mut state.verges);
        let sim = &state.sim;
        let SceneryVersion { roads, .. } = version(sim);
        let (strips, junctions) = (sim.pavement(true), sim.junctions_for_view(true));
        let (ground, all) = (sim.bridges_for_view(true), sim.bridges());
        drop(state);
        let mut coats = verge::verges(&strips, &junctions, &ground, &mut worn);
        self.0.lock().unwrap().verges = worn;
        coats.extend(verge::bridges(&all));
        Roadside { roads, coats }
    }

    /// The roads above the ground, as solid shapes from the lowest level up,
    /// to paint over the trees. Read them again when `roads` in
    /// `scenery_version` changes, and drop a result as for `roadside`.
    pub fn raised_decks(&self) -> decks::RaisedDecks {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let SceneryVersion { roads, .. } = version(sim);
        let (pavement, junctions) = (sim.raised_pavement(), sim.raised_junctions());
        let highest = sim.highest_level() as u32;
        drop(state);
        let decks = decks::decks(&pavement, &junctions, highest);
        decks::RaisedDecks { roads, decks }
    }

    /// The trees that no road or building has taken the place of. Read them
    /// again when `roads` or `buildings` in `scenery_version` changes, and
    /// drop a result whose `version` has not the latest of these two.
    pub fn standing_trees(&self) -> StandingTrees {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let (version, trees) = (version(sim), sim.trees());
        let (roads, sidewalks) = (sim.roads(), sim.sidewalks());
        let (junctions, buildings) = (sim.junctions_for_view(true), sim.buildings());
        drop(state);
        let taken = clearing::Clearing::new(
            &roads,
            &sidewalks,
            sim_wasm::pavement(),
            &junctions,
            &buildings,
        );
        StandingTrees {
            version,
            trees: clearing::standing(&trees, &taken).into(),
        }
    }
}

fn version(sim: &sim_wasm::Sim) -> SceneryVersion {
    SceneryVersion {
        edits: sim.edit_revision(),
        roads: sim.road_changes(),
        buildings: sim.building_changes(),
    }
}

/// Adds an outline or a line to a list of them.
fn lay(list: &mut Vec<f32>, points: impl ExactSizeIterator<Item = Point>) {
    list.push(points.len() as f32);
    list.extend(points.flat_map(|[x, y]| [x as f32, y as f32]));
}

type Point = [f64; 2];

fn wide([x, y]: [f32; 2]) -> Point {
    [x.into(), y.into()]
}

/// The middle of an outline, and how far its points are from it on average.
pub(crate) fn middle_of(points: &[Point]) -> (Point, f64) {
    let count = points.len() as f64;
    let (mut x, mut y, mut size) = (0., 0., 0.);
    for p in points {
        x += p[0] / count;
        y += p[1] / count;
    }
    for p in points {
        size += (p[0] - x).hypot(p[1] - y) / count;
    }
    ([x, y], size)
}

/// Twice the area inside an outline, below zero when it goes round against
/// the clock.
fn area(points: &[Point]) -> f64 {
    let next = points.iter().cycle().skip(1);
    (points.iter().zip(next))
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
        .sum()
}

/// A share `t` of the way from one point to another.
fn between(p: Point, q: Point, t: f64) -> Point {
    [0, 1].map(|k| p[k] + (q[k] - p[k]) * t)
}

/// The place `distance` out from a point.
fn along([x, y]: Point, [dx, dy]: Point, distance: f64) -> Point {
    [x + dx * distance, y + dy * distance]
}

/// An eased step from 0 at `from` to 1 at `to`.
fn smoothstep(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod tests;
