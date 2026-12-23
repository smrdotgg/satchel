#!/usr/bin/env bash
# Builds Satchel's Linux package with Blood, into dist/:
#
#   dist/satchel-<version>-linux-<arch>-blood.tar.gz: the binary, libwgpu_native.so (which draws),
#   satchel.desktop, icons, install.sh and uninstall.sh (installs into ~/.local, no root)
#
#   scripts/package-blood.sh
#   WGPU_LIB=/some/dir scripts/package-blood.sh   # where libwgpu_native.so is, if it isn't found
#
# Neither Blood nor wgpu has to be there where the package runs. The binary looks for
# libwgpu_native.so beside itself (the unpacked folder), then in ../lib/satchel (where install.sh
# puts it), and nowhere of the build machine's: another version of it would crash. What else it
# needs is the system's, and listed at the end.
#
# It needs `blood` and Clang ($BLOOD_CC, or `clang`). A $BLOOD_CC that adds a run path of its own is
# refused at the end.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "$(uname -s)" != Linux ]; then
	echo "package-blood.sh: only Linux so far, not $(uname -s)" >&2
	exit 1
fi
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n1)
arch=$(uname -m)
case "$arch" in arm64 | aarch64) arch=arm64 ;; x86_64 | amd64) arch=x86_64 ;; esac

wgpu=
IFS=: read -ra dirs <<<"${WGPU_LIB:-${LIBRARY_PATH:-}:/usr/local/lib:/usr/lib}"
for d in "${dirs[@]}"; do
	if [ -n "$d" ] && [ -f "$d/libwgpu_native.so" ]; then
		wgpu=$d/libwgpu_native.so
		break
	fi
done
if [ -z "$wgpu" ]; then
	echo "package-blood.sh: no libwgpu_native.so (set WGPU_LIB to the folder it's in)" >&2
	exit 1
fi

name=satchel-$version-linux-$arch-blood
stage=dist/$name
rm -rf "$stage" "dist/$name.tar.gz"
mkdir -p "$stage/icons"
work=$(mktemp -d)
trap 'rm -rf "$work" "$stage"' EXIT

# Blood passes its own run path (/usr/local/lib) to the linker, and has no option for another. So the
# compiler it calls is this: Clang, with that one swapped for ours. Blood clears the environment it
# runs in, so what Clang needs from it is written down.
runpath='$ORIGIN:$ORIGIN/../lib/satchel'
quoted() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }
{
	echo '#!/bin/sh'
	for v in CPATH LIBRARY_PATH; do
		if [ -n "${!v:-}" ]; then echo "export $v=$(quoted "${!v}")"; fi
	done
	echo "cc=$(quoted "$(command -v "${BLOOD_CC:-clang}")")"
	echo "ours=$(quoted "-Wl,-rpath,$runpath")"
	cat <<-'CC'
		for a in "$@"; do
			case $a in -c | -S | -E | -fsyntax-only | --version | -v | -dumpmachine | -print-*) exec "$cc" "$@" ;; esac
		done
		for a in "$@"; do
			shift
			case $a in -Wl,-rpath,*) ;; *) set -- "$@" "$a" ;; esac
		done
		exec "$cc" "$@" "$ours"
	CC
} >"$work/cc"
chmod 755 "$work/cc"
# Any 64-bit PC, as the package has always run on: Blood's own choice needs AVX2.
if [ "$arch" = x86_64 ]; then export BLOOD_CPU=${BLOOD_CPU:-x86-64}; fi
BLOOD_CC=$work/cc blood build satchel.main --release -o "$stage/satchel"

cp "$wgpu" "$stage/libwgpu_native.so"
strip --strip-unneeded "$stage/libwgpu_native.so"
chmod 644 "$stage/libwgpu_native.so"
cp packaging/linux/satchel.desktop packaging/linux/install.sh packaging/linux/uninstall.sh "$stage/"
chmod 755 "$stage/satchel" "$stage/install.sh" "$stage/uninstall.sh"
cp assets/icon/png/satchel-*.png assets/icon/satchel.svg "$stage/icons/"
cp README.md LICENSE "$stage/"

got=$(readelf -d "$stage/satchel" | sed -n 's/.*(R\(UN\)\{0,1\}PATH).*\[\(.*\)\]/\2/p')
if [ "$got" != "$runpath" ]; then
	echo "package-blood.sh: the binary looks for its libraries in “$got”, not “$runpath” (does \$BLOOD_CC add a run path?)" >&2
	exit 1
fi
found=$(env -i PATH=/usr/bin:/bin ldd "$stage/satchel" | sed -n 's/.*libwgpu_native\.so => \(.*\) (.*/\1/p')
if [ "$found" != "$PWD/$stage/libwgpu_native.so" ] && [ "$found" != "$stage/libwgpu_native.so" ]; then
	echo "package-blood.sh: the binary finds libwgpu_native.so at “$found”, not beside itself" >&2
	exit 1
fi

tar -C dist -czf "dist/$name.tar.gz" "$name"
ls -l "$stage/satchel" "$stage/libwgpu_native.so" "dist/$name.tar.gz"
echo "Needs from the system:"
readelf -d "$stage/satchel" "$stage/libwgpu_native.so" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/  \1/p' | grep -v libwgpu_native | sort -u
