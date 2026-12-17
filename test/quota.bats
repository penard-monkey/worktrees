#!/usr/bin/env bats
# The launch-time plan-usage gate (`worktrees_core::quota`).
#
# WHY THIS FILE EXISTS. Before it, nothing could prove the refusal. The suite's
# PATH has no real `codex`, and it cannot shim `/usr/bin/security` (an absolute
# path) or `curl` — so every `new` in every other file took the fail-open path,
# and a green suite said nothing whatever about this gate. `common_setup` pins
# WORKTREES_USAGE_PROBE=off for the rest of the suite; these tests point it at
# a fixture, which is the only way the refusal is ever executed.
#
# The gate runs inside `Adapter::prepare`, so it needs a harness the registry
# knows — the suite's default `fake-ai` matches none, and `prepare` is never
# reached for it. Hence WORKTREES_AI_CMD=claude here.

load 'helpers/common'

setup() {
  common_setup
  export WORKTREES_AI_CMD=claude
  FIXTURE="$BATS_TEST_TMPDIR/usage.json"
}

# A fixture where claude's 5h window is $1 percent at severity $2.
usage_fixture() {
  local pct="$1" sev="$2" resets="${3:-$(( $(date +%s) + 3600 ))}"
  cat > "$FIXTURE" <<JSON
{"claude":[{"label":"5h","percent":$pct,"severity":"$sev","resets_at":$resets}]}
JSON
  export WORKTREES_USAGE_PROBE="$FIXTURE"
}

@test "quota: a nearly spent window refuses the LAUNCH and still makes the place" {
  usage_fixture 92 warning
  run_wt new feat-q
  # Exit 5 is EXIT_LAUNCH_REFUSED — distinct from 1, which is "nothing happened".
  [ "$status" -eq 5 ]
  [[ "$output" == *"92% of its 5h window"* ]]
  [[ "$output" == *"resets in"* ]]
  [[ "$output" == *"Ask the user before overriding"* ]]
  # The place and its branch EXIST: only the agent did not start. That is the
  # whole point of a Soft refusal — the handoff survives the wait.
  [ -d "$REPO/.worktrees/feat-q" ]
  [ "$(git -C "$REPO/.worktrees/feat-q" rev-parse --abbrev-ref HEAD)" = "feat-q" ]
  # …and the retry names the place, not a flag the caller cannot use.
  [[ "$output" == *"worktrees open feat-q --force"* ]]
}

@test "quota: headroom launches exactly as before" {
  usage_fixture 40 normal
  run_wt new feat-ok
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-ok
}

@test "quota: the provider's own grade decides, not the percentage" {
  # 99% graded `normal` must NOT refuse — there is one definition of "nearly
  # out" and it is the provider's.
  usage_fixture 99 normal
  run_wt new feat-norm
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-norm
}

@test "quota: --force launches anyway" {
  usage_fixture 92 warning
  run_wt new feat-forced --force
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-forced
}

@test "quota: an expired window is stale data, not a full one" {
  # resets_at in the PAST. Claude's cached reading can be 30 minutes old, so
  # without this a rolled-over window keeps refusing.
  usage_fixture 92 warning "$(( $(date +%s) - 60 ))"
  run_wt new feat-expired
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-expired
}

@test "quota: no reading at all allows — the gate fails open" {
  export WORKTREES_USAGE_PROBE=off
  run_wt new feat-nodata
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-nodata
}

@test "quota: another provider's spent window never gates this one" {
  cat > "$FIXTURE" <<JSON
{"codex":[{"label":"5h","percent":97,"severity":"warning","resets_at":$(( $(date +%s) + 3600 ))}]}
JSON
  export WORKTREES_USAGE_PROBE="$FIXTURE"
  run_wt new feat-other
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-other
}

@test "quota: --no-tmux starts no agent, so it is never gated" {
  usage_fixture 92 warning
  run_wt new feat-notmux --no-tmux
  [ "$status" -eq 0 ]
  [ -d "$REPO/.worktrees/feat-notmux" ]
  [ ! -s "$TMUX_LOG" ]
}

@test "quota: an unreadable fixture allows rather than inventing a refusal" {
  export WORKTREES_USAGE_PROBE="$BATS_TEST_TMPDIR/does-not-exist.json"
  run_wt new feat-badfix
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-badfix
}

OPENER="Read .planning/brief.md and begin."

@test "quota: open --force relaunches a refused place WITH the brief's opener" {
  usage_fixture 92 warning
  run_wt new feat-retry --brief "do x"
  [ "$status" -eq 5 ]
  [ -f "$REPO/.worktrees/feat-retry/.planning/brief.md" ]
  ! tmux_session_exists repo-feat-retry
  # The exact retry the refusal printed. Without the opener claude starts
  # BLANK and the brief the refusal promised would survive is never read.
  run_wt open feat-retry --force
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-retry
  [[ "$(tmux_pane0_cmd repo-feat-retry)" == *"claude --name"*"repo-feat-retry"*"$OPENER"* ]]
}

@test "quota: a plain open once the window has headroom also sends the opener" {
  usage_fixture 92 warning
  run_wt new feat-later --brief "do x"
  [ "$status" -eq 5 ]
  usage_fixture 40 normal
  run_wt open feat-later
  [ "$status" -eq 0 ]
  [[ "$(tmux_pane0_cmd repo-feat-later)" == *"$OPENER"* ]]
}

@test "quota: an open where claude has ALREADY run sends no opener" {
  # The other half: the opener is for a brief nobody has read. A place with a
  # claude conversation on disk has had its launch, and re-sending would make
  # every fresh open restart the task.
  usage_fixture 40 normal
  run_wt new feat-ran --brief "do x" --no-attach
  [ "$status" -eq 0 ]
  local d m
  for d in "$REPO/.worktrees/feat-ran" "$(cd "$REPO/.worktrees/feat-ran" && pwd -P)"; do
    m="$(printf '%s' "$d" | sed 's/[^A-Za-z0-9]/-/g')"
    mkdir -p "$HOME/.claude/projects/$m" && : > "$HOME/.claude/projects/$m/s.jsonl"
  done
  run_wt close feat-ran
  run_wt open feat-ran --no-attach
  [ "$status" -eq 0 ]
  [[ "$(tmux_pane0_cmd repo-feat-ran)" != *"$OPENER"* ]]
}

@test "quota: codex too — open --force after a refusal sends the opener" {
  install_fake_cmd codex
  cat > "$FIXTURE" <<JSON
{"codex":[{"label":"5h","percent":91,"severity":"warning","resets_at":$(( $(date +%s) + 3600 ))}]}
JSON
  export WORKTREES_USAGE_PROBE="$FIXTURE"
  run_wt new feat-cx --ai codex --brief "do x"
  [ "$status" -eq 5 ]
  run_wt open feat-cx --ai codex --force
  [ "$status" -eq 0 ]
  [[ "$(tmux_pane0_cmd 'repo-feat-cx~agent~codex')" == *"codex -c forced_login_method=chatgpt"*"$OPENER"* ]]
}

@test "quota: MCP create_worktree is refused, and force:true launches with the brief" {
  usage_fixture 92 warning
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"create_worktree","arguments":{"branch":"agent-q","brief":"do x"}}}' > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$REPO' && '$WT_BIN' mcp --mutations < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
  [[ "$output" == *"92% of its 5h window"* ]]
  [[ "$output" == *"force"* ]]
  ! tmux_session_exists repo-agent-q
  [ -f "$REPO/.worktrees/agent-q/.planning/brief.md" ]
  printf '%s\n' '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_worktree","arguments":{"branch":"agent-q2","brief":"do y","force":true}}}' > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$REPO' && '$WT_BIN' mcp --mutations < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
  [[ "$output" == *'"isError":false'* ]]
  tmux_session_exists repo-agent-q2
  [[ "$(tmux_pane0_cmd repo-agent-q2)" == *"$OPENER"* ]]
}

@test "quota: a refused open --brief names a retry that carries the brief, and it works" {
  # Claude has run here, so a retry WITHOUT --brief would start it blank: the
  # retry the refusal prints has to carry the brief it just wrote.
  usage_fixture 40 normal
  run_wt new feat-rr --brief "old task" --no-attach
  [ "$status" -eq 0 ]
  local d m
  for d in "$REPO/.worktrees/feat-rr" "$(cd "$REPO/.worktrees/feat-rr" && pwd -P)"; do
    m="$(printf '%s' "$d" | sed 's/[^A-Za-z0-9]/-/g')"
    mkdir -p "$HOME/.claude/projects/$m" && : > "$HOME/.claude/projects/$m/s.jsonl"
  done
  run_wt close feat-rr
  usage_fixture 92 warning
  printf 'new task\n' > "$BATS_TEST_TMPDIR/brief.md"
  run_wt open feat-rr --brief "$BATS_TEST_TMPDIR/brief.md" --no-attach
  [ "$status" -eq 5 ]
  [ "$(cat "$REPO/.worktrees/feat-rr/.planning/brief.md")" = "new task" ]
  [ ! -f "$TMUX_STATE/repo-feat-rr" ]
  local retry="worktrees open feat-rr --force --brief $REPO/.worktrees/feat-rr/.planning/brief.md"
  grep -qF -- "$retry" <<<"$output"
  # Run exactly that (the binary under test, from the repo).
  run bash -c 'cd "$1" && shift && "$@" --no-attach' _ "$REPO" "$WT_BIN" ${retry#worktrees }
  [ "$status" -eq 0 ]
  grep -qF -- "'$OPENER'" <<<"$(tmux_pane0_cmd repo-feat-rr)"
  [ "$(cat "$REPO/.worktrees/feat-rr/.planning/brief.md")" = "new task" ]
}

# ── the user's [quota] policy (config.toml) ────────────────────────────────
# `common_setup` puts HOME in the test's tmpdir and unsets XDG_CONFIG_HOME, so
# this is the user config the binary reads — never the developer's real one.

quota_cfg() {
  mkdir -p "$HOME/.config/worktrees"
  printf '%s\n' "[quota]" "$@" > "$HOME/.config/worktrees/config.toml"
}

# Claude's weekly window at $1 percent, severity $2.
weekly_fixture() {
  cat > "$FIXTURE" <<JSON
{"claude":[{"label":"Weekly","percent":$1,"severity":"$2","weekly":true,"resets_at":$(( $(date +%s) + 86400 ))}]}
JSON
  export WORKTREES_USAGE_PROBE="$FIXTURE"
}

@test "quota policy: gate = false launches on a window the provider calls over" {
  quota_cfg "gate = false"
  usage_fixture 99 over
  run_wt new feat-gateoff
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-gateoff
}

@test "quota policy: weekly_warn_pct = 90 allows 85% weekly the provider calls warning" {
  quota_cfg "weekly_warn_pct = 90"
  weekly_fixture 85 warning
  run_wt new feat-wk85
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-wk85
}

@test "quota policy: weekly_warn_pct = 90 refuses 92% weekly, and says where to change it" {
  quota_cfg "weekly_warn_pct = 90"
  weekly_fixture 92 normal
  run_wt new feat-wk92
  [ "$status" -eq 5 ]
  [[ "$output" == *"92% of its Weekly window"* ]]
  [[ "$output" == *"the user's limit: 90% of a weekly window"* ]]
  [[ "$output" == *"Settings → Agent policy → Usage limits"* ]]
  [[ "$output" == *'`[quota]` in ~/.config/worktrees/config.toml'* ]]
  [[ "$output" == *"worktrees open feat-wk92 --force"* ]]
}

@test "quota policy: the 5h window keeps the provider's grade under a weekly threshold" {
  quota_cfg "weekly_warn_pct = 95"
  usage_fixture 85 warning
  run_wt new feat-5h
  [ "$status" -eq 5 ]
  [[ "$output" == *"Claude graded it nearly spent"* ]]
}

@test "quota policy: a nonsense percentage is ignored — the provider's grade applies" {
  quota_cfg "weekly_warn_pct = 150"
  weekly_fixture 81 warning
  run_wt new feat-bogus
  [ "$status" -eq 5 ]
  [[ "$output" == *"Claude graded it nearly spent"* ]]
}

@test "quota policy: the remedy works — following it lets the same launch through" {
  # The refusal says "[quota] in config.toml"; do exactly that and retry.
  weekly_fixture 92 warning
  run_wt new feat-remedy --brief "do x"
  [ "$status" -eq 5 ]
  [[ "$output" == *'`[quota]` in ~/.config/worktrees/config.toml'* ]]
  quota_cfg "weekly_warn_pct = 95"
  run_wt open feat-remedy
  [ "$status" -eq 0 ]
  tmux_session_exists repo-feat-remedy
}

@test "quota policy: MCP create_worktree honours gate = false" {
  quota_cfg "gate = false"
  usage_fixture 99 over
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"create_worktree","arguments":{"branch":"agent-off","brief":"do x"}}}' > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$REPO' && '$WT_BIN' mcp --mutations < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
  [[ "$output" == *'"isError":false'* ]]
  tmux_session_exists repo-agent-off
}

@test "quota policy: a repo's .worktrees.toml may not set it" {
  printf '[quota]\ngate = false\n' > "$REPO/.worktrees.toml"
  run_wt new feat-repoq
  [ "$status" -ne 0 ]
  [[ "$output" == *"quota may not be set by a project"* ]]
}

@test "quota policy: under XDG_CONFIG_HOME the refusal names the file actually read" {
  export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
  mkdir -p "$XDG_CONFIG_HOME/worktrees"
  printf '[quota]\nweekly_warn_pct = 90\n' > "$XDG_CONFIG_HOME/worktrees/config.toml"
  weekly_fixture 92 normal
  run_wt new feat-xdg
  [ "$status" -eq 5 ]
  [[ "$output" == *"the user's limit: 90%"* ]]
  [[ "$output" == *"\`[quota]\` in $XDG_CONFIG_HOME/worktrees/config.toml"* ]]
  [[ "$output" != *"~/.config/worktrees/config.toml"* ]]
}
