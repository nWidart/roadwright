#!/usr/bin/env bash
# Take four towns made by the web game across every hop between the three
# games, and prove each arrives the same: web → iOS → Android → web, and
# web → Android → iOS → web. Off a Mac, as in CI, only web → Android →
# web. scripts/android.sh runs it once it has built the host Rust
# library, the bindings tool, the WebAssembly game and the Kotlin bindings.
# See android/README.md, "Round trip between the three games".
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/interop
# Each hop plays this many ticks before it saves.
ticks=150
rm -rf "$out"
node scripts/interop.mjs towns "$out/web"

android() {
  android/gradlew -p android --quiet :game:interop \
    "-PinteropInput=$PWD/$1" "-PinteropOutput=$PWD/$2" "-PinteropTicks=$ticks"
}

# The iOS hop needs Apple's Swift and the Mac library. Linux runners can
# carry Swift, so ask for a Mac rather than for swiftc.
if [[ $(uname) == Darwin ]]; then
  # The app's own town code, built against the same library as the checks.
  # The sources are TownStore and what it needs, as in scripts/ios.sh:
  # add a file here when TownStore needs another one.
  target/debug/bindings generate -n -l swift -o "$out/swift" target/debug/libroadwright_native.dylib
  swiftc -Xcc "-fmodule-map-file=$out/swift/roadwright_nativeFFI.modulemap" "$out/swift/roadwright_native.swift" \
    ios/Roadwright/Towns/{TownStore,StartMap}.swift ios/Roadwright/Cloud/{Backup,Supabase,GoogleLogin}.swift \
    ios/Interop/main.swift \
    -o "$out/ios" -L target/debug -lroadwright_native
  ios() { DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/ios" "$ticks" "$1" "$2"; }

  ios "$out/web" "$out/forward/1-ios"
  android "$out/forward/1-ios" "$out/forward/2-android"
  node scripts/interop.mjs check "$ticks" "$out/web" "$out/forward/1-ios" "$out/forward/2-android"

  android "$out/web" "$out/back/1-android"
  ios "$out/back/1-android" "$out/back/2-ios"
  node scripts/interop.mjs check "$ticks" "$out/web" "$out/back/1-android" "$out/back/2-ios"
else
  android "$out/web" "$out/android"
  node scripts/interop.mjs check "$ticks" "$out/web" "$out/android"
fi
