---
title: Chats bring their own worktrees server — 2026-12-09
---

# Chats bring their own worktrees server

- **Date:** 2026-12-07 to 2026-12-09
- **Place:** `feat-chat-mcp-always`
- **Branch:** `feat/chat-mcp-always`
- **PR:** [#792](https://github.com/penard-monkey/worktrees/pull/792), squash-merged as `09c8729e`
- **Release:** none yet (under `[Unreleased]` → Fixed)
- **Planning files:** `planning.tar.gz` (findings only)

## What shipped

Idea conversations and workspace chats (Ideas and Workspace chats betas)
now always have their worktrees MCP tools, whatever Claude's own config
holds. Before this, they depended on the user-scope `worktrees mcp` server.
On a fresh install that server was missing, so a conversation started with
no tools and could only tell the user to "check the setup".

- `crates/worktrees-core/src/desksessions.rs`:
  - `Launch::run` resolves the server once (`with_tools(tools_config)`).
    Every launch of a chat or conversation, fresh or resumed, goes through
    `run`, so neither kind can miss it.
  - `tools_config()` takes the binary from `profile::worktrees_bin()`, never
    the app bundle's sidecar. `tools_config_for(bin, user)` builds the inline
    JSON `{"mcpServers":{<name>:{"type":"stdio","command":bin,"args":["mcp","--mutations"]}}}`.
  - The name is the user's own key for our server (`mcpsetup::our_key`), so
    ours replaces it. With none, the name is `worktrees`. When `worktrees`
    holds someone else's server, ours is `worktrees-app`.
  - With no CLI, the chat launches without tools and serve.log gets a warning.
- `crates/worktrees-core/src/profile.rs`: `AiLaunch.mcp_config` puts
  `--mcp-config '<json>'` just before the tail, which starts with `--name`.
  It applies to Claude only, and only when there is a tail.
- The server inherits the launch's environment, so idea mode
  (`ideamode.rs`) and workspace-chat mode (`wsmode.rs`) are chosen exactly
  as before.
- Frontend: `mcpWords` in `app/src/wschats.ts` now speaks only when no CLI
  is found: "No worktrees tools … Install the CLI under Settings → Updates,
  then close and resume". It says nothing just because the user-scope
  server is missing.
  - The chat header, the chat pop-out (`pane/ChatWindow.tsx`) and the idea
    conversation (`ideas/IdeaChat.tsx`, new: `idea-conv-no-mcp`) all show
    it.
  - `WorkspaceChat.tsx`'s menu item is now "Install the worktrees CLI".
- `crates/worktrees-cli/tests/serve_bin.rs`:
  - The workspace-chat e2e asserts the exact `--mcp-config` JSON.
  - Its fake Claude finds `--name` and `--session-id`/`--resume` by flag,
    not by position.
  - Serve's children drop `WORKTREES_CLI_BIN`.

## Decisions

- **`--mcp-config` with the same name, not `--strict-mcp-config`.** Measured
  on Claude Code 2.1.339 (scratch dir, `tmux -L`):
  - A dynamic server named like a user-scope one REPLACES it: one process,
    one `/mcp` row under "Other MCPs", none under "User MCPs", no error.
  - The user's other servers stay, which `--strict-mcp-config` would have
    removed.
- **Inline JSON, not a file.** 2.1.339 takes it, and there is no temp file
  to write, race or clean up.
- **Just before `--name`.** `--mcp-config` takes several values
  (`<configs...>`). Anywhere later, it would swallow the opener as a
  second config.
- **Always `--mutations`** (the owner, 2026-12-09). A read-only install for
  the whole machine no longer makes chats read-only, though each chat mode
  keeps its own limits. The CHANGELOG says so.
- **The notice describes the machine, not the session.** A chat that started
  with tools still shows it if the CLI later disappears. It is worded
  "started or resumed now" rather than adding a per-chat record.
- **Out of scope:** lanes and pane-0 launches; Codex, pi and kimi.

## Dead ends / gotchas

- **A fake Claude that reads argv by position breaks on any new flag.** The
  serve e2e's fake used `$2`/`$4`, so `--mcp-config` moved `--name` and
  the fold stage failed. Find flags by name.
- **`WORKTREES_CLI_BIN` must name a real executable to matter.**
  `worktrees_bin_in` ignores an override that is not absolute and
  executable. The first two "red" runs of the env-leak fix used a missing
  path and passed. `/bin/echo` made it red.
- **A sandbox shell exports `WORKTREES_CLI_BIN`**, and `worktrees_bin()`
  honours it first, so a test that spawns serve must drop it.
- **The first notice wording was wrong** for a chat already launched with
  tools when the CLI went missing later. Hence "started or resumed now".
- `wschats-check` failed on a fresh place until `nvm use` and
  `corepack pnpm install` were run in `app/` (AGENTS.md's bootstrap note).

## Verification

- Host measurements: Claude 2.1.339, scratch dir `/tmp/claude-501/mcpm`,
  `tmux -L mcpm`, `DISABLE_AUTOUPDATER=1`, `--model`. All of it was killed
  and removed afterwards.
- VM `parallels-test` (macOS 27.0.1, Claude 2.1.339), user-scope server
  removed:
  - An old conversation had no `--mcp-config`. After Close and Resume, its
    argv carried it, and its child was `worktrees mcp --mutations`.
  - It called `mcp__worktrees__idea` and listed 18 tools.
  - With the CLI hidden from PATH, the notice showed.
  - Shots: `~/.cache/worktrees/parallels/shots/e2e-05-answer.png` and
    `e2e-06-nocli.png` (not committed).
- New and changed tests, each shown red first:
  - `a_launch_carries_its_worktrees_server_and_the_opener_survives_it` runs
    both the bare line and the real pane-0 layer (`rc_launch`, `tmux::sq`,
    `$SHELL -ic`) for Fresh and Resume, with a path holding a space, a `'`
    and a `$`.
  - `the_desk_server_is_named_so_there_is_exactly_one` includes a foreign
    `worktrees` beside ours under `wt`.
  - The serve e2e and `wschats-check`.
- Gates on the final commit, all rc=0 (WORKTREES_VIEWER_JS unset for cli
  and api):
  - release build, bats (633, 0 not ok), lint
  - core 1545, cli 681, api 462, app --lib 97
  - tsc, `cargo check -p app`, wschats-check

## Follow-ups

- ROADMAP, "Chats' own worktrees server": `our_key` vs `status()`/`mcpWords`;
  a non-UTF-8 CLI path; two entries of ours.
- Chats started before this get their server only on their next resume.

## Proposed for AGENTS.md (not committed; needs the owner's yes)

> **Workspace chats and idea conversations bring their own worktrees
> server** (`desksessions::tools_config`, `AiLaunch.mcp_config`). Every
> launch, resume included, passes `--mcp-config '<inline json>'` just before
> `--name`, because the flag takes several values and anywhere later it eats
> the opener. The server takes the key of the user's own server of ours
> (`mcpsetup::our_key`), so it REPLACES that one for the session (measured on
> Claude 2.1.339: one process, no error, other user servers kept). Do not
> switch to `--strict-mcp-config`, which drops the user's other servers. The
> user-scope install is for lanes and (main), not chats. **A test's fake
> Claude finds its flags by NAME, never by position**: a new flag ahead of
> `--name` broke the serve e2e's `$2`/`$4`. A test that spawns serve drops
> `WORKTREES_CLI_BIN`, which `worktrees_bin()` honours first and a sandbox
> shell exports.
