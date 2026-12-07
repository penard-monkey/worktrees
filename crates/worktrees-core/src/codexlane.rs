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

/// Longest socket path macOS accepts is 104 bytes (with the NUL).
const SOCK_MAX: usize = 100;

/// The 0700 directory of one lane's server.
pub fn lane_dir(session: &str) -> PathBuf {
    let h = Sha256::digest(session.as_bytes());
    let id: String = h.iter().take(6).map(|b| format!("{b:02x}")).collect();
    let uid = unsafe { libc::geteuid() };
    // Resolved NOW, so the length is judged on what the kernel will see.
    let base = std::fs::canonicalize("/tmp").unwrap_or_else(|_| PathBuf::from("/tmp"));
    base.join(format!("wt-cx-{uid}")).join(id)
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

fn write_state(session: &str, v: serde_json::Value) {
    let _ = crate::fsx::write_atomic(&state_path(session), v.to_string().as_bytes(), Some(std::os::unix::fs::PermissionsExt::from_mode(0o600)));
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
    let pid = SERVER_PID.load(std::sync::atomic::Ordering::SeqCst);
    if pid > 0 {
        unsafe { libc::kill(pid, libc::SIGTERM) };
    }
    unsafe { libc::_exit(143) };
}

/// `worktrees codex-lane --session S --dir D -- <codex> <terminal words…>`.
/// Exit status is the terminal's.
pub fn cmd_lane(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--probe") {
        println!("{LANE_PROBE}");
        return 0;
    }
    let mut session = String::new();
    let mut dir = String::new();
    let mut i = 0;
    while i < args.len() && args[i] != "--" {
        match args[i].as_str() {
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
        eprintln!("worktrees: Codex app-server not used ({why}); starting Codex the usual way.");
        write_state(&session, json!({"mode": "screen", "reason": why}));
        run_terminal(&bin, &words, &dir)
    };

    let lane = lane_dir(&session);
    let sock = sock_path(&session);
    if sock.as_os_str().len() > SOCK_MAX {
        return screen(format!("the socket path is {} bytes, over macOS's limit", sock.as_os_str().len()));
    }
    if let Some(parent) = lane.parent() {
        let _ = std::fs::create_dir_all(parent);
        let _ = set_mode(parent, 0o700);
    }
    sweep_stale(lane.parent());
    let _ = std::fs::remove_dir_all(&lane);
    if let Err(e) = std::fs::create_dir(&lane).and_then(|_| set_mode(&lane, 0o700)) {
        return screen(format!("could not make {}: {e}", lane.display()));
    }
    match crate::codexproto::installed_drift(&bin) {
        Ok(d) if d.is_empty() => {}
        Ok(d) => return screen(format!("this Codex's app-server no longer matches the pinned protocol: {}", d.join("; "))),
        Err(e) => return screen(format!("could not read Codex's protocol: {e}")),
    }

    let (cs, tui_rest) = split_overrides(&words);
    let log = std::fs::File::create(lane.join("server.log")).ok();
    let mut server = Command::new(&bin);
    server.current_dir(&dir).arg("app-server").arg("--listen").arg(format!("unix://{}", sock.display()));
    for c in &cs {
        server.arg("-c").arg(c);
    }
    server.stdin(Stdio::null());
    match log {
        Some(f) => {
            server.stdout(f.try_clone().unwrap_or_else(|_| std::fs::File::create("/dev/null").unwrap()));
            server.stderr(f);
        }
        None => {
            server.stdout(Stdio::null()).stderr(Stdio::null());
        }
    }
    let mut child = match server.spawn() {
        Ok(c) => c,
        Err(e) => return screen(format!("could not start `codex app-server`: {e}")),
    };
    SERVER_PID.store(child.id() as i32, std::sync::atomic::Ordering::SeqCst);
    unsafe {
        libc::signal(libc::SIGHUP, on_signal as usize);
        libc::signal(libc::SIGTERM, on_signal as usize);
    }
    // The startup race: neither the terminal nor worktrees connects until the
    // socket answers.
    let mut ready = false;
    for _ in 0..100 {
        if let Ok(Some(st)) = child.try_wait() {
            let tail = std::fs::read_to_string(lane.join("server.log")).unwrap_or_default();
            let tail = tail.lines().last().unwrap_or("").to_string();
            SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
            return screen(format!("`codex app-server` exited ({st}) at startup: {tail}"));
        }
        if sock.exists() && crate::codexrpc::answers(&sock, Duration::from_millis(1500)) {
            ready = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    if !ready {
        kill_server(&mut child);
        SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
        return screen("the app-server did not answer within 10 s".into());
    }
    write_state(&session, json!({"mode": "appserver", "server_pid": child.id(), "since": crate::sysclock::now_epoch()}));

    // The `-c` words go to the SERVER only: the remote terminal refuses some
    // (`sandbox_workspace_write.writable_roots overrides are not supported with
    // --remote. Configure additional workspace roots on the server`, 0.174.0)
    // and the server's apply to every thread it hosts (measured: effort, trust,
    // network access).
    let mut tui = vec!["--remote".to_string(), format!("unix://{}", sock.display())];
    tui.extend(tui_rest);
    let began = std::time::Instant::now();
    let rc = run_terminal(&bin, &tui, &dir);
    kill_server(&mut child);
    SERVER_PID.store(0, std::sync::atomic::Ordering::SeqCst);
    // A terminal that dies at once is a lane that never started: say so and
    // start Codex the usual way, never leave an empty pane.
    if rc != 0 && began.elapsed() < Duration::from_secs(5) {
        return screen(format!("the --remote terminal exited with status {rc} after {} ms", began.elapsed().as_millis()));
    }
    let _ = std::fs::remove_dir_all(&lane);
    rc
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

fn set_mode(p: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))
}

fn run_terminal(bin: &str, args: &[String], dir: &str) -> i32 {
    match Command::new(bin).current_dir(dir).args(args).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => {
            eprintln!("worktrees: could not run {bin}: {e}");
            127
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_go_to_the_server_and_the_rest_stays_the_terminals() {
        let w: Vec<String> = ["-c", "a=1", "--no-alt-screen", "--approve-for-me", "--config", "b=2", "-m", "x", "resume", "id"].iter().map(|s| s.to_string()).collect();
        let (cs, rest) = split_overrides(&w);
        assert_eq!(cs, ["a=1", "b=2"]);
        assert_eq!(rest, ["--no-alt-screen", "--approve-for-me", "-m", "x", "resume", "id"]);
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
