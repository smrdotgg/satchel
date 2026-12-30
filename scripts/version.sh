#!/usr/bin/env bash
# The version main releases a commit as, worked out from git's history alone:
#
#   scripts/version.sh           # prints it: 0.1.0-alpha.12
#   scripts/version.sh --stamp [--version <ver>] [--channel <ch>]
#                                # also writes VERSION, STAMPED=true and CHANNEL into
#                                # src/update/version.blood (CI, before it builds the packages;
#                                # never committed). Defaults to the git version and "stable".
#   scripts/version.sh --built   # prints what src/update/version.blood says now: what a build of
#                                # these files calls itself
#
# The commit that last changed VERSION in src/update/version.blood is released as exactly that
# version, and each commit on main after it adds one to the last number: 0.1.0-alpha.10,
# 0.1.0-alpha.11, …, or 0.1.0, 0.1.1, …. A merge counts as one commit, however many it brings. So
# nobody bumps a version to release: change VERSION only to move to another series (0.1.0-beta.1,
# 0.1.0, 0.2.0).
#
# Going by history, not by the tags that exist, gives every commit its own number however
# many CI runs are going at once, and the same one each time a run is repeated. It needs the
# whole history (actions/checkout's fetch-depth: 0).
set -euo pipefail
cd "$(dirname "$0")/.."
file=src/update/version.blood

# The version in what's piped in; nothing when there's none. (It reads to the end: a reader that
# stops early makes git fail with a broken pipe, which pipefail would take for an error.)
read_version() { sed -n 's/^pub const VERSION: str = "\(.*\)"$/\1/p'; }

stamp=false
override_version=
channel=stable
while [ $# -gt 0 ]; do
	case "$1" in
	--built)
		read_version <"$file"
		exit 0
		;;
	--stamp)
		stamp=true
		shift
		;;
	--version)
		[ $# -ge 2 ] || { echo "version.sh: --version needs a value" >&2; exit 1; }
		override_version=$2
		shift 2
		;;
	--channel)
		[ $# -ge 2 ] || { echo "version.sh: --channel needs a value" >&2; exit 1; }
		channel=$2
		shift 2
		;;
	*)
		echo "version.sh: unknown argument: $1" >&2
		exit 1
		;;
	esac
done

if [ -n "$override_version" ]; then
	version=$override_version
else
	if [ "$(git rev-parse --is-shallow-repository)" = true ]; then
		echo "version.sh: needs the whole history (git fetch --unshallow)" >&2
		exit 1
	fi

	# The version at commit $1. The line was in Cargo.toml before it was in $file, with the same
	# number, so the count goes on through the commit that moved it. (Nothing before either existed.)
	at() {
		local v
		v=$(git show "$1:$file" 2>/dev/null | read_version) || true
		if [ -z "$v" ]; then
			v=$(git show "$1:Cargo.toml" 2>/dev/null | awk -F '"' '!done && /^version = ".*"$/ { print $2; done = 1 }') || true
		fi
		printf '%s' "$v"
	}

	base=$(at HEAD)
	set_by=
	for c in $(git rev-list --first-parent HEAD -- "$file" Cargo.toml); do
		if [ "$(at "$c^")" != "$base" ]; then
			set_by=$c
			break
		fi
	done
	if [ -z "$base" ] || [ -z "$set_by" ]; then
		echo "version.sh: no version in $file" >&2
		exit 1
	fi
	since=$(git rev-list --count --first-parent "$set_by..HEAD")
	last=${base##*.}
	if ! [[ "$base" == *.* && "$last" =~ ^[0-9]+$ ]]; then
		echo "version.sh: $base doesn't end in a number to count up from (0.1.0-beta.1, not 0.1.0-beta)" >&2
		exit 1
	fi
	version=${base%.*}.$((last + since))
fi

if [ "$stamp" = true ]; then
	# What the app says it is, compares releases with, and is packaged as.
	awk -v v="$version" -v ch="$channel" '
		/^pub const VERSION: str = "/ { $0 = "pub const VERSION: str = \"" v "\""; done_v = 1 }
		/^pub const STAMPED: bool = / { $0 = "pub const STAMPED: bool = true"; done_s = 1 }
		/^pub const CHANNEL: str = "/ { $0 = "pub const CHANNEL: str = \"" ch "\""; done_c = 1 }
		{ print }
		END { exit !(done_v && done_s && done_c) }' "$file" >"$file.stamped"
	cat "$file.stamped" >"$file"
	rm "$file.stamped"
fi
echo "$version"
