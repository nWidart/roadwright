use crate::Game;
use std::collections::BTreeMap;

#[derive(uniffi::Record)]
pub struct FreightMap {
    /// Start and end coordinates, then the worst supply in the source area.
    pub links: Vec<f32>,
    pub grouped: bool,
}

#[derive(Default)]
struct Area {
    count: f64,
    x: f64,
    y: f64,
    worst: Option<f32>,
}

impl Area {
    fn add(&mut self, x: f32, y: f32, health: f32) {
        self.count += 1.;
        self.x += (f64::from(x) - self.x) / self.count;
        self.y += (f64::from(y) - self.y) / self.count;
        self.worst = Some(self.worst.unwrap_or(health).min(health));
    }
}

type Areas = BTreeMap<u32, BTreeMap<(i32, i32), Area>>;

// Count resource pairs before making any lines. A large town can have
// millions of individual pairs. Use the same cells as map/logistics.ts.
fn freight(sites: &[f32]) -> FreightMap {
    let mut size = 0.;
    loop {
        let mut sources = Areas::new();
        let mut targets = Areas::new();
        for (i, &[x, y, output, inputs, health]) in sites.as_chunks::<5>().0.iter().enumerate() {
            let cell = if size == 0. {
                (i as i32, 0)
            } else {
                ((x / size).floor() as i32, (y / size).floor() as i32)
            };
            if output > 0. {
                sources
                    .entry(output as u32)
                    .or_default()
                    .entry(cell)
                    .or_default()
                    .add(x, y, health);
            }
            let mut mask = inputs as u32;
            while mask != 0 {
                let resource = 1 << mask.trailing_zeros();
                targets
                    .entry(resource)
                    .or_default()
                    .entry(cell)
                    .or_default()
                    .add(x, y, health);
                mask &= mask - 1;
            }
        }
        let count: usize = sources
            .iter()
            .map(|(good, from)| from.len() * targets.get(good).map_or(0, BTreeMap::len))
            .sum();
        if count > 450 {
            size = if size == 0. { 200. } else { size * 2. };
            continue;
        }
        let mut links = Vec::with_capacity(count * 5);
        for (good, from) in sources {
            let Some(to) = targets.get(&good) else {
                continue;
            };
            for a in from.values() {
                for b in to.values() {
                    if (a.x - b.x).hypot(a.y - b.y) >= 1. {
                        links.extend([
                            a.x as f32,
                            a.y as f32,
                            b.x as f32,
                            b.y as f32,
                            a.worst.unwrap(),
                        ]);
                    }
                }
            }
        }
        return FreightMap {
            links,
            grouped: size > 0.,
        };
    }
}

#[uniffi::export]
impl Game {
    pub fn freight(&self) -> FreightMap {
        let sites = self.0.lock().unwrap().sim.supply_sites();
        freight(&sites)
    }
}

#[test]
fn groups_only_dense_supply_and_uses_worst_source() {
    let mut sites = vec![];
    for i in 0..15 {
        sites.extend([i as f32, 0., 1., 0., 0.9]);
    }
    for i in 0..30 {
        sites.extend([400. + i as f32, 0., 0., 3., 1.]);
    }
    assert_eq!(freight(&sites).links.len(), 450 * 5);
    sites.extend([15., 0., 1., 0., 0.2]);
    let map = freight(&sites);
    assert!(map.grouped);
    assert_eq!(map.links, [7.5, 0., 414.5, 0., 0.2]);
}
