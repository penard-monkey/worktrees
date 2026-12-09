Captured as `../question/README.md` says (Claude Code 2.1.340, Haiku 5.5,
`--name w340-lane`, private tmux server, 2026-12-09), with the pane resized
live to 80 columns and the heights in the names.

**A form as tall as its pane, or taller** (cf. `../../2.1.318/form-bar/`).
The form is two questions (Parcel, Day; `hook-tall.json`) whose descriptions
make it about 16 rows tall at 80 columns.

2.1.340 **clips a dialog its pane is too short for itself, and says so**.
The blank row above the key hints becomes ` ↑ N more line(s)` (column 1,
colour 220), N being how many of the dialog's rows are off the top:

- `first-80x40`, `first-80x17`, `first-80x16`: whole. At 16 rows the top rule
  is row 0.
- `first-80x15`: the tab bar is row 0 and the marker says ` ↑ 1 more line`:
  only the rule is gone. This is 2.1.318's `80x24` case, and it still reads,
  from the bar. On row 0 the bar is indented like agent text, so it is
  accepted only as Claude draws it: `Ask` bold, one tab in reverse video,
  and the marker saying exactly 1.
- `first-80x14`: ` ↑ 2 more lines`. The bar is gone and row 0 is blank. Not a
  prompt that can be read.
