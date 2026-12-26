#!/bin/bash
# Install one of Taskboard's Linux files the way a person would, use it, and remove it.
#
#   packaging/linux/install-check.sh <Taskboard-….deb or .AppImage> <version> [options]
#     --updates <folder>   also offer it updates made by packaging/linux/updates.sh (step 4)
#     --midna <file>       also install this Midna and run a task in it with the real Claude Code
#     --from <file>        start with this older build of the same kind, which must find <version>
#   SHOTS=<folder> packaging/linux/install-check.sh …   # keep pictures of the window
#
# With --from, first: installs the older build and offers it <version> with a byte changed, which the
# AppImage refuses. Then the app looks in our real releases (REHEARSAL=1: in a list made here). The
# AppImage updates itself to <version>; the .deb says it's out, and apt installs it over the old one.
#
# 1. Installs it: apt for the .deb, running it for the AppImage. Then the menu entry, tb, the board
#    answering, its service, and the window under X11, opened from the menu entry. With --midna:
#    presses Install hooks; a terminal in Midna can't start a task, not even by opening a link that
#    does or by running the app; the app's Start button can, and Midna opens a terminal with Claude
#    Code (talking to stub-claude-api.py, so no account), whose own hooks and tb tell the board what
#    it did.
# 2. Ends the person's session and starts it again: the board comes back by itself. Opens the window
#    under Wayland. With --midna: Midna is back too, and the app starts another task there.
# 3. Installs it over an older one that's running: the board restarts on the new files.
# 4. With --updates, offers it those. The .deb says one is out. The AppImage refuses one signed with
#    another key and one that was changed, and stays as it was; a good one, which only a rehearsal
#    has, it installs.
# 5. Removes it: everything step 1 added is gone, nothing of Taskboard runs, the board's data stays.
#
# It installs the real Taskboard for this user and then removes it, so it only runs on a throwaway
# machine: CI must be set, and no Taskboard installed. It needs sudo, and a systemd session for the
# user (loginctl enable-linger). With --midna it also writes this user's Claude Code settings.
# package-linux.yml runs it before a release can publish, and check-release-linux.yml on the
# published files.
#
# packaging/linux/check-deps.sh installs what it uses.
set -euo pipefail

usage="usage: install-check.sh <file> <version> [--updates <folder>] [--midna <file>] [--from <file>]"
FILE=$(realpath "${1:?$usage}")
VERSION=${2:?$usage}
shift 2
UPDATES="" MIDNA="" FROM=""
while [ $# -gt 0 ]; do
  case "$1" in
    --updates) UPDATES=$(realpath "$2") ;;
    --midna) MIDNA=$(realpath "$2") ;;
    --from) FROM=$(realpath "$2") ;;
    *) echo "$usage" >&2; exit 2 ;;
  esac
  shift 2
done
HERE=$(cd "$(dirname "$0")" && pwd)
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
midna="" claude_in=""

fail() {
  trap - ERR
  echo "::error::FAIL $1"
  for log in "$DATA/app.log" "$DATA/server.log" "$work"/*.log; do
    if [ -f "$log" ]; then echo "--- $log"; tail -60 "$log"; fi
  done
  systemctl --user --no-pager status "$UNIT" 2>&1 | head -20 || true
  pgrep -a 'taskboard|midna|claude' || true
  if [ -n "$claude_in" ]; then
    echo "--- Claude's terminal"
    "$midna" read "$claude_in" --screen || true
    board "sessions/$claude_in" || true
  fi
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
# The .deb's menu entry starts it as `taskboard`, which is then the process's name. One that has exited isn't
# running: midnad takes up to a minute to clear away what a terminal's `gio open` started.
app_runs() { pgrep -r D,R,S,T -x 'taskboard-app|taskboard'; }
runs() { pgrep -r D,R,S,T -x 'taskboard-app|taskboard|taskboardd'; }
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
X11=:97 wayland=""
draw=LIBGL_ALWAYS_SOFTWARE=1
for icd in /usr/share/vulkan/icd.d/lvp_icd*.json; do draw="$draw VK_DRIVER_FILES=$icd"; done
on_x11="DISPLAY=$X11 $draw"
shot() {
  if [ -n "${SHOTS:-}" ]; then
    mkdir -p "$SHOTS"
    if [ -n "$wayland" ]; then
      WAYLAND_DISPLAY=$wayland grim "$SHOTS/$KIND-$1.png" || true
    else
      DISPLAY=$X11 import -window root "$SHOTS/$KIND-$1.png" || true
    fi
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

put_in() { # put_in <file>: install it, or install it again
  if [ $KIND = deb ]; then
    # shellcheck disable=SC2024
    sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y -q --reinstall "$1" >"$work/apt.log" 2>&1
  else
    chmod +x "$1"
    launch appimage "$on_x11 $unpack" "$1"
  fi
}

# ------------------------------------------------------------------ pressing buttons
status_menu() { # open the menu of the status line at the foot of the sidebar
  DISPLAY=$X11 xdotool mousemove 95 869 click 1 mousemove 700 600
  sleep 2
}
# press <name> <x> <y> <width> <height>: click the lowest filled button in that part of the screen.
press() {
  local at
  at=$(DISPLAY=$X11 import -window root -crop "$4x$5+$2+$3" +repage -depth 8 rgb:- | BUTTON=$BUTTON python3 -I -c '
import os, sys
left, top, width = map(int, sys.argv[1:])
want, px = bytes.fromhex(os.environ["BUTTON"]), sys.stdin.buffer.read()
def blue(x, y):
    i = (y * width + x) * 3
    return all(abs(a - b) <= 3 for a, b in zip(px[i:i + 3], want))
rows = [[x for x in range(width) if blue(x, y)] for y in range(len(px) // (width * 3))]
wide = [y for y, xs in enumerate(rows) if len(xs) >= 40]
if wide: print(min(rows[wide[-1]]) + 20 + left, wide[-1] + top - 5)' "$2" "$3" "$4")
  [ -n "$at" ] || fail "no $1 button on the screen"
  # shellcheck disable=SC2086
  DISPLAY=$X11 xdotool mousemove $at click 1
}
press_in_status_menu() { # its last item's button is the lowest one there
  status_menu
  shot "$2"
  press "$1" 0 350 340 500
}

# ------------------------------------------------------------------ offering updates
said() { tail -c "+$((mark + 1))" "$DATA/app.log" | grep -F "$1"; }
open_marked() { # open_marked <name> [VAR=value]: open the app; `said` then reads only what it logs from here
  mark=$(stat -c %s "$DATA/app.log")
  from_menu "$1" "$on_x11 ${2:-}"
}
offer() { open_marked "offer-$1" "TASKBOARD_RELEASES_URL=http://127.0.0.1:$PORT/$1/releases.json"; }
serve() { # serve <folder>
  python3 -I -m http.server $PORT --bind 127.0.0.1 --directory "$1" >"$work/http.log" 2>&1 &
  pids+=($!)
}
refuses() { # refuses <folder> <version offered> <version it stays>
  local was
  was=$(daemon_pid)
  offer "$1"
  wait_for "it's refused" 180 said "update: Checking $2: "
  said "update: Checking $2: " | sed 's/^/      /'
  sleep 2
  shot "refused-$1"
  check "it's still $3" installed_version "$3"
  check "the board wasn't touched" same_daemon "$was"
  check "the app is still open" app_runs
  check "nothing is left beside the install" not leftovers
  quit_app
}
updates_itself() { # updates_itself <version>, which the open app has ready
  local app_was was
  app_was=$(app_runs) was=$(daemon_pid)
  sleep 2
  press_in_status_menu "Restart to update" ready
  wait_for "the old app is gone" 60 not kill -0 "$app_was"
  wait_for "it's $1 now" 60 installed_version "$1"
  wait_for "the board runs the new files" 60 new_daemon "$was"
  wait_for "the board answers" 60 answers
  wait_for "the new app's window is open" 60 x11_window
  sleep 3
  shot updated
  check "the app stays open" app_runs
  check "nothing is left beside the install" not leftovers
}

# ------------------------------------------------------------------ Midna and Claude Code
board() { curl -fsS -m 5 "http://127.0.0.1:8792/tasks/api/$1"; }
field() { # field <a.b>: that field of the JSON on stdin
  python3 -I -c '
import json, sys
d = json.load(sys.stdin)
for k in sys.argv[1].split("."): d = d.get(k) if isinstance(d, dict) else None
print("" if d is None else d)' "$1"
}
task_is() { [ "$(board "tasks/$1" | field status)" = "$2" ]; }
sees_midna() { [ "$(board state | field midna.up)" = True ]; }
sees_demo() { board projects | python3 -I -c 'import json,sys; sys.exit("demo" not in [p["name"] for p in json.load(sys.stdin)["projects"]])'; }
terminal_of() { board "tasks/$1" | field session_id | grep .; }
midna_answers() { "$midna" call daemon.info; }
midna_window() { DISPLAY=$X11 xdotool search --onlyvisible --class com.mrgnhnt.midna; }
# has <list> <kind> <text>: the JSON on stdin has an entry of that kind with that text in <list>
has() {
  python3 -I -c '
import json, sys
name, kind, text = sys.argv[1:]
sys.exit(not any(e.get("kind") == kind and text in str(e.get("text")) for e in json.load(sys.stdin)[name]))' "$@"
}
heard() { board "sessions/$claude_in" | has timeline "$@"; } # what Claude's hooks told the board
noted() { board "tasks/$1" | has log note "$2"; }
commits() { git -C "$HOME/demo" rev-list --count HEAD; }
hooks_in() { grep -qE "tb[^ ]* hook SessionStart" "$HOME/.claude/settings.json"; }
new_task() {
  "$TB" task new "$1" --detail 'Commit what the stub says, then say it.' --project demo --lane shared --est 5m | grep -oE '\bT[0-9]+\b' | sed -n 1p
}
open_link() { launch link "$1" "$(command -v gio)" open "$2"; }

open_midna() { launch midna "$1 $unpack" "$midna_app"; }
install_midna() {
  echo "==> Install ${MIDNA##*/}"
  # Its first-run setup covers the terminals, so count it as done.
  mkdir -p "$HOME/.local/share/com.mrgnhnt.midna"
  echo '{"onboarding":{"finished":true}}' >"$HOME/.local/share/com.mrgnhnt.midna/app-state.json"
  case "$MIDNA" in
    *.deb)
      check "apt installs it" sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y -q "$MIDNA"
      midna=/usr/bin/midna midna_app=/usr/bin/midna-app ;;
    *)
      midna_app=$HOME/Applications/Midna.AppImage midna=$HOME/.local/bin/midna
      install -D -m755 "$MIDNA" "$midna_app" ;;
  esac
  open_midna "$on_x11"
  wait_for "its window is open" 90 midna_window
  wait_for "its daemon answers" 60 midna_answers
}
# Claude Code the way Anthropic's docs install it, with what a person's first run answers: the theme,
# the key and the folder's trust. Not auto mode, which has Anthropic's servers check each command.
install_claude() {
  echo "==> Install Claude Code"
  curl -fsSL --retry 5 https://claude.ai/install.sh | bash >"$work/claude-install.log" 2>&1
  echo "  ok  $("$HOME/.local/bin/claude" --version)"
  mkdir -p "$HOME/demo" "$HOME/.claude"
  python3 -I - "$HOME" <<'EOF'
import json, sys
home, key = sys.argv[1], "sk-ant-stub-0000000000000000000000000000"
json.dump({
    "env": {"ANTHROPIC_BASE_URL": "http://127.0.0.1:8765", "ANTHROPIC_API_KEY": key,
            "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1", "DISABLE_AUTOUPDATER": "1"},
    "permissions": {"defaultMode": "default", "allow": ["Bash"]},
}, open(f"{home}/.claude/settings.json", "w"))
json.dump({
    "hasCompletedOnboarding": True, "theme": "dark",
    "customApiKeyResponses": {"approved": [key[-20:]], "rejected": []},
    "projects": {f"{home}/demo": {"hasTrustDialogAccepted": True}},
}, open(f"{home}/.claude.json", "w"))
EOF
  git -C "$HOME/demo" init -q -b main
  git -C "$HOME/demo" config user.name 'Release check'
  git -C "$HOME/demo" config user.email release-check@example.invalid
  git -C "$HOME/demo" commit -q --allow-empty -m Start
  # The board refuses an agent's commit on the default branch.
  git -C "$HOME/demo" switch -q -c stub-check
  python3 -I "$HERE/stub-claude-api.py" 8765 >"$work/stub.log" 2>&1 &
  pids+=($!)
}

# refused_in_midna <task>: a terminal in Midna tries to start it the ways a program could.
refused_in_midna() {
  local terminal
  cat >"$work/try.sh" <<EOF
as_the_app() {
  curl -s -m 20 -o /dev/null -w '%{http_code}' -X POST -H 'X-Task-Board: 1' -H 'X-Task-Board-From: app' \\
    -H 'Content-Type: application/json' -d '{"mode":"new"}' "\$@" http://127.0.0.1:8792/tasks/api/tasks/$1/start
}
echo "on the board's port: \$(as_the_app)"
echo "on the app's socket: \$(as_the_app --unix-socket '$DATA/app.sock')"
if '$TB' start $1; then echo "tb start: 200"; else echo "tb start: 403"; fi
echo "finished"
exec sleep 1000
EOF
  terminal=$("$midna" open --name refused --cwd "$HOME/demo" -- bash -c "bash '$work/try.sh' 2>&1 | tee '$work/tried.txt'")
  "$midna" focus "$terminal" >/dev/null
  wait_for "a terminal tried to start $1" 60 grep -x finished "$work/tried.txt"
  sed 's/^/      /' "$work/tried.txt"
  check "it was refused all three ways" test "$(grep -c ': 403$' "$work/tried.txt")" = 3
  check "$1 is still queued" task_is "$1" queued
  DISPLAY=$X11 xdotool search --onlyvisible --class com.mrgnhnt.midna windowactivate || true
  sleep 2
  shot terminal-refused

  # A link that starts it, handed to the open app. The terminal stays: closing it takes the link's launch
  # with it, before the link arrives.
  mark=$(stat -c %s "$DATA/app.log")
  # shellcheck disable=SC2086
  "$midna" open --name link-in-terminal --cwd "$HOME/demo" -- env $on_x11 bash -c "gio open 'taskboard://task/$1?do=start'; exec sleep 1000" >/dev/null
  wait_for "the open app won't act on a terminal's link" 60 said "a link was opened but not acted on"
  sleep 10
  shot link-from-terminal-refused
  check "$1 is still queued" task_is "$1" queued

  # The real, signed app, but a terminal opened it.
  quit_app
  mark=$(stat -c %s "$DATA/server.log")
  # shellcheck disable=SC2086
  "$midna" open --name app-in-terminal --cwd "$HOME/demo" -- env $on_x11 "$INSTALL/taskboard-app" "taskboard://task/$1?do=start" >/dev/null
  wait_for "a terminal opens the app itself" 60 x11_window
  wait_for "the board turns that app down" 60 turned_down
  sleep 3
  shot app-from-terminal-refused
  check "$1 is still queued" task_is "$1" queued
  quit_app
}
turned_down() { tail -c "+$((mark + 1))" "$DATA/server.log" | grep -F "can't do what only its owner may"; }

# claude_works <task> <x11|wayland>: the app has just started it.
claude_works() {
  local before
  before=$(commits)
  wait_for "Midna opens a terminal for $1" 90 terminal_of "$1"
  claude_in=$(terminal_of "$1")
  "$midna" focus "$claude_in" >/dev/null
  wait_for "Claude Code's hooks report the session" 90 heard start ""
  check "Claude Code runs in it" test "$("$midna" get "$claude_in" --json | field agent)" = claude
  wait_for "and the prompt" 60 heard prompt ""
  if [ "$2" = x11 ]; then DISPLAY=$X11 xdotool search --onlyvisible --class com.mrgnhnt.midna windowactivate || true; fi
  shot "$2-claude-working"
  wait_for "and its commit" 120 heard commit 40217
  wait_for "and its reply" 120 heard reply 40217
  wait_for "tb in it put a note on $1" 30 noted "$1" stub-says-40217
  check "the commit is there" test "$(commits)" = $((before + 1))
  shot "$2-claude-done"
}

finds_release() { # open the app until it could read our releases: GitHub limits how often one address asks
  local try since
  for try in 1 2 3 4 5 6; do
    since=$SECONDS
    open_marked "real-$try" "$1"
    until said "update: $VERSION is " || said "update: Checking for updates: "; do
      [ $((SECONDS - since)) -lt 600 ] || fail "it never found $VERSION"
      sleep 1
    done
    if said "update: $VERSION is "; then return; fi
    quit_app
    sleep 300
  done
  fail "it couldn't read our releases"
}

# ------------------------------------------------------------------ 1
if [ -n "$MIDNA" ]; then install_midna; install_claude; fi

if [ -n "$FROM" ]; then
  OLD=$(basename "$FROM" | sed -E 's/^Taskboard-(.+)-linux-.*/\1/')
  echo "==> Install the older ${FROM##*/}"
  put_in "$FROM"
  wait_for "it's installed in $INSTALL" 60 test -x "$INSTALL/taskboard-app"
  check "it says it's $OLD" installed_version "$OLD"
  wait_for "the menu entry is there" 30 test -f "$ENTRY"
  if [ $KIND = deb ]; then from_menu old "$on_x11"; fi
  wait_for "the board answers" 60 answers
  wait_for "its window is open" 60 x11_window
  sleep 3
  shot old
  quit_app
  for list in changed release; do
    mkdir -p "$work/releases/$list"
    cp "$FILE" "$work/releases/$list/"
    if [ $KIND = appimage ]; then cp "$FILE.json" "$work/releases/$list/"; fi
    python3 -I - "$VERSION" "http://127.0.0.1:$PORT/$list" "${FILE##*/}" >"$work/releases/$list/releases.json" <<'EOF'
import json, sys
version, url, name = sys.argv[1:]
print(json.dumps([{"tag_name": f"v{version}", "draft": False, "prerelease": "-" in version, "html_url": url,
                   "assets": [{"name": name, "browser_download_url": f"{url}/{name}"}]}]))
EOF
  done
  serve "$work/releases"
  if [ $KIND = appimage ]; then
    echo "==> The release with a byte changed"
    python3 -I - "$work/releases/changed/${FILE##*/}" <<'EOF'
import sys
with open(sys.argv[1], "r+b") as f:
    f.seek(-4096, 2)
    b = f.read(1)
    f.seek(-4096, 2)
    f.write(bytes([b[0] ^ 1]))
EOF
    refuses changed "$VERSION" "$OLD"
  fi
  echo "==> The release itself"
  finds_release "${REHEARSAL:+TASKBOARD_RELEASES_URL=http://127.0.0.1:$PORT/release/releases.json}"
  if [ $KIND = appimage ]; then
    wait_for "it has $VERSION ready" 10 said "update: $VERSION is ready"
    updates_itself "$VERSION"
  else
    wait_for "it says $VERSION is out" 10 said "update: $VERSION is out"
    sleep 2
    status_menu
    shot out
    check "and leaves the files to apt" installed_version "$OLD"
    quit_app
  fi
fi

echo "==> Install ${FILE##*/}"
if [ -z "$FROM" ] || [ $KIND = deb ]; then put_in "$FILE"; fi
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

if [ -n "$MIDNA" ]; then
  echo "==> Install the hooks"
  wait_for "the board sees Midna" 60 sees_midna
  "$midna" projects add "$HOME/demo" --name demo >/dev/null
  wait_for "the board lists the project from Midna" 60 sees_demo
  press_in_status_menu "Install hooks" hooks
  wait_for "they're in Claude Code's settings" 120 hooks_in
  sleep 3
  shot hooks-installed

  echo "==> A terminal can't start a task"
  task=$(new_task "Say what the stub says")
  refused_in_midna "$task"

  echo "==> The app can"
  from_menu board "$on_x11"
  wait_for "its window is open" 60 x11_window
  open_link "$on_x11" "taskboard://task/$task"
  sleep 5
  shot start
  press Start 700 0 700 900
  claude_works "$task" x11
  open_link "$on_x11" "taskboard://task/$task"
  sleep 5
  shot task-on-the-board
  open_link "$on_x11" "taskboard://task/$task?do=done"
  wait_for "the app marks it done" 60 task_is "$task" 'done'
  claude_in=""
fi

# ------------------------------------------------------------------ 2
echo "==> Sign in again"
quit_app
sudo systemctl stop "user@$(id -u).service"
wait_for "the board is off" 20 not answers
sudo systemctl start "user@$(id -u).service"
wait_for "the board comes back by itself" 60 answers
if [ -n "$MIDNA" ]; then wait_for "and sees Midna" 90 sees_midna; fi

echo "==> Open it under Wayland"
printf 'output HEADLESS-1 resolution 1400x900\nxwayland disable\n' >"$work/sway.conf"
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman sway -c "$work/sway.conf" >"$work/sway.log" 2>&1 &
pids+=($!)
wait_for "a Wayland screen" 20 wayland_socket
wayland=$(basename "$(wayland_socket | head -1)")
on_wayland="WAYLAND_DISPLAY=$wayland $draw"
from_menu wayland "$on_wayland"
wait_for "its window is open under Wayland" 60 wayland_window
sleep 3
shot wayland
check "the app stays open" app_runs
if [ -n "$MIDNA" ]; then
  open_midna "$on_wayland"
  task=$(new_task "Say it again under Wayland")
  sleep 5
  open_link "$on_wayland" "taskboard://task/$task?do=start"
  claude_works "$task" wayland
  open_link "$on_wayland" "taskboard://task/$task?do=done"
  wait_for "the app marks it done" 60 task_is "$task" 'done'
  claude_in=""
fi
wayland=""
quit_app

# ------------------------------------------------------------------ 3
echo "==> Install over an older one that is running"
from_menu again "$on_x11"
wait_for "its window is open" 60 x11_window
was=$(daemon_pid) app_was=$(app_runs)
if [ $KIND = appimage ]; then sed -i "s/\"$VERSION\"/\"0.0.1\"/" "$INSTALL/install.json"; fi
put_in "$FILE"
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
if [ -n "$UPDATES" ]; then serve "$UPDATES"; fi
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
    refuses $bad $NEXT "$VERSION"
  done
  if [ -d "$UPDATES/good" ]; then
    echo "==> An update we signed"
    offer good
    wait_for "it's downloaded and checked" 120 said "update: $NEXT is ready"
    updates_itself $NEXT
    quit_app
  fi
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
if [ -n "$MIDNA" ]; then
  check "its hooks are out of Claude Code's settings" not hooks_in
  check "Midna still runs" midna_answers
fi
echo "Taskboard $VERSION (${FILE##*.}) installs, opens, starts at sign-in, updates and uninstalls."
