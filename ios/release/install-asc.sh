#!/usr/bin/env bash
set -euo pipefail
cd "$RUNNER_TEMP"
curl -fsSL --retry 3 https://github.com/rorkai/App-Store-Connect-CLI/releases/download/7.21.2/asc_7.21.2_macOS_arm64 -o asc
echo 'f37eefefbbc6ebcc4238fc01bc8f8d696c190a68939350c1aab97c7f6d5bfd44  asc' | shasum -a 256 -c -
chmod +x asc
echo "$RUNNER_TEMP" >> "$GITHUB_PATH"
