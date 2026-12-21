use super::*;

fn mill_street() -> (World, Town, Entity, Entity) {
    let graph = street();
    let mut town = Town::new();
    let mill = put(&mut town, &graph, 75., 25., Model::SteelMill);
    let home = put(&mut town, &graph, 75., -12., Model::SmallResidential);
    town.end_stroke();
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    (World::new(graph), town, mill, home)
}

fn costs(town: &Town, world: &World, home: Entity) -> [f32; 2] {
    let [_, noise, air] = plot_effects(&town.needs(world, home));
    [air, noise]
}

#[test]
fn idle_mill_fades_with_distance_and_only_in_generated_play() {
    let (world, mut town, _, home) = mill_street();
    let current = costs(&town, &world, home);
    assert!(current[0] > 0.07 && current[0] <= 0.081, "{current:?}");
    assert!(current[1] > 0.04 && current[1] < 0.06);
    let site = town.building(home).unwrap().site();
    let (needs, _) = town.site_outlook(&world, site, Some(home), true);
    let [_, noise, air] = plot_effects(&needs);
    assert_eq!(current, [air, noise]);
    town.set_generated_play(false);
    let legacy = costs(&town, &world, home);
    assert!(legacy[0] > 0.2 && legacy[1] == 0.3);
    town.set_generated_play(true);
    assert_eq!(costs(&town, &world, home), current);
    town.set_deck_enabled(false);
    assert_eq!(costs(&town, &world, home), legacy);
}

#[test]
fn falloff_keeps_the_core_and_stops_at_the_boundary() {
    use crate::town::environment::falloff;
    for (distance, expected) in [
        (0., 1.),
        (25., 1.),
        (43.75, 0.84375),
        (62.5, 0.5),
        (100., 0.),
        (120., 0.),
    ] {
        assert_eq!(falloff(distance, 100.), expected);
    }
    assert_eq!(falloff(0., 0.), 0.);
}

#[test]
fn workers_and_inputs_change_emissions_together() {
    let (mut world, mut town, mill, home) = mill_street();
    town.settle(world.graph(), 3);
    let idle = costs(&town, &world, home);
    let power = |t: &Town| t.environment_sources()[2];
    let quiet = power(&town);
    run_until(&mut town, &mut world, 2, 8. * HOUR);
    assert_eq!(town.workers(mill).len(), 3);
    assert_eq!(power(&town), quiet, "no iron");
    town.entities.get::<&mut Building>(mill).unwrap().stock.0 = 1;
    town.refresh_activity();
    let working = power(&town);
    assert!((working - 0.16).abs() < 1e-5, "{working}");
    let busy = costs(&town, &world, home);
    assert!(busy[0] > idle[0] && busy[1] > idle[1]);
    let bytes = crate::save::save(&world, &town);
    let (mut worker_world, mut worker) = crate::save::load(&bytes).unwrap();
    worker.set_generated_play(true);
    assert_eq!(power(&worker), working);
    for _ in 0..ticks(12. * HOUR) {
        let reply = worker.plan_step(&mut worker_world);
        assert!(town.follow_step(&mut world, &reply));
        assert_eq!(power(&town), power(&worker));
    }
    assert_eq!(power(&town), quiet);
    assert_eq!(
        crate::save::save(&world, &town),
        crate::save::save(&worker_world, &worker)
    );
}

#[test]
fn overlapping_mills_add_and_the_stronger_one_gets_focus() {
    let (world, mut town, mill, home) = mill_street();
    let single = costs(&town, &world, home);
    town.set_deck_enabled(false);
    let other = put(&mut town, world.graph(), 155., 25., Model::SteelMill);
    town.set_deck_enabled(true);
    let both = costs(&town, &world, home);
    let report = town.report(&world, home).unwrap();
    for (i, label) in ["Clean air", "Quiet street"].iter().enumerate() {
        assert!(both[i] > single[i] && both[i] < single[i] * 2.);
        let need = report.needs.iter().find(|n| n.title == *label).unwrap();
        assert_eq!(
            need.focus,
            Some(town.building(mill).unwrap().pos.to_array())
        );
        assert_eq!(need.why.matches("Steel mill").count(), 2, "{}", need.why);
    }
    let (_, sources) = town.site_outlook(
        &world,
        town.building(other).unwrap().site(),
        Some(other),
        true,
    );
    assert_eq!(sources.len(), 1);
    let old = crate::save::tests::before_land(&world, &town);
    let (copy_world, mut copy) = crate::save::load(&old).unwrap();
    copy.set_generated_play(true);
    assert_eq!(costs(&copy, &copy_world, home), both);
}

#[test]
fn paused_edits_update_sources_and_home_costs() {
    let (world, mut town, mill, home) = mill_street();
    let initial = costs(&town, &world, home);
    let sources = town.environment_sources();
    assert!(town.relocate(world.graph(), mill, Vec2::new(251., 25.)));
    assert!(town.end_stroke());
    assert_eq!(costs(&town, &world, home), [0., 0.]);
    assert!(town.undo(world.graph(), 0));
    assert_eq!(costs(&town, &world, home), initial);
    assert_eq!(town.environment_sources(), sources);
    assert!(town.remove(world.graph(), mill, 0) && town.end_stroke());
    assert!(town.environment_sources().is_empty());
    assert_eq!(costs(&town, &world, home), [0., 0.]);
    assert!(town.undo(world.graph(), 0));
    assert_eq!(costs(&town, &world, home), initial);
    assert!(town.redo(world.graph(), 0));
    assert!(town.environment_sources().is_empty());
}

#[test]
fn overlapping_hotspots_cap_mood_and_satisfaction() {
    use crate::town::environment::Pollution;
    let (_, town, _, _) = mill_street();
    let mill = town.influences(None).remove(0);
    let total = Pollution::at(std::iter::repeat_n((&mill, 0.), 6));
    assert_eq!((total.air, total.noise), (1., 1.));
    assert_eq!(total.home_costs(0.3), (0.45, 0.35));
}

#[test]
fn an_active_mill_can_outweigh_a_closer_idle_mill() {
    let graph = street();
    let mut town = Town::new();
    let active = put(&mut town, &graph, 75., 25., Model::SteelMill);
    let home = put(&mut town, &graph, 120., -12., Model::SmallResidential);
    town.settle(&graph, 3);
    let idle = put(&mut town, &graph, 155., 25., Model::SteelMill);
    town.entities.get::<&mut Building>(active).unwrap().stock.0 = 1;
    town.set_deck_enabled(true);
    town.set_generated_play(true);
    let mut world = World::new(graph);
    let focus = |town: &Town, world: &World, id| {
        let expected = town.building(id).unwrap().pos.to_array();
        let report = town.report(world, home).unwrap();
        for title in ["Clean air", "Quiet street"] {
            let line = report
                .needs
                .iter()
                .find(|line| line.title == title)
                .unwrap();
            assert_eq!(line.focus, Some(expected), "{}", line.why);
        }
    };
    focus(&town, &world, idle);
    run_until(&mut town, &mut world, 2, 8. * HOUR);
    focus(&town, &world, active);
}

#[test]
fn an_early_arrival_waits_for_the_shift_and_stops_before_departure() {
    let (mut world, mut town, mill, _) = mill_street();
    town.settle(world.graph(), 1);
    let worker = town.workers(mill)[0];
    town.entities.get::<&mut Building>(mill).unwrap().stock.0 = 1;
    let person = town.entities.query_one_mut::<&mut Person>(worker).unwrap();
    person.place = Place::At(mill);
    person.bound_for = Some(2);
    person.wake_at = ticks(WORKDAY) + 100;
    person.mind.took.insert((person.home, mill), 1.);
    town.refresh_activity();
    let power = |t: &Town| t.environment_sources()[2];
    let idle = 0.4 * 0.2;
    assert_eq!(power(&town), idle);
    town.step(&mut world);
    assert_eq!(power(&town), idle);
    town.step(&mut world);
    assert!(power(&town) > idle);
    for _ in 0..ticks(WORKDAY) {
        town.step(&mut world);
    }
    assert_eq!(power(&town), idle);
}
