Captured as `../question/README.md` says (Claude Code 2.1.340, Haiku 5.5,
`--name w340-lane`, private tmux server, 2026-12-09), 120×45 unless the name
says otherwise. The session ran in manual mode (`--permission-mode
default`), so every permission prompt came up and the hook fired.

**The sweep of Claude's other prompts**, against `2.1.309`–`2.1.332`.

- **The key hints moved, and that alone hid every permission prompt.** They
  read `Tab to amend · ctrl+x r to report unwanted prompt · Esc to cancel`,
  or `ctrl+x r to report unwanted prompt · Esc to cancel` while a choice with
  no amend has the highlight. Up to 2.1.332 they STARTED with `Esc to cancel`.
- A blank row now sits between the closing dashed rule and `Do you want to
  proceed?`. There is no `Tip:` row.
- The choices are unchanged, `Yes, and switch to auto mode · …` included. The
  No amend still opens on `No, and tell Claude what to do differently` and
  reads as typed (`No, use a different name`).
- Edit is `Edit file` / `README.md`. Write is `Create file` / `notes.txt`,
  with `Do you want to create notes.txt?`.
- A prompt taller than its pane (`bash-tall-80x24`) draws its command rows
  behind ` │ ` as 2.1.316 did, and adds ` ↑ 16 more lines` between the choices
  and the hints.
- **The plan approval** is unchanged above its choices: the `▔` edge, `Ready
  to code?`, `Here is Claude's plan:`, the dashed box, an indented rule and
  `Would you like to proceed?`. Its hints are now `ctrl+g to edit in Vim ·
  …<the plan file's name, cut at its HEAD> · Esc to cancel`, so the screen no
  longer names the whole file. The hook record does.
- **The folder-trust prompt** is the same screen, but its hints are lower
  case: `enter to confirm · esc to cancel`. Esc exits Claude ("Claude Code
  didn't start because this folder isn't trusted."), and nothing was written
  to `~/.claude.json`.
- The PermissionRequest hook fires for AskUserQuestion, Bash, Edit, Write and
  ExitPlanMode, as before.

Files:

- `bash`, `bash-no`, `bash-no-amend`, `bash-no-amend-typed`: a two-command
  Bash approval (`hook-bash.json`). Then the highlight on No, Tab on it, and
  `use a different name` typed.
- `bash-tall-80x24`: a long Bash command in 80×24 (`hook-bash-tall.json`).
- `edit` (`hook-edit.json`) and `write` (`hook-write.json`).
- `plan-approval` (`hook-exit-plan.json`).
- `trust`: a second scratch Claude started in an untrusted folder,
  `/private/tmp/claude-501/w340/untrusted`.
