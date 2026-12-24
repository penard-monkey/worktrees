#!/usr/bin/env bash
# Spin up an isolated Riverpup for testing THIS BRANCH, without disturbing a
# Riverpup you already have open.
#
#   eval "$(app/scripts/sandbox.sh)"        # CLI sandbox: env + a scratch repo
#   app/scripts/sandbox.sh --app            # …and launch the app against it
#   app/scripts/sandbox.sh --repo ~/src/x   # use a real repo instead of scratch
#   app/scripts/sandbox.sh --clean          # tear this branch's sandbox down
#
# WHAT COLLIDES IF YOU DO NOT DO THIS
#
#   tmux sessions   Names are <prefix>-<slug>, derived from the repo — so a
#                   second build computes the SAME name and attaches to the
#                   session your open app is using. Closing it in one kills it in
#                   the other. This is the destructive one.
#   app config      Both builds share the bundle id, so both read and write the
#                   same ui-state.json and projects.json. Settings are one
#                   debounced blob: last writer wins.
#   two instances   Nothing stops them, and nothing on screen tells them apart.
#
# HOW THIS AVOIDS IT
#
#   A per-branch tmux prefix, so sessions can never collide — with your app, or
#   with a sandbox from another branch. That prefix is also how you tell them
#   apart in `tmux ls`.
#   Isolated XDG dirs, so profiles and the skill store are the branch's own.
#   For --app, a distinct bundle identifier and product name, so the sandbox app
#   gets its own config dir and its own name in the window title.
#   Its OWN tmux server: TMUX is unset and TMUX_TMPDIR points at a short private
#   dir, so nothing the sandbox (or its --clean) does can reach the server your
#   real sessions live on. A prefix alone did not: on 2026-12-03 an unsandboxed
#   build on the default server had every lane's real session closed in it.
#   The app itself refuses to start unisolated (src-tauri/src/devguard.rs).
#
# Your real ~/.claude is deliberately NOT isolated: testing an AI profile means
# checking that your global CLAUDE.md still loads under it, which is the one
# thing a profile cannot suppress.
set -euo pipefail

APP_DIR="$(cd "$(dirname "$0")/.." && pwd)"
ROOT_DIR="$(cd "$APP_DIR/.." && pwd)"
BRANCH="$(git -C "$ROOT_DIR" rev-parse --abbrev-ref HEAD 2>/dev/null || echo detached)"
# tmux prefixes are [a-z0-9_-]; keep it short so session names stay readable.
SLUG="$(printf '%s' "$BRANCH" | tr '[:upper:]' '[:lower:]' | tr -c 'a-z0-9_-' '-' | cut -c1-12 | sed 's/-*$//')"
# Never empty (a branch whose first 12 characters are all symbols): every path
# below ends in it, and an empty one is the parent, so TMUX_DIR became /tmp
# itself and --clean's rm took every branch's sandbox.
SLUG="${SLUG:-branch}"
PREFIX="sbx-$SLUG"
# Not ~/.cache/riverpup: that is the app's own, and a folder made there first
# would be waiting when an installed Worktrees becomes Riverpup.
SBX="$HOME/.cache/riverpup-dev/sandbox/$SLUG"
BIN="$ROOT_DIR/target/release/riverpup"
# The sandbox's own tmux server. Short on purpose: macOS refuses a socket path
# over 104 bytes, measured AFTER /tmp resolves to /private/tmp, and tmux adds
# `tmux-<uid>/default` under it.
TMUX_DIR="/tmp/wt-sbx-$(id -u)/$SLUG"
SOCK="$TMUX_DIR/tmux-$(id -u)/default"

MODE=cli REPO_OVERRIDE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --app)   MODE=app; shift ;;
    --repo)  REPO_OVERRIDE="$2"; shift 2 ;;
    --clean) MODE=clean; shift ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

if [ "$MODE" = clean ]; then
  # Only ever the sandbox's own server, named by its socket: never the one a
  # bare `tmux` reaches, which is the user's.
  for s in $(env -u TMUX tmux -S "$SOCK" ls -F '#{session_name}' 2>/dev/null | grep "^$PREFIX-" || true); do
    env -u TMUX tmux -S "$SOCK" kill-session -t "=$s" 2>/dev/null || true
  done
  rm -rf "$SBX"
  echo "sandbox for '$BRANCH' removed ($SBX)" >&2
  echo "note: any profile you signed into left a keychain item" >&2
  echo "      ('Claude Code-credentials-<hash>'); remove via Keychain Access." >&2
  exit 0
fi

# Always build the branch under test — the whole point is testing THIS code.
echo "→ building $BRANCH" >&2
( cd "$ROOT_DIR" && cargo build --release -p worktrees-cli >&2 )

mkdir -p "$SBX/config" "$SBX/data"
if [ -n "$REPO_OVERRIDE" ]; then
  REPO="$(cd "$REPO_OVERRIDE" && pwd)"
else
  REPO="$SBX/repo"
  if [ ! -d "$REPO/.git" ]; then
    mkdir -p "$REPO"
    git -C "$REPO" init -q
    printf '# sandbox for %s\n' "$BRANCH" > "$REPO/README.md"
    git -C "$REPO" add -A
    git -C "$REPO" -c user.email=s@s -c user.name=sandbox commit -qm "init"
  fi
fi

export XDG_CONFIG_HOME="$SBX/config" XDG_DATA_HOME="$SBX/data" RIVERPUP_PREFIX="$PREFIX"
mkdir -p "$TMUX_DIR" && chmod 700 "$(dirname "$TMUX_DIR")" "$TMUX_DIR"
unset TMUX
export TMUX_TMPDIR="$TMUX_DIR"
# The CLI under both its names, so either typed in the sandbox runs this
# build and never the installed one PATH would otherwise find.
mkdir -p "$SBX/bin"
ln -sfn "$BIN" "$SBX/bin/riverpup"
ln -sfn "$BIN" "$SBX/bin/worktrees"

if [ "$MODE" = app ]; then
  # A serve already running on the sandbox identifier's config dir is one the
  # app would ADOPT, and adopting checks only release equality, which two
  # builds of one version pass. So a serve started before the build above
  # serves the OLD engine to the new app (2026-10-31: no prompt hook, the old
  # prompt reader, while everything looked current). Every branch's sandbox
  # shares the identifier, so it may not even be this checkout's binary.
  # With a client attached it is a sandbox someone is using: stop here. With
  # none it is a leftover: stop it, by pid, after reading its command line.
  SBX_ID="com.riverpup.desktop.sbx"
  for pid in $(pgrep -f -- "serve --config-dir .*com[.]riverpup[.]app[.]sbx" || true); do
    cmd="$(ps -o command= -p "$pid" 2>/dev/null || true)"
    case "$cmd" in *" serve --config-dir "*"$SBX_ID"*) ;; *) continue ;; esac
    if ! command -v lsof >/dev/null 2>&1; then
      echo "✗ a sandbox serve is running (pid $pid), and without lsof this cannot tell whether an app uses it:" >&2
      echo "  $cmd" >&2
      echo "  quit the sandbox app (⌘Q), then: kill $pid" >&2
      exit 1
    fi
    if [ -n "$(lsof -nP -a -p "$pid" -iTCP -sTCP:ESTABLISHED 2>/dev/null | tail -n +2)" ]; then
      echo "✗ a sandbox serve (pid $pid) still has a client: a sandbox app is open." >&2
      echo "  $cmd" >&2
      echo "  quit that app with ⌘Q first; if the serve is still up after that: kill $pid" >&2
      exit 1
    fi
    echo "→ stopping a leftover sandbox serve, so the app cannot adopt an old engine:" >&2
    echo "   pid $pid: $cmd" >&2
    kill "$pid" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do kill -0 "$pid" 2>/dev/null || break; sleep 1; done
    if kill -0 "$pid" 2>/dev/null; then
      echo "✗ pid $pid did not stop in 10 s; stop it by hand before launching." >&2
      exit 1
    fi
  done
  # MCP setup from this app must register the branch under test, not a possibly
  # older `riverpup` installed in ~/.local/bin.
  export RIVERPUP_CLI_BIN="$BIN"
  # …and the engine the app finds or starts must be this branch's too: a dev
  # build runs `riverpup serve` from RIVERPUP_SERVE_BIN, else from the
  # workspace's newest target/{release,debug} build (app.log says which).
  # One already set wins, so a drive can hand the app a stand-in (a serve that
  # exits at once, for the crash-loop limit) without touching target/release,
  # which the gates believe in.
  # (WORKTREES_SERVE_BIN, its old spelling, is still honoured.)
  : "${RIVERPUP_SERVE_BIN:=${WORKTREES_SERVE_BIN:-$BIN}}"
  export RIVERPUP_SERVE_BIN
  echo "→ launching the app against the sandbox" >&2
  echo "   window title / dock name: 'Riverpup (sbx $SLUG)'" >&2
  echo "   tmux sessions:            $PREFIX-<slug>, on the sandbox's own server" >&2
  echo "   inspect it:               env -u TMUX tmux -S $SOCK ls" >&2
  echo "   engine:                   $RIVERPUP_SERVE_BIN serve (its log: ~/.cache/riverpup/serve.log)" >&2
  if "$BIN" agent-hook --version >/dev/null 2>&1; then
    echo "   prompt hook:              $("$BIN" agent-hook --version | head -1) (Claudes launched from now on)" >&2
  else
    echo "   prompt hook:              none in this build: a tall prompt reads as 'answer at the host'" >&2
  fi
  echo "   add the repo inside the app: $REPO" >&2
  echo >&2
  echo "   VERIFY the config dir really moved: Settings → Data & privacy should" >&2
  echo "   show a path under 'com.riverpup.desktop.sbx', NOT the plain" >&2
  echo "   identifier. If it shows the plain one, the override did not take and" >&2
  echo "   this app shares ui-state.json with your installed one — quit your" >&2
  echo "   installed app before continuing." >&2
  echo >&2
  cd "$APP_DIR"
  # `beforeDevCommand` overridden: tauri.conf.json's is a bare `pnpm`, which
  # `nvm use` takes off PATH (AGENTS.md). `make dev-app` runs this script.
  exec ./node_modules/.bin/tauri dev --config \
    '{"identifier":"com.riverpup.desktop.sbx","productName":"Riverpup (sbx '"$SLUG"')","build":{"beforeDevCommand":"corepack pnpm dev"}}'
fi

# CLI mode: emit exports for `eval`, and put the branch's binary first on PATH.
cat <<EOF
export XDG_CONFIG_HOME="$XDG_CONFIG_HOME"
export XDG_DATA_HOME="$XDG_DATA_HOME"
export RIVERPUP_PREFIX="$PREFIX"
unset TMUX
export TMUX_TMPDIR="$TMUX_DIR"
export PATH="$SBX/bin:\$PATH"
cd "$REPO"
EOF

{
  echo
  echo "sandbox ready — branch '$BRANCH'"
  echo "  repo      $REPO"
  echo "  profiles  $XDG_CONFIG_HOME/riverpup/profiles.json"
  echo "  binary    $BIN  ($("$BIN" --version 2>/dev/null || echo '?'))"
  echo "  sessions  $PREFIX-<slug>, on the sandbox's own tmux server"
  echo
  echo "  env -u TMUX tmux -S $SOCK ls     # this sandbox"
  echo "  your own server is untouched: this shell's TMUX is unset, TMUX_TMPDIR is the sandbox's"
  echo
  echo "tear down:  $0 --clean"
} >&2
