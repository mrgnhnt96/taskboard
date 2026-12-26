#!/bin/bash
# Sign the update feed for a release's Linux file (docs/RELEASING.md, "The Linux update feed").
#   packaging/sign-linux-feed.sh <secret.key> <version> <file>
# Writes <file>.json beside the file. TASKBOARD_UPDATE_PUBKEY is the public key the app was built
# with. Fails, writing nothing, when either key is missing or they aren't a pair: every installed
# app would refuse the feed.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
[ $# = 3 ] || { sed -n '3p' "$0" >&2; exit 2; }
KEY="$1" VERSION="$2" FILE="$3"
fail() { echo "::error::$1" >&2; exit 1; }
grep -q '[^[:space:]]' "$KEY" 2>/dev/null || fail "The update key is missing: set the TASKBOARD_UPDATE_KEY secret"
[ -n "${TASKBOARD_UPDATE_PUBKEY:-}" ] || fail "The public update key is missing: set the TASKBOARD_UPDATE_PUBKEY variable"
[ -s "$FILE" ] || fail "$FILE is missing"
TOOL="$("$ROOT/packaging/release-tool/build.sh")"
[ "$("$TOOL" pubkey "$KEY")" = "$TASKBOARD_UPDATE_PUBKEY" ] || fail "TASKBOARD_UPDATE_KEY doesn't match TASKBOARD_UPDATE_PUBKEY"
trap 'rm -f "$FILE.json.part"' EXIT
"$TOOL" feed "$KEY" "$FILE" --version "$VERSION" --system linux --arch x86_64 > "$FILE.json.part"
"$TOOL" verify "$FILE.json.part" "$TASKBOARD_UPDATE_PUBKEY" "$FILE"
mv "$FILE.json.part" "$FILE.json"
