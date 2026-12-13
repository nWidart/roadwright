#!/usr/bin/env bash
set -eu
pattern='^(feat|fix|perf|refactor|docs|test|ci|build|chore|style|revert)(\([[:alnum:]_./-]+\))?!?: [^[:space:]]'
if [[ ! $1 =~ $pattern ]]; then
  echo 'Use a Conventional Commit subject such as fix(saves): keep the latest town' >&2
  exit 1
fi
