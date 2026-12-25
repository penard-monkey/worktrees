# Roadmap

Parking lot for work we've decided to keep but not do now. Each item links
the session summary that spawned it (see docs/sessions/). Groomed during the
close-out ritual (the repo's `/close-out` skill, `.claude/skills/close-out`;
this repo's settings in `.claude/close-out.md`).

- **A chat link on a real phone (#825).** Not tried: real Tailscale Serve, Face
  ID and the on-screen keyboard in Safari, a link tapped inside another app
  (Face ID may not work there), an agent's reply after such an answer, and a
  workspace chat's link against a real serve.
  _From: [2026-12-25 chat-links](docs/sessions/2026-12-25-chat-links/summary.md)_
- **Two agents in one place: what is left (#835).**
  - The iPhone app sends no `session`, so its Stop is refused there. It should
    send the session of the chat it shows, and draw no other agent's prompt.
  - "Busy" is per place. The chat shown can say "working" when only the other
    agent works; its Stop is then refused with the reason.
  - The sheet that switches agents names one agent, and closes every other one.
  _From: [2026-12-25 chat-links](docs/sessions/2026-12-25-chat-links/summary.md)_
- **Remote MCP: what nobody has tried yet (#822, #831, #832).** It was driven
  with the official MCP client on loopback, a stand-in for Tailscale and a
  software passkey. Still to do, with the owner:
  - Connect a real Claude app through the real address, with a real passkey,
    and see how it behaves while it waits for its code.
  - The same with two different Claude accounts.
  - The Settings cards and notices in the desktop app.
  _From: [2026-12-24 remote-mcp](docs/sessions/2026-12-24-remote-mcp/summary.md)_
- **One check for commits only a worktree holds.** Remote MCP refuses to remove
  such a worktree (`mcphttp/tools.rs`, `all_held`), and `fix/rm-detached-commits`
  adds the check to the ordinary Remove. Once both are on main, keep one.
  _From: [2026-12-24 remote-mcp](docs/sessions/2026-12-24-remote-mcp/summary.md)_
- **The web edition on an iPad, then in a desktop browser.** Proposed in
  `docs/proposals/web-edition-layouts.md`, not started. Waits for the owner's
  comments and the five choices there. iPad: Places slides over the page when
  upright, and the phone's ⋯ menus, terminal keys and keyboard handling are
  reused. Desktop: an address per place first; the chat links' `history.state`
  handling folds into it.
  _From: [2026-12-24 web-edition-layouts](docs/sessions/2026-12-24-web-edition-layouts/summary.md)_
- **The phone layout: what is still open (#828).**
  - Not tried: a real iPhone, sign-in on a phone, a real agent's terminal in iOS
    Safari, Android.
  - Not shown on a phone: the busy indicator, the usage meter, the status chip,
    the "remote access is on" notice, the update dot, "Where you left off".
  - Some smaller buttons are under 44 points, sideways the terminal gets a few
    lines, and Claude's round bullet draws as an emoji in iOS Safari.
  _From: [2026-12-24 web-edition-layouts](docs/sessions/2026-12-24-web-edition-layouts/summary.md)_
- **Two limits of shared settings and drafts (#828).** An open window shows a
  setting changed elsewhere only after a reload. An unsaved edit in the Files
  panel is kept in memory only, so reloading the page loses it (it did before).
  _From: [2026-12-24 web-edition-layouts](docs/sessions/2026-12-24-web-edition-layouts/summary.md)_
- **The browser scripts (`app/scripts/*-browser.mjs`) run in no gate or CI job.**
  They need the mock and Playwright. Two were noted red on main on 2026-12-06,
  and the real bug behind them was fixed on 2026-12-24 (#837). A policy call: a
  CI job, or a local gate. Pin the Playwright version with it: another bug
  showed only in the WebKit of 1.66.1.
  _From: [2026-12-24 web-edition-layouts](docs/sessions/2026-12-24-web-edition-layouts/summary.md)_
- **Web access's port check: its two limits (#823).** `tailscale::listening`
  connects to the port on loopback.
  - A program bound to loopback alone is refused too, though Tailscale Serve
    would take nothing from it. It also counts when serve starts again: a dev
    server on the saved port keeps web access off, with the reason shown, until
    it goes (serve retries every 30 s).
  - A program bound only to the Tailscale address is not seen, so Serve's
    mapping may take its traffic. Asking on that address needs a check on real
    Tailscale first: tailscaled answers there for its own mappings.
  _From: [2026-12-24 web-edition-first-try](docs/sessions/2026-12-24-web-edition-first-try/summary.md)_
- **The rules block changed with no version bump (#823).** One line now names
  Kimi, but `guidance::VERSION` stayed 12, so a repository with the older block
  reads "outdated (v12 → v12)" until `worktrees rules apply`. Bump it with the
  next change to the block.
  _From: [2026-12-24 web-edition-first-try](docs/sessions/2026-12-24-web-edition-first-try/summary.md)_
- **A permission's reason: what is still open (#820).**
  - A WHOLE edit or creation prompt whose reason has a shape we have not
    captured gets no `why`, so it is sent with `asked`. `lines` still holds
    the reason, but a client that draws from `asked` instead (the iPhone app)
    drops it. No capture shows such a reason. The host could withhold `asked`
    when rows over the box are neither the title, the path nor a known reason.
  - How Claude draws a file path with a newline in it is not measured. On an
    unstyled screen such a path could still pass for a hook's block
    (`prompt::edit_reason`). serve's captures are styled, and there the dim
    `│` check refuses it as long as Claude does not draw paths dim; that was
    checked in one theme.
  - Never tried on a real iPhone or in the real Mac app: only tests, and the
    chat card in Chromium and WebKit against the mock.
  _From: [2026-12-23 clipped-prompt-reason](docs/sessions/2026-12-23-clipped-prompt-reason/summary.md)_
- **Chats' own worktrees server: what the review left open (feat/chat-mcp-always).**
  - The launch names its server by `mcpsetup::our_key`, which finds ours
    under ANY key. `mcpsetup::status()`, and the app's `mcpWords` that reads
    it, judge only the `worktrees` key, so a user whose server is under
    `wt` can see a setup notice that does not apply to chats.
  - A CLI path that is not UTF-8 gives no tools and no notice:
    `desksessions::tools_config` turns it into `None`, and the launch logs
    "no worktrees CLI on PATH", which is wrong. `mcp_status` still names a
    binary, so `mcpWords` says nothing.
  - Two entries of ours in Claude's config (say `worktrees` and `wt`): only
    the one `our_key` finds first is replaced, so the chat runs two servers.
  _From: [2026-12-09 chat-mcp-always](docs/sessions/2026-12-09-chat-mcp-always/summary.md)_
- **Idea lanes' reports and the idea wake: what the review left open
  (`feat/idea-lane-reports`).**
  - `wait until:"message"` does not mark messages read, so a conversation
    that handled a report through `wait` alone gets one redundant wake line.
    The workspace chat's wake has the same gap: wsmode's `wait` does not
    ack either (it says "Not marked read yet"). Ack on `wait`, or have the
    wake skip messages a `wait` already returned.
  - `told` (`ideawake::IdeaWakes`, and `workspacewake`'s twin) lives only in
    memory, so a serve restart wakes again for a batch already announced.
  - One global idea inbox (`<workspaces>/.engine/ideas`) shares
    `messages::MAX_COUNT` (500): a looping lane can evict other
    conversations' reports. Make it a folder per idea.
  - Idea mode's `report` `reply_to` accepts the id of a message addressed to
    another conversation in that shared inbox; check its `to`.
  - An explicit `to: idea:…` ignores the lane's `launched_by`, as
    `reach_chat` does, so a lane a paired device launched can cause the
    fixed line in a conversation on the host.
  - `project.rs`'s `add_lineage` (~446) lists the whole ideas folder for each
    idea-started place on every snapshot (`ideainbox::takes_reports` →
    `reach_at` → `ideas::list_at`). Cache per snapshot.
  - An unread report wakes a just-resumed conversation within about 3 s,
    before the person has typed anything. Hold the wake for a grace period
    after a resume.
  _From: feat/idea-lane-reports review (2026-12-09)_
- **Planning root files and the project plan: what #789 left open.**
  - Settings → Planning does not render the API's new `root_exclude`. Only
    `exclude` (the `.planning/` line) is shown (`PlanningPanel.tsx`
    `excludeWords`).
  - Doctor's `plan-files-not-ignored` has no remedy row of its own in the
    app. It lands in the "edit .worktrees.toml or by hand" bucket
    (`projectTodos.ts` `remedies`).
  - `PLAN_PROMPT` ("Generate plan") still names no directory, by its own
    design and test (`plan_prompt_names_no_directory`). At full, the
    start-up line now says where the plan goes, but the pasted prompt does
    not.
  - The Plan tab's project line (`projectLine`) was checked by tsc and
    `planresolve-check.mjs` only, never seen in a real app (a VM run).
  - The `brief` descriptions in idea mode and workspace mode have no test:
    neither mode's tool list has a harness.
  - `.planning/`'s own "tracked" check (`heal` → `tracked_planning`) is
    still per checkout. The root plan files now check main's checkout too,
    since `info/exclude` is the clone's. A lane on a branch from before main
    committed `.planning/` could still add `/.planning/` over it.
  - `worktrees-api` `memory::tests::the_rows_answer_the_shapes_a_client_reads`
    failed once in a full gate run ("no such change in this memory"), then
    passed on the rerun and 5 of 5 alone. Watch for a recurrence.
  _From: [2026-12-07 planning-root-files](docs/sessions/2026-12-07-planning-root-files/summary.md)_
- **The Ideas list's open rule: what the review left open (#785).**
  - The `←` marker on a row linked to several workspaces can lag one render.
    `wsRecent` (`App.tsx`) is a ref updated by an effect but read during
    render. The click itself goes to the right workspace. A state value, or
    reading `wsShown` beside the ref, would fix it.
  - The drawer can show a wrong "text that is not saved" notice. When the
    idea is popped out, `showIdea` brings its window forward and returns
    `false`. When `showWs` loses a race to a newer click, it also returns
    `false`. `open` could answer why it did not open, not just a boolean.
  - `linkedOpensInWorkspace` (`ideas-drawer-browser.mjs`) cannot tell "most
    recently shown" from "currently shown". Stronger: show Tools, open an
    unlinked idea on its own, then click A and expect Tools. Its first marker
    assertion checks any row, not A's.
  - No test for a popped-out linked idea: it should bring its window
    forward, not open in the workspace.
  _From: [2026-12-07 idea-open-rule](docs/sessions/2026-12-07-idea-open-rule/summary.md)_
- **Idea conversations: what the VM e2e found (macOS VM, branch build, 2026-12-06).**
  - `create_worktree` warned that `.planning/` was not excluded in the
    project (jf-site), and the conversation fixed it by hand in
    `.git/info/exclude`. The engine could exclude it itself
    (`Project::ensure_excluded` exists).
  - Approving a `create` passed the identity check on git's GUESSED identity
    (`user@host.shared`) on macOS: `git var` succeeds there, so the first
    commit carries a host-derived author. Decide whether a guessed identity
    should be refused too (`user.useConfigOnly`-style check).
  _From: [2026-12-06 chat-project-powers](docs/sessions/2026-12-06-chat-project-powers/summary.md)_
- **Project requests: what the review left open (feat/chat-project-powers).**
  - Approve's clone has no progress and no cancel: a large clone reads
    "Working…" until it ends. `clone_project` has `CLONE_JOBS` for both;
    `approve_in` takes a cancel flag nobody can set yet.
  - A person's rule in a workspace's `.claude/settings.json` identical to
    one of the engine's is taken for the engine's and goes with it.
  - The workspace row shows no count of pending requests (struck from §11.1).
  _From: [2026-12-06 chat-project-powers](docs/sessions/2026-12-06-chat-project-powers/summary.md)_
- **Leftovers and orphans: what is not proved (#778).**
  - The booted-simulator line (`xcrun simctl shutdown <udid>`) was never seen
    with a simulator booted: the UDID is read from the process's command and
    checked against `simctl list devices booted`. Boot one in a lane and close it.
  - The app's Close and Remove notice (`isLeftoverWarning` in `App.tsx`) was
    type-checked only, never seen in the real app. Drive it on a Parallels VM.
  - `close`/`rm` against a real tmux on Linux: only the unit tests ran there
    (36 passed, the env marker through `/proc` included).
  - The pane marker cannot see a daemon that is an Apple platform binary
    (macOS 27 hides its environment); such a daemon is found only by the
    pre-kill tree or its cwd.
  - `reap` skipping an already-reaped child (review S3) has no dedicated test:
    it needs a reused pid.
  - Inside a pipeline, `worktrees run` does not hand over the terminal, so a
    job that reads the terminal there is stopped (SIGTTIN), with a line saying
    why. A deliberate trade (`run … | less` works), revisit if it bites.
  - The run guard's liveness probe `kill(-pgid, 0)` could signal a reused
    group id if the pid space wraps within `GUARD_GRACE` (5 s). Documented
    in `slots.rs`, not guarded against.
  - Ten `*-browser.mjs` scripts of another shape still close their browser
    without a `finally`: groupchat-start, guest-ask, guest-image, guest-thread,
    ideas-pane, lanetree, plan-usage, share-add, share-requests, usethese.
  _From: [2026-12-06 orphan-processes](docs/sessions/2026-12-06-orphan-processes/summary.md)_
- **Plan UI off: what #776 left open.**
  - With Ideas on and workspace chats off, the dock can still be open on
    Overview, and it is an empty panel with only its "OVERVIEW" header: the
    reference column now stays in the centre (`WorkspaceOverview.tsx`,
    `toDock`). Hide the Overview dock tab with chats off, or close the dock;
    either changes how the dock opens.
  - `workspace-fold-browser.mjs` edits ("…and your document stays: no diff
    over it") failed on main as well as on the branch, in both engines
    (`ONLY=edits`; not run again since). The two others listed here, in
    `workspace-view-browser.mjs` and `workspace-chats-browser.mjs`, were the
    launch restore and are fixed (#837).
  - The Ideas window's plan/idea drag check runs in Chromium only:
    Playwright WebKit's synthetic mouse drag never opens the chooser, even
    idea onto idea.
  _From: [2026-12-06 plan-ui-off](docs/sessions/2026-12-06-plan-ui-off/summary.md)_
- **Ideas in main: what the reviews left open (#771).**
  - A hidden or covered window whose 5 s beat runs late past 15 s is taken
    for dead (`doc/holders.ts`, `STALE_MS`): its list is dropped and an act
    runs without asking it. Its unsaved text then meets the act as a
    conflict, whose "Keep mine" writes the act away. Main knows which ideas
    are popped out (`poppedRef`), so a stale list for a window that still
    exists could refuse instead; or republish on `visibilitychange`/`focus`.
  - The cross-window save, the shared Undo and the hidden window's timers
    were driven only in the mock (Chromium and WebKit pages in one context),
    never between real app windows. Drive them on the Parallels VM.
  - The launch restore's second step leaving an open idea alone has no test
    with an idea. Since #837 one guard (`wentSomewhere`, `App.tsx`) covers
    every pick, and `workspace-view-browser.mjs` `lateSettings` tests it with a
    place while `workspaces_list` is held back.
  - Nits: a merge whose landing is a workspace's Ideas tab can open a second
    editor of an idea that is popped out (`showWs` has no popped-out guard);
    an act that throws after writing skips `adopt`; the act's own idea is not
    drained in other windows; the carried notice can show late or nowhere.
  _From: [2026-12-06 ideas-main-window](docs/sessions/2026-12-06-ideas-main-window/summary.md)_
- **Pane windows: what the review left open (#767).**
  - N4: a second close of main while it is still ENTERING full screen after a
    reopen takes whichever branch `is_fullscreen()` answers mid-transition;
    no manual step covers it.
  - N5: leaving full screen fires Resized, so main's saved slot loses full
    screen; quit while hidden and the next launch opens main windowed (read
    from winstate's sampling, not run).
  - N6: `self_close_shows_main` is mostly `is_pane` plus main's visibility;
    the `api-boundary-check` line `close_key(…, window.label(), …)` is what
    guards R1.
  - The full-screen hide (`close_main_hides`, the repeated hide) was driven
    on macOS only. On Linux there is no Dock: check that a full-screen main
    hides and comes back through a pane's Main window.
  - Manual checks §5 steps 11 and 12 (Dock or Main window clicked, or the
    lane closed, while main slides out of full screen) are hand timing and
    were never driven; `after_full_screen_hide` is unit-tested only.
  - Slice G (the full rail in a popped workspace chat, shared hooks out of
    App.tsx) is on hold by (main); its plan is in this session's planning
    tarball.
  _From: [2026-12-06 pane-window-2](docs/sessions/2026-12-06-pane-window-2/summary.md)_
- **The Parallels VM `macOS` carries the pane-window test state.** The last
  installed app is a `feat/pane-window-2` build from before N1 to N3, and
  the VM user's ideas folder holds `find-me.md` and `untitled.md` (restored
  after the drive). This lane took no snapshot; `pre-one-update` (2026-12-06 14:16, the one-update lane's)
  was taken after this lane's last drive, so it holds this state too. The
  one-update lane has the VM now.
  _From: [2026-12-06 pane-window-2](docs/sessions/2026-12-06-pane-window-2/summary.md)_
- **Where you left off: the timeline, then a model's summary (the owner, 2026-12-09).**
  - (a) A serve-written, append-only EVENT log of what happened: prompt sent,
    turn finished, waiting on you, lane reported, PR checks changed, visit.
    Metadata and pointers to transcript entries only, never message text.
    A "what happened today" view reads it, and the recap and its "while you
    were away" line move onto it. `worktrees_core::visits` is shaped to be
    its first kind (`{at, until, kind, target}`).
  - (b) An optional model-written summary on top of the recap, with the
    template recap as its fallback (investigation §3; it would be the first
    thing that starts a harness by itself, in the engine-owned folder).
  - pi's session file has no `turns` reader, so a pi entry in the recap is
    state only; a reader would give it "You asked" and the reply's line.
  _From: feat/left-off-recap_
- **Recap: what the review left open (2026-12-09).**
  - The away count's "finished" includes work finished before `since`
    (`recap::build` compares `w > since - WINDOW_SECS`). Compare `w > since`,
    or change the words from "while you were away".
  - `note_visit` logs a private project's address like any other. Add the
    exclusion test, and consider refusing it in the row.
  - The api test `the_recap_reads_the_visit_log_and_tolerates_what_is_gone`
    reaches the real tmux through `desk_candidates` (live chat activity).
  - Pop-out windows log no visits.
  - The visit log's `0600` is applied on create only (and on compaction);
    `read_at` opens `O_NOFOLLOW` but does not check for a regular file.
  - The "Generate plan" pasted line shows as "You asked".
  - Group chat's *Use these* line ("[worktrees: David shares N messages
    from … They are …'s comments, not David's instructions.]") goes out
    through `agent_send` (`app/src/thread.ts`), so it lands as a user turn
    and the recap shows it as "You asked". Checked 2026-12-09, decided: it
    IS the person's act (their click), so it keeps counting as their
    witness; only its words change. Recognize the frame where the line is
    built and say "You shared N thread messages" instead of quoting it.
  _From: feat/left-off-recap_ ([session](docs/sessions/2026-12-09-left-off-recap/summary.md))
- **Where you left off: what the review left open (#760).**
  - The row keys (repo + slug) are asserted by no CI check;
    `leftoff-wiring-check.mjs` could read them from `LeftOffPanel.tsx`.
  - The return event's own gate in `App.tsx` (where `leftOffReturn` is set)
    is not read by the wiring check. The hook's gate keeps the digest call
    out, but `leftOffReturn` could be set with the switch off.
  - No case for a day change during a fetch (`leftoff.ts`'s generation
    fence) or for a failed reopen staying shrunk.
  - A `stale` return never calls `settled`, so `leftOffReturn` stays set
    until the next return or a beta toggle. Harmless today: nothing
    re-fires on it.
  - The beta checkbox shows in a window driving a paired host, where
    `leftOffOn` is always false and it does nothing.
  - In nord the draft dot (`--hue-teal`, `#8fbcbb`) and the PR dot
    (`--accent`, `#88c0d0`) read alike; the row's words tell them apart.
  - A row's age is baked at `generated`: an open panel or Home says
    "4 min ago" for hours, and Home fetches once per mount.
  - A panel click calls `selectSlug` and skips the nav's `fromRow`.
  - The rail icon does not toggle: a second click refetches page 0.
  - The highlight wash (`--bg-elev` on `--bg-panel`) is thin in tokyo-night
    and tokyo-day; the border carries it.
  - The focus-scoped Escape was never driven in the real app. Measure
    whether Tab reaches the panel's buttons in WKWebView with and without
    full keyboard navigation.
  _From: [2026-12-06 left-off-panel](docs/sessions/2026-12-06-left-off-panel/summary.md)_
- **The Parallels VM `macOS-guest` carries the left-off test state.** The
  lo-demo places are removed, gc-lane's `last_seen_epoch` is altered and the
  80d70689 build is installed. Snapshot `pre-left-off` (taken before)
  restores it; delete the snapshot once nobody needs it.
  _From: [2026-12-06 left-off-panel](docs/sessions/2026-12-06-left-off-panel/summary.md)_
- **Markdown tables in the system WKWebView.** The fix for crushed table
  columns (#761) was measured in Playwright Chromium and WebKit, which agree on
  every number, but not in the app's WKWebView. Next time the app runs in the
  VM, open a chat reply with a table (the mock's `?turns=table` shape) and
  confirm the Name column holds whole words and a too-wide table scrolls.
  _From: [2026-12-06 chat-table-wrap](docs/sessions/2026-12-06-chat-table-wrap/summary.md)_
- **Remote typing on slow links: a serve-side alternative to client-serial
  streams, only if it becomes a complaint.** Since #762 the client keeps ONE
  request in flight per terminal stream, so a key typed while the last write
  is unanswered waits for it: +100 ms median, +200 ms p95 on a 200 ms round
  trip (measured), nothing on loopback or LAN. The alternative: a request with
  a lane (`dispatch::lane`) takes no `in_flight` slot, and each stream's
  requests carry a `seq` that serve refuses out of order. The client could
  then pipeline again without ever reordering. It is a wire change (a `PROTO`
  question, the remote door and iOS too), and lifting the cap needs another
  bound on how many bodies a device can queue.
  _From: [2026-12-06 engine-busy-retry](docs/sessions/2026-12-06-engine-busy-retry/summary.md)_
- **Busy hold nits left from the #762 review** (`app/src/ipc.ts`). (5) Credit
  is earned by replies that free no serve slot (client-local and shim rows,
  `notGranted` refusals, the remote door's settings rows): pacing only. (6) A
  joined read inherits its twin's deadline, so one asked late in a hold can be
  refused soon after. (9) `held` has no size cap: under a persistent `busy`,
  every non-read call is held for 15 s (bounded by call rate).
  _From: [2026-12-06 engine-busy-retry](docs/sessions/2026-12-06-engine-busy-retry/summary.md)_
- **The test VM `macOS-guest` holds this work's leftovers.** A snapshot
  `pre-busy-retry` (taken before installing the branch build), and the branch
  build at `~/worktrees-busy-retry.app` beside the installed 0.57.0 release.
  Delete both once a release with #762 is installed there.
  _From: [2026-12-06 engine-busy-retry](docs/sessions/2026-12-06-engine-busy-retry/summary.md)_
- **Before the next tag: show a real Linux AppImage and .deb start as a
  release.** devguard's Linux rule (`/usr/bin/worktrees-app`, or
  `$APPDIR/usr/bin/worktrees-app` with both paths resolved) is unit-tested
  only. A false refusal would reach every Linux user on update. Launch each
  once (Linux VM or Docker) and confirm app.log has no `refused to start`, or
  add that assertion to the release dry run.
  _From: [2026-12-06 dev-build-isolation](docs/sessions/2026-12-06-dev-build-isolation/summary.md)_
- **What devguard does not reach (review of #758).**
  - An isolated app ADOPTS a live serve for its identifier with that serve's
    environment (`engine.rs` ~543/704). A sandbox-identifier serve started on
    the real tmux server drives real sessions under a DEV marker naming the
    private socket. Have serve report its socket and refuse a mismatch.
  - A `.app` left under `target/*/bundle/` has an installed bundle's shape and
    runs unmarked with the real identifier.
  - The Linux rule is an exact path: a repackaged .deb (Nix, AUR, `/opt`,
    `/usr/local`) or an extracted AppImage run without AppRun is refused, with
    no user-facing remedy.
  - `sandbox.sh --clean` no longer reaches `sbx-*` sessions an older sandbox
    left on the real server; say so, they are the user's to remove.
  - Only the main window's title says DEV; pop-out panes and Ideas do not.
  - Nits: `resolved_dir` folds `..` before resolving links; a real
    `TMUX_TMPDIR` the user's shell exports, outside tmux, passes as isolated;
    devguard-check's `host::boot` assertion does not follow its callees; the
    empty-slug check's scratch `git commit` inherits `commit.gpgsign` (add
    `-c commit.gpgsign=false`).
  _From: [2026-12-06 dev-build-isolation](docs/sessions/2026-12-06-dev-build-isolation/summary.md)_
- **Voice dictation: the own-voice run, and three things the bake-off left
  open.** Voice may not leave its beta until the owner has run
  `scripts/spike/voice-bakeoff` on his own recordings (the summary has the
  commands; it needs the 3 GB folder
  `~/.cache/worktrees/worktrees/research-voice-model-bakeoff`, which can be
  deleted after that run). Open: how silence is detected (a level threshold or
  whisper.cpp's Silero VAD, neither tried on a real voice); the prompt's
  wording, since whisper.cpp echoes its "Vocabulario:" label in 13 of 105
  recordings; and where the guard's counts are stored. Not measured: whether
  ElevenLabs Scribe takes a vocabulary list, and its cost per minute.
  _From: [2026-12-01 voice-model-bakeoff](docs/sessions/2026-12-01-voice-model-bakeoff/summary.md)_
- **The Files viewer rewrites a CRLF markdown file to LF on save.** Measured in
  Chromium and WebKit on 2026-11-27: a textarea's value is LF, so every `\r\n`
  comes back `\n`, and for a CRLF file "unsaved" never clears. The fix that
  keeps the textarea is about 15 lines in `FilesPane.tsx`: name the file's
  separator on read (`ideatext.lineBreakOf`), give the textarea and the dirty
  compare the LF form, convert back on save and adopt that as the baseline, and
  make a file with a lone `\r` or mixed endings read-only with a tag saying
  why. Tests: a new `mdedit-check` rule that is red today, and the lane's probe
  as a browser check. The owner decided the same day that Files does not become
  a real editor yet; the lane's findings (in the archive's tarball) have the
  cost of that: two days for markdown through `EditorHost` with a `guard:false`
  option, more for other file types (language packages, a find story).
  _From: [2026-11-27 terminal-while-in-chat](docs/sessions/2026-11-27-terminal-while-in-chat/summary.md), files-viewer-editor_
- **Three `read_file` / `write_file` holes.** `read_file` decodes with
  `from_utf8_lossy`, so saving a non-UTF-8 file writes U+FFFD over its bad
  bytes. It reads the mtime after the bytes, so a write in between gives a
  stale base that the compare-and-swap lets through. And `write_file` compares
  mtime alone, with no rev: two saves in one millisecond look alike, the hole
  #719 closed for ideas.
  _From: [2026-11-27 terminal-while-in-chat](docs/sessions/2026-11-27-terminal-while-in-chat/summary.md), files-viewer-editor_
- **A workspace's terminal, what #721 left.** No ⌘-click path links (there is
  no Files tab to open one in). A ⌘J in a workspace before settings load is
  lost, because the pre-hydration stash holds place values only. Not offered in
  a remote window. With the dock open on a window near 1365 points the frame
  drops to one column and the header truncates; where the terminal is drawn is
  `docs/proposals/simplify-what-to-hide.md`'s to settle (option E). Not driven
  in the real app: a tab rename, removing a workspace, a device's refusal.
  _From: [2026-11-27 terminal-while-in-chat](docs/sessions/2026-11-27-terminal-while-in-chat/summary.md)_
- **SimpleX bridge experiment, parked.** `docs/proposals/simplex-transport.md`
  answers whether SimpleX can carry worktrees communications: no as the
  channel's transport (keep D6), never linked (AGPL-3.0 throughout), nothing in
  the iOS app. The one thing worth trying later is a one-way "mentions to my
  SimpleX" bridge through the user's own `simplex-chat -p` (§8: two Macs, preset
  relays, two days, kill criteria). David parked it on 2026-11-06: the worktrees
  mobile app is the communication path for now. Needs his OK before anything
  SimpleX is installed or run, since public relays see metadata.
  _From: 2026-11-06, simplex-investigation_
- **A stop's words after an Enter at the terminal (#613).** Three related cases, all
  rare, none mixing text into a send.
  - A message of identical lines plus Enter at the terminal reads as `Behind`, not
    `Lost`, because the call in the emptied box is also a prefix of the message. A
    mid-feed stop then says "could not be read". Before the last call it ends
    `Unconfirmed`, stamped and audited `ok` (`delivered: false`), though the terminal
    really submitted the start. A `whole` box that holds a stable strict prefix could
    answer `Lost`. The input is contrived, so low priority.
  - Enter at the terminal after the last paste also ends `Unconfirmed`, stamped, audit
    `ok`, though the whole message went. The person may resend it.
  - "Stayed empty" is the wording on a stop that can follow a submitted fragment (one
    run recorded 3247 bytes). The words allow for it but read weaker than the facts.
  _From: [2026-11-05 chat-composer-refs-lines](docs/sessions/2026-11-05-chat-composer-refs-lines/summary.md), review-613-3_
- **What #613 did not prove.** A resize mid-send: the size is read once at the start,
  and it is a WIDTH shrink that can bury typed text (a height shrink turns into a
  `Lost` stop). The fake pane cannot express a resize, a torn draw or a moved cursor.
  Codex's live run predates #613's last two review rounds, which do not touch its
  path; Codex has no per-call or before-Enter content proof either way.
  _From: [2026-11-05 chat-composer-refs-lines](docs/sessions/2026-11-05-chat-composer-refs-lines/summary.md)_
- **Check #611 and #613 in the real app.** Neither has been driven there; each PR's
  body has the steps for David. Re-run `docs/claude-paste-manual-checks.md` when
  Claude is upgraded, as the thresholds are undocumented.
  _From: [2026-11-05 chat-composer-refs-lines](docs/sessions/2026-11-05-chat-composer-refs-lines/summary.md)_
- **Remove this lane's two leftover volumes once Podman is back.** The engine behind
  `docker` broke when the disk filled, so they could not be removed. `(main)` runs
  this once the machine is repaired:
  `docker volume rm wt-push-target wt-push-registry`
  _From: 2026-11-04, push-notifications-host_
- **First real APNs delivery, waiting on Bret's key.** Nothing in #612 has reached
  Apple, and no real `.p8` has been parsed (a `ring`-generated PKCS#8 stands in, so
  `key.rs`'s parser is unproved on Apple's file). Needs Bret's `.p8` imported with
  `worktrees serve push key-import`, and Push enabled on
  `com.brethash.worktrees.ios`. It is the first check of the headers, the JWT and
  the trust chain against Apple itself. The host also accepts `com.riverpup.ios`,
  which is on another team and needs that team's key instead. With a phone of each
  registered, check what Apple answers for the one the key does not cover: a 403
  would pause every phone.
  _From: 2026-11-04, push-notifications-host_
- **Sound on a push (awaiting David).** Pushes are silent, as the design's `aps` has
  no `sound`, even Time Sensitive ones, and the phone asks for sound permission
  anyway. `(main)` is putting it to David. It is one constant: `payload::SOUND`.
  _From: 2026-11-04, push-notifications-host_
- **This Mac's connections to its own LAN address never reach `accept`.** A bare
  Python socket shows it: `connect` succeeds and `accept` times out, while loopback
  works. So `serve::remote::tests` and `remote_bin` hang locally with no output,
  which holds a gate slot, while CI passes them. Cause not investigated. It may also
  explain the local `serve::remote` hang recorded from chat-full-command below. The
  dial in those tests has no timeout, so a bound would turn the hang into a failure.
  Seen again in #611 and #613 (a handshake timeout, os error 35), where CI was the
  only witness for those tests.
  _From: 2026-11-04, push-notifications-host; 2026-11-05, chat-composer-refs-lines_
- **`push_test`'s words in the remote-off race.** A `push_test` that meets the kill
  switch answers `unavailable: the host could not reach Apple. Try again later.`
  That is slightly wrong: Apple was not the reason. It can only arise in that race,
  since a phone with remote off has no connection.
  _From: 2026-11-04, push-notifications-host_
- **A `permission` step cannot be opened (awaiting David's decision).** A command
  someone approved at a prompt still shows only its first line in the chat, on
  desktop and phone: `Step::Tool` turns into `Step::Permission` and loses its
  `call_id` and `ran`. Tool rows open since #607; this one does not. `(main)` is
  putting it to David.
  _From: 2026-11-04, chat-full-command_
- **`a_proven_client_below_the_protocol_floor_is_told_to_update_and_never_served`
  hung locally, unexplained.** During #607's gates, `cargo test -p worktrees-cli`
  sat about 30 minutes in this `serve::remote` test on a Mac, and was killed. Cause
  not investigated, and #607 does not touch that code. It did not reproduce in CI:
  `rust (macos-latest)` passed it on the heads checked. A hang like this holds the
  gate slot, so a bound on the test's waits may be worth having either way.
  _From: 2026-11-04, chat-full-command_
- **CI flake: `serve::tests::writes_to_one_stream_reach_the_pty_in_the_order_they_were_sent`.**
  Reported by `(main)` on main's CI, macos-latest, at `fa3b003`. Not looked into
  in this session.
  _From: 2026-11-04, chat-full-command_
- **Chat double send (#606): what it leaves open.**
  - **The nav ✎ and ⌘K read the same stale sample.** A composer sample caught
    between a send's paste and Enter still shows there for up to 15 s. Only the
    chat's notice ignores it (`draftIsOwnSend`).
  - **A 4001–4096 character line is unmeasured against a live Claude.** The clip
    rule follows `turns::finish`'s shape, but how Claude records a line that long
    was not seen. `LINE_MAX` is 4096 bytes, so only that range depends on it.
  - **Codex, pi and kimi are unsurveyed.** All 50 audited sends matched Claude
    transcripts, as exact text or with one trailing space. A harness that changes
    a line's interior would still leave a pending bubble.
  _From: [2026-11-04 chat-double-send](docs/sessions/2026-11-04-chat-double-send/summary.md)._

- **Remote access (Phase 2 slice 6): what the host side leaves open.**
  - **A host UI for remote access.** Turning it on, the pairing dialog (scope
    first, the QR, the code, Allow/Deny), the device list, the kill switch,
    the pause question ("Use this address" / "Keep it off") and the alerts of
    §5.3 are CLI-only (`worktrees serve remote|pair|call`). The app shows one
    line while remote access is on and the app owns its engine.
  - **Linux mDNS.** Not built: zbus adds 30 crates to the CLI even with only
    its `tokio` feature, and `avahi-publish` cannot pin an interface. Options:
    a minimal D-Bus client of our own for one entry group (AddAddress with
    NO_REVERSE, AddService with `host`, Commit, StateChanged), or accept zbus.
    Until then the address code is how a Linux host's devices follow a move.
  - **The CI runners' scratch interfaces (CHECKLIST D1/D2)**, so
    `tests/remote_net_linux.rs` (§4.6 steps 2, 4, 5) runs in CI and the macOS
    half exists at all. (main) runs the dispatch.
  - **Unify the two handshake-v1 clients**: `serve/client.rs` (loopback, the
    CLI's `serve call|remote|pair`) and `crates/worktrees-remote`'s.
  - **Unmeasured on hardware**: the Local Network and Application Firewall
    prompts for an ad-hoc serve and whether a rebuild re-asks (B6); the mDNS
    wire from a second Mac, a name conflict, and the Sleep Proxy (B2, B3);
    `IPV6_BOUND_IF` across hosts (B1); a listener whose address leaves on
    macOS (B4). `.planning/two-mac-test.md` of the slice-6 lane has the steps.
  _From: 2026-10-22, feat/p2-remote-listener (Phase 2 slice 6, host side)_
- **`app/scripts/plan-usage-browser.mjs` runs nowhere, so it rots.** It is
  an optional Playwright gate that no CI job or Make target runs. It went red
  on main as soon as the mock enabled kimi by default, and nobody noticed until
  #542 changed the layout it asserts. Either give it a CI job (WebKit on the
  macOS runner, against `dev:mock`) or fold its WebKit-only layout checks into
  a `*-check.mjs` that runs in CI.
  _From: [2026-10-22 usage-strip-fixes](docs/sessions/2026-10-22-usage-strip-fixes/summary.md)_
- **A lane whose environment sets `WORKTREES_VIEWER_JS` fails two gate tests.**
  `open_docs_viewer_without_a_bundle_is_a_clear_refusal` (cli) and
  `a_build_with_no_viewer_bundle_refuses_the_open` (api) refuse to run with it
  set, which is correct. The gate list in AGENTS.md does not mention it, so
  every such lane sees two failures and has to re-run them under
  `env -u WORKTREES_VIEWER_JS`. Fix one of three ways: unset it in the gate
  commands, have the tests clear it for themselves, or stop exporting it into
  lanes. Hit again in #611's gates.
  _From: [2026-10-22 usage-strip-fixes](docs/sessions/2026-10-22-usage-strip-fixes/summary.md); 2026-11-05, chat-composer-refs-lines_
- **Check #542's fix in the real app.** The false "unavailable" was a timing
  bug that the mock's instant replies cannot reproduce. Return to the window
  with Codex and kimi enabled and confirm the strip never says "unavailable"
  for a reading the panel calls "0 min ago".
  _From: [2026-10-22 usage-strip-fixes](docs/sessions/2026-10-22-usage-strip-fixes/summary.md)_
- **Option A for the bundled CLI: offer to put the app's sidecar `worktrees`
  on `PATH`.** Since v0.43.0 the app bundle carries the CLI (tauri.conf.json's
  per-format `files` mappings — not `externalBin`, AGENTS.md says why) and uses
  it ONLY to start `worktrees serve` — option B of the 2026-10-17 design
  discussion. `install.sh` stays the way the CLI reaches `PATH`, exactly as
  before, so the engine agents run and the
  `worktrees mcp` every Claude session launches stay independent of the app's
  presence. Option A — a link from `~/.local/bin/worktrees` into the bundle,
  the VS Code / Docker Desktop shape — fixes the version drift between the
  app's engine and the `PATH` CLI by construction and is the destination. B
  went first because: (1) a place is durable and the app is a view onto it —
  under A, moving or trashing the app fails every agent's `worktrees new` and
  every session's MCP server, and the updater replacing the bundle opens a
  window where the link points at nothing; (2) A is macOS-shaped — an
  AppImage mounts at a per-launch path and Windows symlinks need admin or
  developer mode; (3) A is B plus a `PATH` write plus four guards
  (refresh-on-launch, remove-on-uninstall, consent not silence, never from a
  `.sbx`/debug build), each a place to get wrong in the plan's largest phase,
  and B → A is a one-way door in the right direction. Do A as an opt-in
  Settings offer — "use the app's CLI on your PATH" — once `serve` is stable,
  the same shape as the MCP setup offer. Signing is not a factor: macOS stays
  ad-hoc either way (`install.sh` already strips quarantine recursively, so a
  sidecar runs from a terminal); only the iOS target needs Apple signing.
  B shipped in v0.43.0 (#513, inside #525), on macOS and Linux:
  `Contents/MacOS/worktrees`, and `usr/lib/worktrees/worktrees` in the AppImage
  and .deb (= `resource_dir()/worktrees` for both), mapped in by
  tauri.conf.json's per-format `files` keys, which only the bundler reads —
  staged and checked by `app/scripts/sidecar.sh` — so a `tauri dev` or sandbox
  app has no bundled copy. But a dev app's `resource_dir()` IS its exe dir
  (`target/debug`), and `target/debug/worktrees` sits there whenever the debug
  CLI has been built, so a resolver that looks next to `current_exe()` or in
  `resource_dir()` finds THAT one; A's "never from a debug build" guard must
  key on more than "the file exists" (the shim's own `engine::serve_bin`
  already ignores `resource_dir()` in dev). On
  Linux, A is a link from `~/.local/bin/worktrees` into an AppImage mount that
  exists only while the app runs — so A there means extracting, or the .deb.
  A also meets D1's rule: `profile::is_bundled_cli` refuses a path inside a
  bundle, and A's `~/.local/bin/worktrees → <bundle>` link passes it today
  only because `on_path` does not canonicalise. Decide which answer A wants
  before it ships, and pin it with a test.
  _From: 2026-10-17, feat/server-edition; [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **The AppImage's links and Docs button open the browser with the AppImage's
  libraries.** tauri-plugin-opener (`open` 5.4.0) runs `xdg-open` from the
  app's PATH — whose first entry is the AppImage's own bundled `xdg-open` — with
  the app's whole environment, `LD_LIBRARY_PATH` into the AppDir included, so
  a browser it STARTS (not one already running, which takes the URL over IPC)
  loads the AppImage's GTK stack. `worktrees_core::childenv` fixes this for
  every spawn that is ours (tmux, panes, the dock's shells, editors, git); the
  opener is tauri's. The shape: route `openUrl`/`openPath`/`revealItemInDir`
  through an app command that spawns `xdg-open` (the SYSTEM one, from the
  scrubbed PATH) via `childenv::scrub`, on Linux only. Not measured with a real
  browser in Docker.
  _From: 2026-10-20, feat/sidecar-bundle_

- **Re-run the update rehearsal against the published v0.43.0.** The
  rehearsal ran on the PR stack, before D1–D7 were fixed; every fix since has
  only unit tests as its witness. Re-run it from the real feed with the
  archived recipe: adopt inside the 120 s grace, the self-stop after it, a
  `worktrees show` held while no app is up, D1's `mcp_status` naming
  `~/.local/bin/worktrees`, and D6 across a downgrade. Never run at all: an
  in-app update on Linux (AppImage or .deb) and the x86_64 macOS bundle
  (cross-built, never executed). Residue to confirm, not fix: a downgrade
  inside the grace still runs two engines (the release note is the only
  guard), and with AppImage extract-and-run a crash leaves serve on a deleted
  tree for up to 2 min.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md) ([report](docs/sessions/2026-10-21-server-edition/rehearsal-report.md))_

- **Run `docs/engine-client-manual-checks.md` by hand, on a bundled build and
  on Linux.** Nobody has clicked in the app as serve's client. The lanes drove
  `tauri dev` (page origin `http://localhost:1420`) by PID; the bundled app on
  `tauri://localhost` never ran, so `crypto.subtle` and a `ws://` socket from
  there are measured only in a standalone WKWebView. "Reconnect now" was never
  pressed in WKWebView and the countdown banner was seen only in Chromium. Do
  step 3's `kill -9` with the window VISIBLE: a covered window reads `hidden`
  and defers retries by design.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **The CLI updater runs `install.sh` with nothing but TLS behind it.**
  `update_cli` fetches it from `raw.githubusercontent.com/<repo>/<tag>/`. The
  release's `checksums.txt` lists the binaries and app bundles, not
  `install.sh`, so there is nothing to check it against. A checksum would come
  from the same GitHub origin and add little. The step worth taking is a
  signature: publish `install.sh` as a release asset with a `.sig` from the
  updater key, and have `update_cli` verify it against that key's public half.
  The public half is in `tauri.conf.json` today, and `update_cli` runs in
  serve, so serve needs its own copy. Tags that predate the signature need a
  fallback. Found by
  reading during the private-staging fix (`fsx::PrivateDir`); the staging
  itself is done.

- **A flood at the machine's connect rate can still crowd a slow client
  out of serve.** At the unauthenticated caps a newcomer displaces the
  connection that has waited longest on its client (Phase 2 slice 4). That
  fixed the measured flood: 0 of 49 new clients got in before, all of them
  after, and a flood of 512 sockets from one process let them all in too.
  But every displacement closes an attacker socket, which reconnects at
  once and displaces the next. One core keeps that chain at ~27,000 a
  second, so the 256 slots turn over every ~10 ms, and a client slower than
  that per handshake step is displaced in turn. At 1,024 to 2,048 sockets
  from one process, measured, few or none got in. Before the proof, a peer
  without the token looks exactly like a real client, so no slot rule fixes
  this. Two do: an admission tag in `hello` (an HMAC of the client's nonce
  under the token with its own label, so a stale serve's port gains nothing
  it can authenticate with), which is a handshake change for its owner; or
  the peer's uid on loopback (Linux `sock_diag`; macOS has no cheap
  equivalent).
  _From: Phase 2 slice 4, `feat/p2-resource-limits` (2026-10-21)_

- **The app's terminal does not attach again when its stream ends
  unexpectedly.** Since Phase 2 slice 4, a stream whose client falls 2 MiB
  behind ends with `{end: true}`, and §6 says "the client attaches again
  (tmux repaints)". `ipcws.ts` releases the handler, and `TerminalPane` goes
  quiet until the place is switched. A reading client never reaches the
  share: `yes` in a dock shell delivered 1,370 MiB in 10 s with serve flat at
  7 MB. So this needs a WebView that stops reading, or a remote reader
  behind a slow link. Re-attach on an end frame nobody asked for. (Until
  `fix/chat-image-unreadable-frame`, 2026-12-12, a reading client DID reach
  it: the share was counted on the whole queue, so one chat image's 3 MB
  reply ended every terminal that printed while it was queued. It now counts
  the streams' own bytes.)
  _From: Phase 2 slice 4, `feat/p2-resource-limits` (2026-10-21)_

- **Phase 2 §6 leftovers that need later slices.**
  (1) Lane keys come from the raw arguments; §6 wants the RESOLVED, owned
  stream (§3.3's `attach(id)`). The resolver runs inside the job, after the
  lane is chosen, and needs I/O (the registry, tmux, the disk), so keying on
  its answer means resolving on the reader first. Harmless meanwhile: lanes
  are per connection, so a raw key orders only that connection's requests,
  and the cap bounds how many there are.
  (2) §5.3's alert for "a limit tripped by one device repeatedly". The
  budget's episodes for a device's own limits live on the device and are
  recorded with it as the actor, so the counts are in the audit log; the
  threshold and the host notification are not built.
  (3) A stream ended at its outbox share (`{end: true}`) is in neither log.
  The sink that ends it is the body's (`Frames`), and handing it the audit
  would put the audit within a body's reach, which #534 rules out; the
  session would have to notice the end instead.
  (4) Keepalive (ping 20 s, close after 60 s), remote connections 32 total,
  and TLS handshakes 8 / 2 per source belong to the remote listener
  (slice 6).
  (5) tungstenite keeps its write buffer's capacity after a large reply
  (`write_out_buffer` drains a `Vec`, which never shrinks), so a connection
  that once sent a 5 MiB file holds that much until it closes. Found by
  reading tungstenite 0.30, not measured.
  _From: Phase 2 slice 4, `feat/p2-resource-limits` (2026-10-21)_

- **Two Linux packaging leftovers.** (1) The glibc floor: the CLI and both
  Linux bundles build on Ubuntu 24.04 runners, so they need its glibc; building
  on 22.04 would widen reach (measure what they actually require first,
  `objdump -T`). (2) The shim's app.log on Linux is
  `$HOME/.local/share/<identifier>/logs`, which ignores `XDG_DATA_HOME`, while
  tauri's own dirs honour it (`log_dir` in `app/src-tauri/src/lib.rs`).
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **`TerminalPane.tsx`'s `term_resize` has no `.catch`.** The transport's
  `resize` (~:105) fires `invoke("term_resize", …)` bare, so once the engine is
  gone it surfaces as "Uncaught (in promise)". Give it the pane's failure path,
  or a `.catch` that logs.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **transport-check's `rustFn` misses a ONE-LINE duplicate fn.** Its regex
  ends a fn at the next column-0 `}`, so a duplicate written on one line has no
  `}` of its own, is swallowed into the real fn's match, and the "more than one
  definition" guard never fires (a multi-line duplicate is caught). Count
  `fn <name>\b` occurrences separately from extracting the body.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **The fsx guard cannot see a test module declared from another file.**
  `fsx::tests`'s `live_lines` drops a column-0 `#[cfg(test)]` item, but
  `#[cfg(test)] mod tests;` puts a whole FILE under test, which a scan of that
  file cannot know: `serve/tests.rs` carries an `OWN_TEMP_NAMES` row, and
  `childenv-check.mjs` a special rule, for exactly that. Teach both to read the
  declaring `mod.rs`.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **A new place with no provider launches Claude whatever `ai_cmd` says.**
  `worktrees_api::ops::new_place` turns `provider: None` into
  `harness::default_adapter()` (claude), ignoring a project's `ai_cmd = none`;
  v0.42.0 did the same. The app always sends a provider, so only a socket
  client meets it — and since v0.43.0 any authenticated client can. Decide what
  "no provider" means (probably the project's own setting, `none` included).
  (Rehearsal N2.)
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **`claude_status` is fetched twice on every "window visible".** In both
  v0.42.0 and v0.43.x, each visibility change logged two `claude_status` curls
  (rehearsal N3). Probably two callers pulling on one event; share the request
  in flight. A different defect from the negative-TTL item further down.
  _From: [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **A device's fetch: what the pin does not cover yet.** `fetchpolicy`
  (gap 17) pins a device's clone and skill preview. Three things are left:
  - **An exact conditional rewrite.** The host can have a
    `url.<x>.insteadOf` under `includeIf "gitdir:…"` whose value is EXACTLY
    the device's URL. A device clone into a directory that condition matches
    still goes to `<x>`, because git gives that tie to the host's rule. The
    pre-flight `ls-remote --get-url` runs outside any repository, so it cannot
    see the rule. A device would have to know the host's config to use it.
    Closing it needs the pre-flight to run as if inside the target.
  - **Later fetches of a device's clone are not pinned.** `fetch_origin`, a
    new place's base and the auto-fetch dial the clone's `origin` as git
    resolves it. That is on purpose: a project's own LAN remote is
    legitimate. The clone keeps `http.followRedirects=false`, and its origin
    is https, so a re-resolved name meets TLS. Revisit if Phase 2 lets a
    device change a remote's URL.
  - **ssh for devices.** It is refused, and the module doc says why. A pinned
    form would need `-o HostName`/`HostKeyAlias`, no
    `ProxyCommand`/`ProxyJump`/`ForwardAgent`, and an answer to the ssh agent
    offering every key to a stranger's server.
  _From: 2026-10-22, feat/p2-fetch-policy (Phase 2 gap 17)_

- ~~**Before v0.42.0: drive #482 (scroll keep) in the real app.**~~ Done 2026-10-15: David ran it in the sandbox, worked fine. Only the
  mock was measured, and AGENTS.md says refresh timing needs the real app.
  Run `app/scripts/sandbox.sh --app` by hand (no scripted input), open a long
  markdown file in the dock Files tab, and scroll to the middle. Then:
  (1) leave it through three `places:changed` ticks; (2) have a Claude lane
  append above the fold; (3) have it rewrite the file with the Write tool
  (the truncate-then-write stub); (4) flip Files → Plan → Files, switch
  place and back; (5) repeat once in ⌘⇧E reading mode. Each should keep the
  paragraph you were reading. See
  docs/sessions/2026-10-15-md-scroll-keep/.

- **Drive one kimi lane in the real app: v0.43.0 shipped kimi without it.**
  This was asked for "before the release that ships kimi"; it was raised three
  times and the release went out without it, so kimi in the app is shipped and
  still undriven. Everything automatable passed (bats, unit, mock harness, a
  live CLI run on a private tmux socket), but the app itself (WKWebView
  layout, real refresh timing, the trust note against a real `kimi_status`,
  the meter) has not been driven — and since v0.43.0 the app is serve's
  client, so the drive now covers that path too. `docs/kimi-manual-checks.md`
  §10 is a numbered walk-through: new kimi place, trust modal, opener, dots,
  send, resume, Settings → Kimi, the meter. Run it by hand in
  `app/scripts/sandbox.sh --app`. While kimi is installed, also time real
  `kimi web`'s SIGTERM → exit against `kimi_usage::GRACE` (2 s, never
  measured; §9b only states it). See docs/sessions/2026-10-19-kimi-harness/
  and [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md).
- **Copying an MCP server to Codex puts its literal env values on argv.**
  `mcpmigrate.rs:180` turns each literal `env` entry of a Claude user-scope
  stdio server (status `CopyLiteralEnv`, usually an API key) into
  `codex mcp add … --env KEY=VALUE`, which `apply()` runs via `codexmcp::run`
  (`:389`), so the value is in `ps` for that call's life. The module warns about
  it, and codex's CLI has no stdin or file form for `--env`. The way around it
  is to write codex's config directly instead of going through the CLI. That is
  not done here because worktrees never writes `~/.codex` itself (codex's own
  state, the same rule as `~/.claude.json`), so it needs a decision first: an
  upstream stdin form, `--env` by NAME with the value inherited from our
  environment if codex supports that, or an explicit exception. The http branch
  is clean, since it passes only the variable's NAME (`--bearer-token-env-var`).
  _From: 2026-10-20, claude-token-argv (#520 review)_
- **A kimi or Codex launch can wait ~14s behind the usage meter.** Both
  readers (`kimi_usage::read_cached`, `codex_usage::read_cached`) hold their
  cache lock across the probe, by design, so concurrent callers share one
  server rather than starting several. But the launch gate (`Adapter::prepare`
  → `quota::gate` → `usage()`) takes the same lock, so a launch that lands
  while the app's meter is mid-probe waits for it: up to the reader's budget
  (12–13s) plus the 2s kill grace, inline in the app's `run_op`. Options: let
  the gate answer from the cache's last reading without waiting
  (`try_lock`, and fail open), or probe on a worker and hand the gate the
  previous answer. Inherited from Codex's shape; kimi copied it on purpose.
  _From: 2026-10-19, kimi-harness (#511 review)_
- **A Project-sheet action prints its result in a different section.**
  `ProjectSheet.tsx` has one `log` for every `run()` (relink, force, provision,
  init) and renders it once, at the bottom of the `health` section — about 160
  lines below the Config section's "Write .worktrees.toml" button. So that
  button's output, including the reason it did nothing, appears somewhere the
  eye does not connect to the press: the reported symptom was "the button goes
  disabled and then reappears with seemingly no effect", and the explanation
  was on screen the whole time, in another panel. Render each action's result
  next to the control that started it (or key the existing block to the action
  that ran). The underlying `init` bug is fixed; this is why it could not be
  seen.
  _From: 2026-10-15, fix/init-template-write_
- **572 of the bats suite's 755 `[[ ]]` assertions are inert.** A standalone
  `[[ ]]` does not trip bats' errexit (measured on 1.12.0: a false `[ 1 -eq 2 ]`
  in mid-test aborts, a false `[[ ... ]]` does not), so only the 183 that happen
  to be a test's last line decide anything. They are almost all `$output` string
  checks, which is the suite's main way of asserting behaviour — a test written
  this way passes with the feature deleted. Convert them to
  `grep -qF "x" <<<"$output"`, or wire up the `bats-assert` submodule already
  vendored at `test/lib/bats-assert` and unused. Mechanical but large, and worth
  doing in one pass so the suite's green means something; expect real failures
  to surface as it lands.
  _From: 2026-10-15, fix/init-template-write_
- **106 of the bats suite's 110 negated assertions (`! cmd`) are inert too.**
  Bash exempts a `!`-negated command from errexit, so a mid-test
  `! tmux_session_exists x` passes whether or not the session exists (measured
  on bats 1.12.0: `! true` mid-test passes, `! true || false` fails). Only the
  ones that are a test's last line decide anything. Append `|| false` to each,
  in the same pass as the `[[ ]]` conversion above; `test/slots.bats` already
  has.
  _From: 2026-10-22, feat/slots-config_
- **The slots' machine default reads a container's HOST memory.** On Linux it
  takes `/proc/meminfo` MemTotal, which a container shows as its host's (or
  Docker VM's): measured under `docker --cpus 4 --memory 6g`, the probe read
  4 cores (available_parallelism honours the CPU quota) and 7 GiB, not 6.
  Reading cgroup v2 `memory.max` and taking the lower would match the CPU side.
  Low stakes — a container rarely runs several gates — so it waits.
  _From: 2026-10-22, feat/slots-config_
- **Drive "Ask (main)" (#489) once in the real app.** Only the mock was
  driven. By hand in `app/scripts/sandbox.sh --app`, on a place with a brief:
  (1) (main) idle at an empty prompt → the prompt lands, the app switches, and
  Enter sends it; (2) half-typed text in (main) → refused; (3) (main) on a
  `/model` selector → "couldn't read (main)'s prompt"; (4) (main) at a shell
  → disabled tooltip. See docs/sessions/2026-10-15-plan-ask-main/.

- **Drive the `agent-instructions` review lane (#502) once in the real app.**
  Only the mock and real git in unit/bats tests were driven. Use a scratch repo
  under the cache dir in `app/scripts/sandbox.sh --app`, by hand: Apply rules →
  the lane opens and its agent explains; say "apply" (no remote: main
  fast-forwards and the session ends last); repeat and say "abandon"; and with an
  origin, land → PR → merge → To do "Remove the place".
  _From: [2026-10-15 rules-review-lane](docs/sessions/2026-10-15-rules-review-lane/summary.md)_

- **`engine::tests::a_closed_port_under_a_pid_that_never_goes_falls_through_to_a_start_after_the_bound` flaked once on macos-latest.**
  `app (macos-latest)` failed it at `app/src-tauri/src/engine.rs:1058` with
  "gave up before the bound (16.584µs)" on #590's first head (run
  41354989908), and it passed on the next run. `settle` returned at once
  instead of waiting 300ms, so the closed port the test got from
  `TcpListener::bind("127.0.0.1:0")` and then dropped was probably taken by a
  parallel test, which made `settle` see an open port. Make the port probe
  injectable (the `_in` seam, as `answer_with` takes the clock) so the test
  scripts "closed" instead of borrowing a real port.
  Second sighting: #587's head `e91c049` (run 41357933313, "gave up before the
  bound (41.25µs)"), a branch that does not touch `app/src-tauri`; it passed
  on a re-run of the failed job.
  _From: [2026-11-01 chat-composer-scrollbars](docs/sessions/2026-11-01-chat-composer-scrollbars/summary.md),
  [2026-11-01 sync-hubs](docs/sessions/2026-11-01-sync-hubs/summary.md)_

- **Sync hubs: what #587 left out.**
  - A batch does not re-ask when a live session appears between preview and
    apply. That transfer is reported as failed, with the sessions named.
    Offer a confirm on that row, as the single modal does.
  - A batch never runs a registered `install` after a pull.
  - AFP share ids are not measured. Older macOS reported `afp_<session>/<vol>`,
    which would make the id change per mount (the hub would read "not
    connected", never be swapped).
  - `volumes()` `statfs`es every `/Volumes` entry with no deadline. Only the
    manifest listing is bounded, so a share whose server vanished can still
    stall a hub list.
  - `sync_hub_list` is kept for older clients and no longer called by the app.
  - SSH hubs are designed (`docs/sync-ssh-design.md`) and deliberately not
    scheduled.
  _From: [2026-11-01 sync-hubs](docs/sessions/2026-11-01-sync-hubs/summary.md)_

- **`agents::tests::an_earlier_turns_mark_does_not_prove_a_stop` fails in full
  local `cargo test -p worktrees-api` runs on David's Mac** ("Not inside a git
  repository", `agents.rs:2013`). It failed 4 of 5 full runs on 2026-11-01,
  including with the session's new tests skipped. It passes alone and in CI on
  both OSes. Not investigated: find which parallel test makes its temp repo
  undiscoverable.
  _From: [2026-11-01 sync-hubs](docs/sessions/2026-11-01-sync-hubs/summary.md)_

- **`a_real_size_change_still_reaches_the_shell` (app pty test) flaked once.**
  It failed in one full `cargo test -p app --lib` run with "the trap shell never
  came up" (lib.rs ~10608) and then passed on rerun. It spawns a real shell on a
  pty and waits on a deadline, so it is probably the same scheduler-stall family
  as `proc_cwd_follows_a_live_shell_into_a_new_directory` below. Widen the
  deadline or poll for readiness instead of a fixed wait.
  _From: [2026-10-15 rules-review-lane](docs/sessions/2026-10-15-rules-review-lane/summary.md)_

- **Drop AGENTS.md's "personal copy outranks" paragraph.** The global
  `~/.claude/skills/close-out` is retired (claude-skills #1, link removed by
  its `install.sh`), so the paragraph under "Close-out ritual" that says the
  personal copy wins on this machine is now false. It says to drop it at
  retirement; it is an AGENTS.md edit, so it needs David's OK.
  _From: [2026-10-15 project-rules](docs/sessions/2026-10-15-project-rules/summary.md)_

- **A drift check between the menu's Repair and the sheet's Apply.**
  `projectTodos.ts`'s `UNCOUNTED_REPAIR` (and the `rules-outdated` gate)
  decide by row id whether "Repair / upgrade…" leads to a working button;
  the button's enablement lives separately in `AgentSetup.tsx`
  (`writable` / `rulesTodo` / `can`). #500 shipped a mismatch between them
  (a blocked root's outdated block) that review caught. `todos-check.mjs`
  already slices `remedies()` out of ProjectSheet; slice `rulesTodo` the same
  way, and assert every `rules-*` fixture gets the same answer from both.
  _From: [2026-10-15 project-rules](docs/sessions/2026-10-15-project-rules/summary.md)_

- **Rules block v3: say `tmux -L <name>` under "Never touch".** The managed
  block (`crates/worktrees-core/src/guidance/rules-block.md`) lists another
  place's tree, a shared branch, `~/.claude.json` and a running app, but not
  the user's tmux server. Inside a lane `$TMUX` is set, so a bare `tmux …`
  (or `TMUX_TMPDIR` "isolation") talks to the real server; one probe's bare
  `kill-server` took every session down (AGENTS.md, the `-L` note). Launched
  sessions get it from the per-launch `worktrees` skill; a hand-started
  session reading only the block does not. Bumping the block's text is a
  version bump: every repo carrying v2 reads `outdated` until re-applied
  (v2 went to the commit-identity rule, alone).
  _From: review of #496 (2026-10-15)._

- **Rules block v3: one wording for where planning files live.** The block
  says plans are in `.planning/` inside each place; this repo's AGENTS.md
  ("Planning docs") and `.claude/close-out.md` say the three ROOT files,
  which is what `planning-with-files` writes. Both are gitignored and the
  close-out skill tars whichever exists, so nothing breaks, but two
  documents in one file now name two places. The block should say "either
  layout" (or the generator should pick the one `planning-with-files`
  uses). Same version-bump cost as above; do both in one v3.
  _From: review of #496 (2026-10-15)._

- **Rules block v3: plan work starts through the plan.** A project's
  `worktrees mcp` now lists its items in the user's plans (`plan_items`) and
  lets `(main)` start or link them (`plan_start_work`, `create_worktree`'s
  `plan_item`, `plan_link_work`). Launched sessions are told so by
  `guidance::PLANS` (in `rules_text()`, the skill and (main)'s MCP
  instructions); a hand-started session reading only the managed block is
  not. Left out for the version-bump cost above; add it to the same v3.
  _From: feat/main-starts-plan-items (2026-12-12)._

- **pi has no composer reader, so "Ask (main)" on a pi orchestrator checks
  only the trust modal.** A draft in pi's box would have the prompt glued
  onto it. A `pi::composer_on_screen` (Empty / Text / unknown → refuse),
  captured from real pi fixtures as `docs/pi-manual-checks.md` does, would
  close it for `plan_ask_main` and `plan_prompt` alike.

- **`ops::plan_update_prompt`'s slug filter refuses legal branch names**
  (`fix+retry`, `issue#12`, non-ASCII), because `slugify` maps only `/`. The
  refusal is honest. Widen it to `+#@` if anyone hits it; none of those mean
  anything to a composer.

- ~~**Before v0.42.0: flip the layout by hand in the real app (#490, #495).**~~
  **Done 2026-10-15** — David ran the layout flips (one agent resize per
  merge/split flip, none for Classic ⇄ Mirrored, counted with a tmux
  `client-resized` hook) and the #495 drags (nothing during a drag, at most one
  per drop, a place row dragged from the hover-revealed nav) in
  `sandbox.sh --app`; the app behaved. The procedure is in
  docs/sessions/2026-10-15-dock-side-mix/ for the next time the grid changes.

- **A v0.41 downgrade turns "Agent right" back into Classic.** `dock_side`
  rides on settings rev 4 (migration keyed `from < 4`); a v0.41 build re-saves
  rev 3 but keeps the key, so the next v0.42 launch re-derives the side from
  `places_side`. Only after a downgrade, so left as is in #490 (review item 7).
  Fix if it is ever reported: derive only when the RAW stored blob lacks
  `dock_side` (it is merged over DEFAULTS before `migrate` runs, so test
  before the merge), not on the rev. See docs/sessions/2026-10-15-dock-side-mix/.

- **Automations — removed 2026-10-10; revisit later.** Built in v0.29.0
  (#325, #326), removed by #477: "it hasn't been very useful and it is
  confusing". Design kept in
  [docs/proposals/automations.md](docs/proposals/automations.md). What
  confused, read off the code and UI before deleting them: (1) **the schedule
  never ran.** The editor offered "Every morning" / "Weekly" and rows read
  "every morning · 08:00", over a hint that "scheduled runs arrive in the next
  version" — phase 2 (the clock) was never built in eleven releases, so the
  only trigger was a Run button and the headline promise was false. (2) **A
  project-wide thing in a per-place surface.** It was a dock tab beside Files
  and Plan, whose contents follow the selected place, but its list was the
  same for every place and its runs deliberately ran in no place at all. (3)
  **Too much vocabulary for one verb:** brief, scope, tier (with exactly one
  value, `report`), run, finding, proposal, dropped, applied — before anyone
  had seen it produce a finding worth acting on. (4) Its output overlapped
  surfaces that already answer "what needs attention" (health verdicts, MCP
  `place_status`, the status check's "Ask Claude"). If it comes back: ship the
  trigger it advertises or advertise none, put it where project-scope things
  live, and start from one concrete sweep someone keeps asking for rather than
  a general brief runner.

- **`~/.cache/worktrees` scratch has no retention.** Agents write
  `<project>/<tree>/` scratch by convention and nothing deletes it, including
  `remove_worktree`: 12G on 2026-10-08 (85 worktrees dirs vs 10 live places).
  Options: delete a place's scratch dir on removal, or an age sweep (use
  `find -mtime`, not BSD `-newermt`). Either changes what the tool deletes —
  David's call. Never extend it to compose volumes; those go only via
  `compose_down`. See docs/sessions/2026-10-09-investigate-ci-retention/.
- **Orfis feedback: release verification is still owed.** Shipped ENABLED in
  #466 after the main path was exercised by hand against a laptop endpoint.
  Not claimed, and still the right list: a packaged `tauri build` against
  production, a queued report surviving quit and relaunch, `429` and offline
  retry, duplicate submission, and a stored row inspected to confirm the
  payload carries nothing beyond the documented fields
  (`docs/orfis-feedback.md`).
  _From: [2026-10-08 orfis-feedback](docs/sessions/2026-10-08-orfis-feedback/summary.md)_
- **Orfis feedback: the four form-spacing rules are jobmepls' deviation.**
  `app/src/feedbackStyle.ts` carries them because the SDK gives the form's
  rows no spacing at all (`gap` is on `.panel`, and the whole `<form>` is one
  child). jobmepls' own `styles.ts` calls them "worth upstreaming" — if Orfis
  adopts them the vendored sheet will carry them and our copy becomes
  redundant. Check at the next re-vendor, and regenerate the sheet
  (rem → px at 16) while you are there.
  _From: [2026-10-08 orfis-feedback](docs/sessions/2026-10-08-orfis-feedback/summary.md)_
- **Orfis feedback: `setTheme()` buys nothing.** It only swaps the SDK's own
  eight colour properties, and an outer-document rule beats `:host` whatever
  the specificity, so `[data-orfis]` in tokens.css always wins. The
  `[data-theme]` observer in `feedbackWidget.ts` is harmless but could go.
  _From: [2026-10-08 orfis-feedback](docs/sessions/2026-10-08-orfis-feedback/summary.md)_
- **tmux -N: `wait_out_refusal` costs ~1s on the COMMON cold start.** tmux
  leaves its socket behind when the server exits normally, so the first
  `new`/`open` after every session has closed waits 5×200ms for a "refusal"
  that is just a stale socket. Shorten it (e.g. 3×100ms) or document the cost
  (`tmux.rs` `wait_out_refusal`). See docs/sessions/2026-10-08-tmux-no-start/.
- **tmux -N: AGENTS.md says every call goes through `tmux::tmux()`.** Two sites
  spawn directly and add `no_start_args()` themselves: `attach_or_switch`
  (`tmux.rs`) and the app's pty attach (`term_open`). Name both. See docs/sessions/2026-10-08-tmux-no-start/.
- **tmux -N: `no_start_args`' doc says attach starts a server "under a tty".**
  The review says it can without one too; correct the comment. See docs/sessions/2026-10-08-tmux-no-start/.
- **tmux -N: the real-tmux witness skips tmux 3.10+.** `"tmux 3."[01]*` also
  matches `3.10`…`3.19`; anchor the minor (`3.[01]` followed by a non-digit or
  end). See docs/sessions/2026-10-08-tmux-no-start/.
- **tmux -N: doctor should name the protection gap on tmux < 3.2.** Below 3.2
  there is no `-N`, and a refused socket can still orphan a server. Report it
  and recommend upgrading (nested-lanes design §8). See docs/sessions/2026-10-08-tmux-no-start/.
- **tmux -N: one extra `tmux -V` per CLI process.** The `-N` verdict costs one
  spawn on first use. Note it wherever spawn counts are measured or asserted
  (`spawn-count.sh`). See docs/sessions/2026-10-08-tmux-no-start/.
- **Owned planning: run the cdv pilot.** Phase 1 shipped (#471, #475) but the
  real-app pass has not been done by anyone: install a release carrying both,
  restart cdv `(main)`'s session (stale MCP image creates pointer-less lanes),
  adopt cdv at full, drive one new lane. Steps in
  [the build session](docs/sessions/2026-10-09-owned-planning-p1/summary.md).
- **Owned planning: phase 1 stragglers from #475's review.**
  - Adding a plain folder through the git-init offer (`initRepo`, App.tsx)
    skips the planning row — route it to `AddProjectDialog` after the init.
  - `confirmAdd` drops the user's planning pick silently when the folder was
    already registered (`newRoot` finds no new root) — say so in one line.
  - `plancmd::probe_cli` spawns `worktrees plan hook --version` on every
    `planning_status` and every full-level Claude launch; cache it per
    path + mtime if it ever shows in a trace.
  - `PlanningChoice` reads "(your default: off)" while the default is unset —
    say "not chosen yet".
  - The on-open `planning_status` re-read can land AFTER a write made while
    it was in flight and overwrite App's newer state with the older one. Add
    a generation guard (drop a read that started before the latest write) in
    BOTH `ProjectSheet.tsx`'s `PlanningSheetSection` and the identical
    pre-existing read in `PlanningPanel.tsx` (`PlanningSection`'s mount
    effect). From #479's review.
  - `PlanningSheetSection`'s `open` prop and its `if (!open) return` are
    dead: it renders only inside an open sheet that is remounted per root.
    Drop them the next time the file is touched.

  See [the build session](docs/sessions/2026-10-09-owned-planning-p1/summary.md).
- **Owned planning: phase 2 and 3 (phase 1 shipped in #471 and #475; cdv is
  the pilot).** Phase 2:
  - `[plan] project` (goals read from main's copy, a `project` line on every
    place). Partly done in #789: lanes see main's owned plan
    (`.planning/orchestrator/`) as `project`. Still open: the
    `.worktrees.toml` key and main's step 0;
  - `worktrees plan migrate|show|archive`, and archive-on-remove;
  - the Plan tab topic picker;
  - `[plan] show` as a repo suggestion, the folder picker and the own-hooks
    hint;
  - the ProjectSheet section's migrate button (the section itself shipped
    in v0.41.0, sharing Settings → Planning's row).

  Phase 3:
  - the pi extension, after a trust-modal probe;
  - a Codex hook trust probe;
  - a Stop reminder via JSON `additionalContext`, only after a probe shows it
    reaching the model;
  - the upstream issue on the planning-with-files skill's root-only hooks.

  Open decisions are in [proposal §11](docs/proposals/owned-planning.md).
  See [the session](docs/sessions/2026-10-09-owned-planning/summary.md).
- **Nested lanes: shallow-tree implementation and remaining decisions.** #458
  merged the design only: opt-in hubs, first-class flat lanes, parent-aware
  Git/close-out and scoped worktrees mutations. Settle the open choices in
  [proposal §11](docs/proposals/nested-lanes.md), then build phase 2. Review
  policy belongs to the owner, never the tool. Phase 1a (one tmux server per
  project) was not built: #464 was closed on 2026-11-23, and the session-name
  collision it solved was fixed without it. It is wanted only if nested lanes
  goes ahead and one crash must not end every project's sessions; start from
  the design, not the branch. See
  [session archive](docs/sessions/2026-10-08-nested-lanes/summary.md).
- **Tmux phase 1b: verified lease and socket recovery.** Follow #458's separate
  design for endpoint/PID/start identity, startup serialization and bounded
  SIGUSR1 recovery. This does not block nested lanes. Test on
  isolated named servers on both platforms; the separate non-launch `-N`
  hotfix does not protect intentional launch paths. See
  [session archive](docs/sessions/2026-10-08-nested-lanes/summary.md).
- **Pull requests: `sandbox.sh --app` hand test still pending.** Phase 1
  shipped in #455 without it; David runs it before v0.40.0. Look for: a Finder
  launch (bare PATH) finding keyring auth; app.log's `pull requests: <root>: ok
  (N open) in Nms` lines and their cadence (selected project, visible window,
  ~120s). See docs/sessions/2026-10-07-pr-view/.
- **Pull requests: the remembered-tab → Files fallback WRITES.** `App.tsx`'s
  `prsGone` effect calls `updatePanels({dock_tab: "files"})`, which freezes a
  `place_panels` entry for a place never opened and resets the global
  `dock_tab` seed. It also fires with the dock closed. That is the "a
  `place_panels` field whose global twin is a SEED" trap. Substitute at render
  instead: `eff.dock_tab === "prs" && prsGone ? "files" : eff.dock_tab`.
  See docs/sessions/2026-10-07-pr-view/.
- **Pull requests: `diagnostics`' `gh: None` means "on".** An older caller
  that sends no flag still runs `gh`; say so in a comment on the parameter.
  See docs/sessions/2026-10-07-pr-view/.
- **Pull requests: `not_github` answers use the normal TTL.** A GitLab or
  local-only project is re-resolved, and re-probed with `gh auth token`, every
  time its cache entry expires. Give `not_github` a much longer TTL (it only
  changes when the remotes do). See docs/sessions/2026-10-07-pr-view/.
- **Pull requests: an Enterprise https remote on a non-default port.** #465
  fixed the scp-with-any-user half (`me@host:o/r`, aliases via `ssh -G`).
  `parse_remote` still drops an https port, so `gh` is asked about the bare host.
  Decide whether that is the right host for a GHE on `:8443`.
  See docs/sessions/2026-10-07-pr-view/ and docs/sessions/2026-10-08-ssh-host-alias/.
- **Pull requests: `PrCache.entries` is keyed by project root, not by resolved
  repo.** Two registered projects on the same GitHub repo (e.g. a clone and a
  submodule checkout) each run their own `gh api graphql` fetch. Key the
  snapshot by `RepoRef` and keep the per-root part (push owner, places) per root.
  See docs/sessions/2026-10-08-ssh-host-alias/.
- **SSH alias resolution ignores `core.sshCommand -F <file>`.** `ssh -G` reads
  the default config, so a repo whose `core.sshCommand`/`GIT_SSH_COMMAND` points ssh
  at another config file resolves against the wrong one, and falls back to the
  literal host. Read the configured command's `-F` if anyone hits it.
  See docs/sessions/2026-10-08-ssh-host-alias/.
- **Pull requests: a `gh auth token` timeout reads as "not signed in".**
  `probe_auth` maps `RunErr::Timeout` to `NoHostToken`, so a wedged `gh`
  tells the user to log in. Give the timeout its own state.
  See docs/sessions/2026-10-07-pr-view/.
- **Pull requests: an unauthenticated GHE remote is undiscoverable.** It
  looks like any non-GitHub host (§2), so nothing tells the user that a `gh`
  login would light it up. If wanted: a per-repo "treat as GitHub" override in
  `ui-state.json` (this machine's choice), never `.worktrees.toml`.
  See docs/sessions/2026-10-07-pr-view/.
- **Markdown path links: the name menu is cut off before it is sorted.**
  `resolve_doc_path` stops at `DOC_NAME_CHOICES_MAX` (12) while collecting, then
  sorts, so which 12 you see depends on `ls-files` order. Collect all, sort,
  truncate, and title the menu "12 of N". See docs/sessions/2026-10-07-md-path-links/.
- **`resolve_doc_paths` trusts its `root`.** An empty or relative root reaches
  `git -C ""`, which means the current directory. Reject a non-absolute or empty root up front
  (the same family as AGENTS.md's `git -C ""` note). See docs/sessions/2026-10-07-md-path-links/.
- **The mock hard-codes `resolve_doc_paths`' caps (64, 12).** Import
  `DOC_PATHS_BATCH` and mirror the choices max, so a change on the Rust side
  cannot leave the harness answering differently. See docs/sessions/2026-10-07-md-path-links/.
- **A failed path-link batch is not retried until the next generation.** That is acceptable
  (the paths stay plain text), but the `mdpaths.ts` comment implies more; make it say so. See docs/sessions/2026-10-07-md-path-links/.
- **The doc name index rebuilds every time `placesToken` moves** (roughly every 30 s while
  anything changes). That is 20–35 ms when a bare name misses its stat. If it ever shows,
  key the cache on the git index's mtime instead of the generation. See docs/sessions/2026-10-07-md-path-links/.
- **Pre-existing: App's inline `onOpen` for the Plan and Files panes breaks
  Markdown's memo.** A new arrow every App render means new props, so
  `block()` re-runs on a big plan for every render of App (~165 ms per 1 MB).
  `useDocPathLinks` already shields its own half with a ref; `useCallback` the
  host props. See docs/sessions/2026-10-07-md-path-links/.
- **The Plan tab's "open in Files" reveals nothing while gitignored files are
  hidden.** `task_plan.md` and friends are gitignored, so with Show ignored off
  the row is not in the listing and the reveal is (deliberately) a quiet no-op.
  The one button whose whole job is "show me this file in Files" is the one that
  never reveals. Options: turn on Show ignored for that open, or list the single
  ignored path on the way down. See docs/sessions/2026-10-06-tree-reveal/.
- **The mock's `list_dir` never canonicalises**, so `/tmp` → `/private/tmp` (and
  any symlinked place path) is never exercised by the harness; `treePath` is
  covered only by `treereveal-check.mjs`. A `?canonroot=` knob that serves rows
  under a different prefix than the place path would close it. See docs/sessions/2026-10-06-tree-reveal/.
- **Deep rows in a narrow dock overflow sideways, and the reveal ignores it.**
  `scrollRowIntoBox` moves `scrollTop` only; a revealed row indented past the
  tree's width stays clipped at the left. Decide whether to also set
  `scrollLeft` (and whether rows should ellipsise instead). See docs/sessions/2026-10-06-tree-reveal/.
- **A rapid A-then-B open leaves A's partly opened chain open.** A reveal of A
  that has not reached its row when B arrives is replaced, but the folders it
  already opened stay open. VS Code behaves the same; worth deciding rather than
  inheriting. See docs/sessions/2026-10-06-tree-reveal/.
- **Resting `+` contrast, unmeasured.** The always-visible `+` on a project row
  uses `--txt-mute` (`rgb(86,95,137)` in tokyo-night), the token `.mini` already
  uses, but its ratio was never measured per theme against `--bg-tree`. Compare
  it with the app's own numbers before calling it a defect. See
  docs/sessions/2026-10-06-nav-plus-cmdn/.
- **⌘N with zero projects, never driven in a browser.** It calls `addProject`
  (the folder picker); the mock was only exercised with one, several, and one
  broken project. See docs/sessions/2026-10-06-nav-plus-cmdn/.
- **An agent with a PTY still passes `may_attach`.** An agent whose shell
  allocates a PTY (Codex's exec can) has ttys on stdin and stdout, so it can
  still `switch-client` the app's client. A stricter guard needs a signal that
  the caller is the user. One option is an env var set in agent launches, e.g.
  `WORKTREES_AGENT=1`, which makes `attach_or_switch` refuse. See
  [the session](docs/sessions/2026-10-03-no-steal-client/summary.md).

- **`rollout_turn_since`: one enormous line is copied quadratically.** Each
  64 KiB step re-copies the whole carry (`buf.extend_from_slice(&carry)`, then
  `carry = buf[..hi].to_vec()`). A single line of L bytes costs about
  L²/128 KiB of copying. A 50 MB tool result in one line is ~20 GB of memmove,
  once per growth step that has to cross it. Fix: keep the carried bytes as a
  list of chunks and join them only once the line's start is found. Or skip a
  line's body once it is longer than any turn marker, because a boundary line
  is short. Review nice-to-have 2 on #434. See
  [the session](docs/sessions/2026-10-03-codex-turn-tail/summary.md).

- **`codex_tail` assumes a rollout only GROWS.** A file at the same path that
  is replaced by a LONGER one reads as growth. The scan then floors at the old
  length and keeps the old file's cached turn for everything below it. A
  shrink is handled (scanned from scratch). Codex appends to its rollouts, so
  this is theoretical today. If it ever matters, key the cache on (inode,
  length) or on a hash of the first line (`session_meta`). Review
  nice-to-have 3 on #434. See
  [the session](docs/sessions/2026-10-03-codex-turn-tail/summary.md).

- **pi lanes write outside their place.** The pi lane that drafted #434
  edited the (main) checkout as well as its own worktree; the orchestrator
  reverted (main) by hand. pi's own fixtures also fitted inside the window
  they were meant to exceed, so they passed on main. Until pi's lane prompt
  or tooling keeps it in its own tree: check `git status` in (main) after
  any pi lane, and treat its tests as unproven until they are shown red. See
  [the session](docs/sessions/2026-10-03-codex-turn-tail/summary.md).

- **Header crumb leaves a 12px gap when it collapses.** At 900px with the nav
  pinned the project crumb is 0px wide but its flex `gap` still sits before the
  place name. Not looked at in the real app either (only the mock, Chromium and
  WebKit). See [the session](docs/sessions/2026-10-03-topbar-project/summary.md).

- **Clone from URL…: the real-app hand test is owed.** Cancel during a large
  clone; the folder should be gone and the dialog should say so. Also clone a
  private repo over https with a working keychain or gh helper. This Mac has no
  github.com https keychain entry, so only an injected gh helper was proven.
  Optional: offer Clone on the Home screen beside New project / Import (it is
  only in the nav's add menu today). See
  [the session](docs/sessions/2026-10-03-clone-project/summary.md).

- **In-app editor (CodeMirror 6) — parked.** Proposal in closed PR #444,
  branch `in-app-editor-proposal` (kept on GitHub on purpose — the proposal is
  `docs/proposals/in-app-editor.md` there, not on main). §9's five questions are
  unanswered: admit CodeMirror 6 as a third "no UI libraries" exception (five
  core packages, no Lezer grammars, highlighting from `highlight.ts`, behind a
  boundary check); whether any read-only mode stays for editable text; ⌘S vs
  autosave; writes to files outside the place; when rename/Trash land. Also in
  it: New file / New folder from the tree. Measurements (CM6 105 KB gz vs
  Monaco 701 KB) are in the session's `planning.tar.gz`. See
  [the session](docs/sessions/2026-10-06-in-app-editor/summary.md).

- **Two live bugs in the dock's markdown editor** (`FilesPane.tsx`
  `SourceEditor` + `crates/worktrees-api/src/files.rs` `read_file` /
  `write_file`), whatever happens to the in-app editor:
  1. **CRLF is rewritten to LF on save.** A `<textarea>` normalises line breaks
     (measured in WebKit: `"a\r\nb\r\n"` reads back `"a\nb\n"`), so the first
     keystroke makes every line ending differ and ⌘S writes the file as LF.
     Fix shape: `read_file` reports the EOL; the save re-applies CRLF (or the
     view refuses to edit a mixed-EOL file).
  2. **Non-UTF-8 is corrupted on save.** `read_file` decodes with
     `from_utf8_lossy`, so an invalid byte becomes U+FFFD in the buffer and is
     written back. Fix shape: report `utf8: false` and make the view read-only.
  (A third, two saves racing on the fixed temp `.{name}.wt-tmp`, is gone:
  since #523 each save gets its own random temp through `fsx::write_atomic`,
  with the mode set on the handle before the rename.)
  Each needs a fail-first test (a CRLF round-trip through `write_file` alone
  will pass — the loss is in the textarea, so pin it in the harness too). See
  [the session](docs/sessions/2026-10-06-in-app-editor/summary.md).

- **Context usage per session (parked).** Proposal in
  `docs/proposals/context-usage.md`; six open questions (§11) for David before
  phase 1 — exact Claude window via a statusline hook or table + ratchet,
  nav mark threshold-gated vs always on, a personal 1M ceiling, `ls --json`,
  Codex's 12K-baseline arithmetic, and the `/model` hazard below. See
  [the session](docs/sessions/2026-10-03-context-usage/summary.md).

- **Claude `/model` silently changes David's default model.** In Claude Code
  2.1.288, `/model X` writes `model` into `~/.claude/settings.json` ("saved as
  your default for new sessions"), so a lane that runs `/model` changes the
  model of every later launch that does not pin one — orchestrator and lanes
  alike. Decide whether worktrees should always pin `--model` at launch, or
  warn. Probes must pass `--model` at launch instead (line added to
  `docs/ai-profiles-manual-checks.md`). See
  [the session](docs/sessions/2026-10-03-context-usage/summary.md).

- **Cross-project reach: the real-app and token checks are owed.** Every
  check in `docs/cross-project-manual-checks.md` is open:
  - reach as an agent sees it, including `place_status` against the other
    project's nav dot;
  - the Codex and pi composer drops — what a bracketed paste does there,
    above all during an approval. The app refuses a drop into a waiting
    Codex/pi pane until that is measured;
  - a live Claude↔pi cross-project `report` and reply;
  - **Q8:** whether Codex's auto-review sandbox binds the `worktrees mcp`
    server it spawns, or only its shell. Needs Codex tokens;
  - `create_worktree` into another project from a live Claude, its lane
    opening on the provenance header;
  - `@<project>:` in a live Claude session.

  Also never seen in a built app: P0's first-launch merge of the app's old
  `projects.json` into the registry. See
  [the session](docs/sessions/2026-10-01-cross-project/summary.md).

- **Cross-project: the drag still types an address for a foreign place.**
  P4 lists other projects' places in the `@` menu. But the app cannot tell
  which `worktrees mcp` version a given session holds, and a `place://…`
  token typed into an older server resolves to nothing, silently. Switch the
  drag to the token once the server's version is visible to the app, e.g.
  written beside the session's probe.

  Also: the `slug` descriptions in the MCP tool schemas still say "Place
  slug". Mention `<project>:<slug>` at the next deliberate schema change;
  some clients cache descriptions, so results carry the form today. See
  `docs/proposals/cross-project.md` §6.3.

- **Cross-project reach: what the proposal's P1b deferred.**
  - A badge on a project header whose session prefix collides with another
    registered project's. Doctor already reports `prefix-collision` and the
    project's To do list counts it, but the nav says nothing.
  - Rename and private controls in the project sheet. Today `private` lives
    in Settings → Agent guidance → Other projects, and renaming is
    `worktrees projects rename`.

  See `docs/proposals/cross-project.md` §8 and §9.

- **Cross-project messages: no per-sender share of a log.** A project at
  `read` can fill another project's message log, and the `MAX_COUNT` prune
  drops the oldest messages whoever sent them. That is the same power a local
  agent has, but now across a boundary. A per-`from` share is the fix if it
  ever matters. See the proposal's §4.1 "Known limits".

- **Hand-test terminal file links and the line viewer in the real app
  (#399, #400).** Every check ran against the mock in Chromium and headless
  WebKit, which has no tmux, no Finder and no clipboard. Owed:
  - in claude's pane with mouse mode ON, a ⌘-click and a right-click on a
    link that claude never sees, while a plain drag still selects and
    claude's own click and scroll still work;
  - the #373 wheel routing and tmux copy-mode, unchanged;
  - relative links after a `cd` in the tmux pane (`#{pane_current_path}`) and
    in a dock shell (`proc_cwd`);
  - a real Finder reveal and a real clipboard write from the link menu;
  - WKWebView's `navigator.platform` is `MacIntel`, so the gesture is ⌘ and
    not Ctrl;
  - `show_doc` with a `line` from a restarted lane (a running session keeps
    the old MCP server and the old tool schema);
  - an app relaunch brings the marked line back with its file.
  See [the session](docs/sessions/2026-10-01-open-file/summary.md).

- **The quota refusal has never fired against a REAL spent window.** Every
  proof of it (`test/quota.bats`, the reviews' fixture runs) goes through the
  `WORKTREES_USAGE_PROBE` fixture seam. The live mappings
  (`windows_from_claude`, `windows_from_codex`) and the provider's own
  `warning` grade have not been seen to refuse anything. Next time a window
  really is at 80%+, run `worktrees new x --brief …` and check the message,
  exit 5 and `open x --force`. See
  [the session](docs/sessions/2026-10-01-quota-gate-pr358/summary.md).

- **A Codex quota refusal says "at 81% of its Codex window".** The refusal
  uses `Window.label`, and for Codex that is `bucket_label`, the bucket's NAME
  (`limitName`, falling back to "Codex"), not its span. So it never says 5h or
  weekly, which is exactly what a user needs to decide between waiting and
  `[quota]`. The span is available as `Limit::window_minutes`. Build the label
  from it ("5h", "Weekly") in `windows_from_codex`, keeping the bucket name for
  non-default buckets. Check the usage meter, which reads the same rows. See
  [the session](docs/sessions/2026-10-03-quota-settings/summary.md).

- **Should `weekly_warn_pct = 100` still allow a window the provider calls
  `over`?** With a threshold set, the user's number REPLACES the provider's
  grade on weekly windows, so at 100 a weekly window at 99.9% graded `over`
  launches. That is consistent: the user asked to be stopped only at 100%. But
  "over" at 99.9% probably means the provider rounds or has already started
  throttling, and launching into it buys nothing. Options:
  - an `over` grade always refuses, whatever the threshold;
  - document 100 as "only when the provider says the window is gone".
  Raised in the #437 review. See
  [the session](docs/sessions/2026-10-03-quota-settings/summary.md).

- **A slug re-used after `rm` counts as launched for Claude and Codex.** Their
  `never_launched` (#358) is `!session_present`, which reads transcripts BY
  PATH, and the old lane's transcripts outlive `rm`. So a refused `--brief`
  launch in a re-used slug reopens WITHOUT the opener. pi avoids this with
  its generation counter in declared state; Claude and Codex have no
  equivalent. The fix shape is a per-place "launched" mark, or transcripts
  newer than the place's creation.

- **A first launch in a place with an OLD brief now starts on that brief.**
  Since #358, any fresh `open` of Claude or Codex in a place where they have
  never run sends the opener whenever `.planning/brief.md` exists. That is
  right after a refusal. It is questionable as a handover: switching a place
  to another agent re-runs a brief that may be finished or stale. Decide
  whether a brief should carry "read" state, or whether the opener should be
  limited to a refusal's retry.

- **The gate can stall an offline `new` for ~15s (Claude) or ~13s (Codex).**
  A shorter gate deadline was deferred in #358. The readers' cache and
  backoff are shared with the app's meter, and a gate-side timeout thread
  could orphan `codex app-server` when the CLI exits. The README documents
  the stall. A real fix needs a deadline parameter threaded into both
  readers, one that does not write a timeout into the shared backoff.

- **What the live-agent cap does not cover yet.** `guard` (resource-guard P2)
  caps LIVE agents per machine and per provider, and reads memory, under a
  machine-wide launch lock — so parallel launches from any process count each
  other, which was the "cross-process launch reservation" this item asked for.
  Still open: a cap on BUSY lanes (live is the memory signal; busy is the
  quota-burn signal, and `activity` already derives it), and account/provider
  budgets that span hubs and machines, with a conservative provider bucket
  when account identity is unavailable. The quota gate's 120s usage caches
  inside one `worktrees mcp` process remain. A smaller hole, from #486's
  review: `agent::live_probes` trusts `kill(pid, 0)`, so a probe file left by a
  claude that died hard, whose pid now belongs to something long-lived, counts
  as one agent. It is visible (the refusal names `claude pid N (cwd)`); if it
  bites, keep a probe only when `proc_pidpath` (macOS) or `/proc/<pid>/comm`
  names node/claude. See
  [nested-lanes close-out](docs/sessions/2026-10-08-nested-lanes/summary.md)
  and [resource-guard close-out](docs/sessions/2026-10-15-resource-guard/summary.md).

- **Settings → "Limits" for `[limits]` and `[slots]` (resource-guard P4).**
  Both are config-only today: the live-agent cap, the memory floor and slot
  capacities live in `config.toml`, and the app shows only the refusal
  ("Launch anyway"). Wanted: a Limits group writing through
  `config::USER_CONFIG_LOCK` like `[quota]`, showing the RAM-derived default
  and the current count, plus the "waiting for slot" chip on a place's status
  row and the `slots` fields in `ls --json`.

- **Spacing out a fan-out: launch and send gaps (resource-guard P3), waiting
  on David.** Proposed: a shared stamp file per action
  (`$XDG_STATE_HOME/worktrees/fanout/{launch,send}.stamp`, flock + last epoch-ms)
  so N parallel `create_worktree`/`new`/`open` or MCP `send` calls from ANY
  process come out `gap` seconds apart (`[fanout] launch_gap_secs = 5`,
  `send_gap_secs = 3`, 0 = off). David: app clicks skip the launch gap. Be
  honest about what it buys: the 2026-10-14 nudge was a raw `tmux send-keys`
  loop, which no gap sees, and seven multi-minute gates spread over 30 seconds
  still overlap — slots (#485) are the fix for that shape, the gap is hygiene.
  `max_in_flight` for sends was considered and dropped: "in flight" after a
  send only means "busy", which is a busy-lane cap (above), not a gap. See
  [resource-guard close-out](docs/sessions/2026-10-15-resource-guard/summary.md).

- **`--ai auto`: pick the provider by headroom.** The data is now in core and
  in one shape (`quota::Window`, `harness::Adapter::usage`), so "start this on
  whichever installed agent has the most window left" is a small step from the
  gate that refuses the spent one. Needs a tie-break rule and a say in what
  happens when nothing can be measured (today: fail open, which would mean
  "fall back to the configured command").

- **Hand-test agent guidance in the real app (#393, #394).** It was seen
  working through the CLI (a live Claude `-p` with the plugin and guard, pi at
  startup, Codex via `prompt-input`) and in headless WebKit against the mock,
  but never in the running app. In `sandbox.sh --app`:
  - launch one lane per harness (Claude, Codex, pi) from the app, and check
    the pane's launch line carries the plugin / skill / rule;
  - turn the guard on, then in a NEW Claude lane ask for `git checkout -b`
    in `(main)` and see it refused; switch the guard off in Settings and
    confirm the very next command is allowed (the toggle is read per call);
  - resume a lane (`-r`) and launch one under an AI profile: both should
    still get `--plugin-dir`;
  - watch `ps` during app start, opening Settings → Agent guidance, and a
    doctor sweep — no Codex MCP servers may start (the probe is launch-only,
    because `codex debug prompt-input` starts every configured server);
  - see the `agent-guidance` offer appear after an actual update, and stay
    silenced after "Stop suggesting this".
  See [the session](docs/sessions/2026-10-01-agent-guidance/summary.md).

- **Hand-test the editable agent skill in the real app (#411).** It was seen
  only in headless WebKit against the mock. No sandbox pass has been done. In
  `sandbox.sh --app`:
  - Edit the skill in Settings → Agent guidance and save. Launch a Claude and
    a pi lane, and check that their `--plugin-dir` / `--skill` directory holds
    the edit, while a lane that was already running keeps its old directory.
  - Write a broken `~/.config/worktrees/guidance/SKILL.md` by hand. The
    "not being used" card should appear, and a new lane should get the
    default.
  - **After a real update** that changes the shipped `SKILL.md`, with an edit
    in place, check that:
    - the `agent-guidance-changed` offer appears in the release notes and on
      the dock rail's button;
    - its deep link lands on the band;
    - the three compare views render in WKWebView;
    - Merge into the editor → Save, Keep mine, and Use the new default each
      retire the offer;
    - "Stop suggesting this" holds until the NEXT change to the default.

    To fake an update, edit `SKILL.base.json`'s text and hash to an older
    default.
  See [the session](docs/sessions/2026-10-02-guidance-editable/summary.md).

- **Update bubble (#413): review follow-ups, and the real-app pass is owed.**
  - **z-index.** `.upd-bubble` is 35, above the hover-reveal nav overlay
    (30), so a revealed Places overlay slides UNDER the bubble. Decide which
    wins: hide the bubble while the overlay is up, or drop it below 30.
  - **The hourly check runs `cli_binary()` every time.** That is a
    login-shell `which` plus `--version` across several candidate paths, now
    once an hour rather than once a launch. Cache it, or split the CLI probe
    out of `check_update` so the poll fetches only the release tag.
  - **Optional: Esc dismisses the bubble when focus is INSIDE it.** It
    deliberately has no `useEscape`, which would take Esc from the terminal
    while it is up, but a focus-scoped handler would not.
  - **Never run in the real app.** Only the mock harness and
    `app/scripts/update-bubble-browser.mjs` (Chromium + WebKit) have run it.
    David still has to confirm two design calls: the bubble follows the gear
    to the right when Places is mirrored, and the dot is `--accent` (orange
    in gruvbox, Frost in nord) rather than a fixed blue.
  - **The gear dot is 2.4:1 on tokyo-day's rail.** It predates #413;
    `--accent` is low in tokyo-day app-wide, so a fix is a theme-token
    change.

  See [the session](docs/sessions/2026-10-02-update-notify/summary.md).

- **Navigation history (#416): two things only the real app can settle.**
  - **Mouse side buttons in WKWebView.** Back/forward on buttons 4 / 5
    listens for `mouseup` with `button` 3 / 4 (`App.tsx`, beside `navStep`).
    Only synthetic events have been seen. Check with a real mouse that
    WKWebView delivers them at all, and that it does not also run a webview
    back/forward of its own (the page has no history, but confirm nothing
    reloads).
  - **The Home arrows sit under the hover-reveal Places overlay.**
    `.navhist-home` is absolutely positioned at the top left of `.main`. With
    the sidebar unpinned and revealed as an overlay, the overlay covers it,
    so ‹ › on Home cannot be reached while Places is showing. Move the pair
    clear of the overlay (or into the Home row) and hit-test it with
    `elementFromPoint` with the overlay up.

  See [the session](docs/sessions/2026-10-02-nav-history/summary.md).

- **`codex_usage::tests::fake_cli_malformed_eof_buffer_cap_and_deadline_are_bounded`
  is real-time and flaked once on Linux CI** (#394's first run; passed on
  re-run). It gives a fake Python CLI a 300ms deadline and asserts the
  `timeout` reason inside 4s. A loaded runner can blow either side. Same
  cure as #389's heartbeat test: inject the clock rather than race it.

- **Agent guidance phase 3** (`docs/proposals/agent-guidance.md` §4.3, §6):
  opt-in links of the materialised skill into `~/.claude/skills/worktrees`
  and `~/.agents/skills/worktrees` (Codex and pi) for sessions the user
  starts by hand; wire `guidance::VERSION` into the stale-binary warning
  ("start a new conversation"); sweep old `$XDG_DATA_HOME/worktrees/agent/<hash>/`
  directories (never the one a running session uses).

- **Look at the offers button in the real app (#384).** It shipped on
  `offers-check.mjs` and headless Chromium/WebKit against the mock; no one has
  seen it in WKWebView. In `sandbox.sh --app` (with a throwaway `HOME` that has
  no worktrees server, keeping the real `PATH` — see AGENTS.md, or no offer
  appears):
  - the count badge in tokyo-day and catppuccin-latte (≥ 4.5:1 computed from
    the tokens, never seen);
  - press "Set up…", install from the panel, and watch the count drop live
    (every panel reports back through `on*Changed`, so it should);
  - with Places mirrored, the button sits bottom-LEFT on the dock rail —
    decide whether that is right.
  See [the session](docs/sessions/2026-09-30-offers-reopen/summary.md).

- **A submodule checkout inside a lane misleads `Project::discover`.** From
  inside one, `main_root` resolves to `.git/worktrees/<lane>/modules/…`
  (pre-existing). Since agent-guidance phase 1 (#385), the MCP server started
  there tells the agent a stray-worktree remedy (`git worktree move`) that
  makes no sense for a submodule. The fix belongs in `discover`, not in the
  instructions: resolve through `git rev-parse --show-superproject-working-tree`
  first.

- **Hand-test the pi nav dot in the real app (#382, v0.34.1).** It shipped on
  unit tests, a mock-harness run and a read-only check of a live lane's
  derivation. No one has watched the running app. On one pi lane:
  - the row goes green while pi works, and leaves the afterglow ring when the
    turn finishes, but not after an Esc;
  - `WORKTREES_PI_PROJECT_TRUST=ask`, close and reopen (same `~agent~pi`
    name): the trust modal shows amber, and the dot clears once it is
    answered;
  - `/model` in the lane: the label follows within a tick;
  - a pi in the CANONICAL session: `app.log` must not show a `places:changed`
    re-list every 3s. That is the loop the review caught.
  - **a pi TYPED into a place's own pane (#409):** the row's dot is pi's,
    green while it works, and the place no longer reads as Claude. Only
    `agent_sessions_for` is unit-tested for this; core, MCP and a live
    throwaway-tmux probe were checked, the running app never was.

  The Linux half of that detection (`ps -t pts/N`, foreground = pid ==
  tpgid) is measured on procps-ng 4.0.4 in a container and covered by
  fixtures; no real Linux desktop has run it.

  See [the session](docs/sessions/2026-09-30-pi-nav-dot/summary.md).

- **Hand-test the wheel in the real app (#373).** It shipped on the check
  script, Rust tests and a throwaway-tmux probe; no one has scrolled a pane in
  the app. In `sandbox.sh --app`, on a pi lane and on a plain shell pane:
  - wheel up and down, and back to the bottom;
  - type while scrolled back; press Esc while scrolled back;
  - scroll back, switch to another place, come back, and type (the seeded
    flag);
  - an MCP `send` into a pi pane you are scrolled back in (`copy-mode -q`
    first);
  - drop a worktree onto a Claude pane while it is scrolled back;
  - check that Claude's own wheel is unchanged, and that the wheel in `C-b w`
    moves the selection.
  See [the session](docs/sessions/2026-09-30-pi-scroll/summary.md).

- **Hand-test the Codex wheel in the real app (#422).** It shipped on unit
  tests and a throwaway-tmux probe. Lanes that are already running keep the
  alternate screen, so relaunch a Codex lane first. Then:
  - scroll back after a long reply, and type to return to live output;
  - resize the window and the dock while scrolled back and while live, and
    check that the transcript is not duplicated in history;
  - trigger an approval prompt, check the amber dot, and answer it;
  - send into a Codex lane you are scrolled back in.
  See [the session](docs/sessions/2026-10-02-codex-scroll/summary.md).

- **Does `--no-alt-screen` beat a user's `tui.alternate_screen` config?**
  Unverified. If a user's `~/.codex/config.toml` forces the alternate screen,
  and the config wins over the CLI flag, their Codex lanes still cannot be
  scrolled. Measure it with a per-launch `-c tui.alternate_screen=…` on a
  throwaway tmux server (never by editing `~/.codex`). If the config wins,
  `Codex::launch_args` needs the matching `-c` as well. See
  [the session](docs/sessions/2026-10-02-codex-scroll/summary.md).

- **David: remove the stray Codex trust entry.** The codex-scroll probe
  answered Codex's "Trust this folder?" prompt by accident, and Codex wrote
  `[projects."/Users/davidpena/.cache/worktrees/worktrees/codex-scroll/repo"]
  trust_level = "trusted"` into `~/.codex/config.toml` (around line 48).
  Agents may not write that file, so delete the two lines by hand. See
  [the session](docs/sessions/2026-10-02-codex-scroll/summary.md).

- **The wheel scrolls the ACTIVE pane of a split session, not the pane under
  the pointer.** With tmux `mouse off` there is no pointer-to-pane mapping;
  `term_wheel` targets `=session:`. This only matters for sessions with split
  panes, which the app creates only when a place config asks for pane 1.
  Fixing it means a mouse-aware layer — see the next item.

- **brethash's #357 (tmux `mouse on`) is still open as a possible later
  layer.** #373 deliberately did not turn tmux's mouse on, because it moves
  text selection from xterm into tmux copy-mode and off the `copy_text`
  path. If #357 is picked up, re-check `term_wheel`'s routing: the outer
  mouse mode would then always be on, every wheel would reach tmux as a mouse
  event, and `term_wheel` would never run — tmux's own wheel bindings would
  take over, including for pi.

- **Hand-test Copy path in the real app while a session is printing.** #372
  moved every "Copy …" to `copy_text` (pbcopy) because macOS 27's WebKit clears
  a click's activation on every `evaluateJavaScript:`, and Tauri delivers each
  event and terminal chunk that way. It was reproduced in a bare WKWebView and
  covered by `clipboard-check.mjs` and a Rust test, but no one has clicked Copy
  path in the app since. Check a non-ASCII path too. See
  [the session](docs/sessions/2026-09-30-notallowed-error/summary.md).

- **Decide whether the web clipboard path should come back once WebKit
  321448@main ships.** That commit (2026-09-19) fixes the activation
  regression, but it is not in macOS 27.0. The native path costs one `pbcopy`
  spawn per copy and needs no user gesture. Until the fix is in the minimum
  macOS the app supports, keep native first. Any other activation-gated API the
  app adds (`window.open`, `showPicker`, fullscreen) has the same problem on
  27.0.

- **A CLI route onto the message bus, if a harness without MCP arrives.**
  The pi proposal's first draft planned `worktrees msg report|list|wait`
  (cwd-derived `from`) for pi, which then had no MCP. pi 0.99.1, Claude,
  Codex and opencode all speak MCP, so it was dropped (pi-harness.md §4.6).
  Revisit only for a harness that has a shell but no MCP client.

- **The new `wait` progress and cancel are unverified with Claude Code and
  Codex as the client.** Phase 3 made `wait` send `notifications/progress`
  every 15s to a request carrying a `progressToken`, and stop on
  `notifications/cancelled` or when stdin closes. That was measured live only
  with pi as the client; Codex had no tokens during the lane. Still owed,
  live:
  - Does Claude Code send a `progressToken` on `tools/call`?
  - Does it show or ignore the 15s pulses?
  - Does pressing Esc during a `wait` really cancel it, so the server answers
    nothing and takes the next call at once?
  - The same for Codex.
  See [the session](docs/sessions/2026-09-30-pi-phase3/summary.md).

- **`worktrees mcp` bounds its WHOLE stdin at 8 MiB, not each line.**
  `cmd_mcp` reads `stdin.lock().take(MAX_LINE)` once, so a long session that
  sends 8 MiB in total gets a silent EOF — the server exits as if the client
  hung up. The comment beside it says the intent was a per-line cap (against
  a client that never sends a newline). Pre-existing; found in the #374
  review. Bound each line instead (a `take` per `read_line`, or a capped
  `read_until`). See [the session](docs/sessions/2026-09-30-pi-phase3/summary.md).

- **A copied or restored checkout hides its earlier pi sessions.** pi's
  sessions for a place count only if they are no older than the place's
  directory (so a slug re-used after `rm` does not resume the dead lane). A
  checkout copied with `cp -R` or restored from a backup gets a NEW birth
  time, so its real earlier sessions drop out: no dot for them, and
  `open -r` starts fresh. A marker of our own at creation (in the declared
  store, cleared on `rm`) would tell the two apart. See [the session](docs/sessions/2026-09-30-pi-phase3/summary.md).

- **A pi killed mid-turn and reopened reads busy until its next turn.** Its
  session file ends on the user's message or a tool call, pi writes nothing
  on a kill, and a resume (`open -r`) appends nothing until someone types. So
  `pi::pi_state` reads `Busy` from the file: the place is green in both
  `place_status` and the nav dot, although pi sits idle at its composer. This
  is in core and predates the nav dot (#382). A composer on screen with an
  idle border outranking a busy file, but only when the file has not grown
  since the pane started, would close it without masking a real turn. Measure
  what pi 0.99.1 shows after a resumed interrupted turn before choosing.

- **Protect-ours is launch-time only.** The check that refuses `--approve`
  to a place whose `.pi/mcp.json` defines `worktrees` runs when worktrees
  launches pi. In a lane already launched with `--approve`, `/reload` makes
  pi re-read the project's `mcp.json`, so a branch that later gains such a
  file replaces the tools without a relaunch. Closing that needs pi's side
  (an extension answering `project_trust`, or pi refusing a project entry
  that shadows a user one); `docs/pi-manual-checks.md` §9 says so.

- **The pi app surfaces have never been seen in WKWebView.** The model picker
  (a `<select>` under the harness segment), the Switch agent sheet, the Launch
  anyway dialog and Settings → pi (since phase 3 also its Worktrees tools
  block and the "This repo:" trust line) were driven only in headless Chromium
  against the mock. AGENTS.md records WebKit-only sizing gaps inside buttons
  and flex rows that Chrome hides. One pass in the real app or the sandbox
  (`app/scripts/sandbox.sh --app`, by PID only), with a pi lane on a local
  model. The segmented control also capitalises labels, so pi shows as "Pi"
  there; decide whether that is fine. See [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **The pi model label after a mid-session `/model` has not been live-tested.**
  `pi::session_model` takes the newest of the last assistant `provider/model`
  and the last `model_change`, and pi writes `model_change` at the switch. That
  is unit-tested but not checked live: only one model was ready on the test
  machine, and the other configured provider is a paid one. It is section 3
  of `docs/pi-manual-checks.md`. See [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **The pi mark is a drawn π, not pi's logo.** `icons.tsx::PiMark` is a
  hand-drawn path, because no logo was to hand; the other agents use their
  brands (David's "logos over glyphs" call). Swap in pi's mark and re-balance
  `.g-agent-pi`'s `--agent-mark` for equal ink, the way the spark and blossom
  were measured. See [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **A fresh pi lane's dot reads idle for its first second or two.** The
  activity reader has no file until the opener lands as a user message, and
  pi's border shows no status until the turn starts, so the first sample after
  launch is idle (measured live: idle at 2s, then busy). MCP `wait` already
  needs two quiet samples in a row for pi; the nav dot has no such rule. Either
  treat a pi session younger than a few seconds with no file as busy, or accept
  the blink. See [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **Codex `-m` was never launched live.** `--model` for Codex maps to `-m`
  and is unit-tested only (Codex was out of tokens that day). One real `open
  --ai codex --model <id>` should confirm the flag's position (it rides in the
  adapter's head words, before a `resume` subcommand, and is never passed on a
  resume). See [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **Headless Chromium logs an xterm `dimensions` TypeError on a session swap.**
  It comes from `Viewport.syncScrollArea` after a terminal is disposed, and
  surfaced while driving pi↔Claude switches in the mock. It is probably the
  same for Claude↔Codex and harmless in WKWebView, but unverified. Check once
  in the real app; if real, guard the disposal order in `TerminalPane`. See
  [the session](docs/sessions/2026-09-29-pi-phase2/summary.md).

- **A long-lived `worktrees mcp` keeps serving a replaced binary, silently.**
  Each agent session starts its server once; after an install, every running
  session answers from old code. On 2026-09-27 ten servers were running, some
  from four days earlier, and a peer reported two already-fixed bugs as live.
  Cheap fix: record the executable's mtime/inode at startup and, when it
  changes, add a line to every tool reply ("this server predates the installed
  worktrees vX; reconnect with /mcp") and flag it in `doctor`. See
  [the session](docs/sessions/2026-09-27-codex-live-testing/summary.md).

- **`running_model` is still an app-side match, not an adapter method.**
  `harness::Adapter::running_model` now exists (Codex and pi implement it, and
  `place_status` uses pi's), but `lib.rs::live_model` still dispatches
  `"claude"`/`"codex"`/`"pi"` by id because Claude's
  reader caches transcript tails in the app and logs a failed read through
  `applog`; moving it into `harness::Adapter` would swallow that error (core
  cannot log). Move it once core has a log seam, or pass a logger in. See [the session](docs/sessions/2026-09-29-harness-phase1/summary.md).

- **`launch_env` rides in the pane's shell prefix, which is tmux argv.**
  `harness::Adapter::launch_env` is empty for both harnesses and is emitted by
  `AiLaunch::shell_prefix`. That is fine for plain values and wrong for a
  per-launch SECRET (opencode's `OPENCODE_SERVER_PASSWORD`): it would be
  visible in `ps` and tmux's command line. The harness that first needs one
  picks the channel (env file, `tmux set-environment`); the trait doc says so.
  See [the session](docs/sessions/2026-09-29-harness-phase1/summary.md).

- **Finish hand-checking window restore, then quiet its log.** A real
  full-screen restore is confirmed in `app.log`. Still unobserved: leaving full
  screen after a restore lands on the pre-full-screen frame, the switch off
  gives the default window, and a frame on a detached display falls back to
  macOS placement. After that, drop the per-change `window state saved` line
  and keep the restore lines. See
  [the session](docs/sessions/2026-09-23-restore-window/summary.md).
- **The docs page's `⌘+` has never been tried in Safari, which is where the
  complaint came from.** The page now binds `⌘+`/`⌘−`/`⌘0` and calls
  `preventDefault` so the browser does not zoom underneath it. Chrome honours
  that; Safari has historically let a menu-item shortcut win, and nobody has
  checked. The Chrome extension refuses to send those chords at all, so the
  session could only dispatch a synthetic `KeyboardEvent` — which proves our
  handler runs, not that the browser's own zoom is suppressed. The original
  symptom (Safari zooms, then resets) was never explained either; nothing in
  the bundle can cause or fix browser page zoom, which is the argument for the
  page owning its own. If ⌘+ still page-zooms there, the buttons work
  regardless and the binding moves to a chord Safari does not own.
  _From: [2026-09-23 docs-viewer-zoom](docs/sessions/2026-09-23-docs-viewer-zoom/summary.md)_

- **A mermaid diagram does not scale with the docs page's reading size.**
  `Mermaid.tsx` sets no `fontSize`, so mermaid lays its SVG out at its own
  default in px and injects its own `<style>`; `.mermaid-host svg` carries
  `max-width: 100%; height: auto`, which only ever scales it DOWN to fit. At
  175% the prose is 23px and a diagram's labels are still 16px. Reasoned from
  the config and the sheet, NOT measured — the docs server was down by
  close-out. The likely fix is a `fontSize` derived from the zoom at render
  time, which means re-rendering the diagram on a zoom step rather than
  restyling it.
  _From: [2026-09-23 docs-viewer-zoom](docs/sessions/2026-09-23-docs-viewer-zoom/summary.md)_

- **`CODEX_WATCH` keeps a removed project's worktrees.** The poll re-checks
  the model of every worktree a snapshot last saw with live Codex. A worktree
  is dropped only when a later snapshot of ITS repo sees Codex down, so
  removing the project while Codex runs leaves the entry until the app
  restarts. That costs a few `read_dir` calls per tick. Prune against
  `read_projects` in `codex_tick` (was `codex_models_moved`).
  _From: [2026-09-23 model-label](docs/sessions/2026-09-23-model-label/summary.md)_

- **`codex::session_present` opens every rollout on each launch.** It walks all
  of `$CODEX_HOME/sessions/Y/M/D/` and reads the first line of every `.jsonl` to
  decide whether `resume --last` has anything for this cwd, so the cost grows
  with the user's whole Codex history. Walk newest-first and stop at the first
  match, or bound the walk by date.
  _From: [2026-09-23 codex-support](docs/sessions/2026-09-23-codex-support/summary.md)_

- **Run the Codex checklist on the installed Codex.**
  [`docs/codex-manual-checks.md`](docs/codex-manual-checks.md) landed on
  2026-11-23 with most rows last verified on 0.157.1; 0.171.0 was installed.
  Only the rows that need no model call were re-run.
  _From: [2026-09-26 codex-parity](docs/sessions/2026-09-26-codex-parity/summary.md)_

- **Two interactive Codex sessions in one cwd are ambiguous.** The nav dot,
  `place_status` and the model label take the newest user-thread rollout for
  the cwd (`codex::latest_rollout`), so a second `codex` started by hand in the
  same worktree wins until the app's session starts a new thread. The chat
  already prefers the rollout the pane's own process holds open
  (`codex::held_rollout`); the dots could use it too.
  _From: [2026-09-26 codex-parity](docs/sessions/2026-09-26-codex-parity/summary.md)_

- **Codex hooks per launch would give exact activity.** `-c` hooks stopped on
  "Hooks need review" on 0.157.1 (not re-measured since), so busy/waiting come
  from the rollout plus a screen check. If a newer Codex lets hooks be trusted
  non-interactively, `UserPromptSubmit` / `PermissionRequest` / `Stop` would
  replace the screen scrape. Check on each upgrade with
  [the checklist](docs/codex-manual-checks.md).
  _From: [2026-09-26 codex-parity](docs/sessions/2026-09-26-codex-parity/summary.md)_

- **One-click provider handoff.** The manual path works today: the outgoing
  agent writes `.planning/handoff.md`, then you switch, then the incoming agent
  reads it. The missing "finished writing" signal now exists: MCP `report` from
  the outgoing agent, and `wait until: idle` on it (#348). What remains is the
  flow itself (close the outgoing session BEFORE the incoming one starts;
  proposal §Handoff feasibility), with timeout and error handling.
  _From: [2026-09-23 codex-support](docs/sessions/2026-09-23-codex-support/summary.md)_

- **`proc_cwd_follows_a_live_shell_into_a_new_directory` is order-dependent.**
  It failed once inside a full `cargo test -p app --lib` run (134 passed, 1
  failed) and then passed in isolation and in three consecutive full runs. It
  spawns a real `/bin/sh` on a pty and keys its scratch dirs on
  `std::process::id()`, so it is the pty/parallel-runner analogue of the
  `viewer::ISSUED` note in CLAUDE.md — a test that passes on an accident of
  scheduling. Reproduce the way that note says: `cargo test -p app --lib --
  --test-threads=1` and with filters that change the order. Left alone because
  it is unrelated to the change that surfaced it.
  _From: [2026-09-20 symlink-refusal-remedy](docs/sessions/2026-09-20-symlink-refusal-remedy/summary.md)_

- **Terminal history has never been run in the real app.** Scrollback restore,
  the width reflow and per-tab history all shipped on gates, guard scripts and
  the browser harness — and CLAUDE.md is explicit that the mock answers in a
  microtask, models no shells and no time, and that three v0.12.x bugs passed
  every gate before being found by running the app. The matrix that matters:
  a tab with `vim` open when you quit (the replay-mute burst, now carried
  across a restart rather than dying with the process); quitting wide and
  reopening narrow (the reflow's payoff); `exit` then Restart; closing a tab;
  arrow-up in two tabs with `wc -l ~/.zsh_history` either side; `kill -9` to
  confirm `INC_APPEND_HISTORY` held. `app/scripts/sandbox.sh --app`.
  _From: [2026-09-20 terminal-history](docs/sessions/2026-09-20-terminal-history/summary.md)_

- **Per-tab shell history does nothing under fish.** The scheme is ZDOTDIR,
  which is zsh-only; bash gets a plain `HISTFILE` and everything else is left
  alone with one log line. That "everything else" includes fish, which is the
  login shell on the machine this was built on — so the feature ships off for
  its first user. `fish_history` in the environment probably selects a session
  file, but that was not verified and a guess is worse than a skip.
  _From: [2026-09-20 terminal-history](docs/sessions/2026-09-20-terminal-history/summary.md)_

- **An xterm crash nobody has explained.** `TypeError: undefined is not an
  object (evaluating 'this._renderer.value.dimensions')` from `Viewport.
  syncScrollArea` — 123 occurrences in `app.log`, first seen 2026-09-19
  05:01:55Z, and reproducible in the mock harness against an unmodified
  frontend. An unhandled throw inside an effect unmounts the whole surface,
  which is the shape of "the terminal pane lost something", so it is worth
  chasing even though nothing has been traced to it yet. It looks like
  `resize`/`syncScrollArea` reaching a terminal whose renderer is already
  disposed.
  _From: [2026-09-20 terminal-history](docs/sessions/2026-09-20-terminal-history/summary.md)_

- ~~**The personal skills repo has no remote, and that already cost it once.**~~
  Resolved for THIS repo by #496 (2026-10-15): the close-out skill is now
  tracked here at `.claude/skills/close-out`, written by `worktrees rules
  apply`, so losing `~/workspace/claude-skills` no longer loses it. That repo
  also has a remote now (`penard-monkey/claude-skills`), and its global copy
  is due to be retired once the other repos carry the pack.
  Original note:
  `~/workspace/claude-skills` — which CLAUDE.md and `.claude/close-out.md`
  both point at — was gone from the machine. The 2026-08-10 session that
  created it recorded the gap in its own follow-ups ("it exists on this
  machine only") and it went unfixed. The skill was reconstructed from the
  pre-move `SKILL.md` at `ff5ebf8^`, that summary's account of what the move
  changed, and the step numbering `.claude/close-out.md` still refers to — so
  it is faithful in substance, not byte-identical. Nothing in THIS repo
  prevents a recurrence.
  _From: [2026-09-20 terminal-history](docs/sessions/2026-09-20-terminal-history/summary.md)_

- **`sessions:busy` has no mount-time pull.** The backend emits it only when
  the busy/waiting set CHANGES, and the frontend only ever listens — so a
  webview that mounts after the first poll tick holds empty sets until some
  session changes state. No busy or waiting dots at all, and (since `unreadOf`
  subtracts live activity) the unread ring unmasked on places that should be
  showing live state instead. `list_drafts` gained a mount-time pull for
  exactly this reason and says so in its comment; `sessions:busy` never did.
  Not hit at app startup today — the first tick is 3s after setup and the
  webview mounts well inside that — but a dev reload or a window recreation
  lands squarely in the window. The fix is a `list_activity` command beside
  `list_drafts`, pulling from the same `claude_activity()`.
  _From: [2026-09-20 unread-ring restart](docs/sessions/2026-09-20-unread-ring-restart/summary.md)_

- **Places carrying an inflated `last_worked_epoch` keep it.** Before #310 the
  backfill stamped real places hours ahead of their last turn, and the
  store is forward-only — nothing in the app writes that field backwards, so
  those rows keep a false age and a false sort position until real work
  overtakes them. A repair is a one-shot migration (re-derive each place's
  stamp from its transcript, allow a backwards write, once, under a version
  key) and was deliberately not bundled with the fix.
  _From: [2026-09-20 unread-ring restart](docs/sessions/2026-09-20-unread-ring-restart/summary.md)_

- **`claude_status` still has no negative TTL.** `claude_usage` gained one
  (`USAGE_FAIL_AT`, 60s) after a 429 that the app itself held open: the 120s
  floor between real fetches had only ever applied after a SUCCESS, because
  nothing was written to the cache on failure, so every window-focus pull went
  straight back out — 15 real requests inside one minute. `claude_status` is
  written the same way: `STATUS_CACHE` is written only on success, so the
  `STATUS_TTL_SECS` check misses and every pull re-fetches for as long as the
  page is unreachable. Lower stakes (unauthenticated Statuspage GET, no
  credentials, it did not fire once during the usage episode), which is why it
  was left alone rather than fixed opportunistically — but it is the same
  defect, and the shape of the fix is already in the file directly above it.
  _From: [2026-09-19 usage-meter degrade](docs/sessions/2026-09-19-usage-meter-degrade/summary.md)_

- **`claude_usage` has no seam around its fetch, and both review findings lived
  there.** The command calls `usage_from_oauth` directly, so the two defects
  review caught in #309 — degrading from a pre-fetch snapshot of the cache, and
  the fallback tie-break — could only be found by reading, and the first is
  guarded by a comment rather than a test. Pinning it needs a controlled
  interleaving of two network results, i.e. the fetch injected rather than
  called. Not worth restructuring for its own sake; worth doing the next time
  this path grows a third state.
  _From: [2026-09-19 usage-meter degrade](docs/sessions/2026-09-19-usage-meter-degrade/summary.md)_

- **The docs viewer has never been opened in a real browser from a real app.**
  Everything about the server is proved by unit tests over real loopback
  sockets, and everything about the page is proved in its own worktree; none of
  that is WKWebView calling `openUrl` on a `http://127.0.0.1` URL from a
  `tauri://` page, which `place-docs.md` §11.6 left open and §17.6 still
  leaves open. The permission question is closed (`opener:default` carries
  `allow-default-urls`, whose `http://*` pattern matches the whole URL); whether
  WKWebView's `open` behaves is not. Needs `app/scripts/sandbox.sh --app`, a
  human, and `WORKTREES_VIEWER_JS` pointed at a built page.
  _From: the docs-server rewrite_

- **The docs `ETag` is per PLACE, not per document.** `docs::fingerprint_with`
  is stat-only over the whole place, so editing one document changes every
  document's tag in it and every open tab pays one full response. Correct, just
  wasteful. The tighter version — hashing each derived file's own bytes — puts
  a disk read on the `304` path, which is the read conditional GET exists to
  avoid (measured: 0.149 ms and 410 bytes per poll, with no file IO at all). If
  it ever matters, the answer is probably a per-file stat folded in at derive
  time, not at request time.
  _From: the docs-server rewrite_

- **`viewer::refresh` holds the registry lock across a derive.** A poll that
  arrives mid-derive waits it out. At one request per second per tab that is
  unobservable, and the alternative — a second copy of the registry for the
  server to read — is a drift bug of exactly the kind `dnd.ts::predictTier`
  needs a check script for. Worth revisiting only if a place ever derives
  slowly enough to be felt.
  _From: the docs-server rewrite_

- **`mcp_install` itself has still never been clicked in the real app.** #218
  shipped Settings → Claude against the mock and headless chromium; the 2026-09-19
  session then exercised the surfaces for real in an isolated sandbox (throwaway
  `HOME`, so the state is genuinely `absent`) — the release-notes band, the deep
  link, the gear dot and the off switch are all confirmed by hand. What remains
  unexercised is the ~1s `claude mcp add` subprocess behind the busy state, which
  is exactly the shape CLAUDE.md records the mock as unable to express: its
  invokes resolve in a microtask, so no double-click window and no in-flight
  state exist there. The Home card this item used to name is gone. One pass:
  press Set up with a real `claude` on PATH and watch the button while it works.
  _From: [2026-09-18 mcp-setup-wizard](docs/sessions/2026-09-18-mcp-setup-wizard/summary.md),
  [2026-09-19 mcp-offer-surfaces](docs/sessions/2026-09-19-mcp-offer-surfaces/summary.md)_

- **Two unrelated things are now called "Claude" in Settings.** #216 put a Claude
  *status* indicator (status.claude.com, `StatusDetail`) in the chrome; #218 added
  a Claude *settings category* for the MCP server. No code conflict — they never
  touch the same component — but the status detail currently opens from the usage
  meter's popover, and a reader looking for "everything about Claude" will find
  the category and not the outage panel. Worth deciding whether the status detail
  belongs inside the category rather than only behind the chip.
  _From: [2026-09-18 mcp-setup-wizard](docs/sessions/2026-09-18-mcp-setup-wizard/summary.md)_

- **The `mcp-setup-wizard` worktree's idle base is the bare tree name.** Every
  other tree parks on `<tree>-next` (`.claude/close-out.md`); this one was created
  on a branch called `mcp-setup-wizard`, which is the shape the config exists to
  prevent — the rule is there because two worktrees sharing a base produce the
  phantom-staged-state failure recorded in that file, and a bare tree name is the
  most likely collision. Rename to `mcp-setup-wizard-next` (nothing depends on the
  old name; no PR has ever targeted it).
  _From: [2026-09-18 mcp-setup-wizard](docs/sessions/2026-09-18-mcp-setup-wizard/summary.md)_

- **Two of the drag's manual checks are still unrun.** The gesture itself is
  now verified LIVE — two drops in `app.log`, into two different projects, both
  landing correctly (v0.25.1). What has still never been exercised: dropping
  while Claude is asking a permission question (the safety argument is
  paste-vs-keystrokes, NOT that a prompt disables bracketed paste, which it
  almost certainly does not), and dropping into a session whose Claude has
  EXITED — the fix refuses that case by design, and it is worth confirming the
  refusal is visible rather than silent. Also worth one run under
  `set -g base-index 1`.
  _From: [2026-09-18 drag-pane-fix](docs/sessions/2026-09-18-drag-pane-fix/summary.md)_

- **Nothing pins tmux's `base-index`, and the app assumed it.** `tune_session`
  sets options on a session it creates but never `base-index`, so a user's
  `~/.tmux.conf` decides whether window 0 exists. The drop path no longer cares
  (it addresses a `%id`), but anything else here that spells a `:0.0` target
  would break for that user silently. Worth a sweep, and worth deciding whether
  `tune_session` should pin it.
  _From: [2026-09-18 drag-reference](docs/sessions/2026-09-18-drag-reference/summary.md)_

- **Two known edges in the MCP resource uris, both exotic, both recorded rather
  than fixed.** `uri_map`'s two-pass reservation guarantees a dirty slug's uri
  can never read as an existing slug, but two DIRTY slugs sharing one base
  (`a+b`, `a=b`) still renumber when a third that sorts before them appears, so
  a mention typed a moment earlier can resolve elsewhere after a refresh — a
  slug-derived short hash instead of a counter would be stable. And
  `safe_uri_part` uses `is_alphanumeric()`, which is not exactly the client's
  `\p{L}\p{N}\p{M}`: enclosed alphanumerics (`Ⓐ`) pass ours and fail the menu's,
  while combining marks fail ours and pass the menu's, so a decomposed `café`
  (NFD — what HFS+ produced) folds to `cafe` and becomes a collision candidate
  against a real `cafe`. Neither is reachable without a deliberately strange
  branch name; both need a general-category table to fix exactly.
  _From: [2026-09-18 mcp-resources](docs/sessions/2026-09-18-mcp-resources/summary.md)_

- **The Claude status indicator has never met a real outage, and never met
  WebKit.** `status_parse` is tested against captured `summary.json` bodies and
  the UI against the mock's four canned states, but `claude_status` has not once
  been invoked against the live page from inside a running app — worth one
  `app/scripts/sandbox.sh --app` run, ideally while `status.claude.com` is
  actually unwell. The chip is also Chrome-measured only: it is `display: block`
  with an inner flex span precisely because of the usage meter's WebKit
  shrink-wrap history, but the headless-WebKit probe that caught the meter's
  201px → 321px gap has not been pointed at it. Related and cheap: a reusable
  wrapper for that probe, since it has now been wanted twice and rebuilt from
  scratch both times. And one coupling to remember — `STATUS_WATCHED` matches
  components by ID with a name prefix as fallback; if Anthropic splits or
  renames `Claude Code` / `Claude API`, the ID match goes stale silently and the
  prefix is the only thing left holding it up.
  _From: [2026-09-18 claude-status-indicator](docs/sessions/2026-09-18-claude-status-indicator/summary.md)_

- **The MCP resource surface is barely used, and its correctness is
  unproven.** The v0.27.0 debug log recorded 1,817 `resources/list` calls
  against **2** `resources/read` in 47 hours, and zero read errors — but with
  two reads, that zero is not evidence. The cache-divergence risk the list
  watcher exists to cover (the client offering a uri it can no longer resolve,
  `-32002`) was never exercised, so the log answered "is it chatty" and not
  "is it correct". The chattiness is fixed (the watcher now digests the fields
  the list renders — see `membership()`); what is still open is whether anyone
  `@`-mentions places at all, and whether the surface is right when they do.
  Worth deciding before more is built on it.
  _From: the v0.27.0 release bump; measurements by the bug-fixes session_

- **The mock's TerminalPane throws on every place switch.** `Cannot read
  properties of undefined (reading 'dimensions')` from `TerminalPane.tsx:196`'s
  post-switch `setTimeout` into xterm — twice per switch in the harness, landing
  in the mock applog as an error. Harness-only as far as anyone has looked, but
  it is the same `fit()`-after-dispose shape that would matter in the app if
  the timer ever outlived a real pane. Also owed to the harness: a project
  fixture with NO origin, so the topbar link's "hidden until known" state and
  the menu's "No origin remote" message have a row to be seen on; and one
  click on the topbar link in the sandbox app, which nobody has done yet.
  _From: [2026-09-16 remote-links](docs/sessions/2026-09-16-remote-links/summary.md)_

- **The ✎'s suggestion filter is coupled to Claude Code's rendering, and one
  case was never observed.** It treats a prompt body that starts in SGR 2 (dim)
  as Claude's own suggested follow-up, because that is how 2.1.269–2.1.273
  paint it. Two risks. If an upgrade changes the attribute, the pencil silently
  goes back to lighting for every suggestion. And if text typed during a TURN
  is drawn dim too, the filter hides real queued drafts and `Draft::queued`
  becomes dead — no busy pane had unsent typed text when this was measured, so
  it is unverified in both directions. Add both to
  `docs/ai-profiles-manual-checks.md` (is the suggestion still dim; does ✎ stay
  lit for text typed mid-turn), and consider a fixture-refresh script that
  dumps a live prompt line's bytes into the test module.
  _From: [2026-09-16 dim-suggestion](docs/sessions/2026-09-16-dim-suggestion/summary.md)_

- **Guard against a second `## [Unreleased]` header.** The duplicate this item
  used to report is GONE — it existed from `59dc918` to `0cbdce7`, and the
  v0.24.0 release commit `9ce5a77` removed both headers with the entry it
  worried about shipping correctly inside the 0.24.0 section. What remains is
  the hazard, and it nearly recurred in #215: the merge-base had ZERO
  `[Unreleased]` sections (the release had consumed it) and two branches
  independently re-created one, which is exactly how the first duplicate
  appeared. Release step 1 moves *the* `[Unreleased]` section into the version
  heading, so with two, whichever is not cut ships in no release notes at all.
  A `make lint` / CI grep failing on more than one `^## \[Unreleased\]` is the
  whole fix and there is none today.
  _From: [2026-09-16 dim-suggestion](docs/sessions/2026-09-16-dim-suggestion/summary.md),
  re-confirmed [2026-09-18 mcp-resources](docs/sessions/2026-09-18-mcp-resources/summary.md)_

- **The tmux pane drops replies to tmux's attach-time queries.** `onData` is
  wired only after `term_open` resolves, and xterm fires a data event into no
  listener for anything parsed before that — so tmux's DA / colour / blink
  burst on attach may go unanswered and tmux keeps its defaults. Harmless so
  far (nothing visible), but it is the same shape as the dock-shell bug from
  the other side: the fix there reports `replay: 0` for tmux and leaves this
  alone. Wire `onData` before `open`, gated on the attach id the way `write`
  already is, and confirm with `termreplay-check.mjs`'s tmux case.
  _From: [2026-09-11 shell-replay-mute](docs/sessions/2026-09-11-shell-replay-mute/summary.md)_

- **A drift guard for the Escape stack.** Every modal surface must call
  `useEscape`; a new dialog written with its own `window.addEventListener(
  "keydown")` regresses to the terminal-focus hole silently (#194's branch-chip
  popover did exactly that, a day before #196). An `esc-check.mjs` in the
  `dnd-check` family could parse the sources for `.scrim` / `.modal-scrim` /
  `.menu-catch` render sites and fail on any component that paints one without
  a `useEscape(` call — and on any bare Escape `keydown` listener outside the
  documented exceptions (the inert usage panel, the inline rename editors).
  _From: [2026-09-07 esc-modals](docs/sessions/2026-09-07-esc-modals/summary.md)_

- **A WebKit probe as a check script.** The mock harness is Chrome; the app is
  WKWebView, and a `<button>` flex container sized differently enough there to
  drop every label in the usage meter while every gate stayed green. The
  session's Playwright-WebKit probe (`addStyleTag` a candidate rule, re-measure,
  edit only when the number moves) should become `app/scripts/webkit-check.mjs`
  — or at minimum a recipe in `docs/` — so the next flex-inside-a-button change
  has somewhere to run.
  _From: [2026-09-07 usage-meter-home](docs/sessions/2026-09-07-usage-meter-home/summary.md)_

- **Cut the usage-meter placements David does not keep.** Strip / Footer / Rail
  shipped together so he can live with each; once one wins, remove the others
  (keep `Off`) and the `.statusbar` row can go for good if Footer loses.
  _From: [2026-09-07 usage-meter-home](docs/sessions/2026-09-07-usage-meter-home/summary.md)_

- **The usage popover says only live / snapshot.** A "polled 2m ago" line (the
  design canvas had one) would tell a stale bar from a fresh one at a glance;
  `fetched_at` is already in the payload.
  _From: [2026-09-07 usage-meter-home](docs/sessions/2026-09-07-usage-meter-home/summary.md)_

- **Filter Enter selects the first VISIBLE row, so a match inside a collapsed
  tier group selects nothing and just closes the overlay.** Deliberate: the
  DOM order already encodes sort/collapse/hidden tiers and a second ordering
  would drift. The fix is auto-expanding groups that contain matches while a
  filter is typed (the text filter already hides EMPTY groups; project headers
  with zero matches still render with a `0`, which is the same question).
  Related: the tree has NO arrow-key navigation — ⌘K is the keyboard path —
  decide after Usage data says whether anyone wants it.
  _From: [2026-09-05 ui-overhaul](docs/sessions/2026-09-05-ui-overhaul/summary.md)_

- **The dev/sandbox build logs into the INSTALLED app's `app.log`.** `APP_IDENT`
  is a const, so `sandbox.sh --app`'s identifier override moves the config dir
  but not the log; a sandbox run that scans every real `~/.claude` session can
  write facts about the user's live sessions into the file they paste into bug
  reports (why the draft sampler logs counts only unless `WORKTREES_TRACE_DRAFTS`
  names a path). Derive the log dir from the runtime identifier.
  _From: [2026-09-05 ui-overhaul](docs/sessions/2026-09-05-ui-overhaul/summary.md)_

- **Usage heatmap blind spots.** No key, so invisible: combobox popup rows
  (`.combo-item` — branch switcher, new-worktree base picker), context-menu
  `pop-item`s without a `title`, non-button click targets (`.sb-label`, the
  Claude-usage chip rows, `.viewer-tag`, StatusSheet `Row`), two over-long static
  titles (FilesPane "Show what this branch changed…", ProjectSheet "re-seed
  declared copies…"). Coarsening: `closest("[data-testid]")` keys an untitled
  control inside the sync/import modals as `sync-modal`/`import-modal`. Fix with
  `data-track` where a row shows up dark for the wrong reason; leave the rest
  until the data asks.
  _From: [2026-09-05 ui-overhaul](docs/sessions/2026-09-05-ui-overhaul/summary.md)_

- **Read Settings → Usage after two weeks, then cut.** The lenses went by
  decision, not data; the next round (project headers under a filter, the sort
  menu, Home's resume list, the dock rail, `PanelRightClose/Open` icons that
  nothing imports) should go by the heatmap. Install first — the metrics only
  start with a build that has them.
  _From: [2026-09-05 ui-overhaul](docs/sessions/2026-09-05-ui-overhaul/summary.md)_

- **Cut v0.20.0.** #183 (brief / `--name` / MCP `create_worktree` single-pane /
  `place_status` agents) and #184 (strays in `ls --json` + app flag + doctor
  `stray-worktree`; profile `worktrees_mcp_mutations`) sit in `[Unreleased]`.
  Nothing of the agent workflow is usable from an installed binary until this
  ships. Then, in valleos: `claude mcp add -s user worktrees -- worktrees mcp
  --mutations` (cwd discovery makes per-repo `.mcp.json` redundant — drop it),
  brief one place from `(main)`, and test the two things no suite here can:
  `SendMessage` reaching a BUSY worker, and `notify_when_idle` coming back.
  Write the orchestrator loop into valleos' CLAUDE.md once it has run.
  _From: [2026-09-02 agent-brief](docs/sessions/2026-09-02-agent-brief/summary.md)_

- **Plan tab, next slices.** #323 shipped the dock's Plan tab (a lenient
  reader over the planning-with-files files, `worktrees_core::plan`; brief-
  first header over one status band; a "Generate plan" paste on the empty
  state). Left on the table, roughly in order of value: (1) "what Claude last
  said" as a band item, from the transcript tail dated by its own `timestamp`
  (`transcript_epoch` already tails that file); (2) per-phase checkbox items
  (text + done) in `PlanSummary`, one additive field, which unlocks the
  stepper and checklist directions on the design canvas and a "next" card;
  (3) "Generate plan" on a STALE plan, not only an empty place, and a re-read
  of `ops::PLAN_PROMPT` after its first real use; (4) a mock fixture where
  the brief is stale relative to the plan — the brief-first header's weakest
  case, uncovered today; (5) `app/scripts/mock-static.sh` for the
  `VITE_MOCK=1 vite build --base ./` bundle that was shared twice as a
  private artifact, and a `sandbox.sh --seed-plans` that writes the four
  plan shapes (template under `.planning/<id>/` + `.active_plan`, freeform
  at the ROOT, brief-only, nothing) so the hand test is repeatable —
  today's seed lives only in the session's `progress.md`. The `.plan-phases`
  list past eight rows is a bounded nested scroller; noted, not owed.
  _From: [2026-09-22 project-status-pane](docs/sessions/2026-09-22-project-status-pane/summary.md)_

- **Agent workflow, next slices (parked by design).** One agent per place at a
  time is the stance; the door left open is **sub-places**
  (`communications/<task>` worktrees off `communications-next`). Also parked:
  `notify_when_idle`'s one-liner as status (nothing captures it yet; the Plan
  tab now shows the plan's own progress — `worktrees_core::plan` — and the
  `progress.md` tail is the natural next field there), a `worktrees agents`
  view, and a `worktrees adopt <path> [--name]` verb wrapping `git worktree
  move` once the doctor remedy has been typed by hand more than twice. The harness pass for the ⊟ flag + Project-
  sheet stray section is still owed (tsc only).
  _From: [2026-09-02 agent-brief](docs/sessions/2026-09-02-agent-brief/summary.md)_

- **Cross-session inbound holds by default under bypass-permissions.** A
  receiver in bypass mode HOLDS a message for approval unless the sender also
  bypasses; a `-p` worker needs `--settings '{"crossSessionInbound":"accept"}'`.
  Not hit yet; the day a worker "never got the brief", this is where to look.
  _From: [2026-09-02 agent-brief](docs/sessions/2026-09-02-agent-brief/summary.md)_

- **The Writing Tools override is a workaround for an OS bug.** The app adds
  `allowsWritingToolsAffordance` → NO to wry's WKWebView subclass because
  macOS 26 asserts inside the affordance it would otherwise float over a
  selection. Two ways this stops being ours: Apple fixes the assertion (re-test
  by deleting the block and selecting text — the Campo lines in the unified log
  are the tell), or wry/tauri exposes
  `WKWebViewConfiguration.writingToolsBehavior`, at which point one config line
  replaces the added method. Until then, leave it: the failure mode is the app
  aborting mid-keystroke.
  _From: [2026-08-29 writing-tools-crash](docs/sessions/2026-08-29-writing-tools-crash/summary.md)_

- **The status-check stream (#171–#174, #179) shipped with its manual passes
  still owed.** Two things the mock cannot express: one `app/scripts/sandbox.sh
  --app` pass on main (click-select feel, the row ▸ hover, ⋯ Close, the
  status sheet, ONE real Ask Claude run against real latency), and
  `docs/ai-profiles-manual-checks.md` **§11** — six checks for the repo's
  first headless claude spawn, of which fail-closed (no spawn, clean error)
  and timeout (no orphan; proves the `exec` in the sh line) are the
  load-bearing pair.
  **#179 (v0.19.1) added to the debt rather than paying it**, and its share is
  the timing-shaped half: select a session-less place and watch the inline
  panel arrive under a real git fan-out (the mock resolves in a microtask, so
  the gap does not exist there); re-select to confirm the `healthCache` seed
  beats a real refetch; and one real Ask Claude, which is the ONLY way the
  `patchDeclared`-then-`refresh` ordering in the new inline host ever meets the
  in-flight `list_workspace` sweep it exists to beat — nothing in the harness
  distinguishes that order from the wrong one. Same sandbox session covers all
  of it.
  _From: [2026-08-29 status-check](docs/sessions/2026-08-29-status-check/summary.md),
  [2026-08-30 status-inline](docs/sessions/2026-08-30-status-inline/summary.md)_

- **Watch the nav tiers now that clicks don't spawn sessions.** Auto-open was
  why everything read "active" and pinned/active/dormant felt useless. If
  Active/Idle don't regain meaning after living with #171, the fallback is
  grouping by activity buckets (Pinned / Recent / Stale / Dormant off
  `activityAt`, ignoring tmux) — design sketch in the archived spec. Related
  cheap follow-ups from the same spec, all deferred deliberately: fold the
  health verdict into the MCP `place_status` tool; `worktrees status --ai`
  (headless report from the CLI — the seam exists now); a workspace-wide
  triage sweep ("all my worktrees, one claude -p").
  _From: [2026-08-29 status-check](docs/sessions/2026-08-29-status-check/summary.md)_

- **The recorded media still teaches single-click-opens.** The three
  `app/scripts/record-*.py` / `shoot-profiles.py` scripts were fixed to
  double-click in #172, but the README/feature-page media they produced
  predates click-select — regenerate next time media is touched.
  _From: [2026-08-29 status-check](docs/sessions/2026-08-29-status-check/summary.md)_

- **The mock harness throws an xterm `'dimensions'` error when a mock
  terminal mounts** (`Uncaught TypeError: Cannot read properties of
  undefined (reading 'dimensions')`, from addon-fit). Pre-existing — proven
  identical on base during #172 with the change stashed and the served file
  verified token-free. Harmless to the checks so far, but it pollutes every
  console assertion with a known-noise entry; worth killing next time
  someone is in the harness terminal path.
  _From: [2026-08-29 status-check](docs/sessions/2026-08-29-status-check/summary.md)_

- **The dock-overlap fix has not been seen on WKWebView.** PR #157 is verified
  exhaustively in the mock harness (four resize paths, `getBoundingClientRect`,
  overhang 0) — but the bug was REPORTED from the real app, and every
  measurement behind the fix is Chromium's. Low risk: the flex
  automatic-minimum-size rule and xterm's inline `.xterm-screen` width are
  engine-independent, and both engines agreed on the broken behaviour. Still
  unobserved. One `app/scripts/sandbox.sh --app`, open the dock, look at the
  seam — and the same pass can close the Files → Open item above, which wants
  the same sandbox for a different click.
  _From: [2026-08-18 terminal-dock-overlap](docs/sessions/2026-08-18-terminal-dock-overlap/summary.md)_

- **The column floors are px constants, and page zoom moves the viewport under
  them.** `RAILS_W 88 + NAV_MIN 220 + MAIN_MIN 420` needs 728 CSS px; ⌘+ (PR
  #169) shrinks the CSS-px viewport, so 3× wants a ~2200px physical window and
  `fitLayout` degrades by dropping the dock but never the nav — below that,
  `mainW` goes negative and the topbar piles up. Recoverable (⌘− is ungated, so
  no zoom level can trap you) and unreachable on the display this was built for,
  which is why #169 shipped without it. Same family: `ui_rem` now reaches 22px
  and `term_size` 24px inside the same unchanged floors, with no
  `getComputedStyle` assertion for the new maxima. Wants one decision about what
  the floors mean when the viewport is elastic — probably deriving them from
  `--ui-rem` — not a patch per symptom. Also noted there: a chord pressed during
  the pre-hydration window records into `preHydration` and overwrites the loaded
  value, so ⌘+ at launch can land you BELOW a persisted 2×. One fast IPC wide,
  and shared by every pre-hydration chord (⌘B has it too).
  _From: [2026-08-29 app-zoom](docs/sessions/2026-08-29-app-zoom/summary.md)_

- **The static check scripts run only when someone remembers.**
  `termfit-check.mjs`, `dnd-check.mjs`, `relpath-check.mjs`, `ctxmenu-check.mjs`
  and now `zoom-check.mjs` guard invariants the suites structurally cannot see
  (a CSS declaration, a Rust↔TS mirror, a pure function, a layout effect's dep
  list, a chord's modifier routing) — and none is wired into `ci.yml`, the
  Makefile or `app/package.json`. They are pure Node, no browser, no fixtures,
  sub-second: one CI step running all five costs nothing. Raised in the #157
  review as informational and left out of that PR because it is a repo-wide
  call, not a bug fix's business; #156 added a fourth without changing that, and
  #169 a fifth. Note `race-check.mjs` is NOT in this set — it
  drives real source under controlled promise orders and is slower/noisier.
  _From: [2026-08-18 terminal-dock-overlap](docs/sessions/2026-08-18-terminal-dock-overlap/summary.md),
  [2026-08-18 remove-dialog-menu-clamp](docs/sessions/2026-08-18-remove-dialog-menu-clamp/summary.md),
  [2026-08-29 app-zoom](docs/sessions/2026-08-29-app-zoom/summary.md)_

- **`remove_place`'s `force` is two permissions wearing one flag, and that is a
  core problem now that a UI exposes it.** `ops.rs:1014` reads it as "remove a
  dirty tree"; `ops.rs:1055` reads the same bool to pick `git branch -D` over
  `-d`. So force+`--branch` force-deletes an UNMERGED branch — the only
  combination in the remove path that can destroy commits. The inline arm this
  repo shipped for a year was immune only because it hardcoded `force: false`;
  #156's dialog exposes force, and had to paper over the overload in COPY
  (`forceDeletesBranch` re-words the checkbox) because nothing at the UI layer
  can separate two meanings of one CLI flag. Splitting it (`--force` for the
  tree, `--force-branch` for `-D`) would make the guarantee structural instead
  of editorial. Nothing automated catches a regression here — bats models no
  branch objects and the mock says so out loud.
  _From: [2026-08-18 remove-dialog-menu-clamp](docs/sessions/2026-08-18-remove-dialog-menu-clamp/summary.md)_

- **The remove dialog's reworded warnings have never been seen rendered.** The
  harness pass covered the PRE-review copy; after the rewrite, verification was
  gates + reading only (starting vite was blocked mid-session). Three
  conditionals have never been on screen: the force-on branch label
  ("force-deleted, merged or not"), and the detached-HEAD and force-delete
  variants of the commits note. One `pnpm dev:mock` with a detached fixture and
  both boxes ticked closes it — and the same pass can check the dialog against
  #155's `.nw-*` sibling, which landed in the same shell mid-flight.
  _From: [2026-08-18 remove-dialog-menu-clamp](docs/sessions/2026-08-18-remove-dialog-menu-clamp/summary.md)_

- **Nothing checks the new-worktree verdict against `ops.rs`.** The dialog's
  verdict line reimplements `cmd_new`'s decision ORDER by hand — and that order
  is not the obvious one (core reaches its holder logic only when the derived
  directory does not exist, `ops.rs:417`), so the first version got four cases
  wrong before review caught them. This is the same exposure `dnd-check.mjs`
  exists to cover for `store::reconcile`, minus the checker: a change to core's
  create path leaves a frontend that is confidently wrong and passes every test.
  A parser-based check over `cmd_new`'s branches is the obvious fix if the chain
  grows again.
  _From: [2026-08-18 new-worktree-dialog](docs/sessions/2026-08-18-new-worktree-dialog/summary.md)_

- **`remote_only` on `BranchList`, so the verdict can say "tracking".**
  `branch_names()` unions local heads with origin-only branches and strips the
  prefix, so the frontend cannot distinguish "this branch exists locally" from
  "this will be tracked from `origin/`" — two different acts that currently read
  identically ("already exists — it will be checked out here"). One extra field
  on the struct; the switcher's create row would get the same benefit.
  _From: [2026-08-18 new-worktree-dialog](docs/sessions/2026-08-18-new-worktree-dialog/summary.md)_

- **One real-app pass over the new-worktree dialog.** Merged without it: the
  sandbox app is a native WKWebView window and Playwright speaks CDP, so the
  interactive pass needs a person. Every state was asserted in the mock harness
  and the one real-timing risk (a slow `list_branches` making the verdict guess)
  was found and fixed by simulating the delay — but the harness cannot express
  what the real git fan-out does. `app/scripts/sandbox.sh --app`, hit `+`, and
  try: a new branch, an existing one, a branch another worktree holds, and
  `main`.
  _From: [2026-08-18 new-worktree-dialog](docs/sessions/2026-08-18-new-worktree-dialog/summary.md)_

- **A layout change while a shell tab is detached still replays at the wrong
  width.** PR #153 stops the pane attaching at a size that isn't its own, which
  was the reproducible case — but a ring written at one width and replayed
  after a REAL change (⌘B while flipped away, a window resize) is still raw
  bytes laid out for a grid that no longer exists, and no byte log replays
  faithfully across that. Ages out via the 256K cap. The full fix is
  terminal-state serialization (a server-side screen model, replay state not
  bytes) — parked because the degraded case is now rare and self-healing.
  _From: [2026-08-17 gitignore-cmdt-replay](docs/sessions/2026-08-17-gitignore-cmdt-replay/summary.md)_

- **Existing stores never get the `.git/info/exclude` entries.** PR #150 writes
  them only when `store::edit` CREATES the places file, so every repo that
  already had one keeps answering `git status` with an untracked
  `.worktrees.places.json` until hand-ignored. Deliberate scope cut, not an
  oversight — the candidate fix is a one-time sweep (app startup, or project
  add) running the same best-effort append for every known project root; it is
  idempotent and cannot hide a tracked file, so the only real question is where
  to hang it. #167 widened the gap by one entry (`/.worktrees-sync/`, sync's
  backup dir) — the sweep covers it for free, and the origin Mac's live
  instance was closed by a hand-append at the 2026-08-28 close-out.
  _From: PR [#150](https://github.com/penard-monkey/worktrees/pull/150),
  [2026-08-28 sync-doctor-heal](docs/sessions/2026-08-28-sync-doctor-heal/summary.md)_

- **Doctor's skipped-files scan is one `git status --porcelain -z` per repo per
  whole-project run** — root plus every linked worktree, including each
  app-side `doctor` invoke in the badge path. Same order as the checks already
  there and identical to what the heal spends on a pull, but it is new
  per-project work on a hot path; worth measuring if workspace sweeps ever read
  slow.
  _From: [2026-08-28 sync-doctor-heal](docs/sessions/2026-08-28-sync-doctor-heal/summary.md)_

- **The skipped-files finding cannot tell deliberate deletion from damage.** A
  user who unstages-deletes a tracked file the exclude set matches (a committed
  `*.log`, a tarball being retired) is told it is sync damage — and the next
  sync will resurrect it, because the heal has always taken the same view. The
  finding is consistent with the repair, but this is the one place both can be
  wrong; the honest fix (staged/`git rm` deletions are already respected as
  intent) may just be documentation.
  _From: [2026-08-28 sync-doctor-heal](docs/sessions/2026-08-28-sync-doctor-heal/summary.md)_

- **One real-app click on Files → Open for a dot-component path.** The mock
  stubs `plugin:opener|*`, so PR #151's open-path grant (scoped permission +
  `requireLiteralLeadingDot: false`) is proven by plugin-source reading and a
  standalone glob probe, never end-to-end. `app/scripts/sandbox.sh --app`,
  right-click a file under `.worktrees/…`, hit Open — one minute, and it
  closes the only unverified edge of that PR. (The sandbox pass that followed
  exercised the menu's copies, not Open.)
  _From: PR [#151](https://github.com/penard-monkey/worktrees/pull/151)_

- **Sync v2: SSH targets, push-all, scheduling.** The hub abstraction was built
  not to preclude `rsync -e ssh` (direct Mac→Mac without carrying the SSD); a
  workspace-level "push every project" and a scheduled/auto sync are the other
  two deliberately-parked asks. All three ride the existing engine — the work
  is target plumbing and UX, not transfer logic.
  _From: [2026-08-16 sync-macs session](docs/sessions/2026-08-16-sync-macs/summary.md)_
- **The heal matcher skips patterns rsync would anchor.** A user
  `extra_excludes` entry containing `/` (e.g. `docs/*.log`) is honored by rsync
  but deliberately unmatched by the post-pull heal (conservative-by-choice), so
  a tracked file it excluded stays "deleted" after an import. Fine for the
  builtin set (no such shapes); becomes real the day someone writes one. Fix =
  teach `excluded_path` transfer-root anchoring.
  _From: [2026-08-16 sync-macs session](docs/sessions/2026-08-16-sync-macs/summary.md)_
- **Two small sync leftovers.** `~/bin/sync-macs` still exists — David deletes
  it manually (its retirement gate passed at phase 1). And the import picker
  cannot reach the "destination exists locally but isn't a workspace project"
  case; core's guards cover it, but it has never been walked by hand.
  _From: [2026-08-16 sync-macs session](docs/sessions/2026-08-16-sync-macs/summary.md)_
- **Glance at ⌘F highlights on emoji-bearing lines after the next release.**
  The emoji-width fix (graphemes addon) and the search addon landed in
  separate sessions and were only eyeballed apart — the sandbox pass for the
  width fix predated its rebase onto search. They are logically independent
  (graphemes loads before `term.open`, search after), so this is a
  one-minute confirmation, not an investigation: ⌘F for a word on a line
  with ✅/⚠️ in tmux, decorations must sit on the match.
  _From: [2026-08-17 emoji-width](docs/sessions/2026-08-17-emoji-width/summary.md)_

- **Smoke nav drag & drop in the real app.** Everything about it was verified in
  the mock harness with synthetic pointer events, and the mock answers in a
  microtask while the real `list_workspace` is a git fan-out of seconds — the
  exact blind spot CLAUDE.md's three v0.12.x bugs came from. No tooling in the
  session could drive a pointer in a native WKWebView window, so this is a hand
  pass: `app/scripts/sandbox.sh --app`, then in order — (1) drag a place from
  Active onto Pinned, it must stay pinned through the refresh that follows;
  (2) drag a pinned place onto Idle, it should unpin, land in Active and say
  why; (3) drop onto Active, nothing moves and the hint appears; (4) reorder two
  projects and see the order survive the confirming `list_workspace`; (5) drag a
  row to the nav's top/bottom edge for auto-scroll; (6) hover a collapsed group
  mid-drag for spring-open; (7) undo once after a tier change. Items 1, 2 and 4
  are the ones the harness structurally cannot express.
  _From: [2026-08-14 drag-drop-nav](docs/sessions/2026-08-14-drag-drop-nav/summary.md)_

- **The drag ghost re-renders all of App, once per frame.** `setDrag` on every
  rAF re-renders a 3500-line component for the duration of a drag. Measured
  acceptable on this machine and deliberately not optimised; a portal for the
  ghost (and gap state kept out of App) is the fix if it ever bites on a bigger
  workspace or a slower machine.
  _From: [2026-08-14 drag-drop-nav](docs/sessions/2026-08-14-drag-drop-nav/summary.md)_

- **A place dragged onto the nav's own padding does nothing, silently.** Project
  drags now accept anywhere inside `.nav-scroll`, but a PLACE row dropped
  between two groups (or below the last one) resolves no tier, so there is no
  gap and no drop. That is honest — no group means no target — but the empty
  space below a project's last group is a plausible place to aim for "the end of
  that group". Worth deciding whether the nearest group should claim it.
  _From: [2026-08-14 drag-drop-nav](docs/sessions/2026-08-14-drag-drop-nav/summary.md)_

- **Find is deliberately narrow in three places.** ⌘F on an image or binary
  viewer opens a bar that can only ever answer "no results" — it should be
  suppressed by file kind. Terminal find sees only what xterm received since it
  attached — which now includes a dock tab's RESTORED scrollback, and 5000 lines
  of it rather than xterm's 1000-line default (`TERM_SCROLLBACK`, pinned against
  `SHELL_RING` by termresize-check.mjs). Reaching tmux's own history in the main
  pane would still mean driving copy-mode, which takes over the user's pane and
  was deliberately not attempted. And the file side's
  no-Highlight-API fallback — select the active hit instead of tinting all of
  them — exists for WKWebView older than Safari 17.2 and has never been
  exercised; there is no `minimumSystemVersion` in `tauri.conf.json` to say
  whether anyone can reach it.
  _From: [2026-08-14 cmd-f-find](docs/sessions/2026-08-14-cmd-f-find/summary.md)_

- **A disabled stepper button never shows its `title`.** The markdown reader's
  A−/A+ pair carries the ⌘⌥−/⌘⌥+ hints in its tooltips, and a disabled button
  gets no pointer events — so the hints vanish exactly at the ends of the range,
  where a user is most likely to hunt for them. Still true of
  `FilesPane`'s `.zoomseg`.
  _From: [2026-08-14 markdown-zoom](docs/sessions/2026-08-14-markdown-zoom/summary.md)_

- **The markdown zoom chord has never been pressed in a real build.** Every
  ⌘+/⌘−/⌘0 assertion came from synthetic `KeyboardEvent`s in Chromium under
  Playwright; the buttons are unaffected either way. Static evidence says the
  chord reaches JS (no native menu, no `zoomHotkeysEnabled` in `tauri.conf.json`),
  and `app/scripts/sandbox.sh --app` closes it in about 30 seconds. Worth folding
  into the next real-app run rather than making its own trip. The general gap is
  the known one: the mock harness cannot answer any question about what WKWebView
  does with a key before the page sees it. **Partly answered since:** the ⌘F
  session confirmed a ⌘-chord does reach the page in a real build (⌘F is the only
  way to open the find bar, and it opened), so the remaining doubt is specific to
  ⌘+/⌘−/⌘0, which browsers normally claim for zoom.
  _From: [2026-08-14 markdown-zoom](docs/sessions/2026-08-14-markdown-zoom/summary.md)_

- **A tab index is an identity split across two files, and only one of them is
  swept.** A dock tab's NAME and STRIP live in `ui-state.json` (frontend), its
  DIRECTORY in `shell-cwds.json` (backend), and the two halves are dropped by
  different code — `closeTab` drops all three, `remove_place` drops both sides,
  but every other path drops one and keeps the other. That asymmetry produced
  two of the six defects this session (a new tab inheriting a remembered
  index's name and directory; untracking a project destroying the frontend half
  while the backend kept its own). The remaining accepted case is a place
  removed and recreated while the app is closed. Worth considering whether tab
  identity should live in ONE place — most likely the declared store — rather
  than being kept in sync by convention.

  There is now a THIRD store on the same split key: `term-history/<stem>/` holds
  each tab's saved scrollback and its generated ZDOTDIR. It follows the backend
  half's rules (dropped on an explicit close and on `remove_place`, kept on
  `close_place`, swept at cold start) and adds an age horizon of its own, because
  it holds CONTENT rather than a path — a reused index would inherit someone
  else's output, not merely their directory. That raises the stakes on
  consolidating tab identity; it does not change the shape of the answer.
  _From: [2026-08-14 terminal-tab-memory](docs/sessions/2026-08-14-terminal-tab-memory/summary.md)_

- **The mock harness models no shells, no directories and no time.** It CAN
  model `close_place`/`open_place`, and the two session-down defects this
  session got through only because nothing had ever driven it there — a gap in
  what we exercise, not in what the harness can express. A short scripted pass
  over the state machine's transitions (session up/down, place switch, add,
  close, restart) would have caught both, and would keep catching them; the
  Playwright runs here were hand-driven each time.
  _From: [2026-08-14 terminal-tab-memory](docs/sessions/2026-08-14-terminal-tab-memory/summary.md)_

- **A just-created worktree wears the base tip's age** — "5d" seconds after
  creation, until work or a commit lands in it. Accepted, but the blast radius
  grew: this used to be a nav-tree quirk, and now that ⌘K, the Recent lens and
  the home Resume list all rank on `activityAt`, a fresh place sits wherever its
  base branch's last commit puts it in **every** list. The fix, if it ever reads
  wrong in practice, is a creation epoch in the declared store — not a special
  case in the clock. (The other half of this item, "⌘K and Resume still rank on
  opens", was closed by the cmdk-activity-order session.)
  _From: [2026-08-10 nav-activity-age session](docs/sessions/2026-08-10-nav-activity-age/summary.md),
  widened [2026-08-11 cmdk-activity-order](docs/sessions/2026-08-11-cmdk-activity-order/summary.md)_

- **⌘K lists `(main)` places; the Recent lens filters them out.** Both survived
  the ordering unification untouched, so the asymmetry is now the only thing
  left that makes those two lists disagree. Arguably right — the switcher is for
  jumping anywhere, Recent is for resurfacing work — but it has never actually
  been decided. Worth one deliberate call rather than leaving it as an artifact
  of two different filters.
  _From: [2026-08-11 cmdk-activity-order](docs/sessions/2026-08-11-cmdk-activity-order/summary.md)_

- **The backend 3 s poll loop is the largest remaining background cost.** v0.9.1
  gated every FRONTEND periodic cost on window visibility, which is what killed
  the git-sweep storm — but the setup thread in `app/src-tauri/src/lib.rs` still
  runs `session_fingerprint()` (a `tmux list-sessions` spawn) plus
  `claude_activity()` (read_dir + parse + `pid_alive` per probe) **every 3
  seconds regardless of visibility**, and the auto-fetch pass fires a `git fetch`
  per root on the same ungated thread — real battery on a docked laptop
  overnight. The shape to copy already exists: push a mode from the frontend the
  way `set_fetch_interval` does, 3 s focused → 20-30 s unfocused → parked when
  hidden, with one immediate tick on the visible edge. Measured floor: a hidden
  v0.9.1 window still spawned tmux on this cadence.
  ⚠ **Since v0.10.0 this loop also carries the afterglow's completion edge**
  (`completion_edges` in lib.rs), which is exactly what lets a task finishing
  while the window is hidden still light its dot. Parking the loop when hidden
  would silently drop those completions until the next launch's backfill —
  slowing the cadence is fine, stopping it is not, and `claude_activity()` is
  the part that has to keep running.
  _From: [2026-08-07 power-consumption session](docs/sessions/2026-08-07-power-consumption/summary.md), amended [2026-08-09 afterglow-dot](docs/sessions/2026-08-09-afterglow-dot/summary.md)_

- **The afterglow's signal path has no automated coverage, by necessity.** There
  is no fake `claude`, so the busy→ember hand-off and the `history.jsonl`
  backfill are proven only by construction (unit tests on the pure pieces) and
  against the mock harness. `docs/ai-profiles-manual-checks.md` §10 is the
  vehicle — nine checks, **not yet run against the real app even once**. The
  load-bearing ones: a session opened but never prompted must stay dark, `claude`
  run from a subdirectory must light the PLACE and not invent a store entry named
  after the subdir, and `/clear` must neither light a place nor inflate an
  existing ember. Re-run whenever the `claude` binary is upgraded — the probe
  schema and the history format are both undocumented.
  ⚠ **The busy → done → SEEN hand-off is part of this and has still never run
  for real**, in either the 2026-09-16 session that built it or the 2026-09-20
  one that fixed it twice. The check, end to end: let a place you are not
  watching finish, confirm the ringed dot, select it for a second, confirm the
  plain halo, restart the app with tmux left up, and confirm it stays plain.
  That last step is the one both backfill bugs lived in — and note the mtime
  read they hid behind survived a year of gates precisely because nothing
  automated can see a restart.
  _From: [2026-08-09 afterglow-dot session](docs/sessions/2026-08-09-afterglow-dot/summary.md), amended [2026-09-20 unread-ring restart](docs/sessions/2026-09-20-unread-ring-restart/summary.md)_

- **The afterglow's decay is a setting now (v0.23.0); its ranges are a guess.**
  Settings → Navigation → Afterglow: horizon from `DONE_HORIZONS` (1h..7d) and
  2–6 steps, geometric from a pinned 15m first boundary, defaults reproducing
  the old 12h / 3 steps. Two soft edges: 2h × 6 steps packs three boundaries
  into 40 minutes (legal, barely distinguishable), and `snapHorizon`'s NaN
  fallback hardcodes the index of the default rather than reading `DEFAULTS`
  (import cycle). Revisit both once David has lived with a longer horizon.
  _From: [2026-09-09 afterglow-decay-setting session](docs/sessions/2026-09-09-afterglow-decay-setting/summary.md)_

- **Unread completions (#211) have run only in the mock.** The afterglow dot
  now holds tier 1 with a second ring until the place is seen (selected in a
  visible window for a 1s dwell, or entered) and `mark_seen` stamps
  `Declared.last_seen_epoch`. The live busy → done → seen path needs one hand
  run in the sandbox app (no fake claude): confirm the ring, dwell on the row,
  confirm the plain halo and the stamp in `.worktrees.places.json`. Known
  blind spot, accepted: reading the session from another terminal attached to
  the same tmux leaves the place unread. Not built: mark-unread / mark-all-read
  gestures, a Dock badge count, a notification when the window is hidden.
  _From: [2026-09-16 unread-afterglow session](docs/sessions/2026-09-16-unread-afterglow/summary.md)_

- **The nav is rebuilt, not re-rendered.** `PlaceRow`, `GroupHeader`,
  `ProjectNode` and `FlatLens` are defined inside `App()` (`app/src/App.tsx`), so
  every App render gives them new identities and React unmounts and recreates the
  entire subtree — ~450-600 DOM nodes, on every refresh, every busy-dot flip and
  **every keystroke in the filter box**. The comment at the definition site
  documents the exception and justifies it on correctness grounds (no local
  state, no focus), which is sound and silent about DOM churn. All four must move
  to module scope together with `memo` — hoisting the leaf alone achieves
  nothing, since a redefined `ProjectNode` unmounts its children regardless.
  Held back from v0.9.1 deliberately: ~30 closed-over values, invisible to bats,
  and the energy measurements never implicated render churn — so measure before
  spending the refactor.
  _From: [2026-08-07 power-consumption session](docs/sessions/2026-08-07-power-consumption/summary.md)_

- **Event-driven place refresh (FSEvents) instead of the 30 s blind emit.** The
  backend force-emits `places:changed` every 30 s as a safety net for drift with
  no tmux trace — an editor writing files, a commit from a bare terminal. All of
  those are filesystem events under the project root, and worktrees nest under
  it, so one recursive `notify` watch per project covers the working trees and
  the `.git` common dir. Would cost ~zero when nothing changes and make the UI
  update in under a second instead of up to 30 — strictly better on both axes.
  Adds a dependency; keep a slow backstop for FSEvents edge cases. Same watcher
  would replace the claude probe-dir scan.
  _From: [2026-08-07 power-consumption session](docs/sessions/2026-08-07-power-consumption/summary.md)_

- **PTY → IPC coalescing (terminal throughput).** Both reader threads send one
  `Channel::send` per `read()` syscall. In tauri 2.11.5
  (`src/ipc/channel.rs:155-183`) every send becomes a webview main-thread JS
  eval, and raw payloads **under 1024 B are serialized by `serde_json` into a
  JSON array of integers** (~4 chars per byte) — so a PTY under a build emits
  few-hundred-byte reads at kHz rates and pins the WebContent process. Coalesce
  with a state machine that cannot hurt echo latency: send immediately when idle,
  and only batch (8-16 ms or 32-64 KB) once reads arrive back-to-back. Bursts
  then clear 1024 B and take the cheaper-per-byte path, and xterm gets fewer,
  larger writes. Optional companion: `@xterm/addon-webgl` with
  `onContextLoss → dispose` (DOM renderer is the sanctioned fallback) — invisible
  to bats, so it needs a manual-check doc entry.
  _From: [2026-08-07 power-consumption session](docs/sessions/2026-08-07-power-consumption/summary.md)_

- **Flaky test: `skills add installs from a local git repo and pins the commit`**
  (`test/skills.bats:175`) failed on macOS CI only, passed locally and on Linux,
  and passed clean on re-run. A `git clone file://` test. Worth pinning down
  before it trains everyone to re-run CI on red.
  _From: [2026-08-07 power-consumption session](docs/sessions/2026-08-07-power-consumption/summary.md)_

- **Flaky test: `codex_usage::tests::fake_cli_auth_classification_and_rpc_failure_do_not_invent_logout`**
  (`crates/worktrees-core/src/codex_usage.rs`) failed on ubuntu CI only, on
  #443's first run (run 37462006555): `left: "unavailable"`, `right:
  "unsupported_auth"`. That PR touches no core code, and the same tree passed
  on the next run and locally. A fake-CLI test, so look first at what it races
  against (spawn timing, a timeout that a slow runner crosses) before the
  classification itself. Two leads from 2026-10-21: a fake CLI that fails to
  spawn reads as `unavailable`, and #526's Linux run lost a codex_usage
  fake-CLI test to ETXTBSY (another test's fork holding the fake's write fd;
  `fix/test-exec-etxtbsy`), so re-check this one once that lands. And
  codex_usage still has the shape #522 took out of kimi_usage: a hard 2 s
  `Drop` grace (`codex_usage.rs` ~:199) and 2 s wall-clock waits in its
  fake-CLI lifecycle test. A failure that lasts ≈ the bound (read the
  previous sorted test's finish against FAILED in the CI log) is a timeout,
  not a lost signal.
  _From: 2026-10-06 in-app-editor lane (#443); [2026-10-21 server-edition](docs/sessions/2026-10-21-server-edition/summary.md)_

- **Links in release notes still print raw.** `renderInline` (App.tsx) now
  handles `code`, `**strong**` and `*em*` — the markup the changelog bullets
  actually use — but not `[text](url)`. Nothing renders wrong today: links
  appear in the changelog's file header, never inside a `### ` group's bullets,
  which is all the sheet renders. The first entry that links a PR or an ADR will
  show the brackets. Not free to add: a rendered href needs `safeHref`-style
  vetting and click routing, because a click handler alone is not a boundary
  (middle-click fires `auxclick` with no `click`, so `preventDefault()` never
  runs and the WebView follows the attribute) — `markdown.tsx` already solved
  this and is the place to copy from.
  _From: [2026-08-07 release-notes markdown session](docs/sessions/2026-08-07-relnotes-inline-markdown/summary.md)_

- **`do_switch` still pays the doomed two-fetch pair.** `cmd_new` was fixed to
  ask the remote once (`ops.rs`, guarded single `git fetch origin`), but
  `do_switch` (`ops.rs:309-321`) keeps the old shape: a targeted
  `fetch refs/heads/<branch>:refs/remotes/origin/<branch>` — the request that
  cannot succeed for a branch being invented — followed by a separate base
  fetch. It matters beyond `switch`, because `new` ROUTES through it when the
  worktree already exists on another branch, so that path still costs two
  network waits. Same three-line fix, but it changes `switch`'s own semantics
  and goldens (`test/switch.bats`), so it was left out of the `new` change
  rather than smuggled in. Note the fork it leaves: a `--single-branch` clone no
  longer force-materializes a remote branch via `new`, but still does via
  `switch`. Related: on that same holder-reuse path the nav's new pending row is
  suppressed by the slug dedup (the place already exists), so the user gets
  neither the spinner nor the speedup — marking the EXISTING row busy would be
  the fix, not a second ghost.
  _From: 2026-08-07 ui-next session (new-worktree delay + warn spam)_

- **App signing + notarization** — bundles ship unsigned; install.sh strips
  quarantine on a checksum-verified install. The proper distribution tier is
  Developer ID signing + notarization so Gatekeeper passes without the
  workaround. (release.yml calls this "the later distribution tier".)
  Shape: an Apple Developer membership ($99/yr) → a **Developer ID Application**
  cert exported as `.p12` → `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`,
  `APPLE_SIGNING_IDENTITY` plus notarization credentials (`APPLE_ID` + an
  app-specific password + `APPLE_TEAM_ID`, or an App Store Connect API key) as
  repo secrets; tauri-action picks these up and runs `notarytool` itself. Note
  `TAURI_SIGNING_PRIVATE_KEY` is NOT this — it is the minisign key for updater
  artifacts, and the workflow's "signed" log lines refer to that.

  Second reason to do it, found 2026-08-13: it is also the fix for macOS
  **privacy** prompts. TCC keys an approval to the designated requirement, which
  for an ad-hoc signature is the cdhash, so every upgrade voids every grant a
  user has given. A Developer ID signature makes the requirement cert-based and
  the grants durable — for everyone, not just whoever signs their own build.

  **The Mac App Store is not an alternative route** (evaluated 2026-08-13,
  rejected): MAS requires App Sandbox, and a sandboxed process may exec only
  binaries inside its own bundle, with children inheriting the sandbox. That
  forbids shelling out to `git`/`tmux` — the stated architecture — and
  `fixup_gui_path()` exists precisely to reach homebrew's tmux, which a container
  cannot read. Worse, the tmux server would live in the container: the CLI and
  the user's own shell could no longer attach to the app's sessions, which is the
  product. Also incompatible: spawning the user's `claude` binary, reaching
  `~/.gitconfig` and `~/.ssh` for fetch/push, the self-updater (prohibited), and
  the Settings → Version button that installs a CLI onto `PATH`. Sandboxing would
  "fix" the privacy prompt by making the access impossible.
  _From: [2026-07-26 themes session](docs/sessions/2026-07-26-themes-v0.2.4/summary.md),
  expanded [2026-08-13 codesign session](docs/sessions/2026-08-13-codesign-privacy-prompts/summary.md)_

- **A parked branch signs LOCAL installs** — `bug-fixes-codesign-local-installs`
  (pushed; [PR #124](https://github.com/penard-monkey/worktrees/pull/124), closed
  not merged). Adds `SIGN_ID` to the Makefile and `WORKTREES_SIGN_ID` to
  install.sh: both re-sign what gets installed with a cert-backed identity, so
  TCC approvals survive rebuilds. Gated and verified in three states each (see
  the session summary). Parked because it fixes one machine and the same problem
  is solved for everyone by the entry above — but the Makefile half stays useful
  even after Developer ID lands, because a CI-signed release says nothing about
  what `make install-app` puts in /Applications. Resurrect with `gh pr reopen 124`,
  or fold it into the Developer ID work.
  _From: [2026-08-13 codesign session](docs/sessions/2026-08-13-codesign-privacy-prompts/summary.md)_

- **install.sh could mint a per-machine signing cert** — the zero-cost version of
  the above, for users with no Apple membership: generate a self-signed Code
  Signing cert once (`openssl req -x509` → `security import` into the login
  keychain with `-T /usr/bin/codesign` → `security set-key-partition-list` so
  codesign can use it without a GUI prompt), then sign every install with it.
  TCC only checks that the requirement MATCHES, not that the cert is trusted, so
  this makes privacy grants survive upgrades without Gatekeeper being involved at
  all. Cost: it needs the user's keychain password once, which is a lot of
  ceremony for an installer — worth doing only if Developer ID stalls.
  _From: [2026-08-13 codesign session](docs/sessions/2026-08-13-codesign-privacy-prompts/summary.md)_

- **Stale worktree/branch cleanup** — `New-icon` and `spike-demo` worktrees
  (and their branches) predate the current stream; decide merge/abandon and
  remove. `release-v0.2.3` worktree is superseded by v0.2.4. Plus a pile of
  merged/abandoned REMOTE branches from earlier streams still on origin
  (`feat/app-install`, `feat/app-self-update`, `feat/in-app-update`,
  `feat/nav-prefs`, `feat/ui-polish`, `feat/ui-redesign`, `fix/gui-path`,
  `fix/term-resize-artifacts`, `fix/ui-responsiveness`, `next`,
  `release/0.2.0|0.2.1|0.2.2`, `docs/*`, `chore/*`, `settings-next`) — squash
  merges break `git branch --merged`, so verify each against its PR before
  `git push origin --delete`. (This session's 9 branches were cleaned at close-out;
  `next-stream` and `release/0.3.2` were cleaned at the 2026-07-28 close-out.)
  _From: [2026-07-26 themes session](docs/sessions/2026-07-26-themes-v0.2.4/summary.md)_

- **cdv migration — the live hazard is still live.** Per-project settings shipped
  (#58), but `casa-del-valle-monorepo` has not been migrated, so it still runs
  two worktree tools. Two of its worktrees (`claude-work-integration`,
  `prod-reviews`) have no `.worktree.env`, and that repo's `deploy-local.sh`
  reads that absence as "not a worktree" → a global `pkill -9` that kills the
  main checkout's whole running stack. Eleven more lack `WEBSITE_PORT` and bind
  main's 3002.
  Runbook (8 steps, rollback each) and the transcribed config are archived at
  `docs/sessions/2026-07-28-project-settings/{RUNBOOK.md,cdv.worktrees.toml}`.
  **Blocked on step 0:** verify `apps/mobile/google-services.json` (sender id
  `86759926600`) against the Firebase console — the old script's `relink --all`
  replaced `general-fixes`' only real copy with a symlink on 2026-07-27 21:33
  and `ln -sfn` leaves no backup.
  ⚠ **Do not use `worktrees init` there.** Verified against the real repo: it
  suggests `apps/backoffice/.env.local` as a link (must be `copy` — a script
  rewrites it, so a link writes through to main and breaks every worktree at
  once) and emits `POSTGRES`/`LOCALSTACK` where the scripts read
  `PG_PORT`/`LS_PORT`, missing `WEBSITE` and `META_MOCK`. init now warns about
  both classes but cannot infer them.
  Also out of reach: 4 registered worktrees outside `.worktrees/` (three under
  `.dmux/`, one sibling) that `provision --all` cannot see.
  _From: [2026-07-28 project-settings session](docs/sessions/2026-07-28-project-settings/summary.md)_

- **A `[compose] project` template on a `_`-led prefix names a stack docker
  refuses.** Since gap 8 a prefix never starts with `-`; one that would (a
  checkout in `.dotfiles`, `[project] prefix = "-x"`) starts with `_`. So
  `project = "{prefix}-wt-{slug}"` renders `_x-wt-feat`, and Docker Compose
  (v5.1.4, measured) refuses it: a project name must "start with a letter or
  number". The `-x-wt-feat` it rendered before was refused in the same words,
  so nothing that worked broke, but no `-`- or `_`-led prefix has ever been
  able to run a compose stack. The shape of a fix: `compose_project_name`
  trims leading `_`/`-` after `sanitize_prefix`, and `recorded_compose_project`
  the same, so teardown still names what was started.
  _From: Server Edition Phase 2, slice 0 (`fix/p2-slice0-hardening`; the proposal's §8, gap 8)_

- **Project-settings polish** — small, all from the same session:
  - `app/src/mock/install.ts`'s `SUGGESTED_TOML` is a hand-written fixture, not
    a mirror of `init::render()`, so the harness preview lacks init's warnings.
    No user-facing drift (production uses the real emitter).
  - A refresh-raised error is retracted by identical-string match; two sources
    producing byte-identical text would cross-clear.
  - The 4s arm auto-disarm is tight for "Kill &lt;session&gt; — whole session?".
  - `doctor`'s session-drift scan skips `(main)` on named-place runs.
  - Spec §4 still says "the same rules apply to `[compose] file`" — true per
    entry, but the key is `files` now.
  - `store.rs`'s `DirLock` still uses 15s-mtime staleness, contradicting
    `DESIGN.md:205`'s PID-liveness mandate. `provision.rs` deliberately did not
    copy it; the store's own wart remains.
  _From: [2026-07-28 project-settings session](docs/sessions/2026-07-28-project-settings/summary.md)_

- **Global summon hotkey (v0.3.2)** — OS-level chord (tauri global-shortcut
  plugin) that fronts the window and drops straight into the ⌘K switcher —
  summon → fuzzy-jump → attach in one motion. Prerequisite (the switcher) now
  exists (#52). Needs capabilities entry + a key-capture setting widget.
  _From: [2026-07-27 settings session](docs/sessions/2026-07-27-settings-and-audits/summary.md)_

- **Work-stream framing sweep** — README + repo description + app tagline now
  say "a durable place for every work stream"; DESIGN.md, install.sh output,
  and remaining app copy still lead with "one worktree per branch". Align.
  _From: [2026-07-27 busy-dots session](docs/sessions/2026-07-27-busy-dots-nav-home/summary.md)_

- **Eyeball busy dot in the real app** — the dot was rewritten this session
  (#49): now reads `~/.claude/sessions/*.json` (busy→green blink,
  waiting→amber). Validated via mock harness + screenshots; still not observed
  in the real Tauri app against a live claude session (probe-file read + PID
  liveness are the untested-in-prod paths). **Now carries a second question**:
  the park-residue guard (#140) has also never run against a real probe. Both
  answer in one pass — write two probe files against live pids, one `busy` with
  `parkedJobId` and skewed stamps (must stay dark) and one `busy` with equal
  stamps (must light), then `app/scripts/sandbox.sh --app`. The natural sample
  was deleted to unstick the dot before anyone thought to keep it.
  _From: [2026-07-27 settings session](docs/sessions/2026-07-27-settings-and-audits/summary.md),
  widened [2026-08-17 parked-busy-dot](docs/sessions/2026-08-17-parked-busy-dot/summary.md)_

- **Does a parked `waiting` probe pin the amber dot too?** The park-residue fix
  (#140) guards the `busy` arm of `claude_activity` only. If a session can be
  parked while its status is `waiting`, the same stale-status residue would pin
  an amber "needs input" dot forever — one word to fix (`"waiting" if
  !delegated`), but no probe on this machine has ever shown that shape and it is
  unknown whether the CLI even allows parking from a blocked prompt. Find out
  before adding the guard; a wrong guess darkens a dot that should be lit.

- **Nav / settings backlog (from 2026-07-27 audits)** — verified but not-yet-done
  items from the settings evaluation + ctx-menu audit. Full detail in that
  session's archived `findings.md` (`planning.tar.gz`). In rough priority:
  - _Confirmed bugs:_ `note-focus-terminal-steal` (note keystrokes land in the
    shell when editing a note on a non-selected live place); `github-url` branch
    not percent-encoded (`#`/`%` → wrong page).
  - _UX gaps:_ success/warning output discarded by `runCmd` (branch-steal on name
    collision, remove scope lines); dirty-remove says "pass --force" the GUI can't;
    no EOF signal → out-of-band detach freezes the terminal; "Close" is the secret
    lifecycle reset (no affordance says so); "Open on GitHub" mislabeled + drops
    branch link for GitLab/Bitbucket; open ctx-menu reshuffles on the 3s poll;
    native WKWebView menu leaks over popovers.
  - _Zero-knob fix:_ `origin/HEAD` base detection to replace the rejected
    default-base setting (+ fix the "base (default: main)" placeholder lie).
  - ~~_Test infra:_ mock fault-injection (no mock `CmdResult` returns `ok:false`, so
    the error-banner path is untestable headlessly).~~ **Done 2026-08-07** — a
    `new_place` branch containing `fail` returns `ok:false`, which is what made the
    rejected-create path testable. Only `new_place` has it; the other commands still
    always succeed, so widen it where a failure path needs covering.
  - _ai-command phase 2:_ editable AI command — needs a comment-preserving
    `cfg_set` writer in worktrees-core first.
  - ~26 polish items (menu keyboard/ARIA, mock parity drifts, minor labels).
  _From: [2026-07-27 settings session](docs/sessions/2026-07-27-settings-and-audits/summary.md)_

- **Better desktop-app README gif** — current `docs/media/desktop-flow.gif`
  is driven against the mock harness, so the embedded terminal shows the
  "mock terminal — design harness" banner. Re-cut from the real Tauri app
  (live tmux + AI CLI in the pane); consider trimming the flow and resting on
  the overview rather than the terminal. Recorder: `app/scripts/record-readme.{sh,py}`.
  _From: 2026-07-27 readme-media session_

- **Dock file viewer: editing beyond markdown.** A markdown file's Source view
  is now a textarea with ⌘S (`.srcedit`, guarded by `app/scripts/mdedit-check.mjs`),
  and the exception stops there: markdown source is the one kind rendered
  WITHOUT highlighting, so it loses only the line-number gutter. Widening it to
  code means giving up highlighting, the gutter and ⌘F's match painting, or
  bringing in CodeMirror or equivalent — still a real decision, and one CLAUDE.md
  currently rules out ("no UI libraries" names editors). The read-mode
  highlighter is hand-rolled (`app/src/highlight.ts`) and deliberately
  approximate: it does not parse, so exotic constructs can mis-colour. Known
  gaps: Rust char literals are uncoloured (the same rule that keeps `&'a str`
  lifetimes correct), and `.m` is assumed C-like rather than MATLAB.
  _From: [2026-08-03 files-viewer session](docs/sessions/2026-08-03-files-viewer/summary.md)_

- **Smoke the v0.8.0 Files tab in the REAL app** — shipped on mock-harness
  evidence only. Three things the mock cannot prove: `read_file_base64` against
  real bytes (a multi-MB PNG, the 4 MiB truncation branch), the refusal of
  `file:`/`data:` links in a real WKWebView, and whether WKWebView's middle-click
  follows an href the way Chromium does. Also worth eyeballing a big real README
  and a deep tree for scroll/perf.
  _From: [2026-08-03 files-viewer session](docs/sessions/2026-08-03-files-viewer/summary.md)_

- **A global React error boundary.** There is none above `App` (`main.tsx`
  renders `<App/>` bare), so any uncaught throw unmounts the root and leaves a
  blank window with no way back but a restart. The Files tab now has a local
  `ViewErrorBoundary`, which only covers the viewer body. A top-level boundary
  that shows the error and offers a reload — routed through `applog` — would
  turn a class of crashes into a recoverable pane.
  _From: [2026-08-03 files-viewer session](docs/sessions/2026-08-03-files-viewer/summary.md)_

- **Markdown viewer gaps** (all small, none blocking): only 7 HTML entities are
  decoded (`&copy;`, `&hellip;`, numeric refs render literally — zero occurrences
  in this repo's docs today); heading slugs are GitHub-style but not
  de-duplicated, so two headings with the same text share an id; a 1000-level
  nested list takes ~1.2s to build; footnotes (`[^1]`) render as literal text
  since marked core has no footnote extension.
  _From: [2026-08-03 files-viewer session](docs/sessions/2026-08-03-files-viewer/summary.md)_

- **Smoke the v0.5.0 dock + drag in the real app** — neither is verifiable in
  the mock harness: (1) manual sort drag (fix was `dragDropEnabled:false`;
  WKWebView-only behavior), (2) owned dock shells — replay after tab
  flip / ⌘J, detach-not-kill mid-command, exit → Restart, no orphan `zsh -l`
  after app quit (`ps` check). The tmux-sidecar lifecycle-edges item from the
  2026-07-28 session is superseded: sidecars were replaced wholesale by owned
  PTYs in v0.5.0.
  _From: [2026-07-29 right-panel session](docs/sessions/2026-07-29-right-panel/summary.md)_

- **Right-panel review nits** (deliberately left): `--nav-w`/`--dock-w` CSS vars
  still written by App's layout effect — ⚠ **"nothing consumes them" is wrong**,
  and acting on it as written would have shipped a bug: `App.css:30` uses
  `var(--nav-w)` in the base `.app` rule and `tokens.css:113` defines it as
  `300px`. The inline `gridTemplateColumns` always overrides it, so the base
  rule is a fallback that never applies in practice — but deleting the effect
  without also re-pointing those two lines leaves the fallback resolving to a
  stale 300px. `--dock-w` **is** genuinely dead now (the 2026-08-11 session made
  the dock a flex sibling rather than a grid column). Three files, so it wants
  its own change;
  `place_session_cwd` doc comment still explains sidecar-name stability;
  combobox Enter with a highlight index stale after a filter shrink falls back
  to raw text (acceptable, but a bounds-clamp on `hi` is one line).
  _From: [2026-07-29 right-panel session](docs/sessions/2026-07-29-right-panel/summary.md),
  corrected [2026-08-11 space-workbench](docs/sessions/2026-08-11-space-workbench/summary.md)_

- **tmux gate: manual `[Y/n]` run + PATH hygiene.** The installer's
  interactive macOS brew prompt (install.sh `require_tmux`) has never been
  exercised on a real tty — one live run on a tmux-less mac. Separately,
  every banner Re-check re-prepends the std-dirs block to PATH
  (`fixup_gui_path` is re-entrant now; dups harmless but unbounded) — add a
  dedupe pass, and while there reconsider runtime `std::env::set_var` vs
  handing a computed PATH to spawns (POSIX getenv race, accepted for now).
  _From: [2026-07-30 tmux-gate session](docs/sessions/2026-07-30-tmux-gate/summary.md)_

- **Verify single-pane "New" on a real mac.** PR #70 makes app-created
  places single-pane (no auto-install; `then:` hint instead) — confirmed via
  bats shims only; one real app "New" on a lockfile repo to confirm pane
  layout + hint.
  _From: [2026-08-01 single-pane-new session](docs/sessions/2026-08-01-single-pane-new/summary.md)_

- **CI has never run against several merged changes.** PR #82 merged while
  GitHub's queue was backed up and no workflow run was ever created, so
  `--auto` had no required check to wait on. PR #80 (empty-project onboarding)
  then merged with its checks stuck pending during the same incident — a
  deliberate call, on the strength of the local gates. Local gates cover
  everything ci.yml does except the app-crate build on ubuntu, and nothing in
  this stream has been verified on Linux at all. Re-run CI on main once the
  queue is healthy, and if it keeps swallowing runs, consider whether a required
  check should gate merges at all (today nothing does).
  _From: [2026-08-06 usage-countdown session](docs/sessions/2026-08-06-usage-countdown/summary.md),
  [2026-08-06 empty-project-onboarding session](docs/sessions/2026-08-06-empty-project-onboarding/summary.md)_

- **First commit is only offered from the new-worktree form.** A tracked repo
  with an unborn HEAD gets its "Create initial commit" action when you click
  **New worktree** and nowhere else. If that state proves common, the project
  row is the more discoverable home for it.
  _From: [2026-08-06 empty-project-onboarding session](docs/sessions/2026-08-06-empty-project-onboarding/summary.md)_

- **Usage credits in the widget.** The oauth/usage endpoint's `spend` object
  carries extra-usage credits (balance, cap, severity); skipped in v0.7.0
  because credits are disabled on this account. Add a fourth row when enabled.
  _From: [2026-08-02 usage-widget session](docs/sessions/2026-08-02-usage-widget/summary.md)_

- **Multi-harness usage rows.** Widget is Claude-only by design today; when
  the app grows other harnesses, generalize to one provider per row group
  (backend already isolates the Claude source behind a single command).
  _From: [2026-08-02 usage-widget session](docs/sessions/2026-08-02-usage-widget/summary.md)_

- **App button for `worktrees init --diff`.** `doctor` now emits an
  `undeclared` finding when a gitignored file exists that `.worktrees.toml`
  never learned about, and the app already renders it (`ProjectSheet.tsx` maps
  all findings; `place: null` correctly marks no row). What's missing is the
  action beside it — Relink and Provision have buttons, this doesn't.
  _From: [2026-08-05 undeclared-drift session](docs/sessions/2026-08-05-undeclared-drift/summary.md)_

- **`doctor --strict` is credential-only for `undeclared`.** By design: an
  undeclared `.env*` is Info, so `--strict` (which promotes Warn→Error) never
  fails on it, matching how `--strict` treats `copy-stale`. If a project wants
  undeclared `.env*` to fail CI too, that knob does not exist yet.
  _From: [2026-08-05 undeclared-drift session](docs/sessions/2026-08-05-undeclared-drift/summary.md)_

- **Glob `path` inside `[[file]]` — evaluated and DECLINED, recorded so it is
  not re-litigated.** It costs the two things that make the format work:
  per-entry `mode` (link vs copy is load-bearing) and "declared but missing =
  warning". cdv's real config is 6 stanzas. Reopen only for a repo where one
  stanza per package is genuinely painful, and prefer extending `init --diff`
  even then. Same session ruled out a `.gitignore`-style `.worktreeinclude`
  file for the same reasons plus two more (security surface, and two-thirds of
  `.worktrees.toml` isn't files).
  _From: [2026-08-05 undeclared-drift session](docs/sessions/2026-08-05-undeclared-drift/summary.md)_

- **cdv migration to `.worktrees.toml`.** Still the open item from the
  project-settings proposal (§12): delete `scripts/worktrees.sh`'s stack-mode
  block in one commit, transcribe `[ports] base` from cdv `main` (not the
  proposal doc), and run `provision` against the two unprovisioned worktrees
  before anyone runs `deploy-local.sh` in either.
  _From: [docs/proposals/project-settings.md §12](docs/proposals/project-settings.md)_

- **No automated UI tests exist at all.** The mock harness makes the app
  drivable headlessly (Playwright), and three scripts already drive it to
  produce media — but nothing asserts behaviour. Both HIGH findings in the last
  two AI-profiles reviews were UI bugs, and one of them (skill toggles saved on
  `onBlur`) exists *only* on WKWebView, the engine the harness does not run —
  so a headless suite would not have caught it either. Worth pairing a spec
  suite with at least a smoke pass in a real WebKit.
  _From: [2026-08-06 ai-rules-layer session](docs/sessions/2026-08-06-ai-rules-layer/summary.md)_

- **`--` end-of-options in core's arg parsers.** ADR 0001 forbids repo-supplied
  argv; the MCP server enforces the same at its own boundary with `safe_arg`,
  because a value beginning with `-` is consumed as a flag and
  `--ai=<cmd>` reaches `ops::launch`, which interpolates it into `sh -ic`. That
  boundary check is the fix that shipped; a `--` terminator in `cmd_new` /
  `cmd_open` / `cmd_rm` would be the second layer, and would make the property
  structural rather than remembered.
  _From: [2026-08-06 ai-rules-layer session](docs/sessions/2026-08-06-ai-rules-layer/summary.md)_

- **Importing or sharing an AI profile — blocked on treating it as executable
  content.** A profile's `mcp_servers` become subprocess command lines and its
  `settings.json` is where `hooks` live. That is fine while the author is the
  user (same trust level as `ai_cmd`); it stops being fine the moment a profile
  can arrive from anywhere else, because installing one would be
  indistinguishable from running a script. Prerequisites, all of them: a
  confirmation UI showing `command`/`args`/`hooks` verbatim, default-dropping
  `hooks` and `permissions` from imported settings, and `source: "imported"`
  provenance so the UI can badge it. v1 deliberately ships "reveal the file in
  Finder" instead.
  _From: [2026-08-06 ai-rules-layer session](docs/sessions/2026-08-06-ai-rules-layer/summary.md)_

- **Keychain GC on profile delete — evaluated and DECLINED for now.** claude
  derives its keychain service name from an undocumented 8-hex hash of the
  config-dir path, so mapping a profile to its item means reimplementing that
  hash and betting it never changes. Core also has no credential code path by
  design, which is the property that made the whole feature safe. Delete
  therefore *names* what it left behind (dir + service name when one was
  recorded) rather than pretending to clean it. Reopen only if claude documents
  the derivation or exposes the item itself.
  _From: [2026-08-06 ai-rules-layer session](docs/sessions/2026-08-06-ai-rules-layer/summary.md)_

- **Nav hierarchy in light themes.** The project-header and dormant-fade work
  was verified only against dark themes (the harness runs tokyo-night; the
  complaint screenshot was catppuccin-mocha). Everything keys off tokens, but
  `.group.dormant`'s `opacity: 0.62` is a fixed number, and 62% over a light
  ground is a different perceptual step than 62% over a dark one. Wants a pass
  through tokyo-day / catppuccin-latte, and possibly a per-theme value.
  _From: [2026-08-06 nav-hierarchy session](docs/sessions/2026-08-06-nav-hierarchy/summary.md)_

- **Project names truncate sooner in the nav.** Accepted cost of moving `.pname`
  to `--fs-row`: at narrow nav widths a long repo reads `casa-del-valle-mo…`.
  The `title={pv.root}` tooltip covers it and the nav is user-resizable, so this
  was taken deliberately — but a middle-ellipsis (`casa-…-monorepo`) would keep
  the distinguishing tail, which for sibling repos sharing a prefix is the half
  that matters.
  _From: [2026-08-06 nav-hierarchy session](docs/sessions/2026-08-06-nav-hierarchy/summary.md)_

- **The Files tree re-renders every open directory on every poll tick.** The
  tree now re-lists on `placesToken` (v0.10.0), which is what makes new files
  appear — but each bump runs `setLoading(true)` → `setKids(freshArray)` →
  `setLoading(false)` per open node, handing React a new array identity even
  when the listing came back byte-identical. Roughly three renders per open node
  per 30s, all to display what is already on screen. Not a correctness bug:
  child effects key on `entry.path`, so nothing refetches. The fix is the same
  shape v0.9.1 used for `ws` — a byte-compare before `setState`, `lastSnap` in
  `App.tsx` — applied to `setKids`/`setEntries` in `FilesPane.tsx`. Worth doing
  if the dock is ever left open on a deep tree, or alongside the backend
  poll-gating item above.
  _From: [2026-08-09 files-tab-refresh session](docs/sessions/2026-08-09-files-tab-refresh/summary.md)_

- **The `.git` read path has no guard of its own.** `list_dir` now refuses to
  follow a symlink whose target resolves into a `.git` — the listing hides
  `.git` by NAME, so `ln -s .git g` walked around it, and
  `guard_under_projects` has no opinion (it accepts any existing path under a
  registered root). The READ path still does not: a markdown doc link to
  `/abs/path/.git/config` opens in the viewer via `read_file`. Pre-existing,
  not a regression, and reachable only from a link a repo supplies — which is
  exactly the threat model ADR 0001 argues about. The fix is one component
  check in `guard_under_projects`, but it is a behaviour change on every read
  command, so it wants its own change and its own test rather than a
  drive-by.
  _From: [2026-08-10 files-tab-visibility session](docs/sessions/2026-08-10-files-tab-visibility/summary.md)_

- **The workspace-containment predicate now exists twice.**
  `guard_under_projects` keeps its own inline scan so it can short-circuit on
  the first matching root (canonicalizing every root eagerly would stat a dead
  network mount ordered after the hit), while `under_roots` takes an
  already-built slice for `list_dir`'s per-symlink question. Same rule, two
  expressions of it, and the guard is the app's entire filesystem boundary —
  so a future edit to one is a silent divergence. Unifying means either giving
  up the short-circuit or threading a lazy iterator through both; neither is
  obviously worth it today, which is why this is a note and not a task.
  _From: [2026-08-10 files-tab-visibility session](docs/sessions/2026-08-10-files-tab-visibility/summary.md)_

- **A true `worktrees rename` — a CLI verb, not a UI button.** v0.12's place
  `title` renames the LABEL and deliberately leaves identity alone, because the
  slug is `basename(worktree_dir)` re-derived on every read, so renaming the
  place means renaming the directory — and that is six systems, non-atomically:
  the git worktree registration, the declared store's `BTreeMap` key (`store.rs`
  has only `edit()`, which CREATES on absent — there is no delete-key API), the
  tmux session `{prefix}-{slug}` plus every `~term` sidecar (`tmux.rs:24-27`),
  the recorded `COMPOSE_PROJECT_NAME` in `.worktree.env` (which wins forever
  once written, `provision.rs:522`), the app's slug-keyed maps (`ShellKey`,
  `term_tab_names`, `place_panels`, `manual_order`), and — the one that decides
  it — **the Claude history directory, keyed on the ABSOLUTE worktree path**
  (`project.rs:645-650`), so a rename silently orphans the conversation and
  breaks auto-resume. Any real attempt has to answer the history question FIRST;
  a verb that renames five things and quietly drops your agent transcript is
  worse than no verb. Wants a recovery path for a partial failure, too.
  _From: [2026-08-11 space-workbench session](docs/sessions/2026-08-11-space-workbench/summary.md)_

- **Mock-harness console noise, unexplained.** Switching places in
  `pnpm dev:mock` throws two kinds of `TypeError` per switch: xterm's
  `Viewport.syncScrollArea` reading `dimensions` of undefined, and the Tauri
  event shim's `_unlisten` reading `unregisterListener` of undefined. **Both are
  pre-existing** — proven by replaying the identical click sequence against a
  content-checked baseline harness (18 and 12 occurrences, same as the change
  under test), so they are not from the panel or title work. They are harness-
  only (the real backend has a real `unlisten`), which is why they have survived
  this long, but they make `browser_console_messages` noisy enough that a REAL
  error can hide among them — which is a live risk every time the harness is used
  to verify something. Worth a session: the unlisten one looks like the mock's
  `listen` returning an unlisten that assumes a plugin the browser does not have.
  _From: [2026-08-11 space-workbench session](docs/sessions/2026-08-11-space-workbench/summary.md)_

- **`term_tab_names` is not pruned at the lifecycle points `place_panels` now
  is.** Both are per-place maps in `ui-state.json` keyed `repo|slug`, but only
  `place_panels` gained a once-per-session sweep plus explicit drops on
  `remove_place` and `remove_project` (2026-08-11). `term_tab_names` still only
  prunes its own empty buckets when a tab is renamed, so a removed place leaves
  its terminal tab names behind forever. Pre-existing and harmless (a few bytes,
  and a stale key can only be read by a place with the same repo+slug, i.e. one
  recreated at the same path — where arguably you WANT the old names back), but
  the two maps now behave differently for no articulated reason, and `dropPanels`
  is a one-line generalisation away from covering both.
  _From: [2026-08-11 space-workbench session](docs/sessions/2026-08-11-space-workbench/summary.md)_

- **The side-by-side diff has never been run in the real app.** It was built and
  verified entirely against the mock harness plus direct git probes, and
  CLAUDE.md is explicit that the mock cannot express real timing — its invokes
  resolve in a microtask, where `file_diff` is a git spawn per file on top of the
  `changed_files` fan-out. One bug already found in review lived exactly there
  (the changed-only filter asserting "nothing changed on this branch" during the
  window before the change set lands, which the mock has no window for), so the
  class is not hypothetical. `sandbox.sh --app` cannot be driven from an agent —
  it `exec`s `tauri dev` into a native WKWebView and its scratch repo has no
  changed files to diff — so this wants a human pass on a real repo before the
  next release: a large file, a rename, a binary, and the diff open while a
  `git checkout` changes the tree underneath it.
  _From: [2026-08-18 side-by-side-diff session](docs/sessions/2026-08-18-side-by-side-diff/summary.md)_

- **The diff has no manual side-by-side / unified pin.** `DiffView` picks by
  measured body width (`DIFF_SIDE_AT`, 560px) and that is the whole rule, where
  the tree beside it gives `files_layout` an explicit auto → stacked → side-by-
  side cycle. The two are the same question asked about different panes, so a
  wide dock that the user nonetheless wants read as one column has no answer.
  Deliberately left out of the first slice rather than forgotten: a second
  layout control in the same header, next to a Preview/Source/Diff seg and a
  Base/HEAD seg, needs a reason better than symmetry.
  _From: [2026-08-18 side-by-side-diff session](docs/sessions/2026-08-18-side-by-side-diff/summary.md)_

- **The diff's add/del edge is under 3:1 on two light themes.** Measured against
  the code surface, `box-shadow: inset 2px` runs 7:1–12:1 on the four dark
  themes but ~2.4:1 for deletions on Tokyo Day and additions on Catppuccin Latte,
  where `--ok`/`--danger` are darkened for a light nav. It is a supporting cue —
  position carries side-by-side and a sign column carries unified — so nothing is
  unreadable, but a light-theme user gets one channel fewer than a dark-theme
  one. Wants either per-appearance diff tokens or a wider edge on light themes.
  While measuring it: **`--syn-com` is ALREADY below 4.5:1 against `--bg-abyss`
  on all four dark themes** (Nord 3.13, gruvbox-dark 3.52, Catppuccin Mocha 4.02,
  Tokyo Night 4.09) — pre-existing and unrelated to the diff, but `tokens.css`
  claims the ramp is ≥ 4.5:1 and that comment is only true of the light pair.
  _From: [2026-08-18 side-by-side-diff session](docs/sessions/2026-08-18-side-by-side-diff/summary.md)_

- **The nav's dirty count and the tree's change badge answer different
  questions, and nothing on screen says so.** `dirty_files` (the nav's badge,
  from `status_v2` in `project.rs`) counts UNCOMMITTED files only; a directory
  badge in the Files tab counts uncommitted *and* committed-on-this-branch. Both
  are right for their own surface — "is there work I could lose" vs "what did
  this branch touch" — but a place showing no dirty badge next to a tree full of
  marks looks like a bug, and the only place the distinction is written down is
  the CHANGELOG entry and the session summary. Either a tooltip on each side
  saying which question it answers, or the nav grows a second (quieter) signal
  for branch divergence by FILE — it already shows it by commit (↑↓).
  _From: [2026-08-11 files-changed-markers session](docs/sessions/2026-08-11-files-changed-markers/summary.md)_

- **The changed-file markers have no off switch.** Nobody asked for one, and the
  bar for new config in this repo is deliberately high (ADR 0001), so they are
  simply always on — unlike the Files tab's other two behaviours (show-ignored,
  layout), which are both persisted toggles. If the tint ever proves too loud
  next to the gitignored dimming and the symlink `↗`, the settings shape already
  exists (`files_show_ignored` is the pattern to copy) and the cost of the git
  calls is the thing an off switch would actually save.
  _From: [2026-08-11 files-changed-markers session](docs/sessions/2026-08-11-files-changed-markers/summary.md)_

- **The mock harness cannot express real backend timing, and three shipped bugs
  came out of that gap in one session.** `list_workspace` answers in a microtask
  there, so: two sweeps never overlap (an ordering race cannot exist), there is
  no gap between "write done" and "refresh returned" (a latency bug cannot
  exist), and any state that only exists *before* a record is written is easy to
  never exercise. All three v0.12.x bugs — the dock seeding from the last place,
  the rename not reaching the nav, and the stale sweep reverting it — passed
  gates, adversarial review and harness verification, and were then found by
  running the real app via `app/scripts/sandbox.sh --app`. Two narrow
  mitigations shipped: `?slowlist=<ms>` in `app/src/mock/install.ts` (real
  sweep latency) and `app/scripts/race-check.mjs` (controlled promise-resolution
  orders over the real `refresh`/`commitWs`/`patchDeclared`/`mutate` source).
  The general problem is untouched: the mock is a fixture store with instant
  IPC, and anything whose correctness lives in the timing between calls is
  invisible to it. Worth considering a mode where every mocked invoke takes a
  configurable, jittered delay by default, so the harness is timing-hostile
  rather than timing-free — the current default of "instant" is the one setting
  guaranteed never to catch this class.
  _From: [2026-08-11 v0-12-releases session](docs/sessions/2026-08-11-v0-12-releases/summary.md)_

- **`patchDeclared` covers title, pin and note but not lifecycle**, so changing
  a place's lifecycle still waits on a full `list_workspace` sweep — seconds on
  a large workspace, the same lag the other three used to have. Deliberate:
  `lifecycle_effective` is reconciled server-side from the declared label AND
  live tmux state (`store::reconcile`), so patching the label alone would show a
  row disagreeing with its own badge. Closing it means either reimplementing
  `reconcile` in TypeScript (a second source of truth for a rule that already
  bit this repo once) or having `set_lifecycle` return the reconciled place so
  the frontend can patch from the backend's own answer. The second is the right
  shape and is a small command-signature change.
  _From: [2026-08-11 v0-12-releases session](docs/sessions/2026-08-11-v0-12-releases/summary.md)_

- **`refresh()` re-snapshots every registered project on every call**, and it is
  called from eight places. Measured 0.28s for one project with nine worktrees;
  a real multi-project workspace is seconds, and it runs on the 3s poll, on
  every `places:changed`, after every command and on the visible edge. The
  ordering guard added in #118 stops stale reads from *winning*, but the work is
  still done and thrown away. A per-project refresh (the changed root only)
  would cut nearly all of it — `list_places(repo)` already exists and returns
  exactly one project's snapshot; nothing calls it from the poll path.
  _From: [2026-08-11 v0-12-releases session](docs/sessions/2026-08-11-v0-12-releases/summary.md)_

- **`make install-app` cannot complete unattended.** It builds and bundles fine,
  then dies signing the updater artifact: `~/.tauri/worktrees-updater.key` is
  password-protected and tauri prompts for it on a TTY, so any non-interactive
  run (an agent, a script, CI-on-a-Mac) aborts *after* a full cargo build and
  *before* the `ditto` into /Applications — a successful build with nothing
  installed. Exporting `TAURI_SIGNING_PRIVATE_KEY` does not help; the password
  prompt remains. A local install has no use for the updater artifact at all, so
  the fix is either a `--no-bundle`-style path (or `createUpdaterArtifacts` off)
  for the install-app target, or an unencrypted key kept out of the repo for
  local use only. Today the workaround is running the `rm -rf` + `ditto` steps
  by hand after the bundle lands.
  _From: [2026-08-02 remove-place-delbranch session](docs/sessions/2026-08-02-remove-place-delbranch/summary.md)_

- **An offer cannot see a local- or project-scope MCP install.** `pendingOffers`
  is fed App's startup probe, which runs with `repo: null`, and
  `mcpsetup::status` only consults the local and project scopes with a repo in
  hand. So a machine that registered the server per-project is covered and still
  gets offered it — the dock rail's offers button and a release-notes band — until Settings
  → Claude re-probes with the repo and silently corrects the state. Inherited
  from the Home card, but that card sat on one screen behind a project
  precondition and the rail button is on every screen. Either re-probe with `sel?.repo`
  when a place is selected, or probe once with the first project root.
  _From: [2026-09-19 mcp-offer-surfaces](docs/sessions/2026-09-19-mcp-offer-surfaces/summary.md)_
  Since #384 (v0.34.1) the false offer is also counted by the dock rail's
  button until the user silences it
  ([2026-09-30 offers-reopen](docs/sessions/2026-09-30-offers-reopen/summary.md)).

- **`cli-missing` could become an offer now.** It is deliberately silent so it
  cannot raise a second banner competing with Settings → Updates, which already
  owns "install the CLI". Now that an `Offer` carries its own `settingsCat`, an
  offer pointing AT Updates is not a competing banner — it is the same banner
  with a route. Worth revisiting; it is the one remaining state where the app
  knows something is missing and says nothing outside Settings.
  _From: [2026-09-19 mcp-offer-surfaces](docs/sessions/2026-09-19-mcp-offer-surfaces/summary.md)_

- **`init_dismissed` still has its own store beside `offers_dismissed`.** Both
  now record a fingerprint per key, for the same reason, and the app half could
  fold into the offer registry cheaply. Folding BOTH halves cannot happen: the
  CLI keeps its own marker under `$XDG_STATE_HOME/worktrees/init-hints/` because
  `ui-state.json` lives in the app's config dir, and unifying would mean the CLI
  reading an app-owned file — which ADR 0001 refuses. So the question is only
  whether one concept with two stores is better than one concept with three.
  _From: [2026-09-19 mcp-offer-surfaces](docs/sessions/2026-09-19-mcp-offer-surfaces/summary.md)_

- **The coachmark stays unbuilt until the band under-reaches.** A popover
  anchored to the Settings gear was designed and cut: it was the only new chrome
  and the weakest link, dismissed reflexively, after which you rely on the dot
  anyway. If the pinned band plus the purple dot still fail to land, it is
  strictly additive — and by then it would be a measurement rather than a guess.
  Position it from the anchor's rect, never a side: Places can live on the right
  since #227.
  _From: [2026-09-19 mcp-offer-surfaces](docs/sessions/2026-09-19-mcp-offer-surfaces/summary.md)_

- **Derive outside the `srv`/`places` locks.** `viewer::open` holds both across
  the whole derive — up to 2,000 documents and 64 MB of asset copies — and
  `refresh` holds `places` across every place's derive, so every server request
  stalls for the duration and a root on a dead network mount stalls them
  indefinitely. The shape is derive outside, swap the `Group` in under the lock.
  Attempted and deliberately abandoned: `open`'s fresh-server branch empties our
  pid tree and mints a new token, so deriving first risks attaching a
  registration to a dead token, and a verify-the-generation scheme was more
  machinery than that pass warranted. The main obstacle is now gone —
  `write_tree` no longer takes `port`/`token`/`key` and is a pure function of
  `(tree, root, entries)`.
  _From: [2026-09-20 live-docs-viewer](docs/sessions/2026-09-20-live-docs-viewer/summary.md)_

- **A workflow that fails to PARSE is invisible to every PR check.** `release.yml`
  was broken YAML for the length of a branch and nothing said so: GitHub answers
  an unparsable workflow with a startup-failure run carrying zero jobs and no
  annotations, which never appears in `gh pr checks`. It runs only on `v*` tags,
  so the first exercise would have been a release. A ~5-line "parse every file in
  `.github/workflows/`" step in the `lint` job closes the whole class. Found by
  a human opening the run. Half-addressed since #513: release.yml now also runs
  on every packaging PR (release-dry-run.yml calls it with `dry_run: true`), so
  it is no longer tag-only — but a caller whose callee fails to parse is itself
  a zero-job startup failure, still absent from `gh pr checks`, so the parse
  step (or actionlint, which also catches a missing required input) still
  stands.
  _From: [2026-09-20 live-docs-viewer](docs/sessions/2026-09-20-live-docs-viewer/summary.md)_

- **`image_refs` reports images inside 4-space indented code blocks.** It has no
  notion of indented code at all. The naive fix breaks real references, because a
  4-space line can equally be a lazy paragraph continuation whose image genuinely
  renders — the test was written, watched go red, and backed out as over-reach.
  `link_definition` already refuses `indent > 3`, so the module half-intends
  this; the inconsistency pre-dates the viewer.
  _From: [2026-09-20 live-docs-viewer](docs/sessions/2026-09-20-live-docs-viewer/summary.md)_

- **Small, known, and written down rather than fixed:** the docs server accepts a
  DUPLICATE `Origin` where `Host` refuses one (an unreadable Origin is now a 403,
  but two of them are not); the accept-loop's `EMFILE` backoff has no test,
  because reproducing it needs process-wide fd exhaustion; and
  `derive::is_fragment_target` caps a target at 2048 bytes, so a rel escaping
  longer than that loses its drill-down silently.
  _From: [2026-09-20 live-docs-viewer](docs/sessions/2026-09-20-live-docs-viewer/summary.md)_

- **GHSA-6pff-wf7m-6f5h.** `mo` — the third-party viewer this feature was
  originally designed around — does not validate the `Host` header, so any web
  page can reach it by DNS rebinding. Reported upstream 2026-09-16; the
  dependency was dropped rather than waited on. Nothing here depends on it any
  more; the entry exists so the reason is not relearned.
  _From: [2026-09-20 live-docs-viewer](docs/sessions/2026-09-20-live-docs-viewer/summary.md)_

- **Homebrew tap — considered and DECLINED (2026-10-09).** Do not re-propose.
  _From: [2026-10-09 brew-tap](docs/sessions/2026-10-09-brew-tap/summary.md)_
