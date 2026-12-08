# Planning: plan files out of git; lanes must plan and see (main)'s plan

- **Date:** 2026-12-07
- **Place:** `fix-planning-root-files` (a lane of (main))
- **Branch:** `fix/planning-root-files`, merged as [#789](https://github.com/penard-monkey/worktrees/pull/789) (86043f91)
- **Release:** none (under `[Unreleased]`)
- **Planning files:** `planning.tar.gz` beside this summary

## Why

potluck-player (made by an idea conversation's project request) inherited full
planning. Only `/.planning/` was excluded, and its lanes followed the
planning-with-files skill, which writes `task_plan.md`, `findings.md` and
`progress.md` at the project root unless told otherwise. Those files showed in
`git status`, so `git add -A` would commit them. Separately, the lanes wrote no
plan at all: "Use the planning-with-files skill if you have it" read as
optional. The owner then asked for (main) to keep the project's overall plan
and for every lane to see it.

## What shipped

- **Root plan files excluded at full** (`crates/worktrees-core/src/planning.rs`).
  - `heal` returns `Healed { planning, root_files }`. It also writes
    `/task_plan.md`, `/findings.md` and `/progress.md` to the clone's
    `info/exclude`.
  - Both targets go through one guarded append (`ensure_lines`), with the
    same `Exclude` outcomes. `Exclude::words_for(Target)` gives each its
    own words.
  - A root plan file tracked in the place OR in main's checkout blocks all
    three lines (`ROOT_TRACKED`): the exclude file is the clone's.
  - Applied wherever `/.planning/` is added: the level setting, the default
    sweep, `new`, and every launch.
  - The API's `PlanningProject` row gains `root_exclude`.
  - `.gitignore` is never written.
- **Start-up line** (`plancmd.rs` `pending_line`). It names `.planning/<topic>/`,
  says "not at the place root", and says a lane MUST write its plan before
  the work and keep it current. It also gives the one skill-compatible way
  in: create the three files in that folder yourself.
- **(main) keeps the project plan.**
  - At full, a (main) launch (`ops::full_planning_writes`, through
    `planning_for` → `planning_for_level`) points `.active_plan` at
    `orchestrator` and makes the folder, only when no pointer exists.
  - It writes nothing into a committed `.planning/`: it warns and only heals
    the exclude.
  - (main)'s start-up line says the plan holds the overall goal, the lanes
    and their status.
- **Lanes see (main)'s plan** (`plan.rs` `ProjectPlan`, `project_plan`).
  - A lane's summary carries `project: {rel, goal, current, mtime_ms}`,
    read from main's working tree: `main_root_of`, then the owned resolver,
    `safe_under`, and an `O_NOFOLLOW` read.
  - The session and prompt hooks show it right after the head line,
    labelled as main's, or say "no project plan yet".
  - The prompt hook's fingerprint keys on what the lane is shown (rel, goal,
    phase), not main's mtime.
  - It reaches MCP `place_status.plan` as is, and the Plan tab as one line
    (`PlanPane.tsx` `projectLine`, checked by `planresolve-check.mjs`).
- **Doctor**: a warning `plan-files-not-ignored` (`diag.rs`, `ops.rs`
  `plan_file_findings`). At full, it names untracked, unignored root plan
  files and the fix, `mv -n <files> .planning/<topic>/`.
- **Idea and workspace-chat briefs**: one sentence in the `brief` descriptions
  (`mcp/ideamode.rs`, `mcp/wsmode.rs`) telling the lane where plan files go.

## Decisions

- **Measured the skill before writing the line** (2.37.0; the plugin copy is
  identical):
  - `init-session.sh` with no name writes at the cwd, even with `PLAN_ID` set.
  - With a name, it writes `.planning/<date>-<slug>/` and repoints
    `.active_plan` away from worktrees' topic.
  - `resolve-plan-dir.sh` follows `.active_plan`.
  - The skill's UserPromptSubmit, PreToolUse and PostToolUse hooks test
    `task_plan.md` at the cwd only, so they never see an owned plan.
    worktrees' own plan hook does.

  So the line says to write the files directly, not to run the script.
- **Tracked root plan files are the repo's**, not a reason to refuse full
  planning: `.planning/` is still ours.
- **The project plan is phase 2's `[plan] project`, sourced differently.** It
  uses §4's shape (one line per lane, read from main's working tree,
  labelled as main's per §2.5.2), but the source is main's owned plan
  (`.planning/orchestrator/` via main's `.active_plan`) rather than a
  `.worktrees.toml` path. No key was built. Unlike §4, it also re-injects
  when main's goal or phase changes.
- **`planning_for_level` seam.** `planning::effective` reads the user's real
  registry and default, so tests drive the level directly.

## Dead ends / gotchas

- **A bats mutation run needs the RELEASE binary.** `bin/worktrees` prefers
  `target/release`, so a stubbed DEBUG build made the "red" run pass against
  the stale, correct release binary. Rebuilding release with the stub gave
  the real red.
  - **Proposed AGENTS.md rule (not committed):** to show a bats test red
    against a mutation, build `--release` with the mutation; a debug build
    runs the stale release binary and passes.
- **An "installed binary as the red baseline" proves nothing.** Running bats
  with `WT_BIN=~/.local/bin/worktrees` failed in `setup`, not in the
  assertion.
- **`main_root_of` is by path only.** A place outside `.worktrees/` is its own
  main, which is also why the existing plan.rs fixtures get no project
  section.
- **Editing sources while a gate run is in flight** would gate a half-made
  tree. The run was stopped and redone after the feature additions.

## Verification

- **Unit tests, each shown red first (a stub, a mutation, or the pre-fix
  code):**
  - planning.rs: 7. Added; gitignore-covered; listed with a negation;
    tracked; a nested file is not a root file; show and off write nothing;
    main's tracked file blocks an older lane.
  - plancmd: 3. The pending lines; a lane sees main's plan or "no project
    plan yet"; the fingerprint is silent on a status tick and fires on a
    goal or phase change.
  - ops: 4. The doctor finding; the orchestrator pointer written once; no
    pointer into a committed `.planning/`; off and show write nothing,
    through `planning_for_level`.
- **Other checks:**
  - bats: "a launch at full excludes the root plan files".
  - `planresolve-check.mjs`: `projectLine`.
- **End to end**, in scratch repos with a temp HOME and XDG, a private tmux
  socket and `WORKTREES_AI_CMD=none`; the real `projects.json` hash was
  unchanged:
  - `new` with the three root files gave a clean `git status`.
  - Removing the lines showed the files, doctor named them, and a re-open
    healed them.
  - The lane's hooks showed "no project plan yet", then main's goal and
    phase once main wrote its plan.
  - (main)'s hook showed its keep-current line.
- **Gates (gate slot):** release build, `make test` (633 tests, 0 not ok),
  lint, core (1543 passed), cli (681), api (462), app --lib (97), tsc,
  `cargo check -p app`, every `app/scripts/*-check.mjs`.
  - api flaked once in `memory::tests::the_rows_answer_the_shapes_a_client_reads`,
    outside the diff. The rerun was green, and the test passed 5 of 5 alone.

## Follow-ups

In ROADMAP: "Planning root files and the project plan: what #789 left open".
