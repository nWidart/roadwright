//! Routes between the doors in one town survey. A road may let drivers
//! out one way and in the other, so keep its two directions separate.

use super::{Door, Graph, SHORTEST_DRIVE};
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct Access {
    all: bool,
    words: usize,
    outward: Vec<u64>,
    counts: Vec<usize>,
}

impl Access {
    pub fn can(&self, from: usize, to: usize) -> bool {
        self.all || self.outward[from * self.words + to / 64] & (1 << (to % 64)) != 0
    }

    pub fn round_trips(&self, from: usize) -> usize {
        self.counts[from]
    }

    pub fn new(graph: &Graph, doors: &[Door]) -> Self {
        if doors.len() <= 1 {
            return Self {
                words: 1,
                outward: vec![0],
                counts: vec![0],
                all: false,
            };
        }
        let turns = Turns::new(graph);
        // A lane on a loop shared by every street proves every round trip
        // without allocating a table of every pair of doors.
        let first = doors[0].segment;
        if graph.segment_is_live(first)
            && graph.segment(first).ways().any(|lane| {
                let group = turns.group[lane.0 as usize];
                turns.groups[group].len() > 1
                    && doors.iter().all(|door| {
                        graph.segment_is_live(door.segment)
                            && graph
                                .segment(door.segment)
                                .ways()
                                .any(|way| turns.group[way.0 as usize] == group)
                    })
            })
        {
            return Self {
                all: true,
                counts: vec![doors.len(); doors.len()],
                ..Self::default()
            };
        }
        let words = doors.len().div_ceil(64);
        let mut outward = vec![0u64; doors.len() * words];
        let mut inward = vec![0u64; outward.len()];
        let mut counts = vec![0; doors.len()];
        let mut streets = HashMap::<_, Vec<usize>>::new();
        for (i, door) in doors.iter().enumerate() {
            if graph.segment_is_live(door.segment) {
                streets.entry(door.segment).or_default().push(i);
            }
        }

        // Follow routes to and from 64 doors at once. One bit per door,
        // even when a building can be reached from both directions.
        let mut destinations = vec![0u64; turns.groups.len()];
        let mut origins = destinations.clone();
        for (word, block) in doors.chunks(64).enumerate() {
            destinations.fill(0);
            origins.fill(0);
            for (offset, door) in block.iter().enumerate() {
                if graph.segment_is_live(door.segment) {
                    for lane in graph.segment(door.segment).ways() {
                        let group = turns.group[lane.0 as usize];
                        destinations[group] |= 1 << offset;
                        origins[group] |= 1 << offset;
                    }
                }
            }
            turns.follow(&mut destinations, &mut origins);
            for (&street, sites) in &streets {
                // Start after the first turn. A direct, partial drive
                // on this street depends on the order of its doors.
                let (mut out, mut back) = (0, 0);
                for lane in graph.segment(street).ways() {
                    let edge = lane.0 as usize;
                    for &next in &turns.next[edge] {
                        out |= destinations[turns.group[next]];
                    }
                    for &prev in &turns.prev[edge] {
                        back |= origins[turns.group[prev]];
                    }
                }
                for &i in sites {
                    outward[i * words + word] = out;
                    inward[i * words + word] = back;
                }
            }
        }
        for (street, sites) in streets {
            for &i in &sites {
                for &j in &sites {
                    let word = &mut outward[i * words + j / 64];
                    let bit = 1 << (j % 64);
                    if *word & bit == 0
                        && graph.segment(street).ways().any(|lane| {
                            doors[j].on(graph, lane) >= doors[i].on(graph, lane) + SHORTEST_DRIVE
                        })
                    {
                        *word |= bit;
                        inward[j * words + i / 64] |= 1 << (i % 64);
                    }
                }
                // A home on a live road counts itself even without a loop.
                let range = i * words..(i + 1) * words;
                counts[i] = outward[range.clone()]
                    .iter()
                    .zip(&inward[range])
                    .map(|(a, b)| (a & b).count_ones() as usize)
                    .sum::<usize>()
                    + usize::from(outward[i * words + i / 64] & (1 << (i % 64)) == 0);
            }
        }
        Self {
            all: false,
            words,
            outward,
            counts,
        }
    }
}

/// Strongly connected groups of lanes, in travel order. Built from the
/// turns allowed right now. No junction data survives the survey.
struct Turns {
    next: Vec<Vec<usize>>,
    prev: Vec<Vec<usize>>,
    group: Vec<usize>,
    groups: Vec<Vec<usize>>,
}

impl Turns {
    fn new(graph: &Graph) -> Self {
        let mut next = vec![Vec::new(); graph.edge_count()];
        let mut prev = next.clone();
        let ways = graph
            .live_segments()
            .flat_map(|id| graph.segment(id).ways());
        let mut starts = Vec::new();
        for lane in ways {
            let i = lane.0 as usize;
            starts.push(i);
            for &exit in graph.out_edges(graph.edge(lane).to) {
                if graph.edge(exit).lane == 0 && graph.leads_to(lane, exit) {
                    let j = exit.0 as usize;
                    next[i].push(j);
                    prev[j].push(i);
                }
            }
        }

        // Kosaraju's two walks use a stack so a long street can't exhaust
        // the browser's call stack.
        let mut seen = vec![false; next.len()];
        let mut order = Vec::new();
        let mut visit = Vec::new();
        for start in starts {
            visit.push((start, false));
            while let Some((at, leaving)) = visit.pop() {
                if leaving {
                    order.push(at);
                } else if !seen[at] {
                    seen[at] = true;
                    visit.push((at, true));
                    visit.extend(next[at].iter().map(|&id| (id, false)));
                }
            }
        }
        let mut group = vec![usize::MAX; next.len()];
        let mut groups = Vec::new();
        let mut stack = Vec::new();
        for start in order.into_iter().rev() {
            if group[start] != usize::MAX {
                continue;
            }
            let mut members = Vec::new();
            stack.push(start);
            while let Some(at) = stack.pop() {
                if group[at] == usize::MAX {
                    group[at] = groups.len();
                    members.push(at);
                    stack.extend(&prev[at]);
                }
            }
            groups.push(members);
        }
        Self {
            next,
            prev,
            group,
            groups,
        }
    }

    fn follow(&self, destinations: &mut [u64], origins: &mut [u64]) {
        for (i, lanes) in self.groups.iter().enumerate() {
            for &lane in lanes {
                for &next in &self.next[lane] {
                    origins[self.group[next]] |= origins[i];
                }
            }
        }
        for (i, lanes) in self.groups.iter().enumerate().rev() {
            for &lane in lanes {
                for &next in &self.next[lane] {
                    destinations[i] |= destinations[self.group[next]];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::Reach;

    fn compare(graph: &Graph, doors: &[Door]) {
        let access = Access::new(graph, doors);
        for (i, &from) in doors.iter().enumerate() {
            let reach = graph
                .segment_is_live(from.segment)
                .then(|| Reach::from(graph, from.segment));
            let mut count = 0;
            for (j, &to) in doors.iter().enumerate() {
                let can = reach.as_ref().is_some_and(|r| r.allows(graph, from, to));
                assert_eq!(access.can(i, j), can, "{from:?} to {to:?}");
                if can && Reach::from(graph, to.segment).allows(graph, to, from)
                    || i == j && reach.is_some()
                {
                    count += 1;
                }
            }
            assert_eq!(access.round_trips(i), count);
        }
    }

    #[test]
    fn one_way_loop_has_every_round_trip_until_a_road_is_removed() {
        let mut graph = Graph::new();
        let a = graph.add_node(0., 0.);
        let b = graph.add_node(300., 0.);
        let c = graph.add_node(150., 300.);
        let roads = [(a, b), (b, c), (c, a)].map(|(from, to)| graph.add_edge(from, to, 10.));
        let doors = roads.map(|id| Door {
            segment: graph.edge(id).segment,
            along: 40.,
        });
        compare(&graph, &doors);
        let full = Access::new(&graph, &doors);
        assert_eq!(full.round_trips(0), 3);
        assert!(full.outward.is_empty());
        graph.remove_segment(doors[2].segment);
        compare(&graph, &doors);
        assert_eq!(Access::new(&graph, &doors).round_trips(0), 1);
    }

    #[test]
    fn surveys_match_independent_searches_across_turns_and_separate_streets() {
        let mut roads = crate::testing::crossroads([14.0; 4]);
        let node = roads.graph.edge(roads.into[0]).to;
        let graph = &mut roads.graph;
        let a = graph.add_node(500., 0.);
        let b = graph.add_node(800., 0.);
        let c = graph.add_node(1100., 0.);
        let one_way = graph.add_edge(a, b, 10.);
        graph.add_road(b, c, 10.);
        let mut doors: Vec<_> = graph
            .live_segments()
            .flat_map(|segment| [10., 10.5, 11., 60.].map(|along| Door { segment, along }))
            .collect();
        doors.resize(130, doors[0]);
        for links in [
            None,
            Some(vec![(roads.into[1], roads.out[2])]),
            Some(vec![]),
            None,
        ] {
            graph.set_connections(node, links);
            compare(graph, &doors);
        }
        graph.remove_segment(graph.edge(one_way).segment);
        compare(graph, &doors);
    }
}
