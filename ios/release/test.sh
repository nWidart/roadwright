#!/usr/bin/env bash
# Exercise TestFlight without contacting Apple.
set -euo pipefail
cd "$(dirname "$0")/../.."
source ios/release/testflight.sh

asc() {
  case "$1 $2" in
    "builds next-build-number") echo "{\"nextBuildNumber\":\"$number\"}" ;;
    "builds wait") [[ "$*" == *"--version 1.2.3 --build-number 7"* ]] ;;
    "publish testflight") echo "$*" >> "$log" ;;
    "builds info") cat <<JSON
{"data":{"id":"exact","attributes":{"version":"7","processingState":"VALID"}},
 "included":[
 {"type":"betaGroups","attributes":{"name":"Internal","isInternalGroup":true}},
 {"type":"betaGroups","attributes":{"name":"$group","isInternalGroup":false}},
 {"type":"betaBuildLocalizations","attributes":{"locale":"en-US","whatsNew":"Fix roads"}},
 {"type":"buildBetaDetails","attributes":{"internalBuildState":"IN_BETA_TESTING","externalBuildState":"$fixture_state"}}]}
JSON
      ;;
    *) exit 1 ;;
  esac
}

log=$(mktemp)
trap 'rm -f "$log"' EXIT
number=7
[[ $(next_build) == 7 ]]
for number in 0 -1 1.2 abc; do
  if next_build >/dev/null; then exit 1; fi
done
group=Friends
fixture_state=READY_FOR_BETA_SUBMISSION
distribute 1.2.3 7 'Fix roads'
grep -q -- '--group Internal,Friends .*--test-notes Fix roads' "$log"
grep -q -- '--submit --confirm' "$log"
fixture_state=IN_BETA_TESTING
: > "$log"
distribute 1.2.3 7 'Fix roads'
if grep -q -- '--submit' "$log"; then exit 1; fi
for fixture_state in WAITING_FOR_BETA_REVIEW IN_BETA_REVIEW IN_BETA_TESTING BETA_APPROVED; do
  verify 1.2.3 7 'Fix roads' >/dev/null
done
if verify 1.2.3 7 'Stale' >/dev/null; then exit 1; fi
group=Other
if verify 1.2.3 7 'Fix roads' >/dev/null; then exit 1; fi
group=Friends
fixture_state=BETA_REJECTED
if verify 1.2.3 7 'Fix roads' >/dev/null; then exit 1; fi

# Check the same manifest after binary conversion, then change one value.
plutil -convert binary1 -o "$log" ios/Roadwright/PrivacyInfo.xcprivacy
bash ios/release/check-manifest.sh "$log"
plutil -replace NSPrivacyTracking -bool true "$log"
if bash ios/release/check-manifest.sh "$log"; then exit 1; fi
