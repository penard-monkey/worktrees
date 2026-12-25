---
title: "Riverpup 1.0 standalone, and riverpup migrate"
---

# Riverpup 1.0 standalone, and `riverpup migrate`

> **Superseded, 2026-12-24.** Riverpup updates Worktrees in place
> ([ADR 0005](../adr/0005-riverpup-updates-worktrees-in-place.html),
> [the design](riverpup-in-place.html)). There is no `riverpup migrate` and no
> `riverpup-latest.json`. Still in force: the names in D1, D2, D7, D9, D14 and
> D20, and §7 on the crates. The rest is the record of what was built first.

**Plan and record, 2026-12-17. Built on `feat/riverpup-standalone`, on
`feat/riverpup-internal-rename` (917ef8dd), for 1.0.0.** This replaces the
in-place upgrade that [Riverpup's internal rename](riverpup-internal-rename.md)
built. That plan renamed what programs rely on and moved a Worktrees install
into Riverpup's names on first start. The owner reviewed its results and
decided otherwise: Riverpup is a separate app, and a migration tool copies a
Worktrees install into it. The internal-rename plan's inventory (§3 there)
still describes each name; this plan says what changed and why.

## 1. The decision

**Riverpup is completely independent of Worktrees** (D4, the owner's comment,
2026-12-17). No in-app update turns `worktrees.app` into Riverpup. A
migration tool moves a Worktrees install to Riverpup, and the user then
deletes the Worktrees app. The owner calls it "a basic migration tool for
ourselves to migrate our configs/projects/etc to Riverpup".

So:

1. **Riverpup uses its own folders from its first start.** It never reads,
   moves or links a Worktrees folder, except inside `riverpup migrate`, which
   only reads them.
2. **The migration copies; it never moves.** Worktrees keeps every file and
   keeps working until the user deletes it.
3. **Another tool's config is written only through that tool.** Claude's
   entries go through `claude mcp`, Codex's through `codex mcp`, pi's through
   `pi mcp`. Nothing writes `~/.claude.json`, `~/.codex/config.toml`, a
   permission rule or a shell profile.
4. **One engine per tmux server.** Two serves would both wake and drive the
   same sessions.
5. **Wire and crypto names never change** (D9). A paired device keeps working
   because the migration copies the server identity it pinned.

## 2. Decisions, with their sources

| # | Decision | Source | Built |
|---|---|---|---|
| D1 | The bundle identifier is `com.riverpup.desktop`. It replaces `com.riverpup.app` (2026-12-23), whose `.app` ending made macOS Finder draw the app's folder and its log folder as applications. After 1.0.0 ships, changing it breaks upgrade paths. | the owner's decision, 2026-12-24 | yes, one definition per build system (§6) |
| D2 | `Riverpup.app`, .deb `riverpup`, GUI `riverpup-app`, `Riverpup.AppImage` | the internal-rename review, unchanged | yes |
| D3 | **No `worktrees` command.** No link, no alias; install.sh and `make install` write `riverpup` only, and uninstall leaves a Worktrees `worktrees` alone. | the owner's comment, 2026-12-17 (vetoed) | yes |
| — | **The help never names `worktrees` as an old name** ("unnecessary and should be removed") | the owner's comment, 2026-12-17 | yes; `test/misc.bats` asserts it |
| D4 | **Standalone**, with `riverpup migrate` | the owner's comment, 2026-12-17 | yes |
| D5 | Riverpup's MCP server is `riverpup`. Replacing a `worktrees` entry is the migration's, through each harness's CLI; `mcp__worktrees__*` rules are named, never edited. | the owner's comment, 2026-12-17 | yes |
| D6 | The data and state folders are Riverpup's own too; the migration copies what Riverpup needs (§4) | the owner's comment, 2026-12-17 (investigate, then build) | yes |
| D7 | `WORKTREES_*` variables are read beside `RIVERPUP_*` until 1.10.0, then not at all. The migration finds them by file and line; it does not edit a shell profile. | the owner's comment, 2026-12-17 | yes (report only) |
| D8 | The crates keep their names in this pass; the cost is measured (§7) | the owner's comment, 2026-12-17 ("maybe for 1.0") | not renamed |
| D9 | Wire and pairing names never change | the internal-rename review, unchanged | — |
| D10 | Renaming the repository is the owner's act, after 1.0.0 | unchanged | — |
| D11, D13 | Skill, plugin and engine-label names, and the 231 printed `worktrees <cmd>` messages: the follow-up text PR | unchanged | no |
| D12 | Listing the den names: after 1.0 | unchanged | no |
| D14 | `--version` prints `riverpup <ver>` | unchanged | yes |
| D15 | Release assets only under the new names | unchanged | yes |
| D16 | **No `/usr/bin/worktrees-app` wrapper** in the .deb, and no `Conflicts`/`Replaces: worktrees`: Riverpup's package leaves Worktrees' alone | the owner's comment, 2026-12-17 (no known Linux users) | yes |
| D17 | **The staging agent's launchd label is `com.riverpup.desktop.staging`.** `staging.sh watch`/`unwatch` boot out the old label's job; `riverpup migrate --apply` unloads and disables it on a developer machine. | the owner's comment, 2026-12-17 | yes |
| D18 | The after-update offer for the MCP rename is **moot**: there is no update from Worktrees, `riverpup migrate` names the rules, and a user who does not migrate gets Riverpup's ordinary "connect tools" offer, which adds `riverpup` beside `worktrees` | this plan | nothing to build |
| D19 | A hand-extended Codex, pi or Claude entry is **left alone and named**, with its extra settings (`env.TOKEN`, `timeout`, …) | the owner's comment, 2026-12-17 | yes |
| D20 | **The CHANGELOG carries Worktrees' releases forward** into Riverpup 1.0: every section back to 0.1.0 stays as written, and the file's header says that releases before 1.0.0 shipped as Worktrees. The line is in the header, not above `## [0.62.0]`: the app's "What's new" and `release.yml`'s notes take everything between two version headings, so there it would read as the end of 1.0.0's notes (shown with the app's own parser on a simulated 1.0.0 cut). | the owner's decision, 2026-12-17: "carrying the changelog forward from worktrees into the 1.0 riverpup release for historical context" | yes |

## 3. What was removed

The in-place upgrade (internal-rename §1.4, §3.4) is gone:

- the folder moves and the links left at the old paths (`dirmove`, the
  config, cache and app-config adoption, `hostenv::adopt_legacy_config_dir`);
- the one-time "folder moved" notice at a terminal;
- doctor's old-folder check, which is now one line: "a Worktrees install is
  here (…). Riverpup does not use it: `riverpup migrate` shows what it would
  copy into Riverpup, and `riverpup migrate --apply` copies it";
- the app's click-to-rename MCP step and its `renamed` state;
- the `worktrees` link, the CLI's fallback to `worktrees-<triple>` assets, and
  install.sh's removal of an old `worktrees.app`;
- the .deb's `worktrees-app` wrapper and its `Conflicts`/`Replaces`.

`test/rename.bats` seeds all four Worktrees folders under a real-looking
HOME, runs the CLI, the MCP server and serve, and checks every path and byte
of them unchanged, with no link made.

## 4. What a Worktrees install holds (D6)

From the code at 0.62.0 and this branch:

| Folder | Holds | Expires on its own? | `migrate` |
|---|---|---|---|
| `~/.config/worktrees` | `config.toml`, the registry `projects.json`, `workspaces.json`, `profiles.json`, `skills.json`, `planning.json`, `agent-guidance.json`, `guidance/`, `sync-hubs.json`, `pi-models.json`, `project-requests.json` | no | copied, but not the `*.lock` files; a copied profile forgets Worktrees' keychain item |
| `~/.cache/worktrees` | `serve.log`, `inbox/`, usage caches, `plan-hook/`, `update-cli-*`; **and the plans auto-clean kept**, `<project>/<slug>/planning-<stamp>/` | everything but the kept plans | only the kept plans |
| `~/.local/share/worktrees` | `profiles/<id>/` (each profile's `CLAUDE_CONFIG_DIR`), `skills/`, `ideas/`, `workspaces/` (chats, memory); `agent/` and `pi/` (plugins written again at each launch) | `agent/`, `pi/` | profiles, skills, ideas, workspaces |
| `~/.local/state/worktrees` | `init-hints/` (dismissed hints); `pending/` (24 h), `lane-finish/` (7 d), `slots/`, `launch.lock`, `kimi-opener/`, `codex-instructions.json` | all but `init-hints/` | `init-hints/` |
| the app folder (`net.casadelvalle.worktrees`) | `server-identity.*`, `devices.json`, `audit.jsonl*`, `serve-remote.json` (the port), `remote-hosts.json`, `remote-keys/`, `shares.json`, `push-devices.json`, `host-policy.json`, `ui-state.json`, `window-state.json`, `shell-cwds.json`, `term-history/`, …; `serve.json`, `viewer/`, an old `projects.json` | `serve.json`, `viewer/` | everything but `serve.json`, `viewer/`, the old `projects.json` and locks |

Four findings shaped the copy:

- **A paired device pins only the server's key** (SHA-256 of its SPKI) and
  keeps the address and port. Copying `server-identity.*`, `devices.json` and
  `serve-remote.json` keeps every pairing: the check below has a device paired
  with Worktrees reach Riverpup's serve with nothing re-paired. The files keep
  their 0600 mode, or serve refuses them.
- **A profile's Claude login is a keychain item named after the profile's
  folder** (`Claude Code-credentials-<hash of the path>`). The copy lives at a
  new path, so its login is new: the report says to sign in again per
  profile, the copied `profiles.json` drops `keychain_service`, and the delete
  list names Worktrees' keychain items with the `security` line that removes
  each.
- **Workspace chats and idea conversations are Claude sessions whose cwd is
  under the data folder,** and Claude keys transcripts by absolute cwd. Their
  files are copied; their Claude conversations start fresh. The report says
  so.
- **The registry and the config can name a Worktrees path** (a project's
  `imported` map keys, a profile's skills links). Links into a Worktrees
  folder are pointed at Riverpup's; a file that names one is listed.

WebKit storage (`~/Library/WebKit/<identifier>`) and the app log are not
copied: the app keeps its settings in `ui-state.json`, which is.

## 5. `riverpup migrate`

```
riverpup migrate [--apply] [--overwrite] [--json]
```

- **Without `--apply`, a dry run.** It says what it would copy, update and
  keep, what it would change in each harness, and the rest of the report. It
  writes nothing (`test/migrate.bats` compares the whole HOME).
- **`--apply` copies** (§4) with the source's mode, through
  `fsx::write_atomic`, refusing a link on the way to any target. It writes
  `migrated-from-worktrees.json` in Riverpup's config folder: a hash of each
  file as copied. **A second run** copies what Worktrees changed since, when
  Riverpup's copy is still as copied (`updated`); a Riverpup file that
  differs is kept and named (`--overwrite` takes Worktrees'). That is no
  failure when an earlier run copied the file and Riverpup changed it since
  (its logs always do); it exits 1 when the file was never copied, because
  someone has to choose, and for a refused or failed one. A run with nothing new writes no byte and
  calls no harness. **The audit log is the exception to `--overwrite`**: once
  Riverpup has written its own `audit.jsonl`, no file of Worktrees' log
  replaces or joins it, because it is the only record of what Riverpup did and
  its files are one hash chain. Paired devices copied beside such a log are
  ones it has no record of, so serve turns them off at its next start and the
  report says to turn them on again.
- **The MCP entries** (D5, D19). For each of Claude (user scope), Codex and
  pi: a `worktrees` entry that runs `worktrees mcp` is replaced by adding
  `riverpup` through the harness's `mcp add`, reading the config back to
  prove it, then `mcp remove worktrees` and reading it back again. An entry
  with settings of its own, or a `riverpup` entry that is not Riverpup's, is
  left alone and named. A pi entry that is switched off is left alone.
  Worktrees' sessions lose its tools, so the report prints the line that
  puts the old entry back.
- **The report**: every permission rule naming `mcp__worktrees` (`~/.claude/
  settings*.json`, each project's and lane's `.claude/settings*.json`,
  `profiles.json`, and `~/.claude.json`'s per-project `allowedTools`, read
  only), by file and JSON path; every `WORKTREES_*` variable in shell
  profiles, `environment.d` and scripts in `~/bin` and `~/.local/bin`, by
  file and line, plus the ones set in this shell (D7); the staging agent
  (D17); the logins to redo; and what is not carried over.
- **The delete list**: the `worktrees` command, the five folders, the app
  bundle, its logs and WebKit folders (or the AppImage, desktop entry, icon
  and .deb on Linux), the staging plists, and each keychain item. The
  migration deletes nothing.
- **Refusals.** `--apply` is refused while Worktrees' app or serve runs for
  this account (a process whose HOME is ours), and while Riverpup's own serve
  holds the target app folder. It refuses before writing anything.
- **What it leaves alone**: repositories (`.worktrees/`, `.worktrees.toml`,
  `.worktree.env`, `.worktrees.places.json`), shell profiles, permission
  rules, and every Worktrees file.

**Riverpup's serve beside a Worktrees serve.** Riverpup's serve refuses to
start when a Worktrees serve of this account runs on the same tmux server,
naming its pid and the socket. Each serve wakes `(main)`, auto-cleans lanes
and types into agents' panes on the sessions it sees, so two would both act.
A Worktrees serve on another tmux server, or under another HOME (a sandbox, a
test), shares nothing and is not refused. The socket is the one each
process's tmux reaches: `$TMUX`'s, else `${TMUX_TMPDIR:-/tmp}/tmux-<uid>/
default`, its folder canonicalized. Worktrees 0.62.0 does not know Riverpup,
so it does not refuse the other way round; quitting Worktrees before starting
Riverpup is the user's half, and the migration says so.

## 6. The identifier (D1)

It is defined once per build system:

| Build system | Definition |
|---|---|
| Rust | `worktrees_api::hostenv::APP_IDENT` (`crates/worktrees-api/src/hostenv.rs`); the app's tests and serve's use it |
| Tauri | `identifier` in `app/src-tauri/tauri.conf.json`; a test asserts it equals `APP_IDENT` |
| The frontend's mock | `MOCK_IDENT` in `app/src/mock/install.ts` |
| vmlab | `APP_IDENT` in `scripts/vmlab/vm.py`, `IDENT` in `scripts/vmlab/vm-install.sh` |

Text that names it for a reader: the serve help (`serve/mod.rs`),
`scripts/vmlab/README.md`, `docs/ai-profiles-manual-checks.md`,
`docs/pane-windows-manual-checks.md`, this file and the CHANGELOG.
`scripts/vmlab/vm-install-release.sh` names both identifiers, picking by the
release it installs. Two checks name the folder they look in: a fixture in
`wtmigrate.rs`'s tests and `scripts/riverpup-migrate-check.sh`. The sandbox's `com.riverpup.desktop.sbx` is
derived for development only.

## 7. The crates (D8)

A rename is measured, not built. 411 files and 3,179 lines name a crate.

- **Folder only** (`crates/worktrees-core` → `crates/riverpup-core`, package
  names kept): `Cargo.lock` unchanged; 4 root manifest lines and 214 path
  lines in 70 files, 98 of them in 46 check scripts, 68 `include_str!` test
  sites, 2 `CARGO_MANIFEST_DIR` joins, and 25 allowlist rows; 463 doc lines.
- **Package names too**: 16 more manifest lines, 12 lock lines and about
  2,000 code lines (`worktrees_core::` and the like) in 135 files; `-p` in
  `ci.yml` (6), `release.yml` (4), the Makefile (2) and scripts (6); and
  install.sh's build-from-source path for older tags.
- **The iOS repository** depends by git on `worktrees-remote` and
  `worktrees-core`. A package rename is a two-line `package =` change there; a
  folder rename breaks its three fixture reads under `vendor/…/crates/
  worktrees-core/tests/fixtures` and its two pin guards.
- **Two silent traps.** A `sed` would also rewrite the TLS exporter label
  `EXPORTER-worktrees-remote-v1` and its tests: green CI, every paired device
  broken (D9). And the boundary checks' needles (`api-boundary-check.mjs`,
  `engine-route-check.mjs`) would stop matching and pass on nothing.
- **Overlap**: a folder rename moves 65 of #816's files and 81 of this
  branch's.

**Recommendation:** not in 1.0. If ever, folder and package in one PR after
#816 and this branch merge, with the exporter literal excluded and asserted
by a test, the check scripts' needles updated, and the iOS repository's
lines changed the same day.

## 8. The old app's updater

What an installed Worktrees 0.62.0 does once a 1.0.0 is published, traced in
its code:

- Its "Update app" asks `releases/latest` for the newest tag (at start and
  hourly) and offers one "Update to 1.0.0" button, because 1.0.0 > 0.62.0.
- The button downloads `releases/download/<tag>/latest.json`, a URL built in
  its code (its tauri.conf endpoint is not used), and looks up
  `darwin-aarch64`, `linux-x86_64` and so on. **Unchanged, Riverpup's release
  carried exactly those keys, signed with the same updater key: 0.62.0 would
  have installed Riverpup's bundle into `/Applications/worktrees.app`.**
- Then its CLI step runs the tag's `install.sh` with `WORKTREES_INSTALL_*`,
  and checks that `worktrees --version` now says the tag.
- "Install another version" lists every release that carries a
  `latest.json`.

What this branch changes, by names only:

1. **Riverpup's updater manifest is `riverpup-latest.json`**
   (`ops::UPDATER_MANIFEST`), and a release carries no `latest.json`:
   `release.yml` refuses one, and `publish.yml` uploads `dist/riverpup-*`.
   0.62.0's download then fails ("Nothing changed") and installs nothing, and
   its version list does not offer Riverpup. Riverpup's own app and CLI read
   the new name.
2. **install.sh refuses a Worktrees update**: run with `WORKTREES_INSTALL_*`
   and no `RIVERPUP_INSTALL_*`, it prints that Riverpup is a new app, how to
   install it and `riverpup migrate`, and exits 1; asked for a `v0.*` tag it
   says that is a Worktrees release. That is the one place 0.62.0 shows text
   from a release, if a later change ever lets its download succeed.

What stays wrong: 0.62.0 keeps offering "Update to 1.0.0" and the button
fails each time with a download error. **Proposed, for the owner:** a last
Worktrees release, 0.63.0, published before 1.0.0, whose update check and
"What's new" say that Worktrees is finished, point at Riverpup and
`riverpup migrate`, and stop offering 1.x. It helps only users who install
it while it is the newest release. Without it, the release notes of 1.0.0
are the only words a 0.62.0 user sees.

## 9. The migration check

`make migrate-check` (`scripts/riverpup-migrate-check.sh`) has a real
Worktrees build (`OLD_BIN`, by default the `worktrees` on PATH when it reports
0.x) make an install in a throwaway HOME, with its own tmux server: a
registered project with a lane; its MCP server in Claude and Codex, through
fake `claude` and `codex` programs that edit their files under that HOME and
record their argv; a permission rule naming `mcp__worktrees__place_status`; a
serve with remote access on this machine's private LAN address; and a device
paired with it through the real pairing flow. Riverpup is installed beside
it, `riverpup` only, and the check walks §5: the dry run, the refusals beside
a running Worktrees serve, `--apply`, a second `--apply`, Riverpup's serve
and the paired device, then Worktrees again.

Results are in §10.

## 10. Results

Run on macOS 27.2 (arm64), 2026-12-17, with `OLD_BIN` = worktrees 0.62.0 (the
last release) and this branch's release build. **47 checks, 47 passed.**

| Step | What happened |
|---|---|
| Riverpup's first commands (`projects ls`, `doctor`) | Riverpup's registry was its own (the Worktrees project not in it); `doctor` named the Worktrees install and `riverpup migrate`. No Worktrees file changed. |
| The dry run | Named the Claude and Codex servers it would replace, the permission rule by file and JSON path, and `~/.zshrc:1 WORKTREES_PREFIX`. No file in HOME changed, and neither `claude` nor `codex` was called. |
| Beside a running Worktrees serve | `--apply` refused, naming the serve's pid; `riverpup serve` refused, naming it and the tmux socket. |
| `--apply` | Riverpup listed the project. `server-identity.key`, `server-identity.discovery`, `devices.json`, `serve-remote.json` and `remote-hosts.json` were byte-identical copies. `claude mcp add -s user riverpup -- ~/.local/bin/riverpup mcp --mutations`, then `claude mcp remove worktrees -s user`; Codex the same through `codex mcp`. `~/.claude/settings.json` was unchanged. The report printed each restore line and the delete list. |
| A second `--apply` | No file changed and no harness was called. |
| Riverpup's serve | Started in its own app folder on the copied identity, and the device paired with Worktrees reached it (`remote call <host> list_workspace`) over the pin it kept. |
| Worktrees, after | Every path under its five folders and its CLI was byte for byte as before `--apply` (contents, modes, links, mtimes). It listed the project, its serve started, and its paired device reached it. |

Shown red: with a `riverpup` that leaves one file in `~/.config/worktrees`
(the old branch's hazard), 5 checks fail: the three tree comparisons, the dry
run's, and the Claude entry's path.

`test/migrate.bats` (8 tests) covers the same rules with fake `claude`,
`codex`, `pi` and `launchctl` programs, including pi, a hand-extended entry,
a Riverpup file kept as a conflict, and the staging agent.

**Not measured:**

- **Linux.** It needs a Linux build of 0.62.0 and a Linux machine or
  container. The tool and the check pick the app folder by OS, and the
  process check reads `/proc/<pid>/environ` there.
- **The desktop app:** WebKit storage, the app's own first start, the
  installed 0.62.0 app's updater against a published release (traced in its
  code, §8, not run), and the .deb beside a Worktrees package.
- **A real Claude, Codex or pi**: the fakes edit the same files the same way
  the internal-rename check measured for `mcp add`/`remove`.

## 11. Open questions

- **D1**, the bundle identifier: the owner's.
- **The repository-level names** `.worktrees/`, `.worktrees.toml`,
  `.worktree.env` (and `.worktrees.places.json`, `.worktrees-attachments/`,
  the git common dir's `worktrees-messages/`). Not built. Outside
  `docs/sessions` and the CHANGELOG: `.worktrees/` is on 1,072 lines in 259
  files (76 Rust files name one of the three), `.worktrees.toml` on 281 lines
  in 70 files, `.worktree.env` on 89 lines in 20, `.worktrees.places.json` on
  132 in 55, `.worktrees-attachments` on 112 in 39. Renaming `.worktrees/`
  also means moving every live worktree: `git worktree move` per lane, which
  refuses a lane with a submodule checked out, rewrites git's links, and
  leaves each tmux session's panes and every running agent in the old path;
  and a committed `.worktrees.toml` is the repository's file, which Riverpup
  never rewrites. A later Riverpup could read both spellings of the config
  file and create new lanes under a new folder while old ones stay, which
  costs little and moves nothing.
- **D7**, editing shell profiles: proposed as `riverpup migrate
  --rename-variables`, which would rewrite only lines it reported, one
  `export WORKTREES_X=` to `export RIVERPUP_X=`, after a backup beside each
  file and with the diff printed. Not built.
- **D8**, the crates (§7).
- **The old app's updater** (§8): whether to publish a last Worktrees 0.63.0.
