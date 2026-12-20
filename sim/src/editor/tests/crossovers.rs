//! A diverging diamond drawn by hand with the ordinary road tool, the way a
//! player would: a motorway, a street over it on a bridge, its two
//! carriageways crossing over on each side, and the ramps.

use super::*;
use crate::junction;

const STREET: f32 = 50.0 / 3.6;
const MOTORWAY: f32 = 120.0 / 3.6;

/// Where to click: x and y, and the level.
type Click = (f32, f32, i8);

/// Draws a road through `points` with the road tool, clicking exactly at
/// each in turn, as a player who aims there would, and stops. Panics with
/// the tool's note if a piece cannot be built, and if the road stops before
/// the last click.
fn draw(world: &mut World, points: &[Click], options: Options, speed: f32) {
    let mut tool = RoadTool::default();
    let at = |&(x, y, _): &Click| point(x, y);
    tool.click(world, at(&points[0]), options, speed);
    for spot in &points[1..] {
        let options = Options {
            level: spot.2,
            ..options
        };
        assert!(tool.is_drawing(), "the road stopped before {spot:?}");
        let to = at(spot);
        if !tool.click(world, to, options, speed) {
            let Preview::Road(plan) = tool.preview_at_speed(world.graph(), to, options, speed)
            else {
                unreachable!()
            };
            panic!("to {to}: {}", plan.summary());
        }
    }
    tool.stop();
}

#[test]
fn a_diverging_diamond_drawn_by_hand_crosses_over_under_lights_and_takes_every_way() {
    let mut world = World::new(Graph::new());
    // The motorway, southbound on the west and northbound on the east, and
    // the street, two-way at each end.
    for (from, to, options, speed) in [
        ((-10.0, -600.0), (-10.0, 600.0), one_way(2), MOTORWAY),
        ((10.0, 600.0), (10.0, -600.0), one_way(2), MOTORWAY),
        ((-500.0, 0.0), (-300.0, 0.0), HELP, STREET),
        ((500.0, 0.0), (300.0, 0.0), HELP, STREET),
    ] {
        draw(
            &mut world,
            &[along(from.0, from.1), along(to.0, to.1)],
            options,
            speed,
        );
    }
    // Eastbound: it splits off the street, crosses over to the left, climbs
    // over the motorway, comes down, crosses back over and joins the street.
    let eastbound = [
        along(-300.0, 0.0),
        along(-240.0, 12.0),
        along(-114.0, 0.0),
        along(-63.0, -10.0),
        (-20.0, -10.0, 1),
        (20.0, -10.0, 1),
        along(63.0, -10.0),
        along(114.0, 0.0),
        along(240.0, 12.0),
        along(300.0, 0.0),
    ];
    draw(&mut world, &eastbound, one_way(1), STREET);
    // Westbound, the same turned round. It crosses eastbound where the
    // player clicks on it, and goes on across in one road.
    let turned = |(x, y, level): Click| (-x, -y, level);
    draw(&mut world, &eastbound.map(turned), one_way(1), STREET);

    // The ramps on the west, then the same turned round on the east. Left
    // turns join and leave the street between the crossovers, from its
    // left; each ramp also has a branch for the right turn, which joins or
    // leaves the street outside them, at a place the player picks by eye.
    let ramp = one_way(1);
    for side in [1.0, -1.0] {
        let click = |x: f32, y: f32| along(side * x, side * y);
        // Off the southbound motorway: onto eastbound from its left, and a
        // branch onto westbound.
        let off = [
            (-14.0, -350.0),
            (-40.0, -150.0),
            (-55.0, -80.0),
            (-63.0, -10.0),
        ];
        draw(&mut world, &off.map(|(x, y)| click(x, y)), ramp, STREET);
        draw(
            &mut world,
            &[click(-55.0, -80.0), click(-180.0, -20.0)],
            ramp,
            STREET,
        );
        // Onto the southbound motorway: off westbound to its left, and a
        // branch from eastbound.
        let on = [(-63.0, 10.0), (-55.0, 80.0), (-40.0, 150.0), (-14.0, 350.0)];
        draw(&mut world, &on.map(|(x, y)| click(x, y)), ramp, STREET);
        draw(
            &mut world,
            &[click(-180.0, 20.0), click(-55.0, 80.0)],
            ramp,
            STREET,
        );
    }

    let graph = world.graph();
    let crossovers: Vec<NodeId> = graph
        .live_nodes()
        .filter(|&node| junction::is_crossover(graph, node))
        .collect();
    let at: Vec<Vec2> = crossovers.iter().map(|&n| graph.node(n).pos).collect();
    assert_eq!(crossovers.len(), 2, "{at:?}");
    assert!((at[0].distance(at[1]) - 228.0).abs() < 1.0, "{at:?}");
    for &node in &crossovers {
        // The carriageways cross at a shallow angle, each bending the same
        // way through the X.
        let from: Vec<Vec2> = (graph.in_edges(node).iter())
            .map(|&lane| graph.segment(graph.edge(lane).segment).direction_from(node))
            .collect();
        let degrees = 180.0 - degrees_between(from[0], from[1]);
        assert!((40.0..junction::CROSSOVER).contains(&degrees), "{degrees}");
        // One junction of the four carriageways, with no other close by.
        let here = graph.node(node).pos;
        assert_eq!(graph.segments_at(node).len(), 4);
        let close = (graph.live_nodes())
            .filter(|&other| other != node && graph.is_junction(other))
            .find(|&other| graph.node(other).pos.distance(here) < 40.0);
        assert_eq!(
            close.map(|n| graph.node(n).pos),
            None,
            "beside the crossover at {here}"
        );
        let controls = world.controls();
        assert!(controls.has_lights(graph, node), "at {here}");
        assert_eq!(controls.phases(graph, node).len(), 2, "at {here}");
        // Every lane goes straight on: nobody turns back onto the other
        // carriageway.
        for &lane in graph.in_edges(node) {
            let road = graph.edge(lane).segment;
            let on = graph.carries_on(node, road);
            for exit in crate::testing::exits(graph, lane) {
                assert_eq!(Some(graph.edge(exit).segment), on, "at {here}");
            }
        }
    }

    // From every end that leads in to every end that leads out, but back
    // the way it came: the street ends, and the motorway to the north and
    // the south.
    let end = |x: f32, y: f32| node_at(graph, point(x, y));
    let (west, east) = (end(-500.0, 0.0), end(500.0, 0.0));
    let (from_north, to_south) = (end(-10.0, -600.0), end(-10.0, 600.0));
    let (from_south, to_north) = (end(10.0, 600.0), end(10.0, -600.0));
    // With how many crossovers each passes: two straight along the
    // street, one for a left turn, and none for a right turn or along the
    // motorway.
    let trips = [
        (west, [(east, 2), (to_north, 1), (to_south, 0)]),
        (east, [(west, 2), (to_south, 1), (to_north, 0)]),
        (from_north, [(east, 1), (west, 0), (to_south, 0)]),
        (from_south, [(west, 1), (east, 0), (to_north, 0)]),
    ];
    let mut routes = Vec::new();
    for (from, ends) in trips {
        for (to, crossed) in ends {
            let trip = format!("{} to {}", graph.node(from).pos, graph.node(to).pos);
            let route = shortest_route(graph, from, to, |edge| graph.free_flow_time(edge))
                .unwrap_or_else(|| panic!("no way from {trip}"));
            // Never back along the road it came by, nor round onto the
            // other carriageway.
            for pair in route.windows(2) {
                let turn = turning(graph, pair[0], pair[1]);
                assert!(!matches!(turn, Turning::Back), "{trip} turns round");
                let node = graph.edge(pair[0]).to;
                if crossovers.contains(&node) {
                    assert_eq!(turn, Turning::Ahead, "{trip} turns at a crossover");
                }
            }
            let through = (route.iter()).filter(|&&lane| crossovers.contains(&graph.edge(lane).to));
            assert_eq!(through.count(), crossed, "{trip}");
            routes.push((trip, route));
        }
    }
    // A car on each way gets there.
    for (trip, route) in routes {
        world.spawn(route).unwrap();
        let (mut arrived, until) = (false, world.time() + 240.0);
        while !arrived && world.time() < until {
            world.step();
            arrived = !world.arrivals().is_empty();
        }
        assert!(arrived, "{trip}");
        assert_eq!(world.vehicle_count(), 0, "{trip}");
    }
}

#[test]
fn a_street_splits_into_a_pair_of_one_way_roads_from_its_end() {
    // A two-way street ends at the origin, and goes on east from there as
    // two carriageways: eastbound on the south, westbound on the north.
    // Either can come first.
    let eastbound = [along(0.0, 0.0), along(120.0, 14.0)];
    let westbound = [along(120.0, -14.0), along(0.0, 0.0)];
    for pair in [[eastbound, westbound], [westbound, eastbound]] {
        let mut world = World::new(Graph::new());
        draw(
            &mut world,
            &[along(-200.0, 0.0), along(0.0, 0.0)],
            HELP,
            STREET,
        );
        for carriageway in pair {
            draw(&mut world, &carriageway, one_way(1), STREET);
        }
        // Both at the end of the street, not slid along it.
        let graph = world.graph();
        let split = node_at(graph, point(0.0, 0.0));
        assert_eq!(graph.segments_at(split).len(), 3, "{pair:?}");
        // The far ends may stick to guide lines within reach.
        let at = |x: f32, y: f32| nearest_node(graph, point(x, y));
        assert!(can_drive(graph, at(-200.0, 0.0), at(120.0, 14.0)));
        assert!(can_drive(graph, at(120.0, -14.0), at(-200.0, 0.0)));
        // The first carries the street on, and the second leaves it at the
        // angle it was drawn.
        let leaves = |carriageway: [Click; 2]| {
            let (x, y, _) = carriageway[usize::from(carriageway[0] == along(0.0, 0.0))];
            let far = at(x, y);
            let road = (graph.segments_at(split).into_iter())
                .find(|&road| [graph.segment(road).from, graph.segment(road).to].contains(&far))
                .expect("a carriageway");
            degrees_between(Vec2::X, graph.segment(road).direction_from(split))
        };
        assert!(leaves(pair[0]) < 0.5, "{pair:?}");
        assert!((leaves(pair[1]) - 6.7).abs() < 1.0, "{pair:?}");
    }
}

#[test]
fn a_slip_road_pin_near_where_a_street_ends_on_a_one_way_road_moves_off_the_junction() {
    // A two-way street comes down from the south to a one-way road running
    // east. The pin is beside the street, just short of the junction.
    let mut graph = Graph::new();
    let [west, end, east, south] =
        [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0), (0.0, 100.0)].map(|(x, y)| graph.add_node(x, y));
    straight(&mut graph, west, end, Lanes::one_way(1));
    straight(&mut graph, end, east, Lanes::one_way(1));
    let (into_end, _) = straight(&mut graph, south, end, Lanes::two_way(1));
    let street = graph.edge(into_end[0]).segment;
    let pin = slip_anchor(&graph, point(7.0, 8.0), one_way(1), 0);
    let Some(Anchor::Road { segment, along }) = pin else {
        panic!("{pin:?}");
    };
    assert_eq!(segment, street);
    assert!(
        (along - (100.0 - off_junction(&graph, street))).abs() < 0.01,
        "{along}"
    );
}

/// A click at `x`, `y` on the ground.
fn along(x: f32, y: f32) -> Click {
    (x, y, 0)
}

/// The node nearest `at`, within the reach of `HELP`.
fn nearest_node(graph: &Graph, at: Vec2) -> NodeId {
    let off = |node: &NodeId| graph.node(*node).pos.distance(at);
    let node = (graph.live_nodes()).min_by(|a, b| off(a).total_cmp(&off(b)));
    node.filter(|node| off(node) <= HELP.reach)
        .expect("a node is there")
}

#[test]
fn a_one_way_road_clicked_onto_one_that_comes_at_it_head_on_goes_on_across() {
    // Eastbound, 400 m along the x axis.
    let mut graph = Graph::new();
    let [west, east] = [-200.0, 200.0].map(|x| graph.add_node(x, 0.0));
    straight(&mut graph, west, east, Lanes::one_way(1));
    let mut world = World::new(graph);
    // Westbound, clicked onto it and on past, bending as it goes.
    let mut tool = RoadTool::default();
    for (x, y) in [(150.0, -60.0), (0.0, 0.0)] {
        tool.click(&mut world, point(x, y), one_way(1), STREET);
    }
    // It cannot turn onto the road it meets, so it goes on across.
    assert!(tool.is_drawing());
    let to = point(-150.0, 70.0);
    let next = planned(&tool, world.graph(), to, one_way(1));
    assert_eq!(next.problem, None, "{}", next.summary());
    assert!(tool.click(&mut world, to, one_way(1), STREET));
    let graph = world.graph();
    let node = node_at(graph, point(0.0, 0.0));
    assert!(junction::is_crossover(graph, node));
    // Through the X with no kink: the piece after leaves the way the one
    // before arrives.
    let before = road_between(graph, point(150.0, -60.0), point(0.0, 0.0));
    let after = (graph.segments_at(node).into_iter())
        .find(|&road| {
            graph.segment(road).from == node && graph.segment(road).direction_from(node).x < 0.0
        })
        .expect("westbound on past the X");
    let arrives = -graph.segment(before).direction_from(node);
    let leaves = graph.segment(after).direction_from(node);
    assert!(arrives.distance(leaves) < 1e-3, "{arrives} then {leaves}");
}

#[test]
fn a_one_way_road_goes_on_across_where_the_other_bends_and_when_drawn_from_its_end() {
    for (bends, flipped) in [(true, false), (false, true), (true, true)] {
        // Eastbound, drawn in two clicks: with a bend at the origin, or
        // straight through it.
        let mut world = World::new(Graph::new());
        let far = if bends { (200.0, -30.0) } else { (200.0, 0.0) };
        let eastbound = [along(-200.0, 0.0), along(0.0, 0.0), along(far.0, far.1)];
        draw(&mut world, &eastbound, one_way(1), STREET);
        // Westbound clicked onto it there, from its start or from its end.
        let options = Options {
            flipped,
            ..one_way(1)
        };
        let mut clicks = [(150.0, -60.0), (0.0, 0.0), (-150.0, 70.0)];
        if flipped {
            clicks.reverse();
        }
        let mut tool = RoadTool::default();
        for (x, y) in clicks {
            assert!(tool.is_drawing() || (x, y) == clicks[0], "stopped at the X");
            tool.click(&mut world, point(x, y), options, STREET);
        }
        let node = nearest_node(world.graph(), Vec2::ZERO);
        let case = format!("bends {bends}, flipped {flipped}");
        assert!(junction::is_crossover(world.graph(), node), "{case}");
    }
}

#[test]
fn a_road_drawn_from_the_end_of_a_road_of_the_other_kind_carries_it_on() {
    // A one-way road from the end of a two-way street, and a two-way road
    // from the end of a one-way road.
    for (first, then) in [(HELP, one_way(1)), (one_way(1), HELP)] {
        let mut world = World::new(Graph::new());
        draw(
            &mut world,
            &[along(-200.0, 0.0), along(0.0, 0.0)],
            first,
            STREET,
        );
        let mut tool = RoadTool::default();
        tool.click(&mut world, Vec2::ZERO, then, STREET);
        let next = planned(&tool, world.graph(), point(150.0, 40.0), then);
        assert_eq!(next.problem, None, "{}", next.summary());
        let leaves = next.curve.direction(0.0);
        assert!(leaves.distance(Vec2::X) < 1e-4, "{leaves}");
    }
}

#[test]
fn a_one_way_road_that_is_no_crossover_stops_where_it_is_clicked_on() {
    // Eastbound one-way, 400 m along the x axis, and a street down from
    // its middle, which makes a junction there.
    let eastbound = || {
        let mut graph = Graph::new();
        let [west, east] = [-200.0, 200.0].map(|x| graph.add_node(x, 0.0));
        straight(&mut graph, west, east, Lanes::one_way(1));
        graph
    };
    let mut junction = Graph::new();
    let [west, middle, east, south] = [(-200.0, 0.0), (0.0, 0.0), (200.0, 0.0), (0.0, 200.0)]
        .map(|(x, y)| junction.add_node(x, y));
    straight(&mut junction, west, middle, Lanes::one_way(1));
    straight(&mut junction, middle, east, Lanes::one_way(1));
    straight(&mut junction, middle, south, Lanes::two_way(1));
    let head_on_at =
        |degrees: f32| -crate::curve::unit_vector((180.0 - degrees).to_radians()) * 150.0;
    for (graph, from, case) in [
        // The same way as its traffic, at a shallow angle.
        (eastbound(), point(-150.0, -70.0), "the same way"),
        // Nearly head-on, but steeper than a crossover.
        (eastbound(), head_on_at(65.0), "65 degrees"),
        // Onto a junction.
        (junction.clone(), point(150.0, -60.0), "a junction"),
    ] {
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, from, one_way(1), STREET);
        let plan = planned(&tool, world.graph(), Vec2::ZERO, one_way(1));
        assert_eq!(plan.problem, None, "{case}: {}", plan.summary());
        assert!(
            tool.click(&mut world, Vec2::ZERO, one_way(1), STREET),
            "{case}"
        );
        assert!(!tool.is_drawing(), "{case}");
    }
}

#[test]
fn the_preview_says_how_to_cross_over_where_a_road_crosses_nearly_head_on_but_too_steeply() {
    let mut graph = Graph::new();
    let [west, east] = [-200.0, 200.0].map(|x| graph.add_node(x, 0.0));
    straight(&mut graph, west, east, Lanes::one_way(1));
    // A road through the origin, at `degrees` from head-on with eastbound.
    let across = |degrees: f32, options: Options, to_origin: bool| {
        let towards = -crate::curve::unit_vector(degrees.to_radians());
        let start = Anchor::Free(-towards * 100.0);
        let end = if to_origin {
            Vec2::ZERO
        } else {
            towards * 100.0
        };
        plan(&graph, start, None, end, options)
    };
    for to_origin in [false, true] {
        let steep = across(70.0, one_way(1), to_origin);
        let (at, degrees) = steep.near_crossover.expect("a note");
        assert!(
            at.length() < 0.5 && (degrees - 70.0).abs() < 0.5,
            "{at} {degrees}"
        );
        assert!(
            steep
                .summary()
                .ends_with(" · crosses at 70°: cross at less than 60° to make a crossover"),
            "{}",
            steep.summary()
        );
        // Shallow enough is a crossover; square across, a plain junction;
        // and a two-way road no crossover at all.
        for (degrees, options) in [(44.0, one_way(1)), (85.0, one_way(1)), (70.0, HELP)] {
            let plan = across(degrees, options, to_origin);
            assert_eq!(plan.near_crossover, None, "{degrees}° {to_origin}");
        }
    }
    // Nor across a road whose traffic goes the same way.
    let same_way = plan(
        &graph,
        Anchor::Free(point(-60.0, -80.0)),
        None,
        point(60.0, 80.0),
        one_way(1),
    );
    assert_eq!(same_way.near_crossover, None);
    // Nor at a steep exit to the left, which starts on the road and
    // crosses nothing.
    for degrees in [65.0_f32, 75.0] {
        let on_road = Anchor::Road {
            segment: graph.segments_at(west)[0],
            along: 200.0,
        };
        let exit = plan(
            &graph,
            on_road,
            None,
            -crate::curve::unit_vector(degrees.to_radians()) * 100.0,
            one_way(1),
        );
        assert_eq!(exit.near_crossover, None, "{degrees}°");
    }
}

#[test]
fn a_road_clicked_onto_one_it_can_turn_onto_stops_there() {
    // A road that meets another at a right angle, a one-way road that
    // meets a one-way road it could turn onto, and one that meets a
    // two-way street, which it could turn onto one way.
    for (lanes, street, from) in [
        (HELP, Lanes::two_way(1), (0.0, -100.0)),
        (one_way(1), Lanes::one_way(1), (0.0, -100.0)),
        (one_way(1), Lanes::two_way(1), (150.0, -60.0)),
    ] {
        let mut graph = Graph::new();
        let [west, east] = [-200.0, 200.0].map(|x| graph.add_node(x, 0.0));
        straight(&mut graph, west, east, street);
        let mut world = World::new(graph);
        let mut tool = RoadTool::default();
        tool.click(&mut world, point(from.0, from.1), lanes, STREET);
        assert!(tool.click(&mut world, Vec2::ZERO, lanes, STREET));
        assert!(!tool.is_drawing(), "{street:?} from {from:?}");
    }
}
