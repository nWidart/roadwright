#!/usr/bin/env bash
# Prepare the native app and prove that the browser can play its edited town.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile
profile=debug
if [[ ${1:-} == benchmark ]]; then
  out=target/ios-benchmark
  profile=release
  cargo build -p roadwright-native --release
  cargo build -p roadwright-native --features bindings --bin bindings
else
  npm --prefix app run wasm
  cargo build -p roadwright-native --features bindings
fi
target/debug/bindings generate -n -l swift -o "$out" "target/$profile/libroadwright_native.dylib"
sources=(
  -Xcc "-fmodule-map-file=$out/roadwright_nativeFFI.modulemap" "$out/roadwright_native.swift"
  ios/Roadwright/{Towns,MapPaths,Playback,VehiclePose,Session}.swift
  ios/Roadwright/{Buildings/BuildingTool,Junctions/JunctionSelection,Roads/RoadTool}.swift
)
if [[ $profile == release ]]; then
  swiftc -O -whole-module-optimization "${sources[@]}" ios/Benchmark/*.swift \
    -L target/release -lroadwright_native -o "$out/benchmark"
  DYLD_LIBRARY_PATH="$PWD/target/release" "$out/benchmark" \
    app/src/towns/playtests/level-100.json "$out/results.json"
  exit 0
fi
node ios/buildings.mjs "$out/Buildings.xcassets"
node ios/roundtrip.mjs "$out/River.json"
swiftc "${sources[@]}" \
  ios/Check.swift ios/PlaybackCheck.swift ios/ProgressionCheck.swift ios/RoadEditCheck.swift \
  -L target/debug -lroadwright_native -o "$out/roundtrip"
DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/roundtrip" "$out/River.json" "$out/Edited.json"
node ios/roundtrip.mjs "$out/River.json" "$out/Edited.json"
cargo build -p roadwright-native --release --target aarch64-apple-ios --target aarch64-apple-ios-sim
