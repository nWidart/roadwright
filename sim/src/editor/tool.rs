//! Keep the starting point and direction between clicks.

use super::build::build_with;
use super::snapping::{anchor_at_level, dead_end_heading, fork_heading, only_crosses, start_at};
use super::{Anchor, Options, Plan, plan_at_speed};
use crate::curve::Bezier;
use crate::graph::Graph;
use crate::world::World;
use glam::Vec2;

/// Where the next piece of road starts.
#[derive(Clone, Copy, Debug)]
struct Start {
    anchor: Anchor,
    /// The position of the anchor, kept in case what it names goes.
    point: Vec2,
    level: i8,
    /// The direction in which the piece before arrived here. `None` for the
    /// first piece: see `leaves`.
    heading: Option<Vec2>,
    /// A dragged handle for this piece only.
    corner: Option<Vec2>,
}

impl Start {
    /// The direction in which the piece of road from here is drawn to
    /// carry on smoothly from what is here.
    fn carries_on_along(&self, graph: &Graph, pointer: Vec2, options: Options) -> Option<Vec2> {
        (self.heading).or_else(|| leaves(graph, self.anchor, pointer, options))
    }

    /// The piece of road from here to the pointer.
    fn piece(&self, graph: &Graph, pointer: Vec2, options: Options, speed: f32) -> Plan {
        let heading = self.carries_on_along(graph, pointer, options);
        let plan = plan_at_speed(
            graph,
            (self.anchor, self.level),
            heading,
            pointer,
            options,
            speed,
        );
        // Keep the snapped ends. Recheck the whole curve, including the
        // roads and water it crosses, before showing it or charging for it.
        let Some(curve) =
            self.dragged_curve(plan.start.point(graph), plan.end.point(graph), options)
        else {
            return plan;
        };
        let mut bent = super::finish(
            graph,
            curve,
            plan.start,
            plan.end,
            plan.levels,
            options.lanes,
        );
        super::apply_slip_lane(&mut bent, options);
        super::check_joins(graph, &mut bent, options.lanes, speed);
        bent
    }

    fn dragged_curve(&self, a: Vec2, b: Vec2, options: Options) -> Option<Bezier> {
        let corner = self.corner?;
        if (corner - a).perp_dot((b - a).normalize_or_zero()).abs() < 0.2 * options.reach {
            return None;
        }
        Some(Bezier([
            a,
            a.lerp(corner, 2. / 3.),
            b.lerp(corner, 2. / 3.),
            b,
        ]))
    }
}

/// The direction in which the first piece of a road is drawn out of `anchor`
/// towards `pointer` to carry on smoothly from what is there: out of a road
/// end, or along the one-way road that it splits from or joins there (see
/// `fork_heading`). Worked out for each plan, not when the road is started:
/// the player may turn the road round after that.
fn leaves(graph: &Graph, anchor: Anchor, pointer: Vec2, options: Options) -> Option<Vec2> {
    let Anchor::Node(node) = anchor else {
        return None;
    };
    let drawn = pointer - graph.node(node).pos;
    dead_end_heading(graph, node, options.lanes)
        .or_else(|| fork_heading(graph, anchor, drawn, true, options))
}

/// What the road tool would do at the pointer.
#[derive(Clone, Debug)]
pub enum Preview {
    /// Not drawing: what a road started here would attach to.
    Start(Anchor, Vec<(Vec2, Vec2)>),
    /// Drawing: the road to here.
    Road(Box<Plan>),
}

/// The road tool. A click starts a road, and each click after that builds a
/// piece and starts the next at the pointer, until the road joins another
/// there or the player stops. A road that could only cross the one it meets
/// there goes on across (see `only_crosses`). The pieces of a one-way road
/// drawn from its end (see `Options::flipped`) are one road that runs
/// towards the first click.
#[derive(Default)]
pub struct RoadTool {
    /// Where each piece of the road being drawn started. The last is where
    /// the next piece will start.
    starts: Vec<Start>,
}

impl RoadTool {
    /// Pull the next street towards a point picked before dragging its end.
    pub fn set_corner(&mut self, corner: Vec2) {
        if let Some(start) = self.starts.last_mut() {
            start.corner = Some(corner);
        }
    }

    pub fn clear_corner(&mut self) {
        if let Some(start) = self.starts.last_mut() {
            start.corner = None;
        }
    }

    pub fn pin(&self) -> Option<Vec2> {
        self.starts.last().map(|start| start.point)
    }

    pub fn is_drawing(&self) -> bool {
        !self.starts.is_empty()
    }

    /// Whether a piece of the road being drawn has been built, so that the
    /// next piece carries it on.
    pub fn carries_on(&self) -> bool {
        self.starts.len() > 1
    }

    /// The level the next piece of road starts at, while drawing.
    pub fn start_level(&self) -> Option<i8> {
        self.starts.last().map(|start| start.level)
    }

    pub fn preview(&self, graph: &Graph, pointer: Vec2, options: Options) -> Preview {
        self.preview_at_speed(graph, pointer, options, 1.0)
    }

    /// Preview with the chosen speed so that a new motorway follows the
    /// same rules as one already on the map.
    pub fn preview_at_speed(
        &self,
        graph: &Graph,
        pointer: Vec2,
        options: Options,
        speed: f32,
    ) -> Preview {
        match self.starts.last() {
            Some(start) => Preview::Road(Box::new(start.piece(graph, pointer, options, speed))),
            None => {
                let (anchor, guides) = start_at(graph, pointer, options);
                Preview::Start(anchor, guides)
            }
        }
    }

    /// Starts a road at the pointer, or builds the piece to it. Returns whether a piece was built.
    pub fn click(
        &mut self,
        world: &mut World,
        pointer: Vec2,
        options: Options,
        speed_limit: f32,
    ) -> bool {
        let graph = world.graph();
        let Some(start) = self.starts.last() else {
            let (anchor, _) = start_at(graph, pointer, options);
            let level = super::anchor_level(graph, anchor, options.level);
            self.starts.push(Start {
                corner: None,
                anchor,
                point: anchor.point(graph),
                level,
                heading: None,
            });
            return false;
        };
        let plan = start.piece(graph, pointer, options, speed_limit);
        if plan.problem.is_some() {
            return false;
        }
        // The end at the pointer: the start of a road drawn from its end.
        let end = usize::from(!options.runs_back());
        let at_pointer = [plan.start, plan.end][end];
        // A road that could only cross the road it meets there, not turn
        // onto it, goes on across, as it would if drawn past it.
        let across = only_crosses(
            graph,
            at_pointer,
            plan.curve.direction(end as f32),
            options.lanes,
        );
        let lanes = options.lanes;
        let Some(built) = world.try_edit(|graph| build_with(graph, &plan, speed_limit, lanes))
        else {
            // The budget does not cover it: the road stays as it was drawn.
            return false;
        };
        if at_pointer.is_free() || across {
            let t = end as f32;
            self.starts.push(Start {
                corner: None,
                anchor: Anchor::Node([built.start, built.end][end]),
                point: plan.curve.point(t),
                level: plan.levels[end],
                heading: Some(plan.curve.direction(t) * options.sign()),
            });
        } else {
            // The road has joined the others: it is finished.
            self.stop();
        }
        true
    }

    /// Returns the active start point and smooth continuation heading
    /// towards `pointer` if the road tool is currently drawing from a known
    /// direction.
    pub fn active_start(
        &self,
        graph: &Graph,
        pointer: Vec2,
        options: Options,
    ) -> Option<(Vec2, Vec2)> {
        let start = self.starts.last()?;
        let heading = start.carries_on_along(graph, pointer, options)?;
        Some((start.anchor.point(graph), heading))
    }

    /// Advances the road tool's continuation anchor after an external multi-piece
    /// layout (such as `short_turn`) finished at `end_point` heading `end_heading`.
    pub fn continue_from(&mut self, graph: &Graph, end_point: Vec2, end_heading: Vec2, level: i8) {
        if let Anchor::Node(node) = anchor_at_level(graph, end_point, 1.5, level) {
            self.starts.push(Start {
                corner: None,
                anchor: Anchor::Node(node),
                point: graph.node(node).pos,
                level,
                heading: Some(end_heading.normalize()),
            });
        } else {
            self.stop();
        }
    }

    // A divided highway continues from the middle of the gap. There
    // is no node there, so keep its heading with the undo steps.
    pub fn start_highway(&mut self, end: super::HighwayEnd, level: i8) {
        self.starts.push(Start {
            corner: None,
            point: end.point,
            anchor: Anchor::Free(end.point),
            level,
            heading: end.heading,
        });
    }

    pub(super) fn highway_bend(&self, end: Vec2, options: Options) -> Option<Bezier> {
        let start = self.starts.last()?;
        start.dragged_curve(start.point, end, options)
    }

    pub(super) fn highway_start(&self) -> Option<super::HighwayEnd> {
        self.starts.last().map(|s| super::HighwayEnd {
            point: s.point,
            heading: s.heading,
        })
    }

    /// Stops drawing.
    pub fn stop(&mut self) {
        self.starts.clear();
    }

    /// Call after a change to the roads was undone. Goes back to where the
    /// piece before started, so the player can draw it again.
    pub fn step_back(&mut self, graph: &Graph) {
        self.starts.pop();
        if let Some(start) = self.starts.last_mut()
            && !start.anchor.is_live(graph)
        {
            start.anchor = Anchor::Free(start.point);
        }
    }
}
