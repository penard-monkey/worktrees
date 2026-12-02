Captured with `tmux capture-pane -p` (and `-e -p` for the `.e.txt` files)
from Claude Code **2.1.332** (native install, macOS 27.0,
`DISABLE_AUTOUPDATER=1`) on 2026-11-30, for `prompt::claude`'s resume
picker (`fix/claude-resume-picker-2.1.332`; the user's report: the chat said
"starting" and then "no session file yet" beside a picker it could not read).

**How.** A scratch repository under `/tmp`, a PRIVATE tmux server
(`tmux -L`), Haiku 5.5 making the conversations (`Reply with only the word
apple.`, one interactive session each; `claude -p` sessions are NOT listed by
the picker), then `claude -r --name 'wtrp-lane' --model haiku` — worktrees'
resume line without its plugin dirs, which do not touch the picker. A second
worktree (`git worktree add`) with one conversation gives the `Ctrl+W` hint.
Trailing blank rows removed; every visible character verbatim. The captures
were taken minutes apart, so ages differ between files (every age is
recomputed on a redraw).

What 2.1.332 changed from 2.1.316 (`../../2.1.316/resume/`):

- The hints end `Enter to resume · Esc to close` (was `Type to search · Esc
  to cancel`); with a worktree they add `Ctrl+W to show all worktrees` (`to
  only show current worktree` once toggled) and Ctrl+B's words flip too (`to
  show all branches`). The search field still ends `Esc to clear`.
- A long list's rest is no longer `↑`/`↓` on the title rows: it is a row of
  its own, `    ↑ 2 more` right under the scope row and `    ↓ 3 more` right
  under the last item (no blank row between). At the END of the list no `↓`
  row is drawn and two blank rows stay. **A tight pane** (80×24 with the
  3-row hints, `picker-narrow-worktrees*`) has no room for them and draws the
  old `↑`/`↓` mark in column 2 on the edge titles instead. Both are read.
- The scope row is `repo`, or `repo · main` with Ctrl+B on.
- Titles are the first message (`Grape`), a `--name` for a named one. The
  highlight can start on a row other than the first (`picker-all-worktrees`).
- Typing in the search field filters the list and highlights the first row
  of the result (`picker-search-typed`, `picker-wide-search`): no scope row,
  `Esc to clear`. Up from the first row focuses the empty field
  (`picker-search-focused`): the list still shows `❯` on its first row, no
  count, no scope row. Neither is a prompt to answer.
- A conversation can carry a badge (`audiorb-(main)  ⧉ 1`) and a PR in its
  meta row (`1 hour ago · main · 63.4MB · org/repo#83`): seen on the user's
  own screenshot only, NOT captured here (what makes `⧉ N` appear was not
  found: a live resumed session did not draw it). The reader takes the title
  as the row's own text; `claude_2_1_332_resume_badge_and_pr_row_…` derives
  the shape from `picker-wide`.
- Ctrl+A (all projects) draws each row's folder at the end of its meta row,
  and counts every project's conversations. Not saved: it shows other
  projects' sessions, i.e. private data.
- Ctrl+R rename appends a `custom-title` entry to the transcript and leaves
  `agent-name` alone. `--name X` writes both at the head of every start, and
  `--resume <uuid> --name X` reopens that file with no picker (the basis of
  `claudename::named_resume_id`).

Screens: `picker-long` (80×24, 7 conversations, `(1 of 7)`),
`picker-long-last` (Down ×3), `picker-long-scrolled` (`↑ 1 more`, `(5 of
7)`), `picker-long-end` (`(7 of 7)`), `picker-wide` (120×40, all 7, no
count), `picker-wide-moved`, `picker-wide-search`, `picker-search-focused`,
`picker-search-typed`, `picker-worktrees-hint`, `picker-all-worktrees`,
`picker-branch`, `picker-narrow-worktrees` and `…-scrolled`.
