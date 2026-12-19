//! One optional snapshot when the player opens traffic results.
use super::{Sim, Unlock, junctions::compass};
use sim::graph::{EdgeId, NodeId};
use sim::lanes::{Turning, turning};
use sim::{turn_lanes, upgrade};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(getter_with_clone)]
pub struct QueueAdvice {
    pub node: u32,
    pub x: f32,
    pub y: f32,
    pub evidence: String,
    pub idea: String,
}

#[derive(Default)]
struct Queue {
    waiting: usize,
    left: usize,
    ahead: usize,
    right: usize,
    crossing: usize,
}

#[wasm_bindgen]
impl Sim {
    pub fn queue_advice(&self) -> Option<QueueAdvice> {
        self.world
            .worst_junctions(3)
            .into_iter()
            .find_map(|(node, _)| self.queue_at(node))
    }
}

impl Sim {
    fn queue_at(&self, node: NodeId) -> Option<QueueAdvice> {
        let graph = self.world.graph();
        // Ignore isolated stops and delay that only survives in memory.
        let mut queues = std::collections::BTreeMap::new();
        self.world.for_each_waiting(node, |id, edge, exit| {
            let queue = queues.entry(edge).or_insert_with(Queue::default);
            queue.waiting += 1;
            match turning(graph, edge, exit) {
                Turning::Left => queue.left += 1,
                Turning::Ahead => queue.ahead += 1,
                Turning::Right => queue.right += 1,
                Turning::Back => {}
            }
            queue.crossing += usize::from(self.town.crossing_town(id));
        });
        let (&edge, queue) = queues
            .iter()
            .filter(|(edge, q)| {
                q.waiting >= 3 && self.world.delay(**edge) >= sim::world::JAM_SECONDS
            })
            .max_by_key(|(_, q)| q.waiting)?;
        let road = graph.edge(edge).segment;
        let other = queues
            .iter()
            .any(|(&e, q)| graph.edge(e).segment != road && q.waiting >= 2);
        let side = compass(graph.segment(road).direction_from(node));
        let delay = self.world.delay(edge);
        let mut evidence = format!(
            "{} waiting in one lane from the {side} · {delay:.0} s lane delay.",
            queue.waiting
        );
        if queue.left + queue.ahead + queue.right > 0 {
            evidence += &format!(
                " Left {} · Straight {} · Right {}.",
                queue.left, queue.ahead, queue.right
            );
        }
        let pos = graph.node(node).pos;
        let at_node = || self.junction_at(pos.x, pos.y, 1.) == node.0 as i32;
        let idea = if queue.crossing >= 2 {
            evidence += &format!(" {} are crossing town between gates.", queue.crossing);
            "Look for a bypass between the gates to keep through traffic off this street."
        } else if graph.motorway_at(node)
            && sim::junction::merges_into_lane(graph, node, road)
            && self.is_unlocked(Unlock::Motorway)
        {
            "This ramp shares a lane with motorway traffic. Check the merge or look for another entrance."
        } else if queue.left >= 2
            && queue.ahead + queue.right > 0
            && turn_lanes::fits(graph, node, road)
            && at_node()
            && self.checked_turn_lanes(pos.x, pos.y, 1., 0).note.is_ok()
        {
            "Preview turn lanes to give left turns their own space."
        } else if other
            && self.ring_centre(node.0).is_none()
            && at_node()
            && self.checked_roundabout(pos.x, pos.y, 1., 0).2.is_none()
        {
            "Several approaches are queuing. Preview a small roundabout so traffic can take turns entering."
        } else if queue.ahead >= 3 && self.can_widen(edge) {
            "Preview an extra lane for straight traffic if the road beyond has room."
        } else {
            "Check where this lane leads. Look for another route around the queue."
        };
        Some(QueueAdvice {
            node: node.0,
            x: pos.x,
            y: pos.y,
            evidence,
            idea: idea.into(),
        })
    }

    fn can_widen(&self, edge: EdgeId) -> bool {
        let graph = self.world.graph();
        let lane = graph.edge(edge);
        if graph.lanes_beside(edge).len() != 1
            || graph.motorway_at(lane.to)
            || !self.is_unlocked(Unlock::Avenue)
        {
            return false;
        }
        let from = lane.path.point_at(lane.lane_start());
        let to = lane.path.point_at(lane.lane_end());
        upgrade::plan_lane(graph, &self.town, from, to, 3., false).is_ok_and(|plan| {
            plan.buildable()
                && plan.upgrade.room.removed.is_empty()
                && plan
                    .stretches
                    .iter()
                    .any(|part| part.segment == lane.segment)
                && self
                    .too_dear(self.world.budget().price(plan.upgrade.cost))
                    .is_none()
        })
    }
}
