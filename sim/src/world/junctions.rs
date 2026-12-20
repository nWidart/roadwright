//! Edit lane links, arrows and traffic light phases.

use super::{JunctionSetup, World};
use crate::authority;
use crate::controls::{GREEN, PhasePlan, lit_by_default};
use crate::graph::{EdgeId, NodeId};
use crate::junction::{self, Movement};
use crate::lanes;
use crate::lanes::Arrows;

impl World {
    /// Paints `arrows` on `lane`, or leaves it to the rule with `None`; see
    /// `Graph::set_arrows`. Drivers whose way on is no longer there find
    /// another. `undo` does not take it back: see `junction_setup`.
    pub fn set_arrows(&mut self, lane: EdgeId, arrows: Option<Arrows>) {
        self.graph.set_arrows(lane, arrows);
        self.settle(&[], &[]);
    }

    /// Joins lane `entry` to lane `exit` through the junction between
    /// them, or with `on` false parts them, starting from the connections
    /// there now; see `Graph::set_connections`. Refuses, returning false,
    /// to part the last connection out of a road, which would leave its
    /// drivers nowhere to go, or to join lanes that do not meet. `undo` does
    /// not take it back: see `junction_setup`.
    pub fn connect(&mut self, entry: EdgeId, exit: EdgeId, on: bool) -> bool {
        let node = self.graph.edge(entry).to;
        if self.graph.edge(exit).from != node
            || !self.graph.edge_is_live(entry)
            || !self.graph.edge_is_live(exit)
        {
            return false;
        }
        let mut links = lanes::links(&self.graph, node);
        if on {
            if self.graph.motorway_at(node) {
                let added = Movement { entry, exit };
                if lanes::turning(&self.graph, entry, exit) != lanes::Turning::Ahead
                    || links.iter().any(|&(entry, exit)| {
                        junction::cross(&self.graph, added, Movement { entry, exit })
                    })
                {
                    return false;
                }
            }
            links.push((entry, exit));
        } else {
            links.retain(|&link| link != (entry, exit));
            let road = self.graph.lanes_beside(entry);
            if !links.iter().any(|(from, _)| road.contains(from)) {
                return false;
            }
        }
        self.graph.set_connections(node, Some(links));
        self.settle(&[], &[]);
        true
    }

    /// Changes the phases of the lights at `node` by hand; see
    /// `Controls::edit_phases`.
    pub fn edit_phases(&mut self, node: NodeId, change: impl FnOnce(&mut PhasePlan)) {
        self.signal_history.remove(&node);
        self.controls.edit_phases(&self.graph, node, change);
    }

    /// Sets the green of a phase of the lights at `node`; see
    /// `Controls::set_phase_green`.
    pub fn set_phase_green(&mut self, node: NodeId, index: usize, seconds: f32) {
        // A press at the shortest or longest green changes nothing.
        use crate::controls::{LEAST_GREEN, MOST_GREEN};
        let phases = self.controls.phases(&self.graph, node);
        if phases
            .get(index)
            .is_none_or(|phase| phase.green == seconds.clamp(LEAST_GREEN, MOST_GREEN))
        {
            return;
        }
        self.signal_history.remove(&node);
        self.controls
            .set_phase_green(&self.graph, node, index, seconds);
    }

    /// Gives every way out of `lane` green in phase `index` of the lights
    /// at the end of the lane, or red if any had green.
    pub fn toggle_lane_in_phase(&mut self, index: usize, lane: EdgeId) {
        let exits: Vec<EdgeId> = (self.graph.turns(lane).iter())
            .map(|turn| turn.exit)
            .collect();
        self.edit_phases(self.graph.edge(lane).to, |phases| {
            let Some((on_green, _)) = phases.get_mut(index) else {
                return;
            };
            if on_green.iter().any(|m| m.entry == lane) {
                on_green.retain(|m| m.entry != lane);
            } else {
                on_green.extend(exits.iter().map(|&exit| Movement { entry: lane, exit }));
            }
        });
    }

    /// Moves phase `index` of the lights at `node` `by` places, earlier if
    /// negative, as far as there are phases.
    pub fn move_phase(&mut self, node: NodeId, index: usize, by: isize) {
        self.edit_phases(node, |phases| {
            let to = index.saturating_add_signed(by);
            if index < phases.len() && to < phases.len() {
                let phase = phases.remove(index);
                phases.insert(to, phase);
            }
        });
    }

    /// Takes phase `index` out of the lights at `node`.
    pub fn remove_phase(&mut self, node: NodeId, index: usize) {
        self.edit_phases(node, |phases| {
            if index < phases.len() {
                phases.remove(index);
            }
        });
    }

    /// Adds a phase at the end of the lights at `node`, red all round until
    /// lanes are given green.
    pub fn add_phase(&mut self, node: NodeId) {
        self.edit_phases(node, |phases| phases.push((Vec::new(), GREEN)));
    }

    /// Goes back to phases worked out from the roads at `node`.
    pub fn work_out_phases(&mut self, node: NodeId) {
        self.signal_history.remove(&node);
        self.controls.work_out_phases(node);
    }

    /// Whether a junction is as the game makes it: the lanes joined by the
    /// rule, with none of what `reset_junction` takes away but the lights
    /// of a crossover as the game times them, in step with its pair's.
    pub fn junction_is_default(&self, node: NodeId) -> bool {
        let graph = &self.graph;
        let lit = lit_by_default(graph, node);
        graph.connections_set(node).is_none()
            && self.controls.has_lights(graph, node) == lit
            && (!lit
                || self.controls.lights_as_timed(node) && self.controls.lights_in_step(graph, node))
            && (graph.in_edges(node).iter()).all(|&lane| graph.arrows_set(lane).is_none())
            && (graph.motorway_at(node)
                || graph
                    .segments_at(node)
                    .iter()
                    .all(|&road| self.controls.sign(graph, node, road).is_none()))
    }

    /// Takes a junction back to how it is by default: the lanes joined by
    /// the rule, with no manual arrows, connections, lights or signs, but
    /// lights at a crossover.
    pub fn reset_junction(&mut self, node: NodeId) {
        for lane in self.graph.in_edges(node).to_vec() {
            if self.graph.arrows_set(lane).is_some() {
                self.graph.set_arrows(lane, None);
            }
        }
        self.graph.set_connections(node, None);
        self.controls.clear(node);
        // A crossover has lights by default.
        let time = self.time();
        authority::light_crossover(&self.graph, &mut self.controls, node, time);
        self.settle(&[], &[]);
    }

    /// What the player set at the junction at `node`, to put back with
    /// `set_junction_setup`, as undo does.
    pub fn junction_setup(&self, node: NodeId) -> JunctionSetup {
        JunctionSetup {
            lanes: self.graph.lane_rules(node),
            controls: self.controls.kept(node),
        }
    }

    /// Puts back what the player set at the junction at `node`, as
    /// `junction_setup` gave it when the roads there were the same. What
    /// no longer fits after a change to the roads is still left out, as
    /// before.
    pub fn set_junction_setup(&mut self, node: NodeId, setup: &JunctionSetup) {
        self.graph.set_lane_rules(node, &setup.lanes);
        self.controls.keep(node, &setup.controls);
        self.settle(&[], &[]);
    }
}
