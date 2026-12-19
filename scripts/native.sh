#!/usr/bin/env bash
# Build the bridge on a Mac and exercise Swift against the Rust library.
# scripts/android.sh does the same for Kotlin.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile
cargo build -p roadwright-native --features bindings
target/debug/bindings generate -n -l swift -o "$out" target/debug/libroadwright_native.dylib
swiftc -Xcc "-fmodule-map-file=$out/roadwright_nativeFFI.modulemap" "$out/roadwright_native.swift" native/check.swift \
  -L target/debug -lroadwright_native -o "$out/check"
DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/check"

cargo build -p roadwright-native --release --target aarch64-apple-ios --target aarch64-apple-ios-sim
