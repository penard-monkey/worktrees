# Claude Code 2.1.346: a `!` line (shell mode)

Captured on 2026-12-12 from a scratch Claude Code 2.1.346, for the chat's
shell line (`agent_command` with the name `!`, `prompt::claude_shell_box`,
`prompt::submit_shell`). It ran on a private tmux server (`tmux -L` on every
call), launched as worktrees launches a pane-0 Claude (`claude --name
<session>`), with `DISABLE_AUTOUPDATER=1`, `--permission-mode default` (manual
mode, so no auto mode decided anything) and the Haiku model, in a scratch
repository's root, `/private/tmp/claude-501/wbang/repo` (`git init` and one
empty commit). The pane is 120×40.

Every line was put in the box the way the host types: `tmux set-buffer` then
`paste-buffer -p` (a bracketed paste), then Enter as its own key. Each file is
`tmux capture-pane -p` (`.txt`) or `capture-pane -e -p` (`.e.txt`).

## What was measured

- **A paste whose first character is `!` puts an empty box in shell mode.**
  No separate `!` key is needed. The box's row reads `! <command>`: the `!` in
  colour 211, then a no-break space, then the command. The rules above and
  below stay grey (244). The status row under the box is `  ! for shell mode`,
  also in colour 211. The ordinary composer's `❯` is gone, so every reader of
  that composer (`agent::prompt_body`, `prompt::composer_empty`) sees no
  composer there. That is why `agent_send` and a slash command refuse a box
  someone left in shell mode (`ERR_NO_COMPOSER`).
- **Enter runs the command in Claude's shell.** The history shows `!
  <command>` and `⎿ <output>`. The box goes back to an empty `❯` at once.
  A slow command shows `⎿ Running…` with `esc to interrupt` in the status row
  (`running`). The transcript gets the person's `<bash-input>` and the
  `<bash-stdout>` as `type: "user"` entries (`turns::Notice::Shell`).
  **The model then answers them**: a shell line starts a turn (`ran`, `busy-ran`).
- **Sent while a turn runs, it is QUEUED.** It shows `⎿ Queued · ctrl+x ctrl+s
  to send now`, and the empty composer's placeholder becomes `Press up to edit
  queued messages` (`busy-queued`, `two-queued`, `tools-queued`). When the turn
  ends it runs as a shell line (`busy-ran`, `tools-ran`). The transcript's
  `queue-operation` enqueue holds the command without its `!`.
  - It is not merged into a queued message. `two-queued` has a message and
    then a `!` line queued; each ran on its own, the message as a message.
  - It is not absorbed into a turn that is using tools (`tools-queued`: a
    turn of ten Read calls). It ran after that turn, as a shell line
    (`tools-ran`).
  - Esc on the running turn interrupts it, and the queued line runs at once
    (`queued-esc`).
- **History is drawn as a ghost.** If the typed text is the start of an earlier
  shell line, Claude draws the rest of that line dimmed after the cursor. The
  first ghost character, the one under the cursor, is drawn plain. Enter runs
  only the typed text: in `ghost`, `echo bang` is typed, `-paste-1` is the ghost,
  and `echo bang` ran. The reader drops the dim run and the one plain cell
  before it.
  - `ghost-space`: `echo` is typed and the ghost is ` bang`, with a plain
    space under the cursor.
  - `ghost-one`: `echo ban` is typed and the ghost is a single `g`. It is
    drawn entirely plain, so it cannot be told from typed text. The box
    therefore reads `echo bang`, the line `!echo ban` never matches, and
    nothing is submitted. That refusal is safe.
- **In shell mode, `/ @ ! #` are the shell's text.** `!ls @` opens no file menu
  (`at`), `!/clear` no command menu (`slash-in-shell`), `!# note` no memory
  prompt (`hash-in-shell`), and `!!echo x` stays in shell mode with the
  command `!echo x` (`bang-bang`). So the command has no leading-character
  rule (`harness::typed_shell_ok`). The composer keeps `typed_line_ok`.
- **A long paste is folded.** A 1004-byte shell paste shows as `! [Pasted text
  #1]`, and the status row becomes `paste again to expand` (`collapsed`). A
  511-byte command (`!` + 511 = 512 bytes) shows whole, wrapped at spaces
  (`wrapped-512`; `wrapped` is a 292-byte one). The fold size between the two
  was not measured, so `slash::SHELL_LINE_MAX` is 512 bytes for the whole
  line, `!` included.
- **Clearing a shell box.** Ctrl+C on a box holding a command clears it but
  stays in shell mode: the row becomes `! ` (empty, `empty`), with `ctrl+c again
  to exit` armed. A second Ctrl+C there would quit Claude. Backspace on the
  empty shell box leaves shell mode. That is why `ERR_SHELL_UNSEEN` says
  "Ctrl+C once, then Backspace".

## Files

| File | What it shows |
| --- | --- |
| `idle` | the composer before any `!`: `❯` and its `Try "…"` placeholder |
| `pasted` | after the paste `!echo bang-paste-1`: shell mode, the command in the box |
| `ran` | after Enter: the command and its output in the history, the model's reply, an empty `❯` |
| `running` | `!sleep 4; echo slow-done` after Enter: `⎿ Running…`, `esc to interrupt` |
| `busy-pasted` | `!echo mid-turn-1` pasted while a turn runs: shell mode over a running turn |
| `busy-queued` | that line after Enter: queued, `Press up to edit queued messages` |
| `busy-ran` | the turn ended: the queued line ran as a shell line, then a reply |
| `two-queued` | a message queued, then `!echo queued-second`: two queued items, kept apart |
| `queued-esc` | `!echo queued-then-esc` queued, then Esc on the turn: it ran at once |
| `tools-queued` | a `!` line queued behind a turn of ten Read calls |
| `tools-ran` | that turn ended: the line ran after it, not inside it |
| `ghost` | `echo bang` typed, with the ghost `-paste-1` |
| `ghost-space` | `echo` typed, with the ghost ` bang` |
| `ghost-one` | `echo ban` typed, with the one-character ghost `g`, drawn plain |
| `wrapped` | a 292-byte command, wrapped over three rows |
| `wrapped-512` | a 511-byte command (a 512-byte line), shown whole |
| `collapsed` | a 1004-byte command: `! [Pasted text #1]`, `paste again to expand` |
| `empty` | a shell box cleared with Ctrl+C: `! `, still in shell mode |
| `at` | `!ls @`: no file menu |
| `slash-in-shell` | `!/clear`: no command menu |
| `hash-in-shell` | `!# note`: no memory prompt |
| `bang-bang` | `!!echo x`: the command `!echo x` |

## Not measured

- **Codex.** Its `!` was not measured. A scratch Codex starts at its
  folder-trust prompt, and the brief forbids answering that prompt or writing
  `~/.codex/config.toml`. So `agent_command` refuses a `!` line for Codex, and
  names Codex. The per-launch override `-c 'projects={"<path>"={trust_level=
  "trusted"}}'`, which writes no config, could make such a measurement
  possible later. pi and kimi are refused the same way.
- A pane narrower than 120 columns. The reader compares the box with the
  command word by word, so a wrap at a space is read. A wrap inside a word
  would read as two words and be refused, which is the safe answer.
