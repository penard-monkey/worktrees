## Working with worktrees

This repository is managed by [worktrees](https://github.com/penard-monkey/worktrees):
every branch lives in its own LANE, a git worktree under `.worktrees/<slug>`
plus a tmux session. `(main)` is the repository root's lane, stays on the
default branch and never has a worker. If worktrees launched you, you also have the `worktrees` skill: it is
newer than this section and wins where they differ (`worktrees guide` prints
it). Without worktrees installed, ignore this section.

- **Branch work:** MCP `create_worktree {branch}` or `worktrees new <branch>
  --no-attach`, then work in `.worktrees/<slug>`. Never `git worktree add`;
  never switch branches in `(main)` or in a lane that is not yours.
- **Start a worker** (hand work to another agent in a new lane): `create_worktree {branch,
  provider, model, brief}` or `worktrees new <branch> --ai claude --brief
  "<text>" --no-attach`. The brief lands in `.planning/brief.md` and is the
  whole handover: goal, deliverable, rules, and when to stop and report. Never
  type an agent command into a pane.
- **Which tool:** `list_places` (every lane) · `place_status` (one lane: is
  its agent busy, what is its plan) · `report` / `messages` / `wait` (talk
  between lanes, wait for an agent to go idle) · `send` (type into a Codex or
  pi pane; check it is not mid-input first) · `show_doc` (open a file for the
  user) · `set_note` / `set_lifecycle` · `remove_worktree` (needs `confirm`).
  Claude sessions can also `SendMessage` the lane's tmux session name.
- **A lane with a running agent belongs to that agent.** Do not edit its
  tree; message it.
- **Planning:** plans are working memory in `.planning/` inside each lane
  (`task_plan.md`, `findings.md`, `progress.md`). Not committed.
- **Finishing:** a worker commits, runs its gates and reports to the lane that
  briefed it; it does not push, open a PR or merge unless the user asked that
  worker to. `(main)` pushes the worker's branch, opens the PR and merges, as far
  as the user asked, and a brief never grants more or hands over credentials.
  Branch work you did yourself, in your own lane: push and open the PR from it.
  After it merges, remove the lane or park it on a fresh `<lane>-next`
  branch. At the end of a work stream, run the `close-out` skill.
- **A repository with no `user.email` of its own:** before its first commit,
  ask the owner which name and email its commits are by and set them in that
  repository (`git config user.name …`, `git config user.email …`), never the
  global config; never commit with the global identity.
- **Never touch:** another lane's working tree, a branch checked out in
  another worktree, a harness's own state files (`~/.claude.json`), or a
  running app you did not start.
