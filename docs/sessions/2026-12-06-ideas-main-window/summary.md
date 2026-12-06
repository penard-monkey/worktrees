# Ideas in the main window, steps 1 to 4, and the review follow-ups (Ideas beta)

- **Date:** 2026-12-03 to 2026-12-06
- **Place:** `feat-ideas-main-window`, briefed by `(main)` (`.planning/brief.md`)
- **Branches:** `feat/ideas-main-window` (steps 1 to 4), `feat/ideas-acts-followup`, `fix/documents-browser-requests`
- **PRs:**
  - [#751](https://github.com/penard-monkey/worktrees/pull/751): step 1, an idea's own view in main.
  - [#754](https://github.com/penard-monkey/worktrees/pull/754): step 2, the Ideas drawer.
  - [#755](https://github.com/penard-monkey/worktrees/pull/755): step 3, idea conversations in main.
  - [#757](https://github.com/penard-monkey/worktrees/pull/757): step 4, plans, relations and the acts between ideas.
  - [#771](https://github.com/penard-monkey/worktrees/pull/771): the follow-up to #757's review, and to its review.
  - `fix/documents-browser-requests` (`a833bc56`): a test-only fix, handed to `(main)`, not merged when this was written.
  - `fix/plan-panel-short` (`bc90655f`): DROPPED, not pushed. The owner is removing the Plan button and the Plan panel (2026-12-06), so a short pane's panel no longer needs folding.
- **Release:** none from this place. 0.58.0 (#772) carries #751 to #771.
- **Design:** `docs/proposals/ideas-in-main-window.md`, with the owner's decisions of 2026-12-03 in the brief.
- **Planning files:** `planning.tar.gz` beside this summary. The logs and mutation runs are in `~/.cache/worktrees/worktrees/feat-ideas-main-window/`.

## What shipped

Everything below is behind `beta_ideas`. The old Ideas window (`app/companion/`) kept working through every step.

**Step 1 (#751): an idea is a selection of the main window.** It has a top bar, its document and an idea-only right rail, and Back and Forward know it. Unlinked ideas open on their own (`MainDoc` no longer needs a workspace). Linked ideas still open in their workspace's Ideas tab.

**Step 2 (#754): the Ideas drawer.** It opens from the rail's bulb or Cmd+Shift+I and lies over the nav column only, so no terminal resizes. It lists unlinked ideas and an "All ideas" scope, with search, New, Adopt, Rename, Remove, Combine, a File menu and drag onto a workspace (`app/src/ideas/IdeasDrawer.tsx`).

**Step 3 (#755): conversations in main.** These moved to `app/src/ideas/`: `IdeaChat.tsx`, `acterror.ts` and `ideaquote.ts`. A workspace's bulb rows open the conversation in main.

**Step 4 (#757): plans, relations and the acts between ideas.**
- `PlanPanel.tsx` and `IdeaRelate.tsx` moved to `app/src/ideas/`.
- The acts (Relate, Merge, Split, Extract, Combine, Make a plan, Link to workspace, Start, Link a place) go through a host-neutral hook, `app/src/ideas/useIdeaActs.tsx`. Main, a workspace's docs and the pop-out `IdeaWindow` all use it.

**#771, the review of #757 and its review:**
- **An act shows its result at once and keeps the editor.**
  - `MainDocApi.adopt` → `Session.adopt` → `editor.replace(content, keep)`. Keep is ONE minimal change dispatched with `Transaction.addToHistory.of(false)`, so the caret, the selection and Undo carry over it.
  - The keyboard goes back to the editor when the act's dialog took it (only if focus is on `body`).
  - This is in `app/src/doc/{MainDocument.tsx,ideasave.ts,editor.ts}`.
- **A Merge, Combine or Undo saves the other idea wherever it is open first.**
  - That means another pane, another window, or the Ideas window. If an idea cannot be saved, the act refuses with the holding window's words.
  - The mechanism is `app/src/doc/holders.ts`. Each window publishes the ideas it holds under `wt.ideas.held.<window>` with a 5 s beat. An ask goes out on `wt.ideas.drain`, and each window answers on `wt.ideas.drained.<window>`. A holder that does not answer within 5 s refuses the act.
  - `useDoc` registers every idea document as a holder. The Ideas window's own Merge, Combine and Undo drain too (`Companion.tsx`, `drainHeld`).
- **Undo is shared and checked** (`app/src/ideas/actrules.ts`).
  - The record lives in localStorage (`wt.ideas.undo`, 30 min), so a merge done in a pane window can be undone where the survivor opens.
  - Undo refuses after a later edit (by mtime), and when a source it would recreate is live again.
- **Merging into an idea that is popped out** moves main to that idea's "In its own window" card instead of leaving main on the removed idea. The act's landing passes `follow` to `showIdea`; a click on a link to the popped idea still only brings its window forward.
- **Smaller fixes:**
  - `.ix-filter` moved to `acts.css`.
  - The drawer's Relate or Merge on a popped-out idea is sent to that window (`wt.ideas.act`).
  - A pane window offers no acts with the beta off.
  - The launch restore leaves an open idea alone.
  - Start says the engine's reason.
  - A failed Undo record no longer skips the navigation.

**`fix/documents-browser-requests` (`a833bc56`), test only:**
- `documents-browser.mjs` watches requests to tell whether the editor was fetched (see the dead ends). With it the suite is 200 ok in both engines. Its two remaining failures are the 900×600 layout cases: since #757 the Plan panel takes 180 px and leaves the editor about 140 px. They go away with the Plan panel.

**Dropped: `fix/plan-panel-short` (`bc90655f`).** It folded the plan panel in a pane under 450 px tall. `(main)` stopped it the same day because the owner is removing the Plan panel from the UI. The branch was never pushed.

**Tests added:**
- `app/scripts/holders-check.mjs`: windows on a virtual clock.
- `app/scripts/ideas-acts-check.mjs`: the Undo and ask rules, driven.
- `app/scripts/ideas-acts-main-browser.mjs`: 23 cases × Chromium and WebKit, including real pane windows and the Ideas window as a popup.
- The text-match assertions in `ideas-relate-check` and `plans-check` were deleted for passing with dead code.

## Decisions

- **Cross-window coordination is localStorage plus storage events, not a new engine row.** The brief forbade a serve row without asking first. `handoff.ts` already used this pattern, and every window (main, the pane windows, the Ideas window) shares one origin. The protocol fails closed on a window that holds an idea and does not answer, and fails open on one whose list has gone stale (15 s); the latter is in ROADMAP.
- **A merge into a popped-out idea lands main on that idea's card, not on the Ideas list.** The card is what main already draws for a popped-out idea that is open, and it offers Show and Bring back.
- **`replace(keep)` is used only for an act's own answer and for rename.** A conflict's "Reload theirs" still replaces the whole state, because carrying undo history across someone else's text would let Undo rebuild text the person chose to drop.
- **Focus goes back to the editor only from `body`.** Focus that a person moved elsewhere (the plan panel, the chat) stays where they put it.
- **The ideas browser scripts stay out of the gates.** No `*-browser.mjs` is in the Makefile or CI, because they need a mock server and Playwright. Adding one is a policy call for `(main)`.

## Dead ends / gotchas

- **The page's resource timing list holds 250 entries, and the dev server fills it.** `documents-browser`'s "the editor is fetched" check read `performance.getEntriesByType("resource")`. Under vite every module is its own request, and #755's extra modules filled the list (22 overflow events measured) before the editor was ever fetched. Four cases failed with the editor on screen. To check for a fetch, record requests with `page.on("request")`.
- **Session.adopt alone did not keep the caret.** `editor.replace` called `setState`, which drops the undo history and keeps the selection by absolute offset. A Relate rewrites the frontmatter ABOVE the text, so the selection slid (`'ma'` where `'pt'` was selected). The fix is a minimal prefix/suffix change, kept out of history. Offsets equal positions only with `\n`, so CRLF documents keep the old replace.
- **Playwright's `waitForFunction` does not await an async predicate.** It returns a Promise, which is truthy, so the wait passes at once. Poll from node instead.
- **Chromium throttles a background page**, so a pane window's answer to an ask arrived late and the test read the file too early. Same fix: poll from node.
- **A page made by `browser.newPage()` cannot open another page through its context** ("Please use browser.newContext()"). Open the second window with `window.open` and `page.waitForEvent("popup")`; it then shares localStorage, which is what a cross-window test needs.
- **In the Ideas window the acts are header buttons, not menu items**, at any width over 420 px. `doc-menu-open` is not there.
- **The launch-restore race could not be made red in the mock.** A knob that delayed `workspaces_list` passed with the fix reverted: StrictMode's double mount and the order of snapshot, settings and list never let the second step fire after an idea was opened by hand. The case and the knob were deleted rather than kept as a test that cannot fail.
- **A mutation run must restart the mock.** HMR is dead inside `.worktrees/`, so a vite started before an edit serves the pre-edit file. Every mutation here ran on its own vite on port 1479 with `--force`, and the source was restored by editing it back.
- **Bisecting without moving the place's branch:** `git archive <rev> app … | tar -x` into the scratchpad, a symlink to `app/node_modules`, a vite on a spare port, and the suite run from the export. It took five steps over 21 commits and touched nothing in the place.

## Verification

- **Each step:** `tsc --noEmit`, both bundles (`pnpm build`: main and companion), every `app/scripts/*-check.mjs` from the repo root, and the ideas browser suites in Chromium and WebKit. Steps 2 and 4 also ran `cargo check` and the app crate's lib tests after merges that touched Rust.
- **Last full run** (`bc90655f`, the dropped branch, gate slot; `a833bc56` alone then ran documents: 200 ok, the 2 Plan-panel layout cases failing):
  - 120/120 checks.
  - documents 204 ok.
  - ideas 146.
  - ideas-acts-main 46.
  - pane 152.
  - plans 124.
  - ideas-sessions 152.
  - idea-conv-error 128.
  - documents-float 84.
  - workspace-idea-convs 70.
  - beta 52.
  - ideas-drawer 18.
  - quiet-chrome 16.
  - ideas-chat-main 14.
  - ideas-workspaces 10.
  - ideas-main 8.
  - plan-usage passed.
- **Red first.** Every new case was shown failing by a mutation of the code it guards, in both engines: 13 mutations in #771's first round, then N1 to N7, then P1 to P3 on the dropped branch (`mutate.log` in the cache dir).
- **Not run anywhere:**
  - A real app between real windows. This covers the cross-window save, Undo seen from another window, and the timers of a hidden or occluded pane window.
  - Native timing of a person's save in step 1. The sandbox launch only proved no panic.

## Follow-ups

- `fix/documents-browser-requests` waits for `(main)` to push it.
- Removing the Plan panel should leave documents-browser's two 900×600 cases passing; if it does not, they are the next thing to look at.
- In ROADMAP:
  - the stale beat of a hidden window;
  - the untested launch-restore fix;
  - the cross-window save never run between real app windows;
  - the smaller review nits.
