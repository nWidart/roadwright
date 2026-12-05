//! Car-following with the Intelligent Driver Model (Treiber, Hennecke and
//! Helbing, 2000): one acceleration from the driver's own speed, the speed
//! they want, and the gap and closing speed to the vehicle ahead.

#[derive(Clone, Copy, Debug)]
pub struct IdmParams {
    /// Strongest acceleration the driver uses, m/s².
    pub max_accel: f32,
    /// Braking the driver finds comfortable, m/s².
    pub comfort_decel: f32,
    /// Time gap the driver keeps to the vehicle ahead, s.
    pub time_headway: f32,
    /// Bumper-to-bumper gap kept at standstill, m.
    pub min_gap: f32,
}

impl Default for IdmParams {
    fn default() -> Self {
        Self {
            max_accel: 1.5,
            comfort_decel: 2.0,
            time_headway: 1.5,
            min_gap: 2.0,
        }
    }
}

/// The vehicle ahead, as the driver sees it.
#[derive(Clone, Copy, Debug)]
pub struct Leader {
    /// Bumper-to-bumper distance, m. Zero or negative means touching.
    pub gap: f32,
    pub speed: f32,
}

/// Gaps are floored here so a touching leader gives a very large but finite
/// braking term instead of a division by zero.
const SMALLEST_GAP: f32 = 0.01;

/// Acceleration in m/s² for a driver at `speed` who wants `desired_speed`.
pub fn acceleration(
    params: &IdmParams,
    speed: f32,
    desired_speed: f32,
    leader: Option<Leader>,
) -> f32 {
    // (v / v0)^4, by squaring twice: identical results on every platform.
    let ratio_squared = (speed / desired_speed) * (speed / desired_speed);
    // Plain IDM brakes without limit when far above the desired speed, for
    // example on entering a slower street. Hold that to comfortable braking.
    let free_road =
        (1.0 - ratio_squared * ratio_squared).max(-params.comfort_decel / params.max_accel);

    let interaction = leader.map_or(0.0, |leader| {
        let closing_speed = speed - leader.speed;
        let braking_term =
            speed * closing_speed / (2.0 * (params.max_accel * params.comfort_decel).sqrt());
        let desired_gap = params.min_gap + (speed * params.time_headway + braking_term).max(0.0);
        let ratio = desired_gap / leader.gap.max(SMALLEST_GAP);
        ratio * ratio
    });

    params.max_accel * (free_road - interaction)
}

/// Advances one time step at constant acceleration. Returns the distance
/// travelled and the new speed. A vehicle that brakes to a stop inside the
/// step covers only its stopping distance and does not reverse.
pub fn integrate(speed: f32, accel: f32, dt: f32) -> (f32, f32) {
    let new_speed = speed + accel * dt;
    if new_speed < 0.0 {
        (-0.5 * speed * speed / accel, 0.0)
    } else {
        (speed * dt + 0.5 * accel * dt * dt, new_speed)
    }
}

/// Shortest time in which a vehicle at `speed` can cover `distance`, by
/// accelerating at `accel` until it reaches `top_speed`. A vehicle already
/// above `top_speed` is taken to hold its speed.
pub fn time_to_cover(distance: f32, speed: f32, accel: f32, top_speed: f32) -> f32 {
    if distance <= 0.0 {
        return 0.0;
    }
    let top_speed = top_speed.max(speed);
    let distance_to_top = (top_speed * top_speed - speed * speed) / (2.0 * accel);
    if distance_to_top >= distance {
        ((speed * speed + 2.0 * accel * distance).sqrt() - speed) / accel
    } else {
        (top_speed - speed) / accel + (distance - distance_to_top) / top_speed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_to_cover_accelerates_then_cruises() {
        // From rest at 2 m/s²: 100 m takes 10 s when the top speed is out of reach.
        assert!((time_to_cover(100.0, 0.0, 2.0, 50.0) - 10.0).abs() < 1e-4);
        // Top speed 10 m/s: 5 s and 25 m to get there, then 75 m at 10 m/s.
        assert!((time_to_cover(100.0, 0.0, 2.0, 10.0) - 12.5).abs() < 1e-4);
        // Already faster than the top speed: holds its speed.
        assert!((time_to_cover(100.0, 20.0, 2.0, 10.0) - 5.0).abs() < 1e-4);
        assert_eq!(time_to_cover(0.0, 3.0, 2.0, 10.0), 0.0);
        assert_eq!(time_to_cover(-1.0, 0.0, 2.0, 10.0), 0.0);
    }

    const DT: f32 = 0.1;

    #[test]
    fn free_road_reaches_but_never_exceeds_desired_speed() {
        let params = IdmParams::default();
        let desired = 13.9;
        let mut speed = 0.0;
        for _ in 0..1200 {
            let accel = acceleration(&params, speed, desired, None);
            speed = integrate(speed, accel, DT).1;
            assert!(speed <= desired + 1e-3, "overshot to {speed}");
        }
        assert!(speed > 0.99 * desired, "only reached {speed}");
    }

    #[test]
    fn stops_behind_a_stationary_leader_with_comfortable_braking() {
        let params = IdmParams::default();
        let mut speed = 15.0;
        let mut gap = 200.0;
        let mut hardest_braking: f32 = 0.0;
        for _ in 0..1200 {
            let accel = acceleration(&params, speed, 15.0, Some(Leader { gap, speed: 0.0 }));
            let (distance, new_speed) = integrate(speed, accel, DT);
            gap -= distance;
            speed = new_speed;
            hardest_braking = hardest_braking.max(-accel);
            assert!(gap > 0.0, "hit the leader");
        }
        assert!(speed < 0.05, "still moving at {speed}");
        assert!((gap - params.min_gap).abs() < 0.1, "stopped {gap} m back");
        assert!(
            hardest_braking < 1.5 * params.comfort_decel,
            "braked at {hardest_braking}"
        );
    }

    #[test]
    fn settles_at_the_equilibrium_gap_behind_a_steady_leader() {
        let params = IdmParams::default();
        let (leader_speed, desired): (f32, f32) = (10.0, 20.0);
        let mut speed = 0.0;
        let mut gap = 50.0;
        for _ in 0..6000 {
            let leader = Some(Leader {
                gap,
                speed: leader_speed,
            });
            let accel = acceleration(&params, speed, desired, leader);
            let (distance, new_speed) = integrate(speed, accel, DT);
            gap += leader_speed * DT - distance;
            speed = new_speed;
        }
        // Zero acceleration at the leader's speed solves to this gap.
        let expected = (params.min_gap + leader_speed * params.time_headway)
            / (1.0 - (leader_speed / desired).powi(4)).sqrt();
        assert!((speed - leader_speed).abs() < 0.05, "speed {speed}");
        assert!(
            (gap - expected).abs() < 0.2,
            "gap {gap}, expected {expected}"
        );
    }
}
