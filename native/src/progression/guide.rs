//! The goal card of the web game, ready to lay out. The choices and the words
//! are those of `guide()` and `refresh()` in `app/src/progress/mission.ts`.
use super::{JunctionDelay, NextStep};
use crate::words::{percent, whole_percent};
use sim::town::{Journey, MissionStatus, Model};
use sim_wasm::Sim;

/// What a button or a row of the goal card does.
#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum GuideStep {
    /// One of the steps the older card already has.
    Step { step: NextStep },
    /// Open the building at its list of people.
    People { x: f32, y: f32 },
    /// Open the resident and keep the camera on them.
    Follow { id: String },
    /// Run the clock at four times the speed.
    RunFast,
    /// Open the queue review if `queue_advice` has one. Otherwise move to the
    /// worst junction and show Congestion.
    ReviewTraffic,
}

#[derive(Debug, PartialEq, uniffi::Record)]
pub struct GuideAction {
    pub label: String,
    pub step: GuideStep,
    /// Draw it as the main button.
    pub primary: bool,
}

/// One line of the guide, in the order to show them.
#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum GuideItem {
    Heading {
        text: String,
    },
    Text {
        text: String,
    },
    /// Places on the trip. The web hides them while the card is folded.
    Stops {
        stops: Vec<GuideAction>,
    },
    Buttons {
        buttons: Vec<GuideAction>,
    },
    /// Offer `suggest_street`. While its sketch shows, the first button of the
    /// guide reads `joined`. If there is no sketch, show `missing` instead.
    Preview {
        label: String,
        joined: String,
        missing: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum GoalTone {
    Plain,
    Good,
    Warning,
}

#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum GoalRow {
    /// A goal with a tick or an empty dot.
    Goal {
        done: bool,
        label: String,
        value: String,
        tone: GoalTone,
        show: Option<GuideStep>,
    },
    /// A smaller row under a goal. The value is a loss, and can be empty.
    Part {
        value: String,
        label: String,
        show: Option<GuideStep>,
        /// What a screen reader calls the search button.
        show_label: String,
    },
    Note {
        text: String,
    },
    Button {
        action: GuideAction,
    },
}

/// Everything on the web game's goal card.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct GoalCard {
    /// The next badge, or "Level up 40%" while all goals hold.
    pub badge: String,
    pub ready: bool,
    /// Shown instead of the badge while workers still cross the river.
    pub crossing: String,
    pub goals: u32,
    pub goal_count: u32,
    /// Shown instead of the badge while the card is folded: "3/5 goals".
    pub summary: String,
    /// All targets in one line, for the town overview.
    pub targets: String,
    /// The next step in a numbered town, levels 1 to 3. Empty otherwise.
    pub guide: Vec<GuideItem>,
    pub rows: Vec<GoalRow>,
    /// Put these under a closed "Other level goals" heading.
    pub other_rows: Vec<GoalRow>,
}

fn button(label: impl Into<String>, step: GuideStep) -> GuideAction {
    GuideAction {
        label: label.into(),
        step,
        primary: true,
    }
}

fn plain(label: impl Into<String>, step: GuideStep) -> GuideAction {
    GuideAction {
        primary: false,
        ..button(label, step)
    }
}

fn main_button(label: impl Into<String>, step: GuideStep) -> GuideItem {
    GuideItem::Buttons {
        buttons: vec![button(label, step)],
    }
}

fn heading(text: String) -> GuideItem {
    GuideItem::Heading { text }
}

fn text(text: impl Into<String>) -> GuideItem {
    GuideItem::Text { text: text.into() }
}

fn step(step: NextStep) -> GuideStep {
    GuideStep::Step { step }
}

fn inspect(x: f32, y: f32) -> GuideStep {
    step(NextStep::Inspect { x, y })
}

fn locate(x: f32, y: f32) -> GuideStep {
    step(NextStep::Locate { x, y })
}

fn people([x, y]: [f32; 2]) -> GuideStep {
    GuideStep::People { x, y }
}

fn place(model: Model) -> GuideStep {
    step(NextStep::Place {
        model: model.index() as u32,
    })
}

/// The web picks the first card that is left.
fn next_card(sim: &Sim) -> Option<GuideStep> {
    let model = sim.deck_counts().iter().position(|&n| n > 0)? as u32;
    Some(step(NextStep::Place { model }))
}

fn needs_blocks(status: &MissionStatus) -> bool {
    status.level == 1 && status.all_placed && status.challenge.as_ref().is_some_and(|c| !c.done)
}

fn title(journey: &Journey) -> GuideItem {
    heading(format!("{} · {}", journey.name, journey.workplace))
}

fn trip(journey: &Journey) -> Vec<GuideItem> {
    let shift = &journey.shift;
    let state = match journey.state {
        "arrived" => "Arrived at work across two blocks.".into(),
        "driving" => "Driving to work. Only arrivals count.".into(),
        "walking" => "Walking to work.".into(),
        "riding" => "Taking the bus to work.".into(),
        "gap" => "Waiting for a gap in traffic.".into(),
        "away" => format!("Route open. Usual shift at {shift}."),
        _ => format!("Route open. Shift starts {shift}."),
    };
    let mut stops = vec![plain("Home", people(journey.home))];
    if let Some([x, y]) = journey.junction {
        stops.push(plain("Junction", locate(x, y)));
    }
    stops.push(plain("Job", people(journey.job)));
    let mut buttons = vec![button(
        "Follow worker",
        GuideStep::Follow {
            id: journey.worker.clone(),
        },
    )];
    if matches!(journey.state, "scheduled" | "away") {
        buttons.push(plain("Run fast", GuideStep::RunFast));
    }
    vec![
        title(journey),
        text(state),
        GuideItem::Stops { stops },
        GuideItem::Buttons { buttons },
    ]
}

/// A broken trip comes before any other step.
fn repair(status: &MissionStatus) -> Option<Vec<GuideItem>> {
    if let Some(journey) = &status.journey
        && let Some((direction, [x, y])) = match journey.state {
            "outbound" => Some((" to work", journey.home)),
            "return" => Some((" home", journey.job)),
            _ => None,
        }
    {
        return Some(vec![
            title(journey),
            main_button(
                format!("No route{direction} · Check gaps and turns"),
                inspect(x, y),
            ),
        ]);
    }
    let (_, _, at) = status.waiting.iter().find(|row| row.0 == "No route")?;
    Some(vec![main_button(
        "No route · Check gaps and turns",
        inspect(at.x, at.y),
    )])
}

/// The first street, home, shop and farm, then a second block.
fn first_steps(sim: &Sim, status: &MissionStatus) -> Option<Vec<GuideItem>> {
    let plots = sim.buildings();
    let plots = plots.as_chunks::<6>().0;
    if plots.is_empty() && sim.one_way_roads().is_empty() {
        return Some(vec![
            main_button("Draw a two-way street near farmland", step(NextStep::Road)),
            GuideItem::Preview {
                label: "Preview a street".into(),
                joined: "Join the two circles with a street".into(),
                missing: "No preview here. Choose a dry spot near farmland.".into(),
            },
        ]);
    }
    let missing = |model: Model| plots.iter().all(|p| p[3] as usize != model.index());
    for (model, label) in [
        (Model::SmallResidential, "Place a home beside the street"),
        (Model::SmallCommercial, "Add a shop for jobs and visits"),
    ] {
        if missing(model) {
            return Some(vec![main_button(label, place(model))]);
        }
    }
    let journey = status.journey.as_ref();
    if missing(Model::Farm) {
        let mut items = vec![main_button(
            "Place a farm on green farmland for shop deliveries",
            place(Model::Farm),
        )];
        items.extend(journey.map(trip).unwrap_or_default());
        return Some(items);
    }
    if journey.is_some() || !needs_blocks(status) {
        return None;
    }
    Some(vec![if sim.first_resident().is_empty() {
        text("Let residents move in and find work.")
    } else {
        main_button(
            "Add a side street between homes and jobs",
            step(NextStep::Road),
        )
    }])
}

fn guide(sim: &Sim, status: &MissionStatus) -> Vec<GuideItem> {
    if let Some(items) = repair(status) {
        return items;
    }
    if status.level == 1
        && let Some(items) = first_steps(sim, status)
    {
        return items;
    }
    let mut items = Vec::new();
    let tally = status.challenge.as_ref().map_or("", |c| c.tally.as_str());
    let journey = status.journey.as_ref();
    if status.level == 2 {
        let tally = if tally == "Pending" {
            "No shifts yesterday"
        } else {
            tally
        };
        items.push(heading(format!("On time · {tally}")));
        if journey.is_some() {
            items.push(text("Shift at a new home or job"));
        }
    }
    items.extend(journey.map(trip).unwrap_or_default());
    if status.level == 3 {
        items.push(heading(format!("Shops supplied · {tally}")));
        if !status.shops.is_empty() {
            let shops = status.shops.iter().enumerate();
            items.push(GuideItem::Buttons {
                buttons: shops
                    .map(|(i, shop)| {
                        let state = if shop.supplied {
                            "Supplied"
                        } else {
                            "Needs supplies"
                        };
                        let truck = if shop.incoming {
                            " · Delivery underway"
                        } else {
                            ""
                        };
                        let [x, y] = shop.at;
                        plain(
                            format!("{} {} · {state}{truck}", shop.shop, i + 1),
                            inspect(x, y),
                        )
                    })
                    .collect(),
            });
        }
    }
    let arrived = journey.is_some_and(|j| j.state == "arrived");
    if status.unplaced_count > 0 {
        if let Some(card) = next_card(sim) {
            items.push(main_button(
                format!("Place {} more", status.unplaced_count),
                card,
            ));
        }
    } else if (journey.is_none() || arrived)
        && let Some((reason, _, at)) = status.waiting.first()
    {
        let label = if arrived {
            format!("Other buildings · {reason}")
        } else {
            (*reason).into()
        };
        items.push(main_button(label, people(at.to_array())));
    }
    items
}

fn goal(done: bool, label: String, show: Option<GuideStep>) -> GoalRow {
    GoalRow::Goal {
        done,
        label,
        value: String::new(),
        tone: GoalTone::Plain,
        show,
    }
}

fn note(text: impl Into<String>) -> GoalRow {
    GoalRow::Note { text: text.into() }
}

/// A target that can only be read once something is measured.
fn measured_goal(
    ready: bool,
    done: bool,
    label: String,
    value: String,
    show: Option<GuideStep>,
) -> GoalRow {
    GoalRow::Goal {
        done,
        label,
        value,
        tone: match (ready, done) {
            (false, _) => GoalTone::Plain,
            (true, true) => GoalTone::Good,
            (true, false) => GoalTone::Warning,
        },
        show,
    }
}

/// The web opens the worker of the guided trip, or one who can cross blocks.
fn show_commute(sim: &Sim, status: &MissionStatus) -> GuideStep {
    let id = if sim.generated_play() {
        status.journey.as_ref().map(|j| j.worker.clone())
    } else {
        Some(sim.block_commuter()).filter(|id| !id.is_empty())
    };
    step(id.map_or(NextStep::Access, |id| NextStep::Resident { id }))
}

fn requirements(
    sim: &Sim,
    status: &MissionStatus,
    worst: Option<&JunctionDelay>,
    guided: bool,
    challenge: Vec<GoalRow>,
) -> Vec<GoalRow> {
    let placed = if status.all_placed {
        "All buildings placed".into()
    } else {
        format!("Place {} more buildings", status.unplaced_count)
    };
    let mut rows = vec![
        goal(
            status.all_placed,
            placed,
            (!status.all_placed).then(|| next_card(sim)).flatten(),
        ),
        goal(
            status.all_new_active,
            format!(
                "{} of {} new buildings with a trip",
                status.completed, status.total
            ),
            status.inactive_building.map(|at| inspect(at.x, at.y)),
        ),
    ];
    if !status.all_new_active {
        rows.push(note(
            "To level up, finish a trip at each new building. Deliveries count too.",
        ));
    }
    for (reason, count, at) in &status.waiting {
        let who = ["shift", "gap", "Trip underway"];
        let show = if who.iter().any(|word| reason.contains(word)) {
            people(at.to_array())
        } else {
            inspect(at.x, at.y)
        };
        rows.push(GoalRow::Part {
            value: String::new(),
            label: format!("{count} · {reason}"),
            show: Some(show),
            show_label: format!("Show {reason}"),
        });
    }
    rows.extend(challenge);
    let flow_ok = flow_ok(status);
    rows.push(measured_goal(
        status.measured,
        flow_ok,
        format!("{} traffic flow", whole_percent(status.target_flow)),
        if status.measured {
            percent(status.traffic_flow)
        } else {
            "Waiting for trips".into()
        },
        worst
            .filter(|_| status.measured && !flow_ok)
            .map(|w| locate(w.x, w.y)),
    ));
    if let Some((hint, at)) = &status.shift_hint {
        rows.push(GoalRow::Part {
            value: String::new(),
            label: hint.clone(),
            show: Some(people(*at)),
            show_label: "Show workplace and workers".into(),
        });
    }
    let junction_open = status.level == 4 && status.challenge.as_ref().is_some_and(|c| !c.done);
    if status.measured && (!flow_ok || junction_open) {
        rows.push(GoalRow::Button {
            action: button("Review traffic", GuideStep::ReviewTraffic),
        });
    }
    let standing = status.placed_count > 0;
    rows.push(measured_goal(
        standing,
        satisfied(status),
        format!(
            "{} building satisfaction",
            whole_percent(status.target_satisfaction)
        ),
        if standing {
            percent(status.satisfaction)
        } else {
            "Pending".into()
        },
        status
            .penalties
            .iter()
            .find_map(|loss| loss.focus)
            .map(|at| inspect(at.x, at.y)),
    ));
    if guided {
        rows.push(note(
            "Satisfaction measures building needs. Happiness reflects how residents feel.",
        ));
    }
    for loss in &status.penalties {
        let label = loss.kind.label();
        rows.push(GoalRow::Part {
            value: format!("−{}", percent(loss.impact)),
            label: label.into(),
            show: loss.focus.map(|at| inspect(at.x, at.y)),
            show_label: format!("Focus {label}"),
        });
    }
    rows
}

fn flow_ok(status: &MissionStatus) -> bool {
    status.measured && status.traffic_flow >= status.target_flow
}

fn satisfied(status: &MissionStatus) -> bool {
    status.placed_count > 0 && status.satisfaction >= status.target_satisfaction
}

pub(super) fn card(sim: &Sim, status: &MissionStatus, worst: Option<&JunctionDelay>) -> GoalCard {
    let challenge = status.challenge.as_ref();
    let mut goals = vec![
        status.all_placed,
        status.all_new_active,
        flow_ok(status),
        satisfied(status),
    ];
    goals.extend(challenge.map(|c| c.done));
    let goal_count = goals.len() as u32;
    let goals = goals.into_iter().filter(|&done| done).count() as u32;

    let guided = status.level <= 3 && sim.generated_play();
    let scenario = sim.scenario_name();
    let opening = status.level == 1 && scenario.is_empty();
    let crossing = challenge.filter(|c| status.level == 1 && scenario == "river" && !c.done);

    let mut rows = Vec::new();
    if let Some(c) = challenge {
        rows.push(GoalRow::Goal {
            done: c.done,
            label: c.goal.into(),
            value: c.tally.clone(),
            tone: GoalTone::Plain,
            show: if opening {
                Some(show_commute(sim, status))
            } else {
                c.focus.map(|[x, y]| locate(x, y))
            },
        });
        if opening && !guided && !c.done {
            rows.push(note(
                "A worker must drive through a junction between home and work.",
            ));
        }
    }
    let folded = guided || crossing.is_some();
    let other_rows = if folded {
        requirements(sim, status, worst, guided, Vec::new())
    } else {
        rows = requirements(sim, status, worst, guided, rows);
        Vec::new()
    };
    if crossing.is_some() {
        rows.push(note(
            "Each worker counts once across all days, even if late. Daily results count only on-time shifts.",
        ));
        if let Some(id) = sim.river_worker(status) {
            rows.push(GoalRow::Button {
                action: button("Follow worker", GuideStep::Follow { id }),
            });
        }
    }

    let mut targets = format!(
        "{}/{total} placed · {}/{total} active. Targets · {} flow · {} satisfaction",
        status.total - status.unplaced_count,
        status.completed,
        whole_percent(status.target_flow),
        whole_percent(status.target_satisfaction),
        total = status.total,
    );
    if let Some(c) = challenge {
        targets = format!("{targets} · {}", c.goal);
    }
    let ready = status.hold_progress > 0.01;
    GoalCard {
        badge: if ready {
            format!("Level up {}", whole_percent(status.hold_progress))
        } else {
            status.next_badge.into()
        },
        ready,
        crossing: crossing.map_or_else(String::new, |c| format!("{} arrived", c.tally)),
        goals,
        goal_count,
        summary: format!("{goals}/{goal_count} goals"),
        targets,
        guide: if guided {
            guide(sim, status)
        } else {
            Vec::new()
        },
        rows,
        other_rows,
    }
}

#[cfg(test)]
mod tests;
