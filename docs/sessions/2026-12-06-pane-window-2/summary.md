---
title: "Pane windows: pop a lane, a workspace chat or an idea out (step 6)"
---

# Pane windows: pop a lane, a workspace chat or an idea out (step 6)

- **Date:** 2026-12-03 to 2026-12-06
- **Place:** `feat-pane-window`
- **Branches:** `feat/pane-window` (#756), `feat/pane-window-2` (#767)
- **PRs:** [#756](https://github.com/penard-monkey/worktrees/pull/756) (slices A to F), [#767](https://github.com/penard-monkey/worktrees/pull/767) (the review round: quit guard, hide-main, ⌘F, serve while hidden), both squash-merged
- **Release:** none yet (lands in the release after 0.57.0)
- **Brief:** step 6 of `docs/proposals/ideas-in-main-window.md` (§4, §6 to §9)
- **Planning files:** `planning.tar.gz` beside this file (slices A to D, the slice G plan)

## What shipped

Pop-out, part of the Ideas beta, not offered on a paired host (D11).

- **The shim owns the windows** (`app/src-tauri/src/pane.rs`). `PANES` maps
  a label `pane-<n>` to a selection key (`place:`, `wschat:`, `idea:`);
  `HELD` maps a label to the title of text that can be saved nowhere. Lock
  order is PANES then HELD, everywhere. Shim commands (client-local, never
  serve rows): `pane_open`, `pane_windows`, `pane_focus`, `pane_close`,
  `pane_self`, `pane_hold`, `pane_retitle`, `pane_dock`, `pane_show_in_main`.
  Events go to main only: `pane:changed`, `pane:dock`, `pane:show`,
  `pane:held`.
- **The pane page** (`app/pane.html`, `app/src/pane/`): `PaneHost` (a lane),
  `ChatWindow` (a workspace chat with the Terminal only; the full rail is
  slice G, on hold), `IdeaWindow` (an idea with its conversation beside it).
  It is a loopback client with `neverStart`; it never writes `ui-state.json`
  (`pane-boundary-check.mjs`).
- **One owner of a selection.** Main shows a card for a popped selection and
  never attaches its terminal; a nav click focuses the window; Dock to main
  and Bring it back return it. Frames are remembered per selection key.
- **Held text** (`pane_hold`): an idea whose text cannot be saved refuses
  close, ⌘W, Dock, main's Bring it back, main's close and quitting, and says
  why (`pane:held`).
- **⌘Q on macOS** (`quitguard.rs`): ⌘Q, the Dock's Quit and a logout send
  `terminate:`, which tao 0.35.3's delegate cannot cancel and tauri never
  turns into `ExitRequested`. The guard adds `applicationShouldTerminate:` to
  tao's delegate class (`class_addMethod`). The first quit with a held pane is
  refused and brings it forward; a second within 5 s asks natively (NSAlert:
  Cancel, then Quit). Fail-open: a panic answers Now.
- **Pop-outs keep the app open** (owner, 2026-12-06). Closing main with a
  pane out hides main (`close_main_hides`); the Dock icon (`RunEvent::Reopen`),
  a pane's Main window and Dock to main bring it back (`raise_main`); the app
  quits when the last window goes (`window_gone`). A full-screen main leaves
  full screen first. A pane that closes itself (its idea or chat removed
  elsewhere) raises a hidden main first, so it never quits the app.
- **Serve while main is hidden** (`app/src/reconnect.ts`): `RetryEnv.panesOut`.
  While a pane window is out, a hidden main retries and restarts as if seen,
  under the same backoff and crash-loop rule. Main reads the pane map from the
  shim (`pane_windows`, `pane:changed`), never serve. The pane's engine banner
  offers Main window beside Reconnect now (`EngineGate`'s `extra`).
- **⌘F in pop-outs** (`winmenu.rs` `Scope::Find`, `pane::finds`): a lane's
  terminal, a file, an idea's document; greyed in a popped workspace chat.
  `ideatext.findAll` searches the text itself, so `İ` no longer shifts offsets.
- **The Ideas window** has a Main window button under its list (Linux has no
  Dock icon).

## Decisions

- **Duplicate a one-place host in `app/src/pane/`, not extract App state
  first.** Another lane was editing App.tsx; extraction is slice G (on hold).
- **Hide main, do not close the panes** (owner, 2026-12-06): main keeps owning
  `ui-state.json` and its engine socket, so serve's idle stop still counts it.
- **A hidden main with panes out owns the engine** ((main)'s engineering
  call): it is a policy input in `reconnect.ts`, never a second rule in Rust.
  Two windows that each restart serve would race to start two.
- **The NSAlert's Cancel takes Escape and Return does nothing** (measured):
  AppKit gives a button titled Cancel the Escape key and no default, so no key
  quits by accident. Kept, and documented.
- **Only a person closing the last window quits.** A self-close shows main if
  main is off screen (re-review R1, N3).
- **The window's own visibility beats `MAIN_HIDDEN`** (R4): the flag is a copy
  of a fact the window holds.

## Dead ends / gotchas

- **tao never lets tauri cancel ⌘Q.** `prevent_exit` was never asked; a held
  idea was lost to ⌘Q in the VM (2026-12-04). Only `applicationShouldTerminate:`
  on the delegate class hears it.
- **objc2 0.6**: `NSObject::class()` does not exist (use `AnyClass::get`), and
  `new` must come back as `Retained<AnyObject>`.
- **Hiding a full-screen window leaves its Space behind**, black, with no menu
  bar and no Dock to leave it by. Then **tao says "not full screen" as the
  exit STARTS**, and AppKit orders the window back in when the slide ends, so
  one delayed hide was undone. The hide now repeats while main shows, for up
  to 4 s (the log counts it: "2 hide(s)").
  ![Before](pane-fullscreen-empty-space-before-fix.jpg)
  ![After](pane-fullscreen-main-hidden.jpg)
- **In full screen there is no AX close button** (the title bar is hidden);
  ⌘W is the way, and it closes whichever window is KEY. Focus main first, or
  ⌘W closes the pane (happened once in the drive).
- **A wait on the build log matched "error" in a crate name** and reported a
  finished build early. Wait on `^installed:` or the process.
- **A hidden window defers reconnect retries** (by design), which left a dead
  serve dead while main was hidden; that is why `panesOut` exists.
- **Merge conflicts with #757** in `MainDocument.tsx`/`IdeaWindow.tsx`: keep
  both sides' props (the re-review diffed both sides; nothing dropped).
- **A mutation run must restore by copy + `touch`**, and vite must be
  restarted (HMR is dead inside `.worktrees/`); check the served file first.

## Verification

- Unit: `cargo test -p app --lib` 96 passed on the merged tree; every new
  predicate test shown red first (`a_pane_closing_itself_shows_main_first`,
  `the_full_screen_hide_ends_with_main_shown_or_the_last_window_checked`, the
  quit-guard tests, `find_is_greyed_in_a_popped_workspace_chat`).
- Checks: 118 of 118 `*-check.mjs`; `reconnect-check` panesOut cases and the
  six `api-boundary-check` wiring assertions each shown red against a mutated
  copy (`API_BOUNDARY_LIB` / `API_BOUNDARY_MAIN`).
- Browser (Chromium + WebKit, mock): pane-browser 152 ok, ideas-browser 146
  ok, documents-float passes.
- `cargo check --workspace --all-targets`, `tsc --noEmit`: clean.
- Real app, Parallels VM `macOS`, bundles built on the host and copied over:
  a held idea refuses the first ⌘Q; the second asks, Cancel and Escape keep
  it, Quit quits; hide main with a lane out, Dock / Main window / Dock to main
  bring it back; last pane closing quits and stops serve; serve killed twice
  with main hidden comes back (one serve), pane banner with Main window;
  full-screen main hides cleanly and returns full screen; a removed idea's
  Close with main hidden brings main back. 0 panics throughout.
- Not driven: N1/N2 timing steps (manual checks §5 steps 11, 12); Linux.

## Follow-ups

In ROADMAP: review nits N4 to N6, the full-screen path on Linux, the
manual-only timing steps 11 and 12, the VM's state. Slice G (the full rail in
a popped workspace chat, shared hooks out of App.tsx) is on hold by (main).
The ⌘Q note for AGENTS.md is (main)'s.
