#!/usr/bin/env bash
# Prepare the native app and prove that the browser can play its edited town.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile
npm --prefix app run wasm
cargo build -p roadwright-native --features bindings
target/debug/bindings generate -n -l swift -o "$out" target/debug/libroadwright_native.dylib
node ios/buildings.mjs "$out/Buildings.xcassets"
node ios/roundtrip.mjs "$out/River.json"
swiftc -Xcc "-fmodule-map-file=$out/roadwright_nativeFFI.modulemap" "$out/roadwright_native.swift" \
  ios/Roadwright/{Towns,MapPaths,Playback,VehiclePose,Session}.swift \
  ios/Roadwright/{Buildings/BuildingTool,Junctions/JunctionSelection,Roads/RoadTool}.swift \
  ios/Roadwright/Layouts/LayoutTool.swift ios/LayoutCheck.swift \
  ios/Check.swift ios/PlaybackCheck.swift ios/ProgressionCheck.swift ios/RoadEditCheck.swift \
  -L target/debug -lroadwright_native -o "$out/roundtrip"
DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/roundtrip" "$out/River.json" "$out/Edited.json"
node ios/roundtrip.mjs "$out/River.json" "$out/Edited.json"
cargo build -p roadwright-native --release --target aarch64-apple-ios --target aarch64-apple-ios-sim
