use super::*;

#[test]
fn a_place_of_work_that_stays_empty_for_three_days_closes() {
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
    let busy = put(&mut town, &graph, 100.0, 12.0, Model::SmallOffice);
    town.end_stroke();
    town.settle(&graph, 8);
    // Player-placed workplaces stay open even when empty so deck
    // buildings are never lost permanently.
    let empty = put(&mut town, &graph, 200.0, 12.0, Model::SmallOffice);
    town.end_stroke();
    assert_eq!(town.census().jobs, 8);
    let looks_a_day = (DAY / (GROW_EVERY as f32 * DT)).round() as u32;
    let rate = Rate {
        for_jobs: 5.0,
        happiness: 1.0,
        drives: 1.0,
    };
    town.growth = Growth::Growing(rate);
    for _ in 0..4 * looks_a_day {
        town.close_empty_work(&graph);
    }
    let stood = town.building(empty).unwrap();
    assert!(!stood.closed());
    assert!(!town.building(busy).unwrap().closed());
    assert_eq!(town.census().jobs, 8);

    // Taking back the stroke that put it up takes it away; doing it
    // again puts up an open one.
    assert!(town.undo(&graph, 0));
    assert_eq!(town.building_at(stood.pos), None);
    assert!(town.redo(&graph, 0));
    let again = town.building_at(stood.pos).unwrap();
    assert!(!town.building(again).unwrap().closed());
    assert_eq!(town.census().jobs, 8);
}

#[test]
fn a_home_by_a_park_still_goes_out_now_and_then() {
    let (mut world, mut town) = street_town();
    put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
    put(
        &mut town,
        world.graph(),
        280.0,
        12.0,
        Model::SmallCommercial,
    );
    town.end_stroke();
    let start = world.tick();
    run_until(&mut town, &mut world, 4, 0.0);
    let went_out = people(&town)
        .iter()
        .filter(|person| person.fun_at > start)
        .count();
    assert!(went_out > 0, "residents went out shopping");
    // Small residential homes keep the good of their gardens all the while.
    for cottage in people(&town) {
        let home = town.building(cottage.home).unwrap();
        if home.model != Model::SmallResidential {
            continue;
        }
        let garden = town.mood(&cottage, &world)
            - town.mood_out(&cottage, &world, cottage.fun_left(world.tick()));
        assert!((garden - GARDEN).abs() < 1e-5, "{garden}");
    }
}

#[test]
fn people_take_the_job_with_the_quicker_drive_not_the_nearer_one() {
    // A street, and a back street joined to it only at its east end.
    let mut graph = Graph::new();
    let corners = [(0.0, 0.0), (300.0, 0.0), (300.0, 60.0), (0.0, 60.0)];
    let nodes: Vec<NodeId> = (corners.iter())
        .map(|&(x, y)| graph.add_node(x, y))
        .collect();
    for pair in nodes.windows(2) {
        graph.add_road(pair[0], pair[1], 10.0);
    }
    let mut town = Town::new();
    let flats = put(&mut town, &graph, 30.0, -12.0, Model::LargeResidential);
    // Just across from the flats as the crow flies, but the drive goes
    // round by the east end.
    let behind = put(&mut town, &graph, 30.0, 76.0, Model::MediumOffice);
    // Further away, on the same street.
    let along = put(&mut town, &graph, 220.0, 12.0, Model::MediumOffice);
    let pos = |id| town.building(id).unwrap().pos;
    assert!(pos(flats).distance(pos(behind)) < pos(flats).distance(pos(along)));
    for _ in 0..8 {
        town.move_in(&graph, flats, 0);
    }
    town.hire(&graph, 0);
    let works_at = |work| {
        (people(&town).iter())
            .filter(|person| person.work == Some(work))
            .count()
    };
    assert!(works_at(along) >= 6, "{} along", works_at(along));
    assert_eq!(works_at(along) + works_at(behind), 8);
}

#[test]
fn newcomers_move_into_the_home_with_room_nearest_work() {
    let graph = street();
    let mut town = Town::new();
    let far = put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
    put(&mut town, &graph, 260.0, 12.0, Model::SmallOffice);
    let near = put(&mut town, &graph, 260.0, -12.0, Model::MediumResidential);
    town.end_stroke();
    let world = World::new(graph);
    town.grow(&world, Some(3));
    assert!(town.building(near).unwrap().taken > 0);
    assert_eq!(town.building(far).unwrap().taken, 0);
}

#[test]
fn someone_bored_for_two_days_moves_out_and_leaves_nothing_behind() {
    // Nowhere to shop or go out: medium residential residents get bored.
    let graph = street();
    let mut town = Town::new();
    for x in [60.0, 150.0, 240.0] {
        put(&mut town, &graph, x, -12.0, Model::MediumResidential);
    }
    for x in [60.0, 150.0, 240.0] {
        put(&mut town, &graph, x, 12.0, Model::SmallOffice);
    }
    town.end_stroke();
    town.settle(&graph, 20);
    let mut world = World::new(graph);
    let everyone = town.summary(&world).people;
    while !people(&town)
        .iter()
        .any(|person| person.bored_since.is_some())
    {
        town.step(&mut world);
    }
    let bored = (town.entities.query::<(Entity, &Person)>().iter())
        .find(|(_, person)| person.bored_since.is_some())
        .map(|(id, _)| id)
        .unwrap();
    let said = town.describe(&world, bored).unwrap();
    assert!(said.contains("Moves out if it lasts"), "{said}");

    // Nobody leaves before two days are up.
    let first = world.tick();
    while world.tick() < first + ticks(MOVES_OUT_AFTER) - GROW_EVERY {
        town.step(&mut world);
    }
    assert_eq!(town.summary(&world).moved_out, 0);
    let homes: Vec<Entity> = people(&town).iter().map(|person| person.home).collect();
    while world.tick() < first + ticks(MOVES_OUT_AFTER + DAY / 2.0) {
        town.step(&mut world);
    }
    let summary = town.summary(&world);
    assert!(summary.moved_out > 0);
    // What they unlocked stays unlocked, and their homes stand.
    assert!(summary.people < summary.most_people);
    assert!(summary.most_people >= everyone);
    assert!(homes.iter().all(|&home| town.building(home).is_some()));

    // Their places at home and at work are free, and nobody waits on
    // their plans.
    for building in town.entities.query::<(Entity, &Building)>().iter() {
        let (id, building) = building;
        let using = (people(&town).iter())
            .filter(|person| person.home == id || person.work == Some(id))
            .count();
        assert_eq!(building.taken as usize, using, "{building:?}");
    }
    let census = town.census();
    assert_eq!(census.workers, summary.workers);
    assert!(
        (town.agenda.iter()).all(|&Reverse((_, who))| town.entities.contains(who)),
        "plans of people who left"
    );
    // They come back as there is reason to: a café to go out to.
    put(&mut town, world.graph(), 20.0, 12.0, Model::SmallCommercial);
    let day_now = day(world.tick());
    run_until(&mut town, &mut world, day_now + 3, 12.0 * HOUR);
    assert!(town.summary(&world).people > summary.people);
}

#[test]
fn someone_with_a_bad_drive_to_work_now_and_then_takes_a_job_with_a_quicker_one() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 40.0, -12.0, Model::MediumResidential);
    let far = put(&mut town, &graph, 280.0, 12.0, Model::SmallOffice);
    town.end_stroke();
    let mut world = World::new(graph);
    town.move_in(world.graph(), home, 0);
    town.hire(world.graph(), 0);
    let id = town.residents(home)[0];
    assert_eq!(people(&town)[0].work, Some(far));
    // Their drive to work is measured, and slow.
    let set_drive = |town: &mut Town, commute: f32| {
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.commute = commute;
        // Not so bored that they would rather move out.
        person.fun = 1.0;
        person.fun_at = 0;
        person.mind.took.insert((home, far), 300.0);
        person.mind.took.insert((far, home), 300.0);
        person.mind.habits.insert((home, far), Vec::new());
    };
    set_drive(&mut town, 3.0);
    // Enough calls that someone who would change job is all but sure to
    // look, and to hear of the job, whatever the dice say.
    let looks = |town: &mut Town, world: &World| {
        for _ in 0..5000 {
            let moods = town.moods(world);
            town.look_at_people(world.graph(), world.tick(), &moods);
        }
        people(town)[0].work
    };
    // Not in their first days in the job.
    assert_eq!(looks(&mut town, &world), Some(far));
    for _ in 0..ticks(STAYS_IN_A_JOB) {
        world.step();
    }
    // Back from an outing.
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    person.fun_at = world.tick();
    // Not if the drive is fine.
    set_drive(&mut town, 1.5);
    assert_eq!(looks(&mut town, &world), Some(far));
    // Not for a job whose drive looks hardly quicker than the drive to
    // the one they have, however slow that drive turned out to be.
    put(&mut town, world.graph(), 250.0, 12.0, Model::SmallOffice);
    set_drive(&mut town, 3.0);
    assert_eq!(looks(&mut town, &world), Some(far));
    // For one whose drive looks much quicker.
    let near = put(&mut town, world.graph(), 60.0, 12.0, Model::SmallOffice);
    set_drive(&mut town, 3.0);
    assert_eq!(looks(&mut town, &world), Some(near));

    assert_eq!(town.building(far).unwrap().taken, 0);
    assert_eq!(town.building(near).unwrap().taken, 1);
    let person = people(&town)[0].clone();
    assert_eq!(person.hired_at, world.tick());
    // The old way to work is not kept as the usual one.
    for trip in [(home, far), (far, home)] {
        assert!(!person.mind.habits.contains_key(&trip));
        assert!(!person.mind.took.contains_key(&trip));
    }
    assert_eq!(town.summary(&world).changed_job, 1);
}

#[test]
fn the_game_starts_with_a_hamlet_that_wants_more_jobs() {
    assert_eq!(maps::hamlet().live_segments().count(), 0);
    let mut world = World::new(maps::hamlet_with_lanes());
    let mut town = hamlet();
    // Starter city begins empty with a fixed Level 1 building deck.
    assert_eq!(buildings(&town).len(), 0);
    assert_eq!(town.level(), 1);
    assert!(town.deck_enabled());
    for (model, count) in progress::level_spec(1).buildings {
        assert_eq!(town.deck_count(model), count, "{model:?}");
    }

    // Its lanes wind: none is straight.
    for segment in world.graph().live_segments() {
        let road = &world.graph().segment(segment).centre;
        let ends = road.point_at(0.0).distance(road.point_at(road.length()));
        assert!(road.length() > ends + 0.3, "{segment:?}");
    }

    // Placing residential, office and commercial fills them and starts commutes.
    for (pos, model) in [
        (Vec2::new(115.0, 480.0), Model::SmallResidential),
        (Vec2::new(265.0, 480.0), Model::SmallOffice),
        (Vec2::new(185.0, 525.0), Model::SmallCommercial),
    ] {
        let site = town
            .site_near(world.graph(), pos, model)
            .expect("a road is near");
        town.place(world.graph(), site).expect("room for starter");
    }
    town.end_stroke();
    run_until(&mut town, &mut world, 2, 12.0 * HOUR);
    let summary = town.summary(&world);
    assert_eq!(summary.people, 3);
    assert_eq!(summary.workers, 3);
    assert!(summary.commute.is_some_and(|commute| commute < 2.0));
}

#[test]
fn a_made_up_hamlet_starts_as_the_built_in_one_does() {
    for seed in [1, 2, 3] {
        let (graph, town) = maps::made_up(seed);
        let world = World::new(graph);
        let census = town.census();
        assert_eq!((census.people, census.jobs), (0, 0), "seed {seed}");
        assert_eq!(town.level(), 1, "seed {seed}");
        assert_eq!(town.deck(), hamlet().deck(), "seed {seed}");
        assert_eq!(world.graph().live_segments().count(), 0, "seed {seed}");
    }
}

#[test]
fn people_are_at_work_during_their_shift_and_home_at_night() {
    let (mut world, mut town) = street_town();
    let count = people(&town).len();
    assert!(count >= 16);
    let is_at = |town: &Town, person: &Person, kind: Kind| match person.place {
        Place::At(building) => town.building(building).unwrap().kind == kind,
        Place::Walking { .. } | Place::Driving(_) | Place::Bus(_) => false,
    };
    // Not those who took their job that day: its shift is not theirs.
    let on_days = |person: &&Person| {
        person.work.is_some() && person.shift < 10.0 * HOUR && day(person.hired_at) < 2
    };

    // The second day, by when everyone has had a morning to set off in.
    run_until(&mut town, &mut world, 2, 11.0 * HOUR);
    let everyone = people(&town);
    let on_days_count = everyone.iter().filter(on_days).count();
    assert!(on_days_count > count / 2, "{on_days_count} of {count}");
    for person in everyone.iter().filter(on_days) {
        assert!(is_at(&town, person, Kind::Office), "{person:?}");
        // They got there on time, give or take a few minutes.
        let on_time = person.mark_on(2).map(|mark| mark.on_time);
        assert_eq!(on_time, Some(true), "{person:?}");
        assert!(person.last.is_some());
    }

    run_until(&mut town, &mut world, 2, 21.0 * HOUR);
    for person in people(&town).iter().filter(on_days) {
        assert!(is_at(&town, person, Kind::Residential), "{person:?}");
    }
    // Each drive there and back was told to the town.
    assert!(
        town.commute(world.tick())
            .is_some_and(|commute| (1.0..2.5).contains(&commute))
    );
    assert_eq!(town.driving.len(), world.vehicle_count());
}

#[test]
fn new_neighbours_can_apply_for_local_jobs_alongside_existing_residents() {
    let graph = street();
    let mut town = hamlet();
    let old = put(&mut town, &graph, 30., 12., Model::SmallResidential);
    put(&mut town, &graph, 60., 12., Model::SmallResidential);
    let world = World::new(graph);
    town.grow(&world, None);
    assert_eq!(town.building(old).unwrap().taken, 3);

    // All four jobs would be taken before the new neighbours could apply.
    let near = put(&mut town, world.graph(), 235., 12., Model::SmallResidential);
    let office = put(&mut town, world.graph(), 270., 12., Model::SmallOffice);
    town.grow(&world, None);
    let local = people(&town)
        .into_iter()
        .filter(|p| p.home == near && p.work == Some(office))
        .count();
    assert_eq!(local, 3);
    assert_eq!(town.building(office).unwrap().taken, 4);
}

#[test]
fn transferring_to_a_new_workplace_clears_the_old_job() {
    let (world, mut town) = street_town();
    let shop = put(&mut town, world.graph(), 280., 12., Model::SmallCommercial);
    town.set_deck_enabled(true);
    town.hire(world.graph(), world.tick());
    assert_eq!(town.building(shop).unwrap().taken, 1);
    assert_eq!(town.census().workers, 16);
}

#[test]
fn the_whole_apartment_building_can_apply_when_the_office_opens() {
    let graph = street();
    let mut town = Town::new();
    put(&mut town, &graph, 30., 12., Model::LargeResidential);
    let world = World::new(graph);
    town.set_deck_enabled(true);
    for _ in 0..5 {
        town.grow(&world, None);
    }
    town.set_deck_enabled(false);
    let near = put(
        &mut town,
        world.graph(),
        210.,
        -24.,
        Model::MediumResidential,
    );
    put(&mut town, world.graph(), 260., 24., Model::MediumOffice);
    town.set_deck_enabled(true);
    for _ in 0..5 {
        town.grow(&world, None);
    }
    let local = people(&town)
        .into_iter()
        .filter(|p| p.home == near && p.work.is_some())
        .count();
    assert_eq!(local, 7);
}

#[test]
fn distant_new_workplaces_can_recruit_from_their_own_neighbourhood() {
    let graph = street();
    let mut town = Town::new();
    let mut pairs = Vec::new();
    for x in [45., 245.] {
        let home = put(&mut town, &graph, x, 12., Model::MediumResidential);
        let work = put(&mut town, &graph, x + 15., -12., Model::SmallOffice);
        pairs.push((home, work));
    }
    let world = World::new(graph);
    town.set_deck_enabled(true);
    town.level = 2;
    town.grow(&world, None);
    for (home, work) in pairs {
        assert_eq!(
            people(&town)
                .iter()
                .filter(|p| p.home == home && p.work == Some(work))
                .count(),
            4
        );
    }
}
