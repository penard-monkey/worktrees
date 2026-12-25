//! Codex's user-scope MCP setup. Read its TOML for status; let `codex mcp`
//! make every change to the file it owns.
//!
//! The server is `riverpup` (`mcpsetup::SERVER_KEY`); one of ours under the
//! old name, `worktrees`, still works and is `renamed` until an install
//! replaces it, the way Claude's is. Someone else's `worktrees` is left alone.

use std::path::{Path, PathBuf};
use serde::Serialize;

use crate::mcpsetup::{LEGACY_SERVER_KEY, SERVER_KEY};

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub command: String,
    pub args: Vec<String>,
    pub ours: bool,
    pub command_ok: bool,
    pub mutations: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// `installed` · `read-only` · `renamed` · `stale` · `foreign` ·
    /// `absent` · `cli-missing`.
    pub state: &'static str,
    pub codex_bin: Option<String>,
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
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"))
        .join("config.toml")
}

fn registered_entry(path: &Path, key: &str) -> Option<Entry> {
    let text = std::fs::read_to_string(path).ok()?;
    let root: toml::Value = toml::from_str(&text).ok()?;
    entry_in(&root, key)
}

pub(crate) fn entry_in(root: &toml::Value, key: &str) -> Option<Entry> {
    let server = root.get("mcp_servers")?.get(key)?;
    let command = server.get("command").and_then(toml::Value::as_str).unwrap_or("").to_string();
    let args: Vec<String> = server.get("args").and_then(toml::Value::as_array)
        .map(|xs| xs.iter().filter_map(toml::Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let ours = command.rsplit('/').next().is_some_and(crate::profile::is_cli_name) && args.iter().any(|s| s == "mcp");
    let command_ok = if command.contains('/') {
        crate::profile::is_exec(Path::new(&command))
    } else {
        crate::profile::bin_on_path(&command).is_some()
    };
    let mutations = args.iter().any(|s| s == "--mutations");
    Some(Entry { command, args, ours, command_ok, mutations })
}

/// The entry to judge, its key, and whether ours is ALSO under the old key.
fn pick(new: Option<Entry>, old: Option<Entry>) -> (Option<Entry>, Option<String>, bool) {
    let old = old.filter(|e| e.ours);
    match (new, old) {
        (Some(e), old) => (Some(e), Some(SERVER_KEY.to_string()), old.is_some()),
        (None, Some(e)) => (Some(e), Some(LEGACY_SERVER_KEY.to_string()), false),
        (None, None) => (None, None, false),
    }
}

/// The state of what [`pick`] chose; a broken entry under the old key says
/// so first, since repairing it is the same act as renaming it.
fn state_of(entry: Option<&Entry>, key: Option<&str>, also_old: bool, cli: bool) -> &'static str {
    match entry {
        Some(e) if !e.ours => "foreign",
        Some(e) if !e.command_ok => "stale",
        Some(e) if !e.mutations => "read-only",
        Some(_) if key == Some(LEGACY_SERVER_KEY) || also_old => "renamed",
        Some(_) => "installed",
        None if !cli => "cli-missing",
        None => "absent",
    }
}

pub fn status() -> Status {
    let path = config_path();
    let (entry, key, also_old) = pick(registered_entry(&path, SERVER_KEY), registered_entry(&path, LEGACY_SERVER_KEY));
    let codex_bin = crate::profile::codex_bin().map(|p| p.to_string_lossy().into_owned());
    let worktrees_bin = crate::profile::worktrees_bin().map(|p| p.to_string_lossy().into_owned());
    let state = state_of(entry.as_ref(), key.as_deref(), also_old, worktrees_bin.is_some());
    let command = codex_bin.as_ref().zip(worktrees_bin.as_ref()).map(|(codex, wt)| format!(
        "{} mcp add {SERVER_KEY} --env RIVERPUP_MCP_PROVIDER=codex -- {} mcp --mutations",
        crate::profile::shell_quote(codex), crate::profile::shell_quote(wt)
    ));
    Status { state, codex_bin, worktrees_bin, entry, key, also_old, command, config_path: path.to_string_lossy().into_owned() }
}

/// The keys holding an entry of ours: removed before an add, or by an
/// uninstall. Never a foreign entry's.
fn our_keys(s: &Status) -> Vec<&'static str> {
    let mut keys = Vec::new();
    if s.entry.as_ref().is_some_and(|e| e.ours) {
        keys.push(if s.key.as_deref() == Some(SERVER_KEY) { SERVER_KEY } else { LEGACY_SERVER_KEY });
    }
    if s.also_old {
        keys.push(LEGACY_SERVER_KEY);
    }
    keys
}

pub(crate) fn run(codex: &str, args: &[&str]) -> Result<(bool, String), String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = crate::childenv::command(codex).args(args).stdin(Stdio::null())
        .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|e| format!("could not run codex mcp: {e}"))?;
    let drain = |mut stream: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(s) = stream.as_mut() { let _ = s.read_to_end(&mut bytes); }
        bytes
    });
    let stdout = drain(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let stderr = drain(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let exit = loop {
        if let Some(exit) = child.try_wait().map_err(|e| e.to_string())? { break exit; }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("codex mcp command timed out after 60 seconds".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let mut text = String::from_utf8_lossy(&stdout.join().unwrap_or_default()).into_owned();
    text.push_str(&String::from_utf8_lossy(&stderr.join().unwrap_or_default()));
    Ok((exit.success(), text))
}

fn foreign() -> String {
    format!("an MCP server that is not ours is registered as {SERVER_KEY} in Codex; leaving it untouched")
}

pub fn install(mutations: bool) -> Result<Outcome, String> {
    let before = status();
    if before.state == "foreign" { return Err(foreign()); }
    let codex = before.codex_bin.clone().ok_or("codex is not on PATH")?;
    let wt = before.worktrees_bin.clone().ok_or("riverpup is not on PATH")?;
    let mut output = String::new();
    // Ours under the old name goes only once the new one is in, so a failed
    // add leaves the server that worked.
    let keys = our_keys(&before);
    if keys.contains(&SERVER_KEY) {
        let (ok, text) = run(&codex, &["mcp", "remove", SERVER_KEY])?;
        output.push_str(&text);
        if !ok { return Err(format!("codex mcp remove failed: {output}")); }
    }
    let mut args = vec!["mcp", "add", SERVER_KEY, "--env", "RIVERPUP_MCP_PROVIDER=codex", "--", &wt, "mcp"];
    if mutations { args.push("--mutations"); }
    let (mut ok, text) = run(&codex, &args)?;
    output.push_str(&text);
    let added = |s: &Status| s.key.as_deref() == Some(SERVER_KEY) && s.entry.as_ref().is_some_and(|e| e.ours && e.mutations == mutations);
    if ok && keys.contains(&LEGACY_SERVER_KEY) && added(&status()) {
        let (o, text) = run(&codex, &["mcp", "remove", LEGACY_SERVER_KEY])?;
        ok &= o;
        output.push_str(&text);
    }
    let after = status();
    let landed = added(&after) && !after.also_old;
    Ok(Outcome { ok: ok && landed, output, status: after })
}

pub fn uninstall() -> Result<Outcome, String> {
    let before = status();
    if before.state == "foreign" { return Err(foreign()); }
    if before.entry.is_none() { return Err("no Riverpup MCP server is installed in Codex".into()); }
    let codex = before.codex_bin.clone().ok_or("codex is not on PATH")?;
    let (mut ok, mut output) = (true, String::new());
    for key in our_keys(&before) {
        let (o, text) = run(&codex, &["mcp", "remove", key])?;
        ok &= o;
        output.push_str(&text);
    }
    let after = status();
    Ok(Outcome { ok: ok && after.entry.is_none(), output, status: after })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(toml_text: &str) -> (&'static str, Option<String>, bool) {
        let root: toml::Value = toml::from_str(toml_text).unwrap();
        let (entry, key, also_old) = pick(entry_in(&root, SERVER_KEY), entry_in(&root, LEGACY_SERVER_KEY));
        // Every command here is missing, so make each one work to judge the
        // rest; a broken one is `stale` whichever key it is under.
        let entry = entry.map(|e| Entry { command_ok: true, ..e });
        (state_of(entry.as_ref(), key.as_deref(), also_old, true), key, also_old)
    }

    #[test]
    fn an_old_registration_of_ours_is_renamed_and_someone_elses_is_not_ours() {
        let old = "[mcp_servers.worktrees]\ncommand = \"/x/worktrees\"\nargs = [\"mcp\", \"--mutations\"]\n";
        let new = "[mcp_servers.riverpup]\ncommand = \"/x/riverpup\"\nargs = [\"mcp\", \"--mutations\"]\n";
        let theirs_old = "[mcp_servers.worktrees]\ncommand = \"npx\"\nargs = [\"other\"]\n";
        let theirs_new = "[mcp_servers.riverpup]\ncommand = \"npx\"\nargs = [\"other\"]\n";
        assert_eq!(judged(old), ("renamed", Some("worktrees".into()), false));
        assert_eq!(judged(new), ("installed", Some("riverpup".into()), false));
        assert_eq!(judged(&format!("{old}{new}")), ("renamed", Some("riverpup".into()), true));
        assert_eq!(judged(theirs_old), ("absent", None, false));
        assert_eq!(judged(&format!("{theirs_old}{new}")), ("installed", Some("riverpup".into()), false));
        assert_eq!(judged(&format!("{theirs_new}{old}")), ("foreign", Some("riverpup".into()), true));
        assert_eq!(judged(""), ("absent", None, false));
    }
}
