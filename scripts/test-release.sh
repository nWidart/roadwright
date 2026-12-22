#!/usr/bin/env bash
# Exercise the release script against a disposable history, without publishing anything.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
repo=$(mktemp -d)
trap 'rm -rf "$repo"' EXIT
cd "$repo"
git init -q
git config tag.gpgSign false
git config commit.gpgSign false
git config user.name Tester
git config user.email test@example.org
cp "$root/cliff.toml" .
commit() { git commit -q --allow-empty -m "$1"; }
prepare() { bash "$root/scripts/release-notes.sh" >/dev/null; }
commit 'fix(storage): preserve local saves'
prepare
test "$(cat target/version)" = v0.1.0
grep -qi 'preserve local saves' target/notes.md
git tag v0.1.0
if prepare 2>/dev/null; then exit 1; fi
commit 'fix: keep roads connected'
prepare
test "$(cat target/version)" = v0.1.1
if grep -qi 'preserve local saves' target/notes.md; then exit 1; fi
grep -qi 'preserve local saves' target/CHANGELOG.md
commit 'feat(bus): show the timetable'
prepare
test "$(cat target/version)" = v0.2.0
grep -qi 'show the timetable' target/notes.md
commit 'feat(save)!: replace the old format'
prepare
test "$(cat target/version)" = v1.0.0
grep -qi 'Breaking' target/notes.md

# Start a separate history for the platform releases.
git checkout -q --orphan platforms
change() {
  mkdir -p "$(dirname "$1")"
  echo "$2" >>"$1"
  git add "$1"
  git commit -q -m "$2" -m "${3:-}"
}
release() { "$root/scripts/release-notes.sh" "$@" >/dev/null; }
reject() {
  if release "$@" 2>/dev/null; then echo "Unexpected success: $*" >&2; exit 1; fi
}
change app/index.html 'feat: old browser menu'
change docs/web.md 'docs: original release history'
git tag -a v0.6.0 -m web
change android/Game.kt 'feat: paint tunnels'
reject web auto
release android auto
test "$(cat target/tag)" = android-v0.1.0-b1
git tag android-v0.1.0-b1
change ios/Game.swift 'feat: already in build two'
baseline=$(git rev-parse HEAD)
change ios/Game.swift 'fix: restore bridges'
# Use a synthetic cutoff in this disposable history.
bootstrap() {
  python3 - "$root/scripts/release-notes.py" "$baseline" <<'PYTHON'
import runpy
import sys
history = runpy.run_path(sys.argv[1])["history"]
_, pending, releases, _ = history("ios", sys.argv[2])
assert [c["message"] for c in pending] == ["restore bridges"]
assert not releases
PYTHON
}
bootstrap
release ios build 3
test "$(cat target/tag)" = ios-v0.1.0-b3
reject ios build 2
git tag ios-v0.1.0-b3
reject ios auto 4
# Platform-specific changes in shared files must not create another release.
change sim/mesh.rs 'feat(ios)!: explore the 3D map'
reject web auto
reject android auto
change sim/menu.rs 'feat(android): change the phone menu'
change sim/map.rs 'feat(native): mobile maps'
change sim/browser.rs 'feat(web): browser controls'
change sim/panel.rs 'fix(ios): shared panel' 'Release-Platforms: web'
change native/src/lib.rs 'feat: move buildings'
change ios/audio.mjs 'fix: quieter music'
change ios/map-art.mjs 'fix: sharper grass'
change ios/art/shapes.mjs 'fix: rounder trees'
change ios/art/art.test.mjs 'fix: test art'
change ios/orbit.mjs 'fix: solid roofs'
change app/public/sounds/car.wav 'fix: quieter cars'
change app/src/map/faces.ts 'fix: shared building faces'
change app/src/map/vehicle-body.ts 'fix: shared vehicle bodies'
change app/src/map/roads.ts 'fix: shared road paint'
change app/test/hamlet.mjs 'fix: test town'
change app/browser/letter-towns.mjs 'fix: test letters'
change app/src/map/overlay-bands.ts 'fix: web legend'
change app/src/towns/playtests/level-5.json 'fix: web practice town'
change tools/landscape/layout.mjs 'fix: test layout'
change wasm/lib.rs 'feat: browser exports'
change sim/graph.rs 'fix(roads): reconnect a road (#22)'
change sim/hidden.rs 'feat!: internal only' 'Release-Platforms: none'
change docs/notes.md 'feat!: internal only'
change sim/test.rs 'test!: internal only'
change sim/world.rs 'fix: phone only' 'Release-Platforms: ios, android'
change tools/new 'fix: custom web change' 'Release-Platforms: web'
release web auto
test "$(cat target/version)" = 0.7.0
test "$(cat target/tag)" = web-v0.7.0
grep -qi 'old browser menu' target/CHANGELOG.md
grep -qi 'original release history' target/CHANGELOG.md
grep -qi 'custom web change' target/notes.md
grep -qi 'browser exports' target/notes.md
grep -qi 'reconnect a road' target/player-notes.txt
if grep -Ei '#22|\*\*|roads|internal only|3D map' target/player-notes.txt; then exit 1; fi
grep -qi 'shared panel' target/notes.md
grep -qi 'browser controls' target/notes.md
if grep -Ei '3D map|phone menu|mobile maps' target/{notes,CHANGELOG}.md; then exit 1; fi
if grep -Ei 'old browser|paint tunnels|phone only|internal only|move buildings|quieter music|sharper grass|rounder trees|solid roofs|test art|test town|test letters|test layout' target/notes.md; then exit 1; fi
grep -qi 'web legend' target/notes.md
grep -qi 'web practice town' target/notes.md
git tag web-v0.7.0
for platform in ios android; do
  release "$platform" auto 11
  for message in 'shared building faces' 'shared vehicle bodies' 'shared road paint' 'move buildings' 'quieter cars' 'quieter music' 'sharper grass' 'rounder trees' 'phone only' 'reconnect a road'; do
    grep -qi "$message" target/notes.md
  done
  if grep -Ei 'browser|custom web|internal only|test art|test town|test letters|test layout|web legend|web practice|paint tunnels|restore bridges' target/notes.md; then exit 1; fi
  grep -qi 'mobile maps' target/notes.md
  if grep -qi 'shared panel' target/notes.md; then exit 1; fi
  if [[ $platform == ios ]]; then
    test "$(cat target/tag)" = ios-v1.0.0-b11
    grep -qi '3D map' target/player-notes.txt
    grep -qi 'solid roofs' target/notes.md
    if grep -qi 'phone menu' target/notes.md; then exit 1; fi
  else
    test "$(cat target/tag)" = android-v0.2.0-b11
    grep -qi 'phone menu' target/notes.md
    if grep -Eqi '3D map|solid roofs' target/notes.md; then exit 1; fi
  fi
  git tag "$(cat target/tag)"
done
change sim/graph.rs 'feat!: change roads'
release web auto
test "$(cat target/version)" = 1.0.0
release ios patch
test "$(cat target/tag)" = ios-v1.0.1-b12
grep -qi 'restore bridges' target/CHANGELOG.md
release android build 15
test "$(cat target/tag)" = android-v0.2.0-b15
grep -qi 'paint tunnels' target/CHANGELOG.md
reject android build 11
reject web build
reject web auto 1
reject ios auto 0
reject ios auto -1
reject ios auto 02
reject ios auto 12 extra
reject ios bogus
reject ios
reject linux patch
release android minor 12
test "$(cat target/tag)" = android-v0.3.0-b12
release ios major 14
test "$(cat target/tag)" = ios-v2.0.0-b14
git tag ios-v2.0.0-b14 v0.1.0
reject ios major 14
change sim/world.rs 'fix: wrong override' 'Release-Platforms: iso'
reject web auto
