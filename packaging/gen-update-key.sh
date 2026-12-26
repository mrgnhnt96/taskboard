#!/bin/bash
# Make Taskboard's update key, once: the ed25519 pair that signs the Linux update feed.
#   packaging/gen-update-key.sh [dir]     (default ~/.config/taskboard-release)
# Writes <dir>/update-ed25519.key (secret, mode 600) and <dir>/update-ed25519.pub, and prints the
# public half only. A key that's already there is kept: installed apps trust no other.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DIR="${1:-$HOME/.config/taskboard-release}"
KEY="$DIR/update-ed25519.key"
(umask 077; mkdir -p "$DIR")
chmod 700 "$DIR"
TOOL="$("$ROOT/packaging/release-tool/build.sh")"
if [ -e "$KEY" ]; then
  echo "$KEY is already there, so it stays. Its public half:" >&2
  "$TOOL" pubkey "$KEY"
  exit 0
fi
"$TOOL" keygen "$KEY" > "$DIR/update-ed25519.pub"
echo "Wrote $KEY (secret) and update-ed25519.pub beside it:" >&2
cat "$DIR/update-ed25519.pub"
