//! How a road being planned will look and what the web says about it. Every
//! road preview carries the same record. Follows tools/preview.ts,
//! tools/layouts.ts and map/road-plans.ts.
use crate::{roads::preview_paths, words::count};
use sim::graph::LANE_WIDTH;
use sim_wasm::Sim;

/// Colours as 0xRRGGBB, from theme.ts and map/road-plans.ts.
const PLAN: u32 = 0x43d9ff;
const REFUSED: u32 = 0xff5a4d;
/// A sound part of an interchange that is refused elsewhere.
const CLEAR: u32 = 0x9fc8df;
const BUILDABLE: u32 = 0x39a0ff;
const NOISY: u32 = 0xa64df0;
const BUS_SIGN: u32 = 0x2459a7;
const BUS_CLEARED: u32 = 0x2f4e7c;

/// Metres between the marks of the ruler, and marks to each long one.
const RULER: f64 = 10.;
const RULER_LONG: u32 = 5;

/// One road as it will look when it is built.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlannedRoad {
    /// The centre line, as x and y in metres.
    pub points: Vec<f32>,
    /// Levels above the ground, one for each point.
    pub heights: Vec<f32>,
    /// Kerb to kerb, m.
    pub width: f32,
    /// The limit in m/s. It picks the colour of the surface.
    pub speed: f32,
    /// How far to the right of `points` the surface lies, m.
    pub shift: f32,
    /// Lanes against the direction of `points`.
    pub backward: u32,
    /// The left lane is an unused shoulder.
    pub shoulder: bool,
    /// Draw a sidewalk on both sides.
    pub sidewalk: bool,
    /// Only one lane: it has no centre line, shoulder or sidewalk.
    pub strip: bool,
    /// The edge, 0xRRGGBB: a plan, a refused road, or a sound road in a
    /// plan that is refused elsewhere.
    pub outline: u32,
}

/// Where a slip road leaves or joins: a bar across the lane, and the lane
/// itself when one is added.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlannedSlip {
    /// The bar starts here and runs one lane width along `out_x`, `out_y`.
    pub x: f32,
    pub y: f32,
    pub out_x: f32,
    pub out_y: f32,
    /// The middle of the added lane. Empty when only the bar shows.
    pub points: Vec<f32>,
    /// Levels above the ground.
    pub height: f32,
    /// The limit of the road beside it, m/s, for the colour of the surface.
    pub speed: f32,
    pub outline: u32,
}

/// A way through the junction that the plan makes.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlannedTurn {
    pub points: Vec<f32>,
    /// It leads to or from the new road. Draw it in `colour`.
    pub added: bool,
    pub colour: u32,
}

/// A lane that the plan sets apart for buses, or gives back.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PlannedBusLane {
    /// In travel order.
    pub points: Vec<f32>,
    pub heights: Vec<f32>,
    pub colour: u32,
}

/// A bar as wide as the road, with a tick at each kerb.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct WidthBar {
    /// The bar starts here and runs `width` metres along `out_x`, `out_y`.
    pub x: f32,
    pub y: f32,
    pub out_x: f32,
    pub out_y: f32,
    pub width: f32,
    /// Levels above the ground.
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum BuildingEffect {
    /// A paste puts it up.
    Pasted,
    /// It makes room for the road.
    MovedBack,
    Removed,
    MadeNoisy,
}

/// A building that the plan touches, where it will stand.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AffectedBuilding {
    pub x: f32,
    pub y: f32,
    /// Radians clockwise from the x axis.
    pub facing: f32,
    pub width: f32,
    pub depth: f32,
    pub effect: BuildingEffect,
    pub colour: u32,
}

/// The finished work. Lengths are metres and heights are levels: multiply
/// by the level height to get metres. Heights are here with orbit off too.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FinishedPlan {
    pub roads: Vec<PlannedRoad>,
    /// How wide the slabs of a sidewalk are, m.
    pub sidewalk_width: f32,
    /// Stretches over water: a count of points, a width, then x and y.
    pub bridges: Vec<f32>,
    pub slips: Vec<PlannedSlip>,
    pub turns: Vec<PlannedTurn>,
    pub bus_lanes: Vec<PlannedBusLane>,
    /// For each tick along a street: x, y on its edge, the direction out
    /// from the road, a height, then 1 for a long tick. Each is 10 m from
    /// the last, starting where the player started.
    pub ruler: Vec<f32>,
    /// x, y, a kind and a height for each. The kinds are: 0 an open end, 1
    /// an end on a junction, 2 an end on a road, 3 a crossing, 4 a problem
    /// and 5 a pass over or under, which needs no mark. An end with a bar,
    /// here or in `slips`, has no mark.
    pub marks: Vec<f32>,
    /// Where the end of a street moves over open ground. Draw it in the
    /// outline colour of the road.
    pub width_bar: Option<WidthBar>,
    pub buildings: Vec<AffectedBuilding>,
    /// `Overpass`, `Underpass`, both, or empty.
    pub pass: String,
    /// The labels beside the plan as the web shows them, price included.
    pub chips: Vec<String>,
    /// The highest level it reaches, for the colour of the first label.
    pub level: u32,
}

/// What the web says about a plan beside its picture.
pub(crate) enum Said {
    /// One street from a start to the pointer.
    Street { flipped: bool, bending: bool },
    /// Several roads at once.
    Roads,
    /// Several roads that show slip roads at their ends too.
    RoadsWithSlips,
    /// An added lane, as `Sim::add_lane_preview` lays it out. Before the
    /// player picks where it starts it is only a bar.
    Lane {
        bus: bool,
        data: Vec<f32>,
        started: bool,
    },
    /// Bus paint, put down or taken away.
    Paint { reserve: Option<bool> },
    /// A paste, and its label before the price.
    Paste(String),
    /// Labels worked out by the caller, before the price.
    Exact(Vec<String>),
}

fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn is_length(chip: &str) -> bool {
    let chip = chip.strip_suffix(" of road").unwrap_or(chip);
    chip.strip_suffix(" m")
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Put the price after the length, and what it adds to each day after that.
pub(crate) fn priced(sim: &mut Sim, mut chips: Vec<String>, cost: i32) -> Vec<String> {
    if cost == 0 {
        return chips;
    }
    let sign = if cost > 0 { "" } else { "+" };
    let mut price = vec![format!("{sign}${}", thousands(cost.unsigned_abs()))];
    let daily = sim.upkeep_change(cost);
    if daily != 0 {
        let sign = if daily > 0 { "+" } else { "−" };
        price.push(format!(
            "{sign}${}/day upkeep",
            thousands(daily.unsigned_abs())
        ));
    }
    let at = chips
        .iter()
        .position(|c| is_length(c))
        .map_or(chips.len(), |i| i + 1);
    chips.splice(at..at, price);
    chips
}

/// Add what to do about a refusal.
fn correction(note: String) -> String {
    let fix = [
        ("Too steep", "Extend the ramp or lower the height change"),
        ("Too tight", "Make a wider bend"),
        ("Too sharp", "Meet the road closer to 90°"),
        ("Too short", "Move the end farther away"),
    ];
    match fix.iter().find(|(start, _)| note.starts_with(start)) {
        Some((_, fix)) => format!("{note} · {fix}"),
        None => note,
    }
}

pub(crate) fn pieces(note: &str) -> Vec<String> {
    note.split(" · ")
        .filter(|piece| !piece.is_empty())
        .map(Into::into)
        .collect()
}

/// `2 buildings moved back`, `1 building made noisy`, from the buildings of
/// a preview.
pub(crate) fn moved_and_noisy(buildings: &[f32]) -> Vec<String> {
    let buildings = buildings.as_chunks::<6>().0;
    [(0., "moved back"), (2., "made noisy")]
        .into_iter()
        .filter_map(|(kind, label)| {
            let n = buildings.iter().filter(|b| b[5] == kind).count() as u32;
            (n > 0).then(|| format!("{} {label}", count(n, "building", "buildings")))
        })
        .collect()
}

fn level_name(level: f32) -> &'static str {
    match level as i32 {
        i32::MIN..=0 => "Ground",
        1 => "Level 1",
        _ => "Level 2",
    }
}

fn level_chips(from: f32, to: f32) -> Vec<String> {
    if from != to {
        let to = level_name(to).to_lowercase();
        vec![format!("{} → {to}", level_name(from))]
    } else if to > 0. {
        vec![level_name(to).into()]
    } else {
        Vec::new()
    }
}

/// Heights that rise evenly from one end of a line to the other.
fn span(points: &[f32], from: f32, to: f32) -> Vec<f32> {
    let points = points.as_chunks::<2>().0;
    let mut along = vec![0f64];
    for pair in points.windows(2) {
        let step = f64::from(pair[1][0] - pair[0][0]).hypot(f64::from(pair[1][1] - pair[0][1]));
        along.push(along[along.len() - 1] + step);
    }
    let length = along[along.len() - 1].max(f64::MIN_POSITIVE);
    along
        .iter()
        .take(points.len())
        .map(|d| from + (to - from) * (d / length) as f32)
        .collect()
}

/// Lines with a number of extra values after each count.
fn lines(mut data: &[f32], extra: usize) -> Vec<(&[f32], &[f32])> {
    let mut found = Vec::new();
    while let Some((&count, rest)) = data.split_first() {
        let Some((values, rest)) = rest.split_at_checked(extra) else {
            break;
        };
        let Some((points, rest)) = rest.split_at_checked(2 * count as usize) else {
            break;
        };
        found.push((values, points));
        data = rest;
    }
    found
}

fn ruler(line: &[f32], heights: &[f32], width: f32, flipped: bool) -> Vec<f32> {
    let mut points: Vec<_> = line
        .as_chunks::<2>()
        .0
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let height = heights.get(i).copied().unwrap_or_default();
            [p[0], p[1], height].map(f64::from)
        })
        .collect();
    if flipped {
        points.reverse();
    }
    let half = f64::from(width) / 2.;
    let mut ticks = Vec::new();
    let (mut next, mut done, mut count) = (RULER, 0., 1);
    for pair in points.windows(2) {
        let ([x, y, from], [u, v, to]) = (pair[0], pair[1]);
        let length = (u - x).hypot(v - y);
        if length == 0. {
            continue;
        }
        let (dx, dy) = ((u - x) / length, (v - y) / length);
        while next <= done + length {
            let along = next - done;
            let height = from + (to - from) * along / length;
            ticks.extend(
                [
                    x + dx * along - dy * half,
                    y + dy * along + dx * half,
                    -dy,
                    dx,
                    height,
                    f64::from(u8::from(count % RULER_LONG == 0)),
                ]
                .map(|v| v as f32),
            );
            next += RULER;
            count += 1;
        }
        done += length;
    }
    ticks
}

fn style(styles: &[f32], i: usize) -> [f32; 4] {
    styles
        .as_chunks::<4>()
        .0
        .get(i)
        .copied()
        .unwrap_or_default()
}

fn road(points: Vec<f32>, heights: Vec<f32>, width: f32, style: [f32; 4]) -> PlannedRoad {
    let [speed, shift, backward, shoulder] = style;
    PlannedRoad {
        points,
        heights,
        width,
        speed,
        shift,
        backward: backward as u32,
        shoulder: shoulder != 0.,
        sidewalk: false,
        strip: false,
        outline: PLAN,
    }
}

fn affected(sim: &Sim) -> Vec<AffectedBuilding> {
    sim.preview_buildings()
        .as_chunks::<6>()
        .0
        .iter()
        .map(|&[x, y, facing, width, depth, what]| {
            let (effect, colour) = match what as u32 {
                0 => (BuildingEffect::MovedBack, BUILDABLE),
                1 => (BuildingEffect::Removed, REFUSED),
                _ => (BuildingEffect::MadeNoisy, NOISY),
            };
            AffectedBuilding {
                x,
                y,
                facing,
                width,
                depth,
                effect,
                colour,
            }
        })
        .collect()
}

/// The slip roads, and which marks they stand on.
fn slips(
    sim: &Sim,
    marks: &[f32],
    heights: &[f32],
    outline: u32,
) -> (Vec<PlannedSlip>, Vec<usize>) {
    let data = sim.preview_slips();
    let speeds = sim.preview_slip_speeds();
    lines(&data, 3)
        .into_iter()
        .enumerate()
        .filter_map(|(i, (values, points))| {
            let end = values[0] as usize;
            let mark = marks.as_chunks::<3>().0.get(end)?;
            let height = if end == 0 {
                heights.first()
            } else {
                heights.last()
            };
            let slip = PlannedSlip {
                x: mark[0],
                y: mark[1],
                out_x: values[1],
                out_y: values[2],
                points: if points.len() < 4 {
                    Vec::new()
                } else {
                    points.to_vec()
                },
                height: height.copied().unwrap_or_default(),
                speed: speeds.get(i).copied().unwrap_or_default(),
                outline,
            };
            Some((slip, end))
        })
        .unzip()
}

fn bus_lanes(sim: &Sim, colour: u32) -> Vec<PlannedBusLane> {
    let data = sim.preview_bus_lanes();
    let mut rest = data.as_slice();
    let mut found = Vec::new();
    while let Some((&count, tail)) = rest.split_first() {
        let Some((points, tail)) = tail.split_at_checked(3 * count as usize) else {
            break;
        };
        let points = points.as_chunks::<3>().0;
        found.push(PlannedBusLane {
            points: points.iter().flat_map(|p| [p[0], p[1]]).collect(),
            heights: points.iter().map(|p| p[2]).collect(),
            colour,
        });
        rest = tail;
    }
    found
}

/// The bar across a road whose end moves over open ground.
fn width_bar(line: &[f32], width: f32, height: f32, first: bool) -> Option<WidthBar> {
    let points = line.as_chunks::<2>().0;
    let ([x, y], [u, v]) = match points {
        [end, next, ..] if first => (*end, *next),
        [.., next, end] if !first => (*end, *next),
        _ => return None,
    };
    let length = (u - x).hypot(v - y);
    (length > 0.).then(|| {
        let (out_x, out_y) = ((y - v) / length, (u - x) / length);
        WidthBar {
            x: x - out_x * width / 2.,
            y: y - out_y * width / 2.,
            out_x,
            out_y,
            width,
            height,
        }
    })
}

/// Give each mark its height. Only the two ends of a street leave the
/// ground. An end in `barred` has a bar in place of its mark.
fn marks(marks: &[f32], ends: [f32; 2], barred: &[usize]) -> Vec<f32> {
    marks
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, _)| !barred.contains(i))
        .flat_map(|(i, &[x, y, kind])| [x, y, kind, ends.get(i).copied().unwrap_or_default()])
        .collect()
}

impl FinishedPlan {
    /// Read the plan last previewed, before anything clears it. Nothing when
    /// it has nothing to draw. `blocked` is what the phones say when the plan
    /// would remove a building. The web names a tool that they do not have.
    pub(crate) fn read(sim: &mut Sim, said: Said, blocked: Option<&str>) -> Option<Self> {
        let allowed = sim.preview_buildable();
        let note = match blocked {
            Some(why) => why.into(),
            None => sim.preview_note(),
        };
        // Lifting the finger reshapes a road. There is nothing to click.
        let note = if note == "Click to reshape" {
            String::new()
        } else {
            note
        };
        let cost = sim.preview_cost();
        let many = sim.preview_lines();
        let heights = sim.preview_heights();
        let shown = sim.preview_marks();
        let styles = sim.preview_road_styles();
        let outline = if allowed { PLAN } else { REFUSED };
        let street = many.is_empty();
        let mut plan = Self {
            sidewalk_width: sim_wasm::pavement(),
            bridges: sim.preview_bridges(),
            buildings: affected(sim),
            pass: sim.preview_pass_label(),
            ..Self::default()
        };
        if matches!(said, Said::Paste(_)) {
            for building in &mut plan.buildings {
                building.effect = BuildingEffect::Pasted;
                building.colour = if allowed { BUILDABLE } else { REFUSED };
            }
        }
        plan.bus_lanes = bus_lanes(
            sim,
            match said {
                _ if !allowed => REFUSED,
                Said::Paint {
                    reserve: Some(true),
                } => BUILDABLE,
                Said::Paint {
                    reserve: Some(false),
                } => BUS_CLEARED,
                _ => BUS_SIGN,
            },
        );
        let ends = [
            heights.first().copied().unwrap_or_default(),
            heights.last().copied().unwrap_or_default(),
        ];
        let walked =
            |sim: &Sim, road: &PlannedRoad| !road.strip && sim.road_tool_sidewalk(road.speed);
        if street && matches!(said, Said::Street { .. }) {
            let Said::Street { flipped, .. } = said else {
                unreachable!()
            };
            let path = sim.preview_slip_path();
            let strip = !path.is_empty();
            let line = if strip { path } else { sim.preview_line() };
            let count = line.len() / 2;
            let width = if strip {
                LANE_WIDTH
            } else {
                sim.road_tool_width()
            };
            if count > 0 {
                let levels = (0..count)
                    .map(|i| heights.get(i).copied().unwrap_or_default())
                    .collect();
                let mut road = road(line.clone(), levels, width, style(&styles, 0));
                road.strip = strip;
                road.sidewalk = walked(sim, &road);
                road.outline = outline;
                plan.roads.push(road);
                plan.ruler = ruler(&line, &heights, width, flipped);
                let end = usize::from(!flipped);
                if shown.get(3 * end + 2) == Some(&0.) {
                    plan.width_bar = width_bar(&line, width, ends[end], flipped);
                }
            }
            if !strip {
                plan.turns = lines(&sim.preview_links(), 1)
                    .into_iter()
                    .map(|(values, points)| PlannedTurn {
                        points: points.to_vec(),
                        added: values[0] == 1.,
                        colour: if values[0] == 1. { outline } else { 0xffffff },
                    })
                    .collect();
            }
            let mut barred;
            (plan.slips, barred) = slips(sim, &shown, &heights, outline);
            if plan.width_bar.is_some() {
                barred.push(usize::from(!flipped));
            }
            plan.marks = marks(&shown, ends, &barred);
        } else {
            let kinds = sim.preview_line_kinds();
            let sidewalks = sim.preview_sidewalks();
            let blocked: Vec<_> = sim
                .interchange_conflicts()
                .as_chunks::<3>()
                .0
                .iter()
                .map(|hit| hit[2] as usize)
                .collect();
            for (i, points) in preview_paths(&many)?.into_iter().enumerate() {
                let [from, to] = heights
                    .as_chunks::<2>()
                    .0
                    .get(i)
                    .copied()
                    .unwrap_or_default();
                let width = kinds.get(2 * i).copied().unwrap_or(sim.road_tool_width());
                let levels = span(&points, from, to);
                let mut road = road(points, levels, width, style(&styles, i));
                road.strip = width == LANE_WIDTH;
                road.sidewalk = match sidewalks.get(i) {
                    Some(&walk) => walk != 0,
                    None => walked(sim, &road),
                };
                road.outline = match blocked.is_empty() {
                    true => outline,
                    false if blocked.contains(&i) => REFUSED,
                    false if allowed => PLAN,
                    false => CLEAR,
                };
                plan.roads.push(road);
            }
            let mut barred = Vec::new();
            if matches!(said, Said::RoadsWithSlips) {
                (plan.slips, barred) = slips(sim, &shown, &[], outline);
            }
            plan.marks = marks(&shown, [0.; 2], &barred);
        }
        if let Said::Lane { bus, data, started } = &said
            && let [_, _, x, y, out_x, out_y, _, strip @ ..] = data.as_slice()
        {
            let edge = if *started { outline } else { PLAN };
            let speed = style(&styles, 0)[0];
            let levels = heights.get(1..).unwrap_or_default().to_vec();
            if *bus && strip.len() >= 4 {
                plan.bus_lanes.push(PlannedBusLane {
                    points: strip.to_vec(),
                    heights: levels,
                    colour: if allowed { BUS_SIGN } else { REFUSED },
                });
            } else {
                if strip.len() >= 4 {
                    let mut lane = road(strip.to_vec(), levels, LANE_WIDTH, [speed, 0., 0., 0.]);
                    lane.strip = true;
                    lane.outline = edge;
                    plan.roads.push(lane);
                }
                plan.slips.push(PlannedSlip {
                    x: *x,
                    y: *y,
                    out_x: *out_x,
                    out_y: *out_y,
                    points: Vec::new(),
                    height: ends[0],
                    speed,
                    outline: edge,
                });
            }
        }
        plan.level = heights.iter().copied().fold(0., f32::max).round() as u32;
        plan.chips = match said {
            Said::Street { flipped, bending } if street => {
                let [mut from, mut to] = ends;
                if flipped {
                    (from, to) = (to, from);
                }
                let mut chips = level_chips(from, to);
                plan.level = from.max(to).round() as u32;
                if allowed {
                    if bending {
                        chips.push("Bend".into());
                    }
                    if !plan.pass.is_empty() {
                        chips.extend(pieces(&plan.pass));
                    }
                    let kinds: Vec<_> = shown.as_chunks::<3>().0.iter().map(|m| m[2]).collect();
                    let far = kinds.get(usize::from(!flipped));
                    if kinds.contains(&3.) || kinds.contains(&2.) {
                        chips.push("Junction".into());
                    } else if far == Some(&1.) {
                        chips.push("Connected".into());
                    } else if let Some(gap) = sim.parallel_gap() {
                        chips.push(format!("Parallel · {gap} m apart"));
                    } else if !sim.preview_guides().is_empty() || !sim.preview_guide().is_empty() {
                        chips.push("Aligned".into());
                    }
                    chips.extend(pieces(&note));
                    priced(sim, chips, cost)
                } else {
                    chips.push(correction(note));
                    chips
                }
            }
            Said::Street { .. } | Said::Roads | Said::RoadsWithSlips => {
                let end = |i: usize| heights.get(i).copied().unwrap_or_default();
                let mut chips = level_chips(end(0), end(1));
                if allowed {
                    if !plan.pass.is_empty() {
                        chips.extend(pieces(&plan.pass));
                    }
                    chips.extend(pieces(&note));
                    priced(sim, chips, cost)
                } else {
                    chips.push(correction(note));
                    chips
                }
            }
            Said::Lane {
                bus,
                started: false,
                ..
            } => vec![if bus {
                "Choose where the bus lane starts".into()
            } else {
                "Choose where the lane starts".into()
            }],
            Said::Lane { bus, .. } => {
                let note = match note.is_empty() {
                    true if bus => "Add bus lane".into(),
                    true => "Add lane".into(),
                    false => note,
                };
                if allowed {
                    let mut chips = priced(sim, pieces(&note), cost);
                    // The note of a bus lane names them already.
                    if !bus {
                        chips.extend(moved_and_noisy(&sim.preview_buildings()));
                    }
                    chips
                } else {
                    vec![note]
                }
            }
            Said::Paint { .. } => {
                let mut chips = pieces(&note);
                if allowed {
                    chips = priced(sim, chips, cost);
                    if cost == 0 {
                        chips.push("Free".into());
                    }
                }
                chips
            }
            Said::Paste(label) if allowed => priced(sim, vec![label], cost),
            Said::Paste(label) => vec![label],
            Said::Exact(chips) => {
                if allowed {
                    priced(sim, chips, cost)
                } else {
                    chips
                }
            }
        };
        let empty = plan.roads.is_empty()
            && plan.bus_lanes.is_empty()
            && plan.slips.is_empty()
            && plan.buildings.is_empty();
        (!empty).then_some(plan)
    }

    /// The bar at a slip road before the street starts, and what the start
    /// would join.
    pub(crate) fn aim(sim: &Sim) -> Option<Self> {
        let shown = sim.preview_marks();
        let kind = *shown.get(2)?;
        let level = sim.preview_start_level() as f32;
        let wet = kind == 0. && sim.ground_at(shown[0], shown[1]) != 0;
        let mut chips = Vec::new();
        if wet {
            chips.push("Choose dry land".into());
        } else {
            if level > 0. {
                chips.push(level_name(level).into());
            }
            let note = sim.preview_note();
            let empty =
                || sim.generated_play() && sim.roads().is_empty() && sim.buildings().is_empty();
            chips.push(if kind == 0. && !sim.preview_guides().is_empty() {
                "Aligned · No connection".into()
            } else if !note.is_empty() {
                note
            } else {
                match kind as u32 {
                    1 => "Snaps to junction",
                    2 => "Snaps to road",
                    _ if empty() => "Start a road here",
                    _ => "No connection",
                }
                .into()
            });
        }
        let (slips, barred) = slips(sim, &shown, &[level], if wet { REFUSED } else { PLAN });
        Some(Self {
            slips,
            marks: marks(&shown, [level; 2], &barred),
            sidewalk_width: sim_wasm::pavement(),
            level: level as u32,
            chips,
            ..Self::default()
        })
    }

    /// The ring of a roundabout, which the editor plans apart from the roads.
    pub(crate) fn ring(plan: &sim::roundabout::Plan, chips: Vec<String>, allowed: bool) -> Self {
        let small = plan.size != sim::roundabout::Size::ALL[2];
        let (x, y, radius) = (plan.centre.x, plan.centre.y, plan.radius);
        let width = plan.size.lanes().width();
        // Traffic goes round against the clock on a map where y grows down.
        let points: Vec<_> = (0..=96)
            .flat_map(|i| {
                let angle = -f64::from(i) * std::f64::consts::PI / 48.;
                [
                    (f64::from(x) + f64::from(radius) * angle.cos()) as f32,
                    (f64::from(y) + f64::from(radius) * angle.sin()) as f32,
                ]
            })
            .collect();
        let heights = vec![0.; points.len() / 2];
        let mut ring = road(
            points,
            heights,
            width,
            [30. / 3.6, 0., 0., f32::from(small)],
        );
        ring.outline = if allowed { PLAN } else { REFUSED };
        Self {
            roads: vec![ring],
            sidewalk_width: sim_wasm::pavement(),
            chips,
            ..Self::default()
        }
    }

    /// The roads round a junction with turn lanes.
    pub(crate) fn turn_lanes(
        sim: &Sim,
        trial: &sim_wasm::TurnLanesPreview,
        chips: Vec<String>,
    ) -> Option<Self> {
        let roads = preview_paths(&trial.roads)?
            .into_iter()
            .zip(&trial.widths)
            .enumerate()
            .map(|(i, (points, &width))| {
                let heights = vec![0.; points.len() / 2];
                let mut road = road(points, heights, width, style(&trial.styles, i));
                road.sidewalk = sim.road_tool_sidewalk(road.speed);
                road.outline = if trial.note.is_ok() { PLAN } else { REFUSED };
                road
            })
            .collect::<Vec<_>>();
        (!roads.is_empty()).then(|| Self {
            roads,
            sidewalk_width: sim_wasm::pavement(),
            chips,
            ..Self::default()
        })
    }
}

#[cfg(test)]
mod tests;
