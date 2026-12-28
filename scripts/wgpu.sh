#!/usr/bin/env bash
# Puts wgpu-native where Linux builds look for it: it's what the UI library draws with there.
# Its headers and its static library only, so whatever is built has it inside, and an installed
# Satchel stays one file.
#
#   sudo scripts/wgpu.sh              # into /usr/local, where Blood's UI library looks
#   scripts/wgpu.sh ~/wgpu            # somewhere else (then CPATH and LIBRARY_PATH have to name it)
#   FROM=wgpu.zip scripts/wgpu.sh …   # from a copy already downloaded
#
# The version is the one Blood's UI library is written for. Change it together with BLOOD_REV, and
# the checksum with it.
set -euo pipefail

version=v29.0.1.1
case "$(uname -s)-$(uname -m)" in
Linux-x86_64)
	zip=wgpu-linux-x86_64-release.zip
	sum=95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a
	;;
Linux-aarch64)
	zip=wgpu-linux-aarch64-release.zip
	sum=015fcdf1dbae82e614a783cc38017e5399ae0927a889fe9b69c9b664bc61b47a
	;;
*)
	echo "wgpu.sh: no checksum here for wgpu-native on $(uname -s) $(uname -m)" >&2
	exit 1
	;;
esac
prefix=${1:-/usr/local}

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if [ -n "${FROM:-}" ]; then
	cp "$FROM" "$tmp/$zip"
else
	curl -fsSL --retry 5 --retry-all-errors -o "$tmp/$zip" \
		"https://github.com/gfx-rs/wgpu-native/releases/download/$version/$zip"
fi
echo "$sum  $tmp/$zip" | sha256sum -c --quiet -
unzip -q "$tmp/$zip" 'include/*' lib/libwgpu_native.a -d "$tmp/out"
mkdir -p "$prefix/include/webgpu" "$prefix/lib"
install -m 644 "$tmp"/out/include/webgpu/*.h "$prefix/include/webgpu/"
install -m 644 "$tmp/out/lib/libwgpu_native.a" "$prefix/lib/"
echo "wgpu-native $version is in $prefix"
