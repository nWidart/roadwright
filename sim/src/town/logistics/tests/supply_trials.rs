use super::*;
use glam::Vec2;

#[test]
fn the_mill_previews_an_unissued_buyer_then_points_to_the_shop_in_hand() {
    // A dry 300 m street near a mountain on generated seed zero.
    let (mut graph, mut town) = crate::maps::generated(0);
    town.set_generated_play(true);
    let origin = graph.terrain().tiles.bounds(-1, -1).0 + Vec2::new(320., 380.);
    let start = graph.add_node(origin.x, origin.y);
    let end = graph.add_node(origin.x + 300., origin.y);
    graph.add_road(start, end, 10.);
    let mut world = World::new(graph);
    for _ in 1..5 {
        town.advance_level(&mut world);
    }
    assert!(world.terrain_mut().tiles.unlock(-1, -1));
    let mine = put(
        &mut town,
        world.graph(),
        origin.x + 50.,
        origin.y + 30.,
        Model::IronMine,
    );
    let mill = put(
        &mut town,
        world.graph(),
        origin.x + 155.,
        origin.y + 30.,
        Model::SteelMill,
    );
    start_suppliers(&mut town, &[mine, mill]);
    let note = |town: &Town, world: &World| town.report(world, mill).unwrap().stock.unwrap();
    assert!(note(&town, &world).contains("Level 6 large shop"));
    // Give the mine and mill a real opening shift.
    staff(&mut town, &world, mine, origin.x + 55., 3);
    staff(&mut town, &world, mill, origin.x + 150., 3);
    while town.active_freight_count() == 0 && world.time() < 45. {
        town.step(&mut world);
    }
    let incoming = note(&town, &world);
    assert!(incoming.contains("on the way") && incoming.contains("Level 6"));
    run(&mut town, &mut world, 300., |_, _| {});
    assert_eq!(town.freight.inbound[&Order(mill, None)].count, 2);
    assert!(!town.freight.outbound.contains_key(&mill));
    let issued = *town.deck();
    (world, town) = crate::save::load(&crate::save::save(&world, &town)).unwrap();
    // Generated web play is session metadata. Other consumers get the old note.
    assert!(!note(&town, &world).contains("Level 6"));
    town.set_generated_play(true);
    assert_eq!(*town.deck(), issued);
    assert!(note(&town, &world).contains("Level 6 large shop"));
    town.advance_level(&mut world);
    assert!(note(&town, &world).contains("Place your large shop"));
    let shop = put(
        &mut town,
        world.graph(),
        origin.x + 246.,
        origin.y + 24.,
        Model::LargeCommercial,
    );
    town.end_stroke();
    assert!(!note(&town, &world).contains("large shop"));
    run(&mut town, &mut world, 300., |_, _| {});
    assert!(town.freight.inbound[&Order(shop, Some(Resource::Steel))].count > 0);
}

#[test]
fn blocked_food_waits_and_a_reloaded_van_only_pays_once() {
    let (mut world, mut town, source, factory, shop) =
        chain(Model::Farm, Model::FoodFactory, Model::MediumCommercial);
    town.set_generated_play(true);
    world.budget_mut().set_free(false);
    town.remove(world.graph(), source, world.tick());
    town.entities
        .query_one_mut::<&mut Building>(factory)
        .unwrap()
        .stock = Stock(1);
    staff(&mut town, &world, factory, 150., 1);
    town.production.insert(factory, 1.);
    let from = town.building(factory).unwrap();
    let to = town.building(shop).unwrap();
    let way = fast_way(&world, from.door, to.door).unwrap();
    world
        .spawn_between(way, 5., VehicleClass::Van, from.into(), to.into())
        .unwrap();
    town.step_freight(&mut world);
    assert_eq!(town.active_freight_count(), 0);
    assert!(
        town.report(&world, factory)
            .unwrap()
            .stock
            .unwrap()
            .contains("Exit blocked")
    );
    assert_eq!(town.production[&factory], 1.);
    assert_eq!(town.building(factory).unwrap().stock, Stock(1));
    while town.active_freight_count() == 0 && world.time() < 60. {
        town.step(&mut world);
    }
    assert_eq!(town.active_freight_count(), 1);
    assert_eq!(town.building(factory).unwrap().stock, Stock(0));
    assert_eq!(world.budget().accounts.today.deliveries, 0);
    (world, town) = crate::save::load(&crate::save::save(&world, &town)).unwrap();
    town.set_generated_play(true);
    run(&mut town, &mut world, 65., |_, _| {});
    assert_eq!(
        town.freight.inbound[&Order(shop, Some(Resource::Food))].count,
        1
    );
    assert_eq!(
        world.budget().accounts.today.deliveries,
        crate::budget::FOR_EACH_LOAD as u32
    );
}
