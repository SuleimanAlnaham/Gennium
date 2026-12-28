#!/bin/sh
# Builds Gennium.app, and with --dmg a disk image as well, in dist/ of the repository.
#   mac/build.sh [--test] [--universal] [--dmg] [--uji]
# --uji builds dist/uji/Gennium.app instead, which a script can operate; see src/uji.rs.
set -eu
cd "$(dirname "$0")"
root=$(cd .. && pwd)
dist="$root/dist"
export CARGO_TARGET_DIR="${GENNIUM_TARGET:-$root/target}"
export MACOSX_DEPLOYMENT_TARGET=15.4
test= universal= dmg= features=
for a in "$@"; do
	case $a in
	--test) test=1 ;;
	--universal) universal=1 ;;
	--dmg) dmg=1 ;;
	--uji) features="--features uji"; dist="$dist/uji" ;;
	*) echo "unknown option: $a" >&2; exit 2 ;;
	esac
done

[ -z "$test" ] || cargo test --locked --workspace

# Rust writes the path of every source file into the program. These flags leave the folders of
# this computer out of it.
sep=$(printf '\037')
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$HOME=~$sep--remap-path-prefix=$root=gennium"

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app="$dist/Gennium.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
if [ -n "$universal" ]; then
	# shellcheck disable=SC2086
	cargo build --locked --release $features --target aarch64-apple-darwin --target x86_64-apple-darwin
	lipo -create -output "$app/Contents/MacOS/Gennium" "$CARGO_TARGET_DIR"/aarch64-apple-darwin/release/Gennium "$CARGO_TARGET_DIR"/x86_64-apple-darwin/release/Gennium
else
	# shellcheck disable=SC2086
	cargo build --locked --release $features
	cp "$CARGO_TARGET_DIR/release/Gennium" "$app/Contents/MacOS/Gennium"
fi
if strings -a "$app/Contents/MacOS/Gennium" | grep -F "$HOME/"; then
	echo "the program names folders of this computer" >&2
	exit 1
fi
sed "s/@VERSION@/$version/g" Info.plist > "$app/Contents/Info.plist"
mkdir -p "$app/Contents/Resources/ekstensi"
cp ekstensi/*.crx "$app/Contents/Resources/ekstensi/"
cp ../LICENSE ../NOTICE ../THIRD-PARTY.md "$app/Contents/Resources/"

# The icon, in the sizes macOS asks for.
set="$CARGO_TARGET_DIR/Gennium.iconset"
rm -rf "$set" && mkdir -p "$set"
for s in 16 32 128 256 512; do
	sips -z $s $s icon.png --out "$set/icon_${s}x$s.png" > /dev/null
	d=$((s * 2))
	sips -z $d $d icon.png --out "$set/icon_${s}x$s@2x.png" > /dev/null
done
iconutil -c icns "$set" -o "$app/Contents/Resources/Gennium.icns"

# Signed for this Mac only, unless GENNIUM_SIGN names a Developer ID.
rights=Gennium.entitlements
if [ -n "$features" ]; then
	# Lets vmmap, heap, and footprint look inside.
	rights="$CARGO_TARGET_DIR/uji.entitlements"
	sed 's|<dict>|<dict><key>com.apple.security.get-task-allow</key><true/>|' Gennium.entitlements > "$rights"
fi
codesign --force --options runtime --entitlements "$rights" --sign "${GENNIUM_SIGN:--}" "$app"
codesign --verify --strict "$app"

if [ -n "$dmg" ]; then
	stage="$CARGO_TARGET_DIR/dmg"
	rm -rf "$stage" && mkdir -p "$stage"
	cp -R "$app" "$stage/"
	ln -s /Applications "$stage/Applications"
	hdiutil create -quiet -ov -volname Gennium -srcfolder "$stage" -format UDZO "$dist/Gennium-$version.dmg"
	rm -rf "$stage"
	# The installer in one line, for this version; the one for Linux as well.
	sed "s/@VERSION@/$version/" ../setup/install.sh > "$dist/install.sh"
fi
du -sh "$app" | cut -f1
