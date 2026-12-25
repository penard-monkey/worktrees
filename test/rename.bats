#!/usr/bin/env bats
# Riverpup is Worktrees updated in place (`worktrees_core::userdirs`): the
# first command gives the config and cache folders their new names and leaves
# a link at the old ones, which an older build still reads. The data and state
# folders keep Worktrees' name.

load 'helpers/common'

setup() { common_setup; }

# A Worktrees install: a registry naming $REPO, a user config, a serve log,
# an idea, a workspace, a skill and an init hint, all under Worktrees' names.
seed_old_install() {
  mkdir -p "$HOME/.config/worktrees" "$HOME/.cache/worktrees" \
    "$HOME/.local/share/worktrees/ideas" "$HOME/.local/share/worktrees/workspaces" \
    "$HOME/.local/share/worktrees/skills/old-skill" "$HOME/.local/state/worktrees/init-hints"
  printf '{"projects":[{"root":"%s","name":"oldname"}]}\n' "$REPO" > "$HOME/.config/worktrees/projects.json"
  printf 'prefix = "oldpfx"\n' > "$HOME/.config/worktrees/config.toml"
  echo "old log line" > "$HOME/.cache/worktrees/serve.log"
  printf -- '---\ntitle: Old idea\n---\nWorktrees wrote this.\n' > "$HOME/.local/share/worktrees/ideas/old-idea.md"
  printf -- '---\nname: old-skill\ndescription: old\n---\n' > "$HOME/.local/share/worktrees/skills/old-skill/SKILL.md"
  echo "seen" > "$HOME/.local/state/worktrees/init-hints/0123456789abcdef"
}

# One MCP call from (main), with the write tools.
mcp_main() {
  printf '%s\n' "$1" > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$REPO' && '$WT_BIN' mcp --mutations < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
}
IDEA_NEW='{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"idea_create","arguments":{"title":"A Riverpup idea","text":"New."}}}'
IDEAS_LS='{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ideas_list","arguments":{}}}'

# The folders that move, and the ones that keep Worktrees' name.
MOVED=(.config .cache)
KEPT=(.local/share/worktrees .local/state/worktrees)

# Each moved folder is real under the new name, and the old one leads to it.
assert_moved() {
  local d
  for d in "${MOVED[@]}"; do
    [ -d "$HOME/$d/riverpup" ]
    [ ! -L "$HOME/$d/riverpup" ]
    [ "$(readlink "$HOME/$d/worktrees")" = riverpup ]
  done
  for d in "${KEPT[@]}"; do
    [ -d "$HOME/$d" ]
    [ ! -L "$HOME/$d" ]
    [ ! -e "$HOME/$(dirname "$d")/riverpup" ]
  done
}

@test "the first command carries a Worktrees install over, and the old names still reach it" {
  seed_old_install
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  assert_moved
  grep -qx 'old log line' "$HOME/.cache/riverpup/serve.log"
  # What an older build opens is the same file, and what it writes is read.
  grep -qF '"oldname"' "$HOME/.config/worktrees/projects.json"
  printf 'prefix = "newpfx"\n' > "$HOME/.config/worktrees/config.toml"
  grep -qx 'prefix = "newpfx"' "$HOME/.config/riverpup/config.toml"
  # Ideas and skills stay where they were, and are found.
  mcp_main "$IDEAS_LS"
  grep -qF 'old-idea.md' <<<"$output"
  mcp_main "$IDEA_NEW"
  grep -qF '"isError":false' <<<"$output"
  # Run again: nothing more to do, and doctor has nothing to say about it.
  run_wt doctor
  ! grep -qE 'both exist|has not moved|migrate' <<<"$output" || false
  assert_moved
}

@test "--version and --help move nothing" {
  seed_old_install
  run_wt --version
  [ "$status" -eq 0 ]
  run_wt --help
  [ "$status" -eq 0 ]
  local d
  for d in "${MOVED[@]}"; do
    [ -d "$HOME/$d/worktrees" ]
    [ ! -L "$HOME/$d/worktrees" ]
    [ ! -e "$HOME/$d/riverpup" ]
  done
}

@test "a move cut off half way is finished by the next command" {
  seed_old_install
  ln -s riverpup "$HOME/.config/riverpup"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  assert_moved
}

@test "many commands at once make one move" {
  seed_old_install
  local i
  for i in 1 2 3 4 5 6 7 8; do
    (cd "$BATS_TEST_TMPDIR" && "$WT_BIN" projects ls --json > "out.$i" 2>&1) &
  done
  wait
  for i in 1 2 3 4 5 6 7 8; do
    grep -qF '"oldname"' "$BATS_TEST_TMPDIR/out.$i"
  done
  assert_moved
}

@test "a move that fails keeps the old folder in use, and the next command moves it" {
  seed_old_install
  chmod 555 "$HOME/.config"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  chmod 755 "$HOME/.config"
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  [ ! -L "$HOME/.config/worktrees" ]
  [ ! -e "$HOME/.config/riverpup" ]
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  grep -qF '"oldname"' <<<"$output"
  assert_moved
}

@test "a new folder with no projects in it does not hide the old one's" {
  seed_old_install
  mkdir -p "$HOME/.config/riverpup" "$HOME/.cache/riverpup/sandbox"
  printf '[model]\n' > "$HOME/.config/riverpup/config.toml"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"oldname"' <<<"$output"
  assert_moved
  [ -d "$HOME/.cache/riverpup/sandbox" ]
}

@test "both folders in use: the one used last is read, the other kept whole and named" {
  seed_old_install
  touch -t 202601010000 "$HOME/.config/worktrees/"*
  mkdir -p "$HOME/.config/riverpup"
  printf 'prefix = "newpfx"\n' > "$HOME/.config/riverpup/config.toml"
  printf '{"projects":[{"root":"%s","name":"newname"}]}\n' "$REPO" > "$HOME/.config/riverpup/projects.json"
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  grep -qF '"newname"' <<<"$output"
  ! grep -qF '"oldname"' <<<"$output" || false
  assert_moved
  grep -qF '"oldname"' "$HOME/.config/riverpup.set-aside/projects.json"
  run_wt doctor
  grep -qF "$HOME/.config/riverpup.set-aside is not" <<<"$output"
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

@test "there is no migrate command to run" {
  run_wt --help
  ! grep -qE '^ *riverpup migrate' <<<"$output" || false
}

@test "a fresh install writes only the new names" {
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  [ "$status" -eq 0 ]
  mcp_main "$IDEA_NEW"
  grep -qF '"isError":false' <<<"$output"
  run_wt new feat-x --no-tmux
  [ "$status" -eq 0 ]
  [ -f "$HOME/.config/riverpup/projects.json" ]
  local d
  for d in "${MOVED[@]}"; do
    [ ! -e "$HOME/$d/worktrees" ]
    [ ! -L "$HOME/$d/worktrees" ]
  done
}

@test "a RIVERPUP_ variable wins over its old WORKTREES_ spelling, which still works" {
  run_wt new feat-p --no-tmux
  local wt="$REPO/.worktrees/feat-p" in="$BATS_TEST_TMPDIR/in.jsonl"
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"report","arguments":{"text":"hi"}}}' > "$in"
  # pi's server signs from its cwd; Claude's trusts CLAUDE_PROJECT_DIR.
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' RIVERPUP_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  grep -qF '\"from\":\"feat-p\"' <<<"$output"
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' WORKTREES_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  grep -qF '\"from\":\"feat-p\"' <<<"$output"
  run bash -c "cd '$wt' && CLAUDE_PROJECT_DIR='$REPO' RIVERPUP_MCP_PROVIDER=claude WORKTREES_MCP_PROVIDER=pi '$WT_BIN' mcp < '$in' 2>/dev/null"
  # Claude's: it signs as (main), which a report cannot go from to itself.
  grep -qF 'you are in (main)' <<<"$output"
}
