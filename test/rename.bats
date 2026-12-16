#!/usr/bin/env bats
# Riverpup's names for the user's folders (`worktrees_core::userdirs`): an
# install from before Riverpup keeps everything it had. The config and cache
# folders move to their new names on the first command and leave a link at
# the old ones, which an older build still reads.

load 'helpers/common'

setup() { common_setup; }

# An install from before Riverpup: a registry naming $REPO, a user config and
# a serve log, all under the old names.
seed_old_install() {
  mkdir -p "$HOME/.config/worktrees" "$HOME/.cache/worktrees"
  printf '{"projects":[{"root":"%s","name":"oldname"}]}\n' "$REPO" > "$HOME/.config/worktrees/projects.json"
  printf 'prefix = "oldpfx"\n' > "$HOME/.config/worktrees/config.toml"
  echo "old log line" > "$HOME/.cache/worktrees/serve.log"
}

@test "the first command moves an old install's folders and links the old names" {
  seed_old_install
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  [ -d "$HOME/.config/riverpup" ] && [ ! -L "$HOME/.config/riverpup" ]
  [ "$(readlink "$HOME/.config/worktrees")" = riverpup ]
  [ "$(readlink "$HOME/.cache/worktrees")" = riverpup ]
  grep -qx 'old log line' "$HOME/.cache/riverpup/serve.log"
  # What an older build opens is the same file.
  grep -qF '"oldname"' "$HOME/.config/worktrees/projects.json"
}

@test "a write after the move is read under either name" {
  seed_old_install
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  [ "$status" -eq 0 ]
  printf 'prefix = "newpfx"\n' > "$HOME/.config/worktrees/config.toml"
  grep -qx 'prefix = "newpfx"' "$HOME/.config/riverpup/config.toml"
}

@test "--version and --help move nothing" {
  seed_old_install
  run_wt --version
  [ "$status" -eq 0 ]
  run_wt --help
  [ "$status" -eq 0 ]
  [ -d "$HOME/.config/worktrees" ] && [ ! -L "$HOME/.config/worktrees" ]
  [ ! -e "$HOME/.config/riverpup" ]
  [ ! -L "$HOME/.cache/worktrees" ] && [ ! -e "$HOME/.cache/riverpup" ]
}

@test "both folders real: the new one is read and the old one is left as it is" {
  seed_old_install
  mkdir -p "$HOME/.config/riverpup"
  printf '{"projects":[{"root":"%s","name":"newname"}]}\n' "$REPO" > "$HOME/.config/riverpup/projects.json"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"newname"' <<<"$output"
  ! grep -qF '"oldname"' <<<"$output" || false
  [ -d "$HOME/.config/worktrees" ] && [ ! -L "$HOME/.config/worktrees" ]
  grep -qF '"oldname"' "$HOME/.config/worktrees/projects.json"
  # doctor names the old one, which nothing reads now; the cache moved.
  run_wt doctor
  grep -qF "$HOME/.config/worktrees and $HOME/.config/riverpup both exist" <<<"$output"
  ! grep -qF "$HOME/.cache/worktrees" <<<"$output" || false
}

@test "an XDG_CONFIG_HOME install moves there, beside the old name" {
  export XDG_CONFIG_HOME="$BATS_TEST_TMPDIR/xdg"
  mkdir -p "$XDG_CONFIG_HOME/worktrees"
  printf '{"projects":[{"root":"%s","name":"xdgname"}]}\n' "$REPO" > "$XDG_CONFIG_HOME/worktrees/projects.json"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"xdgname"' <<<"$output"
  [ "$(readlink "$XDG_CONFIG_HOME/worktrees")" = riverpup ]
  [ ! -e "$HOME/.config/riverpup" ]
}

@test "a move that fails keeps reading the old folder" {
  seed_old_install
  chmod 555 "$HOME/.config"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  chmod 755 "$HOME/.config"
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  [ -d "$HOME/.config/worktrees" ] && [ ! -L "$HOME/.config/worktrees" ]
  [ ! -e "$HOME/.config/riverpup" ]
}

@test "a fresh install writes only the new names" {
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  [ "$status" -eq 0 ]
  [ -f "$HOME/.config/riverpup/projects.json" ]
  [ ! -e "$HOME/.config/worktrees" ] && [ ! -L "$HOME/.config/worktrees" ]
}

@test "a RIVERPUP_ variable wins over its old WORKTREES_ spelling, which still works" {
  run_wt new feat-p --no-tmux
  local wt="$REPO/.worktrees/feat-p" in="$BATS_TEST_TMPDIR/in.jsonl"
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"report","arguments":{"text":"hi"}}}' > "$in"
  # pi's server signs from its cwd; Claude's trusts CLAUDE_PROJECT_DIR.
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' RIVERPUP_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  grep -qF '\"from\": \"feat-p\"' <<<"$output"
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' WORKTREES_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  grep -qF '\"from\": \"feat-p\"' <<<"$output"
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' RIVERPUP_MCP_PROVIDER=claude WORKTREES_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  # Claude's: it signs as (main), which a report cannot go from to itself.
  grep -qF 'you are in (main)' <<<"$output"
}
