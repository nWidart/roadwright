use super::*;

#[test]
fn a_walk_takes_time_and_only_counts_on_arrival_even_after_loading() {
    let (mut world, mut town) = street_town();
    town.deck_enabled = true;
    town.level = 2;
    let (id, work) = workers(&town)[0];
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let home = person.home;
    person.wake_at = 0;
    town.wake(&mut world, id, 0, &mut crate::world::plan::Plan::Local);
    let at = town.entities.get::<&Person>(id).unwrap().wake_at;
    assert!(at > 1);
    assert_eq!(world.vehicle_count(), 0);
    assert!(!town.building(work).unwrap().has_trip);
    world.step();
    let (mut world, mut town) = crate::save::load(&crate::save::save(&world, &town)).unwrap();
    while world.tick() < at {
        world.step();
    }
    assert!(matches!(
        town.entities.get::<&Person>(id).unwrap().place,
        Place::Walking { .. }
    ));
    town.wake(&mut world, id, at, &mut crate::world::plan::Plan::Local);
    assert!(town.building(home).unwrap().has_trip && town.building(work).unwrap().has_trip);
    let person = town.entities.get::<&Person>(id).unwrap();
    assert!(matches!(person.place, Place::At(at) if at == work));
    assert_eq!(person.mind.took[&(home, work)], at as f32 * DT);
    assert_eq!(town.drives, 0.);
}

#[test]
fn a_walk_needs_connected_local_streets_even_when_doors_are_close() {
    let mut graph = street();
    let c = graph.add_node(320., 0.);
    let d = graph.add_node(520., 0.);
    graph.add_road(c, d, 10.);
    let mut town = Town::new();
    let a = put(&mut town, &graph, 260., -12., Model::SmallResidential);
    let b = put(&mut town, &graph, 360., 12., Model::SmallOffice);
    town.deck_enabled = true;
    town.level = 2;
    assert!(town.walk_time(&graph, a, b).is_none());
    graph.add_road(NodeId(1), c, 25.);
    assert!(town.walk_time(&graph, a, b).is_none());
    graph.remove_segment(crate::graph::SegmentId(2));
    graph.add_road(NodeId(1), c, 10.);
    assert!(town.walk_time(&graph, a, b).is_some());
}

#[test]
fn removing_a_destination_interrupts_the_walk_without_credit() {
    let (mut world, mut town) = street_town();
    town.deck_enabled = true;
    town.level = 2;
    let (id, work) = workers(&town)[0];
    let home = town.entities.get::<&Person>(id).unwrap().home;
    assert!(town.try_walk(&world, id, home, work));
    let at = town.entities.get::<&Person>(id).unwrap().wake_at;
    assert!(town.remove(world.graph(), work, 0));
    while world.tick() < at {
        world.step();
    }
    town.wake(&mut world, id, at, &mut crate::world::plan::Plan::Local);
    assert!(!town.building(home).unwrap().has_trip);
    assert!(matches!(town.entities.get::<&Person>(id).unwrap().place,Place::At(at) if at==home));
}

#[test]
fn the_inspector_follows_a_walker_round_a_corner() {
    let mut graph = street();
    let end = graph.add_node(300., 200.);
    graph.add_road(NodeId(1), end, 10.);
    let mut town = Town::new();
    let home = put(&mut town, &graph, 200., -12., Model::SmallResidential);
    let work = put(&mut town, &graph, 312., 100., Model::SmallOffice);
    town.move_in(&graph, home, 0);
    town.deck_enabled = true;
    town.level = 2;
    let id = town.residents(home)[0];
    let mut world = World::new(graph);
    assert!(town.try_walk(&world, id, home, work));
    let halfway = town.entities.get::<&Person>(id).unwrap().wake_at / 2;
    while world.tick() < halfway {
        world.step();
    }
    assert!(
        town.whereabouts(&world, id)
            .unwrap()
            .now
            .distance(Vec2::new(300., 0.))
            < 1.
    );
}
