---
title: "ADR 0004 — Lanes replace places and dens"
---

# ADR 0004 — Lanes replace places and dens

- **Status:** accepted
- **Date:** 2026-12-21
- **Amends:** the Riverpup rebrand (#816), which renamed "place" to "den"

## Decision

In everything a person or an agent reads, the unit of work is a **lane**.
The owner decided it on 2026-12-21. "Lane" replaces both the old word,
"place", and the word #816 introduced, "den".

- A **lane** is a git worktree plus its tmux session. `(main)` is a lane
  that never has a worker.
- A **worker** is one agent run on one brief in a lane. This keeps #816's
  word. Before #816 the docs called this a "lane".
- A **nest** is a lane that a worker creates. This keeps #816's word.

## What does not change

The names that code, older builds and other programs depend on keep the
word "place":

- MCP tool names and JSON keys: `list_places`, `place_status`, `open_place`,
  `adopt_place`, `place`, `slug`.
- CLI subcommands and flags, including `worktrees place under`.
- Config keys, file names (`.worktrees.places.json`), `ui-state.json` keys,
  serve rows, event names (`places:changed`) and `place://` URIs.
- Rust and TypeScript identifiers, types and modules.
- Text that a harness, a transcript reader, an older peer or the iOS app
  matches: the `message from place …` label, kimi's file marker and the
  `no agent this place launched is running in …` refusal.

Where a client matches a host's words that did change (an image refused as
"outside this lane"), the client accepts the old "place" wording too, because
a guest's host may be an older build.

## For later readers

- "Den" is not a pending word, and no text says it. The MCP server and the CLI
  still accept #818's unlisted `den` aliases (`list_dens`, `riverpup den` and
  the rest), which no tool list or help names.
- A new string for people or agents says "lane". A new machine name may keep
  "place" to match the names around it.
