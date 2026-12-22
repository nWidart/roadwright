//! The freight map of the web game: each supplier, each buyer, and what is
//! known about loads between the two. Follows map/logistics.ts.
use crate::{Game, words::duration};
use std::collections::HashMap;

/// Group nearby plots until there are at most this many lines.
const MOST_LINKS: usize = 450;
/// Name the lines of a picked building only while that stays readable.
const MOST_CAPTIONS: usize = 24;
/// What a pair shows that the simulation leaves out: a route exists, but no
/// load came or is coming lately.
const COULD_SUPPLY: f32 = -1.;

/// Each state with the reading it ends below and its colour as 0xRRGGBB.
const STATES: [(f32, u32, &str); 7] = [
    (-2.5, 0xbd254a, "No route"),
    (-1.5, 0x868e96, "Buyer full"),
    (-0.5, 0xb4babb, "Could supply"),
    (f64::EPSILON as f32, 0x4dabf7, "On the way"),
    (0.3, 0xee4a3c, "Poor"),
    (0.7, 0xffd43b, "Delayed"),
    (f32::INFINITY, 0x51cf66, "Flowing"),
];

/// One row of the key.
#[derive(uniffi::Record)]
pub struct FreightState {
    pub name: String,
    /// 0xRRGGBB.
    pub colour: u32,
    /// How many links are in this state.
    pub count: u32,
    /// How strongly to draw a link in this state, from 0 to 1.
    pub alpha: f32,
}

/// A curve from a supplier to a buyer. Coordinates are map metres.
#[derive(uniffi::Record)]
pub struct FreightLink {
    pub from_x: f32,
    pub from_y: f32,
    /// The control point of the quadratic curve between the two ends.
    pub control_x: f32,
    pub control_y: f32,
    pub to_x: f32,
    pub to_y: f32,
    /// Halfway along the curve, for the arrow, the caption and Find next.
    pub middle_x: f32,
    pub middle_y: f32,
    /// Row of `FreightLayer.states`.
    pub state: u32,
    /// For a picked building with few enough links: the goods, the way they
    /// go and how it stands. Otherwise empty.
    pub caption: String,
}

#[derive(uniffi::Record)]
pub struct FreightLayer {
    pub title: String,
    /// The number of links, in words.
    pub total: String,
    pub hint: String,
    /// The links join districts rather than single buildings.
    pub grouped: bool,
    /// Only the links of the picked building are here.
    pub focused: bool,
    pub states: Vec<FreightState>,
    pub links: Vec<FreightLink>,
}

#[derive(Default)]
struct Site {
    x: f64,
    y: f64,
    members: Vec<usize>,
}

impl Site {
    fn one(sites: &[[f32; 5]], i: usize) -> Self {
        Self {
            x: sites[i][0].into(),
            y: sites[i][1].into(),
            members: vec![i],
        }
    }

    fn add(&mut self, i: usize, x: f32, y: f32) {
        self.members.push(i);
        let n = self.members.len() as f64;
        self.x += (f64::from(x) - self.x) / n;
        self.y += (f64::from(y) - self.y) / n;
    }
}

/// The sites of one side of the trade in the order they were found, so that
/// Find next walks the same way as on the web.
#[derive(Default)]
struct Side {
    goods: Vec<(u32, Vec<Site>)>,
    index: HashMap<(u32, i64, i64), (usize, usize)>,
}

impl Side {
    fn add(&mut self, good: u32, cell: (i64, i64), i: usize, x: f32, y: f32) {
        let goods = &mut self.goods;
        let (g, s) = *self.index.entry((good, cell.0, cell.1)).or_insert_with(|| {
            let g = goods
                .iter()
                .position(|(known, _)| *known == good)
                .unwrap_or_else(|| {
                    goods.push((good, Vec::new()));
                    goods.len() - 1
                });
            goods[g].1.push(Site::default());
            (g, goods[g].1.len() - 1)
        });
        goods[g].1[s].add(i, x, y);
    }

    fn sites(&self, good: u32) -> &[Site] {
        self.goods
            .iter()
            .find(|(known, _)| *known == good)
            .map_or(&[], |(_, sites)| sites)
    }
}

/// Suppliers and buyers in squares of `size` metres. Size 0 keeps every
/// plot apart.
fn districts(sites: &[[f32; 5]], size: f64) -> (Side, Side, usize) {
    let (mut from, mut to) = (Side::default(), Side::default());
    for (i, &[x, y, output, inputs, _]) in sites.iter().enumerate() {
        let cell = if size > 0. {
            (
                (f64::from(x) / size).floor() as i64,
                (f64::from(y) / size).floor() as i64,
            )
        } else {
            (i as i64, 0)
        };
        if output > 0. {
            from.add(output as u32, cell, i, x, y);
        }
        let mut inputs = inputs as u32;
        while inputs != 0 {
            to.add(1 << inputs.trailing_zeros(), cell, i, x, y);
            inputs &= inputs - 1;
        }
    }
    let count = from
        .goods
        .iter()
        .map(|(good, sources)| sources.len() * to.sites(*good).len())
        .sum();
    (from, to, count)
}

fn describe(reading: f32, age: f32) -> String {
    match state(reading) {
        0 => "no route".into(),
        1 => "buyer full".into(),
        2 => "could supply".into(),
        3 => "on the way".into(),
        _ if f64::from(age) < 1. / 12. => "just now".into(),
        _ => duration(age.into()) + " ago",
    }
}

fn state(reading: f32) -> usize {
    STATES.iter().position(|s| reading < s.0).unwrap_or(6)
}

struct Line {
    from: usize,
    to: usize,
    good: u32,
    incoming: Option<bool>,
    link: FreightLink,
}

fn curve(from: &Site, to: &Site) -> Option<FreightLink> {
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let distance = dx.hypot(dy);
    if distance < 1. {
        return None;
    }
    // A slight bend keeps the links of one supplier apart.
    let bend = (40. / distance).min(0.14);
    let x = (from.x + to.x) / 2. - dy * bend;
    let y = (from.y + to.y) / 2. + dx * bend;
    Some(FreightLink {
        from_x: from.x as f32,
        from_y: from.y as f32,
        control_x: x as f32,
        control_y: y as f32,
        to_x: to.x as f32,
        to_y: to.y as f32,
        middle_x: ((from.x + 2. * x + to.x) / 4.) as f32,
        middle_y: ((from.y + 2. * y + to.y) / 4.) as f32,
        state: 0,
        caption: String::new(),
    })
}

/// `sites`, `pairs` and `focus` are laid out as `Sim::supply_sites`,
/// `Sim::supply_pairs` and `Sim::supply_focus` give them.
fn layer(sites: &[f32], pairs: &[f32], focus: &[f32], name: fn(u32) -> String) -> FreightLayer {
    let sites = sites.as_chunks::<5>().0;
    let picked = match *focus {
        [x, y] => sites.iter().position(|s| s[0] == x && s[1] == y),
        _ => None,
    };
    let mut ends: Vec<Site> = Vec::new();
    let mut lines: Vec<Line> = Vec::new();
    let mut grouped = false;
    if let Some(picked) = picked {
        ends.extend((0..sites.len()).map(|i| Site::one(sites, i)));
        let mut connect = |from: usize, to: usize, good: f32, incoming| {
            if let Some(link) = curve(&ends[from], &ends[to]) {
                lines.push(Line {
                    from,
                    to,
                    good: good as u32,
                    incoming: Some(incoming),
                    link,
                });
            }
        };
        let [_, _, output, inputs, _] = sites[picked];
        for (i, &[_, _, theirs, wants, _]) in sites.iter().enumerate() {
            if i == picked {
                continue;
            }
            if output as u32 & wants as u32 != 0 {
                connect(picked, i, output, false);
            }
            if theirs as u32 & inputs as u32 != 0 {
                connect(i, picked, theirs, true);
            }
        }
    } else {
        let (mut from, mut to, mut count) = districts(sites, 0.);
        grouped = count > MOST_LINKS;
        let mut size = 200.;
        while count > MOST_LINKS {
            (from, to, count) = districts(sites, size);
            size *= 2.;
        }
        for (good, sources) in from.goods {
            let start = ends.len();
            let count = sources.len();
            ends.extend(sources);
            let Some(targets) = to.goods.iter_mut().find(|(known, _)| *known == good) else {
                continue;
            };
            let middle = ends.len();
            ends.append(&mut targets.1);
            for from in start..start + count {
                for to in middle..ends.len() {
                    if let Some(link) = curve(&ends[from], &ends[to]) {
                        lines.push(Line {
                            from,
                            to,
                            good,
                            incoming: None,
                            link,
                        });
                    }
                }
            }
        }
    }

    // The best evidence over every pair of buildings behind each line.
    let mut supplier = HashMap::new();
    let mut buyer = HashMap::new();
    let mut index = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        index.insert((line.from, line.to), i);
        supplier.extend(ends[line.from].members.iter().map(|&m| (m, line.from)));
        buyer.extend(
            ends[line.to]
                .members
                .iter()
                .map(|&m| ((m, line.good), line.to)),
        );
    }
    let mut found = vec![(f32::NEG_INFINITY, -1f32, 0usize); lines.len()];
    for &[from, to, reading, age] in pairs.as_chunks::<4>().0 {
        let good = sites[from as usize][2] as u32;
        let line = supplier
            .get(&(from as usize))
            .zip(buyer.get(&(to as usize, good)))
            .and_then(|(&from, &to)| index.get(&(from, to)));
        let Some(&i) = line else { continue };
        let best = &mut found[i];
        best.2 += 1;
        if reading > best.0 || (reading == best.0 && age < best.1) {
            (best.0, best.1) = (reading, age);
        }
    }
    let captions = picked.is_some() && lines.len() <= MOST_CAPTIONS;
    let mut counts = [0; STATES.len()];
    let links: Vec<_> = lines
        .into_iter()
        .zip(found)
        .map(|(mut line, (mut reading, mut age, listed))| {
            let all = ends[line.from].members.len() * ends[line.to].members.len();
            if listed < all && reading < COULD_SUPPLY {
                (reading, age) = (COULD_SUPPLY, -1.);
            }
            let state = state(reading);
            counts[state] += 1;
            line.link.state = state as u32;
            if captions {
                let way = if line.incoming == Some(true) {
                    "in"
                } else {
                    "out"
                };
                line.link.caption = format!(
                    "{} {way} · {}",
                    name(line.good.trailing_zeros()),
                    describe(reading, age)
                );
            }
            line.link
        })
        .collect();
    FreightLayer {
        title: if picked.is_some() {
            "Selected building · freight"
        } else if grouped {
            "Districts · best freight link"
        } else {
            "Freight links"
        }
        .into(),
        total: crate::words::count(links.len() as u32, "link", "links"),
        hint: "Select a building to see its links. Deliveries tracked since loading.".into(),
        grouped,
        focused: picked.is_some(),
        states: STATES
            .iter()
            .zip(counts)
            .enumerate()
            .map(|(i, (&(_, colour, name), count))| FreightState {
                name: name.into(),
                colour,
                count,
                // A link that only could carry goods steps back.
                alpha: if i == 2 { 0.5 } else { 1. },
            })
            .collect(),
        links,
    }
}

#[uniffi::export]
impl Game {
    /// The freight map as the web draws it. Read it only while the freight
    /// layer is open. The building picked with `inspect` narrows it.
    pub fn freight_links(&self) -> FreightLayer {
        let (sites, pairs, focus) = {
            let sim = &self.0.lock().unwrap().sim;
            (sim.supply_sites(), sim.supply_pairs(), sim.supply_focus())
        };
        layer(&sites, &pairs, &focus, sim_wasm::resource_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(resource: u32) -> String {
        ["Grain", "Fish", "Iron ore", "Steel", "Food"][resource as usize].into()
    }

    fn states(map: &FreightLayer) -> Vec<&str> {
        map.links
            .iter()
            .map(|link| map.states[link.state as usize].name.as_str())
            .collect()
    }

    // The same towns and answers as app/test/overlays.test.mjs.
    #[test]
    fn each_buyer_shows_its_own_evidence() {
        let sites = [
            0., 0., 1., 0., 1., 100., 0., 0., 1., 0., 0., 100., 0., 1., 0., -100., 0., 0., 1., 0.,
            0., -100., 0., 1., 0.,
        ];
        let pairs = [0., 1., 0.9, 30., 0., 2., -3., -1., 0., 3., -2., -1.];
        let map = layer(&sites, &pairs, &[], name);
        assert_eq!(
            states(&map),
            ["Flowing", "No route", "Buyer full", "Could supply"]
        );
        assert_eq!((map.title.as_str(), map.grouped), ("Freight links", false));
        assert_eq!(map.total, "4 links");
        assert_eq!((map.links[0].middle_x, map.links[1].middle_y), (50., 50.));
        assert_eq!(
            map.states.iter().map(|s| s.count).collect::<Vec<_>>(),
            [1, 1, 1, 0, 0, 0, 1]
        );
        assert_eq!(map.states[2].alpha, 0.5);
        let map = layer(&sites, &[0., 1., 0., -1.], &[], name);
        assert_eq!(states(&map)[0], "On the way");
        for (reading, expected) in [(0.29, 4), (0.3, 5), (0.7, 6)] {
            assert_eq!(state(reading), expected);
        }
    }

    #[test]
    fn districts_show_the_best_evidence_between_two_areas() {
        let mut sites = Vec::new();
        for i in 0..200 {
            sites.extend([i as f32, 0., 1., 0., 1., 1000. + i as f32, 0., 0., 1., 0.]);
        }
        let map = layer(&sites, &[], &[], name);
        assert!(map.grouped && map.links.len() <= MOST_LINKS);
        assert_eq!(map.title, "Districts · best freight link");
        assert!(states(&map).iter().all(|s| *s == "Could supply"));
        let mut cut = Vec::new();
        for i in 0..200 {
            for j in 0..200 {
                cut.extend([2. * i as f32, 2. * j as f32 + 1., -3., -1.]);
            }
        }
        let map = layer(&sites, &cut, &[], name);
        assert!(states(&map).iter().all(|s| *s == "No route"));
        cut.extend([0., 1., 0.2, 10.]);
        let map = layer(&sites, &cut, &[], name);
        assert_eq!(states(&map).iter().filter(|s| **s == "Poor").count(), 1);
    }

    #[test]
    fn a_picked_building_shows_only_its_own_named_links() {
        // A farm, a harbour, a food factory that takes both, a shop, a mine
        // and a mill.
        let sites = [
            0., 0., 1., 0., 1., 0., 100., 2., 0., 1., 100., 0., 16., 3., 1., 200., 0., 0., 24., 0.,
            300., 0., 4., 0., 1., 400., 0., 8., 4., 1.,
        ];
        let pairs = [0., 2., 1., 45., 1., 2., -3., -1., 2., 3., 0., -1.];
        let all = layer(&sites, &pairs, &[], name);
        assert!(all.links.len() > 3 && all.links.iter().all(|l| l.caption.is_empty()));
        let map = layer(&sites, &pairs, &[100., 0.], name);
        assert!(map.focused);
        assert_eq!(map.title, "Selected building · freight");
        let mut captions: Vec<_> = map.links.iter().map(|l| l.caption.as_str()).collect();
        captions.sort();
        assert_eq!(
            captions,
            [
                "Fish in · no route",
                "Food out · on the way",
                "Grain in · 4 h 30 min ago"
            ]
        );
    }

    #[test]
    fn a_real_town_narrows_to_the_picked_building_without_an_edit() {
        let web = sim_wasm::Sim::scenario("freight").unwrap();
        let before = web.save();
        let game = Game::with(web);
        let all = game.freight_links();
        assert!(!all.focused && !all.links.is_empty());
        let end = &all.links[0];
        let request = crate::InspectionRequest::Building {
            x: end.from_x,
            y: end.from_y,
        };
        assert!(game.inspect(request).is_some());
        let own = game.freight_links();
        assert!(own.focused && !own.links.is_empty());
        assert!(own.links.iter().all(|l| !l.caption.is_empty()));
        assert_eq!(game.save(), before);
    }
}
