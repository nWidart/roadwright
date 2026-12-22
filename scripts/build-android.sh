#!/usr/bin/env bash
# Run after scripts/android.sh has generated the bindings and libraries.
set -euo pipefail
cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}

echo "Building Roadwright for Android (debug and release)"
# Also compile the phone half of the benchmark and the screenshot tests
# against the app, so a change to the app cannot break them unseen. Only
# `scripts/android.sh benchmark` and scripts/android-shots.sh run them.
android/gradlew -p android --quiet :app:lintDebug :app:assembleDebug :app:assembleRelease \
  :app:compileBenchmarkKotlin :app:compileDebugUnitTestKotlin

# Print the newest of the tools that exist, or nothing.
newest() { ls "$@" 2>/dev/null | sort -V | tail -n 1 || true; }
zipalign=$(newest "$sdk"/build-tools/*/zipalign)
if [[ -n ${ANDROID_NDK_HOME:-} ]]; then
  readelf=$(newest "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/*/bin/llvm-readelf)
else
  readelf=$(newest "$sdk"/ndk/*/toolchains/llvm/prebuilt/*/bin/llvm-readelf)
fi
if [[ -z $zipalign || -z $readelf ]]; then
  echo "Install Android build tools 35 or later and an NDK to check the APKs" >&2
  exit 1
fi

unpacked=$(mktemp -d)
trap 'rm -rf "$unpacked"' EXIT
for apk in android/app/build/outputs/apk/debug/app-debug.apk android/app/build/outputs/apk/release/app-release.apk; do
  files=$(unzip -Z1 "$apk")
  # A library left out of the APK won't cause a build error.
  for abi in arm64-v8a x86_64; do
    for library in libroadwright_native.so libjnidispatch.so; do
      if ! grep -qxF "lib/$abi/$library" <<<"$files"; then
        echo "Missing from $apk: lib/$abi/$library" >&2
        exit 1
      fi
    done
  done
  # scripts/android.sh bakes the starter town, the building art, the map art
  # and the sounds. One of each kind of sound stands for the rest. The song
  # has a space in its name.
  for asset in assets/River.json assets/lots.json assets/MapArt/{art,lots}.json \
    assets/MapArt/{grass,meadow,field,water,asphalt}.png assets/Audio/bank.json assets/Audio/wind.wav "assets/Audio/River Bend.m4a"; do
    if ! grep -qxF "$asset" <<<"$files"; then
      echo "Missing from $apk: $asset" >&2
      exit 1
    fi
  done
  if grep -q 'libsim_wasm' <<<"$files"; then
    echo "$apk holds libsim_wasm.so, which the bridge already contains" >&2
    exit 1
  fi

  # Google Play needs 16 KB pages twice over: where each library sits in the
  # APK, and how the library lays out its own segments. An NDK older than
  # r28 gets the second one wrong without any build error.
  if ! output=$("$zipalign" -c -v -P 16 4 "$apk" 2>&1); then
    echo "$apk failed the 16 KB zipalign check:" >&2
    # Leave out the files that passed. What is left names the cause.
    grep -v '(OK' <<<"$output" | head -n 5 >&2
    exit 1
  fi
  rm -rf "$unpacked/lib"
  unzip -q "$apk" 'lib/*' -d "$unpacked"
  for library in "$unpacked"/lib/*/*.so; do
    # Read the headers first, so a library readelf cannot open stops the script.
    headers=$("$readelf" -lW "$library")
    aligns=$(awk '$1 == "LOAD" { print $NF }' <<<"$headers")
    if [[ -z $aligns ]]; then
      echo "Found no segments in ${library#"$unpacked"/} from $apk" >&2
      exit 1
    fi
    for align in $aligns; do
      if ! (( align >= 16384 )); then
        echo "${library#"$unpacked"/} in $apk has segments aligned to $align, not 16 KB" >&2
        exit 1
      fi
    done
  done
done
