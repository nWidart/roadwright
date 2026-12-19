#!/usr/bin/env bash
# Run after scripts/android.sh has generated the bindings and libraries.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "Building Roadwright for Android (debug and release)"
android/gradlew -p android --quiet :app:lintDebug :app:assembleDebug :app:assembleRelease

tools=$(ls -d "${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}"/build-tools/* | sort -V | tail -n 1)
for apk in android/app/build/outputs/apk/debug/app-debug.apk android/app/build/outputs/apk/release/app-release.apk; do
  files=$(unzip -Z1 "$apk")
  # A library left out of the APK won't cause a build error.
  for built in target/mobile/android/jniLibs/*/; do
    abi=$(basename "$built")
    for library in libroadwright_native.so libjnidispatch.so; do
      if ! grep -qx "lib/$abi/$library" <<<"$files"; then
        echo "Missing from $apk: lib/$abi/$library" >&2
        exit 1
      fi
    done
  done
  if grep -q 'libsim_wasm' <<<"$files"; then
    echo "$apk holds libsim_wasm.so, which the bridge already contains" >&2
    exit 1
  fi
  # Google Play needs native libraries aligned to 16 KB pages.
  if ! "$tools/zipalign" -c -P 16 4 "$apk" >/dev/null; then
    echo "$apk has a native library that is not aligned to 16 KB" >&2
    exit 1
  fi
done
