#!/usr/bin/env bash
# A check's label names ~/.config and ~/.cache as a person reads them, not as paths.
# shellcheck disable=SC2088
# riverpup-migrate-check.sh: what the riverpup build does with an existing
# worktrees install.
#
# A real pre-Riverpup build (OLD_BIN, a `worktrees` that reports a 0.x
# version) makes the install in a throwaway HOME: a registered project with a
# den, the user's MCP server in Claude and Codex, a running serve with remote
# access on, and a device paired with it. Then the new build is installed the
# way install.sh installs it (`riverpup`, with `worktrees` a link to it) and
# each piece is looked at:
#
#   1. `--version` moves nothing;
#   2. the first command moves ~/.config/worktrees and ~/.cache/worktrees to
#      their riverpup names and leaves a link at each old path;
#   3. the app's config dir (net.casadelvalle.worktrees) moves the same way on
#      the first `remote`, `serve` or app start, every file in it unchanged;
#   4. the paired device reaches the new serve over the pin it kept;
#   5. the MCP servers read as `renamed`, and an install renames them through
#      `claude mcp` and `codex mcp` only, naming the user's old permission rule
#      without changing the file that holds it;
#   6. the old build still reads the moved install, through the links.
#
# Isolation: HOME, the config, cache and tmux dirs are a temp dir's; `claude`
# and `codex` are fakes that edit files under that HOME; every variable named
# WORKTREES_*, RIVERPUP_*, XDG_*, CLAUDE_*, CODEX_HOME or TMUX is cleared. The
# one thing that leaves the temp dir is remote access, which serve binds to
# this machine's private LAN address for the length of step 4; with no such
# address, step 4 is skipped and says so.
#
#   OLD_BIN=/path/to/worktrees-0.62.0 scripts/riverpup-migrate-check.sh
#   NEW_BIN defaults to target/release/riverpup. KEEP=1 keeps the temp dir.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
NEW_BIN="${NEW_BIN:-$ROOT/target/release/riverpup}"
if [ -z "${OLD_BIN:-}" ]; then
  OLD_BIN="$(command -v worktrees || true)"
fi
die() { echo "riverpup-migrate-check: $*" >&2; exit 2; }
[ -x "$NEW_BIN" ] || die "no new build at $NEW_BIN (cargo build --release -p worktrees-cli)"
[ -n "$OLD_BIN" ] && [ -x "$OLD_BIN" ] || die "set OLD_BIN to a pre-Riverpup worktrees binary"
case "$("$OLD_BIN" --version 2>/dev/null)" in
  "worktrees 0."*) ;;
  *) die "OLD_BIN ($OLD_BIN) is not a pre-Riverpup build: $("$OLD_BIN" --version 2>&1 | head -1)" ;;
esac
case "$("$NEW_BIN" --version 2>/dev/null)" in
  "riverpup "*) ;;
  *) die "NEW_BIN ($NEW_BIN) is not a riverpup build" ;;
esac
for t in git tmux python3; do command -v "$t" >/dev/null || die "$t is not on PATH"; done
TOOLS_PATH="$(dirname "$(command -v git)"):$(dirname "$(command -v tmux)"):$(dirname "$(command -v python3)")"

T="$(mktemp -d /tmp/rpmig.XXXXXX)" || die "mktemp failed"
case "$T" in /tmp/rpmig.*) ;; *) die "unexpected temp dir $T" ;; esac
PIDS=""
cleanup() {
  local p
  for p in $PIDS; do kill -TERM "$p" 2>/dev/null; done
  for p in $PIDS; do wait "$p" 2>/dev/null; done
  if [ -S "$T/tmux/tmux-$(id -u)/default" ]; then
    tmux -S "$T/tmux/tmux-$(id -u)/default" kill-server 2>/dev/null
  fi
  if [ -n "${KEEP:-}" ]; then echo "kept: $T"; else rm -rf -- "${T:?}"; fi
}
trap cleanup EXIT

for v in $(compgen -e); do
  case "$v" in
    WORKTREES_*|RIVERPUP_*|XDG_*|CLAUDE_*|CODEX_HOME|PI_CODING_AGENT_DIR|TMUX|TMUX_PANE) unset "$v" ;;
  esac
done
export HOME="$T/home" TMUX_TMPDIR="$T/tmux" DISABLE_AUTOUPDATER=1 GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
mkdir -p "$HOME/.local/bin" "$HOME/.claude" "$TMUX_TMPDIR" "$T/fake" "$T/old"
export PATH="$T/fake:$HOME/.local/bin:$TOOLS_PATH:/usr/bin:/bin:/usr/sbin:/sbin"
git config --global user.email check@example.invalid
git config --global user.name check
git config --global init.defaultBranch main
cd "$T" || die "cannot enter $T"

if [ "$(uname)" = Darwin ]; then APPBASE="$HOME/Library/Application Support"; else APPBASE="$HOME/.config"; fi
OLD_APP="$APPBASE/net.casadelvalle.worktrees"
NEW_APP="$APPBASE/net.casadelvalle.riverpup"

PASS=0
FAIL=0
ok() { PASS=$((PASS + 1)); printf 'ok    %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf 'FAIL  %s\n' "$1"; }
check() { local what="$1"; shift; if "$@"; then ok "$what"; else bad "$what"; fi; }
skip() { printf 'skip  %s\n' "$1"; }
# wait_for <tries of 0.2 s> <command…>
wait_for() {
  local n="$1" i=0; shift
  while [ "$i" -lt "$n" ]; do
    if "$@"; then return 0; fi
    sleep 0.2; i=$((i + 1))
  done
  return 1
}
is_link_to() { [ -L "$1" ] && [ "$(readlink "$1")" = "$2" ]; }
is_real_dir() { [ -d "$1" ] && [ ! -L "$1" ]; }
has() { grep -qF -- "$1" "$2"; }
hasnt() { ! grep -qF -- "$1" "$2"; }
same() { cmp -s "$1" "$2"; }
# Every file under a dir with its hash, the ones that change on each serve
# start left out (serve.json, locks, the audit log, the log).
manifest() {
  python3 -I - "$1" <<'PY'
import hashlib, os, sys
root = sys.argv[1]
skip = {"serve.json", "audit.jsonl"}
for d, _, files in sorted(os.walk(root)):
    for f in sorted(files):
        if f in skip or f.endswith(".lock") or f.endswith(".log"):
            continue
        p = os.path.join(d, f)
        print(hashlib.sha256(open(p, "rb").read()).hexdigest(), os.path.relpath(p, root))
PY
}

# ── fakes: claude and codex edit their own files under HOME ─────────────────
cat > "$T/fake/mcp_json.py" <<'PY'
import json, os, sys
f, calls, argv = sys.argv[1], sys.argv[2], sys.argv[3:]
open(calls, "a").write(" ".join(argv) + "\n")
if argv[:1] == ["--version"]:
    print("2.1.350 (Claude Code)")
    sys.exit(0)
v = json.load(open(f)) if os.path.exists(f) else {}
servers = v.setdefault("mcpServers", {})
words = [a for a in argv if a not in ("-s", "user")]
if words[:2] == ["mcp", "add"]:
    cmd = argv[argv.index("--") + 1:]
    servers[words[2]] = {"type": "stdio", "command": cmd[0], "args": cmd[1:], "env": {}}
elif words[:2] == ["mcp", "remove"]:
    if servers.pop(words[2], None) is None:
        sys.exit(1)
else:
    sys.exit(2)
json.dump(v, open(f, "w"), indent=2)
PY
cat > "$T/fake/mcp_toml.py" <<'PY'
import os, re, sys
f, calls, argv = sys.argv[1], sys.argv[2], sys.argv[3:]
open(calls, "a").write(" ".join(argv) + "\n")
if argv[:1] == ["--version"]:
    print("codex-cli 0.177.3")
    sys.exit(0)
text = open(f).read() if os.path.exists(f) else ""

def drop(text, name):
    out, skip = [], False
    for line in text.splitlines(keepends=True):
        m = re.match(r"\s*\[([^\]]+)\]\s*$", line)
        if m:
            sec = m.group(1).strip()
            skip = sec == "mcp_servers." + name or sec.startswith("mcp_servers." + name + ".")
        if not skip:
            out.append(line)
    return "".join(out)

def q(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'

if argv[:2] == ["mcp", "add"]:
    name, rest, env = argv[2], argv[3:], {}
    i = 0
    while rest[i] != "--":
        if rest[i] == "--env":
            k, val = rest[i + 1].split("=", 1)
            env[k] = val
            i += 2
        else:
            i += 1
    cmd = rest[i + 1:]
    text = drop(text, name)
    text += "\n[mcp_servers.%s]\ncommand = %s\nargs = [%s]\n" % (name, q(cmd[0]), ", ".join(q(a) for a in cmd[1:]))
    if env:
        text += "\n[mcp_servers.%s.env]\n" % name + "".join("%s = %s\n" % (k, q(val)) for k, val in env.items())
elif argv[:2] == ["mcp", "remove"]:
    if "[mcp_servers." + argv[2] + "]" not in text:
        sys.exit(1)
    text = drop(text, argv[2])
else:
    sys.exit(2)
os.makedirs(os.path.dirname(f), exist_ok=True)
open(f, "w").write(text)
PY
printf '#!/bin/sh\nexec python3 -I "%s" "%s" "%s" "$@"\n' "$T/fake/mcp_json.py" "$HOME/.claude.json" "$T/claude.calls" > "$T/fake/claude"
printf '#!/bin/sh\nexec python3 -I "%s" "%s" "%s" "$@"\n' "$T/fake/mcp_toml.py" "$HOME/.codex/config.toml" "$T/codex.calls" > "$T/fake/codex"
chmod +x "$T/fake/claude" "$T/fake/codex"

lan_addr() {
  python3 -I - <<'PY' 2>/dev/null
import ipaddress, socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.connect(("192.0.2.1", 9))
ip = ipaddress.ip_address(s.getsockname()[0])
if ip.is_private and not ip.is_loopback:
    print(ip)
PY
}
start_serve() {  # start_serve <bin> <log>
  "$1" serve > "$2" 2>&1 &
  SERVE_PID=$!
  PIDS="$PIDS $SERVE_PID"
}
stop_serve() {
  kill -TERM "$SERVE_PID" 2>/dev/null
  wait "$SERVE_PID" 2>/dev/null
}
host_id() {  # the one paired host's id, from `remote hosts --json`
  python3 -I -c 'import json,sys; h=json.load(open(sys.argv[1]))["hosts"]; print(h[0]["id"] if len(h) == 1 else "")' "$1" 2>/dev/null
}

echo "old build: $("$OLD_BIN" --version)   new build: $("$NEW_BIN" --version)"
echo "temp dir:  $T"
echo

# ── 1. the old install, made by the old build ───────────────────────────────
echo "# the old install"
cp "$OLD_BIN" "$T/old/worktrees"
cp "$OLD_BIN" "$HOME/.local/bin/worktrees"
REPO="$T/repo"
git init -q "$REPO" && git -C "$REPO" commit -q --allow-empty -m init
check "old: the project is registered" worktrees projects add "$REPO"
( cd "$REPO" && worktrees new feat-a --no-tmux > "$T/old-new.out" 2>&1 )
check "old: a den is made" [ -d "$REPO/.worktrees/feat-a" ]
printf '{"permissions":{"allow":["mcp__worktrees__place_status","Bash(ls)"]}}\n' > "$HOME/.claude/settings.json"
cp "$HOME/.claude/settings.json" "$T/settings.before"
worktrees mcp --install > "$T/old-mcp.out" 2>&1
check "old: the Claude MCP server is registered as worktrees" has '"worktrees"' "$HOME/.claude.json"
worktrees mcp --install --ai codex > "$T/old-codex.out" 2>&1
check "old: the Codex MCP server is registered as worktrees" has '[mcp_servers.worktrees]' "$HOME/.codex/config.toml"
start_serve worktrees "$T/old-serve.out"
check "old: serve writes serve.json in the old app dir" wait_for 150 [ -s "$OLD_APP/serve.json" ]

LAN="$(lan_addr)"
HOST=""
if [ -n "$LAN" ]; then
  worktrees serve remote on "$LAN" --advertise off > "$T/old-remote-on.out" 2>&1
  check "old: remote access is on, at $LAN" has "$LAN" "$T/old-remote-on.out"
  printf 'y\n' | worktrees serve pair --all-projects --preset observe > "$T/old-pair-host.out" 2>&1 &
  PAIR_PID=$!
  PIDS="$PIDS $PAIR_PID"
  if wait_for 100 has "worktrees-pair:v1" "$T/old-pair-host.out"; then
    LINK="$(grep -oE "worktrees-pair:v1[^ ']*" "$T/old-pair-host.out" | head -1)"
    worktrees remote pair "$LINK" --name migrate-check > "$T/old-pair-dev.out" 2>&1 &
    DEV_PID=$!
    PIDS="$PIDS $DEV_PID"
    wait_for 150 has "Paired with" "$T/old-pair-dev.out"
  fi
  check "old: a device is paired" has "Paired with" "$T/old-pair-dev.out"
  worktrees remote hosts --json > "$T/old-hosts.json" 2>&1
  HOST="$(host_id "$T/old-hosts.json")"
  worktrees remote call "$HOST" list_workspace > "$T/old-call.out" 2>&1
  check "old: the device reaches the old serve" has '"projects"' "$T/old-call.out"
else
  skip "pairing: this machine has no private LAN address"
fi
stop_serve
check "old: serve logged to ~/.cache/worktrees" [ -s "$HOME/.cache/worktrees/serve.log" ]
manifest "$OLD_APP" > "$T/app.before"
manifest "$HOME/.config/worktrees" > "$T/config.before"
head -1 "$HOME/.cache/worktrees/serve.log" > "$T/log.first"
cp "$HOME/.claude.json" "$T/claude.before"
echo

# ── 2. the new build, installed as install.sh installs it ───────────────────
echo "# the new build"
rm -f -- "$HOME/.local/bin/worktrees"
install -m 0755 "$NEW_BIN" "$HOME/.local/bin/riverpup"
ln -sfn riverpup "$HOME/.local/bin/worktrees"
riverpup --version > /dev/null
check "--version moves nothing" is_real_dir "$HOME/.config/worktrees"
check "--version makes no new folder" [ ! -e "$HOME/.config/riverpup" ]

# The first command, at a terminal, says what moved; the next one does not.
on_tty() {
  if [ "$(uname)" = Darwin ]; then script -q /dev/null "$@"; else script -qec "$*" /dev/null; fi
}
on_tty riverpup projects ls > "$T/new-first.out" 2>&1 < /dev/null
check "the first command says the config folder moved" has "riverpup: config dir: moved $HOME/.config/worktrees to $HOME/.config/riverpup" "$T/new-first.out"
check "and the cache folder" has "riverpup: cache dir: moved $HOME/.cache/worktrees to $HOME/.cache/riverpup" "$T/new-first.out"
on_tty riverpup projects ls > "$T/new-second.out" 2>&1 < /dev/null
check "the next command says nothing about it" hasnt "moved" "$T/new-second.out"
riverpup projects ls --json > "$T/new-ls.json" 2>&1
check "the registry is read: the project is listed" has "$REPO" "$T/new-ls.json"
check "~/.config/worktrees moved to ~/.config/riverpup" is_real_dir "$HOME/.config/riverpup"
check "~/.config/worktrees is a link to it" is_link_to "$HOME/.config/worktrees" riverpup
check "~/.cache/worktrees moved to ~/.cache/riverpup" is_real_dir "$HOME/.cache/riverpup"
check "~/.cache/worktrees is a link to it" is_link_to "$HOME/.cache/worktrees" riverpup
manifest "$HOME/.config/riverpup" > "$T/config.after"
check "every file in the config folder is unchanged" same "$T/config.before" "$T/config.after"
check "the app dir waits for its own entry point" is_real_dir "$OLD_APP"
worktrees projects ls --json > "$T/new-ls-old-name.json" 2>&1
check "the worktrees name runs the new build" same "$T/new-ls.json" "$T/new-ls-old-name.json"

riverpup remote hosts --json > "$T/new-hosts.json" 2>&1
check "remote moves the app dir to net.casadelvalle.riverpup" is_real_dir "$NEW_APP"
check "the old app dir is a link to it" is_link_to "$OLD_APP" net.casadelvalle.riverpup
manifest "$NEW_APP" > "$T/app.after"
check "every file in the app dir is unchanged (identity, devices, keys, settings)" same "$T/app.before" "$T/app.after"
if [ -n "$HOST" ]; then
  check "the paired host is still listed" has "$HOST" "$T/new-hosts.json"
fi

start_serve riverpup "$T/new-serve.out"
check "the new serve writes serve.json in the new app dir" wait_for 150 [ -s "$NEW_APP/serve.json" ]
check "the old path reaches the same serve.json" same "$NEW_APP/serve.json" "$OLD_APP/serve.json"
check "serve.log kept its history" same "$T/log.first" <(head -1 "$HOME/.cache/riverpup/serve.log")
check "the new serve logs to ~/.cache/riverpup, from the new app dir" has "[$SERVE_PID] serve: pid=$SERVE_PID config_dir=$NEW_APP owner=" "$HOME/.cache/riverpup/serve.log"
if [ -n "$HOST" ]; then
  ok_call=1
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    riverpup remote call "$HOST" list_workspace > "$T/new-call.out" 2>&1 && has '"projects"' "$T/new-call.out" && { ok_call=0; break; }
    sleep 0.5
  done
  check "the device paired by the old build reaches the new serve over its kept pin" [ "$ok_call" -eq 0 ]
fi
stop_serve
echo

# ── 3. the MCP servers ──────────────────────────────────────────────────────
echo "# MCP"
: > "$T/claude.calls"
: > "$T/codex.calls"
riverpup mcp --status --json > "$T/new-mcp-status.json" 2>&1
check "Claude: the old registration reads as renamed" has '"state":"renamed"' "$T/new-mcp-status.json"
check "Claude: the old permission rule is named" has 'mcp__worktrees__place_status' "$T/new-mcp-status.json"
check "Claude: status calls claude for nothing" [ ! -s "$T/claude.calls" ]
riverpup mcp --status --ai codex --json > "$T/new-codex-status.json" 2>&1
check "Codex: the old registration reads as renamed" has '"state":"renamed"' "$T/new-codex-status.json"
riverpup mcp --install > "$T/new-mcp-install.out" 2>&1
check "Claude: the install adds riverpup first" has "mcp add -s user riverpup -- $HOME/.local/bin/riverpup mcp --mutations" <(sed -n 1p "$T/claude.calls")
check "Claude: and then removes worktrees" has "mcp remove worktrees -s user" <(sed -n 2p "$T/claude.calls")
check "Claude: ~/.claude.json holds riverpup" has '"riverpup"' "$HOME/.claude.json"
check "Claude: and no worktrees server" hasnt '"worktrees"' "$HOME/.claude.json"
check "Claude: the user's settings file is untouched" same "$T/settings.before" "$HOME/.claude/settings.json"
riverpup mcp --install --ai codex > "$T/new-codex-install.out" 2>&1
check "Codex: the install adds riverpup" has "mcp add riverpup --env RIVERPUP_MCP_PROVIDER=codex --" "$T/codex.calls"
check "Codex: and removes worktrees" has "mcp remove worktrees" "$T/codex.calls"
check "Codex: config.toml holds riverpup only" has '[mcp_servers.riverpup]' "$HOME/.codex/config.toml"
check "Codex: no worktrees server left" hasnt '[mcp_servers.worktrees]' "$HOME/.codex/config.toml"
echo

# ── 4. the old build on the moved install (a downgrade) ─────────────────────
echo "# the old build, after the move"
"$T/old/worktrees" projects ls --json > "$T/old-after.json" 2>&1
check "the old build still finds the project, through the links" has "$REPO" "$T/old-after.json"
"$T/old/worktrees" remote hosts --json > "$T/old-hosts-after.json" 2>&1
if [ -n "$HOST" ]; then
  check "the old build still lists the paired host" has "$HOST" "$T/old-hosts-after.json"
fi
echo

echo "passed $PASS, failed $FAIL"
[ "$FAIL" -eq 0 ]
