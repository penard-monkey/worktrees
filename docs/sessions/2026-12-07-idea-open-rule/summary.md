# Clicking an idea in the Ideas list opens it where it belongs (Ideas beta)

- **Date:** 2026-12-06 to 2026-12-07
- **Place:** `feat-idea-open-rule`
- **Branch:** `feat/idea-open-rule` (squash-merged as c248c2d7)
- **PR:** #785
- **Release:** none (under `[Unreleased]`)
- **Planning files:** none (the brief was `.planning/brief.md`, which stays with the place)

## What shipped

The owner's rule of 2026-12-06 for a row of the Ideas list (`app/src/ideas/IdeasDrawer.tsx`):

1. **An idea linked to a workspace** opens in that workspace, on its Ideas tab, and the list closes (⌥ keeps it
   open). If it is linked to several, it opens in the workspace shown most recently in this window; if none of
   them has been shown, in the first in workspace order. The row's linked line marks the chosen one with `←`
   (`data-testid=drawer-opens-in`); the ⋯ menu says "Open in <workspace>".
2. **An idea with no link** opens on its own, as before, and the list now **stays open** until it is closed.
3. **A plan document that is a workspace's plan** (`WsDef.plan`) opens in that workspace's Ideas tab. The tab's
   "open but not linked" row shows a `plan` tag and **no Link button** (`WorkspaceFrame.tsx` `IdeasSide`,
   `openPlan` from `workbench/WorkspaceContent.tsx`): core refuses a plan as a linked idea, so that button could
   only fail. Any other plan opens on its own. `App.tsx`'s `openDocHere` follows the same rule.
4. An idea that is popped out still only brings its window forward (`showIdea`), never a second editor in main.

- The rule itself: `app/src/ideas/opento.ts` (`openTo`, `shownWs`; no imports).
- Recency: `wsRecent` in `App.tsx`, a ref updated by an effect on `wsShown?.id`. It is in memory only, so it starts
  empty at every launch.
- Tests: `app/scripts/ideas-drawer-browser.mjs` gains `linkedOpensInWorkspace`, `unlinkedKeepsList` and
  `planOpensInWorkspace`. `listing` and `mirroredAndProjects` now expect the new rule.
  `ideas-acts-main-browser.mjs`'s `drawerAction` now expects the list still open after `boot`.

## Decisions

- **Plan rows stay in the Ideas list** (brief point 4). A linked plan opens in its workspace; any other plan opens
  as a document. This was the smaller change: since #776 a workspace shows its plan nowhere, so "shown only
  inside its workspace" would mean building a new plan surface there. An unlinked plan would also then appear
  nowhere at all. With the plan bar gone, a plan opened on its own is an ordinary document (Read, Edit, History,
  relate or merge by drag), not a dead end.
- **Opening a linked idea closes the list; opening an unlinked one keeps it open.** The rule states the second
  case. For the first, the person has gone to a workspace, and the nav under the list shows where they went.
- **Recency is per window and not saved.** The nav history was the only record of which workspaces had been
  visited, and it is not persisted either. Saving it would need a new `ui-state.json` key; the brief said to
  propose, not over-build.
- **The marker is shown only when there is a choice** (more than one linked workspace), in `--txt-hi`, not an
  accent colour: the accent tokens are fills, not text (AGENTS.md).

## Dead ends / gotchas

- **Changing what a click does breaks other checks' boots.** `ideas-acts-main-browser`'s `boot` opens an unlinked
  idea from the list; with the list now staying open, `drawerAction`'s next rail click TOGGLED it closed and the
  case timed out waiting for the drawer. Run every check that drives the drawer, not only the drawer's own.
- **Red-first without a stash:** the edited `app/src` files were tarred to the scratchpad, `git checkout -- app/src`
  put the old code back, the mock was restarted (HMR is dead inside `.worktrees/`), and the new cases failed in
  both engines. The tar was then restored, the files touched and the mock restarted again.
- No `playwright` in `app/`: the checks take `PLAYWRIGHT_MODULE`, pointed at a copy installed in the scratch dir
  (`~/.cache/worktrees/worktrees/feat-idea-open-rule/node_modules`).

## Verification

- tsc and `cargo check -p app` were clean. All 120 `app/scripts/*-check.mjs`, run from the repo root, passed.
- Ideas browser checks, Chromium and WebKit, against a forced mock on :1478, all exit 0 with no failures
  (counts are passing lines):
  - ideas-drawer 22/22
  - ideas-acts-main 42
  - ideas-browser 146
  - ideas-pane 88
  - ideas-sessions 152
  - ideas-main 8
  - ideas-workspaces 11
  - idea-conv-error 128
  - idea-conv-icon 18
  - workspace-idea-convs 70
  - ideas-chat-main also exits 0 with no failures
- The 5 changed or new drawer cases were shown red on the old code first, in both engines.
- Not driven in the real app or on the VM.

## Follow-ups

These are from Fable's review of #785 and are in ROADMAP.md:

- The `←` marker can lag one render: `wsRecent` is updated in an effect and read during render. The click itself
  reads the ref at click time and goes to the right workspace.
- The drawer can show a wrong "text that is not saved" notice in two cases. When the idea is popped out,
  `showIdea` brings its window forward and returns false. When `showWs` loses a race to a newer click, it also
  returns false.
- `linkedOpensInWorkspace` cannot tell "most recently shown" from "currently shown". It also checks that some row
  carries an Everything marker, not specifically A's row.
- Point 4 above (a popped-out linked idea brings its window forward) has no test.
