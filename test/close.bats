#!/usr/bin/env bats
# Tests for `worktrees close` (cmd_close / close_one) — kill the tmux session,
# keep the worktree. The inverse of `open`.

load 'helpers/common'

setup() {
  common_setup
}

# Create a registered worktree (with a tmux session) and assert it worked.
mk_wt() {
  run_wt new "$@"
  [ "$status" -eq 0 ]
}

@test "close: kills the session exact-match; worktree, dir, and branch all stay" {
  mk_wt feat-x
  tmux_session_exists repo-feat-x

  run_wt close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-feat-x"* ]]
  [[ "$output" == *"worktree kept"* ]]
  grep -q "kill-session -t =repo-feat-x" "$TMUX_LOG"   # exact-match =target (prefix-match guard)
  ! tmux_session_exists repo-feat-x
  [ -d "$REPO/.worktrees/feat-x" ]
  run git -C "$REPO" worktree list
  [[ "$output" == *"feat-x"* ]]
  git -C "$REPO" show-ref --verify --quiet refs/heads/feat-x
}

@test "close: a lane whose agent runs only in its sidecar session closes the sidecar" {
  run_wt new feat-z --no-tmux
  printf 'cwd=%s\ncmd0=kimi\n' "$REPO/.worktrees/feat-z" > "$TMUX_STATE/repo-feat-z~agent~kimi"
  run_wt close feat-z
  [ "$status" -eq 0 ]
  grep -qF "closed Kimi tmux repo-feat-z~agent~kimi" <<<"$output"
  ! tmux_session_exists "repo-feat-z~agent~kimi" || false
  [ -d "$REPO/.worktrees/feat-z" ]
}

@test "close: no live session → friendly no-op, exit 0" {
  mk_wt feat-x
  run_wt close feat-x
  [ "$status" -eq 0 ]

  run_wt close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"nothing to close"* ]]
}

@test "close: resolves a branch name to its holder worktree" {
  mk_wt feat-x --name box
  tmux_session_exists repo-box

  run_wt close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"lives in worktree 'box'"* ]]
  ! tmux_session_exists repo-box
  [ -d "$REPO/.worktrees/box" ]
}

@test "close: 'main' closes the main checkout's session, checkout untouched" {
  # Simulate a live main session (the app opens these; session name = prefix-(main)).
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/repo-(main)"

  run_wt close main
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-(main)"* ]]
  [[ "$output" == *"checkout untouched"* ]]
  ! tmux_session_exists "repo-(main)"
  [ -f "$REPO/README.md" ]
  run git -C "$REPO" status --porcelain
  [ -z "$output" ]
}

@test "close: multiple names — both sessions closed, both worktrees stay" {
  mk_wt feat-a
  mk_wt feat-b

  run_wt close feat-a feat-b
  [ "$status" -eq 0 ]
  ! tmux_session_exists repo-feat-a
  ! tmux_session_exists repo-feat-b
  [ -d "$REPO/.worktrees/feat-a" ]
  [ -d "$REPO/.worktrees/feat-b" ]
}

@test "close: one bad name among good — good closed, exit 1" {
  mk_wt feat-a

  run_wt close feat-a nope
  [ "$status" -eq 1 ]
  [[ "$output" == *"closed tmux repo-feat-a"* ]]
  [[ "$output" == *"No worktree 'nope'"* ]]
}

@test "close: no args errors with exit 1" {
  run_wt close
  [ "$status" -eq 1 ]
  [[ "$output" == *"close needs"* ]]
}

@test "close: unknown flag errors with exit 1" {
  run_wt close --nope feat-x
  [ "$status" -eq 1 ]
  [[ "$output" == *"Unknown flag: --nope"* ]]
}

@test "close: -- ends the options, so a name spelled like a flag is a name" {
  run_wt close -- -y
  [ "$status" -eq 1 ]
  grep -qF "No worktree '-y'" <<<"$output"
}

@test "close: a worktree literally named 'main' wins over the main-checkout alias" {
  # regression: the alias used to short-circuit BEFORE the dir check and killed
  # the main checkout's session instead of the worktree's.
  mk_wt feat-y --name main
  tmux_session_exists repo-main
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/repo-(main)"   # live main-checkout session

  run_wt close main
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-main"* ]]
  ! tmux_session_exists repo-main
  tmux_session_exists "repo-(main)"          # checkout session untouched
  [ -d "$REPO/.worktrees/main" ]
}

@test "close: '(main)' always targets the main checkout even when .worktrees/main exists" {
  mk_wt feat-y --name main
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/repo-(main)"

  run_wt close '(main)'
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-(main)"* ]]
  ! tmux_session_exists "repo-(main)"
  tmux_session_exists repo-main              # the worktree's session untouched
}

@test "close: empty / '.' / '..' names are rejected like rm" {
  run_wt close ""
  [ "$status" -eq 1 ]
  [[ "$output" == *"Invalid worktree name"* ]]
  run_wt close .
  [ "$status" -eq 1 ]
  run_wt close ..
  [ "$status" -eq 1 ]
}

@test "close: no tmux → error exit 1" {
  mk_wt feat-x
  install_no_tmux_path

  run_wt close feat-x
  [ "$status" -eq 1 ]
  [[ "$output" == *"tmux not found"* ]]
}

@test "close: dotted slug maps '.'→'-' in the session name, dir keeps the dot" {
  mk_wt v1.2
  tmux_session_exists repo-v1-2

  run_wt close v1.2
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-v1-2"* ]]
  grep -q "kill-session -t =repo-v1-2" "$TMUX_LOG"
  ! tmux_session_exists repo-v1-2
  [ -d "$REPO/.worktrees/v1.2" ]
}

# An ADOPTED session is found by pane cwd alone, so it may be someone's personal
# session that merely has ONE pane here (or in a nested unrelated repo under this
# dir) — and tmux kills whole sessions, every window in them. So close names it
# and asks, exactly like `rm` does. A canonical-name close still asks nothing.
adopt_session() {   # $1 = slug, $2 = session name to adopt
  local phys; phys="$(cd "$REPO/.worktrees/$1" && pwd -P)"
  rm -f "$TMUX_STATE/repo-$1"
  printf 'cwd=%s\ncmd0=bash\n' "$phys" > "$TMUX_STATE/$2"
}

@test "close: an ADOPTED session is named, and answering 'n' spares it" {
  mk_wt feat-x
  adopt_session feat-x scratch-session

  wt_answer n close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"scratch-session"* ]]
  [[ "$output" == *"was not opened under this repo's name"* ]]
  [[ "$output" == *"kills the WHOLE session"* ]]
  [[ "$output" == *"Skipped feat-x"* ]]
  tmux_session_exists scratch-session               # still running
  ! grep -q "kill-session" "$TMUX_LOG"
  [ -d "$REPO/.worktrees/feat-x" ]
}

@test "close: an ADOPTED session dies on 'y' — and on -y without a prompt" {
  mk_wt feat-x
  adopt_session feat-x scratch-session

  wt_answer y close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux scratch-session"* ]]
  ! tmux_session_exists scratch-session
  [ -d "$REPO/.worktrees/feat-x" ]

  # -y is the app's/script's path: CaptureUi::confirm always answers no, so a
  # programmatic caller that means it must say so (same convention as `rm`).
  adopt_session feat-x other-session
  run_wt close -y feat-x                            # stdin is /dev/null here
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux other-session"* ]]
  [[ "$output" != *"Kill other-session?"* ]]
  ! tmux_session_exists other-session
}

@test "close: EOF on the adopted prompt declines — nothing is killed unasked" {
  # The app and any redirected caller land here. Declining must be the default.
  mk_wt feat-x
  adopt_session feat-x scratch-session

  run_wt close feat-x                               # stdin </dev/null
  [ "$status" -eq 0 ]
  [[ "$output" == *"Skipped feat-x"* ]]
  tmux_session_exists scratch-session
}

@test "close: a CANONICAL-name close is not a question — no prompt, no -y" {
  # The canonical name is one only this tool writes, so there is no doubt whose
  # session it is. stdin is /dev/null: a prompt here would decline and fail.
  mk_wt feat-x
  run_wt close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-feat-x"* ]]
  [[ "$output" != *"Kill"* ]]
  ! tmux_session_exists repo-feat-x

  # …and the same for the main checkout's own session
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/repo-(main)"
  run_wt close main
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed tmux repo-(main)"* ]]
  ! tmux_session_exists "repo-(main)"
}

@test "close: main does NOT kill a personal session adopted at the repo root without asking" {
  # The reported hazard: one pane cwd'd at the repo root (a personal session,
  # five windows) was killed outright by `worktrees close main`.
  printf 'cwd=%s\ncmd0=bash\n' "$REPO" > "$TMUX_STATE/my-personal-session"

  run_wt close main
  [ "$status" -eq 0 ]
  [[ "$output" == *"my-personal-session"* ]]
  [[ "$output" == *"Skipped (main)"* ]]
  tmux_session_exists my-personal-session
  ! grep -q "kill-session" "$TMUX_LOG"

  wt_answer y close main
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux my-personal-session"* ]]
  ! tmux_session_exists my-personal-session
}

# A caller that CANNOT answer (the app's CaptureUi; WORKTREES_NO_PROMPT=1 is the
# shell's way to say the same thing) has not declined — nobody was asked. Taking
# its forced "no" as success is what made the app's Close button a silent no-op,
# so those callers get exit 4 (diag::EXIT_NEEDS_CONFIRM) and re-run with -y once
# they have the word. A human answering "n" still exits 0: that is an answer.
@test "close: a caller that cannot answer gets exit 4, not a silent skip" {
  mk_wt feat-x
  adopt_session feat-x scratch-session
  export WORKTREES_NO_PROMPT=1

  run_wt close feat-x
  [ "$status" -eq 4 ]
  [[ "$output" == *"scratch-session"* ]]              # the session is NAMED
  [[ "$output" == *"kills the WHOLE session"* ]]
  [[ "$output" == *"confirm to kill it"* ]]
  [[ "$output" != *"Kill scratch-session?"* ]]        # never prompts — it can't
  tmux_session_exists scratch-session
  ! grep -q "kill-session" "$TMUX_LOG"

  # …and -y is the second click: same caller, now carrying consent.
  run_wt close -y feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux scratch-session"* ]]
  ! tmux_session_exists scratch-session
  [ -d "$REPO/.worktrees/feat-x" ]
}

@test "close: exit 4 is only for the adopted case — canonical and dormant stay 0" {
  mk_wt feat-x
  export WORKTREES_NO_PROMPT=1
  run_wt close feat-x           # canonical name: never a question
  [ "$status" -eq 0 ]
  ! tmux_session_exists repo-feat-x

  run_wt close feat-x           # nothing live
  [ "$status" -eq 0 ]
  [[ "$output" == *"nothing to close"* ]]
}

@test "close: a real failure outranks a needs-confirmation stop" {
  # Both in one run: 'nope' errors (1) and feat-x wants confirmation (4). The
  # caller must see the breakage, not the question.
  mk_wt feat-x
  adopt_session feat-x scratch-session
  export WORKTREES_NO_PROMPT=1

  run_wt close feat-x nope
  [ "$status" -eq 1 ]
  [[ "$output" == *"No worktree 'nope'"* ]]
  tmux_session_exists scratch-session
}

# ── --session: the confirmation is bound to the session it NAMED ─────────────
# The app asks in one call and answers in another, and its ctx-menu arm can sit
# on screen. In that gap the named session can exit and another can adopt the
# place by pane cwd — so `-y` alone would authorize a kill of something the user
# was never shown. `--session <name>` is the answer's subject; core kills that
# session or nothing.
@test "close: -y --session refuses when a DIFFERENT session took the place" {
  mk_wt feat-x
  adopt_session feat-x scratch-A
  export WORKTREES_NO_PROMPT=1

  # The app's first call: core stops and names scratch-A (that is the arm label).
  run_wt close feat-x
  [ "$status" -eq 4 ]
  [[ "$output" == *"scratch-A"* ]]

  # While the arm sits: scratch-A exits, scratch-B gets a pane cwd'd here.
  rm -f "$TMUX_STATE/scratch-A"
  adopt_session feat-x scratch-B

  # The armed click carries the name it was shown. Nothing dies, and the user is
  # told WHICH session went and which one is there now — not a silent no-op.
  run_wt close -y --session scratch-A feat-x
  [ "$status" -eq 4 ]
  [[ "$output" == *"is no longer the session in"* ]]
  [[ "$output" == *"Nothing was killed: you confirmed scratch-A, not scratch-B."* ]]
  [[ "$output" == *"Confirm again to kill scratch-B"* ]]
  tmux_session_exists scratch-B
  ! grep -q "kill-session" "$TMUX_LOG"

  # Re-confirming against what is actually there kills exactly that one.
  run_wt close -y --session scratch-B feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"closed adopted tmux scratch-B"* ]]
  ! tmux_session_exists scratch-B
  [ -d "$REPO/.worktrees/feat-x" ]
}

@test "close: --session also binds a CANONICAL kill, and needs a value + one name" {
  mk_wt feat-x
  tmux_session_exists repo-feat-x

  # A canonical session is never a question, but a stale name is still refused —
  # the arm may have been raised for an adopted session that has since exited.
  run_wt close --session scratch-gone feat-x
  [ "$status" -eq 4 ]
  [[ "$output" == *"you confirmed scratch-gone, not repo-feat-x."* ]]
  tmux_session_exists repo-feat-x

  run_wt close --session repo-feat-x feat-x
  [ "$status" -eq 0 ]
  ! tmux_session_exists repo-feat-x

  run_wt close feat-x --session
  [ "$status" -eq 1 ]
  [[ "$output" == *"--session needs a value"* ]]

  run_wt close --session -y feat-x          # a flag is never a session name
  [ "$status" -eq 1 ]
  [[ "$output" == *"--session needs a value (got '-y')"* ]]

  # One answer cannot stand in for sessions the user never saw.
  run_wt close --session scratch feat-x main
  [ "$status" -eq 1 ]
  [[ "$output" == *"answers for ONE worktree"* ]]
}

@test "close: --session against a place that went dormant is a plain no-op" {
  # The other half of the race: the named session exited and NOTHING replaced it.
  # There is nothing to kill and nothing to ask — exit 0, not a refusal.
  mk_wt feat-x
  adopt_session feat-x scratch-A
  rm -f "$TMUX_STATE/scratch-A"
  export WORKTREES_NO_PROMPT=1

  run_wt close -y --session scratch-A feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"nothing to close"* ]]
  ! grep -q "kill-session" "$TMUX_LOG"
}

@test "close: WORKTREES_NO_PROMPT does not change an interactive decline" {
  # The env var marks a caller that cannot answer; a piped answer is still an
  # answer, so without the var 'n' stays a plain exit 0.
  mk_wt feat-x
  adopt_session feat-x scratch-session

  wt_answer n close feat-x
  [ "$status" -eq 0 ]
  [[ "$output" == *"Skipped feat-x"* ]]
  tmux_session_exists scratch-session
}

@test "close: does not touch the declared store" {
  mk_wt feat-x
  # a populated declared store must survive a close untouched
  cat > "$REPO/.worktrees.places.json" <<'EOF'
{"version":1,"updated_epoch":1,"places":{"feat-x":{"lifecycle":"saved","pinned":true,"note":"keep","last_opened_epoch":1}}}
EOF
  cp "$REPO/.worktrees.places.json" "$BATS_TEST_TMPDIR/store-before.json"

  run_wt close feat-x
  [ "$status" -eq 0 ]
  diff "$BATS_TEST_TMPDIR/store-before.json" "$REPO/.worktrees.places.json"
}

# A process with its cwd inside the place that no pane owns (`nohup … &` from
# elsewhere, a terminal or an editor cd'd there): `close` names it after the
# session is gone, with a `kill` line to CHECK, and never signals it, flag or
# not. Real processes; every one is killed in teardown.
start_sleeper_in() {
  ( cd "$1" && exec nohup sleep 300 >/dev/null 2>&1 ) &
  SLEEPER=$!
  disown "$SLEEPER"
  KILL_ME="${KILL_ME:-} $SLEEPER"
}
# A pane that started a daemon: the pane's process (its pid given to the fake
# tmux as the pane's) starts `setsid sleep` with its cwd at `/`, then waits.
# The fake kill-session hangs the pane up, as tmux does; the daemon, in its
# own session, lives on, reparented to init. DAEMON is its pid.
start_pane_daemon() {
  local f="$TMUX_STATE/$1" i
  bash -c '(cd / && exec perl -e '\''use POSIX; setsid() or die; exec "sleep", "302"'\'') & echo $! > "$0"; exec sleep 303' "$BATS_TEST_TMPDIR/daemon" >/dev/null 2>&1 &
  local pane=$!
  disown "$pane"
  for i in $(seq 1 50); do [ -s "$BATS_TEST_TMPDIR/daemon" ] && break; sleep 0.1; done
  DAEMON="$(cat "$BATS_TEST_TMPDIR/daemon")"
  [ -n "$DAEMON" ]
  KILL_ME="${KILL_ME:-} $pane $DAEMON"
  echo "pane_pid=$pane" >> "$f"
  for i in $(seq 1 50); do
    alive "$DAEMON" && [ "$(/bin/ps -o args= -p "$DAEMON" 2>/dev/null)" = "sleep 302" ] && return 0
    sleep 0.1
  done
  echo "pane daemon $DAEMON did not exec sleep 302 within 5s" >&2
  return 1
}
teardown() {
  local p
  for p in ${KILL_ME:-}; do kill -9 "$p" 2>/dev/null || true; done
}
alive() { [ -n "$(/bin/ps -o stat= -p "$1" 2>/dev/null | grep -v '^Z')" ]; }
gone_within() { local i; for i in $(seq 1 "$2"); do alive "$1" || return 0; sleep 0.1; done; ! alive "$1"; }

@test "close: names a process still running inside the place, and leaves it" {
  mk_wt feat-l
  start_sleeper_in "$REPO/.worktrees/feat-l"
  local other; ( cd "$BATS_TEST_TMPDIR" && exec nohup sleep 301 >/dev/null 2>&1 ) & other=$!; disown "$other"
  KILL_ME="$KILL_ME $other"
  sleep 0.3
  run_wt close feat-l
  [ "$status" -eq 0 ]
  grep -qF "1 process still running from 'feat-l'" <<<"$output"
  grep -qE "^ +$SLEEPER +.*cwd inside +sleep 300" <<<"$output"
  grep -qE "check before stopping: kill $SLEEPER\$" <<<"$output"
  ! grep -qF "stop them" <<<"$output" || false
  ! grep -qF "sleep 301" <<<"$output" || false
  alive "$SLEEPER"
}

@test "close: the remedy it prints stops the daemon a pane left, cwd elsewhere" {
  mk_wt feat-p
  start_pane_daemon repo-feat-p
  alive "$DAEMON"
  run_wt close feat-p
  [ "$status" -eq 0 ]
  grep -qE "^ +$DAEMON +.*from a pane +sleep 302" <<<"$output"
  local fix; fix="$(sed -n 's/^  stop them: //p' <<<"$output")"
  [ "$fix" = "kill $DAEMON" ]
  alive "$DAEMON"        # named, not touched
  $fix
  gone_within "$DAEMON" 30
}

@test "close --kill-leftovers: stops the pane's daemon, never a cwd-only process" {
  mk_wt feat-k
  start_pane_daemon repo-feat-k
  start_sleeper_in "$REPO/.worktrees/feat-k"
  sleep 0.3
  run_wt close --kill-leftovers feat-k
  [ "$status" -eq 0 ]
  grep -qE "^ +$SLEEPER +.*cwd inside" <<<"$output"
  grep -qF "stopped 1 leftover process" <<<"$output"
  grep -qE "check before stopping: kill $SLEEPER\$" <<<"$output"
  gone_within "$DAEMON" 50
  alive "$SLEEPER"
}

@test "close (main): its root counts, another place's tree is not (main)'s" {
  mk_wt feat-m
  start_sleeper_in "$REPO/.worktrees/feat-m"
  local mine; ( cd "$REPO" && exec nohup sleep 304 >/dev/null 2>&1 ) & mine=$!; disown "$mine"
  KILL_ME="$KILL_ME $mine"
  sleep 0.3
  run_wt close main
  [ "$status" -eq 0 ]
  grep -qE "^ +$mine +.*cwd inside +sleep 304" <<<"$output"
  ! grep -qE "^ +$SLEEPER " <<<"$output" || false
}

@test "rm: names what was running inside the tree before it went; doctor <place> too" {
  mk_wt feat-r
  start_sleeper_in "$REPO/.worktrees/feat-r"
  sleep 0.3
  run_wt doctor feat-r
  grep -qF "still running from 'feat-r' outside its session" <<<"$output"
  grep -qE "^ +$SLEEPER +" <<<"$output"
  run_wt rm -y feat-r
  [ "$status" -eq 0 ]
  grep -qF "1 process still running from 'feat-r'" <<<"$output"
  grep -qF "check before stopping: kill $SLEEPER" <<<"$output"
}
