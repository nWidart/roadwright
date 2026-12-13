use super::*;

#[test]
fn the_town_remembers_the_most_people_it_has_had() {
    let (world, mut town) = street_town();
    let summary = town.summary(&world);
    let most = summary.people;
    assert!(most >= 16);
    assert_eq!(summary.most_people, most);
    assert_eq!(summary.drive_time, None);

    // Pulling down homes empties them, but the milestones reached stay.
    let homes: Vec<Entity> = town
        .entities
        .query::<(Entity, &Building)>()
        .iter()
        .filter(|(_, building)| building.kind == Kind::Residential)
        .map(|(id, _)| id)
        .collect();
    for home in homes {
        town.remove(world.graph(), home, world.tick());
    }
    let summary = town.summary(&world);
    assert_eq!(summary.people, 0);
    assert_eq!(summary.most_people, most);

    // Drives give an average time.
    town.count_drive(30.0, 20.0);
    town.count_drive(50.0, 40.0);
    let summary = town.summary(&world);
    assert_eq!(summary.drive_time, Some(40.0));
}

#[test]
fn people_with_nowhere_to_have_fun_get_bored_until_there_is_somewhere() {
    let (mut world, mut town) = street_town();
    run_until(&mut town, &mut world, 4, 12.0 * HOUR);
    let happiness = town.summary(&world).happiness.unwrap();
    assert!(happiness < BORED, "{happiness}");
    // There are jobs to move here for, and nobody comes.
    put(&mut town, world.graph(), 280.0, 12.0, Model::MediumOffice);
    for _ in 0..GROW_EVERY {
        town.step(&mut world);
    }
    assert_eq!(town.growth, Growth::Bored);
    assert_eq!(town.growth.to_string(), "Not growing: people are bored");
    let anyone = people(&town)[0].clone();
    let text = town
        .describe(&world, town.residents(anyone.home)[0])
        .unwrap();
    assert!(text.contains("Bored"), "{text}");

    // A café: people drive there after work, and are happy for a while.
    let cafe = put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
    run_until(&mut town, &mut world, 6, 12.0 * HOUR);
    // Less the noise of the workshops across the street.
    let happiness = town.summary(&world).happiness.unwrap();
    assert!(happiness > WANTS_OUT - 0.1 - 0.05, "{happiness}");
    assert_ne!(town.growth, Growth::Bored);
    assert!(people(&town).iter().all(|person| person.fun_at > 0));
    assert!(town.visitors(cafe) <= 8);
}

#[test]
fn a_factory_has_one_early_shift_and_is_noisy_for_the_homes_near_it() {
    let graph = street();
    let mut town = Town::new();
    let factory = put(&mut town, &graph, 150.0, 30.0, Model::SteelMill);
    let near = put(&mut town, &graph, 150.0, -12.0, Model::MediumResidential);
    let far = put(&mut town, &graph, 280.0, -12.0, Model::MediumResidential);
    town.settle(&graph, 12);
    assert_eq!(
        town.building(near).unwrap().noisy_work,
        Some(Model::SteelMill)
    );
    assert!(town.building(near).unwrap().air_pollution > 0.1);
    assert_eq!(town.building(far).unwrap().noisy_work, None);
    let world = World::new(graph);
    for person in people(&town) {
        assert_eq!(person.work, Some(factory));
        assert!(
            (6.0 * HOUR..=6.5 * HOUR).contains(&person.shift),
            "{person:?}"
        );
        let home = town.building(person.home).unwrap();
        let expected = (NEW_IN_TOWN - home.work_noise() - home.air_pollution).max(0.0);
        assert!((town.mood(&person, &world) - expected).abs() < 1e-5);
    }
    let about = town.describe_building(&world, near).unwrap();
    assert!(about.contains("A steel mill is near: noisy."), "{about}");
    assert!(about.contains("Air pollution nearby."), "{about}");
}

#[test]
fn someone_new_in_a_cottage_is_all_right_and_would_like_to_go_out() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 150.0, -12.0, Model::SmallResidential);
    put(&mut town, &graph, 150.0, 12.0, Model::MediumOffice);
    town.settle(&graph, 1);
    let world = World::new(graph);
    let id = town.residents(home)[0];
    let person = town.entities.get::<&Person>(id).unwrap().clone();
    // Their garden makes them happier, but they still go out.
    assert!(town.mood(&person, &world) >= WANTS_OUT);
    assert!(town.mood_out(&person, &world, person.fun_left(world.tick())) < WANTS_OUT);
    let said = town.describe(&world, id).unwrap();
    assert!(said.contains("All right. Would like to go out."), "{said}");
}

#[test]
fn a_workshop_is_a_little_noisy_for_the_homes_right_by_it() {
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 150.0, 20.0, Model::CopperFactory);
    let near = put(&mut town, &graph, 150.0, -12.0, Model::MediumResidential);
    let far = put(&mut town, &graph, 280.0, -12.0, Model::MediumResidential);
    put(&mut town, &graph, 40.0, 12.0, Model::MediumOffice);
    town.settle(&graph, 24);
    assert_eq!(
        town.building(near).unwrap().noisy_work,
        Some(Model::CopperFactory)
    );
    assert_eq!(town.building(far).unwrap().noisy_work, None);
    let world = World::new(graph);
    let mood = |home| home_mood(&town, &world, home);
    assert!(mood(far) > mood(near) + 0.2);
    let about = town.describe_building(&world, near).unwrap();
    assert!(
        about.contains("A copper factory is near: noisy."),
        "{about}"
    );
}

/// A street east from the origin with terraces on its north side at
/// x = 50 and x = 250, and a road of `lanes` at `kmh` behind the first,
/// 48 m north of the street and 200 m long, joined to nothing. Returns
/// the world, the town, the two homes and the lanes of the road behind.
fn homes_by_a_road(lanes: Lanes, kmh: f32) -> (World, Town, Entity, Entity, SegmentId) {
    let mut graph = street();
    let middle = graph.add_node(100.0, -48.0);
    let behind = road(&mut graph, (0.0, -48.0), middle, lanes, kmh);
    road(&mut graph, (200.0, -48.0), middle, lanes, kmh);
    let mut town = Town::new();
    let near = put(&mut town, &graph, 50.0, -12.0, Model::MediumResidential);
    let far = put(&mut town, &graph, 250.0, -12.0, Model::MediumResidential);
    put(&mut town, &graph, 150.0, 12.0, Model::LargeOffice);
    town.end_stroke();
    town.settle(&graph, 12);
    (World::new(graph), town, near, far, behind)
}

/// A straight road from a new node at `from` to `to`, with `lanes` at
/// `kmh`.
fn road(graph: &mut Graph, from: (f32, f32), to: NodeId, lanes: Lanes, kmh: f32) -> SegmentId {
    let from = graph.add_node(from.0, from.1);
    let curve = Bezier::straight(graph.node(from).pos, graph.node(to).pos);
    graph.add_segment_with(from, to, curve, kmh / 3.6, lanes)
}

fn home_mood(town: &Town, world: &World, home: Entity) -> f32 {
    let person = people(town)
        .into_iter()
        .find(|person| person.home == home)
        .unwrap();
    town.mood(&person, world)
}

#[test]
fn a_home_beside_a_boulevard_is_less_happy_than_one_beside_a_street() {
    // A street at 30 behind a home makes no noise.
    let (world, town, near, far, _) = homes_by_a_road(Lanes::two_way(1), 30.0);
    assert_eq!(town.road_noise(near, &world), 0.0);
    assert!((home_mood(&town, &world, near) - home_mood(&town, &world, far)).abs() < 1e-6);

    // An empty boulevard does, a little.
    let (mut world, mut town, near, far, behind) = homes_by_a_road(Lanes::two_way(3), 70.0);
    let quiet = town.road_noise(near, &world);
    assert!((quiet - ROAD_NOISE * EMPTY_ROAD).abs() < 1e-6, "{quiet}");
    assert_eq!(town.road_noise(far, &world), 0.0);
    let lost = home_mood(&town, &world, far) - home_mood(&town, &world, near);
    assert!((lost - quiet).abs() < 1e-6, "{lost}");
    let about = town.describe_building(&world, near).unwrap();
    assert!(about.contains("A busy road is near: noisy."), "{about}");
    assert!(
        !town
            .describe_building(&world, far)
            .unwrap()
            .contains("road")
    );

    // A busy one hurts more.
    let lanes = world.graph().segment(behind).forward.clone();
    let next = world.graph().edge(lanes[0]).to;
    let on = world
        .graph()
        .out_edges(next)
        .iter()
        .copied()
        .find(|&edge| world.graph().edge(edge).segment != behind)
        .unwrap();
    while world.time() < 120.0 {
        if world.tick().is_multiple_of(20) {
            let _ = world.spawn(vec![lanes[0], on]);
        }
        world.step();
    }
    let busy = town.road_noise(near, &world);
    assert!(busy > 1.5 * quiet, "{quiet} then {busy}");

    // Taking the road away takes the noise away too.
    world.edit(|graph| (crate::editor::demolish(graph, behind), ()));
    town.step(&mut world);
    assert_eq!(town.road_noise(near, &world), 0.0);
    // An undo brings it back, even when something was built in
    // between, which made the home look round without the road.
    put(
        &mut town,
        world.graph(),
        280.0,
        12.0,
        Model::SmallCommercial,
    );
    assert!(world.undo());
    town.step(&mut world);
    assert!(town.road_noise(near, &world) > 0.0);
}

#[test]
fn a_home_pushed_back_out_of_hearing_is_not_made_noisy() {
    let mut graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 150.0, -12.0, Model::SmallResidential);
    town.end_stroke();
    // The street made much wider at the same speed, which pushes the
    // home back, and a boulevard beyond the street, which the home
    // would hear from where it stands now but not from where it goes.
    let street = graph.live_segments().next().unwrap();
    let mut edit = crate::editor::demolish(&mut graph, street);
    let west = graph.add_node(0.0, 0.0);
    let wide = road(&mut graph, (300.0, 0.0), west, Lanes::two_way(3), 36.0);
    let end = graph.add_node(300.0, 32.0);
    let boulevard = road(&mut graph, (0.0, 32.0), end, Lanes::two_way(3), 70.0);
    edit.added_segments.extend([wide, boulevard]);
    let pos = town.building(home).unwrap().pos;
    assert!(hears(&graph, boulevard, pos));
    let room = town.make_room(&graph, &edit);
    let (_, site) = room.moved.iter().find(|(id, _)| *id == home).unwrap();
    assert!(!hears(&graph, boulevard, site.pos));
    assert_eq!(room.noisy, []);
}

#[test]
fn cutting_or_slowing_a_loud_road_makes_no_home_noisy() {
    // The road behind the homes, put in again in two pieces with
    // `lanes` at `kmh`, as a road drawn across it or an upgrade does.
    // The homes it would make noisy, and the home beside it.
    let rebuilt = |was: (Lanes, f32), lanes: Lanes, kmh: f32| {
        let (world, town, near, _, behind) = homes_by_a_road(was.0, was.1);
        let mut trial = world.graph().clone();
        let to = trial.segment(behind).to;
        let mut edit = crate::editor::demolish(&mut trial, behind);
        let middle = trial.add_node(50.0, -48.0);
        let curve = Bezier::straight(trial.node(middle).pos, trial.node(to).pos);
        edit.added_segments.extend([
            road(&mut trial, (0.0, -48.0), middle, lanes, kmh),
            trial.add_segment_with(middle, to, curve, kmh / 3.6, lanes),
        ]);
        (town.make_room(&trial, &edit).noisy, near)
    };
    let boulevard = (Lanes::two_way(3), 70.0);
    let (noisy, _) = rebuilt(boulevard, Lanes::two_way(3), 70.0);
    assert_eq!(noisy, []);
    let (noisy, _) = rebuilt(boulevard, Lanes::two_way(2), 50.0);
    assert_eq!(noisy, []);
    // Made louder, it does make the home noisy.
    let (noisy, near) = rebuilt((Lanes::two_way(2), 50.0), Lanes::two_way(3), 70.0);
    assert_eq!(noisy, [near]);
}

#[test]
fn the_road_tool_shows_the_homes_a_new_fast_road_would_make_noisy() {
    let (world, town, near, _, _) = homes_by_a_road(Lanes::two_way(1), 30.0);
    let lay = |kmh: f32, lanes: Lanes| {
        let mut trial = world.graph().clone();
        let end = trial.add_node(200.0, -45.0);
        let road = road(&mut trial, (0.0, -45.0), end, lanes, kmh);
        let edit = Edit {
            added_segments: vec![road],
            ..Edit::default()
        };
        town.make_room(&trial, &edit)
    };
    let room = lay(70.0, Lanes::two_way(3));
    assert_eq!(room.noisy, vec![near]);
    assert!(
        room.said().contains(&"1 home made noisy".to_string()),
        "{:?}",
        room.said()
    );
    assert!(lay(30.0, Lanes::two_way(1)).noisy.is_empty());
}

#[test]
fn a_buffer_between_homes_and_businesses_removes_the_penalty_in_the_preview_and_in_play() {
    for model in [
        Model::SmallOffice,
        Model::MediumOffice,
        Model::LargeOffice,
        Model::SmallCommercial,
        Model::MediumCommercial,
        Model::LargeCommercial,
    ] {
        let world = World::new(street());
        let mut town = Town::new();
        put(&mut town, world.graph(), 80., -15., model);
        let site = town
            .site_near(world.graph(), Vec2::new(80., 12.), Model::SmallResidential)
            .unwrap();
        let (needs, _) = town.site_outlook(&world, site, None, true);
        let noise = |needs: &[Need]| {
            needs
                .iter()
                .find(|n| n.kind == PenaltyKind::NoisePollution)
                .unwrap()
                .cost
        };
        let penalty = noise(&needs);
        assert!(penalty > 0.02, "{model:?}");
        let near = town.place(world.graph(), site).unwrap();
        let far = put(&mut town, world.graph(), 240., 12., Model::SmallResidential);
        assert_eq!(noise(&town.needs(&world, near)), penalty);
        assert_eq!(noise(&town.needs(&world, far)), 0.);
        if model == Model::LargeCommercial {
            assert!(town.building(near).unwrap().air_pollution > 0.02);
            assert_eq!(town.building(far).unwrap().air_pollution, 0.);
        }
    }
}
