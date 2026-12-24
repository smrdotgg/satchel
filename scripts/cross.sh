#!/usr/bin/env bash
# Compiles an entry for macOS and Windows as far as LLVM IR, from any machine: it catches a call to
# a system function that isn't there. It doesn't link or run anything.
#
#   scripts/cross.sh [ENTRY]       # satchel.main unless told otherwise
set -euo pipefail
cd "$(dirname "$0")/.."
entry=${1:-satchel.main}
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
pids=() names=(aarch64-apple-darwin x86_64-pc-windows-msvc)
for t in "${names[@]}"; do
	blood build "$entry" --dev --emit ir --target "$t" -o "$out/$t.ll" >"$out/$t.log" 2>&1 &
	pids+=($!)
done
bad=0
for i in "${!names[@]}"; do
	if wait "${pids[$i]}"; then echo "ok: ${names[$i]}"; else bad=1; echo "FAILED: ${names[$i]}"; cut -c1-400 "$out/${names[$i]}.log" | head -20; fi
done
exit $bad
