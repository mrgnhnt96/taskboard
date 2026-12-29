#!/bin/bash
# Install one of Taskboard's Linux files the way a person would, use it, and remove it.
#
#   packaging/linux/install-check.sh <Taskboard-….deb or .AppImage> <version> [folder of updates]
#   SHOTS=<folder> packaging/linux/install-check.sh …   # keep pictures of the window
#
# 1. Installs it: apt for the .deb, running it for the AppImage. Then the menu entry, tb, the board
#    answering, its service, and the window under X11, opened from the menu entry.
# 2. Ends the person's session and starts it again: the board comes back by itself. Opens the window
#    under Wayland.
# 3. Installs it over an older one that's running: the board restarts on the new files.
# 4. Offers it updates (made by packaging/linux/updates.sh). The .deb says one is out. The AppImage
#    refuses one signed with another key and one that was changed, and stays as it was; a good one,
#    which only a rehearsal has, it installs.
# 5. Removes it: everything step 1 added is gone, nothing of Taskboard runs, the board's data stays.
#
# It installs the real Taskboard for this user and then removes it, so it only runs on a throwaway
# machine: CI must be set, and no Taskboard installed. It needs sudo, and a systemd session for the
# user (loginctl enable-linger). package-linux.yml runs it before a release can publish.
#
# packaging/linux/check-deps.sh installs what it uses.
set -euo pipefail

FILE=$(realpath "${1:?usage: install-check.sh <file> <version> [updates]}")
VERSION=${2:?usage: install-check.sh <file> <version> [updates]}
UPDATES=${3:+$(realpath "$3")}
ID=com.mrgnhnt.taskboard
UNIT=$ID.daemon.service
DATA=$HOME/.config/taskboard
UNIT_FILE=$HOME/.config/systemd/user/$UNIT
NEXT=99.0.0
PORT=8797 # updates.sh writes it into the release lists
BUTTON=3563E9 # a filled button in the light theme: accent_btn in crates/taskboard-app/src/theme.rs
case "$FILE" in
  *.deb) KIND=deb INSTALL=/usr/lib/taskboard ENTRY=/usr/share/applications/$ID.desktop TB=/usr/bin/tb ;;
  *.AppImage) KIND=appimage INSTALL=$HOME/.local/share/$ID ENTRY=$HOME/.local/share/applications/$ID.desktop TB=$HOME/.local/bin/tb ;;
  *) echo "install-check: neither a .deb nor an AppImage: $FILE" >&2; exit 2 ;;
esac

[ -n "${CI:-}" ] || { echo "This installs and removes the real Taskboard. It only runs on CI." >&2; exit 1; }
for p in "$INSTALL" "$DATA" "$UNIT_FILE" /usr/lib/taskboard; do
  [ ! -e "$p" ] || { echo "Taskboard is already on this machine: $p" >&2; exit 1; }
done
export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)}
export DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:-unix:path=$XDG_RUNTIME_DIR/bus}
unset DISPLAY WAYLAND_DISPLAY
work=$(mktemp -d)
pids=()

fail() {
  trap - ERR
  echo "::error::FAIL $1"
  for log in "$DATA/app.log" "$DATA/server.log" "$work"/*.log; do
    if [ -f "$log" ]; then echo "--- $log"; tail -60 "$log"; fi
  done
  systemctl --user --no-pager status "$UNIT" 2>&1 | head -20 || true
  pgrep -a taskboard || true
  ls -la "$INSTALL" 2>/dev/null || true
  shot failed
  exit 1
}
trap 'fail "line $LINENO"' ERR
# shellcheck disable=SC2329
cleanup() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  rm -rf "$work"
}
trap cleanup EXIT

check() { # check <what> <command…>
  local what=$1
  shift
  "$@" >"$work/check.out" 2>&1 || { cat "$work/check.out"; fail "$what"; }
  echo "  ok  $what"
}
wait_for() { # wait_for <what> <seconds> <command…>
  local what=$1 until=$((SECONDS + $2))
  shift 2
  while ! "$@" >/dev/null 2>&1; do
    [ "$SECONDS" -lt "$until" ] || fail "$what (gave up waiting)"
    sleep 0.3
  done
  echo "  ok  $what"
}
not() { ! "$@"; }

answers() { curl -fsS -m 5 http://127.0.0.1:8792/tasks/api/state; }
# The .deb's menu entry starts it as `taskboard`, which is then the process's name.
app_runs() { pgrep -x 'taskboard-app|taskboard'; }
runs() { pgrep -x 'taskboard-app|taskboard|taskboardd'; }
installed_version() { [ "$(python3 -I -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$INSTALL/install.json")" = "$1" ]; }
daemon_pid() { systemctl --user show -P MainPID "$UNIT"; }
new_daemon() { # new_daemon <the pid before>: the service runs the installed file, started since
  local p
  p=$(daemon_pid) && [ "$p" != 0 ] && [ "$p" != "$1" ] && [ "$(readlink "/proc/$p/exe")" = "$INSTALL/taskboardd" ]
}
same_daemon() { [ "$(daemon_pid)" = "$1" ]; }
opens_links() { gio mime x-scheme-handler/taskboard | grep -F "$ID.desktop"; }
missing_library() { ldd "$INSTALL"/{taskboard-app,taskboardd,tb} | grep 'not found'; }
leftovers() { compgen -G "$HOME/.local/share/.$ID.update-*"; }
service_on() { [ "$(systemctl --user is-enabled "$UNIT" 2>/dev/null)" = enabled ]; }
icons() { find /usr/share/icons "$HOME/.local/share/icons" -name "$ID*" 2>/dev/null | grep .; }
x11_window() { DISPLAY=$X11 xdotool search --onlyvisible --class $ID; }
wayland_window() {
  local ipc
  ipc=$(find "$XDG_RUNTIME_DIR" -maxdepth 1 -name 'sway-ipc.*' | head -1)
  SWAYSOCK=$ipc swaymsg -t get_tree | grep "\"app_id\": \"$ID"
}
wayland_socket() { find "$XDG_RUNTIME_DIR" -maxdepth 1 -name 'wayland-*' ! -name '*.lock' | grep .; }

# launch <name> <VAR=value …> <command…>: start it the way a desktop does, under the person's own
# systemd, and leave it running.
launch() {
  local name=$1 set=() v
  for v in $2; do set+=("--setenv=$v"); done
  shift 2
  systemd-run --user --quiet --collect --unit="check-$name-$RANDOM" -p KillMode=process \
    -p "StandardOutput=append:$work/$name.log" -p "StandardError=append:$work/$name.log" "${set[@]}" -- "$@"
}
from_menu() { launch "$1" "$2" "$(command -v gio)" launch "$ENTRY"; }
quit_app() {
  pkill -x 'taskboard-app|taskboard' || true
  wait_for "the app quits" 15 not app_runs
}

# ------------------------------------------------------------------ a screen
X11=:97
draw=LIBGL_ALWAYS_SOFTWARE=1
for icd in /usr/share/vulkan/icd.d/lvp_icd*.json; do draw="$draw VK_DRIVER_FILES=$icd"; done
on_x11="DISPLAY=$X11 $draw"
shot() {
  if [ -n "${SHOTS:-}" ]; then
    mkdir -p "$SHOTS"
    DISPLAY=$X11 import -window root "$SHOTS/$KIND-$1.png" || true
  fi
}
Xvfb $X11 -screen 0 1400x900x24 -nolisten tcp >"$work/xvfb.log" 2>&1 &
pids+=($!)
wait_for "a screen" 20 env DISPLAY=$X11 xdotool getdisplaygeometry
DISPLAY=$X11 openbox --sm-disable >"$work/openbox.log" 2>&1 &
pids+=($!)

# An AppImage mounts itself with FUSE. A container has none: there it unpacks itself.
unpack=
if [ ! -w /dev/fuse ] || ! command -v fusermount3 >/dev/null; then unpack=APPIMAGE_EXTRACT_AND_RUN=1; fi

put_in() { # install it, or install it again
  if [ $KIND = deb ]; then
    # shellcheck disable=SC2024
    sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y -q --reinstall "$FILE" >"$work/apt.log" 2>&1
  else
    launch appimage "$on_x11 $unpack" "$FILE"
  fi
}

# ------------------------------------------------------------------ 1
echo "==> Install ${FILE##*/}"
if [ $KIND = appimage ]; then chmod +x "$FILE"; fi
put_in
wait_for "it's installed in $INSTALL" 60 test -x "$INSTALL/taskboard-app"
check "it says it's $VERSION" installed_version "$VERSION"
wait_for "the menu entry is there" 30 test -f "$ENTRY"
check "the menu entry is a good one" desktop-file-validate "$ENTRY"
if [ $KIND = deb ]; then from_menu first "$on_x11"; fi
wait_for "the board answers" 60 answers
wait_for "its window is open under X11" 60 x11_window
sleep 3
shot installed
check "the app stays open" app_runs
wait_for "tb is there" 30 test -x "$TB"
check "tb runs" "$TB" --help
check "the board's service starts at sign-in" service_on
check "the service runs the installed board" new_daemon 0
check "taskboard:// links open it" opens_links
check "every library it links to is there" not missing_library

# ------------------------------------------------------------------ 2
echo "==> Sign in again"
quit_app
sudo systemctl stop "user@$(id -u).service"
wait_for "the board is off" 20 not answers
sudo systemctl start "user@$(id -u).service"
wait_for "the board comes back by itself" 60 answers

echo "==> Open it under Wayland"
printf 'output HEADLESS-1 resolution 1400x900\nxwayland disable\n' >"$work/sway.conf"
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
pids+=($!)
wait_for "a Wayland screen" 20 wayland_socket
from_menu wayland "WAYLAND_DISPLAY=$(basename "$(wayland_socket | head -1)") $draw"
wait_for "its window is open under Wayland" 60 wayland_window
sleep 3
check "the app stays open" app_runs
quit_app

# ------------------------------------------------------------------ 3
echo "==> Install over an older one that is running"
from_menu again "$on_x11"
wait_for "its window is open" 60 x11_window
was=$(daemon_pid) app_was=$(app_runs)
if [ $KIND = appimage ]; then sed -i "s/\"$VERSION\"/\"0.0.1\"/" "$INSTALL/install.json"; fi
put_in
wait_for "the board runs the new files" 60 new_daemon "$was"
check "the install is $VERSION again" installed_version "$VERSION"
wait_for "the board answers" 60 answers
if [ $KIND = appimage ]; then
  wait_for "the old app is gone" 60 not kill -0 "$app_was"
  wait_for "the new one's window is open" 60 x11_window
  check "nothing is left beside the install" not leftovers
fi
quit_app

# ------------------------------------------------------------------ 4
said() { tail -c "+$((mark + 1))" "$DATA/app.log" | grep -F "$1"; }
offer() { # offer <folder>: open the app with that folder's release list
  mark=$(stat -c %s "$DATA/app.log")
  from_menu "offer-$1" "$on_x11 TASKBOARD_RELEASES_URL=http://127.0.0.1:$PORT/$1/releases.json"
}
status_menu() { # open the menu of the status line at the foot of the sidebar
  DISPLAY=$X11 xdotool mousemove 95 869 click 1 mousemove 700 600
  sleep 2
}
# Press Restart to update in that menu. It's the last item there, so its button is the lowest thing
# with the button's colour.
restart_to_update() {
  local at
  status_menu
  shot ready
  at=$(DISPLAY=$X11 import -window root -crop 340x500+0+350 +repage -depth 8 rgb:- | BUTTON=$BUTTON python3 -I -c '
import os, sys
want, px = bytes.fromhex(os.environ["BUTTON"]), sys.stdin.buffer.read()
def blue(x, y):
    i = (y * 340 + x) * 3
    return all(abs(a - b) <= 3 for a, b in zip(px[i:i + 3], want))
rows = [[x for x in range(340) if blue(x, y)] for y in range(len(px) // 1020)]
wide = [y for y, xs in enumerate(rows) if len(xs) >= 40]
if wide: print(min(rows[wide[-1]]) + 20, wide[-1] + 350 - 5)')
  [ -n "$at" ] || fail "no Restart to update button in the menu"
  # shellcheck disable=SC2086
  DISPLAY=$X11 xdotool mousemove $at click 1
}
if [ -n "$UPDATES" ]; then
  python3 -I -m http.server $PORT --bind 127.0.0.1 --directory "$UPDATES" >"$work/http.log" 2>&1 &
  pids+=($!)
fi
if [ -n "$UPDATES" ] && [ $KIND = deb ]; then
  echo "==> A new version is out"
  offer wrong-key
  wait_for "it says $NEXT is out" 90 said "update: $NEXT is out"
  sleep 2
  status_menu
  shot out
  check "and leaves the files to apt" installed_version "$VERSION"
  quit_app
elif [ -n "$UPDATES" ]; then
  for bad in wrong-key changed; do
    [ -d "$UPDATES/$bad" ] || continue
    echo "==> An update to refuse: $bad"
    was=$(daemon_pid)
    offer $bad
    wait_for "it's refused" 120 said "update: Checking $NEXT: "
    said "update: Checking $NEXT: " | sed 's/^/      /'
    sleep 2
    shot "refused-$bad"
    check "it's still $VERSION" installed_version "$VERSION"
    check "the board wasn't touched" same_daemon "$was"
    check "the app is still open" app_runs
    check "nothing is left beside the install" not leftovers
    quit_app
  done
fi
if [ -n "$UPDATES" ] && [ $KIND = appimage ] && [ -d "$UPDATES/good" ]; then
  echo "==> An update we signed"
  was=$(daemon_pid)
  offer good
  wait_for "it's downloaded and checked" 120 said "update: $NEXT is ready"
  app_was=$(app_runs)
  sleep 2
  restart_to_update
  wait_for "the old app is gone" 60 not kill -0 "$app_was"
  wait_for "it's $NEXT now" 60 installed_version $NEXT
  wait_for "the board runs the new files" 60 new_daemon "$was"
  wait_for "the board answers" 60 answers
  wait_for "the new app's window is open" 60 x11_window
  sleep 3
  shot updated
  check "the app stays open" app_runs
  check "nothing is left beside the install" not leftovers
  quit_app
fi

# ------------------------------------------------------------------ 5
echo "==> Remove it"
from_menu last "$on_x11"
wait_for "its window is open" 60 x11_window
if [ $KIND = deb ]; then
  check "apt removes it" sudo env DEBIAN_FRONTEND=noninteractive apt-get remove -y -q taskboard
else
  check "--uninstall works" "$INSTALL/taskboard-app" --uninstall
fi
wait_for "nothing of Taskboard is running" 30 not runs
check "the board is off" not answers
check "its files are gone" test ! -e "$INSTALL"
check "its service is gone" test ! -e "$UNIT_FILE"
check "and doesn't start at sign-in" not service_on
check "the menu entry is gone" test ! -e "$ENTRY"
check "the icon is gone" not icons
check "tb is gone" test ! -e "$TB" -a ! -L "$TB"
check "the board's data stays" compgen -G "$DATA/*.db"
echo "Taskboard $VERSION (${FILE##*.}) installs, opens, starts at sign-in, updates and uninstalls."
