//! Traffic simulation core. Pure Rust with no browser types, so it runs
//! natively for tests and benchmarks and compiles to WASM unchanged.
//!
//! Units are SI throughout: metres, seconds, metres per second.

pub mod authority;
pub mod brush;
pub mod budget;
pub mod catalogue;
pub mod clipboard;
pub mod controls;
pub mod curve;
pub mod dice;
pub mod editor;
pub mod elevation;
pub mod graph;
pub mod idm;
pub mod interchange;
pub mod junction;
pub mod lanes;
pub mod maps;
pub mod mobil;
pub mod progress;
pub mod reshape;
pub mod roundabout;
pub mod route;
pub mod save;
pub mod terrain;
#[cfg(test)]
mod testing;
pub mod town;
pub mod tuning;
pub mod turn_lanes;
pub mod upgrade;
pub mod vehicle;
pub mod world;
