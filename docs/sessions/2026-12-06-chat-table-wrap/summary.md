# 2026-12-06: markdown tables crush their short column

- **Date:** 2026-12-06
- **Place:** `fix-chat-table-wrap`
- **Branch:** `fix/chat-table-wrap`, PR [#761](https://github.com/penard-monkey/worktrees/pull/761) (squash `7b3109bc`)
- **Release:** none
- **Planning files:** none (the brief was the plan; it stays in `.planning/brief.md`)

## The report

The owner saw a Claude reply in a workspace chat with a 3-column table, Name | Products already using it | Domains. The Name column was squeezed to about two characters, so the names read "Na / me", "He / ca / to / n" and "Ri / ng / lea / de / r". He said it "happens a lot".

## What shipped

- `app/src/App.css`: `.md-table th, .md-table td { overflow-wrap: break-word; word-break: normal; }`, next to the other `.md-table` rules. Every surface that renders `.md` gets it.
- `app/src/mock/install.ts`: `?turns=table`, a reply shaped like the report's table. It also has a prose line with a long URL and code span, and a second table whose one cell is a 160-character URL.
- `app/scripts/chat-table-browser.mjs`: measures the reply in Chromium and WebKit at 900 and 1440 px, 8 assertions per run:
  - no word breaks mid-word, checked with a Range per word: a word laid out on two lines is broken;
  - every Name cell is one line, counted from its text's line boxes;
  - the table fits its bubble;
  - the wide table scrolls inside `.md-tablewrap`;
  - the bubble never scrolls sideways;
  - prose still wraps its long URL and code span.

  `EXTRA_CSS` injects a candidate rule, so a fix can be measured before the sheet is edited.
- `app/scripts/md-table-check.mjs`: a static check that the cell rule and `.md-tablewrap`'s `overflow-x` are present, and that no sheet aims a rule at `td`/`th` that loosens them again.
- CHANGELOG, under Fixed.

## Decisions

- **Fix at the cell, not at the hosts.** `.chat-bubble`, `.hs-read` and `.plan-lead` set `overflow-wrap: anywhere` on purpose, for prose. Removing it would bring back long URLs overflowing a bubble. One rule on the cells covers every host, including ones added later.
- **Scroll, not a minimum column width.** I measured both with `EXTRA_CSS`. `min-width: 8ch` on the cells still broke Hecaton, Juggler, Brigade and Ringleader mid-word, and it chopped the long URL. `break-word` keeps a column at least as wide as its longest word, and `.md-tablewrap` already had `overflow-x: auto`.
- **`word-break: normal` too**, so that a host which uses `word-break` (several in App.css do) cannot do the same thing.

## Dead ends / gotchas

- **A cell's height is its row's height.** The first "lines per cell" metric was the cell's height divided by its line-height. It said "Hecaton: 8 lines" even after the fix, because the prose cell beside it set the row's height. Count distinct line-box tops of a Range over the cell's contents instead.
- **A hyphen is a break the text offers.** The first word check treated "in-memory" wrapping at its hyphen as a mid-word break. Words are now split on hyphens as well as whitespace.
- The cause is the textbook one: `anywhere` lowers min-content and `break-word` does not. Chromium squeezed the Name column to 45/55 px and Playwright WebKit to 36 px, which is up to 8 lines a name.

## Verification

Name column width / lines per Name cell / wide table `scrollWidth`/`clientWidth`:

| Engine @ width | Before | After |
|---|---|---|
| Chromium @900 | 45 px / 2–4 / 470/470 (URL chopped) | 86 px / 1 each / 1455/470 |
| Chromium @1440 | 55 px / 2–3 / 879/879 (URL chopped) | 86 px / 1 each / 1455/879 |
| WebKit @900 | 36 px / 4–8 / 470/470 (URL chopped) | 86 px / 1 each / 1455/470 |
| WebKit @1440 | 36 px / 4–8 / 879/879 (URL chopped) | 86 px / 1 each / 1455/879 |

- The browser check failed 16 checks before the fix and passed 32/32 after it.
- md-table-check fails without the rule, and fails when a `.chat-bubble td { overflow-wrap: anywhere }` is appended to a sheet.
- Gates, each through `worktrees run --slot gate`: `tsc --noEmit`, all 116 `*-check.mjs` from the repo root, `cargo check -p app`, and the browser check in both engines.

## Follow-ups

- The system WKWebView itself was not measured, only Playwright WebKit and Chromium (they agreed on every number). It is in ROADMAP.
