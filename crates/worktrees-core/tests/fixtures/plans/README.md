# Plan reader fixtures

Each `<name>.md` is a plan document and `<name>.json` is what
`worktrees_core::plans::read` answers for it, serialized. Two checks hold the
pair:

- `plans::tests::the_golden_fixtures_read_as_recorded` (Rust) reads every
  `.md` here and compares the reader's answer with its `.json`, so a change
  to the reader that moves a line number or a word fails there first.
- Nothing in the app reads them any more: the windows stopped drawing a
  plan's problems when the Plan panel went (the owner, 2026-12-06). A
  workspace chat's plan tools still get the reader's answer.

`jellyfin-typo.md` is §2.2's example with one typo (`projet:`) in `## Work`.
To re-record after a deliberate reader change:
`WT_PLANS_RECORD=1 cargo test -p worktrees-core --lib plans::tests::the_golden`.
