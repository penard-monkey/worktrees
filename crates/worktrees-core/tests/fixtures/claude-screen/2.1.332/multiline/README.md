Captured with `tmux capture-pane -e -p` from Claude Code 2.1.332 on macOS,
2026-11-29, at 80×24 unless noted. Launched by `worktrees new lane --ai claude
--model haiku --no-attach` on a private tmux server (`tmux -L …`), so the three
`--plugin-dir`s and `--name` are all there (the name sits in the rule above the
box), with `DISABLE_AUTOUPDATER=1`. The directory was a scratch repo under `/tmp`.

`long-80x24-N`: the 777-byte one-paragraph message that stopped a chat send
"after about 608 of 777 bytes" (`FeedStop::Unreadable`), pasted as ONE
`paste-buffer -p` of 152 bytes per call (`4 × Pace::chunk_bytes()` at 80×24),
captured 0.35 s after each call. `N` is the call, from 0:

| N | bytes in | box |
|---|---|---|
| 0 | 152 | 2 rows, the prompt row `❯` on the first |
| 1 | 304 | 5 rows |
| 2 | 456 | 7 rows: FULL, and still the prompt row on top |
| 3 | 608 | scrolled: top edge `─── ↑ 2 more ─── repo-lane ─`, 7 rows under it, **no `❯`** |
| 4 | 760 | `↑ 4 more` |
| 5 | 777 | `↑ 4 more` |

`empty-80x24`: the box after a fresh launch (the dim `Try "…"` placeholder).

## What 2.1.332 changed

**A scrolled box has no prompt row.** On 2.1.318 the `❯` stayed on the first
visible row of a scrolled box (`2.1.318/multiline/tall`). On 2.1.332 the top
edge itself turns into `─── ↑ N more ─── <name> ─`, N being the rows above, and
the rows under it are the last ones of the draft. `agent::prompt_start` wants a
prompt row under an edge, so every look at a scrolled box found no box at all,
`feed_claude` waited out `DRAW_MS` and answered `Unreadable`: the first look
after the draft passed the window (7 rows at 24). `agent::box_top` reads the
marker as the top (`is_scrolled_edge`: column 0 only, because a message's own
rows are indented).

Everything else in the 2.1.318 table held, re-measured:

| What | 2.1.332 |
|---|---|
| One paste collapses to a placeholder | 4 lines (3 stay whole); `x`×800 stays, `x`×850 collapses; prose of 800 stays, of 850 collapses |
| A paste with one line break | literal at 11+ rows; a placeholder at 10 and under |
| The box wraps at | 76 of 80 columns (`cols - 4`), at a word |
| A long token | `tokens-40`: four 40-character tokens, a row each |
| A paste with a leading line break | a blank first row, then the rest |
| A tall draft's window | `box_window` held at every height: 12-17 → 3, 18-19 → 4, 20-21 → 5, 22-23 → 6, 24-25 → 7, 26 → 8, 28 → 9, 30 → 10, 32 → 11, 34 → 12, 36 → 13, 40 → 15, 44 → 17, 50 → 20, 60 → 25, 70 → 30 (70 short lines by one-line pastes, 120 columns, counting rows under the top edge) |

## Not re-measured, and what was seen instead

Everything that needs a message SUBMITTED (the `<pasted_content>` record, `/ ! #
@` on later lines, a trailing `;`, Enter at the terminal, a queued message, how
long `paste again to expand` lasts) was not run: it spends model turns, and none
of it is read by the code this change touches. The 2.1.318 values stand until a
run of `docs/claude-paste-manual-checks.md` says otherwise.

The `[...Truncated text…]` fold was NOT seen: 150 lines of 100 characters (15 KB)
pasted a line at a time and looked at every 0.15 s showed only `↑ 135 more`
and the last rows, never the fold. 2.1.318 folded near 10,000 characters.
`prompt::drew` keeps its fold rule for it; whether 2.1.332 folds at submit is
unknown.
