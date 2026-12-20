#!/usr/bin/env bash
set -euo pipefail

app=6849477390

next_build() {
  asc builds next-build-number --app "$app" --platform IOS --processing-state all |
    jq -er '.nextBuildNumber | select(test("^[1-9][0-9]*$"))'
}

distribute() {
  local selector=(--app "$app" --platform IOS --version "$1" --build-number "$2")
  asc builds wait "${selector[@]}" --timeout 40m --fail-on-invalid
  # A build can be cleared for testing without a new review.
  asc publish testflight "${selector[@]}" --group Internal,Friends \
    --test-notes "$3" --locale en-US --wait
  local state
  state=$(asc builds info "${selector[@]}" --include buildBetaDetail |
    jq -er '.included[] | select(.type == "buildBetaDetails") | .attributes.externalBuildState')
  if [[ "$state" == READY_FOR_BETA_SUBMISSION ]]; then
    asc publish testflight "${selector[@]}" --group Friends --wait --submit --confirm
  fi
}

verify() {
  asc builds info --app "$app" --platform IOS --version "$1" --build-number "$2" \
    --include betaGroups,betaBuildLocalizations,buildBetaDetail |
    jq -er --arg build "$2" --arg notes "$3" '
      def resources($type): .included[] | select(.type == $type) | .attributes;
      select(.data.attributes.version == $build and .data.attributes.processingState == "VALID")
      | select(any(resources("betaGroups"); .name == "Internal" and .isInternalGroup == true))
      | select(any(resources("betaGroups"); .name == "Friends" and .isInternalGroup == false))
      | select(any(resources("betaBuildLocalizations"); .locale == "en-US" and .whatsNew == $notes))
      | resources("buildBetaDetails")
      | select(.internalBuildState == "IN_BETA_TESTING" or .internalBuildState == "READY_FOR_BETA_TESTING")
      | .externalBuildState
      | select(IN("WAITING_FOR_BETA_REVIEW","IN_BETA_REVIEW","BETA_APPROVED","IN_BETA_TESTING","READY_FOR_BETA_TESTING","READY_FOR_TESTING"))'
}
