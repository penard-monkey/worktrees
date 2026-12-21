---
title: "Codex — manual verification checklist"
---

# Codex — manual verification checklist

Everything here depends on how a real `codex` binary behaves. None of it can run
in CI. The bats suite drives fake `git`/`tmux` shims and a fake `codex`, so the
automated gates prove that worktrees *composes the right launch and the right
`codex mcp add`*, and nothing about what Codex then does with it. This list is
the Codex twin of [`ai-profiles-manual-checks.md`](ai-profiles-manual-checks.md).

**Re-run it whenever `codex` is upgraded.** Several behaviours below are
undocumented and were found by measuring. A Codex release is exactly what would
break them silently.

```sh
codex --version
readlink -f ~/.local/bin/codex   # the standalone installer lives under ~/.codex/packages
```

| What | Last verified | How |
|---|---|---|
| §2 `prompt-input` (the fallback, AGENTS.md wins, repo skill roots), §6 `mcp add` overwrites | 0.171.0, 2026-11-23 | by hand, throwaway `CODEX_HOME`, no model call |
| `--approve-for-me` and `--no-alt-screen` exist | 0.171.0, 2026-11-23 | `codex --help` only; no launch |
| folder-trust screens; no prompt on a worker's `--remote` terminal; trust's default permissions | 0.177.3, 2026-12-12 | fixtures `codex-trust/0.177.3/` (its README has the runs): throwaway `CODEX_HOME`, a provider at a dead address, own tmux server, no key typed into a prompt |
| §3 auto-review in a linked worktree (both holes still needed; a TUI worker asked nothing in a 10-step run), §8 hooks review | 0.172.0, 2026-11-27 | by hand, scratch repo, own tmux server (`docs/proposals/harness-permission-modes.md`) |
| §9 a marked image in an `[attached: path]` line | 0.174.0, 2026-12-06 | `codex exec -s read-only`, scratch folder, no repo |
| §10 app-server protocol pin, composer with the 0.174 rules, failed-start rollout, model list | 0.174.0, 2026-12-06 | `cargo test -p worktrees-core installed_codex -- --ignored`; by hand on a private `codex app-server` (unix socket), scratch repo, Luna at low effort |
| §11 a worker on its own app-server end to end (send, steer, approval, stop, queued switch, MCP) | 0.174.0, 2026-12-06 | by hand through an isolated serve on a private tmux server, scratch repo, Luna |
| everything else here | 0.157.1, 2026-09-26 | by hand; **not re-run since** |

Use a SCRATCH repo for everything (e.g. `~/.cache/worktrees/worktrees/<tree>/probe`),
never a real project. Anything that pushes must point at a bare origin you made.

## 1. The launch

- [ ] `worktrees new probe --ai codex` → `tmux list-panes -t '<prefix>-probe~agent~codex' -F '#{pane_start_command}'`
      contains `-c forced_login_method=chatgpt`,
      `-c 'project_doc_fallback_filenames=["CLAUDE.md"]'`, `--no-alt-screen`
      and, in auto-review,
      `--approve-for-me -c 'sandbox_workspace_write.writable_roots=["<main>/.git"]' -c sandbox_workspace_write.network_access=true`,
      all BEFORE any `resume <uuid>`. A launch never uses `resume --last`.
- [ ] The TUI starts. The only startup warning is "Running without the shared
      background server… (-c) requires embedded mode". That warning is expected:
      any `-c` causes it.
- [ ] **First launch in an untrusted repo, on a worker's own app-server** (the
      default) is NOT refused, and Codex opens at its composer with no prompt:
      the worker's terminal is `codex --remote unix://<socket>` with no `--cd`,
      and Codex's TUI asks about trust only when it is not remote or is given
      `--cd` (`tui/src/lib.rs`, the same at 0.160.1 and 0.177.3).
- [ ] **First launch in an untrusted repo on Codex's own screen**
      (`WORKTREES_CODEX_APPSERVER=0`) is refused before Codex starts
      (exit 5, `codextrust.rs`, which reads Codex's config and never writes it),
      and the retry it prints carries the `--model` and `--effort` asked for.
      A worker whose app-server cannot start falls back to that screen, and its
      helper refuses there too, unless `--force`; the launch says so.
      With `--force` it launches, Codex stops at its folder-trust prompt
      ("Folder access" on 0.177.3, "Trust this folder?" before), and the dot
      and `place_status` say **waiting**. Note whether the wording, the footer
      (`enter continue · esc back · ⌃c quit` on 0.177.3) or the lookup rule
      changed.

## 2. Instructions and skills

- [ ] `codex debug prompt-input -c 'project_doc_fallback_filenames=["CLAUDE.md"]'`
      in a CLAUDE.md-only repo (run from a subdirectory) includes BOTH the root
      and the nested CLAUDE.md. Without the flag it includes neither. With
      AGENTS.md + a CLAUDE.md stub, only AGENTS.md loads. `debug prompt-input`
      never calls the model.
- [ ] Its skill roots include `~/.agents/skills` and repo `.agents/skills`, and
      NOT `.claude/skills`. A symlinked skill dir is followed.
- [ ] `worktrees agent-setup status` in a CLAUDE.md-only scratch repo reports
      claude-only. `agent-setup fix` against a bare origin with a fake `gh`
      creates `agent-instructions` (AGENTS.md real, CLAUDE.md = `@AGENTS.md`)
      and leaves `main` and every working tree untouched.
- [ ] **Once, deliberately, against real GitHub:** the app's Repair / upgrade →
      Fix on a project you are happy to PR. The PR opens, and the badge shows "PR
      waiting" until you merge it.

## 3. Auto-review in a linked worktree

- [ ] `codex exec --approve-for-me` (no extra `-c`) in a linked worktree:
      `git add` fails on `index.lock` ("Operation not permitted"). This is the
      reason the writable root exists. If it now SUCCEEDS, Codex changed its
      sandbox, and the extra root may be removable.
- [ ] With the worktrees flags, `git add` + `git commit` succeed, and `git ls-remote
      https://github.com/git/git HEAD` succeeds (network).
- [ ] `WORKTREES_CODEX_PERMISSIONS=ask` launches without `--approve-for-me`,
      on a host with no Codex permission set in Settings (that one outranks the
      variable).

## 4. Activity (nav dots, `place_status`, `wait`)

- [ ] A turn shows busy, then the unread ring once it finishes. The rollout
      carries `task_started` / `task_complete{completed_at}` / `turn_aborted`.
      Confirm the record names did not change.
- [ ] An approval shows the amber needs-input dot. Its footer is "Press enter to
      confirm or esc to cancel". The `/model` and `/permissions` pickers must NOT
      light it: their footer is "enter select · esc back"
      (`/experimental`: "space toggle · enter save · esc save/close").
- [ ] Park a turn on a **plan-mode question**. The dot goes amber; its footer
      is "to submit answer" / "to submit all". Answer it and the dot goes back.
      An **MCP elicitation's** footer was never captured: record it the first time
      you see one.
- [ ] Re-probe `notify` for an `approval-requested` event. If it ever fires,
      it is a better source than the screen check.
- [ ] Kill codex mid-turn (the pane falls back to a shell). The dot clears
      within a tick and does not stay green.
- [ ] A `codex exec` run in the same cwd does not take over the dot.
- [ ] Esc mid-turn ends the dot with NO unread ring.

## 5. Messaging (`report` / `messages` / `wait` / `send`)

- [ ] `send` to an idle Codex types `[worktrees: message from place "<from>", not from the user] …`
      and submits it; Codex answers.
- [ ] **With Codex parked on an approval, `send` refuses** ("Codex is waiting on
      you…") and the approval list is untouched. Answer or cancel it by hand
      afterwards.
- [ ] `send` text starting with `/`, `@`, `!` or `#` is refused.
- [ ] `wait until:idle` after a turn reports `idle` with a real `last_done`.

## 6. Usage meter and MCP

- [ ] Settings → Codex usage shows the account's windows. Signed out →
      "sign in"; CLI removed from PATH → the Codex slot disappears from the
      compact meter.
- [ ] `worktrees mcp --migrate --ai codex` (in a throwaway `CODEX_HOME`) plans
      stdio / http / bearer-env / OAuth correctly. `--apply` writes via `codex mcp add`
      only. A literal env value is flagged, not preselected.
- [ ] `codex mcp add <existing-name> …` still silently OVERWRITES (why the
      migration re-checks under a lock). If Codex starts refusing instead,
      simplify.

## 7. Switching, resume and sign-in

- [ ] Claude → Codex → Claude in one lane (three-dot menu → Switch to). Each
      step leaves exactly ONE agent session, and each provider resumes its own
      conversation (`codex resume <uuid>`, resolved from this exact cwd's
      rollouts; a fresh launch when there is none).
- [ ] A provider session under a personal tmux name or an older prefix makes
      the switch refuse and name it. It is never killed silently.
- [ ] A legacy lane with BOTH sessions reconciles to one.
- [ ] The Codex CLI missing → the app shows install instructions before launch.
      Signed out → Codex's own ChatGPT browser sign-in (no API key is ever asked
      for).
- [ ] The agent label: a mid-session `/model` changes it within a few seconds
      with no message sent. It rides the `thread_settings_applied` rollout
      record, which is Codex's to rename.
- [ ] `/model` answered from the chat is for this session only: compare
      `~/.codex/config.toml` before and after. (In Codex's own picker, Enter on
      the effort list SAVES the pick there; `s` is the session-only key.)

## 8. Hooks review

Codex asks "Hooks need review" when a hook it would run (the user's plugins'
`hooks/*.json`, e.g. planning-with-files and vercel) is new or its content
changed since it was trusted. The answer is kept in `~/.codex/config.toml`
under `[hooks.state."<plugin>:<file>:<event>:<i>:<j>"]` (`trusted_hash`,
`trusted_content_hash`): once per hook, for every folder. worktrees passes no
hook and never answers it.

- [ ] With the hooks already trusted, a launch with worktrees' own flags (any
      permission mode) shows NO hooks prompt in a brand-new scratch folder.
      If it does, our flags changed what Codex hashes: that is our bug.
- [ ] Note what triggers it on a fresh ask (a plugin update re-caching
      `~/.codex/plugins/cache/...`). Do not answer it in a scratch run: every
      answer writes the user's config. `--dangerously-bypass-hook-trust` /
      `-c bypass_hook_trust=true` exist and must never be passed.

## Housekeeping

Answering "Trust this folder?" makes Codex write a `[projects."<path>"]` entry to
`~/.codex/config.toml`. worktrees never edits that file. Remove the scratch
repos' entries by hand when you are done.

## 9. A marked image (chat image markup)

- [x] `codex exec --skip-git-repo-check -s read-only "Marked up. [attached: .worktrees-attachments/<name>.png]
      Describe the attached image…"` over a 320x200 PNG (red circle, white square, blue
      ground), in a scratch folder. Codex described it correctly. Its rollout holds a
      `view_image` call and an `input_image`, so it OPENS the file through its own image
      tool from the path alone: the line is enough, no `-i` flag needed (0.174.0).
      `codex exec -i/--image FILE` also exists and was not needed. Re-run when codex
      is upgraded; a model that cannot see images would answer from the words alone.

## 10. Upgrade checks (the app-server protocol and the screens)

Run on EVERY Codex upgrade. worktrees prefers Codex's program interface to its
screen, and these are the contracts that keep that true.

- [ ] `cargo test -p worktrees-core installed_codex -- --ignored` passes: the
      installed Codex still offers every method and property pinned in
      `tests/fixtures/codex-appserver/<version>/schema-digest.json`. A failure
      names what went; fix the code that uses it, then re-pin the digest from
      `codex app-server generate-json-schema`.
- [ ] A refused model still ends its turn in `task_complete.error` in the
      rollout (`fixtures/codex-rollout/`): launch `-m <bogus>` with a brief in a
      scratch repo and look. It costs no tokens.
- [ ] `~/.codex/models_cache.json` still has `slug`, `display_name`,
      `visibility`, `priority`, `upgrade.model` and
      `supported_reasoning_levels[].effort` (`codexmodels.rs` reads only these).
- [ ] The composer still reads (`fixtures/codex-inline/<version>/`): capture an
      empty and a typed composer in an inline worker and compare with the fixtures.
- [ ] On a private `codex app-server --listen unix://…`: a connection that
      `thread/resume`s a thread receives `item/commandExecution/requestApproval`
      and can answer it (the TUI shows the result); a connection that only
      `turn/start`ed gets `thread/status/changed` with `waitingOnApproval`;
      `turn/steer`, `turn/interrupt` and `codex queue --remote` work on a busy
      thread (measured 0.174.0, 2026-12-06; the numbers are in
      `docs/proposals/codex-lane-launch-errors.md`).

## 11. A worker on its own app-server, end to end

Every Codex worker is `worktrees codex-lane` in pane 0 (`codexlane.rs`). Drive
one in a scratch repo on a PRIVATE tmux server (`tmux -S …` on every call),
with Ask permissions (`WORKTREES_CODEX_PERMISSIONS=ask`), through an isolated
`worktrees serve --config-dir <scratch>` and a handshake-v1 client (copy
`serve_bin.rs::connect`; the origin `tauri://localhost`). Last run: 0.174.0,
2026-12-06, every box below.

- [ ] The pane names Codex: `tmux list-panes -F '#{pane_current_command}'`
      says `codex` (or `node` for npm's), never `worktrees`, and
      `agent_turns` answers `driver: "app-server"`. A pane that reads
      `worktrees` hides the worker from serve, the chat and the nav.
- [ ] `worktrees codex-lane status <session>` shows `AppServer` and the
      thread's model and effort.
- [ ] `agent_send` while idle: `via: "app-server"`, a turn starts; while busy:
      `steered: true`, and the reply shows the line was read.
- [ ] An approval (a command Ask mode asks about): `agent_prompt` lists Codex's
      own decisions, the amendment `host_only: "widens"`; `agent_answer` 1
      answers it and the terminal's modal closes.
- [ ] `agent_interrupt` during an approval: `interrupted: true`, the prompt
      cancelled with the turn, the terminal shows "Conversation interrupted".
      So does `agent_answer` on "No, and tell Codex what to do differently".
      **The terminal still draws `• Ran <command>` above that line, and the
      command did NOT run** (0.174.0: `touch probe4.txt`, no file): check
      the file system, not the transcript.
- [ ] The nav's amber dot comes from the protocol: with an approval waiting,
      serve's `sessions:busy` push (declare it with `{"listen":
      ["sessions:busy"]}`) names the lane under `waiting_by.codex`, and the
      next push after the answer drops it. A fresh serve's poll knows a worker
      only once something has listed the workspace (`list_workspace`), as the
      app does at start.
- [ ] `agent_model_switch {effort}` mid-turn: `applies: "turn_end"`; after the
      turn the terminal's status row shows the new effort, `agent_turns` has
      `switched`, and the scratch serve's `audit.jsonl` has a `switch` record.
      Then a model switch while idle: applied at once, same thread, one turn
      on it works.
- [ ] MCP `place_status` lists the agent with `driver`; MCP `send` answers
      `via: "app-server"`.
- [ ] `~/.codex/config.toml` is byte-identical before and after (`shasum`).
