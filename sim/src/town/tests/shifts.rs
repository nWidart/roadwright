use super::*;

#[test]
fn a_shift_counts_on_the_day_it_starts_however_early_its_worker_gets_in() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, _) = worker(&mut town, 6.0 * HOUR);
    // They have the job since the start, and have not been in: a
    // shift on the second day, and late for it.
    assert_eq!(shift_on(&town, id, 2), Some(false));
    // In half an hour before the shift: on time.
    drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
    assert_eq!(shift_on(&town, id, 2), Some(true));

    // After a jam someone sets off before midnight for the morning. In
    // at ten to midnight, they are on time for the shift of the third
    // day, and still on time for that of the second.
    drive_in(&mut town, graph, id, step_at(2, 23.8 * HOUR));
    assert_eq!(shift_on(&town, id, 2), Some(true));
    assert_eq!(shift_on(&town, id, 3), Some(true));
    // Nobody came on the fourth day.
    assert_eq!(shift_on(&town, id, 4), Some(false));

    // A little after the start is on time, and more than that is not.
    let start = |day_wanted: u32| step_at(day_wanted, 6.0 * HOUR);
    drive_in(&mut town, graph, id, start(5) + ticks(GRACE) + 5);
    assert_eq!(shift_on(&town, id, 5), Some(false));
    drive_in(&mut town, graph, id, start(6) + ticks(GRACE) - 5);
    assert_eq!(shift_on(&town, id, 6), Some(true));

    // Someone with no way to work for a day and a half, who gets in
    // before the next shift starts, is on time for that one only.
    drive_in(&mut town, graph, id, step_at(9, 5.0 * HOUR));
    assert_eq!(shift_on(&town, id, 7), Some(false));
    assert_eq!(shift_on(&town, id, 8), Some(false));
    assert_eq!(shift_on(&town, id, 9), Some(true));
}

#[test]
fn setting_off_two_days_ahead_for_a_long_drive_leaves_the_mark_of_today() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, work) = worker(&mut town, 6.0 * HOUR);
    let start = |day_wanted: u32| step_at(day_wanted, 6.0 * HOUR);
    // In on time on the second day.
    drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
    // After a jam they allow more than a day for the drive. Home at
    // 15:00, the time to set off for the shift of the third day is
    // long past: they set off before midnight for that of the fourth.
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let home = person.home;
    person.mind.took.insert((home, work), DAY + 6.0 * HOUR);
    town.arrive_at(graph, id, home, step_at(2, 15.0 * HOUR));
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    let sets_off = person.wake_at;
    assert_eq!((day(sets_off), person.bound_for), (2, Some(start(4))));
    person.set_out(sets_off);
    // The fourth day has its mark, and the second keeps its own until
    // the pay at midnight. Nobody came on the third.
    let missed = Mark {
        starts: start(4),
        on_time: false,
    };
    assert_eq!(person.mark_on(4), Some(missed));
    assert_eq!(person.shift_on(2), Some(true));
    assert_eq!(person.shift_on(3), Some(false));
    // In on time for the fourth day, they are on time for it.
    ends_drive_in(&mut town, graph, id, start(4) - 5);
    assert_eq!(shift_on(&town, id, 4), Some(true));
}

/// Someone sets off for work at step `tick`, for the next shift to
/// start.
fn set_out(town: &mut Town, id: Entity, tick: u64) {
    let person = town.entities.query_one_mut::<&mut Person>(id).unwrap();
    person.bound_for = None;
    person.set_out(tick);
}

#[test]
fn the_day_a_job_is_taken_counts_only_a_shift_they_set_off_for() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let all = workers(&town);
    // Everyone has their job from the first step, at 06:00 on the
    // first day. One has a shift at 09:00 and never sets off for it:
    // not counted that day, and counted the next.
    let (idle, _) = all[0];
    set_shift(&mut town, idle, 9.0 * HOUR);
    assert_eq!(shift_on(&town, idle, 1), None);
    assert_eq!(shift_on(&town, idle, 2), Some(false));
    // One sets off for it. Still on the road at midnight, or in an
    // hour late, they are a worker that day, and late.
    let (late, _) = all[1];
    set_shift(&mut town, late, 9.0 * HOUR);
    set_out(&mut town, late, step_at(1, 8.9 * HOUR));
    assert_eq!(shift_on(&town, late, 1), Some(false));
    drive_in(&mut town, graph, late, step_at(1, 10.0 * HOUR));
    assert_eq!(shift_on(&town, late, 1), Some(false));
    // One who sets off and gets in for 09:00 is on time.
    let (prompt, _) = all[2];
    set_shift(&mut town, prompt, 9.0 * HOUR);
    set_out(&mut town, prompt, step_at(1, 8.8 * HOUR));
    drive_in(&mut town, graph, prompt, step_at(1, 8.9 * HOUR));
    assert_eq!(shift_on(&town, prompt, 1), Some(true));
    // One whose shift starts as they take the job has no shift that
    // day, even if they set off: it was not theirs when it started.
    let (new, _) = all[3];
    set_shift(&mut town, new, 6.0 * HOUR);
    set_out(&mut town, new, step_at(1, 6.1 * HOUR));
    assert_eq!(shift_on(&town, new, 1), None);
    assert_eq!(shift_on(&town, new, 2), Some(false));

    // The same on a later day, for someone taken on two hours before
    // their shift starts. They do not set off: not counted that day.
    let (id, old) = all[4];
    town.quit_job(id, step_at(3, 2.0 * HOUR));
    town.take_job(graph, id, other_work(&town, old), step_at(3, 4.0 * HOUR));
    set_shift(&mut town, id, 6.0 * HOUR);
    assert_eq!(shift_on(&town, id, 3), None);
    assert_eq!(shift_on(&town, id, 4), Some(false));
    // They do set off, and get in late: one worker, late.
    set_out(&mut town, id, step_at(3, 5.9 * HOUR));
    assert_eq!(shift_on(&town, id, 3), Some(false));
    drive_in(&mut town, graph, id, step_at(3, 7.0 * HOUR));
    assert_eq!(shift_on(&town, id, 3), Some(false));
}

#[test]
fn the_first_day_in_the_hamlet_counts_those_who_set_off_and_none_is_late() {
    let (mut world, mut town) = gate::tests::hamlet();
    world.budget_mut().set_free(false);
    // Someone on the way to work has the shift from when they set
    // off, and has not made it yet.
    let on_the_way = |town: &Town| {
        let mut people = town.entities.query::<&Person>();
        (people.iter())
            .find(|p| matches!(&p.place, Place::Driving(d) if Some(d.to) == p.work))
            .cloned()
    };
    let driver = loop {
        town.step(&mut world);
        assert_eq!(day(world.tick()), 1, "nobody drove to work");
        if let Some(driver) = on_the_way(&town) {
            break driver;
        }
    };
    assert_eq!(driver.mark_on(1).map(|mark| mark.on_time), Some(false));

    // Nobody builds, so the lanes are as good as empty.
    run_until(&mut town, &mut world, 2, 0.0);
    let record = world.budget().last_day().expect("a day has ended");

    // Those who set off for work have a mark, and each was on time.
    let people = people(&town);
    let set_off = people.iter().filter(|p| p.mark_on(1).is_some()).count() as u32;
    assert!(set_off > 0);
    assert_eq!(
        (record.day, record.workers, record.on_time),
        (1, set_off, set_off)
    );
    // The rest could not have set off in time: they have a job, and
    // are not counted.
    let workers = people.iter().filter(|p| p.work.is_some()).count() as u32;
    assert!(set_off < workers);
}

/// A place of work in a town other than `not`.
fn other_work(town: &Town, not: Entity) -> Entity {
    let mut places = town.entities.query::<(Entity, &Building)>();
    let mut work = places
        .iter()
        .filter(|(_, place)| place.kind == Kind::Office);
    work.find(|&(place, _)| place != not).unwrap().0
}

#[test]
fn a_shift_made_on_time_stays_made_when_the_job_goes_later_that_day() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let all = workers(&town);

    // On time in the morning, and a new job that afternoon with a
    // shift that evening, which they miss.
    let (id, old) = worker(&mut town, 6.0 * HOUR);
    drive_in(&mut town, graph, id, step_at(2, 5.9 * HOUR));
    town.quit_job(id, step_at(2, 15.0 * HOUR));
    assert_eq!(shift_on(&town, id, 2), Some(true));
    let new = other_work(&town, old);
    town.take_job(graph, id, new, step_at(2, 15.0 * HOUR));
    set_shift(&mut town, id, 21.0 * HOUR);
    assert_eq!(shift_on(&town, id, 2), Some(true));
    // From the next day the new job has a shift every day.
    assert_eq!(shift_on(&town, id, 3), Some(false));
    drive_in(&mut town, graph, id, step_at(3, 20.9 * HOUR));
    assert_eq!(shift_on(&town, id, 3), Some(true));

    // On time in the morning, and their place of work is pulled down
    // in the evening.
    let &(other, place) = all.iter().find(|&&(_, work)| work != old).unwrap();
    set_shift(&mut town, other, 6.0 * HOUR);
    drive_in(&mut town, graph, other, step_at(2, 5.9 * HOUR));
    assert!(town.remove(graph, place, step_at(2, 18.0 * HOUR)));
    assert_eq!(
        people(&town)
            .iter()
            .filter(|p| p.work == Some(place))
            .count(),
        0
    );
    assert_eq!(shift_on(&town, other, 2), Some(true));
    let before = town.shifts_on(2);

    // On time in the morning, and gone from town by the evening: the
    // day still counts their shift, once.
    town.leave_town(other, step_at(2, 19.0 * HOUR));
    assert_eq!(town.shifts_on(2), before);
}

#[test]
fn a_shift_missed_stays_missed_when_the_place_of_work_is_built_again() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, work) = worker(&mut town, 6.0 * HOUR);
    // Not in by 15:00 on the second day, when their place of work is
    // pulled down.
    let site = town.building(work).unwrap().site();
    assert!(town.remove(graph, work, step_at(2, 15.0 * HOUR)));
    assert_eq!(shift_on(&town, id, 2), Some(false));
    let before = town.shifts_on(2);

    // It is built again, they are taken on again with a shift that
    // evening, and are on time for it. The day counts them once, as
    // late.
    let again = town.place(graph, site).unwrap();
    town.take_job(graph, id, again, step_at(2, 16.0 * HOUR));
    set_shift(&mut town, id, 21.0 * HOUR);
    drive_in(&mut town, graph, id, step_at(2, 20.9 * HOUR));
    assert_eq!(shift_on(&town, id, 2), Some(false));
    assert_eq!(town.shifts_on(2), before);
    // The next day is a new one.
    drive_in(&mut town, graph, id, step_at(3, 20.9 * HOUR));
    assert_eq!(shift_on(&town, id, 3), Some(true));
}

#[test]
fn a_shift_is_theirs_only_if_they_have_the_job_when_it_starts() {
    let (world, mut town) = street_town();
    let graph = world.graph();
    let (id, old) = worker(&mut town, 6.0 * HOUR);
    // Out of work before the shift starts: no shift that day, even
    // for someone who was in early for it.
    drive_in(&mut town, graph, id, step_at(2, 5.5 * HOUR));
    town.quit_job(id, step_at(2, 5.8 * HOUR));
    assert_eq!(shift_on(&town, id, 2), None);

    // Taken on at 10:00 for a job that starts at 06:30: no shift that
    // day, on time or late, whenever they get in.
    let new = other_work(&town, old);
    town.take_job(graph, id, new, step_at(2, 10.0 * HOUR));
    set_shift(&mut town, id, 6.5 * HOUR);
    assert_eq!(shift_on(&town, id, 2), None);
    drive_in(&mut town, graph, id, step_at(2, 11.0 * HOUR));
    assert_eq!(shift_on(&town, id, 2), None);
    assert_eq!(shift_on(&town, id, 3), Some(false));

    // Taken on before the shift starts, they have it that day if they
    // set off for it.
    town.quit_job(id, step_at(4, 3.0 * HOUR));
    assert_eq!(shift_on(&town, id, 4), None);
    town.take_job(graph, id, old, step_at(4, 3.0 * HOUR));
    set_shift(&mut town, id, 6.0 * HOUR);
    assert_eq!(shift_on(&town, id, 4), None);
    drive_in(&mut town, graph, id, step_at(4, 5.9 * HOUR));
    assert_eq!(shift_on(&town, id, 4), Some(true));
}

#[test]
fn a_driver_whose_car_a_road_edit_takes_away_is_not_on_time() {
    let (mut world, mut town) = street_town();
    // Until someone is on the way to work with their shift yet to
    // start.
    let on_the_way = |town: &Town, tick: u64| {
        let mut people = town.entities.query::<(Entity, &Person)>();
        people.iter().find_map(|(id, person)| match &person.place {
            Place::Driving(drive)
                if Some(drive.to) == person.work && lateness(tick, person.shift) < 0.0 =>
            {
                Some((id, drive.to))
            }
            _ => None,
        })
    };
    let (id, work) = loop {
        town.step(&mut world);
        assert!(day(world.tick()) < 3, "nobody drove to work");
        if let Some(found) = on_the_way(&town, world.tick()) {
            break found;
        }
    };
    let today = day(world.tick());

    // Every road is taken away, and their car with it.
    let roads: Vec<SegmentId> = world.graph().live_segments().collect();
    for road in roads {
        world.edit(|graph| (crate::editor::demolish(graph, road), ()));
    }
    town.step(&mut world);

    // They are at work, before the shift starts, but did not drive
    // there: a worker that day, and not on time.
    let person = town.entities.get::<&Person>(id).unwrap().clone();
    assert!(matches!(person.place, Place::At(at) if at == work));
    assert!(lateness(world.tick(), person.shift) < 0.0);
    assert_eq!(person.shift_on(today), Some(false));
}
