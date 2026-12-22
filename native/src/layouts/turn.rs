use super::{FinishedPlan, LayoutPreview, LayoutRoad, Sim};
use crate::previews::{pieces, priced};
use crate::roads::preview_paths;

pub(super) fn preview(
    sim: &mut Sim,
    id: u64,
    x: f32,
    y: f32,
    reach: f32,
    shape: usize,
) -> Option<LayoutPreview> {
    let trial = sim.checked_turn_lanes(x, y, reach, shape);
    let allowed = trial.note.is_ok();
    let chips = match &trial.note {
        Ok(note) => priced(sim, pieces(note), trial.cost),
        Err(why) => vec![why.replace("Click", "Tap")],
    };
    let finished = FinishedPlan::turn_lanes(sim, &trial, chips);
    let roads = preview_paths(&trial.roads)?
        .into_iter()
        .zip(trial.widths)
        .zip(trial.one_way)
        .map(|((points, width), one_way)| LayoutRoad {
            points,
            width,
            one_way,
            raised: false,
            from_level: 0.,
            to_level: 0.,
        })
        .collect();
    Some(LayoutPreview {
        id,
        allowed,
        note: trial.note.unwrap_or_else(|why| why.replace("Click", "Tap")),
        cost: trial.cost,
        lanes: preview_paths(&trial.lanes)?,
        roads,
        finished,
        ..Default::default()
    })
}
