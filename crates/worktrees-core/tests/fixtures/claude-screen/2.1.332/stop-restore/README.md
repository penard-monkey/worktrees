# Esc on a message Claude has not answered: it REWINDS it (Claude 2.1.332)

Measured 2026-11-25 on Claude Code 2.1.332, launched as worktrees launches it
(`--name rs-lane`, `DISABLE_AUTOUPDATER=1`, no `XDG_DATA_HOME`), in a scratch
git repo on its own tmux server (`tmux -L wtrs`, killed by name afterwards),
100x30. Text was typed with `send-keys -l`, Enter, then `Escape` after 0.15 s
(before the first token). Screens are `capture-pane -e -p`, the way
`agents::capture` reads Claude. The model was Sonnet 5.5 in auto mode.

## What Esc does (the owner's report of the same day)

Esc, ONE press, 0.15 s after Enter: Claude takes the message OUT of the
conversation and puts its text back in the input box. No `Interrupted ·
What should Claude do instead?` mark, no hint on the status row, and the box
holds the words at once (the first capture, 0.1 s later, already shows them).
`agent_interrupt` used to call that `unconfirmed` (Drafted is not Idle) and
the chat kept the message as a sent bubble, with Claude's box full:
`agent_send` then refuses with `ERR_MID_INPUT`.

A turn that has already begun to reply is NOT rewound: Esc stops it, writes
`[Request interrupted by user]` and the mark, and the box stays empty
(`2.1.316/interrupt/`).

## Which key clears the box

| Key | Box of one line | A wrapped line (2 rows) | Three lines (`\` + Enter) | Side effect |
|---|---|---|---|---|
| Ctrl+U | cleared | clears ONE ROW: the first stays | not measured | `ctrl+y to paste deleted text` |
| Esc, Esc | `esc again to clear` armed, nothing cleared | same | not measured | a 3rd Esc would clear; on an empty box two Esc open rewind |
| **Ctrl+C** | cleared | **whole box cleared** | **whole box cleared** | `Press Ctrl-C again to exit` for under a second (0.5 s: shown, 1 s: gone) |

So `Key::ClearInput` is Ctrl+C: one key, the whole box. Its trap: a second
Ctrl+C inside that second QUITS Claude, and on an EMPTY box a first one arms
the same hint. `agent_interrupt` presses it once, only on a box that a fresh
capture shows holding exactly the message the transcript says was taken back.

## The queued path does not strand anything

A message sent while a turn runs shows `⎿ Queued · ctrl+x ctrl+s to send now`.
Esc then interrupts the running turn and Claude SUBMITS the queued message as
the next turn (transcript: `queue-operation enqueue`, `dequeue`, an
`[Request interrupted by user]` entry, then the queued line as a prompt). The
box stays empty: nothing is put back, the chat's queued bubble is true.
Measured twice (0.3 s and 1 s after queueing).

## The transcript

`rewind-transcript.jsonl` is this scratch session's, cut to `user` /
`assistant` (text cut to 60 characters, no tools), `last-prompt` and
`queue-operation` lines, nothing else, written compact as Claude writes it.
Its content is the scratch session's own, never another project's.

A rewind writes NOTHING: the entry (`uuid` `ffdcc3ff…`) stays, with no
marker, until the next prompt. That prompt hangs from the SAME `parentUuid`
(`f1030060…`, the previous turn's `[Request interrupted by user]` entry), so
the taken-back entry is a LEAF beside its sibling: four prompts share that
parent here (three taken back, one that went on to a reply). Also seen:

- the next prompt after a rewind is followed by `last-prompt` with
  `leafUuid: 00000000-…` and `explicit: true`; the first rewound line has no
  such record, so it is not a reliable marker;
- a taken-back entry has no assistant or user child. An `attachment` entry
  may hang from a prompt, which is why `turns::ClaudeReader::rewound` counts
  only user and assistant entries as continuing it.

`turns::claude` drops a prompt that has no such child when a LATER prompt
shares its parent. Until the next message nothing in the file says it, so the
newest rewound line is still a turn there (`agent_interrupt`'s `restored`
tells the chat, which hides it by id).

## Files

- `before-esc.e.txt` — tail (8 rows) of the screen 0.15 s after Enter: the
  turn running (`esc to interrupt`).
- `after-esc.e.txt` — the whole screen after the Esc: the message is in the
  box. It also holds an earlier turn's `Interrupted ·` row from this session;
  tests strip it (`unmarked`) where they need no mark.
- `after-esc-wrapped.e.txt`, `after-ctrl-u*.e.txt`, `after-ctrl-c-*.e.txt`,
  `after-esc-esc-wrapped.e.txt` — the rows of the table above.
- `queued-before-esc.e.txt`, `queued-after-esc.e.txt` — the queued path.
- `rewind-transcript.jsonl` — above.
- `codex-0.172.0-*.txt` — NOT used by any code: see below.

## Codex 0.172.0, measured, not acted on

Same shape: Esc 0.3 s after a message puts the text back in Codex's composer
(`codex-0.172.0-restored-two-lines.txt`: the first message, then a second one
typed after it, one box), and Ctrl+C clears the box whole, no exit hint seen
(`codex-0.172.0-after-ctrl-c.txt`). Launched in a scratch repo with the
inline `-c 'projects={"<repo>"={trust_level="trusted"}}'` allowance, so no
config was written. But a message taken back this early reaches NO rollout
(`~/.codex/sessions` had no file for the run), so there is nothing to
cross-check the box against, and `agent_interrupt` clears nothing for Codex:
it still reports `unconfirmed`, and the chat's `paneDraft` banner covers it.
kimi is not installed here: not measured.
