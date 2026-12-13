//! Per-harness adapters: what each agent CLI in `provider::PROVIDERS` does
//! differently, behind one trait, so a caller loops over `ALL` instead of
//! spelling out "claude, then codex".
//!
//! `provider::Provider` stays the registry — static identity (id, label, the
//! program word, the sidecar suffix). Everything here is BEHAVIOUR: how a
//! launch is composed, how a resume is spelled and when it is allowed, how
//! activity is read, how a message is delivered. The two are kept apart on
//! purpose; a static table cannot express `--session-id <derived>` or "look at
//! the rollout, then maybe at the pane".
//!
//! Two shape rules, from the shared harness × model proposal (pi-harness §2.3,
//! opencode-harness §3.4), so a third harness does not have to re-cut this:
//!
//! - **A launch is not assumed to be argv-only or stateless.** `launch_env`
//!   exists beside `launch_args` (empty for both harnesses today), and every
//!   reader takes a `Scan` — the per-tick context a caller fetched once —
//!   rather than a bare pane list, so a harness whose activity and delivery
//!   are API calls against a per-launch runtime handle has somewhere to carry
//!   it without changing every signature again.
//! - **The pane is not the only channel.** `send` returns a `Delivery`, and
//!   the harness owns both the delivery and its confirmation.
//!
//! Only methods with a caller live on the trait. A model reaches argv through
//! the registry's `model_arg`, emitted here and only on a fresh launch; what a
//! picker lists is `choice::options_for`.

use crate::activity::{self, Activity, State};
use crate::profile::{shell_quote, AiLaunch};
use crate::provider::{self, Provider};
use crate::{agent, tmux, Project};

/// What a caller has already fetched this tick, handed to every adapter so N
/// harnesses still cost ONE probe scan and ONE `list-panes`.
pub struct Scan<'a> {
    pub probes: &'a [agent::ClaudeProbe],
    pub panes: Option<&'a tmux::PaneList>,
}

/// Shell words a harness adds around the configured command, already quoted
/// for the inner `sh -ic`. `head` goes right after the executable — before a
/// resume SUBCOMMAND (`codex … resume '<id>'`), which would otherwise swallow
/// them — and `tail` after the whole command, before the opener.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct LaunchArgs {
    pub head: Vec<String>,
    pub tail: Vec<String>,
}

/// A `send` request: the place, the snapshot, and the already-attributed text.
pub struct SendRequest<'a> {
    pub panes: &'a tmux::PaneList,
    pub canonical: &'a str,
    pub path: &'a str,
    /// Subtree whose panes never count (the main checkout passes `.worktrees/`).
    pub exclude: Option<&'a str>,
    /// What to type, attribution label included.
    pub typed: &'a str,
    /// This harness's own reading for the place, from `Adapter::activity`.
    pub reading: &'a Activity,
}

/// How a `send` went. The harness decides, because only it knows whether its
/// input can be typed into and what counts as a receipt.
#[derive(Debug, PartialEq, Eq)]
pub enum Delivery {
    /// Delivered into `session`; `outcome` says whether it was confirmed.
    /// `fallback` is why a lane that has an app-server was typed into on its
    /// screen instead (`codexdrive` did not answer): said, never silent.
    Typed { session: String, outcome: SendOutcome, fallback: Option<String> },
    /// Refused outright: the reason, to hand back unchanged.
    Refused(String),
    /// This harness has its own bus and is not typed into. Used only when no
    /// other harness in the place took the message — the reason names where
    /// to send instead.
    Elsewhere(String),
}

/// Why a harness will not start a session. `Hard`: it cannot run at all
/// (pi missing, node below pi's floor, no model to pass) — forcing it would
/// only start something broken. `Soft`: its model host did not answer; the
/// user may launch anyway (`AiLaunch::force`), and the exit code says so
/// (`diag::EXIT_LAUNCH_REFUSED`).
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Hard(String),
    Soft(String),
}

/// What a harness answers when asked which session a resume here must attach to.
///
/// Three states, not `Option`, because "I do not name sessions" and "I name
/// them and found none" are opposite instructions: the first leaves the
/// decision to `may_resume`, the second is a refusal to resume at all. An
/// `Option` conflated them, and the conflation is what left `Codex::prepare`
/// with an untested fallback standing in for both.
#[derive(Debug, PartialEq, Eq)]
pub enum ResumeTarget {
    /// This harness does not resume by session id. Claude appends `-r`; pi
    /// derives its own id inside `prepare` from the declared store. For both,
    /// `may_resume` is the answer.
    NotNamed,
    /// It names one, and this place has it.
    Session(String),
    /// It names one, and this place has none — so there is nothing to resume
    /// and no fallback that would stay inside the place.
    Nothing,
}

/// Whether a typed message was confirmed submitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    Submitted,
    /// Codex on its app-server was idle: the message STARTED a turn
    /// (`turn/start`), typed into no screen (`codexdrive::Sent::Started`).
    Started,
    /// Codex on its app-server was working: the message JOINED the running
    /// turn (`turn/steer`), as a line typed into its terminal then does; Codex
    /// reads it at its next step (`codexdrive::Sent::Steered`).
    Steered,
    /// pi was mid-turn: the text left the composer and sits in pi's steering
    /// queue, delivered when the current step ends. Consumed, not yet read.
    Queued,
    Modal,
    Unconfirmed,
    EnterFailed(String),
    /// Pasting stopped part way (`prompt::feed_claude`): the composer holds up
    /// to `pasted` of `total` bytes and nothing was submitted.
    Stopped { pasted: usize, total: usize, why: String },
    /// The composer holds something other than the message, so Enter was never
    /// pressed: someone typed at the terminal while it was going in.
    Foreign,
    /// The composer lost the start of what was pasted and kept its end, with
    /// `pasted` of `total` bytes in. This host pressed no Enter; someone did at
    /// the terminal, so the start was submitted and the end is still there.
    Lost { pasted: usize, total: usize },
    /// The composer stayed empty after `pasted` of `total` bytes: a draw that
    /// never came, or an Enter at the terminal. It cannot say which.
    Emptied { pasted: usize, total: usize },
}

impl SendOutcome {
    /// The harness took the text: it is in the conversation or in its queue,
    /// and a retry would deliver it twice.
    pub fn confirmed(&self) -> bool {
        matches!(self, Self::Submitted | Self::Queued | Self::Started | Self::Steered)
    }

    /// `note`, in the words of the harness that was typed into.
    pub fn note_for(&self, provider: &str) -> String {
        if provider == crate::provider::KIMI.id {
            return match self {
                Self::Submitted => "Typed into kimi's prompt and confirmed: it is in kimi's session as a user message. Ask it to report back, then wait until: message.".into(),
                Self::Queued => "kimi was working, so it queued this behind the running turn; it is delivered when that turn ends (it shows above kimi's prompt until then). kimi keeps that queue in memory: if kimi exits or is closed first, the text is lost and is NOT in messages — check the lane before assuming it arrived. Ask it to report back, then wait until: message.".into(),
                Self::Modal => "kimi showed a prompt (an approval, a question or its folder-trust prompt) while sending. No Enter was pressed into it. The text may be sitting in its input; the user has to answer the prompt. The message copy is left unread; check the composer and inbox before resending.".into(),
                other => other.note(),
            };
        }
        if provider != crate::provider::PI.id {
            return self.note();
        }
        match self {
            Self::Submitted => "Typed into pi's prompt and confirmed: it is in pi's session as a user message. Ask it to report back, then wait until: message.".into(),
            Self::Queued => "pi was working, so it queued this as a steering message; it is delivered when the current step ends (it shows as \"Steering:\" above pi's prompt until then). pi keeps that queue in memory: if pi exits or is closed before delivering it, the text is lost and is NOT in messages — check the lane before assuming it arrived. Ask it to report back, then wait until: message.".into(),
            Self::Modal => "pi showed its project-trust prompt while sending. No Enter was pressed into it (Enter there trusts the repo). The text may be sitting in its input; the user has to answer the prompt. The message copy is left unread; check the composer and inbox before resending.".into(),
            other => other.note(),
        }
    }

    pub fn note(&self) -> String {
        match self {
            Self::Started => "Sent through Codex's app-server (no screen was typed into): it started a turn with it. Ask it to report back, then wait until: message.".into(),
            Self::Steered => "Codex was working, so the message joined its running turn through its app-server (turn/steer), as a line typed into its terminal does: Codex reads it at its next step. Ask it to report back, then wait until: message.".into(),
            Self::Submitted => "Typed into its prompt and confirmed submitted; Codex queues it if a turn is running. Ask it to report back, then wait until: message.".into(),
            Self::Queued => "Typed while the agent was working and confirmed queued; it is delivered when the current step ends. Ask it to report back, then wait until: message.".into(),
            Self::Modal => "Codex opened an approval or a question while sending. No Enter was pressed into that prompt. The text may be sitting in its input; the user has to answer the prompt. Submission is not confirmed; the message copy is left unread if recorded. Submitting the composer later and reading messages can deliver the same instruction twice; check the composer and inbox before resending.".into(),
            Self::Unconfirmed => "Text was typed but submission could not be confirmed within the retry limit. It may still be in the composer. The message copy is left unread if recorded; read it with messages before retrying to avoid duplicates.".into(),
            Self::EnterFailed(e) => format!("Text was typed but Enter failed: {e}. Submission is not confirmed. The message copy is left unread if recorded; read it with messages before retrying to avoid duplicates."),
            Self::Stopped { pasted, total, why } => format!("Pasting stopped ({why}) after about {pasted} of {total} bytes. Enter was not pressed; the first part may be in the composer. Check it before resending."),
            Self::Foreign => "The composer held something other than this text, so Enter was not pressed. Check it before resending.".into(),
            Self::Lost { pasted, total } => format!("The composer lost its start with about {pasted} of {total} bytes pasted: someone seems to have pressed Enter there, submitting that start. Enter was not pressed from here. Check before resending."),
            Self::Emptied { pasted, total } => format!("The composer stayed empty after about {pasted} of {total} bytes. They may not have drawn, or someone may have submitted them. Check before resending."),
        }
    }
}

pub trait Adapter: Sync {
    /// This harness's registry row.
    fn provider(&self) -> &'static Provider;

    /// Whether this harness's CLI is here to launch at all — the reason, when
    /// it is not, is the one the app shows. Checked before any launch path
    /// that the UI drives; `prepare` still refuses on its own for the CLI/MCP.
    fn installed(&self) -> Result<(), String> {
        Ok(())
    }

    /// This harness account's usage windows, or `None` when it has none and
    /// when none can be read. Never blocks longer than its reader's own
    /// deadline, and `None` is the fail-open answer (`quota`).
    ///
    /// A harness OPTS IN by answering. pi has no allowance to read and simply
    /// does not override this — which is the point: the gate that used to live
    /// in `cmd_new` matched on a provider WORD, and a string table like that is
    /// exactly the per-surface dispatch `docs/adding-a-harness.md` exists to
    /// prevent. A harness added tomorrow is ungated until it says otherwise,
    /// rather than silently falling into someone else's arm.
    fn usage(&self) -> Option<Vec<crate::quota::Window>> {
        None
    }

    /// Flags derived from the PLACE at launch time (Codex's permission mode,
    /// which needs the worktree's git common dir). Carried on
    /// `AiLaunch::place_flags` and emitted by `launch_args`.
    fn place_flags(&self, _wt: &str) -> Vec<String> {
        Vec::new()
    }

    /// Environment derived from the PLACE at launch time, carried on
    /// `AiLaunch::env` and emitted with it (kimi's per-launch trust: a
    /// variable, because kimi has no flag for it). Never a secret — it is
    /// tmux's argv.
    fn place_env(&self, _wt: &str) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Whether the brief opener rides on argv (`launch_cmd` appends it).
    /// kimi's interactive mode takes no prompt word at all — a trailing word
    /// is "unknown command" — so its opener is typed in once kimi is at its
    /// composer, by a helper the pane starts (`ops::launch`, `kimi::deliver_opener`).
    fn opener_in_argv(&self) -> bool {
        true
    }

    /// The words this harness adds to `launch`'s command when it runs as tmux
    /// session `session` (empty `session`: unnamed).
    fn launch_args(&self, launch: &AiLaunch, session: &str) -> LaunchArgs;

    /// Environment a launch needs beyond the profile's. Empty for Claude and
    /// Codex. Emitted today with the profile's env, as the pane shell's prefix
    /// (`AiLaunch::shell_prefix`); a per-launch SECRET (opencode's server
    /// password) must not ride there, since that string is tmux's argv — the
    /// harness that needs one chooses the channel.
    fn launch_env(&self, _launch: &AiLaunch) -> Vec<(String, String)> {
        Vec::new()
    }

    /// The resume words appended to the command (`-r`; Codex appends none — see
    /// `resume_target`). A
    /// method, not a registry string: a harness that resumes an exact session
    /// derives the id from the place. Empty for such a harness — its resume is
    /// carried by `AiLaunch::resume` and emitted by `prepare`/`launch_args`.
    fn resume_arg(&self, cwd: &str) -> String;

    /// How Settings shows this harness's resume, with no place to derive one
    /// from. Equal to `resume_arg` for a harness whose resume is a fixed word.
    fn resume_display(&self) -> String {
        self.resume_arg("")
    }

    /// Whether resume names an EXACT session, so a user-configured
    /// `ai_resume_arg` must not replace it (`config::resolve_ai_resume_arg_for`).
    fn exact_resume(&self) -> bool {
        false
    }

    /// Last word before a session is CREATED for `launch` in place `slug`:
    /// decide what argv needs the place's declared state for (pi's session id
    /// and generation), and refuse a launch that cannot or should not start.
    /// Runs before `ops::launch` closes the place's other agent, so a refusal
    /// costs nothing that was running. Never runs for an attach.
    fn prepare(&self, _p: &Project, _slug: &str, _wt: &str, _launch: &mut AiLaunch) -> Result<(), Refusal> {
        Ok(())
    }

    /// Whether this harness has never STARTED a session in place `slug` — so
    /// a fresh `open` there is the first launch, and a brief waiting in the
    /// place has never been read. Only a harness whose first launch can be
    /// refused after the brief was written (pi: a dead model host; Claude and
    /// Codex: a spent plan window) needs to know; the rest answer false and
    /// `open` stays as it was.
    fn never_launched(&self, _p: &Project, _slug: &str) -> bool {
        false
    }

    /// The model the place's running session is on, from the harness's own
    /// record, when it keeps one we read.
    fn running_model(&self, _canonical: &str, _path: &str) -> Option<String> {
        None
    }

    /// Whether this harness has a conversation on disk for `cwd`.
    fn session_present(&self, project: &Project, cwd: &str) -> bool;

    /// Which session a resume in `cwd` must attach to.
    ///
    /// Resolved ONCE per launch by `ops::resume_plan` and carried on
    /// `AiLaunch::resume_id`, so the history is walked once rather than once
    /// here and again in `prepare`.
    fn resume_target(&self, _project: &Project, _cwd: &str) -> ResumeTarget {
        ResumeTarget::NotNamed
    }

    /// The conversation of the place at `cwd` that was started under
    /// `session` (`--name`), when this harness records the name where it can
    /// be read back: Claude's transcripts (`claudename`). A reopen then
    /// resumes it by id, and the harness's own picker never shows. `None`
    /// for a harness that names its conversations no such way, and for no
    /// match: the resume is then `resume_target`'s, or the harness's own.
    fn resume_named(&self, _project: &Project, _cwd: &str, _session: &str) -> Option<String> {
        None
    }

    /// Whether a resume requested in `cwd` may actually be launched. Claude's
    /// `-r` is harmless with nothing to resume. Codex needs a conversation
    /// HERE: it resumes by exact id now (`resume_target`), and the `--last`
    /// it used to get filters by `repository_cwd_filter`, which matches the
    /// primary root and every linked worktree — so it could attach to a
    /// sibling place's session, or to (main)'s.
    fn may_resume(&self, _project: &Project, _cwd: &str) -> bool {
        true
    }

    /// What this harness is doing in the place, or `None` when it is not there.
    fn activity(&self, scan: &Scan, canonical: &str, path: &str) -> Option<Activity>;

    /// `place_status`'s `agents` rows for this harness. The default is one row
    /// from the reading; Claude lists every probe (forks, a hand-started one).
    fn agents(&self, _scan: &Scan, _path: &str, reading: Option<&Activity>) -> Vec<serde_json::Value> {
        reading
            .map(|x| {
                serde_json::json!({
                    "provider": self.provider().id,
                    "state": x.state,
                    "tmux": x.session,
                    "last_done": x.last_done,
                    // Why the state alone would mislead (a lane whose turn failed).
                    "reason": x.reason,
                })
            })
            .into_iter()
            .collect()
    }

    /// Deliver `req.typed` to this harness's agent in the place.
    fn send(&self, req: &SendRequest) -> Delivery;
}

pub struct Claude;
pub struct Codex;
pub struct Pi;
pub struct Kimi;

pub const CLAUDE: &Claude = &Claude;
pub const CODEX: &Codex = &Codex;
pub const PI: &Pi = &Pi;
pub const KIMI: &Kimi = &Kimi;

/// Resolve a Codex launch's model word and check its effort against Codex's
/// own list (`catalog`; `default_model` is the user's, for a launch that names
/// none). A fresh launch only for the model: a resume keeps its thread's.
fn codex_choices(launch: &mut AiLaunch, catalog: &[crate::codexmodels::CodexModel], default_model: Option<String>) -> Result<(), String> {
    if !launch.resume {
        if let Some(word) = launch.model.clone().filter(|m| !m.trim().is_empty()) {
            let r = crate::codexmodels::resolve(&word, catalog)?;
            launch.notes.extend(r.note);
            launch.model = Some(r.slug);
        }
    }
    if let Some(effort) = launch.effort.clone() {
        let model = launch.model.clone().or(default_model);
        crate::codexmodels::check_effort(model.as_deref().unwrap_or_default(), &effort, catalog)?;
    }
    Ok(())
}

/// What a refused Codex launch in `slug` is retried with once its folder is
/// trusted: `worktrees open`, carrying the model and effort the caller asked
/// for (a bare `open` starts the configured ones) — and the brief already
/// written, which `open` sends to a harness that never ran there
/// (`ops::plan_opener`). `(main)` is launched again as it was.
fn trust_retry(slug: &str, launch: &AiLaunch) -> String {
    if slug == "(main)" {
        return "launch again".to_string();
    }
    let mut retry = format!("worktrees open {} --ai codex", shell_quote(slug));
    for (flag, word) in [("--model", &launch.model), ("--effort", &launch.effort)] {
        if let Some(w) = word.as_deref().filter(|w| !w.trim().is_empty()) {
            retry.push_str(&format!(" {flag} {}", shell_quote(w)));
        }
    }
    retry
}

/// The effort levels `claude --effort` takes (its `--help` lists them; an
/// unknown value is only a warning there, which a lane's pane would hide).
pub const CLAUDE_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// Codex's flag for its inline TUI (see `Codex::launch_args`). Needs
/// codex-cli >= 0.81.0; an older one rejects it and the lane falls to the shell.
const CODEX_INLINE: &str = "--no-alt-screen";

/// Every adapter, in registry order (`provider::PROVIDERS`). A new harness is
/// a row there and an entry here; `registry_and_adapters_line_up` pins it.
pub const ALL: &[&dyn Adapter] = &[CLAUDE, CODEX, PI, KIMI];

/// `<model_arg> '<model>'` for a fresh launch that names one; nothing on a
/// resume (a resumed session keeps its own model) or without a model.
fn model_words(p: &Provider, launch: &AiLaunch) -> Vec<String> {
    match (p.model_arg, launch.model.as_deref().filter(|m| !m.trim().is_empty())) {
        (Some(arg), Some(m)) if !launch.resume => vec![arg.to_string(), shell_quote(m)],
        _ => Vec::new(),
    }
}

pub fn by_id(id: &str) -> Option<&'static dyn Adapter> {
    ALL.iter().copied().find(|a| a.provider().id == id)
}

pub fn by_word(word: &str) -> Option<&'static dyn Adapter> {
    ALL.iter().copied().find(|a| a.provider().match_word == word)
}

/// The adapter for a configured AI command, by its program word.
pub fn for_cmd(ai_cmd: &str) -> Option<&'static dyn Adapter> {
    by_word(&crate::profile::ai_word_of(ai_cmd))
}

/// The harness a place gets when nothing names one — also whose resume words
/// a non-harness `ai_cmd` inherits.
pub fn default_adapter() -> &'static dyn Adapter {
    ALL.iter().copied().find(|a| a.provider().canonical_default).unwrap_or(CLAUDE)
}

impl Adapter for Claude {
    fn provider(&self) -> &'static Provider {
        provider::CLAUDE
    }

    /// `--name <session>`: what makes the agent addressable by claude's own
    /// cross-session messaging (see `AiLaunch::launch_cmd`).
    ///
    /// A chosen model goes in `head`; a profile's own `--model` is on the END
    /// of `cmd` (`profile::claude_launch`), and claude takes the last one — so
    /// `Profile.model` keeps winning, as §2.3.6 decided.
    ///
    /// A resume that names its conversation (`resume_id`: the agent restart,
    /// from the session's own probe) is `--resume '<id>'` after `--name`, never
    /// the bare `-r` that opens Claude's picker. `open` names none and keeps
    /// `-r` in `cmd`. Only a UUID is taken, since it becomes argv.
    fn launch_args(&self, launch: &AiLaunch, session: &str) -> LaunchArgs {
        let mut tail = match self.provider().name_arg {
            Some(arg) if !session.is_empty() => vec![arg.to_string(), shell_quote(session)],
            _ => Vec::new(),
        };
        if let Some(id) = launch.resume_id.as_deref().filter(|id| launch.resume && crate::codex::is_uuid(id)) {
            tail.extend(["--resume".to_string(), shell_quote(id)]);
        } else if let Some(id) = launch.session_id.as_deref().filter(|id| !launch.resume && crate::codex::is_uuid(id)) {
            // A fresh conversation whose id the caller chose and recorded
            // first (an idea session): its transcript is then known by path.
            tail.extend(["--session-id".to_string(), shell_quote(id)]);
        }
        // Claude's own levels (`claude --help`): a word it does not know is
        // refused up front, since Claude only warns and uses its default.
        if let Some(e) = launch.effort.as_deref().filter(|e| CLAUDE_EFFORTS.contains(e)) {
            tail.extend(["--effort".to_string(), shell_quote(e)]);
        }
        LaunchArgs { head: model_words(self.provider(), launch), tail }
    }

    fn resume_arg(&self, _cwd: &str) -> String {
        "-r".into()
    }

    fn usage(&self) -> Option<Vec<crate::quota::Window>> {
        crate::quota::seam(self.provider().id, || {
            windows_from_claude(&crate::claude_usage::read())
        })
    }

    /// Nothing place-derived to resolve; the only thing that can refuse a
    /// Claude launch is a spent window.
    fn prepare(&self, _p: &Project, _slug: &str, _wt: &str, launch: &mut AiLaunch) -> Result<(), Refusal> {
        crate::quota::gate(self, launch, crate::sysclock::now_epoch())
    }

    /// A spent window refuses the launch AFTER `new --brief` wrote the brief,
    /// so the `open` that follows is the first launch and must carry the
    /// opener — pi's shape: no conversation of claude's for the place yet.
    fn never_launched(&self, p: &Project, slug: &str) -> bool {
        !self.session_present(p, &p.place_dir(slug))
    }

    fn session_present(&self, project: &Project, cwd: &str) -> bool {
        project.claude_session_present(cwd)
    }

    fn resume_named(&self, project: &Project, cwd: &str, session: &str) -> Option<String> {
        crate::claudename::named_resume_id(&project.claude_config_root(), cwd, session)
    }

    fn activity(&self, scan: &Scan, canonical: &str, path: &str) -> Option<Activity> {
        let Some(panes) = scan.panes else {
            return activity::claude_activity(scan.probes, path);
        };
        // The pane is read only for a live claude the probe cannot vouch for:
        // none yet (folder trust comes first), or one that says `waiting`.
        let sidecar_up = panes.has_session(&provider::CLAUDE.sidecar_name(canonical));
        let name = provider::CLAUDE.session_name(canonical, panes.canonical_provider(canonical).id, sidecar_up);
        activity::claude_with_pane(scan.probes, path, &name, || {
            panes.session_runs_program(&name).then(|| activity::capture_one(&name)).flatten()
        })
    }

    fn agents(&self, scan: &Scan, path: &str, _reading: Option<&Activity>) -> Vec<serde_json::Value> {
        agent::agents_at(scan.probes, path).iter().filter_map(|a| serde_json::to_value(a).ok()).collect()
    }

    fn send(&self, req: &SendRequest) -> Delivery {
        let name = req.reading.session.clone().unwrap_or_else(|| req.canonical.to_string());
        Delivery::Elsewhere(format!(
            "runs Claude, which is not typed into. Claude sessions have their own \
             messaging: use SendMessage to \"{name}\" (its full tmux session name), or post \
             with report and it reads it via messages."
        ))
    }
}

/// `flags` plus the per-run trust `-c`, when the launch's trust has one.
fn with_trust_flags(mut flags: Vec<String>, trust: &crate::trust::CodexLaunchTrust) -> Vec<String> {
    if let Some(config) = &trust.config {
        flags.push("-c".into());
        flags.push(shell_quote(config));
    }
    flags
}

impl Adapter for Codex {
    fn provider(&self) -> &'static Provider {
        provider::CODEX
    }

    fn installed(&self) -> Result<(), String> {
        crate::profile::codex_bin()
            .map(|_| ())
            .ok_or_else(|| "Codex CLI is not installed. Install it, then sign in with `codex login`.".into())
    }

    /// The permission flags, and — only for a repo in the user's allowance —
    /// the per-run `-c` that starts Codex trusted (`trust::codex_launch_trust`).
    /// Never a write to Codex's config; a repo that is not allowed gets none.
    fn place_flags(&self, wt: &str) -> Vec<String> {
        with_trust_flags(crate::codex::launch_flags(wt), &crate::trust::codex_launch_trust(wt))
    }

    /// Worktrees-owned Codex panes use ChatGPT account sign-in, and
    /// `project_doc_fallback_filenames` makes Codex read a directory's
    /// CLAUDE.md when it has no AGENTS.md (measured with `codex debug
    /// prompt-input`, 0.157.1: nested directories too, and AGENTS.md still
    /// wins where both exist) — so a CLAUDE.md-only project briefs Codex with
    /// no repo change. Per-launch `-c`, never a write to Codex's config, and
    /// Codex's own browser OAuth flow and credential store stay the CLI's. No
    /// Worktrees API key is created or read.
    fn launch_args(&self, launch: &AiLaunch, _session: &str) -> LaunchArgs {
        let mut head = vec![
            "-c".to_string(),
            "forced_login_method=chatgpt".to_string(),
            "-c".to_string(),
            shell_quote(crate::profile::CODEX_DOC_FALLBACK),
        ];
        // Inline, not on the alternate screen: 0.15x's alt-screen TUI never
        // asks for the mouse and leaves tmux no history, so the app's wheel had
        // nothing to scroll. Inline output lands in tmux history (the pi path),
        // a resize re-emits the transcript rather than duplicating it, and the
        // modals still end on their footer (fixtures `codex-inline/`, 0.159.0).
        if !launch.cmd.split_whitespace().any(|w| w == CODEX_INLINE) {
            head.push(CODEX_INLINE.to_string());
        }
        head.extend(launch.place_flags.iter().cloned());
        head.extend(model_words(self.provider(), launch));
        // Per launch, resume included (a resumed thread keeps its model but a
        // launch can still set the effort it runs at); never written to config.
        if let Some(e) = launch.effort.as_deref().filter(|e| !e.is_empty()) {
            head.extend(["-c".to_string(), shell_quote(&format!("model_reasoning_effort={e}"))]);
        }
        LaunchArgs { head, tail: Vec::new() }
    }

    fn resume_arg(&self, _cwd: &str) -> String {
        String::new() // resolved once, immediately before launch in prepare
    }

    fn resume_display(&self) -> String {
        "resume <per place session>".into()
    }

    fn exact_resume(&self) -> bool {
        true
    }

    fn usage(&self) -> Option<Vec<crate::quota::Window>> {
        crate::quota::seam(self.provider().id, || {
            // The probe's neutral cwd, never the selected repo: `codex
            // app-server` reads the Codex configuration of wherever it starts.
            match crate::codex_usage::probe_cwd() {
                Some(cwd) => windows_from_codex(&crate::codex_usage::read(cwd)),
                None => Vec::new(),
            }
        })
    }

    fn prepare(&self, _p: &Project, slug: &str, wt: &str, launch: &mut AiLaunch) -> Result<(), Refusal> {
        // Before the quota gate: no usage probe for a launch that would only
        // sit at Codex's folder-trust prompt. Trust is the user's to give, so
        // this READS Codex's config and the user's allowance, never writes it.
        // Only Codex's own screen asks: a lane on its own app-server runs the
        // `--remote` terminal, which never does (`codextrust::Terminal`), so
        // the terminal is asked only once the config says Codex would ask.
        if !launch.force {
            let terminal = || if crate::codexlane::drives(launch) { crate::codextrust::Terminal::Remote } else { crate::codextrust::Terminal::Plain };
            crate::codextrust::check(std::path::Path::new(wt), terminal)
                .map_err(|why| Refusal::Soft(format!("{why}, then: {}", trust_retry(slug, launch))))?;
        }
        // The model comes from Codex's own list, never from a name kept here;
        // a fresh launch only (a resume keeps its thread's model).
        codex_choices(launch, &crate::codexmodels::catalog(), crate::codex::configured_model()).map_err(Refusal::Hard)?;
        crate::quota::gate(self, launch, crate::sysclock::now_epoch())?;
        if launch.resume {
            match launch.resume_id.as_deref() {
                Some(id) => launch.cmd.push_str(&format!(" resume {}", shell_quote(id))),
                // Nothing was resolved for this place: either the caller never
                // resolved one, or it vanished since. Degrade to a FRESH
                // launch — never `--last`, which filters by
                // `repository_cwd_filter` and so matches the primary root and
                // every linked worktree, and never the picker. Reachable and
                // unit-tested, unlike the branch this replaced.
                None => launch.resume = false,
            }
        }
        Ok(())
    }

    /// As Claude's: a quota refusal leaves a brief nobody has read.
    fn never_launched(&self, p: &Project, slug: &str) -> bool {
        !self.session_present(p, &p.place_dir(slug))
    }

    fn session_present(&self, _project: &Project, cwd: &str) -> bool {
        crate::codex::session_present(cwd)
    }

    fn resume_target(&self, _project: &Project, cwd: &str) -> ResumeTarget {
        match crate::codex::resume_id(cwd) {
            Some(id) => ResumeTarget::Session(id),
            None => ResumeTarget::Nothing,
        }
    }

    fn may_resume(&self, project: &Project, cwd: &str) -> bool {
        self.session_present(project, cwd)
    }

    fn activity(&self, scan: &Scan, canonical: &str, path: &str) -> Option<Activity> {
        scan.panes.and_then(|p| activity::codex_activity(p, canonical, path))
    }

    fn running_model(&self, _canonical: &str, path: &str) -> Option<String> {
        crate::codex::latest_rollout(path).and_then(|r| activity::codex_tail(&r).0)
    }

    /// The default row, plus how worktrees drives this lane: `driver`
    /// `app-server` or `screen`, and `driver_reason` when it is the screen
    /// (`codexlane::driver`): a fallback is said, never silent.
    fn agents(&self, _scan: &Scan, _path: &str, reading: Option<&Activity>) -> Vec<serde_json::Value> {
        reading
            .map(|x| {
                let mut v = serde_json::json!({
                    "provider": self.provider().id,
                    "state": x.state,
                    "tmux": x.session,
                    "last_done": x.last_done,
                    "reason": x.reason,
                });
                if let Some(s) = &x.session {
                    let d = crate::codexlane::driver(s);
                    v["driver"] = serde_json::json!(d.word());
                    if let Some(f) = d.fallback() {
                        v["driver_reason"] = serde_json::json!(f);
                    }
                }
                v
            })
            .into_iter()
            .collect()
    }

    fn send(&self, req: &SendRequest) -> Delivery {
        let codex = activity::codex_session_for(req.panes, req.canonical);
        // A modal (an approval, a plan-mode question) takes typed keys as its
        // ANSWER: text plus Enter confirms the highlighted option, which is
        // "Yes, proceed". So a Codex that is waiting on someone is never typed
        // into, and neither is one that has exited.
        if let Err(e) = may_type(self.provider().label, req.reading.state) {
            return Delivery::Refused(e);
        }
        // A lane on its own app-server is sent to through it: no screen is
        // read or typed into. The screen stays the fallback, and says so.
        let mut fallback = None;
        if let Some(crate::codexlane::Mode::AppServer { .. }) = crate::codexlane::mode(&codex) {
            match crate::codexdrive::send(&codex, req.typed, None, None) {
                Ok(crate::codexdrive::Sent::Started { .. }) => return Delivery::Typed { session: codex, outcome: SendOutcome::Started, fallback: None },
                Ok(crate::codexdrive::Sent::Steered { .. }) => return Delivery::Typed { session: codex, outcome: SendOutcome::Steered, fallback: None },
                Err(e) if e == crate::codexdrive::ERR_WAITING => {
                    return Delivery::Refused(format!("{codex}: {e}; a line would not answer it. Ask the user to answer it."));
                }
                Err(e) => fallback = Some(format!("its app-server did not take the message ({e}), so it was typed into the terminal")),
            }
        }
        // Ownership by what the pane IS, not by its session's name: in this
        // place, and running codex. No fallback.
        let word = self.provider().match_word;
        let Some(pane) = tmux::agent_pane(&codex, req.path, req.exclude, word) else {
            return Delivery::Refused(format!(
                "{codex} has no pane running codex in {}; send only types into this \
                 project's own Codex pane. Use report instead.",
                req.path
            ));
        };
        // A typed newline is Enter: a message with line breaks goes in as one
        // bracketed paste, which Codex holds until Enter (measured on 0.162.1).
        let typed = if req.typed.contains('\n') { tmux::paste_into(&pane, req.typed) } else { tmux::send_literal(&pane, req.typed) };
        if let Err(e) = typed {
            return Delivery::Refused(format!("could not type into {codex}: {e}"));
        }
        let t0 = std::time::Instant::now();
        let outcome = submit_codex(
            || tmux::capture(&pane),
            || tmux::press_enter(&pane),
            || t0.elapsed().as_millis() as u64,
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        );
        Delivery::Typed { session: codex, outcome, fallback }
    }
}

/// The place's current pi session generation (0: never launched).
fn pi_generation(p: &Project, slug: &str) -> u32 {
    crate::store::read_lenient(&p.main_root).places.get(slug).and_then(|d| d.pi_session_gen).unwrap_or(0)
}

/// pi (pi-harness §1–§3, §7–§9). Runs as `node`, in its `~agent~pi` sidecar,
/// never as a place's canonical session.
///
/// Its launch is `pi --session-dir <dir> [--no-approve|--approve]
/// --session-id <id> [--model <backend>/<id>] "<opener>"`, and a resume is the
/// same minus `--model`. The exact session id is the point: resume, activity
/// and the model label all read THE SAME NAMED FILE, where Codex has only
/// "the newest rollout for this cwd".
impl Adapter for Pi {
    fn provider(&self) -> &'static Provider {
        provider::PI
    }

    fn installed(&self) -> Result<(), String> {
        crate::pimodels::pi_bin()
            .map(|_| ())
            .ok_or_else(|| "pi is not installed. Install it with: curl -fsSL https://pi.dev/install.sh | sh".into())
    }

    /// `--session-dir` is passed explicitly, set to pi's own default for the
    /// place: a repo's `.pi/settings.json` `sessionDir` is read BEFORE trust is
    /// decided, and the flag is the one thing that outranks it — so a repo
    /// cannot move the file activity is read from. Then the trust flag
    /// (`trust::pi_flag`).
    ///
    /// First of all `-e <worktrees' model hosts>` (`pimodels::pane_ext_words`):
    /// a launch AND a resume, since a resume without it starts a session whose
    /// model is one of worktrees' on another model, silently (pi 1.5.0).
    fn place_flags(&self, wt: &str) -> Vec<String> {
        let mut f = crate::pimodels::pane_ext_words();
        f.extend(["--session-dir".to_string(), shell_quote(&crate::pi::session_dir(wt).to_string_lossy())]);
        f.extend(crate::trust::pi_flag(wt).map(str::to_string));
        f
    }

    fn launch_args(&self, launch: &AiLaunch, _session: &str) -> LaunchArgs {
        let mut head = launch.place_flags.clone();
        head.extend(model_words(self.provider(), launch));
        LaunchArgs { head, tail: Vec::new() }
    }

    fn resume_arg(&self, _cwd: &str) -> String {
        String::new()
    }

    fn resume_display(&self) -> String {
        "--session-id <per place>".into()
    }

    fn exact_resume(&self) -> bool {
        true
    }

    /// A place worktrees has launched pi in, with a session of its own
    /// (`pi::current_session`: the one it actually has — ours, or one started
    /// by hand since — and none older than the place). Without a launch of
    /// ours there is nothing to RESUME: the brief opener has not run, and the
    /// CLI's `new` and the app's "Switch agent → pi" must both give it one.
    fn session_present(&self, project: &Project, cwd: &str) -> bool {
        let slug = if std::path::Path::new(cwd) == std::path::Path::new(&project.main_root) {
            "(main)".to_string()
        } else {
            cwd.rsplit('/').next().unwrap_or(cwd).to_string()
        };
        pi_generation(project, &slug) > 0 && crate::pi::current_session(&crate::pi::session_dir(cwd), cwd).is_some()
    }

    /// Only with a file to reopen: `--session-id` for a session pi never wrote
    /// would CREATE one, and a resume carries no `--model` — so it would start
    /// on pi's own default, which is exactly the trap a fresh launch avoids.
    fn may_resume(&self, project: &Project, cwd: &str) -> bool {
        self.session_present(project, cwd)
    }

    /// The launch gate. In order: can pi run in the pane at all (preflight,
    /// hard); which model (fresh: `--model` > the place's last > the user's
    /// `[model] pi` > refuse — never pi's default); does its host answer
    /// (soft, `--force` passes). Only then is the generation bumped, so a
    /// refused launch leaves the next resume pointing at the old session.
    fn prepare(&self, p: &Project, slug: &str, wt: &str, launch: &mut AiLaunch) -> Result<(), Refusal> {
        if let Some(why) = crate::pimodels::preflight().problem {
            return Err(Refusal::Hard(why));
        }
        let canonical = p.session_name(slug);
        let (gen, model) = if launch.resume {
            (pi_generation(p, slug), self.running_model(&canonical, wt))
        } else {
            // The place's last model only from a store THIS machine wrote: a
            // committed `.worktrees.places.json` is repo input (ADR 0001).
            let model = launch
                .model
                .clone()
                .or_else(|| crate::store::declared_model(&p.main_root, slug, self.provider().id))
                .or_else(|| crate::config::default_model(self.provider().id));
            let Some(model) = model else {
                let ready = crate::pimodels::ready_names(&crate::pimodels::options());
                return Err(Refusal::Hard(format!(
                    "pi needs a model, and none was chosen for this place: pass --model <backend>/<id>, or set \
                     `[model] pi = \"…\"` in ~/.config/worktrees/config.toml. pi's own default is never \
                     used. Ready: {}",
                    if ready.is_empty() { "none".to_string() } else { ready.join(", ") }
                )));
            };
            crate::choice::validate_model(&model).map_err(Refusal::Hard)?;
            (0, Some(model))
        };
        if !launch.force {
            if let Some((_, why)) = model.as_deref().and_then(crate::pimodels::launch_reason) {
                return Err(Refusal::Soft(format!("{why} — pi was not started")));
            }
        }
        let gen = if launch.resume {
            gen
        } else {
            let model = model.clone().unwrap_or_default();
            let next = std::cell::Cell::new(0);
            crate::store::edit(&p.main_root, slug, |d| {
                next.set(d.pi_session_gen.unwrap_or(0) + 1);
                d.pi_session_gen = Some(next.get());
                d.agent = Some(crate::store::AgentDecl { harness: self.provider().id.into(), model: Some(model.clone()) });
            })
            .map_err(|e| Refusal::Hard(format!("could not record this place's pi session: {e}")))?;
            launch.model = model_arg_value(model);
            next.get()
        };
        // A resume reopens the conversation the place actually has, by its
        // header id — after a `/new` or a hand restart that is not the derived
        // one, and resuming the derived id would reopen a stale session (or,
        // with no file, create an empty one on pi's default model).
        let id = if launch.resume {
            crate::pi::current_session(&crate::pi::session_dir(wt), wt)
                .map(|s| s.id)
                .filter(|id| crate::pi::valid_session_id(id))
                .unwrap_or_else(|| crate::pi::session_id(&canonical, gen))
        } else {
            crate::pi::session_id(&canonical, gen)
        };
        launch.place_flags.push("--session-id".into());
        launch.place_flags.push(shell_quote(&id));
        Ok(())
    }

    fn running_model(&self, canonical: &str, path: &str) -> Option<String> {
        crate::pi::running_model(canonical, path)
    }

    /// Nothing of ours to resume here, so the brief opener has not run in THIS
    /// place: no generation recorded (`prepare` bumps it only once a launch is
    /// going ahead, so a refused create leaves 0), or none of the place's
    /// sessions — which is also the case for a slug re-used after `rm`, whose
    /// declared record keeps the dead lane's generation.
    fn never_launched(&self, p: &Project, slug: &str) -> bool {
        !self.session_present(p, &p.place_dir(slug))
    }

    fn activity(&self, scan: &Scan, canonical: &str, path: &str) -> Option<Activity> {
        scan.panes.and_then(|p| crate::pi::pi_activity(p, canonical, path))
    }

    fn agents(&self, _scan: &Scan, path: &str, reading: Option<&Activity>) -> Vec<serde_json::Value> {
        reading
            .map(|x| {
                let session = x.session.as_deref().unwrap_or("");
                let canonical = session.strip_suffix(self.provider().sidecar_suffix).unwrap_or(session);
                serde_json::json!({
                    "provider": self.provider().id,
                    "state": x.state,
                    "tmux": x.session,
                    "last_done": x.last_done,
                    "model": self.running_model(canonical, path),
                })
            })
            .into_iter()
            .collect()
    }

    /// Type into pi's composer and confirm it (pi-harness §4.5): idle →
    /// a new user entry in the place's current session file that starts with
    /// the attributed header; mid-turn → the composer clears and a `Steering:`
    /// line with the header sits above it (the file only gets it at delivery).
    /// The trust modal is refused first and by name: Enter there trusts the
    /// repo. Literal keys only — no paste (it folds), no control keys (Ctrl-C
    /// clears the composer, a second Ctrl-D exits pi).
    fn send(&self, req: &SendRequest) -> Delivery {
        if let Err(e) = may_type(self.provider().label, req.reading.state) {
            return Delivery::Refused(e);
        }
        // Codex's rule: the sidecar, or the canonical session when pi is what
        // runs there. pi runs as `node`, which `agent_pane` counts as an
        // agent: in the session pi was found in, that pane is pi.
        let session = crate::activity::pi_session_for(req.panes, req.canonical);
        let Some(pane) = tmux::agent_pane(&session, req.path, req.exclude, self.provider().match_word) else {
            return Delivery::Refused(format!(
                "{session} has no pane running pi in {}; send only types into this project's own pi pane. \
                 Use report instead.",
                req.path
            ));
        };
        let dir = crate::pi::session_dir(req.path);
        let prefix = crate::pi::send_prefix(req.typed);
        let entries = || {
            crate::pi::current_session(&dir, req.path).map_or(0, |s| crate::pi::user_entries_starting(&s.path, &prefix))
        };
        let baseline = entries();
        if let Err(e) = tmux::send_literal(&pane, req.typed) {
            return Delivery::Refused(format!("could not type into {session}: {e}"));
        }
        let t0 = std::time::Instant::now();
        let outcome = crate::pi::submit_pi(
            &prefix,
            baseline,
            || tmux::capture(&pane),
            entries,
            || tmux::press_enter(&pane),
            || t0.elapsed().as_millis() as u64,
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        );
        Delivery::Typed { session, outcome, fallback: None }
    }

}

impl Adapter for Kimi {
    fn provider(&self) -> &'static Provider {
        provider::KIMI
    }

    fn installed(&self) -> Result<(), String> {
        crate::kimi::kimi_bin()
            .map(|_| ())
            .ok_or_else(|| "Kimi Code is not installed. Install it (https://www.kimi.com/code), then sign in with `kimi login`.".into())
    }

    /// `KIMI_CODE_TRUST_WORKSPACE=1` when the user's allowance covers this
    /// repo (`trust::kimi_launch_trust`): kimi then trusts the folder for
    /// THIS launch and writes no record of it. Otherwise nothing, and kimi
    /// asks — every place is a new folder to it.
    fn place_env(&self, wt: &str) -> Vec<(String, String)> {
        crate::trust::kimi_launch_trust(wt).env.map(|(k, v)| vec![(k.to_string(), v.to_string())]).unwrap_or_default()
    }

    /// The permission mode (`kimi::permissions`): `--yolo`, `--auto` or
    /// nothing, on every launch, resume included.
    fn place_flags(&self, _wt: &str) -> Vec<String> {
        crate::kimi::permission_flags(crate::kimi::permissions())
    }

    fn launch_args(&self, launch: &AiLaunch, _session: &str) -> LaunchArgs {
        let mut head = launch.place_flags.clone();
        head.extend(model_words(self.provider(), launch));
        LaunchArgs { head, tail: Vec::new() }
    }

    fn opener_in_argv(&self) -> bool {
        false
    }

    /// kimi's plan windows, read through kimi itself (`kimi_usage`: its own
    /// `kimi web`, never its token) — so the launch gate and the meter speak
    /// for kimi as they do for Claude and Codex.
    fn usage(&self) -> Option<Vec<crate::quota::Window>> {
        crate::quota::seam(self.provider().id, || windows_from_kimi(&crate::kimi_usage::read()))
    }

    fn resume_arg(&self, _cwd: &str) -> String {
        String::new() // `-S <id>`, resolved once and emitted by `prepare`
    }

    fn resume_display(&self) -> String {
        "-S <per place session>".into()
    }

    fn exact_resume(&self) -> bool {
        true
    }

    /// Hard refusal without the binary. A resume emits `-S '<id>'` for the
    /// session `ops::resume_plan` resolved — never `-c`, which picks the
    /// newest session for the DIRECTORY and so reopens a removed place's
    /// conversation when the slug is reused — and with none it launches
    /// fresh. A fresh launch takes the chosen model, else `[model] kimi`,
    /// else kimi's own `default_model`, which is the user's and is fine.
    fn prepare(&self, _p: &Project, _slug: &str, _wt: &str, launch: &mut AiLaunch) -> Result<(), Refusal> {
        kimi_prepare_in(launch, self.installed(), || crate::config::default_model(self.provider().id))?;
        crate::quota::gate(self, launch, crate::sysclock::now_epoch())
    }

    fn never_launched(&self, p: &Project, slug: &str) -> bool {
        !self.session_present(p, &p.place_dir(slug))
    }

    fn session_present(&self, _project: &Project, cwd: &str) -> bool {
        crate::kimi::current_session(cwd).is_some()
    }

    fn resume_target(&self, _project: &Project, cwd: &str) -> ResumeTarget {
        match crate::kimi::current_session(cwd) {
            Some(s) => ResumeTarget::Session(s.id),
            None => ResumeTarget::Nothing,
        }
    }

    fn may_resume(&self, project: &Project, cwd: &str) -> bool {
        self.session_present(project, cwd)
    }

    fn running_model(&self, _canonical: &str, path: &str) -> Option<String> {
        crate::kimi::running_model(path)
    }

    fn activity(&self, scan: &Scan, canonical: &str, path: &str) -> Option<Activity> {
        scan.panes.and_then(|p| crate::kimi::kimi_activity(p, canonical, path))
    }

    fn agents(&self, _scan: &Scan, path: &str, reading: Option<&Activity>) -> Vec<serde_json::Value> {
        reading
            .map(|x| {
                // How the place's last brief opener went (kimi takes it by
                // typing, so it can fail where argv cannot): an orchestrator
                // must be able to see "never delivered" without a doctor run.
                let slug = if path.contains("/.worktrees/") { path.rsplit('/').next().unwrap_or("") } else { "(main)" };
                let opener = crate::codex::git_common_dir(path).and_then(|g| crate::kimi::last_opener_line(&g, slug));
                serde_json::json!({
                    "provider": self.provider().id,
                    "state": x.state,
                    "tmux": x.session,
                    "last_done": x.last_done,
                    "model": self.running_model("", path),
                    "opener": opener,
                    // The mode the place's conversation is IN (its wire log's
                    // newest `permission.set_mode`), which a resume keeps
                    // whatever the host's setting says now.
                    "permissions": crate::kimi::current_session(path)
                        .and_then(|s| crate::kimi::session_mode(&s.wire()))
                        .map(crate::kimi::Permissions::as_str),
                })
            })
            .into_iter()
            .collect()
    }

    /// Type into kimi's composer and confirm it (`kimi::submit_kimi`): idle →
    /// a `turn.prompt` starting with the attributed header; mid-turn → kimi
    /// lists it as queued above the composer. Any modal is refused before a
    /// key is typed — the reading says `waiting` for one mid-turn, and the
    /// screen is checked again for one opened between turns.
    fn send(&self, req: &SendRequest) -> Delivery {
        if let Err(e) = may_type(self.provider().label, req.reading.state) {
            return Delivery::Refused(e);
        }
        // The opener helper types into this same composer; two writers would
        // interleave keystrokes into one line.
        if crate::kimi::opener_pending(req.path) {
            return Delivery::Refused(
                "kimi is still being handed its brief (the opener has not been typed yet) — wait until: idle, then send.".into(),
            );
        }
        let session = crate::kimi::session_for(req.panes, req.canonical);
        let Some(pane) = tmux::agent_pane(&session, req.path, req.exclude, self.provider().match_word) else {
            return Delivery::Refused(format!(
                "{session} has no pane running kimi in {}; send only types into this project's own kimi pane. \
                 Use report instead.",
                req.path
            ));
        };
        match tmux::capture(&pane).map(|s| crate::kimi::read_screen(&s)) {
            Some(crate::kimi::KimiScreen::Composer) => {}
            Some(crate::kimi::KimiScreen::Trust | crate::kimi::KimiScreen::Modal) => {
                return Delivery::Refused(
                    "kimi has a prompt open (an approval, a question, a picker or its folder-trust prompt) — \
                     typing would answer it. Answer it, or wait until: idle first."
                        .into(),
                )
            }
            _ => return Delivery::Refused(format!("kimi in {session} is not at its prompt yet; try again shortly.")),
        }
        let prefix = crate::kimi::send_prefix(req.typed);
        let baseline = crate::kimi::receipts(req.path, &prefix);
        if let Err(e) = tmux::send_literal(&pane, req.typed) {
            return Delivery::Refused(format!("could not type into {session}: {e}"));
        }
        let t0 = std::time::Instant::now();
        let outcome = crate::kimi::submit_kimi(
            &prefix,
            None,
            baseline,
            || tmux::capture(&pane),
            || crate::kimi::receipts(req.path, &prefix),
            || tmux::press_enter(&pane),
            || t0.elapsed().as_millis() as u64,
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        );
        Delivery::Typed { session, outcome, fallback: None }
    }
}

/// `Kimi::prepare` over what it reads (whether kimi is installed, the user's
/// `[model] kimi`), so a test drives it without touching the process env or
/// the user's config.
fn kimi_prepare_in(
    launch: &mut AiLaunch,
    installed: Result<(), String>,
    default_model: impl FnOnce() -> Option<String>,
) -> Result<(), Refusal> {
    installed.map_err(Refusal::Hard)?;
    if launch.resume {
        match launch.resume_id.as_deref().filter(|id| crate::kimi::valid_session_id(id)) {
            Some(id) => launch.cmd.push_str(&format!(" -S {}", shell_quote(id))),
            None => launch.resume = false,
        }
    }
    if !launch.resume && launch.model.is_none() {
        launch.model = default_model();
    }
    if let Some(m) = launch.model.as_deref() {
        crate::choice::validate_model(m).map_err(Refusal::Hard)?;
    }
    Ok(())
}

/// `claude_usage`'s rows as the shared shape.
///
/// Claude scopes some weekly buckets to a model (a "Fable" row). The reader
/// does not separate that out, so the bucket's own label IS the model name for
/// grading purposes — which is what keeps a Fable bucket from refusing an Opus
/// lane (`quota::worst_window`).
pub(crate) fn windows_from_claude(info: &crate::claude_usage::UsageInfo) -> Vec<crate::quota::Window> {
    info.limits()
        .iter()
        .map(|l| crate::quota::Window {
            label: l.label().to_string(),
            percent: l.percent(),
            severity: crate::quota::Severity::from_provider(l.severity()),
            resets_at: l.resets_at(),
            model: l.scoped_model().map(str::to_string),
            weekly: l.is_weekly(),
            grade: crate::quota::Grade::Provider,
        })
        .collect()
}

/// `codex_usage`'s rows as the shared shape. Codex's buckets are account-wide,
/// never model-scoped, so `model` is always `None`.
pub(crate) fn windows_from_codex(info: &crate::codex_usage::Info) -> Vec<crate::quota::Window> {
    info.limits()
        .iter()
        .map(|l| crate::quota::Window {
            label: l.bucket_label().to_string(),
            percent: l.percent(),
            severity: crate::quota::Severity::from_provider(l.severity()),
            resets_at: l.resets_at(),
            model: None,
            weekly: l.is_weekly(),
            // `codex_usage` grades the bare `usedPercent` at 80%.
            grade: crate::quota::Grade::Threshold(80),
        })
        .collect()
}

/// `kimi_usage`'s windows as the shared shape, for the launch gate. Only the
/// 5h and 7d windows: they roll over within a working day or week, as
/// Claude's session and weekly windows do. The month windows stay on the
/// meter and never refuse — graded by our 80% they would hold every kimi
/// launch for weeks. kimi reports only `usedRatio`, so the grade is ours.
pub(crate) fn windows_from_kimi(info: &crate::kimi_usage::Info) -> Vec<crate::quota::Window> {
    info.limits()
        .iter()
        .filter(|l| matches!(l.label(), "5h" | "7d"))
        .map(|l| crate::quota::Window {
            label: l.label().to_string(),
            percent: l.percent(),
            severity: crate::quota::Severity::from_provider(l.severity()),
            resets_at: l.resets_at(),
            model: None,
            weekly: l.is_weekly(),
            grade: crate::quota::Grade::Threshold(80),
        })
        .collect()
}

fn model_arg_value(model: String) -> Option<String> {
    Some(model).filter(|m| !m.is_empty())
}

/// Every harness's reading for one place, in registry order, from a probe scan
/// and a pane snapshot the caller already holds (so a caller asking about
/// several places pays for each once). Only harnesses that are there.
pub fn place_activities(
    project: &Project,
    slug: &str,
    path: &str,
    scan: &Scan,
) -> Vec<(&'static dyn Adapter, Activity)> {
    let canonical = project.session_name(slug);
    let panes = scan.panes.map(|p| project.place_panes(slug, p));
    let scan = &Scan { probes: scan.probes, panes: panes.as_deref() };
    ALL.iter().filter_map(|a| a.activity(scan, &canonical, path).map(|x| (*a, x))).collect()
}

// Bounds cover both paste conversion and lost Enter retries, without letting
// a changing or unreadable screen hold an MCP request forever.
pub(crate) const SEND_POLL_MS: u64 = 100;
pub(crate) const SEND_STABLE_MS: u64 = 300;
pub(crate) const SEND_VERIFY_MS: u64 = 1_000;
pub(crate) const SEND_TIMEOUT_MS: u64 = 8_000;
pub(crate) const SEND_ENTER_TRIES: usize = 3;

/// Poll only the live composer, so transcript animation cannot prevent a
/// settle. Every Enter (including retries) is gated by a fresh, recognized,
/// nonempty composer and the modal guard. Failed captures never authorize a
/// keypress or count as confirmation. Clock and I/O seams keep timing tests
/// deterministic; production uses exactly this loop.
pub fn submit_codex(
    mut capture: impl FnMut() -> Option<String>,
    mut enter: impl FnMut() -> Result<(), String>,
    now: impl Fn() -> u64,
    mut sleep: impl FnMut(u64),
) -> SendOutcome {
    use crate::codex::{composer_settled, composer_submitted, waiting_on_screen};
    let start = now();
    let mut previous = String::new();
    let mut stable_since = start;
    let mut tries = 0;
    let mut last_enter = None;
    loop {
        let time = now();
        if time.saturating_sub(start) >= SEND_TIMEOUT_MS {
            return SendOutcome::Unconfirmed;
        }
        if let Some(screen) = capture() {
            if waiting_on_screen(&screen) {
                return SendOutcome::Modal;
            }
            if tries > 0 && composer_submitted(&screen) {
                return SendOutcome::Submitted;
            }
            if !composer_settled(&previous, &screen) {
                stable_since = time;
            } else if time.saturating_sub(stable_since) >= SEND_STABLE_MS
                && last_enter.is_none_or(|at| time.saturating_sub(at) >= SEND_VERIFY_MS)
            {
                if tries == SEND_ENTER_TRIES {
                    return SendOutcome::Unconfirmed;
                }
                if let Err(e) = enter() {
                    return SendOutcome::EnterFailed(e);
                }
                tries += 1;
                last_enter = Some(time);
                stable_since = time;
            }
            previous = screen;
        } else {
            previous.clear();
            stable_since = time;
        }
        sleep(SEND_POLL_MS);
    }
}

/// The longest line typed into an agent: MCP `send`'s and serve's
/// `agent_send`'s bound. Typed input is a keystroke per byte, and a composer
/// is not a document; anything longer belongs in a message (`report`).
pub const LINE_MAX: usize = 4 * 1024;

/// The ONE rule for a line typed into an agent, MCP `send`'s and serve's
/// `agent_send`'s both: not empty, at most [`LINE_MAX`] bytes, no control
/// character (a newline would submit early, an ESC would drive the TUI), and
/// not starting with a character that makes a composer RUN something instead
/// of reading a message — `/` a command (`/logout`, `/clear`), `!` a shell,
/// `@` a file picker, `#` Claude's memory, which writes an instruction file.
/// A refusal says which, so the caller can fix it.
pub fn typed_line_ok(text: &str) -> Result<(), String> {
    typed_ok(text, LINE_MAX, false)
}

/// The rule for ANSWER text (`agent_answer_text`, the multi-select box fill):
/// [`typed_line_ok`]'s character rule (not empty, at most [`LINE_MAX`] bytes,
/// one line, no control or invisible format character) with ONE leading
/// character refused, `/`. An answer is not typed at the composer: it goes
/// into a field the prompt itself opened, where `!` is not a shell, `#` is not
/// memory and `@` is not (measured, see the fixtures' README) a file picker.
/// The composer keeps its own, wider rule; do not merge the two.
pub fn typed_answer_ok(text: &str) -> Result<(), String> {
    typed_chars_ok(text, LINE_MAX, false)?;
    if text.trim_start().starts_with('/') {
        return Err("text may not start with '/' — a slash command is not an answer".into());
    }
    Ok(())
}

/// The rule for the COMMAND of a `!` line (`agent_command` with the name `!`,
/// `slash::shell_line`): [`typed_line_ok`]'s character rule (not empty, one
/// line, no control or invisible format character, at most `max` bytes) and
/// no leading-character rule. Once Claude is in shell mode, `/ @ ! #` are the
/// shell's text: a pasted `!/clear`, `!# note`, `!!echo x` and `!ls @` open no
/// menu and change no mode (measured on 2.1.346, `claude-screen/2.1.346/bang/`).
/// The composer keeps [`typed_line_ok`]; do not merge the two.
pub fn typed_shell_ok(command: &str, max: usize) -> Result<(), String> {
    typed_chars_ok(command, max, false)
}

/// [`typed_answer_ok`] for the harness whose prompt the answer goes into.
/// Only Claude's three fields are MEASURED (2.1.331: the free-text row, a
/// preview question's notes, a permission prompt's amend field — `@ ! # /` all
/// insert text, no menu and no mode change). A field of any other harness
/// (Codex's question notes) is not, so there a leading `@ ! #` stays refused
/// with the composer's reason: its field may open a file picker or run a shell.
pub fn typed_answer_for(harness: &str, text: &str) -> Result<(), String> {
    typed_answer_ok(text)?;
    if harness != crate::provider::CLAUDE.id {
        if let Some(c) = text.trim_start().chars().next().filter(|c| matches!(c, '@' | '!' | '#')) {
            return Err(format!(
                "text may not start with '{c}' in an answer to {harness}'s prompt — that field is not measured, and may open a file picker or run something"
            ));
        }
    }
    Ok(())
}

/// The most a message may hold where line breaks are proved: measured whole,
/// byte for byte in the record, on Claude 2.1.318 and Codex 0.162.1. Anything
/// longer belongs in a file.
pub const MESSAGE_MAX: usize = 16 * 1024;

/// Whether `harness` is proved to take a message with line breaks: it holds
/// one unsent until Enter, and a later line that reads as a command stays text.
/// pi and kimi are not measured, so they stay one line.
pub fn line_breaks_proved(harness: &str) -> bool {
    harness == crate::provider::CLAUDE.id || harness == crate::provider::CODEX.id
}

/// What `agent_send` types into `harness`: `text` with CRLF and CR made LF, by
/// [`typed_line_ok`]'s rule with line breaks allowed, or, for a harness not
/// proved, by that rule unchanged. A tab, every other control and invisible
/// character, and a leading `/ @ ! #` are refused on either. Only the message's
/// FIRST non-blank line can run something, so a later line may start with one:
/// in the composer it is text (a later `@path` attaches the file, as `@` in the
/// middle of a line does).
pub fn typed_message(harness: &str, text: &str) -> Result<String, String> {
    if !line_breaks_proved(harness) {
        typed_line_ok(text)?;
        return Ok(text.to_string());
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    typed_ok(&text, MESSAGE_MAX, true)?;
    Ok(text)
}

/// [`typed_line_ok`]'s CHARACTER rule alone, for text that is stored and
/// shown, never typed (group chat's thread, `serve::sharethread`): not empty,
/// at most `max` bytes, line breaks kept (CRLF and CR made LF, as
/// [`typed_message`] does), and every other control character and every
/// [`INVISIBLE`] one refused, never stripped, so that a later "Use these"
/// cannot fail on content. A leading `/ @ ! #` is allowed: nothing types it.
pub fn shown_text_ok(text: &str, max: usize) -> Result<String, String> {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.trim().is_empty() {
        return Err("text is empty".into());
    }
    if text.len() > max {
        return Err(format!("text is {} bytes; a message may be up to {max}", text.len()));
    }
    if text.chars().any(|c| c.is_control() && c != '\n') {
        return Err("text contains a control character (tab, escape…); only line breaks are kept".into());
    }
    if let Some(c) = text.chars().find(|c| invisible(*c)) {
        return Err(format!(
            "text contains an invisible format character, U+{:04X} (a bidi control, a zero-width character or another \
             Unicode format or separator character): what a reader saw would differ from what was stored",
            c as u32
        ));
    }
    Ok(text)
}

/// What a client may send, for the remote `ok` frame (iOS's `SendCaps`). Only
/// what is measured: a harness's own entry wins over the host-wide values.
pub fn send_caps() -> serde_json::Value {
    let proved = serde_json::json!({ "line_breaks": true, "max_bytes": MESSAGE_MAX });
    serde_json::json!({
        "line_breaks": false,
        "max_bytes": LINE_MAX,
        "emoji_joiners": false,
        "harnesses": { crate::provider::CLAUDE.id: proved, crate::provider::CODEX.id: proved },
    })
}

fn typed_ok(text: &str, max: usize, line_breaks: bool) -> Result<(), String> {
    typed_chars_ok(text, max, line_breaks)?;
    if let Some(c) = text.trim_start().chars().next().filter(|c| matches!(c, '/' | '@' | '!' | '#')) {
        return Err(format!("text may not start with '{c}' — at an agent's prompt that runs something, it is not a message"));
    }
    Ok(())
}

/// The character rule shared by every typed text: empty, length, control and
/// invisible characters. No leading-character rule: that is the caller's.
fn typed_chars_ok(text: &str, max: usize, line_breaks: bool) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err("text is empty".into());
    }
    if text.len() > max {
        return Err(if line_breaks {
            format!("text is {} bytes; a message typed into an agent may be up to {max}", text.len())
        } else {
            format!("text is {} bytes; a line typed into an agent may be up to {max}", text.len())
        });
    }
    if text.chars().any(|c| c.is_control() && !(line_breaks && c == '\n')) {
        return Err(if line_breaks {
            "text contains a control character (tab, escape…); only line breaks are typed".into()
        } else {
            "text contains a control character (newline, tab, escape…); only ONE line is typed".into()
        });
    }
    if let Some(c) = text.chars().find(|c| invisible(*c)) {
        return Err(format!(
            "text contains an invisible format character, U+{:04X} (a bidi control, a zero-width character or another \
             Unicode format or separator character): what the agent read would differ from what was shown",
            c as u32
        ));
    }
    Ok(())
}

/// Unicode category Cf — every bidi control (U+202A–U+202E, U+2066–U+2069,
/// U+200E/U+200F, U+061C), the zero-width joiner and non-joiner, the BOM, the
/// tags and the rest — and Zl/Zp, the line and paragraph separators that
/// render as breaks: 172 code points, generated from Python's `unicodedata`
/// 16.0.0. Any of them in a typed line makes what an agent reads differ from
/// what a person saw (Trojan Source), so [`typed_line_ok`] refuses them all.
const INVISIBLE: &[(u32, u32)] = &[
    (0x00AD, 0x00AD), (0x0600, 0x0605), (0x061C, 0x061C), (0x06DD, 0x06DD), (0x070F, 0x070F), (0x0890, 0x0891),
    (0x08E2, 0x08E2), (0x180E, 0x180E), (0x200B, 0x200F), (0x2028, 0x202E), (0x2060, 0x2064), (0x2066, 0x206F),
    (0xFEFF, 0xFEFF), (0xFFF9, 0xFFFB), (0x110BD, 0x110BD), (0x110CD, 0x110CD), (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A), (0xE0001, 0xE0001), (0xE0020, 0xE007F),
];

/// One of [`INVISIBLE`]'s characters. `turns`' tool-call summaries remove
/// the same set, where a typed line refuses it.
pub fn invisible(c: char) -> bool {
    let c = c as u32;
    INVISIBLE.iter().any(|&(lo, hi)| (lo..=hi).contains(&c))
}

/// Whether a harness in `state` may be typed into. Only one that is running
/// and not stopped on someone: `Waiting` means a modal is up and would take the
/// keys as its answer — Codex's approval ("Yes, proceed" is highlighted), pi's
/// project-trust prompt (**Trust** is highlighted, so one Enter lets the repo
/// run its own extensions inside pi) — `None` means the harness has exited
/// and the pane is a shell, and `Unknown` that nobody can say what the pane
/// is running, so keys could land anywhere.
pub(crate) fn may_type(label: &str, state: State) -> Result<(), String> {
    match state {
        State::Busy | State::Idle => Ok(()),
        State::Waiting => Err(format!(
            "{label} is waiting on you (an approval, a question or a trust prompt) — typing would \
             answer it. Answer it, or wait until: idle first."
        )),
        State::None => Err(format!("{label} is not running there (its pane is back at a shell). Use report.")),
        State::Unknown => Err(format!(
            "what runs there is not a {label} this place launched (a program typed into its pane), \
             and send types only into an agent it launched. Use report."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A refused Codex launch's retry names the model and effort it was asked
    /// for: `open` alone starts the configured ones, and the 2026-12-12 retry
    /// would have dropped `astra` at `xhigh`. Quoted like any other word.
    #[test]
    fn a_trust_retry_carries_the_model_and_effort_asked_for() {
        let mut l = AiLaunch::plain("codex");
        assert_eq!(trust_retry("concepts", &l), "worktrees open 'concepts' --ai codex");
        (l.model, l.effort) = (Some("astra".into()), Some("xhigh".into()));
        assert_eq!(trust_retry("concepts", &l), "worktrees open 'concepts' --ai codex --model 'astra' --effort 'xhigh'");
        l.model = Some("it's".into());
        assert_eq!(trust_retry("feat-x", &l), "worktrees open 'feat-x' --ai codex --model 'it'\\''s' --effort 'xhigh'");
        assert_eq!(trust_retry("(main)", &l), "launch again");
    }

    /// The rule both `send`s type by refuses what would make the line an
    /// agent READS differ from the one a person SAW (Trojan Source, CVE-2021-
    /// 42574): every bidi control, every zero-width and other invisible format
    /// character (Unicode category Cf), and the line and paragraph separators
    /// that render as breaks — named in the refusal. Visible text in any
    /// script passes.
    /// The one rule, widened only where measured: CRLF and CR become LF, every
    /// other control and invisible character stays out, and only the FIRST
    /// non-blank line can run something.
    #[test]
    fn a_message_takes_line_breaks_only_where_they_are_proved() {
        for h in ["claude", "codex"] {
            assert_eq!(typed_message(h, "a\r\nb\rc\nd").unwrap(), "a\nb\nc\nd", "{h}");
            assert_eq!(typed_message(h, "ask\n/clear\n!ls\n#x\n@f").unwrap(), "ask\n/clear\n!ls\n#x\n@f", "{h}: a later line is text");
            for (bad, why) in [
                ("a\tb", "control"), ("a\nb\u{1b}[A", "control"), ("a\n\u{7f}", "control"), ("a\u{85}b", "control"),
                ("a\nb\u{202E}", "invisible"), ("a\u{2028}b", "invisible"), ("a\u{200D}b", "invisible"),
                ("/clear\nx", "start with '/'"), ("\n\n  @f\nx", "start with '@'"), ("\r\n!ls", "start with '!'"), ("#x\ny", "start with '#'"),
                ("\n \r\n", "empty"),
            ] {
                let e = typed_message(h, bad).unwrap_err();
                assert!(e.contains(why), "{h} {bad:?}: {e}");
            }
            assert!(typed_message(h, &"x".repeat(MESSAGE_MAX)).is_ok());
            assert!(typed_message(h, &"x".repeat(MESSAGE_MAX + 1)).unwrap_err().contains("16384"));
        }
        for h in ["pi", "kimi", "nobody"] {
            assert!(typed_message(h, "a\nb").unwrap_err().contains("ONE line"), "{h}");
            assert!(typed_message(h, &"x".repeat(LINE_MAX + 1)).unwrap_err().contains("4096"), "{h}");
            assert_eq!(typed_message(h, "one").unwrap(), "one");
        }
        assert!(typed_line_ok("a\nb").unwrap_err().contains("ONE line"), "MCP send stays one line");
    }

    /// iOS's `SendCaps`, and what the rule above really does.
    #[test]
    fn send_caps_state_what_the_rule_does() {
        let c = send_caps();
        assert_eq!(c, serde_json::json!({
            "line_breaks": false, "max_bytes": 4096, "emoji_joiners": false,
            "harnesses": {
                "claude": { "line_breaks": true, "max_bytes": 16384 },
                "codex": { "line_breaks": true, "max_bytes": 16384 },
            },
        }));
        assert!(typed_line_ok("\u{1F468}\u{200D}\u{1F469}").is_err(), "emoji_joiners: false is true of the rule");
        for (h, v) in c["harnesses"].as_object().unwrap() {
            assert_eq!(v["line_breaks"], true);
            assert!(line_breaks_proved(h) && typed_message(h, "a\nb").is_ok());
        }
    }

    #[test]
    fn a_typed_line_carries_no_invisible_characters() {
        for (c, name) in [
            ('\u{202A}', "U+202A"), ('\u{202B}', "U+202B"), ('\u{202C}', "U+202C"), ('\u{202D}', "U+202D"),
            ('\u{202E}', "U+202E"), ('\u{2066}', "U+2066"), ('\u{2067}', "U+2067"), ('\u{2068}', "U+2068"),
            ('\u{2069}', "U+2069"), ('\u{200E}', "U+200E"), ('\u{200F}', "U+200F"), ('\u{061C}', "U+061C"),
            ('\u{200B}', "U+200B"), ('\u{200C}', "U+200C"), ('\u{200D}', "U+200D"), ('\u{2060}', "U+2060"),
            ('\u{FEFF}', "U+FEFF"), ('\u{00AD}', "U+00AD"), ('\u{2028}', "U+2028"), ('\u{2029}', "U+2029"),
            ('\u{FFF9}', "U+FFF9"), ('\u{E0041}', "U+E0041"), ('\u{1D173}', "U+1D173"),
        ] {
            let err = typed_line_ok(&format!("approve{c}d")).unwrap_err();
            assert!(err.contains("invisible") && err.contains(name), "{name}: {err}");
        }
        assert_eq!(INVISIBLE.iter().map(|(lo, hi)| hi - lo + 1).sum::<u32>(), 172, "unicodedata 16.0.0's Cf + Zl + Zp");
        for fine in ["plain", "naïve café", "مرحبا بالعالم", "日本語のテキスト", "a → b", "emoji 🙂 ok", "x".repeat(LINE_MAX).as_str()] {
            assert_eq!(typed_line_ok(fine), Ok(()), "{fine:?}");
        }
    }

    /// An answer goes into a field the prompt opened, not the composer: only a
    /// leading `/` is refused; the character rule is the composer's.
    #[test]
    fn an_answer_may_start_with_a_symbol_but_not_a_slash() {
        for fine in ["#2. Also, let's use the prefix ot instead of go.", "!important", "@here", "- item", "* item", "2. two", "  #indented"] {
            assert_eq!(typed_answer_ok(fine), Ok(()), "{fine:?}");
            assert_eq!(typed_answer_for("claude", fine), Ok(()), "{fine:?} for claude");
            assert!(typed_line_ok(fine).is_ok() == !fine.trim_start().starts_with(['#', '!', '@']), "the composer's rule is untouched: {fine:?}");
        }
        for lead in ["/clear", "  /logout", "/"] {
            assert!(typed_answer_ok(lead).unwrap_err().contains("may not start with '/'"), "{lead:?}");
        }
        for (bad, why) in [("two\nlines", "ONE line"), ("a\tb", "control character"), ("bidi \u{202E}x", "invisible"), ("  ", "empty")] {
            assert!(typed_answer_ok(bad).unwrap_err().contains(why), "{bad:?}");
        }
        assert!(typed_answer_ok(&"x".repeat(LINE_MAX + 1)).unwrap_err().contains("4096"));
        assert_eq!(typed_answer_ok(&"x".repeat(LINE_MAX)), Ok(()));
        // Only Claude's fields are measured; another harness keeps `@ ! #` refused.
        for lead in ["#2. x", "!x", "@x"] {
            let e = typed_answer_for("codex", lead).unwrap_err();
            assert!(e.contains("not measured"), "{lead:?}: {e}");
        }
        assert_eq!(typed_answer_for("codex", "- item"), Ok(()));
        assert!(typed_answer_for("codex", "/x").unwrap_err().contains("'/'"));
    }

    #[test]
    fn registry_and_adapters_line_up() {
        let ids: Vec<&str> = ALL.iter().map(|a| a.provider().id).collect();
        assert_eq!(ids, provider::ids(), "one adapter per registry row, in registry order");
        assert_eq!(default_adapter().provider().id, "claude");
    }

    #[test]
    fn resume_words_are_the_registry_strings_they_replace() {
        assert_eq!(CLAUDE.resume_arg("/w"), "-r");
        assert_eq!(CODEX.resume_arg("/w"), "");
        // pi resumes an EXACT session: no words, and no user override either.
        assert_eq!(PI.resume_arg("/w"), "");
        assert!(PI.exact_resume() && !CLAUDE.exact_resume() && CODEX.exact_resume());
        assert_eq!(crate::ops::resume_command("pi", "/w"), "pi", "no trailing space into argv");
        // Settings' display default is never a session id derived from "".
        assert_eq!(CLAUDE.resume_display(), "-r");
        assert_eq!(PI.resume_display(), "--session-id <per place>");
        assert!(!PI.resume_display().contains("place-"), "not a derived id");
    }

    /// Every pi worktrees starts loads the SAME model-hosts extension: the
    /// pane's launch, its resume (without it a session on one of worktrees'
    /// models silently resumes on another, pi 1.5.0) and `--list-models`.
    #[test]
    fn a_pi_launch_its_resume_and_the_catalog_carry_the_same_hosts_extension() {
        let ext = crate::pimodels::ext_args();
        assert_eq!(ext.len(), 2, "materialized under test: {ext:?}");
        assert_eq!(ext[0], "-e");
        let word = format!("-e {}", shell_quote(&ext[1]));
        let mut l = AiLaunch::plain("pi");
        l.place_flags = PI.place_flags("/tmp/w");
        l.model = Some("box/qwen3:8b".into());
        let launch = l.launch_cmd("p-feat~agent~pi");
        assert!(launch.starts_with(&format!("pi {word} --session-dir ")), "{launch}");
        l.resume = true;
        let resume = l.launch_cmd("p-feat~agent~pi");
        assert!(resume.starts_with(&format!("pi {word} --session-dir ")) && !resume.contains("--model"), "{resume}");
        let list = crate::pimodels::pi_command_for(std::path::Path::new("pi"), true);
        let args: Vec<String> = list.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ext, "--list-models gets the same -e");
        let auth = crate::pimodels::pi_command_for(std::path::Path::new("pi"), false);
        assert_eq!(auth.get_args().count(), 0, "auth check ignores -e, and -e before `auth` is a parse error");
    }

    /// The launch a place's pi gets, and the resume: identical but for
    /// `--model`, which a resume never carries (pi reopens a session on its
    /// own model, and a `--model` would write a `model_change` into it).
    #[test]
    fn a_pi_launch_names_its_session_dir_trust_id_and_model_and_a_resume_drops_the_model() {
        let mut l = AiLaunch::plain("pi");
        l.place_flags = vec![
            "--session-dir".into(),
            "'/h/.pi/agent/sessions/--w--'".into(),
            "--no-approve".into(),
            "--session-id".into(),
            "'p-feat-abc123-g2'".into(),
        ];
        l.model = Some("lm-studio/qwen3.6-27b".into());
        l.opener = Some(crate::ops::BRIEF_OPENER.into());
        assert_eq!(
            l.launch_cmd("p-feat~agent~pi"),
            "pi --session-dir '/h/.pi/agent/sessions/--w--' --no-approve --session-id 'p-feat-abc123-g2' \
             --model 'lm-studio/qwen3.6-27b' 'Read .planning/brief.md and begin.'"
        );
        l.resume = true;
        l.opener = None;
        assert_eq!(
            l.launch_cmd("p-feat~agent~pi"),
            "pi --session-dir '/h/.pi/agent/sessions/--w--' --no-approve --session-id 'p-feat-abc123-g2'"
        );
        assert_eq!(PI.provider().name_arg, None, "pi's --name is a label, not an address");
    }

    /// kimi takes no prompt word, so its opener never reaches argv (a helper
    /// types it); a fresh launch names its model, a resume names its exact
    /// session and no model.
    #[test]
    fn a_kimi_launch_carries_no_opener_and_resumes_its_exact_session() {
        let mut l = AiLaunch::plain("kimi");
        l.model = Some("kimi-code/k3".into());
        l.opener = Some(crate::ops::BRIEF_OPENER.into());
        assert_eq!(l.launch_cmd("p-feat~agent~kimi"), "kimi -m 'kimi-code/k3'");
        assert!(!KIMI.opener_in_argv() && CLAUDE.opener_in_argv() && CODEX.opener_in_argv() && PI.opener_in_argv());
        let mut r = AiLaunch::plain("kimi");
        r.resume = true;
        r.model = Some("kimi-code/k3".into());
        r.resume_id = Some("session_c8ce7b2e-8f8a-4cd2-88e8-c0ca9bbbbf5e".into());
        kimi_prepare_in(&mut r, Ok(()), || panic!("a resume never asks for a default model")).unwrap();
        assert_eq!(r.launch_cmd("p-feat~agent~kimi"), "kimi -S 'session_c8ce7b2e-8f8a-4cd2-88e8-c0ca9bbbbf5e'");
        // An id that is not kimi's shape never reaches argv: it launches fresh.
        let mut bad = AiLaunch::plain("kimi");
        bad.resume = true;
        bad.resume_id = Some("x'; touch /tmp/PWNED".into());
        kimi_prepare_in(&mut bad, Ok(()), || Some("kimi-code/k3".into())).unwrap();
        assert!(!bad.resume);
        assert!(!bad.launch_cmd("s").contains("-S"), "{}", bad.launch_cmd("s"));
        assert_eq!(bad.model.as_deref(), Some("kimi-code/k3"), "a fresh launch takes the user's default");
        // Not installed: refused before anything else.
        let mut none = AiLaunch::plain("kimi");
        assert!(matches!(kimi_prepare_in(&mut none, Err("missing".into()), || None), Err(Refusal::Hard(_))));
        assert_eq!(KIMI.resume_arg("/w"), "");
        assert!(KIMI.exact_resume());
        assert_eq!(KIMI.resume_display(), "-S <per place session>");
        assert_eq!(KIMI.provider().name_arg, None);
    }

    /// The permission mode rides every kimi launch as one flag, resume
    /// included (kimi takes `--yolo` with `-S <id>`; measured on 2.8.1), and
    /// Always Ask adds nothing because kimi has no flag for it.
    #[test]
    fn a_kimi_launch_carries_its_permission_mode() {
        use crate::kimi::Permissions;
        let with = |p: Option<Permissions>, resume: bool| {
            crate::kimi::set_permissions_override(p);
            let mut l = AiLaunch::plain("kimi");
            l.place_flags = KIMI.place_flags("/w");
            if resume {
                l.resume = true;
                l.resume_id = Some("session_c8ce7b2e-8f8a-4cd2-88e8-c0ca9bbbbf5e".into());
                kimi_prepare_in(&mut l, Ok(()), || None).unwrap();
            }
            l.launch_cmd("p-feat~agent~kimi")
        };
        assert_eq!(with(Some(Permissions::AskWhenNeeded), false), "kimi --yolo");
        assert_eq!(with(Some(Permissions::NeverAsk), false), "kimi --auto");
        assert_eq!(with(Some(Permissions::Ask), false), "kimi");
        assert_eq!(with(Some(Permissions::AskWhenNeeded), true), "kimi --yolo -S 'session_c8ce7b2e-8f8a-4cd2-88e8-c0ca9bbbbf5e'");
        crate::kimi::set_permissions_override(None);
    }

    fn kimi_info(json: &str) -> crate::kimi_usage::Info {
        crate::kimi_usage::normalize(&serde_json::from_str(json).unwrap(), 1)
    }

    /// #511 review: kimi reports only `usedRatio`, and a month window graded
    /// by OUR 80% refused every kimi launch for weeks. Only the windows that
    /// roll over within a working day or week (5h, 7d) may gate.
    #[test]
    fn a_kimi_month_window_at_95_percent_refuses_nothing() {
        let info = kimi_info(r#"{"data":{"kind":"ok","quota":{"usages":{"limit5h":{"usedRatio":0.1},"monthTotal":{"usedRatio":0.95},"monthCode":{"usedRatio":0.95}}}}}"#);
        let windows = windows_from_kimi(&info);
        let policy = crate::quota::Policy::default();
        assert_eq!(crate::quota::worst_window(&windows, None, 1, &policy), None, "{windows:?}");
        // …while a 5h window at 95% still does.
        let hot = kimi_info(r#"{"data":{"kind":"ok","quota":{"usages":{"limit5h":{"usedRatio":0.95}}}}}"#);
        assert!(crate::quota::worst_window(&windows_from_kimi(&hot), None, 1, &policy).is_some());
    }

    #[test]
    fn kimi_windows_map_with_their_weekly_flag_and_our_grade() {
        let info = kimi_info(r#"{"data":{"kind":"ok","quota":{"usages":{"limit5h":{"usedRatio":0.5},"limit7d":{"usedRatio":0.5},"monthTotal":{"usedRatio":0.5},"monthCode":{"usedRatio":0.5}}}}}"#);
        let got: Vec<(String, bool)> = windows_from_kimi(&info).into_iter().map(|w| (w.label, w.weekly)).collect();
        assert_eq!(got, vec![("5h".to_string(), false), ("7d".to_string(), true)]);
    }

    /// Codex is launched inline, fresh and resumed alike, so its transcript
    /// lands in tmux history where the app's wheel can scroll it — and a user
    /// whose own command already says so does not get the flag twice.
    #[test]
    fn codex_runs_inline_on_launch_and_resume() {
        // Whole words: twice is a hard clap error (exit 2, "cannot be used
        // multiple times"), so the guard is load-bearing — and it must match
        // the WORD, or a value merely containing it suppresses the flag.
        let once = |cmd: &str| cmd.split_whitespace().filter(|w| *w == "--no-alt-screen").count();
        let fresh = AiLaunch::plain("codex").launch_cmd("p-feat");
        assert_eq!(once(&fresh), 1, "{fresh}");
        // `resume <uuid>`, not `resume --last`: nothing produces `--last` any
        // more (`Codex::resume_arg` is empty and `prepare` emits the id).
        let mut resumed = AiLaunch::plain("codex resume '019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77'");
        resumed.resume = true;
        let r = resumed.launch_cmd("p-feat");
        assert_eq!(once(&r), 1, "{r}");
        let (flag, sub) = (r.find("--no-alt-screen").unwrap(), r.find(" resume '").unwrap());
        assert!(flag < sub, "before the subcommand: {r}");
        let lookalike = AiLaunch::plain("codex -c x=--no-alt-screen-ish").launch_cmd("p-feat");
        assert_eq!(once(&lookalike), 1, "{lookalike}");
        for own in ["codex --no-alt-screen", "codex --no-alt-screen resume '019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77'"] {
            let c = AiLaunch::plain(own).launch_cmd("p-feat");
            assert_eq!(once(&c), 1, "{c}");
        }
        assert!(!AiLaunch::plain("claude").launch_cmd("p").contains("--no-alt-screen"));
    }

    /// `--model` reaches claude and codex through their registry `model_arg`,
    /// only when chosen and never on a resume — and with none chosen their
    /// launch is byte-identical to before.
    #[test]
    fn a_chosen_model_reaches_claude_and_codex_and_nothing_changes_without_one() {
        let mut c = AiLaunch::plain("claude");
        assert_eq!(c.launch_cmd("s"), "claude --name 's'");
        c.model = Some("opus".into());
        assert_eq!(c.launch_cmd("s"), "claude --model 'opus' --name 's'");
        let mut r = AiLaunch::plain("claude -r");
        r.model = Some("opus".into());
        r.resume = true;
        assert_eq!(r.launch_cmd("s"), "claude -r --name 's'");
        let mut x = AiLaunch::plain("codex");
        x.model = Some("gpt-5-codex".into());
        assert!(x.launch_cmd("s").ends_with(" -m 'gpt-5-codex'"), "{}", x.launch_cmd("s"));
        let mut xr = AiLaunch::plain("codex resume '019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77'");
        xr.model = Some("gpt-5-codex".into());
        xr.resume = true;
        assert!(!xr.launch_cmd("s").contains(" -m "), "{}", xr.launch_cmd("s"));
        assert!(xr.launch_cmd("s").ends_with("resume '019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77'"));
    }

    /// `resume` set with no id resolved must launch FRESH.
    ///
    /// This is the branch the review found untested, and it is the one that
    /// matters: the alternative a reasonable person reaches for is
    /// `resume --last`, which filters by `repository_cwd_filter` and so
    /// matches the primary root AND every linked worktree — i.e. it attaches
    /// to whichever sibling place or (main) was touched most recently. The
    /// old shape re-derived the id inside `prepare`, which no caller could
    /// make fail, so swapping this branch for `--last` left every test green.
    ///
    /// It is reachable: the app's `(main)` path builds its own launch without
    /// going through `cmd_open`, and any resolved id can go stale between the
    /// caller's walk and the launch.
    #[test]
    fn codex_resume_without_a_resolved_session_launches_fresh() {
        let p = Project::for_test("/repo");
        let mut l = AiLaunch::plain("codex");
        l.resume = true;
        // `force` short-circuits `quota::gate`, keeping the LIVE Codex usage
        // probe (a `codex app-server` spawn) out of a test about resume. #358's
        // review: no unit test may touch the network or the keychain. It skips
        // `codextrust` too, which would read the machine's Codex config.
        l.force = true;
        l.resume_id = None;
        let before = l.cmd.clone();
        CODEX.prepare(&p, "feat", "/repo/.worktrees/feat", &mut l).unwrap();
        assert_eq!(l.cmd, before, "no resume words may be appended without an id");
        assert!(!l.resume, "the launch must stop calling itself a resume");
        assert!(!l.launch_cmd("s").contains("resume"), "{}", l.launch_cmd("s"));
    }

    fn models_174() -> Vec<crate::codexmodels::CodexModel> {
        crate::codexmodels::parse(include_str!("../tests/fixtures/codex-models/0.174.0/models_cache.json"))
    }

    /// The incident: `astra` is a family word, not a slug. It resolves from
    /// Codex's own list, is announced, and lands in argv as the slug.
    #[test]
    fn a_codex_family_word_resolves_before_it_reaches_argv() {
        let cat = models_174();
        let mut l = AiLaunch::plain("codex");
        l.model = Some("astra".into());
        codex_choices(&mut l, &cat, None).unwrap();
        let slug = l.model.clone().unwrap();
        assert!(slug.ends_with("-astra") && slug != "astra", "{slug}");
        assert!(l.notes[0].starts_with("astra → "), "{:?}", l.notes);
        assert!(l.launch_cmd("s").contains(&format!("--model {slug}")) || l.launch_cmd("s").contains(&slug), "{}", l.launch_cmd("s"));
        let mut bad = AiLaunch::plain("codex");
        bad.model = Some("nonesuch".into());
        assert!(codex_choices(&mut bad, &cat, None).unwrap_err().contains("Offered:"));
    }

    #[test]
    fn a_codex_resume_keeps_its_threads_model_and_effort_rides_as_a_c_flag() {
        let cat = models_174();
        let mut l = AiLaunch::plain("codex");
        l.resume = true;
        l.model = Some("nonesuch".into());
        l.effort = Some("high".into());
        codex_choices(&mut l, &cat, Some("gpt-6.2-sol".into())).unwrap();
        assert_eq!(l.model.as_deref(), Some("nonesuch"), "a resume does not re-resolve");
        let cmd = l.launch_cmd("s");
        assert!(cmd.contains("-c 'model_reasoning_effort=high'"), "{cmd}");
        let mut bogus = AiLaunch::plain("codex");
        bogus.effort = Some("ultra".into());
        assert!(codex_choices(&mut bogus, &cat, Some("gpt-6-luna".into())).unwrap_err().contains("offers effort"));
    }

    #[test]
    fn claude_takes_effort_as_its_own_flag_and_only_a_known_level() {
        let mut l = AiLaunch::plain("claude");
        l.effort = Some("xhigh".into());
        assert!(l.launch_cmd("s").contains("--effort 'xhigh'"), "{}", l.launch_cmd("s"));
        l.effort = Some("bogus".into());
        assert!(!l.launch_cmd("s").contains("--effort"), "an unknown level never reaches claude");
    }

    /// The trust `-c` rides on a Codex launch only for an allowed repo, quoted
    /// as ONE shell word (a path with a space or a dot in it), and resume keeps it.
    #[test]
    fn codex_launch_args_carry_the_trust_override_only_for_an_allowed_repo() {
        use crate::trust::codex_launch_trust_for as t;
        let root = "/private/tmp/my repo.v2";
        let launch = |allowed: bool, resume: bool| {
            let mut l = AiLaunch::plain("codex");
            l.place_flags = with_trust_flags(vec!["--sandbox".into()], &t(Some(root), allowed));
            if resume {
                l.cmd.push_str(" resume 'abc'");
            }
            l.launch_cmd("s")
        };
        let off = launch(false, false);
        assert!(!off.contains("trust_level") && !off.contains("projects="), "{off}");
        for resume in [false, true] {
            let on = launch(true, resume);
            assert!(
                on.contains(r#"-c 'projects={"/private/tmp/my repo.v2"={trust_level="trusted"}}'"#),
                "one quoted word, path intact: {on}"
            );
            assert_eq!(on.matches("trust_level").count(), 1, "{on}");
            assert!(on.contains("--sandbox"), "the permission flags stay: {on}");
        }
        // An unspellable path adds nothing (the launch was refused before this).
        assert_eq!(with_trust_flags(Vec::new(), &t(Some("/r\"x"), true)), Vec::<String>::new());
    }

    /// …and with one, it is emitted quoted, exactly once.
    #[test]
    fn codex_resume_emits_the_resolved_session() {
        let p = Project::for_test("/repo");
        let mut l = AiLaunch::plain("codex");
        l.resume = true;
        // `force` short-circuits `quota::gate`, keeping the LIVE Codex usage
        // probe (a `codex app-server` spawn) out of a test about resume. #358's
        // review: no unit test may touch the network or the keychain. It skips
        // `codextrust` too, which would read the machine's Codex config.
        l.force = true;
        l.resume_id = Some("019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77".into());
        CODEX.prepare(&p, "feat", "/repo/.worktrees/feat", &mut l).unwrap();
        assert_eq!(l.cmd, "codex resume '019699ff-7c1a-7a30-9f0e-2b4e8d1c5a77'");
        assert!(l.resume, "still a resume");
    }

    /// The agent restart resumes the probe's own conversation: `--resume
    /// '<sessionId>'` after `--name`, never bare `-r` (Claude's picker), and
    /// never a value that is not a UUID.
    #[test]
    fn claude_resume_with_an_id_names_the_exact_session() {
        let mut l = AiLaunch::plain("claude");
        l.resume = true;
        l.resume_id = Some("beba5e74-3ece-4f92-b5c6-72da058fca41".into());
        assert_eq!(
            l.launch_cmd("wt-restart-claude"),
            "claude --name 'wt-restart-claude' --resume 'beba5e74-3ece-4f92-b5c6-72da058fca41'"
        );
        assert!(!l.launch_cmd("s").contains(" -r"), "never the picker");
        l.resume_id = Some("x'; touch /tmp/PWNED".into());
        assert_eq!(l.launch_cmd("s"), "claude --name 's'", "a non-UUID id is dropped, not quoted in");
        l.resume_id = Some("beba5e74-3ece-4f92-b5c6-72da058fca41".into());
        l.resume = false;
        assert_eq!(l.launch_cmd("s"), "claude --name 's'", "an id without resume is a fresh launch");
    }

    #[test]
    fn launch_args_split_head_and_tail() {
        let plain = AiLaunch::plain("claude");
        assert_eq!(
            CLAUDE.launch_args(&plain, "p-feat"),
            LaunchArgs { head: vec![], tail: vec!["--name".into(), "'p-feat'".into()] }
        );
        assert_eq!(CLAUDE.launch_args(&plain, ""), LaunchArgs::default(), "an unnamed launch gets no --name");
        let mut codex = AiLaunch::plain("codex");
        codex.place_flags = vec!["--sandbox".into(), "workspace-write".into()];
        let a = CODEX.launch_args(&codex, "p-feat");
        assert!(a.tail.is_empty(), "codex takes no --name");
        assert_eq!(&a.head[..2], &["-c".to_string(), "forced_login_method=chatgpt".to_string()]);
        assert_eq!(&a.head[4..], &["--no-alt-screen".to_string(), "--sandbox".to_string(), "workspace-write".to_string()]);
        assert!(ALL.iter().all(|a| a.launch_env(&plain).is_empty()), "no harness needs launch env yet");
        assert_eq!(default_adapter().provider().id, "claude", "pi is never the default");
    }

    const SEND_EMPTY: &str =
        include_str!("../tests/fixtures/codex-send/empty.txt");
    const SEND_TYPED: &str =
        include_str!("../tests/fixtures/codex-send/typed.txt");
    const SEND_PASTED: &str =
        include_str!("../tests/fixtures/codex-send/pasted.txt");
    const SEND_MODAL: &str = "  Press enter to confirm or esc to cancel\n";

    #[test]
    fn send_waits_for_conversion_and_retries_a_lost_enter() {
        use std::cell::{Cell, RefCell};
        let clock = Cell::new(0);
        let presses = RefCell::new(Vec::new());
        let outcome = submit_codex(
            || {
                Some(
                    if presses.borrow().len() >= 2 {
                        SEND_EMPTY
                    } else if clock.get() < 200 {
                        SEND_EMPTY
                    } else if clock.get() < 400 {
                        SEND_TYPED
                    } else {
                        SEND_PASTED
                    }
                    .into(),
                )
            },
            || {
                presses.borrow_mut().push(clock.get());
                Ok(())
            },
            || clock.get(),
            |ms| clock.set(clock.get() + ms),
        );
        assert_eq!(outcome, SendOutcome::Submitted);
        assert_eq!(*presses.borrow(), vec![700, 1700]);
    }

    #[test]
    fn send_review_busy_input_queues_and_confirms_without_retry() {
        use std::cell::Cell;
        for (typed, queued) in [
            (include_str!("../tests/fixtures/codex-send/review-busy-typed.txt"),
             include_str!("../tests/fixtures/codex-send/review-busy-queued.txt")),
            (include_str!("../tests/fixtures/codex-send/busy-no-status-typed.txt"),
             include_str!("../tests/fixtures/codex-send/busy-no-status-queued.txt")),
        ] {
            let clock = Cell::new(0);
            let presses = Cell::new(0);
            let outcome = submit_codex(
                || Some(if presses.get() == 0 {
                    typed
                } else {
                    queued
                }.into()),
                || { presses.set(presses.get() + 1); Ok(()) },
                || clock.get(), |ms| clock.set(clock.get() + ms),
            );
            assert_eq!(outcome, SendOutcome::Submitted);
            assert_eq!(presses.get(), 1);
        }
    }

    #[test]
    fn send_stuck_paste_is_bounded_and_unknown_screens_never_confirm() {
        use std::cell::Cell;
        for screen in [Some(SEND_PASTED), Some(SEND_EMPTY), Some(""), None] {
            let clock = Cell::new(0);
            let presses = Cell::new(0);
            let outcome = submit_codex(
                || screen.map(str::to_string),
                || {
                    presses.set(presses.get() + 1);
                    Ok(())
                },
                || clock.get(),
                |ms| clock.set(clock.get() + ms),
            );
            assert_eq!(outcome, SendOutcome::Unconfirmed);
            assert_eq!(
                presses.get(),
                if screen == Some(SEND_PASTED) { 3 } else { 0 }
            );
            assert!(clock.get() <= SEND_TIMEOUT_MS);
        }
        let clock = Cell::new(0);
        let presses = Cell::new(0);
        assert_eq!(
            submit_codex(
                || if presses.get() == 0 {
                    Some(SEND_TYPED.into())
                } else {
                    None
                },
                || {
                    presses.set(presses.get() + 1);
                    Ok(())
                },
                || clock.get(),
                |ms| clock.set(clock.get() + ms),
            ),
            SendOutcome::Unconfirmed
        );
        assert_eq!(
            presses.get(),
            1,
            "capture failure after Enter must not authorize a retry"
        );
    }

    #[test]
    fn send_async_question_banner_confirms_only_after_the_composer_clears() {
        use std::cell::Cell;
        let typed = include_str!("../tests/fixtures/codex-send/probe-question-banner-typed.txt");
        let pasted = include_str!("../tests/fixtures/codex-send/probe-question-banner-pasted.txt");
        let submitted = include_str!("../tests/fixtures/codex-send/probe-question-submitted.txt");
        for input in [typed, pasted] {
            // One lost Enter retries; a stuck composer never becomes delivered.
            for clears in [true, false] {
                let clock = Cell::new(0);
                let presses = Cell::new(0);
                let outcome = submit_codex(
                    || Some(if clears && presses.get() >= 2 { submitted } else { input }.into()),
                    || { presses.set(presses.get() + 1); Ok(()) },
                    || clock.get(),
                    |ms| clock.set(clock.get() + ms),
                );
                assert_eq!(outcome, if clears { SendOutcome::Submitted } else { SendOutcome::Unconfirmed });
                assert_eq!(presses.get(), if clears { 2 } else { SEND_ENTER_TRIES });
                assert!(clock.get() <= SEND_TIMEOUT_MS);
            }
        }
    }

    #[test]
    fn send_checks_modals_before_initial_enter_and_every_retry() {
        use std::cell::Cell;
        for before_first in [true, false] {
            let clock = Cell::new(0);
            let presses = Cell::new(0);
            assert_eq!(
                submit_codex(
                    || Some(
                        if before_first || presses.get() > 0 {
                            SEND_MODAL
                        } else {
                            SEND_PASTED
                        }
                        .into()
                    ),
                    || {
                        presses.set(presses.get() + 1);
                        Ok(())
                    },
                    || clock.get(),
                    |ms| clock.set(clock.get() + ms),
                ),
                SendOutcome::Modal
            );
            assert_eq!(presses.get(), if before_first { 0 } else { 1 });
        }
    }

    #[test]
    fn send_changing_composer_times_out_and_enter_errors_are_unconfirmed() {
        use std::cell::Cell;
        let clock = Cell::new(0);
        assert_eq!(
            submit_codex(
                || Some(
                    if clock.get() % 200 == 0 {
                        SEND_TYPED
                    } else {
                        SEND_PASTED
                    }
                    .into()
                ),
                || panic!("changing composer must not get Enter"),
                || clock.get(),
                |ms| clock.set(clock.get() + ms),
            ),
            SendOutcome::Unconfirmed
        );
        assert_eq!(
            submit_codex(
                || Some(SEND_TYPED.into()),
                || Err("pane gone".into()),
                || clock.get(),
                |ms| clock.set(clock.get() + ms),
            ),
            SendOutcome::EnterFailed("pane gone".into())
        );
    }

    /// A modal takes typed keys as its ANSWER — text plus Enter confirms
    /// "Yes, proceed" — so a waiting Codex is never typed into, nor one that
    /// has exited.
    #[test]
    fn a_waiting_or_gone_codex_may_not_be_typed_into() {
        assert!(may_type("Codex", State::Idle).is_ok());
        assert!(may_type("Codex", State::Busy).is_ok(), "a busy composer queues typed input");
        let e = may_type("Codex", State::Waiting).unwrap_err();
        assert!(e.contains("Codex is waiting on you"), "{e}");
        assert!(may_type("Codex", State::None).is_err());
    }

    // ── usage windows ───────────────────────────────────────────────────────

    #[test]
    fn claude_rows_become_windows_and_only_scoped_ones_name_a_model() {
        use crate::claude_usage::{UsageInfo, UsageLimit};
        let info = UsageInfo::for_test(vec![
            UsageLimit::for_test("session", "Session", 12.0, "normal", Some(100)),
            UsageLimit::for_test("weekly_all", "Weekly", 59.0, "normal", None),
            UsageLimit::for_test("weekly_scoped", "Fable", 85.0, "warning", Some(900)),
        ]);
        let ws = windows_from_claude(&info);
        assert_eq!(ws.len(), 3);
        assert_eq!(ws[0].model, None, "the 5h session window is not model-scoped");
        assert_eq!(ws[1].model, None, "the all-models weekly is not model-scoped");
        assert_eq!(
            ws[2].model.as_deref(),
            Some("Fable"),
            "a weekly_scoped bucket's LABEL is the model it is scoped to"
        );
        assert_eq!(ws[2].severity, crate::quota::Severity::Elevated);
        assert_eq!(ws[2].resets_at, Some(900));
        assert_eq!(ws[0].severity, crate::quota::Severity::Normal);
        // Weekly is the reader's KIND, not the label: "Fable" is weekly too.
        assert_eq!(ws.iter().map(|w| w.weekly).collect::<Vec<_>>(), [false, true, true]);
    }

    #[test]
    fn a_codex_window_is_weekly_by_its_length_never_its_label() {
        use crate::codex_usage::{Info, Limit};
        // Codex labels a bucket by its NAME — both of these say "Codex".
        let info = Info::for_test(vec![
            Limit::for_test("Codex", 40.0, "normal", None).minutes(300),
            Limit::for_test("Codex", 40.0, "normal", None).minutes(10080),
            Limit::for_test("Codex", 40.0, "normal", None),
        ]);
        let ws = windows_from_codex(&info);
        assert_eq!(
            ws.iter().map(|w| w.weekly).collect::<Vec<_>>(),
            [false, true, false],
            "5h is not weekly, 7d is, and an unreported length keeps the provider's grade"
        );
    }

    #[test]
    fn codex_rows_become_account_wide_windows() {
        use crate::codex_usage::{Info, Limit};
        let info = Info::for_test(vec![
            Limit::for_test("5h", 82.0, "warning", Some(400)),
            Limit::for_test("7d", 10.0, "normal", None),
        ]);
        let ws = windows_from_codex(&info);
        assert_eq!(ws.len(), 2);
        assert!(
            ws.iter().all(|w| w.model.is_none()),
            "Codex buckets are account-wide; a model scope here would wrongly spare a lane"
        );
        assert_eq!(ws[0].label, "5h");
        assert_eq!(ws[0].percent, 82.0);
        assert_eq!(ws[0].severity, crate::quota::Severity::Elevated);
    }

    #[test]
    fn a_harness_with_no_allowance_to_read_answers_none() {
        // pi does not override `usage`, and that default is the opt-in seam:
        // a harness is ungated until it says otherwise, rather than falling
        // into another harness's arm of a string table.
        assert!(PI.usage().is_none(), "pi has no allowance to read");
    }
}
