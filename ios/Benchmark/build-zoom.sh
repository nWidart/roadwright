#!/usr/bin/env bash
# Build a disposable Simulator app. Never replace the player's app.
set -euo pipefail
cd "$(dirname "$0")/../.."
out="$PWD/target/zoom-build"
id="local.zoom.$(uuidgen)"
xcodebuild -project ios/Roadwright.xcodeproj -scheme Roadwright -configuration Release \
  -destination 'generic/platform=iOS Simulator' -derivedDataPath "$out" -jobs 2 \
  SWIFT_ACTIVE_COMPILATION_CONDITIONS=ZOOM_BENCHMARK PRODUCT_BUNDLE_IDENTIFIER="$id" \
  CODE_SIGNING_ALLOWED=NO
app="$out/Build/Products/Release-iphonesimulator/Roadwright.app"
cp app/src/towns/playtests/level-100.json "$app/"
echo "$app"
echo "$id"
