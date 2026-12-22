#!/usr/bin/env bash
# Build committed snapshots so neither local edits nor a running preview can
# accidentally appear in a report about another commit.
set -euo pipefail
cd "$(dirname "$0")/.."
tool="$PWD/tools/visual-review.mjs"

if [[ ${1:-} == publish && $# == 3 && $3 =~ ^[0-9]+$ ]]; then
  cd "$2"
  exec bun "$tool" publish "$3"
fi

if [[ $# -lt 3 || ! $1 =~ ^(shots|video)$ ]]; then
  echo "usage: $0 shots|video <Playwright grep> <shot name> ... | publish <folder> <PR number>" >&2
  exit 2
fi
mode=$1
pattern=$2
shift 2
head=$(git rev-parse HEAD)
base=$(git merge-base origin/main "$head")
mkdir -p target
out=$(mktemp -d "$PWD/target/review.XXXXXX")
mkdir "$out/before" "$out/after"
snapshot="$out/source"
trap 'rm -rf "$snapshot"' EXIT

capture() {
  local revision=$1 side=$2 video=
  mkdir "$snapshot"
  git archive "$revision" | tar -x -C "$snapshot"
  if [[ $side == after && $mode == video ]]; then video=1; fi
  (
    cd "$snapshot/app"
    bun install --frozen-lockfile
    bun run build
    export CI=1 ROADWRIGHT_OUTPUT="$out/$side" ROADWRIGHT_SHOTS=1 ROADWRIGHT_VIDEO=
    local check=(bun run playwright test --grep "$pattern" --workers=1)
    "${check[@]}"
    # Pauses in the recording let the town clock run ahead. Keep the
    # comparison pictures from the normal run on both revisions.
    if [[ -n $video ]]; then
      ROADWRIGHT_OUTPUT="$snapshot/frames" ROADWRIGHT_VIDEO=1 "${check[@]}"
    fi
  )
  if [[ -n $video ]]; then
    shopt -s nullglob
    local clips=("$snapshot"/target/playwright/*/*.webm)
    if [[ ${#clips[@]} != 1 ]]; then
      echo "Expected one clip. Select a single test that records one page." >&2
      exit 1
    fi
    ffmpeg -loglevel error -i "${clips[0]}" -an -c:v libx264 -pix_fmt yuv420p -movflags +faststart "$out/gameplay.mp4"
  fi
  rm -rf "$snapshot"
}

if [[ ${AFTER_ONLY:-} != 1 ]]; then capture "$base" before; fi
capture "$head" after
cd "$out"
bun "$tool" prepare "$base" "$head" "$mode" "$@"
echo "Inspect $out/review.md and its media before publishing."
