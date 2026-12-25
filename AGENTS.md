# worktrees — working notes for Claude

One git worktree per branch, one tmux session per worktree. A worktree is a
durable LANE; a branch is work that flows through it. Full design docs:
DESIGN.md (app), MIGRATION.md (bash→Rust history).

## Architecture

- **One engine**: `crates/worktrees-core`. The CLI (`crates/worktrees-cli`,
  binary `worktrees`) uses it in-process, and so does `worktrees serve`, which
  hosts the command layer (`crates/worktrees-api`). The Tauri app
  (`app/src-tauri`) is serve's CLIENT — one engine per host: its shim finds or
  starts serve (`engine.rs`) and keeps only the window, the client-local
  commands and `host::boot`. The legacy bash engine is retired.
- git/tmux are **shelled out** on purpose (faithful port; keeps the bats
  fake-shim harness intercepting the compiled binary). Don't switch to libs.
- **Every tmux call goes through `tmux::tmux()`, which adds `-N`** (tmux ≥ 3.2,
  feature-detected); only `new-session` uses `tmux_launch()`. A client that may
  start a server, meeting a refused or missing socket, unlinks it and starts a
  SECOND server, orphaning every session in the first (2026-10-07). A spawn
  that cannot use the wrapper (the app's pty attach) adds `no_start_args()`.
- State split: **derived** (live git/tmux, recomputed) vs **declared**
  (`.worktrees.places.json` — lifecycle/pin/note, plain JSON, no DB).
  Terminals ATTACH to tmux, never own shells. Session name =
  `<prefix>-<slug>` with `.` → `-`.
- One version source: workspace `Cargo.toml`. The app crate + tauri.conf
  inherit it; `test/misc.bats` asserts the binary against it.
- **Riverpup (1.0) is Worktrees updated in place** (ADR 0005,
  `docs/proposals/riverpup-in-place.md`): an update leaves NO step to the
  user, and nothing may add one. The CLI is `riverpup`, and `worktrees` stays
  beside it as a HARD link (0.62.0's own update refuses a symlink there). The
  first start renames the config, cache and app folders and leaves a link at
  each old path (`worktrees_core::dirmove`); the data and state folders keep
  the name `worktrees`, because Claude keys logins and conversations by
  absolute path. Find a folder through
  `userdirs::config_root`/`cache_root`/`data_root`/`state_root`, never by
  joining a name. Read a variable through `worktrees_core::envname`
  (`RIVERPUP_X`, then `WORKTREES_X` until 1.10.0), never `std::env::var`. An
  MCP server registered as `worktrees` is ours too. A release carries
  `latest.json` and the old asset names (`legacy-assets.sh`): without them an
  installed Worktrees cannot update. `make update-check` runs the whole
  update from a real old release; run it after touching any of this.
  Wire and crypto names (`EXPORTER-worktrees-*`, `_worktrees._tcp`,
  `worktrees-pair:v1`) and the rules markers never change.
- **Agents (since #183): project → lane = a WORKSTREAM → agent = a claude
  session launched against a brief.** The brief is `.planning/brief.md` in
  the worktree (`ops::BRIEF_PATH`); claude opens on the fixed
  `ops::BRIEF_OPENER` and NEVER receives the brief via argv. Pane-0 claude
  gets `--name <full tmux session>` so claude's own cross-session messaging
  (`ListAgents`/`SendMessage`/`notify_when_idle`) addresses it — that is the
  bus, we do not build one. `worktrees_core::agent` reads
  `~/.claude/sessions/<pid>.json` for BOTH the nav dots and MCP `place_status`;
  keep them on that one reader. The orchestrator is `(main)`'s claude; one
  user-scope `claude mcp add -s user riverpup -- riverpup mcp --mutations`
  serves every repo (cwd discovery), and a PROFILE needs
  `worktrees_mcp_mutations` or its injected server is read-only.
  Across PROVIDERS the bus is the MCP message log (`worktrees_core::messages`,
  in the git common dir; `report`/`messages`/`wait`, `from` derived from the
  server's own lane) — Claude↔Claude still uses Claude's own messaging, and
  Codex activity for `place_status`/`wait` and the nav dots comes from ONE
  derivation, `worktrees_core::activity`.
  **Re-briefing an existing lane needs `open --brief` (MCP `open_place`
  with `brief`); a plain `open` never re-sends the opener.** The opener goes
  out on a harness's FIRST launch in a lane (`Adapter::never_launched`: it
  exists for a `new --brief` whose launch was refused), so rewriting
  `.planning/brief.md` and reopening started four lanes blank for an hour on
  2026-10-22, while every surface showed the brief as their plan. `open` now
  warns in that case (`ops::opener_plan`). A re-brief refuses a live session
  and writes nothing, because the opener reaches only a session the launch
  CREATES (`ops::session_to_reuse`): close it, or message the agent.
  **A `new` that REUSES a lane without `--brief` takes `open`'s rule too**
  (`ops::plan_opener`): that is the MCP `create_worktree` retry with `force`
  that a refused launch prescribes, and until 2026-11-05 it set the opener
  only for `--brief`, so the forced retry started Claude blank on the brief
  the refused call had just written.
  **No agent types into Claude:** MCP `send` refuses a Claude lane and names
  its session for `SendMessage` (`harness::Claude::send`). **The one
  exception is serve's `agent_send`** (iOS MVP S8), decided by the user on
  2026-10-23 so a phone's "send a line" reaches every harness one way. It
  PASTES into Claude's pane and submits (`prompt::submit_claude`), and only
  when the pane shows no prompt (a modal takes keys as its answer; the
  client is told to use `agent_answer`) and Claude's composer is EMPTY — read
  with `capture-pane -e`, because only the styling tells Claude's own text from
  a draft (`agent::body_is_claudes`): dim, or the greys its themes draw it in.
  The LIGHT themes draw even the idle `Try "…"` placeholder grey (240,
  `95;95;95`), not dim. Every theme draws a draft in the default foreground,
  measured in all seven (`claude-screen/2.1.351/themes/`); keep the greys to
  the measured values (`CLAUDE_GREYS`). Where the read still sees
  text, a KEYSTROKE WITNESS decides (`agents::composer_check`, owner's choice of
  2026-12-16, `claude-screen/2.1.350/composer/`): the host saw that box empty
  (`Agents::seen_empty`, memory only, 30 min, baseline read BEFORE the capture
  after 2 s quiet) and `#{session_activity}` has not moved since, so nobody
  typed it, and the send goes over it with the proof before Enter kept
  (`feed_claude_over`). Every host act that types or presses drops the record
  and moves the session's GENERATION as it starts and as it ends
  (`agents::Acting`); a baseline keeps its generation, so the lock-free
  `agent_prompt` read records nothing across an act (the host's keys move no
  `session_activity`). The same decision covers `agent_command`, `!`, `idea_send` and the wakes. Its text passes `harness::typed_line_ok`, the
  ONE rule MCP `send` uses too (no control or invisible format characters —
  Trojan Source — and no leading `/ @ ! #`). It is `instruct` (drive-class: step-up and the
  audit's DRIVE budget), the audit log gets the text's length and hash and
  never the text, and a device's send stamps `last_remote_send`. Its one
  sibling is `agent_answer_text` (brief of 2026-10-30, `feat/actionable-
  prompts`): the SAME paste (`AgentIo::paste` = `tmux::paste_into`), its OWN
  text rule (`harness::typed_answer_ok`, owner 2026-11-24, `fix/answer-
  leading-symbols`): the composer's character rule (one line, `LINE_MAX`, no
  control or invisible character) and ONE refused lead, `/`. `# ! @` open
  nothing in a field the prompt opened — measured on Claude 2.1.331 in the
  free-text row, a preview's notes and the Tab-to-amend field, where all four
  symbols only insert text (`claude-screen/2.1.331/answer-leading-symbols/`) —
  so an answer `#2. Also…` is an answer. The composer's rule (`typed_line_ok`)
  is for the composer and is not loosened. Codex's field is NOT measured (its
  trust prompt writes the user's config), so `typed_answer_for` keeps `@ ! #`
  refused for any harness but Claude, saying so. The client's `draftProblem`
  splits the same way (`chatmirror-check.mjs` holds it). `instruct` (AND
  `answer`, checked in the body: an amended "Yes"
  approves, so `instruct` alone must not reach it), length and hash, stamp —
  and only into a field the
  prompt itself opened and shows empty, each step proved before Enter. **The
  third, and the last a person drives, is `agent_command`** (owner's ask of 2026-11-04,
  `docs/proposals/chat-slash-commands.md`): a slash command from the chat,
  its own row because `typed_line_ok`'s leading-`/` refusal is the rule MCP
  `send` shares, and agents must never drive each other's commands — do not
  loosen that rule, and do not give MCP `send` commands. It types only
  `/<name>[ <args>]` for a name `agent_commands` lists for THAT session
  (`slash::resolve`; `!` and `#` refused as shell and memory), the arguments
  under `typed_line_ok`'s rules plus no `@` (Claude's file menu would take
  Enter); the same paste, lock, empty-composer and no-prompt checks as
  `agent_send`; and before Enter a fresh capture must show exactly the line
  and no `/` menu lighting ANOTHER name (`prompt::command_ready`: a pasted
  `/nested` lights `/sub:nested`). It is `instruct`, with `admin` checked in
  the body for the sensitive tier — or for an argument naming a sensitive
  command (`/loop 5m /login`); the audit gets the name and the argument's
  length and hash. **A `!` line rides the same row, never a fourth path**
  (owner's ask of 2026-12-12, `feat/chat-bang-shell`): the name `!`
  (`slash::SHELL`) with the command as its argument, typed as `!<command>`
  under `typed_line_ok`'s character rule with no leading-character rule
  (`harness::typed_shell_ok`: in shell mode `/ @ ! #` are the shell's text) and
  at most `slash::SHELL_LINE_MAX` (512) bytes, the size Claude does not fold
  into `[Pasted text #1]`. A paste led by `!` switches Claude 2.1.346 to shell
  mode by itself, and before Enter a fresh capture must show the shell box
  holding exactly the command, history ghost dropped (`prompt::claude_shell_box`,
  `submit_shell`, `claude-screen/2.1.346/bang/`). Sent mid-turn it is queued
  and runs when the turn ends (`queued`). Claude's alone, every other harness
  refused by name, and the body asks `admin` AND `stream` (a device's only
  other shell is a dock shell, `stream`); the audit records the name `!` and
  the command's length and hash. MCP `send` and `agent_send` keep refusing
  `!`. **`/model` is a trap in BOTH harnesses**: Claude 2.1.318's
  picker and Codex 0.160.1's effort list SAVE the pick as the default on
  Enter (`~/.claude/settings.json`, `~/.codex/config.toml`), and so does
  Claude's `/model <name>`; only their `s` is "this session only". The owner
  decided the chat is session-only: `prompt::answer_key` presses `s` there
  (`Key::SessionOnly`), `/model` takes no argument from the chat, and a Codex
  model with fewer than two effort levels (`models_cache.json`), which its
  first step would apply and save, is `host_only: saves` — refused to the
  console too, like `spends` and `elsewhere`. **Claude's model list draws the
  HIGHLIGHTED model's effort** under it (`◉ xHigh effort` on Opus, `◐ Medium
  effort (default)` on Sonnet 5.5), so the proof before `s` compares that
  row by shape (`prompt::model_body`); an e2e that picks the model in effect
  never moves it, which is how the owner's Sonnet pick reached "the prompt
  changed" (2026-11-04, `2.1.318/model-effort/`). **Claude 2.1.319's `6. More models  Show 8 more`
  row is not a model**: Enter on it expands the list in place (it becomes
  `Hide`, rows 7-14 follow), `s` and Space do nothing, and its footer is
  `Enter to expand`, so the list is not read while it is highlighted. It is
  out of the choices but in the walk's `order`, so a key count to a model
  below it crosses it (`2.1.319/model-effort/`). In a warm conversation `s`
  on another model brings Claude's "Switch model?", whose Yes reads the same
  after the saving Enter, so `prompt::claude` never reads it. The HOST knows
  what it pressed: `agent_answer`'s `s` on a model list, under the place lock,
  records (pane, session, model, `#{session_activity}` before the press) in
  `Agents::switched` — memory only — once a fresh capture shows the dialog for
  that same model (`prompt::read_switch`, `names_model`). Only beside a
  matching, young (120 s) record whose session has seen no client activity
  since is the dialog a prompt; any other screen, answer, send, command or
  interrupt drops it, and a restart, another model or a stale record leaves it
  the terminal's. The witness is `#{session_activity}` (`tmux::
  pane_activity`, read through the pane and refused for a grouped session or a
  linked window, whose other client's key moves only ITS session's value), NOT
  `#{client_activity}`: both move on a client's key
  and neither on the host's `send-keys`/`paste-buffer`, but a client's own
  value dies with the client, so a key followed by a detach passed for no
  activity. One-second resolution: no record when a client was active in the
  second of the press; the baseline is read BEFORE the capture that proves the
  list (read after it, a saving Enter typed in the gap was already in it).
  Residual, not closable without an atomic tmux step: a key typed between the
  last activity check and the Enter that answers the dialog. Answering uses the ordinary move, proof and Enter, and
  the record is consumed. Do not grow a fourth path that types into Claude. `idea_send` and
  `idea_answer_text` (phase S, C14, the owner's yes of 2026-11-11) are not a fourth: they are the
  same bodies (`agents::send_at`, `answer_text_at`) behind console-only rows for idea
  conversations, with the same rule, checks and audit record. **The engine's
  wake line is the one path with no person behind it** (the owner's yes of
  2026-11-27, `docs/proposals/workspace-chat-powers.md` §10,
  `worktrees_api::workspacewake`), a named exception and as narrow: serve's
  poll types ONE fixed line (`workspacewake::line`: a count and the senders'
  addresses, never a word of a message) into a live workspace chat, through
  `send_at`'s own body (`agents::wake_at`: the same lock, prompt and
  empty-composer checks, and `prompt::turn_shown` reading Idle on that same
  capture). Only while the poll sees the chat idle (not busy, no prompt, no
  fold), with the Workspace chats beta on (`beta_workspace_chats`, read from
  `ui-state.json`, never written), once per batch of unread messages, at most
  one try per chat per `WAKE_GAP_MS` (60 s), and only for a LANE's message:
  another chat's waits in the count, so chats can never wake each other in a
  chain. Each line is an audit record (`Audit::wake`: ids, count, length and
  hash), and nothing reaches a paired device. Do not widen it: no person's
  text, no other harness, no other trigger. **Its one sibling is the
  idea-conversation wake** (the owner's yes of 2026-12-07,
  `worktrees_api::ideawake`): the same kind of fixed line
  (`workspacewake::line_for("conversation", …)`: a count and the senders'
  addresses, never a word of a message), typed into an idle idea conversation
  when a LANE's report lands in its inbox (`worktrees_core::ideainbox`, in
  the workspaces engine half, which the conversation's file tools cannot
  read). It goes through `agents::wake_at`'s same lock, prompt and
  empty-composer checks, only with the Ideas beta on (`beta_ideas`, read,
  never written), once per batch, at most one try per conversation per
  `WAKE_GAP_MS`. A chat's or another conversation's message waits in the count
  and never wakes it. Each line is an audit record (`Audit::idea_wake`, kind
  `idea`: ids, count, length and hash), and nothing reaches a paired device.
  The engine wakes no lane but a project's `(main)` (below), whose wake
  only a lane of its own project triggers, and a chat cannot write to an idea
  inbox, so a chain the engine alone drives is at most lane → `(main)` →
  conversation → chat. Do not widen either. **The third is the `(main)`
  wake** (the owner's yes of 2026-12-15, `fix/wake-main-for-lanes`,
  `worktrees_api::mainwake`): serve's poll types ONE fixed line
  (`mainwake::line`: a count and the senders' addresses, and the lanes that
  stopped by name with one word each, `failed`, `ended without reporting` or
  `went idle without reporting`, never a word of a message or of an error)
  into a project's `(main)` Claude, the pane-0 Claude the agent rows find
  there (`agents::main_wake`), through `agents::wake_at`'s same lock, prompt
  and empty-composer checks and `turn_shown` Idle on that capture. `wake_at`
  refuses any lane but a Claude (`ERR_WAKE_NOT_CLAUDE`), for all three. Two
  triggers, no others: an unread message to `(main)` from a lane of THIS
  project (`mainwake::wakes_for`: a bare slug; a message from `(main)`,
  another project, a chat, an idea conversation or auto-clean waits in the
  count), and the unreported finish of a Codex, pi or kimi lane whose reports
  route to `(main)` (`finish_wakes`), read off the poll's `lanefinish` cache
  (`Watch::lane_view`), the ONE derivation the lane-notice hook and
  `place_status` read: done, failed or gone (`lanefinish::gone_turn` reads an
  exited lane's own file). A Claude lane's finish is left to its own
  `notify_when_idle`. Only while the poll sees nothing busy or waiting in
  `(main)`, with `wake_main` on (ON by default, the owner's choice; read from
  `ui-state.json`, never written, only `false` turns it off; Settings →
  Agents), once per batch, at most one try per project per `WAKE_GAP_MS`.
  Each line is an audit record (`Audit::main_wake`, kind `main`: the repo,
  count, length and hash), and nothing reaches a paired device. It works only
  while serve runs. Do not widen it: no other lane, no other harness, no
  other trigger, never a word of what a lane wrote. **So a transcript's newest user
  line is not always the person's.** Anything that reads "what the person
  asked" from one excludes, besides a turn with `turns::Turn.notice`
  (`turns::Notice`) or `.engine` (`turns::Engine`, an engine opener),
  `ops::BRIEF_OPENER`, any of the three wake lines (each starts with
  `workspacechats::WAKE_PREFIX` and ends `it needs no reply.]`) and MCP
  `send`'s label, which Codex, pi and kimi record as a user turn
  (`messages::send_label`, recognized by `messages::is_send_label`;
  `recap::is_persons` holds the list). The recap showed the wake line as
  "You asked" in the VM until it did (2026-12-09). `agent_interrupt`
  (`agents::agent_interrupt`, the chat's Stop and its Esc, `stopTurn` in
  `chat.ts`) is not one: it types no text, only ONE key,
  Escape, through `tmux::press` as `agent_answer`'s keys go, under the same
  place lock. It is `instruct` (step-up, the DRIVE budget, stamped like a
  send) and presses only on a fresh capture whose own status shows a turn
  running (`prompt::turn_shown`: Claude's `esc to interrupt` under its box,
  Codex's busy row or, while a reply streams and hides it, its rollout).
  It refuses a prompt (Esc cancels it), an idle agent (Esc arms Claude's
  `Esc again to clear`; two open rewind) and a draft (Claude then hides
  every hint). Proved on later captures, or `unconfirmed`, never pressed
  twice. **Its one exception is a second key, `Key::ClearInput` (Ctrl+C),
  and only for Claude 2.1.332's REWIND** (owner's report, 2026-11-25,
  `fix/chat-stop-restored-message`): Esc on a message Claude has not
  answered takes it out of the conversation and puts its text back in
  Claude's input box, which then refuses every send (`ERR_MID_INPUT`). The
  box was empty before the press (a drafted composer is refused), so after
  the press text in it is Claude's restore — but only when the transcript's
  newest turn is a person's line with no reply whose text, whitespace
  aside, IS the box's (`restore_proof`: a draft typed meanwhile, an
  unreadable transcript or a tall box that shows only its last rows clear
  NOTHING and the stop stays `unconfirmed`). Then, under the same lock, a
  fresh capture must still show exactly that text, ONE Ctrl+C presses, and
  the box is proved empty on later captures; the answer carries `restored`
  (the message) and `cleared`. **Why Ctrl+C**: measured on 2.1.332
  (`claude-screen/2.1.332/stop-restore/`), Ctrl+U clears only the cursor's
  ROW of a wrapped draft, Esc twice only arms `esc again to clear` (and on an
  empty box opens rewind), while Ctrl+C clears a wrapped or multi-line box
  whole. Its trap is on an EMPTY box: it arms `Press Ctrl-C again to exit`
  for about a second and a second Ctrl+C quits Claude, so it is pressed
  only on a box proved non-empty, never retried, never exposed to a client
  (`Key` stays a closed set), and the audit gets `cleared`, never the text.
  Codex puts the text back the same way and its Ctrl+C clears it (0.172.0),
  but nothing records the taken-back message there (no rollout), so there is
  no cross-check and `agent_interrupt` clears nothing for it; kimi is
  unmeasured. **A rewind leaves NOTHING in the transcript** until the next
  prompt, which hangs from the SAME `parentUuid`: `turns::claude` drops a
  prompt with no user/assistant child that a later prompt shares a parent
  with (`ClaudeReader::rewound`; the full-history `Indexer` does not), and
  until then the chat hides the turn by id from `restored`. A QUEUED message
  is not put back: Esc submits it as the next turn.
  **A client of the MCP endpoint may type through the same bodies, and it is
  not a new path** (the owner's yes of 2026-12-23,
  `docs/proposals/remote-mcp.md`). `message_agent`, `stop_agent` and
  `answer_agent` are the rows `agent_send`, `agent_interrupt`, `agent_answer`,
  `agent_answer_text` and `agent_answer_many` (and their `workspace_*` and
  `idea_*` twins), with every check those have: the place lock, the empty
  composer, no prompt open, the proof before Enter, the character rules, the
  audit's DRIVE budget, the length and hash and never the text. Do not write a
  second body for a client, and give it no slash command and no `!`. They are
  offered only to a client that signed in with OAuth and whose grant was
  approved with a passkey, never to one that holds a fixed token: with them, a
  stolen token is a shell on the host.
  **A client's line is labelled** (`[worktrees: message from the client
  "<name>", not typed by the user]`), because an agent must be able to tell it
  from the person's own; so it is no approval of a merge, a release, a deploy
  or a deletion, and `recap::is_persons` excludes it.
  **An answer to a prompt carries no label**: it goes into the prompt's own
  field, so the agent takes it as the person's. The audit log and the place's
  stamp name the client; the agent is not told. The owner accepted this on
  2026-12-23.
  **MCP `send` and every stdio server keep their rule**: no agent on this host
  types into Claude, and `send` refuses a Claude place. The console-only rows a
  client may run are ONE exact list, checked in one place; a paired phone's
  rules do not change.

- **A lane's session is `Project::live_session_in`'s, everywhere**: the
  canonical name, else the session adopted by pane cwd. `close`/`rm`/`doctor`
  (`ops::live_session`), the snapshot (`place_json`) and the agent rows
  (`agents::live_agent_sessions`) all call it. The rows once looked up the
  canonical name alone, so a project whose FOLDER was renamed (its prefix with
  it) showed a live Claude in the nav while `agent_turns` answered "no agent
  is running in this place" (2026-10-29). Find a lane's Claude probe by PANE
  id first (`agents::lane_probe`): the probe keeps naming the session it
  started in. `add_project`/`projects add` rename a moved project's sessions
  (`worktrees_core::adopt`, the rule is in `moved_renames`' doc) and repair
  its worktrees' git links. The rename is needed despite adoption because the
  provider sidecars are found by the CANONICAL name only. **Never match a
  Claude probe to a lane by `cwd` or by the session named in its `tmux`
  field**: Claude rewrites neither, so both still name the old folder after a
  rename. Match by `ClaudeProbe::place_dir()`/`session()`, which come from the
  probe's live pane (`agent::locate`, using the pane id `PaneList` carries as a
  6th field, no extra spawn). A pane counts only when it vouches for the probe,
  because pane ids are per tmux server. A transcript is still found under
  `cwd`.

- **A lane's Claude is its interactive CLI Claude, not a child that inherited
  its pane.** Claude Code 2.1.318's `claude -p` child reports
  `kind: interactive`, `entrypoint: sdk-cli` and the SAME `tmux` pane as its
  parent; the security-guidance Python SDK review transcripts report
  `entrypoint: sdk-py`. `agent::ClaudeProbe::represents_place_agent` excludes
  SDK children from the shared probe scan, chat transcript, nav dots, model
  label and `place_status`. Older probes without `entrypoint` still count;
  `kind: background` still counts for parked jobs but `is_interactive_cli`
  keeps it out of the pane's chat transcript and model. Do not identify the
  pane's Claude by `kind` or pane id alone.

- **A chat image is the LANE's, and the host resolves it** (`feat/chat-images`).
  `![alt](path)` in a bubble and a Read's thumbnail go through ONE row,
  `read_place_image: Engine [read, place(repo, slug)]`, never `read_file_base64`
  (`file(path)`: judged against EVERY project the caller may see, which is the
  wrong question for a picture an agent chose to show). **The lane-only rule is
  the CHAT's containment, not an access boundary**: grants reach PROJECTS, not
  lanes (`authz::Projects`), so a device with the project may read any lane of
  it by other rows; the rule keeps a reply from showing another lane's or the
  host's files. The rule is
  `safepath::place_image`: relative to the lane's root, or absolute and under
  it, then `safe_under` (string rule, lstat of the last component, canonical
  containment: a link out, `..`, another lane's tree, a URL all refused in
  words that name the path); an image extension from `IMAGE_TYPES`; and for
  `(main)` nothing under `.worktrees/`, because its root holds every other
  lane's tree, decided on the RESOLVED file by identity: is `<root>/.worktrees`
  one of its ancestors by (dev, ino)? A string compare passed `.Worktrees/x/y.png`
  on the default case-insensitive APFS. **Behind any link the answer is one
  voice** ("outside this lane"), whether or not a file exists past it
  (`why_not` walks the components; `classify`'s answers differed and told a
  reader which files exist outside); only real folders inside the lane give
  "not found". `open_place_image` then OPENS the file `O_NOFOLLOW` and fstats the
  handle, which must be a regular file with the (dev, ino) `place_image` checked
  (a swap between check and open is refused), and reads `check_image` off the
  header: a raster over `MAX_IMAGE_PIXELS` (40 MP: the file cap does not bound
  it, a solid 150 MP PNG is 175 KB; Chromium and Playwright WebKit decoded up to
  150 MP, so the number is MEMORY, 4 B a pixel decoded; the system WKWebView was
  not measured), one whose header cannot be read, or an SVG with a DOCTYPE or
  ENTITY is refused with a note. `agent_call_image` applies `check_image` to the
  transcript's block too. A symlinked image is refused even when it points
  inside, as in
  `safe_under`. `app/src/imgsrc.ts` restates it ONLY to say the refusal without
  a round trip and to keep a remote URL from ever becoming an `<img>`; the host
  is the authority, and `chatimage-check.mjs` runs both the rule and the real
  `Markdown` + `chatImageNode`. **A Read's thumbnail has two sources.** Inside the
  lane it is the call's `file_path` through `read_place_image`. A Read of a file
  OUTSIDE the lane (a render in `/tmp`: the owner's potato, 2026-11-09, the
  sandbox's first run) has no path the rule allows, so it is the picture Claude
  was SHOWN, from the transcript, through `agent_call_image: Engine [read,
  place(repo, slug)]`, fetched when the thumbnail mounts and never in
  `agent_turns`: 2.1.319 writes the block TWICE per entry (`tool_result.content[]`
  and `toolUseResult.file`), 150-300 KB each and recompressed
  (`claude-2.1.319-read-image.jsonl`, its README), `turns::claude_call_image`
  reads only a Read's block by id, size-capped. **The body refuses every caller
  but the console** (`Ctx::is_console`; `ERR_CALL_IMAGE_CONSOLE`): that file may
  be anywhere on the host, so a paired device gets a note and no pixels. The
  console check lives in the body, not the capability column, because the row's
  `read` is the base group and a device holds it. The cache is `ImageView.tsx`'s, by lane + path + etag
  (`"<mtime ms>-<bytes>"`, answered `unchanged` with no bytes), a call's picture
  kept by call id: a mounted bubble
  paints from it in its first frame, which is also why an image arriving below
  the fold does not move a reader (`chat-image-browser.mjs`, Chromium and
  WebKit). **A relative path is the AGENT's, so it carries its cwd** (2026-11-25,
  the otterly-go `(main)` chat: its Claude did branch work in `.worktrees/ot-v1`,
  saved there and linked a relative path, and the host looked in `(main)`'s
  root: "not found"). Claude writes `cwd` on every entry; `turns::Step::Text`
  carries it (`entry_cwd`: absolute, no control character), `chat.ts` puts it on
  the reply item, and `read_place_image` takes `cwd` beside `path`.
  `safepath::place_image_from` joins a RELATIVE path onto it when it lies
  STRICTLY inside the root (never the root, never `..`), tries that first and
  the root on `not found` alone; the join only changes which path the same
  `place_image` is asked about (`resolve_image`; refusals name the path as
  written), so containment is unchanged and a forged cwd names no more than the
  lane. Codex's rollout has a `cwd` only per turn (the launch folder) and
  kimi's log was not measured, so they send none; neither does a guest
  (`shared_image`). **`(main)`'s refusal of a file under `.worktrees/` is
  `safepath::main_refusal`, kept apart on purpose** (showing such a file, if the
  owner ever says yes, is a change there alone): when the path as written is
  real folders from the root to the file it says "in lane <slug>'s tree, not
  (main)'s"; behind a link, and for a file directly under `.worktrees/`, it
  keeps the one voice. The chat's `![]()` passes `isMain=false` to
  `chatImageSrc` so the HOST says that (a Read's thumbnail keeps the client's
  rule, which is how it reaches the call's picture; `ImageView`'s fallback
  matches both answers). **The save folder is told in absolute form**: the
  SessionStart hook (`guidance::image_hook_command`) prints
  `CLAUDE_PROJECT_DIR` (measured on 2.1.332: the directory the session STARTED
  in, not the git root or a later cd; pane 0 starts in the lane root, `(main)`
  included), and `rules_text` is one string for every lane, so pi, Codex and
  kimi are told in words ("ROOT of your lane, not your shell's cwd"), with no
  path. **The rule must be always-on, not skill-only**: the skill loads on demand, and
  "draw me a potato" never asks for "branch work", while Claude Code's own prompt
  says to keep temporary files in its scratchpad (the owner's sandbox run, with
  no `![]()` in either reply). `guidance::IMAGE_RULE` is a constant that reaches
  Claude as the prompt plugin's SessionStart stdout (every launch, whatever the
  skill and planning settings) and pi, Codex and kimi inside `rules_text`; the
  skill repeats it. Agents save under `.worktrees-attachments/agent/`
  (`attach::AGENT_DIR`): its own folder, so agent files never count toward
  `attach`'s 50 files / 100 MB (`holding` reads only the top level and only
  names it made), swept after seven days by `attach::sweep_agent` (regular
  files, flat, a link never followed), covered by the same exclusion, which
  `Project::ensure_excluded` now adds since the rule sends agents there before
  any upload has made it.

- **The agent rows (`worktrees_api::agents`, `worktrees_core::prompt`) read
  Claude's screen, and Claude has five traps** (fixtures and READMEs:
  `crates/worktrees-core/tests/fixtures/claude-screen/2.1.309` and
  `2.1.314`). **A NAMED Claude draws `──── <name> ─` as the screen's LAST
  row under every modal** — and every pane-0 Claude worktrees launches gets
  `--name`. The 2.1.309 fixtures had no `--name`, so until
  `feat/actionable-prompts` no prompt of a launched Claude read at all
  (2.1.301 draws it too: capture fixtures the way worktrees LAUNCHES, flags
  included). Its FOOTER changes with the highlight (`Esc to cancel · Tab to
  amend` on "Yes", `Esc to cancel` on the next row), so a prompt is matched
  on the footer's head and compared without it (`prompt::same_prompt`). A
  question draws a full-width rule INSIDE its list, so a modal's top is the
  rule whose next row is not a choice — and the option just above that rule
  is its free-text row, whose words a typed answer REPLACES. A form exactly
  as tall as its pane (two questions in 80×24, 2.1.318) scrolls that top
  rule OFF the screen; then row 0 is the tab bar, and only Claude's own tab
  bar from column 0, under a question's footer, stands in for the rule
  (`2.1.318/form-bar/`; the owner's chat said "answer it in the terminal"
  until then). 2.1.340 redraws them all (`2.1.340/`): an `Ask` tab bar whose
  current tab only reverse video marks, no rule inside the list, and key
  hints that END on `Esc to cancel`, a permission's too (2.1.341 writes
  them in lower case, `2.1.341/`). The
  folder-trust prompt comes before Claude writes any probe file, so "is it
  waiting" there is the pane's alone; the dot poll finds that pane in its own
  per-tick `list-panes -a`, by its cwd, because a registry only a snapshot
  filled was empty on a serve nobody had listed
  (`watch::claude_startup_tick`). And a transcript holds the whole system
  prompt and every CLAUDE.md in `api-request-blob` entries, so anything that
  returns transcript text reads `user`/`assistant` messages only (`turns`),
  except a message sent while Claude works: Claude writes an
  `attachment`/`queued_command` entry rather than a `user` entry when it
  absorbs that message mid-turn; `turns` takes its `prompt` as a user step
  only beside a matching `queue-operation` removal with
  `reason: absorbed_mid_turn`, never its `rendered` system reminder;
  it does NOT hold a tool call whose permission is pending (2.1.314 and
  2.1.316 write it once answered). So a diff, command or plan taller than the
  pane comes from Claude's PermissionRequest hook instead. **A Claude 2.1.316
  transcript also writes background tasks, peer messages, commands, shell
  input/output, interrupts and compact summaries as `type: "user"`**
  (`turns::Notice`, `claude-2.1.316-injected.jsonl`). A peer message is
  `isMeta: true` but has `origin.kind: peer`, so classify the origin before
  dropping meta; a task has `origin.kind: task-notification`. A compact
  summary is `isCompactSummary: true` and embeds a `<system-reminder>` whose
  body must never reach a client. Whole wrappers classify the other entries;
  a person's prose mentioning one stays a person message. **2.1.318 moved a
  local command's name and output to `type: "system", subtype:
  "local_command"`** (ANSI in the output) and puts `<command-message>` BEFORE
  `<command-name>` on a prompt command's `human` entry; `turns::claude` read
  neither until `feat/chat-slash-commands` (`claude-2.1.318-commands.jsonl`).
  A dismissed dialog (`/status`, `/help`) writes nothing. A tall prompt's
  detail comes from a THIRD
  `--plugin-dir` (`claude-prompt`, `guidance::materialize_prompt_in`) on
  every Claude launch, whatever guidance and planning say, set in
  `ops::ai_launch_for` (so `new`, `open`, `open --brief`, MCP
  `create_worktree`/`open_place`, the app's main-checkout launch and profiled
  sessions all get it). The hook keeps the tool and its whole input
  (`worktrees_core::pending`: 0600, by session id, ≤4 records, gone at
  SessionEnd, after an answer that used it, or once no prompt is up), and
  `agent_prompt` reads a clipped prompt (`prompt::clipped`) only beside a
  record that AGREES with the screen, as `detail`, which the fingerprint
  covers. **The same record is sent as `asked` on every readable Claude
  prompt it agrees with** (`feat/prompt-asked`, iOS prompt-display §4):
  `{tool, input, from: "hook", cwd?, current?, done?}`, `cwd` being the
  hook's (`Asked.cwd`), `current`/`done` an AskUserQuestion's question on
  screen and its `☒` tabs. A clipped prompt's `asked` is its `detail` plus
  `cwd`; a whole prompt has `asked` and NO `detail`, and the fingerprint
  covers whichever it has. `prompt::call_agrees` is the per-tool rule and
  the only gate: AskUserQuestion (header among the tabs, question text,
  `multiSelect`, option labels in order — only the free-text row and `Chat
  about this` may follow, and exactly ONE question may match), Bash (the
  rows between the dashed rules EQUAL the command; a clipped prompt's only
  end it), Edit/MultiEdit/Write (`diff_in`; on a WHOLE prompt the rows must
  also rebuild the new and old text exactly, `rebuilds`, except a Write over
  an existing file, and a `…`-cut row refuses), ExitPlanMode (the plan's head;
  a whole plan must EQUAL the call's, by letters and digits).
  **Left out, on purpose:** an MCP or any other tool (its input is on no
  row, and the hook fires as each prompt comes up, not at once — measured
  on 2.1.319, `claude-screen/2.1.319/README.md` — so the newest record is
  right only while the hook wrote one: an oversize input, a failed hook or a
  Claude from before the plugin leaves the last same-tool record, which
  nothing on screen can refute); WebFetch (a 2.1.319 sub-agent's prompt has
  no key hints, so nothing reads it, and its url row carries a trailing `/`
  the call lacks); WebSearch (no screen captured); NotebookEdit; Bash drawn
  with no dashed rules (no fixture). A whole prompt's record goes with the
  answer that used it, except an AskUserQuestion's, which serves the form's
  next question and goes with the "no prompt is up" sweep; a plan with no record falls back to the file its footer names,
  read through `safepath::safe_under`. The hook NEVER decides: its command
  discards stdout and ends `|| true`, because exit 2 or a printed decision
  would deny the user's prompt. Anything else that cannot be read whole is
  `readable: false` with the visible rows. An
  answer MOVES the highlight and proves the move on a fresh capture before
  Enter, all under the place's lock — that lock is what makes §9.2's
  compare-and-swap atomic; drop it and two clients answer one prompt twice.
  Free text (`agent_answer_text`) and a multi-select's boxes
  (`agent_answer_many`, where Enter only TICKS) are their own rows: an older
  host ignores an unknown argument and would half answer. In a multi-question
  form a multi-select's advance row says `Next`, where a lone one says
  `Submit`; neither is the free-text box's description. Detect `multi` from
  the same `checked` boxes that `agent_answer` refuses to answer singly, then
  prove the advance row and the next form screen before confirming the send.
  The `2.1.316/form-multiselect/` fixtures are derived because the scratch
  Claude launch was refused by the worktrees live-agent limit.
  **A question whose options carry a `preview` is two columns**
  (`prompt::claude_preview`, fixtures `2.1.316/preview/`): every row beside
  the box is CUT at the box's column, or the preview's text reads as the
  choices' own, and "Chat about this" is unnumbered under the list's rule.
  Its ONE notes field (`n`) is every option's amend, and **Enter in that open
  field sends the option the highlight was last MOVED to, and NO option —
  `(notes only)` — when it never moved**, so `agent_answer_text` moves onto
  the option even when it is highlighted already (away and back). Reading
  sees one preview; the rest come from the hook's record of the call, as
  `detail` does (`prompt::with_previews`).

- **`worktrees serve` (Server Edition, Phase 1) hosts the api behind an
  authenticated WebSocket on `127.0.0.1`**: `{id, cmd, args}` in, `{id, ok}` /
  `{id, err}` out, channel frames `{channel, seq, data}` for `ByteSink`s and
  progress — ending in `{channel, seq, end: true}` when the engine lets the
  sink go — and `{event, payload}` for `Host::emit`. Requests to ONE stream
  run on a serial lane per stream (`dispatch::lane`): a dispatcher that gave
  every frame its own blocking task delivered 26 in-order keystrokes to zsh as
  `0124356789…`; everything else stays concurrent. The rule set is in
  `crates/worktrees-cli/src/serve/policy.rs` and every refusal closes the
  socket with NOTHING written. Auth is handshake v1 ((main)'s spec, for OWASP
  H1): `hello` → `challenge` → `auth` → `ok` + `proof`, each side's proof an
  HMAC keyed with serve.json's token over the other side's nonce, so the token
  is NEVER in a frame — under v0 it was the first frame, and whatever held a
  dead server's port received it. `AUTH_DEADLINE` covers the whole exchange,
  not each frame. Limits (OWASP M1, `conn.rs`): 320 connections / 256
  unauthenticated, 512 pre-auth bytes (a `Budget` UNDER tungstenite, which
  cannot change its own limits after construction), 16 MiB per message after
  auth, a 5 s HTTP phase, RLIMIT_NOFILE raised at boot. At the caps a newcomer
  DISPLACES the unauthenticated connection that has waited longest on its
  client; refusing the newcomer let a reconnecting flood lock every new
  client out (0 of 49). What an AUTHENTICATED client may cost is
  `serve/budget.rs` (Phase 2 §6): in-flight, outbox, lanes, and the
  per-device rates and caps, with every number's measurement beside it. A
  flood test must flood PAST the cap it tests (and assert it was reached):
  two of this lane's first ones never filled 256 slots and passed on
  nothing. A missing `Origin` is refused
  there and allowed by `docserver::origin_ok` ON PURPOSE (different pages,
  different questions —
  do not align them). hyper parses the HTTP and tungstenite sees only frames,
  also ON PURPOSE: tungstenite's `accept_hdr_async` WRITES an HTTP error
  response when it refuses, while a hyper service that returns `Err` closes
  with 0 bytes. The 212 commands sit in ONE macro table
  (`serve/dispatch.rs`) with an `Exposure` each; the six `ClientLocal` rows
  (clipboard, editor, terminal, zoom, the app bundle) are refused with
  `err: "client-local"`, never run on the host — the docs viewer is an
  `Engine` row since the app became a client (its registrations are the host
  poll's). `serve-dispatch-check.mjs` fails if the shim's `generate_handler!`
  registers any other row: that would be a second engine for it. **Every row
  also declares a capability and its objects** (Phase 2 R1:
  `name: Engine [write, place(repo, slug)] =>`; `HostConsole` rows are
  console-only, `HostAdmin` is gone), and `serve/resolve.rs` checks them
  against the caller's (principal, device) grant before the body runs,
  writing canonical values back; the body gets `Ctx::scoped`, so
  `read_projects` and everything on it answer with the caller's roots.
  `Row::new` refuses a row without them at COMPILE time, and the drift tests
  in `dispatch.rs` fail on an object argument a body reads that its row does
  not declare. The types are `worktrees_core::authz`. On loopback the caller
  is `Caller::console()` (scope `"*"`), and its refusals carry the error the
  body always gave. **A git fetch a device can trigger** (`clone_project`,
  `skill_preview_git`) goes through `worktrees_core::fetchpolicy`, keyed on
  the caller's class (`Ctx::fetch_policy`). The `remote_url` object resolves
  the host ONCE, and the body's git dials that pin over https only, with no
  redirect, proxy, protocol v2 or host-config rewrite left to move it. The
  console's git is unchanged. A new network git call a device can reach is
  built with `Policy::git`, never a bare `git`. **Grants come from `serve/devices.rs`** (`devices.json`
  in the config dir, Phase 2 slice 5): read on every request, refused WHOLE —
  every device, file never rewritten — when it is unreadable, and its changes
  are typed `DeviceEvent`s that `conn::Clients` hears: a revoke or disable
  closes the device's sockets at once, a narrowed grant ends the channels it
  no longer covers. Pairing (`serve/pairing.rs`) opens only where
  `Pairing::set_bind` says, which only slice 6's remote listener calls, so no
  window opens in serve yet; its tests run over TLS on 127.0.0.1. Step-up
  (`serve/stepup.rs`) gates a paired iPhone's drive-class acts per
  connection, and a dock shell counts as held only by its LIVE attach
  generation, which is why `term`'s generations are unique per process. Serve's in-process tests resolve against a fixture
  `World`, not the user's registry and tmux: a scratch repo is `register`ed
  there (`serve/tests.rs`), or every place row says `not a registered
  project`. The engine's
  wiring — log sink, panic hook, PATH/locale, the viewer sweep, the project
  merge, the 3 s poll, the exit sequence — is `worktrees_api::host::{boot,
  start, stop}`: serve calls all three, the shim only `boot` (it logs, can
  panic and launches editors), and `api-boundary-check.mjs` fails on any
  engine piece back in lib.rs. Host policy is NOT in that list:
  `hostpolicy::boot` is the engine's act, so `cmd_serve` calls it once,
  after the one-engine refusal and before the listener binds, and the shim
  never does (hostpolicy-check.mjs) — a serve that skipped it launched lanes
  under the default the file overrides. `<config_dir>/serve.json` (0600,
  rewritten per launch) is how a client finds the port and the token; the log
  is `~/.cache/riverpup/serve.log`, 0600 as well (re-tightened on every
  write, and after its rotation, which is a `rename` and keeps the mode it
  found), version on the first line. What reached the socket goes to
  `<config_dir>/audit.jsonl` (Phase 2 §5, `serve/audit.rs`): hash-chained,
  one record per mutation, refusal and attach, written ONLY through the
  `Audit` in `conn::Shared` — never `Ctx`, so no command body can write a
  line — and checked with `audit::verify` at every start. It hears each
  request as `dispatch::Witness`, handed to `call_seen` BESIDE the `Call`
  (a body gets the `Call`): refusals where the host makes them (the
  resolver, the stale `term_close` it answers `ok` included, the step-up
  gate, `RefusalKind::StepUp`, and the device-lane cap,
  `RefusalKind::DeviceLanes`), and admitted rows whose
  capability COLUMN is not `read` — `err` when a `CmdResult` answers
  `ok: false`, which the wire carries as `ok`. Plain `dispatch::call` is
  test-only, so a new caller cannot skip the audit by accident. Both refusal
  sites, the reader's `dispatch::precheck` and `call_in_seen`, go through ONE
  `refusal_answer`, so a refusal is recorded once. A budget refusal (`busy`,
  `rate`, or `start-budget: <s>` for a device past its hourly agent starts —
  the device's bucket across its connections, `<s>` the seconds until it
  holds one start again, so a client can say when) is NOT a `RefusalKind`:
  it never reaches dispatch, and it is a
  limit EPISODE (`budget::Trips`) — a record as it begins, one with the count
  after a quiet minute or at the disconnect, never one per request and never
  ended by the next admission, which at a cap would be one per request
  again. A device pays a request token for every frame that runs nothing (a
  precheck refusal, a listen frame), so it cannot buy log lines for free.
  The flight is joined AFTER step-up (the caller's own verdict: a follower
  must pass it itself) and BEFORE `provenance::device_lane_gate`, whose lock
  is held across the body: a follower that met the gate first would queue
  behind its own leader and run the body again. The budget and the flights
  live in `conn::Clients`, so both listeners spend from one and share the
  other. Every
  `DeviceEvent` is a record too (`Audit::hear`, subscribed in `conn::start`;
  the mapping is an exhaustive match, a refused key joins the auth episode,
  and the pairing code never reaches a line), and every checkpoint carries
  `DeviceRegistry::checkpoint()` (`audit::Fleet`). §5.2's boot cross-check
  runs in `conn::start` between `Audit::open` and `started`
  (`audit::evidence` → `DeviceRegistry::cross_check`, which always leaves
  serve holding evidence), and `checkpoint()` is `None` — a `null` list —
  until it has: a checkpoint that listed a file nobody checked would carry a
  forged device on as evidence into every later boot. A paired device's own
  records spend a per-device BYTE budget (`ACTS`, `REFUSALS`); past it they
  are counted into a `budget` episode, never dropped, and registry, pairing
  and first-of-episode records are never charged; #538's limit episodes are
  always written and debited from `REFUSALS`. Drive-class acts (`needs_stepup`
  over `Resolved::needs`, plus `remove_place`) are NEVER coalesced: each
  reserves what ITS record will cost (begun and rendered there, under the
  log's lock, so acts in flight never share bytes; no debt is ever
  forgiven) from `DRIVE` at `Witness::allow`, the last step of
  `call_in_seen`, after the lane gate and `audit_gate` (a device's
  non-read act while the log is unhealthy: `audit-unavailable`, #556), and
  one the budget cannot pay for is refused there
  (`RefusalKind::AuditBudget`, answered with the seconds to
  wait), recorded once and charged to `REFUSALS`, so a refusal never keeps
  `DRIVE` spent. The console is never gated. serve installs its signal
  handlers BEFORE it writes serve.json: a supervisor's SIGTERM in that gap killed it
  with no exit status. Anything consumed by being emitted (the inbox's
  `worktrees show`) waits for `Host::has_audience(event)`: a loopback
  connection that DECLARED the event with `{"listen": [...]}` (§9.3, slice
  1b). Each listen frame replaces the last and is never answered; serve keeps
  only names `scope::EVENTS` has, one bit each, and a one-shot event
  (`scope::ONE_SHOT`) goes only to the sockets that declared it. A state
  event whose push is change-gated (`scope::SNAPSHOT`: `sessions:busy`) that
  a frame ADDS is sent to that socket alone at once, its last push projected
  (`Clients::declare`, under the map lock `Broadcast::emit` caches it under);
  a frame that keeps it sends nothing, and the poll's first tick always
  pushes, or an idle host would have nothing to send. A socket that
  declares nothing gets none, which is what keeps the app's own verification
  probe, which authenticates and closes, from swallowing a held show. A
  hand-written client that wants `app:open-doc` must declare it. There is no CLI client: a per-command log line
  (`mcp_status`) appears only once a client calls the command, so probing
  serve by hand needs a handshake-v1 client — copy `serve_bin.rs::connect`.
  `app/scripts/server-stack.sh` runs an isolated one for the frontend lane.

- **Remote access is a SECOND listener with its own rule set, never a flag
  on loopback** (Phase 2 slice 6, `serve/remote/`). Off unless
  `<config_dir>/serve-remote.json` says `on` (0600, strict; off keeps the
  record so the next `on` reuses the PORT a paired device stored), set only
  by the console rows `remote_enable`/`remote_disable` (the kill switch:
  listener, every device socket and the pairing window at once)/
  `remote_status`/`remote_advertise`, or `worktrees serve remote …`. One
  private address on one interface, tied to it (`sock.rs`: socket2's
  `bind_device_by_index_v4/_v6`), the classifier at parse AND at bind; the
  peer rule (`peer.rs`) drops a source before TLS, nothing written. Then
  TLS 1.3 with #544's `DeviceVerifier` + `admit_peer`. The verifier is built
  per connection (`tls::with_verifier`, ~0.3 µs, measured as no handshake
  cost) so the registry's `ConnectRefused` names the peer, and that event is
  the audit log's ONE record of a knock (`Audit::knock`): the listener
  records only what else ends TLS, or one knock counts twice. Then the
  upgrade with `Host` = the bound literal and NO `Origin`
  (`policy::remote_*`: a native socket sends none, and the opposite of
  loopback's rule ON PURPOSE), and
  handshake v1 UNCHANGED, keyed by `hex(exporter "EXPORTER-worktrees-remote-
  v1")`, whose `ok` names the device. **Compatibility there is a protocol
  number, not the release** (iOS Q10, `worktrees_remote::protocol`, the one
  copy): the remote hello adds `proto` (absent = 0) and the `ok` adds `proto`
  and `proto_min`. Only a breaking wire or handshake change bumps `PROTO`; a
  new row never does, because an older host answers it `unknown command`. A
  client below `PROTO_MIN` is closed 1008 "Update the app" — said, unlike
  every other refusal, and only once its proof has passed — and is never
  welcomed. Loopback's hello and `ok` are unchanged. A session that joins
  the client set checks AFTER joining that its bind is open and its device
  live: a kill switch or revoke that swept while it was still shaking hands
  missed it and it was SERVED (found by review, reproduced red).
  `netwatch::Watch` runs on RemoteAccess's own 3 s poll; an app-owned serve's idle stop counts
  `Clients::console_len()` only (§9.3), so a device never holds it up and
  quitting the app ends remote access. Settings → Remote access says so; the
  notice in the bottom bar (`RemoteNotice`, hosted by the status chip's rule:
  `remoteNoticeHost`, the strip unless the meter lives in a lane's footer)
  says only that it is on, and §5.3's alerts keep the corner (`RemoteLayer`).
  mDNS: macOS through `dns_sd` with
  serve's own `wt-<id>.local` (`advert.rs`); Linux has none (zbus = +30
  crates, `avahi-publish` cannot pin an interface), the address code instead.
  Three traps: a **same-host connect reaches a listener tied to its
  interface** on both OSes (measured), so `tests/remote_bin.rs` witnesses
  everything on `own_lan_addr` with no second machine; **a pause because the
  address LEFT cannot deliver a close frame** (no route), so prove it from
  serve's side, not the device's; and **Linux drops a subnet's secondary
  addresses with its primary** unless `promote_secondaries` is on, so
  "add .6, remove .5" leaves nothing — `tests/remote_net_linux.rs` (steps
  2/4/5, `WT_NET_ADMIN=1`, its doc has the docker line) needs
  `--sysctl net.ipv4.conf.all.promote_secondaries=1`.

- **Provenance is out of band, and a launch stamp is written BEFORE
  `new-session`** (Phase 2 §7.3, §7.5, `serve/provenance.rs`). The body's
  `Ctx` acts for the caller (`Ctx::acting_for`, narrowed to cross-project
  `off` for a device whose scope is a list); the api hands it to core on
  `CaptureUi.launched_by`, and `ops::launch` writes `launched_by` before the
  session exists, because the lane's `worktrees mcp` reads it ONCE, at start,
  to cap its reach. Every other launch (CLI, an MCP tool with nothing to
  inherit) passes `None`, which CLEARS the stamp, or a CLI relaunch would keep
  counting as the device's lane. An MCP `create_worktree` or `open_place`
  passes its own lane's stamp, so a scoped lane cannot start an unscoped one
  through a tool; through its shell it still can (the O10 overlap; host policy
  is the control). The device-lane cap counts lanes whose session is OPEN
  (`PaneList::sessions_in`), not ones running an agent: a new pane is the
  shell for a moment before it execs the agent, and the next device launch,
  queued behind this one, counts exactly then. `provenance.rs`'s test reads
  `mcp.rs` and fails on any pairing, device, scope, remote-access or audit
  name, so an agent never reaches a Phase 2 control. A lane's stamps
  (`launched_by`, `last_remote_*`, `note_by`, `title_by`) are named on READ,
  not stamped: `scope::stamps`, the filter on every row that answers with
  lanes (`list_workspace`, `list_places`, and the project rows that answer
  with the workspace — a dispatch test reads workspace.rs for them, and a
  scope test reads `Declared` for the stamps), adds
  `device_name` from `Registry::device_name` for every caller, and cuts
  another device's stamp to `scope::SHARED` with `device: {"kind":
  "paired"}` — no id, no `cross_project`. MCP `place_status` keeps ids and
  no names, for that test's reason.

- **The frontend has ONE door to the backend: `app/src/ipc.ts`** (`invoke`,
  `Channel`, `listen`). Nothing else under `app/src` imports
  `@tauri-apps/api/core` or `/event` — `transport-check.mjs` fails on it, the
  mock excepted. In the app the door is `engineDoor`: the commands in ONE
  table (`CLIENT_LOCAL` = serve's `ClientLocal` rows, plus `SHIM_COMMANDS`:
  `engine_connect`, `raise_window`) go to Tauri IPC, everything else to
  `ipcws.ts`, a WebSocket to serve; `engine-route-check.mjs` holds the table
  against dispatch.rs and `generate_handler!` both ways. The dev stack is the
  same door with no local half; the mock keeps plain Tauri. The token reaches
  the page only as `engine_connect`'s answer, and the socket never sends it: handshake
  v1 (OWASP H1) has each side prove it holds it with an HMAC over the other's
  nonce, and the client sends NOTHING else — no request, and no belief in the
  version — until serve's proof passes `crypto.subtle.verify`, because whoever
  holds serve.json's port after a crash need not be serve. The engine door
  then keeps EXACT release equality (one build over loopback); the remote
  door judges the proven host's protocol instead (below). Frames that arrive
  during verification are held and handed on SYNCHRONOUSLY as the proof
  passes, so a listener added after `await ready` misses them: wire listeners
  before the proof. The door DECLARES the names it has a live handler for
  (`declare`, sent first after the proof, re-sent on every reconnect, at most
  once per macrotask), so serve holds a `worktrees show` until App listens; a
  show that slips between a declaration and an unlisten is parked (`ONE_SHOT`).
  A parked event reaches React on a macrotask (`setTimeout(0)`), because
  StrictMode's throwaway listener has a microtask cleanup that a microtask
  hand-off reaches first. `crypto.subtle` is
  there on `tauri://localhost` (a secure context) and a `ws://127.0.0.1` socket
  from it is not blocked as mixed content — measured on macOS 27.0 in a
  standalone WKWebView registered the way wry 0.55 does, NOT in the shipped
  app. A channel ends on serve's `{channel, seq, end: true}` — ordered by
  `seq` like data — or on an `err` to the request that named it, and the
  client drops the handler then, as Tauri's `Channel` does when its Rust side
  drops; and a request over serve's `MAX_MESSAGE` is refused in the client,
  because serve answers one by ending the whole connection, every terminal on
  it. A lost socket is retried ON ITS OWN, and the policy lives in ONE pure
  module, `app/src/reconnect.ts` (backoff, ≤3 starts in 60 s, never restart
  a serve the app did not start or adopt, hidden window defers); the shim
  only obeys `engine_connect`'s `start: false` (`engine::permit`) and reports
  `owned`/`started`, the two facts the policy cannot see. Do not grow a
  second copy of the rule in Rust. **Three starts inside a minute is a crash
  loop by that rule, whatever killed them** — a drive that `kill -9`s serve
  three times in 53 s gets a stopped banner, not a fourth serve; space
  manual checks a minute apart. And keep the window VISIBLE while you drive
  it: fully covered, WKWebView reports `hidden` and the retrier defers by
  design, which looks exactly like a missed loss (check CGWindowList before
  calling it a bug). Plugins (opener, dialog, updater,
  process, `api/window`) stay direct imports on purpose: they act on the
  window's machine, and routing them through a socket is the reason the
  plan's WS-backed `__TAURI_INTERNALS__` was not used (`.planning` of
  feat-serve-transport, findings §1). Drive it:
  `J=$(app/scripts/server-stack.sh --allow-origin http://localhost:1430)`, then
  in `app/`: `WT_SERVE_JSON=$J corepack pnpm dev:serve --force`. Four traps:
  **vite's dev CORS default answers every `localhost:<any port>` page**, so the
  token endpoint (`vite.serve-door.ts`) checks `Sec-Fetch-Site`/`Origin` and
  strips the CORS headers itself — same-origin is not free there;
  **`vite build --mode development` does NOT make `import.meta.env.DEV` true**
  (NODE_ENV stays production — `NODE_ENV=development` does), so a "dev build"
  can look like proof the gate works; **`ipcws.ts` may have no runtime import**
  (the check loads it as a `data:` module; `import type` is fine); and **a
  check that awaits a promise a mutation leaves pending exits 13 with NO
  failure printed** — race every await against a deadline, as
  `transport-check.mjs`'s `settle()` does, and give fire-and-forget calls the
  same handler: against a broken client a bare `void invoke(…)` rejects
  unhandled and kills the run before the failures it found are printed.

- **A JSON parse error on serve's socket, in WebKit, is a connection that
  ended mid-frame** (`fix/chat-image-unreadable-frame`, 2026-12-12). WebKit
  hands a frame cut off by a dropped TCP connection to `onmessage` as a whole
  message (measured in Playwright WebKit: 227,461 characters of a 3 MB reply);
  Chromium reports the close. serve writes every frame as one JSON object, so
  `ipcws.ts` calls a frame that does not end in `}` a close "in the middle of
  a message". The close that did it was the outbox's: six chat images (3–4 MB
  replies each) against an 8 MiB budget, whose sizing assumed ONE large reply
  at a time. A body's reply now WAITS for room (`wire::Outbox::push_reply`)
  and only a stall, nothing written for `outbox_stall` (60 s), closes the
  connection. It waits on the RUNTIME, holding only its request's in-flight
  slots: the body gives back its thread and the remote body slot every device
  shares first (`Ticket::body_done`), because a wait that held them let one
  device that read slowly keep another `busy` (the security review of the
  first cut, shown red by `a_device_that_stops_reading_holds_no_body_…`).
  Only a reply that must wait goes to the runtime: one that fits is queued
  from the body's own thread as it returns (`Outbox::try_reply`), so it
  still comes before anything its channel sends after the body, a shell's
  first prompt after `shell_open`'s answer, which the iOS app, `worktrees
  remote call` and the tests count on. Sending every reply through the
  runtime let a busy one put that prompt first
  (`a_reply_comes_before_what_its_channel_sends_after_its_body`).
  Events and the reader's answers cannot wait, so replies leave them an
  eighth of the budget; and the stream share counts stream bytes only,
  because counted on the whole queue one image ended every terminal printing
  meanwhile. Do not make a reply into a full queue close the connection
  again, and drive a socket change in WebKit
  (`app/scripts/image-burst-browser.mjs` starts its own serve), not Chromium
  alone.
- **A window can drive a PAIRED host: the remote door (Phase 2 §4.4).** The
  transport is `crates/worktrees-remote` (no tauri, no engine:
  api-boundary-check holds it, because the iOS repository depends on it by
  git): pairing by link, the device key (one `0600` PKCS#8 per pairing),
  `remote-hosts.json` in the client's config dir, and the pinned mutual-TLS
  WebSocket as a PIPE — it parses no frame. Serve's tls.rs and pairing.rs
  import the client half from it (`PinnedServer`, the pin, the exporter
  labels, the pairing proof and code), so the two ends have one copy.
  **A key there is a SIGNER, never bytes** (`sign::DeviceSigner`: its public
  half and a DER signature, checked against that half before use), for the
  certificate, the handshake, pairing and step-up alike, so the iOS app's
  Secure Enclave keys plug in unchanged (`crates/worktrees-remote/IOS.md` is
  their contract). Only `key.rs` holds key bytes, and
  `only_the_key_file_holds_private_bytes` reads the sources to keep it so.
  Handshake v1 runs UNCHANGED over the pipe, keyed with
  `hex(exporter "EXPORTER-worktrees-remote-v1")` instead of serve.json's token
  — a departure from §4.5's first frame, so `ipcws.ts` stays the protocol's
  one client (`ipcremote.ts` builds a `Sock` from the shim's
  `remote_connect`/`remote_send`/`remote_close`, and serializes sends:
  concurrent Tauri commands would otherwise swap frames). `remoteHost`, set
  only by ipcremote, is what makes `connectSocket` the remote door: it sends
  `PROTO` and, after the proof, refuses a host below `HOST_PROTO_MIN` or one
  that names no protocol ("Update Worktrees on <host>", as is a close at the
  hello, which is how a host from before the protocol refuses it) and one
  whose `proto_min` is above `PROTO` ("Update the app"). Every constant and
  word is mirrored from protocol.rs and pipe.rs, and transport-check holds
  them; `worktrees remote call` applies the same rule (`call.rs`). A row the
  host lacks is NOT refused in the client: its `unknown command: <cmd>`
  comes back unchanged, and `unsupportedFeature` gives a UI its words.
  `remoteDoor` routes
  `get_settings`/`set_settings` to the device's own blob (§9.1) and refuses
  `HOST_PATH_LOCAL`; `windowOnHost()` is the one "does this window run on its
  engine's host" predicate, and `onhost.ts` the only file that may import a
  path-taking opener or dialog call (onhost-check.mjs). With a host chosen
  the boot never asks `engine_connect`. `worktrees remote …` is the CLI;
  `--follow` is how a terminal attach is seen without the app. A
  `tauri dev` run's WebKit data lands in `~/Library/{Caches,WebKit}/app`
  (the unbundled executable's name), NOT under the `--config` identifier, so
  a throwaway identifier does not isolate it — those dirs are every lane's.
  And **a dynamic import kept as a namespace (`const ws = await
  import("./ipcws")`) defeats tree-shaking**: the dev token client rode into
  the production chunk (#555's CI). transport-check's BUNDLE assertions run
  only when `app/dist` exists, so a local 50/50 without a fresh `pnpm build`
  did not check them; its static rule now demands destructured imports.

- **A moved host's new address is a CANDIDATE, never a fact**
  (`worktrees_remote::{discover, reach}`, §4.1, §4.7). `reach::open` — the
  shim's `remote_connect`, `worktrees remote call` — looks on the LAN only
  when the host is not at the kept address: unreachable (`PipeError::Connect`)
  or answered by another key (`NotThePin`, the old IP handed on). The pinned
  host refusing THIS device's key is not a move and sends no one looking. One
  bounded round tries at most four distinct candidates, each dialled with the
  KEPT pin, and `HostStore::readdress` moves the record only once the whole
  pipe opens. An address code (`reach::adopt_code`) takes the same path. The
  browse is dns_sd FFI on macOS, like serve's advert, on ONE shared
  connection: deallocating it frees every operation on it, so never free those
  one by one after it. The filter is pure (`discover::candidate`: TXT exactly
  `v=1`+`id`, the classifier, on-link for the interface the advert arrived
  on), and tests drive the rule with a scripted `Browser` and `Env::route`,
  which sends each judged private address to its loopback fixture and records
  every dial. To forge an advert on one Mac, copy one scratch serve's
  `server-identity.discovery` into a second's config dir. And `worktrees serve
  remote …` with no `--config-dir` asks the user's REAL serve: name the
  scratch dir on every call.

**A feature behind a flag gets its OWN flag and its OWN checkbox** (the
owner, 2026-11-14). A beta feature is one entry in `BETA_FEATURES`
(`app/src/beta.ts`): its own `beta_<name>` key in `ui-state.json`, default
off, its own helper that every gate asks, and its own checkbox in Settings →
General → Beta features, which draws one per entry. Never put a second
feature under an existing flag: Ideas and workspaces shared `beta_ideas`, so
nobody could try one without the other, until workspaces left the beta.
Leaving the beta deletes the feature's gates, entry and helper, never its
KEY, which an older build still reads ("Retiring a key from `ui-state.json`
breaks a DOWNGRADE", below). `beta-check.mjs` holds the table, the
Settings rows and the keys to each other.

**Auto-clean (beta `beta_auto_clean`, the owner's ask of 2026-12-11) removes a
lane only when the branch's TIP equals the merged PR's HEAD**
(`worktrees_core::autoclean`, run by serve's poll in `worktrees_api::autoclean`).
"Is the tip in the base" cannot be the test: a squash-merge writes a new commit,
so git never calls a squash-merged branch merged. The PR's `headRefOid` is what
GitHub merged, and a tip one commit past it is work a removal would strand, so
it stays. The facts come from the PR cache the app already fills (no second
fetcher) and are proved again under the place's lock, agents and drafts
included. The act passes `--force` only in the one case below, never deletes a
branch (a squash-merged one needs `-D`), refuses an ADOPTED session (closing it ends a
session worktrees did not name) and a `[compose]` project (`down -v` deletes
volumes), and refuses a worktree made after the merge (its `.git` file's
mtime): that is the kept branch opened again on purpose. **`--force` only
past checked-out submodules** (the owner's choice, 2026-12-12). git refuses to
remove any worktree with a checked-out submodule (measured on 2.54.0; an
uninitialized one is fine), and every lane of THIS repo has one once it ran
`git submodule update --init` for bats. So the plain removal runs first. Only
if git refuses it, a submodule is checked out (git's own test,
`has_submodules`, not its English) and there is no lock does
`autoclean::may_force` re-prove what a single `--force` skips. That is git's
own status check (`--ignore-submodules=none`) and the tip. Then it retries
ONCE with `--force`. A lock is refused before anything closes; one
`--force` still stops at it, and two are never passed. `--force` deletes the
worktree's admin `modules/`, which holds each submodule's REPOSITORY (and
one `submodule deinit` left behind). So each refusal has its own key, all
asked before the session closes:
- `submodule-dirty`: a file of its own;
- `submodule-head`: a HEAD other than the commit the merged tree records;
- `submodule-commits`: a commit that no remote-tracking branch or tag has
  (`rev-list --all --not --remotes --tags`);
- `submodule-unread`: anything unreadable.

"HEAD is recorded" is not enough. With a local branch's commit inside the
submodule and HEAD back at the recorded commit, the superproject's status is
clean (measured). The report is a
message to `(main)` from `autoclean::SENDER`, which has a space so no lane can
be it, and `(main)`'s Claude sees it through the lane-notice hook. Nothing is
typed into a pane.

**Adding a harness? Walk `docs/adding-a-harness.md` first, and tick it only
by SEEING each surface work.** pi shipped in v0.33.0 with a correct core —
MCP `place_status` said `busy` — and no nav dot at all: the app builds its dots
in its own poll (`lib.rs` then, `worktrees_api::watch` now: `claude_activity` + `codex_tick` → `merge_activity`
→ `sessions:busy`/`sessions:done`) and pi was never added to it. Three reviews
passed it because every check exercised the core and none looked at what the
running app draws. "Core reports it" is not "the user sees it"; the checklist
is by surface, and the last item is one lane driven end to end in the real app.

**A long-lived MCP server outlives a CLI upgrade, so "the new binary cannot be
doing this" is not evidence.** The temporary `mcp-debug.log` kept growing for
two days AFTER the release that deleted the apparatus merged, which reads
exactly like a failed removal — 981 KB to 2.8 MB, with the installed CLI
already two minors past it. It was not: `worktrees mcp` processes started
before the upgrade were still running their old image, and the proof is in the
file (no `start` line above the removing version, and last writers whose pids
were long dead). Check the WRITERS a log names and the versions it records
before doubting the deletion; a `start`-style line that stamps the running
version is what makes that possible at all. Incidentally the same two zombie
servers wrote ~1.85 MB in two days of pure sidecar churn.

**`~/.claude.json` is claude's live state — READ it, never write it.** It is the
user-scope `mcpServers` home (`mcpsetup.rs`), a few hundred KB of onboarding
flags, caches and per-project history that every running session rewrites whole.
A read-modify-write from here loses whatever a live session wrote in between,
silently, and it is someone else's data. The app's setup wizard shells out to
`claude mcp add -s user` for that reason — same rule as `ui-state.json`'s
whole-blob owner, one level out. Its twin: **`claude mcp list`/`get` cannot tell
you whether a server is installed.** It health-checks by LAUNCHING each server in
the current directory, so `worktrees mcp` — which legitimately serves nothing
outside a repo — reports `✘ CONNECTION_CLOSED` from `/tmp` and `✔ Connected` from
a checkout, for the same correct install. It also costs ~1.1s a call. Detection
parses the file; only the WRITE goes through claude.

**A user-scope MCP server is launched by every session, including the ones with
no repo.** `worktrees mcp` used to exit at `Project::discover`, which was fine
while it was added per-repo and became a red ✘ in `/mcp` for every session
started in a home or scratch directory the moment the app began installing it
globally. It now handshakes, advertises zero tools and says why; `test/mcp.bats`
pins that, and the bats suite caught the change by asserting the old contract.

**Never start a Claude to ask it something — it runs the repository's
hooks.** Claude's SDK `initialize` (`claude -p --input-format stream-json`)
lists a session's commands in 0.26 s without a model call, and in a scratch
repository nobody had trusted it RAN that repository's `SessionStart` hook
(measured 2026-11-04): worktrees would be launching a cloned repo's code
(ADR 0001). The slash-command list is read from files and tables instead
(`worktrees_core::slash`), which is also why MCP prompts are not listed. And
a scratch Codex for an e2e is found as a worker only under the lane's
CANONICAL session name (`<prefix>-(main)`): Claude is adopted by its pane's
cwd, Codex is not (`workspace::agent_session_names`).

**A client's string is never a flag (R3) — and `--` alone would have made it
worse.** Every core `cmd_*` parser sorts flags from positionals by the leading
`-`, and `worktrees-api` pushed the app's strings in bare: `relink`'s `slug:
"--all"` relinked every lane, `--force` included, and came back OK. Three
parts, all required. The api builds every argv with `worktrees_api::argv::Argv`
(our flags are `&'static str`, a value is glued on as `--x=<v>`, positionals go
after `--`; a test fails on any other call to a `cmd_*`). The parsers honour
`--` (`worktrees_core::argv::split_options`). The boundary refuses a `-`-led
branch, base or slug with core's `safe_arg`/`branch_arg`, which the MCP server
shares. The trap is the middle part: core was safe by ACCIDENT, because the
parser refused every `-`-led positional as an unknown flag. Honour `--` and the
value reaches git, which permutes options the same way, and `do_switch`'s
`git fetch origin <base>` with `--upload-pack=<cmd>` RUNS `<cmd>` (measured, on
a local-path origin). So a git call carrying a client value puts its own `--`
in front of it, and teaching any other parser `--` starts with walking where its
positionals land.

## Gates (run before any PR)

```sh
cargo build --release -p worktrees-cli   # FIRST — bin/worktrees shim prefers
                                         # target/release; a stale release binary
                                         # makes bats fail mysteriously
make test           # bats suite vs the Rust binary (fake git/tmux shims)
make lint           # shellcheck + bash-3.2 gate (shim + install.sh)
cargo test -p worktrees-core
cargo test -p worktrees-cli   # MCP protocol unit tests live here
cargo test -p worktrees-api   # the command bodies + tests/headless.rs
cargo test -p app --lib      # `check`/`build` do NOT compile `mod tests`
cd app && ./node_modules/.bin/tsc --noEmit && cargo check -p app
```

CI mirrors these + builds the app crate on both OSes. Squash-merge PRs.

**Docs-only PRs skip CI by design.** `ci.yml` `paths-ignore` covers `docs/**`,
`ROADMAP.md`, `AGENTS.md`, `CLAUDE.md`, `DESIGN.md`, `MIGRATION.md`,
`README.md` and `.claude/**` — a close-out archive PR shows ZERO checks, which
is correct, not a hung run, and nothing blocks the merge (main has no required
status checks). The skip applies only when EVERY changed file matches the list;
mix in one code file and the full suite runs. `CHANGELOG.md` is deliberately
NOT on the list — it ships inside the app binary via `include_str!`. THIS file
IS on it, for the same reason as the `CLAUDE.md` that imports it: no
`include_str!` reads it and no test reads the repo's own copy — every
`AGENTS.md` under `test/` and `app/scripts/` is a fixture written into a
scratch repo.

**A CHANGELOG entry can rebase CLEANLY into the wrong release.** An entry
written under `## [Unreleased]` while a release is cut underneath you applies
with no conflict into the now-published `## [x.y.z]` section — the surrounding
context still matches, so git has nothing to complain about — and the change is
then documented as part of a release it is not in, which release.yml has already
published and the app already ships. #309 did exactly this across v0.26.0. A
rebase exit code of 0 says the patch applied, not that it applied where you
meant; after any rebase that crosses a release boundary, look at which section
the entry actually landed in.

Its twin, one level down: **resolving a CHANGELOG conflict by keeping both
sides gives you two `### Fixed` blocks under one `## [Unreleased]`.** Both sides
legitimately opened the same subsection, so "keep both" is right for the ITEMS
and wrong for the HEADER. Nothing complains — the file renders, the rebase exits
0, and the second header is below where the eye stops. `grep -c '^### Fixed'`
between the `[Unreleased]` and the release under it, every time, the same way
the duplicate `## [Unreleased]` hazard in ROADMAP has to be checked by counting.
The same trap in code: **"keep both" on two blocks that each APPEND at the end
of a container drops a closing brace.** Both sides added tests at the end of
`mod tests`, git hoisted their shared `    }` out of both, and the union
failed with "unclosed delimiter" — in two lanes, on one merge pair (#508 ×
#523). Put the hoisted line back between the sides.

**A clean merge is not a compiling one.** Merging #522 into the stack that
held #513 reported no conflict and failed with E0433: #513 had dropped a
`Command` import that a test #522 added still used. Run `cargo check
--workspace --all-targets` straight after any cross-branch merge; plain `cargo
check` skips test code. When the branch MOVED code (#508), main's fix to the
old file conflicts in a file that no longer holds it: `checkout --ours` only
once `git diff <base> origin/main -- <file>` shows the fix is main's whole
delta there, then port it and its tests by hand. A path-keyed allowlist
(`OWN_TEMP_NAMES`) going red on exactly the moved rows is the proof the port
took. And **`git merge … -F -`
does not read stdin**: it fails (rc 129), no merge happens, and every check
after it examines the old HEAD. Use `git merge --no-ff --no-commit <rev>`,
then `git commit -S -F -`.

**A stale release binary does not only make bats FAIL — it can make it PASS.**
The note above says "fail mysteriously", which is the friendlier half. Edit a
crate *after* the release build and `make test` happily green-lights the OLD
binary; the same goes for the `ls --json` diff below, which then compares the
shipped binary against another copy of itself. Both read `target/release`, and
neither notices it predates the change. Rebuild, then confirm before believing a
result: `[ target/release/riverpup -nt crates/worktrees-core/src/store.rs ]`.
(The app bundle's CLI sidecar no longer touches that file: tauri's
`externalBin`, which it briefly used, made tauri-build copy the staged CLI ONTO
`target/release/worktrees` with a fresh mtime — see Release, step 4.) Its
cousin: a before/after pair built from COPIED sources whose mtimes predate the
existing outputs rebuilds nothing, and a Docker "after" binary came out
byte-identical to "before". `cmp` the two binaries before believing the
comparison.

**Report cargo with a grep, not a tail.** `cargo test -p worktrees-core | tail -4`
prints `running 0 tests / ok. 0 passed` — that is the **Doc-tests** block, and
the real `running 207 tests` is above the cut. A tail-truncated run reads exactly
like a crate with no tests. Use `grep -E "^running|^test result"`. Related shell
trap when scripting gates: `grep -c` **exits non-zero on a count of 0**, so
`... | grep -c "^not ok" && next-gate` silently skips everything after it — a
gate that never ran looks identical to a gate with no output.
Its twin: **`… | grep -q X` under `set -o pipefail` reports FAILURE on a
MATCH.** `-q` exits at the first hit, the upstream stage takes SIGPIPE, and
pipefail promotes that to the pipeline's status — so "found" reads as "not
found". Two probe results were misread as product bugs before this was spotted.
Write to a file, then grep the file.

**Inside Claude Code, `grep` is not grep, and it skips binary files without a
word.** The shell snapshot defines `grep` as a function that runs Claude's
bundled ugrep with `-I`, so any file holding even one NUL byte is skipped
rather than searched. `projcfg.rs` held one, a literal NUL in a comment, so
`grep -r USER_ONLY_KEYS crates/worktrees-core/src` listed every file that CITES
the const and not the one that DEFINES it, and a single-file grep printed
nothing and exited 1. A lane concluded from exactly that, on 2026-10-17, that
the const "no longer exists"; it sits at line 51, and the claim was relayed
before anyone checked. A "not found" that a conclusion rests on needs a second
witness: `git grep` or `/usr/bin/grep` (`command grep` skips the function),
which both REPORT a match in a binary file instead of skipping it.

**A backslash escape written through a script can land as the raw byte.**
`"\x00"` or `"\u0000"` inside an ordinary Python string literal IS a NUL by
the time the file is written. One archived session summary says in its own
words that a Python heredoc did this — in a sentence whose `\x00-\x1f\x7f` had
itself become raw bytes — and `projcfg.rs`'s NUL fits the same shape. When a
script writes source or docs, use raw strings (`r"…"`) or double the
backslash, then check the file with `file`, which must say text. Do not count
on git to notice: it sniffs only the first 8000 bytes, so it showed that
summary's diffs as `Binary files differ` and rendered `projcfg.rs`, whose NUL
sat deeper, as ordinary text.

**A pipeline's exit status is the LAST stage's.** `make test | tail -15` exits 0
because `tail` did, and a mid-stream `not ok` scrolls off a 15-line window — so
the run reads green whatever bats said. Redirect, then check both halves:
`make test > log 2>&1; echo $?` plus `grep -cE '^not ok' log`. Same family as the
grep traps above, and the reason to run gates with `make -C <repo-root>`: the
Bash tool's cwd persists between calls, so an earlier `cd app` turns a later
`make test` into "No rule to make target `test`" — a failure that looks like the
change broke the build. And count against the tool's REAL output: a gate
summary that counted `^FAIL` read `fail=0` on a red transport-check, which
prints `not ok`; only the exit code caught it. `make test-frontend` stops at
the first failing check, so run the `*-check.mjs` in a loop that does not,
or the first failure hides the rest.

**Two `gh` commands lie about CI, in opposite directions.**
`gh pr checks <n> --watch` run in the gap between a push and the run
registering prints "no checks reported on the 'x' branch" and exits **0** —
identical to a pass, and it is what you get every time you push and immediately
watch. And `gh` reports `conclusion: ""` for an in-progress job, never `null`,
so a hand-rolled `--jq 'select(.conclusion != null)'` rollup counts every
RUNNING job as a failure. Both fired within a minute of each other on #304, one
claiming green and one claiming nine failures, neither true. Watch the run, not
the PR view: `gh run watch <run-id> --exit-status`, then read raw conclusions.

**An MCP bug report describes the server that answered it, not the installed
binary.** Every agent session launches `worktrees mcp` once and keeps it for
its life, so an install upgrades nobody already running. Two "live" Codex bugs
reported by a peer were a v0.32.0-era server answering after v0.32.1 was
installed. Before debugging one, compare `ps -Ao pid,lstart,command | grep
"worktrees mcp"` with the binary's mtime, and `git log -S` the reply text the
peer quotes: if the string only exists in history, so does the bug.

**A CONFLICTED PR gets no CI at all, and it does not look like a conflict.**
`on: pull_request` builds `refs/pull/N/merge`, which GitHub cannot create while
the branch conflicts with main — so `gh run list --branch <b>` comes back EMPTY
while every other branch runs normally, which reads as a broken workflow or a
queue that never started. #310 sat like that until a rebase, then its run
appeared within seconds. Check `gh pr view <n> --json mergeStateStatus` (DIRTY)
before debugging the workflow. Note `mergeStateStatus` also reads `UNKNOWN` for
a few seconds after any push while GitHub recomputes it.

**A GitHub-native PR stack loses its linear history the moment main moves.**
After #522/#523 merged, the Server Edition stack's bottom (#508) went DIRTY and
every PR above it sat at `unknown` with no CI at all; close/reopen did
nothing, and changing a base is refused ("part of a stack"). Merge main into
the BOTTOM branch, then each branch into the one above it, all the way up, so
every branch contains the tip below it again. Land the finished stack in one
go, by squash: one commit per PR and no intermediate main that fails.

**Run `app/scripts/*-check.mjs` from the REPO ROOT, as CI does.** From `app/`
at least one (`plan-usage-check.mjs`) fails even on `main`, for a reason that
has nothing to do with your change — and a failure that is "also on main" reads
as pre-existing. One was called pre-existing that way while it was a real
regression on the branch (#367). Compare against `main` from the same directory
CI uses before calling anything pre-existing.

**A lane's shell carries `RIVERPUP_VIEWER_JS` (`WORKTREES_VIEWER_JS` from an
app before 1.0), and two gate tests refuse to run under either.** The desktop
app sets that variable when it starts serve, so
every tmux pane the app launches inherits it, every lane included. Two tests
decide the very question it answers, whether a serve with NO bundle refuses
`open_docs_viewer` in clear words, and they panic rather than pass for the
wrong reason: `open_docs_viewer_without_a_bundle_is_a_clear_refusal` in
`cargo test -p worktrees-cli` and `a_build_with_no_viewer_bundle_refuses_the_open`
in `cargo test -p worktrees-api`. One red test in each suite, the same on every
lane, with the branch innocent. Run those two gates as
`env -u RIVERPUP_VIEWER_JS -u WORKTREES_VIEWER_JS cargo test -p …` (seen on 2026-10-22, 2026-11-01
and 2026-11-12 before this note was written).

**bats helpers run under macOS `/bin/bash` 3.2 on the macos runner.** A
pattern-substitution REPLACEMENT keeps its quote characters there —
`${c//"'\''"/"'"}` turns `'` into `"'"` — so a helper passes on a
Homebrew bash 5 and fails in CI on one OS only. Use `sed` for quote surgery, and
reproduce with a dir holding `bash -> /bin/bash` first on PATH for the bats run.

**A standalone `[[ ]]` does NOT fail a bats test — `[ ]` does.** Measured on
bats 1.12.0 here: a false `[ 1 -eq 2 ]` in the middle of a test aborts it, and
a false `[[ "$output" == *"NOPE"* ]]` in the same position passes. Only a
`[[ ]]` that happens to be the test's LAST line decides anything, because then
its status is the body's. **572 of this suite's 755 `[[ ]]` assertions are not
the last line**, so they currently assert nothing — every one of them is a
string check on `$output`, which is exactly what the suite leans on. The tell
is brutal: such a test passes identically with the feature deleted, so "the
bats suite is green" says less than it looks. Write string assertions as
`grep -qF "needle" <<<"$output"` (a simple command, so errexit sees it; a
herestring, so there is no pipeline and no SIGPIPE games), or load the
`bats-assert` submodule that is already vendored at `test/lib/bats-assert` and
never wired up. Found while adding a test that passed before the fix existed;
see ROADMAP. Its twin: **a mid-test `! cmd` asserts nothing either** — bash
exempts a negated command from errexit, so `! grep -qF x <<<"$output"` passes
whether or not `x` is there (measured, bats 1.12.0). Write `! cmd || false`;
106 of the suite's 110 negated lines lack it, though a last-line one counts.

**Killing a bats run writes a `not ok` into its log.** A `pkill` (or a branch
switch under a running suite) fails the in-flight test inside `common_setup`
and prints `bats warning: Executed N instead of expected 340 tests`. A later
grep of that log reads as a real regression. Check the plan line and the count
before believing a single failure in a log you did not watch finish.

**A throwaway tmux server needs `-L` (or `-S`) on EVERY command — `TMUX_TMPDIR`
is not isolation inside a lane.** Every lane runs in a tmux pane, so `$TMUX` is
set, and a bare `tmux …` talks to the server `$TMUX` names: the user's REAL one.
`TMUX_TMPDIR` only picks the socket directory when `$TMUX` is unset. On
2026-10-01 a lane probed with `export TMUX_TMPDIR=$T; tmux new-session …; …;
tmux kill-server` and killed the user's whole tmux server — every session, every
agent. Use `tmux -L <unique-name> …` on every call (including `kill-server`), or
`env -u TMUX tmux -S "$T/sock" …`; never a bare `tmux kill-server` anywhere.

**A throwaway git script needs a guard, because `git -C ""` means HERE.** A
probe let a repo path come back empty and aimed `branch -M main` and
`push origin main` at the live worktree; git refused both (the worktree guard on
the rename, non-fast-forward on the push) and nothing was lost, but neither
refusal was the script's doing. Route every call through one helper that
hard-exits unless the directory is non-empty and under `$TMP`. The cause is
worth knowing too: **bash expands every assignment on a `local a=1 b="$a"` line
before binding any of them**, so `b` is empty — and under `set -u` the function
dies mid-way inside a command substitution, leaving the caller with "".

**The project registry is the USER's, and a test's config dir does not
isolate it.** `worktrees_core::registry` is
`$XDG_CONFIG_HOME/riverpup/projects.json` (`…/worktrees` before 1.0, now a
link to it), shared by the CLI and every
engine. Serve's `--config-dir` and a test's temp `Ctx` isolate ui-state, the
rings and serve.json, NOT the registry. The same holds for the rest of that
directory: `planning.json`, `skills.json`, `agent-guidance.json` and
`guidance/`. On 2026-10-22 a serve socket test's `add_project` registered six
scratch repos in the user's real file, and then deleted them from disk. Two
guards now exist:
- A test that SPAWNS the binary gives that child its own `HOME` and
  `XDG_CONFIG_HOME` (`serve_bin.rs`, `plan_parity.rs`), per child and never
  with `std::env::set_var` in the test process.
- A test that starts the engine IN-PROCESS runs under
  `registry::forbid_real_writes()`. `serve::start_budgeted` calls it under
  cfg(test), and so does the api's headless `ctx`. After that, a registry
  write to the real path fails with an error saying why.

The other files in that directory have no such guard. A test that needs them
writes a temp file through the `*_at` forms. And show a test that guards real
state red ONLY under a temp `HOME`: build with `--no-run`, then run the test
binary with `HOME`/`XDG_CONFIG_HOME` in its own env. Its red run is the very
write it exists to stop.

**"Measured on this platform" has to say WHICH platform.** A test asserted that
binding `0.0.0.0:<our port>` succeeds while a loopback-only listener holds it,
and its comment said it had been measured — on macOS. Linux refuses a wildcard
bind over ANY holder of the port, so it went red in CI for a server that was
bound exactly right. The mirror witness fails the other way round. Measured, all
four, on both: `0.0.0.0:P` tells them apart on macOS and is `EADDRINUSE` either
way on Linux; `<lan ip>:P` succeeds either way on macOS and tells them apart on
Linux. **No bind means the same thing twice** — and the rule being guarded never
mentioned binds, it said "reachable from the LAN is a data leak", so the witness
is a CONNECT, which answers identically on both. Two corollaries: an assertion
about OS behaviour needs the second platform measured before it is written down
(`docker run --rm -v "$PWD":/w node:22-alpine` is enough), and the loopback
connect that precedes the LAN one is load-bearing, because without it a DEAD
server passes — every connect fails, including the one that must.

**A workflow that fails to PARSE is invisible.** GitHub answers an unparsable
workflow with a startup-failure run carrying **zero jobs and no annotations**;
it never appears in `gh pr checks`, so a PR shows all-green beside it. A pasted
block that landed at line 1 of `release.yml` — above `name:`/`on:` — left it
broken for a whole branch, and since it runs only on `v*` tags the first
exercise would have been a release. `gh run list --commit <sha>` shows the runs
`gh pr checks` does not. The twin trap: that same paste was meant to REPLACE a
step and instead duplicated it, leaving an assertion for a binary the branch
deleted, so valid YAML would only have moved the failure later. A third way to
a green run that ran nothing: **`echo "k=$(cmd)" >> "$GITHUB_OUTPUT"` throws
away `cmd`'s exit status.** A failing `jq` in the plan job emitted empty
matrices, which is zero jobs and a pass; it was found only because a Docker
image had no jq. Assign first (`v=$(cmd)`), then echo.

**A process-global `static` makes unit tests order-dependent, and the suite
hides it.** `viewer::ISSUED` is per-launch by design, so a test asserting an
exact route segment passed only while no other test had claimed it — and the
full suite passed on an accident of ALPHABETICAL order, microseconds apart. A
filtered run, a new test sorting earlier, or a slower runner turns it red with a
message that reads like a `place_key` regression. Check with
`cargo test -p app --lib -- --test-threads=1 <a> <b>`; the fix is a `_in` seam
so pure tests own the map they assert against, leaving the global to the tests
that are actually about it.

**A recovery test that hand-clears the blocker asserts the bug away.** The
failed-derive test set `fingerprint = 0` before checking that a broken lane
recovers — which was precisely the comparison preventing recovery, so a lane
broken by a re-open stayed `503` until the button was pressed again. If a test
pokes state to reach the thing it is asserting, ask what the poke is standing in
for and whether production ever does it.

**A drift check that takes the FIRST match can be silently repointed.**
`docsviewer-check.mjs` found the emitter by the first `format!("…click…")` in
`derive.rs`; a later one added above it would become the thing asserted while
the real emitter drifted from the strip rule, green throughout. Slice off `mod
tests` (its `format!`s are fixtures) and fail when more than one line claims to
be the emitter, rather than guessing. Same family as the mirror-drift rule
below: a guard that cannot be wrong is a guard that cannot fail. And **cutting
a Rust file at its FIRST `#[cfg(test)]` is not slicing off `mod tests`**: a
test-only `#[cfg(test)] static TEST_PANIC` above dispatch.rs's table moved the
cut, and three checks read an empty table (transport-check went red on the
merge, the lucky outcome). Cut at the `#[cfg(test)]` that heads `mod tests`
(`\n#[cfg(test)]\s*\nmod tests\b`), or drop gated items one at a time as fsx's
`live_lines` does. Neither sees a test module declared from ANOTHER file
(`#[cfg(test)] mod tests;`), which is why `serve/tests.rs` carries its own
allowlist row (ROADMAP).

**`symlink_metadata` refuses to follow only the LAST component.** Every
intermediate directory in the path is resolved exactly as `metadata` would
resolve it, so `symlink_metadata("a/b/c.md")` reads through an `a -> elsewhere`
and reports a perfectly ordinary file outside the tree. A walk that lstats each
entry as it descends is safe; a check that lstats a path built from a CONSTANT
(`docs::walk`'s `.planning/brief.md`) is not, and the two sat four lines apart
in `docs.rs` — the walker refused the link, the by-name read went through it,
and the half that leaked was the half that always listed. The tell is that a
partial guard looks like a working one: the rows the walker refused are missing,
exactly as they would be if it all worked. `[docs]` paths had the same hole
through `resolve_rel` and `root.join(rel)`. `docs::passes_through` closed it:
it lstats every intermediate component and lets a link through only when its
target canonicalises back under the lane root (`safe_under`'s rule), so a
monorepo's inside link keeps its tree.

**A test can pass because its FIXTURE omits the thing.** The regression test for
that symlink wrote a directory behind the link and asserted the plan rows were
absent — and passed, because nothing had put a `brief.md` in it. It was shown to
fail first, against the right code, for the wrong reason. Sibling of the
"recovery test that hand-clears the blocker" note below: when a test reaches its
assertion, ask what is NOT in the fixture as well as what was poked into it.
Its twin: **a fixture written THROUGH the code under test can do the very step
the test must prove.** D7's fixture went through `write_scrollback`, which
records the file as seen, so the read-on-spawn path the test was about never
ran. Write fixtures raw.

**A temp file beside its target has a name a cloned repo can commit.** Every
"atomic write" here was `fs::write(<fixed or pid-named tmp>)` + `rename`, and
`fs::write` follows a symlink. git checks a committed `120000` blob out with no
check, so the store, `.worktrees.toml`, `.worktree.env` and the dock editor's
save all wrote through a planted link into a file outside the repo (measured on
0.42.0). In the app the store write needs no click: a finished Claude turn
rewrites it. Replace a file with `fsx::write_atomic`, which uses a random name,
`O_CREAT|O_EXCL|O_NOFOLLOW` and fchmod on the handle, and removes only its own
temp. Do not hand-roll the dance: `fsx::tests::no_source_builds_its_own_temp_name`
scans every workspace `src` for a temp-like literal or a pid in a name and fails
unless the line is in its `OWN_TEMP_NAMES` list with a reason. A pid suffix is not randomness: a repo can
commit one link per pid. Removing whatever sits at a predictable name first
only trades following the repo's file for deleting it. The same goes for a
plain write to a fixed path in a checkout: the brief went through a committed
`.planning/brief.md`. The viewer's derived tree keeps its own writer on
purpose. It lives in the app's config dir, and a sync per document would cost
every derive.

**An assertion that describes the MECHANISM instead of the RULE encodes the bug
as correct.** `the_watch_signal_moves_on_membership_and_not_on_work` ended by
writing a content-free change to the declared sidecar (`{}` ->
`{"places":{}}`) and asserting the watch signal moved — which passed only
because the file's byte LENGTH moved, so it passed identically for a
`last_worked_epoch` stamp, the very write that should be silent. The rule was
"what the resource list SHOWS changed"; the assertion said "the file changed",
and the suite stayed green for the life of the bug. Two tells, both cheap: the
assertion names a file or a timestamp where the rule names a FIELD, and
mutating the code the other way leaves it green. A signal like this needs a
PAIR of directions (title/lifecycle must notify, clock fields must not), each
confirmed red by breaking the fix the opposite way — too narrow is as wrong as
too broad and does not look like it. Third sibling of the two notes above.

**A test that races two sleeps asserts the scheduler, not the rule.**
`a_forced_ask_queued_behind_a_fetch_shares_it` slept 40ms and expected to land
inside a 150ms fetch on another thread; a macOS CI runner spawned that thread
late enough that it did not, and the failure read as the PR cache fetching
twice. Locally it passed 40 of 40, which is why it reached CI. The rule was
about three STAMPS (asked, started, done), so the fix is the `_in` seam one
level down: `answer_with` takes the clock, the test scripts the stamps, and a
`Barrier` keeps the shape without deciding the outcome. The Rust twin of
`termresize-check.mjs`'s virtual clock — any test with a `sleep` on both sides
of a race wants the same treatment.

**To reproduce a macOS CI timing flake, starve the TEST, not the CPU.** `yes`
hogs did nothing in 400 runs (macOS demotes them); the test binary under
`taskpolicy -b` reproduced #522's kimi SIGTERM failure 17 times in 400, and a
`touch` shim on PATH sleeping 2.5 s made it deterministic. Read the CI log
first: libtest runs tests in sorted order, so the previous test's finish to
`FAILED` is how long the failing one ran — about the bound (2.07 s against a
2 s grace) means a timeout expired, about zero means a signal was lost. Run a
stress loop OUTSIDE the gate slot, one line per run, under a time cap: one
inside it held the slot ~82 min through a machine sleep, printing nothing.

**A test that writes a fake binary and then runs it can lose to ANOTHER test's
fork, and only on Linux.** `execve` of a file that any process holds open for
writing fails with ETXTBSY (errno 26). libtest runs tests on parallel threads,
and a fork made by one of them inherits every fd the process holds at that
instant, keeping each until the child's own exec. `O_CLOEXEC` acts AT the exec,
not before. So `fs::write` + `set_permissions(0o755)` in one test, plus any
spawn in another, opens a window in which the fake cannot run. It presents as
the probe's own spawn failure: `codex_usage` answered `"spawn"` where its test
expected `"timeout"` in the ubuntu job of #526, while macOS, which runs a file
that is open for writing, stayed green. A rename or a hard link does not help,
because the check is on the inode. Create every executable a test RUNS with
`fsx::exec_fixture` (the app crate's copy is in `engine.rs`): a short-lived `sh`
writes it, so the test process never holds a writable fd for a fork to inherit.
Measured in `rust:1-bookworm`: 7 of 150 runs of the core suite failed this way
before the fix, every one a fake's spawn, and 0 of 150 after. Reproduce it in
docker, never on the Mac.

**`ubuntu-latest` is Ubuntu 26.04, and its coreutils are ONE binary.** Since
25.10, Ubuntu's coreutils are uutils: `/bin/sleep` links to a multi-call
binary that picks its program by argv[0]. So a fake made by copying one under
another name (`cp /bin/sleep claude`) prints "coreutils: unknown program
'claude'" and exits 1. In a tmux pane, the session dies with it, and the test
reads as the product missing a live agent. serve_bin's two moved-project tests
failed that way, on that runner only: ubuntu:24.04, bookworm and macOS all
pass. A copy of `/bin/bash` is its own binary on Linux, so it runs there, but
**not on macOS 27: `cp /bin/bash x; ./x -c true` exits 137** (SIGKILL at exec;
a copy of a platform binary loses its signature's standing). Measured with
tmux 3.7b on macOS 27.0, as `pane_current_command` of a pane running a file
named `claude`: a plain copy dies (no pane); a copy re-signed with
`codesign -f -s -` lives and reports `claude`; a SYMLINK to bash lives and
reports `bash` (tmux names the resolved executable, so the product would not
see Claude); a small program built with `cc` lives and reports `claude`. The
last needs no signing step and runs the same on both OSes, so
`remote_bin.rs`'s waiting-edge test compiles one (`FAKE_CLAUDE`). `serve_bin.rs`
re-signs a bash copy on macOS instead. Reproduce runner-only failures in the
runner's OS: its log prints it under "Operating System", and that image ships
tmux preinstalled.

**A tmux socket path is measured AFTER symlinks resolve, and macOS caps it at
104 bytes.** `TMUX_TMPDIR=$TMPDIR/wt-…/tmux` is 100 bytes as written on macOS
(`/var/folders/xx/<28>/T/`) and 108 to tmux (`/private/var/…`): `tmux -S <that>`
from the test connects, but serve's own `list-panes` answers "File name too
long", its poll sees no pane, and a waiting-edge test times out with a healthy
pane in front of it and nothing in serve.log (`a_real_waiting_edge…`, green on
Ubuntu and in CI because no job ran it on a Mac). A sandbox's tmux dir lives
under `/tmp`, and a test that names a socket asserts the canonicalised path
fits.

**`tmux new-session -c <dir>` returns before the pane is in `<dir>`.** The
server forks the pane and answers the client at once, and the child's
`chdir` comes later. When it fails, because the folder has moved or gone,
tmux puts the pane in `$HOME` and says nothing. On a systemd host the gap is
a D-Bus round trip: a tmux built with systemd (Ubuntu's 3.6 is) has the child
ask the user's systemd for a cgroup BEFORE its `chdir` (`spawn.c`,
`systemd_move_to_new_cgroup`). So the same test, which renames its project a
few lines after `new-session`, found its lane's pane in `/home/runner` on
ubuntu-latest (#580). A container has no user bus and skips that wait, and
passed every time. Pointing `DBUS_SESSION_BUS_ADDRESS` at a socket that
accepts and says nothing for 50 ms reproduced CI's failure exactly. A test
that moves a pane's folder waits for `#{pane_current_path}` first
(`serve_bin.rs`'s `PrivateTmux::wait_for_cwd`).

**A lane that uses Docker removes what it made before it reports done.** The
Linux checks here run in Docker (`rust:1-bookworm`, `node:22-alpine`, the Linux
app build), and a named volume for the cargo registry or the target dir
outlives its container. Three finished lanes left seven of them behind
(`wt-p2rl-*`, `wt-upd-*`, `wt-etx-*`): 6.8 GB that nothing used, found on
2026-10-24 when free disk fell to 5 GiB. Run throwaway containers with `--rm`,
give every volume and image the lane's own prefix, and `docker volume rm` /
`docker image rm` exactly those names as the lane's last step. Never prune
wider: the other projects' services and data live in the same Docker. Docker
Desktop hands freed space back to macOS only gradually, so `df` will not show
it at once.

**A new test must be shown to FAIL first.** ROADMAP's zombie-children item
records a regression test that passed identically with and without its fix.
Break the thing under test (drop the `skip_serializing_if`, restore the old
line), watch it go red, then restore. Two tests this repo now relies on were
confirmed this way. **Restore by editing back, never `mv file.bak file`**: `mv` keeps the
backup's OLDER mtime, cargo sees an artifact newer than the source and keeps
the mutated build, and the "restored" run stays red — or, the other way
round, a mutation copied in with `cp -p` reads green. `touch` the file after
any restore before believing the next run. A mutation can also HANG a test
instead of failing it: serve's M11 (a second serve never refused) left a test
waiting on `.output()` forever. Bound every wait on a child: spawn, poll,
kill.

**A tamper test on a hash-chained file tests the CHAIN, whatever rule it
names.** The audit log's first "a fragment the checkpoint does not name"
test edited the torn-byte count INSIDE a checkpoint and passed — and kept
passing with the torn rule deleted, because the edit changed that line's
hash and the next record's `prev` caught it. Only the mutation run
showed it (19 of 20 mutations red; that one green). To exercise a rule that
sits beside a chain, tamper with something the hashes do not cover: there,
bytes after a rotated file's last newline, which change no complete line.
Sibling of the fixture notes above: when a test reaches its assertion, ask
WHICH check fired.

**A message's REMEDY is a claim, and it needs following, not proofreading.**
B3 refused a declared symlink source with "link the real file, or point the
config at it" — and BOTH are impossible in the only case that reaches the
check, because `[[file]].path` is repo-relative (`init.rs` refuses absolute
paths, `~` and `$`) and the target is outside the repo by definition or B3
would not have fired. A test asserting the string would have passed forever.
Check advice by DOING it end-to-end through the release binary in a scratch
repo; here that turned up an escape hatch that is not in the config at all —
`git worktree add` checks out a tracked `120000` blob with no Layer B check, so
committing a symlink is free exactly where declaring it is refused (this repo's
own `_tmp` has always worked that way). Two corollaries. **A feature hand-
patched wherever it fails looks like a feature that works**: four of eight
worktrees in the affected project had `_tmp` linked by hand, which disguised a
declaration that had NEVER once succeeded in six days — mtimes scattered across
three days is what gave it away. And **a tracked symlink is branch-dependent
where a hand-made one is not**: checking out a branch that predates the
tracking DELETES the link from that tree (git removes a tracked path absent
from the target commit; ignore rules do not protect it), idle `-next` bases
included.

**Before parsing a format a tool's TEMPLATE promises, count the real files.**
The planning-with-files template ships `### Phase N` + `**Status:**` lines;
of fifteen real `task_plan.md` files on this machine, two had them, nine had
checkboxes, most had a `## Goal`, several were free prose. A parser written
to the template would have rendered an empty Plan tab on thirteen lanes
while every fixture-driven test passed. `worktrees_core::plan` mirrors the
skill's own Stop-hook greps (`check-complete.sh`) instead and always shows
the rendered file under the summary, so the summary being wrong hides
nothing. The survey took ten minutes; do it before the parser, not after.

**Consolidating a git invocation? Diff `ls --json` against the SHIPPED binary.**
Folding three git calls into one `status --porcelain=v2` silently changed
`upstream` for one worktree — v2 reports the CONFIGURED upstream, `rev-parse
@{u}` reported only one that RESOLVES. Neither bats nor the 205 unit tests
covered it; only the output diff did. `~/.local/bin/riverpup` (`worktrees`
before 1.0) is the last
release, so it is the reference.

**Counting subprocesses: shim the CLI, never the app.** Wrap `git`/`tmux`/
`stat`/`date` in counting wrappers on PATH and run `worktrees ls --json` — the
identical `snapshot()` path (`spawn-count.sh` in the worktree's cache dir).
`ps`-sampling undercounts by ~3× and misses sub-millisecond spawns entirely. The
shim can't measure the APP: `fixup_gui_path()` prepends the login-shell PATH at
startup and keeps the inherited one only as a trailing fallback, so the real git
wins.

A FRESH worktree needs two bootstraps first, and both fail confusingly:
`git submodule update --init --recursive` (without it `make test` dies with a
bare "No such file or directory" naming the bats binary, not the submodule),
and `pnpm install` in `app/` on the pinned toolchain: `nvm use` (reads
`.nvmrc`, Node 22.23) then `corepack pnpm install` in `app/` (corepack reads
`app/package.json`'s `packageManager`, pnpm 11.5.2). **Do not let corepack pick
pnpm on its own**: unpinned, it took 12.8.1, whose native-binary layout corepack
cannot run ("no `pnpm.cjs`"), and every fresh lane fell back to a cached 11.x by
hand while CI ran 11 — local and CI on different majors. CI and release.yml read
the SAME two pins (`node-version-file`, `package_json_file`); change them there,
never in a workflow.

**`nvm use` can REMOVE pnpm from your PATH, and three things break in a row.**
nvm installs pnpm per NODE VERSION, and the version `.nvmrc` pins ships only
`corepack node npm npx` — so the very command these targets tell you to run
leaves `/bin/sh: pnpm: command not found`. Fixing that exposes the next one:
`pnpm --dir app` from the repo root cannot work either, because a bare `pnpm`
is a corepack shim and corepack fixes its version from the CWD's package.json
BEFORE pnpm reads the flag; the root has none, so it takes corepack's default
and then refuses `app/package.json`'s pin with ERR_PNPM_BAD_PM_VERSION. The
flag names the project, only the cwd reaches corepack. And fixing THAT exposes
the third: tauri runs its own `beforeDevCommand`/`beforeBuildCommand` from
tauri.conf.json, both a bare `pnpm`, so you get the same error one line later
from inside tauri — overridden per target in the Makefile, never in
tauri.conf.json, because release.yml builds through that file. CI is immune to
all three (it installs the pinned pnpm directly), which is why `make dev-app`
and `make install-app` stayed broken while every run was green. **Verify this
family with `env -i` carrying only the pinned node's bin**: a login shell that
has ever used another node version keeps that version's bin further down
`$PATH`, finds pnpm anyway, and a broken target looks fixed.

**AI profiles have a manual gate too.** Everything claude-side (does the config
swap apply, does session adoption still see `claude`, does auto-resume resume)
is invisible to the bats suite — there is no fake claude. Re-run
`docs/ai-profiles-manual-checks.md` whenever the `claude` binary is upgraded.

**pi has one as well, and its fixtures are version-pinned.** There is no fake
pi either: `docs/pi-manual-checks.md` covers launch, resume, the trust modal,
the allowance, a dead model host and Esc, and says which pi version each
fixture under `tests/fixtures/pi-*` was captured on. Re-run it when pi is
upgraded — pi's `--list-models` table has no JSON form, and a changed header
parses to an EMPTY catalog on purpose, which reads as "pi offers nothing".

**Codex has one too: `docs/codex-manual-checks.md`, to re-run when codex is
upgraded** (each row says the version it was last verified on). Four facts
that each cost a measurement, all on 0.157.1:
- Auto-review in a LINKED worktree needs two sandbox holes, or `git add` dies
  on `index.lock` (exit 128) and push cannot resolve github.com: the git COMMON
  dir as a writable root, so hooks and config are writable too, and
  `network_access=true` (`codex::permission_flags`).
- Any `-c` forces Codex into "embedded" mode (no shared background server), and
  it warns so at startup. Every launch of ours passes `-c`.
- Codex reads text typed at its prompt as the USER's intent, valid "even if
  high-risk". That is why MCP `send` labels every message as from a lane,
  refuses a leading `/ @ ! #`, and refuses while Codex waits: Enter on its
  approval list is "Yes, proceed".
- Never write Codex's config. MCP servers go through `codex mcp add|remove`;
  folder trust is the user's answer, and we only read it (`codextrust.rs`).

**A test that PUSHES pins its cwd and its origin.** A bats test once ran
`agent-setup fix` from the suite's cwd, this checkout, and pushed a real branch
to the real remote: `cd "$REPO"`, and refuse unless origin is `$ORIGIN`.

**Prefer Codex's program interface to its screen, and hold no model name
(`fix/codex-lane-model-errors`, 2026-12-06).** A lane launched with `astra`
(a family word, not a slug) died in two seconds with a message only its pane
showed, and the launch answered "Session ready". (1) **Models come from
Codex's own list** (`codexmodels`, `models_cache.json`; never a table here):
a family word resolves to its best visible model and is SAID, a hidden model
follows its `upgrade`, an unknown one is refused naming the offered ones, a
missing list never blocks. `effort` rides `-c model_reasoning_effort=` per
launch (never config) and is checked against the model's levels. (2) **A
failed turn is `codex::Turn::Failed`** (`task_complete.error`), not `Done`:
the launch waits about 6 s (`activity::wait_for_start`,
`RIVERPUP_LAUNCH_WAIT_MS`; bats sets 0) and answers with Codex's message,
`place_status`/`wait` say `failed:`, and a failed-only rollout is not a
session (`codex::only_failed`), so the brief is sent again. The error CODE is
a refinement only: `modelNotFound` did not exist in 0.160.1. (3) `codex
app-server` (unix socket, WebSocket framing; `thread/resume` first, or a
connection hears only `thread/status/changed`, never the approval request)
is the interface for programs; its used shape is pinned in
`tests/fixtures/codex-appserver/<ver>/schema-digest.json` and
`codexproto::drift` fails an upgrade that removes any of it
(`docs/codex-manual-checks.md` §10). (4) Codex 0.174 draws the composer
between two `─` rules; the screen proofs skip them (`codex::is_rule`).

**Every Codex lane runs on its OWN app-server, and worktrees drives it through
the protocol** (owner, 2026-12-06: "do the full move now"). Pane 0 runs
`worktrees codex-lane` (`codexlane`), which starts `codex app-server` on a
private socket (`/tmp/wt-cx-<uid>/<hash>/s`, 0700, `secure_base`), gives it
EVERY `-c` (a `--remote` terminal refuses some), and runs the terminal as
`codex --remote unix://…`. `state.json` there says `appserver` or `screen` and
why; `codexlane::driver` is what `place_status`, the agent rows and the chat
say. Everything else goes through `codexdrive`, one fresh connection per act:
send (`turn/start`; while busy `turn/steer`, which is what Enter in a busy
0.174 composer does), stop (`turn/interrupt`, proved on `thread/read`), status
for the dots and `wait` (`thread/read`'s `activeFlags`; the screen is never
captured), and approvals. Five traps, all measured on 0.174.0:
- **The terminal must be the pane's FOREGROUND job** (`spawn_foreground`: own
  process group, `tcsetpgrp`). tmux names a pane by its tty's foreground
  process; with the helper in front every lane read `worktrees`, and serve, the
  chat and the nav saw no agent at all.
- **A pending approval is REPLAYED, same id, to every connection that calls
  `thread/resume`**, and answering on any connection resolves it everywhere
  (`serverRequest/resolved`; the terminal's modal closes). So no long-lived
  subscriber is needed. An `accept` that grants more than its act (`grantRoot`,
  a network approval, or any field the build does not know) is console-only,
  like the amendments (`codexdrive::lasting_grant`).
- **`thread/resume` with a model on a LOADED thread ignores it, and there is no
  settings-only request.** A model or effort switch (`agent_model_switch`) is
  QUEUED in the lane (`switch.json`, last pick wins) and the helper applies it
  when the turn ends: it restarts server and terminal and resumes the thread
  with `--model=` and `-c model_reasoning_effort=` on the TERMINAL (a fresh load
  takes the resume's, not the server's `-c`) and BOTH values always (a resume
  with any override rebuilds the pair from config). Applied switches land in
  `switched.jsonl`; serve's poll audits each once (`Hooks::on_switch`). A
  switch's words reach Codex's argv, so `Switch::check` holds them to the
  launch's rule (`choice::validate_model`, an alphanumeric effort) where the
  record is written AND where the helper reads it, catalog or none.
- **`codex queue` messages run after a normal turn end but NOT after an
  interrupt**, which is one reason a busy send steers instead.
- A lane started before this, or with `RIVERPUP_CODEX_APPSERVER=0`, or whose
  server died, is on the screen path, and every surface says so.

**Codex lanes are trusted by an allowance, one `-c` per launch, and
`~/.codex/config.toml` is never written** (`feat/codex-folder-trust`, the
owner's ask of 2026-11-24). A repo in `[trust] codex` (`trust::codex_launch_trust`,
`worktrees trust codex`, Settings → Policy → Codex folder trust; empty = off for
every repo, `trust` is in `USER_ONLY_KEYS` so a repo cannot grant it, and the
setter `set_codex_allowed` is `HostConsole`, like pi's and kimi's: a paired device
holding every capability is refused, and no MCP tool names or takes a trust/allow
argument) launches with `-c 'projects={"<repo root>"={trust_level="trusted"}}'`
from `Codex::place_flags`, resume included. **Measured on codex-cli 0.172.0: only
the INLINE TABLE works.** The dotted form `projects."<path>".trust_level=…` still
stops at the modal for any path, with or without a `.` in it (the key's quotes
are not honoured), while the inline table starts straight in for a lane under
`.worktrees/` (the main repo's root is the key), takes spaces and dots in the
path, and MERGES with the user's own `projects`. A path with `"`, `\` or a
control character is refused (`codex_trust_override`), never escaped on a guess,
and never answered by writing the config. `codextrust::check` counts the
allowance as trusted only where Codex's own config would stop at its prompt, and
never over a config Codex cannot read. **A lane on its own app-server never
reaches that prompt** (measured on 0.177.3): Codex's TUI checks trust only when
it is not `--remote` or is given `--cd`, and the lane's terminal is neither, so
`check` refuses only Codex's own screen (`codextrust::Terminal`) and the
helper's fallback to it (`codexlane::fallback_refusal`). Refusing the lane too
turned away a `create_worktree` whose forced retry started with no prompt
(2026-12-12). A `--force` launch of an unallowed repo
still starts Codex AT the prompt, and `ops`'s launch-anyway note says so; do not
type Enter into that pane to answer it (a lane did, 2026-11-23).

**kimi has one too, and four of its habits are traps.** `docs/kimi-manual-checks.md`
pins the 2.2.0 wire log and screens. (1) Interactive kimi takes NO prompt word —
a trailing one is "unknown command" — so its opener is typed by a helper the
pane starts (`worktrees kimi-opener`), which waits for an EMPTY composer and
gives up, logged, after ten minutes. (2) In its `/model` picker, Enter writes
`default_model` into `~/.kimi-code/config.toml`; Alt+S is session-only — the
`/model` trap Claude has, one key away. (3) `kimi provider list --json` prints
the provider API key; the catalog is read from `[models.*]` alone
(`kimimodels`). (4) `--skills-dir` REPLACES skill discovery, so guidance and
the MCP server reach kimi as files in the lane's own `.kimi-code/`
(`kimiplace`), each marked as ours and excluded in the common `info/exclude`.

**`grep` here can skip a source file without a word.** It treats a file with
one stray non-UTF-8 byte as binary, and `crates/worktrees-core/src/projcfg.rs`
is one: a sweep for every place a harness is named found nothing in it,
`USER_ONLY_KEYS` included. Sweep with `grep -a`. Its zsh twin: `path` is tied to
`PATH`, so `for path in …` in a probe loop empties `PATH`, and every command
after it is "command not found" — which reads as a sandbox refusing curl.

**More zsh: a probe written for bash fails quietly in it,** and the Server
Edition lanes hit these in nearly every place. `$VAR:x` is a history
modifier: `git show $M:crates/a.rs` asked for `origin/mainrates/a.rs` (`:c`),
and this close-out's own `$r:app/…` turned into an absolute path (`:a`) —
write `${M}:path`. `for x in $list` and `kill $kids` do NOT word-split, which
orphaned a stress run's `yes` hogs: use `${=list}` or `(${(f)"$(…)"})`. A word
that starts with `=` is a command lookup, so `echo =====` dies "= not found",
and so does an unquoted tmux target `=name:`. `wait` returns 127 for a job
started inside `$(…)`. macOS has no `timeout`, and its `ps` has no `etimes`: a
wait loop on it never ended and a sandbox app ran for two hours.

## Tauri app — hard-won rules

- **Commands must be `async fn`** — sync handlers run on the main thread and
  freeze the UI for every git/tmux shell-out.
- **`Builder::setup` REPLACES, and `state::<T>()` compiles for any `T`.**
  tauri 2.11.5 stores `self.setup = Box::new(setup)`, so a second `.setup(…)`
  in the chain silently discards the first. The first held core's log sink from
  #358 (v0.35.0) on, and then, in #508, `IDENT` and the `Ctx` itself. Every
  `ctx()` panicked "state() called before manage()", and #508 sat 9/9 green
  with an app that could not answer one command: nothing in CI runs the app,
  and the check that "exactly one Ctx is managed" counted the line textually,
  in the dead closure. Fixing that surfaced a second of the same kind: the poll
  still asked `state::<viewer::Viewer>()` for a registry that had moved into
  the `Ctx`. `api-boundary-check.mjs` now counts `.setup(` and refuses any
  state lookup but the `Ctx` and the window tracker. Both failures exist only
  as `[panic] … before manage()` lines in `app.log`, so after any change to
  `run()`, launch it (`sandbox.sh --app`) and grep the log; no suite will.
  A panic is ONE line, `[panic] panicked at <file:line:col>: "<message>"`,
  the message `{:?}`-escaped and cut at 500 chars (`host::panic_line`). Until
  then the message sat on the NEXT line, raw, so `grep '[panic]'` showed where
  and never what — `grep -A1` on an older log.
- **GUI launches get launchd's bare PATH** (no homebrew → no tmux).
  `fixup_gui_path()` in lib.rs resolves the login-shell PATH at startup —
  don't add subprocess calls that assume PATH before it runs.
- **xterm STOPS PROPAGATION of every keydown it handles, and a WKWebView click
  does not move focus.** So a `window` bubble-phase key listener never hears a
  key pressed while the terminal has focus — Escape on a dialog opened from a
  menu went to tmux and the dialog stayed, for every dialog that did not focus
  an input of its own. Modal Escape lives in `useEscape.ts`: one CAPTURE
  listener plus a stack ordered by activation, so the top surface takes the
  key and the pty never sees it. Any new dialog, sheet, menu or popover calls
  `useEscape`; do not add another `addEventListener("keydown")`. The Chrome
  extension's synthetic key press did NOT reach the page here — verify with a
  `KeyboardEvent` dispatched at the focused element, and read `escapeDepth()`.
- **Components defined inside App() remount every render** (new identity) —
  anything with local state or input focus goes at module scope with props.
- The mock harness (`pnpm dev:mock`, `app/src/mock/install.ts`) must track
  every command in lib.rs — it's how the UI is developed/driven headlessly
  (Playwright). Port 1420 = `tauri dev`; run the harness on another port.
- **The mock answers INSTANTLY, and that hides a whole class of bug.** Its
  invokes resolve in a microtask, so two `list_workspace` sweeps never overlap
  and there is no gap between "write done" and "refresh returned" — the real one
  is a git fan-out over every project (0.28s for one project with nine
  worktrees, seconds across a workspace). Three v0.12.x bugs passed gates,
  review and harness checks and were then found by running the real app; all
  three lived in timing the harness cannot express. Before releasing anything
  touching refresh, optimistic UI or per-lane state, run it for real:
  `app/scripts/sandbox.sh --app` (isolated identifier + its own tmux server, so it
  cannot collide with your installed app — and NOTE bare `sandbox.sh` is the
  CLI sandbox meant to be `eval`'d, it does not launch the app). Two tools now
  cover the shapes already hit: `?slowlist=<ms>` makes the mock's
  `list_workspace` slow, and `app/scripts/race-check.mjs` drives the real
  `refresh`/`commitWs`/`patchDeclared`/`mutate` source under controlled
  promise-resolution orders (`node app/scripts/race-check.mjs [App.tsx]`, exits
  non-zero on failure — it fails on v0.12.0, which is how it earns trust).
- **A harness tab that is not FRONTMOST never polls, and that reads as a broken
  render.** `useUsage` (and every poll gated the same way) skips both the
  immediate pull and the interval when `document.visibilityState` is `hidden` —
  correct behaviour, and it means a tab driven while your terminal has focus
  shows no usage meter at all, no matter how right the code is. Force it with
  `window.dispatchEvent(new Event("focus"))`: the hook's `focus` listener is
  registered unconditionally, so the pull lands without faking visibility.
  Two more from driving that widget in an unfocused tab: `element.focus()` fires
  no `focus` event there, and a synthetic `pointerenter` does not reach React's
  `onPointerEnter` — but `element.click()` does reach `onClick`, which is why
  pinning the panel works when hovering it does not.
- **HMR is dead inside `.worktrees/`** — chokidar ignores dot-directories, so
  vite never sees the edit and keeps serving the PRE-edit file. A reload and a
  `touch` both "work" and change nothing; a real fix looks like it failed.
  Restart with `--force` after every source edit, and when a change seems not to
  apply, diff what the server serves (`curl -s localhost:PORT/src/App.css`)
  against disk before debugging the change itself.
  **Killing the harness needs a CONTENT check, not a port check.** Two vite
  instances can hold the same port — kill one and `lsof -ti:PORT` still answers,
  so "port free" reads as true while a survivor serves the PRE-edit file and a
  test "verifies" the old code. Use `lsof -ti:PORT -sTCP:LISTEN` (plain `-ti`
  also returns Chrome's network-service helpers), then grep the served file for
  something the edit added — for CODE, never a comment: esbuild strips comments,
  so `curl … | grep "the note I just wrote"` reports 0 on a server that is
  serving the new file perfectly.
  **And keep the harness OUT of a foreground shell's process group.** A vite
  started with `nohup … &` inside a tool call is SIGTERM'd (exit 143) when a
  later call's group is cleaned up. Its death mid-session is not quiet: HMR
  drops, Fast Refresh resets App's state, and the app jumps to the Home screen —
  which reads exactly like whatever chord you just pressed having cleared the
  selection. A whole debugging detour came from that. Launch it as a real
  background task and check `lsof` before believing any harness result.
- **A reused `<div>` keeps its scroll offset through a class flip — the reset
  came from a CLAMP.** The "loading…" flip on every refresh looked like the
  cause of "the document jumps to the top"; React reuses the div and scrollTop
  survived it (Playwright Chrome + WebKit against the mock; not measured in the
  app's WKWebView). A read that caught the file mid-write did it: the stub
  clamps scrollTop, the clamp fires its own `scroll` event, and a hook that
  trusts every scroll event records 0. Reproduce with `?slowread[=ms]` and
  `__mock.editFile(path, content?)`; `scrollkeep-check.mjs` pins it.
- **WebKit anchors scrolling, and it CLAMPS inside a React commit.** Measured
  2026-11-02 (the chat's "jumps up three messages"). Both Playwright WebKit
  27.2 and the system WKWebView on macOS 27.0 anchor (a standalone `swiftc`
  probe; an off-screen WKWebView never fires rAF, so wait on timers), so
  "WebKit doesn't anchor" is false here. The jump was not anchoring, though.
  A commit that rewrote every row (rows keyed by window index) moved
  `scrollTop` 4143 → 2010. No script wrote it, and `overflow-anchor: none`
  changed nothing: WebKit laid out once with the rows torn and clamped, where
  Chromium only clamps to the final height. The clamp's `scroll` event is
  dispatched BEFORE the next ResizeObserver delivery, so a hook that reads
  "at the bottom" from scroll events stops following. The fix has three
  parts:
  - key list rows by what they are;
  - decide from geometry read before the commit (`getSnapshotBeforeUpdate`:
    `stickToBottom.ts`'s `BeforeCommit`);
  - count a scroll event only if the position moved since you last looked.

  To tell an engine's scroll from a script's, wrap the element's `scrollTop`
  setter: a move with no write is the engine's.
- **xterm's search addon fails only once you SEARCH.** Its decorations need
  `allowProposedApi: true` on the `Terminal` — without it `registerDecoration`
  throws on the first ⌘F, from inside an effect, taking the pane down with it;
  the terminal looks perfect until then. It also CACHES the last search and
  re-highlights only when the term or case/regex/wholeWord changed —
  `_didOptionsChange` never looks at `decorations` — so a theme switch needs a
  `clearDecorations()` first or the matches keep the old theme's hex. Load the
  addon after `term.open(host)`, and route its calls through a guard: losing a
  search is survivable, losing the terminal is not.
- **xterm's mouse REPORTING and its SELECTION both listen on `.xterm`; the
  linkifier listens on `.xterm-screen`, its child.** So a gesture that should
  belong to a link alone (the ⌘-click on a file path) is stopped at
  `.xterm-screen` by a listener registered AFTER the linkifier's own. Both
  fire on that element (bubble, in registration order, and `stopPropagation`
  does not skip a sibling listener on the same element), so the linkifier
  still records the press it needs to activate on release, while the press
  never reaches the parent: claude gets no click report and no selection
  starts. It is the ORDER that matters, not the phase.
  The linkifier itself checks no modifier: `activate` runs on any click that
  presses and releases on the same link, so the provider must test the
  modifier — and the BUTTON: it fires on a right-button release too. The
  right-press is stopped the same way (it is reported to claude like a left
  one), and the menu answers `contextmenu` there. One more linkifier quirk:
  it re-asks for links only when the pointer reaches a DIFFERENT cell than
  the last one it saw, and keeps that cell across a `mouseleave`, so after a
  menu covers the pane, the pointer can be back on a link with no `hover`
  ever fired. The provider therefore hit-tests the event itself (`linkAt`)
  rather than trusting hover state alone. `termlinks-check.mjs` pins all of
  it.
- **An xterm host is a RATCHET without `min-width: 0`.** `.term-host` is a row
  flex item, so its automatic minimum size is its min-content width — and xterm
  writes an explicit `width: <cols × cell>px` onto `.xterm-screen`, which makes
  that floor the grid it is painting *right now*. The host then only ever grows:
  open the dock and `.main` narrows while the host keeps its old width,
  overhanging the dock by 354px, tmux still painting columns that are now behind
  it. Nothing self-corrects, because `TerminalPane`'s ResizeObserver watches that
  same box — no shrink, no `fit()`, no `term_resize`. Invisible to every suite:
  the size is correct when written and only wrong once something else takes
  width away. `app/scripts/termfit-check.mjs` guards the declaration; measure a
  seam like this with `getBoundingClientRect` in the harness (`.term-host`'s
  right edge vs `.dock`'s left), never by eye — the clipping looks like a font
  or repaint bug.
- **The fit addon reads the host's BORDER box and subtracts `.xterm`'s padding —
  two different elements.** `proposeDimensions()` takes its available size from
  `getComputedStyle(term.element.parentElement)` and its padding from
  `getComputedStyle(term.element)`, and the app's global
  `* { box-sizing: border-box }` makes the first of those *include* the host's
  own `padding: var(--s2)`. Nothing ever takes it off: the grid is sized for
  16px it does not have, and the last ~2 columns land under
  `.xterm-viewport`'s 15px scrollbar gutter, which paints over them and slices
  the final glyph down the middle. `box-sizing: content-box` on `.term-host` is
  what makes the addon's arithmetic true, on both axes; the layout does not
  move, but ONLY because the rule sets no width/height/basis length for
  box-sizing to reinterpret (flex-basis 0% floors at the padding either way — a
  `max-height` would not). This survived the `min-width: 0` fix above and reads
  exactly like it (a cut glyph at the right edge), so check WHICH box is wrong
  before assuming a regression: derive
  `floor((borderBox − scrollbar) / cell)` and `floor((content − scrollbar) /
  cell)` and see which one the live `cols` matches. Do not "fix" it by hiding
  the scrollbar — xterm caches `scrollBarWidth` in the Viewport constructor as
  `offsetWidth − scrollArea.offsetWidth || 15`, so a 0-width gutter still costs
  15px.
- **Every DISTINCT grid handed to the pty is a SIGWINCH, and the shell reprints
  its prompt for each.** `TerminalPane`'s ResizeObserver used to `tx.resize()`
  per callback: a 240px drag sent 120 `term_resize` invokes carrying 17 distinct
  sizes, and both panes filled with stacked truncated prompts + full-width rules
  — the "lines" a resize left behind. `RESIZE_SETTLE_MS` coalesces a gesture into
  one resize; `fit()` waits WITH it, because refitting per frame while the pty
  holds the old grid has tmux painting a screen that no longer matches the canvas
  (garbled for the whole drag, versus a strip of host background that closes when
  you let go). Two traps in the coalescing itself, both locked down by
  `app/scripts/termresize-check.mjs` (which evaluates the real `useTerm` under
  stubs on a VIRTUAL clock — on real timers a scheduler stall mid-drag
  fails it while blaming the component): the baseline it
  dedups against must be seeded from **the grid passed to `open`**, captured
  before the await — read it back afterwards and you record a size the pty never
  got, masking the resize the transport dropped while the attach was in flight
  (both transports gate `resize` on it; the DROP pre-dates the coalescing, which
  only removed the accident that hid it — an unconditional re-send on the next
  observer callback) — and the `termVersion` effect resizes on
  its own, so it must INVALIDATE that baseline rather than write to it. An
  over-claiming baseline suppresses a resize the pty needs; a cleared one costs
  at most one redundant send.
- **`.term-host` paints `--term-bg`, not `--bg-abyss`.** The grid is whole cells,
  so the host is always bigger than the terminal by `content % cell` — 0..cell−1
  px per axis, changing with every resize. That strip is the host's background,
  and the two tokens differ in tokyo-day and catppuccin-latte, where it reads as
  a stray line along the bottom edge that thickens and thins as the window moves.
  The dark themes only hid it by having the tokens agree.
- **The terminal's glyph widths must MATCH TMUX, and the Node probe lies.**
  tmux (utf8proc) lays out emoji as 2 cells; xterm 5.5's default Unicode 6
  tables said 1, and every tmux partial repaint interleaved one column off —
  Claude's spinner turned that into permanently shredded lines. The graphemes
  addon (`activeVersion = "15-graphemes"`) aligns them, VS16 (⚠️) included,
  which Unicode11Addon would NOT. Two traps: probing the addon's widths under
  Node reports astral emoji as narrow (pooled-Buffer bug in its `_dec()`;
  `delete globalThis.Buffer` first), and `tmux send-keys` mangles pasted
  VS16/ZWJ — measure with UTF-8 byte escapes and `#{cursor_x}`. Clean
  `capture-pane -p` + garbled pane = width mismatch, nothing else.
  `dnd.ts::predictTier` reimplements `store::reconcile` so a drag can predict
  which tier a row will land in; `app/scripts/dnd-check.mjs` parses `store.rs`
  and `lib.rs` for `IDLE_WINDOW_SECS`, the sticky-label set and
  `LIFECYCLE_LABELS` and fails if the mirror drifts. Without that, a change on
  the Rust side leaves a frontend that is confidently wrong and passes every
  test — the mirror's own unit tests keep testing the OLD rule. Same shape as
  the version-vs-binary assertion in `test/misc.bats`.
- **`remove_place`'s `force` is TWO permissions wearing one flag.** `ops.rs:1014`
  reads it as "remove a dirty tree"; `ops.rs:1055` reads the same bool to pick
  `git branch -D` over `-d`. So force+`--branch` force-deletes an UNMERGED
  branch — the only combination in the remove path that can destroy commits. The
  inline arm this repo shipped for a year was immune only because it hardcoded
  `force: false`, and the docstring's "del_branch is safe by construction" was
  true *of that call site*, not of the command. Any UI that exposes force must
  re-word what it says about the branch; `RemoveDialog` does it with
  `forceDeletesBranch`. Nothing in bats or the mock catches this — the mock
  models no branch objects (`install.ts`: "delBranch is state-invisible here").
- **A menu's clamp must re-run when the menu RESIZES, not when the cursor
  moves.** `CtxMenu` clamped in a `useLayoutEffect` keyed `[x, y]` — coords that
  are frozen for the menu's whole life — so a menu that grew after opening (an
  item arming into two) kept the `top` computed for its old height and pushed
  its new last row off the bottom edge, unreachable and with no scrollbar to
  admit it. A `ResizeObserver` covers callers that do not exist yet; `.ctxmenu`
  carries `max-height`/`overflow-y` as the belt for a menu taller than the
  window. Measure with `offsetWidth/Height`, NOT `getBoundingClientRect()`,
  which measures through the `pop` keyframe's `scale(0.98)` and reports a box 2%
  small on the first frame. `app/scripts/ctxmenu-check.mjs` evaluates the real
  CtxMenu source under DOM stubs and fails on the pre-fix version (same
  slice-the-real-source shape as `race-check.mjs`).
- **The mock harness is CHROME; the app is WKWebView, and WebKit sizes a
  `<button>` on its own rules.** The usage meter shipped with bars and
  percentages and NO labels in the real app after every gate and the harness
  passed at 1280px. Two WebKit-only gaps, both inside a `<button>`: a button
  that is itself a flex container is shrink-wrapped WITHOUT its
  `overflow: hidden` children, so those (the only shrinkable items) go to 0px;
  and an empty span sized only by `flex-basis` contributes nothing to the
  button's intrinsic width — three 40px bars came out as 120px missing. Make
  an inner span the flex container, pin short labels with `flex: none`, and
  give a basis-sized bar a real `width` too. Do not reason about it — measure
  it: headless Playwright WebKit against the mock (`npm i playwright &&
  playwright install webkit` in a scratch dir), `addStyleTag` a candidate
  rule, re-measure, and edit only when the number moves (201px → 321px, which
  is Chrome's number). Anything sized by flex inside a button needs that probe.
- **grep the sheet before naming a class, and never autofocus inside an
  `overflow: hidden` ancestor.** `.seg` already meant the Settings segmented
  control (border, hidden overflow, `fit-content`), and reusing it for the
  compact usage segments made bordered pills that could shrink to nothing.
  Separately, a popover positioned inside `.identity` was clipped to the
  header's 17px and its `autoFocus` SCROLLED that hidden-overflow box 34px,
  pushing the lane name off the header: fixed positioning from the anchor's
  rect plus `focus({ preventScroll: true })`. Both read fine as rects; only
  `elementFromPoint` and `scrollTop` told the truth.
- **A synthetic pointer drag bypasses hit-testing on the way IN.** Dispatching
  `pointerdown` on a row starts a drag even when a full-screen overlay
  (`.menu-catch`) is up — which a real press could never do, because it would
  hit the overlay — and then `elementFromPoint` answers with the overlay for
  the whole drag, so every drop silently resolves nothing. Harness-only, but it
  reads exactly like a broken drop target. `body.dragging .menu-catch {
  pointer-events: none }` neutralises it.
- **Check what a drag test ASKS for before believing it found a bug.** Two
  "project reorder is broken" reports in one session were a drop onto a
  position the row already occupied (a legitimate no-op) and a drop onto the
  scroller's padding. The second was real — `closest('[data-project-root]')` is
  null over `.nav-scroll`'s own padding, and the strip above the first project
  is exactly where you aim to make one first — but it was found by reading the
  test, not by debugging the code it accused.
- Assert layout in the harness (`getComputedStyle`), don't eyeball it — a CSS
  rule killed by a stray `*/` still renders a plausible-looking widget.
  **But a rect is not reachability: hit-test with `elementFromPoint`.** A
  dialog's Create button, pushed past `.sync-modal`'s hidden overflow on a short
  viewport, rendered with a perfectly plausible bounding box and was not
  clickable — `elementFromPoint` at its centre returned the scrim.
  `getComputedStyle`, visibility and `getBoundingClientRect` all called it fine,
  and so would a screenshot. Anything inside a clipping ancestor (every modal
  here) needs the hit test, not the box. Corollary for the `.sync-*` family: a
  body with `overflow-y: auto` CLIPS an absolutely-positioned popover into its
  own scrollbar, so a dialog hosting a combobox has to move the scrolling to the
  modal (`.nw-modal`) rather than delete it.
- **A frontend that mirrors a core DECISION needs a drift check, or it lies
  quietly.** `dnd.ts::predictTier` has `dnd-check.mjs`; the new-worktree verdict
  line has nothing, and it reimplements `cmd_new`'s *ordering* — which is not the
  obvious one (the holder logic is reached only when the derived directory does
  not exist, `ops.rs:417`). Four cases were wrong in the first version and every
  test passed. When you touch `ops.rs`'s create path, walk `NewPlaceDialog`'s
  chain against it by hand.
- **An accent token is a FILL, not text, and the theme you develop in will not
  tell you.** `--warn` as 11px bold text on its own 16% tint measures 3.1:1 in
  tokyo-day and 2.2:1 in catppuccin-latte; `--danger` is 2.2:1 in nord and 3.2:1
  in gruvbox-dark — and 6.2:1 in tokyo-night, which is where it gets looked at.
  The status chip shipped its first cut that way and read perfectly. The rule
  the app already follows elsewhere is the fix: hue lives in a DOT or a tint,
  words take `--txt-hi` / `--txt-dim` (`.status-row`, `.status-chip`). Measuring
  it has two traps of its own: a translucent background must be COMPOSITED over
  the first opaque ancestor before any ratio means anything — read
  `backgroundColor` straight and every ratio comes back 1.0, which reads as "no
  contrast anywhere" rather than "the probe is wrong" — and the parser needs
  both shapes (see the `color-mix()` note below). Then check the number against
  the app's OWN tokens before calling it a defect: `--txt-mute` is 2.5–2.8 and
  `--accent` is 3.1 in tokyo-day everywhere in this app, so a new panel matching
  them is consistent, not broken, and "fixing" only that panel is the actual
  regression.
- **Giving a `pointer-events: none` panel something to click turns its own
  dismiss handler against it.** `.usage-pop` is inert because it is measured
  before it is placed; the status band's link needed
  `.usage-pop.pinned { pointer-events: auto }`, and `UsageMeter`'s outside-click
  handler excluded only `trigRef`. Pointerdown on the link unpinned the panel,
  React unmounted it, and the `click` never landed on anything — a link that
  does nothing, and only in one host. Any close-on-outside handler must exclude
  the PANEL as well as the trigger. The harness cannot find this by clicking:
  `.click()` dispatches no `pointerdown`, so reproducing it needs a real
  `PointerEvent` at the element.
- **A `·` separator as `::before` on an ellipsising span dangles, and a
  `max-height` on a summary header nests a scroller.** Both shipped in the
  Plan tab's first cut. A span squeezed to nothing keeps its pseudo-element,
  so the line read "· " with nothing after it; the fix that holds is a real
  text-node separator beside each item with the row starting one
  separator-width LEFT of an `overflow: hidden` box (`.plan-seprow`), so the
  item that begins any line has its separator clipped. And a header capped
  at 55% of the pane with its own `overflow-y` put the phase list in one
  scroller and the document in another on a short window; bound each row
  on its own (line clamps, a collapsed list) and let the header not scroll.
  Where an item sits in a wrapping band decides what orphans at 240px —
  the age last left it alone on line 2 while `current` shrank to 51px;
  measure, then order.
- **`sel` is a selection; `selected` is a LOOKUP that can be null while `sel`
  is set.** `selected` resolves `sel` against `ws`, so it is null for the
  seconds between a restored selection and the first `list_workspace`, and for
  good once a lane is removed elsewhere. Anything gated on `sel` that renders
  inside `selected && sel` disappears in that window — the status chip was
  assigned to a footer that did not exist and appeared nowhere at all. Gate on
  whatever the host actually renders under, which means declaring it below
  `selected` rather than up with the other derived state.
- **Read what `getComputedStyle` hands back before doing arithmetic on it.** A resolved
  `color-mix()` comes back as `color(srgb 0-1 / a)` while plain colours come
  back as `rgb(0-255)`; parsing both on the 0-255 scale made an added row and a
  deleted row measure IDENTICAL, which read as a real bug for a while. Once
  fixed, the same measurement found the actual defect (a "no line here" cell
  sitting 7–12 RGB units from context — invisible).
- **A `position: sticky` cell whose tint REPLACES an opaque background is
  see-through.** `.dg` set an opaque `--bg-tree` and the higher-specificity
  `.dg.del` swapped in a 14%-over-`transparent` mix, on the one column pinned
  inside a horizontally scrolling `max-content` grid — so code slid under the
  pinned line numbers, and only on CHANGED rows, i.e. exactly the rows being
  read. A sticky cell's background must be composited over a surface colour
  (`color-mix(… , var(--bg-tree))`), never over `transparent`.
- **A recessed box is only recessed against a surface it does not EQUAL, and
  moving a component to a new host re-asks that question.** `.update-log`
  paints `--bg-abyss`; so does `.main`. Mounting the status check there gave
  its three boxes (error pre, commits list, Claude's read) a background
  distance of exactly **0 in all six themes**, leaving a 1px `--line` border to
  carry them — which tokyo-day cannot, at ~5 RGB units (the band this file
  already calls invisible two rules up). The sheet never showed it because
  `.settings-sheet` is a different surface, so the bug is not in the component
  or in the class, but in the PAIRING. `--bg-input` was the plausible wrong
  fix: identical to `--bg-abyss` in catppuccin-mocha and under 7 units off in
  five of six. Check a borrowed surface token against the host in EVERY theme,
  and prefer `--bg-panel`, which differs everywhere.
  Three more from the same move, none visible to any suite:
  **a shared class restyled for one host restyles the others** — `.term-empty`
  also dresses the dock's "process exited" and "No shells" cards, so a scroller
  belongs in a `.term-empty-scroll` modifier the one host carries, leaving the
  base rule byte-identical; **`place-items: center` cannot host a scroller**,
  because an item taller than its track centres by overflowing BOTH edges and
  puts its own top above the scroll origin, unreachable; and **`align-items`
  default `stretch` eats a scrolled column's trailing padding** — the column
  clamps to the container, so its bottom padding sits at the scroll origin and
  the last section finishes flush against whatever is below (exactly `--s6`,
  32px, measured), which `flex-start` fixes while moving nothing when the
  content is short. That last one reads as decoration in review; it is not.
- **A container that rescales prose with `font-size` does NOT reach a child
  sized in an absolute length.** `.hs-read-md .md { font-size: var(--fs-meta) }`
  rescales every `em` in the block, but `.md-fence .code` sizes off
  `--term-size` (px), so a fence in Claude's read painted at 13px inside
  11.25px prose — the bigger the smaller. The inverse of the `--md-zoom`
  lesson: that conversion made sizes relative to the ZOOM knob, not to a
  container, so a new host has to re-state `font-size: inherit` itself (and
  scope it, or the dock's document view loses the 13px it means).
- **A replayed recording must not be ANSWERED, and "arrived before the invoke
  resolved" is not how you find it.** `shell_open` replays a dock shell's 256K
  ring into a fresh xterm on every re-attach; any terminal query in the ring
  (vim's DA2 / CPR / colour / cursor-blink burst — every `git commit` without
  `-m` leaves one) was re-asked, xterm replied down the pty as INPUT, and zsh
  echoed `2RR0;276;0c11;rgb:…` onto the prompt after every lane switch.
  `TerminalPane` mutes `onData` while the replay parses, lifted by
  `term.write(bytes, cb)`'s callback (xterm runs it after THAT chunk and before
  the next, synchronously). The replay is the channel's FIRST message when
  `open` reports `replay > 0` — not whatever landed before `open` resolved,
  because Tauri sends a `Channel` payload above a size threshold through a
  separate `fetch` that can arrive AFTER the invoke's own response; only the
  channel's own order (`index`-buffered in `@tauri-apps/api`) is reliable.
  `app/scripts/termreplay-check.mjs` guards it and fails on the pre-fix file.
- **A dock tab's scrollback now OUTLIVES the app, so a spawn replays too.**
  `shell_open`'s spawn branch used to answer `replay: 0` — "a recording means a
  re-attach" was load-bearing documentation and is now false. The saved ring is
  sent before `sink` exists and before the reader thread is spawned, which makes
  it the channel's first message by CONSTRUCTION rather than by a lock (early
  shell output waits in the pty buffer with nobody reading it). The mute needed
  no change, which is the evidence the original contract was cut on the right
  axis. Two invariants that are easy to "tidy" away. The `── restored · … ──`
  seam IS seeded into the ring, which is the opposite of the tidy-looking rule
  ("the ring holds only what the shell wrote") and was got wrong first: a
  re-attach replays the ring and NOTHING else, so a seam kept out of it lives
  only until the first tab flip — and StrictMode re-attaches every pane before
  anyone has seen anything, so it was dead on arrival and the mock reproduced it
  exactly. Being in the ring makes it persistable, hence an ABSOLUTE local time
  rather than an age that would freeze at "2h ago", and hence
  `trim_trailing_seam`, so three launches with nothing typed between them do not
  stack three seams — and that trim must test the buffer's END (a seam is fixed
  width) rather than search a window, or it eats a boundary that had a session's
  work under it. And the ring is flushed on a 15s tick + at exit but NOT on
  `shell_detach`: a tab flip is not worth a 256K write, and detach runs under the
  registry lock, which may never wait on a file lock. Those UNASKED saves
  write only over what this engine last wrote or read (a content hash), since
  an orphaned serve's tick overwrote a downgraded app's ring (rehearsal D7) —
  and the guard is in the save FUNCTIONS, because the exit flush went around a
  tick-only one. A write guard belongs in the writer, not its busiest caller.
- **`HISTFILE` in the environment does nothing to zsh on macOS.** `/etc/zshrc:16`
  sets `HISTFILE=${ZDOTDIR:-$HOME}/.zsh_history` UNCONDITIONALLY for every
  interactive shell — export it, ask, and you get `~/.zsh_history` back. Same
  family as the OSC 7 note above: Apple's `/etc` is in the way, and editing the
  user's rc files is not the answer. `ZDOTDIR` is the one lever that file
  honours, so per-tab history rides on it — which means zsh also looks THERE for
  `.zshenv`/`.zprofile`/`.zshrc`/`.zlogin`, and the generated shims have to hand
  the user's own environment back **twice**: once in `.zshenv` (their `~/.zshenv`
  may `export ZDOTDIR=$HOME/.config/zsh`, the standard dotfiles layout — sourced
  blind, that hijacks the rest of the chain and the tab silently shares the
  global history again) and once in `.zshrc` before sourcing theirs (a config
  that does `source $ZDOTDIR/aliases.zsh` has to find its own files). Restoring
  it there is also what keeps a nested `zsh` on the user's normal history rather
  than the tab's. `INC_APPEND_HISTORY` is not a nicety: the app SIGHUPs its
  shells and zsh's default flushes only on a clean exit. String assertions on
  the generated shims prove nothing here — they pass just as happily if zsh
  ignores them — so the test that counts spawns a REAL login zsh on a pty with a
  temp `$HOME`, and it is the one that catches all three mistakes.
- **xterm's `scrollback` defaults to 1000 lines, and the backend replays 256K.**
  That is ~3200 lines at 80 columns, so two thirds of every replay was being
  dropped before anyone could scroll to it — invisible, because what is left
  looks like a perfectly good terminal. `TERM_SCROLLBACK` (5000) is checked
  against `SHELL_RING` by `termresize-check.mjs`, the same mirror shape as
  `dnd-check.mjs`. The reflow that fixes a replay's WIDTH lives in the same
  lane and is safe only because the xterm is brand new when a replay arrives:
  the temporary grid must never reach `tx.resize` or `sentRef`, or the pty takes
  a SIGWINCH for a size nobody is looking at and the shell redraws into the ring
  being restored.
- **portable-pty's `Child::kill()` sends SIGHUP, not SIGKILL** (crate
  `lib.rs:347`), and an interactive `/bin/sh` on a pty whose master is still
  open SURVIVES it. The app only gets away with this because dropping the
  `Shell` closes the master and the EOF finishes the job. Two more traps in the
  same family, each of which cost a >10-minute hang: **a pty test must DRAIN the
  master** (without a reader the shell fills the pty buffer and the child wedges
  mid-exit — `ps` state `E`, never reaped, so even SIGKILL + `wait()` blocks
  forever), and **`process_id()` keeps returning a REAPED pid** (portable-pty's
  impl is an unconditional `Some(self.id())`, and `list_shell_sessions` reaps on
  every dock mount — so anything sampling by pid needs a `try_wait` liveness
  check first, or it eventually reads a stranger's process).
- **`kill(pid, 0)` is a weak liveness check, twice over.** It SUCCEEDS on a
  zombie, so a test waiting for an orphaned grandchild to die waits on init —
  late, or never in a container with none (Linux CI); read `ps -o stat=` for
  `Z`. And a pid outside `pid_t`, cast, goes NEGATIVE and probes a process
  GROUP: refuse it rather than cast (containers here had `pid_max` 99999, not
  the 4194304 a comment had guessed).
- **A Rust panic that never happened is an ObjC exception.** `panic in a
  function that cannot unwind` with **no** panic line before it is not our bug:
  the app's hook logs every real panic, so the missing line IS the evidence. An
  NSException raised inside AppKit unwinds through tao's `sendEvent:` override
  — `extern "C"`, therefore nounwind — and Rust converts the foreign unwind into
  an abort. The crash report will not name it either (`asi` is just `abort()
  called`, no `lastExceptionBacktrace`); the assertion text is in the unified
  log: `/usr/bin/log show --predicate 'process == "app"'` over the crash minute,
  and note `log` is not a zsh builtin, so a bare `log show …` dies with "too
  many arguments" and reads as "nothing was logged". This is how the
  select-text-and-die crash was found (`NSCampoLightweightUIController.m:1429`,
  macOS 26's Writing Tools affordance), and why the app now answers
  `allowsWritingToolsAffordance` with NO — added to wry's OWN WKWebView
  subclass, never the `NSKVONotifying_` one, whose methods go out of reach when
  the instance's isa reverts.
- **On macOS, ⌘Q, the Dock's Quit and a logout send `terminate:`, and tao
  never turns it into a preventable `ExitRequested`.** So `prevent_exit` alone
  cannot refuse a quit: the guard that holds one while a pop-out has live work
  lives in `quitguard.rs`, which answers `applicationShouldTerminate:` (#767).
  Any new "ask before quitting" belongs there, not in the run loop's exit arm.
- **⌘+/⌘−/⌘0 is WKWebView page zoom, not a CSS multiplier.** `set_zoom` in
  lib.rs → `setPageZoom`; the frontend owns the step table (`ZOOM_STEPS`) and
  persists it. Page zoom is the only mechanism that reaches everything — the
  px-sized `Icons` props and the terminal, whose ResizeObserver refit re-cols
  the tmux pane; `--ui-rem` deliberately cannot (tokens.css keeps `--term-size`
  independent). Do NOT switch to tauri's `zoomHotkeysEnabled`: it injects a
  `window` listener that ignores `defaultPrevented`, so it fires ALONGSIDE the
  app's own handler, keeps a script-local level that desyncs from any
  programmatic call, and forgets it on restart.
- **An ⌥ chord cannot be matched on `e.key`.** macOS composes Option with the
  layout: ⌥- arrives as "–" (en dash), ⌥= as "≠", ⌥0 as "º". A handler keyed on
  the character is silently dead on every US Mac — the chord fires and matches
  nothing. `e.code` (`Minus`/`Equal`/`Digit0`) is the physical key and is
  immune; `zoomDir` in App.tsx tries `e.key` first and falls back to it. Merge
  the two tables with `??`, never `||` — 0 is a legal direction (reset).
  `app/scripts/zoom-check.mjs` guards both, and also that `ZOOM_STEPS` stays
  inside the Rust clamp; it slices the real handler out of App.tsx the way
  `race-check.mjs` does, so it tests the edit and not a paraphrase.
  **`settings.ts` cannot gain a relative import without breaking that
  script**: it loads `settings.ts` as a `data:` URL module, which has no base
  to resolve `./x` against (`ERR_UNSUPPORTED_RESOLVE_REQUEST`). `afterglow.ts`
  is inlined ahead of it (exports stripped, import line removed) — inline the
  real source, never stub the imported functions, or the check carries a
  second answer to the rule it exists to guard.
- **Playwright: a two-click arm needs BOTH clicks in one `browser_evaluate`.**
  The arm expires in 4s — longer than one MCP round-trip — and the button's
  `title` CHANGES when armed, so selecting on the unarmed title silently hits a
  DIFFERENT row. A run that did nothing at all reads exactly like a run that
  passed. This is the one exception to one-click-per-evaluate above, which
  exists for reading state, not for timing; read state in the NEXT call.
- **One click per `browser_evaluate`.** React batches, so several `.click()`s in
  a single eval return before any of them render — the DOM you read back is the
  one from before the clicks, which reads as "the tree ignored them". Drive
  state changes one call at a time and query in the next.
- **A suggestion's surface may not add preconditions of its own.** The v0.25.0
  MCP card was right about the machine and unreachable: `sel === null` AND
  `projects.length > 0`, each defensible, multiplying to almost never — while
  the release notes, which have NO preconditions, already carried the same
  sentence as prose. `offers.ts` now holds every after-update suggestion; an
  `Offer` is data with a destination (`to: {cat, focus}`), never a function,
  because "Set up" was never one click (the panel's checkbox decides whether
  Claude may REMOVE worktrees) and because N offers must stay N rows rather than
  N embedded panels. Three separate attempts here put the thing to DO after the
  thing to READ — changelog entry four of six, then a band below the notes, then
  a 6px dot — so the band is pinned OUTSIDE `.settings-body`, the modal's only
  scrolling child. And `offers-check.mjs` guards the modal's `offers=` FEED as
  well as its render: pinning `{offers.length > 0 && (` says nothing about
  `offers={sel ? offers : []}` one line up, which is the same bug relocated and
  which passed the check until review found it.
- **When a change deletes a thing, grep for comments that reason FROM it.**
  `SettingsSheet.tsx` justified an un-badged category with "the Home card is
  already making that offer" — of a card the same branch removed. The comment
  was not merely stale; its reasoning had inverted, and it was pointing straight
  at a real hole (the new dot had no off switch on a fresh install, because the
  only dismissal lived in a modal that never opens there).
- Plugin permissions live in `app/src-tauri/capabilities/default.json`;
  `opener:default` has open-url + reveal-item-in-dir but NOT open-path —
  a missing permission rejects the invoke silently. Never swallow errors:
  route failures through `fail()` (frontend) / `applog` (backend).
  **A path permission is only half of one.** `opener:allow-open-path` allows
  NOTHING on its own: the plugin's `is_path_allowed` ANDs the fs scope with
  "some allowed entry names a path", and a permission with no scope has no such
  entry — so the invoke rejects exactly as if it were missing. It needs the
  object form, `{"identifier": "opener:allow-open-path", "allow": [{"path":
  "**"}]}`. And `**` does not mean everything: glob runs with
  `require_literal_leading_dot`, which is TRUE by default on unix, so a dot
  COMPONENT never matches a wildcard — `**` covers `/Users/x/repo/f.ts` and
  rejects `/Users/x/repo/.worktrees/tree/f.ts`, which is every path this app
  exists to open. `plugins.opener.requireLiteralLeadingDot: false` in
  tauri.conf.json is what makes the scope mean what it reads as.
- **Logs: two files, one per process.** The app SHIM writes `app.log`: macOS
  `~/Library/Logs/<identifier>/app.log`, Linux
  `~/.local/share/<identifier>/logs/app.log` (HOME-relative; `XDG_DATA_HOME`
  is not read, ROADMAP). It holds the shim's lines only: its `startup` line,
  `engine:` (find, start, adopt, replace, quit), the window, and the shim's own
  `[panic]`s. The ENGINE is serve, and every serve on the machine (the app's,
  one started from the CLI, a sandbox's) writes `~/.cache/riverpup/serve.log`,
  a version line at each start; `grep '\[<pid>\]'` for one of them. That file
  has every command's work, the poll, the page's `log_event` lines (tagged
  `ui:`) and the engine's panics, and it is the one Settings → Logs shows
  (`log_info` reports whichever sink its process installed, and it runs in
  serve). Persisted UI settings: `ui-state.json` in the app config dir — written
  WHOLE-BLOB by the frontend, so the backend must never write into it (its own
  update would be erased by the next settings save; that is why each dock shell
  tab's last directory lives in a separate backend-owned `shell-cwds.json`).
- **Retiring a key from `ui-state.json` breaks a DOWNGRADE.** The blob is
  saved whole, so a key the new build stops writing is erased on disk, and an
  older build that still reads it falls back to its default. 0.43's first cut
  did that to `codex_permissions` when host policy took it over: a downgrade
  showed Auto-review, WIDER than the user's Ask, and wrote it back (rehearsal
  D6). Leave a retired key in the blob; `loadSettings` carries unknown keys
  already. Its twin: **a getter that returns the EFFECTIVE value is not a
  record of what the host holds.** `get_codex_permissions` answers host > env
  > config > default, so copying its answer anywhere a migration reads turns
  env or config into host policy; copy only after a set the host ACCEPTED.
- **A `place_panels` field whose global twin is a SEED must be optional.** Every
  key in that record also exists as a flat `Settings` key, and `panelsFor` uses
  the flat one as the seed for a lane with no entry. `updatePanels` writes the
  WHOLE record, so filling a field in from `cur` (which is already seeded) freezes
  the seed into a lane the user never set it in — and then spreads that stale
  value back over the global for the next lane to inherit. `dock_open`/`dock_tab`/
  `dock_width` get away with it because each is written by an act you can SEE;
  `files_md_zoom` is optional so that ABSENT keeps meaning "still inheriting".
  Every test passed with the bug in: the value written was always correct at the
  moment it was written.
- **A `.md`-wide zoom means every size inside it must be relative.** `--md-zoom`
  (inline on the scroll box) works because the whole `.md` block was converted —
  headings from `rem`, tables/badges from `--fs-*`, fences from `--term-size`,
  spacing from `--s*` — to `em` / `calc(… * var(--md-z))`. Two traps: a shared
  class the block merely BORROWS keeps its own px padding (`.code-text` inside
  `.md-fence`), and **form controls do not inherit font**, so `1em` on an
  `<input>` resolves against WebKit's ~13.33px control font, not the prose —
  `.md-check` needs `font-size: inherit` before `width: 1em` means anything.
- **An invalid `calc()` does not fall back to the old value — it falls back to
  the INITIAL one.** A `calc()` whose custom property fails to resolve is
  invalid at computed-value time, so the declaration is dropped: `gap` becomes
  `normal` (0), not the number you meant. The feedback dialog's spacing was
  written as `calc(n * var(--base))`, the base never resolved, and padding and
  borders survived while every gap vanished — which reads as a layout nobody
  styled rather than a variable nobody defined, i.e. exactly like the bug it
  was meant to fix. Two rounds were lost to it. Prefer literal values in a
  generated sheet; if you must use `var()` in `calc()`, assert the computed
  result, never the declaration.
- **A vendored widget in a shadow root sizes itself against OUR root.** The
  Orfis SDK lays out in `rem`, and `rem` is root-relative — it reads `html`,
  which this app pins to `--ui-rem` (15px), not the 16px the widget was drawn
  for. Everything rendered ~6% tight and nothing looked broken. `rem` cannot be
  re-based for a subtree, so the sheet is restated (`app/src/feedbackStyle.ts`).
  Two more from the same dialog, both invisible to every check that stopped at
  the module boundary: `inert` leaves an element fully VISIBLE while dropping
  its events, so inerting the dialog along with the background gives a perfect
  form that refuses every click; and `.modal-scrim` is a full-screen fixed
  scrim with its own `z-index`, not a marker — a shadow-hosted dialog cannot
  paint a light-DOM class, so it marks itself with a style-free attribute
  (`[data-dialog-open]`, in `DIALOG_OPEN`).
- **When a vendored library misbehaves, diff the REFERENCE integration before
  re-reading your own copy.** The feedback form's rows had no spacing because
  `gap` lives on `.panel` and the whole `<form>` is one of its children — the
  SDK gives form rows nothing. jobmepls carries four `margin-block-start` rules
  for exactly this, with a comment calling them "worth upstreaming". Three
  rounds were spent re-deriving it from our vendored bundle; one `diff` against
  the working integration would have ended it.
- Design tokens: `app/src/tokens.css` — everything scales off `--ui-rem`;
  terminal font is independent (`--term-*`). No UI libraries, plain CSS. "No UI
  libraries" means no COMPONENT/design-system libraries — a pure
  PARSER that emits data we render ourselves is allowed, and `marked` (lexer
  only, for the dock's markdown) is the one instance. Syntax highlighting is
  hand-rolled in `app/src/highlight.ts` for the same reason.
  **`mermaid` is the SECOND admitted exception, and only inside the docs viewer
  bundle (`app/viewer/`) — never `app/src`.** It does not fit through the
  `marked` door and should not be let in through it: it is not a parser that
  hands back data, it renders; it owns layout and theming; it injects ~4.4 KB of
  its own `<style>` into every SVG; it ships a sanitiser, which is a library
  telling you it puts untrusted input in a DOM; and it is 5.3 MB, about 95% of
  that bundle. It is admitted because a diagram is CONTENT, in a surface this
  app deliberately does not own, and because the alternative is not a weekend —
  it is Sugiyama layering and orthogonal edge routing. What makes it defensible
  is the boundary, not the argument: the viewer is a separate vite build
  (`vite.viewer.config.ts`, classic IIFE) and **never a second input to the
  app's**, so no shared chunk can hoist mermaid into `app/src`.
  `app/scripts/viewer-boundary-check.mjs` asserts that by walking the app's real
  import graph and, when a build exists, grepping `app/dist` — because
  "it is isolated" is otherwise a claim about a config file, and a config can be
  edited. Two traps that build found: **vite's LIB MODE does not define
  `process.env.NODE_ENV`**, so the bundle silently shipped React's development
  build (+1.9 MB, and the only symptom was a large file), and **a hash added to
  `style-src` beside `'unsafe-inline'` voids the keyword** and makes every
  diagram vanish while the prose still renders perfectly.
  **CodeMirror 6 is the THIRD admitted exception, on the owner's decision of
  2026-11-08. It began inside the Ideas companion window's own bundle only
  (`app/companion/`, built by `vite.companion.config.ts` into
  `app/dist/companion/`), never `app/src`.** Ideas need a real editor, and
  CodeMirror edits the markdown as TEXT, so the file on disk stays exactly what
  was typed. A rich-text editor that re-serializes markdown is not admitted.
  **On 2026-11-24 the owner moved it into the main app too**
  (`docs/proposals/workspace-chats.md` §4.5): ideas, plans and a workspace's
  memory are edited in the main window with the same editor, and the Ideas
  window is the floated form of the same pane. The rule is rewritten, not
  dropped: CodeMirror is imported by ONE module, `app/src/doc/editor.ts`, and
  both windows reach that module only through `app/src/doc/loadeditor.ts`'s
  dynamic `import()` with destructured names (a namespace import defeats
  tree-shaking, above), so the editor is a chunk fetched when a document is
  first opened and never part of the main window's entry chunk.
  `app/scripts/editor-boundary-check.mjs` holds exactly that: no other file in
  `app/src`, `app/companion` or `app/viewer` names an editor package, editor.ts
  has that one importer, and, when a build exists, exactly one of the app's
  built files carries CodeMirror, no page or chunk imports it statically, and
  it is not the file with the pane's own code (a static import folds the editor
  INTO App's chunk, which alone looks like one lazy file). The companion keeps
  its own build, and the check still holds that too. A new exception names its
  bundle and its check in this paragraph.
- **Driving the sandbox app by NAME drives the INSTALLED app — and it has no
  bundle id to address instead.** `sandbox.sh --app` runs `tauri dev`, which
  execs the UNBUNDLED binary (`<worktree>/target/debug/app` — the workspace
  shares one target dir); LaunchServices records it with a NULL bundle id and
  the name `app`, which is also the executable name inside
  `/Applications/Riverpup.app`. So `tell application "Riverpup"` resolves to
  the app the user is sitting in, `tell application id
  "com.riverpup.desktop.sbx"` resolves to NOTHING (that id only exists on
  a `tauri build` bundle), `tell process "app"` is a coin toss between the two,
  and a bare System Events `keystroke` goes to whatever window is frontmost —
  the one stray "x" this produced landed in the user's live session. The only
  safe handle is the PID: find it with `pgrep -fl 'ui-tweaks/target/'` (your
  worktree's path), prove it with `ps -o pid,command`, and quit it with `kill
  <pid>`. Do not script clicks or keys into it at all; the sandbox is for
  READING its own files (`~/Library/Application Support/
  com.riverpup.desktop.sbx/…`) and its app.log after using it by hand,
  and the mock harness is for everything that does not need real timing. If
  the sandbox is not running, stop — never fall back to whatever answers to a
  name.
- **`sandbox.sh` does not isolate `$HOME`, and that is right until it isn't.**
  The header says so deliberately ("testing an AI profile means checking that
  your global CLAUDE.md still loads"), and it is fatal for anything that READS
  `$HOME`: `mcpsetup::status()` parses `~/.claude.json`, so on a machine that
  already has the server the sandbox always reports `installed` and an offer can
  never appear. Reproducing `absent` needs a throwaway HOME — and the real
  `PATH` KEPT, because without it `worktrees` stops resolving, the state becomes
  `cli-missing`, and that state deliberately suppresses the offer, so you would
  measure the wrong thing and conclude the feature is broken. Point `CARGO_HOME`
  and `RUSTUP_HOME` at the real ones or the build re-downloads the registry.
  Second gap, unrelated, and now CLOSED: `--app` moves the CONFIG dir to
  `com.riverpup.desktop.sbx`, and `app.log` used to go to the **plain**
  identifier regardless, so a sandbox wrote into your real app's log unless
  HOME was faked. `log_dir()` read `APP_IDENT`, a `const`; it reads a runtime
  `IDENT` now, set in `.setup()` from `app.config().identifier` — the same
  field `app_config_dir()` is `config_dir().join(…)` of, which is why the
  config dir already followed the override and the log did not. One line is
  still written under the default: the `startup v… PATH=…` line, emitted
  before any app handle exists to ask. serve.log is NOT isolated at all: it is
  `$HOME/.cache/riverpup/serve.log` for every serve, so a sandbox's serve
  writes into yours, told apart only by its pid. And a faked HOME does not
  isolate WebKit either: it keys storage on NSHomeDirectory, so a
  HOME-isolated run still writes the REAL `~/Library/{Caches,WebKit}/
  <identifier>`. Use a throwaway identifier and remove exactly those two dirs
  afterwards.
- **Never give a scratch Claude its own `XDG_DATA_HOME`.** Claude's native
  install keeps its versions in `$XDG_DATA_HOME/claude/versions`; a Claude
  that finds none there installs itself there and RELINKS the real
  `~/.local/bin/claude` (HOME is not isolated) to that copy. On 2026-10-31
  an isolated-serve e2e did exactly that, its cleanup deleted the dir, and
  `claude` was a dangling link for the whole machine. Run every scratch
  Claude with `DISABLE_AUTOUPDATER=1`, so it can neither install nor relink
  anything. Isolate worktrees' state with `XDG_CONFIG_HOME`, `--config-dir`
  and the tmux socket, never `XDG_DATA_HOME`; `XDG_STATE_HOME` only together
  with `DISABLE_AUTOUPDATER=1`, because it also moves Claude's version locks
  (`$XDG_STATE_HOME/claude/locks`) and the scratch Claude stops seeing the
  real install's. `readlink ~/.local/bin/claude` before removing a scratch
  dir. And a Claude in auto mode (the user's settings reach it, HOME being
  shared) decides before any PermissionRequest: no prompt, no hook. An e2e
  of a prompt switches it to manual first (shift+tab).
- **A sandbox drive already has its own tmux server; probe it, never yours.**
  `sandbox.sh` (CLI and `--app`) unsets `TMUX` and sets
  `TMUX_TMPDIR=/tmp/wt-sbx-<uid>/<slug>`, overwriting whatever the caller
  passed. The app, its serve and the CLI all live on that server, and the
  script prints the line to inspect it: `env -u TMUX tmux -S
  /tmp/wt-sbx-<uid>/<slug>/tmux-<uid>/default ls`. `make dev-app` runs the
  same script. A build that is not an installed release refuses to start with
  the real identifier, with an inherited `$TMUX` (any server), or with no
  private `TMUX_TMPDIR` (`/tmp` however it is spelled)
  (`app/src-tauri/src/devguard.rs`). The override is
  `RIVERPUP_DEV_ALLOW_REAL=1`. A hand-rolled drive that skips sandbox.sh
  needs `env -u TMUX TMUX_TMPDIR=<short dir>` and its own identifier, or it
  refuses. The dir must be SHORT: a Unix socket path over 104 bytes on macOS
  fails with "File name too long", which a scratchpad path under
  `/private/tmp/claude-…/<session>/scratchpad` is. `/tmp/claude-<uid>/<x>`
  works. And `kill <app pid>` is a CRASH as far as the app is concerned: tao
  installs no SIGTERM handler, so the Exit arm never runs and the serve the
  app owns keeps running — which is the crash-leftover path, and the next
  launch adopts it (`owner: "app"` in serve.json). For two minutes: an
  app-owned serve with no client for `OWNED_IDLE_GRACE` (serve/mod.rs) stops
  itself, so a relaunch after that starts a fresh one, and a drive of the
  adopt path has to relaunch inside it. A clean quit is ⌘Q.
- **A vanished sandbox app means the human closed it.** `tauri dev` exits 0 when
  the window closes, which is indistinguishable from a clean shutdown because it
  is one; a harness kill is 143. Twice in one session that was reported as a
  crash and a relaunch started, once with a `setsid` "fix" for a problem that
  did not exist. Its state is readable afterwards — the config dir's
  `ui-state.json` shows which path was taken.
- **Never run the bundle's binary to probe it.**
  `target/release/bundle/macos/Riverpup.app/Contents/MacOS/app --version` is the
  GUI entry point — it LAUNCHES a second instance instead of printing a version.
  The file beside it, `Contents/MacOS/riverpup`, is the bundled CLI and DOES
  answer `--version`; that is what `app/scripts/sidecar.sh check` probes. On
  Linux the GUI is `usr/bin/riverpup-app` and the CLI
  `usr/lib/Riverpup/riverpup`, inside an AppImage or .deb that `sidecar.sh
  unpack` opens without running anything.
- **An AppImage hands its AppDir to everything the app starts — unless the
  spawn goes through `worktrees_core::childenv`.** AppRun (AppImageKit's
  classic one, which linuxdeploy bundles) and linuxdeploy-plugin-gtk's hook
  start the app with the mount (`$APPDIR`) at the FRONT of `PATH`,
  `LD_LIBRARY_PATH`, `XDG_DATA_DIRS`, `GI_TYPELIB_PATH`, `PYTHONPATH`, plus
  `PYTHONHOME`, `GTK_*`, `GDK_BACKEND=x11` and a cwd of `$APPDIR/usr`. The app
  and WebKit's children need all of it, so it stays in the app process; but a
  tmux server the app started handed it to every pane (measured: 20 such
  variables in `tmux show-environment -g` and in a pane's `env`, 23 in the
  login shell `fixup_gui_path` runs), so the user's git, ssh and python
  loaded the AppImage's libraries. **Every process the engine starts is made
  by `childenv::command(..)`**, never `Command::new` (a pty `CommandBuilder`
  gets `scrub_pty`, `term.rs`), and it is a no-op anywhere but an AppImage.
  ALL spawns, not the "user-facing" ones: the first cut listed those, and the
  Docker measurement found two login shells (`cli_binary`, pi's preflight)
  still leaking. `app/scripts/childenv-check.mjs` fails on a bare
  `Command::new` outside childenv.rs and tests. tauri's opener plugin
  (`xdg-open`) is NOT covered: it is not our spawn (ROADMAP).
- **A Claude session probe's `status` can be STALE BY DESIGN.**
  `~/.claude/sessions/<pid>.json` is rewritten on status transitions — but ALSO
  on a park, which moves `updatedAt` alone and carries a mid-flight `busy`
  forward forever (upstream anthropics/claude-code#87131). `updatedAt >
  statusUpdatedAt` means the last write did not set the status the file carries;
  that, plus `parkedJobId`, is what `busy_is_delegated` keys on. Age is NOT a
  substitute — a genuinely busy session can go minutes without a write, which is
  why the dot has no expiry. Anything new read out of that file needs the same
  question asked: which write set this field?
- **That probe file can carry its predecessor's TAIL, and a reader that skips
  quietly hides a live session from every surface at once.** (main)'s probe,
  written 2026-10-28 by Claude Code 2.1.301 and found 2026-10-29, was a whole
  object plus one stray `}`, a shorter write over a longer one that was never
  truncated. `serde_json` called that "trailing characters", and the session
  left the agent rows, the dots and `place_status` together, while
  `agent_turns` said it had "written no session file yet". `agent::parse_probe`
  takes the FIRST JSON value, which is the new write; that rule is for this one
  file we do not own, not a licence for trailing bytes anywhere else. A live
  pid's file that still does not parse is NAMED (`agent::scan_probes`: the
  transcript error, `doctor`, one serve.log line per path and mtime), because
  an agent missing for no stated reason looks exactly like one that never
  started. Never repair the file: restarting that Claude rewrites it.
- **A live Claude transcript's MTIME is not its last turn.** Claude Code keeps
  rewriting `~/.claude/projects/<mangled>/<sid>.jsonl` long after the session's
  last entry: measured across every transcript touched in a day, 24 of 28 had an
  mtime running from 12 minutes to **34 hours** ahead of the newest `timestamp`
  INSIDE the file. `backfill_worked` read that mtime to date a completion, so
  every launch re-dated every lane whose session was still up in tmux to "just
  finished" — and since the stamp is forward-only and the backfill runs on every
  launch, the unread ring came back on each restart, on exactly the lanes the
  user had just acked. `last_worked_epoch` is also the nav's row age and sort
  key, so the same read reshuffled the tree. Date a session by `transcript_epoch`
  (max `timestamp` over a tail of the file), never by `stat`. The general rule:
  for any file claude owns, the metadata describes claude's bookkeeping and only
  the CONTENT describes the work.
- **An agent's MODEL is in its transcript, never its probe — and a switch is
  written at once, for both CLIs.** Claude: the newest of an assistant reply's
  `message.model` or the ``<local-command-stdout>Set model to `X` `` entry
  `/model` writes immediately. Codex: the newest `turn_context.model` or
  `thread_settings_applied` in the rollout. The CLI writes that event AT the
  switch; one VS Code rollout, where it happened to land in the same second as
  a turn, once passed for proof it waited for the next message. Sample the
  client you are building for. Two more Codex rollout traps. Its own
  sub-agents (the auto-review "guardian": `source.subagent`,
  `parent_thread_id`) write rollouts with the SAME cwd that start LATER, so
  "newest rollout for this cwd" is routinely not the user's session. And the
  file exists seconds before its 20KB `session_meta` first line does, so never
  cache a miss on a line with no trailing newline. **Its `cli_version` is the
  version that STARTED the thread, not the one running it**: `codex resume
  <id>` appends to the same rollout and writes no new `session_meta`
  (measured 0.159.2 → 0.160.1, 2026-11-03), and every worktrees `open`
  resumes. So a running Codex's build comes from its PROCESS (start time
  against the installed file's ctime — npm stamps every extracted file
  1985-10-26, so never mtime — and its executable), and its exact thread
  from the rollout that process holds open (`harness_restart`,
  `codex::held_thread`). Claude's probe `version` IS the running process's.
  Turn STATE is in the rollout too, since 0.15x: `task_started`, then
  `task_complete` (`completed_at`, epoch secs) or `turn_aborted` on Esc —
  `codex::rollout_turn`. A count over live sessions reads as "no completion
  record exists" while their turns are simply still running, which is how a
  brief once concluded the rollout was not enough. Legacy `notify` sends only
  `agent-turn-complete`, nothing on Esc; `-c` hooks stop on a trust prompt.
  "Waiting on the user" is on disk NOWHERE — an approval's rollout tail is the
  same pending tool call as a running command — so the amber dot captures the
  pane of a mid-turn OR turn-less session (`activity::codex_panes`; the
  folder-trust prompt comes before any rollout, and three lanes sat on it all
  night reading idle, 2026-10-23) and keys on the modal's FOOTER being the
  bottom line, never on its question text, which history can quote. A codex
  session OUTLIVES codex (`codex …; exec "$SHELL"`), and a kill writes no
  `turn_aborted`, so a rollout ending on `task_started` means nothing until
  the pane is checked: `PaneList::session_runs_program` keys on
  "not a shell", never "is codex" — npm's codex runs as `node`. Anything the snapshot
  derives from agent state also needs its own re-list trigger. The poll
  re-lists on a tmux fingerprint change or every 30s, and neither a finished
  turn nor a `/model` moves tmux; `claude_activity` + `codex_models_moved`
  exist for that.
  **`agent_sessions.*.up` means a matching agent pane, not a tmux session.**
  A canonical shell can survive beside a live Codex sidecar; counting that
  shell as Claude makes the nav, agent cell and chat label lie. The snapshot
  keeps session existence in `tmux_session.up` and lifecycle so the lane
  remains open and closeable (`workspace::agent_session_names`).
  **Codex 0.15x runs on the ALTERNATE screen and never asks for the mouse**, so
  tmux holds no history and the wheel had nothing to scroll: `term_wheel` could
  only send ↑/↓, which Codex reads as composer history. We launch it inline
  (`--no-alt-screen`, `harness::Codex::launch_args`, resume too; needs
  codex-cli ≥ 0.81.0, older ones reject it and the lane falls to the shell).
  Measured on 0.159.0: the transcript lands in tmux history, a resize clears
  and re-emits it instead of stacking copies, and the modals still end on their
  footer in a visible-screen capture (`tests/fixtures/codex-inline/`).
  Alt-screen Codex does scroll itself on PageUp/PageDown, but only a page at a
  time, behind a "Back to bottom" mode that Esc leaves.
- **Harness updates follow the executable, not a tool name.** A Codex binary
  under `~/.vscode/extensions/` belongs to the extension, even when the npm
  registry has a newer Codex; `npm install -g` would install a different copy.
  Pi's official installer puts a launcher at `~/.pi/agent/bin/pi` (often linked
  from `~/.local/bin/pi`), with `install/managed-install.json` and
  `install/current-version`; the launcher is NOT a release binary. `pi update`
  can be replaced by `PI_SELF_UPDATE_COMMAND` or `selfUpdateCommand` in the
  user's Pi settings, so the app refuses a button when either is set. Kimi's
  old Python/uv `kimi-cli` is archived; current Kimi Code is native or npm.
- **A predicate that gates a DISPLAY must not also gate a WRITE.** The dot slot
  shows one glyph, so `unreadOf` subtracts live activity — correct for painting,
  and fatal as the ack's guard: a visit to a lane whose session sits at
  `waiting` (the state it is in *because* it wants you) spent nothing, and the
  ring returned the moment that session went quiet. `unseenWork` is the FACT and
  guards the write; `unreadOf` is the fact minus live state and only paints.
  `afterglow-check.mjs` pins which one reaches `ack`.
- **`document.visibilityState` works here** — WKWebView fires `visibilitychange`
  on minimize, ⌘H, Space switch and full occlusion (confirmed on a real build via
  logged transitions). The Tauri issues claiming otherwise are Windows/WebView2.
  No `objc2`/NSWindow occlusion observer needed. It does NOT fire on plain focus
  loss, which is correct: a visible-but-unfocused window is still being read.
- Measuring anything in the app: `app.log` timestamps are **UTC**, most harness
  output is local. Cross-reference before trusting a window-state measurement —
  a "hidden" run that showed MORE work turned out to have flapped visible five
  times mid-window.
- macOS FS is case-insensitive: `Settings.tsx` collided with `settings.ts`
  once (component is `SettingsSheet.tsx`). Watch new filenames.

## Release

1. CHANGELOG: move `[Unreleased]` into `## [x.y.z] - date` (release.yml uses
   the section as notes; the app shows it as "What's new" — it ships in the
   binary via include_str!). Read the section against the FINAL state, not
   bullet by bullet: one assembled from a PR stack carries bullets written for
   an intermediate PR, and v0.43.0's ipc.ts bullet said "nothing changes" for
   the app that #524, in the same release, made serve's client.
2. Bump workspace `Cargo.toml` AND `install.sh`'s `SCRIPT_VERSION`, then
   `cargo update --workspace` for Cargo.lock → PR → merge. Never a bare
   `cargo update`: it drags third-party upgrades into the release commit.
   (A piped installer cannot see its URL, so a tagged copy knows its
   tag only by carrying it; `test/misc.bats`, `make release` and release.yml
   all refuse a mismatch.)
3. `make release VERSION=x.y.z` → `git push origin main vx.y.z` (the tag runs
   publish.yml, below).
   ⚠ **The app-bundle job builds the docs viewer's browser bundle and gates
   the server that serves it**: the gate step runs the docs-server boundary
   tests by exact name, which start the real server and, over a raw loopback
   socket, require `403` for a foreign `Host` and *not* 403 for a loopback one
   — both directions, so a server that refuses everything cannot ship either.
   It greps for `test result: ok. 4 passed`, because a renamed test turns
   `--exact` into a filter that matches nothing and exits **0**. `mo`, the
   third-party viewer this used to build from source and the reason the gate
   existed, is gone (it never validated `Host` — GHSA-6pff-wf7m-6f5h, reported
   2026-09-16); `place-docs.md` §17 is what replaced it, and there is no
   `vars.VIEWER_MO_*` any more.
4. release.yml: CLI ×4 targets + SIGNED app bundles ×4 + latest.json, built,
   checked and assembled into ONE `release-dist` artifact — and nothing that
   publishes; it runs only when called. **publish.yml** (the `v*` tag) calls it
   with `dry_run: false` and the signing key, then creates the release from
   exactly that artifact; it is the one workflow holding `contents: write`.
   **release-dry-run.yml** calls the same file with `dry_run: true` on every
   PR touching the packaging (the three workflows, `tauri*.conf.json`,
   `sidecar.sh`, `app/package.json`, the Makefile, install.sh): both Linux
   arches + both Mac apps, every assertion, a throwaway updater key made
   in the job, latest.json assembled, no secrets passed — and the bundle step
   refuses the real key in a dry run. So a release runs the steps the last
   packaging PR already ran (~30 runner-minutes, ~12 wall-clock, $0 on a
   public repo). It is not `if: inputs.publish` in one file for two reasons: a
   tag push carries no inputs, so that guard reads empty, and Actions' loose
   equality makes empty == false — the real release would silently skip its
   own publish; and a called workflow can never hold more than its caller
   grants, so keeping `contents: write` out of release.yml keeps it off the
   PR path entirely. `app/scripts/release-dryrun-check.mjs` pins the split.
   A dry run that fails to START is a zero-job run that only
   `gh run list --commit <sha>` shows. The app bundles are macOS (arm64; x86_64 cross-built on arm64 and never executed)
   and Linux (x86_64 on `ubuntu-latest`, arm64 on `ubuntu-24.04-arm` — free
   for a public repo; WebKitGTK is never cross-built), each Linux one an
   AppImage + a .deb. Updater signing key: repo secret
   `TAURI_SIGNING_PRIVATE_KEY`; local backup `~/.tauri/worktrees-updater.key`
   — irreplaceable, never commit it. createUpdaterArtifacts signs the macOS
   tarball, the AppImage AND the .deb (each `.sig` over the whole file), and
   latest.json carries `darwin-*`, `linux-*` (the AppImage) and `linux-*-deb`:
   the updater asks for `<os>-<arch>-<installer>` first, so a .deb install
   gets a .deb (`pkexec dpkg -i`) and an AppImage rewrites itself.
   **Each app bundle carries the CLI for its own arch** — macOS
   `Contents/MacOS/riverpup`, Linux `usr/lib/Riverpup/riverpup` (`/usr/lib/…`
   from a .deb, `$APPDIR/usr/lib/…` in an AppImage: both are
   `resource_dir()/riverpup`) — a PRIVATE sidecar for the app (it starts
   `riverpup serve` with it), never on PATH; install.sh is still how the CLI reaches
   PATH (ROADMAP, "Option A"). **Nor is it ever HANDED OUT**: running as
   serve, its `current_exe()` IS the bundle, and `profile::worktrees_bin()` —
   which every MCP entry (Claude, Codex, pi, kimi, a profile's), hook and pane
   helper is written from — took any `current_exe()` named `worktrees` as the
   user's CLI, so `mcpsetup` would have put `<bundle>/Contents/MacOS/worktrees`
   (on Linux a per-launch `/tmp/.mount_*`) into the user's GLOBAL Claude config
   (rehearsal D1). `is_bundled_cli` refuses it by path (`Contents/MacOS/`,
   `usr/lib/<x>/`) and the lookup falls through to PATH, as the in-process app
   always did; a test reads tauri.conf.json's `files`, so a moved layout fails
   it. It is the path, not `APPDIR`, because serve starts with that scrubbed.
   The sidecar lane had written this down as safe ("in the app,
   `current_exe()` is `Contents/MacOS/app`"), which was true of the GUI
   process one phase before serve ran the same core AS the sidecar: a note
   about `current_exe()` describes a PROCESS, so re-check it whenever code
   moves into another one.
   The copy gets there through tauri.conf.json's per-format `files` mappings
   (`bundle.macOS.files`, `linux.deb.files`, `linux.appimage.files`), NOT `externalBin`, which is wrong twice over:
   tauri-build copies it from the BUILD SCRIPT in every profile (a clean `cargo
   check -p app` fails: "resource path `binaries/worktrees-<triple>` doesn't
   exist"), and on Linux it lands in `usr/bin` — `/usr/bin/worktrees` from a
   .deb, and first on the AppImage app's own PATH (measured: the app's MCP
   setup then resolved `worktrees` to it). Only the bundler reads `files`, and
   it FAILS with nothing staged ("Failed to copy custom files"), so a bundle
   cannot ship without it. `app/scripts/sidecar.sh stage` builds and stages it;
   `check` runs on the .app AND the unpacked updater tarball, and on the
   AppImage and .deb (unpacked with unsquashfs at the ELF-computed offset /
   `dpkg-deb`, never run): regular executable file, arch = the target's and
   the GUI's (`lipo` / the ELF header), version = the tag, and on Linux nothing
   in usr/bin. `--version` runs only on a native one; otherwise the version is
   read as data from stale.rs's marker. The AppImage's copy is not
   byte-identical to the build: linuxdeploy's patchelf adds `RUNPATH=$ORIGIN`.
   The GUI is `riverpup-app` on Linux (`tauri.linux.conf.json`'s
   `mainBinaryName`; a .deb would otherwise install `/usr/bin/app`). The .deb
   also ships `/usr/bin/worktrees-app`, a wrapper that execs `riverpup-app`:
   an older app's in-app update relaunches that path. tmux and
   git are never bundled: the .deb `Depends: tmux, git` and the AppImage, like
   the .app, uses the system's — release.yml asserts both.
5. Users update from inside the app (Settings → Version: CLI + app buttons)
   or by re-running install.sh.

**Rehearsing an in-app update takes one patched line.** The recipe that drove
v0.42.0 → 0.43.0 → 0.43.1 through the real updater is in
`docs/sessions/2026-10-21-server-edition/rehearsal-report.md`. Updater
`endpoints` in `--config` do NOT make "Update app" appear: its "latest" is
`latest_release_tag()`'s hardcoded github.com curl, so point that line at a
local server and set every proxy variable to a dead `127.0.0.1:9` as proof
nothing else left the machine. An in-app relaunch (`relaunch()`, an updater
install) spawns `Contents/MacOS/<exe>` DIRECTLY, not via LaunchServices, so an
isolated environment survives it. Use a throwaway identifier and HOME (WebKit
still escapes HOME, see `sandbox.sh` above), and stop everything by pid.

## Local installs

- CLI stable: `install.sh` (copies). `make install` SYMLINKS the clone's
  build — every rebuild silently becomes "stable"; don't use it for that.
- App: `make install-app` → /Applications (local builds skip Gatekeeper); on
  Linux it builds the AppImage and installs `~/Applications/worktrees.AppImage`
  (no desktop entry — `install.sh --with-app` writes that). It stages and
  checks the CLI sidecar exactly as release.yml does, so every local install
  exercises the release's path. `APPDIR=<dir>` installs elsewhere — use a
  scratch dir to inspect a build without replacing the app the user is
  running. A Mac cannot build the Linux app; a Docker `ubuntu:24.04` with CI's
  apt set plus `xdg-utils` (the AppImage bundler copies `xdg-open` in) and the
  pinned pnpm installed directly — not through corepack, which refuses the
  pin from the repo root — runs the Linux branch as is.
- **macOS re-asks its privacy prompts after every build, and that is signing,
  not a bug.** TCC keys "worktrees would like to access data from other apps"
  to the designated requirement; ad-hoc/linker-signed code (everything cargo
  and tauri produce here) has `designated => cdhash H"…"`, a new identity per
  build. `codesign -d -r- <path>` shows which you have. Grants are recorded per
  TARGET app's data dir, so one build asks several times. Signing with any
  cert-backed identity makes them stick — but re-signing does NOT affect a
  RUNNING process (identity is fixed at exec) nor a tmux server it already
  started (responsible-process attribution is inherited at spawn and outlives
  reparenting to launchd), so a correct fix looks like a failed one until the
  app is quit+reopened and the old server is gone: check `ps -o lstart` on the
  tmux server before concluding otherwise. Don't try to diagnose from TCC.db —
  reading it needs Full Disk Access on the TERMINAL, and the tccd log is
  redacted. Releases stay ad-hoc; see ROADMAP for the distribution tier (and
  why the Mac App Store is not it).
- **A TCC denial takes CONTENTS and leaves metadata, and the read that hits it
  is serve's.** Measured on macOS 27.0 inside an already-refused directory
  (the FDA-class `~/Library/Safari`, which never prompts — never probe
  Documents/Desktop/Downloads, whose first touch raises a prompt): `lstat` and
  `realpath` answer, `readdir` and `open` get EPERM. So `canonicalize`, the
  `file(path)` resolver and `guard_under_projects` all let a denied path
  through and the failure is `list_dir`'s bare `Operation not permitted (os
  error 1)`, with no path in it. The Files-and-Folders class itself is NOT
  measured — it needs a reset to provoke, and `tccutil reset` is the user's
  call. The denial is the app's because serve inherits the app's
  responsibility at spawn; serve learns the app's bundle id only from
  `RIVERPUP_RESPONSIBLE_APP` (`engine.rs`), and a serve started from a
  terminal has none and names no app (`worktrees_api::macprivacy`). Do not
  try to prove attribution with `responsibility_get_pid_responsible_for_pid`:
  unprivileged and unsigned it answers "itself" for every pid, including a
  plain `fork` child, and `launchctl procinfo` needs root.

## Decisions

`docs/adr/` holds decisions that must survive being forgotten. Read them before
adding config surface. **ADR 0001: a cloned repo never supplies argv** — no
`[hooks]`, no `[infra] up/stop/down`, no per-lane `up_cmd`. `projcfg.rs`'s
`USER_ONLY_KEYS` makes them hard parse errors, and `DESIGN.md` still *describes*
them (marked superseded) because it was written before the reversal.

## Planning docs

`task_plan.md` / `findings.md` / `progress.md` are gitignored working memory —
read them at session start, keep them current. At close-out they get
tarballed into the session archive (see below). `_tmp/` is a user symlink
(iCloud) where screenshots for review land.

## Scratch files

Screenshots, harness output, and other throwaway artifacts go in
`~/.cache/riverpup/<project>/<worktree-name>/` (e.g.
`~/.cache/riverpup/worktrees/ui-changes/`) — never the repo root.

The Playwright MCP tools can't honour that directly: they refuse any path
outside the repo ("outside allowed roots") and drop their own output in
`.playwright-mcp/`. Let them write into the repo, then MOVE the artifacts to
the cache dir before close-out.

## Close-out ritual

When a work stream is done and the session is about to be `/clear`ed, run
the `/close-out` skill. It lives IN the repo at
`.claude/skills/close-out/SKILL.md` (linked for Codex at
`.agents/skills/close-out`), written by `worktrees rules apply` since #496;
`worktrees rules status` says whether it is current. Do not hand-edit it — an
edit makes it stop updating. This repo's paths, gates, index and branch naming
live in `.claude/close-out.md`, which the skill reads; edit THAT file. Short
version: scratch → `~/.cache/riverpup/…`, session summary + planning tarball
→ `docs/sessions/<date>-<slug>/` + a row in `docs/sessions/index.md`
(committed), stragglers → `ROADMAP.md`, one squash-merged PR, then park the
lane on its own `<lane>-next` idle base (lane = worktree here; the notes
below say `<tree>-next` for the same thing).

**A personal `~/.claude/skills/close-out` outranks the repo's copy.** Claude
Code resolves a name clash personal-over-project, so while the 2026-08-10
global copy (linked from `~/workspace/claude-skills`) is still installed, THAT
is what `/close-out` runs on this machine, and the repo copy is what every
other machine and session runs. Drop this paragraph once it is retired.

**A matching commit SUBJECT is not a merge check.** Squash-merge rewrites the
SHA, so `git rev-list --count origin/main..<branch>` reports every merged side
branch as unmerged and the tempting shortcut is to match subjects against
main's log. That mis-cleared `bug-fixes-codesign-local-installs` as a merged
leftover during one close-out: its subject fuzzily matched a DIFFERENT
session's close-out commit, while the branch is in fact PR #124, closed not
merged, deliberately parked and documented in ROADMAP. Prove content presence
instead — `git cat-file -e origin/main:<path>` for the paths the branch
touched, or diff the branch against main for them (main being strictly ahead
is the signal that the work landed and was built on). A parked branch and a
merged leftover look identical from the ref alone, and only one of them is
safe to `-D`.

**`gh pr merge` reports a failure it did not cause.** From a side worktree it
dies with *fatal: 'main' is already used by worktree at …* — that is `gh`'s
local checkout step, AFTER the merge landed on GitHub. Check
`gh pr view <n> --json state,mergeCommit` before retrying, or you will re-merge
a merged PR. Same shared-branch rule as below, from a new direction.
**And it takes `--delete-branch` down with it**: that runs after the step that
died, so a successful merge leaves the remote branch behind. `git push origin
--delete <branch>` it by hand, and do not read the surviving branch as evidence
that the merge did not happen — it is the same one failure, twice.

**Tag the release from the worktree that already owns `main`** (the repo root).
`git checkout -B main` inside a side worktree moves the SHARED branch ref out
from under it, leaving the root on the new commit with a stale working tree and
phantom "modifications" — the inverse of the release, staged. Recoverable with
`reset --hard`, but check for untracked files first.

**No `checkout -B` is required to hit this.** Any branch checked out in TWO
worktrees does it: whoever moves the ref wins, the other tree keeps a stale
working copy, and its index reads as the inverse of everything that landed in
between — 600 lines of deletions that are not real. The reflog will not show it
(it records only that tree's own checkouts), so prove it before resetting:
`diff <(git diff --cached) <(git diff <branch-tip> <the-commit-you-were-on>)`
empty ⇒ the tree is exactly the old commit and there is nothing local to lose.
Give every worktree its own idle base (`<tree>-next`); `.claude/close-out.md`
lists them.

Branch off a FRESHLY FETCHED `origin/main`, and check with
`git rev-list --left-right --count origin/main...HEAD` — an idle worktree's
last commit can look like the tip and not be. PR numbers are not merge order:
a long-lived PR merges after higher-numbered ones, so a worktree parked on
"close out #83" was a commit behind because #72 landed later.

<!-- worktrees:rules v3 sha=7c7f513938833587 — managed by `riverpup rules apply`; edit outside this block, or it stops updating -->
## Working with Riverpup

This repository is managed by [Riverpup](https://github.com/penard-monkey/worktrees):
every branch lives in its own LANE, a git worktree under `.worktrees/<slug>`
plus a tmux session. `(main)` is the repository root's lane, stays on the
default branch and never has a worker. If Riverpup launched you, you also have the `worktrees` skill: it is
newer than this section and wins where they differ (`riverpup guide` prints
it). Without Riverpup installed, ignore this section.

- **Branch work:** MCP `create_worktree {branch}` or `riverpup new <branch>
  --no-attach`, then work in `.worktrees/<slug>`. Never `git worktree add`;
  never switch branches in `(main)` or in a lane that is not yours.
- **Start a worker** (hand work to another agent in a new lane): `create_worktree {branch,
  provider, model, brief}` or `riverpup new <branch> --ai claude --brief
  "<text>" --no-attach`. The brief lands in `.planning/brief.md` and is the
  whole handover: goal, deliverable, rules, and when to stop and report. Never
  type an agent command into a pane.
- **Which tool:** `list_places` (every lane) · `place_status` (one lane: is
  its agent busy, what is its plan) · `report` / `messages` / `wait` (talk
  between lanes, wait for an agent to go idle) · `send` (type into a Codex or
  pi pane; check it is not mid-input first) · `show_doc` (open a file for the
  user) · `set_note` / `set_lifecycle` · `remove_worktree` (needs `confirm`).
  Claude sessions can also `SendMessage` the lane's tmux session name.
- **A lane with a running agent belongs to that agent.** Do not edit its
  tree; message it.
- **Planning:** plans are working memory in `.planning/` inside each lane
  (`task_plan.md`, `findings.md`, `progress.md`). Not committed.
- **Finishing:** a worker commits, runs its gates and reports to the lane that
  briefed it; it does not push, open a PR or merge unless the user asked that
  worker to. `(main)` pushes the worker's branch, opens the PR and merges, as far
  as the user asked, and a brief never grants more or hands over credentials.
  Branch work you did yourself, in your own lane: push and open the PR from it.
  After it merges, remove the lane or park it on a fresh `<lane>-next`
  branch. At the end of a work stream, run the `close-out` skill.
- **A repository with no `user.email` of its own:** before its first commit,
  ask the owner which name and email its commits are by and set them in that
  repository (`git config user.name …`, `git config user.email …`), never the
  global config; never commit with the global identity.
- **Never touch:** another lane's working tree, a branch checked out in
  another worktree, a harness's own state files (`~/.claude.json`), or a
  running app you did not start.
<!-- worktrees:rules end -->
