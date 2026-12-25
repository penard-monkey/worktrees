---
title: A phone layout for the web edition — 2026-12-24
---

# A phone layout for the web edition

- **Date:** 2026-12-24
- **Place:** `feat-web-edition-layouts`
- **Branch:** `feat/web-edition-layouts`
- **PR:** [#828](https://github.com/penard-monkey/worktrees/pull/828), squash-merged as `214f5977`;
  then [#837](https://github.com/penard-monkey/worktrees/pull/837), `cbf3c993` (below)
- **Release:** none yet
- **Planning files:** `planning.tar.gz`
- **Findings and proposals:** [Layouts for the web edition](../../proposals/web-edition-layouts.html)

David asked for "a proper layout for iPhone and iPad and then the regular web".
The web edition was walked at all three sizes, the findings written down, and
the iPhone layout built. **iPad and the desktop browser are the next step.**

## What shipped

**The phone layout** (a touch screen under 600 wide, or a phone on its side)

- `app/src/phone.ts`, `PhoneShell.tsx`, `PhoneTerm.tsx`, `App.tsx`: one thing
  on screen at a time, a bar with Places, Agent, Files, Terminal and More,
  every right-click menu behind ⋯ or a long press, a row of terminal keys,
  scrolling by finger, and the page kept above the keyboard.
- Which panel is open, and Chat or Terminal, are the page's own. The Mac app's
  settings are not written.

**For every device, the Mac app included**

- `app/src/settings.ts`, `set_settings` in `crates/worktrees-api/src/ops.rs`:
  a save changes only what that window changed. The page merges and still
  writes the file whole; the host refuses a save made from an old copy
  (`settings-changed`), and the page merges again.
- Each window opens on the place it was last on itself (`wt.lane` in its own
  storage). The host's "last used" is asked only when it has none.
- With a mouse in a narrow window, a click on Places no longer closes the list
  that the hover had just opened.

**Chat links (#825) on a phone**

- A `#chat=` link shows its chat past the phone's last place, an open panel,
  the More sheet and a place left on Terminal.
- After a link followed in an open page, the browser's Back and Forward work,
  also after a reload (`history.state` holds the link and where the window was).

## Decisions

- **Touch and size together decide what a phone is.** The Mac app at 200% zoom
  is 450 wide, and an iPad is a finger on a large screen. The screen's shorter
  side tells a phone turned sideways, because a keyboard shrinks the window on
  Android.
- **The settings merge is made in the page, not on the host.** The first design
  had a host row that patched the file. That would have broken the rule that
  only the frontend writes `ui-state.json`.
- **A phone never asks for the host's last place.** Its first visit opens on
  Home; after that it opens where it was itself.
- **Back restores the panel a phone had open.** A panel is the whole page
  there, so a workspace must not come back under a panel that was not open.

## Dead ends / gotchas

- **iOS Safari sends no `contextmenu` for a long press** (27.2, simulator). It
  is sent from `useLongPress`, and only a menu that took it takes the finger's
  lift too.
- **iOS does not resize the page for its keyboard.** `innerHeight` stays 714
  while `visualViewport` goes to 384, and Safari scrolls the header away.
- **A followed `#` link leaves a dead Back.** Its entry has the same address
  as the one before once the `#` is taken off, so `popstate` fires and nothing
  changes. This was so at every size.
- **`[].slice(0, 1)` is empty.** Spreading it and adding one item put the first
  link's origin at index 0 instead of 1: the first Back failed, later ones
  worked. The first-load cases were the ones that caught it.
- **`.dock` in the page is not a panel on screen.** The workspace's dock stays
  mounted and hidden, so a count of `.dock` fails a page that is right. Count
  `.dock:visible`.
- **A merge with no conflict left two `### Fixed` under `[Unreleased]`** (#831).
  Count the headings after a clean merge too, not only after a conflict.
- **A missing key filled in during a save brought back a setting another window
  had removed.** It is filled with the default only.
- **Several first tests proved nothing:** a row selector that matched no row,
  and a two-window drive with ⌘+, which saves nothing in a browser. Each was
  redone. The fixes from review were seen red without them; the chat-link cases
  that already passed on the plain merge were not.
- **The first page load after a vite restart is slow** enough to time out a
  browser check. Run a throwaway pass first.

## Verification

- Full gates on `b843a65a`. On the last commit, `d1ae42e2`: `cargo check
  --workspace --all-targets`, tsc, the web build, every `*-check.mjs` and the
  push tests. (main) then ran the full gates on a Mac on it together with #832,
  the same tree as main at `479c2a09`: all passed. GitHub's Linux jobs passed on
  each PR; its Mac jobs were still queued at the merge.
- By hand, not in CI: `phone-layout-browser.mjs` and `phone-width-browser.mjs`
  (WebKit), `chat-link-browser.mjs` (Chromium and WebKit, 100 checks).
- Two browser windows on a real serve, each saving from an old copy: every
  change stayed.
- Safari on an iPhone 17 simulator (iOS 27.2) with sample data: the layout,
  the keyboard, the terminal, and a chat link on a first load.
- **Not tried:** a real iPhone, sign-in on a phone, a real agent's terminal in
  iOS Safari, the Mac app itself with the settings change, Android.

## Afterwards: the launch restore and the drop (#837)

Two bugs that were on main, found by browser scripts that no gate runs.
Branch `fix/restore-before-settings`, squash-merged as `cbf3c993`.

- **"Restore last place on launch" did nothing when the places loaded before
  the settings**, and Back stayed off. The effect in `App.tsx` read "settings
  are here" from a ref, and a ref runs nothing again. `settingsReady` is now a
  dependency of the restore, of saving the last view, and of the history.
- **That dependency alone does harm.** Tested by itself, it took the person off
  a link just followed, undid the browser's Back, reopened a view after they
  had gone Home, and forgot the saved workspace while its list was loading. One
  ref, `wentSomewhere`, now stops the restore after any pick, link or Back.
- **A place dropped on the message box landed at the end of the text** in
  WebKit 2413 (Playwright 1.66.1), not in the three older builds tried. The
  press on the nav row begins a text selection, and the drag carries it into
  the box. No `user-select` rule tried stops it; `navdrag.ts` refuses
  `selectstart`.
- **Refusing it for the whole press was too wide** (found in review): with a row
  still pressed, ⌘A in the message box did nothing. Only the pressed row's own
  selection is refused, or any during a live drag.
- **A test that says "before the settings land" must check it.** The first cases
  waited for a visible row, and the nav shows its rows only once the settings
  pin it, so they acted too late and passed on nothing.
- **"Fails 4 of 4" and "passes 3 of 3" were both true:** the two sides ran
  different Playwright versions. Compare the versions first.

Checked on the merged branch: tsc, the web build, all 129 `*-check.mjs`, and
seven browser scripts in Chromium and WebKit on Playwright 1.65.1 and 1.66.1.
**Not tried:** the Mac app itself.

## Follow-ups

**Next: iPad, then the desktop browser.** Neither is started; both wait for
David's comments on the [proposals](../../proposals/web-edition-layouts.html).

- **iPad:** upright, Places slides over the page so a side panel always has
  room; sideways keeps three columns. It reuses the phone's ⋯ menus, terminal
  keys and keyboard handling.
- **Desktop browser:** the Mac app's layout stays. An address per place comes
  first, so Back, bookmarks and tabs work, then a tab title that counts who is
  waiting, and hiding what works only on the Mac. The `history.state` handling
  for chat links should fold into those addresses.
- **David's answers** to the five choices in that document. The phone follows
  the suggested answers to 1 to 3; 4 and 5 are not built.

The phone's own gaps are in ROADMAP. The "Opened … from a link" note no longer
covers the Chat/Terminal switch on a phone (#835).

### Proposed wording for AGENTS.md (waits for David's yes; not applied)

The rule stands: the frontend writes `ui-state.json` whole and the backend never
writes into it. Only the reason in brackets is out of date. Under "Logs: two
files, one per process", replace

> written WHOLE-BLOB by the frontend, so the backend must never write into it
> (its own update would be erased by the next settings save; that is why each
> dock shell tab's last directory lives in a separate backend-owned
> `shell-cwds.json`).

with

> written WHOLE-BLOB by the frontend, so the backend must never write into it
> (each dock shell tab's last directory lives in a separate backend-owned
> `shell-cwds.json`). Several windows write it (the Mac app, every browser), so
> a save is a three-way merge made in `settings.ts` over the file as it is, and
> `set_settings` refuses one whose `was` is not the file it holds
> (`settings-changed`); the page then merges again. Never save a window's own
> copy around that. `settings-merge-check.mjs` holds it.
