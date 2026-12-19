#!/usr/bin/env bash
# Prepare the Android app: Kotlin bindings, assets, host tests, the round
# trip through the web game and the Rust libraries. Needs ANDROID_HOME, an
# NDK, cargo-ndk, Node, wasm-bindgen and, off a Mac, ffmpeg. See
# android/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile

cargo build -p roadwright-native --features bindings
case $(uname) in
  Darwin) library=target/debug/libroadwright_native.dylib ;;
  *) library=target/debug/libroadwright_native.so ;;
esac
# Start clean so a binding removed from Rust cannot linger.
rm -rf "$out/kotlin"
target/debug/bindings generate -n -l kotlin -o "$out/kotlin" "$library"

# Bake the building art and the sounds that the app ships as assets. The
# exporters import the web game and its WebAssembly build. Start clean, and
# keep everything that writes an asset below this line.
npm --prefix app run wasm
rm -rf "$out/android/assets"
node ios/buildings.mjs "$out/android/assets/lots.json"
node ios/audio.mjs "$out/android/assets/Audio"

# The game module runs on this machine against the library built above.
# The web game writes a town for the tests, then reads back what they saved.
# It also writes the starter town that ships in the app.
parts=--only=town,copy,starts
node ios/roundtrip.mjs "$out/android/Placed.json" $parts
# Start clean so a test that stops writing a file cannot pass on an old one.
rm -rf "$out/android/roundtrip"
android/gradlew -p android --quiet :game:test
mkdir -p "$out/android/assets"
node ios/roundtrip.mjs "$out/android/Placed.json" "$out/android/roundtrip/Edited.json" \
  "$out/android/assets/River.json" $parts

rm -rf "$out/android/jniLibs"
cargo ndk -t arm64-v8a -t x86_64 -o "$out/android/jniLibs" build -p roadwright-native --release
