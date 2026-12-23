---
title: A clipped permission that says why it asks — 2026-12-23
---

# A clipped permission that says why it asks

- **Date:** 2026-12-23
- **Place:** `fix-clipped-prompt-reason`
- **Branch:** `fix/clipped-prompt-reason`
- **PR:** [#820](https://github.com/penard-monkey/worktrees/pull/820), squash-merged as `0f62c727`
- **Release:** none yet (under `[Unreleased]` → Fixed)
- **Planning files:** `planning.tar.gz` (a few words trimmed for the public repository)

## What shipped

A Bash command taller than Claude's pane, with Claude's reason for asking
under it, can now be answered from the chat and from a paired device. Before
this the host could not read the prompt and offered no choices.

- `crates/worktrees-core/src/prompt.rs`:
  - `clipped` takes the nearest column-0 dashed rule above the question as the
    box's end. It used to need that rule directly above the question, and
    Claude 2.1.357 draws a Bash reason between the two.
  - `Modal.why` holds the reason, a row each (`why_rows`). Under a Bash box,
    any row counts. Above an edit's or a creation's box, only two shapes do
    (`edit_reason`): a hook's block and a symlink's.
  - `more_above` reads the marker's ` · flagged by a hook`.
  - `Clipped::agrees` says no when no row of the box is on screen.
- `crates/worktrees-api/src/agents.rs`: `agent_prompt` sends `why`. A whole
  prompt with a reason is sent without `asked`, because a client that draws
  from `asked` would leave the reason out.
- `app/src/chat.ts` (`whyUnsaid`) and `app/src/ChatPane.tsx`: the chat adds a
  line for a reason its rows do not already show.
- Fixtures: `crates/worktrees-core/tests/fixtures/claude-screen/2.1.357/reason/`,
  real captures, with a README that says where each reason sits.

## Decisions

- **The reason never helps a prompt agree with its call.** It is kept apart
  from the command's rows, so it cannot vouch for a command.
- **An unknown shape above an edit's box is not `why`.** The file's path is
  drawn there too, at the same indent, and the agent picks the path. Unknown
  rows stay in `lines`.
- **Not in AGENTS.md yet.** A rule is proposed under Follow-ups; the owner has
  not been asked.

## Dead ends / gotchas

- **The first `why` could be forged.** It took any row above the box that began
  with `│` or `This will modify `, so a file named that way was shown as
  Claude's own reason. Review found it before the merge.
- **Stricter prefixes alone do not fix that.** A path can begin with
  `│ Hook PreToolUse:` or be named `via a symlink`, and a long path wraps, so
  its later rows can begin with anything. Each block is therefore held to its
  place as well as its words, and a hook's `│` must be dim on a styled screen.
- **A clipped edit loses its reason off the top.** For a hook's, Claude says so
  on the marker row. For a symlink's, neither the screen nor the hook record
  says anything.
- **A test row wider than its fixture's screen breaks the read.** The width is
  taken from the widest row, so an 81-column row in an 80-column capture stops
  the rules from counting as full width.
- **Breaking each condition on its own found an untested one:** the hook
  block's place under the title. It has a test now.

## Verification

- Every gate passed on the merged code: release build, `make test` (646 bats
  tests), `make lint`, the core, cli, api and app crates, `cargo check -p app`,
  `tsc`, and every `*-check.mjs`. `0f62c727` has the same tree as the commit
  they ran on, so they were not rerun for this archive.
- The forged-path test failed on the old code. It also fails with any one of
  the seven conditions tried removed.
- Each of the three new `chat-keys-check` assertions failed once with its code
  broken.
- The chat card was looked at in Chromium and WebKit against the mock.
- **Not done:** a real iPhone, the real Mac app. The PR was merged without
  GitHub's macOS checks, because no runner was free.

## Follow-ups

In ROADMAP.md, "A permission's reason: what is still open". Also, for the
owner to decide, a proposed AGENTS.md rule: *Claude 2.1.357 draws a Bash
permission's reason under the box and an edit's above it, beside the
agent-chosen path. `why` reads only captured shapes there, and a whole prompt
with a `why` is sent without `asked`.*
