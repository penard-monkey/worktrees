# A lane's unreported finish reaches the place it reports to

Status: built on `feat/lane-finish-notice` (2026-12-02), not merged.
Owner's ask: "how do we prevent that miss from happening in the future. it should
be codified in the worktrees application somehow".

## The miss

On 2026-12-02 `(main)`'s Claude launched the lane `docs-readme-chat-refresh`
through MCP `create_worktree`. The lane finished at 15:49 (commit `b0342698`),
wrote its wrap-up only into its own terminal, and never called `report` or
`SendMessage`. `(main)` had not subscribed (`SendMessage` … `notify_when_idle:
true`) and nothing in worktrees told it; the owner found out by asking. An
earlier lane, `fix-report-recipient-state` (`9bfa7be5`), ended its session the
same way.

Two independent habits failed (the lane's `report`, the orchestrator's
subscription), and the system depended on both. The outcome required:

> When a lane that reports to a place **finishes with work it has not reported**,
> that place learns of it **no later than its Claude's next turn**, without
> depending on the lane or on the orchestrator remembering anything.

"Finishes" means the lane's agent goes idle after a turn, or its session ends.

## What was built

### 1. One derivation, read on demand (`worktrees_core::lanefinish`)

No writer, no running serve, no new state in the repo. It reads what already
exists, through the readers the nav dots and `place_status` already use:

| Question | Source |
|---|---|
| Is the place a lane? | `.planning/brief.md` exists (`ops::BRIEF_PATH`), a regular file |
| Where do its reports go? | `lineage::Index::route` over `Project::agent_running` (the MCP `report`'s own rule) |
| Has it stopped? | `activity::place_answer` (idle, or no agent) |
| When did its last turn begin and end? | the transcript's CONTENT: newest `timestamp` is the end; the newest real prompt (a `user` entry that is not meta, sidechain, compact summary or tool result) is the start. Never the mtime (AGENTS.md: 24 of 28 transcripts had mtimes 12 min to 34 h ahead of their last entry) |
| Did it report? | `messages::for_place(<route>)` filtered to `from == lane`, and Claude's own `SendMessage` as a tool-call NAME in the turn |
| What did it do? | `git rev-list --count <base>..HEAD` and `git log -3` in the lane |

**Definition.** A lane's finish is *unreported* when all of these hold (`lanefinish::unreported`, pure and tested):

1. the place has a brief;
2. its agent is idle or gone (not busy, not waiting on a person, not `unknown`);
3. it has a last turn, that turn ended no earlier than the brief was written, and ended less than 24 h ago;
4. no message from the lane reached the place its reports route to at or after the turn's first prompt (when the tail window does not hold that prompt: after the brief), and the turn holds no `SendMessage` call.

A new turn is a new finish: the identity is `lane@<end of turn>`.

**Why a brief, not lineage, identifies a lane.** `started_by` is NOT recorded for
a place `(main)` starts (`ops::record_origin`: "`(main)` is no starter"), so the
lane in the incident has no lineage at all and routes to `(main)` by default.
Lineage says where its reports go; the brief says it is a lane. Without the
brief condition every manual place the user works in by hand would announce an
idle turn to `(main)`'s Claude.

**Cost.** It deliberately does not call `Project::ls()` (a git status per place).
It reads `git worktree list`, a stat per place, the store, one `tmux list-panes`,
the probe files, a transcript tail only for a lane that has a brief and routes
to the asking place, and `git` only for a lane that is actually a finding.
Measured numbers are in the close-out report.

### 2. Delivery to Claude: the always-on prompt plugin

`guidance::prompt_plugin_files` (the `claude-prompt` plugin, already on every
Claude launch) gains:

- **UserPromptSubmit** → `worktrees agent-hook lane-notice prompt`
- **SessionStart** (after the image rule, same matcher) → `… lane-notice session`

The command is `<bin> agent-hook lane-notice <prompt|session> 2>/dev/null || true`.
Unlike its two siblings it keeps stdout, because plain stdout of these two events
is what reaches the model. It never decides: no JSON, no exit 2, errors and
panics discarded, exit 0 always (a test runs it against a missing and a failing
binary). It reads the event's JSON for `session_id` and `source` only; no
transcript text beyond the derivation's.

Which place's Claude is it? `CLAUDE_PROJECT_DIR` (the place root, measured on
2.1.332), else the event's `cwd`; `Project::discover` + `place_containing`.

**Once only.** A seen-marker per Claude session:
`<state dir>/lane-finish/<session_id>.json` (`init::state_dir`, 0600 file in a
0700 folder, `fsx::write_atomic`, outside every repo, entries older than 7 days
swept on write, capped at 200 ids, an unsafe session id is no session). A finish
announced to a session is not announced to it again; another session of the same
place hears it. A SessionStart with `source` `compact` or `clear` ignores the
marker (that context lost what it was told); `startup` and `resume` do not.

The notice:

```
Lane docs-readme-chat-refresh went idle 10m ago (1 commit ahead: b0342698) and has not reported. Check it: place_status docs-readme-chat-refresh, then read its terminal or message it.
```

(`Lane x's session ended 2h ago (no commits) …` when the session is gone.)

**The bound.** A hook fires when its Claude takes a turn. A finish that happens
while `(main)`'s Claude sits IDLE is announced at the person's next prompt, which
is the brief's "no later than that place's Claude's next turn". It does not wake
an idle Claude; see the first open question.

### 3. Every harness and the app: the same fact as data

- `place_status <lane>` gains `unreported_finish` (`{lane, finished, ended, ahead,
  commits, reports_to, notice}`) when there is one.
- `messages` gains `unreported_finishes` (the same objects) for the caller's own
  place: every lane that routes its reports here, finished, unreported. A Codex,
  pi or kimi orchestrator has no hook, but it calls `messages` (and `wait` ends on
  a lane's idle), so this is where it learns. Absent when empty.
- **The nav draws it** (open question 3, built on the owner's "implement 3"). The
  place row carries `unreported_finish: {finished, ended, ahead, reports_to}` (core's
  `lanefinish::Mark`: times, a count and a place, no commit names) and the app
  renders a small amber dot on that lane's own row, titled "Finished 12m ago (2
  commits ahead) and has not reported to orchestrator" (or "Its session ended 3h
  ago …"). It is not the status dot and not the afterglow: `unreadOf`/`unseenWork`
  and the ack never read it, so a visit does not clear it; it goes when the lane
  reports or a newer turn starts, because the engine stops sending it.
  - **Cache, not a per-tick derivation.** `Watch::lane_refresh` keeps one
    `lanefinish::Cache` per project root, with the project itself (a `discover` is
    ~16 ms). Each poll tick computes a signature from stats alone (every briefed
    lane's brief, its Claude transcript folder, each probe file, the message log's
    folder and the store) plus the tmux fingerprint, and re-derives only when it
    moved, or every 10th tick as a safety beat (a finish also ages out, and a Codex
    turn ends in a file nothing here stats). The snapshot reads the cache.
  - **Re-list trigger.** A finished turn moves no tmux, so `host.rs` asks
    `Cache::moved` (compared with what the POLL last announced, so a snapshot that
    refreshed first cannot swallow it) and emits `places:changed` when the set of
    finishes differs. The mark appears within one tick of the finish and clears
    within one of a `report`: `crates/worktrees-api/tests/lane_marks.rs` proves both
    and that a tick where nothing moved announces nothing.
  - **Cost, measured** (release, this repo, 11 places, 10 briefed lanes): 0.2 ms a
    tick when nothing changed (n=50, median 0.198 ms); about 19 ms when a transcript
    or message moved (one derivation, project kept); 28 ms for a forced beat; 38 ms
    for the first tick of a project (discover plus derive).
  - **Devices.** The field rides on place rows to paired devices: it holds a lane's
    own slug, times, a count and `reports_to`, a same-project slug the row's
    `lineage.reports_to` already carries; no commit subjects.
  - Frontend: `app/src/lanemark.ts` words it and mirrors nothing of the rule;
    `lanemark-check.mjs` holds the wording, core's `Mark` against the TS type, and
    that the afterglow never reads it; `lanemark-browser.mjs` holds the render in
    Chromium and WebKit in all six themes. The words are in the tooltip and an
    aria-label; the pill is dot-only because the text cost a lane's name its room at
    the default nav width.

### 4. The launch tools say it

MCP `create_worktree` and `open_place`, when they start a lane on a brief and the
launch was not refused, end their result with one line: for Claude, "subscribe now:
`SendMessage` to `<session>` with `notify_when_idle: true`", naming the session
(`Project::session_name`, the `--name` the pane-0 Claude gets); for another
harness, `wait` and `messages`. The worktrees skill (`guidance/SKILL.md`) says it
under "Handing work to another agent", and tells a lane to `report` before it
stops under "Finishing". The lane side already said "reports to the place that
briefed it" (`guidance::LANES`, in every harness's always-on text); the skill now
says the part that failed: the wrap-up in your own terminal reaches nobody.
`guidance::VERSION` 8 → 9, so the after-update offer shows again.

## What was deliberately not built

- **No new path that types into a pane**, and the engine's wake line
  (`workspacewake`) is not widened (AGENTS.md: "Do not grow a fourth path that
  types into Claude").
- **No writer.** A derive-on-read answer cannot go stale and needs no serve. The
  price is that it is recomputed per prompt; see the cost measurement.
- No change to `~/.claude.json`, `ui-state.json` or any harness's state.

## Relation to `fix/report-recipient-state` (9bfa7be5, unmerged)

That commit answers the OPPOSITE half: when a lane calls `report`, the reply now
says whether the recipient will see it (an idle recipient sees it only when it calls
`messages`, and the reply names `SendMessage` to notify it). It makes a lane that
DOES report honest about delivery. This work covers a lane that never reports.
They compose: after both, an idle `(main)` is told by the reporting lane how to
notify it, and learns of a silent lane at its next prompt. Nothing here depends on
it and nothing was built on it. A merge touches the same area of `SKILL.md`
(the "Talking between places" and "Handing work" bullets, a few lines apart) and
`mcp.rs`'s `report` arm and tests; expect a trivial textual conflict in the skill.

## Open questions for the owner

1. **Wake an IDLE orchestrator?** The hook can only speak when Claude takes a
   turn. If `(main)` is idle and the owner is away, nothing wakes it. The one
   mechanism that could is a typed line into the pane, which AGENTS.md forbids
   widening (`workspacewake` is limited to workspace chats on purpose). Not built.
   If wanted, it is a named exception like the wake line's: one fixed line, a count
   and the lane names, only while the place's Claude is idle with an empty composer,
   only for a lane that routes there, once per finish, audited. Say yes or no.
2. **Noise.** A finish is announced even with zero commits (a review-only lane has
   findings, not commits), and a lane the owner keeps talking to in its own terminal
   goes idle and "unreported" after each answer. The brief condition and the
   24-hour cap bound it; a stricter rule (only lanes with commits ahead, or only the
   first finish per brief) is one line in `unreported`. Which is right?
3. **A nav indicator.** Built, as above. Still open: a lane's mark could also roll up onto the place it reports to (a dot on the orchestrator's row); not drawn.
4. **`SendMessage` is counted as a report without checking its recipient.** A lane
   that messages some other session counts as having reported. Checking `input.to`
   against the route's session name is possible; it reads a field of a tool call
   the derivation already holds. Kept simple until a miss shows it matters.
5. **Non-Claude lanes.** A Codex lane's turn end is its rollout's `task_complete`
   (`Activity::last_done`) and its start is unknown, so "reported" falls back to
   "since the brief". pi and kimi lanes with no `last_done` are never announced.
   Their orchestrators have `wait`; is that enough?
