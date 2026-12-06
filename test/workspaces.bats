#!/usr/bin/env bats
# Named workspaces and project registration, user-global through the CLI and MCP.

load 'helpers/common'

setup() { common_setup; }

WS() { echo "$HOME/.config/worktrees/workspaces.json"; }

mcp() {
  local extra="$1"; shift
  printf '%s\n' "$@" > "$BATS_TEST_TMPDIR/in.jsonl"
  run bash -c "cd '$REPO' && '$WT_BIN' mcp $extra < '$BATS_TEST_TMPDIR/in.jsonl' 2>/dev/null"
}

reply_text() {
  printf '%s' "$output" | python3 -c 'import sys,json
want = int(sys.argv[1])
frames = [json.loads(line) for line in sys.stdin.read().splitlines() if line.strip()]
r = next(f["result"] for f in frames if f.get("id") == want)
print(str(r["isError"]).lower())
for c in r["content"]: print(c["text"])' "$1"
}

reply_json() {
  reply_text "$1" | python3 -c 'import sys,json
lines = sys.stdin.read().splitlines()
assert lines[0] == "false", lines
v = json.loads("\n".join(lines[1:]))
print(json.dumps(v))'
}

@test "workspaces CLI creates renames adds lists and removes outside a repository" {
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  [ "$status" -eq 0 ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces create Team
  [ "$status" -eq 0 ]
  grep -qF "created workspace 'Team'" <<<"$output"
  run_wt -C "$BATS_TEST_TMPDIR" workspaces rename Team Renamed
  [ "$status" -eq 0 ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces add Renamed repo
  [ "$status" -eq 0 ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces ls --json
  [ "$status" -eq 0 ]
  [ "$(jq -r '.workspaces | length' <<<"$output")" -eq 1 ]
  [ "$(jq -r '.workspaces[0].name' <<<"$output")" = "Renamed" ]
  [ "$(jq -r '.workspaces[0].projects[0].name' <<<"$output")" = "repo" ]
  [ "$(jq -r '.workspaces[0].projects[0].registered' <<<"$output")" = "true" ]
  [ "$(jq -r '.workspaces[0].projects[0].root' <<<"$output")" = "$REPO" ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces rm-project Renamed "$REPO"
  [ "$status" -eq 0 ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces ls --json
  [ "$(jq -r '.workspaces[0].projects | length' <<<"$output")" -eq 0 ]
  [ -f "$(WS)" ]
}

@test "workspaces CLI refuses duplicates and unregistered projects without writing" {
  run_wt -C "$BATS_TEST_TMPDIR" projects add "$REPO"
  run_wt -C "$BATS_TEST_TMPDIR" workspaces create Team
  run_wt -C "$BATS_TEST_TMPDIR" workspaces create team
  [ "$status" -eq 1 ]
  grep -qF "already exists" <<<"$output"
  run_wt -C "$BATS_TEST_TMPDIR" workspaces add Team nobody
  [ "$status" -eq 1 ]
  grep -qF "no registered project" <<<"$output"
  run_wt -C "$BATS_TEST_TMPDIR" workspaces add Missing repo
  [ "$status" -eq 1 ]
  grep -qF "no workspace" <<<"$output"
  run_wt -C "$BATS_TEST_TMPDIR" workspaces ls --json
  [ "$(jq -r '.workspaces[0].projects | length' <<<"$output")" -eq 0 ]
}

@test "MCP lists workspaces read-only and gates every write behind mutations" {
  mcp "" '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
  [ "$status" -eq 0 ]
  python3 -c 'import sys,json
v = json.loads(sys.stdin.read())
names = {t["name"] for t in v["result"]["tools"]}
assert "list_workspaces" in names
for n in ["add_project", "create_workspace", "rename_workspace", "workspace_add_project", "workspace_remove_project"]:
    assert n not in names, n' <<<"$output"
  mcp --mutations '{"jsonrpc":"2.0","id":1,"method":"tools/list"}'
  python3 -c 'import sys,json
v = json.loads(sys.stdin.read())
tools = {t["name"]: t for t in v["result"]["tools"]}
for n in ["add_project", "create_workspace", "rename_workspace", "workspace_add_project", "workspace_remove_project"]:
    assert n in tools, n
    assert tools[n]["annotations"]["readOnlyHint"] is False, n' <<<"$output"
}

@test "MCP registers a project and organizes it through one long-lived server" {
  mcp --mutations \
    '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"add_project","arguments":{"path":"'"$REPO"'"}}}' \
    '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"create_workspace","arguments":{"name":"Team"}}}' \
    '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"workspace_add_project","arguments":{"workspace":"Team","project":"repo"}}}' \
    '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"rename_workspace","arguments":{"workspace":"Team","name":"Renamed"}}}' \
    '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"list_workspaces","arguments":{}}}' \
    '{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"workspace_remove_project","arguments":{"workspace":"Renamed","project":"repo"}}}'
  [ "$status" -eq 0 ]
  [ "$(reply_text 1 | head -n1)" = "false" ]
  [ "$(reply_text 2 | head -n1)" = "false" ]
  [ "$(reply_text 3 | head -n1)" = "false" ]
  [ "$(reply_text 4 | head -n1)" = "false" ]
  [ "$(reply_json 5 | jq -r '.workspaces[0].name')" = "Renamed" ]
  [ "$(reply_json 5 | jq -r '.workspaces[0].projects[0].name')" = "repo" ]
  [ "$(reply_text 6 | head -n1)" = "false" ]
  run_wt -C "$BATS_TEST_TMPDIR" workspaces ls --json
  [ "$(jq -r '.workspaces[0].projects | length' <<<"$output")" -eq 0 ]
}
