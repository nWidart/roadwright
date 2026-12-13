//! Compare complete home-to-work journeys before and after a proposed edit.
//! Coverage is geographic. Riders still choose whether to board at departure.
use super::service::{nearby, shared_stops};
use super::*;

pub(super) struct Reach {
    pub residents: Vec<u32>,
    pub jobs: Vec<u32>,
    pub shifts: [u32; 24],
    pub direct: u32,
    pub connections: u32,
    pub gained: u32,
    pub lost: u32,
}

#[derive(Clone, Copy)]
struct Access {
    home: Option<usize>,
    work: Option<usize>,
}

impl Access {
    fn direct(self) -> bool {
        matches!((self.home, self.work), (Some(a), Some(b)) if a != b)
    }

    fn via(self, hub: usize, other: Self, change: usize) -> bool {
        let rides = |stop: Option<usize>, at| stop.is_some_and(|s| s != at);
        (rides(self.home, hub) && rides(other.work, change))
            || (rides(self.work, hub) && rides(other.home, change))
    }
}

impl Town {
    pub(super) fn preview_reach(
        &self,
        stops: &[Vec2],
        editing: u32,
        valid: bool,
        tick: u64,
    ) -> Reach {
        let mut reach = Reach {
            residents: vec![0; stops.len()],
            jobs: vec![0; stops.len()],
            shifts: [0; 24],
            direct: 0,
            connections: 0,
            gained: 0,
            lost: 0,
        };
        if stops.is_empty() {
            return reach;
        }

        // Index 0 is the draft. The other routes are running services.
        let mut routes = vec![stops];
        let mut replaced = None;
        if valid {
            for line in self.running_lines().filter(|l| l.scheduled(tick) > 0) {
                if line.id == editing {
                    replaced = Some(routes.len());
                }
                routes.push(&line.stops);
            }
        }
        // Match physical stops once per preview, never just overlapping walk circles.
        let mut links = Vec::new();
        for (i, route) in routes.iter().enumerate() {
            for (j, other) in routes.iter().enumerate().skip(i + 1) {
                if i == 0 && Some(j) == replaced {
                    continue;
                }
                for (a, b) in shared_stops(route, other) {
                    links.push((i, a, j, b));
                }
            }
        }

        let mut access = Vec::with_capacity(routes.len());
        for person in self.entities.query::<&Person>().iter() {
            let home = self.building(person.home).map(|b| b.pos);
            let work = person.work.and_then(|id| self.building(id)).map(|b| b.pos);
            access.clear();
            access.extend(routes.iter().map(|route| Access {
                home: home.and_then(|p| nearby(route, p)),
                work: work.and_then(|p| nearby(route, p)),
            }));
            if let Some(i) = access[0].home {
                reach.residents[i] += 1;
            }
            if let Some(i) = access[0].work {
                reach.jobs[i] += 1;
            }
            if !valid || work.is_none() {
                continue;
            }

            let direct = access[0].direct();
            let mut draft = direct;
            let mut old = replaced.is_some_and(|i| access[i].direct());
            let mut other = access
                .iter()
                .enumerate()
                .skip(1)
                .any(|(i, a)| Some(i) != replaced && a.direct());
            for &(i, a, j, b) in &links {
                if !access[i].via(a, access[j], b) {
                    continue;
                }
                if i == 0 {
                    draft = true;
                } else if Some(i) == replaced || Some(j) == replaced {
                    old = true;
                } else {
                    other = true;
                }
            }
            if draft {
                // Both ends of a reachable shift are potential demand.
                for time in [person.shift, person.shift + WORKDAY] {
                    reach.shifts[(time / HOUR) as usize % 24] += 1;
                }
            }
            reach.direct += u32::from(direct);
            reach.connections += u32::from(draft && !direct);
            // A second way to make the same journey doesn't add a commuter.
            if !other {
                reach.gained += u32::from(draft && !old);
                reach.lost += u32::from(old && !draft);
            }
        }
        reach
    }
}
