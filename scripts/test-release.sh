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
