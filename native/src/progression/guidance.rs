use super::JunctionDelay;
use sim::progress::{Unlock, is_unlocked};
use sim::town::{Challenge, MissionStatus, Model, OpeningTrip, SatisfactionPenalty};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct Objective {
    pub hint: String,
    pub text: String,
    pub action: NextStep,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum NextStep {
    Road,
    Place { model: u32 },
    Access,
    Inspect { x: f32, y: f32 },
    Resident { id: String },
    Locate { x: f32, y: f32 },
    Run,
    Wait,
    Logistics,
}

fn tip(hint: impl Into<String>, text: impl Into<String>, action: NextStep) -> Objective {
    Objective {
        hint: hint.into(),
        text: text.into(),
        action,
    }
}

fn delay(worst: &JunctionDelay) -> Objective {
    tip(
        "Find the busiest delay",
        "Find the busiest delay. Try a second route.",
        NextStep::Locate {
            x: worst.x,
            y: worst.y,
        },
    )
}

fn congestion(
    level: u32,
    challenge: Option<&Challenge>,
    worst: Option<&JunctionDelay>,
) -> Objective {
    let advice = if is_unlocked(Unlock::Elevation, level) {
        "Check Congestion. Try a raised crossing to separate through traffic."
    } else {
        "Check Congestion. Give through traffic a second route around the queue."
    };
    let action = worst.map_or(NextStep::Road, |j| NextStep::Locate { x: j.x, y: j.y });
    if let Some(goal) = challenge {
        return tip(
            "Reduce junction delay",
            format!("{}. Now {} s/min. {advice}", goal.goal, goal.tally),
            action,
        );
    }
    tip("Ease congestion", advice, action)
}

fn satisfaction(level: u32, loss: &SatisfactionPenalty) -> Option<Objective> {
    use sim::town::PenaltyKind::*;
    let at = loss.focus?;
    let action = NextStep::Inspect { x: at.x, y: at.y };
    if level <= 2 {
        return Some(tip(
            "Improve satisfaction",
            "Inspect what this building needs to improve satisfaction.",
            action,
        ));
    }
    let (hint, text) = match loss.kind {
        AirPollution => (
            "Check air pollution",
            "Check Air pollution around this building. Leave more space between homes and polluting buildings.",
        ),
        NoisePollution => (
            "Check noise",
            "Check Noise here. Keep homes away from loud workplaces and route busy roads around them.",
        ),
        WorkplaceAccess => (
            "Check commutes",
            "Check the route to work and back. For slow commutes, use Bus demand to find homes and jobs a line could connect.",
        ),
        SupplyDelivery => (
            "Check deliveries",
            "Check this building’s goods. Look for poor or delayed freight links in Logistics.",
        ),
        NearbyCommercial => (
            "Check nearby shops",
            "Check that residents can reach a nearby shop and get home again.",
        ),
        WorkerAccess => (
            "Check worker routes",
            "Check that workers can reach this building from home and get back.",
        ),
        MapWideAccess => (
            "Check return routes",
            "Check Trip access for blocked routes. Look for one-way roads that prevent a return trip.",
        ),
    };
    Some(tip(hint, text, action))
}

fn place(model: Model) -> Objective {
    let (hint, text) = match model {
        Model::SmallResidential => (
            "Place a home".into(),
            "Place a home beside the street.".into(),
        ),
        Model::SmallCommercial => (
            "Add a shop".into(),
            "Add a shop so residents can work and visit.".into(),
        ),
        Model::Farm => (
            "Find green farmland".into(),
            "Place a farm on green farmland. Trucks need a route to the shops.".into(),
        ),
        _ => {
            let name = model.spec().name.to_lowercase();
            (
                format!("Place a {name}"),
                format!("Place a {name} beside a road."),
            )
        }
    };
    tip(
        hint,
        text,
        NextStep::Place {
            model: model.index() as u32,
        },
    )
}

fn trip(trip: OpeningTrip, rule: &str) -> Objective {
    match trip {
        OpeningTrip::Underway => tip(
            "Worker en route",
            format!("A worker is on the way. Run the clock until arrival. {rule}"),
            NextStep::Run,
        ),
        OpeningTrip::Scheduled { time, tomorrow } => {
            let when = if tomorrow {
                format!("tomorrow at {time}")
            } else {
                format!("at {time}")
            };
            tip(
                if tomorrow {
                    format!("Tomorrow {time}")
                } else {
                    format!("Leaves {time}")
                },
                format!("Route open. Run the clock for the planned departure {when}. {rule}"),
                NextStep::Run,
            )
        }
        OpeningTrip::WaitingForGap => tip(
            "Waiting for a gap",
            "A worker is waiting to pull out. Check traffic at the driveway.",
            NextStep::Access,
        ),
    }
}

fn scenario(sim: &Sim, name: &str, status: &MissionStatus, tally: &str) -> Objective {
    if status.route_blocked {
        let (hint, text) = match name {
            "river" if sim.has_bridge() => (
                "Check both ends",
                "No route yet. The bridge must join both streets. Extend any loose end to the street, then tap Done.",
            ),
            "river" => (
                "Bridge the river",
                "Connect the two banks. A street over water makes a bridge automatically. Tap a street end on each bank, then Done.",
            ),
            "freight" => (
                "Connect the farms",
                "Link both western streets to the eastern farms. Workers need a way back.",
            ),
            _ => (
                "Connect the offices",
                "Link both housing streets to the offices up north. Try splitting the morning rush.",
            ),
        };
        return tip(hint, text, NextStep::Road);
    }
    let next = sim.opening_trip(status);
    if name == "freight" {
        let (hint, state) = if next.is_some() {
            ("Truck en route", "A truck is on the way.")
        } else {
            (
                "Route open",
                "Route open. Farms need workers and time to load.",
            )
        };
        return tip(
            hint,
            format!(
                "{state} Run the clock. Farm deliveries to shops at least 250 m west of the farms count on arrival ({tally})."
            ),
            NextStep::Run,
        );
    }
    let rule = if name == "river" {
        format!("{tally} arrived. Each worker counts once, on reaching a job across the river.")
    } else {
        format!("{tally} on time today. Office arrivals reset at midnight.")
    };
    match next {
        Some(next) => trip(next, &rule),
        None => tip(
            "Route open",
            format!("Route open. Run the clock for shifts to start. {rule}"),
            NextStep::Run,
        ),
    }
}

fn waiting(sim: &Sim, status: &MissionStatus) -> Option<Objective> {
    let (reason, _, at) = status.waiting.first()?;
    let has = |reason| status.waiting.iter().any(|row| row.0 == reason);
    let rule = format!(
        "{}/{} buildings served. A finished trip counts at both ends.",
        status.completed, status.total
    );
    if has("Trip underway") || has("Delivery underway") {
        return Some(tip(
            "Trip underway",
            format!("Keep the clock running until arrival. {rule}"),
            NextStep::Run,
        ));
    }
    if has("Waiting for a shift")
        && let Some(next) = sim.opening_trip(status)
    {
        return Some(trip(next, &rule));
    }
    let advice = match *reason {
        "Needs workers" => "Check that workers can get here from a home and back.",
        "Waiting for a gap" => "Check for a queue outside the driveway.",
        "Waiting for a job or visit" => "Check the route to a job or shop.",
        "Waiting for a shift" => "Check the worker’s shift and let the clock run.",
        _ => "Inspect the building to see which trip it needs.",
    };
    Some(tip(
        *reason,
        format!("{reason}. {advice} {rule}"),
        NextStep::Inspect { x: at.x, y: at.y },
    ))
}

// Teach a useful first route before working through the rest of the deck.
fn start_town(sim: &Sim, status: &MissionStatus) -> Option<Objective> {
    if sim.one_way_roads().is_empty() {
        return Some(tip(
            "Draw your first street",
            "Draw a two-way street. Tap each end, then tap Done.",
            NextStep::Road,
        ));
    }
    let plots = sim.buildings();
    let plots = plots.as_chunks::<6>().0;
    let has = |model: Model| plots.iter().any(|p| p[3] as usize == model.index());
    let cards = sim.deck_counts();
    for (model, needed) in [
        (Model::SmallResidential, !has(Model::SmallResidential)),
        (
            Model::SmallCommercial,
            plots
                .iter()
                .all(|p| sim_wasm::model_kind(p[3] as usize) == 0),
        ),
        (
            Model::Farm,
            has(Model::SmallCommercial) && !has(Model::Farm),
        ),
    ] {
        if needed && cards[model.index()] > 0 {
            return Some(place(model));
        }
    }
    if !status.all_placed || status.challenge.as_ref().is_none_or(|c| c.done) {
        return None;
    }
    if sim.town_summary().workers == 0 {
        return Some(tip(
            "Waiting for workers",
            "Run the clock so residents can take jobs. A drive to work across a junction counts on arrival.",
            NextStep::Run,
        ));
    }
    if let Some(next) = sim.opening_trip(status) {
        return Some(trip(
            next,
            "A drive to work across a junction counts on arrival.",
        ));
    }
    let id = sim.block_commuter();
    Some(if id.is_empty() {
        tip(
            "Add a side street",
            "Build a side street between homes and jobs. Let a worker drive across the junction.",
            NextStep::Road,
        )
    } else {
        tip(
            "Follow a commuter",
            "Let the clock run. Follow a worker across the junction.",
            NextStep::Resident { id },
        )
    })
}

pub(super) fn objective(
    sim: &Sim,
    status: &MissionStatus,
    worst: Option<&JunctionDelay>,
) -> Objective {
    let opening = status.level == 1;
    let challenge = status.challenge.as_ref().filter(|c| !c.done);
    let name = if opening {
        sim.scenario_name()
    } else {
        String::new()
    };
    if !name.is_empty()
        && status.all_placed
        && let Some(goal) = challenge
    {
        return scenario(sim, &name, status, &goal.tally);
    }
    if let Some((_, _, at)) = status.waiting.iter().find(|row| row.0 == "No route") {
        return tip(
            "Fix a missing route",
            "No route. Inspect the blocked trip and check one-way arrows.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if opening
        && name.is_empty()
        && let Some(step) = start_town(sim, status)
    {
        return step;
    }
    if !status.all_placed
        && let Some(index) = sim.deck_counts().iter().position(|&n| n > 0)
    {
        let mut step = place(Model::ALL[index]);
        if status.level == 2 {
            step.text
                .push_str(" Each new building needs a completed trip.");
        }
        return step;
    }
    if status.level <= 2
        && let Some(step) = waiting(sim, status)
    {
        return step;
    }
    if let Some(at) = status.inactive_building {
        return tip(
            "Check a waiting building",
            "Check which trip this building is waiting for.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if !status.measured || !status.all_new_active {
        return tip(
            "Let trips finish",
            "Let the clock run until trips are measured.",
            NextStep::Run,
        );
    }
    if status.level == 3
        && let Some(goal) = challenge
    {
        return tip(
            "Supply the shops",
            format!(
                "{}. {} supplied. Check Logistics for delayed links. Each shop needs recent deliveries of every product it orders.",
                goal.goal, goal.tally
            ),
            NextStep::Logistics,
        );
    }
    if status.level == 4 && challenge.is_some() {
        return congestion(status.level, challenge, worst);
    }
    if status.traffic_flow < status.target_flow {
        if status.level > 2 {
            return congestion(status.level, None, worst);
        }
        if let Some(worst) = worst {
            return delay(worst);
        }
    }
    if status.satisfaction < status.target_satisfaction
        && let Some(step) = status
            .penalties
            .iter()
            .find_map(|loss| satisfaction(status.level, loss))
    {
        return step;
    }
    if let Some(challenge) = challenge {
        if status.level == 2 {
            if challenge.tally == "Pending" {
                return tip(
                    "Results at midnight",
                    "Run the clock through midnight. At least 40% of workers must arrive on time in a day.",
                    NextStep::Run,
                );
            }
            return tip(
                "Check late shifts",
                format!(
                    "On time: {}. Check routes to work for delays. Aim for 40% by midnight.",
                    challenge.tally
                ),
                NextStep::Access,
            );
        }
        return tip(challenge.goal, challenge.goal, NextStep::Access);
    }
    if status.traffic_flow < status.target_flow {
        return tip(
            "Add another route",
            "Try a second route to improve traffic flow.",
            NextStep::Road,
        );
    }
    if status.satisfaction < status.target_satisfaction {
        return tip(
            "Check trip access",
            "Check trip access to improve satisfaction.",
            NextStep::Access,
        );
    }
    tip(
        "Keep traffic moving",
        "Keep the goals met while the clock runs to level up.",
        NextStep::Wait,
    )
}

#[cfg(test)]
mod tests;
