#!/bin/sh
# Tries the installer in one line with the files a build has just made: setup/try.sh DIR
# It installs Gennium on this computer, so it is meant for one that is thrown away afterwards, such as those of GitHub.
# The key of the releases is not there; another key signs the files, and takes the place of the real one in the script.
set -eu
dir=$(cd "$1" && pwd)
web=$(mktemp -d)
openssl ecparam -name prime256v1 -genkey -noout -out "$web/key.pem"
pub=$(openssl ec -in "$web/key.pem" -pubout -outform DER 2>/dev/null | openssl base64 -A)

case $(uname -s) in
Darwin) script=install.sh file=Gennium.dmg ;;
Linux) script=install.sh file=Gennium.deb ;;
*) script=install.ps1 file=Gennium.msi ;;
esac
[ "$(uname -m)" != aarch64 ] || file=Gennium-arm64.deb
sed "s|MFkwEwYHKoZI[A-Za-z0-9+/=]*|$pub|" "$dir/$script" >"$web/$script"
version=$(sed -n "s/^ *\$*version *= *'*\([0-9.]*\)'*\r*\$/\1/p" "$web/$script" | head -1)

sign() {
	printf 'Gennium %s %s %s' "$version" "$file" "$(openssl dgst -sha256 -r "$web/$file" | cut -c1-64)" |
		openssl dgst -sha256 -sign "$web/key.pem" | openssl base64 -A >"$web/$file.sig"
}
cp "$dir/$file" "$web/"
sign

port=8974
python3 -m http.server $port --bind 127.0.0.1 --directory "$web" >/dev/null 2>&1 &
server=$!
trap 'kill $server; rm -r "$web"' EXIT
sleep 2
export GENNIUM_FROM=http://127.0.0.1:$port
go() {
	case $script in
	*.sh) curl -fsSL $GENNIUM_FROM/install.sh | sh ;;
	*) "$1" -NoProfile -Command "irm $GENNIUM_FROM/install.ps1 | iex" ;;
	esac
}
there() {
	case $(uname -s) in
	Darwin) [ ! -d /Applications/Gennium.app ] || plutil -extract CFBundleShortVersionString raw /Applications/Gennium.app/Contents/Info.plist ;;
	Linux) dpkg-query -W -f '${Version}' gennium ;;
	*) powershell -NoProfile -Command "(Get-ItemProperty HKCU:/Software/Microsoft/Windows/CurrentVersion/Uninstall/*, HKLM:/Software/Microsoft/Windows/CurrentVersion/Uninstall/* | Where-Object DisplayName -eq Gennium).DisplayVersion" | tr -d '\r' ;;
	esac 2>/dev/null || true
}

# A file that was changed after it was signed.
printf x >>"$web/$file"
if go powershell; then echo "a changed file was installed" >&2; exit 1; fi
[ -z "$(there)" ] || { echo "something was installed" >&2; exit 1; }
cp "$dir/$file" "$web/"
go powershell
[ "$(there)" = "$version" ] || { echo "Gennium $version is not there" >&2; exit 1; }
# Again, over the one that is there.
go pwsh
[ "$(there)" = "$version" ]
echo "installed: $(there)"
