#!/bin/bash
# Proves that Slate opens no port in a release build that's launched normally, as TestFlight's is.
#
#   scripts/no-port.sh <simulator> [--no-build]
#
# It builds the release app, runs it on the simulator (its name or UDID, already started) and looks
# for a port that it listens on. Then it launches the same build with a Slate token, which must open
# one: that shows the check would have seen it. A release build is for a phone's processor, which an
# Apple silicon Mac shares, so a copy that's only marked as a simulator's runs there, without a
# picture (no-picture.m).
#
# The copy replaces the app on that simulator. Install a debug build again afterwards.
set -euo pipefail
cd "$(dirname "$0")/.."

simulator=${1:?"Name a simulator that's started: scripts/no-port.sh <simulator> [--no-build]"}
id=com.mrgnhnt.taskboard.ios
port=7528
flutter=${FLUTTER:-flutter}

[ "${2:-}" = --no-build ] || "$flutter" build ios --release --no-codesign

app=build/no-port/Runner.app
rm -rf build/no-port
mkdir -p build/no-port
ditto build/ios/iphoneos/Runner.app "$app"
# The alert extension isn't what's launched here.
rm -rf "$app/PlugIns"
if ! [ -f "$app/Frameworks/App.framework/App" ] || [ -e "$app/Frameworks/App.framework/flutter_assets/kernel_blob.bin" ]; then
  echo "This isn't a release build." >&2
  exit 1
fi

for code in "$app/Runner" "$app"/Frameworks/*.framework "$app"/Frameworks/*.dylib; do
  [ -e "$code" ] || continue
  file=$code
  [ -d "$code" ] && file=$code/$(basename "$code" .framework)
  vtool -set-build-version iossim 26.0 26.0 -replace -output "$file" "$file" 2>/dev/null
  codesign --force --sign - "$code" 2>/dev/null
done
codesign --force --sign - "$app" 2>/dev/null
xcrun simctl install "$simulator" "$app"

blind=$PWD/build/no-port/no-picture.dylib
xcrun --sdk iphonesimulator clang -arch arm64 -mios-simulator-version-min=26.0 -dynamiclib -fobjc-arc \
  -framework Foundation -framework QuartzCore -framework Metal -o "$blind" scripts/no-picture.m
export SIMCTL_CHILD_DYLD_INSERT_LIBRARIES=$blind

# Launches the app and prints the ports it listens on after its first screen is up.
ports() {
  local pid
  pid=$(xcrun simctl launch --terminate-running-process "$simulator" "$id" | awk '{ print $2 }')
  sleep 8
  kill -0 "$pid" 2>/dev/null || { echo "The app stopped by itself." >&2; return 1; }
  # lsof fails when there's nothing to list.
  { lsof -nP -a -p "$pid" -iTCP -sTCP:LISTEN -Fn || true; } | sed -n 's/^n//p'
}

normal=$(ports)
token=$(uuidgen | tr -d -)
driven=$(SIMCTL_CHILD_SLATE_TOKEN=$token SIMCTL_CHILD_SLATE_PORT=$port ports)
xcrun simctl terminate "$simulator" "$id"

echo "Launched normally: ${normal:-no port}"
echo "Launched with a Slate token: ${driven:-no port}"
[ -z "$normal" ] || { echo "The release build opens a port." >&2; exit 1; }
[ "$driven" = "127.0.0.1:$port" ] || { echo "Nothing was seen with a token either, so this proves nothing." >&2; exit 1; }
