//! Keep routing, purchases and validation in the same editor as the web game.
use crate::{Game, valid_point};

mod picking;
mod planning;
mod report;
mod service;
mod status;
pub use planning::{BusDraftNotes, BusProposal, CoverageChange, PeriodNotes};
pub use report::{BusFigure, BusMoney, BusReport, BusReportDay, StopPressure};
pub use service::{BusHour, BusMove, BusPeriodSteps, BusSchedule, BusTarget, NewBusLine};
pub(crate) use status::stop_board;
pub use status::{
    BusArrivalNotes, BusLineNotes, BusLinePage, BusQueue, BusStopBoard, BusStopNotes, IdleLine,
};

#[derive(uniffi::Enum)]
pub enum BusEdit {
    Place {
        x: f32,
        y: f32,
    },
    RenameStop {
        id: u32,
        name: String,
    },
    RemoveStop {
        id: u32,
    },
    Service {
        id: u32,
        stops: Vec<f32>,
        periods: Vec<u8>,
        interval: u32,
    },
    Label {
        id: u32,
        name: String,
        colour: u8,
    },
    Pause {
        id: u32,
        paused: bool,
    },
    Transfer {
        from: u32,
        to: u32,
    },
    RemoveLine {
        id: u32,
    },
}

#[derive(uniffi::Record)]
pub struct BusResult {
    pub id: u32,
    pub problem: String,
}

fn valid_stops(stops: &[f32]) -> bool {
    stops.len().is_multiple_of(2) && stops.len() <= 32 && stops.iter().all(|v| v.abs() < 1_000_000.)
}

#[uniffi::export]
impl Game {
    pub fn bus_lines(&self) -> String {
        self.0.lock().unwrap().sim.bus_lines()
    }
    pub fn bus_stops(&self) -> String {
        self.0.lock().unwrap().sim.bus_stops()
    }
    pub fn bus_finances(&self) -> String {
        self.0.lock().unwrap().sim.bus_finances()
    }
    pub fn bus_paths(&self, id: u32) -> String {
        let state = self.0.lock().unwrap();
        state.sim.bus_paths_for_view(id, state.orbit_enabled)
    }
    pub fn bus_arrivals(&self, id: u32) -> String {
        self.0.lock().unwrap().sim.bus_arrivals(id)
    }
    pub fn bus_history(&self, id: u32) -> String {
        self.0.lock().unwrap().sim.bus_history(id)
    }
    pub fn bus_target(&self, x: f32, y: f32, reach: f32) -> Vec<f32> {
        if !valid_point(x, y, reach) {
            return vec![];
        }
        self.0.lock().unwrap().sim.bus_stop(x, y, reach)
    }
    pub fn bus_plan(&self, stops: Vec<f32>, id: u32) -> Option<String> {
        valid_stops(&stops).then(|| {
            let state = self.0.lock().unwrap();
            state.sim.bus_plan_for_view(&stops, id, state.orbit_enabled)
        })
    }
    pub fn change_bus(&self, edit: BusEdit) -> BusResult {
        use BusEdit::*;
        let mut state = self.0.lock().unwrap();
        let sim = state.edit();
        let changed = |ok: bool, id: u32, msg: &str| ok.then_some(id).ok_or_else(|| msg.to_owned());
        let result = match edit {
            Place { x, y } if valid_point(x, y, 1.) => sim.try_place_bus_stop(x, y),
            Service {
                id,
                stops,
                periods,
                interval,
            } if valid_stops(&stops) => sim.try_set_bus_service(id, &stops, &periods, interval),
            Place { .. } | Service { .. } => Err("Choose up to 16 stops on streets.".into()),
            RenameStop { id, name } => {
                changed(sim.rename_bus_stop(id, &name), id, "Stop no longer exists.")
            }
            RemoveStop { id } => changed(
                sim.remove_bus_stop(id),
                id,
                "Remove this stop from its lines first.",
            ),
            Label { id, name, colour } => changed(
                sim.label_bus_line(id, &name, colour),
                id,
                "Line no longer exists.",
            ),
            Pause { id, paused } => changed(
                sim.pause_bus_line(id, paused),
                id,
                "Check the budget and available fleet.",
            ),
            Transfer { from, to } => changed(
                sim.move_bus(from, to),
                to,
                "Choose two active lines with an empty bus to spare.",
            ),
            RemoveLine { id } => changed(sim.remove_bus_line(id), id, "Line no longer exists."),
        };
        match result {
            Ok(id) => {
                state.cancel();
                BusResult {
                    id,
                    problem: String::new(),
                }
            }
            Err(problem) => BusResult { id: 0, problem },
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn rejected_service_keeps_the_old_line_and_budget() {
        let game = classic_town(Some("river".into())).unwrap();
        let stops = vec![130., 360., 130., 460.];
        assert_eq!(game.bus_target(132., 360., 8.), stops[..2]);
        assert!(game.bus_target(f32::NAN, 1., 8.).is_empty());
        let line = game.change_bus(BusEdit::Service {
            id: 0,
            stops: stops.clone(),
            periods: vec![0, 1],
            interval: 10,
        });
        assert_eq!(line.id, 1, "{}", line.problem);
        let before = game.save();
        for periods in [vec![0], vec![0, 0], vec![0, 6], vec![0, 2, 8, 1]] {
            let result = game.change_bus(BusEdit::Service {
                id: 1,
                stops: stops.clone(),
                periods,
                interval: 10,
            });
            assert!(!result.problem.is_empty());
            assert_eq!(game.save(), before);
        }
        assert!(
            !game
                .change_bus(BusEdit::RemoveStop { id: 1 })
                .problem
                .is_empty()
        );
        assert_eq!(game.save(), before);
        let copy = restore(before).unwrap();
        assert_eq!(game.bus_lines(), copy.bus_lines());
        assert_eq!(game.bus_paths(1), copy.bus_paths(1));
        assert!(
            copy.change_bus(BusEdit::RemoveLine { id: 1 })
                .problem
                .is_empty()
        );
        assert_eq!(copy.bus_lines(), "[]");
        assert_eq!(game.bus_stops(), copy.bus_stops());
    }
}
