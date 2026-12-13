//! What drivers remember and how they choose a route.

use super::{Choice, Delay, LEARNING, Mind, Thinking, UNFAMILIAR, WORTH_CHANGING, hold_up};
use crate::graph::{EdgeId, Graph};
use crate::route::{Door, Search, Way, way_along, way_between};
use crate::vehicle::VehicleClass;
use crate::world::Arrival;
use hecs::Entity;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};

type End = (crate::graph::SegmentId, u32);

#[derive(Default)]
pub(super) struct Routing {
    through: bool,
    search: Search,
    costs: Vec<Cell<Option<f32>>>,
    empty: HashMap<(End, End), f32>,
}

impl Routing {
    pub(super) fn roads_changed(&mut self) {
        self.empty.clear();
    }

    pub(super) fn empty_time(&mut self, graph: &Graph, from: Door, to: Door) -> Option<f32> {
        // A building can move along the same street without a road edit.
        let key = |door: Door| (door.segment, door.along.to_bits());
        let pair = (key(from), key(to));
        if let Some(&time) = self.empty.get(&pair) {
            return Some(time);
        }
        let (way, time) = self
            .search
            .between(graph, from, to, |edge| graph.free_flow_time(edge))?;
        // Gate traffic starts and finishes at road speed.
        let time = if self.through {
            time
        } else {
            way.free_drive_time(graph, VehicleClass::Car)
        };
        // Bound memory even in a town that runs for days without an edit.
        if self.empty.len() >= 32768 {
            self.empty.clear();
        }
        self.empty.insert(pair, time);
        Some(time)
    }
}

impl Mind {
    /// Forgets the trips between two buildings both ways: the way they
    /// usually take and how long it takes.
    pub(super) fn forget_trips(&mut self, a: Entity, b: Entity) {
        for trip in [(a, b), (b, a)] {
            self.habits.remove(&trip);
            self.took.remove(&trip);
        }
    }
}

impl<Trip: Copy + Eq + std::hash::Hash> Mind<Trip> {
    /// How long a lane takes at step `now`, as far as this person can tell.
    pub(super) fn felt(&self, graph: &Graph, edge: EdgeId, now: u64) -> f32 {
        let empty = graph.free_flow_time(edge);
        match self.delays.get(&edge) {
            Some(delay) => empty + delay.at(now),
            None => empty * UNFAMILIAR,
        }
    }

    /// How long the quickest drive from one door to another would take at
    /// step `now`, as far as this person can tell, s. `None` if there is no
    /// way.
    pub(super) fn drive_time(&self, graph: &Graph, from: Door, to: Door, now: u64) -> Option<f32> {
        way_between(graph, from, to, |edge| self.felt(graph, edge, now)).map(|(_, time)| time)
    }

    /// The way this person would take from one door to another at step
    /// `now`, reacting immediately to live lane delays as well as remembered
    /// delays. `None` if there is no way.
    pub(super) fn choose_live(
        &self,
        graph: &Graph,
        ends: (Door, Door),
        routing: &mut Routing,
        trip: Trip,
        now: u64,
        live_delay: impl Fn(EdgeId) -> f32,
    ) -> Option<(Way, Thinking)> {
        let (from, to) = ends;
        let empty_roads = routing.empty_time(graph, from, to)?;
        routing.costs.clear();
        routing.costs.resize_with(graph.edge_count(), Cell::default);
        let felt = |edge: EdgeId| {
            let cost = &routing.costs[edge.0 as usize];
            if let Some(value) = cost.get() {
                return value;
            }
            let empty = graph.free_flow_time(edge);
            let live = live_delay(edge);
            let remembered = self.delays.get(&edge).map_or(0.0, |delay| delay.at(now));
            let value = empty + live.max(remembered * 0.5);
            cost.set(Some(value));
            value
        };
        let (best, best_time) = routing.search.between(graph, from, to, felt)?;
        let habit = self.habits.get(&trip);
        let usual = habit.and_then(|edges| way_along(graph, from, to, edges));
        let (way, choice) = match (habit, usual) {
            (None, _) => (best, Choice::New),
            (Some(_), None) => (best, Choice::Rerouted),
            (Some(_), Some(usual)) if usual.edges == best.edges => (usual, Choice::Usual),
            (Some(_), Some(usual)) => {
                let usual_time = usual.time(graph, felt);
                let saving = usual_time - best_time;
                if saving > WORTH_CHANGING * usual_time {
                    (best, Choice::Changed(saving))
                } else {
                    (usual, Choice::UsualAnyway(saving))
                }
            }
        };
        let known = way
            .edges
            .iter()
            .filter(|edge| self.delays.contains_key(edge))
            .count();
        let thinking = Thinking {
            choice,
            expected: way.time(graph, felt).max(empty_roads),
            empty_roads,
            known: known as u32,
            roads: way.edges.len() as u32,
        };
        Some((way, thinking))
    }

    /// Gate traffic has no driveway at either end of the trip.
    pub(super) fn choose_through(
        &self,
        graph: &Graph,
        from: Door,
        to: Door,
        trip: Trip,
        now: u64,
    ) -> Option<(Way, Thinking)> {
        self.choose_live(
            graph,
            (from, to),
            &mut Routing {
                through: true,
                ..Routing::default()
            },
            trip,
            now,
            |_| 0.0,
        )
    }

    /// Takes in what a trip that finished at step `now` showed of the roads.
    pub(super) fn learn(&mut self, graph: &Graph, trip: Trip, arrival: &Arrival, now: u64) {
        for leg in &arrival.legs {
            let delay = hold_up(graph, leg);
            // What was known counts for as much as is left of it by now.
            let seconds = match self.delays.get(&leg.edge).map(|known| known.at(now)) {
                Some(known) => known + LEARNING * (delay - known),
                None => delay,
            };
            let learnt = now;
            self.delays.insert(leg.edge, Delay { seconds, learnt });
        }
        self.took
            .entry(trip)
            .and_modify(|took| *took += 0.5 * (arrival.travel_time - *took))
            .or_insert(arrival.travel_time);
    }

    /// Hands on what this person knew of lanes that were taken away to the
    /// lanes in their place, `in_place` as `Graph::lanes_in_place_of` gives
    /// them, so that a road rebuilt or split is not a road they never drove.
    /// What they learnt since of a lane in place counts over it.
    pub(super) fn hand_on(&mut self, in_place: &BTreeMap<EdgeId, Vec<EdgeId>>) {
        for (old, lanes) in in_place {
            let Some(&delay) = self.delays.get(old) else {
                continue;
            };
            for lane in lanes {
                let newer =
                    (self.delays.get(lane)).is_some_and(|known| known.learnt >= delay.learnt);
                if !newer {
                    self.delays.insert(*lane, delay);
                }
            }
        }
        for edges in self.habits.values_mut() {
            if edges.iter().any(|edge| in_place.contains_key(edge)) {
                *edges = (edges.iter())
                    .flat_map(|edge| in_place.get(edge).cloned().unwrap_or_else(|| vec![*edge]))
                    .collect();
            }
        }
    }

    /// Whether this person has driven any of `lanes`.
    pub(super) fn has_driven(&self, lanes: &[EdgeId]) -> bool {
        lanes.iter().any(|lane| self.delays.contains_key(lane))
    }

    /// Whether any of `lanes` is on a way this person usually takes.
    pub(super) fn usually_takes(&self, lanes: &[EdgeId]) -> bool {
        (self.habits.values().flatten()).any(|edge| lanes.contains(edge))
    }
}
