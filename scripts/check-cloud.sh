#!/usr/bin/env bash
# Use a synthetic account. Playwright intercepts every request to this host.
set -euo pipefail
cd "$(dirname "$0")/../app"
export VITE_SUPABASE_URL=https://roadwright-test.supabase.co
export VITE_SUPABASE_PUBLISHABLE_KEY=sb_publishable_test
export VITE_APPLE_SIGN_IN=false
export PORT=4617
export CLOUD_SHOT=../target/cloud.png
node_modules/.bin/vite build --outDir ../target/cloud-dist --emptyOutDir
node_modules/.bin/playwright test cloud.spec.mjs --output ../target/cloud-test
