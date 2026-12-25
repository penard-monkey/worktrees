//! Read-only Codex session discovery and activity. Codex owns these files.

use std::io::{BufRead, BufReader};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// `$CODEX_HOME`, else `~/.codex`.
pub fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"))
}

/// The user's own default model, read from `config.toml` (never written):
/// the first top-level `model = "…"`.
pub fn configured_model() -> Option<String> {
    let text = std::fs::read_to_string(codex_home().join("config.toml")).ok()?;
    configured_model_in(&text)
}

pub fn configured_model_in(text: &str) -> Option<String> {
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            return None; // top-level keys only
        }
        if let Some(rest) = l.strip_prefix("model").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
            return Some(rest.trim().trim_matches('"').to_string()).filter(|m| !m.is_empty());
        }
    }
    None
}

fn sessions_dir() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".codex"))
        .join("sessions")
}

/// Codex's model cache (`$CODEX_HOME/models_cache.json`, which Codex writes
/// from its server's list): each model's `display_name` and how many effort
/// levels (`supported_reasoning_levels`) it offers. Read-only; empty when
/// there is no cache. A model with fewer than two skips Codex's effort list,
/// so Enter on it in `/model`'s first step applies it and SAVES it.
pub fn model_efforts() -> Vec<(String, usize)> {
    let path = sessions_dir().with_file_name("models_cache.json");
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    model_efforts_in(&text)
}

pub fn model_efforts_in(text: &str) -> Vec<(String, usize)> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    v.get("models")
        .and_then(|m| m.as_array())
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let name = m.get("display_name")?.as_str()?.to_string();
            let n = m.get("supported_reasoning_levels").and_then(|l| l.as_array()).map_or(0, Vec::len);
            Some((name, n))
        })
        .collect()
}

/// An eligible conversation in this exact place. Use the same selection rule
/// for auto-resume and the actual launch, including subagent/exec exclusions.
pub fn session_present(cwd: &str) -> bool {
    resume_id(cwd).is_some()
}

pub fn resume_id(cwd: &str) -> Option<String> {
    resume_id_in(&sessions_dir(), &physical(cwd))
}

/// The path as codex will have recorded it. Codex writes the cwd it was
/// launched in, and on macOS `/tmp` and `/var` are symlinks into `/private`,
/// so a caller holding the symlinked spelling would match nothing. Both sides
/// are physical today (the CLI realpaths everything, `pwd -P`), which is why
/// this is belt-and-braces rather than a fix — and why it falls back to the
/// string it was given rather than refusing when the path cannot be resolved.
fn physical(cwd: &str) -> String {
    std::fs::canonicalize(cwd)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| cwd.to_string())
}

/// Search all history at launch (unlike the bounded activity poll).
///
/// Ordered by rollout START time (the file name), never by mtime or by last
/// update. That is deliberately NOT codex's own `--last`, which takes the most
/// recently UPDATED thread: under `--last` a sibling place still being typed
/// into outranks this place's own older conversation, which is the bug. Start
/// time also makes this agree with `latest_rollout`, so "the session we resume"
/// and "the session we read activity from" are the same one.
fn resume_id_in(root: &Path, cwd: &str) -> Option<String> {
    fn walk(dir: &Path, depth: u8, cwd: &str) -> Option<String> {
        for path in sorted_desc(dir, depth < 3) {
            if depth < 3 {
                if let Some(id) = walk(&path, depth + 1, cwd) { return Some(id); }
            } else if path.extension().is_some_and(|x| x == "jsonl") {
                let Some(meta) = session_meta(&path) else { continue };
                if !is_user_thread(&meta, cwd) { continue; }
                let Some(id) = meta.get("id").and_then(|v| v.as_str()) else { continue };
                // A thread whose every turn failed (Codex refused its model)
                // is not a session: resuming it would resume nothing, and it
                // must not stop the brief opener from being sent again.
                if only_failed(&path) { continue; }
                // Only UUIDs: Codex also accepts names, whose lookup need not
                // identify this rollout. Never pass arbitrary metadata as argv.
                if is_uuid(id) { return Some(id.to_string()); }
            }
        }
        None
    }
    walk(root, 0, cwd)
}

/// A rollout that holds turns and every one of them failed. Only a small file
/// can be one (a refused start is about ten lines), so a large one is never
/// read for this.
pub fn only_failed(path: &Path) -> bool {
    const MAX: u64 = 64 * 1024;
    if std::fs::metadata(path).map(|m| m.len() > MAX).unwrap_or(true) {
        return false;
    }
    let Ok(text) = std::fs::read_to_string(path) else { return false };
    let (mut done, mut failed) = (0, 0);
    for l in text.lines().filter(|l| l.contains("\"task_complete\"")) {
        match rollout_turn(&[l.to_string()]) {
            Some(Turn::Failed { .. }) => failed += 1,
            Some(_) => done += 1,
            None => {}
        }
    }
    failed > 0 && done == 0
}

/// A canonical 8-4-4-4-12 hex UUID: the only session id that may reach argv.
pub fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| if [8, 13, 18, 23].contains(&i) { b == b'-' } else { b.is_ascii_hexdigit() })
}

/// The rollout among `open` (paths a Codex process holds open) that records a
/// user thread in `cwd`, as that thread's UUID. A resumed Codex keeps the
/// thread's rollout open and appends to it, so this is the conversation the
/// process runs — exactly, where `resume_id` is only the newest one started
/// in the place. Sub-agent and `exec` rollouts never match (`is_user_thread`).
///
/// After `/clear` and a turn the process holds BOTH the old and the new
/// thread's rollouts (group-chat §3.3, measured on 0.167.0), so this is the
/// NEWEST STARTED of the held user threads: `session_meta.timestamp`, then
/// the rollout's name, which begins with its start time. The first one found
/// used to win, and a restart after `/clear` could resume the older thread.
pub fn held_thread(open: &[PathBuf], cwd: &str) -> Option<String> {
    held_thread_in(&sessions_dir(), open, cwd)
}

fn held_thread_in(sessions: &Path, open: &[PathBuf], cwd: &str) -> Option<String> {
    held_rollout_in(sessions, open, cwd).map(|(id, _)| id)
}

/// [`held_thread`], with the rollout's path: what a share binds and reads.
pub fn held_rollout(open: &[PathBuf], cwd: &str) -> Option<(String, PathBuf)> {
    held_rollout_in(&sessions_dir(), open, cwd)
}

fn held_rollout_in(sessions: &Path, open: &[PathBuf], cwd: &str) -> Option<(String, PathBuf)> {
    let root = std::fs::canonicalize(sessions).unwrap_or_else(|_| sessions.to_path_buf());
    let cwd = physical(cwd);
    open.iter()
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()).starts_with(&root))
        .filter_map(|p| {
            let meta = session_meta(p)?;
            let id = meta.get("id")?.as_str()?;
            if !(is_user_thread(&meta, &cwd) && is_uuid(id)) {
                return None;
            }
            let started = meta.get("timestamp").and_then(|t| t.as_str()).unwrap_or("").to_string();
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Some(((started, name), (id.to_string(), p.clone())))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, v)| v)
}

fn sorted_desc(dir: &Path, dirs: bool) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir() == dirs).collect();
    v.sort_by(|a, b| b.cmp(a));
    v
}

fn session_meta(path: &Path) -> Option<serde_json::Value> {
    let mut first = String::new();
    BufReader::new(std::fs::File::open(path).ok()?).read_line(&mut first).ok()?;
    if !first.ends_with('\n') { return None; }
    let value: serde_json::Value = serde_json::from_str(&first).ok()?;
    (value.get("type")?.as_str()? == "session_meta").then(|| value.get("payload").cloned()).flatten()
}

/// Day directories to search, newest first, when looking for a place's rollout.
/// A codex session left open for longer than this keeps writing into the file
/// it STARTED in, so its model simply goes unshown — the cheap failure, versus
/// listing every day dir ever written on a 3s poll.
const ROLLOUT_DAYS: usize = 14;

/// Whether a rollout's `session_meta` payload is a session the user is TALKING
/// to in `cwd`. Codex also writes rollouts for its own sub-agents (the
/// auto-review "guardian": `source: {subagent: …}`, `parent_thread_id` set) in
/// the same cwd, and those start AFTER the session that spawned them — so
/// without this the newest rollout is routinely the reviewer, and the label
/// names `codex-auto-review` instead of the model the user chose.
///
/// `codex exec` runs are excluded for the same reason: `source: "exec"`, no
/// parent, same cwd. A script or an agent running `codex exec` in the worktree
/// would otherwise become "the newest session" and hijack the dot, the
/// worked stamp and the label — and stay newest long after it exited.
///
/// Still ambiguous: two INTERACTIVE sessions in one cwd (a second `codex`
/// opened by hand beside the managed one). The newer one wins, whichever the
/// user is looking at; one provider session per place is the app's rule, and
/// this does not try to enforce it.
fn is_user_thread(meta: &serde_json::Value, cwd: &str) -> bool {
    let source = meta.get("source");
    meta.get("cwd").and_then(|c| c.as_str()) == Some(cwd)
        && meta.get("parent_thread_id").is_none_or(|p| p.is_null())
        && source.and_then(|s| s.get("subagent")).is_none()
        && source.and_then(|s| s.as_str()) != Some("exec")
}

/// The newest rollout file for a user thread in `cwd` (see `is_user_thread`),
/// looking back `ROLLOUT_DAYS` day dirs. Rollout names begin with their start
/// time, so the first match in descending name order is the newest session.
pub fn latest_rollout(cwd: &str) -> Option<PathBuf> {
    let mut days = Vec::new();
    'walk: for year in sorted_desc(&sessions_dir(), true) {
        for month in sorted_desc(&year, true) {
            for day in sorted_desc(&month, true) {
                days.push(day);
                if days.len() == ROLLOUT_DAYS {
                    break 'walk;
                }
            }
        }
    }
    let cwd = physical(cwd);
    days.iter().flat_map(|d| sorted_desc(d, false)).find(|path| {
        path.extension().is_some_and(|x| x == "jsonl") && user_thread_cwd(path).as_deref() == Some(cwd.as_str())
    })
}

/// Per rollout: the cwd of the user thread it records, or `None` for a
/// sub-agent's (or a first line that does not parse). A rollout's first line
/// never changes once written, and it carries codex's whole base prompt (20KB+),
/// so it is read once per file rather than once per lookup on the poll.
static THREAD_CWD: Mutex<Option<HashMap<PathBuf, Option<String>>>> = Mutex::new(None);

fn user_thread_cwd(path: &Path) -> Option<String> {
    let mut guard = THREAD_CWD.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some(v) = cache.get(path) {
        return v.clone();
    }
    let mut first = String::new();
    BufReader::new(std::fs::File::open(path).ok()?).read_line(&mut first).ok()?;
    // Codex creates the file a few seconds before it finishes writing the
    // first line. A partial line is "not yet", not "not a match" — caching
    // it would hide the session it is about to become.
    if !first.ends_with('\n') {
        return None;
    }
    let cwd = serde_json::from_str::<serde_json::Value>(&first).ok().and_then(|v| {
        let meta = v.get("payload")?;
        let cwd = meta.get("cwd")?.as_str()?;
        is_user_thread(meta, cwd).then(|| cwd.to_string())
    });
    cache.insert(path.to_path_buf(), cwd.clone());
    cwd
}

/// The model named by the newest `turn_context` or `thread_settings_applied`
/// among rollout `lines` (oldest first). A turn's context carries the model it
/// ran on; the settings event is written the moment `/model` is used, before
/// any turn, so a switch shows without waiting for the next message.
pub fn rollout_model(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(l).ok()?;
        let m = match v.get("type")?.as_str()? {
            "turn_context" => v.pointer("/payload/model")?,
            "event_msg" if v.pointer("/payload/type")?.as_str()? == "thread_settings_applied" => {
                v.pointer("/payload/thread_settings/model")?
            }
            _ => return None,
        };
        let m = m.as_str()?;
        (!m.is_empty()).then(|| m.to_string())
    })
}

// ── permissions ─────────────────────────────────────────────────────────────

/// How much a Worktrees-launched Codex may do without asking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permissions {
    /// Codex's own default: it asks.
    Ask,
    /// `--approve-for-me`: a reviewer decides each request, inside the
    /// workspace-write sandbox. The default — the analogue of Claude's auto mode.
    AutoReview,
    /// `--dangerously-bypass-approvals-and-sandbox`.
    Full,
}

impl Permissions {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "ask" => Some(Self::Ask),
            "auto-review" => Some(Self::AutoReview),
            "full" => Some(Self::Full),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::AutoReview => "auto-review",
            Self::Full => "full",
        }
    }
}

/// The engine's host policy (worktrees-api `hostpolicy`): loaded from
/// `host-policy.json` at the engine's boot and set again by the Settings click,
/// never by a client loading. Wins over env and config so a Settings change
/// applies to the very next launch. The CLI and MCP-launched lanes never set
/// it, so they keep env and config.
static PERMISSIONS_OVERRIDE: Mutex<Option<Permissions>> = Mutex::new(None);

pub fn set_permissions_override(p: Option<Permissions>) {
    *PERMISSIONS_OVERRIDE.lock().unwrap_or_else(|e| e.into_inner()) = p;
}

/// host policy > `$RIVERPUP_CODEX_PERMISSIONS` > `codex_permissions` user
/// config > auto-review. An unknown value falls through rather than failing a
/// launch.
pub fn permissions() -> Permissions {
    if let Some(p) = *PERMISSIONS_OVERRIDE.lock().unwrap_or_else(|e| e.into_inner()) {
        return p;
    }
    let env = crate::envname::var("RIVERPUP_CODEX_PERMISSIONS").ok();
    let cfg = crate::config::user_cfg("codex_permissions");
    permissions_from(env.as_deref(), cfg.as_deref())
}

pub fn permissions_from(env: Option<&str>, cfg: Option<&str>) -> Permissions {
    env.and_then(Permissions::parse)
        .or_else(|| cfg.and_then(Permissions::parse))
        .unwrap_or(Permissions::AutoReview)
}

/// The variable `permissions()` reads below host policy.
pub const PERMISSIONS_ENV: &str = "RIVERPUP_CODEX_PERMISSIONS";

/// `permissions()`, and what decided it: host policy > env > user config >
/// the default — the same order, so a host value set from Settings outranks
/// the variable (`origin_agrees_with_permissions`).
pub fn permissions_origin() -> (Permissions, crate::config::Origin) {
    let host = *PERMISSIONS_OVERRIDE.lock().unwrap_or_else(|e| e.into_inner());
    let env = crate::config::env_var(PERMISSIONS_ENV);
    let cfg = crate::config::user_cfg("codex_permissions");
    permissions_origin_from(host, env, cfg.as_deref())
}

pub fn permissions_origin_from(
    host: Option<Permissions>,
    env: Option<crate::config::EnvVar>,
    cfg: Option<&str>,
) -> (Permissions, crate::config::Origin) {
    use crate::config::Source;
    let (p, source) = if let Some(p) = host {
        (p, Source::Host)
    } else if let Some(p) = env.as_ref().and_then(|e| Permissions::parse(&e.value)) {
        (p, Source::Env)
    } else if let Some(p) = cfg.and_then(Permissions::parse) {
        (p, Source::Config)
    } else {
        (Permissions::AutoReview, Source::Default)
    };
    (p, crate::config::Origin { source, env })
}

/// Codex arguments (already shell-quoted) for `mode` in a worktree whose git
/// common dir is `git_common`.
///
/// Auto-review needs two holes in the workspace-write sandbox, both measured
/// live (codex exec, 0.157.1) in a linked worktree:
/// - the git COMMON dir must be writable, or `git add`/`commit` die on
///   `<main>/.git/worktrees/<name>/index.lock` ("Operation not permitted") —
///   a linked worktree's index and every object live outside it;
/// - network, or `git push`/`gh` cannot resolve github.com.
/// Without a common dir (not a repo?) the flag is omitted rather than guessed.
pub fn permission_flags(mode: Permissions, git_common: Option<&str>) -> Vec<String> {
    let q = crate::profile::shell_quote;
    match mode {
        Permissions::Ask => Vec::new(),
        Permissions::Full => vec!["--dangerously-bypass-approvals-and-sandbox".into()],
        Permissions::AutoReview => {
            let mut v = vec!["--approve-for-me".to_string()];
            if let Some(dir) = git_common.filter(|d| !d.is_empty()) {
                let toml = format!("sandbox_workspace_write.writable_roots=[{}]", toml_str(dir));
                v.push("-c".into());
                v.push(q(&toml));
            }
            v.push("-c".into());
            v.push("sandbox_workspace_write.network_access=true".into());
            v
        }
    }
}

/// A TOML basic string.
fn toml_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// The repo's git common dir as a real path (the sandbox compares real paths:
/// on macOS `/tmp` is `/private/tmp`).
pub fn git_common_dir(wt: &str) -> Option<String> {
    let raw = crate::git::git_out(wt, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?;
    let p = std::fs::canonicalize(raw.trim()).ok()?;
    Some(p.to_string_lossy().into_owned())
}

/// Everything `ops::ai_launch_for` adds to a Codex launch in `wt`.
pub fn launch_flags(wt: &str) -> Vec<String> {
    let mode = permissions();
    let common = if mode == Permissions::AutoReview { git_common_dir(wt) } else { None };
    permission_flags(mode, common.as_deref())
}

/// Where a codex thread's CURRENT turn stands, per the newest turn-boundary
/// record in its rollout. Codex writes no status file, but since 0.15x every
/// turn is bracketed in the rollout: `task_started` when it begins, then
/// `task_complete` (carrying `completed_at`) or `turn_aborted` (Esc). Measured
/// on 0.157.1, 2026-09-26 (`findings.md`): legacy `notify` reports only the
/// completion and nothing at all for an interrupt, so the rollout is the one
/// source that can end a busy turn either way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Turn {
    /// A turn is running — possibly parked on an approval prompt, which
    /// nothing codex writes tells apart from a command that is simply running.
    Busy,
    /// The last turn finished at `at` (epoch seconds, codex's own
    /// `completed_at`, else the record's own RFC3339 `timestamp` — CONTENT
    /// either way, never the file's mtime, which a live session keeps moving).
    /// `None` only when the record carries neither.
    Done { at: Option<i64>, turn_id: Option<String> },
    /// The last turn was interrupted. Not work to be told about: the user was
    /// at the prompt when it stopped.
    Aborted,
    /// The last turn ended in an ERROR (`task_complete.error`): Codex refused
    /// the model, the account is over its limit, the login lapsed. Nothing ran,
    /// so it is neither finished work nor idle-by-choice. `kind` is
    /// `codex_error_info` where Codex gives one — a refinement only, since the
    /// code's spelling changed between releases (`model_not_found` in a
    /// 0.174.0 rollout, `modelNotFound` over its protocol, absent in 0.160.1's
    /// protocol): the failure is "the turn carries an error".
    Failed { at: Option<i64>, message: String, kind: Option<String> },
}

/// An error message as one bounded line: it is Codex's text and reaches a
/// notice, a tool answer and the chat.
fn one_line(s: &str) -> String {
    let flat: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let flat = flat.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(300).collect()
}

/// The state of the newest turn among rollout `lines` (oldest first), or
/// `None` when the lines hold no turn boundary at all — a fresh session, or a
/// tail filled by one enormous tool result, which the caller treats as "no new
/// answer" rather than "idle". Reads only record TYPES and codex's own
/// timestamps/ids; `last_agent_message` is content and is never looked at.
pub fn rollout_turn(lines: &[String]) -> Option<Turn> {
    lines.iter().rev().find_map(|l| {
        // Cheap reject before a parse: most lines are token counts and items.
        if !(l.contains("\"task_") || l.contains("\"turn_aborted\"")) {
            return None;
        }
        let v: serde_json::Value = serde_json::from_str(l).ok()?;
        if v.get("type")?.as_str()? != "event_msg" {
            return None;
        }
        let p = v.get("payload")?;
        match p.get("type")?.as_str()? {
            "task_started" => Some(Turn::Busy),
            "task_complete" if p.get("error").is_some_and(|e| !e.is_null()) => {
                let e = &p["error"];
                // A string, or `{message, codex_error_info}`; the info is a
                // string (`model_not_found`) or a one-key object.
                let message = e.as_str().or_else(|| e.get("message").and_then(|m| m.as_str())).unwrap_or("Codex reported an error").to_string();
                let kind = e.get("codex_error_info").and_then(|k| match k {
                    serde_json::Value::String(s) => Some(s.clone()),
                    serde_json::Value::Object(o) => o.keys().next().cloned(),
                    _ => None,
                });
                Some(Turn::Failed {
                    at: p.get("completed_at").and_then(|c| c.as_i64()).or_else(|| v.get("timestamp").and_then(|t| t.as_str()).and_then(crate::sysclock::parse_iso8601)),
                    message: one_line(&message),
                    kind,
                })
            }
            "task_complete" => Some(Turn::Done {
                at: p.get("completed_at").and_then(|c| c.as_i64()).or_else(|| {
                    v.get("timestamp").and_then(|t| t.as_str()).and_then(crate::sysclock::parse_iso8601)
                }),
                turn_id: p.get("turn_id").and_then(|t| t.as_str()).map(str::to_string),
            }),
            "turn_aborted" => Some(Turn::Aborted),
            _ => None,
        }
    })
}

/// How far `rollout_turn_since` reads per step backwards. Small, because the
/// usual call covers one poll's growth — a few KiB of a streaming turn — and
/// stops at its floor inside the first step.
pub const TURN_SCAN_CHUNK: u64 = 64 * 1024;

/// The newest turn boundary in `path`'s first `end` bytes, among the lines
/// that were NOT yet complete at byte `floor` — `None` when there is none, which
/// means the newest boundary (if any) is the one an earlier read up to `floor`
/// found. `floor = 0` asks about the whole file.
///
/// Reads backwards in `TURN_SCAN_CHUNK` steps and stops at the first boundary
/// or at the floor, whichever comes first. A tail of fixed size is not enough:
/// a long turn's tool output pushes its `task_started` megabytes back (one was
/// 1.2 MB from the end of its rollout, measured 2026-10-03), and a window that
/// misses it reads a running turn as idle. A line split by a step is carried
/// whole into the next one before it is decoded, so neither a marker nor a
/// multi-byte character is ever cut at a seam.
pub fn rollout_turn_since(path: &Path, end: u64, floor: u64) -> std::io::Result<Option<Turn>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let mut pos = end.min(f.metadata()?.len());
    // `buf` holds bytes [start, start + buf.len()): a chunk, then the front of
    // the chunk before it — a line whose start is still further back.
    let mut carry: Vec<u8> = Vec::new();
    loop {
        let start = pos.saturating_sub(TURN_SCAN_CHUNK);
        let mut buf = vec![0; (pos - start) as usize];
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buf)?;
        buf.extend_from_slice(&carry);
        // `hi` is the index of the current line's terminator (or the end of the
        // read, for an unterminated last line), newest line first.
        let mut hi = buf.len();
        loop {
            let lo = match buf[..hi].iter().rposition(|&b| b == b'\n') {
                Some(nl) => nl + 1,
                None if start == 0 => 0,
                None => break,
            };
            // Complete at `floor`: an earlier read already weighed this line.
            if start + (hi as u64) < floor {
                return Ok(None);
            }
            if let Some(t) = turn_of_line(&buf[lo..hi]) {
                return Ok(Some(t));
            }
            if lo == 0 {
                return Ok(None);
            }
            hi = lo - 1;
        }
        carry = buf[..hi].to_vec();
        pos = start;
    }
}

/// `rollout_turn` for one raw line, with the cheap reject done on the bytes so
/// a scan through megabytes of tool output decodes almost nothing.
fn turn_of_line(line: &[u8]) -> Option<Turn> {
    let has = |n: &[u8]| line.windows(n.len()).any(|w| w == n);
    if !(has(b"\"task_") || has(b"\"turn_aborted\"")) {
        return None;
    }
    rollout_turn(&[String::from_utf8_lossy(line).into_owned()])
}

/// The footer Codex's approval modals end on — a command, a file edit, a
/// permission grant — captured from the 0.157.1 TUI (`findings.md`).
pub(crate) const APPROVAL_FOOTER: &str = "Press enter to confirm or esc to cancel";
/// The footers of a plan-mode `request_user_input` modal: one question, or
/// the last of several (the key-hint strings in the 0.157.1 binary).
pub(crate) const QUESTION_FOOTERS: [&str; 2] = ["to submit answer", "to submit all"];
/// The footers of the folder-access prompt, which comes before any rollout
/// exists: 0.160.1 on its own (`esc quit`, fixture `codex-trust/0.160.1`) and
/// attached to its daemon (`esc back`, upstream's own snapshots), and 0.177.3,
/// which says `esc back` at startup too and adds `· ⌃c quit` when the row
/// has room for it (fixtures `codex-trust/0.177.3`; upstream drops the quit
/// hint rather than wrap it). Matched at the END of the screen.
pub(crate) const TRUST_FOOTERS: [&str; 3] =
    ["enter continue · esc quit", "enter continue · esc back", "enter continue · esc back · ⌃c quit"];

/// Whether a captured Codex pane is sitting on a modal that waits for the
/// user: an approval (command, edits, permissions), a plan-mode question, or
/// the first-run folder-trust prompt.
/// Nothing Codex writes to disk says so — the rollout's last record is the
/// same pending tool call whether the command is running or awaiting a yes,
/// and legacy `notify` has no approval event — so the screen is the witness.
///
/// Keyed on the modal's FOOTER being the bottom of the screen, not on its
/// question line anywhere in it: history can quote "Would you like to run the
/// following command?" (a diff of this very file), but only a live modal puts
/// its key hints below everything else, where the composer otherwise sits.
/// The last two lines are joined so a narrow pane that wraps the footer still
/// matches. An answered modal leaves no trace, scrollback included, so this
/// can never stick. A modal whose footer is not listed here reads as busy —
/// the quiet failure, where a false amber dot would cry wolf.
pub fn waiting_on_screen(screen: &str) -> bool {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let tail = lines[lines.len().saturating_sub(2)..].join(" ");
    tail.contains(APPROVAL_FOOTER) || QUESTION_FOOTERS.iter().any(|f| tail.contains(f))
        || TRUST_FOOTERS.iter().any(|f| tail.ends_with(f))
}

/// Composer content from a captured Codex TUI. Unknown layouts are not evidence
/// of submission. The model/path footer anchors the live prompt so transcript
/// messages (including old paste placeholders) cannot stand in for the composer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Composer {
    Empty,
    Text(String),
}

pub fn composer_on_screen(screen: &str) -> Option<Composer> {
    if waiting_on_screen(screen) {
        return None;
    }
    let lines: Vec<&str> = screen.lines().map(str::trim_end).collect();
    let prompt = lines.iter().rposition(|l| l.starts_with("› ") || *l == "›")?;
    let below = &lines[prompt + 1..];
    // The status line has a model followed by a directory. Navigation hints
    // also contain separators, so a separator alone cannot identify it.
    let status = below.iter().rposition(|line| {
        let Some((model, rest)) = line.strip_prefix("  ").and_then(|l| l.split_once(" · ")) else {
            return false;
        };
        let path = rest.split(" · ").next().unwrap_or("").trim();
        !model.trim().is_empty() && (path.starts_with('/') || path.starts_with("~/") || path == "~")
    });
    // While typing mid-turn, Codex can replace the entire status line with
    // this queue hint and a context percentage. It can delimit occupied input,
    // but is not evidence of an empty/submitted composer. After Enter, the
    // model/path status returns. Both layouts have real captured fixtures.
    let footer = status.or_else(|| below.iter().position(|l| l.starts_with("  tab to queue message")))?;
    let mut content = lines[prompt].trim_start_matches('›').trim().to_string();
    if content.is_empty() || content == "Ask Codex to do anything" {
        return status.map(|_| Composer::Empty);
    }
    // All rows below the footer are hints; they do not belong to the input.
    for line in &below[..footer] {
        // 0.174 closes the composer with a full-width rule above the status
        // row; it is the composer's border, not a hint and not input.
        if is_rule(line) {
            continue;
        }
        if !line.is_empty() && !line.starts_with("  ") {
            return None;
        }
        if !line.trim().is_empty() {
            content.push('\n');
            content.push_str(line.trim());
        }
    }
    Some(Composer::Text(content))
}

/// A row that is only a horizontal rule (`─`, at least 8 wide): the border
/// Codex 0.174 draws above and below its composer.
fn is_rule(line: &str) -> bool {
    let l = line.trim();
    l.chars().count() >= 8 && l.chars().all(|c| c == '─')
}

/// A paste chip belongs to the live composer, not to a message in history.
pub fn composer_has_paste(screen: &str) -> bool {
    let Some(Composer::Text(text)) = composer_on_screen(screen) else {
        return false;
    };
    text.split("[Pasted Content ").skip(1).any(|tail| {
        tail.split_once(" chars]")
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Only unchanged, nonempty composer content can settle. A blank or failed
/// capture, a modal, and the pre-typing empty prompt must never arm Enter.
pub fn composer_settled(previous: &str, current: &str) -> bool {
    matches!((composer_on_screen(previous), composer_on_screen(current)),
        (Some(Composer::Text(a)), Some(Composer::Text(b))) if a == b)
}

pub fn composer_submitted(screen: &str) -> bool {
    composer_on_screen(screen) == Some(Composer::Empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_agrees_with_permissions() {
        use crate::config::{EnvVar, Source};
        let ev = |v: &str| Some(EnvVar { name: PERMISSIONS_ENV.into(), value: v.into() });
        for (host, env, cfg) in [
            (None, None, None),
            (None, ev("full"), None),
            (None, ev("bogus"), Some("ask")),
            (None, None, Some("full")),
            (Some(Permissions::Ask), ev("full"), Some("full")),
        ] {
            let (p, o) = permissions_origin_from(host, env.clone(), cfg);
            let want = host.unwrap_or_else(|| permissions_from(env.as_ref().map(|e| e.value.as_str()), cfg));
            assert_eq!(p, want, "{host:?} {env:?} {cfg:?}");
            assert_eq!(o.env, env, "the variable is reported whether or not it decided");
            let _ = o.source;
        }
        assert_eq!(permissions_origin_from(None, ev("full"), Some("ask")).1.source, Source::Env);
        assert_eq!(permissions_origin_from(Some(Permissions::Ask), ev("full"), None).1.source, Source::Host, "host policy outranks the variable");
        assert_eq!(permissions_origin_from(None, ev("bogus"), Some("ask")).1.source, Source::Config, "a value the variable cannot hold does not decide");
        assert_eq!(permissions_origin_from(None, None, None).1.source, Source::Default);
    }

    const SEND_EMPTY: &str = include_str!("../tests/fixtures/codex-send/empty.txt");
    const SEND_TYPED: &str = include_str!("../tests/fixtures/codex-send/typed.txt");
    const SEND_PASTED: &str = include_str!("../tests/fixtures/codex-send/pasted.txt");

    #[test]
    fn async_question_banner_keeps_the_live_composer_distinct_from_history() {
        let empty = include_str!("../tests/fixtures/codex-send/probe-question-banner-empty.txt");
        let typed = include_str!("../tests/fixtures/codex-send/probe-question-banner-typed.txt");
        let pasted = include_str!("../tests/fixtures/codex-send/probe-question-banner-pasted.txt");
        for screen in [empty, typed, pasted] {
            assert!(screen.contains("shift+← to answer"));
            assert!(!waiting_on_screen(screen), "an async question leaves the composer usable");
        }
        assert!(composer_submitted(empty));
        assert_eq!(composer_on_screen(typed), Some(Composer::Text(
            "Transport preview: no answer to the pending question.".into()
        )));
        assert!(composer_has_paste(pasted));
        for screen in [typed, pasted] {
            assert!(!composer_submitted(screen));
            assert!(composer_settled(screen, screen));
        }
        assert!(!composer_settled(typed, pasted));
        let submitted = include_str!("../tests/fixtures/codex-send/probe-question-submitted.txt");
        assert!(composer_submitted(submitted));
        // A former modal or paste in history must not mask the current input.
        let history = format!("{RUN_APPROVAL}\n{pasted}\n{submitted}");
        assert!(composer_submitted(&history));
        assert!(!composer_has_paste(&history));
    }

    const REFUSED: &str = include_str!("../tests/fixtures/codex-rollout/0.174.0/model-refused.jsonl");

    /// The incident: a refused model ends its turn in `task_complete.error`.
    /// It used to read as `Done`, so the lane "went idle".
    #[test]
    fn a_turn_that_ended_in_an_error_is_failed_not_done() {
        let lines: Vec<String> = REFUSED.lines().map(str::to_string).collect();
        match rollout_turn(&lines) {
            Some(Turn::Failed { at, message, kind }) => {
                assert_eq!(at, Some(1796599322));
                assert!(message.starts_with("The 'astra' model is not supported"), "{message}");
                assert_eq!(kind.as_deref(), Some("model_not_found"));
            }
            other => panic!("{other:?}"),
        }
        // The protocol's camelCase spelling and a bare-string error read too.
        let camel = r#"{"timestamp":"2026-12-06T23:22:02Z","type":"event_msg","payload":{"type":"task_complete","error":{"message":"m","codex_error_info":{"usageLimitExceeded":{}}}}}"#;
        assert!(matches!(rollout_turn(&[camel.into()]), Some(Turn::Failed { kind: Some(k), .. }) if k == "usageLimitExceeded"));
        let bare = r#"{"type":"event_msg","payload":{"type":"task_complete","error":"boom\nnext"}}"#;
        assert!(matches!(rollout_turn(&[bare.into()]), Some(Turn::Failed { message, kind: None, .. }) if message == "boom next"));
        // A null error is an ordinary completion.
        let ok = r#"{"type":"event_msg","payload":{"type":"task_complete","error":null,"completed_at":5}}"#;
        assert!(matches!(rollout_turn(&[ok.into()]), Some(Turn::Done { at: Some(5), .. })));
    }

    /// A refused start is not a session: the next launch sends the opener
    /// again and never resumes a dead thread; a thread that ever worked is one.
    #[test]
    fn a_rollout_of_only_failed_turns_is_not_a_session() {
        let root = std::env::temp_dir().join(format!("wt-failed-roll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let day = root.join("2026/12/06");
        std::fs::create_dir_all(&day).unwrap();
        let f = day.join("rollout-2026-12-06T23-22-00-01a24dd4-eda4-70b2-84bb-f8a2261c2931.jsonl");
        std::fs::write(&f, REFUSED.replace("/scratch/repo", "/r")).unwrap();
        assert_eq!(resume_id_in(&root, "/r"), None, "failed-only");
        let worked = format!("{REFUSED}{}", r#"{"type":"event_msg","payload":{"type":"task_complete","error":null,"completed_at":9}}"#);
        std::fs::write(&f, worked.replace("/scratch/repo", "/r")).unwrap();
        assert_eq!(resume_id_in(&root, "/r").as_deref(), Some("01a24dd4-eda4-70b2-84bb-f8a2261c2931"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Codex 0.174.0 draws the composer BETWEEN two full-width `─` rules; the
    /// lower one sits between the input and the status row. 0.160.1 drew none.
    /// Typed text read `None` there, so no send was ever armed and `/model`
    /// was never proved (2026-12-06: "Typed, but not confirmed", 8129 ms).
    #[test]
    fn the_0_174_composer_with_its_rules_still_reads() {
        let empty = include_str!("../tests/fixtures/codex-inline/0.174.0/composer-empty.txt");
        let typed = include_str!("../tests/fixtures/codex-inline/0.174.0/composer-typed.txt");
        let slash = include_str!("../tests/fixtures/codex-inline/0.174.0/slash-model-typed.txt");
        assert_eq!(composer_on_screen(empty), Some(Composer::Empty));
        assert_eq!(composer_on_screen(typed), Some(Composer::Text("re-run the search NOT WITH THOSE NAMES".into())));
        assert_eq!(composer_on_screen(slash), Some(Composer::Text("/model".into())));
        assert!(composer_settled(typed, typed), "a typed line can settle, so Enter is armed");
        assert!(!composer_submitted(typed));
        assert!(composer_submitted(empty));
    }

    #[test]
    fn send_composer_decisions_use_real_captures() {
        assert!(SEND_PASTED.contains("[Pasted Content 1284 chars]"));
        assert!(composer_submitted(SEND_EMPTY));
        assert!(!composer_submitted(SEND_TYPED));
        assert!(!composer_submitted(SEND_PASTED));
        assert!(composer_has_paste(SEND_PASTED));
        assert!(!composer_has_paste(SEND_TYPED));
        assert!(composer_settled(SEND_PASTED, SEND_PASTED));
        assert!(composer_settled(SEND_TYPED, SEND_TYPED));
        assert!(!composer_settled(SEND_TYPED, SEND_PASTED));
        assert!(!composer_settled(SEND_EMPTY, SEND_EMPTY));
        assert!(!composer_submitted(""));
        assert!(!composer_submitted("› Ask Codex to do anything"));
        assert!(!composer_submitted(RUN_APPROVAL));
        assert!(!composer_settled(RUN_APPROVAL, RUN_APPROVAL));
        // History may quote both a chip and a modal. Only the live composer counts.
        let history = format!("{SEND_PASTED}\n{RUN_APPROVAL}\n{SEND_EMPTY}");
        assert!(composer_submitted(&history));
        assert!(!composer_has_paste(&history));
        // Transcript animations do not reset a settled composer.
        assert!(composer_settled(
            SEND_TYPED,
            &format!("• Working...\n{SEND_TYPED}")
        ));
    }

    #[test]
    fn send_review_busy_composer_settles_despite_queue_hint() {
        let screen = include_str!("../tests/fixtures/codex-send/review-busy-typed.txt");
        assert!(screen.contains("tab to queue message"));
        assert_eq!(composer_on_screen(screen), Some(Composer::Text("Second message: reply OK".into())));
        assert!(composer_settled(screen, screen));
        assert!(!composer_submitted(screen));
    }

    #[test]
    fn send_review_empty_composers_ignore_agent_navigation_hints() {
        for screen in [
            include_str!("../tests/fixtures/codex-send/review-idle.txt"),
            include_str!("../tests/fixtures/codex-send/review-idle-git.txt"),
            include_str!("../tests/fixtures/codex-send/review-busy-queued.txt"),
            include_str!("../tests/fixtures/codex-send/review-post-final.txt"),
        ] {
            assert!(screen.contains("← for agents · ? for shortcuts"));
            assert_eq!(composer_on_screen(screen), Some(Composer::Empty));
            assert!(composer_submitted(screen));
            assert!(!composer_settled(screen, screen));
        }
        let wrapped = include_str!("../tests/fixtures/codex-send/review-typed400.txt");
        assert!(composer_settled(wrapped, wrapped));
        assert!(!composer_submitted(wrapped));
    }

    #[test]
    fn send_review_busy_composer_can_replace_status_with_queue_hint() {
        let typed = include_str!("../tests/fixtures/codex-send/busy-no-status-typed.txt");
        let queued = include_str!("../tests/fixtures/codex-send/busy-no-status-queued.txt");
        assert!(typed.contains("tab to queue message"));
        assert_eq!(composer_on_screen(typed), Some(Composer::Text("Second transport probe: reply QUEUED_OK.".into())));
        assert!(composer_settled(typed, typed));
        assert!(!composer_submitted(typed));
        assert!(composer_submitted(queued));
    }

    #[test]
    fn resume_selects_only_an_exact_places_interactive_uuid_across_all_history() {
        let root = std::env::temp_dir().join(format!("wt-resume-{}", std::process::id()));
        let day = root.join("2020/01/01");
        std::fs::create_dir_all(&day).unwrap();
        let id = "11111111-1111-4111-8111-111111111111";
        let write = |name: &str, meta: serde_json::Value| {
            std::fs::write(day.join(name), format!("{}\n", serde_json::json!({"type":"session_meta","payload":meta}))).unwrap();
        };
        write("rollout-a.jsonl", serde_json::json!({"id":id,"cwd":"/repo/.worktrees/a","source":"cli"}));
        write("rollout-z.jsonl", serde_json::json!({"id":"22222222-2222-4222-8222-222222222222","cwd":"/repo","source":"cli"}));
        write("rollout-y.jsonl", serde_json::json!({"id":"33333333-3333-4333-8333-333333333333","cwd":"/repo/.worktrees/a","source":{"subagent":"guardian"}}));
        write("rollout-x.jsonl", serde_json::json!({"id":"44444444-4444-4444-8444-444444444444","cwd":"/repo/.worktrees/a","source":"exec"}));
        write("rollout-w.jsonl", serde_json::json!({"id":"55555555-5555-4555-8555-555555555555","cwd":"/repo/.worktrees/a","source":"cli","parent_thread_id":id}));
        write("rollout-v.jsonl", serde_json::json!({"id":"session-name","cwd":"/repo/.worktrees/a","source":"cli"}));
        std::fs::write(day.join("rollout-u.jsonl"), r#"{"type":"session_meta","payload":{"id":"66666666-6666-4666-8666-666666666666","cwd":"/repo/.worktrees/a","source":"cli"}}"#).unwrap();
        // Older conversations remain resumable even with >14 newer day dirs.
        for d in 1..=20 { std::fs::create_dir_all(root.join(format!("2026/10/{d:02}"))).unwrap(); }
        assert_eq!(resume_id_in(&root, "/repo/.worktrees/a").as_deref(), Some(id));
        assert_eq!(resume_id_in(&root, "/repo/.worktrees/b"), None);
        assert_eq!(resume_id_in(&root, "/repo/.worktrees/a/nested"), None);
        write("rollout-b.jsonl", serde_json::json!({"id":"77777777-7777-4777-8777-777777777777","cwd":"/repo/.worktrees/a","source":"vscode"}));
        assert_eq!(resume_id_in(&root, "/repo/.worktrees/a").as_deref(), Some("77777777-7777-4777-8777-777777777777"));
        std::fs::remove_file(day.join("rollout-a.jsonl")).unwrap();
        std::fs::remove_file(day.join("rollout-b.jsonl")).unwrap();
        assert_eq!(resume_id_in(&root, "/repo/.worktrees/a"), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_held_thread_is_the_open_user_rollout_of_this_place() {
        let root = std::env::temp_dir().join(format!("wt-held-{}", std::process::id()));
        let day = root.join("sessions/2026/11/03");
        std::fs::create_dir_all(&day).unwrap();
        let place = root.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let place_s = std::fs::canonicalize(&place).unwrap().to_string_lossy().into_owned();
        let write = |name: &str, meta: serde_json::Value| {
            let p = day.join(name);
            std::fs::write(&p, format!("{}\n", serde_json::json!({"type":"session_meta","payload":meta}))).unwrap();
            p
        };
        let user = write("rollout-1.jsonl", serde_json::json!({"id":"11111111-1111-4111-8111-111111111111","cwd":place_s,"source":"cli"}));
        let guard = write("rollout-2.jsonl", serde_json::json!({"id":"22222222-2222-4222-8222-222222222222","cwd":place_s,"source":{"subagent":"guardian"}}));
        let other = write("rollout-3.jsonl", serde_json::json!({"id":"33333333-3333-4333-8333-333333333333","cwd":"/elsewhere","source":"cli"}));
        let named = write("rollout-4.jsonl", serde_json::json!({"id":"not-a-uuid","cwd":place_s,"source":"cli"}));
        // Outside the sessions dir: a file shaped like a rollout is not one.
        let stray = root.join("rollout-5.jsonl");
        std::fs::write(&stray, format!("{}\n", serde_json::json!({"type":"session_meta","payload":{"id":"55555555-5555-4555-8555-555555555555","cwd":place_s}}))).unwrap();
        let sessions = root.join("sessions");
        let held = |open: &[PathBuf]| held_thread_in(&sessions, open, &place_s);
        assert_eq!(held(&[guard.clone(), other.clone(), user.clone()]).as_deref(), Some("11111111-1111-4111-8111-111111111111"));
        assert_eq!(held(&[guard, other, named, stray]), None);
        assert_eq!(held(&[]), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// After `/clear` and a turn, Codex 0.167.0 holds BOTH rollouts open
    /// (group-chat §3.3, measured): the thread before the clear and the one
    /// after it. The held thread is the NEWEST STARTED, whatever order the
    /// process lists its open files in — by `session_meta.timestamp`, and by
    /// the rollout's name (which begins with its start time) without one.
    #[test]
    fn after_a_clear_the_held_thread_is_the_newest_started() {
        let root = std::env::temp_dir().join(format!("wt-held-clear-{}", std::process::id()));
        let day = root.join("sessions/2026/11/12");
        std::fs::create_dir_all(&day).unwrap();
        let place = root.join("place");
        std::fs::create_dir_all(&place).unwrap();
        let place_s = std::fs::canonicalize(&place).unwrap().to_string_lossy().into_owned();
        let write = |name: &str, meta: serde_json::Value| {
            let p = day.join(name);
            std::fs::write(&p, format!("{}\n", serde_json::json!({"type":"session_meta","payload":meta}))).unwrap();
            p
        };
        let old = write(
            "rollout-2026-11-12T09-00-00-aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa.jsonl",
            serde_json::json!({"id":"aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa","cwd":place_s,"source":"cli","timestamp":"2026-11-12T09:00:00.000Z"}),
        );
        let new = write(
            "rollout-2026-11-12T10-30-00-bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb.jsonl",
            serde_json::json!({"id":"bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb","cwd":place_s,"source":"cli","timestamp":"2026-11-12T10:30:00.000Z"}),
        );
        let sessions = root.join("sessions");
        let held = |open: &[PathBuf]| held_thread_in(&sessions, open, &place_s);
        assert_eq!(held(&[old.clone(), new.clone()]).as_deref(), Some("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"));
        assert_eq!(held(&[new.clone(), old.clone()]).as_deref(), Some("bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb"));
        // No timestamp in either: the name's start time decides.
        let a = write("rollout-2026-11-12T08-00-00-cccccccc-cccc-4ccc-8ccc-cccccccccccc.jsonl", serde_json::json!({"id":"cccccccc-cccc-4ccc-8ccc-cccccccccccc","cwd":place_s,"source":"cli"}));
        let b = write("rollout-2026-11-12T08-05-00-dddddddd-dddd-4ddd-8ddd-dddddddddddd.jsonl", serde_json::json!({"id":"dddddddd-dddd-4ddd-8ddd-dddddddddddd","cwd":place_s,"source":"cli"}));
        assert_eq!(held(&[b.clone(), a.clone()]).as_deref(), Some("dddddddd-dddd-4ddd-8ddd-dddddddddddd"));
        assert_eq!(held(&[a, b]).as_deref(), Some("dddddddd-dddd-4ddd-8ddd-dddddddddddd"));
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Shapes copied from real session_meta lines: codex's auto-reviewer shares
    /// the cwd and starts later, so it must not be taken for the user's thread.
    #[test]
    fn a_subagent_rollout_is_not_the_users_thread() {
        let user = serde_json::json!({"cwd":"/w","source":"cli","thread_source":"user","parent_thread_id":null});
        let vscode = serde_json::json!({"cwd":"/w","source":"vscode"});
        let guardian = serde_json::json!({"cwd":"/w","source":{"subagent":{"other":"guardian"}},
            "thread_source":"guardian_review","parent_thread_id":"01a0cc95"});
        assert!(is_user_thread(&user, "/w"));
        assert!(is_user_thread(&vscode, "/w"));
        assert!(!is_user_thread(&guardian, "/w"));
        // `codex exec` in the same worktree: no parent, but not a user thread.
        let exec = serde_json::json!({"cwd":"/w","source":"exec","parent_thread_id":null});
        assert!(!is_user_thread(&exec, "/w"));
        assert!(!is_user_thread(&user, "/elsewhere"));
    }

    /// Codex creates the rollout, then writes its 20KB first line a few seconds
    /// later. A lookup in that gap must not be remembered as "not this place".
    #[test]
    fn a_half_written_first_line_is_asked_again() {
        let p = std::env::temp_dir().join(format!("wt-rollout-{}.jsonl", std::process::id()));
        let line = r#"{"type":"session_meta","payload":{"cwd":"/w","source":"cli"}}"#;
        std::fs::write(&p, &line[..20]).unwrap();
        assert_eq!(user_thread_cwd(&p), None);
        std::fs::write(&p, format!("{line}\n")).unwrap();
        assert_eq!(user_thread_cwd(&p).as_deref(), Some("/w"));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn rollout_model_is_the_last_turn_context() {
        let lines: Vec<String> = [
            r#"{"type":"session_meta","payload":{"cwd":"/w"}}"#,
            r#"{"type":"turn_context","payload":{"model":"gpt-6"}}"#,
            r#"{"type":"turn_context","payload":{"model":"gpt-6-astra"}}"#,
            r#"{"type":"event_msg","payload":{"model":"nope"}}"#,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(rollout_model(&lines).as_deref(), Some("gpt-6-astra"));
        assert_eq!(rollout_model(&lines[..1]), None);
    }

    /// Shape from a real mid-session `/model`: the settings event lands at the
    /// switch, 42s before the next turn's context in the sampled rollout.
    #[test]
    fn a_model_switch_shows_before_the_next_turn() {
        let lines: Vec<String> = [
            r#"{"type":"turn_context","payload":{"model":"gpt-6-astra"}}"#,
            r#"{"type":"event_msg","payload":{"type":"task_complete"}}"#,
            r#"{"type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-6-sol","model_provider_id":"openai"}}}"#,
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(rollout_model(&lines).as_deref(), Some("gpt-6-sol"));
    }

    #[test]
    fn permissions_resolve_env_then_config_then_auto_review() {
        assert_eq!(permissions_from(None, None), Permissions::AutoReview);
        assert_eq!(permissions_from(None, Some("ask")), Permissions::Ask);
        assert_eq!(permissions_from(Some("full"), Some("ask")), Permissions::Full);
        // garbage falls through, it never fails a launch
        assert_eq!(permissions_from(Some("yolo"), Some("ask")), Permissions::Ask);
        assert_eq!(permissions_from(Some(""), None), Permissions::AutoReview);
    }

    #[test]
    fn auto_review_opens_the_git_common_dir_and_network() {
        assert_eq!(permission_flags(Permissions::Ask, Some("/r/.git")), Vec::<String>::new());
        assert_eq!(permission_flags(Permissions::Full, None), vec!["--dangerously-bypass-approvals-and-sandbox"]);
        assert_eq!(
            permission_flags(Permissions::AutoReview, Some("/r/.git")).join(" "),
            r#"--approve-for-me -c 'sandbox_workspace_write.writable_roots=["/r/.git"]' -c sandbox_workspace_write.network_access=true"#
        );
        // no common dir → no guessed root, still network
        assert_eq!(
            permission_flags(Permissions::AutoReview, None).join(" "),
            "--approve-for-me -c sandbox_workspace_write.network_access=true"
        );
        // a quote in the path survives both TOML and the shell
        assert_eq!(
            permission_flags(Permissions::AutoReview, Some("/a'b\"c/.git"))[2],
            r#"'sandbox_workspace_write.writable_roots=["/a'\''b\"c/.git"]'"#
        );
    }

    fn lines(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// Shapes from the 2026-09-26 probe (0.157.1), content fields dropped.
    const STARTED: &str = r#"{"timestamp":"2026-09-26T20:31:40.648Z","type":"event_msg","payload":{"type":"task_started","turn_id":"t2","started_at":1790454700}}"#;
    const COMPLETE: &str = r#"{"timestamp":"2026-09-26T20:31:14.445Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","started_at":1790454672,"completed_at":1790454674}}"#;
    const ABORTED: &str = r#"{"timestamp":"2026-09-26T20:33:06.534Z","type":"event_msg","payload":{"type":"turn_aborted","turn_id":"t3","reason":"interrupted","completed_at":1790454786}}"#;
    const TOOL: &str = r#"{"timestamp":"2026-09-26T20:31:44.814Z","type":"response_item","payload":{"type":"custom_tool_call","name":"exec"}}"#;

    #[test]
    fn a_started_turn_is_busy_until_its_boundary_lands() {
        assert_eq!(rollout_turn(&lines(&[COMPLETE, STARTED, TOOL])), Some(Turn::Busy));
        assert_eq!(
            rollout_turn(&lines(&[STARTED, TOOL, COMPLETE])),
            Some(Turn::Done { at: Some(1790454674), turn_id: Some("t1".into()) })
        );
    }

    /// A `task_complete` with no `completed_at` is dated by the record's own
    /// timestamp — still content — rather than dropped, which would leave the
    /// ring dark for a turn that did finish.
    #[test]
    fn a_completion_without_completed_at_uses_its_timestamp() {
        let bare = r#"{"timestamp":"2026-09-26T20:31:14.445Z","type":"event_msg","payload":{"type":"task_complete","turn_id":"t1"}}"#;
        assert_eq!(
            rollout_turn(&lines(&[STARTED, bare])),
            Some(Turn::Done { at: Some(1790454674), turn_id: Some("t1".into()) })
        );
    }

    /// Esc writes `turn_aborted` and sends no notify — the case a
    /// completion-only source leaves busy forever.
    #[test]
    fn an_interrupted_turn_is_not_busy_and_not_done() {
        assert_eq!(rollout_turn(&lines(&[COMPLETE, STARTED, ABORTED])), Some(Turn::Aborted));
    }

    /// No boundary in the tail is "no answer", never "idle": a huge tool
    /// result can push the `task_started` out of the window mid-turn.
    #[test]
    fn a_tail_with_no_boundary_has_no_answer() {
        assert_eq!(rollout_turn(&lines(&[TOOL, TOOL])), None);
        assert_eq!(rollout_turn(&[]), None);
        // A content field that merely MENTIONS a record type is not one.
        let quoted = r#"{"type":"response_item","payload":{"type":"message","text":"\"task_complete\""}}"#;
        assert_eq!(rollout_turn(&lines(&[STARTED, quoted])), Some(Turn::Busy));
    }

    /// Screens captured from the 0.157.1 TUI in tmux (paths shortened).
    const RUN_APPROVAL: &str = "\
› Create an empty file named b.txt using the shell command touch b.txt.
• I’ll run touch b.txt to create the file.
• Running touch b.txt
  Would you like to run the following command?
  Environment: local
  Reason: Allow running touch b.txt to create the requested file? The filesystem sandbox is read-only.
  $ touch b.txt
› 1. Yes, proceed (y)
  2. Yes, and don't ask again for commands that start with `touch b.txt` (p)
  3. No, and tell Codex what to do differently (esc)
  Press enter to confirm or esc to cancel


";
    const EDIT_APPROVAL: &str = "\
• Edited a.txt (+1 -0)
    2 +hello
    + Show details
  Would you like to make the following edits?
  Description: Apply proposed file edits
  Destination: /w/a.txt
› 1. Yes, proceed (y)
  2. Yes, and don't ask again for these files (a)
  3. No, and tell Codex what to do differently (esc)
  Press enter to confirm or esc to cancel
";
    const QUESTION: &str = "\
› Use the request_user_input tool to ask me one short multiple-choice question.



  Question 1/1 (1 unanswered)
  Which color?

  › 1. Red                Choose red.
    2. Blue               Choose blue.
    3. None of the above  Optionally, add details in notes (tab)

  tab to add notes | enter to submit answer | esc to interrupt
";
    const IDLE: &str = "\
• Appended hello to a.txt using a file edit.
  15:54
                                                  Tip: Press ctrl+t to open the full transcript.
› Ask Codex to do anything
  GPT-6-Astra default · ~/w · Append hello to a.txt
  ? for shortcuts
";

    #[test]
    fn an_approval_or_a_question_on_screen_is_waiting() {
        assert!(waiting_on_screen(RUN_APPROVAL));
        assert!(waiting_on_screen(EDIT_APPROVAL));
        assert!(waiting_on_screen(QUESTION));
        // The last question of several ends on "submit all" instead.
        assert!(waiting_on_screen("  Question 2/2 (1 unanswered)\n  tab to add notes | enter to submit all | esc to interrupt\n"));
        assert!(!waiting_on_screen(IDLE));
        assert!(!waiting_on_screen(""));
    }

    /// History that QUOTES a modal is not a modal: only a live one puts its
    /// footer at the bottom, below where the composer otherwise sits.
    #[test]
    fn a_modal_quoted_in_history_is_not_waiting() {
        let quoted = format!("• Edited codex.rs\n{RUN_APPROVAL}\n{QUESTION}\n{IDLE}");
        assert!(!waiting_on_screen(&quoted));
    }

    /// Launched inline (`--no-alt-screen`), the TUI draws on the main screen
    /// and its transcript scrolls into tmux history, but `capture-pane -p` is
    /// still the visible screen: a live modal still ends on its footer, and a
    /// cancelled one leaves the composer back at the bottom. Real 0.159.0
    /// captures, approval and plan-mode question.
    #[test]
    fn an_inline_codex_still_shows_its_modal_footer() {
        for (modal, gone) in [
            (include_str!("../tests/fixtures/codex-inline/approval.txt"),
             include_str!("../tests/fixtures/codex-inline/approval-cancelled.txt")),
            (include_str!("../tests/fixtures/codex-inline/question.txt"),
             include_str!("../tests/fixtures/codex-inline/question-cancelled.txt")),
        ] {
            assert!(waiting_on_screen(modal), "{modal}");
            assert!(!waiting_on_screen(gone), "{gone}");
            assert_eq!(composer_on_screen(gone), Some(Composer::Empty), "{gone}");
        }
    }

    /// A narrow pane wraps the footer onto two lines; the join finds it. A
    /// wrapped footer with the composer back under it is history, not a modal.
    #[test]
    fn a_wrapped_footer_still_counts() {
        assert!(waiting_on_screen("  3. No, and tell Codex what to do differently (esc)\n  Press enter to confirm or esc\n  to cancel\n"));
        assert!(!waiting_on_screen("  Press enter to confirm or esc\n  to cancel\n› Ask Codex to do anything\n  ? for shortcuts\n"));
    }
}
