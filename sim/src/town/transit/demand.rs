//! Commuters who could reach work by bus, independent of their travel choices.
use super::service::nearby;
use super::*;

#[cfg(test)]
mod tests;

struct Stop<'a> {
    line: &'a Line,
    index: usize,
}

// Like journey(), use the nearest stop on each line. A transfer needs
// two non-empty rides and the exact same station on both lines.
fn access(home: &[Stop], work: &[Stop]) -> i32 {
    let mut change = false;
    for a in home {
        for b in work {
            if a.line.id == b.line.id {
                if a.index != b.index {
                    return 2;
                }
            } else if !change {
                change = a.line.stops.iter().enumerate().any(|(i, point)| {
                    i != a.index && *point != b.line.stops[b.index] && b.line.stops.contains(point)
                });
            }
        }
    }
    i32::from(change)
}

fn mode(person: &Person) -> i32 {
    match &person.place {
        Place::Walking { from, to, .. } if person.commutes((*from, *to)) => 0,
        Place::Driving(d) if person.commutes((d.from, d.to)) => 1,
        Place::Bus(r) if r.bus.is_some() && person.commutes((r.from, r.to)) => 2,
        _ => -1,
    }
}

impl Town {
    /// One row per assigned worker. Find nearby service once per building
    /// for this snapshot. No road searches or persistent route cache.
    pub fn bus_demand(&self) -> Vec<i32> {
        let lines: Vec<_> = self
            .lines
            .iter()
            .filter(|l| !l.settings.paused && l.buses[0].ready != u64::MAX)
            .collect();
        let mut sites = HashMap::new();
        for (i, (id, building)) in self
            .entities
            .query::<(Entity, &Building)>()
            .iter()
            .enumerate()
        {
            let stops: Vec<_> = lines
                .iter()
                .filter_map(|line| {
                    let index = nearby(&line.stops, building.pos)?;
                    Some(Stop { line, index })
                })
                .collect();
            sites.insert(id, (i as i32, stops));
        }
        let mut rows = Vec::new();
        for person in self.entities.query::<&Person>().iter() {
            let Some((home, a)) = sites.get(&person.home) else {
                continue;
            };
            let Some((work, b)) = person.work.and_then(|id| sites.get(&id)) else {
                continue;
            };
            rows.extend([*home, *work, access(a, b), mode(person)]);
        }
        rows
    }
}
