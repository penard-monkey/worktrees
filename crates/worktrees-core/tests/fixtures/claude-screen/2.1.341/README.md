Captured as `../2.1.340/question/README.md` says, in the same private tmux
server and pane, 120×45, on 2026-12-09, but with Claude Code **2.1.341**
started by its version file (`~/.local/share/claude/versions/2.1.341`,
`DISABLE_AUTOUPDATER=1`, `--name w340-lane`, manual mode). The machine's
`claude` moved to 2.1.341 while 2.1.340 was being measured.

**2.1.341 draws 2.1.340's prompts with every key hint in lower case.**
Nothing else differed on these screens.

- A question's hints are `↑/↓ to navigate · ←/→ to switch · enter to select ·
  esc to cancel`. On the free-text row they read `enter to submit · ctrl+g to
  edit in Vim`, and on a multi-select `space to toggle` and `enter to
  confirm`.
- A permission's hints are `tab to amend · ctrl+x r to report unwanted prompt
  · esc to cancel`. On this Bash prompt they read the same with the highlight
  on No.
- The tab bar, `Ask`, the current tab in reverse video, `✔`, the review and
  `Type something else` are as in 2.1.340.

Files:

- `form/`: two questions (`hook-two.json`).
  - `first`: tab 1.
  - `text-row`: tab 1 with the highlight on the free-text row.
  - `second`: `→` to tab 2.
  - `second-after-first`: Enter on Red.
  - `review`: after Enter on Small.
- `multiselect/`: one multi-select (`hook-lone.json`).
  - `lone`: as asked.
  - `lone-on-submit`: the highlight on Submit.
- `permission/`: a Bash approval (`hook-bash.json`).
  - `bash`: as asked.
  - `bash-no`: the highlight on No.
