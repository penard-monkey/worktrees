# Riverpup

**A lane for every work stream.** Riverpup is a desktop app and CLI for working
on several branches at once. Use Claude Code, Codex, pi, Kimi Code, or a plain
shell. The command is `riverpup`. Coming from Worktrees? It is the same
app with a new name, and an update carries everything over ([Coming from
Worktrees](#coming-from-worktrees)).

A **lane** is a git worktree with its own tmux session. Its session, state,
and plan stay with it while it sits idle and when you switch branches.
The lane takes its name from its first branch unless you pass `--name`.
The base checkout, `(main)`, is a lane that never has a worker.

A **worker** is one agent run on one brief in a lane. It works on this machine
only, commits on its branch, reports, and finishes. The lane stays. Each lane
can have one worker at a time.

A **nest** is a lane a worker creates. Riverpup shows it under that worker's
lane. It has its own worker, which can start more nests at any depth. Each
worker reports to the nearest lane above it with a running worker, or to
`(main)` if none is running above it. Riverpup keeps track of those links.
On disk, all the branch lanes are siblings under `.worktrees/`.

```
riverpup new feat/checkout          # create a lane on a new branch
riverpup ls                         # what lanes exist, what's on them
riverpup switch feat/checkout-v2    # same lane, next branch (run inside it)
riverpup open feat-checkout         # reattach later
riverpup rm feat-checkout           # tear the lane down when it's done
```

Works in **any** git repo. No config required.

## Features

- **Keep parallel work in separate lanes.** Create or check out a branch,
  reopen its session, and switch that lane to the next branch when the work
  ships. Keep the directory, installed dependencies, and saved agent history
  through branch changes. Tmux agent sessions keep running when you quit the app.
- **See all your projects and agents.** Add an existing repository, create a
  project, or clone from a git URL. The desktop workspace groups lanes by
  activity and lifecycle, with working, waiting, and finished indicators,
  branch divergence, dirty files, names, pins, and notes. A Home view, quick
  switcher, and back/forward history help you resume work.
- **Choose the agent for each lane.** Claude Code, Codex, pi, and Kimi Code
  have dedicated integrations for launch, resume, models, activity, and
  MCP setup. Run one agent at a time in a lane, with a separate
  saved conversation for each. Custom AI commands are also supported.
- **Chat with the agent or use its terminal.** Read replies and tool calls as
  a chat, answer the agent's prompts and send it lines from there, or switch to
  the terminal for the same session.
- **Work beside the agent.** The embedded agent terminal attaches to tmux.
  Add named shell tabs, search terminal output, and open file paths at a line.
  Arrange the agent, navigation, reference panels, and lower terminal by
  dragging; keep panel choices per lane and choose light or dark themes.
- **Read the work behind a branch.** Browse files with change markers, view
  diffs, render Markdown, inspect source and images, or expand a document into
  reading mode. Edit Markdown in the app with a check
  for concurrent file changes; open other code in your preferred editor.
  The Docs tab indexes a lane's documentation and shows how far its branch
  is behind the project's base. Open docs in the browser viewer for rendered
  Mermaid diagrams.
- **Give agents a brief and follow their plans.** Launch a worker on a written
  brief; the Plan tab shows its goal, current phase, checklist progress, and
  source document. Opt into Riverpup planning or point it at an
  existing plan. Apply shared agent instructions and close-out guidance to a
  project, with a review lane for the proposed instruction changes.
- **Coordinate agents through MCP.** Agents can inspect lanes and plans,
  report to another lane, wait for work or replies, and show you files.
  Enable mutation tools to create and reopen lanes, re-brief workers,
  manage their sessions, register projects, and organize named workspaces.
  Cross-project visibility and actions are opt-in.
- **Configure Claude for each project.** AI profiles select Claude's rules,
  skills, MCP servers, model, and settings separately from your normal terminal
  setup. Install skills from a local folder or a Git repository, pin Git
  installs to a commit, and assign a profile per project.
- **Track pull requests.** For GitHub projects, see a branch's PR, checks,
  review state, conflicts, and recent merges in the header and Pull requests
  tab. Requires an authenticated `gh`; PR tracking reads status and opens
  GitHub for actions.
- **See usage and share the machine.** Read Claude, Codex, and Kimi plan usage
  and reset times. Configurable launch guards can hold new agents when a
  plan window is nearly spent, too many agents are running, or memory is low.
  Machine-wide job slots queue heavy builds and tests across projects.
- **Set up each lane consistently.** Optional `.worktrees.toml` declares
  files to link, copy, or template, port allocations, Compose naming, and
  documentation paths. Project settings and `doctor` expose drift and repair
  options. Courier sync can move projects through a mounted drive using
  rsync, with a preview and optional Claude conversations.
- **Drive a paired host.** Turn on remote access for a private network or
  Tailscale address, pair another machine, and use its projects, files, and
  terminals from the desktop app or CLI. Settings manages hosts, pairing,
  device permissions, expiry, and revocation. Connections use pinned mutual
  TLS; a hash-chained audit log records changes and refusals. Remote access
  starts off, and quitting an app-owned engine ends remote access.

## Desktop app

The native Tauri app runs on **macOS and Linux**. It connects to
`riverpup serve`, the engine on that host, and finds or starts it for you.
The CLI uses the same Rust core, so both work with the same git worktrees,
tmux sessions, and declared state. The window can also connect to a paired
remote host.

Create a lane, then talk to its agent in a **chat** or work in its
**terminal**; both are the same tmux session, and the Chat / Terminal switch
above the agent is one click. Read the plan and changes, switch branches, and
remove the lane when you are finished. Agent terminals attach to tmux, so
their sessions survive quitting the app.

The chat shows the conversation as messages: the agent's replies rendered as
Markdown (lists, inline code, highlighted code blocks) and the tools it called
as chips with what they touched. When the agent stops to ask something, a
permission or a question with options, the prompt appears in the chat with its
choices, and you pick one and send it without leaving the chat; "Answer in the
terminal" is there when you would rather. Type a line in the composer to send
it to the agent.

<p align="center">
  <img src="docs/media/desktop-flow.gif" width="820" alt="Answering a question from the chat, sending a line, reading the reply with its tool calls, then switching to the terminal">
</p>

<p align="center"><sub><i>Answer a question → send a line → read the reply → switch to the terminal. Recorded headlessly against the built-in mock harness, with an invented conversation; the real app runs your AI CLI in tmux.</i></sub></p>

A lane's chat, with the agent's last reply and a question waiting for an answer:

<p align="center">
  <img src="docs/media/desktop-chat.png" width="820" alt="Riverpup desktop app — a lane's chat with a Markdown reply and a question to answer">
</p>

The terminal is still there, attached to the same session:

<p align="center">
  <img src="docs/media/desktop-terminal.png" width="820" alt="Riverpup desktop app — the same lane's terminal view">
</p>

Every lane, grouped by how active it is, with a Home panel to resume where you left off:

<p align="center">
  <img src="docs/media/desktop-overview.png" width="820" alt="Riverpup desktop app — Home panel and workspace overview">
</p>

Install it alongside the CLI on macOS or Linux (`WORKTREES_INSTALL_APP=1`, or
answer the installer prompt; from a clone, `make install-app`) — see
[Install](#install).

### Remote hosts and devices

Remote access is off until you enable it in Settings → Remote and choose
one of the host's private addresses. Settings → Remote → Pair a device asks
which projects and capabilities to grant, then shows a QR code and pairing
link. On the other computer, paste the link into Settings → Remote (This window
drives), compare
the six-digit code on both screens, and allow the pairing at the host.

A paired window can browse the granted projects and files and attach to their
terminals. Device settings at the host let you rename, disable, revoke, or
change a device's scope and expiry. Turning remote access off closes all device
connections and the pairing window. To keep serving after the desktop app
quits, run `riverpup serve` yourself.

Connections use pinned mutual TLS. A hash-chained audit log records mutations,
refusals, and terminal attachments without storing the text you type. Network
discovery is currently macOS-only; on Linux, use the host's address code when
its address changes. Actions that require opening a path on the window's own
computer, such as launching an external editor, are unavailable for a remote host.

## Install

Fresh machine (installs the latest release to `~/.local/bin`):

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | bash
```

Teams should pin a release for reproducibility. Setting the version is the
form that works for every tag:

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/v0.29.0/install.sh | WORKTREES_INSTALL_VERSION=v0.29.0 bash
```

For tags after v0.29.0 the tagged script installs its own release on its own,
so `…/vX.Y.Z/install.sh | bash` is enough. The app can also install another
release, including an older one, from Settings → Updates, where one Update
brings the app and the CLI to the same release.

**Going back** to a release from before 1.0, when Riverpup was Worktrees, works
the same way on macOS, and your projects and settings are there. The app offers
it with the AppImage too, but that has not been tested. The CLI `riverpup` stays
installed beside the older `worktrees`. With the .deb the app does not offer it,
because the two packages exclude each other; download the older `.deb` from its
release and let apt swap them:

```sh
sudo apt install ./worktrees-app-*.deb
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/v0.63.1/install.sh | WORKTREES_INSTALL_VERSION=v0.63.1 WORKTREES_INSTALL_APP=0 bash
```

The installer fetches the prebuilt binary for your platform (macOS/Linux,
x86_64/arm64); with no match, or `WORKTREES_INSTALL_FROM_SOURCE=1`, it builds
from source with `cargo`.

It also **offers the desktop app**, checksum-verified. On macOS that is
`Riverpup.app` → /Applications (the bundle's quarantine attribute is
removed when you opt in; a `worktrees.app` from before 1.0 is updated under
its old name, so its Dock icon still opens it); on Linux, the AppImage →
`~/Applications/Riverpup.AppImage`, with a desktop entry so it shows up in
your launcher. Releases also have a `.deb` (x86_64/arm64) for
`sudo apt install ./riverpup-app-*.deb`, which installs the app as
`riverpup-app` and pulls in the distro's tmux and git. Non-interactive runs
skip the prompt — opt in/out explicitly:

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | RIVERPUP_INSTALL_APP=1 bash
```

Since v0.44.1, macOS releases are ad-hoc signed as a complete app bundle, with
signature verification required before publication. They are not notarized:
a browser download may still prompt that Apple cannot verify the developer.
The installer handles quarantine when you opt into the app installation.

From a clone, `make install-app` builds the app locally and installs it to
/Applications (ad-hoc signed, without download quarantine) — or, on Linux,
the AppImage to `~/Applications`.

The app carries its own copy of the CLI, built from the same commit
(`Riverpup.app/Contents/MacOS/riverpup`; `usr/lib/Riverpup/riverpup` in
the AppImage and the .deb), for the app's private use. It is not put on your
`PATH`: the `riverpup` you run in a terminal is still the one the installer
puts in `~/.local/bin`. tmux and git are always your system's own.

Or clone and build (`make install` compiles the release binary and symlinks it —
`git pull && make install` upgrades):

```sh
git clone https://github.com/penard-monkey/worktrees && cd worktrees && make install
```

Re-running the installer upgrades. `install.sh --uninstall` removes the binary
(your repos' worktrees and tmux sessions are untouched, and so is a Worktrees
`worktrees` command).

## Updating

Re-running the installer **is** the updater — it resolves the latest release,
prints the old → new version, verifies the checksum, and replaces the binary
in place:

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/main/install.sh | bash
riverpup --version   # confirm
```

Roll back (or hold) a version by pinning the release tag:

```sh
curl -fsSL https://raw.githubusercontent.com/penard-monkey/worktrees/v1.0.0/install.sh | RIVERPUP_INSTALL_VERSION=v1.0.0 bash
```

The same re-run updates the desktop app when you opt in (`RIVERPUP_INSTALL_APP=1`
or answer the prompt); quit + reopen the app to pick up the new version.
Riverpup's installer installs only Riverpup releases: a `v0.*` tag is a
Worktrees release, and it says so.

From a clone instead: `git pull && make install` (note: `make install` symlinks
the clone's release build — later `cargo build`s in that clone update it too.
For a frozen copy, `make install-copy`, which copies `target/release/riverpup` to
`~/.local/bin/riverpup`).
App from a clone: `git pull && make install-app`.

Updates never touch your repos' state: worktrees under `.worktrees/`, the
declared store (`.worktrees.places.json`, schema-versioned), tmux sessions, and
your user configuration all survive binary swaps. Running tmux sessions keep
running — the CLI attaches to tmux, it doesn't own it.

**Requires:** git ≥ 2.23 and tmux (≥ 1.9 recommended). The installer requires
tmux; worktree-only CLI use is available with `new --no-tmux`. Prebuilt binaries
for macOS + Linux (x86_64/arm64); building from source needs a Rust toolchain.
Install and sign in to your chosen agent CLI separately.

## Coming from Worktrees

Riverpup is Worktrees with a new name. Update from the app (Settings →
Version) or with `install.sh`, and there is nothing else to do: projects,
settings, profiles and their logins, workspaces, ideas, paired devices,
passkeys and web access are all there.

- **Folders.** The first start renames `~/.config/worktrees`,
  `~/.cache/worktrees` and the app's own folder, and leaves a link at each old
  path, so an older version opens the same files. `~/.local/share/worktrees`
  and `~/.local/state/worktrees` keep their names.
- **The command.** `worktrees` still runs, as the same program as `riverpup`.
- **MCP.** The server you registered as `worktrees` keeps working, and so do
  permission rules that name `mcp__worktrees__*`. Settings can rename it.
- **Variables.** `WORKTREES_*` is read as `RIVERPUP_*` until 1.10.0.

## Commands

```
riverpup new <branch> [base]          create a lane (one agent pane, --spare adds a shell)
riverpup new <branch> --name <topic> name the lane independently of the branch
riverpup co   <branch>                checkout a REMOTE branch (fetch if needed)
riverpup switch [<worktree>] <branch> [base]    move a lane to another branch
riverpup open <name>                  reopen a lane's tmux session
riverpup close <name> [name...]       end the tmux session (worktree stays; also: main)
riverpup ls [--json]                  list lanes and their state (--json: machine-readable)
riverpup rm <name> [name...]          remove lanes and move their nests up one level
riverpup run --slot gate -- <cmd>     run a heavy job once one of the machine's gate slots is free
riverpup slots                        each slot's capacity, where it comes from, who holds and waits
riverpup                              (no args) → ls
```

Additional workflows (see `riverpup help` for options):

| Commands | Purpose |
|---|---|
| `projects`, `clone` | Register, organize, or clone projects. |
| `status <name>`, `doctor [<name>]` | Inspect a lane's health or project configuration drift. |
| `init`, `relink`, `provision` | Suggest project config, apply declared files, and allocate worktree ports. |
| `show <file>[:line]` | Open a file in the desktop viewer. |
| `plan`, `guide`, `rules`, `agent-setup` | Resolve plans and set up shared agent instructions. |
| `skills` | Manage the skills used by Claude AI profiles. |
| `mcp --install [--ai codex\|pi\|kimi]` | Connect the Riverpup MCP tools to an agent (Claude by default). |
| `sync push`, `sync pull`, `sync status`, `sync hubs` | Transfer projects through a mounted hub; list and choose hubs. |
| `serve`, `serve remote`, `serve pair` | Run the host engine and manage remote access or pairing. |
| `remote pair`, `remote hosts`, `remote use`, `remote call`, `remote readdress`, `remote forget` | Pair with, select, use, readdress, or forget another host. |

`new`/`co`/`switch` are do-what-I-mean: reuse an existing lane, check out an
existing local **or** remote branch (fetching it first), or create a new branch
off `[base]` (default `main`). `origin/feat/x` is accepted and normalized to
`feat/x`. If a branch already lives in a differently named lane (after a
`switch`), `new`/`open` find and reuse that lane instead of failing.

Flags:

| Command | Flags |
|---|---|
| `new`/`co`/`open` | `-r/--resume` (append the AI resume flag) · `--ai <cmd>` (AI pane command for this run) · `--model <m>` (the agent's model for this launch) · `--force` (launch despite an advisory refusal — see below) · `--spare` (add a spare shell as pane 1; for `new` it runs the detected install there — without it the install is printed as a `then:` hint) · `--no-spare` (accepted, and the default: single pane) |
| `new`/`co` | `--no-install` · `--no-tmux` · `--no-attach` · `--no-fetch` · `--name <topic>` · `--brief <text>` (write the agent's task to `.planning/brief.md` and launch the selected agent on it) |
| `open` | `--brief <file>` (re-brief: rewrite `.planning/brief.md` from the file, `-` for stdin, and start the agent on it even where it has run before — a plain `open` sends the brief's opener only on an agent's first launch there, and says so when it does not; refused while the lane's session is running) |
| `switch` | `--force` (despite uncommitted changes) · `--no-fetch` · `-y` |
| `rm` | `--branch` (delete the branch too) · `--force` · `-y/--yes` |
| `run` | `--slot <name>` (required; `gate` for gates, builds and full test runs) · `--slots N` (this call's capacity only) · `--timeout SECS` (give up with exit 75, running nothing) |
| `slots` | `--json` · `set <name> <N>` (write `[slots] <name>` to your `config.toml`; `default` sets every name the table does not list) · `unset <name>` (remove it: the slot falls back to `default`, else the machine's) |

**Heavy jobs share the machine.** `riverpup run --slot gate -- <cmd>` waits
until one of the machine's gate slots is free, across every project, so workers
that start their gates together do not run them all at once. How many slots
there are is yours to set in `~/.config/riverpup/config.toml` (`riverpup
slots set gate 3`, or Settings → Agent policy → Heavy jobs). With nothing set it is
sized from the machine: the lower of its performance cores divided by three and
its memory in GiB divided by ten, from 1 to 4. `riverpup slots` says which.

**Riverpup checks usage limits before starting an agent.** Claude and
Codex report how much of the current usage window is left. If either warns
that its window is nearly spent, Riverpup shows the percentage and reset
time and pauses that launch. The lane, branch and brief are ready. You can
wait for the window to reset or choose **Launch anyway**. To override the
check once from the CLI, run `riverpup open <slug> --force`. In MCP, pass
`force: true`.

Set the threshold in Settings → Agent policy → Usage limits or in
`~/.config/riverpup/config.toml` (a repo's `.worktrees.toml` cannot set it):

```toml
[quota]
gate = false            # never refuse a launch on usage
weekly_warn_pct = 90    # weekly windows refuse at >= 90%, whatever the provider grades
```

The percentage applies to weekly windows only; the 5-hour window keeps the
provider's grade unless the gate is off. Both are read at launch time, so a
change reaches the next launch everywhere, running agents' MCP servers
included.

It fails open in every direction — no reading, an unreadable one, a provider
with no allowance to report, or `--no-tmux` (no agent starts at all) and the
launch simply proceeds. It is deliberately not a burst limiter: workers bill
after their first turns, so eight started at once are all admitted and the gate
first speaks once the window is already spent. `RIVERPUP_USAGE_PROBE=off`
switches the gate off entirely (the app's usage meter keeps reading). The check
costs a launch one reading of the provider's usage — usually cached, but on a
network that hangs rather than fails it can hold a `new` for up to ~15s
(Claude's GET) or ~13s (Codex's probe) before failing open; `--force` skips
the reading altogether, and so does `gate = false`.

Guards you'll be glad exist: dirty worktrees refuse to `switch`/`rm` (override
with `--force`); a stale *unregistered* dir under `.worktrees/` is never treated
as a worktree (git would silently operate on your main checkout); `switch` from
inside lane A targeting lane B asks first. A mistyped lane name can't
silently mint a junk branch.

From `(main)`, `riverpup place under <name> <target>` moves a lane in the
sidebar. Use `--top` in place of the target for the top level or `--reset`
to return it to its original position. This changes only where the lane is
drawn. The worker still reports to the same lane.

## The tmux layout

Each lane gets a session named `<prefix>-<slug>`: pane 0 launches your AI
CLI through an interactive shell (so shell aliases resolve), and that is the
whole session by default. `--spare` adds pane 1, which runs the detected
package-manager install (pnpm/bun/yarn/npm, by lockfile) and drops to a shell;
without it `new` prints the install command as a `then:` hint. Sessions are reused, never duplicated — `open` finds a session already
living in the worktree even under a different name.

## JSON output

`riverpup ls --json` (or `RIVERPUP_JSON=1 riverpup ls`) emits a machine-readable
snapshot instead of the table — for editors, scripts, and tooling. The human `ls`
output is byte-for-byte unchanged. Shape (`schema_version` 1):

- a wrapper `{schema_version, repo, prefix, places_file, places:[…]}`;
- the **main checkout first** (`slug:"(main)", is_main:true`), then each lane in
  the same recency order as the table;
- per lane: `slug, path, branch` (null when detached, with `detached:true`),
  `dirty, dirty_files, ahead, behind, upstream` (`ahead`/`behind` compare with
  the project's base ref; `upstream` names the branch's tracking ref),
  `created, created_epoch, last_commit_epoch, last_commit_subject,
  tmux_session:{name,up}, claude_session_present, install_cmd`, and `lifecycle_effective`.

All state is derived live on every call — nothing is cached. `stack` and `declared`
are reserved (null for now). No `jq` required to produce it.

## Configuration

Precedence: **flag > environment > user config > default.** User config lives at
`~/.config/riverpup/config.toml` (respects `$XDG_CONFIG_HOME`). The original
`~/.config/riverpup/config` file remains a fallback, key by key. Configuration
is parsed as data.

| What | Flag | Env | Config key | Default |
|---|---|---|---|---|
| AI pane command | `--ai <cmd>` | `RIVERPUP_AI_CMD` | `ai_cmd` | `claude` |
| AI resume argument (`-r` appends it) | — | `RIVERPUP_AI_RESUME_ARG` | `ai_resume_arg` | Claude: `-r`; Codex: exact session (override ignored) |
| Session/name prefix | — | `RIVERPUP_PREFIX` | `prefix` | repo dir name |
| Codex permissions (`ask`, `auto-review`, `full`) | — | `RIVERPUP_CODEX_PERMISSIONS` | `codex_permissions` | `auto-review` |

```toml
# ~/.config/riverpup/config.toml
ai_cmd = "codex"
```

- `ai_cmd = "none"` (or `--ai none`) → pane 0 is a plain shell, no AI.
- `RIVERPUP_CLAUDE_CMD` is honored as a **deprecated** alias of `RIVERPUP_AI_CMD`.
- Every variable is also read under its name before Riverpup, `WORKTREES_*`;
  when both are set, `RIVERPUP_*` wins.
- A repo can pin its prefix with a committed `.worktree-prefix` file (one line);
  the env var wins over it.
- Pane 0 hands the command to your `$SHELL -ic` — aliases work; assumes a
  POSIX-ish (bash/zsh/sh) login shell.

- The app's Settings → Codex → Permissions overrides env and config for
  launches the app makes; the CLI (and MCP `create_worktree`) use env/config.
  `auto-review` is `--approve-for-me` plus a sandbox that can also write the
  repo's git common dir (so `git commit` works in a worktree — that includes
  `.git/hooks` and `.git/config`) and reach the network.
- Every Codex launch also passes `-c project_doc_fallback_filenames=["CLAUDE.md"]`,
  so a CLAUDE.md-only project briefs Codex without a repo change.
  `riverpup agent-setup` checks the default branch and can make AGENTS.md the
  one instruction file (CLAUDE.md becomes an `@AGENTS.md` stub) on a local
  `agent-instructions` branch (`fix --push` also pushes it and opens the PR),
  and link your `~/.claude/skills` into `~/.agents/skills` where Codex looks.
- `riverpup rules apply` writes Riverpup's way of working into the repo,
  for every agent including ones Riverpup did not start: a managed block at
  the end of AGENTS.md (branch work, MCP tools, planning, finishing), the
  `close-out` skill, and a `.claude/close-out.md` that is the repo's to edit.
  Same local branch, same layout fix; `rules status` says whether it is
  current, and a re-apply updates the block in place without touching
  anything outside its markers. MCP: `rules_status`, `apply_rules`.

Examples: `--ai claude`, `--ai "claude --model opus"`, `--ai codex`,
`--ai pi --model <backend/id>`, `--ai kimi`, `--ai opencode`, `--ai none`.

Claude, Codex, pi, and Kimi can all be configured, but each lane runs one
agent session at a time. Switching agents closes the current managed
tmux session before opening the other; each agent keeps its own saved
conversation. Configure them in their own Settings pages. The New lane
dialog offers the available agents and preselects Settings → Agents →
Default agent. Entering an existing lane keeps its running agent.
The default is used when no agent is running. Changing the default does not
stop a running session. The CLI keeps its
`ai_cmd` default and accepts `open <lane> --ai claude|codex|pi|kimi` and
`close <lane> --ai claude|codex|pi|kimi`. An unqualified `close` closes all managed
agent sessions. Codex resumes the newest interactive conversation started in
that exact lane with `codex resume <session-id>`, excluding subagents and
scripted runs. Without a matching conversation it starts fresh. The generic
resume-argument override does not apply to Codex: its `--last` selector can
include sibling worktrees, so Riverpup always names the session explicitly.

Codex sessions launched by Riverpup require ChatGPT account sign-in. Run
`codex login` once and complete its browser flow; `codex login status` shows
the active method. Riverpup uses Codex's saved credentials and does not ask
for or store an OpenAI API key. If Codex is currently signed in with an API
key, sign out with `codex logout` and sign back in with `codex login` before
opening it from Riverpup.

Connect the Riverpup MCP tools in the agent's Settings category, or run
`riverpup mcp --install --ai codex` (or `pi` / `kimi`). The unqualified MCP setup
command still targets Claude. The MCP `create_worktree` tool accepts an optional
`provider: "claude" | "codex" | "pi" | "kimi"`; without one it uses the project's AI command.
`open_place` (with `--mutations`) starts the agent in a lane that already
exists; with `brief`, it re-briefs the lane as `open --brief` does.

In MCP, `list_places` lists your lanes and `place_status` describes one.
Agents in different lanes of one project can talk through the same server.

- `report` sends a message. Set `to` to name a recipient or `reply_to` to
  answer a message. By default, a worker reports to the nearest lane above it
  with a running worker, then to `(main)` if none is running above it.
  Workers started by a workspace chat or idea conversation report to it
  while it runs.
- `messages` reads what was sent to your lane. `wait` blocks for up to two
  minutes until another lane's agent goes idle or a message arrives.
- With `--mutations`, `send` types a line into another lane's Codex, pi, or
  Kimi session. It labels the sender and avoids interrupting an approval.
  For Claude, it returns the session name to use with Claude's `SendMessage`.

The server identifies the sender by the lane the agent is working in.
Messages live in the repository's shared git data, untracked, and expire
after a week. Anything running as your user can write to that log.

## Compatibility notes

- macOS: stock `/bin/bash` 3.2 is fully supported (CI runs the whole suite on it).
- `.worktrees/` is added to `.git/info/exclude` automatically — worktrees never
  show up as untracked files.
- `rm` deletes the worktree and its tmux session; the **branch survives** unless
  you pass `--branch`.

## Development

Install the `riverpup` CLI first to use the shared job slots for builds and tests.

```sh
git clone --recurse-submodules https://github.com/penard-monkey/worktrees
cd worktrees
riverpup run --slot gate -- make check           # lint + bats suite
riverpup run --slot gate -- make test-real-tmux  # real-tmux integration tests
```

Tests are bats-core (vendored as submodules); the suite fakes tmux with a PATH
shim so every pane command is assertable, and CI runs ubuntu + macos, the latter
twice — once under stock bash 3.2.

### Running the desktop app from source

The app is Tauri, so `cargo` is driven for you — there is no `cargo run`. Node
must match `.nvmrc` (pnpm 11 refuses anything older), and dependencies are
installed once per clone:

```sh
nvm use                      # or any node >= the version in .nvmrc
(cd app && corepack pnpm install)   # first time only
riverpup run --slot gate -- make dev-app
```

`make dev-app` runs the app in the sandbox (`app/scripts/sandbox.sh --app`):
its own identifier, settings and tmux server, so it cannot touch your real
sessions. A build that is not an installed release refuses to start as the
real app.

Run **`corepack pnpm`, from `app/`** — not a bare `pnpm`, and not
`pnpm --dir app` from the root. From the root, corepack fixes its version from
the current directory's `package.json` before pnpm reads the flag, and the root
has none, so you get `ERR_PNPM_BAD_PM_VERSION` against the `pnpm@11.5.2` pin.
And a bare `pnpm` may not exist at all: nvm installs it per node version, and
the version `.nvmrc` pins ships only `corepack node npm npx`, so `nvm use` can
take `pnpm` off your PATH. corepack comes with node and is always there. The
`make` targets do both for you.

That builds the `app` crate and serves the frontend on **port 1420**, with hot
reload on the TypeScript/CSS side; a Rust change rebuilds and relaunches the
window. Real git and tmux are used, so it acts on whatever projects you have
registered.

To work on the UI alone — no Rust build, no tmux, fake backend — use the mock
harness, which runs the real `App.tsx` against fixtures in a plain browser:

```sh
cd app && corepack pnpm dev:mock --port 1425    # any port but 1420
```

Both are development loops. To actually *use* a locally built app, see
`make install-app` under [Install](#install) — that produces the bundle and puts
it in `/Applications`.

### Scripts

These scripts live in `app/scripts/`:

| Script | What it does | Touches |
|---|---|---|
| `sandbox.sh` | Builds the current branch and hands you an isolated Riverpup to test it in. `--app` launches the desktop app against it. | a scratch repo, or one you name with `--repo` |
| `staging.sh` | Keeps a lane on the `staging` branch up to date with origin and built, and launches `sandbox.sh --app` from it. `--watch` does the pulling and building every 10 minutes. | its own lane (`.worktrees/staging`) |
| `record-readme.sh` | Regenerates the README's desktop media (`docs/media/desktop-*.{gif,png}`: the chat, terminal and Home views, and a chat flow). | nothing — mock harness |
| `shoot-profiles.sh` | Regenerates the AI-profiles screenshots for `docs/ai-profiles.html`. | nothing — mock harness |
| `record-profiles.sh` | Regenerates that page's walkthrough clip (`walkthrough.mp4`). | nothing — mock harness |

The three media scripts drive the **mock harness** — the real `App.tsx` against
fixtures, in a plain browser — so they are deterministic and cannot touch your
projects. The Playwright driver beside each (`.cjs` for `record-readme`, `.py` for the others) is run by the `.sh`,
which starts the harness, waits for it, drives it, encodes, and cleans up.

`sandbox.sh` is the exception: it builds and runs the REAL binary, against a
scratch repo by default and against whatever you pass to `--repo` if you ask.

`record-readme.sh` needs Node, Chromium (`npx playwright install chromium`) and
`ffmpeg`; it installs the pinned `playwright` npm package into
`~/.cache/riverpup/` on first run. The other two need Python Playwright and
Chromium once — `pip install playwright && playwright install chromium` — plus
`ffmpeg` for the one that records video.

#### Testing a branch without disturbing an app you already have open

```sh
eval "$(app/scripts/sandbox.sh)"    # CLI: isolated env + a scratch repo
app/scripts/sandbox.sh --app        # …or the desktop app against that sandbox
app/scripts/sandbox.sh --clean
```

This matters more than it sounds. tmux session names are `<prefix>-<slug>`
derived from the repo, so **a second build computes the same name and attaches to
the session your open app is using** — closing it in one kills it in the other.
The sandbox takes a per-branch prefix (`sbx-<branch>-<slug>`), which both
prevents that and is how you tell them apart:

```sh
tmux ls | grep sbx-      # sandboxes, one prefix per branch
tmux ls | grep -v sbx-   # yours, untouched
```

It also isolates the AI-profile store and, with `--app`, overrides the bundle
identifier so the sandbox app gets its own `ui-state.json` instead of sharing
yours.

#### A sandbox that follows `staging`

`staging` is the integration branch for work that several developers iterate on
together before it is ready for a release (the Ideas working model, first).
Pull requests for that work target `staging`; CI runs on them and on every merge
into it; `main` stays releasable, and `staging` is merged into `main` when the
work is ready. Nothing is ever released from `staging`.

Each developer keeps a sandbox on it:

```sh
app/scripts/staging.sh --app       # pull staging, build if it moved, launch the sandbox app
app/scripts/staging.sh             # (--update) just pull and build
app/scripts/staging.sh --watch     # …every 10 minutes, so --app launches at once
app/scripts/staging.sh --unwatch
app/scripts/staging.sh --clean     # sandbox.sh --clean, for staging's sandbox
```

It works in a lane of its own, `.worktrees/staging` (made with `riverpup new
staging --no-tmux --no-install` the first time), and updates it with `git fetch`
and `git merge --ff-only origin/staging`. That lane holds no work: with local
changes or local commits the update refuses and says which. A commit it has not
built yet gets the fresh-worktree bootstrap (submodules, `corepack pnpm install`
in `app/` under the `.nvmrc` node) and `cargo build --release -p worktrees-cli`
in the `gate` slot. `--app` then runs `sandbox.sh --app` from the lane, so the
app, its config dir and its tmux prefix are the sandbox's (`sbx-staging`), with
`DISABLE_AUTOUPDATER=1` set. `--branch <b>` follows another branch.

`--watch` (macOS) installs a launchd agent,
`~/Library/LaunchAgents/com.riverpup.desktop.staging.plist`, that runs the
update when installed and every 10 minutes after, logging to
`~/.cache/riverpup/staging/staging.log`. It also unloads and removes the agent
Worktrees' staging.sh installed (`net.casadelvalle.worktrees.staging`), which
`--unwatch` removes too. It **only pulls and builds**: it never
starts, stops or relaunches an app, and it skips its turn while a sandbox app
launched by `staging.sh --app` is open (a merge under a running `tauri dev`
would rebuild and relaunch the window by itself), so a new `staging` reaches
the app the next time you launch it. On Linux there is no agent; run
`staging.sh` from cron or a systemd timer if you want one.

## Documentation

- [AI profiles](docs/ai-profiles.html) — Claude rules, skills, MCP servers, and models.
- [Changelog](CHANGELOG.md) — release history and feature details.
- [Decisions](docs/adr/index.md) and [proposals](docs/proposals/index.md) — design
  context; check the implementation and changelog for what has shipped.
- [Roadmap](ROADMAP.md) — deferred work and known follow-ups.

## License

MIT
