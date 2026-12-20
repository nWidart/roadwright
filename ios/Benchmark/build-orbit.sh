#!/usr/bin/env bash
# Build the internal exploration view in a separate, silent simulator app.
# Run scripts/ios.sh first. Only the copy inside the test app changes.
set -euo pipefail
cd "$(dirname "$0")/../.."
case ${1:-river} in
  river|alderhaven) ;;
  *) echo "usage: $0 [river|alderhaven]" >&2; exit 1 ;;
esac
out="$PWD/target/orbit-build"
id="local.orbit.$(uuidgen)"
xcodebuild -quiet -project ios/Roadwright.xcodeproj -scheme Roadwright -configuration Release \
  -destination 'generic/platform=iOS Simulator' -derivedDataPath "$out" -jobs 2 \
  SWIFT_ACTIVE_COMPILATION_CONDITIONS=ORBIT_EXPLORATION PRODUCT_BUNDLE_IDENTIFIER="$id" \
  CODE_SIGNING_ALLOWED=NO build
app="$out/Build/Products/Release-iphonesimulator/Roadwright.app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = "$id"
if [[ ${1:-river} == alderhaven ]]; then
  # Use the busy street from PhoneBenchmark. Fit town shows the full grid.
  node --input-type=module - "$app/River.json" <<'JS'
import { readFileSync, writeFileSync } from 'node:fs';
const town = JSON.parse(readFileSync('app/src/towns/playtests/level-100.json', 'utf8'));
town.camera = { x: -765, y: -1700, zoom: 4 };
writeFileSync(process.argv[2], JSON.stringify(town));
JS
else
  cp target/mobile/River.json "$app/River.json"
fi
echo "$app"
echo "$id"
