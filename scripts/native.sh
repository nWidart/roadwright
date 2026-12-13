#!/usr/bin/env bash
# Build the bridge on a Mac and exercise both languages against the same Rust library.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/mobile
cargo build -p roadwright-native --features bindings
target/debug/bindings generate -n -l swift -l kotlin -o "$out" target/debug/libroadwright_native.dylib
swiftc -Xcc "-fmodule-map-file=$out/roadwright_nativeFFI.modulemap" "$out/roadwright_native.swift" native/check.swift \
  -L target/debug -lroadwright_native -o "$out/check"
DYLD_LIBRARY_PATH="$PWD/target/debug" "$out/check"

: "${JNA_JAR:?Set JNA_JAR to the JNA jar on the host}"
kotlinc -cp "$JNA_JAR" "$out"/uniffi/roadwright_native/*.kt native/Check.kt -include-runtime -d "$out/check.jar"
java -Djna.library.path="$PWD/target/debug" -cp "$out/check.jar:$JNA_JAR" CheckKt

cargo build -p roadwright-native --release --target aarch64-apple-ios --target aarch64-apple-ios-sim
cargo check -p roadwright-native --target aarch64-linux-android
if [[ -n "${ANDROID_NDK_HOME:-}" ]]; then
  export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android24-clang"
  cargo build -p roadwright-native --release --target aarch64-linux-android
fi
