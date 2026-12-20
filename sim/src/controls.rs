//! Controls that the player puts up at junctions: traffic lights, stop and
//! yield signs, and priority roads.
//!
//! Controls are kept by what they stand at, never by anything worked out
//! from the shape of a junction. A set of lights belongs to a node, and a
//! sign to one road where it comes into a node. The phases of a set of
//! lights are worked out from the roads there whenever they are asked for,
//! so a road added to or taken from a junction with lights changes its plan
//! at once. Only the length of each green the player set is kept, by the
//! road that leads its phase. A control at a node or a road that is gone
//! does nothing, and works again if the change is undone. Where a road is
//! cut in two, the controls on it carry over to the piece in its place.
//!
//! Lights give each phase a green, then an amber, then a moment of red all
//! round before the next phase. On green a movement is either protected,
//! when nothing else on green crosses it, or permitted: the driver goes but
//! gives way to those on green that it crosses, as a left turn waits for
//! oncoming traffic.
//!
//! The player can also set the phases out by hand: which movements each
//! phase gives green, in what order, and for how long. Those phases are
//! kept with every movement through the junction at the time; once the
//! roads or the lanes there change, so that the movements are not the same,
//! they no longer fit and the phases are worked out again. They fit again
//! if the change is undone.
//!
//! A sign makes the drivers on its road give way to those on a road without
//! one; a stop sign also makes them come to a stand at the line first.
//! Between two roads that both have a sign or both have none, the usual
//! rules decide. On a motorway the through road has priority and the
//! entry ramp has a yield sign, even after resetting the junction.
//!
//! A road can be marked as a priority road (sign B9, art. 67.3). The mark
//! is kept by the road, not by its junctions. At a junction where a priority
//! road comes in with no sign of its own, every other road with no sign
//! counts as having a yield sign (art. 12.3.1(a)). That is worked out when
//! asked, from the marks on the roads there. Where two priority roads meet,
//! the usual rules decide between them. Lights cancel the mark, as they
//! cancel signs (art. 6.3).

use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;

use glam::Vec2;

use crate::catalogue::Area;
use crate::graph::{EdgeId, Graph, NodeId, SegmentId};
use crate::junction::{self, Movement};

mod save;

/// How long a phase shows amber, s.
pub const AMBER: f32 = 3.0;
/// How long every light stays red between two phases, s, so that the last
/// driver through on amber is clear before the next phase starts.
pub const ALL_RED: f32 = 2.0;
/// The green a phase has until the player changes it, s.
pub const GREEN: f32 = 12.0;
/// The same for a phase that only turns left.
pub const LEFT_GREEN: f32 = 6.0;
/// The same at a crossover, where each phase carries one road alone. Half
/// the cycle there, 20 s, is about the drive from one crossover of a
/// diverging diamond to the other, so that the two give a green wave.
pub const CROSSOVER_GREEN: f32 = 15.0;
/// The shortest and the longest green the player can set, s.
pub const LEAST_GREEN: f32 = 4.0;
pub const MOST_GREEN: f32 = 60.0;
/// Two roads closer than this to head-on, as the cosine of the angle
/// between them (about 37 degrees off), are each other's oncoming road.
const OPPOSITE: f32 = -0.8;
/// The fewest roads at a node for lights to work there.
pub const FEWEST_FOR_LIGHTS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Yield,
    Stop,
}

/// An automatic merge sign applies only while the lanes meet. Keep a
/// player's removal too, so road work does not put the sign back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Posted {
    Fixed(Sign),
    Merge,
    Removed,
}

/// Names a phase across changes to the roads: the road in whose traffic it
/// leads with, and whether it is the phase for that road's left turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PhaseKey {
    pub road: SegmentId,
    pub left_turns: bool,
}

/// One phase of a set of lights.
#[derive(Clone, Debug)]
pub struct Phase {
    pub key: PhaseKey,
    /// The roads whose traffic goes on this phase, as they lie round the
    /// node.
    pub roads: Vec<SegmentId>,
    /// Every movement that has green, and whether it is protected.
    pub movements: Vec<(Movement, bool)>,
    /// How long the green lasts, s.
    pub green: f32,
    /// Whether two movements on green cross with neither coming from the
    /// road opposite the other's, as no worked-out phase lets them: the
    /// rules of the road still decide who goes first, but drivers do not
    /// expect it.
    pub clash: bool,
}

impl Phase {
    /// Green, amber and the red all round after it, s.
    pub fn length(&self) -> f32 {
        self.green + AMBER + ALL_RED
    }
}

/// What a light shows to one movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Red,
    Amber,
    Green { protected: bool },
}

/// Where in its cycle a set of lights is.
#[cfg_attr(feature = "ts-rs", derive(ts_rs::TS))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Green,
    Amber,
    #[serde(rename = "red")]
    AllRed,
}

/// A set of lights as it is at one moment.
#[derive(Clone, Debug)]
pub struct LightsNow {
    pub phases: Vec<Phase>,
    /// The phase that has, or last had, green.
    pub phase: usize,
    pub stage: Stage,
    /// Until the stage ends, s.
    pub left: f32,
}

impl LightsNow {
    /// What the lights show to `movement`.
    pub fn signal(&self, movement: Movement) -> Signal {
        let phase = &self.phases[self.phase];
        let Some(&(_, protected)) = phase.movements.iter().find(|(m, _)| *m == movement) else {
            return Signal::Red;
        };
        match self.stage {
            Stage::Green => Signal::Green { protected },
            Stage::Amber => Signal::Amber,
            Stage::AllRed => Signal::Red,
        }
    }

    /// What the lights show to a lane coming in: the best they show to any
    /// way out of it.
    pub fn lane_signal(&self, graph: &Graph, entry: EdgeId) -> Signal {
        let rank = |signal: Signal| match signal {
            Signal::Red => 0,
            Signal::Amber => 1,
            Signal::Green { protected: false } => 2,
            Signal::Green { protected: true } => 3,
        };
        graph
            .turns(entry)
            .iter()
            .map(|turn| {
                self.signal(Movement {
                    entry,
                    exit: turn.exit,
                })
            })
            .max_by_key(|&signal| rank(signal))
            .unwrap_or(Signal::Red)
    }
}

/// A set of lights: when it was switched on, the greens the player set,
/// and the phases the player set out by hand, if any.
#[derive(Clone, Debug, Default, PartialEq)]
struct Lights {
    since: f32,
    greens: HashMap<PhaseKey, f32>,
    by_hand: Option<ByHand>,
}

/// Phases set out by hand, each as the movements it gives green and how
/// long, s.
pub type PhasePlan = Vec<(Vec<Movement>, f32)>;

/// Phases set out by hand, with every movement through the junction when
/// they were set, in order, to tell whether they still fit.
#[derive(Clone, Debug, PartialEq)]
struct ByHand {
    phases: PhasePlan,
    movements: Vec<Movement>,
}

/// The game has ordinary junction lights, not ramp meters.
pub fn can_have_lights(graph: &Graph, node: NodeId) -> bool {
    graph.node_is_live(node)
        && graph.segments_at(node).len() >= FEWEST_FOR_LIGHTS
        && !graph.motorway_at(node)
}

/// Whether `node` has lights by default: it is a crossover that can have
/// them. No other junction does.
pub fn lit_by_default(graph: &Graph, node: NodeId) -> bool {
    junction::is_crossover(graph, node) && can_have_lights(graph, node)
}

/// Every movement through `node`, in order of their lanes.
pub fn movements_at(graph: &Graph, node: NodeId) -> Vec<Movement> {
    let mut movements: Vec<Movement> = (graph.in_edges(node).iter())
        .flat_map(|&entry| {
            (graph.turns(entry).iter()).map(move |turn| Movement {
                entry,
                exit: turn.exit,
            })
        })
        .collect();
    movements.sort_by_key(|m| (m.entry.0, m.exit.0));
    movements
}

/// The controls at one node as they are kept, fitting the junction or
/// not: the signs on the roads into it, and its lights.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    signs: Vec<(SegmentId, Posted)>,
    lights: Option<Lights>,
    lights_taken_down: Vec<Vec<SegmentId>>,
}

#[derive(Clone, Debug, Default)]
pub struct Controls {
    signs: HashMap<(NodeId, SegmentId), Posted>,
    lights: HashMap<NodeId, Lights>,
    /// The roads marked as priority roads, with `true`, and those the
    /// player took the mark off, with `false`, so that no road tool puts it
    /// back. A road with neither has never been marked.
    priority: HashMap<SegmentId, bool>,
    /// The nodes where the player took lights down, each with the roads
    /// that met there then, in order, so that the road authority does not
    /// put them up again while the same roads meet there. A road built
    /// there again is a new road, so the junction gets its lights back;
    /// undo brings back the old road, and the lights stay down.
    lights_taken_down: HashSet<(NodeId, Vec<SegmentId>)>,
}

impl Kept {
    /// Carry only controls that refer to the copied arms. A junction can
    /// still remember signs or phases for roads removed long ago.
    pub(crate) fn copied(
        &self,
        roads: &HashMap<SegmentId, SegmentId>,
        lanes: &HashMap<EdgeId, EdgeId>,
    ) -> Self {
        let signs = self
            .signs
            .iter()
            .filter_map(|(id, post)| Some((*roads.get(id)?, *post)))
            .collect();
        let lights = self.lights.as_ref().map(|lights| {
            let greens = lights
                .greens
                .iter()
                .filter_map(|(key, time)| {
                    Some((
                        PhaseKey {
                            road: *roads.get(&key.road)?,
                            ..*key
                        },
                        *time,
                    ))
                })
                .collect();
            let mut by_hand = lights.by_hand.clone();
            if let Some(plan) = &mut by_hand {
                for movement in plan
                    .movements
                    .iter_mut()
                    .chain(plan.phases.iter_mut().flat_map(|(moves, _)| moves))
                {
                    let (Some(&entry), Some(&exit)) =
                        (lanes.get(&movement.entry), lanes.get(&movement.exit))
                    else {
                        by_hand = None;
                        break;
                    };
                    *movement = Movement { entry, exit };
                }
            }
            Lights {
                since: lights.since,
                greens,
                by_hand,
            }
        });
        let lights_taken_down = (self.lights_taken_down.iter())
            .filter_map(|old| {
                let mut new: Vec<SegmentId> = (old.iter())
                    .map(|id| roads.get(id).copied())
                    .collect::<Option<_>>()?;
                new.sort();
                Some(new)
            })
            .collect();
        Self {
            signs,
            lights,
            lights_taken_down,
        }
    }
}

impl Controls {
    /// The sign on `road` where it comes into `node`, if it is there, both
    /// are, and no lights work there: signs at a junction with lights do
    /// not count.
    pub fn sign(&self, graph: &Graph, node: NodeId, road: SegmentId) -> Option<Sign> {
        self.sign_kept(graph, node, road)
            .filter(|_| !self.has_lights(graph, node))
    }

    /// The sign on `road` where it comes into `node`, if it is there, both
    /// are, and traffic on the road still comes into the node, lights or
    /// not.
    pub(crate) fn sign_kept(&self, graph: &Graph, node: NodeId, road: SegmentId) -> Option<Sign> {
        if !graph.node_is_live(node)
            || !graph.segment_is_live(road)
            || !graph.comes_into(road, node)
        {
            return None;
        }
        // Derive the B1 from the roads, even after reset or loading an old
        // town. Never let a carried sign stop the through carriageway.
        if graph.motorway_at(node) {
            let joins = graph.segment(road).area() != Area::Motorway
                && graph
                    .in_edges(node)
                    .iter()
                    .any(|&e| graph.area_of(e) == Area::Motorway);
            return joins.then_some(Sign::Yield);
        }
        match *self.signs.get(&(node, road))? {
            Posted::Fixed(sign) => Some(sign),
            Posted::Merge => junction::merges_into_lane(graph, node, road).then_some(Sign::Yield),
            Posted::Removed => None,
        }
    }

    /// Puts up a sign, or takes it down with `None`.
    pub fn set_sign(&mut self, node: NodeId, road: SegmentId, sign: Option<Sign>) {
        if let Some(sign) = sign {
            self.signs.insert((node, road), Posted::Fixed(sign));
        } else if let Some(post) = self.signs.get_mut(&(node, road)) {
            *post = Posted::Removed;
        }
    }

    /// The authority leaves both existing signs and player removals alone.
    pub(crate) fn unposted(&self, node: NodeId, road: SegmentId) -> bool {
        !self.signs.contains_key(&(node, road))
    }

    /// Place a sign or undo its placement, leaving no record of it.
    pub(crate) fn set_post(&mut self, node: NodeId, road: SegmentId, post: Option<Posted>) {
        match post {
            Some(post) => self.signs.insert((node, road), post),
            None => self.signs.remove(&(node, road)),
        };
    }

    /// Every sign that is there, with where it stands.
    pub fn signs<'a>(
        &'a self,
        graph: &'a Graph,
    ) -> impl Iterator<Item = (NodeId, SegmentId, Sign)> + 'a {
        graph.live_segments().flat_map(move |road| {
            let segment = graph.segment(road);
            [segment.from, segment.to]
                .into_iter()
                .filter_map(move |node| Some((node, road, self.sign(graph, node, road)?)))
        })
    }

    /// Whether `road` is there and marked as a priority road.
    pub fn is_priority(&self, graph: &Graph, road: SegmentId) -> bool {
        graph.segment_is_live(road) && self.priority_mark(road) == Some(true)
    }

    /// The mark on `road`, there or not: `true` for a priority road,
    /// `false` where the player took the mark off, and `None` where it was
    /// never marked.
    pub fn priority_mark(&self, road: SegmentId) -> Option<bool> {
        self.priority.get(&road).copied()
    }

    /// Marks `road` as a priority road or takes the mark off, or forgets
    /// that it ever had one with `None`.
    pub fn set_priority(&mut self, road: SegmentId, mark: Option<bool>) {
        match mark {
            Some(mark) => self.priority.insert(road, mark),
            None => self.priority.remove(&road),
        };
    }

    /// Whether `road` has priority at `node` as a priority road: it is
    /// marked, it has no sign there, and no lights work there.
    pub fn leads(&self, graph: &Graph, node: NodeId, road: SegmentId) -> bool {
        self.is_priority(graph, road)
            && self.sign_kept(graph, node, road).is_none()
            && !self.has_lights(graph, node)
    }

    /// Whether lights work at `node`: they were put up, the node is there,
    /// and enough roads meet there.
    pub fn has_lights(&self, graph: &Graph, node: NodeId) -> bool {
        self.lights.contains_key(&node) && can_have_lights(graph, node)
    }

    /// Every node where lights work.
    pub fn lit<'a>(&'a self, graph: &'a Graph) -> impl Iterator<Item = NodeId> + 'a {
        self.lights
            .keys()
            .copied()
            .filter(|&node| self.has_lights(graph, node))
    }

    /// Puts up lights at `node`, starting their first phase at `time`, or
    /// takes them down. Lights put up again start afresh, but in step with
    /// a paired crossover's (see `put_up_lights`). Lights taken down where
    /// a junction has them by default are remembered, so that no road work
    /// puts them back.
    pub fn set_lights(&mut self, graph: &Graph, node: NodeId, on: bool, time: f32) {
        if on {
            self.lights_taken_down.retain(|(at, _)| *at != node);
            self.put_up_lights(graph, node, time);
        } else {
            if self.lights.contains_key(&node) && lit_by_default(graph, node) {
                (self.lights_taken_down).insert((node, graph.segments_at(node)));
            }
            self.post_lights(node, false, time);
        }
    }

    /// Puts up lights at `node`, starting their first phase at `time`, but
    /// at a crossover paired with another that has lights, when those
    /// started, so that the two give a green wave (see `plan`).
    pub(crate) fn put_up_lights(&mut self, graph: &Graph, node: NodeId, time: f32) {
        let since = self.paired_since(graph, node).unwrap_or(time);
        self.post_lights(node, true, since);
    }

    /// When the lights started at the crossover that `node`, a crossover,
    /// is paired with, as in a diverging diamond, if that one has lights.
    fn paired_since(&self, graph: &Graph, node: NodeId) -> Option<f32> {
        if !junction::is_crossover(graph, node) {
            return None;
        }
        (graph.in_edges(node).iter())
            .map(|&lane| graph.edge(lane).segment)
            .filter_map(|road| junction::over_another_crossover(graph, node, road))
            .find(|&other| self.has_lights(graph, other))
            .and_then(|other| self.lights_since(other))
    }

    /// Whether the lights at `node` keep in step with those of the
    /// crossover it is paired with, or it has no such pair.
    pub(crate) fn lights_in_step(&self, graph: &Graph, node: NodeId) -> bool {
        (self.paired_since(graph, node)).is_none_or(|since| self.lights_since(node) == Some(since))
    }

    /// Puts up lights at `node` or takes them down, as the road authority
    /// does and its undo, leaving no record of it.
    pub(crate) fn post_lights(&mut self, node: NodeId, on: bool, time: f32) {
        if on {
            self.lights.entry(node).or_insert(Lights {
                since: time,
                ..Lights::default()
            });
        } else {
            self.lights.remove(&node);
        }
    }

    /// When the lights at `node` started their first phase, if it has
    /// lights.
    pub(crate) fn lights_since(&self, node: NodeId) -> Option<f32> {
        self.lights.get(&node).map(|lights| lights.since)
    }

    /// Whether the lights at `node` run as the game times them, with no
    /// green or phase set by hand.
    pub(crate) fn lights_as_timed(&self, node: NodeId) -> bool {
        (self.lights.get(&node))
            .is_some_and(|lights| lights.greens.is_empty() && lights.by_hand.is_none())
    }

    /// Whether the player took the lights at `node` down while the roads
    /// that meet there now met there.
    pub(crate) fn lights_taken_down(&self, graph: &Graph, node: NodeId) -> bool {
        (self.lights_taken_down).contains(&(node, graph.segments_at(node)))
    }

    /// Sets how long the green of a phase at `node` lasts, within limits.
    pub fn set_green(&mut self, node: NodeId, key: PhaseKey, seconds: f32) {
        if let Some(lights) = self.lights.get_mut(&node) {
            lights
                .greens
                .insert(key, seconds.clamp(LEAST_GREEN, MOST_GREEN));
        }
    }

    /// The phases the player set out by hand at `node`, if there are
    /// lights there and the phases still fit the junction.
    fn by_hand(&self, graph: &Graph, node: NodeId) -> Option<&PhasePlan> {
        let by_hand = self.lights.get(&node)?.by_hand.as_ref()?;
        (by_hand.movements == movements_at(graph, node)).then_some(&by_hand.phases)
    }

    /// Whether the phases at `node` were set out by hand and still fit.
    pub fn phases_by_hand(&self, graph: &Graph, node: NodeId) -> bool {
        self.has_lights(graph, node) && self.by_hand(graph, node).is_some()
    }

    /// Changes the phases at `node` by hand, starting from the phases it
    /// has now. Movements that do not go through the junction are left
    /// out, and greens are kept within limits.
    pub fn edit_phases(
        &mut self,
        graph: &Graph,
        node: NodeId,
        change: impl FnOnce(&mut PhasePlan),
    ) {
        if !self.has_lights(graph, node) {
            return;
        }
        let mut phases: PhasePlan = (self.phases(graph, node).into_iter())
            .map(|phase| {
                (
                    phase.movements.iter().map(|&(m, _)| m).collect(),
                    phase.green,
                )
            })
            .collect();
        change(&mut phases);
        let movements = movements_at(graph, node);
        for (on_green, green) in &mut phases {
            on_green.retain(|m| movements.contains(m));
            on_green.sort_by_key(|m| (m.entry.0, m.exit.0));
            on_green.dedup();
            *green = green.clamp(LEAST_GREEN, MOST_GREEN);
        }
        let lights = self.lights.get_mut(&node).expect("lights work here");
        lights.by_hand = Some(ByHand { phases, movements });
    }

    /// Goes back to phases worked out from the roads at `node`.
    pub fn work_out_phases(&mut self, node: NodeId) {
        if let Some(lights) = self.lights.get_mut(&node) {
            lights.by_hand = None;
        }
    }

    /// Sets how long the green of the phase at `index` lasts, within
    /// limits: by hand if the phases were set out by hand, else for the
    /// phase that the roads lead to, so that it lasts through changes to
    /// them.
    pub fn set_phase_green(&mut self, graph: &Graph, node: NodeId, index: usize, seconds: f32) {
        if self.by_hand(graph, node).is_some() {
            self.edit_phases(graph, node, |phases| {
                if let Some(phase) = phases.get_mut(index) {
                    phase.1 = seconds;
                }
            });
        } else if let Some(phase) = self.phases(graph, node).get(index) {
            self.set_green(node, phase.key, seconds);
        }
    }

    /// The first arm of a pair can change as a road swings past due
    /// east. Keep a custom green with the same movements, whichever arm
    /// now names the phase. Never guess when a pair splits or joins.
    pub(crate) fn reshaped_lights(
        &self,
        graph: &Graph,
        trial: &Graph,
        node: NodeId,
    ) -> Result<Option<Kept>, &'static str> {
        if !self.has_lights(graph, node) {
            return Ok(None);
        }
        let old = self.phases(graph, node);
        let new = self.phases(trial, node);
        if self.phases_by_hand(graph, node) {
            if old.iter().zip(new).any(|(a, b)| b.clash && !a.clash) {
                return Err("This move would make green lights conflict.");
            }
            return Ok(None);
        }
        let mut kept = self.kept(node);
        let greens = &mut kept.lights.as_mut().unwrap().greens;
        for phase in old {
            let Some(&seconds) = self.lights[&node].greens.get(&phase.key) else {
                continue;
            };
            let same = new
                .iter()
                .find(|p| {
                    p.key.left_turns == phase.key.left_turns
                        && p.roads.len() == phase.roads.len()
                        && p.roads.iter().all(|road| phase.roads.contains(road))
                        && p.movements.len() == phase.movements.len()
                        && p.movements
                            .iter()
                            .all(|(m, _)| phase.movements.iter().any(|(old, _)| old == m))
                })
                .ok_or("Keep the same turns together on each timed green.")?;
            if same.key != phase.key {
                greens.remove(&phase.key);
                greens.insert(same.key, seconds);
            }
        }
        Ok((*greens != self.lights[&node].greens).then_some(kept))
    }

    /// The controls at `node`, to put back with `keep`.
    pub fn kept(&self, node: NodeId) -> Kept {
        let mut signs: Vec<(SegmentId, Posted)> = (self.signs.iter())
            .filter(|((at, _), _)| *at == node)
            .map(|(&(_, road), &sign)| (road, sign))
            .collect();
        signs.sort_by_key(|(road, _)| road.0);
        let mut lights_taken_down: Vec<Vec<SegmentId>> = (self.lights_taken_down.iter())
            .filter(|(at, _)| *at == node)
            .map(|(_, roads)| roads.clone())
            .collect();
        lights_taken_down.sort();
        Kept {
            signs,
            lights: self.lights.get(&node).cloned(),
            lights_taken_down,
        }
    }

    /// Puts back the controls at `node` as `kept` gave them.
    pub fn keep(&mut self, node: NodeId, kept: &Kept) {
        self.lights.remove(&node);
        self.signs.retain(|&(at, _), _| at != node);
        for &(road, sign) in &kept.signs {
            self.signs.insert((node, road), sign);
        }
        if let Some(lights) = &kept.lights {
            self.lights.insert(node, lights.clone());
        }
        self.lights_taken_down.retain(|(at, _)| *at != node);
        (self.lights_taken_down)
            .extend((kept.lights_taken_down.iter()).map(|roads| (node, roads.clone())));
    }

    /// Takes down every control at `node`: its lights, and the signs on the
    /// roads into it. Remember removals just as for individual signs, but
    /// forget that the player took lights down, so that the junction gets
    /// back the lights it has by default.
    pub fn clear(&mut self, node: NodeId) {
        self.lights.remove(&node);
        self.lights_taken_down.retain(|(at, _)| *at != node);
        for (&(at, _), post) in &mut self.signs {
            if at == node {
                *post = Posted::Removed;
            }
        }
    }

    /// The phases of the lights at `node`, in the order they come: as the
    /// player set them out, or else worked out from the roads that meet
    /// there. Empty where no lights work.
    pub fn phases(&self, graph: &Graph, node: NodeId) -> Vec<Phase> {
        if !self.has_lights(graph, node) {
            return Vec::new();
        }
        let planned: Vec<(PhaseKey, Vec<SegmentId>, Vec<Movement>, f32)> =
            match self.by_hand(graph, node) {
                Some(by_hand) => (by_hand.iter())
                    .map(|(movements, green)| {
                        let mut roads: Vec<SegmentId> = movements
                            .iter()
                            .map(|m| graph.edge(m.entry).segment)
                            .collect();
                        roads.sort_by_key(|road| road.0);
                        roads.dedup();
                        let left_turns = !movements.is_empty()
                            && movements
                                .iter()
                                .all(|&m| junction::turns_left_or_back(graph, m));
                        let road =
                            (roads.first().copied()).unwrap_or_else(|| graph.segments_at(node)[0]);
                        let key = PhaseKey { road, left_turns };
                        (key, roads, movements.clone(), *green)
                    })
                    .collect(),
                None => {
                    let greens = &self.lights[&node].greens;
                    (plan(graph, node).into_iter())
                        .map(|(key, roads, movements, default)| {
                            let green = greens.get(&key).copied().unwrap_or(default);
                            (key, roads, movements, green)
                        })
                        .collect()
                }
            };
        let from = |m: Movement| {
            graph
                .segment(graph.edge(m.entry).segment)
                .direction_from(node)
        };
        planned
            .into_iter()
            .map(|(key, roads, movements, green)| {
                let mut clash = false;
                // A movement is permitted if it gives way to another on
                // green that it crosses; the rest are protected.
                let movements = movements
                    .iter()
                    .map(|&movement| {
                        let mut yields = false;
                        for &other in &movements {
                            if !junction::conflict(graph, movement, other) {
                                continue;
                            }
                            yields |= junction::gives_way(graph, movement, other);
                            let (a, b) = (graph.edge(movement.entry), graph.edge(other.entry));
                            clash |= a.segment != b.segment
                                && from(movement).dot(from(other)) >= OPPOSITE;
                        }
                        (movement, !yields)
                    })
                    .collect();
                Phase {
                    key,
                    roads,
                    movements,
                    green,
                    clash,
                }
            })
            .collect()
    }

    /// The lights at `node` as they are at `time`, if there are any.
    pub fn lights_now(&self, graph: &Graph, node: NodeId, time: f32) -> Option<LightsNow> {
        let phases = self.phases(graph, node);
        let cycle: f32 = phases.iter().map(Phase::length).sum();
        if cycle <= 0.0 {
            return None;
        }
        let mut into = (time - self.lights[&node].since).rem_euclid(cycle);
        let mut phase = 0;
        while phase + 1 < phases.len() && into >= phases[phase].length() {
            into -= phases[phase].length();
            phase += 1;
        }
        let green = phases[phase].green;
        let (stage, left) = if into < green {
            (Stage::Green, green - into)
        } else if into < green + AMBER {
            (Stage::Amber, green + AMBER - into)
        } else {
            (Stage::AllRed, phases[phase].length() - into)
        };
        Some(LightsNow {
            phases,
            phase,
            stage,
            left,
        })
    }

    /// A yield sign (B1) and a stop sign (B5) both give the road a standing
    /// of 1, below a road with no sign (2). The driver at a stop sign must
    /// also stop at the line before going on.
    /// A road with no sign where a priority road comes in counts as behind
    /// a yield sign, unless it is a priority road itself (art. 12.3.1(a)).
    pub(crate) fn standing(&self, graph: &Graph, entry: EdgeId) -> u8 {
        let lane = graph.edge(entry);
        let (node, road) = (lane.to, lane.segment);
        match self.sign(graph, node, road) {
            Some(_) => 1,
            None if self.gives_way_to_a_priority_road(graph, node, road) => 1,
            None => 2,
        }
    }

    /// Whether `road`, with no sign at `node`, gives way there as if it had
    /// a yield sign: it is no priority road, and a priority road leads
    /// there.
    /// Worked out on every step for each pair of drivers that meet, so it
    /// looks at the lanes there rather than gather the roads.
    pub fn gives_way_to_a_priority_road(
        &self,
        graph: &Graph,
        node: NodeId,
        road: SegmentId,
    ) -> bool {
        if self.priority.is_empty() || graph.motorway_at(node) || self.leads(graph, node, road) {
            return false;
        }
        let lanes = graph.in_edges(node).iter().chain(graph.out_edges(node));
        lanes
            .map(|&lane| graph.edge(lane).segment)
            .any(|other| other != road && self.leads(graph, node, other))
    }

    /// How much right of way a driver making `movement` has, before the
    /// rules of the road: a U-turn has the least, as it gives way to
    /// everyone whatever the signs (art. 12.4); then the standing of its
    /// road. The greater has right of way.
    pub(crate) fn right_of_way(&self, graph: &Graph, movement: Movement) -> (bool, u8) {
        let turns_back = junction::turns_back(graph, movement);
        (!turns_back, self.standing(graph, movement.entry))
    }

    /// Whether a driver making movement `a` gives way to one making
    /// movement `b`, by their `right_of_way` and then the rules of the
    /// road. As with `junction::gives_way`, meaningful only for two
    /// movements that conflict, and exactly one of the two gives way.
    pub fn gives_way(&self, graph: &Graph, a: Movement, b: Movement) -> bool {
        let (mine, theirs) = (self.right_of_way(graph, a), self.right_of_way(graph, b));
        if mine != theirs {
            return mine < theirs;
        }
        junction::gives_way(graph, a, b)
    }

    /// Carries the controls on roads that went over to roads that came in
    /// their place: one that ends at the same node, leaving it the same way,
    /// as where a road is cut in two. The mark of a priority road goes to
    /// the road in its place at each of its ends, so both pieces of a road
    /// cut in two keep it. So does the memory of lights the player took
    /// down. Those on the roads that went stay, for when the change is
    /// undone.
    pub fn carry(&mut self, graph: &Graph, dead: &[SegmentId], born: &[SegmentId]) {
        let in_place_of = |node: NodeId, old: SegmentId| -> Option<SegmentId> {
            let heading = graph.segment(old).direction_from(node);
            born.iter().copied().find(|&new| {
                let road = graph.segment(new);
                (road.from == node || road.to == node)
                    && road.direction_from(node).dot(heading) > 0.999
            })
        };
        let signs: Vec<_> = self
            .signs
            .iter()
            .filter(|((_, road), _)| dead.contains(road))
            .filter_map(|(&(node, road), &sign)| Some((node, in_place_of(node, road)?, sign)))
            .collect();
        for (node, road, sign) in signs {
            self.signs.entry((node, road)).or_insert(sign);
        }
        let marks: Vec<_> = (self.priority.iter())
            .filter(|(road, _)| dead.contains(road))
            .flat_map(|(&old, &mark)| {
                let ends = [graph.segment(old).from, graph.segment(old).to];
                ends.into_iter()
                    .filter_map(move |node| Some((in_place_of(node, old)?, mark)))
            })
            .collect();
        for (road, mark) in marks {
            self.priority.entry(road).or_insert(mark);
        }
        let taken_down: Vec<_> = (self.lights_taken_down.iter())
            .filter(|(_, roads)| roads.iter().any(|road| dead.contains(road)))
            .filter_map(|(node, roads)| {
                let mut new: Vec<SegmentId> = (roads.iter())
                    .map(|&road| match dead.contains(&road) {
                        true => in_place_of(*node, road),
                        false => Some(road),
                    })
                    .collect::<Option<_>>()?;
                new.sort();
                Some((*node, new))
            })
            .collect();
        self.lights_taken_down.extend(taken_down);
        for (&node, lights) in &mut self.lights {
            let greens: Vec<_> = lights
                .greens
                .iter()
                .filter(|(key, _)| dead.contains(&key.road))
                .filter_map(|(key, &green)| {
                    let road = in_place_of(node, key.road)?;
                    Some((PhaseKey { road, ..*key }, green))
                })
                .collect();
            for (key, green) in greens {
                lights.greens.entry(key).or_insert(green);
            }
        }
    }
}

/// The phases of lights at `node`: for each, its key, its roads, the
/// movements that have green, and how long the green lasts until the
/// player changes it. Roads that come in from opposite sides share a
/// phase, unless their traffic straight on crosses, as at a crossover; a
/// road with no road opposite has one of its own. Where one of
/// two opposite roads has more than one lane in, their left turns and
/// U-turns get a phase of their own first.
///
/// At a crossover the road whose traffic has just come over another
/// crossover goes second, half a cycle after the other road, and each
/// green is `CROSSOVER_GREEN`. So two crossovers lit together, as those of
/// a diverging diamond, give the road between them a green wave both
/// ways: the cars let through at one get to the other as it turns green
/// for them.
fn plan(graph: &Graph, node: NodeId) -> Vec<(PhaseKey, Vec<SegmentId>, Vec<Movement>, f32)> {
    // The lane by the kerb of each road in, in order round the node from
    // the east.
    let mut ways: Vec<EdgeId> = graph
        .in_edges(node)
        .iter()
        .copied()
        .filter(|&edge| graph.edge(edge).lane == 0)
        .collect();
    let heading =
        |way: EdgeId| -> Vec2 { graph.segment(graph.edge(way).segment).direction_from(node) };
    ways.sort_by(|&a, &b| {
        let angle = |way| {
            let at = heading(way);
            libm::atan2f(at.y, at.x).rem_euclid(TAU)
        };
        angle(a).total_cmp(&angle(b))
    });

    let mut grouped = vec![false; ways.len()];
    let mut groups: Vec<Vec<EdgeId>> = Vec::new();
    for at in 0..ways.len() {
        if grouped[at] {
            continue;
        }
        grouped[at] = true;
        let opposite = (at + 1..ways.len())
            .filter(|&other| !grouped[other])
            .map(|other| (other, heading(ways[at]).dot(heading(ways[other]))))
            .filter(|&(_, cosine)| cosine < OPPOSITE)
            .filter(|&(other, _)| !junction::ahead_crosses(graph, ways[at], ways[other]))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let mut group = vec![ways[at]];
        if let Some((other, _)) = opposite {
            grouped[other] = true;
            group.push(ways[other]);
        }
        groups.push(group);
    }
    let crossover = junction::is_crossover(graph, node);
    let over = |group: &[EdgeId]| {
        junction::over_another_crossover(graph, node, graph.edge(group[0]).segment).is_some()
    };
    if crossover && groups.len() == 2 && over(&groups[0]) && !over(&groups[1]) {
        groups.swap(0, 1);
    }
    let green = if crossover { CROSSOVER_GREEN } else { GREEN };

    let mut phases = Vec::new();
    for group in groups {
        let movements: Vec<Movement> = group
            .iter()
            .flat_map(|&way| graph.lanes_beside(way))
            .flat_map(|&entry| {
                graph.turns(entry).iter().map(move |turn| Movement {
                    entry,
                    exit: turn.exit,
                })
            })
            .collect();
        let roads: Vec<SegmentId> = group.iter().map(|&way| graph.edge(way).segment).collect();
        // U-turns go with the left turns, giving way to all they cross
        // (art. 12.4), but get no phase of their own.
        let lefts: Vec<Movement> = movements
            .iter()
            .copied()
            .filter(|m| junction::turns_left_or_back(graph, *m))
            .collect();
        let turns_left = (lefts.iter()).any(|m| !junction::turns_back(graph, *m));
        let wide = group.iter().any(|&way| graph.lanes_beside(way).len() > 1);
        let key = |left_turns| PhaseKey {
            road: roads[0],
            left_turns,
        };
        if group.len() == 2 && wide && turns_left {
            phases.push((key(true), roads.clone(), lefts, LEFT_GREEN));
        }
        phases.push((key(false), roads, movements, green));
    }
    phases
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::Lanes;
    use crate::lanes::{Arrows, Turning, turning};
    use crate::maps;
    use crate::testing::{EAST, NORTH, SOUTH, WEST, crossroads, straight};

    /// Directions out of a crossroads, with y down.
    const CROSS: [(f32, f32); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];

    /// A junction in the middle of roads that run 200 m out to each of
    /// `arms`, directions with y down, with `lanes` each in turn. With
    /// `inward`, a one-way road runs into the middle.
    fn junction(arms: &[(f32, f32)], lanes: &[Lanes], inward: bool) -> (Graph, NodeId) {
        let mut graph = Graph::new();
        let middle = graph.add_node(0.0, 0.0);
        for (&(x, y), &lanes) in arms.iter().zip(lanes.iter().cycle()) {
            let end = graph.add_node(x * 200.0, y * 200.0);
            let (from, to) = if inward { (end, middle) } else { (middle, end) };
            straight(&mut graph, from, to, lanes);
        }
        (graph, middle)
    }

    /// A crossroads of roads with `lanes`, and its middle.
    fn wide_crossroads(lanes: Lanes) -> (Graph, NodeId) {
        junction(&CROSS, &[lanes], true)
    }

    fn lit(graph: &Graph, node: NodeId) -> Controls {
        let mut controls = Controls::default();
        controls.set_lights(graph, node, true, 0.0);
        assert!(controls.has_lights(graph, node));
        controls
    }

    /// Panics unless every movement at `node` has green in some phase, no
    /// two protected movements of a phase conflict, and no phase warns of
    /// a clash.
    fn assert_phases_safe(graph: &Graph, controls: &Controls, node: NodeId) {
        let phases = controls.phases(graph, node);
        assert!(!phases.is_empty());
        for phase in &phases {
            assert!(!phase.clash, "{phase:?} clashes at {node:?}");
            for &(a, a_protected) in &phase.movements {
                for &(b, b_protected) in &phase.movements {
                    assert!(
                        !(a_protected && b_protected && junction::conflict(graph, a, b)),
                        "{a:?} and {b:?} both protected at {node:?}"
                    );
                }
            }
        }
        for &entry in graph.in_edges(node) {
            for turn in graph.turns(entry) {
                let movement = Movement {
                    entry,
                    exit: turn.exit,
                };
                assert!(
                    phases
                        .iter()
                        .any(|phase| phase.movements.iter().any(|(m, _)| *m == movement)),
                    "{movement:?} never has green"
                );
            }
        }
    }

    #[test]
    fn lights_never_give_green_to_conflicting_protected_movements() {
        let graph = maps::demo();
        let mut checked = 0;
        for node in graph.live_nodes() {
            if graph.segments_at(node).len() >= FEWEST_FOR_LIGHTS {
                assert_phases_safe(&graph, &lit(&graph, node), node);
                checked += 1;
            }
        }
        assert!(checked > 5, "only {checked} junctions");
        for lanes in [Lanes::two_way(1), Lanes::two_way(2), Lanes::two_way(3)] {
            let (graph, middle) = wide_crossroads(lanes);
            assert_phases_safe(&graph, &lit(&graph, middle), middle);
        }
    }

    #[test]
    fn opposite_roads_share_a_phase_and_wide_ones_get_a_left_turn_phase() {
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[0]).to;
        let phases = lit(&c.graph, middle).phases(&c.graph, middle);
        assert_eq!(phases.len(), 2);
        let has =
            |phase: &Phase, m: Movement| phase.movements.iter().find(|(x, _)| *x == m).map(|x| x.1);
        let east_west = phases
            .iter()
            .find(|phase| has(phase, c.go(WEST, EAST)).is_some())
            .unwrap();
        assert_eq!(has(east_west, c.go(WEST, EAST)), Some(true));
        assert_eq!(has(east_west, c.go(EAST, WEST)), Some(true));
        // The left turn waits for oncoming traffic.
        assert_eq!(has(east_west, c.go(WEST, NORTH)), Some(false));
        assert_eq!(has(east_west, c.go(SOUTH, NORTH)), None);

        let (graph, middle) = wide_crossroads(Lanes::two_way(2));
        let phases = lit(&graph, middle).phases(&graph, middle);
        assert_eq!(phases.len(), 4);
        let lefts = phases.iter().filter(|phase| phase.key.left_turns).count();
        assert_eq!(lefts, 2);
        for phase in phases.iter().filter(|phase| phase.key.left_turns) {
            assert!(
                (phase.movements.iter())
                    .all(|&(m, protected)| protected && junction::turns_left_or_back(&graph, m))
            );
        }
    }

    #[test]
    fn a_main_road_keeps_one_phase_where_a_side_road_leaves_at_a_shallow_angle() {
        // A two-way main road from west to east, and a two-way side road
        // that leaves the middle at 22 degrees, to the right or the left.
        for side in [1.0, -1.0] {
            let mut graph = Graph::new();
            let [middle, west, east, branch] = [
                (0.0, 0.0),
                (-200.0, 0.0),
                (200.0, 0.0),
                (185.4, side * 74.9),
            ]
            .map(|(x, y)| graph.add_node(x, y));
            let street = Lanes::two_way(1);
            let main = [west, east].map(|end| straight(&mut graph, end, middle, street));
            straight(&mut graph, middle, branch, street);
            let road = |lanes: &(Vec<EdgeId>, Vec<EdgeId>)| graph.edge(lanes.0[0]).segment;
            let phases = lit(&graph, middle).phases(&graph, middle);
            let sorted = |mut roads: Vec<SegmentId>| {
                roads.sort();
                roads
            };
            let roads: Vec<_> = phases.iter().map(|p| sorted(p.roads.clone())).collect();
            let both = sorted(main.each_ref().map(road).to_vec());
            assert!(roads.contains(&both), "side {side}: {roads:?}");
            assert_eq!(roads.len(), 2, "side {side}");
        }
    }

    #[test]
    fn only_lights_that_were_up_at_a_crossover_are_remembered_as_taken_down() {
        let (graph, node, _) = crate::testing::crossover(40.0, Lanes::one_way(1));
        let mut controls = Controls::default();
        controls.set_lights(&graph, node, false, 0.0);
        assert!(!controls.lights_taken_down(&graph, node));
        controls.set_lights(&graph, node, true, 0.0);
        controls.set_lights(&graph, node, false, 0.0);
        assert!(controls.lights_taken_down(&graph, node));
        assert!(!controls.has_lights(&graph, node));
        // An ordinary junction has no lights by default: nothing to
        // remember.
        let (graph, node) = wide_crossroads(Lanes::two_way(1));
        let mut controls = lit(&graph, node);
        controls.set_lights(&graph, node, false, 0.0);
        assert!(!controls.lights_taken_down(&graph, node));
    }

    #[test]
    fn each_carriageway_of_a_crossover_has_a_phase_of_its_own() {
        // The ways straight on cross, so the two never share a green,
        // however nearly head-on they meet.
        for lanes in [Lanes::one_way(1), Lanes::one_way(2)] {
            for degrees in [20.0, 30.0, 36.0, 45.0, 58.0] {
                let (graph, node, _) = crate::testing::crossover(degrees, lanes);
                let controls = lit(&graph, node);
                assert_phases_safe(&graph, &controls, node);
                let phases = controls.phases(&graph, node);
                let case = format!("{degrees} degrees, {lanes:?}");
                assert_eq!(phases.len(), 2, "{case}");
                for phase in &phases {
                    assert_eq!(phase.roads.len(), 1, "{case}");
                    assert!(phase.movements.iter().all(|&(_, protected)| protected));
                }
            }
        }
    }

    #[test]
    fn a_u_turn_goes_on_the_protected_green_of_the_left_turns_from_its_road() {
        let (graph, middle) = wide_crossroads(Lanes::two_way(2));
        let phases = lit(&graph, middle).phases(&graph, middle);
        let u_turns = (phases.iter())
            .filter(|phase| phase.key.left_turns)
            .flat_map(|phase| &phase.movements)
            .filter(|&&(m, protected)| protected && junction::turns_back(&graph, m));
        assert_eq!(u_turns.count(), 4);
    }

    #[test]
    fn lights_follow_the_arrows_painted_on_the_lanes() {
        let (mut graph, middle) = wide_crossroads(Lanes::two_way(2));
        // The lanes in from the east and the west only go on, or right from
        // the kerb.
        let across: Vec<EdgeId> = (graph.in_edges(middle).iter().copied())
            .filter(|&lane| {
                let from = graph
                    .segment(graph.edge(lane).segment)
                    .direction_from(middle);
                from.x.abs() > 0.5
            })
            .collect();
        assert_eq!(across.len(), 4);
        for &lane in &across {
            let kerb = graph.edge(lane).lane == 0;
            let arrows = if kerb {
                Arrows::AHEAD | Arrows::RIGHT
            } else {
                Arrows::AHEAD
            };
            graph.set_arrows(lane, Some(arrows));
        }
        let controls = lit(&graph, middle);
        assert_phases_safe(&graph, &controls, middle);
        let phases = controls.phases(&graph, middle);
        // Only the roads from the north and south still have a phase for
        // their left turns.
        assert_eq!(phases.len(), 3);
        assert_eq!(phases.iter().filter(|p| p.key.left_turns).count(), 1);
        for phase in &phases {
            for &(m, _) in &phase.movements {
                assert!(
                    !(across.contains(&m.entry)
                        && turning(&graph, m.entry, m.exit) == Turning::Left),
                    "{m:?} turns left from a lane painted ahead"
                );
            }
        }
    }

    #[test]
    fn lights_cycle_through_green_amber_and_red() {
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[0]).to;
        let mut controls = lit(&c.graph, middle);
        let key = controls.phases(&c.graph, middle)[0].key;
        controls.set_green(middle, key, 20.0);
        let first = controls.phases(&c.graph, middle)[0]
            .movements
            .iter()
            .find(|(_, protected)| *protected)
            .unwrap()
            .0;
        let signal = |time| {
            controls
                .lights_now(&c.graph, middle, time)
                .unwrap()
                .signal(first)
        };
        assert_eq!(signal(0.0), Signal::Green { protected: true });
        assert_eq!(signal(19.9), Signal::Green { protected: true });
        assert_eq!(signal(21.0), Signal::Amber);
        assert_eq!(signal(24.0), Signal::Red);
        assert_eq!(signal(30.0), Signal::Red);
        let cycle = 20.0 + GREEN + 2.0 * (AMBER + ALL_RED);
        assert_eq!(signal(cycle + 1.0), Signal::Green { protected: true });
        // Greens stay within limits.
        controls.set_green(middle, key, 1000.0);
        assert_eq!(controls.phases(&c.graph, middle)[0].green, MOST_GREEN);
    }

    #[test]
    fn a_sign_makes_its_road_give_way() {
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[0]).to;
        let road = |k: usize| c.graph.edge(c.into[k]).segment;
        let (eastbound, northbound) = (c.go(WEST, EAST), c.go(SOUTH, NORTH));
        let mut controls = Controls::default();
        // Driving east gives way to traffic from the right, from the south.
        assert!(controls.gives_way(&c.graph, eastbound, northbound));
        controls.set_sign(middle, road(SOUTH), Some(Sign::Yield));
        assert!(!controls.gives_way(&c.graph, eastbound, northbound));
        assert!(controls.gives_way(&c.graph, northbound, eastbound));
        // With signs on both roads, the driver on the right goes first
        // whichever driver had to stop.
        for (west, south) in [
            (Sign::Stop, Sign::Yield),
            (Sign::Yield, Sign::Stop),
            (Sign::Yield, Sign::Yield),
            (Sign::Stop, Sign::Stop),
        ] {
            controls.set_sign(middle, road(WEST), Some(west));
            controls.set_sign(middle, road(SOUTH), Some(south));
            assert!(controls.gives_way(&c.graph, eastbound, northbound));
            assert!(!controls.gives_way(&c.graph, northbound, eastbound));
        }
        controls.set_sign(middle, road(SOUTH), None);
        controls.set_sign(middle, road(WEST), None);
        assert_eq!(controls.signs(&c.graph).count(), 0);
    }

    /// A crossroads of equal roads with the road from west to east marked
    /// as a priority road (B9, art. 67.3), and its middle.
    fn priority_crossroads() -> (crate::testing::Crossroads, NodeId, Controls) {
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[0]).to;
        let mut controls = Controls::default();
        for arm in [WEST, EAST] {
            controls.set_priority(c.graph.edge(c.into[arm]).segment, Some(true));
        }
        (c, middle, controls)
    }

    #[test]
    fn side_roads_give_way_to_a_priority_road() {
        // Art. 12.3.1(a): the side roads of a priority road count as having
        // a yield sign, so the driver from the south, on the right of the
        // one going east, gives way all the same.
        let (c, _, controls) = priority_crossroads();
        assert!(controls.gives_way(&c.graph, c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        assert!(!controls.gives_way(&c.graph, c.go(WEST, EAST), c.go(SOUTH, NORTH)));
        assert!(controls.gives_way(&c.graph, c.go(NORTH, SOUTH), c.go(EAST, WEST)));
        // On the priority road, a left turn still waits for oncoming
        // traffic.
        assert!(controls.gives_way(&c.graph, c.go(WEST, NORTH), c.go(EAST, WEST)));
        // Taken off, the mark counts for nothing.
        let mut controls = controls;
        controls.set_priority(c.graph.edge(c.into[WEST]).segment, Some(false));
        controls.set_priority(c.graph.edge(c.into[EAST]).segment, Some(false));
        assert!(controls.gives_way(&c.graph, c.go(WEST, EAST), c.go(SOUTH, NORTH)));
    }

    #[test]
    fn a_stop_sign_and_an_implied_yield_have_equal_standing() {
        let (c, middle, mut controls) = priority_crossroads();
        let south = c.graph.edge(c.into[SOUTH]).segment;
        controls.set_sign(middle, south, Some(Sign::Stop));
        assert_eq!(controls.sign(&c.graph, middle, south), Some(Sign::Stop));
        assert!(controls.gives_way(&c.graph, c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        assert!(!controls.gives_way(&c.graph, c.go(SOUTH, NORTH), c.go(NORTH, EAST)));
        assert!(controls.gives_way(&c.graph, c.go(NORTH, EAST), c.go(SOUTH, NORTH)));
    }

    #[test]
    fn two_priority_roads_that_meet_give_way_to_the_right() {
        let (c, _, mut controls) = priority_crossroads();
        controls.set_priority(c.graph.edge(c.into[SOUTH]).segment, Some(true));
        assert!(controls.gives_way(&c.graph, c.go(WEST, EAST), c.go(SOUTH, NORTH)));
        assert!(!controls.gives_way(&c.graph, c.go(SOUTH, NORTH), c.go(WEST, EAST)));
        // The road from the north, with no mark, still gives way to both.
        assert!(controls.gives_way(&c.graph, c.go(NORTH, SOUTH), c.go(WEST, EAST)));
    }

    #[test]
    fn lights_and_a_sign_on_the_priority_road_cancel_its_mark() {
        // Art. 6.3: working lights cancel priority signs.
        let (c, middle, mut controls) = priority_crossroads();
        controls.set_lights(&c.graph, middle, true, 0.0);
        assert_eq!(controls.standing(&c.graph, c.into[SOUTH]), 2);
        // A sign on the priority road itself: it has no priority there.
        let (c, middle, mut controls) = priority_crossroads();
        for arm in [WEST, EAST] {
            let road = c.graph.edge(c.into[arm]).segment;
            controls.set_sign(middle, road, Some(Sign::Yield));
        }
        assert_eq!(controls.standing(&c.graph, c.into[SOUTH]), 2);
    }

    #[test]
    fn a_u_turn_gives_way_even_to_a_road_with_a_sign() {
        // Art. 12.4: the manoeuvre rule is the more specific one, so a
        // driver turning back on the main road still gives way to one
        // coming out of a side road with a yield or stop sign.
        let c = crossroads([10.0; 4]);
        let middle = c.graph.edge(c.into[0]).to;
        let south = c.graph.edge(c.into[SOUTH]).segment;
        let (u_turn, left_turn) = (c.go(WEST, WEST), c.go(SOUTH, WEST));
        for sign in [Sign::Yield, Sign::Stop] {
            let mut controls = Controls::default();
            controls.set_sign(middle, south, Some(sign));
            assert!(controls.gives_way(&c.graph, u_turn, left_turn), "{sign:?}");
            assert!(!controls.gives_way(&c.graph, left_turn, u_turn), "{sign:?}");
        }
    }

    #[test]
    fn worked_out_phases_never_warn_of_a_clash() {
        let street = Lanes::two_way(1);
        let avenue = Lanes::two_way(2);
        let boulevard = Lanes::two_way(3);
        let one_way = Lanes::one_way(2);
        let tee = [(1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)];
        // A main road bent at the junction, a side road at a slant, and a
        // fork.
        let bent = [(1.0, 0.0), (-0.9, 0.45), (0.2, -1.0)];
        let slant = [(1.0, 0.0), (-1.0, 0.0), (0.6, -0.8)];
        let fork = [(1.0, 0.0), (-0.8, 0.6), (-0.8, -0.6)];
        let mixes: [&[Lanes]; 5] = [
            &[street],
            &[avenue],
            &[boulevard],
            &[avenue, avenue, street],
            &[boulevard, street],
        ];
        for arms in [&tee[..], &CROSS[..], &bent[..], &slant[..], &fork[..]] {
            for lanes in mixes {
                for inward in [true, false] {
                    let (graph, middle) = junction(arms, lanes, inward);
                    assert_phases_safe(&graph, &lit(&graph, middle), middle);
                }
            }
            // One-way roads in, and one out to the south-east.
            let (mut graph, middle) = junction(arms, &[one_way], true);
            let end = graph.add_node(140.0, 140.0);
            straight(&mut graph, middle, end, one_way);
            assert_phases_safe(&graph, &lit(&graph, middle), middle);
        }

        // Painted lanes: the kerb lane of every road in turns right only,
        // the others go ahead or left.
        for arms in [&tee[..], &CROSS[..]] {
            let (mut graph, middle) = junction(arms, &[avenue], true);
            for lane in graph.in_edges(middle).to_vec() {
                let arrows = match graph.edge(lane).lane {
                    0 => Arrows::RIGHT,
                    _ => Arrows::AHEAD | Arrows::LEFT,
                };
                graph.set_arrows(lane, Some(arrows));
            }
            assert_phases_safe(&graph, &lit(&graph, middle), middle);
        }

        let graph = maps::hamlet_with_lanes();
        for node in graph
            .live_nodes()
            .filter(|&node| can_have_lights(&graph, node))
        {
            assert_phases_safe(&graph, &lit(&graph, node), node);
        }
    }
}
