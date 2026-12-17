# Claude Code 2.1.350: the composer, and what moves `#{session_activity}`

Captured on 2026-12-16 for `fix/chat-composer-keystroke-witness`. The owner's
send from the chat was refused with "Claude's input already has text in it,
typed in the terminal" (`ERR_MID_INPUT`), when no one had typed anything.

## The cause

The box that refused the send belonged to a live `(main)` Claude, binary
2.1.348. It was read with `capture-pane -e -p` only; nothing was typed into it.
Its box row was:

    \e[39m❯\xa0\e[38;5;240myeah deploy it\e[39m

That is Claude's own suggested reply. It is drawn in 256-colour 240, a grey,
and **not** in SGR 2 (dim). The reader (`agent::body_starts_dim`, now
`body_is_claudes`) knew only dim. It took the suggestion for someone's draft,
so `prompt::composer_empty` said `Some(false)`. `prompt::feed_claude`'s check
before the first paste would have refused it as well (`Drew::Other` →
`FeedStop::Foreign`). The audit log has the `agent_send` error against that
session at 23:29:34Z. Of the 17 live Claude panes read that evening, it was
the only one whose box showed any text.

The grey is not the same number everywhere. That pane drew its rules in 245
and the suggestion in 240: the light palette, whose idle placeholder is the
same 240. The scratch below drew the dark palette: rules in 244 and a busy
`❯` in 248. Claude's own text is dim, or one of the greys its themes draw it
in, as measured in every theme (`2.1.351/themes/`, whose README gives the
values and the rule). A person's draft is drawn in the default foreground (39)
in all seven themes. The 2.1.309–2.1.346 fixtures and these show that too, along
with every hue Claude uses for a draft (`/` commands in 153).

`suggestion-2.1.348-live.e.txt` is that capture. Its box row is verbatim. Two
things in it were changed: the history text above the box (to one neutral
line) and the session name in the bottom edge (`scratch-(main)`, padded with
rule characters so the row keeps its width of 151).

## How the rest were captured

The scratch ran the 2.1.350 binary by its path,
`~/.local/share/claude/versions/2.1.350`. The installed `claude` moved to
2.1.351 during the session through the owner's own updater. It ran on a
private tmux 3.7b server (`tmux -L` on every call), in a scratch repository
with one commit. It was launched the way worktrees launches a pane-0 Claude:
`--plugin-dir <claude-guard> --name <session> --plugin-dir <claude-prompt>`,
plus `--permission-mode default` and `--model haiku`, with
`DISABLE_AUTOUPDATER=1`. The pane is 120×40.

Lines Claude was asked were pasted the way the host pastes (`set-buffer`, then
`paste-buffer -p`, then Enter). Drafts were typed by the host with `send-keys -l`,
or with keys from a client attached on a pty (`busy-*`, `pasted-typed`). Each
file is `capture-pane -p` (`.txt`) or `capture-pane -e -p` (`.e.txt`).

| file | box | the reader |
|---|---|---|
| `idle` | the placeholder `\e[2mTry "…"` | empty |
| `empty-after-turn` | `❯` and nothing after a reply | empty |
| `recap` | `/recap`'s answer is in the history (`⎿ …`), not the box | empty |
| `typed` | `hello typed draft`, default foreground | draft |
| `typed-slash` | `/cle`, with the command menu open | draft |
| `typed-at` | `look at @READ`, with the file menu open | draft |
| `pasted` | `[Pasted text #1 +…]` | draft |
| `pasted-typed` | that, then ` and more` typed | draft |
| `busy-empty` | a turn running, the `❯` grey (`\e[38;5;248m❯\xa0\e[39m`) | empty |
| `busy-typed` | the same, with `a draft typed mid-turn` | draft |
| `busy-queued` | that draft queued; the dim `Press up to edit queued messages` | empty |
| `suggestion-2.1.348-live` | Claude's grey suggestion (above) | empty |

`agent::tests::claude_2_1_350_composer_fixtures` reads every row of that table.

**Not reproduced: a suggestion on 2.1.350.** The scratch (2.1.350, and 2.1.348
in a second window) never drew one: not with
`CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION=1`, not with a client attached, not after
a reply that ended on a question. `~/.claude.json` holds
`promptSuggestionUnusedStreak: 21`, which may hold them back. This was not
verified, and nothing writes that file. So the only suggestion here is the
live one from 2.1.348.

## The witness: what moves `#{session_activity}`

The fix does not lean on the reader alone. Whenever the host sees a Claude
box empty, it records (pane, session, `#{session_activity}`). It reads that
value BEFORE the capture, and only when the session has been quiet for two
seconds. A later send that finds text in the box goes over it only while
that value has not moved: nobody can have typed it. The proof before Enter
still runs. Measured on tmux 3.7b, with the private server's Claude, a client
attached on a pty, and the value read before and after each act, one second
apart:

| act | `session_activity` |
|---|---|
| Claude redrawing on its own (spinner, idle) | still |
| host `capture-pane -e -p` | still |
| host `send-keys -l x`, `send-keys BSpace` | still |
| host `paste-buffer -p` | still |
| host `copy-mode -e`, `send-keys -X scroll-up`, `-X cancel` | still |
| a client's key, and its Backspace | **moves** |
| a client's mouse wheel up and down (SGR reports; Claude asks for the mouse) | **moves** |
| a client's click (press and release) | **moves** |
| a client's focus in and out | **moves** |
| a client's resize | still |
| a client's detach | still |

The host's acts never move it, so the host's own paste and Enter do not spoil
the record. A key, the wheel and a click do. That means scrolling the
terminal drops the record, and the next send falls back to the screen read.
A resize does not move it, and a resize types nothing.

**The hole: a grouped session, or a linked window.** A key from a client of
another session in the same group (`new-session -t`) reaches the pane: the
box showed `❯ y`. But it moves only THAT session's activity. The same holds
for a window linked into another session (`link-window`). Worse,
`display -t %pane` then answers with the other session's name. So the witness
reads `#{session_name}`, `#{session_activity}`, `#{session_group_size}` and
`#{window_linked}` through the pane (`tmux::pane_activity`). It fails closed
unless the name is the lane's, the group has at most one member, and the
window is not linked. `#{session_grouped}` stays `1` after the other member
is gone, so it is not used. `#{session_group_size}` is empty for a session
that was never grouped, and `1` once the partner has gone.

**One-second resolution.** A key typed in the same second as the baseline
read would not move the value. So the baseline is read before the capture
that proves the box empty, and only when it is at least two seconds old
(`QUIET_SECS`).

**The residual window.** A key typed after the send's activity check and
before the first paste is not seen by the check. That is about one capture,
a few milliseconds. The paste then lands beside that key. The proof before
Enter (`prompt::submit_claude`: the box must hold exactly the message) refuses
to submit it, and the person sees the text in the box. Closing that window
would need one atomic tmux step that checks and pastes. tmux has none.

**The host's own acts move no `session_activity`, so they keep a
generation.** A send, a wake, a command or a `!` line, an answer, an
interrupt and a restart each drop the lane's record and move its session's
generation as they start, and again as they end, after their last proof
(`agents::Acting`). A baseline carries the generation it was read in, and a
record is kept only in that same generation (`Agents::note_empty`). That
matters for a read that takes no lock, `agent_prompt`, which records whenever
it sees the box empty. Take a stop that lands between that read's capture and
its record. Esc puts the person's unanswered message back in the box, and the
transcript cannot prove it, so the stop stays `unconfirmed` and the text
stays. The read's capture still shows the box empty, but the generation has
moved, so nothing is recorded. A read whose baseline came after the act began
may record, and the act's end then drops that record. Shown by
`agents::tests::a_read_does_not_record_a_box_a_stop_refilled_in_its_window`
and `an_act_ends_by_dropping_what_a_read_recorded_during_it`. What remains is
an act whose effect is drawn later than its last proof: a read that starts
after the act has ended can still capture the box before Claude redraws it.

**What the witness does not cover.** It covers Claude only. Codex, pi and
kimi keep the screen read; their drafts are not drawn in a grey, and none of
their screens was measured here. Records are kept in memory only, for 30
minutes, and a restart forgets them. Only a capture that shows the box empty
makes a record.
