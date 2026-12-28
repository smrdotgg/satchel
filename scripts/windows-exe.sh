#!/usr/bin/env bash
# Makes a Windows program in two halves, because Blood has no release for Windows: another machine
# writes it out as LLVM IR, and Windows compiles and links that with Clang alone.
#
#   scripts/windows-exe.sh export ENTRY IR                    # on Linux: IR, a folder, from ENTRY
#   scripts/windows-exe.sh link IR OUT.exe [LINKER INPUT …]   # on Windows, in Git Bash
#
# `export` runs in the workspace the entry is in, and takes $PROFILE (--release, or --dev).
#
# `link` does what the bootstrap script Blood puts into IR does, side by side instead of one file
# after the other, and adds what that script doesn't know: the system libraries the packages name.
# Each file is compiled exactly as IR/MANIFEST.txt says. The LLVM on GitHub's Windows machines will
# do (Clang 19 or later, for the fonts in src/view/fonts.c), with Visual Studio's libraries, which
# it finds by itself.
set -euo pipefail

if [ "${1:-}" = export ]; then
	entry=$2 ir=$3
	# Only an earlier export is thrown away, never another folder named by mistake.
	if [ -e "$ir" ]; then
		if [ ! -f "$ir/MANIFEST.txt" ] || [ ! -f "$ir/bootstrap.ps1" ]; then
			echo "windows-exe.sh: $ir is there and isn't a program exported before" >&2
			exit 1
		fi
		rm -rf "$ir"
	fi
	mkdir -p "$(dirname "$ir")"
	# Any 64-bit PC, as Satchel has always run on: Blood's own choice needs one from 2013 or later.
	BLOOD_CPU=x86-64 blood build "$entry" "${PROFILE:---release}" --emit ir --target x86_64-pc-windows-msvc -o "$ir"
	# From `windows: Link { … libs: [ … ] … }` in each package that has one.
	for p in src/package.blood pkg/ui/package.blood; do
		libs=$(sed -n '/^ *windows: Link {/,/}/p' "$p" | grep -o ' libs: \[[^]]*\]' | grep -o '"[^"]*"' | tr -d '"')
		echo "$libs"
	done | sort -u >"$ir/LIBS.txt"
	exit 0
fi
if [ "${1:-}" != link ] || [ $# -lt 3 ]; then
	echo "usage: windows-exe.sh export ENTRY IR | link IR OUT.exe [LINKER INPUT …]" >&2
	exit 1
fi
ir=$2
case "$3" in /* | [A-Za-z]:*) out=$3 ;; *) out=$PWD/$3 ;; esac
shift 3
cc=${CC:-clang}
export cc

cd "$ir"
if ! grep -qx 'target: x86_64-pc-windows-msvc' MANIFEST.txt; then
	echo "windows-exe.sh: $ir isn't a program exported for x86_64-pc-windows-msvc" >&2
	exit 1
fi
rm -rf obj
mkdir obj

# Lines of `flags file object`: the flags are a file, one for each `cflags:` or `native-cflags:`.
todo=obj/todo
: >$todo
n=0
while read -r key rest; do
	case "$key" in
	cflags:) echo "$rest" >obj/ir.rsp ;;
	native-cflags:)
		n=$((n + 1))
		echo "$rest" >obj/native$n.rsp
		;;
	native-src:)
		file=${rest%% *}
		echo "obj/native$n.rsp $file obj/$(echo "$file" | tr / _).obj" >>$todo
		;;
	[0-9][0-9][0-9][0-9]-*.ll) echo "obj/ir.rsp $key obj/$key.obj" >>$todo ;;
	esac
done < <(tr -d '\r' <MANIFEST.txt)

xargs -P "$(nproc)" -L 1 sh -c 'exec "$cc" "@$0" -c "$1" -o "$2"' <$todo

# Blood's own for a release: `$linkFlags = @('…', '…')` and `$sysLibs = @(…)` in its script.
list() { tr -d '\r' <bootstrap.ps1 | sed -n "s/^[[:space:]]*\$$1 = @('\(.*\)')\$/\1/p" | sed "s/', '/\n/g"; }
flags=$(list linkFlags)
syslibs=$(list sysLibs)
if [ -z "$flags" ] || [ -z "$syslibs" ]; then
	echo "windows-exe.sh: can't find the linker's flags in bootstrap.ps1" >&2
	exit 1
fi
# Clang's own helpers: a processor as old as the ones Satchel runs on has no instruction for turning
# half floats into floats. Clang doesn't link them by itself on Windows.
builtins=$("$cc" --target=x86_64-pc-windows-msvc --rtlib=compiler-rt -print-libgcc-file-name | tr -d '\r' | tr '\\' /)
if [ ! -f "$builtins" ]; then
	echo "windows-exe.sh: $cc has no runtime library at $builtins" >&2
	exit 1
fi
{
	printf '%s\n' --target=x86_64-pc-windows-msvc "$flags" -Wl,/MANIFEST:NO "$@"
	awk '{ print $3 }' $todo
	echo "\"$builtins\""
	echo "$syslibs"
	tr -d '\r' <LIBS.txt | sed 's/^/-l/'
} >obj/link.rsp
"$cc" -o "$out" @obj/link.rsp
rm -rf obj
ls -l "$out"
