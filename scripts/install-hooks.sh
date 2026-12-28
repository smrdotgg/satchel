#!/usr/bin/env bash
# Enable this checkout's hooks (.githooks), including the commit-message guard.
# Git cannot turn hooks on at clone time (core.hooksPath is local config); scripts/vendor.sh
# runs this for fresh clones, and existing clones run it once after pulling.
set -euo pipefail

cd "$(dirname "$0")/.."
test -x .githooks/commit-msg || {
	echo "install-hooks: .githooks/commit-msg is missing or not executable" >&2
	exit 1
}
git config core.hooksPath .githooks
