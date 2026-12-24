#!/bin/sh
# The Mac's program, built and tested on a Mac, and not signed: release.yml signs
# it on another machine. GitHub's Mac runs this (the job `macos`), and any other
# Mac with Apple silicon can when GitHub has none to give (scripts/release.sh).
#
#   scripts/macos/build.sh <new folder>
#
# What is built is the commit that is checked out, and no change beside it. The
# folder gets the program and `about`: its version, commit, sum and tools.
#
# It needs rustup and Xcode's command line tools, and no secret: the crates'
# build scripts run here. They get a home folder, a cargo and a toolchain of
# their own and nothing of the caller's environment but CARGO_BUILD_JOBS, and all
# of it is removed at the end. The names of this Mac's folders do not get into
# the program.
set -eu
program=strata-http
target=aarch64-apple-darwin
minos=15.0 # the oldest macOS that Strata's engine for Macs starts on

out=${1:?usage: scripts/macos/build.sh <new folder>}
[ "$(uname -sm)" = "Darwin arm64" ] || {
  echo "build.sh: this needs a Mac with Apple silicon" >&2
  exit 1
}
rustup=$(command -v rustup) || {
  echo "build.sh: rustup is needed (https://rustup.rs)" >&2
  exit 1
}
root=$(cd "$(dirname "$0")/../.." && pwd -P)
commit=$(git -C "$root" rev-parse HEAD)
mkdir "$out"
out=$(cd "$out" && pwd -P)

work=$(mktemp -d)
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
mkdir "$work/source" "$work/home" "$work/tmp"
git -C "$root" archive "$commit" | tar -xf - -C "$work/source"
cd "$work/source"

# Rust strips nothing: what its tool leaves may have its table of names at an odd
# place, and macOS 27 loads neither such a library of a macro, in the middle of
# the build, nor such a program. Apple's own tool does it below.
clean() {
  env -i HOME="$work/home" TMPDIR="$work/tmp" CARGO_HOME="$work/cargo" RUSTUP_HOME="$work/rustup" \
    PATH="$(dirname "$rustup"):/usr/bin:/bin:/usr/sbin:/sbin" LANG=en_US.UTF-8 \
    MACOSX_DEPLOYMENT_TARGET="$minos" CARGO_INCREMENTAL=0 CARGO_PROFILE_RELEASE_STRIP=none \
    ${CARGO_BUILD_JOBS:+"CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS"} \
    RUSTFLAGS="--remap-path-prefix=$work=/build" CFLAGS="-ffile-prefix-map=$work=/build" "$@"
}
clean rustup toolchain install --no-self-update
clean rustup target add "$target"
clean cargo test --locked --target "$target"
clean cargo build --release --locked --target "$target" --bin "$program"

built=target/$target/release/$program
strip "$built"
version=$(clean cargo metadata --locked --no-deps --format-version 1 | jq -r '.packages[0].version')
[ "$(clean "$built" --version)" = "$program $version" ]
[ "$(lipo -archs "$built")" = arm64 ]
otool -l "$built" | grep -q "^ *minos $minos\$"
otool -l "$built" | awk '$1 == "stroff" { exit $2 % 8 }' || {
  echo "build.sh: macOS 27 would not load it: its table of names is at an odd place" >&2
  exit 1
}
otool -L "$built" | tail -n +2 > "$work/libraries"
if grep -vE '^[[:space:]]+(/usr/lib|/System/Library)/' "$work/libraries"; then
  echo "build.sh: it needs these, which a Mac does not come with" >&2
  exit 1
fi
if LC_ALL=C grep -aoE '(/Users|/var/folders)/[[:graph:]]{0,60}' "$built" | sort -u | head | grep .; then
  echo "build.sh: these folders of this Mac are in the program" >&2
  exit 1
fi

cp "$built" "$out/unsigned-$program-macos-arm64"
{
  echo "version $version"
  echo "commit $commit"
  echo "sha256 $(shasum -a 256 "$built" | cut -d' ' -f1)"
  echo "macos $(sw_vers -productVersion)"
  echo "rustc $(clean rustc --version | cut -d' ' -f2)"
} | tee "$out/about"
