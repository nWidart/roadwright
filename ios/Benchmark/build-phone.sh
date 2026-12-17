#!/usr/bin/env bash
# Run scripts/ios.sh first. Build only. Never install over the player's game.
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${DEVELOPMENT_TEAM:?Set DEVELOPMENT_TEAM to your Xcode signing team}"
export ROADWRIGHT_AUDIO=0
ROADWRIGHT_PHONE_FIXTURE=1 scripts/ios.sh benchmark

# Stage the fixture in Xcode's synchronized source group before signing.
# Keep the project's relative paths to ../target intact.
stage=$(mktemp -d "$PWD/.zoom.XXXXXX")
trap 'rm -rf "$stage"' EXIT
cp -R ios/Roadwright{,.xcodeproj,.xcconfig,-Info.plist} "$stage/"
cp target/ios-benchmark/Alderhaven.json "$stage/Roadwright/"
id="local.zoom.$(uuidgen)"
out="$PWD/target/phone-build"
xcodebuild -quiet -project "$stage/Roadwright.xcodeproj" -scheme Roadwright \
  -configuration Release -destination 'generic/platform=iOS' -derivedDataPath "$out" -jobs 2 \
  SWIFT_ACTIVE_COMPILATION_CONDITIONS=ZOOM_BENCHMARK PRODUCT_BUNDLE_IDENTIFIER="$id" \
  PRODUCT_NAME=RoadwrightZoom DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" CODE_SIGN_STYLE=Automatic
app="$out/Build/Products/Release-iphoneos/RoadwrightZoom.app"
codesign --verify --strict "$app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = "$id"
test "$(plutil -extract CADisableMinimumFrameDurationOnPhone raw "$app/Info.plist")" = true
cmp target/ios-benchmark/Alderhaven.json "$app/Alderhaven.json"
echo "$app"
echo "$id"
