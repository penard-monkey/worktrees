---
title: "kimi — manual verification checklist"
---

# kimi — manual verification checklist

Everything here depends on how a real `kimi` (Kimi Code) behaves. None of it
runs in CI: the bats suite drives fake `git`/`tmux` shims and a `kimi` shim
that only logs its argv. The automated gates prove that worktrees *composes
the right launch*, reads the right files and writes the right place files.
They prove nothing about what kimi then does.

**Re-run this whenever kimi is upgraded** (`kimi --version`; it auto-updates
by default, `[upgrade] auto_install` in its `tui.toml`). The wire log, the
screens and the session layout are pinned by fixtures to one version:

| Fixture | Version | Where |
|---|---|---|
| wire log: turns, an approval, a reject, an Esc | 2.2.0 | `crates/worktrees-core/tests/fixtures/kimi-wire/2.2.0/turns.jsonl` |
| wire log: a question modal | 2.2.0 | `…/kimi-wire/2.2.0/question.jsonl` |
| wire log: a session-only `/model` switch (`config.update`) | 2.2.0 | `…/kimi-wire/2.2.0/model-switch.jsonl` |
| wire log: a message queued behind a turn | 2.2.0 | `…/kimi-wire/2.2.0/queued.jsonl` |
| wire log: turns for the chat (text, tools, approvals, a question, an Esc) | 2.2.0 | `…/kimi-wire/2.2.0/transcript.jsonl` |
| screens: idle, typed, busy-typed, busy-queued, trust, approval, question | 2.2.0 | `…/kimi-screen/2.2.0/` |
| screens by permission mode: Ask When Needed idle, its dangerous-command approval, a resume, Always Ask's approval, Never Ask idle | 2.8.1 | `…/kimi-screen/2.8.1/` (its README) |
| wire log: background-task notifications chained as turns, an approval "for this session", a finished last turn | 2.8.1 | `…/kimi-wire/2.8.1/background-tasks.jsonl` |

The wire fixtures keep only the record types the reader uses, scrubbed of
kimi's system prompt and every reply; the prompts in them are the probe's own.
The 2.8.1 one is a real lane's log cut to event types, ids, reasons and
times, every prompt replaced by `<scrubbed>`.

**2.8.1 changed the wire log's turn records** (found 2026-11-27, a finished
lane green on every surface): no `agent.turn.started` / `agent.turn.ended`
and no `llm.request`. A turn opens with `turn.prompt` and closes with
`turn.ended` (`reason: completed`, `continuation: "turn"` when a background
task's notification starts the next turn a millisecond later, `"none"` when
nothing follows). `kimi::wire_turn` reads both shapes. The model alias is now
only in `profile.bind` (the log's 4th line, ~200 KB with the system prompt)
and, presumably, `config.update` on a switch (not measured on 2.8.1), so the
reader takes the session's start from the head (`kimi::head_model`).

Last run: 2026-10-19, kimi 2.2.0, `kimi-code/kimi-for-coding-highspeed`,
through the branch's release CLI on a private tmux socket (`TMUX_TMPDIR` with
`TMUX` unset), in a scratch repo. Every box ticked below was seen on that run;
an open box says what covers it instead. Section 10 (the app) is the
end-to-end lane, to be run by hand.

```sh
kimi --version              # built against 2.2.0
worktrees doctor --kimi     # which kimi, trust, MCP, its models, the last opener
```

## Ground rules

- A **scratch repo** and a **throwaway tmux server**:
  `env -u TMUX TMUX_TMPDIR=<dir> worktrees …`, and `tmux -S <dir>/tmux-$UID/default …`
  for every tmux call. Never a bare `tmux kill-server`.
- A **throwaway `XDG_CONFIG_HOME`** for `trust kimi` / `mcp --install --ai kimi`,
  so your real `~/.config/worktrees/config.toml` is not touched.
- **Never write under `~/.kimi-code/`.** kimi writes its own sessions,
  `workspace-trust/` and `workspaces.json` there as you probe; delete the
  scratch repo's sessions by hand afterwards
  (`~/.kimi-code/sessions/wd_<place>_*`) if you want them gone.
- **Never read `~/.kimi-code/credentials` or `oauth`**, and never run
  `kimi provider list --json`: it prints the provider API key. worktrees reads
  only the `[models.*]` tables of `config.toml` (`kimimodels`).
- In kimi's `/model` picker, **Enter makes the choice kimi's DEFAULT** (it
  writes `default_model` into `~/.kimi-code/config.toml`). Use **Alt+S**
  (session-only) when probing.

```sh
S=~/.cache/worktrees/scratch-kimi; mkdir -p $S/tmux $S/xdg
git -C $S init repo && git -C $S/repo commit --allow-empty -m init
cd $S/repo
alias wt='env -u TMUX TMUX_TMPDIR=$S/tmux XDG_CONFIG_HOME=$S/xdg worktrees'
t() { env -u TMUX tmux -S "$(ls -d $S/tmux/tmux-*/default)" "$@"; }
```

## 1. Launch and the deferred opener

```sh
wt new lane1 --ai kimi --model kimi-code/kimi-for-coding-highspeed --no-attach --no-spare \
  --brief "Reply with the single word PONG. Do not run tools."
t display -p -t '=repo-lane1~agent~kimi:' '#{pane_start_command}'
```

- [x] The command is `( '<worktrees>' kimi-opener --pane "$TMUX_PANE" --dir '<place>' --since <ms> … & ); kimi -m '<alias>'; exec …` — **no opener word after kimi** (it has no positional prompt: a trailing word is `unknown command`).
- [x] kimi shows **Trust this folder?** — every place is a new folder to kimi, even under a trusted repo. `place_status` says **waiting**; the helper waits and types nothing.
- [x] Answer it (Enter on *Trust and continue*). The helper then types `Read .planning/brief.md and begin.` into the empty composer, presses Enter, and kimi answers PONG.
- [x] `<git common dir>/worktrees-kimi-opener.log` gains `… lane1: delivered`; `doctor --kimi` and the lane's `place_status` agent row (`opener`) show the same line. The helper process is gone.
- [x] `pane_current_command` reads `kimi`; `place_status` names the provider **kimi**.

## 2. The opener gives up, bounded

Start a NEW tmux server so the bound reaches the pane's environment:

```sh
mkdir -p $S/tmux3
env -u TMUX TMUX_TMPDIR=$S/tmux3 XDG_CONFIG_HOME=$S/xdg WORKTREES_KIMI_OPENER_WAIT_MS=8000 \
  worktrees new lane4 --ai kimi --no-attach --no-spare --brief "Reply PONG4."
sleep 14; tail -1 .git/worktrees-kimi-opener.log
```

- [x] `lane4: not delivered: gave up waiting (the trust prompt was never answered)`.
- [x] The trust modal is still on screen, untouched — nothing was typed into it.

## 3. Activity: busy, waiting, done

**On every upgrade, re-measure the start of a session's log.** A wire log with
events and no turn boundary in its tail reads as a RUNNING turn
(`kimi::wire_turn`). On 2.2.0 `metadata`/`profile.bind` land ~20 ms before the
first `agent.turn.started`, at the first message; a kimi that wrote
`profile.bind` at LAUNCH would show every fresh lane busy forever. Open a lane,
send nothing, and check `place_status` says idle.

- [x] `wait until: idle` called right after `new` (trusted, so no modal) holds while kimi starts and while the opener is pending, then returns `idle` with a `last_done` once the brief's turn ends.
- [ ] An approval (a Bash call) is **waiting** in `place_status` — from kimi's log (`interaction.request`), no screen needed; a question (`AskUserQuestion`) likewise. (The log records were captured live on 2.2.0 and, for an approval, on 2.8.1; the reading is unit-tested on both.)
- [x] After the turn: **idle**, `last_done` from the turn's own end record (`agent.turn.ended` on 2.2.0, `turn.ended` on 2.8.1). **2.8.1, 2026-11-27**: a live lane that finished at 13:13 read `idle`, `last_done` 13:13, through the branch's release CLI's `place_status` and `wait until: idle` (it returned at once); the installed 0.55.0 said `busy` and `wait` timed out. A second turn the same lane ran from 13:28 (six turns chained by background-task notices) read `busy` throughout and `idle` with `last_done` 13:49:17 within one 15 s poll of its `turn.ended`; 0.55.0 still said `busy`.
- [x] The agent row's `model` is the alias. Passed on 2.2.0. On 2.8.1 the alias's only record is `profile.bind`, the log's head (`llm.request` is gone), so it is read from the head once per log (`kimi::head_model`); a `/model` switch in the tail still wins. **2.8.1, 2026-11-27**: the live lane's 2 MB log, `model: null` before, `kimi-code/k3.1-pro` after.
- [ ] Esc mid-turn: `agent.turn.ended` with `outcome: aborted` → idle with no `last_done` (an Esc is not finished work). (Captured live on 2.2.0; unit-tested.) On 2.8.1 an Esc's `turn.ended` `reason` is NOT measured; any reason but `completed` reads as aborted.

## 4. send

```sh
# from an MCP client in the repo (worktrees mcp --mutations):
send {slug: "lane1", text: "Reply with the single word ACK. Do not run tools."}
```

- [x] Idle: `delivered: true, queued: false`, confirmed from a new `turn.prompt` in kimi's log; kimi answers ACK.
- [x] Busy: a second send while kimi works answers `queued: true` — kimi lists it above the composer (`❯ …` / `↑ to edit · ctrl-s to steer immediately`) and logs it only when its turn starts.
- [ ] With an approval open, `send` is refused before any key is typed. (Unit-tested on the captured screen.)
- [ ] While a lane's opener is still pending, `send` is refused ("still being handed its brief").

## 4b. The chat (agent_turns, agent_tool_call, agent_interrupt)

Read and verified on 2026-11-06 against a REAL session through a scratch
serve (handshake v1 over the loopback socket; the branch's release CLI; a
scratch config dir + registry, the real tmux server and `~/.kimi-code`): the
chat's turns came back from THIS session's live wire log (its approvals as
permission steps — one "approve once", then "for this session" — and a Read's
path-only detail); `agent_send` delivered a line into a scratch lane
(`delivered: true`); `agent_interrupt` stopped a long count with ONE Esc and
answered `interrupted: true`, the wire log ending `outcome: aborted`.
Re-run on every kimi upgrade — the record shapes are kimi's, not a published
API:

- [ ] `agent_turns` answers this session's turns (user text, reply text,
      tools with their one-line summaries, permission steps allowed/refused,
      questions with their picks). The fixtures pin the shapes.
- [ ] The orders an approval's `interaction.request` can land BEFORE its
      `tool.call`, a question's after, and a REJECTED approval has no call at
      all — the reader builds the step at the resolution (`transcript.jsonl`
      is in the request-first order, measured on the real log above).
- [ ] `agent_interrupt` refuses while an approval/question/trust modal is up
      (Esc would cancel it), on a draft, and on an idle lane; stops a running
      turn once (the wire log, not the screen, is the witness).
- [ ] A turn's `id` is its `turn.prompt`'s `promptId` (a ULID on the real
      logs measured), and `agent_turn_text` returns a long reply whole by it:
      the chat's **Show full reply**. Not yet run live (added 2026-11-12, after
      the main merge); the fixture pins it.
- [ ] In the app: a kimi place opens on Chat, turns render, the Stop button
      works, and a queued message shows `queued: true`. (Unit-tested on the
      fixtures + the mock's `ledger-sync`; the by-hand pass is §10.)

## 5. Resume

```sh
wt close lane1 -y
wt open lane1 --ai kimi -r --no-attach --no-spare
```

- [x] The command is `kimi -S 'session_<uuid>'` — the place's own session (its `state.json` `cwd` is the place, created no earlier than the place) — and **no `-m`**: kimi reopens on the session's own model.
- [x] With no session for the place, `-r` launches fresh (never `-c`, which picks the newest session for the DIRECTORY, a removed place's included).
- [x] `-S` with an id kimi does not have: `Session "…" not found`, exit 1, nothing created (why the id is resolved, never guessed).

## 5b. Permission mode (2.8.1, 2026-11-27)

Settings → Agent policy → Kimi permissions (host policy `kimi_permissions`,
then `$WORKTREES_KIMI_PERMISSIONS`, then `kimi_permissions` in config.toml,
then Ask When Needed). Findings and the "risky" table:
`docs/proposals/harness-permission-modes.md`.

- [x] Ask When Needed launches `kimi --yolo …`, Never Ask `kimi --auto …`, Always Ask adds nothing; a resume is `kimi --yolo -S '<id>'`. kimi's status row starts with `Ask When Needed` / `Never Ask` and names nothing in Always Ask.
- [x] Ask When Needed still asks for `rm -rf` inside the place ("Dangerous: recursive delete"), not for a commit, network, an edit or a write outside the place. Always Ask asks for `touch`. The file tools refuse `.env` in every mode.
- [x] The opener's empty-composer wait and the approval-as-modal read work on every mode's screen (`kimi_2_8_1_screens_read_in_either_permission_mode`). Not yet driven end to end through `worktrees new --brief`.
- [x] A resume keeps the conversation's mode: `kimi -S <id>` with no flag comes back in the mode it was last in, and kimi has no flag or variable for Always Ask. So under Always Ask a launch that may resume warns, and `doctor --kimi` warns, when the place's conversation is in another mode.
- [x] `/permission` and `/yolo` change the session only: `config.toml` and `tui.toml` unchanged (md5). Shift+Tab is plan mode.
- [ ] Never Ask, by hand, in a scratch repo with nothing of yours in it: a question is refused to the agent ("decide and continue"), and only a plan in plan mode waits.

## 6. Model label

- [x] `place_status`'s kimi row carries the alias (`kimi-code/…`).
- [ ] `/model`, then **Alt+S** (session-only): kimi writes `config.update {modelAlias}` at once, before any reply, and the row shows the new alias. `~/.kimi-code/config.toml` is unchanged (compare its mtime). (Measured: the record and the unchanged mtime; the row itself not yet watched.)

## 7. Trust allowance

```sh
wt trust kimi            # this repo
wt new lane2 --ai kimi --no-attach --no-spare
wt trust kimi --revoke
```

- [x] The pane command starts `KIMI_CODE_TRUST_WORKSPACE='1' kimi …`, and kimi shows no trust prompt. kimi writes no `workspace-trust/` record for that launch.
- [x] `$S/xdg/worktrees/config.toml` gained `[trust] kimi = ["<repo root>"]` and nothing else changed. Revoking empties it, and the next launch asks again.
- [ ] A place whose `.mcp.json` defines a `worktrees` server while ours is NOT written launches without the variable (kimi asks).

## 8. The place files (MCP, the rule, the skill)

```sh
wt mcp --install --ai kimi          # kimi_mcp = "mutations" in $S/xdg
wt open lane1 --ai kimi --no-attach --no-spare   # after a close
```

- [x] `<place>/.kimi-code/mcp.json` holds our `worktrees` server (marked with `"//": "written by worktrees for this place…"`), and `git status` in the place is clean (anchored lines in the common `info/exclude`).
- [x] With agent guidance on in a managed repo, `.kimi-code/AGENTS.md` (marked on its first line) and `.kimi-code/skills/worktrees/` are written too. kimi's trust prompt then lists them ("Load project instructions — Check: .kimi-code/AGENTS.md · .kimi-code/skills/"), and the session's `profile.bind` names our AGENTS.md in `agentsMdPaths`.
- [ ] In the lane, kimi lists the `worktrees` MCP tools (`/mcp`), and a `report` from it arrives with `from` = the place.
- [ ] `mcp --uninstall --ai kimi`, close, open: `mcp.json` is gone; a `.kimi-code/` file of the user's beside it is still there.

- [ ] With every place's kimi files gone (settings off, or places removed), the next kimi launch takes worktrees' lines (and their `# worktrees: …` header) out of `.git/info/exclude`. A `.kimi-code/AGENTS.md` of your own written while they are there is named at launch ("…is yours, but worktrees' line … hides it").
- Your own per-place MCP server goes in the repo's `.mcp.json` or kimi's `~/.kimi-code/mcp.json`; `.kimi-code/mcp.json` in a place is worktrees' and rewritten at every launch.

## 9. doctor

- [ ] `sessions_missed` is 0 for every place (`doctor --kimi --json`): kimi's workspace-dir naming still matches `kimi::slug`.
- [x] `worktrees doctor --kimi` says the permission mode and what decided it (`perms Ask When Needed (--yolo), from the default`), and `--json` has it under `permissions`.
- [x] `worktrees doctor --kimi` lists the aliases from kimi's config with kimi's default marked, the trust posture, the MCP state and the last opener line — and nothing else from that config file.

## 9b. Plan usage (`kimi_usage`)

Re-measure on every kimi upgrade — the route and its answer are kimi's, not a
published API.

```sh
worktrees doctor --kimi            # usage lines: 5h / month / code
lsof -nP -iTCP -sTCP:LISTEN | grep kimi-code   # during a read only; nothing after
ls ~/.kimi-code/server/instances/  # empty again after a read
```

- [x] `kimi web --no-open --host 127.0.0.1 --port 0` is accepted (2.2.0) and binds `127.0.0.1` only ("Network: off"), printing its port in the `Local:` line. worktrees passes `--host 127.0.0.1` and still refuses a `Local:` host other than loopback (`unexpected_host`) or a `Network:` line that is not `off` (`not_loopback`), without asking it.
- [x] Only the 5h and 7d windows can hold a launch; the month windows are on the meter only (a month at 80% would hold kimi for weeks). kimi reports only `usedRatio`, so the 80% line is worktrees', and the refusal says so.
- [x] `GET /api/v1/oauth/usage` with the printed bearer answers `{kind: "ok", quota: {usages: {limit5h, monthTotal, monthCode…}}}` (`limit7d` absent on this plan). `doctor --kimi` showed the three windows in 2.7s.
- [x] After a read no `kimi-code` process listens and `server/instances/` is empty (SIGTERM, then SIGKILL after 2s, then a reap; a SIGKILL'd record is pruned by kimi's next start). Unit tests prove the same for a timed-out probe against a fake kimi.
- [x] The bearer is the persistent one in `~/.kimi-code/server.token`, shared with any `kimi web` you run. It never appears in `doctor --kimi --json` (checked), in app.log or in an error.
- [x] A second `kimi web` (yours) runs beside ours: there is no single-instance lock, and yours keeps its port.
- [ ] In the app: the meter shows **Kimi** with its 5h window; hovering lists month and code; Settings → Usage → *Kimi plan usage* off stops the reads.

## 10. The app, end to end (by hand)

One kimi lane, driven by you, in a sandboxed app. Nothing here is scripted:
the app is driven by hand, and only the terminal commands in the margin
are for checking. Tick each step as you see it.

**Before you start.** Run `app/scripts/sandbox.sh --app` from this checkout
(it builds the branch and uses its own identifier and tmux prefix).
`sandbox.sh` does **not** isolate `$HOME`: the Settings → Kimi toggles in
step 7 write your real `~/.config/worktrees/config.toml` (`kimi_mcp`,
`[trust] kimi`), and kimi writes its own sessions under your real
`~/.kimi-code/`. Note what you change, and undo it in step 9. Use a scratch
repo you don't mind kimi touching, and the cheap model (`K2.7 Code Highspeed`).

1. [ ] **New kimi place.** *New worktree* → *Start with* **Kimi**. The note
   under it says "kimi asks to trust this new folder first…". The model
   list shows kimi's aliases (K3, K2.7 Code Highspeed…); pick the highspeed
   one. Brief: `Run ls, then reply with the single word DONE.` → Create. The
   row appears with the **K** mark.
2. [ ] **Trust modal.** The lane's terminal shows kimi's "Trust this
   folder?". The row's dot is **amber** (waiting on you), and nothing is
   typed into the modal for you. Answer *Trust and continue* in the
   terminal yourself.
3. [ ] **Opener.** Within a couple of seconds `Read .planning/brief.md and
   begin.` appears in kimi's prompt by itself and is submitted. Do not type
   while it waits: anything you type first makes it step aside. The opener
   log line says `delivered`:
   `tail -1 "$(git rev-parse --git-common-dir)/worktrees-kimi-opener.log"`.
4. [ ] **Dots.**
   - While kimi works, the dot is **green**.
   - kimi asks to approve `ls`: the dot is **amber** until you approve it.
   - When it replies DONE, the dot settles and leaves the afterglow ring.
     Visiting the place clears the ring.
   - The wheel scrolls back through kimi's transcript.
5. [ ] **send.** From another place's agent (or an MCP client in the repo):
   `send {slug: "<the place>", text: "Reply with the single word ACK."}`.
   - While kimi is idle it lands and is confirmed (`queued: false`), and kimi
     answers ACK.
   - Sent while kimi is still working, it comes back `queued: true`, and kimi
     lists it above its prompt until the turn ends.
   - With an approval open, `send` is refused and nothing is typed.
6. [ ] **Resume.**
   - *Switch agent…* → Claude, then back to Kimi: kimi reopens the same
     conversation (its history is above the prompt) on the model it was
     using.
   - Quit the sandbox app and launch it again, then open the place: same
     result.
   - The place's `place_status` agent row shows the same `model` before and
     after.
7. [ ] **Settings → Kimi.**
   - The version line reads `kimi 2.2.0` (or what you have) and its path.
   - The models are kimi's aliases. Pick a *Default model* and check the next
     New worktree preselects it.
   - *Set up kimi* says "Connected": the next kimi launch in a place writes
     `.kimi-code/mcp.json` there, and `git status` stays clean.
   - *Make read-only* / *Disconnect* change it.
   - *Allow <repo>* lists the repo, and the next new kimi place opens with
     no trust prompt; *Revoke* brings the prompt back.
   - Settings → Commands → *Worktrees tools* shows Kimi's state.
   - Before the tools were connected, the ✨ suggestions button listed "Let
     kimi drive your worktrees".
8. [ ] **The meter.**
   - The usage strip shows **Kimi** with its 5h window, beside Claude and
     Codex.
   - Hovering or clicking lists `5h`, `month` and `code`, with reset times.
   - Settings → Usage → *Kimi plan usage* off makes it go away and stops
     the reads (no `kimi-code` process appears in `pgrep -fl kimi-code`
     after two minutes).
   - Turn it back on.
9. [ ] **Remove and undo.**
   - Remove the place: its `.kimi-code/` files go with it, and no
     `kimi-opener` process is left (`pgrep -fl kimi-opener`).
   - Undo step 7's settings if you want them gone:
     `worktrees mcp --uninstall --ai kimi`, `worktrees trust kimi --revoke`.
   - Delete the scratch repo's kimi sessions under `~/.kimi-code/sessions/`
     by hand if you like.

## Checklist (docs/adding-a-harness.md), by surface

| Surface | How it is filled for kimi | Seen |
|---|---|---|
| Registry + adapter | `provider::KIMI`, `harness::Kimi` (`-m`, `-S`, no `--name`, trust as env) | bats `test/kimi.bats`, §1, §5 |
| Pane identity | native binary, `pane_current_command` = `kimi`; `node` in its sidecar also reads kimi | unit (`provider.rs`), §1 |
| Resume by place | session whose `state.json` `cwd` is the place and that is no older than it | unit + bats + §5 |
| Model | aliases from `[models.*]` only; never on a resume | unit + bats + §6 |
| `place_status` / `wait` | `kimi::kimi_activity` (wire log; screen only for the trust modal and "is it up yet") | §3 |
| App dot poll | `kimi_tick` + `watch_lane` arm (`every_harness_feeds_the_dot_poll`) | app unit tests; §10 open |
| Re-list on model switch | `LaneTick::models_moved` from the wire log's alias | app unit test; §10 open |
| MCP | per-place `.kimi-code/mcp.json`, `WORKTREES_MCP_PROVIDER=kimi`, mode `kimi_mcp` | bats + §8 |
| `send` | composer by position, receipt from `turn.prompt`, queue from screen | unit + §4 |
| Chat (`agent_turns` / `agent_tool_call` / `agent_interrupt`) | `turns::kimi` on the wire log; approvals and questions as steps, either arrival order; the stop's witness is the log | unit + §4b (live, 2026-11-06) |
| Plan paste / Ask (main) | refuse unless kimi is at an EMPTY composer | app unit test; §10 open |
| Guidance | `.kimi-code/AGENTS.md` + `skills/worktrees/` (kimi never shows MCP `instructions`) | bats + §8 |
| Security | trust asks by default; allowance per repo; protect-ours over it; `kimi_mcp` and `[trust] kimi` are user-only | unit + bats + §7 |
| Frontend | `harness.ts`, row mark, dialog + trust note, model picker, Settings → Kimi, the `kimi-mcp` offer, mock place `ledger-sync` | harness-check, offers-check, mock harness (Playwright: panel, setup, offer count); §10 open |
| Wheel | inline, no alt screen, no mouse mode (measured) | §10 open |
| Usage | `kimi_usage`: kimi's own `kimi web`, one request, ended; the meter and the launch gate | unit (fake kimi: success, timeout, LAN, 401) + bats (gate) + §9b |

## A marked image (chat image markup) — NOT MEASURED

`kimi` was not installed on the machine that built the feature (2026-12-06), so
whether it opens a PNG named in an `[attached: <path>]` line is unknown. To measure:
in a scratch folder with a 320x200 PNG (a red circle and a white square on blue),
send `Marked up. [attached: <path>]` and ask what the image shows, then read the
session record for an image part or an image-reading tool call. If it cannot see the
image from the path, find what does (its image input flag or tool) BEFORE writing any
kimi-specific path; until then the numbered notes in the message are the whole
feedback, and the chat says nothing more of the picture.

