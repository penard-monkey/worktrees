//! A lane's finish that nobody was told of (`docs/proposals/lane-finish-notice.md`).
//!
//! A lane is a place that was launched against a brief. It FINISHES when its
//! agent goes idle after a turn or its session ends, and the finish is
//! UNREPORTED when the lane neither filed a `report` to the place its reports
//! route to, nor sent a message, since that turn began. This module is the ONE
//! derivation of that, read on demand from what already exists: the probes and
//! pane list (`activity`), the transcript's CONTENT (never its mtime), the
//! message log (`messages`) and git. It writes nothing, needs no running serve,
//! and the same answer reaches the Claude hook (`agent-hook lane-notice`), MCP
//! `place_status` / `messages`, and any harness that can call them.
//!
//! The rule is pure ([`unreported`]) and tested apart from the reading
//! ([`Reader`]). The seen-marker that makes a hook announce each finish once
//! per Claude session is the hook's ([`Marker`]); the derivation has no state.

use serde::Serialize;
use std::path::{Path, PathBuf};

use crate::activity::{self, State};
use crate::model::PlaceRef;
use crate::project::Project;
use crate::{agent, clientinbox, harness, lineage, messages, ops, store, tmux};

/// How much of a transcript's end is read for the last turn.
pub const TAIL_BYTES: u64 = 256 * 1024;
/// A finish older than this is history, not news: a lane that ended last week
/// was seen or abandoned, and announcing it now is noise.
pub const MAX_AGE_SECS: i64 = 24 * 3600;
/// Commits named in a notice.
const SHOWN_COMMITS: usize = 3;

/// The newest turn of a lane's agent, as its transcript says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// When the person's (or the brief opener's) prompt that began it was
    /// written. `None` when the tail holds no such entry: the turn began
    /// further back than the window.
    pub started: Option<i64>,
    /// The newest timestamp INSIDE the transcript.
    pub ended: i64,
    /// The agent sent a message of its own (Claude's `SendMessage`) after the
    /// turn began. Name only: nothing of its text is read.
    pub sent: bool,
}

/// What the rule needs to know about one lane.
#[derive(Clone, Debug)]
pub struct Facts {
    /// The place has a brief (`ops::BRIEF_PATH`): it is a lane.
    pub briefed: bool,
    /// When the brief was written, the floor for "work it has acted on".
    pub brief_at: Option<i64>,
    pub state: State,
    pub turn: Option<Turn>,
    /// When the lane filed messages to the place its reports route to.
    pub reports: Vec<i64>,
    pub now: i64,
}

/// The finished turn's end, when it is an unreported finish. Pure.
///
/// Not a finish: no brief; the agent is busy, waiting, or something nobody
/// reports on (`unknown`); no turn at all; a turn that ended before the brief
/// was written; one older than [`MAX_AGE_SECS`]. Reported: a message from the
/// lane to the route's place no earlier than the turn's first prompt (or, when
/// the tail cannot say, the brief), or a `SendMessage` of the lane's own in the
/// turn.
pub fn unreported(f: &Facts) -> Option<i64> {
    if !f.briefed || !matches!(f.state, State::Idle | State::None) {
        return None;
    }
    let turn = f.turn.as_ref()?;
    if f.brief_at.is_some_and(|b| turn.ended < b) || f.now - turn.ended > MAX_AGE_SECS {
        return None;
    }
    (!reported(turn, f.brief_at, &f.reports)).then_some(turn.ended)
}

/// Whether `turn` was reported: a `SendMessage` of the lane's own in it, or a
/// message from the lane to the route's place no earlier than the turn's first
/// prompt (the brief, when the tail cannot say). The cheap half of the rule: it
/// needs no agent state, so the reader asks it first and most lanes stop here.
pub fn reported(turn: &Turn, brief_at: Option<i64>, reports: &[i64]) -> bool {
    let since = turn.started.or(brief_at).unwrap_or(0);
    turn.sent || reports.iter().any(|r| *r >= since)
}

/// One unreported finish.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Finish {
    pub lane: String,
    /// When the last turn ended (epoch seconds).
    pub finished: i64,
    /// The session is gone (as against idle at its prompt).
    pub ended: bool,
    /// Commits on the lane's branch that the default base does not have.
    pub ahead: u32,
    /// The newest of them, short.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub commits: Vec<String>,
    /// Who the lane's reports route to.
    pub reports_to: String,
    /// The lane's last turn ended in an error: Codex's own words. A failed
    /// turn is no finished work, but a lane that stopped on one and said
    /// nothing is exactly the silence this exists to end (2026-12-06: a lane
    /// on an unknown model died in two seconds and nobody was told).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// Every turn it ran failed: it never started on its brief.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub never_started: bool,
    /// The harness whose turn this is (a provider id: `claude`, `codex`,
    /// `pi`, `kimi`). Not on the wire: it decides who must be told — a Claude
    /// lane tells its starter itself (`notify_when_idle`), every other lane's
    /// finish is the engine's to wake (main) for (`worktrees_api::mainwake`).
    #[serde(skip)]
    pub provider: &'static str,
}

impl Finish {
    /// What a once-only marker remembers it by: a new turn is a new finish.
    pub fn id(&self) -> String {
        format!("{}@{}", self.lane, self.finished)
    }

    /// The notice, one line. `now` for the age.
    pub fn line(&self, now: i64) -> String {
        let age = age(now - self.finished);
        let what = if self.ended { "'s session ended" } else { " went idle" };
        let work = self.work();
        if let Some(why) = &self.failed {
            let head = if self.never_started { "did not start" } else { "stopped on an error" };
            // Codex's message ends a sentence of its own.
            let why = why.trim_end().trim_end_matches('.');
            return format!(
                "Worker {} {head} {age} ago ({work}): {why}. Check it: place_status {}, then reopen it on another model or message it.",
                self.lane, self.lane
            );
        }
        format!(
            "Worker {}{what} {age} ago ({work}) and has not reported. Check it: place_status {}, then read its terminal or message it.",
            self.lane, self.lane
        )
    }

    fn work(&self) -> String {
        match (self.ahead, self.commits.first()) {
            (0, _) => "no commits".to_string(),
            (n, Some(_)) => format!("{n} commit{} ahead: {}", if n == 1 { "" } else { "s" }, self.commits.join(", ")),
            (n, None) => format!("{n} commit{} ahead", if n == 1 { "" } else { "s" }),
        }
    }

    /// The line this computer files for the client that started the lane. It
    /// says who wrote it, because it is filed under the lane's address, and
    /// gives no age, because it is read at any later time.
    pub fn client_line(&self) -> String {
        let how = match (&self.failed, self.never_started, self.ended) {
            (Some(_), true, _) => "did not start",
            (Some(_), false, _) => "stopped on an error",
            (None, _, true) => "ended without a report",
            (None, _, false) => "went idle without a report",
        };
        let why = self.failed.as_deref().map(|w| format!(": {}", w.trim_end().trim_end_matches('.').chars().take(1000).collect::<String>())).unwrap_or_default();
        format!("[worktrees: this computer wrote this line, not the lane] The lane {how} ({}){why}. place_status and read_agent show where it is.", self.work())
    }
}

fn age(secs: i64) -> String {
    match secs.max(0) {
        s if s < 90 => format!("{s}s"),
        s if s < 90 * 60 => format!("{}m", (s + 30) / 60),
        s => format!("{}h", (s + 1800) / 3600),
    }
}

/// A Codex lane's newest turn, when it failed: when, Codex's words, and
/// whether every turn of the rollout failed (it never started).
struct Failed {
    at: Option<i64>,
    message: String,
    only: bool,
}

fn codex_failed_turn(path: &str) -> Option<Failed> {
    let rollout = crate::codex::latest_rollout(path)?;
    match activity::codex_tail(&rollout).1? {
        crate::codex::Turn::Failed { at, message, .. } => Some(Failed { at, message: format!("Codex stopped with an error: {message}"), only: crate::codex::only_failed(&rollout) }),
        _ => None,
    }
}

/// What an exited lane's own harness file says of its last turn.
struct Gone {
    provider: &'static str,
    ended: i64,
    failed: Option<Failed>,
}

/// The last turn of a Codex, pi or kimi lane whose agent is no longer running
/// in `path`, from that harness's own file, the newest of them; read only,
/// never a file of the harness's written. `None` for a turn the person
/// interrupted (Esc writes it as aborted: they were at the prompt) and where no
/// harness wrote anything for this place.
///
/// A turn the file shows still running is one the agent left mid-way: a kill
/// writes no `turn_aborted`, and nothing runs in the place to finish it. It is
/// dated from the newest record in the file.
fn gone_turn(path: &str) -> Option<Gone> {
    [codex_gone(path), pi_gone(path), kimi_gone(path)].into_iter().flatten().max_by_key(|g| g.ended)
}

/// The lane's own Codex thread: `codex::latest_rollout`, which counts only a
/// thread a person talks to in this folder (`is_user_thread`: never the
/// auto-review guardian's or an `exec` run's rollout, which share the cwd and
/// start later), the same rule a resume picks its thread by. The lane's
/// helper keeps no record of its thread past its own end (`codexlane`'s
/// directory goes with it), so the folder's newest user thread is the lane's.
fn codex_gone(path: &str) -> Option<Gone> {
    let rollout = crate::codex::latest_rollout(path)?;
    let newest = || last_turn(&activity::tail_lines_checked(&rollout, TAIL_BYTES).ok()?).map(|t| t.ended);
    let gone = |ended| Some(Gone { provider: crate::provider::CODEX.id, ended, failed: None });
    match activity::codex_tail(&rollout).1? {
        crate::codex::Turn::Done { at, .. } => gone(at.or_else(newest)?),
        crate::codex::Turn::Busy => gone(newest()?),
        crate::codex::Turn::Failed { at, message, .. } => {
            let ended = at.or_else(newest)?;
            let failed = Failed { at: Some(ended), message: format!("Codex stopped with an error: {message}"), only: crate::codex::only_failed(&rollout) };
            Some(Gone { provider: crate::provider::CODEX.id, ended, failed: Some(failed) })
        }
        crate::codex::Turn::Aborted => None,
    }
}

/// The place's current pi session (`pi::current_session`: started in this
/// place, not a folder's older one).
fn pi_gone(path: &str) -> Option<Gone> {
    use crate::pi::{self, PiTurn};
    let s = pi::current_session(&pi::session_dir(path), path)?;
    let last = || pi::last_entry_at(&s.path);
    let gone = |ended| Some(Gone { provider: crate::provider::PI.id, ended, failed: None });
    match pi::session_tail(&s.path).1? {
        PiTurn::Done { at } => gone(at.or_else(last)?),
        PiTurn::Busy => gone(last()?),
        // pi keeps no words for it: its retries ran out.
        PiTurn::Failed => {
            let ended = last()?;
            let failed = Failed { at: Some(ended), message: "pi stopped with an error: its retries ran out".into(), only: false };
            Some(Gone { provider: crate::provider::PI.id, ended, failed: Some(failed) })
        }
        PiTurn::Aborted => None,
    }
}

/// The place's current kimi session (`kimi::current_session`). kimi's wire
/// log has no failed turn of its own; a session's `updatedAt` dates one it
/// left mid-way.
fn kimi_gone(path: &str) -> Option<Gone> {
    use crate::kimi::{self, KimiTurn};
    let s = kimi::current_session(path)?;
    let last = (s.updated_ms > 0).then_some(s.updated_ms / 1000);
    let ended = match kimi::session_tail(&s.wire()).1? {
        KimiTurn::Done { at } => at.or(last)?,
        KimiTurn::Busy | KimiTurn::Waiting => last?,
        KimiTurn::Aborted => return None,
    };
    Some(Gone { provider: crate::provider::KIMI.id, ended, failed: None })
}

// ── the transcript ──────────────────────────────────────────────────────────

/// The newest turn in transcript `lines` (oldest first). `None` when no entry
/// carries a timestamp. Claude writes tool results, system reminders and
/// compact summaries as `type: "user"` too, so a PROMPT is a user entry that is
/// not meta, not a sidechain, not a compact summary, and whose content is text.
pub fn last_turn(lines: &[String]) -> Option<Turn> {
    let mut ended: Option<i64> = None;
    let mut started: Option<i64> = None;
    let mut sent_at: Vec<i64> = Vec::new();
    for l in lines {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(l) else { continue };
        let Some(at) = v.get("timestamp").and_then(|t| t.as_str()).and_then(crate::sysclock::parse_iso8601) else { continue };
        ended = Some(ended.map_or(at, |e| e.max(at)));
        if is_prompt(&v) {
            started = Some(at);
            sent_at.clear();
        } else if sends(&v) {
            sent_at.push(at);
        }
    }
    Some(Turn { started, ended: ended?, sent: !sent_at.is_empty() })
}

fn is_prompt(v: &serde_json::Value) -> bool {
    if v.get("type").and_then(|t| t.as_str()) != Some("user") {
        return false;
    }
    let flag = |k: &str| v.get(k).and_then(|b| b.as_bool()) == Some(true);
    if flag("isMeta") || flag("isSidechain") || flag("isCompactSummary") {
        return false;
    }
    match v.pointer("/message/content") {
        Some(serde_json::Value::String(s)) => !s.trim().is_empty(),
        Some(serde_json::Value::Array(a)) => a.iter().any(|b| b.get("type").and_then(|t| t.as_str()) == Some("text")),
        _ => false,
    }
}

/// An assistant entry that calls Claude's own messaging. The tool's name only.
fn sends(v: &serde_json::Value) -> bool {
    v.get("type").and_then(|t| t.as_str()) == Some("assistant")
        && v.pointer("/message/content").and_then(|c| c.as_array()).is_some_and(|a| {
            a.iter().any(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_use") && b.get("name").and_then(|n| n.as_str()) == Some("SendMessage"))
        })
}

// ── the reading ─────────────────────────────────────────────────────────────

/// What one derivation reads, fetched once: the places, the store, the panes
/// and the Claude probes. Cheap by design: no `ls()` (a git status per place),
/// so a hook can afford it on every prompt.
pub struct Reader<'a> {
    p: &'a Project,
    places: Vec<PlaceRef>,
    births: Vec<(String, Option<i64>)>,
    store: store::Store,
    /// Probes as the files say, with no pane lookup: enough to find a lane's
    /// transcript, and read before any `tmux` is spawned.
    raw_probes: std::cell::OnceCell<Vec<agent::ClaudeProbe>>,
    /// Panes and probes located in them: what the activity readers need, read
    /// only once a lane has not been dismissed by its transcript and messages.
    live: std::cell::OnceCell<(Option<tmux::PaneList>, Vec<agent::ClaudeProbe>)>,
    now: i64,
}

impl<'a> Reader<'a> {
    pub fn new(p: &'a Project) -> Reader<'a> {
        let places = p.place_index();
        let store = store::read_lenient(&p.main_root);
        // Birth times only decide whether a lineage link still holds (the
        // place it names was not born after it); a project with no links needs
        // none, and each is a `stat` process (~2 ms a place).
        let linked = store.places.values().any(|d| d.started_by.is_some() || d.handed_to.is_some() || d.under.is_some());
        let births = if linked { p.births_of(&places) } else { places.iter().map(|r| (r.slug.clone(), None)).collect() };
        Reader { p, places, births, store, raw_probes: Default::default(), live: Default::default(), now: crate::sysclock::now_epoch() }
    }

    fn raw_probes(&self) -> &[agent::ClaudeProbe] {
        self.raw_probes.get_or_init(|| agent::live_probes_in(None))
    }

    fn live_state(&self) -> &(Option<tmux::PaneList>, Vec<agent::ClaudeProbe>) {
        self.live.get_or_init(|| {
            let panes = tmux::PaneList::fetch();
            let probes = agent::live_probes_in(panes.as_ref());
            (panes, probes)
        })
    }

    /// The place `here` lies in (the deepest), from the index already read.
    pub fn place_at(&self, here: &Path) -> Option<&PlaceRef> {
        let here = std::fs::canonicalize(here).unwrap_or_else(|_| here.to_path_buf());
        let wt = Path::new(self.p.wt_root_dir());
        self.places
            .iter()
            .filter(|r| here.starts_with(&r.path))
            .max_by_key(|r| r.path.len())
            .filter(|r| !(r.is_main && here.starts_with(wt)))
    }

    fn path(&self, slug: &str) -> Option<&str> {
        self.places.iter().find(|r| r.slug == slug).map(|r| r.path.as_str())
    }

    fn activity(&self, slug: &str, path: &str) -> activity::Activity {
        let (panes, probes) = self.live_state();
        let scan = harness::Scan { probes, panes: panes.as_ref() };
        let readings = harness::place_activities(self.p, slug, path, &scan);
        let here = panes.as_ref().map(|pl| self.p.place_panes(slug, pl));
        activity::place_answer(readings.into_iter().map(|(_, x)| x), here.as_deref(), &self.p.session_name(slug))
    }

    fn live(&self, slug: &str) -> bool {
        let (panes, probes) = self.live_state();
        self.path(slug).is_some_and(|path| self.p.agent_running(slug, path, probes, panes.as_ref()))
    }

    /// Where `lane`'s reports route to now. `None` for `(main)` and for a lane
    /// a workspace chat or an idea conversation started (its reports go there,
    /// which is no place). A client's lane routes to the client's address while
    /// that takes reports, else up the tree, as `report` does.
    pub fn route_of(&self, lane: &str) -> Option<String> {
        let link = self.store.places.get(lane).and_then(|d| d.started_by.as_ref());
        if lane == lineage::MAIN || link.is_some_and(|l| l.chat.is_some() || l.idea.is_some()) {
            return None;
        }
        if let Some(client) = link.and_then(|l| l.client.as_ref()).filter(|c| clientinbox::takes_reports(&self.p.main_root, c)) {
            return Some(client.clone());
        }
        let index = lineage::Index::new(self.births.iter().map(|(s, b)| (s.as_str(), *b)), &self.store.places);
        Some(index.route(lane, &|s| self.live(s)).to)
    }

    /// The lane's own finish, whoever it reports to.
    pub fn finish_of(&self, lane: &str) -> Option<Finish> {
        let to = self.route_of(lane)?;
        self.finish_to(lane, &to)
    }

    /// `lane`'s unreported finish, with `to` as the place that must hear of it.
    fn finish_to(&self, lane: &str, to: &str) -> Option<Finish> {
        let path = self.path(lane)?.to_string();
        let brief = Path::new(&path).join(ops::BRIEF_PATH);
        let md = std::fs::symlink_metadata(&brief).ok().filter(|m| m.file_type().is_file())?;
        let brief_at = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
        let reports: Vec<i64> = match clientinbox::ClientAddress::parse(to) {
            Some(addr) => clientinbox::reports(&self.p.main_root, &addr, lane),
            None => {
                let dir = messages::dir(Path::new(&self.p.git_common));
                messages::for_place(&dir, to, messages::now_ms()).into_iter().filter(|s| s.msg.from == lane).map(|s| s.msg.created).collect()
            }
        };
        // Cheapest first: a Claude lane that reported its last turn is done
        // with here, before any harness is asked what it is doing (the bulk of
        // the cost on a project with many lanes).
        let claude = self.claude_turn(&path);
        if claude.as_ref().is_some_and(|t| reported(t, brief_at, &reports)) {
            return None;
        }
        let act = self.activity(lane, &path);
        // A Codex turn that FAILED has no completion stamp (`codex_state`), so
        // it is dated from the failure itself and carries Codex's words.
        let failure = (act.provider == Some("codex") && act.reason.as_deref().is_some_and(|r| r.starts_with("failed:")))
            .then(|| codex_failed_turn(&path))
            .flatten();
        // Nothing runs in the place and it has no Claude turn: a Codex, pi or
        // kimi lane whose agent went away. The live readers see only a running
        // program, so its own file says how its last turn ended ([`gone_turn`]).
        let gone = (act.provider.is_none() && act.state == State::None && claude.is_none()).then(|| gone_turn(&path)).flatten();
        let (provider, turn, failure) = match (act.provider, gone) {
            (None, Some(g)) => (g.provider, Some(Turn { started: None, ended: g.ended, sent: false }), g.failed),
            (Some("claude") | None, _) => (crate::provider::CLAUDE.id, claude, failure),
            (Some(p), _) => {
                let turn = match &failure {
                    Some(f) => f.at.map(|d| Turn { started: None, ended: d, sent: false }),
                    None => act.last_done.map(|d| Turn { started: None, ended: d, sent: false }),
                };
                (p, turn, failure)
            }
        };
        let facts = Facts { briefed: true, brief_at, state: act.state, turn, reports, now: self.now };
        let finished = unreported(&facts)?;
        let (ahead, commits) = self.commits(&path);
        let (failed, never_started) = match failure {
            Some(f) => (Some(f.message), f.only),
            None => (None, false),
        };
        Some(Finish {
            lane: lane.to_string(),
            finished,
            ended: act.state == State::None,
            ahead,
            commits,
            reports_to: to.to_string(),
            failed,
            never_started,
            provider,
        })
    }

    /// The transcript of the lane's Claude: the live probe's session, else the
    /// newest file of its project folder (a session that ended). Dated by
    /// content; the mtime only picks the candidate.
    fn claude_turn(&self, path: &str) -> Option<Turn> {
        let probes = self.raw_probes();
        let file = agent::agents_at(probes, path)
            .into_iter()
            .find_map(|a| probes.iter().find(|p| p.pid == a.pid).and_then(agent::probe_transcript))
            .filter(|f| f.is_file())
            .or_else(|| newest_transcript(&self.p.claude_config_root(), path))?;
        last_turn(&activity::tail_lines_checked(&file, TAIL_BYTES).ok()?)
    }

    fn commits(&self, path: &str) -> (u32, Vec<String>) {
        let base = self.p.base_ref();
        let range = format!("{base}..HEAD");
        let n = crate::git::git_out(path, &["rev-list", "--count", &range, "--"]).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        if n == 0 {
            return (0, Vec::new());
        }
        let shown = format!("-{SHOWN_COMMITS}");
        let log = crate::git::git_out(path, &["log", &shown, "--format=%h", &range, "--"]).unwrap_or_default();
        (n, log.lines().map(str::to_string).collect())
    }

    /// Every lane whose reports route to `me`, finished and unreported, oldest
    /// first.
    pub fn pending_for(&self, me: &str) -> Vec<Finish> {
        let lanes: Vec<String> = self.places.iter().filter(|r| !r.is_main && r.slug != me).map(|r| r.slug.clone()).collect();
        let mut out: Vec<Finish> = lanes
            .iter()
            .filter(|l| self.has_brief(l))
            .filter(|l| self.route_of(l).as_deref() == Some(me))
            .filter_map(|l| self.finish_to(l, me))
            .collect();
        out.sort_by_key(|f| (f.finished, f.lane.clone()));
        out
    }

    /// Every lane's own unreported finish, each with the place ITS reports
    /// route to (the nav's mark on the lane's row), oldest first.
    pub fn all_finishes(&self) -> Vec<Finish> {
        let mut out: Vec<Finish> =
            self.places.iter().filter(|r| !r.is_main && self.has_brief(&r.slug)).filter_map(|r| self.finish_of(&r.slug)).collect();
        out.sort_by_key(|f| (f.finished, f.lane.clone()));
        out
    }

    fn has_brief(&self, slug: &str) -> bool {
        self.path(slug).is_some_and(|p| std::fs::symlink_metadata(Path::new(p).join(ops::BRIEF_PATH)).is_ok_and(|m| m.file_type().is_file()))
    }
}

/// The newest `*.jsonl` of `root`'s project folder for `path`, by mtime.
fn newest_transcript(root: &Path, path: &str) -> Option<PathBuf> {
    let dir = crate::project::claude_dir_in(root, path);
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".jsonl") && e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

// ── the nav's mark, and the cache that keeps the poll cheap ─────────────────

/// What a place's snapshot row carries as `unreported_finish`: lane-free
/// facts only (times, a count, the place its reports go to). The commits'
/// names stay out: a row reaches paired devices.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub finished: i64,
    pub ended: bool,
    pub ahead: u32,
    pub reports_to: String,
    /// Codex's words for the error its last turn ended in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub never_started: bool,
}

impl From<&Finish> for Mark {
    fn from(f: &Finish) -> Mark {
        Mark { finished: f.finished, ended: f.ended, ahead: f.ahead, reports_to: f.reports_to.clone(), failed: f.failed.clone(), never_started: f.never_started }
    }
}

/// The lanes of `p` that could have a finish: places under `.worktrees/` with a
/// brief. A directory read and a stat each, no git, no tmux.
pub fn briefed_lanes(p: &Project) -> Vec<(String, String)> {
    p.worktree_dirs()
        .into_iter()
        .filter(|d| std::fs::symlink_metadata(Path::new(d).join(ops::BRIEF_PATH)).is_ok_and(|m| m.file_type().is_file()))
        .map(|d| (Path::new(&d).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), d))
        .collect()
}

fn stat_key(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => {
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
            format!("{}:{t}", m.len())
        }
        Err(_) => "-".into(),
    }
}

/// Everything that can change an answer, reduced to one string: each lane's
/// brief and transcript (the live probe's session file, else the project
/// folder's own stamp, which moves when a session starts), its probes' states,
/// the message log's stamp and the store's. A few stats and
/// one directory scan: this is what a poll tick pays when nothing happened.
pub fn signature(p: &Project, lanes: &[(String, String)]) -> String {
    let probes = agent::live_probes_in(None);
    let root = p.claude_config_root();
    let mut s = String::new();
    for (slug, path) in lanes {
        s.push_str(slug);
        s.push('|');
        s.push_str(&stat_key(&Path::new(path).join(ops::BRIEF_PATH)));
        let mine: Vec<&agent::ClaudeProbe> = probes.iter().filter(|q| q.represents_place_agent() && q.place_dir() == path.as_str()).collect();
        for q in &mine {
            s.push_str(&format!("|{}:{}:{:?}", q.pid, q.status, q.updated_at));
            if let Some(f) = agent::probe_transcript(q) {
                s.push('|');
                s.push_str(&stat_key(&f));
            }
        }
        s.push('|');
        s.push_str(&stat_key(Path::new(&crate::project::claude_dir_in(&root, path))));
        s.push('\n');
    }
    s.push_str(&stat_key(&messages::dir(Path::new(&p.git_common))));
    s.push('\n');
    // A client's lane reports there.
    s.push_str(&stat_key(&clientinbox::inbox_path(&crate::wsfolder::root())));
    s.push('\n');
    s.push_str(&stat_key(&Path::new(&p.main_root).join(".worktrees.places.json")));
    s.push('\n');
    s
}

/// One project's finishes, kept between polls. [`Cache::refresh`] recomputes
/// only when the [`signature`] (or the poll's tmux fingerprint) moved, or when
/// `force` says the clock may have (a finish ages out after [`MAX_AGE_SECS`],
/// and a Codex turn ends in a file nothing here stats).
///
/// Two readers share it: the snapshot reads [`Cache::mark`], the poll asks
/// [`Cache::moved`] and re-lists when it says yes. `moved` compares with what
/// the POLL last announced, not with what any refresh last saw, so a snapshot
/// that happened to recompute first cannot swallow the change for every other
/// client.
#[derive(Default)]
pub struct Cache {
    sig: Option<String>,
    extra: String,
    finishes: Vec<Finish>,
    announced: Vec<Finish>,
}

impl Cache {
    /// `extra`: the poll's tmux fingerprint (a session ending moves no file but
    /// moves that); `None` from a caller that has none, which leaves it as the
    /// poll last said.
    pub fn refresh(&mut self, p: &Project, extra: Option<&str>, force: bool) {
        let lanes = briefed_lanes(p);
        let sig = signature(p, &lanes);
        let extra_moved = extra.is_some_and(|e| e != self.extra);
        if let Some(e) = extra {
            self.extra = e.to_string();
        }
        if !force && !extra_moved && self.sig.as_deref() == Some(sig.as_str()) {
            return;
        }
        self.sig = Some(sig);
        self.finishes = if lanes.is_empty() { Vec::new() } else { Reader::new(p).all_finishes() };
    }

    /// Whether the set of finishes differs from the last one this returned
    /// `true` for. Remembers it.
    pub fn moved(&mut self) -> bool {
        if self.finishes == self.announced {
            return false;
        }
        self.announced = self.finishes.clone();
        true
    }

    pub fn finishes(&self) -> &[Finish] {
        &self.finishes
    }

    /// `slug`'s mark, if it has a finish.
    pub fn mark(&self, slug: &str) -> Option<Mark> {
        self.finishes.iter().find(|f| f.lane == slug).map(Mark::from)
    }
}

// ── the once-only marker ────────────────────────────────────────────────────

/// What one Claude session has been told, in `<state dir>/lane-finish/<session>.json`
/// (0600, `fsx::write_atomic`, never in a repo).
pub struct Marker {
    path: PathBuf,
}

/// Most ids a marker remembers.
const MARKER_CAP: usize = 200;
/// A marker nobody touched in this long belongs to a dead session.
const MARKER_STALE_SECS: u64 = 7 * 24 * 3600;

impl Marker {
    pub fn dir() -> Option<PathBuf> {
        Some(crate::init::state_dir()?.join("lane-finish"))
    }

    /// `None` for a session id that is not safe in a file name.
    pub fn for_session(dir: &Path, session: &str) -> Option<Marker> {
        crate::pending::session_ok(session).then(|| Marker { path: dir.join(format!("{session}.json")) })
    }

    pub fn seen(&self) -> Vec<String> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.get("seen").cloned())
            .and_then(|s| serde_json::from_value(s).ok())
            .unwrap_or_default()
    }

    /// Remember `ids` too. Best effort: a write that fails only means a notice
    /// may be said twice.
    pub fn add(&self, ids: &[String]) {
        let mut all = self.seen();
        all.extend(ids.iter().cloned());
        if all.len() > MARKER_CAP {
            all.drain(..all.len() - MARKER_CAP);
        }
        let Some(dir) = self.path.parent() else { return };
        if std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700).create(dir).is_err() {
            return;
        }
        let body = serde_json::json!({ "seen": all }).to_string();
        let _ = crate::fsx::write_atomic(&self.path, body.as_bytes(), Some(std::os::unix::fs::PermissionsExt::from_mode(0o600)));
        sweep(dir);
    }
}

fn sweep(dir: &Path) {
    let now = std::time::SystemTime::now();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d.as_secs() > MARKER_STALE_SECS));
        if old && e.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// ── the hook ────────────────────────────────────────────────────────────────

/// What `agent-hook lane-notice` prints for the Claude of the place at `cwd`:
/// the notices it has not said yet, one line each, then remembered. `all`
/// ignores the marker (a compacted or cleared context lost what it was told).
/// Empty when nothing is pending, when `cwd` is in no place of a project, or on
/// any failure.
///
/// Two sources, read once each: the lanes routed here that finished without
/// reporting ([`Reader::pending_for`]), and this place's unread mail in the
/// message log ([`mail_notices`]) — a lane that DID report has said so there,
/// and before this nothing told a Claude so until it called `messages`.
pub fn hook_output(cwd: &Path, session: &str, all: bool, marker_dir: Option<&Path>) -> String {
    let Ok(project) = Project::discover(cwd) else { return String::new() };
    let reader = Reader::new(&project);
    let Some(me) = reader.place_at(cwd).map(|r| r.slug.clone()) else { return String::new() };
    let pending = reader.pending_for(&me);
    let dir = messages::dir(Path::new(&project.git_common));
    let unread = messages::unread(&dir, &me, None, messages::now_ms());
    let now = crate::sysclock::now_epoch();
    let mut items: Vec<Notice> = pending.iter().map(|f| Notice::Line(f.id(), f.line(now))).collect();
    items.extend(mail_notices(&me, &unread));
    say(items, session, all, marker_dir)
}

/// One thing the hook may say, and the ids its marker remembers it by.
#[derive(Clone, Debug, PartialEq)]
pub enum Notice {
    /// One line, said once by its id.
    Line(String, String),
    /// Unread messages for `to`, as `(id, from)`: said together in ONE line
    /// that carries their count and senders and never a word of their text
    /// ([`mail_line`]), each remembered as [`mail_id`], so a message is
    /// counted once per Claude session and a later one makes a new line.
    Mail { to: String, msgs: Vec<(String, String)> },
}

/// What the marker remembers a message by.
pub fn mail_id(id: &str) -> String {
    format!("msg:{id}")
}

/// `me`'s unread mail as notices: an auto-clean report in its own words
/// (`autoclean::notice`: the engine wrote it, no agent did), and every other
/// message in one [`Notice::Mail`]. Nothing is marked read: `messages` alone
/// does that, and the message stays where `messages` and `wait` find it.
pub fn mail_notices(me: &str, unread: &[messages::Message]) -> Vec<Notice> {
    let mut out: Vec<Notice> = Vec::new();
    let mut rest: Vec<(String, String)> = Vec::new();
    for m in unread {
        match crate::autoclean::notice(m) {
            Some((id, line)) => out.push(Notice::Line(id, line)),
            None => rest.push((m.id.clone(), m.from.clone())),
        }
    }
    if !rest.is_empty() {
        out.push(Notice::Mail { to: me.to_string(), msgs: rest });
    }
    out
}

/// The mail line: `fresh` senders (one per new message, oldest first) of
/// `total` unread for `to`.
pub fn mail_line(to: &str, fresh: &[String], total: usize) -> String {
    let n = fresh.len();
    let what = if n == 1 { "1 new message".to_string() } else { format!("{n} new messages") };
    let all = if total > n { format!(" ({total} unread in all)") } else { String::new() };
    let them = if n == 1 && total <= 1 { "it" } else { "them" };
    format!(
        "[worktrees] {} has {what}{all}, from {}. Read {them} with the riverpup messages tool.",
        messages::shown_sender(to),
        messages::senders_named(fresh)
    )
}

/// The marker half of [`hook_output`], apart so it is testable.
pub fn notices(pending: Vec<Finish>, session: &str, all: bool, marker_dir: Option<&Path>, now: i64) -> String {
    say(pending.iter().map(|f| Notice::Line(f.id(), f.line(now))).collect(), session, all, marker_dir)
}

/// The notices this session has not been told, one line each, then
/// remembered by id.
pub fn say(items: Vec<Notice>, session: &str, all: bool, marker_dir: Option<&Path>) -> String {
    let marker = marker_dir.and_then(|d| Marker::for_session(d, session));
    let said = if all { Vec::new() } else { marker.as_ref().map(Marker::seen).unwrap_or_default() };
    let mut ids: Vec<String> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    for n in items {
        match n {
            Notice::Line(id, line) => {
                if !said.contains(&id) {
                    ids.push(id);
                    lines.push(line);
                }
            }
            Notice::Mail { to, msgs } => {
                let total = msgs.len();
                let fresh: Vec<&(String, String)> = msgs.iter().filter(|(id, _)| !said.contains(&mail_id(id))).collect();
                if !fresh.is_empty() {
                    ids.extend(fresh.iter().map(|(id, _)| mail_id(id)));
                    lines.push(mail_line(&to, &fresh.iter().map(|(_, from)| from.clone()).collect::<Vec<_>>(), total));
                }
            }
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    if let Some(m) = &marker {
        m.add(&ids);
    }
    let mut out = String::new();
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `worktrees agent-hook lane-notice <prompt|session>`: Claude's stdin JSON in,
/// the notices on stdout, 0 whatever happens.
pub fn cmd_lane_notice(args: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    let _ = std::panic::catch_unwind(|| {
        let mut input = Vec::new();
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(std::io::stdin(), 256 * 1024), &mut input);
        let v: serde_json::Value = serde_json::from_slice(&input).unwrap_or_default();
        let session = v.get("session_id").and_then(|s| s.as_str()).unwrap_or_default();
        let source = v.get("source").and_then(|s| s.as_str()).unwrap_or_default();
        let cwd = std::env::var("CLAUDE_PROJECT_DIR").ok().filter(|d| d.starts_with('/')).or_else(|| v.get("cwd").and_then(|c| c.as_str()).map(str::to_string));
        let Some(cwd) = cwd else { return };
        let all = args.first().map(String::as_str) == Some("session") && matches!(source, "compact" | "clear");
        let out = hook_output(Path::new(&cwd), session, all, Marker::dir().as_deref());
        if !out.is_empty() {
            use std::io::Write;
            let _ = std::io::stdout().write_all(out.as_bytes());
        }
    });
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_800_000_000;

    fn facts() -> Facts {
        Facts {
            briefed: true,
            brief_at: Some(NOW - 3600),
            state: State::Idle,
            turn: Some(Turn { started: Some(NOW - 600), ended: NOW - 60, sent: false }),
            reports: vec![],
            now: NOW,
        }
    }

    #[test]
    fn an_idle_briefed_lane_with_no_report_has_an_unreported_finish() {
        assert_eq!(unreported(&facts()), Some(NOW - 60));
        // A lane whose session ended is a finish too.
        assert_eq!(unreported(&Facts { state: State::None, ..facts() }), Some(NOW - 60));
    }

    #[test]
    fn a_lane_still_working_or_not_a_lane_is_no_finish() {
        for state in [State::Busy, State::Waiting, State::Unknown] {
            assert_eq!(unreported(&Facts { state, ..facts() }), None, "{state:?}");
        }
        assert_eq!(unreported(&Facts { briefed: false, ..facts() }), None, "no brief: a place the person works in");
        assert_eq!(unreported(&Facts { turn: None, ..facts() }), None, "never ran");
    }

    #[test]
    fn a_report_since_the_turn_began_settles_it_and_an_older_one_does_not() {
        let f = facts();
        assert_eq!(unreported(&Facts { reports: vec![NOW - 300], ..f.clone() }), None, "reported mid-turn");
        assert_eq!(unreported(&Facts { reports: vec![NOW - 30], ..f.clone() }), None, "reported after it ended");
        assert_eq!(unreported(&Facts { reports: vec![NOW - 900], ..f.clone() }), Some(NOW - 60), "a report from the turn before is not this one's");
    }

    #[test]
    fn a_send_message_in_the_turn_counts_as_a_report() {
        let f = facts();
        let turn = Turn { sent: true, ..f.turn.clone().unwrap() };
        assert_eq!(unreported(&Facts { turn: Some(turn), ..f }), None);
    }

    #[test]
    fn a_tail_that_cannot_say_when_the_turn_began_falls_back_to_the_brief() {
        let turn = Some(Turn { started: None, ended: NOW - 60, sent: false });
        let f = Facts { turn, ..facts() };
        assert_eq!(unreported(&Facts { reports: vec![NOW - 7200], ..f.clone() }), Some(NOW - 60), "before the brief");
        assert_eq!(unreported(&Facts { reports: vec![NOW - 1800], ..f }), None, "after the brief");
    }

    #[test]
    fn a_turn_from_before_the_brief_or_a_day_old_is_not_news() {
        let before = Turn { started: Some(NOW - 9000), ended: NOW - 8000, sent: false };
        assert_eq!(unreported(&Facts { turn: Some(before), ..facts() }), None);
        let old = Turn { started: Some(NOW - 200_000), ended: NOW - MAX_AGE_SECS - 1, sent: false };
        assert_eq!(unreported(&Facts { brief_at: None, turn: Some(old), ..facts() }), None);
    }

    fn entry(kind: &str, at: &str, extra: serde_json::Value) -> String {
        let mut v = serde_json::json!({ "type": kind, "timestamp": at });
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        v.to_string()
    }

    #[test]
    fn the_last_turn_is_dated_by_the_content_and_begins_at_a_real_prompt() {
        let lines = vec![
            entry("user", "2026-12-02T15:00:00.000Z", serde_json::json!({"message": {"content": "Read .planning/brief.md and begin."}})),
            entry("assistant", "2026-12-02T15:10:00.000Z", serde_json::json!({"message": {"content": [{"type": "text", "text": "ok"}]}})),
            // A tool result and a meta reminder are "user" entries that begin nothing.
            entry("user", "2026-12-02T15:20:00.000Z", serde_json::json!({"message": {"content": [{"type": "tool_result", "content": "x"}]}})),
            entry("user", "2026-12-02T15:25:00.000Z", serde_json::json!({"isMeta": true, "message": {"content": "<system-reminder>…</system-reminder>"}})),
            entry("assistant", "2026-12-02T15:49:00.000Z", serde_json::json!({"message": {"content": [{"type": "text", "text": "done"}]}})),
            "{not json".into(),
        ];
        let t = last_turn(&lines).unwrap();
        let at = |s: &str| crate::sysclock::parse_iso8601(s).unwrap();
        assert_eq!(t.started, Some(at("2026-12-02T15:00:00.000Z")));
        assert_eq!(t.ended, at("2026-12-02T15:49:00.000Z"));
        assert!(!t.sent);
        assert_eq!(last_turn(&[]), None);
    }

    #[test]
    fn a_send_message_counts_only_in_the_turn_it_was_sent_in() {
        let send = |at: &str| entry("assistant", at, serde_json::json!({"message": {"content": [{"type": "tool_use", "name": "SendMessage", "input": {"to": "x"}}]}}));
        let prompt = |at: &str| entry("user", at, serde_json::json!({"message": {"content": "go on"}}));
        let reply = |at: &str| entry("assistant", at, serde_json::json!({"message": {"content": [{"type": "text", "text": "…"}]}}));
        let sent = last_turn(&[prompt("2026-12-02T15:00:00Z"), send("2026-12-02T15:05:00Z"), reply("2026-12-02T15:06:00Z")]).unwrap();
        assert!(sent.sent);
        let later = last_turn(&[prompt("2026-12-02T15:00:00Z"), send("2026-12-02T15:05:00Z"), prompt("2026-12-02T16:00:00Z"), reply("2026-12-02T16:30:00Z")]).unwrap();
        assert!(!later.sent, "the message belonged to the turn before");
    }

    fn finish(lane: &str, at: i64) -> Finish {
        Finish { lane: lane.into(), finished: at, ended: false, ahead: 1, commits: vec!["b0342698".into()], reports_to: "(main)".into(), failed: None, never_started: false, provider: "codex" }
    }

    #[test]
    fn a_lane_that_stopped_on_an_error_says_so_in_codexs_words() {
        let why = "Codex stopped with an error: The 'astra' model is not supported when using Codex with a ChatGPT account.";
        let never = Finish { failed: Some(why.into()), never_started: true, ahead: 0, commits: vec![], ..finish("lane-x", NOW - 120) };
        assert_eq!(
            never.line(NOW),
            "Worker lane-x did not start 2m ago (no commits): Codex stopped with an error: The 'astra' model is not supported when using Codex with a ChatGPT account. Check it: place_status lane-x, then reopen it on another model or message it."
        );
        let later = Finish { failed: Some(why.into()), ..finish("lane-y", NOW - 60) }.line(NOW);
        assert!(later.starts_with("Worker lane-y stopped on an error 60s ago (1 commit ahead: b0342698): Codex stopped"), "{later}");
        let mark = serde_json::to_value(Mark::from(&never)).unwrap();
        assert_eq!((mark["failed"].as_str(), mark["never_started"].as_bool()), (Some(why), Some(true)));
        let plain = serde_json::to_value(Mark::from(&finish("z", NOW))).unwrap();
        assert!(plain.get("failed").is_none() && plain.get("never_started").is_none(), "{plain}");
    }

    #[test]
    fn the_notice_names_the_lane_the_age_and_the_work() {
        let l = finish("docs-readme-chat-refresh", NOW - 600).line(NOW);
        assert_eq!(
            l,
            "Worker docs-readme-chat-refresh went idle 10m ago (1 commit ahead: b0342698) and has not reported. Check it: place_status docs-readme-chat-refresh, then read its terminal or message it."
        );
        let gone = Finish { ended: true, ahead: 0, commits: vec![], ..finish("x", NOW - 7300) }.line(NOW);
        assert!(gone.starts_with("Worker x's session ended 2h ago (no commits) and has not reported."), "{gone}");
    }

    #[test]
    fn each_finish_is_announced_once_per_session_and_a_new_turn_is_a_new_finish() {
        let dir = std::env::temp_dir().join(format!("wt-lanefinish-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let one = vec![finish("a", NOW - 60)];
        let first = notices(one.clone(), "sess-1", false, Some(&dir), NOW);
        assert!(first.contains("Worker a went idle"), "{first}");
        assert_eq!(notices(one.clone(), "sess-1", false, Some(&dir), NOW), "", "said once");
        assert!(notices(one.clone(), "sess-2", false, Some(&dir), NOW).contains("Worker a"), "another session has not heard");
        let next = vec![finish("a", NOW - 60), finish("a", NOW + 500), finish("b", NOW)];
        let out = notices(next.clone(), "sess-1", false, Some(&dir), NOW + 600);
        assert_eq!(out.lines().count(), 2, "{out}");
        assert!(out.contains("Worker b"), "{out}");
        // A compacted context lost what it was told: `all` says it again.
        assert_eq!(notices(next, "sess-1", true, Some(&dir), NOW + 600).lines().count(), 3);
        // The marker is 0600, in a 0700 folder.
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir.join("sess-1.json")), 0o600);
        assert_eq!(mode(&dir), 0o700);
        // An unsafe session id is no session: nothing is remembered, nothing breaks.
        assert!(notices(one.clone(), "../evil", false, Some(&dir), NOW).contains("Worker a"));
        assert!(notices(one, "../evil", false, Some(&dir), NOW).contains("Worker a"), "no marker for it");
        assert!(!dir.join("../evil.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn msg(id: &str, from: &str, text: &str) -> messages::Message {
        messages::Message { id: id.into(), from: from.into(), to: "(main)".into(), text: text.into(), created: NOW, reply_to: None, via: None, routed: None }
    }

    /// A lane that reported is no unreported finish, and until this nothing
    /// told (main)'s Claude of the report before it called `messages`. The
    /// note says the count and the senders, once per message per session, and
    /// never a word of a message.
    #[test]
    fn unread_mail_is_named_once_per_session_by_count_and_senders_only() {
        let dir = std::env::temp_dir().join(format!("wt-lanefinish-mail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let one = vec![msg("1", "feat-codex", "SECRET-WORDS: done, tests green")];
        let say_now = |unread: &[messages::Message], sess: &str, all: bool| say(mail_notices("(main)", unread), sess, all, Some(&dir));
        let first = say_now(&one, "s1", false);
        assert_eq!(first, "[worktrees] (main) has 1 new message, from feat-codex. Read it with the riverpup messages tool.\n");
        assert!(!first.contains("SECRET"), "{first}");
        assert_eq!(say_now(&one, "s1", false), "", "said once");
        assert!(say_now(&one, "s2", false).contains("from feat-codex"), "another session has not heard");
        // A second report: a new line, counting only what is new.
        let two = vec![msg("1", "feat-codex", "SECRET"), msg("2", "alpha:lane", "SECRET"), msg("3", "x\ny", "SECRET")];
        let next = say_now(&two, "s1", false);
        assert_eq!(next, "[worktrees] (main) has 2 new messages (3 unread in all), from alpha:lane, a lane. Read them with the riverpup messages tool.\n");
        assert_eq!(say_now(&two, "s1", false), "");
        // A compacted context is told again, every unread message.
        assert!(say_now(&two, "s1", true).starts_with("[worktrees] (main) has 3 new messages, from feat-codex, alpha:lane, a lane."));
        // Read in `messages`: nothing left to say, and nothing was acked here.
        assert_eq!(say_now(&[], "s3", false), "");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Auto-clean's report is the engine's own words and is said whole, on
    /// its own line; every other sender is only counted.
    #[test]
    fn an_auto_clean_report_keeps_its_line_beside_the_mail_count() {
        let unread = vec![msg("1", crate::autoclean::SENDER, "Auto-clean (beta) cleaned up lane x."), msg("2", "feat-y", "SECRET")];
        let n = mail_notices("(main)", &unread);
        assert_eq!(n.len(), 2, "{n:?}");
        assert!(matches!(&n[0], Notice::Line(id, l) if id == "clean:1" && l.contains("cleaned up lane x")));
        assert_eq!(n[1], Notice::Mail { to: "(main)".into(), msgs: vec![("2".into(), "feat-y".into())] });
        assert!(mail_notices("(main)", &[]).is_empty());
        let out = say(n, "s", false, None);
        assert_eq!(out.lines().count(), 2, "{out}");
        assert!(!out.contains("SECRET"), "{out}");
    }

    #[test]
    fn nothing_pending_prints_nothing() {
        assert_eq!(notices(vec![], "s", false, None, NOW), "");
    }

    #[test]
    fn the_cache_announces_a_changed_set_once_and_marks_by_lane() {
        let mut c = Cache::default();
        assert!(!c.moved(), "nothing yet is no change");
        c.finishes = vec![finish("a", NOW - 60)];
        assert!(c.moved());
        assert!(!c.moved(), "said once");
        let m = c.mark("a").unwrap();
        assert_eq!((m.ended, m.ahead, m.reports_to.as_str()), (false, 1, "(main)"));
        assert!(c.mark("b").is_none());
        c.finishes = vec![finish("a", NOW - 60), finish("b", NOW - 30)];
        assert!(c.moved(), "a second lane is a change");
        c.finishes.clear();
        assert!(c.moved(), "a report that empties the set is a change too");
        assert!(!c.moved());
    }
}
