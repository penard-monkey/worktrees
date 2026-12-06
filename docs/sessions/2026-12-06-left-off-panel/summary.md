# Where you left off: the corner panel and Home's digest (slice 1d)

- **Date:** 2026-12-06 (first build 2026-12-03, picked up for shipping on 2026-12-06)
- **Place:** `feat-left-off-panel`
- **Branch:** `feat/left-off-panel`
- **PR:** [#760](https://github.com/penard-monkey/worktrees/pull/760), squash `43e9ea31`
- **Release tag:** none (it is in `[Unreleased]`)
- **Planning files:** `planning.tar.gz` beside this summary
- **Review:** written by (main), kept outside the repo at `~/.cache/worktrees/worktrees/main/review-left-off-panel.md` (first review "fix first", re-review "merge")

## What shipped

Slice 1d of where-you-left-off is frontend only. The `digest` row and the return rule (`returning.ts`) were already on main. It sits behind the beta `beta_left_off` (Settings → General → Beta features).

- **The corner panel** (`app/src/LeftOffPanel.tsx`, `LeftOffPanel`). It opens after more than six hours away, at most once per local day, and only when the digest reports `changed` and has rows. It shows up to five places, from the pure controller in `app/src/leftoff.ts`.
  - Clicking a row selects the place through the nav's own `selectSlug`, and the panel stays open.
  - **Next** moves the highlight and selects. **What else** loads the next page, and at the end it says "That's everything for now" and offers **First page again**.
  - The close button shrinks it to a rail icon (`data-testid=left-off-rail`), which reopens a fresh list that day. The icon is gone the next local day, or once a reopen finds the list empty.
  - The panel is not modal: no scrim, it never takes focus or the selection, and it sits above the update bubble when both are up.
- **Home** (`LeftOffHome`). It wraps the existing "RESUME WHERE YOU LEFT OFF" block as its children, so Home keeps that list until the digest answers with rows. Off, pending, on an error, on a host without the row and on an empty answer, Home is exactly as before.
- **The return hook** (`useLeftOff`). It sends `since` in epoch seconds and retries a failed return once after 15 s. Once a load settles it clears the pending return. When the panel opens it marks the day shown (`markShown`) and saves `left_off_last_active` and `left_off_shown_day`.
- **The gate in `App.tsx`:** `leftOffOn = leftOffBeta(settings) && remoteHost() === null`. The digest row refuses every caller but the console, so a window driving a paired host gets none of this and asks nothing. Pane windows have their own root and show none of it.
- **Checks:**
  - `app/scripts/leftoff-check.mjs` drives the pure controller.
  - `app/scripts/leftoff-wiring-check.mjs` (new, picked up by the `*-check.mjs` gate) bundles the real `LeftOffPanel.tsx` with esbuild, a small stand-in for React's hooks and stubbed IPC. It also reads `App.tsx` for every gate, the shown-day save and the single `digest` caller.
  - `app/scripts/leftoff-browser.mjs` runs the mock in Chromium and WebKit, by hand: it needs Playwright and a running mock, and is not in CI.
- CHANGELOG: a bullet under `[Unreleased] ### Added`.

## Decisions

- **Escape shrinks the panel only while focus is inside it** (David, 2026-12-06, through (main)). The brief asked for `useEscape(controller.shrink)` unconditionally. Review finding 1 showed that it takes the terminal's first Esc, the key Claude users press most. That is the very reason `UpdateBubble.tsx` refuses Escape. It also showed that a panel opening late over Settings took Settings' Escape. Now `useEscape(controller.shrink, focusIn)`: the panel joins the stack only while focused, so it is the top entry exactly then. In WKWebView a click does not move focus, so in practice Escape is reachable by Tab only. The close button is the real control, which is why the tooltip no longer says "(Esc)".
- **Home falls back instead of going blank.** It keeps the old list until the digest has rows, rather than replacing it whenever the switch is on (review finding 2).
- **An empty LATER page keeps the rows.** It marks the list exhausted and does not clear the panel. An empty FIRST page still clears it (review finding 3).
- **Host-only gate.** The beta is a no-op in a paired-host window, rather than asking a row that refuses the device.
- **Wiring stays in `App.tsx`.** Home is App's node, and `PaneHost` passes `home={null}`. The merge with main's Workbench extraction kept the App changes minimal.
- **Draft dot is `--hue-teal`.** The finished and draft dots both resolved to `--ai` (`--done: var(--ai)`).

## Dead ends / gotchas

- **WebKit fires no `focusout` when the focused element is REMOVED; Chromium does.** Measured in Playwright 27.x, both engines. A focused row replaced by What else's next page left `focusIn` stuck true, and a later terminal Escape shrank the panel. The re-review guessed the cause was the focused "What else" being `disabled`, but disabling a focused button DOES fire `focusout` (relatedTarget null) in both engines. A test built on the review's guess stayed green before and after the fix, which is how the real path was found. Fixed with a post-render `document.activeElement` check, plus a capture `focusin` listener on document that exists only while `focusIn` is set.
- **Things seen only in the real app (macOS-guest VM), not in the mock.**
  - The update bubble covered Next and What else; both grow up from the rail's bottom corner.
  - In a short window the panel scrolled as a whole and cut off its own actions. Now only `.lop-rows` scrolls.
  - Both were fixed red-first in `leftoff-browser.mjs` (panel bottom 831 against the bubble's top 788; `kept: false`).
- **A test case that passed against the unfixed code.** The "Escape over Settings" case passed at first because the panel was already open before Settings. Holding the digest until Settings is up (`delayed`, `__lopHeld`) reproduces the review's scenario: the panel lands above Settings in activation order. Separately, a `| grep Error` hid a `TimeoutError` from the same run: read the whole tail.
- **"Caps at five" could not fail.** Its fixture never returned more than five rows. It now feeds seven.
- **A `| grep -v` after a command reports grep's status, not the command's.** `tsc=1` was grep's 1 for "no lines"; tsc itself was clean.
- **The mock serves on `localhost`, not `127.0.0.1`.** `LEFTOFF_URL=http://localhost:1437`. Background vite tasks report exit 143 because they are killed by pid; that is expected.
- **Staging the VM.** `worktrees rm` asks for confirmation and skips silently without it (`echo y |`). A click on a place stamps `last_seen_epoch`, so that place then counts as recent. To get an empty digest it was set to `last_worked_epoch + 1` with the app quit.
- **CHANGELOG merge.** The digest's own bullets had shipped in 0.56.0, so they stayed out of `[Unreleased]`. The second merge put two bullets at the top of `### Added`, and both were kept.

## Verification

- **Gates on the merged tip `f6ee5201`:** `cargo check --workspace --all-targets`, `tsc --noEmit`, all 117 `app/scripts/*-check.mjs` from the repo root, and `env -u WORKTREES_VIEWER_JS cargo test -p app --lib` (87 of 87).
- **leftoff-browser.mjs green in Chromium and WebKit** at 900 px (mirrored rail) and 1280 px:
  - terminal and composer focus kept;
  - Escape from the terminal and from the composer leaves the panel, and with focus in the panel Escape shrinks it;
  - with a focused row replaced, Escape from the terminal leaves the panel;
  - Escape over a late-opened Settings closes Settings;
  - the panel sits above the update bubble and its actions stay inside it in a short window;
  - Home keeps its list when the beta is off, the digest is empty or the host is old;
  - minimum text contrast across the six themes is 3.57 (tokyo-day).
- **Mutation runs.** 14 mutations of the wiring, each red in `leftoff-wiring-check.mjs`. Removing only one of the hook's two off-guards stays green by design; removing both is red. Every new case was shown red first.
- **Real app in the Parallels VM `macOS-guest`** (snapshot `pre-left-off` taken first). Covered:
  - an unchanged digest opens no panel;
  - with seven demo places, the panel opens and Next selects;
  - What else pages, then shows "That's everything for now" and First page again;
  - Escape and the rail icon reopen a fresh list;
  - `left_off_shown_day` is persisted;
  - an empty digest keeps Home's resume list, with "left off: empty digest" and "left off: empty Home digest" in serve.log;
  - no panics.

  Screenshots are in `~/.cache/worktrees/worktrees/feat-left-off-panel/vm/`. The focus-scoped Escape was NOT re-driven in the VM.

## Follow-ups

In ROADMAP: the review's open nits (below) and the VM's state.

- The row keys (repo + slug) are asserted by no CI check.
- The return event's own gate (`App.tsx`, where `leftOffReturn` is set) is not read by the wiring check.
- There is no case for a day change during a fetch, or for a failed reopen staying shrunk.
- A `stale` return never calls `settled`, so `leftOffReturn` stays set until the next return or beta-off.
- The beta checkbox still shows in a paired-host window, where it does nothing.
- In nord the draft dot (`--hue-teal` `#8fbcbb`) and the PR dot (`--accent` `#88c0d0`) read alike.
- Nits 6, 8, 9 and 10 of the first review:
  - a row's age is baked at `generated` and Home fetches once per mount;
  - a panel click skips `fromRow`;
  - the rail icon does not toggle;
  - the highlight wash is thin in tokyo-night and tokyo-day.
- The focus-scoped Escape was not driven in the real app.
- **The VM `macOS-guest` was left modified:**
  - the lo-demo places are removed;
  - gc-lane's `last_seen_epoch` is altered;
  - the 80d70689 build is installed.

  Snapshot `pre-left-off` restores it. Delete the snapshot once nobody needs it.
