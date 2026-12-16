use super::JunctionDelay;
use sim::town::{MissionStatus, Model};
use sim_wasm::Sim;

#[derive(uniffi::Record)]
pub struct Objective {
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
    Wait,
}

fn tip(text: impl Into<String>, action: NextStep) -> Objective {
    Objective {
        text: text.into(),
        action,
    }
}

fn delay(worst: &JunctionDelay) -> Objective {
    tip(
        "Find the busiest delay. Try a second route.",
        NextStep::Locate {
            x: worst.x,
            y: worst.y,
        },
    )
}

fn place(model: Model) -> Objective {
    let text = match model {
        Model::SmallResidential => "Place a home beside the street.".into(),
        Model::SmallCommercial => "Add a shop so residents can work and visit.".into(),
        Model::Farm => "Place a farm on fertile soil. Trucks need a route to the shops.".into(),
        _ => format!(
            "Place a {} beside a road.",
            model.spec().name.to_lowercase()
        ),
    };
    tip(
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
            "Route open. Let the clock run for trips to finish.",
            NextStep::Access,
        );
    }
    let text = match name {
        "river" => "Connect the two banks. A street over water makes a bridge automatically.",
        "freight" => "Link both western streets to the eastern farms. Workers need a way back.",
        "peak" => {
            "Link both housing streets to the northern offices. Try splitting the morning rush."
        }
        _ => "Connect the homes and jobs.",
    };
    tip(text, NextStep::Road)
}

fn start_town(sim: &Sim, needs_blocks: bool, worst: Option<&JunctionDelay>) -> Objective {
    if sim.one_way_roads().is_empty() {
        return tip(
            "Draw a two-way street. Tap each end, then tap Done.",
            NextStep::Road,
        );
    }
    let plots = sim.buildings();
    let plots = plots.as_chunks::<6>().0;
    let find = |model: Model| plots.iter().find(|p| p[3] as usize == model.index());
    let Some(home) = find(Model::SmallResidential) else {
        return place(Model::SmallResidential);
    };
    if plots
        .iter()
        .all(|p| sim_wasm::model_kind(p[3] as usize) == 0)
    {
        return place(Model::SmallCommercial);
    }
    if find(Model::SmallCommercial).is_some() && find(Model::Farm).is_none() {
        return place(Model::Farm);
    }
    if needs_blocks {
        let id = sim.block_commuter();
        return if id.is_empty() {
            tip(
                "Build a side street between homes and jobs. Let a worker drive across the junction.",
                NextStep::Road,
            )
        } else {
            tip(
                "Let the clock run. Follow a worker across the junction.",
                NextStep::Resident { id },
            )
        };
    }
    if let Some(worst) = worst {
        return delay(worst);
    }
    if let Some((id, name)) = sim.first_resident().split_once('|') {
        return tip(
            format!("Meet {name}. Follow their first trip."),
            NextStep::Resident { id: id.into() },
        );
    }
    tip(
        "Waiting for people to move in. Inspect this home.",
        NextStep::Inspect {
            x: home[0],
            y: home[1],
        },
    )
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
            "No route. Inspect the blocked trip and check one-way arrows.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if opening && name.is_empty() {
        return start_town(sim, status.all_placed && challenge.is_some(), worst);
    }
    if !status.all_placed
        && let Some(index) = sim.deck_counts().iter().position(|&n| n > 0)
    {
        return place(Model::ALL[index]);
    }
    if let Some(at) = status.inactive_building {
        return tip(
            "Check which trip this building is waiting for.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if !status.measured || !status.all_new_active {
        return tip(
            "Let the clock run until trips are measured.",
            NextStep::Access,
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
            "Inspect what this building needs to improve satisfaction.",
            NextStep::Inspect { x: at.x, y: at.y },
        );
    }
    if let Some(challenge) = challenge {
        return tip(challenge.goal, NextStep::Access);
    }
    if status.traffic_flow < status.target_flow {
        return tip(
            "Try a second route to improve traffic flow.",
            NextStep::Road,
        );
    }
    if status.satisfaction < status.target_satisfaction {
        return tip(
            "Check trip access to improve satisfaction.",
            NextStep::Access,
        );
    }
    tip(
        "Keep the goals met while the clock runs to level up.",
        NextStep::Wait,
    )
}
