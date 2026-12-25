---
title: "Proposal — remote MCP"
---

# Proposal — remote MCP: drive Worktrees from Claude Duet and the Claude apps

**Status:** proposed 2026-12-22. The parts of §8 marked *built* need no
decision and are on this branch. Everything that listens on a network, signs
a client in or acts as the person waited for the owner's answers, now in §1.1.
It is off by default, and nothing is public until the owner turns it on.

**The goal** (the owner, 2026-12-21 and 22): Claude Duet and the Claude mobile
apps can do the work of the app (make lanes, start and message agents, plans,
ideas, workspaces), what they do shows in the open UI, and the tools do not
waste the client's context.

**Base.** `docs/web-edition` at `a608a240`. Claims about the code were read
there. Claims about Claude's connectors and about Tailscale come from their
documentation, read 2026-12-22. Numbers marked *measured* were measured on
that day, on macOS. What nobody has measured is listed in §9.

---

## 1. What the owner decides

| # | Question | Recommendation |
|---|---|---|
| D1 | May the Claude apps reach this Mac from the public internet? Claude connects from Anthropic's servers, so a tailnet-only address cannot work. | Yes, for the MCP and sign-in addresses only, off by default (§4). |
| D2 | Both the web UI and Claude want port 443 of the same name. Who moves? | The web UI, to 8443, still tailnet-only. Its address gains `:8443`; passkeys keep working by the WebAuthn rules (§4.2). |
| D3 | May a remote client type to an agent as if it were you, and stop it? Today no MCP tool may type into a Claude. | Yes, as its own permission, "Talk to agents" (§5.3). Without it Duet can start a lane and never correct it. |
| D4 | May it answer an agent's permission prompts ("run this command?")? | Not at first. It is the check that stops a tricked client. Show the prompts, answer them in the app (§5.3). |
| D5 | May it remove worktrees, ideas and workspaces? And may `(main)`'s own agent remove an idea or a workspace, which no tool does today? | A separate permission, off by default. For `(main)`'s agent: yes, with a confirmation, and never while a chat about it runs. |
| D6 | Which projects? | You pick them when you approve a client. Private projects are never offered. |
| D7 | How long does a client stay connected? | Until 30 days without use, or until you revoke it. |
| D8 | May a client read and change your ideas, plans and workspaces, and hand a new lane a brief? Today serve keeps all of that to the app itself; a paired phone cannot do it either. | Yes, for approved clients only, as an exact list of commands (§5.3). Without it Duet can see and label lanes, and little else. |

### 1.1 The owner's answers (2026-12-23, through `(main)`)

- **D3 yes**, **D4 yes** (against the recommendation), **D5 yes** with
  `confirm: true` on every call, **D6 every registered project** and every
  workspace, chat and idea, **D7** as recommended, **D8 yes**.
- **D1 yes:** a public endpoint for MCP and sign-in, behind OAuth and a grant
  approved with a passkey, off by default. **D2 follows:** the web UI's default
  port is 8443, for the tailnet only. Turning the public address on for real is
  the owner's own act.
- **2026-12-24:** an app connected through claude.ai says a six-digit code
  before it is let in (§5.2). `confirm: true` is replaced by your own press on
  each removal, but for a lane whose work is proved merged (§5.4).
- **D9** as recommended: a call names its scope (§3.4).
- **A client may start a merge or a release,** as the owner would in `(main)`,
  by the project's own steps and checks. A deploy or a change to a protected
  file still goes to the owner first.
- **Work for a project goes through its `(main)`,** which starts and directs the
  lanes. A client starts or directs a lane itself only when the owner asks.
- Talk, answer and remove are offered only to a client that signed in (§5) and
  whose grant was approved with a passkey, never to one with a fixed token.
- Lanes' own stdio servers keep today's rules.
- **What a client reads is one workspace or one project** unless the call asks
  for more, though its grant is every project (§3.4).

### 1.2 Still to decide

| # | Question | Recommendation |
|---|---|---|
| D10 | What does a client do when a project's `(main)` has no agent running? | Open it (`open_place`), never with `force`. |

---

## 2. The gap list

### 2.1 Every command, accounted for

The app has 346 commands (`serve/dispatch.rs`). Each is now one of three
things in `serve/mcp_coverage.rs`, and a test fails when a new command is in
none, so a gap is a decision someone wrote down.

| | Commands | |
|---|---|---|
| A tool does it | 61 | some tools cover several commands |
| Planned | 41 | §3.2 |
| Left out on purpose | 244 | §2.2 |

"A tool does it" means one of the servers has it: a project's (43 tools), a
workspace chat's (30), an idea conversation's (19), or the remote one, which is
off by default (42, §3.2).
No single client can use them all, which is itself a gap: the remote server
needs one list (§3.1).

### 2.2 Left out, and why

- **Host administration:** host policy, trust, limits, installs and updates,
  profiles and skills, pairing, devices, remote and web access, sharing,
  sync. No scope grants these (§5.5).
- **Terminals and raw shells,** slash commands, and `!` lines.
- **Writing a file.** A place's agent does that; brief one.
- **Approving an agent's own request.** The asker would approve itself.
- **The app's own state:** window layout, read marks, order, colours. Another
  client must not mark things as seen.
- **Bulk rewrites of the owner's documents** (merge, split, combine ideas).

### 2.3 What a client pays

Results, as Duet saw them in the experiment's first half hour and as the same
machine answers with this branch (*measured*):

| Ask | Before | Now |
|---|---|---|
| Every lane's state | 24 `place_status` calls, 107,508 B | 1 `overview` call, 3,772 B, 1.2 s (22 lanes, all projects) |
| `list_projects` | 34,643 B | 2,453 B; one project's places 1,693 B on request |
| `read_chat` | up to 32,333 B | 8,778 B by default, measured on one busy chat; each text cut at 2,000 characters, with `skip` and `max_chars` |
| `list_places` | 11,006 B | 8,315 B (no indentation) |

The two columns were read at different times, so small differences are the
machine's.

Definitions, which sit in the context for the whole conversation: project
33,863 B, workspace chat 22,316 B, idea conversation 13,223 B. A test holds a
limit on each. `create_worktree` (3,266), `report` (2,499), `wait` (1,926) and
`open_place` (1,794) are the ones to shorten first.

### 2.4 Does a change over MCP reach the open UI?

It mostly did not. An MCP server is its own process and writes the files
itself, so serve never heard. From the write to the event at a connected
client, four tries each, in seconds (*measured*):

| Change | Before | Now |
|---|---|---|
| A note | 1.7, 23.1, 23.7, 29.1 | 1.9, 0.5, 2.4, 1.7 |
| A project added | 29.3, 23.0, 28.0, 26.1 | 1.4, 3.0, 0.6, 2.6 |
| A workspace made | never (over 40, all four) | 1.6, 2.7, 2.0, 2.8 |
| A worktree made | 1.1, 0.5, 1.9, 1.2 | 1.9, 0.6, 1.1, 0.5 |
| An idea made | 0.1, 1.7, 1.7, 2.4 | 0.0, 2.7, 0.0, 1.9 |

The fix is in serve's 3-second poll (`declwatch`): one `stat` a file, a read
only when it moved, an event only when something the UI *shows* changed. The
window now also reloads its workspaces on that event; before, it waited for
focus. This was measured at the socket; the window's own reload is covered by
a check of the real effect, not yet by a run of the app.

A remote client's calls run inside serve (§3.1), so theirs need no poll.

---

## 3. The tools

### 3.1 One set of definitions, two ways in

Named tools, not a generic `search` and `execute`: a person approving "Remove
worktree" can see what they approve, and the client can treat reads and
deletions differently.

- **stdio stays** for lanes, pinned to its place.
- **The remote server lives in serve.** It takes its definitions from the
  same functions. Each call is checked by the same resolver a paired phone's
  is (`resolve::authorize`), runs the same body, emits the same events and
  lands in the same audit log.
- **It has no home project.** Places are always `<project>:<slug>`, over the
  projects its grant names. Reads take `project`, or `*` for all of them.
- **The list follows the grant.** A read-only client is not sent the write
  tools: today's read tools are about 10 KB, a third of the list.

### 3.2 The remote list

What a client is offered, 42 tools with every permission. The first draft had
55: labels, workspace edits and idea texts that a client needs one of, not four.

| Permission | Tools |
|---|---|
| **See** | `overview`, `list_projects`, `place_status`, `wait`, `messages`, `read_agent`, `agent_prompt`, `list_prs`, `list_files`, `read_file`, `place_changes`, `list_workspaces`, `read_memory`, `ideas_list`, `idea_read`, `list_models` |
| **Organize** | `set_note`, `set_title`, `set_pin`, `set_lifecycle`, `report`, `create_workspace`, `edit_workspace`, `remember`, `idea_create`, `idea_write`, `plan_link_work`, `switch_branch`, `doctor` |
| **Talk to agents** (D3) | `message_agent`, `stop_agent`, `create_worktree`, `open_place`, `close_session`, `take_over_lane`, `start_chat`, `plan_start_work`, `switch_model` |
| **Answer** (D4) | `answer_agent` |
| **Remove** (D5) | `remove_worktree`, `idea_remove`, `workspace_remove` |
| not offered | `clone_project`, `add_project`, `apply_rules`, `show_doc`, `rules_status`, `send` |

Starting a lane needs **Talk**: a brief is an instruction to an agent.

Two agents can run in one place. `read_agent` answers with the `session` it
read, and `agent_prompt` with that of the first that waits. Given a `session`,
`read_agent`, `agent_prompt`, `message_agent`, `stop_agent` and `answer_agent`
look at that agent alone, and one that is not running there is refused.
`stop_agent` and `message_agent` without one are refused where two run, naming
both; an answer is held to its prompt's fingerprint, which covers the session.

**What a removal or a new brief leaves behind.** `remove_worktree` first copies
the place's `.planning/` to `~/.cache/worktrees/<project>/<place>/` and says
where. Other files git ignores (`.env`, build output) are deleted for good;
Settings lists them before you press Remove, and the app's answer lists those of a
finished lane, which goes without a press (§5.4). A replaced brief is kept in the place's
`.planning/old-briefs/`, the newest ten. An idea comes back with `idea_write
restore`. A removed workspace does not: its memory and chats are kept in
`.removed/<id>/`, but its name, projects and linked ideas are not, and no
command puts it back.

**Limits that come from the client:** a result may be about 150,000
characters and a call 240 seconds, so remote `wait` stops at 200. Every tool
needs a `title` and read or destructive hints (*built*).

### 3.3 Transport

Streamable HTTP at `POST /mcp`, one JSON answer per call, no server-sent
stream and no session kept: a client that vanishes leaves nothing behind.
Changes are polled with `overview` or `wait`.

---

### 3.4 One workspace at a time

`overview`, `list_projects` and `messages` take `workspace` (a name, or `*` for
every project) or `project`. Each answer names what it covered ("House
workspace: a, b") and how to widen it. A call with neither is refused with the
workspaces' names, so a client picks the one its conversation is about; a host
with no workspaces answers for everything. The scope narrows an answer and
grants nothing: the grant is checked as before. A place's address already names
its project, so tools that take one need no scope.

The transport keeps no state per conversation, so the choice is the client's to
repeat. A per-client default would need no session either, but every
conversation of that client shares it, so there is none.

### 3.5 A client's own address

A client is `client:mcp/<name>` to the message bus (`core/clientinbox.rs`), with
one inbox that only it reads. In the experiment it ran as `(main)`'s server, so
it signed as `(main)` and marked `(main)`'s mail read. A lane writes to it with
`report` and an answer with no `to` goes back to it; only registered projects
that are not private reach it. Its own `report` files a message in a place's log
and wakes nobody, so it is under **Organize**, not **Talk**. The next client to
take a name that is free gets none of the earlier one's mail.

- **Its lanes know it.** A lane it starts reports to it without naming anyone.
  A lane that stops without a report is a line in its inbox, once.
- **`take_over_lane`** makes a lane that runs already report to it.
- **`(main)` sees what a client does** in its project: who started a lane, and a
  record of what the client sent.
- **While the endpoint is off** the address is closed and its lanes report to
  `(main)`. The mail it has not read waits for it.

### 3.6 Reading an agent

`read_agent` reads the conversation of the agent running in any place the client
may see, a project's `(main)` included: what it was asked, what it answered, what
the person added while it worked, and how many tools it called, never their input
or output. `before` pages back to the first turn, by a turn's id so new turns do
not move the page; `turn` gives one whole. Claude and Codex; Kimi's last 20 turns
only, and pi's not at all, as in the app. A line the engine or another place
typed is marked as not the user's.

## 4. Exposure

### 4.1 What becomes public

A **third listener** in serve, on loopback, that knows only these paths:
`/mcp`, the two `/.well-known/` metadata documents, `/oauth/register`,
`/oauth/authorize`, `/oauth/token`. Everything else is closed. It has no route
to the web UI, the WebSocket or the app's commands, so a wrong mapping in
front cannot expose them.

Tailscale **Funnel** puts it on the internet at `https://<mac>.<tailnet>.ts.net`.
Funnel's TLS ends on the Mac. It adds no identity, so nothing from the network
is trusted: every request needs a token.

Claude's calls come from two published address ranges (`160.79.104.0/21`,
`153.61.216.0/21`). They are worth checking on `/mcp` and `/oauth/token` if
Funnel passes the caller's address (§9), but every Claude customer shares
them, so they are a filter, never proof. Claude Code signs in from the user's
own machine and would need the filter off.

### 4.2 The port

Claude's documentation asks for port 443. Funnel listens on 443, 8443 or
10000, and a port is public or tailnet-only as a whole. The web edition uses
443 by default, tailnet-only. **They must never share a port**, or the web UI
becomes public with it. So:

1. Turning remote MCP on refuses while anything else is mapped on 443, and
   names what is there. It never replaces a mapping it did not make.
2. The web UI moves to 8443 first (`https_port` already exists). A passkey
   belongs to the host name, not the port, so enrolled passkeys carry over;
   the exact-origin check needs the new port.
3. The check runs again at boot and every 30 s. If the public mapping points
   anywhere but the MCP listener, serve turns remote MCP off and says so.
4. The listener is on a loopback port the OS hands to nobody by default. An
   HTTPS port that is in use is refused, as for web access, after two seconds
   in which it may come free: Tailscale itself may hold it just after a mapping
   is gone. That is asked before anything is stopped, so what serves goes on. A
   change that is refused later, such as a Funnel the tailnet's policy forbids,
   has stopped it: the old address is started again, after a short break.
5. `serve-mcp-mapping.json` names the mapping before it is made. Until
   Tailscale is seen without it, serve holds the loopback port and answers
   nobody there; "removed" is believed once the mapping is no longer listed.
   After a crash the address stays public until worktrees starts again: that
   start removes the mapping, on or off, only if it is still the one worktrees
   made. By hand: `tailscale funnel --https=443 off`, with its port, or
   `tailscale serve --https=443 off` for an address of the tailnet only.

A foreground `tailscale funnel` was considered, since its mapping ends with
the command. The command is a process of its own: it outlives a killed serve
unless something else watches for that, so it would not cover a crash either.

Nothing here is switched on until the owner does it.

**Alternatives.** A tunnel under another name (Cloudflare) frees 443, and
hands the TLS, so every token, to a third party. A small relay on a server
does too, and must be run. Neither is worth it for one owner.

---

## 5. Signing in and permission

### 5.1 OAuth 2.1

serve is both the protected resource and the authorization server.

- **PKCE with S256, required.** Tokens are bound to the exact `/mcp` address
  (RFC 8707) and refused for any other.
- **Client identity:** a client id that is an address on `claude.ai` or
  `claude.com` (CIMD), or dynamic registration (DCR) while the door is open.
  The document at that address is not fetched: the return addresses below are
  fixed, so it could add nothing, and serve makes no request a stranger chose.
- **Return addresses are a fixed list:** `https://claude.ai/api/mcp/auth_callback`
  (web, desktop, mobile), and `localhost`/`127.0.0.1` for Claude Code, shown
  with a warning. Nothing else, whatever a client registers.
- **Tokens:** random, stored only as hashes. Access 1 hour. Refresh replaced
  at every use; a used one coming back signs the client out, as does a used
  code. A client signed out keeps its record and its address, so signing in
  again loses no mail.

### 5.2 Approving from a phone

The Claude app opens serve's approval page in a browser, from the public
address, and the phone may not be on the tailnet at that moment.

1. **You choose first, on this computer:** Settings → Remote → Remote MCP →
   **Connect a Claude app**: its name, what it may do and in which projects,
   with everything beyond **See** and **Organize** unticked. That lets in one
   client, for 10 minutes. Outside that, `/oauth/authorize` and
   `/oauth/register` refuse everyone. This closes the page to strangers, and
   stops the main trick: someone starts a connection from *their* Claude account
   and sends you the link to approve.
2. **The page says only that an app asks to be let in**, and where the answer
   goes. The app's name and what it may do are in Settings, not on a public
   page.
3. **You approve with your web edition passkey.** The page is on the same host
   name, so the browser can offer it there. The passkey signs this one request
   (client, permissions, projects, return address). It opens no web session,
   and the public listener never sets the web UI's cookie.
4. **Strangers are limited.** Many sign-in requests at once can still push one
   out, yours included: it is told "busy: try again", and trying again works
   once there is room. While the door is open anyone can ask and register, so
   serve keeps no list of either: an ask, a registration and a
   challenge are sealed with the door's key, handed out and read back. A refused
   passkey does not shut the door, and the audit log hears of five per door.
   The page is never told which passkeys are enrolled, or whether any is; the
   browser offers the ones it holds, so a security key that cannot store a
   passkey can sign in to the web edition and not approve here.

5. **A code ties the approval to your own Claude.** A passkey proves who
   approved, not whose Claude account asked. So when the answer goes to
   claude.ai, the app is let in only once it says a six-digit code that shows in
   Settings, beside its name and what it may do. You type it in the Claude chat.
   Until then the app can list its tools and call `confirm_connection`, nothing
   else.
   - The code belongs to that one sign-in, lasts ten minutes and allows five
     wrong tries. They are counted on that sign-in alone, so nobody can use up
     another's. What is not six digits is no try.
   - It is asked at every sign-in through the page, so again when an app
     connects again. A token refresh is no sign-in.
   - It is held in memory: a restart drops it, and the app signs in again. It is
     in no log, not in the audit log, not on the public page, and the CLI says
     only that one waits.
   - An app whose answer goes to a loopback address on the computer where the
     browser is, as Claude Code's does, needs none. The host reads that off the
     address; the name an app gives itself decides nothing. Settings shows each
     of these sign-ins until you say it was you, with a notice in the window, and
     **Remove** beside it.
   - Settings says to keep the code to your own Claude chat. The web edition says
     only that an app waits, and shows the code after your passkey.

The code is never in place of the passkey: talking to agents, answering and
removing are only for a grant a passkey approved. A passkey is added on the
tailnet, before the client connects.

A static token in a header is not offered: it does not
expire, and it says nothing about who holds it.

### 5.3 Permissions

A client is a new kind of device to `authz`: a grant of capabilities and
projects, read on every request, so narrowing or revoking applies to the next
call. §3.2's groups are its scopes.

- **What you take away goes at once**, without a passkey, and an approval not
  used yet does not bring it back. What you add waits for one.
- **Removing a passkey signs out the clients it approved**, before the passkey
  goes. If they cannot be signed out, the passkey stays and the error says so.
  They keep their record and address, and need another passkey to come back.

- A lane it starts is stamped with the client, shows that in the UI, and
  reaches no more projects than the client does.
- **Talk to agents** changes a written rule (AGENTS.md: no agent types into
  Claude over MCP). The case for it: this client is the owner's own, approved
  by passkey, and the paired phone already does this. It uses the phone's
  path with all its checks (empty composer, no prompt open, no slash command,
  no `!`). Lanes' own servers keep the old rule.
- **Ideas, plans, workspaces and briefs** (D8) are commands serve gives to the
  app alone. A client would get an exact list of them, checked in the same
  place, and a paired phone's rules would not change. Ideas and workspaces
  belong to no single project, so a client that may see them sees all of them,
  whatever projects it was given.
- **A client's line is labelled** by the host, always, with the client's name:
  an agent must be able to tell it from the owner's own.
- **Answering prompts** (D4) is its own permission. The risk stands: a client
  tricked by text in a repository could start a lane and then approve what that
  lane asks to do. An answer goes into the prompt's own field, so it carries no
  label; the audit log and the place name the client.

### 5.4 Removing waits for you

An app's word that you agreed decides nothing. `remove_worktree`,
`idea_remove` and `workspace_remove` file a request; Settings shows it, a notice
in the window leads there, and you press **Remove** or **Keep**.

- **A lane whose work is proved merged goes without asking**, by auto-clean's
  own rule and act: the branch's tip is the merged pull request's head, the tree
  is clean, and its agent is not busy, waiting or holding a draft. It works with
  auto-clean's beta off, and does not turn it on. Files git ignores (`.env`,
  build output) do not hold it back, as they do not for auto-clean: they are
  deleted with it, and the window's notice and the app's answer list them. `(main)` gets auto-clean's
  message, naming the app. Anything short of that rule waits, and the request
  says why.
- **Refused at once:** `(main)`, a place with uncommitted work, and one with no
  branch whose commits no branch, tag or remote has: they would be lost with it.
  Commits only a checked-out submodule has are not looked for. If it gets such
  commits while it waits, the press refuses, and Settings then says why and
  offers only **Keep**.
- **Kept is kept.** For 24 hours the same app asking for the same thing is told
  that you kept it, with no new notice. Its own writing to an idea or a workspace
  does not change that; for a worktree a new commit or changed files do. Settings
  lists what is kept, and **Let it ask again** ends it.
- **What it is called:** a workspace an app renamed is shown with the name it had
  before, too.
- **It covers the app's own removal tools.** An app that may write to agents can
  ask one to remove something, and an agent may do what its own harness lets it.
  The permission says so where you give it.
- **The request is tied to what you were shown:** a place's folder, branch,
  commit, agent and ignored files; an idea's last change; a workspace's record.
  They are read again when you press. If anything moved, nothing goes, and you
  see the new state and press again. A file git ignores that is written in the
  instant between that read and the removal goes with the place. A removal that
  breaks partway ends, and says that it may be gone or still there.
- **The app** hears "waiting for the user" and looks later with
  `removal_status`: waiting, removed, kept, or no longer waiting.
- **It ends** after 24 hours, when serve restarts, when remote MCP is turned
  off, or when the app loses the right. Nothing is removed then. An app asking
  after a restart is told the request no longer waits, and whether what it was
  about is still there.
- **Who can press:** the app on this computer, or the web edition after its
  passkey, which is also what shows it a code (§5.2). No MCP tool, no CLI command, no paired phone and no connected app. As
  for every act of the console, a program running as you that can read
  `serve.json` can speak as the console; this does not change that.
- **The audit log** has each request asked, approved, refused and ended, and
  each finished lane that went, with the app and the target.

### 5.5 Never, whatever the permission

Everything in §2.2's first point. `provenance.rs` already fails when an MCP
source file names pairing, devices, scopes or audit; the remote adapter joins
that test.

---

## 6. Threats

| Threat | What stops it | What is left |
|---|---|---|
| **A leaked token** | 1-hour life, bound to one address, hashed at rest; refresh reuse revokes; revoke in one click; every call audited | Up to an hour of that client's permissions. With **Run lanes** that is close to a shell: an agent it briefs runs code on the Mac as you. |
| **Text in a repository, chat or idea that instructs Claude** | Such text is labelled as data; host administration has no tool; answering and removal are permissions of their own, off unless ticked, and a removal waits for your own press (§5.4) | Labels do not bind a model. A client that can read everything and also browse the web could be led to send what it read elsewhere. Granting fewer projects is the real limit. |
| **You approve a connection that somebody else's Claude account started** | The door is open for ten minutes and one app; the app must say a code only your Settings shows | Reading that code out to whoever asks for it |
| **A client starts agents all day** | The device start budget per hour and the lane cap, with the client's own numbers | It can spend quota up to them |
| **A stranger finds the address** | No answer without a token; sign-in closed unless you opened it; small bodies, short timeouts, a connection cap apart from the app's; at most 16 sign-in requests waiting, the oldest given up first, and 4 answered at once | They learn that an MCP server is there; Funnel's bandwidth limits are Tailscale's |
| **The web UI gets published by mistake** | A listener with no route to it, plus §4.2's checks | Someone running `tailscale funnel` by hand on the web port |
| **Revoked too late** | Calls stop at once | Lanes already started keep running; revoking offers to list and close them |

---

## 7. The setting

Settings → Remote → **Remote MCP**, beside Web access, off by default, console
only, and `worktrees serve mcp on|off|status|connect|cancel|remove|remove-all`. Turning it
on says who can reach the address: this tailnet, or the internet. It shows the
address to paste into Claude, and each client with its permissions, projects,
last use, **Change** and **Remove**, and **Remove all**. Turning it off closes the listener, removes
the mapping it made, and keeps the clients for the next time. State is in
`serve-mcp.json` and `mcp-clients.json`, 0600.

A mapping that is taken away or changed by hand turns it off and says so.

---

## 8. The build, in order

1. *Built:* the coverage test and size limits, `overview`, `set_title`,
   compact `list_projects` and `read_chat`, titles, the UI sync fixes.
2. The rest of **See** and **Organize**, over stdio too where a lane has a
   use for them. No decision needed.
3. *Built:* the remote server inside serve, on loopback, with every tool §3.2
   offers a client.
4. *Built:* the setting, the client store, OAuth and the approval page, the
   check on the public mapping, and the web UI's new default port.
5. A run on a test machine with a real Claude client; a security review; then
   the owner turns the public address on, once port 443 is free.

## 9. Not measured yet

- That a passkey sheet opens on the page the Claude phone app shows.
- Whether Funnel passes the caller's address to serve.
- Whether claude.ai rejects an answer to a sign-in another account started
  (§5.2 does not rely on it).
- Which clients load a long tool list lazily. The size target assumes none do.
- Whether Funnel's bandwidth is enough for daily use.
