use super::*;
use crate::world::plan::Plan;

// A change takes a little time even if the second bus is at the stop.
const CHANGE_TIME: f32 = 1.;

fn patience(gap: f32) -> u64 {
    ticks((gap * 1.7).clamp(24., 110.))
}

struct Journey {
    line: u32,
    access: f32,
    transfer: Transfer,
    total: f32,
    start: usize,
    end: usize,
    gap: f32,
}

struct BusChoice {
    journey: Journey,
    drive: Option<f32>,
    walk: Option<f32>,
}

impl Line {
    // Compare every service with the same frequent timetable. Half the
    // shortest scheduled gap per boarding, never a bonus for running less.
    fn reference_leg(&self, graph: &Graph, start: usize, end: usize) -> Option<f32> {
        let stops = &self.stops[start.min(end)..=start.max(end)];
        let mut seconds = 2.5;
        for pair in stops.windows(2) {
            let [a, b] = if start < end {
                [pair[0], pair[1]]
            } else {
                [pair[1], pair[0]]
            };
            seconds += leg_way(graph, a, b)?.free_drive_time(graph, VehicleClass::Bus) + DWELL;
        }
        Some(seconds - DWELL)
    }

    pub(super) fn travel_times(&self, world: &World) -> Option<Vec<f32>> {
        Some(
            legs(world.graph(), &self.stops)
                .ok()?
                .iter()
                .map(|way| leg_time(world, way))
                .collect(),
        )
    }
}

// Work out a line's travel times at most once per trip decision, and only
// when it can take the rider directly or through a shared stop.
struct Service<'a> {
    line: &'a Line,
    start: Option<usize>,
    end: Option<usize>,
    times: std::cell::OnceCell<Option<Vec<f32>>>,
}

impl Service<'_> {
    fn cost(
        &self,
        world: &World,
        start: usize,
        end: usize,
        queue_at: Option<u64>,
    ) -> Option<(f32, f32)> {
        let times = self
            .times
            .get_or_init(|| self.line.travel_times(world))
            .as_ref()?;
        let tick = queue_at.unwrap_or(world.tick());
        let gap = self.line.spacing(times, tick);
        // A winding-down bus can drop off riders but cannot collect a new queue.
        if queue_at.is_some()
            && (self.line.scheduled(tick) == 0 || !self.line.serves_until(tick, 0, gap / 2.))
        {
            return None;
        }
        let travel = if start < end {
            &times[start..end]
        } else {
            &times[times.len() - start..times.len() - end]
        };
        Some((gap / 2. + travel.iter().sum::<f32>(), gap))
    }
}

// The route preview, demand map and passengers all require the same station.
pub(super) fn shared_stops(a: &[Vec2], b: &[Vec2]) -> impl Iterator<Item = (usize, usize)> {
    a.iter()
        .enumerate()
        .filter_map(move |(i, p)| b.iter().position(|q| p == q).map(|j| (i, j)))
}

impl Town {
    pub(super) fn running_lines(&self) -> impl Iterator<Item = &Line> {
        self.lines
            .iter()
            .filter(|l| !l.settings.paused && l.buses[0].ready != u64::MAX)
    }

    fn journey(&self, world: &World, from: Vec2, to: Vec2, outing: Option<u64>) -> Option<Journey> {
        let services: Vec<_> = self
            .running_lines()
            .filter(|l| outing.is_some() || l.scheduled(world.tick()) > 0)
            .map(|line| Service {
                line,
                start: nearby(&line.stops, from),
                end: nearby(&line.stops, to),
                times: Default::default(),
            })
            .collect();
        let mut best: Option<Journey> = None;
        for first in &services {
            let Some(start) = first.start else { continue };
            let access = from.distance(first.line.stops[start]) / WALK_SPEED;
            let queue_at = outing.map(|t| t + ticks(access));
            let mut offer = |end, extra, transfer| {
                if start == end {
                    return;
                }
                let Some((cost, gap)) = first.cost(world, start, end, queue_at) else {
                    return;
                };
                let total: f32 = access + cost + extra;
                if best.as_ref().is_none_or(|b| {
                    total < b.total
                        || (total == b.total
                            && matches!(transfer, Transfer::Direct)
                            && !matches!(b.transfer, Transfer::Direct))
                }) {
                    best = Some(Journey {
                        line: first.line.id,
                        start,
                        end,
                        access,
                        gap,
                        total,
                        transfer,
                    });
                }
            };
            for last in &services {
                let Some(end) = last.end else { continue };
                let walk = last.line.stops[end].distance(to) / WALK_SPEED;
                if last.line.id == first.line.id {
                    offer(end, walk, Transfer::Direct);
                    continue;
                }
                for (i, j) in shared_stops(&first.line.stops, &last.line.stops) {
                    if i == start || j == end {
                        continue;
                    }
                    let change_at = if let Some(tick) = queue_at {
                        let Some((first_leg, _)) = first.cost(world, start, i, queue_at) else {
                            continue;
                        };
                        Some(tick + ticks(first_leg + CHANGE_TIME))
                    } else {
                        None
                    };
                    if let Some((ride, gap)) = last.cost(world, j, end, change_at) {
                        offer(
                            i,
                            CHANGE_TIME + ride + walk,
                            Transfer::Change {
                                line: last.line.id,
                                start: j,
                                end,
                                wait: patience(gap),
                            },
                        );
                    }
                }
            }
        }
        best
    }
}

pub(super) fn nearby(stops: &[Vec2], point: Vec2) -> Option<usize> {
    stops
        .iter()
        .enumerate()
        .map(|(i, p)| (i, p.distance(point)))
        .filter(|&(_, d)| d <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

impl Ride {
    fn departure(&self) -> commute::BusStart {
        commute::BusStart {
            from: self.from,
            to: self.to,
            started: self.started,
        }
    }

    pub(in crate::town) fn describe(&self, town: &Town, tick: u64, destination: &str) -> String {
        if self.leaving_stop {
            return format!("Walking from the bus to {destination}.");
        }
        let action = if self.bus.is_some() {
            "Riding"
        } else if self.ready > tick {
            "Walking to"
        } else {
            "Waiting for"
        };
        let name = town
            .lines
            .iter()
            .find(|l| l.id == self.line)
            .map_or_else(|| "the bus".into(), Line::name);
        if let Transfer::Change { line, .. } = self.transfer
            && let Some(next) = town.lines.iter().find(|l| l.id == line)
        {
            return format!("{action} {name}, then {} to {destination}.", next.name());
        }
        if matches!(self.transfer, Transfer::Onward) && self.bus.is_none() {
            return format!("Changing to {name} for {destination}.");
        }
        format!("{action} {name} to {destination}.")
    }
}

impl Town {
    fn shopping_leg(&self, person: &Person, from: Entity, to: Entity) -> bool {
        let shop = |id| {
            person.work != Some(id)
                && self
                    .building(id)
                    .is_some_and(|b| b.kind == Kind::Commercial)
        };
        ((from == person.home || Some(from) == person.work) && shop(to))
            || (shop(from) && to == person.home)
    }

    // Use the same preference and timetable for an outing estimate and departure.
    fn bus_choice(
        &self,
        world: &World,
        person: &Person,
        (from, to): (Entity, Entity),
        outing: Option<u64>,
        returning: bool,
    ) -> Option<BusChoice> {
        let (origin, dest) = self.building(from).zip(self.building(to))?;
        let journey = self.journey(world, origin.pos, dest.pos, outing)?;
        let tolerance = 1.05 + (person.name % 9) as f32 * 0.1;
        let walk = self.walk_time(world.graph(), from, to);
        if walk.is_some_and(|walk| journey.total > walk * tolerance) {
            return None;
        }
        let Some(way) = logistics::fast_way(world, origin.door, dest.door) else {
            // Access on foot can bridge a gap in the driving network.
            return outing.map(|_| BusChoice {
                journey,
                drive: None,
                walk,
            });
        };
        let alone = way.free_drive_time(world.graph(), VehicleClass::Car);
        let drive = way
            .time(world.graph(), |edge| logistics::live_lane_cost(world, edge))
            .max(alone);
        if !returning && journey.total > drive * tolerance + 9. {
            return None;
        }
        Some(BusChoice {
            journey,
            drive: Some(alone),
            walk,
        })
    }

    pub(in crate::town) fn shopping_time(
        &self,
        world: &World,
        person: &Person,
        from: Entity,
        to: Entity,
        depart: u64,
    ) -> Option<f32> {
        self.bus_choice(world, person, (from, to), Some(depart), false)
            .map(|choice| choice.journey.total)
    }

    pub(in crate::town) fn try_bus(
        &mut self,
        world: &World,
        id: Entity,
        from: Entity,
        to: Entity,
    ) -> bool {
        if self.lines.is_empty() {
            return false;
        }
        let tick = world.tick();
        let person = self.entities.get::<&Person>(id).unwrap();
        let returning = self.bus_returns.get(&id) == Some(&from);
        let shopping = !person.commutes((from, to));
        if shopping {
            if !self.generated_play() || !self.shopping_leg(&person, from, to) {
                return false;
            }
        } else if person.home != from && !returning {
            return false;
        }
        let Some(BusChoice {
            journey,
            drive,
            walk,
        }) = self.bus_choice(
            world,
            &person,
            (from, to),
            shopping.then_some(tick),
            returning && !shopping,
        )
        else {
            return false;
        };
        let Journey {
            line,
            total,
            start,
            end,
            gap,
            access,
            transfer,
        } = journey;
        let alone = drive.unwrap_or(total);
        let reference = (self.generated_play() && !shopping).then(|| {
            let dest = self.building(to).unwrap();
            let service = |id| self.lines.iter().find(|l| l.id == id).unwrap();
            let first = service(line);
            let mut reference = access
                + first
                    .reference_leg(world.graph(), start, end)
                    .unwrap_or(alone);
            let mut last = first.stops[end];
            if let Transfer::Change {
                line, start, end, ..
            } = transfer
            {
                let next = service(line);
                reference += CHANGE_TIME
                    + next
                        .reference_leg(world.graph(), start, end)
                        .unwrap_or(alone);
                last = next.stops[end];
            }
            reference += last.distance(dest.pos) / WALK_SPEED;
            // Do not excuse a circuitous route or a long walk to a stop.
            let cap = walk.unwrap_or(f32::INFINITY).min(alone * 1.5 + 5.);
            reference.min(cap)
        });
        drop(person);
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        if shopping {
            self.bus_returns.remove(&id);
        } else if person.work == Some(to) {
            person.set_out(tick);
        }
        let ready = tick + ticks(access);
        person.place = Place::Bus(Ride {
            line,
            transfer,
            bus: None,
            from,
            to,
            start,
            end,
            started: tick,
            ready,
            leaving_stop: false,
            drive_instead: DriveInstead(Some(drive.is_some() && walk.is_none())),
            shopping,
            alone,
            reference,
        });
        person.wake_at = ready + patience(gap);
        self.agenda.push(Reverse((person.wake_at, id)));
        true
    }

    pub(in crate::town) fn dispatch_buses(&mut self, world: &mut World) {
        let now = world.tick();
        for line in &mut self.lines {
            if line.settings.paused {
                continue;
            }
            let active = line.scheduled(now);
            if now > 0 && active != line.scheduled(now - 1) {
                line.respace(world);
            }
            for index in 0..line.buses.len() {
                let bus = &line.buses[index];
                let finishing = index >= active;
                if finishing && bus.vehicle.is_none() {
                    if bus.leg == 0 || bus.ready == u64::MAX {
                        continue;
                    }
                    // A reduced service finishes existing rides without
                    // picking up a fresh queue or stranding riders.
                    if !self.entities.query::<&Person>().iter().any(|p|
                        matches!(p.place, Place::Bus(r) if r.line == line.id && r.bus == Some(index))) {
                        line.buses[index] = Bus::parked(now);
                        continue;
                    }
                }
                if bus.vehicle.is_some() || now < bus.ready || (bus.leg == 0 && now < line.next) {
                    continue;
                }
                let (at, next) = line.leg(bus);
                let Some(way) = leg_way(world.graph(), line.stops[at], line.stops[next]) else {
                    line.buses[index].ready = now + ticks(3.);
                    continue;
                };
                let waited = now.saturating_sub(bus.ready) as f32 * DT;
                let Ok(vehicle) = world.spawn_way_with(way, waited, VehicleClass::Bus) else {
                    continue;
                };
                line.buses[index].vehicle = Some(vehicle);
                if finishing {
                    continue;
                }
                if at == 0 {
                    line.schedule.last_departure = Some(now);
                    // Keep departures as far apart as the fleet can sustain.
                    // Otherwise all buses leave together, then riders wait a full lap.
                    let times = line.travel_times(world).unwrap_or_default();
                    line.next = now + ticks(line.spacing(&times, now));
                }
                let mut queue = Vec::new();
                let mut seats = SEATS;
                for (id, p) in self.entities.query::<(Entity, &Person)>().iter() {
                    let Place::Bus(r) = p.place else {
                        continue;
                    };
                    if r.line != line.id || r.leaving_stop {
                        continue;
                    }
                    if r.bus == Some(index) {
                        seats = seats.saturating_sub(1);
                    } else if r.bus.is_none()
                        && r.start == at
                        && (next > at) == (r.end > at)
                        && now >= r.ready
                    {
                        queue.push((r.ready, id));
                    }
                }
                let stats = line.history.today(now);
                stats.depart(at, seats, queue.len(), now);
                queue.sort_unstable();
                for (_, id) in queue.into_iter().take(seats) {
                    if let Place::Bus(r) = &mut self
                        .entities
                        .query_one_mut::<&mut Person>(id)
                        .unwrap()
                        .place
                    {
                        r.bus = Some(index);
                        line.boarded += 1;
                        stats.board(r, now);
                        if !world.budget().is_free() && !matches!(r.transfer, Transfer::Onward) {
                            world.budget_mut().collect_fare(economy::FARE);
                            stats.money.fares += economy::FARE;
                        }
                        if matches!(r.transfer, Transfer::Onward)
                            && let Some(stop) =
                                self.stations.iter_mut().find(|s| s.pos == line.stops[at])
                        {
                            stop.transfers = stop.transfers.saturating_add(1);
                        }
                    }
                }
            }
        }
    }

    // Return the service funding due at this stop, including zero for an empty bus.
    pub(in crate::town) fn bus_arrived(&mut self, world: &World, vehicle: Entity) -> Option<u32> {
        let mut funding = 0;
        for line in &mut self.lines {
            let Some(index) = line.buses.iter().position(|b| b.vehicle == Some(vehicle)) else {
                continue;
            };
            let bus = &mut line.buses[index];
            bus.vehicle = None;
            bus.leg = (bus.leg + 1) % (2 * (line.stops.len() - 1));
            bus.ready = world.tick() + ticks(DWELL);
            let at = stop(bus.leg, line.stops.len());
            let mut riders = self.entities.query::<(Entity, &mut Person)>();
            for (id, p) in riders.iter() {
                let Place::Bus(r) = &mut p.place else {
                    continue;
                };
                if r.line != line.id || r.bus != Some(index) || r.end != at {
                    continue;
                }
                if !r.shopping && !world.budget().is_free() {
                    let elapsed = world.tick().saturating_sub(r.started) as f32 * DT;
                    let grant = economy::grant(r.transfer, elapsed, r.alone);
                    funding += grant;
                    line.history.today(world.tick() - 1).money.funding += grant;
                }
                if let Transfer::Change {
                    line,
                    start,
                    end,
                    wait,
                } = r.transfer
                {
                    r.line = line;
                    r.start = start;
                    r.end = end;
                    r.transfer = Transfer::Onward;
                    r.bus = None;
                    r.ready = world.tick() + ticks(CHANGE_TIME);
                    p.wake_at = r.ready + wait;
                    self.agenda.push(Reverse((p.wake_at, id)));
                    continue;
                }
                let walk = self
                    .entities
                    .get::<&Building>(r.to)
                    .map_or(0., |b| b.pos.distance(line.stops[at]));
                r.bus = None;
                r.leaving_stop = true;
                p.wake_at = world.tick() + ticks(walk / WALK_SPEED).max(1);
                self.agenda.push(Reverse((p.wake_at, id)));
            }
            return Some(funding);
        }
        None
    }

    pub(in crate::town) fn bus_wake(
        &mut self,
        world: &mut World,
        id: Entity,
        r: Ride,
        plan: &mut Plan,
    ) {
        let tick = world.tick();
        let generated = self.generated_play();
        let person = self.entities.get::<&Person>(id).unwrap();
        let valid = if r.shopping {
            generated && self.shopping_leg(&person, r.from, r.to)
        } else {
            person.commutes((r.from, r.to))
        };
        drop(person);
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        if !valid {
            let home = person.home;
            self.arrive_at(world.graph(), id, home, tick);
            return;
        }
        let line = self.lines.iter_mut().find(|line| line.id == r.line);
        if !r.leaving_stop {
            // Missed the service. Make the trip without the bus.
            if let Some(line) = line {
                line.missed += 1;
                line.history.today(tick).timeout(&r);
            }
            if generated && !r.shopping {
                self.bus_starts.insert(id, r.departure());
            }
            person.place = Place::At(r.from);
            if !self.try_walk(world, id, r.from, r.to) {
                self.set_off(world, id, r.from, r.to, plan);
            }
            return;
        }
        if let Some(line) = line {
            line.completed += 1;
            line.history.today(tick).finish(r.drive_instead);
        }
        let took = tick.saturating_sub(r.started) as f32 * DT;
        person.mind.took.insert((r.from, r.to), took);
        person.last = None;
        if r.shopping {
            self.finish_trip(world.graph(), id, (r.from, r.to), tick);
            return;
        }
        if !generated {
            person.commute = took / r.alone;
        }
        if person.work == Some(r.to) {
            self.bus_returns.insert(id, r.to);
            if !generated {
                person.clock_in(tick);
                person.to_work = Some(person.commute);
                self.commutes.insert((id, r.to), took);
            }
        }
        if person.home == r.to {
            self.bus_returns.remove(&id);
        }
        if generated {
            self.record_commute(
                id,
                (r.from, r.to),
                tick,
                commute::Mode::Bus,
                took,
                r.reference.unwrap_or(r.alone),
            );
        } else {
            self.count_drive(took, r.alone);
        }
        self.finish_trip(world.graph(), id, (r.from, r.to), tick);
    }

    pub(super) fn interrupt(&mut self, world: &World, matches: impl Fn(&Ride) -> bool) {
        let generated = self.generated_play();
        let mut cancelled = Vec::new();
        for (id, p) in self.entities.query::<(Entity, &mut Person)>().iter() {
            let Place::Bus(r) = p.place else {
                continue;
            };
            if !matches(&r) {
                continue;
            }
            if r.shopping && (!generated || !self.shopping_leg(p, r.from, r.to)) {
                cancelled.push((id, p.home));
                continue;
            }
            let at = if self.entities.contains(r.from) {
                r.from
            } else {
                p.home
            };
            if generated
                && !r.shopping
                && at == r.from
                && self.entities.contains(r.to)
                && p.commutes((r.from, r.to))
            {
                self.bus_starts.insert(id, r.departure());
            }
            p.place = Place::At(at);
            p.held = self.entities.contains(r.to).then_some((
                r.to,
                Held::NoGap {
                    since: if generated { world.tick() } else { r.started },
                },
            ));
            p.wake_at = world.tick() + 1;
            self.agenda.push(Reverse((p.wake_at, id)));
        }
        for (id, home) in cancelled {
            self.arrive_at(world.graph(), id, home, world.tick());
        }
    }

    pub(in crate::town) fn buses_gone(&mut self, world: &World) {
        if self.lines.is_empty() {
            return;
        }
        let mut lost = Vec::new();
        for line in &mut self.lines {
            for (i, bus) in line.buses.iter_mut().enumerate() {
                if bus.vehicle.is_some_and(|id| !world.entities().contains(id)) {
                    lost.push((line.id, i));
                    bus.vehicle = None;
                    bus.ready = world.tick() + ticks(DWELL);
                }
            }
        }
        if !lost.is_empty() {
            self.interrupt(world, |r| {
                r.bus.is_some_and(|i| lost.contains(&(r.line, i)))
            });
        }
    }
}

#[cfg(test)]
impl Town {
    pub(in crate::town) fn trial_ride(&self, world: &World, from: Vec2, to: Vec2) -> Option<f32> {
        self.journey(world, from, to, None).map(|ride| ride.total)
    }
}
