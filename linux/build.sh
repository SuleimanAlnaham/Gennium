#!/bin/sh
# Builds Gennium for Linux: linux/build.sh [--test] [--deb] [--docker]
#   --test    run the tests first
#   --deb     also make a package for Debian, Ubuntu, and systems based on them
#   --docker  do all of it in a container, which needs nothing but Docker; on any system
# The results are written to dist/linux/.
set -eu
cd "$(dirname "$0")"
test= deb= docker=
for a; do
	case $a in
	--test) test=1 ;;
	--deb) deb=1 ;;
	--docker) docker=1 ;;
	*) sed -n '2,6s/^# //p' "$0" >&2; exit 2 ;;
	esac
done
if [ "$docker" ]; then
	docker build -t gennium-linux .
	exec docker run --rm -v "$(cd .. && pwd)":/src -v gennium-linux-target:/target -v gennium-linux-cargo:/opt/cargo/registry -e CARGO_TARGET_DIR=/target \
		gennium-linux linux/build.sh ${test:+--test} ${deb:+--deb}
fi

[ -z "$test" ] || cargo test --locked --workspace
# Panics name the file they come from; that should not tell where this copy of the source is.
home=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$(cd .. && pwd)=gennium --remap-path-prefix=$home=cargo" cargo build --locked --release
bin=${CARGO_TARGET_DIR:-target}/release/gennium
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=io.github.mubaroqadb.Gennium
out=../dist/linux
mkdir -p "$out"

# Everything where a system expects it, below $1.
lay() {
	install -Dm755 "$bin" "$1/bin/gennium"
	install -Dm644 $name.desktop "$1/share/applications/$name.desktop"
	install -Dm644 ../LICENSE "$1/share/doc/gennium/LICENSE"
	install -Dm644 ../NOTICE "$1/share/doc/gennium/NOTICE"
	install -Dm644 ../THIRD-PARTY.md "$1/share/doc/gennium/THIRD-PARTY.md"
	install -Dm644 ../assets/icon.png "$1/share/icons/hicolor/512x512/apps/$name.png"
	mkdir -p "$1/share/metainfo"
	sed "s/@VERSION@/$version/; s/@DATE@/$(date -u +%F)/" $name.metainfo.xml >"$1/share/metainfo/$name.metainfo.xml"
}

work=$(mktemp -d)
trap 'rm -r "$work"' EXIT
arch=$(uname -m)
lay "$work/gennium-$version"
tar -C "$work" --owner=0 --group=0 -czf "$out/gennium-$version-$arch.tar.gz" "gennium-$version"
if [ "$deb" ]; then
	lay "$work/deb/usr"
	mkdir -p "$work/deb/DEBIAN"
	cat >"$work/deb/DEBIAN/control" <<-CONTROL
		Package: gennium
		Version: $version
		Architecture: $(dpkg --print-architecture)
		Maintainer: mubaroqadb <mubaroq@digitalbdg.ac.id>
		Section: web
		Priority: optional
		Homepage: https://github.com/mubaroqadb/Gennium
		Installed-Size: $(du -sk "$work/deb/usr" | cut -f1)
		Depends: libgtk-4-1 (>= 4.14), libwebkitgtk-6.0-4 (>= 2.50), libsoup-3.0-0, libgnutls30t64 | libgnutls30, libsqlite3-0, glib-networking, iproute2
		Recommends: gstreamer1.0-libav, gstreamer1.0-plugins-bad, gstreamer1.0-gl, xdg-desktop-portal
		Provides: www-browser
		Description: light and safe web browser, written in Rust
		 Gennium opens fast, blocks ads from the first page on, and shows in the
		 toolbar what your browsing costs: the memory of your computer and the
		 carbon dioxide of the data you load. Web pages are rendered by WebKitGTK.
	CONTROL
	# The names that src/update.rs looks for.
	case $arch in aarch64) deb=Gennium-arm64.deb ;; *) deb=Gennium.deb ;; esac
	dpkg-deb --root-owner-group -b "$work/deb" "$out/$deb"
fi
ls -l "$out"
