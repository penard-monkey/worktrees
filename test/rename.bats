#!/usr/bin/env bats
# Riverpup's own folders (`worktrees_core::userdirs`). Riverpup is a separate
# program from Worktrees: it never reads, moves or links Worktrees' folders.
# Only `riverpup migrate` (test/migrate.bats) reads them, and it copies.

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

# Worktrees' four folders, as HOME-relative paths.
OLD_DIRS=(.config/worktrees .cache/worktrees .local/share/worktrees .local/state/worktrees)

# Every path and byte under Worktrees' folders, to compare before and after.
old_tree() {
  (cd "$HOME" && find "${OLD_DIRS[@]}" -print0 | sort -z | xargs -0 ls -ld | awk '{print $1, $NF}'
   find "${OLD_DIRS[@]}" -type f -print0 | sort -z | xargs -0 cksum)
}

@test "a Worktrees install's folders are never read, moved or linked" {
  seed_old_install
  local before; before=$(old_tree)
  run_wt -C "$BATS_TEST_TMPDIR" projects ls --json
  [ "$status" -eq 0 ]
  ! grep -qF '"oldname"' <<<"$output" || false
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  [ "$status" -eq 0 ]
  run_wt doctor
  run_wt ls
  # Writes the data and state folders: an idea, a place (its init hint, the
  # launch lock), the skill store's listing.
  mcp_main "$IDEA_NEW"
  grep -qF '"isError":false' <<<"$output"
  mcp_main "$IDEAS_LS"
  grep -qF 'A Riverpup idea' <<<"$output"
  ! grep -qF 'Old idea' <<<"$output" || false
  run_wt new feat-x --no-tmux
  [ "$status" -eq 0 ]
  local d
  for d in "${OLD_DIRS[@]}"; do
    [ -d "$HOME/$d" ]
    [ ! -L "$HOME/$d" ]
  done
  [ -f "$HOME/.config/riverpup/projects.json" ]
  [ ! -L "$HOME/.config/riverpup" ]
  [ -d "$HOME/.local/share/riverpup/ideas" ]
  [ ! -L "$HOME/.local/share/riverpup" ]
  [ "$(old_tree)" = "$before" ]
}

@test "doctor says a Worktrees install is here and how to migrate it" {
  seed_old_install
  run_wt doctor
  grep -qF "a Worktrees install is here ($HOME/.config/worktrees)" <<<"$output"
  grep -qF "riverpup migrate" <<<"$output"
  rm -rf "${HOME:?}/.config/worktrees"
  run_wt doctor
  ! grep -qF "Worktrees install" <<<"$output" || false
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
  for d in "${OLD_DIRS[@]}"; do
    [ ! -e "$HOME/$d" ]
    [ ! -L "$HOME/$d" ]
  done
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
