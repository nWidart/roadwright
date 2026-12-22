//! The noise and air pollution fields of the web game, painted once for
//! both phones. Follows map/environment-field.ts and map/environment.ts.
use crate::{Game, words::round};
use sim::catalogue::Model;
use sim_wasm::Sim;
use std::hash::{DefaultHasher, Hasher};
use std::sync::{Arc, Mutex};

const AIR_CAP: f64 = 0.45;
const NOISE_CAP: f64 = 0.35;
/// The picture is this many pixels wide and high.
const SIZE: usize = 384;
/// The picture covers this much more than the longer side of the view, so
/// that a small pan needs no new one.
const PADDING: f64 = 1.25;

#[derive(Clone, Copy, PartialEq, uniffi::Enum)]
pub enum FieldMode {
    /// The air layer.
    Air,
    /// The noise layer.
    Noise,
    /// For placing a building while neither layer is open.
    Both,
}

/// A building being placed or moved, with the middle of its plot.
#[derive(Clone, uniffi::Record)]
pub struct FieldProposal {
    pub x: f32,
    pub y: f32,
    pub model: u32,
    /// Where the building stands now, when it is being moved. Its own
    /// effect there is left out.
    pub from: Option<FieldPlace>,
}

#[derive(Clone, Copy, PartialEq, uniffi::Record)]
pub struct FieldPlace {
    pub x: f32,
    pub y: f32,
}

/// The square of ground that a picture covers: the corner with the lowest
/// x and y, and the length of each side, in map metres.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct FieldGround {
    pub left: f32,
    pub top: f32,
    pub side: f32,
}

#[derive(uniffi::Record)]
pub struct FieldPicture {
    pub ground: FieldGround,
    /// Pixels along each side.
    pub pixels: u32,
    /// Red, green, blue and alpha bytes, row by row from the top. The
    /// colours are already multiplied by alpha.
    pub rgba: Vec<u8>,
    /// What the key says about the colours, or that there is nothing to
    /// show. Empty for `Both`.
    pub hint: String,
    /// As `environment_revision` gave it when this was painted.
    pub revision: u64,
}

/// What a building at full work gives off. Strengths run from 0 to 1 and
/// radii are in metres. A radius of 0 means none.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct BuildingPotential {
    pub air: f32,
    pub air_radius: f32,
    pub noise: f32,
    pub noise_radius: f32,
}

pub(crate) fn potential(model: usize) -> Option<BuildingPotential> {
    let spec = Model::ALL.get(model)?.spec();
    Some(BuildingPotential {
        air: spec.air_pollution.0,
        air_radius: spec.air_pollution.1,
        noise: spec.noise_pollution.0,
        noise_radius: spec.noise_pollution.1,
    })
}

impl BuildingPotential {
    /// Only what this layer shows.
    fn shown_in(self, mode: FieldMode) -> Self {
        Self {
            air: if mode == FieldMode::Noise {
                0.
            } else {
                self.air
            },
            noise: if mode == FieldMode::Air {
                0.
            } else {
                self.noise
            },
            ..self
        }
    }
}

/// Sources as `Sim::environment_sources` and `Sim::environment_roads` give
/// them at one step of the town.
struct Reading {
    edit: u32,
    tick: u64,
    sources: Vec<f32>,
    /// Read only for noise.
    roads: Option<Vec<f32>>,
}

impl Reading {
    fn revision(&self, mode: FieldMode) -> u64 {
        let mut hasher = DefaultHasher::new();
        for v in self.sources.iter().chain(self.roads(mode)) {
            hasher.write_u32(v.to_bits());
        }
        hasher.finish()
    }

    fn roads(&self, mode: FieldMode) -> &[f32] {
        match &self.roads {
            Some(roads) if mode != FieldMode::Air => roads,
            _ => &[],
        }
    }

    fn hint(&self, mode: FieldMode) -> &'static str {
        let any = |at: usize| self.sources.as_chunks::<6>().0.iter().any(|s| s[at] > 0.);
        match mode {
            FieldMode::Air if any(2) => "Amber to red · air pollution up to 45%",
            FieldMode::Air => "No air pollution sources in town yet.",
            FieldMode::Noise if any(4) || !self.roads(mode).is_empty() => {
                "Purple · estimated noise up to 35%"
            }
            FieldMode::Noise => "No noisy buildings or traffic in town yet.",
            FieldMode::Both => "",
        }
    }
}

/// Which ground a picture covers, and the length of a pixel in metres.
#[derive(Clone, Copy, PartialEq)]
struct Frame {
    left: f64,
    top: f64,
    step: f64,
}

impl Frame {
    /// A place on the map in pixels, from the middle of the first one.
    fn place(&self, x: f32, y: f32) -> (f64, f64) {
        (
            (f64::from(x) - self.left) / self.step - 0.5,
            (f64::from(y) - self.top) / self.step - 0.5,
        )
    }
}

#[derive(PartialEq)]
struct Key {
    frame: Frame,
    mode: FieldMode,
    from: Option<FieldPlace>,
    revision: u64,
}

/// The town without the proposal. A drag repaints only the proposal.
struct Backdrop {
    key: Key,
    air: Vec<f32>,
    noise: Vec<f32>,
}

#[derive(Default)]
pub(crate) struct Environment {
    reading: Option<Arc<Reading>>,
    backdrop: Arc<Mutex<Option<Backdrop>>>,
}

impl Environment {
    fn read(&mut self, sim: &Sim, mode: FieldMode) -> Option<Arc<Reading>> {
        // The old rules have no field. Do not read a town that has none.
        if !sim.generated_play() {
            *self = Self::default();
            return None;
        }
        let (edit, tick) = (sim.edit_revision(), sim.tick());
        let known = self.reading.as_ref().filter(|r| {
            r.edit == edit && r.tick == tick && (mode == FieldMode::Air || r.roads.is_some())
        });
        if let Some(reading) = known {
            return Some(reading.clone());
        }
        let reading = Arc::new(Reading {
            edit,
            tick,
            sources: sim.environment_sources(),
            roads: (mode != FieldMode::Air).then(|| sim.environment_roads()),
        });
        self.reading = Some(reading.clone());
        Some(reading)
    }
}

/// How a source fades and joins what is there already.
struct Spread {
    strength: f64,
    /// In pixels.
    radius: f64,
    cap: f64,
}

/// Add a source at a point, or along the line that starts there and runs
/// `dx`, `dy`. All in pixels, measured from the middle of the first one.
fn spread(
    values: &mut [f32],
    size: usize,
    (x, y): (f64, f64),
    of: &Spread,
    line: Option<(f64, f64)>,
) {
    let Spread {
        strength,
        radius,
        cap,
    } = *of;
    if strength <= 0. || radius <= 0. {
        return;
    }
    let (dx, dy) = line.unwrap_or_default();
    let length2 = dx * dx + dy * dy;
    let last = size as f64 - 1.;
    let left = (x + dx.min(0.) - radius).ceil().max(0.);
    let right = (x + dx.max(0.) + radius).floor().min(last);
    let top = (y + dy.min(0.) - radius).ceil().max(0.);
    let bottom = (y + dy.max(0.) + radius).floor().min(last);
    if right < left || bottom < top {
        return;
    }
    for row in top as usize..=bottom as usize {
        let v = row as f64 - y;
        for col in left as usize..=right as usize {
            let u = col as f64 - x;
            let t = if length2 > 0. {
                ((u * dx + v * dy) / length2).clamp(0., 1.)
            } else {
                0.
            };
            let (du, dv) = (u - t * dx, v - t * dy);
            let d2 = du * du + dv * dv;
            if d2 >= radius * radius {
                continue;
            }
            let fade = ((d2.sqrt() / radius - 0.25) / 0.75).max(0.);
            let value = strength * (1. - fade * fade * (3. - 2. * fade));
            let here = &mut values[row * size + col];
            let before = f64::from(*here);
            // Use the nearest part of a street, even where a bend has many
            // vertices. Buildings add up.
            let value = if line.is_some() {
                before.max(value)
            } else {
                before + value
            };
            *here = value.min(cap) as f32;
        }
    }
}

fn point(
    (air, noise): (&mut [f32], &mut [f32]),
    size: usize,
    at: (f64, f64),
    step: f64,
    p: &BuildingPotential,
) {
    for (values, strength, radius, cap) in [
        (air, p.air, p.air_radius, AIR_CAP),
        (noise, p.noise, p.noise_radius, NOISE_CAP),
    ] {
        let of = Spread {
            strength: strength.into(),
            radius: f64::from(radius) / step,
            cap,
        };
        spread(values, size, at, &of, None);
    }
}

fn field(
    size: usize,
    frame: Frame,
    sources: &[f32],
    roads: &[f32],
    mode: FieldMode,
    from: Option<FieldPlace>,
) -> (Vec<f32>, Vec<f32>) {
    let mut air = vec![0.; size * size];
    let mut noise = air.clone();
    let mut rest = roads;
    while let [strength, radius, count, ..] = *rest {
        let (line, next) = rest[3..].split_at(2 * count as usize);
        rest = next;
        let of = Spread {
            strength: strength.into(),
            radius: f64::from(radius) / frame.step,
            cap: NOISE_CAP,
        };
        for pair in line.as_chunks::<2>().0.windows(2) {
            let ([x, y], [u, v]) = (pair[0], pair[1]);
            let run = (
                (f64::from(u) - f64::from(x)) / frame.step,
                (f64::from(v) - f64::from(y)) / frame.step,
            );
            spread(&mut noise, size, frame.place(x, y), &of, Some(run));
        }
    }
    for &[x, y, strength, radius, loud, reach] in sources.as_chunks::<6>().0 {
        if from == Some(FieldPlace { x, y }) {
            continue;
        }
        let source = BuildingPotential {
            air: strength,
            air_radius: radius,
            noise: loud,
            noise_radius: reach,
        }
        .shown_in(mode);
        point(
            (&mut air, &mut noise),
            size,
            frame.place(x, y),
            frame.step,
            &source,
        );
    }
    (air, noise)
}

/// The colour of a pixel before its alpha is multiplied in.
fn colour(air: f32, noise: f32) -> [u8; 4] {
    let (air, noise) = (f64::from(air), f64::from(noise));
    let total = air + noise;
    if total == 0. {
        return [0; 4];
    }
    // Bring out weak sources on grass. Keep the edge clear and keep the
    // darkest colours for strong sources and those that overlap.
    let warm = air / total;
    let cool = 1. - warm;
    let level = (air / AIR_CAP + noise / NOISE_CAP).min(1.);
    let shade = level.sqrt();
    // A canvas rounds a half to the even number.
    [
        warm * 255. + cool * (177. - 103. * shade),
        warm * (197. - 167. * shade) + cool * (100. - 87. * shade),
        warm * 20. + cool * (255. - 50. * shade),
        200. * (level / (0.14 + 0.86 * level)).sqrt(),
    ]
    .map(|v| v.round_ties_even().clamp(0., 255.) as u8)
}

fn paint(air: &[f32], noise: &[f32]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(4 * air.len());
    for (&air, &noise) in air.iter().zip(noise) {
        let [r, g, b, a] = colour(air, noise);
        let over = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        rgba.extend([over(r), over(g), over(b), a]);
    }
    rgba
}

fn frame(left: f32, top: f32, right: f32, bottom: f32) -> Option<Frame> {
    let [left, top, right, bottom] = [left, top, right, bottom].map(f64::from);
    let span = (right - left).max(bottom - top);
    let ok =
        [left, top, right, bottom].iter().all(|v| v.abs() < 1e6) && right > left && bottom > top;
    ok.then(|| {
        let side = span * PADDING;
        Frame {
            left: (left + right - side) / 2.,
            top: (top + bottom - side) / 2.,
            step: side / SIZE as f64,
        }
    })
}

#[uniffi::export]
impl Game {
    /// The finished picture of the open layer over the visible ground, in
    /// map metres, with a building being placed or moved. Nothing where the
    /// town plays by the old rules. Call it only while the air or noise
    /// layer is open with no colour picked, or while a building is placed.
    ///
    /// Call it again when `field_covers` says no, when
    /// `environment_revision` changes, or when the proposal moves. Do not
    /// call it on the thread that draws.
    #[allow(clippy::too_many_arguments)]
    pub fn environment_field(
        &self,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        mode: FieldMode,
        proposal: Option<FieldProposal>,
    ) -> Option<FieldPicture> {
        let frame = frame(left, top, right, bottom)?;
        // Let the town go on while the picture is made.
        let (reading, backdrop) = {
            let mut state = self.0.lock().unwrap();
            let state = &mut *state;
            let reading = state.environment.read(&state.sim, mode)?;
            (reading, state.environment.backdrop.clone())
        };
        let key = Key {
            frame,
            mode,
            from: proposal.as_ref().and_then(|p| p.from),
            revision: reading.revision(mode),
        };
        let revision = key.revision;
        let mut backdrop = backdrop.lock().unwrap();
        if backdrop.as_ref().is_none_or(|g| g.key != key) {
            let roads = reading.roads(mode);
            let (air, noise) = field(SIZE, frame, &reading.sources, roads, mode, key.from);
            *backdrop = Some(Backdrop { key, air, noise });
        }
        let town = backdrop.as_ref()?;
        let rgba = match proposal
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .and_then(|p| Some((potential(p.model as usize)?, p)))
        {
            Some((spec, p)) => {
                let (mut air, mut noise) = (town.air.clone(), town.noise.clone());
                let at = frame.place(p.x, p.y);
                point(
                    (&mut air, &mut noise),
                    SIZE,
                    at,
                    frame.step,
                    &spec.shown_in(mode),
                );
                paint(&air, &noise)
            }
            None => paint(&town.air, &town.noise),
        };
        Some(FieldPicture {
            ground: FieldGround {
                left: frame.left as f32,
                top: frame.top as f32,
                side: (frame.step * SIZE as f64) as f32,
            },
            pixels: SIZE as u32,
            rgba,
            hint: reading.hint(mode).into(),
            revision,
        })
    }

    /// Changes when the sources of a layer do. Ask about once a second while
    /// the layer is open. 0 where the town plays by the old rules.
    pub fn environment_revision(&self, mode: FieldMode) -> u64 {
        let mut state = self.0.lock().unwrap();
        let state = &mut *state;
        state
            .environment
            .read(&state.sim, mode)
            .map_or(0, |reading| reading.revision(mode))
    }

    /// What the building with its middle at a point gives off now, such as
    /// `Emissions now · Air 38% · 160 m / Noise 25% · 90 m`. Nothing for a
    /// building that gives off nothing, and under the old rules.
    pub fn emissions_now(&self, x: f32, y: f32) -> Option<String> {
        let mut state = self.0.lock().unwrap();
        let state = &mut *state;
        let reading = state.environment.read(&state.sim, FieldMode::Air)?;
        emissions(&reading.sources, x, y)
    }
}

pub(crate) fn emissions(sources: &[f32], x: f32, y: f32) -> Option<String> {
    let &[_, _, air, reach, noise, radius] = sources
        .as_chunks::<6>()
        .0
        .iter()
        .find(|s| s[0] == x && s[1] == y)?;
    let parts: Vec<_> = [("Air", air, reach), ("Noise", noise, radius)]
        .into_iter()
        .filter(|(_, _, radius)| *radius > 0.)
        .map(|(name, strength, radius)| {
            let share = round(f64::from(strength) * 100.);
            format!("{name} {share}% · {} m", round(radius.into()))
        })
        .collect();
    (!parts.is_empty()).then(|| format!("Emissions now · {}", parts.join(" / ")))
}

/// Whether a picture still serves a view of the map. It does until the view
/// leaves it, or until the player zooms in so far that it looks coarse.
#[uniffi::export]
pub fn field_covers(ground: FieldGround, left: f32, top: f32, right: f32, bottom: f32) -> bool {
    let span = (right - left).max(bottom - top);
    left >= ground.left
        && top >= ground.top
        && right <= ground.left + ground.side
        && bottom <= ground.top + ground.side
        && span >= ground.side * 0.6
}

/// What a model gives off at full work, for its card and for placing it.
#[uniffi::export]
pub fn building_potential(model: u32) -> Option<BuildingPotential> {
    potential(model as usize)
}

#[cfg(test)]
mod tests;
