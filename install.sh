#!/bin/sh
# Installs Satchel on macOS or Linux, or updates it, from release.smr.gg:
#
#   curl -fsSL https://satchel.smr.gg/install.sh | sh
#
#   macOS  Satchel.app in /Applications (in ~/Applications when that's where it is already, or
#          when this account can't write to /Applications)
#   Linux  ~/.local/bin/satchel, its menu entry and icons (the package's own install.sh)
#
# For this user, without root. Settings and history stay as they are. Windows has install.ps1.
#
# SATCHEL_CHANNEL: release channel to install from (default: stable; e.g. preview-<slug>).
set -eu

origin=https://satchel.smr.gg/release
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

# Reads version and targets[$1].{url,size,sha256} from a release.smr.gg manifest on stdin.
# Pure POSIX awk (no jq/python needed); handles arbitrary key order, whitespace and nesting.
parse_manifest() {
	awk -v target="$1" '
	{ s = s $0 "\n" }
	END {
		n = length(s)
		i = 1
		depth = 0
		cur_key = ""
		ver = ""; url = ""; size = ""; sha = ""
		while (i <= n) {
			c = substr(s, i, 1)
			if (c == " " || c == "\t" || c == "\r" || c == "\n") {
				i++
			} else if (c == "{") {
				if (depth > 0) path[depth] = cur_key
				depth++
				is_obj[depth] = 1
				expect_key[depth] = 1
				cur_key = ""
				i++
			} else if (c == "}") {
				if (depth > 0) depth--
				cur_key = ""
				i++
			} else if (c == "[") {
				if (depth > 0) path[depth] = cur_key
				depth++
				is_obj[depth] = 0
				expect_key[depth] = 0
				cur_key = ""
				i++
			} else if (c == "]") {
				if (depth > 0) depth--
				cur_key = ""
				i++
			} else if (c == ":") {
				expect_key[depth] = 0
				i++
			} else if (c == ",") {
				if (is_obj[depth]) {
					expect_key[depth] = 1
					cur_key = ""
				}
				i++
			} else if (c == "\"") {
				i++
				val = ""
				while (i <= n) {
					ch = substr(s, i, 1)
					if (ch == "\\") {
						i++
						esc = substr(s, i, 1)
						if (esc == "\"" || esc == "\\" || esc == "/") val = val esc
						else if (esc == "n") val = val "\n"
						else if (esc == "r") val = val "\r"
						else if (esc == "t") val = val "\t"
						else if (esc == "u") {
							hex = substr(s, i + 1, 4)
							if (hex ~ /^[0-9a-fA-F]{4}$/) {
								h = tolower(hex)
								if (substr(h, 1, 2) == "00") {
									cp = (index("0123456789abcdef", substr(h, 3, 1)) - 1) * 16 + (index("0123456789abcdef", substr(h, 4, 1)) - 1)
									if (cp >= 32 && cp <= 126) val = val sprintf("%c", cp)
									else exit 2
								} else {
									exit 2
								}
								i += 4
							} else {
								exit 2
							}
						} else val = val esc
						i++
					} else if (ch == "\"") {
						i++
						break
					} else {
						val = val ch
						i++
					}
				}
				if (is_obj[depth] && expect_key[depth]) {
					cur_key = val
				} else if (is_obj[depth]) {
					if (depth == 1 && cur_key == "version") ver = val
					else if (depth == 3 && path[1] == "targets" && path[2] == target) {
						if (cur_key == "url") url = val
						else if (cur_key == "sha256") sha = val
					}
				}
			} else {
				start = i
				while (i <= n) {
					ch = substr(s, i, 1)
					if (ch == " " || ch == "\t" || ch == "\r" || ch == "\n" || ch == "," || ch == "}" || ch == "]") break
					i++
				}
				tok = substr(s, start, i - start)
				if (is_obj[depth] && !expect_key[depth] && depth == 3 && path[1] == "targets" && path[2] == target && cur_key == "size") {
					size = tok
				}
			}
		}
		printf "%s\n%s\n%s\n%s\n", ver, url, size, sha
	}'
}

verify_package() {
	pkg=$1
	want_size=$2
	want_sha=$3
	got_size=$(wc -c <"$pkg" | tr -d '[:space:]')
	[ "$got_size" = "$want_size" ] || fail "downloaded package size mismatch (got $got_size bytes, expected $want_size)"
	if command -v sha256sum >/dev/null 2>&1; then
		got_sha=$(sha256sum "$pkg" | awk '{print $1}')
	elif command -v shasum >/dev/null 2>&1; then
		got_sha=$(shasum -a 256 "$pkg" | awk '{print $1}')
	else
		fail "need sha256sum or shasum to verify the download"
	fi
	got_sha=$(printf '%s' "$got_sha" | LC_ALL=C tr 'A-F' 'a-f')
	[ "$got_sha" = "$want_sha" ] || fail "downloaded package checksum mismatch; try again"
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
		arm64) target=macos-arm64 ;;
		*) fail "Satchel on macOS requires Apple Silicon (arm64); Intel Macs are not supported" ;;
		esac
		;;
	Linux)
		case $(uname -m) in
		x86_64 | amd64) target=linux-x64 ;;
		aarch64 | arm64) target=linux-arm64 ;;
		*) fail "there's no Linux version for $(uname -m) yet, only x86_64 and arm64" ;;
		esac
		;;
	MINGW* | MSYS* | CYGWIN*)
		fail "on Windows, run this in PowerShell: irm https://satchel.smr.gg/install.ps1 | iex"
		;;
	*) fail "there's no version for $(uname -s)" ;;
	esac

	channel=${SATCHEL_CHANNEL:-stable}
	case $channel in
	'' | *[!a-zA-Z0-9._-]*) fail "invalid SATCHEL_CHANNEL: $channel" ;;
	esac

	tmp=$(mktemp -d)
	trap clean_up EXIT
	trap 'exit 1' HUP INT TERM

	manifest_url="$origin/desktop/$channel.json"
	curl -q --no-insecure -fsSL --proto =https --proto-redir =https --retry 3 "$manifest_url" >"$tmp/manifest.json" ||
		fail "couldn't reach $manifest_url; try again later"

	fields=$(parse_manifest "$target" <"$tmp/manifest.json")
	version=
	url=
	size=
	sha256=
	{
		IFS= read -r version || true
		IFS= read -r url || true
		IFS= read -r size || true
		IFS= read -r sha256 || true
	} <<EOF
$fields
EOF

	if [ -z "$version" ] || [ -z "$url" ]; then
		fail "found no package for $target in $manifest_url"
	fi
	case $url in
	"$origin"/*) ;;
	*) fail "refused download URL outside $origin/" ;;
	esac
	case $size in
	'' | *[!0-9]*) fail "invalid package size in manifest" ;;
	esac
	if [ "$size" -le 0 ]; then
		fail "invalid package size in manifest"
	fi
	sha256=$(printf '%s' "$sha256" | LC_ALL=C tr 'A-F' 'a-f')
	case $sha256 in
	*[!0-9a-f]*) fail "invalid SHA-256 in manifest" ;;
	esac
	[ "${#sha256}" -eq 64 ] || fail "invalid SHA-256 in manifest"

	echo "Downloading Satchel $version ($url)"
	progress=-s
	[ ! -t 2 ] || progress=--progress-bar
	curl -q --no-insecure -fSL --proto =https --proto-redir =https --retry 3 "$progress" -o "$tmp/package" "$url" ||
		fail "the download failed; try again"
	verify_package "$tmp/package" "$size" "$sha256"

	case $(uname -s) in
	Darwin) install_mac ;;
	*) install_linux ;;
	esac
}

main
