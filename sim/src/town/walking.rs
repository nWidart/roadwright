//! A short trip on foot follows the street, in either direction.
use super::*;

const LIMIT: f32 = 300.;

fn local(graph: &Graph, id: SegmentId) -> bool {
    if !graph.segment_is_live(id) {
        return false;
    }
    let road = graph.segment(id);
    road.speed_limit <= 50. / 3.6
        && graph.node(road.from).level == 0
        && graph.node(road.to).level == 0
}

impl Town {
    pub(super) fn walk_time(&self, graph: &Graph, from: Entity, to: Entity) -> Option<f32> {
        self.walk(graph, from, to, None)
            .map(|(metres, _)| metres / WALK_SPEED)
    }

    pub(super) fn walker_position(
        &self,
        world: &World,
        from: Entity,
        to: Entity,
        started: u64,
    ) -> Option<Vec2> {
        let metres = world.tick().saturating_sub(started) as f32 * DT * WALK_SPEED;
        self.walk(world.graph(), from, to, Some(metres))?.1
    }

    /// Find a short route and, for the inspector, a point along it.
    fn walk(
        &self,
        graph: &Graph,
        from: Entity,
        to: Entity,
        metres: Option<f32>,
    ) -> Option<(f32, Option<Vec2>)> {
        // The first lesson asks for a drive across two blocks.
        if !self.deck_enabled || self.level < 2 {
            return None;
        }
        let (a, b) = (self.building(from)?, self.building(to)?);
        if a.pos.distance_squared(b.pos) > LIMIT * LIMIT
            || !local(graph, a.door.segment)
            || !local(graph, b.door.segment)
        {
            return None;
        }
        let first = graph.segment(a.door.segment);
        let last = graph.segment(b.door.segment);
        let start = first.centre.point_at(a.door.along);
        let end = last.centre.point_at(b.door.along);
        let out = a.pos.distance(start);
        let back = b.pos.distance(end);
        let access = out + back;
        // Carry only the requested point along each possible path. No
        // need to store a route or keep it up to date across road edits.
        let point = |road: &Segment, offset: f32, from: f32, to: f32| {
            let at = metres? - out - offset;
            (at >= 0. && at <= (to - from).abs())
                .then(|| road.centre.point_at(from + at * (to - from).signum()))
        };
        let mut best = f32::INFINITY;
        let mut position = None;
        if a.door.segment == b.door.segment {
            best = access + (a.door.along - b.door.along).abs();
            position = point(first, 0., a.door.along, b.door.along);
        }
        // Each road can be traversed both ways, including one-way streets.
        let mut pending = vec![
            (
                first.from,
                access + a.door.along,
                point(first, 0., a.door.along, 0.),
            ),
            (
                first.to,
                access + first.centre.length() - a.door.along,
                point(first, 0., a.door.along, first.centre.length()),
            ),
        ];
        let mut seen = HashMap::new();
        while let Some((node, dist, here)) = pending.pop() {
            if dist > LIMIT || dist >= best || seen.get(&node).is_some_and(|&old| old <= dist) {
                continue;
            }
            seen.insert(node, dist);
            let offset = dist - access;
            if node == last.from || node == last.to {
                let along = if node == last.from {
                    0.
                } else {
                    last.centre.length()
                };
                let total = dist + (along - b.door.along).abs();
                if total < best {
                    best = total;
                    position = here.or_else(|| point(last, offset, along, b.door.along));
                }
            }
            for s in graph.segments_at(node) {
                if !local(graph, s) {
                    continue;
                }
                let road = graph.segment(s);
                let length = road.centre.length();
                let (next, from, to) = if node == road.from {
                    (road.to, 0., length)
                } else {
                    (road.from, length, 0.)
                };
                pending.push((
                    next,
                    dist + length,
                    here.or_else(|| point(road, offset, from, to)),
                ));
            }
        }
        if let Some(at) = metres {
            if at < out {
                position = Some(a.pos.lerp(start, at / out));
            } else if at >= best - back {
                position = Some(end.lerp(b.pos, (1. - (best - at) / back).min(1.)));
            }
        }
        (best <= LIMIT).then_some((best, position))
    }

    pub(super) fn try_walk(&mut self, world: &World, id: Entity, from: Entity, to: Entity) -> bool {
        let Some(time) = self.walk_time(world.graph(), from, to) else {
            return false;
        };
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        let started = world.tick();
        if person.work == Some(to) {
            person.set_out(started);
        }
        self.bus_returns.remove(&id);
        person.place = Place::Walking { from, to, started };
        person.wake_at = started + ticks(time).max(1);
        self.agenda.push(Reverse((person.wake_at, id)));
        true
    }

    pub(super) fn finish_walk(
        &mut self,
        world: &World,
        id: Entity,
        from: Entity,
        to: Entity,
        started: u64,
    ) {
        let tick = world.tick();
        let generated = self.generated_play();
        let elapsed = tick.saturating_sub(started);
        // A road edit can interrupt a walk or make the trip longer.
        if self
            .walk_time(world.graph(), from, to)
            .is_none_or(|time| ticks(time) > elapsed)
        {
            let home = self.entities.get::<&Person>(id).unwrap().home;
            let here = if self.building(from).is_some() {
                from
            } else {
                home
            };
            self.arrive_at(world.graph(), id, here, tick);
            return;
        }
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        let took = elapsed as f32 * DT;
        person.mind.took.insert((from, to), took);
        person.last = None;
        if person.work == Some(to) {
            person.clock_in(tick);
            person.commute = 1.;
            person.to_work = Some(1.);
            self.commutes.insert((id, to), took);
            if generated && from == person.home {
                self.feedback
                    .finish((id, person.home, to), took, tick, false);
            }
            // A driving complaint no longer applies. This walk cannot
            // earn the reward for two quick drives.
            self.letters.retain(|letter| {
                letter.writer != id || letter.subject != letters::Subject::Commute
            });
        }
        self.finish_trip(world.graph(), id, (from, to), tick);
    }
}
