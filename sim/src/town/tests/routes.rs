use super::*;

impl Mind {
    fn choose(
        &self,
        graph: &Graph,
        from: Door,
        to: Door,
        trip: (Entity, Entity),
        now: u64,
    ) -> Option<(Way, Thinking)> {
        self.choose_live(
            graph,
            (from, to),
            &mut Default::default(),
            trip,
            now,
            |_| 0.,
        )
    }
}

/// A direct street from `a` to `b`, a longer way round by `c`, and a
/// street at either end with a door on it.
fn two_ways() -> (Graph, Door, Door, EdgeId) {
    let mut graph = Graph::new();
    let points = [
        (-100.0, 0.0),
        (0.0, 0.0),
        (200.0, 0.0),
        (300.0, 0.0),
        (100.0, 80.0),
    ];
    let nodes: Vec<NodeId> = points.iter().map(|&(x, y)| graph.add_node(x, y)).collect();
    let mut road = |from: usize, to: usize| graph.add_road(nodes[from], nodes[to], 10.0).0;
    let (near, direct, far) = (road(0, 1), road(1, 2), road(2, 3));
    road(1, 4);
    road(4, 2);
    let door = |edge: EdgeId| Door {
        segment: graph.edge(edge).segment,
        along: 50.0,
    };
    let (from, to) = (door(near), door(far));
    (graph, from, to, direct)
}

#[test]
fn a_driver_keeps_to_the_usual_way_until_it_is_clearly_slower() {
    let (graph, from, to, direct) = two_ways();
    let mut scratch = hecs::World::new();
    let trip = (scratch.spawn(()), scratch.spawn(()));
    let mut mind: Mind = Mind::default();
    let drove_direct_in = |seconds: f32| Arrival {
        vehicle: trip.0,
        travel_time: seconds + 10.0,
        legs: vec![Leg {
            edge: direct,
            seconds,
            share: 1.0,
        }],
    };

    // 30 s at the limit, plus about 5 s to accelerate and brake.
    let (way, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
    assert_eq!(thinking.choice, Choice::New);
    assert!(way.edges.contains(&direct));
    assert_eq!((thinking.known, thinking.roads), (0, 3));
    assert!((thinking.empty_roads - 35.).abs() < 0.1);
    assert_eq!(thinking.expected, thinking.empty_roads);
    mind.habits.insert(trip, way.edges.clone());

    // A clear run: now it is the usual way, and a known road.
    mind.learn(&graph, trip, &drove_direct_in(21.0), 0);
    let (_, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
    assert_eq!(thinking.choice, Choice::Usual);
    assert_eq!(thinking.known, 1);
    assert!((mind.took[&trip] - 31.0).abs() < 0.01);

    // A hold-up longer than the bypass makes drivers adapt right away.
    mind.learn(&graph, trip, &drove_direct_in(36.0), 0);
    let (taken, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
    assert!(
        matches!(thinking.choice, Choice::Changed(saving) if saving > 0.0),
        "{thinking:?}"
    );
    assert!(!taken.edges.contains(&direct));
    assert_eq!(taken.edges.len(), 4);
}

#[test]
fn a_driver_goes_back_to_a_road_they_gave_up_only_after_days_away_from_it() {
    let (graph, from, to, direct) = two_ways();
    let mut scratch = hecs::World::new();
    let trip = (scratch.spawn(()), scratch.spawn(()));
    let mut mind: Mind = Mind::default();
    let day = |day: u32| ticks(day as f32 * DAY);
    // A drive along `edges` on which each lane takes `seconds`, or as
    // long as it does at its speed limit.
    let drove = |edges: &[EdgeId], seconds: Option<f32>| Arrival {
        vehicle: trip.0,
        travel_time: 60.0,
        legs: edges
            .iter()
            .map(|&edge| Leg {
                edge,
                seconds: seconds.unwrap_or(graph.free_flow_time(edge)),
                share: 1.0,
            })
            .collect(),
    };

    // The direct street is the usual way, until a hold-up of 50 s on it
    // sends them the way round.
    let (usual, _) = mind.choose(&graph, from, to, trip, 0).unwrap();
    mind.habits.insert(trip, usual.edges.clone());
    mind.learn(&graph, trip, &drove(&[direct], Some(70.0)), 0);
    let (round, thinking) = mind.choose(&graph, from, to, trip, 0).unwrap();
    assert!(
        matches!(thinking.choice, Choice::Changed(_)),
        "{thinking:?}"
    );
    assert!(!round.edges.contains(&direct));
    mind.habits.insert(trip, round.edges.clone());

    // They drive the way round once a day and it is always clear. The
    // hold-up fades, and one day the direct street looks worth trying.
    let mut back_on = None;
    for today in 0..30 {
        mind.learn(&graph, trip, &drove(&round.edges, None), day(today));
        let (taken, thinking) = mind.choose(&graph, from, to, trip, day(today)).unwrap();
        if taken.edges.contains(&direct) {
            assert!(
                matches!(thinking.choice, Choice::Changed(_)),
                "{thinking:?}"
            );
            back_on = Some(today);
            break;
        }
        assert_eq!(taken.edges, round.edges, "day {today}");
    }
    // With fast adaptation, the hold-up fades quickly so they retry
    // the direct street within a couple of days.
    let back_on = back_on.expect("goes back in the end");
    assert!((1..=3).contains(&back_on), "back on day {back_on}");
    assert_eq!(mind.delays[&direct].seconds, 50.0);
    let left = mind.delays[&direct].at(day(back_on));
    assert!(left < 6.0, "{left} s left");

    // The street is clear now. They take it in, starting from what was
    // left of the hold-up and not from all of it, and stay.
    mind.habits.insert(trip, usual.edges.clone());
    mind.learn(&graph, trip, &drove(&usual.edges, None), day(back_on));
    assert!(mind.delays[&direct].seconds < left);
    let tomorrow = day(back_on + 1);
    let (taken, thinking) = mind.choose(&graph, from, to, trip, tomorrow).unwrap();
    assert_eq!(thinking.choice, Choice::Usual);
    assert_eq!(taken.edges, usual.edges);
}

#[test]
fn drivers_alone_on_the_roads_take_about_the_time_reckoned_for_them() {
    let mut world = World::new(maps::demo());
    let town = demo(world.graph());
    let commutes: Vec<(Door, Door)> = people(&town)
        .iter()
        .filter_map(|person| Some((person.home, person.work?)))
        .map(|(home, work)| {
            let door = |building| town.building(building).unwrap().door;
            (door(home), door(work))
        })
        .take(60)
        .collect();
    assert_eq!(commutes.len(), 60);

    let (mut took, mut alone, mut empty_roads) = (0.0, 0.0, 0.0);
    for (from, to) in commutes {
        let trip = (Entity::DANGLING, Entity::DANGLING);
        let chosen = Mind::default().choose(world.graph(), from, to, trip, 0);
        let (way, thinking) = chosen.unwrap();
        empty_roads += way.time(world.graph(), |lane| world.graph().free_flow_time(lane));
        world.spawn_way(way, 0.0).unwrap();
        took += loop {
            world.step();
            if let Some(arrival) = world.arrivals().first() {
                break arrival.travel_time;
            }
        };
        alone += thinking.empty_roads;
    }
    // A drive takes a good deal longer than its roads do at their speed
    // limits, and that is allowed for.
    assert!(took > 1.15 * empty_roads, "{took} s, {empty_roads} s");
    assert!(
        (0.95..1.05).contains(&(took / alone)),
        "{took} s, {alone} s"
    );
}

#[test]
fn a_few_slow_drives_at_a_quiet_hour_do_not_make_the_town_slow() {
    let mut world = World::new(Graph::new());
    let mut town = Town::new();
    assert_eq!(town.commute(world.tick()), None);

    // Each drive counts by its own multiple, and a very slow one counts
    // as no slower than `MOST_SLOWNESS`.
    town.count_drive(20.0, 20.0);
    town.count_drive(120.0, 60.0);
    town.count_drive(400.0, 40.0);
    let commute = town.commute(world.tick()).unwrap();
    assert!((commute - (1.0 + 2.0 + MOST_SLOWNESS) / 3.0).abs() < 1e-5);
    let mut town = Town::new();

    // A rush hour in which drives take half as long again as alone.
    for _ in 0..150 {
        town.count_drive(60.0, 40.0);
    }
    assert!((town.commute(world.tick()).unwrap() - 1.5).abs() < 0.01);
    // Three quiet hours, and then the last few get out of a queue that
    // held each of them up for two minutes.
    for _ in 0..ticks(3.0 * HOUR) {
        town.step(&mut world);
    }
    assert!((town.commute(world.tick()).unwrap() - 1.5).abs() < 0.01);
    for _ in 0..8 {
        town.count_drive(160.0, 40.0);
    }
    let commute = town.commute(world.tick()).unwrap();
    assert!((1.6..1.75).contains(&commute), "{commute}");

    // A rush hour in which everyone is held up like that does show.
    for _ in 0..150 {
        town.count_drive(160.0, 40.0);
    }
    let commute = town.commute(world.tick()).unwrap();
    assert!(commute > SLOW_COMMUTE + 0.5, "{commute}");
    // And is forgotten after a few days of clear roads.
    for _ in 0..3 {
        for _ in 0..ticks(DAY) {
            town.step(&mut world);
        }
        for _ in 0..150 {
            town.count_drive(44.0, 40.0);
        }
    }
    let commute = town.commute(world.tick()).unwrap();
    assert!((1.1..1.2).contains(&commute), "{commute}");
}

#[test]
fn the_demo_town_does_not_find_its_drives_too_slow_on_its_first_morning() {
    let mut world = World::new(maps::demo_country());
    let mut town = demo(world.graph());
    let mut slowest: f32 = 0.0;
    // Through the rush hour and on to the quiet middle of the day.
    while clock(world.tick()) < 13.0 * HOUR {
        town.step(&mut world);
        assert_ne!(town.growth, Growth::SlowCommutes);
        slowest = slowest.max(town.commute(world.tick()).unwrap_or(0.0));
    }
    // There is a queue or two in the rush hour, and it shows, but most
    // people get to work with little trouble. Most of those who live
    // here start work on the second day, so the queues are short.
    assert!((1.03..SLOW_COMMUTE - 0.3).contains(&slowest), "{slowest}");
}

#[test]
fn live_costs_are_read_once_per_lane_and_again_for_each_driver() {
    let (graph, from, to, direct) = two_ways();
    let mut ids = hecs::World::new();
    let trip = (ids.spawn(()), ids.spawn(()));
    let mind = Mind::default();
    let mut routing = super::super::memory::Routing::default();
    for delay in [0., 100., 0.] {
        let read = std::cell::RefCell::new(std::collections::HashSet::new());
        let (way, thinking) = mind
            .choose_live(&graph, (from, to), &mut routing, trip, 0, |edge| {
                assert!(
                    read.borrow_mut().insert(edge),
                    "cost read twice for {edge:?}"
                );
                if edge == direct { delay } else { 0. }
            })
            .unwrap();
        assert_eq!(way.edges.contains(&direct), delay == 0.);
        assert!((thinking.empty_roads - 35.).abs() < 0.1);
    }
}

#[test]
fn free_flow_estimates_follow_changed_roads_and_doors() {
    let (graph, from, to, direct) = two_ways();
    let mut town = Town::new();
    let mut world = World::new(graph);
    let initial = town.routing.empty_time(world.graph(), from, to).unwrap();
    let moved = Door { along: 70., ..from };
    assert_ne!(
        town.routing.empty_time(world.graph(), moved, to),
        Some(initial)
    );
    let road = world.graph().edge(direct).segment;
    world.edit(|graph| (crate::editor::demolish(graph, road), ()));
    town.sync_roads(&mut world);
    let changed = town.routing.empty_time(world.graph(), from, to).unwrap();
    assert!(changed > initial);
    world.undo();
    town.sync_roads(&mut world);
    assert_eq!(
        town.routing.empty_time(world.graph(), from, to),
        Some(initial)
    );
}

#[test]
fn empty_catalogue_roads_score_close_to_free_flow() {
    for (turn, distance) in [(false, 200.), (true, 100.), (true, 200.)] {
        let drive = |name| {
            let road = crate::catalogue::road_named(name);
            let mut graph = Graph::new();
            let a = graph.add_node(-10., 0.);
            let b = graph.add_node(distance + if turn { 0. } else { 10. }, 0.);
            let c = graph.add_node(distance, distance + 10.);
            let mut add = |from, to| {
                let line = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
                graph.add_segment_with(from, to, line, road.speed as f32 / 3.6, road.lanes)
            };
            let first = add(a, b);
            let from = Door {
                segment: first,
                along: 10.,
            };
            let to = if turn {
                Door {
                    segment: add(b, c),
                    along: distance,
                }
            } else {
                Door {
                    segment: first,
                    along: distance + 10.,
                }
            };
            let trip = (Entity::DANGLING, Entity::DANGLING);
            let (way, thinking) = Mind::default().choose(&graph, from, to, trip, 0).unwrap();
            let lane = way.edges[0];
            let mut world = World::new(graph);
            world.spawn_way(way, 0.).unwrap();
            while world.arrivals().is_empty() && world.time() < 90. {
                world.step();
            }
            let took = world.arrivals()[0].travel_time;
            let alone = thinking.empty_roads;
            let mut town = Town::new();
            let live = town.traffic_flow(&world);
            town.count_drive(took, alone);
            let score = town.traffic_flow(&world);
            assert!(
                (0.95..1.05).contains(&(took / alone)),
                "{name}: {took} vs {alone}"
            );
            if turn {
                // Departure covers over 90% of the lane, so it leaves
                // a measurable delay even with nobody else on the road.
                assert!(world.flow(lane) > 0. && world.delay(lane) > 1.);
                assert!(live > 0.95, "{name}: {live}");
            }
            assert!(score > 0.95, "{name}: {score}");
            (took, score)
        };
        let (before, avenue) = drive("Avenue");
        let (after, boulevard) = drive("Boulevard");
        assert!(after < before, "{before} vs {after}");
        assert!(boulevard >= avenue - 0.01, "{avenue} vs {boulevard}");
    }
}
