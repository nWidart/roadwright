#!/usr/bin/env bash
# Generate both the GitHub release body and a downloadable history.
set -euo pipefail
if (( $# )); then
  exec python3 "$(dirname "$0")/release-notes.py" "$@"
fi

# The original web workflow reads a v-prefixed version and creates a legacy tag.
mkdir -p target
previous=$(git tag --merged HEAD --sort=-version:refname | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | head -1 || true)
if [[ -n "$previous" && "$(git rev-parse "$previous^{commit}")" == "$(git rev-parse HEAD)" ]]; then
  echo "Already released $previous" >&2
  exit 1
fi
version=$(git-cliff --bumped-version)
[[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
git-cliff --unreleased --tag "$version" --strip header --output target/notes.md
grep -q '^- ' target/notes.md || { echo 'No changes to release' >&2; exit 1; }
git-cliff --tag "$version" --output target/CHANGELOG.md
echo "$version" >target/version
cat target/notes.md
