#!/bin/sh
# Installs Satchel on macOS or Linux, or updates it, from its newest release on GitHub:
#
#   curl -fsSL https://raw.githubusercontent.com/smrdotgg/satchel/main/install.sh | sh
#
#   macOS  Satchel.app in /Applications (in ~/Applications when that's where it is already, or
#          when this account can't write to /Applications)
#   Linux  ~/.local/bin/satchel, its menu entry and icons (the package's own install.sh)
#
# For this user, without root. Settings and history stay as they are. Windows has install.ps1.
#
# SATCHEL_GITHUB_TOKEN: sent to GitHub's API with the one question asked there. Only CI needs it,
# where many machines share an address and its hourly limit.
set -eu

repo=smrdotgg/satchel
tmp=
stage=
app=

fail() {
	printf "Couldn't install Satchel: %s\n" "$*" >&2
	exit 1
}

# However this ends: an app moved aside goes back if nothing took its place.
clean_up() {
	if [ -n "$stage" ]; then
		if [ -d "$stage/old.app" ] && [ ! -e "$app" ]; then
			mv "$stage/old.app" "$app"
		fi
		rm -rf "$stage"
	fi
	[ -z "$tmp" ] || rm -rf "$tmp"
}

# The address of the package with the highest version, from GitHub's list of releases on stdin.
# $1 is its name as a pattern. Goes by version, not by the list's order, and skips tags that
# aren't versions (previews). GitHub's own "latest release" leaves out alphas, so far all of them.
newest() {
	grep -Eo "https://github\.com/$repo/releases/download/v[0-9][^/\"]*/$1" |
		awk -F/ '{
			v = substr($8, 2)
			split(v, part, "-")
			split(part[1], n, ".")
			key = sprintf("%05d%05d%05d", n[1], n[2], n[3])
			pre = substr(v, length(part[1]) + 2)
			if (pre == "") key = key "~" # 0.1.0 comes after 0.1.0-alpha.9
			count = split(pre, p, ".")
			for (i = 1; i <= count; i++)
				key = key "." (p[i] ~ /^[0-9]+$/ ? sprintf("%09d", p[i]) : p[i])
			print key " " $0
		}' | LC_ALL=C sort | tail -n 1 | cut -d ' ' -f 2
}

install_mac() {
	apps=/Applications
	if [ ! -d "$apps/Satchel.app" ] && [ -d "$HOME/Applications/Satchel.app" ] || [ ! -w "$apps" ]; then
		apps=$HOME/Applications
		mkdir -p "$apps"
	fi
	app=$apps/Satchel.app
	# Unpacked beside its place, so the swap is two renames on one disk.
	stage=$(mktemp -d "$apps/.satchel-install.XXXXXX")
	ditto -x -k "$tmp/package" "$stage"
	codesign --verify --strict "$stage/Satchel.app" || fail "the download is damaged; try again"
	if [ -e "$app" ]; then
		mv "$app" "$stage/old.app"
	fi
	mv "$stage/Satchel.app" "$app"
	echo "Installed $("$app/Contents/MacOS/satchel" --version): $app"
	echo "Open it from Applications, or with: open -a Satchel"
}

install_linux() {
	tar -xzf "$tmp/package" -C "$tmp"
	set -- "$tmp"/satchel-*
	# Before it replaces one that works. (126: /tmp doesn't let programs run, which says nothing.)
	code=0
	"$1/satchel" --version || code=$?
	case $code in
	0 | 126) ;;
	*) fail "this version doesn't run on this system (see above)" ;;
	esac
	sh "$1/install.sh"
	# Loaded when Satchel starts under X11, so nothing above misses it. Desktops have it.
	if libraries=$(PATH=$PATH:/usr/sbin:/sbin ldconfig -p 2>/dev/null); then
		case $libraries in
		*libxkbcommon-x11.so*) ;;
		*) echo "Note: under X11 it also needs libxkbcommon-x11 (on Debian and Ubuntu: sudo apt install libxkbcommon-x11-0)." ;;
		esac
	fi
}

# Everything runs from here, so a script cut short on the way does nothing.
main() {
	case $(uname -s) in
	Darwin)
		case $(uname -m) in
		arm64) ;;
		*) fail "Satchel on macOS requires Apple Silicon (arm64); Intel Macs are not supported" ;;
		esac
		package='Satchel-[^/"]*-macos-(arm64|universal)\.zip'
		;;
	Linux)
		case $(uname -m) in
		x86_64 | amd64) arch=x86_64 ;;
		aarch64 | arm64) arch=arm64 ;;
		*) fail "there's no Linux version for $(uname -m) yet, only x86_64 and arm64" ;;
		esac
		package="satchel-[^/\"]*-linux-$arch\.tar\.gz"
		;;
	MINGW* | MSYS* | CYGWIN*)
		fail "on Windows, run this in PowerShell: irm https://raw.githubusercontent.com/$repo/main/install.ps1 | iex"
		;;
	*) fail "there's no version for $(uname -s)" ;;
	esac

	tmp=$(mktemp -d)
	trap clean_up EXIT
	trap 'exit 1' HUP INT TERM

	set --
	if [ -n "${SATCHEL_GITHUB_TOKEN:-}" ]; then
		set -- -H "Authorization: Bearer $SATCHEL_GITHUB_TOKEN"
	fi
	curl -fsSL --retry 3 "$@" "https://api.github.com/repos/$repo/releases" >"$tmp/releases" ||
		fail "GitHub didn't answer; try again later, or download it from https://github.com/$repo/releases"
	url=$(newest "$package" <"$tmp/releases")
	[ -n "$url" ] || fail "found no package for this system at https://github.com/$repo/releases"

	echo "Downloading $url"
	progress=-s
	[ ! -t 2 ] || progress=--progress-bar
	curl -fSL --retry 3 $progress -o "$tmp/package" "$url" || fail "the download failed; try again"
	case $(uname -s) in
	Darwin) install_mac ;;
	*) install_linux ;;
	esac
}

main
