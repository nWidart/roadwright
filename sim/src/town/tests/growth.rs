use super::*;

#[test]
fn homes_go_up_by_themselves_where_there_are_jobs_to_move_here_for() {
    let graph = street();
    let mut town = Town::new();
    town.settle(&graph, 10);
    assert_eq!(buildings(&town).len(), 0);
    assert_eq!(town.growth, Growth::NoJobs);

    // Jobs: homes go up near them, until every job is taken.
    let workshop = put(&mut town, &graph, 150.0, 12.0, Model::SmallOffice);
    town.settle(&graph, 10);
    let census = town.census();
    assert_eq!((census.people, census.workers, census.jobs), (4, 4, 4));
    assert_eq!(town.growth, Growth::NoJobs);
    assert_eq!(
        town.growth.to_string(),
        "Not growing: build a place of work"
    );
    let work = town.building(workshop).unwrap().pos;
    for home in buildings(&town)
        .iter()
        .filter(|building| building.kind == Kind::Residential)
    {
        assert!(home.pos.distance(work) < 2.0 * GROWS_WITHIN, "{home:?}");
    }

    // A home put up by hand fills before another goes up.
    let flats = put(&mut town, &graph, 250.0, -12.0, Model::LargeResidential);
    put(&mut town, &graph, 60.0, 12.0, Model::MediumOffice);
    let homes = town.census().homes;
    town.settle(&graph, 20);
    assert_eq!(town.census().homes, homes);
    assert!(town.building(flats).unwrap().taken >= 4);
}

#[test]
fn the_more_jobs_are_open_the_faster_people_move_in() {
    let grown = |factory: bool| {
        let (mut world, mut town) = street_town();
        world.edit(|graph| {
            let east = NodeId(1);
            let far = graph.add_node(700.0, 0.0);
            let (lane, _) = graph.add_road(east, far, 10.0);
            let edit = Edit {
                added_nodes: vec![far],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, ())
        });
        // A few jobs are open either way.
        put(&mut town, world.graph(), 620.0, 30.0, Model::SmallOffice);
        if factory {
            put(&mut town, world.graph(), 420.0, 30.0, Model::LargeOffice);
        }
        // There are homes to move into: no waiting for one to go up.
        put(
            &mut town,
            world.graph(),
            420.0,
            -20.0,
            Model::LargeResidential,
        );
        put(
            &mut town,
            world.graph(),
            520.0,
            -20.0,
            Model::LargeResidential,
        );
        run_until(&mut town, &mut world, 1, 20.0 * HOUR);
        town.census().people
    };
    let (few, many) = (grown(false), grown(true));
    assert!(few > 16 && many >= few + 3, "{few} then {many}");
}

#[test]
fn a_long_drive_to_work_makes_people_less_happy_and_the_town_grow_slower() {
    // A drive a little slower than alone costs nothing; a longer one
    // costs more the longer it is, up to a limit.
    assert_eq!(commute_cost(1.0), 0.0);
    assert_eq!(commute_cost(BEARABLE_COMMUTE), 0.0);
    assert!((commute_cost(2.5) - 0.2).abs() < 1e-6);
    assert_eq!(commute_cost(10.0), MOST_COMMUTE_COST);

    // Drives on the street are short: those who have driven to work
    // since moving in are about as happy as before. A few seconds' wait
    // to pull out makes a drive of a few seconds look slow, but costs
    // little.
    let (mut world, mut town) = street_town();
    run_until(&mut town, &mut world, 2, 12.0 * HOUR);
    let commuters: Vec<Person> = people(&town)
        .into_iter()
        .filter(|person| person.work.is_some())
        .collect();
    assert!(commuters.len() >= 14);
    let mean_cost: f32 = commuters
        .iter()
        .map(|person| commute_cost(person.commute))
        .sum::<f32>()
        / commuters.len() as f32;
    assert!(mean_cost < 0.08, "mean commute cost {mean_cost}");

    // The same person with a drive two and a half times as long as alone
    // is less happy, and says why.
    let (id, mut person) = {
        let mut all = town.entities.query::<(Entity, &Person)>();
        let (id, person) = all.iter().find(|(_, p)| p.work.is_some()).unwrap();
        (id, person.clone())
    };
    person.commute = 1.0;
    let happy = town.mood(&person, &world);
    let slow = Person {
        commute: 2.5,
        ..person.clone()
    };
    assert!((happy - town.mood(&slow, &world) - 0.2).abs() < 1e-6 || happy < 0.2);
    town.entities
        .query_one_mut::<&mut Person>(id)
        .unwrap()
        .commute = 2.5;
    let said = town.describe(&world, id).unwrap();
    assert!(said.contains("Unhappy about the drive to work"), "{said}");

    // A town whose drives to work take that long is less happy, and
    // people move to it more slowly: it takes more looks to fill its
    // jobs.
    let looks_to_grow = |slow: bool| {
        let (mut world, mut town) = street_town();
        world.edit(|graph| {
            let east = NodeId(1);
            let far = graph.add_node(700.0, 0.0);
            let (lane, _) = graph.add_road(east, far, 10.0);
            let edit = Edit {
                added_nodes: vec![far],
                added_segments: vec![graph.edge(lane).segment],
                ..Edit::default()
            };
            (edit, ())
        });
        put(&mut town, world.graph(), 420.0, 30.0, Model::SteelMill);
        put(
            &mut town,
            world.graph(),
            420.0,
            -20.0,
            Model::LargeResidential,
        );
        put(
            &mut town,
            world.graph(),
            520.0,
            -20.0,
            Model::LargeResidential,
        );
        let mut looks = 0;
        while town.census().people < 27 && looks < 5000 {
            if slow {
                for person in town.entities.query_mut::<&mut Person>() {
                    person.commute = 2.5;
                }
            }
            town.grow(&world, None);
            looks += 1;
        }
        (looks, town.happiness.unwrap())
    };
    let ((quick, happy), (slow, unhappy)) = (looks_to_grow(false), looks_to_grow(true));
    assert!(unhappy < happy - 0.1, "{happy} then {unhappy}");
    assert!(slow > quick, "{quick} looks then {slow}");
}

#[test]
fn growth_slows_as_drives_get_longer_and_stops_only_when_they_are_very_slow() {
    // All of it while drives are bearable, then less and less with no
    // sudden drop, and none at all only at the end.
    assert_eq!(drive_share(1.0), 1.0);
    assert_eq!(drive_share(BEARABLE_COMMUTE), 1.0);
    let mut last = 1.0;
    let mut commute = BEARABLE_COMMUTE + 0.01;
    while commute < SLOW_COMMUTE - 0.005 {
        let share = drive_share(commute);
        assert!(share > 0.0 && share < last, "{commute}: {share}");
        assert!(last - share < 0.05, "{commute}: {share} after {last}");
        last = share;
        commute += 0.01;
    }
    assert_eq!(drive_share(SLOW_COMMUTE), 0.0);
    assert_eq!(drive_share(3.0), 0.0);

    // A town whose drives are slow grows slowly, and says so before it
    // says it is not growing.
    let (mut world, mut town) = street_town();
    world.edit(|graph| {
        let east = NodeId(1);
        let far = graph.add_node(500.0, 0.0);
        let (lane, _) = graph.add_road(east, far, 10.0);
        let edit = Edit {
            added_nodes: vec![far],
            added_segments: vec![graph.edge(lane).segment],
            ..Edit::default()
        };
        (edit, ())
    });
    put(&mut town, world.graph(), 400.0, 30.0, Model::LargeOffice);
    let mut growth_at = |commute: f32| {
        town.slowness = commute * 1000.0;
        town.drives = 1000.0;
        town.grow(&world, None);
        town.growth
    };
    let Growth::Growing(quick) = growth_at(1.2) else {
        panic!("not growing on quick roads");
    };
    assert_eq!(Growth::Growing(quick).to_string(), "Growing");
    let Growth::Growing(slow) = growth_at(2.0) else {
        panic!("not growing on slow roads");
    };
    assert!(slow.per_day() > 0.0 && slow.per_day() < 0.3 * quick.per_day());
    assert_eq!(
        Growth::Growing(slow).to_string(),
        "Growing slowly: drives take long"
    );
    assert!(slow.to_string().starts_with("Open jobs "), "{slow}");
    // A small share still shows.
    let crawling = Rate {
        drives: drive_share(2.15),
        ..slow
    };
    let share = format!("× drives {:.2} ", crawling.drives);
    assert!(crawling.drives > LEAST_SHARE, "{crawling}");
    assert!(crawling.to_string().contains(&share), "{crawling}");
    assert_eq!(growth_at(SLOW_COMMUTE + 0.1), Growth::SlowCommutes);
    // Just short of the end, drives leave a share too small to show:
    // that is no growth, and the chip says so.
    assert!(drive_share(SLOW_COMMUTE - 0.01) > 0.0);
    assert_eq!(growth_at(SLOW_COMMUTE - 0.01), Growth::SlowCommutes);
    let Growth::Growing(last) = growth_at(SLOW_COMMUTE - 0.03) else {
        panic!("not growing just short of the end");
    };
    assert!(!last.to_string().contains(" 0.00"), "{last}");
}

#[test]
fn a_building_with_no_drives_measured_draws_new_homes_less_than_quick_drives_do() {
    let (quick, slow, unknown) = (draw(Some(1.0)), draw(Some(SLOW_COMMUTE)), draw(None));
    assert_eq!(quick, 1.0);
    assert_eq!(slow, LEAST_DRAW);
    assert!(slow < unknown && unknown < 0.5 * quick, "{unknown}");
}

#[test]
fn new_homes_go_up_nearer_homes_with_quick_drives_to_work() {
    // Sites for new homes, when the drives to work from the homes at the
    // west end of the street are quick and from the east end slow, or
    // the other way round: how many are at the west end, of how many.
    let sites_west = |quick_west: bool| {
        let (mut world, mut town) = street_town();
        run_until(&mut town, &mut world, 2, 12.0 * HOUR);
        let at: HashMap<Entity, f32> = town
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .map(|(id, building)| (id, building.pos.x))
            .collect();
        for person in town.entities.query_mut::<&mut Person>() {
            let west = at[&person.home] < 150.0;
            person.commute = if west == quick_west {
                1.0
            } else {
                SLOW_COMMUTE
            };
        }
        assert!(town.measured_drives().len() >= 5);
        let sites: Vec<Site> = (0..200)
            .filter_map(|_| town.free_site(world.graph(), Model::SmallResidential))
            .collect();
        let west = sites.iter().filter(|site| site.pos.x < 150.0).count();
        (west, sites.len())
    };
    let (west_quick, all) = sites_west(true);
    let (west_slow, _) = sites_west(false);
    assert!(all > 150, "{all}");
    assert!(
        west_quick > west_slow + all / 4,
        "{west_quick} then {west_slow} of {all}"
    );
    // Slow drives keep some pull: no building draws none.
    assert!(
        west_slow > 0 && west_quick < all,
        "{west_quick} {west_slow}"
    );
}
