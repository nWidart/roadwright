//! Read and change the turns allowed from each lane.

use super::{EdgeId, Graph, LaneRules, Links, NodeId, Turn};
use crate::lanes;
use crate::lanes::Arrows;

impl Graph {
    /// The turn from the end of `entry` onto `exit`, if they meet.
    pub fn turn(&self, entry: EdgeId, exit: EdgeId) -> Option<&Turn> {
        self.turns[entry.0 as usize]
            .iter()
            .find(|turn| turn.exit == exit)
    }

    /// The turn from the end of `entry` onto any lane beside `way`, if there
    /// is one.
    pub fn turn_into(&self, entry: EdgeId, way: EdgeId) -> Option<&Turn> {
        self.turns_into(entry, way).next()
    }

    /// Every turn from the end of `entry` onto a lane beside `way`.
    pub fn turns_into(&self, entry: EdgeId, way: EdgeId) -> impl Iterator<Item = &Turn> {
        let way = self.edge(way);
        self.turns[entry.0 as usize].iter().filter(move |turn| {
            let exit = self.edge(turn.exit);
            exit.segment == way.segment && exit.from == way.from
        })
    }

    /// Only exits available to this vehicle. A car already in a lane
    /// when it is reserved may still leave it.
    pub(crate) fn turns_for(
        &self,
        entry: EdgeId,
        way: EdgeId,
        bus: bool,
    ) -> impl Iterator<Item = &Turn> {
        self.turns_into(entry, way)
            .filter(move |turn| bus || !self.bus_only(turn.exit))
    }

    /// Every turn from the end of `entry`.
    pub fn turns(&self, entry: EdgeId) -> &[Turn] {
        &self.turns[entry.0 as usize]
    }

    /// Whether a driver on the road of `entry` can carry on along the road
    /// of `exit` from one lane or another.
    pub fn leads_to(&self, entry: EdgeId, exit: EdgeId) -> bool {
        self.leads_for(entry, exit, false)
    }

    pub(crate) fn leads_for(&self, entry: EdgeId, exit: EdgeId, bus: bool) -> bool {
        self.lanes_beside(entry).iter().any(|&lane| {
            (bus || !self.bus_only(lane)) && self.turns_for(lane, exit, bus).next().is_some()
        })
    }

    /// The ways that `lane` leads at its end, as arrows.
    pub fn arrows(&self, lane: EdgeId) -> Arrows {
        (self.turns(lane).iter())
            .map(|turn| lanes::turning(self, lane, turn.exit))
            .collect()
    }

    /// The arrows the player painted on `lane`, if they still fit the
    /// junction at its end: if the lane could go the same ways as when they
    /// were painted.
    pub fn arrows_set(&self, lane: EdgeId) -> Option<Arrows> {
        let &(arrows, offered) = self.arrows.get(&lane)?;
        (offered == lanes::offered(self, lane)).then_some(arrows)
    }

    /// Paints `arrows` on a live lane, or with `None` leaves it to the rule,
    /// and works out the turns at its end again. Arrows for ways the lane
    /// cannot go are left out.
    pub fn set_arrows(&mut self, lane: EdgeId, arrows: Option<Arrows>) {
        assert!(self.edge_is_live(lane), "{lane:?} is not live");
        let offered = lanes::offered(self, lane);
        match arrows {
            Some(arrows) => self
                .arrows
                .insert(lane, (Arrows(arrows.0 & offered.0), offered)),
            None => self.arrows.remove(&lane),
        };
        self.shape_junction(self.edge(lane).to);
    }

    /// Every lane in to and out of `node`, in order.
    pub(super) fn lanes_at(&self, node: NodeId) -> Vec<EdgeId> {
        let mut lanes = [self.in_edges(node), self.out_edges(node)].concat();
        lanes.sort_by_key(|lane| lane.0);
        lanes
    }

    /// The connections the player chose at `node`, as pairs of the lane in
    /// and the lane out, if they still fit the junction: if the lanes there
    /// are the same as when they were chosen.
    pub fn connections_set(&self, node: NodeId) -> Option<&[(EdgeId, EdgeId)]> {
        let (links, lanes) = self.connections.get(&node)?;
        (*lanes == self.lanes_at(node)).then_some(links.as_slice())
    }

    /// Joins the lanes at a live node as `links` say, in place of the rule
    /// and the arrows, or with `None` leaves them to those again, and works
    /// out the turns there again. Pairs that are not a lane into the node
    /// and a lane out of it are left out.
    pub fn set_connections(&mut self, node: NodeId, links: Option<Links>) {
        assert!(self.node_is_live(node), "{node:?} is not live");
        match links {
            Some(mut links) => {
                links.retain(|&(entry, exit)| {
                    self.in_edges(node).contains(&entry) && self.out_edges(node).contains(&exit)
                });
                links.sort_by_key(|&(entry, exit)| (entry.0, exit.0));
                links.dedup();
                self.connections.insert(node, (links, self.lanes_at(node)));
            }
            None => {
                self.connections.remove(&node);
            }
        }
        self.shape_junction(node);
    }

    /// What the player chose for the lanes at a live node, to put back
    /// with `set_lane_rules`.
    pub fn lane_rules(&self, node: NodeId) -> LaneRules {
        LaneRules {
            arrows: (self.in_edges(node).iter())
                .map(|&lane| (lane, self.arrows.get(&lane).copied()))
                .collect(),
            connections: self.connections.get(&node).cloned(),
        }
    }

    /// Puts back what the player chose for the lanes at a live node, as
    /// `lane_rules` gave it when the lanes in were the same, and works out
    /// the turns there again.
    pub fn set_lane_rules(&mut self, node: NodeId, rules: &LaneRules) {
        for &(lane, arrows) in &rules.arrows {
            match arrows {
                Some(arrows) => self.arrows.insert(lane, arrows),
                None => self.arrows.remove(&lane),
            };
        }
        match &rules.connections {
            Some(connections) => self.connections.insert(node, connections.clone()),
            None => self.connections.remove(&node),
        };
        self.shape_junction(node);
    }
}
