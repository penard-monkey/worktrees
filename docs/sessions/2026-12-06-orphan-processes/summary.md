---
title: Stop leaving processes behind (2026-12-06)
---

# Stop leaving processes behind

- **Date:** 2026-12-06
- **Place:** `fix-orphan-processes`
- **Branch:** `fix/orphan-processes` (squash-merged as `bef8794b`)
- **PR:** [#778](https://github.com/penard-monkey/worktrees/pull/778)
- **Release:** none yet (`[Unreleased]`)
- **Planning files:** `planning.tar.gz` next to this file (progress only; the brief stays with the place)

A collaborator saw worktrees "leave a bunch of orphaned stuff" running. (main)'s
read-only investigation found four causes. This session fixed all four, then
fixed everything in (main)'s review.

## What shipped

1. **Serve reaps every pty child it kills.**
   - `term::reap` (`crates/worktrees-api/src/term.rs`) is used by `term_close`
     (a terminal attach) and `kill_shell` (a dock tab).
   - It kills and then waits on a thread, off the registry lock, for at most
     `REAP_BOUND` (10 s), and logs when it gives up.
   - It never signals a child that is already reaped.
   - The readers are now `PtyReader`: each polls its own dup of the pty
     master and stops once the child is reaped. That closes the last master
     fd, so a job left holding the pty gets hung up.
   - `host::stop` waits up to 1 s for the reapers, and logs how many tmux
     sessions keep running. That count comes from `tmux::tmux_within`, a
     bounded call.
   - `agentfiles::git_env` now waits for its child even when the stdin write
     fails.
2. **`close`, `rm` and `doctor <place>` name what a place left running.**
   This is `crates/worktrees-core/src/leftovers.rs`, a new module. A process
   counts as left behind by the place for one of three reasons:
   - it is in the pane process trees snapshotted BEFORE `kill-session`;
   - it carries the pane's `TMUX_PANE` and `TMUX=<socket>,<server pid>` in its
     environment (a daemon that detached earlier);
   - its cwd is inside the place.
   These are never counted:
   - processes under a live pane, and the live panes' ancestors;
   - the calling process's own ancestors and descendants;
   - `worktrees serve` and everything under it;
   - the tmux server the place ran on.
   What is printed:
   - a summary warning, which is what the app's Close and Remove show
     (`isLeftoverWarning`);
   - one row per process (pid, age, why, command);
   - a `xcrun simctl shutdown <udid>` line for a booted simulator;
   - `stop them: kill <pids>` for the processes the panes started;
   - a separate "check before stopping" line for cwd-only rows.
   `--kill-leftovers` sends TERM, then KILL, only to what the panes started,
   and only when tmux answered. It checks pid, command and start time before
   each signal.
3. **`worktrees run` runs its command as a process group**
   (`crates/worktrees-core/src/slots.rs`, module doc "The job is a process
   GROUP").
   - Signals go to the group.
   - It takes the terminal only when it is the foreground job with stdin AND
     stdout on the tty.
   - ^Z stops `run` alone (`raise`, never `kill(0, …)`).
   - A guard runs in its own session (`worktrees run-guard <pgid>`). If `run`
     dies, even by SIGKILL, the guard sends the group TERM, then KILL.
   - On exit, `run` names any group members still running and frees the slot
     anyway.
4. **Small items:**
   - the shipped skill's Finishing section gets a rule: stop the simulators,
     emulators and background servers you started, by their own id;
   - `server-stack.sh --list` shows every scratch serve, using `ps -ww`;
   - 34 browser scripts now close their browser in a `finally`;
   - ROADMAP's "Zombie children" item is retired.

## Decisions

- **Reap on a thread, not inline.** The SIGHUP grace (~200 ms) used to run
  under the registry lock, and a HUP-proof child would add 10 s more. Exit
  waits for reapers, bounded, because a serve that exits first leaves the
  SIGKILL unsent.
- **Only pane-traced processes are signalled** (review M2). A terminal, an
  editor, rust-analyzer or another tmux server's pane cd'd into the place is
  indistinguishable from a forgotten daemon by cwd alone. So a cwd-only row is
  named with a `kill` line for a person, and never signalled.
- **The remedy is `kill <pids>`, not a rerun** (review M1). Once the session is
  gone, nothing traces a daemon to the place, so `close --kill-leftovers` run
  afterwards found nothing.
- **Fail closed** (review M3). Protection rests on the live pane list. tmux says
  "no server running" both when it has none and when a busy server refuses the
  connection. So an empty list counts as known only when the place's own server
  pid is also gone. Otherwise nothing is signalled and every row is "check
  each".
- **`run` frees the slot while survivors live, and says so.** Holding the slot
  until the group is gone would let a gate's in-group daemon hold it forever.
- **No terminal handover inside a pipeline** (review S5). `less` shares `run`'s
  group, and handing the terminal to the job's group stopped `less` on its
  first key read. The cost is that a job which reads the terminal is stopped
  inside a pipeline, and `run` says why.

## Dead ends / gotchas

- **portable-pty never reaps.** `ChildKiller::kill` sends SIGHUP, polls
  `try_wait` ×5, then SIGKILLs and returns without waiting, and dropping a
  `Child` never waits either. Every real tmux attach client became a zombie,
  not just the HUP-proof ones: 7 of 7 in the first test.
- **The bats suite shims `ps`.** The first `run` tests passed without the fix
  because they read the fake. Real reads use `/bin/ps` by absolute path, in
  code and in tests alike.
- **The fake tmux's pane pid was 4242**, which is a real pid on someone's
  machine, under the code that now reads the REAL process table. It is now
  99999999 unless a test gives `pane_pid=`, and the fake `kill-session` HUPs
  that pid, as tmux does.
- **tmux pane ids restart at `%0` when a new server starts on the same
  socket.** The marker first compared the socket only, and a new place claimed
  an old place's daemon (seen on a real run). The marker is now
  `<socket>,<server pid>`.
- **macOS 27 hides the environment of Apple's platform binaries.**
  `KERN_PROCARGS2` and `ps eww` show nothing for `/bin/sleep` or the system
  perl, but show it for a `cc`-built binary. So the marker misses a
  platform-binary daemon; the tree and cwd rules still apply. The env unit
  test spawns the test binary itself.
- **The first reap tests could not fail for the stubborn child** (review S2).
  Right after an asynchronous kill, that child is still ALIVE rather than a
  zombie, so a zombie count is empty. Now the test polls until the pids are
  out of `ps`.
- **The S4 test can only go red on Linux.** On macOS it passed with the fix
  mutated out. The likely reason (XNU's exit path, not measured separately):
  macOS revokes a pty for every holder when its session leader exits, while
  Linux only sends SIGHUP to the foreground group for a pty. Red and green
  were shown on the Debian VM.
- **zsh probes:** `$T` does not word-split (use a function), `for v in $vars`
  does not split, and keys sent to a fresh pane before its shell is up are
  lost (check the screen before typing).
- **`open` launches the default agent even in a place made with `--ai none`.**
  A scratch Claude started this way for about a minute, under a scratch HOME,
  without `DISABLE_AUTOUPDATER`. The real `~/.local/bin/claude` was checked
  afterwards and was untouched.
- **The Debian VM's clock is about 5 hours behind after a resume.**
  `git archive | tar x` then writes future mtimes; touch the tree rather than
  change the VM's clock.

## Verification

- Red first, by mutation, for every new test, each restored by copying back,
  `touch`, and a re-run:
  - reap: `reap`'s wait loop deleted gives a zombie in both tests;
  - leftovers units, one mutation per rule: M1, M2, M3 and the server pid;
  - the close.bats remedy, kill-leftovers and `(main)` tests;
  - the slots bats tests;
  - the skill rule.
- The `run … | less` case, driven in a private `tmux -L`:
  - mutated: `[1]+ Stopped`, exit 149;
  - fixed: `less` quits on `q`, exit 0.
- A real-tmux scratch run, isolated HOME/XDG/TMUX_TMPDIR:
  - `close` named a fork+setsid daemon (ppid 1, cwd /tmp) "from a pane";
  - `rm` named its own daemon only.
- On the Debian VM (aarch64, kernel 6.12), cargo tests only, build dir removed:
  - S4: red, then green;
  - leftovers, procinfo and slots: 36 passed.
- Gates on the merge with main, through `worktrees run --slot gate`:
  - `cargo check --workspace --all-targets` clean;
  - `make test` 632/632;
  - core 1499;
  - tsc ok;
  - 120/120 `*-check.mjs`.
- Earlier full runs on the branch: cli 610+35, api 425+21, app lib 96, lint
  clean, `cargo check -p app` ok.

## Follow-ups

In ROADMAP ("Leftovers and orphans: what is not proved").

## Proposed AGENTS.md notes (not committed; David decides)

1. Every pty child goes through `term::reap`: portable-pty's kill never reaps,
   and a reader must drain until the child is reaped (`PtyReader`).
2. tmux pane ids restart at `%0` when a server restarts on the same socket, so
   key anything on socket AND server pid.
3. macOS 27 hides `KERN_PROCARGS2`/`ps e` for Apple platform binaries. An
   environment test spawns the test binary itself.
4. The bats suite shims `ps`: a real process-table read is `/bin/ps`.
5. `open` launches the default agent even in a place created with `--ai none`.
   A scratch drive that opens a place runs a real Claude.
6. A test about pty lifetime can only go red on Linux, probably because macOS
   revokes the pty for every holder when its session leader exits. Run it on
   the Debian VM, with (main)'s OK.
