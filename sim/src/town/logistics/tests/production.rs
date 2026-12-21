use super::*;
use crate::save::{load, save};
use crate::town::{Held, Person, Place};

#[test]
fn assigned_workers_at_home_make_nothing() {
    let (mut world, mut town, farm, _) = farm_and_shops(3);
    town.set_generated_play(true);
    run(&mut town, &mut world, 260., |town, _| {
        assert_eq!(town.active_freight_count(), 0)
    });
    let note = town.report(&world, farm).unwrap().stock.unwrap();
    assert!(
        note.contains("0 on site")
            && note.contains("3 assigned")
            && note.contains("Waiting for workers")
    );
    town.set_generated_play(false);
    town.step(&mut world);
    assert_eq!(town.active_freight_count(), 1);
}

#[test]
fn a_partial_load_survives_absence_and_reload() {
    let (mut world, mut town, farm, _) = farm_and_shops(0);
    town.set_generated_play(true);
    let worker = staff(&mut town, &world, farm, 170., 1)[0];
    run(&mut town, &mut world, 15., |town, _| {
        assert_eq!(town.active_freight_count(), 0)
    });
    let work = town.production[&farm];
    assert!(work > 0. && work < 0.5);
    let p = town.entities.query_one_mut::<&mut Person>(worker).unwrap();
    p.held = Some((p.home, Held::NoWay));
    run(&mut town, &mut world, 10., |_, _| {});
    assert_eq!(town.production[&farm], work);
    let p = town.entities.query_one_mut::<&mut Person>(worker).unwrap();
    p.held = None;
    p.place = Place::At(p.home);
    run(&mut town, &mut world, 5., |_, _| {});
    assert_eq!(town.production[&farm], work);
    town.entities
        .query_one_mut::<&mut Person>(worker)
        .unwrap()
        .place = Place::At(farm);
    let (mut other, mut copy) = load(&save(&world, &town)).unwrap();
    copy.set_generated_play(true);
    assert_eq!(copy.production[&farm], work);
    for (t, w) in [(&mut town, &mut world), (&mut copy, &mut other)] {
        run(t, w, 30., |_, _| {});
        assert_eq!(t.active_freight_count() + t.deliveries() as usize, 1);
        run(t, w, 25., |_, _| {});
        let at_end = t.production[&farm];
        run(t, w, 100., |_, _| {});
        assert_eq!(t.production[&farm], at_end);
        assert!(t.staff_on_site().is_empty());
    }
    assert_eq!(save(&world, &town), save(&other, &copy));
}

#[test]
fn shift_and_location_both_matter() {
    let (world, mut town, farm, shops) = farm_and_shops(0);
    let ids = staff(&mut town, &world, farm, 170., 3);
    assert_eq!(town.staff_on_site()[&farm], 3);
    let p = town.entities.query_one_mut::<&mut Person>(ids[0]).unwrap();
    p.place = Place::At(shops[0]);
    let p = town.entities.query_one_mut::<&mut Person>(ids[1]).unwrap();
    p.bound_for = Some(1);
    let p = town.entities.query_one_mut::<&mut Person>(ids[2]).unwrap();
    p.place = Place::Walking {
        from: p.home,
        to: farm,
        started: 0,
    };
    assert!(town.staff_on_site().is_empty());
    town.set_generated_play(true);
    // A cancelled drive may still settle the driver at the destination.
    town.arrive_at(world.graph(), ids[0], farm, 0);
    assert!(town.staff_on_site().is_empty());
}

#[test]
fn more_workers_speed_up_the_same_load() {
    let (mut world, mut town, farm, shops) = farm_and_shops(0);
    // Keep hiring from transferring our crew to vacant shops.
    start_suppliers(&mut town, &shops);
    town.set_generated_play(true);
    let ids = staff(&mut town, &world, farm, 170., 3);
    let mut previous = 0.;
    let mut rate = 0.;
    for n in 1..=3 {
        for (i, &id) in ids.iter().enumerate() {
            let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
            p.place = Place::At(if i < n { farm } else { p.home });
        }
        run(&mut town, &mut world, 5., |_, _| {});
        let progress = town.production[&farm];
        assert!(
            progress - previous > rate,
            "n={n} previous={previous} progress={progress} rate={rate} staff={:?}",
            town.staff_on_site()
        );
        rate = progress - previous;
        previous = progress;
    }
    let note = town.report(&world, farm).unwrap().stock.unwrap();
    assert!(note.contains("3 on site") && note.contains("loads/game hour"));
    run(&mut town, &mut world, 15., |_, _| {});
    assert_eq!(town.active_freight_count() + town.deliveries() as usize, 1);
}

#[test]
fn damaged_or_stale_progress_is_rejected() {
    let (world, mut town, farm, shops) = farm_and_shops(0);
    for (id, value) in [
        (farm, f32::NAN),
        (farm, -0.1),
        (farm, 1.1),
        (shops[0], 0.5),
        (Entity::DANGLING, 0.5),
    ] {
        town.production.clear();
        town.production.insert(id, value);
        assert!(load(&save(&world, &town)).is_err());
    }
    town.production.clear();
    town.production.insert(farm, 0.7);
    town.remove(world.graph(), farm, 0);
    assert!(town.production.is_empty());
}

#[test]
fn the_nearer_absent_supplier_cannot_hold_an_order() {
    let (mut world, mut town, farm, shops) = farm_and_shops(0);
    let site = town
        .site_near(world.graph(), glam::Vec2::new(214., 30.), Model::Farm)
        .unwrap();
    let near = town.put_up(world.graph(), site);
    town.remove(world.graph(), shops[0], 0);
    staff(&mut town, &world, farm, 140., 1);
    start_suppliers(&mut town, &[near]);
    town.set_generated_play(true);
    town.production.insert(near, 1.);
    run(&mut town, &mut world, 50., |_, _| {});
    assert_eq!(town.freight.active.values().next().unwrap().from, farm);
    assert_eq!(town.production[&near], 1.);
}

#[test]
fn no_input_means_no_work_and_no_buyer_leaves_one_load() {
    let (mut world, mut town, source, factory, shop) =
        chain(Model::Farm, Model::FoodFactory, Model::MediumCommercial);
    town.set_generated_play(true);
    town.remove(world.graph(), shop, 0);
    staff(&mut town, &world, factory, 140., 3);
    run(&mut town, &mut world, 30., |_, _| {});
    assert!(!town.production.contains_key(&factory));
    assert!(!town.production.contains_key(&source));
    town.entities
        .query_one_mut::<&mut Building>(factory)
        .unwrap()
        .stock = Stock(2);
    run(&mut town, &mut world, 5., |_, _| {});
    assert!(town.production[&factory] < 0.3);
    run(&mut town, &mut world, 44., |_, _| {});
    assert_eq!(town.production[&factory], 1.);
    assert_eq!(town.building(factory).unwrap().stock, Stock(2));
    assert!(
        town.report(&world, factory)
            .unwrap()
            .stock
            .unwrap()
            .contains("No reachable buyer")
    );
}

#[test]
fn opening_farms_supply_shops_across_three_days() {
    for seed in [2, 3733755443] {
        let (mut graph, mut town) = crate::maps::generated(seed);
        town.set_generated_play(true);
        let (left, right, y) = if seed == 2 {
            (-320., 600., 1040.)
        } else {
            (-175., 450., 0.)
        };
        let a = graph.add_node(left, y);
        let b = graph.add_node(right, y);
        let dx = if seed == 2 { 55. } else { 0. };
        let junction = graph.add_node(dx + 45., y);
        graph.add_road(a, junction, 30. / 3.6);
        graph.add_road(junction, b, 30. / 3.6);
        for x in [-140., -105., -70., -35., 0.] {
            put(&mut town, &graph, x + dx, y + 16., Model::SmallResidential);
        }
        for x in [80., 118.] {
            put(&mut town, &graph, x + dx, y + 16., Model::SmallCommercial);
        }
        put(&mut town, &graph, 160. + dx, y + 16., Model::SmallOffice);
        if seed != 2 {
            put(&mut town, &graph, 215., y - 20., Model::Farm);
        }
        for model in [
            Model::Farm,
            Model::SmallResidential,
            Model::SmallCommercial,
            Model::SmallOffice,
        ] {
            for _ in 0..town.deck_count(model) {
                let placed = (20..(right - left) as i32 - 10).step_by(5).any(|x| {
                    [16., -16.].into_iter().any(|offset| {
                        town.site_near(&graph, glam::Vec2::new(left + x as f32, y + offset), model)
                            .is_some_and(|site| town.place(&graph, site).is_ok())
                    })
                });
                assert!(placed, "seed {seed} {model:?}");
            }
        }
        let mut world = World::new(graph);
        world.budget_mut().set_free(false);
        let mut arrival = None;
        let mut first = None;
        let mut counts = vec![];
        let mut promotion = None;
        for _ in 0..3 {
            let before = town.deliveries();
            run(&mut town, &mut world, DAY, |t, tick| {
                if t.staff_on_site()
                    .keys()
                    .any(|&id| t.building(id).unwrap().model == Model::Farm)
                {
                    arrival.get_or_insert(tick);
                }
                if t.deliveries() > 0 {
                    first.get_or_insert(tick);
                }
                if t.level() > 1 {
                    promotion.get_or_insert(tick);
                }
            });
            counts.push(town.deliveries() - before);
        }
        let funding = world
            .budget()
            .accounts
            .days
            .iter()
            .flatten()
            .map(|d| d.activity.deliveries)
            .sum::<u32>()
            + world.budget().accounts.today.deliveries;
        println!(
            "seed {seed} first staffed {arrival:?} first tick {first:?}, loads {counts:?}, delivery funding {funding}, promotion tick {promotion:?}"
        );
        assert!(first.unwrap() > arrival.unwrap() + ticks(16.));
        assert!(counts[1..].iter().all(|n| *n > 0));
        assert!(promotion.is_some());
        assert_eq!(
            funding,
            town.deliveries() * crate::budget::FOR_EACH_LOAD as u32
        );
    }
}

#[test]
fn a_dispatch_in_another_mode_also_uses_up_a_ready_load() {
    let (mut world, mut town, farm, _) = farm_and_shops(1);
    town.production.insert(farm, 1.);
    town.step(&mut world);
    assert_eq!(town.active_freight_count(), 1);
    assert!(!town.production.contains_key(&farm));
}

#[test]
fn full_buyers_leave_one_load_ready_and_moving_preserves_it() {
    let (mut world, mut town, farm, factory, _) =
        chain(Model::Farm, Model::FoodFactory, Model::MediumCommercial);
    town.set_generated_play(true);
    staff(&mut town, &world, farm, 60., 1);
    town.entities
        .query_one_mut::<&mut Building>(factory)
        .unwrap()
        .stock = Stock(2);
    run(&mut town, &mut world, 50., |_, _| {});
    assert_eq!(town.production[&farm], 1.);
    assert!(
        town.report(&world, farm)
            .unwrap()
            .stock
            .unwrap()
            .contains("full stock")
    );
    assert!(town.relocate(world.graph(), farm, glam::Vec2::new(73., 30.)));
    assert_eq!(town.production[&farm], 1.);
    assert_eq!(town.active_freight_count(), 0);
}
