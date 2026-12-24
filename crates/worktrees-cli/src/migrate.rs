//! `riverpup migrate`: copy a Worktrees install into Riverpup, and say what
//! is left to do by hand. The work is `worktrees_core::wtmigrate`; this is
//! the command: where the app folders are (`hostenv`), the refusals, and the
//! report.

use std::path::Path;

use serde::Serialize;
use worktrees_api::hostenv;
use worktrees_core::render::error_line;
use worktrees_core::wtmigrate::{self as m, Act, McpState};

pub const USAGE: &str = "\
usage: riverpup migrate [--apply] [--overwrite] [--json]

Copies a Worktrees install on this account into Riverpup: the projects,
settings, profiles, skills, ideas, workspaces, paired devices and the app's
server identity. Worktrees keeps every file and keeps working.

  (no flag)     a dry run: say what would be copied and changed, change nothing
  --apply       copy, replace Worktrees' MCP server with Riverpup's in Claude,
                Codex and pi (through their own `mcp` commands), and unload the
                developer staging agent. Refused while Worktrees' app or serve
                runs. Running it again copies only what changed in Worktrees.
  --overwrite   with --apply: where Riverpup already has a different file of
                its own, take Worktrees' copy (otherwise it is named and kept).
                Riverpup's own audit log is always kept
  --json        the report as JSON

It never deletes anything: it lists what to delete once you no longer need
Worktrees. It never edits a shell profile, a permission rule or a repository.";

#[derive(Serialize)]
struct Counts {
    copy: usize,
    update: usize,
    same: usize,
    kept: usize,
    conflict: usize,
    overwrite: usize,
    refused: usize,
}

#[derive(Serialize)]
struct Report<'a> {
    apply: bool,
    found: bool,
    counts: Counts,
    /// Every row but the ones already in step.
    files: Vec<&'a m::Row>,
    notes: &'a [m::AreaNote],
    mcp: &'a [m::McpRow],
    rules: &'a [m::Rule],
    vars: &'a [m::VarLine],
    env: &'a [String],
    agents: &'a [m::Agent],
    profiles: &'a [String],
    delete: &'a [m::Leftover],
    ok: bool,
}

pub fn cmd_migrate(args: &[String]) -> i32 {
    let (mut apply, mut overwrite, mut json) = (false, false, false);
    for a in args {
        match a.as_str() {
            "--apply" => apply = true,
            "--overwrite" => overwrite = true,
            "--json" => json = true,
            "-h" | "--help" | "help" => {
                println!("{USAGE}");
                return 0;
            }
            other => {
                eprintln!("{}", error_line(&format!("unknown argument `{other}`")));
                eprintln!("{USAGE}");
                return 1;
            }
        }
    }
    if overwrite && !apply {
        eprintln!("{}", error_line("--overwrite only means something with --apply"));
        return 1;
    }
    let paths = m::Paths::from_env(hostenv::worktrees_config_dir(), hostenv::default_config_dir());

    if apply {
        let procs = worktrees_core::leftovers::snapshot();
        let running = m::worktrees_running(&procs, &paths.home, |pid| worktrees_core::procinfo::env_var(pid as i32, "HOME"));
        if !running.is_empty() {
            let list: Vec<String> = running.iter().map(|r| format!("{} (pid {})", r.what, r.pid)).collect();
            eprintln!(
                "{}",
                error_line(&format!(
                    "Worktrees is running: {}. Quit the Worktrees app (and stop any `worktrees serve`) first, so it is not \
                     writing the files being copied. Nothing was changed.",
                    list.join(", ")
                ))
            );
            return 1;
        }
        if let Some(other) = crate::serve::live_serve(&paths.app.new) {
            eprintln!(
                "{}",
                error_line(&format!(
                    "Riverpup's serve (pid {other}) is running and holds the files the copy writes. Quit Riverpup first. Nothing was changed."
                ))
            );
            return 1;
        }
    }

    let mut record = m::read_record(&paths.config.new);
    let mut notes = Vec::new();
    let mut rows = m::plan_copy(&paths, &record, apply && overwrite, &mut notes);
    let mut mcp = m::plan_mcp(&paths);
    let mut repos = m::worktrees_repos(&paths);
    for e in worktrees_core::registry::read_lenient_at(&paths.config.new.join("projects.json")).projects {
        if !repos.contains(&e.root) {
            repos.push(e.root);
        }
    }
    let rules = m::find_rules(&paths, &repos);
    let vars = m::find_vars(&m::var_files(&paths.home));
    let mut env: Vec<String> = std::env::vars().map(|(k, _)| k).filter(|k| k.starts_with("WORKTREES_")).collect();
    env.sort();
    let mut agents = if cfg!(target_os = "macos") { m::find_agents(&paths.home) } else { Vec::new() };
    let olds = [Some(&paths.config), paths.cache.as_ref(), Some(&paths.data), paths.state.as_ref(), Some(&paths.app)];
    let found = olds.iter().flatten().any(|p| std::fs::symlink_metadata(&p.old).is_ok())
        || mcp.iter().any(|r| r.state != McpState::None)
        || !agents.is_empty();

    let mut failed = Vec::new();
    if apply && found {
        failed = m::apply_copy(&paths, &mut rows, &mut record);
        if let Err(e) = m::write_record(&paths.config.new, &record) {
            failed.push((usize::MAX, format!("the migration record: {e}")));
        }
        m::apply_mcp(&mut mcp, worktrees_core::profile::worktrees_bin().as_deref());
        m::stop_agents(&mut agents);
    }
    let profiles = m::profiles(&paths);
    let delete = m::leftovers(&paths, &agents);

    // Files and links; a folder is created as its files need it.
    let n = |a: Act| rows.iter().filter(|r| r.act == a && !r.is_dir()).count();
    let counts = Counts {
        copy: n(Act::Copy),
        update: n(Act::Update),
        same: n(Act::Same),
        kept: n(Act::Kept),
        conflict: n(Act::Conflict),
        overwrite: n(Act::Overwrite),
        refused: n(Act::Refused),
    };
    let mcp_failed = mcp.iter().any(|r| matches!(r.state, McpState::Failed(_)));
    let ok = !apply || (failed.is_empty() && counts.conflict == 0 && counts.refused == 0 && !mcp_failed);

    if json {
        let report = Report {
            apply,
            found,
            files: rows.iter().filter(|r| r.act != Act::Same).collect(),
            counts,
            notes: &notes,
            mcp: &mcp,
            rules: &rules,
            vars: &vars,
            env: &env,
            agents: &agents,
            profiles: &profiles,
            delete: &delete,
            ok,
        };
        println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
        return if ok { 0 } else { 1 };
    }

    let home = paths.home.display().to_string();
    let t = |p: &str| -> String {
        match p.strip_prefix(&home) {
            Some(rest) if !home.is_empty() && rest.starts_with('/') => format!("~{rest}"),
            _ => p.to_string(),
        }
    };
    let tp = |p: &Path| t(&p.display().to_string());

    if !found {
        println!("No Worktrees install was found on this account: there is nothing to migrate.");
        return 0;
    }
    if apply {
        println!("Copied from Worktrees into Riverpup. Worktrees keeps every file and keeps working.");
    } else {
        println!("A dry run: nothing was changed. `riverpup migrate --apply` does what this says.");
    }

    println!("\nFiles");
    for (area, pair) in [
        (m::Area::Config, Some(&paths.config)),
        (m::Area::Cache, paths.cache.as_ref()),
        (m::Area::Data, Some(&paths.data)),
        (m::Area::State, paths.state.as_ref()),
        (m::Area::App, Some(&paths.app)),
    ] {
        let Some(pair) = pair else { continue };
        let mine: Vec<&m::Row> = rows.iter().filter(|r| r.area == area && !r.is_dir()).collect();
        let c = |a: Act| mine.iter().filter(|r| r.act == a).count();
        let whole = notes.iter().find(|x| x.area == area && x.old == pair.old.display().to_string());
        let what = match whole {
            Some(x) => x.note.clone(),
            None => {
                let (copy, upd) = (c(Act::Copy) + c(Act::Overwrite), c(Act::Update));
                let verb = if apply { ("copied", "updated") } else { ("to copy", "to update") };
                format!("{copy} {}, {upd} {}, {} already the same", verb.0, verb.1, c(Act::Same))
            }
        };
        println!("  {:<7}{} → {}: {what}", area.label(), tp(&pair.old), tp(&pair.new));
    }
    let named: Vec<&m::Row> = rows.iter().filter(|r| matches!(r.act, Act::Conflict | Act::Refused)).collect();
    if !named.is_empty() {
        println!("  Not copied (Riverpup's file is kept; `--apply --overwrite` takes Worktrees' for a differing one):");
        for r in named {
            println!("    {}/{}: {}", r.area.label(), r.rel, r.why.as_deref().unwrap_or(""));
        }
    }
    let (audit, kept): (Vec<&m::Row>, Vec<&m::Row>) = rows.iter().filter(|r| r.act == Act::Kept).partition(|r| r.area == m::Area::App && m::is_audit(&r.rel));
    if !audit.is_empty() {
        println!("  Riverpup keeps its own audit log; Worktrees' stays in Worktrees' folder.");
    }
    if m::devices_beside_own_audit(&rows) {
        println!("  That log has no record of paired devices copied from Worktrees, so Riverpup turns them off when it starts. Enable the ones you know in Settings → Remote access.");
    }
    if !kept.is_empty() {
        println!("  Kept as Riverpup has them, changed since they were copied (`--apply --overwrite` takes Worktrees'):");
        for r in kept {
            println!("    {}/{}: {}", r.area.label(), r.rel, r.why.as_deref().unwrap_or(""));
        }
    }
    for (i, e) in &failed {
        let what = rows.get(*i).map(|r| format!("{}/{}", r.area.label(), r.rel)).unwrap_or_default();
        println!("  Failed: {what} {e}");
    }
    for x in notes.iter().filter(|x| x.note.starts_with("names a Worktrees folder")) {
        println!("  {} {}", tp(Path::new(&x.new)), x.note);
    }

    println!("\nMCP servers (`worktrees` → `riverpup`)");
    for r in &mcp {
        let state = match &r.state {
            McpState::None => "no `worktrees` server".to_string(),
            McpState::Replace => "will be replaced through its own `mcp` command".to_string(),
            McpState::Replaced => "replaced".to_string(),
            McpState::Kept(why) => format!("left alone: {why}"),
            McpState::Failed(why) => format!("NOT replaced: {why}"),
        };
        println!("  {:<7}{}: {state}", r.harness.label(), t(&r.config));
        if matches!(r.state, McpState::Replace | McpState::Replaced) {
            if let Some(cmd) = &r.restore {
                println!("         Worktrees' sessions lose its tools; to put the entry back: {cmd}");
            }
        }
    }

    if !rules.is_empty() {
        println!("\nClaude permission rules that name Worktrees' tools (left as they are; they do not cover `mcp__riverpup__*`, so add the same rules with `mcp__riverpup`):");
        for r in &rules {
            println!("  {}  {}  {}", t(&r.file), r.path, r.rule);
        }
    }

    if !vars.is_empty() || !env.is_empty() {
        println!("\n`WORKTREES_*` variables. Riverpup reads each as its `RIVERPUP_*` name until 1.10.0 and then ignores it: rename them.");
        for v in &vars {
            println!("  {}:{}  {}", t(&v.file), v.line, v.names.join(", "));
        }
        if !env.is_empty() {
            println!("  set in this shell: {}", env.join(", "));
        }
    }

    if !agents.is_empty() {
        println!("\nThe developer staging agent Worktrees' staging.sh installed:");
        for a in &agents {
            let state = match &a.done {
                Some(d) => d.clone(),
                None if a.loaded => "loaded; --apply unloads and disables it".into(),
                None => "not loaded; --apply disables it".into(),
            };
            println!("  {} ({}): {state}", a.label, t(&a.plist));
        }
    }

    println!("\nNot carried over");
    if !profiles.is_empty() {
        println!("  - each profile's Claude login: sign in again in Riverpup ({})", profiles.join(", "));
    }
    println!("  - workspace chats and idea conversations: Claude keeps them by folder, so they start fresh in Riverpup");
    println!("  - the app's web storage and its log (its settings are in ui-state.json, which is copied)");

    if !delete.is_empty() {
        println!("\nOnce you no longer need Worktrees, delete (this command deletes nothing):");
        for d in &delete {
            println!("  - {}: {}", d.what, t(&d.path));
        }
    }

    if !ok {
        println!();
        eprintln!("{}", error_line("some of it was not done (named above); nothing of Worktrees' was changed"));
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    /// The migration names the audit log by its file name; serve owns it.
    #[test]
    fn the_migration_knows_serves_audit_log() {
        assert!(super::m::is_audit(crate::serve::audit::FILE));
    }
}
