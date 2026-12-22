#!/usr/bin/env bash
# A check's label names ~/.config and ~/.cache as a person reads them, not as paths.
# shellcheck disable=SC2088
# riverpup-migrate-check.sh: `riverpup migrate` against a real Worktrees
# install, and Worktrees still working after it.
#
# A real Worktrees build (OLD_BIN, a `worktrees` that reports a 0.x version)
# makes the install in a throwaway HOME: a registered project with a lane, its
# MCP server in Claude and Codex, a Claude permission rule naming one of its
# tools, a running serve with remote access on, and a device paired with it.
# Then Riverpup is installed beside it the way install.sh installs it
# (`riverpup` only; `worktrees` stays the old build) and:
#
#   1. Riverpup leaves every Worktrees file alone until migrated, and says
#      a Worktrees install is here;
#   2. `riverpup migrate` is a dry run that changes nothing;
#   3. with a Worktrees serve running, `--apply` and `riverpup serve` refuse;
#   4. `--apply` copies the install: Riverpup lists the project, its serve
#      runs on the copied identity, and the device paired with Worktrees
#      reaches it over the pin it kept; the MCP servers move through `claude
#      mcp` and `codex mcp` only, the permission rule is named and its file
#      untouched; a second `--apply` changes nothing;
#   5. every Worktrees file is byte for byte as it was (contents, modes,
#      links, mtimes), and Worktrees still runs: it lists the project, its
#      serve starts, and its device reaches it.
#
# Isolation: HOME, the config, cache and tmux dirs are a temp dir's; `claude`
# and `codex` are fakes that edit files under that HOME; every variable named
# WORKTREES_*, RIVERPUP_*, XDG_*, CLAUDE_*, CODEX_HOME or TMUX is cleared. The
# one thing that leaves the temp dir is remote access, which serve binds to
# this machine's private LAN address while it runs; with no such address,
# the pairing checks are skipped and say so.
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
has() { grep -qF -- "$1" "$2"; }
hasnt() { ! grep -qF -- "$1" "$2"; }
same() { cmp -s "$1" "$2"; }
# Every path under the given dirs and files, with its kind, mode, mtime, and
# its bytes' hash or its link's target: "byte for byte as it was".
tree_state() {
  python3 -I - "$@" <<'PY'
import hashlib, os, stat, sys
for top in sys.argv[1:]:
    if not os.path.lexists(top):
        print("absent", top); continue
    paths = [top]
    if os.path.isdir(top) and not os.path.islink(top):
        for d, dirs, files in os.walk(top):
            dirs.sort()
            paths += [os.path.join(d, n) for n in sorted(dirs + files)]
    for p in paths:
        st = os.lstat(p)
        if stat.S_ISLNK(st.st_mode):
            what = "-> " + os.readlink(p)
        elif stat.S_ISREG(st.st_mode):
            what = hashlib.sha256(open(p, "rb").read()).hexdigest()
        else:
            what = "dir"
        print(oct(st.st_mode), st.st_mtime_ns, what, p)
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
check "old: a lane is made" [ -d "$REPO/.worktrees/feat-a" ]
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
cp "$HOME/.claude.json" "$T/claude.before"
echo

# ── 2. Riverpup beside it, installed as install.sh installs it ─────────────
echo "# Riverpup beside Worktrees"
install -m 0755 "$NEW_BIN" "$HOME/.local/bin/riverpup"
printf 'export WORKTREES_PREFIX=wt\n' > "$HOME/.zshrc"
OLD_PATHS=("$HOME/.config/worktrees" "$HOME/.cache/worktrees" "$HOME/.local/share/worktrees" "$HOME/.local/state/worktrees" "$OLD_APP" "$HOME/.local/bin/worktrees")
tree_state "${OLD_PATHS[@]}" > "$T/old.before"
check "worktrees is still the old build" has "worktrees 0." <(worktrees --version)
riverpup projects ls --json > "$T/new-ls-empty.json" 2>&1
check "Riverpup has its own registry: the Worktrees project is not in it" hasnt "$REPO" "$T/new-ls-empty.json"
( cd "$REPO" && riverpup doctor > "$T/new-doctor.out" 2>&1 )
check "doctor says a Worktrees install is here and how to migrate it" has "a Worktrees install is here ($HOME/.config/worktrees)" "$T/new-doctor.out"
tree_state "${OLD_PATHS[@]}" > "$T/old.after-first"
check "Riverpup's first commands leave every Worktrees file as it was" same "$T/old.before" "$T/old.after-first"
echo

# ── 3. the dry run ──────────────────────────────────────────────────────────
echo "# riverpup migrate (a dry run)"
: > "$T/claude.calls"
: > "$T/codex.calls"
tree_state "$HOME" > "$T/home.before-dry"
riverpup migrate > "$T/dry.out" 2>&1
check "the dry run exits 0" [ $? -eq 0 ]
check "it says it is a dry run" has "A dry run: nothing was changed" "$T/dry.out"
check "it would replace the Claude server" has "Claude ~/.claude.json: will be replaced" "$T/dry.out"
check "it would replace the Codex server" has "Codex  ~/.codex/config.toml: will be replaced" "$T/dry.out"
check "it names the permission rule where it is" has "~/.claude/settings.json  permissions.allow[0]  mcp__worktrees__place_status" "$T/dry.out"
check "it names the variable by file and line" has "~/.zshrc:1  WORKTREES_PREFIX" "$T/dry.out"
tree_state "$HOME" > "$T/home.after-dry"
check "the dry run changed no file in HOME" same "$T/home.before-dry" "$T/home.after-dry"
neither() { [ ! -s "$1" ] && [ ! -s "$2" ]; }
check "and called neither claude nor codex" neither "$T/claude.calls" "$T/codex.calls"
echo

# ── 4. refused beside a running Worktrees serve, then applied ───────────────
echo "# riverpup migrate --apply"
start_serve worktrees "$T/old-serve-2.out"
OLD_SERVE=$SERVE_PID
if wait_for 150 [ -s "$OLD_APP/serve.json" ]; then
  riverpup migrate --apply > "$T/refused.out" 2>&1
  check "--apply is refused while Worktrees' serve runs" has "Worktrees is running: a Worktrees serve (pid $OLD_SERVE)" "$T/refused.out"
  riverpup serve > "$T/new-serve-refused.out" 2>&1 &
  RP=$!
  PIDS="$PIDS $RP"
  gone() { ! kill -0 "$RP" 2>/dev/null; }
  wait_for 50 gone
  check "riverpup serve refuses beside it on the same tmux server" has "a Worktrees serve (pid $OLD_SERVE) is running on the same tmux server" "$T/new-serve-refused.out"
else
  bad "the old serve starts again"
fi
stop_serve
# The old serve has just run: Worktrees' files as it left them.
tree_state "${OLD_PATHS[@]}" > "$T/old.before"

riverpup migrate --apply > "$T/apply.out" 2>&1
check "--apply exits 0" [ $? -eq 0 ]
riverpup projects ls --json > "$T/new-ls.json" 2>&1
check "Riverpup lists the project" has "$REPO" "$T/new-ls.json"
for f in server-identity.key server-identity.discovery devices.json serve-remote.json remote-hosts.json; do
  if [ -e "$OLD_APP/$f" ]; then
    check "the app folder's $f is copied as it was" same "$OLD_APP/$f" "$NEW_APP/$f"
  fi
done
check "Claude: riverpup is added first" has "mcp add -s user riverpup -- $HOME/.local/bin/riverpup mcp --mutations" <(sed -n 1p "$T/claude.calls")
check "Claude: and then worktrees removed" has "mcp remove worktrees -s user" <(sed -n 2p "$T/claude.calls")
check "Claude: ~/.claude.json holds riverpup and no worktrees" python3 -I -c 'import json,sys; s=json.load(open(sys.argv[1]))["mcpServers"]; sys.exit(not ("riverpup" in s and "worktrees" not in s))' "$HOME/.claude.json"
check "Codex: riverpup added" has "[mcp_servers.riverpup]" "$HOME/.codex/config.toml"
check "Codex: no worktrees server left" hasnt "[mcp_servers.worktrees]" "$HOME/.codex/config.toml"
check "the report says how to put the old Claude entry back" has "to put the entry back: claude mcp add -s user worktrees" "$T/apply.out"
check "the user's Claude settings are untouched" same "$T/settings.before" "$HOME/.claude/settings.json"
check "the delete list names the Worktrees folders" has "Worktrees' config folder: ~/.config/worktrees" "$T/apply.out"

CALLS="$(cat "$T/claude.calls" "$T/codex.calls" | wc -l)"
tree_state "$HOME" | grep -v '\.calls$' > "$T/home.before-again"
riverpup migrate --apply > "$T/apply-again.out" 2>&1
check "a second --apply exits 0" [ $? -eq 0 ]
tree_state "$HOME" | grep -v '\.calls$' > "$T/home.after-again"
check "and changes no file" same "$T/home.before-again" "$T/home.after-again"
check "and calls no harness" [ "$(cat "$T/claude.calls" "$T/codex.calls" | wc -l)" = "$CALLS" ]

start_serve riverpup "$T/new-serve.out"
check "Riverpup's serve starts, in its own app folder" wait_for 150 [ -s "$NEW_APP/serve.json" ]
if [ -n "$HOST" ]; then
  ok_call=1
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    riverpup remote call "$HOST" list_workspace > "$T/new-call.out" 2>&1 && has '"projects"' "$T/new-call.out" && { ok_call=0; break; }
    sleep 0.5
  done
  check "the device paired with Worktrees reaches Riverpup's serve over its kept pin" [ "$ok_call" -eq 0 ]
fi
stop_serve
echo

# ── 5. Worktrees, after ─────────────────────────────────────────────────────
echo "# Worktrees, after"
tree_state "${OLD_PATHS[@]}" > "$T/old.after"
check "every Worktrees file is byte for byte as it was" same "$T/old.before" "$T/old.after"
same "$T/old.before" "$T/old.after" || diff "$T/old.before" "$T/old.after" | head -20
worktrees projects ls --json > "$T/old-after.json" 2>&1
check "Worktrees still lists the project" has "$REPO" "$T/old-after.json"
start_serve worktrees "$T/old-serve-3.out"
check "Worktrees' serve still starts" wait_for 150 [ -s "$OLD_APP/serve.json" ]
if [ -n "$HOST" ]; then
  ok_call=1
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    worktrees remote call "$HOST" list_workspace > "$T/old-call-after.out" 2>&1 && has '"projects"' "$T/old-call-after.out" && { ok_call=0; break; }
    sleep 0.5
  done
  check "and the device paired with it still reaches it" [ "$ok_call" -eq 0 ]
fi
stop_serve
echo

echo "passed $PASS, failed $FAIL"
[ "$FAIL" -eq 0 ]
