#!/bin/bash
# Linux: open the app on virtual displays, drawn by the software Vulkan driver, and save screenshots of
# the main pages and Settings. Nothing shows on a real screen. It runs the sample board: no daemon.
#
#   scripts/linux-shots.sh <folder for the pictures> [path to taskboard-app]
#   ONLY='wayland-*' scripts/linux-shots.sh …   # just the pictures with those names
#
# - X11: Xvfb with openbox.
# - Wayland, title bars by the compositor: sway.
# - Wayland, title bars by the app: weston, which like GNOME doesn't draw them.
#
# Fails when a window doesn't open or the app stops. What it looks like is for someone to check.
#
# Ubuntu: xvfb openbox xdotool imagemagick sway grim weston dbus-daemon mesa-vulkan-drivers
#         libxkbcommon-x11-0 fonts-dejavu-core
set -euo pipefail

if [ -z "${TASKBOARD_SHOTS_BUS:-}" ]; then
  # A session bus of its own: the desktop's portals stay out of it.
  export TASKBOARD_SHOTS_BUS=1
  exec dbus-run-session -- "$0" "$@"
fi

mkdir -p "${1:?usage: scripts/linux-shots.sh <folder> [taskboard-app]}"
out=$(cd "$1" && pwd)
app=$(realpath "${2:-${CARGO_TARGET_DIR:-target}/debug/taskboard-app}")
work=$(mktemp -d)
pids=()
# shellcheck disable=SC2317
cleanup() {
  for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done
  wait 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT

# Only this script's settings reach the app, and nothing it does reaches a real board.
for v in $(compgen -e | grep '^TASKBOARD_' | grep -v '^TASKBOARD_SHOTS_BUS$' || true); do unset "$v"; done
unset DISPLAY WAYLAND_DISPLAY
export TASKBOARD_BACKEND=fake TASKBOARD_DATA="$work/data" TASKBOARD_THEME=light
export TASKBOARD_W=1300 TASKBOARD_H=820
export XDG_RUNTIME_DIR="$work/run" LIBGL_ALWAYS_SOFTWARE=1
mkdir "$work/data"
mkdir -m 700 "$XDG_RUNTIME_DIR"
for icd in /usr/share/vulkan/icd.d/lvp_icd*.json; do export VK_DRIVER_FILES=$icd; done

fail() {
  for log in "$work"/*.log; do echo "--- ${log##*/}"; grep -v 'keysym\|xkbcomp' "$log" | tail -40; done >&2
  echo "linux-shots: $1" >&2
  exit 1
}

# until_ok <what> <command…>: wait up to 30 s for the command to work.
until_ok() {
  local what=$1
  shift
  for _ in $(seq 150); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 0.2
  done
  fail "gave up waiting for $what"
}

start() { # start <name> <command…>
  local name=$1
  shift
  "$@" >"$work/$name.log" 2>&1 &
  last=$!
  pids+=("$last")
}

stop() { # TERM: a script's background jobs ignore INT
  kill "$1" 2>/dev/null || true
  wait "$1" 2>/dev/null || true
}

# app_shot <name> <what takes the picture> [VAR=value…]: run the app that way and take one.
app_shot() {
  local name=$1 shoot=$2 app_pid
  shift 2
  # shellcheck disable=SC2053
  if [[ $name != ${ONLY:-*} ]]; then return 0; fi
  start "app-$name" env "$@" "$app"
  app_pid=$last
  until_ok "the app's window ($name)" window_up
  sleep "${SETTLE:-4}"
  kill -0 "$app_pid" 2>/dev/null || fail "the app stopped ($name)"
  "$shoot" "$out/$name.png" || fail "no picture ($name)"
  stop "$app_pid"
  echo "$out/$name.png"
}

# --- X11
export DISPLAY=:97
start xvfb Xvfb "$DISPLAY" -screen 0 1400x900x24 -nolisten tcp
until_ok "Xvfb" xdotool getdisplaygeometry
start openbox openbox --sm-disable
sleep 1
window_up() { xdotool search --onlyvisible --class com.mrgnhnt.taskboard; }
x11_shot() { import -window root "$1"; }
# Settings' own window, on the section that far down its list
settings_at() {
  local w
  w=$(xdotool search --onlyvisible --name '^Settings$' | tail -1)
  xdotool mousemove --window "$w" 65 "$1" click 1
  sleep 1
  import -window "$w" "$2"
}
settings_phones() { settings_at 57 "$1"; }
settings_hours() { settings_at 150 "$1"; }
settings_system() { settings_at 305 "$1"; }

app_shot x11-needs-you x11_shot
app_shot x11-needs-you-dark x11_shot TASKBOARD_THEME=dark
app_shot x11-projects x11_shot TASKBOARD_PAGE=projects
app_shot x11-goals x11_shot TASKBOARD_PAGE=goals
app_shot x11-goal x11_shot TASKBOARD_PAGE=G2
app_shot x11-task x11_shot TASKBOARD_OPEN=T2
app_shot x11-backlog x11_shot TASKBOARD_PAGE=backlog
app_shot x11-ideas x11_shot TASKBOARD_PAGE=ideas
app_shot x11-days x11_shot TASKBOARD_PAGE=days
app_shot x11-releases x11_shot TASKBOARD_PAGE=releases TASKBOARD_FAKE_RELEASES=1
app_shot x11-settings x11_shot TASKBOARD_PAGE=settings
app_shot x11-settings-phones settings_phones TASKBOARD_PAGE=settings
app_shot x11-settings-hours settings_hours TASKBOARD_PAGE=settings
app_shot x11-settings-system settings_system TASKBOARD_PAGE=settings
unset DISPLAY

# --- Wayland under sway
printf 'output HEADLESS-1 resolution 1400x900\nxwayland disable\nfor_window [app_id=".*"] floating enable\n' >"$work/sway.conf"
start sway env WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$work/sway.conf"
socket() { find "$XDG_RUNTIME_DIR" -maxdepth 1 -name "${1:-wayland-*}" ! -name '*.lock' | head -1 | grep .; }
until_ok "sway" socket
WAYLAND_DISPLAY=$(basename "$(socket)")
export WAYLAND_DISPLAY
SWAYSOCK=$(socket 'sway-ipc.*')
export SWAYSOCK
window_up() { swaymsg -t get_tree | grep -q '"app_id": "com.mrgnhnt.taskboard'; }

app_shot wayland-needs-you grim
app_shot wayland-goals-dark grim TASKBOARD_PAGE=goals TASKBOARD_THEME=dark
app_shot wayland-settings grim TASKBOARD_PAGE=settings
swaymsg exit >/dev/null 2>&1 || true
unset WAYLAND_DISPLAY SWAYSOCK

# --- Wayland where the app draws the title row. weston runs as a window on the X display: with no
# display at all it has no mouse or keyboard, which GPUI won't start without.
export DISPLAY=:97
start weston weston --backend=x11 --renderer=pixman --width=1400 --height=860 --socket=taskboard-weston --idle-time=0 --no-config
until_ok "weston" socket taskboard-weston
export WAYLAND_DISPLAY=taskboard-weston
window_up() { sleep 3; } # weston doesn't say which windows are open

app_shot wayland-title-row x11_shot
app_shot wayland-title-row-settings x11_shot TASKBOARD_PAGE=settings TASKBOARD_THEME=dark
