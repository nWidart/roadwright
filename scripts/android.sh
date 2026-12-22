#!/usr/bin/env bash
# Prepare the Android app: Kotlin bindings, assets, host tests, the round
# trip through the web game and the Rust libraries. Needs ANDROID_HOME, an
# NDK, cargo-ndk, Bun, wasm-bindgen and, off a Mac, ffmpeg. See
# android/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile
case $(uname) in
  Darwin) library=libroadwright_native.dylib ;;
  *) library=libroadwright_native.so ;;
esac

# `scripts/android.sh benchmark` plays Alderhaven on this machine against
# optimised Rust, then builds the same benchmark into an app for a phone.
# Run the script once without it first. See android/README.md.
if [[ ${1:-} == benchmark ]]; then
  cargo build -p roadwright-native --release
  cargo build -p roadwright-native --features bindings --bin bindings
  rm -rf "$out/kotlin"
  target/debug/bindings generate -n -l kotlin -o "$out/kotlin" "target/release/$library"
  results=$PWD/target/android-benchmark/results.json
  android/gradlew -p android --quiet :game:benchmark \
    "-PbenchmarkTown=$PWD/app/src/towns/playtests/level-100.json" "-PbenchmarkResults=$results"
  echo "Wrote the samples to $results"
  mkdir -p "$out/android/benchmark"
  cp app/src/towns/playtests/level-100.json "$out/android/benchmark/Alderhaven.json"
  rm -rf "$out/android/jniLibs"
  cargo ndk -t arm64-v8a -t x86_64 -o "$out/android/jniLibs" build -p roadwright-native --release
  android/gradlew -p android --quiet :app:assembleBenchmark
  apk=android/app/build/outputs/apk/benchmark/app-benchmark.apk
  # Read the list first: grep -q stops early, which pipefail counts as a failure.
  files=$(unzip -Z1 "$apk")
  if ! grep -qxF assets/Alderhaven.json <<<"$files"; then
    echo "Missing from $apk: assets/Alderhaven.json" >&2
    exit 1
  fi
  echo "Built $apk for a phone"
  exit 0
fi

cargo build -p roadwright-native --features bindings
# Start clean so a binding removed from Rust cannot linger.
rm -rf "$out/kotlin"
target/debug/bindings generate -n -l kotlin -o "$out/kotlin" "target/debug/$library"

# Bake the building art and the sounds that the app ships as assets. The
# exporters import the web game and its WebAssembly build. Start clean, and
# keep everything that writes an asset below this line.
bun run --cwd app wasm
rm -rf "$out/android/assets"
bun ios/buildings.mjs "$out/android/assets/lots.json"
bun test --timeout 0 ./ios/art/art.test.mjs
bun ios/map-art.mjs "$out/android/assets/MapArt"
bun ios/audio.mjs "$out/android/assets/Audio"

# The game module runs on this machine against the library built above.
# The web game writes a town for the tests, then reads back what they saved.
# It also writes the starter town that ships in the app.
parts=--only=town,copy,starts,letters,buildings,ramps,areas,layers,survey,shuttle,grid,lane,clipboard
bun ios/roundtrip.mjs "$out/android/Placed.json" $parts
# A made-up town as it grows, with goals, levels and a queue to report.
bun android/grown.mjs "$out/android/grown"
# Start clean so a test that stops writing a file cannot pass on an old one.
rm -rf "$out/android/roundtrip"
# Compile the benchmark too, so that it keeps up with the code it measures.
# It only runs with `benchmark`.
android/gradlew -p android --quiet :game:test :game:compileBenchmarkKotlin
mkdir -p "$out/android/assets"
bun ios/roundtrip.mjs "$out/android/Placed.json" "$out/android/roundtrip/Edited.json" \
  "$out/android/assets/River.json" $parts
# Take web towns through the app's Import and Export and back to the web
# game. On a Mac, through the iOS app too.
scripts/interop.sh

rm -rf "$out/android/jniLibs"
cargo ndk -t arm64-v8a -t x86_64 -o "$out/android/jniLibs" build -p roadwright-native --release

# Note the commit these files were made from, and whether the code had
# uncommitted changes. scripts/android-shots.sh refuses a review drawn
# with files older than the code.
commit=$(git rev-parse HEAD)
if [[ -n $(git status --porcelain -- . ':!android' ':!docs' ':!*.md') ]]; then commit+=" dirty"; fi
echo "$commit" >"$out/android/PREPARED"
