use super::super::{
    logistics::{DeliveryHealth, Order},
    tests::{put, street},
};
use super::*;
use crate::save::{load, save};

fn two() -> String {
    let area = |id, name, market, from, to| {
        let cells: Vec<_> = (from..to)
            .flat_map(|x| (-2..2).map(move |y| [x, y]))
            .collect();
        json!({"id":id,"name":name,"parent":0,"cells":cells,"market":market})
    };
    json!([area(1, "West", 0, 0, 6), area(2, "East", 1, 6, 12)]).to_string()
}

#[test]
fn borders_are_unambiguous_and_invalid_edits_leave_them_alone() {
    let mut town = Town::new();
    town.set_areas(&two()).unwrap();
    let mut data = serde_json::from_str::<Value>(&two()).unwrap();
    data.as_array_mut()
        .unwrap()
        .push(json!({"id":3,"name":"Park","parent":2,"cells":[[6,0],[7,0]],"market":2}));
    town.set_areas(&data.to_string()).unwrap();
    assert_eq!(town.area_name(Vec2::new(150., 0.)), "Park · East");
    assert_eq!(town.area_name(Vec2::new(149., 0.)), "West");
    assert_eq!(town.area_name(Vec2::new(300., 0.)), "");
    for (field, value) in [
        ("cells", json!([[5, 0], [6, 0]])),
        ("cells", json!([])),
        ("parent", json!(3)),
        ("id", json!(2)),
        ("name", json!("  ")),
        ("market", json!(4)),
        ("parent", json!(0)),
    ] {
        let mut bad = data.clone();
        bad[2][field] = value;
        assert!(town.set_areas(&bad.to_string()).is_err());
        assert_eq!(town.areas.len(), 3);
    }
}

#[test]
fn a_market_needs_staff_fresh_goods_and_time_to_get_back() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., 12., Model::SmallResidential);
    let local = put(&mut town, &graph, 70., -12., Model::SmallCommercial);
    let away = put(&mut town, &graph, 250., -12., Model::SmallCommercial);
    town.move_in(&graph, home, 0);
    let id = town.residents(home)[0];
    town.set_areas(&two()).unwrap();
    let world = World::new(graph);
    let pick = |t: &Town| t.market_trip(&world, id, home, 1);
    assert_eq!(pick(&town), None);
    town.freight
        .inbound
        .insert(Order(away, None), DeliveryHealth::default());
    assert_eq!(pick(&town), None);
    town.entities.get::<&mut Building>(away).unwrap().taken = 1;
    assert_eq!(pick(&town), Some(away));
    assert_eq!(town.area_report(0)["region"][0]["idea"]["kind"], "market");
    town.arrive_at(world.graph(), id, away, 0);
    assert_eq!(town.area_report(0)["region"][0]["idea"]["kind"], "visits");
    assert_eq!(town.area_report(0)["region"][0]["idea"]["count"], 1);
    assert_eq!(town.market_trip(&world, id, home, 2), None);
    assert_eq!(
        town.somewhere_out(world.graph(), home, home, true),
        Some(local)
    );
    assert!(!town.market_open(
        away,
        &town.building(away).unwrap(),
        1,
        ticks(logistics::delivery_fresh() + 1.)
    ));
    town.entities.get::<&mut Person>(id).unwrap().work = Some(local);
    town.entities.get::<&mut Person>(id).unwrap().shift = clock(0) + HOUR;
    assert_eq!(town.market_trip(&world, id, local, 1), None);
}

#[test]
fn counts_shoppers_at_arrival_and_preserves_geography_across_saves() {
    let world = World::new(street());
    let mut town = Town::new();
    let home = put(&mut town, world.graph(), 40., 12., Model::SmallResidential);
    let away = put(&mut town, world.graph(), 250., -12., Model::SmallCommercial);
    town.move_in(world.graph(), home, 0);
    let person = town.residents(home)[0];
    town.set_areas(&two()).unwrap();
    assert_eq!(town.area_report(0)["visits"], json!([]));
    town.arrive_at(world.graph(), person, away, 0);
    let bytes = save(&world, &town);
    let (w, t) = load(&bytes).unwrap();
    assert_eq!(save(&w, &t), bytes);
    assert_eq!(t.area_report(0)["visits"].as_array().unwrap().len(), 1);
    assert_eq!(t.area_report(ticks(DAY))["visits"], json!([]));
    assert_eq!(t.area_name(Vec2::new(200., 0.)), "East");
}

#[test]
fn a_fast_link_makes_the_other_market_worth_the_trip_without_moving_jobs() {
    // Each neighbourhood has local work and shopping. Only the east specialises in food.
    for (speed, generated, expected) in [
        (0., true, false),
        (8., true, false),
        (-30., true, false),
        (30., true, true),
        (30., false, true),
    ] {
        let mut graph = Graph::new();
        let [a, b, c, d] = [0., 160., 960., 1120.].map(|x| graph.add_node(x, 0.));
        graph.add_road(a, b, 10.);
        graph.add_road(c, d, 10.);
        let fast = (speed > 0.).then(|| graph.add_road(b, c, speed).0);
        if speed < 0. {
            let curve = crate::curve::Bezier::straight(graph.node(b).pos, graph.node(c).pos);
            graph.add_segment(b, c, curve, -speed, false);
        }
        let mut town = Town::new();

        let home = put(&mut town, &graph, 110., -12., Model::SmallResidential);
        let work = put(&mut town, &graph, 120., 12., Model::SmallOffice);
        let local = put(&mut town, &graph, 70., 12., Model::SmallCommercial);
        let away = put(&mut town, &graph, 1000., 12., Model::SmallCommercial);
        put(&mut town, &graph, 1000., -12., Model::SmallResidential);
        put(&mut town, &graph, 1050., 12., Model::SmallOffice);
        town.deck_enabled = true;
        town.level = 2;
        town.set_generated_play(generated);
        town.move_in(&graph, home, 0);
        let id = town.residents(home)[0];
        let p = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        p.name = 8;
        p.work = Some(work);
        p.shift = 5. * HOUR;
        p.place = Place::At(work);
        p.wake_at = 0;
        p.fun = 0.1;
        for shop in [local, away] {
            town.entities.get::<&mut Building>(shop).unwrap().taken = 1;
            town.freight
                .inbound
                .insert(Order(shop, None), DeliveryHealth::default());
        }
        let mut world = World::new(graph);
        let mut areas: Value = serde_json::from_str(&two()).unwrap();
        areas[1]["cells"] = json!([[40, 0], [40, -1]]);
        if generated {
            areas = json!([areas[1]]);
        }
        town.set_areas(&areas.to_string()).unwrap();
        town.wake(&mut world, id, 0, &mut crate::world::plan::Plan::Local);
        let p = town.entities.get::<&Person>(id).unwrap();
        assert_eq!(p.work, Some(work));
        if expected {
            assert!(matches!(p.place, Place::Driving(Drive { to, .. }) if to == away));
            assert!(p.mind.habits[&(work, away)].contains(&fast.unwrap()));
            drop(p);
            let mut admitted = false;
            let mut returned = false;
            for _ in 0..ticks(DAY) {
                town.step(&mut world);
                let person = town.entities.get::<&Person>(id).unwrap();
                if matches!(person.place,Place::At(at) if at == away) {
                    admitted = true;
                    assert!(
                        town.visits
                            .iter()
                            .any(|v| v.home == town.building(home).unwrap().pos
                                && v.shop == town.building(away).unwrap().pos)
                    );
                }
                if admitted && person.at_home() {
                    returned = true;
                    break;
                }
            }
            assert!(admitted && returned);
        } else {
            assert!(
                matches!(p.place, Place::Walking { to, .. } if to == local),
                "{speed} {:?}",
                p.place
            );
        }
    }
}

#[test]
fn pins_stay_on_town_land_even_when_the_centre_is_outside() {
    let mut town = Town::new();
    assert_eq!(town.town_pins(), json!([]));
    let plan = json!([
        {"name":"Bay","id":1,"parent":0,"market":0,"cells":[[-3,-1],[-3,0],[-3,1],[1,-1],[1,0],[1,1]]},
        {"name":"Port","id":2,"parent":1,"market":0,"cells":[[1,0]]}
    ]);
    town.set_areas(&plan.to_string()).unwrap();
    // The two middle cells are equally close. Use the first in map order.
    assert_eq!(
        town.town_pins(),
        json!([{"id":1,"name":"Bay","x":-62.5,"y":12.5}])
    );
}

#[test]
fn regional_links_use_home_and_work_and_follow_redrawn_borders() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., 12., Model::SmallResidential);
    let plant = put(&mut town, &graph, 220., -20., Model::CopperFactory);
    town.move_in(&graph, home, 0);
    let person = town.residents(home)[0];
    town.entities.get::<&mut Person>(person).unwrap().work = Some(plant);
    assert_eq!(town.area_report(0)["region"], json!([]));
    town.set_areas(&two()).unwrap();
    let rows = &town.area_report(0)["region"];
    assert_eq!(rows[0]["residents"], town.building(home).unwrap().taken);
    assert!(rows[1]["industry"].as_u64().unwrap() > 0);
    assert_eq!(rows[0]["idea"]["target"], 2);
    assert_eq!(rows[0]["idea"]["kind"], "industry");
    assert_eq!(rows[0]["idea"]["count"], 1);
    assert!(
        rows[0]["idea"]["text"]
            .as_str()
            .unwrap()
            .contains("assigned")
    );
    assert!(rows[1]["idea"].is_null());

    let mut plan: Value = serde_json::from_str(&two()).unwrap();
    plan[1]["cells"] = json!([[11, 0]]);
    town.set_areas(&plan.to_string()).unwrap();
    assert!(town.area_report(0)["region"][0]["idea"].is_null());
}

#[test]
fn settlement_plan_needs_people_and_jobs_and_stops_at_two_towns() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40., 12., Model::SmallResidential);
    town.move_in(&graph, home, 0);
    assert!(town.area_report(0)["plan"].is_null());
    let plant = put(&mut town, &graph, 220., -20., Model::CopperFactory);
    assert!(
        town.area_report(0)["plan"]
            .as_str()
            .unwrap()
            .contains("Vacant")
    );
    let mut areas: Vec<Value> = serde_json::from_str(&two()).unwrap();
    town.set_areas(&two()).unwrap();
    assert!(town.area_report(0)["plan"].is_null());
    areas.pop();
    town.set_areas(&json!(areas).to_string()).unwrap();
    assert!(
        town.area_report(0)["plan"]
            .as_str()
            .unwrap()
            .contains("West")
    );
    let jobs = town.building(plant).unwrap().places;
    town.entities.get::<&mut Building>(plant).unwrap().taken = jobs;
    assert!(
        town.area_report(0)["plan"]
            .as_str()
            .unwrap()
            .contains("Food market")
    );
}

#[test]
fn unnamed_home_can_visit_only_an_open_market_and_arrivals_are_separate() {
    let world = World::new(street());
    let mut town = Town::new();
    let home = put(&mut town, world.graph(), 40., 12., Model::SmallResidential);
    let shop = put(&mut town, world.graph(), 250., -12., Model::SmallCommercial);
    let work = put(&mut town, world.graph(), 190., 12., Model::SmallOffice);
    town.move_in(world.graph(), home, 0);
    let id = town.residents(home)[0];
    let areas: Value = serde_json::from_str(&two()).unwrap();
    town.set_areas(&json!([areas[1]]).to_string()).unwrap();
    town.entities.get::<&mut Building>(shop).unwrap().taken = 1;
    town.freight
        .inbound
        .insert(Order(shop, None), DeliveryHealth::default());
    assert_eq!(town.market_trip(&world, id, home, 1), None);
    town.deck_enabled = true;
    town.set_generated_play(true);
    assert_eq!(town.market_trip(&world, id, home, 1), Some(shop));
    assert_eq!(town.area_report(0)["visits"], json!([]));
    town.finish_trip(world.graph(), id, (home, shop), 0);
    // An interrupted return can put the shopper back at the door.
    town.arrive_at(world.graph(), id, shop, 0);
    assert_eq!(town.area_report(0)["visits"].as_array().unwrap().len(), 1);
    town.entities.get::<&mut Person>(id).unwrap().work = Some(work);
    assert_eq!(town.area_report(0)["commutes"].as_array().unwrap().len(), 1);
    assert_eq!(town.area_report(0)["arrivals"], json!([]));
    town.finish_trip(world.graph(), id, (home, work), 0);
    town.finish_trip(world.graph(), id, (work, home), 0);
    assert_eq!(town.area_report(0)["arrivals"].as_array().unwrap().len(), 1);
    assert_eq!(town.area_report(ticks(DAY))["arrivals"], json!([]));
    town.freight.inbound.clear();
    assert_eq!(town.market_trip(&world, id, home, 1), None);
}

#[test]
fn generated_plan_points_to_a_real_round_trip_or_stays_quiet() {
    let world = World::new(street());
    let mut town = Town::new();
    let home = put(&mut town, world.graph(), 40., 12., Model::SmallResidential);
    let shop = put(&mut town, world.graph(), 250., -12., Model::SmallCommercial);
    town.move_in(world.graph(), home, 0);
    town.deck_enabled = true;
    town.set_generated_play(true);
    let report = town.planning_report(&world);
    assert_eq!(
        report["focus"],
        json!(town.building(shop).unwrap().pos.to_array())
    );
    assert!(report["plan"].as_str().unwrap().contains("vacan"));
    let jobs = town.building(shop).unwrap().places;
    town.entities.get::<&mut Building>(shop).unwrap().taken = jobs;
    assert!(town.planning_report(&world)["plan"].is_null());
    town.freight
        .inbound
        .insert(Order(shop, None), DeliveryHealth::default());
    assert!(
        town.planning_report(&world)["plan"]
            .as_str()
            .unwrap()
            .contains("Food market")
    );
    town.set_areas(&two()).unwrap();
    assert!(town.planning_report(&world)["plan"].is_null());
}

#[test]
fn full_shop_rejects_an_arrival_even_if_it_had_room_at_departure() {
    let world = World::new(street());
    let mut town = Town::new();
    let home = put(&mut town, world.graph(), 40., 12., Model::SmallResidential);
    let shop = put(&mut town, world.graph(), 250., -12., Model::SmallCommercial);
    town.set_areas(&two()).unwrap();
    town.entities.get::<&mut Building>(shop).unwrap().taken = 1;
    town.freight
        .inbound
        .insert(Order(shop, None), DeliveryHealth::default());
    town.deck_enabled = true;
    town.set_generated_play(true);
    town.move_in(world.graph(), home, 0);
    let id = town.residents(home)[0];
    assert_eq!(town.market_trip(&world, id, home, 1), Some(shop));
    // Assigned but absent staff leave four customer places between shifts.
    for _ in 0..4 {
        let mut guest = (*town.entities.get::<&Person>(id).unwrap()).clone();
        guest.place = Place::At(shop);
        town.entities.spawn((guest,));
    }
    assert_eq!(town.market_trip(&world, id, home, 1), None);
    town.finish_trip(world.graph(), id, (home, shop), 0);
    assert_eq!(town.area_report(0)["visits"], json!([]));
}

#[test]
fn shop_inspector_distinguishes_local_visits_from_market_service() {
    let world = World::new(street());
    let mut town = Town::new();

    town.set_areas(&two()).unwrap();
    let shop = put(&mut town, world.graph(), 250., -12., Model::SmallCommercial);
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let status = |town: &Town| town.report(&world, shop).unwrap().stock.unwrap();
    assert!(status(&town).contains("assigned worker"));
    town.entities.get::<&mut Building>(shop).unwrap().taken = 1;
    assert!(status(&town).contains("needs a fresh delivery"));
    town.freight
        .inbound
        .insert(Order(shop, None), DeliveryHealth::default());
    assert!(status(&town).contains("Food market open"));
    assert_eq!(town.report(&world, shop).unwrap().shop_staff, Some(0));
}
