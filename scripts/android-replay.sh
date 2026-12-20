#!/usr/bin/env bash
# Run the replay check on one Android phone or emulator: play the demo
# country and the made-up towns on the device, then check that the
# WebAssembly build writes the same saves, byte for byte.
#
#   scripts/android-replay.sh [serial]
#
# The serial comes from the argument or ANDROID_SERIAL, as `adb devices`
# lists it. Needs adb, ANDROID_NDK_HOME, cargo-ndk, the Rust target for the
# device and what `npm --prefix app run wasm` needs. See android/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."

serial=${1:-${ANDROID_SERIAL:-}}
if [[ -z $serial ]]; then
  echo "Give the device serial as an argument or in ANDROID_SERIAL." >&2
  exit 1
fi
# Build the WebAssembly from this code. An old build would fail the
# check with no hint why. Cargo skips the work when nothing changed.
npm --prefix app run wasm

# Run a command on the device and fail when it fails. Old adb versions
# drop the exit status of `adb shell`, so the device prints it last and
# this reads it back.
remote() {
  local output status
  output=$(adb -s "$serial" shell "$1; echo \"exit=\$?\"" | tr -d '\r')
  status=${output##*exit=}
  output=${output%exit=*}
  [[ -n $output ]] && printf '%s' "$output"
  if [[ $status != 0 ]]; then
    echo "Failed on $serial with status $status: $1" >&2
    exit 1
  fi
}

abi=$(remote 'getprop ro.product.cpu.abi')
case $abi in
  arm64-v8a) triple=aarch64-linux-android ;;
  x86_64) triple=x86_64-linux-android ;;
  *)
    echo "The app ships no library for $serial's ABI: '$abi'" >&2
    exit 1
    ;;
esac

# The app ships libroadwright_native.so, built by scripts/android.sh with
# `cargo ndk -t <abi> build -p roadwright-native --release`. This binary is
# a fair stand-in for it: the same sim crate, built for the same target by
# the same NDK and cargo-ndk, with the same release profile. The workspace
# Cargo.toml changes only the test profile, so both use Cargo's default
# release settings.
cargo ndk -t "$abi" build -p sim --example replay --release
binary=target/$triple/release/examples/replay

device_dir=/data/local/tmp/roadwright-replay-$$
local_dir=$(mktemp -d "${TMPDIR:-/tmp}/roadwright-android-replay-XXXXXX")
cleanup() {
  adb -s "$serial" shell "rm -rf $device_dir" || true
  rm -rf "$local_dir"
}
trap cleanup EXIT

remote "mkdir -p $device_dir/saves"
adb -s "$serial" push "$binary" "$device_dir/replay"
remote "chmod 755 $device_dir/replay"
echo "Playing the towns on $serial ($abi)"
remote "$device_dir/replay $device_dir/saves"
adb -s "$serial" pull "$device_dir/saves" "$local_dir"
node scripts/replay.mjs "$local_dir/saves"
echo "The $abi saves from $serial match the WebAssembly build."
