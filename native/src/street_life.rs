//! What the flat map lacks beside the roads and plots: arrows on the lanes,
//! raised decks, sidewalks, closed places of work, bus shelters with those
//! who wait, and parked cars. None of it costs a client that does not ask.
//! Follows map/lanes.ts, map/decks.ts, transit/shelters.ts and
//! map/parking.ts.
use crate::{Game, PackedFloats};
use serde_json::Value;
use sim_wasm::Sim;
use std::collections::HashSet;

/// Lower than this, in levels, a road is drawn on the ground.
const RAISED_FROM: f32 = 0.02;

/// The deck that something at a height is drawn on: 0 for the ground.
fn deck(height: f32) -> u32 {
    if height < RAISED_FROM {
        0
    } else {
        height.round().clamp(1., 2.) as u32
    }
}

/// Drawing that changes only with the roads or the buildings. Homes grow
/// without an edit, so two numbers tell when it is stale. Read it again when
/// either differs. It is the same with orbit on or off.
#[derive(uniffi::Record)]
pub struct MapDetails {
    /// As `TownMap.revision`.
    pub revision: u32,
    /// As `Status.buildings` in the same step.
    pub buildings: u32,
    /// Painted turn arrows. For each shape: the count of its points, 1 for
    /// light paint or 0 for dark, the deck to paint it on, then x, y and a
    /// height in levels for each point.
    pub arrows: Vec<f32>,
    /// Arrows along one-way highways, to show with the road tool or while a
    /// highway is touched.
    pub directions: Vec<HighwayDirection>,
    /// As in `OrbitMap`: the surfaces and lines of raised roads.
    pub raised: Vec<f32>,
    pub raised_junctions: Vec<f32>,
    /// Metres between two levels.
    pub level_height: f32,
    /// As in `OrbitMap`. Trees keep out of them too.
    pub sidewalks: Vec<f32>,
    pub sidewalk_width: f32,
    /// The plot IDs of parked cars, in the order of `TownMap.buildings`.
    pub parking_plots: Vec<u32>,
    pub shelters: Vec<BusShelter>,
}

#[derive(uniffi::Record)]
pub struct HighwayDirection {
    /// As `highway_at` names it.
    pub road: u32,
    /// As `MapDetails.arrows`.
    pub arrows: Vec<f32>,
}

/// A shelter 8.6 m long and 2.5 m deep. Its back is away from the road.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusShelter {
    /// The stop, as in `bus_stops`.
    pub id: u32,
    /// Its place in `StreetLife.queues`.
    pub index: u32,
    /// The stop on the road.
    pub x: f32,
    pub y: f32,
    /// The middle of its front edge, on the kerb.
    pub kerb_x: f32,
    pub kerb_y: f32,
    /// The unit direction along the kerb. The shelter stands on the side of
    /// `along_y`, `-along_x`.
    pub along_x: f32,
    pub along_y: f32,
}

/// Where one of those who wait is drawn. Show the first of these for each
/// of them, and no more than there are places.
#[derive(Clone, Copy, uniffi::Record)]
pub struct WaitingPlace {
    /// Metres along the kerb from the middle of the shelter.
    pub along: f32,
    /// Metres back from the kerb.
    pub back: f32,
    pub seated: bool,
    /// 0xRRGGBB.
    pub coat: u32,
}

/// The people in and beside the streets of one part of the map.
#[derive(uniffi::Record)]
pub struct StreetLife {
    /// Plot ID and paint ID for each car parked at a visible plot.
    pub parked: PackedFloats,
    /// For each car or truck that has just turned into a visible plot: plot
    /// ID, paint ID, class, its last x, y and heading on the road, and when
    /// that was. The web moves it to its bay over at most five seconds.
    pub arrivals: PackedFloats,
    /// How many wait at each stop, by `BusShelter.index`.
    pub queues: Vec<u32>,
    /// The time of the town in seconds, to compare with the arrivals.
    pub time: f32,
}

const LEFT: u32 = 1;
const AHEAD: u32 = 2;
const RIGHT: u32 = 4;
const EXIT_LEFT: u32 = 8;
const EXIT_RIGHT: u32 = 16;
const MERGE_LEFT: u32 = 32;
const MERGE_RIGHT: u32 = 64;

/// The shapes that make the arrow of a lane, along it and across it to the
/// right, in lengths of the arrow.
fn arrow(bits: u32) -> Vec<Vec<(f64, f64)>> {
    if bits & (MERGE_LEFT | MERGE_RIGHT) != 0 {
        // A lane that ends bends toward its neighbour.
        let side = if bits & MERGE_LEFT != 0 { -1. } else { 1. };
        return [
            vec![
                (-0.5, -0.25),
                (-0.29, -0.25),
                (0.13, 0.12),
                (0.24, 0.12),
                (0.24, 0.26),
                (0.08, 0.26),
                (-0.34, -0.11),
                (-0.5, -0.11),
            ],
            vec![(0.18, 0.), (0.5, 0.19), (0.18, 0.38)],
        ]
        .map(|shape| shape.into_iter().map(|(a, b)| (a, b * side)).collect())
        .into();
    }
    let shaft = 0.06;
    let top = if bits & AHEAD != 0 {
        0.22
    } else if bits & (LEFT | RIGHT) != 0 {
        0.08
    } else {
        -0.04
    };
    let mut shapes = vec![vec![
        (-0.5, -shaft),
        (top, -shaft),
        (top, shaft),
        (-0.5, shaft),
    ]];
    if bits & AHEAD != 0 {
        shapes.push(vec![(0.2, -0.2), (0.5, 0.), (0.2, 0.2)]);
    }
    for (turn, exit, side) in [(RIGHT, EXIT_RIGHT, 1.), (LEFT, EXIT_LEFT, -1.)] {
        if bits & exit != 0 {
            // A diagonal head for a fork, beside a straight one.
            let back = if bits & AHEAD != 0 { 0.15 } else { 0. };
            for shape in [
                &[(-0.17, 0.04), (-0.07, -0.04), (0.18, 0.21), (0.08, 0.31)][..],
                &[(0.26, 0.11), (0.35, 0.43), (0.03, 0.34)],
            ] {
                shapes.push(shape.iter().map(|(a, b)| (a - back, b * side)).collect());
            }
        }
        if bits & turn != 0 {
            shapes.push(vec![
                (-0.04, 0.),
                (-0.04, side * 0.22),
                (0.08, side * 0.22),
                (0.08, 0.),
            ]);
            shapes.push(vec![
                (-0.16, side * 0.2),
                (0.02, side * 0.46),
                (0.2, side * 0.2),
            ]);
        }
    }
    shapes
}

/// Trace one row of `Sim::turn_arrows` in map metres.
fn trace(into: &mut Vec<f32>, row: &[f32; 10]) {
    const LENGTH: f64 = 3.4;
    let &[_, x, y, dx, dy, bits, speed, height, _, grade] = row;
    let bits = bits as u32;
    if bits == 0 {
        return;
    }
    let [x, y, dx, dy, rise, grade] = [x, y, dx, dy, height, grade].map(f64::from);
    // Centre a branch within the lane.
    let bias = if bits & AHEAD != 0 { 0.12 } else { 0.16 };
    let mut offset = 0.;
    if bits & EXIT_LEFT != 0 {
        offset += bias;
    }
    if bits & EXIT_RIGHT != 0 {
        offset -= bias;
    }
    // Only the dark surface of a motorway takes light paint.
    let light = sim::catalogue::kmh(speed) == 120;
    for shape in arrow(bits) {
        into.extend([
            shape.len() as f32,
            f32::from(u8::from(light)),
            deck(height) as f32,
        ]);
        for (along, across) in shape {
            // With y down, the right-hand side is -dy, dx.
            let (along, across) = (along * LENGTH, (across + offset) * LENGTH);
            into.extend([
                (x + dx * along - dy * across) as f32,
                (y + dy * along + dx * across) as f32,
                if height > 0. {
                    (rise + grade * along) as f32
                } else {
                    0.
                },
            ]);
        }
    }
}

fn shelters(sim: &Sim) -> Vec<BusShelter> {
    let sites: Value = serde_json::from_str(&sim.bus_shelters()).unwrap_or_default();
    let pair = |value: &Value| {
        let at = |i: usize| value[i].as_f64().unwrap_or_default() as f32;
        (at(0), at(1))
    };
    let number = |value: &Value| value.as_u64().unwrap_or_default() as u32;
    sites
        .as_array()
        .into_iter()
        .flatten()
        .map(|site| {
            let (x, y) = pair(&site["pos"]);
            let (kerb_x, kerb_y) = pair(&site["kerb"]);
            let (along_x, along_y) = pair(&site["along"]);
            BusShelter {
                id: number(&site["id"]),
                index: number(&site["index"]),
                x,
                y,
                kerb_x,
                kerb_y,
                along_x,
                along_y,
            }
        })
        .collect()
}

#[uniffi::export]
impl Game {
    pub fn map_details(&self) -> MapDetails {
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let mut arrows = Vec::new();
        let mut directions: Vec<HighwayDirection> = Vec::new();
        for row in sim.turn_arrows().as_chunks::<10>().0 {
            if row[8] < 0. {
                trace(&mut arrows, row);
                continue;
            }
            let road = row[8] as u32;
            let at = directions.iter().position(|d| d.road == road);
            let at = at.unwrap_or_else(|| {
                let arrows = Vec::new();
                directions.push(HighwayDirection { road, arrows });
                directions.len() - 1
            });
            trace(&mut directions[at].arrows, row);
        }
        MapDetails {
            revision: sim.edit_revision(),
            buildings: sim.building_changes(),
            arrows,
            directions,
            raised: sim.raised_pavement(),
            raised_junctions: sim.raised_junctions(),
            level_height: sim.level_height(),
            sidewalks: sim.sidewalks(),
            sidewalk_width: sim_wasm::pavement(),
            parking_plots: sim.parking_plots(),
            shelters: shelters(sim),
        }
    }

    /// The one-way highway at a point, for `MapDetails.directions`.
    pub fn highway_at(&self, x: f32, y: f32) -> Option<u32> {
        if !crate::valid_point(x, y, 1.) {
            return None;
        }
        u32::try_from(self.0.lock().unwrap().sim.highway_at(x, y)).ok()
    }

    /// Places of work that closed because nobody came, by their place in
    /// `TownMap.buildings`. Grey them out. Read it again when
    /// `Status.buildings` changes.
    pub fn closed_buildings(&self) -> Vec<u32> {
        self.0.lock().unwrap().sim.closed_buildings()
    }

    /// Fill `Status.raised` from now on.
    pub fn enable_raised_traffic(&self) {
        self.0.lock().unwrap().raised_traffic = true;
    }

    /// Who is parked and who waits in the visible part of the map. Call it
    /// only while parked cars or shelters are drawn: the web hides shelters
    /// below 0.55 screen points a metre. Right after `advance` it matches
    /// that step.
    pub fn street_life(&self, left: f32, top: f32, right: f32, bottom: f32) -> StreetLife {
        // A lot can reach this far from the middle of its plot.
        const MARGIN: f32 = 80.;
        let state = self.0.lock().unwrap();
        let sim = &state.sim;
        let visible: HashSet<u32> = sim
            .parking_plots()
            .into_iter()
            .zip(sim.buildings().as_chunks::<6>().0)
            .filter(|(_, b)| {
                b[0] >= left - MARGIN
                    && b[0] <= right + MARGIN
                    && b[1] >= top - MARGIN
                    && b[1] <= bottom + MARGIN
            })
            .map(|(id, _)| id)
            .collect();
        let people = if visible.is_empty() {
            Vec::new()
        } else {
            sim.parked_people()
        };
        StreetLife {
            parked: people
                .as_chunks::<2>()
                .0
                .iter()
                .filter(|pair| visible.contains(&pair[0]))
                .flatten()
                .map(|&id| id as f32)
                .collect::<Vec<_>>()
                .into(),
            arrivals: sim
                .parking_arrivals()
                .as_chunks::<7>()
                .0
                .iter()
                .filter(|row| visible.contains(&(row[0] as u32)))
                .flatten()
                .copied()
                .collect::<Vec<_>>()
                .into(),
            queues: sim.bus_queues(),
            time: sim.time(),
        }
    }
}

/// The row, the previous level and the level now of each vehicle that is
/// off the ground in either.
pub(crate) fn raised(sim: &Sim) -> PackedFloats {
    sim.vehicle_levels()
        .enumerate()
        .filter(|(_, [before, now])| before.max(*now) >= RAISED_FROM)
        .flat_map(|(row, [before, now])| [row as f32, before, now])
        .collect::<Vec<_>>()
        .into()
}

/// Where those who wait sit and stand at a shelter, in the order they come,
/// in the tilted view. The flat map draws the `people` of `art.json`.
#[uniffi::export]
pub fn waiting_places() -> Vec<WaitingPlace> {
    [
        (-0.7, 0xf46557),
        (1.7, 0x4e83db),
        (-2.0, 0xf6c84c),
        (0.6, 0x9062bb),
        (3.3, 0x2aae88),
        (-3.4, 0xe58941),
    ]
    .iter()
    .enumerate()
    .map(|(i, &(along, coat))| {
        let seated = i < 4;
        WaitingPlace {
            along,
            back: if seated { 1.45 } else { 0.89 },
            seated,
            coat,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests;
