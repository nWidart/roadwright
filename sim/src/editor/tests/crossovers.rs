//! A diverging diamond drawn by hand with the ordinary road tool, the way a
//! player would: a motorway, a street over it on a bridge, its two
//! carriageways crossing over on each side, and the ramps.

use super::*;
use crate::junction;

const STREET: f32 = 50.0 / 3.6;
const MOTORWAY: f32 = 120.0 / 3.6;

/// Where to click: x and y, the level, and whether to hold Shift for a
/// straight piece to there.
type Click = (f32, f32, i8, bool);

/// Draws a road through `points` with the road tool, clicking at each in
/// turn, and stops. Panics with the tool's note if a piece cannot be built.
/// A click near a junction or a road end lands on it, as the player
/// aims at the one they see.
fn draw(world: &mut World, points: &[Click], options: Options, speed: f32) {
    let mut tool = RoadTool::default();
    let at = |graph: &Graph, &(x, y, ..): &Click| {
        let near = |node: &NodeId| graph.node(*node).pos.distance(point(x, y)) < 8.0;
        (graph.live_nodes().find(near)).map_or(point(x, y), |node| graph.node(node).pos)
    };
    tool.click(world, at(world.graph(), &points[0]), options, speed);
    for (before, spot) in points.iter().zip(&points[1..]) {
        let options = Options {
            level: spot.2,
            straight: spot.3,
            ..options
        };
        if !tool.is_drawing() {
            // The road joined another at the click before: start again
            // there, as the player has to.
            tool.click(world, at(world.graph(), before), options, speed);
        }
        let to = at(world.graph(), spot);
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

/// A click `share` of the way along the road between the junctions at `a`
/// and `b`.
fn on_road(graph: &Graph, a: (f32, f32), b: (f32, f32), share: f32) -> Click {
    let off = |road: SegmentId| {
        let road = graph.segment(road);
        let [from, to] = [road.from, road.to].map(|node| graph.node(node).pos);
        let (a, b) = (point(a.0, a.1), point(b.0, b.1));
        (from.distance(a) + to.distance(b)).min(from.distance(b) + to.distance(a))
    };
    let road = (graph.live_segments())
        .min_by(|&x, &y| off(x).total_cmp(&off(y)))
        .unwrap();
    assert!(off(road) < 10.0, "no road from {a:?} to {b:?}");
    let road = graph.segment(road);
    let at = road.centre.point_at(road.centre.length() * share);
    (at.x, at.y, 0, false)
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
        (-240.0, 12.0, 0, true),
        along(-114.0, 0.0),
        along(-63.0, -10.0),
        (-20.0, -10.0, 1, false),
        (20.0, -10.0, 1, false),
        along(63.0, -10.0),
        along(114.0, 0.0),
        along(240.0, 12.0),
        along(300.0, 0.0),
    ];
    draw(&mut world, &eastbound, one_way(1), STREET);
    // Westbound, the same turned round.
    let turned = |(x, y, level, straight): Click| (-x, -y, level, straight);
    draw(&mut world, &eastbound.map(turned), one_way(1), STREET);

    // The ramps on the west, then the same turned round on the east. Left
    // turns join and leave the street between the crossovers, from its
    // left; each ramp also has a branch for the right turn, which joins or
    // leaves the street outside them.
    let ramp = one_way(1);
    for side in [1.0, -1.0] {
        let at = |x: f32, y: f32| (side * x, side * y);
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
        let onto = on_road(world.graph(), at(-114.0, 0.0), at(-240.0, -12.0), 0.5);
        draw(&mut world, &[click(-55.0, -80.0), onto], ramp, STREET);
        // Onto the southbound motorway: off westbound to its left, turning
        // off with Shift held, and a branch from eastbound.
        let mut on = [(-63.0, 10.0), (-55.0, 80.0), (-40.0, 150.0), (-14.0, 350.0)]
            .map(|(x, y)| click(x, y));
        on[1].3 = true;
        draw(&mut world, &on, ramp, STREET);
        let from = on_road(world.graph(), at(-240.0, 12.0), at(-114.0, 0.0), 0.5);
        draw(&mut world, &[from, click(-55.0, 80.0)], ramp, STREET);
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
        // The carriageways cross at a shallow angle. The second to come
        // stops where it joins the first, and starts again with no bend to
        // carry on, so its pieces come out straighter than the first's.
        let from: Vec<Vec2> = (graph.in_edges(node).iter())
            .map(|&lane| graph.segment(graph.edge(lane).segment).direction_from(node))
            .collect();
        let degrees = 180.0 - degrees_between(from[0], from[1]);
        assert!((30.0..50.0).contains(&degrees), "{degrees}");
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
        let at = |x: f32, y: f32| node_at(graph, point(x, y));
        assert!(can_drive(graph, at(-200.0, 0.0), at(120.0, 14.0)));
        assert!(can_drive(graph, at(120.0, -14.0), at(-200.0, 0.0)));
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
    (x, y, 0, false)
}
