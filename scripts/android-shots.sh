#!/usr/bin/env bash
# Take every picture of the Android app on this machine, with no emulator,
# into target/mobile/android/shots. Run scripts/android.sh first. Extra
# arguments go to Gradle, such as --tests '*TownPictures.river'.
#
#   scripts/android-shots.sh review [--before <folder>] <name> ...
#
# takes them all from the committed branch, then writes a visual review of
# the named pictures, as scripts/visual-review.sh does for the web game.
# The pictures in <folder>, taken the same way at the base commit, are the
# "before" side. Publish it with
#   scripts/visual-review.sh publish <review folder> <PR>
# See android/README.md.
set -euo pipefail

review=
before=
if [[ ${1:-} == review ]]; then
  review=1
  shift
  if [[ ${1:-} == --before ]]; then
    # Read the folder from where the command was run.
    before=$(cd "${2:?Name the folder of pictures from the base commit}" && pwd)
    shift 2
  fi
  if [[ $# == 0 ]]; then
    echo "usage: $0 review [--before <folder>] <name> ..." >&2
    exit 2
  fi
fi
cd "$(dirname "$0")/.."
shots=target/mobile/android/shots
prepared=target/mobile/android/PREPARED

if [[ ! -f target/mobile/android/assets/River.json ]]; then
  echo "Run scripts/android.sh first. It writes the town and the art the pictures need." >&2
  exit 1
fi

# The Rust library, the bindings and the assets come from scripts/android.sh,
# which notes the commit it ran at. Pictures drawn with older ones would
# show old Rust under a new commit.
stale=
if [[ ! -f $prepared ]]; then
  stale="scripts/android.sh has not noted the commit it ran at"
else
  read -r made dirty <"$prepared" || true
  if [[ -n ${dirty:-} ]]; then
    stale="scripts/android.sh last ran on uncommitted changes"
  elif ! git diff --quiet "$made" -- . ':!android' ':!docs' ':!*.md' 2>/dev/null; then
    stale="the code changed since scripts/android.sh last ran"
  fi
fi

if [[ -n $review ]]; then
  # A review names a commit, so it must show that commit.
  if [[ -n $(git status --porcelain) ]]; then
    echo "Commit your changes first: a review shows the committed branch." >&2
    exit 1
  fi
  if [[ -n $stale ]]; then
    echo "Run scripts/android.sh again: $stale." >&2
    exit 1
  fi
  head=$(git rev-parse HEAD)
  base=$(git merge-base origin/main "$head")
  if [[ -n $before ]]; then
    taken=$(cat "$before/COMMIT" 2>/dev/null || true)
    if [[ $taken != "$base" ]]; then
      echo "The pictures in $before were not taken at the base commit $base." >&2
      echo "Their COMMIT file says: ${taken:-nothing}" >&2
      exit 1
    fi
  fi
elif [[ -n $stale ]]; then
  echo "Warning: $stale. Run it again, or the pictures may show old Rust or art." >&2
fi

# The names of a review are pictures, not Gradle arguments.
gradle=()
if [[ -z $review ]]; then gradle=("$@"); fi
android/gradlew -p android --quiet :app:testDebugUnitTest ${gradle[@]+"${gradle[@]}"}
# Note what the pictures show, for a review that uses them as "before".
commit=$(git rev-parse HEAD)
if [[ -n $(git status --porcelain) || -n $stale ]]; then commit+=" dirty"; fi
# Extra Gradle arguments may have taken only some pictures. Such a folder
# must not pass as the whole "before" side of a review.
if [[ ${#gradle[@]} -gt 0 ]]; then commit+=" partial"; fi
# A run of checks that take no pictures makes no folder.
mkdir -p "$shots"
echo "$commit" >"$shots/COMMIT"
count=$(find "$shots" -name '*.png' | wc -l | tr -d ' ')
echo "Took $count pictures into $shots"
if [[ -z $review ]]; then exit 0; fi

out=$(mktemp -d "$PWD/target/android-review.XXXXXX")
cp -R "$shots" "$out/after"
mkdir "$out/before"
if [[ -n $before ]]; then cp "$before"/*.png "$out/before/"; fi
(cd "$out" && node ../../tools/visual-review.mjs prepare "$base" "$head" shots "$@")
echo "Inspect $out/review.md and its pictures before publishing."
