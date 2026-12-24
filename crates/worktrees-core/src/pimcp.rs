//! pi's user-scope MCP setup (pi-harness §4.3). READ `<agent dir>/mcp.json`
//! for status; let `pi mcp add` / `pi mcp remove` make every change to the
//! file pi owns — the `~/.claude.json` rule, and `codexmcp.rs`'s shape.
//!
//! Three rules that are easy to lose:
//! - Detection never runs `pi mcp list`: it CONNECTS to every server the user
//!   has (0 tools outside a repo, 22 inside one — it answers "what does this
//!   serve from here", not "is it installed") and exits 1 if any of them,
//!   ours or not, is down.
//! - Never `-l`: that writes the place's `.pi/mcp.json`, i.e. into the repo.
//! - `pi mcp add` resolves `PI_CODING_AGENT_DIR` from ITS environment, so it
//!   is handed the same directory `pi::agent_dir()` read, or status and
//!   install could be about two different files.

use std::path::{Path, PathBuf};
use serde::Serialize;

/// The server's name in `mcpServers`; pi names its tools `mcp__riverpup__*`.
/// One of ours under the old name, `worktrees`, still works and is `renamed`
/// until an install replaces it; someone else's `worktrees` is left alone.
pub const SERVER_KEY: &str = crate::mcpsetup::SERVER_KEY;
use crate::mcpsetup::LEGACY_SERVER_KEY;
/// Decided 2026-09-29 (pi-harness Q9): tools declared like built-ins.
pub const EXPOSURE: &str = "direct";
/// What the server is told about its client (see `cmd_mcp`).
pub const PROVIDER_ENV: &str = "RIVERPUP_MCP_PROVIDER=pi";

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Entry {
    pub command: String,
    pub args: Vec<String>,
    pub ours: bool,
    pub command_ok: bool,
    pub mutations: bool,
    /// As written; `None` is pi's default, `codemode`.
    pub exposure: Option<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// `installed` · `read-only` · `renamed` · `disabled` · `stale` ·
    /// `foreign` · `unreadable` · `absent` · `cli-missing` · `pi-missing`.
    pub state: &'static str,
    pub pi_bin: Option<String>,
    pub worktrees_bin: Option<String>,
    /// The one under `riverpup` when there is one (ours or not), else ours
    /// under `worktrees`.
    pub entry: Option<Entry>,
    /// The key `entry` is under.
    pub key: Option<String>,
    /// Ours is also under `worktrees` while `entry` is under `riverpup`.
    pub also_old: bool,
    pub command: Option<String>,
    pub config_path: String,
}

#[derive(Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub output: String,
    pub status: Status,
}

pub fn config_path() -> PathBuf {
    crate::pi::agent_dir().join("mcp.json")
}

/// The entry under [`SERVER_KEY`]. `Err` when the file exists and is not an
/// `mcp.json` pi could read either.
pub fn parse_entry(text: &str) -> Result<Option<Entry>, String> {
    parse_entry_at(text, SERVER_KEY)
}

/// The entry to judge, its key, and whether ours is ALSO under the old key:
/// the one under [`SERVER_KEY`] (ours or not) first, else ours under the old
/// name.
pub fn parse_entries(text: &str) -> Result<(Option<Entry>, Option<String>, bool), String> {
    let new = parse_entry_at(text, SERVER_KEY)?;
    let old = parse_entry_at(text, LEGACY_SERVER_KEY)?.filter(|e| e.ours);
    Ok(match (new, old) {
        (Some(e), old) => (Some(e), Some(SERVER_KEY.to_string()), old.is_some()),
        (None, Some(e)) => (Some(e), Some(LEGACY_SERVER_KEY.to_string()), false),
        (None, None) => (None, None, false),
    })
}

fn parse_entry_at(text: &str, key: &str) -> Result<Option<Entry>, String> {
    let root: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(server) = root.get("mcpServers").and_then(|m| m.get(key)) else {
        return Ok(None);
    };
    let command = server.get("command").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let args: Vec<String> = server
        .get("args")
        .and_then(|v| v.as_array())
        .map(|xs| xs.iter().filter_map(|x| x.as_str()).map(str::to_string).collect())
        .unwrap_or_default();
    let ours = command.rsplit('/').next().is_some_and(crate::profile::is_cli_name) && args.first().map(String::as_str) == Some("mcp");
    let command_ok = if command.contains('/') {
        crate::profile::is_exec(Path::new(&command))
    } else {
        crate::profile::bin_on_path(&command).is_some()
    };
    Ok(Some(Entry {
        mutations: args.iter().any(|s| s == "--mutations"),
        exposure: server.get("exposure").and_then(|v| v.as_str()).map(str::to_string),
        enabled: server.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
        command,
        args,
        ours,
        command_ok,
    }))
}

/// The state, from what was read and what is on PATH. `renamed`: ours,
/// working, under the old key (alone, or beside the new one).
pub fn state_of(entry: Option<&Entry>, renamed: bool, unreadable: bool, pi: bool, worktrees: bool) -> &'static str {
    match entry {
        _ if unreadable => "unreadable",
        Some(e) if !e.ours => "foreign",
        Some(e) if !e.command_ok => "stale",
        Some(e) if !e.enabled => "disabled",
        Some(e) if !e.mutations => "read-only",
        Some(_) if renamed => "renamed",
        Some(_) => "installed",
        None if !pi => "pi-missing",
        None if !worktrees => "cli-missing",
        None => "absent",
    }
}

/// `pi mcp add`'s argv after the program, for `worktrees` at `wt`.
pub fn add_args(wt: &str, mutations: bool) -> Vec<String> {
    let mut a: Vec<String> = ["mcp", "add", SERVER_KEY, "--env", PROVIDER_ENV, "--exposure", EXPOSURE, "--", wt, "mcp"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    if mutations {
        a.push("--mutations".into());
    }
    a
}

pub fn status() -> Status {
    let path = config_path();
    let ((entry, key, also_old), unreadable) = match std::fs::read_to_string(&path) {
        Ok(text) => match parse_entries(&text) {
            Ok(e) => (e, false),
            Err(_) => ((None, None, false), true),
        },
        Err(_) => ((None, None, false), false),
    };
    let pi_bin = crate::pimodels::pi_bin().map(|p| p.to_string_lossy().into_owned());
    let worktrees_bin = crate::profile::worktrees_bin().map(|p| p.to_string_lossy().into_owned());
    let renamed = key.as_deref() == Some(LEGACY_SERVER_KEY) || also_old;
    let state = state_of(entry.as_ref(), renamed, unreadable, pi_bin.is_some(), worktrees_bin.is_some());
    let command = pi_bin.as_ref().zip(worktrees_bin.as_ref()).map(|(pi, wt)| {
        let mut words = vec![crate::profile::shell_quote(pi)];
        words.extend(add_args(wt, true).iter().map(|w| crate::profile::shell_quote(w)));
        words.join(" ")
    });
    Status { state, pi_bin, worktrees_bin, entry, key, also_old, command, config_path: path.to_string_lossy().into_owned() }
}

fn run(pi: &str, args: &[String]) -> Result<(bool, String), String> {
    // The one builder, without the hosts extension: `pi mcp` loads no model.
    let mut cmd = crate::pimodels::pi_command_for(std::path::Path::new(pi), false);
    cmd.args(args).env("PI_CODING_AGENT_DIR", crate::pi::agent_dir()).env("PI_OFFLINE", "1");
    let out = crate::proc::run_deadline(cmd, 60).map_err(|e| format!("pi mcp: {e}"))?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Ok((out.status.success(), text))
}

/// [`run`] for `riverpup migrate`.
pub(crate) fn run_pi(pi: &str, args: &[&str]) -> Result<(bool, String), String> {
    run(pi, &args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

/// Refusals shared by install and uninstall: neither touches a file it cannot
/// read or an entry that is not ours.
fn guard(s: &Status) -> Result<(), String> {
    match s.state {
        "foreign" => Err(format!("a `{SERVER_KEY}` MCP server that is not ours is in {}; leaving it untouched", s.config_path)),
        "unreadable" => Err(format!("{} is not valid JSON; fix it (pi cannot read it either) and retry", s.config_path)),
        _ => Ok(()),
    }
}

/// Whether ours is under the old key, to remove once the new one is in.
fn old_is_ours(s: &Status) -> bool {
    s.also_old || (s.key.as_deref() == Some(LEGACY_SERVER_KEY) && s.entry.as_ref().is_some_and(|e| e.ours))
}

pub fn install(mutations: bool) -> Result<Outcome, String> {
    let before = status();
    guard(&before)?;
    let pi = before.pi_bin.clone().ok_or("pi is not installed")?;
    let wt = before.worktrees_bin.clone().ok_or("riverpup is not on PATH")?;
    // `add` replaces an entry of the same name, so an existing one of ours
    // (read-only, stale, disabled) needs no `remove` first. Ours under the
    // old name goes once the new one is in, so a failed add leaves the server
    // that worked.
    let (mut ok, mut output) = run(&pi, &add_args(&wt, mutations))?;
    let added = |s: &Status| s.key.as_deref() == Some(SERVER_KEY) && s.entry.as_ref().is_some_and(|e| e.ours && e.enabled && e.mutations == mutations);
    if ok && old_is_ours(&before) && added(&status()) {
        let (o, text) = run(&pi, &["mcp".into(), "remove".into(), LEGACY_SERVER_KEY.into()])?;
        ok &= o;
        output.push_str(&text);
    }
    let after = status();
    let landed = added(&after) && !after.also_old;
    Ok(Outcome { ok: ok && landed, output, status: after })
}

pub fn uninstall() -> Result<Outcome, String> {
    let before = status();
    guard(&before)?;
    if before.entry.is_none() {
        return Err("no Riverpup MCP server is installed in pi".into());
    }
    let pi = before.pi_bin.clone().ok_or("pi is not installed")?;
    let mut keys = Vec::new();
    if before.key.as_deref() == Some(SERVER_KEY) {
        keys.push(SERVER_KEY);
    }
    if old_is_ours(&before) {
        keys.push(LEGACY_SERVER_KEY);
    }
    let (mut ok, mut output) = (true, String::new());
    for key in keys {
        let (o, text) = run(&pi, &["mcp".into(), "remove".into(), key.into()])?;
        ok &= o;
        output.push_str(&text);
    }
    let after = status();
    Ok(Outcome { ok: ok && after.entry.is_none(), output, status: after })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OURS: &str = r#"{"mcpServers":{"riverpup":{"command":"/bin/sh","args":["mcp","--mutations"],"env":{"RIVERPUP_MCP_PROVIDER":"pi"},"exposure":"direct"}}}"#;

    /// What `pi mcp add` wrote on 0.99.1 (§13.1), with the command pointed at
    /// an executable that exists everywhere; basename is what makes it ours.
    #[test]
    fn reads_the_entry_pi_writes() {
        let e = parse_entry(OURS).unwrap().unwrap();
        assert!(!e.ours, "/bin/sh is not riverpup");
        assert!(e.command_ok && e.mutations && e.enabled);
        assert_eq!(e.exposure.as_deref(), Some("direct"));
        let text = OURS.replace("/bin/sh", "/opt/x/riverpup");
        let e = parse_entry(&text).unwrap().unwrap();
        assert!(e.ours && !e.command_ok);
        assert_eq!(parse_entry(r#"{"mcpServers":{}}"#).unwrap(), None);
        assert_eq!(parse_entry("{}").unwrap(), None);
        assert!(parse_entry("{ nope").is_err());
        let off = text.replace(r#""exposure":"direct""#, r#""enabled":false"#);
        let e = parse_entry(&off).unwrap().unwrap();
        assert!(!e.enabled && e.exposure.is_none());
    }

    #[test]
    fn states_in_priority_order() {
        let e = |ours, ok, enabled, mutations| Entry {
            command: "worktrees".into(), args: vec![], ours, command_ok: ok, mutations, exposure: None, enabled,
        };
        assert_eq!(state_of(Some(&e(true, true, true, true)), false, false, true, true), "installed");
        assert_eq!(state_of(Some(&e(true, true, true, false)), false, false, true, true), "read-only");
        assert_eq!(state_of(Some(&e(true, true, false, true)), false, false, true, true), "disabled");
        assert_eq!(state_of(Some(&e(true, false, false, true)), false, false, true, true), "stale");
        assert_eq!(state_of(Some(&e(false, true, true, true)), false, false, true, true), "foreign");
        assert_eq!(state_of(None, false, true, true, true), "unreadable");
        assert_eq!(state_of(None, false, false, false, true), "pi-missing");
        assert_eq!(state_of(None, false, false, true, false), "cli-missing");
        assert_eq!(state_of(None, false, false, true, true), "absent");
        // An entry of ours still reads as installed with pi gone: the file is
        // the truth about the install, and pi-missing is about installing.
        assert_eq!(state_of(Some(&e(true, true, true, true)), false, false, false, true), "installed");
        // Ours under the old name: renamed once it works, and a broken one
        // says so first.
        assert_eq!(state_of(Some(&e(true, true, true, true)), true, false, true, true), "renamed");
        assert_eq!(state_of(Some(&e(true, false, true, true)), true, false, true, true), "stale");
        assert_eq!(state_of(Some(&e(true, true, true, false)), true, false, true, true), "read-only");
    }

    #[test]
    fn the_old_name_is_ours_only_when_it_runs_us() {
        let old = OURS.replace("riverpup", "worktrees").replace("/bin/sh", "/x/worktrees");
        let (e, key, also) = parse_entries(&old).unwrap();
        assert!(e.unwrap().ours);
        assert_eq!((key.as_deref(), also), (Some("worktrees"), false));
        let theirs = r#"{"mcpServers":{"worktrees":{"command":"npx","args":["other"]}}}"#;
        assert_eq!(parse_entries(theirs).unwrap(), (None, None, false), "not ours: none of our business");
        let both = r#"{"mcpServers":{"worktrees":{"command":"/x/worktrees","args":["mcp"]},"riverpup":{"command":"/x/riverpup","args":["mcp"]}}}"#;
        let (e, key, also) = parse_entries(both).unwrap();
        assert_eq!((e.unwrap().command.as_str(), key.as_deref(), also), ("/x/riverpup", Some("riverpup"), true));
        assert!(parse_entries("{ nope").is_err());
    }

    /// The decided install line (pi-harness Q9/Q10): user scope (no `-l`),
    /// direct exposure, the provider env, and the server's own flag.
    #[test]
    fn add_args_are_the_decided_line() {
        assert_eq!(
            add_args("/x/riverpup", true).join(" "),
            "mcp add riverpup --env RIVERPUP_MCP_PROVIDER=pi --exposure direct -- /x/riverpup mcp --mutations"
        );
        assert!(!add_args("/x/riverpup", false).contains(&"--mutations".to_string()));
        assert!(!add_args("/x/riverpup", true).iter().any(|a| a == "-l" || a == "--local"));
    }
}
