//! Which bay each parked car stands in, and how a car that arrives turns
//! into it: a port of `app/src/map/parking.ts`.
use super::StreetLife;
use crate::PackedFloats;
use sim::world::DT;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

/// Half the length of a car, a van and a truck, m.
const HALF: [f64; 3] = [2.25, 3.25, 5.25];
/// How long a vehicle takes to turn in at most, s.
const LONGEST: f64 = 5.;

/// Where vehicles stand on one plot, on the map. `lots.json` has the places
/// for each look of a building: turn and move them with it.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ParkingLot {
    /// As in `MapDetails.parking_plots`.
    pub plot: u32,
    /// The way that parked cars point, in radians.
    pub heading: f32,
    /// x and y of the middle of each bay.
    pub bays: PackedFloats,
    pub loading: Option<LoadingBay>,
}

/// Where a truck or a van stands that brings or fetches goods.
#[derive(Clone, Copy, Debug, uniffi::Record)]
pub struct LoadingBay {
    pub x: f32,
    pub y: f32,
    pub heading: f32,
}

/// Rows for the vehicles that stand on the lots, laid out as those of
/// `Status`, so that the same code can draw them.
#[derive(Clone, Debug, uniffi::Record)]
pub struct ParkedVehicles {
    /// As `Status.positions`.
    pub positions: PackedFloats,
    /// As `Status.motion`.
    pub motion: PackedFloats,
}

#[derive(Default)]
struct Lot {
    heading: f64,
    bays: Vec<[f64; 2]>,
    loading: Option<LoadingBay>,
    /// Who stands in each bay. Everybody keeps a bay while others leave.
    slots: Vec<Option<u32>>,
    entering: Vec<Arrival>,
    delivery: Option<Arrival>,
}

#[derive(Clone, Copy)]
struct Arrival {
    paint: u32,
    class: usize,
    at: [f64; 2],
    heading: f64,
    start: f64,
}

/// The parked cars of a town, from one look at its streets to the next.
#[derive(Default, uniffi::Object)]
pub struct Parking(Mutex<Vec<(u32, Lot)>>);

#[uniffi::export]
impl Parking {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Say where vehicles stand, after each change of the buildings. Cars on
    /// a plot that stays keep their bays.
    pub fn set_lots(&self, lots: Vec<ParkingLot>) {
        let mut all = self.0.lock().unwrap();
        let mut before: HashMap<u32, Lot> = all.drain(..).collect();
        all.extend(lots.into_iter().map(|lot| {
            let bays: Vec<_> = (lot.bays.as_chunks::<2>().0.iter())
                .map(|bay| bay.map(f64::from))
                .collect();
            let mut slots = before.remove(&lot.plot).unwrap_or_default().slots;
            slots.resize(bays.len(), None);
            let next = Lot {
                heading: lot.heading.into(),
                bays,
                loading: lot.loading,
                slots,
                ..Lot::default()
            };
            (lot.plot, next)
        }));
    }

    /// Where vehicles stand now, and where they are a step later. `life` has
    /// those in view: on other plots nobody shows.
    pub fn vehicles(&self, life: StreetLife) -> ParkedVehicles {
        let mut lots = self.0.lock().unwrap();
        fill(&mut lots, &life);
        rows(&lots, life.time, |_| true)
    }

    /// As `vehicles`, without those that have just turned in: these stay
    /// where they are until the next look.
    pub fn standing(&self, life: StreetLife) -> ParkedVehicles {
        let mut lots = self.0.lock().unwrap();
        fill(&mut lots, &life);
        rows(&lots, life.time, |arrival| arrival.is_none())
    }

    /// Those that `standing` left out, at a time in the town. They are few,
    /// so it is quick enough for every frame.
    pub fn arriving(&self, time: f32) -> ParkedVehicles {
        rows(&self.0.lock().unwrap(), time, |arrival| arrival.is_some())
    }
}

/// Each vehicle that `shows`, given its arrival if it has just turned in.
fn rows(
    lots: &[(u32, Lot)],
    time: f32,
    shows: impl Fn(Option<&Arrival>) -> bool,
) -> ParkedVehicles {
    let now = f64::from(time);
    let next = now + f64::from(DT);
    let (mut positions, mut motion) = (Vec::new(), Vec::new());
    let mut show = |paint: u32, class, bay, heading, from: Option<&Arrival>| {
        if !shows(from) {
            return;
        }
        let pose = |time| pull_in(bay, heading, class, time, from).map(|v| v as f32);
        let [x, y, heading] = pose(next);
        positions.extend([x, y, heading, paint as f32, class as f32]);
        let [x, y, heading] = pose(now);
        motion.extend([x, y, heading, 0., 0.]);
    };
    for (_, lot) in lots {
        for (slot, &bay) in lot.slots.iter().zip(&lot.bays) {
            let Some(id) = *slot else { continue };
            let from = lot.entering.iter().find(|car| car.paint == id);
            show(id, 0, bay, lot.heading, from);
        }
        if let (Some(truck), Some(bay)) = (&lot.delivery, lot.loading) {
            let at = [bay.x, bay.y].map(f64::from);
            show(
                truck.paint,
                truck.class,
                at,
                bay.heading.into(),
                Some(truck),
            );
        }
    }
    ParkedVehicles {
        positions: positions.into(),
        motion: motion.into(),
    }
}

/// Gives everybody who is in a building a bay, as far as there are any.
fn fill(lots: &mut [(u32, Lot)], life: &StreetLife) {
    let mut people: HashMap<u32, Vec<u32>> = HashMap::new();
    for &[plot, paint] in life.parked.as_chunks::<2>().0 {
        people.entry(plot as u32).or_default().push(paint as u32);
    }
    let mut arrivals: HashMap<u32, Vec<Arrival>> = HashMap::new();
    for &[plot, paint, class, x, y, heading, start] in life.arrivals.as_chunks::<7>().0 {
        arrivals.entry(plot as u32).or_default().push(Arrival {
            paint: paint as u32,
            class: (class as usize).min(HALF.len() - 1),
            at: [x.into(), y.into()],
            heading: heading.into(),
            start: start.into(),
        });
    }
    for (plot, lot) in lots {
        let mut inside = people.remove(plot).unwrap_or_default();
        let (cars, trucks): (Vec<_>, Vec<_>) = (arrivals.remove(plot).unwrap_or_default())
            .into_iter()
            .partition(|car| car.class == 0);
        lot.entering = cars;
        lot.delivery = trucks.last().copied();
        for slot in &mut lot.slots {
            let Some(id) = *slot else { continue };
            match inside.iter().position(|&other| other == id) {
                Some(at) => _ = inside.remove(at),
                None => *slot = None,
            }
        }
        // A full lot shows a sample. Give a new arrival a visible space.
        let enters = |id: u32| lot.entering.iter().any(|car| car.paint == id);
        for id in inside {
            let mut free = lot.slots.iter().position(Option::is_none);
            if free.is_none() && enters(id) {
                free = (lot.slots.iter()).position(|slot| slot.is_some_and(|other| !enters(other)));
            }
            if let Some(at) = free {
                lot.slots[at] = Some(id);
            }
        }
    }
}

/// The front bumper and the heading of a vehicle that stands in a bay, or
/// is still on its way there. It turns about its middle.
fn pull_in(
    [mut x, mut y]: [f64; 2],
    mut heading: f64,
    class: usize,
    time: f64,
    from: Option<&Arrival>,
) -> [f64; 3] {
    let half = HALF[class];
    if let Some(car) = from.filter(|car| time < car.start + LONGEST) {
        let way = [car.heading.cos(), car.heading.sin()];
        let end = [heading.cos(), heading.sin()];
        let start = [0, 1].map(|k| car.at[k] - half * way[k]);
        let distance = (x - start[0]).hypot(y - start[1]);
        let t = ((time - car.start) / LONGEST.min(1. + distance / 5.)).clamp(0., 1.);
        let (u, reach) = (1. - t, distance * 0.4);
        let [(px, vx), (py, vy)] = [(0, x), (1, y)].map(|(k, b)| {
            let a = start[k];
            let (c, e) = (a + reach * way[k], b - reach * end[k]);
            (
                u * u * u * a + 3. * u * u * t * c + 3. * u * t * t * e + t * t * t * b,
                u * u * (c - a) + 2. * u * t * (e - c) + t * t * (b - e),
            )
        });
        (x, y, heading) = (px, py, vy.atan2(vx));
    }
    [x + half * heading.cos(), y + half * heading.sin(), heading]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn parking(heading: f32, bays: &[f32], loading: bool) -> Arc<Parking> {
        let parking = Parking::new();
        parking.set_lots(vec![ParkingLot {
            plot: 5,
            heading,
            bays: bays.to_vec().into(),
            loading: loading.then_some(LoadingBay {
                x: 0.,
                y: 0.,
                heading,
            }),
        }]);
        parking
    }

    /// Paint, class, x and y of each vehicle at a time.
    fn look(parking: &Parking, people: &[f32], arrivals: &[f32], time: f32) -> Vec<[f32; 4]> {
        places(parking.vehicles(life(people, arrivals, time)))
    }

    fn life(people: &[f32], arrivals: &[f32], time: f32) -> StreetLife {
        StreetLife {
            parked: people.to_vec().into(),
            arrivals: arrivals.to_vec().into(),
            queues: Vec::new(),
            time,
        }
    }

    fn places(shown: ParkedVehicles) -> Vec<[f32; 4]> {
        let motion = shown.motion.as_chunks::<5>().0.iter();
        (motion.zip(shown.positions.as_chunks::<5>().0))
            .map(|(before, now)| [now[3], now[4], before[0], before[1]])
            .collect()
    }

    // The three tests of app/test/parking.test.mjs.
    #[test]
    fn an_arrival_turns_off_the_road_and_keeps_its_bay() {
        let parking = parking(PI, &[0., 4., 0., -4.], false);
        let arrival = [5., 2., 0., 10., 0., FRAC_PI_2, 3.];
        let car = |time| {
            let all = look(&parking, &[5., 1., 5., 2.], &arrival, time);
            *all.iter().find(|car| car[0] == 2.).unwrap()
        };
        assert!((car(3.)[2] - 10.).abs() < 1e-5);
        assert!(car(4.)[2] < 10. && car(4.)[2] > 0.);
        let parked = car(10.);
        assert!((parked[3] + 4.).abs() < 1e-5);
        // It stays there when the first car leaves.
        assert_eq!(look(&parking, &[5., 2.], &[], 11.), [parked]);
        assert!(look(&parking, &[], &[], 12.).is_empty());
    }

    #[test]
    fn a_truck_unloads_beside_the_cars() {
        let parking = parking(PI, &[0., 4.], true);
        let truck = [5., 9., 2., 12., 0., 1., 0.];
        let all = look(&parking, &[5., 1., 5., 2.], &truck, 6.);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1][..2], [9., 2.]);
        assert!(all[1][3].abs() < 1e-5);
        assert_eq!(look(&parking, &[5., 1.], &[], 30.).len(), 1);
    }

    #[test]
    fn a_full_lot_shows_a_driver_who_arrives() {
        let parking = parking(0., &[0., 4.], false);
        look(&parking, &[5., 1.], &[], 0.);
        let arrival = [5., 2., 0., -10., 0., 0., 0.];
        let paints = |all: Vec<[f32; 4]>| all.iter().map(|car| car[0]).collect::<Vec<_>>();
        assert_eq!(
            paints(look(&parking, &[5., 1., 5., 2.], &arrival, 2.)),
            [2.]
        );
        assert_eq!(paints(look(&parking, &[5., 1.], &[], 6.)), [1.]);
    }

    #[test]
    fn those_who_stand_and_those_who_arrive_are_everybody() {
        let bays = [0., 4., 0., 8., 0., 12.];
        let (one, two) = (parking(PI, &bays, true), parking(PI, &bays, true));
        let people = [5., 1., 5., 2., 5., 3.];
        let arrivals = [[5., 2., 0., 10., 0., 0., 3.], [5., 9., 2., 12., 0., 1., 3.]].concat();
        let standing = places(one.standing(life(&people, &arrivals, 3.)));
        assert_eq!(
            standing.iter().map(|car| car[0]).collect::<Vec<_>>(),
            [1., 3.]
        );
        for time in [3., 4., 20.] {
            let mut all = [standing.clone(), places(one.arriving(time))].concat();
            all.sort_by(|a, b| a[0].total_cmp(&b[0]));
            assert_eq!(all, look(&two, &people, &arrivals, time));
        }
    }

    #[test]
    fn cars_keep_their_bays_when_another_building_goes_up() {
        let parking = parking(0., &[0., 4., 0., 8.], false);
        look(&parking, &[5., 1., 5., 2.], &[], 0.);
        let before = look(&parking, &[5., 2.], &[], 1.);
        let lot = |plot, y: f32| ParkingLot {
            plot,
            heading: 0.,
            bays: vec![0., y, 0., y + 4.].into(),
            loading: None,
        };
        parking.set_lots(vec![lot(7, 40.), lot(5, 4.)]);
        assert_eq!(look(&parking, &[5., 2.], &[], 2.), before);
    }
}
