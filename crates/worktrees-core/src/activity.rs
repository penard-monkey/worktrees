//! What the agent in a place is doing RIGHT NOW — busy, waiting on someone, idle
//! or not there — for both providers, derived ONCE.
//!
//! Two readers need the same answer: the app's nav dots (a 3s tick over every
//! live session) and the MCP server's `place_status` / `wait` (one place, on
//! demand). They used to be two derivations — Codex's lived only in the app —
//! so an orchestrator asking "is that Codex done?" could not be told what the
//! dot showed. Everything that DECIDES a state lives here; the app keeps its
//! scheduling (which sessions it watches, when it samples, how it stamps an
//! afterglow) and calls down.
//!
//! - **Claude** comes from its probe file (`agent::effective_state`): `busy` and
//!   `waiting` are what they say; `idle`, `shell` and a parked-away `delegated`
//!   busy are all idle for this purpose. Before the probe exists, a recognised
//!   startup modal on the pane supplies waiting.
//! - **Codex** writes no status file. Its rollout brackets every turn
//!   (`codex::rollout_turn`), and a mid-turn session parked on an approval or a
//!   plan-mode question looks exactly like a running command there — so for a
//!   mid-turn or turn-less session, the pane is captured and read with
//!   `codex::waiting_on_screen`. A pane back at a shell means codex exited,
//!   whatever the rollout's last line says.
//!
//! Cost on the app's 3s poll: `codex_tail` re-reads a rollout's
//! 256K tail only once the file has GROWN (the cache moved here with it), plus
//! a backward scan of just the bytes that growth added, and
//! `codex_panes` is one chained `tmux` call for however many sessions are
//! mid-turn or turn-less, and none for completed idle lanes.

use std::collections::HashMap;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use crate::codex::{self, Turn};
use crate::{codexdrive, codexlane};
use crate::{agent, tmux, Project};

/// How much of a rollout's end is read per growth for its MODEL. Matches the
/// app's transcript tail. The turn boundary is NOT read from this window — a
/// long turn outgrows it (`codex_tail`).
pub const ROLLOUT_TAIL_BYTES: u64 = 256 * 1024;

/// The state of the agent in one place.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Mid-turn and getting on with it.
    Busy,
    /// Stopped on a person: an approval, a question, or startup trust.
    Waiting,
    /// Running, between turns.
    Idle,
    /// No agent running in the place.
    None,
    /// Something other than a shell runs in the place's own session and no
    /// harness reports on it — a program typed into the pane by hand, or an
    /// agent that has not started reporting yet. Not `none`: "nobody is
    /// working there" would be a guess, and `wait until: idle` must not
    /// answer on it (`Activity::reason` says why).
    Unknown,
}

impl State {
    fn rank(self) -> u8 {
        match self {
            State::Busy => 0,
            State::Waiting => 1,
            State::Idle => 2,
            // Something running beats nothing running; any harness's own
            // reading beats a program nobody reports on.
            State::Unknown => 3,
            State::None => 4,
        }
    }
}

/// One place's activity, the same shape for both providers.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Activity {
    /// `claude`, `codex`, or null when nothing runs there.
    pub provider: Option<&'static str>,
    pub state: State,
    /// When the last turn FINISHED (epoch seconds), when the provider says.
    /// Codex dates it from its own `task_complete`; Claude's probe does not
    /// date turns, so it is null there.
    pub last_done: Option<i64>,
    /// The session it runs in — for Claude the `--name` other Claude sessions
    /// address with `SendMessage`, for Codex the tmux session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Why the state is what it is, when the state alone would mislead —
    /// unknown programs and recognised waiting modals carry one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Activity {
    pub fn none() -> Activity {
        Activity { provider: None, state: State::None, last_done: None, session: None, reason: None }
    }

    /// `program` runs in `session` and no harness reports on it.
    pub fn unknown(session: &str, program: &str) -> Activity {
        Activity {
            provider: None,
            state: State::Unknown,
            last_done: None,
            session: Some(session.to_string()),
            reason: Some(format!(
                "a program this lane did not launch is running in {session} ({program}), and no agent \
                 reports on it — it was typed into the pane, or an agent there has not started reporting. \
                 Ask the user; never type into it."
            )),
        }
    }
}

/// Claude's probe state, as an activity state. `delegated` (a parked-away
/// busy), `idle`, `shell` and anything newer claude writes are all idle here —
/// the rule the nav dot has always used.
pub fn claude_state(effective: &str) -> State {
    match effective {
        "busy" => State::Busy,
        "waiting" => State::Waiting,
        _ => State::Idle,
    }
}

/// What a mid-turn codex pane shows, per one capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodexPane {
    /// The pane is back at a bare shell: codex exited or was killed.
    Gone,
    /// Codex is running and not asking anything.
    Running,
    /// Codex is sitting on an approval or a question (`waiting_on_screen`).
    Waiting,
}

/// A RUNNING codex session's state from its rollout's newest turn boundary and,
/// when that says mid-turn or there is no turn yet (`codex_needs_pane`), what
/// its pane showed. Returns the state and the completion stamp (a finished
/// turn only).
///
/// A mid-turn session with no pane answer (a tmux failure, a chain cut short)
/// reads busy: the rollout says busy, and busy is the quiet failure. A rollout
/// with no boundary at all, or none at all, is a fresh session: idle, unless
/// its pane is on a modal — the folder-trust prompt comes before any rollout,
/// and three lanes sat on it all night reading idle (2026-10-23).
pub fn codex_state(turn: Option<&Turn>, pane: Option<CodexPane>) -> (State, Option<i64>) {
    match pane {
        Some(CodexPane::Waiting) => return (State::Waiting, None),
        Some(CodexPane::Gone) => return (State::None, None),
        _ => {}
    }
    match turn {
        Some(Turn::Busy) => (State::Busy, None),
        Some(Turn::Done { at, .. }) => (State::Idle, *at),
        // A failed turn is not finished work: no completion stamp, so no
        // "went idle" notice. `codex_failure` says why it is idle.
        Some(Turn::Aborted | Turn::Failed { .. }) | None => (State::Idle, None),
    }
}

/// How a just-launched Codex lane's first turn went, within the wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartOutcome {
    /// The turn is running or finished: it started.
    Started,
    /// The turn ended in an error: Codex's own words.
    Failed(String),
    /// worktrees' lane helper did not start Codex (`codexlane::refused`):
    /// its words, which end on what to do.
    Refused(String),
    /// Nothing said either way in time. Not a failure: Codex may be slow.
    Unknown,
}

/// Poll `turn` (the lane's newest turn since the launch) and `refused` (the
/// lane helper's refusal, before any turn can exist) every `step_ms` for up to
/// `total_ms`. Pure over its clock and sleep, so a test drives it with a
/// script. A refusal landed 1.7 s after launch in the 2026-12-06 measurement.
pub fn wait_for_start(
    total_ms: u64,
    step_ms: u64,
    mut turn: impl FnMut() -> Option<Turn>,
    mut refused: impl FnMut() -> Option<String>,
    mut sleep: impl FnMut(u64),
) -> StartOutcome {
    let mut waited = 0;
    loop {
        if let Some(why) = refused() {
            return StartOutcome::Refused(why);
        }
        match turn() {
            Some(Turn::Failed { message, .. }) => return StartOutcome::Failed(message),
            Some(Turn::Busy | Turn::Done { .. }) => return StartOutcome::Started,
            Some(Turn::Aborted) | None => {}
        }
        if waited >= total_ms {
            return StartOutcome::Unknown;
        }
        sleep(step_ms);
        waited += step_ms;
    }
}

/// The wait a launch gives Codex to start (`RIVERPUP_LAUNCH_WAIT_MS` overrides;
/// 0 turns it off, which the bats suite does: its agents are fakes).
pub fn launch_wait_ms() -> u64 {
    crate::envname::var("RIVERPUP_LAUNCH_WAIT_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(6000)
}

/// Watch a Codex lane just launched in `path` (at `since_ms`, epoch
/// milliseconds) in tmux session `session` for its first turn, or its
/// helper's refusal.
pub fn codex_start_outcome(path: &str, since_ms: i64, session: &str) -> StartOutcome {
    let since = since_ms / 1000;
    let total = launch_wait_ms();
    if total == 0 {
        return StartOutcome::Unknown;
    }
    wait_for_start(
        total,
        300,
        || {
            let r = codex::latest_rollout(path)?;
            let m = std::fs::metadata(&r).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
            (m >= since - 1).then(|| codex_tail(&r).1).flatten()
        },
        || crate::codexlane::refused(session, since_ms),
        |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
    )
}

/// What to say about a lane whose newest turn failed: Codex's own words, so an
/// idle lane that never ran is not mistaken for one that finished.
pub fn codex_failure(turn: Option<&Turn>) -> Option<String> {
    match turn {
        Some(Turn::Failed { message, .. }) => Some(format!("failed: Codex stopped with an error: {message}")),
        _ => None,
    }
}

/// Whether a codex session's pane is worth a capture: mid-turn (an approval or
/// a question looks like a running command on disk) or turn-less (the trust
/// prompt is on disk nowhere). A lane idle after a turn costs none.
pub fn codex_needs_pane(turn: Option<&Turn>) -> bool {
    matches!(turn, None | Some(Turn::Busy))
}

/// The most of a prompt's words `place_status` repeats; `agent_prompt` has
/// the whole modal.
const REASON_CHARS: usize = 240;

/// Why a lane is `waiting`, from the same reader the agent rows answer with
/// (`prompt::asking`, `prompt::read` and Claude's resume picker): `waiting: `
/// and what the prompt says, cut short.
pub fn waiting_reason(provider: &str, screen: &str) -> Option<String> {
    let said = crate::prompt::asking(provider, screen)?;
    let cut = match said.char_indices().nth(REASON_CHARS) {
        Some((i, _)) => format!("{}…", said[..i].trim_end()),
        None => said,
    };
    Some(format!("waiting: {cut}"))
}

/// A Claude with no probe yet can already be asking for folder trust, which
/// comes before Claude writes one. Only a recognised modal is evidence: a
/// shell or an unknown screen is not a waiting agent.
pub fn startup_activity(provider: &'static str, session: &str, command: &str, screen: &str) -> Option<Activity> {
    if tmux::is_shell_command(command) {
        return None;
    }
    Some(Activity {
        provider: Some(provider),
        state: State::Waiting,
        last_done: None,
        session: Some(session.into()),
        reason: Some(waiting_reason(provider, screen)?),
    })
}

/// A pane target's (`=session:` or a `%id`) current command and screen, in
/// ONE `tmux` call. `None` when tmux could not answer. The poll batches its
/// captures instead (`capture_chain`).
pub fn capture_target(target: &str) -> Option<(String, String)> {
    let out = tmux::tmux(&[
        "display-message", "-p", "-t", target, "#{pane_current_command}", ";", "capture-pane", "-p", "-t", target,
    ])
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (cmd, screen) = text.split_once('\n').unwrap_or((&text, ""));
    Some((cmd.trim().to_string(), screen.to_string()))
}

/// `capture_target` for a session's active pane.
pub fn capture_one(session: &str) -> Option<(String, String)> {
    capture_target(&format!("={session}:"))
}

/// Claude's reading for `path`, with the pane read only when the probe
/// cannot answer alone: there is no probe yet (the trust prompt comes first),
/// or it says `waiting` and the reason is on the screen.
pub fn claude_with_pane(
    probes: &[agent::ClaudeProbe],
    path: &str,
    session: &str,
    capture: impl FnOnce() -> Option<(String, String)>,
) -> Option<Activity> {
    let reading = claude_activity(probes, path);
    if reading.as_ref().is_some_and(|a| a.state != State::Waiting) {
        return reading;
    }
    let Some((cmd, screen)) = capture() else {
        return reading;
    };
    match reading {
        // The probe's own `waiting`, given the words on the screen.
        Some(a) => Some(Activity { reason: waiting_reason("claude", &screen), ..a }),
        None => startup_activity("claude", session, &cmd, &screen),
    }
}

/// Read the tail of a file as whole lines (the first, possibly-truncated line is
/// dropped). Decoded LOSSILY: a byte offset lands mid-character whenever the
/// boundary falls inside a multi-byte char, and a strict decode would throw the
/// whole tail away — silently, and stickily, since the boundary only moves as
/// the file grows. A file that cannot be OPENED is an empty tail (the normal
/// state for a session that has not written yet); `Err` says what failed after
/// that, for a caller that logs.
pub fn tail_lines_checked(path: &Path, max_bytes: u64) -> Result<Vec<String>, String> {
    let Ok(mut f) = std::fs::File::open(path) else {
        return Ok(Vec::new());
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let partial = len > max_bytes;
    if partial && f.seek(std::io::SeekFrom::Start(len - max_bytes)).is_err() {
        return Err(format!("tail seek failed: {}", path.display()));
    }
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).map_err(|e| format!("tail read failed ({e}): {}", path.display()))?;
    let text = String::from_utf8_lossy(&buf);
    let mut lines = text.lines().map(|s| s.to_string()).collect::<Vec<_>>();
    if partial && !lines.is_empty() {
        lines.remove(0);
    }
    Ok(lines)
}

/// Last answer per codex rollout: its length when read, the model it named and
/// where its newest turn stands. One cache serves both, so a streaming turn
/// costs one tail read and one short backward scan per growth, not per question.
type TailCache = HashMap<PathBuf, (u64, Option<String>, Option<Turn>)>;
static CODEX_TAIL: Mutex<Option<TailCache>> = Mutex::new(None);

/// `path`'s (model, turn), re-read only once the file has GROWN.
///
/// The model is the tail's newest, else the last answer: nothing changed
/// because one enormous tool result filled the tail. The turn is the newest
/// boundary in the WHOLE file, which a tail cannot promise — a long turn's
/// output scrolls its `task_started` out of any fixed window. So the bytes
/// since the last read are scanned back to the last read's length
/// (`rollout_turn_since`), and only when they hold no boundary does the cached
/// turn stand — it was the newest up to exactly there. A file that SHRANK was
/// replaced, and is scanned from scratch. A failed scan caches nothing, so the
/// next poll retries the same bytes instead of skipping them.
pub fn codex_tail(path: &Path) -> (Option<String>, Option<Turn>) {
    let Ok(len) = std::fs::metadata(path).map(|m| m.len()) else {
        return (None, None);
    };
    let mut guard = CODEX_TAIL.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    let prev = cache.get(path).cloned();
    if let Some((l, m, t)) = &prev {
        if *l == len {
            return (m.clone(), t.clone());
        }
    }
    let lines = tail_lines_checked(path, ROLLOUT_TAIL_BYTES).unwrap_or_default();
    let m = codex::rollout_model(&lines).or(prev.as_ref().and_then(|p| p.1.clone()));
    let (floor, pt) = match prev {
        Some((l, _, t)) if l < len => (l, t),
        _ => (0, None),
    };
    let Ok(found) = codex::rollout_turn_since(path, len, floor) else {
        return (m, pt);
    };
    let t = found.or(pt);
    cache.insert(path.to_path_buf(), (len, m.clone(), t.clone()));
    (m, t)
}

/// Capture the panes in `targets` (key, tmux session) in ONE `tmux` call:
/// each pane's current command, then its screen — (key, command, screen) per
/// pane that answered. `sessions` is the live session list (newline-separated);
/// targets missing from it are dropped first, because a dead target aborts the
/// rest of the chain. A marker precedes each pane so a chain that dies part-way
/// still attributes what it did print. `=name:` is the session's current window
/// and active pane. Harness-neutral: codex and pi each read the screens their
/// own way (`codex_panes`, `pi::pi_panes`).
pub fn capture_chain(sessions: &str, targets: &[(String, String)]) -> Vec<(String, String, String)> {
    let live: Vec<&str> = sessions.lines().filter(|l| !l.is_empty()).collect();
    let targets: Vec<(&String, String)> = targets
        .iter()
        .filter(|(_, s)| live.contains(&s.as_str()))
        .map(|(cwd, s)| (cwd, format!("={s}:")))
        .collect();
    if targets.is_empty() {
        return Vec::new();
    }
    let marks: Vec<String> = (0..targets.len()).map(|i| format!("@@ {i} @@")).collect();
    let mut args: Vec<&str> = Vec::with_capacity(targets.len() * 15);
    for (i, (_, target)) in targets.iter().enumerate() {
        if i > 0 {
            args.push(";");
        }
        args.extend(["display-message", "-p", &marks[i], ";"]);
        args.extend(["display-message", "-p", "-t", target, "#{pane_current_command}", ";"]);
        args.extend(["capture-pane", "-p", "-t", target]);
    }
    let Ok(out) = tmux::tmux(&args) else {
        return Vec::new();
    };
    let cwds: Vec<&str> = targets.iter().map(|(c, _)| c.as_str()).collect();
    chain_blocks_in(&String::from_utf8_lossy(&out.stdout), &cwds)
}

/// Parse `capture_chain`'s output: per target `i`, the line `@@ i @@`, then
/// the pane's current command, then its screen up to the next marker. A target
/// with no marker in the output (the chain died before it) is left out — no
/// answer, which each harness's state function reads its own way.
pub fn chain_blocks_in(text: &str, cwds: &[&str]) -> Vec<(String, String, String)> {
    let marks: Vec<String> = (0..cwds.len()).map(|i| format!("@@ {i} @@")).collect();
    let mut blocks = Vec::new();
    for (i, cwd) in cwds.iter().enumerate() {
        let Some(rest) = text.split(&format!("{}\n", marks[i])).nth(1) else { continue };
        // The next marker ends this pane's block (the last one runs to EOF).
        let block = match marks.get(i + 1).and_then(|m| rest.find(m.as_str())) {
            Some(end) => &rest[..end],
            None => rest,
        };
        let (cmd, screen) = block.split_once('\n').unwrap_or((block, ""));
        blocks.push((cwd.to_string(), cmd.trim().to_string(), screen.to_string()));
    }
    blocks
}

/// Capture the codex panes in `targets` (cwd, tmux session) in one `tmux` call
/// (`capture_chain`). `=name:` is codex unless the user split the window —
/// then the screen shows no codex footer and the place simply reads busy.
pub fn codex_panes(sessions: &str, targets: &[(String, String)]) -> Vec<(String, CodexPane)> {
    capture_chain(sessions, targets).into_iter().map(|(cwd, cmd, screen)| (cwd, codex_pane(&cmd, &screen))).collect()
}

/// `codex_panes`'s parse, for the tests: `chain_blocks_in`, read as codex.
/// A target the chain never reached is left out — no answer, which
/// `codex_state` reads as the rollout's busy.
pub fn codex_panes_in(text: &str, cwds: &[&str]) -> Vec<(String, CodexPane)> {
    chain_blocks_in(text, cwds).into_iter().map(|(cwd, cmd, screen)| (cwd, codex_pane(&cmd, &screen))).collect()
}

fn codex_pane(cmd: &str, screen: &str) -> CodexPane {
    if tmux::is_shell_command(cmd) {
        CodexPane::Gone
    } else if codex::waiting_on_screen(screen) {
        CodexPane::Waiting
    } else {
        CodexPane::Running
    }
}

/// The codex session name a place's managed Codex runs under: the `~agent~codex`
/// sidecar, or — for a session launched before sidecars — the canonical name
/// when that session is running codex. Answered from a pane snapshot.
pub fn codex_session_for(panes: &tmux::PaneList, canonical: &str) -> String {
    crate::provider::CODEX.session_name(canonical, panes.canonical_provider(canonical).id, false)
}

/// The pi session name for a place, by the same rule: its `~agent~pi`
/// sidecar, or the canonical session when pi is what runs there (a pi typed
/// into the place's own pane — `PaneList::canonical_provider` names it from
/// the tty's foreground leader, since tmux only sees `node`).
pub fn pi_session_for(panes: &tmux::PaneList, canonical: &str) -> String {
    crate::provider::PI.session_name(canonical, panes.canonical_provider(canonical).id, false)
}

/// The Codex half of `place_activity`, for one place: `None` unless the place's
/// managed codex session is up AND running something other than a shell (the
/// pane is `codex …; exec "$SHELL"`, so it outlives codex).
pub fn codex_activity(panes: &tmux::PaneList, canonical: &str, path: &str) -> Option<Activity> {
    let name = codex_session_for(panes, canonical);
    if !panes.session_runs_program(&name) {
        return None;
    }
    let turn = codex::latest_rollout(path).and_then(|r| codex_tail(&r).1);
    // A lane on its own app-server is read through it: the protocol's status,
    // not the rollout's last line or the screen's footer, and its pane is not
    // captured. The rollout still dates the last turn and words a failure.
    let lane = codexlane::mode(&name);
    if let Some(codexlane::Mode::AppServer { .. }) = lane {
        if let Some(i) = crate::codexdrive::info(&name) {
            let last_done = codex_state(turn.as_ref(), None).1;
            let (state, reason) = match &i.status {
                codexdrive::Status::Idle => (State::Idle, codex_failure(turn.as_ref())),
                codexdrive::Status::Active { .. } => match i.status.waiting() {
                    Some(why) => (State::Waiting, Some(why.to_string())),
                    None => (State::Busy, None),
                },
                codexdrive::Status::SystemError => (State::Idle, codex_failure(turn.as_ref()).or_else(|| Some("failed: its last turn ended in an error".into()))),
                codexdrive::Status::Other(o) => (State::Unknown, Some(format!("its app-server reports a state this build does not know ({o})"))),
            };
            return Some(Activity { provider: Some("codex"), state, last_done, session: Some(name), reason });
        }
    }
    let capture = if codex_needs_pane(turn.as_ref()) {
        capture_chain(&name, &[(path.to_string(), name.clone())]).into_iter().next()
    } else {
        None
    };
    let pane = capture.as_ref().map(|(_, cmd, screen)| codex_pane(cmd, screen));
    let (state, last_done) = codex_state(turn.as_ref(), pane);
    let mut reason = capture
        .as_ref()
        .filter(|_| state == State::Waiting)
        .and_then(|(_, _, screen)| waiting_reason("codex", screen))
        .or_else(|| codex_failure(turn.as_ref()));
    // A lane with a server that did not answer above: read from the screen,
    // and said.
    if let Some(codexlane::Mode::AppServer { .. }) = lane {
        reason = reason.or_else(|| Some("its app-server did not answer; read from the screen".into()));
    }
    Some(Activity { provider: Some("codex"), state, last_done, session: Some(name), reason })
}

/// The Claude half: the most active claude session whose cwd is `path`.
pub fn claude_activity(probes: &[agent::ClaudeProbe], path: &str) -> Option<Activity> {
    let a = agent::agents_at(probes, path).into_iter().next()?;
    let session = a.name.clone().or_else(|| a.tmux.as_deref().and_then(agent::session_name).map(str::to_string));
    Some(Activity { provider: Some("claude"), state: claude_state(&a.state), last_done: None, session, reason: None })
}

/// The most active of any number of readings (one per harness, in registry
/// order); the EARLIER reading wins a tie — Claude first, since it is the one
/// with its own bus, so naming it is the more useful answer.
pub fn most_active(readings: impl IntoIterator<Item = Activity>) -> Activity {
    readings.into_iter().fold(None, |best: Option<Activity>, x| match best {
        Some(b) if b.state.rank() <= x.state.rank() => Some(b),
        _ => Some(x),
    })
    .unwrap_or_else(Activity::none)
}

/// The ONE answer for a place from its harness readings — `place_status`'s
/// `activity` and `wait`'s, never two derivations. The most active reading;
/// or, when no harness reports at all while the place's own session runs a
/// program, `unknown` rather than `none` — an orchestrator told "nobody is
/// working there" acts on it.
pub fn place_answer(readings: impl IntoIterator<Item = Activity>, panes: Option<&tmux::PaneList>, canonical: &str) -> Activity {
    let mut readings = readings.into_iter().peekable();
    if readings.peek().is_none() {
        if let Some(program) = panes.and_then(|p| p.program_in(canonical)) {
            return Activity::unknown(canonical, program);
        }
    }
    most_active(readings)
}

/// What the agent in one place is doing — the answer `place_status` and
/// `wait` give, and the same derivation the app's dots use.
pub fn place_activity(project: &Project, slug: &str, path: &str) -> Activity {
    let panes = tmux::PaneList::fetch();
    let probes = agent::live_probes_in(panes.as_ref());
    let scan = crate::harness::Scan { probes: &probes, panes: panes.as_ref() };
    let readings = crate::harness::place_activities(project, slug, path, &scan);
    let here = panes.as_ref().map(|p| project.place_panes(slug, p));
    place_answer(readings.into_iter().map(|(_, x)| x), here.as_deref(), &project.session_name(slug))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Codex's first-run folder-trust prompt (real 0.160.1 and 0.177.3
    /// captures) comes before any rollout: no turn, and still waiting on the
    /// user. 0.177.3 ends it on `enter continue · esc back · ⌃c quit`, which
    /// read as no prompt at all until it was listed. The lane's `--remote`
    /// terminal shows none (`lane-remote.txt`): its composer is not waiting.
    #[test]
    fn a_turnless_codex_trust_prompt_is_waiting() {
        for screen in [
            include_str!("../tests/fixtures/codex-trust/0.160.1/subdirectory.txt"),
            include_str!("../tests/fixtures/codex-trust/0.160.1/linked-worktree-80col.txt"),
            include_str!("../tests/fixtures/codex-trust/0.177.3/plain-linked-worktree.txt"),
            include_str!("../tests/fixtures/codex-trust/0.177.3/plain-no-commits.txt"),
            include_str!("../tests/fixtures/codex-trust/0.177.3/lane-remote-cd.txt"),
        ] {
            let pane = codex_pane("codex", screen);
            assert_eq!(pane, CodexPane::Waiting, "{screen}");
            assert_eq!(codex_state(None, Some(pane)), (State::Waiting, None));
        }
        assert_ne!(codex_pane("codex", include_str!("../tests/fixtures/codex-trust/0.177.3/lane-remote.txt")), CodexPane::Waiting);
        assert!(codex_needs_pane(None), "a turn-less session must be captured to be seen");
    }

    /// `place_status`'s reason: what the prompt says, cut short, and nothing
    /// for a screen that is no recognised prompt.
    #[test]
    fn a_waiting_reason_is_the_prompt_cut_short() {
        let r = waiting_reason("codex", include_str!("../tests/fixtures/codex-trust/0.160.1/subdirectory.txt")).unwrap();
        assert!(r.starts_with("waiting: Folder access /private/tmp/wt-trust-investigation/repo/subdir Note:"), "{r}");
        assert!(r.contains("Trusting will apply to the repository root: /private/tmp/wt-trust-investigation/repo"), "{r}");
        assert!(r.ends_with('…') && r.chars().count() <= "waiting: ".len() + REASON_CHARS + 1, "{r}");
        assert_eq!(waiting_reason("codex", "› Ask Codex anything\n  ? for shortcuts\n"), None);
    }

    /// Claude's pane is read only where its probe cannot answer: none yet
    /// (folder trust comes before it), or one that says `waiting`.
    #[test]
    fn claude_reads_its_pane_only_when_its_probe_cannot_answer() {
        let trust = include_str!("../tests/fixtures/claude-screen/2.1.309/trust.txt");
        let fresh = claude_with_pane(&[], "/p", "repo-p", || Some(("claude".into(), trust.into()))).unwrap();
        assert_eq!((fresh.state, fresh.session.as_deref()), (State::Waiting, Some("repo-p")));
        assert!(fresh.reason.as_deref().is_some_and(|r| r.contains("trust")), "{fresh:?}");
        assert_eq!(claude_with_pane(&[], "/p", "repo-p", || Some(("zsh".into(), trust.into()))), None, "a shell is no agent");
        let probe = |status: &str| -> agent::ClaudeProbe {
            serde_json::from_value(serde_json::json!({"pid": 1, "cwd": "/p", "status": status})).unwrap()
        };
        let idle = claude_with_pane(&[probe("idle")], "/p", "repo-p", || panic!("an idle probe answers alone")).unwrap();
        assert_eq!((idle.state, idle.reason), (State::Idle, None));
        let asked = claude_with_pane(&[probe("waiting")], "/p", "repo-p", || Some(("claude".into(), trust.into()))).unwrap();
        assert_eq!(asked.state, State::Waiting);
        assert!(asked.reason.is_some(), "the probe's waiting gains the screen's words");
    }

    #[test]
    fn a_codex_turn_maps_to_one_state_per_case() {
        let done = Turn::Done { at: Some(100), turn_id: None };
        assert_eq!(codex_state(Some(&Turn::Busy), None), (State::Busy, None), "no pane answer is busy");
        assert_eq!(codex_state(Some(&Turn::Busy), Some(CodexPane::Running)), (State::Busy, None));
        assert_eq!(codex_state(Some(&Turn::Busy), Some(CodexPane::Waiting)), (State::Waiting, None));
        assert_eq!(
            codex_state(Some(&Turn::Busy), Some(CodexPane::Gone)),
            (State::None, None),
            "a dead codex is not busy, whatever its rollout says"
        );
        assert_eq!(codex_state(Some(&done), None), (State::Idle, Some(100)));
        assert_eq!(codex_state(Some(&Turn::Aborted), None), (State::Idle, None), "an Esc is not finished work");
        // The launch's own wait (a clock-free script).
        let failed = Turn::Failed { at: Some(100), message: "The 'x' model is not supported".into(), kind: None };
        let mut script = vec![None, None, Some(failed.clone())].into_iter();
        let mut slept = 0;
        assert_eq!(wait_for_start(6000, 300, || script.next().flatten(), || None, |ms| slept += ms), StartOutcome::Failed("The 'x' model is not supported".into()));
        assert_eq!(slept, 600, "stops at the first answer");
        assert_eq!(wait_for_start(6000, 300, || Some(Turn::Busy), || None, |_| panic!("no wait once it runs")), StartOutcome::Started);
        let mut total = 0;
        assert_eq!(wait_for_start(900, 300, || None, || None, |ms| total += ms), StartOutcome::Unknown);
        assert_eq!(total, 900, "gives up at the bound and says nothing");
        // The lane helper's refusal comes before any turn, and is said.
        let mut helper = vec![None, Some("not started".to_string())].into_iter();
        let mut slept = 0;
        assert_eq!(wait_for_start(6000, 300, || None, || helper.next().flatten(), |ms| slept += ms), StartOutcome::Refused("not started".into()));
        assert_eq!(slept, 300, "stops at the refusal");
        assert_eq!(codex_state(Some(&failed), None), (State::Idle, None), "a failed turn has no completion stamp");
        assert!(codex_failure(Some(&failed)).unwrap().starts_with("failed: Codex stopped with an error: The 'x' model"));
        assert_eq!(codex_failure(Some(&done)), None);
        assert_eq!(codex_state(None, None), (State::Idle, None), "a fresh session is idle");
    }

    #[test]
    fn claude_states_map_the_way_the_dot_always_has() {
        assert_eq!(claude_state("busy"), State::Busy);
        assert_eq!(claude_state("waiting"), State::Waiting);
        for s in ["idle", "shell", "delegated", "something-new"] {
            assert_eq!(claude_state(s), State::Idle, "{s}");
        }
    }

    #[test]
    fn the_more_active_provider_answers() {
        let a = |p, s| Activity { provider: Some(p), state: s, last_done: None, session: None, reason: None };
        assert_eq!(most_active([a("claude", State::Idle), a("codex", State::Busy)]).provider, Some("codex"));
        assert_eq!(most_active([a("claude", State::Waiting), a("codex", State::Waiting)]).provider, Some("claude"));
        assert_eq!(most_active([a("codex", State::Idle)]).state, State::Idle);
        assert_eq!(most_active([]), Activity::none());
        // N-ary: the first of the most active wins, wherever it sits.
        let three = [a("claude", State::Idle), a("codex", State::Waiting), a("third", State::Waiting)];
        assert_eq!(most_active(three).provider, Some("codex"));
        let three = [a("claude", State::Idle), a("codex", State::Idle), a("third", State::Busy)];
        assert_eq!(most_active(three).provider, Some("third"));
        let v = serde_json::to_value(Activity::none()).unwrap();
        assert_eq!(v, serde_json::json!({ "provider": null, "state": "none", "last_done": null }));
    }

    /// No harness reports, but the place's own session runs a program: that
    /// is `unknown`, with why — never `none`, which an orchestrator reads as
    /// "nobody is working there" (pi typed into a Claude lane answered `none`
    /// mid-turn, and `wait` returned at once). Any harness's reading wins, and
    /// a session back at its shell is still `none`.
    #[test]
    fn an_unclaimed_program_in_the_place_session_is_unknown_not_none() {
        let panes = |cmd: &str| tmux::PaneList::from_rows(vec![("repo-feat".into(), "/w/feat".into(), cmd.into())]);
        let got = place_answer([], Some(&panes("vim")), "repo-feat");
        assert_eq!(got.state, State::Unknown);
        assert_eq!(got.provider, None);
        assert_eq!(got.session.as_deref(), Some("repo-feat"));
        let why = got.reason.as_deref().unwrap_or("");
        assert!(why.contains("did not launch") && why.contains("(vim)"), "{why}");
        let v = serde_json::to_value(&got).unwrap();
        assert_eq!(v["state"], "unknown");
        assert!(v["reason"].is_string(), "{v}");
        assert_eq!(place_answer([], Some(&panes("zsh")), "repo-feat"), Activity::none(), "a shell is nobody");
        assert_eq!(place_answer([], None, "repo-feat"), Activity::none(), "no tmux, nothing to see");
        assert_eq!(place_answer([], Some(&panes("vim")), "repo-other"), Activity::none(), "another place's session");
        let claude = Activity { provider: Some("claude"), state: State::Idle, last_done: None, session: None, reason: None };
        assert_eq!(place_answer([claude.clone()], Some(&panes("vim")), "repo-feat"), claude, "a harness that reports wins");
        // Ranked between the live states and nothing at all.
        assert!(State::Idle.rank() < State::Unknown.rank() && State::Unknown.rank() < State::None.rank());
    }

    /// The chained capture, two panes: each block runs from its marker to the
    /// NEXT marker (not to EOF — the first pane must not see the second's
    /// footer), its first line is the pane's command, and a bare shell there
    /// means codex is gone whatever the screen shows.
    #[test]
    fn codex_panes_split_the_chain_per_pane() {
        let modal = "  3. No, and tell Codex what to do differently (esc)\n  Press enter to confirm or esc to cancel\n";
        let idle = "› Ask Codex to do anything\n  ? for shortcuts\n";
        let text = format!("@@ 0 @@\ncodex\n{idle}@@ 1 @@\ncodex\n{modal}");
        assert_eq!(
            codex_panes_in(&text, &["/a", "/b"]),
            vec![("/a".into(), CodexPane::Running), ("/b".into(), CodexPane::Waiting)]
        );
        let text = format!("@@ 0 @@\nzsh\n{modal}@@ 1 @@\nnode\n{idle}");
        assert_eq!(
            codex_panes_in(&text, &["/a", "/b"]),
            vec![("/a".into(), CodexPane::Gone), ("/b".into(), CodexPane::Running)]
        );
        assert_eq!(codex_panes_in(&format!("@@ 0 @@\ncodex\n{idle}"), &["/a", "/b"]).len(), 1);
    }

    #[test]
    fn real_codex_busy_and_modal_screens_do_not_read_as_idle() {
        let started = include_str!("../tests/fixtures/codex-send/probe-task-started.jsonl");
        let turn = codex::rollout_turn(&started.lines().map(str::to_string).collect::<Vec<_>>());
        assert_eq!(turn, Some(Turn::Busy));
        for (screen, expected) in [
            (include_str!("../tests/fixtures/codex-send/probe-busy.txt"), State::Busy),
            (include_str!("../tests/fixtures/codex-send/probe-approval.txt"), State::Waiting),
            (include_str!("../tests/fixtures/codex-send/probe-question-modal.txt"), State::Waiting),
            (include_str!("../tests/fixtures/codex-send/probe-question-banner-empty.txt"), State::Busy),
        ] {
            for command in ["codex", "node"] {
                let capture = format!("@@ 0 @@\n{command}\n{screen}");
                let panes = codex_panes_in(&capture, &["/scratch"]);
                assert_eq!(panes.len(), 1);
                assert_eq!(codex_state(turn.as_ref(), Some(panes[0].1)), (expected, None));
            }
        }
    }

    /// The rollout tail is re-read only when the file GROWS. Proven with a
    /// same-length rewrite that WOULD answer differently if read (`task_started`
    /// and `turn_aborted` are both 12 bytes): the cached Busy must still be
    /// served. Then growth is read, and answers Done.
    #[test]
    fn codex_tail_rereads_only_on_growth() {
        let d = std::env::temp_dir().join(format!("wtact-tail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("r.jsonl");
        let started = r#"{"type":"event_msg","payload":{"type":"task_started"}}"#;
        let aborted = r#"{"type":"event_msg","payload":{"type":"turn_aborted"}}"#;
        assert_eq!(started.len(), aborted.len());
        assert_eq!(codex::rollout_turn(&[aborted.to_string()]), Some(Turn::Aborted), "it WOULD answer differently");
        std::fs::write(&f, format!("{started}\n")).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy));
        std::fs::write(&f, format!("{aborted}\n")).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy), "same length: served from the cache, not re-read");
        let done = r#"{"type":"event_msg","payload":{"type":"task_complete","completed_at":123}}"#;
        std::fs::write(&f, format!("{started}\n{done}\n")).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Done { at: Some(123), turn_id: None }), "growth is read");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Exactly `n` bytes of rollout lines that hold no turn boundary — tool
    /// output, as a long turn writes it. `n` must be at least 40.
    fn filler(n: usize) -> String {
        let line = format!(r#"{{"type":"response_item","payload":{{"output":"{}"}}}}"#, "x".repeat(150));
        let mut out = String::new();
        while n - out.len() > 2 * (line.len() + 1) {
            out.push_str(&line);
            out.push('\n');
        }
        let pad = n - out.len() - r#"{"type":"response_item","payload":{"output":""}}"#.len() - 1;
        out.push_str(&format!(r#"{{"type":"response_item","payload":{{"output":"{}"}}}}"#, "x".repeat(pad)));
        out.push('\n');
        assert_eq!(out.len(), n);
        out
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wtact-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const MARGIN: usize = 64 * 1024;

    /// A long turn's `task_started` is far more than the tail window back
    /// (1.2 MB of 1.27, measured on a real rollout) and the turn is still busy.
    #[test]
    fn codex_tail_finds_a_turn_start_beyond_the_tail() {
        let d = scratch("beyond");
        let f = d.join("r.jsonl");
        let started = r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}"#;
        let after = filler(ROLLOUT_TAIL_BYTES as usize + MARGIN);
        std::fs::write(&f, format!("{}{started}\n{after}", filler(4096))).unwrap();
        assert!(after.len() as u64 > ROLLOUT_TAIL_BYTES, "the marker must be OUTSIDE the tail window");
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The cached answer is the newest boundary only up to the length it was
    /// read at. A turn that started after it — and whose output then scrolled
    /// its start out of the tail before the next poll — is the truth, not the
    /// previous turn's `Done`.
    #[test]
    fn codex_tail_a_cached_done_does_not_outlive_a_new_turn() {
        let d = scratch("stale");
        let f = d.join("r.jsonl");
        let done = r#"{"type":"event_msg","payload":{"type":"task_complete","turn_id":"t1","completed_at":100}}"#;
        let first = format!("{}{done}\n{}", filler(4096), filler(4096));
        std::fs::write(&f, &first).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Done { at: Some(100), turn_id: Some("t1".into()) }));
        let started = r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"t2"}}"#;
        let after = filler(ROLLOUT_TAIL_BYTES as usize + MARGIN);
        std::fs::write(&f, format!("{first}{started}\n{after}")).unwrap();
        assert!(after.len() as u64 > ROLLOUT_TAIL_BYTES, "the new marker must be OUTSIDE the tail window");
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy), "a new turn started since the cached Done");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The other direction: growth that holds NO boundary leaves the cached
    /// turn standing. A long turn's output between two polls is exactly that,
    /// and dropping the cached answer would read it idle mid-turn.
    #[test]
    fn codex_tail_growth_without_a_marker_keeps_the_cached_turn() {
        let d = scratch("nomarker");
        let f = d.join("r.jsonl");
        let started = r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"t1"}}"#;
        let first = format!("{}{started}\n{}", filler(4096), filler(4096));
        std::fs::write(&f, &first).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy));
        std::fs::write(&f, format!("{first}{}", filler(8192))).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Busy), "marker-free growth: still the same turn");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A boundary line split by the backward scan's chunk seam — through the
    /// middle of a multi-byte character, the worst place — is reassembled
    /// whole. Placed beyond the tail window so only the scan can find it.
    #[test]
    fn codex_tail_reads_a_marker_split_by_a_scan_seam() {
        let d = scratch("seam");
        let f = d.join("r.jsonl");
        let done = r#"{"type":"event_msg","payload":{"type":"task_complete","turn_id":"tür-1","completed_at":7}}"#;
        let cut = done.find('ü').unwrap() + 1; // between ü's two bytes
        // The seam lands `6 * TURN_SCAN_CHUNK` from the end: put `cut` there.
        let seam_from_end = 6 * codex::TURN_SCAN_CHUNK as usize;
        assert!(seam_from_end as u64 > ROLLOUT_TAIL_BYTES + MARGIN as u64);
        let after = filler(seam_from_end - (done.len() - cut) - 1);
        let body = format!("{}{done}\n{after}", filler(4096));
        let marker_at = 4096;
        assert_eq!(body.len() - seam_from_end, marker_at + cut, "the seam is inside the marker line");
        std::fs::write(&f, body).unwrap();
        assert_eq!(codex_tail(&f).1, Some(Turn::Done { at: Some(7), turn_id: Some("tür-1".into()) }));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Cost: with a floor, the scan stops there and does not walk back to an
    /// older boundary, so a poll reads only what the file grew by.
    #[test]
    fn rollout_turn_since_stops_at_its_floor() {
        let d = scratch("floor");
        let f = d.join("r.jsonl");
        let started = r#"{"type":"event_msg","payload":{"type":"task_started"}}"#;
        let head = format!("{started}\n{}", filler(ROLLOUT_TAIL_BYTES as usize + MARGIN));
        std::fs::write(&f, format!("{head}{}", filler(4096))).unwrap();
        let len = std::fs::metadata(&f).unwrap().len();
        assert_eq!(codex::rollout_turn_since(&f, len, 0).unwrap(), Some(Turn::Busy), "no floor: the whole file");
        assert_eq!(codex::rollout_turn_since(&f, len, head.len() as u64).unwrap(), None, "floored above it");
        // A line still unterminated at the floor is weighed again once whole.
        let done = r#"{"type":"event_msg","payload":{"type":"task_complete","completed_at":9}}"#;
        std::fs::write(&f, format!("{head}{done}\n")).unwrap();
        let len = std::fs::metadata(&f).unwrap().len();
        let floor = head.len() as u64 + 10;
        assert_eq!(codex::rollout_turn_since(&f, len, floor).unwrap(), Some(Turn::Done { at: Some(9), turn_id: None }));
        let _ = std::fs::remove_dir_all(&d);
    }
}
