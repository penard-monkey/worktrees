---
title: "Where you left off becomes a recap (2026-12-09)"
---

# Where you left off becomes a recap

- **Date:** 2026-12-09
- **Place:** `feat-left-off-recap`
- **Branch:** `feat/left-off-recap`, squash-merged as #795 (`22869879`)
- **Release:** none yet (CHANGELOG `[Unreleased]`, Where you left off beta)
- **Planning files:** `findings.md` only (design and "as built"), in
  `planning.tar.gz` beside this file

## What shipped

The "Where you left off" panel (beta `beta_left_off`) was a ranked list that
showed nothing after a day away. It is now a recap of what the person was
doing before they left. It is built by template from what is on disk: no
model, and no agent started.

- **The visit log**, `crates/worktrees-core/src/visits.rs`. The file is
  `<config_dir>/left-off-visits.jsonl` and holds append-only events
  `{at, until, kind:"visit", target}`, where the target is a place, a
  workspace chat or an idea conversation.
  - Serve writes it, through the console-only row `note_visit {target, dwell}`
    (`serve/dispatch.rs`, `worktrees-api/src/digest.rs`). An agent never
    writes it, and it never goes into `ui-state.json`.
  - Serve's clock dates every event. The client sends only `dwell`, clamped
    to 0..12 h.
  - Appends use `O_APPEND|O_NOFOLLOW|O_CLOEXEC`, mode 0600. A torn last line
    gets a newline before the next event.
  - Compaction runs through `fsx::write_atomic` past 1 MiB. It keeps 14 days,
    then drops the oldest lines down to half that size. One process mutex
    covers appends and compactions.
- **The recap**, `crates/worktrees-core/src/recap.rs`. Up to 6 entries from
  the 24 h before `since`, each with at most 3 lines:
  - "You asked";
  - where the agent got to (reply line, waiting, working, finished, failed);
  - what needs the person, or else the plan phase.

  A line under the entries counts what happened elsewhere. An entry needs the
  person's own witness: a visit, a seen stamp, or their own prompt.
- **The readers.** Claude, Codex and Kimi logs go through `turns`. pi has no
  reader, so a pi entry shows its state only. Workspace chats and visited idea
  conversations go through `workspace_turns` / `idea_turns`
  (`worktrees-api/src/digest.rs`, `desk_candidates`, `desk_talk`).
- **The app.**
  - `app/src/visits.ts` is a pure scheduler: first report after 15 s, then
    every 5 min while the window has focus, then once on leaving. Hidden time
    does not count.
  - `app/src/LeftOffPanel.tsx` (`RecapItem`, `useVisits`) and `App.tsx`
    (`openRecap`) draw the recap in the panel and on Home. **What else** opens
    the ranked list.
  - `leftoff.ts` dropped the `changed` gate. A return opens whenever there is
    anything to say, once per day.
- **The audit log.** `note_visit` is in audit.rs's `CONSOLE_PRESENCE` and
  writes no audit record.
- **The send label.** `messages::send_label` / `is_send_label` hold the one
  copy of MCP `send`'s label (mcp.rs `attributed` uses it).
- **`digest::newest_transcript`.** It skips SDK children's transcripts
  (`entrypoint: sdk-*`) and is shared by the digest and the recap.
- **AGENTS.md.** A transcript's newest user line is not always the person's.
  Notices, engine openers, `ops::BRIEF_OPENER`, either wake line and MCP
  `send`'s label are excluded. The owner said yes on 2026-12-09.
- **Docs.** ROADMAP has three entries: the timeline and the model summary
  (queued by the owner), "Recap: what the review left open", and the pi
  reader. `docs/proposals/where-you-left-off-plan.md` gained "Stage 1b".

## Decisions

- **Event-shaped, append-only visits, written only by serve** (the owner).
  The log is meant to become the first kind of the queued TIMELINE, and an
  append-only file of events can grow into it. Serve dates the events because
  a client clock cannot be trusted.
- **Existing sources only, no model text** (the owner: "it can't just ignore
  what we were working on"). The plan line is the only agent-written input,
  and it is dropped quietly when missing.
- **The person's witness decides an entry, never agent activity.** Otherwise a
  busy lane the person never opened would fill the recap.
- **A harness with no readable log still gets an entry, with its state only**
  (the owner's rule; a test covers pi).
- **`note_visit` makes no audit record** ((main)'s preference after the Fable
  review). It records presence, not an act, and an idle visible window would
  otherwise write about 288 chained lines a day. The body still refuses any
  caller but the console.
- **A window without focus keeps its stay but sends no repeats.** AGENTS.md
  says a visible, unfocused window is still being read. The end report still
  covers the whole stay.
- **The CLI's `worktrees digest` has no recap.** It has no Ctx config dir for
  the visit log. Left as is.

## Dead ends / gotchas

- **The engine's own lines read as "You asked".** The VM run showed an idea
  conversation's entry quoting the wake line ("[worktrees: 1 new message for
  this conversation …]"). The review then found MCP `send`'s label (Codex,
  pi and kimi record it as a user turn) and an SDK review child's prompt
  (`claude -p` writes its own transcript in the same folder, often the
  newest). Each one is now excluded, and each has a test.
- **The "torn line" test caught a real bug.** A torn last line swallowed the
  next append. The fix prepends a newline, and it needed the file opened
  `read(true)` as well, or `read_exact_at` fails on a write-only handle.
- **The race was real, not theoretical.** Compaction (read, then rename)
  without a lock kept 52 of 480 lines in an 8-thread stress test.
- **The recap fixture had no hint.** A real card always carries
  `last_active`/`worked`, and the first fixture left them out, so the
  candidate was never in the pool. Test fixtures should be shaped like what
  production builds.
- **The dispatch count tests** (`the_table_has_every_command_once`,
  `every_row_has_one_base_group…`) must move with any new row: 337 rows,
  148 console.
- **Headless WebKit throws an xterm `_renderer.value.dimensions` page error**
  in the mock harness. It is harness noise, unrelated to the recap.
- **AGENTS.md conflict on merge.** (main) kept the idea-wake paragraph and
  this note together ("either wake line").

## Verification

- Every new test was shown red first, either against the old code or with the
  rule it guards deleted. There were 8 core mutations, 3 api mutations,
  3 `visits-check` mutants, and the new `leftoff-check` and
  `leftoff-wiring-check` cases run against HEAD's files.
- Gates through the gate slot, all green on the final commit:
  - release build (fresh);
  - bats (0 not ok), `make lint`;
  - core 1563, cli 647, api 444, `app --lib` 97;
  - tsc, `cargo check -p app`, `check --workspace --all-targets`;
  - every `app/scripts/*-check.mjs`, from the repo root.
- Mock (Playwright WebKit, `?beta=left_off&away=14`): the panel and Home show
  the recap, and **What else** shows the ranked list. A place click selects
  the place, and a chat click opens the chat. Visits were reported with
  `dwell` 15.
- Real app in the macOS VM (`parallels-test`): this build (0.59.0) installed.
  - Used two jf-site lanes and the Jellyfin idea conversation (5 visit events
    written).
  - Shifted the log back 8 h, set `left_off_last_active` to 7 h ago, and
    reopened.
  - The panel opened by itself with 3 entries, Home showed the same, and
    `left_off_shown_day` was written.
  - Clicking the idea entry opened its conversation.
  - Re-checked after the wake-line fix.
  - Screenshots are in
    `~/.cache/worktrees/worktrees/feat-left-off-recap/vm-recap-*.png`.
  - The VM keeps this build installed.

## Follow-ups

- ROADMAP "Recap: what the review left open (2026-12-09)":
  - the away count's window;
  - a private project's visits;
  - an api test that reaches the real tmux;
  - pop-out windows;
  - the visit log's mode and regular-file check;
  - "Generate plan" shown as "You asked";
  - group chat's *Use these* line. Decided: it is the person's click, so it
    keeps counting as their witness; only its words change.
- ROADMAP "the timeline, then a model's summary" (the owner): (a) a
  serve-written event log and a "what happened today" view; (b) an optional
  model summary, with this recap as its fallback.
- pi has no `turns` reader, so its entries show state only.
- Plan lines are untested in a real app: no VM place had a plan.
