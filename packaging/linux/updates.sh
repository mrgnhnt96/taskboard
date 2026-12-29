#!/bin/bash
# Make the updates packaging/linux/install-check.sh offers the installed app, one folder each with a
# release list beside it. All of them say they're 99.0.0:
#
#   wrong-key   signed with a key made here and thrown away
#   changed     signed with the build's key, then a byte of the file changed
#   good        signed with the build's key
#
#   packaging/linux/updates.sh <out> [--rehearsal <throwaway key> [build.sh options]]
#
# Without --rehearsal it makes only wrong-key. The other two need the build's key, and the real one
# must never sign a version that doesn't exist: every installed app would take it.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
OUT=${1:?usage: updates.sh <out> [--rehearsal <key>]}
KEY=""
if [ "${2:-}" = --rehearsal ]; then KEY=${3:?usage: updates.sh <out> [--rehearsal <key>]}; shift 3; fi
NEXT=99.0.0
ARCH=$(uname -m)
NAME=Taskboard-$NEXT-linux-$ARCH.AppImage
URL=http://127.0.0.1:8797
TOOL=$(packaging/release-tool/build.sh)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

list() { # list <folder>: the release list, as GitHub's API gives it
  local deb=Taskboard-$NEXT-linux-$ARCH.deb
  cat > "$OUT/$1/releases.json" <<EOF
[{"tag_name": "v$NEXT", "draft": false, "prerelease": false, "html_url": "$URL/$1",
  "assets": [{"name": "$NAME", "browser_download_url": "$URL/$1/$NAME"},
             {"name": "$deb", "browser_download_url": "$URL/$1/$deb"}]}]
EOF
}
sign() { "$TOOL" feed "$1" "$2" --version $NEXT --system linux --arch "$ARCH" > "$2.json"; }

mkdir -p "$OUT/wrong-key"
"$TOOL" keygen "$work/other.key" >/dev/null
echo "never downloaded" > "$OUT/wrong-key/$NAME"
sign "$work/other.key" "$OUT/wrong-key/$NAME"
list wrong-key
[ -n "$KEY" ] || exit 0

# The same programs, packed as the next version.
packaging/linux/build.sh --no-build --version $NEXT --key "$KEY" --out "$work/next" "$@"
mkdir -p "$OUT/good" "$OUT/changed"
mv "$work/next/$NAME" "$OUT/good/"
sign "$KEY" "$OUT/good/$NAME"
list good
cp "$OUT/good/$NAME" "$OUT/good/$NAME.json" "$OUT/changed/"
python3 - "$OUT/changed/$NAME" <<'EOF'
import sys
with open(sys.argv[1], "r+b") as f:
    f.seek(-4096, 2)
    b = f.read(1)
    f.seek(-4096, 2)
    f.write(bytes([b[0] ^ 1]))
EOF
list changed
