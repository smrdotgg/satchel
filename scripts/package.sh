#!/usr/bin/env bash
# Builds Satchel's package for the platform it runs on, into dist/:
#
#   macOS    dist/Satchel.app (ad-hoc signed) and dist/Satchel-<version>-macos-universal.zip: one
#            binary with an Apple silicon and an Intel slice (lipo), both for macOS 11 or later
#   Linux    dist/satchel-<version>-linux-<arch>.tar.gz: the binary, satchel.desktop, icons,
#            install.sh and uninstall.sh (installs into ~/.local, no root)
#   Windows  dist/satchel-<version>-windows-x86_64.zip: satchel.exe
#
# and in each the README, the licence, and those of what is inside the binary (licenses/).
#
#   scripts/package.sh                 # builds a release first, into build/
#   NO_BUILD=1 scripts/package.sh      # packages what build/ already has
#   ARCH=native scripts/package.sh     # macOS: this Mac's architecture only (no lipo)
#   SLICE=arm64 scripts/package.sh     # macOS: builds one slice of the universal binary and stops
#   SLICE=x86_64 scripts/package.sh    #   (CI builds both at the same time, on two machines)
#   scripts/package.sh --windows-ir    # Linux: build/windows-ir, which Windows needs (below)
#
# It needs `blood` and Clang 19 or later ($BLOOD_CC, or `clang`; on a Mac, Xcode's), and:
#
#   macOS    an Apple silicon Mac: there is no Blood for Intel ones. It builds the Intel slice too.
#   Linux    wgpu-native (scripts/wgpu.sh) and libxcb-randr as static libraries, and the development
#            files README.md lists. $LIBRARY_PATH and $CPATH say where, if not the usual places.
#   Windows  no `blood`: there is none for Windows yet. It finishes the program Linux wrote into
#            build/windows-ir, in Git Bash, with LLVM and Visual Studio's libraries.
#
# The macOS icon (assets/icon/Satchel.icns) is committed; `scripts/package.sh --icns` makes it
# again from scripts/icon.py with iconutil (macOS only).
set -euo pipefail
cd "$(dirname "$0")/.."

fail() {
	echo "package.sh: $1" >&2
	exit 1
}

if [ "${1:-}" = --icns ]; then
	set=$(mktemp -d)/Satchel.iconset
	python3 scripts/icon.py --mac "$set"
	iconutil -c icns "$set" -o assets/icon/Satchel.icns
	rm -rf "$(dirname "$set")"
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

# One slice of the Mac binary. Both are for macOS 11, the Info.plist's LSMinimumSystemVersion;
# Blood's own floor is macOS 15. `generic` is the first Intel Macs' processor: Blood's own choice
# has instructions that Macs from before 2013, and Rosetta before macOS 15, don't.
build_mac() {
	local names
	export MACOSX_DEPLOYMENT_TARGET=11.0
	mkdir -p "build/mac-$1"
	case "$1" in
	arm64) blood build satchel.main --release -o build/mac-arm64/satchel ;;
	x86_64)
		intel_cc build/mac-x86_64/cc
		BLOOD_CC=$PWD/build/mac-x86_64/cc BLOOD_CPU=generic \
			blood build satchel.main --release --target x86_64-apple-darwin -o build/mac-x86_64/satchel
		rm build/mac-x86_64/cc
		# With an empty name in a real one's place, an error would be reported as nobody's.
		names=$(LC_ALL=C tr '\0' '\n' <build/mac-x86_64/satchel | LC_ALL=C grep -ac '^satchel:satchel\.') || true
		echo "Functions with a name: $names"
		if [ "$names" -lt 500 ]; then fail "the functions' names were lost in the Intel slice"; fi
		;;
	*) fail "a slice is arm64 or x86_64, not $1" ;;
	esac
	ls -l "build/mac-$1/satchel"
}

# Writes the compiler Blood calls for the Intel slice to $1: Clang, with one thing in what Blood
# hands it changed. Every file Blood makes says where it could stop with an error by how far the
# function's name is from that note, and the names are all in one file. Clang can't write such a
# distance to another file for Intel Macs ("unsupported relocation with subtraction expression"). So
# every file gets an empty name of its own to measure to, a weak one: the linker drops those for the
# real ones, as it does for every weak symbol, and the distances are then to them.
intel_cc() {
	local cc
	cc=$(command -v "${BLOOD_CC:-clang}") || fail "no clang"
	{
		echo '#!/bin/sh'
		echo "cc=$(quoted "$cc")"
		cat <<-'CC'
			for ir in "$@"; do :; done
			case $ir in *.ll) ;; *) exec "$cc" "$@" ;; esac
			LC_ALL=C sed 's/^\(@\.fn_[0-9a-f]*\) = external hidden constant i8$/\1 = weak hidden constant i8 0, section "__TEXT,__blood_blame", align 1/' \
				"$ir" >"$ir.intel.ll" || exit 1
			left=$#
			for a in "$@"; do
				shift
				left=$((left - 1))
				if [ $left = 0 ]; then a=$ir.intel.ll; fi
				set -- "$@" "$a"
			done
			"$cc" "$@"
			code=$?
			rm -f "$ir.intel.ll"
			exit $code
		CC
	} >"$1"
	chmod 755 "$1"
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
	fail "no $1 (README.md says what a build needs)"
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
				case $a in -Wl,-rpath,*) ;; *) set -- "$@" "$a" ;; esac
			done
			exec "$cc" "-L$work/static" "$work/older-glibc.o" "$@"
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
	glibc=$(objdump -T "$1" | grep -oE 'GLIBC_[0-9.]+' | sort -uV | tail -n1)
	if [ "$(printf '%s\nGLIBC_2.35\n' "$glibc" | sort -V | tail -n1)" != GLIBC_2.35 ]; then
		objdump -T "$1" | grep -F "$glibc" >&2
		fail "the binary needs $glibc; Ubuntu 22.04 has 2.35 (packaging/linux/older-glibc.c)"
	fi
	echo "Needs from the system ($glibc or later):" $needs
}

build_windows() {
	local work res
	[ -f build/windows-ir/MANIFEST.txt ] || fail "no build/windows-ir: write it on Linux with scripts/package.sh --windows-ir"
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

if [ "$os" = Darwin ]; then
	slices="arm64 x86_64"
	if [ "${ARCH:-universal}" = native ]; then slices=$arch; fi
	if [ -n "${SLICE:-}" ]; then
		build_mac "$SLICE"
		exit 0
	fi
fi
if [ "${NO_BUILD:-}" != 1 ]; then
	case "$os" in
	Darwin) for s in $slices; do build_mac "$s"; done ;;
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
	if [ "$slices" = "$arch" ]; then
		cp "build/mac-$arch/satchel" "$app/Contents/MacOS/satchel"
	else
		lipo -create build/mac-arm64/satchel build/mac-x86_64/satchel -output "$app/Contents/MacOS/satchel"
		lipo "$app/Contents/MacOS/satchel" -verify_arch arm64 x86_64
		arch=universal
	fi
	sed "s/@VERSION@/$version/g" packaging/macos/Info.plist >"$app/Contents/Info.plist"
	printf 'APPL????' >"$app/Contents/PkgInfo"
	cp assets/icon/Satchel.icns "$app/Contents/Resources/Satchel.icns"
	cp src/view/fonts/*.ttf "$app/Contents/Resources/fonts/"
	cp LICENSE "$app/Contents/Resources/LICENSE"
	licenses "$app/Contents/Resources/licenses"
	plutil -lint "$app/Contents/Info.plist"
	# Ad-hoc: no Apple Developer ID, so no notarization (see the README's Install section).
	codesign --force --sign - --timestamp=none "$app"
	codesign --verify --strict "$app"
	ditto -c -k --sequesterRsrc --keepParent "$app" "$out/Satchel-$version-macos-$arch.zip"
	;;
Linux)
	name=satchel-$version-linux-$arch
	stage=$out/$name
	mkdir -p "$stage/icons"
	cp "build/linux-$arch/satchel" "$stage/satchel"
	cp packaging/linux/satchel.desktop packaging/linux/install.sh packaging/linux/uninstall.sh "$stage/"
	chmod 755 "$stage/satchel" "$stage/install.sh" "$stage/uninstall.sh"
	cp assets/icon/png/satchel-*.png assets/icon/satchel.svg "$stage/icons/"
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
