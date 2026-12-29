#!/bin/bash
# Signs a file of a release, so that Gennium offers it as an update: tools/sign.sh VERSION FILE
# Writes FILE.sig. The key is only in the Keychain of the one who publishes; `KEY` in src/update.rs is its public half.
# Only a file that the workflow Build made and attested on GitHub is signed, never one from a computer of our own.
set -euo pipefail
version=${1:?version} file=${2:?file}
repo=$(sed -n 's|^repository = "https://github.com/\(.*\)"$|\1|p' "$(dirname "$0")/../Cargo.toml")
made=$(gh attestation verify "$file" --repo "$repo" --signer-workflow "$repo/.github/workflows/build.yml" --deny-self-hosted-runners \
	--format json --jq '.[0].verificationResult.signature.certificate | "\(.sourceRepositoryRef) \(.sourceRepositoryDigest)"') && [ -n "$made" ] || {
	echo "not signed: no proof from GitHub that $repo built $file" >&2
	exit 1
}
echo "built by GitHub from $made"
key() { security find-generic-password -s gennium-update-key -w | base64 -d | openssl ec -inform DER 2> /dev/null; }
text="Gennium $version $(basename "$file") $(shasum -a 256 "$file" | cut -c1-64)"
printf %s "$text" | openssl dgst -sha256 -sign <(key) | base64 | tr -d '\n' > "$file.sig"
# The installer in one line carries the public half as well; a test in src/update_test.rs keeps both the same.
known=$(sed -n 's/^key=//p' "$(dirname "$0")/../setup/install.sh")
[ -n "$known" ] && printf %s "$text" | openssl dgst -sha256 -verify <(base64 -d <<< "$known" | openssl ec -pubin -inform DER -pubout 2> /dev/null) -signature <(base64 -d < "$file.sig") || {
	rm -f "$file.sig"
	echo "not signed: the signature does not fit the public key in setup/install.sh" >&2
	exit 1
}
echo "$text"
