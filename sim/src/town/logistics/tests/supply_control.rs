//! Unchanged supply rules on a synthetic street with fixed staffing.
use super::*;
use crate::catalogue::Kind;

#[test]
fn issued_batches_and_shop_demand() {
    let mut world = World::new(street());
    world.budget_mut().set_free(false);
    let mut town = Town::new();
    town.init_level_one_deck();
    town.set_generated_play(true);
    assert!(town.generated_play());
    for level in 2..=6 {
        let before = *town.deck();
        town.advance_level(&mut world);
        if level < 5 {
            continue;
        }
        let grant = town.take_level_up().unwrap().money_awarded;
        let mut jobs = 0;
        let mut housing = 0;
        let mut orders = [0; 3];
        let mut batch = Vec::new();
        for model in Model::ALL {
            let count = town.deck_count(model) - before[model.index()];
            if count == 0 {
                continue;
            }
            batch.push((model, count));
            let spec = model.spec();
            if spec.kind == Kind::Residential {
                housing += count * spec.places;
            } else {
                jobs += count * spec.places;
            }
            if spec.kind == Kind::Commercial {
                for (total, product) in
                    orders
                        .iter_mut()
                        .zip([Resource::Food, Resource::CopperGoods, Resource::Steel])
                {
                    if spec.inputs.contains(&product) {
                        *total += count;
                    }
                }
            }
        }
        println!(
            "L{level} {batch:?} jobs={jobs} housing={housing} grant={grant} food/copper/steel buyers={orders:?}"
        );
        let expected = if level == 5 {
            (31, 35, [1, 1, 0])
        } else {
            (29, 34, [1, 1, 1])
        };
        assert_eq!((jobs, housing, orders), expected);
        assert_eq!(
            town.deck_count(Model::LargeCommercial),
            u32::from(level == 6)
        );
        assert!(town.deck_count(Model::SteelMill) > 0);
        let issued = *town.deck();
        let saved = crate::save::save(&world, &town);
        (world, town) = crate::save::load(&saved).unwrap();
        town.set_generated_play(true);
        assert_eq!(*town.deck(), issued);
    }
}

// Stop the source after dispatch so one input is easy to follow.
fn one_load(source: Model, processor: Option<Model>, shop: Model) -> u32 {
    let (mut world, mut town, supplier, factory, customer) = if let Some(model) = processor {
        let (world, town, supplier, factory, customer) = chain(source, model, shop);
        (world, town, supplier, Some(factory), customer)
    } else {
        let graph = street();
        let mut town = Town::new();
        let supplier = put(&mut town, &graph, 50., 30., source);
        let customer = put(&mut town, &graph, 246., 24., shop);
        start_suppliers(&mut town, &[supplier]);
        (World::new(graph), town, supplier, None, customer)
    };
    town.set_generated_play(true);
    assert!(town.generated_play());
    world.budget_mut().set_free(false);
    let crew = staff(&mut town, &world, supplier, 60., 1);
    if let Some(factory) = factory {
        staff(&mut town, &world, factory, 150., 3);
    }
    start_suppliers(&mut town, &[customer]);
    while town.active_freight_count() == 0 && world.time() < 50. {
        town.step(&mut world);
    }
    let trip = town.freight.active.values().next().unwrap();
    assert_eq!(trip.to, factory.unwrap_or(customer));
    assert_eq!(Some(trip.resource), source.spec().output);
    let worker = town.entities.query_one_mut::<&mut Person>(crew[0]).unwrap();
    worker.place = Place::At(worker.home);
    worker.wake_at = ticks(400.);
    run(&mut town, &mut world, 300., |_, _| {});
    if let Some(factory) = factory {
        assert_eq!(town.freight.inbound[&Order(factory, None)].count, 1);
        assert_eq!(town.building(factory).unwrap().stock, Stock(0));
    }
    let product = processor.unwrap_or(source).spec().output.unwrap();
    assert_eq!(
        town.freight.inbound[&Order::for_load(customer, shop, product)].count,
        1
    );
    assert_eq!(town.deliveries(), 1 + u32::from(factory.is_some()));
    assert_eq!(town.active_freight_count(), 0);
    // The run crosses midnight. Exclude daily income and letter rewards.
    let accounts = &world.budget().accounts;
    accounts.today.deliveries
        + accounts
            .days
            .iter()
            .flatten()
            .map(|day| day.activity.deliveries)
            .sum::<u32>()
}

#[test]
fn delivery_funding_per_completed_leg() {
    use Model::*;
    let rate = crate::budget::FOR_EACH_LOAD as u32;
    for source in [Farm, FishingHarbour] {
        assert_eq!(one_load(source, None, SmallCommercial), rate);
        assert_eq!(
            one_load(source, Some(FoodFactory), MediumCommercial),
            2 * rate
        );
    }
    assert_eq!(
        one_load(IronMine, Some(SteelMill), LargeCommercial),
        2 * rate
    );
}
