use super::*;
use crate::{BusEdit, classic_town};

#[test]
fn the_last_period_runs_past_midnight() {
    let starts = [6, 10, 16, 20];
    assert_eq!(period_at(&starts, 3), 3);
    assert_eq!(period_at(&starts, 6), 0);
    assert_eq!(period_at(&starts, 15), 1);
    assert_eq!(period_at(&starts, 23), 3);
    assert_eq!(period_at(&[0], 12), 0);
    assert_eq!(period_names(5)[3], "Late");
    assert_eq!(period_names(2), ["Period 1", "Period 2"]);
}

#[test]
fn demand_is_an_estimate_until_the_line_carries_people() {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let mut draft = BusProposal {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![6, 2, 10, 1, 16, 2, 20, 0],
        interval: 10,
    };
    let said = game.bus_demand(draft.clone()).unwrap();
    assert_eq!((said.hours.len(), said.readings.len()), (24, 24));
    assert_eq!(said.legend, "Estimated shift starts and ends within reach");
    assert_eq!(said.names, ["Morning", "Daytime", "Evening", "Night"]);
    assert_eq!(
        said.readings[8],
        format!("08:00 · {} shifts · Morning", said.hours[8])
    );
    let nobody = said.hours.iter().all(|&n| n == 0);
    assert_eq!(said.nobody.is_empty(), !nobody);
    let clock = game.advance(0).clock;
    let hour: u32 = clock[clock.len() - 5..][..2].parse().unwrap();
    assert_eq!(said.current as usize, period_at(&[6, 10, 16, 20], hour));

    draft.periods = vec![10, 1, 6, 1];
    assert!(game.bus_demand(draft).is_none());
}

#[test]
fn measured_hours_tell_how_full_the_bus_was() {
    let mut hourly = vec![[0; 3]; 24];
    hourly[8] = [5, 2, 9];
    let quiet = Day {
        hourly: vec![[1, 0, 1]; 24],
    };
    let days = [Day { hourly }, quiet];
    let said = describe(&days, 12, vec![7; 24], &[0], 9);
    assert_eq!(said.legend, "Boardings + missed trips · 2 days");
    assert_eq!((said.hours[7], said.hours[8]), (1, 8));
    assert_eq!(
        said.readings[8],
        "08:00 · 8 trips · Peak load 75% · All day"
    );
    assert_eq!(said.nobody, "");
    let none = describe(&[], 1, vec![0; 24], &[6, 16, 20], 17);
    assert_eq!(none.nobody, "No commuters in reach yet");
    assert_eq!(none.current, 1);
}

#[test]
fn a_new_line_takes_the_next_number_and_a_free_colour() {
    let game = classic_town(Some("river".into())).unwrap();
    game.0.lock().unwrap().sim.set_free_build(true);
    let first = game.new_bus_label(0);
    assert_eq!((first.name.as_str(), first.colour), ("Line 1", 0));
    game.change_bus(BusEdit::Service {
        id: 0,
        stops: vec![130., 360., 130., 460.],
        periods: vec![0, 1],
        interval: 10,
    });
    let name = "A name that is as long as it gets";
    game.change_bus(BusEdit::Label {
        id: 1,
        name: name[..32].into(),
        colour: 1,
    });
    let second = game.new_bus_label(0);
    assert_eq!((second.name.as_str(), second.colour), ("Line 2", 0));
    let copy = game.new_bus_label(1);
    assert_eq!(copy.name, "Copy of A name that is as long a");
    assert_eq!(copy.colour, 0);
}
