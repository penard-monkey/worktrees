//! Is worktrees' own MCP server wired into the user's `claude`, and if not, wire
//! it in — the engine behind `worktrees mcp --status|--install` and the app's
//! Home nudge / Settings → Claude panel.
//!
//! # The one rule: we READ claude's config, we never WRITE it
//!
//! User-scope MCP servers live in `~/.claude.json` under `mcpServers` (the same
//! key `profile::global_mcp_servers` already reads for the inherit toggle). That
//! file is claude's own state — a couple of hundred KB of onboarding flags,
//! caches, tips history and per-project conversation history — and Claude Code
//! rewrites it whole, continuously, from every running session. A
//! read-modify-write from here would lose whatever a live session wrote in
//! between, silently, and it would be SOMEONE ELSE'S data that went missing.
//!
//! So: detection parses the file (cheap, no subprocess), and installation shells
//! out to `claude mcp add`, which is claude's own supported entry point into its
//! own file. This is the same discipline the app already keeps for
//! `ui-state.json` — the side that does not own a whole-blob file never writes
//! into it — pointed one level outward.
//!
//! # Why detection does not ask `claude mcp list`
//!
//! Because it lies, through no fault of its own. `claude mcp list`/`get`
//! health-checks each server by LAUNCHING it in the current working directory,
//! and `worktrees mcp` legitimately serves nothing outside a git repo. Measured:
//!
//! ```text
//! $ cd /tmp      && claude mcp get worktrees   ✘ Failed to connect: CONNECTION_CLOSED
//! $ cd <a repo>  && claude mcp get worktrees   ✔ Connected
//! ```
//!
//! Both are the same, correct install. A status panel built on that verdict
//! would show a red ✘ on a working setup depending on where the app happened to
//! be standing. It also costs ~1.1s per invocation, which rules it out of
//! anything that runs more than once.
//!
//! # Why only USER scope is ever offered
//!
//! `claude mcp add` can write three scopes. We detect all of them and write
//! exactly one:
//!
//! - **user** (`~/.claude.json` `mcpServers`) — what we install. One server,
//!   every repo: the server pins its project from `CLAUDE_PROJECT_DIR`/cwd at
//!   startup (`mcp.rs`), so per-repo copies buy nothing.
//! - **local** (`~/.claude.json` `projects[<path>].mcpServers`) — detected so we
//!   do not nag someone who already has it, never written: it is invisible from
//!   every other checkout of the same repo.
//! - **project** (`<repo>/.mcp.json`) — detected, and **never** written. A
//!   committed `.mcp.json` is a cloned repository naming a program for claude to
//!   spawn, which is precisely the boundary ADR 0001 draws. That it would be
//!   convenient here is the argument the ADR exists to refuse.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The key we install under. Also the key we look for — but never the only
/// evidence we accept, see `Entry::ours`.
pub const SERVER_KEY: &str = "riverpup";

/// The key before Riverpup. An entry of ours under it still works and is
/// still ours: Claude names its tools `mcp__worktrees__*` until the user
/// renames it ([`State::Renamed`]), which only `install` does, by `claude mcp`,
/// on the user's click. A server under it that is not ours is not our concern
/// any more: we install beside it, under [`SERVER_KEY`].
pub const LEGACY_SERVER_KEY: &str = "worktrees";

/// What Claude's permission rules name the old server's tools by
/// (`mcp__worktrees` for all of them, `mcp__worktrees__<tool>` for one).
pub const LEGACY_TOOL_PREFIX: &str = "mcp__worktrees";

/// `claude mcp add` is a node program with a cold start; every shell-out here is
/// deadline-guarded so a wedged claude cannot freeze a Tauri command.
const ADD_TIMEOUT_SECS: u64 = 60;

// ── what we found ────────────────────────────────────────────────────────────

/// One `mcpServers` entry, judged.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Entry {
    /// The program claude would spawn.
    pub command: String,
    pub args: Vec<String>,
    /// `--mutations` is present, i.e. create/close/remove are exposed.
    pub mutations: bool,
    /// The command resolves to an executable file RIGHT NOW. False is the
    /// interesting case: a stanza left behind by a binary that moved fails at
    /// every session start and says nothing, and no amount of re-installing the
    /// CLI repairs it, because the stale path is in claude's config, not ours.
    pub command_ok: bool,
    /// This is OUR server, not somebody else's that happens to be keyed
    /// `worktrees`. Judged on what it RUNS (a `worktrees` binary with an `mcp`
    /// argument), never on the key — a foreign entry under our key must be
    /// reported and left alone, not overwritten.
    pub ours: bool,
}

impl Entry {
    /// Parse one `mcpServers` value.
    ///
    /// An http/sse entry has no `command` to judge and is FOREIGN by
    /// construction — reported, never overwritten. It deliberately does not
    /// return `None`: absent and "somebody else's server is sitting on our key"
    /// are opposite answers, and collapsing the second into the first makes the
    /// install button try to `claude mcp add` over a name that already exists,
    /// which fails with claude's own error after the user has clicked.
    ///
    /// `None` is reserved for a value that is not an object at all.
    fn parse(v: &serde_json::Value) -> Option<Entry> {
        if !v.is_object() {
            return None;
        }
        let Some(command) = v.get("command").and_then(|c| c.as_str()).map(str::to_string) else {
            let url = v.get("url").and_then(|u| u.as_str()).unwrap_or("(no command)");
            return Some(Entry {
                command: url.to_string(),
                args: Vec::new(),
                mutations: false,
                command_ok: false,
                ours: false,
            });
        };
        let args: Vec<String> = v
            .get("args")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let base = command.rsplit('/').next().unwrap_or(&command);
        let ours = crate::profile::is_cli_name(base) && args.iter().any(|a| a == "mcp");
        Some(Entry {
            mutations: args.iter().any(|a| a == "--mutations"),
            command_ok: crate::profile::is_exec(Path::new(&command)),
            ours,
            command,
            args,
        })
    }
}

/// The key OUR server is registered under in a parsed `~/.claude.json`, if it is
/// there at all.
///
/// Judged by `Entry::ours` — what the stanza RUNS — so a user who
/// `claude mcp add`ed it as `wt` is found, and a foreign server squatting on
/// our key is not. Exposed because the nav drag needs the same answer from the
/// other direction: `mention::server_name_for` has to name the server in a
/// token, and a second implementation of "is this ours" would be free to drift
/// from the one the install button trusts. [`SERVER_KEY`] first when ours is
/// there, so a user registered under both names is named by the new one.
pub fn our_key(user_claude_json: &serde_json::Value) -> Option<String> {
    let servers = user_claude_json.get("mcpServers")?.as_object()?;
    let ours = |v: &serde_json::Value| Entry::parse(v).is_some_and(|e| e.ours);
    if servers.get(SERVER_KEY).is_some_and(ours) {
        return Some(SERVER_KEY.to_string());
    }
    servers.iter().find(|(_, v)| ours(v)).map(|(k, _)| k.clone())
}

/// Whether one `mcpServers` value is a server of ours.
pub fn is_ours(v: &serde_json::Value) -> bool {
    Entry::parse(v).is_some_and(|e| e.ours)
}

/// Where a server was found. Ordered by how much we are willing to do about it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    User,
    Local,
    Project,
    /// An AI profile's own `mcp.json` (`profile::materialize`), which is not in
    /// claude's config at all — we hand it to claude with `--mcp-config`.
    Profile,
}

/// The verdict. One word for the UI to switch on, so the copy for each case
/// lives in exactly one place on each side.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum State {
    /// The configured AI command is not claude, so none of this applies. Say
    /// nothing, anywhere.
    NotApplicable,
    /// Installed, ours, resolvable, mutating. The finished state.
    Installed,
    /// Installed and working, but read-only — an orchestrator cannot create or
    /// close a place with it.
    ReadOnly,
    /// Installed, ours, and the binary it names is GONE. Repair, not install.
    Stale,
    /// Something else is sitting under our key. Report it; touch nothing.
    Foreign,
    /// Ours, working, and registered under [`LEGACY_SERVER_KEY`], alone or
    /// beside a [`SERVER_KEY`] entry (which then runs the same tools twice).
    /// Renaming is `install`: it changes the tools' names, so the permission
    /// rules that name the old ones ([`Status::old_rules`]) need the new name.
    Renamed,
    /// Not in user scope, but present somewhere that already covers this
    /// machine (local/project/profile). Nothing to do, and nothing to nag about.
    Elsewhere,
    /// Nothing anywhere, and there IS a `worktrees` binary to point at.
    Absent,
    /// Nothing anywhere, and no CLI to point a stanza at. The remedy is the
    /// installer, not this — the app's Updates section already owns that
    /// sentence, so this state exists to keep the MCP nudge quiet rather than to
    /// raise a second competing banner.
    CliMissing,
}

impl State {
    /// May the passive nudge appear for this state?
    ///
    /// **Only `Absent`.** `Stale` deliberately does not nudge — it warns, on its
    /// own line with its own dismissal, because a user who dismissed "install
    /// this" has not agreed to be silent about "the thing you installed is
    /// broken". That is the `init_dismissed` lesson (a dismissal keyed to one
    /// suggestion must not swallow a different one) applied here.
    pub fn nudgeable(self) -> bool {
        self == State::Absent
    }
    /// Is there an action the Settings panel should offer?
    pub fn actionable(self) -> bool {
        matches!(self, State::Absent | State::Stale | State::ReadOnly | State::Renamed)
    }
}

/// Everything the CLI prints and the app renders. Every nullable field is an
/// explicit `Option` that is NOT skipped, following `model.rs` — a consumer sees
/// the same key set every time.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Status {
    pub state: State,
    /// The resolved `ai_cmd` (`config::resolve_ai_cmd`), so the UI can say WHY
    /// when the answer is `not-applicable`.
    pub ai_cmd: String,
    /// Absolute path of the `claude` binary, when one is on PATH. `None` means
    /// we cannot run the install for them and must show the command instead.
    pub claude_bin: Option<String>,
    /// Absolute path of the `worktrees` binary a fresh stanza would name.
    pub worktrees_bin: Option<String>,
    /// The user-scope entry: the one under [`SERVER_KEY`] when there is one
    /// (ours or not), else ours under [`LEGACY_SERVER_KEY`].
    pub user: Option<Entry>,
    /// The key `user` is under.
    pub user_key: Option<String>,
    /// Ours is also under [`LEGACY_SERVER_KEY`] while `user` is under
    /// [`SERVER_KEY`]: two registrations of one server.
    pub also_old: bool,
    /// Claude permission rules that name the old tools (`<file>: <rule>`),
    /// read and never written: Claude's settings are the user's.
    pub old_rules: Vec<String>,
    /// Other scopes that already carry the server, in the order listed above.
    /// Carried so the UI can explain an `elsewhere` verdict rather than just
    /// asserting it.
    pub found_in: Vec<Scope>,
    /// The exact command that would be run — shown next to a copy button, and
    /// the whole answer when `claude_bin` is `None`. Always present when a
    /// `worktrees` binary was found, even in states where we would not run it.
    pub command: Option<String>,
    /// `~/.claude.json`, for a reveal button.
    pub config_path: String,
}

// ── reading ──────────────────────────────────────────────────────────────────

/// `~/.claude.json`.
pub fn claude_json_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    PathBuf::from(home).join(".claude.json")
}

/// Parsed `~/.claude.json`, or `null` if it is missing or malformed.
///
/// Lenient on purpose, exactly like `profile::read_lenient`: a claude config we
/// cannot parse means "we do not know", and the honest answer to that is to
/// offer the install and let `claude mcp add` — which CAN parse it — be the one
/// that refuses.
pub(crate) fn read_claude_json() -> serde_json::Value {
    read_claude_json_checked().unwrap_or(serde_json::Value::Null)
}

/// Migration must distinguish an empty config from an unreadable one.
pub(crate) fn read_claude_json_checked() -> Result<serde_json::Value, String> {
    match std::fs::read_to_string(claude_json_path()) {
        Ok(s) => serde_json::from_str(&s).map_err(|_| "Cannot parse Claude configuration; migration was not attempted.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(serde_json::Value::Null),
        Err(_) => Err("Cannot read Claude configuration; migration was not attempted.".into()),
    }
}

/// Judge one `mcpServers` map for our key.
fn entry_in(map: Option<&serde_json::Value>) -> Option<Entry> {
    map?.get("mcpServers")?.get(SERVER_KEY).and_then(Entry::parse)
}

/// Ours under the old key in one `mcpServers` map.
fn legacy_in(map: Option<&serde_json::Value>) -> Option<Entry> {
    map?.get("mcpServers")?.get(LEGACY_SERVER_KEY).and_then(Entry::parse).filter(|e| e.ours)
}

/// The key a stanza of ours takes where we write one (an AI profile's
/// `mcp.json`): the key the user's own registration of ours has, else
/// [`SERVER_KEY`]. So a profile session runs one server, under the name the
/// user's other sessions know it by, until the user renames it.
pub fn stanza_key(user_claude_json: &serde_json::Value) -> String {
    our_key(user_claude_json).unwrap_or_else(|| SERVER_KEY.to_string())
}

/// Claude's settings directory: `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
fn claude_settings_dir() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".claude"))
}

/// The permission rules in one settings value that name the old tools.
fn rules_naming_old_tools(settings: &serde_json::Value) -> Vec<String> {
    let Some(perms) = settings.get("permissions") else { return Vec::new() };
    ["allow", "ask", "deny"]
        .iter()
        .filter_map(|k| perms.get(*k).and_then(|v| v.as_array()))
        .flatten()
        .filter_map(|r| r.as_str())
        .filter(|r| *r == LEGACY_TOOL_PREFIX || r.starts_with(&format!("{LEGACY_TOOL_PREFIX}__")))
        .map(str::to_string)
        .collect()
}

/// Every Claude permission rule that names the old tools: the user's
/// settings, the project's (with `repo`) and each AI profile's, as
/// `<where>: <rule>`. Read only.
pub fn old_rules(repo: Option<&str>) -> Vec<String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let shown = |p: &Path| {
        let s = p.to_string_lossy().into_owned();
        match s.strip_prefix(&format!("{}/", home.trim_end_matches('/'))) {
            Some(rest) if !home.is_empty() => format!("~/{rest}"),
            _ => s,
        }
    };
    let mut files = vec![claude_settings_dir().join("settings.json")];
    if let Some(repo) = repo {
        files.push(Path::new(repo).join(".claude/settings.json"));
        files.push(Path::new(repo).join(".claude/settings.local.json"));
    }
    let mut out = Vec::new();
    for f in files {
        let Some(v) = std::fs::read_to_string(&f).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
            continue;
        };
        out.extend(rules_naming_old_tools(&v).into_iter().map(|r| format!("{}: {r}", shown(&f))));
    }
    for p in crate::profile::read_lenient().profiles.values() {
        if let Some(v) = &p.settings {
            out.extend(rules_naming_old_tools(v).into_iter().map(|r| format!("profile '{}': {r}", p.name)));
        }
    }
    out
}

/// Does the profile that would actually RUN already expose the server?
///
/// A profiled launch gets its own `mcp.json` (`profile.rs`), so such a user is
/// covered without ever touching claude's config — and, since a profile that
/// does not inherit the global adds `--strict-mcp-config`, a user-scope install
/// would not even reach that pane.
///
/// Deliberately the EFFECTIVE profile, not "any profile that has the box
/// ticked". A profile the user made once and never assigned says nothing about
/// the sessions they actually launch, and counting it would silence the offer
/// for someone who is not covered at all. With no repo in hand the question
/// collapses to the global default, which is the only profile that could apply
/// everywhere.
fn effective_profile_exposes_it(repo: Option<&str>) -> bool {
    let ps = crate::profile::read_lenient();
    let known: Vec<String> = ps.profiles.keys().cloned().collect();
    let id = crate::profile::resolve_profile_id_from(
        crate::envname::var("RIVERPUP_PROFILE").ok().as_deref(),
        repo.and_then(|r| ps.assignments.get(r)).map(|s| s.as_str()),
        ps.default_id.as_deref(),
        &known,
    );
    id.and_then(|id| ps.profiles.get(&id)).is_some_and(|p| p.worktrees_mcp)
}

/// The full verdict. `repo` is the project in focus, when there is one — it is
/// what makes the local and project scopes checkable; pass `None` from a
/// context with no repo (the app's Home screen) and those two are simply not
/// consulted.
pub fn status(repo: Option<&str>) -> Status {
    let ai_cmd = crate::config::resolve_ai_cmd(None);
    let wt = crate::profile::worktrees_bin().map(|p| p.to_string_lossy().into_owned());
    let command = wt.as_ref().map(|b| command_line(b, true));
    let mut st = Status {
        state: State::Absent,
        claude_bin: crate::profile::bin_on_path("claude").map(|p| p.to_string_lossy().into_owned()),
        worktrees_bin: wt,
        user: None,
        user_key: None,
        also_old: false,
        old_rules: old_rules(repo),
        found_in: Vec::new(),
        command,
        config_path: claude_json_path().to_string_lossy().into_owned(),
        ai_cmd: ai_cmd.clone(),
    };

    let cj = read_claude_json();
    (st.user, st.user_key, st.also_old) = user_scope(&cj);
    if st.user.is_some() {
        st.found_in.push(Scope::User);
    }
    let either = |m: Option<&serde_json::Value>| entry_in(m).is_some() || legacy_in(m).is_some();
    if let Some(repo) = repo {
        if either(cj.get("projects").and_then(|p| p.get(repo))) {
            st.found_in.push(Scope::Local);
        }
        let dot = Path::new(repo).join(".mcp.json");
        let parsed = std::fs::read_to_string(&dot).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
        if either(parsed.as_ref()) {
            st.found_in.push(Scope::Project);
        }
    }
    if effective_profile_exposes_it(repo) {
        st.found_in.push(Scope::Profile);
    }

    st.state = verdict(&st);
    st
}

/// The user-scope entry to judge, its key, and whether ours is ALSO under the
/// old key: the entry under [`SERVER_KEY`] (ours or not) first, else ours
/// under [`LEGACY_SERVER_KEY`].
fn user_scope(cj: &serde_json::Value) -> (Option<Entry>, Option<String>, bool) {
    let old = legacy_in(Some(cj));
    match (entry_in(Some(cj)), old) {
        (Some(e), old) => (Some(e), Some(SERVER_KEY.to_string()), old.is_some()),
        (None, Some(e)) => (Some(e), Some(LEGACY_SERVER_KEY.to_string()), false),
        (None, None) => (None, None, false),
    }
}

/// The state, from the facts in `st`.
///
/// Order matters, and it is not the obvious one: a BROKEN user entry must
/// out-rank "no CLI installed", because re-installing the CLI does not fix a
/// stale path in claude's config and telling that user to go to Updates sends
/// them somewhere that cannot help. A broken or read-only entry under the old
/// key says so first: repairing it is the same act as renaming it.
fn verdict(st: &Status) -> State {
    let renamed = st.user_key.as_deref() == Some(LEGACY_SERVER_KEY) || st.also_old;
    match &st.user {
        Some(e) if !e.ours => State::Foreign,
        Some(e) if !e.command_ok => State::Stale,
        Some(e) if !e.mutations => State::ReadOnly,
        Some(_) if renamed => State::Renamed,
        Some(_) => State::Installed,
        None if !st.found_in.is_empty() => State::Elsewhere,
        None if st.worktrees_bin.is_none() => State::CliMissing,
        None => State::Absent,
    }
}

/// The `claude mcp add` line, rendered for a human to read or paste. This is the
/// single source of the command: the installer below runs the same argv, so the
/// text on screen cannot drift from what the button does.
pub fn command_line(worktrees_bin: &str, mutations: bool) -> String {
    let tail = if mutations { " --mutations" } else { "" };
    format!("claude mcp add -s user {SERVER_KEY} -- {worktrees_bin} mcp{tail}")
}

// ── writing (via claude, never directly) ─────────────────────────────────────

/// What an install attempt did. A `CmdResult`-shaped answer rather than a bare
/// `Result` because the output is worth showing either way — `claude mcp add`
/// explains its own refusals better than we could paraphrase them.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Outcome {
    pub ok: bool,
    /// Combined stdout+stderr of every command run, in order.
    pub output: String,
    /// The status as re-read AFTER the attempt. The real success signal: the
    /// same shape as `update_cli`'s "the resolved CLI now reports the new
    /// version" check, and for the same reason — an installer that exits 0
    /// without having changed anything is the failure that looks like success.
    pub status: Status,
}

/// Install (or repair, or upgrade, or rename) the user-scope server.
///
/// Repair, upgrade and rename are the same act as install: `claude mcp add`
/// refuses a name that already exists, so an existing entry is REMOVED first,
/// and an entry of ours under the old key goes too. That is safe for exactly
/// the states this is reachable from — `Absent` has nothing to remove, and
/// `Stale`/`ReadOnly`/`Renamed` have entries we wrote and are replacing.
/// `Foreign` is refused here rather than in the UI, because this is also the
/// CLI's entry point: we do not delete a server we did not write.
pub fn install(repo: Option<&str>, mutations: bool) -> Result<Outcome, String> {
    let before = status(repo);
    match before.state {
        State::NotApplicable => {
            return Err(format!(
                "the AI command is `{}`, not claude — nothing to install into",
                before.ai_cmd
            ))
        }
        State::Foreign => {
            return Err(format!(
                "an MCP server named `{SERVER_KEY}` already exists and is not ours \
                 (it runs `{}`). Remove or rename it first — this will not overwrite it.",
                before.user.as_ref().map(|e| e.command.as_str()).unwrap_or("?")
            ))
        }
        _ => {}
    }
    let Some(claude) = before.claude_bin.clone() else {
        return Err("`claude` is not on PATH — run the command shown by hand".into());
    };
    let Some(wt) = before.worktrees_bin.clone() else {
        return Err("no `riverpup` binary found to point the server at — install the CLI first".into());
    };

    let mut output = String::new();
    // Replace rather than merge: `claude mcp add` errors on an existing name,
    // and the removal is scoped to `-s user`, so a local/project entry the user
    // made themselves is untouched. Ours under the OLD name goes only once the
    // new one is in, so a failed add leaves the server that worked.
    let keys = our_keys(&before);
    if keys.contains(&SERVER_KEY) {
        let out = run(&claude, &["mcp", "remove", SERVER_KEY, "-s", "user"])?;
        output.push_str(&out.1);
    }
    let mut args: Vec<&str> = vec!["mcp", "add", "-s", "user", SERVER_KEY, "--", &wt, "mcp"];
    if mutations {
        args.push("--mutations");
    }
    let (mut ok, text) = run(&claude, &args)?;
    output.push_str(&text);
    let added = |st: &Status| st.user_key.as_deref() == Some(SERVER_KEY) && st.user.as_ref().is_some_and(|e| e.ours && e.mutations == mutations);
    if ok && keys.contains(&LEGACY_SERVER_KEY) && added(&status(repo)) {
        let (o, text) = run(&claude, &["mcp", "remove", LEGACY_SERVER_KEY, "-s", "user"])?;
        ok &= o;
        output.push_str(&text);
    }

    // Trust the re-read, not the exit code.
    let after = status(repo);
    let landed = matches!(after.state, State::Installed | State::ReadOnly) && added(&after);
    if ok && !landed {
        output.push_str(
            "\n! `claude mcp add` exited 0 but the server is not in ~/.claude.json as expected.",
        );
    }
    Ok(Outcome { ok: ok && landed, output, status: after })
}

/// Remove the user-scope server. Offered in Settings so the panel is not a
/// one-way door — and refused for a foreign entry for the same reason `install`
/// refuses one.
pub fn uninstall(repo: Option<&str>) -> Result<Outcome, String> {
    let before = status(repo);
    if before.user.is_none() {
        return Err(format!("no user-scope `{SERVER_KEY}` MCP server to remove"));
    }
    if before.state == State::Foreign {
        return Err(format!(
            "the MCP server named `{SERVER_KEY}` is not ours — remove it with claude directly"
        ));
    }
    let keys = our_keys(&before);
    let Some(claude) = before.claude_bin.clone() else {
        let by_hand: Vec<String> = keys.iter().map(|k| format!("`claude mcp remove {k} -s user`")).collect();
        return Err(format!("`claude` is not on PATH — run {} by hand", by_hand.join(" and ")));
    };
    let (mut ok, mut output) = (true, String::new());
    for key in keys {
        let (o, text) = run(&claude, &["mcp", "remove", key, "-s", "user"])?;
        ok &= o;
        output.push_str(&text);
    }
    let after = status(repo);
    Ok(Outcome { ok: ok && after.user.is_none(), output, status: after })
}

/// The user-scope keys that hold an entry of ours, to remove before an add or
/// for an uninstall. Never a foreign entry's key.
fn our_keys(st: &Status) -> Vec<&'static str> {
    let mut keys = Vec::new();
    if st.user.as_ref().is_some_and(|e| e.ours) {
        keys.push(if st.user_key.as_deref() == Some(SERVER_KEY) { SERVER_KEY } else { LEGACY_SERVER_KEY });
    }
    if st.also_old {
        keys.push(LEGACY_SERVER_KEY);
    }
    keys
}

/// One deadline-guarded shell-out. Returns (success, stdout+stderr).
///
/// `claude` is a node program with a cold start measured at ~1.1s even for a
/// read; an unguarded wait here is a Tauri command that never returns. The pipes
/// are DRAINED on their own threads rather than after the wait — a child that
/// fills a 64K pipe buffer blocks forever on the write, so a `wait()`-then-read
/// shape deadlocks on exactly the chatty failure we most want to report.
pub(crate) fn run(claude: &str, args: &[&str]) -> Result<(bool, String), String> {
    use std::io::Read;
    use std::process::Stdio;
    let ctx = || format!("running `claude {}`", args.join(" "));
    let mut child = crate::childenv::command(claude)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", ctx()))?;
    let drain = |mut s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(s) = s.as_mut() {
                let _ = s.read_to_end(&mut b);
            }
            b
        })
    };
    let ho = drain(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let he = drain(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(ADD_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait().map_err(|e| format!("{}: {e}", ctx()))? {
            Some(st) => break st,
            None if std::time::Instant::now() > deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{}: timed out after {ADD_TIMEOUT_SECS}s", ctx()));
            }
            None => std::thread::sleep(std::time::Duration::from_millis(80)),
        }
    };
    let mut text = String::from_utf8_lossy(&ho.join().unwrap_or_default()).to_string();
    text.push_str(&String::from_utf8_lossy(&he.join().unwrap_or_default()));
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Ok((status.success(), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(cmd: &str, args: &[&str]) -> Entry {
        Entry::parse(&serde_json::json!({ "command": cmd, "args": args })).unwrap()
    }

    #[test]
    fn ours_is_judged_on_what_it_runs_not_on_the_key() {
        // The key is `worktrees` in every one of these; only the first two are
        // ours. A foreign entry under our key is the case that must never be
        // silently overwritten.
        assert!(ent("/usr/local/bin/worktrees", &["mcp"]).ours);
        assert!(ent("/Users/x/.local/bin/worktrees", &["mcp", "--mutations"]).ours);
        assert!(!ent("/usr/local/bin/worktrees", &["serve"]).ours); // right binary, wrong verb
        assert!(!ent("npx", &["some-other-mcp"]).ours);
        // An http entry carries no `command` at all, and must still be seen —
        // "somebody else holds our key" is the opposite of "nothing is there".
        let http = Entry::parse(&serde_json::json!({ "type": "http", "url": "http://x/mcp" })).unwrap();
        assert!(!http.ours);
        assert_eq!(http.command, "http://x/mcp");
        // Only a non-object is nothing.
        assert!(Entry::parse(&serde_json::json!("nonsense")).is_none());
    }

    #[test]
    fn mutations_is_read_off_the_args() {
        assert!(!ent("/bin/worktrees", &["mcp"]).mutations);
        assert!(ent("/bin/worktrees", &["mcp", "--mutations"]).mutations);
    }

    #[test]
    fn command_ok_is_a_live_filesystem_fact() {
        // The whole point of the `stale` state: the stanza parses fine and names
        // a path that is not there.
        assert!(!ent("/nonexistent/worktrees", &["mcp"]).command_ok);
        assert!(ent("/bin/sh", &["mcp"]).command_ok || cfg!(not(unix)));
    }

    #[test]
    fn only_absent_nudges() {
        // Stale warns on its own line and must not be silenced by a dismissal of
        // the install nudge — see `State::nudgeable`.
        assert!(State::Absent.nudgeable());
        for s in [State::Stale, State::ReadOnly, State::Renamed, State::Installed, State::Foreign, State::Elsewhere, State::CliMissing, State::NotApplicable] {
            assert!(!s.nudgeable(), "{s:?} must not nudge");
        }
        assert!(State::Stale.actionable());
        assert!(State::ReadOnly.actionable());
        assert!(State::Renamed.actionable());
        assert!(!State::Installed.actionable());
        assert!(!State::CliMissing.actionable());
    }

    #[test]
    fn the_rendered_command_is_the_one_we_would_run() {
        // The text on screen and the argv in `install` must not drift; this pins
        // the rendering, and `install` builds the same list.
        assert_eq!(
            command_line("/Users/x/.local/bin/riverpup", true),
            "claude mcp add -s user riverpup -- /Users/x/.local/bin/riverpup mcp --mutations"
        );
        assert_eq!(
            command_line("/opt/homebrew/bin/riverpup", false),
            "claude mcp add -s user riverpup -- /opt/homebrew/bin/riverpup mcp"
        );
    }

    #[test]
    fn states_serialize_as_kebab_slugs() {
        for (s, w) in [
            (State::NotApplicable, "not-applicable"),
            (State::Installed, "installed"),
            (State::ReadOnly, "read-only"),
            (State::Stale, "stale"),
            (State::Foreign, "foreign"),
            (State::Renamed, "renamed"),
            (State::Elsewhere, "elsewhere"),
            (State::Absent, "absent"),
            (State::CliMissing, "cli-missing"),
        ] {
            assert_eq!(serde_json::to_string(&s).unwrap(), format!("\"{w}\""));
        }
        assert_eq!(serde_json::to_string(&Scope::User).unwrap(), "\"user\"");
    }

    /// A status built from one `~/.claude.json`, the way `status` builds it.
    fn judged(cj: serde_json::Value) -> Status {
        let (user, user_key, also_old) = user_scope(&cj);
        let mut st = Status {
            state: State::Absent,
            ai_cmd: "claude".into(),
            claude_bin: None,
            worktrees_bin: Some("/bin/sh".into()),
            found_in: if user.is_some() { vec![Scope::User] } else { Vec::new() },
            user,
            user_key,
            also_old,
            old_rules: Vec::new(),
            command: None,
            config_path: String::new(),
        };
        st.state = verdict(&st);
        st
    }

    #[test]
    fn an_old_registration_of_ours_is_renamed_and_never_one_that_is_not_ours() {
        // `Entry::ours` reads the command's base name, and none of these
        // exists, so each reads as stale first: a broken old registration
        // says so, since repairing it is the same act as renaming it. Each is
        // then marked working to judge the rest.
        let old = judged(serde_json::json!({ "mcpServers": { "worktrees": { "command": "/nowhere/worktrees", "args": ["mcp", "--mutations"] } } }));
        assert_eq!((old.state, old.user_key.as_deref(), old.also_old), (State::Stale, Some("worktrees"), false));

        let mut st = judged(serde_json::json!({ "mcpServers": { "worktrees": { "command": "/nowhere/worktrees", "args": ["mcp", "--mutations"] } } }));
        st.user.as_mut().unwrap().command_ok = true;
        assert_eq!(verdict(&st), State::Renamed, "ours, working, under the old key");
        assert_eq!(our_keys(&st), vec![LEGACY_SERVER_KEY]);

        let mut both = judged(serde_json::json!({ "mcpServers": {
            "riverpup": { "command": "/nowhere/riverpup", "args": ["mcp", "--mutations"] },
            "worktrees": { "command": "/nowhere/worktrees", "args": ["mcp"] },
        } }));
        assert_eq!((both.user_key.as_deref(), both.also_old), (Some("riverpup"), true));
        both.user.as_mut().unwrap().command_ok = true;
        assert_eq!(verdict(&both), State::Renamed, "two registrations of one server");
        assert_eq!(our_keys(&both), vec![SERVER_KEY, LEGACY_SERVER_KEY]);

        let mut new = judged(serde_json::json!({ "mcpServers": { "riverpup": { "command": "/nowhere/riverpup", "args": ["mcp", "--mutations"] } } }));
        new.user.as_mut().unwrap().command_ok = true;
        assert_eq!(verdict(&new), State::Installed);

        // Someone else's `worktrees` server is no longer ours to judge: absent,
        // and an install goes beside it and never removes it.
        let theirs = judged(serde_json::json!({ "mcpServers": { "worktrees": { "url": "https://example.invalid/mcp" } } }));
        assert_eq!((theirs.state, theirs.user_key.clone(), our_keys(&theirs).len()), (State::Absent, None, 0));
        // Someone else's under the NEW key is foreign, and ours under the old
        // one is never removed for it.
        let squat = judged(serde_json::json!({ "mcpServers": {
            "riverpup": { "url": "https://example.invalid/mcp" },
            "worktrees": { "command": "/nowhere/worktrees", "args": ["mcp"] },
        } }));
        assert_eq!(squat.state, State::Foreign);
        assert_eq!(our_keys(&squat), vec![LEGACY_SERVER_KEY], "only ours, never the squatter");
    }

    #[test]
    fn a_profile_stanza_takes_the_users_name_for_our_server() {
        let ours = serde_json::json!({ "command": "/x/worktrees", "args": ["mcp"] });
        assert_eq!(stanza_key(&serde_json::Value::Null), "riverpup");
        assert_eq!(stanza_key(&serde_json::json!({ "mcpServers": { "worktrees": ours } })), "worktrees");
        assert_eq!(stanza_key(&serde_json::json!({ "mcpServers": { "wt": ours } })), "wt");
        assert_eq!(
            stanza_key(&serde_json::json!({ "mcpServers": { "worktrees": ours, "riverpup": { "command": "/x/riverpup", "args": ["mcp"] } } })),
            "riverpup",
            "renamed, with the old one still there: the new name"
        );
        assert_eq!(stanza_key(&serde_json::json!({ "mcpServers": { "worktrees": { "url": "https://example.invalid" } } })), "riverpup");
    }

    #[test]
    fn the_rules_to_update_are_the_ones_naming_the_old_tools() {
        let v = serde_json::json!({ "permissions": {
            "allow": ["mcp__worktrees__create_worktree", "mcp__worktrees", "Bash(git status)", "mcp__riverpup__send"],
            "ask": ["mcp__worktrees-app__list_places"],
            "deny": ["mcp__worktrees__remove_worktree"],
        } });
        assert_eq!(
            rules_naming_old_tools(&v),
            ["mcp__worktrees__create_worktree", "mcp__worktrees", "mcp__worktrees__remove_worktree"]
        );
        assert!(rules_naming_old_tools(&serde_json::json!({})).is_empty());
    }
}
