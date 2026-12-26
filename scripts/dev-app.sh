#!/bin/bash
# Build "Taskboard Dev" from this checkout, install it to ~/Applications/Taskboard Dev.app and
# (re)start it. It runs side by side with the real Taskboard and never touches it: its own bundle
# id (com.mrgnhnt.taskboard.dev), its own daemon (label com.mrgnhnt.taskboard.dev.daemon) on its
# own port (18792), its own data folder, a purple icon with a yellow "DEV" band, and it leaves ~/.local/bin/tb
# alone. Its data folder isn't the default one, so its runner is off: it never opens, messages
# or closes Midna terminals and never changes Midna's keep-awake or status bar; it only reads them
# (set TASKBOARD_RUNNER=1 in its environment to change that).
#
#   scripts/dev-app.sh [--test] [--no-build] [--seed]
#     --test       run `cargo test --workspace` first and stop if it fails
#     --no-build   skip the build; just reinstall and restart from the last dev build
#     --seed       fill an empty dev data folder with sample data first
#   scripts/dev-app.sh --uninstall   quit it, unregister its daemon, delete the app
#                                    (its data stays; delete it by hand to start fresh)
#
# With --name it's a throwaway instance instead, and any number of them run at once: "Taskboard Dev
# <name>", with its own bundle id, daemon, config.toml, data folder, API port and phone port. Phones
# reach it on localhost only.
#
#   scripts/dev-app.sh --name <name> [--runner] [--port N] [--phone-port N] [--test] [--no-build] [--seed]
#     --name         lowercase letters, digits and dashes, at most 16
#     --runner       let it run work: it gets a Midna daemon of its own and an empty git project with
#                    no remote, both in a temporary folder, and works nowhere else. If its Midna
#                    doesn't start, nothing is installed. Claude Code asks once whether to trust that
#                    project: answer it yourself before the first task (it prints how)
#     --port, --phone-port   default: the next free pair from 18800 up, kept for its reinstalls
#   scripts/dev-app.sh --name <name> --uninstall   remove the app, its daemon, its Midna, its project
#                                                  and all its data
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

# Windows (Git Bash): %LOCALAPPDATA%\Programs\Taskboard Dev, the same way apart. No --name there.
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) exec packaging/windows/install.sh --dev "$@" ;; esac

fail() { echo "dev-app.sh: $1" >&2; exit "${2:-1}"; }

TEST=0 BUILD=1 UNINSTALL=0 SEED=0 INSTANCE="" RUNNER=0 PORT="" PHONE_PORT=""
while [ $# -gt 0 ]; do
  case "$1" in
    --test) TEST=1 ;;
    --no-build) BUILD=0 ;;
    --seed) SEED=1 ;;
    --uninstall) UNINSTALL=1 ;;
    --runner) RUNNER=1 ;;
    --name|--port|--phone-port)
      [ $# -ge 2 ] || fail "$1 needs a value" 2
      case "$1" in --name) INSTANCE="$2" ;; --port) PORT="$2" ;; --phone-port) PHONE_PORT="$2" ;; esac
      [ -n "$2" ] || fail "$1 needs a value" 2
      shift ;;
    -h|--help) sed -n '2,29p' "$0"; exit 0 ;;
    *) fail "unknown option $1" 2 ;;
  esac
  shift
done

ID="com.mrgnhnt.taskboard.dev" NAME="Taskboard Dev" SCHEME="taskboard-dev" OUT="$ROOT/dist/dev"
if [ -n "$INSTANCE" ]; then
  # The name goes into paths this script deletes.
  [[ "$INSTANCE" =~ ^[a-z0-9]([a-z0-9-]{0,14}[a-z0-9])?$ ]] && [ "$INSTANCE" != daemon ] \
    || fail "--name takes lowercase letters, digits and dashes, at most 16 (not \"daemon\")" 2
  ID="$ID.$INSTANCE" NAME="$NAME $INSTANCE" SCHEME="$SCHEME-$INSTANCE" OUT="$OUT-$INSTANCE"
elif [ "$RUNNER" = 1 ] || [ -n "$PORT$PHONE_PORT" ]; then
  fail "--runner, --port and --phone-port need --name" 2
else
  PORT=18792
fi
LABEL="$ID.daemon"
SUPPORT="$HOME/Library/Application Support"
DATA="$SUPPORT/$ID"
DEST="$HOME/Applications/$NAME.app"

# ---------------------------------------------------------------- a named instance
STATE="$DATA/dev-instance" RUN="" APP_ENV=()

# saved KEY [FILE]: what an instance's last install kept.
saved() { sed -n "s/^$1=//p" "${2:-$STATE}" 2>/dev/null | head -1 || true; }

# Its Midna runs from a copy in its run folder, so its path is only its own.
midna_pid() { [ -n "$RUN" ] && pgrep -f "^$RUN/bin/midnad" | head -1 || true; }

read_run() {
  RUN="$(saved RUN)"
  [ -z "$RUN" ] || [[ "$RUN" =~ ^/private/tmp/tb-$INSTANCE\.[A-Za-z0-9]{6}$ ]] || fail "$STATE names an odd run folder: $RUN"
}

# What its app and daemon run with, and `--uninstall` too: without it that would read the owner's
# config and withdraw its alerts from the owner's Midna.
set_app_env() {
  APP_ENV=("TASKBOARD_PAGE_URL=$SCHEME://" "TASKBOARD_CONFIG=$DATA/config.toml" "TASKBOARD_DATA=$DATA" "TASKBOARD_PORT=$PORT"
    "TASKBOARD_PHONE_PORT=$PHONE_PORT" "TASKBOARD_NO_TB_LINK=1" "TASKBOARD_SCRATCH=1" "TASKBOARD_ACCOUNTS=sandbox")
  if [ "$RUNNER" = 1 ]; then
    APP_ENV+=("TASKBOARD_RUNNER=1" "TASKBOARD_RUN_DIR=$RUN" "TASKBOARD_MIDNA=$RUN/bin/midna" "TASKBOARD_MIDNA_SOCKET=$RUN/midna/midnad.sock"
      "MIDNA_HOME=$RUN/midna" "MIDNA_SOCKET=$RUN/midna/midnad.sock")
  else
    APP_ENV+=("TASKBOARD_RUNNER=0")
  fi
}

# This script may run in a terminal of the owner's board, so nothing of its environment is passed on.
clean_env() {
  env -i HOME="$HOME" USER="$USER" LOGNAME="$USER" SHELL="${SHELL:-/bin/zsh}" LANG="${LANG:-en_US.UTF-8}" TMPDIR="$(getconf DARWIN_USER_TEMP_DIR)" \
    PATH="$HOME/.local/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" "$@"
}

pick_ports() {
  local taken="" f p was
  # Its Midna's terminals were told the port when it started.
  was="$(saved PORT)"
  [ -z "$was" ] || [ "${PORT:-$was}" = "$was" ] || fail "$NAME is on port $was; uninstall it to change that"
  PORT="${PORT:-$was}" PHONE_PORT="${PHONE_PORT:-$(saved PHONE_PORT)}"
  for f in "$SUPPORT"/com.mrgnhnt.taskboard.dev.*/dev-instance; do
    [ -f "$f" ] && [ "$f" != "$STATE" ] && taken="$taken $(saved PORT "$f") $(saved PHONE_PORT "$f")"
  done
  free() { case " $taken $PORT $PHONE_PORT " in *" $1 "*) return 1 ;; esac; ! nc -z 127.0.0.1 "$1" >/dev/null 2>&1; }
  p=18800
  while [ -z "$PORT" ]; do if free $p; then PORT=$p; fi; p=$((p + 1)); done
  while [ -z "$PHONE_PORT" ]; do if free $p; then PHONE_PORT=$p; fi; p=$((p + 1)); done
  for p in "$PORT" "$PHONE_PORT"; do
    [[ "$p" =~ ^[0-9]{4,5}$ ]] && [ "$p" -ge 1024 ] && [ "$p" -le 65535 ] || fail "$p isn't a port from 1024 to 65535" 2
    case " $taken " in *" $p "*) fail "another instance has port $p" ;; esac
    case "$p" in 8792|18792) fail "port $p is Taskboard's or Taskboard Dev's" ;; esac
  done
  [ "$PORT" != "$PHONE_PORT" ] || fail "the API and phones can't share port $PORT"
}

# Its run folder (in /private/tmp: a socket's path takes 104 bytes) with its project and its Midna.
start_midna() {
  local from="$SUPPORT/com.mrgnhnt.midna/bin/current" b
  # A restart may have emptied /private/tmp; the board's tasks still point here.
  [ -d "$RUN" ] || mkdir -m 700 "$RUN"
  [ -O "$RUN" ] && [ ! -L "$RUN" ] || fail "$RUN isn't yours"
  if [ ! -d "$RUN/project/.git" ]; then
    mkdir -p "$RUN/project"
    git init -q -b main "$RUN/project"
    git -C "$RUN/project" config user.name "Taskboard Dev"
    git -C "$RUN/project" config user.email "dev@localhost"
    git -C "$RUN/project" config commit.gpgsign false
    git -C "$RUN/project" config core.hooksPath /dev/null
    echo "# A throwaway project for $NAME" > "$RUN/project/README.md"
    git -C "$RUN/project" add README.md
    git -C "$RUN/project" commit -q -m "Start"
  fi
  if [ -z "$(midna_pid)" ]; then
    echo "==> start its own Midna in $RUN/midna"
    mkdir -p "$RUN/bin" "$RUN/midna"
    for b in midna midnad; do
      [ -x "$from/$b" ] || fail "no $b in $from: --runner needs Midna installed"
      cp "$from/$b" "$RUN/bin/$b"
    done
    # Its terminals inherit this, so their agents report to this board. No secrets in the Keychain, no
    # other Macs, no system notifications, no GitHub, no Tailscale.
    (cd "$RUN" && clean_env "${APP_ENV[@]}" "TASKBOARD_URL=http://127.0.0.1:$PORT" "TASKBOARD_TB=$DEST/Contents/MacOS/tb" \
      MIDNA_SECRETS=file MIDNA_NEARBY_SERVICE=off MIDNA_NOTIFY_SYSTEM=0 MIDNA_NO_GH=1 MIDNA_TAILSCALE=/usr/bin/false \
      "MIDNA_CLI_PATH=$RUN/bin/midna" "$RUN/bin/midnad" --home "$RUN/midna" --socket "$RUN/midna/midnad.sock") || true
  fi
  own_midna projects add "$RUN/project" --name "dev-$INSTANCE" >/dev/null \
    || fail "its own Midna didn't start (see $RUN/midna/midnad.log), so its runner can't go on"
}

own_midna() { clean_env "MIDNA_HOME=$RUN/midna" "MIDNA_SOCKET=$RUN/midna/midnad.sock" "$RUN/bin/midna" "$@"; }

# SIGINT closes its terminals and ends it (SIGTERM restarts it).
stop_midna() {
  local pid
  pid="$(midna_pid)"
  [ -n "$pid" ] || return 0
  echo "==> stop its own Midna (pid $pid)"
  kill -INT "$pid"
  for _ in $(seq 1 40); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.25; done
  fail "its own Midna (pid $pid) didn't stop"
}

write_config() {
  [ -f "$DATA/config.toml" ] && return 0
  cat > "$DATA/config.toml" <<EOF
# $NAME, made by scripts/dev-app.sh.
open_midna = false

# The simulators and browsers on this Mac belong to the installed board.
[cleanup]
on = false

[agent_starts]
mode = "free"
EOF
}

quit_dev_app() {
  local pid
  pid="$(pgrep -f "$DEST/Contents/MacOS/taskboard-app" | head -1 || true)"
  [ -n "$pid" ] || return 0
  echo "==> quit $NAME (pid $pid)"
  osascript -e "tell application id \"$ID\" to quit" >/dev/null
  for _ in $(seq 1 20); do kill -0 "$pid" 2>/dev/null || return 0; sleep 0.5; done
  echo "$NAME didn't quit; leaving it running" >&2
  return 1
}

# The installed app unregisters its own daemon.
unregister() {
  [ -x "$DEST/Contents/MacOS/taskboard-app" ] || return 0
  env ${APP_ENV[@]+"${APP_ENV[@]}"} "$DEST/Contents/MacOS/taskboard-app" --uninstall
}

wait_unregistered() {
  for _ in $(seq 1 40); do
    launchctl print "gui/$(id -u)/$LABEL" >/dev/null 2>&1 || return 0
    sleep 0.25
  done
  return 1
}

if [ -n "$INSTANCE" ]; then
  read_run
  if [ "$UNINSTALL" = 1 ]; then
    [ -e "$DATA" ] || [ -e "$DEST" ] || fail "there's no $NAME"
    PORT="$(saved PORT)" PHONE_PORT="$(saved PHONE_PORT)"
    # Alerts are only ever withdrawn from its own Midna.
    [ -z "$RUN" ] || RUNNER=1
  else
    pick_ports
  fi
fi

if [ "$UNINSTALL" = 1 ]; then
  [ -z "$INSTANCE" ] || set_app_env
  quit_dev_app
  unregister || true
  launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
  if [ -z "$INSTANCE" ]; then
    rm -rf "$DEST"
    echo "==> removed $DEST (data kept: $DATA)"
    exit 0
  fi
  wait_unregistered || fail "its daemon is still running; nothing deleted"
  stop_midna
  if [ -n "$RUN" ]; then
    # Its agents' conversations, which Claude Code keeps by folder.
    rm -rf "$HOME/.claude/projects/$(echo "$RUN" | tr -c 'A-Za-z0-9\n' -)"-*
    rm -rf "$RUN"
  fi
  # The delete leaves an empty file.
  defaults delete "$ID" >/dev/null 2>&1 || true
  rm -f "$HOME/Library/Preferences/$ID.plist"
  rm -rf "$DEST" "$DATA" "$OUT" "$HOME/Library/Caches/$ID" "$HOME/Library/HTTPStorages/$ID" "$HOME/Library/Saved Application State/$ID.savedState"
  echo "==> removed $NAME and its data"
  exit 0
fi

if [ "$TEST" = 1 ]; then
  echo "==> cargo test"
  if ! cargo test --workspace; then
    echo "tests failed; not installing" >&2
    exit 1
  fi
fi

if [ -n "$INSTANCE" ]; then
  mkdir -p "$DATA"
  printf 'PORT=%s\nPHONE_PORT=%s\n' "$PORT" "$PHONE_PORT" > "$STATE"
  if [ "$RUNNER" = 1 ] && [ -z "$RUN" ]; then RUN="$(mktemp -d "/private/tmp/tb-$INSTANCE.XXXXXX")"; fi
  [ -z "$RUN" ] || echo "RUN=$RUN" >> "$STATE"
  write_config
  set_app_env
  if [ "$RUNNER" = 1 ]; then start_midna; else stop_midna; fi
  # Every option is in the bundle, so it's put together again even with --no-build.
  BUILD_FLAGS=()
  [ "$BUILD" = 1 ] || BUILD_FLAGS=(--no-build)
  BUILD=1
  rm -rf "$OUT"
else
  # The commit it's built from and the repo's main checkout (not a worktree that may go): the daemon
  # compares them with origin/main on start and daily, and says when main has daemon fixes it lacks.
  APP_ENV=("TASKBOARD_PAGE_URL=$SCHEME://" "TASKBOARD_DATA=$DATA" "TASKBOARD_PORT=$PORT" "TASKBOARD_NO_TB_LINK=1"
    "TASKBOARD_DEV_COMMIT=$(git rev-parse HEAD)" "TASKBOARD_DEV_CHECKOUT=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")")
  BUILD_FLAGS=()
fi

if [ "$BUILD" = 1 ]; then
  echo "==> build $NAME"
  # Own target dir, so dev-app and release builds don't rebuild each other. No simslim/avdslim
  # download: the dev daemon uses the ones on PATH.
  ENV_FLAGS=()
  for e in "${APP_ENV[@]}"; do ENV_FLAGS+=(--env "$e"); done
  packaging/build-app.sh --out "$OUT" --target-dir "$ROOT/target/dev-app" --adhoc --no-slim-tools ${BUILD_FLAGS[@]+"${BUILD_FLAGS[@]}"} \
    --bundle-id "$ID" --label "$LABEL" --name "$NAME" --icon packaging/assets/TaskboardDev.icns --scheme "$SCHEME" \
    "${ENV_FLAGS[@]}" 2>&1 | grep -E "==> built|^error|^missing|warning: unused" || true
fi
[ -d "$OUT/$NAME.app" ] || { echo "no app at $OUT/$NAME.app (run without --no-build)" >&2; exit 1; }

if [ "$SEED" = 1 ]; then
  mkdir -p "$DATA"
  TASKBOARD_DATA="$DATA" "$OUT/$NAME.app/Contents/MacOS/taskboardd" seed --data "$DATA" || true
fi

# Copy next to the destination first, so the running copy is only quit once the new one is ready.
mkdir -p "$(dirname "$DEST")"
NEW="$(dirname "$DEST")/.$NAME.new.app" OLD="$(dirname "$DEST")/.$NAME.old.app"
rm -rf "$NEW" "$OLD"
ditto "$OUT/$NAME.app" "$NEW"
quit_dev_app || { rm -rf "$NEW"; exit 1; }
# Each ad-hoc build has a new signature, and launchd won't spawn it under the old registration
# (EX_CONFIG, "needs LWCR update"): unregister the old daemon so the new app registers its own.
if launchctl print "gui/$(id -u)/$LABEL" >/dev/null 2>&1; then
  echo "==> unregister the old daemon"
  unregister >/dev/null 2>&1 || true
  launchctl bootout "gui/$(id -u)/$LABEL" 2>/dev/null || true
  # macOS drops the registration in the background. Opening the new app before it's gone leaves the
  # stale one in place (the app sees it still enabled), so wait for launchd to forget the job.
  wait_unregistered || echo "    the old daemon is still registered; the app re-registers it if launchd can't start it" >&2
fi
[ -e "$DEST" ] && mv "$DEST" "$OLD"
mv "$NEW" "$DEST"
rm -rf "$OLD"

echo "==> open $DEST"
# An instance opens behind the windows in use.
TRIES=20
# launchd may refuse a new build's first start; the app registers it again after 30 seconds.
if [ -n "$INSTANCE" ]; then open -g "$DEST"; TRIES=100; else open "$DEST"; fi
for _ in $(seq 1 $TRIES); do
  sleep 0.5
  if curl -fsS "http://127.0.0.1:$PORT/tasks/api/state" >/dev/null 2>&1; then
    echo "    daemon answering on :$PORT"
    break
  fi
done
curl -fsS "http://127.0.0.1:$PORT/tasks/api/state" >/dev/null 2>&1 || echo "    its daemon isn't answering on :$PORT yet (launchctl print gui/$(id -u)/$LABEL)" >&2
if [ -n "$INSTANCE" ]; then
  echo "    phones: http://localhost:$PHONE_PORT once phone access is on"
  if [ "$RUNNER" = 1 ]; then
    echo "    works in $RUN/project (project dev-$INSTANCE)"
    # Its Midna has no window to answer the question in, and the answer is the owner's.
    echo "    before its first task, trust that folder: cd $RUN/project && claude, answer Yes, then /exit"
  fi
  echo "    remove it all: scripts/dev-app.sh --name $INSTANCE --uninstall"
fi
echo "==> done"
