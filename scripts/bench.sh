#!/usr/bin/env bash
# Measures Satchel against NORTHSTAR's speed budgets: cold start, 10k-entry listing, key → frame.
# Builds the release package, then runs scripts/bench.py on the program in it (see it for what's
# measured).
#
#   scripts/bench.sh               # 10 cold starts × 10 rounds each
#   scripts/bench.sh 20 5          # 20 cold starts × 5 rounds
#   NO_BUILD=1 scripts/bench.sh    # what scripts/package.sh built last
#   xvfb-run -a scripts/bench.sh   # Linux without a display (software rendering: not representative)
#
# On Windows (Git Bash) scripts/package.sh needs build/windows-ir from a Linux machine first.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ "${NO_BUILD:-}" != 1 ]; then ARCH=native scripts/package.sh >&2; fi
case "$(uname -s)" in
# In the app, where its fonts are.
Darwin) bin=dist/Satchel.app/Contents/MacOS/satchel ;;
Linux) bin=build/linux-$(uname -m | sed s/aarch64/arm64/)/satchel ;;
*) bin=build/windows-x86_64/satchel.exe ;;
esac
exec "$(command -v python3 || command -v python)" scripts/bench.py --bin "$bin" "$@"
