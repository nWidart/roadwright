use super::*;
use crate::save::{load, save};

#[test]
fn shop_service_depends_on_workers_present_and_protects_visits_across_reload() {
    let mut world = World::new(street());
    let mut town = Town::new();
    let shop = put(&mut town, world.graph(), 120., -12., Model::SmallCommercial);
    let mut residents = Vec::new();
    for x in [60., 100., 140.] {
        let home = put(&mut town, world.graph(), x, 12., Model::SmallResidential);
        for _ in 0..3 {
            town.move_in(world.graph(), home, 0);
        }
        residents.extend(town.residents(home).into_iter().map(|id| (id, home)));
    }
    town.deck_enabled = true;
    town.level = 2;
    town.set_generated_play(true);
    for &(id, _) in &residents[..3] {
        town.take_job(world.graph(), id, shop, 0);
    }
    let counts = |town: &Town, world: &World| {
        let report = town.report(world, shop).unwrap();
        (report.shopping, report.shoppers)
    };
    assert_eq!(counts(&town, &world), (0, 4));
    for &(id, home) in &residents[..3] {
        town.entities.get::<&mut Person>(id).unwrap().bound_for = Some(ticks(HOUR));
        town.finish_trip(world.graph(), id, (home, shop), 0);
    }
    // Early arrivals are at the shop but cannot serve customers yet.
    assert_eq!(counts(&town, &world), (0, 4));
    for &(id, _) in &residents[..3] {
        let mut p = town.entities.get::<&mut Person>(id).unwrap();
        p.shift = DAWN;
        p.bound_for = Some(0);
    }
    assert_eq!(counts(&town, &world), (0, 5));
    assert_eq!(town.report(&world, shop).unwrap().shop_staff, Some(3));
    let (worker, home) = residents[0];
    town.entities.get::<&mut Person>(worker).unwrap().held = Some((home, Held::NoWay));
    assert_eq!(town.report(&world, shop).unwrap().shop_staff, Some(2));
    town.entities.get::<&mut Person>(worker).unwrap().held = None;
    // A cancelled trip can put a worker back at the door without a shift.
    town.arrive_at(world.graph(), worker, shop, 0);
    assert_eq!(town.report(&world, shop).unwrap().shop_staff, Some(2));
    town.set_generated_play(false);
    assert_eq!(town.report(&world, shop).unwrap().shop_staff, None);
    assert_eq!(counts(&town, &world), (3, 5));
    town.set_generated_play(true);
    world.step();
    for &(id, home) in &residents[3..7] {
        town.finish_trip(world.graph(), id, (home, shop), world.tick());
        assert_eq!(
            town.entities.get::<&Person>(id).unwrap().fun_at,
            world.tick()
        );
    }
    let (late, home) = residents[7];
    assert_eq!(
        town.somewhere_out(world.graph(), home, home, true),
        Some(shop)
    );
    assert!(town.try_walk(&world, late, home, shop));
    let (last, from) = residents[8];
    town.finish_trip(world.graph(), last, (from, shop), world.tick());
    assert_eq!(counts(&town, &world), (5, 5));
    for &(id, home) in &residents[..3] {
        assert!(town.try_walk(&world, id, shop, home));
    }
    let (mut world, mut town) = load(&save(&world, &town)).unwrap();
    town.set_generated_play(true);
    assert_eq!(counts(&town, &world), (5, 4));
    assert_eq!(town.somewhere_out(world.graph(), home, home, true), None);
    let wake = |t: &Town| t.entities.get::<&Person>(late).unwrap().wake_at;
    for _ in 0..2 {
        let at = wake(&town);
        while world.tick() < at {
            world.step();
        }
        town.wake(&mut world, late, at, &mut crate::world::plan::Plan::Local);
        assert_eq!(town.entities.get::<&Person>(late).unwrap().fun_at, 0);
    }
    assert!(
        matches!(town.entities.get::<&Person>(late).unwrap().place, Place::Walking { to, .. } if to == home)
    );
}

#[test]
fn shop_service_grows_to_the_catalogue_limit() {
    for model in [
        Model::SmallCommercial,
        Model::MediumCommercial,
        Model::LargeCommercial,
    ] {
        let spec = model.spec();
        let limits: Vec<_> = (0..=spec.places + 1)
            .map(|staff| super::super::shop_service::capacity(model, staff))
            .collect();
        assert!(limits[0] > 0 && limits[0] < spec.shoppers);
        assert!(limits.is_sorted());
        assert_eq!(&limits[spec.places as usize..], &[spec.shoppers; 2]);
    }
}
