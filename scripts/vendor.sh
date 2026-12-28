#!/usr/bin/env bash
# Fetches Blood's own packages (the UI library and what it needs) into pkg/, exactly as committed
# at BLOOD_REV. They are used as they are: never edit pkg/ (AGENTS.md). Gaps go in BLOOD-GAPS.md.
#
#   scripts/vendor.sh                  # pkg/ from anomalyco/blood at BLOOD_REV
#   FROM=../blood scripts/vendor.sh    # from a local clone that has that commit
#
# They are workspace members, not `.Blood` dependencies, because on Linux Blood refuses to build
# `ui` as an external package (anomalyco/blood#229). Their manifests name files from the workspace
# root (`pkg/ui/*.blood`), so they have to sit at pkg/ and in real directories, not links.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/install-hooks.sh

rev=$(cat BLOOD_REV)
packages=(abi color gpu image motion objc regex ui verify)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ -n "${FROM:-}" ]; then
	git -C "$FROM" archive --format=tar "$rev" "${packages[@]/#/pkg/}" | tar -C "$tmp" -xf -
else
	git -C "$tmp" init -q src
	# LF exactly as committed, whatever this machine's Git does with line endings.
	git -C "$tmp/src" config core.autocrlf false
	git -C "$tmp/src" config core.symlinks false
	git -C "$tmp/src" remote add origin https://github.com/anomalyco/blood
	printf '/pkg/%s\n' "${packages[@]}" | git -C "$tmp/src" sparse-checkout set --no-cone --stdin
	git -C "$tmp/src" fetch -q --depth 1 --filter=blob:none origin "$rev"
	git -C "$tmp/src" checkout -q FETCH_HEAD
	mv "$tmp/src/pkg" "$tmp/pkg"
fi
rm -rf pkg
mv "$tmp/pkg" pkg
echo "$rev" >pkg/.rev
echo "pkg/ is Blood's ${packages[*]} at ${rev:0:7}"
