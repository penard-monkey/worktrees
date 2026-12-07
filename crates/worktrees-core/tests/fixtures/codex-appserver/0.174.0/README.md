Codex 0.174.0 app-server captures (2026-12-06), private app-server on a unix socket, scratch repo,
model gpt-6-luna. `approval-request.json` is the `item/commandExecution/requestApproval` server request a
connection receives AFTER `thread/resume` (the connection that only called `turn/start` got just
`thread/status/changed` with `activeFlags: ["waitingOnApproval"]`). `schema-digest.json` is the pinned
shape of the protocol we use (`codex app-server generate-json-schema`); the drift check in
`crates/worktrees-core/src/codexproto.rs` compares it with the installed Codex.
