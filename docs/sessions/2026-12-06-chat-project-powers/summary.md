---
title: "Chats carry an idea to running projects (2026-12-06)"
---

# Chats and idea conversations carry an idea to running projects

- **Date:** 2026-12-06
- **Place:** `feat-chat-project-powers`
- **Branch:** `feat/chat-project-powers` → [#779](https://github.com/penard-monkey/worktrees/pull/779), squash-merged as `606485af`
- **Release:** none yet (CHANGELOG `[Unreleased]`, behind the Workspace chats and Ideas betas)
- **Brief:** `(main)`'s, owner David's ask of 2026-12-06; design in `docs/proposals/workspace-chat-powers.md` §11
- **Planning files:** `planning.tar.gz` beside this summary

## What shipped

- **One-click project requests.** A chat (or idea conversation) asks with MCP `request_project` (clone / create / add). The new console-only row `project_request_approve` (`crates/worktrees-api/src/projectrequests.rs`, `approve_in`) does the whole act:
  - clone into the client's default folder, or `git init` plus `.gitignore` plus a first commit, or take the folder;
  - register it and link it to the workspace with `added_by` (`worktrees_core::workspaces::AddedBy`);
  - answer the request `done`, or `partial` when the link failed, so a second click finishes the membership and never clones twice.

  Serve's poll pushes `workspaces:requests` (a console, snapshot event). The app shows a toast or a system notification, a card in the asking conversation and the Overview, and "added by Chat 1" (`app/src/ProjectRequests.tsx`, `App.tsx`).
- **Acts at once, reads live.** `workspacechats::answered` gates acts on the workspace as it is now, never on the launch record. The engine owns `<workspace folder>/.claude/settings.json` (`write_live_rules_at`, merged, `fsx::write_atomic`), which Claude reloads live, so a new project is read at once too.
- **Idea conversation mode** (`crates/worktrees-cli/src/mcp/ideamode.rs`):
  - pinned by `WORKTREES_IDEA_CONVERSATION` (`ideasessions::conv_env`);
  - scoped to its idea, the ideas it made (`Conversation::made`), its idea's plans and the workspaces that link its idea;
  - starts lanes, messages places and chats as `idea:<idea>/<conv>` (no inbox), asks for projects and makes workspaces;
  - never starts a workspace chat.
- **Wake:** an idea conversation's message wakes an idle workspace chat (`workspacewake::idea_sender`, owner's yes of 2026-12-06).
- **Fixed (pre-existing hole):** a chat could write `<ws folder>/.claude/` (rules and hooks it reloads live). Chats and idea conversations are now denied Edit there; idea conversations are also denied their records, `.history/` and the workspaces folder. Both launches fail closed when a path can't be named in a rule.
- **Start texts and instructions** for both modes; no text points to the Plan button #776 removed.

## Decisions

- **Ask + notify, not a direct add** (owner via `(main)`): the approval gate stays with the person; one click keeps it cheap.
- **The engine owns `settings.json`, not `settings.local.json`:** Claude writes the person's "don't ask again" answers into the local file. The engine merges its rules and keeps the person's keys, and it refuses in words a file it can't read as settings.
- **No workspace chat start from an MCP server:** a chat's start is serve's (life lock, memory commit, fold registry).
- **An `add` must name a repository's own root** (review M2): otherwise one click linked a bigger repo, or the checkout behind a linked worktree, that the card never named.
- **Approve re-checks the stored record** (review S1): it's a plain file any shell can write.
- **Never invent a git identity** for the person's first commit: refuse in words before anything is made.

## Dead ends / gotchas

- **Claude reloads a cwd `.claude/settings*.json` live** (2.1.337, measured), while inline `--settings` are fixed. That made live reads possible, and it was also the security hole.
- **The Edit deny follows case and links** (measured, `claude -p`, acceptEdits): `.Claude/…` was refused, and so was a write through a symlink to `.claude`. A symlink to an undenied folder was written. Bash is not covered by an Edit rule.
- **A test whose "failure" rewrote the file moved its stamp,** so the poll's retry rule passed with the retry deleted. Fail the read with `chmod 000`, which leaves mtime and length alone.
- **CI's ubuntu runner has no git identity:** the `create` tests failed with "empty ident name". Tests now pass their identity through `ApproveOpts.git_env`, never the process env (parallel tests share it). `user.useConfigOnly=true` makes "no identity" the same on every OS: macOS otherwise guesses `user@host`.
- **Test helpers that used an unnamable root** (`/no/ws*s`) to keep fixed denies out broke once the deny failed closed. The helper now strips the fixed denies instead.

## Verification

- Every new test was shown red by a mutation, then green. One (the poll retry) survived its first mutation and was rewritten.
- Gates on the rebased head (`280f4d43`): bats 624/624, lint clean, core 1487, cli 611 + integration, api 429 + integration, app 96, tsc, every `*-check.mjs`. After the identity fix and the merge (`4c5024c9`): `cargo check --workspace --all-targets`, tsc, and api 434 + integration. CI green on #779.
- `project-requests-browser.mjs` against the mock, in Chromium and WebKit: toasts, the hidden-window notification, Open → chat, the in-chat card, one-click Approve, a second approve refused, "added by Chat 1".
- VM e2e by `(main)` on the macOS VM (branch build): the findings are in ROADMAP.

## Proposed for AGENTS.md (not committed; `(main)` puts them to David)

1. Wake paragraph: "…and only for a PLACE's message or an idea conversation's (`idea:<idea>/<conv>`, the owner's yes of 2026-12-06; it has no inbox, so no chain): another chat's waits in the count…"
2. "An idea conversation's server is `mcp/ideamode.rs`, pinned by `WORKTREES_IDEA_CONVERSATION` and the `.desk` record. It acts only in the workspaces that link its idea, never starts a workspace chat, and its messages go one way."
3. "Claude reloads `<cwd>/.claude/settings.json` live (2.1.337), so a desk session's own `.claude/` is the engine's: written by `workspacechats::write_live_rules_at` (merge, never blind), and every desk launch denies Edit under it. Never give a chat or idea conversation a write rule there."
4. "Acts and reads are two questions (`workspacechats::Answered`): acts follow the workspace now; reads follow the launch's rules plus the live file."

## Follow-ups

See ROADMAP: "Project requests: what the review left open" and "Idea conversations: what the VM e2e found".
