# Claude Code 2.1.351: the composer in every theme

Captured on 2026-12-16 for `fix/chat-composer-keystroke-witness`, after the
security review asked whether the reader's grey rule
(`agent::body_is_claudes`) could take a typed draft for Claude's own text in
some theme.

## How

The theme table could not be read out of the binary. 2.1.351 is a Bun build
that embeds bytecode, not source. Its strings hold the colour values
(`rgb(95,95,95)`, `ansi:blackBright`, …) in one de-duplicated pool, with no
key beside any of them, so `strings` and `grep` cannot say which value is
which theme's `text`, `inactive` or `subtle`.

So each theme was measured on screen. `theme` is a settings key: its values
are `auto`, `dark`, `light`, `dark-daltonized`, `light-daltonized`,
`dark-ansi` and `light-ansi`, per the extension's
`claude-code-settings.schema.json`. The owner's is `auto`, in
`~/.claude/settings.json`. A scratch Claude got each theme from a file passed
with `--settings`, which adds a settings layer for that session and writes
nothing. `/theme` and `/config` were never run: they write the owner's
`~/.claude.json`, because HOME is shared.

The scratch was the 2.1.351 binary, launched the way worktrees launches a
pane-0 Claude (`--plugin-dir <claude-guard> --name <session> --plugin-dir
<claude-prompt>`), with `--permission-mode default` and
`DISABLE_AUTOUPDATER=1`. It ran on a private tmux server (`tmux -L`), in a
120×30 pane, in a scratch repository. The draft `hello typed draft` was typed
with `send-keys -l`, and each file is `capture-pane -e -p`.

- `<theme>-256-*`: run inside tmux, as worktrees runs it. Claude drew 256
  colours there even with `COLORTERM=truecolor` or `FORCE_COLOR=3` in its
  environment. tmux itself keeps a 24-bit colour: a `printf` of
  `38;2;95;95;95` captures back unchanged.
- `<theme>-24bit-*`: the same, with `TMUX` unset in Claude's environment.
  Claude then drew 24-bit colour.
- `auto` resolved to the dark palette in the scratch. The owner's live
  `(main)`, also `auto`, drew the light palette (rules 245, its suggestion
  240), so `auto` follows the terminal it is drawn for.

## What each theme draws

| theme | typed draft | placeholder `Try "…"` (Claude's) | box rules |
|---|---|---|---|
| dark, dark-daltonized, auto (dark) | default (39) | dim | 244 / `136;136;136` |
| light, light-daltonized | default (39) | 240 / `95;95;95` | 245 / `138;138;138` |
| dark-ansi | default (39) | dim | 37 |
| light-ansi | default (39) | 90 | 37 |

The dark themes draw their other inactive text (a busy `❯`, hints) in 248,
or `168;168;168` in 24-bit colour.

- **A typed draft is the default foreground in all seven themes**, at both
  colour depths. `agent::tests::no_themes_typed_text_reads_as_claudes_own`
  reads every file here.
- **In the light themes, the placeholder of an idle Claude is grey, not
  dim.** Under a dim-only reader, a light-themed Claude's box read as a
  draft even when it was idle and empty, and the chat refused every send to
  it. The live suggestion that refused the owner's send (`2.1.350/composer/`)
  was that same grey, 240, from a `(main)` that was drawing the light palette.

## The rule these narrow it to

Claude's own text is dim, or one of the greys its themes use for it:

- 24-bit: within 6 of `80`, `95`, `153` or `168` on every channel, with the
  channels within 6 of each other.
  - `95` and `168` are from this table.
  - `153` and `80` are 2.1.314's dark inactive and subtle text, in 24-bit
    colour (`2.1.314/*.e.txt`).
- 256 colours: 238–249 of the greyscale ramp. That is where those four
  greys land (239, 240, 246, 248), one step either side.
- Colour 8 and SGR 90: bright black, light-ansi's placeholder.

That leaves out the ramp's dark and light ends (232–237, 250–255) and the
near-black and near-white greys, where a theme's text colour could land.
`agent::tests::a_coloured_or_default_typed_draft_is_still_a_draft` holds
those as drafts.

**Not measured:** a suggestion in any theme on 2.1.351. None appeared in the
scratch, as on 2.1.350. The rule takes it to be drawn like the placeholder,
which is what the one live suggestion (light, 240) was. A custom theme
(`custom:…`) is not covered. If one drew a draft in a grey the rule takes for
Claude's, the box would read empty and the message would be pasted beside
that draft. It would not be sent: after a paste, the box must show the text
pasted so far, and before Enter it must hold exactly the message
(`prompt::feed_claude_over`, `submit_claude`), so the send stops and says so.
