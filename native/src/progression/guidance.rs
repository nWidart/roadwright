use super::JunctionDelay;
use sim::town::{MissionStatus, Model};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct Objective {
    pub hint: String,
    pub text: String,
    pub action: NextStep,
}

#[derive(uniffi::Enum)]
pub enum NextStep {
    Road,
    Place { model: u32 },
    Access,
    Inspect { x: f32, y: f32 },
    Resident { id: String },
    Locate { x: f32, y: f32 },
    Run,
    Wait,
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
            "Find soil for a farm".into(),
            "Place a farm on fertile soil. Trucks need a route to the shops.".into(),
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

fn scenario(sim: &Sim, name: &str) -> Objective {
    // A building can lose its route after its first trip and leave no
    // entry in the waiting list. Check the same live layer as the map.
    if !sim.building_effects().iter().step_by(3).any(|&v| v > 0.) {
        return tip(
            match name {
                "river" => "Let workers cross",
                "freight" => "Let trucks deliver",
                _ => "Let workers commute",
            },
            "Route open. Let the clock run for trips to finish.",
            NextStep::Run,
        );
    }
    let (hint, text) = match name {
        "river" => (
            "Bridge the river",
            "Tap a street end on one bank, then the end across the river. Tap Done to finish the bridge.",
        ),
        "freight" => (
            "Connect the farms",
            "Link both western streets to the eastern farms. Workers need a way back.",
        ),
        "peak" => (
            "Connect the offices",
            "Link both housing streets to the northern offices. Try splitting the morning rush.",
        ),
        _ => ("Connect homes and jobs", "Connect the homes and jobs."),
    };
    tip(hint, text, NextStep::Road)
}

// Teach a useful first route before working through the rest of the deck.
fn start_town(sim: &Sim, needs_blocks: bool) -> Option<Objective> {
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
    if !needs_blocks {
        return None;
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
    let name = sim.scenario_name();
    if opening && !name.is_empty() && status.all_placed && challenge.is_some() {
        return scenario(sim, &name);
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
        && let Some(step) = start_town(sim, status.all_placed && challenge.is_some())
    {
        return step;
    }
    if !status.all_placed
        && let Some(index) = sim.deck_counts().iter().position(|&n| n > 0)
    {
        return place(Model::ALL[index]);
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
    if status.traffic_flow < status.target_flow
        && let Some(worst) = worst
    {
        return delay(worst);
    }
    if status.satisfaction < status.target_satisfaction
        && let Some(at) = status.penalties.iter().find_map(|p| p.focus)
    {
        return tip(
            "Improve satisfaction",
            "Inspect what this building needs to improve satisfaction.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if let Some(challenge) = challenge {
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
