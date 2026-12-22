//! The colours of `app/src/theme.ts`, read from that file while compiling,
//! so that the phones cannot keep an old one.

use sim::catalogue::kmh;

const THEME: &[u8] = include_bytes!("../../app/src/theme.ts");

pub const INK: u32 = colour("INK", 0);
pub const ROADSIDE_EARTH: u32 = colour("ROADSIDE_EARTH", 0);
pub const ROADSIDE_GRASS: u32 = colour("ROADSIDE_GRASS", 0);
pub const SAND: u32 = colour("SAND", 0);
pub const SHALLOWS: u32 = colour("SHALLOWS", 0);
pub const WATER_EDGE: u32 = colour("WATER_EDGE", 0);
pub const BRIDGE: u32 = colour("BRIDGE", 0);
pub const REFUSED: u32 = colour("REFUSED", 0);
pub const BUILDABLE: u32 = colour("BUILDABLE", 0);
pub const NOISY: u32 = colour("NOISY", 0);
pub const BUS_SIGN: u32 = colour("BUS_SIGN", 0);
pub const PILLAR: u32 = colour("PILLAR", 0);
/// The colour that a raised road takes on at each level.
pub const LEVELS: [u32; 3] = [
    colour("STREET", 0),
    colour("LEVELS", 0),
    colour("LEVELS", 1),
];
/// How much of it. The scenery test compares this with the web.
pub const LEVEL_TINT: f64 = 0.38;
/// How dark a shadow is.
pub const SHADE: f64 = 0.16;
/// The three longest delays at a junction, the shortest of them first.
pub const LONG_DELAYS: [u32; 3] = [
    colour("DELAYS", 3),
    colour("DELAYS", 4),
    colour("DELAYS", 5),
];
/// A mountain from its foot to its top.
pub const ROCK: [u32; 4] = [
    colour("ROCK", 0),
    colour("ROCK", 1),
    colour("ROCK", 2),
    colour("ROCK", 3),
];

const fn starts_with(at: usize, word: &[u8]) -> bool {
    let mut i = 0;
    while i < word.len() {
        if at + i >= THEME.len() || THEME[at + i] != word[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// The place just after the next `word` from `at`.
const fn after(mut at: usize, word: &[u8]) -> usize {
    while at < THEME.len() {
        if starts_with(at, word) {
            return at + word.len();
        }
        at += 1;
    }
    panic!("app/src/theme.ts no longer has this colour")
}

/// The colour `skip` places after the first one given to `name`.
const fn colour(name: &str, skip: usize) -> u32 {
    let mut at = 0;
    loop {
        at = after(at, b"const ");
        if starts_with(at, name.as_bytes()) && THEME[at + name.len()] == b' ' {
            break;
        }
    }
    let mut left = skip;
    loop {
        at = after(at, b"0x");
        if left == 0 {
            break;
        }
        left -= 1;
    }
    let mut value = 0;
    let mut i = 0;
    while i < 6 {
        let digit = (THEME[at + i] as char).to_digit(16);
        value = value * 16 + digit.expect("a colour has six digits");
        i += 1;
    }
    value
}

/// The surface of a road with this speed limit in m/s, as 0xRRGGBB. On the
/// phones it is the `colour` of one of the `surfaces` in `art.json`.
#[uniffi::export]
pub fn road_colour(speed: f32) -> u32 {
    match kmh(speed) {
        120 => const { colour("MOTORWAY", 0) },
        90 => const { colour("COUNTRY", 0) },
        70 => const { colour("BOULEVARD", 0) },
        _ if speed >= 12. => const { colour("AVENUE", 0) },
        _ => LEVELS[0],
    }
}

/// One colour moved `share` of the way to another.
pub fn mix(from: u32, to: u32, share: f64) -> u32 {
    [16, 8, 0].into_iter().fold(0, |all, shift| {
        let part = |colour: u32| f64::from((colour >> shift) & 255);
        let mixed = part(from) + (part(to) - part(from)) * share;
        all | (mixed.round() as u32) << shift
    })
}

/// A colour from red, green and blue between 0 and 1, as shaders write it.
pub fn rgb(parts: [f64; 3]) -> u32 {
    parts
        .into_iter()
        .fold(0, |all, part| all << 8 | (part * 255.).round() as u32)
}
