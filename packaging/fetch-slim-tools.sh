#!/bin/bash
# Fetch the latest official releases of simslim and avdslim, verify them and lay them out for the app.
# build-app.sh runs it at every build (skip with --no-slim-tools); any failure exits non-zero, so a
# release never ships without them.
#
#   packaging/fetch-slim-tools.sh BIN_DIR LICENSES_DIR
#
# BIN_DIR gets the unmodified binaries and versions.json (what the daemon reads to say which
# versions it bundles); LICENSES_DIR gets both MIT licence texts and NOTICES.txt with a link back to
# each repo. build-app.sh signs the binaries afterwards.
#
# Checks:
#   simslim  (github.com/MobAI-App/simslim): the tarball's SHA-256 matches the digest GitHub
#            recorded for the release asset; the binary is arm64 and reports the release's version.
#   avdslim  (github.com/kdbhalala/avdslim): the same, plus the release's checksums.txt and
#            `gh attestation verify --repo kdbhalala/avdslim` (its build provenance).
#   Both licences must still be MIT; a change of licence stops the build for a person to look at.
#
# Needs gh, signed in (GH_TOKEN in CI).
set -euo pipefail
BIN="${1:?usage: fetch-slim-tools.sh BIN_DIR LICENSES_DIR}"
LIC="${2:?usage: fetch-slim-tools.sh BIN_DIR LICENSES_DIR}"
RETRY="$(cd "$(dirname "$0")" && pwd)/retry.sh"

die() { echo "fetch-slim-tools.sh: $*" >&2; exit 1; }
command -v gh >/dev/null || die "gh isn't installed; it fetches and verifies simslim and avdslim"

WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
mkdir -p "$BIN" "$LIC"

sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }

# The newest published release (GitHub's "latest": not a draft, not a prerelease).
latest_tag() {
  local tag
  tag="$("$RETRY" gh release view --repo "$1" --json tagName --jq .tagName)" || die "can't read $1's latest release"
  [[ "$tag" =~ ^v?[0-9]+\.[0-9]+\.[0-9]+[0-9A-Za-z.+-]*$ ]] || die "$1's latest release has an unexpected tag: '$tag'"
  printf '%s' "$tag"
}

# The one asset of a release whose name matches a regex, as "name<TAB>digest".
asset() {
  local repo="$1" tag="$2" re="$3" found
  found="$("$RETRY" gh release view "$tag" --repo "$repo" --json assets \
    --jq ".assets[] | select(.name | test(\"$re\")) | \"\(.name)\t\(.digest // \"\")\"")" \
    || die "can't list $repo $tag's assets"
  [ -n "$found" ] || die "$repo $tag has no asset matching $re"
  [ "$(printf '%s\n' "$found" | wc -l | tr -d ' ')" = 1 ] || die "$repo $tag has more than one asset matching $re: $found"
  printf '%s' "$found"
}

download() {  # repo tag name dir
  mkdir -p "$4"
  "$RETRY" gh release download "$2" --repo "$1" --pattern "$3" --dir "$4" --clobber >/dev/null || die "can't download $3 from $1 $2"
  [ -s "$4/$3" ] || die "$3 from $1 $2 is empty"
}

check_digest() {  # file github-digest
  local want="${2#sha256:}" got
  [[ "$2" == sha256:* && ${#want} = 64 ]] || die "GitHub has no SHA-256 digest for $(basename "$1"); can't verify it"
  got="$(sha256 "$1")"
  [ "$got" = "$want" ] || die "$(basename "$1"): SHA-256 $got doesn't match GitHub's $want"
}

# Pull the one regular file called NAME out of a tarball's tree.
extract_one() {  # tarball name into-dir
  local dir="$WORK/x-$2" hits
  mkdir -p "$dir"
  tar -xzf "$1" -C "$dir" || die "can't unpack $(basename "$1")"
  hits="$(find "$dir" -type f -name "$2")"
  [ -n "$hits" ] && [ "$(printf '%s\n' "$hits" | wc -l | tr -d ' ')" = 1 ] || die "$(basename "$1") doesn't hold exactly one $2"
  printf '%s' "$hits"
}

check_binary() {  # path tag
  local archs out
  archs="$(lipo -archs "$1" 2>/dev/null)" || die "$(basename "$1") isn't a Mach-O binary"
  [[ " $archs " == *" arm64 "* ]] || die "$(basename "$1") has no arm64 slice (has: $archs)"
  out="$("$1" --version 2>&1)" || die "$(basename "$1") --version failed: $out"
  [[ "$out" == *"${2#v}"* ]] || die "$(basename "$1") --version says '$out', not ${2#v}"
}

check_mit() {  # licence-file what
  grep -q "MIT License" "$1" || die "$2's licence isn't MIT any more; check it before bundling it"
}

# ---------------------------------------------------------------- simslim
SIM_REPO=MobAI-App/simslim
SIM_TAG="$(latest_tag "$SIM_REPO")"
FOUND="$(asset "$SIM_REPO" "$SIM_TAG" '^simslim-v?[0-9][0-9A-Za-z._+-]*-macos-arm64\\.tar\\.gz$')"
IFS=$'\t' read -r SIM_ASSET SIM_DIGEST <<<"$FOUND"
echo "==> simslim $SIM_TAG ($SIM_ASSET)"
download "$SIM_REPO" "$SIM_TAG" "$SIM_ASSET" "$WORK/simslim"
check_digest "$WORK/simslim/$SIM_ASSET" "$SIM_DIGEST"
SIM_BIN="$(extract_one "$WORK/simslim/$SIM_ASSET" simslim)"
check_binary "$SIM_BIN" "$SIM_TAG"
# The tarball holds only the binary; the licence comes from the repo at the release's tag.
"$RETRY" gh api "repos/$SIM_REPO/contents/LICENSE?ref=$SIM_TAG" -H "Accept: application/vnd.github.raw" \
  > "$WORK/simslim-LICENSE.txt" || die "can't fetch simslim's LICENSE at $SIM_TAG"
check_mit "$WORK/simslim-LICENSE.txt" simslim

# ---------------------------------------------------------------- avdslim
AVD_REPO=kdbhalala/avdslim
AVD_TAG="$(latest_tag "$AVD_REPO")"
FOUND="$(asset "$AVD_REPO" "$AVD_TAG" '^avdslim_v?[0-9][0-9A-Za-z._+-]*_darwin_arm64\\.tar\\.gz$')"
IFS=$'\t' read -r AVD_ASSET AVD_DIGEST <<<"$FOUND"
echo "==> avdslim $AVD_TAG ($AVD_ASSET)"
download "$AVD_REPO" "$AVD_TAG" "$AVD_ASSET" "$WORK/avdslim"
download "$AVD_REPO" "$AVD_TAG" checksums.txt "$WORK/avdslim"
check_digest "$WORK/avdslim/$AVD_ASSET" "$AVD_DIGEST"
AVD_SUM="$(awk -v f="$AVD_ASSET" '$2 == f || $2 == "*" f { print $1 }' "$WORK/avdslim/checksums.txt")"
[ -n "$AVD_SUM" ] || die "avdslim's checksums.txt has no line for $AVD_ASSET"
[ "$AVD_SUM" = "$(sha256 "$WORK/avdslim/$AVD_ASSET")" ] || die "$AVD_ASSET doesn't match avdslim's checksums.txt"
"$RETRY" gh attestation verify "$WORK/avdslim/$AVD_ASSET" --repo "$AVD_REPO" >/dev/null \
  || die "$AVD_ASSET failed gh attestation verify --repo $AVD_REPO"
AVD_BIN="$(extract_one "$WORK/avdslim/$AVD_ASSET" avdslim)"
check_binary "$AVD_BIN" "$AVD_TAG"
cp "$(extract_one "$WORK/avdslim/$AVD_ASSET" LICENSE)" "$WORK/avdslim-LICENSE.txt"
check_mit "$WORK/avdslim-LICENSE.txt" avdslim

# ---------------------------------------------------------------- lay out
install -m 755 "$SIM_BIN" "$BIN/simslim"
install -m 755 "$AVD_BIN" "$BIN/avdslim"
cat > "$BIN/versions.json" <<JSON
{
  "simslim": {
    "version": "$SIM_TAG",
    "repo": "https://github.com/$SIM_REPO",
    "asset": "$SIM_ASSET",
    "sha256": "$(sha256 "$WORK/simslim/$SIM_ASSET")"
  },
  "avdslim": {
    "version": "$AVD_TAG",
    "repo": "https://github.com/$AVD_REPO",
    "asset": "$AVD_ASSET",
    "sha256": "$AVD_SUM"
  }
}
JSON
python3 -c 'import json,sys; json.load(open(sys.argv[1]))' "$BIN/versions.json"

install -m 644 "$WORK/simslim-LICENSE.txt" "$LIC/simslim-LICENSE.txt"
install -m 644 "$WORK/avdslim-LICENSE.txt" "$LIC/avdslim-LICENSE.txt"
cat > "$LIC/NOTICES.txt" <<TXT
Taskboard bundles these tools in Contents/Resources/bin. Each is the unmodified official release
binary, signed again with Taskboard's Developer ID so macOS runs it from the app.

simslim $SIM_TAG
  https://github.com/$SIM_REPO
  MIT License, see simslim-LICENSE.txt

avdslim $AVD_TAG
  https://github.com/$AVD_REPO
  MIT License, see avdslim-LICENSE.txt
TXT
chmod 755 "$BIN" "$LIC"
chmod 644 "$BIN/versions.json" "$LIC/NOTICES.txt"
echo "==> bundled simslim $SIM_TAG and avdslim $AVD_TAG"
