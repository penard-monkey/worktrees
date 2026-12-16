---
title: "Riverpup's internal rename"
---

# Riverpup's internal rename

**Plan, 2026-12-16. Built on `feat/riverpup-internal-rename`, on top of the
rebrand (#816). Intended for 1.0.0.** #816 renames what a person sees. This
plan covers the rest: the names that programs, files and other tools rely on.
Those are the bundle identifier, the CLI, the MCP server, the config and cache
folders, and the environment. For each one it says who depends on the name,
how an existing install migrates, and what a downgrade loses.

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
   path. An older build, an old CLI still running in a pane and a live serve
   then all keep using the same files through that link. This avoids two
   diverging copies. It also lets a downgrade keep everything, because the old
   build follows the link. Copying would lose one of the two.
5. **A committed file is never rewritten.** The rules markers that
   `rules apply` writes into repositories keep their spelling (§3.5).
6. **Another tool's config is written only through that tool.** Claude's
   registration goes through `claude mcp add|remove`, Codex's through
   `codex mcp add|remove`, and pi's through `pi mcp add|remove`. We never edit
   `~/.claude.json` or `~/.codex/config.toml`.
7. **Wire and crypto names are protocol.** None changes without a written
   `PROTO` plan that the owner has passed (§3.7).
8. **The words "place" and "lane" are #816's display pass.** This branch
   leaves UI and skill prose alone. It adds the `den` names only as hidden
   aliases (§3.6).

Counts below are `git grep -n` lines outside `docs/sessions`,
`docs/proposals` and past CHANGELOG sections, taken at `d3602bd7`.

## 2. What moves, in one table

| Surface | Today | Proposed | Migration | Built here |
|---|---|---|---|---|
| Bundle identifier | `net.casadelvalle.worktrees` | `net.casadelvalle.riverpup` (D1) | The config dir is renamed and linked on first start (§3.1) | yes |
| `productName` | `worktrees` | `Riverpup` | Fresh installs get `Riverpup.app`; an in-app update keeps the old folder (§3.1) | yes |
| Linux package / GUI | `worktrees` / `worktrees-app` | `riverpup` / `riverpup-app` | The .deb has `Conflicts`/`Replaces: worktrees` | yes |
| Bundle's CLI sidecar | `Contents/MacOS/worktrees`, `/usr/lib/worktrees/worktrees` | `…/riverpup`, `/usr/lib/riverpup/riverpup` | Private to the bundle; moves with it | yes |
| CLI binary | `worktrees` | `riverpup`, with `worktrees` kept as a link (D3) | install.sh and `make install` write both | yes |
| Release assets | `worktrees-<triple>`, `worktrees-app-<triple>.*` | `riverpup-<triple>`, `riverpup-app-<triple>.*` | install.sh tries the new name first and falls back to the old one for older tags | yes |
| MCP server name | `worktrees` → `mcp__worktrees__*` | `riverpup` → `mcp__riverpup__*` (D5) | Re-registered through each harness's own CLI; both names count as ours | yes |
| MCP den aliases | — | `list_dens`, `den_status`, `open_den`, `adopt_den`, `create_den`, `remove_den`, and `den` for `place` | Hidden: accepted, never listed | yes |
| User config dir | `~/.config/worktrees` | `~/.config/riverpup` | Renamed and linked | yes |
| Cache dir | `~/.cache/worktrees` (serve.log, inbox, …) | `~/.cache/riverpup` | Renamed and linked | yes |
| Data dir | `~/.local/share/worktrees` | **unchanged** (D6) | — | — |
| Environment | `WORKTREES_*` (56 names) | `RIVERPUP_*` | Each read takes `RIVERPUP_X`, then `WORKTREES_X`; panes get both | yes |
| Printed commands | `worktrees <cmd>` (780 lines) | `riverpup <cmd>` | Follow-up PR, after #816's display pass (§5) | no |
| Skill and plugin names | `worktrees:worktrees`, `worktrees-planning`, `worktrees-prompts` | `riverpup:*` | Follow-up PR | no |
| Engine labels | `[worktrees: …]` wake and `send` lines | `[riverpup: …]` | Follow-up PR, keeping both matchers | no |
| Crates | `worktrees-{core,cli,api,remote}` | unchanged (D8) | — | — |
| Wire names | `EXPORTER-worktrees-*`, `_worktrees._tcp`, `worktrees-pair:v1`, … | **never** (D9) | — | — |
| Repository | `penard-monkey/worktrees` | the owner's act (D10) | GitHub redirects | — |
| tmux sessions | `<repo basename>-<slug>` | unchanged | The name never contained "worktrees" | — |
| Git's words | `.worktrees/`, `.worktrees.toml`, `.worktree.env`, `WORKTREE_SLOT`, `WORKTREE_COMPOSE` | **never** | — | — |

## 3. The inventory, by surface

### 3.1 The app: identifier, product name, packages

| Name | Refs | Who depends on it |
|---|---|---|
| `net.casadelvalle.worktrees` (`tauri.conf.json` `identifier`, `hostenv::APP_IDENT`) | 43 lines, 23 files | The app's config dir, its log dir, WebKit storage, macOS privacy (TCC) grants, `devguard`, `sandbox.sh` (`…worktrees.sbx`), `WORKTREES_RESPONSIBLE_APP`, the vmlab scripts |
| `productName: worktrees` | `worktrees.app`: 62 lines, 19 files | The .app folder of a fresh install, `CFBundleName`, the .deb `Package:` field (kebab case of `productName`, measured in tauri-bundler's `debian.rs`), the AppImage file `<productName>_<ver>_<arch>.AppImage`, `make install-app`, install.sh |
| `mainBinaryName: worktrees-app` (Linux) | 47 lines, 14 files | `/usr/bin/worktrees-app` from a .deb, install.sh's `StartupWMClass` and `pgrep` |
| Sidecar CLI `MacOS/worktrees`, `usr/lib/worktrees/worktrees` | 41 lines, 22 files | `engine.rs` (starts serve with it), `profile::is_bundled_cli`, `sidecar.sh`, release.yml's checks |
| macOS executable `Contents/MacOS/app` | — | Unchanged. tauri's restart reads `CFBundleExecutable` from the new Info.plist anyway (`tauri::process::restart_macos_app`) |

**The config dir.** Tauri's `app_config_dir()` is `<config dir>/<identifier>`.
That is `~/Library/Application Support/<id>` on macOS and
`$XDG_CONFIG_HOME/<id>` on Linux. It holds `ui-state.json`, `serve.json`,
`devices.json`, `audit.jsonl`, `remote-hosts.json` and its `keys/`,
`server-identity.{key,crt,discovery}`, `serve-remote.json`, `shares.json`,
`push-devices.json`, `apns-key.json`, `host-policy.json`,
`window-state.json`, `shell-cwds.json`, the dock's scrollback rings,
`projects.json` and the rest.

A new identifier would start every install empty: no settings, no paired
device, no remote host. So on its first start, the new build renames the old
dir to the new one and links the old path to it (`hostenv::adopt_legacy_config_dir`).
It does this in three entry points: the app shim before anything reads the
dir, `serve` started without `--config-dir`, and `remote` with the default
dir. The rename takes these with it:

- **The server identity.** A paired iPhone pins it, so it keeps connecting.
- **`devices.json`.** Its grants stay.
- **The audit log.** Its hash chain is untouched, so `audit::verify` passes.
- **`serve.json` and its `flock`.** The old and new paths now reach one file,
  so "one engine per config dir" still holds between an old serve and a new
  one.

Two cases are left alone:

- **The new dir already exists.** Nothing is moved. A real old dir beside it is
  logged and `doctor` names it.
- **The process runs as a sandbox identifier.** Nothing is moved.

A test refuses to run the migration against the user's real home.

**The in-app update path, measured from tauri-plugin-updater 2.10.1's
source:**

- **macOS.** `install_inner` unpacks the tarball, dropping its first path
  component, and renames the result over `extract_path`. That is the RUNNING
  bundle, two levels up from `Contents/MacOS`. So `worktrees.app` becomes a
  Riverpup bundle in the same folder. One app stays behind, never two. Its
  folder is still named `worktrees.app` (D4). tauri's restart then reads the
  new `CFBundleExecutable`.
- **Linux AppImage.** The file at `$APPIMAGE` is rewritten in place, so it
  keeps its old name, as on macOS.
- **Linux .deb.** The updater runs `pkexec dpkg -i <new.deb>`. A different
  `Package:` name would install a second package, and both would own
  `/usr/bin` paths. So the Riverpup .deb declares `Conflicts: worktrees` and
  `Replaces: worktrees`. Under Debian policy §7.6.2, dpkg then removes the old
  package while installing the new one.

**What the update sequence does.** The old app downloads the new bundle,
runs the new tag's install.sh for the CLI, installs the bundle and
relaunches. Its serve keeps running, owned by the app, until its idle stop.
The new app's first start moves and links the config dir, so it finds the
same `serve.json` and proves the old serve. That serve has an older version,
so the app replaces it the way it replaces any older serve: SIGTERM, then a
fresh serve from the new sidecar.

**What moves and what is lost.**

- **WebKit storage.** It is keyed by the identifier
  (`~/Library/WebKit/<id>`, `~/.local/share/<id>` on Linux). The new app
  loses these `localStorage` keys: the last workspace view (`wt.last.view`),
  the workspace each place was last opened from (`wt.place.ws`), and the edit
  or preview mode per document kind (`wt.doc.mode.*`). None is a setting, so
  nothing is copied.
- **The app's log.** `app.log` starts again under `Logs/<new id>`. The old
  log stays where it is.
- **macOS privacy prompts.** They are asked again. An ad-hoc signed build
  already re-asks after every update, because TCC keys on its cdhash
  (AGENTS.md), so this costs nothing new.

### 3.2 The CLI

| Name | Refs | Who depends on it |
|---|---|---|
| `[[bin]] name = "worktrees"` | `target/*/worktrees`: 30 lines, 20 files; `CARGO_BIN_EXE_worktrees`: 4 tests | `bin/worktrees` (the bats `WT_BIN`), `Makefile`, `sandbox.sh`, `server-stack.sh`, `staging.sh`, `engine.rs`'s dev lookup, release.yml |
| `~/.local/bin/worktrees` | — | **Users' scripts and muscle memory.** Every MCP registration, hook and pane helper this program has written names it by absolute path (`profile::worktrees_bin`). The old app's update runs install.sh with `WORKTREES_INSTALL_*`. |
| Release assets `worktrees-<triple>`, `worktrees-app-<triple>.{app.tar.gz,AppImage,deb}`, `checksums.txt`, `latest.json` | 6 lines, 4 files | install.sh, `latest.json` (written by the same release) |
| `stale.rs` marker `\0WORKTREES_CLI_VERSION=` | 10 lines | A running MCP server reads the binary on disk to learn it was upgraded, and `sidecar.sh` reads the version as data. It is a binary format, so **it stays**. |
| Printed commands (`worktrees new`, `worktrees serve`, …) | 780 lines, 192 files | People, docs, the skill, error text |

**Migration.**

- **The binary.** Cargo builds `riverpup`. install.sh installs it at
  `~/.local/bin/riverpup` and links `~/.local/bin/worktrees` to it, but only
  when `worktrees` is absent or is our own earlier copy. A file of someone
  else's is never replaced.
- **`make install`.** It links both names.
- **Absolute paths already written.** Every MCP entry, hook and pane that
  names `…/bin/worktrees` keeps working through the link. That covers
  `claude mcp` entries, Codex's `config.toml` written by `codex mcp add`, pi's
  `mcp.json` and the hooks.
- **`profile::worktrees_bin`.** It looks for `riverpup` and then `worktrees`,
  so new entries name `riverpup`.
- **Install env.** install.sh reads `RIVERPUP_INSTALL_*` and still reads
  `WORKTREES_INSTALL_*`, because an older app sets the old names.

The 780 printed commands keep saying `worktrees` in this PR. `worktrees`
still works, and the same lines are being reworded by #816's display pass, so
changing them now means two conflicting edits. They move in one mechanical
pass after the display pass lands (§5).

### 3.3 MCP

| Name | Refs | Who depends on it |
|---|---|---|
| Server key `worktrees` (`mcpsetup::SERVER_KEY`, `pimcp`, `kimiplace`, `codexmcp`, `desksessions`, profiles' injected server) | 35 lines, 12 files | Claude's user-scope `mcpServers`, Codex's `config.toml`, pi's `mcp.json`, each place's `.kimi-code/mcp.json`, Claude Desktop session configs |
| Tool full names `mcp__worktrees__<tool>` | 34 lines, 30 files | **Users' and agents' permission rules** (`permissions.allow` in Claude settings, `--allowedTools`, auto-mode rules), transcripts (`turns.rs`, `prompt.rs` and `agents.rs` recognize our own calls), test fixtures |
| `serverInfo.name: "worktrees"` | 1 | Display in clients |
| `mention::DEFAULT_SERVER` | 1 | `@worktrees:` mention resources |

**Migration.**

1. **Both keys count as ours.** Detection treats `riverpup` and `worktrees`
   the same when the entry runs our binary with `mcp` (`Entry::ours`). A
   `worktrees` entry of ours reads as **renamed**, so the app shows an update
   step and `doctor` says so.
2. **Re-registration.** It is the user's click in the setup flow
   (Settings → Claude, Codex, pi; the after-update offer). It runs
   `claude mcp remove worktrees -s user` and then
   `claude mcp add -s user riverpup -- <bin> mcp …`. Codex and pi use their
   own `mcp remove|add`. kimi's per-place file is written with the new key on
   the next launch, which removes the old key only when it carries our mark.
3. **Not automatic.** Re-registering renames every tool to
   `mcp__riverpup__*`, which breaks any permission rule that names
   `mcp__worktrees__…`. We never write the user's Claude settings, so the
   user chooses the moment. The step shows which rules to change, read from
   `~/.claude/settings.json`, the project's `.claude/settings*.json` and
   `~/.codex/config.toml`. All three are read and never written.
4. **Transcripts.** Readers accept `mcp__worktrees__` and `mcp__riverpup__`
   alike, because old transcripts keep the old prefix forever.

### 3.4 Config, cache, data and the environment

| Name | Refs | Who depends on it |
|---|---|---|
| `$XDG_CONFIG_HOME/worktrees` (`config.rs`, `profile::config_root`) | 109 lines, 43 files | `projects.json` (the registry, shared by every CLI and engine), `config`, `config.toml`, `profiles.json`, `planning.json`, `skills.json`, `agent-guidance.json`, `guidance/`, `workspaces.json`, `pi-hosts.json`, the sync hub file |
| `~/.cache/worktrees` | 123 lines, 72 files | `serve.log` (every serve), `inbox/` (`worktrees show` from any pane), `codex-usage/`, `kimi-usage/`, `plan-hook/`, installer staging, auto-clean's kept plans, the close-out scratch folders (AGENTS.md) |
| `$XDG_DATA_HOME/worktrees` | 21 lines, 10 files | `profiles/<id>` is a profile's `CLAUDE_CONFIG_DIR`. The code calls it "a PERMANENT directory name and keychain identity": Claude keys a profile's login on that path. Also `ideas/` and the workspaces folder |
| `WORKTREES_*` | 501 lines, 118 files, 56 names | See below |
| `/tmp/wt-cx-<uid>/<hash>/s` | 4 | Live Codex lanes' app-server sockets |

**Migration.**

- **Config and cache.** Both are renamed and linked (`dirmove`), on the first
  start of any new entry point, before the first read. The registry keeps its
  one copy, and an old CLI in a pane writes into the same file through the
  link. `serve.log` keeps growing in one file.
- **Data stays where it is (D6).** Moving it would change every profile's
  `CLAUDE_CONFIG_DIR` and log every profile out. A link does not help: Claude
  sees the path it was given.
- **`wt-` names stay.** The `/tmp/wt-cx-*` sockets, serve's mDNS host name
  `wt-<id>.local` and the `wt.` localStorage keys use a neutral short form.
  The socket path is held under macOS's 104-byte limit, and a live lane's
  socket is found by that formula.

**The environment.** The variables fall into five groups:

- **Knobs a person sets.** `PREFIX`, `AI_CMD`, `CLAUDE_CMD`, `JSON`,
  `NO_PROMPT`, `CODEX_PERMISSIONS`, `KIMI_PERMISSIONS`, `PI_PROJECT_TRUST`,
  `NO_PROJECT_CONFIG`, `AGENT_GUIDANCE`, `SYNC_HUB`, `SSH`, `RSYNC`, …
- **What the engine sets in a pane.** `MCP_PROVIDER`, `PROFILE`,
  `WORKSPACE_CHAT`, `IDEA_CONVERSATION`, `HISTFILE`, …
- **App ↔ serve.** `SERVE_BIN`, `VIEWER_JS`, `RESPONSIBLE_APP`,
  `OPEN_COMPANION`, `OPEN_PANE`, `CLI_BIN`, `DEV_ALLOW_REAL`.
- **The installer.** `INSTALL_*`.
- **Test seams.** `STATUS_NOW`, `USAGE_PROBE`, `GUARD_PROBE`,
  `SLOTS_PROBE`, …

The migration:

- **Reads.** Every read goes through one helper, which takes `RIVERPUP_X`,
  then `WORKTREES_X`. A person's shell profile keeps working.
- **Writes.** Every write the engine makes into a pane or a child sets both
  names. An old CLI already running there reads its old name, and a new one
  reads its new name.
- **When the old names go.** After the window in §1.3.

### 3.5 Agent-facing names

| Name | Proposed | Why |
|---|---|---|
| tmux session `<prefix>-<slug>` | unchanged | The prefix is the repository's basename, not the product's. |
| Claude plugins `worktrees`, `worktrees-planning`, `worktrees-prompts`; skill `worktrees:worktrees`; kimi `.kimi-code/skills/worktrees/` | `riverpup…` in the follow-up | The skill's name and prose are the display pass's. The plugins are content-addressed per launch, so a running session keeps its own. |
| `[worktrees: …]` wake lines (`WAKE_PREFIX`) and `send`'s label (`SEND_HEAD`) | `[riverpup: …]` in the follow-up | `recap::is_persons`, `messages::is_send_label` and the transcript readers match these on turns already written, so both spellings must stay recognized forever. #816 leaves them unchanged ((main), 2026-12-16). |
| `ops::BRIEF_OPENER` | unchanged | It is matched in transcripts. It names no product. |
| Rules markers `<!-- worktrees:rules …`, `<!-- worktrees:managed …` | **never** | They are committed into users' repositories. A new spelling would call every one of them foreign or stale (§1.5). |
| `autoclean::SENDER` `worktrees auto-clean` | follow-up | It is a message sender name, which the inbox shows. |

### 3.6 The den aliases (built here, in their own commit)

From the terminology proposal, which the owner is still reviewing.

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
stands for is advertised, so `--mutations` still gates the writes.

**Not built.** "Worker" is still an open decision, so no worker alias is
built. The CLI's `place` subcommand gets a hidden `den` alias.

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

## 4. Decisions only the owner can make

Each has a recommendation. Where a default was easy to change later, it is
built and listed as such.

| # | Decision | Recommendation | Built as |
|---|---|---|---|
| D1 | The new bundle identifier | `net.casadelvalle.riverpup`: the same domain, and a constant in two places until it ships. After it ships, changing it again costs another migration. | built (easy to change until release) |
| D2 | Product and package names | `Riverpup.app`, .deb package `riverpup`, GUI binary `riverpup-app` (the CLI owns `riverpup`), `Riverpup.AppImage`, `riverpup.desktop` | built |
| D3 | Does `worktrees` stay as a command, and for how long? | Yes, as a link to `riverpup`, through all of 1.x (at least six months). Removed in 2.0. `doctor` reports scripts that still call it once it is deprecated. | built |
| D4 | The in-app update keeps the folder `worktrees.app` (and `worktrees.AppImage`) | Accept for 1.0. A re-run of install.sh with `--with-app`, or `make install-app`, installs `Riverpup.app` and removes the old one when its identifier is ours. A self-rename on first start is possible later, but it moves a running bundle under the Dock and Login Items, so it needs its own test. | install.sh/`make install-app` part built; self-rename not built |
| D5 | Rename the MCP server to `riverpup`, which breaks `mcp__worktrees__*` permission rules | Yes, by the user's click with the affected rules named, never automatically (§3.3). The alternative is keeping `worktrees` as the server key forever, which leaves one internal name behind. | built (detection, migration step, readers); the after-update offer's wording is left to the display pass |
| D6 | Data dir `~/.local/share/worktrees` | Keep. Moving it logs out every Claude profile. Revisit only with a profile migration that asks each profile to log in again. | not moved |
| D7 | When `WORKTREES_*` and the other old spellings stop being read | 2.0, and not sooner than six months after 1.0 | built (both read) |
| D8 | Rename the crates | Not for 1.0. If ever, rename `worktrees-remote` together with the iOS repository's dependency line. | not built |
| D9 | Wire and crypto names | Never. They gain nothing visible, and a change re-pairs every device. | not built |
| D10 | Rename the GitHub repository | The owner's act, never a lane's. GitHub redirects the old name. `latest_release_tag` already follows redirects (`curl -L`), and tauri's updater follows them too. After 1.0.0 is published, rename it, check that the three URL kinds redirect (`releases/latest`, `releases/download/<tag>/latest.json`, `raw.githubusercontent.com/<repo>/<tag>/install.sh`), then switch `REPO_SLUG` and the updater endpoint in a 1.0.x. | not built |
| D11 | Rename the skill, plugins and engine labels (`[worktrees:`) | Yes, in the follow-up text PR, keeping every old matcher | not built |
| D12 | `ls --json`: bump the schema and carry `places` and `dens` for a window | With the CLI nouns, after "worker" is settled | not built |
| D13 | "worker" for "lane" | The owner's open decision. No worker alias is built. | not built |

## 5. How the work splits

The whole rename is more than one PR can carry. It splits this way:

1. **This branch, intended for 1.0.0: machine-facing names and their
   migrations.** One commit per surface, so any one can be dropped:
   - the den aliases;
   - moving a folder and leaving a link;
   - the identifier and packages, with the config dir moved;
   - the CLI binary;
   - the config and cache folders;
   - the MCP server name;
   - the environment;
   - the migration test;
   - the docs for what changed.

   Printed text stays as it is.
2. **After #816's display pass merges: the text.** It covers:
   - the 780 printed `worktrees <cmd>` lines, the help, README and AGENTS.md;
   - the skill and plugin names;
   - the engine's `[worktrees:` labels, keeping their old matchers.

   It is mechanical, and it conflicts with the display pass if done earlier.
3. **The owner's later calls.** The repository rename (D10) and the crates
   (D8).

## 6. The migration test

`scripts/riverpup-migrate-check.sh` runs the new build against a throwaway
`HOME`, `XDG_CONFIG_HOME` and identifier. It uses a private tmux socket (`-L`)
and fake `claude`, `codex` and `pi` programs that only record their argv, so
the real ones are never run. It seeds a worktrees-named install:

- the app config dir with `ui-state.json`, `serve.json`, `devices.json`, a
  server identity and `remote-hosts.json`;
- `~/.config/worktrees/projects.json`;
- `~/.cache/worktrees/serve.log`;
- a `~/.claude.json` with a `worktrees` MCP entry of ours;
- a `~/.local/bin/worktrees`.

It then shows what each entry point does with them. §7 holds its output.

## 7. Results

(Filled in when the test has run.)
