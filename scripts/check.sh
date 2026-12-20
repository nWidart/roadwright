#!/usr/bin/env bash
# Runs the checks CI runs (.github/workflows/ci.yml), so keep the two in step.
# It prints one line per check, and the end of the output of each one that
# fails. It exits 0 only when every check passes.
set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

failed=0

check() {
  local name=$1 out
  shift
  if out=$("$@" 2>&1); then
    echo "$name: ok"
  else
    echo "$name: failed"
    tail -n 30 <<<"$out"
    failed=1
    return 1
  fi
}

# Install the app's packages in a fresh checkout, or when the lockfile changed.
if [ ! app/node_modules/.package-lock.json -nt app/package-lock.json ]; then
  check "npm ci" npm --prefix app ci
fi

check "fmt" cargo fmt --check
check "clippy" cargo clippy --all-targets -- -D warnings
check "test" cargo test
check "build" npm --prefix app run build
check "native and WASM replay" node scripts/replay.mjs
check "app tests" npm --prefix app test

# The iOS checks need Xcode, so they run only on a Mac.
ios=0
if [[ $(uname) == Darwin ]]; then
  if check "iOS checks" scripts/ios.sh; then
    ios=1
    check "iOS app builds" scripts/build-ios.sh
  fi
fi

# The Android checks need the tools android/README.md installs. Skip them
# on a machine that has no Android SDK, or has one for another project.
if [[ -n ${ANDROID_HOME:-} ]] && command -v cargo-ndk >/dev/null; then
  if check "Android checks" scripts/android.sh; then
    check "Android app builds" scripts/build-android.sh
    # Every hop between the three games, once both phones pass.
    if [[ $ios == 1 ]]; then check "Round trip between the games" scripts/interop.sh; fi
  fi
fi

exit $failed
