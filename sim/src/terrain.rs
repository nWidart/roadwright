//! The ground the town stands on: lakes, rivers and mountains, and the trees
//! on the land between them. It never changes.
//!
//! A road crosses water on a bridge and has to go round a mountain. Nothing
//! else is built on either.

use std::f32::consts::TAU;

use glam::Vec2;

use crate::curve::Path;
use crate::dice::Rng;

mod save;

/// Longest stretch of one road over water, m.
pub const LONGEST_BRIDGE: f32 = 160.0;
/// How often along a road the ground under it is looked at, m.
const GROUND_STEP: f32 = 2.0;
/// Points round the outline of a blob.
const OUTLINE_POINTS: u32 = 56;
/// Points along a river between each two of the places it is led through.
const RIVER_STEPS: u32 = 8;
/// How many bumps go round a blob for each of its waves.
const LOBES: [f32; 3] = [2.0, 3.0, 5.0];
/// Room a tree needs round its trunk, as a share of the size of its crown,
/// to stand clear of water and rock.
const TREE_ROOM: f32 = 2.0;
/// A made-up country reaches this far each way from its middle, m.
const COUNTRY_REACH: f32 = 1200.0;
/// How far apart the places a made-up river is led through are, m.
const RIVER_STRIDE: f32 = 180.0;
/// How far the hamlet of a made-up country stands back from its river, m.
const HAMLET_BACK: (f32, f32) = (200.0, 240.0);
/// How much room a mountain or a lake leaves round the hamlet, m.
const HAMLET_ROOM: f32 = 380.0;

/// What is at a place on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Land,
    Water,
    Rock,
}

/// A rounded patch of ground: a circle whose edge moves in and out as it
/// goes round.
#[derive(Clone, Debug)]
pub struct Blob {
    pub centre: Vec2,
    /// Radius before the waves, m.
    pub radius: f32,
    /// For each of `LOBES`: how far the edge moves, as a share of the
    /// radius, and where round the blob the wave starts, radians.
    waves: [(f32, f32); 3],
}

impl Blob {
    /// A blob whose outline is picked by `shape`: any number gives one, and
    /// the same number always gives the same one.
    fn new(x: f32, y: f32, radius: f32, shape: u32) -> Self {
        let wave = |index: u32, most: f32| {
            let seed = shape.wrapping_mul(16).wrapping_add(index * 2);
            (most * (0.5 + 0.5 * noise(seed)), TAU * noise(seed + 1))
        };
        Self {
            centre: Vec2::new(x, y),
            radius,
            waves: [wave(0, 0.2), wave(1, 0.13), wave(2, 0.06)],
        }
    }

    /// How far the edge is from the centre in a direction, m.
    fn edge(&self, angle: f32) -> f32 {
        let waves = self.waves.iter().zip(LOBES);
        let swell: f32 = waves
            .map(|(&(height, start), lobes)| height * (lobes * angle + start).sin())
            .sum();
        self.radius * (1.0 + swell)
    }

    pub fn contains(&self, point: Vec2) -> bool {
        let from_centre = point - self.centre;
        from_centre.length() <= self.edge(from_centre.y.atan2(from_centre.x))
    }

    /// The edge as a closed line of points.
    pub fn outline(&self) -> Vec<Vec2> {
        (0..OUTLINE_POINTS)
            .map(|step| {
                let angle = TAU * step as f32 / OUTLINE_POINTS as f32;
                self.centre + Vec2::from_angle(angle) * self.edge(angle)
            })
            .collect()
    }
}

/// A river: a band of water along a line.
#[derive(Clone, Debug)]
pub struct River {
    /// The middle of the river, from its spring to its mouth.
    pub line: Vec<Vec2>,
    pub width: f32,
}

impl River {
    /// A river that winds smoothly through `places`.
    fn through(places: &[(f32, f32)], width: f32) -> Self {
        let place = |index: isize| {
            let (x, y) = places[index.clamp(0, places.len() as isize - 1) as usize];
            Vec2::new(x, y)
        };
        let mut line = Vec::new();
        for span in 0..places.len() as isize - 1 {
            let [before, from, to, after] = [-1, 0, 1, 2].map(|step| place(span + step));
            for step in 0..RIVER_STEPS {
                let t = step as f32 / RIVER_STEPS as f32;
                // A Catmull-Rom spline: through every place, with no corners.
                line.push(
                    0.5 * (2.0 * from
                        + (to - before) * t
                        + (2.0 * before - 5.0 * from + 4.0 * to - after) * t * t
                        + (3.0 * from - before - 3.0 * to + after) * t * t * t),
                );
            }
        }
        line.push(place(places.len() as isize - 1));
        Self { line, width }
    }

    fn contains(&self, point: Vec2) -> bool {
        let half = self.width / 2.0;
        self.squared_gaps(point).any(|gap| gap <= half * half)
    }

    /// How far a place is from the middle of the river, m.
    fn distance(&self, point: Vec2) -> f32 {
        self.squared_gaps(point)
            .fold(f32::INFINITY, f32::min)
            .sqrt()
    }

    /// The square of how far a place is from each piece of the middle of
    /// the river.
    fn squared_gaps(&self, point: Vec2) -> impl Iterator<Item = f32> + '_ {
        self.line.windows(2).map(move |pair| {
            let along = pair[1] - pair[0];
            let t = ((point - pair[0]).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            (pair[0] + along * t).distance_squared(point)
        })
    }
}

/// A tree: where its trunk is and the radius of its crown, m.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub pos: Vec2,
    pub size: f32,
}

/// The ground of a map. The default is land everywhere, with no trees.
#[derive(Clone, Debug, Default)]
pub struct Terrain {
    pub lakes: Vec<Blob>,
    pub rivers: Vec<River>,
    pub mountains: Vec<Blob>,
    pub trees: Vec<Tree>,
}

impl Terrain {
    /// Whether there is nothing but land.
    pub fn is_flat(&self) -> bool {
        self.lakes.is_empty() && self.rivers.is_empty() && self.mountains.is_empty()
    }

    /// What is at a place. A river that springs from a mountain is rock
    /// until it comes out from under it.
    pub fn ground_at(&self, point: Vec2) -> Ground {
        if self.mountains.iter().any(|blob| blob.contains(point)) {
            Ground::Rock
        } else if self.lakes.iter().any(|blob| blob.contains(point))
            || self.rivers.iter().any(|river| river.contains(point))
        {
            Ground::Water
        } else {
            Ground::Land
        }
    }

    /// Whether something as wide as `size` could stand at a place: land
    /// there and at the four corners round it.
    pub fn is_dry(&self, point: Vec2, size: f32) -> bool {
        let half = size / 2.0;
        let corners = [
            (0.0, 0.0),
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ];
        self.is_flat()
            || corners
                .iter()
                .all(|&(x, y)| self.ground_at(point + Vec2::new(x, y) * half) == Ground::Land)
    }

    /// Plants trees thick in `woods` and `scattered` more between `low`
    /// and `high`, each on dry land with room round it. Trees are picked
    /// by `seed`: the same one always plants the same trees.
    fn plant(&mut self, woods: &[Blob], mut seed: u32, low: Vec2, high: Vec2, scattered: u32) {
        let mut plant = |terrain: &mut Terrain, low: Vec2, high: Vec2, wood: Option<&Blob>| {
            seed = seed.wrapping_add(3);
            let pos = low + (high - low) * Vec2::new(noise(seed), noise(seed + 1));
            let size = 2.6 + 2.4 * noise(seed + 2);
            if wood.is_none_or(|wood| wood.contains(pos)) && terrain.is_dry(pos, size * TREE_ROOM) {
                terrain.trees.push(Tree { pos, size });
            }
        };
        for wood in woods {
            let reach = Vec2::splat(wood.radius * 1.4);
            for _ in 0..(wood.radius * wood.radius / 55.0) as u32 {
                plant(self, wood.centre - reach, wood.centre + reach, Some(wood));
            }
        }
        for _ in 0..scattered {
            plant(self, low, high, None);
        }
    }

    /// The first place along a line that is on a mountain.
    pub fn rock_under(&self, line: &Path) -> Option<Vec2> {
        if self.mountains.is_empty() {
            return None;
        }
        places_along(line)
            .map(|along| line.point_at(along))
            .find(|&point| self.ground_at(point) == Ground::Rock)
    }

    /// The stretches of a line that are over water, each as the distances
    /// along the line where it starts and ends, m.
    pub fn over_water(&self, line: &Path) -> Vec<(f32, f32)> {
        let mut stretches: Vec<(f32, f32)> = Vec::new();
        if self.lakes.is_empty() && self.rivers.is_empty() {
            return stretches;
        }
        // Where the stretch being followed started, if the last place was wet.
        let mut wet_from: Option<f32> = None;
        let mut last = 0.0;
        for along in places_along(line) {
            let wet = self.ground_at(line.point_at(along)) == Ground::Water;
            match (wet, wet_from) {
                (true, None) => wet_from = Some(along),
                (false, Some(from)) => {
                    stretches.push((from, last));
                    wet_from = None;
                }
                _ => {}
            }
            last = along;
        }
        if let Some(from) = wet_from {
            stretches.push((from, last));
        }
        stretches
    }
}

/// Distances along a line, from one end to the other, at which to look at
/// the ground under it.
fn places_along(line: &Path) -> impl Iterator<Item = f32> {
    let length = line.length();
    let steps = (length / GROUND_STEP).ceil().max(1.0) as u32;
    (0..=steps).map(move |step| length * step as f32 / steps as f32)
}

/// A number from 0 up to 1 that looks random and is always the same for the
/// same `seed`.
fn noise(seed: u32) -> f32 {
    // The finishing steps of MurmurHash3.
    let mut bits = seed.wrapping_add(0x9e37_79b9);
    bits = (bits ^ (bits >> 16)).wrapping_mul(0x85eb_ca6b);
    bits = (bits ^ (bits >> 13)).wrapping_mul(0xc2b2_ae35);
    bits ^= bits >> 16;
    (bits >> 8) as f32 / (1 << 24) as f32
}

/// The country round the demo town of `maps::demo`: mountains to the north
/// west with a river that runs down from them past the south-west corner of
/// the town and into a lake to the south east.
pub fn demo() -> Terrain {
    let mut terrain = Terrain {
        mountains: vec![
            Blob::new(-330.0, -190.0, 170.0, 1),
            Blob::new(-90.0, -330.0, 110.0, 2),
            Blob::new(1090.0, 150.0, 160.0, 3),
            Blob::new(-290.0, 960.0, 140.0, 4),
        ],
        lakes: vec![
            Blob::new(1090.0, 870.0, 220.0, 5),
            Blob::new(840.0, 1000.0, 150.0, 6),
            Blob::new(430.0, -230.0, 80.0, 7),
        ],
        rivers: vec![River::through(
            &[
                (-300.0, -120.0),
                (-230.0, 60.0),
                (-190.0, 270.0),
                (-150.0, 470.0),
                (-60.0, 610.0),
                (70.0, 700.0),
                (170.0, 820.0),
                (330.0, 900.0),
                (520.0, 930.0),
                (700.0, 950.0),
                (800.0, 990.0),
            ],
            16.0,
        )],
        trees: Vec::new(),
    };

    // Woods, thick with trees, and a few trees everywhere else.
    let woods = [
        Blob::new(-260.0, 380.0, 130.0, 8),
        Blob::new(360.0, -110.0, 70.0, 9),
        Blob::new(940.0, 470.0, 120.0, 10),
        Blob::new(330.0, 1060.0, 120.0, 11),
        Blob::new(-60.0, -150.0, 90.0, 12),
        Blob::new(920.0, -160.0, 110.0, 13),
        Blob::new(-120.0, 880.0, 90.0, 14),
    ];
    terrain.plant(&woods, 1000, Vec2::splat(-700.0), Vec2::splat(1450.0), 520);
    terrain
}

/// A country made up from dice, and where its hamlet is to stand.
#[derive(Clone, Debug)]
pub struct Country {
    pub terrain: Terrain,
    /// The middle of the hamlet, on dry land back from the river.
    pub site: Vec2,
    /// The way the river runs past the hamlet.
    pub along: Vec2,
    /// The way from the river to the hamlet.
    pub away: Vec2,
}

/// Makes up a country round the middle of the map: a river that springs
/// from a mountain and runs right across, maybe into a lake, with more
/// mountains, lakes and woods round about. The hamlet stands on one bank,
/// and no mountain or lake comes near it.
pub fn country(rng: &mut Rng) -> Country {
    // The river runs from one side of the map to the other, near the middle,
    // and wanders as it goes.
    let heading = rng.between(0.0, TAU);
    let across = Vec2::from_angle(heading).perp() * rng.between(-150.0, 150.0);
    let mut place = across - Vec2::from_angle(heading) * (COUNTRY_REACH - 100.0);
    let mut places = vec![place];
    let mut wander = 0.0;
    while place.abs().max_element() < COUNTRY_REACH + RIVER_STRIDE {
        wander = 0.6 * wander + rng.between(-0.5, 0.5);
        place += Vec2::from_angle(heading + wander) * RIVER_STRIDE;
        places.push(place);
    }
    let mut lakes = Vec::new();
    // Half the rivers end in a lake past the middle of the map.
    if rng.chance(0.5) {
        let end = places.len() * 3 / 4 + rng.below(places.len() as u32 / 5) as usize;
        places.truncate(end + 1);
        let mouth = places[end];
        let radius = rng.between(160.0, 240.0);
        let centre = mouth + (mouth - places[end - 1]).normalize() * radius * 0.6;
        lakes.push(Blob::new(centre.x, centre.y, radius, rng.bits()));
    }
    let spring = places[0];
    let mut mountains = vec![Blob::new(
        spring.x,
        spring.y,
        rng.between(160.0, 200.0),
        rng.bits(),
    )];
    let points: Vec<(f32, f32)> = places.iter().map(|place| (place.x, place.y)).collect();
    let river = River::through(&points, rng.between(12.0, 18.0));

    // The hamlet stands back from the bend of the river nearest the middle.
    let nearest = (1..river.line.len() - 1)
        .min_by(|&a, &b| river.line[a].length().total_cmp(&river.line[b].length()))
        .expect("a river longer than two points");
    let along = (river.line[nearest + 1] - river.line[nearest - 1]).normalize();
    let away = along.perp() * rng.sign();
    let back = rng.between(HAMLET_BACK.0, HAMLET_BACK.1);
    let site = river.line[nearest] + away * back;

    // Mountains, lakes and woods: each where there is room for it, or not
    // at all.
    let spot = |rng: &mut Rng, radius: f32, room: f32, taken: &[&[Blob]]| {
        (0..40).find_map(|_| {
            let centre = Vec2::new(
                rng.between(-COUNTRY_REACH, COUNTRY_REACH),
                rng.between(-COUNTRY_REACH, COUNTRY_REACH),
            );
            let clear = centre.distance(site) > radius + room
                && river.distance(centre) > radius + 60.0
                && (taken.iter().copied().flatten())
                    .all(|blob| blob.centre.distance(centre) > blob.radius + radius + 80.0);
            clear.then(|| Blob::new(centre.x, centre.y, radius, rng.bits()))
        })
    };
    for _ in 0..2 + rng.below(3) {
        let radius = rng.between(100.0, 180.0);
        let blob = spot(rng, radius, HAMLET_ROOM, &[&mountains, &lakes]);
        mountains.extend(blob);
    }
    for _ in 0..rng.below(3) {
        let radius = rng.between(80.0, 200.0);
        let blob = spot(rng, radius, HAMLET_ROOM, &[&mountains, &lakes]);
        lakes.extend(blob);
    }
    let mut woods = Vec::new();
    for _ in 0..5 + rng.below(4) {
        let radius = rng.between(70.0, 130.0);
        let blob = spot(rng, radius, 150.0, &[&woods]);
        woods.extend(blob);
    }

    let mut terrain = Terrain {
        mountains,
        lakes,
        rivers: vec![river],
        trees: Vec::new(),
    };
    let reach = Vec2::splat(COUNTRY_REACH);
    terrain.plant(&woods, rng.bits(), -reach, reach, 650);
    Country {
        terrain,
        site,
        along,
        away,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::curve::Bezier;

    fn line(from: (f32, f32), to: (f32, f32)) -> Path {
        Path::along(&Bezier::straight(from.into(), to.into()), 0.0)
    }

    #[test]
    fn flat_ground_is_land_everywhere() {
        let terrain = Terrain::default();
        assert!(terrain.is_flat());
        assert_eq!(terrain.ground_at(Vec2::new(1090.0, 870.0)), Ground::Land);
        assert!(
            terrain
                .over_water(&line((0.0, 0.0), (500.0, 0.0)))
                .is_empty()
        );
        assert_eq!(terrain.rock_under(&line((0.0, 0.0), (500.0, 0.0))), None);
    }

    #[test]
    fn demo_has_water_rock_and_dry_land_under_the_town() {
        let terrain = demo();
        assert_eq!(terrain.ground_at(Vec2::new(1090.0, 870.0)), Ground::Water);
        assert_eq!(terrain.ground_at(Vec2::new(-330.0, -190.0)), Ground::Rock);
        // The spring of the river is under the mountain.
        assert_eq!(terrain.ground_at(Vec2::new(-300.0, -120.0)), Ground::Rock);
        assert_eq!(terrain.ground_at(Vec2::new(-150.0, 470.0)), Ground::Water);

        // Every junction of the demo town is on dry land.
        for row in 0..6 {
            for column in 0..6 {
                let junction = Vec2::new(column as f32, row as f32) * 150.0;
                assert!(terrain.is_dry(junction, 20.0), "junction at {junction}");
            }
        }
        // The river cuts off the south-west corner: one bridge on the road
        // down the west side and one on the road along the south.
        let west = terrain.over_water(&line((0.0, 600.0), (0.0, 750.0)));
        let south = terrain.over_water(&line((0.0, 750.0), (150.0, 750.0)));
        for bridges in [&west, &south] {
            assert_eq!(bridges.len(), 1, "{bridges:?}");
            let (from, to) = bridges[0];
            assert!(
                from > 15.0 && to < 135.0,
                "bridge too near a junction: {bridges:?}"
            );
            assert!((14.0..40.0).contains(&(to - from)), "{bridges:?}");
        }
        assert!(
            terrain
                .over_water(&line((150.0, 0.0), (150.0, 750.0)))
                .is_empty()
        );
    }

    #[test]
    fn a_line_into_a_lake_is_over_water_to_its_end_and_one_over_a_mountain_hits_rock() {
        let terrain = demo();
        let into_lake = line((1090.0, 500.0), (1090.0, 870.0));
        let wet = terrain.over_water(&into_lake);
        assert_eq!(wet.len(), 1);
        assert!(wet[0].0 > 50.0 && wet[0].1 == into_lake.length(), "{wet:?}");

        let over_the_top = line((-700.0, -190.0), (0.0, -190.0));
        let hit = terrain
            .rock_under(&over_the_top)
            .expect("a mountain in the way");
        assert!(hit.x < -330.0 && terrain.ground_at(hit) == Ground::Rock);
    }

    #[test]
    fn trees_stand_on_dry_land_and_are_the_same_every_time() {
        let terrain = demo();
        assert!(terrain.trees.len() > 600, "{} trees", terrain.trees.len());
        for tree in &terrain.trees {
            assert_eq!(terrain.ground_at(tree.pos), Ground::Land);
        }
        let again = demo();
        let places = |terrain: &Terrain| -> Vec<Vec2> {
            terrain.trees.iter().map(|tree| tree.pos).collect()
        };
        assert_eq!(places(&terrain), places(&again));
    }

    #[test]
    fn a_made_up_country_has_a_river_by_dry_land_for_the_hamlet() {
        for seed in 0..50 {
            let country = country(&mut Rng::new(seed));
            let terrain = &country.terrain;
            assert_eq!(terrain.rivers.len(), 1);
            assert!(!terrain.mountains.is_empty());
            assert!(terrain.is_dry(country.site, 100.0), "seed {seed}");
            let river = terrain.rivers[0].distance(country.site);
            assert!(river > HAMLET_BACK.0 - 60.0, "seed {seed}: {river} m");
            for blob in terrain.mountains.iter().chain(&terrain.lakes).skip(1) {
                assert!(blob.centre.distance(country.site) > blob.radius + 200.0);
            }
            for tree in &terrain.trees {
                assert_eq!(terrain.ground_at(tree.pos), Ground::Land);
            }
        }
    }

    #[test]
    fn the_same_dice_make_the_same_country() {
        let outline = |seed| {
            let country = country(&mut Rng::new(seed));
            let terrain = country.terrain;
            (
                terrain.rivers[0].line.clone(),
                terrain.trees.len(),
                country.site,
            )
        };
        assert_eq!(outline(3), outline(3));
        assert_ne!(outline(3), outline(4));
    }
}
