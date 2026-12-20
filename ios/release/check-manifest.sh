#!/usr/bin/env bash
# Xcode can convert the source plist to binary during packaging.
set -euo pipefail
source_manifest=$(plutil -convert json -o - ios/Roadwright/PrivacyInfo.xcprivacy | jq -cS .)
packaged_manifest=$(plutil -convert json -o - "$1" | jq -cS .)
[[ "$source_manifest" == "$packaged_manifest" ]]
