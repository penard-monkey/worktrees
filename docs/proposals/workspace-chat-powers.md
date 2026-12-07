---
title: A workspace chat can do what a lane can do
---

# A workspace chat can do what a lane can do

**Design note, 2026-11-27. Being built on `feat/workspace-chat-powers`.**
The owner's decision of 2026-11-27 reverses the limits of
`workspace-chats.md` §1.4 and §5.4 ("it drives no lane", "the plan is the
person's document"):

> "There's no reason for that chat not to be able to spin up different plans
> or even other ideas. … I think a chat should have the ability to do anything
> a lane can do. The Chat can drive lanes but the only real difference is that
> it handles memories and doesn't have code cloned. But it should be able to
> communicate back and forth with lanes."

So a workspace chat is a first-class agent. It differs from a lane in two
ways only: it keeps the workspace's memory, and it has no checkout.

## 1. What a chat may do

Every tool below is in the chat's MCP server (workspace mode,
`crates/worktrees-cli/src/mcp/wsmode.rs`). The server pins the chat from its
launch (`WORKTREES_WORKSPACE_CHAT`) and asks again on every call, as today.

### 1.1 Plans and ideas

| Tool | What | Engine path |
|---|---|---|
| `plan_read` | The workspace's plan: items with their lines, projects, mtime | `ideas::plan_read_at` |
| `plan_make` | Make the workspace's plan when it has none, from its linked ideas (none is allowed), and set it as the workspace's plan | `ideas::make_plan_at`, `workspaces::set_plan_at` |
| `plan_add_work` | Add a `## Work` item. `made: <chat> · <id> · <when>` marks it; `proposed: true` writes today's `proposed:` line instead | `ideas::plan_propose_at` (history first, re-read before write, `ERR_PLAN_MOVED`) |
| `plan_write` | Replace the plan's text (edit items, sections, anything) with the mtime it read | `ideas::write_kept_at` (history first, `expected_mtime`) |
| `plan_start_work` | Start an item: its place made with the item's brief, the `started:` line written | worktrees-api `plans::start_in`, the app's Start |
| `idea_create` | A new idea, marked `made_by` the chat, recorded in the chat's record | `ideas::create_at` |
| `idea_write`, `idea_append` | Edit an idea this chat made, or one linked to the workspace | the lane tools' bodies |
| `workspace_link_idea` | Link an idea to the workspace | worktrees-api `plans::link_idea_in` |

"Made by" is recorded where the app reads it: a work item's `made:` line
(parsed beside `proposed:`), and an idea's `made_by:` frontmatter. Which ideas
a chat may edit is decided from the engine's own record (`chats.json`, the
chat's `made` list) and `workspaces.json`, never from a file the chat can
write.

### 1.2 Lanes

In each of its workspace's projects, what `(main)`'s agent can do there:

`list_places {project}`, `place_status {place}`, `create_worktree {project,
branch, base?, brief?, provider?, model?, spare?, force?}`, `open_place`,
`close_session`, `send`, `set_note`, `set_lifecycle`, `set_pin`. A place is
`<project>:<slug>`. **Never `remove_worktree`** (the cross-project rule).

- `project` must be one of the workspace's projects, answered for this chat
  (`workspacechats::answered`). A private project, or one outside the
  workspace, is refused in words.
- Each act runs the CLI's own op (`ops::cmd_new`, `open_place`,
  `cmd_close`) in the target project, so the live-agent limit, the quota and
  plan-window gate and host policy apply unchanged. A hub copy is refused.
- A brief written by a chat starts with a provenance line naming the chat and
  its workspace, as a cross-project brief does.
- **`launched_by`.** A chat is started only by console rows
  (`workspace_chat_start` is `HostConsole`), so no device ever launches one,
  and its server's `launched_by` is the console's (none). A lane a chat starts
  is launched for the console too. If a device is ever allowed to start a
  chat, the chat's record must carry the device's stamp and this server must
  pass it on, as `create_worktree` does for a lane's.

### 1.3 Lineage: what a lane started by a chat records

`started_by: {place: <chat id>, at, chat: "workspace:<ws>/<chat>"}`. A link
with `chat` is shown (the app names the chat) and never nests or routes
through the place tree: the chat is no place.

**Where its reports go by default**: a lane's `report` with no `to` goes to
the chat that started it while that chat's Claude is live and the lane's
project is still in the chat's workspace; otherwise the lane-children rules
as today (the nearest live lane above it, else `(main)`). The note says why.

## 2. Messages both ways

### 2.1 The address

`workspace:<workspace id>/<chat id>`, both ULIDs. A place's slug never holds
a `/`, so it cannot be read as `<project>:<slug>` even in a project named
`workspace`. The chat's own tools give it (`workspace`, `place_status`), and
a dragged chat row carries it (§3).

### 2.2 Where the log lives

The chat's inbox is the engine's half of the workspace:
`<workspaces>/.engine/<workspace id>/worktrees-messages/`, in
`messages`'s format, keyed by the chat id. A lane's own log stays its
repository's.

| From → to | Filed in | `from` |
|---|---|---|
| chat → `<project>:<slug>` | that project's log | the chat's address |
| place → `workspace:…/…` | the chat's log | `<project>:<slug>` |
| chat → another chat of its workspace | that chat's log | the chat's address |

A place may post to a chat only when its project (by registry name) is one
of that chat's workspace's projects and is not private. `from` is always
derived by the posting server, never an argument. A reply with no `to`
returns to the sender, as today, because `sender_of` reads the address back.

### 2.3 Claude ↔ Claude

A chat's Claude is started with `--name worktrees~ws~<chat id>`, its tmux
session. `place_status` on a chat's address returns that name as `session`,
so a Claude lane can `SendMessage` it; a chat sends to a Claude lane the same
way, by the session `place_status` names.

### 2.4 Status and reading

- `place_status` takes a chat's address in every server (lanes, `(main)`,
  chats): its title, workspace, state (`busy`, `waiting`, `idle`, `none`) and
  `session`.
- `read_chat {chat, n?}`: the chat's last turns, each its prompt and its reply
  text only, through `turns::claude_opened` (the transcript's user and
  assistant messages, engine openers marked). Never raw transcript text, no
  tool input or output.
- Both are answered only to a place whose project is one of the chat's
  workspace's projects and not private, or to another chat of that
  workspace.

## 3. Dragging a chat into another chat

A workspace chat's row in the nav drags like a place. The composer receives
a reference the receiving agent can act on:

```
[workspace chat “<title>” · workspace:<ws id>/<chat id>]
```

with one line saying to use `place_status` for its state and `read_chat` for
what it said. Dropped into `(main)`'s chat, `(main)`'s agent resolves it
through its own server (its project must be in that workspace).

## 4. What the chat is told

`start.md` lists the tools by group (plans and ideas, lanes, messages) and
drops "the plan and the linked ideas are the person's own documents; never
change one". Its own file tools still write only in `memory/` and its chat
folder: code is changed in a place, by a lane.

## 5. What stays

- The chat's file tools never write in a project's tree; it has no checkout.
- Private projects are neither read nor driven.
- Nothing here reaches a paired device: workspace chats are console rows, and
  no MCP tool gains a pairing, device, scope, remote-access, audit or trust
  argument (`provenance.rs` reads `wsmode.rs` too).
- `remove_worktree` stays refused outside a server's own project.

## 6. Decided by the owner, 2026-11-27

1. **Who may read a chat's turns** (`read_chat`): any place of a project in
   the chat's workspace that is not private, and the workspace's other chats.
2. **Default reports to the chat**: a lane a chat started reports to it with
   no `to` while the chat runs; otherwise up the place tree as before.
3. **Plan rewrites**: allowed. **Every change a chat makes to a plan or an
   idea lands in its history as its own version**, so nothing a chat replaces
   is lost and each change can be undone on its own. Held by a test per write
   tool: a rewrite, an added item, an edited item, an idea write and an idea
   append each leave the text before it as the newest history copy
   (`a_chats_plan_writes_each_keep_the_version_they_replace`,
   `a_chat_edits_the_ideas_it_made_or_the_workspace_links_and_keeps_each_version`).
4. **A chat may start an item it made without Review…**: yes
   (`plan_start_work`). The app shows such an item as "made by <chat>".
5. **The words**: "made by <chat>", the designer's choice.

## 7. What is not built

- A dragged chat goes into a PLACE's chat (the draft). Into a workspace
  chat's own composer, or a terminal, it is refused with a hint.
- The app does not yet draw a lane's chat starter in its header (it draws no
  starter today); the snapshot carries `lineage.starter.chat`.
- An idea's "made by" is its `made_by:` frontmatter line, which the editor
  shows dimmed with the rest of the frontmatter; no list draws it yet.

## 8. Remember and forget (the owner, 2026-11-27)

> "We should be able to tell it to remember things / forget things in memory."

**What it was.** A chat wrote memory files with its own file tools, and the
engine committed a dirty tree only after a quiet minute
(`memory::commit_quiet_at`, from the poll), or at a fold, a chat start or a
revert (`commit_if_dirty_at`). A "remember" therefore reached History late,
lumped with whatever else was dirty, and under a subject naming files.

**What it is now.**

- `start.md` tells the chat, under its memory rule, to write a "remember"
  into the folder at once (an index line, the detail under `topics/`), and to
  remove or correct a "forget" in the index and every file that holds it.
- Then it calls `remember` or `forget` with a few words and the files it
  changed. They commit **those files only**, at once, as
  `Remembered: <what>` or `Forgot: <what>` (`memory::commit_paths_at`, which
  stages the named paths and leaves every other change in the folder for the
  quiet minute, under the workspace's one lock). So each is one change in
  History, and Undo reverts it alone.
- A forget takes the text out of what chats read. History still holds it, and
  the tool's answer tells the chat to say so in one line.

Held by `memory::tests::a_change_to_named_files_is_its_own_commit_and_leaves_the_rest`
and `mcp::tests::remember_and_forget_are_each_their_own_change`.

## 9. A chat's own act does not make it stale (2026-11-27, from the VM walk)

**What was seen.** After a chat linked an idea, its header said "its rules
changed". The owner saw the same on v0.54.0 on a brand-new chat, right after
**New idea**, which links the idea it makes.

**Why.** A chat's `access` records the documents it reads, and the digest of
its permission rules, which hold one `Read(...)` rule per linked document.
Linking an idea adds a document and moves the digest. So `access_changes`
said `linked` at once, and the badge stayed until the chat was closed and a
new one started. Nothing in a running chat clears it.

**The rule now.** A document linked since launch (an idea linked, a plan set)
is not a change: it only adds to what the chat may read, and the chat reads
every idea through its own tools (`idea_read`) anyway. Narrowing changes still
are (a document unlinked, gone or moved), and so is every project change. The
rules are compared by a second digest without the documents' own rules
(`Access::base_digest`). A record from an earlier build has no base digest: a
link alone is still no change there, and any other difference still is. New
chats see a linked idea in their `context.md`; a running one sees it in
`workspace`.

## 10. A report waking an idle chat

**What was seen.** A lane's report reached the chat's inbox, and the chat
heard it only because it was told to `wait`. An idle chat does not look.

**Built (fits existing rows):** the `workspaces:sessions` push carries each
live chat's unread count (`unread`, by session; one `read_dir` of the inbox
per live chat per tick, opening only that chat's files), so a report alone
moves the push. The chat's row in the nav shows the count, with words saying
the messages wait until the chat checks them.

**Proposed (needs the owner's yes: it is a rule change).** Today every line
typed into Claude comes from a person's act through one of the named doors
(`agent_send`, `idea_send`, `workspace_send`, `agent_command`), and AGENTS.md
says not to grow another. Waking a chat means the ENGINE types with no person
behind the act. The least invasive form:

- serve's poll, for a live chat with unread messages newer than the last
  nudge, that is idle (not busy, no prompt up, not folding) and whose composer
  is empty, pastes ONE fixed line through `agents::send_at`, the same body as
  the doors above, with the same lock, empty-composer and no-prompt checks:
  `[worktrees: 2 new messages for this chat, from worktrees:kid. Read them
  with the messages tool.]`. It types no message text (that stays in the
  inbox), and only engine-derived addresses and a count.
- At most one nudge per new batch. Never while the person has a draft, a
  prompt is up or a fold runs: then the row's count is all there is.
- An audit record per nudge (console origin, the count), like a send.
- Off by default behind its own beta checkbox, or on in Workspace chats' beta:
  the owner's choice.

**Decided (the owner's yes, 2026-11-27) and built after v0.55.0**
(`worktrees_api::workspacewake`, `agents::wake_at`, serve's `Audit::wake`):

- The line is `[worktrees: 2 new messages for this chat, from
  worktrees:kid. Read them with the messages tool. The engine typed this
  line; it needs no reply.]`. A count and up to three senders' addresses
  ("and N more" past that; an address with any other character than
  letters, digits and `._:/()@~+-` is "a place"). No message text, ever.
  start.md tells the chat that a line starting `[worktrees:` is the app's
  and needs no reply, and that it never reports only because of one.
- `agents::wake_at` is `send_at`'s body with one more check on the same
  fresh capture under the chat's lock: `prompt::turn_shown` must read Idle.
  So a turn that began between the poll's look and the paste gets nothing
  (refused, no paste). A turn that begins after that capture, during the
  paste, is Claude's to queue, as with any send: the line is harmless there.
- The poll's own view decides first: a chat busy, at a prompt (the
  folder-trust question included), or folding is not even captured. A chat
  whose Claude has not started is refused by `send_at`'s own words.
- Under the Workspace chats beta: `beta_workspace_chats` in the app's
  `ui-state.json`, read only. No checkbox of its own.
- Once per batch: the poll remembers which unread messages a typed line
  counted, and a message already counted never wakes the chat again. A
  message the chat has read is forgotten. The memory is the poll's, so a
  restart may wake a chat once more for a batch.
- At most one try per chat per minute (`WAKE_GAP_MS`), typed or refused. Two
  batches a second apart are one line; the second waits for the gap and
  goes only if the chat has not read it by then. A draft or a running turn
  is looked at once a minute at most, not every tick.
- Only a place's message wakes a chat. Another chat's message waits in the
  count and is named in the next line a place's message causes. The engine
  wakes nothing but chats, and a chat can only be woken by a place, so no
  chain of wakes can start between chats.
- Each line typed is an audit record (`kind: wake`): the workspace and chat
  ids, `woke` or `stopped`, the count, and the line's length and SHA-256.
  Never the line, since it names senders. Nothing is sent to a paired device.
- Not built: the chat view shows the line as a turn of the person's, as it
  does any typed line. Marking it as the engine's (as a start or a fold's
  opener is) is a follow-up.

## 11. From an idea to running projects, without leaving the conversation (2026-12-06)

**Being built on `feat/chat-project-powers`.** The owner's decision of
2026-12-06:

> "We should be able to flow flawlessly from idea to projects or whatever. We
> need to unlock some more capabilities and ensure that the chat and ideas
> conversations have more autonomy. … When the chat made the project in GitHub
> and cloned it, I had to manually add it to worktrees as a project and link it
> to the workspace. We need to make that a capability of the chat. The flow
> should have all been doable through those steps."

**What was seen** (the Jellyfin run, 2026-12-06). The idea conversation's
worktrees server offered no tools: its cwd, the ideas folder, is no git
repository and no workspace's folder. The workspace chat made the GitHub
repository and cloned it, then could only file two project requests, which the
app showed in the workspace's Overview alone, with no badge: the owner never
saw them and added the project by hand. Then the chat could not act on the
project it had added, because `workspacechats::answered` tied every act to what
the chat's launch could READ ("added to the workspace after this chat was
launched: resume the chat to read it").

### 11.1 A chat asks; the person approves in one click, and sees the ask

**Revised the same day** (the owner, through `(main)`): "ask + notify", not a
direct add. A clone pulls a repository's code onto the machine, so a person
says yes to each one. What failed on 2026-12-06 was not the asking: it was
that nobody saw the ask, and that a yes took three dialogs.

- **The ask stays `request_project`** (`clone` a URL, `create` a new
  repository by name, `add` an existing folder), in a workspace chat's server
  and in an idea conversation's (§11.3, which names the workspace). Its checks
  are unchanged (`projreq::check`): no user or password in a URL, no
  `file://`, never a folder inside a private project or the workspaces' own
  folder, one voice that does not say whether a folder exists. New refusals:
  a folder inside a registered project's tree (its places and `.worktrees/`
  included) and the ideas folder.
- **It cannot be missed.**
  - serve's poll reads `project-requests.json` (one `stat` a tick, a read
    when it moved) and pushes `workspaces:requests`: every pending request,
    with the workspace's and the asking chat's names. A request the window
    has not seen before raises a notification: the system's while the window
    is hidden, an in-app one otherwise. Its click opens the request.
  - The request shows as a card inside the conversation that asked (the
    workspace chat's view, the idea conversation's), and in the workspace's
    Overview as before. (A count on the workspace's row was proposed here
    and not built: the card in the asking conversation, the Overview and the
    notification carry the request. Struck in review, 2026-12-06.)
  - An older pending request is still a request: it is shown, and the first
    snapshot a window sees is a baseline, so it does not raise a notification
    on every launch (`notify.ts`'s rule).
- **One click does the whole act.** Approve runs `project_request_approve`
  (console only): the clone (into the app's default location, the rule of
  `defaultLocation` in `App.tsx`, which the client sends), the `git init` with
  its first commit, or the registration of the folder; then the registration
  and the link to the workspace; then the answer `done`. All by the bodies the
  dialogs use (`clone_project`, `init_repo`, `add_project`), so nothing
  declared by the repository runs (ADR 0001). "Edit…" opens the old dialog,
  filled in, for another name or folder. Decline stays.
- **Records**: the workspace's project entry gets `added_by: {kind: "chat" |
  "idea", id, title, at}` (a typed field of `ProjectRef`; an older build keeps
  it in `extra`), shown as "added by Chat 1"; serve.log gets one line per
  answer, the URL redacted.
- **The asker learns without polling by hand**: `workspace` (and the idea
  conversation's `idea`) list each request with its state and the project's
  name once made, and `wait {until: "request", request}` returns when it is
  answered. No line is typed into the chat for an answer: the wake path
  (§10) is the only one. **It now names two senders**: a place, and an idea
  conversation handing its idea on (`idea:<idea>/<conv>`). The owner said
  yes on 2026-12-06 ("an idea conversation's message wakes an idle
  workspace chat, under the wake's existing limits"): the one fixed line,
  `WAKE_GAP_MS`, the Workspace chats beta, once per batch, the audit record.
  No chain: an idea conversation has no inbox. Another chat's message still
  wakes nothing (`workspacewake::wakes_for`).
- **Checked twice** (review S1, M2): approve asks the ask's rules again on
  the stored record (`projectrequests::vet`), because the record is a plain
  file a shell can write; and an `add` must name a repository's own folder
  (git's `main_root` for it IS the folder), or approve would link a bigger
  repository, or the checkout behind a linked worktree, that the card never
  named. One approve runs at a time per request and a decline waits for it;
  a new repository whose setup failed is removed (only the folder it made).
  Clone progress and cancel are not built yet (ROADMAP).
- **Never**: a chat removing or unregistering a project; making the GitHub
  repository stays the agent's own `gh`.

### 11.2 Acts at once; reads by the launch's rules

`answered` mixed two questions. Split:

- **Acts** (`list_places`, `place_status`, `create_worktree`, `open_place`,
  `close_session`, `send`, `set_*`, `report`, `wait`, the plan tools' project
  checks) need only the project NOW: in the workspace, registered, not
  private, not inside a private project of the workspace, its folder there.
  No launch record is consulted, so a project added a minute ago, by the chat
  or the person, is driven at once.
- **Reads** (the chat's own file tools) are the launch's permission rules and
  the live ones below. `workspace` says both per project: `acts: true|false`
  with why, and `reads: true|false` with why. A project in the workspace's
  live rules file reads `true`; one not there yet says, e.g., "added to the
  workspace after this chat was launched: acts work now; its read rule
  reaches this chat once the engine has written the workspace's live rules
  (within seconds of the change), and until then Claude asks the person
  before reading its files (or reads them in auto mode)" (review S6).

**Measured** (Claude 2.1.337, scratch session, `--settings` as a chat's):

- In auto mode (the owner's default), a Read of a folder no rule names was
  read WITHOUT asking. In manual mode it brought a permission prompt ("Yes,
  allow reading from <folder> during this session").
- The inline `--settings` are fixed for the session. But a
  `.claude/settings.local.json` in Claude's cwd is reloaded LIVE: written
  mid-session with a `Read(<folder>/**)` allow, the next read went through in
  manual mode with no prompt; removed, the next read prompted again.

So reads are granted live: **the engine owns `<workspace folder>/.claude/
settings.json`** (decided, §11.5). It holds the same project and document
rules as the launch's `--settings`, rewritten (only when its text changes) at
every chat start and resume, after an approved request, and by serve's poll
when the workspace's projects or documents change. A second measurement
showed the project `settings.json` reloads live just as `settings.local.json`
does; the engine takes `settings.json` because Claude itself writes the
person's "don't ask again" answers into `settings.local.json`, which stays
Claude's. Denies still win over any allow, whatever file holds it.

**Fixed with it**: a chat's Edit deny did not cover `<workspace folder>/
.claude/`, so a chat could write its own rules (and hooks) there for every
later launch of every chat of the workspace. Chats are now denied editing
`.claude/` there. An idea conversation's launch carries a `--settings`
denying Edit on the ideas folder's `.claude/`, its records
(`.desk/*/sessions.json`, `.history/`) and the whole workspaces folder. Both
fail closed: a folder no rule can name starts no chat or conversation, in
words (review S3).

These are `Edit` rules: they hold Claude's FILE tools (Edit, Write,
NotebookEdit), not a shell. Measured on 2.1.337 (`claude -p`, `acceptEdits`,
a deny of `Edit(/<ws>/.claude/**)`): a Write to `.claude/settings.json` and
to a new file there is refused ("File is in a directory that is denied by
your permission settings"); so is `.Claude/…` on case-insensitive APFS; and
so is a write through a symlink to `.claude/` made in the cwd ("Permission
to edit … has been denied"), while a write through a symlink to a folder no
rule denies goes through. So the deny follows links and case. A Bash command
is the agent's shell and is not governed by an Edit rule.

The live file has three edges handled (review S8): the engine's record of
its own rules is written BEFORE the settings file (naming old and new
rules), so a failure between the two still leaves every engine rule known;
with no record, a rule naming a registered project that is not in the
workspace is taken as the engine's stale one and dropped; and a
`settings.json` that is a symlink is refused, never written through. A
person's rule identical to one of the engine's is not told apart from it.

### 11.3 An idea conversation's own mode

A `worktrees mcp` started in the ideas folder with
`WORKTREES_IDEA_CONVERSATION=<conv>` (set by `ideasessions::launch`, beside
`WORKTREES_IDEAS_DIR`) pins that conversation: the record
`.desk/<idea>/sessions.json` must hold it (`ideasessions::find_at`), and its
idea is the one whose folder holds it (`idea_of_conv`). No tool takes an idea
id for scope, a conversation id or a path. Without the variable, or with one
the record does not hold, it serves zero tools and says why. Its module is
`crates/worktrees-cli/src/mcp/ideamode.rs`, beside `wsmode.rs`; the plain repo
server is not widened.

Scope, decided from the engine's own records on every call:

- **Its idea** (by live id), **the ideas it made** (`made` in its
  conversation's record, written by `idea_create`), and **the plans of its
  idea** (`plan_of:` names it) are what it may edit.
- **Its workspaces** are those whose `ideas` link its idea
  (`workspaces.json`).

| Group | Tools |
|---|---|
| Reading | `idea` (its idea, plans, workspaces with their projects, places and chats), `ideas_list`, `idea_read`, `idea_related`, `plan_read`, `list_places`, `place_status` |
| Ideas and plans | `idea_write`, `idea_append`, `idea_create`, `plan_make` (a plan of its idea), `plan_write` |
| Workspaces | `workspace_create` (made, its idea linked, its idea's one plan set when the plan has no workspace) |
| Projects | `request_project` with `workspace` (one of its workspaces; optional when there is one), answered as §11.1 |
| Hand-off | `create_worktree` (a lane in a project of its workspaces, brief with a provenance line naming the conversation), `report` (to a place, or to a chat of its workspaces), `send` |

- **Messages are one way.** An idea conversation has no inbox: it posts as
  `idea:<idea>/<conv>`, and the answer says a reply cannot reach it. A Claude
  chat or lane is reached live with Claude's own SendMessage, by the session
  `idea`/`place_status` names.
- **Starting a workspace chat is not offered** (decided, §11.5). A chat's
  start is serve's (its life lock, the memory's commit, the fold registry are
  the engine's, one per host), and this server is not serve. The hand-off is
  a message to a chat that exists, or a lane: when the workspace has no chat,
  the conversation briefs lanes itself, and its start text says so.
- No `remove_worktree`, no `close_session`, no plan Start (that writes a
  workspace's plan line; the conversation briefs a lane directly).
- `launched_by` is none (console), as a chat's: an idea conversation is
  started only by console rows.

### 11.4 What the agents are told

- The chat's `start.md` §4 "Projects": `request_project` asks, the person gets
  a notification and approves in one click, `workspace` (or `wait until:
  request`) shows the answer, and every project of the workspace can be acted
  on and read the moment it is in it, with no resume.
- The idea conversation's `start.md`: it may edit its idea, the ideas it made
  and its idea's plan, make a workspace, ask for projects and brief lanes,
  message a workspace's chat, and never edit any other file in the ideas
  folder; with no chat in the workspace, it briefs the lanes itself.
- The server instructions of both modes list the same groups. The
  transcripts' wording ("a chat can't add a project itself; you approve it in
  the app"; "this conversation's instructions say I should only edit the idea
  file") came from start.md §4 and `ideasessions::start_text` §3-4, which are
  rewritten.

### 11.5 Decided by the owner, 2026-12-06 (through `(main)`)

1. **Live reads: yes.** The engine owns `<workspace folder>/.claude/
   settings.json`, and chats are denied editing `.claude/` there; idea
   conversations the same in their folder.
2. **No new workspace chat from an MCP server.** The hand-off is an existing
   chat or a lane.
3. **Ask + notify** instead of a direct add (§11.1).
