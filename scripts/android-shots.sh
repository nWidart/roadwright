#!/usr/bin/env bash
# Take every picture of the Android app on this machine, with no emulator,
# into target/mobile/android/shots. Run scripts/android.sh first. Extra
# arguments go to Gradle, such as --tests '*TownPictures.river'.
#
#   scripts/android-shots.sh review [--before <folder>] <name> ...
#
# takes them all, then writes a visual review of the named pictures, as
# scripts/visual-review.sh does for the web game. The pictures in
# <folder>, taken the same way on the base branch, are the "before" side.
# Publish it with: scripts/visual-review.sh publish <review folder> <PR>
# See android/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
shots=target/mobile/android/shots

review=
before=
if [[ ${1:-} == review ]]; then
  review=1
  shift
  if [[ ${1:-} == --before ]]; then
    before=$(cd "${2:?Name the folder of pictures from the base branch}" && pwd)
    shift 2
  fi
  if [[ $# == 0 ]]; then
    echo "usage: $0 review [--before <folder>] <name> ..." >&2
    exit 2
  fi
  # A review names a commit, so it must show that commit.
  if [[ -n $(git status --porcelain) ]]; then
    echo "Commit your changes first: a review shows the committed branch." >&2
    exit 1
  fi
fi

if [[ ! -f target/mobile/android/assets/River.json ]]; then
  echo "Run scripts/android.sh first. It writes the town and the art the pictures need." >&2
  exit 1
fi

# Start clean so a picture that is no longer taken cannot linger.
rm -rf "$shots"
if [[ -n $review ]]; then
  android/gradlew -p android --quiet :app:testDebugUnitTest
else
  android/gradlew -p android --quiet :app:testDebugUnitTest "$@"
fi
count=$(find "$shots" -name '*.png' | wc -l | tr -d ' ')
echo "Took $count pictures into $shots"
if [[ -z $review ]]; then exit 0; fi

head=$(git rev-parse HEAD)
base=$(git merge-base origin/main "$head")
out=$(mktemp -d "$PWD/target/android-review.XXXXXX")
cp -R "$shots" "$out/after"
mkdir "$out/before"
if [[ -n $before ]]; then cp "$before"/*.png "$out/before/"; fi
(cd "$out" && node ../../tools/visual-review.mjs prepare "$base" "$head" shots "$@")
echo "Inspect $out/review.md and its pictures before publishing."
