Captured as `../question/README.md` says (Claude Code 2.1.340, Haiku 5.5,
`--name w340-lane`, private tmux server, 2026-12-09), 120×45.

**A multi-select question, alone and in a form.**

- Rows read `❯ 1. [ ] Cheese`, with the description indented 11. The
  free-text box is the last option, `4. [ ] Type something else`. Under it,
  unnumbered, is `       Submit` (alone) or `       Next` (in a form). There
  is no rule inside the list, as in a single-select.
- The key hints are `↑/↓ to navigate · Space to toggle · Esc to cancel`, with
  `←/→ to switch` added in a form.
  - On the free-text box: `↑/↓ to navigate · Enter to confirm · ctrl+g to
    edit in Vim · Esc to cancel`.
  - On Submit or Next: `↑/↓ to navigate · Enter to confirm · Esc to cancel`,
    and the row reads `  ❯    Submit`.
- **Enter still ticks**, as before; Space ticks too.
- Typing into the free-text box ticks it (`[✔] pineapple`).
- In a form, ticking one box marks the tab answered (`Toppings ✔`) at once.
  Next shows the next tab, and on the last question it shows the review.

Files:

- `lone`: the question, from `hook-lone.json`.
- `lone-toggled`: Enter on 1.
- `lone-space`: Space on 2, after 1.
- `lone-text-row`: the highlight on the free-text box.
- `lone-text-typed`: `pineapple` pasted into the box.
- `lone-on-submit`: the highlight on Submit.
- `lone-typed-on-submit`: the typed box, then Submit highlighted.
- `form-first`: Toppings (multi) and Size (single), from `hook-form.json`.
- `form-toggled`: Cheese ticked, the tab now `Toppings ✔`.
- `form-on-next`: Next highlighted.
- `form-second`: after Next, the Size tab current.
- `form-review-partial`: `→` from Size to the review with Size unanswered
  (`Size:      Not answered`).
