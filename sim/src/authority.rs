//! What the road authority puts up where roads are built: priority roads
//! (sign B9) and yield signs (B1), so that the main roads of a town keep
//! their right of way. Where it puts nothing, priority to the right decides
//! (art. 12.3.1).
//!
//! At each junction it looks at the fastest roads there, and at the main
//! roads: those of the fastest that carry straight on through it into
//! another of the fastest.
//!
//! - Where a main road crosses two or more slower roads, it becomes a
//!   priority road, from end to end (see `road_through`). Every road
//!   without the mark then gives way to it there.
//! - Where only one slower road meets it, as at a T onto a faster road,
//!   the slower road gets a yield sign.
//! - Where no main road passes, because the fastest road ends or turns
//!   there, every slower road gets a yield sign.
//! - Where a priority road meets a faster road, or ends at a road as fast
//!   that carries on, it gets a yield sign there: the priority road ends
//!   (art. 8.6 of the Ministerial Decree of 11 October 1976).
//! - Where two main roads cross and one is a priority road, the other
//!   becomes one too, so that equal roads still give way to the right.
//!
//! - Where two one-way roads cross over, as in a diverging diamond (see
//!   `junction::is_crossover`), it puts up lights, which give each road a
//!   phase of its own.
//!
//! It never takes a sign or a mark down, never puts one where there is one,
//! never marks a road the player took the mark off, and never puts lights
//! back where the player took them down, as long as the same roads meet
//! there. It leaves alone the
//! junctions with lights and roundabouts, whose entries the roundabout
//! tool signs. At a fork it signs only slip roads that join an existing
//! lane. The sign applies only while the lanes still merge. What it
//! puts up is kept as `Post`s, so that undo can take it down again.

use crate::controls::{Controls, Posted, Sign, lit_by_default};
use crate::graph::{Graph, NodeId, SegmentId};
use crate::junction;
use crate::roundabout;

/// One thing the road authority put up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Post {
    /// The road became a priority road.
    Priority(SegmentId),
    /// A yield sign on a road where it comes into a node.
    Sign(NodeId, SegmentId, Posted),
    /// Lights at a crossover.
    Lights(NodeId),
}

impl Post {
    /// Puts this up again, or takes it down. Lights put up start their
    /// first phase at `time`, as the player's do, but at a crossover paired
    /// with another that has lights they start with those, so that the two
    /// give a green wave (see `controls::plan`).
    pub(crate) fn apply(self, graph: &Graph, controls: &mut Controls, up: bool, time: f32) {
        match self {
            Post::Priority(road) => controls.set_priority(road, up.then_some(true)),
            Post::Sign(node, road, post) => controls.set_post(node, road, up.then_some(post)),
            // Never back up where the player took them down since.
            Post::Lights(node) => {
                if !(up && controls.lights_taken_down(graph, node)) {
                    let paired = (graph.in_edges(node).iter())
                        .map(|&lane| graph.edge(lane).segment)
                        .filter_map(|road| junction::over_another_crossover(graph, node, road))
                        .find(|&other| controls.has_lights(graph, other));
                    let since = paired.and_then(|other| controls.lights_since(other));
                    controls.post_lights(node, up, since.unwrap_or(time));
                }
            }
        }
    }
}

/// Puts up what the junctions at `nodes` need, and at any junction along a
/// road that becomes a priority road, with lights that start at `time`.
/// Returns what it put up.
pub(crate) fn sign(
    graph: &Graph,
    controls: &mut Controls,
    nodes: impl IntoIterator<Item = NodeId>,
    time: f32,
) -> Vec<Post> {
    let mut posts = Vec::new();
    let mut queue: Vec<NodeId> = nodes.into_iter().collect();
    queue.sort_by_key(|node| std::cmp::Reverse(node.0));
    queue.dedup();
    // A node comes again only when a road there was marked, and a road is
    // marked only once, so this ends.
    while let Some(node) = queue.pop() {
        let marked = sign_junction(graph, controls, node, &mut posts, time, false);
        for road in marked {
            let segment = graph.segment(road);
            queue.extend([segment.from, segment.to]);
        }
    }
    posts
}

/// The road that `segment` is part of, from end to end: it and the roads
/// that it carries straight on into through each node, at the same speed
/// limit, until a road stops, turns into another, or meets a roundabout.
/// `goes_on` can stop it sooner, at the first road it refuses.
pub fn road_through(
    graph: &Graph,
    segment: SegmentId,
    goes_on: impl Fn(SegmentId) -> bool,
) -> Vec<SegmentId> {
    let speed = graph.segment(segment).speed_limit;
    let mut road = vec![segment];
    for start in [graph.segment(segment).from, graph.segment(segment).to] {
        let (mut node, mut from) = (start, segment);
        while let Some(next) = graph.carries_on(node, from) {
            let fits = graph.segment(next).speed_limit == speed
                && !road.contains(&next)
                && goes_on(next)
                && !roundabout::is_ring(graph, next);
            if !fits {
                break;
            }
            road.push(next);
            let next_road = graph.segment(next);
            node = if next_road.from == node {
                next_road.to
            } else {
                next_road.from
            };
            from = next;
        }
    }
    road
}

/// Older saves gave way at slip roads without a sign. Leave the other
/// junctions and the player's signs alone.
pub(crate) fn sign_old_merges(graph: &Graph, controls: &mut Controls, time: f32) {
    let mut posts = Vec::new();
    for node in graph.live_nodes() {
        sign_junction(graph, controls, node, &mut posts, time, true);
    }
}

/// Older saves had no lights of their own at crossovers built by hand.
/// Light them, starting at `time`; the player could not have taken them
/// down yet.
pub(crate) fn light_old_crossovers(graph: &Graph, controls: &mut Controls, time: f32) {
    for node in graph.live_nodes() {
        light_crossover(graph, controls, node, time);
    }
}

/// Puts up lights at `node` if it has none, has them by default and the
/// player did not take them down, starting their first phase at `time`.
/// Returns the post, for undo.
pub(crate) fn light_crossover(
    graph: &Graph,
    controls: &mut Controls,
    node: NodeId,
    time: f32,
) -> Option<Post> {
    let lit = lit_by_default(graph, node)
        && !controls.has_lights(graph, node)
        && !controls.lights_taken_down(graph, node);
    lit.then(|| {
        let post = Post::Lights(node);
        post.apply(graph, controls, true, time);
        post
    })
}

/// Puts up what the junction at `node` needs, as the module says, with
/// lights that start at `time`, or `only_merges` signs. Returns the roads
/// it marked as priority roads.
fn sign_junction(
    graph: &Graph,
    controls: &mut Controls,
    node: NodeId,
    posts: &mut Vec<Post>,
    time: f32,
    only_merges: bool,
) -> Vec<SegmentId> {
    if !graph.node_is_live(node) || !graph.is_junction(node) || controls.has_lights(graph, node) {
        return Vec::new();
    }
    if !only_merges && let Some(post) = light_crossover(graph, controls, node, time) {
        posts.push(post);
        return Vec::new();
    }
    let roads = graph.segments_at(node);
    if roads.iter().any(|&road| roundabout::is_ring(graph, road)) {
        return Vec::new();
    }

    // A straight slip road can meet the road at a wider angle than a fork.
    // Sign it by the lane it joins, whatever the speeds of the two roads.
    let mut merge = false;
    if !graph.motorway_at(node) {
        for &road in &roads {
            if junction::merges_into_lane(graph, node, road) {
                merge = true;
                if controls.unposted(node, road) {
                    let post = Post::Sign(node, road, Posted::Merge);
                    post.apply(graph, controls, true, time);
                    posts.push(post);
                }
            }
        }
    }
    if only_merges || junction::is_fork(graph, node) || (merge && roads.len() == 3) {
        return Vec::new();
    }
    let speed = |road: SegmentId| graph.segment(road).speed_limit;
    let top = roads.iter().map(|&road| speed(road)).fold(0.0, f32::max);
    let main: Vec<SegmentId> = (roads.iter().copied())
        .filter(|&road| {
            speed(road) == top
                && graph
                    .carries_on(node, road)
                    .is_some_and(|on| speed(on) == top)
        })
        .collect();
    let slower: Vec<SegmentId> = (roads.iter().copied())
        .filter(|&road| speed(road) < top)
        .collect();

    let mut give_way = Vec::new();
    if main.is_empty() || slower.len() == 1 {
        give_way.extend(&slower);
    }
    let mark_main = slower.len() >= 2 || main.iter().any(|&road| controls.leads(graph, node, road));
    for &road in &roads {
        let ends_here = !main.contains(&road) && !main.is_empty();
        if controls.leads(graph, node, road) && (speed(road) < top || ends_here) {
            give_way.push(road);
        }
    }

    for road in give_way {
        if graph.comes_into(road, node)
            && controls.unposted(node, road)
            && controls.sign_kept(graph, node, road).is_none()
        {
            let post = Post::Sign(node, road, Posted::Fixed(Sign::Yield));
            post.apply(graph, controls, true, time);
            posts.push(post);
        }
    }
    let mut marked = Vec::new();
    for road in main.into_iter().filter(|_| mark_main) {
        if controls.priority_mark(road).is_some() {
            continue;
        }
        let unmarked = |road: SegmentId| controls.priority_mark(road).is_none();
        for piece in road_through(graph, road, unmarked) {
            controls.set_priority(piece, Some(true));
            posts.push(Post::Priority(piece));
            marked.push(piece);
        }
    }
    marked
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::curve::Bezier;
    use crate::editor;
    use crate::graph::Lanes;
    use crate::testing::{slip_road, slip_road_with_no_lane, straight_slip_road_with_no_lane};
    use crate::world::World;

    const STREET: f32 = 30.0 / 3.6;
    const AVENUE: f32 = 50.0 / 3.6;
    const BOULEVARD: f32 = 70.0 / 3.6;

    /// Builds a straight two-way road from `from` to `to` with a speed
    /// limit of `speed`, as the road tool does, joining the roads it meets.
    fn road(world: &mut World, from: (f32, f32), to: (f32, f32), speed: f32) {
        road_with(world, from, to, speed, Lanes::two_way(1));
    }

    /// As `road`, with `lanes`.
    fn road_with(world: &mut World, from: (f32, f32), to: (f32, f32), speed: f32, lanes: Lanes) {
        let piece = [Bezier::straight(from.into(), to.into())];
        world.edit(|graph| (editor::build_layout(graph, &piece, speed, lanes), ()));
    }

    /// The live road with an end at `node` whose far end is nearest `toward`.
    fn road_toward(world: &World, node: NodeId, toward: (f32, f32)) -> SegmentId {
        let graph = world.graph();
        let far = |road: SegmentId| {
            let segment = graph.segment(road);
            let other = if segment.from == node {
                segment.to
            } else {
                segment.from
            };
            graph.node(other).pos.distance(toward.into())
        };
        let roads = graph.segments_at(node);
        *roads
            .iter()
            .min_by(|a, b| far(**a).total_cmp(&far(**b)))
            .unwrap()
    }

    /// The node nearest `point`.
    fn node_at(world: &World, point: (f32, f32)) -> NodeId {
        let graph = world.graph();
        let off = |node: NodeId| graph.node(node).pos.distance(Vec2::from(point));
        graph
            .live_nodes()
            .min_by(|a, b| off(*a).total_cmp(&off(*b)))
            .unwrap()
    }

    fn priority_roads(world: &World) -> usize {
        let graph = world.graph();
        let controls = world.controls();
        (graph.live_segments())
            .filter(|&road| controls.is_priority(graph, road))
            .count()
    }

    /// An avenue from west to east along the x axis, crossed at x = 0 and
    /// x = 300 by streets from north to south.
    fn avenue_across_streets() -> World {
        let mut world = World::new(Graph::new());
        road(&mut world, (-300.0, 0.0), (600.0, 0.0), AVENUE);
        road(&mut world, (0.0, -200.0), (0.0, 200.0), STREET);
        road(&mut world, (300.0, -200.0), (300.0, 200.0), STREET);
        world
    }

    #[test]
    fn a_road_that_crosses_slower_roads_becomes_a_priority_road_from_end_to_end() {
        let world = avenue_across_streets();
        let (graph, controls) = (world.graph(), world.controls());
        let crossing = node_at(&world, (0.0, 0.0));
        assert_eq!(graph.segments_at(crossing).len(), 4);
        for road in graph.live_segments() {
            let avenue = graph.segment(road).speed_limit == AVENUE;
            assert_eq!(controls.is_priority(graph, road), avenue, "{road:?}");
        }
        // The streets give way to it as if they had yield signs, which
        // nobody had to put up.
        assert_eq!(controls.signs(graph).count(), 0);
        let street = road_toward(&world, crossing, (0.0, 200.0));
        assert!(controls.gives_way_to_a_priority_road(graph, crossing, street));
    }

    /// A point `metres` from the origin along a line at `degrees` from
    /// due east, turning north.
    fn heading(degrees: f32, metres: f32) -> (f32, f32) {
        let at = crate::curve::unit_vector(-degrees.to_radians()) * metres;
        (at.x, at.y)
    }

    #[test]
    fn a_crossover_gets_lights_that_go_with_the_road_that_made_it() {
        // One one-way carriageway runs north-east through the origin.
        // Another comes up to it from the south-east, then goes on to the
        // north-west: the second half makes the crossover, at 40 degrees.
        let mut world = World::new(Graph::new());
        let one_way = Lanes::one_way(1);
        road_with(
            &mut world,
            heading(200.0, 150.0),
            heading(20.0, 150.0),
            STREET,
            one_way,
        );
        road_with(
            &mut world,
            heading(-20.0, 150.0),
            (0.0, 0.0),
            STREET,
            one_way,
        );
        let node = node_at(&world, (0.0, 0.0));
        let unlit = Controls::default().kept(node);
        assert_eq!(world.controls().kept(node), unlit);
        road_with(
            &mut world,
            (0.0, 0.0),
            heading(160.0, 150.0),
            STREET,
            one_way,
        );
        assert_eq!(node_at(&world, (0.0, 0.0)), node);
        let graph = world.graph();
        assert!(junction::is_crossover(graph, node));
        assert!(world.controls().has_lights(graph, node));
        assert_eq!(world.controls().phases(graph, node).len(), 2);
        assert_eq!(world.controls().signs(graph).count(), 0);

        // Undo leaves the junction as it was before, and redo puts the
        // lights back.
        assert!(world.undo());
        assert!(world.graph().node_is_live(node));
        assert_eq!(world.controls().kept(node), unlit);
        assert!(world.redo());
        assert!(world.controls().has_lights(world.graph(), node));
    }

    #[test]
    fn lights_the_player_took_down_at_a_crossover_stay_down() {
        let mut world = World::new(Graph::new());
        let one_way = Lanes::one_way(1);
        road_with(
            &mut world,
            heading(200.0, 150.0),
            heading(20.0, 150.0),
            STREET,
            one_way,
        );
        road_with(
            &mut world,
            heading(-20.0, 150.0),
            heading(160.0, 150.0),
            STREET,
            one_way,
        );
        let node = node_at(&world, (0.0, 0.0));
        assert!(world.controls().has_lights(world.graph(), node));
        world.set_lights(node, false, 0.0);
        world.sign_every_junction();
        assert!(!world.controls().has_lights(world.graph(), node));
        // Nor does undoing the road and building it again bring them back.
        assert!(world.undo());
        assert!(world.redo());
        assert!(!world.controls().has_lights(world.graph(), node));
    }

    #[test]
    fn lights_taken_down_stay_down_when_a_road_there_is_cut_in_two() {
        let mut world = World::new(Graph::new());
        let one_way = Lanes::one_way(1);
        road_with(
            &mut world,
            heading(200.0, 150.0),
            heading(20.0, 150.0),
            STREET,
            one_way,
        );
        road_with(
            &mut world,
            heading(-20.0, 150.0),
            heading(160.0, 150.0),
            STREET,
            one_way,
        );
        let node = node_at(&world, (0.0, 0.0));
        let arm = road_toward(&world, node, heading(20.0, 150.0));
        world.set_lights(node, false, 0.0);
        // A street that joins one arm halfway cuts it in two.
        let (side, joint) = (
            Vec2::from(heading(110.0, 60.0)),
            Vec2::from(heading(20.0, 75.0)),
        );
        road(&mut world, (joint + side).into(), joint.into(), STREET);
        assert!(!world.graph().segment_is_live(arm));
        assert!(junction::is_crossover(world.graph(), node));
        assert!(!world.controls().has_lights(world.graph(), node));
        world.sign_every_junction();
        assert!(!world.controls().has_lights(world.graph(), node));
    }

    #[test]
    fn a_crossover_built_again_where_the_player_took_its_lights_down_gets_lights() {
        let mut world = World::new(Graph::new());
        let one_way = Lanes::one_way(1);
        road_with(
            &mut world,
            heading(200.0, 150.0),
            heading(20.0, 150.0),
            STREET,
            one_way,
        );
        road_with(
            &mut world,
            heading(-20.0, 150.0),
            heading(160.0, 150.0),
            STREET,
            one_way,
        );
        let node = node_at(&world, (0.0, 0.0));
        world.set_lights(node, false, 0.0);
        // Bulldoze half of the second carriageway, then draw it again.
        let half = road_toward(&world, node, heading(-20.0, 150.0));
        world.edit(|graph| (editor::demolish(graph, half), ()));
        assert!(!junction::is_crossover(world.graph(), node));
        road_with(
            &mut world,
            heading(-20.0, 150.0),
            (0.0, 0.0),
            STREET,
            one_way,
        );
        assert_eq!(node_at(&world, (0.0, 0.0)), node);
        assert!(junction::is_crossover(world.graph(), node));
        assert!(world.controls().has_lights(world.graph(), node));
        // Undo takes both back: the lights stay down as the player left them.
        assert!(world.undo() && world.undo());
        assert!(junction::is_crossover(world.graph(), node));
        assert!(!world.controls().has_lights(world.graph(), node));
        world.sign_every_junction();
        assert!(!world.controls().has_lights(world.graph(), node));
        assert!(!world.junction_is_default(node));
    }

    #[test]
    fn lights_put_up_at_a_crossover_start_afresh_as_the_players_do() {
        let lit_at = |seconds: f32| {
            let (graph, node, _) = crate::testing::crossover(40.0, Lanes::one_way(1));
            let mut world = World::new(graph);
            while world.time() < seconds {
                world.step();
            }
            world.sign_every_junction();
            let now = world
                .controls()
                .lights_now(world.graph(), node, world.time());
            let now = now.expect("lights");
            (now.phase, now.stage, now.left)
        };
        assert_eq!(lit_at(37.0), lit_at(0.0));
    }

    #[test]
    fn resetting_a_crossover_puts_its_lights_back() {
        let (graph, node, _) = crate::testing::crossover(40.0, Lanes::one_way(1));
        let mut world = World::new(graph);
        world.sign_every_junction();
        world.set_lights(node, false, 0.0);
        assert!(!world.junction_is_default(node));
        world.reset_junction(node);
        assert!(world.controls().has_lights(world.graph(), node));
        assert!(world.junction_is_default(node));
        // Lights timed by the player are theirs.
        let key = world.controls().phases(world.graph(), node)[0].key;
        world.controls_mut().set_green(node, key, 40.0);
        assert!(!world.junction_is_default(node));
        // And the lights stay up through road work, as before.
        world.sign_every_junction();
        assert!(world.controls().has_lights(world.graph(), node));
    }

    #[test]
    fn lights_put_up_and_taken_down_at_an_ordinary_junction_leave_it_as_by_default() {
        let c = crate::testing::crossroads([STREET; 4]);
        let node = c.graph.edge(c.into[0]).to;
        let mut world = World::new(c.graph);
        world.sign_every_junction();
        assert!(world.junction_is_default(node));
        world.set_lights(node, true, 0.0);
        assert!(!world.junction_is_default(node));
        world.set_lights(node, false, 0.0);
        assert!(world.junction_is_default(node));
    }

    #[test]
    fn a_t_onto_a_faster_road_puts_a_yield_sign_on_the_stem() {
        let mut world = World::new(Graph::new());
        road(&mut world, (-300.0, 0.0), (300.0, 0.0), AVENUE);
        road(&mut world, (0.0, 200.0), (0.0, 0.0), STREET);
        let (graph, controls) = (world.graph(), world.controls());
        let t = node_at(&world, (0.0, 0.0));
        let stem = road_toward(&world, t, (0.0, 200.0));
        assert_eq!(controls.sign(graph, t, stem), Some(Sign::Yield));
        // The avenue does not cross the street, so it is no priority road.
        assert_eq!(priority_roads(&world), 0);
        assert_eq!(controls.signs(graph).count(), 1);
    }

    #[test]
    fn a_slip_road_that_joins_a_town_road_gets_a_yield_sign() {
        for lanes in [Lanes::one_way(1), Lanes::two_way(2)] {
            for speeds in [[AVENUE; 2], [STREET, AVENUE], [90.0 / 3.6, AVENUE]] {
                for (graph, node) in [
                    slip_road_with_no_lane(lanes, false, speeds),
                    straight_slip_road_with_no_lane(lanes, speeds),
                ] {
                    let mut world = World::new(graph);
                    let slip = road_toward(&world, node, (-120., 50.));
                    world.sign_every_junction();
                    assert_eq!(
                        world.controls().signs(world.graph()).collect::<Vec<_>>(),
                        [(node, slip, Sign::Yield)],
                        "{lanes:?}, {speeds:?}"
                    );
                    assert_eq!(priority_roads(&world), 0);
                    let signed = world.junction_setup(node);
                    for sign in [Some(Sign::Stop), None] {
                        world.controls_mut().set_sign(node, slip, sign);
                        world.sign_every_junction();
                        assert_eq!(world.controls().sign(world.graph(), node, slip), sign);
                    }
                    world.set_junction_setup(node, &signed);
                    assert_eq!(
                        world.controls().sign(world.graph(), node, slip),
                        Some(Sign::Yield)
                    );
                    world.reset_junction(node);
                    world.sign_every_junction();
                    assert!(world.junction_is_default(node));
                }
            }
        }
    }

    #[test]
    fn a_split_or_a_slip_road_with_its_own_lane_needs_no_sign() {
        for lanes in [Lanes::one_way(2), Lanes::two_way(2)] {
            for (graph, _) in [
                slip_road(lanes, true),
                slip_road(lanes, false),
                slip_road_with_no_lane(lanes, true, [AVENUE, STREET]),
            ] {
                let mut world = World::new(graph);
                world.sign_every_junction();
                assert_eq!(world.controls().signs(world.graph()).count(), 0);
            }
        }
    }

    #[test]
    fn a_merge_sign_only_applies_while_the_lanes_merge() {
        let (graph, node) = slip_road_with_no_lane(Lanes::one_way(1), false, [AVENUE; 2]);
        let mut world = World::new(graph);
        world.sign_every_junction();
        let after = road_toward(&world, node, (300., 0.));
        let signs = |world: &World| world.controls().signs(world.graph()).count();
        assert_eq!(signs(&world), 1);
        // Give the slip road its own lane, then take it away again.
        let stretch = crate::upgrade::Stretch {
            segment: after,
            from: 0.,
            to: 60.,
            lanes: Lanes::one_way(1).with_lane_by_kerb(true),
        };
        world.edit(|graph| crate::upgrade::widen(graph, &[stretch]));
        assert_eq!(signs(&world), 0);
        assert!(world.undo());
        assert_eq!(signs(&world), 1);
        assert!(world.redo());
        assert_eq!(signs(&world), 0);
    }

    #[test]
    fn a_road_that_joins_a_motorway_gets_a_yield_sign() {
        // A junction from an older town. The road tool no longer builds it.
        let mut graph = Graph::new();
        let [west, t, east] = [-300., 0., 300.].map(|x| graph.add_node(x, 0.));
        let south = graph.add_node(0., 200.);
        for (a, b) in [(west, t), (t, east)] {
            let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
            graph.add_segment_with(a, b, curve, 120. / 3.6, Lanes::one_way(2));
        }
        graph.add_road(south, t, 90. / 3.6);
        let mut world = World::new(graph);
        world.sign_every_junction();
        let (graph, controls) = (world.graph(), world.controls());
        let country = road_toward(&world, t, (0.0, 200.0));
        assert_eq!(controls.sign(graph, t, country), Some(Sign::Yield));
        assert_eq!(priority_roads(&world), 0);
    }

    #[test]
    fn equal_roads_get_no_sign_and_no_mark() {
        let mut world = World::new(Graph::new());
        road(&mut world, (-300.0, 0.0), (300.0, 0.0), STREET);
        road(&mut world, (0.0, -200.0), (0.0, 200.0), STREET);
        road(&mut world, (200.0, 200.0), (200.0, 0.0), STREET);
        assert_eq!(world.controls().signs(world.graph()).count(), 0);
        assert_eq!(priority_roads(&world), 0);
    }

    #[test]
    fn a_priority_road_gives_way_where_it_meets_a_faster_road_or_ends_at_one_as_fast() {
        let mut world = avenue_across_streets();
        // A boulevard across its east end, and an avenue it ends at from
        // the west.
        road(&mut world, (600.0, -200.0), (600.0, 200.0), BOULEVARD);
        road(&mut world, (-300.0, -200.0), (-300.0, 200.0), AVENUE);
        let graph = world.graph();
        let controls = world.controls();
        for (end, far) in [((600.0, 0.0), (300.0, 0.0)), ((-300.0, 0.0), (0.0, 0.0))] {
            let node = node_at(&world, end);
            let avenue = road_toward(&world, node, far);
            assert!(controls.is_priority(graph, avenue));
            assert_eq!(
                controls.sign(graph, node, avenue),
                Some(Sign::Yield),
                "{end:?}"
            );
        }
        // The road it ends at does not become a priority road.
        let west = node_at(&world, (-300.0, 0.0));
        let through = road_toward(&world, west, (-300.0, 200.0));
        assert!(!controls.is_priority(graph, through));
    }

    #[test]
    fn where_two_equal_main_roads_cross_both_are_priority_roads() {
        let mut world = avenue_across_streets();
        // A second avenue that crosses the first and a street.
        road(&mut world, (-150.0, -200.0), (-150.0, 200.0), AVENUE);
        road(&mut world, (-300.0, 100.0), (-100.0, 100.0), STREET);
        let crossing = node_at(&world, (-150.0, 0.0));
        let (graph, controls) = (world.graph(), world.controls());
        for road in graph.segments_at(crossing) {
            assert!(controls.is_priority(graph, road), "{road:?}");
            assert!(controls.sign(graph, crossing, road).is_none());
        }
    }

    #[test]
    fn the_road_tool_never_marks_a_road_the_player_took_the_mark_off() {
        let mut world = avenue_across_streets();
        let crossing = node_at(&world, (0.0, 0.0));
        let east = road_toward(&world, crossing, (300.0, 0.0));
        let avenue = road_through(world.graph(), east, |_| true);
        assert_eq!(avenue.len(), 3);
        for &piece in &avenue {
            world.controls_mut().set_priority(piece, Some(false));
        }
        road(&mut world, (150.0, -200.0), (150.0, 200.0), STREET);
        assert_eq!(priority_roads(&world), 0);
    }

    #[test]
    fn a_priority_road_cut_in_two_keeps_its_mark() {
        let mut world = World::new(Graph::new());
        road(&mut world, (-300.0, 0.0), (600.0, 0.0), AVENUE);
        road(&mut world, (0.0, -200.0), (0.0, 200.0), STREET);
        // A street that ends on the avenue cuts it in two: neither piece is
        // where a road crosses it, but both keep the mark.
        let east = road_toward(&world, node_at(&world, (0.0, 0.0)), (600.0, 0.0));
        world.controls_mut().set_priority(east, Some(true));
        let marked = priority_roads(&world);
        road(&mut world, (300.0, 200.0), (300.0, 0.0), STREET);
        let cut = node_at(&world, (300.0, 0.0));
        let graph = world.graph();
        for far in [(0.0, 0.0), (600.0, 0.0)] {
            let piece = road_toward(&world, cut, far);
            assert!(world.controls().is_priority(graph, piece), "{far:?}");
        }
        assert_eq!(priority_roads(&world), marked + 1);
    }

    #[test]
    fn undo_takes_down_what_the_road_authority_put_up_and_redo_puts_it_back() {
        let mut world = World::new(Graph::new());
        road(&mut world, (-300.0, 0.0), (300.0, 0.0), AVENUE);
        road(&mut world, (0.0, 200.0), (0.0, 0.0), STREET);
        road(&mut world, (0.0, -200.0), (0.0, 0.0), STREET);
        let state = |world: &World| {
            let (graph, controls) = (world.graph(), world.controls());
            let signs = controls.signs(graph).count();
            let marks = (graph.live_segments())
                .filter(|&road| controls.priority_mark(road).is_some())
                .count();
            (signs, marks)
        };
        // The street on the far side turned the T into a crossroads: the
        // avenue became a priority road.
        let (before, after) = ((1, 0), state(&world));
        assert_eq!(after.1, 2);
        assert!(world.undo());
        assert_eq!(state(&world), before);
        assert!(world.redo());
        assert_eq!(state(&world), after);
    }
}
