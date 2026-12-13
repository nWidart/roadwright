use super::*;

#[test]
fn periods_wrap_at_midnight_and_only_scheduled_buses_cost_money() {
    let mut world = World::new(street());
    let mut town = Town::new();
    world.budget_mut().set_free(false);
    let cash = world.budget().money();
    let hours = vec![[6, 2], [10, 1], [16, 3], [20, 0]];
    let id = town
        .set_service(&mut world, 0, route(), hours.clone(), 5)
        .unwrap();
    assert_eq!(cash - world.budget().money(), 2400);
    assert_eq!(town.bus_finances(&world)["running"], 2);
    for hour in 6..30 {
        let expected = match hour % 24 {
            6..10 => 2,
            10..16 => 1,
            16..20 => 3,
            _ => 0,
        };
        assert_eq!(town.lines[0].scheduled(world.tick()), expected);
        if expected == 0 {
            assert!(town.bus_arrivals(&world, 1).is_empty());
        }
        for _ in 0..ticks(HOUR) {
            town.step(&mut world);
        }
        if hour == 22 {
            (world, town) = load(&save(&world, &town)).unwrap();
            assert_eq!(town.lines[0].schedule.periods, hours);
        }
    }
    assert_eq!(town.bus_finances(&world)["running"], 2);
    assert_eq!(
        cash - world.budget().money(),
        2400 + 65 - crate::budget::FLOOR as i32
    );
    assert_eq!(town.bus_history(&world, id)[0]["costs"], 65);
}

#[test]
fn invalid_or_unaffordable_periods_do_not_change_the_line() {
    let (mut world, mut town, ..) = commute();
    let id = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    world.budget_mut().set_free(false);
    world.budget_mut().add(-crate::budget::START);
    let before = save(&world, &town);
    for periods in [
        vec![],
        vec![[0, 1], [6, 2]],
        vec![[6, 1], [6, 1], [12, 1]],
        vec![[0, 1], [6, 1], [24, 1]],
        vec![[0, 0], [6, 0], [12, 0]],
        vec![[0, 2], [6, 7], [12, 0]],
        vec![[0, 2], [6, 3], [12, 0]],
    ] {
        assert!(
            town.set_service(&mut world, id, route(), periods, 10)
                .is_err()
        );
        assert_eq!(before, save(&world, &town));
    }
}

#[test]
fn winding_down_finishes_a_ride_and_closes_the_line_to_new_trips() {
    let (mut world, mut town, who, home, work) = commute();
    let id = town.set_line(&mut world, 0, route(), 4, 5).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    assert_eq!(town.lines[0].boarded, 1);
    town.set_service(&mut world, id, route(), vec![[0, 0], [19, 4], [22, 1]], 5)
        .unwrap();
    assert!(town.bus_arrivals(&world, 1).is_empty());
    assert_eq!(town.bus_demand_at(world.tick())[2], 0);
    for _ in 0..ticks(60.) {
        town.step(&mut world);
    }
    assert_eq!(town.lines[0].completed, 1);
    assert_eq!(town.lines[0].boarded, 1);
    assert!(town.lines[0].buses.iter().all(|b| b.vehicle.is_none()));
    assert_eq!(
        town.bus_history(&world, id)[0]["hourly"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h[0].as_u64().unwrap())
            .sum::<u64>(),
        1
    );
}

#[test]
fn frequency_uses_the_current_period_and_respects_the_departure_limit() {
    let (mut world, mut town, ..) = commute();
    town.set_service(&mut world, 0, route(), vec![[6, 1], [10, 3], [16, 6]], 10)
        .unwrap();
    let line = &town.lines[0];
    assert_eq!(line.spacing(&[24., 24.], 0), 48.);
    assert_eq!(line.spacing(&[24., 24.], 400), 16.);
    assert_eq!(line.spacing(&[24., 24.], 1000), 10.);
}

#[test]
fn stops_do_not_advertise_a_pickup_after_the_end_of_service() {
    let (mut world, mut town, ..) = commute();
    town.set_service(&mut world, 0, route(), vec![[6, 2], [7, 0], [20, 0]], 5)
        .unwrap();
    assert!(!town.bus_arrivals(&world, 1).is_empty());
    assert!(town.bus_arrivals(&world, 3).is_empty());
}

#[test]
fn moving_a_bus_only_changes_peak_service_and_preserves_a_valid_save() {
    let (mut world, mut town, ..) = commute();
    let a = town
        .set_service(&mut world, 0, route(), vec![[6, 3], [10, 1], [20, 0]], 5)
        .unwrap();
    let b = town
        .set_service(&mut world, 0, route(), vec![[6, 0], [10, 1], [20, 2]], 5)
        .unwrap();
    assert!(town.move_bus(&mut world, a, b));
    let (_, town) = load(&save(&world, &town)).unwrap();
    assert_eq!(town.lines[0].schedule.periods, [[6, 2], [10, 1], [20, 0]]);
    assert_eq!(town.lines[1].schedule.periods, [[6, 0], [10, 1], [20, 3]]);
}
