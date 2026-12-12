//! A Codex lane on its OWN private app-server (the owner's decision of
//! 2026-12-06: "do the full move now for the codex app-server").
//!
//! The pane runs `worktrees codex-lane …` (this module's [`cmd_lane`]), which
//!   1. checks the installed Codex still offers the pinned protocol
//!      (`codexproto::installed_drift`),
//!   2. starts `codex app-server --listen unix://<sock>` in the lane's folder
//!      with the launch's `-c` words,
//!   3. waits until the socket ANSWERS the upgrade and `initialize` (the file
//!      can exist before it accepts),
//!   4. runs the lane's terminal, `codex --remote unix://<sock>`, and
//!   5. stops the server when the terminal exits, or the pane is killed.
//! The server is a child of the pane's shell, so it dies with the tmux session.
//!
//! Anything wrong before step 4 is NOT fatal: the helper runs today's launch
//! (no `--remote`) and records why in `state.json`, which `place_status` and
//! the chat say. A failure is never silent.
//!
//! The socket lives under `/tmp/wt-cx-<uid>/<hash>/`, a 0700 directory (macOS
//! caps a socket path at 104 bytes AFTER symlinks resolve, and a place's own
//! path can exceed that), keyed on the tmux session's name.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// What `worktrees codex-lane --probe` prints.
pub const LANE_PROBE: &str = "codex-lane 1";

/// The `worktrees` binary that has the lane helper, or `None`. Asked per
/// launch, not cached: the app outlives a CLI upgrade, and an older CLI would
/// leave a pane that says "Unknown command" and no Codex.
pub fn lane_bin() -> Option<PathBuf> {
    let bin = crate::profile::worktrees_bin()?;
    let mut cmd = crate::childenv::command(&bin);
    cmd.args(["codex-lane", "--probe"]).current_dir("/").stdin(Stdio::null());
    let out = crate::proc::run_deadline(cmd, 5).ok()?;
    (out.status.success() && String::from_utf8_lossy(&out.stdout).starts_with(LANE_PROBE)).then_some(bin)
}

/// The helper's refusal to start Codex for the lane in tmux session
/// `session` (`fallback_refusal`), in its own words, or `None`. Only one
/// recorded at or after `since_ms` (epoch milliseconds) counts: the lane's directory
/// outlives a run, so the last launch's refusal is still there when the next
/// one starts waiting, before its helper has cleared it.
pub fn refused(session: &str, since_ms: i64) -> Option<String> {
    secure_base().ok()?;
    refusal_in(&serde_json::from_str(&std::fs::read_to_string(state_path(session)).ok()?).ok()?, since_ms)
}

/// `refused`, read from a lane record: a screen record the helper marked as
/// refused carries its words as the reason.
fn refusal_in(v: &serde_json::Value, since_ms: i64) -> Option<String> {
    let current = v["at_ms"].as_i64().is_some_and(|at| at >= since_ms);
    (v["mode"] == "screen" && v["refused"] == true && current).then(|| v["reason"].as_str().map(String::from)).flatten()
}

/// Whether a launch of `ai` runs through this helper, and so starts Codex's
/// `--remote` terminal, which never asks for folder trust: `ops::pane0_command`'s
/// own rule (`AiLaunch::lane_eligible`, then a CLI that has the helper). The
/// helper's fallback to the usual launch checks trust again there.
pub fn drives(ai: &crate::profile::AiLaunch) -> bool {
    ai.lane_eligible() && lane_bin().is_some()
}

/// Longest socket path macOS accepts is 104 bytes (with the NUL).
const SOCK_MAX: usize = 100;

/// The 0700 directory of one lane's server.
pub fn lane_dir(session: &str) -> PathBuf {
    base_dir().join(lane_id(session))
}

/// `/tmp/wt-cx-<uid>`, resolved so its length is judged as the kernel sees it.
fn base_dir() -> PathBuf {
    let uid = unsafe { libc::geteuid() };
    let base = std::fs::canonicalize("/tmp").unwrap_or_else(|_| PathBuf::from("/tmp"));
    base.join(format!("wt-cx-{uid}"))
}

/// The base made and CHECKED: a real directory (never a link), ours, closed to
/// everyone else. `/tmp` is shared, so another user could have made the name
/// first, or made it a link into a place they control; anything but our own
/// private directory refuses (the lane then starts the usual way, saying why).
fn secure_base() -> Result<PathBuf, String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    let base = base_dir();
    match std::fs::DirBuilder::new().mode(0o700).create(&base) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(format!("could not make {}: {e}", base.display())),
    }
    let m = std::fs::symlink_metadata(&base).map_err(|e| format!("{}: {e}", base.display()))?;
    if !m.file_type().is_dir() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
        return Err(format!("{} is not a private directory of ours", base.display()));
    }
    Ok(base)
}

fn lane_id(session: &str) -> String {
    let h = Sha256::digest(session.as_bytes());
    h.iter().take(6).map(|b| format!("{b:02x}")).collect()
}

pub fn sock_path(session: &str) -> PathBuf {
    lane_dir(session).join("s")
}

pub fn state_path(session: &str) -> PathBuf {
    lane_dir(session).join("state.json")
}

/// How a lane is driven, as the helper recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// The lane's Codex is a `--remote` terminal on a server of its own.
    AppServer { sock: PathBuf, pid: u32 },
    /// Today's launch, and why the app-server was not used.
    Screen { reason: String },
}

/// What the helper recorded for the lane in tmux session `session`, when it
/// ran. A lane launched before the move has none.
pub fn mode(session: &str) -> Option<Mode> {
    secure_base().ok()?;
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(state_path(session)).ok()?).ok()?;
    match v["mode"].as_str()? {
        "appserver" => {
            let pid = v["server_pid"].as_u64()? as u32;
            // A server that is gone is not a mode: say so instead of a stale one.
            let alive = unsafe { libc::kill(pid as i32, 0) } == 0;
            alive.then(|| Mode::AppServer { sock: sock_path(session), pid })
        }
        "screen" => Some(Mode::Screen { reason: v["reason"].as_str().unwrap_or("unknown").to_string() }),
        _ => None,
    }
}

/// How worktrees drives a Codex lane: through its own app-server, or through
/// its screen — and then why, in words a caller repeats (`place_status`, the
/// chat, a send's answer). A fallback is never silent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Driver {
    AppServer,
    Screen(String),
}

impl Driver {
    /// `"app-server"` or `"screen"`.
    pub fn word(&self) -> &'static str {
        match self {
            Driver::AppServer => "app-server",
            Driver::Screen(_) => "screen",
        }
    }

    /// Why the screen is used, or `None` on the app-server.
    pub fn fallback(&self) -> Option<String> {
        match self {
            Driver::AppServer => None,
            Driver::Screen(r) => Some(r.clone()),
        }
    }
}

/// The lane in tmux session `session`'s [`Driver`], from what its helper
/// recorded. A server that answers no request is the caller's to say (its
/// calls fail); this reads only the record and whether the server lives.
pub fn driver(session: &str) -> Driver {
    let recorded = secure_base().ok().and_then(|_| std::fs::read_to_string(state_path(session)).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let Some(v) = recorded else {
        return Driver::Screen(
            "this lane was not started through worktrees' Codex lane helper (started before Codex lanes ran on their own app-server, \
             or with WORKTREES_CODEX_APPSERVER=0): close and reopen it to move it"
                .into(),
        );
    };
    match v["mode"].as_str() {
        Some("appserver") => match mode(session) {
            Some(Mode::AppServer { .. }) => Driver::AppServer,
            _ => Driver::Screen("its app-server has exited: close and reopen the lane".into()),
        },
        Some("screen") => Driver::Screen(v["reason"].as_str().unwrap_or("unknown").to_string()),
        _ => Driver::Screen("its lane record is unreadable".into()),
    }
}

fn write_state(session: &str, v: serde_json::Value) {
    let _ = crate::fsx::write_atomic(&state_path(session), v.to_string().as_bytes(), Some(std::os::unix::fs::PermissionsExt::from_mode(0o600)));
}

/// A model or effort change asked for a lane, applied by its helper when the
/// running turn ENDS (the owner's decision of 2026-12-06: queued, never
/// refused and never by interrupting the turn). One record per lane: a new
/// ask replaces it (the last pick wins) and removing it cancels. It lives in
/// the lane's own 0700 directory, so it dies with the lane, and it is never
/// written to Codex's config.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Switch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Epoch seconds of the ask.
    pub at: i64,
    /// Who asked, in words (`chat`, a device's name, `cli`).
    pub by: String,
}

impl Switch {
    /// The words a switch may carry onto Codex's command line: a model by the
    /// launch's own rule (`choice::validate_model`: no leading `-`, letters,
    /// digits and `. _ / : -`) and an effort of one word of letters and
    /// digits. Checked where the record is written AND where the helper reads
    /// it, so a record that did not come through the row is never applied.
    pub fn check(&self) -> Result<(), String> {
        if let Some(m) = &self.model {
            crate::choice::validate_model(m)?;
        }
        if let Some(e) = &self.effort {
            if e.is_empty() || e.len() > 20 || !e.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err("effort must be one word of letters and digits".into());
            }
        }
        if self.model.is_none() && self.effort.is_none() {
            return Err("a switch names a model, an effort or both".into());
        }
        Ok(())
    }
}

/// A switch the helper applied: what it was, what it replaced, and when.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Applied {
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub from_model: Option<String>,
    #[serde(default)]
    pub from_effort: Option<String>,
    pub at: i64,
    pub by: String,
    /// The thread the terminal resumed on the new settings.
    pub thread: String,
}

fn switch_path(session: &str) -> PathBuf {
    lane_dir(session).join("switch.json")
}

fn applied_path(session: &str) -> PathBuf {
    lane_dir(session).join("switched.jsonl")
}

/// Record `sw` as the lane's pending switch, replacing any. Only a lane on its
/// app-server takes one (its helper applies it).
pub fn request_switch(session: &str, sw: &Switch) -> Result<(), String> {
    if !matches!(mode(session), Some(Mode::AppServer { .. })) {
        return Err("this Codex lane is not on its own app-server, so its model cannot be switched from here".into());
    }
    sw.check()?;
    let body = serde_json::to_vec(sw).map_err(|e| e.to_string())?;
    crate::fsx::write_atomic(&switch_path(session), &body, Some(std::os::unix::fs::PermissionsExt::from_mode(0o600))).map_err(|e| format!("could not record the switch: {e}"))
}

/// The lane's pending switch, if one is asked for and not yet applied. A
/// record that fails [`Switch::check`] is no switch: the helper never puts its
/// words on a command line.
pub fn pending_switch(session: &str) -> Option<Switch> {
    secure_base().ok()?;
    let sw: Switch = serde_json::from_str(&std::fs::read_to_string(switch_path(session)).ok()?).ok()?;
    sw.check().is_ok().then_some(sw)
}

/// Cancel the lane's pending switch; whether there was one.
pub fn cancel_switch(session: &str) -> bool {
    secure_base().is_ok() && std::fs::remove_file(switch_path(session)).is_ok()
}

/// The switches the lane's helper applied, oldest first.
pub fn applied(session: &str) -> Vec<Applied> {
    if secure_base().is_err() {
        return Vec::new();
    }
    std::fs::read_to_string(applied_path(session))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// Every live lane's applied switches, as `(session, switches)`: what serve's
/// poll reads to write each one to its audit log once. A lane's directory
/// goes when its helper ends, so this is only ever the running lanes'.
pub fn applied_all() -> Vec<(String, Vec<Applied>)> {
    // Read on serve's 3 s poll: never the one to create the base.
    if !base_dir().exists() {
        return Vec::new();
    }
    let Ok(base) = secure_base() else { return Vec::new() };
    let mut out = Vec::new();
    for e in std::fs::read_dir(&base).into_iter().flatten().flatten() {
        let Ok(t) = std::fs::read_to_string(e.path().join("switched.jsonl")) else { continue };
        let Some(session) = std::fs::read_to_string(e.path().join("state.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| v["session"].as_str().map(str::to_string))
        else {
            continue;
        };
        // The directory is the session's own: a state naming another session
        // is not believed.
        if lane_dir(&session) != e.path() {
            continue;
        }
        let list: Vec<Applied> = t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        if !list.is_empty() {
            out.push((session, list));
        }
    }
    out
}

/// The terminal's words to resume `thread` after a switch: the launch's own
/// flags (`--remote <sock>`, `--no-alt-screen`, the permission flags), without
/// its model, an earlier `resume <id>` and the opener prompt — a switch must
/// never send the brief again — then `resume <thread>`, the new model and the
/// new effort. They must ride the TERMINAL's resume: the server's fresh load
/// of the thread restores the thread's own saved settings over the server's
/// `-c` (measured on 0.174.0), and takes the resume's.
fn resume_words(base: &[String], thread: &str, model: Option<&str>, effort: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < base.len() {
        let w = &base[i];
        if w == "--remote" {
            out.extend(base[i..(i + 2).min(base.len())].iter().cloned());
            i += 2;
        } else if w == "-m" || w == "--model" {
            i += 2;
        } else if w.starts_with("--model=") || !w.starts_with('-') {
            // `resume`, its id, the opener: positional words.
            i += 1;
        } else {
            out.push(w.clone());
            i += 1;
        }
    }
    out.extend(["resume".to_string(), thread.to_string()]);
    if let Some(m) = model {
        // One word, `--model=<m>`: never a value a parser could take for a flag.
        out.push(format!("--model={m}"));
    }
    if let Some(e) = effort {
        out.extend(["-c".to_string(), format!("model_reasoning_effort={}", serde_json::to_string(e).unwrap_or_default())]);
    }
    out
}

/// The switch to apply: what was asked, the rest kept from `from` (the
/// thread's model and effort before it). A kept effort the new model does
/// not offer, by Codex's own list, is dropped (the model's default then).
fn effective(sw: &Switch, from: &(Option<String>, Option<String>), cat: &[crate::codexmodels::CodexModel]) -> Switch {
    let model = sw.model.clone().or_else(|| from.0.clone());
    let effort = sw.effort.clone().or_else(|| {
        let kept = from.1.clone()?;
        match &model {
            Some(m) if !cat.is_empty() => crate::codexmodels::check_effort(m, &kept, cat).ok().map(|_| kept),
            _ => Some(kept),
        }
    });
    Switch { model, effort, at: sw.at, by: sw.by.clone() }
}

/// The server's `-c` words after a switch: the launch's, with its model and
/// effort replaced (TOML strings, so a slug is never read as anything else).
fn switched_overrides(cs: &[String], sw: &Switch) -> Vec<String> {
    let mut out: Vec<String> = cs
        .iter()
        .filter(|c| !(sw.model.is_some() && c.starts_with("model=")) && !(sw.effort.is_some() && c.starts_with("model_reasoning_effort=")))
        .cloned()
        .collect();
    if let Some(m) = &sw.model {
        out.push(format!("model={}", serde_json::to_string(m).unwrap_or_default()));
    }
    if let Some(e) = &sw.effort {
        out.push(format!("model_reasoning_effort={}", serde_json::to_string(e).unwrap_or_default()));
    }
    out
}

/// Split a Codex terminal's words into the `-c` overrides (they go to the
/// server AND the terminal: measured to apply from the server, and harmless on
/// the terminal) and the rest.
pub fn split_overrides(args: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut cs, mut rest) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < args.len() {
        if (args[i] == "-c" || args[i] == "--config") && i + 1 < args.len() {
            cs.push(args[i + 1].clone());
            i += 2;
        } else if let Some(v) = args[i].strip_prefix("--config=").or_else(|| args[i].strip_prefix("-c=")) {
            // The terminal refuses some overrides (measured): they are the server's.
            cs.push(v.to_string());
            i += 1;
        } else {
            rest.push(args[i].clone());
            i += 1;
        }
    }
    (cs, rest)
}

fn kill_server(child: &mut Child) {
    let pid = child.id() as i32;
    unsafe { libc::kill(pid, libc::SIGTERM) };
    for _ in 0..20 {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
}

static SERVER_PID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

extern "C" fn on_signal(_: libc::c_int) {
    for p in [&SERVER_PID, &TERM_PID] {
        let pid = p.load(std::sync::atomic::Ordering::SeqCst);
        if pid > 0 {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
    unsafe { libc::_exit(143) };
}

/// The terminal's pid, for the signal handler: it runs in its own process
/// group ([`spawn_foreground`]), so a signal to the helper's no longer reaches it.
static TERM_PID: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Run the terminal as the pane's FOREGROUND job, in its own process group,
/// as a shell runs one. tmux names a pane by its tty's foreground process
/// (`#{pane_current_command}`): with the helper in front, every place showed
/// `worktrees`, and serve, the chat and the nav saw no agent in the lane at
/// all (found driving it, 2026-12-06). The helper ignores SIGTTOU so it can
/// hand the tty over and take it back; the terminal gets the default again.
fn spawn_foreground(cmd: &mut Command) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let tty = unsafe { libc::isatty(0) } == 1;
    unsafe {
        libc::signal(libc::SIGTTOU, libc::SIG_IGN);
        cmd.pre_exec(move || {
            libc::setpgid(0, 0);
            if tty {
                libc::tcsetpgrp(0, libc::getpid());
            }
            libc::signal(libc::SIGTTOU, libc::SIG_DFL);
            Ok(())
        });
    }
    let child = cmd.spawn()?;
    let pid = child.id() as i32;
    // Both sides set it, so neither order of the two races leaves it unset.
    unsafe {
        libc::setpgid(pid, pid);
        if tty {
            libc::tcsetpgrp(0, pid);
        }
    }
    TERM_PID.store(pid, std::sync::atomic::Ordering::SeqCst);
    Ok(child)
}

/// The terminal ended: the tty's foreground is the helper's again.
fn take_back_tty() {
    TERM_PID.store(0, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        if libc::isatty(0) == 1 {
            libc::tcsetpgrp(0, libc::getpgrp());
        }
    }
}

/// `worktrees codex-lane --session S --dir D -- <codex> <terminal words…>`.
/// Exit status is the terminal's.
pub fn cmd_lane(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--probe") {
        println!("{LANE_PROBE}");
        return 0;
    }
    if args.first().map(String::as_str) == Some("call") {
        return cmd_call(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("send") {
        // `codex-lane send <session> <text>`: a manual-check aid for the send path.
        let (Some(session), Some(text)) = (args.get(1), args.get(2)) else { return 2 };
        let (model, effort) = (args.get(3).map(String::as_str), args.get(4).map(String::as_str));
        match crate::codexdrive::send(session, text, model, effort) {
            Ok(r) => println!("{r:?}"),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
        return 0;
    }
    if args.first().map(String::as_str) == Some("interrupt") {
        let Some(session) = args.get(1) else { return 2 };
        match crate::codexdrive::interrupt(session) {
            Ok(t) => println!("{t:?}"),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
        return 0;
    }
    if args.first().map(String::as_str) == Some("switch") {
        // `codex-lane switch <session> <model|-> [effort]`: a manual-check aid
        // for the queued switch (`-` keeps the model). `cancel` cancels.
        let (Some(session), Some(model)) = (args.get(1), args.get(2)) else { return 2 };
        if model == "cancel" {
            println!("{}", if cancel_switch(session) { "cancelled" } else { "none pending" });
            return 0;
        }
        let sw = Switch { model: (model != "-").then(|| model.clone()), effort: args.get(3).cloned(), at: crate::sysclock::now_epoch(), by: "cli".into() };
        return match request_switch(session, &sw) {
            Ok(()) => {
                println!("pending: {sw:?}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        };
    }
    if args.first().map(String::as_str) == Some("status") {
        // `codex-lane status <session>`: the mode and what the server says.
        let Some(session) = args.get(1) else { return 2 };
        let m = mode(session);
        let info = crate::codexdrive::info(session).map(|i| json!({"thread": i.thread, "status": format!("{:?}", i.status), "model": i.model, "effort": i.effort}));
        println!("{}", json!({"mode": format!("{m:?}"), "info": info, "pending": pending_switch(session), "applied": applied(session)}));
        return 0;
    }
    let mut session = String::new();
    let mut dir = String::new();
    let mut forced = false;
    let mut i = 0;
    while i < args.len() && args[i] != "--" {
        match args[i].as_str() {
            "--force" => forced = true,
            "--session" => {
                session = args.get(i + 1).cloned().unwrap_or_default();
                i += 1;
            }
            "--dir" => {
                dir = args.get(i + 1).cloned().unwrap_or_default();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let cmd: Vec<String> = args.get(i + 1..).unwrap_or(&[]).to_vec();
    if session.is_empty() || dir.is_empty() || cmd.is_empty() {
        eprintln!("usage: worktrees codex-lane --session S --dir D -- <codex> [args…]");
        return 2;
    }
    let (bin, words) = (cmd[0].clone(), cmd[1..].to_vec());
    let screen = |why: String| -> i32 {
        // The usual launch asks for folder trust, where the lane's terminal
        // never does; the launch was checked for the lane's.
        let plain = || crate::codextrust::check(Path::new(&dir), || crate::codextrust::Terminal::Plain);
        if let Some(refused) = fallback_refusal(forced, plain) {
            let reason = format!("Codex's app-server could not be used ({why}), so this lane would start on Codex's own screen. {refused}.");
            eprintln!("worktrees: {reason}");
            write_state(&session, json!({"mode": "screen", "reason": reason, "refused": true, "at_ms": crate::sysclock::now_epoch_ms()}));
            return crate::diag::EXIT_LAUNCH_REFUSED;
        }
        eprintln!("worktrees: Codex app-server not used ({why}); starting Codex the usual way.");
        write_state(&session, json!({"mode": "screen", "reason": why}));
        run_terminal(&bin, &words, &dir)
    };

    let lane = lane_dir(&session);
    let sock = sock_path(&session);
    if sock.as_os_str().len() > SOCK_MAX {
        return screen(format!("the socket path is {} bytes, over macOS's limit", sock.as_os_str().len()));
    }
    let base = match secure_base() {
        Ok(b) => b,
        Err(e) => return screen(e),
    };
    sweep_stale(Some(&base));
    // Ours alone (the base is checked): clear a previous run's directory, then
    // `create_dir`, which refuses one that exists — never `create_dir_all`.
    let _ = std::fs::remove_dir_all(&lane);
    {
        use std::os::unix::fs::DirBuilderExt;
        if let Err(e) = std::fs::DirBuilder::new().mode(0o700).create(&lane) {
            return screen(format!("could not make {}: {e}", lane.display()));
        }
    }
    match crate::codexproto::installed_drift(&bin) {
        Ok(d) if d.is_empty() => {}
        Ok(d) => return screen(format!("this Codex's app-server no longer matches the pinned protocol: {}", d.join("; "))),
        Err(e) => return screen(format!("could not read Codex's protocol: {e}")),
    }

    let (cs, tui_rest) = split_overrides(&words);
    let mut cs = cs;
    let mut child = match start_server(&bin, &dir, &sock, &cs, &lane) {
        Ok(c) => c,
        Err(e) => return screen(e),
    };
    unsafe {
        libc::signal(libc::SIGHUP, on_signal as *const () as usize);
        libc::signal(libc::SIGTERM, on_signal as *const () as usize);
    }
    write_state(&session, json!({"mode": "appserver", "server_pid": child.id(), "since": crate::sysclock::now_epoch(), "session": session}));

    // The `-c` words go to the SERVER only: the remote terminal refuses some
    // (`sandbox_workspace_write.writable_roots overrides are not supported with
    // --remote. Configure additional workspace roots on the server`, 0.174.0)
    // and the server's apply to every thread it hosts (measured: effort, trust,
    // network access).
    let mut tui = vec!["--remote".to_string(), format!("unix://{}", sock.display())];
    tui.extend(tui_rest);
    let base = tui.clone();
    let mut first = true;
    loop {
        let began = std::time::Instant::now();
        let mut term = match spawn_foreground(crate::childenv::command(&bin).current_dir(&dir).args(&tui)) {
            Ok(t) => t,
            Err(e) => {
                kill_server(&mut child);
                SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
                return screen(format!("could not run the --remote terminal: {e}"));
            }
        };
        let switching = watch_for_switch(&session, term.id());
        let rc = term.wait().ok().and_then(|s| s.code()).unwrap_or(1);
        take_back_tty();
        let asked = switching.finish();
        let Some((sw, thread, from)) = asked else {
            kill_server(&mut child);
            SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
            // A terminal that dies at once is a lane that never started: say so
            // and start Codex the usual way, never leave an empty pane.
            if first && rc != 0 && began.elapsed() < Duration::from_secs(5) {
                return screen(format!("the --remote terminal exited with status {rc} after {} ms", began.elapsed().as_millis()));
            }
            let _ = std::fs::remove_dir_all(&lane);
            return rc;
        };
        first = false;
        // The whole pair, always: a resume that carries any override rebuilds
        // the thread's settings from the config, so a switch of the effort
        // alone moved the model to the configured default (measured on
        // 0.174.0). What is not switched is kept, and an effort the new model
        // does not offer is left to its default.
        let sw = effective(&sw, &from, &crate::codexmodels::catalog());
        // The switch: the turn has ended, so the server and its terminal are
        // restarted on the new settings, resuming the same thread. The server
        // must restart too: one that holds the thread loaded keeps its model
        // whatever a resume asks (measured on 0.174.0).
        kill_server(&mut child);
        cs = switched_overrides(&cs, &sw);
        child = match start_server(&bin, &dir, &sock, &cs, &lane) {
            Ok(c) => c,
            Err(e) => {
                SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
                let _ = std::fs::remove_file(switch_path(&session));
                let why = format!("the app-server did not restart for a model switch ({e})");
                eprintln!("worktrees: {why}; resuming Codex the usual way.");
                write_state(&session, json!({"mode": "screen", "reason": why}));
                let mut plain = resume_words(&base[2..], &thread, sw.model.as_deref(), sw.effort.as_deref());
                for c in &cs {
                    plain.splice(0..0, ["-c".to_string(), c.clone()]);
                }
                return run_terminal(&bin, &plain, &dir);
            }
        };
        write_state(&session, json!({"mode": "appserver", "server_pid": child.id(), "since": crate::sysclock::now_epoch(), "session": session}));
        let applied = Applied { model: sw.model.clone(), effort: sw.effort.clone(), from_model: from.0, from_effort: from.1, at: crate::sysclock::now_epoch(), by: sw.by.clone(), thread: thread.clone() };
        if let Ok(line) = serde_json::to_string(&applied) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(applied_path(&session)) {
                let _ = writeln!(f, "{line}");
            }
        }
        // Removed only if it is still the record that was applied: a newer
        // ask that arrived during the restart waits for the next turn end.
        if pending_switch(&session).is_some_and(|p| p.at == sw.at && p.by == sw.by) {
            let _ = std::fs::remove_file(switch_path(&session));
        }
        tui = resume_words(&base, &thread, sw.model.as_deref(), sw.effort.as_deref());
    }
}

/// Start the lane's `codex app-server` and wait until its socket answers the
/// upgrade and `initialize` (the file can exist before it accepts).
fn start_server(bin: &str, dir: &str, sock: &Path, cs: &[String], lane: &Path) -> Result<Child, String> {
    let log = std::fs::OpenOptions::new().create(true).append(true).open(lane.join("server.log")).ok();
    let mut server = crate::childenv::command(bin);
    server.current_dir(dir).arg("app-server").arg("--listen").arg(format!("unix://{}", sock.display()));
    for c in cs {
        server.arg("-c").arg(c);
    }
    server.stdin(Stdio::null());
    match log {
        Some(f) => {
            server.stdout(f.try_clone().map(Stdio::from).unwrap_or_else(|_| Stdio::null()));
            server.stderr(f);
        }
        None => {
            server.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    let _ = std::fs::remove_file(sock);
    let mut child = server.spawn().map_err(|e| format!("could not start `codex app-server`: {e}"))?;
    SERVER_PID.store(child.id() as i32, std::sync::atomic::Ordering::SeqCst);
    for _ in 0..100 {
        if let Ok(Some(st)) = child.try_wait() {
            let tail = std::fs::read_to_string(lane.join("server.log")).unwrap_or_default();
            let tail = tail.lines().last().unwrap_or("").to_string();
            SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
            return Err(format!("`codex app-server` exited ({st}) at startup: {tail}"));
        }
        if sock.exists() && crate::codexrpc::answers(sock, Duration::from_millis(1500)) {
            return Ok(child);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    kill_server(&mut child);
    SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
    Err("the app-server did not answer within 10 s".into())
}

/// The watcher of one terminal's life: it applies a pending switch once the
/// thread is idle by ending the terminal (SIGTERM), and hands the switch, the
/// thread and the settings it replaces back to the helper's loop.
struct SwitchWatch {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    found: std::sync::Arc<std::sync::Mutex<Option<(Switch, String, (Option<String>, Option<String>))>>>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SwitchWatch {
    fn finish(mut self) -> Option<(Switch, String, (Option<String>, Option<String>))> {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        self.found.lock().ok()?.take()
    }
}

/// How often the watcher looks for a pending switch.
const SWITCH_POLL: Duration = Duration::from_millis(700);

fn watch_for_switch(session: &str, term_pid: u32) -> SwitchWatch {
    use std::sync::atomic::Ordering;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let found = std::sync::Arc::new(std::sync::Mutex::new(None));
    let (s2, f2, session) = (stop.clone(), found.clone(), session.to_string());
    // The pane this helper runs in: a draft in the terminal's composer is a
    // person's, and a restart would lose it, so a switch waits for it.
    let pane = std::env::var("TMUX_PANE").ok().and_then(|p| crate::tmux::PaneId::parse(&p));
    let handle = std::thread::spawn(move || {
        while !s2.load(Ordering::SeqCst) {
            std::thread::sleep(SWITCH_POLL);
            let Some(sw) = pending_switch(&session) else { continue };
            let Some(info) = crate::codexdrive::info(&session) else { continue };
            if info.status != crate::codexdrive::Status::Idle {
                continue;
            }
            // Best effort: an unreadable screen does not hold a switch back.
            let drafted = pane.as_ref().and_then(crate::tmux::capture).and_then(|s| crate::prompt::composer_empty("codex", &s)) == Some(false);
            if drafted {
                continue;
            }
            if let Ok(mut f) = f2.lock() {
                *f = Some((sw, info.thread.clone(), (info.model.clone(), info.effort.clone())));
            }
            unsafe { libc::kill(term_pid as i32, libc::SIGTERM) };
            return;
        }
    });
    SwitchWatch { stop, found, handle: Some(handle) }
}

/// Remove the lane directories whose server is gone (a pane killed with
/// SIGKILL, or a signal path that could not clean up). Only directories this
/// module made: a `state.json` we wrote, naming a pid that no longer exists.
fn sweep_stale(base: Option<&Path>) {
    let Some(base) = base else { return };
    for e in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let st = e.path().join("state.json");
        let Ok(t) = std::fs::read_to_string(&st) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { continue };
        let dead = match v["server_pid"].as_u64() {
            Some(pid) => (unsafe { libc::kill(pid as i32, 0) }) != 0,
            None => v["mode"] == "screen",
        };
        if dead && v["mode"] == "appserver" {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// `worktrees codex-lane call <session> <method> [<json params>]`: one request
/// to a lane's server, printing the answer and what arrived for a second. A
/// manual-check and debugging aid (`docs/codex-manual-checks.md`); it never
/// types into a pane.
fn cmd_call(a: &[String]) -> i32 {
    let (Some(session), Some(method)) = (a.first(), a.get(1)) else {
        eprintln!("usage: worktrees codex-lane call <session> <method> [<json params>]");
        return 2;
    };
    let params: serde_json::Value = match a.get(2) {
        Some(t) => match serde_json::from_str(t) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("params: {e}");
                return 2;
            }
        },
        None => json!({}),
    };
    let Some(Mode::AppServer { sock, .. }) = mode(session) else {
        eprintln!("no app-server lane for session {session}");
        return 1;
    };
    let mut rpc = match crate::codexrpc::Rpc::connect(&sock, Duration::from_secs(5)) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let res = rpc.call(method, params, Duration::from_secs(10));
    let _ = rpc.wait_for(Duration::from_millis(1000), |_| false);
    match res {
        Ok(v) => println!("{}", json!({"result": v, "events": rpc.take_events()})),
        Err(e) => {
            println!("{}", json!({"error": e, "events": rpc.take_events()}));
            return 1;
        }
    }
    0
}

/// Whether the helper may run the usual launch it falls back to. That
/// terminal checks folder trust at startup (`codextrust::Terminal::Plain`),
/// unlike the lane's own, so a launch let through because the lane's terminal
/// never asks would sit at Codex's prompt there. A forced launch starts anyway
/// (what `--force` means); otherwise this is the refusal to print and record,
/// or `None` to start.
fn fallback_refusal(forced: bool, trust: impl FnOnce() -> Result<(), String>) -> Option<String> {
    if forced {
        return None;
    }
    let why = trust().err()?;
    Some(format!(
        "{why}. Codex was not started: close this session (`open` reuses a live one), then open the place again \
         once it is allowed, or with --force to start Codex at that prompt"
    ))
}

fn run_terminal(bin: &str, args: &[String], dir: &str) -> i32 {
    match spawn_foreground(crate::childenv::command(bin).current_dir(dir).args(args)) {
        Ok(mut c) => {
            let rc = c.wait().ok().and_then(|s| s.code()).unwrap_or(1);
            take_back_tty();
            rc
        }
        Err(e) => {
            eprintln!("worktrees: could not run {bin}: {e}");
            127
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fallback is Codex's own screen, which asks for folder trust where
    /// the lane's terminal does not: refused there unless forced, in words
    /// that say how to start it.
    #[test]
    fn the_fallback_terminal_is_refused_where_codex_would_ask_unless_forced() {
        let ask = || Err::<(), String>(format!("Codex hasn't been told to trust /r yet; {}. Allow it", crate::codextrust::PROMPT_PHRASE));
        let why = fallback_refusal(false, ask).expect("refused where Codex would ask");
        assert!(why.contains(crate::codextrust::PROMPT_PHRASE) && why.contains("not started") && why.contains("--force"), "{why}");
        assert!(why.contains("close this session"), "`open` reuses a live session, so the way back starts with closing it: {why}");
        assert_eq!(fallback_refusal(false, || Ok(())), None, "where Codex will not ask, it starts");
        assert_eq!(fallback_refusal(true, || panic!("a forced launch asks nothing")), None);
        // What the launch's wait reads back: only a screen record marked refused.
        let launch = 1_765_000_001_000; // epoch milliseconds
        let rec = |at_ms: i64| json!({"mode": "screen", "reason": "r", "refused": true, "at_ms": at_ms});
        assert_eq!(refusal_in(&rec(launch + 1), launch).as_deref(), Some("r"));
        assert_eq!(refusal_in(&json!({"mode": "screen", "reason": "r", "at_ms": launch + 1}), launch), None, "a fallback that started Codex");
        assert_eq!(refusal_in(&json!({"mode": "appserver", "server_pid": 1}), launch), None);
        // The lane directory outlives a run: an earlier launch's refusal is
        // still there when the next launch starts waiting. `new`, `close` and
        // `open --force` ran inside one second on 2026-12-12, so the stamps
        // are milliseconds: 400 ms before the launch is an earlier run's.
        assert_eq!(refusal_in(&rec(launch - 400), launch), None, "an earlier run's, in the same second");
        assert_eq!(refusal_in(&json!({"mode": "screen", "reason": "r", "refused": true}), launch), None, "undated");
    }

    #[test]
    fn overrides_go_to_the_server_and_the_rest_stays_the_terminals() {
        let w: Vec<String> = ["-c", "a=1", "--no-alt-screen", "--approve-for-me", "--config", "b=2", "-m", "x", "resume", "id"].iter().map(|s| s.to_string()).collect();
        let (cs, rest) = split_overrides(&w);
        assert_eq!(cs, ["a=1", "b=2"]);
        assert_eq!(rest, ["--no-alt-screen", "--approve-for-me", "-m", "x", "resume", "id"]);
        let (cs, rest) = split_overrides(&["--config=a=1".to_string(), "-c=b=2".to_string(), "x".to_string()]);
        assert_eq!((cs, rest), (vec!["a=1".to_string(), "b=2".to_string()], vec!["x".to_string()]));
    }

    #[test]
    fn a_switch_resumes_the_thread_with_the_launch_flags_and_never_the_opener() {
        let w = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let base = w(&["--remote", "unix:///tmp/x/s", "--no-alt-screen", "--approve-for-me", "-m", "gpt-old", "Read .planning/brief.md and begin."]);
        assert_eq!(
            resume_words(&base, "t-1", Some("gpt-new"), Some("high")),
            w(&["--remote", "unix:///tmp/x/s", "--no-alt-screen", "--approve-for-me", "resume", "t-1", "--model=gpt-new", "-c", "model_reasoning_effort=\"high\""])
        );
        let again = w(&["--remote", "unix:///tmp/x/s", "--no-alt-screen", "resume", "t-0", "--model=gpt-x"]);
        assert_eq!(resume_words(&again, "t-1", None, None), w(&["--remote", "unix:///tmp/x/s", "--no-alt-screen", "resume", "t-1"]));
        let sw = Switch { model: Some("gpt-new".into()), effort: None, at: 0, by: "chat".into() };
        let cs = switched_overrides(&w(&["forced_login_method=chatgpt", "model=\"gpt-old\"", "model_reasoning_effort=low"]), &sw);
        assert_eq!(cs, w(&["forced_login_method=chatgpt", "model_reasoning_effort=low", "model=\"gpt-new\""]));
    }

    /// A switch record carries words onto Codex's command line, so it is held
    /// to the launch's rule where it is written and again where it is read.
    #[test]
    fn a_switch_never_carries_a_flag() {
        let sw = |m: Option<&str>, e: Option<&str>| Switch { model: m.map(String::from), effort: e.map(String::from), at: 1, by: "chat".into() };
        assert!(sw(Some("gpt-6-luna"), Some("high")).check().is_ok());
        assert!(sw(Some("openai/gpt-x:1.5"), None).check().is_ok());
        for bad in [sw(Some("--dangerously-bypass-approvals-and-sandbox"), None), sw(Some("-c"), None), sw(Some("a b"), None), sw(None, Some("x\" -c y")), sw(None, Some("")), sw(None, None)] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_switch_keeps_what_it_does_not_change() {
        let cat = crate::codexmodels::parse(include_str!("../tests/fixtures/codex-models/0.174.0/models_cache.json"));
        let from = (Some("gpt-6-luna".to_string()), Some("low".to_string()));
        let only_effort = Switch { model: None, effort: Some("medium".into()), at: 1, by: "chat".into() };
        let e = effective(&only_effort, &from, &cat);
        assert_eq!((e.model.as_deref(), e.effort.as_deref()), (Some("gpt-6-luna"), Some("medium")), "the model stays");
        let only_model = Switch { model: Some("gpt-6.2-sol".into()), effort: None, at: 1, by: "chat".into() };
        let e = effective(&only_model, &from, &cat);
        assert_eq!((e.model.as_deref(), e.effort.as_deref()), (Some("gpt-6.2-sol"), Some("low")), "the effort stays where the new model offers it");
        let unknown = (Some("gpt-6-luna".to_string()), Some("not-a-level".to_string()));
        assert_eq!(effective(&only_model, &unknown, &cat).effort, None, "an effort the model lacks is left to its default");
    }

    #[test]
    fn a_lane_socket_is_short_private_and_keyed_on_the_session() {
        let long = "x".repeat(300);
        let a = sock_path(&long);
        assert!(a.as_os_str().len() <= SOCK_MAX, "{}", a.display());
        assert_ne!(sock_path("proj-a"), sock_path("proj-b"));
        assert_eq!(sock_path("proj-a"), sock_path("proj-a"));
    }

    #[test]
    fn no_state_is_no_mode() {
        assert_eq!(mode("a-session-that-never-ran"), None);
    }
}
