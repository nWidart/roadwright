//! Road layouts shared by the tests.

use crate::curve::Bezier;
use crate::graph::{EdgeId, Graph, Lanes, NodeId};
use crate::junction::Movement;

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
