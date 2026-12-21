//! The lights and signs in a save, as they are kept: fitting their
//! junction or not.

use super::{ByHand, Controls, Lights, PhaseKey, Posted, Sign};
use crate::junction::Movement;
use crate::save::{
    LIGHTS_TAKEN_DOWN, LoadError, PRIORITY_ROADS, Reader, Saved, saved, saved_as_choice,
};

// Keep the first two numbers of old saves for ordinary yield and stop signs.
saved_as_choice!(Posted: [Posted::Fixed(Sign::Yield), Posted::Fixed(Sign::Stop), Posted::Merge, Posted::Removed]);
saved!(Movement { entry, exit });
saved!(PhaseKey { road, left_turns });
saved!(ByHand { phases, movements });
saved!(Lights {
    since,
    greens,
    by_hand
});
impl Saved for Controls {
    fn write(&self, out: &mut Vec<u8>) {
        let Controls {
            signs,
            lights,
            priority,
            lights_taken_down,
        } = self;
        signs.write(out);
        lights.write(out);
        priority.write(out);
        lights_taken_down.write(out);
    }

    /// A save from before priority roads has none, and one from before
    /// crossovers had their lights put up remembers no lights taken down.
    fn read(from: &mut Reader) -> Result<Self, LoadError> {
        fn since<T: Saved + Default>(version: u32, from: &mut Reader) -> Result<T, LoadError> {
            if from.version < version {
                Ok(T::default())
            } else {
                T::read(from)
            }
        }
        Ok(Controls {
            signs: Saved::read(from)?,
            lights: Saved::read(from)?,
            priority: since(PRIORITY_ROADS, from)?,
            lights_taken_down: since(LIGHTS_TAKEN_DOWN, from)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::SegmentId;
    use crate::save::tests::{as_version, before_buses};
    use crate::save::{HEADER, load, save};
    use crate::testing::{EAST, WEST, crossroads};
    use crate::town::Town;
    use crate::world::World;

    fn marks(world: &World) -> Vec<(SegmentId, bool)> {
        let graph = world.graph();
        let mut marks: Vec<_> = (graph.live_segments())
            .filter_map(|road| Some((road, world.controls().priority_mark(road)?)))
            .collect();
        marks.sort_by_key(|(road, _)| road.0);
        marks
    }

    #[test]
    fn priority_roads_and_the_marks_taken_off_survive_a_save() {
        let mut world = World::new(crossroads([10.0; 4]).graph);
        let roads: Vec<SegmentId> = world.graph().live_segments().take(2).collect();
        world.controls_mut().set_priority(roads[0], Some(true));
        world.controls_mut().set_priority(roads[1], Some(false));
        let (loaded, _) = load(&save(&world, &Town::new())).expect("a save loads");
        assert_eq!(marks(&loaded), marks(&world));
        assert!(!marks(&world).is_empty());
    }

    #[test]
    fn lights_taken_down_at_a_crossover_stay_down_after_a_save() {
        let (graph, node, _) = crate::testing::crossover(40.0, crate::graph::Lanes::one_way(1));
        let mut world = World::new(graph);
        world.sign_every_junction();
        assert!(world.controls().has_lights(world.graph(), node));
        world.set_lights(node, false, 0.0);
        let (mut loaded, _) = load(&save(&world, &Town::new())).expect("a save loads");
        loaded.sign_every_junction();
        assert!(!loaded.controls().has_lights(loaded.graph(), node));
    }

    #[test]
    fn a_crossover_from_a_save_before_lights_taken_down_gets_its_lights() {
        // Built by hand before crossovers had lights of their own.
        let (graph, node, _) = crate::testing::crossover(40.0, crate::graph::Lanes::one_way(1));
        let world = World::new(graph);
        assert!(!world.controls().has_lights(world.graph(), node));
        let mut bytes = crate::save::tests::before_land(&world, &Town::new());
        crate::save::tests::without_lights_taken_down(&world, &mut bytes);
        let bytes = as_version(&bytes, LIGHTS_TAKEN_DOWN - 1);
        let (loaded, _) = load(&bytes).expect("a save loads");
        assert!(loaded.controls().has_lights(loaded.graph(), node));
        assert!(loaded.junction_is_default(node));
    }

    #[test]
    fn an_old_merge_gets_a_b1_once_and_keeps_the_players_changes() {
        let (graph, node) = crate::testing::slip_road_with_no_lane(
            crate::graph::Lanes::one_way(1),
            false,
            [14.; 2],
        );
        let slip = graph.edge(graph.in_edges(node)[1]).segment;
        let mut world = World::new(graph);
        let town = Town::new();
        for old in [None, Some(Sign::Stop)] {
            world.controls_mut().set_sign(node, slip, old);
            let bytes = as_version(&before_buses(&world, &town), 11);
            let (mut loaded, _) = load(&bytes).unwrap();
            assert_eq!(
                loaded.controls().sign(loaded.graph(), node, slip),
                old.or(Some(Sign::Yield))
            );
            loaded.controls_mut().set_sign(node, slip, None);
            let (mut again, _) = load(&save(&loaded, &town)).unwrap();
            again.sign_every_junction();
            assert_eq!(again.controls().sign(again.graph(), node, slip), None);
        }
    }

    #[test]
    fn an_old_save_marks_the_faster_road_as_priority_road() {
        // A crossroads of a road at 50 from west to east and a street at
        // 30, as a save from before priority roads would have it: no marks
        // and no signs.
        let c = crossroads([14.0, 8.0, 14.0, 8.0]);
        let mut main = [EAST, WEST].map(|arm| (c.graph.edge(c.into[arm]).segment, true));
        main.sort_by_key(|(road, _)| road.0);
        let mut world = World::new(c.graph);
        world.sign_every_junction();
        let signed = (marks(&world), world.controls().signs.clone());
        assert_eq!(signed.0, main);
        world.controls_mut().priority.clear();
        world.controls_mut().signs.clear();
        let mut bytes = before_buses(&world, &Town::new());
        crate::save::tests::remove_scenario_flag(&world, &mut bytes);
        let (_, town) = load(&as_version(&bytes, 9)).expect("a version 9 save loads");
        assert_eq!(town.scenario_name(), "");
        // An old save is the same bytes without the marks, which are an
        // empty table here: one byte, after the roads, signs and lights.
        let mut before = Vec::new();
        world.graph().write(&mut before);
        world.controls().signs.write(&mut before);
        world.controls().lights.write(&mut before);
        let at = HEADER + before.len();
        assert_eq!(bytes[at], 0);
        let old = [&bytes[..at], &bytes[at + 1..]].concat();
        let (loaded, _) = load(&as_version(&old, PRIORITY_ROADS - 1)).expect("an old save loads");
        assert_eq!((marks(&loaded), loaded.controls().signs.clone()), signed);
        // A save from before that one does not load.
        let older = as_version(&old, PRIORITY_ROADS - 2);
        assert!(load(&older).is_err());
    }
}
