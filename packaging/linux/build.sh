#!/bin/bash
# Build Taskboard's Linux files: the AppImage and the .deb (docs/RELEASING.md). Runs on Ubuntu 22.04
# with packaging/linux/deps.sh's packages, for the machine's own processor.
#
#   TASKBOARD_UPDATE_PUBKEY=<public key> packaging/linux/build.sh [options]
#     --version V         version of the files (default: workspace Cargo version)
#     --out DIR           output directory (default: dist/<version>)
#     --target-dir DIR    cargo target dir (default: target/package, kept apart from dev builds)
#     --build-only        compile, and stop there: the part that needs no secret
#     --no-build          package what --build-only compiled
#     --key FILE          the update key, which signs the app. Needed to package
#     --unsigned          package without it. The board takes no clicks from that app, but it still
#                         updates itself: check-release-linux.yml's older version, never published
#
# Both files hold one folder: taskboard-app (the window), taskboardd (the board), tb (the agent CLI),
# the Claude Code plugin, the icon, the fonts' licenses and install.json, which says it's a release
# and which kind (crates/taskboard-app/src/linux_install.rs has what each does with it).
#
# The public key is compiled into the app, which updates itself only to what the key signed, and
# into the daemon, which takes the owner's clicks only from an app the key signed. So signing the
# app is the last change to that file, before either is packed.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"

VERSION="" OUT="" TARGET_DIR="$ROOT/target/package" BUILD=1 PACK=1 KEY="" SIGN=1
while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="$2"; shift 2 ;;
    --out) OUT="$2"; shift 2 ;;
    --target-dir) TARGET_DIR="$2"; shift 2 ;;
    --build-only) PACK=0; shift ;;
    --no-build) BUILD=0; shift ;;
    --key) KEY="$2"; shift 2 ;;
    --unsigned) SIGN=0; shift ;;
    -h|--help) sed -n '2,22p' "$0"; exit 0 ;;
    *) echo "build.sh: unknown option $1" >&2; exit 2 ;;
  esac
done
fail() { echo "build.sh: $1" >&2; exit 1; }

ID=com.mrgnhnt.taskboard
if [ -z "$VERSION" ]; then
  VERSION="$(awk '/^\[workspace.package\]/{p=1} p && /^version *=/{gsub(/[" ]/,"",$0); sub(/version=/,""); print; exit}' Cargo.toml)"
fi
OUT="${OUT:-$ROOT/dist/$VERSION}"
case "$OUT" in /*) ;; *) OUT="$ROOT/$OUT" ;; esac
ARCH="$(uname -m)"
# The AppImage runtime, from https://github.com/AppImage/type2-runtime: what mounts and starts it.
RUNTIME_VERSION=20251108
case "$ARCH" in
  x86_64) DEB_ARCH=amd64 RUNTIME_SHA=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64) DEB_ARCH=arm64 RUNTIME_SHA=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
  *) fail "no Linux build for $ARCH" ;;
esac
[ -n "${TASKBOARD_UPDATE_PUBKEY:-}" ] || fail "TASKBOARD_UPDATE_PUBKEY isn't set: the board would take no clicks and the app no updates"

# ---------------------------------------------------------------- build
BIN="$TARGET_DIR/release"
if [ "$BUILD" = 1 ]; then
  echo "==> cargo build --release (Taskboard $VERSION, target $TARGET_DIR)"
  CARGO_TARGET_DIR="$TARGET_DIR" cargo build --locked --release \
    -p taskboard-app -p taskboardd -p taskboard-cli --bin taskboard-app --bin taskboardd --bin tb
fi
for b in taskboard-app taskboardd tb; do [ -f "$BIN/$b" ] || fail "missing $BIN/$b"; done
[ "$PACK" = 1 ] || exit 0
[ "$SIGN" = 0 ] || [ -s "$KEY" ] || fail "--key: no update key to sign the app with"

# ---------------------------------------------------------------- the folder
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/taskboard"
echo "==> assembling Taskboard $VERSION"
mkdir -p "$APP/licenses" "$OUT"
for b in taskboard-app taskboardd tb; do strip --strip-debug -o "$APP/$b" "$BIN/$b"; done
cp -R plugin "$APP/plugin"
cp packaging/assets/Taskboard.png "$APP/icon.png"
# The fonts are compiled into taskboard-app (include_bytes!); their OFL licenses travel with it.
cp crates/taskboard-app/assets/fonts/OFL-*.txt "$APP/licenses/"
chmod -R u=rwX,go=rX "$APP"
chmod 755 "$APP"/{taskboard-app,taskboardd,tb}

if [ "$SIGN" = 1 ]; then
  TOOL="$(packaging/release-tool/build.sh)"
  [ "$("$TOOL" pubkey "$KEY")" = "$TASKBOARD_UPDATE_PUBKEY" ] || fail "--key isn't TASKBOARD_UPDATE_PUBKEY's other half"
  "$TOOL" sign-app "$KEY" "$APP/taskboard-app"
  "$TOOL" verify-app "$TASKBOARD_UPDATE_PUBKEY" "$APP/taskboard-app"
fi
# A daemon built without the key would refuse every click.
grep -qF "$TASKBOARD_UPDATE_PUBKEY" "$APP/taskboardd" || fail "taskboardd was built without this public key"
grep -qF "$TASKBOARD_UPDATE_PUBKEY" "$APP/taskboard-app" || fail "taskboard-app was built without this public key"

manifest() { printf '{"id": "%s", "version": "%s", "kind": "%s"}\n' "$ID" "$VERSION" "$1"; }
desktop() { sed "s|@EXEC@|$1|" packaging/linux/$ID.desktop; }

# ---------------------------------------------------------------- the .deb
echo "==> .deb"
DEB="$WORK/deb"
mkdir -p "$DEB"/{DEBIAN,usr/bin,usr/lib,usr/share/applications,usr/share/icons/hicolor/512x512/apps,usr/share/doc/taskboard}
cp -R "$APP" "$DEB/usr/lib/taskboard"
manifest deb > "$DEB/usr/lib/taskboard/install.json"
ln -s ../lib/taskboard/tb "$DEB/usr/bin/tb"
ln -s ../lib/taskboard/taskboard-app "$DEB/usr/bin/taskboard"
desktop /usr/bin/taskboard > "$DEB/usr/share/applications/$ID.desktop"
cp packaging/assets/Taskboard.png "$DEB/usr/share/icons/hicolor/512x512/apps/$ID.png"
cp packaging/linux/{postinst,prerm} "$DEB/DEBIAN/"
chmod 755 "$DEB"/DEBIAN/{postinst,prerm}
# ~ sorts before the end of a version, so 1.2.0 replaces 1.2.0-beta.1. libvulkan.so.1 is opened by
# name once the app runs, so no tool would find that one.
cat > "$DEB/DEBIAN/control" <<EOF
Package: taskboard
Version: ${VERSION/-/\~}
Architecture: $DEB_ARCH
Maintainer: Taskboard <noreply@github.com>
Homepage: https://github.com/mrgnhnt96/taskboard
Section: devel
Priority: optional
Installed-Size: $(du -sk "$DEB/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libfontconfig1, libwayland-client0, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1
Recommends: mesa-vulkan-drivers, systemd, xdg-utils
Description: goals and tasks for your Claude terminals in Midna
 A board that tracks each Claude Code terminal and its task, with the tb command
 the terminals report through.
EOF
dpkg-deb --root-owner-group -Zxz --build "$DEB" "$OUT/Taskboard-$VERSION-linux-$ARCH.deb"

# ---------------------------------------------------------------- the AppImage
echo "==> AppImage"
DIR="$WORK/AppDir"
mkdir -p "$DIR/usr/lib"
cp -R "$APP" "$DIR/usr/lib/taskboard"
manifest appimage > "$DIR/usr/lib/taskboard/install.json"
# No package manager brings what the app needs: these are the ones a desktop may lack.
mkdir "$DIR/usr/lib/taskboard/lib"
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  cp -L "/usr/lib/$ARCH-linux-gnu/$lib" "$DIR/usr/lib/taskboard/lib/"
done
cp /usr/share/doc/libxkbcommon0/copyright "$DIR/usr/lib/taskboard/licenses/libxkbcommon.txt"
cp /usr/share/doc/libxcb-xkb1/copyright "$DIR/usr/lib/taskboard/licenses/libxcb.txt"
ln -s usr/lib/taskboard/taskboard-app "$DIR/AppRun"
desktop taskboard-app > "$DIR/$ID.desktop"
cp packaging/assets/Taskboard.png "$DIR/$ID.png"
ln -s "$ID.png" "$DIR/.DirIcon"

RUNTIME="$TARGET_DIR/appimage-runtime-$RUNTIME_VERSION-$ARCH"
if ! echo "$RUNTIME_SHA  $RUNTIME" | sha256sum -c --status 2>/dev/null; then
  curl -fsSL --retry 3 -o "$RUNTIME" "https://github.com/AppImage/type2-runtime/releases/download/$RUNTIME_VERSION/runtime-$ARCH"
  echo "$RUNTIME_SHA  $RUNTIME" | sha256sum -c --status || { rm -f "$RUNTIME"; fail "the AppImage runtime isn't the one pinned here"; }
fi
mksquashfs "$DIR" "$WORK/image" -root-owned -noappend -no-progress -quiet -comp zstd -b 1M
IMAGE="$OUT/Taskboard-$VERSION-linux-$ARCH.AppImage"
cat "$RUNTIME" "$WORK/image" > "$IMAGE"
chmod 755 "$IMAGE"
ls -lh "$OUT"/Taskboard-"$VERSION"-linux-*
