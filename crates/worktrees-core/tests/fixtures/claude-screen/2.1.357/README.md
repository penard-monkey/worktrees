Captured as `../2.1.340/question/README.md` says, with Claude Code
**2.1.357** (native install, macOS 27.2, Haiku 5.5) on 2026-12-23, in a
PRIVATE tmux server (`-L w357reason`), scratch git repos under
`/private/tmp/claude-501/wreason/`, `DISABLE_AUTOUPDATER=1`. The launch was
`claude --name w357-lane --model haiku --permission-mode default
--strict-mcp-config --plugin-dir <recorder>`. `hook-*.json` are the
recorder's PermissionRequest records (home dir rewritten to `/Users/u`).
Every visible character is verbatim. Nothing here was drawn by hand.

**`reason/`: a permission that says why it asks.** The repo's
`apps/api/notes.txt` and `apps/api/linked` are symlinks to a folder outside
it. Where the reason sits depends on the tool:

- **Bash: UNDER the box**, between its closing dashed rule and `Do you want to
  proceed?`, then a blank row. A path's or a hook's words are behind the same
  ` │ ` gutter a multi-row command has; a rule's (`Rule Bash(touch:*) from
  shared project settings says to ask.`) are not, nor is the hint under a
  rule's or a hook's (`/permissions to update rules`, `plugin hooks.json to
  update hooks`). 2.1.316 drew one with no gutter as well
  (`../2.1.316/interrupt/busy-permission.txt`).
- **Edit and Write: ABOVE the box.** `This will modify <path> (outside working
  directory) via a symlink` is under the file's path; a hook's words are
  behind the gutter, over it. Nothing was seen under the box.
- **So a clipped edit or creation loses its reason** off the top. For a hook's,
  Claude says so on the marker row: ` ↑ 24 more lines · flagged by a hook`.
  For a symlink's it says NOTHING (`edit-tall-80x24`, `write-tall-80x24`:
  ` ↑ 23 more lines`), and the hook record has no reason either, only the
  folders in `permission_suggestions`, which are also in choice 2's label.
- A clipped Bash approval's marker has no such words: its reason is on screen.
- In a short pane a prompt that fits drops its blank rows around the box.

Files (120×45 unless the name says otherwise, `by-hook-*` 80×24):

- `bash-tall-80x24`: the shape of the report this was captured for, a command
  taller than its pane with a symlink's reason under it.
- `bash-tall-3-80x24`, `bash-tall-3-no-80x24` (the highlight on No): the same
  from a linked place's long path, `acme-storefront/.worktrees/feat-…`. Three
  choices, the widening one over three rows, and a path the pane's edge breaks
  mid-word (`feat-seasonal-cat` / `alogue-…`).
- `bash-80x24`, `bash`: the same reason on a command that fits.
- `bash-ask-rule`: `permissions.ask` in the project's settings.
- `edit-80x24`, `write`: a symlink's reason, whole.
- `edit-tall-80x24`, `write-tall-80x24`: the same, clipped, the reason gone.
- `by-hook-bash`, `by-hook-bash-tall`, `by-hook-edit`, `by-hook-write`,
  `by-hook-write-tall`: a PreToolUse hook that answers `ask` with a two-line
  reason.
