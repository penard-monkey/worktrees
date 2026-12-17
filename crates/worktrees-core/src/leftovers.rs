//! What a place leaves running once its session is gone.
//!
//! `close` and `rm` end a place's tmux sessions, and that is all they ever
//! did. A process that leaves the session's process tree survives it: a
//! Gradle or Kotlin daemon, `adb fork-server`, anything under `nohup` or
//! `setsid`, a dev server started in the background. A collaborator found a
//! valleos lane's daemons reparented to launchd days later (2026-12-06), and
//! nothing had said a word.
//!
//! A LEFTOVER of a place is a process that is still running after its
//! sessions ended and that either
//!   - descended from one of the place's panes when the kill was decided
//!     (`Before`: the pane pids' process trees, snapshotted FIRST), or
//!   - started under one of them and left long before: a daemon that forked
//!     and called `setsid` hangs from launchd by close time, but its
//!     environment still says `TMUX_PANE=%<id>` and `TMUX=<socket>,…` of the
//!     pane that started it (measured with a fork+setsid `sleep`, cwd /tmp,
//!     which the tree and the cwd both missed). macOS 27 does not show the
//!     environment of Apple's own platform binaries (`/bin/sleep`, the
//!     system perl), so such a process is found only by the two other
//!     rules; a JVM, adb, node or python from anywhere else shows it, or
//!   - has its current directory inside the place's tree (`(main)`'s
//!     `.worktrees/` excluded: those are the other places),
//! and is none of these: a process under a pane that is still live (another
//! session's), an ancestor of one (the tmux server), this process, its
//! ancestors or descendants (serve's dock shells, which serve ends itself),
//! a `worktrees serve` and what it runs, and the tmux server the place ran
//! on. Never by name and never by pattern: a process is in the list for one
//! of the reasons above.
//!
//! **Only what is traced to the place's panes is ever signalled** (`Why::Pane`,
//! by `--kill-leftovers`), and then only the listed pids, each re-read by pid,
//! command and start time first (`stop`). A process that is on the list for
//! its cwd alone is NAMED, with a `kill` line for a person to run: a Terminal
//! shell, an editor, its language server or another tmux server's pane cd'd
//! into the place look exactly like a forgotten daemon from here.
//!
//! **And nothing is signalled unless tmux answered** (`Found::sure`): the
//! protection of other sessions' processes is the live pane list, so a
//! `list-panes` that fails leaves the list unprotected. tmux says "no server
//! running" both when there is none and when a busy server refuses a
//! connection, so that answer counts as "no live pane" only once the server
//! the place ran on (`Before`'s server pid) is gone too.
//!
//! Every read is the real `ps` by absolute path (the bats suite shims `ps`
//! for tmux's tty queries) and `procinfo::cwd`, which needs no spawn.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::ui::Ui;

/// One row of `ps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    pub zombie: bool,
    /// `etime`, ps's own `[[dd-]hh:]mm:ss`.
    pub age: String,
    pub cmd: String,
}

/// `ps -A -o pid=,ppid=,stat=,etime=,command=`, parsed. `command` is last
/// because it holds spaces.
pub fn parse_ps(text: &str) -> Vec<Proc> {
    text.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let pid = f.next()?.parse().ok()?;
            let ppid = f.next()?.parse().ok()?;
            let stat = f.next()?;
            let age = f.next()?.to_string();
            let cmd = f.collect::<Vec<_>>().join(" ");
            Some(Proc { pid, ppid, zombie: stat.starts_with('Z'), age, cmd })
        })
        .collect()
}

/// Every process on the machine, from the real `ps`. Empty when it cannot
/// run, which makes every caller here report nothing rather than guess.
pub fn snapshot() -> Vec<Proc> {
    crate::childenv::command("/bin/ps")
        .args(["-A", "-o", "pid=,ppid=,stat=,etime=,command="])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map(|o| parse_ps(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

/// `roots` and every process below them.
pub fn descendants(procs: &[Proc], roots: &HashSet<u32>) -> HashSet<u32> {
    let mut kids: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in procs {
        kids.entry(p.ppid).or_default().push(p.pid);
    }
    let mut out: HashSet<u32> = HashSet::new();
    let mut stack: Vec<u32> = roots.iter().copied().collect();
    while let Some(p) = stack.pop() {
        if out.insert(p) {
            stack.extend(kids.get(&p).into_iter().flatten().copied());
        }
    }
    out
}

/// The ancestors of every pid in `of` (not the pids themselves), up to init.
pub fn ancestors(procs: &[Proc], of: &HashSet<u32>) -> HashSet<u32> {
    let parent: HashMap<u32, u32> = procs.iter().map(|p| (p.pid, p.ppid)).collect();
    let mut out = HashSet::new();
    for &p in of {
        let mut cur = p;
        for _ in 0..64 {
            match parent.get(&cur) {
                Some(&pp) if pp > 1 && out.insert(pp) => cur = pp,
                _ => break,
            }
        }
    }
    out
}

/// What a place's panes were running when its close was decided: the pane
/// pids' process trees, with each process's command so a pid reused since
/// is not mistaken for it.
#[derive(Debug, Default, Clone)]
pub struct Before {
    tree: HashMap<u32, String>,
    /// The panes' ids (`%7`) and their server, as `TMUX` begins:
    /// `<socket>,<server pid>`. Pane ids are per server AND restart at `%0`
    /// with a new one on the same socket (the last session's close ends the
    /// server), so the socket alone let a new place claim an old place's
    /// daemon (measured: `%0` twice on one socket, 2026-12-06).
    panes: HashSet<String>,
    socket: Option<String>,
}

impl Before {
    /// Snapshot the panes of `sessions` (exact names) and everything under
    /// them. Taken BEFORE `kill-session`, because after it a daemon that
    /// outlived its shell has been reparented and no longer says where it
    /// came from.
    pub fn of_sessions(sessions: &[String]) -> Before {
        let Some(panes) = crate::tmux::PaneList::fetch_unnamed() else { return Before::default() };
        let mine: Vec<&crate::tmux::Pane> = panes.panes().iter().filter(|p| sessions.iter().any(|s| *s == p.session)).collect();
        let roots: HashSet<u32> = mine.iter().filter_map(|p| p.pid.as_deref()?.parse().ok()).collect();
        if roots.is_empty() {
            return Before::default();
        }
        let mut b = Before::from_procs(&snapshot(), &roots);
        b.panes = mine.iter().filter_map(|p| p.id.clone()).collect();
        b.socket = crate::tmux::tmux(&["display-message", "-p", "-t", &format!("={}:", sessions[0]), "#{socket_path},#{pid}"])
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty());
        b
    }

    pub fn from_procs(procs: &[Proc], roots: &HashSet<u32>) -> Before {
        let d = descendants(procs, roots);
        Before { tree: procs.iter().filter(|p| d.contains(&p.pid)).map(|p| (p.pid, p.cmd.clone())).collect(), ..Before::default() }
    }

    /// The same, with the panes' marker (for tests).
    pub fn with_marker(mut self, panes: &[&str], socket: &str) -> Before {
        self.panes = panes.iter().map(|p| p.to_string()).collect();
        self.socket = Some(socket.to_string());
        self
    }

    fn holds(&self, p: &Proc) -> bool {
        self.tree.get(&p.pid).is_some_and(|c| *c == p.cmd)
    }

    /// Does an environment with these `TMUX_PANE` and `TMUX` values name one
    /// of the place's panes on the same server?
    fn marks(&self, pane: Option<String>, tmux: Option<String>) -> bool {
        let (Some(pane), Some(tmux), Some(sock)) = (pane, tmux, self.socket.as_deref()) else { return false };
        let mut f = tmux.splitn(3, ',');
        let server = format!("{},{}", f.next().unwrap_or(""), f.next().unwrap_or(""));
        self.panes.contains(&pane) && server == sock
    }

    pub fn is_empty(&self) -> bool {
        self.tree.is_empty() && self.panes.is_empty()
    }

    /// The pid of the tmux server the place's panes ran on.
    fn server_pid(&self) -> Option<u32> {
        self.socket.as_deref()?.rsplit(',').next()?.parse().ok()
    }
}

/// Why a process is on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    /// It descended from one of the place's panes.
    Pane,
    /// Its current directory is inside the place.
    Cwd,
}

/// One process a place left running.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Leftover {
    pub pid: u32,
    pub age: String,
    pub cmd: String,
    pub why: Why,
    /// A booted iOS simulator this process names (`launchd_sim`'s device
    /// path, `-destination id=…`, `simctl … <udid>`), to shut down by its own
    /// id. Never `all`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulator: Option<String>,
    /// When it started (epoch seconds): with `cmd`, what `stop` checks the
    /// pid still is before it signals.
    #[serde(skip)]
    pub start: Option<i64>,
}

/// What `find` saw.
#[derive(Debug, Default, Clone)]
pub struct Found {
    pub list: Vec<Leftover>,
    /// tmux answered for its live panes (or is certainly gone), so the
    /// protected set is whole. Nothing is signalled otherwise.
    pub sure: bool,
}

impl Found {
    fn pids(&self, why: Why) -> Vec<String> {
        self.list.iter().filter(|l| l.why == why).map(|l| l.pid.to_string()).collect()
    }
}

/// What is protected whatever its cwd or ancestry: see the module doc.
fn protected(procs: &[Proc], live_pane_pids: &HashSet<u32>, server: Option<u32>) -> HashSet<u32> {
    let me = std::process::id();
    let mut keep = descendants(procs, live_pane_pids);
    keep.extend(ancestors(procs, live_pane_pids));
    let mine: HashSet<u32> = [me].into();
    keep.extend(descendants(procs, &mine));
    keep.extend(ancestors(procs, &mine));
    let serves: HashSet<u32> = procs.iter().filter(|p| is_serve(&p.cmd)).map(|p| p.pid).collect();
    keep.extend(descendants(procs, &serves));
    keep.insert(1);
    // The server the place ran on: an ancestor of every live pane, so
    // protected above whenever tmux answers, and here when it does not.
    keep.extend(server);
    keep
}

/// `<…/>riverpup serve …`: the engine, which ends its own dock shells. A
/// Worktrees engine's (`worktrees serve`) are protected too: they are another
/// program's, and Riverpup never ends them.
fn is_serve(cmd: &str) -> bool {
    let mut w = cmd.split_whitespace();
    let bin = w.next().unwrap_or("");
    let name = Path::new(bin).file_name().and_then(|n| n.to_str()).unwrap_or("");
    (crate::profile::is_cli_name(name) || name == crate::profile::WORKTREES_CLI_NAME) && w.next() == Some("serve")
}

/// Is `cwd` inside `root` (component-wise), and not under `except`?
pub fn inside(cwd: &Path, root: &Path, except: Option<&Path>) -> bool {
    cwd.starts_with(root) && !except.is_some_and(|e| cwd.starts_with(e))
}

/// The pure half of `find`: the leftovers in `procs`, given the place's
/// pre-kill tree, its root, the live panes' pids, each process's cwd and its
/// environment's variables.
pub fn judge(
    procs: &[Proc],
    before: &Before,
    root: &Path,
    except: Option<&Path>,
    live_pane_pids: &HashSet<u32>,
    cwd_of: impl Fn(u32) -> Option<PathBuf>,
    env_of: impl Fn(u32, &str) -> Option<String>,
) -> Vec<Leftover> {
    let keep = protected(procs, live_pane_pids, before.server_pid());
    let mut out: Vec<Leftover> = procs
        .iter()
        .filter(|p| !p.zombie && !keep.contains(&p.pid))
        .filter_map(|p| {
            let why = if before.holds(p) || (!before.panes.is_empty() && before.marks(env_of(p.pid, "TMUX_PANE"), env_of(p.pid, "TMUX"))) {
                Why::Pane
            } else if cwd_of(p.pid).is_some_and(|c| inside(&c, root, except)) {
                Why::Cwd
            } else {
                return None;
            };
            Some(Leftover { pid: p.pid, age: p.age.clone(), cmd: p.cmd.clone(), why, simulator: None, start: None })
        })
        .collect();
    out.sort_by_key(|l| l.pid);
    out
}

/// How long `find` waits for the killed panes' processes to finish exiting
/// (a SIGHUP'd shell takes a moment), at most.
const SETTLE: Duration = Duration::from_millis(1500);

/// The leftovers of the place at `root` (`except`: `(main)`'s `.worktrees/`)
/// now, `before` being its pre-kill tree. Waits up to `SETTLE` for the
/// killed panes' processes to go, then reads once more.
pub fn find(before: &Before, root: &Path, except: Option<&Path>) -> Found {
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let except = except.map(|e| std::fs::canonicalize(e).unwrap_or_else(|_| e.to_path_buf()));
    if !before.is_empty() {
        let until = Instant::now() + SETTLE;
        let mut last = usize::MAX;
        let mut steady = 0;
        while Instant::now() < until {
            let n = snapshot().iter().filter(|p| !p.zombie && before.holds(p)).count();
            if n == 0 {
                break;
            }
            steady = if n == last { steady + 1 } else { 0 };
            if steady >= 3 {
                break;
            }
            last = n;
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let live = crate::tmux::PaneList::fetch_unnamed().map(|pl| pl.panes().iter().filter_map(|p| p.pid.as_deref()?.parse().ok()).collect());
    let procs = snapshot();
    let (live, sure) = settle_live(live, crate::tmux::sessions_up(), before.server_pid(), &procs);
    let env = |pid: u32, name: &str| crate::procinfo::env_var(pid as i32, name);
    let mut list = judge(&procs, before, &root, except.as_deref(), &live, crate::procinfo::cwd, env);
    for l in list.iter_mut() {
        l.start = crate::procinfo::start_epoch(l.pid as i32);
    }
    name_simulators(&mut list);
    Found { list, sure }
}

/// The live panes' pids, and whether they are known: tmux's list, or none
/// when tmux says there is no server AND the place's server (`server`) is
/// not in `procs` any more; otherwise none, not known (module doc).
pub fn settle_live(live: Option<HashSet<u32>>, up: crate::tmux::Up, server: Option<u32>, procs: &[Proc]) -> (HashSet<u32>, bool) {
    if let Some(l) = live {
        return (l, true);
    }
    let server_gone = server.is_none_or(|s| !procs.iter().any(|p| p.pid == s && !p.zombie));
    (HashSet::new(), up == crate::tmux::Up::NoServer && server_gone)
}

/// The first UUID-shaped word in `s` (8-4-4-4-12 hex), uppercased.
pub fn udid_in(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let shape = [8usize, 4, 4, 4, 12];
    let len = 36;
    (0..b.len().saturating_sub(len - 1)).find_map(|i| {
        if i > 0 && b[i - 1].is_ascii_hexdigit() {
            return None;
        }
        let w = &b[i..i + len];
        let mut at = 0;
        for (k, n) in shape.iter().enumerate() {
            if !w[at..at + n].iter().all(u8::is_ascii_hexdigit) {
                return None;
            }
            at += n;
            if k < 4 {
                if w[at] != b'-' {
                    return None;
                }
                at += 1;
            }
        }
        if b.get(i + len).is_some_and(u8::is_ascii_hexdigit) {
            return None;
        }
        Some(String::from_utf8_lossy(w).to_ascii_uppercase())
    })
}

/// Name the booted simulator each leftover points at, if any. macOS only;
/// one `simctl` call, and only when some leftover holds a UDID at all.
fn name_simulators(out: &mut [Leftover]) {
    if !cfg!(target_os = "macos") || !out.iter().any(|l| udid_in(&l.cmd).is_some()) {
        return;
    }
    let mut c = crate::childenv::command("xcrun");
    c.args(["simctl", "list", "devices", "booted"]).stdin(std::process::Stdio::null());
    let Ok(o) = crate::proc::run_deadline(c, 5) else {
        return;
    };
    let booted = String::from_utf8_lossy(&o.stdout).to_ascii_uppercase();
    for l in out.iter_mut() {
        l.simulator = udid_in(&l.cmd).filter(|u| booted.contains(u.as_str()));
    }
}

/// How long `stop` waits between TERM and KILL.
const STOP_GRACE: Duration = Duration::from_secs(3);

/// TERM exactly these pids, then KILL whichever of them is still the same
/// process (pid, command and start time) after `STOP_GRACE`. Answers the
/// pids still running at the end.
pub fn stop(list: &[Leftover]) -> Vec<u32> {
    let same = |procs: &[Proc], l: &Leftover| {
        l.start.is_some()
            && procs.iter().any(|p| p.pid == l.pid && p.cmd == l.cmd && !p.zombie)
            && crate::procinfo::start_epoch(l.pid as i32) == l.start
    };
    let now = snapshot();
    let targets: Vec<&Leftover> = list.iter().filter(|l| same(&now, l)).collect();
    for l in &targets {
        // SAFETY: a signal to a pid this run listed and just re-read.
        unsafe { libc::kill(l.pid as libc::pid_t, libc::SIGTERM) };
    }
    let until = Instant::now() + STOP_GRACE;
    loop {
        let now = snapshot();
        let left: Vec<&&Leftover> = targets.iter().filter(|l| same(&now, l)).collect();
        if left.is_empty() {
            return Vec::new();
        }
        if Instant::now() >= until {
            for l in &left {
                // SAFETY: as above, re-read this instant.
                unsafe { libc::kill(l.pid as libc::pid_t, libc::SIGKILL) };
            }
            std::thread::sleep(Duration::from_millis(200));
            let now = snapshot();
            return left.iter().filter(|l| same(&now, l)).map(|l| l.pid).collect();
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn short(cmd: &str, n: usize) -> String {
    if cmd.chars().count() <= n {
        cmd.to_string()
    } else {
        format!("{}…", cmd.chars().take(n - 1).collect::<String>())
    }
}

/// The program word of a command line, for the one-line summary.
fn program(cmd: &str) -> &str {
    let w = cmd.split_whitespace().next().unwrap_or(cmd);
    w.rsplit('/').next().unwrap_or(w)
}

/// Say what `found` is, to a person: one warning (the line the app shows),
/// a row per process, a line per booted simulator, then the `kill` lines a
/// person can run: the pane-traced pids (left out when `stopping`, which
/// `stop_and_say` then does) and, apart, the ones to check first.
pub fn report(ui: &mut dyn Ui, what: &str, found: &Found, stopping: bool) {
    let list = &found.list;
    if list.is_empty() {
        return;
    }
    let names: Vec<String> = list.iter().take(4).map(|l| format!("{} {} ({})", l.pid, program(&l.cmd), l.age)).collect();
    let more = if list.len() > 4 { format!(", +{} more", list.len() - 4) } else { String::new() };
    let n = list.len();
    ui.warn(&format!("{n} process{} still running from {what}: {}{more}", if n == 1 { "" } else { "es" }, names.join(", ")));
    for l in list {
        let why = match l.why {
            Why::Pane => "from a pane",
            Why::Cwd => "cwd inside",
        };
        ui.plain(&format!("  {:>7}  {:>11}  {why:<11}  {}", l.pid, l.age, short(&l.cmd, 100)));
    }
    let mut sims: Vec<&str> = list.iter().filter_map(|l| l.simulator.as_deref()).collect();
    sims.sort();
    sims.dedup();
    for u in sims {
        ui.plain(&format!("  a booted simulator: xcrun simctl shutdown {u}"));
    }
    let (pane, cwd) = (found.pids(Why::Pane), found.pids(Why::Cwd));
    if !found.sure {
        ui.warn("tmux did not list its live panes, so another session's processes cannot be told apart here: nothing is stopped");
        let all: Vec<String> = list.iter().map(|l| l.pid.to_string()).collect();
        ui.plain(&format!("  check each before stopping: kill {}", all.join(" ")));
        return;
    }
    if !pane.is_empty() && !stopping {
        ui.plain(&format!("  stop them: kill {}", pane.join(" ")));
    }
    if !cwd.is_empty() {
        ui.plain(&format!("  not traced to its panes (a terminal or editor open there looks the same), check before stopping: kill {}", cwd.join(" ")));
    }
}

/// `stop` the pane-traced leftovers, said: what was stopped and what refused
/// to go. Nothing when tmux did not answer (`Found::sure`).
pub fn stop_and_say(ui: &mut dyn Ui, found: &Found) {
    if !found.sure {
        return;
    }
    let list: Vec<Leftover> = found.list.iter().filter(|l| l.why == Why::Pane).cloned().collect();
    if list.is_empty() {
        return;
    }
    let left = stop(&list);
    let done = list.len() - left.len();
    if done > 0 {
        ui.info(&format!("stopped {done} leftover process{}", if done == 1 { "" } else { "es" }));
    }
    if !left.is_empty() {
        let pids: Vec<String> = left.iter().map(u32::to_string).collect();
        ui.warn(&format!("still running after TERM and KILL: {}", pids.join(" ")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, cmd: &str) -> Proc {
        Proc { pid, ppid, zombie: false, age: "01:00".into(), cmd: cmd.into() }
    }

    #[test]
    fn ps_rows_parse_with_spaces_in_the_command() {
        let v = parse_ps("  123     1 Ss    01:02:03 /usr/bin/java -jar gradle daemon\n  7 123 Z+ 00:01 (sh)\n");
        assert_eq!(v[0], Proc { pid: 123, ppid: 1, zombie: false, age: "01:02:03".into(), cmd: "/usr/bin/java -jar gradle daemon".into() });
        assert!(v[1].zombie);
    }

    /// The tree is cut by the pre-kill snapshot, not by today's parent: a
    /// daemon the pane started and launchd adopted is still the place's.
    #[test]
    fn a_daemon_reparented_after_the_kill_is_still_the_places() {
        let pre = vec![p(10, 9, "tmux"), p(20, 10, "zsh"), p(30, 20, "gradle daemon"), p(40, 10, "zsh"), p(50, 40, "vim")];
        let before = Before::from_procs(&pre, &[20].into());
        // After: the pane's zsh is gone, the daemon now hangs from launchd; a
        // pid was reused by something else; another session (pane 40) lives.
        let post = vec![p(10, 9, "tmux"), p(30, 1, "gradle daemon"), p(20, 1, "unrelated"), p(40, 10, "zsh"), p(50, 40, "vim")];
        let got = judge(&post, &before, Path::new("/w/r/.worktrees/a"), None, &[40].into(), |_| None, |_, _| None);
        assert_eq!(got.iter().map(|l| (l.pid, l.why)).collect::<Vec<_>>(), vec![(30, Why::Pane)]);
    }

    /// By cwd: inside the place counts; the tmux server, a process under a
    /// LIVE pane, serve's children and `(main)`'s `.worktrees/` never do.
    #[test]
    fn a_cwd_inside_counts_and_the_protected_never_do() {
        let procs = vec![
            p(10, 1, "tmux -L x"),
            p(11, 10, "zsh"),
            p(12, 11, "npm run dev"),
            p(20, 1, "node dev-server.js"),
            p(21, 1, "node elsewhere.js"),
            p(22, 1, "sleep 99"),
            p(30, 1, "/usr/local/bin/riverpup serve --port 1"),
            p(31, 30, "/bin/zsh -l"),
            p(40, 1, "/Users/x/.local/bin/worktrees serve --port 2"),
            p(41, 40, "/bin/zsh -l"),
        ];
        let root = Path::new("/w/r");
        let cwd = |pid: u32| -> Option<PathBuf> {
            Some(PathBuf::from(match pid {
                10 | 11 | 12 | 20 | 31 | 41 => "/w/r/sub",
                22 => "/w/r/.worktrees/other",
                _ => "/tmp",
            }))
        };
        let got = judge(&procs, &Before::default(), root, Some(Path::new("/w/r/.worktrees")), &[11].into(), cwd, |_, _| None);
        assert_eq!(got.iter().map(|l| (l.pid, l.why)).collect::<Vec<_>>(), vec![(20, Why::Cwd)]);
    }

    /// A daemon that detached long before the close (fork + setsid, cwd
    /// elsewhere) is the place's by the pane marker in its environment —
    /// only on the SAME tmux server: pane ids are per server, and a new
    /// server on the same socket numbers its panes from `%0` again.
    #[test]
    fn a_daemon_detached_earlier_is_found_by_its_pane_marker() {
        let procs = vec![p(50, 1, "adb fork-server server"), p(51, 1, "sleep 9"), p(52, 1, "other server's"), p(53, 1, "an earlier server's")];
        let before = Before::default().with_marker(&["%7"], "/tmp/tmux-501/default,123");
        let env = |pid: u32, name: &str| -> Option<String> {
            match (pid, name) {
                (50, "TMUX_PANE") => Some("%7".into()),
                (50, "TMUX") => Some("/tmp/tmux-501/default,123,4".into()),
                (51, "TMUX_PANE") => Some("%8".into()),
                (51, "TMUX") => Some("/tmp/tmux-501/default,123,4".into()),
                (52, "TMUX_PANE") => Some("%7".into()),
                (52, "TMUX") => Some("/tmp/other/sock,9,1".into()),
                // Same socket, same pane id, a server since gone.
                (53, "TMUX_PANE") => Some("%7".into()),
                (53, "TMUX") => Some("/tmp/tmux-501/default,99,0".into()),
                _ => None,
            }
        };
        let got = judge(&procs, &before, Path::new("/w/r/.worktrees/a"), None, &HashSet::new(), |_| None, env);
        assert_eq!(got.iter().map(|l| (l.pid, l.why)).collect::<Vec<_>>(), vec![(50, Why::Pane)]);
    }

    /// Run by `a_childs_environment_is_readable_by_name` only: a process of
    /// our own build that waits.
    #[test]
    #[ignore]
    fn sleeper_for_the_env_probe() {
        if std::env::var_os("WT_LEFTOVER_PROBE").is_some() {
            std::thread::sleep(Duration::from_secs(5));
        }
    }

    /// The kernel read the marker rests on: a child's environment, as it
    /// started, by name. The child is THIS test binary: macOS 27 hides the
    /// environment of Apple's platform binaries (`/bin/sleep`, `/usr/bin/
    /// perl` read empty, through `ps eww` too), and shows it for anything
    /// built elsewhere (measured with a `cc`-built sleep, 2026-12-06).
    #[test]
    fn a_childs_environment_is_readable_by_name() {
        let mut c = crate::childenv::command(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "leftovers::tests::sleeper_for_the_env_probe", "--test-threads=1"])
            .env("WT_LEFTOVER_PROBE", "%42")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        let got = crate::procinfo::env_var(c.id() as i32, "WT_LEFTOVER_PROBE");
        let _ = c.kill();
        let _ = c.wait();
        assert_eq!(got.as_deref(), Some("%42"));
    }

    /// Fail closed: a pane list tmux did not give is "known empty" only when
    /// tmux says there is no server AND the place's own server is gone.
    #[test]
    fn a_pane_list_tmux_did_not_give_is_not_known() {
        use crate::tmux::Up;
        let procs = vec![p(77, 1, "tmux")];
        assert_eq!(settle_live(Some([5].into()), Up::Unknown, None, &procs), ([5].into(), true));
        assert!(!settle_live(None, Up::Unknown, None, &procs).1, "tmux did not say");
        assert!(!settle_live(None, Up::NoServer, Some(77), &procs).1, "its server is still there: a refusal");
        assert!(settle_live(None, Up::NoServer, Some(78), &procs).1, "server gone, none running");
        assert!(settle_live(None, Up::NoServer, None, &procs).1);
    }

    /// The tmux server the place ran on is never a leftover, even with no
    /// live pane to make it an ancestor (its cwd is often inside the repo).
    #[test]
    fn the_places_tmux_server_is_protected_without_a_pane_list() {
        let procs = vec![p(77, 1, "tmux new-session -d"), p(78, 1, "node dev")];
        let before = Before::default().with_marker(&["%1"], "/tmp/tmux-501/default,77");
        let got = judge(&procs, &before, Path::new("/w/r"), None, &HashSet::new(), |_| Some(PathBuf::from("/w/r")), |_, _| None);
        assert_eq!(got.iter().map(|l| l.pid).collect::<Vec<_>>(), vec![78]);
    }

    /// `--kill-leftovers` signals what is traced to the panes and nothing
    /// that is listed for its cwd alone, and nothing at all when tmux did
    /// not answer. Real children of this test.
    #[test]
    fn only_pane_traced_rows_are_stopped_and_only_when_sure() {
        let row = |c: &std::process::Child, why: Why| {
            let r = snapshot().into_iter().find(|p| p.pid == c.id()).expect("listed");
            Leftover { pid: r.pid, age: r.age, cmd: r.cmd, why, simulator: None, start: crate::procinfo::start_epoch(r.pid as i32) }
        };
        let mut pane = crate::childenv::command("/bin/sh").args(["-c", "sleep 30"]).spawn().unwrap();
        let mut cwd = crate::childenv::command("/bin/sh").args(["-c", "sleep 31"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let list = vec![row(&pane, Why::Pane), row(&cwd, Why::Cwd)];
        stop_and_say(&mut crate::ui::CaptureUi::default(), &Found { list: list.clone(), sure: false });
        std::thread::sleep(Duration::from_millis(200));
        assert!(pane.try_wait().unwrap().is_none(), "not sure: nothing signalled");
        stop_and_say(&mut crate::ui::CaptureUi::default(), &Found { list, sure: true });
        let gone = (0..30).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            pane.try_wait().unwrap().is_some()
        });
        let cwd_alive = cwd.try_wait().unwrap().is_none();
        let _ = (pane.kill(), cwd.kill(), pane.wait(), cwd.wait());
        assert!(gone, "the pane-traced one was stopped");
        assert!(cwd_alive, "the cwd-only one was not touched");
    }

    /// The printed remedy is `kill` of the pane-traced pids, the cwd-only
    /// ones apart, and when tmux did not answer, everything "to check".
    #[test]
    fn the_remedy_is_kill_with_the_cwd_rows_apart() {
        let l = |pid, why| Leftover { pid, age: "00:01".into(), cmd: "sleep 9".into(), why, simulator: None, start: None };
        let mut ui = crate::ui::CaptureUi::default();
        report(&mut ui, "'x'", &Found { list: vec![l(5, Why::Pane), l(6, Why::Cwd)], sure: true }, false);
        let out = ui.lines.join("\n");
        assert!(out.contains("stop them: kill 5\n"), "{out}");
        assert!(out.contains("check before stopping: kill 6"), "{out}");
        let mut ui = crate::ui::CaptureUi::default();
        report(&mut ui, "'x'", &Found { list: vec![l(5, Why::Pane)], sure: false }, true);
        let out = ui.lines.join("\n");
        assert!(!out.contains("stop them"), "{out}");
        assert!(out.contains("nothing is stopped") && out.contains("check each before stopping: kill 5"), "{out}");
    }

    /// The app shows a Close's or Remove's warnings only when they are these
    /// (`isLeftoverWarning` in App.tsx): the words must stay the same.
    #[test]
    fn the_apps_filter_knows_the_report_lines() {
        let l = Leftover { pid: 5, age: "00:01".into(), cmd: "sleep 9".into(), why: Why::Pane, simulator: None, start: None };
        let mut ui = crate::ui::CaptureUi::default();
        report(&mut ui, "'x'", &Found { list: vec![l], sure: false }, false);
        let warns = ui.warnings();
        let app = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/src/App.tsx")).unwrap();
        let line = app.lines().find(|l| l.contains("const isLeftoverWarning")).expect("App.tsx has the filter");
        assert_eq!(warns.len(), 2, "{warns:?}");
        assert!(warns[0].contains(" still running from ") && line.contains("\" still running from \""), "{line}");
        assert!(warns[1].starts_with("tmux did not list its live panes") && line.contains("\"tmux did not list its live panes\""), "{line}");
    }

    #[test]
    fn inside_is_by_component_not_by_prefix() {
        assert!(inside(Path::new("/w/a"), Path::new("/w/a"), None));
        assert!(inside(Path::new("/w/a/b"), Path::new("/w/a"), None));
        assert!(!inside(Path::new("/w/ab"), Path::new("/w/a"), None));
    }

    #[test]
    fn a_udid_is_read_from_a_simulator_command() {
        let sim = "/Library/Developer/PrivateFrameworks/CoreSimulator.framework/Resources/bin/launchd_sim /Users/x/Library/Developer/CoreSimulator/Devices/0d3c2a1e-1111-4bcd-9abc-0123456789ab/data/var/run/launchd_bootstrap.plist";
        assert_eq!(udid_in(sim).as_deref(), Some("0D3C2A1E-1111-4BCD-9ABC-0123456789AB"));
        assert_eq!(udid_in("xcodebuild -destination id=0D3C2A1E-1111-4BCD-9ABC-0123456789AB test").as_deref(), Some("0D3C2A1E-1111-4BCD-9ABC-0123456789AB"));
        assert_eq!(udid_in("sleep 30"), None);
        assert_eq!(udid_in("x0D3C2A1E-1111-4BCD-9ABC-0123456789AB0"), None);
    }

    /// `stop` signals only what it was given, and only while it is still the
    /// same process: a real child of this test, TERM-proof, ends by KILL.
    #[test]
    fn stop_ends_exactly_the_listed_pid() {
        let mut keep = crate::childenv::command("/bin/sh").args(["-c", "sleep 30"]).spawn().unwrap();
        let mut stubborn = crate::childenv::command("/bin/sh").args(["-c", "trap '' TERM; while :; do sleep 0.1; done"]).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let row = snapshot().into_iter().find(|p| p.pid == stubborn.id()).expect("listed");
        let start = crate::procinfo::start_epoch(row.pid as i32);
        let list = vec![Leftover { pid: row.pid, age: row.age, cmd: row.cmd, why: Why::Pane, simulator: None, start }];
        assert!(stop(&list).is_empty(), "it is gone");
        assert!(stubborn.wait().is_ok());
        assert!(keep.try_wait().unwrap().is_none(), "the unlisted child was not touched");
        let _ = keep.kill();
        let _ = keep.wait();
    }
}
