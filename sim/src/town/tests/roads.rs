use super::*;

#[test]
fn drivers_still_know_a_road_after_it_is_upgraded() {
    let (mut world, mut town) = street_town();
    run_until(&mut town, &mut world, 1, 11.0 * HOUR);
    let street = world.graph().live_segments().next().unwrap();
    let old: Vec<EdgeId> = world.graph().segment(street).edges().collect();
    let knew = |person: &Person| old.iter().any(|lane| person.mind.delays.contains_key(lane));
    assert!(people(&town).iter().any(knew));

    let picks = upgrade::picks(world.graph(), &[Vec2::new(150.0, 0.0)], 6.0);
    let plan = upgrade::plan(world.graph(), &town, 1000, &picks, Lanes::two_way(2), 14.0);
    assert!(upgrade::build(&mut world, &plan));
    let edit = world.last_edit().unwrap().clone();
    town.make_room_for_roads(world.graph(), &edit, world.tick());
    town.roads_built(world.graph(), &edit, world.tick(), false);
    town.step(&mut world);
    let graph = world.graph();
    // Each lane in place of one they knew is known as well as that was.
    for person in people(&town).iter().filter(|person| knew(person)) {
        for (&lane, delay) in person
            .mind
            .delays
            .iter()
            .filter(|(lane, _)| old.contains(lane))
        {
            for new in graph.lanes_in_place_of(lane) {
                let known = person.mind.delays.get(&new);
                assert!(known.is_some_and(|known| known.learnt >= delay.learnt));
            }
        }
    }
    let habits_live = |town: &Town, graph: &Graph| {
        people(town).iter().all(|person| {
            (person.mind.habits.values().flatten()).all(|&edge| graph.edge_is_live(edge))
        })
    };
    assert!(habits_live(&town, graph));
    // An upgrade is not a new road.
    assert!(town.new_roads(graph, world.tick()).is_empty());

    // Undone, what they learnt goes back to the lanes as they were.
    world.undo();
    town.step(&mut world);
    assert!(habits_live(&town, world.graph()));
    assert!(people(&town).iter().any(knew));
}

#[test]
fn the_drivers_who_tried_a_new_road_are_counted() {
    let (mut world, mut town) = street_town();
    let east = world.graph().segment(SegmentId(0)).to;
    let lane = world.edit(|graph| {
        let far = graph.add_node(400.0, 0.0);
        let (lane, _) = graph.add_road(east, far, 10.0);
        let edit = Edit {
            added_nodes: vec![far],
            added_segments: vec![graph.edge(lane).segment],
            ..Edit::default()
        };
        (edit, lane)
    });
    let edit = world.last_edit().unwrap().clone();
    town.roads_built(world.graph(), &edit, world.tick(), false);
    let counted = |town: &Town, world: &World| {
        let roads = town.new_roads(world.graph(), world.tick());
        roads
            .first()
            .map(|road| (road.tried, road.uses, road.said()))
    };
    let nobody = "No recorded trips yet.".to_string();
    assert_eq!(counted(&town, &world), Some((0, 0, nobody)));

    // One driver tries it, then makes it their usual way.
    let mut found = town.entities.query::<(Entity, &Person)>();
    let (id, home) = found
        .iter()
        .map(|(id, person)| (id, person.home))
        .next()
        .unwrap();
    drop(found);
    let trip = (home, home);
    let drove = Arrival {
        vehicle: id,
        travel_time: 10.0,
        legs: vec![Leg {
            edge: lane,
            seconds: 10.0,
            share: 1.0,
        }],
    };
    let tick = world.tick();
    let mut person = town.entities.get::<&mut Person>(id).unwrap();
    person.mind.learn(world.graph(), trip, &drove, tick);
    drop(person);
    let tried = "1 driver tried it · 0 regular users".to_string();
    assert_eq!(counted(&town, &world), Some((1, 0, tried)));
    let mut person = town.entities.get::<&mut Person>(id).unwrap();
    person.mind.habits.insert(trip, vec![lane]);
    drop(person);
    let uses = "1 driver tried it · 1 regular user".to_string();
    assert_eq!(counted(&town, &world), Some((1, 1, uses)));

    // It is new for a day, and not at all once it is taken back.
    for _ in 0..ticks(DAY) / 2 {
        world.step();
    }
    assert!(counted(&town, &world).is_some());
    world.undo();
    assert!(counted(&town, &world).is_none());
    world.redo();
    for _ in 0..ticks(DAY) / 2 + 1 {
        world.step();
    }
    assert!(counted(&town, &world).is_none());
}

#[test]
fn a_road_pulled_up_and_drawn_again_later_is_new() {
    // Whether the town steps between the two, or is paused.
    for stepped in [true, false] {
        pull_up_and_draw_again(stepped);
    }
}

fn pull_up_and_draw_again(stepped: bool) {
    let (mut world, mut town) = street_town();
    run_until(&mut town, &mut world, 1, 11.0 * HOUR);
    let street = world.graph().segment(SegmentId(0)).clone();
    let knew = |person: &Person| person.mind.delays.contains_key(&street.forward[0]);
    assert!(people(&town).iter().any(knew));

    let pull_up = Edit {
        removed_segments: vec![SegmentId(0)],
        ..Edit::default()
    };
    world.edit(|graph| {
        graph.remove_segment(SegmentId(0));
        (pull_up, ())
    });
    if stepped {
        town.step(&mut world);
    }
    let again = world.edit(|graph| {
        let road = graph.add_segment_with(
            street.from,
            street.to,
            street.curve,
            10.0,
            Lanes::two_way(1),
        );
        let edit = Edit {
            added_segments: vec![road],
            ..Edit::default()
        };
        (edit, road)
    });
    let edit = world.last_edit().unwrap().clone();
    town.roads_built(world.graph(), &edit, world.tick(), false);
    town.step(&mut world);

    // Nobody has driven the new road, whatever they knew of the old.
    let lanes: Vec<EdgeId> = world.graph().segment(again).edges().collect();
    assert!(
        people(&town)
            .iter()
            .all(|person| !person.mind.has_driven(&lanes))
    );
    let roads = town.new_roads(world.graph(), world.tick());
    assert_eq!(roads.len(), 1, "stepped: {stepped}");
    assert_eq!(roads[0].tried, 0, "stepped: {stepped}");
}

#[test]
fn what_was_learnt_last_counts_when_a_lane_is_handed_on() {
    let (old, new) = (EdgeId(0), EdgeId(1));
    let mut mind: Mind = Mind::default();
    let learnt = |seconds: f32, learnt: u64| Delay { seconds, learnt };
    mind.delays.insert(old, learnt(5.0, 100));
    let in_place = BTreeMap::from([(old, vec![new])]);

    // What they learnt of the lane in place since counts over it.
    mind.delays.insert(new, learnt(9.0, 200));
    mind.hand_on(&in_place);
    assert_eq!(mind.delays[&new], learnt(9.0, 200));
    // What they knew of it before does not.
    mind.delays.insert(new, learnt(9.0, 50));
    mind.hand_on(&in_place);
    assert_eq!(mind.delays[&new], learnt(5.0, 100));
}

#[test]
fn each_road_built_has_a_label_of_its_own_unless_it_carries_one_on() {
    let (mut world, mut town) = street_town();
    let east = world.graph().segment(SegmentId(0)).to;
    let build = |world: &mut World, town: &mut Town, from: NodeId, x: f32, y: f32, carries_on| {
        let (road, end) = world.edit(|graph| {
            let end = graph.add_node(x, y);
            let (lane, _) = graph.add_road(from, end, 10.0);
            let road = graph.edge(lane).segment;
            let edit = Edit {
                added_nodes: vec![end],
                added_segments: vec![road],
                ..Edit::default()
            };
            (edit, (road, end))
        });
        let edit = world.last_edit().unwrap().clone();
        town.roads_built(world.graph(), &edit, world.tick(), carries_on);
        (road, end)
    };
    let (first, end) = build(&mut world, &mut town, east, 400.0, 0.0, false);
    // Another road from its end is another road.
    let (branch, _) = build(&mut world, &mut town, end, 400.0, 100.0, false);
    // A piece drawn on from the branch is part of it.
    let (on, _) = build(&mut world, &mut town, end, 500.0, 0.0, true);
    let roads: Vec<Vec<SegmentId>> = (town.new_roads(world.graph(), world.tick()).iter())
        .map(|road| road.roads.clone())
        .collect();
    assert_eq!(roads, [vec![first], vec![branch, on]]);

    // A road that meets no other says so.
    let far = world.edit(|graph| {
        let start = graph.add_node(0.0, 400.0);
        (
            Edit {
                added_nodes: vec![start],
                ..Edit::default()
            },
            start,
        )
    });
    let (_, far_end) = build(&mut world, &mut town, far, 100.0, 400.0, false);
    // Nor does a road built on from it later: it meets a road, but not
    // the town, so drivers still cannot get onto it.
    build(&mut world, &mut town, far_end, 200.0, 400.0, false);
    let said: Vec<String> = (town.new_roads(world.graph(), world.tick()).iter())
        .map(|road| road.said())
        .collect();
    assert_eq!(said[2], "Not joined to the town yet");
    assert_eq!(said[3], "Not joined to the town yet");
    assert_eq!(said[0], "No recorded trips yet.");
}

#[test]
fn a_road_is_joined_to_the_town_through_any_building_not_only_homes() {
    // A street with a workshop on it and no homes.
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 150.0, 12.0, Model::SmallOffice);
    let east = graph.segment(SegmentId(0)).to;
    let mut world = World::new(graph);
    let build = |world: &mut World, town: &mut Town, from: NodeId, x: f32, y: f32| {
        let end = world.edit(|graph| {
            let end = graph.add_node(x, y);
            let (lane, _) = graph.add_road(from, end, 10.0);
            let edit = Edit {
                added_nodes: vec![end],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, end)
        });
        let edit = world.last_edit().unwrap().clone();
        town.roads_built(world.graph(), &edit, world.tick(), false);
        end
    };
    build(&mut world, &mut town, east, 400.0, 0.0);
    // A cut-off block of two roads, with nothing built on it.
    let far = world.edit(|graph| {
        let start = graph.add_node(0.0, 400.0);
        let edit = Edit {
            added_nodes: vec![start],
            ..Edit::default()
        };
        (edit, start)
    });
    let far_end = build(&mut world, &mut town, far, 100.0, 400.0);
    build(&mut world, &mut town, far_end, 200.0, 400.0);
    let joined: Vec<bool> = (town.new_roads(world.graph(), world.tick()).iter())
        .map(|road| road.joined)
        .collect();
    assert_eq!(joined, [true, false, false]);
}

#[test]
fn freight_and_bus_passes_count_a_continuous_crossing_once() {
    use crate::vehicle::VehicleClass::*;
    let (world, mut town) = street_town();
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let first = SegmentId(0);
    let second = SegmentId(1);
    town.built.push((vec![first, second], 0));
    for class in [Van, Truck, Bus, Car] {
        town.feedback.pass(&town.built, None, first, class, 1);
        town.feedback
            .pass(&town.built, Some(first), second, class, 2);
    }
    town.built[0].0.pop();
    let note = town.new_roads(world.graph(), 2).remove(0).said();
    assert!(
        note.contains("2 freight") && note.contains("1 bus"),
        "{note}"
    );
    assert!(!note.contains("No recorded"));
}

#[test]
fn recurring_queue_survives_midnight_and_loses_focus_after_demolition() {
    let mut graph = street();
    let east = graph.segment(SegmentId(0)).to;
    let north = graph.add_node(300., -200.);
    let (exit, _) = graph.add_road(east, north, 10.);
    let south = graph.add_node(300., 200.);
    graph.add_road(east, south, 10.);
    let entry = graph.in_edges(east)[0];
    let mut evidence = super::super::feedback::Feedback::default();
    evidence.queue(&graph, entry, exit, 8, 10);
    evidence.queue(&graph, entry, exit, 3, 20);
    evidence.midnight();
    let peak = evidence.peak(&graph).unwrap();
    assert_eq!((peak.queue, peak.node), (8, Some(east.0)));
    graph.remove_segment(SegmentId(0));
    assert_eq!(evidence.peak(&graph).unwrap().node, None);
}

#[test]
fn actual_vehicle_classes_reach_the_road_note() {
    use crate::vehicle::VehicleClass::*;
    let mut graph = Graph::new();
    let a = graph.add_node(0., 0.);
    let b = graph.add_node(100., 0.);
    let c = graph.add_node(200., 0.);
    let (one, _) = graph.add_road(a, b, 10.);
    let (two, _) = graph.add_road(b, c, 10.);
    let mut town = Town::new();
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    town.built
        .push((vec![graph.edge(one).segment, graph.edge(two).segment], 0));
    let mut world = World::new(graph);
    for class in [Van, Truck, Bus, Car] {
        world
            .spawn_way_with(
                Way {
                    edges: vec![one, two],
                    start: 20.,
                    stop: 80.,
                },
                0.,
                class,
            )
            .unwrap();
        let mut seen = Vec::new();
        for _ in 0..ticks(50.) {
            town.step(&mut world);
            seen.extend(world.passes.iter().map(|p| p.2));
            if world.vehicle_count() == 0 {
                break;
            }
        }
        assert_eq!(seen, vec![class, class]);
    }
    let note = town.new_roads(world.graph(), world.tick()).remove(0);
    assert_eq!(
        note.passes,
        Passes {
            freight: 2,
            buses: 1
        }
    );
    assert_eq!(note.said(), "2 freight passes · 1 bus pass");
}
