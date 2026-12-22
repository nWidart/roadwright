//! The words of the web game's building panel, `inspection/building-panel.ts`,
//! for the report that `inspect_building` gives.
use crate::Game;
use crate::words::tenths;
use serde::Deserialize;
use sim_wasm::Sim;

#[derive(Deserialize)]
struct Need {
    title: String,
    state: String,
    cost: f64,
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: String,
    doing: String,
    stuck: bool,
    drive: Option<f64>,
    feeling: String,
    works: bool,
    driving: bool,
    here: bool,
}

/// `Sim::inspect_building`.
#[derive(Deserialize)]
struct Report {
    at: [f32; 2],
    kind: String,
    places: u32,
    taken: u32,
    shoppers: u32,
    shopping: u32,
    shop_staff: Option<u32>,
    takes: Vec<String>,
    supplied: Option<Vec<String>>,
    satisfaction: f64,
    has_trip: bool,
    needs: Vec<Need>,
    people: Vec<Person>,
}

/// The colour of the score. Pending is for a score without all trips.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum BuildingMood {
    Pending,
    Good,
    Fair,
    Bad,
}

/// The colour of a drive. Slow drives slow the growth of the town, and bad
/// ones stop it.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum DrivePace {
    None,
    Quick,
    Slow,
    Bad,
}

/// A number above its label.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PanelFact {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PersonNotes {
    pub id: String,
    pub feeling: String,
    /// "1.2×", or a dash before the first trip.
    pub drive: String,
    pub pace: DrivePace,
    pub drive_note: String,
    /// The whole row for a screen reader.
    pub label: String,
}

/// A text is empty where the web shows none.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BuildingNotes {
    /// Under the name: jobs or residents, and who is here.
    pub summary: String,
    pub score: u32,
    pub mood: BuildingMood,
    pub score_label: String,
    pub verdict: String,
    pub reason: String,
    /// "2 of 3 products supplied", above a tick for each of `takes`.
    pub products: String,
    /// How many shoppers fit with the staff on site.
    pub capacity: Vec<String>,
    pub emissions: String,
    pub facts: Vec<PanelFact>,
    /// Those worst off first. Keep the order while the panel stays open, and
    /// add new people at the end, so that rows do not move under a finger.
    pub people: Vec<PersonNotes>,
}

/// Shown above the score while the map shows Bus demand.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct BusReach {
    /// Under "Estimated bus reach".
    pub access: String,
    /// Under "Commuting now".
    pub commuting: String,
}

fn times(ratio: f64) -> String {
    format!("{}×", tenths(ratio))
}

fn points(cost: f64) -> u32 {
    (cost * 100.).round() as u32
}

/// How bad a feeling is, and its words.
fn feeling(name: &str) -> (u8, &'static str) {
    match name {
        "happy" => (0, "Happy"),
        "all-right" => (1, "All right, would like to go out"),
        "bored" => (2, "Bored"),
        _ => (3, "Bored for so long they may move out"),
    }
}

fn person(person: &Person, generated: bool) -> PersonNotes {
    let (_, feels) = feeling(&person.feeling);
    let said = person.drive.map(|drive| {
        if generated {
            format!("Commute: {} the reference time.", times(drive))
        } else {
            format!("Drive to work: {} as long as on empty roads.", times(drive))
        }
    });
    let mut label = format!("{}. {feels}. {}", person.name, person.doing);
    if let Some(said) = &said {
        label = format!("{label} {said}");
    }
    PersonNotes {
        id: person.id.clone(),
        feeling: feels.into(),
        drive: person.drive.map_or("—".into(), times),
        pace: match person.drive {
            None => DrivePace::None,
            Some(drive) if drive < f64::from(sim_wasm::growth_slows_at()) => DrivePace::Quick,
            Some(drive) if drive < f64::from(sim_wasm::growth_stops_at()) => DrivePace::Slow,
            Some(_) => DrivePace::Bad,
        },
        drive_note: match (said, generated) {
            (Some(said), true) => said,
            (None, true) => "No measured commute yet".into(),
            (Some(_), false) => "Drive to work, as times as long as on empty roads".into(),
            (None, false) => "Has not driven to work yet".into(),
        },
        label,
    }
}

fn facts(report: &Report, generated: bool) -> Vec<PanelFact> {
    let home = report.kind == "home";
    let count = |test: fn(&Person) -> bool| report.people.iter().filter(|p| test(p)).count();
    let drives: Vec<f64> = report.people.iter().filter_map(|p| p.drive).collect();
    let mean = drives.iter().sum::<f64>() / drives.len() as f64;
    let fact = |value: String, label: &str| PanelFact {
        value,
        label: label.into(),
    };
    vec![
        if home {
            fact(
                format!("{} / {}", count(|p| p.works), report.people.len()),
                "have a job",
            )
        } else {
            fact(
                format!("{} / {}", report.taken, report.places),
                "jobs filled",
            )
        },
        fact(
            if drives.is_empty() {
                "—".into()
            } else {
                times(mean)
            },
            if generated {
                "commute"
            } else {
                "drive to work"
            },
        ),
        if home {
            fact(count(|p| p.driving).to_string(), "on the road")
        } else {
            fact(count(|p| p.here).to_string(), "at work now")
        },
    ]
}

/// What a workplace gives off now. A home gives off nothing.
fn emissions(sources: &[f32], report: &Report) -> String {
    if report.kind == "home" {
        return String::new();
    }
    let row = sources
        .as_chunks::<6>()
        .0
        .iter()
        .find(|row| row[..2] == report.at);
    let Some(&[_, _, air, air_reach, noise, noise_reach]) = row else {
        return String::new();
    };
    let share = |strength: f32| (f64::from(strength) * 100.).round();
    let said: Vec<_> = [("Air", air, air_reach), ("Noise", noise, noise_reach)]
        .into_iter()
        .filter(|(_, _, reach)| *reach != 0.)
        .map(|(what, strength, reach)| format!("{what} {}% · {} m", share(strength), reach.round()))
        .collect();
    if said.is_empty() {
        String::new()
    } else {
        format!("Emissions now · {}", said.join(" / "))
    }
}

fn describe(report: &Report, sources: &[f32], generated: bool) -> BuildingNotes {
    let Report {
        taken,
        places,
        shopping,
        shoppers,
        ..
    } = *report;
    let home = report.kind == "home";
    let summary = match report.shop_staff {
        Some(staff) => format!("{taken} of {places} jobs filled · {staff} on site"),
        None => format!(
            "{taken} of {places} {} · {shopping}{} here now",
            if home { "living here" } else { "workers" },
            if shoppers > 0 {
                format!(" of {shoppers}")
            } else {
                String::new()
            }
        ),
    };

    let score = points(report.satisfaction);
    let (mood, words) = match score {
        80.. => (BuildingMood::Good, "Satisfied"),
        60.. => (BuildingMood::Fair, "Fairly satisfied"),
        _ => (BuildingMood::Bad, "Unhappy"),
    };
    let worst = report.needs.iter().find(|need| need.cost >= 0.005);
    let pending = report.needs.iter().any(|need| need.state == "pending");
    let provisional = pending || !report.has_trip;
    let waiting = match (pending, report.has_trip) {
        (true, _) if generated => "No measured commute yet.",
        (true, _) => "No measured drive to work yet.",
        (false, false) => "No completed trip yet.",
        (false, true) => "",
    };
    let reason = match worst {
        Some(need) => format!(
            "Largest deduction · {} (−{} points). {waiting}",
            need.title.to_lowercase(),
            points(need.cost)
        ),
        None if waiting.is_empty() => "It has all it needs.".into(),
        None => waiting.into(),
    };

    let mut people: Vec<_> = report.people.iter().collect();
    people.sort_by(|a, b| {
        let bad = |p: &Person| (feeling(&p.feeling).0, p.stuck);
        let drive = |p: &Person| p.drive.unwrap_or_default();
        bad(b).cmp(&bad(a)).then(drive(b).total_cmp(&drive(a)))
    });
    BuildingNotes {
        summary,
        score,
        mood: if provisional {
            BuildingMood::Pending
        } else {
            mood
        },
        score_label: format!(
            "Building satisfaction{}",
            if provisional { " · Provisional" } else { "" }
        ),
        verdict: if worst.is_none() && provisional {
            "Waiting for trips"
        } else {
            words
        }
        .into(),
        reason: reason.trim_end().into(),
        products: report.supplied.as_ref().map_or_else(String::new, |here| {
            format!("{} of {} products supplied", here.len(), report.takes.len())
        }),
        capacity: report.shop_staff.map_or_else(Vec::new, |staff| {
            let free = if shopping >= shoppers {
                "Full".into()
            } else {
                format!("{} free", shoppers - shopping)
            };
            vec![
                format!("{shopping} shopping · {free}"),
                format!("Current capacity with {staff} on site is {shoppers} shoppers."),
                "Local shoppers can visit between shifts. Staff on site increase capacity.".into(),
            ]
        }),
        emissions: emissions(sources, report),
        facts: facts(report, generated),
        people: people.into_iter().map(|p| person(p, generated)).collect(),
    }
}

pub(super) fn notes(sim: &Sim, report: &str) -> Option<BuildingNotes> {
    let report = serde_json::from_str(report).ok()?;
    // Empty without the rules of numbered maps.
    let sources = sim.environment_sources();
    Some(describe(&report, &sources, sim.generated_play()))
}

#[uniffi::export]
impl Game {
    /// The commutes of the building in the middle of its plot. None if nobody
    /// commutes from or to it. It checks every worker, so ask for it only
    /// while the map shows Bus demand.
    pub fn bus_reach(&self, x: f32, y: f32) -> Option<BusReach> {
        let sim = &self.0.lock().unwrap().sim;
        let at = sim
            .buildings()
            .as_chunks::<6>()
            .0
            .iter()
            .position(|row| row[..2] == [x, y])? as i32;
        let mut access = [0; 3];
        let mut live = [0; 3];
        for &[home, job, reach, mode] in sim.bus_demand().as_chunks::<4>().0 {
            for end in [home, job] {
                if end == at {
                    access[reach as usize] += 1;
                    if mode >= 0 {
                        live[mode as usize] += 1;
                    }
                }
            }
        }
        (access != [0; 3]).then(|| BusReach {
            access: format!(
                "No link {} · 1 change {} · Direct {}",
                access[0], access[1], access[2]
            ),
            commuting: format!(
                "{} walking · {} driving · {} on bus",
                live[0], live[1], live[2]
            ),
        })
    }
}

#[cfg(test)]
mod tests;
