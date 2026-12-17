//! Thin wrappers over the `tmux` CLI. Subprocess (there's no native lib), which
//! also keeps the bats fake-tmux PATH shim intercepting the compiled binary.

use std::collections::HashMap;
use std::process::{Command, Output};

/// Marker for dock scratch-shell SIDECAR sessions. The dock's Terminal tab can
/// hold several shells per place: the first is `<place-session>~term`, extra
/// tabs are `<place-session>~term~2`, `~3`, … Each is a persistent,
/// `tmux attach`-able shell cwd'd in the worktree. All are excluded from
/// worktree adoption (`session_in`) so a bare shell can never masquerade as the
/// place's AI session.
///
/// The `~` is deliberate and load-bearing: a place session is `<prefix>-<slug>`
/// where the slug is a slugified git ref — git ref names forbid `~` (and tmux
/// only forbids `.`/`:` in session names), so NO real place session can ever
/// contain `~term`. That makes the marker collision-proof: without it, a place
/// on branch "long-term" (session `<prefix>-long-term`) would be byte-identical
/// to the sidecar of a place named "long", and closing one could kill the
/// other's live Claude session.
pub const SHELL_SIDECAR_MARKER: &str = "~term";
/// The sidecar session name for a place's (canonical) session + a 1-based tab
/// index. Index ≤1 is the bare `~term`; 2+ append `~N`.
pub fn shell_sidecar_name(session: &str, index: u32) -> String {
    if index <= 1 { format!("{session}{SHELL_SIDECAR_MARKER}") }
    else { format!("{session}{SHELL_SIDECAR_MARKER}~{index}") }
}

/// The `<session>~term` stem every sidecar of a place shares (for enumeration).
pub fn shell_sidecar_prefix(session: &str) -> String {
    format!("{session}{SHELL_SIDECAR_MARKER}")
}

/// If `name` is a sidecar of `session`, its 1-based tab index (bare `~term` → 1,
/// `~term~<n>` → n). `None` when `name` isn't this place's sidecar.
pub fn shell_sidecar_index(session: &str, name: &str) -> Option<u32> {
    let stem = shell_sidecar_prefix(session);
    if name == stem { return Some(1); }
    name.strip_prefix(&stem)?.strip_prefix('~').and_then(|d| d.parse::<u32>().ok())
}

/// Is `name` any place's shell sidecar? True for any name carrying the `~term`
/// marker — since `~` can't appear in a real place session, the marker alone is
/// proof (so `session_in` skips every dock shell).
pub fn is_shell_sidecar(name: &str) -> bool {
    name.contains(SHELL_SIDECAR_MARKER)
}

/// All live session names (empty when tmux is down / errors).
pub fn session_names() -> Vec<String> {
    match tmux(&["list-sessions", "-F", "#{session_name}"]) {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// End EVERY shell sidecar of `canonical_session` — the dock's shells for the
/// place at `dir` (`exclude_under` as in `PaneList::elsewhere`, whose sessions
/// are left alone: another repo can render the same name). Called on
/// close/remove (core, so the CLI cleans up too). Best-effort.
pub fn kill_shell_sidecars(canonical_session: &str, dir: &str, exclude_under: Option<&str>) {
    let Some(panes) = PaneList::fetch_unnamed() else { return };
    for n in panes.for_place(canonical_session, dir, exclude_under).session_list() {
        if shell_sidecar_index(canonical_session, &n).is_some() {
            kill_session(&n);
        }
    }
}

pub fn have_tmux() -> bool {
    tmux_version().is_some()
}

/// `tmux -V`'s output, or `None` when tmux cannot be run. Probed every call on
/// purpose: the app re-checks after refreshing PATH, so "not installed" must
/// never stick. Only the `-N` verdict below is cached, and only once a probe
/// succeeded.
fn tmux_version() -> Option<String> {
    let o = tmux_cmd().arg("-V").output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Every tmux this crate runs. Through `childenv` like every spawn, and here
/// it matters most: a tmux that starts a server hands that server's
/// environment to every pane, for the server's whole life.
fn tmux_cmd() -> Command {
    crate::childenv::command("tmux")
}

static NO_START: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// The global options every NON-launching tmux call carries: `["-N"]` on a
/// tmux that has it (≥ 3.2), else nothing (today's behaviour).
///
/// **Why.** A tmux client whose command may start a server (`new-session`,
/// and `attach-session` under a tty — measured on 3.7c), on finding the socket
/// refused or missing, takes the lock, UNLINKS the socket and starts a fresh
/// server. A live server that was only too busy to accept (full listen
/// backlog) is then orphaned with every session in it, and the next `open`
/// relaunches agents that are still running. `-N` makes the client fail
/// instead. Only `tmux_launch` may leave it off.
pub fn no_start_args() -> &'static [&'static str] {
    let supported = match NO_START.get() {
        Some(b) => *b,
        None => match tmux_version() {
            Some(v) => *NO_START.get_or_init(|| supports_no_start(&v)),
            None => false,
        },
    };
    if supported { &["-N"] } else { &[] }
}

/// Does this `tmux -V` line name a tmux with `-N` (added in 3.2)? `master` is
/// a source build, newer than any release. Anything unparsable is `false`:
/// an unknown tmux keeps the behaviour it has always had.
pub fn supports_no_start(version: &str) -> bool {
    let Some(v) = version.trim().strip_prefix("tmux ") else { return false };
    let v = v.trim();
    if v == "master" {
        return true;
    }
    let v = v.strip_prefix("next-").unwrap_or(v);
    let mut it = v.splitn(2, '.');
    let (Some(major), Some(rest)) = (it.next(), it.next()) else { return false };
    let minor: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    match (major.parse::<u32>(), minor.parse::<u32>()) {
        (Ok(major), Ok(minor)) => (major, minor) >= (3, 2),
        _ => false,
    }
}

/// Run tmux for anything that must NOT bring a server up — which is every call
/// but `new-session`. Carries `no_start_args()`, so a new call site is safe by
/// default; when the server is down it fails exactly as before ("no server
/// running" / "error connecting to …"), so callers that treat a failure as
/// "no sessions" are unchanged.
pub fn tmux(args: &[&str]) -> std::io::Result<Output> {
    tmux_cmd().args(no_start_args()).args(args).output()
}

/// `tmux` with a deadline: killed and an error after `secs`, for a caller
/// that must not wait on a server that has stopped answering (an exit path).
pub fn tmux_within(args: &[&str], secs: u64) -> std::io::Result<Output> {
    let mut c = tmux_cmd();
    c.args(no_start_args()).args(args).stdin(std::process::Stdio::null());
    crate::proc::run_deadline(c, secs)
}

/// Run tmux for a command that is MEANT to start a server when none is up
/// (`new-session`). The only caller that may omit `-N`; see `no_start_args`.
pub fn tmux_launch(args: &[&str]) -> std::io::Result<Output> {
    wait_out_refusal();
    tmux_cmd().args(args).output()
}

/// How long `tmux_launch` waits for a server that is REFUSING connections.
const REFUSED_TRIES: u32 = 5;
const REFUSED_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

/// Before a launch: if the socket is there but refuses (a busy server's full
/// backlog — or a dead server's leftover socket), wait a moment. A launch that
/// meets a refusal unlinks the socket and starts a second server, orphaning
/// the first; a busy server usually accepts again within milliseconds. After
/// ~1s it is most likely a stale socket, and the launch goes ahead so tmux's
/// own stale-socket recovery still works. Narrows the race, cannot close it —
/// only a `-N` probe can be refused without consequences.
fn wait_out_refusal() {
    if no_start_args().is_empty() {
        return;
    }
    for _ in 0..REFUSED_TRIES {
        match tmux(&["start-server"]) {
            Ok(o) if !o.status.success() && is_refusal(&String::from_utf8_lossy(&o.stderr)) => {
                std::thread::sleep(REFUSED_WAIT)
            }
            _ => return,
        }
    }
}

/// tmux's client spells ECONNREFUSED — the socket exists and nobody accepted —
/// as `no server running on <path>`, and every other connect error as
/// `error connecting to <path> (<strerror>)` (measured on 3.7c). A MISSING
/// socket is the latter, and means "no server": what a launch is for.
fn is_refusal(stderr: &str) -> bool {
    stderr.contains("no server running on ")
}

/// Does a session named EXACTLY `name` exist? (`list-sessions` + exact match, not
/// `has-session -t` which prefix-matches — so `rm api` can't hit `api-fix`.)
pub fn session_exists(name: &str) -> bool {
    match tmux(&["list-sessions", "-F", "#{session_name}"]) {
        Ok(o) if o.status.success() => {
            String::from_utf8_lossy(&o.stdout).lines().any(|l| l == name)
        }
        _ => false,
    }
}

/// What tmux said of the sessions that are up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Up {
    Are(Vec<String>),
    /// It found no server. The ordinary state once the last session has ended,
    /// and also what a server that refuses a connection looks like from here.
    NoServer,
    /// It did not say.
    Unknown,
}

/// The sessions that are up: a failed read is not "none".
pub fn sessions_up() -> Up {
    let Ok(o) = tmux(&["list-sessions", "-F", "#{session_name}"]) else { return Up::Unknown };
    if o.status.success() {
        return Up::Are(String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect());
    }
    up_of_error(&String::from_utf8_lossy(&o.stderr))
}

/// What `list-sessions` failing with `err` says (tmux 3.2 to 3.7).
fn up_of_error(err: &str) -> Up {
    if err.contains("no server running") || (err.contains("error connecting") && err.contains("No such file")) { Up::NoServer } else { Up::Unknown }
}

/// Sorted, newline-joined live session names — a cheap change signal the app
/// polls (empty when tmux is down / no sessions). Sessions come and go as places
/// are opened/closed even from a bare terminal, so a change here is worth a
/// UI refresh; an unchanged value lets the poll skip the full git sweep.
pub fn session_fingerprint() -> String {
    match tmux(&["list-sessions", "-F", "#{session_name}"]) {
        Ok(o) if o.status.success() => fingerprint_of(String::from_utf8_lossy(&o.stdout).lines()),
        _ => String::new(),
    }
}

/// The fingerprint's one spelling, for `session_fingerprint` and
/// `PaneList::fingerprint` alike: the names sorted, once each, newline-joined.
/// The poll compares one tick's against the last and hands it to every capture
/// as the live session list, so the two sources must never disagree on a byte.
fn fingerprint_of<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut names: Vec<&str> = names.filter(|n| !n.is_empty()).collect();
    names.sort_unstable();
    names.dedup();
    names.join("\n")
}

/// Single-quote `s` for embedding in a shell `-c`/`-ic` string (bash `sq`).
pub fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Pane 0's command for an agent launch: the user's shell, interactive so
/// its rc files give the agent the PATH, nvm and the rest a terminal has,
/// running `inner` (unquoted; this quotes it). Lanes and workspace, idea and
/// desk chats all start this way, so they cannot drift.
///
/// An interactive rc can stop on a question, and nobody is there to answer
/// it: oh-my-zsh's update check asks `Would you like to update? [Y/n]` and
/// the agent never starts (2026-11-26, a workspace chat). The launch shell
/// gets `DISABLE_AUTO_UPDATE=true`, oh-my-zsh's own switch (oh-my-bash reads
/// the same name), and `inner` unsets it again before it runs anything, so
/// the agent and any shell after it see the user's environment unchanged. A
/// `zstyle ':omz:update' mode` set in the rc wins over the variable; that
/// pane stays a shell, and the chat view says so.
pub fn rc_launch(inner: &str) -> String {
    format!("exec env DISABLE_AUTO_UPDATE=true \"${{SHELL:-/bin/sh}}\" -ic {}", sq(&format!("unset DISABLE_AUTO_UPDATE; {inner}")))
}

/// A session already living in place dir `wt` (a pane cwd'd there), so `open`
/// reuses an AI pane running under any name — including one started under a
/// prefix this repo has since changed (`ops::live_session`). Prefers a pane whose
/// command looks like the configured AI CLI (`ai_word`) or `node`; else the first
/// match.
///
/// `exclude_under` skips a subtree, and is required when `wt` is the MAIN
/// checkout: worktree dirs live UNDER it (`<main_root>/.worktrees/<slug>`), so
/// without excluding `.worktrees/` any worktree pane would falsely count as
/// main's session and main would adopt (and attach to!) a worktree's session.
pub fn worktree_session_excluding(wt: &str, ai_word: &str, exclude_under: Option<&str>) -> Option<String> {
    PaneList::fetch()?.session_in(wt, ai_word, exclude_under)
}

/// One pane of a `list-panes -a` snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pane {
    pub session: String,
    /// `#{pane_current_path}`.
    pub path: String,
    /// `#{pane_current_command}`.
    pub cmd: String,
    /// `#{pane_pid}` — what tells two launches under the same session NAME
    /// apart (a close + open recreates `~agent~pi`). `None` from a tmux row
    /// that printed no fourth field.
    pub pid: Option<String>,
    /// `#{pane_tty}`, normalised to how `ps` spells it (`ttys009`, `pts/3`).
    pub tty: Option<String>,
    /// The program word of the tty's FOREGROUND process-group leader, from
    /// `ps` — resolved only for a pane `foreground_wanted` picks, else `None`.
    pub fg: Option<String>,
    /// `#{pane_id}` (`%7`): what a Claude probe's `tmux` field names, so a
    /// probe stays tied to the pane it runs in through a session rename
    /// (`agent::locate`). `None` from a row with no sixth field — an older
    /// row, or the bats fake's five.
    pub id: Option<String>,
    /// `#{session_path}`: the folder the session was CREATED in. It outlives a
    /// `cd` in the pane and keeps the old spelling when that folder is renamed,
    /// which is what `PaneList::elsewhere` asks of it. `None` on a tmux too old
    /// to say (3.1c prints nothing; 3.2a does) and in the bats fake.
    pub start: Option<String>,
}

impl Pane {
    /// The program word attribution keys on. tmux names a wrapper's
    /// INTERPRETER: pi (and npm's codex) read as `node`, which by itself says
    /// nothing about which harness it is. pi sets its process title, so the
    /// tty's foreground leader names it (`ps` comm `pi`). The leader counts
    /// only when it names a HARNESS: an `npx`-started Claude leads with `npm`,
    /// and reading that would take the pane away from the `node` heuristic
    /// that has always called it Claude. Everything else is the pane's own
    /// command, as before.
    pub fn program(&self) -> &str {
        match &self.fg {
            Some(fg) if is_wrapper(&self.cmd) && crate::provider::by_word(fg).is_some() => fg,
            _ => self.cmd.rsplit('/').next().unwrap_or(&self.cmd),
        }
    }
}

/// `node`: what tmux shows for any program run through a JS wrapper.
fn is_wrapper(cmd: &str) -> bool {
    cmd.rsplit('/').next() == Some("node")
}

/// A tty as `ps` names it: tmux says `/dev/ttys009` (Linux `/dev/pts/3`), ps
/// says `ttys009` (`pts/3`). Without this the two never meet.
pub fn normalize_tty(tty: &str) -> &str {
    tty.trim().strip_prefix("/dev/").unwrap_or(tty.trim())
}

/// `list-panes -a` rows (`session\tpath\tcmd[\tpid[\ttty[\tid[\tstart]]]]`) as panes. A row
/// with fewer fields is a tmux, or a test shim, that printed fewer: the
/// missing ones are `None`, never an error.
pub fn parse_pane_rows(text: &str) -> Vec<Pane> {
    text.lines()
        .map(|line| {
            let mut it = line.splitn(7, '\t');
            let mut field = || it.next().unwrap_or("").to_string();
            let (session, path, cmd) = (field(), field(), field());
            let some = |s: String| (!s.trim().is_empty()).then_some(s);
            let pid = some(field());
            let tty = some(field()).map(|t| normalize_tty(&t).to_string());
            let id = some(field()).filter(|i| PaneId::parse(i).is_some());
            let start = some(field());
            Pane { session, path, cmd, pid, tty, fg: None, id, start }
        })
        .collect()
}

/// `ps -A -o tty=,pid=,tpgid=,comm=` → each tty's foreground process-group
/// leader (`pid == tpgid`), as a program word. `comm` is the last column and
/// may hold spaces (`npm exec x`) or a path (`/bin/zsh`): the word is the
/// basename of its first token. Ttys with no controlling terminal (`??`, `?`)
/// never match a pane's, so they are not filtered here.
pub fn parse_foreground(ps: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in ps.lines() {
        let mut it = line.split_whitespace();
        let (Some(tty), Some(pid), Some(tpgid), Some(comm)) = (it.next(), it.next(), it.next(), it.next()) else {
            continue;
        };
        if pid != tpgid || pid.parse::<u32>().is_err() {
            continue;
        }
        let word = comm.rsplit('/').next().unwrap_or(comm).trim_start_matches('-');
        if !word.is_empty() {
            out.insert(normalize_tty(tty).to_string(), word.to_string());
        }
    }
    out
}

/// Every pid `ps_foreground`'s rows put on `tty`, leader or not: an
/// `npx`-started Claude's group leader is `npm` (`Pane::program`), so the
/// leader alone would not name the Claude.
pub fn pids_on_tty(ps: &str, tty: &str) -> Vec<i32> {
    let tty = normalize_tty(tty);
    ps.lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace();
            let (t, pid) = (it.next()?, it.next()?);
            (normalize_tty(t) == tty).then(|| pid.parse().ok()).flatten()
        })
        .collect()
}

/// `#{pane_tty}` of one pane, as `ps` spells it.
pub fn pane_tty(pane: &PaneId) -> Option<String> {
    let o = tmux(&["display-message", "-p", "-t", pane.as_str(), "#{pane_tty}"]).ok()?;
    let tty = String::from_utf8_lossy(&o.stdout);
    (o.status.success() && !tty.trim().is_empty()).then(|| normalize_tty(&tty).to_string())
}

/// Whether `pane`'s foreground leader is worth a `ps`: a wrapper (`node`) in a
/// session whose NAME does not already say what runs there. A provider
/// sidecar names its harness (`for_pane` rule 2), and a dock shell is never an
/// agent, so neither costs a spawn — the common case is no `ps` at all.
fn foreground_wanted(pane: &Pane) -> bool {
    pane.tty.is_some()
        && is_wrapper(&pane.cmd)
        && !crate::provider::is_sidecar(&pane.session)
        && !is_shell_sidecar(&pane.session)
}

/// Fill `fg` on the panes that want it, from ONE `ps` run — and none when no
/// pane wants it. `ps` is a seam so the tests can count it; it is handed the
/// wanted ttys (normalised, sorted, once each).
fn resolve_foreground(panes: &mut [Pane], ps: impl FnOnce(&[&str]) -> Option<String>) {
    resolve_foreground_of(panes, |_| true, ps)
}

/// `resolve_foreground` over only the panes `pick` keeps.
fn resolve_foreground_of(panes: &mut [Pane], pick: impl Fn(&Pane) -> bool, ps: impl FnOnce(&[&str]) -> Option<String>) {
    let wanted = |p: &Pane| foreground_wanted(p) && pick(p);
    let mut ttys: Vec<&str> = panes.iter().filter(|p| wanted(p)).filter_map(|p| p.tty.as_deref()).collect();
    if ttys.is_empty() {
        return;
    }
    ttys.sort_unstable();
    ttys.dedup();
    let Some(text) = ps(&ttys) else { return };
    let fg = parse_foreground(&text);
    for pane in panes.iter_mut().filter(|p| wanted(p)) {
        pane.fg = pane.tty.as_deref().and_then(|t| fg.get(t)).cloned();
    }
}

/// `ps` over just the wanted ttys (`-t a,b`, which macOS and procps both
/// take): ~9ms here against ~125ms for the whole table. But `-t` fails the
/// WHOLE call — exit 1, no rows — when any listed tty is gone (macOS: "No such
/// file or directory"), and a pane can close between `list-panes` and this.
/// Then, and only then, one `ps -A`.
pub fn ps_foreground(ttys: &[&str]) -> Option<String> {
    let run = |sel: &[&str]| {
        let o = crate::childenv::command("ps").args(sel).args(["-o", "tty=,pid=,tpgid=,comm="]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    run(&["-t", &ttys.join(",")]).or_else(|| run(&["-A"]))
}

/// Snapshot of `list-panes -a` — every live pane, one `Pane` row each.
/// Fetched ONCE per caller (one tmux shell-out, plus one `ps` only when a
/// `node` pane needs naming) and reused: `ls`/`place_json` resolves adopted
/// sessions for many worktrees against this instead of shelling out per
/// place, and every question asked of it afterwards is pure (`elsewhere`
/// stats one folder, and only for a name held outside the place).
#[derive(Default, Clone)]
pub struct PaneList {
    panes: Vec<Pane>,
}

impl PaneList {
    /// One `list-panes -a` shell-out. `None` when tmux is absent or errors —
    /// callers then behave as if no adopted session exists.
    pub fn fetch() -> Option<PaneList> {
        if !have_tmux() {
            return None;
        }
        let mut list = PaneList::fetch_unnamed()?;
        resolve_foreground(&mut list.panes, ps_foreground);
        Some(list)
    }

    /// The `list-panes -a` alone: no `tmux -V` probe and no `ps`, so the 3 s
    /// poll pays the one spawn `session_fingerprint` cost it and gets every
    /// pane besides. A `node` pane's `fg` stays `None` until the caller names
    /// the ones it cares about (`name_foregrounds`). `None` when tmux cannot
    /// answer, which is `session_fingerprint`'s empty string.
    pub fn fetch_unnamed() -> Option<PaneList> {
        // `-u`: a client that tmux does not take for UTF-8 (LC_ALL=C, a bare
        // container, cron) has every tab of its output printed as `_`, and a
        // row with no tabs names no session at all.
        let o = tmux(&[
            "-u",
            "list-panes",
            "-a",
            "-F",
            "#{session_name}\t#{pane_current_path}\t#{pane_current_command}\t#{pane_pid}\t#{pane_tty}\t#{pane_id}\t#{session_path}",
        ])
        .ok()?;
        if !o.status.success() {
            return None;
        }
        Some(PaneList { panes: parse_pane_rows(&String::from_utf8_lossy(&o.stdout)) })
    }

    /// `session_fingerprint()`, byte for byte, from this snapshot: every live
    /// session has at least one pane, so the panes name them all.
    pub fn fingerprint(&self) -> String {
        fingerprint_of(self.panes.iter().map(|p| p.session.as_str()))
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// Name the foreground of the panes `pick` keeps, from ONE `ps` (pass
    /// `ps_foreground`) — and none when no kept pane is a `node` that a name
    /// does not already explain. For a caller that filters first, so a `ps`
    /// is paid only for a pane that survived everything cheaper.
    pub fn name_foregrounds(&mut self, pick: impl Fn(&Pane) -> bool, ps: impl FnOnce(&[&str]) -> Option<String>) {
        resolve_foreground_of(&mut self.panes, pick, ps)
    }

    /// A snapshot from rows a caller already holds, as
    /// `(session, pane_current_path, pane_current_command)`.
    pub fn from_rows(panes: Vec<(String, String, String)>) -> PaneList {
        PaneList::from_panes(panes.into_iter().map(|(session, path, cmd)| Pane { session, path, cmd, ..Pane::default() }).collect())
    }

    /// A snapshot from whole rows, foreground included — for a caller (a test)
    /// that already knows what `ps` would have said.
    pub fn from_panes(panes: Vec<Pane>) -> PaneList {
        PaneList { panes }
    }

    /// Which LAUNCH of session `name` this is: its first pane's pid. A session
    /// closed and reopened under the same name is a new process, so this is
    /// what "the same session as last time" has to compare — the name alone
    /// cannot tell a relaunch from a re-list.
    pub fn session_launch(&self, name: &str) -> Option<&str> {
        self.panes.iter().filter(|p| p.session == name).find_map(|p| p.pid.as_deref())
    }

    /// Does a session named EXACTLY `name` exist, per this snapshot? The
    /// prefetched answer to `session_exists`, for a caller that has to ask once
    /// per place: every live session has at least one pane, so `list-panes -a`
    /// names them all and one shell-out replaces N `list-sessions` calls.
    pub fn has_session(&self, name: &str) -> bool {
        self.panes.iter().any(|p| p.session == name)
    }

    /// Every live session, once, per this snapshot.
    pub fn session_list(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for p in &self.panes {
            if !p.session.is_empty() && !out.contains(&p.session) {
                out.push(p.session.clone());
            }
        }
        out
    }

    /// Is session `name` provably NOT in the place at `dir` (outside
    /// `exclude_under`, which `(main)` passes because `.worktrees/` nests in
    /// it)? A session NAME is no proof of whose it is: two repositories in
    /// folders of one name render the same one, and so do `app` + `x-feat`
    /// and `app-x` + `feat`. On 0.52.0 a `close` or `rm` in one of them ended
    /// the other's agent, unasked.
    ///
    /// Provably: no pane of it is in the place, and the folder it was created
    /// in still exists and is not in the place. So a lane whose pane `cd`'d
    /// away stays the place's, a project whose folder moved keeps its sessions
    /// (the old folder is gone, and the panes report the new one), and where
    /// tmux does not say (< 3.2) the name decides, as it always had.
    pub fn elsewhere(&self, name: &str, dir: &str, exclude_under: Option<&str>) -> bool {
        let within = |p: &str, d: &str| p == d || p.strip_prefix(d).is_some_and(|r| r.starts_with('/'));
        let here = |p: &str| within(p, dir) && !exclude_under.is_some_and(|x| within(p, x));
        let mut start = None;
        for p in self.panes.iter().filter(|p| p.session == name) {
            if here(&p.path) {
                return false;
            }
            start = start.or(p.start.as_deref());
        }
        let Some(start) = start.filter(|s| !here(s)) else { return false };
        std::fs::canonicalize(start).is_ok_and(|real| !here(&real.to_string_lossy()))
    }

    /// This snapshot as the place at `dir` may read it BY NAME: without the
    /// sessions named `canonical` or a sidecar of it that live `elsewhere`.
    /// Every other session stays, so adoption and probes see what they did.
    pub fn for_place(&self, canonical: &str, dir: &str, exclude_under: Option<&str>) -> std::borrow::Cow<'_, PaneList> {
        let strangers: Vec<String> = self
            .session_list()
            .into_iter()
            .filter(|n| n.strip_prefix(canonical).is_some_and(|r| r.is_empty() || r.starts_with('~')))
            .filter(|n| self.elsewhere(n, dir, exclude_under))
            .collect();
        if strangers.is_empty() {
            return std::borrow::Cow::Borrowed(self);
        }
        let panes = self.panes.iter().filter(|p| !strangers.contains(&p.session)).cloned().collect();
        std::borrow::Cow::Owned(PaneList { panes })
    }

    /// The pane whose id is `id` (`%7`), per this snapshot. Pane ids are
    /// unique per tmux SERVER, which is why `agent::locate` asks more of a
    /// match than the id.
    pub fn pane(&self, id: &str) -> Option<&Pane> {
        self.panes.iter().find(|p| p.id.as_deref() == Some(id))
    }

    /// Where each pane of the session named EXACTLY `name` is cwd'd: what
    /// serve's resolver keys a session to a place on, by the same evidence
    /// adoption uses (`session_in`).
    pub fn session_paths<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.panes.iter().filter(move |p| p.session == name).map(|p| p.path.as_str())
    }

    /// Whether `name` exists and some pane in it is running something other
    /// than a shell. An agent session is launched as `<agent> …; exec
    /// "$SHELL"`, so it OUTLIVES the agent: when codex exits (or is killed —
    /// nothing then writes `turn_aborted`), the session is still there with a
    /// bare shell in it. Keyed on "not a shell" rather than "is codex": an npm
    /// install runs codex under `node`, which must not read as exited.
    pub fn session_runs_program(&self, name: &str) -> bool {
        self.program_in(name).is_some()
    }

    /// The program word (`Pane::program`) of the first pane in `name` that is
    /// running something other than a shell.
    pub fn program_in(&self, name: &str) -> Option<&str> {
        self.panes.iter().find(|p| p.session == name && !is_shell_command(&p.cmd)).map(Pane::program)
    }

    /// Which harness owns canonical session `name`: a non-default harness
    /// whose program word a pane shows (`codex`, or `pi` named by its tty's
    /// foreground leader), else Claude — legacy canonical sessions default to
    /// Claude, including a bare shell.
    pub fn canonical_provider(&self, name: &str) -> &'static crate::provider::Provider {
        crate::provider::PROVIDERS.iter().filter(|p| !p.canonical_default)
            .find(|p| self.panes.iter().any(|pane| pane.session == name && pane.program() == p.match_word))
            .unwrap_or(crate::provider::CLAUDE)
    }

    /// Running provider panes in one place, including sessions left under an
    /// older prefix. Callers may close only names they own; an adopted session
    /// must be surfaced for explicit handling instead of silently killed.
    pub fn agents_in(&self, wt: &str, exclude_under: Option<&str>) -> Vec<(String, &'static str)> {
        let prefix = format!("{wt}/");
        let mut found = Vec::new();
        for pane in &self.panes {
            let (session, path) = (&pane.session, &pane.path);
            // A desk session (an idea conversation, a workspace chat) is no place's
            // agent, wherever its pane is (`desksessions`).
            if is_shell_sidecar(session) || crate::desksessions::is_desk_session(session) || !(path == wt || path.starts_with(&prefix)) { continue; }
            if exclude_under.is_some_and(|dir| path == dir || path.starts_with(&format!("{dir}/"))) { continue; }
            let Some(provider) = crate::provider::for_pane(session, pane.program()) else { continue };
            let provider = provider.id;
            if !found.iter().any(|(name, _)| name == session) {
                found.push((session.clone(), provider));
            }
        }
        found
    }

    /// `agent_pane`'s rule over this snapshot: the pane of session `session`
    /// that is in the place (never under `exclude_under`) and runs the agent.
    /// No spawn, for a caller that walks every place (the agent restart).
    pub fn agent_pane_of(&self, session: &str, place_path: &str, exclude_under: Option<&str>, ai_word: &str) -> Option<&Pane> {
        let rows: Vec<(&str, &str, &str)> = self
            .panes
            .iter()
            .filter(|p| p.session == session)
            .filter_map(|p| Some((p.id.as_deref()?, p.path.as_str(), p.cmd.as_str())))
            .collect();
        let id = pick_agent_pane(&rows, place_path, exclude_under, ai_word)?;
        self.pane(id)
    }

    /// Every session with a pane cwd'd in `wt` — `agents_in`'s path test, and
    /// its dock-shell exclusion, WITHOUT asking what the pane runs. What serve's
    /// device-lane cap counts (Server Edition Phase 2, §6): a lane's session is
    /// in this list from `new-session` on, while its pane is still running the
    /// shell that will exec the agent — the moment `agents_in` cannot see it
    /// yet, and exactly when the next launch, queued behind this one, counts.
    pub fn sessions_in(&self, wt: &str, exclude_under: Option<&str>) -> Vec<String> {
        let prefix = format!("{wt}/");
        let mut found: Vec<String> = Vec::new();
        for pane in &self.panes {
            let (session, path) = (&pane.session, &pane.path);
            if session.is_empty() || is_shell_sidecar(session) || crate::desksessions::is_desk_session(session) || !(path == wt || path.starts_with(&prefix)) { continue; }
            if exclude_under.is_some_and(|dir| path == dir || path.starts_with(&format!("{dir}/"))) { continue; }
            if !found.contains(session) {
                found.push(session.clone());
            }
        }
        found
    }

    /// Every session on this server with an agent pane, wherever it runs —
    /// the machine-wide count the live-agent cap reads (`guard`). The SAME
    /// test as `agents_in`, minus the path filter, so the cap and the nav dots
    /// never disagree about what an agent is — with one flag: `true` when the
    /// only evidence is the `node` wrapper rule. Inside a worktree a `node`
    /// pane is almost surely claude; machine-wide it is as likely a bundler or
    /// a dev server, so the caller must corroborate it (review of #486).
    pub fn agent_sessions(&self) -> Vec<(String, &'static str, bool)> {
        let mut found: Vec<(String, &'static str, bool)> = Vec::new();
        for pane in &self.panes {
            if pane.session.is_empty() || is_shell_sidecar(&pane.session) { continue; }
            let program = pane.program();
            let Some(provider) = crate::provider::for_pane(&pane.session, program) else { continue };
            let only_node = program == "node" && !pane.session.contains(crate::provider::SIDECAR_MARKER);
            match found.iter_mut().find(|(name, _, _)| name == &pane.session) {
                // Any pane with real evidence settles it for the session.
                Some(f) => f.2 = f.2 && only_node,
                None => found.push((pane.session.clone(), provider.id, only_node)),
            }
        }
        found
    }

    /// Same selection as `worktree_session_excluding` but over the prefetched panes: a
    /// pane cwd'd in `wt` (exact or a subdir), preferring one whose command
    /// looks like the AI CLI (`ai_word`) or `node`, else the first match.
    /// `exclude_under` skips panes in that subtree — pass the project's
    /// `.worktrees/` root when `wt` is the MAIN checkout, because worktree dirs
    /// nest under it and would otherwise false-match as main's session.
    pub fn session_in(&self, wt: &str, ai_word: &str, exclude_under: Option<&str>) -> Option<String> {
        let mut best: Option<String> = None;
        let prefix = format!("{wt}/");
        let excl = exclude_under.map(|e| (e.to_string(), format!("{e}/")));
        for Pane { session: sess, path, cmd, .. } in &self.panes {
            if sess.is_empty() || !(path == wt || path.starts_with(&prefix)) {
                continue;
            }
            // A dock scratch-shell sidecar (`<place-session>-term`) is cwd'd in
            // the worktree and runs a bare shell — never let it be adopted AS the
            // place's session (that would attach the AI view to a plain shell and
            // skip launching Claude). It's addressed by its exact name instead.
            // Nor a desk session (`desksessions::is_desk_session`):
            // it is no place's, and its folder is refused inside a
            // project (`desksessions::overlapping`) — this holds even so.
            if is_shell_sidecar(sess) || crate::provider::is_sidecar(sess) || crate::desksessions::is_desk_session(sess) {
                continue;
            }
            if let Some((eroot, eprefix)) = &excl {
                if path == eroot || path.starts_with(eprefix.as_str()) {
                    continue;
                }
            }
            if is_ai_command(cmd, ai_word) {
                return Some(sess.clone());
            }
            if best.is_none() {
                best = Some(sess.clone());
            }
        }
        best
    }
}

/// `#{pane_current_command}` names an interactive shell (`-zsh` for a login
/// shell): what an agent pane shows once the agent itself has gone.
pub fn is_shell_command(cmd: &str) -> bool {
    let base = cmd.rsplit('/').next().unwrap_or(cmd).trim_start_matches('-');
    matches!(base, "zsh" | "bash" | "sh" | "fish" | "dash" | "ksh" | "tcsh" | "csh" | "nu" | "elvish" | "xonsh")
}

pub fn canonical_provider(name: &str) -> &'static crate::provider::Provider {
    PaneList::fetch().map(|p| p.canonical_provider(name)).unwrap_or(crate::provider::CLAUDE)
}

/// Multi-client sizing: by default tmux clamps a window to its SMALLEST
/// attached client, and only redraws that intersection — a larger client (the
/// app's embedded terminal next to a bare `tmux attach`) keeps stale painted
/// cells outside the region ("undeletable" artifacts). `window-size latest` +
/// `aggressive-resize` make OUR sessions follow the most recently active
/// client instead. Session-scoped: the user's global tmux config is untouched.
///
/// `=<session>:` — exactly that session, its current window. A bare name is a
/// prefix match, and a session that had just gone would have had its options
/// set on whichever session's name began with it.
pub fn tune_session(session: &str) {
    let target = format!("={session}:");
    let _ = tmux(&["set-option", "-t", &target, "aggressive-resize", "on"]);
    let _ = tmux(&["set-option", "-w", "-t", &target, "window-size", "latest"]);
}

/// `new-session -d -s <session> -c <wt> -P -F '#{pane_id}' <pane0>` → pane id.
/// `Err(reason)` carries tmux's own stderr (or a spawn error) so the caller can
/// surface WHY the session failed instead of a silent `None`.
/// A tmux pane id (`%7`). A newtype, and the ONLY thing `paste_commands` will
/// accept as a target.
///
/// Not decoration. A tmux target given as a NAME prefix-matches — `-t api`
/// resolves to `api-fix` when that is the only session — so a reference could
/// be pasted into a different worktree's Claude. The first fix for that was a
/// test asserting the target starts with `%`, and it did not hold: the target
/// is chosen inside `paste_to_ai`, while the test called `paste_commands`
/// directly with a literal, so swapping the argument back to
/// `format!("{session}:0.0")` passed the whole suite. The constructor is
/// private to this module and only `ai_pane` builds one, so the wrong target
/// can no longer be spelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneId(String);

impl PaneId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A `%N` id handed in from outside (`$TMUX_PANE`), or `None` for anything
    /// else — it becomes a `-t` target, so nothing but that shape is taken.
    pub fn parse(s: &str) -> Option<PaneId> {
        let digits = s.strip_prefix('%')?;
        (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| PaneId(s.to_string()))
    }
}

/// The pane in `session` that is running the AI, as a stable `%id`.
///
/// NOT `:0.0`. Pane 0 is where `new_session` launches the AI, and that is the
/// only thing true about it — three ordinary situations break the assumption:
///
///   * `set -g base-index 1` in a user's `~/.tmux.conf` (common) means there is
///     no window 0 at all, and `tmux` answers `can't find window: 0`. Nothing
///     here pins `base-index`, and `tune_session` does not either;
///   * closing pane 0 and opening another renumbers the survivors, so index 0
///     becomes whatever is left — typically the shell in what was pane 1;
///   * an ADOPTED session was not created by `new_session`, so its pane 0 is
///     whatever the user happened to start first.
///
/// Matched on the pane's command against the AI word, the same rule
/// `PaneList::session_in` uses for adoption, and returned as a `%id` because
/// those are globally unique and never renumber.
pub fn ai_pane(session: &str, ai_word: &str) -> Option<PaneId> {
    // `=` anchors the session name: a tmux target PREFIX-matches, so `-t api`
    // resolves to `api-fix` when that is the only session — which would drop a
    // reference into a DIFFERENT worktree's Claude. `session_exists` documents
    // the same trap for `has-session`.
    let target = format!("={session}");
    let o = tmux(&[
        "list-panes",
        "-t",
        &target,
        // `pane_start_command` LAST: it is a shell command line and the only
        // field here that can contain anything, so it gets the tail.
        "-F",
        "#{pane_id}\t#{pane_current_command}\t#{pane_start_command}",
    ])
    .ok()?;
    if !o.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&o.stdout);
    let panes: Vec<(&str, &str, &str)> = text
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let id = it.next()?;
            // A pane id is always `%N`. The guard is cheap and makes the
            // invariant `PaneId` exists for true at the one place ids enter —
            // it also closes a pre-3.2 tmux corner, where `pane_start_command`
            // was the raw string and an embedded newline could split a line.
            id.starts_with('%').then_some((id, it.next()?, it.next().unwrap_or("")))
        })
        .collect();
    pick_ai_pane(&panes, ai_word).map(|id| PaneId(id.to_string()))
}

/// Which of a session's panes is the AI — the whole rule, as a pure function.
///
/// `ai_pane` is reachable only from the app (no CLI path, so no bats), which
/// makes this the only coverage the selection will ever get.
///
/// The start command is a DISAMBIGUATOR, never evidence on its own.
/// `ops::launch` builds pane 0 as `<ai_cmd>; exec "${SHELL}"`, so when Claude
/// exits — `/exit`, ctrl-D, a crash — the pane lives on as a shell while
/// `pane_start_command` still says `claude`. Trusting it alone put the token on
/// that shell's prompt and reported success, which is the exact outcome
/// `paste_to_ai` exists to refuse. Verified: a pane started as
/// `exec sh -ic 'true claude; exec sh'` lists as `cmd=[bash] start=["…claude…"]`.
fn pick_ai_pane<'a>(panes: &[(&'a str, &'a str, &'a str)], ai_word: &str) -> Option<&'a str> {
    panes
        .iter()
        // Both signals: launched as the AI AND still running it.
        .find(|(_, cmd, start)| start.contains(ai_word) && is_ai_command(cmd, ai_word))
        // An ADOPTED pane was never launched with a command, so its foreground
        // process is all the evidence there is.
        .or_else(|| panes.iter().find(|(_, cmd, _)| is_ai_command(cmd, ai_word)))
        .map(|(id, _, _)| *id)
}

/// The pane in `session` that is the place's agent, as a `%id`: a pane of THAT
/// session, whose current path is the place (`place_path`, or under it — but
/// never under `exclude_under`, which the main checkout passes as its
/// `.worktrees/` root), and whose command is the agent (`is_ai_command`).
///
/// All three, because a session NAME alone proves little: two clones of one
/// repo share a prefix, so `<prefix>-feat~agent~codex` can belong to the other
/// clone; and a session whose codex exited can have a split pane running vim,
/// which "the first program pane" would have typed into. No fallback — no
/// match is a refusal.
pub fn agent_pane(session: &str, place_path: &str, exclude_under: Option<&str>, ai_word: &str) -> Option<PaneId> {
    let target = format!("={session}");
    let o = tmux(&[
        "list-panes",
        "-t",
        &target,
        "-F",
        "#{pane_id}\t#{pane_current_path}\t#{pane_current_command}",
    ])
    .ok()?;
    if !o.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&o.stdout);
    let rows: Vec<(&str, &str, &str)> = text
        .lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            Some((it.next()?, it.next()?, it.next()?))
        })
        .collect();
    pick_agent_pane(&rows, place_path, exclude_under, ai_word).map(|id| PaneId(id.to_string()))
}

/// `agent_pane`'s rule, pure: `(pane_id, path, command)` rows of one session.
fn pick_agent_pane<'a>(
    rows: &[(&'a str, &str, &str)],
    place_path: &str,
    exclude_under: Option<&str>,
    ai_word: &str,
) -> Option<&'a str> {
    let under = |p: &str, dir: &str| p == dir || p.starts_with(&format!("{dir}/"));
    rows.iter()
        .find(|(id, path, cmd)| {
            id.starts_with('%')
                && under(path, place_path)
                && !exclude_under.is_some_and(|x| under(path, x))
                && is_ai_command(cmd, ai_word)
        })
        .map(|(id, _, _)| *id)
}

/// `send-keys` argv that types `text` LITERALLY into `pane`. `-l` makes every
/// character literal (no key names) and `--` ends option parsing, so text that
/// begins with `-` is not a flag.
///
/// tmux's own command parser still eats a TRAILING `;` as a command separator
/// — even after `-l --` (measured) — so a message ending in one lost it. A
/// trailing `\;` is tmux's escape for a literal semicolon there.
pub fn send_literal_args(pane: &str, text: &str) -> Vec<String> {
    let text = literal_arg(text);
    leave_mode(pane)
        .into_iter()
        .chain(["send-keys", "-t", pane, "-l", "--"])
        .map(|s| s.to_string())
        .chain(std::iter::once(text))
        .collect()
}

/// The head of every write into an agent's pane: leave copy-mode first. A pane
/// the user scrolled back in the app sits in copy-mode, where `send-keys` input
/// is eaten outright and a paste lands hidden behind the history being read
/// (both measured on tmux 3.7c). `-q` exits 0 with no mode to leave, which
/// matters because a `;` list stops at the first failing command. Part of the
/// SAME invocation, so nothing can re-enter the mode in between.
fn leave_mode(pane: &str) -> [&str; 5] {
    ["copy-mode", "-q", "-t", pane, ";"]
}

fn run_ok(args: &[&str]) -> Result<(), String> {
    let o = tmux(args).map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().to_string())
    }
}

/// Type `text` into `pane` as KEYSTROKES, without Enter — `send-keys -l`, the
/// opposite choice from `paste_to_ai`, on purpose: this is a message an agent
/// is meant to act on as if typed, and Codex's composer queues typed input
/// mid-turn. The caller presses Enter separately (`press_enter`), after a
/// pause and a fresh look at the screen, so a TUI's paste-burst detection does
/// not read it as a newline and a modal that appeared meanwhile is not
/// answered by it.
/// `text` as one tmux argument: an argument ENDING in `;` is a command
/// separator to tmux's argv parser, which eats the `;` (and turns `\\;` into
/// `;`), wherever the argument sits. Measured on 3.6: a paste of `abc;` landed
/// as `abc`, and a bare `;` was refused.
fn literal_arg(text: &str) -> String {
    match text.strip_suffix(';') {
        Some(head) => format!("{head}\\;"),
        None => text.to_string(),
    }
}

pub fn send_literal(pane: &PaneId, text: &str) -> Result<(), String> {
    let args = send_literal_args(pane.as_str(), text);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    run_ok(&argv)
}

pub fn press_enter(pane: &PaneId) -> Result<(), String> {
    press(pane, Key::Enter)
}

/// A key that answering a prompt may press (`prompt::steps`), or that stops
/// a running turn. A CLOSED set: nothing a client sends becomes a tmux key
/// name, and nothing here is text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    /// Opens a prompt's own text field (Claude's `Tab to amend`, Codex's
    /// `tab to add notes`).
    Tab,
    /// `n`: opens the notes field of Claude's preview question (`n to add
    /// notes`). Pressed only on a fresh capture that shows that question with
    /// its notes closed: anywhere else it is a letter typed.
    Notes,
    /// Stops a running turn (`agent_interrupt`), pressed ONCE and only on a
    /// screen that shows the turn running (`prompt::turn_shown`): on a
    /// prompt it cancels it, on an idle Claude it arms `Esc again to clear`,
    /// and twice it opens Claude's rewind menu.
    Escape,
    /// `s`: a model or effort list's "this session only" (Claude's `s to use
    /// this session only`, Codex's `s session`), whose Enter would SAVE the
    /// pick as the default (`prompt::answer_key`). Pressed only on a fresh
    /// capture of that list: anywhere else it is a letter typed.
    SessionOnly,
    /// Ctrl+C: clears Claude's input box WHOLE, a wrapped or multi-line draft
    /// too (2.1.332; Ctrl+U clears only the cursor's row, and a third Esc
    /// needs two before it). Pressed ONCE by `agent_interrupt`, and only to
    /// empty a box that its own Esc made Claude fill with the message it took
    /// back (`stop-restore/`): on an EMPTY box it arms `Press Ctrl-C again to
    /// exit` (about a second), and a second one then quits Claude.
    ClearInput,
}

impl Key {
    /// The tmux key name.
    pub fn name(self) -> &'static str {
        match self {
            Key::Up => "Up",
            Key::Down => "Down",
            Key::Enter => "Enter",
            Key::Tab => "Tab",
            Key::Notes => "n",
            Key::Escape => "Escape",
            Key::SessionOnly => "s",
            Key::ClearInput => "C-c",
        }
    }
}

/// Press ONE `key` in `pane`, leaving copy-mode first. One key per call: an
/// Ink TUI handed two arrow sequences in one read may take them as one.
pub fn press(pane: &PaneId, key: Key) -> Result<(), String> {
    run_ok(&press_args(pane.as_str(), key))
}

fn press_args(pane: &str, key: Key) -> Vec<&str> {
    leave_mode(pane).into_iter().chain(["send-keys", "-t", pane, key.name()]).collect()
}

#[cfg(test)]
fn press_enter_args(pane: &str) -> Vec<&str> {
    press_args(pane, Key::Enter)
}

/// The visible screen of `pane`, or `None` when tmux cannot say.
pub fn capture(pane: &PaneId) -> Option<String> {
    let o = tmux(&["capture-pane", "-p", "-t", pane.as_str()]).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// [`capture`] with its styling (`-e`): the only way to tell Claude's dim
/// placeholder from typed text (`agent::draft_from_screen`).
pub fn capture_styled(pane: &PaneId) -> Option<String> {
    let o = tmux(&["capture-pane", "-e", "-p", "-t", pane.as_str()]).ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn parse_activity(out: &str) -> Result<u64, String> {
    out.trim().parse::<u64>().map_err(|_| format!("tmux session_activity not a number: {:?}", out.trim()))
}

/// When a client last did anything in `session`, the session holding `pane`
/// — `#{session_activity}`, epoch seconds. It moves when a client attaches or
/// types (a key, a mouse or focus report) and NOT for `send-keys`,
/// `paste-buffer`, `capture-pane` or a copy-mode scroll from the host, nor for
/// a client's resize or detach, and it outlives the client: measured on tmux
/// 3.7b with a private server (`#{client_activity}` moves the same way but is
/// gone once its client detaches, so a keystroke followed by a detach would
/// pass for no activity at all; `#{window_activity}` moves for everything, the
/// host's keys included). It has one-second resolution, so a caller compares
/// against a value read BEFORE its own act and refuses a tie it cannot break.
///
/// Only while no OTHER session can reach that pane. A client of a grouped
/// session (`new-session -t`) or of a session the window is linked into
/// (`link-window`) types into the same pane and moves only its own session's
/// activity (measured on tmux 3.7b: `claude-screen/2.1.350/composer/`), and a
/// pane target then resolves to whichever of them tmux picks. So the answer
/// is `Err` unless the pane resolves to `session` itself, the session is in
/// no group of two or more, and the pane's window is linked nowhere else.
/// Callers fail closed on `Err`.
pub fn pane_activity(pane: &PaneId, session: &str) -> Result<u64, String> {
    let o = tmux(&["display-message", "-p", "-t", pane.as_str(), "#{session_name}\t#{session_activity}\t#{session_group_size}\t#{window_linked}"])
        .map_err(|e| format!("tmux display-message: {e}"))?;
    if !o.status.success() {
        return Err(format!("tmux display-message failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    parse_pane_activity(&String::from_utf8_lossy(&o.stdout), session)
}

fn parse_pane_activity(out: &str, session: &str) -> Result<u64, String> {
    let line = out.strip_suffix('\n').unwrap_or(out);
    // From the right: a session name is the one field that could hold a tab.
    let mut f = line.rsplitn(4, '\t');
    let (Some(linked), Some(group), Some(activity), Some(name)) = (f.next(), f.next(), f.next(), f.next()) else {
        return Err(format!("tmux pane activity unreadable: {line:?}"));
    };
    if name != session {
        return Err(format!("the pane is shown by session {name:?}, not {session:?}: its window is shared"));
    }
    if group.parse::<u32>().is_ok_and(|n| n > 1) {
        return Err(format!("session {session:?} is grouped with another session"));
    }
    if linked != "0" {
        return Err(format!("the pane's window is linked into another session ({linked:?})"));
    }
    parse_activity(activity)
}

/// `%0=zsh %1=vim`, so a refusal can be diagnosed from one log line.
fn pane_summary(session: &str) -> String {
    let target = format!("={session}");
    tmux(&["list-panes", "-t", &target, "-F", "#{pane_id}=#{pane_current_command}"])
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "none".to_string())
}

/// Is this `pane_current_command` the AI? Byte-for-byte the rule `session_in`
/// adopts by, in one place so the two cannot drift — and keyed on the
/// configured `ai_word`, not on the literal "claude", because the AI command is
/// a setting (`config::resolve_ai_cmd`).
pub fn is_ai_command(cmd: &str, ai_word: &str) -> bool {
    // `node`: claude is a node program, and tmux reports the interpreter when
    // the binary is a wrapper script.
    cmd.contains(ai_word) || cmd == "node" || is_version_like(cmd)
}

/// `2.1.277` — a bare dotted version, which is what a natively-installed Claude
/// reports as its process name.
///
/// It is NOT a process rename. `~/.local/bin/claude` is a symlink to
/// `~/.local/share/claude/versions/2.1.277`, and XNU sets `p_comm` from the
/// RESOLVED last path component while argv[0] stays `claude`. Measured:
///
/// ```text
/// ps -o ucomm,comm -p 69362   ->   2.1.277   claude
/// pane_current_command        ->   2.1.277
/// ```
///
/// Three things follow. Searching for a process TITLE finds nothing, because
/// nothing was retitled. It is macOS-specific — tmux's Linux backend reads
/// `/proc/<pid>/cmdline` and reports `claude`. And an npm or brew install
/// reports `node`/`claude` and never reaches this rule.
///
/// Deliberately strict: three or more numeric components and nothing else.
fn is_version_like(cmd: &str) -> bool {
    let parts: Vec<&str> = cmd.split('.').collect();
    parts.len() >= 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Put `text` into the AI's pane in `session` as a PASTE, without a newline.
///
/// **`paste-buffer -p`, never `send-keys -l`.** `-p` wraps the text in
/// bracketed-paste markers when the program in that pane has requested mode
/// 2004, which Claude's input does — so the text arrives as a PASTE, which is
/// a thing a TUI handles deliberately, rather than as a burst of keystrokes it
/// cannot distinguish from typing. That is what keeps a drop landing during a
/// "do you want to allow this?" prompt from reading as an answer to it.
///
/// An earlier version of this comment claimed a permission prompt does not
/// request 2004 — that was a guess, and almost certainly wrong, since it is the
/// same program with the mode already set. The paste/keystroke distinction is
/// the part that holds; the behaviour during a prompt is step 5 of the drag's
/// manual checks precisely because it is not verified here.
/// Do not add a `send-keys` fallback.
///
/// The buffer is NAMED and deleted afterwards so this never disturbs the
/// user's own paste stack, and `--` ends option parsing so a reference that
/// begins with `-` cannot be read as a flag.
pub fn paste_to_ai(session: &str, ai_word: &str, text: &str) -> Result<(), String> {
    // An honest failure. The alternative — pasting into whatever pane happens
    // to be at index 0 — puts the token on a shell prompt and still reports
    // success, which is worse than saying nothing happened.
    // Name what was there. The last time this rule was wrong it took a survey of
    // 21 live sessions to find out why; the next time should be one log line.
    let pane = ai_pane(session, ai_word)
        .ok_or_else(|| format!("no {ai_word} running in session {session} (panes: {})", pane_summary(session)))?;
    paste_into(&pane, text)
}

/// `paste_to_ai`'s paste, into a pane the caller already resolved — so a
/// caller that READ the pane first (to check its composer) pastes into the
/// same `%id` it read, not into whatever a second lookup finds.
pub fn paste_into(pane: &PaneId, text: &str) -> Result<(), String> {
    let buf = format!("worktrees-drop-{}", std::process::id());
    let text = literal_arg(text);
    let [set_argv, paste_argv, del_argv] = paste_commands(&buf, pane, &text);
    let set = tmux(&set_argv).map_err(|e| e.to_string())?;
    if !set.status.success() {
        return Err(String::from_utf8_lossy(&set.stderr).trim().to_string());
    }
    let out = tmux(&paste_argv);
    // Delete the buffer whatever happened to the paste — a named buffer left
    // behind would accumulate one entry per failed drop for the tmux server's
    // whole life.
    let _ = tmux(&del_argv);
    match out {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        Err(e) => Err(e.to_string()),
    }
}

/// Paste `chunks` as separate bracketed pastes, in ONE tmux invocation so
/// nothing can come between them and no other paste can take the buffer. Each
/// stays its own paste to the program in the pane: Claude collapses a big paste
/// into a placeholder and records it as pasted material (`prompt::feed_claude`).
pub fn paste_batch(pane: &PaneId, chunks: &[String]) -> Result<(), String> {
    let buf = format!("worktrees-send-{}", std::process::id());
    let args = paste_batch_args(&buf, pane.as_str(), chunks);
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = run_ok(&argv);
    // tmux drops the rest of a list at an error, the delete with it.
    if done.is_err() {
        let _ = tmux(&["delete-buffer", "-b", &buf]);
    }
    done
}

fn paste_batch_args(buf: &str, pane: &str, chunks: &[String]) -> Vec<String> {
    let mut args: Vec<String> = leave_mode(pane).into_iter().map(str::to_string).collect();
    for c in chunks {
        for a in ["set-buffer", "-b", buf, "--"] {
            args.push(a.into());
        }
        args.push(literal_arg(c));
        for a in [";", "paste-buffer", "-b", buf, "-p", "-t", pane, ";"] {
            args.push(a.into());
        }
    }
    for a in ["delete-buffer", "-b", buf] {
        args.push(a.into());
    }
    args
}

/// `pane`'s rows and columns.
pub fn pane_size(pane: &PaneId) -> Option<(usize, usize)> {
    let out = tmux(&["display-message", "-p", "-t", pane.as_str(), "#{pane_height} #{pane_width}"]).ok()?;
    let said = String::from_utf8_lossy(&out.stdout);
    let (rows, cols) = said.trim().split_once(' ')?;
    Some((rows.parse().ok()?, cols.parse().ok()?))
}

/// The three tmux invocations a drop makes, as argv.
///
/// Split out so the exact shape is testable without a tmux server or a PATH
/// shim — `PATH` is process-global and `cargo test` runs tests in threads, so
/// a shim would race every other test that shells out. The shape is the whole
/// safety argument (`-p`, the pane id, `--`, and the cleanup), so it is worth
/// pinning directly.
fn paste_commands<'a>(buf: &'a str, pane: &'a PaneId, text: &'a str) -> [Vec<&'a str>; 3] {
    [
        // `--` so a reference that begins with `-` is not read as a flag.
        vec!["set-buffer", "-b", buf, "--", text],
        // `-p` = bracketed paste IF the pane's program asked for mode 2004.
        // A `%id`, which is globally unique and cannot prefix-match another
        // session the way a NAME target can.
        leave_mode(pane.as_str()).into_iter().chain(["paste-buffer", "-b", buf, "-p", "-t", pane.as_str()]).collect(),
        vec!["delete-buffer", "-b", buf],
    ]
}

#[cfg(test)]
mod paste_tests {
    use super::*;

    /// The shape IS the safety argument, so it is asserted rather than assumed.
    #[test]
    fn a_drop_targets_a_pane_id_and_cleans_up_after_itself() {
        let pane = PaneId("%7".into());
        let [set, paste, del] = paste_commands("buf1", &pane, "-@worktrees:place://x ");

        assert_eq!(set, ["set-buffer", "-b", "buf1", "--", "-@worktrees:place://x "]);
        assert_eq!(
            set.iter().position(|a| *a == "--").unwrap(),
            set.len() - 2,
            "`--` must be the LAST option, or a reference starting with `-` is read as a flag"
        );

        assert!(paste.contains(&"-p"), "without -p this is an unbracketed injection: {paste:?}");
        let t = paste.iter().position(|a| *a == "-t").expect("-t");
        assert!(
            paste[t + 1].starts_with('%'),
            "the target must be a pane ID. A NAME target PREFIX-matches, so `-t api` \
             resolves to `api-fix` when that is the only session, and the reference \
             lands in another worktree's Claude (got {:?})",
            paste[t + 1]
        );

        assert_eq!(del, ["delete-buffer", "-b", "buf1"]);
        assert_eq!(del[2], set[2], "the buffer deleted must be the one written");

        for argv in [&set, &paste, &del] {
            assert!(!argv.contains(&"send-keys"), "send-keys can type into a confirmation dialog");
        }
    }

    /// Each chunk is its own bracketed paste, every value is past `--`, and a
    /// value ending in `;` cannot end the command (measured on 3.6: unescaped,
    /// `a;` lands as `a`).
    #[test]
    fn a_batch_is_separate_pastes_and_a_semicolon_stays_text() {
        let chunks = ["a;".to_string(), "\nb\\;".to_string(), "\n;".to_string(), "\n-c".to_string()];
        let args = paste_batch_args("b1", "%7", &chunks);
        assert_eq!(args[..5], ["copy-mode", "-q", "-t", "%7", ";"]);
        let sets: Vec<&str> = args.windows(5).filter(|w| w[0] == "set-buffer").map(|w| w[4].as_str()).collect();
        assert_eq!(sets, ["a\\;", "\nb\\\\;", "\n\\;", "\n-c"]);
        assert_eq!(args.iter().filter(|a| *a == "paste-buffer").count(), 4);
        let pastes = args.windows(6).filter(|w| w[0] == "paste-buffer" && w[3] == "-p" && w[5] == "%7").count();
        assert_eq!(pastes, 4, "every paste bracketed, at the pane id: {args:?}");
        assert_eq!(args[args.len() - 3..], ["delete-buffer", "-b", "b1"]);
        assert_eq!(literal_arg("a;b"), "a;b", "only the END of an argument separates");
    }

    /// A pane the user scrolled back in the app sits in copy-mode, which eats
    /// `send-keys` input outright and leaves a paste hidden behind history
    /// (both measured). Every write into an agent's pane leaves the mode first,
    /// in the SAME tmux invocation so nothing can re-enter it in between, and
    /// with `-q`, which exits 0 when there is no mode to leave — a `;` list
    /// stops at the first failing command.
    #[test]
    fn a_send_leaves_copy_mode_first() {
        let pane = PaneId("%7".into());
        let leave = ["copy-mode", "-q", "-t", "%7", ";"];
        let [_, paste, _] = paste_commands("buf1", &pane, "x");
        assert_eq!(paste[..5], leave, "{paste:?}");
        assert_eq!(paste[5], "paste-buffer");
        let typed = send_literal_args("%7", "run the tests");
        assert_eq!(typed[..5], leave, "{typed:?}");
        assert_eq!(typed[5], "send-keys");
        let enter = press_enter_args("%7");
        assert_eq!(enter[..5], leave, "{enter:?}");
        assert_eq!(enter[5..], ["send-keys", "-t", "%7", "Enter"]);
        let esc = press_args("%7", Key::Escape);
        assert_eq!(esc[..5], leave, "{esc:?}");
        assert_eq!(esc[5..], ["send-keys", "-t", "%7", "Escape"]);
    }

    /// Pane 0 is NOT "the AI". `base-index 1` in a user's tmux.conf means there
    /// is no window 0 at all; closing a pane renumbers the survivors; and an
    /// adopted session was never laid out by `new_session`. So the pane is found
    /// by what it RUNS, using the same rule adoption uses.
    /// The strings here were measured on the live session where the drop failed
    /// with "no Claude running": a natively-installed Claude reports its
    /// VERSION as the process name, so neither the AI word nor `node` appears
    /// anywhere in `pane_current_command`.
    #[test]
    fn a_version_named_claude_is_still_recognised() {
        assert!(
            is_ai_command("2.1.277", "claude"),
            "the bug that made every drop report no Claude in the session"
        );
        assert!(is_version_like("10.0.1"), "not just single digits");
        assert!(!is_version_like("zsh"));
        assert!(!is_version_like("node"));
        assert!(!is_version_like("2.1"), "two components is not a version here");
        assert!(!is_version_like("v2.1.3"), "a leading v is not a bare version");
        assert!(!is_version_like("a.b.c"));
        assert!(!is_version_like("..."), "empty components are not digits");
        assert!(!is_version_like(""));
    }

    /// The SELECTION, which is where the interesting failures live — the
    /// predicate above says what a command looks like, this says which pane wins.
    #[test]
    fn the_start_command_disambiguates_but_never_vouches() {
        let pick = |panes: &[(&str, &str, &str)]| pick_ai_pane(panes, "claude").map(str::to_string);

        // THE REGRESSION. `ops::launch` builds pane 0 as `claude; exec $SHELL`,
        // so a pane whose Claude has exited keeps a start command saying
        // `claude` while running a shell. Trusting the start command alone
        // pasted the token onto that prompt and called it success.
        assert_eq!(
            pick(&[("%0", "zsh", "exec sh -ic 'claude --name x; exec sh'")]),
            None,
            "a pane whose Claude has EXITED must not be chosen"
        );

        // Both signals present: the ordinary running case.
        assert_eq!(
            pick(&[("%0", "2.1.277", "exec sh -ic 'claude --name x; exec sh'")]),
            Some("%0".to_string())
        );

        // The start command breaks a tie: pane 1 is a node dev server, pane 0 is
        // the AI. Without the ordering, `node` in pane 1 could win.
        assert_eq!(
            pick(&[
                ("%1", "node", ""),
                ("%0", "2.1.277", "exec sh -ic 'claude; exec sh'"),
            ]),
            Some("%0".to_string()),
            "a launched-and-running AI beats a bare `node` elsewhere"
        );

        // Adopted: nothing launched it with a command, so the foreground
        // process is the only evidence there is.
        assert_eq!(pick(&[("%3", "2.1.277", "")]), Some("%3".to_string()));
        assert_eq!(pick(&[("%3", "claude", "")]), Some("%3".to_string()));

        // Nothing resembling the AI: refuse. There is deliberately NO
        // sole-pane fallback — the app creates sessions single-pane, so "one
        // pane" is equally the shape of a live session and of one whose Claude
        // has exited, and the fallback would fire exactly where it is wrong.
        assert_eq!(pick(&[("%0", "zsh", "")]), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn the_ai_pane_is_found_by_command_not_by_position() {
        assert!(is_ai_command("claude", "claude"));
        assert!(is_ai_command("node", "claude"), "claude is a node program behind a wrapper");
        assert!(!is_ai_command("zsh", "claude"), "a shell must never receive a dropped reference");
        assert!(!is_ai_command("bash", "claude"));
        assert!(!is_ai_command("vim", "claude"));
        // The AI command is a SETTING, so the word is too.
        assert!(is_ai_command("aider", "aider"));
        assert!(!is_ai_command("claude", "aider"));
    }

    #[test]
    fn each_drop_uses_its_own_buffer_name() {
        // Named, so a drop never disturbs the user's own paste stack.
        let buf = format!("worktrees-drop-{}", std::process::id());
        assert!(buf.starts_with("worktrees-drop-"), "{buf}");
        assert_ne!(buf, "", "an empty -b would mean tmux's default buffer");
    }
}

pub fn new_session(session: &str, wt: &str, pane0: &str) -> Result<String, String> {
    let o = tmux_launch(&["new-session", "-d", "-s", session, "-c", wt, "-P", "-F", "#{pane_id}", pane0])
        .map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    } else {
        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
        Err(if err.is_empty() { format!("tmux new-session exited {}", o.status.code().unwrap_or(-1)) } else { err })
    }
}

/// Restart pane `pane` with `cmd` in `dir`: tmux kills the pane's processes
/// (`-k`) and runs `cmd` in the SAME pane, so its id, its session, the
/// session's other panes and windows and every attached client stay as they
/// are (measured, `docs/proposals/harness-restart.md`). Through `tmux()`, so
/// it never starts a server.
pub fn respawn_pane(pane: &PaneId, dir: &str, cmd: &str) -> Result<(), String> {
    let o = tmux(&["respawn-pane", "-k", "-t", pane.as_str(), "-c", dir, cmd]).map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
        Err(if err.is_empty() { format!("tmux respawn-pane exited {}", o.status.code().unwrap_or(-1)) } else { err })
    }
}

/// The foreground job of a terminal: its process-group leader and every
/// process in that group (an npm Codex's leader is `node`; the native codex
/// that holds the rollout is its child, in the same group).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Job {
    pub leader: i32,
    pub members: Vec<i32>,
}

/// The foreground job of each of `ttys`, from ONE `ps -o tty=,pid=,pgid=,tpgid=`
/// (`-t` over just those ttys, `-A` when one has gone, as `ps_foreground`).
pub fn foreground_jobs(ttys: &[&str]) -> HashMap<String, Job> {
    if ttys.is_empty() {
        return HashMap::new();
    }
    let run = |sel: &[&str]| {
        let o = crate::childenv::command("ps").args(sel).args(["-o", "tty=,pid=,pgid=,tpgid="]).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
    };
    run(&["-t", &ttys.join(",")]).or_else(|| run(&["-A"])).map(|t| parse_jobs(&t)).unwrap_or_default()
}

/// `foreground_jobs`' parse, pure: rows `tty pid pgid tpgid`, keyed by the
/// normalised tty. A group is the foreground one when its id is the tty's
/// `tpgid`; its leader is the process whose pid is that id.
pub fn parse_jobs(ps: &str) -> HashMap<String, Job> {
    let mut out: HashMap<String, Job> = HashMap::new();
    for line in ps.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let [tty, pid, pgid, tpgid] = f[..] else { continue };
        let (Ok(pid), Ok(pgid), Ok(tpgid)) = (pid.parse::<i32>(), pgid.parse::<i32>(), tpgid.parse::<i32>()) else { continue };
        if pgid != tpgid || tpgid <= 0 {
            continue;
        }
        let job = out.entry(normalize_tty(tty).to_string()).or_default();
        job.leader = tpgid;
        job.members.push(pid);
    }
    out
}

pub fn split_window(pane_id: &str, wt: &str, pane1: &str) {
    let _ = tmux(&["split-window", "-h", "-t", pane_id, "-c", wt, pane1]);
}

pub fn select_pane(pane_id: &str) {
    let _ = tmux(&["select-pane", "-t", pane_id]);
}

/// Whether an attach/switch may happen at all: only for a person at a terminal.
/// An agent's shell has no tty on stdin/stdout, yet inherits `$TMUX` from its
/// pane; a bare `switch-client` there resolves to whichever client tmux deems
/// current for that session, which is the APP's embedded one, and the lane
/// took over the user's view. No `-c` is added for the interactive case: with
/// a tty the caller is a human in their own client, and tmux's pick is theirs.
pub fn may_attach(stdin_tty: bool, stdout_tty: bool) -> bool {
    stdin_tty && stdout_tty
}

/// Attach (or switch-client if already in tmux). stdio inherited so the tty
/// reaches tmux; failure ignored. Returns false (doing nothing) when there is
/// no interactive terminal, so the caller can print the detached line.
pub fn attach_or_switch(session: &str) -> bool {
    use std::io::IsTerminal;
    if !may_attach(std::io::stdin().is_terminal(), std::io::stdout().is_terminal()) {
        return false;
    }
    let in_tmux = std::env::var("TMUX").map(|v| !v.is_empty()).unwrap_or(false);
    let sub = if in_tmux { "switch-client" } else { "attach" };
    let _ = tmux_cmd().args(no_start_args()).args([sub, "-t", session]).status();
    true
}

/// Rename EXACTLY `old` (`-t =old`) to `new`; false if tmux refused (no such
/// session, or `new` is taken). A `new` that starts with `-` is refused here
/// rather than handed to tmux, where the positional would read as a flag.
pub fn rename_session(old: &str, new: &str) -> bool {
    if new.is_empty() || new.starts_with('-') {
        return false;
    }
    let eq = format!("={old}");
    matches!(tmux(&["rename-session", "-t", &eq, new]), Ok(o) if o.status.success())
}

/// Kill EXACTLY `name` (`-t =name`). NO bare fallback: on tmux ≥ 2.1 the exact
/// form only fails when the session is already gone, so a bare `-t name` retry
/// could only ever PREFIX-match a sibling (api → api-fix) — the precise case
/// the `=` guard exists to prevent.
pub fn kill_session(name: &str) {
    let eq = format!("={name}");
    let _ = tmux(&["kill-session", "-t", &eq]);
}

#[cfg(test)]
mod tests {
    /// A launch's rc runs with oh-my-zsh's update check off, and the
    /// command after it sees the variable gone again. The rc here is `$ENV`,
    /// which an interactive POSIX sh reads as zsh reads `.zshrc`.
    #[test]
    fn a_launch_shell_skips_the_rc_update_question_and_hands_the_env_back() {
        let dir = std::env::temp_dir().join(format!("wt-rc-launch-{}", crate::ulid::new()));
        std::fs::create_dir_all(&dir).unwrap();
        let rc = dir.join("rc");
        std::fs::write(&rc, "[ \"$DISABLE_AUTO_UPDATE\" = true ] || echo ASKED\n").unwrap();
        let line = rc_launch("echo \"after=${DISABLE_AUTO_UPDATE-unset}\"");
        let out = crate::childenv::command("/bin/sh")
            .arg("-c")
            .arg(&line)
            .env("SHELL", "/bin/sh")
            .env("ENV", &rc)
            .env_remove("DISABLE_AUTO_UPDATE")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(!stdout.contains("ASKED"), "the rc asked: {stdout}");
        assert!(stdout.contains("after=unset"), "{stdout} / {}", String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_list_is_not_an_empty_one() {
        for gone in ["no server running on /tmp/tmux-501/default\n", "error connecting to /tmp/x/default (No such file or directory)\n"] {
            assert_eq!(up_of_error(gone), Up::NoServer, "{gone}");
        }
        for unknown in ["", "lost server\n", "error connecting to /tmp/x (Connection refused)\n", "server exited unexpectedly\n", "error connecting to /x (File name too long)\n"] {
            assert_eq!(up_of_error(unknown), Up::Unknown, "{unknown:?}");
        }
    }

    #[test]
    fn terminal_activity_parses_one_number_and_fails_closed() {
        assert_eq!(parse_activity("1794006790\n"), Ok(1794006790));
        assert!(parse_activity("").is_err() && parse_activity("soon").is_err());
    }

    /// The pane's own session, alone, its window linked nowhere else: the
    /// number. Anything else is a session whose clients' keys the number
    /// would not show: `Err`. Shapes as tmux 3.7b prints them (`[]` is a
    /// session in no group; a group keeps its size 1 after its partner dies).
    #[test]
    fn pane_activity_fails_closed_on_a_shared_pane() {
        let s = "repo-(main)";
        assert_eq!(parse_pane_activity("repo-(main)\t1797465326\t\t0\n", s), Ok(1797465326));
        assert_eq!(parse_pane_activity("repo-(main)\t1797465326\t1\t0\n", s), Ok(1797465326), "a group of one");
        assert!(parse_pane_activity("repo-(main)\t1797465326\t2\t1\n", s).is_err(), "grouped");
        assert!(parse_pane_activity("repo-(main)\t1797465326\t2\t0\n", s).is_err(), "grouped, by the group alone");
        assert!(parse_pane_activity("repo-(main)\t1797465326\t\t1\n", s).is_err(), "linked");
        assert!(parse_pane_activity("other\t1797465326\t\t1\n", s).is_err(), "resolved to the other session");
        assert!(parse_pane_activity("other\t1797465326\t\t0\n", s).is_err(), "another session's pane");
        assert!(parse_pane_activity("repo-(main)\t\t\t0\n", s).is_err(), "no number");
        assert!(parse_pane_activity("", s).is_err());
        assert!(parse_pane_activity("repo-(main)\t1797465326\n", s).is_err(), "fields missing");
        assert_eq!(parse_pane_activity("a\tb\t1797465326\t\t0\n", "a\tb"), Ok(1797465326), "a tab in the name");
    }

    use super::*;

    /// `tune_session` sets two window options on the session it is given, and
    /// a tmux target is a PREFIX match: handed a name whose session had gone,
    /// it tuned whichever session's name began with it. Driven against a
    /// private server, and the call itself runs in a CHILD — this test binary
    /// again, filtered to this test, with `TMUX` naming that server's socket —
    /// because `tmux()` takes its server from the environment, and setting it
    /// in this process would point every other test's tmux calls there too.
    #[test]
    fn tune_session_tunes_only_the_session_named_exactly() {
        const CHILD: &str = "WT_TUNE_SESSION_CHILD";
        if let Ok(name) = std::env::var(CHILD) {
            tune_session(&name);
            return;
        }
        if !have_tmux() {
            eprintln!("skipped: no tmux on PATH");
            return;
        }
        struct Private(std::path::PathBuf);
        impl Private {
            fn run(&self, args: &[&str]) -> Output {
                self.try_run(args).unwrap()
            }
            // For the Drop, which must not panic even with no tmux to run.
            fn try_run(&self, args: &[&str]) -> std::io::Result<Output> {
                Command::new("tmux").arg("-S").arg(&self.0).args(args).env_remove("TMUX").output()
            }
            fn local(&self, session: &str, opt: &str) -> String {
                let o = self.run(&["show-options", "-w", "-v", "-t", &format!("={session}:"), opt]);
                String::from_utf8_lossy(&o.stdout).trim().to_string()
            }
        }
        impl Drop for Private {
            fn drop(&mut self) {
                let _ = self.try_run(&["kill-server"]);
                let _ = std::fs::remove_file(&self.0);
            }
        }
        // In the temp dir itself: a unix socket path has a ~104-byte limit.
        let srv = Private(std::env::temp_dir().join(format!("wtt-{}.sock", std::process::id())));
        let made = srv.run(&["-f", "/dev/null", "new-session", "-d", "-s", "wtt-lane", "-x", "80", "-y", "24", "sleep 60"]);
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        let tune_in_child = |name: &str| {
            let st = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "tmux::tests::tune_session_tunes_only_the_session_named_exactly", "--quiet"])
                .env(CHILD, name)
                .env("TMUX", format!("{},0,0", srv.0.display()))
                .stdout(std::process::Stdio::null())
                .status()
                .unwrap();
            assert!(st.success(), "the child for {name:?}: {st}");
        };

        tune_in_child("wtt");
        assert_eq!(srv.local("wtt-lane", "aggressive-resize"), "", "a prefix of its name tuned wtt-lane");

        tune_in_child("wtt-lane");
        assert_eq!(srv.local("wtt-lane", "aggressive-resize"), "on");
        assert_eq!(srv.local("wtt-lane", "window-size"), "latest");
    }

    #[test]
    fn no_start_is_offered_only_from_tmux_3_2() {
        assert!(supports_no_start("tmux 3.7c"));
        assert!(supports_no_start("tmux 3.7c\n"));
        assert!(supports_no_start("tmux 3.2a"));
        assert!(supports_no_start("tmux 3.2"));
        assert!(supports_no_start("tmux 4.0"));
        assert!(supports_no_start("tmux 3.10"), "minor compared as a number, not text");
        assert!(supports_no_start("tmux next-3.6"));
        assert!(supports_no_start("tmux master"));
        assert!(!supports_no_start("tmux 3.1c"));
        assert!(!supports_no_start("tmux 2.9a"));
        assert!(!supports_no_start("tmux 1.9"));
        assert!(!supports_no_start("tmux next-3.1"));
        // Unknown means today's behaviour, never a flag an old tmux rejects.
        assert!(!supports_no_start(""));
        assert!(!supports_no_start("tmux"));
        assert!(!supports_no_start("tmux openbsd-7.4"));
        assert!(!supports_no_start("garbage 3.7"));
        assert!(!supports_no_start("tmux 3"));
        assert!(!supports_no_start("tmux x.y"));
    }

    #[test]
    fn only_a_refused_socket_delays_a_launch() {
        assert!(is_refusal("no server running on /private/tmp/tmux-501/default\n"));
        assert!(!is_refusal("error connecting to /private/tmp/tmux-501/x (No such file or directory)\n"));
        assert!(!is_refusal(""));
    }

    #[test]
    fn only_a_person_at_a_terminal_may_attach() {
        assert!(may_attach(true, true));
        assert!(!may_attach(false, true), "an agent's stdin is not a tty");
        assert!(!may_attach(true, false), "piped output is not a person watching");
        assert!(!may_attach(false, false));
    }

    #[test]
    fn provider_session_names_are_persistent() {
        for (provider, owner, sidecar, expected) in [
            (crate::provider::CLAUDE, "claude", false, "repo-feature"),
            (crate::provider::CLAUDE, "claude", true, "repo-feature~agent~claude"),
            (crate::provider::CLAUDE, "codex", false, "repo-feature~agent~claude"),
            (crate::provider::CODEX, "claude", false, "repo-feature~agent~codex"),
            (crate::provider::CODEX, "codex", false, "repo-feature"),
            (crate::provider::CODEX, "codex", true, "repo-feature"),
        ] {
            assert_eq!(provider.session_name("repo-feature", owner, sidecar), expected);
        }
        assert_eq!(crate::provider::CODEX.sidecar_name("repo-feature"), "repo-feature~agent~codex");
        assert_eq!(crate::provider::CLAUDE.sidecar_name("repo-feature"), "repo-feature~agent~claude");
        let panes = pl(&[("repo-feature", "/repo", "codex")]);
        assert_eq!(crate::activity::codex_session_for(&panes, "repo-feature"), "repo-feature");
        let panes = pl(&[("repo-feature", "/repo", "claude")]);
        assert_eq!(crate::activity::codex_session_for(&panes, "repo-feature"), "repo-feature~agent~codex");
    }

    #[test]
    fn the_agent_pane_must_be_in_the_place_and_running_the_agent() {
        let w = "/r/.worktrees/feat";
        assert_eq!(pick_agent_pane(&[("%1", w, "zsh"), ("%2", w, "codex")], w, None, "codex"), Some("%2"));
        assert_eq!(pick_agent_pane(&[("%1", "/r/.worktrees/feat/src", "codex")], w, None, "codex"), Some("%1"));
        // A split window running vim after codex exited: no agent, no pane.
        assert_eq!(pick_agent_pane(&[("%1", w, "zsh"), ("%2", w, "vim")], w, None, "codex"), None);
        // Same session NAME, another clone's path: not ours.
        assert_eq!(pick_agent_pane(&[("%1", "/other/.worktrees/feat", "codex")], w, None, "codex"), None);
        assert_eq!(pick_agent_pane(&[("%1", "/r/.worktrees/feature", "codex")], w, None, "codex"), None);
        // The main checkout does not own panes in its worktrees.
        assert_eq!(pick_agent_pane(&[("%1", w, "codex")], "/r", Some("/r/.worktrees"), "codex"), None);
        assert_eq!(pick_agent_pane(&[("0", w, "codex")], w, None, "codex"), None, "only %N ids enter a PaneId");
    }

    /// The restart walks every place over ONE snapshot: the same rule as
    /// `agent_pane`, with the session's panes taken from the list.
    #[test]
    fn the_snapshot_finds_the_agent_pane_by_the_same_rule() {
        let w = "/r/.worktrees/feat";
        let pane = |s: &str, id: &str, path: &str, cmd: &str| Pane {
            session: s.into(), path: path.into(), cmd: cmd.into(), id: Some(id.into()), ..Pane::default()
        };
        let pl = PaneList::from_panes(vec![
            pane("r-feat", "%1", w, "zsh"),
            pane("r-other", "%2", w, "codex"),
            pane("r-feat", "%3", w, "codex"),
        ]);
        assert_eq!(pl.agent_pane_of("r-feat", w, None, "codex").and_then(|p| p.id.as_deref()), Some("%3"));
        assert!(pl.agent_pane_of("r-feat", w, None, "claude").is_none());
        assert!(pl.agent_pane_of("r-feat", "/r", Some("/r/.worktrees"), "codex").is_none());
    }

    /// The foreground job of each tty: the group whose id is the tty's
    /// `tpgid`, its leader that pid. A background job and a bad row are not.
    #[test]
    fn foreground_jobs_keep_the_tty_group_and_its_leader() {
        let ps = "ttys009 100 100 200\nttys009 200 200 200\nttys009 201 200 200\nttys009 300 300 200\n\
                  /dev/pts/3 50 50 50\nttys010 x 1 1\nttys011 7 7\n";
        let jobs = parse_jobs(ps);
        assert_eq!(jobs.get("ttys009"), Some(&Job { leader: 200, members: vec![200, 201] }));
        assert_eq!(jobs.get("pts/3"), Some(&Job { leader: 50, members: vec![50] }));
        assert_eq!(jobs.len(), 2, "{jobs:?}");
    }

    #[test]
    fn a_trailing_semicolon_is_escaped_for_tmux() {
        let a = send_literal_args("%3", "run the tests;");
        assert_eq!(a[a.len() - 6..], ["send-keys", "-t", "%3", "-l", "--", "run the tests\\;"]);
        assert_eq!(send_literal_args("%3", "a;b").last().unwrap(), "a;b", "only the TRAILING one is eaten");
        assert_eq!(send_literal_args("%3", "-x").last().unwrap(), "-x");
    }

    fn pl(rows: &[(&str, &str, &str)]) -> PaneList {
        PaneList::from_rows(rows.iter().map(|(s, p, c)| (s.to_string(), p.to_string(), c.to_string())).collect())
    }

    /// A codex session is `codex …; exec "$SHELL"`: once codex dies the
    /// session stays up with a bare shell, and must stop reading as a running
    /// agent. `node` (npm's codex) and `codex` both count as running.
    #[test]
    fn a_session_left_with_only_a_shell_runs_no_program() {
        let list = pl(&[
            ("p~agent~codex", "/wt/p", "zsh"),
            ("q~agent~codex", "/wt/q", "codex"),
            ("r~agent~codex", "/wt/r", "node"),
            ("s~agent~codex", "/wt/s", "-zsh"),
        ]);
        assert!(!list.session_runs_program("p~agent~codex"));
        assert!(list.session_runs_program("q~agent~codex"));
        assert!(list.session_runs_program("r~agent~codex"));
        assert!(!list.session_runs_program("s~agent~codex"), "a login shell is a shell");
        assert!(!list.session_runs_program("missing"));
    }

    #[test]
    fn has_session_answers_exactly_like_session_exists() {
        // Exact match, never a prefix one — `api` must not answer for `api-fix`,
        // the same guard `session_exists` exists for.
        let list = pl(&[("api-fix", "/wt/a", "zsh"), ("main", "/repo", "zsh")]);
        assert!(list.has_session("api-fix"));
        assert!(list.has_session("main"));
        assert!(!list.has_session("api"));
        assert!(!list.has_session(""));
    }

    #[test]
    fn session_in_prefers_ai_word_then_node_then_first() {
        // exact-dir + subdir both count; AI pane wins over an earlier plain shell
        let list = pl(&[
            ("shellsess", "/wt/foo", "zsh"),
            ("aisess", "/wt/foo/sub", "claude"),
        ]);
        assert_eq!(list.session_in("/wt/foo", "claude", None).as_deref(), Some("aisess"));

        // no AI/node → first matching session
        let list = pl(&[("first", "/wt/foo", "zsh"), ("second", "/wt/foo", "vim")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None).as_deref(), Some("first"));

        // node counts as an AI-ish pane
        let list = pl(&[("a", "/wt/foo", "bash"), ("b", "/wt/foo", "node")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None).as_deref(), Some("b"));
    }

    #[test]
    fn session_in_ignores_other_dirs_and_prefix_false_matches() {
        // `/wt/foobar` must NOT match worktree `/wt/foo` (prefix guard uses `foo/`)
        let list = pl(&[("other", "/wt/foobar", "claude"), ("mine", "/wt/foo", "zsh")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None).as_deref(), Some("mine"));

        // nothing cwd'd in the worktree → None
        let list = pl(&[("elsewhere", "/other", "claude")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None), None);
    }

    #[test]
    fn session_in_exclusion_stops_main_adopting_worktree_sessions() {
        // (a) a worktree pane nests UNDER the main root — with the .worktrees/
        // exclusion it must NOT be adopted as main's session
        let list = pl(&[("wtsess", "/repo/.worktrees/feat", "claude")]);
        assert_eq!(list.session_in("/repo", "claude", Some("/repo/.worktrees")), None);
        // pane exactly AT the excluded root is skipped too
        let list = pl(&[("atroot", "/repo/.worktrees", "zsh")]);
        assert_eq!(list.session_in("/repo", "claude", Some("/repo/.worktrees")), None);

        // (b) a genuine main subdir still adopts under the same exclusion
        let list = pl(&[
            ("wtsess", "/repo/.worktrees/feat", "claude"),
            ("mainsess", "/repo/src", "zsh"),
        ]);
        assert_eq!(
            list.session_in("/repo", "claude", Some("/repo/.worktrees")).as_deref(),
            Some("mainsess")
        );

        // (c) no exclusion → old behavior unchanged (worktree pane matches /repo)
        let list = pl(&[("wtsess", "/repo/.worktrees/feat", "claude")]);
        assert_eq!(list.session_in("/repo", "claude", None).as_deref(), Some("wtsess"));

        // exclusion prefix is a real path boundary: /repo/.worktrees-backup is
        // NOT under /repo/.worktrees and must still adopt
        let list = pl(&[("backup", "/repo/.worktrees-backup", "zsh")]);
        assert_eq!(
            list.session_in("/repo", "claude", Some("/repo/.worktrees")).as_deref(),
            Some("backup")
        );
    }

    #[test]
    fn session_in_skips_dock_shell_sidecar() {
        // A `<session>~term[~N]` sidecar (a dock scratch shell) is cwd'd in the
        // worktree but must NEVER be adopted as the place's AI session — else the
        // AI view would attach to a bare shell and Claude wouldn't launch.
        let list = pl(&[("repo-foo~term", "/wt/foo", "zsh")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None), None);
        // indexed tabs are skipped too
        let list = pl(&[("repo-foo~term~3", "/wt/foo", "bash")]);
        assert_eq!(list.session_in("/wt/foo", "claude", None), None);
        // the real AI session still wins even alongside its sidecars
        let list = pl(&[
            ("repo-foo~term", "/wt/foo", "zsh"),
            ("repo-foo~term~2", "/wt/foo", "bash"),
            ("repo-foo", "/wt/foo", "claude"),
        ]);
        assert_eq!(list.session_in("/wt/foo", "claude", None).as_deref(), Some("repo-foo"));
    }

    #[test]
    fn agents_in_finds_adopted_providers_without_neighboring_places_or_shells() {
        let list = pl(&[
            ("old-prefix", "/repo/src", "claude"),
            ("codex-sidecar", "/repo", "codex"),
            ("repo~term", "/repo", "zsh"),
            ("worktree-agent", "/repo/.worktrees/feat", "codex"),
            ("neighbor", "/repository", "claude"),
        ]);
        assert_eq!(list.agents_in("/repo", Some("/repo/.worktrees")), vec![
            ("old-prefix".into(), "claude"),
            ("codex-sidecar".into(), "codex"),
        ]);
    }

    /// `sessions_in` is `agents_in`'s place test with no program test: a
    /// sidecar whose pane is still the shell that will exec its agent counts,
    /// a dock shell, a neighbouring directory and a nested place do not.
    #[test]
    fn sessions_in_counts_a_starting_lane_but_not_a_dock_shell() {
        let list = pl(&[
            ("repo-feat~agent~codex", "/repo/.worktrees/feat", "zsh"),
            ("repo", "/repo", "zsh"),
            ("repo~term", "/repo", "zsh"),
            ("neighbor", "/repository", "claude"),
        ]);
        assert_eq!(list.sessions_in("/repo/.worktrees/feat", None), vec!["repo-feat~agent~codex".to_string()]);
        assert!(list.agents_in("/repo/.worktrees/feat", None).is_empty(), "the gap this closes");
        assert_eq!(list.sessions_in("/repo", Some("/repo/.worktrees")), vec!["repo".to_string()]);
    }

    /// npm's codex (and any node-based harness) reports `node`. In a provider
    /// sidecar the session name says whose it is; before `for_pane` looked at
    /// it, both of these read as Claude.
    #[test]
    fn agents_in_reads_a_node_pane_by_its_sidecar() {
        let list = pl(&[
            ("repo-feat~agent~codex", "/wt/feat", "node"),
            ("repo-feat~agent~pi", "/wt/feat", "node"),
            ("repo-feat~agent~opencode", "/wt/feat", "node"),
            ("repo-feat", "/wt/feat", "node"),
        ]);
        assert_eq!(list.agents_in("/wt/feat", None), vec![
            ("repo-feat~agent~codex".into(), "codex"),
            ("repo-feat~agent~pi".into(), "pi"),
            ("repo-feat".into(), "claude"),
        ]);
    }

    /// Adoption finds a place's CANONICAL session by pane cwd. A provider
    /// sidecar is never it — including one for a harness this build does not
    /// know, which runs `node` and would otherwise be the preferred match.
    #[test]
    fn session_in_never_adopts_a_sidecar_known_or_not() {
        let list = pl(&[
            ("repo-feat~agent~opencode", "/wt/feat", "node"),
            ("repo-feat~agent~pi", "/wt/feat", "node"),
            ("repo-feat-hand", "/wt/feat", "zsh"),
        ]);
        assert_eq!(list.session_in("/wt/feat", "claude", None).as_deref(), Some("repo-feat-hand"));
        let only = pl(&[("repo-feat~agent~opencode", "/wt/feat", "node")]);
        assert_eq!(only.session_in("/wt/feat", "claude", None), None);
    }

    #[test]
    fn shell_sidecar_naming_and_index() {
        assert_eq!(shell_sidecar_name("repo-foo", 1), "repo-foo~term");
        assert_eq!(shell_sidecar_name("repo-foo", 0), "repo-foo~term"); // clamp ≤1
        assert_eq!(shell_sidecar_name("repo-foo", 2), "repo-foo~term~2");
        assert_eq!(shell_sidecar_index("repo-foo", "repo-foo~term"), Some(1));
        assert_eq!(shell_sidecar_index("repo-foo", "repo-foo~term~5"), Some(5));
        // not this place's sidecar / not a sidecar at all
        assert_eq!(shell_sidecar_index("repo-foo", "repo-foo"), None);
        assert_eq!(shell_sidecar_index("repo-foo", "repo-bar~term"), None);
        assert_eq!(shell_sidecar_index("repo-foo", "repo-foo~term~x"), None);
        // COLLISION-PROOFING: a real place on branch "long-term" gets session
        // `repo-long-term`, which must NOT read as a sidecar of place "repo-long"
        // (the `-term` hyphen scheme this replaced would have — cross-place kill).
        assert_eq!(shell_sidecar_index("repo-long", "repo-long-term"), None);
        assert!(!is_shell_sidecar("repo-long-term"));
        assert!(is_shell_sidecar("x~term"));
        assert!(is_shell_sidecar("x~term~9"));
        assert!(!is_shell_sidecar("x-terminal"));
    }

    /// What `ps -A -o tty=,pid=,tpgid=,comm=` printed on macOS, with pi typed
    /// into a zsh on ttys009 (captured 2026-10-02): the shell's own row has
    /// tpgid = pi's pid, a detached daemon has `??`, a comm can be a path or
    /// carry spaces.
    const PS_MACOS: &str = "\
??           1     1 /sbin/launchd
ttys009  84255 94379 /bin/zsh
ttys009  94379 94379 pi
ttys000  78177 84274 /bin/zsh
ttys000  84274 84274 claude
ttys000  84388 84274 npm exec chrome-devtools-mcp@latest
ttys004  50001 50001 -zsh
";
    /// The same shape from procps on Linux: `pts/N`, `?` for no tty.
    const PS_LINUX: &str = "\
?            1     -1 systemd
pts/3     2100   2240 bash
pts/3     2240   2240 pi
pts/5     3001   3007 bash
pts/5     3007   3007 npm exec x
";

    #[test]
    fn the_foreground_leader_is_read_from_both_platforms_ps() {
        let mac = parse_foreground(PS_MACOS);
        assert_eq!(mac.get("ttys009").map(String::as_str), Some("pi"), "the shell under pi is not the leader");
        assert_eq!(mac.get("ttys000").map(String::as_str), Some("claude"));
        assert_eq!(mac.get("ttys004").map(String::as_str), Some("zsh"), "a login shell's dash is not part of the word");
        let linux = parse_foreground(PS_LINUX);
        assert_eq!(linux.get("pts/3").map(String::as_str), Some("pi"));
        assert_eq!(linux.get("pts/5").map(String::as_str), Some("npm"), "a comm with spaces is its first word");
        assert!(parse_foreground("").is_empty());
        assert!(parse_foreground("ttys1 x x pi\nttys2 7\n").is_empty(), "a malformed row names nothing");
    }

    /// Every process on the tty, not only its leader: `ps -A`'s fallback rows
    /// carry every other tty too.
    #[test]
    fn every_pid_on_a_tty_is_read_from_both_platforms_ps() {
        assert_eq!(pids_on_tty(PS_MACOS, "/dev/ttys000"), [78177, 84274, 84388]);
        assert_eq!(pids_on_tty(PS_MACOS, "ttys009"), [84255, 94379]);
        assert_eq!(pids_on_tty(PS_LINUX, "pts/5"), [3001, 3007]);
        assert!(pids_on_tty(PS_MACOS, "ttys0").is_empty(), "a tty, not a prefix");
        assert!(pids_on_tty("ttys000 x 1 claude\nttys000\n", "ttys000").is_empty(), "a malformed row names nothing");
    }

    /// tmux spells a tty `/dev/ttys009`, ps `ttys009` — the first cut of this
    /// compared them raw, and a live pi stayed Claude.
    #[test]
    fn a_tty_is_compared_the_way_ps_spells_it() {
        assert_eq!(normalize_tty("/dev/ttys009"), "ttys009");
        assert_eq!(normalize_tty("/dev/pts/3"), "pts/3");
        assert_eq!(normalize_tty("ttys009"), "ttys009");
        let rows = parse_pane_rows("s\t/w\tnode\t9\t/dev/ttys009");
        assert_eq!(rows[0].tty.as_deref(), Some("ttys009"));
        assert_eq!(rows[0].tty.as_deref().and_then(|t| parse_foreground(PS_MACOS).get(t).cloned()).as_deref(), Some("pi"));
    }

    /// A session's name is not proof of whose it is (`PaneList::elsewhere`),
    /// and neither is a missing answer proof that it is someone else's.
    #[test]
    fn a_session_is_elsewhere_only_when_every_witness_says_so() {
        let tmp = std::env::temp_dir().join(format!("wt-elsewhere-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("one/.worktrees/feat")).unwrap();
        std::fs::create_dir_all(tmp.join("two/.worktrees/feat")).unwrap();
        let tmp = std::fs::canonicalize(&tmp).unwrap();
        let at = |p: &str| format!("{}/{p}", tmp.display());
        let list = |path: &str, start: Option<String>| {
            PaneList::from_panes(vec![Pane { session: "app-feat".into(), path: path.into(), cmd: "zsh".into(), start, ..Pane::default() }])
        };
        let dir = at("two/.worktrees/feat");
        let theirs = at("one/.worktrees/feat");
        let away = |l: &PaneList| l.elsewhere("app-feat", &dir, None);
        assert!(away(&list(&theirs, Some(theirs.clone()))), "created there, living there");
        assert!(away(&list("/", Some(theirs.clone()))), "its pane cd'd away from a place that is not ours");
        assert!(!away(&list(&dir, Some(dir.clone()))), "ours");
        assert!(!away(&list("/", Some(dir.clone()))), "ours, and its pane cd'd away");
        assert!(!away(&list(&dir, Some(theirs.clone()))), "a pane is here");
        assert!(!away(&list("/", Some(at("gone/.worktrees/feat")))), "the folder it was made in is gone: a moved project");
        assert!(!away(&list(&theirs, None)), "tmux does not say: the name decides, as before");
        assert!(!list(&theirs, Some(theirs.clone())).elsewhere("other", &dir, None), "no such session");
        // A sibling whose path merely starts with ours is not in it.
        std::fs::create_dir_all(tmp.join("two/.worktrees/feat-2")).unwrap();
        assert!(away(&list("/", Some(at("two/.worktrees/feat-2")))));
        // `(main)`: what nests under `.worktrees/` is not it.
        let (main, wts) = (at("two"), at("two/.worktrees"));
        assert!(list("/", Some(dir.clone())).elsewhere("app-feat", &main, Some(&wts)));
        assert!(!list("/", Some(main.clone())).elsewhere("app-feat", &main, Some(&wts)));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_places_panes_drop_only_a_strangers_session_of_its_name() {
        let tmp = std::env::temp_dir().join(format!("wt-forplace-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("one")).unwrap();
        std::fs::create_dir_all(tmp.join("two")).unwrap();
        let tmp = std::fs::canonicalize(&tmp).unwrap();
        let (one, two) = (format!("{}/one", tmp.display()), format!("{}/two", tmp.display()));
        let pane = |s: &str, d: &str| Pane { session: s.into(), path: d.into(), start: Some(d.into()), ..Pane::default() };
        let all = PaneList::from_panes(vec![
            pane("app-feat", &one),
            pane("app-feat~agent~codex", &two),
            pane("app-feat~term", &one),
            pane("app-feat-2", &one),
            pane("else", &one),
        ]);
        assert_eq!(all.for_place("app-feat", &two, None).session_list(), ["app-feat~agent~codex", "app-feat-2", "else"]);
        assert_eq!(all.for_place("app-feat", &one, None).session_list(), ["app-feat", "app-feat~term", "app-feat-2", "else"]);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn pane_rows_parse_with_three_four_or_five_fields() {
        let rows = parse_pane_rows("a\t/w/a\tzsh\nb\t/w/b\tnode\t42\nc\t/w/c\tnode\t43\t/dev/pts/7\nd\t/w/d\tvim\t\t\n");
        let pane = |session: &str, path: &str, cmd: &str, pid: Option<&str>, tty: Option<&str>| Pane {
            session: session.into(),
            path: path.into(),
            cmd: cmd.into(),
            pid: pid.map(Into::into),
            tty: tty.map(Into::into),
            fg: None,
            id: None,
            start: None,
        };
        assert_eq!(
            rows,
            vec![
                pane("a", "/w/a", "zsh", None, None),
                pane("b", "/w/b", "node", Some("42"), None),
                pane("c", "/w/c", "node", Some("43"), Some("pts/7")),
                pane("d", "/w/d", "vim", None, None),
            ]
        );
        let list = PaneList::from_panes(rows);
        assert_eq!(list.session_launch("b"), Some("42"));
        assert_eq!(list.session_launch("a"), None);
    }

    /// One `ps` per snapshot, and only when a `node` pane outside a sidecar
    /// needs naming — a sidecar's name already says whose it is, and the app
    /// fetches a snapshot every 3s.
    #[test]
    fn ps_runs_once_and_only_for_a_node_pane_a_name_does_not_explain() {
        let run = |text: &str| {
            let mut panes = parse_pane_rows(text);
            let mut calls = 0;
            let mut asked = Vec::new();
            resolve_foreground(&mut panes, |ttys| {
                calls += 1;
                asked = ttys.iter().map(|t| t.to_string()).collect();
                Some(PS_MACOS.to_string())
            });
            (calls, panes, asked)
        };
        assert_eq!(run("p\t/w\tzsh\t1\t/dev/ttys009\nq\t/w\t2.1.287\t2\t/dev/ttys000").0, 0, "no node pane, no ps");
        assert_eq!(run("p~agent~pi\t/w\tnode\t1\t/dev/ttys009").0, 0, "a sidecar names its harness");
        assert_eq!(run("p~term\t/w\tnode\t1\t/dev/ttys009").0, 0, "a dock shell is never an agent");
        assert_eq!(run("p\t/w\tnode\t1").0, 0, "no tty to look up");
        let (calls, panes, asked) = run("p\t/w\tnode\t1\t/dev/ttys009\nq\t/w\tnode\t2\t/dev/ttys000\nr\t/w\tzsh\t3\t/dev/ttys004\ns~agent~pi\t/w\tnode\t4\t/dev/ttys005\nt\t/w\tnode\t5\t/dev/ttys009");
        assert_eq!(calls, 1, "one ps for every pane that wants one");
        assert_eq!(asked, ["ttys000", "ttys009"], "only the wanted ttys, as ps spells them, once each");
        let fg: Vec<Option<&str>> = panes.iter().map(|p| p.fg.as_deref()).collect();
        assert_eq!(fg, [Some("pi"), Some("claude"), None, None, Some("pi")], "only the panes that wanted it");
    }

    /// The poll's fingerprint comes from its `list-panes -a` now, and it gates
    /// `places:changed` and is the live-session list every capture is
    /// filtered by — so it is `session_fingerprint`'s string exactly: a
    /// session once however many panes it has, sorted, empty for no server.
    #[test]
    fn the_pane_fingerprint_is_the_session_fingerprint() {
        let from_panes = |rows: &str| PaneList::from_panes(parse_pane_rows(rows)).fingerprint();
        // (what `list-sessions` printed, what `list-panes -a` printed, the fingerprint)
        let cases = [
            ("", "", ""),
            ("repo-main\n", "repo-main\t/w\tzsh\t1\t/dev/ttys001\n", "repo-main"),
            (
                "repo-b\nrepo-a~term\nrepo-a\n",
                "repo-a\t/w/a\t2.1.309\t1\t/dev/ttys001\nrepo-b\t/w/b\tzsh\t2\t/dev/ttys002\nrepo-a\t/w/a\tzsh\t3\t/dev/ttys003\n\
                 repo-a~term\t/w/a\tzsh\t4\t/dev/ttys004\nrepo-b\t/w/b/src\tvim\t5\t/dev/ttys005\nrepo-a\t/w/a/app\tnode\t6\t/dev/ttys006\n",
                "repo-a\nrepo-a~term\nrepo-b",
            ),
        ];
        for (sessions, panes, want) in cases {
            assert_eq!(fingerprint_of(sessions.lines()), want, "list-sessions: {sessions:?}");
            assert_eq!(from_panes(panes), want, "list-panes -a: {panes:?}");
        }
    }

    /// The real `ps`: a tty that is gone fails `-t` outright (macOS: exit 1,
    /// no rows), so the lookup must fall back to the whole table rather than
    /// come back empty for every pane in the snapshot.
    #[test]
    fn a_vanished_tty_falls_back_to_the_whole_table() {
        let rows = ps_foreground(&["ttys-gone-999"]).unwrap_or_default();
        assert!(rows.lines().count() > 1, "fell back to ps -A: {rows:?}");
    }

    /// `list-panes -a`'s sixth field is the pane id, which ties a Claude probe
    /// to its pane through a session rename. A five-field row (the bats fake,
    /// an older row) has none, and neither does a sixth field that is not one.
    #[test]
    fn pane_rows_carry_the_pane_id_tmux_gives() {
        let rows = parse_pane_rows("a\t/w/a\tclaude\t42\t/dev/ttys001\t%7\nb\t/w/b\tzsh\t43\t/dev/ttys002\nc\t/w/c\tzsh\t44\t/dev/ttys003\tjunk\n");
        assert_eq!(rows[0].id.as_deref(), Some("%7"));
        assert_eq!(rows[0].tty.as_deref(), Some("ttys001"), "the tty is not glued to the id");
        assert_eq!(rows[1].id, None, "five fields");
        assert_eq!((rows[2].id.as_deref(), rows[2].tty.as_deref()), (None, Some("ttys003")), "not a pane id");
        let list = PaneList::from_panes(rows);
        assert_eq!(list.pane("%7").map(|p| p.session.as_str()), Some("a"));
        assert!(list.pane("%70").is_none() && list.pane("%").is_none());
    }

    fn fg_pane(session: &str, path: &str, cmd: &str, fg: Option<&str>) -> Pane {
        Pane { session: session.into(), path: path.into(), cmd: cmd.into(), fg: fg.map(Into::into), ..Pane::default() }
    }

    /// pi typed into a place's own session: tmux says `node`, the tty's
    /// foreground leader says `pi`. Before, the `node` heuristic handed it to
    /// Claude, and every reader (dots, place_status, wait, send, `open --ai
    /// pi`) looked for it in a `~agent~pi` that does not exist.
    #[test]
    fn a_node_pane_whose_foreground_is_pi_is_pi() {
        let list = PaneList::from_panes(vec![fg_pane("repo-feat", "/w/feat", "node", Some("pi"))]);
        assert_eq!(list.canonical_provider("repo-feat").id, "pi");
        assert_eq!(list.agents_in("/w/feat", None), vec![("repo-feat".to_string(), "pi")]);
        assert_eq!(list.program_in("repo-feat"), Some("pi"));
        assert_eq!(crate::activity::pi_session_for(&list, "repo-feat"), "repo-feat");
        assert_eq!(crate::activity::codex_session_for(&list, "repo-feat"), "repo-feat~agent~codex");
        // Unresolved (no ps answer) — the old reading, unchanged.
        let list = PaneList::from_panes(vec![fg_pane("repo-feat", "/w/feat", "node", None)]);
        assert_eq!(list.canonical_provider("repo-feat").id, "claude");
        assert_eq!(list.agents_in("/w/feat", None), vec![("repo-feat".to_string(), "claude")]);
        assert_eq!(crate::activity::pi_session_for(&list, "repo-feat"), "repo-feat~agent~pi");
    }

    /// A leader that names no harness leaves the pane to the old heuristic:
    /// an npx-started Claude leads with `npm`, and must not stop being Claude.
    /// And a leader only counts on a wrapper pane — tmux's own word wins
    /// everywhere else.
    #[test]
    fn a_foreground_leader_counts_only_when_it_names_a_harness_on_a_wrapper() {
        let list = PaneList::from_panes(vec![fg_pane("s", "/w", "node", Some("npm"))]);
        assert_eq!(list.agents_in("/w", None), vec![("s".to_string(), "claude")]);
        assert_eq!(list.program_in("s"), Some("node"));
        let list = PaneList::from_panes(vec![fg_pane("s", "/w", "codex", Some("pi"))]);
        assert_eq!(list.canonical_provider("s").id, "codex");
    }
}
