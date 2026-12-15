use super::super::economy::{BUS_PRICE, DAILY_COST, FARE};
use super::*;

#[test]
fn purchases_are_atomic_and_parked_buses_can_change_lines() {
    let (mut world, mut town, ..) = commute();
    world.budget_mut().set_free(false);
    let cash = world.budget().money();
    world.budget_mut().add(2 * BUS_PRICE - cash);
    let first = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    assert_eq!(world.budget().money(), 0);
    let before = save(&world, &town);
    assert!(town.set_line(&mut world, first, route(), 3, 10).is_err());
    assert!(town.set_line(&mut world, 0, route(), 1, 10).is_err());
    assert_eq!(save(&world, &town), before);
    town.set_line(&mut world, first, route(), 1, 10).unwrap();
    assert_eq!(town.bus_finances(&world)["available"], 1);
    let other = town.set_line(&mut world, 0, route(), 1, 10).unwrap();
    assert!(town.pause_line(&mut world, first, true));
    town.set_line(&mut world, other, route(), 2, 10).unwrap();
    assert!(!town.pause_line(&mut world, first, false));
    assert!(town.lines[0].settings.paused);
    assert!(town.remove_line(&mut world, other));
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    assert!(town.pause_line(&mut world, first, false));
    assert_eq!(town.bus_finances(&world)["owned"], 2);
    assert_eq!(town.bus_finances(&world)["available"], 1);
    assert_eq!(world.budget().money(), 0);
}

#[test]
fn running_cost_tracks_service_time_across_save_pause_and_deletion() {
    let mut world = World::new(street());
    let mut town = Town::new();
    world.budget_mut().set_free(false);
    let id = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    let start = world.budget().money();
    for _ in 0..13 {
        town.step(&mut world);
    }
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    for _ in 13..ticks(DAY / 4.) {
        town.step(&mut world);
    }
    assert_eq!(world.budget().money(), start - DAILY_COST / 2);
    town.pause_line(&mut world, id, true);
    for _ in 0..ticks(5.) {
        town.step(&mut world);
    }
    assert_eq!(world.budget().money(), start - DAILY_COST / 2);
    assert_eq!(town.bus_history(&world, id)[0]["costs"], DAILY_COST / 2);
    town.remove_line(&mut world, id);
    while day(world.tick()) == 1 {
        town.step(&mut world);
    }
    let stats = town.bus_finances(&world);
    assert_eq!(stats["last"]["costs"], DAILY_COST / 2);
    assert_eq!(stats["last"]["purchases"], BUS_PRICE * 2);
    assert_eq!(stats["today"]["costs"], 0);
}

#[test]
fn insolvency_stops_service_but_cannot_trap_the_player() {
    let mut world = World::new(street());
    let mut town = Town::new();
    let id = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    let start = world.budget().money();
    for _ in 0..100 {
        town.step(&mut world);
    }
    assert_eq!(world.budget().money(), start);
    world.budget_mut().set_free(false);
    world.budget_mut().add(-start);
    town.step(&mut world);
    assert_eq!(world.budget().money(), 0);
    assert_eq!(town.bus_lines(&world)[0]["unfunded"], true);
    assert_eq!(town.city_finances(&world)["unfunded"], 1);
    assert!(town.lines[0].settings.paused);
    while day(world.tick()) == 1 {
        town.step(&mut world);
    }
    assert!(world.budget().money() > 0);
    assert!(town.pause_line(&mut world, id, false));
    assert_eq!(town.bus_lines(&world)[0]["unfunded"], false);
    assert_eq!(town.city_finances(&world)["unfunded"], 0);
}

#[test]
fn a_direct_trip_and_a_transfer_each_earn_one_fare() {
    for transfer in [false, true] {
        let (mut world, mut town, who, home, work) =
            if transfer { interchange() } else { commute() };
        if !transfer {
            town.set_line(&mut world, 0, route(), 4, 10).unwrap();
        }
        world.budget_mut().set_free(false);
        let start = world.budget().money();
        assert!(town.try_bus(&world, who, home, work));
        for _ in 0..ticks(140.) {
            town.step(&mut world);
            if town.lines.last().unwrap().completed > 0 {
                break;
            }
        }
        let cash = town.bus_finances(&world);
        assert_eq!(cash["fare"], 3);
        assert_eq!(cash["today"]["fares"], 3);
        let grant = cash["today"]["funding"].as_u64().unwrap() as i32;
        assert!(matches!(grant, 3 | 9));
        assert_eq!(
            world.budget().money(),
            start + 3 + grant - cash["today"]["costs"].as_i64().unwrap() as i32
        );
        for (i, line) in town.lines.iter().enumerate() {
            let stats = &town.bus_history(&world, line.id)[0];
            assert_eq!(stats["fares"], if i == 0 { FARE } else { 0 });
            assert_eq!(
                stats["funding"],
                if transfer { [1, grant - 1][i] } else { grant }
            );
        }
    }
}

#[test]
fn old_fleets_are_owned_and_never_charged_retroactively() {
    let (mut world, mut town, ..) = commute();
    town.set_line(&mut world, 0, route(), 3, 10).unwrap();
    world.budget_mut().set_free(false);
    let (world, town) = load(&earlier_save(&world, &town, 19)).unwrap();
    assert_eq!(world.budget().money(), crate::budget::START);
    assert_eq!(town.bus_finances(&world)["owned"], 3);
    assert_eq!(town.bus_finances(&world)["today"]["purchases"], 0);
}

#[test]
fn moving_a_bus_between_lines_needs_no_cash_and_keeps_both_routes() {
    let (mut world, mut town, ..) = commute();
    let first = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    let second = town.set_line(&mut world, 0, route(), 1, 10).unwrap();
    world.budget_mut().set_free(false);
    world.budget_mut().add(-crate::budget::START);
    assert!(!town.move_bus(&mut world, first, first));
    assert!(!town.move_bus(&mut world, second, first));
    assert!(town.move_bus(&mut world, first, second));
    assert_eq!(town.lines[0].buses.len(), 1);
    assert_eq!(town.lines[1].buses.len(), 2);
    assert!(town.pause_line(&mut world, first, true));
    assert!(!town.move_bus(&mut world, second, first));
    let (world, town) = load(&save(&world, &town)).unwrap();
    assert_eq!(world.budget().money(), 0);
    assert_eq!(town.bus_finances(&world)["owned"], 3);
    assert_eq!(town.bus_finances(&world)["available"], 1);
}

#[test]
fn a_transfer_pays_once_and_the_second_leg_must_run_to_earn_its_share() {
    let (mut world, mut town, who, home, work) = interchange();
    world.budget_mut().set_free(false);
    assert!(town.try_bus(&world, who, home, work));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    assert_eq!(world.budget().accounts.today.fares, 3);
    assert_eq!(world.budget().accounts.today.funding, 0);
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if world.budget().accounts.today.funding > 0 {
            break;
        }
    }
    assert_eq!(world.budget().accounts.today.funding, 1);
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    let second = town.lines[1].id;
    assert!(town.pause_line(&mut world, second, true));
    for _ in 0..ticks(5.) {
        town.step(&mut world);
    }
    assert_eq!(world.budget().accounts.today.fares, 3);
    assert_eq!(world.budget().accounts.today.funding, 1);
}

#[test]
fn timely_funding_rewards_the_whole_journey_and_never_doubles_on_transfer() {
    let payment = super::super::economy::grant;
    assert_eq!(payment(Transfer::Direct, 30., 10.), 9);
    assert_eq!(payment(Transfer::Direct, 30.1, 10.), 3);
    assert_eq!(
        payment(
            Transfer::Change {
                line: 2,
                start: 0,
                end: 1,
                wait: 0
            },
            8.,
            10.
        ),
        1
    );
    assert_eq!(payment(Transfer::Onward, 30., 10.), 8);
    assert_eq!(payment(Transfer::Onward, 31., 10.), 2);
}
