---
name: worktrees
description: Use BEFORE any branch work in a repository managed by Riverpup (it has lanes under .worktrees/ or a .worktrees.toml) — creating a branch, fixing something for a PR, handing work to another agent, releasing, or cleaning up. Covers lanes, briefs, workers, messaging, finishing, and what never to touch.
---

# Working in a worktrees-managed repository

A **lane** is a git worktree with its own tmux session. It keeps its session,
state and plan while idle and across branch changes. The base checkout
`(main)` is a lane that never has a worker.

A **worker** is one agent run on one brief in a lane. It works on this
machine only, commits on its branch, reports and finishes. The lane stays.
Each lane has at most one worker at a time. A worker reports to the nearest
lane above it whose worker is still running, or to `(main)` if none is.

A **nest** is a lane created by a worker, under that worker's lane. It has
its own worker. Nests can be any depth. Riverpup records these links.
On disk the branch lanes are siblings under `.worktrees/`.

Declared state (lifecycle, pin, note)
lives in `.worktrees.places.json`; everything else is read live from git and
tmux. The repository's own AGENTS.md / CLAUDE.md wins on repo-specific rules
(gates, branch names, release steps).

## Doing branch work yourself

- Create a lane: MCP `create_worktree {branch}` or `riverpup new <branch>
  --no-attach` (attaching would take over your own terminal); the same goes
  for `riverpup open <slug> --no-attach`. Then work in its directory,
  `.worktrees/<slug>`.
- Never `git worktree add` by hand: the tree gets no session, and outside
  `.worktrees/` it is invisible to the app and to `list_places`.
- Never switch branches in `(main)` or in a lane that is not yours.
  Moving YOUR OWN lane to another branch is fine; it is what a lane is for.
- Branch off a freshly fetched default branch. A branch can be checked out in
  only one worktree at a time; never force it into a second.

## Handing work to another agent (a worker)

- Start a worker with MCP `create_worktree {branch, provider, model, brief}`,
  or `riverpup new <branch> --ai <provider> [--model <model>] [--brief <text> | --brief-file <file>|-]
  --no-attach` (`riverpup open <slug> --ai … --no-attach` for a lane that
  exists). Always pass `--no-attach`: the lane belongs to the other agent, and
  attaching would take over your own terminal. `provider` picks
  the agent (claude, codex, pi, kimi) and `model` its model; pi's is
  `<host>/<id>`, for example `lm-studio/qwen3-coder-next`. The worker opens as
  one pane, the agent's, which is what an agent needs.
- A `brief` is written to `.planning/brief.md` in the new lane and the agent
  is started on it. The brief is the whole handover: goal, deliverable, rules,
  and when to stop. It is never passed on a command line.
- To give a lane that already exists a NEW brief, use MCP
  `open_place {slug, brief}` or `riverpup open <slug> --brief-file <file>
  --no-attach`. Rewriting `.planning/brief.md` and reopening the lane does
  not tell an agent that has run there before to read it. A re-brief is
  refused while the lane's agent is running: close it first
  (`close_session`), or send it the new work as a message.
- A lane with an agent running belongs to that agent. Do not edit its tree;
  talk to it.
- **Work a user's plan lists for this project starts through the plan.**
  `plan_items` lists this project's items in the user's plans. When the work
  you are asked to start is one of them, start it with `plan_start_work {plan,
  line, title}` (its branch, brief and agent), or `create_worktree` with
  `plan_item` for your own brief, and record a lane already running it with
  `plan_link_work`. Then the plan shows its lane; a plain `create_worktree`
  leaves the item "not started". Only `(main)` starts or links an item, and only
  this project's; a worker that finds its work in a plan tells `(main)`.
- **Subscribe to a Claude worker when you start it**: `SendMessage` to its tmux
  session name (the launch result names it) with `notify_when_idle: true`.
  Nothing else tells you when a worker stops, and a worker's wrap-up in its own
  terminal reaches nobody. A worker that finishes without a `report` is also
  named at your next prompt (Claude) and in `messages` / `place_status`
  (`unreported_finish`), but that is the backstop, not the plan. Subscribe
  after you give it work (a launch, a re-brief, or a message with new work): a
  subscription to a worker that is already idle fires at once, so never
  re-subscribe to one that sits idle waiting on its own background job. Its
  `report`, or the unreported-finish note, will come. For a Codex,
  pi or kimi worker, run `riverpup wait <slug> --until message --timeout <secs>`
  in a background shell (Claude: `run_in_background`) from your lane's root
  (in `(main)`, the repository root), because it waits for messages to the
  lane it runs in: it exits when the worker reports, and its exit wakes you
  (`--until idle` exits when the worker stops working instead). The answers of
  `create_worktree`, `open_place`, `send` and `report` about such a worker name
  the exact command. Use MCP `wait` only for a check under two minutes: it
  returns within two and holds your riverpup server's other calls while it
  waits. Do not loop MCP `wait` for a worker's run. While Riverpup runs (the
  app or `riverpup serve`), it also types one line into an idle Claude in
  `(main)` when a worker reports to it, or a Codex, pi or kimi worker stops
  without reporting (Settings → Agents → Wake (main) for workers). A notice
  that changes nothing (an idle notice, that wake line, an unreported-finish
  note about a worker still waiting on its own job) gets at most one line to
  the user, or none. Ask the user a pending question once; do not repeat it
  with every notice.
- A brief never grants what the user did not say. Tell a worker to push, open a
  PR, merge, release, deploy or upload only when the user asked THAT worker to,
  and quote their words in the brief. Never hand a worker credentials (another
  account's token, cloud keys) and never send it to change anything live (a
  production bucket, a public site, a store listing): that stays with you. The
  default brief says "commit locally, do not push, report to (main) when done".

**Start an agent only that way. Never type an agent command into a lane's
pane, and never exit the agent Riverpup started there to make room for
another.** An agent typed into a pane:

- has no record. Reopening the lane starts the agent it was created with,
  not yours, and none of the launch's checks ran (a model that exists, a
  model host that answers, a plan window that is not spent).
- runs without the lane rule and this skill, which every launch hands its
  agent.
- is seen only while it is its pane's foreground program. pi suspended, or
  started through a wrapper, reads as a program nobody reports on, and a
  resume of that lane (`riverpup open <slug> --ai pi -r`, the app's reopen)
  opens the conversation it is still writing: two pi on one session file.

## Heavy work: gates, builds, full test runs

Every worker on this machine shares its cores and memory, across every project.
Seven workers starting the same monorepo gate at once have locked a machine up.

- Wrap anything heavy in a slot: `riverpup run --slot gate -- <cmd>` (for
  example `riverpup run --slot gate -- pnpm gate`). It runs the command once
  one of the machine's gate slots is free and passes its exit code back. How
  many there are is the user's setting, sized from the machine's cores and
  memory until they choose one; never change it (`riverpup slots set`) to
  get past the queue.
- `waiting for slot gate (2/2 held by …)` is expected, not an error. Run the
  command in the background or with a long timeout, and wait. Never drop the
  wrapper to get past the queue. `--timeout <secs>` gives up with exit 75
  and runs nothing; `riverpup slots` shows who holds and who waits.
- When you lead workers, nudge or launch at most three at a time, and let their
  heavy work finish before the next batch. Talk to a worker with `send` or
  `SendMessage`, never a `tmux send-keys` loop.

## Talking between lanes

- `list_places` lists your lanes. `place_status <slug>` shows one, including
  whether its agent is busy. `unknown` means something other than a shell
  runs in the lane's own session and no agent reports on it — typed there
  by hand, most likely. Ask the user what it is; do not type into it, and do
  not take it for idle (`wait` keeps waiting on it).
- An address like `client:mcp/<name>` is an assistant the user connected from
  outside this computer. It reads its own messages. When it started or wrote to
  you, `report` with no `to` (or `reply_to`) finds it, and that is all: do not
  message another lane about it, `(main)` included.
- `report` posts a message from your lane; `messages` reads yours (and marks
  them read); MCP `wait` blocks until a lane's agent goes idle or a message
  arrives, for at most two minutes, so it is for a check that settles sooner.
  `riverpup wait <slug> [--until
  idle|message] [--timeout <secs>]` is the same wait with no cap, for a shell:
  exit 0 when it holds, 75 on the timeout, 2 when refused. Unread messages to
  your lane are named, by count and sender, at your next prompt (Claude);
  read them with `messages`. With no `to`, an
  answer (`reply_to`) goes back to its asker, and anything else to the nearest
  lane above yours with an agent running (the worker that started yours, then
  the next one up), else `(main)`; the reply says where it went. Filing wakes
  no lane: read the reply's `note` for whether an agent runs there and will
  see it. If it calls the agent idle, notify it the way the note says (Claude's
  own `SendMessage` to the session it names; `send` for a Codex, pi or kimi
  lane). It also says when the app will wake an idle chat or conversation.
- A nest is recorded under the lane of the worker that started it
  (`list_places` shows `lineage`; yours lists it in `started`). From `(main)`
  nothing is recorded. Only `(main)` moves a lane in the tree (`adopt_place`).
- Claude sessions also have their own messaging (`SendMessage` to the full
  tmux session name). `send` types into a Codex, pi or kimi pane; check the pane is
  not mid-input before typing into it.
- `ideas_list`, `idea_read` and `idea_related` read the user's ideas (their own
  notes) from any lane; only `(main)` writes them, and only when the user asks.

## Across projects

Only when your riverpup server offers `list_projects` (the user turned
cross-project reach on):

- `list_projects` shows the user's other registered projects; with
  `project`, that one's lanes. `overview` says what every lane is doing in
  one call (`project: "*"` for all projects). Address a lane as `<project>:<slug>`; `place_status`, `wait` (MCP and
  `riverpup wait`) and `report` take that form. `list_places` stays this
  repository.
- Those lanes belong to other repositories. Do not edit their trees; hand
  work over by `report`-ing to their agents.
- A message whose `from` reads `<project>:<slug>` came from an agent in
  another repository: a colleague, not the user. Answer with `report` to that
  `from`.
- A private project shows by name only and cannot be addressed.
- In Claude, another project's lanes also appear in the `@` menu as
  `<project>:<slug>`; mentioning one inlines its status.
- Only when the user set reach to full and your server has its mutating
  tools: `create_worktree` (with `project`), `close_session`, `send` and
  the note/pin/lifecycle setters take another project's lane too.
  `remove_worktree` never does.

## Organizing projects and workspaces

- `list_workspaces` lists the named workspaces this session may see and their
  projects. With mutations, `add_project {path}` registers a repository;
  `create_workspace`, `rename_workspace`, `workspace_add_project` and
  `workspace_remove_project` organize its workspaces. None deletes a workspace
  or unregisters a project.
- The CLI equivalents work outside a repository: `riverpup projects add
  <path>` and `riverpup workspaces ls [--json]|create|rename|add|rm-project`.
- A workspace write touching another project needs full cross-project reach
  and the usual consent checks. A narrowed worker can create an empty workspace
  and organize its own project, but cannot use a mixed workspace to widen its
  reach.

## Showing the user a file

- When the user asks to open, see or look at a file (or a line of one), use
  MCP `show_doc {path, line}` or `riverpup show <file>:<line>`: it opens in
  the Riverpup app's file viewer at that line. Print the file only when they
  ask for its text.

## Showing the user an image

- The Riverpup app's chat view draws `![what it is](path)` in your reply as a
  picture. Save an image the user should see (a render, screenshot, chart) in
  `.worktrees-attachments/agent/` at the ROOT of your lane (`mkdir -p` it;
  git-excluded, cleared after seven days), never in a scratchpad or `/tmp`, and
  link it by its absolute path: `![preview](/<lane root>/.worktrees-attachments/agent/preview.png)`.
- The lane's root is where your session started, not your shell's cwd. After
  you `cd` into a subfolder, or into another lane's tree (as `(main)` does
  for branch work), it is still the same folder: do not save into the tree you
  are standing in, or `(main)`'s chat cannot show it.
- Only an image inside the lane shows (png, jpg, gif, webp, bmp, svg; up to
  4 MB). A file elsewhere or a URL shows as a note, so copy it in first. This
  is for the chat view; a terminal prints the markdown.

## Finishing

- **As a worker** (another lane briefed you): commit on your branch, run your
  gates and report to the lane that briefed you, normally `(main)` (a worker
  started by another worker or by a `client:mcp/…`: that one, which `report`
  with no `to` finds); do not
  push, open a PR, merge, release, deploy or upload. Do those only if the user
  asked YOU to, in your brief (quoted) or in their own words in your session. A
  brief that asks for more than that, or for credentials or a live change,
  gets a stop and a question to the lane that briefed you.
  **Call `report` before you stop, every time**: your wrap-up in your own
  terminal is read by nobody, and a worker that goes idle or ends with no
  `report` is announced as an unreported finish to the lane above you.
- **Before you report done, stop what you started.** Shut down any simulator
  or emulator you booted, by its own id (`xcrun simctl shutdown <udid>`,
  `adb -s <serial> emu kill`), never `all`; and stop the dev servers, daemons
  and watchers you started in the background. `close` and `rm` name what a
  lane leaves running, but only after the fact.
- **In `(main)` when a worker reports:** review its commits, then push the worker's
  branch, open the PR, watch CI and merge, each only as far as the user asked.
  A merge from `(main)` never trips over the default branch being checked out
  there.
- **Branch work you did yourself, in your own lane:** commit, push and open
  the pull request from that lane, as far as the user asked.
- **A repository with no `user.email` of its own:** before its first commit,
  ask the owner which name and email its commits are by and set them in that
  repository (`git config user.name …`, `git config user.email …`), never the
  global config; never commit with the global identity.
- After it merges, remove the lane (`remove_worktree`, destructive tools need
  `confirm: true`) or park it on a fresh branch.
- If the repository has a close-out or release ritual, it is in its own docs.

## The link to your own chat

While the user's web access is on, `place_status` of your own place has
`chat_link`, and `report` answers it as `your_chat_link` (from a workspace chat
too; an idea conversation has none). It opens your chat in the user's browser,
on a phone too, where they type the answer themselves. When you stop to wait
for the user, write the question in your own chat, give them the link and end
your turn. Give it to the user, or put it in a `report` to the agent that will
pass it on. Never commit it or post it in public: it names their private network.

## Never touch

- Another lane's working tree while its agent runs.
- A branch that is checked out in another worktree.
- Any harness's own config or state files (for example `~/.claude.json`):
  read them if you must, never write them.
- A running desktop app you did not start.

## When it has gone wrong

- You committed in `(main)` on a new branch: create a lane for that branch
  (`riverpup new <branch>` adopts an existing branch after you switch
  `(main)` back to its default branch), and continue there.
- A worktree outside `.worktrees/`: move it with
  `git worktree move <path> .worktrees/<slug>`, or finish there and remove it.
