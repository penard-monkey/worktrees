# Dev-build isolation: a test build can never act as the real app

- **Date:** 2026-12-03 to 2026-12-06
- **Place:** `fix-dev-build-isolation` (a lane briefed by `(main)`)
- **Branch:** `fix/dev-build-isolation`
- **PR:** [#758](https://github.com/penard-monkey/worktrees/pull/758), squash `1da534a3`
- **Release:** none yet (CHANGELOG `[Unreleased]` → Fixed)
- **Planning files:** `planning.tar.gz` (progress.md only; the brief stays in the place)

## Why

On 2026-12-03 a stale debug build (`target/debug/app`, opened by hand) started
with the real identifier and no `$TMUX`/`TMUX_TMPDIR`, so it used the default
tmux server, the user's own. It looked like a stray sandbox; closing its
sessions closed every lane's real session and tmux shut down.

## What shipped

- **`app/src-tauri/src/devguard.rs` (new).** `run()` (`lib.rs`) decides
  before the Builder exists, so before any engine or tmux. Only
  `generate_context!`, `IDENT.set` and `host::boot` come first.
  - **Installed release bundle:** runs as always, no marker. It is decided by
    what the process can see: macOS `<x>.app/Contents/MacOS/<exe>`, on the path
    as written OR resolved; Linux `/usr/bin/worktrees-app`, or
    `$APPDIR/usr/bin/worktrees-app` with both paths resolved. A debug build
    never counts.
  - **Any other build:** refuses when it would use the real identifier, an
    inherited `$TMUX` (any server), or a `TMUX_TMPDIR` that is unset or is
    `/tmp` however it is spelled (judged by the resolved directory, not the
    socket).
  - **The refusal:** a native dialog from a window-less Tauri app
    (`refuse()`: config windows cleared, dialog plugin, exit 2) and an
    `app.log` line. Both name `sandbox.sh --app` and the override
    `WORKTREES_DEV_ALLOW_REAL=1`.
  - **Facts:** `Facts::from_env` is the testable seam `Facts::current` goes
    through.
- **DEV marker** (`app/src/devmarker.ts`, mounted by `src/main.tsx`,
  `src/pane/main.tsx`, `companion/main.tsx`; shim command `dev_build`, also in
  `ipc.ts` `SHIM_COMMANDS` and the mock):
  - a fixed, `pointer-events:none` frame in `--warn` (`--danger` under the
    override);
  - a pill naming version, identifier and tmux socket; a click moves it
    between top and bottom;
  - the main window's title says DEV.
- **`app/scripts/sandbox.sh`:**
  - unsets `TMUX` and sets `TMUX_TMPDIR=/tmp/wt-sbx-<uid>/<slug>`, its own
    server, in CLI and `--app` modes;
  - prints the `env -u TMUX tmux -S … ls` line;
  - `--clean` touches only that server;
  - an empty slug is `branch`.
- **`make dev-app`** runs `sandbox.sh --app`. The corepack reasoning moved to
  `install-app`'s comment.
- **`app/scripts/devguard-check.mjs` (new)** holds:
  - the order in `run()`, and that `host::boot` makes no tmux or engine call;
  - that every tmux sandbox.sh runs names `$SOCK`;
  - that outside `--clean`, the environment is the sandbox's before anything
    can reach tmux;
  - the socket length (67 bytes worst case);
  - an empty-slug `--clean` run for real in a scratch repo;
  - `dev-app` going through the sandbox;
  - the marker under a DOM stub.
- **Docs:** AGENTS.md's sandbox-drive note (wording approved by David), the
  README dev-app note, and the CHANGELOG entry.

## Decisions

- **"Installed" is judged from the path, not `debug_assertions` alone.** An
  unbundled `target/release/app` carries the same hazard as a debug build.
- **Any inherited `$TMUX` refuses.** The first cut refused only the default
  socket. Review found that a pane of a `-L work` server or a user-level
  `TMUX_TMPDIR` would pass, and be the incident again.
- **Paths are resolved, with one exception.** Linux `current_exe()` is
  `/proc/self/exe` (links resolved) while `$APPDIR` is as written, so an
  unresolved compare would refuse an installed AppImage under a linked
  `/tmp`. On macOS resolving alone then refused a `worktrees.app` that is a
  link to a plain folder, which is why macOS accepts either spelling.
- **One override, `WORKTREES_DEV_ALLOW_REAL=1`.** The marker shouts
  "AS THE REAL APP" and the log line is a warn.
- **David, 2026-12-06:** the CLI-mode sandbox unsets `TMUX` too; the pill's
  bottom-centre position is fine.

## Dead ends / gotchas

- **engine-route-check parses handler names literally.** Registering
  `devguard::dev_build` failed it; the command is a wrapper fn in lib.rs.
- **Tauri builds config windows in its own `setup()`, before the user's.** A
  refusal dialog without a page needs `context.config_mut().app.windows.clear()`.
- **Driving the VM:**
  - `osascript … tell application "Terminal" to do script` hung on an
    Automation consent prompt; `open -a Terminal` plus typed keys worked.
  - ⌘Q did not reach an app behind the local-network prompt; kill by pid.
- **zsh:** an unquoted `=name` tmux target over ssh is a command lookup.
  Quote it.
- **Review found what the first test set passed with the feature broken:**
  - the `runs.length >= 2` condition was satisfied by the two `--clean` lines;
  - nothing pinned what precedes `decide(`;
  - `Facts::current` was untested.

  Each replacement assertion was shown red by a mutation.

## Verification

- **VM `macOS-guest`** (snapshot `pre-dev-build-isolation` kept; screenshots
  in `~/.cache/worktrees/worktrees/dev-build-isolation/shots/`):
  - **(a)** the unbundled release refused, with dialog and log line; the real
    sessions were intact.
  - **(b)** the override started with frame, pill and DEV title.
  - **(c)** the real `sandbox.sh --app`, launched with `TMUX` on the real
    server, used only its private server; `--clean` spared a decoy `sbx-`
    session on the real one.
  - **(d)** the `make install-app` bundle started unmarked, via
    LaunchServices and via a direct `Contents/MacOS/app` spawn.
- **Gates at 53384d8e:**

  | Gate | Result |
  |---|---|
  | bats | 621/621 |
  | lint | ok |
  | core | 1483 |
  | cli | 645 |
  | api | 443 |
  | app --lib | 81 |
  | tsc, cargo check | ok |
  | frontend checks | 115/115 |

- **Review fixes (23dee8a7, 3abbc6d3):** app --lib 87/0, cargo check, lint,
  frontend checks 115/115.
- **Not run:** a real Linux AppImage or .deb. The Linux rule is unit-tested
  only.

## Follow-ups

In ROADMAP: the Linux release launch (before the next tag) and the deferred
review items.
