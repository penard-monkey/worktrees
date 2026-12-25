---
title: Remote MCP, from proposal to release — 2026-12-24
---

# Remote MCP, from proposal to release

- **Dates:** 2026-12-22 to 2026-12-24
- **Place:** `feat-remote-mcp`
- **Branches:** `feat/remote-mcp`, `fix/remote-mcp-sign-in`,
  `feat/remote-mcp-confirmations`, `fix/git-ended-without-words`
- **PRs:** [#822](https://github.com/penard-monkey/worktrees/pull/822)
  (with the web edition), [#831](https://github.com/penard-monkey/worktrees/pull/831),
  [#832](https://github.com/penard-monkey/worktrees/pull/832). The git fix is
  [#834](https://github.com/penard-monkey/worktrees/pull/834).
- **Release:** #822 is in v0.63.0. #831, #832 and #834 are not released yet.
- **Planning files:** not archived. They hold working notes that do not belong
  in a public repository. What matters is in this summary and in
  `docs/proposals/remote-mcp.md`.

## What shipped

Remote MCP is off until the owner turns it on. Code:
`crates/worktrees-cli/src/serve/mcphttp/`. Design: `docs/proposals/remote-mcp.md`.

**The endpoint (#822)**

- A Claude app can read projects, places, chats, ideas and plans, organize
  them, start lanes and write to agents, each as far as its grant goes.
- OAuth sign-in with a passkey approval, a switch in Settings → Remote and
  `worktrees serve mcp`. An app has its own address and inbox.
- `serve/mcp_coverage.rs`: every command is offered as a tool or listed with
  the reason it is not, so a new one cannot be forgotten.

**Sign-in and the address (#831)**

- Removing a passkey signs out the apps it approved, and "Remove all" signs
  out every app.
- A permission or project taken away counts from the app's next call.
- Remote MCP takes its Tailscale mapping down after a crash too, and a port in
  use is refused.

**Confirmations (#832)**

- An app on claude.ai does nothing until it says a six-digit code that only
  Settings shows (`confirm.rs`).
- An app's removal waits for the owner's press (`removals.rs`). Keep holds for
  a day, and "Let it ask again" lifts it.
- A merged lane goes without a question, by auto-clean's own rule.

**Git that ends without words (#834)**

- An error from git with nothing on stderr says how git ended (`git::why`).
- In a workspace's memory, a read whose git was ended by any signal is an
  error, never "no such change". After a crash it is asked once more first. A
  write never is.
- `proc::before_fork` does one macOS set-up before a process forks: at the
  start of the CLI and of the app, and before a memory's git, the app's start
  of serve and both terminal paths.

## Decisions

- **One set of rules, two doors.** An app types into an agent through the
  bodies the phone uses, with every check those have.
- **The code depends on where the answer goes, not on an app's name.** An app
  chooses its own name. An answer that stays on this computer needs no code.
- **Only the owner's window removes.** There is no tool and no CLI command for
  the press, so neither an app nor an agent here is given one.
- **The press carries what the owner was shown.** If it changed since, it is
  shown again and nothing is removed.
- **Keep ignores the app's own edits.** An app writes the ideas and workspaces
  it asks about. For a worktree a new commit or changed files count.
- **Waiting removals live in memory.** A restart ends them with nothing
  removed, which is the safe way to lose them.
- **An app gets no link to an agent's chat.** Its answers list the fields they
  hold, so a field added for local agents does not reach it by itself. An
  agent's own words may still carry a link.

## Dead ends / gotchas

- **A git that never started looked like a git that failed.** One test failed
  once with `git log failed: ` and nothing after it. macOS had written a crash
  report in the same second: the forked child died before it became git.
  - A spawn with a `pre_exec` forks. In the child, macOS waits for libnotify's
    one-time set-up. If another thread was in the middle of it, the child is
    killed.
  - The first `localtime_r` or `tzset` of a process does that set-up. A small C
    program showed it, and reproduced the crash: 7 children died in 59,261
    runs, and none in 60,000 with `tzset` called first.
  - Rust takes a child that dies before its exec for one that started, so all
    it reports is a signal.
  - Look in `~/Library/Logs/DiagnosticReports` before calling such a failure a
    flake. The report is under the parent's name, not git's.
- **A test that kills a program with ABRT files a crash report on a Mac**,
  about seven a run here. KILL files none, and a status can be made by hand.
- **A mutation that stays green may be caught by another check.** Removing the
  "is it off" check under the lock changed nothing, because an earlier check
  also refused. It took a test hook between the two to show the second matters.
- **A changelog conflict may not appear.** The branch moved onto main with no
  conflict; the headings still had to be counted by hand.
- **A gate that finds the tree dirty skips itself.** One did, and its missing
  result was noticed three commits later. Read the result file.

## Verification

- #832's branch, on the main of that hour: Rust 3211 passed, bats 646, real
  tmux 11, 128 frontend checks, lint, type check, build, clippy. One
  workspace-memory test failed in the first run and passed when its suite ran
  again; it is the crash above.
- The official MCP client drove the release binary on loopback, with a
  stand-in for Tailscale and a software passkey: 117 checks.
- The Settings cards and notices were driven in Chromium and WebKit against
  the mock.
- #822's endpoint passed its acceptance script in a macOS VM. #831 and #832
  were not run there.
- The git fix: core, CLI, API and app 3152 passed, bats 646, and the remote,
  real-tmux, lint, type, build and clippy steps. A fake git that
  kills itself showed the empty message first. No automated test holds the
  macOS set-up; the C program is its evidence.

**Not tried:** the real Claude apps, a real passkey, two Claude accounts, a
real Tailscale or Funnel address, the desktop app with #831 and #832, Linux
outside CI.

## Follow-ups

In ROADMAP: the first try with a real Claude app, and one check for commits
that only a worktree holds. Wording for `AGENTS.md` about removals and the code
is written and waits for the owner.
