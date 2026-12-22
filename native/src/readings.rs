//! Short readings of the map: what stands under a finger that holds still,
//! what drivers made of a new road, and where they lose the most time.
//! Follows inspection/map-tip.ts, map/road-notes.ts and map/lost-time.ts.
use crate::{
    Game,
    words::{count, duration, round},
};
use serde_json::Value;
use sim_wasm::Sim;

#[derive(Clone, Copy, PartialEq, uniffi::Enum)]
pub enum ReadingLayer {
    None,
    Demand,
    Traffic,
    Congestion,
    Usage,
    Logistics,
    Access,
    Noise,
    Air,
    Mood,
}

impl ReadingLayer {
    fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Demand => "demand",
            Self::Traffic => "traffic",
            Self::Congestion => "congestion",
            Self::Usage => "usage",
            Self::Logistics => "logistics",
            Self::Access => "access",
            Self::Noise => "noise",
            Self::Air => "air",
            Self::Mood => "mood",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum ReadingKind {
    /// Draw `line` as a closed outline.
    Building,
    /// Draw `line` as a wide band down the road, `width` metres across.
    Road,
    /// Draw a circle `width` metres across round the one point of `line`.
    Junction,
    /// Draw `line` as a closed outline.
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum ReadingTone {
    Neutral,
    Good,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MapReading {
    pub kind: ReadingKind,
    pub title: String,
    pub detail: String,
    pub status: String,
    pub tone: ReadingTone,
    /// x and y pairs in map metres.
    pub line: Vec<f32>,
    /// Levels above the ground, one for each point. Empty on the ground.
    pub levels: Vec<f32>,
    pub width: f32,
}

fn floats(value: &Value) -> Vec<f32> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| Some(v.as_f64()? as f32))
        .collect()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}

fn parse(raw: &str) -> Option<MapReading> {
    let value: Value = serde_json::from_str(raw).ok()?;
    Some(MapReading {
        kind: match value["kind"].as_str()? {
            "building" => ReadingKind::Building,
            "junction" => ReadingKind::Junction,
            _ => ReadingKind::Road,
        },
        title: text(&value["title"]),
        detail: text(&value["detail"]),
        status: text(&value["status"]),
        tone: match value["tone"].as_str()? {
            "good" => ReadingTone::Good,
            "warn" => ReadingTone::Warn,
            "bad" => ReadingTone::Bad,
            _ => ReadingTone::Neutral,
        },
        line: floats(&value["line"]),
        levels: floats(&value["levels"]),
        width: value["width"].as_f64().unwrap_or_default() as f32,
    })
}

/// With the demand layer open a building says how its workers travel.
fn demand(sim: &Sim, x: f32, y: f32, reading: &mut MapReading) {
    let site = sim.building_at(x, y);
    let index = sim
        .buildings()
        .as_chunks::<6>()
        .0
        .iter()
        .position(|b| site.starts_with(&b[..2]));
    // By bus: no link, one change, direct. Now: on foot, by car, by bus.
    let (mut access, mut live) = ([0; 3], [0; 3]);
    for &[home, work, reach, mode] in sim.bus_demand().as_chunks::<4>().0 {
        for place in [home, work] {
            if index == Some(place as usize) {
                access[reach as usize] += 1;
                if mode >= 0 {
                    live[mode as usize] += 1;
                }
            }
        }
    }
    let [none, change, direct] = access;
    let all = none + change + direct;
    if all == 0 {
        reading.status = "No assigned commutes".into();
        reading.tone = ReadingTone::Neutral;
        return;
    }
    let [walk, drive, bus] = live;
    reading.detail = format!("Now · Walk {walk} · Drive {drive} · Bus {bus}");
    reading.status = format!("Bus reach · {} of {all} workers", direct + change);
    reading.tone = if none > 0 {
        ReadingTone::Bad
    } else if change > 0 {
        ReadingTone::Warn
    } else {
        ReadingTone::Good
    };
}

/// Farther out than this the web draws no shelters.
const SHELTER_ZOOM: f64 = 0.55;

/// The corners of a shelter with a little room for the finger. It stays at
/// least 18 screen points long.
fn shelter(site: &Value, zoom: f64) -> Vec<f32> {
    let (kerb, along) = (floats(&site["kerb"]), floats(&site["along"]));
    let (&[x, y], &[u, v]) = (kerb.as_slice(), along.as_slice()) else {
        return Vec::new();
    };
    let [x, y, u, v] = [x, y, u, v].map(f64::from);
    let scale = (18. / (86. * zoom)).max(0.1);
    let pad = (3. / zoom).min(1.);
    let (w, h) = (43. * scale + pad, 25. * scale + pad);
    [(-w, -h), (w, -h), (w, pad), (-w, pad)]
        .iter()
        .flat_map(|(a, b)| [(x + a * u - b * v) as f32, (y + a * v + b * u) as f32])
        .collect()
}

fn inside(outline: &[f32], x: f32, y: f32) -> bool {
    let points = outline.as_chunks::<2>().0;
    let sides = points.iter().zip(points.iter().cycle().skip(1));
    let turns: Vec<_> = sides
        .map(|(a, b)| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]))
        .collect();
    !turns.is_empty() && (turns.iter().all(|t| *t >= 0.) || turns.iter().all(|t| *t <= 0.))
}

/// When a line with no bus now runs again.
fn resumes(periods: &Value, hour: f64) -> String {
    let running: Vec<f64> = periods
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p[1].as_f64() > Some(0.))
        .filter_map(|p| p[0].as_f64())
        .collect();
    let next = running.iter().find(|start| **start > hour);
    let minutes = round(next.or(running.first()).copied().unwrap_or_default() * 60.) as u32 % 1440;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The next bus at a stop and who waits there.
fn stop(sim: &Sim, shelter: &Value) -> Option<(String, String, String)> {
    let stops: Value = serde_json::from_str(&sim.bus_stops()).ok()?;
    let lines: Value = serde_json::from_str(&sim.bus_lines()).ok()?;
    let station = stops
        .as_array()?
        .iter()
        .find(|s| s["id"] == shelter["id"])?;
    let mut waiting = 0;
    let mut serving = Vec::new();
    for line in lines.as_array()? {
        for (i, pos) in line["stops"].as_array()?.iter().enumerate() {
            if *pos == station["pos"] {
                serving.push(line);
                waiting += line["waiting"][i].as_u64().unwrap_or_default();
            }
        }
    }
    let waiting = format!("{waiting} waiting");
    let title = text(&station["name"]);
    let id = station["id"].as_u64()? as u32;
    let visits: Value = serde_json::from_str(&sim.bus_arrivals(id)).ok()?;
    let next = visits.as_array().and_then(|visits| visits.first());
    let found = next.and_then(|visit| {
        let line = serving.iter().find(|line| line["id"] == visit["line"])?;
        Some((visit, line))
    });
    let Some((visit, line)) = found else {
        let Some(line) = serving.first() else {
            return Some((title, "Unassigned bus stop".into(), waiting));
        };
        let state = if line["broken"] == true {
            "No route".into()
        } else if line["paused"] == true {
            "Paused".into()
        } else if line["scheduled"] == true {
            "No estimate".into()
        } else {
            let hour = line["hour"].as_f64().unwrap_or_default();
            format!("From {}", resumes(&line["periods"], hour))
        };
        let more = match serving.len() {
            1 => String::new(),
            n => format!(" +{}", n - 1),
        };
        let detail = format!("{} · {state}{more}", text(&line["name"]));
        return Some((title, detail, waiting));
    };
    let starts = visit["starts"] == true;
    let seconds = visit["seconds"].as_f64().unwrap_or_default();
    let time = if visit["here"] == true {
        "Here".into()
    } else if seconds < 1. / 6. {
        if starts { "Now" } else { "Due" }.into()
    } else {
        format!("≈ {}", duration(seconds))
    };
    let bus = visit["bus"].as_u64().unwrap_or_default() as usize;
    Some((
        title,
        format!("{} → {}", text(&line["name"]), text(&visit["towards"])),
        format!(
            "{}{time} · {}/{} aboard · {waiting}",
            if starts { "Starts " } else { "" },
            line["buses"][bus]["load"],
            line["seats"]
        ),
    ))
}

fn stop_reading(sim: &Sim, x: f32, y: f32, zoom: f64) -> Option<MapReading> {
    if zoom < SHELTER_ZOOM {
        return None;
    }
    let shelters: Value = serde_json::from_str(&sim.bus_shelters()).ok()?;
    let (site, line) = shelters
        .as_array()?
        .iter()
        .map(|site| (site, shelter(site, zoom)))
        .find(|(_, outline)| inside(outline, x, y))?;
    let (title, detail, status) = stop(sim, site)?;
    Some(MapReading {
        kind: ReadingKind::Stop,
        title,
        detail,
        status,
        tone: ReadingTone::Neutral,
        line,
        levels: Vec::new(),
        width: 0.,
    })
}

/// What drivers made of a road built not long ago.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct RoadNote {
    /// The middle of the road, in map metres.
    pub x: f32,
    pub y: f32,
    pub text: String,
    /// It fades out at the end of its time.
    pub opacity: f32,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct RoadNotes {
    /// Oldest first. Centre each label over its point, 9 points above it.
    /// Go from the newest to the oldest and leave out a label that would
    /// cover a plot of `TownMap.buildings`, a label already placed, or the
    /// controls. Only the phone knows how large a label is.
    pub notes: Vec<RoadNote>,
    /// Show none below this zoom, in screen points a metre.
    pub least_zoom: f32,
    /// Below 0.5 points a metre show at most this many, and none that
    /// crosses the edge of the screen.
    pub most_far_out: u32,
    /// Hide them while the player builds.
    pub hide_while_building: bool,
}

fn said_once(places: &[f32], notes: Vec<String>) -> Vec<RoadNote> {
    let places = places.as_chunks::<3>().0;
    notes
        .iter()
        .enumerate()
        .zip(places)
        // The same words over many roads say nothing more.
        .filter(|((i, said), _)| !notes[i + 1..].contains(said))
        .map(|((_, said), &[x, y, left])| RoadNote {
            x,
            y,
            text: said.clone(),
            opacity: (left * 5.).min(1.),
        })
        .collect()
}

/// One of the junctions where drivers lose the most time.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct LostTimeRing {
    pub x: f32,
    pub y: f32,
    /// The level of the junction. Draw the ring on that deck.
    pub level: f32,
    /// Seconds that drivers lose there each minute.
    pub lost: f32,
    /// How much of the ring to fill, from 0 to 1, clockwise from the top.
    pub share: f32,
    /// The colour of the filled part, 0xRRGGBB.
    pub colour: u32,
    /// 1 for the worst. It is the number on the ring.
    pub rank: u32,
    /// `Worst junction`.
    pub name: String,
    /// `4 cars held up`.
    pub label: String,
}

fn rings(worst: &[f32]) -> Vec<LostTimeRing> {
    const NAMES: [&str; 3] = [
        "Worst junction",
        "Second worst junction",
        "Third worst junction",
    ];
    // As if ten cars stood there all the time.
    const FULL: f32 = 600.;
    worst
        .as_chunks::<4>()
        .0
        .iter()
        .zip(NAMES)
        .zip(1..)
        .map(|((&[x, y, level, lost], name), rank)| {
            let share = (lost / FULL).min(1.);
            LostTimeRing {
                x,
                y,
                level,
                lost,
                share,
                colour: match share {
                    s if s < 0.5 => 0xff9530,
                    s if s < 1. => 0xee4a3c,
                    _ => 0xa3215a,
                },
                rank,
                name: name.into(),
                label: count(round(f64::from(lost) / 60.) as u32, "car", "cars") + " held up",
            }
        })
        .collect()
}

#[uniffi::export]
impl Game {
    /// What the web shows for a finger held still on a point: after 450 ms,
    /// then again each second while it stays. `zoom` is the screen points in
    /// a metre. Buses are not here: ask it only when no bus is under the
    /// finger. It leaves the picked building or car alone.
    pub fn map_reading(
        &self,
        x: f32,
        y: f32,
        zoom: f32,
        layer: ReadingLayer,
    ) -> Option<MapReading> {
        if !crate::valid_point(x, y, 1.) || !zoom.is_finite() || zoom <= 0. {
            return None;
        }
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        if let Some(reading) = stop_reading(sim, x, y, zoom.into()) {
            return Some(reading);
        }
        let raw = sim.building_hover(x, y, layer.key());
        if !raw.is_empty() {
            let mut reading = parse(&raw)?;
            if layer == ReadingLayer::Demand {
                demand(sim, x, y, &mut reading);
            }
            return Some(reading);
        }
        parse(&sim.street_hover(x, y, (6. / zoom).min(12.), layer.key()))
    }

    /// The labels on new roads. Read them about once a second.
    pub fn road_notes(&self) -> RoadNotes {
        let mut state = self.0.lock().unwrap();
        let sim = &mut state.sim;
        let generated = sim.generated_play();
        let places = sim.new_roads();
        RoadNotes {
            notes: if sim.buildings().is_empty() {
                Vec::new()
            } else {
                said_once(&places, sim.new_road_notes())
            },
            least_zoom: if generated { 0.25 } else { 0.5 },
            most_far_out: if generated { 2 } else { 0 },
            hide_while_building: generated,
        }
    }

    /// The three worst junctions, worst first. Read them about once a second.
    pub fn lost_time_rings(&self) -> Vec<LostTimeRing> {
        rings(&self.0.lock().unwrap().sim.worst_junctions(3))
    }
}

#[cfg(test)]
mod tests;
