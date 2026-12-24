---
title: "Riverpup in place"
---

# Riverpup in place

**Built, 2026-12-24, for 1.0.0.** Riverpup is Worktrees updated in place
([ADR 0005](../adr/0005-riverpup-updates-worktrees-in-place.html)), as
the owner decided on 2026-12-24: the update brings the new version, and the
user does nothing else.

This replaces the [separate app](riverpup-standalone.html) that was built
first. [The internal rename](riverpup-internal-rename.html) describes each
name.

## 1. How a Worktrees user gets it

| Way | What happens |
|---|---|
| **Update** in the app | The old app downloads `latest.json` and the new bundle, runs the release's `install.sh` for the CLI, puts the new bundle where the old one was, and starts it |
| `install.sh` again | Both commands are the new version. With `--with-app`, the app is Riverpup: on macOS inside `worktrees.app`, on Linux as `Riverpup.AppImage` in place of `worktrees.AppImage` |
| The `.deb` | Replaces the package `worktrees`. `/usr/bin/worktrees-app` still starts the app, because the old app relaunches that path |

The old app decides what it needs from a release, so 1.0.0 carries it:
`latest.json`, the old asset names beside the new ones
(`app/scripts/legacy-assets.sh`), and `worktrees` as a hard link to
`riverpup`. A symbolic link there would make 0.62.0 refuse the update.

## 2. Folders

| Folder | At the first start |
|---|---|
| `~/.config/worktrees` | renamed to `riverpup`, a link left at the old path |
| `~/.cache/worktrees` | the same |
| the app's folder, `net.casadelvalle.worktrees` | renamed to `com.riverpup.desktop`, a link left |
| `~/.local/share/worktrees` | stays |
| `~/.local/state/worktrees` | stays |

The last two stay because Claude names a profile's keychain item after its
folder's path and files each conversation under its working folder's path.
Renaming them would sign every profile out and lose the chats.

Devices, passkeys, web access, Remote MCP and their keys are files in the
app's folder. They are not copied or rewritten, so nothing has to be paired or
approved again.

**The move** (`worktrees_core::dirmove`) makes the link first and then swaps
the two names in one system call, so the old path is never missing.

- **Interrupted:** the next start finishes it.
- **Two starts at once:** a lock lets one move; the other uses the result.
- **Both names taken** (a config file written by hand first, a test build):
  what is in the folders decides. The one with the person's data is used; in
  config and cache, what it lacks is brought over; the app's folder is never
  mixed, because a host's identity and its devices belong together. The other
  is kept as `riverpup.set-aside`, and the app says so when both held data.
- **A build that is not a release** moves nothing in the account's own home; it
  reads the folders where they are.
- **An old engine still running:** it keeps its open files, and reaches the
  rest through the link.
- **It fails:** Riverpup uses the old folder, says so in its log and in
  `riverpup doctor`, and tries again at the next start.
- **Both folders already hold something:** neither is touched, the new one is
  used, and doctor names the other. Only someone who ran an earlier build of
  Riverpup as a separate app has both.

`riverpup --version` and `riverpup help` move nothing. A build run from a
source checkout moves nothing in the account's real home.

## 3. The rest

- **The engine.** The new app finds the old engine through `serve.json`, stops
  it and starts its own, as after every update. Lanes and their agents run in
  tmux and are not touched.
- **MCP.** A server registered as `worktrees` in Claude, Codex or pi is
  treated as ours and keeps working, as do `mcp__worktrees__*` permission
  rules. New setups register `riverpup`.
- **Variables.** `WORKTREES_*` is read beside `RIVERPUP_*` until 1.10.0.
- **Going back** to 0.62.0 or 0.63.0 finds everything through the links.

## 4. What is not automatic, or not kept

- **The app's file name** stays `worktrees.app` on a Mac that had Worktrees,
  so its Dock label, its login item and the local network prompt say
  "worktrees"; the menu bar and the window say Riverpup, and Spotlight finds
  it under both names. The name is kept on purpose. Measured on a macOS
  desktop (2026-12-24): with the file renamed to `Riverpup.app`, the Dock icon
  becomes a question mark that opens nothing and the login item loses its
  path, and a link left at the old name mends neither. On Linux an in-app
  update keeps `worktrees.AppImage`, and `install.sh --with-app` renames it.
- **The Dock icon** stays the old one after an in-app update until the app has
  been closed and opened once.
- **macOS permissions.** Notifications are kept per bundle identifier, so
  macOS asks once more. Files, other apps' data and the local network are kept
  per signature, and releases are signed ad hoc, so macOS may ask for those
  after any update, this one included.
- **Three things about the window** start fresh, because WebKit keeps them by
  bundle identifier: the last view, the workspace each lane was shown in, and
  how each document was viewed. Settings are in a file and come along.

## 5. Checks

- `make update-check` (`scripts/riverpup-update-check.sh`) makes a real
  install of an old release, with a project, a profile, a live lane, a chat, a
  paired device, a passkey and an approved Claude app, then updates it each
  way, breaks each step in turn, and goes back.
- `test/rename.bats` and the tests in `dirmove.rs` cover the move.
- `test/install.bats` covers `install.sh`.
