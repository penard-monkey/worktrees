# The Plan button and Plan panel removed, UI only (Ideas beta)

- **Date:** 2026-12-06
- **Place:** `feat-plan-ui-off`, briefed by `(main)` (`.planning/brief.md`, the owner's decision of 2026-12-06)
- **Branch:** `feat/plan-ui-off`
- **PR:** [#776](https://github.com/penard-monkey/worktrees/pull/776), squash-merged as `775dec1d`, with the review's fixes folded in
- **Release:** none from this place
- **Planning files:** `planning.tar.gz` beside this summary. Screenshots (before/after, Chromium and WebKit) are in `~/.cache/worktrees/worktrees/plan-ui-off/`.

## What shipped

The app no longer has a Plan button or a Plan panel. Everything behind it stays: plan documents, the workspace's `plan` field, and a workspace chat's plan tools (`plan_read`, `plan_make`, `plan_add_*`, `plan_start`, `plan_link_place`, `workspace_set_plan`, `workspace_from_plan`) in dispatch, `ipc.ts` and the mock. `plans-check.mjs` now guards that no UI calls them.

- **Removed:** Make a plan (the main window's acts, the Ideas drawer, the Ideas window), `PlanPanel`, `PlanStrip`, the plan pickers, Set as workspace plan, the workspace's Plan tab and the Overview's Work and plan cards, the plan drag onto a workspace in the nav, and `app/src/StartWork.css`.
- **Mock:** `mockBriefs`, its write in `plan_start` and `__mock.placeBriefs` went; the plan rows stay.
- **A plan document now** opens from the drawer and the Ideas window as an ordinary document tagged "plan", with Read, Edit and History. Its related chips say "plan" / "in this plan".
- **Ideas window drag** (`app/companion/Companion.tsx`, `resolve`): a plan dragged onto an idea, or an idea onto a plan, opens the same Relate / Merge chooser as two ideas. The old "add the idea to the plan" drop is gone.
- **Ideas-only Overview** (`app/src/WorkspaceOverview.tsx`): the reference column (Requests, Chats, Ideas, Projects) moves into an open dock only when workspace chats are on (`toDock = props.chatsOn ? props.dock : null`). With chats off it is all the Overview has, and the centre would be empty.
- **Stale notes:** `crates/worktrees-core/tests/fixtures/plans/README.md`, the doc comment in `plans.rs`, and the comment at `App.tsx` that reasoned from the panel.
- **Checks:** `workspace-view-browser.mjs` rewritten without the plan, plus a new part, `ideasOnly`. `ideas-workspaces-browser.mjs` has a new drag check (Chromium only). The text checks that held the removed UI were updated.
- **CHANGELOG**, `[Unreleased]` → `### Changed`: the app no longer reviews, starts or links work items, and no longer shows or sets a workspace's plan. A workspace chat still does both.

## Decisions

- **`DockTab "plan"` (PlanPane, a place's `task_plan.md`) stays.** It is planning-with-files, a different feature that shares the word.
- **No `ui-state.json` key was retired** (the brief, and AGENTS.md's downgrade rule).
- **A plan joins the Relate / Merge drag instead of losing every drop** (the review's ask). With no panel, a plan is a document like any other there.
- **The empty dock with chats off was left alone.** With chats off and the dock open on Overview, the dock now shows an empty panel with only its "OVERVIEW" header. Hiding or closing it changes how the dock opens, which is beyond the fix. It is in ROADMAP.
- **`ProjectRequestsCard` and project requests** were left to `feat/chat-project-powers` (#779).
- **`wsmode.rs` wording** was left alone, as asked.

## Dead ends / gotchas

- **Playwright's WebKit synthetic mouse drag never opens the Companion chooser, even idea onto idea.** Chromium does. The new drag check runs in Chromium only and says why. The WebKit side has not been seen working through any synthetic drag.
- **A comparison server on HEAD from `git archive`** needs `.nvmrc` and `../Cargo.toml` (vite.config.ts reads it) added to the archive. pnpm's dependency check refuses a symlinked `node_modules`, so run `VITE_MOCK=1 ./node_modules/.bin/vite` directly.
- **`pane-browser.mjs` reads `PANE_MOCK_URL`** (default `:1477`), not `IDEAS_MOCK_URL`. Pointed only at the other, it fails to connect.
- **The `setResourceTimingBufferSize` workaround in documents-browser** was dropped on the rebase in favour of main's request watch (#774).

## Verification

- `tsc --noEmit` clean; `cargo check -p app -p worktrees-core --all-targets` clean; all 120 `app/scripts/*-check.mjs` pass.
- New checks shown red first:
  - `ideasOnly` read "dock,dock" in both engines with the old `toDock = props.dock`.
  - The Companion drag check failed with `Companion.tsx` set aside.
- Browser suites against the mock, Chromium and WebKit:
  - Pass: documents (198/0, both engines), ideas-workspaces (11/0), ideas-acts-main (all), ideas-main (8/0), pane (152/0), workspace-place (120/0).
  - workspace-view (254/4), workspace-fold (174/2) and workspace-chats (318/2) fail only in parts that fail on main too (ROADMAP).
- The app itself was not run: the brief forbade driving the owner's app or `sandbox.sh --app`.

## Follow-ups

In ROADMAP: the empty Overview dock panel with chats off, and the three browser parts that fail on main.
