#!/bin/sh
# What a Mac says of the signed program: it starts, a Developer ID signed it for
# other people's Macs, and Apple has notarized it. It needs the network.
#
#   scripts/macos/verify.sh <program>
set -eu
program=${1:?usage: scripts/macos/verify.sh <program>}
said=$(mktemp)
trap 'rm -f "$said"' EXIT
"$program" --version
codesign --verify --strict --verbose=2 "$program"
codesign --display --verbose=4 "$program" 2>&1 | tee "$said"
grep -qF 'flags=0x10000(runtime)' "$said"
grep -q '^Authority=Developer ID Application: ' "$said"
grep -q '^Timestamp=' "$said"
# The ticket is not in the program, so Apple is asked for it, again for some
# minutes: it may not be found at once.
for _ in $(seq 20); do
  if codesign --verify --verbose=2 --check-notarization -R=notarized "$program"; then exit 0; fi
  sleep 15
done
exit 1
