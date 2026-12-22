//! What lies flat beside and under ground roads: the worn verge of
//! `app/src/map/roadside.ts` with its ragged edge, and the bridges over
//! water of `map/roads.ts`.
use super::noise::{mottling, soft};
use super::{Coat, CoatKind, PI, Point, along, area, between, lay, lines, wide};
use crate::theme::{BRIDGE, INK, ROADSIDE_EARTH, ROADSIDE_GRASS, mix};
use std::{
    collections::{BTreeMap, HashMap},
    thread,
};

/// Width of the outline along each side of a road, m.
pub const KERB: f64 = 0.55;
/// How far the deck of a bridge reaches beyond each side of its road, m.
const DECK: f64 = 1.8;
/// How strong the verge is over the ground.
const STRENGTH: f64 = 0.9;
/// How far apart the points along a ragged edge are, m. A big town has
/// hundreds of kilometres of it, so take no more than show.
const STEP: f64 = 2.5;
/// Points that turn more than about 25 degrees from the last stay however
/// close they are.
const BEND: f64 = 0.9;

/// Width of the shoulder beside a road, m, by its speed limit in m/s.
pub fn shoulder_width(speed: f32) -> f64 {
    match (f64::from(speed) * 3.6).round() {
        100.0.. => 2.4,
        70.0.. => 1.9,
        _ => 1.2,
    }
}

/// How far out the worn grass reaches at a place, m.
pub fn grass_reach(at: Point, width: f64) -> f64 {
    let ragged =
        0.72 + 0.42 * soft(at.map(|v| v * 0.32)) + 0.16 * (mottling(at.map(|v| v * 2.1)) - 0.5);
    width * ragged
}

/// How far out the packed earth next to the road reaches at a place, m.
pub fn earth_reach(at: Point, width: f64) -> f64 {
    width * (0.5 + 0.2 * soft(at.map(|v| v * 0.7 + 9.)))
}

/// A place on the edge of a road, and the way out from there.
type Edge = (Point, Point);

/// Both edges of every road strip and round every junction, as runs with
/// the width of the shoulder. `dry` says where there is ground: a bridge has
/// no verge.
pub fn edges(
    strips: &[f32],
    junctions: &[f32],
    dry: impl Fn(Point) -> bool,
) -> Vec<(Vec<Edge>, f64)> {
    let mut runs = Vec::new();
    for strip in lines(strips, 3) {
        let path = sections(strip.points);
        let half = f64::from(strip.extra[1]) / 2.;
        let width = shoulder_width(strip.extra[0].min(strip.extra[2]));
        let runs_dry: Vec<_> = path.split(|&(at, _)| !dry(at)).collect();
        for side in [-1., 1.] {
            for run in &runs_dry {
                let edge = run
                    .iter()
                    .map(|&(at, out)| (along(at, out, side * half), out.map(|v| side * v)));
                runs.push((edge.collect(), width));
            }
        }
    }
    for patch in lines(junctions, 4) {
        let &[radius, speed, x, y] = patch.extra else {
            unreachable!("four values")
        };
        let width = shoulder_width(speed);
        let corners: Vec<_> = patch.points.iter().copied().map(wide).collect();
        let mut round = outline(&corners);
        if radius > 0. {
            let circle: Vec<_> = (0..24)
                .map(|i| {
                    let (sin, cos) = (f64::from(i) * PI / 12.).sin_cos();
                    along(wide([x, y]), [cos, sin], radius.into())
                })
                .collect();
            round.extend(outline(&circle));
        }
        runs.extend(round.into_iter().map(|edge| (edge, width)));
    }
    runs.retain(|(edge, _)| edge.len() > 1);
    runs
}

/// The points of a line with the way to its right at each, which meets the
/// next piece on the bisector.
fn sections(line: &[[f32; 2]]) -> Vec<Edge> {
    let mut path: Vec<Edge> = Vec::new();
    for at in line.iter().copied().map(wide) {
        let mut out = [0., 0.];
        if let Some((last, before)) = path.last_mut() {
            let (dx, dy) = (at[0] - last[0], at[1] - last[1]);
            let length = dx.hypot(dy);
            if length < 0.001 {
                continue;
            }
            out = [-dy / length, dx / length];
            if *before == [0., 0.] {
                *before = out;
            } else {
                // Limit the join at a very sharp corner.
                let scale = 1. / (1. + out[0] * before[0] + out[1] * before[1]).max(0.5);
                *before = [0, 1].map(|k| (out[k] + before[k]) * scale);
            }
        }
        path.push((at, out));
    }
    path
}

/// Out from each side of a closed outline, rounded at its outside corners.
/// A line of two points, as at a dead end, gets both sides.
fn outline(corners: &[Point]) -> Vec<Vec<Edge>> {
    let count = corners.len();
    if count < 2 {
        return Vec::new();
    }
    let next = |i: usize| (i + 1) % count;
    let turn = if area(corners) < 0. { -1. } else { 1. };
    let normals: Vec<Point> = (0..count)
        .map(|i| {
            let (a, b) = (corners[i], corners[next(i)]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let mut length = dx.hypot(dy);
            if length == 0. {
                length = 1.;
            }
            [turn * dy / length, -turn * dx / length]
        })
        .collect();
    let mut runs = Vec::new();
    for (i, &[nx, ny]) in normals.iter().enumerate() {
        let (a, b, [mx, my]) = (corners[i], corners[next(i)], normals[next(i)]);
        runs.push(vec![(a, [nx, ny]), (b, [nx, ny])]);
        // Round the corner at the end of this side when it turns outwards.
        let mut sweep = (nx * my - ny * mx).atan2(nx * mx + ny * my);
        // Rounding decides the sign of a turn right back.
        if (sweep.abs() - PI).abs() < 1e-6 {
            sweep = PI;
        }
        if count == 2 {
            sweep = turn * PI;
        }
        if sweep * turn > 1e-6 {
            let steps = (sweep.abs() / (PI / 8.)).ceil().max(1.);
            let from = ny.atan2(nx);
            let fan = (0..=steps as u32).map(|step| {
                let (sin, cos) = (from + sweep * f64::from(step) / steps).sin_cos();
                (b, [cos, sin])
            });
            runs.push(fan.collect());
        }
    }
    runs
}

/// The worn grass and the packed earth along each run of edge, from the last
/// time: an edit leaves nearly all of them as they are. The key is the run,
/// every number of it as its bits, and then the width of its shoulder.
#[derive(Default)]
pub struct Worn {
    bands: HashMap<Vec<u64>, Bands>,
    /// How many runs had to be worked out the last time.
    #[cfg(test)]
    pub fresh: usize,
}

type Bands = (Vec<f32>, Vec<f32>);

/// The worn grass, then the packed earth over it, for the strips and
/// patches of the ground roads less where `bridges` carry them over water.
/// `worn` is from the last call, and the next call wants the one that comes
/// back.
pub fn verges(
    strips: &[f32],
    junctions: &[f32],
    bridges: &[f32],
    mut worn: Worn,
) -> (Vec<Coat>, Worn) {
    let spans: Vec<_> = lines(bridges, 2)
        .map(|bridge| {
            let points: Vec<_> = bridge.points.iter().copied().map(wide).collect();
            // Wide enough for a lane that eases out beside the bridge.
            (points, f64::from(bridge.extra[0]) / 2. + 2.)
        })
        .collect();
    let dry = |at: Point| {
        !spans.iter().any(|(points, reach)| {
            points
                .windows(2)
                .any(|pair| distance(pair[0], pair[1], at) < *reach)
        })
    };
    let runs = joined(edges(strips, junctions, dry));
    let keys: Vec<Vec<u64>> = runs.iter().map(key).collect();
    let mut bands: HashMap<_, _> = HashMap::with_capacity(keys.len());
    let mut fresh = Vec::new();
    for (key, run) in keys.iter().zip(&runs) {
        if let Some((key, band)) = worn.bands.remove_entry(key) {
            bands.insert(key, band);
        } else if !bands.contains_key(key) {
            fresh.push((key, run));
        }
    }
    // The player waits for this after each edit, and a big town has a lot
    // of ragged edge. Share it out.
    let threads = thread::available_parallelism().map_or(1, |count| count.get().min(4));
    let band_of = |(edge, width): &(Vec<Edge>, f64)| {
        let (mut grass, mut earth) = (Vec::new(), Vec::new());
        let ragged = in_steps(edge, *width);
        band(&mut grass, edge, &ragged, |at| grass_reach(at, *width));
        band(&mut earth, edge, &ragged, |at| earth_reach(at, *width));
        (grass, earth)
    };
    thread::scope(|scope| {
        let parts: Vec<_> = fresh
            .chunks(fresh.len().div_ceil(threads).max(1))
            .map(|part| {
                share(scope, move || {
                    let made = part.iter().map(|&(key, run)| (key.clone(), band_of(run)));
                    made.collect::<Vec<_>>()
                })
            })
            .collect();
        for part in parts {
            bands.extend(part());
        }
    });
    worn = Worn {
        #[cfg(test)]
        fresh: fresh.len(),
        bands,
    };
    let (mut grass, mut earth) = (Vec::new(), Vec::new());
    for key in &keys {
        let (worn_grass, packed_earth) = &worn.bands[key];
        grass.extend_from_slice(worn_grass);
        earth.extend_from_slice(packed_earth);
    }
    if grass.is_empty() {
        return (Vec::new(), worn);
    }
    // Specks of gravel darken the browser's earth a little.
    let coats = [
        (grass, ROADSIDE_GRASS),
        (earth, mix(ROADSIDE_EARTH, 0, 0.005)),
    ]
    .into_iter()
    .map(|(shapes, colour)| Coat::new(CoatKind::Fill, shapes, colour).alpha(STRENGTH));
    (coats.collect(), worn)
}

/// What the bands along a run are made from.
fn key((edge, width): &(Vec<Edge>, f64)) -> Vec<u64> {
    let numbers = edge.iter().flat_map(|&(at, out)| at.into_iter().chain(out));
    numbers.chain([*width]).map(f64::to_bits).collect()
}

/// Runs that go on where the one before stops, as round a corner, as one.
fn joined(runs: Vec<(Vec<Edge>, f64)>) -> Vec<(Vec<Edge>, f64)> {
    let mut all: Vec<(Vec<Edge>, f64)> = Vec::new();
    for (edge, width) in runs {
        if let Some((before, last)) = all.last_mut()
            && *last == width
            && let Some((at, out)) = before.last()
            && *at == edge[0].0
            && out[0] * edge[0].1[0] + out[1] * edge[0].1[1] > 0.999
        {
            before.extend(&edge[1..]);
        } else {
            all.push((edge, width));
        }
    }
    all
}

/// Does the work on another thread, and gives a way to wait for the result.
/// A system that is short of memory may refuse a thread: then the work is
/// done on this one, as soon as somebody waits for it.
fn share<'scope, T: Send + 'scope>(
    scope: &'scope thread::Scope<'scope, '_>,
    work: impl Fn() -> T + Copy + Send + 'scope,
) -> impl FnOnce() -> T {
    let thread = thread::Builder::new().spawn_scoped(scope, work);
    move || match thread {
        Ok(thread) => thread.join().unwrap(),
        Err(_) => work(),
    }
}

pub fn distance(a: Point, b: Point, at: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let mut length = dx * dx + dy * dy;
    if length == 0. {
        length = 1.;
    }
    let t = (((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / length).clamp(0., 1.);
    (at[0] - a[0] - t * dx).hypot(at[1] - a[1] - t * dy)
}

/// The same edge with its points as far apart as the noise needs.
fn in_steps(edge: &[Edge], width: f64) -> Vec<Edge> {
    let mut all = vec![edge[0]];
    for (i, &(b, to)) in edge.iter().enumerate().skip(1) {
        let (a, from) = all[all.len() - 1];
        let (p, q) = (along(a, from, width), along(b, to, width));
        let length = (q[0] - p[0]).hypot(q[1] - p[1]);
        let bends = from[0] * to[0] + from[1] * to[1] < BEND;
        if length < STEP && !bends && i + 1 < edge.len() {
            continue;
        }
        let steps = (length / STEP).round().max(1.);
        all.extend((1..=steps as u32).map(|step| {
            let t = f64::from(step) / steps;
            (between(a, b, t), between(from, to, t))
        }));
    }
    all
}

/// Lays the ground between an edge and how far `reach` lets it go from the
/// points of `ragged`. Every outline goes round the same way, so that
/// overlaps add up when filled.
fn band(shapes: &mut Vec<f32>, edge: &[Edge], ragged: &[Edge], reach: impl Fn(Point) -> f64) {
    let outer = ragged.iter().map(|&(at, out)| {
        // The noise belongs to the place it cuts: walk there in two steps.
        let near = reach(at);
        along(at, out, reach(along(at, out, near)))
    });
    let mut points: Vec<_> = outer.collect();
    // The kerb hides the other side, so small steps there may go.
    for &(at, _) in edge.iter().rev() {
        let last = points[points.len() - 1];
        if (at[0] - last[0]).hypot(at[1] - last[1]) > KERB {
            points.push(at);
        }
    }
    if area(&points) < 0. {
        points.reverse();
    }
    lay(shapes, points.into_iter());
}

/// The shadow, the deck and the rail posts of each bridge over water.
pub fn bridges(bridges: &[f32]) -> Vec<Coat> {
    // Roads of one width share a coat.
    let mut widths: BTreeMap<u32, Vec<Vec<Point>>> = BTreeMap::new();
    for bridge in lines(bridges, 1) {
        let points = bridge.points.iter().copied().map(wide).collect();
        let width = bridge.extra[0].to_bits();
        widths.entry(width).or_default().push(points);
    }
    let mut coats = Vec::new();
    let mut coat = |extra: f64, [dx, dy]: Point, colour: u32, alpha: f64| {
        for (&width, group) in &widths {
            let mut shapes = Vec::new();
            for points in group {
                lay(&mut shapes, points.iter().map(|[x, y]| [x + dx, y + dy]));
            }
            let width = f64::from(f32::from_bits(width)) + 2. * extra;
            coats.push(Coat::line(shapes, width, colour).alpha(alpha));
        }
    };
    coat(DECK + KERB, [1.65, 0.95], INK, 0.22);
    coat(DECK + KERB, [0., 0.], INK, 1.);
    coat(DECK, [0., 0.], BRIDGE, 1.);
    let mut posts = Vec::new();
    for (&width, group) in &widths {
        let rail = f64::from(f32::from_bits(width)) / 2. + KERB + (DECK - KERB) / 2.;
        for points in group {
            // A post on each side every 4 m.
            let (mut next, mut done) = (1.5, 0.);
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let length = (b[0] - a[0]).hypot(b[1] - a[1]);
                if length == 0. {
                    continue;
                }
                let ahead = [(b[0] - a[0]) / length, (b[1] - a[1]) / length];
                while next <= done + length {
                    let at = along(a, ahead, next - done);
                    for side in [rail, -rail] {
                        let [x, y] = along(at, [-ahead[1], ahead[0]], side);
                        posts.extend([x as f32, y as f32, 0.38]);
                    }
                    next += 4.;
                }
                done += length;
            }
        }
    }
    if !posts.is_empty() {
        coats.push(Coat::new(CoatKind::Dots, posts, INK));
    }
    coats
}
