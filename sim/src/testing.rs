//! Road layouts shared by the tests.

use glam::Vec2;

use std::f32::consts::PI;

use crate::catalogue::Area;
use crate::curve::{Bezier, unit_vector};
use crate::graph::{EdgeId, Graph, Lanes, NodeId};
use crate::junction::Movement;

/// The loose ends of a layout's arms: where traffic comes in, and where it
/// leaves.
pub fn arm_ends(graph: &Graph) -> (Vec<NodeId>, Vec<NodeId>) {
    let ends: Vec<_> = graph
        .live_nodes()
        .filter(|&n| graph.segments_at(n).len() == 1)
        .collect();
    let entering = ends.iter().filter(|&&n| !graph.out_edges(n).is_empty());
    let leaving = ends.iter().filter(|&&n| !graph.in_edges(n).is_empty());
    (entering.copied().collect(), leaving.copied().collect())
}

/// Whether a lane is on a motorway, to tell the ramps of an interchange
/// from its street.
pub fn on_motorway(graph: &Graph) -> impl Fn(&EdgeId) -> bool + Copy + '_ {
    |&lane| graph.area_of(lane) == Area::Motorway
}

/// A straight road from `a` to `b` with `lanes` and a 14 m/s limit, and its
/// lanes each way, from the kerb out.
pub fn straight(
    graph: &mut Graph,
    a: NodeId,
    b: NodeId,
    lanes: Lanes,
) -> (Vec<EdgeId>, Vec<EdgeId>) {
    let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
    let segment = graph.add_segment_with(a, b, curve, 14.0, lanes);
    let segment = graph.segment(segment);
    (segment.forward.clone(), segment.backward.clone())
}

/// The lanes that a turn from the end of `entry` leads to.
pub fn exits(graph: &Graph, entry: EdgeId) -> Vec<EdgeId> {
    graph.turns(entry).iter().map(|turn| turn.exit).collect()
}

/// Joins lane `entry` to lane `exit` at the junction between them by hand,
/// as the player does in the junction panel, and keeps the other links.
pub fn also_join(graph: &mut Graph, entry: EdgeId, exit: EdgeId) {
    let node = graph.edge(entry).to;
    let mut links = crate::lanes::links(graph, node);
    links.push((entry, exit));
    graph.set_connections(node, Some(links));
}

/// A road with `lanes` 600 m east along the x axis, and a one-way slip
/// road with one lane that leaves it at the origin for the south-east if
/// `leaving`, else joins it there from the south-west. The road has a lane
/// more by its kerb for 60 m before the slip road leaves, or after it
/// joins. Returns the node at the origin too.
pub fn slip_road(lanes: Lanes, leaving: bool) -> (Graph, NodeId) {
    let mut graph = Graph::new();
    let side = if leaving { 1.0 } else { -1.0 };
    let [west, fork, east, lane_end, far] = [
        (-300.0, 0.0),
        (0.0, 0.0),
        (300.0, 0.0),
        (-60.0 * side, 0.0),
        (120.0 * side, 50.0),
    ]
    .map(|(x, y)| graph.add_node(x, y));
    let wider = lanes.with_lane_by_kerb(true);
    let away = Bezier::arc_to(Vec2::ZERO, Vec2::X * side, Vec2::new(120.0 * side, 50.0));
    if leaving {
        straight(&mut graph, west, lane_end, lanes);
        straight(&mut graph, lane_end, fork, wider);
        straight(&mut graph, fork, east, lanes);
        graph.add_segment_with(fork, far, away, 14.0, Lanes::one_way(1));
    } else {
        straight(&mut graph, west, fork, lanes);
        straight(&mut graph, fork, lane_end, wider);
        straight(&mut graph, lane_end, east, lanes);
        graph.add_segment_with(far, fork, away.reversed(), 14.0, Lanes::one_way(1));
    }
    (graph, fork)
}

/// As `slip_road`, but with no lane more by the kerb: the slip road leaves
/// straight from the kerb lane of the road, or joins straight into it.
/// `speeds` are the limits of the road and of the slip road, m/s.
pub fn slip_road_with_no_lane(lanes: Lanes, leaving: bool, speeds: [f32; 2]) -> (Graph, NodeId) {
    let side = if leaving { 1.0 } else { -1.0 };
    let away = Bezier::arc_to(Vec2::ZERO, Vec2::X * side, Vec2::new(120.0 * side, 50.0));
    let slip = if leaving { away } else { away.reversed() };
    road_with_slip_road(lanes, slip, speeds)
}

/// As `slip_road_with_no_lane`, for a slip road on that is straight, as one
/// drawn with Shift held: it joins the road at 45 degrees to it.
pub fn straight_slip_road_with_no_lane(lanes: Lanes, speeds: [f32; 2]) -> (Graph, NodeId) {
    let slip = Bezier::straight(Vec2::new(-100.0, 100.0), Vec2::ZERO);
    road_with_slip_road(lanes, slip, speeds)
}

/// A road with `lanes` 600 m east along the x axis, and a one-way road with
/// one lane along `slip`, which starts or ends at the origin. `speeds` are
/// the limits of the two, m/s. Returns the node at the origin too.
fn road_with_slip_road(lanes: Lanes, slip: Bezier, speeds: [f32; 2]) -> (Graph, NodeId) {
    let mut graph = Graph::new();
    let [west, fork, east] = [-300.0, 0.0, 300.0].map(|x| graph.add_node(x, 0.0));
    for (a, b) in [(west, fork), (fork, east)] {
        let curve = Bezier::straight(graph.node(a).pos, graph.node(b).pos);
        graph.add_segment_with(a, b, curve, speeds[0], lanes);
    }
    let leaving = slip.start() == Vec2::ZERO;
    let far = if leaving { slip.end() } else { slip.start() };
    let far = graph.add_node(far.x, far.y);
    let (from, to) = if leaving { (fork, far) } else { (far, fork) };
    graph.add_segment_with(from, to, slip, speeds[1], Lanes::one_way(1));
    (graph, fork)
}

/// The lanes in to the middle of a crossroads from one arm, and out.
pub type Arm = (Vec<EdgeId>, Vec<EdgeId>);

/// A crossroads of roads with two lanes each way and arms `arm` metres
/// long. For the east, south, west and north arms: the lanes in to the
/// middle and the lanes out.
pub fn wide_crossroads(arm: f32) -> (Graph, Vec<Arm>) {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    let arms = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .into_iter()
        .map(|(x, y)| {
            let end = graph.add_node(x * arm, y * arm);
            straight(&mut graph, end, middle, Lanes::two_way(2))
        })
        .collect();
    (graph, arms)
}

pub const EAST: usize = 0;
pub const SOUTH: usize = 1;
pub const WEST: usize = 2;
pub const NORTH: usize = 3;

/// A crossroads with 200 m arms. `into[k]` drives into the middle from
/// compass point `k` and `out[k]` drives away towards it.
pub struct Crossroads {
    pub graph: Graph,
    pub into: [EdgeId; 4],
    pub out: [EdgeId; 4],
}

/// `speeds` are the limits of the east, south, west and north arms.
pub fn crossroads(speeds: [f32; 4]) -> Crossroads {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    // y points down, so south is +y.
    let ends = [(200.0, 0.0), (0.0, 200.0), (-200.0, 0.0), (0.0, -200.0)];
    let mut into = [EdgeId(0); 4];
    let mut out = [EdgeId(0); 4];
    for (k, &(x, y)) in ends.iter().enumerate() {
        let end = graph.add_node(x, y);
        (into[k], out[k]) = graph.add_road(end, middle, speeds[k]);
    }
    Crossroads { graph, into, out }
}

impl Crossroads {
    pub fn go(&self, from: usize, to: usize) -> Movement {
        Movement {
            entry: self.into[from],
            exit: self.out[to],
        }
    }

    pub fn route(&self, from: usize, to: usize) -> Vec<EdgeId> {
        vec![self.into[from], self.out[to]]
    }
}

/// The lanes of one carriageway of a crossover: in to the middle, and out.
pub type Carriageway = (Vec<EdgeId>, Vec<EdgeId>);

/// A crossover at the origin, as in a diverging diamond: two one-way
/// carriageways with `lanes` cross there at `degrees`, each 100 m out to
/// each side. One comes in from the south-west and goes on to the
/// north-east, the other comes in from the south-east and goes on to the
/// north-west. Returns the node at the origin, and each carriageway.
pub fn crossover(degrees: f32, lanes: Lanes) -> (Graph, NodeId, [Carriageway; 2]) {
    let mut graph = Graph::new();
    let middle = graph.add_node(0.0, 0.0);
    // y points down, so north is -y.
    let half = (degrees / 2.0).to_radians();
    let carriageways = [-half, half - PI].map(|angle| {
        let heading = unit_vector(angle);
        let [start, end] = [-100.0, 100.0].map(|far| {
            let at = heading * far;
            graph.add_node(at.x, at.y)
        });
        let lanes_in = straight(&mut graph, start, middle, lanes).0;
        let lanes_out = straight(&mut graph, middle, end, lanes).0;
        (lanes_in, lanes_out)
    });
    (graph, middle, carriageways)
}
