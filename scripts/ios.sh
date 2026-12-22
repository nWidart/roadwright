#!/usr/bin/env bash
# Prepare the native app and prove that the browser can play its edited town.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} == benchmark ]]; then
  out=target/ios-benchmark
  profile=release
  program=(-O -whole-module-optimization ios/Benchmark/*.swift -o "$out/benchmark")
  cargo build -p roadwright-native --release
  cargo build -p roadwright-native --features bindings --bin bindings
else
  bun test --timeout 0 ./ios/Benchmark/phone.test.mjs
  python3 -B ios/Benchmark/test_presentations.py
  out=target/mobile
  profile=debug
  program=(ios/*Check.swift -o "$out/roundtrip")
  bun run --cwd app wasm
  cargo build -p roadwright-native --features bindings
fi
target/debug/bindings generate -n -l swift -o "$out" "target/$profile/libroadwright_native.dylib"
swiftc -Xcc "-fmodule-map-file=$out/roadwright_nativeFFI.modulemap" "$out/roadwright_native.swift" \
  ios/Roadwright/Orbit/*.swift ios/Roadwright/TrafficView.swift ios/Roadwright/Shared/{HistoryButtons,MapMarks}.swift \
  ios/Roadwright/Map/Flat{Art,Scene,Painter,Tiles,Sheets,Traffic}.swift \
  ios/Roadwright/{MapPaths,Playback,VehiclePose,Session,Overlays/TrafficOverlay,Towns/TownStore,Towns/SavedTown,Towns/StartMap}.swift \
  ios/Roadwright/Plans/*.swift \
  ios/Roadwright/MapStudy/{MapHold,MapStudy,StudyArt,StudyPlaces}.swift \
  ios/Roadwright/Roads/Clipboard/ClipboardTool.swift \
  ios/Roadwright/{Buildings/BuildingRow,Buildings/BuildingTool,Junctions/JunctionSelection,Roads/RoadTool,Roads/RoadPins,Layouts/LayoutTool}.swift \
  ios/Roadwright/Progression/{Daily,LevelGuide,StreetSketch}.swift \
  ios/Roadwright/Roads/Advanced/AdvancedRoads.swift \
  ios/Roadwright/Roads/Highways/Highway.swift \
  ios/Roadwright/Roads/Options/RoadOptions.swift \
  ios/Roadwright/{Overlays/MapLayer,Overlays/DemandSurvey,Overlays/TownLayers,Statistics/HistoryPlot}.swift \
  ios/Roadwright/Areas/{AreaReport,AreaDraft,AreaGeometry}.swift \
  ios/Roadwright/Cloud/{Backup,GoogleLogin,Supabase,CloudSaves}.swift \
  ios/Roadwright/Feedback/{Feedback,SoundBank}.swift \
  ios/Roadwright/{Land/LandScouting,Letters/Letters}.swift \
  ios/Roadwright/{Accounts/Accounts,Inspection/Inspector,Transit/Transit,Transit/Timetable}.swift \
  "${program[@]}" -L "target/$profile" -lroadwright_native

if [[ $profile == release ]]; then
  DYLD_LIBRARY_PATH="$PWD/target/release" "$out/benchmark" \
    app/src/towns/playtests/level-100.json "$out/results.json"
  exit 0
fi
bun ios/audio.mjs "$out/Audio" takes
bun ios/buildings.mjs "$out/Orbit.json"
bun test --timeout 0 ./ios/art/art.test.mjs
bun ios/map-art.mjs "$out/MapArt"
bun android/grown.mjs "$out/grown"
bun ios/roundtrip.mjs "$out/Placed.json"
DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/roundtrip" "$out/Placed.json" "$out/Edited.json"
bun ios/roundtrip.mjs "$out/Placed.json" "$out/Edited.json" "$out/River.json"
cargo build -p roadwright-native --release --target aarch64-apple-ios --target aarch64-apple-ios-sim
