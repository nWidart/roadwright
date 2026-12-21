#!/bin/sh
set -eu
cargo build -p sim-wasm --features replay --target wasm32-unknown-unknown --release
wasm-bindgen --target web --out-dir target/landscape target/wasm32-unknown-unknown/release/sim_wasm.wasm
