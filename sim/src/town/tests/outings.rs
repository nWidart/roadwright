use super::*;

/// The street town with a café, at its first step, 06:00, and its
/// first worker at work at the end of a shift. They would like to go
/// out, and are not so bored that they must. They have never driven
/// to the café or home from it, and the drive to work takes them 20
/// s. Their next shift starts `spare` s later than an outing to the
/// café lets them be in for it, as they guess the drives on roads
/// they know nothing of. Gives the worker and the café too.
fn after_work(spare: f32) -> (World, Town, Entity, Entity) {
    let (world, mut town) = street_town();
    let cafe = put(
        &mut town,
        world.graph(),
        280.0,
        12.0,
        Model::SmallCommercial,
    );
    town.end_stroke();
    let (id, work) = workers(&town)[0];
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let home = person.home;
    person.place = Place::At(work);
    (person.fun, person.fun_at) = (0.65, 0);
    person.mind.took.insert((home, work), 20.0);
    person.wake_at = 0;
    let mind = person.mind.clone();
    let guess = |from, to| town.guess_with_room(world.graph(), &mind, from, to, 0);
    let (_, shortest, _) = outing(Model::SmallCommercial);
    let least = guess(work, cafe) + shortest + guess(cafe, home) + 20.0 + EARLY;
    set_shift(&mut town, id, DAWN + least + spare);
    assert!(!town.must_go_out(&world, id, cafe));
    (world, town, id, cafe)
}

/// Where someone whose time to decide has come heads for.
fn heads_for(town: &mut Town, world: &mut World, id: Entity) -> Option<Entity> {
    let at = town.entities.get::<&Person>(id).unwrap().wake_at;
    town.wake(world, id, at, &mut crate::world::plan::Plan::Local);
    let person = town.entities.get::<&Person>(id).unwrap();
    match &person.place {
        Place::Walking { to, .. } => Some(*to),
        Place::Bus(ride) => Some(ride.to),
        Place::Driving(drive) => Some(drive.to),
        Place::At(_) => person.held.map(|(to, _)| to),
    }
}

#[test]
fn someone_goes_out_after_work_only_if_they_have_the_time_before_the_next_shift() {
    // Time for the drives, the shortest stay at the café and a second
    // more: they go.
    let (mut world, mut town, id, cafe) = after_work(1.0);
    assert_eq!(heads_for(&mut town, &mut world, id), Some(cafe));
    // A second short of that, and so with time for the drives and
    // most of the stay: straight home, to set off for work in time.
    let (mut world, mut town, id, _) = after_work(-1.0);
    let home = town.entities.get::<&Person>(id).unwrap().home;
    assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
    // The time to set off for the next shift passed a second ago.
    // That is no day to spare: home, and in to work late.
    let (mut world, mut town, id, _) = after_work(0.0);
    set_shift(&mut town, id, DAWN + 20.0 + EARLY - 1.0);
    assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
    // The next shift starts in half a second. That is no day to
    // spare either.
    let (mut world, mut town, id, _) = after_work(0.0);
    set_shift(&mut town, id, DAWN + 0.5);
    assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
}

#[test]
fn someone_who_stayed_in_for_a_jam_goes_out_again_once_the_jam_is_forgotten() {
    // Half an hour to spare on clear roads, and a drive to the café
    // at the first step that lost four hours on its first lane.
    let jammed = || {
        let (world, mut town, id, cafe) = after_work(0.5 * HOUR);
        let graph = world.graph();
        let work = town.entities.get::<&Person>(id).unwrap().work.unwrap();
        let door = |building: Entity| town.building(building).unwrap().door;
        let alone = |lane| graph.free_flow_time(lane);
        let (way, clear) = way_between(graph, door(work), door(cafe), alone).unwrap();
        let lost = |place: usize| if place == 0 { 4.0 * HOUR } else { 0.0 };
        let drove = Arrival {
            vehicle: Entity::DANGLING,
            travel_time: clear + lost(0),
            legs: (way.edges.iter().enumerate())
                .map(|(place, &edge)| Leg {
                    edge,
                    seconds: alone(edge) + lost(place),
                    share: 1.0,
                })
                .collect(),
        };
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        person.mind.learn(graph, (work, cafe), &drove, 0);
        (world, town, id, cafe)
    };
    // With the jam in mind there is no time: home.
    let (mut world, mut town, id, _) = jammed();
    let home = town.entities.get::<&Person>(id).unwrap().home;
    assert_eq!(heads_for(&mut town, &mut world, id), Some(home));

    // Fifteen days on, at the same hour, they have all but forgotten
    // it, and go out. Nothing forces them: they are as happy as then.
    let (mut world, mut town, id, cafe) = jammed();
    for _ in 0..ticks(15.0 * DAY) {
        world.step();
    }
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    (person.fun_at, person.wake_at) = (world.tick(), world.tick());
    assert!(!town.must_go_out(&world, id, cafe));
    assert_eq!(heads_for(&mut town, &mut world, id), Some(cafe));
}

#[test]
fn someone_a_day_from_moving_out_bored_goes_out_after_work_whatever_the_time() {
    // The second day, with the time to set off for the next shift
    // just past: no time for an outing, and little left of their
    // last fun. They have been bored for `bored_for` s, their drive
    // to work takes `commute` times as long as alone, and their home
    // is `changed`. Gives whether they go out.
    let goes_out = |bored_for: Option<f32>, commute: f32, changed: &dyn Fn(&mut Building)| {
        let (mut world, mut town, id, cafe) = after_work(0.0);
        for _ in 0..ticks(1.5 * DAY) {
            world.step();
        }
        let tick = world.tick();
        set_shift(&mut town, id, clock(tick) + 20.0 + EARLY - 1.0);
        let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
        (person.fun, person.fun_at, person.wake_at) = (0.1, tick, tick);
        person.bored_since = bored_for.map(|bored_for| tick - ticks(bored_for));
        person.commute = commute;
        let home = person.home;
        changed(town.entities.query_one_mut::<&mut Building>(home).unwrap());
        heads_for(&mut town, &mut world, id) == Some(cafe)
    };
    let as_it_is = |_: &mut Building| {};
    // Bored for that long: tomorrow may be too late.
    assert!(goes_out(Some(GOES_OUT_BORED_FOR + 1.0), 1.0, &as_it_is));
    // Not yet: it can wait, and they keep their hours.
    assert!(!goes_out(Some(GOES_OUT_BORED_FOR - 1.0), 1.0, &as_it_is));
    // As little fun left, by a park that keeps them from being bored.
    assert!(!goes_out(None, 1.0, &|home| home.by_a_park = true));
    // Bored for a day in a terrace by a factory, with a bad drive to
    // work: the café would not end it, so there is no help in going.
    const { assert!(GOES_OUT_BORED_FOR < DAY) };
    let noisy = |home: &mut Building| {
        (home.model, home.noisy_work) = (Model::MediumResidential, Some(Model::SteelMill));
    };
    assert!(!goes_out(Some(DAY), 4.0, &noisy));
}

#[test]
fn someone_home_after_the_time_to_set_off_goes_in_late_while_the_shift_is_worth_it() {
    let (_, mut town) = street_town();
    // A shift at 08:00 and a drive of 20 s: they set off at 05:42.
    let (id, _) = worker(&mut town, 8.0 * HOUR);
    let mut person = Person::clone(&town.entities.get::<&Person>(id).unwrap());
    let at = |day_wanted: u32, hour: f32| step_at(day_wanted, hour * HOUR);
    let in_time = |day_wanted: u32| {
        let sets_off = step_at(day_wanted, 8.0 * HOUR - 20.0 - EARLY);
        (sets_off, at(day_wanted, 8.0))
    };
    // Home before that: they wait for the time, however near it is.
    assert_eq!(person.next_shift(at(2, 5.5), 20.0), in_time(2));
    assert_eq!(person.next_shift(in_time(2).0 - 5, 20.0), in_time(2));
    // Home after it: they set off at once, late for today's shift.
    let late = |tick: u64| (tick + 1, at(2, 8.0));
    assert_eq!(person.next_shift(at(2, 6.0), 20.0), late(at(2, 6.0)));
    // Up to seven hours after: they would be in with an hour left.
    assert_eq!(person.next_shift(at(2, 12.6), 20.0), late(at(2, 12.6)));
    assert_eq!(person.next_shift(at(2, 12.8), 20.0), in_time(3));
    // Not on the day they took the job, and again the day after.
    person.hired_at = at(2, 0.5);
    assert_eq!(person.next_shift(at(2, 6.0), 20.0), in_time(3));
    let tick = at(3, 6.0);
    assert_eq!(person.next_shift(tick, 20.0), (tick + 1, at(3, 8.0)));
    // A shift at 01:00 is tomorrow's by the time they set off for it.
    (person.hired_at, person.shift) = (0, HOUR);
    let tick = at(1, 23.0);
    assert_eq!(person.next_shift(tick, 20.0), (tick + 1, at(2, 1.0)));
}

#[test]
fn someone_who_gets_home_late_for_their_shift_sets_off_at_once() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, work) = worker(&mut town, 8.0 * HOUR);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let home = person.home;
    person.mind.took.insert((home, work), 20.0);
    let plans = |town: &mut Town, tick: u64| {
        town.arrive_at(graph, id, home, tick);
        let person = town.entities.get::<&Person>(id).unwrap();
        (person.wake_at, person.bound_for)
    };
    // Home at 06:00 on the second day, after the time to set off.
    let late = step_at(2, 6.0 * HOUR);
    let today = Some(step_at(2, 8.0 * HOUR));
    assert_eq!(plans(&mut town, late), (late + 1, today));
    // Home at 13:00, with the shift nearly over: tomorrow, in time.
    let too_late = step_at(2, 13.0 * HOUR);
    let in_time = step_at(3, 8.0 * HOUR - 20.0 - EARLY);
    let tomorrow = Some(step_at(3, 8.0 * HOUR));
    assert_eq!(plans(&mut town, too_late), (in_time, tomorrow));
}

#[test]
fn someone_who_goes_in_late_is_late_for_that_shift_however_long_the_drive_takes() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, work) = worker(&mut town, 8.0 * HOUR);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let home = person.home;
    person.mind.took.insert((home, work), 18.0);
    // Home at 12:30 on the second day: they set off at once, and the
    // shift of that day is theirs, and missed so far.
    let home_at = step_at(2, 12.5 * HOUR);
    town.arrive_at(graph, id, home, home_at);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    assert_eq!(person.wake_at, home_at + 1);
    person.set_out(home_at + 1);
    let person = person.clone();
    let missed = |day_wanted: u32| Mark {
        starts: step_at(day_wanted, 8.0 * HOUR),
        on_time: false,
    };
    assert_eq!(
        [2, 3].map(|day| person.mark_on(day)),
        [Some(missed(2)), None]
    );

    // A jam on the way: they are in at 20:06, twelve hours late and
    // nearer the next shift than their own. Still late for their own,
    // not early for the next, and they stay an hour or two, not the
    // night and the day after.
    let in_at = step_at(2, 20.1 * HOUR);
    ends_drive_in(&mut town, graph, id, in_at);
    let person = Person::clone(&town.entities.get::<&Person>(id).unwrap());
    assert_eq!(
        [2, 3].map(|day| person.mark_on(day)),
        [Some(missed(2)), None]
    );
    assert_eq!(person.shift_on(2), Some(false));
    let stays = (person.wake_at - in_at) as f32 * DT;
    assert!(stays <= HOUR + LEAVING_OVER + DT, "{stays} s");
    // What the way took them at that hour, 20 s, is not what they
    // allow for it in the morning.
    assert_eq!(person.mind.took[&(home, work)], 18.0);
}

#[test]
fn the_only_cafe_in_town_sends_its_workers_home_after_their_shift() {
    let (mut world, mut town, id, cafe) = after_work(30.);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    person.work = Some(cafe);
    person.place = Place::At(cafe);
    let home = person.home;
    assert_eq!(heads_for(&mut town, &mut world, id), Some(home));
}

#[test]
fn a_cafe_worker_can_visit_another_cafe_after_work() {
    let (mut world, mut town, id, cafe) = after_work(50.);
    let other = put(&mut town, world.graph(), 20., 12., Model::SmallCommercial);
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    person.work = Some(cafe);
    person.place = Place::At(cafe);
    assert_eq!(heads_for(&mut town, &mut world, id), Some(other));
}

#[test]
fn shoppers_consider_the_neighbourhood_before_driving_across_town() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 15., -12., Model::SmallResidential);
    let local = [35., 80., 125.].map(|x| put(&mut town, &graph, x, 12., Model::SmallCommercial));
    for x in [170., 215., 260.] {
        put(&mut town, &graph, x, 12., Model::SmallCommercial);
    }
    town.set_deck_enabled(true);
    for _ in 0..60 {
        assert!(local.contains(&town.somewhere_out(&graph, home, home, true).unwrap()));
    }
}

#[test]
fn a_walkable_shop_with_room_beats_a_trip_across_town() {
    let graph = street();
    let mut town = Town::new();
    let home = put(&mut town, &graph, 15., -12., Model::SmallResidential);
    let shop = put(&mut town, &graph, 80., 12., Model::SmallCommercial);
    put(&mut town, &graph, 286., 12., Model::SmallCommercial);
    town.set_deck_enabled(true);
    town.level = 2;
    for _ in 0..50 {
        assert_eq!(town.somewhere_out(&graph, home, home, true), Some(shop));
    }
}
