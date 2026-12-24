#!/bin/sh
# scripts/release.sh from a draft without the Mac's program to a whole one, and what
# it refuses, with a stand-in for gh that keeps the release in a folder. No network, no Mac.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd -P)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export STAND="$work/github" GH_REPO=owner/repository
mkdir "$work/bin" "$STAND"
cat > "$work/bin/gh" <<'GH'
#!/bin/sh
set -eu
release=$STAND/release
command="$1 ${2%%/*}"
case $command in
  "release view")
    [ -d "$release" ] || { echo "release not found" >&2; exit 1; }
    ls "$release/assets" | jq -R '{name: .}' | jq -s --slurpfile about "$release/about" '$about[0] + {assets: .}' ;;
  "release create")
    [ ! -d "$release" ] || { echo "there is one already" >&2; exit 1; }
    mkdir -p "$release/assets"
    title='' notes='' draft=false
    shift 3
    while [ $# -gt 0 ]; do
      case $1 in
        --title) title=$2; shift ;;
        --notes) notes=$2; shift ;;
        --draft) draft=true ;;
        --verify-tag | --generate-notes) ;;
        *) cp "$1" "$release/assets/" ;;
      esac
      shift
    done
    jq -n --arg name "$title" --arg body "$notes" --argjson isDraft $draft '{$name, $body, $isDraft, url: "there"}' > "$release/about" ;;
  "release delete") rm -r "$release" ;;
  "release upload") cp "$4" "$release/assets/" ;;
  "release edit") jq --arg name "$5" '.name = $name' "$release/about" > "$release/new"; mv "$release/new" "$release/about" ;;
  "release download") if [ "$6" = --dir ]; then cp "$release/assets/$5" "$7/"; else cat "$release/assets/$5"; fi ;;
  "api repos") cat "$STAND/tagged" ;;
  "run list") case "$*" in *databaseId*) cat "$STAND/run" ;; *) echo "success there" ;; esac ;;
  "workflow run") echo "$*" > "$STAND/started" ;;
  *) echo "stand-in gh: $*" >&2; exit 1 ;;
esac
GH
chmod +x "$work/bin/gh"
PATH="$work/bin:$PATH"

release() { "$root/scripts/release.sh" "$@" > "$work/said" 2>&1; }
fail() {
  echo "release-selftest: $*" >&2
  cat "$work/said" >&2
  exit 1
}
passes() { release "$@" || fail "should pass: $*"; }
refuses() { # <what it says> <arguments>
  expected=$1
  shift
  if release "$@"; then fail "should refuse: $*"; fi
  says "$expected"
}
says() { grep -qF -- "$1" "$work/said" || fail "does not say: $1"; }
titled() { [ "$(jq -r .name "$STAND/release/about")" = "$1" ] || fail "the title is not: $1"; }
next() { # <what comes next>
  passes status 1.2.3
  says "$1"
}

commit=$(git -C "$root" rev-parse HEAD)
unsigned="unsigned-strata-http-macos-arm64"
built=$work/built
mkdir "$built" "$work/here"
printf '\317\372\355\376\014\000\000\001 a program' > "$built/$unsigned"
sum=$(sha256sum "$built/$unsigned" | cut -d' ' -f1)
printf 'version 1.2.3\ncommit %s\nsha256 %s\n' "$commit" "$sum" > "$built/about"
echo "$commit" > "$STAND/tagged"
echo 4711 > "$STAND/run"
cd "$work/here"

refuses "is not a version" status one
next "push the tag v1.2.3"
echo '{}' > release.json
echo archive > strata-http-linux-x64.tar.gz
passes draft v1.2.3 --not-checked release.json strata-http-linux-x64.tar.gz
titled "strata-http 1.2.3 (without macos-arm64)"
next "scripts/macos/build.sh"
says "go out without"
refuses "nothing was handed over" take 1.2.3 "$sum"

# What is handed over is what was built, of the tag's commit.
refuses "is not a folder that" hand-over "$work"
echo "$commit" | tr 0-9a-f 1-9a-f0 > "$STAND/tagged"
refuses "was built of another" hand-over "$built"
echo "$commit" > "$STAND/tagged"
cp -r "$built" "$work/changed"
echo more >> "$work/changed/$unsigned"
refuses "is not the one that was built" hand-over "$work/changed"
[ ! -e "$STAND/started" ] || fail "a refusal started the workflow"
passes hand-over "$built"
grep -qx "workflow run release.yml --ref v1.2.3 --field macos=$sum" "$STAND/started" || fail "the workflow is not started"
next "the workflow takes it from here"

# The workflow takes that program and no other.
refuses "does not have the sum" take 1.2.3 "$(echo other | sha256sum | cut -d' ' -f1)"
passes take v1.2.3 "$sum"
says "run=4711"
cmp "$unsigned" "$built/$unsigned"
: > "$STAND/run"
refuses "has no run of its own" take 1.2.3 "$sum"
echo "#!/bin/sh" > "$STAND/release/assets/$unsigned"
refuses "not a program for Apple silicon" take 1.2.3 "$(sha256sum "$STAND/release/assets/$unsigned" | cut -d' ' -f1)"

# A run without a Mac does not throw away what was handed over.
passes draft v1.2.3 --not-checked release.json strata-http-linux-x64.tar.gz
says "stays as it is"
[ -e "$STAND/release/assets/$unsigned" ] || fail "what was handed over is lost"

# The whole draft replaces the one without the Mac's, and nothing replaces it.
echo archive > strata-http-macos-arm64.tar.gz
passes draft v1.2.3 --not-checked --compiled-elsewhere release.json strata-http-linux-x64.tar.gz strata-http-macos-arm64.tar.gz
titled "strata-http 1.2.3 (no Mac has tried it)"
jq -r .body "$STAND/release/about" | grep -q "compiled outside GitHub's runners" || fail "the notes do not say where it is from"
[ ! -e "$STAND/release/assets/$unsigned" ] || fail "the unsigned program is still there"
next "scripts/release.sh check 1.2.3"
passes draft v1.2.3 release.json strata-http-macos-arm64.tar.gz
says "stays as it is"
refuses "has its program already" hand-over "$built"
[ "$(uname -s)" = Darwin ] || refuses "needs a Mac" check 1.2.3

# Checked, signed, published.
gh release edit v1.2.3 --title "strata-http 1.2.3"
next "sign release.json"
echo '{"signatures": []}' > "$STAND/release/assets/release.json"
next "publish it"
jq '.isDraft = false' "$STAND/release/about" > "$work/about" && mv "$work/about" "$STAND/release/about"
next "nothing"
refuses "does not change" hand-over "$built"
refuses "does not change" draft v1.2.3 release.json

# With a Mac of GitHub's it is whole at once.
rm -r "$STAND/release"
passes draft v1.2.3 release.json strata-http-macos-arm64.tar.gz
titled "strata-http 1.2.3"

# A program may be handed over before there is a draft.
rm -r "$STAND/release"
passes hand-over "$built"
titled "strata-http 1.2.3 (nothing yet)"
next "the workflow takes it from here"
echo "release-selftest: passed"
