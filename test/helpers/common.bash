# Shared test harness. Every test gets: isolated HOME/git config, a throwaway
# repo + bare "origin" (so fetch/track DWIM works offline), a fake tmux PATH
# shim (assertable via $TMUX_LOG + $TMUX_STATE), and fake AI/package-manager
# commands. RUN_BASH picks the bash the CLI runs under (CI sets /bin/bash on
# macOS = real 3.2).

# Default: bin/worktrees (the shim → the Rust binary). Override WT_BIN to gate a
# different engine, e.g. WT_BIN=.../bin/worktrees.bash for the legacy bash CLI.
WT_BIN="${WT_BIN:-$BATS_TEST_DIRNAME/../bin/worktrees}"

common_setup() {
  # The suite sets the old spellings (WORKTREES_*), which is how it covers
  # their fallback (envname.rs). A RIVERPUP_* one from the caller's shell
  # would outrank every one of them, so none comes in.
  local v
  for v in $(compgen -e | grep '^RIVERPUP_' || true); do unset "$v"; done
  export HOME="$BATS_TEST_TMPDIR/home"; mkdir -p "$HOME"
  export GIT_CONFIG_NOSYSTEM=1 GIT_TERMINAL_PROMPT=0
  git config --global user.email t@t
  git config --global user.name t
  git config --global init.defaultBranch main
  git config --global protocol.file.allow always

  export SHIMS="$BATS_TEST_TMPDIR/shims"; mkdir -p "$SHIMS"
  export PATH="$SHIMS:$PATH"
  export TMUX_LOG="$BATS_TEST_TMPDIR/tmux.log" TMUX_STATE="$BATS_TEST_TMPDIR/tmux-state"
  mkdir -p "$TMUX_STATE"; : > "$TMUX_LOG"
  install_fake_tmux
  install_fake_ps
  install_fake_cmd fake-ai
  install_fake_cmd pnpm; install_fake_cmd npm; install_fake_cmd yarn; install_fake_cmd bun
  # Fake docker ALWAYS, not just in the [compose] tests: `rm` in a repo with a
  # [compose] section shells out to `docker compose ... down -v`, and a suite
  # that reaches the developer's real daemon is a suite that can delete their
  # volumes. Argv lands in $BATS_TEST_TMPDIR/docker.log.
  install_fake_cmd docker
  # Fake rsync ALWAYS, for docker's reason and then some: `worktrees sync` shells
  # out to `rsync -a --delete`, and a suite that reaches the real binary is a
  # suite that can mirror-delete the developer's own files. Argv lands in
  # $BATS_TEST_TMPDIR/rsync.log. WORKTREES_RSYNC pins it, because the PATH shim
  # is NOT enough on its own: /opt/homebrew/bin/rsync exists on a developer's Mac
  # and reports v3, and sync.rs::find_rsync prefers a v3 candidate outright.
  install_fake_cmd rsync
  export WORKTREES_RSYNC="$SHIMS/rsync"
  unset TMUX                      # don't inherit the developer's real tmux
  export BATS_TEST_TIMEOUT=120    # no single test may hang the suite (CI backstop)
  export WORKTREES_AI_CMD="fake-ai"
  # The launch-time plan-usage gate (`quota`) must never run a REAL probe here.
  # Claude's reader shells out to /usr/bin/security — an absolute path, so the
  # PATH shims cannot intercept it — and then curl to api.anthropic.com, which
  # would put the developer's own keychain and network on the path of every
  # `new` in this suite. `off` means the harnesses report no windows at all,
  # which is the fail-open answer; the tests that exercise the gate point this
  # at a fixture instead (test/quota.bats).
  export WORKTREES_USAGE_PROBE=off
  export WORKTREES_CODEX_APPSERVER=0   # the suite's fake Codex has no app-server
  export WORKTREES_LAUNCH_WAIT_MS=0   # no real agent here: never wait for a rollout
  # The launch guard's memory reading (guard.rs) for the same reason: a busy
  # developer machine must not refuse the suite's launches. `off` reads
  # nothing, which also leaves the RAM-derived agent cap off; test/guard.bats
  # points it at a fixture.
  export WORKTREES_GUARD_PROBE=off
  # The slots' machine-sized default (slots.rs) for the same reason: a test's
  # capacity must not depend on the runner's cores and memory. `off` is the
  # built-in default (2); test/slots.bats points it at a fixture.
  export WORKTREES_SLOTS_PROBE=off
  # XDG_STATE_HOME for the same reason as XDG_CONFIG_HOME: `init`'s once-only
  # hint marker lives under it, and a developer who exports it would have the
  # suite writing into (and reading back) their real state dir between runs.
  # XDG_DATA_HOME and WORKTREES_PROFILE join them for AI profiles (profile.rs):
  # the data dir is where a profile's materialized claude config lives, and
  # WORKTREES_PROFILE is the top rung of the profile resolution chain — read on
  # every `ls` snapshot. An exported XDG_DATA_HOME (common on Linux and in
  # dotfile setups) would put the suite in the developer's real ~/.local/share.
  # WORKTREES_SYNC_HUB and CLAUDE_PROJECTS join the list for `sync`: the first is
  # the env rung of hub resolution (an exported one would aim the suite at the
  # developer's real SSD), the second is where the sessions ferry reads from.
  # WORKTREES_STATUS_NOW joins the list for `status`: it is that command's clock
  # override (ops::cmd_status), so a value left exported by status.bats — or by a
  # developer debugging one case — would age every OTHER test's freshly made
  # commit past STALE_SECS and turn "active" into "cold" suite-wide.
  # CLAUDE_PROJECT_DIR and WORKTREES_MCP_PROVIDER decide which directory
  # `worktrees mcp` pins itself to — and so which repo's git dir a `report`
  # writes into. Run from inside a Claude session, the first is the REAL repo;
  # inherited, it would aim every mcp test at the developer's checkout rather
  # than $REPO. CODEX_HOME is where rollouts are read from (activity).
  unset WORKTREES_CLAUDE_CMD WORKTREES_AI_RESUME_ARG WORKTREES_PREFIX WORKTREES_NO_PROMPT XDG_CONFIG_HOME XDG_STATE_HOME XDG_DATA_HOME WORKTREES_PROFILE WORKTREES_SYNC_HUB WORKTREES_SYNC_VOLUMES CLAUDE_PROJECTS WORKTREES_STATUS_NOW CLAUDE_PROJECT_DIR WORKTREES_MCP_PROVIDER CODEX_HOME KIMI_CODE_HOME WORKTREES_KIMI_BIN WORKTREES_KIMI_MCP WORKTREES_KIMI_OPENER_WAIT_MS WORKTREES_IDEAS_DIR WORKTREES_WORKSPACES_DIR WORKTREES_WORKSPACE_CHAT CLAUDE_CONFIG_DIR || true

  # Per-launch agent guidance (guidance.rs) adds `--plugin-dir` / `--skill` /
  # `-c developer_instructions` to every claude, pi and codex launch in a
  # managed repo — i.e. every lane. The launch-line tests pin OTHER flags
  # exactly, so the suite runs with it off; test/guidance.bats turns it on.
  export WORKTREES_AGENT_GUIDANCE=off

  make_repo
}

make_repo() {   # $REPO with one commit pushed to bare $ORIGIN
  ORIGIN="$BATS_TEST_TMPDIR/origin.git"; REPO="$BATS_TEST_TMPDIR/repo"
  git init -q --bare "$ORIGIN"
  git init -q "$REPO"
  ( cd "$REPO" && echo hi > README.md && git add -A && git commit -qm init \
      && git remote add origin "$ORIGIN" && git push -qu origin main )
  # Physical path: the CLI realpath-normalizes everything (pwd -P), so state
  # files / output carry /private/var/... while bats' $TMPDIR says /var/....
  # Keep $REPO physical so assertions compare like with like. The symlinked
  # (logical) form is preserved for the symlink regression test in misc.bats.
  # shellcheck disable=SC2034  # consumed by misc.bats (symlink regression test)
  REPO_LOGICAL="$REPO"
  REPO="$(cd "$REPO" && pwd -P)"
  # Ordinary launch tests model an already-onboarded Codex. The dedicated
  # trust suite overrides CODEX_HOME with its own untrusted configuration.
  codex_trusts_repo
}

# A Codex that has been told to trust $REPO, which its launch preflight reads
# (`codextrust`): appended to the config Codex reads — `$CODEX_HOME` when a
# test moved it. A Codex launch test that is not ABOUT trust models this, or
# its launch is refused (exit 5) before it starts.
codex_trusts_repo() {
  local home="${CODEX_HOME:-$HOME/.codex}"
  mkdir -p "$home"
  printf '\n[projects."%s"]\ntrust_level = "trusted"\n' "$REPO" >> "$home/config.toml"
}

# .worktrees.toml (the COMMITTED project config) at the repo root. Lines are
# passed verbatim, like write_config in misc.bats — these tests assert on the
# tool's reaction to hostile/awkward configs, so the text must stay literal.
write_project_config() { printf '%s\n' "$@" > "$REPO/.worktrees.toml"; }

# A repo whose credentials are gitignored (the shape [[file]] exists for): the
# ignore rules are COMMITTED so worktree checkouts inherit them, and the secret
# itself lives only in main.
make_secret_repo() {
  printf '%s\n' "$@" > "$REPO/.gitignore"
  ( cd "$REPO" && git add -A && git commit -qm gitignore && git push -q origin main )
}

make_remote_branch() {   # branch that exists ONLY on origin → exercises fetch+track
  git -C "$REPO" push -q origin "main:refs/heads/$1"
  git -C "$REPO" update-ref -d "refs/remotes/origin/$1" 2>/dev/null || true
}
make_local_branch() { git -C "$REPO" branch "$1"; }
make_dirty()        { echo dirty >> "$1/README.md"; }
add_lockfile()      { ( cd "$REPO" && touch "${1:-pnpm-lock.yaml}" && git add -A && git commit -qm lockfile && git push -q origin main ); }

# Run the CLI from inside $REPO (or -C <dir>) under $RUN_BASH. stdin </dev/null
# so prompts fail fast; tests that answer prompts pipe explicitly.
run_wt() {
  local d="$REPO"
  if [ "${1:-}" = -C ]; then d="$2"; shift 2; fi
  run bash -c 'cd "$1" && shift && exec "${RUN_BASH:-bash}" "$@"' _ "$d" "$WT_BIN" "$@" < /dev/null
}

# Same, on a real pty, as a person typing in a terminal. The default run_wt has
# stdin from /dev/null: an agent's Bash tool. BSD and util-linux `script`
# disagree on argv, hence the two spellings.
run_wt_tty() {
  if [ "$(uname)" = Darwin ]; then
    run bash -c 'cd "$1" && shift && exec script -q /dev/null "$@"' _ "$REPO" "$WT_BIN" "$@" < /dev/null
  else
    run bash -c 'cd "$1" && shift && exec script -qec "$(printf "%q " "$@")" /dev/null' _ "$REPO" "$WT_BIN" "$@" < /dev/null
  fi
}

# Same but with stdin from a heredoc/pipe for confirmation prompts: wt_answer "y" rm foo
wt_answer() {
  local ans="$1"; shift
  local d="$REPO"
  if [ "${1:-}" = -C ]; then d="$2"; shift 2; fi
  run bash -c 'a="$1"; d="$2"; shift 2; cd "$d" && printf "%s\n" "$a" | "${RUN_BASH:-bash}" "$@"' _ "$ans" "$d" "$WT_BIN" "$@"
}

install_fake_cmd() {   # logs argv to $BATS_TEST_TMPDIR/<name>.log, exits 0
  cat > "$SHIMS/$1" <<EOF
#!/usr/bin/env bash
echo "\$@" >> "$BATS_TEST_TMPDIR/$1.log"
exit 0
EOF
  chmod +x "$SHIMS/$1"
}

# Fake tmux: appends argv to $TMUX_LOG; session registry = files in $TMUX_STATE.
# Covers exactly the tmux surface bin/worktrees uses. list-panes emits one row
# per session: name<TAB>cwd<TAB>cmd<TAB>pid<TAB>tty, where cmd comes from an
# optional $TMUX_STATE/<session>.cmd file (tests write it to simulate a running
# AI) and tty is /dev/tty-<session>.
#
# GLOBAL options (`-N`, `-u`, `-L <name>`, `-S <path>`, `-f <file>`) come before
# the subcommand. They are consumed first and kept OUT of $TMUX_LOG, so its
# lines stay `tmux <subcommand> …`; each call's globals are logged apart, to
# $TMUX_LOG.globals, as `<globals>|<subcommand>`. `-V` answers
# `tmux $FAKE_TMUX_VERSION` (default 3.7c, which has `-N`).
install_fake_tmux() {
  cat > "$SHIMS/tmux" <<'EOF'
#!/usr/bin/env bash
globals=()
while [ $# -gt 0 ]; do
  case "$1" in
    -N|-u|-2|-l|-v) globals+=("$1"); shift ;;
    -L|-S|-f) globals+=("$1" "$2"); shift 2 ;;
    *) break ;;
  esac
done
if [ "${1:-}" = -V ]; then
  echo "tmux -V" >> "$TMUX_LOG"
  echo "tmux ${FAKE_TMUX_VERSION:-3.7c}"
  exit 0
fi
echo "${globals[*]}|${1:-}" >> "$TMUX_LOG.globals"
# `copy-mode -q -t <pane> ;` heads every write into an agent's pane
# (tmux::leave_mode — a pane scrolled back in the app would eat the input):
# log it as a call of its own, then handle the rest as if invoked alone.
if [ "${1:-}" = copy-mode ] && [ "${2:-}" = -q ] && [ "${5:-}" = ";" ]; then
  echo "tmux $1 $2 $3 $4" >> "$TMUX_LOG"
  shift 5
  exec "$0" ${globals[@]+"${globals[@]}"} "$@"
fi
echo "tmux $*" >> "$TMUX_LOG"
all="$*"
sub="${1:-}"; shift || true
target=""; session=""; cwd=""; fmt=""; positional=()
while [ $# -gt 0 ]; do
  case "$1" in
    -t) target="$2"; shift 2 ;;
    -s) session="$2"; shift 2 ;;
    -c) cwd="$2"; shift 2 ;;
    -d|-h|-P) shift ;;
    -F) fmt="$2"; shift 2 ;;
    -L|-f) shift 2 ;;
    *) positional+=("$1"); shift ;;
  esac
done
target="${target#=}"   # exact-match prefix used by kill-session -t "=name"
# A planted session's screen is $TMUX_STATE/<session>.screen; a `%N` pane
# target resolves through $TMUX_STATE/.pane-%N (a file holding the session).
screen_of() {
  local t="${1%:}"
  case "$t" in %*) t="$(cat "$TMUX_STATE/.pane-$t" 2>/dev/null || true)" ;; esac
  [ -n "$t" ] && [ -f "$TMUX_STATE/$t.screen" ] && cat "$TMUX_STATE/$t.screen"
  return 0
}
case "$sub" in
  has-session)   [ -f "$TMUX_STATE/$target" ] ;;
  list-sessions)
    found=1
    for f in "$TMUX_STATE"/*; do
      [ -f "$f" ] || continue
      case "$f" in *.cmd|*.screen|*/.last) continue ;; esac
      basename "$f"; found=0
    done
    exit $found ;;
  new-session)
    # Opt-in (test/guard.bats): a slow server, and a session that reads as an
    # agent in list-panes the moment it exists — what the live-agent cap counts.
    [ -n "${FAKE_TMUX_NEW_DELAY:-}" ] && sleep "$FAKE_TMUX_NEW_DELAY"
    [ -n "${FAKE_TMUX_NEW_CMD:-}" ] && printf '%s' "$FAKE_TMUX_NEW_CMD" > "$TMUX_STATE/$session.cmd"
    printf 'cwd=%s\ncmd0=%s\n' "$cwd" "${positional[0]:-}" > "$TMUX_STATE/$session"
    printf '%s' "$session" > "$TMUX_STATE/.last"
    echo "%0" ;;
  split-window)
    last="$(cat "$TMUX_STATE/.last" 2>/dev/null || true)"
    [ -n "$last" ] && echo "cmd1=${positional[0]:-}" >> "$TMUX_STATE/$last" ;;
  select-pane|attach|attach-session|switch-client) : ;;
  kill-session)
    # A pane given a real pid (`pane_pid=`) is hung up, as tmux does.
    pp="$(sed -n 's/^pane_pid=//p' "$TMUX_STATE/$target" 2>/dev/null | head -n1)"
    [ -z "$pp" ] || kill -HUP "$pp" 2>/dev/null || true
    rm -f "$TMUX_STATE/$target" 2>/dev/null; : ;;
  rename-session)
    # Refused, as tmux refuses it, when the session is missing or the new
    # name is taken. A session's .cmd/.screen fixtures move with it.
    new="${positional[0]:-}"
    { [ -n "$new" ] && [ -f "$TMUX_STATE/$target" ] && [ ! -f "$TMUX_STATE/$new" ]; } || exit 1
    mv "$TMUX_STATE/$target" "$TMUX_STATE/$new"
    for x in cmd screen; do
      [ ! -f "$TMUX_STATE/$target.$x" ] || mv "$TMUX_STATE/$target.$x" "$TMUX_STATE/$new.$x"
    done ;;
  display-message)
    # The codex pane sample (activity::codex_panes): one chained call per
    # target, `@@ 0 @@`, the pane's command, then its screen. One target only.
    # `#{session_name}` answers $FAKE_TMUX_OWN: the session the caller runs in
    # (review::own_session).
    case "$all" in
      *"#{session_name}"*) [ -n "${FAKE_TMUX_OWN:-}" ] && echo "$FAKE_TMUX_OWN" ;;
      *"@@ 0 @@"*capture-pane*)
        t="${target%:}"
        echo "@@ 0 @@"
        if [ -f "$TMUX_STATE/$t.cmd" ]; then cat "$TMUX_STATE/$t.cmd"; echo; else echo bash; fi
        screen_of "$t" ;;
      *"#{pane_current_command}"*capture-pane*)
        # One pane, unchained (activity::capture_target): its command, then
        # its screen. A missing session fails, as tmux's own does.
        t="${target%:}"
        case "$t" in %*) t="$(cat "$TMUX_STATE/.pane-$t" 2>/dev/null || true)" ;; esac
        if [ -z "$t" ] || [ ! -f "$TMUX_STATE/$t" ]; then exit 1; fi
        if [ -f "$TMUX_STATE/$t.cmd" ]; then cat "$TMUX_STATE/$t.cmd"; echo; else echo bash; fi
        screen_of "$t" ;;
    esac ;;
  capture-pane) screen_of "$target" ;;
  send-keys)
    # Opt-in send confirmation fixture: the composer clears only after Enter.
    if [ "${positional[0]:-}" = Enter ] && [ -f "$TMUX_STATE/.after-enter" ]; then
      t="$(cat "$TMUX_STATE/.pane-$target" 2>/dev/null || true)"
      [ -z "$t" ] || cp "$TMUX_STATE/.after-enter" "$TMUX_STATE/$t.screen"
    fi ;;
  list-panes)
    # `-t <session>` with a pane-id format (tmux::agent_pane): that session's
    # one pane, as `%0<TAB>path<TAB>command`.
    if [ -n "$target" ] && [ "${fmt#\#\{pane_id\}}" != "$fmt" ]; then
      [ -f "$TMUX_STATE/$target" ] || exit 1
      c="$(sed -n 's/^cwd=//p' "$TMUX_STATE/$target" | head -n1)"
      cmd="bash"; [ -f "$TMUX_STATE/$target.cmd" ] && cmd="$(cat "$TMUX_STATE/$target.cmd")"
      printf '%%0\t%s\t%s\n' "$c" "$cmd"
      exit 0
    fi
    for f in "$TMUX_STATE"/*; do
      [ -f "$f" ] || continue
      case "$f" in *.cmd|*.screen|*/.last) continue ;; esac
      s="$(basename "$f")"
      c="$(sed -n 's/^cwd=//p' "$f" | head -n1)"
      cmd="bash"; [ -f "$TMUX_STATE/$s.cmd" ] && cmd="$(cat "$TMUX_STATE/$s.cmd")"
      # All five fields PaneList::fetch asks for. The tty is spelled the way
      # tmux spells it (`/dev/…`, which ps does not) and named after the
      # session, so a ps fixture can address a pane: `tty-<session>`.
      # The pane pid is one no system can have (above every pid_max), because
      # `leftovers` reads the REAL process table under it; a test that wants
      # a real tree under a pane writes `pane_pid=<pid>` into the session.
      pp="$(sed -n 's/^pane_pid=//p' "$f" | head -n1)"
      printf '%s\t%s\t%s\t%s\t%s\n' "$s" "$c" "$cmd" "${pp:-99999999}" "/dev/tty-$s"
    done ;;
  -V|*) : ;;
esac
EOF
  chmod +x "$SHIMS/tmux"
}

remove_fake_tmux() { rm -f "$SHIMS/tmux"; }

# Fake ps ALWAYS: the binary asks `ps` for each tty's foreground process when a
# `node` pane needs naming, and the developer's real process table must not
# answer for a fake tmux. Every call is logged to $BATS_TEST_TMPDIR/ps.log (so
# a test can assert there was NONE); the output is $BATS_TEST_TMPDIR/ps.out
# when a test writes one — `tty pid tpgid comm` rows, ps's own spelling.
install_fake_ps() {
  cat > "$SHIMS/ps" <<'EOF'
#!/usr/bin/env bash
echo "ps $*" >> "$BATS_TEST_TMPDIR/ps.log"
[ -f "$BATS_TEST_TMPDIR/ps.out" ] && cat "$BATS_TEST_TMPDIR/ps.out"
exit 0
EOF
  chmod +x "$SHIMS/ps"
}

# Make the named commands UNFINDABLE, portably. Removing a shim is NOT enough:
# $SHIMS is prepended to the real PATH, so `rm -f "$SHIMS/x"` just uncovers the
# developer's/runner's own x. For tmux that means a REAL server daemonizing with
# bats' FDs held open (the suite hangs forever); for docker it means a real
# `compose down -v` against a real daemon — and the test silently stops testing
# the missing-binary path. Build a PATH of symlinks to exactly the tools the CLI
# + harness need (the materialization and teardown paths shell out to git), plus
# every shim except the named ones.
install_path_without() {
  local hide=" $* " t p
  PRUNED_BIN="$BATS_TEST_TMPDIR/pruned-bin"; rm -rf "$PRUNED_BIN"; mkdir -p "$PRUNED_BIN"
  for t in bash sh git grep sed awk tr cut head tail sort date stat basename \
           dirname rm mv mkdir ln cat uname env mktemp; do
    case "$hide" in *" $t "*) continue ;; esac
    p="$(command -v "$t" 2>/dev/null)" || continue
    ln -sf "$p" "$PRUNED_BIN/$t"
  done
  for p in "$SHIMS"/*; do
    [ -f "$p" ] || continue
    t="$(basename "$p")"
    case "$hide" in *" $t "*) continue ;; esac
    ln -sf "$p" "$PRUNED_BIN/$t"
  done
  export PATH="$PRUNED_BIN"
}

install_no_tmux_path()   { install_path_without tmux; }
install_no_docker_path() { install_path_without docker; }

# Assertion sugar over the shim state.
tmux_session_exists() { [ -f "$TMUX_STATE/$1" ]; }
tmux_pane0_cmd()      { sed -n 's/^cmd0=//p' "$TMUX_STATE/$1" | head -n1; }
tmux_pane1_cmd()      { sed -n 's/^cmd1=//p' "$TMUX_STATE/$1" | head -n1; }
