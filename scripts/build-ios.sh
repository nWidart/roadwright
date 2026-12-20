#!/usr/bin/env bash
# Run after scripts/ios.sh has generated the bindings, resources and libraries.
set -euo pipefail
cd "$(dirname "$0")/.."
bash ios/release/test.sh

build() {
  local configuration=$1 platform=$2 sdk=$3
  shift 3
  echo "Building Roadwright for $platform ($configuration)"
  xcodebuild -quiet -project ios/Roadwright.xcodeproj -scheme Roadwright \
    -configuration "$configuration" -destination "generic/platform=$platform" \
    -derivedDataPath target/ios-build CODE_SIGNING_ALLOWED=NO "$@" build

  # A resource removed from the Xcode target won't cause a compile error.
  local app="target/ios-build/Build/Products/$configuration-$sdk/Roadwright.app"
  for file in Roadwright River.json Orbit.json Assets.car Audio/wind.wav PrivacyInfo.xcprivacy; do
    if [[ ! -s "$app/$file" ]]; then
      echo "Missing or empty file: $app/$file" >&2
      exit 1
    fi
  done
  bash ios/release/check-manifest.sh "$app/PrivacyInfo.xcprivacy"
  for key in CFBundleIcons 'CFBundleIcons~ipad'; do
    plutil -extract "$key.CFBundlePrimaryIcon.CFBundleIconFiles.0" raw "$app/Info.plist" >/dev/null
  done
}

# Compile the development camera here while keeping the device build unchanged.
build Debug "iOS Simulator" iphonesimulator SWIFT_ACTIVE_COMPILATION_CONDITIONS=ORBIT_EXPLORATION
build Release iOS iphoneos
