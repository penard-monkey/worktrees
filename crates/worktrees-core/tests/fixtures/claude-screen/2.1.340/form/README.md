Captured as `../question/README.md` says (Claude Code 2.1.340, Haiku 5.5,
`--name w340-lane`, private tmux server, 2026-12-09), 120×45 unless the name
says otherwise.

**A form of several single-select questions.** What changed from 2.1.332:

- The tab bar is `  Ask  Colour   Size   Shape   Submit`. Each tab is a
  ` <header> ` cell, and cells are one space apart, so there are three spaces
  between two headers and two after `Ask`. There are no `←`/`→`, `☐`, `☒` or
  `✔ Submit`.
- **Only the styling says which tab is current.** Styled, the bar is
  `{1}Ask{0} {1;7} Colour {0}  Size …`: `Ask` bold, the current tab bold and
  in reverse video. On the review, `Submit` gets the reverse.
- An answered tab reads `Colour ✔` (a plain `✔`).
- A long question is drawn behind a dim `│ ` on every row, as in 2.1.318. The
  bar is not part of the question.
- Back on an answered tab, the option it was answered with carries Claude's
  green `✔` after its label (`Circle ✔`, colour 114).
- The key hints are `↑/↓ to navigate · ←/→ to switch · Enter to select · Esc
  to cancel`. One to three blank rows can sit between them and the name tag.
- The review lists `Colour:  Red` and so on (keys bold), or `Not answered`,
  then `❯ 1. Submit answers` / `2. Cancel`, with the same hints. Submitting
  works.
- **A bar too wide for its pane wraps at a tab**, onto rows indented three
  spaces. At 80 columns, four 12-character headers, three answered, put
  `Submit` on a row of its own; at 60, `Arrival Days   Submit` go down.
- **A narrow pane DROPS hints instead of wrapping them.** At 60 columns the
  hints are `←/→ to switch · Enter to select · Esc to cancel`, and on the
  text row `Enter to submit · ctrl+g to edit in Vim · Esc to cancel`.

Files:

- Three questions (Colour, Size, Shape; Size's question is long), from
  `hook-three.json`:
  - `first`: tab 1.
  - `second`: `→` to tab 2, nothing answered.
  - `first-back`: `←` back to tab 1.
  - `second-after-first`: Enter on Red, which answers tab 1 and shows tab 2
    (`Colour ✔`).
  - `third`: tab 3 after answering 2.
  - `review`: after answering 3.
  - `third-revisit`: `←` from the review to tab 3, `Circle ✔`.
- Four questions with 12-character headers, from `hook-four.json`:
  - `four-80-first`: 80×30.
  - `four-80-fourth`, `four-80-fourth-text-row`: tab 4 with tabs 1 to 3
    answered, on its first row and on its free-text row.
  - `four-60-fourth`, `four-60-fourth-text-row`: the same at 60×30.
