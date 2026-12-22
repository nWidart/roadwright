//! Raised roads as `Decks` in `app/src/map/decks.ts` paints them: level by
//! level a shadow, pillars, a concrete deck and the road, which takes on more
//! of the colour of its level as it climbs.
use super::verge::KERB;
use super::{Coat, CoatKind, Point, lay};
use crate::theme::{BRIDGE, INK, LEVEL_TINT, LEVELS, PILLAR, SHADE, mix, road_colour};
use std::collections::BTreeMap;

/// How far the deck reaches beyond each kerb, m.
const DECK: f64 = 1.2;
/// How far a shadow falls to the south east for each level, m.
const SHADOW_PER_LEVEL: f64 = 2.6;
/// How far apart the pillars along a road are, m, and how thick.
const PILLAR_EVERY: f64 = 26.;
const PILLAR_WIDTH: f64 = 1.3;
/// A road lower than this, in levels, needs no pillar.
const PILLAR_FROM: f64 = 0.35;
/// A road is raised from this high, in levels: all of a ramp but its foot.
const RAISED_FROM: f64 = 0.02;
/// The steps of colour along a ramp, in levels.
const SHADE_STEP: f64 = 0.1;

/// The raised roads, from the lowest level up.
#[derive(Clone, Debug, uniffi::Record)]
pub struct RaisedDecks {
    /// The `roads` of the `SceneryVersion` it was made from.
    pub roads: u32,
    pub decks: Vec<RaisedDeck>,
}

/// One level of raised roads, in the order to paint it: `shadow`, `coats`,
/// `surfaces`, `joins`, `lines`.
#[derive(Clone, Debug, uniffi::Record)]
pub struct RaisedDeck {
    pub level: u32,
    /// Paint these as one picture and lay that at `shadow_alpha`, so that
    /// two shadows over each other are no darker.
    pub shadow: Vec<Coat>,
    pub shadow_alpha: f32,
    /// The pillars, the deck and the kerbs.
    pub coats: Vec<Coat>,
    /// The road surfaces with round joins and square ends. For each: the
    /// number of points, the width, the colour at A and at B as 0xRRGGBB, the
    /// height in levels, A and B as x, y, then x, y for each point. Where the
    /// colours differ, blend them evenly along the straight line from A to B.
    pub surfaces: super::PackedFloats,
    /// The surfaces where roads meet.
    pub joins: Vec<Coat>,
    /// The lines on these roads, laid out as `TownMap.markings`.
    pub lines: super::PackedFloats,
}

/// A place on a road and its height in levels.
type Spot = [f64; 3];

struct Road {
    /// 0 for a surface, or one more than the kind of a marking.
    kind: f32,
    width: f64,
    speeds: [f32; 2],
    spots: Vec<Spot>,
}

struct Meeting {
    radius: f64,
    colour: u32,
    at: Point,
    corners: Vec<Point>,
}

/// The rows of `Sim::raised_pavement`.
fn roads(mut rows: &[f32]) -> Vec<Road> {
    let mut roads = Vec::new();
    while let [count, kind, width, speed, end, rest @ ..] = rows {
        let (spots, after) = rest.split_at(3 * *count as usize);
        roads.push(Road {
            kind: *kind,
            width: f64::from(*width),
            speeds: [*speed, *end],
            spots: (spots.as_chunks::<3>().0.iter())
                .map(|spot| spot.map(f64::from))
                .collect(),
        });
        rows = after;
    }
    roads
}

/// The rows of `Sim::raised_junctions` at one level.
fn meetings(mut rows: &[f32], level: u32) -> Vec<Meeting> {
    let mut found = Vec::new();
    while let [count, at_level, radius, speed, x, y, rest @ ..] = rows {
        let (corners, after) = rest.split_at(2 * *count as usize);
        if *at_level == level as f32 {
            found.push(Meeting {
                radius: f64::from(*radius),
                colour: road_colour(*speed),
                at: super::wide([*x, *y]),
                corners: (corners.as_chunks::<2>().0.iter())
                    .map(|&p| super::wide(p))
                    .collect(),
            });
        }
        rows = after;
    }
    found
}

/// The height, in levels, from which something is painted at a level above
/// the ground.
fn start_of(level: u32) -> f64 {
    if level == 1 {
        RAISED_FROM
    } else {
        f64::from(level) - 0.5
    }
}

/// The heights, in levels, from which something is painted on each level
/// above the ground, the lowest first. A vehicle goes on the level that is the
/// number of these at or below its height. They never change.
#[uniffi::export]
pub fn deck_starts() -> Vec<f32> {
    (1..=sim::elevation::HIGHEST as u32)
        .map(|level| start_of(level) as f32)
        .collect()
}

/// The level that something at a height is painted at.
fn level_of(height: f64, highest: u32) -> u32 {
    if height < RAISED_FROM {
        0
    } else {
        (height.round() as u32).clamp(1, highest)
    }
}

/// A place a share `t` of the way between two.
fn toward(a: Spot, b: Spot, t: f64) -> Spot {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// The parts of a road painted at `level`. Where it goes from one level to
/// the next, both parts run to the place between them.
fn stretches(spots: &[Spot], level: u32, highest: u32) -> Vec<Vec<Spot>> {
    let mut found: Vec<Vec<Spot>> = Vec::new();
    let mut open = false;
    for pair in spots.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (start, end) = (level_of(a[2], highest), level_of(b[2], highest));
        if level < start.min(end) || level > start.max(end) {
            continue;
        }
        // A straight road may climb through two levels with only two points.
        let cut = |side: u32| {
            let height = start_of(if side < level { level } else { level + 1 });
            let mut at = toward(a, b, (height - a[2]) / (b[2] - a[2]));
            at[2] = height;
            at
        };
        if !open {
            found.push(vec![if start == level { a } else { cut(start) }]);
        }
        open = end == level;
        let last = found.last_mut().expect("a stretch was opened");
        last.push(if open { b } else { cut(end) });
    }
    found
}

/// A stretch cut where its height, in steps, changes. The pieces share ends.
fn runs(spots: &[Spot]) -> Vec<(Vec<Point>, f64)> {
    let mut steps = vec![spots[0]];
    for pair in spots.windows(2) {
        let count = ((pair[1][2] - pair[0][2]).abs() / SHADE_STEP)
            .ceil()
            .max(1.);
        steps.extend((1..=count as u32).map(|i| toward(pair[0], pair[1], f64::from(i) / count)));
    }
    let mut found: Vec<(Vec<Point>, f64)> = Vec::new();
    for [x, y, height] in steps {
        let height = in_steps(height);
        match found.last_mut() {
            Some((points, last)) if *last == height => points.push([x, y]),
            last => {
                if let Some((points, _)) = last {
                    points.push([x, y]);
                }
                found.push((vec![[x, y]], height));
            }
        }
    }
    found.retain(|(points, _)| points.len() >= 2);
    found
}

fn in_steps(height: f64) -> f64 {
    (height / SHADE_STEP).round() * SHADE_STEP
}

/// The colour of a road surface at a height in levels.
fn surface_at(base: u32, height: f64) -> u32 {
    let top = LEVELS.len() - 1;
    let tint = |level: usize| match level {
        0 => base,
        _ => mix(base, LEVELS[level], LEVEL_TINT),
    };
    let low = (height.floor() as usize).min(top);
    mix(tint(low), tint((low + 1).min(top)), height - low as f64)
}

/// How far the deck reaches at a height: it grows out of the ground.
fn deck_of(height: f64) -> f64 {
    DECK * (height / PILLAR_FROM).min(1.)
}

/// Lines of one colour, each width in a coat of its own.
#[derive(Default)]
struct Lines(BTreeMap<u64, Vec<f32>>);

impl Lines {
    fn add(&mut self, width: f64, points: impl ExactSizeIterator<Item = Point>) {
        // Micrometres, so that widths that round alike share a coat.
        lay(
            self.0.entry((width * 1e6).round() as u64).or_default(),
            points,
        );
    }

    fn coats(self, colour: u32, round_ends: bool) -> impl Iterator<Item = Coat> {
        self.0.into_iter().map(move |(width, shapes)| Coat {
            round_ends,
            ..Coat::line(shapes, width as f64 / 1e6, colour)
        })
    }
}

/// The places where roads meet, `grow` metres larger on every side.
fn patches(meets: &[Meeting], fall: f64, grow: f64, colour: u32) -> Vec<Coat> {
    let (mut fills, mut discs, mut edges) = (Vec::new(), Vec::new(), Lines::default());
    for meet in meets {
        let corners = || meet.corners.iter().map(|p| p.map(|v| v + fall));
        if meet.corners.len() >= 3 {
            lay(&mut fills, corners());
        }
        if grow > 0. && meet.corners.len() >= 2 {
            let ring: Vec<_> = corners().chain(corners().take(1)).collect();
            edges.add(2. * grow, ring.into_iter());
        }
        if meet.radius + grow > 0. {
            let [x, y] = meet.at.map(|v| (v + fall) as f32);
            discs.extend([x, y, (meet.radius + grow) as f32]);
        }
    }
    let coat =
        |kind, shapes: Vec<f32>| (!shapes.is_empty()).then(|| Coat::new(kind, shapes, colour));
    (coat(CoatKind::Fill, fills).into_iter())
        .chain(edges.coats(colour, false))
        .chain(coat(CoatKind::Dots, discs))
        .collect()
}

/// Where the pillars stand and how high: under each side of a road every so
/// often, and under the middle of each junction.
fn pillars(surfaces: &[(&Road, Vec<Vec<Spot>>)], meets: &[Meeting], level: u32) -> Vec<Spot> {
    let mut standing: Vec<_> = (meets.iter())
        .map(|meet| [meet.at[0], meet.at[1], level.into()])
        .collect();
    for (road, stretches) in surfaces {
        let side = road.width / 2. + DECK / 2.;
        for stretch in stretches {
            let (mut next, mut done) = (PILLAR_EVERY / 2., 0.);
            for pair in stretch.windows(2) {
                let (dx, dy) = (pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]);
                let length = dx.hypot(dy);
                if length == 0. {
                    continue;
                }
                while next <= done + length {
                    let [x, y, height] = toward(pair[0], pair[1], (next - done) / length);
                    if height >= PILLAR_FROM {
                        let (u, v) = (dx / length * side, dy / length * side);
                        standing.extend([[x - v, y + u, height], [x + v, y - u, height]]);
                    }
                    next += PILLAR_EVERY;
                }
                done += length;
            }
        }
    }
    standing
}

/// Every level that has a road, from `Sim::raised_pavement` and
/// `Sim::raised_junctions`.
pub fn decks(pavement: &[f32], junctions: &[f32], highest: u32) -> Vec<RaisedDeck> {
    let roads = roads(pavement);
    (1..=highest)
        .filter_map(|level| deck(&roads, &meetings(junctions, level), level, highest))
        .collect()
}

fn deck(roads: &[Road], meets: &[Meeting], level: u32, highest: u32) -> Option<RaisedDeck> {
    let here: Vec<_> = (roads.iter())
        .map(|road| (road, stretches(&road.spots, level, highest)))
        .filter(|(_, stretches)| !stretches.is_empty())
        .collect();
    if here.is_empty() && meets.is_empty() {
        return None;
    }
    let (mut surfaces, marks): (Vec<_>, Vec<_>) =
        here.into_iter().partition(|(road, _)| road.kind == 0.);
    // A faster road covers the start of a slower one.
    let slowest = |road: &Road| road.speeds[0].min(road.speeds[1]);
    surfaces.sort_by(|(a, _), (b, _)| slowest(a).total_cmp(&slowest(b)));

    let mut shadow = Lines::default();
    for (road, stretches) in &surfaces {
        for stretch in stretches {
            let fallen =
                (stretch.iter()).map(|&[x, y, h]| [x, y].map(|v| v + h * SHADOW_PER_LEVEL));
            shadow.add(road.width + 2. * (KERB + DECK), fallen);
        }
    }
    // The web leaves the corners of a shadow as they are and grows its disc.
    let fall = f64::from(level) * SHADOW_PER_LEVEL;
    let mut shadow: Vec<_> = shadow.coats(INK, false).collect();
    shadow.extend(
        patches(meets, fall, KERB + DECK, INK)
            .into_iter()
            .filter(|coat| coat.kind != CoatKind::Line),
    );

    let mut legs = Vec::new();
    for [x, y, height] in pillars(&surfaces, meets, level) {
        let fall = height * SHADOW_PER_LEVEL;
        lay(&mut legs, [[x, y], [x + fall, y + fall]].into_iter());
    }
    let mut coats = Vec::new();
    if !legs.is_empty() {
        for (extra, colour) in [(2. * KERB, INK), (0., PILLAR)] {
            coats.push(Coat {
                round_ends: true,
                ..Coat::line(legs.clone(), PILLAR_WIDTH + extra, colour)
            });
        }
    }

    let pieces: Vec<_> = (surfaces.iter())
        .flat_map(|(road, stretches)| {
            let runs = stretches.iter().flat_map(|stretch| runs(stretch));
            runs.map(move |(points, height)| (*road, points, height))
        })
        .collect();
    let at_level = f64::from(level);
    // The edge of the deck, the deck, then the kerbs of the road on it.
    for (colour, kerb, reach) in [(INK, KERB, 1.), (BRIDGE, 0., 1.), (INK, KERB, 0.)] {
        let extra = |height| kerb + reach * deck_of(height);
        let mut lines = Lines::default();
        for (road, points, height) in &pieces {
            lines.add(road.width + 2. * extra(*height), points.iter().copied());
        }
        coats.extend(lines.coats(colour, false));
        coats.extend(patches(meets, 0., extra(at_level), colour));
    }

    let mut painted = Vec::new();
    for (road, points, height) in &pieces {
        let [base, far] = road.speeds.map(road_colour);
        let (a, b) = (road.spots[0], road.spots[road.spots.len() - 1]);
        // Where the speed changes too, the web blends the colours of the two
        // ends of the whole road, each at its own height.
        let colours = if base == far {
            [surface_at(base, *height); 2]
        } else {
            [(base, a), (far, b)].map(|(colour, end)| surface_at(colour, in_steps(end[2])))
        };
        painted.extend([points.len() as f32, road.width as f32]);
        painted.extend(colours.map(|colour| colour as f32));
        painted.push(*height as f32);
        painted.extend([a[0], a[1], b[0], b[1]].map(|v| v as f32));
        painted.extend(points.iter().flatten().map(|&v| v as f32));
    }

    let joins = (meets.iter())
        .flat_map(|meet| {
            let colour = surface_at(meet.colour, at_level);
            patches(std::slice::from_ref(meet), 0., 0., colour)
        })
        .collect();

    let mut lines = Vec::new();
    for (road, stretches) in &marks {
        for stretch in stretches {
            lines.extend([stretch.len() as f32, road.kind - 1., road.speeds[0]]);
            lines.extend(stretch.iter().flat_map(|&[x, y, _]| [x as f32, y as f32]));
        }
    }
    Some(RaisedDeck {
        level,
        shadow,
        shadow_alpha: (2.4 * SHADE) as f32,
        coats,
        surfaces: painted.into(),
        joins,
        lines: lines.into(),
    })
}
