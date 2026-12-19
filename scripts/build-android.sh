#!/usr/bin/env bash
# Run after scripts/android.sh has generated the bindings and libraries.
set -euo pipefail
cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:?Set ANDROID_HOME to the Android SDK}

echo "Building Roadwright for Android (debug and release)"
android/gradlew -p android --quiet :app:lintDebug :app:assembleDebug :app:assembleRelease

# Gradle installs the build tools it needs, so look for them after the build.
zipalign=$(ls "$sdk"/build-tools/*/zipalign 2>/dev/null | sort -V | tail -n 1)
readelf=$(ls "${ANDROID_NDK_HOME:-$sdk/ndk/*}"/toolchains/llvm/prebuilt/*/bin/llvm-readelf 2>/dev/null | sort -V | tail -n 1)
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
  if grep -q 'libsim_wasm' <<<"$files"; then
    echo "$apk holds libsim_wasm.so, which the bridge already contains" >&2
    exit 1
  fi

  # Google Play needs 16 KB pages twice over: where each library sits in the
  # APK, and how the library lays out its own segments. An NDK older than
  # r28 gets the second one wrong without any build error.
  if ! output=$("$zipalign" -c -P 16 4 "$apk" 2>&1); then
    echo "$apk failed the 16 KB zipalign check:" >&2
    tail -n 5 <<<"$output" >&2
    exit 1
  fi
  rm -rf "$unpacked/lib"
  unzip -q "$apk" 'lib/*' -d "$unpacked"
  for library in "$unpacked"/lib/*/*.so; do
    while read -r kind _ _ _ _ _ _ align; do
      # The last column is the alignment. Flags such as "R E" shift it.
      align=${align##* }
      if [[ $kind == LOAD ]] && (( align < 16384 )); then
        echo "${library#"$unpacked"/} in $apk has segments aligned to $align, not 16 KB" >&2
        exit 1
      fi
    done < <("$readelf" -lW "$library")
  done
done
