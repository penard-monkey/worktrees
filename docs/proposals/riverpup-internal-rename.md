---
title: "Riverpup's internal rename"
---

# Riverpup's internal rename

> **Superseded in part, 2026-12-17.** The owner decided that Riverpup is a
> separate app (D4): no folder moves, no `worktrees` link, and a migration
> tool instead of an in-place upgrade. See
> [Riverpup 1.0 standalone, and riverpup migrate](riverpup-standalone.md).
> The inventory below still describes each name, except the bundle
> identifier: since 2026-12-24 it is `com.riverpup.desktop` (that document's D1),
> and `net.casadelvalle.riverpup` below is the record of what was built first.

**Plan and record, 2026-12-16. Built on `feat/riverpup-internal-rename`, on
top of the rebrand (#816). Intended for 1.0.0.** #816 renames what a person
sees. This plan covers the rest: the names that programs, files and other
tools rely on. Those are the bundle identifier, the CLI, the MCP server, the
config and cache folders, and the environment. For each one it says who
depends on the name, how an existing install migrates, and what a downgrade
loses. §5 lists the commits, §7 the migration test's results, and §4 the
decisions that are the owner's.

The owner's ask, 2026-12-16: "we will need to also change the internal naming
conventions of the application (bundle id, mcp, etc)."

## 1. Rules this plan follows

1. **Users pay for one break, not two.** The names change once, in the
   release that renames the CLI, and each old name keeps working.
2. **Accept before you advertise.** A new name is accepted before it is the
   one listed. At the switch the old name is still accepted, unlisted.
3. **Old names last at least six months and until the next major version.**
   For 1.x, "the next major" is 2.0.
4. **A folder is moved, and a link is left where it was.** The new build
   renames `…/worktrees` to `…/riverpup` and puts a symbolic link at the old
   path. An older build, an old CLI still running in a lane and a live serve
   then all keep using the same files through that link. This avoids two
   diverging copies. It also lets a downgrade keep everything, because the old
   build follows the link. Copying would lose one of the two.
5. **A committed file is never rewritten.** The rules markers that
   `rules apply` writes into repositories keep their spelling (§3.5).
6. **Another tool's config is written only through that tool.** Claude's
   registration goes through `claude mcp add|remove`, Codex's through
   `codex mcp add|remove`, and pi's through `pi mcp add|remove`. We never edit
   `~/.claude.json`, `~/.codex/config.toml` or anyone's permission rules.
7. **Wire and crypto names are protocol.** None changes without a written
   `PROTO` plan that the owner has passed (§3.7).
8. **The words are settled in
   [ADR 0004](../adr/0004-lanes-replace-dens.html).** A lane is a worktree plus
   its tmux session, a worker is the agent a brief starts there, and a nest is
   a lane a worker made. #816 first said "den", so this branch added the `den` names to the MCP
   server only as hidden aliases (§3.6). The CLI's help says `riverpup`; the
   rest of the printed text is a follow-up (§5).

Counts below are `git grep -n` lines outside `docs/sessions`,
`docs/proposals` and past CHANGELOG sections, taken at `d3602bd7`.

## 2. What moves, in one table

| Surface | Before | Now | Migration | Built |
|---|---|---|---|---|
| Bundle identifier | `net.casadelvalle.worktrees` | `net.casadelvalle.riverpup` (D1) | The config dir is renamed and linked on first start (§3.1) | yes |
| `productName` | `worktrees` | `Riverpup` | Fresh installs get `Riverpup.app`; an in-app update keeps the old folder (D4) | yes |
| Linux package / GUI | `worktrees` / `/usr/bin/worktrees-app` | `riverpup` / `/usr/bin/riverpup-app` | The .deb has `Conflicts`/`Replaces: worktrees`, and ships `/usr/bin/worktrees-app` as a wrapper that runs `riverpup-app` (§3.1) | yes |
| Bundle's CLI sidecar | `Contents/MacOS/worktrees`, `/usr/lib/worktrees/worktrees` | `Contents/MacOS/riverpup`, `/usr/lib/Riverpup/riverpup` | Private to the bundle; moves with it | yes |
| CLI binary | `worktrees` | `riverpup`, with `worktrees` kept as a link (D3) | install.sh and `make install` write both | yes |
| CLI help | `worktrees <cmd>` | `riverpup <cmd>`, naming `worktrees` as the old name | — | yes |
| Release assets | `worktrees-<triple>`, `worktrees-app-<triple>.*` | `riverpup-<triple>`, `riverpup-app-<triple>.*` (D15) | install.sh tries the new name first and the old one for older tags | yes |
| MCP server name | `worktrees` → `mcp__worktrees__*` | `riverpup` → `mcp__riverpup__*` (D5) | Re-registered through each harness's own CLI on the user's click; both names count as ours (§3.3) | yes |
| MCP den aliases | — | `list_dens`, `den_status`, `open_den`, `adopt_den`, `create_den`, `remove_den`, and `den` for `place` | Hidden: accepted, never listed | yes |
| User config dir | `~/.config/worktrees` | `~/.config/riverpup` | Renamed and linked | yes |
| Cache dir | `~/.cache/worktrees` (serve.log, inbox, …) | `~/.cache/riverpup` | Renamed and linked | yes |
| Data and state dirs | `$XDG_DATA_HOME/worktrees`, `$XDG_STATE_HOME/worktrees` | **unchanged** (D6) | — | — |
| Environment | `WORKTREES_*` (56 names) | `RIVERPUP_*` | Read as `RIVERPUP_X`, then `WORKTREES_X`; written under the new name (§3.4) | yes |
| Printed messages | `worktrees <cmd>` in 231 strings | `riverpup <cmd>` | Follow-up PR (§5) | no |
| Skill and plugin names | `worktrees:worktrees`, `worktrees-planning`, `worktrees-prompts` | `riverpup:*` | Follow-up PR (D11) | no |
| Engine labels | `[worktrees: …]` wake and `send` lines | `[riverpup: …]` | Follow-up PR, keeping both matchers (D11) | no |
| Crates | `worktrees-{core,cli,api,remote}` | unchanged (D8) | — | — |
| Wire names | `EXPORTER-worktrees-*`, `_worktrees._tcp`, `worktrees-pair:v1`, … | **never** (D9) | — | — |
| MCP resource URIs | `worktrees://…` | unchanged | A client may hold one | — |
| Repository | `penard-monkey/worktrees` | the owner's act (D10) | GitHub redirects | — |
| tmux sessions | `<repo basename>-<slug>` | unchanged | The name never contained "worktrees" | — |
| `wt-` short names | `/tmp/wt-cx-*`, `wt-<id>.local`, `wt.` keys | unchanged | Neutral already | — |
| Git's words | `.worktrees/`, `.worktrees.toml`, `.worktree.env`, `WORKTREE_SLOT`, `WORKTREE_COMPOSE` | **never** | — | — |

## 3. The inventory, by surface

### 3.1 The app: identifier, product name, packages

| Name | Refs | Who depends on it |
|---|---|---|
| `net.casadelvalle.worktrees` (`tauri.conf.json` `identifier`, `hostenv::APP_IDENT`) | 43 lines, 23 files | The app's config dir, its log dir, WebKit storage, macOS privacy (TCC) and notification grants, `devguard`, `sandbox.sh` (`…riverpup.sbx` now), `RIVERPUP_RESPONSIBLE_APP`, the vmlab scripts |
| `productName: worktrees` | `worktrees.app`: 62 lines, 19 files | The .app folder of a fresh install, `CFBundleName`, the .deb `Package:` field (kebab case of `productName`, measured in tauri-bundler's `debian.rs`), the AppImage file `<productName>_<ver>_<arch>.AppImage`, `make install-app`, install.sh |
| `mainBinaryName: worktrees-app` (Linux) | 47 lines, 14 files | `/usr/bin/worktrees-app` from a .deb, install.sh's `StartupWMClass` and `pgrep` |
| Sidecar CLI `MacOS/worktrees`, `usr/lib/worktrees/worktrees` | 41 lines, 22 files | `engine.rs` (starts serve with it), `profile::is_bundled_cli`, `sidecar.sh`, release.yml's checks |
| macOS executable `Contents/MacOS/app` | — | Unchanged. tauri's restart reads `CFBundleExecutable` from the new Info.plist anyway (`tauri::process::restart_macos_app`) |

**The config dir.** Tauri's `app_config_dir()` is `<config dir>/<identifier>`.
That is `~/Library/Application Support/<id>` on macOS and
`$XDG_CONFIG_HOME/<id>` (else `~/.config/<id>`) on Linux. It holds
`ui-state.json`, `serve.json`, `devices.json`, `audit.jsonl`,
`remote-hosts.json` and `remote-keys/`, `server-identity.{key,crt,discovery}`,
`serve-remote.json`, `shares.json`, `push-devices.json`, `apns-key.json`,
`host-policy.json`, `window-state.json`, `shell-cwds.json`, the dock's
scrollback rings and the rest.

A new identifier would start every install empty: no settings, no paired
device, no remote host. So the new build renames the old dir to the new one
and links the old path to it (`hostenv::adopt_legacy_config_dir`), in every
entry point that owns the dir, before its first read: the app shim, `serve`,
serve's console clients (`serve call|remote|pair|push`) and `remote`. The dir
is moved only when it is the real app's, by name; a sandbox's or a test's
config dir is never touched. The rename takes everything with it:

- **The server identity.** A paired iPhone pins it, so it keeps connecting.
- **`devices.json`.** Its grants stay.
- **The audit log.** Its hash chain is untouched, so `audit::verify` passes.
- **`serve.json` and its lock.** The old and new paths now reach one file, so
  "one engine per config dir" still holds between an old serve and a new one.

§7 shows each of these on a real install.

Two cases are left alone. **The new dir already exists:** nothing is moved,
and the line goes to the app's log or serve.log. **The move fails:** the old
dir stays in use, and the next start tries again. A test refuses to run the
migration against the user's real home.

**The in-app update path, from tauri-plugin-updater 2.10.1's source:**

- **macOS.** `install_inner` unpacks the tarball, dropping its first path
  component, and renames the result over `extract_path`. That is the RUNNING
  bundle, two levels up from `Contents/MacOS`. So `worktrees.app` becomes a
  Riverpup bundle in the same folder. One app stays behind, never two. Its
  folder is still named `worktrees.app` (D4). tauri's restart then reads the
  new `CFBundleExecutable`.
- **Linux AppImage.** The file at `$APPIMAGE` is rewritten in place, so it
  keeps its old name, as on macOS. The desktop entry install.sh wrote names
  `StartupWMClass=worktrees-app`, and the new GUI's class is `riverpup-app`,
  so a dock may not match the running window to that entry until
  `install.sh --with-app` writes a new one. **Not measured.**
- **Linux .deb.** The updater runs `pkexec dpkg -i <new.deb>` and then
  relaunches the binary it was started from, `/usr/bin/worktrees-app`
  (`tauri::process::restart` uses the current binary's path). Two pieces
  answer that. The Riverpup .deb declares `Conflicts: worktrees` and
  `Replaces: worktrees`, so under Debian policy §7.6.2 dpkg removes the old
  package while installing the new one. And it ships `/usr/bin/worktrees-app`
  as a two-line wrapper that execs `/usr/bin/riverpup-app`, so the relaunch
  lands on the new app. Keep the wrapper through 1.x (D16). **dpkg's handling
  of the replace was not measured:** Docker was unavailable when this was
  built, and no Linux machine ran it.

**What the update sequence does.** The old app downloads the new bundle,
runs the new tag's install.sh for the CLI (with `WORKTREES_INSTALL_*`, which
the new install.sh still reads), installs the bundle and relaunches. Its
serve keeps running, owned by the app, until its idle stop. The new app's
first start moves and links the config dir, so it finds the same
`serve.json` and proves the old serve. That serve has an older version, so
the app replaces it the way it replaces any older serve: SIGTERM, then a fresh
serve from the new sidecar. The old app's check of the CLI it installed runs
`worktrees --version`, which reaches `riverpup` through the link and answers
`riverpup <ver>`; that check reads the version after the name (D14).

**What moves and what is lost.**

- **WebKit storage.** It is keyed by the identifier
  (`~/Library/WebKit/<id>`, `~/.local/share/<id>` on Linux). The new app
  loses these `localStorage` keys: the last workspace view (`wt.last.view`),
  the workspace each lane was last opened from (`wt.place.ws`), and the edit
  or preview mode per document kind (`wt.doc.mode.*`). None is a setting, so
  nothing is copied.
- **The app's log.** `app.log` starts again under `Logs/<new id>`. The old
  log stays where it is.
- **macOS privacy and notification prompts.** They are asked again: TCC keys
  on the build's identity and notifications on the bundle identifier. An
  ad-hoc signed build already re-asks privacy prompts after every update,
  because TCC keys on its cdhash (AGENTS.md).
- **The staging agent's label.** `app/scripts/staging.sh` keeps
  `net.casadelvalle.worktrees.staging`: renaming a developer's launchd label
  would orphan the agent already loaded under the old one (D17).

### 3.2 The CLI

| Name | Refs | Who depends on it |
|---|---|---|
| `[[bin]] name = "worktrees"` | `target/*/worktrees`: 30 lines, 20 files; `CARGO_BIN_EXE_worktrees`: 4 tests | `bin/worktrees` (the bats `WT_BIN`), `Makefile`, `sandbox.sh`, `server-stack.sh`, `staging.sh`, `engine.rs`'s dev lookup, release.yml |
| `~/.local/bin/worktrees` | — | **Users' scripts and habits.** Every MCP registration, hook and pane helper this program has written names it by absolute path (`profile::worktrees_bin`). The old app's update runs install.sh with `WORKTREES_INSTALL_*`. |
| Release assets `worktrees-<triple>`, `worktrees-app-<triple>.{app.tar.gz,AppImage,deb}`, `checksums.txt`, `latest.json` | 6 lines, 4 files | install.sh, `latest.json` (written by the same release) |
| `stale.rs` marker `\0WORKTREES_CLI_VERSION=` | 10 lines | A running MCP server reads the binary on disk to learn it was upgraded, and `sidecar.sh` reads the version as data. It is a binary format, not a variable, so **it stays**. |
| Printed commands (`worktrees new`, `worktrees serve`, …) | 596 lines in code; 231 of them are strings a person reads | People, docs, the skill, error text |

**Migration.**

- **The binary.** Cargo builds `riverpup`. install.sh installs it at
  `~/.local/bin/riverpup` and links `~/.local/bin/worktrees` to it, but only
  when `worktrees` is absent or is our own earlier copy. A file of someone
  else's is never replaced. `make install` and `make install-copy` do the
  same.
- **`--version`** prints `riverpup <ver>` under either name (D14).
- **Absolute paths already written.** Every MCP entry, hook and pane that
  names `…/bin/worktrees` keeps working through the link. That covers
  `claude mcp` entries, Codex's `config.toml` written by `codex mcp add`, pi's
  `mcp.json` and the hooks.
- **`profile::worktrees_bin`.** It looks for `riverpup` and then `worktrees`,
  so new entries name `riverpup`.
- **Install env.** install.sh reads `RIVERPUP_INSTALL_*` first and still reads
  `WORKTREES_INSTALL_*`, because an older app sets the old names. The app's
  own update sets both, and the manual command Settings shows keeps the old
  spelling, which every install.sh reads.
- **An install.sh saved before 1.0 and pointed at 1.0.0.** It asks for
  `worktrees-<triple>`, which 1.0.0 does not publish, and stops (D15). The
  in-app update and the documented one-liner both fetch the tag's own script,
  so neither meets this.

**The help** says `riverpup` on every line and names `worktrees` as the same
program under its old name. **The other printed messages** keep saying
`worktrees <cmd>`: the command still works, so this is wording, and each line
needs its own look (tests assert many, and some are mirrored by
`transport-check`). They move in the follow-up (§5).

### 3.3 MCP

| Name | Refs | Who depends on it |
|---|---|---|
| Server key `worktrees` (`mcpsetup::SERVER_KEY`, `pimcp`, `kimiplace`, `codexmcp`, `desksessions`, profiles' injected server) | 35 lines, 12 files | Claude's user-scope `mcpServers`, Codex's `config.toml`, pi's `mcp.json`, each den's `.kimi-code/mcp.json`, Claude Desktop session configs |
| Tool full names `mcp__worktrees__<tool>` | 34 lines, 30 files | **Users' and agents' permission rules** (`permissions.allow` in Claude settings, `--allowedTools`, auto-mode rules). No reader of ours matches the prefix: the lines are tests' sample data |
| `serverInfo.name` | 1 | Display in clients. Now `riverpup` |
| `mention::DEFAULT_SERVER` | 1 | `@<server>:` mention resources. Now the name the user's own registration has |
| Codex app-server `clientInfo.name: "worktrees"` | 1 | Codex records it; nothing of ours reads it. **Kept** |

**What was built.**

1. **Both keys count as ours.** An entry under `riverpup` or `worktrees` is
   ours when it runs our binary (`riverpup` or `worktrees`) with `mcp`
   (`Entry::ours`). A working entry of ours under the old key, or one under
   both keys, reads as **renamed**: actionable, never a nudge. A broken or
   read-only old entry reads as stale or read-only first. Someone else's
   server under `riverpup` is **foreign**; someone else's under `worktrees`
   is ignored, and an install goes beside it and never removes it.
2. **Renaming is the user's act.** `mcp --install` (and Settings' button)
   removes ours under the new key if present, adds the new key, and only
   after the add is confirmed removes ours under the old key, so a failed add
   leaves the old server working. Claude, Codex and pi each go through their
   own `mcp add|remove`. A lane's `.kimi-code/mcp.json` is rewritten with the
   new key at its next launch.
3. **Permission rules are named, never changed.** Renaming moves every tool
   to `mcp__riverpup__*`, so a rule naming `mcp__worktrees__…` stops
   matching. Status, `doctor`, the install's report and Settings list those
   rules, read from `$CLAUDE_CONFIG_DIR` (or `~/.claude`) `settings.json`,
   the repository's `.claude/settings.json` and `.claude/settings.local.json`,
   and each AI profile's settings. None is written.
4. **Where we write a server stanza ourselves,** it takes the name the user's
   own registration has (`mcpsetup::stanza_key`): an AI profile's injected
   server, a desk chat's `--mcp-config`, and `@<server>:` mentions. So a user
   who has not renamed keeps one name everywhere.
5. **Shadowing.** A repository's `.mcp.json` or `.pi/mcp.json` that defines
   either name counts as shadowing ours, for kimi's and pi's trust checks.
6. **Environment.** A Codex or pi registration carries
   `RIVERPUP_MCP_PROVIDER`, and the server reads either spelling (§3.4).

### 3.4 Config, cache, data and the environment

| Name | Refs | Who depends on it |
|---|---|---|
| `$XDG_CONFIG_HOME/worktrees` (`config.rs`, `profile::config_root`) | 109 lines, 43 files | `projects.json` (the registry, shared by every CLI and engine), `config`, `config.toml`, `profiles.json`, `planning.json`, `skills.json`, `agent-guidance.json`, `guidance/`, `workspaces.json`, `pi-hosts.json`, the sync hub file |
| `~/.cache/worktrees` | 123 lines, 72 files | `serve.log` (every serve), `inbox/` (`show` from any lane), `codex-usage/`, `kimi-usage/`, `plan-hook/`, installer staging, auto-clean's kept plans, the close-out scratch folders (AGENTS.md) |
| `$XDG_DATA_HOME/worktrees` | 21 lines, 10 files | `profiles/<id>` is a profile's `CLAUDE_CONFIG_DIR`. The code calls it "a PERMANENT directory name and keychain identity": Claude keys a profile's login on that path. Also `ideas/` and the workspaces folder |
| `$XDG_STATE_HOME/worktrees` | — | Kept with the data dir |
| `WORKTREES_*` | 501 lines, 118 files, 56 names | See below |
| `/tmp/wt-cx-<uid>/<hash>/s` | 4 | Live Codex workers' app-server sockets |

**Migration.**

- **Config and cache.** Both are renamed and linked (`dirmove`) by the first
  command (`--help` and `--version` aside), serve and the app, before the
  first read. Readers resolve the folder read-only (`userdirs::pick`): the
  new one if it exists, else the old one, so a process that has moved nothing
  yet still reads the right files. The registry keeps its one copy, and an
  old CLI in a lane writes into the same file through the link. `serve.log`
  keeps growing in one file. At a terminal, the command that moved a folder
  says so, once. `doctor` names an old folder that is still a real folder,
  beside the new one or because a move failed.
- **Data and state stay where they are (D6).** Moving them would change every
  profile's `CLAUDE_CONFIG_DIR` and log every profile out. A link does not
  help: Claude sees the path it was given.
- **`wt-` names stay.** The `/tmp/wt-cx-*` sockets, serve's mDNS host name
  `wt-<id>.local` and the `wt.` localStorage keys use a neutral short form.
  The socket path is held under macOS's 104-byte limit, and a live worker's
  socket is found by that formula.
- **Developer scripts** keep writing `~/.cache/worktrees/…` paths, which work
  before the move (a folder) and after it (a link).
- **A developer running this branch moves their own folders.** Any command of
  the new build under a real `HOME`, `sandbox.sh --app` included (it does not
  isolate `HOME`), moves that `HOME`'s `~/.config/worktrees` and
  `~/.cache/worktrees`. The installed older CLI keeps working through the
  links, so this is safe, but it happens before the release does.

**The environment.** The variables fall into five groups:

- **Knobs a person sets.** `PREFIX`, `AI_CMD`, `CLAUDE_CMD`, `JSON`,
  `NO_PROMPT`, `CODEX_PERMISSIONS`, `KIMI_PERMISSIONS`, `PI_PROJECT_TRUST`,
  `NO_PROJECT_CONFIG`, `AGENT_GUIDANCE`, `SYNC_HUB`, `SSH`, `RSYNC`, …
- **What the engine sets for a lane or a chat.** `MCP_PROVIDER`, `PROFILE`,
  `WORKSPACE_CHAT`, `IDEA_CONVERSATION`, `IDEAS_DIR`, `WORKSPACES_DIR`,
  `HISTFILE`, …
- **App ↔ serve.** `SERVE_BIN`, `VIEWER_JS`, `RESPONSIBLE_APP`,
  `OPEN_COMPANION`, `OPEN_PANE`, `CLI_BIN`, `DEV_ALLOW_REAL`.
- **The installer.** `INSTALL_*`.
- **Test seams.** `STATUS_NOW`, `USAGE_PROBE`, `GUARD_PROBE`,
  `SLOTS_PROBE`, …

What was built (`worktrees_core::envname`):

- **Reads.** Every read takes `RIVERPUP_X` when it is set at all, else
  `WORKTREES_X`. A person's shell profile keeps working. Where a message says
  which variable decided (`doctor`, Settings, kimi's MCP mode, the sync hub),
  it names the one that is set.
- **Writes.** What the engine sets for a program of this build (serve's
  bundle path, a dock shell's history file, a chat's id, the MCP provider in
  a registration) is written under the new name only. Each of those readers
  is the binary installed with the writer (the registration, the chat's
  launch line and the app all name it), and it reads both. install.sh, which
  can be an older tag's, gets both spellings.
- **The suite.** bats still sets the old names, so it covers the fallback;
  `common_setup` clears any `RIVERPUP_*` from the caller's shell, which would
  outrank them. Scripts that start their own engine (`sandbox.sh`,
  `server-stack.sh`, `image-burst-browser.mjs`) set the new names and clear
  both spellings of `VIEWER_JS`.
- **When the old names go.** After the window in §1.3 (D7).

### 3.5 Agent-facing names

| Name | Proposed | Why |
|---|---|---|
| tmux session `<prefix>-<slug>` | unchanged | The prefix is the repository's basename, not the product's. |
| Claude plugins `worktrees`, `worktrees-planning`, `worktrees-prompts` (the guidance plugin's manifest name included); skill `worktrees:worktrees`; kimi `.kimi-code/skills/worktrees/` | `riverpup…` in the follow-up (D11) | The skill's name and prose are the display pass's. The plugins are content-addressed per launch, so a running session keeps its own. |
| `[worktrees: …]` wake lines (`WAKE_PREFIX`) and `send`'s label (`SEND_HEAD`) | `[riverpup: …]` in the follow-up | `recap::is_persons`, `messages::is_send_label` and the transcript readers match these on turns already written, so both spellings must stay recognized forever. #816 leaves them unchanged ((main), 2026-12-16). |
| `ops::BRIEF_OPENER` | unchanged | It is matched in transcripts. It names no product. |
| Rules markers `<!-- worktrees:rules …`, `<!-- worktrees:managed …` | **never** | They are committed into users' repositories. A new spelling would call every one of them foreign or stale (§1.5). |
| `autoclean::SENDER` `worktrees auto-clean` | follow-up | It is a message sender name, which the inbox shows. |

### 3.6 The den aliases (built in their own commit)

From #816's terminology.

**The tool aliases.** The MCP server accepts six tool names. It never lists
them, so a client's tool list is unchanged:

| Alias | Dispatches as |
|---|---|
| `list_dens` | `list_places` |
| `den_status` | `place_status` |
| `open_den` | `open_place` |
| `adopt_den` | `adopt_place` |
| `create_den` | `create_worktree` |
| `remove_den` | `remove_worktree` |

**The argument alias.** Wherever a tool takes `place`, it also takes `den`.

**What does not change.** The mapping happens once, where `tools/call`
arrives, so the three server modes (project, workspace chat, idea
conversation) all honour it. An alias is callable only when the tool it
stands for is advertised, so `--mutations` still gates the writes. The CLI's
`place` subcommand also takes `den`.

**Not built.** No tool is named after a worker, so there is nothing to alias.
Listing the den names in place of the place names is D12.

### 3.7 Crates and wire names

| Name | Refs | Who depends on it | Recommendation |
|---|---|---|---|
| Crates `worktrees-{core,cli,api,remote}`, Rust paths `worktrees_*::` | 439 + 2077 lines | **The iOS repository depends on the `worktrees-remote` package by git.** Cargo finds a git dependency by package name, so renaming the package breaks that build. Renaming its folder does not. | Keep (D8). No user sees a crate name. |
| TLS exporters `EXPORTER-worktrees-{pair,stepup,remote}-v1` | 26 lines | Every paired device: they key the pairing proof, step-up and the session handshake | **Never** (D9) |
| mDNS `_worktrees._tcp`, TXT `v=1`/`id` | 23 lines | Rediscovering a moved host (iOS `discover`) | **Never** |
| Pairing link scheme `worktrees-pair:v1` | 39 lines | QR codes and pasted links, the iOS URL handler | **Never** |
| Handshake labels `worktrees-serve/v1/{client,server}`, pair labels `worktrees-pair/v1[/sas]` | 23 lines | Every client: the app, `remote call`, iOS | **Never** |
| Push seal `worktrees-push-v1`, APNs topics `com.brethash.worktrees.ios[.preview]` | 21 lines | The iOS app's notification decryption, and its bundle id | **Never** here. The topic is the iOS repository's own name. |
| `PROTO` / `PROTO_MIN` / `HOST_PROTO_MIN` = 1 | — | Compatibility for paired devices | Unchanged. Nothing above changes, so no bump. |
| Serve certificate subject `worktrees serve`, pairing's `worktrees host` | 2 | Nothing: the pin is on the key | Leave as is. Changing it gains nothing and makes a different certificate. |

`crates/worktrees-remote` has no environment variable and no file name this
branch changed, so the iOS build is unaffected. §7 shows a device paired by
the old build reaching the new serve.

## 4. Decisions only the owner can make

Each has a recommendation. Where a default was easy to change later, it is
built and listed as such.

| # | Decision | Recommendation | Built as |
|---|---|---|---|
| D1 | The new bundle identifier | `net.casadelvalle.riverpup`: the same domain, and a constant in two places until it ships. After it ships, changing it again costs another migration. | built (easy to change until release) |
| D2 | Product and package names | `Riverpup.app`, .deb package `riverpup`, GUI binary `riverpup-app` (the CLI owns `riverpup`), `Riverpup.AppImage`, `riverpup.desktop` | built |
| D3 | Does `worktrees` stay as a command, and for how long? | Yes, as a link to `riverpup`, through all of 1.x (at least six months). Removed in 2.0. The help names it as the old name. | built |
| D4 | The in-app update keeps the folder `worktrees.app` (and `worktrees.AppImage`) | Accept for 1.0. A re-run of install.sh with `--with-app`, or `make install-app`, installs `Riverpup.app` and removes the old one when its identifier is ours. A self-rename on first start is possible later, but it moves a running bundle under the Dock and Login Items, so it needs its own test. | install.sh/`make install-app` part built; self-rename not built |
| D5 | Rename the MCP server to `riverpup`, which breaks `mcp__worktrees__*` permission rules | Yes, by the user's click with the affected rules named, never automatically (§3.3). The alternative is keeping `worktrees` as the server key forever. | built |
| D6 | Data and state dirs `~/.local/share/worktrees`, `~/.local/state/worktrees` | Keep. Moving the data dir logs out every Claude profile. Revisit only with a profile migration that asks each profile to log in again. | not moved |
| D7 | When `WORKTREES_*` and the other old spellings stop being read | 2.0, and not sooner than six months after 1.0 | built (both read) |
| D8 | Rename the crates | Not for 1.0. If ever, rename `worktrees-remote` together with the iOS repository's dependency line. | not built |
| D9 | Wire and crypto names | Never. They gain nothing visible, and a change re-pairs every device. | not built |
| D10 | Rename the GitHub repository | The owner's act, never a worker's. GitHub redirects the old name. `latest_release_tag` already follows redirects (`curl -L`), and tauri's updater follows them too. After 1.0.0 is published, rename it, check that the three URL kinds redirect (`releases/latest`, `releases/download/<tag>/latest.json`, `raw.githubusercontent.com/<repo>/<tag>/install.sh`), then switch `REPO_SLUG` and the updater endpoint in a 1.0.x. | not built |
| D11 | Rename the skill, plugins, kimi's skill folder and engine labels (`[worktrees:`) | Yes, in the follow-up text PR, keeping every old matcher | not built |
| D12 | `ls --json` and the MCP tool list: bump the schema and carry `places` and `dens` for a window; list the den tool names | After 1.0, once the den names have been accepted for a while (§1.2) | not built |
| D13 | Print `riverpup <cmd>` in the remaining 231 messages | Yes, in the follow-up text PR | not built |
| D14 | `--version` prints `riverpup <ver>`, under either name | Yes. The old app's update check reads the version after the name, so it still passes. | built |
| D15 | Release assets only under the new names | Yes. An install.sh saved before 1.0 and pointed at 1.0.0 then stops at a missing `worktrees-<triple>`. Publishing the CLI tarball under both names for 1.0.x would cover it, at the cost of a second copy of each asset. | built (new names only) |
| D16 | How long `/usr/bin/worktrees-app` (the .deb wrapper) and the `worktrees` link live | Through 1.x, removed in 2.0, with D3 | built |
| D17 | The developer staging agent's launchd label `net.casadelvalle.worktrees.staging` | Keep: renaming it orphans an agent already loaded under the old label. | kept |
| D18 | Should an after-update offer point people at the MCP rename? | Yes: one row in `offers.ts` while Claude's server reads as `renamed`, naming the rules to change. Its wording is the display pass's. | not built |
| D19 | A Codex or pi entry the user extended by hand (extra settings beside `command`, `args`, `env`) | The rename writes a fresh entry through `mcp add`, so those settings are not carried. Name them in the rename step's text, or leave the entry under `worktrees` for such a user. | not built; named here |

## 5. How the work splits

The whole rename is more than one PR can carry. It splits this way:

1. **This branch, intended for 1.0.0: the names programs rely on, their
   migrations, the help and a check of an existing install.** One commit per
   surface, so any one can be dropped:

   | Commit | Surface |
   |---|---|
   | `docs(proposals): plan Riverpup's internal rename` | this file |
   | `feat(mcp): accept den names for the place tools, unlisted` | §3.6 |
   | `feat(core): move a folder and leave a link where it was` | `dirmove` |
   | `feat(app): run as net.casadelvalle.riverpup, moving the config dir` | §3.1 identifier |
   | `feat(app): package the app as Riverpup` | §3.1 packages |
   | `feat(cli): build the CLI as riverpup, keeping worktrees as a link` | §3.2 |
   | `feat(core): give the config and cache folders Riverpup's name` | §3.4 folders |
   | `feat(mcp): name the MCP server riverpup, renaming an old registration on request` | §3.3 |
   | `feat(core): read RIVERPUP_* variables, keeping the WORKTREES_* names` | §3.4 environment |
   | `feat(cli): print riverpup in the help, naming worktrees as the old name` | §3.2 help |
   | `feat(cli): say once, at a terminal, that a folder moved to its new name` | §3.4 |
   | `test: check what the riverpup build does with an existing install` | §6 |
   | `feat(core): doctor names an old config or cache folder still in place` | §3.4 |
   | `docs: …` | README, AGENTS.md and the manual checks |

2. **After #816's display pass merges: the text.** The 231 printed
   `worktrees <cmd>` messages (D13), the skill and plugin names, kimi's skill
   folder and the engine's `[worktrees:` labels, keeping their old matchers
   (D11), and the after-update offer (D18). It is mechanical, and it
   conflicts with the display pass if done earlier.
3. **The owner's later calls.** The repository rename (D10), the crates (D8),
   and listing the den names (D12).

## 6. The migration test

`scripts/riverpup-migrate-check.sh` (`make migrate-check`) has a real
pre-Riverpup build (`OLD_BIN`, by default the `worktrees` on `PATH` when it
reports a 0.x version) make an install in a throwaway `HOME`:

- a registered project with a lane;
- its MCP server in Claude and Codex, registered by the old build through
  fake `claude` and `codex` programs that edit `~/.claude.json` and
  `~/.codex/config.toml` under that `HOME` and record their argv;
- a user permission rule naming `mcp__worktrees__place_status`;
- a serve, which writes `serve.json`, the audit log and `serve.log`;
- remote access on, on this machine's private LAN address, and a device
  paired with it through the real pairing flow (the host's `serve pair`, the
  device's `remote pair`), which writes `devices.json`, the server identity,
  `remote-hosts.json` and the device key.

It then installs the new build the way install.sh does (`riverpup`, with
`worktrees` linked to it) and checks what each entry point does with each
piece. Every variable named `WORKTREES_*`, `RIVERPUP_*`, `XDG_*`, `CLAUDE_*`,
`CODEX_HOME` or `TMUX` is cleared, tmux runs on the temp dir's own socket, and
the only thing that leaves the temp dir is remote access, bound to the LAN
address while the pairing steps run. With no private address the pairing
steps are skipped, and the script says so.

## 7. Results

Run on macOS 27.2 (arm64), 2026-12-16, with `OLD_BIN` = worktrees 0.62.0 (the
last release) and this branch's release build. **46 checks, 46 passed.**

| Step | What the new build did |
|---|---|
| `riverpup --version` | Moved nothing and made no new folder. |
| The first command, at a terminal | Moved `~/.config/worktrees` and `~/.cache/worktrees` to their `riverpup` names, linked the old paths, and said so in two lines. The next command said nothing. Every file in the config folder was byte-identical, and `serve.log` kept its history. |
| The registry | Listed the old project, under either command name. |
| The app's config dir | Untouched by the CLI's first command; moved on the first `remote` command and linked, every file byte-identical: server identity, `devices.json`, `remote-hosts.json`, the device key, `serve-remote.json`. |
| A new serve | Wrote `serve.json` in the new dir (the old path reaches the same file), logged to `~/.cache/riverpup/serve.log`, and brought remote access back on from the moved record. |
| The paired device | Still listed, and `remote call <host> list_workspace` reached the new serve over the pin and device key it kept. |
| Claude's MCP server | Read as `renamed`, naming the old permission rule, with no call to `claude`. The install ran `claude mcp add -s user riverpup -- ~/.local/bin/riverpup mcp --mutations`, then `claude mcp remove worktrees -s user`. `~/.claude/settings.json` was unchanged. |
| Codex's MCP server | Read as `renamed`. The install ran `codex mcp add riverpup --env RIVERPUP_MCP_PROVIDER=codex -- … mcp --mutations`, then `codex mcp remove worktrees`. |
| The old build, after the move | Still listed the project and the paired host, through the links. |

Shown red: with the terminal notice taken out, its two checks fail.

**Not covered by this test, and why:**

- **Linux.** It needs a Linux build of a pre-Riverpup release and a Linux
  machine or container, and none was available. The script is written for
  both (it picks the app dir and `script`'s flags by OS).
- **The desktop app itself:** the shim's move of the config dir, WebKit
  storage, the in-app updater, the .deb replace and the AppImage's desktop
  entry. These need the app bundle and, for Linux, a VM. The shim calls the
  same `hostenv::adopt_legacy_config_dir` that `remote` and serve call here.
- **pi and kimi registrations.** bats covers them (`test/mcp.bats`,
  `test/kimi.bats`): an old pi registration of ours is renamed, someone
  else's is left alone, and a lane's kimi file is written with the new key.
