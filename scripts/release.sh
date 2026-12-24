#!/bin/sh
# A release that GitHub had no Mac for. Its draft has the other systems. The Mac's
# program can be built on another Mac (scripts/macos/build.sh): a person hands it
# over, and release.yml signs it and makes the draft anew, with all of them. Nobody
# sees a draft but people who may write to the repository.
#
#   scripts/release.sh status <version>     where a release stands, and what is next
#   scripts/release.sh hand-over <folder>   gives what build.sh left to the draft, and
#                                           starts the workflow with the program's sum
#   scripts/release.sh check <version>      on a Mac: tries the draft's program there
#
# These are the workflow's:
#
#   scripts/release.sh take <version> <sha256>   gets here what was handed over, if it
#                                                has that sum; says which run built the rest
#   scripts/release.sh draft <version> [--not-checked] [--compiled-elsewhere] <file>...
#                                                the draft, instead of one without the Mac's
#
# It needs gh, signed in, and jq. GH_REPO names another repository, for a trial.
set -eu
name=strata-http
mac=$name-macos-arm64.tar.gz
unsigned=unsigned-$name-macos-arm64
not_checked="(no Mac has tried it)"
imported=https://github.com/GigLaboCom/mnemovi-strata-http/compiled-elsewhere/v1
export GH_REPO="${GH_REPO:-GigLaboCom/mnemovi-strata-http}"
root=$(cd "$(dirname "$0")/.." && pwd -P)

die() {
  echo "release.sh: $*" >&2
  exit 1
}
usage() {
  sed -n '2,/^set -eu/{/^#/s/^# \{0,1\}//p;}' "$0" >&2
  exit 2
}

# Sets `version` and `tag`, and `state`: none, without (the Mac's program), handed
# (it is there, not signed yet), whole or published.
look() {
  version=${1#v} tag=v${1#v}
  echo "$version" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$' || die "'$1' is not a version"
  if ! gh release view "$tag" --json isDraft,name,url,assets > "$work/release" 2> "$work/why"; then
    grep -q 'release not found' "$work/why" || die "$(cat "$work/why")"
    echo null > "$work/release"
  fi
  state=$(jq -r --arg unsigned "$unsigned" --arg mac "$mac" '
    def has($file): any(.assets[]; .name == $file);
    if . == null then "none" elif .isDraft | not then "published"
    elif has($mac) then "whole" elif has($unsigned) then "handed" else "without" end' "$work/release")
}
closed() { die "$tag is published and does not change: release the next version"; }

status() {
  look "$1"
  url=$(jq -r '.url // empty' "$work/release")
  run=$(gh run list --workflow release.yml --branch "$tag" --limit 1 --json status,conclusion,url \
    --jq '.[0] // empty | "\(if .status == "completed" then .conclusion else .status end) \(.url)"')
  echo "$name $version"
  echo "  release   $state${url:+ $url}"
  echo "  last run  ${run:-none}"
  case $state in
    none) next="push the tag $tag, or wait for its run to end" ;;
    without) next="on a Mac with Apple silicon, at $tag: scripts/macos/build.sh <new folder>
            then: scripts/release.sh hand-over <that folder>
            or, when GitHub has a Mac: run the job macos of the tag's run again
            or go out without the Mac's: sign release.json and publish. A published release does
            not change: people with a Mac then find nothing until the next version" ;;
    handed) next="the workflow takes it from here. If no run is on: hand it over again" ;;
    published) next="nothing" ;;
    whole)
      # Not by --output: a gh from a snap has a /tmp of its own.
      gh release download "$tag" --pattern release.json --output - > "$work/signed"
      if jq -e --arg no "$not_checked" '.name | contains($no)' "$work/release" > /dev/null; then
        next="on a Mac with Apple silicon: scripts/release.sh check $version"
      elif jq -e 'has("signatures")' "$work/signed" > /dev/null; then
        next="publish it"
      else
        next="sign release.json, on the machine that keeps the key"
      fi
      ;;
  esac
  echo "  next      $next"
}

hand_over() {
  about=$1/about
  if ! [ -f "$about" ] || ! [ -f "$1/$unsigned" ]; then die "$1 is not a folder that scripts/macos/build.sh left"; fi
  look "$(sed -n 's/^version //p' "$about")"
  sha256=$(sed -n 's/^sha256 //p' "$about")
  [ "$(sum "$1/$unsigned")" = "$sha256" ] || die "the program is not the one that was built"
  tagged=$(gh api "repos/$GH_REPO/commits/$tag" --jq .sha) || die "GitHub has no tag $tag"
  [ "$tagged" = "$(sed -n 's/^commit //p' "$about")" ] || die "$tag is the commit $tagged, and this was built of another"
  case $state in
    published) closed ;;
    whole) die "the draft $tag has its program already. To begin again, delete the draft first" ;;
    none) gh release create "$tag" --draft --verify-tag --title "$name $version (nothing yet)" --notes "" ;;
  esac
  gh release upload "$tag" "$1/$unsigned" --clobber
  gh workflow run release.yml --ref "$tag" --field "macos=$sha256"
  echo "Handed over. What is next: scripts/release.sh status $version"
}

check() {
  [ "$(uname -sm)" = "Darwin arm64" ] || die "this needs a Mac with Apple silicon"
  look "$1"
  [ "$state" = whole ] || die "$tag is not a whole draft: scripts/release.sh status $version"
  gh release download "$tag" --pattern "$mac" --pattern SHA256SUMS --dir "$work"
  (cd "$work" && shasum -a 256 --check --ignore-missing SHA256SUMS && tar -xzf "$mac")
  "$root/scripts/macos/verify.sh" "$work/$name-macos-arm64/$name"
  gh release edit "$tag" --title "$name $version"
}

take() {
  look "$1"
  [ "$state" = handed ] || die "nothing was handed over to the draft of $tag"
  gh release download "$tag" --pattern "$unsigned" --dir .
  [ "$(sum "$unsigned")" = "$2" ] || die "what was handed over does not have the sum the workflow was started with"
  [ "$(od -An -tx1 -N8 "$unsigned" | tr -d ' \n')" = cffaedfe0c000001 ] || die "it is not a program for Apple silicon"
  run=$(gh run list --workflow release.yml --event push --branch "$tag" --commit "$(git -C "$root" rev-parse HEAD)" \
    --limit 1 --json databaseId --jq '.[0].databaseId // empty')
  [ -n "$run" ] || die "the tag $tag has no run of its own, which has the other systems' programs"
  echo "run=$run"
}

draft() {
  look "$1"
  shift
  title="$name $version" notes=
  while :; do
    case ${1:-} in
      --not-checked) title="$title $not_checked" ;;
      --compiled-elsewhere) notes="The Mac's program was compiled outside GitHub's runners, then signed and packed by this repository's workflow: \`gh attestation verify $mac --repo $GH_REPO --predicate-type $imported\`" ;;
      *) break ;;
    esac
    shift
  done
  [ $# -gt 0 ] || usage
  brings=no
  for file in "$@"; do [ "${file##*/}" != "$mac" ] || brings=yes; done
  [ $brings = yes ] || title="$name $version (without macos-arm64)"
  case $state in
    published) closed ;;
    none) ;;
    *)
      # Only the Mac's program makes a draft better. What was handed over is not lost to a run without it.
      if [ "$state" = whole ] || [ $brings = no ]; then
        echo "The draft $tag stays as it is. To replace it, delete it and run this again."
        return
      fi
      gh release delete "$tag" --yes # the tag stays
      ;;
  esac
  gh release create "$tag" "$@" --draft --verify-tag --title "$title" --notes "$notes" --generate-notes
}

sum() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

[ $# -ge 2 ] || usage
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
command=$1
shift
case $command in
  status | check) "$command" "$1" ;;
  hand-over) hand_over "${1%/}" ;;
  take) [ $# -eq 2 ] || usage; take "$@" ;;
  draft) draft "$@" ;;
  *) usage ;;
esac
