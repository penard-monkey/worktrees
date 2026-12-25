---
title: Riverpup
---

# Riverpup

**A lane for every work stream.** Riverpup is a desktop app for working with
coding agents. The `worktrees` CLI and the app share the same Rust engine.

A **lane** is a git worktree with its own tmux session. The session, state
and plan stay with the lane while idle and across branch changes. The base
checkout `(main)` is a lane that never has a worker.

A **worker** is one agent run on one brief. It works on this machine only,
commits on its branch, reports and finishes. The lane stays. A lane has at
most one worker at a time.

A **nest** is a lane a worker creates under its own lane. It has its own
worker. Nests can go any number of levels deep. Workers report to the nearest
lane above them with a running worker, or to `(main)` if none is running above
them. Riverpup tracks the links. On disk the branch lanes are siblings under
`.worktrees/`.

[Source on GitHub](https://github.com/penard-monkey/worktrees) ·
[Latest release](https://github.com/penard-monkey/worktrees/releases/latest) ·
[Changelog](https://github.com/penard-monkey/worktrees/blob/main/CHANGELOG.md)

<img src="media/desktop-flow.gif" width="820" alt="Creating a lane and opening its session in the Riverpup desktop app">

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | bash
```

The installer verifies a checksum before it copies anything. From a clone,
`make install-app` builds the desktop app and puts it in `/Applications`.
Full instructions, including the update path, are in the
[README](https://github.com/penard-monkey/worktrees#install).

## The idea

State is split in two, deliberately:

- **Derived** — live git and tmux, recomputed on every read. Never cached into
  a database, so it cannot go stale.
- **Declared** — `.worktrees.places.json`: lifecycle, pin, note. Plain JSON, no
  schema migrations, readable with `cat`.

Terminals **attach** to tmux; they never own a shell. Close the app, the work
keeps running.

<img src="media/desktop-overview.png" width="820" alt="Riverpup desktop app — workspace overview">

## Documentation

| Document | What's in it |
|---|---|
| [README](https://github.com/penard-monkey/worktrees#readme) | install, commands, configuration, tmux layout |
| [DESIGN.md](https://github.com/penard-monkey/worktrees/blob/main/DESIGN.md) | the app's design document |
| [AI profiles](ai-profiles.html) | what a worktrees-launched `claude` runs with — rules, skills, MCP servers, model |
| [Orfis feedback](orfis-feedback.html) | the Send-feedback integration: what it sends, why the bundled SDK is fail-closed, and what is still owed before it can ship |
| [Adding an agent harness](adding-a-harness.html) | the checklist for a new agent (Claude, Codex, pi, …) — every surface it touches, and how to see each one working |
| [Decisions (ADRs)](adr/) | choices that must survive being forgotten |
| [Proposals](proposals/) | designs written up before they were built |
| [Roadmap](https://github.com/penard-monkey/worktrees/blob/main/ROADMAP.md) | kept, but not now |
| [Development log](sessions/) | one archive per working session — what shipped, what was decided, what went wrong |

## Desktop app

A lane's chat with its agent — replies, tool calls, and a question to answer —
with the same session one click away in the terminal.

<img src="media/desktop-chat.png" width="820" alt="Riverpup desktop app — a lane's chat with a Markdown reply and a question to answer">
