use super::*;
use crate::town::logistics::{DeliveryHealth, Order};
use crate::world::plan::Plan;

fn market(change: bool) -> (World, Town, Entity, Entity, Entity) {
    served_market(change, false)
}

fn served_market(change: bool, separate: bool) -> (World, Town, Entity, Entity, Entity) {
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(420., 0.);
    graph.add_road(a, b, 13.);
    let y = if separate {
        let a = graph.add_node(0., 32.);
        let b = graph.add_node(90., 32.);
        graph.add_road(a, b, 13.);
        44.
    } else {
        12.
    };
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., y, Model::SmallResidential);
    let shop = put(&mut town, &graph, 380., -12., Model::SmallCommercial);
    town.move_in(&graph, home, 0);
    let who = town.residents(home)[0];
    // Isolate this household's trips from new hires and moving neighbours.
    for id in [home, shop] {
        let b = town.entities.query_one_mut::<&mut Building>(id).unwrap();
        b.taken = b.places;
    }
    town.freight
        .inbound
        .insert(Order(shop, None), DeliveryHealth::default());
    town.set_areas(r#"[{"id":1,"name":"Market","parent":0,"market":1,"cells":[[15,-1]]}]"#)
        .unwrap();
    town.set_deck_enabled(true);
    town.level = 2;
    town.set_generated_play(true);
    let p = town.entities.query_one_mut::<&mut Person>(who).unwrap();
    p.name = 8;
    p.wake_at = 0;
    let mut world = World::new(graph);
    let [start, hub, end] = [40., 210., 380.].map(|x| Vec2::new(x, 0.));
    if change {
        town.set_line(&mut world, 0, vec![start, hub], 6, 5)
            .unwrap();
        town.set_line(&mut world, 0, vec![end, hub], 6, 5).unwrap();
    } else {
        town.set_line(&mut world, 0, vec![start, end], 6, 5)
            .unwrap();
    }
    world.budget_mut().set_free(false);
    (world, town, who, home, shop)
}

#[test]
fn supplied_market_by_bus_and_back_counts_one_admission_and_two_fares() {
    for change in [false, true] {
        let (mut world, mut town, who, home, shop) = market(change);
        assert!(town.walk_time(world.graph(), home, shop).is_none());
        assert_eq!(
            town.outing_destination(&world, who, home, false),
            Some(shop)
        );
        town.wake(&mut world, who, 0, &mut Plan::Local);
        assert!(matches!(
            town.entities.get::<&Person>(who).unwrap().place,
            Place::Bus(_)
        ));
        let mut reloaded = [false; 3];
        for _ in 0..ticks(170.) {
            town.step(&mut world);
            let place = town.entities.get::<&Person>(who).unwrap().place.clone();
            let phase = match place {
                Place::Bus(r) if r.to == home && r.bus.is_some() => 2,
                Place::Bus(r) if matches!(r.transfer, Transfer::Onward) && r.bus.is_none() => 1,
                Place::Bus(r) if r.bus.is_some() => 0,
                Place::At(at) if at == home => break,
                _ => continue,
            };
            if !reloaded[phase] {
                let bytes = save(&world, &town);
                (world, town) = load(&bytes).unwrap();
                town.set_generated_play(true);
                assert_eq!(save(&world, &town), bytes);
                reloaded[phase] = true;
            }
        }
        assert_eq!(reloaded, [true, change, true]);
        assert!(town.entities.get::<&Person>(who).unwrap().at_home());
        let report = town.area_report(world.tick());
        assert_eq!(report["visits"].as_array().unwrap().len(), 1);
        assert_eq!(report["busVisits"], report["visits"]);
        assert_eq!(report["arrivals"], serde_json::json!([]));
        assert_eq!(town.drives, 0.);
        assert!(town.commutes.is_empty());
        assert_eq!(town.lines.iter().map(|l| l.completed).sum::<u32>(), 2);
        for line in &town.lines {
            let history = town.bus_history(&world, line.id);
            assert_eq!(history[0]["boarded"], 2);
            assert_eq!(history[0]["shopping"], 2);
            assert_eq!(history[0]["connections"], u32::from(change));
            assert_eq!(history[0]["funding"], 0);
        }
        let money = town.bus_finances(&world);
        assert_eq!(money["today"]["fares"], 6);
        assert_eq!(money["today"]["funding"], 0);
    }
}

#[test]
fn shopping_is_scoped_and_a_transfer_needs_service_at_the_change() {
    let (mut world, mut town, who, home, shop) = market(true);
    town.set_generated_play(false);
    assert!(!town.try_bus(&world, who, home, shop));
    town.set_generated_play(true);
    let stops = town.lines[1].stops.clone();
    town.set_service(&mut world, 2, stops, vec![[6, 6], [7, 0], [22, 1]], 5)
        .unwrap();
    assert!(!town.try_bus(&world, who, home, shop));
    let stops = town.lines[0].stops.clone();
    town.set_service(&mut world, 1, stops, vec![[6, 6], [7, 0], [22, 1]], 5)
        .unwrap();
    assert!(!town.try_bus(&world, who, shop, home));
}

#[test]
fn a_shop_that_fills_en_route_gets_no_visit_but_the_rider_returns() {
    let (mut world, mut town, who, home, shop) = market(false);
    assert!(town.try_bus(&world, who, home, shop));
    let mut guest = (*town.entities.get::<&Person>(who).unwrap()).clone();
    guest.place = Place::At(shop);
    for _ in 0..town.building(shop).unwrap().model.spec().shoppers {
        town.entities.spawn((guest.clone(),));
    }
    for _ in 0..ticks(165.) {
        town.step(&mut world);
        if town.entities.get::<&Person>(who).unwrap().at_home() {
            break;
        }
    }
    assert_eq!(town.lines[0].completed, 2);
    assert!(town.visits.is_empty());
    assert_eq!(town.bus_finances(&world)["today"]["funding"], 0);
}

#[test]
fn a_missed_connection_or_withdrawal_replans_without_commute_credit() {
    for withdraw in [false, true] {
        let (mut world, mut town, who, home, shop) = market(true);
        assert!(town.try_bus(&world, who, home, shop));
        let mut changed = false;
        for _ in 0..ticks(170.) {
            town.step(&mut world);
            assert!(town.bus_starts.is_empty());
            if !changed
                && matches!(town.entities.get::<&Person>(who).unwrap().place,
                Place::Bus(r) if matches!(r.transfer, Transfer::Onward) && r.bus.is_none())
            {
                if withdraw {
                    assert!(town.remove_line(&mut world, 2));
                } else {
                    let stops = town.lines[1].stops.clone();
                    town.set_service(&mut world, 2, stops, vec![[0, 0], [21, 6], [23, 0]], 5)
                        .unwrap();
                }
                (world, town) = load(&save(&world, &town)).unwrap();
                town.set_generated_play(true);
                changed = true;
            }
            if changed && town.entities.get::<&Person>(who).unwrap().at_home() {
                break;
            }
        }
        assert!(changed && town.entities.get::<&Person>(who).unwrap().at_home());
        assert_eq!(town.visits.len(), 1);
        assert_eq!(
            town.area_report(world.tick())["busVisits"],
            serde_json::json!([])
        );
        assert_eq!(town.lines.iter().map(|l| l.completed).sum::<u32>(), 0);
        if !withdraw {
            assert_eq!(town.bus_history(&world, 2)[0]["missedConnections"], 1);
        }
        assert_eq!(town.bus_finances(&world)["today"]["funding"], 0);
        assert_eq!(town.bus_finances(&world)["today"]["fares"], 3);
    }
}

#[test]
fn work_via_market_preserves_commute_evidence_and_respects_the_next_shift() {
    use crate::town::letters::{Letter, Subject};
    let (mut world, mut town, who, home, shop) = market(false);
    town.set_deck_enabled(false);
    let work = put(&mut town, world.graph(), 40., -12., Model::SmallOffice);
    town.set_deck_enabled(true);
    let p = town.entities.query_one_mut::<&mut Person>(who).unwrap();
    p.work = Some(work);
    p.place = Place::At(work);
    p.shift = clock(0) + HOUR;
    p.fun = 1.;
    p.commute = 2.5;
    town.bus_returns.insert(who, work);
    assert_eq!(town.outing_destination(&world, who, work, false), None);
    town.entities
        .query_one_mut::<&mut Person>(who)
        .unwrap()
        .shift = 5. * HOUR;
    town.letters.push(Letter {
        subject: Subject::Commute,
        writer: who,
        times: 3.,
        seconds: 90.,
        latest: 90.,
        at_the_drive: false,
        quick: 1,
    });
    town.wake(&mut world, who, 0, &mut Plan::Local);
    assert!(
        matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.to == shop)
    );
    for _ in 0..ticks(170.) {
        town.step(&mut world);
        if town.entities.get::<&Person>(who).unwrap().at_home() {
            break;
        }
    }
    let p = town.entities.get::<&Person>(who).unwrap();
    assert!(p.at_home() && p.home == home);
    assert_eq!(p.commute, 2.5);
    assert!(p.mark_on(1).is_none());
    assert_eq!(town.visits.len(), 1);
    assert!(town.commutes.is_empty() && town.feedback.work.is_empty());
    assert!(!town.bus_returns.contains_key(&who));
    assert_eq!(town.letters[0].quick, 1);
    assert_eq!(town.bus_finances(&world)["today"]["funding"], 0);
    assert_eq!(town.bus_finances(&world)["today"]["fares"], 6);
}

#[test]
fn mixed_peak_boarding_keeps_queue_order_when_the_bus_fills() {
    let (mut world, mut town, who, home, shop) = market(false);
    // Compare the same departure with sixteen workers, then with one earlier shopper.
    town.entities
        .query_one_mut::<&mut Person>(who)
        .unwrap()
        .work = Some(shop);
    assert!(town.try_bus(&world, who, home, shop));
    let worker = (*town.entities.get::<&Person>(who).unwrap()).clone();
    for _ in 1..SEATS {
        town.entities.spawn((worker.clone(),));
    }
    let (mut base, mut control) = load(&save(&world, &town)).unwrap();
    control.set_generated_play(true);
    let guest = town.entities.spawn((worker,));
    town.entities
        .query_one_mut::<&mut Person>(guest)
        .unwrap()
        .work = None;
    assert!(town.try_bus(&world, guest, home, shop));
    if let Place::Bus(r) = &mut town
        .entities
        .query_one_mut::<&mut Person>(guest)
        .unwrap()
        .place
    {
        r.ready = 0;
    }
    for (world, town, shopping) in [(&mut base, &mut control, 0), (&mut world, &mut town, 1)] {
        for _ in 0..ticks(4.) {
            world.step();
        }
        town.dispatch_buses(world);
        let history = town.bus_history(world, 1);
        assert_eq!(history[0]["left"], shopping);
        assert_eq!(history[0]["shopping"], shopping);
        assert_eq!(history[0]["boarded"], SEATS);
        assert_eq!(history[0]["fares"], 48);
        assert_eq!(history[0]["funding"], 0);
        assert_eq!(
            town.entities
                .query::<&Person>()
                .iter()
                .filter(|p| p.work.is_some() && matches!(p.place, Place::Bus(r) if r.bus.is_some()))
                .count(),
            SEATS - shopping
        );
    }
}

#[test]
fn disconnected_doors_need_a_return_service_and_have_a_safe_fallback() {
    // The stop is across a short gap from the home. Only the bus reaches the market.
    let (mut world, mut town, who, home, shop) = served_market(false, true);
    let stops = town.lines[0].stops.clone();
    town.set_service(
        &mut world,
        1,
        stops.clone(),
        vec![[6, 6], [10, 0], [22, 1]],
        5,
    )
    .unwrap();
    assert_eq!(town.outing_destination(&world, who, home, false), None);
    assert_eq!(town.outing_destination(&world, who, home, true), None);
    town.set_line(&mut world, 1, stops, 6, 5).unwrap();
    assert_eq!(
        town.outing_destination(&world, who, home, false),
        Some(shop)
    );
    assert!(town.try_bus(&world, who, home, shop));
    for _ in 0..ticks(120.) {
        town.step(&mut world);
        if matches!(town.entities.get::<&Person>(who).unwrap().place, Place::Bus(r) if r.to == home && r.bus.is_some())
        {
            break;
        }
    }
    assert_eq!(town.lines[0].boarded, 2);
    assert_eq!(town.bus_history(&world, 1)[0]["cars"], 0);
    assert!(town.remove_line(&mut world, 1));
    (world, town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    for _ in 0..ticks(5.) {
        town.step(&mut world);
    }
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    assert_eq!(town.visits.len(), 1);
    assert_eq!(town.drives, 0.);
}

#[test]
fn version_28_keeps_an_active_commute_a_service_day_and_a_visit() {
    use crate::save::{Saved, tests::as_version};
    let (mut world, mut town, who, home, work) = commute();
    town.set_generated_play(true);
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    town.step(&mut world);
    town.visits.push_back(areas::Visit {
        tick: 0,
        home: Vec2::new(5., 7.),
        shop: Vec2::new(90., 110.),
        bus: false,
    });
    let mut bytes = save(&world, &town);
    town.strip_production(&world, &mut bytes);
    // Each new field is a single zero byte at the end of its record here.
    let mut remove = |record: &dyn Fn(&mut Vec<u8>)| {
        let mut data = vec![];
        record(&mut data);
        let start = bytes.windows(data.len()).position(|w| w == data).unwrap();
        assert_eq!(bytes.remove(start + data.len() - 1), 0);
    };
    remove(&|data| town.entities.get::<&Person>(who).unwrap().place.write(data));
    let day = town.lines[0].history.today(world.tick());
    remove(&|data| day.write(data));
    remove(&|data| town.visits.write(data));
    let (loaded, old) = load(&as_version(&bytes, 28)).unwrap();
    assert_eq!(save(&loaded, &old), save(&world, &town));
}

#[test]
fn an_open_job_cannot_turn_a_shopper_into_a_commuter_mid_trip() {
    let (mut world, mut town, who, home, shop) = market(false);
    assert!(town.try_bus(&world, who, home, shop));
    town.entities
        .query_one_mut::<&mut Building>(shop)
        .unwrap()
        .taken -= 1;
    for _ in 0..ticks(160.) {
        town.step(&mut world);
        assert!(town.entities.get::<&Person>(who).unwrap().work.is_none());
        if town.entities.get::<&Person>(who).unwrap().at_home() {
            break;
        }
    }
    assert_eq!(town.visits.len(), 1);
    assert_eq!(town.lines[0].completed, 2);
    assert_eq!(town.bus_finances(&world)["today"]["funding"], 0);
    town.hire(world.graph(), world.tick());
    assert_eq!(town.entities.get::<&Person>(who).unwrap().work, Some(shop));
}

#[test]
fn a_market_demolished_mid_ride_does_not_count_as_an_arrival() {
    let (mut world, mut town, who, home, shop) = market(false);
    assert!(town.try_bus(&world, who, home, shop));
    for _ in 0..ticks(45.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    assert_eq!(town.lines[0].boarded, 1);
    town.pull_down(world.graph(), shop, world.tick());
    (world, town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    for _ in 0..ticks(65.) {
        town.step(&mut world);
    }
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    assert!(town.visits.is_empty());
    assert_eq!(town.lines[0].completed, 0);
    assert_eq!(town.bus_finances(&world)["today"]["funding"], 0);
}

#[test]
fn the_worker_and_page_agree_through_a_shopping_transfer_and_return() {
    let (mut world, mut town, who, home, shop) = market(true);
    assert!(town.try_bus(&world, who, home, shop));
    let (mut copy, mut worker) = load(&save(&world, &town)).unwrap();
    worker.set_generated_play(true);
    for _ in 0..ticks(170.) {
        let choices = worker.plan_step(&mut copy);
        assert!(town.follow_step(&mut world, &choices));
        if town.entities.get::<&Person>(who).unwrap().at_home() {
            break;
        }
    }
    assert_eq!(town.visits.len(), 1);
    assert!(town.entities.get::<&Person>(who).unwrap().at_home());
    assert_eq!(save(&world, &town), save(&copy, &worker));
    #[cfg(feature = "replay")]
    {
        assert_eq!(town.replay.journeys, 2);
        assert_eq!(town.replay.shoppers, 1);
        assert_eq!(town.replay.work_arrivals, 0);
    }
}

#[test]
fn the_planner_can_offer_a_bus_only_market_but_not_a_job_with_no_drive() {
    let (world, mut town, _, _, shop) = served_market(false, true);
    town.set_areas("[]").unwrap();
    assert!(
        town.planning_report(&world)["plan"]
            .as_str()
            .unwrap()
            .contains("Food market")
    );
    town.freight.inbound.clear();
    town.entities
        .query_one_mut::<&mut Building>(shop)
        .unwrap()
        .taken = 0;
    assert!(town.planning_report(&world)["plan"].is_null());
}
