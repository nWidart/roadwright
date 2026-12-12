//! Write the native saves that scripts/replay.mjs checks against WebAssembly.

use sim::town::{self, DAY};
use sim::world::{DT, World};
use sim::{maps, save};
use std::fs;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    let mut world = World::new(maps::demo_country());
    world.sign_every_junction();
    let mut town = town::demo(world.graph());
    for day in 0..=16 {
        fs::write(dir.join(format!("day-{day}")), save::save(&world, &town)).unwrap();
        if day < 16 {
            for _ in 0..(DAY / DT) as u32 {
                town.step(&mut world);
            }
        }
    }
    for seed in 0..32 {
        let (graph, town) = maps::made_up(seed);
        let mut world = World::new(graph);
        world.budget_mut().set_free(false);
        fs::write(dir.join(format!("seed-{seed}")), save::save(&world, &town)).unwrap();
    }
}
