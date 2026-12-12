# Claude Code 2.1.346: the folder-trust prompt

Captured on 2026-12-11 from a scratch Claude Code 2.1.346. Each one ran in its
own session on a private tmux server, launched as worktrees launches a pane-0
Claude (`claude --name <session>`) with `DISABLE_AUTOUPDATER=1`. Both folders
were new and untrusted:

- `repo`: a scratch repository's root, `/private/tmp/claude-501/w346/repo`
  (`git init` plus one empty commit).
- `repo/.worktrees/live-a`: a linked worktree of that repository, made by
  `worktrees new live-a --no-tmux` with its own `XDG_CONFIG_HOME`.

Each file is `tmux capture-pane -p` (`.txt`) or `capture-pane -e -p`
(`.e.txt`). Both prompts were then answered with Esc ("Claude Code didn't
start because this folder isn't trusted."). Nothing was trusted.

| File | Folder | Pane |
| --- | --- | --- |
| `root` | the repository's root | 120×40 |
| `linked` | the linked worktree | 120×40 |
| `linked-80x24` | the linked worktree | 80×24 |
| `linked-80x20` | the linked worktree | 80×20 |

At a repository's root the prompt is 2.1.340's (`2.1.340/permission/trust.txt`):
`❯ No, exit` highlighted, then `Yes, I trust this folder`, over `enter to
confirm · esc to cancel`. The choices carry no numbers.

In a linked worktree, 2.1.346 adds three rows between `Security guide` and
the choices:

```
 This folder is part of the repository at:
 /private/tmp/claude-501/w346/repo
 Saying yes trusts that whole repository, including anything added there later, and its settings can run commands.
```

Its yes row there reads `Yes, I trust this folder and its repository`.
`No, exit` is still first and highlighted, and the hints are unchanged.

At 80 columns the last of those rows wraps at a space (`linked-80x24`). In a
pane shorter than the prompt, Claude drops the prompt's blank rows rather than
cut it (`linked-80x20`: 20 rows, no ` ↑ N more lines` marker).

The highlight is colour only (`ESC[38;5;153m` on `❯` and the label) and the
hints are dim grey (`ESC[38;5;246m`).

Test: `prompt::tests::claude_2_1_346_trust_in_a_linked_worktree_names_its_repository`.
