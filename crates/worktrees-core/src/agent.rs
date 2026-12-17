//! Agents — the Claude session(s) running in a place, read from Claude Code's
//! own probe files.
//!
//! Claude Code writes ONE probe file per live session at
//! `<config dir>/sessions/<pid>.json` — `{ pid, cwd, status, name, tmux,
//! sessionId, parkedJobId, updatedAt, statusUpdatedAt, … }`. `status` ∈ { busy,
//! idle, waiting, shell, (missing) }; `cwd` is the session's working dir = the
//! worktree directory (pane-0 claude is launched in the place path), so it maps
//! 1:1 to a place's `path`. The file is rewritten on status TRANSITIONS only —
//! `updatedAt` can be minutes old while genuinely still busy — so nothing here
//! expires by age. Liveness is PID-alive (stale files for dead pids are never
//! cleaned on crash). Everything degrades to "no agent": missing/unreadable dir
//! → none; unparseable file → skipped; dead pid → skipped. A live pid's file
//! that does not parse is skipped too, but NAMED (`scan_probes`), so a session
//! worktrees cannot see can be explained rather than just missing.
//!
//! This used to live in the app (the nav's busy/waiting dots). It moved here so
//! the MCP server's `place_status` and the app read ONE truth — an orchestrator
//! asking "is anyone working in that place?" must get the answer the dot shows.
//!
//! PARKED JOBS are the one place `status` lies. Parking a turn (handing it to a
//! background session) rewrites the interactive probe with `parkedJobId` set —
//! and if the turn was MID-FLIGHT, that rewrite leaves `status: "busy"` behind
//! and no further write ever clears it. Observed on claude 2.1.220: two sessions
//! sat green for 22h and 32h at 0% CPU. `busy_is_delegated` is the guard.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct ClaudeProbe {
    pub pid: i32,
    pub cwd: String,
    pub status: String,
    /// The session's peer name (`--name`, `/rename`, or derived) — the address
    /// another session uses to message it. Absent on older claude versions.
    #[serde(default)]
    pub name: Option<String>,
    /// `<session>:@<window>.%<pane>` when the session runs inside tmux.
    #[serde(default)]
    pub tmux: Option<String>,
    #[serde(default, rename = "sessionId")]
    pub session_id: Option<String>,
    /// `interactive`, `background`, …
    #[serde(default)]
    pub kind: Option<String>,
    /// `cli` for the pane's Claude; `sdk-cli` for `claude -p`, `sdk-py` for
    /// Python Agent SDK children. A child inherits the parent's tmux address,
    /// so the pane alone cannot distinguish it from the agent that owns it.
    #[serde(default)]
    pub entrypoint: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    /// Set when this session handed its turn to a background job. `Option` is
    /// what keeps the three park fields optional (serde maps a missing field on
    /// an Option to None); the type matters, because a probe written before the
    /// park feature carries none of them and a hard parse error would drop that
    /// session from the scan entirely — its dot with it.
    #[serde(default, rename = "parkedJobId")]
    pub parked_job_id: Option<String>,
    /// Time of the LAST write of any kind (a park write moves this alone).
    #[serde(default, rename = "updatedAt")]
    pub updated_at: Option<i64>,
    /// Time of the last write that CHANGED `status`.
    #[serde(default, rename = "statusUpdatedAt")]
    pub status_updated_at: Option<i64>,
    /// The claude config dir this probe was READ from (`~/.claude` or a
    /// profile's dir) — not in the file; `live_probes` fills it. The session's
    /// transcript lives under the same root, and a profiled session's does not
    /// live under `~/.claude`.
    #[serde(skip)]
    pub root: std::path::PathBuf,
    /// Where this Claude runs NOW: the live pane its `tmux` field names, once
    /// [`locate`] found it in a pane list. Not in the file. `None` until then,
    /// and for a probe outside tmux, whose pane is gone, or whose pane does
    /// not vouch for it (`probe_pane`).
    #[serde(skip)]
    pub live: Option<LivePane>,
}

/// The pane a Claude runs in now, as [`locate`] found it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LivePane {
    /// `#{pane_current_path}`: the place it is in, which a folder renamed
    /// since it started has moved, while its `cwd` has not.
    pub dir: String,
    /// The session the pane is in, which a rename has moved the same way.
    pub session: String,
}

impl ClaudeProbe {
    /// The CLI Claude that can own an interactive tmux pane. Background jobs
    /// may still work for this place, but they cannot supply that pane's chat
    /// transcript or model even if they inherited its tmux address.
    pub fn is_interactive_cli(&self) -> bool {
        self.kind.as_deref() != Some("background") && self.entrypoint.as_deref().is_none_or(|e| e == "cli")
    }

    /// Whether this probe represents an agent in a place. Claude's SDK/print
    /// children inherit the interactive parent's tmux pane and cwd, and may
    /// even say `kind: interactive`; their `entrypoint` identifies them. Older
    /// probes without that field still count. A background job has its own
    /// probe and must keep reporting work after its parent parks a turn.
    pub fn represents_place_agent(&self) -> bool {
        self.kind.as_deref() == Some("background") || self.is_interactive_cli()
    }

    /// The directory this Claude is in, which every probe-to-place match keys
    /// on (`agents_at`, the dots, `place_status`): its live pane's once
    /// located, else the `cwd` it started in. Claude never rewrites `cwd`, so
    /// for a project whose folder was renamed it names a folder that is gone.
    /// A transcript is still found under `cwd`, where Claude filed it.
    pub fn place_dir(&self) -> &str {
        self.live.as_ref().map_or(self.cwd.as_str(), |l| l.dir.as_str())
    }

    /// The tmux session it runs in: its live pane's once located, else the
    /// name in its `tmux` field, which a session rename leaves behind.
    pub fn session(&self) -> Option<&str> {
        self.live.as_ref().map(|l| l.session.as_str()).or_else(|| self.tmux.as_deref().and_then(session_name))
    }
}

/// THE rule for where a probe's Claude is: the cwd of the live pane its
/// `tmux` field names, else its `cwd`. One snapshot, no spawn.
pub fn probe_dir<'a>(p: &'a ClaudeProbe, panes: &'a crate::tmux::PaneList) -> &'a str {
    probe_pane(p, panes).map_or(p.cwd.as_str(), |pane| pane.path.as_str())
}

/// The pane `p`'s `tmux` field names, when it vouches for the probe. A pane id
/// is unique only per tmux SERVER, and a probe can come from a Claude on
/// another one (a sandbox sharing `$HOME`): a pane with the same id there is
/// not this Claude's. So the pane must agree with the probe on something
/// besides the id — its session is the one the probe names, or its path is
/// the probe's `cwd` — or the probe's `cwd` must be gone from disk, which is
/// the moved folder this exists for (its session renamed too, by
/// `adopt`). The stat runs only for a pane that agrees on neither.
fn probe_pane<'a>(p: &ClaudeProbe, panes: &'a crate::tmux::PaneList) -> Option<&'a crate::tmux::Pane> {
    let tmux = p.tmux.as_deref()?;
    let pane = panes.pane(pane_id(tmux)?)?;
    let agrees = session_name(tmux) == Some(pane.session.as_str()) || pane.path == p.cwd || !std::path::Path::new(&p.cwd).exists();
    agrees.then_some(pane)
}

/// Locate every probe against `panes` (`ClaudeProbe::live`), from the one
/// snapshot the caller already holds.
pub fn locate(probes: &mut [ClaudeProbe], panes: &crate::tmux::PaneList) {
    for p in probes {
        p.live = probe_pane(p, panes).map(|pane| LivePane { dir: pane.path.clone(), session: pane.session.clone() });
    }
}

/// [`live_probes`], located against `panes` when there is a pane list: what
/// every reader that maps a probe to a place starts from.
pub fn live_probes_in(panes: Option<&crate::tmux::PaneList>) -> Vec<ClaudeProbe> {
    let mut probes = live_probes();
    if let Some(pl) = panes {
        locate(&mut probes, pl);
    }
    probes
}

/// True when this probe's `busy` is residue from PARKING rather than live work.
///
/// The discriminator is `updated_at > status_updated_at`: the probe's last write
/// did not set the status it is carrying. A park write moves `updated_at` alone
/// (observed +15s and +891s past the busy transition on the two stuck sessions),
/// while a genuine busy transition writes both stamps in one go — every truly
/// working probe sampled had `updated_at == status_updated_at`. So a NEW turn in
/// a session that once parked a job still lights its dot, which is why this is
/// not simply "`parkedJobId` present → never busy": nothing proves Claude clears
/// that field, and a place whose dot goes permanently dark is the worse failure.
///
/// No cross-probe join with the background session, deliberately. While a parked
/// job is genuinely running its OWN probe carries the same `cwd` (it is a fork of
/// this session), so the dot stays lit through that probe — and this stays a pure
/// per-probe predicate that also covers the case where the bg probe is gone.
/// Cost: a parked job running with no local session at all (a purely remote
/// bridge) shows no dot, which is the honest answer for a pane sitting idle.
pub fn busy_is_delegated(p: &ClaudeProbe) -> bool {
    p.parked_job_id.is_some()
        && matches!((p.updated_at, p.status_updated_at), (Some(u), Some(s)) if u > s)
}

/// True when `pid` is a live process. `kill(pid, 0)` sends no signal but runs the
/// permission/existence checks: 0 → alive; -1 with errno ESRCH → dead. EPERM
/// (exists but not ours) still means alive. Never mutates the target.
pub fn pid_alive(pid: i32) -> bool {
    if pid <= 0 {
        return false;
    }
    // SAFETY: kill with signal 0 performs no action beyond error checking.
    let rc = unsafe { libc::kill(pid, 0) };
    if rc == 0 {
        return true;
    }
    // rc == -1: alive iff the failure is EPERM (exists, not permitted), not ESRCH.
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// The state a reader should act on: the probe's `status`, except that a
/// parked-away `busy` reads as `delegated` (see `busy_is_delegated`).
pub fn effective_state(p: &ClaudeProbe) -> String {
    if p.status == "busy" && busy_is_delegated(p) {
        "delegated".to_string()
    } else {
        p.status.clone()
    }
}

/// Scan `<config dir>/sessions/*.json` for EVERY config root and keep only
/// LIVE-pid place-agent probes with a cwd. Every failure degrades to "skipped"; the ones a
/// caller should be able to explain are in [`scan_probes`].
///
/// Every root, not just `~/.claude`: a profiled session writes its probes under
/// the profile's own dir, so a $HOME-only scan would leave profiled places
/// permanently agent-less — a silent degradation with nothing to explain it.
/// Union is safe because each probe carries its own `cwd` and `pid`, so it is
/// self-describing: nobody needs to know which profile a place is bound to.
pub fn live_probes() -> Vec<ClaudeProbe> {
    scan_probes().probes
}

/// A probe file of a LIVE pid that worktrees cannot read: its bytes are not a
/// JSON value (a write cut short, garbage) or the read itself failed. Its
/// session is alive and missing from every reader at once — the agent rows,
/// the dots, `place_status` — so this is how one of them says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableProbe {
    pub path: std::path::PathBuf,
    /// The file's stem: Claude names a probe `<pid>.json`, and the bytes that
    /// would say so are the ones that did not parse.
    pub pid: i32,
    pub error: String,
    pub mtime: Option<std::time::SystemTime>,
}

impl UnreadableProbe {
    /// The path as a person would type it: `~/.claude/sessions/5389.json`.
    pub fn shown(&self) -> String {
        shown_under(&self.path, &std::env::var("HOME").unwrap_or_default())
    }
}

fn shown_under(path: &std::path::Path, home: &str) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if !home.is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}

/// `live_probes`, and the live pids' files it had to skip.
#[derive(Debug, Default)]
pub struct ProbeScan {
    pub probes: Vec<ClaudeProbe>,
    pub unreadable: Vec<UnreadableProbe>,
}

/// [`live_probes`] with its unreadable files, each logged once per (path,
/// mtime): the 3 s poll scans on every tick.
pub fn scan_probes() -> ProbeScan {
    let scan = scan_probes_in(&crate::profile::claude_config_dirs_all(), pid_alive);
    let mut seen = UNREADABLE_LOGGED.lock().unwrap_or_else(|e| e.into_inner());
    for u in not_yet_logged(seen.get_or_insert_with(Default::default), &scan.unreadable) {
        crate::logsink::log(
            "warn",
            &format!(
                "claude session file {} (pid {}) cannot be read: {} — that session is missing from the agent rows, \
                 the dots and place_status until Claude rewrites the file",
                u.path.display(),
                u.pid,
                u.error
            ),
        );
    }
    scan
}

type LoggedKey = (std::path::PathBuf, Option<std::time::SystemTime>);
static UNREADABLE_LOGGED: std::sync::Mutex<Option<std::collections::HashSet<LoggedKey>>> = std::sync::Mutex::new(None);

/// The files in `now` that `seen` has not logged at this mtime, which it then
/// records. `seen` keeps only what is unreadable NOW, so it stays as small as
/// the problem, and a file that heals and breaks again is said again.
fn not_yet_logged<'a>(seen: &mut std::collections::HashSet<LoggedKey>, now: &'a [UnreadableProbe]) -> Vec<&'a UnreadableProbe> {
    let key = |u: &UnreadableProbe| (u.path.clone(), u.mtime);
    seen.retain(|k| now.iter().any(|u| key(u) == *k));
    now.iter().filter(|u| seen.insert(key(u))).collect()
}

/// The FIRST JSON value of a probe file, whatever follows it. A probe written
/// shorter over a longer one without truncating keeps the longer one's tail:
/// (main)'s file, written 2026-10-28 by Claude Code 2.1.301 and found
/// 2026-10-29, was a whole object and one more `}`, and its live session was
/// missing from every reader until Claude next rewrote the file. The first
/// value IS the new write. Only this reader of a file worktrees does not own
/// takes trailing bytes; nothing else should on its strength.
pub fn parse_probe(bytes: &[u8]) -> Result<ClaudeProbe, serde_json::Error> {
    match serde_json::Deserializer::from_slice(bytes).into_iter::<ClaudeProbe>().next() {
        Some(first) => first,
        None => serde_json::from_slice(bytes), // empty: its own "EOF" error
    }
}

/// `scan_probes` over `roots`, with liveness injected so a test owns both.
pub fn scan_probes_in(roots: &[std::path::PathBuf], pid_alive: impl Fn(i32) -> bool) -> ProbeScan {
    let mut out = ProbeScan::default();
    for root in roots {
        let entries = match std::fs::read_dir(root.join("sessions")) {
            Ok(e) => e,
            Err(_) => continue, // dir missing/unreadable → nothing from this root
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let error = match std::fs::read(&path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue, // its session ended mid-scan
                Err(e) => e.to_string(),
                Ok(bytes) => match parse_probe(&bytes) {
                    Ok(mut probe) => {
                        probe.root = root.clone();
                        // A dead pid (a crashed session's stale file) → skip.
                        if !probe.cwd.is_empty() && pid_alive(probe.pid) && probe.represents_place_agent() {
                            out.probes.push(probe);
                        }
                        continue;
                    }
                    // A whole JSON value without pid/cwd/status is not a probe
                    // (nothing is unreadable about it): skipped, as always.
                    Err(e) if e.is_data() => continue,
                    Err(e) => e.to_string(),
                },
            };
            let pid = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<i32>().ok());
            if let Some(pid) = pid.filter(|p| pid_alive(*p)) {
                let mtime = entry.metadata().ok().and_then(|m| m.modified().ok());
                out.unreadable.push(UnreadableProbe { path, pid, error, mtime });
            }
        }
    }
    out
}

/// One agent as reported to a caller (the MCP `place_status` tool). A projection
/// of the probe: what an orchestrator needs to address the session (`name`), to
/// decide whether to brief it (`state`), and to find its pane (`tmux`).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Agent {
    pub provider: &'static str,
    /// `busy` · `waiting` (on the user) · `idle` · `delegated` (parked-away
    /// busy) · `shell` · anything else claude writes, verbatim.
    pub state: String,
    pub pid: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tmux: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Rank for "most active first": the first agent in the list is the one whose
/// state answers "is anyone working here?".
fn rank(state: &str) -> u8 {
    match state {
        "busy" => 0,
        "waiting" => 1,
        "delegated" => 2,
        "idle" => 3,
        _ => 4,
    }
}

/// The agents running in the place at `path`, most active first. Pure: takes
/// the probes so the ordering is testable without a filesystem.
///
/// Matched on `place_dir() == path` — the same key the app's dots use: the
/// probe's live pane's cwd once `locate`d, else its `cwd`. Paths are compared
/// raw: both derive from the same realpath-normalized worktree dir. A
/// subagent fork or a `claude` started by hand in the dock's shell shares the
/// dir and is listed too; `tmux` and `kind` tell them apart.
pub fn agents_at(probes: &[ClaudeProbe], path: &str) -> Vec<Agent> {
    let mut out: Vec<Agent> = probes
        .iter()
        .filter(|p| p.represents_place_agent() && p.place_dir() == path)
        .map(|p| Agent {
            provider: "claude",
            state: effective_state(p),
            pid: p.pid,
            name: p.name.clone(),
            tmux: p.tmux.clone(),
            session_id: p.session_id.clone(),
            kind: p.kind.clone(),
            version: p.version.clone(),
        })
        .collect();
    out.sort_by_key(|a| (rank(&a.state), a.pid));
    out
}

// ── the unsent prompt ────────────────────────────────────────────────────────
// A place can be waiting on YOU with nothing in the probe file to say so: text
// typed at claude's prompt and never sent reads as `idle`, exactly like an
// empty pane. The only witness is the pane's own screen, so this half is a pure
// parser over `tmux capture-pane -e -p` output — the I/O (one chained tmux call
// per 15s) lives in the app, and everything here is testable without a session.
// `-e` because the screen's TEXT cannot tell the user's typing from claude's
// own suggested follow-up, which it paints into the same box; only the styling
// can (see `body_is_claudes`).

/// The `%N` pane id out of a probe's `tmux` field (`<session>:@<win>.%<pane>`).
///
/// Pane ids are server-GLOBAL, so `-t %N` addresses a pane without naming its
/// session — which is what lets one `tmux` invocation capture panes from many
/// sessions at once. `None` for any spelling that does not end in `%<digits>`.
pub fn pane_id(tmux: &str) -> Option<&str> {
    let at = tmux.rfind('%')?;
    let id = &tmux[at..];
    if id.len() > 1 && id[1..].bytes().all(|b| b.is_ascii_digit()) {
        Some(id)
    } else {
        None
    }
}

/// The session name out of a probe's `tmux` field — everything before the `:`.
/// Used to drop panes whose session is not in `tmux list-sessions`: a dead pane
/// makes `capture-pane` print an error and ABORT the rest of the chained call,
/// taking every later pane's screen with it.
pub fn session_name(tmux: &str) -> Option<&str> {
    let (s, _) = tmux.split_once(':')?;
    if s.is_empty() { None } else { Some(s) }
}

// ── where a session's transcript is ──────────────────────────────────────────
// Claude files a transcript under the project folder of the cwd the session
// was BORN in, and keeps appending there when `claude --resume <id>` picks it
// up from another folder; the probe's `cwd` is the resume's. Measured on
// Claude Code 2.1.325 (2026-11-14): the probe file carries NO transcript path
// (its keys: asksForConvertedSkills, cwd, entrypoint, kind,
// messagingSocketPath, name, nameSince, nameSource, peerFeatures,
// peerProtocol, pid, pidDomain, procStart, sessionId, startedAt, status,
// statusUpdatedAt, tmux, updatedAt, version), so the folder is found, not read.

/// How long a search that found the session in NO folder is believed. The
/// poll asks for every live probe each tick; a fresh session has written no
/// file yet, and re-walking `projects/` for it every 3 s buys nothing.
const TRANSCRIPT_MISS_SECS: u64 = 30;

/// A search answer per (claude root, session id): the file found in another
/// project folder, or `None` with when that miss was seen.
type TranscriptCache = std::collections::HashMap<(std::path::PathBuf, String), (Option<std::path::PathBuf>, std::time::Instant)>;

static TRANSCRIPTS: std::sync::Mutex<Option<TranscriptCache>> = std::sync::Mutex::new(None);

/// THE transcript of session `sid` of a Claude whose probe says `cwd`, under
/// config dir `claude_root`, for every reader (the chat's turns, the model
/// label, a Read's picture, the afterglow's backfill, an idea's conversation):
/// `<root>/projects/<cwd, mangled>/<sid>.jsonl` when that file exists, else
/// the one file of that name in any other project folder (a session id is a
/// UUID, so at most one folder holds it: a session resumed from another
/// folder), else the cwd path, so a reader says what it said before
/// ("no session file yet"). One `read_dir` of `projects/` and a `stat` per
/// folder, cached per (root, sid) while the found file exists, and a miss for
/// [`TRANSCRIPT_MISS_SECS`].
pub fn transcript_path(claude_root: &std::path::Path, cwd: &str, sid: &str) -> std::path::PathBuf {
    let here = std::path::Path::new(&crate::project::claude_dir_in(claude_root, cwd)).join(format!("{sid}.jsonl"));
    if here.is_file() || !crate::codex::is_uuid(sid) {
        return here;
    }
    let key = (claude_root.to_path_buf(), sid.to_string());
    {
        let cache = TRANSCRIPTS.lock().unwrap_or_else(|e| e.into_inner());
        match cache.as_ref().and_then(|c| c.get(&key)) {
            Some((Some(p), _)) if p.is_file() => return p.clone(),
            Some((None, at)) if at.elapsed().as_secs() < TRANSCRIPT_MISS_SECS => return here,
            _ => {}
        }
    }
    let found = find_transcript(claude_root, sid);
    let mut cache = TRANSCRIPTS.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(Default::default).insert(key, (found.clone(), std::time::Instant::now()));
    found.unwrap_or(here)
}

/// The `<sid>.jsonl` in any folder of `<claude_root>/projects/`, uncached.
/// Real files in real folders only: a link is not followed. The first in
/// name order, should two folders ever both hold one.
pub fn find_transcript(claude_root: &std::path::Path, sid: &str) -> Option<std::path::PathBuf> {
    if !crate::codex::is_uuid(sid) {
        return None;
    }
    let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(claude_root.join("projects"))
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let name = format!("{sid}.jsonl");
    dirs.into_iter()
        .map(|d| d.join(&name))
        .find(|f| std::fs::symlink_metadata(f).is_ok_and(|m| m.file_type().is_file()))
}

/// [`transcript_path`] for `p`'s session, `None` when the probe names none.
pub fn probe_transcript(p: &ClaudeProbe) -> Option<std::path::PathBuf> {
    Some(transcript_path(&p.root, &p.cwd, p.session_id.as_deref()?))
}

// ── the model a session is running ───────────────────────────────────────────
// The probe file does not say; the transcript does, in two places: every
// assistant reply carries `message.model`, and a `/model` switch writes its
// confirmation (`Set model to `Fable 5.1``) the moment it is made — so a switch
// shows before the next reply, not after it. The newest of the two wins. A
// session that has done neither has no answer rather than a guessed default.

/// The model named by the newest reply or `/model` switch among transcript
/// `lines` (oldest first): an id (`claude-opus-5-5`) from a reply, a display
/// name (`Fable 5.1`) from a switch — `model_display` passes the latter through.
/// Claude writes `<synthetic>` for replies it made up locally (an interrupted
/// turn, an API error) — those name no model.
pub fn transcript_model(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| {
        let v: serde_json::Value = serde_json::from_str(l).ok()?;
        match v.get("type")?.as_str()? {
            "assistant" => {
                let m = v.pointer("/message/model")?.as_str()?;
                (!m.is_empty() && !m.starts_with('<')).then(|| m.to_string())
            }
            "user" => model_switch(v.pointer("/message/content")?),
            _ => None,
        }
    })
}

/// The model a `/model` confirmation names, from a user entry's content (a
/// string, or a list of text blocks). `Default (Opus 5.5)` reads as `Opus 5.5`
/// and a trailing `(1M context)` is dropped, matching what a reply's id shows.
fn model_switch(content: &serde_json::Value) -> Option<String> {
    let text = match content {
        serde_json::Value::String(s) => s.as_str(),
        serde_json::Value::Array(a) => a.iter().find_map(|b| b.get("text")?.as_str())?,
        _ => return None,
    };
    let rest = text.strip_prefix("<local-command-stdout>")?.strip_prefix("Set model to `")?;
    let mut name = rest.split('`').next()?.trim();
    if let Some(inner) = name.strip_prefix("Default (").and_then(|n| n.strip_suffix(')')) {
        name = inner;
    }
    if let Some(i) = name.find(" (") {
        name = &name[..i];
    }
    (!name.is_empty()).then(|| name.to_string())
}

/// A Claude model id as people say it: `claude-opus-5-5` → `Opus 5.5`,
/// `claude-haiku-4-5-20251001` → `Haiku 4.5`, a `[1m]` context suffix dropped.
/// Anything not shaped `claude-<family>-<digits>…` is returned as given — an
/// unfamiliar id shown verbatim beats a confidently wrong name.
pub fn model_display(id: &str) -> String {
    let base = id.split('[').next().unwrap_or(id);
    let Some(rest) = base.strip_prefix("claude-") else { return id.to_string() };
    let mut parts: Vec<&str> = rest.split('-').collect();
    // A trailing snapshot date (8 digits) is not part of the version.
    if parts.len() > 2 && parts.last().is_some_and(|p| p.len() == 8 && p.bytes().all(|b| b.is_ascii_digit())) {
        parts.pop();
    }
    let (family, version) = match parts.split_first() {
        Some((f, v)) if !f.is_empty() && !v.is_empty() && v.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) => (*f, v),
        _ => return id.to_string(),
    };
    let mut name = family[..1].to_ascii_uppercase();
    name.push_str(&family[1..]);
    format!("{name} {}", version.join("."))
}

/// Longest draft we keep. Long enough to recognise the thought, short enough
/// that a tooltip and a ⌘K row stay one line.
const DRAFT_MAX: usize = 160;

/// The unsent text sitting at claude's prompt on `screen`, or `None`.
///
/// `screen` is `capture-pane -e -p` output (plain `-p` output reads the same,
/// minus one distinction — below). The prompt box is the LAST one on the
/// pane — a busy session prints its spinner ABOVE the box and still accepts
/// typing (claude queues it for after the turn), so a spinner is not a reason
/// to stop looking. The draft runs from the prompt char to the box's closing
/// `───` rule, wrapped continuation lines included.
///
/// A body that starts DIM is not a draft: that is claude's own suggested
/// follow-up (and the empty box's `Try "…"` placeholder), which it draws into
/// the box in SGR 2 and which nobody typed. Without `-e` the two are the same
/// text, and every place claude had a suggestion for lit its ✎.
pub fn draft_from_screen(screen: &str) -> Option<String> {
    let raw: Vec<&str> = screen.lines().collect();
    let stripped: Vec<String> = raw.iter().map(|l| strip_escapes(l)).collect();
    // The prompt line must be the top row INSIDE the input box, i.e. the line
    // above it is the box's own edge. That is the discriminator against
    // claude's `❯` SELECTOR menus — the trust prompt renders
    //
    //     ❯ No, exit
    //       Yes, I trust this folder
    //
    // with a blank line above and an indented sibling below, which is exactly
    // the shape of a wrapped draft. Reading it would put "No, exit Yes, I trust
    // this folder" on the row as an unsent prompt. (A menu drawn inside a box —
    // the permission prompt — is already immune: its lines start with `│`.)
    let (start, scrolled) = box_top(&stripped)?;
    if body_is_claudes(raw[start]) {
        return None;
    }
    let mut parts: Vec<&str> = vec![if scrolled { "" } else { prompt_body(&stripped[start])? }];
    for line in &stripped[start + 1..] {
        let t = line.trim();
        // The box's closing rule ends the draft; so does a blank line, which is
        // what a pane with no box at all (a bare shell, a scrollback) offers.
        if t.is_empty() || is_box_edge(t) {
            break;
        }
        parts.push(t);
    }
    let joined = parts.join(" ");
    // Collapse the wrap padding claude pads short lines with, and drop a
    // captured cursor block — `capture-pane` renders the cell under the cursor
    // as its character, so a draft can come back with one glued to its end.
    let text: String = joined.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = text.trim_end_matches(['▌', '█', '▏', '│']).trim().to_string();
    if text.is_empty() {
        return None;
    }
    if text.chars().count() > DRAFT_MAX {
        // char boundary, not byte: a draft is prose and often not ASCII.
        let mut out: String = text.chars().take(DRAFT_MAX).collect();
        out.push('…');
        return Some(out);
    }
    Some(text)
}

/// What claude's input box holds, with ALL whitespace removed, because the pane
/// wraps and pads it: `Some("")` for an empty box, or one showing its dim
/// placeholder, `None` for no box. Unlike [`draft_from_screen`], whose job is a
/// short label, nothing is cut and a blank row does not end it, so the proof
/// that the box holds a message can reach the end of it (`prompt::composer_holds`).
/// A tall draft scrolls inside the box, so this is its LAST rows. The box ends
/// at the LAST edge on the screen: a message can hold a line of `─`, and only
/// claude's status row is below the real one.
pub fn composer_text(screen: &str) -> Option<String> {
    composer_box(screen).map(|(text, _)| text)
}

/// [`composer_text`], and how many rows the box shows it in: fewer than its
/// scrolling window means it shows all it holds (`prompt::Drew`).
pub fn composer_box(screen: &str) -> Option<(String, usize)> {
    let raw: Vec<&str> = screen.lines().collect();
    let stripped: Vec<String> = raw.iter().map(|l| strip_escapes(l)).collect();
    let (start, scrolled) = box_top(&stripped)?;
    if body_is_claudes(raw[start]) {
        return Some((String::new(), 0));
    }
    let end = stripped.iter().rposition(|l| is_box_edge(l.trim())).filter(|e| *e > start)?;
    let mut text = String::from(if scrolled { "" } else { prompt_body(&stripped[start])? });
    for row in &stripped[start + 1..end] {
        text.push_str(row);
    }
    // The prompt row is a body row; a scrolled box's top row is its edge.
    let rows = if scrolled { end - start - 1 } else { end - start };
    Some((text.chars().filter(|c| !c.is_whitespace()).collect(), rows))
}

/// Whether `screen` shows claude's input box at all — the question
/// `draft_from_screen` cannot answer, because its `None` means both "an empty
/// box" and "no box I recognise". A caller about to TYPE into the pane needs
/// the difference: a selector, a dialog or a layout this reader does not know
/// is not an empty composer.
pub fn prompt_box_on_screen(screen: &str) -> bool {
    let stripped: Vec<String> = screen.lines().map(strip_escapes).collect();
    box_top(&stripped).is_some()
}

/// The rows of claude's input box on `screen` (`screen.lines()` indices):
/// its top edge (the rule a named Claude sets its name into) and its closing
/// edge, the first edge below the prompt line. What is under the closing
/// edge is claude's status row — mode and key hints, where no history can
/// reach (`prompt::turn_shown`). `None` with no box, or one cut off before
/// it closes.
pub fn prompt_box_edges(screen: &str) -> Option<(usize, usize)> {
    let stripped: Vec<String> = screen.lines().map(strip_escapes).collect();
    let (start, scrolled) = box_top(&stripped)?;
    let close = stripped[start + 1..].iter().position(|l| is_box_edge(l.trim()))? + start + 1;
    Some((if scrolled { start } else { start - 1 }, close))
}

/// The top of claude's input box on `stripped`, and whether it is scrolled.
///
/// Not scrolled: [`prompt_start`], the prompt row, whose edge is the row above.
/// Scrolled: a draft taller than the box's window scrolls inside it, and
/// Claude 2.1.332 takes the prompt row off with the top rows, turning the top
/// edge itself into `─── ↑ 2 more ─── <name> ─`, so the returned row IS that
/// edge and the body starts under it (measured: `claude-screen/2.1.332/
/// multiline/`). The lower of the two wins: an older prompt row above the
/// marker is history.
fn box_top(stripped: &[String]) -> Option<(usize, bool)> {
    let prompt = prompt_start(stripped);
    match stripped.iter().rposition(|l| is_scrolled_edge(l)) {
        Some(m) if prompt.is_none_or(|p| m > p) => Some((m, true)),
        _ => prompt.map(|p| (p, false)),
    }
}

/// A box's top edge with rows scrolled off above it: `─── ↑ 2 more ──── name ─`
/// from column 0. A message's own rows are indented, so a draft line that
/// looks like this is not one.
fn is_scrolled_edge(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('\u{2500}') else { return false };
    let Some(rest) = rest.trim_start_matches('\u{2500}').trim_start().strip_prefix('\u{2191}') else { return false };
    let rest = rest.trim_start();
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && rest[digits..].trim_start().starts_with("more")
}

/// The LAST line that is the top row inside claude's input box: a prompt line
/// whose line above is the box's own edge (see `draft_from_screen`).
fn prompt_start(stripped: &[String]) -> Option<usize> {
    stripped
        .iter()
        .enumerate()
        .rposition(|(i, l)| prompt_body(l).is_some() && i > 0 && is_box_edge(stripped[i - 1].trim()))
}

/// The text after the prompt character, when `line` IS a prompt line.
///
/// `❯` may be indented (claude has moved the box in and out over versions);
/// the legacy `>` is accepted at column 0 ONLY, because an indented `>` is how
/// claude renders a markdown blockquote in its own output and matching that
/// would turn every quoted line into a phantom draft. The char must be followed
/// by WHITESPACE or end the line — `>>=` in a code block is not a prompt.
fn prompt_body(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start().len();
    let rest = if let Some(r) = line.trim_start().strip_prefix('❯') {
        r
    } else if indent == 0 {
        line.strip_prefix('>')?
    } else {
        return None;
    };
    if rest.is_empty() {
        return Some(rest);
    }
    // ANY whitespace, not `' '`: claude 2.1.261 writes U+00A0 (no-break space)
    // between the prompt char and the text — `❯\u{a0}check the invoice…` — so a
    // plain space test rejects every real draft on the machine while every
    // hand-written fixture passes. Confirmed by hex-dumping a live pane.
    rest.strip_prefix(char::is_whitespace)
}

/// `line` with every escape sequence removed — CSI (`ESC [ … final`, which is
/// all `capture-pane -e` emits for styling), OSC (`ESC ] … BEL|ST`, which a
/// newer tmux emits for hyperlinks) and the bare SO/SI bytes `-e` uses for the
/// DEC line-drawing charset. Plain `-p` output has none and comes back
/// unchanged.
pub fn strip_escapes(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut sgr = Sgr::default(); // unused here; `skip_escape` is the one scanner
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\u{1b}' => rest = skip_escape(rest, &mut sgr),
            '\u{e}' | '\u{f}' => {}
            _ => out.push(c),
        }
    }
    out
}

/// The SGR attributes a character of a `capture-pane -e` line is drawn in,
/// as far as the readers here ask: dim and a grey foreground (claude's own
/// suggestions and placeholders), bold and reverse video (claude 2.1.340's
/// question tabs: `Ask` bold, the current tab reversed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sgr {
    pub(crate) dim: bool,
    pub(crate) bold: bool,
    pub(crate) reverse: bool,
    /// The foreground is a GREY ([`grey_256`], [`grey_rgb`], bright black):
    /// what claude paints its own text in once it is not dim (2.1.348 drew a
    /// suggested reply in colour 240). The default colour, and any colour with
    /// a hue, is not.
    pub(crate) grey: bool,
}

/// `line`'s visible characters, escapes removed as [`strip_escapes`] removes
/// them, each with the [`Sgr`] it is drawn in. The state is tracked from
/// column 0 and starts plain; unstyled input is all plain.
pub(crate) fn styled_chars(line: &str) -> Vec<(char, Sgr)> {
    let mut out = Vec::with_capacity(line.len());
    let mut sgr = Sgr::default();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\u{1b}' => rest = skip_escape(rest, &mut sgr),
            '\u{e}' | '\u{f}' => {}
            _ => out.push((c, sgr)),
        }
    }
    out
}

/// `after` is what follows an ESC. Consumes the sequence and returns the rest:
/// a CSI up to its final byte (an SGR one is folded into `sgr`), an OSC up to
/// BEL or ST, and a lone ESC nothing at all.
fn skip_escape<'a>(after: &'a str, sgr: &mut Sgr) -> &'a str {
    if let Some(csi) = after.strip_prefix('[') {
        let Some(end) = csi.find(|c: char| ('\u{40}'..='\u{7e}').contains(&c)) else { return "" };
        if &csi[end..end + 1] == "m" {
            apply_sgr(&csi[..end], sgr);
        }
        &csi[end + 1..]
    } else if let Some(osc) = after.strip_prefix(']') {
        let mut rest = osc;
        loop {
            let Some(i) = rest.find(['\u{7}', '\u{1b}']) else { return "" };
            if rest[i..].starts_with('\u{7}') {
                return &rest[i + 1..];
            }
            if rest[i + 1..].starts_with('\\') {
                return &rest[i + 2..];
            }
            rest = &rest[i + 1..];
        }
    } else {
        after
    }
}

/// Whether the first visible character after the prompt char on `raw` (a
/// `capture-pane -e` line) is claude's own drawing, not typing: painted dim
/// (SGR 2: its `Try "…"` placeholder, its queued-message hint, and the
/// suggestion of older builds) or in a GREY foreground (2.1.348 drew a
/// suggested reply in colour 240: `2.1.350/composer/`). Typed text is drawn in
/// the default colour, and what claude highlights in typing (a `/command`,
/// colour 153) has a hue, so neither counts. The SGR state is tracked from
/// column 0, so a style set BEFORE the prompt char counts too; whitespace and
/// escapes between the prompt char and the body are walked, so a highlight set
/// before the no-break space (a selection's background) or a dim or grey reset
/// again (`22`/`39`/`0`) before the text does not: a busy claude draws the
/// prompt char itself grey and resets before the text. The prompt char is `❯`
/// anywhere, or the legacy `>` before any other visible character (the
/// stripped line was already checked to be a prompt line). False for a line
/// with no prompt char or no body, and for unstyled input.
fn body_is_claudes(raw: &str) -> bool {
    let mut sgr = Sgr::default();
    let mut seen_prompt = false;
    let mut seen_visible = false;
    let mut rest = raw;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '\u{1b}' => rest = skip_escape(rest, &mut sgr),
            '\u{e}' | '\u{f}' => {}
            _ if seen_prompt => {
                if !c.is_whitespace() {
                    return sgr.dim || sgr.grey;
                }
            }
            '❯' => seen_prompt = true,
            '>' if !seen_visible => seen_prompt = true,
            _ => seen_visible |= !c.is_whitespace(),
        }
    }
    false
}

/// The greys Claude's themes draw their own text in, 24-bit, as measured
/// (`claude-screen/2.1.351/themes/`, the README there): 95 is light and
/// light-daltonized's placeholder and suggestion, 168 the dark themes'
/// inactive text (2.1.351), 153 and 80 their inactive and subtle text in
/// 2.1.314. The placeholder of every other theme is dim, or SGR 90
/// (light-ansi). Every theme types a draft in the default foreground.
const CLAUDE_GREYS: [u32; 4] = [80, 95, 153, 168];
/// How far a channel may be from a measured grey, and the channels from each
/// other: less than one step of the 256-colour ramp (about 10).
const GREY_TOLERANCE: u32 = 6;

/// A grey of the 256-colour palette that Claude draws its own text in: the
/// ramp's 238-249, where [`CLAUDE_GREYS`] land once mapped to 256 colours
/// (239, 240, 246, 248; measured 240 and 248), one step either side; and 8,
/// bright black, which is SGR 90's colour. Not the ramp's dark or light ends,
/// where a theme's near-black or near-white text would land, and not 7 or
/// 15, which a theme may write plain text in.
fn grey_256(n: u32) -> bool {
    n == 8 || (238..=249).contains(&n)
}

/// A 24-bit colour that is one of [`CLAUDE_GREYS`], within
/// [`GREY_TOLERANCE`]: neutral, and near a measured level.
fn grey_rgb(r: u32, g: u32, b: u32) -> bool {
    let (lo, hi) = (r.min(g).min(b), r.max(g).max(b));
    hi - lo <= GREY_TOLERANCE && CLAUDE_GREYS.iter().any(|&v| lo + GREY_TOLERANCE >= v && hi <= v + GREY_TOLERANCE)
}

/// Fold one SGR parameter string (`2`, `0`, `38;5;244`, `1;7`, `38:2::200;2;2`)
/// into `sgr`. `38`/`48`/`58` in the `;` form consume their colour arguments
/// so a channel value of 2 or 7 is not read as an attribute; in the `:` form
/// the arguments are part of the one parameter. Only the foreground (`38`,
/// `30`-`37`, `90`-`97`, `39`) moves `grey`.
fn apply_sgr(params: &str, sgr: &mut Sgr) {
    let ps: Vec<&str> = params.split(';').collect();
    let num = |p: &str| p.split(':').next().unwrap_or("").parse::<u32>().unwrap_or(0);
    let mut i = 0;
    while i < ps.len() {
        match num(ps[i]) {
            0 => *sgr = Sgr::default(),
            1 => sgr.bold = true,
            2 => sgr.dim = true,
            22 => (sgr.bold, sgr.dim) = (false, false),
            7 => sgr.reverse = true,
            27 => sgr.reverse = false,
            30..=37 | 39 | 91..=97 => sgr.grey = false,
            90 => sgr.grey = true,
            c @ (38 | 48 | 58) => {
                // The colour's arguments: after the `:`s of this parameter, or
                // the `;` parameters that follow it, which are consumed.
                let args: Vec<u32> = if ps[i].contains(':') {
                    let mut a: Vec<u32> = ps[i].split(':').skip(1).map(|x| x.parse().unwrap_or(0)).collect();
                    // `38:2::r:g:b` carries an (empty) colour-space id.
                    if a.first() == Some(&2) && a.len() == 5 {
                        a.remove(1);
                    }
                    a
                } else {
                    let take = match ps.get(i + 1).map(|p| num(p)) {
                        Some(5) => 2,
                        Some(2) => 4,
                        _ => 0,
                    };
                    let a = ps[i + 1..(i + 1 + take).min(ps.len())].iter().map(|p| num(p)).collect();
                    i += take;
                    a
                };
                if c == 38 {
                    sgr.grey = match args[..] {
                        [5, n] => grey_256(n),
                        [2, r, g, b] => grey_rgb(r, g, b),
                        _ => false,
                    };
                }
            }
            _ => {}
        }
        i += 1;
    }
}

/// An edge of claude's prompt box — the rule above it and the rule below it.
/// Checked on the FIRST character, since a rule carries a trailing label
/// (`─── Marisol WhatsApp contract discussion ─`) and a boxed layout opens on a
/// corner (`╭───╮`). Any char from the Box Drawing block counts; the ASCII
/// fallback needs a run of three, so a draft line that starts with a markdown
/// bullet ("- add the tests") is not mistaken for the end of the box.
pub(crate) fn is_box_edge(t: &str) -> bool {
    t.starts_with("---") || matches!(t.chars().next(), Some('\u{2500}'..='\u{257f}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERACTIVE: &str = include_str!("../tests/fixtures/claude-probes/interactive.json");
    const SDK_PY_CHILD: &str = include_str!("../tests/fixtures/claude-probes/sdk-py-child.json");
    const SDK_CLI_CHILD: &str = include_str!("../tests/fixtures/claude-probes/sdk-cli-child.json");
    const BACKGROUND: &str = include_str!("../tests/fixtures/claude-probes/background.json");
    const EXTRA_CLI: &str = include_str!("../tests/fixtures/claude-probes/extra-cli.json");

    fn probe(s: &str) -> ClaudeProbe {
        serde_json::from_str(s).expect("probe must parse")
    }


    /// A session resumed from another folder: Claude keeps its transcript in
    /// the folder of the cwd it was BORN in, while the probe names the resume's.
    #[test]
    fn a_resumed_sessions_transcript_is_found_in_its_birth_folder() {
        let root = std::env::temp_dir().join(format!("wt-resumed-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&root);
        let sid = "6a94c3da-0000-4000-8000-000000000001";
        let born = std::path::Path::new(&crate::project::claude_dir_in(&root, "/w/repo/.worktrees/other")).join(format!("{sid}.jsonl"));
        std::fs::create_dir_all(born.parent().unwrap()).unwrap();
        std::fs::create_dir_all(crate::project::claude_dir_in(&root, "/w/repo")).unwrap();
        std::fs::write(&born, "{}\n").unwrap();
        let here = std::path::Path::new(&crate::project::claude_dir_in(&root, "/w/repo")).join(format!("{sid}.jsonl"));
        assert_eq!(transcript_path(&root, "/w/repo", sid), born, "found in the folder it was born in");
        // Cached, and the cache does not outlive the file it found.
        assert_eq!(transcript_path(&root, "/w/repo", sid), born);
        // The cwd folder wins when both hold it.
        std::fs::write(&here, "{}\n").unwrap();
        assert_eq!(transcript_path(&root, "/w/repo", sid), here);
        std::fs::remove_file(&here).unwrap();
        std::fs::remove_file(&born).unwrap();
        // In no folder: the cwd path, so every reader says what it said before.
        let gone = "6a94c3da-0000-4000-8000-000000000002";
        let want = std::path::Path::new(&crate::project::claude_dir_in(&root, "/w/repo")).join(format!("{gone}.jsonl"));
        assert_eq!(transcript_path(&root, "/w/repo", gone), want);
        // A session id that is not a UUID is never searched for.
        std::fs::write(born.with_file_name("x.jsonl"), "{}\n").unwrap();
        assert_eq!(find_transcript(&root, "x"), None);
        // A link in a project folder is not followed.
        let sid3 = "6a94c3da-0000-4000-8000-000000000003";
        let real = root.join("elsewhere.jsonl");
        std::fs::write(&real, "{}\n").unwrap();
        std::os::unix::fs::symlink(&real, born.with_file_name(format!("{sid3}.jsonl"))).unwrap();
        assert_eq!(find_transcript(&root, sid3), None);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn model_display_names_a_model_the_way_people_do() {
        assert_eq!(model_display("claude-opus-5-5"), "Opus 5.5");
        assert_eq!(model_display("claude-opus-5-5[1m]"), "Opus 5.5");
        assert_eq!(model_display("claude-sonnet-5"), "Sonnet 5");
        assert_eq!(model_display("claude-haiku-4-5-20251001"), "Haiku 4.5");
        assert_eq!(model_display("claude-fable-5-1"), "Fable 5.1");
        // Not the shape we know → verbatim, never a mangled guess.
        assert_eq!(model_display("gpt-6-astra"), "gpt-6-astra");
        assert_eq!(model_display("claude-3-opus-20240229"), "claude-3-opus-20240229");
        assert_eq!(model_display("claude-"), "claude-");
    }

    #[test]
    fn transcript_model_is_the_last_real_reply() {
        let lines: Vec<String> = [
            r#"{"type":"assistant","message":{"model":"claude-sonnet-5"}}"#,
            r#"{"type":"assistant","message":{"model":"claude-opus-5-5"}}"#,
            r#"{"type":"user","message":{"content":"hi"}}"#,
            r#"{"type":"assistant","message":{"model":"<synthetic>"}}"#,
            "not json",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(transcript_model(&lines).as_deref(), Some("claude-opus-5-5"));
        assert_eq!(transcript_model(&lines[2..]), None);
    }

    /// Verbatim shape from a real `/model` switch: the confirmation lands in the
    /// transcript immediately, and must outrank the reply before it.
    #[test]
    fn a_model_switch_shows_before_the_next_reply() {
        let switched = |name: &str| {
            serde_json::json!({"type":"user","message":{"role":"user","content":
                format!("<local-command-stdout>Set model to `{name}` and saved as your default for new sessions</local-command-stdout>")}})
            .to_string()
        };
        let reply = r#"{"type":"assistant","message":{"model":"claude-opus-5-5"}}"#.to_string();
        let lines = vec![reply.clone(), switched("Fable 5.1")];
        assert_eq!(transcript_model(&lines).as_deref(), Some("Fable 5.1"));
        assert_eq!(model_display(&transcript_model(&lines).unwrap()), "Fable 5.1");
        // …and a later reply outranks the switch.
        let back = vec![switched("Fable 5.1"), reply];
        assert_eq!(transcript_model(&back).as_deref(), Some("claude-opus-5-5"));
        assert_eq!(transcript_model(&[switched("Default (Opus 5.5)")]).as_deref(), Some("Opus 5.5"));
        assert_eq!(transcript_model(&[switched("Opus 5.5 (1M context)")]).as_deref(), Some("Opus 5.5"));
        // A user's own prose mentioning the phrase is not a switch.
        let prose = serde_json::json!({"type":"user","message":{"content":"Set model to `x` please"}}).to_string();
        assert_eq!(transcript_model(&[prose]), None);
    }

    /// The stuck-green bug, verbatim: the two probes that sat `busy` for 22h and
    /// 32h with their sessions at an idle prompt, next to the two genuinely-busy
    /// probes sampled at the same moment. The park write moves `updatedAt` alone;
    /// a real busy transition writes both stamps together.
    #[test]
    fn a_parked_away_busy_probe_does_not_light_the_dot() {
        // nautiseven: parked mid-turn, +15s between the busy write and the park.
        let stuck = probe(
            r#"{"pid":16304,"cwd":"/w/nautiseven","status":"busy",
                "parkedJobId":"d8d56f6f","updatedAt":1786804861210,
                "statusUpdatedAt":1786804845800}"#,
        );
        assert!(busy_is_delegated(&stuck));
        assert_eq!(effective_state(&stuck), "delegated");

        // geant4: same shape, +891s.
        let stuck2 = probe(
            r#"{"pid":28024,"cwd":"/w/geant4","status":"busy","parkedJobId":"449d44a7",
                "updatedAt":1786767105635,"statusUpdatedAt":1786766214904}"#,
        );
        assert!(busy_is_delegated(&stuck2));

        // Genuinely working, never parked — the dot must stay lit.
        let working = probe(
            r#"{"pid":36804,"cwd":"/w/sync-macs","status":"busy","parkedJobId":null,
                "updatedAt":1786884619732,"statusUpdatedAt":1786884619732}"#,
        );
        assert!(!busy_is_delegated(&working));
        assert_eq!(effective_state(&working), "busy");

        // A NEW turn in a session that once parked a job: `parkedJobId` may well
        // linger, so only the stamps can tell this from the stuck case above.
        let working_after_park = probe(
            r#"{"pid":5387,"cwd":"/w/white-label","status":"busy","parkedJobId":"2b899e3a",
                "updatedAt":1786884619732,"statusUpdatedAt":1786884619732}"#,
        );
        assert!(!busy_is_delegated(&working_after_park));
    }

    /// The three park fields are additions to a file Claude Code owns. A probe
    /// written without them must still parse — a hard error here would drop that
    /// session from the scan and take its dot with it.
    #[test]
    fn a_probe_without_the_park_fields_still_parses_and_stays_busy() {
        let old = probe(r#"{"pid":1,"cwd":"/w/x","status":"busy"}"#);
        assert_eq!(old.parked_job_id, None);
        assert!(!busy_is_delegated(&old), "unknown stamps must never suppress");

        // Half-written is the same story: no pair of stamps, no judgement.
        let partial = probe(
            r#"{"pid":1,"cwd":"/w/x","status":"busy","parkedJobId":"abc","updatedAt":9}"#,
        );
        assert!(!busy_is_delegated(&partial));
    }

    /// A real probe (claude 2.1.259) carries the addressing fields — and older
    /// ones don't, so every one of them is optional.
    #[test]
    fn a_real_probe_yields_name_and_tmux() {
        let p = probe(
            r#"{"pid":34446,"sessionId":"a8f9fa32","cwd":"/w/valleos/.worktrees/communications",
                "version":"2.1.259","kind":"interactive","tmux":"valleos-communications:@14.%16",
                "name":"communications-61","nameSource":"derived","status":"idle",
                "updatedAt":1788391209429,"statusUpdatedAt":1788391209429}"#,
        );
        let agents = agents_at(&[p], "/w/valleos/.worktrees/communications");
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].name.as_deref(), Some("communications-61"));
        assert_eq!(agents[0].tmux.as_deref(), Some("valleos-communications:@14.%16"));
        assert_eq!(agents[0].state, "idle");
        // A different place sees nothing.
        assert!(agents_at(&agents_at_probes(), "/w/elsewhere").is_empty());
    }

    /// A probe is placed by the live pane it names: a project whose folder was
    /// renamed keeps its Claude's dot and `place_status`, though the probe
    /// still names the old folder and the old session. And only by a pane
    /// that vouches for it — a pane id is unique per tmux server, so a Claude
    /// on another server whose id collides stays where its `cwd` says. A pane
    /// that is gone, a row with no id and a probe outside tmux fall back to
    /// `cwd`.
    #[test]
    fn a_probe_is_placed_by_its_live_pane_when_the_pane_vouches_for_it() {
        use crate::tmux::{Pane, PaneList};
        let probe = |tmux: Option<&str>, cwd: &str| -> ClaudeProbe {
            serde_json::from_value(serde_json::json!({ "pid": 1, "cwd": cwd, "status": "busy", "tmux": tmux })).unwrap()
        };
        let row = |s: &str, path: &str, id: &str| Pane { session: s.into(), path: path.into(), cmd: "2.1.309".into(), id: Some(id.into()), ..Pane::default() };
        let gone = "/no/such/old"; // the folder the Claude started in, renamed away
        let elsewhere = std::env::temp_dir().to_string_lossy().into_owned(); // a cwd that exists
        let panes = PaneList::from_panes(vec![row("new-(main)", "/u/new", "%115"), row("mine", "/w/mine", "%3"), row("same", &elsewhere, "%4")]);
        let located = |p: ClaudeProbe| {
            let mut v = vec![p];
            locate(&mut v, &panes);
            v.pop().unwrap()
        };

        // Moved and renamed: the pane is where it is.
        let p = located(probe(Some("old-(main):@114.%115"), gone));
        assert_eq!((p.place_dir(), p.session()), ("/u/new", Some("new-(main)")));
        assert_eq!(probe_dir(&probe(Some("old-(main):@114.%115"), gone), &panes), "/u/new");
        assert_eq!(agents_at(std::slice::from_ref(&p), "/u/new").len(), 1);
        assert!(agents_at(&[p], gone).is_empty(), "not at the folder that is gone");

        // The pane agrees on the session, or on the path: located.
        assert_eq!(located(probe(Some("mine:@1.%3"), &elsewhere)).place_dir(), "/w/mine");
        assert_eq!(located(probe(Some("other:@1.%4"), &elsewhere)).session(), Some("same"));

        // Another server's Claude, its pane id colliding with ours: its
        // session is not the pane's, its cwd exists and is not the pane's.
        let p = located(probe(Some("sandbox-(main):@0.%3"), &elsewhere));
        assert_eq!((p.place_dir(), p.session(), p.live.is_some()), (elsewhere.as_str(), Some("sandbox-(main)"), false));

        // A pane that no longer exists, a probe outside tmux, and rows with no
        // pane id at all (the bats fake): `cwd`, and the name the field gives.
        let p = located(probe(Some("old-(main):@114.%999"), gone));
        assert_eq!((p.place_dir(), p.session(), p.live.is_some()), (gone, Some("old-(main)"), false));
        let p = located(probe(None, gone));
        assert_eq!((p.place_dir(), p.session()), (gone, None));
        let mut v = vec![probe(Some("old-(main):@114.%115"), gone)];
        locate(&mut v, &PaneList::from_rows(vec![("new-(main)".into(), "/u/new".into(), "2.1.309".into())]));
        assert_eq!(v[0].place_dir(), gone);
        // Never located at all: `cwd`.
        assert_eq!(probe(Some("old-(main):@114.%115"), gone).place_dir(), gone);
    }

    fn agents_at_probes() -> Vec<ClaudeProbe> {
        vec![probe(r#"{"pid":1,"cwd":"/w/a","status":"idle"}"#)]
    }

    /// A config root with an empty `sessions/` under the temp dir. Fixtures go
    /// in raw, with `fs::write`: never through the reader under test.
    fn probe_root(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("wtprobe-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sessions")).unwrap();
        d
    }

    /// The (main) probe written 2026-10-28, field for field (values made up): a
    /// whole object and then ONE more `}`, the tail of a longer file the
    /// shorter write did not truncate. serde_json called it "trailing
    /// characters", and the live session vanished from every reader.
    const SHORT_OVER_LONG: &str = concat!(
        r#"{"pid":5389,"sessionId":"0d3c5e2a-7f41-4b8e-9a52-6c1d2e3f4a5b","cwd":"/w/worktrees","#,
        r#""startedAt":1793200000000,"procStart":"Mon Oct 26 09:00:00 2026","version":"2.1.314","#,
        r#""peerProtocol":1,"peerFeatures":["messages"],"kind":"interactive","entrypoint":"cli","#,
        r#""pidDomain":"local","asksForConvertedSkills":false,"tmux":"worktrees-(main):@1.%1","#,
        r#""messagingSocketPath":"/tmp/claude-501/peer.sock","name":"worktrees-(main)","#,
        r#""nameSource":"flag","nameSince":1793200000000,"updatedAt":1793207615286,"#,
        r#""status":"idle","statusUpdatedAt":1793207615286}}"#,
    );

    #[test]
    fn a_probe_followed_by_a_stray_brace_still_counts() {
        assert!(serde_json::from_str::<serde_json::Value>(SHORT_OVER_LONG).is_err(), "the fixture is the bug: not one JSON value");
        let root = probe_root("trailing");
        std::fs::write(root.join("sessions/5389.json"), SHORT_OVER_LONG).unwrap();

        let scan = scan_probes_in(std::slice::from_ref(&root), |pid| pid == 5389);
        assert!(scan.unreadable.is_empty(), "{:?}", scan.unreadable);
        assert_eq!(scan.probes.len(), 1, "a live session hidden by one stray byte");
        let p = &scan.probes[0];
        assert_eq!(p.pid, 5389);
        assert_eq!(p.cwd, "/w/worktrees");
        assert_eq!(p.status, "idle");
        assert_eq!(p.name.as_deref(), Some("worktrees-(main)"));
        assert_eq!(p.tmux.as_deref(), Some("worktrees-(main):@1.%1"));
        assert_eq!(p.session_id.as_deref(), Some("0d3c5e2a-7f41-4b8e-9a52-6c1d2e3f4a5b"));
        assert_eq!(p.kind.as_deref(), Some("interactive"));
        assert_eq!(p.version.as_deref(), Some("2.1.314"));
        assert_eq!(p.parked_job_id, None);
        assert_eq!(p.updated_at, Some(1793207615286));
        assert_eq!(p.status_updated_at, Some(1793207615286));
        assert_eq!(p.root, root);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A file whose FIRST value does not parse is still skipped, but a live
    /// pid's is named, so a session that cannot be seen can be said. A dead
    /// pid's bad file is stale garbage (nothing cleans up after a crash), and a
    /// whole JSON value that is not a probe is skipped silently as before.
    #[test]
    fn a_cut_short_probe_of_a_live_pid_is_reported_and_a_dead_ones_is_not() {
        let root = probe_root("cut");
        let s = root.join("sessions");
        let cut = &SHORT_OVER_LONG[..200];
        std::fs::write(s.join("5389.json"), cut).unwrap(); // live, cut short
        std::fs::write(s.join("4242.json"), cut).unwrap(); // dead, cut short
        std::fs::write(s.join("77.json"), "").unwrap(); // live, empty
        std::fs::write(s.join("88.json"), r#"{"pid":88,"cwd":"/w/x"}"#).unwrap(); // live, no status: not a probe
        std::fs::write(s.join("notes.json"), "garbage").unwrap(); // no pid in the name
        std::fs::write(s.join("99.json"), r#"{"pid":99,"cwd":"/w/y","status":"busy"}"#).unwrap(); // whole, dead
        let live = |pid: i32| [5389, 77, 88].contains(&pid);

        let scan = scan_probes_in(std::slice::from_ref(&root), live);
        assert!(scan.probes.is_empty(), "{:?}", scan.probes);
        let mut got: Vec<(i32, std::path::PathBuf)> = scan.unreadable.iter().map(|u| (u.pid, u.path.clone())).collect();
        got.sort();
        assert_eq!(got, vec![(77, s.join("77.json")), (5389, s.join("5389.json"))]);
        let main = scan.unreadable.iter().find(|u| u.pid == 5389).unwrap();
        assert!(main.error.contains("EOF"), "the parse error is kept: {}", main.error);
        assert!(main.mtime.is_some(), "the mtime is what a log line is keyed on");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unreadable_path_is_shown_from_home() {
        let p = std::path::Path::new("/Users/u/.claude/sessions/5389.json");
        assert_eq!(shown_under(p, "/Users/u"), "~/.claude/sessions/5389.json");
        assert_eq!(shown_under(p, "/Users/u2"), "/Users/u/.claude/sessions/5389.json", "a component, not a string prefix");
        assert_eq!(shown_under(p, ""), "/Users/u/.claude/sessions/5389.json");
    }

    /// The poll scans every 3 s: one log line per (path, mtime), not per tick.
    #[test]
    fn an_unreadable_file_is_logged_once_per_mtime() {
        let at = |secs: u64| Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs));
        let u = |path: &str, mtime| UnreadableProbe { path: path.into(), pid: 1, error: "EOF".into(), mtime };
        let pids = |v: Vec<&UnreadableProbe>| v.into_iter().map(|u| u.path.display().to_string()).collect::<Vec<_>>();
        let mut seen = std::collections::HashSet::new();

        let tick = vec![u("/s/1.json", at(10))];
        assert_eq!(pids(not_yet_logged(&mut seen, &tick)), ["/s/1.json"]);
        assert!(not_yet_logged(&mut seen, &tick).is_empty(), "the next tick says nothing");
        assert!(not_yet_logged(&mut seen, &tick).is_empty());

        // Rewritten and still bad: said again, once. A second file is its own.
        let tick = vec![u("/s/1.json", at(20)), u("/s/2.json", at(20))];
        assert_eq!(pids(not_yet_logged(&mut seen, &tick)), ["/s/1.json", "/s/2.json"]);
        assert!(not_yet_logged(&mut seen, &tick).is_empty());

        // Healed, then broken again at an mtime once seen: said again, and the
        // set holds only what is unreadable now.
        assert!(not_yet_logged(&mut seen, &[]).is_empty());
        assert!(seen.is_empty());
        assert_eq!(pids(not_yet_logged(&mut seen, &[u("/s/1.json", at(20))])), ["/s/1.json"]);
    }

    /// Most active first: the first entry is the one whose state answers "is
    /// anyone working here?" — an idle fork must not hide a busy session.
    #[test]
    fn agents_are_ordered_most_active_first() {
        let probes = vec![
            probe(r#"{"pid":3,"cwd":"/w/a","status":"idle"}"#),
            probe(r#"{"pid":2,"cwd":"/w/a","status":"busy","parkedJobId":"x","updatedAt":5,"statusUpdatedAt":1}"#),
            probe(r#"{"pid":1,"cwd":"/w/a","status":"waiting"}"#),
            probe(r#"{"pid":9,"cwd":"/w/b","status":"busy"}"#),
        ];
        let states: Vec<String> = agents_at(&probes, "/w/a").into_iter().map(|a| a.state).collect();
        assert_eq!(states, vec!["waiting", "delegated", "idle"]);
        // `agent` JSON leaves absent fields out rather than writing nulls.
        let j = serde_json::to_value(&agents_at(&probes, "/w/b")[0]).unwrap();
        assert_eq!(j, serde_json::json!({"provider":"claude","state":"busy","pid":9}));
    }

    /// A print or SDK review launched by the pane's Claude inherits its tmux
    /// address. Even when its probe claims `busy`, it cannot stand for that
    /// pane in the place rows or the shared place_status activity derivation.
    #[test]
    fn sdk_children_do_not_become_the_places_agent() {
        let own = probe(INTERACTIVE);
        for child in [probe(SDK_PY_CHILD), probe(SDK_CLI_CHILD)] {
            for probes in [vec![child.clone(), own.clone()], vec![own.clone(), child.clone()]] {
                let agents = agents_at(&probes, "/w/probe");
                assert_eq!(agents.iter().map(|a| a.pid).collect::<Vec<_>>(), [own.pid]);
                let activity = crate::activity::claude_activity(&probes, "/w/probe").unwrap();
                assert_eq!(activity.state, crate::activity::State::Idle);
                assert_eq!(activity.session.as_deref(), Some("wt-probe"));
            }
            assert!(agents_at(&[child.clone()], "/w/probe").is_empty());
            assert!(crate::activity::claude_activity(&[child], "/w/probe").is_none());
        }
        // A parked job's own background probe is still a place agent.
        let agents = agents_at(&[own, probe(BACKGROUND), probe(EXTRA_CLI)], "/w/probe");
        assert_eq!(agents.iter().map(|a| a.pid).collect::<Vec<_>>(), [1004, 1002, 1005]);
    }

    #[test]
    fn scan_keeps_the_interactive_probe_and_background_job_not_sdk_children() {
        let root = probe_root("interactive-owner");
        for (name, body) in [("1001", SDK_PY_CHILD), ("1002", INTERACTIVE), ("1003", SDK_CLI_CHILD), ("1004", BACKGROUND), ("1005", EXTRA_CLI)] {
            std::fs::write(root.join(format!("sessions/{name}.json")), body).unwrap();
        }
        let scan = scan_probes_in(std::slice::from_ref(&root), |_| true);
        let mut pids = scan.probes.iter().map(|p| p.pid).collect::<Vec<_>>();
        pids.sort_unstable();
        assert_eq!(pids, [1002, 1004, 1005]);
        assert!(scan.unreadable.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    // ── the unsent prompt ───────────────────────────────────────────────────
    // Screens below are real `capture-pane -p` shapes, trimmed to the last few
    // lines. Indentation inside the raw strings is load-bearing: claude indents
    // wrapped continuation lines by two spaces and puts the rule at column 0.

    #[test]
    fn pane_ids_come_out_of_the_probe_field() {
        assert_eq!(pane_id("cdv-random-work:@0.%0"), Some("%0"));
        assert_eq!(pane_id("valleos-communications:@14.%16"), Some("%16"));
        assert_eq!(session_name("valleos-communications:@14.%16"), Some("valleos-communications"));
        // Nothing usable → nothing claimed.
        assert_eq!(pane_id("no-pane-here"), None);
        assert_eq!(pane_id("weird:@0.%"), None);
        assert_eq!(session_name("bare"), None);
    }

    #[test]
    fn an_empty_prompt_is_not_a_draft() {
        let screen = "\
✻ Baked for 1m 11s · done 1:42 PM
─────────────────────────────── Marisol WhatsApp contract discussion ─
❯ 
──────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle)
";
        assert_eq!(draft_from_screen(screen), None);
        // …and a pane with no prompt box at all (a bare shell) says nothing.
        assert_eq!(draft_from_screen("$ ls\nCargo.toml  src\n$ "), None);
    }

    #[test]
    fn a_one_line_draft_is_the_text_after_the_prompt() {
        let screen = "\
✻ Baked for 1m 11s · done 1:42 PM
                                          new task? /clear to save 448.7k tokens
─────────────────────────────── Marisol WhatsApp contract discussion ─
❯ ok now let's look at the wilmar group message
──────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle) · ← 2 agents                          /rc
";
        assert_eq!(
            draft_from_screen(screen).as_deref(),
            Some("ok now let's look at the wilmar group message"),
        );
    }

    #[test]
    fn a_wrapped_draft_joins_its_continuation_lines() {
        let screen = "\
────────────────────────────────────────────────────────────────
❯ rewrite the invoice importer so it takes the csv from stdin and
  writes one json object per row, then add a test for the empty
  file case
────────────────────────────────────────────────────────────────
";
        assert_eq!(
            draft_from_screen(screen).as_deref(),
            Some("rewrite the invoice importer so it takes the csv from stdin and writes one json object per row, then add a test for the empty file case"),
        );
    }

    #[test]
    fn the_legacy_angle_prompt_still_reads() {
        let screen = "\
─────────────────────────────────────────
> check the deploy logs
─────────────────────────────────────────
";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("check the deploy logs"));
        // …but an INDENTED `>` is claude quoting markdown in its own output,
        // not a prompt, and must not become a phantom draft.
        assert_eq!(draft_from_screen("  > a quoted line from the model\n"), None);
    }

    #[test]
    fn a_prompt_on_the_last_line_needs_no_closing_rule() {
        // A capture window can cut the box off mid-way; the draft is still
        // there, and the cursor cell comes back as a block glued to the text.
        let screen = "───────────────────────\n❯ ship it▌";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("ship it"));
    }

    #[test]
    fn a_busy_pane_still_yields_its_queued_text() {
        // The spinner sits ABOVE the box and claude keeps accepting typing —
        // it queues it for after the turn. A spinner is not a reason to stop.
        let screen = "\
✻ Thinking… (18s · ↓ 1.2k tokens · esc to interrupt)
──────────────────────────────────────────────
❯ and after that, run the gates
──────────────────────────────────────────────
";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("and after that, run the gates"));
    }

    // ── styled captures (`capture-pane -e`) ─────────────────────────────────
    // Verbatim from live panes on claude 2.1.273. Under `-e` the rule carries
    // its colour, the prompt line opens on a `39m` reset, and the one thing
    // that tells claude's SUGGESTION from the user's typing is the `2m` (dim)
    // between the prompt's no-break space and the first character.

    #[test]
    fn a_prompt_box_is_told_apart_from_a_screen_without_one() {
        assert!(prompt_box_on_screen("─────\n❯ \n─────\n"));
        // A real idle claude: titled top rule, status line under the box.
        assert!(prompt_box_on_screen("\
✻ Baked for 1m 11s · done 1:42 PM
─────────────────────────────── Marisol WhatsApp contract discussion ─
❯\u{a0}
──────────────────────────────────────────────────────────────────────
  ⏵⏵ auto mode on (shift+tab to cycle)
"));
        assert!(prompt_box_on_screen("─────\n\u{1b}[39m❯\u{a0}\u{1b}[2msuggested\u{1b}[0m\n─────\n"));
        // The trust selector: a `❯` with no box edge above it.
        assert!(!prompt_box_on_screen("Do you trust this folder?\n\n❯ No, exit\n  Yes, I trust this folder\n"));
        assert!(!prompt_box_on_screen("$ ls\nCargo.toml\n$ "));
    }

    #[test]
    fn claudes_own_suggestion_is_not_a_draft() {
        let screen = "\
\u{1b}[38;5;244m─────────────────────────────────────────────────────── cdv-(main) ─
\u{1b}[39m❯\u{a0}\u{1b}[2mcheck the CPU credit balance on prod\u{1b}[0m
\u{1b}[38;5;244m────────────────────────────────────────────────────────────────────
\u{1b}[39m  \u{1b}[38;5;220m⏵⏵ auto mode on\u{1b}[38;5;246m (shift+tab to cycle)\u{1b}[39m
";
        assert_eq!(draft_from_screen(screen), None, "a dim body is claude's suggestion, not typing");
        // A wrapped suggestion drops its reset onto the NEXT line; the tell is
        // still where the body STARTS.
        let screen = "\
\u{1b}[38;5;244m──────────────────────────────────────────── cdv-review-mobile-a
\u{1b}[39m❯\u{a0}\u{1b}[2mwait for both workflows to finish, then run the whole
  suite again
\u{1b}[0m\u{1b}[38;5;244m─────────────────────────────────────────────────────────
";
        assert_eq!(draft_from_screen(screen), None);
        // Dim set BEFORE the chevron, still in effect at the body, counts…
        assert_eq!(draft_from_screen("─────\n\u{1b}[2m❯\u{a0}suggested\u{1b}[0m\n─────\n"), None);
        // …and an OSC (a hyperlink) between the prompt and the dim body is
        // walked, not mistaken for text.
        assert_eq!(draft_from_screen("─────\n❯\u{a0}\u{1b}]8;;http://x\u{7}\u{1b}[2msuggested\u{1b}]8;;\u{7}\n─────\n"), None);
        // The empty-box placeholder is dim too.
        assert_eq!(draft_from_screen("\u{1b}[38;5;244m─────\n\u{1b}[39m❯\u{a0}\u{1b}[2mTry \"fix the failing test\"\u{1b}[0m\n─────\n"), None);
    }

    #[test]
    fn a_styled_typed_draft_still_reads_as_plain_text() {
        // No attribute between the space and the text: the user typed this.
        let screen = "\
\u{1b}[38;5;244m────────────────────── general-stuff-and-chats-miami-apartme
\u{1b}[39m❯\u{a0}what is the
\u{1b}[38;5;244m────────────────────────────────────────────────────────────
";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("what is the"));
        // A selection highlight (a BACKGROUND colour, before the space) is
        // still typing — and the escape must not leak into the text.
        let screen = "\
\u{1b}[38;5;244m───────────────────────────────────────── cdv-docs-restr
\u{1b}[39m❯\u{1b}[48;5;66m\u{a0}we have a ton of doc files. Let's send some
\u{1b}[0m
  1. Make sure the docs match reality.
";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("we have a ton of doc files. Let's send some"));
        // A `2` inside a 24-bit colour is a channel, not the dim attribute…
        let screen = "─────\n❯\u{a0}\u{1b}[38;2;200;2;2mtext\u{1b}[0m\n─────\n";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("text"));
        // …and dim that was RESET before the first character does not count.
        let screen = "─────\n❯\u{a0}\u{1b}[2m\u{1b}[22mtext\n─────\n";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("text"));
        // `-e` brackets DEC line-drawing in bare SO/SI bytes (confirmed on
        // tmux 3.7b); they are not text and must not reach the draft.
        let screen = "─────\n❯\u{a0}\u{e}\u{f}typed\n─────\n";
        assert_eq!(draft_from_screen(screen).as_deref(), Some("typed"));
    }

    macro_rules! fx350 {
        ($name:literal) => {
            include_str!(concat!("../tests/fixtures/claude-screen/2.1.350/composer/", $name))
        };
    }

    /// Claude's suggested reply drawn GREY, not dim: the box of a live 2.1.348
    /// pane that refused the chat's send (`2.1.350/composer/README.md`).
    #[test]
    fn claudes_grey_suggestion_is_not_a_draft() {
        let live = fx350!("suggestion-2.1.348-live.e.txt");
        assert!(prompt_box_on_screen(live));
        assert_eq!(draft_from_screen(live), None, "`❯ yeah deploy it` in colour 240 is Claude's");
        assert_eq!(composer_text(live).as_deref(), Some(""));
        // The plain capture cannot tell: that is why the rows capture `-e`.
        assert_eq!(draft_from_screen(fx350!("suggestion-2.1.348-live.txt")).as_deref(), Some("yeah deploy it"));
        // Every spelling of a grey: the 256-colour ramp and its grey 8, bright
        // black, a neutral 24-bit colour, and the colon forms of both.
        for grey in ["38;5;240", "38;5;246", "38;5;248", "38;5;238", "38;5;249", "38;5;8", "90", "38;2;95;95;95", "38;2;168;168;168", "38;2;153;153;153", "38;2;98;100;98", "38:5:244", "38:2::153:153:153", "38:2:80:80:80"] {
            let screen = format!("─────\n\u{1b}[39m❯\u{a0}\u{1b}[{grey}myeah deploy it\u{1b}[39m\n─────\n");
            assert_eq!(draft_from_screen(&screen), None, "{grey}");
            assert_eq!(composer_text(&screen).as_deref(), Some(""), "{grey}");
        }
    }

    /// Typed text is drawn in the default colour, and Claude colours what it
    /// highlights in a colour that is no grey: both are a person's draft. A grey
    /// set on the prompt char while a turn runs is reset before the text.
    #[test]
    fn a_coloured_or_default_typed_draft_is_still_a_draft() {
        for colour in ["39", "38;5;153", "38;5;231", "38;5;16", "38;5;7", "37", "97", "38;5;232", "38;5;237", "38;5;250", "38;5;255", "38;2;0;0;0", "38;2;255;255;255", "38;2;20;20;20", "38;2;120;120;120", "38;2;230;230;230", "38;2;200;2;2", "38;2;153;153;170", "38;2;102;104;102", "38:5:153"] {
            let screen = format!("─────\n\u{1b}[39m❯\u{a0}\u{1b}[{colour}m/clear now\u{1b}[39m\n─────\n");
            assert_eq!(draft_from_screen(&screen).as_deref(), Some("/clear now"), "{colour}");
        }
        // A grey prompt char, then the reset, then typing (2.1.350, busy).
        assert_eq!(draft_from_screen(fx350!("busy-typed.e.txt")).as_deref(), Some("a draft typed mid-turn"));
        // A grey that is reset (`39`, `0`) before the body does not count.
        assert_eq!(draft_from_screen("─────\n❯\u{a0}\u{1b}[38;5;240m\u{1b}[39mtext\n─────\n").as_deref(), Some("text"));
        assert_eq!(draft_from_screen("─────\n❯\u{a0}\u{1b}[90m\u{1b}[0mtext\n─────\n").as_deref(), Some("text"));
        // A colour after a grey replaces it.
        assert_eq!(draft_from_screen("─────\n❯\u{a0}\u{1b}[38;5;240;38;5;153mtext\n─────\n").as_deref(), Some("text"));
        // A grey BACKGROUND is no grey text.
        assert_eq!(draft_from_screen("─────\n❯\u{a0}\u{1b}[48;5;240mtext\n─────\n").as_deref(), Some("text"));
    }

    /// Claude 2.1.350 as captured (`2.1.350/composer/`): every typed box is a
    /// draft, every box Claude drew itself is empty.
    #[test]
    fn claude_2_1_350_composer_fixtures() {
        for (name, screen, want) in [
            ("idle", fx350!("idle.e.txt"), None),
            ("empty-after-turn", fx350!("empty-after-turn.e.txt"), None),
            ("recap", fx350!("recap.e.txt"), None),
            ("busy-empty", fx350!("busy-empty.e.txt"), None),
            ("busy-queued", fx350!("busy-queued.e.txt"), None),
            ("typed", fx350!("typed.e.txt"), Some("hello typed draft")),
            ("typed-slash", fx350!("typed-slash.e.txt"), Some("/cle")),
            ("typed-at", fx350!("typed-at.e.txt"), Some("look at @READ")),
            ("pasted", fx350!("pasted.e.txt"), Some("[Pasted text #1]")),
            ("pasted-typed", fx350!("pasted-typed.e.txt"), Some("[Pasted text #1] and more")),
            ("busy-typed", fx350!("busy-typed.e.txt"), Some("a draft typed mid-turn")),
        ] {
            assert!(prompt_box_on_screen(screen), "{name}");
            assert_eq!(draft_from_screen(screen).as_deref(), want, "{name}");
            let bare = want.map_or(String::new(), |w| w.chars().filter(|c| !c.is_whitespace()).collect());
            assert_eq!(composer_text(screen), Some(bare), "{name}");
        }
    }

    /// Every one of Claude 2.1.351's seven themes, in 256 colours (inside
    /// tmux, as worktrees runs it) and in 24-bit colour (`2.1.351/themes/`):
    /// no theme's typed text reads as Claude's own, and every theme's
    /// placeholder does — dim in the dark themes, 240 or `95;95;95` in the
    /// light ones, SGR 90 in light-ansi.
    #[test]
    fn no_themes_typed_text_reads_as_claudes_own() {
        macro_rules! theme {
            ($t:literal, $depth:literal) => {
                (
                    concat!($t, "-", $depth),
                    include_str!(concat!("../tests/fixtures/claude-screen/2.1.351/themes/", $t, "-", $depth, "-idle.e.txt")),
                    include_str!(concat!("../tests/fixtures/claude-screen/2.1.351/themes/", $t, "-", $depth, "-typed.e.txt")),
                )
            };
        }
        let themes = [
            theme!("auto", "256"),
            theme!("auto", "24bit"),
            theme!("dark", "256"),
            theme!("dark", "24bit"),
            theme!("light", "256"),
            theme!("light", "24bit"),
            theme!("dark-daltonized", "256"),
            theme!("dark-daltonized", "24bit"),
            theme!("light-daltonized", "256"),
            theme!("light-daltonized", "24bit"),
            theme!("dark-ansi", "256"),
            theme!("dark-ansi", "24bit"),
            theme!("light-ansi", "256"),
            theme!("light-ansi", "24bit"),
        ];
        for (name, idle, typed) in themes {
            assert!(prompt_box_on_screen(idle) && prompt_box_on_screen(typed), "{name}");
            assert_eq!(draft_from_screen(typed).as_deref(), Some("hello typed draft"), "{name}: the typed draft");
            assert_eq!(composer_text(typed).as_deref(), Some("hellotypeddraft"), "{name}");
            assert_eq!(draft_from_screen(idle), None, "{name}: the placeholder is Claude's");
            assert_eq!(composer_text(idle).as_deref(), Some(""), "{name}");
        }
    }

    #[test]
    fn a_long_draft_truncates_on_a_char_boundary() {
        let long = "ó".repeat(300); // multi-byte: a byte slice here would panic
        let screen = format!("─────\n❯ {long}\n─────\n");
        let got = draft_from_screen(&screen).expect("300 chars is a draft");
        assert_eq!(got.chars().count(), DRAFT_MAX + 1, "160 chars plus the ellipsis");
        assert!(got.ends_with('…'));
        assert!(got.starts_with("óóó"));
    }

    /// A `❯` SELECTOR menu is not a draft. Verbatim from claude 2.1.261's trust
    /// prompt in a sandbox pane — the shape that made this rule necessary: the
    /// cursor line and its indented sibling below read exactly like a wrapped
    /// draft, and the parser would have put "No, exit Yes, I trust this folder"
    /// on the row. The tell is what is ABOVE it: a blank line, not the box.
    #[test]
    fn a_selector_menu_is_not_a_draft() {
        let screen = r#"
────────────────────────────────────────
 Accessing workspace:

 /Users/davidpena/.cache/worktrees/sand
 box/ui-tweaks-dr/repo/.worktrees/draft
 test

 Quick safety check: Is this a project
 you created or one you trust? (Like
 your own code, a well-known open
 source project, or work from your
 team). If not, take a moment to review
 what's in this folder first.

 Claude Code'll be able to read, edit,
 and execute files here.

 Security guide

 ❯ No, exit
   Yes, I trust this folder

 Enter to confirm · Esc to cancel
"#;
        assert_eq!(draft_from_screen(screen), None);
    }

    /// …and the same guard on the other side: a `❯` line with no box above it
    /// at all (claude printing a shell-style arrow, a pasted transcript) says
    /// nothing rather than guessing.
    #[test]
    fn a_prompt_line_with_no_box_above_it_is_ignored() {
        assert_eq!(draft_from_screen("some output\n❯ not a real prompt\n"), None);
        // The box's own corner counts as an edge, so a boxed layout still reads.
        assert_eq!(
            draft_from_screen("╭──────────────╮\n❯ boxed and typed\n╰──────────────╯\n").as_deref(),
            Some("boxed and typed"),
        );
    }

    /// Verbatim bytes from a live claude 2.1.261 pane (40 columns, so the draft
    /// wraps). The separator after `❯` is U+00A0, NOT a space — the one thing
    /// that made every hand-written fixture pass and every real pane fail.
    #[test]
    fn a_real_pane_uses_a_no_break_space_after_the_prompt_char() {
        let screen = "\
─────────── sbx-ui-tweaks-dr-drafttest ─
\u{276f}\u{a0}check the invoice importer before I
  forget
────────────────────────────────────────
  \u{23f5}\u{23f5} auto mode on (shift+tab to cycle)
";
        assert_eq!(
            draft_from_screen(screen).as_deref(),
            Some("check the invoice importer before I forget"),
        );
    }
}
