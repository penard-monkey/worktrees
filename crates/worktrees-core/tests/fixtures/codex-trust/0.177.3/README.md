# Codex folder-access prompt, and the lane that never shows it: 0.177.3

Captured 2026-12-12 on macOS from the installed `codex-cli 0.177.3`
(the standalone installer), to settle a false refusal: another registered
repo's `create_worktree` for a Codex lane was refused for "its folder-trust
prompt", and the forced retry started on the lane's own app-server with no
prompt at all.

All four are visible-screen `capture-pane -p` of a 120×36 pane on a private tmux
server (`tmux -L <name>` on every call, `TMUX` unset), killed by name afterwards.

## Setup

- A throwaway `CODEX_HOME` (Codex honours it, `utils/home-dir`), so the user's
  `~/.codex` was never read for writing; its `config.toml` hashed the same
  before and after every run. The scratch config names a model provider at a
  dead address with `requires_openai_auth = false`, so no login screen comes
  up and no request leaves the machine (every proxy variable pointed at
  `127.0.0.1:9` as well), and turns off update checks and analytics.
- A scratch repo with one empty commit, and a linked worktree of it made by
  `worktrees new feat --no-tmux` (isolated `XDG_CONFIG_HOME`).
- A second scratch repo with no commits.
- No key was typed into any of these four prompts. See "One slip" below.

## The captures

| File | Launch | Folder | What Codex showed |
|---|---|---|---|
| `plain-linked-worktree.txt` | `codex` (the plain launch, Codex's own screen) | the linked worktree | the prompt, naming the main repo's root |
| `plain-no-commits.txt` | `codex` | the repo with no commits | the prompt |
| `lane-remote.txt` | `codex app-server --listen unix://<sock>`, then `codex --remote unix://<sock>` with no `--cd` (what `worktrees codex-lane` runs) | the linked worktree | the composer: **no prompt** |
| `lane-remote-cd.txt` | the same, plus `--cd <worktree>` | the linked worktree | the prompt, naming the cwd |

The prompt on 0.177.3 reads "Folder access", offers "1. Trust and continue"
and "2. Back to Agent Command Center", and ends on the footer
`enter continue · esc back · ⌃c quit` (the quit hint only when it fits).
`codex::TRUST_FOOTERS` matched the 0.160.1 footer by its end, so this one read
as no prompt at all until these fixtures.

Upstream at tag `rust-v0.177.3` (read, not built), the TUI runs its startup
trust check only `if !uses_remote_workspace || remote_cwd_override.is_some()`
(`tui/src/lib.rs`); `remote_cwd_override` is `--cd`, and only for a remote
target. It is the same at `rust-v0.160.1`. The trust DECISION (the
`projects` lookup in `codextrust.rs`) is unchanged between the two tags.

## Trust also sets the default permissions

Trust is decided on the app-server's side too, where it picks the default
permissions when no flag does. Read from `/status`, Configuration:

| Launch | Trust | worktrees mode | Permissions |
|---|---|---|---|
| lane | none | Ask | Read Only (Ask for approval) |
| lane | none | Auto-review (`--approve-for-me`, the `sandbox_workspace_write` `-c`s) | workspace with network access and the common `.git` (Approve for me) |
| lane | the allowance's `-c` on the server only | Ask | Read Only (Ask for approval) |
| plain | the allowance's `-c` | Ask | Workspace (Ask for approval) |
| lane | Codex's own config | Ask | Workspace (Ask for approval) |

So a lane in Ask mode in a repo trusted only by the allowance starts read-only,
where the plain launch starts with workspace write. Not changed by this fix.

## One slip

While reading `/status` in another session of the same scratch server, a
`send-keys -t <name>` target matched a window by prefix in the session that sat
at the prompt in the no-commits repo, and typed `/status` and Enter into it.
Codex wrote a trust entry for that scratch repo into the SCRATCH `CODEX_HOME`
only, which was removed by hand; the user's config hashed the same. The four
captures above were taken before it. From then on, keys went only to pane ids.
