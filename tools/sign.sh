#!/bin/bash
# Signs a file of a release, so that Gennium offers it as an update: tools/sign.sh VERSION FILE
# Writes FILE.sig. The key is only in the Keychain of the one who publishes; `KEY` in src/update.rs is its public half.
set -euo pipefail
version=${1:?version} file=${2:?file}
key() { security find-generic-password -s gennium-update-key -w | base64 -d | openssl ec -inform DER 2> /dev/null; }
text="Gennium $version $(basename "$file") $(shasum -a 256 "$file" | cut -c1-64)"
printf %s "$text" | openssl dgst -sha256 -sign <(key) | base64 | tr -d '\n' > "$file.sig"
known=$(sed -n 's/^const KEY: &str = "\(.*\)";$/\1/p' "$(dirname "$0")/../src/update.rs")
printf %s "$text" | openssl dgst -sha256 -verify <(base64 -d <<< "$known" | openssl ec -pubin -inform DER -pubout 2> /dev/null) -signature <(base64 -d < "$file.sig")
echo "$text"
