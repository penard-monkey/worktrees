#!/usr/bin/env bats
# `riverpup migrate` (worktrees_core::wtmigrate): copies a Worktrees install
# into Riverpup. Worktrees keeps every file; the MCP entries move through
# fake `claude`, `codex` and `pi` commands that edit their own files, the way
# the real ones do, and record the argv they were given.

load 'helpers/common'

setup() {
  common_setup
  fake_mcp_clis
}

# The app's folder, as hostenv computes it.
app_dir() {
  local id
  case "$1" in riverpup) id=com.riverpup.desktop ;; *) id="net.casadelvalle.$1" ;; esac
  if [ "$(uname -s)" = Darwin ]; then echo "$HOME/Library/Application Support/$id"
  else echo "$HOME/.config/$id"; fi
}

# claude, codex and pi `mcp add|remove`, each editing its own config and
# appending its argv to $HOME/<name>-argv.log.
fake_mcp_clis() {
  cat > "$SHIMS/claude" <<'PY'
#!/usr/bin/env python3
import json, os, sys
a = sys.argv[1:]
home = os.environ["HOME"]
open(os.path.join(home, "claude-argv.log"), "a").write(" ".join(a) + "\n")
p = os.path.join(home, ".claude.json")
try: d = json.load(open(p))
except Exception: d = {}
s = d.setdefault("mcpServers", {})
if a[:2] == ["mcp", "add"]:
    r = a[2:]
    if r[:2] == ["-s", "user"]: r = r[2:]
    i = r.index("--")
    if r[0] in s: sys.exit("already exists")
    s[r[0]] = {"type": "stdio", "command": r[i + 1], "args": r[i + 2:], "env": {}}
elif a[:2] == ["mcp", "remove"]:
    if a[2] not in s: sys.exit("no such server")
    del s[a[2]]
else: sys.exit(2)
json.dump(d, open(p, "w"))
PY
  cat > "$SHIMS/codex" <<'PY'
#!/usr/bin/env python3
import os, re, sys
a = sys.argv[1:]
home = os.environ["HOME"]
open(os.path.join(home, "codex-argv.log"), "a").write(" ".join(a) + "\n")
p = os.path.join(os.environ.get("CODEX_HOME", os.path.join(home, ".codex")), "config.toml")
text = open(p).read() if os.path.exists(p) else ""
def drop(t, name):
    return re.sub(r"(?ms)^\[mcp_servers\." + re.escape(name) + r"\]\n.*?(?=^\[|\Z)", "", t)
if a[:2] == ["mcp", "add"]:
    name, i = a[2], a.index("--")
    env = [a[j + 1] for j in range(2, i) if a[j] == "--env"]
    q = lambda s: '"' + s + '"'
    text += "\n[mcp_servers.%s]\ncommand = %s\nargs = [%s]\n" % (name, q(a[i + 1]), ", ".join(q(x) for x in a[i + 2:]))
    if env:
        text += "env = { %s }\n" % ", ".join("%s = %s" % (e.split("=", 1)[0], q(e.split("=", 1)[1])) for e in env)
elif a[:2] == ["mcp", "remove"]:
    text = drop(text, a[2])
else: sys.exit(2)
os.makedirs(os.path.dirname(p), exist_ok=True)
open(p, "w").write(text)
PY
  cat > "$SHIMS/pi" <<'PY'
#!/usr/bin/env python3
import json, os, sys
a = sys.argv[1:]
home = os.environ["HOME"]
open(os.path.join(home, "pi-argv.log"), "a").write(" ".join(a) + "\n")
p = os.path.join(os.environ.get("PI_CODING_AGENT_DIR", os.path.join(home, ".pi/agent")), "mcp.json")
try: d = json.load(open(p))
except Exception: d = {}
s = d.setdefault("mcpServers", {})
if a[:2] == ["mcp", "add"]:
    name, i = a[2], a.index("--")
    e = {"command": a[i + 1], "args": a[i + 2:]}
    for j in range(3, i):
        if a[j] == "--env": e.setdefault("env", {})[a[j + 1].split("=", 1)[0]] = a[j + 1].split("=", 1)[1]
        if a[j] == "--exposure": e["exposure"] = a[j + 1]
    s[name] = e
elif a[:2] == ["mcp", "remove"]:
    s.pop(a[2], None)
else: sys.exit(2)
os.makedirs(os.path.dirname(p), exist_ok=True)
json.dump(d, open(p, "w"))
PY
  chmod +x "$SHIMS/claude" "$SHIMS/codex" "$SHIMS/pi"
}

# A Worktrees install with a piece of everything the migration handles.
seed() {
  local app; app="$(app_dir worktrees)"
  mkdir -p "$HOME/.config/worktrees" "$HOME/.cache/worktrees/proj/feat/planning-20261201" \
    "$HOME/.local/share/worktrees/ideas" "$HOME/.local/share/worktrees/skills/s1" \
    "$HOME/.local/share/worktrees/profiles/work/skills" "$HOME/.local/share/worktrees/agent/x" \
    "$HOME/.local/state/worktrees/init-hints" "$HOME/.local/state/worktrees/pending" "$app" "$HOME/.claude"
  printf '{"version":1,"projects":[{"root":"%s","name":"proj"}]}\n' "$REPO" > "$HOME/.config/worktrees/projects.json"
  : > "$HOME/.config/worktrees/projects.json.lock"
  printf '{"version":1,"profiles":{"work":{"name":"Work","keychain_service":"Claude Code-credentials-0badc0de"}}}\n' \
    > "$HOME/.config/worktrees/profiles.json"
  echo plan > "$HOME/.cache/worktrees/proj/feat/planning-20261201/task_plan.md"
  echo log > "$HOME/.cache/worktrees/serve.log"
  echo idea > "$HOME/.local/share/worktrees/ideas/old.md"
  echo skill > "$HOME/.local/share/worktrees/skills/s1/SKILL.md"
  ln -s "$HOME/.local/share/worktrees/skills/s1" "$HOME/.local/share/worktrees/profiles/work/skills/s1"
  echo regenerated > "$HOME/.local/share/worktrees/agent/x/rules.md"
  echo seen > "$HOME/.local/state/worktrees/init-hints/abc"
  echo x > "$HOME/.local/state/worktrees/pending/x"
  printf 'KEY' > "$app/server-identity.key"; chmod 600 "$app/server-identity.key"
  printf '{"devices":[]}' > "$app/devices.json"; chmod 600 "$app/devices.json"
  printf '{"port":1}' > "$app/serve.json"
  printf '{"mcpServers":{"worktrees":{"type":"stdio","command":"/opt/wt/bin/worktrees","args":["mcp","--mutations"],"env":{}}}}' > "$HOME/.claude.json"
  mkdir -p "$HOME/.codex" "$HOME/.pi/agent"
  printf '[mcp_servers.worktrees]\ncommand = "/opt/wt/bin/worktrees"\nargs = ["mcp", "--mutations"]\nenv = { WORKTREES_MCP_PROVIDER = "codex" }\n' > "$HOME/.codex/config.toml"
  printf '{"mcpServers":{"worktrees":{"command":"/opt/wt/bin/worktrees","args":["mcp"],"env":{"WORKTREES_MCP_PROVIDER":"pi"},"exposure":"direct"}}}' > "$HOME/.pi/agent/mcp.json"
  printf '{"permissions":{"allow":["mcp__worktrees__list_places"]}}' > "$HOME/.claude/settings.json"
  printf 'export WORKTREES_PREFIX=wt\n' > "$HOME/.zshrc"
}

# Every path, mode and byte under HOME but the fakes' logs.
home_tree() {
  (cd "$HOME" && find . -not -name '*-argv.log' -print0 | sort -z | xargs -0 ls -ldn | awk '{print substr($1, 1, 10), $NF}'
   find . -type f -not -name '*-argv.log' -print0 | sort -z | xargs -0 cksum)
}

# Worktrees' own files: its four folders and its app folder.
worktrees_tree() {
  local app; app="$(app_dir worktrees)"
  (cd "$HOME" && find .config/worktrees .cache/worktrees .local/share/worktrees .local/state/worktrees "$app" -print0 \
     | sort -z | xargs -0 ls -ldn | awk '{print substr($1, 1, 10), $NF}'
   find .config/worktrees .cache/worktrees .local/share/worktrees .local/state/worktrees "$app" -type f -print0 \
     | sort -z | xargs -0 cksum)
}

@test "migrate with no Worktrees install says so and writes nothing" {
  run_wt -C "$BATS_TEST_TMPDIR" migrate
  [ "$status" -eq 0 ]
  grep -qF "No Worktrees install was found" <<<"$output"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 0 ]
  [ ! -e "$HOME/.config/riverpup/migrated-from-worktrees.json" ]
}

@test "a dry run changes nothing and says what it would do" {
  seed
  local before; before="$(home_tree)"
  run_wt -C "$BATS_TEST_TMPDIR" migrate
  [ "$status" -eq 0 ]
  grep -qF "A dry run: nothing was changed" <<<"$output"
  grep -qF "will be replaced through its own" <<<"$output"
  grep -qF "permissions.allow[0]  mcp__worktrees__list_places" <<<"$output"
  grep -qF ".zshrc:1  WORKTREES_PREFIX" <<<"$output"
  grep -qF "each profile's Claude login: sign in again in Riverpup (work)" <<<"$output"
  grep -qF "Claude Code-credentials-0badc0de" <<<"$output"
  [ "$(home_tree)" = "$before" ]
  [ ! -e "$HOME/claude-argv.log" ]
  [ ! -e "$HOME/codex-argv.log" ]
  [ ! -e "$HOME/pi-argv.log" ]
}

@test "--apply copies, replaces the MCP servers through each CLI, and leaves Worktrees as it was" {
  seed
  local before app; before="$(worktrees_tree)"; app="$(app_dir riverpup)"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 0 ]
  # the files, with their modes, and links pointing into Riverpup's folders
  [ -f "$HOME/.config/riverpup/projects.json" ]
  [ ! -e "$HOME/.config/riverpup/projects.json.lock" ]
  grep -qF '"Work"' "$HOME/.config/riverpup/profiles.json"
  ! grep -qF keychain_service "$HOME/.config/riverpup/profiles.json" || false
  [ -f "$HOME/.cache/riverpup/proj/feat/planning-20261201/task_plan.md" ]
  [ ! -e "$HOME/.cache/riverpup/serve.log" ]
  [ -f "$HOME/.local/share/riverpup/ideas/old.md" ]
  [ "$(readlink "$HOME/.local/share/riverpup/profiles/work/skills/s1")" = "$HOME/.local/share/riverpup/skills/s1" ]
  [ ! -e "$HOME/.local/share/riverpup/agent" ]
  [ -f "$HOME/.local/state/riverpup/init-hints/abc" ]
  [ ! -e "$HOME/.local/state/riverpup/pending" ]
  [ "$(cat "$app/server-identity.key")" = KEY ]
  [ "$(python3 -c 'import os,sys; print(oct(os.stat(sys.argv[1]).st_mode & 0o777))' "$app/server-identity.key")" = 0o600 ]
  [ ! -e "$app/serve.json" ]
  # the MCP servers: riverpup added, then worktrees removed, by each CLI
  python3 -c 'import json,sys; s=json.load(open(sys.argv[1]))["mcpServers"]; assert "worktrees" not in s and s["riverpup"]["args"]==["mcp","--mutations"], s' "$HOME/.claude.json"
  grep -qx "mcp add -s user riverpup -- .*/riverpup mcp --mutations" "$HOME/claude-argv.log"
  grep -qx "mcp remove worktrees -s user" "$HOME/claude-argv.log"
  grep -qF '[mcp_servers.riverpup]' "$HOME/.codex/config.toml"
  ! grep -qF '[mcp_servers.worktrees]' "$HOME/.codex/config.toml" || false
  grep -qF 'RIVERPUP_MCP_PROVIDER = "codex"' "$HOME/.codex/config.toml"
  python3 -c 'import json,sys; s=json.load(open(sys.argv[1]))["mcpServers"]; assert "worktrees" not in s and s["riverpup"]["args"]==["mcp"] and s["riverpup"]["exposure"]=="direct", s' "$HOME/.pi/agent/mcp.json"
  # Worktrees' own files are exactly as they were
  [ "$(worktrees_tree)" = "$before" ]

  # A second run copies nothing, calls no CLI and changes no byte.
  local again; again="$(home_tree)"
  local calls; calls="$(cat "$HOME"/*-argv.log | wc -l)"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 0 ]
  grep -qF "config ~/.config/worktrees → ~/.config/riverpup: 0 copied, 0 updated" <<<"$output"
  [ "$(home_tree)" = "$again" ]
  [ "$(cat "$HOME"/*-argv.log | wc -l)" = "$calls" ]

  # Riverpup's own later change is kept and named, and is no failure.
  printf 'mine = 1\n' > "$HOME/.local/share/riverpup/ideas/old.md"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 0 ]
  grep -qF "data/ideas/old.md: changed in Riverpup" <<<"$output"
  ! grep -qF "some of it was not done" <<<"$output" || false
  [ "$(cat "$HOME/.local/share/riverpup/ideas/old.md")" = "mine = 1" ]
}

@test "a hand-extended MCP entry is left alone and named, and a Riverpup file of its own is kept" {
  seed
  printf '{"mcpServers":{"worktrees":{"type":"stdio","command":"/opt/wt/bin/worktrees","args":["mcp"],"env":{"TOKEN":"t"},"timeout":5}}}' > "$HOME/.claude.json"
  mkdir -p "$HOME/.config/riverpup"
  printf '{"version":1,"projects":[]}\n' > "$HOME/.config/riverpup/projects.json"
  local cj; cj="$(cat "$HOME/.claude.json")"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 1 ]
  grep -qF "left alone: hand-extended, with timeout, env.TOKEN" <<<"$output"
  grep -qF "config/projects.json: Riverpup's copy differs" <<<"$output"
  [ "$(cat "$HOME/.claude.json")" = "$cj" ]
  ! grep -qF "mcp add" "$HOME/claude-argv.log" 2>/dev/null || false
  [ "$(cat "$HOME/.config/riverpup/projects.json")" = '{"version":1,"projects":[]}' ]
  # --overwrite takes Worktrees' copy, but never of the audit log Riverpup wrote
  printf 'theirs\n' > "$(app_dir worktrees)/audit.jsonl"
  printf 'mine\n' > "$(app_dir riverpup)/audit.jsonl"
  printf '{"devices":[],"mine":1}' > "$(app_dir riverpup)/devices.json"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply --overwrite
  grep -qF '"name":"proj"' "$HOME/.config/riverpup/projects.json"
  [ "$(cat "$(app_dir riverpup)/audit.jsonl")" = mine ]
  grep -qF "Riverpup keeps its own audit log" <<<"$output"
  grep -qF "Riverpup turns them off when it starts" <<<"$output"
}

# A process whose command line is `<dir>/worktrees serve`, running for this
# HOME. It is a program built here: macOS hides a platform binary's
# environment (a link to /bin/bash), and the check reads the process's HOME.
start_fake_worktrees_serve() {
  mkdir -p "$BATS_TEST_TMPDIR/wt"
  printf '#include <unistd.h>\nint main(void) { sleep(60); return 0; }\n' > "$BATS_TEST_TMPDIR/wt/fake.c"
  cc -o "$BATS_TEST_TMPDIR/wt/worktrees" "$BATS_TEST_TMPDIR/wt/fake.c"
  "$BATS_TEST_TMPDIR/wt/worktrees" serve 3>&- &
  FAKE_SERVE=$!
  local i
  for i in 1 2 3 4 5 6 7 8 9 10; do
    # /bin/ps: the suite's PATH has a fake `ps` (helpers/common.bash)
    /bin/ps -o command= -p "$FAKE_SERVE" | grep -q "worktrees serve" && return 0
    sleep 0.2
  done
  return 1
}

stop_fake_worktrees_serve() {
  kill "$FAKE_SERVE" 2>/dev/null || true
}

@test "--apply is refused while a Worktrees serve runs for this account, and changes nothing" {
  seed
  start_fake_worktrees_serve
  local before; before="$(home_tree)"
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  stop_fake_worktrees_serve
  [ "$status" -eq 1 ]
  grep -qF "Worktrees is running: a Worktrees serve (pid $FAKE_SERVE)" <<<"$output"
  grep -qF "Nothing was changed" <<<"$output"
  [ "$(home_tree)" = "$before" ]
}

@test "riverpup serve refuses to start beside a Worktrees serve on the same tmux server" {
  start_fake_worktrees_serve
  # Bounded: a serve that is not refused would run until killed.
  "$WT_BIN" serve --config-dir "$BATS_TEST_TMPDIR/cfg" > "$BATS_TEST_TMPDIR/serve.out" 2>&1 3>&- &
  local sp=$! i rc
  for i in $(seq 1 100); do kill -0 "$sp" 2>/dev/null || break; sleep 0.1; done
  if kill -0 "$sp" 2>/dev/null; then kill "$sp"; wait "$sp" || true; stop_fake_worktrees_serve; echo "serve was not refused"; false; fi
  wait "$sp" && rc=0 || rc=$?
  stop_fake_worktrees_serve
  [ "$rc" -eq 1 ]
  grep -qF "a Worktrees serve (pid $FAKE_SERVE) is running on the same tmux server" "$BATS_TEST_TMPDIR/serve.out"
  # One sentence, not a source line's indentation in the middle of it.
  ! grep -qE '[^ ]   +[^ ]' "$BATS_TEST_TMPDIR/serve.out" || false
  [ ! -e "$BATS_TEST_TMPDIR/cfg/serve.json" ]
}

@test "riverpup serve starts beside a Worktrees serve on ANOTHER tmux server" {
  start_fake_worktrees_serve
  TMUX_TMPDIR="$BATS_TEST_TMPDIR/othertmux" "$WT_BIN" serve --config-dir "$BATS_TEST_TMPDIR/cfg" > "$BATS_TEST_TMPDIR/serve.out" 2>&1 3>&- &
  local sp=$! i
  for i in $(seq 1 100); do [ -s "$BATS_TEST_TMPDIR/cfg/serve.json" ] && break; kill -0 "$sp" 2>/dev/null || break; sleep 0.1; done
  local up=0; [ -s "$BATS_TEST_TMPDIR/cfg/serve.json" ] && up=1
  kill "$sp" 2>/dev/null; wait "$sp" || true
  stop_fake_worktrees_serve
  cat "$BATS_TEST_TMPDIR/serve.out"
  [ "$up" -eq 1 ]
}

@test "the developer staging agent is unloaded and disabled under --apply, its plist only named" {
  [ "$(uname -s)" = Darwin ] || skip "launchd is macOS's"
  seed
  mkdir -p "$HOME/Library/LaunchAgents"
  echo plist > "$HOME/Library/LaunchAgents/net.casadelvalle.worktrees.staging.plist"
  # A fake launchctl, first on PATH: the real one would act on this user's
  # session, whatever HOME says.
  printf '#!/bin/sh\necho "$*" >> "$HOME/launchctl-argv.log"\nexit 0\n' > "$SHIMS/launchctl"
  chmod +x "$SHIMS/launchctl"
  run_wt -C "$BATS_TEST_TMPDIR" migrate
  [ "$status" -eq 0 ]
  grep -qF "net.casadelvalle.worktrees.staging (~/Library/LaunchAgents/net.casadelvalle.worktrees.staging.plist): loaded; --apply unloads and disables it" <<<"$output"
  [ "$(cat "$HOME/launchctl-argv.log")" = "print gui/$(id -u)/net.casadelvalle.worktrees.staging" ]
  run_wt -C "$BATS_TEST_TMPDIR" migrate --apply
  [ "$status" -eq 0 ]
  grep -qF "unloaded, disabled" <<<"$output"
  grep -qx "bootout gui/$(id -u)/net.casadelvalle.worktrees.staging" "$HOME/launchctl-argv.log"
  grep -qx "disable gui/$(id -u)/net.casadelvalle.worktrees.staging" "$HOME/launchctl-argv.log"
  [ -f "$HOME/Library/LaunchAgents/net.casadelvalle.worktrees.staging.plist" ]
  grep -qF "~/Library/LaunchAgents/net.casadelvalle.worktrees.staging.plist" <<<"$(sed -n '/Once you no longer need Worktrees/,$p' <<<"$output")"
}
