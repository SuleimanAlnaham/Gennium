#!/bin/sh
# Installs Gennium on macOS and Linux, or brings it up to date:
#
#   curl -fsSL https://github.com/mubaroqadb/Gennium/releases/latest/download/install.sh | sh
#
# It downloads the file for this computer from the release this script belongs to, checks its signature, and installs it.
# When the check fails, nothing is installed. On macOS Gennium.app goes to the Applications folder; on Linux the package
# is installed with apt, or unpacked into /usr/local where there is no apt. Bookmarks and settings are not touched.
#
# GENNIUM_FROM: another place that has the same files. GENNIUM_TO: another folder for Gennium.app.
set -eu

version=@VERSION@
# The public half of the key that signs every release, as in src/update.rs. The other half is not on GitHub.
key=MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEmwXDp/5b7aIvo+S44z5i1cm5CuPzfQvxKKbvbnzuKVjjEbB3/wo4pIUsyEmvLfBvOkQPx37gxiEHDuNcSHUOyg==
from=${GENNIUM_FROM:-https://github.com/mubaroqadb/Gennium/releases/download/v$version}

stop() {
	echo "Gennium was not installed: $*" >&2
	exit 1
}

has() { command -v "$1" >/dev/null 2>&1; }

# As the administrator; asks for the password when it is needed.
root() {
	if [ "$(id -u)" = 0 ]; then "$@"; elif has sudo; then sudo "$@"; else stop "it takes sudo to run: $*"; fi
}

get() {
	if has curl; then
		# Not with --retry: curl 8.14.1, which comes with macOS, then reports success even when it failed.
		curl -fsSL -o "$2" "$from/$1" || rm -f "$2"
	elif has wget; then
		wget -q -O "$2" "$from/$1" || rm -f "$2"
	else
		stop "it takes curl or wget to download it"
	fi
	[ -s "$2" ] || stop "$from/$1 cannot be downloaded"
}

# Download the file $1 and its signature. The signature names the version, the file, and its SHA-256.
fetch() {
	has openssl || stop "it takes openssl to check the signature"
	echo "Downloading Gennium $version"
	get "$1" "$tmp/$1"
	get "$1.sig" "$tmp/sig"
	printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$(echo "$key" | fold -w 64)" >"$tmp/key"
	openssl base64 -d -A -in "$tmp/sig" -out "$tmp/der" 2>/dev/null || stop "the signature of $1 is damaged"
	sum=$(openssl dgst -sha256 -r "$tmp/$1" | cut -c1-64)
	printf 'Gennium %s %s %s' "$version" "$1" "$sum" >"$tmp/text"
	openssl dgst -sha256 -verify "$tmp/key" -signature "$tmp/der" "$tmp/text" >/dev/null 2>&1 || stop "the signature of $1 is not genuine"
	echo "The signature is genuine"
}

mac() {
	sw_vers -productVersion | awk -F. '{ exit !($1 > 15 || $1 == 15 && $2 >= 4) }' || stop "it needs macOS 15.4 or later"
	to=${GENNIUM_TO:-/Applications}
	[ -w "$to" ] || to=$HOME/Applications
	mkdir -p "$to"
	app=$to/Gennium.app
	if [ -e "$app" ]; then
		[ "$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist" 2>/dev/null)" = app.gennium.mac ] || stop "$app is something else"
	fi
	! pgrep -f "$app/Contents/MacOS/Gennium" >/dev/null || stop "it is open. Quit Gennium, then run this again"
	fetch Gennium.dmg
	mkdir "$tmp/dmg"
	hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$tmp/dmg" "$tmp/Gennium.dmg" || stop "the disk image cannot be opened"
	# Next to the old one first, so that the old one stays when something goes wrong.
	new=$to/.Gennium-$version.app
	rm -rf "$new"
	ditto "$tmp/dmg/Gennium.app" "$new" && codesign --verify --strict "$new" || stop "it cannot be copied to $to"
	[ ! -e "$app" ] || mv "$app" "$tmp/old.app" || stop "$app cannot be replaced. macOS may ask to allow it: System Settings, Privacy & Security, App Management"
	mv "$new" "$app" || { mv "$tmp/old.app" "$app"; stop "it cannot be moved to $to"; }
	echo "Gennium $version is in $to. To open it: open '$app'"
}

linux() {
	arch=$(uname -m)
	case $arch in
	x86_64) deb=Gennium.deb ;;
	aarch64) deb=Gennium-arm64.deb ;;
	*) stop "there is no version for $arch" ;;
	esac
	if has apt-get; then
		fetch "$deb"
		chmod 755 "$tmp" # apt reads the package as a user of its own
		root apt-get update -qq || true
		root apt-get install -y "$tmp/$deb" || stop "apt could not install the package. It needs Ubuntu 24.04, Debian 13, or later"
		echo "Gennium $version is installed. To remove it: sudo apt remove gennium"
		return
	fi
	if ! ldconfig -p | grep -q libwebkitgtk-6.0.so && has dnf; then
		root dnf install -y gtk4 webkitgtk6.0 glib-networking || stop "dnf could not install WebKitGTK"
	fi
	ldconfig -p | grep -q libwebkitgtk-6.0.so || stop "it needs GTK 4.14 and WebKitGTK 6.0 in version 2.50 or later. Install them first"
	fetch "gennium-$version-$arch.tar.gz"
	root tar -C /usr/local --strip-components=1 --no-same-owner -xzf "$tmp/gennium-$version-$arch.tar.gz"
	echo "Gennium $version is in /usr/local. To open it: gennium"
}

# In a function, so that nothing runs before the whole script has arrived.
main() {
	tmp=$(mktemp -d)
	new=
	trap '[ ! -d "$tmp/dmg/Gennium.app" ] || hdiutil detach -quiet -force "$tmp/dmg"; rm -rf "$tmp" ${new:+"$new"}' EXIT
	trap 'exit 1' HUP INT TERM
	case $(uname -s) in
	Darwin) mac ;;
	Linux) linux ;;
	*) stop "this script is for macOS and Linux. For Windows see https://github.com/mubaroqadb/Gennium#download" ;;
	esac
}

main
