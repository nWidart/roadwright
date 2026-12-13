//! Lane changes with MOBIL, "minimizing overall braking induced by lane
//! changes" (Kesting, Treiber and Helbing, 2007). It pairs with the car
//! following of `idm`: a driver weighs what they would gain in acceleration
//! in the other lane against what the drivers behind would lose, and never
//! moves over in front of someone who would have to brake hard.

/// How a driver weighs a lane change.
#[derive(Clone, Copy, Debug)]
pub struct MobilParams {
    /// How much the driver cares about what others lose, from 0 for not at
    /// all to 1 for as much as about their own gain.
    pub politeness: f32,
    /// The least gain worth changing lanes for, m/s².
    pub threshold: f32,
    /// The hardest the driver may have to brake in their new lane, m/s².
    pub safe_braking: f32,
    /// The most a driver who needs the lane may ask of the one behind, m/s².
    pub comfort_braking: f32,
    /// For a change by choice, the driver behind may only have to ease off,
    /// about what lifting off the pedal gives, m/s².
    pub give_way_braking: f32,
    /// Traffic keeps right: a change to the left needs this much more gain,
    /// and one to the right this much less, m/s².
    pub keep_right: f32,
    /// Outside a built-up area drivers keep as far right as they can (art.
    /// 9.3.1) and move back right after passing (art. 16.6): a change to
    /// the right needs this much less gain again there, m/s². So a driver
    /// moves right even for a small loss. It stays below twice the
    /// threshold plus `keep_right`, so that no gain is enough to move both
    /// left and back right.
    pub back_right: f32,
}

impl Default for MobilParams {
    fn default() -> Self {
        Self {
            politeness: 0.3,
            threshold: 0.2,
            safe_braking: 4.0,
            comfort_braking: crate::idm::IdmParams::default().comfort_decel,
            give_way_braking: 1.0,
            keep_right: 0.2,
            back_right: 0.3,
        }
    }
}

/// A driver's acceleration as things are and as they would be after the
/// change, m/s².
#[derive(Clone, Copy, Debug)]
pub struct Accels {
    pub now: f32,
    pub after: f32,
}

impl Accels {
    fn gain(&self) -> f32 {
        self.after - self.now
    }
}

/// What a driver has to do about the lane beside them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urge {
    /// Change if it is worth it.
    Free,
    /// Prefer the left lane while someone is joining from the right.
    MakeRoom,
    /// Change as soon as it is safe: their way on is from that side.
    Must,
    /// Stay: their way on is from this lane and not from that one.
    Stay,
}

/// One lane change that a driver thinks about.
#[derive(Clone, Copy, Debug)]
pub struct Change {
    /// The driver who would change lanes.
    pub driver: Accels,
    /// The one who would be behind them in the other lane, if any.
    pub new_follower: Option<Accels>,
    /// The one behind them in their lane now, if any.
    pub old_follower: Option<Accels>,
    pub to_the_right: bool,
    /// Whether the road is outside a built-up area.
    pub outside_town: bool,
}

/// Whether the driver makes the change.
pub fn changes(params: &MobilParams, change: &Change, urge: Urge) -> bool {
    let braking = if urge == Urge::Must {
        params.comfort_braking
    } else {
        params.give_way_braking
    };
    let safe = change.driver.after >= -params.safe_braking
        && change
            .new_follower
            .is_none_or(|follower| follower.after >= -braking);
    if !safe {
        return false;
    }
    match urge {
        Urge::Must => true,
        Urge::Stay => false,
        Urge::Free | Urge::MakeRoom => {
            let others = change.new_follower.map_or(0.0, |f| f.gain())
                + change.old_follower.map_or(0.0, |f| f.gain());
            let back_right = if change.outside_town {
                params.back_right
            } else {
                0.0
            };
            let preferred = if urge == Urge::MakeRoom {
                !change.to_the_right
            } else {
                change.to_the_right
            };
            let bias = if preferred {
                -params.keep_right - back_right
            } else {
                params.keep_right
            };
            change.driver.gain() + params.politeness * others > params.threshold + bias
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accels(now: f32, after: f32) -> Accels {
        Accels { now, after }
    }

    /// Stuck behind a slow car, with an empty lane beside.
    fn overtaking(to_the_right: bool) -> Change {
        Change {
            driver: accels(-0.5, 1.0),
            new_follower: None,
            old_follower: Some(accels(-0.2, 0.0)),
            to_the_right,
            outside_town: false,
        }
    }

    #[test]
    fn a_driver_moves_over_to_get_past_a_slow_car() {
        let params = MobilParams::default();
        assert!(changes(&params, &overtaking(false), Urge::Free));
        // But not if their way on is from this lane.
        assert!(!changes(&params, &overtaking(false), Urge::Stay));
    }

    #[test]
    fn a_small_gain_is_not_worth_a_change_except_back_to_the_right() {
        let params = MobilParams::default();
        let small = |to_the_right| Change {
            driver: accels(0.0, 0.3),
            new_follower: None,
            old_follower: None,
            to_the_right,
            outside_town: false,
        };
        assert!(!changes(&params, &small(false), Urge::Free));
        assert!(changes(&params, &small(true), Urge::Free));
        // Nor is a change that costs nothing and gains nothing, to the left.
        let none = Change {
            driver: accels(0.5, 0.5),
            ..small(false)
        };
        assert!(!changes(&params, &none, Urge::Free));
    }

    /// Art. 9.3.1 and 16.6: outside a built-up area a driver moves back
    /// right even when the lane there is a little slower, but never so
    /// readily that the same gain would take them left again.
    #[test]
    fn outside_town_a_driver_moves_back_right_for_a_small_loss() {
        let params = MobilParams::default();
        let back_right = |outside_town| Change {
            driver: accels(0.5, 0.3),
            new_follower: None,
            old_follower: None,
            to_the_right: true,
            outside_town,
        };
        assert!(changes(&params, &back_right(true), Urge::Free));
        assert!(!changes(&params, &back_right(false), Urge::Free));
        let back_left = Change {
            driver: accels(0.3, 0.5),
            to_the_right: false,
            ..back_right(true)
        };
        assert!(!changes(&params, &back_left, Urge::Free));
        // At a busy ramp, leave the gap open instead of keeping right.
        assert!(!changes(&params, &back_right(true), Urge::MakeRoom));
        assert!(changes(&params, &back_left, Urge::MakeRoom));
        let most = 2.0 * params.threshold + params.keep_right;
        assert!(params.back_right + params.keep_right < most);
    }

    #[test]
    fn a_driver_does_not_cut_in_on_someone_who_would_brake_hard() {
        let params = MobilParams::default();
        let cutting_in = Change {
            new_follower: Some(accels(0.0, -5.0)),
            ..overtaking(false)
        };
        assert!(!changes(&params, &cutting_in, Urge::Free));
        // Not even one who has to change lanes.
        assert!(!changes(&params, &cutting_in, Urge::Must));
    }

    /// Art. 12.4: a lane change is a manoeuvre, so the driver gives way to
    /// those in the other lane. One who changes lanes by choice may make the
    /// driver behind brake only gently.
    #[test]
    fn a_free_lane_change_does_not_make_the_driver_behind_brake_more_than_gently() {
        let params = MobilParams::default();
        let cutting_in = |braking: f32| Change {
            new_follower: Some(accels(0.0, -braking)),
            ..overtaking(false)
        };
        assert!(changes(&params, &cutting_in(0.8), Urge::Free));
        assert!(!changes(&params, &cutting_in(1.5), Urge::Free));
        assert!(!changes(&params, &cutting_in(1.5), Urge::MakeRoom));
        assert!(changes(&params, &cutting_in(1.5), Urge::Must));
        assert!(changes(&params, &cutting_in(2.0), Urge::Must));
        assert!(!changes(&params, &cutting_in(2.01), Urge::Must));
        let slowing_down = Change {
            driver: accels(0.0, -3.5),
            ..cutting_in(1.5)
        };
        assert!(changes(&params, &slowing_down, Urge::Must));
    }

    #[test]
    fn a_polite_driver_stays_when_others_would_lose_more_than_they_gain() {
        let params = MobilParams::default();
        let selfish = Change {
            driver: accels(0.0, 0.6),
            new_follower: Some(accels(0.0, -0.9)),
            old_follower: None,
            to_the_right: false,
            outside_town: false,
        };
        assert!(!changes(&params, &selfish, Urge::Free));
        // One who has to change lanes goes if it is safe.
        assert!(changes(&params, &selfish, Urge::Must));
    }
}
