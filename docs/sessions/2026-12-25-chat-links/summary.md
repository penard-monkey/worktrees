---
title: A link to an agent's own chat, and two agents in one place — 2026-12-25
---

# A link to an agent's own chat, and two agents in one place

- **Dates:** 2026-12-23 to 2026-12-25
- **Places:** `docs-remote-approvals`, `feat-chat-link-followup`
- **Branches:** `feat/chat-links`, `feat/chat-link-followup`,
  `fix/two-agents-follow-up`
- **PRs:** [#825](https://github.com/penard-monkey/worktrees/pull/825),
  [#835](https://github.com/penard-monkey/worktrees/pull/835), and the
  follow-up this summary came with
- **Release:** none yet
- **Planning files:** not archived. The plan was a three-line checklist. The
  design is `docs/proposals/remote-approvals.md`.

## What shipped

**The link (#825)**

- While web access is on, an agent reads the link to its own chat from MCP
  (`chat_link` in `place_status`, `your_chat_link` in `report`'s answer) and
  gives it to the person when it needs an answer. serve writes it
  (`crates/worktrees-cli/src/weblink.rs`), the page follows it
  (`app/src/chatopen.ts`).
- The link only picks a chat. It starts, closes, fills in and sends nothing.
  The page says which chat it opened, in the host's own names.

**Two agents in one place (#835)**

Older builds let two agents run in one place, and some places still have two.

- The rows that read a prompt, answer it and stop a turn take an optional
  `session` (`agents::lanes_in`). The chat always sends it.
- A Stop that names none is refused where more than one could be stopped,
  under the place's lock. MCP `message_agent` and `stop_agent` do the same.
- `keep_agent`, a new row, keeps one running agent and closes the ones the
  person was shown (`ops::keep_agent`). It never starts one. `open_place`
  takes `closes`, for the same refusal.
- `app/src/OtherAgents.tsx` is the line that says who else runs there.

**The follow-up**

- An agent in the person's own tmux session is named, to be closed there,
  before "not on screen" is said: no page shows such an agent.
- The audit log records which agent `keep_agent` kept and which it closed.
- Enter says it when the host is too old to close one of two.
- A Stop that names no agent tells a person where to stop it. An MCP client,
  which can name one, still gets the sessions.

## Decisions

- **The link names a place, never an agent.** Where two run, the page says it
  cannot tell which one asked and whose chat it shows.
- **`keep_agent` is a row of its own, not an argument.** An older host ignores
  an argument it does not know, and would have closed or started an agent. It
  answers a row it does not know with `unknown command`, and does nothing.
- **What closes an agent is judged on the host, under its lock.** The page
  decides from its last poll. An agent can exit or start in between.
- **Only the person's own pick tidies an old place, once.** A link, Back, a
  restart, a poll or a new default agent never does.
- **The words of a refusal depend on who can act on it.** A session name helps
  an MCP client and no one at a phone.

## Dead ends / gotchas

- **"Is this place still selected" is not "the person just picked it".** The
  step that tidies old places was an effect guarded by the selection. The
  selection stays true while the place is on screen, so a later poll or a
  change in Settings could close a working agent.
- **An armed second click needs its object in its key.** The component stays
  mounted as the selection moves, so a question asked in one place could be
  answered in the next.
- **Reuse can start.** "Open the kept agent, which closes the others" starts
  it when it has just exited, and closes the one that works.
- **`PaneList::elsewhere` needs a pane's start folder** before it calls a
  session another clone's. A test built from session, path and command alone
  passes for the wrong reason, or fails for it.
- **A fake agent's program name wins over its session's name.** Three fakes
  all named `claude` in Codex's and pi's sessions read as three Claudes.
- **Check which server a browser script talks to.** One run went to another
  lane's vite on the same port, and was thrown away. Use a port of your own
  with `--strictPort`, and check that it started.
- **A new command moves two counts** in `dispatch.rs`'s tests, and a script
  that watches for "closes nothing" by command name has to learn the new one.

## Verification

- The follow-up with main merged in (#841 included), on a Mac: core, CLI and
  API tests 3165 passed and the app's own tests with them, bats 646, the MCP
  test with real tmux, lint, the type check, the web build and all 129 frontend
  checks.
- `two-agents-browser.mjs`: 74 checks in Chromium and WebKit (Playwright
  1.66.1).
- `keep_agent` was driven through the real serve with real panes on a private
  tmux server.
- #825 only, on a macOS test VM and before that branch was rebuilt on 0.63.0:
  a link from the real MCP server opened a real Claude's chat after a passkey
  sign-in, and the typed answer arrived. Tailscale and the passkey were
  stand-ins.

**Not tried:** the real app with #835 or the follow-up, a real phone, real
Tailscale Serve, a link tapped inside another app.

## Follow-ups

In ROADMAP: the first try on a real phone, and the limits of a place with two
agents. The rule for which acts need the owner's own yes is written on a branch
and waits for the owner.
