//! The gates at the edge of the town: where a road leads on to the town
//! next door.
//!
//! A gate is not a building. Nobody lives or works at it, no tool pulls it
//! down, and nothing is built on it. It stands across a road, and stays
//! where it is whatever happens to that road.
//!
//! A gate is shut or open. While both are open, people from outside drive
//! through the town from one to the other: see `through`. Shut, a gate
//! does nothing. The ground it stands on is its road and the kerbs of it,
//! where nothing can be built anyway, so a town whose gates are shut
//! plays as a town with no gates.
//!
//! The town keeps no door for a gate. Its door, and its ways in and out,
//! are worked out from the roads when asked (see `Gate::door`), so no
//! change to the roads can leave them wrong.

use super::*;

/// How much ground a gate stands on, m: across its road, as wide as a
/// street with its kerbs, and along it.
const SIZE: Vec2 = Vec2::new(2.0 * (LANE_WIDTH + KERB_CLEARANCE), 4.0);
/// How far from the middle of a gate the middle of its road may be, m.
const REACH: f32 = 10.0;
/// Roads whose distances from a gate differ by no more than this are as
/// near as each other, m. More than the gap between a bend as drawn and
/// the true bend, where roads that meet on a bend end.
const AS_NEAR: f32 = 0.05;
/// How far from the end of a road a gate at that end stands, m. Far
/// enough for a car to pull out clear of the end.
#[cfg_attr(not(test), allow(dead_code))]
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

    /// Where the gate meets a road, on `graph` as it is now: see
    /// `roads_at`. `None` while there is no road on the ground in its
    /// reach.
    pub fn door(&self, graph: &Graph) -> Option<Door> {
        roads_at(graph, self.pos, self.heading).into_iter().next()
    }

    /// Where traffic from the town next door comes in through this gate,
    /// and where it leaves through the gate `other`: of the roads in reach
    /// of this gate, the first in the order of `roads_at` with a lane that
    /// leads to a road at `other`, and the first of those there that it
    /// leads to. `None` while there is no way.
    ///
    /// A gate knows no inside and outside: it lies along its road, and
    /// what is in town is wherever the roads lead. So a lane leads into
    /// town if a driver on it can get to the other gate. That is worked
    /// out from the roads when asked, as the door is, so it follows any
    /// change to them; a side kept with the gate would go wrong when a
    /// road is built again the other way round. On two-way roads both are
    /// the doors of the gates. Of a pair of one-way roads, one in and one
    /// out, traffic comes in by one and leaves by the other.
    ///
    /// Each try is a search for a way. Most often the first works: one
    /// search.
    pub fn way_through(&self, graph: &Graph, other: &Gate) -> Option<(Door, Door)> {
        let there = roads_at(graph, other.pos, other.heading);
        (roads_at(graph, self.pos, self.heading).into_iter()).find_map(|way_in| {
            let way_out = there.iter().find(|&&to| leads(graph, way_in, to))?;
            Some((way_in, *way_out))
        })
    }

    /// Where the road `segment` meets the gate, if it is on the ground in
    /// its reach: one of the roads of `roads_at`, without a look at the
    /// others.
    pub(crate) fn door_on(&self, graph: &Graph, segment: SegmentId) -> Option<Door> {
        if !graph.segment_is_live(segment) {
            return None;
        }
        door_on(graph, segment, self.pos).map(|(door, _)| door)
    }

    /// The roads on the ground in reach of the gate.
    pub(super) fn roads(&self, graph: &Graph) -> impl Iterator<Item = SegmentId> {
        doors_near(graph, self.pos)
            .into_iter()
            .map(|(door, _)| door.segment)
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
        if gate.open != open {
            gate.open = open;
            self.gates_changed();
        }
        true
    }

    /// Whether `plot` is on the ground of a gate.
    pub(super) fn on_a_gate(&self, plot: &Plot) -> bool {
        self.gates.iter().any(|gate| plot.crowds(&gate.plot(), 0.0))
    }

    /// Puts a gate, shut, across the road on the ground nearest `point`,
    /// at the place on it nearest `point`. Returns whether it did: there
    /// has to be such a road in reach, and no gate there yet.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn put_gate(&mut self, graph: &Graph, point: Vec2) -> bool {
        let Some(&door) = roads_at(graph, point, Vec2::ZERO).first() else {
            return false;
        };
        let centre = &graph.segment(door.segment).centre;
        let pos = centre.point_at(door.along);
        let mut gate = Gate {
            pos,
            heading: centre.direction_at(door.along),
            name: 0,
            open: false,
        };
        if self.on_a_gate(&gate.plot()) {
            return false;
        }
        // The same place always leads to the same town, and no two gates
        // to one town while there are towns left.
        let towns = TOWNS.len() as u32;
        let first = town_at(pos);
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

/// The place nearest `pos` on each road on the ground whose middle is
/// within `REACH` of it, nearest first. A gate stands on the ground, so a
/// bridge or a ramp over it is not its road.
///
/// Where roads meet in the middle of a gate they are all as near. Of
/// those, a two-way road comes before a one-way road, so that cars can
/// go in and out, then the road most in line with `heading`. Where a gate
/// stands where two pieces of one road meet, the piece ahead of it, in
/// the way it lies, comes first, so that an edit to either piece does not
/// move the door to the other. Then the one built first.
fn roads_at(graph: &Graph, pos: Vec2, heading: Vec2) -> Vec<Door> {
    // One-way roads last, then those least in line, then the pieces
    // behind. How in line is rounded, so that the two pieces of one road
    // are as in line as each other.
    let rank = |door: &Door| {
        let road = graph.segment(door.segment);
        let direction = road.centre.direction_at(door.along);
        let in_line = (direction.dot(heading).abs() * 1000.0).round();
        let ahead = match door.along <= road.centre.length() / 2.0 {
            true => direction,
            false => -direction,
        };
        (road.backward.is_empty(), -in_line, -ahead.dot(heading))
    };
    let by_rank = |a: &Door, b: &Door| {
        let (ra, rb) = (rank(a), rank(b));
        (ra.0.cmp(&rb.0))
            .then(ra.1.total_cmp(&rb.1))
            .then(ra.2.total_cmp(&rb.2))
            .then(a.segment.cmp(&b.segment))
    };
    let mut near = doors_near(graph, pos);
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut roads = Vec::with_capacity(near.len());
    let mut rest = near.as_slice();
    while let Some(&(_, nearest)) = rest.first() {
        let as_near = rest.partition_point(|&(_, apart)| apart <= nearest + AS_NEAR);
        let mut group: Vec<Door> = rest[..as_near].iter().map(|&(door, _)| door).collect();
        group.sort_by(by_rank);
        roads.extend(group);
        rest = &rest[as_near..];
    }
    roads
}

/// The place nearest `pos` on each road on the ground whose middle is
/// within `REACH` of it, and how far that is from `pos`.
fn doors_near(graph: &Graph, pos: Vec2) -> Vec<(Door, f32)> {
    (graph.live_segments())
        .filter_map(|segment| door_on(graph, segment, pos))
        .collect()
}

/// The place nearest `pos` on the road `segment`, and how far that is
/// from `pos`, if it is on the ground and its middle is within `REACH`.
fn door_on(graph: &Graph, segment: SegmentId, pos: Vec2) -> Option<(Door, f32)> {
    let centre = &graph.segment(segment).centre;
    let (along, apart) = centre.nearest_within(pos, REACH)?;
    let height = graph.height(segment, centre.param_at(along));
    let on_the_ground = elevation::meeting(height, 0.0) == elevation::Meeting::Join(0);
    on_the_ground.then_some((Door { segment, along }, apart))
}

/// Whether a driver can get from one door to another.
fn leads(graph: &Graph, from: Door, to: Door) -> bool {
    way_between(graph, from, to, |edge| graph.free_flow_time(edge)).is_some()
}

/// The town that a gate at `pos` leads to, as an index into the list of
/// towns, unless another gate leads there already.
#[cfg_attr(not(test), allow(dead_code))]
fn town_at(pos: Vec2) -> u32 {
    let place = u64::from(pos.x.to_bits()) << 32 | u64::from(pos.y.to_bits());
    Rng::new(place).below(TOWNS.len() as u32)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::curve::Bezier;
    use crate::editor::{self, Options, build_layout, demolish};
    use crate::graph::Edit;
    use crate::graph::Lanes;
    use crate::maps::{self, DEMO_STREET_SPEED};
    use crate::save::tests::damaged;
    use crate::save::{Saved, load, save};
    use crate::upgrade;

    pub(in crate::town) fn hamlet() -> (World, Town) {
        let mut world = World::new(maps::hamlet_with_lanes());
        world.terrain_mut().tiles.unlock_all();
        let mut town = super::super::hamlet();
        town.set_deck_enabled(false);
        let west = &world
            .graph()
            .segment(world.graph().live_segments().next().unwrap())
            .centre;
        let east = &world
            .graph()
            .segment(world.graph().live_segments().nth(2).unwrap())
            .centre;
        let ends = [
            west.point_at(FROM_THE_END),
            east.point_at(east.length() - FROM_THE_END),
        ];
        for end in ends {
            assert!(town.put_gate(world.graph(), end));
        }
        let sites = [
            (Vec2::new(115.0, 480.0), Model::MediumResidential),
            (Vec2::new(175.0, 480.0), Model::MediumResidential),
            (Vec2::new(265.0, 480.0), Model::MediumOffice),
            (Vec2::new(330.0, 480.0), Model::MediumOffice),
            (Vec2::new(185.0, 525.0), Model::SmallCommercial),
        ];
        for (pos, model) in sites {
            let site = town
                .site_near(world.graph(), pos, model)
                .expect("a road is near");
            town.place(world.graph(), site).expect("room for starter");
        }
        town.end_stroke();
        town.settle(world.graph(), 12);
        (world, town)
    }

    pub(in crate::town) fn demo() -> (World, Town) {
        let world = World::new(maps::demo_country());
        let mut town = super::super::demo(world.graph());
        let side = 5.0 * 150.0;
        for x in [0.0, side] {
            assert!(town.put_gate(world.graph(), Vec2::new(x, side / 2.0)));
        }
        (world, town)
    }

    /// The hamlet with a road on from the east end of its main street and
    /// two factories on it, as a player might build on the first day: it
    /// grows, round the gate at that end too.
    pub(in crate::town) fn grown_hamlet() -> (World, Town) {
        let (mut world, mut town) = hamlet();
        let from = Vec2::new(400.0, 500.0);
        build(&mut world, &mut town, from, Vec2::new(580.0, 560.0));
        for beside in [Vec2::new(445.0, 540.0), Vec2::new(535.0, 515.0)] {
            let site = town.site_near(world.graph(), beside, Model::SteelMill);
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

    /// Builds a straight road a level up, from one place in the air to
    /// another: a bridge over what is on the ground between them.
    fn bridge(world: &mut World, from: Vec2, to: Vec2) -> Edit {
        let up = Options {
            reach: 6.0,
            assist: false,
            straight: false,
            lanes: Lanes::two_way(1),
            level: 1,
            flipped: false,
            slip_lane: true,
            hold: None,
        };
        world.edit(|graph| {
            let start = editor::anchor_at_level(graph, from, up.reach, 1);
            let plan = editor::plan_from(graph, (start, 1), None, to, up);
            assert_eq!(plan.problem, None, "{}", plan.summary());
            let (edit, _) = editor::build(graph, &plan, DEMO_STREET_SPEED);
            (edit.clone(), edit)
        })
    }

    /// Gives the street under `point` two lanes each way.
    pub(in crate::town) fn widen(world: &mut World, town: &mut Town, point: Vec2) {
        let picks = upgrade::picks(world.graph(), &[point], 6.0);
        let plan = upgrade::plan(world.graph(), town, 1000, &picks, Lanes::two_way(2), 14.0);
        assert!(upgrade::build(world, &plan));
        let edit = world.last_edit().expect("the upgrade").clone();
        town.make_room_for_roads(world.graph(), &edit, world.tick());
    }

    /// The street with a gate across the middle of it.
    fn street_with_a_gate() -> (World, Town, Gate) {
        let world = World::new(street());
        let mut town = Town::new();
        assert!(town.put_gate(world.graph(), Vec2::new(150.0, 0.0)));
        let gate = town.gates()[0];
        (world, town, gate)
    }

    /// How high the road of a door is at the door, in levels.
    fn height_at(graph: &Graph, door: Door) -> f32 {
        let centre = &graph.segment(door.segment).centre;
        graph.height(door.segment, centre.param_at(door.along))
    }

    /// Whether there is a way from one door to another, and back.
    fn ways_both_ways(graph: &Graph, a: Door, b: Door) -> bool {
        let alone = |edge| graph.free_flow_time(edge);
        way_between(graph, a, b, alone).is_some() && way_between(graph, b, a, alone).is_some()
    }

    #[test]
    fn every_town_has_two_gates_each_with_a_door_and_a_way_from_one_to_the_other() {
        let (hamlet, demo) = (hamlet(), demo());
        let mut towns = vec![
            ("the hamlet".to_string(), hamlet.0.graph().clone(), hamlet.1),
            ("the demo town".to_string(), demo.0.graph().clone(), demo.1),
        ];
        for seed in 0..=5 {
            let (graph, mut town) = maps::made_up_with_lanes(seed);
            let west = &graph.segment(graph.live_segments().next().unwrap()).centre;
            let east = &graph.segment(graph.live_segments().nth(2).unwrap()).centre;
            for end in [
                west.point_at(FROM_THE_END),
                east.point_at(east.length() - FROM_THE_END),
            ] {
                assert!(town.put_gate(&graph, end));
            }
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
                // On two-way roads the way through is from door to door.
                let (gate, other) = (&gates[from], &gates[to]);
                let doors = Some((doors[from], doors[to]));
                assert_eq!(gate.way_through(&graph, other), doors, "{what}");
            }
        }
    }

    #[test]
    fn gates_stand_near_the_ends_of_the_main_street_and_half_way_up_the_ring() {
        // The hamlet and the made-up maps: 8 m from each end of the main
        // street, which is the first three roads.
        let (world, town) = hamlet();
        let maps = vec![(world.graph().clone(), town)];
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

        for model in [
            Model::SmallResidential,
            Model::SmallCommercial,
            Model::SteelMill,
        ] {
            let site = town.site_near(&graph, gate.pos, model).expect("a road");
            assert_eq!(town.problem(&graph, &site), Some(NoSite::Building));
            assert_eq!(town.place(&graph, site), Err(NoSite::Building));
            // The same building further along the street has room.
            let clear = town.site_near(&graph, gate.pos + Vec2::X * 60.0, model);
            assert_eq!(town.problem(&graph, &clear.expect("a road")), None);
        }
        assert!(!town.end_stroke());
        // And nothing stood there to say so but the gate.
        let site = town.site_near(&graph, gate.pos, Model::SmallResidential);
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
            let site = town.site_near(&graph, Vec2::new(x, 12.0), Model::MediumOffice);
            town.place(&graph, site.expect("a road")).expect("room");
        }

        town.settle(&graph, 60);
        assert!(town.homes_grown().0 >= 4);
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
        let site = town.site_near(
            world.graph(),
            Vec2::new(150.0, 20.0),
            Model::SmallResidential,
        );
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
        let behind = (Model::SmallResidential.size().y + SIZE.y) / 2.0 + 0.5;
        town.gates
            .push(bare_gate(site.pos - site.facing * behind, site.facing));
        let room = town.make_room(world.graph(), &edit);
        assert_eq!((room.moved.len(), room.removed), (0, vec![cottage]));
    }

    #[test]
    fn no_tool_pulls_a_gate_down() {
        let (mut world, mut town) = demo();
        let before = town.gates().to_vec();
        let gate = before[0];
        // The bulldozer finds no building where the gate is.
        assert_eq!(town.building_at(gate.pos), None);

        // A road is built right over it, across its own: the gate stays.
        let across = gate.heading.perp();
        let built = build(
            &mut world,
            &mut town,
            gate.pos - across * 60.0,
            gate.pos + across * 20.0,
        );
        assert!(built.added_segments.len() >= 2);
        town.step(&mut world);
        assert_eq!(town.gates(), before);

        // And that road is taken back: it stays.
        assert!(world.undo());
        town.step(&mut world);
        assert_eq!(town.gates(), before);
    }

    #[test]
    fn a_road_in_the_air_is_no_door_for_a_gate_on_the_ground() {
        let (mut world, mut town, gate) = street_with_a_gate();
        let street = gate.door(world.graph()).expect("a door").segment;
        world.edit(|graph| (demolish(graph, street), ()));

        // A bridge right over the gate, across where the street was, and
        // one along it a little to one side.
        let bridges = [
            (Vec2::new(150.0, -60.0), Vec2::new(150.0, 60.0)),
            (Vec2::new(60.0, 5.0), Vec2::new(240.0, 5.0)),
        ];
        for (from, to) in bridges {
            let built = bridge(&mut world, from, to);
            assert!(!built.added_segments.is_empty());
            town.step(&mut world);
            assert_eq!(town.gates()[0].door(world.graph()), None);
        }

        // A road on the ground under them is joined.
        let built = build(
            &mut world,
            &mut town,
            Vec2::new(100.0, -40.0),
            Vec2::new(200.0, 40.0),
        );
        assert!(!built.added_segments.is_empty());
        let door = town.gates()[0].door(world.graph()).expect("a door again");
        assert!(built.added_segments.contains(&door.segment));
        assert_eq!(height_at(world.graph(), door), 0.0);
    }

    #[test]
    fn a_gate_under_a_bridge_keeps_its_door_on_its_street_when_the_street_is_built_again() {
        let (mut world, mut town, gate) = street_with_a_gate();
        bridge(&mut world, Vec2::new(150.0, -60.0), Vec2::new(150.0, 60.0));
        let door = gate.door(world.graph()).expect("a door");
        assert_eq!(height_at(world.graph(), door), 0.0);

        // The street is made wider under the bridge: it is now the newer
        // road of the two, and both run through the middle of the gate.
        widen(&mut world, &mut town, Vec2::new(150.0, 0.0));
        town.step(&mut world);
        let graph = world.graph();
        let door = gate.door(graph).expect("a door");
        assert_eq!(height_at(graph, door), 0.0);
        assert_eq!(graph.segment(door.segment).lanes(), Lanes::two_way(2));
    }

    #[test]
    fn a_gate_has_its_door_on_its_road_when_that_is_made_wider() {
        let (mut world, mut town) = demo();
        let gate = town.gates()[0];
        let was = gate.door(world.graph()).expect("a door");
        widen(&mut world, &mut town, gate.pos);
        town.step(&mut world);

        let graph = world.graph();
        assert!(!graph.segment_is_live(was.segment));
        assert_eq!(town.gates()[0], gate);
        let door = gate.door(graph).expect("a door");
        let road = graph.segment(door.segment);
        assert_eq!(road.lanes(), Lanes::two_way(2));
        assert!(road.centre.point_at(door.along).distance(gate.pos) < 0.1);
        // The way through town is still there.
        let other = town.gates()[1].door(graph).expect("a door");
        assert!(ways_both_ways(graph, door, other));
    }

    /// A gate at the origin that lies east, where a road from the west
    /// and a road from the north end. `one_way` is which of them is one
    /// way, towards the gate, and `first` which is built first.
    fn corner_at_a_gate(one_way: [bool; 2], first: usize) -> (Graph, Gate) {
        let mut graph = Graph::new();
        let corner = graph.add_node(0.0, 0.0);
        let far = [Vec2::new(-100.0, 0.0), Vec2::new(0.0, -100.0)];
        for road in [first, 1 - first] {
            let from = graph.add_node(far[road].x, far[road].y);
            let curve = Bezier::straight(far[road], Vec2::ZERO);
            graph.add_segment(from, corner, curve, 10.0, !one_way[road]);
        }
        (graph, bare_gate(Vec2::ZERO, Vec2::X))
    }

    #[test]
    fn a_junction_built_on_a_gate_leaves_its_door_on_its_own_street() {
        // A road across the street, right through the gate: four roads
        // now end in the middle of it. Then the other way round, so that
        // the roads are numbered the other way.
        for (from, to) in [(-60.0, 60.0), (60.0, -60.0)] {
            let (mut world, mut town, gate) = street_with_a_gate();
            let built = build(
                &mut world,
                &mut town,
                Vec2::new(150.0, from),
                Vec2::new(150.0, to),
            );
            assert_eq!(built.added_segments.len(), 4);
            let graph = world.graph();
            let door = gate.door(graph).expect("a door");
            let road = &graph.segment(door.segment).centre;
            assert!(road.point_at(door.along).distance(gate.pos) < 0.1);
            let heading = road.direction_at(door.along);
            assert!(heading.dot(gate.heading).abs() > 0.99, "{heading}");
        }

        // Two roads that end in the middle of a gate, one in line with it
        // and one across it, whichever was built first.
        for first in [0, 1] {
            let (graph, gate) = corner_at_a_gate([false, false], first);
            let door = gate.door(&graph).expect("a door");
            let heading = graph.segment(door.segment).centre.direction_at(door.along);
            assert_eq!(heading, gate.heading, "built first: {first}");
        }
    }

    #[test]
    fn a_junction_built_on_a_gate_on_a_bend_leaves_its_door_on_its_own_street() {
        // A quarter turn, with a gate put across the middle of it. A gate
        // stands where the road is drawn, a little inside the true bend.
        let curve = Bezier::between(Vec2::ZERO, Vec2::X, Vec2::new(60.0, 60.0), Vec2::Y);
        let mut graph = Graph::new();
        let (start, end) = (graph.add_node(0.0, 0.0), graph.add_node(60.0, 60.0));
        graph.add_segment(start, end, curve, 10.0, true);
        let road = &graph.segment(graph.live_segments().next().unwrap()).centre;
        let half = road.length() / 2.0;
        let gate = bare_gate(road.point_at(half), road.direction_at(half));

        // A road across it meets the bend at the true bend: the roads of
        // the bend end a few millimetres from the gate, and the arm on
        // the inside runs right through it.
        let mut graph = Graph::new();
        let (start, end) = (graph.add_node(0.0, 0.0), graph.add_node(60.0, 60.0));
        let meet = curve.point(0.5);
        let middle = graph.add_node(meet.x, meet.y);
        let (first, second) = curve.split(0.5);
        graph.add_segment(start, middle, first, 10.0, true);
        graph.add_segment(middle, end, second, 10.0, true);
        let across = gate.heading.perp();
        for far in [meet - across * 60.0, meet + across * 60.0] {
            let node = graph.add_node(far.x, far.y);
            graph.add_segment(node, middle, Bezier::straight(far, meet), 10.0, true);
        }
        assert!(gate.pos.distance(meet) > 0.002);

        let door = gate.door(&graph).expect("a door");
        let heading = graph.segment(door.segment).centre.direction_at(door.along);
        assert!(heading.dot(gate.heading).abs() > 0.9, "{heading}");
    }

    #[test]
    fn where_a_gate_parts_two_pieces_of_its_road_the_door_does_not_hang_on_which_was_built_first() {
        // A road from the west and one to the east end in the middle of a
        // gate that lies east, with a road from the north there too. The
        // door is on the piece ahead of the gate, whichever came first.
        let pieces = [
            (Vec2::new(-100.0, 0.0), Vec2::ZERO),
            (Vec2::ZERO, Vec2::new(100.0, 0.0)),
        ];
        for order in [[0, 1], [1, 0]] {
            let mut graph = Graph::new();
            let middle = graph.add_node(0.0, 0.0);
            let north = graph.add_node(0.0, -100.0);
            let curve = Bezier::straight(Vec2::new(0.0, -100.0), Vec2::ZERO);
            graph.add_segment(north, middle, curve, 10.0, true);
            for piece in order {
                let (from, to) = pieces[piece];
                let far = if from == Vec2::ZERO { to } else { from };
                let node = graph.add_node(far.x, far.y);
                let (a, b) = if from == Vec2::ZERO {
                    (middle, node)
                } else {
                    (node, middle)
                };
                graph.add_segment(a, b, Bezier::straight(from, to), 10.0, true);
            }
            let gate = bare_gate(Vec2::ZERO, Vec2::X);
            let door = gate.door(&graph).expect("a door");
            let road = &graph.segment(door.segment).centre;
            let end = road.point_at(road.length());
            assert_eq!(end, Vec2::new(100.0, 0.0), "order: {order:?}");
        }
    }

    #[test]
    fn where_a_one_way_road_meets_a_two_way_road_at_a_gate_the_door_is_on_the_two_way_road() {
        for first in [0, 1] {
            // The road across the gate is one way: the door is on the
            // road in line with the gate.
            let (graph, gate) = corner_at_a_gate([false, true], first);
            let door = gate.door(&graph).expect("a door");
            let road = graph.segment(door.segment);
            assert_eq!(road.lanes(), Lanes::two_way(1), "built first: {first}");
            assert_eq!(road.centre.direction_at(door.along), Vec2::X);
            // Cars can pull out of the gate and in to it.
            let down_the_road = Door {
                along: 20.0,
                ..door
            };
            assert!(ways_both_ways(&graph, door, down_the_road));

            // The road in line with the gate is one way: the door is on
            // the road across it, which cars can take both ways.
            let (graph, gate) = corner_at_a_gate([true, false], first);
            let door = gate.door(&graph).expect("a door");
            let road = graph.segment(door.segment);
            assert_eq!(road.lanes(), Lanes::two_way(1), "built first: {first}");
            assert_eq!(road.centre.direction_at(door.along), Vec2::Y);
        }
    }

    #[test]
    fn of_two_roads_in_reach_a_gate_takes_the_nearer() {
        // A road 4 m north of the gate and one 7 m south of it, built in
        // that order and in the other.
        for nearer_first in [true, false] {
            let mut graph = Graph::new();
            let ys = if nearer_first {
                [-4.0, 7.0]
            } else {
                [7.0, -4.0]
            };
            for y in ys {
                let (west, east) = (graph.add_node(0.0, y), graph.add_node(300.0, y));
                graph.add_road(west, east, 10.0);
            }
            let gate = bare_gate(Vec2::new(150.0, 0.0), Vec2::X);
            let door = gate.door(&graph).expect("a door");
            let kerb = graph.segment(door.segment).centre.point_at(door.along);
            assert!(kerb.distance(Vec2::new(150.0, -4.0)) < 0.01, "{kerb}");
        }
    }

    #[test]
    fn no_gate_is_put_on_top_of_a_gate() {
        let (world, mut town, gate) = street_with_a_gate();
        let graph = world.graph();
        // Not at the same place, and not where the two would overlap.
        assert!(!town.put_gate(graph, gate.pos));
        assert!(!town.put_gate(graph, gate.pos + Vec2::X * (SIZE.y - 0.5)));
        assert!(!town.put_gate(graph, gate.pos + Vec2::new(-2.0, 3.0)));
        assert_eq!(town.gates(), [gate]);
        // Further along the street there is room for one.
        assert!(town.put_gate(graph, gate.pos + Vec2::X * (SIZE.y + 0.5)));
        assert_eq!(town.gates().len(), 2);
        // And none goes where there is no road.
        assert!(!town.put_gate(graph, Vec2::new(150.0, REACH + 1.0)));
    }

    #[test]
    fn two_gates_whose_places_stand_for_one_town_lead_to_two_towns() {
        // The town that a gate put alone at each of many places along the
        // street leads to: more places than there are towns.
        let graph = street();
        let alone = |x: f32| {
            let mut town = Town::new();
            assert!(town.put_gate(&graph, Vec2::new(x, 0.0)));
            let gate = town.gates()[0];
            assert_eq!(gate.name(), TOWNS[town_at(gate.pos) as usize]);
            gate.name()
        };
        let places: Vec<(f32, &str)> = (1..30)
            .map(|place| 10.0 * place as f32)
            .map(|x| (x, alone(x)))
            .collect();
        // Two of them that lead to the same town.
        let (a, b, name) = (places.iter().enumerate())
            .find_map(|(index, &(a, name))| {
                let same = |&&(_, other): &&(f32, &str)| other == name;
                let found = places[index + 1..].iter().find(same);
                found.map(|&(b, _)| (a, b, name))
            })
            .expect("more places than towns");

        // Together, the first leads there and the second to another.
        let mut town = Town::new();
        for x in [a, b] {
            assert!(town.put_gate(&graph, Vec2::new(x, 0.0)));
        }
        assert_eq!(town.gates()[0].name(), name);
        assert_ne!(town.gates()[1].name(), name);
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
                    let site = town.site_near(world.graph(), gate.pos, Model::SmallResidential);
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
