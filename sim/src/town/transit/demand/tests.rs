use super::super::*;
use crate::town::tests::{put, street};

fn commute() -> (World, Town, Entity, Entity, Entity) {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., 12., Model::SmallResidential);
    let work = put(&mut town, &graph, 260., -12., Model::SmallOffice);
    town.settle(&graph, 1);
    let who = town.residents(home)[0];
    (World::new(graph), town, who, home, work)
}

fn stops(xs: &[f32]) -> Vec<Vec2> {
    xs.iter().map(|&x| Vec2::new(x, 0.)).collect()
}

#[test]
fn demand_requires_work_and_an_exact_shared_stop_and_prefers_direct_access() {
    let (mut world, mut town, who, ..) = commute();
    let access = |town: &Town| {
        let data = town.bus_demand_at(0);
        assert_eq!(data.len(), 4);
        data[2]
    };
    assert_eq!(access(&town), 0);
    town.set_line(&mut world, 0, stops(&[40., 150.]), 1, 10)
        .unwrap();
    let id = town
        .set_line(&mut world, 0, stops(&[151., 260.]), 1, 10)
        .unwrap();
    assert_eq!(access(&town), 0);
    town.set_line(&mut world, id, stops(&[150., 260.]), 1, 10)
        .unwrap();
    assert_eq!(access(&town), 1);
    let direct = town
        .set_line(&mut world, 0, stops(&[40., 260.]), 1, 10)
        .unwrap();
    assert_eq!(access(&town), 2);
    town.pause_line(&mut world, direct, true);
    assert_eq!(access(&town), 1);
    town.lines[0].buses[0].ready = u64::MAX;
    assert_eq!(access(&town), 0);
    town.entities
        .query_one_mut::<&mut Person>(who)
        .unwrap()
        .work = None;
    assert!(town.bus_demand_at(0).is_empty());
}

#[test]
fn demand_counts_only_live_commutes_and_only_riders_on_board() {
    let (mut world, mut town, who, home, work) = commute();
    let mode = |town: &Town| town.bus_demand_at(0)[3];
    town.set_line(&mut world, 0, stops(&[40., 150., 260.]), 4, 10)
        .unwrap();
    assert_eq!(mode(&town), -1);
    assert!(town.try_bus(&world, who, home, work));
    assert_eq!(mode(&town), -1);
    for _ in 0..ticks(45.) {
        town.step(&mut world);
        if town.lines[0].boarded > 0 {
            break;
        }
    }
    assert_eq!(mode(&town), 2);
    let walk = |town: &mut Town, to| {
        town.entities
            .query_one_mut::<&mut Person>(who)
            .unwrap()
            .place = Place::Walking {
            from: work,
            to,
            started: 0,
        };
    };
    walk(&mut town, home);
    assert_eq!(mode(&town), 0);
    walk(&mut town, who);
    assert_eq!(mode(&town), -1);
}
