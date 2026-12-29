//! Output + prompt surface for ops, so the same core logic serves the CLI
//! (prints with the bash glyphs/colors, prompts on stdin) and the app (captures
//! messages, auto-answers). Message formatting here is a parity target — it
//! mirrors bash `info`/`warn`/`error`/`header` and the `read -r -p` prompts.

use crate::diag::Severity;
use crate::render::{CYAN, GREEN, NC, RED, YELLOW};
use std::io::Write;

pub trait Ui {
    fn info(&mut self, msg: &str);
    fn warn(&mut self, msg: &str);
    fn error(&mut self, msg: &str);
    /// A warning from a command whose STDOUT is a FILE (`init --print`, which is
    /// redirected into `.worktrees.toml`). Same warning, off stdout: prose in
    /// that stream is the broken config the tool otherwise refuses to create.
    /// Defaults to `warn`, which is already right for a Ui that captures rather
    /// than prints.
    fn warn_aside(&mut self, msg: &str) {
        self.warn(msg);
    }
    /// The warning that names commits a removal or a switch took from the last
    /// thing that had them. A caller shows it even when the op succeeded.
    fn lost(&mut self, msg: &str) {
        self.warn(msg);
    }
    /// The removal just refused would go with `--force`.
    fn force_would(&mut self) {}
    fn header(&mut self, msg: &str);
    /// A pre-formatted line (may already contain color/indent), like bash `echo`.
    fn plain(&mut self, msg: &str);
    /// `read -r -p "<prompt>"`: true only for exactly `y`/`Y`; EOF → false.
    fn confirm(&mut self, prompt: &str) -> bool;
    /// Whether `confirm` can actually ASK. `false` means every call is a
    /// hard-coded decline, so "no" from such a Ui is not the user's answer — it
    /// is "nobody was there". An op with a DESTRUCTIVE prompt uses this to stop
    /// and say so (`diag::EXIT_NEEDS_CONFIRM`) instead of silently skipping,
    /// which from a GUI reads as a button that does nothing. Only ops that opt
    /// in consult it; every other prompt keeps its plain decline-on-no.
    fn can_confirm(&self) -> bool {
        true
    }
    /// Who an op that starts an agent is launching it FOR: serve's caller, a
    /// principal on a device (Server Edition Phase 2, §7.5). `ops::launch`
    /// records it on the place as `launched_by` before the session exists.
    /// `None` — the CLI, an agent's MCP tool with nothing to inherit — clears
    /// whatever an earlier launch recorded, so a stamp never outlives the
    /// session it describes.
    fn launched_by(&self) -> Option<crate::store::LaunchedBy> {
        None
    }
    /// The other agents of the place (provider ids) a launch may close, as the
    /// caller knew them. One that is live and not here refuses the launch;
    /// `None` closes whichever runs, as an explicit `open --ai` does.
    fn may_close(&self) -> Option<Vec<String>> {
        None
    }
    /// Which place, if any, is starting the place an op CREATES
    /// (lane-children §2): `cmd_new` records it as `started_by` when it makes
    /// the worktree, and never otherwise. Nobody by default — the app, a
    /// phone and a plan's Start are a person, and a person is no starter.
    fn started_from(&self) -> StartedFrom {
        StartedFrom::Nobody
    }
}

/// `Ui::started_from`: who starts a new place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum StartedFrom {
    /// A person, or `(main)`, which is not a starter.
    #[default]
    Nobody,
    /// The CLI: the place the process's working directory lies in, if any —
    /// `worktrees new` typed in a lane's pane makes a child of that lane.
    Cwd,
    /// A place an MCP server runs in: `project` is set when the new place is
    /// in ANOTHER registered project, and names the starter's.
    Place { slug: String, project: Option<String> },
    /// A workspace chat's MCP server: `address` is the chat's bus address
    /// (`workspacechats::Address`), `conv` its id.
    Chat { conv: String, address: String },
    /// An idea conversation's MCP server: `address` is its bus address
    /// (`ideainbox::IdeaAddress`), `conv` its id.
    Idea { conv: String, address: String },
    /// A client of serve's MCP endpoint: `address` is its bus address
    /// (`clientinbox::ClientAddress`), `name` its last part.
    Client { name: String, address: String },
}

/// The CLI's terminal UI — byte-parity with the bash helpers.
pub struct CliUi;

impl Ui for CliUi {
    fn started_from(&self) -> StartedFrom {
        StartedFrom::Cwd
    }
    fn info(&mut self, msg: &str) {
        println!("{GREEN}▸{NC} {msg}");
    }
    fn warn(&mut self, msg: &str) {
        println!("{YELLOW}▸{NC} {msg}");
    }
    fn error(&mut self, msg: &str) {
        eprintln!("{RED}✗{NC} {msg}");
    }
    fn warn_aside(&mut self, msg: &str) {
        eprintln!("{YELLOW}▸{NC} {msg}");
    }
    fn header(&mut self, msg: &str) {
        println!("\n{CYAN}═══ {msg} ═══{NC}");
    }
    fn plain(&mut self, msg: &str) {
        println!("{msg}");
    }
    fn confirm(&mut self, prompt: &str) -> bool {
        // read -p writes the prompt to stderr, then reads a line from stdin.
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => false, // EOF / error → abort
            Ok(_) => {
                let a = line.trim_end_matches(['\n', '\r']);
                a == "y" || a == "Y"
            }
        }
    }
    /// `WORKTREES_NO_PROMPT=1` is a caller declaring it cannot answer — a script,
    /// CI, a hook. Deliberately NOT derived from isatty: a piped `n` and an EOF
    /// are both real answers from a real invocation, and the bats suite feeds
    /// every prompt through a pipe or `/dev/null`.
    fn can_confirm(&self) -> bool {
        std::env::var("WORKTREES_NO_PROMPT").ok().as_deref() != Some("1")
    }
}

/// Captures op output for programmatic callers (the Tauri app), instead of
/// printing. Confirms are declined — callers run non-interactive ops (`-y`),
/// and any unexpected prompt safely aborts rather than proceeding. The collected
/// lines are plain text (ops pass plain messages; ANSI is a CliUi concern).
///
/// ⚠ `lines` used to be the ONLY record, which erased severity at capture: a
/// warning on a SUCCESSFUL op (`code == 0`) vanished entirely, because the app's
/// `run_op` only surfaces output on failure. A `doctor` whose warnings the app
/// drops does not solve a silent-failure bug (proposal §7), so every message is
/// now recorded with the severity it was emitted at. `lines` stays a plain
/// `Vec<String>` in the same order for every existing caller.
#[derive(Default)]
pub struct CaptureUi {
    pub lines: Vec<String>,
    /// `(severity, message)` for the SAME messages, same order as `lines`.
    pub events: Vec<(Severity, String)>,
    pub errored: bool,
    /// What `Ui::launched_by` answers: set by a caller that knows who it is
    /// acting for (serve's api, an MCP server inheriting its own lane's).
    pub launched_by: Option<crate::store::LaunchedBy>,
    /// What `Ui::started_from` answers: set only by an MCP `create_worktree`.
    pub started_from: StartedFrom,
    /// What `Ui::lost` was given.
    pub lost: Vec<String>,
    /// `Ui::force_would` was called.
    pub needs_force: bool,
    /// What `Ui::may_close` answers.
    pub may_close: Option<Vec<String>>,
}

impl CaptureUi {
    fn push(&mut self, sev: Severity, msg: &str) {
        self.lines.push(msg.to_string());
        self.events.push((sev, msg.to_string()));
    }
    /// Messages emitted at `Warn` or above — what a caller must show even when
    /// the op returned 0.
    pub fn warnings(&self) -> Vec<String> {
        self.events
            .iter()
            .filter(|(s, _)| *s >= Severity::Warn)
            .map(|(_, m)| m.clone())
            .collect()
    }
}

impl Ui for CaptureUi {
    fn info(&mut self, msg: &str) {
        self.push(Severity::Info, msg);
    }
    fn warn(&mut self, msg: &str) {
        self.push(Severity::Warn, msg);
    }
    fn error(&mut self, msg: &str) {
        self.errored = true;
        self.push(Severity::Error, msg);
    }
    fn lost(&mut self, msg: &str) {
        self.lost.push(msg.to_string());
        self.warn(msg);
    }
    fn force_would(&mut self) {
        self.needs_force = true;
    }
    fn header(&mut self, msg: &str) {
        self.push(Severity::Info, msg);
    }
    fn plain(&mut self, msg: &str) {
        self.push(Severity::Info, msg);
    }
    fn confirm(&mut self, _prompt: &str) -> bool {
        false
    }
    /// The whole point of this Ui: there is no one at the other end. Ops that
    /// guard a destructive prompt report `EXIT_NEEDS_CONFIRM` rather than taking
    /// the decline above as consent to do nothing.
    fn can_confirm(&self) -> bool {
        false
    }
    fn may_close(&self) -> Option<Vec<String>> {
        self.may_close.clone()
    }
    fn launched_by(&self) -> Option<crate::store::LaunchedBy> {
        self.launched_by.clone()
    }
    fn started_from(&self) -> StartedFrom {
        self.started_from.clone()
    }
}

/// Helpers for the color constants used when building pre-formatted `plain` lines.
pub mod fmt {
    use crate::render::{CYAN, NC, YELLOW};
    pub fn cyan(s: &str) -> String {
        format!("{CYAN}{s}{NC}")
    }
    pub fn yellow(s: &str) -> String {
        format!("{YELLOW}{s}{NC}")
    }
}
