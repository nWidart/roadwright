use super::*;
use serde_json::json;

#[test]
fn shared_stop_shows_the_next_bus_each_way_and_only_running_lines() {
    let (mut world, mut town, ..) = commute();
    let hub = town.place_bus_stop(world.graph(), route()[1]).unwrap();
    assert!(town.bus_arrivals(&world, hub).is_empty());
    let first = town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    let second = town
        .set_line(&mut world, 0, route()[1..].to_vec(), 1, 10)
        .unwrap();
    town.rename_bus_stop(2, "West End");
    town.rename_bus_stop(3, "Museum");
    let rows = town.bus_arrivals(&world, hub);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["line"], second);
    assert_eq!(rows[0]["starts"], true);
    assert_eq!(rows[0]["here"], false);
    assert_eq!(rows[1]["line"], first);
    assert_eq!(rows[1]["towards"], "Museum");
    assert_eq!(rows[2]["towards"], "West End");
    assert!(rows[1]["seconds"].as_f64().unwrap() < rows[2]["seconds"].as_f64().unwrap());
    town.pause_line(&mut world, first, true);
    assert_eq!(town.bus_arrivals(&world, hub).len(), 1);
    town.restart_line(&mut world, 1, true);
    assert!(town.bus_arrivals(&world, hub).is_empty());
    assert!(town.bus_arrivals(&world, 999).is_empty());
}

#[test]
fn estimates_follow_the_actual_bus_through_a_stop_and_allow_for_dispatch_holds() {
    let (mut world, mut town, ..) = commute();
    town.set_line(&mut world, 0, route(), 1, 10).unwrap();
    let first =
        |town: &Town, world: &World| town.bus_arrivals(world, 2)[0]["seconds"].as_f64().unwrap();
    let initial = first(&town, &world);
    town.lines[0].next = ticks(20.);
    assert!((first(&town, &world) - initial - 20.).abs() < 0.01);
    town.lines[0].next = 0;
    for _ in 0..ticks(5.) {
        town.step(&mut world);
    }
    assert!(first(&town, &world) < initial);
    for _ in 0..ticks(40.) {
        town.step(&mut world);
        if town.lines[0].buses[0].leg == 1 {
            break;
        }
    }
    let rows = town.bus_arrivals(&world, 2);
    assert_eq!(rows[0]["here"], true);
    assert_eq!(rows[0]["towards"], "Stop 3");
    assert_eq!(rows[0]["seconds"], 0.);
    let at_end = town.bus_arrivals(&world, 3);
    assert_eq!(at_end.len(), 1);
    assert_eq!(at_end[0]["towards"], "Stop 1");
    assert!((at_end[0]["seconds"].as_f64().unwrap() - initial - DWELL as f64).abs() < 0.01);
    for _ in 0..ticks(DWELL + 1.) {
        town.step(&mut world);
    }
    let rows = town.bus_arrivals(&world, 2);
    assert_eq!(rows[0]["here"], false);
    assert_eq!(rows[0]["towards"], "Stop 1");
    assert!(rows[0]["seconds"].as_f64().unwrap() > 0.);
}

#[test]
fn only_ready_riders_count_toward_their_own_direction_and_alighting_stop() {
    let (mut world, mut town, who, home, work) = commute();
    town.set_line(&mut world, 0, route(), 4, 10).unwrap();
    assert!(town.try_bus(&world, who, home, work));
    assert_eq!(town.bus_arrivals(&world, 1)[0]["queue"], json!([]));
    let person = (*town.entities.get::<&Person>(who).unwrap()).clone();
    for (start, end) in [(0, 1), (0, 1), (0, 2), (1, 0), (1, 2)] {
        let mut copy = person.clone();
        let Place::Bus(ref mut ride) = copy.place else {
            unreachable!()
        };
        ride.ready = 0;
        ride.start = start;
        ride.end = end;
        town.entities.spawn((copy,));
    }
    assert_eq!(
        town.bus_arrivals(&world, 1)[0]["queue"],
        json!([["Stop 2", 2], ["Stop 3", 1]])
    );
    town.dispatch_buses(&mut world);
    assert_eq!(town.bus_arrivals(&world, 1)[0]["queue"], json!([]));
    let rows = town.bus_arrivals(&world, 2);
    assert_eq!(rows[0]["queue"], json!([["Stop 3", 1]]));
    assert_eq!(rows[1]["queue"], json!([["Stop 1", 1]]));
    let bus = rows[0]["bus"].as_u64().unwrap() as usize;
    assert_eq!(town.bus_lines(&world)[0]["buses"][bus]["load"], 3);
}

#[test]
fn the_next_bus_can_be_later_in_the_fleet() {
    let (mut world, mut town, ..) = commute();
    town.set_line(&mut world, 0, route(), 2, 10).unwrap();
    // Bus 1 has passed the hub. Bus 2 is held at the start for another five seconds.
    town.lines[0].buses[0].leg = 2;
    town.lines[0].next = ticks(5.);
    let rows = town.bus_arrivals(&world, 2);
    let toward = |name| rows.iter().find(|row| row["towards"] == name).unwrap();
    assert_eq!(toward("Stop 3")["bus"], 1);
    assert_eq!(toward("Stop 1")["bus"], 0);
    assert_eq!(rows[0]["towards"], "Stop 1");
    assert!(
        (rows[1]["seconds"].as_f64().unwrap() - rows[0]["seconds"].as_f64().unwrap() - 5.).abs()
            < 0.01
    );
}
