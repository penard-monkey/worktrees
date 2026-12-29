//! Write ops — new/co, switch, open, rm — ported 1:1 from the bash cmd_* funcs.
//! Each `cmd_*` parses its raw args, emits every message via `Ui`, and returns
//! an exit code (guards → 1). git/tmux are shelled out. The bats suite gates
//! this against the bash CLI byte-for-byte.

use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

use crate::config::sanitize_prefix;
use crate::diag::{Code, Finding, Report, Severity};
use crate::git;
use crate::init;
use crate::materialize;
use crate::projcfg::{self, ProjectConfig};
use crate::provision::{self, Outcome, ProvisionError, ENV_FILE};
use crate::tmux;
use crate::ui::{fmt, Ui};
use crate::unheld::{Alone, Link, Registered};
use crate::Project;

fn basename(p: &str) -> String {
    Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string())
}
fn slugify(s: &str) -> String {
    s.replace('/', "-")
}
fn strip_origin(s: &str) -> &str {
    s.strip_prefix("origin/").unwrap_or(s)
}
/// Indent every line by 4 spaces (bash `sed 's/^/    /'`).
fn indent(s: &str) -> String {
    s.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")
}

// ── session adoption — the prefix is not a stable identity ───────────────────
//
// `session_name` is `<prefix>-<slug>`, and since §5's `[project] prefix` a repo
// can CHANGE the prefix by committing a config. Nothing about a running tmux
// session changes when it does: `close`, `rm` and `ls` would look up a name that
// no live session answers to, report "nothing to close" for a session that is
// very much alive, and leave it orphaned when the worktree is deleted.
//
// The fix records nothing. A session is found by PANE CWD — `PaneList::session_in`
// (tmux.rs:106) already does exactly that for `open`/`ls` — because the cwd of a
// running process is a fact no config edit can invalidate, while any name the
// tool wrote down would be one more thing to keep in sync with the truth (and
// would go missing exactly when `.worktrees.places.json` is lost, which that
// store's contract says is safe). New sessions get the new name; a session
// started under the old one is adopted until it is closed, and `doctor` reports
// the mismatch so the drift is visible rather than mysterious.

/// The tmux session actually LIVING in `wt`, whatever it is named:
/// `Project::live_session_in`, the one rule the snapshot and serve's agent
/// rows use too.
///
/// `panes` is an optional PREFETCHED `list-panes -a`. Sweeps that ask about many
/// places (`doctor`) pass one and pay a single tmux shell-out for the whole run;
/// one-shot callers (`close`, `rm`) pass `None` and it fetches. One function
/// either way, because a finding that resolved sessions by a different rule
/// than `close` could name a session `close` would fail to find.
pub(crate) fn live_session(p: &Project, slug: &str, wt: &str, panes: Option<&tmux::PaneList>) -> Option<String> {
    let ai_word = crate::project::adopt_ai_word();
    match panes {
        Some(pl) => p.live_session_in(slug, wt, pl, &ai_word),
        None => p.live_session_in(slug, wt, &tmux::PaneList::fetch()?, &ai_word),
    }
}

/// THE seam where a profile turns a bare `ai_cmd` into the real launch shape.
///
/// One function, called by every launch path (`new`, `open`, and the app's
/// direct main-checkout launch), so the CLI and the app cannot diverge on which
/// profile a place gets — a `worktrees open` from a bare terminal must produce
/// the same session the app would, or an unprofiled CLI session gets silently
/// ADOPTED by the app and displayed as though it were profiled.
///
/// Phase 4 is deliberately behaviour-preserving: it returns the plain launch and
/// leaves the env/flag composition to the claude adapter. What it establishes is
/// that `env` and `match_word` travel BESIDE the command instead of being parsed
/// back out of it.
pub fn ai_launch_for(p: &Project, ui: &mut dyn Ui, wt: &str, ai_cmd: &str) -> crate::profile::AiLaunch {
    let mut launch = ai_launch_inner(p, ui, wt, ai_cmd);
    launch.guidance = guidance_for(p, ui, wt, &launch);
    launch.planning = planning_for(p, ui, wt, &launch);
    launch.prompt_hook = prompt_hook_for(&launch);
    kimi_place_files(p, ui, wt, &launch);
    // AFTER the place files: kimi's trust depends on whether OUR `mcp.json`
    // is written (`trust::kimi_mcp_shadowed`), and deciding it before the
    // first launch had written one made the first and second launches
    // disagree (#509 review).
    if let Some(a) = crate::harness::for_cmd(&launch.cmd).filter(|_| !launch.cmd.is_empty()) {
        launch.env.extend(a.place_env(wt));
    }
    launch
}

/// kimi's per-place files (`kimiplace`), brought in line with this launch: the
/// worktrees MCP server while `kimi_mcp` is on, and the skill and the rule
/// while agent guidance would be delivered (on, in a managed repo) — the same
/// gate `guidance_for` applies to every other harness's flags. Only for kimi,
/// and never for the fail-closed launch. A file that could not be delivered is
/// said here, where the launch happens.
fn kimi_place_files(p: &Project, ui: &mut dyn Ui, wt: &str, launch: &crate::profile::AiLaunch) {
    use crate::kimiplace::{self, McpMode, Want};
    let Some(adapter) = crate::harness::for_cmd(&launch.cmd).filter(|_| !launch.cmd.is_empty()) else { return };
    if adapter.provider().id != crate::provider::KIMI.id {
        return;
    }
    let mcp = match kimiplace::mcp_mode() {
        McpMode::Off => None,
        mode => match crate::profile::worktrees_bin() {
            Some(bin) => Some(kimiplace::render_mcp(&bin.to_string_lossy(), mode == McpMode::Mutations)),
            None => {
                ui.warn("kimi MCP: no `worktrees` binary was found to point it at — kimi launches without the worktrees tools");
                None
            }
        },
    };
    let s = crate::guidance::settings();
    let (agents, skill) = if s.enabled && crate::guidance::is_managed(p) {
        (Some(kimiplace::render_agents(&crate::guidance::rules_text())), Some(crate::guidance::effective_skill()))
    } else {
        (None, None)
    };
    for w in kimiplace::sync(wt, &p.git_common, &Want { mcp, agents, skill }) {
        ui.warn(&w);
    }
}

/// The shell words that start kimi's deferred opener (`kimi::cmd_opener`)
/// beside a FRESH launch with a brief: kimi takes no prompt on argv, so a
/// helper started by the pane's own shell — `$TMUX_PANE` is its exact pane, on
/// whichever tmux server the pane runs under — waits for kimi's empty composer
/// and types `BRIEF_OPENER` there. Detached and silent: what happened goes to
/// the repo's opener log. Empty for every other launch, and when no CLI that
/// has the helper is found (said, since the brief would then go unread).
fn deferred_opener(ui: &mut dyn Ui, wt: &str, ai: &crate::profile::AiLaunch) -> String {
    use crate::profile::shell_quote;
    let Some(adapter) = crate::harness::for_cmd(&ai.cmd).filter(|_| !ai.cmd.is_empty()) else { return String::new() };
    if adapter.opener_in_argv() || ai.resume || ai.opener.as_deref().is_none_or(|o| o.trim().is_empty()) {
        return String::new();
    }
    let Some(bin) = crate::kimi::opener_bin() else {
        ui.warn(&format!(
            "{}: no worktrees CLI with the opener helper was found, so the brief is not opened automatically — \
             type \"{BRIEF_OPENER}\" into it (install or update the CLI)",
            adapter.provider().label
        ));
        return String::new();
    };
    // Before the session exists, so a `wait` right after `new` already sees
    // the lane as about to work; the helper clears it when it is done.
    crate::kimi::mark_opener_pending(wt);
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!(
        "( {} kimi-opener --pane \"$TMUX_PANE\" --dir {} --since {since} </dev/null >/dev/null 2>&1 & ); ",
        shell_quote(&bin.to_string_lossy()),
        shell_quote(wt)
    )
}

/// What a launch at full writes. (main) keeps the PROJECT's plan, which lanes
/// see beside their own: its launch points `.active_plan` at `orchestrator`
/// (and makes the folder) when nothing is pinned yet. `write_plan_pointer`
/// heals the exclude first and never overwrites a pointer, which (main) may
/// have chosen. A lane's pointer is `new`'s to write, so a lane only heals.
///
/// A COMMITTED `.planning/` in main is the repo's, not ours: an untracked
/// pointer there would sit in `git status` on the default branch, and
/// info/exclude cannot hide a tracked folder. So (main) then only heals, and
/// warns as `new` does.
fn full_planning_writes(p: &Project, ui: &mut dyn Ui, wt: &str) {
    if is_main_root(p, wt) && !crate::planning::tracked_planning(wt) {
        write_plan_pointer(p, ui, wt, crate::plan::ORCHESTRATOR);
        return;
    }
    report_exclude(ui, &crate::planning::heal(&p.git_common, wt));
    if is_main_root(p, wt) {
        ui.warn("`.planning/` holds tracked files: (main)'s plan pointer (.planning/.active_plan) is not written into a committed folder");
    }
}

/// Whether `wt` is the project's main checkout, by canonical path.
fn is_main_root(p: &Project, wt: &str) -> bool {
    let canon = |q: &str| std::fs::canonicalize(q).unwrap_or_else(|_| PathBuf::from(q));
    canon(wt) == canon(&p.main_root)
}

/// Owned planning's Claude plugin for one launch (owned-planning §3.3). Its
/// own branch, keyed on `planning::effective` ONLY — not inside
/// `guidance_for`, whose gate (guidance on, repo managed) would make it vanish
/// for a user who turned guidance off. Claude only in phase 1, never on the
/// fail-closed launch (its `cmd` is not the harness).
///
/// Every launch at full also makes sure `/.planning/` is excluded, whatever
/// the harness: a project set to full before the setting itself wrote the
/// line (or whose exclude was hand-edited since) heals on its next launch,
/// (main)'s included — and (main) is where `.planning/orchestrator/` is
/// written before any place exists.
fn planning_for(p: &Project, ui: &mut dyn Ui, wt: &str, launch: &crate::profile::AiLaunch) -> Vec<String> {
    planning_for_level(crate::planning::effective(&p.main_root).level, p, ui, wt, launch)
}

/// [`planning_for`] once the project's level is known: the seam tests drive,
/// because `planning::effective` reads the user's own registry and default.
fn planning_for_level(
    level: crate::planning::Level,
    p: &Project,
    ui: &mut dyn Ui,
    wt: &str,
    launch: &crate::profile::AiLaunch,
) -> Vec<String> {
    if level != crate::planning::Level::Full {
        return Vec::new();
    }
    full_planning_writes(p, ui, wt);
    let Some(adapter) = crate::harness::for_cmd(&launch.cmd).filter(|_| !launch.cmd.is_empty()) else {
        return Vec::new();
    };
    if adapter.provider().id != crate::provider::CLAUDE.id {
        return Vec::new();
    }
    let Some((bin, _)) = crate::plancmd::probe_cli() else {
        ui.warn("planning: no worktrees CLI with the plan hook was found — Claude launches without plan reminders (install or update the CLI)");
        return Vec::new();
    };
    match crate::guidance::materialize_plan_in(&crate::guidance::data_root(), &bin) {
        Ok(dir) => vec!["--plugin-dir".into(), crate::profile::shell_quote(&dir.to_string_lossy())],
        Err(e) => {
            ui.warn(&format!("planning: plan hooks not delivered: {e}"));
            Vec::new()
        }
    }
}

/// The prompt plugin for one launch (`guidance::materialize_prompt_in`):
/// every Claude launch, keyed on nothing but the harness — not on guidance's
/// gate or planning's level, which a user may turn off for reasons that have
/// nothing to do with answering a prompt from a phone — and never the
/// fail-closed launch. Without a CLI that has the hook (`pending::hook_bin`)
/// it is left out, quietly: a prompt taller than its pane is then
/// `readable: false`, as it was before the hook.
pub(crate) fn prompt_hook_for(launch: &crate::profile::AiLaunch) -> Vec<String> {
    let Some(adapter) = crate::harness::for_cmd(&launch.cmd).filter(|_| !launch.cmd.is_empty()) else {
        return Vec::new();
    };
    if adapter.provider().id != crate::provider::CLAUDE.id {
        return Vec::new();
    }
    let Some(bin) = crate::pending::hook_bin() else { return Vec::new() };
    match crate::guidance::materialize_prompt_in(&crate::guidance::data_root(), &bin) {
        Ok(dir) => vec!["--plugin-dir".into(), crate::profile::shell_quote(&dir.to_string_lossy())],
        Err(_) => Vec::new(),
    }
}

/// Agent guidance for one launch (agent-guidance §4.2): only in a
/// worktrees-managed repo, only for a harness worktrees knows, and never on
/// the fail-closed launch (its `cmd` is not the harness, so `launch_cmd` would
/// not emit these anyway — this keeps the struct honest too).
fn guidance_for(p: &Project, ui: &mut dyn Ui, wt: &str, launch: &crate::profile::AiLaunch) -> Vec<String> {
    use crate::guidance::{self, Delivery};
    let Some(adapter) = crate::harness::for_cmd(&launch.cmd).filter(|_| !launch.cmd.is_empty()) else {
        return Vec::new();
    };
    let s = guidance::settings();
    if !s.enabled || !guidance::is_managed(p) {
        return Vec::new();
    }
    let m = match guidance::materialize() {
        Ok(m) => m,
        Err(e) => {
            ui.warn(&format!("agent guidance not delivered: {e}"));
            return Vec::new();
        }
    };
    let id = adapter.provider().id;
    // Only Codex needs the probe, and it costs a subprocess — so only then.
    let codex_own = (id == crate::provider::CODEX.id).then(|| guidance::codex_own_for_launch(wt)).flatten();
    match guidance::delivery(id, &m, &s, codex_own) {
        Delivery::On { flags } => flags,
        Delivery::Off | Delivery::Skipped { .. } | Delivery::Unchecked => Vec::new(),
    }
}

fn ai_launch_inner(p: &Project, ui: &mut dyn Ui, wt: &str, ai_cmd: &str) -> crate::profile::AiLaunch {
    let mut plain = crate::profile::AiLaunch::plain(ai_cmd);
    // A harness's place-derived flags (Codex's permission mode) ride on EVERY
    // launch of it, profiled or not — profiles are claude-only, and these are
    // not a profile setting.
    if let Some(a) = crate::harness::by_word(&plain.match_word) {
        plain.place_flags = a.place_flags(wt);
        // `trust::pi_flag` already withheld `--approve`; this is the WHY, said
        // where the launch happens rather than discovered in the lane.
        if a.provider().id == crate::provider::PI.id {
            let t = crate::trust::pi_launch_trust(wt);
            if t.shadowed && t.would_approve {
                ui.warn(&crate::trust::pi_shadow_warning(wt));
            }
        }
        // kimi keeps a conversation's mode across a resume and has no flag for
        // Always Ask, so a resume under it can come back looser: said here.
        if a.provider().id == crate::provider::KIMI.id {
            let recorded = crate::kimi::current_session(wt).and_then(|s| crate::kimi::session_mode(&s.wire()));
            if let Some(note) = crate::kimi::resume_note(crate::kimi::permissions(), recorded) {
                ui.warn(&format!("if this launch resumes: {note}"));
            }
        }
    }
    // Reads the same flag the PROBE side reads, so the two cannot get out of
    // step — `claude_config_dir_for_repo` returns `~/.claude` while this is off.
    if !crate::profile::launch_honors_profiles() {
        return plain;
    }
    // `ai_cmd = none` (plain shell), or a different AI tool. The profile model
    // is tool-agnostic but the recipe is claude's; anything else launches
    // exactly as it does today rather than being handed flags it never had.
    if plain.cmd.is_empty() || plain.match_word != crate::provider::CLAUDE.match_word {
        return plain;
    }
    let Some(prof) = crate::profile::resolve_profile(&p.main_root) else {
        return plain;
    };
    match crate::profile::materialize(&prof, wt, &p.main_root) {
        Ok(m) => {
            // Never swallowed: a skipped skill or a missing worktrees binary
            // changes what the session can do, so the user has to see it.
            for w in &m.warnings {
                ui.warn(&format!("profile '{}': {w}", prof.name));
            }
            crate::profile::claude_launch(&plain, &prof, &m)
        }
        Err(e) => {
            // FAIL CLOSED. Launching unprofiled claude here would be the worst
            // outcome available: a profile is frequently RESTRICTIVE — it is how
            // `--strict-mcp-config` removes a dangerous global server, and where
            // settings deny tools — so "couldn't apply your profile" must never
            // silently mean "ran without your restrictions". Every visible signal
            // (a pane running claude, the activity dots) would have said the
            // profile applied.
            //
            // It also keeps the probe/launch seam honest: an unprofiled fallback
            // writes its conversation to ~/.claude while the probes keep reading
            // the profile dir, so auto-resume would lose it — exactly the
            // divergence `launch_honors_profiles` exists to prevent.
            //
            // The pane still opens, on a plain shell with the reason printed, so
            // nothing is stranded and the user can run claude by hand if they
            // want it anyway.
            let msg = format!(
                "worktrees: profile '{}' could not be prepared: {e}\\nNOT launching claude — your profile's rules and MCP settings are not in effect.\\nFix the profile (or unset it) and reopen; run `claude` here to start an unprofiled session anyway.",
                prof.name
            );
            ui.error(&format!("profile '{}' could not be prepared ({e}) — claude not launched", prof.name));
            crate::profile::AiLaunch {
                profile: None,
                env: Vec::new(),
                cmd: format!("printf '%s\\n' {} >&2", crate::profile::shell_quote(&msg)),
                match_word: plain.match_word,
                opener: None,
                place_flags: Vec::new(),
                guidance: Vec::new(),
                planning: Vec::new(),
                prompt_hook: Vec::new(),
                model: None,
                effort: None,
                notes: Vec::new(),
                resume: false,
                resume_id: None,
                session_id: None,
                session_settings: None,
                mcp_config: None,
                force: false,
            }
        }
    }
}

/// Record `by` as `slug`'s `launched_by` — or clear it, for a launch with no
/// serve caller. No write when the place already says exactly that, so an
/// ordinary CLI launch in a place no device ever touched leaves
/// `.worktrees.places.json` alone (the profile stamp's rule, below).
pub fn stamp_launch(main_root: &str, slug: &str, by: Option<&crate::store::LaunchedBy>) -> Result<(), String> {
    let cur = crate::store::read_lenient(main_root).places.get(slug).and_then(|d| d.launched_by.clone());
    if cur.as_ref() == by {
        return Ok(());
    }
    crate::store::edit(main_root, slug, |d| d.launched_by = by.cloned())
}

fn label_of(id: &str) -> &str {
    crate::provider::PROVIDERS.iter().find(|p| p.id == id).map_or(id, |p| p.label)
}

/// An agent the caller did not know of would have been closed.
fn unasked(provider: &str) -> String {
    format!("{} is running here now, which was not on screen. Nothing was closed or started: look at the place again, then choose.", label_of(provider))
}

/// The sessions [`keep_agent`] closes, and whose each is, or why it closes none. `here`: the
/// agents live in the place; `ours`: a session name worktrees gives the place.
fn keep_plan(here: &[(String, &'static str)], keep: &str, closes: &[String], ours: impl Fn(&str) -> bool) -> Result<Vec<(String, &'static str)>, String> {
    if !here.iter().any(|(_, p)| *p == keep) {
        return Err(format!("{} is not running here any more. Nothing was closed or started.", label_of(keep)));
    }
    let mut out = Vec::new();
    for (name, provider) in here.iter().filter(|(_, p)| *p != keep) {
        if !ours(name) {
            return Err(format!("{} runs in tmux session '{name}', which worktrees did not start: close it there. Nothing was closed.", label_of(provider)));
        }
        if !closes.iter().any(|c| c == provider) {
            return Err(unasked(provider));
        }
        out.push((name.clone(), *provider));
    }
    Ok(out)
}

/// Keep `keep`, which must be running, and close the agents in `closes`: the
/// person's choice where two run in one place. It never starts one, and an
/// agent that appeared since they chose stops it. Under the launch's own lock,
/// so no `open` changes the agents between the look and the close. `closed`
/// gets the provider of each one it closed.
pub fn keep_agent(p: &Project, ui: &mut dyn Ui, slug: &str, keep: &str, closes: &[String], closed: &mut Vec<&'static str>) -> i32 {
    let _lock = match lock_agent_switch(&p.main_root) {
        Ok(f) => f,
        Err(e) => { ui.error(&e); return 1; }
    };
    let canonical = p.session_name(slug);
    let managed: Vec<String> = crate::provider::PROVIDERS.iter().map(|p| p.sidecar_name(&canonical)).collect();
    let here = tmux::PaneList::fetch()
        .map(|panes| p.place_panes(slug, &panes).agents_in(&p.place_dir(slug), (slug == "(main)").then_some(p.wt_root.as_str())))
        .unwrap_or_default();
    let close = match keep_plan(&here, keep, closes, |n| n == canonical || managed.iter().any(|m| m == n)) {
        Ok(c) => c,
        Err(why) => { ui.error(&why); return 1; }
    };
    for (name, provider) in close {
        tmux::kill_session(&name);
        if tmux::session_exists(&name) {
            ui.error(&format!("could not close the other agent session '{name}'"));
            return 1;
        }
        closed.push(provider);
        ui.info(&format!("closed the other agent session '{name}'; {} goes on", label_of(keep)));
    }
    0
}

/// Serialize provider changes across CLI, MCP and app processes. Without this,
/// two simultaneous opens can both see an empty place and create one session
/// each. The lock lives in Git's private directory, never in tracked files.
fn lock_agent_switch(main_root: &str) -> Result<File, String> {
    let output = crate::childenv::command("git").args(["-C", main_root, "rev-parse", "--absolute-git-dir"])
        .output().map_err(|e| format!("could not locate Git directory for agent switch: {e}"))?;
    if !output.status.success() {
        return Err("could not locate Git directory for agent switch".into());
    }
    let git_dir = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let path = Path::new(&git_dir).join("worktrees-agent-switch.lock");
    let file = OpenOptions::new().create(true).read(true).write(true).open(&path)
        .map_err(|e| format!("could not open agent switch lock {}: {e}", path.display()))?;
    // SAFETY: flock receives a live file descriptor. The returned File keeps
    // the exclusive lock until the whole launch/reuse operation finishes.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("could not lock agent switch: {}", std::io::Error::last_os_error()));
    }
    Ok(file)
}

/// The live session `launch` REUSES instead of creating one for `session_in`
/// in `wt`: that session, else (for a name that is not a provider sidecar) one
/// adopted by pane cwd. `None` means the launch creates a session — the only
/// kind an opener reaches. `launch` asks this after closing the place's other
/// providers' sessions, and `open --brief` asks it before; the answers agree,
/// because the sessions closed are sidecars (never adopted) or the canonical
/// one when `session_in` is a sidecar (when nothing is adopted).
pub fn session_to_reuse(p: &Project, wt: &str, session_in: &str, ai_word: &str) -> Option<String> {
    let slug = if wt == p.main_root { "(main)".to_string() } else { basename(wt) };
    if tmux::session_exists(session_in)
        && !tmux::PaneList::fetch_unnamed().is_some_and(|pl| pl.elsewhere(session_in, wt, p.place_exclude(&slug)))
    {
        return Some(session_in.to_string());
    }
    if crate::provider::is_sidecar(session_in) {
        return None;
    }
    // Adopting MAIN must skip panes under `.worktrees/` — worktree dirs nest
    // inside the main root, so without the exclusion opening main could
    // adopt (and attach to) a worktree's session instead of creating main's.
    let exclude = if wt == p.main_root { Some(p.wt_root.as_str()) } else { None };
    tmux::worktree_session_excluding(wt, ai_word, exclude).filter(|s| tmux::session_exists(s))
}

/// Why a session named `name` cannot be created for place `slug` at `wt`: the
/// name is taken by a session that lives elsewhere (`PaneList::elsewhere`), and
/// the place has none of its own to reuse. Another repo renders the same name,
/// and tmux has one namespace, so the launch is refused rather than handed
/// someone else's session. No path and no project is named: this text reaches
/// an agent through MCP, whatever cross-project reach says.
fn name_taken(p: &Project, slug: &str, wt: &str, name: &str, ai_word: &str) -> Option<String> {
    if !tmux::session_exists(name) || session_to_reuse(p, wt, name, ai_word).is_some() {
        return None;
    }
    Some(format!(
        "tmux session '{name}' is already in use outside '{slug}': another project names its sessions the same way. \
         Nothing was started. Give this project its own prefix — put one word in {}/.worktree-prefix — or use another branch name",
        p.main_root
    ))
}

/// The live provider sidecars of place `slug` that are its own, with each
/// one's provider. One `list-panes`.
pub(crate) fn own_sidecars(p: &Project, slug: &str) -> Vec<(&'static crate::provider::Provider, String)> {
    let Some(panes) = tmux::PaneList::fetch_unnamed() else { return Vec::new() };
    let canonical = p.session_name(slug);
    crate::provider::PROVIDERS
        .iter()
        .rev()
        .map(|pr| (pr, pr.sidecar_name(&canonical)))
        .filter(|(_, s)| p.owns_session(slug, s, &panes))
        .collect()
}

// ── (re)open a worktree's tmux session, then attach ──────────────────────────
// Returns 0 on success (session live / adopted / attached), 1 when tmux refuses
// to create the session (the reason is surfaced via ui.error — the app shows it
// and the CLI exits nonzero, instead of the old silent "Session ready" lie).
pub fn launch(p: &Project, ui: &mut dyn Ui, wt: &str, session_in: &str, install_cmd: &str, ai: &crate::profile::AiLaunch, do_attach: bool, spare_shell: bool) -> i32 {
    let keep = "exec \"${SHELL:-/bin/sh}\"";
    // The word tmux adoption matches on. It comes from the RESOLVED PROGRAM, not
    // from the string we are about to build: a profiled launch prefixes
    // `CLAUDE_CONFIG_DIR=… ` onto that string, and deriving the word from it
    // would yield `CLAUDE_CONFIG_DIR=…`. `session_in` substring-matches this
    // against `pane_current_command`, so getting it wrong does not error — it
    // silently downgrades adoption to "first pane in the worktree" and switches
    // the app's auto-resume off.
    let mut ai = ai.clone();
    let ai_word = ai.match_word.clone();
    let ai_cmd = ai.cmd.clone();
    let _switch_lock = if crate::provider::by_word(&ai_word).is_some() {
        match lock_agent_switch(&p.main_root) {
            Ok(file) => Some(file),
            Err(e) => { ui.error(&e); return 1; }
        }
    } else { None };
    let place_slug = if wt == p.main_root { "(main)".to_string() } else { basename(wt) };
    // Before anything is closed, counted or stamped for it.
    if let Some(why) = name_taken(p, &place_slug, wt, session_in, &ai_word) {
        ui.error(&why);
        return 1;
    }
    // A launch carrying the opener is retried WITH the brief: where the harness
    // has run before, a plain `open --force` would start it blank.
    let brief_retry = ai.opener.is_some().then(|| Path::new(wt).join(BRIEF_PATH));
    // …and names its harness when that is not the default: a bare `open`
    // starts the configured one, so a refused `new --ai codex` retried as
    // printed started Claude.
    let ai_retry = crate::provider::by_word(&ai_word)
        .filter(|_| crate::profile::ai_word_of(&crate::config::resolve_ai_cmd(None)) != ai_word)
        .map(|pr| format!(" --ai {}", pr.id))
        .unwrap_or_default();
    // …and the model and effort it was asked for, as the caller wrote them
    // (the harness may resolve a family word later): a bare `open` starts the
    // configured ones.
    let ai_retry = [("--model", &ai.model), ("--effort", &ai.effort)].iter().fold(ai_retry, |acc, (flag, word)| {
        match word.as_deref().filter(|w| !w.trim().is_empty()) {
            Some(w) => format!("{acc} {flag} {}", crate::profile::shell_quote(w)),
            None => acc,
        }
    });
    let soft_refusal = |ui: &mut dyn Ui, why: &str| -> i32 {
        let again = if place_slug == "(main)" {
            "re-run with --force (the app: Launch anyway)".to_string()
        } else if let Some(brief) = &brief_retry {
            format!("worktrees open {place_slug}{ai_retry} --force --brief {}", brief.display())
        } else {
            format!("worktrees open {place_slug}{ai_retry} --force")
        };
        // Forcing does not answer Codex's folder-trust prompt: it starts Codex
        // AT it, and only the user can answer there (worktrees never types into
        // it). Say that, rather than offering --force as the fix.
        let anyway = if why.contains(crate::codextrust::PROMPT_PHRASE) {
            "The place is ready. To start Codex anyway (it will wait at that prompt, to be answered in its pane)"
        } else {
            "The place is ready; to launch anyway"
        };
        ui.error(&format!("{why}. {anyway}: {again}"));
        crate::diag::EXIT_LAUNCH_REFUSED
    };
    // Held from the deciding live-agent count until `new-session` returns, so
    // parallel launches from any process count each other's sessions (`guard`).
    let mut machine_lock: Option<std::fs::File> = None;
    let mut launched_at: i64 = 0;
    let mut launched_ms: i64 = 0;
    // The harness's last word on a launch that will CREATE its session — before
    // the other agent is closed below, so a refused launch (pi's model host is
    // down, its node is too old) leaves whatever was running exactly as it was.
    if !ai_cmd.is_empty() && !tmux::session_exists(session_in) {
        // The machine's word: too many agents, too little memory. Every
        // harness, including one added tomorrow — memory is spent per session.
        // The sessions this place already has are the ones this launch reuses
        // or replaces, so they do not count against it; and a launch that will
        // only ADOPT a session already in the worktree starts nothing at all.
        let exclude = if wt == p.main_root { Some(p.wt_root.as_str()) } else { None };
        let adopts = !crate::provider::is_sidecar(session_in)
            && tmux::worktree_session_excluding(wt, &ai_word, exclude).is_some();
        let canonical = p.session_name(&place_slug);
        let mut mine: Vec<String> = crate::provider::PROVIDERS.iter().map(|pr| pr.sidecar_name(&canonical)).collect();
        mine.push(canonical);
        mine.push(session_in.to_string());
        let provider = crate::provider::by_word(&ai_word).map(|pr| pr.id);
        // 1. A cheap, UNLOCKED first look: refuses before any keychain or
        //    network probe the harness would make.
        if !adopts {
            match crate::guard::admit(provider, ai.force, &mine) {
                Ok(problems) => {
                    for pr in problems {
                        ui.warn(&pr);
                    }
                }
                Err(crate::harness::Refusal::Soft(why) | crate::harness::Refusal::Hard(why)) => return soft_refusal(ui, &why),
            }
        }
        // 2. The harness's own probes, with no machine lock held: they can wait
        //    15s on a network, and every launch on the machine would wait too.
        if let Some(adapter) = crate::harness::by_word(&ai_word) {
            match adapter.prepare(p, &place_slug, wt, &mut ai) {
                Ok(()) => {
                    for note in &ai.notes {
                        ui.info(note);
                    }
                }
                Err(crate::harness::Refusal::Hard(why)) => {
                    ui.error(&format!("{} not started: {why}", adapter.provider().label));
                    return 1;
                }
                Err(crate::harness::Refusal::Soft(why)) => return soft_refusal(ui, &why),
            }
        }
        // 3. The count that decides, under the machine lock, which is held only
        //    from here across `new-session`.
        if !adopts {
            machine_lock = crate::guard::launch_lock(|| ui.info("waiting for another launch to finish…"));
            if let Err(crate::harness::Refusal::Soft(why) | crate::harness::Refusal::Hard(why)) =
                crate::guard::admit(provider, ai.force, &mine)
            {
                return soft_refusal(ui, &why);
            }
        }
    }
    let ai = &ai;
    let ai_cmd = ai_cmd.as_str();
    // Provider changes are explicit opens. End the other Worktrees-managed AI
    // session before this one starts, so a place never has two active agents.
    // The canonical name predates provider sidecars; it may contain either AI.
    if crate::provider::by_word(&ai_word).is_some() {
        let slug = if wt == p.main_root { "(main)" } else { wt.rsplit('/').next().unwrap_or("") };
        let canonical = p.session_name(slug);
        let selected = crate::provider::by_word(&ai_word).unwrap();
        let managed: Vec<String> = crate::provider::PROVIDERS.iter().map(|p| p.sidecar_name(&canonical)).collect();
        let exclude = if wt == p.main_root { Some(p.wt_root.as_str()) } else { None };
        if let Some(panes) = tmux::PaneList::fetch() {
            let may_close = ui.may_close();
            for (name, provider) in panes.agents_in(wt, exclude) {
                if provider != selected.id && name != canonical && !managed.contains(&name) {
                    ui.error(&format!(
                        "{provider} is running in adopted tmux session '{name}'; close that session explicitly before switching to {ai_word}"
                    ));
                    return 1;
                }
                // After the adopted one: no page shows that, so "look again"
                // would be no help.
                if provider != selected.id && may_close.as_ref().is_some_and(|known| !known.iter().any(|k| k == provider)) {
                    ui.error(&unasked(provider));
                    return 1;
                }
            }
        }
        let mut other: Vec<String> = crate::provider::PROVIDERS.iter()
            .filter(|p| p.id != selected.id).map(|p| p.sidecar_name(&canonical)).collect();
        if session_in != canonical && tmux::canonical_provider(&canonical).id != selected.id
            && (selected.canonical_default || tmux::session_exists(&canonical)) {
            other.push(canonical);
        }
        for name in other {
            if name == session_in || !tmux::session_exists(&name) { continue; }
            if tmux::PaneList::fetch_unnamed().is_some_and(|pl| pl.elsewhere(&name, wt, exclude)) { continue; }
            tmux::kill_session(&name);
            if tmux::session_exists(&name) {
                ui.error(&format!("could not close the other agent session '{name}'; provider switch cancelled"));
                return 1;
            }
            ui.info(&format!("closed the other agent session '{name}' before starting {ai_word}"));
        }
    }
    let reused = session_to_reuse(p, wt, session_in, &ai_word);
    let session = reused.clone().unwrap_or_else(|| session_in.to_string());
    if reused.is_some() {
        // INFO, not warn. Finding the session already up is the normal, healthy
        // outcome of reopening a place — it is what a durable place IS — so it is
        // not something the user has to act on. At Warn severity it rode out
        // through `CaptureUi::warnings()` and `run_op` logged it on EVERY app
        // `open` (that path logs warnings even for rc=0), which is the whole of
        // what made the app log unreadable.
        //
        // The tail follows `do_attach` because only one of the two callers
        // attaches. The app passes false and embeds the session in its own PTY —
        // "— attaching." was simply not true there.
        let tail = if do_attach { "attaching." } else { "reusing it." };
        ui.info(&format!("tmux session '{session}' already in this worktree — {tail}"));
        // A reused session keeps the layout it was created with: `--spare`
        // shapes a session only when it creates one, and silently doing
        // nothing would read as the flag being broken. Said, never acted on —
        // splitting a live agent's pane is not this flag's job.
        if spare_shell {
            ui.info("--spare applies only when the session is created; this one keeps its panes (close it and open again to get the split).");
        }
        // The opener reaches only a session this launch CREATES. `open --brief`
        // refuses a live session before it writes anything; `new --brief` on a
        // place that already exists gets here with the brief written and its
        // agent never told — which used to be silent.
        if ai.opener.is_some() {
            ui.warn(&format!(
                "the brief was written, but tmux session '{session}' is already running here, so its agent was not told to read it \
                 — to start it on the brief: `worktrees close {place_slug}`, then `worktrees open {place_slug} --brief {}`; or message the agent",
                Path::new(wt).join(BRIEF_PATH).display()
            ));
        }
    } else {
        ui.header(&format!("Opening tmux session '{session}'"));
        // Env assignments go INSIDE the -ic string, ahead of the command, rather
        // than through `tmux new-session -e`: env baked into the process survives
        // detach, reattach and a tmux server restart by definition, and the bats
        // fake-tmux shim parses argv positionally with no `-e` case. Assignments
        // first also keeps the program itself as pane0's foreground process —
        // though NOT necessarily under the name `claude`: a natively-installed
        // claude is a symlink to `versions/<x.y.z>`, and macOS takes the
        // process name from the resolved target, so `pane_current_command`
        // reads `2.1.277`. See `tmux::is_version_like`.
        let pane0 = if !ai_cmd.is_empty() { pane0_command(ui, wt, ai, &session) } else { keep.to_string() };
        // The spare shell is an opt-in SECOND pane next to pane0 (AI): `new`
        // and `open` split only with `--spare`, and that pane is where `new`
        // runs the detected install. Everything else — the CLI's default, the
        // app, MCP's create_worktree — opens single-pane so the agent gets full
        // width; the app's scratch shell lives in the right dock's Terminal tab.
        // An install_cmd is only ever passed WITH the spare shell.
        let pane1 = if !install_cmd.is_empty() {
            format!("{install_cmd} && echo '✓ deps ready'; {keep}")
        } else {
            keep.to_string()
        };
        // Who this agent is launched for, BEFORE the session exists: its MCP
        // server reads the stamp when it starts, to narrow its reach (§7.5),
        // and serve's device-lane count reads it while this launch's lock is
        // still held. A device launch that cannot be recorded does not start —
        // unrecorded, it would carry the host's reach and escape the count.
        if !ai_cmd.is_empty() {
            let by = ui.launched_by();
            if let Err(e) = stamp_launch(&p.main_root, &place_slug, by.as_ref()) {
                if by.as_ref().is_some_and(|b| b.by.is_device()) {
                    ui.error(&format!("could not record which device launched this agent ({e}) — not starting it"));
                    return 1;
                }
                ui.warn(&format!("could not record who launched this agent: {e}"));
            }
        }
        launched_ms = crate::sysclock::now_epoch_ms();
        launched_at = launched_ms / 1000;
        match tmux::new_session(&session, wt, &pane0) {
            Ok(pid) => {
                tmux::tune_session(&session);
                // Stamp WHICH profile this session started with — including
                // "none at all". Only here, in the branch that actually creates a
                // session: an attach reuses whatever the running process already
                // loaded, so stamping there would clear a legitimate "restart to
                // apply" badge.
                //
                // Writing the CLEARED case matters as much as the set one. A
                // stamp that is only ever written and never cleared outlives the
                // binding: unbind a profile, relaunch, and the badge would keep
                // naming a profile the session is demonstrably not running — the
                // badge lying is the exact failure this feature exists to avoid.
                let slug = if wt == p.main_root { "(main)".to_string() } else { basename(wt) };
                let stamp = ai.profile.clone();
                // Skip the write entirely when there is nothing to record and
                // nothing to clear. Otherwise every unprofiled CLI launch would
                // rewrite `.worktrees.places.json` — bumping updated_epoch and
                // creating empty entries — for people who never use profiles.
                let already_clear = stamp.is_none()
                    && crate::store::read_lenient(&p.main_root)
                        .places
                        .get(&slug)
                        .map(|d| d.profile_id.is_none() && d.profile_epoch.is_none())
                        .unwrap_or(true);
                if already_clear {
                    // nothing to do
                } else if let Err(e) = crate::store::edit(&p.main_root, &slug, |d| match &stamp {
                    Some((id, epoch)) => {
                        d.profile_id = Some(id.clone());
                        d.profile_epoch = Some(*epoch);
                    }
                    None => {
                        d.profile_id = None;
                        d.profile_epoch = None;
                    }
                }) {
                    // Not fatal — the session is up — but silence here means the
                    // badge simply never appears, with nothing to explain why.
                    ui.warn(&format!("could not record which profile this session started with: {e}"));
                }
                // An explicitly chosen model is the place's until another is
                // chosen (pi records its own in `prepare`, with its session
                // generation). Nothing is written for a launch that chose none.
                if let (Some(model), false) = (ai.model.as_deref(), ai.resume) {
                    if let Some(h) = crate::provider::by_word(&ai_word).filter(|h| h.id != crate::provider::PI.id) {
                        let decl = crate::store::AgentDecl { harness: h.id.into(), model: Some(model.to_string()) };
                        if let Err(e) = crate::store::edit(&p.main_root, &slug, |d| d.agent = Some(decl)) {
                            ui.warn(&format!("could not record this place's model: {e}"));
                        }
                    }
                }
                if spare_shell {
                    tmux::split_window(&pid, wt, &pane1);
                    tmux::select_pane(&pid);
                }
            }
            Err(reason) => {
                // Loud-guard: a failed new-session must NOT read as "ready". The
                // app surfaces this in the error banner + app.log; the CLI exits
                // nonzero. (Fake shims always succeed → bats never sees this path.)
                ui.error(&format!("Failed to open tmux session '{session}': {reason}"));
                return 1;
            }
        }
    }
    // The critical section ends once the target exists. A CLI attach may stay
    // open for hours and must not hold the lock against a later switch — nor
    // the machine's launch lock against every other launch.
    drop(machine_lock);
    drop(_switch_lock);
    if !do_attach {
        // A Codex lane started on a brief that Codex refuses (a model it does
        // not offer, an account over its limit) fails in about two seconds and
        // then sits at an empty prompt. Say so now, in the launch's own answer,
        // rather than "Session ready" for a lane that never ran.
        if ai_word == "codex" && ai.opener.is_some() && !ai.resume && launched_at > 0 {
            match crate::activity::codex_start_outcome(wt, launched_ms, &session) {
                crate::activity::StartOutcome::Failed(why) => {
                    ui.error(&format!(
                        "Codex refused to start: {why} The place exists and the brief is written; nothing is running. Fix the cause and open the place again."
                    ));
                    return 1;
                }
                // The lane helper's own refusal (its app-server could not be
                // used, and Codex's own screen would stop at its folder-trust
                // prompt): its words say what to do, and its session is live.
                crate::activity::StartOutcome::Refused(why) => {
                    ui.error(&format!("{why} The place exists and the brief is written; tmux session '{session}' is open, with nothing running in it."));
                    return 1;
                }
                _ => {}
            }
        }
        ui.info(&format!("Session ready (detached). Attach with: tmux attach -t {session}"));
        return 0;
    }
    if !tmux::attach_or_switch(&session) {
        ui.info(&format!("Session ready (detached). Attach with: tmux attach -t {session}"));
    }
    0
}

/// Pane 0's whole command for an agent launch in `session`: the inner shell
/// running the agent, then the keep-alive shell. `launch` creates a session
/// with it and the agent restart respawns a pane with it, so the two cannot
/// drift (`docs/proposals/harness-restart.md`).
fn pane0_command(ui: &mut dyn Ui, wt: &str, ai: &crate::profile::AiLaunch, session: &str) -> String {
    let keep = "exec \"${SHELL:-/bin/sh}\"";
    let helper = deferred_opener(ui, wt, ai);
    // A Codex lane runs on its own app-server through the CLI's `codex-lane`
    // helper; any other launch, or a machine with no such CLI, is the plain one.
    let body = crate::codexlane::lane_bin()
        .and_then(|bin| ai.pane0_body_lane(keep, session, wt, &bin.to_string_lossy()))
        .unwrap_or_else(|| ai.pane0_body_for(keep, session));
    tmux::rc_launch(&format!("{helper}{body}"))
}

/// The command that relaunches the `harness` agent of the place at `wt`
/// (slug `slug`) in tmux session `session`, resuming EXACTLY the
/// conversation `resume_id` names: `open`'s own composition
/// (`ai_launch_for`, the adapter's `prepare`, `pane0_command`), with the
/// resume carried as an id — Claude's `--resume '<id>'`, Codex's
/// `resume '<id>'` — never a picker. The configured command when it is this
/// harness's, else the harness's own word, as `open --ai <harness>` picks.
///
/// A restart is not a new session: the one it replaces already ran in this
/// folder, under this window. So it is `force`d past the gates that keep
/// `open` from starting one that cannot work (a spent usage window, Codex's
/// folder trust); a harness that cannot run at all still refuses.
pub fn restart_command(p: &Project, ui: &mut dyn Ui, wt: &str, slug: &str, harness: &str, resume_id: &str, session: &str) -> Result<String, String> {
    let adapter = crate::harness::by_id(harness).ok_or_else(|| format!("unknown harness {harness}"))?;
    if !crate::codex::is_uuid(resume_id) {
        return Err("the session's id is not a UUID, so it cannot be resumed exactly".into());
    }
    let mut cmd = crate::config::resolve_ai_cmd(None);
    if crate::harness::for_cmd(&cmd).filter(|_| !cmd.is_empty()).map(|a| a.provider().id) != Some(harness) {
        cmd = crate::config::resolve_ai_cmd(Some(harness));
    }
    let mut ai = ai_launch_for(p, ui, wt, &cmd);
    if crate::harness::for_cmd(&ai.cmd).filter(|_| !ai.cmd.is_empty()).map(|a| a.provider().id) != Some(harness) {
        return Err(format!("the place's {} launch could not be prepared (its AI profile?) — see the log", adapter.provider().label));
    }
    (ai.resume, ai.resume_id, ai.force) = (true, Some(resume_id.to_string()), true);
    match adapter.prepare(p, slug, wt, &mut ai) {
        Ok(()) => {}
        Err(crate::harness::Refusal::Hard(why) | crate::harness::Refusal::Soft(why)) => return Err(why),
    }
    if !ai.resume {
        return Err("the harness would not resume this session".into());
    }
    Ok(pane0_command(ui, wt, &ai, session))
}

// ── do_switch — move a registered worktree to another branch (DWIM) ──────────
// Ok(()) on success/no-op; Err(code) on a guard failure (message already printed).
pub fn do_switch(p: &Project, ui: &mut dyn Ui, wt: &str, branch: &str, base: Option<&str>, do_fetch: bool, force: bool) -> Result<(), i32> {
    let slug = basename(wt);
    let reg = match Registered::at(p, wt) {
        Ok(Some(r)) => r,
        Ok(None) => {
            ui.error(&format!("'{slug}' is not a registered worktree — nothing was switched."));
            return Err(1);
        }
        Err(e) => {
            ui.error(&format!("git could not list this project's worktrees, so nothing was switched: {e}"));
            return Err(1);
        }
    };
    // git run in it would act on the project around it.
    if reg.link != Link::Good {
        say_unread(p, ui, &slug, &reg);
        ui.error("Refusing to switch. Repair it first.");
        return Err(1);
    }
    let cur = p.wt_branch(wt);
    if cur == branch {
        ui.info(&format!("Already on '{branch}' — nothing to do."));
        return Ok(());
    }
    let dirty = p.wt_dirty(wt);
    if !dirty.is_empty() && !force {
        ui.warn(&format!("Worktree '{}' has uncommitted changes:", basename(wt)));
        ui.plain(&indent(&dirty));
        ui.error("Refusing to switch. Commit/stash, or pass --force (git will still refuse on conflicts).");
        return Err(1);
    }
    // Off a detached HEAD, only the place's reflog has its commits then.
    let alone = Some(Alone::of(p, &reg)).filter(|a| !a.none());
    if let Some(a) = alone.as_ref().filter(|_| !force) {
        let why = match a.count {
            Some(1) => "1 commit would be left behind: no branch, tag or remote has it".to_string(),
            Some(n) => format!("{n} commits would be left behind: no branch, tag or remote has them"),
            None => "git could not say whether commits would be left behind".to_string(),
        };
        refuse_unheld(p, ui, &slug, a, &why, "switch", "leave them");
        return Err(1);
    }
    let main = &p.main_root;
    // `reason` is git's own captured stderr — surface it FIRST so the real cause
    // (the app's inherited stderr otherwise vanishes into the launchd void)
    // replaces the generic "checked out elsewhere?" guess.
    let switch_fail = |ui: &mut dyn Ui, reason: &str| -> Result<(), i32> {
        ui.error(reason);
        ui.error("git switch failed. If the branch is checked out in another worktree:");
        if let Some(list) = git::git_out(main, &["worktree", "list"]) {
            ui.plain(&indent(&list));
        }
        Err(1)
    };

    if git::git_ok(main, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]) {
        ui.info("Branch exists locally — switching.");
        if let Err(e) = git::git_status_captured(wt, &["switch", "--", branch]) {
            return switch_fail(ui, &e);
        }
    } else {
        if do_fetch && !git::git_ok(main, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{branch}")]) {
            ui.info(&format!("Fetching origin/{branch}..."));
            let _ = git::git(main, &["fetch", "--quiet", "origin", &format!("refs/heads/{branch}:refs/remotes/origin/{branch}")]);
        }
        if git::git_ok(main, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{branch}")]) {
            ui.info(&format!("Tracking remote branch origin/{branch}."));
            if let Err(e) = git::git_status_captured(wt, &["switch", "--", branch]) {
                return switch_fail(ui, &e);
            }
        } else {
            let base = base.map(|s| s.to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| p.default_base());
            // Every `--` in this function is load-bearing: git reads options
            // wherever they sit, and `fetch origin --upload-pack=<cmd>` RUNS
            // <cmd>. A base or branch can reach here from a client (`argv`).
            if do_fetch {
                let _ = git::git(main, &["fetch", "--quiet", "origin", "--", &base]);
            }
            let mut start = base.clone();
            if git::git_ok(main, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{base}")]) {
                start = format!("origin/{base}");
            }
            ui.info(&format!("Creating new branch '{branch}' off '{start}'."));
            if let Err(e) = git::git_status_captured(wt, &["switch", "-c", branch, "--", &start]) {
                return switch_fail(ui, &e);
            }
        }
    }
    ui.info(&format!("was '{cur}' → now '{branch}'. Session and deps untouched — keep working."));
    if let Some(a) = &alone {
        say_gone(p, ui, &slug, a);
    }
    Ok(())
}

// ── new / co ─────────────────────────────────────────────────────────────────

/// The planning-with-files working directory, relative to the worktree — every
/// repo of ours already gitignores it, and the close-out ritual archives it.
///
/// The brief is one file in it (`BRIEF_PATH`). The skill's parallel-plan mode
/// fills the rest: `.planning/<slug>/{task_plan,findings,progress}.md`, one
/// slug per workstream, plus whatever notes that session wrote beside them.
/// `docs::walk` lists the whole directory for that reason — the brief is what
/// this tool writes, and the plan is what the session writes, and a Docs tab
/// that shows the first and hides the second is showing the staler half.
pub const PLANNING_DIR: &str = ".planning";
/// Where a place's brief lives, relative to the worktree. Inside `PLANNING_DIR`
/// so the task an agent was given is kept with the rest of that session's
/// working memory.
pub const BRIEF_PATH: &str = ".planning/brief.md";
/// The prompt claude is launched on when a brief was written. Fixed text: the
/// brief itself never travels through argv, only this pointer to it does.
pub const BRIEF_OPENER: &str = "Read .planning/brief.md and begin.";

pub fn agent_session_name(canonical: &str, ai_word: &str) -> String {
    let Some(provider) = crate::provider::by_word(ai_word) else { return canonical.to_string() };
    let owner = tmux::canonical_provider(canonical);
    let sidecar_exists = provider.canonical_default && tmux::session_exists(&provider.sidecar_name(canonical));
    provider.session_name(canonical, owner.id, sidecar_exists)
}

/// `ai_cmd` with its resume words. A harness that resumes an exact session
/// has none (`AiLaunch::resume` carries it), and gets `ai_cmd` back untouched —
/// not with a trailing space `launch_cmd` would carry into argv.
pub fn resume_words(ai_cmd: &str, cwd: &str, resume_id: Option<&str>) -> String {
    if resume_id.is_some() && crate::harness::for_cmd(ai_cmd).is_some_and(|a| a.provider().id == crate::provider::CLAUDE.id) {
        // `--resume '<id>'` is carried by the launch (`Claude::launch_args`):
        // a bare `-r` beside it would open the picker.
        return ai_cmd.to_string();
    }
    resume_command(ai_cmd, cwd)
}

/// `ai_cmd` with its configured resume words (see [`resume_words`]).
pub fn resume_command(ai_cmd: &str, cwd: &str) -> String {
    let arg = crate::config::resolve_ai_resume_arg_for(ai_cmd, cwd);
    if arg.is_empty() {
        ai_cmd.to_string()
    } else {
        format!("{ai_cmd} {arg}")
    }
}

/// Whether a resume asked for in `wt` may be launched: always for a
/// non-harness command and for Claude, only with a conversation there for a
/// harness whose resume would otherwise reach outside the place
/// (`harness::Adapter::may_resume`).
pub fn may_resume(p: &Project, ai_cmd: &str, wt: &str) -> bool {
    crate::harness::for_cmd(ai_cmd).is_none_or(|a| a.may_resume(p, wt))
}

/// Whether a resume in `wt` may launch, AND the exact session it must attach
/// to when the harness names one.
///
/// Both answers from ONE history walk. They used to come from two: `may_resume`
/// scanned all of Codex's rollouts to decide, and `prepare` scanned them again
/// to pick — about 0.2–0.3s of duplicated work per open, three walks on
/// `new --brief`. Worse, the second walk could disagree with the first, and the
/// branch that handled the disagreement was unreachable from either caller and
/// so untested; it was standing guard over the cross-worktree resume this whole
/// change exists to prevent.
///
/// `canonical` is the place's canonical tmux session name. A harness that
/// records the name its agent was launched under (Claude) resumes the
/// conversation of that exact name first, by id, and that wins over a
/// user-set `ai_resume_arg`, as Codex's exact session does: the picker is the
/// fallback only. See [`resume_words`].
pub fn resume_plan(p: &Project, ai_cmd: &str, wt: &str, canonical: &str) -> (bool, Option<String>) {
    let Some(a) = crate::harness::for_cmd(ai_cmd) else { return (true, None) };
    if let Some(id) = a.resume_named(p, wt, &agent_session_name(canonical, a.provider().match_word)) {
        return (true, Some(id));
    }
    match a.resume_target(p, wt) {
        // Claude and pi: the id is not how they resume, so the old question
        // still decides.
        crate::harness::ResumeTarget::NotNamed => (a.may_resume(p, wt), None),
        crate::harness::ResumeTarget::Session(id) => (true, Some(id)),
        crate::harness::ResumeTarget::Nothing => (false, None),
    }
}

/// What the Plan tab's "Generate plan" button pastes into a place's Claude
/// session: a request to write down the work already in flight there.
///
/// Fixed text, never generated — same rule as `BRIEF_OPENER`. It is pasted
/// into a live session the user is looking at, so what arrives must be
/// something they can read once and trust every time, not a string assembled
/// from the place's own (session-written) files.
///
/// It names NO directory. The planning-with-files skill decides whether the
/// files go at the repo root or under `.planning/<slug>/`, and
/// `plan::summarize` already resolves both; a path here would be a second
/// opinion that could only ever disagree with the skill. `.planning/brief.md`
/// is mentioned as something to READ, because that is where the app writes a
/// brief (`BRIEF_PATH`).
///
/// The SESSION writes the files; the app never does (the Plan tab is
/// read-only). And no trailing newline: `tmux::paste_to_ai` pastes without
/// one on purpose, so the prompt waits at claude's input for the user's Enter.
pub const PLAN_PROMPT: &str = "Use the planning-with-files skill to capture the work already in flight in this place as a plan: task_plan.md, findings.md and progress.md, wherever that skill keeps them here. Record what is actually underway — the goal, what is done, what is next, what has been learned and any errors hit — starting from .planning/brief.md if there is one. If nothing is in flight, say so rather than inventing phases.";

/// The Plan tab's "Ask (main)": the prompt pasted into `(main)`'s agent asking
/// the orchestrator to bring what it steers for one place up to date.
///
/// Fixed text with ONE hole, `{slug}`, filled only by `plan_update_prompt` from
/// the place's own directory name — never from anything the frontend typed.
/// It names what main may write (the lane's brief, which main wrote and which
/// is untracked) and forbids the rest of the lane's tree: the plan files are
/// the lane SESSION's, so main reads them and does not edit them. No trailing
/// newline, for the same reason as `PLAN_PROMPT`: the user sends it.
pub const PLAN_UPDATE_PROMPT: &str = "Update your plan for the place {slug}. Read where it actually is: its place_status, its task_plan.md, progress.md and findings.md, and its branch's commits. Bring your own plan for it up to date, and if its .planning/brief.md is stale, rewrite that brief to match the work; touch nothing else in its tree. Then message its agent saying what changed, or say here that nothing needed to.";

/// `PLAN_UPDATE_PROMPT` for `slug`, or `None` when the slug is not a plain
/// directory name. A slug is pasted into another agent's prompt, so anything
/// outside `[A-Za-z0-9._-]` (spaces, quotes, newlines, `/`, `(main)`'s
/// parentheses) is refused rather than escaped.
pub fn plan_update_prompt(slug: &str) -> Option<String> {
    let plain = !slug.is_empty()
        && slug.len() <= 128
        && !slug.starts_with('.')
        && slug.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    plain.then(|| PLAN_UPDATE_PROMPT.replace("{slug}", slug))
}

/// The worktree is a checkout, so `.planning/brief.md` — or `.planning` — can
/// arrive as a committed symlink. `fsx` replaces a link at the file rather than
/// writing through it; a linked `.planning` is refused, as the plan pointer
/// refuses it, because following it puts the brief wherever it points.
fn write_brief(wt: &str, text: &str) -> std::io::Result<()> {
    let path = Path::new(wt).join(BRIEF_PATH);
    let dir = Path::new(wt).join(PLANNING_DIR);
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{PLANNING_DIR} is not a real directory here"),
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(&dir)?,
        Err(e) => return Err(e),
    }
    let mut body = text.to_string();
    if !body.ends_with('\n') {
        body.push('\n');
    }
    keep_old_brief(&path, &Path::new(wt).join(OLD_BRIEFS_DIR), body.as_bytes(), crate::sysclock::now_epoch())?;
    crate::fsx::write_atomic(&path, body.as_bytes(), None)
}

/// Where a replaced brief goes: git ignores `.planning/`, so nothing else has it.
pub const OLD_BRIEFS_DIR: &str = ".planning/old-briefs";

/// The most replaced briefs a place keeps; past it the oldest goes.
const OLD_BRIEFS_MAX: usize = 10;

/// Copy the brief at `path` into `dir` before `new` replaces it. A brief that
/// says the same, and a link (never read through), leave no copy. An error
/// stops the write: the old text would have no other copy.
fn keep_old_brief(path: &Path, dir: &Path, new: &[u8], now: i64) -> std::io::Result<()> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    let old = std::fs::read(path)?;
    if old == new {
        return Ok(());
    }
    match std::fs::symlink_metadata(dir) {
        Ok(m) if m.is_dir() => {}
        Ok(_) => return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{OLD_BRIEFS_DIR} is not a real directory here"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::create_dir(dir)?,
        Err(e) => return Err(e),
    }
    let base = format!("brief-{}", crate::autoclean::stamp(now));
    // Two digits always, so the names sort by age.
    let to = (1..100).map(|n| dir.join(format!("{base}-{n:02}.md"))).find(|p| std::fs::symlink_metadata(p).is_err());
    let to = to.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{OLD_BRIEFS_DIR} has no free name")))?;
    crate::fsx::write_atomic(&to, &old, None)?;
    let mut ours: Vec<_> = std::fs::read_dir(dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| is_old_brief(n)).collect();
    ours.sort();
    for n in ours.iter().take(ours.len().saturating_sub(OLD_BRIEFS_MAX)) {
        let _ = std::fs::remove_file(dir.join(n));
    }
    Ok(())
}

/// `brief-YYYYMMDD-HHMMSS-NN.md`: a name `keep_old_brief` made, so a file of
/// anybody else's in that folder is never pruned.
fn is_old_brief(name: &str) -> bool {
    let shape = "brief-00000000-000000-00.md";
    name.len() == shape.len() && name.bytes().zip(shape.bytes()).all(|(a, b)| if b == b'0' { a.is_ascii_digit() } else { a == b })
}

/// Write a brief and say so — `new --brief` and `open --brief` alike. A
/// failure is loud and the caller's launch must not go ahead: a session
/// started on "read the brief" with no brief sits asking what to do.
fn put_brief(ui: &mut dyn Ui, wt: &str, text: &str) -> bool {
    if let Err(e) = write_brief(wt, text) {
        ui.error(&format!("could not write {BRIEF_PATH}: {e}"));
        return false;
    }
    ui.info(&format!("brief: {BRIEF_PATH}"));
    // Belongs to the session, never to the branch. Real git answers this
    // (the bats harness runs real git), so the warning is exact, not a guess.
    if !git::git_ok(wt, &["check-ignore", "-q", BRIEF_PATH]) {
        ui.warn(".planning/ is not ignored by git in this repo — add `.planning/` to .gitignore (or .git/info/exclude) so the brief never lands in a commit");
    }
    true
}

/// The text of `open`'s warning when a place has a brief its agent will not
/// be told about. MCP's `open_place` finds it in a result by this phrase.
pub const BRIEF_SKIPPED: &str = "so it won't be told to read it";

/// Whether `open` hands the agent `BRIEF_OPENER`, and whether it has to say
/// that it does not.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenerPlan {
    Send,
    Skip,
    /// The place has a brief and this harness has run there before, so the
    /// opener is not sent — say so (`BRIEF_SKIPPED`), naming `open --brief`.
    Warn,
}

/// `open`'s opener decision. `rebrief` (`--brief`) always sends it; the caller
/// has already refused a re-brief that could not reach a NEW session (a live
/// one, a resume, no agent). Otherwise the opener goes only to a fresh launch
/// of a harness that has never run in a place with a brief — a `new --brief`
/// whose launch was refused — and a fresh launch of one that HAS is the silent
/// case this warns about. A reused session starts nothing, so nothing is
/// skipped. The two questions that cost something are closures, asked only
/// when the answer matters: `reuses` asks tmux, and `never_launched` can walk
/// a harness's whole history (Codex's), on an `open` the app makes constantly.
pub fn opener_plan(
    rebrief: bool,
    resume: bool,
    agent: bool,
    has_brief: bool,
    reuses: impl FnOnce() -> bool,
    never_launched: impl FnOnce() -> bool,
) -> OpenerPlan {
    if rebrief {
        return OpenerPlan::Send;
    }
    if resume || !agent || !has_brief || reuses() {
        return OpenerPlan::Skip;
    }
    if never_launched() {
        OpenerPlan::Send
    } else {
        OpenerPlan::Warn
    }
}

/// Say what an exclude write came to — only when it wrote or failed; an
/// already-ignored `.planning/` is the normal case after the first time. A
/// tracked one is quiet here because it is said elsewhere: by the setting that
/// made the project full, and by `new`'s own tracked-files warning (and a
/// tracked root plan file is the repo's own, said by the setting alone).
fn report_exclude(ui: &mut dyn Ui, h: &crate::planning::Healed) {
    use crate::planning::Exclude;
    for (t, x) in h.each() {
        match x {
            Exclude::Added => ui.info(&x.words_for(t)),
            Exclude::Failed { .. } => ui.warn(&x.words_for(t)),
            Exclude::Ignored | Exclude::Listed | Exclude::Tracked => {}
        }
    }
}

/// Full planning's write at `new`: `.planning/.active_plan` = the topic (the
/// place's slug) and an empty `.planning/<topic>/`. Never through a link —
/// every component is lstat'd first, and the pointer is created with
/// `O_EXCL`, which refuses a symlink too — and never over an existing pointer,
/// which the session may have chosen. Failures warn: the place is still
/// usable, it just starts with "no plan yet".
fn write_plan_pointer(p: &Project, ui: &mut dyn Ui, wt: &str, topic: &str) {
    use std::io::Write;
    let real_dir = |q: &Path| std::fs::symlink_metadata(q).map(|m| m.is_dir()).ok();
    let planning = Path::new(wt).join(PLANNING_DIR);
    match real_dir(&planning) {
        Some(true) => {}
        None => {
            if let Err(e) = std::fs::create_dir(&planning) {
                ui.warn(&format!("planning: could not create {PLANNING_DIR}/: {e}"));
                return;
            }
        }
        Some(false) => {
            ui.warn(&format!("planning: {PLANNING_DIR} is not a real directory here — not writing a plan pointer"));
            return;
        }
    }
    // The exclude is about the CLONE, not this pointer: a reused place, or one
    // whose session already wrote `.active_plan`, still needs it.
    report_exclude(ui, &crate::planning::heal(&p.git_common, wt));
    let active = planning.join(".active_plan");
    if std::fs::symlink_metadata(&active).is_ok() {
        return;
    }
    let dir = planning.join(topic);
    match real_dir(&dir) {
        Some(true) => {}
        None => {
            if let Err(e) = std::fs::create_dir(&dir) {
                ui.warn(&format!("planning: could not create {PLANNING_DIR}/{topic}/: {e}"));
                return;
            }
        }
        Some(false) => {
            ui.warn(&format!("planning: {PLANNING_DIR}/{topic} is not a real directory — not writing a plan pointer"));
            return;
        }
    }
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&active)
        .and_then(|mut f| writeln!(f, "{topic}"));
    if let Err(e) = written {
        ui.warn(&format!("planning: could not write {PLANNING_DIR}/.active_plan: {e}"));
        return;
    }
    ui.info(&format!("plan: {PLANNING_DIR}/{topic}/ (owned planning)"));
}

/// `started_by` for a place `cmd_new` just created, from `Ui::started_from`
/// (`(main)` is no starter), with `handed_to` and `under` cleared: the store
/// never forgets, and a reused slug must not inherit its namesake's links.
/// Writes nothing when there is nothing to record or clear, so a repo whose
/// places have no lineage gets no store write from `new`.
pub fn record_origin(p: &Project, ui: &mut dyn Ui, slug: &str) {
    use crate::ui::StartedFrom;
    let now = crate::sysclock::now_epoch();
    let starter = match ui.started_from() {
        StartedFrom::Nobody => None,
        StartedFrom::Cwd => std::env::current_dir()
            .ok()
            .and_then(|d| p.place_containing(&d).ok())
            .filter(|r| !r.is_main && r.slug != slug)
            .map(|r| crate::store::Link::to(&r.slug, now)),
        StartedFrom::Place { slug: from, project } => (from != crate::lineage::MAIN && (project.is_some() || from != slug))
            .then(|| crate::store::Link { project, ..crate::store::Link::to(&from, now) }),
        StartedFrom::Chat { conv, address } => Some(crate::store::Link { chat: Some(address), ..crate::store::Link::to(&conv, now) }),
        StartedFrom::Idea { conv, address } => Some(crate::store::Link { idea: Some(address), ..crate::store::Link::to(&conv, now) }),
        StartedFrom::Client { name, address } => Some(crate::store::Link { client: Some(address), ..crate::store::Link::to(&name, now) }),
    };
    let stale = crate::store::read_lenient(&p.main_root)
        .places
        .get(slug)
        .is_some_and(|d| d.started_by.is_some() || d.handed_to.is_some() || d.under.is_some());
    if starter.is_none() && !stale {
        return;
    }
    let said = starter.as_ref().map(|l| match (&l.chat, &l.project) {
        (Some(addr), _) => format!("the workspace chat {addr}"),
        _ if l.client.is_some() => format!("the client {}", l.client.as_deref().unwrap_or_default()),
        _ if l.idea.is_some() => format!("the idea conversation {}", l.idea.as_deref().unwrap_or_default()),
        (None, Some(pn)) => format!("{pn}:{}", l.place),
        (None, None) => l.place.clone(),
    });
    if let Err(e) = crate::store::edit(&p.main_root, slug, |d| {
        d.started_by = starter;
        d.handed_to = None;
        d.under = None;
    }) {
        ui.warn(&format!("could not record who started '{slug}': {e}"));
    } else if let Some(s) = said {
        ui.info(&format!("started by: {s}"));
    }
}

/// Record `client` as who runs the lane `slug`, whoever started it. Where the
/// lane is DRAWN (`under`) stays: that is the user's.
pub fn take_over(p: &Project, slug: &str, client: &crate::clientinbox::ClientAddress) -> Result<(), String> {
    if slug == crate::lineage::MAIN || !p.place_index().iter().any(|r| r.slug == slug) {
        return Err(format!("{slug} is not a lane"));
    }
    let link = crate::store::Link { client: Some(client.text()), ..crate::store::Link::to(client.name(), crate::sysclock::now_epoch()) };
    crate::store::edit(&p.main_root, slug, |d| {
        d.started_by = Some(link);
        d.handed_to = None;
    })
    .map(|_| ())
}

pub fn cmd_new(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut do_install, mut do_tmux, mut do_attach, mut do_fetch, mut resume) = (true, true, true, true, false);
    let (mut branch, mut base, mut name, mut ai_flag) = (String::new(), String::new(), None::<String>, None::<String>);
    let (mut model, mut force) = (None::<String>, false);
    let mut effort: Option<String> = None;
    // `--brief <text>`: the agent's task, written to BRIEF_PATH in the new
    // worktree; claude then opens on BRIEF_OPENER. This is how an orchestrator
    // (the MCP `create_worktree` tool) hands a place its work.
    let mut brief: Option<String> = None;
    // `--brief-file <file>|-`: the same brief, read from a file or stdin, as
    // `open --brief` reads it. `--brief` stays TEXT for every caller that
    // passes text (MCP, review, the app); a path given there is refused below.
    let mut brief_src: Option<String> = None;
    // Single pane by default: the agent gets full width, and a detected install
    // is printed as a `then:` hint instead of run. `--spare` opts back into the
    // old split, where pane 1 runs that install. `--no-spare` was the opt-out
    // when the split was the default; the app, scripts and older briefs still
    // pass it, so it stays accepted, and of the two the last one given wins.
    let mut spare_shell = false;
    let mut expect = "";
    let (opts, rest) = crate::argv::split_options(args);
    let mut pos: Vec<&str> = Vec::new();
    for arg in opts {
        if !expect.is_empty() {
            // A brief is prose and is consumed WHOLE as the value — a markdown
            // list starts with `- `, and refusing it would refuse the most
            // natural brief there is. Nothing in it is ever read as a flag.
            // Every other value is refused when it LOOKS like one: at a shell
            // that is a value the user forgot (`--name --no-fetch`), and taking
            // it would swallow the flag they meant. A value that really starts
            // with `-` can ride glued on, `--name=-x`, which is how the command
            // layer passes every client value so none of them can hit this.
            if arg.starts_with('-') && expect != "brief" && !(expect == "brief-file" && arg == "-") {
                ui.error(&format!("--{expect} needs a value (got '{arg}')"));
                return 1;
            }
            match expect {
                "name" => name = Some(arg.clone()),
                "ai" => ai_flag = Some(arg.clone()),
                "model" => model = Some(arg.clone()),
                "effort" => effort = Some(arg.clone()),
                "brief" => brief = Some(arg.clone()),
                "brief-file" => brief_src = Some(arg.clone()),
                _ => {}
            }
            expect = "";
            continue;
        }
        match arg.as_str() {
            "--no-install" => do_install = false,
            "--no-tmux" => do_tmux = false,
            "--no-attach" => do_attach = false,
            "--spare" => spare_shell = true,
            "--no-spare" => spare_shell = false,
            "--no-fetch" => do_fetch = false,
            "-r" | "--resume" => resume = true,
            "--name" => expect = "name",
            s if s.starts_with("--name=") => name = Some(s["--name=".len()..].to_string()),
            "--ai" => expect = "ai",
            s if s.starts_with("--ai=") => ai_flag = Some(s["--ai=".len()..].to_string()),
            "--model" => expect = "model",
            s if s.starts_with("--model=") => model = Some(s["--model=".len()..].to_string()),
            "--effort" => expect = "effort",
            s if s.starts_with("--effort=") => effort = Some(s["--effort=".len()..].to_string()),
            "--force" => force = true,
            "--brief" => expect = "brief",
            s if s.starts_with("--brief=") => brief = Some(s["--brief=".len()..].to_string()),
            "--brief-file" => expect = "brief-file",
            s if s.starts_with("--brief-file=") => brief_src = Some(s["--brief-file=".len()..].to_string()),
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => pos.push(s),
        }
    }
    if !expect.is_empty() {
        ui.error(&format!("--{expect} needs a value"));
        return 1;
    }
    // Both brief checks run here, before any branch, place or session exists.
    if brief.is_some() && brief_src.is_some() {
        ui.error("--brief and --brief-file both give the brief: pass one");
        return 1;
    }
    if let Some(why) = brief.as_deref().and_then(brief_text_is_a_path) {
        ui.error(&why);
        return 1;
    }
    if let Some(src) = brief_src {
        match read_brief_source(&src) {
            Ok(text) => brief = Some(text),
            Err(e) => {
                ui.error(&e);
                return 1;
            }
        }
    }
    pos.extend(rest.iter().map(String::as_str));
    for s in pos {
        if branch.is_empty() {
            branch = s.to_string();
        } else if base.is_empty() {
            base = s.to_string();
        } else {
            ui.error(&format!("Too many args: {s}"));
            return 1;
        }
    }
    if branch.is_empty() {
        ui.error("Branch name required.  e.g. worktrees new feat/foo");
        return 1;
    }
    // A bad --model is refused before anything is created.
    if let Err(e) = check_model(model.as_deref(), &crate::config::resolve_ai_cmd(ai_flag.as_deref())) {
        ui.error(&e);
        return 1;
    }
    if let Err(e) = check_effort(effort.as_deref(), model.as_deref(), &crate::config::resolve_ai_cmd(ai_flag.as_deref())) {
        ui.error(&e);
        return 1;
    }
    let branch = strip_origin(&branch).to_string();
    // A freshly `git init`ed repo has an UNBORN HEAD: the branch ref exists in
    // name only, with no commit behind it, so every start-point is unresolvable
    // and `git worktree add` dies with "fatal: not a valid object name: 'main'".
    // Nothing downstream can recover, and git's message names neither the cause
    // nor the fix — so refuse here, with the one command that unblocks it.
    if !git::has_commits(&p.main_root) {
        ui.error("This repo has no commits yet — git cannot create a worktree off an unborn branch.");
        ui.error(&crate::commitident::remedy(&p.main_root, &[]).join("\n"));
        return 1;
    }
    if base.is_empty() {
        base = p.default_base();
    }
    if do_tmux && !tmux::have_tmux() {
        ui.warn("tmux not found — continuing with --no-tmux");
        do_tmux = false;
    }

    let mut slug = slugify(name.as_deref().unwrap_or(&branch));
    let mut wt = format!("{}/{}", p.wt_root_dir(), slug);

    if !Path::new(&wt).exists() {
        if let Some(holder) = p.wt_for_branch(&branch) {
            if name.is_some() {
                ui.error(&format!("Branch '{branch}' is already checked out in worktree '{}' — can't also put it in '{slug}'.", basename(&holder)));
                ui.error(&format!("Use: worktrees open {}   (or switch that worktree off the branch first)", basename(&holder)));
                return 1;
            }
            slug = basename(&holder);
            wt = holder;
            ui.info(&format!("Branch '{branch}' already lives in worktree '{slug}' — using that."));
        }
    }

    // Whose name is it? Asked before anything exists: a worktree whose agent
    // cannot be started is not what `new` was asked for.
    if do_tmux {
        let word = crate::profile::ai_word_of(&crate::config::resolve_ai_cmd(ai_flag.as_deref()));
        if let Some(why) = name_taken(p, &slug, &wt, &agent_session_name(&p.session_name(&slug), &word), &word) {
            ui.error(&why);
            return 1;
        }
    }

    // §1.1 — either the tool fully provisions a project it recognizes, or it
    // refuses to create there. A config that does not PARSE is knowable before any
    // side effect (unlike a materialization failure, which needs the worktree to
    // exist), so it is refused here, ahead of `ensure_excluded` — the first thing
    // below that touches anything. Parsed once and reused: the apply step further
    // down takes this value rather than re-reading the file (§8's ordering for
    // that step is unchanged — it still runs after the git create block).
    let project_cfg = match load_project_config(p, ui) {
        Ok(c) => c,
        Err(code) => {
            ui.error("Refusing to create a worktree this repo's config cannot provision — fix .worktrees.toml first.");
            return code;
        }
    };

    let session = p.session_name(&slug);
    p.ensure_excluded();

    ui.header(&format!("Worktree for '{branch}'"));
    ui.info(&format!("repo: {}  (prefix: {})", p.main_root, p.prefix));
    ui.info(&format!("dir : {wt}"));

    // Its folder was deleted by hand: git still has it registered, and would
    // refuse to make it again. Only its own entry goes, and not while that is
    // the last thing to name its commits.
    if !Path::new(&wt).exists() {
        if let Ok(Some(r)) = Registered::at(p, &wt) {
            if let Some(now) = r.moved_to(p) {
                refuse_moved(p, ui, &slug, &now, "created");
                return 1;
            }
            let alone = Alone::of(p, &r);
            if let Some(why) = crate::unheld::would_lose(alone.count) {
                refuse_unheld(p, ui, &slug, &alone, &format!("its folder is gone, and {why}"), "create it again", "");
                return 1;
            }
            if r.locked() {
                ui.error(&format!("'{slug}' is locked (git worktree lock), and its folder is not there — nothing was created."));
                return 1;
            }
            if let Some(why) = r.admin.as_deref().and_then(crate::autoclean::modules_loss) {
                ui.error(&format!("The folder of '{slug}' is gone, and {why} — nothing was created. To let that go: worktrees rm --force {slug}"));
                return 1;
            }
            if let Err(e) = r.remove(p) {
                ui.error(&e);
                return 1;
            }
        }
    }

    let mut already = false;
    if p.is_registered(&wt) {
        already = true;
        let cur = p.wt_branch(&wt);
        if cur == branch {
            ui.warn(&format!("Worktree already exists on '{branch}' — reusing it (skipping create/install)."));
        } else {
            ui.warn(&format!("Worktree '{slug}' exists but is on '{cur}' — switching to '{branch}'."));
            if do_switch(p, ui, &wt, &branch, Some(&base), do_fetch, false).is_err() {
                return 1;
            }
        }
    } else if Path::new(&wt).exists() {
        ui.error(&format!("{wt} exists but is not a registered worktree. Remove it or pick another branch."));
        return 1;
    } else if git::git_ok(&p.main_root, &["show-ref", "--verify", "--quiet", &format!("refs/heads/{branch}")]) {
        ui.info(&format!("Branch '{branch}' exists locally — checking it out."));
        if let Err(e) = git::git_status_captured(&p.main_root, &["worktree", "add", "--", &wt, &branch]) {
            ui.error(&e);
            ui.error(&format!("Failed to add worktree for '{branch}' at {wt}."));
            return 1;
        }
    } else {
        // ONE round trip, not two. This block has two questions for the remote —
        // "does origin/<branch> exist?" and "is origin/<base> current?" — and it
        // used to pay a separate fetch for each. Worse, the FIRST of them asked
        // for `refs/heads/<branch>` on a branch the user is typically inventing,
        // so it could not succeed: `fatal: couldn't find remote ref`, one full
        // network wait spent to learn nothing. Measured here, that pair was
        // ~1.6s of a 2.07s `new` — most of the delay that made the app look hung.
        //
        // A default `git fetch origin` answers both at once, and both `show-ref`
        // calls below then read purely local refs. Narrowing to be aware of: this
        // honours the repo's CONFIGURED refspec, so in a `--single-branch` clone
        // an unfetched remote branch no longer materializes the way the explicit
        // refspec forced it to. Creating a worktree for a branch such a clone was
        // deliberately set up not to see is the rarer case by far, and forcing
        // `+refs/heads/*:…` on every user to serve it would fetch refs those
        // clones exist to avoid.
        //
        // The guard is the SAME one the old first fetch carried, and keeping it is
        // not optional: when `origin/<branch>` is already on disk (a background
        // fetcher, a previous `new`, an `rm` that kept the tracking ref) the old
        // path took the tracking checkout below without touching the network at
        // all. Dropping it would turn that case from zero round trips into one —
        // and offline or on a flaky link, into a DNS/TCP timeout before producing
        // the identical worktree. Fewer round trips was the point; this keeps the
        // floor at zero and only collapses the 2 into 1.
        if do_fetch && !git::git_ok(&p.main_root, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{branch}")]) {
            ui.info("Fetching origin...");
            let _ = git::git(&p.main_root, &["fetch", "--quiet", "origin"]);
        }
        if git::git_ok(&p.main_root, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{branch}")]) {
            ui.info(&format!("Checking out remote branch origin/{branch} (tracking)."));
            if let Err(e) = git::git_status_captured(&p.main_root, &["worktree", "add", "--track", "-b", &branch, "--", &wt, &format!("origin/{branch}")]) {
                ui.error(&e);
                ui.error(&format!("Failed to add tracking worktree for origin/{branch} at {wt}."));
                return 1;
            }
        } else {
            let mut start = base.clone();
            if git::git_ok(&p.main_root, &["show-ref", "--verify", "--quiet", &format!("refs/remotes/origin/{base}")]) {
                start = format!("origin/{base}");
            }
            ui.info(&format!("Creating new branch '{branch}' off '{start}'."));
            if let Err(e) = git::git_status_captured(&p.main_root, &["worktree", "add", "-b", &branch, "--", &wt, &start]) {
                ui.error(&e);
                ui.error(&format!("Failed to create branch '{branch}' off '{start}' at {wt}."));
                return 1;
            }
        }
    }

    // Origin (lane-children §2): only a `new` that CREATED the worktree
    // records who started it, and it clears whatever a dead namesake left.
    if !already {
        record_origin(p, ui, &slug);
    }

    // Materialize the declared files and allocate the port slot here — after the
    // worktree exists, BEFORE install detection and therefore before `launch`
    // starts pane 1 (§8). The ordering is not optional: pane 1 runs the install
    // command, and `pnpm install` racing `.env` into existence is exactly the
    // silent-failure class this fixes. The same argument covers ports — the tmux
    // panes must be able to see `.worktree.env`, since the repo's dev script
    // treats its absence as "not a worktree" (§1.1). A failure is a loud guard
    // like the session one below: report, keep the worktree, propagate the rc —
    // never roll back.
    let mat_rc = match project_cfg {
        None => {
            // §9's passive nudge, and the ONLY thing a config-less repo gains
            // here. Detection runs solely on this branch, so §2.4's
            // byte-identical guarantee still holds for every repo that has
            // nothing to link.
            hint_init(p, ui);
            0
        }
        Some((cfg, findings)) => {
            report_findings(ui, &findings);
            let files = materialize_place(p, ui, &cfg, &wt, false);
            let ports = provision_place(p, ui, &cfg, &wt, &slug, false);
            // Same precedence as the `--all` loops: a hard failure outranks
            // findings, whichever of the two steps produced it.
            worse_rc(files, ports)
        }
    };

    // Owned planning (owned-planning.md §5): at full, the pointer and an empty
    // topic dir, plus `/.planning/` in info/exclude when git does not already
    // ignore it — the exclude write is what the brief's not-ignored warning
    // below becomes in owned mode, so it runs first. Show and off write
    // nothing here.
    if crate::planning::effective(&p.main_root).level == crate::planning::Level::Full {
        write_plan_pointer(p, ui, &wt, &slug);
    }
    // At every level: a `.planning/` with COMMITTED content shares a folder
    // with the brief (and, at full, with worktrees' pointer). Full is refused
    // there at adoption; this catches a commit that came later. A warning, not
    // a refusal, because the brief is written there at every level.
    if crate::planning::tracked_planning(&wt) {
        ui.warn("`.planning/` holds tracked files: planning (full) and the brief share a folder with committed content");
    }

    // The brief, once the worktree exists and its declared files are in place.
    // Written on a reused worktree too: a second `--brief` is a re-brief, and
    // the file says what the agent was last told. A failure here is loud and
    // fatal — a session launched on "read the brief" with no brief would sit
    // asking what to do, which is exactly the silent shape this exists to end.
    if let Some(text) = brief.as_deref() {
        if !put_brief(ui, &wt, text) {
            return 1;
        }
    }

    let install_cmd = if do_install && !already { detect_install_cmd(&wt) } else { String::new() };
    let mut ai_cmd = crate::config::resolve_ai_cmd(ai_flag.as_deref());
    let (allowed, resume_id) = if resume && !ai_cmd.is_empty() {
        resume_plan(p, &ai_cmd, &wt, &session)
    } else {
        (false, None)
    };
    let resume = resume && allowed;
    if resume {
        ai_cmd = resume_words(&ai_cmd, &wt, resume_id.as_deref());
    }

    if !do_tmux {
        ui.header("Done (no tmux)");
        ui.info(&format!("cd {wt}"));
        if !install_cmd.is_empty() {
            ui.info(&format!("then: {install_cmd}"));
        }
        return mat_rc;
    }
    // The worktree already exists at this point — a failed session is a partial
    // success the user MUST see (loud-guard). Propagate launch's rc so cmd_new
    // returns nonzero. (Fake shims always succeed → bats success path unchanged.)
    // Only `--spare` splits off pane 1, and that pane is where deps install
    // (launch's contract: an install_cmd only ever rides along WITH the spare
    // shell). Without it — the default — the detected command isn't lost
    // silently: it's echoed as a hint, same as the --no-tmux branch above, and
    // the hint names the flag for anyone who expected the old auto-install.
    if !spare_shell && !install_cmd.is_empty() {
        ui.info(&format!("then: {install_cmd}   (not run — `--spare` runs it in a second pane)"));
    }
    let pane1_install = if spare_shell { install_cmd.as_str() } else { "" };
    let mut ai = ai_launch_for(p, ui, &wt, &ai_cmd);
    (ai.model, ai.resume, ai.force) = (model, resume, force);
    ai.effort = effort;
    ai.resume_id = resume_id;
    let session = agent_session_name(&session, &ai.match_word);
    if brief.is_some() && !ai.cmd.is_empty() {
        ai.opener = Some(BRIEF_OPENER.to_string());
    } else if already {
        // A reused place without `--brief`: `open`'s rule, so the launch-anyway
        // after a refused `new --brief` carries the opener that `new` would
        // have passed (plan_opener's doc).
        plan_opener(p, ui, &wt, &slug, &session, &mut ai, false, resume);
    }
    let rc = launch(p, ui, &wt, &session, pane1_install, &ai, do_attach, spare_shell);
    if rc != 0 {
        rc
    } else {
        mat_rc
    }
}

fn detect_install_cmd(dir: &str) -> String {
    let has = |f: &str| Path::new(&format!("{dir}/{f}")).exists();
    if has("pnpm-lock.yaml") {
        "pnpm install".into()
    } else if has("bun.lockb") || has("bun.lock") {
        "bun install".into()
    } else if has("yarn.lock") {
        "yarn".into()
    } else if has("package-lock.json") || has("npm-shrinkwrap.json") {
        "npm install".into()
    } else {
        String::new()
    }
}

// ── switch ───────────────────────────────────────────────────────────────────
pub fn cmd_switch(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut force, mut do_fetch, mut yes) = (false, true, false);
    let mut pos: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--force" => force = true,
            "--no-fetch" => do_fetch = false,
            "-y" | "--yes" => yes = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => pos.push(s.to_string()),
        }
    }
    pos.extend(rest.iter().cloned());

    let phys = std::env::current_dir().ok().and_then(|d| std::fs::canonicalize(d).ok()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    let wt_root_slash = format!("{}/", p.wt_root_dir());
    let cwd_topic = phys.strip_prefix(&wt_root_slash).map(|rest| rest.split('/').next().unwrap_or("").to_string()).filter(|s| !s.is_empty());

    let (topic, branch, base);
    if pos.len() >= 2 && Path::new(&format!("{}/{}", p.wt_root_dir(), slugify(&pos[0]))).is_dir() {
        topic = slugify(&pos[0]);
        branch = pos[1].clone();
        base = pos.get(2).cloned();
        if pos.len() > 3 {
            ui.error("Too many args.");
            return 1;
        }
        if let Some(cwd) = &cwd_topic {
            if &topic != cwd && !yes {
                ui.warn(&format!("You're inside '{cwd}' but this targets worktree '{topic}' (branch '{branch}')."));
                if !ui.confirm(&format!("Switch '{topic}'? [y/N] ")) {
                    ui.info("Aborted.");
                    return 0;
                }
            }
        }
    } else {
        let t;
        if let Some(cwd) = &cwd_topic {
            t = cwd.clone();
            if pos.len() >= 2 {
                ui.warn(&format!("No worktree '{}' — treating args as <branch> <base> for '{t}' (from cwd).", pos[0]));
            }
        } else if pos.len() >= 2 {
            ui.error(&format!("No worktree '{}' under .worktrees/. See: worktrees ls", pos[0]));
            return 1;
        } else {
            ui.error("Not inside a worktree — name one: worktrees switch <worktree> <branch>");
            return 1;
        }
        topic = t;
        branch = pos.first().cloned().unwrap_or_default();
        base = pos.get(1).cloned();
        if pos.len() > 2 {
            ui.error("Too many args.");
            return 1;
        }
    }
    if branch.is_empty() {
        ui.error("switch needs a branch.  e.g. worktrees switch messaging feat/next");
        return 1;
    }
    let branch = strip_origin(&branch).to_string();
    let wt = format!("{}/{}", p.wt_root_dir(), topic);

    if !p.is_registered(&wt) {
        ui.error(&format!("'{topic}' exists but is not a registered worktree — refusing (a switch would hit the main checkout). Clean it up: worktrees rm {topic}"));
        return 1;
    }
    ui.header(&format!("Switching '{topic}' → '{branch}'"));
    match do_switch(p, ui, &wt, &branch, base.as_deref(), do_fetch, force) {
        Ok(()) => 0,
        Err(c) => c,
    }
}

// ── open ─────────────────────────────────────────────────────────────────────

/// What `open` was asked to do. The CLI's argv (`cmd_open`) and MCP's
/// `open_place` both arrive at `open_place`, so a re-brief follows one set of
/// rules whichever door it came through.
#[derive(Debug, Default, Clone)]
pub struct OpenRequest {
    /// A place's slug, or a branch some place holds.
    pub name: String,
    /// `--ai`: a provider word; `None` is the project's AI command.
    pub ai: Option<String>,
    pub model: Option<String>,
    /// `--effort`: the reasoning effort for this launch (Codex, Claude).
    pub effort: Option<String>,
    pub force: bool,
    pub resume: bool,
    pub attach: bool,
    /// `--spare`: a shell pane beside the agent, on a session this creates.
    pub spare: bool,
    /// A re-brief: the brief's TEXT (the CLI has already read `--brief
    /// <file>`). Written to `BRIEF_PATH`, and the launch opens on
    /// `BRIEF_OPENER` whether or not the harness has run in the place before.
    pub brief: Option<String>,
}

pub fn cmd_open(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    // Single pane by default; `--spare` opts into a spare shell as pane 1.
    // `--no-spare` (the old opt-out) stays accepted; the last one given wins.
    let mut req = OpenRequest { attach: true, ..Default::default() };
    // `--brief <file>`, or `-` for stdin: a FILE here, where `new --brief`
    // takes the text — a re-brief is usually a document already written.
    let mut brief_src: Option<String> = None;
    let mut expect = "";
    let (opts, rest) = crate::argv::split_options(args);
    let mut pos: Vec<&str> = Vec::new();
    for a in opts {
        if !expect.is_empty() {
            if a.starts_with('-') && !(expect == "brief" && a == "-") {
                ui.error(&format!("--{expect} needs a value (got '{a}')"));
                return 1;
            }
            match expect {
                "ai" => req.ai = Some(a.clone()),
                "brief" => brief_src = Some(a.clone()),
                "effort" => req.effort = Some(a.clone()),
                _ => req.model = Some(a.clone()),
            }
            expect = "";
            continue;
        }
        match a.as_str() {
            "--no-attach" => req.attach = false,
            "--spare" => req.spare = true,
            "--no-spare" => req.spare = false,
            "-r" | "--resume" => req.resume = true,
            "--force" => req.force = true,
            "--ai" => expect = "ai",
            s if s.starts_with("--ai=") => req.ai = Some(s["--ai=".len()..].to_string()),
            "--model" => expect = "model",
            s if s.starts_with("--model=") => req.model = Some(s["--model=".len()..].to_string()),
            "--effort" => expect = "effort",
            s if s.starts_with("--effort=") => req.effort = Some(s["--effort=".len()..].to_string()),
            "--brief" | "--brief-file" => expect = "brief",
            s if s.starts_with("--brief=") => brief_src = Some(s["--brief=".len()..].to_string()),
            s if s.starts_with("--brief-file=") => brief_src = Some(s["--brief-file=".len()..].to_string()),
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => pos.push(s),
        }
    }
    if !expect.is_empty() {
        ui.error(&format!("--{expect} needs a value"));
        return 1;
    }
    pos.extend(rest.iter().map(String::as_str));
    for s in pos {
        if req.name.is_empty() {
            req.name = s.to_string();
        } else {
            ui.error(&format!("Too many args: {s}"));
            return 1;
        }
    }
    if let Some(src) = brief_src {
        match read_brief_source(&src) {
            Ok(text) => req.brief = Some(text),
            Err(e) => {
                ui.error(&e);
                return 1;
            }
        }
    }
    open_place(p, ui, &req)
}

/// `new --brief <text>` given what is really a file's path: one line, no
/// newline, naming an existing regular file. A real brief is never exactly a
/// path, and saving the path as the brief starts the agent on nothing
/// (2026-12-06, three lanes). The words say which flag reads a file.
fn brief_text_is_a_path(text: &str) -> Option<String> {
    let t = brief_names_a_file(text)?;
    Some(format!("--brief takes the brief's text; {t} is a file: use --brief-file {t}"))
}

/// The path a brief's text is, when it is only that: one line, no newline,
/// naming an existing regular file. The CLI and MCP each say it in their own
/// words, because only the CLI has `--brief-file`.
pub fn brief_names_a_file(text: &str) -> Option<&str> {
    let t = text.trim();
    (!t.is_empty() && !t.contains('\n') && Path::new(t).is_file()).then_some(t)
}

/// `open --brief <src>` and `new --brief-file <src>`: the file's text, or
/// stdin's for `-`.
fn read_brief_source(src: &str) -> Result<String, String> {
    use std::io::Read;
    if src == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text).map_err(|e| format!("could not read the brief from stdin: {e}"))?;
        return Ok(text);
    }
    std::fs::read_to_string(src).map_err(|e| format!("could not read the brief {src}: {e}"))
}

/// Why a re-brief cannot reach a NEW session of the agent, or `None`. Asked
/// before the brief is written, so a refusal leaves the file saying what the
/// agent there was last told.
///
/// A live session is refused rather than typed into. Claude, the usual
/// harness, is never typed into by design (`send` hands back its session name
/// for Claude's own messaging), a running agent is mid-way through the OLD
/// task, and replacing it would end that agent — which `close` asks for in
/// its own words. So: close it, or message it; this does neither for you.
fn rebrief_refusal(p: &Project, slug: &str, wt: &str, canonical: &str, ai_cmd: &str, resume: bool, text: &str) -> Option<String> {
    if text.trim().is_empty() {
        return Some("the brief is empty — say what the agent is to do".into());
    }
    if resume {
        return Some(
            "--brief starts the agent fresh on the brief; it does not combine with --resume, which \
             continues the conversation the old brief started"
                .into(),
        );
    }
    let Some(adapter) = crate::harness::for_cmd(ai_cmd).filter(|_| !ai_cmd.is_empty()) else {
        return Some(format!(
            "--brief needs an agent that can be told to read it ({}); the AI command here is `{ai_cmd}`",
            crate::provider::choices()
        ));
    };
    let word = adapter.provider().match_word;
    if let Some(why) = name_taken(p, slug, wt, &agent_session_name(canonical, word), word) {
        return Some(why);
    }
    let live = session_to_reuse(p, wt, &agent_session_name(canonical, word), word)?;
    Some(format!(
        "tmux session '{live}' is already running in '{slug}', and --brief starts a NEW session on the brief — \
         it never types into a live one, so nothing was written. Close it first (`worktrees close {slug}`, \
         which ends its agent) and run this again, or give the running agent the new work as a message"
    ))
}

/// Enter a place: write the brief when re-briefing, launch or reuse its
/// session, attach when asked. The body of `worktrees open` and of MCP's
/// `open_place`.
pub fn open_place(p: &Project, ui: &mut dyn Ui, req: &OpenRequest) -> i32 {
    let name = req.name.as_str();
    if name.is_empty() {
        ui.error("open needs a worktree (slug or branch). See: worktrees ls");
        return 1;
    }
    if !tmux::have_tmux() {
        ui.error("tmux not found");
        return 1;
    }
    let mut slug = slugify(name);
    let mut wt = format!("{}/{}", p.wt_root_dir(), slug);
    if !Path::new(&wt).is_dir() {
        match p.wt_for_branch(strip_origin(name)) {
            Some(holder) => {
                slug = basename(&holder);
                wt = holder;
                ui.info(&format!("Branch '{name}' lives in worktree '{slug}' — opening that."));
            }
            None => {
                ui.error(&format!("No worktree '{slug}' under .worktrees/.  Create it: worktrees new {name}"));
                return 1;
            }
        }
    }
    let session = p.session_name(&slug);
    let mut ai_cmd = crate::config::resolve_ai_cmd(req.ai.as_deref());
    if let Err(e) = check_model(req.model.as_deref(), &ai_cmd) {
        ui.error(&e);
        return 1;
    }
    if let Err(e) = check_effort(req.effort.as_deref(), req.model.as_deref(), &ai_cmd) {
        ui.error(&e);
        return 1;
    }
    if let Some(text) = req.brief.as_deref() {
        if let Some(why) = rebrief_refusal(p, &slug, &wt, &session, &ai_cmd, req.resume, text) {
            ui.error(&why);
            return 1;
        }
        if !put_brief(ui, &wt, text) {
            return 1;
        }
    }
    let (allowed, resume_id) = if req.resume && !ai_cmd.is_empty() {
        resume_plan(p, &ai_cmd, &wt, &session)
    } else {
        (false, None)
    };
    let resume = req.resume && allowed;
    if resume {
        ai_cmd = resume_words(&ai_cmd, &wt, resume_id.as_deref());
    }
    let mut ai = ai_launch_for(p, ui, &wt, &ai_cmd);
    (ai.model, ai.resume, ai.force) = (req.model.clone(), resume, req.force);
    ai.effort = req.effort.clone();
    ai.resume_id = resume_id;
    let session = agent_session_name(&session, &ai.match_word);
    // Without `--brief`: `new --brief` whose launch was REFUSED (pi's model
    // host down, a spent Claude/Codex window) wrote the brief and started
    // nothing; the launch-anyway that follows is this `open`, and its first
    // fresh launch of such a harness gets the opener `new` would have passed.
    // Where the harness HAS run, the opener is not re-sent — and that is said,
    // because a brief rewritten in place reads as the plan on every surface
    // while the agent starts blank (four lanes, one idle hour).
    plan_opener(p, ui, &wt, &slug, &session, &mut ai, req.brief.is_some(), resume);
    launch(p, ui, &wt, &session, "", &ai, req.attach, req.spare)
}

/// [`opener_plan`] for a launch into an EXISTING place, applied to `ai`: the
/// opener set, or the re-brief warning said. `open` calls it, and so does a
/// `new` that reuses a place without `--brief` — which is how the MCP
/// `create_worktree` retry after a refused launch arrives, the retry its own
/// refusal prescribes. That `new` passed the opener only with `--brief`, so
/// the forced retry started Claude blank on a brief it had just written
/// (2026-11-05, `feat-chat-full-reply`).
#[allow(clippy::too_many_arguments)]
fn plan_opener(
    p: &Project,
    ui: &mut dyn Ui,
    wt: &str,
    slug: &str,
    session: &str,
    ai: &mut crate::profile::AiLaunch,
    rebrief: bool,
    resume: bool,
) {
    let adapter = crate::harness::by_word(&ai.match_word);
    let plan = opener_plan(
        rebrief,
        resume,
        adapter.is_some() && !ai.cmd.is_empty(),
        Path::new(wt).join(BRIEF_PATH).is_file(),
        || session_to_reuse(p, wt, session, &ai.match_word).is_some(),
        || adapter.is_some_and(|a| a.never_launched(p, slug)),
    );
    match plan {
        OpenerPlan::Send => ai.opener = Some(BRIEF_OPENER.to_string()),
        OpenerPlan::Warn => ui.warn(&format!(
            "this place has a brief ({BRIEF_PATH}), but {} has run here before, {BRIEF_SKIPPED} — to re-brief it: \
             `worktrees close {slug}`, then `worktrees open {slug} --brief <file>`",
            adapter.map_or("the agent", |a| a.provider().id)
        )),
        OpenerPlan::Skip => {}
    }
}

/// `--effort` is data for a harness that takes one per launch (Codex's `-c`,
/// Claude's `--effort`); the word's shape is checked here, and Codex's
/// `prepare` checks it against the model's own levels.
fn check_effort(effort: Option<&str>, model: Option<&str>, ai_cmd: &str) -> Result<(), String> {
    let Some(e) = effort else { return Ok(()) };
    if e.is_empty() || e.len() > 20 || !e.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("--effort must be one word of letters and digits".into());
    }
    match crate::harness::for_cmd(ai_cmd).map(|a| a.provider().id) {
        Some("codex") => {
            let cat = crate::codexmodels::catalog();
            let slug = match model {
                Some(m) => crate::codexmodels::resolve(m, &cat).map(|r| r.slug)?,
                None => crate::codex::configured_model().unwrap_or_default(),
            };
            crate::codexmodels::check_effort(&slug, e, &cat)
        }
        Some("claude") if crate::harness::CLAUDE_EFFORTS.contains(&e) => Ok(()),
        Some("claude") => Err(format!("Claude's effort levels are {}; not '{e}'", crate::harness::CLAUDE_EFFORTS.join(", "))),
        _ => Err(format!("--effort needs Codex or Claude; the AI command here is `{ai_cmd}`")),
    }
}

/// `--model` is data for a harness's `model_arg`: it must pass
/// `choice::validate_model`, and it needs a harness that takes one.
fn check_model(model: Option<&str>, ai_cmd: &str) -> Result<(), String> {
    let Some(m) = model else { return Ok(()) };
    crate::choice::validate_model(m)?;
    match crate::harness::for_cmd(ai_cmd).filter(|_| !ai_cmd.is_empty()) {
        // Codex's own list decides, before anything is created: a word it does
        // not offer is refused here, naming the ones it does.
        Some(a) if a.provider().id == "codex" => {
            crate::codexmodels::resolve(m, &crate::codexmodels::catalog()).map(|_| ())
        }
        Some(a) if a.provider().model_arg.is_some() => Ok(()),
        _ => Err(format!("--model needs an agent that takes one ({}); the AI command here is `{ai_cmd}`", crate::provider::choices())),
    }
}

// ── close ────────────────────────────────────────────────────────────────────
/// End a place's tmux session; the worktree, branch, and declared state all
/// stay. The inverse of `open` — the place goes dormant, ready to re-enter.
pub fn cmd_close(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let mut names: Vec<String> = Vec::new();
    let mut yes = false;
    let mut kill_leftovers = false;
    let mut provider: Option<String> = None;
    let mut want_provider = false;
    let mut expect: Option<String> = None;
    let mut want_val = false;
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        if want_provider {
            if crate::provider::by_id(a).is_none() { ui.error(&format!("--ai must be {}", crate::provider::choices())); return 1; }
            provider = Some(a.clone());
            want_provider = false;
            continue;
        }
        if want_val {
            if a.starts_with('-') {
                ui.error(&format!("--session needs a value (got '{a}')"));
                return 1;
            }
            expect = Some(a.clone());
            want_val = false;
            continue;
        }
        match a.as_str() {
            // Same convention as `rm`: `CaptureUi::confirm` always answers no, so
            // a programmatic caller (the app, a script) that means it passes `-y`
            // rather than being silently skipped.
            "-y" | "--yes" => yes = true,
            "--kill-leftovers" => kill_leftovers = true,
            // The session the caller was SHOWN when it collected the user's word.
            // See close_one: consent is bound to this name, not to whatever is
            // live by the time the answer comes back.
            "--session" => want_val = true,
            "--ai" => want_provider = true,
            s if s.starts_with("--ai=") => provider = Some(s["--ai=".len()..].to_string()),
            s if s.starts_with("--session=") => expect = Some(s["--session=".len()..].to_string()),
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    if want_provider {
        ui.error("--ai needs a value");
        return 1;
    }
    if provider.as_deref().is_some_and(|v| crate::provider::by_id(v).is_none()) {
        ui.error(&format!("--ai must be {}", crate::provider::choices()));
        return 1;
    }
    if want_val {
        ui.error("--session needs a value");
        return 1;
    }
    if names.is_empty() {
        ui.error("close needs a worktree (slug or branch), or 'main'. See: worktrees ls");
        return 1;
    }
    // One name per session name: `--session` answers for ONE place, and spreading
    // it over several would mean the same consent standing in for sessions the
    // user never saw — the exact thing it exists to prevent.
    if expect.is_some() && names.len() > 1 {
        ui.error("--session answers for ONE worktree — pass a single name.");
        return 1;
    }
    if !tmux::have_tmux() {
        ui.error("tmux not found");
        return 1;
    }
    let mut rc = 0;
    for n in &names {
        if let Some(selected) = provider.as_deref().and_then(crate::provider::by_id) {
            let slug = if n == "main" || n == "(main)" { "(main)".to_string() } else { slugify(n) };
            let canonical = p.session_name(&slug);
            let session = agent_session_name(&canonical, selected.match_word);
            // Claude's canonical path retains adoption and confirmation handling.
            if !selected.canonical_default || session != canonical {
                let ours = tmux::PaneList::fetch_unnamed().is_some_and(|pl| p.owns_session(&slug, &session, &pl));
                if ours {
                    if expect.as_deref().is_some_and(|e| e != session) {
                        ui.error(&format!("{} session changed since confirmation; nothing was closed.", selected.label));
                        rc = worse_rc(rc, 1);
                    } else {
                        tmux::kill_session(&session);
                        ui.info(&format!("closed {} tmux {session}", selected.label));
                    }
                } else { ui.info(&format!("no live {} session for '{slug}'", selected.label)); }
                continue;
            }
        }
        // A hard failure OUTRANKS a needs-confirmation stop: across several
        // names the caller must see "something broke" (1) rather than "ask the
        // user" (EXIT_NEEDS_CONFIRM), which is the code every existing caller
        // already understands. `worse_rc` is that ranking, written down once.
        match close_one(p, ui, n, yes, expect.as_deref()) {
            Err(code) => rc = worse_rc(rc, code),
            Ok(closed) => {
                if provider.is_none() {
                    for (provider, session) in own_sidecars(p, &closed.slug) {
                        tmux::kill_session(&session);
                        ui.info(&format!("closed {} tmux {session}", provider.label));
                    }
                }
                // After EVERY session of the place is gone, not just the first:
                // a process under a sidecar's still-live pane is protected.
                if let Some(before) = closed.before {
                    leftovers_after(p, ui, &closed.slug, &before, kill_leftovers);
                }
            }
        }
    }
    rc
}

/// The session a `close` would act on for `slug`: the canonical name when it is
/// live, else whatever session was ADOPTED by pane cwd, else `None` (dormant).
/// Public because the app has to NAME that session in its own confirmation UI,
/// and digging the name back out of `cmd_close`'s prose would put an English
/// sentence on the wire between core and the frontend.
pub fn place_session(p: &Project, slug: &str) -> Option<String> {
    live_session(p, slug, &p.place_dir(slug), None)
}

/// One live tmux session of a place, as `live_places` lists it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LiveSession {
    pub slug: String,
    pub session: String,
    /// The harness running in it (`claude`, `codex`, …), by `PaneList::
    /// agents_in`'s rule; `None` when nothing but a shell is.
    pub agent: Option<&'static str>,
}

/// Every live session of `p`'s places: each place's own (`live_session`, so
/// one adopted by pane cwd counts) and its provider sidecars, with the agent
/// each one runs. Removing the project leaves these running with nothing
/// registered to show them, so `remove_project` and `projects rm` name them
/// before the entry goes. Empty without tmux.
pub fn live_places(p: &Project) -> Vec<LiveSession> {
    let Some(panes) = tmux::PaneList::fetch() else { return Vec::new() };
    let places: Vec<(String, String)> = p.place_index().into_iter().map(|r| (r.slug, r.path)).collect();
    live_places_in(p, &places, &panes, &crate::project::adopt_ai_word())
}

/// `live_places` over a snapshot `panes`, for `(slug, dir)` places. PURE.
pub fn live_places_in(p: &Project, places: &[(String, String)], panes: &tmux::PaneList, ai_word: &str) -> Vec<LiveSession> {
    let mut out = Vec::new();
    for (slug, dir) in places {
        let canonical = p.session_name(slug);
        let exclude = (slug == "(main)").then_some(p.wt_root_dir());
        let agents = panes.agents_in(dir, exclude);
        let panes = &*panes.for_place(&canonical, dir, exclude);
        let mut names: Vec<String> = p.live_session_in(slug, dir, panes, ai_word).into_iter().collect();
        for sidecar in crate::provider::PROVIDERS.iter().map(|pr| pr.sidecar_name(&canonical)) {
            if panes.has_session(&sidecar) && !names.contains(&sidecar) {
                names.push(sidecar);
            }
        }
        for session in names {
            let agent = agents.iter().find(|(s, _)| *s == session).map(|(_, id)| *id);
            out.push(LiveSession { slug: slug.clone(), session, agent });
        }
    }
    out
}

/// Close what `live_places` listed, place by place, through `close`'s own
/// path: `-y` bound to the session that was SHOWN (`--session`), so a place
/// whose session changed since is asked about again rather than killed, and
/// its sidecars go with it as they do on any `close`. Returns `close`'s
/// worst exit code.
pub fn close_live_places(p: &Project, ui: &mut dyn Ui, live: &[LiveSession]) -> i32 {
    let mut rc = 0;
    let mut slugs: Vec<&str> = live.iter().map(|s| s.slug.as_str()).collect();
    slugs.dedup();
    for slug in slugs {
        let mut args = vec!["-y".to_string()];
        // The place's own session, when one was listed: the first row for the
        // slug, since `live_places_in` lists it before any sidecar.
        if let Some(own) = live.iter().find(|s| s.slug == slug && !crate::provider::is_sidecar(&s.session)) {
            args.extend(["--session".to_string(), own.session.clone()]);
        }
        args.extend(["--".to_string(), slug.to_string()]);
        rc = worse_rc(rc, cmd_close(p, ui, &args));
    }
    rc
}

/// `expect` is the session the CALLER already showed the user — the arm label in
/// the app, and the only session its click consented to kill. It is checked
/// against what resolves HERE, because those are two different moments: the app's
/// confirm is a round-trip (and its ctx-menu arm can sit open), so between the
/// question and the answer the named session can exit and another one can adopt
/// the place by pane cwd. Without the binding, `-y` would kill whatever is live
/// at execution time under a consent collected for something else.
/// What `close_one` did, for `cmd_close` to finish: the slug it resolved, and
/// the place's pre-kill process tree when the place was closed (or found
/// already closed) rather than skipped.
struct Closed {
    slug: String,
    before: Option<crate::leftovers::Before>,
}

/// Name what the place at `slug` left running now that its sessions are
/// gone (`leftovers`), and stop exactly those when asked (`--kill-leftovers`).
/// Name what the place left running; with `kill`, stop the pane-traced part
/// of it (`leftovers` module doc). The remedy printed is `kill <pids>`, never
/// a rerun: the session is gone by then, and with it the trace that made a
/// daemon the place's.
fn leftovers_after(p: &Project, ui: &mut dyn Ui, slug: &str, before: &crate::leftovers::Before, kill: bool) {
    let dir = p.place_dir(slug);
    let found = crate::leftovers::find(before, Path::new(&dir), p.place_exclude(slug).map(Path::new));
    crate::leftovers::report(ui, &format!("'{slug}'"), &found, kill);
    if kill {
        crate::leftovers::stop_and_say(ui, &found);
    }
}

fn close_one(p: &Project, ui: &mut dyn Ui, name: &str, yes: bool, expect: Option<&str>) -> Result<Closed, i32> {
    let s = slugify(name);
    if name != "(main)" && (s.is_empty() || s == "." || s == "..") {
        ui.error(&format!("Invalid worktree name '{name}'."));
        return Err(1);
    }
    // Resolve like `open`/`rm`: the slug DIR wins first, so a worktree literally
    // named "main" is closed by name (parity with open/rm). `(main)` — the slug
    // the app passes — always means the main checkout; bare `main` is a CLI
    // convenience that falls through to the checkout only when no worktree
    // shadows it. Then the branch's holder worktree, like `open`.
    let slug = if name == "(main)" {
        "(main)".to_string()
    } else if Path::new(&format!("{}/{}", p.wt_root_dir(), s)).is_dir() {
        s
    } else if name == "main" {
        "(main)".to_string()
    } else if let Some(holder) = p.wt_for_branch(strip_origin(name)) {
        let holder_slug = basename(&holder);
        ui.info(&format!("Branch '{name}' lives in worktree '{holder_slug}' — closing that."));
        holder_slug
    } else {
        ui.error(&format!("No worktree '{s}' under .worktrees/. See: worktrees ls"));
        return Err(1);
    };
    let canonical = p.session_name(&slug);
    // `open` ADOPTS any session with a pane cwd'd in the place (tmux::
    // worktree_session_excluding), so close must be its inverse or an adopted
    // session — including one left under a PREVIOUS prefix (§5) — becomes
    // unclosable. Unlike before, `(main)` adopts too: it is a place whose
    // canonical name a prefix change moves like any other.
    let dir = p.place_dir(&slug);
    let Some(session) = live_session(p, &slug, &dir, None) else {
        // No AI session, but the dock may still hold scratch shells for this
        // place (canonical-named) — sweep them so `close` leaves nothing behind.
        tmux::kill_shell_sidecars(&canonical, &dir, p.place_exclude(&slug));
        // A provider's sidecar session (`…~agent~codex`) is closed by the sweep
        // in `cmd_close`, right after this: saying "nothing to close" first
        // contradicted the "closed …" line that followed it (2026-12-06).
        if own_sidecars(p, &slug).is_empty() {
            ui.info(&format!("no live session for '{slug}' ({canonical}) — nothing to close."));
        }
        return Ok(Closed { slug, before: Some(crate::leftovers::Before::default()) });
    };
    // The consent is bound to a NAME. If what is living here now is not the
    // session the caller named in its own prompt, nothing dies: the answer was
    // about a session that is gone, and killing the newcomer would take a whole
    // session nobody was ever asked about. The caller gets a FRESH
    // needs-confirmation (not a failure, not a silent no-op) so it can re-ask
    // naming what is actually there.
    if let Some(want) = expect.filter(|w| *w != session) {
        ui.warn(&format!(
            "{} is no longer the session in {} — {} is.",
            fmt::yellow(want),
            fmt::cyan(&dir),
            fmt::yellow(&session)
        ));
        ui.warn(&format!(
            "Nothing was killed: you confirmed {want}, not {session}. Confirm again to kill {session}."
        ));
        return Err(crate::diag::EXIT_NEEDS_CONFIRM);
    }
    // An ADOPTED session is one this tool did not name, found only by pane cwd —
    // so it may just as well be a personal session with ONE pane cwd'd here (or
    // in a nested unrelated repo under this dir), and `kill-session` takes the
    // WHOLE session with every window in it. `rm` resolves and names the session
    // before its prompt for exactly this reason; `close` was the odd one out and
    // killed first, printing "closed adopted tmux X" afterwards.
    //
    // A CANONICAL-name close still asks nothing: `live_session` has already put
    // aside a session of that name that lives elsewhere (another repo's).
    //
    // `-y` ALONE still skips this entirely — `worktrees close -y feat-x` is a
    // person (or a script) saying "don't ask" in the same breath as the command,
    // with no gap between the intent and the kill for the world to change in.
    // The gap is what `--session` closes, and it is the app — whose consent
    // travels back over a round-trip — that must pass one.
    if session != canonical && !yes {
        ui.warn(&format!(
            "tmux {} was not opened under this repo's name ({}) — it was adopted because a pane is cwd'd in {}.",
            fmt::yellow(&session),
            fmt::cyan(&canonical),
            fmt::cyan(&dir)
        ));
        ui.plain("Closing it kills the WHOLE session — every window and pane in it, not just that one.");
        // A Ui that cannot ask has not said no — nobody was asked. Reporting the
        // decline as success is what made the app's Close button a no-op: it got
        // "Skipped … left running" and exit 0, and showed neither. The caller
        // gets a code it can act on, and re-runs with `-y` once it has the word.
        if !ui.can_confirm() {
            ui.warn(&format!("Skipped {slug} — {session} left running; confirm to kill it."));
            return Err(crate::diag::EXIT_NEEDS_CONFIRM);
        }
        if !ui.confirm(&format!("Kill {session}? [y/N] ")) {
            ui.info(&format!("Skipped {slug} — {session} left running."));
            return Ok(Closed { slug, before: None });
        }
    }
    // Snapshot what the place's panes run BEFORE anything dies: afterwards a
    // daemon that outlived its shell no longer says where it came from.
    let mut ending = vec![session.clone()];
    ending.extend(own_sidecars(p, &slug).into_iter().map(|(_, s)| s));
    let before = crate::leftovers::Before::of_sessions(&ending);
    tmux::kill_session(&session);
    tmux::kill_shell_sidecars(&canonical, &dir, p.place_exclude(&slug)); // the dock's scratch shells die with the place
    match (session == canonical, slug.as_str()) {
        (true, "(main)") => ui.info(&format!("closed tmux {session} — checkout untouched.")),
        (true, _) => {
            ui.info(&format!("closed tmux {session} — worktree kept. Reopen: worktrees open {slug}"))
        }
        (false, "(main)") => ui.info(&format!(
            "closed adopted tmux {session} (session living in the main checkout) — checkout untouched."
        )),
        (false, _) => ui.info(&format!(
            "closed adopted tmux {session} (session living in '{slug}') — worktree kept."
        )),
    }
    Ok(Closed { slug, before: Some(before) })
}

// ── rm ───────────────────────────────────────────────────────────────────────
pub fn cmd_rm(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut del_branch, mut force, mut yes) = (false, false, false);
    let mut kill_leftovers = false;
    let mut names: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--branch" => del_branch = true,
            "--force" => force = true,
            "-y" | "--yes" => yes = true,
            "--kill-leftovers" => kill_leftovers = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    if names.is_empty() {
        ui.error("rm needs a worktree name (slug or branch). See: worktrees ls");
        return 1;
    }
    let mut rc = 0;
    for n in &names {
        ui.header(&format!("Removing {n}"));
        if remove_one(p, ui, n, del_branch, force, yes, kill_leftovers).is_err() {
            rc = 1;
        }
    }
    rc
}

fn remove_one(p: &Project, ui: &mut dyn Ui, name: &str, del_branch: bool, force: bool, yes: bool, kill_leftovers: bool) -> Result<(), i32> {
    let slug = slugify(name);
    let path = format!("{}/{}", p.wt_root_dir(), slug);
    if slug.is_empty() || slug == "." || slug == ".." {
        ui.error(&format!("Invalid worktree name '{name}'."));
        return Err(1);
    }
    let here = Path::new(&path).is_dir();
    // Deleted by hand, git still has it, and its branch in use with it.
    let gone_by_hand = !here && std::fs::symlink_metadata(&path).is_err();
    if !here && !gone_by_hand {
        ui.error(&format!("No worktree '{slug}' under .worktrees/ (looked for {path})"));
        return Err(1);
    }
    // One listing answers all of it. One git could not give is no reason to
    // take the place for a stale folder, which goes with nothing asked.
    let reg = match Registered::at(p, &path) {
        Ok(r) => r,
        Err(e) => {
            ui.error(&format!("git could not list this project's worktrees, so nothing was removed: {e}"));
            return Err(1);
        }
    };
    if gone_by_hand {
        let Some(r) = &reg else {
            ui.error(&format!("No worktree '{slug}' under .worktrees/ (looked for {path})"));
            return Err(1);
        };
        if let Some(now) = r.moved_to(p) {
            refuse_moved(p, ui, &slug, &now, "removed");
            return Err(1);
        }
        ui.info(&format!("the folder of '{slug}' is gone already; git still has the worktree registered"));
    }
    // As git spells it: `rm Feat-X` finds `feat-x` on a disk that ignores case.
    let (slug, path) = match &reg {
        Some(r) if r.path != path => (basename(&r.path), r.path.clone()),
        _ => (slug, path),
    };
    let phys = std::env::current_dir().ok().and_then(|d| std::fs::canonicalize(d).ok()).map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    if phys == path || phys.starts_with(&format!("{path}/")) {
        ui.error(&format!("You're inside {slug} — cd elsewhere first."));
        return Err(1);
    }

    let mut branch = reg.as_ref().and_then(|r| r.branch.clone()).unwrap_or_default();
    // `None`: its changes cannot be read, which is not that it has none. Only
    // a good link is asked: a git in the place would else answer for the
    // project around it.
    let dirty = match &reg {
        Some(_) if gone_by_hand => Some(String::new()),
        Some(r) if r.link == Link::Good => git::git_out(&path, &["status", "--porcelain"]),
        Some(_) => None,
        None => {
            ui.warn(&format!("'{slug}' is not a registered worktree (stale dir)."));
            crate::unheld::changes_in_stray(&path)
        }
    };
    let alone = reg.as_ref().map(|r| Alone::of(p, r)).filter(|a| !a.none());
    // git deletes a submodule's repository with the place, and the place's own
    // status says nothing of what only that one has.
    let sub = match &reg {
        Some(r) if gone_by_hand => r.admin.as_deref().and_then(crate::autoclean::modules_loss),
        Some(r) if r.link == Link::Good => crate::autoclean::submodule_loss(&path),
        _ => None,
    };
    // Resolved BEFORE the prompt, not at kill time: the prompt names what will
    // actually die, and after a prefix change (§5) that is not always the
    // canonical name. Falls back to the canonical name for display when nothing
    // is running, which is what the line meant all along.
    let live = live_session(p, &slug, &path, None);
    let session = live.clone().unwrap_or_else(|| p.session_name(&slug));

    // Lane-children §7: the lanes that hang from this place move up one
    // level when it goes. Said before the prompt, written after the removal.
    let handoff = handoff_plan(p, &slug);
    // All of it is said at once: one `--force` lets all of it go.
    if !force {
        match &dirty {
            Some(d) if d.is_empty() => {}
            Some(d) => {
                ui.warn(&format!("Worktree '{slug}' has uncommitted changes:"));
                ui.plain(&indent(d));
                ui.error("Refusing to remove. Commit/stash, or pass --force.");
            }
            None => {
                match &reg {
                    Some(r) => say_unread(p, ui, &slug, r),
                    None => ui.warn(&format!("'{slug}' has a .git of its own, and git cannot say what is in it.")),
                }
                ui.error("Refusing to remove. Look at it first, or pass --force to remove it anyway.");
            }
        }
        if let (Some(a), Some(why)) = (&alone, alone.as_ref().and_then(|a| crate::unheld::would_lose(a.count))) {
            refuse_unheld(p, ui, &slug, a, &why, "remove", "lose them");
        }
        if let Some(why) = &sub {
            refuse_submodule(ui, &slug, why);
        }
        if alone.is_some() || sub.is_some() || dirty.as_ref().is_none_or(|d| !d.is_empty()) {
            ui.force_would();
            return Err(1);
        }
    }
    // git stops at a lock, and would only once the sessions are closed.
    if reg.as_ref().is_some_and(Registered::locked) {
        ui.error(&format!("'{slug}' is locked (git worktree lock) — nothing was closed or removed. Unlock it first: git -C {} worktree unlock {}", crate::profile::shell_quote(&p.main_root), crate::profile::shell_quote(&path)));
        return Err(1);
    }

    if !yes {
        let branch_part = if del_branch && !branch.is_empty() {
            format!(" · branch {}", fmt::yellow(&branch))
        } else {
            String::new()
        };
        ui.plain(&format!("Remove {} → tmux {} · worktree dir{branch_part}", fmt::cyan(&slug), fmt::yellow(&session)));
        if let Some(line) = handoff_sentence(&handoff) {
            ui.plain(&line);
        }
        match alone.as_ref().map(|a| a.count) {
            Some(Some(n)) => ui.plain(&format!("{n} commit{} that nothing else has would go with it.", if n == 1 { "" } else { "s" })),
            Some(None) => ui.plain("git could not say whether commits that nothing else has would go with it."),
            None => {}
        }
        if let Some(why) = &sub {
            ui.plain(&format!("What only its submodule has would go with it: {why}."));
        }
        if !ui.confirm("Proceed? [y/N] ") {
            ui.info(&format!("Skipped {slug}."));
            return Ok(());
        }
    }

    // §8: the compose stack comes down HERE — after the confirmation, before the
    // session dies. Anything after the `worktree remove` below is too late: the
    // directory (and the compose file, and `.worktree.env` naming the project)
    // is gone, and the containers are orphaned under a name nothing records.
    if here {
        compose_down(p, ui, &slug, &path);
    }

    // The pre-kill process tree, for the leftover report (see `close_one`).
    let sidecars = own_sidecars(p, &slug);
    let ending: Vec<String> = live.iter().cloned().chain(sidecars.iter().map(|(_, s)| s.clone())).collect();
    let before = crate::leftovers::Before::of_sessions(&ending);
    if let Some(session) = &live {
        tmux::kill_session(session);
        ui.info(&format!("killed tmux {session}"));
    }
    for (_, session) in sidecars {
        tmux::kill_session(&session);
        ui.info(&format!("killed tmux {session}"));
    }
    tmux::kill_shell_sidecars(&session, &path, None); // dock shells die with the worktree (past the refusal guards)
    // Read while the tree still exists: a cwd inside a deleted directory
    // names nothing.
    leftovers_after(p, ui, &slug, &before, kill_leftovers);
    let (gone, said) = match &reg {
        Some(r) => (r.remove(p), format!("removed worktree {slug}")),
        None => (std::fs::remove_dir_all(&path).map_err(|e| e.to_string()), format!("deleted stale dir {slug}")),
    };
    if let Err(e) = gone {
        ui.error(&format!("'{slug}' was not removed; its session is closed: {e}"));
        return Err(1);
    }
    ui.info(&said);
    apply_handoff(p, ui, &slug, &handoff);
    if let Some(a) = &alone {
        say_gone(p, ui, &slug, a);
    }

    if del_branch && !branch.is_empty() {
        let flag = if force { "-D" } else { "-d" };
        if git::git(&p.main_root, &["branch", flag, &branch]).map(|o| o.status.success()).unwrap_or(false) {
            ui.info(&format!("deleted branch {branch}"));
        } else {
            ui.warn(&format!("branch '{branch}' not deleted (unmerged? use --force to force)"));
        }
    } else if !branch.is_empty() {
        ui.info(&format!("kept branch {branch} (use --branch to delete)"));
    }
    let _ = &mut branch;
    Ok(())
}

/// Say that a place has commits nothing else has, and the way to keep them:
/// the refusal every removal and `switch` gives. `why` is a sentence of its
/// own; `lose` what `--force` would do, empty where there is none.
fn refuse_unheld(p: &Project, ui: &mut dyn Ui, slug: &str, alone: &Alone, why: &str, act: &str, lose: &str) {
    ui.warn(&format!("'{slug}': {why}."));
    if let Some(b) = &alone.rebasing {
        ui.plain(&format!("It is in the middle of a rebase of '{b}'."));
    }
    if alone.count.is_some() {
        for c in alone.keep_by(p) {
            ui.plain(&format!("To keep them: {c}"));
        }
        let or = if lose.is_empty() { String::new() } else { format!(", or pass --force to {lose}") };
        ui.error(&format!("Refusing to {act}. Put them on a branch{}{or}.", if lose.is_empty() { " first" } else { "" }));
    } else {
        let or = if lose.is_empty() { String::new() } else { format!(", or pass --force to {act} anyway") };
        ui.error(&format!("Refusing to {act}. Look at the place first{or}."));
    }
}

/// Say that the place's folder is at `now`: git has it at the old path until
/// it is told, and `now` works by that registration.
fn refuse_moved(p: &Project, ui: &mut dyn Ui, slug: &str, now: &Path, act: &str) {
    let root = crate::profile::shell_quote(&p.main_root);
    let now = now.display().to_string();
    ui.error(&format!("The folder of '{slug}' is at {now} now — nothing was {act}. Tell git first: git -C {root} worktree repair {}", crate::profile::shell_quote(&now)));
}

/// Say what a place's submodule has that goes with the place. Forced, there is
/// no way back to it: its repository is deleted.
fn refuse_submodule(ui: &mut dyn Ui, slug: &str, why: &str) {
    ui.warn(&format!("'{slug}': {why}."));
    ui.error("Refusing to remove. Push what the submodule has first, or pass --force to lose it.");
}

/// Say that git cannot read the place's files, and how to repair it.
fn say_unread(p: &Project, ui: &mut dyn Ui, slug: &str, r: &Registered) {
    ui.warn(&format!("'{slug}': git cannot read its changes{}.", match r.link {
        Link::Good => "",
        Link::NoGitFile => ": its .git file is missing",
        Link::Moved => ": it was moved, and git has it at another path",
    }));
    // Given the path of a place with no `.git` file, git finds no repository
    // there and fails; given none, it writes the file anew.
    let root = crate::profile::shell_quote(&p.main_root);
    match r.link {
        Link::Good => {}
        Link::NoGitFile => ui.plain(&format!("To repair it: git -C {root} worktree repair")),
        Link::Moved => ui.plain(&format!("To repair it: git -C {root} worktree repair {}", crate::profile::shell_quote(&r.path))),
    }
}

/// What went, once it went: the one way back to it.
fn say_gone(p: &Project, ui: &mut dyn Ui, slug: &str, alone: &Alone) {
    let back = alone.keep_by(p).join(" and ");
    match alone.count {
        Some(0) => {}
        Some(n) => ui.lost(&format!(
            "'{slug}' had {n} commit{} that nothing else has. Until git deletes {}: {back}",
            if n == 1 { "" } else { "s" },
            if n == 1 { "it, get it back with" } else { "them, get them back with" }
        )),
        None if back.is_empty() => ui.lost(&format!("git could not say whether '{slug}' had commits that nothing else has, nor where it stood.")),
        None => ui.lost(&format!("git could not say whether '{slug}' had commits that nothing else has. Where it stood: {back}")),
    }
}

/// Remove the place at `wt` WITHOUT ending its sessions, and return the
/// sessions that belong to it — for a caller that runs inside one of them
/// (`review::retire`) and must finish its git steps before its own session
/// dies. `remove_one` kills first; that ordering would cut such a caller off
/// halfway. No prompt and no dirty check: the caller has both. Commits that
/// only the place has are refused here too, never forced.
pub(crate) fn remove_tree(p: &Project, ui: &mut dyn Ui, wt: &str) -> Result<Vec<String>, i32> {
    let slug = basename(wt);
    match Registered::at(p, wt) {
        Err(e) => {
            ui.error(&format!("git could not list this project's worktrees, so nothing was removed: {e}"));
            return Err(1);
        }
        Ok(r) => {
            let alone = r.map(|r| Alone::of(p, &r)).filter(|a| !a.none());
            if let Some(a) = &alone {
                refuse_unheld(p, ui, &slug, a, &crate::unheld::would_lose(a.count).unwrap_or_default(), "remove", "lose them");
                return Err(1);
            }
            if let Some(why) = crate::autoclean::submodule_loss(wt) {
                refuse_submodule(ui, &slug, &why);
                return Err(1);
            }
        }
    }
    let handoff = handoff_plan(p, &slug);
    let canonical = p.session_name(&slug);
    let mut sessions: Vec<String> = Vec::new();
    if let Some(s) = live_session(p, &slug, wt, None) {
        sessions.push(s);
    }
    for (_, s) in own_sidecars(p, &slug) {
        if !sessions.contains(&s) {
            sessions.push(s);
        }
    }
    for s in tmux::PaneList::fetch_unnamed().unwrap_or_default().for_place(&canonical, wt, None).session_list() {
        if tmux::shell_sidecar_index(&canonical, &s).is_some() && !sessions.contains(&s) {
            sessions.push(s);
        }
    }
    compose_down(p, ui, &slug, wt);
    if !git::git_status(&p.main_root, &["worktree", "remove", "--force", wt]) {
        ui.error(&format!("git worktree remove refused {slug} — nothing was deleted"));
        return Err(1);
    }
    ui.info(&format!("removed worktree {slug}"));
    apply_handoff(p, ui, &slug, &handoff);
    Ok(sessions)
}

/// Where `set_under` puts a place (lane-children §8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UnderTarget {
    /// The top level: `under = (main)`.
    Top,
    /// Under another place of this project.
    Place(String),
    /// Clear `under`: back on the line its starter (or a removal) gave it.
    Reset,
}

/// Adoption, the ONE core call behind the nav menu, serve's
/// `set_place_under`, CLI `place under` and MCP `adopt_place`: where a place
/// is DRAWN. Writes `under` only — never `started_by`, never a report route
/// (§6). Refuses `(main)`, an unknown place or target, and a move that would
/// make a cycle (`lineage::Index::check_under`). `by` is who moved it:
/// `(main)` (its agent) or a principal. Answers with a sentence that says
/// where it is drawn now.
pub fn set_under(p: &Project, slug: &str, target: UnderTarget, by: &str) -> Result<String, String> {
    use crate::lineage::{Index, MAIN};
    let store = crate::store::read_lenient(&p.main_root);
    let births = p.place_births();
    let index = Index::new(births.iter().map(|(s, b)| (s.as_str(), *b)), &store.places);
    let place = match &target {
        UnderTarget::Top => Some(MAIN.to_string()),
        UnderTarget::Place(t) => Some(t.clone()),
        UnderTarget::Reset => None,
    };
    match &place {
        Some(t) => index.check_under(slug, t)?,
        None => index.check_under(slug, MAIN)?,
    }
    let now = crate::sysclock::now_epoch();
    let link = place.map(|t| crate::store::Link { by: Some(by.to_string()), ..crate::store::Link::to(&t, now) });
    crate::store::edit(&p.main_root, slug, |d| d.under = link)?;
    let store = crate::store::read_lenient(&p.main_root);
    let index = Index::new(births.iter().map(|(s, b)| (s.as_str(), *b)), &store.places);
    let reports = index.up(slug).unwrap_or_else(|| MAIN.to_string());
    Ok(match index.parent(slug) {
        None => format!("{slug} is drawn at the top level now. Its reports still go up its own line ({reports} first)."),
        Some(parent) => format!("{slug} is drawn under {parent} now. Its reports still go up its own line ({reports} first)."),
    })
}

/// `worktrees place under <slug> <target | --top | --reset>` — the owner's
/// adoption at a terminal. Refused when run inside a lane: a lane moves
/// nothing (§8). A courtesy, not a boundary — an agent with a shell can `cd`
/// out — and the stake is only where a row is drawn.
pub fn cmd_place(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    const USE: &str = "Usage: worktrees place under <slug> <target | --top | --reset>";
    let (opts, rest) = crate::argv::split_options(args);
    let mut pos: Vec<String> = Vec::new();
    let (mut top, mut reset) = (false, false);
    for a in opts {
        match a.as_str() {
            "--top" => top = true,
            "--reset" => reset = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => pos.push(s.to_string()),
        }
    }
    pos.extend(rest.iter().cloned());
    if pos.first().map(String::as_str) != Some("under") {
        ui.error(USE);
        return 1;
    }
    let target = match (&pos[1..], top, reset) {
        ([slug], true, false) => (slug.clone(), UnderTarget::Top),
        ([slug], false, true) => (slug.clone(), UnderTarget::Reset),
        ([slug, t], false, false) => (slug.clone(), UnderTarget::Place(t.clone())),
        _ => {
            ui.error(USE);
            return 1;
        }
    };
    if let Some(here) = std::env::current_dir().ok().and_then(|d| p.place_containing(&d).ok()).filter(|r| !r.is_main) {
        ui.error(&format!(
            "You are in the lane {}: a lane cannot move places in the tree. Run this from (main), or ask (main) to.",
            here.slug
        ));
        return 1;
    }
    match set_under(p, &target.0, target.1, crate::authz::PrincipalId::OWNER) {
        Ok(said) => {
            ui.info(&said);
            0
        }
        Err(e) => {
            ui.error(&e);
            1
        }
    }
}

/// What removing `slug` does to the places that hang from it (lane-children
/// §7): `(lanes, the place they move up to)`. Never a cascade — no lane is
/// closed or removed because its starter was.
pub fn handoff_plan(p: &Project, slug: &str) -> (Vec<String>, String) {
    let store = crate::store::read_lenient(&p.main_root);
    let births = p.place_births();
    let index = crate::lineage::Index::new(births.iter().map(|(s, b)| (s.as_str(), *b)), &store.places);
    index.handoff(slug)
}

/// The remove path's sentence for a handoff, `None` when nothing hangs from
/// the place.
pub fn handoff_sentence((lanes, to): &(Vec<String>, String)) -> Option<String> {
    match lanes.len() {
        0 => None,
        1 => Some(format!("1 lane hangs from it ({}). It moves up to {to}; it is not closed or removed.", lanes[0])),
        n => Some(format!("{n} lanes hang from it ({}). They move up to {to}; none is closed or removed.", lanes.join(", "))),
    }
}

/// Write `handed_to` on each lane of a removed place. `started_by` is never
/// touched, so a header still says who really started a lane.
pub(crate) fn apply_handoff(p: &Project, ui: &mut dyn Ui, slug: &str, (lanes, to): &(Vec<String>, String)) {
    if lanes.is_empty() {
        return;
    }
    let now = crate::sysclock::now_epoch();
    let mut moved = Vec::new();
    for lane in lanes {
        let link = crate::store::Link { from: Some(slug.to_string()), ..crate::store::Link::to(to, now) };
        match crate::store::edit(&p.main_root, lane, |d| d.handed_to = Some(link)) {
            Ok(()) => moved.push(lane.as_str()),
            Err(e) => ui.warn(&format!("could not move {lane} up to {to}: {e}")),
        }
    }
    if !moved.is_empty() {
        ui.info(&format!("moved up to {to}: {}", moved.join(", ")));
    }
}

// ── relink / doctor — the `[[file]]` surface (proposal §7) ───────────────────
// Both go through materialize's probe → plan → (apply | report). ONE code path:
// `relink` applies the plan, `doctor` reads the same plan as a report, and
// `cmd_new` runs it once at creation. Anything that diverges here is a bug.

/// Read `<main_root>/.worktrees.toml`. `Ok(None)` = no config, which is the
/// byte-identical-behavior guarantee (§2.4): every caller does nothing at all.
/// `Err(1)` = present but invalid — a guard failure, already reported, because
/// partial application is how you get a half-provisioned worktree (§4).
fn load_project_config(p: &Project, ui: &mut dyn Ui) -> Result<Option<(ProjectConfig, Vec<Finding>)>, i32> {
    match projcfg::load(Path::new(&p.main_root)) {
        Ok((Some(cfg), findings)) => Ok(Some((cfg, findings))),
        Ok((None, _)) => Ok(None),
        Err(e) => {
            ui.error(&e.to_string());
            Err(1)
        }
    }
}

fn report_findings(ui: &mut dyn Ui, findings: &[Finding]) {
    for f in findings {
        match f.severity {
            Severity::Error => ui.error(&f.message),
            Severity::Warn => ui.warn(&f.message),
            Severity::Info => ui.info(&f.message),
        }
    }
}

/// probe → plan → apply for ONE place. The only place ops touches the filesystem
/// for declared files.
fn materialize_place(p: &Project, ui: &mut dyn Ui, cfg: &ProjectConfig, wt: &str, force: bool) -> i32 {
    let (main, wt) = (Path::new(&p.main_root), Path::new(wt));
    let facts = materialize::probe(cfg, main, wt);
    let plan = materialize::plan(cfg, main, wt, &facts, force);
    materialize::apply(&plan, ui)
}

/// Sorted, REGISTERED worktree dirs under `.worktrees/` — `--all`'s target list.
/// Read here rather than on `Project`: the config deliberately does not live on
/// the hot discovery path (§8). Stale (unregistered) dirs are skipped: writing a
/// credential into one is not "repairing a worktree", it is littering.
fn place_dirs(p: &Project) -> Vec<String> {
    let mut dirs: Vec<String> = match std::fs::read_dir(p.wt_root_dir()) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .map(|e| format!("{}/{}", p.wt_root_dir(), e.file_name().to_string_lossy()))
            .collect(),
        Err(_) => Vec::new(),
    };
    dirs.retain(|d| p.is_registered(d));
    dirs.sort();
    dirs
}

/// Resolve a user-supplied name like `open`/`close` do: the slug DIR wins, then
/// the branch's holder worktree. The main checkout is refused — it is the SOURCE
/// of every declared file, so materializing into it would link a file to itself.
fn resolve_place(p: &Project, ui: &mut dyn Ui, name: &str) -> Result<String, i32> {
    let slug = slugify(name);
    if slug.is_empty() || slug == "." || slug == ".." {
        ui.error(&format!("Invalid worktree name '{name}'."));
        return Err(1);
    }
    if name == "(main)" || (name == "main" && !Path::new(&format!("{}/{slug}", p.wt_root_dir())).is_dir()) {
        ui.error("The main checkout is the SOURCE of the declared files — nothing to materialize there.");
        return Err(1);
    }
    let dir = format!("{}/{slug}", p.wt_root_dir());
    let dir = if Path::new(&dir).is_dir() {
        dir
    } else {
        match p.wt_for_branch(strip_origin(name)) {
            Some(holder) => holder,
            None => {
                ui.error(&format!("No worktree '{slug}' under .worktrees/. See: worktrees ls"));
                return Err(1);
            }
        }
    };
    // Same registration gate as `switch` (ops.rs:386): a stale dir is not a
    // place, and materializing into one would write credentials nowhere useful.
    if !p.is_registered(&dir) {
        ui.error(&format!("'{slug}' exists but is not a registered worktree — refusing. Clean it up: worktrees rm {slug}"));
        return Err(1);
    }
    Ok(dir)
}

// ── relink ───────────────────────────────────────────────────────────────────
/// Re-apply the file plan to existing worktrees. Without this, any config change
/// strands every worktree that already exists — which is the bug §1.2 describes.
pub fn cmd_relink(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut all, mut force) = (false, false);
    let mut names: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--all" => all = true,
            "--force" => force = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    if all && !names.is_empty() {
        ui.error("relink takes either <worktree> or --all, not both.");
        return 1;
    }
    if !all && names.is_empty() {
        ui.error("relink needs a worktree (slug or branch), or --all. See: worktrees ls");
        return 1;
    }

    // Targets resolve BEFORE the config loads: a bad worktree name is a usage
    // guard, and it must report as one whether or not the repo has a config.
    let targets: Vec<String> = if all {
        place_dirs(p)
    } else {
        let mut out = Vec::with_capacity(names.len());
        for n in &names {
            match resolve_place(p, ui, n) {
                Ok(d) => out.push(d),
                Err(code) => return code,
            }
        }
        out
    };

    let Some((cfg, findings)) = (match load_project_config(p, ui) {
        Ok(c) => c,
        Err(code) => return code,
    }) else {
        ui.info("No .worktrees.toml in this repo — nothing to materialize.");
        return 0;
    };
    report_findings(ui, &findings);
    if cfg.files.is_empty() {
        ui.info(".worktrees.toml declares no [[file]] entries — nothing to materialize.");
        return 0;
    }
    if targets.is_empty() {
        ui.info("No worktrees (.worktrees/ is empty).");
        return 0;
    }

    let mut rc = 0;
    for dir in &targets {
        ui.header(&format!("Relinking {}", basename(dir)));
        rc = worse_rc(rc, materialize_place(p, ui, &cfg, dir, force));
    }
    rc
}

/// Fold one multi-target loop's per-place exit codes into the process's.
///
/// Last-nonzero-wins would make the reported CLASS depend on the order `--all`
/// happened to walk `.worktrees/`: places [A → 1, B → 2] exits 2, rename the dirs
/// and the same run exits 1. A hard failure OUTRANKS findings, because `1` means
/// the operation did not happen while `2` means it happened and something needs
/// attention. `EXIT_NEEDS_CONFIRM` sits below both (`close`'s loop): the op did
/// not happen, but it stopped to ASK — a caller with a real breakage in the same
/// run must see that instead. Any other nonzero is treated as a hard failure — an
/// unrecognized code is not something to downgrade. The ladder is spelled out so
/// a future code cannot be silently mis-ranked by an ad-hoc comparison.
fn worse_rc(acc: i32, one: i32) -> i32 {
    let rank = |rc: i32| match rc {
        0 => 0,
        crate::diag::EXIT_NEEDS_CONFIRM => 1,
        crate::diag::EXIT_FINDINGS => 2,
        _ => 3,
    };
    if rank(one) > rank(acc) {
        one
    } else {
        acc
    }
}

// ── provision — ports + .worktree.env (proposal §6) ──────────────────────────
// The mirror of relink: one place at a time, idempotent, and the ONLY thing that
// writes `.worktree.env`. The slot is derived from the sibling scan, so there is
// no release step and nothing is ever recorded in the places store.

/// Allocate (or adopt) one place's slot and write its `.worktree.env`.
/// `0` clean · `1` a guard only the user can resolve (conflict, exhaustion, a
/// lock someone else holds). Silent when the project declares no `[ports]` —
/// that is §2.4's byte-identical-behavior guarantee.
fn provision_place(p: &Project, ui: &mut dyn Ui, cfg: &ProjectConfig, wt: &str, slug: &str, reallocate: bool) -> i32 {
    if cfg.ports.is_none() {
        return 0;
    }
    let req = provision::Request {
        main_root: Path::new(&p.main_root),
        wt_root: Path::new(p.wt_root_dir()),
        wt: Path::new(wt),
        prefix: &p.prefix,
        slug,
        reallocate,
    };
    let n = cfg.ports.as_ref().map(|x| x.base.len()).unwrap_or(0);
    match provision::provision(&req, cfg) {
        Ok(Outcome::NoPorts) => 0,
        Ok(Outcome::Unchanged { slot }) => {
            ui.info(&format!("slot {slot} — {ENV_FILE} already current"));
            0
        }
        Ok(Outcome::Updated { slot }) => {
            ui.info(&format!("slot {slot} kept — rewrote {ENV_FILE} ({n} ports)"));
            warn_if_tracked(ui, wt);
            0
        }
        Ok(Outcome::Allocated { slot }) => {
            ui.info(&format!("slot {slot} — wrote {ENV_FILE} ({n} ports)"));
            warn_if_tracked(ui, wt);
            0
        }
        // §6's conflict policy: REFUSE, never silently re-allocate. Rewriting a
        // slot under a running stack orphans containers on the old project name
        // and moves ports the developer has bookmarked. Name both paths, print
        // both remedies.
        Err(ProvisionError::Conflict { slot, this, other }) => {
            ui.error(&format!("slot {slot} is claimed by BOTH:"));
            ui.error(&format!("    {}", this.display()));
            ui.error(&format!("    {}", other.display()));
            ui.error(&format!(
                "Refusing to move a slot under a running stack. Either edit {}/{ENV_FILE} to a free slot by hand,",
                this.display()
            ));
            ui.error(&format!(
                "or stop that stack and run: worktrees provision {slug} --reallocate"
            ));
            1
        }
        Err(e) => {
            ui.error(&e.to_string());
            1
        }
    }
}

/// §6 step 6: the file is worthless if git can see it — `wt_dirty` would be true
/// forever and `switch`/`rm` would refuse without `--force`. `ensure_excluded`
/// has already run; this catches the repo that un-ignores it on purpose.
fn warn_if_tracked(ui: &mut dyn Ui, wt: &str) {
    if !git::git_ok(wt, &["check-ignore", "-q", "--", ENV_FILE]) {
        ui.warn(&format!(
            "{ENV_FILE} is not gitignored in this worktree — `git status` will show it, and \
             switch/rm will refuse without --force"
        ));
    }
}

/// `worktrees provision [<wt>|--all] [--reallocate]`. Same argument shape and
/// same resolve-then-load ordering as `relink`, so a bad worktree name is a
/// usage guard whether or not the repo has a config.
pub fn cmd_provision(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut all, mut reallocate) = (false, false);
    let mut names: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--all" => all = true,
            "--reallocate" => reallocate = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    if all && !names.is_empty() {
        ui.error("provision takes either <worktree> or --all, not both.");
        return 1;
    }
    if !all && names.is_empty() {
        ui.error("provision needs a worktree (slug or branch), or --all. See: worktrees ls");
        return 1;
    }

    let targets: Vec<String> = if all {
        place_dirs(p)
    } else {
        let mut out = Vec::with_capacity(names.len());
        for n in &names {
            match resolve_place(p, ui, n) {
                Ok(d) => out.push(d),
                Err(code) => return code,
            }
        }
        out
    };

    let Some((cfg, findings)) = (match load_project_config(p, ui) {
        Ok(c) => c,
        Err(code) => return code,
    }) else {
        ui.info("No .worktrees.toml in this repo — nothing to provision.");
        return 0;
    };
    report_findings(ui, &findings);
    if cfg.ports.is_none() {
        ui.info(".worktrees.toml declares no [ports] — nothing to provision.");
        if cfg.compose.is_some() {
            // COMPOSE_PROJECT_NAME rides along with a slot; on its own there is
            // no per-worktree file to write, and `rm` falls back to expanding the
            // template for teardown.
            ui.warn("[compose] without [ports]: the project name is derived at teardown, not written to a file.");
        }
        return 0;
    }
    if targets.is_empty() {
        ui.info("No worktrees (.worktrees/ is empty).");
        return 0;
    }
    // The file must be invisible to git before it is written, not after.
    p.ensure_excluded();

    let mut rc = 0;
    for dir in &targets {
        let slug = basename(dir);
        ui.header(&format!("Provisioning {slug}"));
        rc = worse_rc(rc, provision_place(p, ui, &cfg, dir, &slug, reallocate));
    }
    rc
}

// ── [compose] teardown (proposal §5, §7) ─────────────────────────────────────

/// `docker compose … down -v --remove-orphans` for a place being removed.
///
/// The one behavior in the audited 761-line consumer script that is not
/// expressible as file/ports config, so it is first-class DATA here and the tool
/// assembles the argv (§5). Never a command string from the repo.
///
/// Everything about this is best-effort: a missing docker, a broken config, or a
/// failing stack is a WARNING. The removal must still proceed — refusing to
/// delete a worktree because docker is not running would be a worse bug than the
/// containers it leaves behind.
fn compose_down(p: &Project, ui: &mut dyn Ui, slug: &str, wt: &str) {
    let cfg = match projcfg::load(Path::new(&p.main_root)) {
        Ok((Some(cfg), _)) => cfg,
        Ok((None, _)) => return,
        Err(e) => {
            ui.warn(&format!("{e} — skipping compose teardown"));
            return;
        }
    };
    let Some(compose) = cfg.compose.as_ref() else { return };
    let wt_path = Path::new(wt);
    // Layer B, once more, on EVERY declared file: only a real file that resolves
    // INSIDE this worktree is handed to docker. A symlinked ancestor could
    // otherwise point a compose file (and its bind mounts) anywhere.
    //
    // All-or-nothing, and in the declared order: docker itself fails on a missing
    // `-f`, and a teardown that silently dropped one file would run `down -v`
    // against a subset — which is the volume-leak this list exists to fix.
    let root = std::fs::canonicalize(wt_path).ok();
    let mut files = Vec::with_capacity(compose.files.len());
    for rel in &compose.files {
        let file = wt_path.join(rel.as_str());
        let inside = match (std::fs::canonicalize(&file), root.as_ref()) {
            (Ok(f), Some(root)) => f.starts_with(root) && f.is_file(),
            _ => false,
        };
        if !inside {
            ui.warn(&format!(
                "[compose] file `{}` is missing here — skipping teardown (containers may be left running)",
                rel.as_str()
            ));
            return;
        }
        files.push(file);
    }
    // The place's OWN file first: the running containers are named after what the
    // stack was STARTED with, and the template may have changed since.
    let project = provision::compose_project_for(wt_path, compose, &p.prefix, slug);
    if project.is_empty() {
        ui.warn("[compose] project name is empty — skipping teardown");
        return;
    }
    ui.info(&format!("docker compose -p {project} down -v --remove-orphans"));
    match provision::compose_down(&files, &project) {
        Ok(()) => ui.info(&format!("compose stack '{project}' is down")),
        Err(e) => ui.warn(&format!("compose teardown skipped: {e}")),
    }
}

// ── doctor ───────────────────────────────────────────────────────────────────
/// Report drift. Ships WITH relink, not after: creation is deliberately
/// non-transactional, "materialized" is not a state anything records, and a
/// feature whose own failure mode is silent does not fix a silent-failure bug
/// (§7). Exit: 0 clean · 1 usage/guard · 2 findings present.
/// `guidance-skipped`: an installed harness that a launch here would not give
/// the guidance to. Only Codex can be skipped today, and only on purpose.
fn guidance_findings(p: &Project) -> Vec<Finding> {
    use crate::guidance::{self, Delivery};
    let s = guidance::settings();
    if !s.enabled || !guidance::is_managed(p) || crate::harness::by_id(crate::provider::CODEX.id).is_none_or(|a| a.installed().is_err()) {
        return Vec::new();
    }
    let Ok(m) = guidance::materialize() else { return Vec::new() };
    // Never a probe: doctor is swept by the app every few minutes, and the probe
    // starts Codex's MCP servers. The answer this project's last Codex launch
    // acted on, if there was one.
    let root = Path::new(&p.main_root);
    let cache = guidance::codex_cache();
    let Some(last) = cache.iter().filter(|e| Path::new(&e.key.place).starts_with(root)).max_by_key(|e| e.at) else {
        return Vec::new();
    };
    match guidance::delivery(crate::provider::CODEX.id, &m, &s, last.own) {
        Delivery::Skipped { reason } => vec![Finding::info(
            Code::GuidanceSkipped,
            format!("Codex launches get no agent guidance: {reason}. The worktrees MCP tools still describe places; `worktrees guide` prints the rest."),
        )],
        _ => Vec::new(),
    }
}

/// Full planning's safety net, checked: plan files at a place's root that
/// git would commit (the exclude lines `new` and every launch write can be
/// beaten by a negation, or not written yet on a place nobody has launched
/// since). Only at full: under show or off a root plan is the user's layout.
fn plan_file_findings(p: &Project, scanned: &[(String, String)]) -> Vec<Finding> {
    if crate::planning::effective(&p.main_root).level != crate::planning::Level::Full {
        return Vec::new();
    }
    plan_file_findings_in(scanned)
}

fn plan_file_findings_in(scanned: &[(String, String)]) -> Vec<Finding> {
    scanned
        .iter()
        .filter_map(|(slug, dir)| {
            let seen = root_plan_files_seen(dir);
            if seen.is_empty() {
                return None;
            }
            // Its valid `.active_plan` topic, never an invalid pointer's text.
            let topic = crate::plan::resolve(Path::new(dir), &crate::plan::Mode::Owned)
                .topic
                .unwrap_or_else(|| if slug == "(main)" { "<topic>".into() } else { slug.clone() });
            let names = seen.join(" ");
            Some(
                Finding::warn(
                    Code::PlanFilesNotIgnored,
                    format!(
                        "{} at this place's root {} not ignored by git, so `git add -A` would commit {}. Full planning keeps a \
                         place's plan in .planning/{topic}/: move {} there (`mv -n {names} .planning/{topic}/`).",
                        seen.join(", "),
                        if seen.len() == 1 { "is" } else { "are" },
                        if seen.len() == 1 { "it" } else { "them" },
                        if seen.len() == 1 { "it" } else { "them" },
                    ),
                )
                .at_place(slug.clone()),
            )
        })
        .collect()
}

/// Which of the root plan files at `dir`'s root git lists as untracked and
/// not ignored — exactly what `git status` would show and `git add -A` take.
fn root_plan_files_seen(dir: &str) -> Vec<&'static str> {
    let mut args = vec!["ls-files", "--others", "--exclude-standard", "--"];
    args.extend(crate::planning::ROOT_PLAN_FILES);
    let Some(out) = git::git_out(dir, &args) else { return Vec::new() };
    crate::planning::ROOT_PLAN_FILES.into_iter().filter(|f| out.lines().any(|l| l.trim() == *f)).collect()
}

pub fn cmd_doctor(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    // Every scan stops at `--`: a place NAMED `--pi` is a name (`argv`).
    let (opts, rest) = crate::argv::split_options(args);
    let json = opts.iter().any(|a| a == "--json") || std::env::var("WORKTREES_JSON").ok().as_deref() == Some("1");
    if opts.iter().any(|a| a == "--pi") {
        if let Some(extra) = opts.iter().chain(rest).find(|a| *a != "--pi" && *a != "--json") {
            ui.error(&format!("doctor --pi takes only --json (got '{extra}')"));
            return 1;
        }
        return pi_doctor(p, ui, json);
    }
    if opts.iter().any(|a| a == "--kimi") {
        if let Some(extra) = opts.iter().chain(rest).find(|a| *a != "--kimi" && *a != "--json") {
            ui.error(&format!("doctor --kimi takes only --json (got '{extra}')"));
            return 1;
        }
        return kimi_doctor(p, ui, json, true);
    }
    if opts.iter().any(|a| a == "--codex") {
        if let Some(extra) = opts.iter().chain(rest).find(|a| *a != "--codex" && *a != "--json") {
            ui.error(&format!("doctor --codex takes only --json (got '{extra}')"));
            return 1;
        }
        return codex_doctor(p, ui, json);
    }
    let rc = doctor_config(p, ui, args);
    // The pi block rides on a HUMAN run only, and only once pi is in use here:
    // `--json`'s schema is the config report's, and a user who never chose pi
    // must not start paying for a shell probe and a model host round trip.
    if !json && rc != 1 && pi_in_use(p) {
        ui.plain("");
        pi_doctor(p, ui, false);
    }
    if !json && rc != 1 && harness_in_use(p, crate::provider::KIMI) {
        ui.plain("");
        kimi_doctor(p, ui, false, false);
    }
    // Codex's block is only the allowance: a plain read, no probe, so it shows
    // whenever there is anything to say (Codex in use, or a repo allowed).
    if !json && rc != 1 && (harness_in_use(p, crate::provider::CODEX) || !crate::trust::allowed("codex").is_empty()) {
        ui.plain("");
        codex_doctor(p, ui, false);
    }
    // `doctor <place>`: what runs from the place with no live pane to own it
    // (`leftovers`). Only for a named place: a whole-project run would read
    // every process's cwd once per place.
    let named = opts.iter().chain(rest).find(|a| !a.starts_with('-') || rest.contains(a));
    if let (false, false, Some(n)) = (json, rc == 1, named) {
        // No `except`: `resolve_place` refuses `(main)`, whose root holds
        // every other place's tree. Lift that and this needs place_exclude.
        if let Ok(dir) = resolve_place(p, &mut crate::ui::CaptureUi::default(), n) {
            let slug = basename(&dir);
            let found = crate::leftovers::find(&crate::leftovers::Before::default(), Path::new(&dir), None);
            if !found.list.is_empty() {
                ui.plain("");
                ui.header("leftovers");
                crate::leftovers::report(ui, &format!("'{slug}' outside its session"), &found, false);
            }
        }
    }
    if !json && rc != 1 {
        let lines = unreadable_session_lines(&crate::agent::scan_probes().unreadable);
        if !lines.is_empty() {
            ui.plain("");
            ui.header("claude");
            for line in &lines {
                ui.warn(line);
            }
        }
    }
    rc
}

/// Doctor's `claude` block: one warning per LIVE Claude whose session file
/// does not parse (`agent::scan_probes`). On a human run only, as pi's and
/// kimi's blocks are: it is a fact about the machine, and the app's per-project
/// `--json` sweep would put it under every project at once. The remedy is a
/// restart, which makes Claude write the file whole; the file is Claude Code's
/// state, so it is never ours to repair.
fn unreadable_session_lines(unreadable: &[crate::agent::UnreadableProbe]) -> Vec<String> {
    unreadable
        .iter()
        .map(|u| {
            format!(
                "{} (pid {}) does not parse: {}. That Claude is running, but the agent rows, the dots and \
                 place_status cannot see it. Restart it (/exit, then reopen it); never edit the file, it is Claude Code's.",
                u.shown(),
                u.pid,
                u.error
            )
        })
        .collect()
}

/// A harness is in use when it is the configured AI command, the user named a
/// default model for it, or some place here was last launched on it.
fn harness_in_use(p: &Project, h: &crate::provider::Provider) -> bool {
    crate::profile::ai_word_of(&crate::config::resolve_ai_cmd(None)) == h.match_word
        || crate::config::default_model(h.id).is_some()
        || crate::store::read_lenient(&p.main_root).places.values().any(|d| d.agent.as_ref().is_some_and(|a| a.harness == h.id))
}

/// `doctor --codex`: the user's Codex folder-trust allowance — each allowed
/// repo and whether a launch would be trusted there — and how a launch from
/// the place doctor runs in would be. Reads `~/.config/worktrees/config.toml`
/// and, for the verdict, Codex's own `projects` (never writes either). Exit `2`
/// (findings) when an allowed repo's launch cannot be trusted.
fn codex_doctor(p: &Project, ui: &mut dyn Ui, json: bool) -> i32 {
    let place = std::env::current_dir()
        .ok()
        .and_then(|d| {
            let d = d.to_string_lossy().into_owned();
            let slug = d.strip_prefix(&format!("{}/", p.wt_root))?.split('/').next()?.to_string();
            Some(format!("{}/{slug}", p.wt_root))
        })
        .unwrap_or_else(|| p.main_root.clone());
    let launch = crate::trust::codex_launch_trust(&place);
    let own = crate::codextrust::check_in(Path::new(&place), &crate::codexmcp::config_path());
    let repos: Vec<_> = crate::trust::allowed("codex")
        .into_iter()
        .map(|r| {
            let t = crate::trust::codex_launch_trust_for(Some(&r), true);
            let exists = Path::new(&r).is_dir();
            serde_json::json!({ "repo": r, "trusted_launch": t.source == "allowance" && exists, "source": t.source, "exists": exists, "reason": t.reason })
        })
        .collect();
    let broken = repos.iter().any(|r| r["trusted_launch"] == false && r["exists"] == true);
    let rc = if broken { crate::diag::EXIT_FINDINGS } else { 0 };
    if json {
        ui.plain(&serde_json::json!({ "trust": launch, "codex_own": own.is_ok(), "allowed": repos }).to_string());
        return rc;
    }
    ui.header("codex folder trust");
    let here = match launch.source {
        "allowance" => "this repo is ALLOWED — Codex lanes start trusted (a per-run -c; ~/.codex/config.toml is never written)".to_string(),
        "unspellable" => format!("allowed, but {}", launch.reason.as_deref().unwrap_or("its path cannot be spelled")),
        _ if own.is_ok() => "Codex's own config already trusts this folder (nothing is passed)".to_string(),
        _ => "Codex asks once per repo (worktrees trust codex to allow this repo; launches are refused until then)".to_string(),
    };
    ui.info(&format!("trust {here}"));
    if repos.is_empty() {
        ui.info("allowed none");
    }
    for r in &repos {
        let verdict = match (r["trusted_launch"] == true, r["exists"] == true) {
            (true, _) => "launch trusted".to_string(),
            (false, false) => "folder is gone (worktrees trust codex <repo> --revoke removes it)".to_string(),
            _ => format!("launch NOT trusted: {}", r["reason"].as_str().unwrap_or("?")),
        };
        ui.info(&format!("allowed {}  {verdict}", r["repo"].as_str().unwrap_or("")));
    }
    rc
}

/// `doctor --kimi`: which kimi a pane gets, the trust posture for this repo,
/// whether lanes get the worktrees MCP server, the models kimi's config
/// declares, and how this place's last brief opener went. Exit `2` (findings)
/// when kimi is not installed. Reads only the `[models.*]` half of kimi's
/// config (`kimimodels`) — nothing else in kimi's home.
fn kimi_doctor(p: &Project, ui: &mut dyn Ui, json: bool, with_usage: bool) -> i32 {
    let bin = crate::kimi::kimi_bin();
    let version = bin.as_ref().and_then(|b| {
        let mut cmd = crate::childenv::command(b);
        cmd.arg("--version").current_dir("/").stdin(std::process::Stdio::null());
        crate::proc::run_deadline(cmd, 10).ok().filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    });
    let mcp = crate::kimiplace::status();
    let catalog = crate::kimimodels::catalog();
    // The place doctor runs in (its own .kimi-code/ and .mcp.json decide its
    // trust), or (main) when that is not a place of this project.
    let place = std::env::current_dir()
        .ok()
        .and_then(|d| {
            let d = d.to_string_lossy().into_owned();
            let slug = d.strip_prefix(&format!("{}/", p.wt_root))?.split('/').next()?.to_string();
            Some(format!("{}/{slug}", p.wt_root))
        })
        .unwrap_or_else(|| p.main_root.clone());
    let launch = crate::trust::kimi_launch_trust(&place);
    let slug = if place == p.main_root { "(main)".to_string() } else { basename(&place) };
    let opener = crate::kimi::last_opener_line(&p.git_common, &slug);
    let missed = crate::kimi::sessions_missed(&crate::kimi::sessions_root(), &place);
    // Only when asked for by name: it starts kimi's own `kimi web` for one
    // request (`kimi_usage`), which the plain `doctor` should not pay for.
    let usage = (with_usage && bin.is_some()).then(crate::kimi_usage::read);
    let (perm, perm_origin) = crate::kimi::permissions_origin();
    // The mode this place's conversation is in, which a resume keeps.
    let recorded = crate::kimi::current_session(&place).and_then(|s| crate::kimi::session_mode(&s.wire()));
    let resume_note = crate::kimi::resume_note(perm, recorded);
    let rc = if bin.is_none() { crate::diag::EXIT_FINDINGS } else { 0 };
    if json {
        let (models, default, catalog_error) = match &catalog {
            Ok((m, d)) => (crate::kimimodels::options_from(m, d.as_deref()), d.clone(), None),
            Err(e) => (Vec::new(), None, Some(*e)),
        };
        ui.plain(
            &serde_json::json!({
                "kimi": bin.as_ref().map(|b| b.to_string_lossy().into_owned()),
                "version": version,
                "trust": launch,
                "permissions": {
                    "mode": perm.as_str(),
                    "label": perm.label(),
                    "flag": perm.flag(),
                    "origin": perm_origin,
                    "session_mode": recorded.map(crate::kimi::Permissions::as_str),
                    "resume_note": resume_note,
                },
                "mcp": mcp,
                "models": models,
                "default_model": default,
                "catalog_error": catalog_error,
                "opener": opener,
                "sessions_missed": missed,
                "usage": usage,
            })
            .to_string(),
        );
        return rc;
    }
    ui.header("kimi");
    let or_none = |o: Option<String>| o.unwrap_or_else(|| "(none)".into());
    ui.info(&format!("kimi  {}  {}", or_none(bin.as_ref().map(|b| b.to_string_lossy().into_owned())), or_none(version)));
    let trust = match launch.source {
        "allowance" => "this repo is ALLOWED — kimi lanes start trusted (KIMI_CODE_TRUST_WORKSPACE=1, that launch only)",
        "shadowed" => "kimi asks: a `worktrees` MCP server that is not ours would answer a trusted lane here",
        _ => "kimi asks once per place (worktrees trust kimi to allow this repo)",
    };
    ui.info(&format!("trust {trust}"));
    let from = match perm_origin.source {
        crate::config::Source::Host => "this computer's Settings",
        crate::config::Source::Env => crate::kimi::PERMISSIONS_ENV,
        crate::config::Source::Config => "kimi_permissions in config.toml",
        _ => "the default",
    };
    let flag = perm.flag().map(|f| format!(" ({f})")).unwrap_or_default();
    ui.info(&format!("perms {}{flag}, from {from}", perm.label()));
    if let Some(note) = &resume_note {
        ui.warn(note);
    }
    let mcp_line = match mcp.state {
        "mutations" => "mutating — each kimi lane gets <place>/.kimi-code/mcp.json".to_string(),
        "read-only" => "READ-ONLY — kimi lanes cannot create or close places".to_string(),
        "off" => "off — install with: worktrees mcp --install --ai kimi".to_string(),
        "cli-missing" => "on, but no `worktrees` binary was found to point it at".to_string(),
        other => other.to_string(),
    };
    ui.info(&format!("mcp   {mcp_line}"));
    match &catalog {
        Ok((models, default)) => {
            if models.is_empty() {
                ui.info("models: none declared in kimi's config.toml");
            }
            for m in models {
                let mark = if default.as_deref() == Some(m.alias.as_str()) { "  (kimi's default)" } else { "" };
                let label = m.label.as_deref().map(|l| format!(" — {l}")).unwrap_or_default();
                ui.info(&format!("  ✔ {}{label}{mark}", m.alias));
            }
        }
        Err(e) => ui.info(&format!("models: {e}")),
    }
    if let Some(line) = opener {
        ui.info(&format!("opener {line}"));
    }
    if let Some(u) = &usage {
        if u.limits().is_empty() {
            ui.info(&format!("usage {} ({})", u.state(), u.reason().unwrap_or("")));
        }
        for l in u.limits() {
            let resets = l.resets_at().map(|t| format!(", resets {}", crate::sysclock::SysClock::detect().fmt_date(t))).unwrap_or_default();
            ui.info(&format!("usage {:<13} {:>5.1}%{resets}{}", l.label(), l.percent(), if u.state() == "stale" { " (stale)" } else { "" }));
        }
    }
    if missed > 0 {
        ui.warn(&format!(
            "kimi keeps {missed} session(s) for {place} under a workspace name worktrees does not derive — \
             resume and the activity dots cannot see them (a kimi upgrade that changed its naming?)"
        ));
    }
    if bin.is_none() {
        ui.error("kimi is not installed (or not on PATH / ~/.kimi-code/bin)");
    }
    rc
}

/// pi is in use when it is the configured AI command, the user named a default
/// pi model, or some place here was last launched on it.
fn pi_in_use(p: &Project) -> bool {
    let pi = crate::provider::PI;
    crate::profile::ai_word_of(&crate::config::resolve_ai_cmd(None)) == pi.match_word
        || crate::config::default_model(pi.id).is_some()
        || crate::store::read_lenient(&p.main_root).places.values().any(|d| d.agent.as_ref().is_some_and(|a| a.harness == pi.id))
}

/// `doctor --pi`: which pi and node a pane gets, the trust posture for this
/// repo, and every model pi offers with why an unusable one is unusable — the
/// same facts a launch is refused on. Exit `2` (findings) when pi cannot run.
fn pi_doctor(p: &Project, ui: &mut dyn Ui, json: bool) -> i32 {
    let pf = crate::pimodels::preflight();
    let models = crate::choice::options_for(crate::provider::PI.id);
    let repo = crate::trust::repo_root(&p.main_root);
    let allowed = repo.as_deref().is_some_and(|r| crate::trust::is_allowed("pi", r));
    let mode = crate::trust::pi_trust();
    let mcp = crate::pimcp::status();
    let launch = crate::trust::pi_launch_trust(&p.main_root);
    let shadowed = launch.shadowed;
    let pi_trust_file = crate::trust::pi_trust_path();
    let pi_trust_bad = std::fs::read_to_string(&pi_trust_file).ok().is_some_and(|t| crate::trust::parse_pi_trust(&t).is_err());
    let rc = if pf.problem.is_some() || (launch.would_approve && shadowed) { crate::diag::EXIT_FINDINGS } else { 0 };
    if json {
        ui.plain(
            &serde_json::json!({
                "preflight": pf,
                "trust": { "mode": mode, "repo": repo, "allowed": allowed, "mcp_shadowed": shadowed, "launch": launch },
                "mcp": mcp,
                "models": models,
            })
            .to_string(),
        );
        return rc;
    }
    ui.header("pi");
    let or_none = |o: &Option<String>| o.clone().unwrap_or_else(|| "(none)".into());
    ui.info(&format!("pi    {}  {}", or_none(&pf.pi_path), or_none(&pf.pi_version)));
    let floor = pf.node_floor.as_deref().map(|f| format!(" (pi needs ≥ {f})")).unwrap_or_default();
    ui.info(&format!("node  {}  {}{floor}", or_none(&pf.node_path), or_none(&pf.node_version)));
    let entry = launch.pi_entry.as_ref().map(|e| e.path.clone()).unwrap_or_default();
    let trust = match launch.source {
        "allowance" => "this repo is ALLOWED — pi lanes load its .pi/, .agents/skills and .pi/mcp.json servers (--approve)".to_string(),
        "pi-trusted" => format!("pi's own trust.json trusts {entry} — pi lanes here launch with --approve"),
        "pi-untrusted" => format!("pi's own trust.json distrusts {entry} — --no-approve (worktrees trust pi to allow it anyway)"),
        "shadowed" => "--no-approve: .pi/mcp.json replaces the worktrees server (below)".to_string(),
        "ask" => "pi asks for this repo (worktrees trust pi to allow it)".to_string(),
        _ => "--no-approve for this repo (worktrees trust pi to allow it)".to_string(),
    };
    ui.info(&format!("trust {trust}"));
    if pi_trust_bad {
        ui.warn(&format!("{} does not parse, so worktrees ignores it — and pi, whenever it reads it, refuses it", pi_trust_file.display()));
    }
    if shadowed {
        // Checked in the main checkout: `.pi/mcp.json` is per branch, so each
        // lane's own copy is checked again at its launch (`trust::pi_flag`).
        let line = crate::trust::pi_shadow_warning(&p.main_root);
        if launch.would_approve { ui.warn(&line) } else { ui.info(&format!("note  {line}")) }
    }
    let exposure = mcp.entry.as_ref().map(|e| format!(" · exposure {}", e.exposure.as_deref().unwrap_or("codemode (pi's default)"))).unwrap_or_default();
    ui.info(&format!("mcp   {}{exposure}  ({})", mcp.state, mcp.config_path));
    if mcp.state == "absent" {
        if let Some(c) = &mcp.command {
            ui.info(&format!("      install with: worktrees mcp --install --ai pi   (runs: {c})"));
        }
    }
    if models.is_empty() {
        ui.info("models: none listed (pi --list-models printed nothing this build can read)");
    }
    for m in &models {
        match m.reason {
            None => ui.info(&format!("  ✔ {}", m.model.arg())),
            Some(r) => ui.info(&format!("  ✘ {} — {}", m.model.arg(), r.as_str())),
        }
    }
    if let Some(why) = &pf.problem {
        ui.error(why);
    }
    rc
}

fn doctor_config(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut json, mut strict, mut config_only) = (false, false, false);
    let mut names: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--json" => json = true,
            "--strict" => strict = true,
            "--config-only" => config_only = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    if names.len() > 1 {
        ui.error("doctor takes at most one worktree.");
        return 1;
    }
    if config_only && !names.is_empty() {
        ui.error("--config-only checks the repo's config against git — it takes no worktree.");
        return 1;
    }
    // Same env override as `ls --json` (main.rs:64-73), so a JSON-mode caller
    // sets it once for every command.
    let json = json || std::env::var("WORKTREES_JSON").ok().as_deref() == Some("1");

    // Same ordering rule as relink: a named place that does not exist is a usage
    // guard (exit 1), decided before the config is even read.
    let targets = if config_only {
        Vec::new()
    } else {
        match names.first() {
            Some(n) => match resolve_place(p, ui, n) {
                Ok(d) => vec![d],
                Err(code) => return code,
            },
            None => place_dirs(p),
        }
    };

    // A fact about the TREE rather than about its config, so it is resolved
    // before the no-config branch below — which returns ahead of every other
    // check, and a copy that arrived on an SSD is not a likely place to find a
    // `.worktrees.toml`. One stat when the repo is an ordinary one.
    let hub_copy = crate::sync::hub_copy_finding(Path::new(&p.main_root));

    // Also a fact about the TREE, and resolved here for the same reason: a
    // project that `sync` ferries need not own a `.worktrees.toml`, and this
    // damage is exactly what a user staring at a wall of `deleted:` needs told.
    //
    // Whole-project runs only (`undeclared_findings`' rule): it covers main AND
    // every linked worktree, so it is not about the one place a name asks about.
    // Never in `--config-only`, which reads no filesystem state at all — on the
    // bare clone that mode is built for, every tracked file is absent. And never
    // beside the hub-copy finding: a hub copy is missing every excluded-tracked
    // file BY CONSTRUCTION (the push skipped them), so absence there is the
    // pushed state, not damage — the remedy this finding names is exactly what
    // the hub-copy guard refuses, and the copy's ferried `.worktrees/*/.git`
    // files point at the origin machine's repo, so the per-worktree status
    // probes would be reading a stranger.
    let skipped = if config_only || !names.is_empty() || hub_copy.is_some() {
        None
    } else {
        let root = Path::new(&p.main_root);
        crate::sync::skipped_files_finding(root, &crate::sync::project_extra_excludes(root))
    };

    // A third fact about the TREE, under the same rules: whole-project runs
    // only (a stray belongs to no place), never `--config-only` (it reads git's
    // registry, which a bare clone has none of), never beside the hub-copy
    // finding (a copy's registry names paths on another machine — every one
    // would read as a stray).
    let strays = if config_only || !names.is_empty() || hub_copy.is_some() {
        Vec::new()
    } else {
        let mut v = stray_findings(p);
        let reg = crate::registry::read_lenient();
        v.extend(nested_findings(&p.main_root, &reg));
        let other = |root: &str| Project::discover(Path::new(root)).ok().filter(|o| o.main_root == root);
        v.extend(prefix_collision_findings(&p.main_root, &p.prefix, &reg, |root| other(root).map(|o| o.prefix)));
        v.extend(name_collision_findings(&p.main_root, &p.prefix, &session_names_of(p), &reg, |root| {
            other(root).map(|o| (o.prefix.clone(), session_names_of(&o)))
        }));
        v
    };
    // Agent guidance a harness is NOT getting, said where someone looks for
    // "why does my agent not know X". Machine-level, so whole-project runs only.
    let guidance = if config_only || !names.is_empty() || hub_copy.is_some() {
        Vec::new()
    } else {
        guidance_findings(p)
    };
    // Plan files a lane left at its place's root, at full planning only. Per
    // place, so a named run asks about that place alone; (main) on a whole run.
    let plan_files = if config_only || hub_copy.is_some() {
        Vec::new()
    } else {
        let mut scanned: Vec<(String, String)> = targets.iter().map(|d| (basename(d), d.clone())).collect();
        if names.is_empty() {
            scanned.insert(0, ("(main)".to_string(), p.main_root.clone()));
        }
        plan_file_findings(p, &scanned)
    };

    let cfg = match load_project_config(p, ui) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let Some((cfg, mut findings)) = cfg else {
        // No config is a healthy repo, not a broken one. Its sessions can
        // still drift: a folder renamed outside worktrees changes the prefix
        // with no config involved, and that is the commonest drift of all.
        // Whole-project runs only, as with a config (below).
        let sessions = if config_only || !names.is_empty() || hub_copy.is_some() {
            Vec::new()
        } else {
            let mut scanned: Vec<(String, String)> = targets.iter().map(|d| (basename(d), d.clone())).collect();
            scanned.insert(0, ("(main)".to_string(), p.main_root.clone()));
            session_findings(p, &scanned)
        };
        let report =
            Report::new(hub_copy.into_iter().chain(skipped).chain(strays).chain(guidance).chain(plan_files).chain(sessions).collect());
        if json {
            emit_report(ui, &report);
        } else if report.is_empty() {
            ui.info("No .worktrees.toml in this repo — nothing to check.");
        } else {
            report_findings(ui, &report.findings);
        }
        return report.exit_code();
    };
    // Both go to the front, hub-copy first: one is the answer to "why is nothing
    // I do in here allowed", the other to "why is my git status full of
    // deletions" — and a user reading a doctor report is usually holding one of
    // those two questions.
    if let Some(f) = skipped {
        findings.insert(0, f);
    }
    if let Some(f) = hub_copy {
        findings.insert(0, f);
    }

    // Config-vs-config, so it belongs in `--config-only` too: both sources are
    // COMMITTED files, present on a bare clone with no filesystem state.
    findings.extend(prefix_findings(p, &cfg));

    if config_only {
        // The CI mode: no filesystem state, so it works on a bare clone where
        // every declared (gitignored) source is absent by definition.
        findings.extend(materialize::config_only(&cfg, Path::new(&p.main_root)));
    } else {
        let main = Path::new(&p.main_root);
        for dir in &targets {
            let wt = Path::new(dir);
            let facts = materialize::probe(&cfg, main, wt);
            let plan = materialize::plan(&cfg, main, wt, &facts, false);
            findings.extend(plan.report().findings);
        }
        findings.extend(port_findings(p, &cfg, &targets));
        findings.extend(compose_findings(p, &cfg, &targets));
        // Repo-scoped, and only on a whole-project run — same rule the session
        // scan below follows: a named place is a question about that place, and
        // "the config does not mention apps/api/.env" is not about any of them.
        //
        // Deliberately NOT in `--config-only`: that mode is config-vs-git with no
        // filesystem state, and on the bare clone it is built for every gitignored
        // file is absent by definition, so this check could only ever report
        // nothing there.
        if names.is_empty() {
            findings.extend(undeclared_findings(p, &cfg));
        }
        // The session scan covers MAIN too, unlike the file and port checks:
        // main declares no files and takes no slot, but its session is named
        // from the same prefix and drifts exactly the same way — and `close
        // main` finds (and kills) an old-named session, so `doctor` never
        // mentioning it is the gap. Only on a whole-project run: a named place
        // is a question about that place.
        let mut scanned: Vec<(String, String)> =
            targets.iter().map(|d| (basename(d), d.clone())).collect();
        if names.is_empty() {
            scanned.insert(0, ("(main)".to_string(), p.main_root.clone()));
        }
        findings.extend(session_findings(p, &scanned));
    }

    findings.extend(strays);
    findings.extend(guidance);
    findings.extend(plan_files);

    if strict {
        // `--strict` is what lets a copy the source has moved past — or a
        // credential the config never learned about — fail a run; both stay
        // non-fatal by default, because drift is the expected steady state (§7)
        // and promoting either would break every CI already pinned on exit 0.
        for f in &mut findings {
            if matches!(f.code, Code::CopyStale | Code::Undeclared) && f.severity == Severity::Warn {
                f.severity = Severity::Error;
            }
        }
    }

    let report = Report::new(findings);
    if json {
        emit_report(ui, &report);
    } else if report.is_empty() {
        ui.info("clean — every declared file is materialized.");
    } else {
        for f in &report.findings {
            let line = match &f.place {
                Some(place) => format!("{place}: {}", f.message),
                None => f.message.clone(),
            };
            match f.severity {
                Severity::Error => ui.error(&line),
                Severity::Warn => ui.warn(&line),
                Severity::Info => ui.info(&line),
            }
        }
    }
    report.exit_code()
}

/// One warning per OTHER registered project whose session prefix equals this
/// one's (`Code::PrefixCollision`). Only for a registered repo: an
/// unregistered one is not in the namespace this check is about.
/// `prefix_of` resolves a root's prefix (a `Project::discover`), injected so
/// the rule is testable without git.
fn prefix_collision_findings(
    main_root: &str,
    prefix: &str,
    reg: &crate::registry::Registry,
    prefix_of: impl Fn(&str) -> Option<String>,
) -> Vec<Finding> {
    if reg.by_root(main_root).is_none() {
        return Vec::new();
    }
    reg.projects
        .iter()
        .filter(|e| e.root != main_root)
        .filter(|e| prefix_of(&e.root).as_deref() == Some(prefix))
        .map(|e| {
            // Name only, and not even that for a private one (see
            // `nested_findings`).
            let who = if e.private { "another registered project".to_string() } else { format!("registered project '{}'", e.name) };
            Finding::warn(
                Code::PrefixCollision,
                format!(
                    "{who} also names its sessions `{prefix}-<slug>`, so the two share one tmux \
                     namespace. Give one of them its own prefix (`.worktree-prefix`, or \
                     `[project] prefix` in .worktrees.toml)."
                ),
            )
        })
        .collect()
}

/// Every place of `p` with the session name it renders.
fn session_names_of(p: &Project) -> Vec<(String, String)> {
    p.place_index().into_iter().map(|r| (p.session_name(&r.slug), r.slug)).collect()
}

/// One warning per place whose session NAME a place of another registered
/// project renders too, when the prefixes merely overlap: `app` + `x-feat` and
/// `app-x` + `feat`. Only an actual clash is said. Overlapping prefixes alone
/// are ordinary (`worktrees` and `worktrees-ios`), and a warning nobody can
/// act on would sit in every `doctor`. `mine` and `of` pair names with slugs.
fn name_collision_findings(
    main_root: &str,
    prefix: &str,
    mine: &[(String, String)],
    reg: &crate::registry::Registry,
    of: impl Fn(&str) -> Option<(String, Vec<(String, String)>)>,
) -> Vec<Finding> {
    if reg.by_root(main_root).is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for e in reg.projects.iter().filter(|e| e.root != main_root) {
        // An equal prefix is `prefix_collision_findings`' one warning.
        let Some((_, theirs)) = of(&e.root).filter(|(p, _)| p != prefix) else { continue };
        for (name, slug) in mine.iter().filter(|(n, _)| theirs.iter().any(|(t, _)| t == n)) {
            let who = if e.private { "another registered project".to_string() } else { format!("registered project '{}'", e.name) };
            out.push(Finding::warn(
                Code::PrefixCollision,
                format!(
                    "place '{slug}' and a place of {who} both name their tmux session `{name}`, so only one of them can be \
                     open at a time. Give one project its own prefix (`.worktree-prefix`, or `[project] prefix` in \
                     .worktrees.toml), or use another branch name."
                ),
            ));
        }
    }
    out
}

/// One warning per registry entry nested inside, or containing, this
/// project's own entry (`Code::NestedProject`). A repo the user never
/// registered has no entry and gets nothing.
fn nested_findings(main_root: &str, reg: &crate::registry::Registry) -> Vec<Finding> {
    // Names, never roots, and a PRIVATE other side is not even named: `doctor`
    // is also an MCP tool, readable by an agent whatever cross-project reach
    // says. This project's own name and root are its own business.
    let label = |e: &crate::registry::Entry| {
        if e.root == main_root {
            format!("this project ('{}')", e.name)
        } else if e.private {
            "another registered project".to_string()
        } else {
            format!("registered project '{}'", e.name)
        }
    };
    reg.nested()
        .into_iter()
        .filter(|(inner, outer)| inner.root == main_root || outer.root == main_root)
        .map(|(inner, outer)| {
            Finding::warn(
                Code::NestedProject,
                format!(
                    "{} lies inside {}. Each session still belongs to the repo it was started in; \
                     this is only unusual.",
                    label(inner),
                    label(outer)
                ),
            )
        })
        .collect()
}

/// One warning per registered worktree outside `.worktrees/`, carrying the
/// exact move that adopts it. `path` is left unset: a stray is by definition
/// not repo-relative, and the absolute path is in the message.
fn stray_findings(p: &Project) -> Vec<Finding> {
    p.stray_worktrees()
        .into_iter()
        .map(|s| {
            let what = match &s.branch {
                Some(b) => format!("on '{b}'"),
                None => "detached".to_string(),
            };
            Finding::warn(
                Code::StrayWorktree,
                format!(
                    "worktree {} ({what}) is registered outside .worktrees/ — this tool cannot see it. Adopt it:  git -C {} worktree move {} {}/{}",
                    s.path, p.main_root, s.path, p.wt_root, s.slug
                ),
            )
        })
        .collect()
}

/// Gitignored, untracked files in MAIN that no `[[file]]` entry declares.
///
/// The only check here that runs against the repo rather than against the
/// config, and the reason is that every other one is judged BY the config: a
/// `.worktrees.toml` that stopped being true is invisible to all of them.
/// Detection otherwise happens exactly once, at `init` — see `Code::Undeclared`.
///
/// Repo-scoped (`place` stays `None`) so `doctor` on a project with fifteen
/// worktrees says it once, not fifteen times.
fn undeclared_findings(p: &Project, cfg: &ProjectConfig) -> Vec<Finding> {
    let (files, truncated) = init::undeclared(Path::new(&p.main_root), cfg);
    let mut out: Vec<Finding> = files
        .into_iter()
        .map(|c| {
            // The same split `hint_init` uses, and for the same reason (§12): a
            // missing `.env` breaks the build loudly on the next command, while a
            // missing credential builds fine and dies on a device days later.
            // Only the class that fails SILENTLY earns a warning.
            let (severity, what) = match c.kind {
                init::Kind::Credential => {
                    (Severity::Warn, "a credential, and it fails SILENTLY when missing")
                }
                init::Kind::Env => (Severity::Info, "gitignored and tracked nowhere"),
            };
            let msg = format!(
                "{} is {what} — no [[file]] entry declares it, so every worktree is missing it. \
                 Add it:  worktrees init --diff",
                c.rel
            );
            Finding::new(severity, Code::Undeclared, msg).at_path(c.rel)
        })
        .collect();
    // §9's promise: a bound that was HIT is reported, never swallowed. An empty
    // result from a truncated walk means "I did not look everywhere".
    //
    // Its own wording, NOT `init`'s `TRUNCATED`: that string ends "add anything
    // it missed by hand", where "it" is the config `init` just printed — a
    // referent that does not exist in a doctor report. It is also the one
    // `undeclared` finding that is not about a file, so it says so: a `--json`
    // consumer counting the code as a file count is off by one otherwise, and
    // `path: null` is the only other thing distinguishing it.
    if truncated {
        out.push(Finding::info(
            Code::Undeclared,
            "this scan stopped early (depth or size bound; hidden and vendor dirs are skipped), \
             so it is not a complete answer — a file it never reached would not be listed above.",
        ));
    }
    out
}

/// §5's prefix findings: the two project-scoped sources disagreeing, and — the
/// point of saying it out loud — WHICH one is in effect.
///
/// The legacy `.worktree-prefix` wins so that adding `[project] prefix` to a repo
/// that already has one renames nothing. That is the right default and the
/// surprising one: someone who writes `[project] prefix` expects it to take, and
/// nothing else in the repo would ever tell them it did not.
fn prefix_findings(p: &Project, cfg: &ProjectConfig) -> Vec<Finding> {
    let (Some(file), Some(project)) =
        (crate::project::prefix_file(&p.main_root), cfg.project.prefix.as_deref())
    else {
        return Vec::new();
    };
    // Compare what each source would RESOLVE to, not what it says: `Team.X` and
    // `team-x` are the same prefix once sanitized, and a finding about a
    // difference that changes no session name is noise.
    let (want, got) = (sanitize_prefix(&file), sanitize_prefix(project));
    if want == got {
        return Vec::new();
    }
    // WHICH one is in effect is a question about `p.prefix`, not about these two
    // strings: `$WORKTREES_PREFIX` outranks both project sources (§5). Saying
    // "the file wins" while every session is named from the env value sends the
    // reader hunting a bug that is not there.
    let env = std::env::var("WORKTREES_PREFIX").ok().filter(|s| !s.trim().is_empty());
    let winner = match &env {
        Some(v) => format!("$WORKTREES_PREFIX (`{v}`) outranks both"),
        None => format!("{} wins", init::PREFIX_FILE),
    };
    vec![Finding::warn(
        Code::PrefixMismatch,
        format!(
            "{} says `{want}` but [project] prefix says `{got}` — {winner}, so sessions are \
             named `{}-<slug>`. Delete {} to switch to the config (then: worktrees doctor, \
             to see which sessions are still running under the old name).",
            init::PREFIX_FILE,
            p.prefix,
            init::PREFIX_FILE
        ),
    )
    .at_path(init::PREFIX_FILE)]
}

/// The session half of the prefix hazard (§5): a place whose LIVE session is not
/// named what the current prefix renders.
///
/// Resolved through `live_session` — the same function `close` and `rm` use — so
/// this finding cannot claim a session those two would fail to find.
///
/// The pane list is fetched ONCE for the whole scan (`ls` prefetches for the
/// same reason): per place `live_session` is up to three tmux subprocesses, and
/// a project with fifteen places paid forty-five of them for a read-only report.
///
/// `places` is `(slug, dir)` rather than dirs, because `(main)` is in this scan
/// and its slug is not `basename(dir)`.
///
/// The remedy is a RENAME, never a close: `close X && open X` killed whatever
/// was running in the session, an agent mid-turn included. Only a session the
/// adoption rule proves is this place's (`adopt::moved_renames`) is offered
/// one, through the command that applies that rule; any other session was
/// adopted by pane cwd alone, and a session someone named by hand is not this
/// tool's to rename.
fn session_findings(p: &Project, places: &[(String, String)]) -> Vec<Finding> {
    let panes = tmux::PaneList::fetch();
    let renames = panes.as_ref().map(|pl| crate::adopt::planned(p, pl)).unwrap_or_default();
    let mut out = Vec::new();
    for (slug, dir) in places {
        let slug = slug.clone();
        let canonical = p.session_name(&slug);
        let Some(live) = live_session(p, &slug, dir, panes.as_ref()).filter(|s| *s != canonical)
        else {
            continue;
        };
        let remedy = if renames.iter().any(|(from, to)| *from == live && *to == canonical) {
            format!(
                "Rename it, closing nothing, with: worktrees projects add {}",
                crate::profile::shell_quote(&p.main_root)
            )
        } else {
            "It is not named like one of this place's sessions (or its new name is taken, or a pane \
             of it is elsewhere), so it is adopted by pane cwd and left as it is."
                .to_string()
        };
        out.push(
            Finding::warn(
                Code::SessionDrift,
                format!(
                    "live tmux session is `{live}`, but this repo's prefix now renders \
                     `{canonical}` — the running session is still found (by pane cwd), and the \
                     new name applies the next time it is opened. {remedy}"
                ),
            )
            .at_place(slug),
        );
    }
    out
}

/// §6's port findings for the places `doctor` was asked about.
///
/// Read-only and deliberately LOCK-FREE: taking the allocation lock here would
/// let a `doctor` (or, later, the app) block a `provision`, and the cost of a
/// torn read is a re-run rather than a wrong write.
fn port_findings(p: &Project, cfg: &ProjectConfig, targets: &[String]) -> Vec<Finding> {
    let Some(ports) = cfg.ports.as_ref() else { return Vec::new() };
    let scan = provision::scan(Path::new(&p.main_root), Path::new(p.wt_root_dir()));
    let mut out = Vec::new();
    for dir in targets {
        let slug = basename(dir);
        let wt = Path::new(dir);
        let env = provision::read_env(wt);
        let Some(slot) = env.as_ref().and_then(|(_, e)| e.slot) else {
            // §1.1 — an Error, and the loudest one in this module. A place with
            // no slot is not "portless": the consumer's dev script reads the
            // file's absence as "not a worktree" and takes the branch that
            // `pkill -9`s the main checkout's whole stack.
            let what = match env {
                Some(_) => format!("`{ENV_FILE}` here declares no WORKTREE_SLOT"),
                None => format!("no `{ENV_FILE}` here"),
            };
            out.push(
                Finding::error(
                    Code::NoSlot,
                    format!(
                        "{what} — this repo declares [ports], and a half-provisioned worktree is \
                         worse than none: scripts that key off that file will treat this as the \
                         MAIN checkout. Fix: worktrees provision {slug}"
                    ),
                )
                .at_place(slug.clone())
                .at_path(ENV_FILE),
            );
            continue;
        };
        // A slot that is present and unique still says nothing about whether the
        // file names every port. The `.worktree.env` files a project accumulated
        // BEFORE a service joined `[ports].base` lack that variable entirely —
        // and a consumer that reads an unset `WEBSITE_PORT` falls back to the
        // default, which is MAIN's port (§1.1 by drift instead of by absence).
        // Warn, not Error: the file is real, and `provision` rewrites it in place
        // keeping the slot it already has.
        let declared = env.as_ref().map(|(_, e)| &e.keys);
        let missing: Vec<String> = ports
            .base
            .keys()
            .map(|n| format!("{n}_PORT"))
            .filter(|v| !declared.is_some_and(|keys| keys.contains(v)))
            .collect();
        if !missing.is_empty() {
            out.push(
                Finding::warn(
                    Code::MissingPort,
                    format!(
                        "`{ENV_FILE}` here declares slot {slot} but not {} — anything reading \
                         {} falls back to its default, which is the MAIN checkout's port. \
                         Fix (the slot is kept): worktrees provision {slug}",
                        missing.join(", "),
                        if missing.len() == 1 { "it" } else { "them" }
                    ),
                )
                .at_place(slug.clone())
                .at_path(ENV_FILE),
            );
        }
        if let Some(other) = scan.other_claimant(slot, wt) {
            out.push(
                Finding::error(
                    Code::SlotConflict,
                    format!(
                        "slot {slot} is also claimed by {} — stop one of the two stacks and run: \
                         worktrees provision {slug} --reallocate",
                        other.display()
                    ),
                )
                .at_place(slug.clone())
                .at_path(ENV_FILE),
            );
        }
        for (name, port) in provision::slot_ports(ports, slot).unwrap_or_default() {
            if !provision::port_free(port) {
                // Info, never Error: the overwhelmingly likely binder is this
                // place's own running stack, which is the healthy state (the same
                // reasoning that keeps copy drift at Info).
                out.push(
                    Finding::info(
                        Code::PortBusy,
                        format!("{name}={port} is already bound — expected while this place's stack is up"),
                    )
                    .at_place(slug.clone()),
                );
            }
        }
    }
    out
}

/// The compose half of §6's "never move a name under a running stack" rule.
///
/// `provision` keeps the `COMPOSE_PROJECT_NAME` a place was started under, so a
/// changed `[compose] project` template leaves the file and the config
/// disagreeing — and that disagreement decides which containers `rm` tears down.
/// A Warn, not an Error: nothing is broken, and `--reallocate` is a deliberate
/// act the user may simply not have taken yet.
fn compose_findings(p: &Project, cfg: &ProjectConfig, targets: &[String]) -> Vec<Finding> {
    let Some(compose) = cfg.compose.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    for dir in targets {
        let slug = basename(dir);
        let Some(recorded) = provision::recorded_compose_project(Path::new(dir)) else { continue };
        let want = provision::compose_project_name(&compose.project, &p.prefix, &slug);
        if recorded != want {
            out.push(
                Finding::warn(
                    Code::ComposeDrift,
                    format!(
                        "{ENV_FILE} records COMPOSE_PROJECT_NAME={recorded}, but [compose] project \
                         now renders {want} — the recorded name is kept (it is what any running \
                         containers are called). Fix: stop that stack and run: worktrees provision \
                         {slug} --reallocate"
                    ),
                )
                .at_place(slug.clone())
                .at_path(ENV_FILE),
            );
        }
    }
    out
}

/// `doctor --json` follows the `ls --json` template: one compact line with its
/// own `schema_version`, every nullable field an explicit `null`.
fn emit_report(ui: &mut dyn Ui, report: &Report) {
    ui.plain(&serde_json::to_string(report).unwrap_or_default());
}

// ── status ───────────────────────────────────────────────────────────────────
/// `worktrees status <name> [--json]` — one place's health verdict.
///
/// GATHERING lives here (git + the declared store); the JUDGEMENT is
/// `health::assess`, which is pure. The app runs THIS function in-process
/// (`CaptureUi` + `--json`) and deserializes the line it emits, so the CLI and
/// the app can never disagree about what a verdict means.
///
/// ⚠ `WORKTREES_STATUS_NOW` (epoch seconds) overrides the clock. It is a TEST
/// SEAM, not user surface: `test/status.bats` has to age a just-made commit past
/// `STALE_SECS`, and `test/helpers/common.bash` unsets it in `common_setup` so a
/// leaked export cannot warp the rest of the suite. ONE `now` is resolved here
/// and threaded into BOTH `store::reconcile` and `assess` — two clocks would let
/// the lifecycle label and the verdict disagree about what time it is.
///
/// Exit: `0` a report was emitted (ANY verdict — this is a report, not a gate),
/// `1` usage / unknown / unregistered place. There is no exit-2 tier: that is
/// `doctor`'s findings contract, and a health verdict is not a finding.
pub fn cmd_status(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let mut json = false;
    let mut names: Vec<String> = Vec::new();
    let (opts, rest) = crate::argv::split_options(args);
    for a in opts {
        match a.as_str() {
            "--json" => json = true,
            s if s.starts_with('-') => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
            s => names.push(s.to_string()),
        }
    }
    names.extend(rest.iter().cloned());
    // Unlike `doctor`, a name is REQUIRED: a health report is about one place,
    // and "the whole project is at risk" is not a sentence this tool can mean.
    if names.len() != 1 {
        ui.error("usage: worktrees status <name> [--json]");
        return 1;
    }
    // Same env override as `ls --json` / `doctor --json`, so a JSON-mode caller
    // sets it once for every command.
    let json = json || std::env::var("WORKTREES_JSON").ok().as_deref() == Some("1");

    // Resolve exactly like `close` does — the slug DIR wins first (a worktree
    // literally named "main" is its own place), then bare `main` falls through
    // to the checkout, then the branch's holder worktree. `(main)` is a legal
    // target here (unlike `relink`/`doctor`'s resolve_place, which refuses it):
    // main is a place with a health story too, and it is the one place where
    // `behind` means "you need to pull". Bare `main` matters because unquoted
    // parens are a shell syntax error.
    let name = &names[0];
    let s = slugify(name);
    if name != "(main)" && (s.is_empty() || s == "." || s == "..") {
        ui.error(&format!("Invalid worktree name '{name}'."));
        return 1;
    }
    let slug = if name == "(main)" {
        "(main)".to_string()
    } else if Path::new(&format!("{}/{}", p.wt_root_dir(), s)).is_dir() {
        s
    } else if name == "main" {
        "(main)".to_string()
    } else if let Some(holder) = p.wt_for_branch(strip_origin(name)) {
        basename(&holder)
    } else {
        ui.error(&format!("No worktree '{s}' under .worktrees/. See: worktrees ls"));
        return 1;
    };

    let now = std::env::var("WORKTREES_STATUS_NOW")
        .ok()
        .and_then(|v| v.trim().parse::<i64>().ok())
        .unwrap_or_else(crate::sysclock::now_epoch);

    // ONE snapshot: every derived fact this report needs (divergence vs the base,
    // dirty count, last commit, tmux, the claude dir) is already computed there,
    // so there is no second git plumbing layer to drift out of sync with `ls`.
    let ls = p.ls();
    let Some(place) = ls.places.iter().find(|x| x.slug == slug) else {
        ui.error(&format!("No worktree '{slug}' under .worktrees/. See: worktrees ls"));
        return 1;
    };
    // An unregistered place has NO git facts (ls emits nulls). Mapping those to
    // zero would fabricate a clean, in-sync "parked" for a directory git has
    // never heard of — so refuse instead of inventing a verdict.
    if !place.registered {
        ui.error(&format!(
            "'{slug}' exists but is not a registered worktree — refusing. Clean it up: worktrees rm {slug}"
        ));
        return 1;
    }

    let store = crate::store::read_lenient(&p.main_root);
    let decl = store.places.get(&slug);
    // `ls --json` emits LIVE-ONLY lifecycle (model.rs) — recompute with the
    // declared state merged in, the same way the app does.
    let lifecycle_effective = crate::store::reconcile(decl, place.tmux_session.up, now);

    let base_ref = p.base_ref();
    let dir = place.path.as_str();
    let ahead = place.ahead.unwrap_or(0);
    let mut not_on_base: Vec<String> = Vec::new();
    let mut not_on_base_total = 0u32;
    let mut maybe_merged = 0u32;
    let mut true_unpushed: Option<u32> = None;
    // Only when there is something ahead to explain. A place with nothing on top
    // of the base pays three git spawns for three guaranteed-empty answers, and
    // this command is also the app's, run per click. Every failure below reads as
    // "nothing found", never as an error: a health report must still print.
    if ahead > 0 {
        if let Some(out) = git::git_out(dir, &["log", "--oneline", &format!("{base_ref}..HEAD")]) {
            let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
            not_on_base_total = lines.len() as u32;
            not_on_base = lines.iter().take(20).map(|l| l.to_string()).collect();
        }
        if let Some(out) = git::git_out(dir, &["cherry", &base_ref]) {
            maybe_merged = out.lines().filter(|l| l.starts_with("- ")).count() as u32;
        }
        if place.upstream.is_some() {
            // ⚠ A CONFIGURED upstream is not a RESOLVING one: `status
            // --porcelain=v2` reports `branch.<x>.merge`, so a branch set to
            // track origin/feat-x that has never been pushed still names an
            // upstream here while `@{u}` does not resolve. Reading that failure
            // as "all of them unpushed" is the honest answer — the alternative
            // is telling the user their work is "all pushed — safe" to a ref
            // that does not exist.
            true_unpushed = Some(
                git::git_out(dir, &["rev-list", "--count", "@{u}..HEAD"])
                    .and_then(|v| v.trim().parse::<u32>().ok())
                    .unwrap_or(not_on_base_total),
            );
        }
    }

    let facts = crate::health::HealthFacts {
        slug: slug.clone(),
        branch: place.branch.clone(),
        base: base_ref.clone(),
        created_epoch: place.created_epoch.filter(|e| *e > 0),
        last_commit_epoch: place.last_commit_epoch,
        last_commit_subject: place.last_commit_subject.clone(),
        last_opened_epoch: decl.and_then(|d| d.last_opened_epoch),
        last_worked_epoch: decl.and_then(|d| d.last_worked_epoch),
        claude_last_epoch: place
            .claude_session_dir
            .as_deref()
            .and_then(crate::health::claude_last_epoch),
        dirty_files: place.dirty_files.unwrap_or(0),
        ahead,
        behind: place.behind.unwrap_or(0),
        upstream: place.upstream.clone(),
        tmux_up: place.tmux_session.up,
        lifecycle_effective,
        note: decl.and_then(|d| d.note.clone()),
        title: decl.and_then(|d| d.title.clone()),
        not_on_base,
        not_on_base_total,
        true_unpushed,
        maybe_merged,
    };

    let clock = crate::sysclock::SysClock::detect();
    let (verdict, reasons) = crate::health::assess(&facts, now, &|e| clock.fmt_date(e));
    let report = crate::health::Report {
        schema_version: crate::health::SCHEMA_VERSION,
        verdict,
        reasons,
        facts,
    };

    if json {
        // Same template as `doctor --json` / `ls --json`: ONE compact line.
        ui.plain(&serde_json::to_string(&report).unwrap_or_default());
        return 0;
    }
    emit_status_human(ui, &report, &clock, now);
    0
}

/// The human face of `status`: the verdict, then why, then the receipts.
fn emit_status_human(
    ui: &mut dyn Ui,
    r: &crate::health::Report,
    clock: &crate::sysclock::SysClock,
    now: i64,
) {
    let f = &r.facts;
    let headline = match r.verdict.as_str() {
        "active" => "active",
        "parked" => "parked",
        "at-risk" => "work at risk",
        _ => "cold",
    };
    ui.header(&format!("{} — {headline}", f.title.as_deref().unwrap_or(&f.slug)));
    for reason in &r.reasons {
        ui.info(reason);
    }
    // A verdict with nothing to explain still deserves a sentence — an empty gap
    // under the header reads as a report that failed to run.
    if r.reasons.is_empty() {
        ui.info(match r.verdict.as_str() {
            "active" => "touched recently — this is live work.",
            "cold" => "no session, nothing uncommitted, nothing ahead of the base — nothing here is unique to this worktree.",
            _ => "nothing to report.",
        });
    }

    // Aligned label/value facts. `when` renders "date (age)" for the epochs, so
    // a reader never has to subtract two dates in their head.
    let when = |e: Option<i64>| match e {
        Some(e) if e > 0 => format!("{} ({} ago)", clock.fmt_date(e), clock.ago(e, now)),
        _ => "-".to_string(),
    };
    let mut row = |label: &str, value: String| ui.plain(&format!("  {label:<14}{value}"));
    row("branch", f.branch.clone().unwrap_or_else(|| "(detached)".into()));
    row("created", when(f.created_epoch));
    row(
        "last commit",
        match (&f.last_commit_epoch, &f.last_commit_subject) {
            (Some(_), Some(s)) => format!("{}  {s}", when(f.last_commit_epoch)),
            _ => when(f.last_commit_epoch),
        },
    );
    // Whichever of the two claude signals is newer — "when did anything think in
    // here", which is not the same question as "when was this opened".
    row("last claude", when(f.claude_last_epoch.max(f.last_worked_epoch)));
    row("last entered", when(f.last_opened_epoch));
    row("uncommitted", f.dirty_files.to_string());
    row("ahead", format!("{} not on {}", f.ahead, f.base));
    // Named "base moved", never "behind": the number describes the base, not a
    // failing of this worktree, and the verdict above never counted it.
    row("base moved", format!("{} (informational)", f.behind));
    row(
        "upstream",
        match (&f.upstream, f.true_unpushed) {
            (Some(u), Some(k)) if k > 0 => format!("{u} ({k} not pushed)"),
            (Some(u), _) => u.clone(),
            (None, _) => "none — nothing pushed".to_string(),
        },
    );
    row("session", if f.tmux_up { "up".into() } else { "down".to_string() });
    row("lifecycle", f.lifecycle_effective.clone());
    if let Some(n) = f.note.as_deref().filter(|n| !n.is_empty()) {
        row("note", n.to_string());
    }

    if !f.not_on_base.is_empty() {
        ui.plain("");
        ui.plain(&format!("  commits not on {}:", f.base));
        for line in &f.not_on_base {
            ui.plain(&format!("    {line}"));
        }
        let shown = f.not_on_base.len() as u32;
        if f.not_on_base_total > shown {
            ui.plain(&format!("    …and {} more", f.not_on_base_total - shown));
        }
    }
}

// ── init — the suggestion flow (proposal §9) ─────────────────────────────────

/// `worktrees init [--print] [--diff] [-y] [--force]`.
///
/// Prints the `.worktrees.toml` this repo would get and asks. **Writes nothing
/// without confirmation** — and `CaptureUi::confirm` always answers no, so a
/// programmatic caller (the app, a script) safely declines rather than having a
/// config appear under it.
///
/// `--diff` is the re-run: over an existing config it emits only the `[[file]]`
/// stanzas that config is MISSING. Without it there is no second look at all —
/// this command refuses to run over an existing file, and `--force` re-renders
/// from scratch, which destroys every hand-written `mode = "copy"` and every
/// comment explaining why. Never writing is the point: the fragment goes to
/// stdout for a human to paste.
pub fn cmd_init(p: &Project, ui: &mut dyn Ui, args: &[String]) -> i32 {
    let (mut yes, mut force, mut print_only, mut diff) = (false, false, false, false);
    for a in args {
        match a.as_str() {
            "-y" | "--yes" => yes = true,
            // `--force` also skips the prompt: it is the "I know what I want"
            // flag, and asking after it would be theatre.
            "--force" => {
                force = true;
                yes = true;
            }
            "--print" | "--dry-run" => print_only = true,
            "--diff" => diff = true,
            s => {
                ui.error(&format!("Unknown flag: {s}"));
                return 1;
            }
        }
    }

    if diff {
        // Refused, not ignored — the same guard shape as `doctor --config-only
        // <name>`. `--diff` writes nothing and already prints to stdout, so
        // every one of these is incoherent with it; `--diff --force` in
        // particular reads as "rewrite the config with the diff applied", and
        // swallowing a destructive flag is the silent skip this codebase does
        // not do.
        if force || yes || print_only {
            ui.error("--diff prints the entries your config is missing; it never writes, so --force, -y and --print do not apply.");
            return 1;
        }
        return init_diff(p, ui);
    }

    let existing = Path::new(&p.main_root).join(projcfg::CONFIG_FILE);
    if existing.exists() && !force && !print_only {
        ui.error(&format!(
            "{} already exists — refusing to overwrite it. Edit it by hand, or: worktrees init --force",
            projcfg::CONFIG_FILE
        ));
        return 1;
    }

    let facts = init::probe(Path::new(&p.main_root), Path::new(p.wt_root_dir()));
    let sug = init::detect(&facts);
    let text = init::render(&sug);
    // The round-trip, enforced at runtime and not only in the unit test: nothing
    // this tool cannot itself read is ever written. `init.rs` keeps every
    // candidate it cannot declare commented out, so reaching this is a bug in the
    // emitter rather than a property of the repo.
    if let Err(e) = projcfg::parse(&text) {
        ui.error(&format!("internal: the generated config does not parse ({e}) — please report this"));
        return 1;
    }

    if sug.is_empty() {
        // `--print` still emits the FILE: its stdout is being redirected into
        // `.worktrees.toml`, and two lines of prose there is precisely the broken
        // config `new` and `doctor` refuse. An all-comments file parses clean.
        if print_only {
            print_config(ui, &text, sug.truncated);
            return 0;
        }
        // Asked for, not merely offered: `-y`/`--force` carries consent, so write
        // the all-comments template and fall through to the normal write path.
        //
        // This case is the one the app's "Write .worktrees.toml" button exists
        // for. That button was added for a repo with no credential files, no
        // ports and no compose — the exact repo the To-do sends you here about —
        // and it reached this branch, got exit 0 with nothing written, and
        // reported success: the button greyed out, came back, and nothing had
        // happened. The sheet's own hint promises "a documented template that
        // changes no behaviour until you fill it in", which is precisely what
        // `--print` emits three lines above. The UI half shipped without the
        // core half.
        //
        // Without consent nothing changes: "this repo needs no config" is a
        // healthy answer, not a failure, so a bare `init` still exits 0 having
        // written nothing — it just now says how to get the template anyway,
        // because being told "nothing to configure" and wanting one anyway was
        // previously a dead end outside `--print`.
        if !yes {
            ui.info("Nothing to configure — no gitignored credential file, no compose stack publishing ports.");
            ui.info(&format!(
                "A repo with no {} behaves exactly as it does today. Re-run this after adding one, \
                 or write the documented template anyway: worktrees init -y",
                projcfg::CONFIG_FILE
            ));
            if sug.truncated {
                ui.warn(TRUNCATED);
            }
            return 0;
        }
    }

    // `--print` emits the FILE and nothing else — no header, no commentary — so
    // `worktrees init --print > .worktrees.toml` is a working move rather than a
    // trap that captures a banner into the config.
    if print_only {
        print_config(ui, &text, sug.truncated);
        return 0;
    }
    ui.header(&format!("{} for {}", projcfg::CONFIG_FILE, basename(&p.main_root)));
    for line in text.lines() {
        ui.plain(line);
    }
    describe(ui, &sug);
    if !yes && !ui.confirm(&format!("Write {}? [y/N] ", projcfg::CONFIG_FILE)) {
        ui.info("Nothing written.");
        return 0;
    }
    match init::write_config(Path::new(&p.main_root), &text) {
        Ok(path) => ui.info(&format!("wrote {}", path.display())),
        Err(e) => {
            ui.error(&format!("cannot write {}: {e}", projcfg::CONFIG_FILE));
            return 1;
        }
    }
    // §9's last row: every worktree that already exists predates this config, and
    // without relink they all stay stranded — the exact bug §1.2 describes.
    if !sug.stale_places.is_empty() {
        ui.warn(&format!(
            "{} existing worktree(s) are missing at least one declared file: {}",
            sug.stale_places.len(),
            sug.stale_places.join(", ")
        ));
        ui.info("Repair them now:  worktrees relink --all     (then check: worktrees doctor)");
    }
    if sug.ports.is_some() {
        ui.info("Allocate port slots:  worktrees provision --all");
    }
    ui.info("Commit it — this is project structure, like docker-compose.yml.");
    0
}

/// `worktrees init --diff` — the second look the flow never had.
///
/// Stdout carries the appendable fragment and NOTHING else, on the same rule as
/// `--print`: `worktrees init --diff >> .worktrees.toml` has to be a working
/// move rather than a trap that captures a banner into the config. Every line of
/// prose goes to stderr through `warn_aside`/`info`.
///
/// Writes nothing. `--force` is the only thing that rewrites this file, and it
/// rewrites it wholesale; the entries here are the half a human must place —
/// each one may need `mode = "copy"`, and nothing on disk knows which.
fn init_diff(p: &Project, ui: &mut dyn Ui) -> i32 {
    let cfg = match load_project_config(p, ui) {
        Ok(c) => c,
        Err(code) => return code,
    };
    // Nothing to diff AGAINST: the answer to "what is missing from your config"
    // when there is no config is the whole config, which is what `--print` emits.
    let Some((cfg, _)) = cfg else {
        ui.warn_aside(&format!(
            "No {} in this repo — printing the whole file instead of a diff.",
            projcfg::CONFIG_FILE
        ));
        return cmd_init(p, ui, &["--print".to_string()]);
    };

    let (found, truncated) = init::undeclared(Path::new(&p.main_root), &cfg);
    let (files, rejected) = init::declarable(found);
    if files.is_empty() && rejected.is_empty() {
        ui.info(&format!("{} declares every gitignored file found here.", projcfg::CONFIG_FILE));
        if truncated {
            ui.warn_aside(TRUNCATED);
        }
        return 0;
    }

    let text = init::render_undeclared(&files, &rejected);
    // The same round-trip guard `cmd_init` applies to a whole file: a fragment
    // this tool cannot itself read must never be handed to someone to paste.
    if let Err(e) = projcfg::parse(&text) {
        ui.error(&format!("internal: the generated fragment does not parse ({e}) — please report this"));
        return 1;
    }
    for line in text.lines() {
        ui.plain(line);
    }
    // Only when something is actually appendable. With every candidate rejected
    // the fragment is all comments, and "0 undeclared entries. Append to…" both
    // undercounts (the rejected paths ARE undeclared) and points at nothing.
    if let n @ 1.. = files.len() {
        let noun = if n == 1 { "entry" } else { "entries" };
        ui.warn_aside(&format!(
            "{n} undeclared {noun}. Append to {}, set mode = \"copy\" on anything a script \
             rewrites at runtime, then:  worktrees relink --all",
            projcfg::CONFIG_FILE
        ));
    }
    if !rejected.is_empty() {
        ui.warn_aside(&format!(
            "{} found file(s) cannot be declared — the config refuses the path. They are in the \
             fragment, commented out, with the reason.",
            rejected.len()
        ));
    }
    if truncated {
        ui.warn_aside(TRUNCATED);
    }
    0
}

/// The walk hit a bound. §9's promise is that this is REPORTED, never swallowed
/// — which is why it survives `--print`, where every other line of prose does not.
const TRUNCATED: &str =
    "The search stopped early (depth or size bound; hidden and vendor dirs are skipped) — add anything it missed by hand.";

/// `--print`: the file on stdout, and nothing else on stdout. The truncation
/// warning is the one thing still worth saying, so it goes to stderr rather than
/// nowhere — a caller redirecting stdout still sees it, and the file stays valid.
fn print_config(ui: &mut dyn Ui, text: &str, truncated: bool) {
    for line in text.lines() {
        ui.plain(line);
    }
    if truncated {
        ui.warn_aside(TRUNCATED);
    }
}

/// The human commentary that does NOT belong inside the file: why each section
/// showed up, and what the tool could not read.
fn describe(ui: &mut dyn Ui, sug: &init::Suggestion) {
    ui.plain("");
    match sug.credentials() {
        0 => {}
        1 => ui.warn(
            "1 of these is a credential — it fails SILENTLY when missing (that is the whole reason for this file).",
        ),
        n => ui.warn(&format!(
            "{n} of these are credentials — they fail SILENTLY when missing (that is the whole reason for this file)."
        )),
    }
    if let Some(ports) = &sug.ports {
        match &ports.commented {
            Some(why) => ui.warn(&format!("[ports] is commented out: {why}.")),
            None => ui.info(&format!("[ports] numbers were read out of {}. Check them.", ports.source)),
        }
    }
    if let Some(prefix) = &sug.prefix {
        ui.info(&format!(
            "[project] prefix = \"{prefix}\" was transcribed from {} — which still wins, so nothing is renamed. Delete that file to switch over.",
            init::PREFIX_FILE
        ));
    }
    // Found, and not declarable: §4 refuses these paths for the WHOLE config, so
    // the file lists them commented out. Said out loud too — a credential nobody
    // knows about is the failure this whole flow is for.
    if !sug.rejected.is_empty() {
        ui.warn(&format!(
            "{} found file(s) cannot be declared — the config refuses the path. They are in the file, commented out, with the reason.",
            sug.rejected.len()
        ));
    }
    if sug.truncated {
        ui.warn(TRUNCATED);
    }
}

/// §9's passive nudge, from `new`. One line, ONCE — see `init.rs`'s marker
/// comment for where "once" lives and why.
///
/// ⚠ Only the CREDENTIAL class counts here, not every `.env*`. `init` still
/// suggests both (§9's table has two file rows), but the nudge is unsolicited
/// output on a hot path, and it has to clear a higher bar than "this is a Node
/// repo". The credential class is the one §1.2 is actually about: a missing
/// `.env` breaks the build loudly on the next command, while a missing
/// `google-services.json` builds fine and dies silently on a device days later.
fn hint_init(p: &Project, ui: &mut dyn Ui) {
    let files: Vec<init::Candidate> = init::probe_files(Path::new(&p.main_root))
        .into_iter()
        .filter(|c| c.kind == init::Kind::Credential)
        .collect();
    let n = files.len();
    if n == 0 {
        return;
    }
    // Digested over exactly what the hint REPORTS, so gaining an unrelated
    // `.env.local` does not re-nag with a line that says nothing new.
    let digest = init::digest(&files);
    if init::hint_seen(Path::new(&p.main_root), &digest) {
        return;
    }
    let (noun, verb) = if n == 1 { ("file", "is") } else { ("files", "are") };
    ui.warn(&format!(
        "hint: {n} untracked credential {noun} in main {verb} not linked into this worktree — run 'worktrees init'"
    ));
    init::record_hint(Path::new(&p.main_root), &digest);
}

#[cfg(test)]
mod tests {
    /// A named Claude resume is `--resume '<id>'` from the launch, so the
    /// configured resume words (`-r`, which opens the picker) are NOT added
    /// beside it; with no id they are, as before.
    #[test]
    fn a_named_claude_resume_adds_no_bare_resume_word() {
        assert_eq!(resume_words("claude", "/x", Some("11111111-1111-4111-8111-111111111111")), "claude");
        assert_eq!(resume_words("claude", "/x", None), resume_command("claude", "/x"));
    }

    /// What removing a project would leave running: each place's own session
    /// (an adopted one included), its provider sidecars, and the agent each
    /// runs — and nothing of another place's or of no place's.
    #[test]
    fn live_places_names_every_session_of_every_place_with_its_agent() {
        use super::{live_places_in, LiveSession, Project};
        let p = Project::for_test("/u/proj");
        let places: Vec<(String, String)> =
            vec![("(main)".into(), "/u/proj".into()), ("lane".into(), "/u/proj/.worktrees/lane".into()), ("idle".into(), "/u/proj/.worktrees/idle".into())];
        let panes = crate::tmux::PaneList::from_rows(
            [
                ("old-(main)", "/u/proj", "2.1.309"),
                ("proj-lane", "/u/proj/.worktrees/lane", "zsh"),
                ("proj-lane~agent~codex", "/u/proj/.worktrees/lane", "codex"),
                ("proj-lane~term", "/u/proj/.worktrees/lane", "zsh"),
                ("stranger", "/elsewhere", "2.1.309"),
            ]
            .iter()
            .map(|(s, d, c)| (s.to_string(), d.to_string(), c.to_string()))
            .collect(),
        );
        let row = |slug: &str, session: &str, agent: Option<&'static str>| LiveSession { slug: slug.into(), session: session.into(), agent };
        assert_eq!(
            live_places_in(&p, &places, &panes, "claude"),
            vec![row("(main)", "old-(main)", Some("claude")), row("lane", "proj-lane", None), row("lane", "proj-lane~agent~codex", Some("codex"))]
        );
        assert!(live_places_in(&p, &places, &crate::tmux::PaneList::from_rows(Vec::new()), "claude").is_empty());
    }

    /// `launched_by` follows the LAST launch: a device's stamp, then a launch
    /// with no serve caller clears it (a CLI relaunch must not keep counting as
    /// the device's lane, or keep its narrowed reach). And a launch with
    /// nothing to record in a place that records nothing writes no store at
    /// all, the profile stamp's rule.
    #[test]
    fn a_launch_stamp_follows_the_last_launch_and_writes_nothing_needless() {
        use crate::authz::{Device, DeviceId, PrincipalId};
        use crate::store::{read_lenient, By, LaunchedBy};
        let d = std::env::temp_dir().join(format!("wt-ops-stamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let root = d.to_string_lossy().into_owned();
        let store = d.join(".worktrees.places.json");

        super::stamp_launch(&root, "lane", None).unwrap();
        assert!(!store.exists(), "nothing to record, nothing to clear: no store write");

        let phone = LaunchedBy {
            by: By { principal: PrincipalId::new("bob"), device: Device::Paired(DeviceId::new("bob-phone")) },
            cross_project: Some("off".into()),
        };
        super::stamp_launch(&root, "lane", Some(&phone)).unwrap();
        assert_eq!(read_lenient(&root).places["lane"].launched_by.as_ref(), Some(&phone));
        // Every `store::edit` moves `updated_epoch` to now; pin it far in the
        // past, and a rewrite shows.
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&store).unwrap()).unwrap();
        v["updated_epoch"] = serde_json::json!(1);
        std::fs::write(&store, v.to_string()).unwrap();
        super::stamp_launch(&root, "lane", Some(&phone)).unwrap();
        assert_eq!(read_lenient(&root).updated_epoch, Some(1), "an unchanged stamp is not rewritten");

        super::stamp_launch(&root, "lane", None).unwrap();
        assert_eq!(read_lenient(&root).places["lane"].launched_by, None, "a launch with no serve caller clears it");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nested_projects_are_flagged_from_both_sides_only() {
        use crate::registry::{Entry, Registry};
        let e = |root: &str, name: &str| Entry { root: root.into(), name: name.into(), ..Default::default() };
        let reg = Registry {
            projects: vec![e("/w/outer", "outer"), e("/w/outer/vendor/inner", "inner"), e("/w/other", "other")],
            ..Default::default()
        };
        for root in ["/w/outer", "/w/outer/vendor/inner"] {
            let f = super::nested_findings(root, &reg);
            assert_eq!(f.len(), 1, "{root}");
            assert_eq!(f[0].code, crate::diag::Code::NestedProject);
            assert!(f[0].message.contains("'inner'") && f[0].message.contains("'outer'"), "{}", f[0].message);
        }
        let f = super::nested_findings("/w/outer", &reg);
        assert!(!f[0].message.contains("/w/outer/vendor"), "no other project's root: {}", f[0].message);
        // A private other side is not even named.
        let mut reg = reg;
        reg.projects[1].private = true;
        let f = super::nested_findings("/w/outer", &reg);
        assert!(!f[0].message.contains("inner") && f[0].message.contains("another registered project"), "{}", f[0].message);
        assert!(super::nested_findings("/w/other", &reg).is_empty());
        assert!(super::nested_findings("/w/unregistered", &reg).is_empty());
    }

    #[test]
    fn two_places_that_render_one_session_name_are_flagged() {
        use crate::registry::{Entry, Registry};
        let e = |root: &str, name: &str| Entry { root: root.into(), name: name.into(), ..Default::default() };
        let mut reg = Registry { projects: vec![e("/w/app", "app"), e("/w/app-x", "app-x")], ..Default::default() };
        let pair = |n: &str, s: &str| (n.to_string(), s.to_string());
        let mine = [pair("app-(main)", "(main)"), pair("app-x-feat", "x-feat")];
        let theirs = |feat: &str| Some(("app-x".to_string(), vec![pair("app-x-(main)", "(main)"), pair(&format!("app-x-{feat}"), feat)]));
        let f = super::name_collision_findings("/w/app", "app", &mine, &reg, |_| theirs("feat"));
        assert_eq!(f.len(), 1);
        assert!(f[0].message.contains("'x-feat'") && f[0].message.contains("`app-x-feat`") && f[0].message.contains("'app-x'"), "{}", f[0].message);
        assert!(!f[0].message.contains("/w/"), "no root: {}", f[0].message);
        // Overlapping prefixes with no clash say nothing.
        assert!(super::name_collision_findings("/w/app", "app", &mine, &reg, |_| theirs("other")).is_empty());
        reg.projects[1].private = true;
        let f = super::name_collision_findings("/w/app", "app", &mine, &reg, |_| theirs("feat"));
        assert!(!f[0].message.contains("'app-x'") && f[0].message.contains("another registered project"), "{}", f[0].message);
        assert!(super::name_collision_findings("/w/none", "app", &mine, &reg, |_| theirs("feat")).is_empty());
    }

    #[test]
    fn a_shared_prefix_among_registered_projects_is_flagged() {
        use crate::registry::{Entry, Registry};
        let e = |root: &str, name: &str| Entry { root: root.into(), name: name.into(), ..Default::default() };
        let reg = Registry {
            projects: vec![e("/w/one/app", "app"), e("/w/two/app", "app-2"), e("/w/other", "other")],
            ..Default::default()
        };
        let prefix_of = |r: &str| Some(if r.ends_with("/app") { "app" } else { "other" }.to_string());
        let f = super::prefix_collision_findings("/w/one/app", "app", &reg, prefix_of);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].code, crate::diag::Code::PrefixCollision);
        assert!(f[0].message.contains("'app-2'"), "{}", f[0].message);
        assert!(!f[0].message.contains("/w/two"), "no root: {}", f[0].message);
        let mut private = reg.clone();
        private.projects[1].private = true;
        let f = super::prefix_collision_findings("/w/one/app", "app", &private, prefix_of);
        assert!(!f[0].message.contains("app-2") && f[0].message.contains("another registered project"), "{}", f[0].message);
        assert!(super::prefix_collision_findings("/w/other", "other", &reg, prefix_of).is_empty());
        // Unregistered: not in the namespace, nothing said.
        assert!(super::prefix_collision_findings("/w/x/app", "app", &reg, prefix_of).is_empty());
    }

    use super::*;

    /// "Keep only X" acts on what runs NOW: X gone, or an agent nobody was
    /// shown, closes nothing.
    #[test]
    fn keep_plan_closes_only_what_the_person_was_shown() {
        let here = |r: &[(&str, &'static str)]| r.iter().map(|(n, p)| (n.to_string(), *p)).collect::<Vec<_>>();
        let two = here(&[("r-lane", "claude"), ("r-lane~agent~codex", "codex")]);
        let plan = |h: &[(String, &'static str)], keep: &str, closes: &[&str]| {
            keep_plan(h, keep, &closes.iter().map(|c| c.to_string()).collect::<Vec<_>>(), |n| n.starts_with("r-lane"))
        };
        assert_eq!(plan(&two, "claude", &["codex"]), Ok(vec![two[1].clone()]));
        assert_eq!(plan(&two, "codex", &["claude"]), Ok(vec![two[0].clone()]));
        assert!(plan(&two[1..], "claude", &["codex"]).unwrap_err().starts_with("Claude is not running here any more"));
        let mut three = two.clone();
        three.push(("r-lane~agent~pi".into(), "pi"));
        assert!(plan(&three, "claude", &["codex"]).unwrap_err().contains("which was not on screen"));
        assert!(plan(&here(&[("r-lane", "claude"), ("mine", "codex")]), "claude", &["codex"]).unwrap_err().contains("'mine'"));
        assert_eq!(plan(&two[..1], "claude", &["codex"]), Ok(vec![]), "the other is gone already");
    }

    use std::process::Command;

    /// Agent guidance is for worktrees-managed repos only (decision,
    /// 2026-09-30). Every bats `new` makes its repo managed, so the unmanaged
    /// side — `(main)` launched in a repo with no place and no
    /// `.worktrees.toml` — is pinned here. It returns before any file is
    /// materialised, so the developer's data dir is never touched.
    #[test]
    fn an_unmanaged_repo_gets_no_guidance_even_with_it_on() {
        let base = std::env::temp_dir().join(format!("wt-ops-unmanaged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let git = |args: &[&str]| {
            assert!(std::process::Command::new("git").args(["-c", "user.email=t@t", "-c", "user.name=t", "-C"]).arg(&base).args(args).status().unwrap().success());
        };
        git(&["init", "-q"]);
        git(&["commit", "-q", "--allow-empty", "-m", "init"]);
        let p = Project::discover(&base).expect("a repo");
        assert!(!crate::guidance::is_managed(&p));
        let mut ui = crate::ui::CaptureUi::default();
        let launch = crate::profile::AiLaunch::plain("claude");
        assert!(guidance_for(&p, &mut ui, &p.main_root, &launch).is_empty());
        // …and the same repo with a `.worktrees.toml` IS managed.
        std::fs::write(base.join(".worktrees.toml"), "# setup\n").unwrap();
        assert!(crate::guidance::is_managed(&p));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The prompt plugin is Claude's alone: no other harness, no plain
    /// shell, and never the fail-closed launch, whose command is not the
    /// harness — each returns before any probe.
    #[test]
    fn only_a_claude_launch_gets_the_prompt_plugin() {
        for cmd in ["codex", "pi", "kimi", "", "printf 'profile x is broken' >&2"] {
            assert!(prompt_hook_for(&crate::profile::AiLaunch::plain(cmd)).is_empty(), "{cmd:?}");
        }
    }

    /// The prompt names no directory: the planning-with-files skill decides
    /// where its files live, and the reader resolves every layout it uses. The
    /// one `.planning/` it may mention is the brief, which the app writes.
    #[test]
    fn plan_prompt_names_no_directory() {
        let without_brief = PLAN_PROMPT.replace(".planning/brief.md", "");
        assert!(!without_brief.contains(".planning"), "PLAN_PROMPT names a planning directory: {PLAN_PROMPT}");
        assert!(!PLAN_PROMPT.contains("<slug>"), "PLAN_PROMPT names a plan slug: {PLAN_PROMPT}");
        assert!(!without_brief.contains('/'), "PLAN_PROMPT carries a path: {PLAN_PROMPT}");
    }

    /// A trailing newline would SUBMIT the prompt the moment it is pasted —
    /// `tmux::paste_to_ai` adds none precisely so the user presses Enter.
    #[test]
    fn plan_prompt_has_no_trailing_newline() {
        assert!(!PLAN_PROMPT.ends_with('\n') && !PLAN_PROMPT.ends_with('\r'));
        assert!(!PLAN_PROMPT.contains('\n'), "PLAN_PROMPT is one line of fixed text");
    }

    /// The ask-main prompt is one line with exactly one hole, and the hole is
    /// the only thing that varies: the filled prompt is still one line.
    #[test]
    fn plan_update_prompt_is_one_line_with_one_slug_hole() {
        assert!(!PLAN_UPDATE_PROMPT.contains('\n') && !PLAN_UPDATE_PROMPT.contains('\r'));
        assert_eq!(PLAN_UPDATE_PROMPT.matches("{slug}").count(), 1);
        let filled = plan_update_prompt("plan-ask-main").unwrap();
        assert!(filled.contains("the place plan-ask-main."), "{filled}");
        assert!(!filled.contains('{') && !filled.ends_with('\n') && !filled.contains('\n'));
        // Main may write the brief and nothing else in the lane's tree.
        assert!(filled.contains(".planning/brief.md") && filled.contains("touch nothing else"));
    }

    /// The slug lands in another agent's prompt, so only a plain directory
    /// name is accepted — never escaped, refused.
    #[test]
    fn plan_update_prompt_refuses_a_slug_that_is_not_a_plain_name() {
        for bad in ["", "(main)", "a b", "a\nb", "a/b", "..", ".hidden", "x\"; rm", "é"] {
            assert!(plan_update_prompt(bad).is_none(), "accepted {bad:?}");
        }
        for ok in ["fix-1", "ui_tweaks", "v0.42.0"] {
            assert!(plan_update_prompt(ok).is_some(), "refused {ok:?}");
        }
        assert!(plan_update_prompt(&"a".repeat(129)).is_none());
    }

    /// A live Claude whose session file does not parse is a doctor warning
    /// that names the file and the parse error, and whose remedy is a restart:
    /// the file is Claude Code's, never ours to edit.
    #[test]
    fn doctor_names_an_unreadable_session_file_and_says_restart_never_edit() {
        let u = crate::agent::UnreadableProbe {
            path: "/nowhere/.claude/sessions/5389.json".into(),
            pid: 5389,
            error: "EOF while parsing an object at line 1 column 200".into(),
            mtime: None,
        };
        let lines = unreadable_session_lines(std::slice::from_ref(&u));
        assert_eq!(lines.len(), 1, "{lines:?}");
        let l = &lines[0];
        assert!(l.contains("/nowhere/.claude/sessions/5389.json"), "{l}");
        assert!(l.contains("pid 5389"), "{l}");
        assert!(l.contains("EOF while parsing an object at line 1 column 200"), "the parse error: {l}");
        assert!(l.contains("/exit"), "the remedy is a restart: {l}");
        assert!(l.contains("never edit"), "{l}");
        assert!(unreadable_session_lines(&[]).is_empty(), "nothing to say, no claude block");
    }

    #[test]
    fn worse_rc_is_order_independent_and_ranks_a_hard_failure_above_findings() {
        // THE bug: last-nonzero-wins made [1, 2] exit 2 and [2, 1] exit 1, so the
        // class depended on how `--all` sorted the directory.
        assert_eq!(worse_rc(worse_rc(0, 1), 2), 1);
        assert_eq!(worse_rc(worse_rc(0, 2), 1), 1);
        // clean stays clean; findings survive a clean neighbour
        assert_eq!(worse_rc(0, 0), 0);
        assert_eq!(worse_rc(worse_rc(0, 0), 2), 2);
        assert_eq!(worse_rc(worse_rc(0, 2), 0), 2);
        // an unrecognized nonzero is a hard failure, never downgraded to findings
        assert_eq!(worse_rc(2, 7), 7);
        assert_eq!(worse_rc(7, 2), 7);
    }

    #[test]
    fn worse_rc_ranks_a_needs_confirmation_stop_below_everything_nonzero() {
        // `close a b` where one name breaks (1) and the other stops to ask (4):
        // the caller must see the breakage whichever order they were walked in.
        let ask = crate::diag::EXIT_NEEDS_CONFIRM;
        assert_eq!(worse_rc(worse_rc(0, ask), 1), 1);
        assert_eq!(worse_rc(worse_rc(0, 1), ask), 1);
        assert_eq!(worse_rc(worse_rc(0, ask), 2), 2);
        // …but it still outranks a clean neighbour: the question must survive.
        assert_eq!(worse_rc(worse_rc(0, 0), ask), ask);
        assert_eq!(worse_rc(worse_rc(0, ask), 0), ask);
    }

    /// A repo of the test's own under the temp dir, with one commit on `main`.
    /// Signing is switched off: a developer's global `commit.gpgsign` would
    /// otherwise make the fixture depend on a key agent.
    fn scratch_repo(tag: &str) -> std::path::PathBuf {
        let base = std::env::temp_dir().join(format!("wt-ops-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let base = std::fs::canonicalize(&base).unwrap();
        git_in(&base, &["init", "-q", "-b", "main"]);
        git_in(&base, &["commit", "-q", "--allow-empty", "-m", "init"]);
        base
    }

    fn git_in(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false", "-C"])
            .arg(dir)
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    }

    type Cmd = fn(&Project, &mut dyn Ui, &[String]) -> i32;

    fn run_cmd(p: &Project, f: Cmd, args: &[&str]) -> (i32, String) {
        let mut ui = crate::ui::CaptureUi::default();
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let rc = f(p, &mut ui, &args);
        (rc, ui.lines.join("\n"))
    }

    /// R3: `--` ends a parser's options, so whatever follows it is DATA, even
    /// spelled exactly like a flag the parser knows. Every case is refused BY
    /// NAME — which only happens if the parser took it as the name. Without the
    /// terminator each of these said "Unknown flag: --".
    #[test]
    fn a_double_dash_makes_every_later_argument_positional() {
        let base = scratch_repo("dashdash");
        let p = Project::discover(&base).expect("a repo");
        // A plain directory, so `switch` resolves its first positional as a place.
        std::fs::create_dir_all(base.join(".worktrees/lane")).unwrap();

        // new: <branch> [base]. A third positional is refused naming itself.
        let (_, out) = run_cmd(&p, cmd_new, &["--no-tmux", "a", "--", "b", "-c"]);
        assert!(out.contains("Too many args: -c"), "{out}");
        // switch: <place> <branch> [base]; `-y` after `--` is a fourth.
        let (_, out) = run_cmd(&p, cmd_switch, &["--", "lane", "a", "b", "-y"]);
        assert!(out.contains("Too many args."), "{out}");
        // The one-name commands: each flag below is one that parser knows.
        let cases: [(Cmd, &str); 6] = [
            (cmd_rm, "--force"),
            (cmd_relink, "--all"),
            (cmd_provision, "--all"),
            (cmd_status, "--json"),
            (cmd_doctor, "--config-only"),
            (cmd_doctor, "--json"),
        ];
        for (f, flag) in cases {
            let (rc, out) = run_cmd(&p, f, &["--", flag]);
            assert_eq!(rc, 1, "{flag}: {out}");
            assert!(out.contains(&format!("No worktree '{flag}'")), "{flag}: {out}");
        }
        // open checks for tmux before it resolves the name, and CI may have
        // none — so the proof is what it did NOT say: no unknown flag, and no
        // "needs a worktree", which is what an eaten name produces.
        let (_, out) = run_cmd(&p, cmd_open, &["--", "--force"]);
        assert!(!out.contains("Unknown flag") && !out.contains("needs a worktree"), "{out}");
        // close is driven by the bats suite instead: past its parser it asks the
        // REAL tmux server about sessions, which a unit test must not do.

        // doctor scans for `--pi`/`--kimi`/`--json` before its parser runs; no
        // scan may look past `--`. Last, so the unfixed code fails above and
        // never runs pi's or kimi's doctor (each shells out to its harness).
        for flag in ["--pi", "--kimi", "--codex"] {
            let (_, out) = run_cmd(&p, cmd_doctor, &["--", flag]);
            assert!(out.contains(&format!("No worktree '{flag}'")), "{flag}: {out}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The `--` above OPENS a hole unless the git calls behind it close theirs.
    /// `switch` fetches a new branch's base with `git fetch origin <base>`, and
    /// git reads options wherever they sit, so a base of `--upload-pack=<cmd>`
    /// RUNS <cmd> — locally, for a local-path origin (measured, git 2.54). Until
    /// now the only thing in the way was the parser refusing every `-`-led
    /// positional as an unknown flag.
    #[test]
    fn a_base_spelled_like_a_git_option_is_never_one_to_git_fetch() {
        let base = scratch_repo("uploadpack");
        let up = base.with_file_name(format!("{}-origin.git", base.file_name().unwrap().to_string_lossy()));
        let _ = std::fs::remove_dir_all(&up);
        git_in(&base, &["init", "-q", "--bare", &up.to_string_lossy()]);
        git_in(&base, &["remote", "add", "origin", &up.to_string_lossy()]);
        git_in(&base, &["push", "-q", "origin", "main"]);
        let marker = base.join("ran");
        let evil = format!("--upload-pack=touch {}", marker.display());

        let p = Project::discover(&base).expect("a repo");
        let mut ui = crate::ui::CaptureUi::default();
        let _ = do_switch(&p, &mut ui, &p.main_root, "newb", Some(&evil), true, false);
        let out = ui.lines.join("\n");
        assert!(!marker.exists(), "git ran the base as --upload-pack:\n{out}");
        assert_eq!(p.wt_branch(&p.main_root), "main", "nothing was switched: {out}");
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&up);
    }

    /// The same hole at `new`'s door. A base after `--` reaches `git worktree
    /// add -b <branch> <dir> <start>`, where `--lock` would be an OPTION: the
    /// worktree made off HEAD and locked, the base silently dropped. And a
    /// branch after `--` that exists locally reaches `git worktree add <dir>
    /// <branch>` — refs/heads/--lock is a legal REF even though git would never
    /// create it as a branch, so it is only reachable by update-ref.
    #[test]
    fn a_value_spelled_like_a_git_option_never_reaches_worktree_add_as_one() {
        let base = scratch_repo("wtadd");
        let p = Project::discover(&base).expect("a repo");
        let (rc, out) = run_cmd(&p, cmd_new, &["--no-tmux", "--no-install", "--no-fetch", "feat", "--", "--lock"]);
        assert_ne!(rc, 0, "{out}");
        assert!(!base.join(".worktrees/feat").exists(), "{out}");
        assert!(out.contains("--lock"), "git was handed it as a ref: {out}");

        git_in(&base, &["update-ref", "refs/heads/--lock", "HEAD"]);
        let (rc, out) = run_cmd(&p, cmd_new, &["--no-tmux", "--no-install", "--no-fetch", "--", "--lock"]);
        // git declines to treat a `-`-led name as a BRANCH even when the ref
        // exists, so the tree is detached at it. What matters is that it was
        // read as the thing to check out.
        assert_eq!(rc, 0, "{out}");
        assert!(base.join(".worktrees/--lock").is_dir(), "{out}");
        let locked = Command::new("git").arg("-C").arg(&base).args(["worktree", "list", "--porcelain"]).output().unwrap();
        assert!(!String::from_utf8_lossy(&locked.stdout).contains("locked"), "and not locked: {out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `new --brief` given a file's path is refused; any real brief is not.
    #[test]
    fn a_brief_that_is_only_a_files_path_is_refused() {
        let d = std::env::temp_dir().join(format!("wt-ops-briefpath-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("brief.md");
        std::fs::write(&f, "# Task\n").unwrap();
        let path = f.to_str().unwrap();
        let why = brief_text_is_a_path(path).expect("a path to a file is refused");
        assert_eq!(why, format!("--brief takes the brief's text; {path} is a file: use --brief-file {path}"));
        assert!(brief_text_is_a_path(&format!("{path}\n")).is_some(), "a trailing newline is still a path");
        assert!(brief_text_is_a_path(&format!("{path}\nthen do it")).is_none(), "more than one line is a brief");
        assert!(brief_text_is_a_path(d.to_str().unwrap()).is_none(), "a directory is not a file");
        assert!(brief_text_is_a_path(&format!("{path}.missing")).is_none(), "no such file: text");
        assert!(brief_text_is_a_path("do x").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// `open`'s opener: a re-brief always sends it; otherwise only a fresh
    /// launch, of a known agent, in a place with a brief, that the harness has
    /// never run in — and the same launch where it HAS run is the one that
    /// must say it is not sending it (four lanes sat blank for an hour when it
    /// did not). The costly questions are not asked when the answer is known.
    #[test]
    fn the_opener_goes_to_a_rebrief_or_a_first_launch_and_a_skip_is_said() {
        use OpenerPlan::{Send, Skip, Warn};
        let never = || -> bool { panic!("never_launched asked when the answer was already known") };
        let no_reuse = || -> bool { panic!("tmux asked when the answer was already known") };
        // --brief: sent, whatever else is true (its refusals ran before).
        assert_eq!(opener_plan(true, false, true, true, no_reuse, never), Send);
        // No reason to send one, nothing to say.
        assert_eq!(opener_plan(false, true, true, true, no_reuse, never), Skip, "a resume continues the conversation");
        assert_eq!(opener_plan(false, false, false, true, no_reuse, never), Skip, "no agent the opener reaches");
        assert_eq!(opener_plan(false, false, true, false, no_reuse, never), Skip, "no brief");
        assert_eq!(opener_plan(false, false, true, true, || true, never), Skip, "a reused session starts nothing");
        // A fresh launch in a briefed place: the harness's history decides.
        assert_eq!(opener_plan(false, false, true, true, || false, || true), Send, "never ran: a refused `new --brief`");
        assert_eq!(opener_plan(false, false, true, true, || false, || false), Warn, "ran before: the silent skip");
    }

    /// `open --brief`'s refusals that need no tmux: each is said before
    /// anything is written. (The live-session one is bats', with the fake tmux.)
    #[test]
    fn a_rebrief_is_refused_before_anything_is_written() {
        let sc = scratch_repo("rebrief");
        let p = Project::discover(&sc).unwrap();
        let wt = sc.join(".worktrees/lane");
        let wt = wt.to_string_lossy();
        let refuse = |ai: &str, resume: bool, text: &str| rebrief_refusal(&p, "lane", &wt, "repo-lane", ai, resume, text);
        assert!(refuse("claude", false, " \n ").unwrap().contains("the brief is empty"));
        assert!(refuse("claude", true, "do x").unwrap().contains("does not combine with --resume"));
        assert!(refuse("", false, "do x").unwrap().contains("--brief needs an agent"));
        assert!(refuse("fake-ai", false, "do x").unwrap().contains("--brief needs an agent"));
        assert!(!wt.is_empty() && !Path::new(&*wt).join(BRIEF_PATH).exists(), "nothing written");
        // The parser: `-` is stdin, any other `-`-led value is a forgotten one,
        // and a file that cannot be read stops the open before it starts.
        let (rc, out) = run_cmd(&p, cmd_open, &["lane", "--brief", "--force"]);
        assert_eq!(rc, 1);
        assert!(out.contains("--brief needs a value (got '--force')"), "{out}");
        let (rc, out) = run_cmd(&p, cmd_open, &["lane", "--brief=/nonexistent/brief.md"]);
        assert_eq!(rc, 1);
        assert!(out.contains("could not read the brief /nonexistent/brief.md"), "{out}");
        let _ = std::fs::remove_dir_all(&sc);
    }

    /// `new --brief` (MCP `create_worktree` with a brief, an orchestrator's
    /// everyday call) wrote `.planning/brief.md` with a plain `fs::write`, in a
    /// worktree that is a checkout of the repo — so a committed link at that
    /// path had the brief written through it (measured against 0.42.0). The
    /// link must be replaced, not followed; and a `.planning` that is itself a
    /// link is refused, since following it puts the brief wherever it points.
    #[test]
    fn the_brief_is_never_written_through_a_committed_link() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("wt-ops-brief-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (wt, victim) = (base.join("wt"), base.join("victim"));
        std::fs::create_dir_all(wt.join(PLANNING_DIR)).unwrap();
        std::fs::write(&victim, "precious\n").unwrap();
        symlink(&victim, wt.join(BRIEF_PATH)).unwrap();
        write_brief(&wt.to_string_lossy(), "do the thing").unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "precious\n", "written through the link");
        assert!(std::fs::symlink_metadata(wt.join(BRIEF_PATH)).unwrap().is_file());
        assert_eq!(std::fs::read_to_string(wt.join(BRIEF_PATH)).unwrap(), "do the thing\n");

        let (wt2, elsewhere) = (base.join("wt2"), base.join("elsewhere"));
        std::fs::create_dir_all(&wt2).unwrap();
        std::fs::create_dir_all(&elsewhere).unwrap();
        symlink(&elsewhere, wt2.join(PLANNING_DIR)).unwrap();
        assert!(write_brief(&wt2.to_string_lossy(), "do the thing").is_err());
        assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0, "followed the .planning link");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A replaced brief is kept, the newest ten, and nobody else's file goes.
    #[test]
    fn a_replaced_brief_is_kept_and_the_copies_are_bounded() {
        let wt = std::env::temp_dir().join(format!("wt-ops-oldbrief-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&wt);
        std::fs::create_dir_all(&wt).unwrap();
        let (at, dir) = (wt.join(BRIEF_PATH), wt.join(OLD_BRIEFS_DIR));
        let w = wt.to_string_lossy().into_owned();
        write_brief(&w, "one").unwrap();
        write_brief(&w, "one").unwrap();
        assert!(!dir.exists(), "nothing was replaced");
        write_brief(&w, "two").unwrap();
        let kept = || {
            let mut v: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| is_old_brief(&e.file_name().to_string_lossy())).map(|e| e.path()).collect();
            v.sort();
            v.iter().map(|p| std::fs::read_to_string(p).unwrap()).collect::<Vec<_>>()
        };
        assert_eq!((kept(), std::fs::read_to_string(&at).unwrap()), (vec!["one\n".to_string()], "two\n".to_string()));
        std::fs::write(dir.join("brief-mine.md"), "mine").unwrap();
        // Two in one second, then one a second: the oldest go first.
        for (n, now) in [(3, 4_000_000_000), (4, 4_000_000_000)].into_iter().chain((5..15).map(|n| (n, 4_000_000_000 + n))) {
            std::fs::write(&at, format!("{n}\n")).unwrap();
            keep_old_brief(&at, &dir, b"new", now).unwrap();
        }
        assert_eq!(kept(), (5..15).map(|n| format!("{n}\n")).collect::<Vec<_>>());
        assert!(dir.join("brief-mine.md").exists());

        // A linked folder is not written through, and the brief stays.
        std::fs::remove_dir_all(&dir).unwrap();
        let elsewhere = wt.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &dir).unwrap();
        assert!(write_brief(&w, "lost").is_err());
        assert_eq!((std::fs::read_to_string(&at).unwrap().as_str(), std::fs::read_dir(&elsewhere).unwrap().count()), ("14\n", 0));
        let _ = std::fs::remove_dir_all(&wt);
    }

    /// Doctor names root plan files git would commit, and only those: an
    /// ignored one, a tracked one and one below the root are not its business.
    #[test]
    fn doctor_names_root_plan_files_git_would_commit() {
        let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap();
        let repo = tmp.join(format!("wtops-planfiles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(repo.join(".planning/lane")).unwrap();
        let git = |args: &[&str]| {
            assert!(repo.starts_with(&tmp) && !repo.as_os_str().is_empty(), "refusing git outside $TMP");
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "core.excludesFile=/dev/null"])
                .args(args)
                .status()
                .unwrap()
                .success();
            assert!(ok, "git {args:?}");
        };
        git(&["init", "-q"]);
        git(&["config", "core.excludesFile", "/dev/null"]);
        std::fs::write(repo.join(".planning/.active_plan"), "lane\n").unwrap();
        std::fs::write(repo.join(".git/info/exclude"), "/.planning/\n").unwrap();
        let dir = repo.to_string_lossy().into_owned();
        let scanned = vec![("lane".to_string(), dir.clone())];
        assert!(plan_file_findings_in(&scanned).is_empty(), "nothing at the root yet");

        std::fs::write(repo.join("task_plan.md"), "# p\n").unwrap();
        std::fs::write(repo.join("progress.md"), "# p\n").unwrap();
        std::fs::create_dir_all(repo.join("docs")).unwrap();
        std::fs::write(repo.join("docs/findings.md"), "# not a root file\n").unwrap();
        let f = plan_file_findings_in(&scanned);
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!((f[0].code, f[0].severity, f[0].place.as_deref()), (Code::PlanFilesNotIgnored, Severity::Warn, Some("lane")));
        assert!(f[0].message.starts_with("task_plan.md, progress.md at this place's root are not ignored"), "{}", f[0].message);
        assert!(f[0].message.contains("`mv -n task_plan.md progress.md .planning/lane/`"), "names the fix: {}", f[0].message);

        // Tracked: the repo's own. Ignored: what full planning's line does.
        git(&["add", "progress.md"]);
        git(&["commit", "-qm", "t"]);
        std::fs::write(repo.join(".git/info/exclude"), "/.planning/\n/task_plan.md\n").unwrap();
        assert!(plan_file_findings_in(&scanned).is_empty(), "{:?}", plan_file_findings_in(&scanned));
        let _ = std::fs::remove_dir_all(&repo);
    }

    /// A (main) launch at full points `.active_plan` at `orchestrator` and
    /// makes the folder, once, never over a pointer (main) chose; a lane's
    /// launch writes no pointer.
    #[test]
    fn a_main_launch_at_full_points_at_the_orchestrator_plan_once() {
        let base = scratch_repo("orchestrator");
        let p = Project::discover(&base).expect("a repo");
        let main = p.main_root.clone();
        let mut ui = crate::ui::CaptureUi::default();
        full_planning_writes(&p, &mut ui, &main);
        assert_eq!(std::fs::read_to_string(base.join(".planning/.active_plan")).unwrap(), "orchestrator\n");
        assert!(base.join(".planning/orchestrator").is_dir());
        assert!(ui.lines.join("\n").contains("plan: .planning/orchestrator/"), "{:?}", ui.lines);

        // (main) repointed itself: the next launch leaves it alone.
        std::fs::write(base.join(".planning/.active_plan"), "goals\n").unwrap();
        full_planning_writes(&p, &mut crate::ui::CaptureUi::default(), &main);
        assert_eq!(std::fs::read_to_string(base.join(".planning/.active_plan")).unwrap(), "goals\n");

        // A lane's launch heals and writes no pointer.
        let lane = base.join(".worktrees/lane");
        std::fs::create_dir_all(&lane).unwrap();
        full_planning_writes(&p, &mut crate::ui::CaptureUi::default(), &lane.to_string_lossy());
        assert!(!lane.join(".planning").exists(), "a lane's pointer is new's to write");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A committed `.planning/` (this repo's own bats fixture tracks
    /// `.planning/orchestrator/task_plan.md`) is not ours: a (main) launch at
    /// full writes no pointer into it — an untracked `.active_plan` there would
    /// sit in `git status` on the default branch, where info/exclude cannot
    /// hide the folder — and says so, as `new` does.
    #[test]
    fn a_main_launch_never_writes_a_pointer_into_a_committed_planning() {
        let base = scratch_repo("orch-tracked");
        std::fs::create_dir_all(base.join(".planning/orchestrator")).unwrap();
        std::fs::write(base.join(".planning/orchestrator/task_plan.md"), "# goals\n").unwrap();
        git_in(&base, &["add", "-f", ".planning"]);
        git_in(&base, &["commit", "-q", "-m", "tracked"]);
        let p = Project::discover(&base).expect("a repo");
        let mut ui = crate::ui::CaptureUi::default();
        full_planning_writes(&p, &mut ui, &p.main_root.clone());
        assert!(!base.join(".planning/.active_plan").exists(), "wrote a pointer into a committed folder");
        let out = Command::new("git").arg("-C").arg(&base).args(["status", "--porcelain"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "", "the default branch shows an untracked file");
        assert!(ui.lines.join("\n").contains("`.planning/` holds tracked files"), "{:?}", ui.lines);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A detached place `.worktrees/loose` with two commits of its own, and
    /// the id of the last.
    fn loose_place(tag: &str) -> (std::path::PathBuf, std::path::PathBuf, Project, String) {
        let base = scratch_repo(tag);
        let wt = base.join(".worktrees/loose");
        git_in(&base, &["worktree", "add", "-q", "--detach", wt.to_str().unwrap()]);
        git_in(&wt, &["commit", "-q", "--allow-empty", "-m", "one"]);
        git_in(&wt, &["commit", "-q", "--allow-empty", "-m", "two"]);
        let head = git::git_out(wt.to_str().unwrap(), &["rev-parse", "HEAD"]).unwrap();
        let p = Project::discover(&base).unwrap();
        (base, wt, p, head)
    }

    #[test]
    fn rm_refuses_a_detached_place_whose_commits_nothing_else_has() {
        let (base, wt, p, _) = loose_place("rm-loose");
        // Without `-y`: this Ui answers no, so a refusal after the prompt
        // would say "Skipped" and succeed.
        for args in [&["loose"][..], &["-y", "loose"], &["-y", "--branch", "loose"]] {
            let (rc, out) = run_cmd(&p, cmd_rm, args);
            assert_eq!(rc, 1, "{args:?}: {out}");
            assert!(out.contains("2 commits would be lost"), "{out}");
            assert!(out.contains("--force"), "{out}");
            assert!(!out.contains("Proceed?") && !out.contains("Skipped") && !out.contains("killed tmux"), "{out}");
            assert!(wt.is_dir(), "{args:?} removed it: {out}");
        }
        // With changed files as well, both are said: one `--force` takes both.
        std::fs::write(wt.join("f"), "x").unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && out.contains("uncommitted changes") && out.contains("2 commits would be lost"), "{out}");
        std::fs::remove_file(wt.join("f")).unwrap();
        // One refusal does not stop the next name.
        git_in(&base, &["worktree", "add", "-q", "-b", "other", base.join(".worktrees/other").to_str().unwrap()]);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose", "other"]);
        assert_eq!(rc, 1, "{out}");
        assert!(wt.is_dir() && !base.join(".worktrees/other").exists(), "{out}");
        // The way out it names, run as written, works, and `rm` then goes on.
        let (_, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        let line = out.lines().find_map(|l| l.split_once("git -C ")).unwrap_or_else(|| panic!("no way out: {out}")).1;
        let st = Command::new("sh").arg("-c").arg(format!("git -C {}", line.replace("<name>", "kept"))).status().unwrap();
        assert!(st.success(), "{line}");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 0 && !wt.exists(), "{out}");
        assert!(!out.contains("lost"), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rm_force_takes_a_detached_place_and_names_the_commit_that_goes() {
        let (base, wt, p, head) = loose_place("rm-loose-force");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "--force", "loose"]);
        assert_eq!(rc, 0, "{out}");
        assert!(!wt.exists(), "{out}");
        assert!(out.contains(&head), "the full id: {out}");
        // It is still there to be put back.
        git_in(&base, &["branch", "back", &head]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rm_takes_a_detached_place_whose_commits_a_ref_has() {
        for at in ["refs/heads/kept", "refs/tags/kept", "refs/remotes/origin/kept"] {
            let (base, wt, p, head) = loose_place("rm-loose-held");
            git_in(&base, &["update-ref", at, &head]);
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
            assert!(rc == 0 && !wt.exists(), "{at}: {out}");
            assert!(!out.contains("lost") && !out.contains(&head), "{at}: {out}");
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// Where git cannot count them, that is said and nothing goes.
    #[test]
    fn rm_refuses_a_detached_place_it_cannot_check() {
        let (base, wt, p, _) = loose_place("rm-loose-broken");
        std::fs::write(base.join(".git/worktrees/loose/HEAD"), format!("{}\n", "1".repeat(40))).unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert_eq!(rc, 1, "{out}");
        assert!(out.contains("could not say whether commits would be lost") && out.contains("--force"), "{out}");
        assert!(wt.is_dir() && base.join(".git/worktrees/loose").is_dir(), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// With its `.git` file gone, a git run in the place answers for the
    /// project around it. The registration still names the commit.
    #[test]
    fn rm_of_a_place_with_no_git_file_goes_by_its_registration() {
        let (base, wt, p, head) = loose_place("rm-nogit");
        std::fs::remove_file(wt.join(".git")).unwrap();
        std::fs::write(wt.join("mine"), "x").unwrap();
        // The project's own changes are not the place's.
        std::fs::write(base.join("theirs"), "x").unwrap();
        let seen = p.place_one(&p.place_index().into_iter().find(|x| x.slug == "loose").unwrap());
        assert!(seen.registered && seen.branch.is_none() && seen.dirty.is_none() && seen.ahead.is_none(), "{seen:?}");
        assert_eq!(crate::autoclean::dirty_files(wt.to_str().unwrap()), None);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert_eq!(rc, 1, "{out}");
        assert!(out.contains("2 commits would be lost") && out.contains(".git file is missing"), "{out}");
        assert!(out.contains(&head) && !out.contains("theirs"), "{out}");
        assert!(wt.is_dir() && base.join(".git/worktrees/loose").is_dir(), "{out}");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "--force", "loose"]);
        assert!(rc == 0 && out.contains(&head), "the id that goes: {out}");
        assert!(!wt.exists() && !base.join(".git/worktrees/loose").exists(), "{out}");

        // On a branch: nothing of its commits is lost, but its files are unread.
        git_in(&base, &["worktree", "add", "-q", "-b", "lane", ".worktrees/lane"]);
        std::fs::remove_file(base.join(".worktrees/lane/.git")).unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
        assert!(rc == 1 && base.join(".worktrees/lane").is_dir() && !out.contains("would be lost"), "{out}");
        // The way back it names works.
        let line = out.lines().find_map(|l| l.split_once("git -C ")).unwrap_or_else(|| panic!("no way back: {out}")).1;
        assert!(Command::new("sh").arg("-c").arg(format!("git -C {line}")).status().unwrap().success(), "{line}");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
        assert!(rc == 0 && !base.join(".worktrees/lane").exists(), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `git rebase` at `wt`, which stops at a `break` before the first commit.
    fn rebase_and_stop(wt: &Path, onto: &str) {
        let o = Command::new("git")
            .args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "commit.gpgsign=false", "-C"])
            .arg(wt)
            .args(["rebase", "-q", "-i", "--keep-empty", onto])
            .env("GIT_SEQUENCE_EDITOR", "f() { { echo break; cat \"$1\"; } > \"$1.n\" && mv \"$1.n\" \"$1\"; }; f")
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    }

    /// Stopped before its first pick, a rebase has HEAD on the base, and the
    /// commits it is about to copy are named by its own state alone.
    #[test]
    fn rm_counts_the_commits_a_stopped_rebase_has_yet_to_copy() {
        let (base, wt, p, head) = loose_place("rm-rebase");
        git_in(&base, &["commit", "-q", "--allow-empty", "-m", "ahead"]);
        rebase_and_stop(&wt, "main");
        assert_eq!(git::git_out(wt.to_str().unwrap(), &["rev-parse", "HEAD"]), git::git_out(base.to_str().unwrap(), &["rev-parse", "main"]), "the fixture");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && wt.is_dir(), "{out}");
        assert!(out.contains("2 commits would be lost") && out.contains(&head), "{out}");
        // The older backend keeps the same in another folder.
        let admin = base.join(".git/worktrees/loose");
        std::fs::rename(admin.join("rebase-merge"), admin.join("rebase-apply")).unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && wt.is_dir() && out.contains("2 commits would be lost"), "{out}");
        // Kept as it says, it goes.
        git_in(&base, &["branch", "kept", &head]);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 0 && !wt.exists(), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The same for the commit a bisect goes back to.
    #[test]
    fn rm_counts_the_commits_a_bisect_goes_back_to() {
        let (base, wt, p, head) = loose_place("rm-bisect");
        git_in(&wt, &["bisect", "start", "-q"]);
        git_in(&wt, &["checkout", "-q", "--detach", "main"]);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && wt.is_dir() && out.contains("2 commits would be lost") && out.contains(&head), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A place on a branch reads as detached while it rebases. What a commit
    /// already copied would lose is refused, and not for want of a branch.
    #[test]
    fn rm_of_a_branch_place_in_a_rebase_says_so() {
        let base = scratch_repo("rm-rebase-branch");
        let wt = base.join(".worktrees/lane");
        git_in(&base, &["worktree", "add", "-q", "-b", "lane", wt.to_str().unwrap()]);
        git_in(&wt, &["commit", "-q", "--allow-empty", "-m", "one"]);
        git_in(&base, &["commit", "-q", "--allow-empty", "-m", "ahead"]);
        let p = Project::discover(&base).unwrap();
        rebase_and_stop(&wt, "main");
        git_in(&wt, &["commit", "-q", "--allow-empty", "-m", "copied"]);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
        assert!(rc == 1 && wt.is_dir(), "{out}");
        assert!(out.contains("1 commit would be lost") && !out.contains("has no branch"), "{out}");
        assert!(out.contains("in the middle of a rebase of 'lane'"), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A listing git could not give is not a listing without the place: that
    /// made a registered one a stale folder, deleted with its changes unread.
    #[test]
    fn rm_removes_nothing_when_git_cannot_list_the_worktrees() {
        for force in [false, true] {
            let (base, wt, p, _) = loose_place("rm-nolist");
            std::fs::write(wt.join("mine"), "x").unwrap();
            std::fs::write(base.join(".git/HEAD"), "").unwrap();
            let args: &[&str] = if force { &["-y", "--force", "loose"] } else { &["-y", "loose"] };
            let (rc, out) = run_cmd(&p, cmd_rm, args);
            assert!(rc == 1 && wt.join("mine").exists(), "{args:?}: {out}");
            assert!(out.contains("could not list"), "{out}");
            assert!(remove_tree(&p, &mut crate::ui::CaptureUi::default(), wt.to_str().unwrap()).is_err() && wt.is_dir());
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// A project moved by hand: git still lists its worktrees where they were.
    /// The folder is a worktree all the same, not a stale one.
    #[test]
    fn rm_does_not_take_a_moved_projects_place_for_a_stale_folder() {
        let (old, _, _, head) = loose_place("rm-moved-old");
        let new = std::path::PathBuf::from(format!("{}-new", old.display()));
        let _ = std::fs::remove_dir_all(&new);
        std::fs::rename(&old, &new).unwrap();
        let wt = new.join(".worktrees/loose");
        std::fs::write(wt.join("mine"), "x").unwrap();
        let p = Project::discover(&new).unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && wt.join("mine").exists() && out.contains("repair"), "{out}");
        assert!(out.contains(&head) && out.contains("2 commits would be lost"), "{out}");
        let line = out.lines().find(|l| l.contains("repair")).and_then(|l| l.split_once("git -C ")).unwrap().1;
        assert!(Command::new("sh").arg("-c").arg(format!("git -C {line}")).status().unwrap().success(), "{line}");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
        assert!(rc == 1 && out.contains("mine") && out.contains("2 commits would be lost"), "{out}");
        let _ = std::fs::remove_dir_all(&new);
    }

    /// On a disk that ignores case, another spelling of the name is the same
    /// place, and git lists only one of them.
    #[test]
    fn rm_knows_a_place_by_another_spelling() {
        let (base, wt, p, _) = loose_place("rm-case");
        std::fs::write(wt.join("mine"), "x").unwrap();
        if base.join(".worktrees/LOOSE").is_dir() {
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "LOOSE"]);
            assert!(rc == 1 && wt.join("mine").exists(), "{out}");
            assert!(out.contains("uncommitted changes") && out.contains("2 commits would be lost"), "{out}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What went is said once it went: not before the question, nor after a no.
    #[test]
    fn rm_force_says_what_went_only_when_it_went() {
        let (base, wt, p, head) = loose_place("rm-loose-no");
        let (rc, out) = run_cmd(&p, cmd_rm, &["--force", "loose"]);
        assert!(rc == 0 && wt.is_dir() && out.contains("Skipped"), "{out}");
        assert!(!out.contains("had ") && !out.contains(&head), "{out}");
        assert!(out.contains("2 commits that nothing else has"), "the question says what would go: {out}");
        let (_, out) = run_cmd(&p, cmd_rm, &["-y", "--force", "loose"]);
        let line = out.lines().find_map(|l| l.split_once("git -C ")).unwrap_or_else(|| panic!("{out}")).1;
        let st = Command::new("sh").arg("-c").arg(format!("cd / && git -C {}", line.replace("<name>", "back"))).status().unwrap();
        assert!(st.success() && out.find("removed worktree") < out.find(&head), "{out}");
        assert_eq!(git::git_out(base.to_str().unwrap(), &["rev-parse", "back"]).as_deref(), Some(head.as_str()));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Leaving a detached HEAD for a branch strands the same commits: only the
    /// place's reflog has them then, and it goes with the place.
    #[test]
    fn switch_does_not_leave_commits_nothing_else_has() {
        let (base, wt, p, head) = loose_place("switch-loose");
        git_in(&base, &["branch", "there"]);
        let at = || git::git_out(wt.to_str().unwrap(), &["rev-parse", "HEAD"]).unwrap();
        for to in ["there", "brand-new"] {
            let (rc, out) = run_cmd(&p, cmd_switch, &["--no-fetch", "loose", to]);
            assert!(rc == 1 && at() == head, "{to}: {out}");
            assert!(out.contains("2 commits") && out.contains(&head) && out.contains("--force"), "{out}");
        }
        let (rc, out) = run_cmd(&p, cmd_switch, &["--no-fetch", "--force", "loose", "there"]);
        assert!(rc == 0 && at() != head && out.contains(&head), "{out}");
        // Held, it switches as before.
        git_in(&wt, &["switch", "-q", "--detach", &head]);
        git_in(&base, &["branch", "kept", &head]);
        let (rc, out) = run_cmd(&p, cmd_switch, &["--no-fetch", "loose", "there"]);
        assert!(rc == 0 && !out.contains("commits"), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Removing a place leaves the others' registrations alone. For one with no
    /// `.git` file, or in a project moved by hand, that is all that is left to
    /// say which commit it stands on.
    #[test]
    fn a_removal_leaves_the_other_places_registered() {
        for how in ["no .git file", "moved", "moved, and taken with --force", "the review place's way"] {
            let (mut base, _, _, head) = loose_place("rm-sibling");
            git_in(&base, &["worktree", "add", "-q", "-b", "other", ".worktrees/other"]);
            let moved = how.starts_with("moved");
            if moved {
                let new = std::path::PathBuf::from(format!("{}-new", base.display()));
                let _ = std::fs::remove_dir_all(&new);
                std::fs::rename(&base, &new).unwrap();
                base = new;
                if !how.contains("--force") {
                    git_in(&base, &["worktree", "repair", ".worktrees/other"]);
                }
            } else {
                std::fs::remove_file(base.join(".worktrees/loose/.git")).unwrap();
            }
            let p = Project::discover(&base).unwrap();
            let other = base.join(".worktrees/other");
            if how.starts_with("the review") {
                assert!(remove_tree(&p, &mut crate::ui::CaptureUi::default(), other.to_str().unwrap()).is_ok());
            } else {
                let args: &[&str] = if how.contains("--force") { &["-y", "--force", "other"] } else { &["-y", "other"] };
                let (rc, out) = run_cmd(&p, cmd_rm, args);
                assert_eq!(rc, 0, "{how}: {out}");
            }
            assert!(!other.exists() && !base.join(".git/worktrees/other").exists(), "{how}: its own entry goes");
            assert!(base.join(".git/worktrees/loose/index").exists(), "{how}: the other's stays");
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
            assert!(rc == 1 && base.join(".worktrees/loose").is_dir(), "{how}: {out}");
            assert!(out.contains("2 commits would be lost") && out.contains(&head), "{how}: {out}");
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// git removes no locked worktree, so nothing of it is closed first, and a
    /// place that is still there is not a success.
    #[test]
    fn rm_of_a_locked_place_closes_nothing_and_fails() {
        let base = scratch_repo("rm-locked");
        git_in(&base, &["worktree", "add", "-q", "-b", "lane", ".worktrees/lane"]);
        git_in(&base, &["worktree", "lock", ".worktrees/lane"]);
        let p = Project::discover(&base).unwrap();
        for args in [&["-y", "lane"][..], &["-y", "--force", "--branch", "lane"]] {
            let (rc, out) = run_cmd(&p, cmd_rm, args);
            assert!(rc == 1 && base.join(".worktrees/lane/.git").exists(), "{out}");
            assert!(out.contains("locked") && !out.contains("kept branch") && !out.contains("not deleted"), "{out}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A folder with a `.git` that is not one of the project's places, such as
    /// a copy of one, can hold files nothing else has.
    #[test]
    fn rm_of_a_copied_place_asks_for_force_where_it_has_changes() {
        let (base, wt, p, _) = loose_place("rm-copy");
        let copy = base.join(".worktrees/copy");
        let cp = || assert!(Command::new("cp").arg("-R").arg(&wt).arg(&copy).status().unwrap().success());
        cp();
        std::fs::write(copy.join("mine"), "x").unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "copy"]);
        assert!(rc == 1 && copy.join("mine").exists() && out.contains("mine") && out.contains("--force"), "{out}");
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "--force", "copy"]);
        assert!(rc == 0 && !copy.exists(), "{out}");
        // As it was copied, it has nothing of its own.
        cp();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "copy"]);
        assert!(rc == 0 && !copy.exists(), "{out}");
        // The place it was copied from is untouched either way.
        assert!(wt.join(".git").exists() && base.join(".git/worktrees/loose/index").exists());
        // One git cannot read, and one that is a repository of its own.
        cp();
        std::fs::write(copy.join(".git"), "gitdir: /nowhere/at/all\n").unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "copy"]);
        assert!(rc == 1 && copy.is_dir() && out.contains("--force"), "{out}");
        std::fs::remove_file(copy.join(".git")).unwrap();
        git_in(&copy, &["init", "-q"]);
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "copy"]);
        assert!(rc == 1 && copy.is_dir() && out.contains("--force"), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// The changes `git merge --autostash` put aside are the place's alone, on
    /// a branch too.
    #[test]
    fn rm_counts_what_a_merge_put_aside() {
        let base = scratch_repo("rm-autostash");
        git_in(&base, &["worktree", "add", "-q", "-b", "lane", ".worktrees/lane"]);
        let wt = base.join(".worktrees/lane");
        std::fs::write(wt.join("f"), "x").unwrap();
        git_in(&wt, &["add", "f"]);
        let id = {
            let o = Command::new("git").args(["-c", "user.email=t@t", "-c", "user.name=t", "-C"]).arg(&wt).args(["stash", "create"]).output().unwrap();
            String::from_utf8(o.stdout).unwrap().trim().to_string()
        };
        git_in(&wt, &["reset", "-q", "--hard"]);
        std::fs::write(base.join(".git/worktrees/lane/MERGE_AUTOSTASH"), format!("{id}\n")).unwrap();
        let p = Project::discover(&base).unwrap();
        let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
        assert!(rc == 1 && wt.is_dir() && out.contains(&id), "{out}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A git run in a place with no `.git` file acts on the project around it:
    /// a switch there would switch the main checkout.
    #[test]
    fn switch_refuses_a_place_with_no_git_file() {
        let (base, wt, p, _) = loose_place("switch-nogit");
        git_in(&base, &["branch", "there"]);
        git_in(&base, &["branch", "kept", "HEAD"]);
        std::fs::remove_file(wt.join(".git")).unwrap();
        // The worktrees' folder is ignored, as the app has it, so the main
        // checkout is clean.
        std::fs::write(base.join(".git/info/exclude"), ".worktrees/\n").unwrap();
        for args in [&["--no-fetch", "loose", "there"][..], &["--no-fetch", "--force", "loose", "there"], &["--no-fetch", "loose", "main"]] {
            let (rc, out) = run_cmd(&p, cmd_switch, args);
            assert_eq!(git::git_out(base.to_str().unwrap(), &["symbolic-ref", "--short", "HEAD"]).as_deref(), Some("main"), "{out}");
            assert!(rc == 1 && out.contains("worktree repair"), "{out}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Removing a place deletes the repositories of its submodules. What only
    /// they have is not in the place's own status.
    #[test]
    fn rm_keeps_a_place_whose_submodule_has_something_of_its_own() {
        for what in ["a branch", "recorded by the place", "a stash", "unreadable", "nothing"] {
            let base = scratch_repo("rm-sub");
            let lib = scratch_repo("rm-sub-lib");
            git_in(&base, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", lib.to_str().unwrap(), "lib"]);
            git_in(&base, &["commit", "-q", "-m", "lib"]);
            git_in(&base, &["worktree", "add", "-q", "-b", "lane", ".worktrees/lane"]);
            let wt = base.join(".worktrees/lane");
            git_in(&wt, &["-c", "protocol.file.allow=always", "submodule", "update", "-q", "--init"]);
            let sub = wt.join("lib");
            match what {
                "a branch" => {
                    git_in(&sub, &["switch", "-q", "-c", "work"]);
                    git_in(&sub, &["commit", "-q", "--allow-empty", "-m", "own"]);
                    git_in(&sub, &["switch", "-q", "--detach", "HEAD~1"]);
                }
                "recorded by the place" => {
                    git_in(&sub, &["commit", "-q", "--allow-empty", "-m", "own"]);
                    git_in(&wt, &["commit", "-q", "-a", "-m", "bump"]);
                }
                "a stash" => {
                    std::fs::write(sub.join("f"), "x").unwrap();
                    git_in(&sub, &["add", "f"]);
                    git_in(&sub, &["stash", "-q"]);
                }
                "unreadable" => std::fs::write(base.join(".git/worktrees/lane/modules/stray"), "x").unwrap(),
                _ => {}
            }
            let clean = git::git_out(wt.to_str().unwrap(), &["status", "--porcelain"]);
            assert_eq!(clean.as_deref(), Some(""), "{what}: the fixture");
            let p = Project::discover(&base).unwrap();
            if what != "nothing" {
                let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
                assert!(rc == 1 && sub.join(".git").exists(), "{what}: {out}");
                assert!(out.contains("submodule") && out.contains("--force"), "{what}: {out}");
                let mut ui = crate::ui::CaptureUi::default();
                assert!(remove_tree(&p, &mut ui, wt.to_str().unwrap()).is_err() && wt.is_dir(), "{what}: {:?}", ui.lines);
            }
            let args: &[&str] = if what == "nothing" { &["-y", "lane"] } else { &["-y", "--force", "lane"] };
            let (rc, out) = run_cmd(&p, cmd_rm, args);
            assert!(rc == 0 && !wt.exists(), "{what}: {out}");
            let _ = std::fs::remove_dir_all(&base);
            let _ = std::fs::remove_dir_all(&lib);
        }
    }

    /// A pin that no branch of the submodule's remote reaches was fetched by
    /// its id: nobody made it here, and there is nothing to push. A commit made
    /// here and pinned is not that, also once git has dropped the log of it.
    #[test]
    fn rm_takes_a_submodule_pinned_to_a_commit_it_fetched() {
        for what in ["fetched", "made here", "made here, its log trimmed", "made here on a branch"] {
            let base = scratch_repo("rm-pin");
            let lib = scratch_repo("rm-pin-lib");
            git_in(&lib, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
            git_in(&lib, &["commit", "-q", "--allow-empty", "-m", "pinned"]);
            git_in(&base, &["-c", "protocol.file.allow=always", "submodule", "add", "-q", &format!("file://{}", lib.display()), "lib"]);
            git_in(&base, &["commit", "-q", "-m", "lib"]);
            // Upstream rewrote its branch: the pin is on none now.
            git_in(&lib, &["reset", "-q", "--hard", "HEAD~1"]);
            git_in(&base, &["worktree", "add", "-q", "-b", "lane", ".worktrees/lane"]);
            let wt = base.join(".worktrees/lane");
            git_in(&wt, &["-c", "protocol.file.allow=always", "submodule", "update", "-q", "--init"]);
            let sub = wt.join("lib");
            let own = git::git_out(sub.to_str().unwrap(), &["rev-list", "-n", "1", "--all", "--not", "--remotes", "--tags"]).unwrap();
            assert!(!own.trim().is_empty(), "the fixture: no remote branch has the pin");
            if what != "fetched" {
                if what.ends_with("branch") {
                    git_in(&sub, &["switch", "-q", "-c", "work"]);
                }
                git_in(&sub, &["commit", "-q", "--allow-empty", "-m", "own"]);
                git_in(&wt, &["commit", "-q", "-a", "-m", "bump"]);
                let id = git::git_out(sub.to_str().unwrap(), &["rev-parse", "HEAD"]).unwrap();
                git_in(&sub, &["checkout", "-q", "HEAD~1"]);
                git_in(&sub, &["checkout", "-q", id.trim()]);
                if what.contains("trimmed") {
                    let log = base.join(".git/worktrees/lane/modules/lib/logs/HEAD");
                    let text = std::fs::read_to_string(&log).unwrap();
                    let last = text.lines().last().unwrap();
                    assert!(last.contains("checkout: moving from"), "the fixture: {text}");
                    std::fs::write(&log, format!("{last}\n")).unwrap();
                }
            }
            assert_eq!(git::git_out(wt.to_str().unwrap(), &["status", "--porcelain"]).as_deref(), Some(""), "{what}: the fixture");
            let p = Project::discover(&base).unwrap();
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "lane"]);
            if what == "fetched" {
                assert!(rc == 0 && !wt.exists(), "{what}: {out}");
            } else {
                assert!(rc == 1 && sub.join(".git").exists() && out.contains("submodule"), "{what}: {out}");
            }
            let _ = std::fs::remove_dir_all(&base);
            let _ = std::fs::remove_dir_all(&lib);
        }
    }

    /// git keeps a place whose folder was deleted by hand, and its branch in
    /// use with it. `rm` clears it, by the same rules as one that is there.
    #[test]
    fn rm_clears_a_place_whose_folder_is_gone() {
        for how in ["plain", "relative paths", "commits", "locked", "moved", "submodule"] {
            let (base, wt, p, head) = loose_place("rm-gone");
            let entry = base.join(".git/worktrees/loose");
            if how != "commits" {
                git_in(&base, &["branch", "kept", &head]);
                git_in(&wt, &["switch", "-q", "kept"]);
            }
            let kept = base.join(".worktrees/renamed");
            match how {
                "locked" => git_in(&base, &["worktree", "lock", ".worktrees/loose"]),
                "relative paths" => std::fs::write(entry.join("gitdir"), "../../../.worktrees/loose/.git\n").unwrap(),
                "submodule" => {
                    let m = entry.join("modules/lib");
                    std::fs::create_dir_all(&m).unwrap();
                    git_in(&m, &["init", "-q", "--bare"]);
                    let tree = git::git_out(m.to_str().unwrap(), &["--git-dir=.", "write-tree"]).unwrap();
                    git_in(&m, &["--git-dir=.", "update-ref", "refs/heads/work", &{
                        let o = Command::new("git").args(["-c", "user.email=t@t", "-c", "user.name=t", "-C"]).arg(&m).args(["--git-dir=.", "commit-tree", "-m", "own", tree.trim()]).output().unwrap();
                        String::from_utf8(o.stdout).unwrap().trim().to_string()
                    }]);
                }
                _ => {}
            }
            if how == "moved" {
                std::fs::rename(&wt, &kept).unwrap();
            } else {
                std::fs::remove_dir_all(&wt).unwrap();
            }
            if how == "moved" || how == "submodule" {
                // `new` has the same place in front of it.
                let (rc, out) = run_cmd(&p, cmd_new, &["--no-tmux", "--no-install", "--no-fetch", "loose"]);
                assert!(rc != 0 && entry.join("HEAD").exists(), "{how}: {out}");
            }
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "loose"]);
            if how == "plain" || how == "relative paths" {
                assert!(rc == 0 && !entry.exists(), "{how}: {out}");
                git_in(&base, &["branch", "-D", "kept"]);
            } else {
                assert!(rc == 1 && entry.join("HEAD").exists(), "{how}: {out}");
                let says = match how { "commits" => head.as_str(), "locked" => "locked", "moved" => "worktree repair", _ => "submodule" };
                assert!(out.contains(says), "{how}: {out}");
                let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "--force", "loose"]);
                let goes = how == "commits" || how == "submodule";
                assert!((rc == 0) == goes && entry.exists() != goes, "{how}, forced: {out}");
                assert!(how != "moved" || kept.join(".git").exists());
            }
            let (rc, out) = run_cmd(&p, cmd_rm, &["-y", "never-was"]);
            assert!(rc == 1 && out.contains("No worktree"), "{out}");
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    /// The removal behind the review place (`review::retire`), which asks
    /// nothing itself.
    #[test]
    fn remove_tree_refuses_commits_nothing_else_has() {
        let (base, wt, p, _) = loose_place("tree-loose");
        let mut ui = crate::ui::CaptureUi::default();
        assert!(remove_tree(&p, &mut ui, wt.to_str().unwrap()).is_err());
        assert!(wt.is_dir() && ui.lines.join("\n").contains("2 commits would be lost"), "{:?}", ui.lines);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Through `planning_for` (its level seam): a (main) launch at show or off
    /// writes no pointer and no folder; at full it does.
    #[test]
    fn only_a_full_main_launch_writes_the_orchestrator_pointer() {
        use crate::planning::Level;
        let base = scratch_repo("orch-levels");
        let p = Project::discover(&base).expect("a repo");
        // An empty command: the plugin half returns before it would probe the
        // user's CLI or write into the data dir.
        let launch = crate::profile::AiLaunch::plain("");
        for level in [Level::Off, Level::Show] {
            planning_for_level(level, &p, &mut crate::ui::CaptureUi::default(), &p.main_root.clone(), &launch);
            assert!(!base.join(".planning").exists(), "{level:?} wrote planning files");
        }
        planning_for_level(Level::Full, &p, &mut crate::ui::CaptureUi::default(), &p.main_root.clone(), &launch);
        assert_eq!(std::fs::read_to_string(base.join(".planning/.active_plan")).unwrap(), "orchestrator\n");
        let _ = std::fs::remove_dir_all(&base);
    }
}
