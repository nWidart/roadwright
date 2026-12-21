use super::*;
use crate::town::tests::{put, street};
use VehicleClass::*;

#[test]
fn compare_light_traffic_bus_and_freight() {
    for (class, count) in [
        (Car, 8),
        (Van, 4),
        (Bus, 1),
        (Truck, 1),
        (Truck, 2),
        (Truck, 3),
        (Car, 16),
    ] {
        let mut sample = Sample::default();
        for _ in 0..count {
            sample.add(class);
        }
        let heavy_only = sample.trucks as f32 * 4.;
        println!(
            "{class:?} x{count}: weighted={} truck-only={heavy_only} local={} control=0",
            sample.weight(),
            sample.penalty()
        );
        if count <= 2 || class == Van || count == 8 {
            assert_eq!(sample.penalty(), 0.);
        }
        if class == Truck && count == 3 {
            assert!(sample.penalty() >= 2. * HEARD_ROAD);
        }
    }
    let mut bus = Sample::default();
    bus.add(Bus);
    let mut cars = Sample::default();
    for _ in 0..16 {
        cars.add(Car);
    }
    assert!(bus.penalty() < cars.penalty());
}

#[test]
fn empty_boulevard_has_a_smaller_baseline_and_no_letter() {
    use crate::{curve::Bezier, graph::Lanes};
    let mut graph = street();
    let [a, b] = [0., 300.].map(|x| graph.add_node(x, -48.));
    graph.add_segment_with(
        a,
        b,
        Bezier::straight(graph.node(a).pos, graph.node(b).pos),
        70. / 3.6,
        Lanes::two_way(3),
    );
    let mut town = Town::new();
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    put(&mut town, &graph, 220., 12., Model::SmallOffice);
    town.set_deck_enabled(true);
    town.settle(&graph, 1);
    let mut world = World::new(graph);
    assert!((town.road_noise(home, &world) - 0.12).abs() < 1e-6);
    town.set_generated_play(true);
    assert!((town.road_noise(home, &world) - 0.045).abs() < 1e-6);
    while day(world.tick()) < 2 {
        town.step(&mut world);
    }
    assert!(town.letters.is_empty());
}

#[test]
fn minute_crosses_midnight_and_expires() {
    let mut record = Record::default();
    let midnight = step_at(2, 0.);
    for seconds in [50., 25.] {
        record.pass(midnight - ticks(seconds), Truck);
    }
    assert_eq!(record.pass(midnight + ticks(5.), Truck).trucks, 3);
    assert_eq!(record.recent(midnight + ticks(10.)).trucks, 2);
    assert_eq!(record.recent(midnight + ticks(65.)).trucks, 0);
}

#[test]
fn occupied_street_keeps_daytime_noise_through_reload() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    put(&mut town, &graph, 220., 12., Model::SmallOffice);
    town.settle(&graph, 2);
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    let tick = world.tick();
    for _ in 0..3 {
        town.exposure
            .homes
            .entry(home)
            .or_default()
            .pass(tick, Truck);
    }
    assert!(town.road_noise(home, &world) >= 2. * HEARD_ROAD);
    let bytes = crate::save::save(&world, &town);
    (world, town) = crate::save::load(&bytes).unwrap();
    assert_eq!(town.road_noise(home, &world), 0.);
    town.set_generated_play(true);
    assert!(town.road_noise(home, &world) >= 2. * HEARD_ROAD);
    let note = town.report(&world, home).unwrap();
    assert!(
        note.needs
            .iter()
            .any(|line| line.why.contains("Street estimate"))
    );
    while day(world.tick()) < 2 {
        town.step(&mut world);
    }
    let writer = town
        .letters
        .iter()
        .find(|l| l.subject == letters::Subject::Noise)
        .unwrap()
        .writer;
    let neighbour = town
        .residents(home)
        .into_iter()
        .find(|&p| p != writer)
        .unwrap();
    town.drop_letter(neighbour);
    assert!(town.exposure.homes[&home].complaint.is_some());
    assert!(
        town.letters(world.graph(), world.tick())
            .iter()
            .any(|l| l.pin() == town.building(home).unwrap().pos && l.said().contains("noise"))
    );
}

#[test]
fn legacy_town_starts_without_samples() {
    let (world, mut town) = crate::town::tests::street_town();
    town.set_deck_enabled(true);
    let mut bytes = crate::save::save(&world, &town);
    town.strip_exposure(&mut bytes);
    let bytes = crate::save::tests::as_version(&bytes, crate::save::LAND);
    let (_, loaded) = crate::save::load(&bytes).unwrap();
    assert!(loaded.exposure.homes.is_empty());
    assert_eq!(loaded.entities.len(), town.entities.len());
}

#[test]
fn actual_split_crossing_misses_empty_and_distant_doors() {
    let mut graph = Graph::new();
    let [a, b, c] = [0., 100., 300.].map(|x| graph.add_node(x, 0.));
    let (first, _) = graph.add_road(a, b, 30. / 3.6);
    let (second, _) = graph.add_road(b, c, 30. / 3.6);
    let mut town = Town::new();
    let [near, empty, far] =
        [75., 150., 252.].map(|x| put(&mut town, &graph, x, -12., Model::SmallResidential));
    for id in [near, far] {
        town.entities
            .query_one_mut::<&mut Building>(id)
            .unwrap()
            .taken = 1;
    }
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    world
        .spawn_way_with(
            Way {
                edges: vec![first, second],
                start: 10.,
                stop: 100.,
            },
            0.,
            Truck,
        )
        .unwrap();
    world.record_passes = true;
    for _ in 0..ticks(40.) {
        world.step();
        town.observe_noise(&world);
        if world.vehicle_count() == 0 {
            break;
        }
    }
    assert_eq!(town.exposure.homes[&near].recent(world.tick()).trucks, 1);
    for id in [empty, far] {
        assert!(!town.exposure.homes.contains_key(&id));
    }
}

// Hold sites and production staffing fixed on generated terrain. This isolates
// routing from the building deck, ore placement and hiring order.
#[test]
fn freight_alternatives() {
    use crate::{curve::Bezier, graph::Lanes, town::logistics::Order};
    for design in ["control", "shortcut", "one-way", "bypass", "cut"] {
        let (mut graph, mut town) = crate::maps::generated(0);
        let [a, b, c, d] = [0., 240., 540., 960.].map(|x| graph.add_node(x, 0.));
        let [e, f] = [240., 540.].map(|x| graph.add_node(x, 90.));
        let mut road = |u, v, speed: f32, lanes| {
            graph.add_segment_with(
                u,
                v,
                Bezier::straight(graph.node(u).pos, graph.node(v).pos),
                speed / 3.6,
                lanes,
            );
        };
        let both = Lanes::two_way(1);
        road(a, b, 30., both);
        road(c, d, 30., both);
        if matches!(design, "one-way" | "cut") {
            road(c, b, 30., Lanes::one_way(1));
        } else {
            road(b, c, 30., both);
        }
        if matches!(design, "one-way" | "bypass") {
            let speed = if design == "bypass" { 70. } else { 30. };
            road(b, e, speed, both);
            road(e, f, speed, both);
            road(f, c, speed, both);
        }
        // House the crews beyond the ends of the freight corridor.
        let west = graph.add_node(-180., 0.);
        let east = graph.add_node(1220., 0.);
        graph.add_road(west, a, 30. / 3.6);
        graph.add_road(d, east, 30. / 3.6);
        let mut add = |x, y, model| {
            let site = town.site_near(&graph, Vec2::new(x, y), model).unwrap();
            town.put_up(&graph, site)
        };
        let mines = [55., 145.].map(|x| add(x, 32., Model::IronMine));
        let mills = [600., 690.].map(|x| add(x, 32., Model::SteelMill));
        let shops = [770., 846., 915.].map(|x| add(x, 24., Model::LargeCommercial));
        let home = add(390., -12., Model::SmallResidential);
        add(325., -12., Model::SmallOffice);
        // Each producer has three shifts of neighbours. Keep the shops
        // staffed too so hiring does not transfer the production crew.
        let homes = [-120., -70., 1020., 1060., 1100., 1140., 1180.]
            .map(|x| add(x, -12., Model::SmallResidential));
        for (site, house) in mines.into_iter().chain(mills).chain(shops).zip(homes) {
            let count = if shops.contains(&site) { 1 } else { 3 };
            town.entities
                .query_one_mut::<&mut Building>(house)
                .unwrap()
                .places = count;
            for _ in 0..count {
                town.move_in(&graph, house, 0);
            }
            for (id, hour) in town.residents(house).into_iter().zip([6., 14., 22.]) {
                town.take_job(&graph, id, site, 0);
                town.entities
                    .query_one_mut::<&mut Person>(id)
                    .unwrap()
                    .shift = hour * HOUR;
                town.arrive_at(&graph, id, house, 0);
            }
        }
        town.set_generated_play(design != "control");
        let cost = crate::budget::network_value(&graph);
        let mut world = World::new(graph);
        let mut trucks = 0;
        let mut complaints = 0;
        let mut attendance = 0;
        let mut shifts = 0;
        let mut stale = 0;
        let mut peak = 0.;
        let mut peak_heavy = 0;
        let mut seen = false;
        for _ in 0..step_at(4, 0.) {
            let loads: Vec<_> = town.freight.active.keys().copied().collect();
            town.step(&mut world);
            if design == "control" {
                trucks += world
                    .arrivals()
                    .iter()
                    .filter(|a| {
                        loads.contains(&a.vehicle)
                            && a.legs
                                .iter()
                                .any(|l| world.graph().edge(l.edge).segment == SegmentId(2))
                    })
                    .count();
            }
            trucks += world
                .passes
                .iter()
                .filter(|p| p.1 == SegmentId(2) && p.2 == Truck)
                .count();
            if let Some(r) = town.exposure.homes.get(&home) {
                peak = f32::max(peak, r.peak.weight());
                peak_heavy = u32::max(peak_heavy, r.recent(world.tick()).trucks);
            }
            if day(world.tick()) != day(world.tick() - 1) {
                let open = town
                    .letters
                    .iter()
                    .find(|l| l.subject == letters::Subject::Noise);
                if let Some(l) = open
                    && !seen
                {
                    complaints += 1;
                    if design == "shortcut" {
                        let saved = crate::save::save(&world, &town);
                        for bypass in [false, true] {
                            check_repair(&saved, l.writer, bypass);
                        }
                    }
                }
                seen = open.is_some();
                for person in town.entities.query::<&Person>().iter() {
                    if let Some(hit) = person.shift_on(day(world.tick()) - 1) {
                        attendance += u32::from(hit);
                        shifts += 1;
                    }
                }
                stale += shops
                    .iter()
                    .filter(|&&shop| {
                        town.freight
                            .inbound
                            .get(&Order(shop, Some(Resource::Steel)))
                            .is_none_or(|h| {
                                world.tick() - h.last_tick > ticks(logistics::delivery_fresh())
                            })
                    })
                    .count();
            }
        }
        let count = |id, good| {
            town.freight
                .inbound
                .get(&Order(id, good))
                .map_or(0, |h| h.count)
        };
        let ore: u32 = mills.iter().map(|&id| count(id, None)).sum();
        let steel: u32 = shops
            .iter()
            .map(|&id| count(id, Some(Resource::Steel)))
            .sum();
        println!(
            "{design}: trucks={trucks} ore={ore} steel={steel} steel overdue={stale}/9 peak={peak} heavy peak={peak_heavy} complaints={complaints} attendance={attendance}/{shifts} cost={cost}"
        );
        if design == "shortcut" {
            assert!(complaints > 0);
            assert!(peak_heavy < 3 && peak >= COMPLAINT);
            assert!(trucks > 0);
        } else {
            assert_eq!(complaints, 0);
            if design != "control" {
                assert_eq!(trucks, 0);
            }
        }
        if design == "cut" {
            assert_eq!(ore + steel, 0);
        } else {
            assert!(ore > 0 && steel > 0);
        }
    }
}

#[test]
fn opening_farm_stays_quiet() {
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 50., 30., Model::Farm);
    let home = put(&mut town, &graph, 140., -12., Model::SmallResidential);
    put(&mut town, &graph, 240., 12., Model::SmallCommercial);
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    let mut peak = 0.;
    let mut heavy = 0;
    for _ in 0..step_at(5, 0.) {
        town.step(&mut world);
        if let Some(r) = town.exposure.homes.get(&home) {
            peak = f32::max(peak, r.peak.weight());
            heavy = u32::max(heavy, r.recent(world.tick()).trucks);
        }
        assert!(
            !town
                .letters
                .iter()
                .any(|l| l.subject == letters::Subject::Noise)
        );
    }
    println!(
        "opening farm deliveries={} peak={peak} trucks={heavy}",
        town.deliveries()
    );
    assert!(town.deliveries() > 0 && heavy > 0 && peak <= 8.);
}

fn check_repair(bytes: &[u8], writer: Entity, bypass: bool) {
    use crate::graph::{Edit, NodeId};
    let (mut world, mut town) = crate::save::load(bytes).unwrap();
    town.set_generated_play(true);
    assert!(town.noise_route(world.graph(), writer).is_some());
    let start = day(world.tick());
    world.edit(|graph| {
        let mut edit = Edit::default();
        if bypass {
            for (a, b) in [(1, 4), (4, 5), (5, 2)] {
                let (edge, _) = graph.add_road(NodeId(a), NodeId(b), 70. / 3.6);
                edit.added_segments.push(graph.edge(edge).segment);
            }
        } else {
            graph.remove_segment(SegmentId(2));
            edit.removed_segments.push(SegmentId(2));
        }
        (edit, ())
    });
    town.sync_roads(&mut world);
    let deliveries = town.deliveries();
    for _ in 0..4 {
        for _ in 0..ticks(DAY / 2.) {
            town.step(&mut world);
        }
        if day(world.tick()) == start {
            assert!(town.has_letter(writer));
        }
        let saved = crate::save::save(&world, &town);
        (world, town) = crate::save::load(&saved).unwrap();
        town.set_generated_play(true);
        assert_eq!(saved, crate::save::save(&world, &town));
        if !town.has_letter(writer) {
            break;
        }
    }
    let thanks = town.thanks(world.tick());
    println!(
        "repair bypass={bypass} days={} deliveries={} thanks={} open={}",
        day(world.tick()) - start,
        town.deliveries() - deliveries,
        thanks.len(),
        town.has_letter(writer)
    );
    assert_eq!(town.has_letter(writer), !bypass);
    assert_eq!(
        thanks
            .iter()
            .any(|t| t.subject == letters::Subject::Noise && t.paid == 0),
        bypass
    );
}

#[test]
fn split_and_undo_preserve_measured_noise_while_paused() {
    use crate::{curve::Bezier, editor::build_layout, graph::Lanes};
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    town.settle(&graph, 1);
    let mut world = World::new(graph);
    let edge = world.graph().segment(SegmentId(0)).forward[0];
    for _ in 0..3 {
        world.passes.push((
            None,
            SegmentId(0),
            Truck,
            Traversal {
                vehicle: Entity::DANGLING,
                edge,
                start: 50.,
                end: 240.,
            },
        ));
    }
    town.observe_noise(&world);
    let initial = town.environment_roads(&world);
    let before = town.road_noise(home, &world);
    assert!(before > 0.);
    world.edit(|graph| {
        let branch = Bezier::straight(Vec2::new(155., 0.), Vec2::new(155., 100.));
        (
            build_layout(graph, &[branch], 30. / 3.6, Lanes::two_way(1)),
            (),
        )
    });
    town.sync_roads(&mut world);
    assert_eq!(world.graph().live_segments().count(), 3);
    assert_eq!(town.road_noise(home, &world), before);
    // The branch carries no trucks. Both halves of the old road do.
    let strips = town.environment_roads(&world);
    let busy = strips
        .as_chunks::<7>()
        .0
        .iter()
        .filter(|strip| strip[0] == before)
        .count();
    assert_eq!(busy, 2, "{strips:?}");
    for x in [70., 145., 165., 215.] {
        assert_eq!(
            town.predicted_road(&world, Vec2::new(x, -10.)).unwrap().1,
            before
        );
    }
    assert!(world.undo());
    town.sync_roads(&mut world);
    assert_eq!(town.road_noise(home, &world), before);
    assert_eq!(town.environment_roads(&world), initial);
    assert!(world.redo());
    town.sync_roads(&mut world);
    assert_eq!(town.environment_roads(&world), strips);
    assert_eq!(world.tick(), 0);
}

#[test]
fn reject_invalid_samples_and_non_home_references() {
    use crate::save::{load, save};
    let (world, mut town) = crate::town::tests::street_town();
    let home = town.entities.query::<&Person>().iter().next().unwrap().home;
    for (id, events) in [
        (home, vec![(0, Truck); LIMIT + 1]),
        (home, vec![(1, Car)]),
        (Entity::DANGLING, vec![(0, Bus)]),
    ] {
        town.exposure.homes.clear();
        town.exposure.homes.insert(
            id,
            Record {
                events,
                ..Default::default()
            },
        );
        assert!(load(&save(&world, &town)).is_err());
    }
}

#[test]
fn busy_road_preview_and_report_use_only_crossings_at_the_plot() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    town.settle(&graph, 1);
    let mut world = World::new(graph);
    let edge = world.graph().segment(SegmentId(0)).forward[0];
    for _ in 0..3 {
        world.passes.push((
            None,
            SegmentId(0),
            Truck,
            Traversal {
                vehicle: Entity::DANGLING,
                edge,
                start: 50.,
                end: 200.,
            },
        ));
    }
    town.observe_noise(&world);
    let measured = town.road_noise(home, &world);
    assert!(measured > 0.);
    let predicted = |x| town.predicted_road(&world, Vec2::new(x, 12.)).unwrap().1;
    assert_eq!(predicted(110.), measured);
    assert_eq!(predicted(270.), 0.);
    let panel = town.report(&world, home).unwrap();
    assert!(
        panel
            .needs
            .iter()
            .any(|n| n.cost == measured && n.why.contains("3 heavy trucks"))
    );
}

#[test]
fn preexisting_noise_letter_waits_for_a_whole_day_of_evidence() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    put(&mut town, &graph, 220., 12., Model::SmallOffice);
    town.set_deck_enabled(true);
    town.settle(&graph, 1);
    let writer = town.residents(home)[0];
    let mut world = World::new(graph);
    while world.tick() + 1 < step_at(3, 0.) {
        town.step(&mut world);
    }
    town.letters.push(letters::Letter {
        writer,
        subject: letters::Subject::Noise,
        times: 0.,
        seconds: 0.,
        at_the_drive: false,
        quick: 0,
        latest: 0.,
    });
    let mut bytes = crate::save::save(&world, &town);
    town.strip_exposure(&mut bytes);
    let bytes = crate::save::tests::as_version(&bytes, crate::save::LAND);
    let (mut world, mut town) = crate::save::load(&bytes).unwrap();
    town.set_generated_play(true);
    town.step(&mut world);
    assert!(town.has_letter(writer));
    assert!(town.thanks(world.tick()).is_empty());
    while day(world.tick()) < 4 {
        town.step(&mut world);
    }
    assert!(!town.has_letter(writer));
    assert_eq!(town.thanks(world.tick()).len(), 1);
}

#[test]
fn environment_roads_only_cover_busy_stretches_in_the_last_minute() {
    let mut graph = Graph::new();
    let [a, b] = [0., 300.].map(|x| graph.add_node(x, 0.));
    let (forward, backward) = graph.add_road(a, b, 30. / 3.6);
    let mut town = Town::new();
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    for (edge, start, end) in [
        (forward, 10., 180.),
        (forward, 50., 230.),
        (backward, 120., 190.),
    ] {
        world.passes.push((
            None,
            SegmentId(0),
            Truck,
            Traversal {
                vehicle: Entity::DANGLING,
                edge,
                start,
                end,
            },
        ));
    }
    town.observe_noise(&world);
    let roads = town.environment_roads(&world);
    assert_eq!(roads.len(), 7, "{roads:?}");
    assert_eq!(
        roads[0],
        town.predicted_road(&world, Vec2::new(120., 10.)).unwrap().1
    );
    assert_eq!(
        roads[1],
        ROAD_REACH + world.graph().segment(SegmentId(0)).lanes().half_width()
    );
    assert_eq!(roads[2], 2.);
    assert!(
        (roads[3] - 110.).abs() < 0.01 && (roads[5] - 180.).abs() < 0.01,
        "{roads:?}"
    );
    for _ in 0..ticks(60.) {
        world.step();
    }
    assert!(town.environment_roads(&world).is_empty());
}
