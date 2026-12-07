# A Codex lane that cannot start must say so, and a launch can set its effort

Status: **investigation, 2026-12-06; built: revision 4 (failed starts, models,
effort) and revision 5 (every lane on its own app-server); what is still not
built is listed at the end of revision 5.** Branch
`fix/codex-lane-model-errors`. Owner's report: a Codex lane launched with a
model Codex refused sat at an empty prompt for twelve minutes while every
surface said the launch had worked, and "worktrees should have told me that
there was an error instead of just waiting indefinitely for an answer that
would never arrive."

Measured on Codex 0.174.0, Claude Code 2.1.337, worktrees 0.57.0, macOS. pi and
kimi are not installed on this machine, so what is said of them is from reading
code only (see "Not measured").


## Revision 2 (2026-12-06, later): two screen proofs drifted, and no model name in worktrees

Three additions from `(main)`, in order of urgency. This revision **supersedes**
Slice 1's "exact slug + did you mean" and decisions 1 and 2 below; the rest of
the document stands. Slice numbers: **slice 0 is new and goes first.**

### A. What drifted on Codex 0.174.0 (measured; same root for both proofs)

**0.174 draws the composer between two full-width `─` rules; 0.160.1 drew none.**
Typed text now looks like:

```
09|› /model  choose what model and reasoning effort to use     <- popup row
10|──────────────…                                              <- NEW: rule
11|› /model                                                     <- the composer
12|──────────────…                                              <- NEW: rule
13|  GPT-6.2-Sol high · ~/…/repo                                 <- status row
```

(`crates/worktrees-core/tests/fixtures/codex-inline/0.174.0/`, with a README.)

`codex::composer_on_screen` (`codex.rs:564-600`) walks the rows between the
composer line and the status row and returns `None` on any row that is non-empty
and does not start with two spaces ("hints do not belong to the input"). The
rule below the composer is such a row. So:

- **An empty composer still reads `Empty`** (it returns before that loop), and
  **any typed or pasted text reads `None`**, never `Composer::Text`.
- **`/model` from the chat** (`agents::command`, `agents.rs:2149-2180`): the
  proof `command_ready` needs `Composer::Text(t)` equal to the line
  (`prompt.rs:846-849`), gets `None` → `NotYet` for every poll, and gives up
  with "/model was typed but could not be seen in the agent's prompt: nothing
  was submitted — look at the host" (the owner's screenshot; audit seq 25919,
  2330 ms). The popup row (`› /model  choose …`) is not the problem: it is
  still found above the composer.
- **A plain send** (`harness::submit_codex`, `harness.rs:1160-1206`): Enter is
  armed only when `composer_settled` (two identical `Composer::Text` captures).
  With text it is never true, so Enter is never pressed by worktrees and the
  function returns `Unconfirmed` at `SEND_TIMEOUT_MS`. That matches the
  owner's audit record (`agent_send`, ok, **8129 ms**, 68 bytes) and the chat's
  "Typed, but not confirmed. Look at the terminal before sending it again."
- **Both proofs drifted from the same cause.** Everything else that calls
  `composer_on_screen` shares it: `composer_has_paste`, `prompt.rs:2195` and
  `:2663` (the turn-shown and draft checks), `files.rs:844`.
- **Not explained:** the lane DID take the message (the owner's screenshot).
  In my scratch Codex a bracketed paste does not submit itself (three captures
  over 4.5 s: the text sits in the composer, no turn starts), and worktrees
  never presses Enter on this path. So something else pressed Enter or the pane
  was in a state I did not reproduce (mid-turn: the status row is replaced by
  `tab to queue message`; I did not run a turn). I do not know which. The
  consequence is the same either way: **a "not confirmed" that tells the owner to
  send again can double-deliver**, and the fix must not depend on my guess.
- **A failed `/model` leaves `/model` in Codex's composer.** Measured: after the
  proof fails, the text is still there; Esc closes only the popup; a second Esc
  does nothing; Ctrl+C on that non-empty composer clears it (and on an EMPTY
  composer would arm "quit", AGENTS.md's trap). The chat's "nothing was
  submitted" is true but the line is not cleaned up, so the next `agent_send`
  meets a drafted composer (and, with the proof broken, cannot read it).
- **The `/model` trap, observed on the owner's own pane (not measured by me).**
  Codex 0.174.0's effort list footer reads `enter default · s session · esc
  back`. `~/.codex/config.toml` was rewritten at 16:47:48 and again at 17:00:01
  local, right after the owner used `/model` in the pane (to `model =
  "gpt-6.2-sol"`, `model_reasoning_effort = "high"`; Codex printed "Model changed
  to gpt-6.2-sol high"). So Enter still SAVES the default and `s` is
  session-only, as AGENTS.md says of 0.160.1. That also accounts for the mtime
  I could not explain earlier.

### Slice 0 (new, first, smallest, no owner decision): the chat's Codex screen proofs on 0.174

- `codex::composer_on_screen` treats a row made only of `─` (or the box-drawing
  rules, any length ≥ 8) between the composer and the footer as a border, not a
  hint. Nothing else changes; rows above the composer are untouched, and a
  0.160.1 screen, which has no rule, reads as before.
- Fixtures: the `0.174.0/` captures (empty, typed, slash popup) as tests beside
  the `0.160.1/` ones, both versions green. A mid-turn capture on 0.174 (the
  `tab to queue message` status row, and a send that queues) is the one fixture
  I could not take without a real turn; the slice's lane takes it with one tiny
  prompt.
- `docs/codex-manual-checks.md`: a row "composer proof: type, paste, `/model`
  popup, send, queue" with the version it was last run on, re-run on every
  Codex upgrade.
- **How a future drift fails (fail-closed, but never invites a duplicate).**
  `Unconfirmed` and every "could not be seen" refusal say what to do in the order
  that prevents a double send: `Not confirmed: look at the terminal. If your
  message is in the agent's input or is already being answered, do NOT send it
  again; if the input is empty, send it once more.` The `/model` refusal becomes
  `Codex's input could not be read, so /model was not run. Press Ctrl+C once in
  the terminal to clear what is typed there, then try again — or change the
  model with <the close-and-resume control, below>.` Both words are in
  `prompt.rs`/`agents.rs`; one test pins that neither string contains "send it
  again" without the "if … empty" condition.
- Clean up on refusal: after a failed Codex command proof, worktrees clears
  the draft it typed, by the same rule `agent_interrupt` uses for a restored
  message (`Key::ClearInput`, only on a box proved non-empty and equal to the
  line it typed; never on an empty box). Otherwise it says the line is still
  there.

### B. Future-proofing: no model name in worktrees

Codex changes model names every few months (the incident: `astra` against
`gpt-6.2-astra`; 5.6 retiring on 2026-12-23). worktrees will hold **no model or
effort name**: not in code tables, not in tool descriptions, not in tests as
live data. Its one source is Codex's own `~/.codex/models_cache.json`, which
Codex refreshes itself (it rewrote itself during this session), read at every
launch. Fields it has (measured): `slug`, `display_name`, `priority` (the
picker's order), `visibility` (`list`/`hide`), `upgrade` (a retiring model's
successor, e.g. `gpt-5.6-sol` → `gpt-6.2-sol`), `supported_reasoning_levels`,
`default_reasoning_level`.

**Resolution (replaces Slice 1's rule and decisions 1–2; this is now the
recommendation):**

1. An exact slug, or a display name case-insensitively → that model.
2. A word that is a **family** (the `-`-separated token a slug ends with:
   `astra`, `sol`, `luna`, `terra`) → the best-`priority` **visible** model in
   that family. Always printed: `astra → gpt-6.2-astra (Codex's top GPT Astra)`,
   in the tool result, the CLI and the app, so the caller sees what ran.
3. A hidden model with an `upgrade` → follow it and say so: `gpt-5.6-sol is
   retiring; using gpt-6.2-sol`. A hidden model with no successor → refused,
   naming the visible ones.
4. Anything else → refused with the visible ones named, nearest family first.

**The trade-off.** The earlier recommendation (exact slug, "did you mean")
guessed nothing, at the price of an agent's retry on every family word, and of
every orchestrator carrying slugs that rot. The family rule costs one risk: the
word moves when Codex ships a new Astra, so an unattended lane may run a newer
model than the caller pictured. That is bounded by (a) it always being
printed, (b) it being the model Codex itself ranks first for that family, which
is what the owner's own picker would pick, and (c) an exact slug always pinning.
Given the owner's concern that Codex will keep renaming, the cost of pinning
everything is higher than the cost of drift, so the family rule is the
recommendation; the exact-only rule stays available as a setting if the owner
wants a pin-everything mode.

**Never block on a bad catalog.** Missing, unparsable, stale or empty
`models_cache.json` → launch with the word as given and a warning ("worktrees
could not read Codex's model list; Codex will say if it refuses"), and let slice
2's failed-start check catch a refusal. That check reads Codex's structured
error **code** (`task_complete.error.codex_error_info == "model_not_found"`), not
its wording, and relays Codex's message **word for word**. A catalog that parses
but lacks the field a rule needs (no `priority`, no `upgrade`) degrades the
same way: skip that rule, never refuse.

**No names in descriptions or tables.** `choice::options_for("codex")` is filled
from the catalog at runtime (visible models, in `priority` order, each with its
levels). The MCP descriptions say "a model slug, display name or family word from
Codex's own list; omit it for the user's Codex default" and show no example
that is a model name. The effort levels are likewise read, never listed. Tests
run on **copied catalogs pinned to their Codex version** (`tests/fixtures/
codex-models/0.174.0.json`, the cache as captured), never on a hand-written
list; `docs/codex-manual-checks.md` gets a re-run-on-upgrade row (recopy the
cache, re-run the resolution tests, read the diff).

### C. Change a running lane's model or effort by flags, not by screen (measured)

Measured on 0.174.0 in the scratch repo, on the refused-start thread
(`01a24dc0-db44-…`): `codex resume <thread> -m gpt-6.2-astra -c
model_reasoning_effort=xhigh` (the argv worktrees builds, plus the trust `-c`):

- the status row reads `GPT-6.2-Astra xhigh`;
- the rollout appends `thread_settings_applied` with `model: gpt-6.2-astra`,
  `reasoning_effort: xhigh` (the next turn will use them; a turn was not run);
- the old turn history is intact above it;
- **`~/.codex/config.toml` was identical before and after (same SHA, same
  mtime, 17:00:01)**, so it saves nothing.

So a chat model/effort control for Codex can be: wait for the lane to be idle
(or at a turn boundary), close the sidecar, relaunch with `resume <thread> -m
<slug> -c model_reasoning_effort=<x>` (`Codex::prepare` already resolves the
thread id), and say "Codex restarted on gpt-6.2-astra xhigh; its conversation
continues". It reads no Codex screen, drives no picker and cannot save a
default. **Comparison with fixing the picker path:** driving `/model` means
reading three screens (list, effort list, "Switch model?") that Codex redraws
every release, pressing `s` (never Enter) on each, and proving each step; that
is what broke here and costs a fixture per release. The restart costs the
running turn (so it is offered only at idle, never mid-turn) and about the
launch time. **Recommendation: build the restart as the chat's Codex model
control, keep the `/model` picker path but behind Slice 0's fixed proofs and a
`host_only` label, and stop extending it.** (`s` stays the only key worktrees
presses in any Codex picker; AGENTS.md's trap is unchanged.) Not measured:
whether a resumed thread mid-conversation (with tool history) accepts a model
change without an error on its next turn.

### D. Every screen-reading path that remains (principle 5)

Each of these gets a version-pinned fixture directory (`<harness>/<version>/`),
a row in `docs/codex-manual-checks.md` (or the harness's own file) with the
version last run, and a refusal that says what to do, not "look at the host":
the composer proof (type, paste, queue), the `/` popup, Codex's approval and
question modals and trust prompt, the retirement modal, `Composer` empty/text,
the status row's model+path parse (`composer_on_screen`'s footer finder, which
also keys on `~/`-paths and breaks if the footer is reworded), and the effort
list. A **drift test** per fixture dir: when Codex's version changes, a
fixture-less version fails the manual-check row, not the user. Where a proof
cannot be made, the refusal names the action ("ask the user to answer in the
terminal; do not retry").

### Decisions changed by this revision

1. **Short names:** now **family resolution, always printed** (B). Exact-only
   becomes an opt-in setting.
2. **Hidden or retiring models:** follow `upgrade` and say so; refuse only when
   there is no successor.
3. **New:** the chat's Codex model control becomes close-and-resume by flags
   (C). The owner decides whether a mid-turn lane is refused (my proposal) or
   queued until idle.
4. **New:** whether Slice 0 ships alone and first as its own PR (my
   recommendation: yes, it is a few lines in `composer_on_screen`, plus
   fixtures and the words, and the owner is hitting both failures now).


## Revision 3 (2026-12-06, later): the owner wants the durable fix — Stage 1, feasibility

The owner declined the quick screen patch ("i want the durable fix for this issue
as this will continue to happen in the future"). Principle: worktrees stops
reading Codex's screen to drive or confirm anything it can reach through an
interface Codex maintains for programs; screen-reading stays as the last
resort, held by a contract test that fails on a Codex upgrade before the owner
sees it. (Revision 2's "Slice 0" is therefore no longer a first PR: its border
fix rides inside the build as the screen FALLBACK layer, with the 0.174
fixtures and the duplicate-safe wording.)

All of this on Codex 0.174.0, private app-servers only, each on its own socket
in a 0700 temp dir, scratch repo, private tmux server (`-L`), scratch CODEX
state untouched except Codex's own thread files under `~/.codex/sessions` for
scratch cwds. **No model turn ran** (the owner's 5 h limit is under 5%): every
check below is free. `~/.codex/config.toml` was hashed and stat'ed before and
after: identical (SHA `9e8e8bdd…`, mtime 17:00:01).

### Findings

1. **One app-server per lane on a private unix socket works.**
   `codex app-server --listen unix:///<dir>/x.sock` makes the socket (0600, in
   Codex's own `/private/tmp/codex-daemon-501/<hash>` directory, 0700, with
   our path a symlink to it); no TCP port, no daemon, no install, no setting.
   Run from the lane's folder it takes that folder as the thread's cwd (a
   server started elsewhere served `cwd` of ITS start folder: start it in the
   place). The transport is **WebSocket over the unix socket** (HTTP 101
   upgrade, JSON-RPC text frames, `initialize` → `initialized`), not JSON
   lines; a ~60-line stdlib client sufficed (`probe/wsc.py` in the scratch dir).
2. **The TUI runs against it and shows the live Codex.**
   `codex --remote unix:///<sock> --no-alt-screen` draws the usual inline TUI
   (history in tmux scrollback, composer, status row `GPT-6.2-Sol xhigh · …`).
   **`--no-alt-screen` works in remote mode.**
3. **Our `-c` goes on the SERVER and applies to every thread its TUIs start.**
   `app-server -c model_reasoning_effort=xhigh -c 'projects={"<repo>"={trust_level="trusted"}}'
   -c forced_login_method=chatgpt`, then a bare `codex --remote …`: status row
   `GPT-6.2-Sol xhigh`, no folder-trust prompt. (The remote TUI takes its own
   `-m`/`-c` too.) Not measured: the sandbox/`--approve-for-me` flags
   (`Codex::permission_flags`) through the server (they are TUI options in
   0.174's help; whether the server's `-c` equivalents match them needs one
   approval to prove).
4. **A second connection can see and drive the TUI's thread.** `thread/loaded/list`
   names the TUI's thread; our client's `turn/start {threadId, input, model?,
   effort?}` made the TUI draw `› ping` and run it. `turn/start` takes `model`
   and `effort` per turn, `thread/start`/`thread/resume` take `model` and a
   `config` object (our `-c`s); `turn/interrupt {threadId, turnId}` and
   `turn/steer {threadId, expectedTurnId, input}` exist (schemas only; **interrupt
   and steer need a running turn, so they were not exercised**).
5. **A failed start is structured.** `turn/start` with model `astra` answered
   `status: inProgress`, then `thread/status/changed` → `{"type":"systemError"}`
   (pushed to every connection, no subscription needed), and after the fact
   `thread/turns/list` gives `status: "failed"`, `error: {message: "The 'astra'
   model is not supported …", codexErrorInfo: "modelNotFound"}` (camelCase here;
   `model_not_found` in the rollout). Message word for word, code as the key.
6. **`model/list` replaces reading `models_cache.json`.** Structured:
   `model`, `displayName`, `hidden`, `upgrade`/`upgradeInfo`, `isDefault`,
   `supportedReasoningEfforts[]`, `defaultReasoningEffort`. (`isDefault` was the
   owner's saved model, `gpt-6.2-sol`.) The file stays the fallback when no
   server is up (the catalog reader of Revision 2).
7. **`codex queue --thread <id> --message <text> --remote unix://…` delivers and
   acknowledges.** Output `Queued message <id> for thread <id>.`, rc 0, 0.03 s.
   To an IDLE thread the TUI took it at once and ran it (`› queued hello`, then
   the model error). So it is a real fallback for `send` where our own protocol
   client is not available, and it needs no screen. Not measured: to a BUSY
   thread (does it queue behind the turn? `thread/queue/changed` suggests so).
8. **The config file is not written** by any of the above (hash and mtime
   identical).
9. **Side effects to know.** A first turn also starts an ephemeral side thread
   (a title generator; it showed as `thread/started … ephemeral: true`), which a
   thread listing must filter. A thread with no turn has no rollout, so
   `thread/resume` of it fails ("no rollout found"): a lane is found by
   `thread/loaded/list`, then by its first turn. A Codex-owned rate-limit modal
   ("Approaching rate limits — Switch to gpt-6-luna?") appeared in the TUI when
   the account was low; nothing on the protocol said so in what I drained.

### Not proven (and why), which decides go/no-go

- **Approvals and questions.** The protocol has them as typed server→client
  requests (`item/commandExecution/requestApproval`,
  `item/fileChange/requestApproval`, `item/permissions/requestApproval`,
  `item/tool/requestUserInput`, `mcpServer/elicitation/request`, resolved by
  `serverRequest/resolved`). **Producing one needs a model turn**, and the
  question that matters is **which connection receives the request when the TUI
  and worktrees are both attached, and whether the TUI still shows the approval
  in the terminal.** Unmeasured. If the request goes only to the client that
  started the turn, worktrees can answer the chat's own turns but not a TUI
  turn (then those approvals stay the terminal's, as today); if it goes to every
  subscriber, both can answer and the first wins.
- **Protocol stability.** The surface is large (110 client requests, 10 server
  requests, ~120 notifications) and labelled `[experimental]`. I tried to
  generate 0.160.1's schema from its npm package to diff it against 0.174's;
  **the permission system refused running the downloaded binary**, so that
  comparison was not made. What exists: `codex app-server generate-json-schema`
  on 0.174.0 (4.9 MB, 39 files). Stability is therefore unmeasured; the contract
  test below is what makes it safe to bet on.
- Interrupt, steer, a real turn through the protocol, the permission flags,
  `queue` to a busy thread, and a server's behaviour when the TUI exits first.

### Go / no-go

**Conditional go.** Nothing found costs the owner anything visible: the lane's
terminal view is the live TUI, there is no daemon, setting or credential, and
nothing writes the config. The stop conditions are not met. Two things are
unproven and are the bet: approval routing with two connections, and the
protocol's stability across versions. Proposed to settle both before building
past the read-only half: one tiny real turn (a prompt that asks Codex to run
`echo hi`, which raises an approval) when the owner's limit allows, and the
0.160.1 schema comparison run by someone allowed to execute a pinned download,
or from a schema Codex's own repository publishes.

**What can be built without either**: the model/effort/catalog resolution,
failed-start detection (`thread/status`, `modelNotFound`), the launch wait, the
`resume`-by-flags model control, and the `queue` fallback do not depend on
approval routing, and the contract test makes the schema a pinned fixture.

## Revision 4 (2026-12-06, evening): approval routing settled, stability measured, and what was built

### Approval routing (0.174.0, a real `gpt-6-luna` turn at low effort, a private `codex app-server --listen unix://…`, a remote TUI in a private tmux server)

Setup: the lane's TUI is `codex --remote unix://… --no-alt-screen`; a second program connects to the same socket. The thread was found with `thread/loaded/list`. Account limit read first (`account/rateLimits/read`: 3 % left, so Luna, one-line prompts).

| Question | Measured |
|---|---|
| Does an approval reach the lane's TUI? | **Yes.** The terminal drew the ordinary modal ("Would you like to run the following command? $ mkdir probe_dir … Press enter to confirm or esc to cancel"). Nothing about the lane's terminal changed. |
| Does a second connection that only called `turn/start` receive the request? | **No.** It got `thread/status/changed` with `activeFlags: ["waitingOnApproval"]` (a structured "waiting" signal that today needs a screen read) and nothing else, for 60 s. |
| Does a second connection that first called `thread/resume` on the thread receive it? | **Yes.** `item/commandExecution/requestApproval` arrived with `command`, `cwd`, `commandActions`, `proposedExecpolicyAmendment` and `availableDecisions: ["accept", {"acceptWithExecpolicyAmendment": …}, "cancel"]` (`fixtures/codex-appserver/0.174.0/approval-request.json`). |
| Can worktrees answer it, and does the TUI show the result? | **Yes.** `{id, result: {decision: "accept"}}` → `serverRequest/resolved`, the command ran, the turn completed, and the TUI redrew to `• Ran mkdir probe_dir … • Done.` with the modal gone. The TUI and the second connection saw the same events. |
| `turn/steer` on a running turn | Answers `{turnId}`; the text became a user item in the running turn and the TUI drew it (`› Also add the word steered…`). |
| `turn/interrupt` | Answers `{}`; the turn completed with `status: "interrupted"`, the thread went `idle`, the TUI drew "■ Conversation interrupted". The command it was running (a `sleep 40`) finished on its own about 23 s later, as with Esc. |
| `codex queue --thread … --message … --remote unix://…` on a busy thread | `Queued message … for thread …`, rc 0; `thread/queue/changed` fired on every connection. It did not run before the interrupt (the queue is drained by the owning TUI when the turn ends). |
| Config | `~/.codex/config.toml`'s hash and mtime were unchanged across every run. |

So the open question of Revision 3 has an answer: **a program that subscribes (`thread/resume`) hears approvals alongside the TUI and can answer them; one that only starts turns does not.** Which one answers first wins, and the other's modal disappears (the TUI's closed when the protocol answer landed). A worktrees client that answers must therefore keep the same compare-and-swap discipline `agent_answer` has: re-read the pending request, answer by its id, and treat `serverRequest/resolved` as the proof, not a screen.

### Stability

Source diff of the public tags `rust-v0.160.1` and `rust-v0.174.0` (no binary was run): client requests 104 → 110, notifications 83 → 87, server requests 10 → 10, 651 → 720 schema definitions, **nothing removed**. One reshaping: `CodexErrorInfo` changed from a `oneOf` to an `anyOf`, and `modelNotFound` and six other codes were ADDED after 0.160.1. Consequence, now in the code: failure detection keys on "the turn carries an error" and uses the code only to refine (`Turn::Failed.kind`); a code list is never the gate.

### Go / no-go on moving lanes onto the app-server

**No-go for now, and the stop conditions are not why.** Nothing found costs the owner anything visible, needs credentials, or is unstable enough to refuse. The reasons not to move lanes yet:

1. The gain that matters (no model or effort change through the screen; a structured failure signal; approvals and `waitingOnApproval` without capture-pane) is available TODAY without moving anything: `resume -m/-c` for model and effort, the rollout's `task_complete.error` for failure, the pinned schema as the contract. That is what was built.
2. Moving a lane means worktrees owns a long-lived `codex app-server` per lane (or per host) and every lane's TUI becomes `--remote`. That adds a process whose death takes the lane's thread host with it, a socket path under a 104-byte limit, and a second subscriber whose answer races the TUI's. Each is solvable, none is needed for the incident, and the approval race needs the `agent_answer` machinery rebuilt on request ids.
3. The protocol is labelled experimental. The pin and the upgrade check make it safe to USE in the places we choose to; they do not make it wise to make it the only path.

Recommended next step, if the owner wants it: a `--remote` lane behind a beta flag of its own (`beta_codex_appserver`, AGENTS.md's own rule), starting with Stop (`turn/interrupt`) and the queued model switch, both of which the screen does poorly.

### What was built (all committed on this branch, gates below)

- `codexmodels`: reads Codex's own list; family words, display names, `upgrade` successors, refusal naming the offered models, a missing list never blocks. No model name in worktrees.
- `effort` for Codex (`-c model_reasoning_effort=`, per launch, checked against the model's levels) and Claude (`--effort`), on MCP `create_worktree`/`open_place` and the CLI. **Not done: the app's new-place dialog** (a separate surface with its own argv plumbing).
- `Turn::Failed`; a failed-only rollout is not a session; the launch waits up to 6 s and answers with Codex's message; `place_status` and `wait` say `failed:`.
- `codexproto`: the pinned schema digest and the upgrade check.
- The 0.174 composer fix, the duplicate-safe not-confirmed wording, and `close_session`'s contradictory line.

### Not built, and why

(Superseded by Revision 5, below: everything here but the last item is built.)

- The queued model/effort change on a busy lane (needs the pending-change record, its audit line and the chat's "Switches when this turn ends" row; the design is in the owner's decision above and the mechanism is `resume -m/-c`).
- The `queue` fallback for sends, and any lane on the app-server (see the no-go).
- `lanefinish` still says nothing for a failed lane (it previously said "went idle", which was wrong; now it is silent). A "did not start" notice is the next small slice.
- Claude's own bad-`--model` start was not measured interactively.

## Revision 5 (2026-12-06, night): the full move, built and driven

The owner: "do the full move now for the codex app-server", no beta flag, and
a mid-turn model change "should be queued not refused". Built on
`fix/codex-lane-model-errors` and driven end to end on 0.174.0 through an
isolated serve (handshake-v1 client) and MCP, on a private tmux server:

| Surface | Path | Seen |
|---|---|---|
| send, idle / busy | `turn/start` / `turn/steer {expectedTurnId}` | `via: app-server`; `steered: true`, the reply honoured the steered line |
| approval read | `thread/resume` on a fresh connection; the request is replayed | lines + Codex's own decisions; amendment `host_only` |
| approval answer | respond by id, `serverRequest/resolved` | `confirmed: true`; the terminal's modal closed |
| stop | `turn/interrupt`, proved on `thread/read` | `interrupted: true`, the waiting prompt cancelled with it |
| model/effort switch | queued `switch.json`, applied by the helper at turn end | `applies: turn_end`; status row `GPT-6-Luna low`; `switched` in `agent_turns`; audit `switch`/`applied` |
| dots, `place_status`, `wait` | `thread/read` status and `activeFlags` | no capture of a driven pane |
| MCP | `place_status` `driver`; `send` | `via: app-server` |

**Measured this revision (0.174.0):**
- A remote terminal accepts `resume <id> -m <slug>` on a FRESH server, and the
  next turn runs on it. An effort passed only to the server's `-c` is NOT
  taken: a fresh load restores the thread's saved settings, so the effort
  rides the terminal's resume (`-c model_reasoning_effort=`).
- A resume that carries ANY override rebuilds model AND effort from config:
  an effort-only switch moved the thread from `gpt-6-luna` to the configured
  `gpt-6.2-sol`. The helper therefore always passes both, keeping what the
  switch does not change (`codexlane::effective`).
- With the helper as the pane's foreground process, tmux names the pane
  `worktrees` and every reader that keys on the pane's program (serve's agent
  rows, the chat, the nav) saw no agent. The terminal now runs as the pane's
  foreground job in its own process group.
- The TUI's own label for `cancel` is "No, and tell Codex what to do
  differently"; the chat uses it.

**Built besides:** `lanefinish` gives a failed Codex turn a notice with
Codex's words ("did not start" when every turn failed), shown in the nav;
effort in the app's new-place dialog (`ModelMeta.efforts`); the chat says
when a lane is on its screen and why.

**Still not built:** a question (`item/tool/requestUserInput`) and an MCP
elicitation are shown as "answer in the terminal" (read-only); a file change's
diff is not fetched for its approval (`thread/items/list` unmeasured).
Claude's own bad-`--model` start is still unmeasured. A switch restarts the
terminal, so the pane redraws and reads `worktrees` for about a second.

## What happened

`create_worktree {provider: "codex", model: "astra", brief}` answered success:
"Session ready (detached)", plus the subscribe hint. Codex printed `■ The
'astra' model is not supported when using Codex with a ChatGPT account.` and
sat at an empty prompt. The lane-finish notice later said the lane "went idle
12m ago (no commits) and has not reported".

## Root causes

### 1. `astra` is not a model, and nothing checked

- `astra` is not a slug in `~/.codex/models_cache.json`. The slugs are
  `gpt-6.2-sol`, `gpt-6.2-astra`, `gpt-6.1-terra`, `gpt-6.1-sol`, `gpt-6-astra`,
  `gpt-6-sol`, `gpt-6-luna`, `gpt-5.6-luna` (all `visibility: list`) and
  `gpt-reserve`, `gpt-5.6-sol`, `gpt-5.6-terra`, `codex-auto-review` (`hide`).
- **The path of a Codex model to argv** is one gate, the charset:
  - MCP `create_worktree`/`open_place` → `agent_choice` → `model_ok`
    (`crates/worktrees-cli/src/mcp.rs:3659-3690`) → `choice::validate_model`
    (`crates/worktrees-core/src/choice.rs:111`, letters, digits and `. _ / : -`;
    its doc says "The catalog is NOT a gate — free text is allowed").
  - CLI `new`/`open --model` → `ops::check_model` (`ops.rs:1855`: the same
    charset, plus "the harness takes a `--model`").
  - The app's dialog → `worktrees-api` `ops.rs:827,927` → the same
    `validate_model`.
  - All three reach `harness::model_words` (`harness.rs:356`) → `-m '<model>'`
    in `Codex::launch_args` (`harness.rs:~509`).
- **Validation per harness today:**
  - **pi** is the only hard gate: `model_ok` checks membership and readiness
    against `pimodels::options()` (`mcp.rs:3675-3687`), and
    `Pi::prepare` refuses a missing or unlistable model with the ready ones
    named (`harness.rs:728-760`).
  - **kimi** is refused when the declared catalog does not offer it
    (`mcp.rs:3668-3674`, `harness.rs:1062`); with no readable catalog it passes
    as data.
  - **Claude** and **Codex**: charset only. The MCP tool text says so: "an
    unknown or unusable pi model is refused" and nothing about Codex.
- **What the app's picker reads for Codex:** nothing. `choice::options_for`
  returns `Vec::new()` for Codex ("free text", `choice.rs:131-150`). The only
  reader of `models_cache.json` is `codex::model_efforts()`
  (`codex.rs:20-45`), which returns `(display_name, number_of_effort_levels)` and
  serves the `/model` trap in `worktrees-api/src/agents.rs:307`. It keys on
  `display_name`, drops the slug, and has no visibility field.

### 2. A launch that dies at startup leaves a Codex that looks idle

Measured by running the exact argv worktrees builds (`forced_login_method`,
`--no-alt-screen`, the per-run trust `-c`, `-m astra`, the opener word) in a
private tmux server in a scratch repo, and again through the real CLI
(`worktrees new inv/astra --ai codex --model astra --brief …`, isolated
`XDG_CONFIG_HOME`, `worktrees trust codex` inside it).

- **The CLI.** Exit 0, last line `Session ready (detached). Attach with: tmux
  attach -t …`. Nothing about the model.
- **The process.** Codex stays up. It never exits, so there is no exit code and
  nothing for the `codex …; exec "$SHELL"` wrapper to notice; the pane's command
  stays `codex`, so `PaneList::session_runs_program` says "running".
- **The pane.** Two lines, in this order:
  1. At startup, before any prompt is sent (also with no opener at all, `-m
     astra` alone):
     `⚠ Your ChatGPT model list doesn't include `astra`. Check the spelling or
     use /model to choose another model.`
  2. About a second after the opener is submitted:
     `■ The 'astra' model is not supported when using Codex with a ChatGPT
     account.` Then an empty composer, status row `astra medium · … · Read brief`
     (the effort fell to `medium` because the model is unknown).
- **The rollout** (`~/.codex/sessions/…/rollout-….jsonl`, 10 lines, written
  within 2 s) holds the whole story and worktrees reads past it:
  ```
  event_msg task_started
  turn_context            model: "astra"
  event_msg thread_settings_applied   model: "astra"
  response_item message   user: "Read brief and begin"
  event_msg task_complete {"last_agent_message": null,
      "error": {"message": "The 'astra' model is not supported when using Codex
                with a ChatGPT account.", "codex_error_info": "model_not_found"},
      "started_at": …, "completed_at": …, "duration_ms": 1653}
  ```
- **How worktrees reads it: as a finished turn.**
  - `codex::rollout_turn` maps `task_complete` to `Turn::Done { at, turn_id }`
    and never looks at `error` (`codex.rs:431-454`; `git grep` finds no
    `"error"` or `codex_error_info` in `codex.rs`, `activity.rs`, `lanefinish.rs`
    or `turns.rs`).
  - `codex_state` turns `Done` into `State::Idle` with `last_done = at`
    (`activity.rs:151-161`), so `place_status` says idle, the nav dot is the
    ordinary done dot, and `wait {until: "idle"}` returns success.
  - `lanefinish::finish_to` takes that `last_done` as the turn's end
    (`lanefinish.rs:~290-296`) and `Finish::line` prints "went idle … ago (no
    commits) and has not reported" (`lanefinish.rs:115-123`). The notice is
    correct about the rule and wrong about the event: the lane never ran.
- **The subscribe line says the same thing at launch.** `subscribe_line`
  (`mcp.rs:3602`) tells a Codex caller to `wait {until: "idle"}`, which a failed
  start satisfies at once.
- **A second silent shape, found on the way.** `-m gpt-5.6-sol` (a hidden,
  retiring model) stops Codex at a startup modal: "GPT-5.6 Sol retires on
  December 23, 2026 … 1. Try new model / 2. Use existing model, enter/esc
  confirm · ⌃c quit". That footer is not in `codex::TRUST_FOOTERS` or any
  waiting footer (`codex.rs`), so `waiting_on_screen` is false and the lane
  reads `busy`/running while it waits for a person. The opener is not sent into
  it. Same family, different witness.

### 3. The tools cannot set an effort, so a caller reaches for the config

- No tool or CLI flag names an effort. A Claude asked for "astra on xhigh"
  proposed editing `~/.codex/config.toml`, which AGENTS.md forbids.
- **The owner's config already says what they asked for.**
  `~/.codex/config.toml` starts `model = "gpt-6.2-astra"` and
  `model_reasoning_effort = "xhigh"`. A launch with NO `model` argument gets
  GPT-6.2-Astra at xhigh (measured: `-m gpt-6.2-astra` and no `-m` both show
  `GPT-6.2-Astra xhigh`). The word `astra` was an unneeded override of a default
  that was already right, and nothing in the tool description says that omitting
  `model` means "the user's Codex default", which is the thing a caller needed to
  know.
- **Per-launch `-c model_reasoning_effort=<x>` works and is never written.**
  Measured: `-m gpt-6.2-sol -c model_reasoning_effort=xhigh` shows
  `GPT-6.2-Sol xhigh`. But Codex does not validate it:
  - `=bogus` is accepted and shown (`GPT-6.2-Sol bogus`); what the API does with
    it was not measured (it costs a turn).
  - `=ultra` on `gpt-6-luna`, which lists only low–max, silently shows
    `GPT-6-Luna medium`: Codex clamps it, and the caller is not told.
  So the effort must be validated by worktrees, against the model's
  `supported_reasoning_levels`.
- **What the others accept per launch:**
  - **Claude:** `--effort <low|medium|high|xhigh|max>`. An unknown value prints
    `Warning: Unknown --effort value 'bogus' — ignoring it and using the default
    effort` (measured with `-p`), so it too is silent in a lane.
  - **pi, kimi:** not installed here; unmeasured. pi carries a thinking level
    inside its model string (`backend/model[:thinking]`, `choice.rs:37`); kimi's
    catalog has a `thinking` capability flag (`kimimodels.rs`), no level.

### 4. The same silent shape in the other harnesses

- **Claude.** Measured only non-interactively (`claude -p hi --model
  bogusmodel-x`): it prints `There's an issue with the selected model
  (bogusmodel-x). It may not exist or you may not have access to it` and
  `[claude-code:unrecognized_model]`. An interactive lane would hold that
  message in its transcript. I did not run an interactive Claude with a bad
  model (its folder-trust prompt and hooks make a scratch run heavier than this
  brief allows), so whether `place_status` reads it as idle is inferred, not
  measured. Claude's lane-finish path dates the turn from the transcript's
  content (`lanefinish::last_turn`), which has the same blind spot if the
  error is written as an assistant entry.
- **pi:** prevented up front (above); a dead model host is a `Soft` refusal.
  **kimi:** prevented when its catalog is readable.

### 5. Other misleading things the launch told its caller

1. "Session ready (detached)" is printed whether the agent started or not; it
   means "the tmux session exists".
2. The result names no model and no effort. A caller cannot tell "your word was
   used" from "the default was used" (here the default was the right one).
3. The tool text names the unknown-model refusal for pi only, so a caller reads
   Codex's silence as acceptance.
4. The subscribe hint offers `wait … until: "idle"` as the way to hear of a
   finish, which a failed start satisfies.
5. The lane-finish notice and `place_status` call the failed turn "idle"/"went
   idle", dated at the failure, not "failed".
6. A failed turn leaves a rollout, so `Adapter::never_launched` is false
   (`harness.rs:~590`: `!session_present`) and a later `open` would RESUME that
   dead thread instead of starting fresh with the brief opener. Inferred from
   the code, not run.
7. The `.planning/ is not ignored by git` warning is correct but sits where the
   caller looks for the launch's verdict; harmless, noted only because it was
   the single warning the launch did print.

## Reproduction

All in a scratch repo under `~/.cache/worktrees/worktrees/fix-codex-lane-model-errors/`,
a private tmux server (`tmux -L <name>` on every call, or `TMUX_TMPDIR` plus
`env -u TMUX`), `XDG_CONFIG_HOME` pointed at a scratch dir. Nothing under
`~/.codex` was written.

1. Raw argv, no worktrees:
   ```sh
   P=$(cd repo && pwd -P)
   env -u TMUX tmux -L wtinv new-session -d -s t1 -x 120 -y 30 -c "$P" \
     "codex -c forced_login_method=chatgpt --no-alt-screen \
        -c 'projects={\"$P\"={trust_level=\"trusted\"}}' -m astra 'Read brief and begin'; sleep 600"
   sleep 8; env -u TMUX tmux -L wtinv capture-pane -p -t t1
   ```
   Expect the two lines above, a live `codex` process, and a 10-line rollout
   ending in `task_complete` with `error.codex_error_info = model_not_found`.
2. Through worktrees:
   ```sh
   export XDG_CONFIG_HOME=$S/xdg TMUX_TMPDIR=/tmp/wtinv-tmux; unset TMUX
   cd repo && worktrees projects add . && worktrees trust codex .
   worktrees new inv/astra --ai codex --model astra --brief "Say hi and stop." --no-attach
   ```
   Expect exit 0 and "Session ready (detached)".
3. Effort: repeat 1 with `-m gpt-6.2-sol -c model_reasoning_effort=xhigh|bogus|ultra`
   and `-m gpt-6-luna … =ultra`; read the status row. No prompt is sent, so no tokens.
4. Short names: repeat with `-m astra`, `-m GPT-6.2-Astra` (a display name),
   `-m gpt-6.2-astra`, `-m gpt-5.6-sol`. The startup warning appears for the
   first two, not the third; the fourth shows the retirement modal.
5. Claude: `DISABLE_AUTOUPDATER=1 claude -p hi --model bogusmodel-x` and `--effort bogus`.

Cleanup: kill the private servers by socket, `rm -rf` the scratch dirs. No real
model turn ran except the refused ones (they cost nothing).

## Proposed fix, as slices

Each slice is separable; 1 and 2 fix the owner's report, 3 closes the effort gap.

### Slice 1 — resolve or refuse a Codex model from Codex's own list (see Revision 2: family resolution replaces the exact-slug rule below)

- A reader in `worktrees_core::codex` beside `model_efforts`:
  `models() -> Vec<CodexModel { slug, display_name, visible, efforts: Vec<String>, default_effort }>`
  from `models_cache.json` (read-only, `CODEX_HOME` honoured, empty when absent
  or unparsable). `model_efforts` becomes a thin view of it.
- `choice::options_for("codex")` returns the visible entries, so the app's
  picker and MCP get a list for the first time; `Codex::prepare` (core, so the
  CLI, MCP and app all pass through it) refuses a fresh launch whose `-m` is not
  a slug in the catalog: `Refusal::Hard("Codex does not offer 'astra'. Offered:
  gpt-6.2-sol, gpt-6.2-astra, … ")`, with a `Did you mean` when a listed slug
  contains the word.
- **No catalog (file missing, unparsable, empty) means no gate**, as kimi
  without a catalog: the word goes through and slice 2 is the safety net.
- Hidden slugs: accepted if the cache has them (they exist), named only when
  nothing listed fits; a hidden/retiring one gets a note ("Codex will stop at a
  retirement prompt"). Not a refusal: unmeasured whether the owner wants them.
- MCP tool description for `create_worktree`/`open_place`: "`model` for Codex
  is a slug from Codex's own list; omit it to use the user's Codex default
  (config.toml), which is usually what they want. An unknown one is refused with
  the offered ones named." plus the default's name in the result when none was
  passed (see slice 2's wording).
- Tests: charset-valid unknown slug refused; catalog-less passes; a hidden slug
  passes; the message names listed models; a resume ignores it (resume carries
  no `-m`).

### Slice 2 — a start that fails is reported as failed

Two witnesses, both already on disk or on screen:

- **The rollout.** `codex::rollout_turn` gains a failed outcome:
  `Turn::Failed { at, message, kind }` when a `task_complete` has a non-null
  `error` (and `last_agent_message` is null). `kind` is `codex_error_info`
  (`model_not_found` here; usage limit and auth errors presumably share the
  shape, **unmeasured**). `codex_state` maps it to a new `State::Failed` (rank
  between busy and idle), kept by `place_status`/`wait`/the nav dot as a red
  dot, not the done dot. `wait {until: "idle"}` does not return on it and says
  `failed: <message>`.
- **The pane at startup.** Before any rollout exists (no opener, or the opener
  not yet sent), the `⚠ Your ChatGPT model list doesn't include `X`` row is
  recognisable text; `activity::codex_panes` reads it into `CodexPane::Refused`.
  Also add the retirement modal's footer (`enter/esc confirm · ⌃c quit`) to the
  waiting footers.
- **The notice.** `lanefinish`: a `Failed` turn is `Finish { failed: Some(msg) }`
  and its line reads `Lane x did not start: Codex refused to start: The 'astra'
  model is not supported when using Codex with a ChatGPT account. Fix it and
  open the place again.` — never "went idle", and not subject to "has not
  reported" (a failed lane cannot report).
- **The launch tool waits briefly.** After a Codex launch that sent an opener,
  `create_worktree`/`open_place` (and `worktrees new/open`) poll the rollout/pane
  for up to ~6 s (the refusal landed in 2 s here) and, on a failure, return an
  error result: `Codex refused to start: <message>. The place exists and the
  brief is written; nothing is running.` Exit code non-zero on the CLI (the
  existing exit-5 "launched refused, place succeeded" shape, `ops.rs:430`).
  Quiet success is unchanged and costs no wait beyond the poll's first hit once
  the rollout shows `task_started` without an error.
- **Retry sanity.** A failed thread must not count as a launched session for
  `never_launched`/resume (or `open --brief` must re-send the opener): decide
  with the owner (decision 3), then test it.
- Claude, pi, kimi: Claude's interactive failure needs measuring first (decision
  4); pi/kimi are prevented up front.

### Slice 3 — `effort` on the launch tools

- `create_worktree`/`open_place` gain `effort` (string); CLI `--effort <x>` on
  `new`/`open`; the app's new-place dialog later, reading the same list.
- Codex: validated against the chosen model's `supported_reasoning_levels`
  (the model being the argument, else the catalog entry for the user's default
  `model` from config.toml, read-only), refused with the levels named:
  `gpt-6-luna offers low, medium, high, xhigh, max; not 'ultra'`. Emitted as
  `-c model_reasoning_effort=<x>` before the model words, per launch, resume
  included (a resumed thread keeps its own model but not its effort), never
  written. No effort argument leaves Codex's own config in force, which for this
  owner is xhigh.
- Claude: `--effort <level>` after validating against `low|medium|high|xhigh|max`
  (the list `claude --help` prints, so a bad word is refused instead of
  "ignoring it"). pi/kimi: `effort` refused with "not offered for <harness>"
  until measured; pi's `:thinking` suffix stays the way to ask it.
- Result text names what was used: `Codex gpt-6.2-astra, effort xhigh (from your
  Codex config)` — fixing misleading item 2.
- Never write `~/.codex/config.toml`; the refusal for an effort a model lacks
  replaces the temptation to edit it.

### Slice 4 — words

Tool descriptions, `subscribe_line` ("wait until idle" also returns on a refused
start" is gone with slice 2; until then say it), AGENTS.md's Codex section (the
rollout's `task_complete.error`, the startup warning, the retirement modal), and
`docs/codex-manual-checks.md` (re-run the three measurements above on a Codex
upgrade).

## Decisions for the owner

1. **Short names.** `astra` is `gpt-6.2-astra` and `gpt-6-astra`; `sol` is four
   listed models. Options:
   - **A (recommended): exact slug only.** Refuse `astra` and list
     `gpt-6.2-astra, gpt-6-astra` ("Did you mean"). Nothing is guessed; the caller
     (an agent) retries in one round trip. Codex itself takes only slugs
     (`-m GPT-6.2-Astra` is refused too).
   - B: resolve a word that matches exactly one LISTED slug, refuse an
     ambiguous one. Here `astra` still refuses; `luna` would not (two), `terra`
     would (`gpt-6.1-terra`). Rule hidden from the caller, changes when Codex adds a slug.
   - C: resolve to the newest listed match (`astra` → `gpt-6.2-astra`). Friendly,
     but silently moves when the catalog does, and for an unattended lane "which
     model ran" is worth being exact.
   - Whichever it is, the result names the slug used.
2. **A hidden or retiring model** (`gpt-5.6-sol`: Codex stops at a retirement
   prompt): refuse, or allow with a note? I propose allow with a note (it is in
   the cache and `-m` accepts it).
3. **A failed start and the brief.** After a refusal, should `open` start fresh
   with the opener (treat a rollout whose only turn failed as "never launched"),
   or resume the dead thread? I propose fresh.
4. **How far to chase the other harnesses now.** Slice 2 is Codex-only because
   that is what was measured. Claude's interactive bad-model shape wants a
   measurement in an already-trusted place; say so and a lane does it.
5. **A launch tool that waits.** The poll adds up to ~6 s only when the opener
   was sent and nothing has settled; an orchestrator launching three lanes pays
   it three times. Alternatives: no wait, rely on `place_status`/`wait` showing
   `failed` (cheaper, but the caller still has to ask). I propose the wait.
6. **`effort` on Claude/pi/kimi now, or Codex first.** I propose Codex and
   Claude (both measured), the rest refused until measured.


## Scope addition: every Claude → Codex-lane path

Owner: "most commands from claude to a codex lane fail". The Hecaton session's
six failures, each with its cause, then a tally over every Claude transcript.

### The six, one by one

1. **`create_worktree` with `astra`: "Session ready", model refused.** Root
   cause 1 and 2 above; slices 1 and 2.
2. **`open_place` with `sol` and a brief: the same silent failure again.**
   Same causes. The caller said "I can't tell which models your Codex login
   accepts" because `choice::options_for("codex")` is empty, so no tool lists
   them; `models_cache.json` knew (gpt-6.2-sol: low…ultra, default low). Slice 1
   gives MCP a list (`list_places`/`open_place` errors name it), and the tool
   description says to omit `model` for the user's default.
3. **`open_place` after the failed launch: "codex has run here before, so it
   won't be told to read it".**
   - `plan_opener` (`ops.rs:1822`) asks `Adapter::never_launched`, which for Codex
     is `!codex::session_present(cwd)` (`harness.rs`), i.e. "any eligible rollout
     for this cwd". The refused start wrote a 10-line rollout with a
     `user` message and a failed `task_complete`, so the place "has run".
     `opener_plan` then returns `Warn` (`ops.rs:1037-1058`) and the new launch
     starts blank. The re-brief path (`open --brief`) refuses a LIVE session, and
     the refused Codex is still live (it never exits), so the caller had to
     `close_session` first, which is what hit #4.
   - Fix: a rollout whose every turn ended in `task_complete.error` (no
     `last_agent_message`, no assistant item) is not a session. Teach
     `codex::resume_id`/`session_present` to skip it (the same place
     `is_user_thread` already skips subagent and exec threads), so
     `never_launched` is true, the opener is sent, and no later `open` RESUMES a
     dead thread. Decision 3 is therefore folded into slice 2.
4. **`close_session` contradicts itself ("no live session … nothing to close"
   then "closed Codex tmux …~agent~codex").**
   - Cause: `cmd_close` runs `close_one` first. `close_one` looks only for the
     place's canonical or adopted session (`live_session`, `ops.rs:2093`), finds
     none, and prints `no live session for '<slug>' (<canonical>) — nothing to
     close.` A Codex lane has NO canonical session: its agent lives in the
     `~agent~codex` sidecar. Only afterwards (`ops.rs:1962-1969`, when `--ai` was
     not given) does `cmd_close` sweep `own_sidecars` and print `closed Codex tmux
     …`. Both are true; the first is a wrong sentence about an incomplete search.
   - Fix (logic, not just wording): `close_one` returns whether it closed
     anything; `cmd_close` looks at the sidecars BEFORE saying "nothing to
     close" and says it only when neither the canonical session nor any sidecar was
     live. When a sidecar closes the message is the `closed Codex tmux …` line
     alone. The dock-shell sweep in that branch still runs. Test: a place with
     only a sidecar prints no "nothing to close".
5. **Effort.** `send` refuses `/model` by design and stays that way (AGENTS.md;
   `harness::typed_line_ok`). Slice 3 is the agent path to xhigh.
   - Re-check of "Codex's `/model` effort list SAVES the pick to
     `~/.codex/config.toml` on Enter" on 0.174.0: **not done.** The only way to
     observe it is to press Enter in a picker against a config; a scratch
     `CODEX_HOME` would need a copy of the owner's login (`auth.json`), which I
     did not take. Re-run it with a scratch `CODEX_HOME` the owner signs in to,
     or from `docs/codex-manual-checks.md`. Nothing in this proposal depends on
     it: the per-launch `-c` does not touch the file, and no part of it types
     into the picker.
6. **`send`'s one-line rule.** Across all Claude transcripts, `send` was called
   26 times: 25 delivered, 1 refused for a control character (the worktrees-ios
   call of 2026-10-24, a newline). The tool description does say "One line of
   plain text … no control characters", but never says a newline is one, and the
   refusal text says it ("send types ONE line"). Cheap fix, slice 4: say "no
   newlines" in the description and add "use `report` for anything longer". A
   refusal that costs one retry is the rule working; it is not a bug.

### A seventh, found in the sweep: a stale MCP schema

Two of the three explicit errors on Codex launches were not Codex's. A
`create_worktree` result on 2026-10-25 reads "This session's worktrees server is
v0.43.1, the installed binary is v0.44.0; reload the MCP server", and one on
2026-11-24 says the `provider` argument ("codex or pi or kimi (--mutations
required)") may be missing from the client's cached schema. The caller cannot
choose Codex through a server that predates the argument, and the refusal is in
the result text of a call that otherwise looks like a plain failure. Not
fixable in worktrees beyond what the message already says (AGENTS.md: a
long-lived MCP server outlives an upgrade). Listed so it is counted.

### Tally: Claude transcripts, worktrees MCP calls aimed at Codex

Method: every `mcp__worktrees__*` tool_use in `~/.claude/projects/*/*.jsonl`
and subagent logs (192 files, 1,340 calls), paired with its tool_result, read
only. A call is "aimed at Codex" when it passes `provider: codex`, or is a
`send` (which only reaches Codex/pi/kimi). `place_status` of a Codex place is
counted by its result's `provider`. "Did nothing" is judged from the result text
plus, for the 2026-12-06 lane, the pane; I cannot judge it from the transcript
alone for older calls.

| Call | Count | Real success | Refused (isError) | "Success" that did nothing |
|---|---|---|---|---|
| `create_worktree`/`open_place` with `provider: codex` | 18 | 11 (10 `create_worktree`, 1 `open_place` of 12-06 23:39) | 2 (both stale-schema/server notes, above) | 3 known: `create_worktree` `astra` 12-06 23:21, `open_place` `sol` 23:36 (model refused), `open_place` 23:39 (opener skipped); 2 unknown (calls with no model that returned "Session ready"; not checkable from the transcript) |
| `send` | 26 | 25 delivered | 1 (control character) | none seen (a `queued`/`delivered` reply is a claim; whether Codex acted is not in the call) |
| `place_status` of a Codex place | 13 | 13 (10 idle, 3 busy) | 0 | the 12-06 lane read idle after its failure (root cause 2); other idle readings may hide the same |

Fraction: of the Claude→Codex launches whose outcome the transcripts can show,
**3 of 18 did nothing while saying "Session ready"** and **2 of 18 were refused by
the tool**; every one of the three on 2026-12-06. The earlier ones used slugs
(`gpt-6-sol`, `gpt-6-astra`) or no model and worked. So "most fail" is not what
the record says: the failures cluster on one day, one lane and one cause (a
non-slug model word), then compound (#2, #3, #4). It does say each failure was
silent or contradictory, so it felt like most.

### Everything else on the Claude → Codex path (read from code; not exercised)

- **`send` while Codex is busy:** delivered as a queued line (the reply says
  `queued`); while mid-input it refuses (composer must be empty,
  `harness::Codex::send`), while a modal is up it refuses without pressing
  Enter. These are described in the tool text. Residual: a draft the user typed
  is "mid-input" forever to a caller, and the refusal names no retry time.
  Suggest the refusal says "ask the user or `report`".
- **`report`/`messages` from a Codex lane:** the bus works across providers
  (`worktrees_core::messages`), but a Codex lane only calls `report` if its
  brief tells it to, since Codex has no hook (lane-finish's own comment,
  `mcp.rs:2135`). The Codex launch's brief opener should carry the `report`
  sentence (check what `guidance` sends Codex; not measured).
- **`wait {until: "idle"}`** returns success on a refused start (root cause 2),
  on any turn that ended in error (usage limit, auth), and on a lane that is
  parked at a startup modal the footers do not know (reads busy, never idle:
  the opposite failure, a wait that never returns). Slice 2's `failed` state
  and the extra footer fix both.
- **`place_status` for a Codex place** says `idle`/`busy`/`waiting`; slice 2
  adds `failed: <message>`. It names the model from the rollout
  (`codex::rollout_model`): after the refused start that reads `astra`, which
  at least shows the wrong word but with no sign it was refused.
- **Codex 0.174 prints a "⚠ N warnings · f2 to view" for every `-c` launch**
  ("Running without the shared background server"): harmless, but it means the
  warning counter is never zero, so a screen reader of the pane cannot use "any
  warning" as the signal; the model warning must be matched by text.

### Slice changes from the addition

- **Slice 2** also: skip failed-only rollouts in `session_present`/`resume_id`
  (#3); add the retirement-modal footer.
- **Slice 5 (new)** — `close_session`/`close` no longer says "nothing to close"
  when a sidecar closed (#4), with the test above. Independent, small.
- **Slice 4** also: "no newlines" in `send`'s description; the Codex `model` and
  effort wording.
- **Decision 7 (owner):** none new; #3's "should a refused start count as
  launched" is answered in slice 2 (no), so decision 3 is closed unless the owner
  wants the dead thread resumed.

## Not measured

- The `/model` effort-list save on 0.174.0 (see the addition, #5), `report` guidance in a Codex brief, and the two unclassifiable Codex launches in the transcript tally.
- pi and kimi: not installed on this machine; everything said of them is from
  `harness.rs`, `pimodels.rs`, `kimimodels.rs` and `mcp.rs`.
- An interactive Claude on a bad model (only `claude -p`); whether `place_status`
  would read it as idle.
- What the Codex API does with `model_reasoning_effort=bogus` on a real turn
  (the status row shows it; no turn was sent). Other `task_complete.error` kinds
  (usage limit, auth, network): assumed to share the shape, not produced.
- Whether a refused start resumes into the dead thread on a later `open` (code
  reading only).
- Whether `-m` accepts a hidden slug past its retirement date; the retirement
  modal's other buttons; Codex's behaviour when `models_cache.json` is stale
  (the cache refreshed itself during the session, 16:50).
- `~/.codex/config.toml`'s mtime moved to 16:47 during the session; it holds no
  scratch path and none of this work wrote it (the per-run `-c` never does, and
  the owner's own Codex lanes were running), but I cannot prove who touched it.
- The Linux Codex build, and Codex versions other than 0.174.0.
