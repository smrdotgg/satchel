#!/usr/bin/env bash
# Builds Satchel's package for the platform it runs on, into dist/:
#
#   macOS    dist/Satchel.app (ad-hoc signed) and dist/Satchel-<version>-macos-arm64.zip
#            (Apple Silicon, macOS 14.4 or later)
#   Linux    dist/satchel-<version>-linux-<arch>.tar.gz: the binary, satchel.desktop, icons,
#            install.sh and uninstall.sh (installs into ~/.local, no root)
#   Windows  dist/satchel-<version>-windows-x86_64.zip: satchel.exe
#
# and in each the README, the licence, and those of what is inside the binary (licenses/).
#
#   scripts/package.sh                 # builds a release first, into build/
#   NO_BUILD=1 scripts/package.sh      # packages what build/ already has
#   scripts/package.sh --windows-ir    # export build/windows-ir (LLVM IR) for scripts/windows-exe.sh
#
# It needs `blood` and Clang 19 or later ($BLOOD_CC, or `clang`; on a Mac, Xcode's), and:
#
#   macOS    an Apple Silicon Mac.
#   Linux    wgpu-native (scripts/wgpu.sh) and libxcb-randr as static libraries, and the development
#            files docs/GUIDE.md lists. $LIBRARY_PATH and $CPATH say where, if not the usual places.
#   Windows  Blood for Windows, LLVM (clang/lld-link/llvm-rc) and Visual Studio's libraries in Git Bash.
#
# The icons in assets/icon/ are committed; `scripts/package.sh --icns` rebuilds
# assets/icon/Satchel.icns from the render master (scripts/icon.py, pure Python).
set -euo pipefail
cd "$(dirname "$0")/.."

fail() {
	echo "package.sh: $1" >&2
	exit 1
}

if [ "${1:-}" = --icns ]; then
	python3 scripts/icon.py --icns assets/icon/Satchel.icns
	echo "assets/icon/Satchel.icns"
	exit 0
fi

if [ "${1:-}" = --windows-ir ]; then
	scripts/windows-exe.sh export satchel.main build/windows-ir
	exit 0
fi

version=$(scripts/version.sh --built)
os=$(uname -s)
arch=$(uname -m)
case "$arch" in arm64 | aarch64) arch=arm64 ;; x86_64 | amd64) arch=x86_64 ;; esac

# ---- Building ----------------------------------------------------------------------------------

# $1 as one word for a shell to read.
quoted() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

# Apple Silicon binary for macOS 14.4 (Info.plist's LSMinimumSystemVersion; Blood's runtime floor is 14.4).
build_mac() {
	if [ "$arch" != arm64 ]; then
		fail "macOS packages require Apple Silicon (arm64); Intel Macs are not supported"
	fi
	export MACOSX_DEPLOYMENT_TARGET=14.4
	mkdir -p build/mac-arm64
	blood build satchel.main --release -o build/mac-arm64/satchel
	ls -l build/mac-arm64/satchel
}

# The first of the folders libraries are in that has $1.
library() {
	local d dirs
	IFS=: read -ra dirs <<<"${LIBRARY_PATH:-}:/usr/local/lib:/usr/lib/$(uname -m)-linux-gnu:/usr/lib64:/usr/lib"
	for d in "${dirs[@]}"; do
		if [ -n "$d" ] && [ -f "$d/$1" ]; then
			echo "$d/$1"
			return
		fi
	done
	fail "no $1 (docs/GUIDE.md says what a build needs)"
}

# The Linux binary has wgpu-native and libxcb-randr inside it, so it's one file and doesn't need a
# library people don't have. Blood has no option for that, nor for leaving out the run path its UI
# library asks for (/usr/local/lib, where a library from somewhere else could be). So the compiler it
# calls is this script: Clang, with the static libraries put first and that run path taken out.
# Blood clears the environment it runs in, so what Clang needs from it is written down.
build_linux() {
	local work cc wgpu randr v
	work=$PWD/build/linux-$arch
	cc=$(command -v "${BLOOD_CC:-clang}") || fail "no clang"
	wgpu=$(library libwgpu_native.a)
	randr=$(library libxcb-randr.a)
	rm -rf "$work"
	mkdir -p "$work/static"
	ln -s "$wgpu" "$randr" "$work/static/"
	"$cc" -O2 -Wall -Werror -c packaging/linux/older-glibc.c -o "$work/older-glibc.o"
	{
		echo '#!/bin/sh'
		for v in CPATH LIBRARY_PATH; do
			if [ -n "${!v:-}" ]; then echo "export $v=$(quoted "${!v}")"; fi
		done
		echo "cc=$(quoted "$cc")"
		echo "work=$(quoted "$work")"
		cat <<-'CC'
			for a in "$@"; do
				case $a in -c | -S | -E | -fsyntax-only | --version | -v | -dumpmachine | -print-*) exec "$cc" "$@" ;; esac
			done
			for a in "$@"; do
				shift
				case $a in -Wl,-rpath,* | -Wl,-z,pack-relative-relocs | -Wl,--pack-dyn-relocs=*) ;; *) set -- "$@" "$a" ;; esac
			done
			exec "$cc" "-L$work/static" "$work/older-glibc.o" "$@" -Wl,-z,nopack-relative-relocs
		CC
	} >"$work/cc"
	chmod 755 "$work/cc"
	# Any 64-bit PC, as Satchel has always run on: Blood's own choice needs one from 2013 or later.
	case "$arch" in x86_64) export BLOOD_CPU=x86-64 ;; *) export BLOOD_CPU=generic ;; esac
	BLOOD_CC=$work/cc blood build satchel.main --release -o "$work/satchel"
	rm -r "$work/static" "$work/older-glibc.o" "$work/cc"
	check_linux "$work/satchel"
}

# An installed Satchel updates itself by taking the new binary only, so a new one may not need
# anything the last one didn't: it wouldn't start, and Satchel would stay on the old version. These
# are on every desktop that shows windows. Adding to them is a decision, not a side effect.
check_linux() {
	local needs new glibc
	needs=$(readelf -d "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort)
	new=$(echo "$needs" | grep -vE '^(ld-linux.*|lib(c|m|gcc_s|xcb|wayland-client|xkbcommon|fontconfig|freetype|harfbuzz))\.so\.[0-9]+$' || true)
	if [ -n "$new" ]; then fail "the binary needs a library the last one didn't: $new"; fi
	if readelf -d "$1" | grep -E '\((RPATH|RUNPATH)\)'; then fail "the binary has a run path of the build machine's"; fi
	if readelf -V "$1" | grep -q 'GLIBC_ABI_DT_RELR'; then
		fail "the binary requires GLIBC_ABI_DT_RELR (glibc 2.36+); pass -Wl,-z,nopack-relative-relocs"
	fi
	glibc=$(objdump -T "$1" | grep -oE 'GLIBC_[0-9.]+' | sort -uV | tail -n1)
	if [ "$(printf '%s\nGLIBC_2.35\n' "$glibc" | sort -V | tail -n1)" != GLIBC_2.35 ]; then
		objdump -T "$1" | grep -F "$glibc" >&2
		fail "the binary needs $glibc; Ubuntu 22.04 has 2.35 (packaging/linux/older-glibc.c)"
	fi
	echo "Needs from the system ($glibc or later):" $needs
}

build_windows() {
	local work res
	if [ ! -f build/windows-ir/MANIFEST.txt ]; then
		scripts/windows-exe.sh export satchel.main build/windows-ir
	fi
	work=build/windows-x86_64
	rm -rf $work
	mkdir -p $work
	cp assets/icon/satchel.ico packaging/windows/satchel.manifest $work/
	sed "s/@VERSION@/$version/g; s/@NUMBERS@/$(echo "${version%%[-+]*}" | tr . ,),0/g" packaging/windows/satchel.rc >$work/satchel.rc
	(cd $work && llvm-rc -no-preprocess -FO satchel.res satchel.rc)
	res=$PWD/$work/satchel.res
	if command -v cygpath >/dev/null; then res=$(cygpath -m "$res"); fi
	# No console window of its own. Its output still arrives where a script reads it.
	scripts/windows-exe.sh link build/windows-ir $work/satchel.exe \
		-Wl,/SUBSYSTEM:WINDOWS -Wl,/ENTRY:mainCRTStartup "$res"
}

if [ "${NO_BUILD:-}" != 1 ]; then
	case "$os" in
	Darwin) build_mac ;;
	Linux) build_linux ;;
	*) build_windows ;;
	esac
fi

# ---- Packaging ---------------------------------------------------------------------------------

out=dist
rm -rf "$out"
mkdir -p "$out"

# The licences of what is inside the binary: Inter and Blood everywhere, the rest on Linux.
licenses() {
	mkdir -p "$1"
	cp packaging/licenses/blood.txt "$1/"
	cp src/view/fonts/Inter-LICENSE.txt "$1/inter.txt"
	if [ "$os" = Linux ]; then cp packaging/licenses/wgpu-native.txt packaging/licenses/libxcb.txt "$1/"; fi
}

case "$os" in
Darwin)
	app=$out/Satchel.app
	mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/fonts"
	cp build/mac-arm64/satchel "$app/Contents/MacOS/satchel"
	sed "s/@VERSION@/$version/g" packaging/macos/Info.plist >"$app/Contents/Info.plist"
	printf 'APPL????' >"$app/Contents/PkgInfo"
	cp assets/icon/Satchel.icns "$app/Contents/Resources/Satchel.icns"
	cp src/view/fonts/*.ttf "$app/Contents/Resources/fonts/"
	cp LICENSE "$app/Contents/Resources/LICENSE"
	licenses "$app/Contents/Resources/licenses"
	plutil -lint "$app/Contents/Info.plist"
	# Ad-hoc: no Apple Developer ID, so no notarization (docs/GUIDE.md, "Install").
	codesign --force --sign - --timestamp=none "$app"
	codesign --verify --strict "$app"
	ditto -c -k --sequesterRsrc --keepParent "$app" "$out/Satchel-$version-macos-arm64.zip"
	;;
Linux)
	name=satchel-$version-linux-$arch
	stage=$out/$name
	mkdir -p "$stage/icons"
	cp "build/linux-$arch/satchel" "$stage/satchel"
	cp packaging/linux/satchel.desktop packaging/linux/install.sh packaging/linux/uninstall.sh "$stage/"
	chmod 755 "$stage/satchel" "$stage/install.sh" "$stage/uninstall.sh"
	cp assets/icon/png/satchel-*.png "$stage/icons/"
	cp README.md LICENSE "$stage/"
	licenses "$stage/licenses"
	tar -C "$out" -czf "$out/$name.tar.gz" "$name"
	rm -rf "$stage"
	;;
MINGW* | MSYS* | CYGWIN*)
	name=satchel-$version-windows-x86_64
	stage=$out/$name
	mkdir -p "$stage"
	cp build/windows-x86_64/satchel.exe "$stage/satchel.exe"
	cp README.md LICENSE "$stage/"
	licenses "$stage/licenses"
	if command -v 7z >/dev/null 2>&1; then
		(cd "$out" && 7z a -tzip -bd "$name.zip" "$name" >/dev/null)
	else
		powershell -NoProfile -Command "Compress-Archive -Path '$stage' -DestinationPath '$out/$name.zip'"
	fi
	rm -rf "$stage"
	;;
*)
	fail "no package for $os"
	;;
esac
ls -l "$out"
