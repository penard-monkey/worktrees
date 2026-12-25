---
title: "ADR 0005 — Riverpup updates Worktrees in place"
---

# ADR 0005 — Riverpup updates Worktrees in place

- **Status:** accepted
- **Date:** 2026-12-24
- **Supersedes:** decisions D3, D4, D5, D6, D16 and D18 of
  [Riverpup 1.0 standalone](../proposals/riverpup-standalone.html), which made
  Riverpup a separate app with a `riverpup migrate` command

## Decision

Riverpup 1.0 is the next version of Worktrees, not a second app. The owner
decided on 2026-12-24 that updating Worktrees gives the user Riverpup, with
nothing else to do.

**No step is left to the user.** An update that needs a command, a choice or a
quit-the-other-app first does not meet this decision.

## What follows

- The first start renames Worktrees' config, cache and app folders and leaves
  a link at each old path. The data and state folders keep the name
  `worktrees`, because Claude keys a profile's login and a chat's conversation
  by the absolute path of a folder inside them.
- `worktrees` stays installed, as the same program as `riverpup`.
- An MCP server registered as `worktrees` still counts as ours.
- A release carries `latest.json` and the old asset names, which is what an
  installed Worktrees looks for.
- There is no `riverpup migrate`, and no refusal to run beside Worktrees: an
  engine left running from before is replaced, as in every update.
- Going back to an older Worktrees finds everything.

- The bundle identifier changes, from `net.casadelvalle.worktrees` to
  `com.riverpup.desktop`, so macOS treats Riverpup as a new app when it asks
  for permissions.

## What does not change

Wire names, the rules markers and
the names in a repository (`.worktrees/`, `.worktrees.toml`) stay as they are.

## For later readers

The separate-app design was built and tested before this decision; its record
is the standalone proposal. The design built here is
[Riverpup in place](../proposals/riverpup-in-place.html).
