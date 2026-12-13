#!/usr/bin/env bash
set -euo pipefail
for subject in 'feat: add buses' 'fix(save): preserve town names' 'feat(api)!: remove old endpoint' 'ci: test releases'; do
  scripts/check-subject.sh "$subject"
done
for subject in 'Update game' 'foo: unknown type' 'feat:' 'fix:  ' 'fix(): invalid scope'; do
  if scripts/check-subject.sh "$subject" 2>/dev/null; then exit 1; fi
done
