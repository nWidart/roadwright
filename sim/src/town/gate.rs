//! The gates at the edge of the town: where a road leads on to the town
//! next door.
//!
//! A gate is not a building. Nobody lives or works at it, no tool pulls it
//! down, and nothing is built on it. It stands across a road, and stays
//! where it is whatever happens to that road.
//!
//! A gate is shut or open. Shut, it does nothing. The ground it stands on
//! is its road and the kerbs of it, where nothing can be built anyway, so
//! a town whose gates are shut plays as a town with no gates.
//!
//! The town keeps no door for a gate. Its door is worked out from the
//! roads when asked (see `Gate::door`), so no change to the roads can
//! leave it wrong.

use super::*;

/// How much ground a gate stands on, m: across its road, as wide as a
/// street with its kerbs, and along it.
const SIZE: Vec2 = Vec2::new(2.0 * (LANE_WIDTH + KERB_CLEARANCE), 4.0);
/// How far from the middle of a gate the middle of its road may be, m.
const REACH: f32 = 10.0;
/// How far from the end of a road a gate at that end stands, m. Far
/// enough for a car to pull out clear of the end.
pub(super) const FROM_THE_END: f32 = 8.0;

/// The towns next door.
const TOWNS: [&str; 16] = [
    "Alderbrook",
    "Birchfield",
    "Coldwater",
    "Dunmere",
    "Elmstead",
    "Foxholt",
    "Greywell",
    "Harrowby",
    "Ingleby",
    "Larkstone",
    "Netherby",
    "Oakhaven",
    "Penmoor",
    "Redwater",
    "Stonebeck",
    "Thornley",
];

/// A way out of town, and in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    /// The middle of the gate.
    pub pos: Vec2,
    /// Unit direction along the road it was put across.
    pub heading: Vec2,
    /// Index into the list of towns.
    pub(super) name: u32,
    /// Whether traffic from outside may come through.
    pub open: bool,
}

impl Gate {
    /// The town that the gate leads to.
    pub fn name(&self) -> &'static str {
        TOWNS[self.name as usize % TOWNS.len()]
    }

    /// Where the gate meets a road, on `graph` as it is now: the place
    /// nearest the gate on the nearest road in its reach. `None` while
    /// there is no such road.
    pub fn door(&self, graph: &Graph) -> Option<Door> {
        let (segment, along) = graph.nearest_segment(self.pos, REACH)?;
        Some(Door { segment, along })
    }

    /// The ground it stands on.
    fn plot(&self) -> Plot {
        Plot {
            pos: self.pos,
            facing: self.heading,
            half: SIZE / 2.0,
        }
    }
}

impl Town {
    /// The gates of the town, in the order they were put up. The place of
    /// a gate in the list names it: gates never go.
    pub fn gates(&self) -> &[Gate] {
        &self.gates
    }

    /// Opens or shuts a gate. Returns whether there is such a gate.
    pub fn set_gate_open(&mut self, gate: usize, open: bool) -> bool {
        let Some(gate) = self.gates.get_mut(gate) else {
            return false;
        };
        gate.open = open;
        true
    }

    /// Whether `plot` is on the ground of a gate.
    pub(super) fn on_a_gate(&self, plot: &Plot) -> bool {
        self.gates.iter().any(|gate| plot.crowds(&gate.plot(), 0.0))
    }

    /// Puts a gate, shut, across the road nearest `point`, at the place on
    /// it nearest `point`. Returns whether it did: there has to be a road
    /// in reach, and no gate there yet.
    pub(super) fn put_gate(&mut self, graph: &Graph, point: Vec2) -> bool {
        let Some((road, along)) = graph.nearest_segment(point, REACH) else {
            return false;
        };
        let centre = &graph.segment(road).centre;
        let pos = centre.point_at(along);
        let mut gate = Gate {
            pos,
            heading: centre.direction_at(along),
            name: 0,
            open: false,
        };
        if self.on_a_gate(&gate.plot()) {
            return false;
        }
        // The same place always leads to the same town, and no two gates
        // to one town while there are towns left.
        let towns = TOWNS.len() as u32;
        let place = u64::from(pos.x.to_bits()) << 32 | u64::from(pos.y.to_bits());
        let first = Rng::new(place).below(towns);
        let taken = |name: &u32| self.gates.iter().any(|other| other.name % towns == *name);
        let mut names = (0..towns).map(|step| (first + step) % towns);
        gate.name = names.find(|name| !taken(name)).unwrap_or(first);
        self.gates.push(gate);
        true
    }

    /// Whether the gates read from a save are ones that the town can
    /// hold: each is somewhere, and lies some way.
    pub(crate) fn gates_make_sense(&self) -> bool {
        let sound = |gate: &Gate| gate.pos.is_finite() && gate.heading.is_normalized();
        self.gates.iter().all(sound)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::editor::{build_layout, demolish};
    use crate::graph::Lanes;
    use crate::maps::{self, DEMO_STREET_SPEED};
    use crate::save::tests::damaged;
    use crate::save::{Saved, load, save};
    use crate::upgrade;

    fn hamlet() -> (World, Town) {
        let world = World::new(maps::hamlet());
        let town = super::super::hamlet(world.graph()).expect("the hamlet fits");
        (world, town)
    }

    fn demo() -> (World, Town) {
        let world = World::new(maps::demo_country());
        let town = super::super::demo(world.graph());
        (world, town)
    }

    /// The hamlet with a road on from the east end of its main street and
    /// two factories on it, as a player might build on the first day: it
    /// grows, round the gate at that end too.
    fn grown_hamlet() -> (World, Town) {
        let (mut world, mut town) = hamlet();
        let from = Vec2::new(400.0, 500.0);
        build(&mut world, &mut town, from, Vec2::new(520.0, 560.0));
        for beside in [Vec2::new(430.0, 534.0), Vec2::new(470.0, 526.0)] {
            let site = town.site_near(world.graph(), beside, Model::Factory);
            (town.place(world.graph(), site.expect("a road is near"))).expect("room for it");
        }
        town.end_stroke();
        (world, town)
    }

    /// A street 300 m long from the origin east, with nothing on it.
    fn street() -> Graph {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        graph.add_road(west, east, 10.0);
        graph
    }

    /// A gate that the town did not put up, with no road in reach.
    fn bare_gate(pos: Vec2, heading: Vec2) -> Gate {
        Gate {
            pos,
            heading,
            name: 0,
            open: false,
        }
    }

    /// Builds a straight road, and has the town make room for it.
    fn build(world: &mut World, town: &mut Town, from: Vec2, to: Vec2) -> Edit {
        let piece = Bezier::straight(from, to);
        let built = world.edit(|graph| {
            let edit = build_layout(graph, &[piece], DEMO_STREET_SPEED, Lanes::default());
            (edit.clone(), edit)
        });
        town.make_room_for_roads(world.graph(), &built, world.tick());
        town.roads_built(world.graph(), &built, world.tick(), false);
        built
    }

    #[test]
    fn every_town_has_two_gates_each_with_a_door_and_a_way_from_one_to_the_other() {
        let (hamlet, demo) = (hamlet(), demo());
        let mut towns = vec![
            ("the hamlet".to_string(), hamlet.0.graph().clone(), hamlet.1),
            ("the demo town".to_string(), demo.0.graph().clone(), demo.1),
        ];
        for seed in 0..=60 {
            let (graph, town) = maps::made_up(seed);
            towns.push((format!("seed {seed}"), graph, town));
        }
        for (what, graph, town) in towns {
            let gates = town.gates();
            assert_eq!(gates.len(), 2, "{what}");
            assert_ne!(gates[0].name(), gates[1].name(), "{what}");
            assert!(gates.iter().all(|gate| !gate.open), "{what}");
            let doors: Vec<Door> = (gates.iter())
                .map(|gate| gate.door(&graph).expect(&what))
                .collect();
            let alone = |edge| graph.free_flow_time(edge);
            for (from, to) in [(0, 1), (1, 0)] {
                let way = way_between(&graph, doors[from], doors[to], alone);
                assert!(way.is_some(), "{what}: no way from gate {from} to {to}");
            }
        }
    }

    #[test]
    fn gates_stand_near_the_ends_of_the_main_street_and_half_way_up_the_ring() {
        // The hamlet and the made-up maps: 8 m from each end of the main
        // street, which is the first three roads.
        let (world, town) = hamlet();
        let mut maps = vec![(world.graph().clone(), town)];
        maps.extend((0..=60).map(maps::made_up));
        for (graph, town) in maps {
            let doors: Vec<Door> = (town.gates().iter())
                .map(|gate| gate.door(&graph).expect("a door"))
                .collect();
            let main: Vec<SegmentId> = graph.live_segments().take(3).collect();
            assert_eq!((doors[0].segment, doors[1].segment), (main[0], main[2]));
            let from_west = doors[0].along;
            let from_east = graph.segment(main[2]).centre.length() - doors[1].along;
            for from_the_end in [from_west, from_east] {
                assert!((from_the_end - FROM_THE_END).abs() < 0.1, "{from_the_end}");
            }
            // Each end is the end of the street: no other road meets it.
            let (west, east) = (graph.segment(main[0]).from, graph.segment(main[2]).to);
            for end in [west, east] {
                assert_eq!(graph.segments_at(end).len(), 1);
            }
        }

        // The demo town: on the ring, half way up its west and east sides.
        let (_, town) = demo();
        let side = 150.0 * (maps::DEMO_COLS - 1) as f32;
        for (gate, x) in town.gates().iter().zip([0.0, side]) {
            assert!(gate.pos.distance(Vec2::new(x, side / 2.0)) < 0.1);
            assert_eq!(gate.heading.x, 0.0);
        }
    }

    #[test]
    fn a_gate_stays_when_its_road_goes_and_joins_a_road_in_reach_again() {
        let (mut world, mut town) = hamlet();
        let before = town.gates().to_vec();
        let gate = before[0];
        let door = gate.door(world.graph()).expect("a door");
        let other = before[1].door(world.graph());

        // Its road is taken away: the gate stays, with no door.
        world.edit(|graph| (demolish(graph, door.segment), ()));
        town.step(&mut world);
        assert_eq!(town.gates(), before);
        assert_eq!(town.gates()[0].door(world.graph()), None);
        assert_eq!(town.gates()[1].door(world.graph()), other);

        // Undo puts the road back, and the door with it.
        assert!(world.undo());
        assert_eq!(town.gates()[0].door(world.graph()), Some(door));
        town.step(&mut world);
        assert_eq!(town.gates()[0].door(world.graph()), Some(door));

        // The road goes again. A road built out of reach is not joined.
        world.edit(|graph| (demolish(graph, door.segment), ()));
        let across = gate.heading.perp();
        let far = gate.pos - across * (REACH + 2.0);
        let along = gate.heading * 40.0;
        let built = build(&mut world, &mut town, far - along, far + along);
        assert!(!built.added_segments.is_empty());
        town.step(&mut world);
        assert_eq!(town.gates()[0].door(world.graph()), None);

        // One built past the gate, a little to one side and at an angle,
        // is.
        let near = gate.pos + across * 3.0;
        let along = (gate.heading + across * 0.1).normalize() * 40.0;
        let built = build(&mut world, &mut town, near - along, near + along);
        assert!(!built.added_segments.is_empty());
        town.step(&mut world);
        assert_eq!(town.gates(), before);
        let joined = town.gates()[0].door(world.graph()).expect("a door again");
        assert!(built.added_segments.contains(&joined.segment));
        let centre = &world.graph().segment(joined.segment).centre;
        assert!(centre.point_at(joined.along).distance(gate.pos) <= 3.0);
    }

    #[test]
    fn nothing_is_built_on_a_gate() {
        // A gate left with no road, and a street past it: far enough for
        // the gate not to join it, near enough for a building beside the
        // street to stand on the gate.
        let graph = street();
        let mut town = Town::new();
        let gate = bare_gate(Vec2::new(150.0, -REACH - 2.0), Vec2::X);
        town.gates.push(gate);
        assert_eq!(gate.door(&graph), None);

        for model in [Model::Cottage, Model::Park, Model::Factory] {
            let site = town.site_near(&graph, gate.pos, model).expect("a road");
            assert_eq!(town.problem(&graph, &site), Some(NoSite::Building));
            assert_eq!(town.place(&graph, site), Err(NoSite::Building));
            // The same building further along the street has room.
            let clear = town.site_near(&graph, gate.pos + Vec2::X * 60.0, model);
            assert_eq!(town.problem(&graph, &clear.expect("a road")), None);
        }
        assert!(!town.end_stroke());
        // And nothing stood there to say so but the gate.
        let site = town.site_near(&graph, gate.pos, Model::Cottage);
        town.gates.clear();
        assert_eq!(town.problem(&graph, &site.expect("a road")), None);
    }

    #[test]
    fn a_town_grows_round_a_gate_and_never_onto_it() {
        // That gate again, with offices each side of it on the street.
        let graph = street();
        let mut town = Town::new();
        town.gates
            .push(bare_gate(Vec2::new(150.0, -REACH - 2.0), Vec2::X));
        for x in [110.0, 190.0] {
            let site = town.site_near(&graph, Vec2::new(x, 12.0), Model::Offices);
            town.place(&graph, site.expect("a road")).expect("room");
        }

        town.settle(&graph, 60);
        assert!(town.homes_grown().0 > 10);
        let mut buildings = town.entities.query::<&Building>();
        assert!(
            buildings
                .iter()
                .all(|building| !town.on_a_gate(&building.plot()))
        );
        // Homes went up on its side of the street, west and east of it.
        let homes = |west: bool| {
            let mut buildings = town.entities.query::<&Building>();
            let near =
                |building: &&Building| building.pos.y < 0.0 && (building.pos.x < 150.0) == west;
            buildings.iter().filter(near).count()
        };
        assert!(homes(true) > 0 && homes(false) > 0);
    }

    #[test]
    fn a_building_is_not_pushed_back_onto_a_gate() {
        // A cottage beside a street that is then made wider.
        let mut world = World::new(street());
        let mut town = Town::new();
        let site = town.site_near(world.graph(), Vec2::new(150.0, 12.0), Model::Cottage);
        let site = site.expect("a road");
        let cottage = town.place(world.graph(), site).expect("room");
        let picks = upgrade::picks(world.graph(), &[Vec2::new(150.0, 0.0)], 6.0);
        let plan = upgrade::plan(world.graph(), &town, 1000, &picks, Lanes::two_way(2), 14.0);
        assert!(upgrade::build(&mut world, &plan));
        let edit = world.last_edit().expect("the upgrade").clone();

        // With open ground behind it, it moves back.
        let room = town.make_room(world.graph(), &edit);
        assert_eq!((room.moved.len(), room.removed.len()), (1, 0));

        // With a gate just behind it, it has nowhere to go and comes
        // down.
        let behind = (Model::Cottage.size().y + SIZE.y) / 2.0 + 0.5;
        town.gates
            .push(bare_gate(site.pos - site.facing * behind, site.facing));
        let room = town.make_room(world.graph(), &edit);
        assert_eq!((room.moved.len(), room.removed), (0, vec![cottage]));
    }

    #[test]
    fn no_tool_pulls_a_gate_down() {
        let (mut world, mut town) = hamlet();
        let before = town.gates().to_vec();
        let gate = before[0];
        // The bulldozer finds no building where the gate is.
        assert_eq!(town.building_at(gate.pos), None);

        // A road built right over it, across its own, moves buildings and
        // pulls them down. The gate stays.
        let across = gate.heading.perp() * 60.0;
        build(&mut world, &mut town, gate.pos - across, gate.pos + across);
        town.step(&mut world);
        assert_eq!(town.gates(), before);

        // Taking back what was built by hand, and every change to the
        // roads, leaves it too.
        while town.undo(world.graph(), world.tick()) {}
        while world.undo() {}
        town.step(&mut world);
        assert_eq!(town.gates(), before);
    }

    #[test]
    fn a_gate_is_opened_and_shut_by_its_place_in_the_list() {
        let (_, mut town) = hamlet();
        let open =
            |town: &Town| -> Vec<bool> { town.gates().iter().map(|gate| gate.open).collect() };
        assert!(town.set_gate_open(1, true));
        assert_eq!(open(&town), [false, true]);
        assert!(town.set_gate_open(1, false));
        assert_eq!(open(&town), [false, false]);
        assert!(!town.set_gate_open(2, true));
    }

    #[test]
    fn a_town_saved_and_loaded_has_the_same_gates_open_or_shut_as_they_were() {
        let (mut world, mut town) = hamlet();
        assert!(town.set_gate_open(1, true));
        // Saved with the road of the first gate gone: it has no door.
        let road = town.gates()[0].door(world.graph()).expect("a door").segment;
        world.edit(|graph| (demolish(graph, road), ()));
        town.step(&mut world);

        let (loaded_world, loaded) = load(&save(&world, &town)).expect("a save loads");
        assert_eq!(loaded.gates(), town.gates());
        assert!(!loaded.gates()[0].open && loaded.gates()[1].open);
        for (gate, was) in loaded.gates().iter().zip(town.gates()) {
            assert_eq!(gate.name(), was.name());
            assert_eq!(gate.door(loaded_world.graph()), was.door(world.graph()));
        }
        assert_eq!(loaded.gates()[0].door(loaded_world.graph()), None);
        assert!(loaded.gates()[1].door(loaded_world.graph()).is_some());
    }

    #[test]
    fn a_gate_that_a_town_can_never_hold_gives_an_error() {
        let loads = |change: &dyn Fn(&mut Gate)| {
            let (world, mut town) = hamlet();
            change(&mut town.gates[0]);
            load(&save(&world, &town)).is_ok()
        };
        assert!(loads(&|_| {}));
        assert!(loads(&|gate| gate.open = true));
        // A gate that is nowhere, or lies no way.
        assert!(!loads(&|gate| gate.pos.x = f32::NAN));
        assert!(!loads(&|gate| gate.pos.y = f32::INFINITY));
        assert!(!loads(&|gate| gate.heading = Vec2::ZERO));
        assert!(!loads(&|gate| gate.heading = Vec2::new(f32::NAN, 1.0)));
        assert!(!loads(&|gate| gate.heading *= 3.0));
    }

    /// Damage to the gates that the checksum does not catch gives an
    /// error, or a game that tells of its gates, builds beside them and
    /// steps on.
    #[test]
    fn damaged_gates_give_an_error_or_a_game_and_no_panic() {
        let (world, town) = hamlet();
        let bytes = save(&world, &town);
        // The gates come just before the letters, which come last.
        let (mut gates, mut letters) = (Vec::new(), Vec::new());
        town.gates.write(&mut gates);
        town.letters.write(&mut letters);
        town.thanks.write(&mut letters);
        town.no_letter_before.write(&mut letters);
        assert!(bytes.ends_with(&[gates.clone(), letters.clone()].concat()));

        let first = bytes.len() - letters.len() - gates.len();
        let (mut errors, mut games) = (0, 0);
        for at in first..first + gates.len() {
            for flip in [0x01, 0x40, 0x80, 0xff] {
                let Ok((mut world, mut town)) = load(&damaged(&bytes, at, flip)) else {
                    errors += 1;
                    continue;
                };
                games += 1;
                for gate in town.gates().to_vec() {
                    assert!(!gate.name().is_empty());
                    gate.door(world.graph());
                    let site = town.site_near(world.graph(), gate.pos, Model::Cottage);
                    if let Some(site) = site {
                        town.problem(world.graph(), &site);
                    }
                }
                for _ in 0..ticks(HOUR) {
                    town.step(&mut world);
                }
            }
        }
        assert!(errors > 0 && games > 0, "{errors} errors, {games} games");
    }

    /// What a town shows of how it plays: its figures, how many cars are
    /// out, how many letters are open, and where each building stands.
    type Played = (Summary, usize, usize, Vec<(Model, Vec2, u32)>);

    fn played(world: &World, town: &Town) -> Played {
        let mut buildings = town.entities.query::<&Building>();
        let buildings = (buildings.iter())
            .map(|building| (building.model, building.pos, building.taken))
            .collect();
        let cars = world.vehicle_count();
        (town.summary(world), cars, town.letters.len(), buildings)
    }

    /// The hamlet, the hamlet that grows round the end of its main
    /// street, and the demo town, each beside the same town with its
    /// gates taken away: they are the same at every look.
    #[test]
    fn a_town_whose_gates_are_shut_plays_as_a_town_with_no_gates() {
        let hamlet: fn() -> (World, Town) = hamlet;
        for (new, days) in [(hamlet, 2.0), (grown_hamlet, 5.0), (demo, 0.6)] {
            let ((mut world, mut town), (mut bare_world, mut bare)) = (new(), new());
            assert_eq!(town.gates().len(), 2);
            bare.gates.clear();
            for step in 0..ticks(days * DAY) {
                town.step(&mut world);
                bare.step(&mut bare_world);
                if step % 100 == 0 {
                    let same = played(&world, &town) == played(&bare_world, &bare);
                    assert!(same, "step {step} of {days} days");
                }
            }
            assert_eq!(played(&world, &town), played(&bare_world, &bare));
            assert!(town.summary(&world).people > 0);
        }
    }
}
