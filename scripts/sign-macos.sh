#!/bin/sh
# Signs the Mac's program with the Developer ID of its owner and has Apple
# notarize it. It needs Linux and no Mac (release.yml, the job `sign`), so that
# the certificate is never where the crates' build scripts run.
#
#   scripts/sign-macos.sh <program>               in place, then to Apple
#   scripts/sign-macos.sh --sign-only <program>   a trial with any certificate
#
# From the environment, the last three not for a trial:
#   APPLE_CERTIFICATE           a .p12 in base64: one certificate and its key.
#                               From OpenSSL 3 only with `-legacy`: rcodesign
#                               calls the password of any other wrong.
#   APPLE_CERTIFICATE_PASSWORD  its password
#   APPLE_API_KEY               the id of an App Store Connect key,
#   APPLE_API_ISSUER            its issuer,
#   APPLE_API_KEY_CONTENT       and the text of its .p8
set -eu
version=0.29.0
sha256=dbe85cedd8ee4217b64e9a0e4c2aef92ab8bcaaa41f20bde99781ff02e600002

needed="APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD"
if [ "${1:-}" = --sign-only ]; then
  notarize=no
  shift
else
  notarize=yes
  needed="$needed APPLE_API_KEY APPLE_API_ISSUER APPLE_API_KEY_CONTENT"
fi
program=${1:?usage: sign-macos.sh [--sign-only] <program>}
missing=
for name in $needed; do
  [ -n "$(printenv "$name")" ] || missing="$missing $name"
done
if [ -n "$missing" ]; then
  echo "sign-macos.sh: not set:$missing" >&2
  exit 2
fi

umask 077
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM

archive=apple-codesign-$version-x86_64-unknown-linux-musl
curl -fsSL --retry 3 -o "$work/rcodesign.tar.gz" \
  "https://github.com/indygreg/apple-platform-rs/releases/download/apple-codesign/$version/$archive.tar.gz"
echo "$sha256  $work/rcodesign.tar.gz" | sha256sum -c --quiet -
tar -xzf "$work/rcodesign.tar.gz" -C "$work" --strip-components=1 "$archive/rcodesign"

printf %s "$APPLE_CERTIFICATE" | base64 -d > "$work/certificate.p12"
printf %s "$APPLE_CERTIFICATE_PASSWORD" > "$work/password"
# The identifier is given because the linker's own is another one in every
# build, and macOS would take each version for another program. The timestamp is
# rcodesign's default, from Apple.
set -- --binary-identifier com.giglabo.strata-http --code-signature-flags runtime
# Refuses a certificate that Apple would refuse, before anything is sent.
[ $notarize = no ] || set -- "$@" --for-notarization
"$work/rcodesign" sign "$@" \
  --p12-file "$work/certificate.p12" --p12-password-file "$work/password" "$program"
[ $notarize = yes ] || exit 0

# Apple takes no bare program, so a zip goes there and is not kept: a bare
# program cannot hold the ticket either, and a Mac asks Apple for it.
# rcodesign prints Apple's log whatever the answer, and fails unless it is yes.
printf '%s\n' "$APPLE_API_KEY_CONTENT" > "$work/key.p8"
"$work/rcodesign" encode-app-store-connect-api-key -o "$work/key.json" \
  "$APPLE_API_ISSUER" "$APPLE_API_KEY" "$work/key.p8"
zip -qj "$work/strata-http.zip" "$program"
"$work/rcodesign" notary-submit --api-key-file "$work/key.json" \
  --wait --max-wait-seconds 3000 "$work/strata-http.zip"
