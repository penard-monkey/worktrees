Captured as `../question/README.md` says (Claude Code 2.1.340, Haiku 5.5,
`--name w340-lane`, private tmux server, 2026-12-09), 120×45.

**2.1.340 refuses an option's `preview`.** Claude was asked for one
single-select question whose options carry a preview. The tool call failed
before any screen was drawn, with `InputValidationError: Only an option's
label and description are shown here, not previews. Write what the user
needs to compare in your reply or in the descriptions, then ask again with
those two fields alone.` Claude retried at once without previews, putting
each preview into its description. So 2.1.340 has no preview screen, and
`../../2.1.316/preview/` stays the only layout of it.

- `refused-then-asked`: `Invalid tool parameters` in the transcript, then the
  retried question, an ordinary lone question.
- `hook-retried.json`: the retried call, as the hook saw it.
