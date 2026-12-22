//! The full report is only needed while planning. The regular map gets pins.
use crate::{Game, PanelFact};
use serde::Deserialize;
use std::collections::HashSet;

/// Names and rules of the specialities, in the order of an area's `market`.
/// See `markets` in `app/src/progress/region.ts` and `supply` in `areas.ts`.
const MARKETS: [(&str, &str); 4] = [
    (
        "Local shops",
        "Shoppers choose nearby shops for everyday visits.",
    ),
    (
        "Food market",
        "Any shop with an assigned worker and a recent food delivery. Small shops also accept grain or fish.",
    ),
    (
        "Craft market",
        "A medium or large shop with an assigned worker and a recent delivery of copper goods.",
    ),
    (
        "Tool market",
        "A large shop with an assigned worker and a recent delivery of steel.",
    ),
];

const CELL: f64 = 25.;

/// What an area can sell, and when a shop there counts as open.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AreaMarketNotes {
    pub name: String,
    pub supply: String,
}

/// Who crosses the border between an area and one other place.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AreaBorderNotes {
    /// Another town, "Rest of town" or "Unassigned".
    pub name: String,
    /// A row each: "Jobs", then "3 in · 2 out".
    pub counts: Vec<PanelFact>,
}

/// The part of an area's report under "Across the border".
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AreaNotes {
    pub id: u32,
    pub borders: Vec<AreaBorderNotes>,
    /// What to say in place of `borders` when there are none.
    pub no_borders: String,
    /// How many shoppers came by bus. Empty without the rules of numbered
    /// maps.
    pub bus_visits: String,
    pub note: String,
}

/// `area_report`, and the jobs and visits that cross the border of each of
/// its areas.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct NotedAreas {
    pub report: String,
    pub notes: Vec<AreaNotes>,
}

type Pair = [[f64; 2]; 2];

/// The number and the name of the place at the other end.
type Place<'a> = (u32, &'a str);

/// The parts of `Sim::area_report` that the notes count.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    areas: Vec<Area>,
    commutes: Vec<Pair>,
    arrivals: Option<Vec<Pair>>,
    visits: Vec<Pair>,
    bus_visits: Option<Vec<Pair>>,
}

#[derive(Deserialize)]
struct Area {
    id: u32,
    parent: u32,
    name: String,
    cells: HashSet<(i32, i32)>,
}

impl Area {
    fn contains(&self, [x, y]: [f64; 2]) -> bool {
        let cell = |v: f64| (v / CELL).floor() as i32;
        self.cells.contains(&(cell(x), cell(y)))
    }
}

/// `connections` in `app/src/progress/areas.ts`.
fn notes(report: &Report, area: &Area) -> AreaNotes {
    let own = if area.parent == 0 {
        area.id
    } else {
        area.parent
    };
    let place = |point| {
        let mut towns = report.areas.iter().filter(|a| a.parent == 0);
        match towns.find(|town| town.contains(point)) {
            None => (0, "Unassigned"),
            Some(town) if town.id == own => (own, "Rest of town"),
            Some(town) => (town.id, town.name.as_str()),
        }
    };
    let mut columns = vec![(
        if report.arrivals.is_some() {
            "Jobs"
        } else {
            "Workers"
        },
        &report.commutes,
    )];
    columns.extend(report.arrivals.as_ref().map(|pairs| ("Arrivals", pairs)));
    columns.push(("Visits", &report.visits));
    // Two counts for each column, in and out, by the place at the other end.
    let mut rows: Vec<(Place, Vec<[u32; 2]>)> = vec![];
    for (column, (_, pairs)) in columns.iter().enumerate() {
        for &[home, target] in pairs.iter() {
            let out = area.contains(home);
            if out == area.contains(target) {
                continue;
            }
            let town = place(if out { target } else { home });
            let row = rows
                .iter()
                .position(|row| row.0 == town)
                .unwrap_or_else(|| {
                    rows.push((town, vec![[0; 2]; columns.len()]));
                    rows.len() - 1
                });
            rows[row].1[column][usize::from(out)] += 1;
        }
    }
    let here = |pairs: &[Pair]| pairs.iter().filter(|pair| area.contains(pair[1])).count();
    AreaNotes {
        id: area.id,
        no_borders: if rows.is_empty() {
            "No cross-border jobs or shop visits yet."
        } else {
            ""
        }
        .into(),
        borders: rows
            .into_iter()
            .map(|((_, name), counts)| AreaBorderNotes {
                name: name.into(),
                counts: columns
                    .iter()
                    .zip(counts)
                    .map(|(&(label, _), [inward, outward])| PanelFact {
                        value: format!("{inward} in · {outward} out"),
                        label: label.into(),
                    })
                    .collect(),
            })
            .collect(),
        bus_visits: report.bus_visits.as_ref().map_or_else(String::new, |bus| {
            format!(
                "Shop visits by bus · {} of {} admissions here in the last 24 game hours, including local shoppers.",
                here(bus),
                here(&report.visits)
            )
        }),
        note: format!(
            "{} Visits count shoppers admitted in the last 24 game hours, grouped by home. Visits are recorded only while the map has named areas.",
            if report.arrivals.is_some() {
                "Jobs show current assignments. Arrivals count completed trips from home to work in the last 24 game hours this session."
            } else {
                "Workers show current job assignments."
            }
        ),
    }
}

/// The four specialities, in the order that `area_report` numbers them.
#[uniffi::export]
pub fn area_markets() -> Vec<AreaMarketNotes> {
    MARKETS
        .iter()
        .map(|&(name, supply)| AreaMarketNotes {
            name: name.into(),
            supply: supply.into(),
        })
        .collect()
}

#[uniffi::export]
impl Game {
    pub fn area_report(&self) -> String {
        self.0.lock().unwrap().sim.area_report()
    }

    /// The report with the notes of its areas, for one look at the town.
    pub fn noted_areas(&self) -> NotedAreas {
        let report = self.area_report();
        let read: Report = serde_json::from_str(&report).unwrap();
        NotedAreas {
            notes: read.areas.iter().map(|a| notes(&read, a)).collect(),
            report,
        }
    }

    pub fn set_areas(&self, data: String, revision: u32) -> String {
        let mut state = self.0.lock().unwrap();
        if state.sim.edit_revision() != revision {
            return "The town changed. Reopen Towns & districts.".into();
        }
        state.cancel();
        state.sim.edit_areas(&data).err().unwrap_or_default().into()
    }
}

#[cfg(test)]
mod tests;
