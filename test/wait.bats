#!/usr/bin/env bats
# `worktrees wait <slug> [--until idle|message] [--timeout <secs>]`: the CLI a
# background shell blocks on (waitfor.rs). Same derivation as MCP `wait`; no
# 120 s cap. Exit 0 when the condition holds, 75 on the timeout, 2 refused.
#
# String checks use `grep -qF … <<<"$output"`: a mid-test `[[ ]]` asserts
# nothing in bats (AGENTS.md), and `! cmd` needs `|| false`.

load 'helpers/common'

# mcp_in <dir> '<msg>': a `worktrees mcp` server pinned INSIDE the fixture, so
# a `report` writes into $REPO's git common dir and never this checkout's.
mcp_in() {
  local dir="$1"; shift
  case "$dir" in "$REPO"|"$REPO"/*) ;; *) echo "mcp_in: $dir is outside the fixture" >&2; return 1 ;; esac
  printf '%s\n' "$@" > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$dir' && '$WT_BIN' mcp < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
}

report_from() {   # report_from <slug> <text>: the lane at <slug> reports to (main)
  mcp_in "$REPO/.worktrees/$1" "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"report\",\"arguments\":{\"text\":\"$2\"}}}"
  grep -qF '"isError":false' <<<"$output"
}

setup() {
  common_setup
}

@test "wait: usage errors are refused with exit 2 and the usage line" {
  run_wt wait
  [ "$status" -eq 2 ]
  grep -qF "needs a <slug>" <<<"$output"
  grep -qF "usage: worktrees wait <slug> [--until idle|message] [--timeout <secs>]" <<<"$output"
  run_wt wait feat-x --until soon
  [ "$status" -eq 2 ]
  grep -qF "idle or message" <<<"$output"
  run_wt wait feat-x --timeout 1.5
  [ "$status" -eq 2 ]
  grep -qF "whole seconds" <<<"$output"
  run_wt wait feat-x --follow
  [ "$status" -eq 2 ]
  grep -qF "unknown flag --follow" <<<"$output"
  run_wt wait a b
  [ "$status" -eq 2 ]
  grep -qF "one place at a time" <<<"$output"
}

@test "wait: the help lists it with its exit codes" {
  run_wt --help
  [ "$status" -eq 0 ]
  grep -qF "worktrees wait <name> [--until idle|message] [--timeout <secs>]" <<<"$output"
  grep -qF "Exit 0 met, 75 timeout, 2 refused" <<<"$output"
}

@test "wait: an unknown place is refused (exit 2), as is another project's while reach is off" {
  run_wt wait ghost --timeout 0
  [ "$status" -eq 2 ]
  grep -qF "no such place: ghost" <<<"$output"
  run_wt wait ghost --until message --timeout 0
  [ "$status" -eq 2 ]
  grep -qF "no such place: ghost" <<<"$output"
  run_wt wait alpha:lane --timeout 0
  [ "$status" -eq 2 ]
  grep -qF "names a place in another project" <<<"$output"
}

@test "wait: its own place is refused for idle" {
  run_wt wait '(main)' --timeout 0
  [ "$status" -eq 2 ]
  grep -qF "(main) is your own place" <<<"$output"
}

@test "wait: a place with no agent is idle at once (exit 0, one line)" {
  run_wt new feat-w --no-tmux
  run_wt wait feat-w --timeout 5
  [ "$status" -eq 0 ]
  [ "$output" = "feat-w: no agent running (after 0s)" ]
}

@test "wait: a busy Codex lane times out with exit 75, then is idle with exit 0" {
  run_wt new feat-cx --no-tmux
  local wt="$REPO/.worktrees/feat-cx"
  printf 'cwd=%s\n' "$wt" > "$TMUX_STATE/repo-feat-cx~agent~codex"
  printf 'codex' > "$TMUX_STATE/repo-feat-cx~agent~codex.cmd"
  export CODEX_HOME="$BATS_TEST_TMPDIR/codex"
  local day="$CODEX_HOME/sessions/2026/09/26"; mkdir -p "$day"
  # Mid-turn (the fake tmux answers no capture, which reads as busy).
  printf '{"type":"session_meta","payload":{"cwd":"%s","source":"cli"}}\n{"type":"event_msg","payload":{"type":"task_started"}}\n' "$wt" > "$day/rollout-a.jsonl"
  run_wt wait feat-cx --timeout 0
  [ "$status" -eq 75 ]
  [ "$output" = "timeout: feat-cx still busy after 0s" ]
  printf '{"type":"event_msg","payload":{"type":"task_complete","completed_at":1790000000}}\n' >> "$day/rollout-a.jsonl"
  run_wt wait feat-cx --timeout 0
  [ "$status" -eq 0 ]
  [ "$output" = "feat-cx: idle (codex) (after 0s)" ]
}

@test "wait: --until message answers a lane's report without its text and marks nothing read" {
  run_wt new feat-m --no-tmux
  run_wt wait feat-m --until message --timeout 0
  [ "$status" -eq 75 ]
  [ "$output" = "timeout: no unread message for (main) from feat-m after 0s" ]
  report_from feat-m "SECRET-WORDS done at abc123"
  run_wt wait feat-m --until message --timeout 0
  [ "$status" -eq 0 ]
  [ "$output" = "message: 1 unread message for (main) from feat-m (after 0s); call messages to read it" ]
  ! grep -qF "SECRET" <<<"$output" || false
  # Any sender, and still unread: a second wait sees the same message.
  run_wt wait --until message --timeout 0
  [ "$status" -eq 0 ]
  grep -qF "from feat-m" <<<"$output"
  # Only `messages` reads it; then the wait has nothing.
  mcp_in "$REPO" '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"messages","arguments":{}}}'
  grep -qF "SECRET-WORDS" <<<"$output"
  run_wt wait --until message --timeout 0
  [ "$status" -eq 75 ]
  [ "$output" = "timeout: no unread message for (main) after 0s" ]
}

@test "wait: a message from another sender does not end a wait on feat-m" {
  run_wt new feat-m --no-tmux
  run_wt new feat-o --no-tmux
  report_from feat-o "unrelated"
  run_wt wait feat-m --until message --timeout 0
  [ "$status" -eq 75 ]
  # Its own report does; and a lane waits on its own inbox, not (main)'s.
  report_from feat-m "done"
  run_wt wait feat-m --until message --timeout 1
  [ "$status" -eq 0 ]
  grep -qF "1 unread message for (main) from feat-m" <<<"$output"
  run_wt -C "$REPO/.worktrees/feat-m" wait --until message --timeout 0
  [ "$status" -eq 75 ]
  grep -qF "no unread message for feat-m" <<<"$output"
}

@test "wait: with no --timeout it blocks until the report lands" {
  run_wt new feat-m --no-tmux
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"report","arguments":{"text":"done later"}}}' > "$BATS_TEST_TMPDIR/late.jsonl"
  # The lane reports three seconds after the wait starts.
  ( sleep 3; cd "$REPO/.worktrees/feat-m" && "$WT_BIN" mcp < "$BATS_TEST_TMPDIR/late.jsonl" >/dev/null 2>&1 ) &
  local t0=$SECONDS
  run_wt wait feat-m --until message
  [ "$status" -eq 0 ]
  grep -qF "1 unread message for (main) from feat-m" <<<"$output"
  [ $(( SECONDS - t0 )) -ge 2 ]
  wait
}
