//! Thin typed wrappers over the `git` CLI (always `git -C <cwd>`), mirroring the
//! bash invocations 1:1. Shelling out (not gix/git2) is deliberate: it preserves
//! git's own worktree-add DWIM and the stale-dir upward-resolution trap exactly,
//! and keeps the bats fake-git PATH shim intercepting the compiled binary.

use std::process::{Command, Output};

/// Every git this crate runs (through `childenv`, like every spawn: under an
/// AppImage its `LD_LIBRARY_PATH` would have the user's git load the
/// AppImage's copies of the libraries git links).
fn git_cmd() -> Command {
    crate::childenv::command("git")
}

/// Why a git that did not succeed did not: its own words or, when it had none,
/// how it ended. One that crashed or was killed says nothing.
pub fn why(out: &Output) -> String {
    match String::from_utf8_lossy(&out.stderr).trim() {
        "" => format!("no reason given ({})", out.status),
        said => said.to_string(),
    }
}

pub fn git(cwd: &str, args: &[&str]) -> std::io::Result<Output> {
    git_cmd().arg("-C").arg(cwd).args(args).output()
}

/// `git -C cwd <args>` with `input` on stdin. For the one invocation whose `-z`
/// is `--stdin`-only (`check-ignore`), where NUL-delimited is the only form git
/// will not C-quote back. Safe against a pipe deadlock only because that command
/// writes at most one path per path read, and `init.rs` bounds the list.
pub fn git_stdin(cwd: &str, args: &[&str], input: &[u8]) -> std::io::Result<Output> {
    use std::io::Write;
    let mut child = git_cmd()
        .arg("-C")
        .arg(cwd)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()?;
    if let Some(mut si) = child.stdin.take() {
        // Errors ignored on purpose: git closing the pipe early is its answer,
        // not a reason to leave a child unreaped. Dropped here, so git sees EOF.
        let _ = si.write_all(input);
    }
    child.wait_with_output()
}

/// Trimmed stdout on success, else `None` (stderr silenced, like `2>/dev/null`).
pub fn git_out(cwd: &str, args: &[&str]) -> Option<String> {
    let o = git(cwd, args).ok()?;
    if o.status.success() {
        Some(String::from_utf8_lossy(&o.stdout).trim_end_matches('\n').to_string())
    } else {
        None
    }
}

/// Did the command exit 0? (For `show-ref --verify -q`, guards, etc.)
pub fn git_ok(cwd: &str, args: &[&str]) -> bool {
    git(cwd, args).map(|o| o.status.success()).unwrap_or(false)
}

/// Does HEAD resolve to a commit? False for an unborn HEAD — a `git init`ed repo
/// with no commits, where branch refs exist in name only and every start-point
/// (`main`, `HEAD`, …) is an invalid object name.
pub fn has_commits(cwd: &str) -> bool {
    git_ok(cwd, &["rev-parse", "--verify", "--quiet", "HEAD"])
}

/// How many commits the worktree `dir` stands on that no branch, tag or
/// remote-tracking ref has: only a detached HEAD can have any, and they go
/// with its folder. `None`: git could not say. A `dir` with no `.git` of its
/// own is one of those, since git would answer for the repository around it.
/// The one count every removal asks, with [`would_lose`].
pub fn unheld(dir: &str) -> Option<u64> {
    own_git(dir)?;
    git_out(dir, &["rev-list", "--count", "HEAD", "--not", "--branches", "--tags", "--remotes"])?.trim().parse().ok()
}

/// The full id of the commit the worktree `dir` stands on.
pub fn head_id(dir: &str) -> Option<String> {
    own_git(dir)?;
    git_out(dir, &["rev-parse", "--verify", "-q", "HEAD^{commit}"])
}

fn own_git(dir: &str) -> Option<()> {
    std::path::Path::new(dir).join(".git").exists().then_some(())
}

/// Why a removal without force refuses at this count of [`unheld`] commits;
/// `None` where nothing would be lost.
pub fn would_lose(unheld: Option<u64>) -> Option<String> {
    match unheld {
        Some(0) => None,
        Some(n) => Some(format!("the place has no branch, and {n} commit{} would be lost with it", if n == 1 { "" } else { "s" })),
        None => Some("git could not say whether commits would be lost with the place".into()),
    }
}

pub fn have_git() -> bool {
    // A YES is remembered for the process: `Project::discover` asks every
    // time — once per registered project on a cross-project listing (#407
    // review) — and git does not vanish under a running command. A NO is
    // never remembered: the app asks before `fixup_gui_path()` can have run,
    // and a cached false would outlive the PATH that fixes it.
    static HAVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if HAVE.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    let ok = git_cmd().arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
    if ok {
        HAVE.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    ok
}

/// Set once by a process whose STDOUT is a wire protocol (`worktrees mcp`:
/// newline-delimited JSON-RPC). From then on git's own output — "HEAD is now
/// at …", "branch 'x' set up to track …" — goes to STDERR instead, because a
/// non-JSON line on stdout is a parse error for the client. The CLI never sets
/// it, so a terminal sees exactly what it always did.
static STDOUT_IS_PROTOCOL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_stdout_is_protocol() {
    STDOUT_IS_PROTOCOL.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn stdout_is_protocol() -> bool {
    STDOUT_IS_PROTOCOL.load(std::sync::atomic::Ordering::Relaxed)
}

/// Run `git -C cwd <args>` inheriting stdio (git's own messages reach the
/// terminal, like the bash CLI's un-redirected mutating commands). Returns
/// whether it exited 0. Under `set_stdout_is_protocol`, git's stdout is sent
/// to stderr.
pub fn git_status(cwd: &str, args: &[&str]) -> bool {
    let mut c = git_cmd();
    c.arg("-C").arg(cwd).args(args);
    if stdout_is_protocol() {
        c.stdout(std::io::stderr());
    }
    c.status().map(|s| s.success()).unwrap_or(false)
}

/// CAPTURED variant of `git_status` for callers that must surface git's own
/// failure reason (the app's inherited stderr goes to the launchd void).
/// Behaviour is a superset of `git_status`:
///  - SUCCESS: git's stdout/stderr are written straight through to this
///    process's stdout/stderr as RAW BYTES — no reformatting, no added
///    newlines — so the CLI is byte-identical to the inherited-stdio path and
///    bats stays green. Returns `Ok(())`.
///  - FAILURE: nothing is passed through; returns `Err(stderr)` (trimmed; a
///    spawn error says itself, and an empty stderr how git ended: [`why`]) so the
///    caller can route git's real message through `ui.error`.
pub fn git_status_captured(cwd: &str, args: &[&str]) -> std::result::Result<(), String> {
    use std::io::Write;
    let out = match git_cmd().arg("-C").arg(cwd).args(args).output() {
        Ok(o) => o,
        Err(e) => return Err(e.to_string()),
    };
    if out.status.success() {
        // Passthrough as raw bytes to preserve the exact terminal output —
        // to stderr when stdout is a protocol (`set_stdout_is_protocol`).
        if stdout_is_protocol() {
            let _ = std::io::stderr().write_all(&out.stdout);
        } else {
            let _ = std::io::stdout().write_all(&out.stdout);
            let _ = std::io::stdout().flush();
        }
        let _ = std::io::stderr().write_all(&out.stderr);
        let _ = std::io::stderr().flush();
        Ok(())
    } else {
        Err(why(&out))
    }
}
