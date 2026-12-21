use super::*;

/// A farm at work, an idle farm, a shop on their street, and a shop on a
/// road that no other road reaches.
fn farms_and_a_cut_off_shop() -> (World, Town, [Entity; 2], [Entity; 2]) {
    let mut graph = street();
    let (west, east) = (graph.add_node(0., 400.), graph.add_node(300., 400.));
    graph.add_road(west, east, 10.);
    let mut town = Town::new();
    let farm = put(&mut town, &graph, 60., 30., Model::Farm);
    let idle = put(&mut town, &graph, 220., 30., Model::Farm);
    let near = put(&mut town, &graph, 100., -12., Model::SmallCommercial);
    let far = put(&mut town, &graph, 100., 388., Model::SmallCommercial);
    start_suppliers(&mut town, &[farm]);
    (World::new(graph), town, [farm, idle], [near, far])
}

/// What the map knows about loads from one building to another. `None`
/// when the buyer can be reached but got nothing from it lately.
fn supply(town: &Town, world: &World, from: Entity, to: Entity) -> Option<Supply> {
    let sites = town.supply_sites(world);
    let row = |id| {
        let pos = town.building(id).unwrap().pos;
        sites.iter().position(|site| site.0 == pos).unwrap()
    };
    let (from, to) = (row(from), row(to));
    town.supply_pairs(world)
        .into_iter()
        .find(|pair| (pair.0, pair.1) == (from, to))
        .map(|pair| pair.2)
}

#[test]
fn a_cut_off_buyer_has_no_route_while_its_neighbour_is_supplied() {
    let (mut world, mut town, [farm, idle], [near, far]) = farms_and_a_cut_off_shop();
    assert_eq!(supply(&town, &world, farm, far), Some(Supply::NoRoute));
    assert_eq!(supply(&town, &world, farm, near), None);
    while town.freight.active.is_empty() && world.time() < 60. {
        town.step(&mut world);
    }
    assert_eq!(supply(&town, &world, farm, near), Some(Supply::OnTheWay));
    run(&mut town, &mut world, 300., |_, _| {});
    let Some(Supply::Delivered { health, age }) = supply(&town, &world, farm, near) else {
        panic!("the shop on the farm's street had a load");
    };
    assert!(health > 0. && health <= 1., "{health}");
    assert!((0. ..=delivery_fresh()).contains(&age), "{age}");
    assert_eq!(supply(&town, &world, farm, far), Some(Supply::NoRoute));
    // The idle farm could reach the shop but has sent it nothing.
    assert_eq!(supply(&town, &world, idle, near), None);
    assert_eq!(supply(&town, &world, idle, far), Some(Supply::NoRoute));
}

#[test]
fn a_delivery_ages_out_and_is_forgotten_with_its_building() {
    let (mut world, mut town, [farm, _], [near, _]) = farms_and_a_cut_off_shop();
    run(&mut town, &mut world, 300., |_, _| {});
    assert!(matches!(
        supply(&town, &world, farm, near),
        Some(Supply::Delivered { .. })
    ));
    town.entities
        .query_one_mut::<&mut Building>(farm)
        .unwrap()
        .taken = 0;
    run(&mut town, &mut world, delivery_fresh() + 30., |_, _| {});
    assert_eq!(supply(&town, &world, farm, near), None);
    town.remove(world.graph(), near, world.tick());
    assert!(!town.freight.links.keys().any(|&(_, to)| to == near));
}

#[test]
fn a_full_factory_takes_no_loads_for_now() {
    let (world, mut town, mine, mill, shop) =
        chain(Model::IronMine, Model::SteelMill, Model::LargeCommercial);
    town.entities
        .query_one_mut::<&mut Building>(mill)
        .unwrap()
        .stock = Stock(2);
    assert_eq!(supply(&town, &world, mine, mill), Some(Supply::Full));
    assert_eq!(supply(&town, &world, mill, shop), None);
}
