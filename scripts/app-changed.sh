#!/usr/bin/env bash
# Whether there is anything in the app to test and release, for CI (.github/workflows/ci.yml):
#
#   scripts/app-changed.sh <from>   # app=false when all that changed from <from> to HEAD is the
#                                   # website, app=true otherwise
#
# app=true too when it can't tell: no <from>, or a commit that isn't here (a force push), or
# nothing changed at all (an empty commit, made to run CI).
set -euo pipefail
cd "$(dirname "$0")/.."
from=${1:-}

if [ -n "$from" ] && git cat-file -e "$from^{commit}" 2>/dev/null &&
	! git diff --quiet "$from" HEAD &&
	git diff --quiet "$from" HEAD -- . ':!website' ':!.github/workflows/website.yml'; then
	echo app=false
else
	echo app=true
fi
