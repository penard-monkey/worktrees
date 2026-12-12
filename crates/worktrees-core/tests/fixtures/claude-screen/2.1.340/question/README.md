Captured with `tmux capture-pane -p` (and `-e -p` for the `.e.txt` files)
from Claude Code **2.1.340** (native install, macOS 27.2.1, Haiku 5.5) on
2026-12-09, in a PRIVATE tmux server (`-L w340`), 120×45, a scratch git repo
under `/private/tmp/claude-501/wtask/repo`, `DISABLE_AUTOUPDATER=1`. The
launch was `claude --name w340-lane --model haiku --permission-mode default
--plugin-dir <recorder>`. `--name` is what draws the `──── w340-lane ─` row
under every modal, as on a worktrees lane. The recorder plugin is not
worktrees' `claude-prompt`: it is a PermissionRequest hook that saves its
stdin, and `hook-*.json` are those records (home dir rewritten to
`/Users/u`). Trailing blank rows are kept as tmux printed them; every visible
character is verbatim. The questions are neutral ones Claude was told to ask.

**One single-select question.** What changed from 2.1.332:

- The head is `  Ask · Colour`, with `Ask` bold and ` · ` in colour 246. There
  is no `☐` box. A short question has no `│`.
- The list has NO rule inside it, and there is no `Chat about this`. The
  free-text row is the last option, `3. Type something else`, dim, with no
  period.
- The key hints are `↑/↓ to navigate · Enter to select · Esc to cancel`. On
  the free-text row they read `↑/↓ to navigate · Enter to submit · ctrl+g to
  edit in Vim · Esc to cancel`. Down on the last row does nothing.
- Pasted text replaces the placeholder in place (`❯ 3. green please`) and
  stays when the highlight leaves. Enter on a lone question submits at once.

Files:

- `single`: as asked, highlight on 1.
- `moved`: one Down.
- `text-row`: the highlight on `Type something else`.
- `text-typed`: `green please` pasted into it.
- `typed-away`: the highlight back up on 2, the text kept.
- `hook-single.json`: the call.
