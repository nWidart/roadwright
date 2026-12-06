//! The gates at the edge of the town, for the page: where each stands and
//! the town it leads to, the switch that opens or shuts them, the
//! crossings so far today, the through drivers and their usual way. The
//! rules are in `sim::town::gate` and `sim::town::through`.

use sim::town::BEARABLE_COMMUTE;
use wasm_bindgen::prelude::*;

use crate::Sim;

/// How many numbers `Sim::gates` gives for each gate.
const FLOATS_PER_GATE: usize = 5;

/// How many numbers `Sim::gates` gives for each gate.
#[wasm_bindgen]
pub fn floats_per_gate() -> usize {
    FLOATS_PER_GATE
}

/// A crossing in good time takes up to this many times as long as on
/// empty roads.
#[wasm_bindgen]
pub fn good_time() -> f32 {
    BEARABLE_COMMUTE
}

#[wasm_bindgen]
impl Sim {
    /// The gates of the town, in their order. `gate_names` then says the
    /// town each leads to. For each: x, y of its middle; x, y of the unit
    /// direction along the road it stands across; and 1 if it is open,
    /// else 0.
    pub fn gates(&self) -> Vec<f32> {
        let laid_out = |gate: &sim::town::Gate| -> [f32; FLOATS_PER_GATE] {
            [
                gate.pos.x,
                gate.pos.y,
                gate.heading.x,
                gate.heading.y,
                f32::from(u8::from(gate.open)),
            ]
        };
        self.town.gates().iter().flat_map(laid_out).collect()
    }

    /// The town that each gate leads to, in the order of `gates`.
    pub fn gate_names(&self) -> Vec<String> {
        let names = self.town.gates().iter().map(|gate| gate.name().to_string());
        names.collect()
    }

    /// Opens or shuts every gate at once: through drivers only cross while
    /// both are open, so one open gate alone would do nothing. A plain
    /// setting of the town, saved with it, and not a change to undo.
    pub fn set_gates_open(&mut self, open: bool) {
        for gate in 0..self.town.gates().len() {
            self.town.set_gate_open(gate, open);
        }
    }

    /// The crossings by through drivers that have ended so far today: all
    /// of them, how many were in good time (see `good_time`) and how many
    /// in fair time, and the metres of road they would pay
    /// at midnight, with free build off.
    pub fn crossings_today(&self) -> Vec<u32> {
        let crossings = self.town.crossings_today(self.world.tick());
        let toll = crossings.toll();
        vec![
            crossings.all,
            crossings.in_good_time,
            crossings.in_fair_time,
            toll,
        ]
    }

    /// How many through drivers there are, on the road or not. Their
    /// number is fitted to the town while the gates are open.
    pub fn through_drivers(&self) -> usize {
        self.town.through_drivers()
    }

    /// The way that most through drivers who come in by the gate at
    /// `gate` in the list usually take to the other, as x, y pairs. Empty
    /// while nobody has crossed from there, or the roads no longer make
    /// their way.
    pub fn usual_way_through(&self, gate: usize) -> Vec<f32> {
        let way = self.town.usual_way_through(self.world.graph(), gate);
        let points = way.into_iter().flatten();
        points.flat_map(|point| [point.x, point.y]).collect()
    }
}

#[cfg(test)]
mod tests {
    use sim::budget::{TOLL_IN_FAIR_TIME, TOLL_IN_GOOD_TIME};
    use sim::town::DAY;
    use sim::world::DT;

    use super::*;

    /// The steps in a day.
    const STEPS_A_DAY: usize = (DAY / DT) as usize;

    /// Whether each gate is open, as `gates` says.
    fn open(sim: &Sim) -> Vec<bool> {
        let gates = sim.gates();
        gates
            .chunks(FLOATS_PER_GATE)
            .map(|gate| gate[4] == 1.0)
            .collect()
    }

    /// Steps until the day that `last_day` tells of changes.
    fn to_midnight(sim: &mut Sim) {
        let day = sim.last_day().first().copied();
        while sim.last_day().first().copied() == day {
            sim.step();
        }
    }

    #[test]
    fn the_page_is_told_of_two_shut_gates_that_lead_to_two_towns() {
        let sim = Sim::new();
        let gates = sim.gates();
        assert_eq!(gates.len(), 2 * floats_per_gate());
        assert_eq!(open(&sim), [false, false]);
        for gate in gates.chunks(FLOATS_PER_GATE) {
            // Across a road, lying some way.
            assert!(sim.road_at(gate[0], gate[1], 6.0) >= 0);
            assert!((gate[2].hypot(gate[3]) - 1.0).abs() < 1e-3);
        }
        let names = sim.gate_names();
        assert!(names.len() == 2 && names[0] != names[1] && !names[0].is_empty());
        assert_eq!(sim.crossings_today(), [0, 0, 0, 0]);
        assert_eq!(sim.through_drivers(), 0);
        assert!(sim.usual_way_through(0).is_empty() && sim.usual_way_through(2).is_empty());
    }

    #[test]
    fn the_switch_opens_both_gates_and_the_day_pays_for_the_crossings_the_page_counted() {
        let mut sim = Sim::new();
        sim.set_gates_open(true);
        assert_eq!(open(&sim), [true, true]);
        while sim.crossings_today()[0] == 0 {
            sim.step();
        }
        assert!(sim.through_drivers() >= 3);
        // A way in from the gate of the first crossing, from gate to gate.
        let gates = sim.gates();
        let from = sim.town.crossings()[0].from;
        let way = sim.usual_way_through(from);
        assert!(way.len() >= 4 && way.len().is_multiple_of(2));
        let near = |at: &[f32], gate: usize| {
            let gate = &gates[gate * FLOATS_PER_GATE..];
            (at[0] - gate[0]).hypot(at[1] - gate[1]) < 10.0
        };
        assert!(near(&way[..2], from) && near(&way[way.len() - 2..], 1 - from));

        // Just before midnight the page has counted what the day pays.
        let mut today = sim.crossings_today();
        let day = sim.last_day().first().copied();
        while sim.last_day().first().copied() == day {
            today = sim.crossings_today();
            sim.step();
        }
        let [all, good, fair, toll] = today[..] else {
            panic!("four numbers");
        };
        assert_eq!(toll, good * TOLL_IN_GOOD_TIME + fair * TOLL_IN_FAIR_TIME);
        assert_eq!(sim.last_day()[4..], [all, good, fair, toll]);
        assert_eq!(sim.crossings_today()[0], 0);

        // Shut, they let those in town finish, and nobody new comes: the
        // day after holds no crossings.
        sim.set_gates_open(false);
        assert_eq!(open(&sim), [false, false]);
        to_midnight(&mut sim);
        for _ in 0..STEPS_A_DAY - 1 {
            sim.step();
            assert_eq!(sim.crossings_today()[0], 0);
        }
        assert!(sim.usual_way_through(from).len() >= 4, "habits stay");
    }
}
