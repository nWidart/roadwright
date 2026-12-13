use super::*;
use crate::world::plan::Plan;

struct Journey {
    total: f32,
    start: usize,
    end: usize,
    gap: f32,
}

impl Line {
    fn travel_times(&self, world: &World) -> Option<Vec<f32>> {
        Some(
            legs(world.graph(), &self.stops)
                .ok()?
                .iter()
                .map(|way| leg_time(world, way))
                .collect(),
        )
    }

    fn spacing(&self, times: &[f32]) -> f32 {
        (times.iter().sum::<f32>() / self.buses.len() as f32).max(self.interval as f32)
    }

    fn trip(&self, world: &World, from: Vec2, to: Vec2) -> Option<Journey> {
        if self.settings.paused {
            return None;
        }
        let start = nearby(&self.stops, from)?;
        let end = nearby(&self.stops, to)?;
        if start == end {
            return None;
        }
        let times = self.travel_times(world)?;
        let gap = self.spacing(&times);
        let travel = if start < end {
            &times[start..end]
        } else {
            &times[times.len() - start..times.len() - end]
        };
        let access = from.distance(self.stops[start]) / WALK_SPEED;
        let total = access
            + gap / 2.
            + travel.iter().sum::<f32>()
            + self.stops[end].distance(to) / WALK_SPEED;
        Some(Journey {
            total,
            start,
            end,
            gap,
        })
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
        format!("{action} {name} to {destination}.")
    }
}

impl Town {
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
        let Some((origin, dest)) = self.building(from).zip(self.building(to)) else {
            return false;
        };
        let person = self.entities.get::<&Person>(id).unwrap();
        let returning = self.bus_returns.get(&id) == Some(&from);
        if !person.commutes((from, to)) || (person.home != from && !returning) {
            return false;
        }
        let Some((
            line,
            Journey {
                total,
                start,
                end,
                gap,
            },
        )) = self
            .lines
            .iter()
            .filter_map(|line| Some((line, line.trip(world, origin.pos, dest.pos)?)))
            .min_by(|a, b| a.1.total.total_cmp(&b.1.total))
        else {
            return false;
        };
        let Some(way) = logistics::fast_way(world, origin.door, dest.door) else {
            return false;
        };
        let alone = way.free_drive_time(world.graph(), VehicleClass::Car);
        let drive = way
            .time(world.graph(), |edge| logistics::live_lane_cost(world, edge))
            .max(alone);
        // Some residents would rather ride than park, others prefer to drive.
        let tolerance = 1.05 + (person.name % 9) as f32 * 0.1;
        if self
            .walk_time(world.graph(), from, to)
            .is_some_and(|walk| total > walk * tolerance)
            || (!returning && total > drive * tolerance + 9.)
        {
            return false;
        }
        drop(person);
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        if person.work == Some(to) {
            person.set_out(tick);
        }
        let ready = tick + ticks(origin.pos.distance(line.stops[start]) / WALK_SPEED);
        person.place = Place::Bus(Ride {
            line: line.id,
            bus: None,
            from,
            to,
            start,
            end,
            started: tick,
            ready,
            leaving_stop: false,
            alone,
        });
        person.wake_at = ready + ticks((gap * 1.7).clamp(24., 110.));
        self.agenda.push(Reverse((person.wake_at, id)));
        true
    }

    pub(in crate::town) fn dispatch_buses(&mut self, world: &mut World) {
        let now = world.tick();
        for line in &mut self.lines {
            if line.settings.paused {
                continue;
            }
            for index in 0..line.buses.len() {
                let bus = &line.buses[index];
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
                if at == 0 {
                    // Keep departures as far apart as the fleet can sustain.
                    // Otherwise all buses leave together, then riders wait a full lap.
                    let times = line.travel_times(world).unwrap_or_default();
                    line.next = now + ticks(line.spacing(&times));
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
                    }
                }
            }
        }
    }

    pub(in crate::town) fn bus_arrived(&mut self, world: &World, vehicle: Entity) -> bool {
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
                let walk = self
                    .entities
                    .get::<&Building>(r.to)
                    .map_or(0., |b| b.pos.distance(line.stops[at]));
                r.bus = None;
                r.leaving_stop = true;
                p.wake_at = world.tick() + ticks(walk / WALK_SPEED).max(1);
                self.agenda.push(Reverse((p.wake_at, id)));
            }
            return true;
        }
        false
    }

    pub(in crate::town) fn bus_wake(
        &mut self,
        world: &mut World,
        id: Entity,
        r: Ride,
        plan: &mut Plan,
    ) {
        let tick = world.tick();
        let person = self.entities.query_one_mut::<&mut Person>(id).unwrap();
        if !person.commutes((r.from, r.to)) {
            let home = person.home;
            self.arrive_at(world.graph(), id, home, tick);
            return;
        }
        let line = self.lines.iter_mut().find(|line| line.id == r.line);
        if !r.leaving_stop {
            // Missed the service. Make the trip without the bus.
            if let Some(line) = line {
                line.missed += 1;
            }
            person.place = Place::At(r.from);
            if !self.try_walk(world, id, r.from, r.to) {
                self.set_off(world, id, r.from, r.to, plan);
            }
            return;
        }
        if let Some(line) = line {
            line.completed += 1;
        }
        let took = tick.saturating_sub(r.started) as f32 * DT;
        person.mind.took.insert((r.from, r.to), took);
        person.last = None;
        person.commute = took / r.alone;
        if person.work == Some(r.to) {
            self.bus_returns.insert(id, r.to);
            person.clock_in(tick);
            person.to_work = Some(person.commute);
            self.commutes.insert((id, r.to), took);
        }
        if person.home == r.to {
            self.bus_returns.remove(&id);
        }
        self.count_drive(took, r.alone);
        self.finish_trip(world.graph(), id, (r.from, r.to), tick);
    }

    pub(super) fn interrupt(&mut self, world: &World, matches: impl Fn(&Ride) -> bool) {
        for (id, p) in self.entities.query::<(Entity, &mut Person)>().iter() {
            let Place::Bus(r) = p.place else {
                continue;
            };
            if !matches(&r) {
                continue;
            }
            let at = if self.entities.contains(r.from) {
                r.from
            } else {
                p.home
            };
            p.place = Place::At(at);
            p.held = self
                .entities
                .contains(r.to)
                .then_some((r.to, Held::NoGap { since: r.started }));
            p.wake_at = world.tick() + 1;
            self.agenda.push(Reverse((p.wake_at, id)));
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
