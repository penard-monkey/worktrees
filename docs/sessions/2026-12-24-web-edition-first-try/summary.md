---
title: Web access on a phone and past a taken port — 2026-12-24
---

# Web access on a phone and past a taken port

- **Date:** 2026-12-24
- **Place:** `feat-web-edition-first-try`
- **Branch:** `feat/web-edition-first-try`
- **PR:** [#823](https://github.com/penard-monkey/worktrees/pull/823), squash-merged as `e1d9d134`
- **Release:** v0.63.1
- **Planning files:** `planning.tar.gz` (a few words trimmed for the public repository)

## What shipped

Fixes from the first try of web access, moved from the older web edition branch
onto the 0.63.0 code, and profile fixes made beside them.

**Web access**

- `app/src/WebAccessPanel.tsx`, `app/src/webenroll.ts`: an HTTPS port field
  (8443 by default). A refused port is answered with "Use N", never a port
  refused since the form opened. "This browser" has Sign out.
- `crates/worktrees-cli/src/serve/web/tailscale.rs` (`listening`) and
  `web/mod.rs`: a port another program listens on is refused. Before, only
  Tailscale's own mappings were looked at.
- `web/file.rs` (`passkey_name`): a long name in a multi-byte script is cut to
  the file's 64 bytes instead of failing at Allow.
- `statusEvery`: an open Settings → Remote runs `tailscale` every 30 s, 10 s
  while on but not serving, 2 s only while a passkey is being added.
- `app/src/webdoor.ts`: the sign-in and passkey page fits a phone, follows
  light or dark, and says what went wrong.
- `app/src/App.tsx`, `App.css`: under 600 px the Places list lies over the
  page, and Home's and Settings' buttons are all on screen.

**Profiles and rules**

- Each profile has its own Delete in the list, and a second new one is
  `New profile 2`. Beginner mode shows the page when profiles exist. Notices
  are drawn above Settings.
- The worktrees rules name Kimi with the other agents.

## Decisions

- **8443, not 443.** Remote MCP needs 443 for Claude's apps, so web access
  leaves it free, and never offers it or 10000 (Funnel's other port).
- **The port check is a connect to loopback, not a bind.** A bind means
  different things on macOS and Linux; a connect answered alike on both. It
  also cannot mistake tailscaled for a stranger, since tailscaled should
  listen on the tailnet addresses only. That was not measured on real
  Tailscale.
- **The price of that:** a program bound to loopback alone is refused too, and
  one bound only to the Tailscale address is not seen. Both are in ROADMAP.
- **The narrow layout follows the window, not the device.** The app window at
  its smallest width gets it from 175% zoom. Kept on purpose.

## Dead ends / gotchas

- **Fixing one row of buttons hid the next.** Wrapping Home's action row left
  every "Enter" under "Resume where you left off" cut off. A check for any
  button past the edge found it; looking at the reported button did not.
- **A browser check had the bug written into it.** It expected 8443 to be
  offered again after 443 was refused, though 8443 had been refused a step
  earlier.
- **A `pgrep -f` wait loop matched its own command line** and never ended.
  Queue the job itself with `worktrees run --slot gate`.
- **A waiting `worktrees run` appeared to keep the slot limit it read when it
  queued.** The limit was raised to 4 and the job went on waiting at 2 of 2
  until it was queued again.
- **The test proxy for the fake tailnet listens on 8443 itself.** With the new
  check, start it after web access is on, or 8443 is refused.
- **In a test, a port just closed may already be another test's.** The "nothing
  listens there" case uses a fixed port, not one it has just let go.

## Verification

- Full gate list on `9f2820de`, whose tree is what merged: 140 of 140 (core
  1653, cli 816, api 526, app 101; bats 646; 127 JS checks).
- New host tests, each shown red with its code broken: sign out ends the
  session and refuses its open socket; a port a program listens on is refused,
  and our own mapping and listener are not.
- The loopback connect gave the same answers in a Node script on macOS and in
  a Linux container. The Rust test itself ran on macOS only here.
- A real serve, with real programs on 8443 and 8444 and a fake `tailscale`,
  driven in WebKit: refused, refused, on at 8445.
- An earlier walk in WebKit at 390×844 and 1280×800 with a software passkey:
  turn on, add a passkey, compare the code, Allow, sign in, terminal, offline
  and back, sign out. Not repeated on the last two commits.
- `app/scripts/phone-width-browser.mjs` passes. It needs Playwright, so CI does
  not run it.
- Not tested in this session: a real iPhone, Face ID, real Tailscale.

## Follow-ups

- The port check's two limits, in ROADMAP. Remote MCP has the same gap on its
  own port; the remote MCP lane has that one.
- Under 600 px with a mouse, hovering the Places button opens the list and the
  click closes it. Reproduced here and sent to `feat/web-edition-layouts`,
  which changes that code.
