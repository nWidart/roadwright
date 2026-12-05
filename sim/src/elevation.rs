//! Roads at different heights.
//!
//! Every node is at a whole level: the ground, or one or two levels up. A
//! road between nodes at different levels is a ramp, and climbs evenly from
//! one end to the other (see `Graph::height`). Roads only meet at a node,
//! so they only join where they are at the same level; two roads that cross
//! a level or more apart pass over each other, with no junction and no
//! traffic between them.
//!
//! As in Trains World and Cities: Skylines, the player picks the level of
//! the next point of a road, and the road tool works out the ramp.

/// The lowest and the highest level a road can be at.
pub const LOWEST: i8 = 0;
pub const HIGHEST: i8 = 2;
/// How high one level is, m.
pub const LEVEL_HEIGHT: f32 = 5.0;
/// The least length of road that climbs or drops one level, m: a grade of
/// one in eight.
pub const RAMP_LENGTH: f32 = 40.0;
/// Two roads that cross at heights at least this far apart, in levels, pass
/// over each other. Any closer and they meet, if they are at the same whole
/// level there, or else hit each other.
pub const CLEARANCE: f32 = 0.9;
/// Heights this close, in levels, are the same.
const SAME: f32 = 0.1;

/// What happens where two roads cross, at these heights.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    /// They are at the same level there, and make a junction.
    Join(i8),
    /// One goes over the other.
    Pass,
    /// One would run into the side of the other.
    Clash,
}

/// What two roads crossing at heights `a` and `b`, in levels, do there.
pub fn meeting(a: f32, b: f32) -> Meeting {
    let level = a.round();
    if (a - b).abs() >= CLEARANCE {
        Meeting::Pass
    } else if (a - b).abs() < SAME && (a - level).abs() < SAME {
        Meeting::Join(level as i8)
    } else {
        Meeting::Clash
    }
}

/// The grade of a road `length` metres long between levels `from` and
/// `to`, as a fraction: 0.125 for one in eight.
pub fn grade(from: i8, to: i8, length: f32) -> f32 {
    (to - from).abs() as f32 * LEVEL_HEIGHT / length.max(f32::EPSILON)
}

/// How high a road from level `from` to level `to` is at `t`, from 0 at
/// its start to 1 at its end, in levels: a ramp climbs evenly.
pub fn between(from: i8, to: i8, t: f32) -> f32 {
    from as f32 + (to - from) as f32 * t.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roads_join_only_at_the_same_level_and_pass_a_level_apart() {
        assert_eq!(meeting(0.0, 0.0), Meeting::Join(0));
        assert_eq!(meeting(1.02, 0.98), Meeting::Join(1));
        assert_eq!(meeting(1.0, 0.0), Meeting::Pass);
        assert_eq!(meeting(0.0, 2.0), Meeting::Pass);
        // Half way up a ramp is too low to go over and too high to meet.
        assert_eq!(meeting(0.5, 0.0), Meeting::Clash);
        assert_eq!(meeting(0.5, 0.5), Meeting::Clash);
    }

    #[test]
    fn grades_and_heights_stay_in_range() {
        assert!((grade(0, 1, RAMP_LENGTH) - LEVEL_HEIGHT / RAMP_LENGTH).abs() < 1e-6);
        assert!(grade(0, 2, RAMP_LENGTH) > LEVEL_HEIGHT / RAMP_LENGTH);
        assert_eq!(grade(1, 1, 10.0), 0.0);
        assert_eq!(between(0, 2, 0.5), 1.0);
        assert_eq!(between(1, 0, 2.0), 0.0);
    }

    use glam::Vec2;

    use crate::editor::{self, Anchor, Options, Plan, Problem, RoadTool};
    use crate::graph::{Graph, Lanes, NodeId, SegmentId};
    use crate::town::{Building, Model, Town};
    use crate::upgrade;
    use crate::world::World;

    const SPEED: f32 = 14.0;
    const AT: Options = Options {
        reach: 6.0,
        assist: false,
        straight: false,
        lanes: Lanes::two_way(1),
        level: 0,
    };

    fn point(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y)
    }

    fn at(level: i8) -> Options {
        Options { level, ..AT }
    }

    /// A 300 m street on the ground along the x axis from the origin.
    fn street() -> (Graph, SegmentId) {
        let mut graph = Graph::new();
        let (west, east) = (graph.add_node(0.0, 0.0), graph.add_node(300.0, 0.0));
        let (lane, _) = graph.add_road(west, east, SPEED);
        let segment = graph.edge(lane).segment;
        (graph, segment)
    }

    /// The road from `from` at level `from_level` to `to` at the level of
    /// `options`.
    fn plan(graph: &Graph, (from, from_level): (Vec2, i8), to: Vec2, options: Options) -> Plan {
        let start = editor::anchor_at_level(graph, from, options.reach, from_level);
        editor::plan_from(graph, (start, from_level), None, to, options)
    }

    fn node_at(graph: &Graph, at: Vec2) -> NodeId {
        graph
            .live_nodes()
            .find(|&node| graph.node(node).pos.distance(at) < 0.5)
            .expect("a node there")
    }

    #[test]
    fn a_road_a_level_up_passes_over_with_no_junction() {
        let (mut graph, street) = street();
        let over = plan(
            &graph,
            (point(150.0, -100.0), 1),
            point(150.0, 100.0),
            at(1),
        );
        assert_eq!(over.problem, None, "{}", over.summary());
        assert!(over.crossings.is_empty());
        assert_eq!(over.passes.len(), 1);
        assert_eq!(over.passes[0].level, 0);

        let (edit, _) = editor::build(&mut graph, &over, SPEED);
        // The street is not cut, and the bridge has only its two ends.
        assert!(graph.segment_is_live(street));
        assert_eq!(edit.added_nodes.len(), 2);
        for node in edit.added_nodes {
            assert_eq!(graph.node(node).level, 1);
            assert_eq!(graph.segments_at(node).len(), 1);
        }
    }

    #[test]
    fn roads_make_junctions_only_where_their_levels_match() {
        let (mut graph, _) = street();
        let over = plan(
            &graph,
            (point(150.0, -100.0), 1),
            point(150.0, 100.0),
            at(1),
        );
        editor::build(&mut graph, &over, SPEED);

        // A road up at the same level joins the bridge where it crosses it.
        let across = plan(&graph, (point(60.0, -50.0), 1), point(240.0, -50.0), at(1));
        assert_eq!(across.problem, None, "{}", across.summary());
        assert_eq!(across.crossings.len(), 1);
        assert_eq!(across.crossings[0].level, 1);
        editor::build(&mut graph, &across, SPEED);
        let junction = node_at(&graph, point(150.0, -50.0));
        assert_eq!(graph.node(junction).level, 1);
        assert_eq!(graph.segments_at(junction).len(), 4);

        // A road on the ground passes under both.
        let under = plan(&graph, (point(100.0, -80.0), 0), point(200.0, -30.0), at(0));
        assert_eq!(under.problem, None, "{}", under.summary());
        assert!(under.crossings.is_empty());
        assert_eq!(under.passes.len(), 2);

        // The pointer sticks only to roads at the level chosen.
        let on_street = point(100.0, 1.0);
        assert!(matches!(
            editor::anchor_at_level(&graph, on_street, 6.0, 0),
            Anchor::Road { .. }
        ));
        assert_eq!(
            editor::anchor_at_level(&graph, on_street, 6.0, 1),
            Anchor::Free(on_street)
        );
        let on_bridge = point(151.0, 30.0);
        assert!(matches!(
            editor::anchor_at_level(&graph, on_bridge, 6.0, 1),
            Anchor::Road { .. }
        ));
    }

    #[test]
    fn a_ramp_needs_room_to_climb_and_cannot_meet_a_road_half_way_up() {
        let (graph, _) = street();
        let east = point(300.0, 0.0);
        // Up a level from the end of the street.
        let short = plan(&graph, (east, 0), point(330.0, 0.0), at(1));
        assert!(
            matches!(short.problem, Some(Problem::Steep { .. })),
            "{:?}",
            short.problem
        );
        let far = point(300.0 + RAMP_LENGTH + 5.0, 0.0);
        let ramp = plan(&graph, (east, 0), far, at(1));
        assert_eq!(ramp.problem, None, "{}", ramp.summary());
        assert_eq!(ramp.levels, [0, 1]);
        assert!(ramp.summary().contains("grade 11%"), "{}", ramp.summary());
        // Two levels take twice the room.
        let two = plan(&graph, (east, 0), far, at(2));
        assert!(matches!(two.problem, Some(Problem::Steep { .. })));

        // A ramp that crosses the street half way up hits it.
        let clash = plan(&graph, (point(150.0, -50.0), 0), point(150.0, 50.0), at(1));
        assert!(
            matches!(clash.problem, Some(Problem::Clash { .. })),
            "{:?}",
            clash.problem
        );
        // One that is still a whole level up there goes over.
        let over = plan(&graph, (point(150.0, -50.0), 2), point(150.0, 50.0), at(1));
        assert_eq!(over.problem, None, "{}", over.summary());
        assert_eq!(over.passes.len(), 1);
    }

    #[test]
    fn a_raised_road_cannot_end_over_another() {
        let (graph, _) = street();
        let onto = plan(&graph, (point(150.0, -100.0), 1), point(150.0, 2.0), at(1));
        assert!(
            matches!(onto.problem, Some(Problem::OverRoad { .. })),
            "{:?}",
            onto.problem
        );
        let past = plan(&graph, (point(150.0, -100.0), 1), point(150.0, 20.0), at(1));
        assert_eq!(past.problem, None, "{}", past.summary());
    }

    /// The street with a bridge a level up across its middle and ramps down
    /// to the ground at both ends, drawn with the road tool.
    fn overpass() -> World {
        let (graph, _) = street();
        let mut world = World::new(graph);
        draw_overpass(&mut world, |_| {});
        world
    }

    /// Draws the overpass over the street of `world`, calling `each` after
    /// each piece of it is built.
    fn draw_overpass(world: &mut World, mut each: impl FnMut(&World)) {
        let mut tool = RoadTool::default();
        for (x, y, level) in [
            (150.0, -150.0, 0),
            (150.0, -60.0, 1),
            (150.0, 60.0, 1),
            (150.0, 150.0, 0),
        ] {
            if tool.click(world, point(x, y), at(level), SPEED) {
                each(world);
            }
        }
    }

    #[test]
    fn the_road_tool_draws_an_overpass_and_starts_on_a_raised_end_at_its_level() {
        let mut world = overpass();
        let graph = world.graph();
        let levels =
            [-150.0, -60.0, 60.0, 150.0].map(|y| graph.node(node_at(graph, point(150.0, y))).level);
        assert_eq!(levels, [0, 1, 1, 0]);
        // The street goes on under it, in one piece.
        assert_eq!(graph.live_segments().count(), 4);

        // A road started at a raised end starts at its level, whatever
        // level is chosen.
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(150.0, -60.0), at(0), SPEED);
        assert_eq!(tool.start_level(), Some(1));
    }

    #[test]
    fn traffic_above_and_below_never_meets() {
        let mut world = overpass();
        let graph = world.graph();
        let street = graph.segment(SegmentId(0)).forward[0];
        let (north, south) = (
            node_at(graph, point(150.0, -150.0)),
            node_at(graph, point(150.0, 150.0)),
        );
        let over =
            crate::route::shortest_route(graph, north, south, |edge| graph.free_flow_time(edge))
                .expect("a way over the bridge");
        // Nothing turns from one onto the other.
        for &lane in &over {
            let exits = graph.turns(lane).iter();
            assert!(
                exits
                    .map(|turn| graph.edge(turn.exit).segment)
                    .all(|road| road != SegmentId(0))
            );
        }
        // A car alone on the street takes as long as each of a stream of
        // them with a stream crossing over the bridge above.
        let mut times = Vec::new();
        let mut run = |world: &mut World, steps: u32| {
            for _ in 0..steps {
                world.step();
                let arrivals = world.arrivals().iter();
                let on_street = arrivals.filter(|arrival| arrival.legs[0].edge == street);
                times.extend(on_street.map(|arrival| arrival.travel_time));
            }
        };
        world.spawn(vec![street]).expect("room on the street");
        run(&mut world, 1000);
        for _ in 0..12 {
            world.spawn(vec![street]).expect("room on the street");
            world.spawn(over.clone()).expect("room on the bridge");
            run(&mut world, 100);
        }
        run(&mut world, 1000);
        assert_eq!(world.vehicle_count(), 0);
        assert_eq!(times.len(), 13);
        let alone = times[0];
        assert!(
            times.iter().all(|time| (time - alone).abs() < 0.15),
            "{times:?}"
        );
    }

    #[test]
    fn a_bridge_leaves_the_buildings_under_it_standing() {
        let (graph, _) = street();
        let mut world = World::new(graph);
        let mut town = Town::new();
        let site = town.site_near(world.graph(), point(150.0, -12.0), Model::Cottage);
        let home = town.place(world.graph(), site.unwrap()).unwrap();
        town.end_stroke();
        let before = town.entities().get::<&Building>(home).map(|b| *b).unwrap();

        // The overpass, its bridge over the cottage, made room for as the
        // game does.
        draw_overpass(&mut world, |world| {
            town.make_room_for_roads(world.graph(), world.last_edit().unwrap());
        });
        town.step(&mut world);
        let after = town.entities().get::<&Building>(home).map(|b| *b);
        assert_eq!(after.map(|b| b.pos), Ok(before.pos));
    }

    #[test]
    fn upgrades_grids_and_parallel_roads_work_beside_raised_roads() {
        let mut world = overpass();
        // Made wider, the bridge stays up.
        let picks = upgrade::picks(world.graph(), &[point(150.0, 30.0)], 4.0);
        let bridge = picks[0].segment;
        assert_eq!(world.graph().height(bridge, 0.5), 1.0);
        let avenue = Lanes::two_way(2);
        let wider = upgrade::plan(world.graph(), &Town::new(), 1000, &picks, avenue, SPEED);
        assert_eq!(wider.problem, None);
        assert!(upgrade::build(&mut world, &wider));
        let graph = world.graph();
        let (now, _) = graph.nearest_segment(point(150.0, 30.0), 4.0).unwrap();
        assert_ne!(now, bridge);
        assert_eq!(graph.height(now, 0.5), 1.0);
        assert_eq!(graph.segment(now).lanes(), avenue);

        // A grid laid under the bridge does not join it.
        let grid = editor::grid(graph, point(90.0, 0.0), point(210.0, 50.0), 40.0, AT);

        let layout = editor::plan_layout(graph, &grid.pieces, Lanes::two_way(1));
        assert_eq!(layout.problem(), None, "{}", layout.summary());
        let mut trial = graph.clone();
        editor::build_layout(&mut trial, &grid.pieces, SPEED, Lanes::two_way(1));
        assert!(trial.live_segments().count() > graph.live_segments().count());
        for node in trial.live_nodes() {
            if trial.node(node).level == 1 {
                assert_eq!(trial.segments_at(node).len(), 2);
            }
        }

        // There is no road beside a raised one, but one beside the street
        // goes under the bridge.
        assert!(editor::parallel(graph, point(160.0, 30.0), 30.0).is_none());
        let beside = editor::parallel(graph, point(60.0, -10.0), 30.0).expect("beside the street");
        let layout = editor::plan_layout(graph, &beside.pieces, Lanes::two_way(1));
        assert_eq!(layout.problem(), None, "{}", layout.summary());
        assert!(layout.plans.iter().all(|plan| plan.crossings.is_empty()));
    }
}
