# Idea lanes report back to their conversation, and the report wakes it

- Date: 2026-12-07 to 2026-12-09
- Place: `feat-idea-lane-reports`
- Branch: `feat/idea-lane-reports`, merged as #791 (b0306b84)
- Planning files: `planning.tar.gz` beside this summary

## What shipped

A lane that an idea conversation starts (Ideas beta) can report to that
conversation, and the conversation hears it without anyone typing.

- **Address and record.**
  - An idea conversation's bus address is `idea:<idea>/<conv>`
    (`crates/worktrees-core/src/ideainbox.rs`, `IdeaAddress`).
  - Idea mode's `create_worktree` stamps `started_by.idea` on the lane
    (`StartedFrom::Idea` in `ui.rs`, `Link.idea` and `Link::conversation()` in
    `store.rs`, `ops::record_origin`).
  - Lineage shows the conversation as the lane's starter, and the
    conversation takes reports while it is live (`lineage.rs`,
    `lanefinish.rs`, `project.rs` `add_lineage`).
  - `cut_foreign_starter` cuts `idea` like `chat`.
- **Delivery: the conversation's own inbox**, at
  `<workspaces>/.engine/ideas/worktrees-messages`
  (`ideainbox::inbox_at`/`inbox_path`).
  - With no `to`, a report goes to that conversation while it is live, and
    otherwise to (main). The reply says which.
  - An explicit `to: idea:…` passes `ideainbox::reach_at` only when all of
    these hold: the project is registered and not private; the conversation
    exists; and the idea is linked to a workspace that holds the project.
  - The repo-mode server is `crates/worktrees-cli/src/mcp.rs` (`reach_idea`,
    `idea_starter`).
- **Idea mode** (`crates/worktrees-cli/src/mcp/ideamode.rs`):
  - adds the `messages` tool and `wait until:"message"`;
  - `report` takes `reply_to`;
  - the instructions, `start.md` (`ideasessions.rs`) and the lane's
    provenance line give the address and say how to report back.
- **The wake** (`crates/worktrees-api/src/ideawake.rs`, called from the host
  poll in `host.rs`).
  - When a PLACE's report lands, the engine types one fixed line into the
    idle conversation:
    `workspacewake::line_for("conversation", …)`, a count and the senders'
    addresses.
  - It goes through `agents::wake_at` (`ideasessions::idea_wake`).
  - It fires once per batch, at most once per `WAKE_GAP_MS` per
    conversation, and only with `beta_ideas` on.
  - Each line is audited as `Audit::idea_wake`, kind `idea`
    (`serve/audit.rs`).
- **App:** the lane header says "started by an idea conversation" and
  "reports to it" (`app/src/lanetree.ts`, `lineage.ts`). `App.tsx` and
  `Workbench.tsx` do not treat an idea starter as a place link.
- **AGENTS.md** names the idea wake as the workspace wake's one sibling (the
  owner's yes of 2026-12-09).

## Decisions

- **The conversation's inbox, not the linked workspace chat.**
  - A workspace may have no chat (the VM's had none) or several.
  - The person asked in the conversation.
  - The engine half of the workspaces folder is already denied to the
    conversation's file tools, and it stays out of the ideas folder, which may
    sync.
- **The wake rule was asked for first, and approved as proposed** (the
  owner, 2026-12-07):
  - only a place's message wakes;
  - a chat's or another conversation's message never does;
  - the fixed line holds a count and addresses only;
  - once per batch, with the gap;
  - the beta flag is read only;
  - every line is audited;
  - nothing reaches a paired device.
- **No chain.** The engine never wakes a place, and a chat cannot write to an
  idea inbox. So a chain the engine alone drives is at most place →
  conversation → chat.
- **The launch argv was left alone**: `feat/chat-mcp-always` owned that line.

## Dead ends and gotchas

- **`route_in` computes lineage with liveness always false**, so an MCP test
  that asserted `reports_to` there could never pass. The liveness rule is
  covered at the unit level in `lineage.rs` instead.
- **A new field fails `scope.rs`'s lineage drift guard**
  (`every_lineage_field_is_same_project_or_cut`) until it is listed. This is
  by design: `idea` had to be classified as cut.
- **An idea conversation keeps its MCP server for its whole life.** On the VM
  the conversation listed 18 tools and no `messages` until it was closed and
  resumed after the install. Check the `worktrees mcp` start time against the
  binary's mtime before testing a new tool.
- **Run `strings | grep` on a formatted literal and it finds nothing.** Check
  for a string that sits in the binary verbatim.

## Verification

- Every new test was shown red by a mutation, then restored by editing back:
  - the lineage cut and `reports_to`;
  - the MCP end-to-end test, under 3 mutations;
  - `lanetree-check` (3 cases);
  - `ideawake`, 7 tests. These include "a chat's or another conversation's
    message never wakes" and the gap test.
  - the audit record, `start.md`, and the provenance check (it now reads
    `ideamode.rs`; a planted `pair_begin` failed it).
- Gates through the gate slot were green: build, bats, lint, core, cli, api,
  app, tsc, cargo check app, and every `*-check.mjs`.
- VM end to end (`parallels-test`, 2026-12-07 17:10–17:11):
  - The Jellyfin idea conversation, resumed on the new CLI, started
    `jf-site:idea-report-check` (Sonnet).
  - The lane committed 8309b8a and reported to the conversation's address.
  - The engine typed the wake line, and the audit log recorded
    `wake`/`idea` at seq 3396.
  - The conversation called `messages` by itself and checked the commit.
  - Screenshots are in
    `~/.cache/worktrees/worktrees/feat-idea-lane-reports/vm-shots/` and are
    not committed.

## Follow-ups

- The review's open items are in ROADMAP ("Idea lanes' reports and the idea
  wake").
- **Left on the VM:** the jf-site lane `idea-report-check` (its place, tmux
  session and branch commit 8309b8a). It was left on purpose, because the
  recap lane may use it. My branch build is installed as
  `/Applications/worktrees.app` and `~/.local/bin/worktrees`, and the earlier
  build is in `~/wt-backup/`.
- A lane started before this build has no `started_by.idea`. It can reach its
  conversation only with an explicit `to`.
