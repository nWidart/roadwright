//! Prints what each city level hands out, to check the level generator by
//! eye: `cargo run -p sim --example levels [last level]`.

use sim::catalogue::Kind;
use sim::progress::level_spec;

fn main() {
    let last = (std::env::args().nth(1))
        .and_then(|arg| arg.parse().ok())
        .unwrap_or(100);
    let (mut all_people, mut all_jobs) = (0, 0);
    for level in 1..=last {
        let spec = level_spec(level);
        let (mut people, mut jobs) = (0, 0);
        let mut names = Vec::new();
        for &(model, count) in &spec.buildings {
            let model_spec = model.spec();
            match model_spec.kind {
                Kind::Residential => people += model_spec.places * count,
                _ => jobs += model_spec.places * count,
            }
            names.push(format!("{} ×{count}", model_spec.name));
        }
        (all_people, all_jobs) = (all_people + people, all_jobs + jobs);
        let unlocks: Vec<_> = spec.unlocks.iter().map(|unlock| unlock.name()).collect();
        println!(
            "L{level:<3} {:>3} buildings  +{people} people +{jobs} jobs (all {all_people}/{all_jobs})  ${}  flow {:.0}%  {}{}",
            spec.buildings.iter().map(|&(_, count)| count).sum::<u32>(),
            spec.money_reward,
            spec.target_flow * 100.0,
            names.join(", "),
            if unlocks.is_empty() {
                String::new()
            } else {
                format!("  | unlocks {}", unlocks.join(", "))
            },
        );
    }
}
