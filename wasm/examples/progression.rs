//! Reproduce docs/progression/README.md with the native game bindings.
use serde_json::json;
use sim::{
    catalogue::Model,
    save,
    town::{DAY, Town},
    world::{DT, World},
};
use sim_wasm::Sim;

#[test]
fn persistence_requires_the_same_junction() {
    let mut runs = [0; 2];
    let mut longest = 0;
    for sample in [[2, 0], [3, 1], [1, 2], [0, 2], [0, 2]] {
        observe(&mut runs, sample, &mut longest);
    }
    assert_eq!(longest, 3);
}

fn observe(runs: &mut [usize], counts: impl IntoIterator<Item = usize>, longest: &mut usize) {
    for (run, count) in runs.iter_mut().zip(counts) {
        *run = if count >= 2 { *run + 1 } else { 0 };
        *longest = (*longest).max(*run);
    }
}

fn street(game: &mut Sim, a: (i32, i32), b: (i32, i32), lanes: u8) -> bool {
    game.set_road_lanes(lanes, lanes);
    let speed = if lanes == 2 { 50. } else { 30. } / 3.6;
    let mut built = false;
    for (x, y) in [a, b] {
        built = game.road_click(x as f32, y as f32, 4., false, true, speed);
    }
    game.road_stop();
    if !built {
        eprintln!("Rejected {a:?} to {b:?} at L{}", game.city_level());
    }
    built
}

fn start() -> Sim {
    let mut game = Sim::new();
    assert!(street(&mut game, (75, 425), (500, 425), 1));
    assert!(street(&mut game, (265, 425), (265, 295), 1));
    for (model, x) in [
        (0, 105),
        (0, 140),
        (0, 175),
        (0, 210),
        (0, 245),
        (3, 285),
        (3, 325),
        (6, 365),
        (9, 440),
    ] {
        assert!(game.build_place(x as f32, if model == 9 { 410. } else { 440. }, model));
        game.build_end();
    }
    game
}

const ROWS: [i32; 6] = [425, 295, 555, 165, 685, 35];

fn expand(game: &mut Sim, plan: &str, row: usize, order: &[i32]) {
    let y = order[row];
    let near = order[row.saturating_sub(2)];
    let lanes = if plan == "avenue" { 2 } else { 1 };
    if y != 295 && plan != "separate" {
        street(game, (265, near), (265, y), 1);
    }
    street(game, (75, y), (500, y), lanes);
    if plan == "loop" {
        street(game, (500, near), (500, y), 1);
    }
    if plan == "ring" && row == 1 {
        eprintln!(
            "Roundabout built: {}",
            game.roundabout_build(265., 295., 5., 0)
        );
    }
}

fn place(game: &mut Sim, model: usize, y: i32, range: std::ops::Range<i32>) -> bool {
    let built = range.step_by(5).any(|x| {
        [15, -15]
            .into_iter()
            .any(|d| game.build_place(x as f32, (y + d) as f32, model))
    });
    if built {
        game.build_end();
    }
    built
}

fn fill(game: &mut Sim, order: &[i32]) {
    for (model, count) in game.deck_counts().into_iter().enumerate() {
        for _ in 0..count {
            if !order.iter().any(|&y| place(game, model, y, 95..490)) {
                break;
            }
        }
    }
}

fn resources(game: &mut Sim) {
    // Reserve river and mountain access before filling ordinary frontage.
    if game.city_level() == 2 {
        street(game, (75, 425), (-80, 425), 1);
    }
    if game.city_level() == 4 {
        street(game, (-80, 425), (-80, 0), 1);
        street(game, (-80, 0), (-220, 0), 1);
    }
    for model in [
        Model::FishingHarbour,
        Model::CopperMine,
        Model::IronMine,
        Model::Farm,
    ] {
        let id = model.index();
        for _ in 0..game.deck_counts()[id] {
            let (left, right, y) = match model {
                Model::FishingHarbour => (-75, 65, 425),
                Model::Farm => (290, 490, 425),
                _ => (-215, -85, 0),
            };
            place(game, id, y, left..right);
        }
    }
}

fn develop(game: &mut Sim, plan: &str, rows: &mut usize) {
    if plan == "minimal" {
        return;
    }
    resources(game);
    let mut order = ROWS;
    if matches!(plan, "separate" | "connected") {
        order.swap(1, 2);
        order.swap(3, 4);
    }
    if plan == "dense" {
        fill(game, &order[..*rows]);
    }
    while *rows < ROWS.len() && game.mission_status().unplaced_count > 0 {
        expand(game, plan, *rows, &order);
        *rows += 1;
        if plan != "dense" {
            break;
        }
        fill(game, &order[..*rows]);
    }
    if plan != "dense" {
        if matches!(plan, "separate" | "connected") {
            order[..*rows].reverse();
        }
        fill(game, &order[..*rows]);
    }
}

fn survey(world: &mut World, town: &mut Town) -> ([[usize; 3]; 24], f32, usize) {
    let graph = world.graph();
    let nodes: Vec<_> = graph.live_nodes().collect();
    let mut runs = vec![0; nodes.len()];
    let mut longest = 0;
    let mut peak = 0f32;
    let mut hours = [[0usize; 3]; 24];
    let start = town.summary(world).clock;
    for step in 0..(DAY / DT) as usize {
        town.step(world);
        let hour = (((start + step as f32 * DT) * 24. / DAY) as usize) % 24;
        let sample = &mut hours[hour];
        sample[0] += world.arrivals().len();
        if !(step + 1).is_multiple_of(10) {
            continue;
        }
        let counts = nodes
            .iter()
            .map(|&node| world.waiting_at(node))
            .inspect(|&n| sample[1] = sample[1].max(n));
        observe(&mut runs, counts, &mut longest);
        let graph = world.graph();
        let delay = graph
            .live_segments()
            .flat_map(|id| graph.segment(id).edges())
            .map(|edge| world.delay(edge))
            .fold(0., f32::max);
        peak = peak.max(delay);
        sample[2] = sample[2].max((delay * 10.).round() as usize);
    }
    (hours, peak, longest)
}

fn measure(game: Sim, plan: &str, days: usize) {
    let (mut world, mut town) = save::load(&game.save()).unwrap();
    assert!(!game.free_build() && game.deck_enabled());
    let mut rows = 1;
    let mut built_level = 1;
    for day in 1..=days {
        let cash = world.budget().money();
        let level = town.level();
        if !plan.starts_with("save") && level > built_level {
            let mut editor = Sim::from_bytes(&save::save(&world, &town)).unwrap();
            develop(&mut editor, plan, &mut rows);
            (world, town) = save::load(&editor.save()).unwrap();
            built_level = level;
        }
        let spent = cash - world.budget().money();
        let graph = world.graph();
        let metres: f32 = graph
            .live_segments()
            .map(|id| graph.segment(id).centre.length())
            .sum();
        let motorways = graph
            .live_segments()
            .filter(|&id| graph.segment(id).speed_limit > 30.)
            .count();
        let wide = graph
            .live_segments()
            .filter(|&id| graph.segment(id).edges().count() >= 4)
            .count();
        let (hours, peak, longest) = survey(&mut world, &mut town);
        let s = town.summary(&world);
        let m = town.mission_status(&world);
        let pay = world.budget().last_day().unwrap();
        println!(
            "{}",
            json!({
                "motorways":motorways,"wide":wide,"deck":town.deck(),"plan":plan,"day":day,"level":level,"end":m.level,"people":s.people,
                "metres":metres.round(),"spent":spent,"opening":cash,"cash":world.budget().money(),
                "pay":[pay.workers,pay.on_time,pay.earned],"hours":hours,"peak":peak,"run":longest,
                "commute":s.commute,"drive":s.drive_time,"flow":[m.traffic_flow,m.target_flow],
                "satisfaction":[m.satisfaction,m.target_satisfaction],"measured":m.measured,
                "buildings":[m.placed_count,m.unplaced_count,m.completed,m.total],"blocked":m.route_blocked,
                "waiting":m.waiting.iter().map(|w|(w.0,w.1)).collect::<Vec<_>>(),
                "challenge":m.challenge.map(|c|(c.goal,c.done,c.tally))
            })
        );
    }
}

fn main() {
    for plan in [
        "minimal",
        "dense",
        "organic",
        "separate",
        "connected",
        "loop",
        "avenue",
        "ring",
    ] {
        measure(start(), plan, 14);
    }
    for level in [5, 10, 18, 25, 100] {
        let path = std::env::args().nth(1).unwrap();
        let bytes = std::fs::read(format!("{path}/{level}")).unwrap();
        let game = Sim::from_bytes(&bytes).unwrap();
        assert_eq!(game.city_level(), level);
        measure(game, &format!("save{level}"), 3);
    }
}
