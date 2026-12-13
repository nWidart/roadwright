use super::*;

#[test]
fn every_lane_has_a_line_and_a_delay_and_busy_ones_lose_time() {
    let mut sim = demo_sim();
    let lanes = shapes(&sim.lanes(), 1, 0);
    // Two lanes to each of the sixty roads of the demo town.
    assert_eq!(lanes, 120);
    assert!(sim.lane_delays().iter().all(|&delay| delay == 0.0));

    // 9 am on the second day, once most residents have a shift.
    for _ in 0..steps_per_day() + steps_per_day() / 8 {
        sim.step();
    }
    let delays = sim.lane_delays();
    assert_eq!(delays.len(), lanes);
    let slow = delays.iter().filter(|&&delay| delay > 2.0).count();
    assert!(slow >= 3, "only {slow} lanes lost time: {delays:?}");
    assert!(delays.iter().all(|&delay| (0.0..600.0).contains(&delay)));
}

#[test]
fn the_worst_junctions_of_the_demo_town_come_worst_first() {
    let mut sim = demo_sim();
    assert!(sim.worst_junctions(5).is_empty());

    // Into the thick of the morning rush hour.
    for _ in 0..3000 {
        sim.step();
    }
    let worst = sim.worst_junctions(5);
    assert_eq!(worst.len() % 4, 0);
    let lost: Vec<f32> = worst.chunks(4).map(|junction| junction[3]).collect();
    assert!(!lost.is_empty() && lost.len() <= 5, "{worst:?}");
    assert!(lost.windows(2).all(|pair| pair[0] >= pair[1]), "{lost:?}");
}
