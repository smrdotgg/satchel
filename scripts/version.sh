#!/usr/bin/env bash
# The version main releases a commit as, worked out from git's history alone:
#
#   scripts/version.sh           # prints it: 0.1.0-alpha.12
#   scripts/version.sh --stamp   # also writes it into Cargo.toml, Cargo.lock and
#                                # src/update/version.blood (CI, before it builds the packages;
#                                # never committed)
#
# The commit that last changed `version` in Cargo.toml is released as exactly that version, and
# each commit on main after it adds one to the last number: 0.1.0-alpha.10, 0.1.0-alpha.11, …, or
# 0.1.0, 0.1.1, …. A merge counts as one commit, however many it brings. So nobody bumps a
# version to release: change it in Cargo.toml only to move to another series (0.1.0-beta.1,
# 0.1.0, 0.2.0).
#
# Going by history, not by the tags that exist, gives every commit its own number however
# many CI runs are going at once, and the same one each time a run is repeated. It needs the
# whole history (actions/checkout's fetch-depth: 0).
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
	echo "version.sh: needs the whole history (git fetch --unshallow)" >&2
	exit 1
fi

# [package]'s version, the first `version` line, at commit $1 (nothing before Cargo.toml existed).
at() { git show "$1:Cargo.toml" 2>/dev/null | sed -n 's/^version = "\(.*\)"$/\1/p' | head -n1; }

base=$(at HEAD)
set_by=
for c in $(git rev-list --first-parent HEAD -- Cargo.toml); do
	if [ "$(at "$c^")" != "$base" ]; then
		set_by=$c
		break
	fi
done
if [ -z "$base" ] || [ -z "$set_by" ]; then
	echo "version.sh: no version in Cargo.toml" >&2
	exit 1
fi
since=$(git rev-list --count --first-parent "$set_by..HEAD")
last=${base##*.}
if ! [[ "$base" == *.* && "$last" =~ ^[0-9]+$ ]]; then
	echo "version.sh: $base doesn't end in a number to count up from (0.1.0-beta.1, not 0.1.0-beta)" >&2
	exit 1
fi
version=${base%.*}.$((last + since))

if [ "${1:-}" = --stamp ]; then
	# Cargo.lock names Satchel's own version too, and builds are --locked.
	for f in Cargo.toml Cargo.lock; do
		awk -v v="$version" '
			!done && /^name = "satchel"$/ { ours = 1 }
			!done && ours && /^version = "/ { $0 = "version = \"" v "\""; done = 1 }
			{ print }
			END { exit !done }' "$f" >"$f.stamped"
		cat "$f.stamped" >"$f"
		rm "$f.stamped"
	done
	# What the app says it is, and compares releases with (Blood reads nothing at build time).
	f=src/update/version.blood
	awk -v v="$version" '
		/^pub const VERSION: str = "/ { $0 = "pub const VERSION: str = \"" v "\""; done = 1 }
		{ print }
		END { exit !done }' "$f" >"$f.stamped"
	cat "$f.stamped" >"$f"
	rm "$f.stamped"
fi
echo "$version"
